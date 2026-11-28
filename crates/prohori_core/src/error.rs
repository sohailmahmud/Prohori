use std::path::PathBuf;

/// Engine-level errors. Per-entry problems during a scan are *not* errors;
/// they are recorded as [`crate::ScanIssue`]s and the scan continues.
#[derive(Debug, thiserror::Error)]
pub enum ProhoriError {
    #[error("scan root must be an absolute path: {0}")]
    RootNotAbsolute(PathBuf),
    #[error("scan root does not exist: {0}")]
    RootNotFound(PathBuf),
    #[error("scan root is not a directory: {0}")]
    RootNotDirectory(PathBuf),
    #[error("permission denied reading scan root: {0}")]
    RootPermissionDenied(PathBuf),
    #[error("invalid scan options: {0}")]
    InvalidOptions(String),
    #[error("database error: {0}")]
    Database(String),
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("record not found: {0}")]
    NotFound(String),
    #[error("engine not initialised")]
    NotInitialised,
}

pub type Result<T> = std::result::Result<T, ProhoriError>;
