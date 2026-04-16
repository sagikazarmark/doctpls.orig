//! Error types for the template engine

use std::path::PathBuf;
use thiserror::Error;

/// Position in source text
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
    pub offset: usize,
}

impl Position {
    pub fn new(line: usize, column: usize, offset: usize) -> Self {
        Self {
            line,
            column,
            offset,
        }
    }
}

/// Error type for template operations
#[derive(Error, Debug)]
pub enum TemplateError {
    // Parsing errors
    #[error("Syntax error at line {line}, column {column}: {message}")]
    SyntaxError {
        message: String,
        line: usize,
        column: usize,
        context: String,
    },

    #[error("Unmatched delimiter '{delimiter}' at line {}, column {}", position.line, position.column)]
    UnmatchedDelimiter {
        delimiter: String,
        position: Position,
    },

    #[error("Invalid expression '{expression}': {reason}")]
    InvalidExpression { expression: String, reason: String },

    // Rendering errors
    #[error("Missing variable: {path}")]
    MissingVariable { name: String, path: String },

    #[error("Type error: expected {expected}, found {found} in {context}")]
    TypeError {
        expected: String,
        found: String,
        context: String,
    },

    #[error("Filter error in '{filter}': {message}")]
    FilterError { filter: String, message: String },

    #[error("Index {index} out of bounds for array of length {length}")]
    IndexOutOfBounds { index: i64, length: usize },

    // DOCX-specific errors
    #[error("Invalid DOCX file: {message}")]
    InvalidDocx { message: String },

    #[error("Corrupted ZIP file: {message}")]
    CorruptedZip { message: String },

    #[error("XML parse error in {file}: {message}")]
    XmlParseError { file: String, message: String },

    // I/O errors
    #[error("I/O error during {operation} on {}: {message}", path.display())]
    IoError {
        operation: String,
        path: PathBuf,
        message: String,
    },
}
