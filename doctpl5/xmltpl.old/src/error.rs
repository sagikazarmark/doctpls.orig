use thiserror::Error;

/// Errors that can occur during template rendering
#[derive(Error, Debug)]
pub enum TemplateError {
    /// XML parsing failed
    #[error("XML parsing error: {message}")]
    XmlParse { message: String },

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
    #[error("Unclosed delimiter '{delimiter}' starting at position {position}")]
    UnclosedDelimiter { delimiter: String, position: usize },
}
