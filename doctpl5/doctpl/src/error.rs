//! Error types for the document template engine.

use std::io;
use thiserror::Error;

/// Errors that can occur during template processing.
#[derive(Error, Debug)]
pub enum DocTemplateError {
    /// Error reading input file.
    #[error("Failed to read input file: {0}")]
    ReadFile(#[from] io::Error),

    /// Invalid DOCX archive.
    #[error("Invalid DOCX file: {0}")]
    InvalidDocx(String),

    /// ZIP archive error.
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    /// JSON parsing error.
    #[error("Invalid JSON data: {0}")]
    Json(#[from] serde_json::Error),

    /// XML template rendering error.
    #[error("Template error: {0}")]
    Template(#[from] xmljinja::TemplateError),

    /// MiniJinja rendering error.
    #[error("Render error: {0}")]
    Render(#[from] minijinja::Error),

    /// Unsupported file format.
    #[error("Unsupported file format: {0}")]
    UnsupportedFormat(String),

    /// Missing required file in DOCX archive.
    #[error("Missing required file in DOCX: {0}")]
    MissingFile(String),
}

/// Result type alias for document template operations.
pub type Result<T> = std::result::Result<T, DocTemplateError>;
