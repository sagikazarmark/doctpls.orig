# Tag Merging Implementation Plan

## 1. Overview

### 1.1 Problem Statement

WYSIWYG editors like Microsoft Word fragment text across multiple XML elements. When a user types `{{ customer.name }}`, the editor may store it as:

```xml
<w:p>
  <w:r><w:t>{{</w:t></w:r>
  <w:r><w:rPr><w:b/></w:rPr><w:t> cust</w:t></w:r>
  <w:r><w:t>omer.name }}</w:t></w:r>
</w:p>
```

MiniJinja cannot parse this - it sees three separate text fragments instead of one expression.

### 1.2 Solution

Add a **configurable tag merging** preprocessing step that detects template expressions spanning multiple sibling elements and merges them into a single element.

### 1.3 Design Goals

- **Generic**: Works with any XML schema, not hard-coded to Word
- **Configurable**: Users specify element names, namespaces, and behavior
- **Opt-in**: Disabled by default, enabled via configuration
- **Word-compatible**: Provides convenience constructor for Word DOCX support

---

## 2. Public API

### 2.1 Configuration Types

```rust
/// Configuration for merging fragmented template expressions across sibling elements.
///
/// This handles cases where WYSIWYG editors (like Microsoft Word) split template
/// syntax across multiple XML elements due to formatting, spell-check, or editing.
#[derive(Debug, Clone)]
pub struct TagMergingConfig {
    /// Element name containing text content to be merged.
    /// For Word DOCX: "t" (the w:t element)
    pub text_element: String,

    /// Element name that wraps text and should be merged with siblings.
    /// For Word DOCX: "r" (the w:r run element)
    pub merge_element: String,

    /// Optional namespace URI to match. If None, matches any namespace.
    /// For Word DOCX: Some("http://schemas.openxmlformats.org/wordprocessingml/2006/main")
    pub namespace: Option<String>,

    /// Strategy for handling formatting/properties when merging elements.
    pub formatting_strategy: FormattingStrategy,

    /// Element names that can appear between merge targets without breaking the merge.
    /// These elements are preserved in place.
    /// For Word DOCX: bookmarkStart, bookmarkEnd, commentRangeStart, commentRangeEnd, etc.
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

    /// Keep formatting from the element containing the opening delimiter ({{ or {%).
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
```

### 2.2 Convenience Constructors

```rust
impl TagMergingConfig {
    /// Creates a configuration suitable for Microsoft Word DOCX documents.
    ///
    /// This handles Word's tendency to fragment text across multiple <w:r> runs
    /// due to spell-check, formatting changes, revision tracking, etc.
    pub fn word() -> Self {
        Self {
            text_element: "t".to_string(),
            merge_element: "r".to_string(),
            namespace: Some(
                "http://schemas.openxmlformats.org/wordprocessingml/2006/main".to_string()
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
    /// Uses defaults for other options.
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

    /// Builder method to set the namespace.
    pub fn with_namespace(mut self, namespace: impl Into<String>) -> Self {
        self.namespace = Some(namespace.into());
        self
    }

    /// Builder method to set the formatting strategy.
    pub fn with_formatting_strategy(mut self, strategy: FormattingStrategy) -> Self {
        self.formatting_strategy = strategy;
        self
    }

    /// Builder method to add passthrough elements.
    pub fn with_passthrough_elements(mut self, elements: Vec<String>) -> Self {
        self.passthrough_elements = elements;
        self
    }

    /// Builder method to set empty element handling.
    pub fn with_empty_element_handling(mut self, handling: EmptyElementHandling) -> Self {
        self.empty_element_handling = handling;
        self
    }
}
```

### 2.3 Integration with Options

```rust
/// Configuration options for the template engine.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// How to handle missing variables.
    pub missing_variable: MissingVariableBehavior,

    /// Configuration for merging fragmented template expressions.
    /// If None, tag merging is disabled.
    pub tag_merging: Option<TagMergingConfig>,

    /// Behavior when encountering malformed expressions during tag merging.
    pub malformed_expression: MalformedExpressionBehavior,
}
```

### 2.4 Usage Examples

```rust
use xml_template::{XmlTemplateEngine, Options, TagMergingConfig};
use minijinja::Environment;

// Example 1: Word DOCX support
let env = Environment::new();
let options = Options {
    tag_merging: Some(TagMergingConfig::word()),
    ..Default::default()
};
let engine = XmlTemplateEngine::with_options(&env, options);

// Example 2: Custom XML schema
let options = Options {
    tag_merging: Some(
        TagMergingConfig::new("text", "span")
            .with_namespace("http://example.com/schema")
            .with_formatting_strategy(FormattingStrategy::RemoveAll)
    ),
    ..Default::default()
};

// Example 3: Disabled (default)
let options = Options::default(); // tag_merging is None
```

---

## 3. Algorithm

### 3.1 High-Level Flow

```
XML Input
    │
    ▼
┌─────────────────────────────────────────────────────────┐
│  Tag Merging (if configured)                             │
│    1. Find parent elements containing merge elements     │
│    2. For each parent:                                   │
│       a. Collect text from all text elements             │
│       b. Find expressions spanning multiple elements     │
│       c. Merge text into first element                   │
│       d. Clear/remove subsequent elements                │
└─────────────────────────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────────────────────────┐
│  Existing Pipeline                                       │
│    1. Preprocess (mark control-only elements)            │
│    2. MiniJinja render                                   │
│    3. Postprocess (remove marked elements)               │
└─────────────────────────────────────────────────────────┘
    │
    ▼
XML Output
```

### 3.2 Detailed Algorithm

```rust
/// Information about a merge element and its text content
struct MergeElementInfo {
    /// NodeId of the merge element (e.g., <w:r>)
    node_id: NodeId,
    /// Combined text from all text elements within this merge element
    text: String,
    /// Start offset in the concatenated parent text
    start_offset: usize,
    /// End offset (exclusive) in the concatenated parent text
    end_offset: usize,
    /// NodeIds of text elements within this merge element
    text_element_ids: Vec<NodeId>,
}

/// A template expression that may span multiple merge elements
struct SpanningExpression {
    /// Start offset in concatenated text
    start: usize,
    /// End offset (exclusive) in concatenated text
    end: usize,
    /// Indices into the MergeElementInfo vec for elements this expression spans
    element_indices: Vec<usize>,
    /// The delimiter type ({{ }}, {% %}, or {# #})
    delimiter_type: DelimiterType,
}

fn merge_fragmented_tags(tree: &mut XmlTree, config: &TagMergingConfig) -> Result<(), TemplateError> {
    // Find all elements that could be parents of merge elements
    // (elements that contain merge_element children)
    let parent_candidates = find_parent_candidates(tree, config);

    for parent_id in parent_candidates {
        merge_within_parent(tree, parent_id, config)?;
    }

    Ok(())
}

fn merge_within_parent(
    tree: &mut XmlTree,
    parent_id: NodeId,
    config: &TagMergingConfig
) -> Result<(), TemplateError> {
    // Step 1: Collect merge elements and their text
    let merge_elements = collect_merge_elements(tree, parent_id, config);

    if merge_elements.is_empty() {
        return Ok(());
    }

    // Step 2: Concatenate all text
    let full_text: String = merge_elements.iter()
        .map(|e| e.text.as_str())
        .collect();

    // Step 3: Find template expressions
    let expressions = find_expressions(&full_text)?;

    // Step 4: Filter to expressions spanning multiple elements
    let spanning: Vec<SpanningExpression> = expressions
        .into_iter()
        .filter(|e| e.element_indices.len() > 1)
        .collect();

    // Step 5: Merge each spanning expression
    for expr in spanning {
        merge_expression(tree, &merge_elements, &expr, config)?;
    }

    Ok(())
}

fn collect_merge_elements(
    tree: &XmlTree,
    parent_id: NodeId,
    config: &TagMergingConfig
) -> Vec<MergeElementInfo> {
    let mut result = Vec::new();
    let mut offset = 0;

    for child_id in tree.children(parent_id) {
        // Check if this is a merge element (matching name and optional namespace)
        if is_merge_element(tree, child_id, config) {
            // Collect text from all text elements within
            let text = collect_text_from_text_elements(tree, child_id, config);
            let text_element_ids = find_text_element_ids(tree, child_id, config);

            let len = text.len();
            result.push(MergeElementInfo {
                node_id: child_id,
                text,
                start_offset: offset,
                end_offset: offset + len,
                text_element_ids,
            });
            offset += len;
        } else if is_passthrough_element(tree, child_id, config) {
            // Skip passthrough elements - they don't contribute text
            // but don't break the merge chain
            continue;
        } else {
            // Non-merge, non-passthrough element breaks the chain
            // Process what we have so far, then reset
            // (This is a simplification - may need refinement)
        }
    }

    result
}

fn merge_expression(
    tree: &mut XmlTree,
    elements: &[MergeElementInfo],
    expr: &SpanningExpression,
    config: &TagMergingConfig,
) -> Result<(), TemplateError> {
    let first_idx = expr.element_indices[0];
    let first_element = &elements[first_idx];

    // Build merged text for this expression
    let mut merged_text = String::new();
    for &idx in &expr.element_indices {
        let elem = &elements[idx];

        // Calculate which portion of this element's text is part of the expression
        let local_start = expr.start.saturating_sub(elem.start_offset);
        let local_end = (expr.end - elem.start_offset).min(elem.text.len());

        if local_start < local_end {
            merged_text.push_str(&elem.text[local_start..local_end]);
        }
    }

    // Update first element with merged text
    // (Need to handle partial overlap - text before expr.start in first element)
    update_text_element(tree, first_element, expr, &merged_text, config)?;

    // Clear text from subsequent elements (or remove based on config)
    for &idx in &expr.element_indices[1..] {
        let elem = &elements[idx];
        clear_or_remove_element(tree, elem, expr, config)?;
    }

    Ok(())
}
```

### 3.3 Expression Detection

Must handle:
- Nested braces: `{{ items | default([]) }}`
- String literals: `{{ "hello }}" }}`
- Control tags: `{% for item in items %}`
- Comments: `{# comment #}`

```rust
fn find_expressions(text: &str) -> Result<Vec<SpanningExpression>, TemplateError> {
    let mut expressions = Vec::new();
    let mut pos = 0;

    while pos < text.len() {
        // Look for opening delimiters: {{, {%, {#
        if let Some((offset, delimiter_type)) = find_opening_delimiter(&text[pos..]) {
            let abs_start = pos + offset;

            // Find matching closing delimiter
            let close_pattern = match delimiter_type {
                DelimiterType::Expression => "}}",
                DelimiterType::Control => "%}",
                DelimiterType::Comment => "#}",
            };

            let search_start = abs_start + 2;
            match find_closing_delimiter(&text[search_start..], close_pattern) {
                Some(end_rel) => {
                    let abs_end = search_start + end_rel + 2;
                    expressions.push(SpanningExpression {
                        start: abs_start,
                        end: abs_end,
                        element_indices: vec![], // Filled in by caller
                        delimiter_type,
                    });
                    pos = abs_end;
                }
                None => {
                    return Err(TemplateError::UnclosedDelimiter {
                        delimiter: text[abs_start..abs_start+2].to_string(),
                        position: abs_start,
                    });
                }
            }
        } else {
            break;
        }
    }

    Ok(expressions)
}

fn find_closing_delimiter(text: &str, pattern: &str) -> Option<usize> {
    let mut in_string = false;
    let mut string_char = ' ';
    let mut brace_depth = 0;
    let chars: Vec<char> = text.chars().collect();
    let mut pos = 0;

    while pos < chars.len() {
        let ch = chars[pos];

        // Handle string literals
        if !in_string && (ch == '"' || ch == '\'') {
            in_string = true;
            string_char = ch;
            pos += 1;
            continue;
        }

        if in_string {
            if ch == '\\' && pos + 1 < chars.len() {
                pos += 2; // Skip escaped character
                continue;
            }
            if ch == string_char {
                in_string = false;
            }
            pos += 1;
            continue;
        }

        // Track nested braces/brackets
        match ch {
            '(' | '[' | '{' => brace_depth += 1,
            ')' | ']' | '}' if brace_depth > 0 => brace_depth -= 1,
            _ => {}
        }

        // Only match closing delimiter at depth 0
        if brace_depth == 0 {
            let remaining: String = chars[pos..].iter().collect();
            if remaining.starts_with(pattern) {
                return Some(pos);
            }
        }

        pos += 1;
    }

    None
}
```

---

## 4. Project Structure Changes

### 4.1 New Files

```
src/
├── tag_merging/
│   ├── mod.rs           # Module exports
│   ├── config.rs        # TagMergingConfig, FormattingStrategy, etc.
│   ├── merge.rs         # Core merging algorithm
│   └── expression.rs    # Expression detection (find_expressions, find_closing_delimiter)
```

### 4.2 Modified Files

```
src/
├── lib.rs               # Export new types
├── options.rs           # Add TagMergingConfig to Options
├── engine.rs            # Call tag merging before preprocess
├── error.rs             # Add any new error variants if needed
```

---

## 5. Test Plan

### 5.1 Test Fixture Structure

```
tests/fixtures/tag_merging/
├── basic_merge/
│   ├── template.xml     # Fragmented {{ name }}
│   ├── data.json
│   └── expected.xml
├── multiple_expressions/
│   ├── template.xml     # Multiple fragmented expressions in one parent
│   ├── data.json
│   └── expected.xml
├── nested_braces/
│   ├── template.xml     # {{ items | default([]) }} fragmented
│   ├── data.json
│   └── expected.xml
├── string_literals/
│   ├── template.xml     # {{ "hello }}" }} fragmented
│   ├── data.json
│   └── expected.xml
├── control_tags/
│   ├── template.xml     # {% for %} fragmented
│   ├── data.json
│   └── expected.xml
├── passthrough_elements/
│   ├── template.xml     # Bookmark markers between runs
│   ├── data.json
│   └── expected.xml
├── formatting_keep_first/
│   ├── template.xml     # Runs with different formatting
│   ├── data.json
│   └── expected.xml
├── no_merge_needed/
│   ├── template.xml     # Expression in single element
│   ├── data.json
│   └── expected.xml
├── mixed_content/
│   ├── template.xml     # Some expressions fragmented, some not
│   ├── data.json
│   └── expected.xml
├── empty_element_leave/
│   ├── template.xml     # Verify empty elements left in place
│   ├── data.json
│   └── expected.xml
├── empty_element_remove/
│   ├── template.xml     # Verify empty elements removed (with config)
│   ├── data.json
│   ├── config.json      # Specifies EmptyElementHandling::Remove
│   └── expected.xml
├── word_namespace/
│   ├── template.xml     # Word DOCX-style with w: prefix
│   ├── data.json
│   └── expected.xml
├── custom_namespace/
│   ├── template.xml     # Custom namespace
│   ├── data.json
│   └── expected.xml
├── extreme_fragmentation/
│   ├── template.xml     # Character-by-character fragmentation
│   ├── data.json
│   └── expected.xml
└── malformed_skip/
    ├── template.xml     # Unclosed delimiter with Skip behavior
    ├── data.json
    ├── config.json      # Specifies MalformedExpressionBehavior::Skip
    └── expected.xml
```

### 5.2 Test Categories

| Category | Tests | Description |
|----------|-------|-------------|
| Basic Merge | 3 | Simple expression, multiple expressions, no merge needed |
| Complex Expressions | 3 | Nested braces, string literals, control tags |
| Passthrough | 2 | Bookmark/comment markers between elements |
| Formatting | 3 | KeepFirst, KeepOpener, RemoveAll strategies |
| Empty Handling | 2 | LeaveEmpty vs Remove |
| Namespace | 2 | Word namespace, custom namespace |
| Edge Cases | 3 | Extreme fragmentation, mixed content, malformed |
| **Total** | **18** | |

### 5.3 Unit Tests

```rust
#[cfg(test)]
mod tests {
    // Expression detection
    mod find_expressions {
        #[test] fn simple_expression() { }
        #[test] fn multiple_expressions() { }
        #[test] fn nested_braces() { }
        #[test] fn string_with_delimiter() { }
        #[test] fn control_tag() { }
        #[test] fn comment() { }
        #[test] fn unclosed_returns_error() { }
    }

    // Element matching
    mod element_matching {
        #[test] fn matches_by_local_name() { }
        #[test] fn matches_with_namespace() { }
        #[test] fn ignores_wrong_namespace() { }
        #[test] fn passthrough_element_recognized() { }
    }

    // Merge logic
    mod merge_expression {
        #[test] fn merges_two_elements() { }
        #[test] fn merges_many_elements() { }
        #[test] fn preserves_surrounding_text() { }
        #[test] fn handles_partial_overlap() { }
    }

    // Config
    mod config {
        #[test] fn word_config_values() { }
        #[test] fn builder_pattern() { }
        #[test] fn default_values() { }
    }
}
```

---

## 6. Implementation Phases

### Phase 1: Core Infrastructure
- [ ] Create `src/tag_merging/` module structure
- [ ] Implement `TagMergingConfig` and related types in `config.rs`
- [ ] Add to `Options` struct
- [ ] Export from `lib.rs`
- [ ] Unit tests for config

### Phase 2: Expression Detection
- [ ] Implement `find_expressions()` in `expression.rs`
- [ ] Implement `find_closing_delimiter()` with proper nesting/string handling
- [ ] Unit tests for expression detection
- [ ] Error handling for unclosed delimiters

### Phase 3: Merge Algorithm
- [ ] Implement `merge_fragmented_tags()` in `merge.rs`
- [ ] Implement `collect_merge_elements()`
- [ ] Implement `merge_expression()`
- [ ] Handle `FormattingStrategy`
- [ ] Handle `EmptyElementHandling`
- [ ] Handle passthrough elements

### Phase 4: Integration
- [ ] Call tag merging from `engine.rs` before preprocess
- [ ] Handle `MalformedExpressionBehavior`
- [ ] Integration tests with fixtures

### Phase 5: Word Support & Polish
- [ ] Implement `TagMergingConfig::word()` convenience constructor
- [ ] Word-specific fixtures with `w:` namespace
- [ ] Documentation
- [ ] Edge case testing

---

## 7. Example Test Fixtures

### 7.1 basic_merge

**template.xml:**
```xml
<root xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:r><w:t>Hello </w:t></w:r>
    <w:r><w:t>{{</w:t></w:r>
    <w:r><w:t> na</w:t></w:r>
    <w:r><w:t>me }}</w:t></w:r>
    <w:r><w:t>!</w:t></w:r>
  </w:p>
</root>
```

**data.json:**
```json
{ "name": "World" }
```

**expected.xml:**
```xml
<root xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:r><w:t>Hello </w:t></w:r>
    <w:r><w:t>World</w:t></w:r>
    <w:r><w:t></w:t></w:r>
    <w:r><w:t></w:t></w:r>
    <w:r><w:t>!</w:t></w:r>
  </w:p>
</root>
```

### 7.2 nested_braces

**template.xml:**
```xml
<root xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:r><w:t>{{ ite</w:t></w:r>
    <w:r><w:t>ms | defa</w:t></w:r>
    <w:r><w:t>ult([]) }}</w:t></w:r>
  </w:p>
</root>
```

**data.json:**
```json
{ }
```

**expected.xml:**
```xml
<root xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:r><w:t>[]</w:t></w:r>
    <w:r><w:t></w:t></w:r>
    <w:r><w:t></w:t></w:r>
  </w:p>
</root>
```

### 7.3 passthrough_elements

**template.xml:**
```xml
<root xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:r><w:t>{{</w:t></w:r>
    <w:bookmarkStart w:id="0" w:name="test"/>
    <w:r><w:t> na</w:t></w:r>
    <w:bookmarkEnd w:id="0"/>
    <w:r><w:t>me }}</w:t></w:r>
  </w:p>
</root>
```

**data.json:**
```json
{ "name": "Test" }
```

**expected.xml:**
```xml
<root xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:r><w:t>Test</w:t></w:r>
    <w:bookmarkStart w:id="0" w:name="test"/>
    <w:r><w:t></w:t></w:r>
    <w:bookmarkEnd w:id="0"/>
    <w:r><w:t></w:t></w:r>
  </w:p>
</root>
```

---

## 8. Open Decisions

1. **Multiple text elements in one merge element**: Current plan concatenates them. Confirm this is correct.

2. **Namespace prefix handling**: Match by namespace URI (robust) or also support prefix matching (convenient)?

3. **Non-sibling fragments**: What if an expression spans elements that aren't direct siblings (e.g., nested differently)? Current plan only handles siblings.

---

## 9. Dependencies

No new dependencies required. Uses existing:
- `quick-xml` for XML manipulation
- `regex` for expression detection (already in project)

---

*End of Plan*
