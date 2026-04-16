use crate::tag_merging::{MalformedExpressionBehavior, TagMergingConfig};
use std::collections::HashSet;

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

    /// Optional set of element names that are valid targets for removal.
    ///
    /// When specified, only elements matching these names can be removed
    /// during preprocessing. Supports both:
    /// - Local name matching: `"tr"` matches `<tr>`, `<w:tr>`, `<foo:tr>`
    /// - Qualified name matching: `"w:tr"` matches only `<w:tr>`
    ///
    /// If `None`, any element can be a removal target (default behavior).
    /// If `Some(empty_set)`, no elements will be removed.
    pub removal_targets: Option<HashSet<String>>,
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
