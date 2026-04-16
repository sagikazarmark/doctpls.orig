# Document Template Engine - Rust Implementation Specification (MiniJinja-based)

## 1. Overview

### 1.1 Purpose

A Rust library and CLI tool for rendering document templates with JSON data. Supports HTML, XML, and DOCX formats with Jinja-style template syntax, using MiniJinja as the core rendering engine.

### 1.2 Design Goals

- **WYSIWYG Template Authoring**: Templates are created in Microsoft Word (or similar editors), not by editing XML. Users type `{{ name }}` and `{% for item in items %}` directly as document text. The engine handles all XML complexity invisibly.
- **Leverage Existing Tools**: Use MiniJinja for template parsing and rendering; focus custom code on DOCX-specific challenges.
- **Correctness**: Handle DOCX XML fragmentation correctly (template syntax split across XML runs due to Word's internal formatting).
- **Performance**: Efficient processing suitable for production use.
- **Dual Interface**: Usable as both a Rust library and CLI tool.

### 1.3 Architecture Overview

```
┌─────────────────────────────────────────────────────────────────────┐
│                         Template Engine                              │
├─────────────────────────────────────────────────────────────────────┤
│                                                                      │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────────────┐   │
│  │    Input     │    │  Format      │    │   Preprocessor       │   │
│  │  (template   │───▶│  Detector    │───▶│   (DOCX only)        │   │
│  │   + JSON)    │    │              │    │   - ZIP extract      │   │
│  └──────────────┘    └──────────────┘    │   - XML normalize    │   │
│                                          │   - Row loop detect  │   │
│                                          └──────────┬───────────┘   │
│                                                     │               │
│                                                     ▼               │
│                                          ┌──────────────────────┐   │
│                                          │      MiniJinja       │   │
│                                          │   (template render)  │   │
│                                          └──────────┬───────────┘   │
│                                                     │               │
│                                                     ▼               │
│                                          ┌──────────────────────┐   │
│  ┌──────────────┐                        │   Postprocessor      │   │
│  │   Output     │◀───────────────────────│   (DOCX only)        │   │
│  │  (rendered   │                        │   - ZIP repackage    │   │
│  │   document)  │                        └──────────────────────┘   │
│  └──────────────┘                                                   │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

### 1.4 Supported Formats

| Format | Input | Output | Processing |
|--------|-------|--------|------------|
| HTML   | Yes   | Yes    | Direct pass to MiniJinja |
| XML    | Yes   | Yes    | Direct pass to MiniJinja |
| DOCX   | Yes   | Yes    | ZIP extract → XML normalize → MiniJinja → ZIP repackage |

### 1.5 Non-Goals (Out of Scope)

- PDF generation/conversion
- Image insertion from data
- Template partials/includes
- Watch mode for development
- Batch processing (single document per invocation)

### 1.6 Template Authoring Workflow (Critical Design Requirement)

**Templates are authored in WYSIWYG editors (Microsoft Word, LibreOffice Writer, Google Docs), NOT by editing raw XML.**

This is a fundamental design requirement. Template authors:

1. Open a `.docx` file in Microsoft Word (or similar word processor)
2. Type template syntax directly as visible text:
   - `{{ customer.name }}` for variables
   - `{% for item in items %}...{% endfor %}` for loops
   - `{% if condition %}...{% endif %}` for conditionals
3. Apply any desired formatting (bold, italic, fonts, colors) to the document
4. Save the file as `.docx`
5. The engine processes this file, handling all XML complexities invisibly

**The user never sees or edits XML.** The challenge this engine solves is that Word internally stores what appears as `{{ name }}` as fragmented XML across multiple `<w:r>` elements. The normalization algorithm reconstructs these fragments so MiniJinja sees complete expressions.

```
┌─────────────────────────────────────────────────────────────────┐
│  Microsoft Word (what the template author sees and edits)       │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  Dear {{ customer.name }},                                      │
│                                                                 │
│  Thank you for your order #{{ order.id }}.                      │
│                                                                 │
│  {% for item in order.items %}                                  │
│  - {{ item.name }} - ${{ item.price | round(2) }}               │
│  {% endfor %}                                                   │
│                                                                 │
│  Total: ${{ order.total | round(2) }}                           │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

---

## 2. Dependencies

### 2.1 Core Dependencies

```toml
[dependencies]
minijinja = { version = "2", features = ["json", "builtins"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
zip = "0.6"
quick-xml = "0.31"
thiserror = "1"
clap = { version = "4", features = ["derive"] }

[dev-dependencies]
tempfile = "3"
pretty_assertions = "1"
```

### 2.2 Why MiniJinja

MiniJinja provides:
- Full Jinja2-compatible syntax
- Variable interpolation with dot notation and array indexing
- Control structures: `for`, `if`, `elif`, `else`
- Loop variables: `loop.index`, `loop.index0`, `loop.first`, `loop.last`, `loop.length`
- 30+ built-in filters
- Custom filter registration
- Expression evaluation (arithmetic, comparisons, ternary)
- Excellent error messages with source locations
- Active maintenance and Rust-native performance

---

## 3. Template Syntax (MiniJinja Native)

All syntax is handled natively by MiniJinja. This section documents what's available for template authors.

### 3.1 Delimiters

| Delimiter | Purpose | Example |
|-----------|---------|---------|
| `{{ ... }}` | Expression/variable output | `{{ user.name }}` |
| `{% ... %}` | Control statements | `{% for item in items %}` |
| `{# ... #}` | Comments (stripped from output) | `{# TODO: fix this #}` |

### 3.2 Variable Access

```jinja
{{ name }}                      {# Simple variable #}
{{ customer.name }}             {# Nested property #}
{{ order.items[0].name }}       {# Array index + property #}
{{ items[-1] }}                 {# Negative indexing (last item) #}
```

### 3.3 Control Structures

#### For Loops

```jinja
{% for item in items %}
  {{ loop.index }}. {{ item.name }}
{% endfor %}
```

Loop variables:
| Variable | Description |
|----------|-------------|
| `loop.index` | Current iteration (1-indexed) |
| `loop.index0` | Current iteration (0-indexed) |
| `loop.first` | True if first iteration |
| `loop.last` | True if last iteration |
| `loop.length` | Total number of items |
| `loop.revindex` | Iterations remaining (1-indexed) |
| `loop.revindex0` | Iterations remaining (0-indexed) |

#### Conditionals

```jinja
{% if user.is_admin %}
  Admin Panel
{% elif user.is_member %}
  Member Dashboard
{% else %}
  Guest View
{% endif %}
```

#### Loop Filtering

```jinja
{% for item in items if item.active %}
  {{ item.name }}
{% endfor %}
```

### 3.4 Expressions

```jinja
{{ price * quantity }}              {# Arithmetic #}
{{ "Yes" if active else "No" }}     {# Ternary #}
{{ items | length > 0 }}            {# Comparison #}
{{ a and b }}                       {# Boolean logic #}
{{ name | default("Anonymous") }}   {# Default values #}
```

### 3.5 Built-in Filters (MiniJinja)

MiniJinja provides these filters out of the box:

**String filters:**
- `lower`, `upper`, `title`, `capitalize`
- `trim`, `strip`
- `replace(old, new)`
- `truncate(length)`
- `wordwrap(width)`
- `indent(width)`
- `escape` / `e`
- `safe`
- `split(sep)`
- `join(sep)`

**Number filters:**
- `abs`
- `round(precision)`
- `int`, `float`

**Collection filters:**
- `length` / `count`
- `first`, `last`
- `reverse`
- `sort`
- `unique`
- `map(attribute)`
- `select(test)`
- `reject(test)`
- `selectattr(attr, test)`
- `rejectattr(attr, test)`
- `batch(size)`
- `slice(count)`
- `sum`
- `min`, `max`

**Type filters:**
- `string`
- `list`
- `default(value)`
- `tojson`

### 3.6 Custom Filters (We Add)

These filters are not in MiniJinja and must be registered:

```rust
// Date/time formatting
fn filter_format_date(value: &str, format: &str) -> Result<String, Error>;
fn filter_format_datetime(value: &str, format: &str) -> Result<String, Error>;

// Number formatting with locale support
fn filter_format_number(value: f64, decimals: Option<i32>) -> Result<String, Error>;
fn filter_format_currency(value: f64, currency: &str) -> Result<String, Error>;

// String utilities
fn filter_pad_start(value: &str, length: usize, char: Option<&str>) -> String;
fn filter_pad_end(value: &str, length: usize, char: Option<&str>) -> String;
```

Registration:

```rust
use minijinja::{Environment, Error};

fn register_custom_filters(env: &mut Environment) {
    env.add_filter("format_date", filter_format_date);
    env.add_filter("format_datetime", filter_format_datetime);
    env.add_filter("format_number", filter_format_number);
    env.add_filter("format_currency", filter_format_currency);
    env.add_filter("pad_start", filter_pad_start);
    env.add_filter("pad_end", filter_pad_end);
}
```

---

## 4. DOCX Processing Pipeline

This is the core custom code. HTML/XML go directly to MiniJinja; DOCX requires special handling.

### 4.1 Pipeline Overview

```
DOCX Input
    │
    ▼
┌─────────────────────────────┐
│  1. ZIP Extraction          │
│     - Extract to memory     │
│     - Identify XML files    │
└─────────────┬───────────────┘
              │
              ▼
┌─────────────────────────────┐
│  2. XML Normalization       │  ◀── CRITICAL: Enables WYSIWYG authoring
│     - Merge fragmented      │
│       template expressions  │
│     - Preserve formatting   │
└─────────────┬───────────────┘
              │
              ▼
┌─────────────────────────────┐
│  3. Structural Loop         │
│     Detection               │
│     - Find table row loops  │
│     - Mark for expansion    │
└─────────────┬───────────────┘
              │
              ▼
┌─────────────────────────────┐
│  4. Template Rendering      │
│     - MiniJinja processes   │
│     - Structural loops      │
│       handled specially     │
└─────────────┬───────────────┘
              │
              ▼
┌─────────────────────────────┐
│  5. ZIP Repackaging         │
│     - Reassemble DOCX       │
│     - Preserve other files  │
└─────────────┬───────────────┘
              │
              ▼
         DOCX Output
```

### 4.2 ZIP Archive Processing

DOCX files are ZIP archives containing:

```
docx_file.docx (ZIP)
├── [Content_Types].xml
├── _rels/
│   └── .rels
├── word/
│   ├── document.xml          ◀── Main content (PROCESS)
│   ├── header1.xml           ◀── Headers (PROCESS)
│   ├── header2.xml
│   ├── footer1.xml           ◀── Footers (PROCESS)
│   ├── footer2.xml
│   ├── styles.xml            ◀── Preserve unchanged
│   ├── settings.xml          ◀── Preserve unchanged
│   ├── fontTable.xml         ◀── Preserve unchanged
│   ├── _rels/
│   │   └── document.xml.rels
│   └── theme/
│       └── theme1.xml
└── docProps/
    ├── app.xml
    └── core.xml
```

**Files to process through template engine:**
- `word/document.xml`
- `word/header*.xml`
- `word/footer*.xml`

**Files to preserve unchanged:**
- Everything else

```rust
pub struct DocxArchive {
    /// Files that need template processing
    pub template_files: HashMap<String, String>,

    /// Files to copy unchanged
    pub static_files: HashMap<String, Vec<u8>>,
}

impl DocxArchive {
    pub fn from_reader<R: Read + Seek>(reader: R) -> Result<Self, DocxError>;
    pub fn to_writer<W: Write + Seek>(&self, writer: W) -> Result<(), DocxError>;
}
```

---

## 5. XML Normalization Algorithm (Critical for WYSIWYG Authoring)

**This is the core technology that enables template authoring in Word.** Without XML normalization, users would have to edit raw XML to ensure template expressions aren't fragmented—which defeats the entire purpose of this tool.

### 5.1 The Problem

When a template author types `{{ customer.name }}` in Microsoft Word, Word may store this as:

```xml
<w:p>
  <w:r><w:t>{{</w:t></w:r>
  <w:r><w:rPr><w:b/></w:rPr><w:t> cust</w:t></w:r>
  <w:r><w:t>omer.name }}</w:t></w:r>
</w:p>
```

MiniJinja cannot parse this—it sees `{{`, ` cust`, and `omer.name }}` as separate text nodes.

**Causes of fragmentation:**
- Spell check/grammar check marking
- Font or formatting changes mid-expression
- Revision tracking (editing sessions)
- Copy-paste from different sources
- Language attribute changes
- Cursor position during save

### 5.2 The Solution

Before passing to MiniJinja, normalize the XML by merging text across runs where template expressions span multiple `<w:r>` elements.

**After normalization:**

```xml
<w:p>
  <w:r><w:t>{{ customer.name }}</w:t></w:r>
</w:p>
```

### 5.3 Data Structures

```rust
/// Information about a single text run
#[derive(Debug, Clone)]
pub struct RunInfo {
    /// Index of this run in the paragraph
    pub index: usize,

    /// The text content
    pub text: String,

    /// Character offset in concatenated paragraph text
    pub start_offset: usize,

    /// Character end offset (exclusive)
    pub end_offset: usize,

    /// Original XML element reference
    pub element_id: usize,

    /// Run properties (formatting)
    pub properties: Option<String>,
}

/// A detected template expression that may span runs
#[derive(Debug, Clone)]
pub struct ExpressionSpan {
    /// Start character offset in paragraph text
    pub start: usize,

    /// End character offset (exclusive)
    pub end: usize,

    /// The delimiter type
    pub delimiter_type: DelimiterType,

    /// Indices of runs involved
    pub run_indices: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DelimiterType {
    Output,   // {{ }}
    Control,  // {% %}
    Comment,  // {# #}
}
```

### 5.4 Normalization Algorithm

```rust
pub fn normalize_paragraph(paragraph: &mut XmlElement) -> Result<(), NormalizeError> {
    // Step 1: Extract all runs with their text and positions
    let runs = extract_runs(paragraph);
    if runs.is_empty() {
        return Ok(());
    }

    // Step 2: Concatenate all text to find expressions
    let full_text: String = runs.iter().map(|r| r.text.as_str()).collect();

    // Step 3: Find all template expressions in the concatenated text
    let expressions = find_expressions(&full_text)?;

    // Step 4: For each expression spanning multiple runs, merge them
    for expr in expressions {
        if expr.run_indices.len() > 1 {
            merge_runs_for_expression(paragraph, &runs, &expr)?;
        }
    }

    Ok(())
}

fn find_expressions(text: &str) -> Result<Vec<ExpressionSpan>, NormalizeError> {
    let mut expressions = Vec::new();
    let mut pos = 0;

    while pos < text.len() {
        // Look for opening delimiters
        if let Some(start) = find_opening_delimiter(&text[pos..]) {
            let abs_start = pos + start.offset;
            let delimiter_type = start.delimiter_type;

            // Find matching closing delimiter
            let close_pattern = match delimiter_type {
                DelimiterType::Output => "}}",
                DelimiterType::Control => "%}",
                DelimiterType::Comment => "#}",
            };

            let search_start = abs_start + 2; // Skip opening delimiter
            if let Some(end_rel) = find_closing_delimiter(&text[search_start..], close_pattern) {
                let abs_end = search_start + end_rel + 2; // Include closing delimiter

                expressions.push(ExpressionSpan {
                    start: abs_start,
                    end: abs_end,
                    delimiter_type,
                    run_indices: vec![], // Filled in later
                });

                pos = abs_end;
            } else {
                return Err(NormalizeError::UnclosedDelimiter {
                    position: abs_start,
                    delimiter_type,
                });
            }
        } else {
            break;
        }
    }

    // Map expressions to runs
    for expr in &mut expressions {
        expr.run_indices = find_runs_for_span(&runs, expr.start, expr.end);
    }

    Ok(expressions)
}

fn find_closing_delimiter(text: &str, pattern: &str) -> Option<usize> {
    // Must handle nested braces in expressions like: {{ items | default([]) }}
    // and string literals: {{ "hello }}" }}

    let mut pos = 0;
    let mut in_string = false;
    let mut string_char = ' ';
    let mut brace_depth = 0;

    let chars: Vec<char> = text.chars().collect();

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

        // Track nested braces/brackets (for array literals, function calls)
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

fn merge_runs_for_expression(
    paragraph: &mut XmlElement,
    runs: &[RunInfo],
    expr: &ExpressionSpan,
) -> Result<(), NormalizeError> {
    let first_run_idx = expr.run_indices[0];
    let last_run_idx = *expr.run_indices.last().unwrap();

    // Calculate what text goes into the first run
    let mut merged_text = String::new();

    for &run_idx in &expr.run_indices {
        let run = &runs[run_idx];

        // Calculate which portion of this run is part of the expression
        let run_start = run.start_offset;
        let run_end = run.end_offset;

        let take_start = expr.start.max(run_start) - run_start;
        let take_end = expr.end.min(run_end) - run_start;

        merged_text.push_str(&run.text[take_start..take_end]);
    }

    // Update first run with merged text
    set_run_text(paragraph, first_run_idx, &merged_text)?;

    // Clear text from subsequent runs (or portion thereof)
    for &run_idx in &expr.run_indices[1..] {
        let run = &runs[run_idx];
        let run_start = run.start_offset;
        let run_end = run.end_offset;

        if expr.start <= run_start && expr.end >= run_end {
            // Entire run is consumed - clear it
            set_run_text(paragraph, run_idx, "")?;
        } else {
            // Partial consumption - keep text outside expression
            let mut remaining = String::new();
            if run_start < expr.start {
                let keep_end = expr.start - run_start;
                remaining.push_str(&run.text[..keep_end]);
            }
            if run_end > expr.end {
                let keep_start = expr.end - run_start;
                remaining.push_str(&run.text[keep_start..]);
            }
            set_run_text(paragraph, run_idx, &remaining)?;
        }
    }

    Ok(())
}
```

### 5.5 Edge Cases

| Case | Example | Handling |
|------|---------|----------|
| Expression in single run | `<w:t>{{ name }}</w:t>` | No normalization needed |
| Expression split across 2 runs | `<w:t>{{</w:t><w:t>name}}</w:t>` | Merge into first run |
| Expression split across 5+ runs | Character-by-character | Merge all into first run |
| Multiple expressions in paragraph | `{{ a }} and {{ b }}` | Normalize each independently |
| Nested braces | `{{ items \| default([]) }}` | Respect nesting when finding close |
| String literals with delimiters | `{{ "}}" }}` | Don't match `}}` inside strings |
| Mixed content | `Hello {{ name }}, bye` | Preserve non-expression text |
| Unclosed delimiter | `{{ name` | Return error with position |
| Expression spanning paragraphs | `{{ na`...`me }}` | Return error (unsupported) |

### 5.6 Real-World Test Cases

```rust
#[cfg(test)]
mod tests {
    // Spell-check fragmentation
    #[test]
    fn normalize_spellcheck() {
        let xml = r#"<w:p>
            <w:r><w:t>{% for </w:t></w:r>
            <w:r><w:rPr><w:proofErr/></w:rPr><w:t>item</w:t></w:r>
            <w:r><w:t> in items %}</w:t></w:r>
        </w:p>"#;
        let result = normalize(xml).unwrap();
        assert!(result.contains("{% for item in items %}"));
    }

    // Revision tracking
    #[test]
    fn normalize_revisions() {
        let xml = r#"<w:p>
            <w:r w:rsidR="001"><w:t>{{</w:t></w:r>
            <w:r w:rsidR="002"><w:t> name }}</w:t></w:r>
        </w:p>"#;
        let result = normalize(xml).unwrap();
        assert!(result.contains("{{ name }}"));
    }

    // Extreme fragmentation (character per run)
    #[test]
    fn normalize_extreme() {
        let xml = r#"<w:p>
            <w:r><w:t>{</w:t></w:r>
            <w:r><w:t>{</w:t></w:r>
            <w:r><w:t>n</w:t></w:r>
            <w:r><w:t>a</w:t></w:r>
            <w:r><w:t>m</w:t></w:r>
            <w:r><w:t>e</w:t></w:r>
            <w:r><w:t>}</w:t></w:r>
            <w:r><w:t>}</w:t></w:r>
        </w:p>"#;
        let result = normalize(xml).unwrap();
        assert!(result.contains("{{name}}"));
    }

    // Nested braces in filter
    #[test]
    fn normalize_nested_braces() {
        let xml = r#"<w:p>
            <w:r><w:t>{{ items | def</w:t></w:r>
            <w:r><w:t>ault([]) }}</w:t></w:r>
        </w:p>"#;
        let result = normalize(xml).unwrap();
        assert!(result.contains("{{ items | default([]) }}"));
    }
}
```

---

## 6. Table Row Loop Handling

### 6.1 The Problem

In DOCX, tables have this structure:

```xml
<w:tbl>
  <w:tr>                              <!-- Header row -->
    <w:tc><w:p><w:r><w:t>Name</w:t></w:r></w:p></w:tc>
    <w:tc><w:p><w:r><w:t>Price</w:t></w:r></w:p></w:tc>
  </w:tr>
  <w:tr>                              <!-- Data row template -->
    <w:tc><w:p><w:r><w:t>{% for item in items %}{{ item.name }}</w:t></w:r></w:p></w:tc>
    <w:tc><w:p><w:r><w:t>{{ item.price }}{% endfor %}</w:t></w:r></w:p></w:tc>
  </w:tr>
</w:tbl>
```

If we pass this directly to MiniJinja, we get one row with all items concatenated. We need to **duplicate the `<w:tr>` element** for each iteration.

### 6.2 Detection Algorithm

A row loop is detected when:
1. A `{% for ... %}` tag appears in a table row (`<w:tr>`)
2. The corresponding `{% endfor %}` is in the same row
3. The row contains iteration variable references (`{{ item.xxx }}`)

```rust
#[derive(Debug)]
pub struct TableRowLoop {
    /// Index of the table in document
    pub table_index: usize,

    /// Index of the row within the table
    pub row_index: usize,

    /// The for-loop expression (e.g., "item in items")
    pub loop_expr: String,

    /// The iteration variable name (e.g., "item")
    pub iter_var: String,

    /// The collection expression (e.g., "items")
    pub collection_expr: String,

    /// The row XML with {% for %} and {% endfor %} removed
    pub row_template: String,
}

pub fn detect_table_row_loops(xml: &str) -> Vec<TableRowLoop> {
    let mut loops = Vec::new();

    // Parse XML and iterate through tables
    for (table_idx, table) in find_tables(xml).enumerate() {
        for (row_idx, row) in find_rows(&table).enumerate() {
            let row_text = extract_text(&row);

            // Check for {% for ... %} ... {% endfor %} pattern
            if let Some(loop_info) = parse_row_loop(&row_text) {
                loops.push(TableRowLoop {
                    table_index: table_idx,
                    row_index: row_idx,
                    loop_expr: loop_info.full_expr,
                    iter_var: loop_info.iter_var,
                    collection_expr: loop_info.collection,
                    row_template: remove_for_tags(&row),
                });
            }
        }
    }

    loops
}
```

### 6.3 Expansion Algorithm

```rust
pub fn expand_table_row_loops(
    xml: &str,
    data: &serde_json::Value,
    env: &minijinja::Environment,
) -> Result<String, RenderError> {
    let mut result = xml.to_string();
    let loops = detect_table_row_loops(xml);

    // Process in reverse order to maintain indices
    for row_loop in loops.into_iter().rev() {
        // Get the collection data
        let collection = eval_expression(&row_loop.collection_expr, data)?;
        let items = collection.as_array()
            .ok_or(RenderError::NotAnArray(row_loop.collection_expr.clone()))?;

        // Render the row template for each item
        let mut expanded_rows = String::new();

        for (index, item) in items.iter().enumerate() {
            // Create context with item and loop variables
            let mut context = data.clone();
            context[&row_loop.iter_var] = item.clone();
            context["loop"] = serde_json::json!({
                "index": index + 1,
                "index0": index,
                "first": index == 0,
                "last": index == items.len() - 1,
                "length": items.len(),
            });

            // Render this iteration
            let rendered = env.render_str(&row_loop.row_template, &context)?;
            expanded_rows.push_str(&rendered);
        }

        // Replace original row with expanded rows
        result = replace_table_row(&result, row_loop.table_index, row_loop.row_index, &expanded_rows);
    }

    Ok(result)
}
```

### 6.4 Multi-Row Loops

Sometimes a loop spans multiple rows:

```
{% for item in items %}
| {{ item.name }}        |
| {{ item.description }} |
{% endfor %}
```

Detection: `{% for %}` in one row, `{% endfor %}` in a different row of the same table.

```rust
#[derive(Debug)]
pub struct MultiRowLoop {
    pub table_index: usize,
    pub start_row: usize,
    pub end_row: usize,
    pub loop_expr: String,
    pub iter_var: String,
    pub collection_expr: String,
    pub rows_template: Vec<String>,
}
```

---

## 7. Rendering Pipeline

### 7.1 Main Entry Point

```rust
use minijinja::Environment;
use serde_json::Value;

pub struct TemplateEngine {
    env: Environment<'static>,
    config: EngineConfig,
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// How to handle missing variables
    pub missing_variable_behavior: MissingVariableBehavior,

    /// Auto-escape HTML entities (for HTML output)
    pub auto_escape: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MissingVariableBehavior {
    /// Raise an error (default)
    Strict,
    /// Output empty string
    Empty,
    /// Preserve the original expression
    Preserve,
}

impl TemplateEngine {
    pub fn new(config: EngineConfig) -> Self {
        let mut env = Environment::new();

        // Register custom filters
        register_custom_filters(&mut env);

        // Configure undefined behavior
        match config.missing_variable_behavior {
            MissingVariableBehavior::Strict => {
                env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
            }
            MissingVariableBehavior::Empty => {
                env.set_undefined_behavior(minijinja::UndefinedBehavior::Lenient);
            }
            MissingVariableBehavior::Preserve => {
                // Custom handling needed
            }
        }

        Self { env, config }
    }

    pub fn render(&self, input: &[u8], data: &Value) -> Result<Vec<u8>, RenderError> {
        let format = detect_format(input)?;

        match format {
            Format::Html | Format::Xml => self.render_text(input, data),
            Format::Docx => self.render_docx(input, data),
        }
    }

    fn render_text(&self, input: &[u8], data: &Value) -> Result<Vec<u8>, RenderError> {
        let template_str = std::str::from_utf8(input)?;
        let rendered = self.env.render_str(template_str, data)?;
        Ok(rendered.into_bytes())
    }

    fn render_docx(&self, input: &[u8], data: &Value) -> Result<Vec<u8>, RenderError> {
        // 1. Extract ZIP
        let mut archive = DocxArchive::from_reader(std::io::Cursor::new(input))?;

        // 2. Process each template file
        for (path, content) in &mut archive.template_files {
            // 2a. Normalize XML
            let normalized = normalize_docx_xml(content)?;

            // 2b. Expand table row loops
            let expanded = expand_table_row_loops(&normalized, data, &self.env)?;

            // 2c. Render with MiniJinja
            let rendered = self.env.render_str(&expanded, data)?;

            *content = rendered;
        }

        // 3. Repackage ZIP
        let mut output = Vec::new();
        archive.to_writer(std::io::Cursor::new(&mut output))?;

        Ok(output)
    }
}
```

### 7.2 Format Detection

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    Html,
    Xml,
    Docx,
}

pub fn detect_format(input: &[u8]) -> Result<Format, FormatError> {
    // Check for ZIP magic bytes (DOCX)
    if input.len() >= 4 && &input[0..4] == b"PK\x03\x04" {
        return Ok(Format::Docx);
    }

    // Try to parse as text
    let text = std::str::from_utf8(input)?;
    let trimmed = text.trim_start();

    if trimmed.starts_with("<!DOCTYPE html") ||
       trimmed.starts_with("<html") ||
       trimmed.to_lowercase().contains("<html") {
        return Ok(Format::Html);
    }

    if trimmed.starts_with("<?xml") || trimmed.starts_with('<') {
        return Ok(Format::Xml);
    }

    // Default to HTML for plain text with template syntax
    Ok(Format::Html)
}
```

---

## 8. Library API

### 8.1 Public Interface

```rust
// lib.rs

pub use engine::{TemplateEngine, EngineConfig, MissingVariableBehavior};
pub use error::{RenderError, NormalizeError, FormatError};
pub use format::Format;

/// Render a template with data (convenience function)
pub fn render(
    template: &[u8],
    data: &serde_json::Value,
) -> Result<Vec<u8>, RenderError> {
    let engine = TemplateEngine::new(EngineConfig::default());
    engine.render(template, data)
}

/// Render a template file to an output file
pub fn render_file(
    template_path: &Path,
    data: &serde_json::Value,
    output_path: &Path,
) -> Result<(), RenderError> {
    let template = std::fs::read(template_path)?;
    let engine = TemplateEngine::new(EngineConfig::default());
    let output = engine.render(&template, data)?;
    std::fs::write(output_path, output)?;
    Ok(())
}
```

### 8.2 Usage Example

```rust
use template_engine::{TemplateEngine, EngineConfig, MissingVariableBehavior};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Configure engine
    let config = EngineConfig {
        missing_variable_behavior: MissingVariableBehavior::Strict,
        auto_escape: true,
    };
    let engine = TemplateEngine::new(config);

    // Load template and data
    let template = std::fs::read("invoice.docx")?;
    let data = json!({
        "customer": {
            "name": "John Doe",
            "email": "john@example.com"
        },
        "items": [
            {"name": "Widget", "price": 9.99, "qty": 2},
            {"name": "Gadget", "price": 24.99, "qty": 1}
        ],
        "total": 44.97
    });

    // Render
    let output = engine.render(&template, &data)?;
    std::fs::write("invoice_rendered.docx", output)?;

    Ok(())
}
```

---

## 9. CLI Interface

### 9.1 Command Structure

```
template-engine [OPTIONS] <TEMPLATE> [DATA]

Arguments:
  <TEMPLATE>  Path to template file (.html, .xml, .docx)
  [DATA]      Path to JSON data file (or - for stdin)

Options:
  -o, --output <FILE>     Output file path (default: stdout for text, required for DOCX)
  -d, --data <JSON>       Inline JSON data string
  -s, --strict            Error on missing variables (default)
  -e, --empty             Replace missing variables with empty string
  -p, --preserve          Preserve missing variable expressions
  -h, --help              Print help
  -V, --version           Print version
```

### 9.2 Implementation

```rust
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "template-engine")]
#[command(about = "Render document templates with JSON data")]
#[command(version)]
pub struct Cli {
    /// Path to template file
    pub template: PathBuf,

    /// Path to JSON data file (use - for stdin)
    pub data: Option<PathBuf>,

    /// Output file path
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Inline JSON data
    #[arg(short = 'd', long = "data")]
    pub inline_data: Option<String>,

    /// Error on missing variables
    #[arg(short, long, group = "missing")]
    pub strict: bool,

    /// Replace missing variables with empty string
    #[arg(short, long, group = "missing")]
    pub empty: bool,

    /// Preserve missing variable expressions
    #[arg(short, long, group = "missing")]
    pub preserve: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    // Load template
    let template = std::fs::read(&cli.template)?;

    // Load data
    let data: serde_json::Value = if let Some(inline) = &cli.inline_data {
        serde_json::from_str(inline)?
    } else if let Some(data_path) = &cli.data {
        if data_path.to_str() == Some("-") {
            serde_json::from_reader(std::io::stdin())?
        } else {
            serde_json::from_reader(std::fs::File::open(data_path)?)?
        }
    } else {
        serde_json::json!({})
    };

    // Configure engine
    let missing_behavior = if cli.empty {
        MissingVariableBehavior::Empty
    } else if cli.preserve {
        MissingVariableBehavior::Preserve
    } else {
        MissingVariableBehavior::Strict
    };

    let config = EngineConfig {
        missing_variable_behavior: missing_behavior,
        auto_escape: true,
    };

    let engine = TemplateEngine::new(config);

    // Render
    let output = engine.render(&template, &data)?;

    // Write output
    if let Some(output_path) = &cli.output {
        std::fs::write(output_path, output)?;
    } else {
        // For DOCX, output path is required
        let format = detect_format(&template)?;
        if format == Format::Docx {
            eprintln!("Error: --output is required for DOCX files");
            std::process::exit(1);
        }
        std::io::stdout().write_all(&output)?;
    }

    Ok(())
}
```

### 9.3 Usage Examples

```bash
# HTML template with JSON file
template-engine template.html data.json -o output.html

# DOCX template with inline data
template-engine invoice.docx -d '{"name": "John"}' -o invoice_filled.docx

# XML template with stdin data
cat data.json | template-engine config.xml - -o config_rendered.xml

# Use empty string for missing variables
template-engine template.html data.json -e -o output.html
```

---

## 10. Error Handling

### 10.1 Error Types

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum RenderError {
    #[error("Template syntax error: {message} at line {line}, column {column}")]
    TemplateSyntax {
        message: String,
        line: usize,
        column: usize,
    },

    #[error("Missing variable: {name}")]
    MissingVariable { name: String },

    #[error("Type error: expected {expected}, got {actual} for '{expression}'")]
    TypeError {
        expected: String,
        actual: String,
        expression: String,
    },

    #[error("Filter error: {filter}: {message}")]
    FilterError { filter: String, message: String },

    #[error("DOCX normalization error: {0}")]
    Normalization(#[from] NormalizeError),

    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("XML parsing error: {0}")]
    Xml(#[from] quick_xml::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::str::Utf8Error),
}

#[derive(Error, Debug)]
pub enum NormalizeError {
    #[error("Unclosed delimiter '{delimiter}' at position {position}")]
    UnclosedDelimiter {
        delimiter: String,
        position: usize,
    },

    #[error("Template expression spans multiple paragraphs (not supported)")]
    CrossParagraphExpression,

    #[error("Invalid XML structure: {0}")]
    InvalidXml(String),
}
```

### 10.2 Error Display

Errors should include context for debugging:

```
Error: Template syntax error at line 15, column 23
  |
15|   {{ customer.name | unknownfilter }}
  |                       ^^^^^^^^^^^^^
  |
  = unknown filter: 'unknownfilter'
  = available filters: lower, upper, trim, round, ...
```

---

## 11. Testing Strategy

### 11.1 Test Categories

| Category | Description | Count |
|----------|-------------|-------|
| MiniJinja Integration | Verify MiniJinja features work as expected | 30+ |
| XML Normalization | Test fragment merging edge cases | 40+ |
| Table Row Loops | Test row expansion | 20+ |
| End-to-End DOCX | Full pipeline tests | 20+ |
| CLI | Command-line interface | 15+ |
| Error Handling | Error messages and recovery | 20+ |

### 11.2 XML Normalization Tests

```rust
#[cfg(test)]
mod normalization_tests {
    use super::*;

    #[test]
    fn no_normalization_needed() {
        let xml = r#"<w:p><w:r><w:t>{{ name }}</w:t></w:r></w:p>"#;
        assert_eq!(normalize(xml).unwrap(), xml);
    }

    #[test]
    fn simple_split() {
        let xml = r#"<w:p><w:r><w:t>{{</w:t></w:r><w:r><w:t>name}}</w:t></w:r></w:p>"#;
        let result = normalize(xml).unwrap();
        assert!(result.contains("{{name}}"));
    }

    #[test]
    fn spellcheck_fragmentation() {
        // Real-world: Word's spell checker creates run boundaries
        let xml = r#"<w:p>
            <w:r><w:t>{% for </w:t></w:r>
            <w:r><w:rPr><w:proofErr/></w:rPr><w:t>item</w:t></w:r>
            <w:r><w:t> in </w:t></w:r>
            <w:r><w:rPr><w:proofErr/></w:rPr><w:t>items</w:t></w:r>
            <w:r><w:t> %}</w:t></w:r>
        </w:p>"#;
        let result = normalize(xml).unwrap();
        assert!(result.contains("{% for item in items %}"));
    }

    #[test]
    fn nested_braces_in_filter() {
        let xml = r#"<w:p>
            <w:r><w:t>{{ x | def</w:t></w:r>
            <w:r><w:t>ault([]) }}</w:t></w:r>
        </w:p>"#;
        let result = normalize(xml).unwrap();
        assert!(result.contains("{{ x | default([]) }}"));
    }

    #[test]
    fn string_with_delimiter() {
        let xml = r#"<w:p>
            <w:r><w:t>{{ "hel</w:t></w:r>
            <w:r><w:t>lo }}" }}</w:t></w:r>
        </w:p>"#;
        let result = normalize(xml).unwrap();
        assert!(result.contains(r#"{{ "hello }}" }}"#));
    }

    #[test]
    fn error_unclosed() {
        let xml = r#"<w:p><w:r><w:t>{{ unclosed</w:t></w:r></w:p>"#;
        assert!(matches!(
            normalize(xml),
            Err(NormalizeError::UnclosedDelimiter { .. })
        ));
    }
}
```

### 11.3 End-to-End Tests

```rust
#[cfg(test)]
mod e2e_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn html_simple() {
        let engine = TemplateEngine::new(EngineConfig::default());
        let template = b"Hello {{ name }}!";
        let data = json!({"name": "World"});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"Hello World!");
    }

    #[test]
    fn html_loop() {
        let engine = TemplateEngine::new(EngineConfig::default());
        let template = b"{% for x in items %}{{ x }}{% endfor %}";
        let data = json!({"items": ["a", "b", "c"]});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"abc");
    }

    #[test]
    fn docx_roundtrip() {
        let engine = TemplateEngine::new(EngineConfig::default());

        // Create a minimal DOCX with template syntax
        let template = create_test_docx("Hello {{ name }}!");
        let data = json!({"name": "World"});

        let result = engine.render(&template, &data).unwrap();

        // Verify output is valid DOCX
        let archive = DocxArchive::from_reader(std::io::Cursor::new(&result)).unwrap();
        let content = &archive.template_files["word/document.xml"];
        assert!(content.contains("Hello World!"));
        assert!(!content.contains("{{"));
    }

    #[test]
    fn docx_table_loop() {
        let engine = TemplateEngine::new(EngineConfig::default());

        let template = create_test_docx_table(
            vec!["Name", "Price"],
            "{% for item in items %}{{ item.name }}|{{ item.price }}{% endfor %}"
        );

        let data = json!({
            "items": [
                {"name": "A", "price": 10},
                {"name": "B", "price": 20}
            ]
        });

        let result = engine.render(&template, &data).unwrap();
        let archive = DocxArchive::from_reader(std::io::Cursor::new(&result)).unwrap();
        let content = &archive.template_files["word/document.xml"];

        // Should have 3 rows: header + 2 data
        assert_eq!(content.matches("<w:tr").count(), 3);
        assert!(content.contains("A"));
        assert!(content.contains("B"));
    }
}
```

### 11.4 Acceptance Criteria

| Feature | Criteria | Test |
|---------|----------|------|
| Variable substitution | `{{ name }}` renders as value | `test_variable_simple` |
| Nested access | `{{ a.b.c }}` traverses objects | `test_variable_nested` |
| Array index | `{{ items[0] }}` accesses by index | `test_variable_array` |
| For loop | `{% for %}` iterates arrays | `test_loop_basic` |
| Loop variables | `loop.index`, `loop.first` work | `test_loop_variables` |
| Conditionals | `{% if %}` evaluates correctly | `test_conditional` |
| Filters | `{{ x \| upper }}` transforms | `test_filter_basic` |
| DOCX normalization | Fragmented expressions merge | `test_normalize_*` |
| DOCX table loops | Rows duplicate per item | `test_docx_table_*` |
| Missing var (strict) | Error raised | `test_missing_strict` |
| Missing var (empty) | Empty string output | `test_missing_empty` |
| CLI basic | Renders file | `test_cli_basic` |

---

## 12. Project Structure

```
template-engine/
├── Cargo.toml
├── src/
│   ├── lib.rs              # Public API exports
│   ├── engine.rs           # TemplateEngine struct
│   ├── config.rs           # Configuration types
│   ├── format.rs           # Format detection
│   ├── error.rs            # Error types
│   ├── filters.rs          # Custom filter implementations
│   ├── docx/
│   │   ├── mod.rs          # DOCX module exports
│   │   ├── archive.rs      # ZIP handling
│   │   ├── normalize.rs    # XML normalization
│   │   └── table_loop.rs   # Table row expansion
│   └── bin/
│       └── main.rs         # CLI entry point
├── tests/
│   ├── normalization.rs    # XML normalization tests
│   ├── table_loops.rs      # Table expansion tests
│   ├── e2e.rs              # End-to-end tests
│   └── cli.rs              # CLI tests
├── fixtures/
│   ├── templates/          # Test template files
│   └── data/               # Test JSON data
└── README.md
```

---

## 13. Implementation Phases

### Phase 1: Core Infrastructure
- [ ] Project setup with dependencies
- [ ] Format detection
- [ ] Basic MiniJinja integration
- [ ] HTML/XML direct rendering
- [ ] Custom filter registration

### Phase 2: DOCX Support
- [ ] ZIP extraction/repackaging
- [ ] XML normalization algorithm
- [ ] Basic DOCX rendering (no table loops)

### Phase 3: Table Loops
- [ ] Table row loop detection
- [ ] Single-row loop expansion
- [ ] Multi-row loop expansion

### Phase 4: CLI & Polish
- [ ] CLI implementation
- [ ] Error message formatting
- [ ] Documentation
- [ ] Performance optimization

---

## Appendix A: MiniJinja vs Custom Implementation

| Aspect | MiniJinja | Custom |
|--------|-----------|--------|
| Syntax parsing | Provided | Must implement |
| Expression eval | Provided | Must implement |
| Built-in filters | 30+ | Must implement all |
| Error messages | Excellent | Must implement |
| Maintenance | Community | Our burden |
| Customization | Filter registration | Full control |
| Bundle size | ~200KB | Variable |
| Correctness | Battle-tested | Risk of bugs |

**Recommendation**: Use MiniJinja. The custom code for DOCX handling is where our value lies; re-implementing a template engine adds risk without benefit.

---

## Appendix B: Example Templates

### B.1 Invoice (DOCX)

What the user types in Word:

```
                        INVOICE #{{ invoice.number }}
                        Date: {{ invoice.date | format_date("%B %d, %Y") }}

Bill To:
{{ customer.name }}
{{ customer.address }}
{{ customer.city }}, {{ customer.state }} {{ customer.zip }}

┌─────────────────────────────────────────────────────────────────┐
│ Description              │ Qty │ Unit Price │ Total             │
├─────────────────────────────────────────────────────────────────┤
│ {% for item in items %}                                         │
│ {{ item.description }}   │ {{ item.qty }} │ ${{ item.price | round(2) }} │ ${{ (item.qty * item.price) | round(2) }} │
│ {% endfor %}                                                    │
├─────────────────────────────────────────────────────────────────┤
│                                    Subtotal: ${{ subtotal | round(2) }} │
│                                    Tax ({{ tax_rate }}%): ${{ tax | round(2) }} │
│                                    TOTAL: ${{ total | round(2) }} │
└─────────────────────────────────────────────────────────────────┘

{% if notes %}
Notes: {{ notes }}
{% endif %}

Thank you for your business!
```

### B.2 Contract (DOCX)

```
                    SERVICE AGREEMENT

This Agreement is entered into on {{ effective_date | format_date("%B %d, %Y") }}

BETWEEN:
{{ provider.name }} ("Provider")
{{ provider.address }}

AND:
{{ client.name }} ("Client")
{{ client.address }}

1. SERVICES

Provider agrees to perform the following services:

{% for service in services %}
   {{ loop.index }}. {{ service.name }}
      {{ service.description }}
      Fee: ${{ service.fee | round(2) }}

{% endfor %}

2. TOTAL COMPENSATION

Total project fee: ${{ total_fee | round(2) }}

{% if payment_schedule %}
Payment Schedule:
{% for payment in payment_schedule %}
   - {{ payment.date | format_date("%m/%d/%Y") }}: ${{ payment.amount | round(2) }}
{% endfor %}
{% endif %}

3. TERM

This agreement begins on {{ start_date | format_date("%B %d, %Y") }} and
{% if end_date %}
ends on {{ end_date | format_date("%B %d, %Y") }}.
{% else %}
continues until terminated by either party with 30 days written notice.
{% endif %}


_______________________________          _______________________________
{{ provider.signatory }}                  {{ client.signatory }}
Provider                                  Client
Date: _______________                     Date: _______________
```

### B.3 HTML Email

```html
<!DOCTYPE html>
<html>
<head>
    <title>{{ subject }}</title>
</head>
<body>
    <h1>Hello {{ recipient.name }}!</h1>

    <p>{{ message }}</p>

    {% if items %}
    <h2>Your Items:</h2>
    <ul>
    {% for item in items %}
        <li>{{ item.name }} - ${{ item.price | round(2) }}</li>
    {% endfor %}
    </ul>
    <p><strong>Total: ${{ total | round(2) }}</strong></p>
    {% endif %}

    <p>
    Best regards,<br>
    {{ sender.name }}
    </p>
</body>
</html>
```

---

## Appendix C: JSON Data Examples

### C.1 Invoice Data

```json
{
  "invoice": {
    "number": "INV-2024-001",
    "date": "2024-01-15"
  },
  "customer": {
    "name": "Acme Corporation",
    "address": "123 Business St",
    "city": "Metropolis",
    "state": "NY",
    "zip": "10001"
  },
  "items": [
    {"description": "Consulting Services", "qty": 10, "price": 150.00},
    {"description": "Software License", "qty": 1, "price": 499.99},
    {"description": "Support Package", "qty": 1, "price": 299.00}
  ],
  "subtotal": 2298.99,
  "tax_rate": 8.5,
  "tax": 195.41,
  "total": 2494.40,
  "notes": "Payment due within 30 days."
}
```

---

*End of Specification*
