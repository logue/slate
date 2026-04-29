use thiserror::Error;

/// Represents application-level errors shared across backend commands.
#[derive(Error, Debug)]
pub enum AppError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("XML parse error: {0}")]
    XmlParse(String),

    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("YAML error: {0}")]
    Yaml(String),

    #[error("No workspace open")]
    NoWorkspace,

    #[error("Item not found: id={0}")]
    NotFound(i64),

    #[error("Base64 decode error: {0}")]
    Base64(String),
}

/// Converts `AppError` into `String` for Tauri command boundaries.
impl From<AppError> for String {
    fn from(error: AppError) -> Self {
        error.to_string()
    }
}
