//! Tag merging for fragmented template expressions.
//!
//! This module provides functionality to merge template expressions that have been
//! fragmented across multiple XML elements by WYSIWYG editors like Microsoft Word.

mod config;
mod expression;
mod merge;

pub use config::{
    EmptyElementHandling, FormattingStrategy, MalformedExpressionBehavior, TagMergingConfig,
};
pub(crate) use merge::merge_fragmented_tags;
