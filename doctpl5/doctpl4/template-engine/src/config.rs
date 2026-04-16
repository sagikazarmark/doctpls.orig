//! Configuration options for the template engine.

use serde::{Deserialize, Serialize};

/// Configuration for the template engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Whether to run in strict mode (fail on missing variables).
    #[serde(default)]
    pub strict_mode: bool,

    /// Whether to clean up empty structures after rendering.
    #[serde(default = "default_cleanup_empty")]
    pub cleanup_empty_structures: bool,

    /// Whether to preserve formatting from the first run when merging.
    #[serde(default = "default_preserve_formatting")]
    pub preserve_formatting: bool,

    /// Custom delimiters for expressions (default: "{{" and "}}").
    #[serde(default)]
    pub expression_delimiters: Option<(String, String)>,

    /// Custom delimiters for control flow (default: "{%" and "%}").
    #[serde(default)]
    pub control_delimiters: Option<(String, String)>,

    /// Custom delimiters for comments (default: "{#" and "#}").
    #[serde(default)]
    pub comment_delimiters: Option<(String, String)>,
}

fn default_cleanup_empty() -> bool {
    true
}

fn default_preserve_formatting() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            strict_mode: false,
            cleanup_empty_structures: true,
            preserve_formatting: true,
            expression_delimiters: None,
            control_delimiters: None,
            comment_delimiters: None,
        }
    }
}

impl Config {
    /// Creates a new configuration with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a strict configuration that fails on missing variables.
    pub fn strict() -> Self {
        Self {
            strict_mode: true,
            ..Self::default()
        }
    }

    /// Sets strict mode.
    pub fn with_strict_mode(mut self, strict: bool) -> Self {
        self.strict_mode = strict;
        self
    }

    /// Sets whether to clean up empty structures.
    pub fn with_cleanup_empty(mut self, cleanup: bool) -> Self {
        self.cleanup_empty_structures = cleanup;
        self
    }

    /// Sets whether to preserve formatting when merging runs.
    pub fn with_preserve_formatting(mut self, preserve: bool) -> Self {
        self.preserve_formatting = preserve;
        self
    }

    /// Gets the expression start delimiter.
    pub fn expr_start(&self) -> &str {
        self.expression_delimiters
            .as_ref()
            .map(|(s, _)| s.as_str())
            .unwrap_or("{{")
    }

    /// Gets the expression end delimiter.
    pub fn expr_end(&self) -> &str {
        self.expression_delimiters
            .as_ref()
            .map(|(_, e)| e.as_str())
            .unwrap_or("}}")
    }

    /// Gets the control start delimiter.
    pub fn ctrl_start(&self) -> &str {
        self.control_delimiters
            .as_ref()
            .map(|(s, _)| s.as_str())
            .unwrap_or("{%")
    }

    /// Gets the control end delimiter.
    pub fn ctrl_end(&self) -> &str {
        self.control_delimiters
            .as_ref()
            .map(|(_, e)| e.as_str())
            .unwrap_or("%}")
    }

    /// Gets the comment start delimiter.
    pub fn comment_start(&self) -> &str {
        self.comment_delimiters
            .as_ref()
            .map(|(s, _)| s.as_str())
            .unwrap_or("{#")
    }

    /// Gets the comment end delimiter.
    pub fn comment_end(&self) -> &str {
        self.comment_delimiters
            .as_ref()
            .map(|(_, e)| e.as_str())
            .unwrap_or("#}")
    }
}
