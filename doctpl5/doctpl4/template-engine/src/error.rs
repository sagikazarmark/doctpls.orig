//! Error types for the template engine.

use thiserror::Error;

/// Main error type for template engine operations.
#[derive(Error, Debug)]
pub enum TemplateError {
    /// An unclosed delimiter was found in the template.
    #[error("Unclosed delimiter at position {position}: {context}")]
    UnclosedDelimiter {
        /// Position in the text where the unclosed delimiter starts.
        position: usize,
        /// Surrounding context for debugging.
        context: String,
    },

    /// A syntax error in the template.
    #[error("Template syntax error: {message}")]
    SyntaxError {
        /// Description of the syntax error.
        message: String,
        /// Surrounding context for debugging.
        context: String,
    },

    /// A required variable is missing from the data.
    #[error("Missing variable: {name}")]
    MissingVariable {
        /// Name of the missing variable.
        name: String,
    },

    /// The DOCX file is invalid or corrupted.
    #[error("Invalid DOCX: {reason}")]
    InvalidDocx {
        /// Reason why the DOCX is invalid.
        reason: String,
    },

    /// An error occurred during ZIP operations.
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    /// An error occurred during XML parsing.
    #[error("XML error: {0}")]
    Xml(#[from] quick_xml::Error),

    /// An error occurred during XML attribute parsing.
    #[error("XML attribute error: {0}")]
    XmlAttr(#[from] quick_xml::events::attributes::AttrError),

    /// An error occurred during template rendering.
    #[error("Render error: {0}")]
    Render(#[from] minijinja::Error),

    /// An error occurred during JSON parsing.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// An I/O error occurred.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// UTF-8 decoding error.
    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::str::Utf8Error),

    /// String conversion error.
    #[error("String conversion error: {0}")]
    FromUtf8(#[from] std::string::FromUtf8Error),
}

/// Result type alias for template operations.
pub type Result<T> = std::result::Result<T, TemplateError>;

impl TemplateError {
    /// Creates an UnclosedDelimiter error with context extraction.
    pub fn unclosed_delimiter(text: &str, position: usize, window: usize) -> Self {
        let start = position.saturating_sub(window);
        let end = (position + window).min(text.len());
        let context = text[start..end].to_string();
        Self::UnclosedDelimiter { position, context }
    }

    /// Creates a SyntaxError with context extraction.
    pub fn syntax_error(message: impl Into<String>, text: &str, position: usize) -> Self {
        let start = position.saturating_sub(30);
        let end = (position + 30).min(text.len());
        let context = text[start..end].to_string();
        Self::SyntaxError {
            message: message.into(),
            context,
        }
    }

    /// Creates an InvalidDocx error.
    pub fn invalid_docx(reason: impl Into<String>) -> Self {
        Self::InvalidDocx {
            reason: reason.into(),
        }
    }
}
