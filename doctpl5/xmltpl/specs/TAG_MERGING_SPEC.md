# Tag Merging Specification

## 1. Problem Statement

WYSIWYG editors like Microsoft Word fragment text across multiple XML elements due to:
- Spell checking and grammar checking
- Formatting changes mid-text
- Revision tracking and editing history
- Copy-paste from different sources
- Language attribute changes
- Cursor position during save

When a user types `{{ customer.name }}` in Word, it may be stored as:

```xml
<w:p>
  <w:r><w:t>{{</w:t></w:r>
  <w:r><w:rPr><w:b/></w:rPr><w:t> cust</w:t></w:r>
  <w:r><w:t>omer.name }}</w:t></w:r>
</w:p>
```

Template engines like MiniJinja cannot parse this—they see three separate text fragments instead of one expression.

## 2. Design Decisions

### 2.1 Generic vs Word-Specific

**Decision:** Generic implementation with Word support via configuration.

**Rationale:**
- The library should work with any XML schema, not just Word DOCX
- Users specify which elements to merge via configuration
- Convenience constructors provided for common formats (Word)

### 2.2 Opt-in vs Default Behavior

**Decision:** Opt-in via `Options.tag_merging`.

**Rationale:**
- Tag merging adds processing overhead
- Not all XML documents have fragmentation issues
- Users should explicitly enable when needed

### 2.3 Scope of Merging

**Decision:** Only merge when template expressions span multiple elements.

**Rationale:**
- Preserves document structure for non-template content
- Minimizes unintended side effects
- Only fixes the actual problem (fragmented expressions)

### 2.4 Empty Element Handling

**Decision:** Configurable with "leave empty" as default.

**Rationale:**
- Leaving empty elements preserves document structure (safer)
- Some applications may need empty elements removed
- Default to safer option, allow override

### 2.5 Formatting Preservation

**Decision:** Configurable strategy with "keep first" as default.

**Rationale:**
- When merging runs with different formatting, must decide which to keep
- "Keep first" is predictable and simple
- Other strategies available for specific needs

### 2.6 Passthrough Elements

**Decision:** Configurable list of elements that don't break merge chains.

**Rationale:**
- Word inserts bookmark/comment markers between runs
- These shouldn't prevent merging of adjacent runs
- List is schema-specific, so must be configurable

### 2.7 Namespace Handling

**Decision:** Optional namespace URI matching.

**Rationale:**
- Prevents accidental matching of elements with same local name but different namespace
- Optional for simpler schemas without namespaces
- Matches by namespace URI (robust) not prefix (brittle)

### 2.8 Error Handling for Malformed Expressions

**Decision:** Configurable behavior (error or skip).

**Rationale:**
- Some users want strict validation (fail on unclosed delimiters)
- Others prefer best-effort processing (skip problematic regions)
- Default to strict for safety

## 3. Public API

### 3.1 Configuration Types

```rust
/// Configuration for merging fragmented template expressions
pub struct TagMergingConfig {
    /// Element containing text content (e.g., "t" for Word's w:t)
    pub text_element: String,

    /// Element wrapping text that should be merged with siblings (e.g., "r" for Word's w:r)
    pub merge_element: String,

    /// Optional namespace URI to match (None = match any namespace)
    pub namespace: Option<String>,

    /// Strategy for handling formatting when merging
    pub formatting_strategy: FormattingStrategy,

    /// Elements that can appear between merge targets without breaking the chain
    pub passthrough_elements: Vec<String>,

    /// What to do with elements that become empty after merging
    pub empty_element_handling: EmptyElementHandling,
}

pub enum FormattingStrategy {
    KeepFirst,   // Keep formatting from first element (default)
    KeepOpener,  // Keep formatting from element with opening delimiter
    RemoveAll,   // Remove all formatting from merged region
}

pub enum EmptyElementHandling {
    LeaveEmpty,  // Leave empty elements in place (default)
    Remove,      // Remove elements that become empty
}

pub enum MalformedExpressionBehavior {
    Error,  // Return error and stop (default)
    Skip,   // Skip problematic region and continue
}
```

### 3.2 Convenience Constructors

```rust
impl TagMergingConfig {
    /// Configuration for Microsoft Word DOCX documents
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

    /// Custom configuration with defaults
    pub fn new(text_element: impl Into<String>, merge_element: impl Into<String>) -> Self;

    /// Builder methods
    pub fn with_namespace(self, namespace: impl Into<String>) -> Self;
    pub fn with_formatting_strategy(self, strategy: FormattingStrategy) -> Self;
    pub fn with_passthrough_elements(self, elements: Vec<String>) -> Self;
    pub fn with_empty_element_handling(self, handling: EmptyElementHandling) -> Self;
}
```

### 3.3 Integration with Options

```rust
pub struct Options {
    pub missing_variable: MissingVariableBehavior,
    pub tag_merging: Option<TagMergingConfig>,  // None = disabled
    pub malformed_expression: MalformedExpressionBehavior,
}
```

## 4. Algorithm

### 4.1 Pipeline Position

Tag merging runs **before** preprocessing in the render pipeline:

```
XML Input
    │
    ▼
┌─────────────────────────────────────┐
│  Tag Merging (if configured)        │  ← NEW STEP
│  - Find fragmented expressions      │
│  - Merge into single elements       │
└─────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────┐
│  Preprocess                         │
│  - Mark control-only elements       │
└─────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────┐
│  MiniJinja Render                   │
└─────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────┐
│  Postprocess                        │
│  - Remove marked elements           │
└─────────────────────────────────────┘
    │
    ▼
XML Output
```

### 4.2 Merge Algorithm

1. **Find parent candidates**: Elements containing merge elements as children
2. **For each parent**:
   a. Collect merge elements and their text content
   b. Track byte offsets for each element's contribution
   c. Concatenate all text
   d. Find template expressions (`{{ }}`, `{% %}`, `{# #}`)
   e. Identify expressions spanning multiple elements
   f. For each spanning expression:
      - Merge text into the first element
      - Clear text from subsequent elements
      - Optionally remove empty elements

### 4.3 Expression Detection

Properly handles:
- Nested braces: `{{ items | default([]) }}`
- String literals: `{{ "hello }}" }}`
- Escaped characters: `{{ "say \"hi\"" }}`
- All delimiter types: `{{ }}`, `{% %}`, `{# #}`

## 5. Usage Examples

### 5.1 Word DOCX Support

```rust
use xml_template::{Options, TagMergingConfig, XmlTemplateEngine};
use minijinja::Environment;

let env = Environment::new();
let options = Options {
    tag_merging: Some(TagMergingConfig::word()),
    ..Default::default()
};
let engine = XmlTemplateEngine::with_options(&env, options);

let result = engine.render(&docx_xml, &data)?;
```

### 5.2 Custom XML Schema

```rust
let options = Options {
    tag_merging: Some(
        TagMergingConfig::new("text", "span")
            .with_namespace("http://example.com/schema")
            .with_formatting_strategy(FormattingStrategy::RemoveAll)
            .with_empty_element_handling(EmptyElementHandling::Remove)
    ),
    ..Default::default()
};
```

### 5.3 Disabled (Default)

```rust
let options = Options::default();  // tag_merging is None
let engine = XmlTemplateEngine::with_options(&env, options);
// No tag merging performed
```

## 6. Behavior Examples

### 6.1 Basic Merge

**Input:**
```xml
<p>
  <r><t>Hello </t></r>
  <r><t>{{</t></r>
  <r><t> na</t></r>
  <r><t>me }}</t></r>
</p>
```

**After merge (before render):**
```xml
<p>
  <r><t>Hello </t></r>
  <r><t>{{ name }}</t></r>
  <r><t></t></r>
  <r><t></t></r>
</p>
```

**After render (with `{"name": "World"}`):**
```xml
<p>
  <r><t>Hello </t></r>
  <r><t>World</t></r>
  <r><t></t></r>
  <r><t></t></r>
</p>
```

### 6.2 No Merge Needed

**Input (expression already complete):**
```xml
<p>
  <r><t>Hello {{ name }}!</t></r>
</p>
```

**Output (unchanged structure):**
```xml
<p>
  <r><t>Hello World!</t></r>
</p>
```

### 6.3 With Passthrough Elements

**Input:**
```xml
<w:p>
  <w:r><w:t>{{</w:t></w:r>
  <w:bookmarkStart w:id="0" w:name="test"/>
  <w:r><w:t> name }}</w:t></w:r>
  <w:bookmarkEnd w:id="0"/>
</w:p>
```

**After merge:**
```xml
<w:p>
  <w:r><w:t>{{ name }}</w:t></w:r>
  <w:bookmarkStart w:id="0" w:name="test"/>
  <w:r><w:t></w:t></w:r>
  <w:bookmarkEnd w:id="0"/>
</w:p>
```

Bookmark markers are preserved in place.

## 7. Limitations

1. **Direct siblings only**: Only merges elements that are direct siblings within a parent
2. **Single text element per merge element**: Assumes one text element per merge element (concatenates if multiple)
3. **No cross-parent merging**: Cannot merge expressions that span different parent elements
4. **Formatting loss**: When merging, formatting from non-first elements is lost (configurable)

## 8. Test Coverage

- **7 config tests**: Constructor, builder pattern, defaults
- **21 expression detection tests**: All delimiter types, nesting, strings, edge cases
- **8 merge algorithm tests**: Element collection, index finding, integration
- **6 integration tests**: Basic merge, Word namespace, nested braces, control tags, no-merge, multiple expressions

Total: **42 tag merging tests** + existing test suite
