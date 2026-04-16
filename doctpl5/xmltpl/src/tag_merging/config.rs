/// Configuration for merging fragmented template expressions across sibling elements.
///
/// WYSIWYG editors like Microsoft Word often split template syntax across multiple XML
/// elements due to formatting, spell-check, or editing history. This configuration
/// enables automatic detection and merging of such fragmented expressions.
///
/// # Example
///
/// ```rust,no_run
/// use xml_template::TagMergingConfig;
///
/// // For Microsoft Word DOCX documents
/// let config = TagMergingConfig::word();
///
/// // For custom XML schemas
/// let config = TagMergingConfig::new("text", "span")
///     .with_namespace("http://example.com/schema");
/// ```
#[derive(Debug, Clone)]
pub struct TagMergingConfig {
    /// Element name containing text content to be merged.
    ///
    /// For Word DOCX: `"t"` (the `w:t` element)
    pub text_element: String,

    /// Element name that wraps text and should be merged with siblings.
    ///
    /// For Word DOCX: `"r"` (the `w:r` run element)
    pub merge_element: String,

    /// Optional namespace URI to match. If `None`, matches any namespace.
    ///
    /// For Word DOCX: `Some("http://schemas.openxmlformats.org/wordprocessingml/2006/main")`
    pub namespace: Option<String>,

    /// Strategy for handling formatting/properties when merging elements.
    pub formatting_strategy: FormattingStrategy,

    /// Element names that can appear between merge targets without breaking the merge.
    /// These elements are preserved in place.
    ///
    /// For Word DOCX: `bookmarkStart`, `bookmarkEnd`, `commentRangeStart`, etc.
    pub passthrough_elements: Vec<String>,

    /// What to do with elements that become empty after merging.
    pub empty_element_handling: EmptyElementHandling,
}

/// Strategy for handling formatting/properties when merging elements.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FormattingStrategy {
    /// Keep formatting from the first element in the merge (default).
    #[default]
    KeepFirst,

    /// Keep formatting from the element containing the opening delimiter (`{{` or `{%`).
    KeepOpener,

    /// Remove all formatting from the merged region.
    RemoveAll,
}

/// How to handle elements that become empty after text is merged out of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EmptyElementHandling {
    /// Leave empty elements in place (safer, preserves document structure).
    #[default]
    LeaveEmpty,

    /// Remove elements that become empty after merging.
    Remove,
}

/// Behavior when encountering malformed expressions during tag merging.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MalformedExpressionBehavior {
    /// Return an error and stop processing (default).
    #[default]
    Error,

    /// Skip the malformed region and continue processing.
    Skip,
}

impl TagMergingConfig {
    /// Creates a configuration suitable for Microsoft Word DOCX documents.
    ///
    /// This handles Word's tendency to fragment text across multiple `<w:r>` runs
    /// due to spell-check, formatting changes, revision tracking, etc.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use xml_template::{XmlTemplateEngine, Options, TagMergingConfig};
    /// use minijinja::Environment;
    ///
    /// let env = Environment::new();
    /// let options = Options {
    ///     tag_merging: Some(TagMergingConfig::word()),
    ///     ..Default::default()
    /// };
    /// let engine = XmlTemplateEngine::with_options(&env, options);
    /// ```
    pub fn word() -> Self {
        Self {
            text_element: "t".to_string(),
            merge_element: "r".to_string(),
            namespace: Some(
                "http://schemas.openxmlformats.org/wordprocessingml/2006/main".to_string(),
            ),
            formatting_strategy: FormattingStrategy::KeepFirst,
            passthrough_elements: vec![
                "bookmarkStart".to_string(),
                "bookmarkEnd".to_string(),
                "commentRangeStart".to_string(),
                "commentRangeEnd".to_string(),
                "proofErr".to_string(),
            ],
            empty_element_handling: EmptyElementHandling::LeaveEmpty,
        }
    }

    /// Creates a new configuration with the specified text and merge elements.
    ///
    /// Uses defaults for other options:
    /// - No namespace filtering
    /// - `FormattingStrategy::KeepFirst`
    /// - No passthrough elements
    /// - `EmptyElementHandling::LeaveEmpty`
    pub fn new(text_element: impl Into<String>, merge_element: impl Into<String>) -> Self {
        Self {
            text_element: text_element.into(),
            merge_element: merge_element.into(),
            namespace: None,
            formatting_strategy: FormattingStrategy::default(),
            passthrough_elements: Vec::new(),
            empty_element_handling: EmptyElementHandling::default(),
        }
    }

    /// Sets the namespace URI to match.
    pub fn with_namespace(mut self, namespace: impl Into<String>) -> Self {
        self.namespace = Some(namespace.into());
        self
    }

    /// Sets the formatting strategy.
    pub fn with_formatting_strategy(mut self, strategy: FormattingStrategy) -> Self {
        self.formatting_strategy = strategy;
        self
    }

    /// Sets the passthrough elements.
    pub fn with_passthrough_elements(mut self, elements: Vec<String>) -> Self {
        self.passthrough_elements = elements;
        self
    }

    /// Sets the empty element handling.
    pub fn with_empty_element_handling(mut self, handling: EmptyElementHandling) -> Self {
        self.empty_element_handling = handling;
        self
    }
}

impl Default for TagMergingConfig {
    fn default() -> Self {
        Self::new("t", "r")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_config_has_correct_elements() {
        let config = TagMergingConfig::word();
        assert_eq!(config.text_element, "t");
        assert_eq!(config.merge_element, "r");
    }

    #[test]
    fn word_config_has_correct_namespace() {
        let config = TagMergingConfig::word();
        assert_eq!(
            config.namespace,
            Some("http://schemas.openxmlformats.org/wordprocessingml/2006/main".to_string())
        );
    }

    #[test]
    fn word_config_has_passthrough_elements() {
        let config = TagMergingConfig::word();
        assert!(config
            .passthrough_elements
            .contains(&"bookmarkStart".to_string()));
        assert!(config
            .passthrough_elements
            .contains(&"bookmarkEnd".to_string()));
        assert!(config
            .passthrough_elements
            .contains(&"commentRangeStart".to_string()));
        assert!(config
            .passthrough_elements
            .contains(&"commentRangeEnd".to_string()));
    }

    #[test]
    fn word_config_uses_safe_defaults() {
        let config = TagMergingConfig::word();
        assert_eq!(config.formatting_strategy, FormattingStrategy::KeepFirst);
        assert_eq!(
            config.empty_element_handling,
            EmptyElementHandling::LeaveEmpty
        );
    }

    #[test]
    fn new_creates_config_with_custom_elements() {
        let config = TagMergingConfig::new("text", "span");
        assert_eq!(config.text_element, "text");
        assert_eq!(config.merge_element, "span");
        assert_eq!(config.namespace, None);
    }

    #[test]
    fn builder_pattern_works() {
        let config = TagMergingConfig::new("text", "span")
            .with_namespace("http://example.com")
            .with_formatting_strategy(FormattingStrategy::RemoveAll)
            .with_passthrough_elements(vec!["marker".to_string()])
            .with_empty_element_handling(EmptyElementHandling::Remove);

        assert_eq!(config.namespace, Some("http://example.com".to_string()));
        assert_eq!(config.formatting_strategy, FormattingStrategy::RemoveAll);
        assert_eq!(config.passthrough_elements, vec!["marker".to_string()]);
        assert_eq!(config.empty_element_handling, EmptyElementHandling::Remove);
    }

    #[test]
    fn default_uses_word_like_elements() {
        let config = TagMergingConfig::default();
        assert_eq!(config.text_element, "t");
        assert_eq!(config.merge_element, "r");
        assert_eq!(config.namespace, None);
    }
}
