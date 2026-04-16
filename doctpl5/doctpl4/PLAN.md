# Document Template Engine - Implementation Plan

## 1. Overview

### 1.1 Purpose

A Rust library and CLI tool for rendering DOCX document templates with JSON data. Templates are authored in Microsoft Word using Jinja-style syntax, with all template expressions visible and editable in the Word interface.

### 1.2 Core Design Principles

1. **WYSIWYG Authoring**: Users create templates in Word, typing `{{ name }}` and `{% for item in items %}` as visible text
2. **Visible Control Flow**: Loop and conditional tags go on dedicated rows/paragraphs, not hidden or inline with data
3. **MiniJinja Core**: Leverage MiniJinja for expression evaluation and control flow logic
4. **Structural Cleanup**: Mark and remove control-only elements after rendering

### 1.3 Architecture

```
┌─────────────────────────────────────────────────────────────────────────┐
│                              Pipeline                                    │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│  DOCX Input                                                              │
│      │                                                                   │
│      ▼                                                                   │
│  ┌─────────────────────────────────────────────────────────────────┐    │
│  │  1. ZIP Extraction                                               │    │
│  │     - Extract to memory                                          │    │
│  │     - Identify template files (document.xml, headers, footers)   │    │
│  └─────────────────────────────────────────────────────────────────┘    │
│      │                                                                   │
│      ▼                                                                   │
│  ┌─────────────────────────────────────────────────────────────────┐    │
│  │  2. Pre-processing (single pass)                                 │    │
│  │     a. XML Normalization: merge fragmented template expressions  │    │
│  │     b. Mark Removal: add _remove="true" to control-only elements │    │
│  └─────────────────────────────────────────────────────────────────┘    │
│      │                                                                   │
│      ▼                                                                   │
│  ┌─────────────────────────────────────────────────────────────────┐    │
│  │  3. MiniJinja Rendering                                          │    │
│  │     - Evaluate expressions {{ ... }}                             │    │
│  │     - Execute control flow {% ... %}                             │    │
│  │     - Control-only elements become empty                         │    │
│  └─────────────────────────────────────────────────────────────────┘    │
│      │                                                                   │
│      ▼                                                                   │
│  ┌─────────────────────────────────────────────────────────────────┐    │
│  │  4. Post-processing                                              │    │
│  │     - Remove elements with _remove="true" attribute              │    │
│  │     - Clean up empty structures (optional)                       │    │
│  └─────────────────────────────────────────────────────────────────┘    │
│      │                                                                   │
│      ▼                                                                   │
│  ┌─────────────────────────────────────────────────────────────────┐    │
│  │  5. ZIP Repackaging                                              │    │
│  │     - Reassemble DOCX with rendered content                      │    │
│  │     - Preserve static files unchanged                            │    │
│  └─────────────────────────────────────────────────────────────────┘    │
│      │                                                                   │
│      ▼                                                                   │
│  DOCX Output                                                             │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Template Syntax

### 2.1 Expressions (MiniJinja Native)

```jinja
{{ name }}                      {# Simple variable #}
{{ customer.name }}             {# Nested property #}
{{ items[0].price }}            {# Array access #}
{{ price | round(2) }}          {# Filter #}
{{ "Yes" if active else "No" }} {# Ternary #}
```

### 2.2 Control Flow (On Dedicated Lines)

**Loops in tables:**
```
┌──────────────────────────────┬─────────────┐
│ Name                         │ Price       │
├──────────────────────────────┼─────────────┤
│ {% for item in items %}      │             │  ← Dedicated row, removed after render
├──────────────────────────────┼─────────────┤
│ {{ item.name }}              │ {{ item.price }} │  ← Data row, repeated
├──────────────────────────────┼─────────────┤
│ {% endfor %}                 │             │  ← Dedicated row, removed after render
└──────────────────────────────┴─────────────┘
```

**Conditionals in tables:**
```
┌──────────────────────────────┐
│ {% if premium_member %}      │  ← Removed after render
├──────────────────────────────┤
│ Discount: 20%                │  ← Shown only if condition true
├──────────────────────────────┤
│ {% endif %}                  │  ← Removed after render
└──────────────────────────────┘
```

**Conditionals in paragraphs:**
```
{% if notes %}

{{ notes }}

{% endif %}
```

Each `{% ... %}` is on its own paragraph, removed after render.

### 2.3 Nested Loops

```
┌─────────────────────────────────────────────────────────────┐
│ {% for category in categories %}                            │  ← Outer loop start
├─────────────────────────────────────────────────────────────┤
│ Category: {{ category.name }}                               │
├─────────────────────────────────────────────────────────────┤
│   ┌─────────────────────────────────────────────────────┐   │
│   │ {% for item in category.items %}                    │   │  ← Inner loop start
│   ├─────────────────────────────────────────────────────┤   │
│   │ {{ item.name }} - {{ item.price }}                  │   │
│   ├─────────────────────────────────────────────────────┤   │
│   │ {% endfor %}                                        │   │  ← Inner loop end
│   └─────────────────────────────────────────────────────┘   │
├─────────────────────────────────────────────────────────────┤
│ {% endfor %}                                                │  ← Outer loop end
└─────────────────────────────────────────────────────────────┘
```

### 2.4 Multi-Row Loops

When a single data record spans multiple rows:

```
┌──────────────────────────────┬─────────────────────────────┐
│ {% for item in items %}      │                             │
├──────────────────────────────┼─────────────────────────────┤
│ Name:                        │ {{ item.name }}             │  ← These rows
├──────────────────────────────┼─────────────────────────────┤
│ Description:                 │ {{ item.description }}      │  ← repeat together
├──────────────────────────────┼─────────────────────────────┤
│ Price:                       │ {{ item.price }}            │  ← for each item
├──────────────────────────────┼─────────────────────────────┤
│ {% endfor %}                 │                             │
└──────────────────────────────┴─────────────────────────────┘
```

---

## 3. XML Normalization

### 3.1 The Problem

Word fragments text across multiple XML runs:

```xml
<w:p>
  <w:r><w:t>{{</w:t></w:r>
  <w:r><w:rPr><w:b/></w:rPr><w:t> cust</w:t></w:r>
  <w:r><w:t>omer.name }}</w:t></w:r>
</w:p>
```

MiniJinja sees: `{{`, ` cust`, `omer.name }}` - not a valid expression.

### 3.2 The Solution

Merge runs containing template expressions:

```xml
<w:p>
  <w:r><w:t>{{ customer.name }}</w:t></w:r>
</w:p>
```

### 3.3 Algorithm

```rust
fn normalize_paragraph(paragraph: &mut XmlElement) -> Result<()> {
    // 1. Extract all runs with text content
    let runs = extract_runs(paragraph);

    // 2. Concatenate text to find complete expressions
    let full_text: String = runs.iter().map(|r| r.text.as_str()).collect();

    // 3. Find template expressions (handling nested braces, string literals)
    let expressions = find_expressions(&full_text)?;

    // 4. For expressions spanning multiple runs, merge into first run
    for expr in expressions.iter().filter(|e| e.spans_multiple_runs()) {
        merge_runs(paragraph, &runs, expr)?;
    }

    Ok(())
}
```

### 3.4 Expression Detection

Must handle:
- Nested braces: `{{ items | default([]) }}`
- String literals: `{{ "hello }}" }}`
- Filters with arguments: `{{ date | format("%Y-%m-%d") }}`

```rust
fn find_closing_delimiter(text: &str, pattern: &str) -> Option<usize> {
    let mut in_string = false;
    let mut string_char = ' ';
    let mut brace_depth = 0;

    for (pos, ch) in text.char_indices() {
        // Track string literals
        if !in_string && (ch == '"' || ch == '\'') {
            in_string = true;
            string_char = ch;
            continue;
        }
        if in_string {
            if ch == '\\' { /* skip next */ }
            if ch == string_char { in_string = false; }
            continue;
        }

        // Track nested braces/brackets
        match ch {
            '(' | '[' | '{' => brace_depth += 1,
            ')' | ']' | '}' if brace_depth > 0 => brace_depth -= 1,
            _ => {}
        }

        // Match closing delimiter only at depth 0
        if brace_depth == 0 && text[pos..].starts_with(pattern) {
            return Some(pos);
        }
    }
    None
}
```

---

## 4. Control-Only Element Detection and Marking

### 4.1 Definition

An element is "control-only" if it contains:
- Only `{% ... %}` control tags
- Whitespace
- No `{{ ... }}` output expressions
- No literal text content

### 4.2 Finding the Removal Target

Walk up the tree to find the **topmost ancestor that is control-only**:

```rust
fn find_removal_target(tree: &XmlTree, text_node: NodeId) -> Option<NodeId> {
    let mut current = tree.parent(text_node);
    let mut removal_target = None;

    while let Some(node) = current {
        let tag = tree.tag_name(node);

        // Only consider structural elements
        if tag == "w:tr" || tag == "w:p" {
            if is_control_only(tree, node) {
                removal_target = Some(node);
            } else {
                // Ancestor has other content, stop here
                break;
            }
        }

        current = tree.parent(node);
    }

    removal_target
}

fn is_control_only(tree: &XmlTree, node: NodeId) -> bool {
    let text = tree.collect_text_content(node);
    let without_control = CONTROL_TAG_REGEX.replace_all(&text, "");
    without_control.trim().is_empty()
}

// Matches {% ... %} control tags
const CONTROL_TAG_REGEX: &str = r"\{%.*?%\}";
```

### 4.3 Marking Elements

Add `_remove="true"` attribute to elements that should be removed:

```xml
<w:tr _remove="true">
  <w:tc><w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p></w:tc>
</w:tr>
```

### 4.4 Safe Element Types

Only mark these elements for removal:
- `<w:tr>` - table rows
- `<w:p>` - paragraphs

Do NOT remove:
- `<w:tc>` - table cells (breaks table structure)
- `<w:r>` - runs (breaks paragraph structure)
- `<w:tbl>` - entire tables (too aggressive)

---

## 5. Post-Processing

### 5.1 Remove Marked Elements

```rust
fn remove_marked_elements(xml: &str) -> String {
    // Parse XML
    let mut doc = parse_xml(xml)?;

    // Find and remove all elements with _remove="true"
    let to_remove: Vec<NodeId> = doc
        .iter_elements()
        .filter(|e| e.attribute("_remove") == Some("true"))
        .map(|e| e.id())
        .collect();

    for node_id in to_remove {
        doc.remove_node(node_id);
    }

    doc.to_string()
}
```

### 5.2 Optional: Clean Up Empty Structures

After removal, there may be:
- Empty tables (all rows were conditional)
- Adjacent empty paragraphs

```rust
fn cleanup_empty_structures(xml: &str) -> String {
    // Remove <w:tbl> with no <w:tr> children
    // Remove consecutive empty <w:p> elements
}
```

---

## 6. Complete Pre-Processing Pass

Combine normalization and marking in a single pass for performance:

```rust
fn preprocess(xml: &str) -> Result<String> {
    let mut doc = parse_xml(xml)?;

    // Process paragraphs (in tables and standalone)
    for paragraph in doc.iter_elements_by_tag("w:p") {
        let text = doc.collect_text_content(paragraph);

        // Skip paragraphs without template markers
        if !text.contains('{') {
            continue;
        }

        // 1. Normalize fragmented expressions
        normalize_paragraph(&mut doc, paragraph)?;

        // 2. Check if this paragraph is control-only
        let normalized_text = doc.collect_text_content(paragraph);
        if is_control_only_text(&normalized_text) {
            // Find topmost control-only ancestor
            if let Some(target) = find_removal_target(&doc, paragraph) {
                doc.set_attribute(target, "_remove", "true");
            }
        }
    }

    Ok(doc.to_string())
}
```

---

## 7. Performance Considerations

### 7.1 Optimization Strategies

| Operation | Strategy |
|-----------|----------|
| ZIP extraction | Stream files, don't load entire archive into memory |
| XML parsing | Use quick-xml; consider streaming for large docs |
| Normalization | Only process paragraphs containing `{` |
| Pre-processing | Single pass for normalize + mark |
| MiniJinja | Already optimized (Rust-native) |
| Post-processing | Single pass to remove marked elements |
| String handling | Use `Cow<str>` to avoid unnecessary copying |

### 7.2 Large Document Handling

For documents > 10MB:
- Stream XML parsing instead of DOM
- Process in chunks
- Consider memory-mapped files for ZIP operations

---

## 8. Edge Cases

### 8.1 Bookmarks, Comments, Track Changes

Word inserts markers that can split template expressions:

```xml
<w:commentRangeStart w:id="0"/>
<w:r><w:t>{{ na</w:t></w:r>
<w:commentRangeEnd w:id="0"/>
<w:r><w:t>me }}</w:t></w:r>
```

**Solution**: Normalization must look through these markers when merging runs.

### 8.2 Formatting Preservation

When merging runs with different formatting:
```xml
<w:r><w:rPr><w:b/></w:rPr><w:t>{{ na</w:t></w:r>
<w:r><w:rPr><w:i/></w:rPr><w:t>me }}</w:t></w:r>
```

**Strategy**: Use formatting from the first run. Document this behavior.

### 8.3 Empty Loops

When array is empty:
```
{% for item in items %}  ← Removed
{{ item.name }}          ← MiniJinja outputs nothing
{% endfor %}             ← Removed
```

Result: Only header row remains (correct behavior).

### 8.4 Malformed Templates

If user puts control and data on same row:
```
| {% for item in items %} {{ item.name }} |
```

Row is not control-only, so not marked for removal. MiniJinja renders inline. Result may be ugly but won't crash.

---

## 9. Error Handling

### 9.1 Error Types

```rust
#[derive(Error, Debug)]
pub enum TemplateError {
    #[error("Unclosed delimiter at position {position}")]
    UnclosedDelimiter { position: usize },

    #[error("Template syntax error: {message}")]
    SyntaxError { message: String, context: String },

    #[error("Missing variable: {name}")]
    MissingVariable { name: String },

    #[error("Invalid DOCX: {reason}")]
    InvalidDocx { reason: String },

    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("XML error: {0}")]
    Xml(#[from] quick_xml::Error),
}
```

### 9.2 Error Context

Errors should include enough context for debugging:
- Surrounding text (not XML line numbers)
- Paragraph content
- Nearby recognizable content

---

## 10. Testing Strategy

### 10.1 Unit Tests

- [ ] Expression normalization (various fragmentation patterns)
- [ ] Control-only detection
- [ ] Removal target finding (row vs paragraph)
- [ ] Nested braces in expressions
- [ ] String literals with delimiters

### 10.2 Integration Tests

- [ ] Simple variable substitution
- [ ] Nested object access (`{{ a.b.c }}`)
- [ ] Single-row table loop
- [ ] Multi-row table loop
- [ ] Nested table loops
- [ ] Conditional paragraphs
- [ ] Conditional table rows
- [ ] Loop in bullet list
- [ ] Template in header/footer
- [ ] Fragmented expression (spell-check simulation)
- [ ] Expression with filters
- [ ] Empty array (zero iterations)
- [ ] Missing variable (strict mode)
- [ ] Large document (performance benchmark)
- [ ] Document with images (pass-through)
- [ ] Document with comments/track changes

### 10.3 Real-World Templates

- Invoice with line items
- Contract with conditional clauses
- Report with nested data

---

## 11. Project Structure

```
template-engine/
├── Cargo.toml
├── src/
│   ├── lib.rs                 # Public API
│   ├── engine.rs              # TemplateEngine struct
│   ├── config.rs              # Configuration
│   ├── error.rs               # Error types
│   ├── filters.rs             # Custom MiniJinja filters
│   ├── docx/
│   │   ├── mod.rs
│   │   ├── archive.rs         # ZIP handling
│   │   ├── normalize.rs       # XML normalization
│   │   ├── preprocess.rs      # Normalize + mark (single pass)
│   │   └── postprocess.rs     # Remove marked elements
│   └── bin/
│       └── main.rs            # CLI
├── tests/
│   ├── normalization.rs
│   ├── control_detection.rs
│   ├── e2e.rs
│   └── fixtures/
│       ├── templates/
│       └── expected/
└── README.md
```

---

## 12. Implementation Phases

### Phase 1: Core Infrastructure
- [ ] Project setup with dependencies
- [ ] ZIP extraction/repackaging
- [ ] Basic MiniJinja integration
- [ ] HTML/XML direct rendering (for testing)

### Phase 2: XML Normalization
- [ ] Expression detection algorithm
- [ ] Run merging
- [ ] Handle edge cases (comments, bookmarks)
- [ ] Comprehensive normalization tests

### Phase 3: Control Flow Handling
- [ ] Control-only detection
- [ ] Removal target algorithm
- [ ] Element marking
- [ ] Post-process removal
- [ ] Multi-row loop tests

### Phase 4: Polish
- [ ] CLI implementation
- [ ] Error messages with context
- [ ] Performance optimization
- [ ] Documentation
- [ ] Real-world template testing

---

## 13. Dependencies

```toml
[dependencies]
minijinja = { version = "2", features = ["json", "builtins"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
zip = "2"
quick-xml = "0.31"
thiserror = "1"
clap = { version = "4", features = ["derive"] }
regex = "1"

[dev-dependencies]
tempfile = "3"
pretty_assertions = "1"
```

---

## 14. Open Questions

1. **Validation mode**: Should we support `--validate` to check template syntax without data?
2. **Streaming**: At what document size should we switch to streaming XML parsing?
3. **Empty cleanup**: Should removing empty tables/paragraphs be opt-in or default?
4. **Formatting inheritance**: When merging runs, should we try to preserve mid-expression formatting changes?

---

## Appendix A: Template Examples

### A.1 Invoice Template

What the user types in Word:

```
                          INVOICE #{{ invoice.number }}
                          Date: {{ invoice.date | format_date("%B %d, %Y") }}

Bill To:
{{ customer.name }}
{{ customer.address }}

┌────────────────────────┬───────┬────────────┬────────────┐
│ Description            │ Qty   │ Unit Price │ Total      │
├────────────────────────┼───────┼────────────┼────────────┤
│ {% for item in items %}│       │            │            │
├────────────────────────┼───────┼────────────┼────────────┤
│ {{ item.description }} │ {{ item.qty }} │ ${{ item.price }} │ ${{ item.total }} │
├────────────────────────┼───────┼────────────┼────────────┤
│ {% endfor %}           │       │            │            │
├────────────────────────┼───────┼────────────┼────────────┤
│                        │       │ Subtotal:  │ ${{ subtotal }} │
│                        │       │ Tax:       │ ${{ tax }}      │
│                        │       │ TOTAL:     │ ${{ total }}    │
└────────────────────────┴───────┴────────────┴────────────┘

{% if notes %}
Notes: {{ notes }}
{% endif %}

Thank you for your business!
```

### A.2 JSON Data

```json
{
  "invoice": { "number": "INV-2024-001", "date": "2024-01-15" },
  "customer": { "name": "Acme Corp", "address": "123 Main St" },
  "items": [
    { "description": "Widget", "qty": 10, "price": 9.99, "total": 99.90 },
    { "description": "Gadget", "qty": 5, "price": 24.99, "total": 124.95 }
  ],
  "subtotal": 224.85,
  "tax": 19.11,
  "total": 243.96,
  "notes": "Net 30 payment terms"
}
```
