//! Configuration types for the template engine.

/// Configuration for the template engine.
#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// How to handle missing variables.
    pub missing_variable_behavior: MissingVariableBehavior,

    /// Whether to auto-escape HTML entities (for HTML output).
    pub auto_escape: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            missing_variable_behavior: MissingVariableBehavior::Strict,
            auto_escape: true,
        }
    }
}

impl EngineConfig {
    /// Create a new configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the missing variable behavior.
    pub fn with_missing_variable_behavior(mut self, behavior: MissingVariableBehavior) -> Self {
        self.missing_variable_behavior = behavior;
        self
    }

    /// Set the auto-escape behavior.
    pub fn with_auto_escape(mut self, auto_escape: bool) -> Self {
        self.auto_escape = auto_escape;
        self
    }
}

/// How to handle missing variables in templates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingVariableBehavior {
    /// Raise an error when a variable is missing (default).
    Strict,
    /// Output an empty string for missing variables.
    Empty,
    /// Preserve the original expression for missing variables.
    Preserve,
}

impl Default for MissingVariableBehavior {
    fn default() -> Self {
        Self::Strict
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = EngineConfig::default();
        assert_eq!(
            config.missing_variable_behavior,
            MissingVariableBehavior::Strict
        );
        assert!(config.auto_escape);
    }

    #[test]
    fn test_builder_pattern() {
        let config = EngineConfig::new()
            .with_missing_variable_behavior(MissingVariableBehavior::Empty)
            .with_auto_escape(false);

        assert_eq!(
            config.missing_variable_behavior,
            MissingVariableBehavior::Empty
        );
        assert!(!config.auto_escape);
    }
}
