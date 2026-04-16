use crate::tag_merging::{MalformedExpressionBehavior, TagMergingConfig};

/// Configuration options for the template engine
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// How to handle missing variables
    pub missing_variable: MissingVariableBehavior,

    /// Configuration for merging fragmented template expressions.
    /// If `None`, tag merging is disabled.
    pub tag_merging: Option<TagMergingConfig>,

    /// Behavior when encountering malformed expressions during tag merging.
    pub malformed_expression: MalformedExpressionBehavior,
}

/// Behavior when a variable is not found in data
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MissingVariableBehavior {
    /// Return an error (default)
    #[default]
    Strict,
    /// Replace with empty string
    Empty,
    /// Preserve the original expression in output
    Preserve,
}
