#[derive(Debug, thiserror::Error)]
pub enum MyError {
    #[error("database error: {0}")]
    DbError(#[from] sea_orm::DbErr),
    #[error("io error: {0}")]
    IOError(#[from] std::io::Error),
    #[error("tauri error: {0}")]
    TauriErr(#[from] tauri::Error),
    #[error("validation error: {0}")]
    Validation(String),
    /// Gegenstelle nicht erreichbar (keine Verbindung/Zeitüberschreitung).
    #[error("offline: {0}")]
    Offline(String),
}

impl serde::Serialize for MyError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
