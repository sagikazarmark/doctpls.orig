//! Error types for the template engine.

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

impl Default for Position {
    fn default() -> Self {
        Self {
            line: 1,
            column: 1,
            offset: 0,
        }
    }
}

/// All possible errors from the template engine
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
    UnmatchedDelimiter { delimiter: String, position: Position },

    #[error("Invalid expression '{expression}': {reason}")]
    InvalidExpression { expression: String, reason: String },

    #[error("Unexpected token '{token}' at line {line}, column {column}")]
    UnexpectedToken {
        token: String,
        line: usize,
        column: usize,
    },

    #[error("Unexpected end of input")]
    UnexpectedEof,

    // Rendering errors
    #[error("Missing variable '{path}'")]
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

    #[error("Unknown filter '{name}'")]
    UnknownFilter { name: String },

    #[error("Division by zero")]
    DivisionByZero,

    // DOCX-specific errors
    #[error("Invalid DOCX file: {message}")]
    InvalidDocx { message: String },

    #[error("Corrupted ZIP archive: {message}")]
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

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON parse error: {0}")]
    JsonError(#[from] serde_json::Error),
}

/// Result type for template operations
pub type Result<T> = std::result::Result<T, TemplateError>;

impl TemplateError {
    /// Create a syntax error with context
    pub fn syntax_error(message: impl Into<String>, line: usize, column: usize, context: impl Into<String>) -> Self {
        Self::SyntaxError {
            message: message.into(),
            line,
            column,
            context: context.into(),
        }
    }

    /// Create a missing variable error
    pub fn missing_variable(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self::MissingVariable {
            name: name.into(),
            path: path.into(),
        }
    }

    /// Create a type error
    pub fn type_error(expected: impl Into<String>, found: impl Into<String>, context: impl Into<String>) -> Self {
        Self::TypeError {
            expected: expected.into(),
            found: found.into(),
            context: context.into(),
        }
    }

    /// Create a filter error
    pub fn filter_error(filter: impl Into<String>, message: impl Into<String>) -> Self {
        Self::FilterError {
            filter: filter.into(),
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_position_default() {
        let pos = Position::default();
        assert_eq!(pos.line, 1);
        assert_eq!(pos.column, 1);
        assert_eq!(pos.offset, 0);
    }

    #[test]
    fn test_syntax_error_display() {
        let err = TemplateError::syntax_error("unexpected token", 5, 10, "{{ foo ");
        assert!(err.to_string().contains("line 5"));
        assert!(err.to_string().contains("column 10"));
    }

    #[test]
    fn test_missing_variable_display() {
        let err = TemplateError::missing_variable("email", "user.email");
        assert!(err.to_string().contains("user.email"));
    }
}
