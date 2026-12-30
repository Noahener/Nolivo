#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("not found: {0}")]
    NotFound(String),
    /// Rejected input. The value is a stable code the UI can translate.
    #[error("invalid input: {0}")]
    Invalid(&'static str),
    /// A backup or restore step failed. The value is a stable code.
    #[error("backup or restore failed: {0}")]
    Backup(&'static str),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("this archive was created by a newer version of Nolivo (schema {0})")]
    NewerSchema(i64),
}

impl Error {
    /// Stable, content-free code for the UI. Never includes user data.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Db(_) => "database",
            Error::NotFound(_) => "not_found",
            Error::Invalid(code) | Error::Backup(code) => code,
            Error::Io(_) => "file_error",
            Error::NewerSchema(_) => "newer_schema",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
