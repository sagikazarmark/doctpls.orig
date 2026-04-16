use std::fmt;
use thiserror::Error;

/// Location information for error context
#[derive(Debug, Clone, Default)]
pub struct ErrorLocation {
    /// Element path like "/root/items/item"
    pub path: Option<String>,
    /// Line number (1-indexed)
    pub line: Option<usize>,
    /// Column number (1-indexed)
    pub column: Option<usize>,
    /// Surrounding text context
    pub context: Option<String>,
}

impl ErrorLocation {
    /// Create an error location with only line and column
    #[must_use]
    pub fn at_position(line: usize, column: usize) -> Self {
        Self {
            line: Some(line),
            column: Some(column),
            ..Default::default()
        }
    }

    /// Create an error location with context
    #[must_use]
    pub fn with_context(mut self, context: String) -> Self {
        self.context = Some(context);
        self
    }

    /// Create an error location with path
    #[must_use]
    pub fn with_path(mut self, path: String) -> Self {
        self.path = Some(path);
        self
    }
}

impl fmt::Display for ErrorLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();

        if let Some(ref path) = self.path {
            parts.push(format!("path: {path}"));
        }

        if let (Some(line), Some(col)) = (self.line, self.column) {
            parts.push(format!("line {line}, column {col}"));
        } else if let Some(line) = self.line {
            parts.push(format!("line {line}"));
        }

        if parts.is_empty() {
            write!(f, "unknown location")
        } else {
            write!(f, "{}", parts.join(", "))
        }
    }
}

/// Format location for error messages
fn format_location(location: &Option<ErrorLocation>) -> String {
    match location {
        Some(loc) => loc.to_string(),
        None => "unknown location".to_string(),
    }
}

/// Errors that can occur during template rendering
#[derive(Error, Debug)]
pub enum TemplateError {
    /// XML parsing failed
    #[error("XML parsing error at {}: {message}", format_location(.location))]
    XmlParse {
        message: String,
        location: Option<ErrorLocation>,
    },

    /// Template syntax error
    #[error("Template syntax error: {message}")]
    TemplateSyntax { message: String },

    /// Missing variable in strict mode
    #[error("Missing variable: {name}")]
    MissingVariable { name: String },

    /// `MiniJinja` rendering error
    #[error("Render error: {0}")]
    Render(#[from] minijinja::Error),

    /// Unclosed template delimiter
    #[error("Unclosed delimiter '{delimiter}' at {}", format_location(.location))]
    UnclosedDelimiter {
        delimiter: String,
        position: usize,
        location: Option<ErrorLocation>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_location_display_line_column() {
        let loc = ErrorLocation::at_position(10, 5);
        assert_eq!(loc.to_string(), "line 10, column 5");
    }

    #[test]
    fn error_location_display_with_path() {
        let loc = ErrorLocation::at_position(10, 5).with_path("/root/item".to_string());
        assert_eq!(loc.to_string(), "path: /root/item, line 10, column 5");
    }

    #[test]
    fn error_location_display_empty() {
        let loc = ErrorLocation::default();
        assert_eq!(loc.to_string(), "unknown location");
    }

    #[test]
    fn xml_parse_error_with_location() {
        let err = TemplateError::XmlParse {
            message: "unexpected end of input".to_string(),
            location: Some(ErrorLocation::at_position(5, 10)),
        };
        let msg = err.to_string();
        assert!(msg.contains("line 5"));
        assert!(msg.contains("column 10"));
        assert!(msg.contains("unexpected end of input"));
    }

    #[test]
    fn xml_parse_error_without_location() {
        let err = TemplateError::XmlParse {
            message: "invalid xml".to_string(),
            location: None,
        };
        let msg = err.to_string();
        assert!(msg.contains("unknown location"));
        assert!(msg.contains("invalid xml"));
    }

    #[test]
    fn unclosed_delimiter_with_location() {
        let err = TemplateError::UnclosedDelimiter {
            delimiter: "{{".to_string(),
            position: 42,
            location: Some(ErrorLocation::at_position(3, 15)),
        };
        let msg = err.to_string();
        assert!(msg.contains("{{"));
        assert!(msg.contains("line 3"));
        assert!(msg.contains("column 15"));
    }
}
