use clap::Parser;
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
};

/// Main function that initializes the logger and starts the janitor process.
fn main() {
    let args = Args::parse();
    if let Err(e) = args.init_logger() {
        eprintln!("ERROR: {}", e);
        std::process::exit(1);
    }

    if args.project_types.is_empty() {
        log::error!("{}", JanitorError::UnspecifiedProjectType);
        std::process::exit(1);
    }

    let path = args.get_path();
    if let Err(e) = path {
        log::error!("{e}");
        std::process::exit(1);
    }
    let path = path.unwrap();

    let janitor_map: HashMap<ProjectType, Box<dyn ProjectJanitor>> = [
        (
            ProjectType::Maven,
            Box::new(MavenProjectJanitor) as Box<dyn ProjectJanitor>,
        ),
        (
            ProjectType::Rust,
            Box::new(RustProjectJanitor) as Box<dyn ProjectJanitor>,
        ),
        (
            ProjectType::NodeJs,
            Box::new(NodeJsProjectJanitor) as Box<dyn ProjectJanitor>,
        ),
    ]
    .into_iter()
    .collect();

    let mut queue = VecDeque::new();
    queue.push_back(path);
    while let Some(current_path) = queue.pop_front() {
        if ProjectType::Unknown
            != try_clean_folder(&janitor_map, &args.project_types, &current_path)
        {
            continue;
        }

        let entries = std::fs::read_dir(&current_path);
        if let Err(e) = entries {
            log::error!("Read folder '{}' failed: {e}", current_path.display());
            continue;
        }
        let entries = entries.unwrap();
        for entry in entries {
            if let Err(e) = entry {
                log::error!("List folder '{}' failed: {e}", current_path.display());
                continue;
            }
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                queue.push_back(path);
            }
        }
    }
}

/// Tries to clean a folder based on the provided janitor map and project types.
/// Returns the type of the project or Unknown if not supported.
fn try_clean_folder(
    janitor_map: &HashMap<ProjectType, Box<dyn ProjectJanitor>>,
    project_types: &Vec<ProjectType>,
    path: &Path,
) -> ProjectType {
    let mut project_type = ProjectType::Unknown;
    for (p_type, janitor) in janitor_map {
        if janitor.support(path) {
            project_type = *p_type;
            if project_types.contains(&project_type) {
                janitor.clean(path);
            } else {
                log::info!("Skipping {} project '{}'", project_type, path.display());
            }
            break;
        }
    }
    log::debug!(
        "Project type for '{}' is '{project_type:?}'",
        path.display()
    );
    project_type
}

/// A custom error type for janitor operations.
#[derive(Debug)]
pub enum JanitorError {
    PathNotExists(String),
    PathNotFolder(String),
    ProjectTypeNotSupport(String),
    UnspecifiedProjectType,
}

impl std::error::Error for JanitorError {}

impl std::fmt::Display for JanitorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JanitorError::PathNotExists(path) => {
                write!(f, "path not exists: {}", path)
            }
            JanitorError::PathNotFolder(path) => {
                write!(f, "file is not a folder: {}", path)
            }
            JanitorError::ProjectTypeNotSupport(project_type) => {
                write!(f, "project type '{}' not support", project_type)
            }
            JanitorError::UnspecifiedProjectType => {
                write!(f, "Unspecified project type")
            }
        }
    }
}

/// Represents the command-line arguments for the janitor application.
#[derive(Parser, Debug)]
#[command(version = "0.1.0", about = "Code Janitor is a tool to clean project folders based on specified types.", long_about = None)]
struct Args {
    /// If set, uses debug level logging; otherwise, uses info level.
    #[arg(short, long, default_value_t = false)]
    verbose: bool,

    /// Types of projects to clean (maven, rust, nodejs).
    #[arg(short = 't', long)]
    project_types: Vec<ProjectType>,

    /// The path to the source code folder.
    path: String,
}

impl Args {
    /// Initializes the logger based on the verbosity flag.~
    pub fn init_logger(&self) -> Result<(), log::SetLoggerError> {
        simple_logger::SimpleLogger::new()
            .with_colors(true)
            .with_level(if self.verbose {
                log::LevelFilter::Debug
            } else {
                log::LevelFilter::Info
            })
            .without_timestamps()
            .init()
    }

    // Gets the PathBuf from the provided path argument, handling errors.
    pub fn get_path(&self) -> Result<PathBuf, JanitorError> {
        let source_folder = PathBuf::from(&self.path);
        if !source_folder.exists() {
            return Err(JanitorError::PathNotExists(self.path.clone()));
        }
        if !source_folder.is_dir() {
            return Err(JanitorError::PathNotFolder(self.path.clone()));
        }
        Ok(source_folder)
    }
}

/// Represents the supported project types.
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum ProjectType {
    Maven,
    Rust,
    NodeJs,
    Unknown,
}

impl ProjectType {
    /// Lists all supported project variants.
    const VARIANTS: &[ProjectType] = &[
        ProjectType::Maven,
        ProjectType::Rust,
        ProjectType::NodeJs,
        ProjectType::Unknown,
    ];

    /// Returns a string representation of the project type.
    pub fn as_str(&self) -> &'static str {
        match self {
            ProjectType::Maven => "maven",
            ProjectType::Rust => "rust",
            ProjectType::NodeJs => "nodejs",
            ProjectType::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for ProjectType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl std::str::FromStr for ProjectType {
    type Err = JanitorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        for item in Self::VARIANTS {
            if s == item.as_str() {
                return Ok(*item);
            }
        }
        Err(JanitorError::ProjectTypeNotSupport(s.to_string()))
    }
}

/// Trait defining the behavior of project janitors.
pub trait ProjectJanitor {
    /// Checks if the janitor supports the given path.
    fn support(&self, path: &Path) -> bool;

    /// Cleans the project folder at the given path.
    fn clean(&self, path: &Path);
}

/// Implementation of a janitor for Maven projects.
pub struct MavenProjectJanitor;

impl MavenProjectJanitor {
    const SKIP_FOLDER: &[&'static str] = &["src", ".idea", ".vscode"];

    /// Checks if a folder contains a pom.xml file.
    fn is_pom_folder(path: &Path) -> bool {
        path.join("pom.xml").exists()
    }

    /// Cleans the target folder of a Maven project.
    fn clean_pom_folder(path: &Path) {
        let target_folder = path.join("target");
        if !target_folder.exists() {
            return;
        }

        log::debug!(
            "Deleting maven project folder '{}'",
            target_folder.display()
        );
        if let Err(e) = std::fs::remove_dir_all(&target_folder) {
            log::error!(
                "Delete maven project folder '{}' failed: {e}",
                target_folder.display()
            );
        }
    }
}

impl ProjectJanitor for MavenProjectJanitor {
    /// Checks if the folder is a Maven project.
    fn support(&self, path: &Path) -> bool {
        Self::is_pom_folder(path)
    }

    /// Cleans the Maven project.
    fn clean(&self, path: &Path) {
        if !Self::is_pom_folder(path) {
            return;
        }

        log::info!("Cleaning maven project '{}'", path.display());
        Self::clean_pom_folder(path);

        // Clean sub modules
        let read_dir = std::fs::read_dir(path);
        if let Err(e) = read_dir {
            log::error!("Read maven project folder '{}' failed: {e}", path.display());
            return;
        }
        let read_dir = read_dir.unwrap();
        for entry in read_dir {
            if let Err(e) = entry {
                log::error!("List maven project folder '{}' failed: {e}", path.display());
                continue;
            }
            let entry = entry.unwrap();
            let entry_path = entry.path();
            if !entry_path.is_dir() {
                continue;
            }

            let mut ignore = false;
            for folder in Self::SKIP_FOLDER {
                if entry_path.ends_with(folder) {
                    ignore = true;
                    break;
                }
            }
            if ignore {
                log::debug!("Ignore maven project folder '{}'", entry_path.display());
            } else {
                self.clean(&entry_path);
            }
        }
    }
}

/// Implementation of a janitor for Rust projects.
pub struct RustProjectJanitor;

impl RustProjectJanitor {
    fn is_cargo_folder(path: &Path) -> bool {
        path.join("Cargo.toml").exists()
    }

    fn clean_cargo_folder(path: &Path) {
        let target_folder = path.join("target");
        if !target_folder.exists() {
            return;
        }

        log::debug!("Deleting rust project '{}'", target_folder.display());
        if let Err(e) = std::fs::remove_dir_all(&target_folder) {
            log::error!(
                "Delete rust project folder '{}' failed: {e}",
                target_folder.display()
            );
        }
    }
}

impl ProjectJanitor for RustProjectJanitor {
    /// Checks if the folder is a Rust project.
    fn support(&self, path: &Path) -> bool {
        Self::is_cargo_folder(path)
    }

    /// Cleans the Rust project.
    fn clean(&self, path: &Path) {
        log::info!("Cleaning rust project '{}'", path.display());
        if Self::is_cargo_folder(path) {
            Self::clean_cargo_folder(path);
        }
    }
}

/// Implementation of a janitor for Node.js projects.
pub struct NodeJsProjectJanitor;

impl NodeJsProjectJanitor {
    fn is_project_folder(path: &Path) -> bool {
        path.join("package.json").exists()
    }

    fn clean_node_modules_folder(path: &Path) {
        Self::clean_folder(path, "node_modules");
    }

    fn clean_dist_folder(path: &Path) {
        Self::clean_folder(path, "dist");
    }

    /// Cleans a specified folder within a project.
    fn clean_folder(path: &Path, folder: &str) {
        let dist_folder = path.join(folder);
        if !dist_folder.exists() {
            return;
        }

        log::debug!("Deleting nodejs project folder '{}'", dist_folder.display());
        if let Err(e) = std::fs::remove_dir_all(&dist_folder) {
            log::error!(
                "Delete nodejs project folder '{}' failed: {e}",
                dist_folder.display()
            );
        }
    }
}

impl ProjectJanitor for NodeJsProjectJanitor {
    /// Checks if the folder is a Node.js project.
    fn support(&self, path: &Path) -> bool {
        Self::is_project_folder(path)
    }

    /// Cleans the Node.js project.
    fn clean(&self, path: &Path) {
        if Self::is_project_folder(path) {
            Self::clean_dist_folder(path);
            Self::clean_node_modules_folder(path);
        }
    }
}
