//! Error types for the template engine.

use thiserror::Error;

/// Main error type for rendering operations.
#[derive(Error, Debug)]
pub enum RenderError {
    #[error("Template syntax error: {message} at line {line}, column {column}")]
    TemplateSyntax {
        message: String,
        line: usize,
        column: usize,
    },

    #[error("Missing variable: {name}")]
    MissingVariable { name: String },

    #[error("Type error: expected {expected}, got {actual} for '{expression}'")]
    TypeError {
        expected: String,
        actual: String,
        expression: String,
    },

    #[error("Filter error: {filter}: {message}")]
    FilterError { filter: String, message: String },

    #[error("DOCX normalization error: {0}")]
    Normalization(#[from] NormalizeError),

    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("XML parsing error: {0}")]
    Xml(#[from] quick_xml::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::str::Utf8Error),

    #[error("MiniJinja error: {0}")]
    MiniJinja(#[from] minijinja::Error),

    #[error("Collection is not an array: {0}")]
    NotAnArray(String),

    #[error("Format detection error: {0}")]
    FormatError(#[from] FormatError),
}

/// Errors during XML normalization.
#[derive(Error, Debug)]
pub enum NormalizeError {
    #[error("Unclosed delimiter '{delimiter}' at position {position}")]
    UnclosedDelimiter { delimiter: String, position: usize },

    #[error("Template expression spans multiple paragraphs (not supported)")]
    CrossParagraphExpression,

    #[error("Invalid XML structure: {0}")]
    InvalidXml(String),

    #[error("XML parsing error: {0}")]
    XmlParse(#[from] quick_xml::Error),
}

/// Errors during format detection.
#[derive(Error, Debug)]
pub enum FormatError {
    #[error("Unable to detect format: {0}")]
    UnknownFormat(String),

    #[error("Invalid UTF-8 in input")]
    InvalidUtf8(#[from] std::str::Utf8Error),
}

/// Errors specific to DOCX processing.
#[derive(Error, Debug)]
pub enum DocxError {
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Missing required file in DOCX: {0}")]
    MissingFile(String),

    #[error("Invalid DOCX structure: {0}")]
    InvalidStructure(String),

    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::str::Utf8Error),
}

impl From<DocxError> for RenderError {
    fn from(err: DocxError) -> Self {
        match err {
            DocxError::Zip(e) => RenderError::Zip(e),
            DocxError::Io(e) => RenderError::Io(e),
            DocxError::MissingFile(f) => {
                RenderError::Normalization(NormalizeError::InvalidXml(format!(
                    "Missing file: {}",
                    f
                )))
            }
            DocxError::InvalidStructure(s) => {
                RenderError::Normalization(NormalizeError::InvalidXml(s))
            }
            DocxError::Utf8(e) => RenderError::Utf8(e),
        }
    }
}
