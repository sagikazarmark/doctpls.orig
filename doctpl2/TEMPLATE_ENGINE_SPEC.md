# Document Template Engine - Rust Implementation Specification

## 1. Overview

### 1.1 Purpose

A Rust library and CLI tool for rendering document templates with JSON data. Supports HTML, XML, and DOCX formats with Jinja-style template syntax.

### 1.2 Design Goals

- **WYSIWYG Template Authoring**: Templates are created in Microsoft Word (or similar editors), not by editing XML. Users type `{{ name }}` and `{% for item in items %}` directly as document text. The engine handles all XML complexity invisibly.
- **Correctness**: Handle DOCX XML fragmentation correctly (template syntax split across XML runs due to Word's internal formatting)
- **Performance**: Efficient processing suitable for production use
- **Dual Interface**: Usable as both a Rust library and CLI tool
- **Jinja Compatibility**: Template syntax familiar to Jinja2 users
- **Format Preservation**: Output maintains original document formatting and structure

### 1.3 Supported Formats

| Format | Input | Output | Notes |
|--------|-------|--------|-------|
| HTML   | Yes   | Yes    | Direct text processing |
| XML    | Yes   | Yes    | Direct text processing |
| DOCX   | Yes   | Yes    | ZIP extraction, XML normalization required |

### 1.4 Non-Goals (Out of Scope)

- PDF generation/conversion
- Image insertion from data
- Template partials/includes
- User-defined custom filters (built-in set only)
- Watch mode for development
- Batch processing (single document per invocation)

### 1.5 Template Authoring Workflow (Critical Design Requirement)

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

**The user never sees or edits XML.** The challenge this engine solves is that Word internally stores what appears as `{{ name }}` as fragmented XML across multiple `<w:r>` elements (see Section 3.2 and Section 10). The normalization algorithm reconstructs these fragments so the template parser sees complete expressions.

**Example author workflow:**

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
│  • {{ item.name }} - ${{ item.price | format_number(2) }}       │
│  {% endfor %}                                                   │
│                                                                 │
│  Total: ${{ order.total | format_number(2) }}                   │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
                     [Save as .docx]
                              │
                              ▼
              ┌───────────────────────────────┐
              │  Template Engine              │
              │  1. Extract ZIP               │
              │  2. Normalize fragmented XML  │
              │  3. Parse template syntax     │
              │  4. Render with JSON data     │
              │  5. Repackage ZIP             │
              └───────────────────────────────┘
                              │
                              ▼
                    [Output: rendered.docx]
```

---

## 2. Template Syntax

### 2.1 Delimiters

The engine uses Jinja-style delimiters:

| Delimiter | Purpose | Example |
|-----------|---------|---------|
| `{{ ... }}` | Expression/variable output | `{{ user.name }}` |
| `{% ... %}` | Control statements | `{% for item in items %}` |
| `{# ... #}` | Comments (stripped from output) | `{# TODO: fix this #}` |

### 2.2 Variable Access

#### 2.2.1 Simple Variables

```jinja
{{ name }}
{{ title }}
```

#### 2.2.2 Nested Property Access (Dot Notation)

```jinja
{{ customer.name }}
{{ order.shipping.address.city }}
{{ company.contacts[0].email }}
```

#### 2.2.3 Array Index Access

```jinja
{{ items[0] }}
{{ items[0].name }}
{{ matrix[0][1] }}
```

#### 2.2.4 Negative Indexing

```jinja
{{ items[-1] }}          {# Last item #}
{{ items[-2].name }}     {# Second to last item's name #}
```

### 2.3 Control Structures

#### 2.3.1 For Loops

Basic iteration:
```jinja
{% for item in items %}
  {{ item.name }}: {{ item.price }}
{% endfor %}
```

Loop with index access:
```jinja
{% for item in items %}
  {{ loop.index }}: {{ item.name }}    {# 1-based index #}
  {{ loop.index0 }}: {{ item.name }}   {# 0-based index #}
{% endfor %}
```

Loop variables available inside `{% for %}`:

| Variable | Description |
|----------|-------------|
| `loop.index` | Current iteration (1-indexed) |
| `loop.index0` | Current iteration (0-indexed) |
| `loop.first` | True if first iteration |
| `loop.last` | True if last iteration |
| `loop.length` | Total number of items |

Nested loops:
```jinja
{% for category in categories %}
  {{ category.name }}
  {% for product in category.products %}
    - {{ product.name }}
  {% endfor %}
{% endfor %}
```

Loop over object keys (dictionaries):
```jinja
{% for key, value in object %}
  {{ key }}: {{ value }}
{% endfor %}
```

#### 2.3.2 Conditionals

If statement:
```jinja
{% if user.is_active %}
  Active user: {{ user.name }}
{% endif %}
```

If-else:
```jinja
{% if order.total > 100 %}
  Free shipping!
{% else %}
  Shipping: $5.99
{% endif %}
```

If-elif-else:
```jinja
{% if score >= 90 %}
  Grade: A
{% elif score >= 80 %}
  Grade: B
{% elif score >= 70 %}
  Grade: C
{% else %}
  Grade: F
{% endif %}
```

#### 2.3.3 Comparison Operators

| Operator | Description | Example |
|----------|-------------|---------|
| `==` | Equal | `{% if status == "active" %}` |
| `!=` | Not equal | `{% if status != "deleted" %}` |
| `>` | Greater than | `{% if amount > 100 %}` |
| `<` | Less than | `{% if count < 10 %}` |
| `>=` | Greater or equal | `{% if age >= 18 %}` |
| `<=` | Less or equal | `{% if priority <= 5 %}` |

#### 2.3.4 Logical Operators

| Operator | Description | Example |
|----------|-------------|---------|
| `and` | Logical AND | `{% if a and b %}` |
| `or` | Logical OR | `{% if a or b %}` |
| `not` | Logical NOT | `{% if not is_deleted %}` |

Combined:
```jinja
{% if user.is_active and user.role == "admin" %}
  Admin panel access granted
{% endif %}

{% if not items or items.length == 0 %}
  No items found
{% endif %}
```

#### 2.3.5 Truthiness

The following values are considered falsy:
- `null` / `undefined` (missing from JSON)
- `false`
- `0`
- `""` (empty string)
- `[]` (empty array)
- `{}` (empty object)

### 2.4 Filters (Formatters)

Filters transform values using pipe syntax:
```jinja
{{ value | filter_name }}
{{ value | filter_name(arg1, arg2) }}
{{ value | filter1 | filter2 | filter3 }}
```

#### 2.4.1 String Filters

| Filter | Description | Example | Result |
|--------|-------------|---------|--------|
| `lower` | Lowercase | `{{ "HELLO" \| lower }}` | `hello` |
| `upper` | Uppercase | `{{ "hello" \| upper }}` | `HELLO` |
| `capitalize` | First letter uppercase | `{{ "hello world" \| capitalize }}` | `Hello world` |
| `title` | Title case | `{{ "hello world" \| title }}` | `Hello World` |
| `trim` | Remove whitespace | `{{ "  hi  " \| trim }}` | `hi` |
| `truncate(n)` | Truncate to n chars | `{{ "hello world" \| truncate(5) }}` | `hello...` |
| `truncate(n, "")` | Truncate without ellipsis | `{{ "hello world" \| truncate(5, "") }}` | `hello` |
| `replace(old, new)` | Replace substring | `{{ "hello" \| replace("l", "L") }}` | `heLLo` |
| `split(sep)` | Split into array | `{{ "a,b,c" \| split(",") }}` | `["a","b","c"]` |
| `default(val)` | Default if falsy | `{{ name \| default("Anonymous") }}` | Value or default |
| `length` | String/array length | `{{ "hello" \| length }}` | `5` |

#### 2.4.2 Number Filters

| Filter | Description | Example | Result |
|--------|-------------|---------|--------|
| `abs` | Absolute value | `{{ -5 \| abs }}` | `5` |
| `round` | Round to integer | `{{ 3.7 \| round }}` | `4` |
| `round(n)` | Round to n decimals | `{{ 3.14159 \| round(2) }}` | `3.14` |
| `floor` | Round down | `{{ 3.9 \| floor }}` | `3` |
| `ceil` | Round up | `{{ 3.1 \| ceil }}` | `4` |
| `format_number` | Locale number format | `{{ 1234567.89 \| format_number }}` | `1,234,567.89` |
| `format_number(n)` | With decimal places | `{{ 1234.5 \| format_number(2) }}` | `1,234.50` |

#### 2.4.3 Date Filters

Date filters accept ISO 8601 strings or Unix timestamps.

| Filter | Description | Example |
|--------|-------------|---------|
| `date(format)` | Format date | `{{ created_at \| date("%Y-%m-%d") }}` |
| `date_add(n, unit)` | Add time | `{{ date \| date_add(7, "days") }}` |
| `date_sub(n, unit)` | Subtract time | `{{ date \| date_sub(1, "month") }}` |

Date format specifiers (strftime-compatible):

| Specifier | Description | Example |
|-----------|-------------|---------|
| `%Y` | 4-digit year | `2024` |
| `%y` | 2-digit year | `24` |
| `%m` | Month (01-12) | `03` |
| `%d` | Day (01-31) | `15` |
| `%H` | Hour 24h (00-23) | `14` |
| `%I` | Hour 12h (01-12) | `02` |
| `%M` | Minute (00-59) | `30` |
| `%S` | Second (00-59) | `45` |
| `%p` | AM/PM | `PM` |
| `%A` | Full weekday | `Monday` |
| `%a` | Abbrev weekday | `Mon` |
| `%B` | Full month | `March` |
| `%b` | Abbrev month | `Mar` |
| `%Z` | Timezone name | `UTC` |

Date units for `date_add` / `date_sub`:
- `seconds`, `minutes`, `hours`, `days`, `weeks`, `months`, `years`

#### 2.4.4 Array Filters

| Filter | Description | Example |
|--------|-------------|---------|
| `first` | First element | `{{ items \| first }}` |
| `last` | Last element | `{{ items \| last }}` |
| `length` | Array length | `{{ items \| length }}` |
| `join(sep)` | Join to string | `{{ names \| join(", ") }}` |
| `reverse` | Reverse array | `{{ items \| reverse }}` |
| `sort` | Sort ascending | `{{ items \| sort }}` |
| `sort(key)` | Sort by key | `{{ users \| sort("name") }}` |
| `unique` | Remove duplicates | `{{ tags \| unique }}` |
| `sum` | Sum numbers | `{{ prices \| sum }}` |
| `avg` | Average | `{{ scores \| avg }}` |
| `min` | Minimum | `{{ values \| min }}` |
| `max` | Maximum | `{{ values \| max }}` |
| `map(key)` | Extract key from each | `{{ users \| map("name") }}` |
| `filter(key)` | Keep truthy by key | `{{ users \| filter("active") }}` |
| `reject(key)` | Remove truthy by key | `{{ users \| reject("deleted") }}` |

#### 2.4.5 Escape Filters

| Filter | Description | When to Use |
|--------|-------------|-------------|
| `escape` or `e` | HTML entity escape | HTML output (default for HTML) |
| `escape_xml` | XML entity escape | XML output (default for XML) |
| `raw` | No escaping | When value is trusted HTML/XML |

Auto-escaping behavior:
- HTML templates: `{{ value }}` auto-escapes HTML entities
- XML templates: `{{ value }}` auto-escapes XML entities
- DOCX templates: No auto-escaping (content is inside XML CDATA)
- Use `{{ value | raw }}` to disable auto-escaping

#### 2.4.6 Filter Chaining

Filters are applied left to right:
```jinja
{{ name | trim | lower | capitalize }}
{{ price | round(2) | format_number }}
{{ items | sort("date") | last | date("%Y-%m-%d") }}
```

### 2.5 Expressions

#### 2.5.1 Arithmetic in Expressions

```jinja
{{ price * quantity }}
{{ subtotal + tax }}
{{ total / count }}
{{ value % 2 }}
```

#### 2.5.2 String Concatenation

```jinja
{{ first_name ~ " " ~ last_name }}
```

#### 2.5.3 Ternary-style Conditional

```jinja
{{ "Yes" if is_active else "No" }}
{{ user.name if user else "Guest" }}
```

### 2.6 Whitespace Control

By default, whitespace around control statements is preserved. Use `-` to strip:

```jinja
{%- for item in items -%}
  {{ item }}
{%- endfor -%}
```

| Syntax | Effect |
|--------|--------|
| `{%-` | Strip whitespace before |
| `-%}` | Strip whitespace after |
| `{{-` | Strip whitespace before |
| `-}}` | Strip whitespace after |

---

## 3. DOCX-Specific Handling

### 3.1 ZIP Archive Processing

DOCX files are ZIP archives. The engine must:

1. **Extract** the ZIP to a temporary directory or memory
2. **Parse** relevant XML files:
   - `word/document.xml` (main content)
   - `word/header*.xml` (headers)
   - `word/footer*.xml` (footers)
3. **Process** each XML file through the template engine
4. **Repackage** into a valid DOCX ZIP

Files that must be preserved unchanged:
- `[Content_Types].xml`
- `_rels/.rels`
- `word/_rels/document.xml.rels`
- `word/styles.xml`
- `word/settings.xml`
- `word/fontTable.xml`
- `word/theme/*`
- `docProps/*`

### 3.2 XML Tag Normalization (Critical for WYSIWYG Authoring)

**This is the core technology that enables template authoring in Word.** Without XML normalization, users would have to edit raw XML to ensure template expressions aren't fragmented—which defeats the entire purpose of this tool.

When a template author types `{% for item in items %}` in Microsoft Word, Word may store this as multiple separate XML elements. The normalization algorithm transparently reconstructs these fragments, allowing the template engine to parse complete expressions. This happens automatically; the template author is completely unaware of the underlying XML structure.

#### 3.2.1 The Problem

In DOCX, text is structured as:
```xml
<w:p>                    <!-- Paragraph -->
  <w:r>                  <!-- Run (formatting unit) -->
    <w:rPr>...</w:rPr>   <!-- Run properties (bold, italic, etc.) -->
    <w:t>text</w:t>      <!-- Actual text -->
  </w:r>
</w:p>
```

Template syntax like `{{ name }}` may be split across multiple runs:
```xml
<w:p>
  <w:r><w:t>{{</w:t></w:r>
  <w:r><w:rPr><w:b/></w:rPr><w:t> na</w:t></w:r>
  <w:r><w:t>me }}</w:t></w:r>
</w:p>
```

This happens due to:
- Spell check/grammar check marking
- Different formatting applied to portions
- Editing history (revision tracking)
- Copy-paste from different sources

#### 3.2.2 The Solution: Pre-processing Normalization

Before template parsing, the engine must normalize XML by consolidating fragmented template expressions.

**Algorithm: Template Expression Reconstruction**

```
1. For each paragraph (<w:p>) in the document:
   a. Extract all text content from all runs, preserving run boundaries
   b. Scan concatenated text for template delimiters ({{ }}, {% %}, {# #})
   c. If a template expression spans multiple runs:
      i.   Identify the runs involved
      ii.  Merge text content into the first run's <w:t> element
      iii. Remove text from subsequent runs (or remove empty runs)
      iv.  Preserve formatting from the first run of the expression
   d. Repeat until no fragmented expressions remain
```

**Example transformation:**

Before:
```xml
<w:p>
  <w:r><w:t>Hello {{</w:t></w:r>
  <w:r><w:rPr><w:b/></w:rPr><w:t> na</w:t></w:r>
  <w:r><w:t>me }}, welcome!</w:t></w:r>
</w:p>
```

After normalization:
```xml
<w:p>
  <w:r><w:t>Hello {{ name }}, welcome!</w:t></w:r>
</w:p>
```

**Implementation considerations:**

1. **Regex-based detection**: Use regex to find incomplete template expressions
   - Pattern: `\{\{[^}]*$` matches opening `{{` without closing `}}`
   - Pattern: `\{%[^%]*$` matches opening `{%` without closing `%}`

2. **Run tracking**: Maintain mapping between original runs and normalized text positions

3. **Formatting preservation**: When merging runs, use formatting from the run containing the opening delimiter

4. **Nested structures**: Handle nested expressions correctly: `{{ items | default([]) }}`

5. **Edge cases**:
   - Template expressions spanning multiple paragraphs (error)
   - Unmatched delimiters (error)
   - Escaped delimiters (if supported)

#### 3.2.3 Post-processing: Re-fragmentation (Optional)

After template rendering, long text values may need to be split back into multiple runs to maintain Word compatibility. This is generally not required for basic text but may be needed for very long strings.

### 3.3 Table Row Loops in DOCX

Tables in DOCX use this structure:
```xml
<w:tbl>
  <w:tr>  <!-- Row to repeat -->
    <w:tc><w:p><w:r><w:t>{{ item.name }}</w:t></w:r></w:p></w:tc>
    <w:tc><w:p><w:r><w:t>{{ item.price }}</w:t></w:r></w:p></w:tc>
  </w:tr>
</w:tbl>
```

**Detection**: A `{% for %}` tag inside a table row (`<w:tr>`) that contains the corresponding `{% endfor %}` within the same row indicates row repetition.

**Algorithm**:
1. Parse the template and identify for-loops
2. If a for-loop is contained entirely within a `<w:tr>` element:
   - Extract the row as a template fragment
   - Remove the `{% for %}` and `{% endfor %}` tags
   - For each iteration, clone the row and render with iteration data
   - Replace original row with rendered rows
3. If a for-loop spans multiple rows:
   - Treat all rows between `{% for %}` and `{% endfor %}` as the repeat unit

**Example template:**
```xml
<w:tbl>
  <w:tr>
    <w:tc><w:p><w:r><w:t>Name</w:t></w:r></w:p></w:tc>
    <w:tc><w:p><w:r><w:t>Price</w:t></w:r></w:p></w:tc>
  </w:tr>
  <w:tr>
    <w:tc><w:p><w:r><w:t>{% for item in items %}{{ item.name }}</w:t></w:r></w:p></w:tc>
    <w:tc><w:p><w:r><w:t>{{ item.price }}{% endfor %}</w:t></w:r></w:p></w:tc>
  </w:tr>
</w:tbl>
```

**Rendered with `items = [{name: "A", price: 10}, {name: "B", price: 20}]`:**
```xml
<w:tbl>
  <w:tr>
    <w:tc><w:p><w:r><w:t>Name</w:t></w:r></w:p></w:tc>
    <w:tc><w:p><w:r><w:t>Price</w:t></w:r></w:p></w:tc>
  </w:tr>
  <w:tr>
    <w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc>
    <w:tc><w:p><w:r><w:t>10</w:t></w:r></w:p></w:tc>
  </w:tr>
  <w:tr>
    <w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc>
    <w:tc><w:p><w:r><w:t>20</w:t></w:r></w:p></w:tc>
  </w:tr>
</w:tbl>
```

### 3.4 Paragraph Loops in DOCX

For repeating paragraphs:

**Template:**
```xml
<w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p>
<w:p><w:r><w:t>Item: {{ item.name }}</w:t></w:r></w:p>
<w:p><w:r><w:t>{% endfor %}</w:t></w:r></w:p>
```

**Algorithm**:
1. Identify `{% for %}` that starts at paragraph level (not inside table)
2. Collect all paragraphs until `{% endfor %}`
3. For each iteration, clone paragraph group and render
4. Remove control statement paragraphs from output

### 3.5 Conditional Block Removal in DOCX

When `{% if %}` evaluates to false, the enclosed content should be completely removed, including empty paragraphs.

**Template:**
```xml
<w:p><w:r><w:t>{% if show_notes %}</w:t></w:r></w:p>
<w:p><w:r><w:t>Notes: {{ notes }}</w:t></w:r></w:p>
<w:p><w:r><w:t>{% endif %}</w:t></w:r></w:p>
```

If `show_notes` is false, all three paragraphs should be removed to avoid empty lines.

---

## 4. Error Handling

### 4.1 Missing Variable Behavior

The engine supports three modes, configurable at runtime:

| Mode | Behavior | Use Case |
|------|----------|----------|
| `strict` | Return error | Production, fail-fast |
| `preserve` | Keep placeholder as-is | Development, debugging |
| `empty` | Replace with empty string | Lenient rendering |

**CLI flag**: `--missing-variable-behavior <strict|preserve|empty>`

**Library API**:
```rust
enum MissingVariableBehavior {
    Strict,
    Preserve,
    Empty,
}
```

### 4.2 Error Types

```rust
pub enum TemplateError {
    // Parsing errors
    SyntaxError {
        message: String,
        line: usize,
        column: usize,
        context: String,  // surrounding text
    },
    UnmatchedDelimiter {
        delimiter: String,
        position: Position,
    },
    InvalidExpression {
        expression: String,
        reason: String,
    },

    // Rendering errors
    MissingVariable {
        name: String,
        path: String,  // full path like "user.address.city"
    },
    TypeError {
        expected: String,
        found: String,
        context: String,
    },
    FilterError {
        filter: String,
        message: String,
    },
    IndexOutOfBounds {
        index: i64,
        length: usize,
    },

    // DOCX-specific errors
    InvalidDocx {
        message: String,
    },
    CorruptedZip {
        message: String,
    },
    XmlParseError {
        file: String,
        message: String,
    },

    // I/O errors
    IoError {
        operation: String,
        path: PathBuf,
        message: String,
    },
}
```

### 4.3 Error Output Format

**CLI default (human-readable):**
```
Error: Missing variable 'user.email'
  --> template.docx:word/document.xml
   |
 45|   Contact: {{ user.email }}
   |                   ^^^^^ variable not found in data

Hint: The 'user' object exists but has no 'email' field.
      Available fields: name, id, created_at
```

**CLI JSON mode** (`--error-format json`):
```json
{
  "error": "MissingVariable",
  "name": "email",
  "path": "user.email",
  "location": {
    "file": "word/document.xml",
    "line": 45,
    "column": 19
  },
  "context": "Contact: {{ user.email }}",
  "available_fields": ["name", "id", "created_at"]
}
```

---

## 5. Architecture

### 5.1 High-Level Component Diagram

```
┌─────────────────────────────────────────────────────────────────┐
│                         CLI Interface                            │
│  (argument parsing, file I/O, error formatting)                  │
└─────────────────────────────────┬───────────────────────────────┘
                                  │
┌─────────────────────────────────▼───────────────────────────────┐
│                      Public Library API                          │
│  Engine::new() -> render() -> Result<Vec<u8>>                   │
└─────────────────────────────────┬───────────────────────────────┘
                                  │
┌─────────────────────────────────▼───────────────────────────────┐
│                      Format Detection                            │
│  (detect HTML/XML/DOCX from content/extension)                   │
└─────────┬──────────────────────┬────────────────────┬───────────┘
          │                      │                    │
          ▼                      ▼                    ▼
┌─────────────────┐   ┌─────────────────┐   ┌─────────────────────┐
│  HTML Processor │   │  XML Processor  │   │   DOCX Processor    │
│  (direct text)  │   │  (direct text)  │   │                     │
└────────┬────────┘   └────────┬────────┘   │  ┌───────────────┐  │
         │                     │            │  │ ZIP Extractor │  │
         │                     │            │  └───────┬───────┘  │
         │                     │            │          │          │
         │                     │            │  ┌───────▼───────┐  │
         │                     │            │  │ XML Normalizer│  │
         │                     │            │  │ (fix splits)  │  │
         │                     │            │  └───────┬───────┘  │
         │                     │            │          │          │
         └─────────┬───────────┴────────────┼──────────┘          │
                   │                        │                     │
                   ▼                        │  ┌───────────────┐  │
┌─────────────────────────────────┐        │  │ ZIP Packager  │  │
│        Template Engine          │        │  └───────────────┘  │
│                                 │        └─────────────────────┘
│  ┌───────────┐  ┌────────────┐  │
│  │   Lexer   │─▶│   Parser   │  │
│  └───────────┘  └─────┬──────┘  │
│                       │         │
│                ┌──────▼──────┐  │
│                │    AST      │  │
│                └──────┬──────┘  │
│                       │         │
│                ┌──────▼──────┐  │
│                │  Renderer   │  │
│                │  + Filters  │  │
│                └─────────────┘  │
└─────────────────────────────────┘
```

### 5.2 Core Modules

```
src/
├── lib.rs              # Public API
├── cli.rs              # CLI entry point
├── engine.rs           # Main Engine struct
├── lexer.rs            # Tokenization
├── parser.rs           # AST construction
├── ast.rs              # AST node definitions
├── renderer.rs         # AST evaluation
├── value.rs            # Runtime value type
├── filters/
│   ├── mod.rs          # Filter registry
│   ├── string.rs       # String filters
│   ├── number.rs       # Number filters
│   ├── date.rs         # Date filters
│   └── array.rs        # Array filters
├── formats/
│   ├── mod.rs          # Format detection
│   ├── html.rs         # HTML processor
│   ├── xml.rs          # XML processor
│   └── docx/
│       ├── mod.rs      # DOCX processor
│       ├── zip.rs      # ZIP handling
│       ├── normalize.rs # XML normalization
│       └── structure.rs # Table/paragraph detection
└── error.rs            # Error types
```

### 5.3 Processing Pipeline

```
Input Template + JSON Data
         │
         ▼
┌─────────────────────┐
│  1. Format Detection │ ─── Detect HTML/XML/DOCX
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│  2. Preprocessing    │ ─── DOCX: extract ZIP, normalize XML
└──────────┬──────────┘     HTML/XML: pass through
           │
           ▼
┌─────────────────────┐
│  3. Lexing           │ ─── Convert to token stream
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│  4. Parsing          │ ─── Build AST
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│  5. Rendering        │ ─── Evaluate AST with data
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│  6. Postprocessing   │ ─── DOCX: repackage ZIP
└──────────┬──────────┘     HTML/XML: pass through
           │
           ▼
      Output Document
```

---

## 6. Library API

### 6.1 Core Types

```rust
use std::path::Path;
use serde_json::Value as JsonValue;

/// Main template engine
pub struct Engine {
    config: EngineConfig,
}

/// Engine configuration
#[derive(Default, Clone)]
pub struct EngineConfig {
    /// Behavior when a variable is missing from data
    pub missing_variable_behavior: MissingVariableBehavior,

    /// Auto-escape output (HTML entities for HTML, XML entities for XML)
    pub auto_escape: bool,

    /// Strict mode: fail on any warning
    pub strict_mode: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum MissingVariableBehavior {
    #[default]
    Strict,
    Preserve,
    Empty,
}

/// Detected or specified template format
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TemplateFormat {
    Html,
    Xml,
    Docx,
}

/// Compiled template (can be reused with different data)
pub struct Template {
    format: TemplateFormat,
    // internal AST representation
}

/// Result type for template operations
pub type Result<T> = std::result::Result<T, TemplateError>;
```

### 6.2 Engine API

```rust
impl Engine {
    /// Create engine with default configuration
    pub fn new() -> Self;

    /// Create engine with custom configuration
    pub fn with_config(config: EngineConfig) -> Self;

    /// Compile a template from string (format auto-detected or specified)
    pub fn compile(&self, template: &str, format: Option<TemplateFormat>) -> Result<Template>;

    /// Compile a template from file
    pub fn compile_file(&self, path: impl AsRef<Path>) -> Result<Template>;

    /// Compile a template from bytes (for DOCX)
    pub fn compile_bytes(&self, bytes: &[u8], format: TemplateFormat) -> Result<Template>;

    /// Render template with JSON data, returning string (for HTML/XML)
    pub fn render(&self, template: &Template, data: &JsonValue) -> Result<String>;

    /// Render template with JSON data, returning bytes (for DOCX)
    pub fn render_to_bytes(&self, template: &Template, data: &JsonValue) -> Result<Vec<u8>>;

    /// Convenience: compile and render in one step
    pub fn render_str(&self, template: &str, data: &JsonValue) -> Result<String>;

    /// Convenience: compile and render file
    pub fn render_file(
        &self,
        template_path: impl AsRef<Path>,
        data: &JsonValue,
        output_path: impl AsRef<Path>,
    ) -> Result<()>;
}
```

### 6.3 Builder Pattern for Configuration

```rust
impl EngineConfig {
    pub fn new() -> Self;

    pub fn missing_variable_behavior(mut self, behavior: MissingVariableBehavior) -> Self;

    pub fn auto_escape(mut self, enabled: bool) -> Self;

    pub fn strict_mode(mut self, enabled: bool) -> Self;
}

// Usage:
let config = EngineConfig::new()
    .missing_variable_behavior(MissingVariableBehavior::Empty)
    .auto_escape(true);

let engine = Engine::with_config(config);
```

### 6.4 Example Usage

```rust
use template_engine::{Engine, EngineConfig, MissingVariableBehavior};
use serde_json::json;

fn main() -> template_engine::Result<()> {
    // Simple usage
    let engine = Engine::new();

    let template = r#"
        <html>
        <body>
            <h1>Hello, {{ name | capitalize }}!</h1>
            {% for item in items %}
            <p>{{ item }}</p>
            {% endfor %}
        </body>
        </html>
    "#;

    let data = json!({
        "name": "world",
        "items": ["one", "two", "three"]
    });

    let result = engine.render_str(template, &data)?;
    println!("{}", result);

    // DOCX usage
    let engine = Engine::with_config(
        EngineConfig::new()
            .missing_variable_behavior(MissingVariableBehavior::Empty)
    );

    engine.render_file(
        "invoice_template.docx",
        &json!({
            "invoice_number": "INV-001",
            "customer": { "name": "Acme Corp" },
            "items": [
                { "description": "Widget", "price": 10.00 },
                { "description": "Gadget", "price": 25.00 },
            ]
        }),
        "invoice_001.docx",
    )?;

    Ok(())
}
```

---

## 7. CLI Interface

### 7.1 Command Structure

```
template-engine [OPTIONS] <TEMPLATE> [DATA]

ARGUMENTS:
    <TEMPLATE>    Path to template file (.html, .xml, .docx)
    [DATA]        Path to JSON data file (default: read from stdin)

OPTIONS:
    -o, --output <FILE>
            Output file path (default: stdout for HTML/XML, required for DOCX)

    -d, --data <JSON>
            Inline JSON data (alternative to DATA file argument)

    -f, --format <FORMAT>
            Template format: html, xml, docx (default: auto-detect from extension)

    --missing-variable <BEHAVIOR>
            Behavior for missing variables: strict, preserve, empty
            [default: strict]

    --no-auto-escape
            Disable automatic HTML/XML escaping

    --error-format <FORMAT>
            Error output format: human, json [default: human]

    -v, --verbose
            Verbose output (show processing steps)

    -q, --quiet
            Suppress non-error output

    --version
            Print version information

    -h, --help
            Print help information

EXAMPLES:
    # Render HTML template with JSON file
    template-engine template.html data.json -o output.html

    # Render with inline JSON data
    template-engine template.html -d '{"name": "World"}' -o output.html

    # Render DOCX template
    template-engine invoice.docx invoice_data.json -o invoice_001.docx

    # Read data from stdin
    cat data.json | template-engine template.html -o output.html

    # Lenient mode (empty string for missing vars)
    template-engine template.html data.json --missing-variable empty -o output.html
```

### 7.2 Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | Template syntax error |
| 2 | Data parsing error (invalid JSON) |
| 3 | Rendering error (missing variable, type error, etc.) |
| 4 | I/O error (file not found, permission denied) |
| 5 | Invalid arguments |

### 7.3 Example Sessions

**Basic HTML rendering:**
```bash
$ cat template.html
<h1>Hello, {{ name }}!</h1>

$ cat data.json
{"name": "World"}

$ template-engine template.html data.json
<h1>Hello, World!</h1>
```

**DOCX rendering:**
```bash
$ template-engine invoice_template.docx invoice_data.json -o invoice.docx
Rendered successfully: invoice.docx
```

**Error output:**
```bash
$ template-engine template.html data.json
Error: Missing variable 'user.email'
  --> template.html:12:15
   |
12 |   Email: {{ user.email }}
   |               ^^^^^^^^^
   |
   = note: 'user' exists but has no field 'email'
   = hint: available fields: name, id

$ echo $?
3
```

---

## 8. Data Model

### 8.1 Runtime Value Type

```rust
/// Runtime value during template evaluation
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(IndexMap<String, Value>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Number {
    Integer(i64),
    Float(f64),
}

impl Value {
    /// Check if value is truthy
    pub fn is_truthy(&self) -> bool;

    /// Get nested value by path ("user.address.city")
    pub fn get_path(&self, path: &str) -> Option<&Value>;

    /// Convert to string for output
    pub fn to_output_string(&self) -> String;

    /// Iterate if array, error otherwise
    pub fn iter(&self) -> Result<impl Iterator<Item = &Value>>;
}

// Conversion from serde_json::Value
impl From<serde_json::Value> for Value { ... }
```

### 8.2 JSON Data Requirements

- Input must be valid JSON
- Root can be object or array
- All JSON types supported: null, boolean, number, string, array, object
- Numbers preserve integer vs float distinction where possible
- Unicode strings fully supported

---

## 9. AST Definition

### 9.1 Node Types

```rust
/// Root of template AST
pub struct TemplateAst {
    pub nodes: Vec<Node>,
}

/// AST node
pub enum Node {
    /// Raw text (not inside delimiters)
    Text(String),

    /// Comment {# ... #} - removed from output
    Comment(String),

    /// Expression output {{ ... }}
    Output {
        expr: Expression,
        filters: Vec<FilterCall>,
    },

    /// For loop {% for x in y %}...{% endfor %}
    ForLoop {
        variable: String,           // loop variable name
        key_variable: Option<String>, // optional key for {% for k, v in obj %}
        iterable: Expression,       // expression to iterate
        body: Vec<Node>,           // loop body
    },

    /// Conditional {% if %}...{% elif %}...{% else %}...{% endif %}
    Conditional {
        condition: Expression,
        then_branch: Vec<Node>,
        elif_branches: Vec<(Expression, Vec<Node>)>,
        else_branch: Option<Vec<Node>>,
    },
}

/// Expression (evaluates to a value)
pub enum Expression {
    /// Literal value
    Literal(Value),

    /// Variable reference: name, user.email, items[0].price
    Variable(VariablePath),

    /// Binary operation: a + b, x == y
    BinaryOp {
        left: Box<Expression>,
        op: BinaryOperator,
        right: Box<Expression>,
    },

    /// Unary operation: not x, -y
    UnaryOp {
        op: UnaryOperator,
        operand: Box<Expression>,
    },

    /// Ternary: value if condition else other
    Ternary {
        condition: Box<Expression>,
        then_expr: Box<Expression>,
        else_expr: Box<Expression>,
    },

    /// Filter application: value | filter(args)
    Filter {
        value: Box<Expression>,
        filter: FilterCall,
    },
}

/// Path to a variable: user.address.city or items[0].name
pub struct VariablePath {
    pub segments: Vec<PathSegment>,
}

pub enum PathSegment {
    Field(String),        // .field_name
    Index(i64),           // [0] or [-1]
    LoopVariable(String), // Special: loop.index, loop.first, etc.
}

/// Filter invocation
pub struct FilterCall {
    pub name: String,
    pub args: Vec<Expression>,
}

/// Binary operators
pub enum BinaryOperator {
    // Arithmetic
    Add, Sub, Mul, Div, Mod,
    // Comparison
    Eq, Ne, Lt, Le, Gt, Ge,
    // Logical
    And, Or,
    // String
    Concat, // ~
}

pub enum UnaryOperator {
    Not,
    Neg,
}
```

---

## 10. DOCX XML Normalization Algorithm

This section provides comprehensive implementation details for the critical DOCX XML normalization process.

> **Why This Matters**: This algorithm is what makes WYSIWYG template authoring possible. Without it, template authors would need to manually edit XML files to ensure template expressions like `{{ name }}` or `{% for item in items %}` are not fragmented. This algorithm allows users to author templates entirely in Microsoft Word (or any DOCX-compatible editor), typing template syntax as regular text, while the engine handles all XML complexities transparently.

### 10.1 Problem Statement

**Template authors write templates in Word, not XML.** They type `{{ customer.name }}` as visible text in their document. However, Word (and other DOCX editors) store this text as XML, and frequently fragment it across multiple elements for reasons completely invisible to the user.

```
Hello {{ customer.name }}, your order total is {{ order.total | format_number(2) }}.
```

In the underlying XML, this might be stored as:

```xml
<w:p>
  <w:r>
    <w:rPr><w:rFonts w:ascii="Arial"/></w:rPr>
    <w:t>Hello </w:t>
  </w:r>
  <w:r>
    <w:rPr><w:rFonts w:ascii="Arial"/><w:b/></w:rPr>
    <w:t>{{</w:t>
  </w:r>
  <w:r>
    <w:rPr><w:rFonts w:ascii="Arial"/></w:rPr>
    <w:t xml:space="preserve"> customer</w:t>
  </w:r>
  <w:r>
    <w:rPr><w:rFonts w:ascii="Arial"/><w:color w:val="FF0000"/></w:rPr>
    <w:t>.name }}</w:t>
  </w:r>
  <w:r>
    <w:t>, your order total is </w:t>
  </w:r>
  <w:r>
    <w:t>{{ order.total | forma</w:t>
  </w:r>
  <w:r>
    <w:rPr><w:i/></w:rPr>
    <w:t>t_number(2) }}</w:t>
  </w:r>
  <w:r>
    <w:t>.</w:t>
  </w:r>
</w:p>
```

The template parser cannot recognize `{{ customer.name }}` because it's split across 4 separate `<w:r>` elements.

### 10.2 Causes of Text Fragmentation

Text fragmentation occurs due to:

1. **Formatting Changes**: When different parts of text have different formatting (bold, italic, color, font), Word creates separate runs for each formatted region.

2. **Spell/Grammar Check**: Word's proofing tools create run boundaries when marking text. Even if accepted, these boundaries often persist.

3. **Edit History**: The revision tracking system (`rsidR`, `rsidRPr` attributes) creates run boundaries at each edit session.

4. **Copy-Paste**: Pasting text from different sources or documents introduces run boundaries.

5. **Smart Quotes/AutoFormat**: Word's automatic formatting can split text when applying transformations.

6. **Language Settings**: Different language attributes cause separate runs.

7. **Cursor Position During Save**: Where the cursor was when saving can create run boundaries.

### 10.3 Data Structures

```rust
/// Information about a single text run extracted from XML
#[derive(Debug, Clone)]
pub struct RunInfo {
    /// Index of this run in the paragraph
    pub index: usize,

    /// The text content of this run
    pub text: String,

    /// Character offset where this run's text starts in concatenated paragraph text
    pub char_offset: usize,

    /// Character offset where this run's text ends (exclusive)
    pub char_end: usize,

    /// The original XML element (for preserving structure)
    pub xml_element: XmlElement,

    /// Run properties (formatting) - None if no <w:rPr> present
    pub properties: Option<XmlElement>,
}

/// A detected template expression span
#[derive(Debug, Clone)]
pub struct ExpressionSpan {
    /// Character offset where expression starts (inclusive)
    pub start: usize,

    /// Character offset where expression ends (exclusive)
    pub end: usize,

    /// Type of expression
    pub expr_type: ExpressionType,

    /// The full expression text
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpressionType {
    /// {{ ... }} - Variable output
    Output,
    /// {% ... %} - Control statement
    Control,
    /// {# ... #} - Comment
    Comment,
}

/// Result of analyzing which runs an expression spans
#[derive(Debug)]
pub struct ExpressionRunMapping {
    pub expression: ExpressionSpan,

    /// Index of first run containing part of this expression
    pub start_run_idx: usize,

    /// Index of last run containing part of this expression (inclusive)
    pub end_run_idx: usize,

    /// Character offset within start_run where expression begins
    pub offset_in_start_run: usize,

    /// Character offset within end_run where expression ends
    pub offset_in_end_run: usize,
}
```

### 10.4 Complete Algorithm

```rust
/// Main entry point: normalize all DOCX XML content
pub fn normalize_docx_xml(xml: &str) -> Result<String, NormalizationError> {
    let mut doc = parse_xml(xml)?;

    // Find all paragraph elements
    let paragraphs = doc.find_all_mut("w:p");

    for paragraph in paragraphs {
        normalize_paragraph(paragraph)?;
    }

    // Also process table cells (which contain paragraphs)
    // Tables: w:tbl > w:tr > w:tc > w:p
    // The paragraph processing above should handle nested paragraphs,
    // but verify table structure is preserved

    Ok(doc.to_string())
}

/// Normalize a single paragraph
fn normalize_paragraph(paragraph: &mut XmlElement) -> Result<(), NormalizationError> {
    // Step 1: Extract all runs with their text and metadata
    let runs = extract_runs(paragraph);

    if runs.is_empty() {
        return Ok(());
    }

    // Step 2: Build concatenated text and track positions
    let (full_text, run_boundaries) = build_text_with_boundaries(&runs);

    // Step 3: Find all template expressions in the concatenated text
    let expressions = find_all_expressions(&full_text)?;

    if expressions.is_empty() {
        return Ok(());  // No template expressions, nothing to normalize
    }

    // Step 4: Map each expression to the runs it spans
    let mappings = map_expressions_to_runs(&expressions, &runs, &run_boundaries);

    // Step 5: Check if any expression spans multiple runs
    let needs_normalization = mappings.iter().any(|m| m.start_run_idx != m.end_run_idx);

    if !needs_normalization {
        return Ok(());  // All expressions are contained in single runs
    }

    // Step 6: Rebuild the paragraph with merged runs
    let new_runs = rebuild_runs(&runs, &mappings, &full_text);

    // Step 7: Replace paragraph content
    replace_paragraph_runs(paragraph, new_runs);

    Ok(())
}

/// Extract all text runs from a paragraph
fn extract_runs(paragraph: &XmlElement) -> Vec<RunInfo> {
    let mut runs = Vec::new();
    let mut char_offset = 0;

    for (index, child) in paragraph.children().enumerate() {
        if child.name() == "w:r" {
            // Extract text from all <w:t> elements in this run
            let text = extract_run_text(child);
            let char_end = char_offset + text.chars().count();

            // Extract run properties if present
            let properties = child.find_child("w:rPr").cloned();

            runs.push(RunInfo {
                index,
                text: text.clone(),
                char_offset,
                char_end,
                xml_element: child.clone(),
                properties,
            });

            char_offset = char_end;
        }
        // Note: We skip other elements like w:bookmarkStart, w:proofErr, etc.
        // They should be preserved but don't affect text positions
    }

    runs
}

/// Extract text from a run, handling multiple <w:t> elements
fn extract_run_text(run: &XmlElement) -> String {
    let mut text = String::new();

    for child in run.children() {
        if child.name() == "w:t" {
            // Handle xml:space="preserve" attribute
            text.push_str(child.text_content());
        }
        // Note: <w:tab/> should become \t, <w:br/> should become \n
        // but for template parsing we can ignore these
    }

    text
}

/// Build concatenated text and track where each run's text starts
fn build_text_with_boundaries(runs: &[RunInfo]) -> (String, Vec<(usize, usize)>) {
    let mut full_text = String::new();
    let mut boundaries = Vec::new();

    for run in runs {
        let start = full_text.len();
        full_text.push_str(&run.text);
        let end = full_text.len();
        boundaries.push((start, end));
    }

    (full_text, boundaries)
}
```

### 10.5 Expression Detection Algorithm

```rust
/// Find all template expressions in text, handling nesting correctly
fn find_all_expressions(text: &str) -> Result<Vec<ExpressionSpan>, NormalizationError> {
    let mut expressions = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '{' && i + 1 < chars.len() {
            let next = chars[i + 1];

            let (expr_type, close_delim) = match next {
                '{' => (ExpressionType::Output, "}}"),
                '%' => (ExpressionType::Control, "%}"),
                '#' => (ExpressionType::Comment, "#}"),
                _ => {
                    i += 1;
                    continue;
                }
            };

            // Find the closing delimiter, respecting string literals
            match find_closing_delimiter(text, i, close_delim) {
                Ok(end_pos) => {
                    let expr_text = text[i..end_pos].to_string();
                    expressions.push(ExpressionSpan {
                        start: i,
                        end: end_pos,
                        expr_type,
                        text: expr_text,
                    });
                    i = end_pos;
                }
                Err(e) => return Err(e),
            }
        } else {
            i += 1;
        }
    }

    Ok(expressions)
}

/// Find closing delimiter, respecting string literals and nested structures
fn find_closing_delimiter(
    text: &str,
    start: usize,
    close_delim: &str,
) -> Result<usize, NormalizationError> {
    let chars: Vec<char> = text.chars().collect();
    let close_chars: Vec<char> = close_delim.chars().collect();

    let mut i = start + 2;  // Skip opening delimiter
    let mut in_string = false;
    let mut string_char = '"';
    let mut bracket_depth = 0;  // For [] in expressions like default([])
    let mut paren_depth = 0;    // For () in filter arguments

    while i < chars.len() {
        let c = chars[i];

        // Handle string literals
        if !in_string && (c == '"' || c == '\'') {
            in_string = true;
            string_char = c;
            i += 1;
            continue;
        }

        if in_string {
            if c == '\\' && i + 1 < chars.len() {
                // Escaped character, skip both
                i += 2;
                continue;
            }
            if c == string_char {
                in_string = false;
            }
            i += 1;
            continue;
        }

        // Track bracket/paren nesting
        match c {
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            _ => {}
        }

        // Check for closing delimiter (only when not in nested structure)
        if bracket_depth == 0 && paren_depth == 0 {
            let remaining = &text[i..];
            if remaining.starts_with(close_delim) {
                return Ok(i + close_delim.len());
            }
        }

        i += 1;
    }

    // No closing delimiter found
    Err(NormalizationError::UnmatchedDelimiter {
        position: start,
        delimiter: text[start..start.min(start + 2)].to_string(),
        context: extract_context(text, start),
    })
}

/// Extract surrounding context for error messages
fn extract_context(text: &str, pos: usize) -> String {
    let start = pos.saturating_sub(20);
    let end = (pos + 40).min(text.len());
    format!("...{}...", &text[start..end])
}
```

### 10.6 Run Merging Algorithm

```rust
/// Map expressions to the runs they span
fn map_expressions_to_runs(
    expressions: &[ExpressionSpan],
    runs: &[RunInfo],
    boundaries: &[(usize, usize)],
) -> Vec<ExpressionRunMapping> {
    expressions.iter().map(|expr| {
        // Find the run containing the start of the expression
        let start_run_idx = boundaries.iter()
            .position(|(start, end)| expr.start >= *start && expr.start < *end)
            .expect("Expression start not in any run");

        // Find the run containing the end of the expression
        let end_run_idx = boundaries.iter()
            .position(|(start, end)| expr.end > *start && expr.end <= *end)
            .expect("Expression end not in any run");

        // Calculate offsets within runs
        let offset_in_start_run = expr.start - boundaries[start_run_idx].0;
        let offset_in_end_run = expr.end - boundaries[end_run_idx].0;

        ExpressionRunMapping {
            expression: expr.clone(),
            start_run_idx,
            end_run_idx,
            offset_in_start_run,
            offset_in_end_run,
        }
    }).collect()
}

/// Rebuild runs, merging those that contain fragmented expressions
fn rebuild_runs(
    original_runs: &[RunInfo],
    mappings: &[ExpressionRunMapping],
    full_text: &str,
) -> Vec<XmlElement> {
    // Sort mappings by start position
    let mut sorted_mappings = mappings.to_vec();
    sorted_mappings.sort_by_key(|m| m.expression.start);

    // Track which runs have been processed
    let mut processed_runs: HashSet<usize> = HashSet::new();
    let mut result_runs = Vec::new();

    let mut current_run_idx = 0;
    let mut mapping_idx = 0;

    while current_run_idx < original_runs.len() {
        // Check if there's an expression starting at or before this run
        if mapping_idx < sorted_mappings.len() {
            let mapping = &sorted_mappings[mapping_idx];

            if mapping.start_run_idx == current_run_idx {
                // This run starts an expression that may span multiple runs
                if mapping.start_run_idx == mapping.end_run_idx {
                    // Expression is contained in single run, no merge needed
                    if !processed_runs.contains(&current_run_idx) {
                        result_runs.push(original_runs[current_run_idx].xml_element.clone());
                        processed_runs.insert(current_run_idx);
                    }
                } else {
                    // Expression spans multiple runs - merge them
                    let merged = merge_run_range(
                        original_runs,
                        mapping,
                        full_text,
                    );
                    result_runs.push(merged);

                    // Mark all merged runs as processed
                    for idx in mapping.start_run_idx..=mapping.end_run_idx {
                        processed_runs.insert(idx);
                    }

                    // Advance current_run_idx past merged runs
                    current_run_idx = mapping.end_run_idx;
                }

                mapping_idx += 1;
                current_run_idx += 1;
                continue;
            }
        }

        // No expression at this run, copy as-is
        if !processed_runs.contains(&current_run_idx) {
            result_runs.push(original_runs[current_run_idx].xml_element.clone());
        }
        current_run_idx += 1;
    }

    result_runs
}

/// Merge a range of runs into a single run
fn merge_run_range(
    runs: &[RunInfo],
    mapping: &ExpressionRunMapping,
    full_text: &str,
) -> XmlElement {
    // Use formatting from the first run (where the opening delimiter is)
    let first_run = &runs[mapping.start_run_idx];

    // Build the merged text:
    // 1. Text before expression in first run
    // 2. The complete expression
    // 3. Text after expression in last run

    let mut merged_text = String::new();

    // Text before expression in first run (if any)
    let pre_expr_text = &first_run.text[..mapping.offset_in_start_run];
    merged_text.push_str(pre_expr_text);

    // The complete expression text
    merged_text.push_str(&mapping.expression.text);

    // Text after expression in last run (if any)
    let last_run = &runs[mapping.end_run_idx];
    let post_expr_text = &last_run.text[mapping.offset_in_end_run..];
    merged_text.push_str(post_expr_text);

    // Create new run element with merged text
    create_run_element(&merged_text, first_run.properties.as_ref())
}

/// Create a new <w:r> element with the given text and properties
fn create_run_element(text: &str, properties: Option<&XmlElement>) -> XmlElement {
    let mut run = XmlElement::new("w:r");

    // Add run properties if present
    if let Some(props) = properties {
        run.add_child(props.clone());
    }

    // Add text element
    let mut text_elem = XmlElement::new("w:t");

    // Preserve spaces if text starts or ends with whitespace
    if text.starts_with(' ') || text.ends_with(' ') || text.contains("  ") {
        text_elem.set_attribute("xml:space", "preserve");
    }

    text_elem.set_text(text);
    run.add_child(text_elem);

    run
}

/// Replace all runs in a paragraph with new runs
fn replace_paragraph_runs(paragraph: &mut XmlElement, new_runs: Vec<XmlElement>) {
    // Remove existing runs
    paragraph.retain_children(|child| child.name() != "w:r");

    // Add new runs
    for run in new_runs {
        paragraph.add_child(run);
    }
}
```

### 10.7 Edge Cases and Their Handling

#### 10.7.1 Nested Delimiters

```
{{ items | default([{"name": "test"}]) | map("name") }}
```

The algorithm handles this by:
- Tracking bracket depth `[` `]`
- Tracking parenthesis depth `(` `)`
- Only matching closing `}}` when all nested brackets/parens are closed

#### 10.7.2 String Literals Containing Delimiters

```
{{ "Value is: {{" ~ value ~ "}}" }}
{{ 'Use {% if %} for conditions' }}
```

The algorithm handles this by:
- Detecting string boundaries (`"` or `'`)
- Ignoring potential delimiters inside strings
- Handling escaped quotes (`\"` or `\'`)

#### 10.7.3 Multiple Expressions in One Run

```xml
<w:r><w:t>{{ a }} and {{ b }} and {{ c }}</w:t></w:r>
```

This run contains complete expressions - no merging needed. The algorithm:
- Detects that both start and end are in the same run
- Preserves the run unchanged

#### 10.7.4 Adjacent Expressions Spanning Runs

```xml
<w:r><w:t>{{ a }}{{</w:t></w:r>
<w:r><w:t> b }}</w:t></w:r>
```

The algorithm:
- Processes each expression independently
- First expression `{{ a }}` is complete in run 0
- Second expression starts in run 0, ends in run 1 - merge needed

#### 10.7.5 Expression at Run Boundary

```xml
<w:r><w:t>Hello </w:t></w:r>
<w:r><w:t>{{ name }}</w:t></w:r>
<w:r><w:t> World</w:t></w:r>
```

The middle run contains a complete expression - no merging needed. The algorithm preserves all runs.

#### 10.7.6 Deeply Fragmented Expression

```xml
<w:r><w:t>{</w:t></w:r>
<w:r><w:t>{</w:t></w:r>
<w:r><w:t> </w:t></w:r>
<w:r><w:t>n</w:t></w:r>
<w:r><w:t>a</w:t></w:r>
<w:r><w:t>m</w:t></w:r>
<w:r><w:t>e</w:t></w:r>
<w:r><w:t> </w:t></w:r>
<w:r><w:t>}</w:t></w:r>
<w:r><w:t>}</w:t></w:r>
```

This extreme fragmentation (10 runs for `{{ name }}`) is handled correctly by merging all 10 runs into one.

#### 10.7.7 Mixed Content with Expressions

```xml
<w:r><w:t>Dear {{</w:t></w:r>
<w:r><w:t>name}}, your balance is {{</w:t></w:r>
<w:r><w:t>balance | format_number(2)}}</w:t></w:r>
<w:r><w:t>.</w:t></w:r>
```

Multiple expressions split across overlapping runs. The algorithm:
1. First expression spans runs 0-1
2. Second expression spans runs 1-2
3. Careful tracking ensures proper merging

#### 10.7.8 Error: Expression Spanning Paragraphs

```xml
<w:p><w:r><w:t>{{ start_of_expression</w:t></w:r></w:p>
<w:p><w:r><w:t>end_of_expression }}</w:t></w:r></w:p>
```

This is an error condition - expressions cannot span paragraphs. The algorithm:
- Detects unclosed delimiter at end of paragraph
- Reports error with context

### 10.8 Performance Considerations

1. **Single Pass**: The algorithm processes each paragraph once, with O(n) text scanning.

2. **Lazy Processing**: Paragraphs without template delimiters are skipped early.

3. **Minimal Allocations**: Reuse string builders, avoid unnecessary clones.

4. **Preserve Structure**: Only modify runs that need merging; preserve all other XML structure.

### 10.9 Testing the Normalizer

Create DOCX test files with various fragmentation patterns:

```python
# Script to create fragmented DOCX test files
from docx import Document
from docx.oxml.ns import qn
from docx.oxml import OxmlElement

def create_fragmented_template():
    doc = Document()
    p = doc.add_paragraph()

    # Add "{{" as one run
    run1 = p.add_run("{{")
    run1.bold = True

    # Add " name " as another run
    run2 = p.add_run(" name ")

    # Add "}}" as third run
    run3 = p.add_run("}}")
    run3.italic = True

    doc.save("fragmented_test.docx")
```

Then verify the normalizer produces:
- Valid XML output
- Correctly merged expressions
- Preserved formatting from first run

---

## 11. Testing Strategy and Acceptance Criteria

### 11.1 Test Categories Overview

| Category | Purpose | Count Target |
|----------|---------|--------------|
| Unit Tests | Individual component correctness | 200+ |
| Integration Tests | End-to-end rendering | 50+ |
| DOCX-Specific Tests | Format-specific behavior | 40+ |
| Error Handling Tests | Error conditions | 30+ |
| CLI Tests | Command-line interface | 20+ |
| Regression Tests | Prevent bug recurrence | As needed |
| Performance Tests | Benchmark critical paths | 10+ |

### 11.2 Unit Tests

#### 11.2.1 Lexer Tests

**Token Recognition:**
```rust
#[test] fn lex_text_only() { ... }                    // "Hello World" → [Text("Hello World")]
#[test] fn lex_simple_variable() { ... }              // "{{ x }}" → [ExprStart, Ident("x"), ExprEnd]
#[test] fn lex_variable_with_text() { ... }           // "Hi {{ name }}!" → [Text, ExprStart, Ident, ExprEnd, Text]
#[test] fn lex_control_for() { ... }                  // "{% for x in y %}" → [CtrlStart, For, Ident, In, Ident, CtrlEnd]
#[test] fn lex_control_if() { ... }                   // "{% if cond %}" → [CtrlStart, If, Ident, CtrlEnd]
#[test] fn lex_comment() { ... }                      // "{# comment #}" → [Comment("comment")]
#[test] fn lex_filter_chain() { ... }                 // "{{ x | a | b }}" → [..., Pipe, Ident, Pipe, Ident, ...]
#[test] fn lex_filter_with_args() { ... }             // "{{ x | f(1, 2) }}" → [..., Pipe, Ident, LParen, Num, ...]
#[test] fn lex_nested_braces_in_string() { ... }      // '{{ "{{" }}' → handles string literal
#[test] fn lex_whitespace_control() { ... }           // "{%- x -%}" → [CtrlStartStrip, ..., CtrlEndStrip]
```

**Edge Cases:**
```rust
#[test] fn lex_empty_input() { ... }                  // "" → []
#[test] fn lex_only_whitespace() { ... }              // "   " → [Text("   ")]
#[test] fn lex_unclosed_expression() { ... }          // "{{ x" → Error
#[test] fn lex_unclosed_control() { ... }             // "{% for" → Error
#[test] fn lex_nested_quotes() { ... }                // '{{ "he said \"hi\"" }}' → correct string
#[test] fn lex_unicode() { ... }                      // "{{ 名前 }}" → [ExprStart, Ident("名前"), ExprEnd]
#[test] fn lex_consecutive_expressions() { ... }      // "{{ a }}{{ b }}" → two complete expressions
#[test] fn lex_expression_in_expression() { ... }     // "{{ items | default([]) }}" → correct nesting
```

#### 11.2.2 Parser Tests

**Expression Parsing:**
```rust
#[test] fn parse_literal_string() { ... }             // '"hello"' → Literal(String)
#[test] fn parse_literal_number_int() { ... }         // '42' → Literal(Number(Int))
#[test] fn parse_literal_number_float() { ... }       // '3.14' → Literal(Number(Float))
#[test] fn parse_literal_bool() { ... }               // 'true' → Literal(Bool)
#[test] fn parse_literal_null() { ... }               // 'null' → Literal(Null)
#[test] fn parse_variable_simple() { ... }            // 'name' → Variable([Field("name")])
#[test] fn parse_variable_nested() { ... }            // 'a.b.c' → Variable([Field(a), Field(b), Field(c)])
#[test] fn parse_variable_index() { ... }             // 'items[0]' → Variable([Field, Index(0)])
#[test] fn parse_variable_negative_index() { ... }    // 'items[-1]' → Variable([Field, Index(-1)])
#[test] fn parse_variable_mixed() { ... }             // 'a[0].b[1].c' → correct path
#[test] fn parse_binary_arithmetic() { ... }          // 'a + b * c' → correct precedence
#[test] fn parse_binary_comparison() { ... }          // 'a == b' → BinaryOp(Eq)
#[test] fn parse_binary_logical() { ... }             // 'a and b or c' → correct precedence
#[test] fn parse_unary_not() { ... }                  // 'not x' → UnaryOp(Not)
#[test] fn parse_unary_neg() { ... }                  // '-x' → UnaryOp(Neg)
#[test] fn parse_ternary() { ... }                    // 'a if b else c' → Ternary
#[test] fn parse_filter_simple() { ... }              // 'x | lower' → Filter(lower, [])
#[test] fn parse_filter_args() { ... }                // 'x | round(2)' → Filter(round, [2])
#[test] fn parse_filter_chain() { ... }               // 'x | a | b' → nested Filter
#[test] fn parse_parentheses() { ... }                // '(a + b) * c' → correct grouping
```

**Control Structure Parsing:**
```rust
#[test] fn parse_for_simple() { ... }                 // {% for x in y %}...{% endfor %}
#[test] fn parse_for_key_value() { ... }              // {% for k, v in obj %}...{% endfor %}
#[test] fn parse_for_nested() { ... }                 // nested for loops
#[test] fn parse_if_simple() { ... }                  // {% if x %}...{% endif %}
#[test] fn parse_if_else() { ... }                    // {% if x %}...{% else %}...{% endif %}
#[test] fn parse_if_elif() { ... }                    // {% if %}...{% elif %}...{% endif %}
#[test] fn parse_if_elif_else() { ... }               // full if/elif/else chain
#[test] fn parse_nested_if_for() { ... }              // if inside for
#[test] fn parse_nested_for_if() { ... }              // for inside if
#[test] fn parse_complex_condition() { ... }          // {% if a > 1 and b < 2 or c %}
```

**Error Cases:**
```rust
#[test] fn parse_error_missing_endfor() { ... }       // {% for %}... (no endfor)
#[test] fn parse_error_missing_endif() { ... }        // {% if %}... (no endif)
#[test] fn parse_error_mismatched_end() { ... }       // {% for %}...{% endif %}
#[test] fn parse_error_invalid_for() { ... }          // {% for in items %}
#[test] fn parse_error_empty_expression() { ... }     // {{ }}
#[test] fn parse_error_invalid_filter() { ... }       // {{ x | }}
```

#### 11.2.3 Filter Tests

**String Filters:**
```rust
// lower
#[test] fn filter_lower_basic() { assert_eq!(lower("HELLO"), "hello"); }
#[test] fn filter_lower_mixed() { assert_eq!(lower("HeLLo"), "hello"); }
#[test] fn filter_lower_unicode() { assert_eq!(lower("HÉLLO"), "héllo"); }
#[test] fn filter_lower_empty() { assert_eq!(lower(""), ""); }

// upper
#[test] fn filter_upper_basic() { assert_eq!(upper("hello"), "HELLO"); }
#[test] fn filter_upper_unicode() { assert_eq!(upper("héllo"), "HÉLLO"); }

// capitalize
#[test] fn filter_capitalize_basic() { assert_eq!(capitalize("hello world"), "Hello world"); }
#[test] fn filter_capitalize_already() { assert_eq!(capitalize("Hello"), "Hello"); }
#[test] fn filter_capitalize_empty() { assert_eq!(capitalize(""), ""); }

// title
#[test] fn filter_title_basic() { assert_eq!(title("hello world"), "Hello World"); }
#[test] fn filter_title_mixed() { assert_eq!(title("hELLO wORLD"), "Hello World"); }

// trim, trim_start, trim_end
#[test] fn filter_trim_both() { assert_eq!(trim("  hi  "), "hi"); }
#[test] fn filter_trim_start() { assert_eq!(trim_start("  hi"), "hi"); }
#[test] fn filter_trim_end() { assert_eq!(trim_end("hi  "), "hi"); }
#[test] fn filter_trim_none_needed() { assert_eq!(trim("hi"), "hi"); }

// truncate
#[test] fn filter_truncate_basic() { assert_eq!(truncate("hello world", 5), "hello..."); }
#[test] fn filter_truncate_custom_suffix() { assert_eq!(truncate_with("hello", 3, ""), "hel"); }
#[test] fn filter_truncate_no_truncate() { assert_eq!(truncate("hi", 10), "hi"); }
#[test] fn filter_truncate_exact() { assert_eq!(truncate("hello", 5), "hello"); }

// replace
#[test] fn filter_replace_single() { assert_eq!(replace("hello", "l", "L"), "heLLo"); }
#[test] fn filter_replace_multiple() { assert_eq!(replace("aaa", "a", "b"), "bbb"); }
#[test] fn filter_replace_not_found() { assert_eq!(replace("hello", "x", "y"), "hello"); }

// split
#[test] fn filter_split_basic() { assert_eq!(split("a,b,c", ","), vec!["a", "b", "c"]); }
#[test] fn filter_split_no_match() { assert_eq!(split("abc", ","), vec!["abc"]); }
#[test] fn filter_split_empty() { assert_eq!(split("", ","), vec![""]); }

// default
#[test] fn filter_default_null() { assert_eq!(default(null, "N/A"), "N/A"); }
#[test] fn filter_default_empty_string() { assert_eq!(default("", "N/A"), "N/A"); }
#[test] fn filter_default_false() { assert_eq!(default(false, true), true); }
#[test] fn filter_default_has_value() { assert_eq!(default("hi", "N/A"), "hi"); }

// length
#[test] fn filter_length_string() { assert_eq!(length("hello"), 5); }
#[test] fn filter_length_array() { assert_eq!(length(vec![1,2,3]), 3); }
#[test] fn filter_length_empty() { assert_eq!(length(""), 0); }
#[test] fn filter_length_unicode() { assert_eq!(length("日本語"), 3); }  // character count, not bytes

// escape
#[test] fn filter_escape_html() { assert_eq!(escape("<script>"), "&lt;script&gt;"); }
#[test] fn filter_escape_quotes() { assert_eq!(escape("\"'"), "&quot;&#39;"); }
#[test] fn filter_escape_amp() { assert_eq!(escape("a&b"), "a&amp;b"); }
#[test] fn filter_escape_safe() { assert_eq!(escape("hello"), "hello"); }

// pad_start, pad_end
#[test] fn filter_pad_start() { assert_eq!(pad_start("5", 3, "0"), "005"); }
#[test] fn filter_pad_end() { assert_eq!(pad_end("5", 3, "0"), "500"); }
#[test] fn filter_pad_default_char() { assert_eq!(pad_start("hi", 5, " "), "   hi"); }
```

**Number Filters:**
```rust
// abs
#[test] fn filter_abs_negative() { assert_eq!(abs(-5), 5); }
#[test] fn filter_abs_positive() { assert_eq!(abs(5), 5); }
#[test] fn filter_abs_zero() { assert_eq!(abs(0), 0); }
#[test] fn filter_abs_float() { assert_eq!(abs(-3.14), 3.14); }

// round
#[test] fn filter_round_up() { assert_eq!(round(3.6), 4.0); }
#[test] fn filter_round_down() { assert_eq!(round(3.4), 3.0); }
#[test] fn filter_round_half() { assert_eq!(round(3.5), 4.0); }  // round half up
#[test] fn filter_round_precision() { assert_eq!(round_precision(3.567, 2), 3.57); }
#[test] fn filter_round_precision_zero() { assert_eq!(round_precision(3.567, 0), 4.0); }

// floor, ceil
#[test] fn filter_floor_positive() { assert_eq!(floor(3.9), 3.0); }
#[test] fn filter_floor_negative() { assert_eq!(floor(-3.1), -4.0); }
#[test] fn filter_ceil_positive() { assert_eq!(ceil(3.1), 4.0); }
#[test] fn filter_ceil_negative() { assert_eq!(ceil(-3.9), -3.0); }

// format_number
#[test] fn filter_format_number_thousands() { assert_eq!(format_number(1234567), "1,234,567"); }
#[test] fn filter_format_number_precision() { assert_eq!(format_number_precision(1234.5, 2), "1,234.50"); }
#[test] fn filter_format_number_small() { assert_eq!(format_number(42), "42"); }
```

**Date Filters:**
```rust
// date
#[test] fn filter_date_iso() { assert_eq!(date("2024-03-15T10:30:00Z", "%Y-%m-%d"), "2024-03-15"); }
#[test] fn filter_date_full() { assert_eq!(date("2024-03-15", "%B %d, %Y"), "March 15, 2024"); }
#[test] fn filter_date_time() { assert_eq!(date("2024-03-15T14:30:00Z", "%H:%M"), "14:30"); }
#[test] fn filter_date_unix_timestamp() { assert_eq!(date(1710500000, "%Y-%m-%d"), "2024-03-15"); }

// date_add, date_sub
#[test] fn filter_date_add_days() { assert_eq!(date_add("2024-03-15", 7, "days"), "2024-03-22"); }
#[test] fn filter_date_add_months() { assert_eq!(date_add("2024-01-31", 1, "month"), "2024-02-29"); }
#[test] fn filter_date_sub_days() { assert_eq!(date_sub("2024-03-15", 7, "days"), "2024-03-08"); }
#[test] fn filter_date_add_years() { assert_eq!(date_add("2024-02-29", 1, "year"), "2025-02-28"); }
```

**Array Filters:**
```rust
// first, last
#[test] fn filter_first() { assert_eq!(first(vec![1,2,3]), 1); }
#[test] fn filter_first_empty() { assert!(first(vec![]).is_err()); }
#[test] fn filter_last() { assert_eq!(last(vec![1,2,3]), 3); }

// join
#[test] fn filter_join() { assert_eq!(join(vec!["a","b","c"], ", "), "a, b, c"); }
#[test] fn filter_join_empty() { assert_eq!(join(vec![], ", "), ""); }
#[test] fn filter_join_single() { assert_eq!(join(vec!["a"], ", "), "a"); }

// reverse
#[test] fn filter_reverse_array() { assert_eq!(reverse(vec![1,2,3]), vec![3,2,1]); }
#[test] fn filter_reverse_string() { assert_eq!(reverse("hello"), "olleh"); }

// sort
#[test] fn filter_sort_numbers() { assert_eq!(sort(vec![3,1,2]), vec![1,2,3]); }
#[test] fn filter_sort_strings() { assert_eq!(sort(vec!["c","a","b"]), vec!["a","b","c"]); }
#[test] fn filter_sort_by_key() { /* sort by object key */ }

// unique
#[test] fn filter_unique() { assert_eq!(unique(vec![1,2,2,3,3,3]), vec![1,2,3]); }
#[test] fn filter_unique_preserves_order() { assert_eq!(unique(vec![3,1,2,1]), vec![3,1,2]); }

// sum, avg, min, max
#[test] fn filter_sum() { assert_eq!(sum(vec![1,2,3,4]), 10); }
#[test] fn filter_sum_empty() { assert_eq!(sum(vec![]), 0); }
#[test] fn filter_avg() { assert_eq!(avg(vec![1,2,3,4]), 2.5); }
#[test] fn filter_avg_empty() { assert!(avg(vec![]).is_nan()); }
#[test] fn filter_min() { assert_eq!(min(vec![3,1,2]), 1); }
#[test] fn filter_max() { assert_eq!(max(vec![3,1,2]), 3); }

// map
#[test] fn filter_map() { /* extract key from array of objects */ }

// filter, reject
#[test] fn filter_filter_truthy() { /* keep where key is truthy */ }
#[test] fn filter_reject_truthy() { /* remove where key is truthy */ }

// slice
#[test] fn filter_slice_basic() { assert_eq!(slice(vec![1,2,3,4,5], 1, 4), vec![2,3,4]); }
#[test] fn filter_slice_no_end() { assert_eq!(slice(vec![1,2,3,4,5], 2), vec![3,4,5]); }
#[test] fn filter_slice_negative() { assert_eq!(slice(vec![1,2,3,4,5], -2), vec![4,5]); }
```

#### 11.2.4 Value Tests

```rust
// Truthiness
#[test] fn value_truthy_true() { assert!(Value::Bool(true).is_truthy()); }
#[test] fn value_truthy_false() { assert!(!Value::Bool(false).is_truthy()); }
#[test] fn value_truthy_null() { assert!(!Value::Null.is_truthy()); }
#[test] fn value_truthy_zero() { assert!(!Value::Number(0).is_truthy()); }
#[test] fn value_truthy_nonzero() { assert!(Value::Number(1).is_truthy()); }
#[test] fn value_truthy_empty_string() { assert!(!Value::String("".into()).is_truthy()); }
#[test] fn value_truthy_nonempty_string() { assert!(Value::String("x".into()).is_truthy()); }
#[test] fn value_truthy_empty_array() { assert!(!Value::Array(vec![]).is_truthy()); }
#[test] fn value_truthy_nonempty_array() { assert!(Value::Array(vec![Value::Null]).is_truthy()); }
#[test] fn value_truthy_empty_object() { assert!(!Value::Object(indexmap!{}).is_truthy()); }
#[test] fn value_truthy_nonempty_object() { assert!(Value::Object(indexmap!{"a" => Value::Null}).is_truthy()); }

// Path access
#[test] fn value_get_path_simple() { /* obj.get_path("name") */ }
#[test] fn value_get_path_nested() { /* obj.get_path("user.address.city") */ }
#[test] fn value_get_path_array() { /* obj.get_path("items[0].name") */ }
#[test] fn value_get_path_missing() { /* returns None */ }
#[test] fn value_get_path_negative_index() { /* items[-1] */ }

// Output string conversion
#[test] fn value_to_string_string() { assert_eq!(Value::String("hi".into()).to_output_string(), "hi"); }
#[test] fn value_to_string_int() { assert_eq!(Value::Number(42.into()).to_output_string(), "42"); }
#[test] fn value_to_string_float() { assert_eq!(Value::Number(3.14.into()).to_output_string(), "3.14"); }
#[test] fn value_to_string_bool() { assert_eq!(Value::Bool(true).to_output_string(), "true"); }
#[test] fn value_to_string_null() { assert_eq!(Value::Null.to_output_string(), ""); }
```

### 11.3 Integration Tests

#### 11.3.1 HTML Rendering Tests

```rust
// Basic variable substitution
#[test]
fn html_simple_variable() {
    let template = "<p>Hello, {{ name }}!</p>";
    let data = json!({"name": "World"});
    let expected = "<p>Hello, World!</p>";
    assert_render_eq(template, data, expected);
}

// Multiple variables
#[test]
fn html_multiple_variables() {
    let template = "<p>{{ greeting }}, {{ name }}!</p>";
    let data = json!({"greeting": "Hello", "name": "World"});
    let expected = "<p>Hello, World!</p>";
    assert_render_eq(template, data, expected);
}

// Nested access
#[test]
fn html_nested_access() {
    let template = "<p>{{ user.profile.name }}</p>";
    let data = json!({"user": {"profile": {"name": "Alice"}}});
    let expected = "<p>Alice</p>";
    assert_render_eq(template, data, expected);
}

// Array access
#[test]
fn html_array_index() {
    let template = "<p>{{ items[0] }} and {{ items[1] }}</p>";
    let data = json!({"items": ["first", "second"]});
    let expected = "<p>first and second</p>";
    assert_render_eq(template, data, expected);
}

// Negative index
#[test]
fn html_negative_index() {
    let template = "<p>Last: {{ items[-1] }}</p>";
    let data = json!({"items": ["a", "b", "c"]});
    let expected = "<p>Last: c</p>";
    assert_render_eq(template, data, expected);
}

// For loop
#[test]
fn html_for_loop() {
    let template = "<ul>{% for item in items %}<li>{{ item }}</li>{% endfor %}</ul>";
    let data = json!({"items": ["a", "b", "c"]});
    let expected = "<ul><li>a</li><li>b</li><li>c</li></ul>";
    assert_render_eq(template, data, expected);
}

// For loop with loop variables
#[test]
fn html_for_loop_index() {
    let template = "{% for item in items %}{{ loop.index }}:{{ item }} {% endfor %}";
    let data = json!({"items": ["a", "b"]});
    let expected = "1:a 2:b ";
    assert_render_eq(template, data, expected);
}

// For loop first/last
#[test]
fn html_for_loop_first_last() {
    let template = "{% for item in items %}{% if loop.first %}[{% endif %}{{ item }}{% if loop.last %}]{% endif %}{% endfor %}";
    let data = json!({"items": ["a", "b", "c"]});
    let expected = "[abc]";
    assert_render_eq(template, data, expected);
}

// Nested for loops
#[test]
fn html_nested_for_loops() {
    let template = "{% for row in matrix %}{% for cell in row %}{{ cell }}{% endfor %};{% endfor %}";
    let data = json!({"matrix": [[1,2], [3,4]]});
    let expected = "12;34;";
    assert_render_eq(template, data, expected);
}

// For loop over object
#[test]
fn html_for_loop_object() {
    let template = "{% for key, value in obj %}{{ key }}={{ value }} {% endfor %}";
    let data = json!({"obj": {"a": 1, "b": 2}});
    // Note: order may vary, test accordingly
    assert_render_contains(template, data, "a=1");
    assert_render_contains(template, data, "b=2");
}

// Empty loop
#[test]
fn html_for_loop_empty() {
    let template = "{% for item in items %}{{ item }}{% endfor %}";
    let data = json!({"items": []});
    let expected = "";
    assert_render_eq(template, data, expected);
}

// If true
#[test]
fn html_if_true() {
    let template = "{% if show %}visible{% endif %}";
    let data = json!({"show": true});
    let expected = "visible";
    assert_render_eq(template, data, expected);
}

// If false
#[test]
fn html_if_false() {
    let template = "{% if show %}visible{% endif %}";
    let data = json!({"show": false});
    let expected = "";
    assert_render_eq(template, data, expected);
}

// If-else
#[test]
fn html_if_else() {
    let template = "{% if show %}yes{% else %}no{% endif %}";
    let data = json!({"show": false});
    let expected = "no";
    assert_render_eq(template, data, expected);
}

// If-elif-else
#[test]
fn html_if_elif_else() {
    let template = "{% if x == 1 %}one{% elif x == 2 %}two{% else %}other{% endif %}";
    assert_render_eq(template.clone(), json!({"x": 1}), "one");
    assert_render_eq(template.clone(), json!({"x": 2}), "two");
    assert_render_eq(template.clone(), json!({"x": 3}), "other");
}

// Comparison operators
#[test]
fn html_comparisons() {
    assert_render_eq("{% if x == 1 %}y{% endif %}", json!({"x": 1}), "y");
    assert_render_eq("{% if x != 1 %}y{% endif %}", json!({"x": 2}), "y");
    assert_render_eq("{% if x > 1 %}y{% endif %}", json!({"x": 2}), "y");
    assert_render_eq("{% if x >= 1 %}y{% endif %}", json!({"x": 1}), "y");
    assert_render_eq("{% if x < 1 %}y{% endif %}", json!({"x": 0}), "y");
    assert_render_eq("{% if x <= 1 %}y{% endif %}", json!({"x": 1}), "y");
}

// Logical operators
#[test]
fn html_logical_operators() {
    assert_render_eq("{% if a and b %}y{% endif %}", json!({"a": true, "b": true}), "y");
    assert_render_eq("{% if a and b %}y{% endif %}", json!({"a": true, "b": false}), "");
    assert_render_eq("{% if a or b %}y{% endif %}", json!({"a": false, "b": true}), "y");
    assert_render_eq("{% if not a %}y{% endif %}", json!({"a": false}), "y");
}

// Filter chaining
#[test]
fn html_filter_chain() {
    let template = "{{ name | trim | lower | capitalize }}";
    let data = json!({"name": "  HELLO WORLD  "});
    let expected = "Hello world";
    assert_render_eq(template, data, expected);
}

// Arithmetic
#[test]
fn html_arithmetic() {
    assert_render_eq("{{ a + b }}", json!({"a": 1, "b": 2}), "3");
    assert_render_eq("{{ a - b }}", json!({"a": 5, "b": 3}), "2");
    assert_render_eq("{{ a * b }}", json!({"a": 3, "b": 4}), "12");
    assert_render_eq("{{ a / b }}", json!({"a": 10, "b": 4}), "2.5");
    assert_render_eq("{{ a % b }}", json!({"a": 10, "b": 3}), "1");
}

// String concatenation
#[test]
fn html_concat() {
    let template = "{{ first ~ ' ' ~ last }}";
    let data = json!({"first": "John", "last": "Doe"});
    let expected = "John Doe";
    assert_render_eq(template, data, expected);
}

// Ternary
#[test]
fn html_ternary() {
    let template = "{{ 'yes' if active else 'no' }}";
    assert_render_eq(template.clone(), json!({"active": true}), "yes");
    assert_render_eq(template.clone(), json!({"active": false}), "no");
}

// Auto-escape
#[test]
fn html_auto_escape() {
    let template = "<p>{{ content }}</p>";
    let data = json!({"content": "<script>alert('xss')</script>"});
    let expected = "<p>&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;</p>";
    assert_render_eq(template, data, expected);
}

// Raw filter
#[test]
fn html_raw_filter() {
    let template = "{{ content | raw }}";
    let data = json!({"content": "<b>bold</b>"});
    let expected = "<b>bold</b>";
    assert_render_eq(template, data, expected);
}

// Comments removed
#[test]
fn html_comments_removed() {
    let template = "Hello{# this is a comment #} World";
    let data = json!({});
    let expected = "Hello World";
    assert_render_eq(template, data, expected);
}

// Whitespace control
#[test]
fn html_whitespace_control() {
    let template = "a {%- if true -%} b {%- endif -%} c";
    let data = json!({});
    let expected = "abc";
    assert_render_eq(template, data, expected);
}
```

#### 11.3.2 Complex Scenarios

```rust
// Nested loops with conditionals
#[test]
fn html_complex_nested() {
    let template = r#"
{% for category in categories %}
  <h2>{{ category.name }}</h2>
  <ul>
  {% for product in category.products %}
    {% if product.active %}
    <li>{{ product.name }} - ${{ product.price | format_number(2) }}</li>
    {% endif %}
  {% endfor %}
  </ul>
{% endfor %}
"#;
    let data = json!({
        "categories": [
            {
                "name": "Electronics",
                "products": [
                    {"name": "Phone", "price": 999.99, "active": true},
                    {"name": "Tablet", "price": 499.99, "active": false}
                ]
            }
        ]
    });
    let result = render(template, data);
    assert!(result.contains("Electronics"));
    assert!(result.contains("Phone"));
    assert!(result.contains("999.99"));
    assert!(!result.contains("Tablet"));
}

// Aggregations
#[test]
fn html_aggregations() {
    let template = "Total: {{ items | map('price') | sum | format_number(2) }}";
    let data = json!({"items": [{"price": 10}, {"price": 20}, {"price": 30}]});
    let expected = "Total: 60.00";
    assert_render_eq(template, data, expected);
}
```

### 11.4 DOCX-Specific Tests

#### 11.4.1 XML Normalization Tests

```rust
// No normalization needed
#[test]
fn docx_normalize_intact() {
    let xml = r#"<w:p><w:r><w:t>{{ name }}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert_eq!(result, xml);  // Unchanged
}

// Simple split across two runs
#[test]
fn docx_normalize_two_runs() {
    let xml = r#"<w:p><w:r><w:t>{{</w:t></w:r><w:r><w:t> name }}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{{ name }}"));
    assert!(!result.contains("<w:t>{{</w:t>"));
}

// Split across three runs
#[test]
fn docx_normalize_three_runs() {
    let xml = r#"<w:p><w:r><w:t>{</w:t></w:r><w:r><w:t>{</w:t></w:r><w:r><w:t>name}}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{{name}}"));
}

// Split with formatting in middle
#[test]
fn docx_normalize_with_formatting() {
    let xml = r#"<w:p><w:r><w:t>{{</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>name</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    // Expression should be merged, formatting from first run preserved
    assert!(result.contains("{{ name }}") || result.contains("{{name}}"));
}

// Multiple expressions in paragraph
#[test]
fn docx_normalize_multiple_expressions() {
    let xml = r#"<w:p><w:r><w:t>{{ a }}</w:t></w:r><w:r><w:t> and </w:t></w:r><w:r><w:t>{{</w:t></w:r><w:r><w:t>b}}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{{ a }}"));
    assert!(result.contains("{{b}}") || result.contains("{{ b }}"));
}

// Control statement split
#[test]
fn docx_normalize_control_statement() {
    let xml = r#"<w:p><w:r><w:t>{%</w:t></w:r><w:r><w:t> for item in items </w:t></w:r><w:r><w:t>%}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{% for item in items %}"));
}

// Comment split
#[test]
fn docx_normalize_comment() {
    let xml = r#"<w:p><w:r><w:t>{#</w:t></w:r><w:r><w:t> comment </w:t></w:r><w:r><w:t>#}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{# comment #}"));
}

// Nested braces in filter
#[test]
fn docx_normalize_nested_braces() {
    let xml = r#"<w:p><w:r><w:t>{{ items | def</w:t></w:r><w:r><w:t>ault([]) }}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{{ items | default([]) }}"));
}

// String with braces
#[test]
fn docx_normalize_string_literal() {
    let xml = r#"<w:p><w:r><w:t>{{ "{{" }}</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    // Should not be affected, already in single run
    assert_eq!(result, xml);
}

// Preserve text outside expressions
#[test]
fn docx_normalize_preserve_text() {
    let xml = r#"<w:p><w:r><w:t>Hello {{</w:t></w:r><w:r><w:t>name}}, welcome!</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("Hello"));
    assert!(result.contains("welcome!"));
}

// Unmatched opening - error
#[test]
fn docx_normalize_error_unmatched_open() {
    let xml = r#"<w:p><w:r><w:t>{{ unclosed</w:t></w:r></w:p>"#;
    let result = normalize_docx_xml(xml);
    assert!(result.is_err());
}

// ============================================================
// REAL-WORLD WORD AUTHORING SCENARIOS
// These tests simulate actual XML produced by Microsoft Word
// when users type template syntax directly in the document.
// ============================================================

// Spell-check fragmentation: Word marks "items" as misspelled
#[test]
fn docx_normalize_spellcheck_fragmentation() {
    // Word creates separate runs when spell checker marks a word
    let xml = r#"<w:p>
        <w:r><w:t>{% for </w:t></w:r>
        <w:r><w:rPr><w:proofErr w:type="spellStart"/></w:rPr><w:t>item</w:t></w:r>
        <w:r><w:rPr><w:proofErr w:type="spellEnd"/></w:rPr><w:t> in </w:t></w:r>
        <w:r><w:rPr><w:proofErr w:type="spellStart"/></w:rPr><w:t>items</w:t></w:r>
        <w:r><w:rPr><w:proofErr w:type="spellEnd"/></w:rPr><w:t> %}</w:t></w:r>
    </w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{% for item in items %}"));
}

// Revision tracking fragmentation: rsidR attributes create run boundaries
#[test]
fn docx_normalize_revision_tracking() {
    // Different rsidR values indicate different editing sessions
    let xml = r#"<w:p>
        <w:r w:rsidR="00A1B2C3"><w:t>{{</w:t></w:r>
        <w:r w:rsidR="00D4E5F6"><w:t> customer</w:t></w:r>
        <w:r w:rsidR="00A1B2C3"><w:t>.name }}</w:t></w:r>
    </w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{{ customer.name }}"));
}

// Font change mid-expression (user accidentally changed font while typing)
#[test]
fn docx_normalize_font_change() {
    let xml = r#"<w:p>
        <w:r><w:rPr><w:rFonts w:ascii="Arial"/></w:rPr><w:t>{{ user.</w:t></w:r>
        <w:r><w:rPr><w:rFonts w:ascii="Times New Roman"/></w:rPr><w:t>email }}</w:t></w:r>
    </w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{{ user.email }}"));
}

// Copy-paste scenario: user copied part of expression from another document
#[test]
fn docx_normalize_copy_paste() {
    // Different styling and rsid values from copy-paste
    let xml = r#"<w:p>
        <w:r w:rsidR="001A2B3C"><w:rPr><w:sz w:val="24"/></w:rPr><w:t>{% if </w:t></w:r>
        <w:r w:rsidR="00PASTED" w:rsidRPr="00PASTED"><w:rPr><w:sz w:val="28"/><w:color w:val="FF0000"/></w:rPr><w:t>user.is_admin</w:t></w:r>
        <w:r w:rsidR="001A2B3C"><w:rPr><w:sz w:val="24"/></w:rPr><w:t> %}</w:t></w:r>
    </w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{% if user.is_admin %}"));
}

// Language attribute fragmentation
#[test]
fn docx_normalize_language_attributes() {
    let xml = r#"<w:p>
        <w:r><w:rPr><w:lang w:val="en-US"/></w:rPr><w:t>{{ order.</w:t></w:r>
        <w:r><w:rPr><w:lang w:val="de-DE"/></w:rPr><w:t>total }}</w:t></w:r>
    </w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{{ order.total }}"));
}

// Complex real-world: for-loop typed character by character with Word auto-saves
#[test]
fn docx_normalize_extreme_fragmentation() {
    // Worst case: nearly every character in its own run
    let xml = r#"<w:p>
        <w:r><w:t>{</w:t></w:r>
        <w:r><w:t>%</w:t></w:r>
        <w:r><w:t> </w:t></w:r>
        <w:r><w:t>f</w:t></w:r>
        <w:r><w:t>o</w:t></w:r>
        <w:r><w:t>r</w:t></w:r>
        <w:r><w:t> </w:t></w:r>
        <w:r><w:t>x</w:t></w:r>
        <w:r><w:t> </w:t></w:r>
        <w:r><w:t>i</w:t></w:r>
        <w:r><w:t>n</w:t></w:r>
        <w:r><w:t> </w:t></w:r>
        <w:r><w:t>i</w:t></w:r>
        <w:r><w:t>t</w:t></w:r>
        <w:r><w:t>e</w:t></w:r>
        <w:r><w:t>m</w:t></w:r>
        <w:r><w:t>s</w:t></w:r>
        <w:r><w:t> </w:t></w:r>
        <w:r><w:t>%</w:t></w:r>
        <w:r><w:t>}</w:t></w:r>
    </w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{% for x in items %}"));
}

// Real-world invoice template line
#[test]
fn docx_normalize_realistic_invoice_line() {
    let xml = r#"<w:p>
        <w:r><w:rPr><w:b/></w:rPr><w:t>Total: </w:t></w:r>
        <w:r><w:t>$</w:t></w:r>
        <w:r><w:t>{{</w:t></w:r>
        <w:r><w:rPr><w:color w:val="0000FF"/></w:rPr><w:t> order.total </w:t></w:r>
        <w:r><w:t>|</w:t></w:r>
        <w:r><w:rPr><w:i/></w:rPr><w:t> format_number</w:t></w:r>
        <w:r><w:t>(2) }}</w:t></w:r>
    </w:p>"#;
    let result = normalize_docx_xml(xml).unwrap();
    assert!(result.contains("{{ order.total | format_number(2) }}"));
    assert!(result.contains("Total:")); // Preserve surrounding text
}
```

#### 11.4.2 Table Row Loop Tests

```rust
// Simple table row loop
#[test]
fn docx_table_row_loop() {
    let template_xml = create_table_template(vec![
        vec!["Name", "Price"],
        vec!["{% for item in items %}{{ item.name }}", "{{ item.price }}{% endfor %}"],
    ]);
    let data = json!({"items": [
        {"name": "A", "price": 10},
        {"name": "B", "price": 20}
    ]});
    let result = render_docx_xml(&template_xml, &data);

    // Should have 3 rows: header + 2 data rows
    assert_eq!(count_table_rows(&result), 3);
    assert!(result.contains("A"));
    assert!(result.contains("B"));
    assert!(!result.contains("{% for"));
}

// Empty array - no rows
#[test]
fn docx_table_row_loop_empty() {
    let template_xml = create_table_template(vec![
        vec!["Name"],
        vec!["{% for item in items %}{{ item.name }}{% endfor %}"],
    ]);
    let data = json!({"items": []});
    let result = render_docx_xml(&template_xml, &data);

    assert_eq!(count_table_rows(&result), 1);  // Only header
}

// Multiple row template
#[test]
fn docx_table_multi_row_loop() {
    let template_xml = create_table_template(vec![
        vec!["Header"],
        vec!["{% for item in items %}"],
        vec!["{{ item.name }}"],
        vec!["{{ item.description }}"],
        vec!["{% endfor %}"],
    ]);
    let data = json!({"items": [{"name": "A", "description": "Desc A"}]});
    let result = render_docx_xml(&template_xml, &data);

    // Should have: header + 2 rows per item
    assert!(result.contains("A"));
    assert!(result.contains("Desc A"));
}
```

#### 11.4.3 Paragraph Loop Tests

```rust
// Simple paragraph loop
#[test]
fn docx_paragraph_loop() {
    let template_xml = r#"
<w:body>
<w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p>
<w:p><w:r><w:t>Item: {{ item }}</w:t></w:r></w:p>
<w:p><w:r><w:t>{% endfor %}</w:t></w:r></w:p>
</w:body>
"#;
    let data = json!({"items": ["A", "B", "C"]});
    let result = render_docx_xml(template_xml, &data);

    assert_eq!(count_paragraphs(&result), 3);  // 3 items
    assert!(result.contains("Item: A"));
    assert!(result.contains("Item: B"));
    assert!(result.contains("Item: C"));
    assert!(!result.contains("{% for"));
}
```

#### 11.4.4 Conditional Block Tests

```rust
// Conditional removes paragraph
#[test]
fn docx_conditional_removes_paragraph() {
    let template_xml = r#"
<w:body>
<w:p><w:r><w:t>Always visible</w:t></w:r></w:p>
<w:p><w:r><w:t>{% if show_notes %}</w:t></w:r></w:p>
<w:p><w:r><w:t>Notes: {{ notes }}</w:t></w:r></w:p>
<w:p><w:r><w:t>{% endif %}</w:t></w:r></w:p>
</w:body>
"#;
    let data = json!({"show_notes": false});
    let result = render_docx_xml(template_xml, &data);

    assert!(result.contains("Always visible"));
    assert!(!result.contains("Notes:"));
    assert!(!result.contains("{% if"));
}
```

#### 11.4.5 ZIP Round-trip Tests

```rust
// Basic round-trip
#[test]
fn docx_zip_roundtrip() {
    let template_bytes = include_bytes!("fixtures/templates/simple.docx");
    let data = json!({"name": "Test"});

    let result_bytes = render_docx(template_bytes, &data).unwrap();

    // Verify it's a valid ZIP
    let cursor = std::io::Cursor::new(&result_bytes);
    let mut archive = zip::ZipArchive::new(cursor).unwrap();

    // Check required files exist
    assert!(archive.by_name("[Content_Types].xml").is_ok());
    assert!(archive.by_name("word/document.xml").is_ok());

    // Verify content
    let mut doc = String::new();
    archive.by_name("word/document.xml").unwrap().read_to_string(&mut doc).unwrap();
    assert!(doc.contains("Test"));
}

// Preserves styles
#[test]
fn docx_preserves_styles() {
    let template_bytes = include_bytes!("fixtures/templates/styled.docx");
    let data = json!({"name": "Test"});

    let result_bytes = render_docx(template_bytes, &data).unwrap();

    let cursor = std::io::Cursor::new(&result_bytes);
    let mut archive = zip::ZipArchive::new(cursor).unwrap();

    // Styles file should be unchanged
    let original_archive = zip::ZipArchive::new(std::io::Cursor::new(template_bytes)).unwrap();
    // Compare styles.xml
}

// Opens in Word/LibreOffice
#[test]
#[ignore]  // Manual verification
fn docx_opens_in_word() {
    // Generate file and verify manually
}
```

### 11.5 Error Handling Tests

```rust
// Missing variable - strict mode
#[test]
fn error_missing_variable_strict() {
    let engine = Engine::with_config(
        EngineConfig::new().missing_variable_behavior(MissingVariableBehavior::Strict)
    );
    let result = engine.render_str("{{ missing }}", &json!({}));
    assert!(matches!(result, Err(TemplateError::MissingVariable { .. })));
}

// Missing variable - preserve mode
#[test]
fn error_missing_variable_preserve() {
    let engine = Engine::with_config(
        EngineConfig::new().missing_variable_behavior(MissingVariableBehavior::Preserve)
    );
    let result = engine.render_str("{{ missing }}", &json!({})).unwrap();
    assert_eq!(result, "{{ missing }}");
}

// Missing variable - empty mode
#[test]
fn error_missing_variable_empty() {
    let engine = Engine::with_config(
        EngineConfig::new().missing_variable_behavior(MissingVariableBehavior::Empty)
    );
    let result = engine.render_str("{{ missing }}", &json!({})).unwrap();
    assert_eq!(result, "");
}

// Type error in filter
#[test]
fn error_filter_type_error() {
    let result = render("{{ name | round }}", json!({"name": "hello"}));
    assert!(matches!(result, Err(TemplateError::TypeError { .. })));
}

// Index out of bounds
#[test]
fn error_index_out_of_bounds() {
    let result = render("{{ items[10] }}", json!({"items": [1, 2, 3]}));
    assert!(matches!(result, Err(TemplateError::IndexOutOfBounds { .. })));
}

// Syntax error - unclosed delimiter
#[test]
fn error_syntax_unclosed() {
    let result = compile("{{ unclosed");
    assert!(matches!(result, Err(TemplateError::UnmatchedDelimiter { .. })));
}

// Syntax error - missing endfor
#[test]
fn error_syntax_missing_endfor() {
    let result = compile("{% for x in y %}content");
    assert!(matches!(result, Err(TemplateError::SyntaxError { .. })));
}

// Invalid JSON data
#[test]
fn error_invalid_json() {
    let result = Engine::new().render_str("{{ x }}", &serde_json::from_str("invalid").unwrap_err());
    // Should handle gracefully
}

// Invalid DOCX file
#[test]
fn error_invalid_docx() {
    let result = Engine::new().compile_bytes(b"not a zip file", TemplateFormat::Docx);
    assert!(matches!(result, Err(TemplateError::InvalidDocx { .. })));
}

// Corrupted ZIP
#[test]
fn error_corrupted_zip() {
    let mut corrupted = include_bytes!("fixtures/templates/simple.docx").to_vec();
    corrupted[100] = 0xFF;  // Corrupt a byte
    let result = Engine::new().compile_bytes(&corrupted, TemplateFormat::Docx);
    assert!(matches!(result, Err(TemplateError::CorruptedZip { .. })));
}
```

### 11.6 CLI Tests

```rust
// Basic render
#[test]
fn cli_basic_render() {
    let output = Command::new(CLI_PATH)
        .args(&["tests/fixtures/templates/simple.html", "tests/fixtures/data/simple.json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Hello, World!"));
}

// Output to file
#[test]
fn cli_output_file() {
    let temp = tempfile::NamedTempFile::new().unwrap();
    let output = Command::new(CLI_PATH)
        .args(&["tests/fixtures/templates/simple.html", "tests/fixtures/data/simple.json", "-o", temp.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(std::fs::read_to_string(temp.path()).unwrap().contains("Hello"));
}

// Inline data
#[test]
fn cli_inline_data() {
    let output = Command::new(CLI_PATH)
        .args(&["tests/fixtures/templates/simple.html", "-d", r#"{"name": "Test"}"#])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Test"));
}

// Stdin data
#[test]
fn cli_stdin_data() {
    let output = Command::new(CLI_PATH)
        .args(&["tests/fixtures/templates/simple.html"])
        .stdin(std::process::Stdio::piped())
        .output()
        .unwrap();
    // Would need to write to stdin
}

// Missing variable modes
#[test]
fn cli_missing_variable_strict() {
    let output = Command::new(CLI_PATH)
        .args(&["tests/fixtures/templates/missing_var.html", "-d", "{}", "--missing-variable", "strict"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn cli_missing_variable_empty() {
    let output = Command::new(CLI_PATH)
        .args(&["tests/fixtures/templates/missing_var.html", "-d", "{}", "--missing-variable", "empty"])
        .output()
        .unwrap();
    assert!(output.status.success());
}

// Error format JSON
#[test]
fn cli_error_format_json() {
    let output = Command::new(CLI_PATH)
        .args(&["tests/fixtures/templates/missing_var.html", "-d", "{}", "--missing-variable", "strict", "--error-format", "json"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let error: serde_json::Value = serde_json::from_str(&stderr).unwrap();
    assert!(error.get("error").is_some());
}

// DOCX requires output file
#[test]
fn cli_docx_requires_output() {
    let output = Command::new(CLI_PATH)
        .args(&["tests/fixtures/templates/simple.docx", "-d", "{}"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(5));
}

// Version flag
#[test]
fn cli_version() {
    let output = Command::new(CLI_PATH)
        .args(&["--version"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
}

// Help flag
#[test]
fn cli_help() {
    let output = Command::new(CLI_PATH)
        .args(&["--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("USAGE"));
}
```

### 11.7 Performance Tests

```rust
// Baseline: simple substitution
#[bench]
fn bench_simple_substitution(b: &mut Bencher) {
    let engine = Engine::new();
    let template = engine.compile("Hello, {{ name }}!", None).unwrap();
    let data = json!({"name": "World"});
    b.iter(|| engine.render(&template, &data));
}

// 1000 iteration loop
#[bench]
fn bench_loop_1000(b: &mut Bencher) {
    let engine = Engine::new();
    let template = engine.compile("{% for i in items %}{{ i }}{% endfor %}", None).unwrap();
    let data = json!({"items": (0..1000).collect::<Vec<_>>()});
    b.iter(|| engine.render(&template, &data));
}

// Deeply nested access
#[bench]
fn bench_nested_access(b: &mut Bencher) {
    let engine = Engine::new();
    let template = engine.compile("{{ a.b.c.d.e.f.g.h.i.j }}", None).unwrap();
    let data = json!({
        "a": {"b": {"c": {"d": {"e": {"f": {"g": {"h": {"i": {"j": "value"}}}}}}}}}
    });
    b.iter(|| engine.render(&template, &data));
}

// Filter chain
#[bench]
fn bench_filter_chain(b: &mut Bencher) {
    let engine = Engine::new();
    let template = engine.compile("{{ text | trim | lower | capitalize | truncate(100) }}", None).unwrap();
    let data = json!({"text": "  HELLO WORLD THIS IS A TEST  "});
    b.iter(|| engine.render(&template, &data));
}

// DOCX normalization
#[bench]
fn bench_docx_normalize(b: &mut Bencher) {
    let xml = generate_fragmented_xml(100);  // 100 fragmented expressions
    b.iter(|| normalize_docx_xml(&xml));
}

// Full DOCX render
#[bench]
fn bench_docx_full(b: &mut Bencher) {
    let template_bytes = include_bytes!("fixtures/templates/complex.docx");
    let data = json!({
        "items": (0..100).map(|i| json!({"name": format!("Item {}", i), "price": i * 10})).collect::<Vec<_>>()
    });
    b.iter(|| render_docx(template_bytes, &data));
}
```

### 11.8 Test Fixtures Directory Structure

```
tests/
├── fixtures/
│   ├── templates/
│   │   ├── html/
│   │   │   ├── simple.html                 # Basic variable substitution
│   │   │   ├── loops.html                  # For loops
│   │   │   ├── conditionals.html           # If/elif/else
│   │   │   ├── filters.html                # Various filters
│   │   │   ├── nested.html                 # Nested loops and conditionals
│   │   │   ├── whitespace.html             # Whitespace control
│   │   │   ├── escape.html                 # Auto-escaping
│   │   │   ├── arithmetic.html             # Arithmetic expressions
│   │   │   └── complex.html                # All features combined
│   │   ├── xml/
│   │   │   ├── simple.xml
│   │   │   ├── namespaced.xml              # XML with namespaces
│   │   │   └── cdata.xml                   # CDATA sections
│   │   └── docx/
│   │       ├── simple.docx                 # Basic variable
│   │       ├── styled.docx                 # With formatting
│   │       ├── table_loop.docx             # Table row loops
│   │       ├── paragraph_loop.docx         # Paragraph loops
│   │       ├── conditional.docx            # Conditional blocks
│   │       ├── fragmented_2_runs.docx      # Tags split across 2 runs
│   │       ├── fragmented_3_runs.docx      # Tags split across 3 runs
│   │       ├── fragmented_formatted.docx   # Tags with different formatting
│   │       ├── fragmented_multiple.docx    # Multiple fragmented tags
│   │       ├── headers_footers.docx        # With headers and footers
│   │       ├── complex.docx                # All features
│   │       └── large.docx                  # Performance testing (1000+ elements)
│   ├── data/
│   │   ├── simple.json                     # {"name": "World"}
│   │   ├── nested.json                     # Deeply nested object
│   │   ├── arrays.json                     # Various array structures
│   │   ├── types.json                      # All JSON types
│   │   ├── unicode.json                    # Unicode strings
│   │   ├── invoice.json                    # Invoice-style data
│   │   ├── report.json                     # Report-style data
│   │   ├── empty.json                      # {}
│   │   ├── null_values.json                # Contains nulls
│   │   └── large.json                      # Large dataset for perf
│   └── expected/
│       ├── html/
│       │   ├── simple.html
│       │   ├── loops.html
│       │   └── ...
│       └── xml/
│           └── ...
├── unit/
│   ├── lexer_tests.rs
│   ├── parser_tests.rs
│   ├── filter_tests.rs
│   ├── value_tests.rs
│   └── normalize_tests.rs
├── integration/
│   ├── html_tests.rs
│   ├── xml_tests.rs
│   └── docx_tests.rs
├── cli_tests.rs
└── bench/
    └── benchmarks.rs
```

### 11.9 Acceptance Criteria Summary

#### 11.9.1 Core Functionality

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| CORE-001 | Variable substitution works for simple values | `html_simple_variable` |
| CORE-002 | Nested property access works (dot notation) | `html_nested_access` |
| CORE-003 | Array index access works (positive/negative) | `html_array_index`, `html_negative_index` |
| CORE-004 | For loops iterate over arrays | `html_for_loop` |
| CORE-005 | For loops provide loop variables | `html_for_loop_index`, `html_for_loop_first_last` |
| CORE-006 | Nested for loops work correctly | `html_nested_for_loops` |
| CORE-007 | For loops over objects work | `html_for_loop_object` |
| CORE-008 | Empty arrays produce no output | `html_for_loop_empty` |
| CORE-009 | If statements evaluate correctly | `html_if_true`, `html_if_false` |
| CORE-010 | If-else works correctly | `html_if_else` |
| CORE-011 | If-elif-else chains work | `html_if_elif_else` |
| CORE-012 | All comparison operators work | `html_comparisons` |
| CORE-013 | Logical operators work | `html_logical_operators` |
| CORE-014 | All string filters work correctly | `filter_*` tests |
| CORE-015 | All number filters work correctly | `filter_*` tests |
| CORE-016 | All date filters work correctly | `filter_*` tests |
| CORE-017 | All array filters work correctly | `filter_*` tests |
| CORE-018 | Filter chaining works | `html_filter_chain` |
| CORE-019 | Arithmetic expressions evaluate | `html_arithmetic` |
| CORE-020 | String concatenation works | `html_concat` |
| CORE-021 | Ternary expressions work | `html_ternary` |
| CORE-022 | Comments are removed from output | `html_comments_removed` |
| CORE-023 | Whitespace control works | `html_whitespace_control` |

#### 11.9.2 HTML/XML Specific

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| HTML-001 | Auto-escaping prevents XSS | `html_auto_escape` |
| HTML-002 | Raw filter disables escaping | `html_raw_filter` |
| XML-001 | XML namespaces are preserved | `xml_namespaced` |
| XML-002 | CDATA sections handled correctly | `xml_cdata` |

#### 11.9.3 DOCX Specific

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| DOCX-001 | ZIP extraction works | `docx_zip_roundtrip` |
| DOCX-002 | ZIP repackaging produces valid DOCX | `docx_zip_roundtrip` |
| DOCX-003 | Styles are preserved | `docx_preserves_styles` |
| DOCX-004 | Tags split across 2 runs are normalized | `docx_normalize_two_runs` |
| DOCX-005 | Tags split across 3+ runs are normalized | `docx_normalize_three_runs` |
| DOCX-006 | Formatting in split tags handled | `docx_normalize_with_formatting` |
| DOCX-007 | Multiple split tags in paragraph handled | `docx_normalize_multiple_expressions` |
| DOCX-008 | Control statements are normalized | `docx_normalize_control_statement` |
| DOCX-009 | Nested braces in filters handled | `docx_normalize_nested_braces` |
| DOCX-010 | Text outside expressions preserved | `docx_normalize_preserve_text` |
| DOCX-011 | Table row loops expand correctly | `docx_table_row_loop` |
| DOCX-012 | Empty arrays produce no table rows | `docx_table_row_loop_empty` |
| DOCX-013 | Multi-row templates expand | `docx_table_multi_row_loop` |
| DOCX-014 | Paragraph loops work | `docx_paragraph_loop` |
| DOCX-015 | Conditional blocks remove content | `docx_conditional_removes_paragraph` |
| DOCX-016 | Headers/footers are processed | `docx_headers_footers` |
| DOCX-017 | Output opens in Word without errors | `docx_opens_in_word` (manual) |
| DOCX-018 | Output opens in LibreOffice without errors | Manual verification |

#### 11.9.4 Error Handling

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| ERR-001 | Missing variable in strict mode errors | `error_missing_variable_strict` |
| ERR-002 | Missing variable in preserve mode keeps placeholder | `error_missing_variable_preserve` |
| ERR-003 | Missing variable in empty mode outputs empty string | `error_missing_variable_empty` |
| ERR-004 | Type errors are reported with context | `error_filter_type_error` |
| ERR-005 | Index out of bounds errors are reported | `error_index_out_of_bounds` |
| ERR-006 | Unclosed delimiters are detected | `error_syntax_unclosed` |
| ERR-007 | Missing endfor/endif detected | `error_syntax_missing_endfor` |
| ERR-008 | Invalid DOCX detected | `error_invalid_docx` |
| ERR-009 | Corrupted ZIP detected | `error_corrupted_zip` |
| ERR-010 | Error messages include line/column | Verify error format |
| ERR-011 | Error messages include context | Verify error format |
| ERR-012 | JSON error format works | `cli_error_format_json` |

#### 11.9.5 CLI

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| CLI-001 | Basic rendering works | `cli_basic_render` |
| CLI-002 | Output to file works | `cli_output_file` |
| CLI-003 | Inline JSON data works | `cli_inline_data` |
| CLI-004 | Stdin data works | `cli_stdin_data` |
| CLI-005 | Missing variable modes work | `cli_missing_variable_*` |
| CLI-006 | JSON error format works | `cli_error_format_json` |
| CLI-007 | DOCX requires output file | `cli_docx_requires_output` |
| CLI-008 | Version flag works | `cli_version` |
| CLI-009 | Help flag works | `cli_help` |
| CLI-010 | Exit codes are correct | Various tests |

#### 11.9.6 Performance

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| PERF-001 | Simple substitution < 10μs | `bench_simple_substitution` |
| PERF-002 | 1000 iteration loop < 10ms | `bench_loop_1000` |
| PERF-003 | Deep nesting doesn't cause stack overflow | `bench_nested_access` |
| PERF-004 | Large DOCX (100 items) < 500ms | `bench_docx_full` |
| PERF-005 | XML normalization < 100μs per expression | `bench_docx_normalize` |

### 11.10 Test Coverage Requirements

**Minimum coverage targets:**

| Component | Line Coverage | Branch Coverage |
|-----------|---------------|-----------------|
| Lexer | 95% | 90% |
| Parser | 95% | 90% |
| Renderer | 90% | 85% |
| Filters | 95% | 90% |
| DOCX Normalizer | 95% | 95% |
| DOCX ZIP handling | 90% | 85% |
| Error handling | 90% | 85% |
| CLI | 85% | 80% |
| **Overall** | **90%** | **85%** |

---

## 12. Dependencies (Suggested Crates)

```toml
[dependencies]
# CLI
clap = { version = "4", features = ["derive"] }

# JSON
serde = { version = "1", features = ["derive"] }
serde_json = "1"

# XML parsing
quick-xml = "0.31"

# ZIP handling
zip = "0.6"

# Date/time
chrono = "0.4"

# Ordered maps (preserve JSON key order)
indexmap = { version = "2", features = ["serde"] }

# Unicode handling
unicode-segmentation = "1"

# Error handling
thiserror = "1"

[dev-dependencies]
tempfile = "3"
pretty_assertions = "1"
```

---

## 13. Performance Considerations

### 13.1 Design Decisions for Performance

1. **Single-pass lexing**: Tokenize in one pass, no backtracking
2. **Lazy XML parsing**: For DOCX, only parse XML files that need template processing
3. **Template compilation**: Separate compile and render phases allows template reuse
4. **Streaming ZIP**: Process DOCX without extracting entire archive to disk
5. **Cow strings**: Use `Cow<str>` to avoid allocations for passthrough text

### 13.2 Memory Efficiency

- Process DOCX files in-memory by default (most are <10MB)
- For large files (>50MB), use streaming/chunked processing
- Limit maximum template nesting depth (prevent stack overflow)
- Limit maximum loop iterations (configurable, default: 100,000)

### 13.3 Benchmarks to Include

- Simple variable substitution (baseline)
- 1000-iteration loop
- Deeply nested object access (10 levels)
- Large DOCX file (1000 pages)
- Complex template with all features

---

## 14. Future Extensions (Not in Initial Scope)

These features are explicitly **not** in the initial implementation but designed to be addable:

1. **Additional formats**: ODT, XLSX, PPTX, PDF output
2. **Template partials/includes**: `{% include "header.html" %}`
3. **Macros**: `{% macro button(label) %}...{% endmacro %}`
4. **Custom filters**: User-defined filter functions
5. **Image insertion**: `{{ image_url | image }}`
6. **Async rendering**: For I/O-bound data fetching
7. **Watch mode**: Auto-regenerate on template change
8. **Localization**: Locale-aware date/number formatting
9. **Caching**: Compiled template caching
10. **WASM target**: Browser-based rendering

---

## Appendix A: Complete Filter Reference

### String Filters

| Filter | Args | Description | Example |
|--------|------|-------------|---------|
| `lower` | - | Convert to lowercase | `{{ "HELLO" \| lower }}` → `hello` |
| `upper` | - | Convert to uppercase | `{{ "hello" \| upper }}` → `HELLO` |
| `capitalize` | - | Capitalize first char | `{{ "hello world" \| capitalize }}` → `Hello world` |
| `title` | - | Title Case | `{{ "hello world" \| title }}` → `Hello World` |
| `trim` | - | Remove surrounding whitespace | `{{ "  hi  " \| trim }}` → `hi` |
| `trim_start` | - | Remove leading whitespace | `{{ "  hi" \| trim_start }}` → `hi` |
| `trim_end` | - | Remove trailing whitespace | `{{ "hi  " \| trim_end }}` → `hi` |
| `truncate` | length, [suffix] | Truncate to length | `{{ "hello" \| truncate(3) }}` → `hel...` |
| `replace` | old, new | Replace substring | `{{ "hello" \| replace("l", "L") }}` → `heLLo` |
| `split` | separator | Split into array | `{{ "a,b" \| split(",") }}` → `["a", "b"]` |
| `default` | value | Default if falsy | `{{ name \| default("N/A") }}` |
| `length` | - | String length | `{{ "hello" \| length }}` → `5` |
| `reverse` | - | Reverse string | `{{ "hello" \| reverse }}` → `olleh` |
| `escape` | - | HTML entity escape | `{{ "<b>" \| escape }}` → `&lt;b&gt;` |
| `escape_xml` | - | XML entity escape | Same as escape |
| `raw` | - | Disable auto-escape | `{{ html_content \| raw }}` |
| `nl2br` | - | Newlines to `<br>` | `{{ "a\nb" \| nl2br }}` → `a<br>b` |
| `pad_start` | length, [char] | Pad start | `{{ "5" \| pad_start(3, "0") }}` → `005` |
| `pad_end` | length, [char] | Pad end | `{{ "5" \| pad_end(3, "0") }}` → `500` |

### Number Filters

| Filter | Args | Description | Example |
|--------|------|-------------|---------|
| `abs` | - | Absolute value | `{{ -5 \| abs }}` → `5` |
| `round` | [precision] | Round | `{{ 3.567 \| round(2) }}` → `3.57` |
| `floor` | - | Round down | `{{ 3.9 \| floor }}` → `3` |
| `ceil` | - | Round up | `{{ 3.1 \| ceil }}` → `4` |
| `format_number` | [precision] | Locale formatting | `{{ 1234.5 \| format_number(2) }}` → `1,234.50` |

### Date Filters

| Filter | Args | Description | Example |
|--------|------|-------------|---------|
| `date` | format | Format date | `{{ created \| date("%Y-%m-%d") }}` |
| `date_add` | amount, unit | Add time | `{{ date \| date_add(7, "days") }}` |
| `date_sub` | amount, unit | Subtract time | `{{ date \| date_sub(1, "month") }}` |

### Array Filters

| Filter | Args | Description | Example |
|--------|------|-------------|---------|
| `first` | - | First element | `{{ items \| first }}` |
| `last` | - | Last element | `{{ items \| last }}` |
| `length` | - | Array length | `{{ items \| length }}` |
| `join` | separator | Join to string | `{{ items \| join(", ") }}` |
| `reverse` | - | Reverse array | `{{ items \| reverse }}` |
| `sort` | [key] | Sort array | `{{ users \| sort("name") }}` |
| `unique` | - | Remove duplicates | `{{ tags \| unique }}` |
| `sum` | - | Sum numbers | `{{ prices \| sum }}` |
| `avg` | - | Average | `{{ scores \| avg }}` |
| `min` | - | Minimum | `{{ values \| min }}` |
| `max` | - | Maximum | `{{ values \| max }}` |
| `map` | key | Extract key from each | `{{ users \| map("name") }}` |
| `filter` | key | Keep where key truthy | `{{ users \| filter("active") }}` |
| `reject` | key | Remove where key truthy | `{{ users \| reject("deleted") }}` |
| `slice` | start, [end] | Array slice | `{{ items \| slice(0, 5) }}` |

---

## Appendix B: DOCX XML Reference

### Key Elements

| Element | Description |
|---------|-------------|
| `<w:document>` | Root document element |
| `<w:body>` | Document body |
| `<w:p>` | Paragraph |
| `<w:pPr>` | Paragraph properties |
| `<w:r>` | Run (formatting unit) |
| `<w:rPr>` | Run properties |
| `<w:t>` | Text content |
| `<w:tbl>` | Table |
| `<w:tr>` | Table row |
| `<w:tc>` | Table cell |
| `<w:tcPr>` | Table cell properties |

### Common Run Properties

| Element | Description |
|---------|-------------|
| `<w:b/>` | Bold |
| `<w:i/>` | Italic |
| `<w:u/>` | Underline |
| `<w:strike/>` | Strikethrough |
| `<w:color w:val="RRGGBB"/>` | Text color |
| `<w:sz w:val="N"/>` | Font size (half-points) |
| `<w:rFonts w:ascii="Font"/>` | Font family |

---

## Appendix C: Example Templates

This appendix provides comprehensive template examples with their corresponding JSON data structures.

### C.1 Invoice Template (DOCX)

**Template (in Word):**
```
                        INVOICE

Invoice #: {{ invoice.number }}
Date: {{ invoice.date | date("%B %d, %Y") }}

Bill To:
{{ customer.name }}
{{ customer.address.street }}
{{ customer.address.city }}, {{ customer.address.state }} {{ customer.address.zip }}

┌─────────────────────────────────────────────────────────┐
│ Description          │ Qty │ Unit Price │ Total        │
├─────────────────────────────────────────────────────────┤
│ {% for item in items %}                                 │
│ {{ item.description }}│ {{ item.qty }} │ {{ item.price | format_number(2) }} │ {{ item.total | format_number(2) }} │
│ {% endfor %}                                            │
├─────────────────────────────────────────────────────────┤
│                              Subtotal: {{ subtotal | format_number(2) }} │
│                              Tax ({{ tax_rate }}%): {{ tax | format_number(2) }} │
│                              TOTAL: {{ total | format_number(2) }} │
└─────────────────────────────────────────────────────────┘

{% if notes %}
Notes: {{ notes }}
{% endif %}

Thank you for your business!
```

**JSON Data:**
```json
{
  "invoice": {
    "number": "INV-2024-001",
    "date": "2024-03-15"
  },
  "customer": {
    "name": "Acme Corporation",
    "address": {
      "street": "123 Business Ave",
      "city": "New York",
      "state": "NY",
      "zip": "10001"
    }
  },
  "items": [
    {"description": "Web Development Services", "qty": 40, "price": 150.00, "total": 6000.00},
    {"description": "UI/UX Design", "qty": 20, "price": 125.00, "total": 2500.00},
    {"description": "Server Setup", "qty": 1, "price": 500.00, "total": 500.00}
  ],
  "subtotal": 9000.00,
  "tax_rate": 8.25,
  "tax": 742.50,
  "total": 9742.50,
  "notes": "Payment due within 30 days. Thank you for your business!"
}
```

### C.2 Contract Template (DOCX)

**Template:**
```
SERVICE AGREEMENT

This Service Agreement ("Agreement") is entered into as of {{ contract.effective_date | date("%B %d, %Y") }}
by and between:

PROVIDER:
{{ provider.company_name }}
{{ provider.address }}
Contact: {{ provider.contact_name }} ({{ provider.email }})

CLIENT:
{{ client.company_name }}
{{ client.address }}
Contact: {{ client.contact_name }} ({{ client.email }})

1. SERVICES

The Provider agrees to perform the following services:

{% for service in services %}
{{ loop.index }}. {{ service.name }}
   Description: {{ service.description }}
   Deliverables: {{ service.deliverables | join(", ") }}
   {% if service.deadline %}
   Deadline: {{ service.deadline | date("%B %d, %Y") }}
   {% endif %}

{% endfor %}

2. COMPENSATION

Total Contract Value: ${{ contract.total_value | format_number(2) }}

Payment Schedule:
{% for payment in payment_schedule %}
- {{ payment.description }}: ${{ payment.amount | format_number(2) }} due {{ payment.due_date | date("%B %d, %Y") }}
{% endfor %}

3. TERMS AND CONDITIONS

{% for clause in terms %}
{{ loop.index }}. {{ clause.title | upper }}
{{ clause.content }}

{% endfor %}

{% if special_conditions %}
4. SPECIAL CONDITIONS

{% for condition in special_conditions %}
- {{ condition }}
{% endfor %}
{% endif %}

SIGNATURES:

_________________________          _________________________
Provider: {{ provider.signatory }}           Client: {{ client.signatory }}
Date: _________________           Date: _________________
```

**JSON Data:**
```json
{
  "contract": {
    "effective_date": "2024-04-01",
    "total_value": 50000
  },
  "provider": {
    "company_name": "TechSolutions Inc.",
    "address": "456 Tech Park, San Francisco, CA 94107",
    "contact_name": "Jane Smith",
    "email": "jane@techsolutions.com",
    "signatory": "Jane Smith, CEO"
  },
  "client": {
    "company_name": "Global Retail Corp",
    "address": "789 Commerce St, Chicago, IL 60601",
    "contact_name": "John Doe",
    "email": "john.doe@globalretail.com",
    "signatory": "John Doe, CTO"
  },
  "services": [
    {
      "name": "E-commerce Platform Development",
      "description": "Custom e-commerce solution with inventory management",
      "deliverables": ["Frontend application", "Backend API", "Admin dashboard", "Documentation"],
      "deadline": "2024-07-01"
    },
    {
      "name": "Integration Services",
      "description": "Integration with existing ERP and payment systems",
      "deliverables": ["ERP connector", "Payment gateway integration", "Data migration scripts"],
      "deadline": "2024-08-15"
    }
  ],
  "payment_schedule": [
    {"description": "Initial deposit", "amount": 15000, "due_date": "2024-04-01"},
    {"description": "Milestone 1 completion", "amount": 17500, "due_date": "2024-06-01"},
    {"description": "Final delivery", "amount": 17500, "due_date": "2024-08-15"}
  ],
  "terms": [
    {"title": "Confidentiality", "content": "Both parties agree to maintain confidentiality of all proprietary information..."},
    {"title": "Intellectual Property", "content": "All deliverables become the property of the Client upon full payment..."}
  ],
  "special_conditions": [
    "Provider will have access to Client's development environment",
    "Weekly progress meetings via video conference"
  ]
}
```

### C.3 Report Template (HTML)

**Template:**
```html
<!DOCTYPE html>
<html>
<head>
    <title>{{ report.title }}</title>
    <style>
        body { font-family: Arial, sans-serif; margin: 40px; }
        .header { border-bottom: 2px solid #333; padding-bottom: 10px; }
        .section { margin: 20px 0; }
        table { border-collapse: collapse; width: 100%; }
        th, td { border: 1px solid #ddd; padding: 8px; text-align: left; }
        th { background-color: #f4f4f4; }
        .status-active { color: green; }
        .status-inactive { color: red; }
        .summary { background: #f9f9f9; padding: 15px; border-radius: 5px; }
    </style>
</head>
<body>
    <div class="header">
        <h1>{{ report.title }}</h1>
        <p>Generated: {{ report.generated_at | date("%Y-%m-%d %H:%M:%S") }}</p>
        <p>Period: {{ report.period.start | date("%B %d, %Y") }} - {{ report.period.end | date("%B %d, %Y") }}</p>
        <p>Prepared by: {{ report.author }}</p>
    </div>

    {% if report.summary %}
    <div class="summary">
        <h2>Executive Summary</h2>
        <p>{{ report.summary }}</p>

        <h3>Key Metrics</h3>
        <ul>
        {% for metric in report.key_metrics %}
            <li><strong>{{ metric.name }}:</strong> {{ metric.value }}
                {% if metric.change %}
                ({{ metric.change > 0 ? '+' : '' }}{{ metric.change }}% from previous period)
                {% endif %}
            </li>
        {% endfor %}
        </ul>
    </div>
    {% endif %}

    {% for section in report.sections %}
    <div class="section">
        <h2>{{ loop.index }}. {{ section.title }}</h2>

        {% if section.description %}
        <p>{{ section.description }}</p>
        {% endif %}

        {% if section.data_type == "table" %}
        <table>
            <thead>
                <tr>
                    {% for header in section.headers %}
                    <th>{{ header }}</th>
                    {% endfor %}
                </tr>
            </thead>
            <tbody>
                {% for row in section.rows %}
                <tr>
                    {% for cell in row %}
                    <td>{{ cell }}</td>
                    {% endfor %}
                </tr>
                {% endfor %}
            </tbody>
        </table>
        {% elif section.data_type == "list" %}
        <ul>
            {% for item in section.items %}
            <li>
                <strong>{{ item.title }}</strong>
                {% if item.description %}: {{ item.description }}{% endif %}
            </li>
            {% endfor %}
        </ul>
        {% elif section.data_type == "text" %}
        <p>{{ section.content }}</p>
        {% endif %}

        {% if section.notes %}
        <p><em>Note: {{ section.notes }}</em></p>
        {% endif %}
    </div>
    {% endfor %}

    {% if report.recommendations %}
    <div class="section">
        <h2>Recommendations</h2>
        <ol>
        {% for rec in report.recommendations %}
            <li>
                <strong>{{ rec.title }}</strong>
                <p>{{ rec.description }}</p>
                {% if rec.priority %}
                <p>Priority: {{ rec.priority | capitalize }}</p>
                {% endif %}
            </li>
        {% endfor %}
        </ol>
    </div>
    {% endif %}

    <footer>
        <hr>
        <p>{{ report.footer | default("Confidential - For internal use only") }}</p>
    </footer>
</body>
</html>
```

**JSON Data:**
```json
{
  "report": {
    "title": "Q1 2024 Sales Performance Report",
    "generated_at": "2024-04-05T09:30:00Z",
    "period": {
      "start": "2024-01-01",
      "end": "2024-03-31"
    },
    "author": "Analytics Team",
    "summary": "Q1 2024 showed strong growth with revenue exceeding targets by 12%.",
    "key_metrics": [
      {"name": "Total Revenue", "value": "$2.4M", "change": 15},
      {"name": "New Customers", "value": "847", "change": 23},
      {"name": "Customer Retention", "value": "94%", "change": 2}
    ],
    "sections": [
      {
        "title": "Revenue Breakdown",
        "data_type": "table",
        "headers": ["Product", "Q1 Revenue", "% of Total", "YoY Growth"],
        "rows": [
          ["Enterprise", "$1,200,000", "50%", "+18%"],
          ["Professional", "$720,000", "30%", "+12%"],
          ["Starter", "$480,000", "20%", "+8%"]
        ]
      },
      {
        "title": "Key Achievements",
        "data_type": "list",
        "items": [
          {"title": "Launched v2.0", "description": "Major platform upgrade completed on schedule"},
          {"title": "Expanded to Europe", "description": "Opened offices in London and Berlin"},
          {"title": "ISO Certification", "description": "Achieved ISO 27001 compliance"}
        ]
      }
    ],
    "recommendations": [
      {
        "title": "Increase marketing spend",
        "description": "Allocate additional budget to digital marketing channels",
        "priority": "high"
      },
      {
        "title": "Expand sales team",
        "description": "Hire 3 additional enterprise sales representatives",
        "priority": "medium"
      }
    ]
  }
}
```

### C.4 Employee Directory (HTML)

**Template:**
```html
<!DOCTYPE html>
<html>
<head>
    <title>{{ company.name }} - Employee Directory</title>
</head>
<body>
    <h1>{{ company.name }}</h1>
    <p>Employee Directory - {{ employees | length }} employees</p>

    {% for dept in departments %}
    <section>
        <h2>{{ dept.name }}</h2>
        <p>Manager: {{ dept.manager }}</p>

        <table>
            <tr>
                <th>Name</th>
                <th>Title</th>
                <th>Email</th>
                <th>Phone</th>
                <th>Start Date</th>
            </tr>
            {% for emp in employees %}
            {% if emp.department == dept.id %}
            <tr>
                <td>{{ emp.first_name }} {{ emp.last_name }}</td>
                <td>{{ emp.title }}</td>
                <td>{{ emp.email }}</td>
                <td>{{ emp.phone | default("N/A") }}</td>
                <td>{{ emp.start_date | date("%b %d, %Y") }}</td>
            </tr>
            {% endif %}
            {% endfor %}
        </table>
    </section>
    {% endfor %}

    <footer>
        <p>Last updated: {{ generated_at | date("%Y-%m-%d") }}</p>
    </footer>
</body>
</html>
```

### C.5 Letter Template (DOCX)

**Template:**
```
{{ sender.company }}
{{ sender.address.street }}
{{ sender.address.city }}, {{ sender.address.state }} {{ sender.address.zip }}
{{ sender.phone }}
{{ sender.email }}

{{ date | date("%B %d, %Y") }}

{{ recipient.name }}
{{ recipient.title }}
{{ recipient.company }}
{{ recipient.address.street }}
{{ recipient.address.city }}, {{ recipient.address.state }} {{ recipient.address.zip }}

Dear {{ recipient.salutation | default("Sir/Madam") }},

Re: {{ subject }}

{{ opening_paragraph }}

{% for paragraph in body_paragraphs %}
{{ paragraph }}

{% endfor %}

{% if action_items %}
Please note the following action items:
{% for item in action_items %}
• {{ item }}
{% endfor %}

{% endif %}
{{ closing_paragraph }}

{{ closing | default("Sincerely") }},


{{ sender.name }}
{{ sender.title }}

{% if cc %}
CC: {% for person in cc %}{{ person }}{% if not loop.last %}, {% endif %}{% endfor %}
{% endif %}

{% if enclosures %}
Enclosures: {% for enc in enclosures %}{{ enc }}{% if not loop.last %}, {% endif %}{% endfor %}
{% endif %}
```

### C.6 Product Catalog (XML)

**Template:**
```xml
<?xml version="1.0" encoding="UTF-8"?>
<catalog xmlns="http://example.com/catalog" generated="{{ generated_at | date('%Y-%m-%dT%H:%M:%SZ') }}">
    <metadata>
        <title>{{ catalog.title }}</title>
        <version>{{ catalog.version }}</version>
        <currency>{{ catalog.currency | default("USD") }}</currency>
    </metadata>

    {% for category in categories %}
    <category id="{{ category.id }}" name="{{ category.name }}">
        {% if category.description %}
        <description>{{ category.description }}</description>
        {% endif %}

        {% for product in products %}
        {% if product.category_id == category.id %}
        <product sku="{{ product.sku }}" active="{{ product.active }}">
            <name>{{ product.name }}</name>
            <description>{{ product.description }}</description>
            <price currency="{{ catalog.currency | default('USD') }}">{{ product.price | round(2) }}</price>
            {% if product.sale_price %}
            <sale_price>{{ product.sale_price | round(2) }}</sale_price>
            {% endif %}
            <stock>{{ product.stock_quantity }}</stock>

            {% if product.attributes %}
            <attributes>
                {% for key, value in product.attributes %}
                <attribute name="{{ key }}">{{ value }}</attribute>
                {% endfor %}
            </attributes>
            {% endif %}

            {% if product.tags %}
            <tags>
                {% for tag in product.tags %}
                <tag>{{ tag }}</tag>
                {% endfor %}
            </tags>
            {% endif %}

            {% if product.variants %}
            <variants>
                {% for variant in product.variants %}
                <variant sku="{{ variant.sku }}">
                    <name>{{ variant.name }}</name>
                    <price_adjustment>{{ variant.price_adjustment | default(0) }}</price_adjustment>
                    <stock>{{ variant.stock | default(0) }}</stock>
                </variant>
                {% endfor %}
            </variants>
            {% endif %}
        </product>
        {% endif %}
        {% endfor %}
    </category>
    {% endfor %}
</catalog>
```

**JSON Data:**
```json
{
  "catalog": {
    "title": "2024 Spring Collection",
    "version": "1.0",
    "currency": "USD"
  },
  "generated_at": "2024-03-01T12:00:00Z",
  "categories": [
    {"id": "electronics", "name": "Electronics", "description": "Electronic devices and accessories"},
    {"id": "clothing", "name": "Clothing", "description": "Apparel and fashion items"}
  ],
  "products": [
    {
      "sku": "ELEC-001",
      "category_id": "electronics",
      "name": "Wireless Headphones",
      "description": "Premium noise-canceling headphones",
      "price": 199.99,
      "sale_price": 149.99,
      "stock_quantity": 500,
      "active": true,
      "attributes": {"color": "Black", "battery_life": "30 hours"},
      "tags": ["audio", "wireless", "premium"],
      "variants": [
        {"sku": "ELEC-001-BLK", "name": "Black", "stock": 300},
        {"sku": "ELEC-001-WHT", "name": "White", "stock": 200}
      ]
    }
  ]
}
```

### C.7 Meeting Minutes Template (DOCX)

**Template:**
```
MEETING MINUTES

Meeting Title: {{ meeting.title }}
Date: {{ meeting.date | date("%A, %B %d, %Y") }}
Time: {{ meeting.start_time }} - {{ meeting.end_time }}
Location: {{ meeting.location }}

ATTENDEES:
{% for attendee in attendees %}
{% if attendee.present %}
• {{ attendee.name }} ({{ attendee.role }})
{% endif %}
{% endfor %}

ABSENT:
{% for attendee in attendees %}
{% if not attendee.present %}
• {{ attendee.name }} ({{ attendee.role }})
{% endif %}
{% endfor %}

{% if meeting.facilitator %}
Facilitator: {{ meeting.facilitator }}
{% endif %}
{% if meeting.note_taker %}
Note Taker: {{ meeting.note_taker }}
{% endif %}

━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

AGENDA:

{% for item in agenda %}
{{ loop.index }}. {{ item.title }}
   {% if item.presenter %}Presenter: {{ item.presenter }}{% endif %}
   {% if item.duration %}Duration: {{ item.duration }} minutes{% endif %}
{% endfor %}

━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

DISCUSSION SUMMARY:

{% for item in discussion_items %}
{{ loop.index }}. {{ item.topic | upper }}

{{ item.summary }}

{% if item.decisions %}
Decisions Made:
{% for decision in item.decisions %}
   ✓ {{ decision }}
{% endfor %}
{% endif %}

{% if item.action_items %}
Action Items:
{% for action in item.action_items %}
   → {{ action.description }}
     Assigned to: {{ action.assignee }}
     Due: {{ action.due_date | date("%B %d, %Y") }}
{% endfor %}
{% endif %}

{% endfor %}

━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

NEXT MEETING:
{% if next_meeting %}
Date: {{ next_meeting.date | date("%A, %B %d, %Y") }}
Time: {{ next_meeting.time }}
Location: {{ next_meeting.location }}
{% else %}
To be determined
{% endif %}

━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

Minutes prepared by: {{ meeting.note_taker }}
Date distributed: {{ distributed_date | date("%B %d, %Y") }}
```

### C.8 Email Template (HTML)

**Template:**
```html
<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
</head>
<body style="font-family: Arial, sans-serif; max-width: 600px; margin: 0 auto; padding: 20px;">
    <!-- Header -->
    <div style="text-align: center; padding: 20px; background-color: {{ branding.primary_color | default('#007bff') }};">
        <h1 style="color: white; margin: 0;">{{ company.name }}</h1>
    </div>

    <!-- Greeting -->
    <div style="padding: 20px;">
        <p>Dear {{ recipient.first_name | default('Valued Customer') }},</p>

        {% if email_type == "welcome" %}
        <h2>Welcome to {{ company.name }}!</h2>
        <p>Thank you for joining us. We're excited to have you on board.</p>
        <p>Here's what you can do next:</p>
        <ul>
            {% for step in onboarding_steps %}
            <li>{{ step }}</li>
            {% endfor %}
        </ul>

        {% elif email_type == "order_confirmation" %}
        <h2>Order Confirmation</h2>
        <p>Thank you for your order! Here are the details:</p>

        <div style="background: #f9f9f9; padding: 15px; margin: 15px 0;">
            <p><strong>Order Number:</strong> {{ order.number }}</p>
            <p><strong>Order Date:</strong> {{ order.date | date("%B %d, %Y") }}</p>
        </div>

        <table style="width: 100%; border-collapse: collapse;">
            <tr style="background: #eee;">
                <th style="padding: 10px; text-align: left;">Item</th>
                <th style="padding: 10px; text-align: right;">Qty</th>
                <th style="padding: 10px; text-align: right;">Price</th>
            </tr>
            {% for item in order.items %}
            <tr style="border-bottom: 1px solid #ddd;">
                <td style="padding: 10px;">{{ item.name }}</td>
                <td style="padding: 10px; text-align: right;">{{ item.quantity }}</td>
                <td style="padding: 10px; text-align: right;">${{ item.price | format_number(2) }}</td>
            </tr>
            {% endfor %}
            <tr>
                <td colspan="2" style="padding: 10px; text-align: right;"><strong>Total:</strong></td>
                <td style="padding: 10px; text-align: right;"><strong>${{ order.total | format_number(2) }}</strong></td>
            </tr>
        </table>

        {% elif email_type == "password_reset" %}
        <h2>Password Reset Request</h2>
        <p>We received a request to reset your password. Click the button below to proceed:</p>

        <div style="text-align: center; margin: 30px 0;">
            <a href="{{ reset_link }}" style="background: {{ branding.primary_color | default('#007bff') }}; color: white; padding: 15px 30px; text-decoration: none; border-radius: 5px;">
                Reset Password
            </a>
        </div>

        <p>This link will expire in {{ expiry_hours | default(24) }} hours.</p>
        <p>If you didn't request this, please ignore this email.</p>

        {% elif email_type == "newsletter" %}
        <h2>{{ newsletter.title }}</h2>

        {% for article in newsletter.articles %}
        <div style="margin: 20px 0; padding-bottom: 20px; border-bottom: 1px solid #eee;">
            <h3>{{ article.title }}</h3>
            <p>{{ article.summary | truncate(200) }}</p>
            <a href="{{ article.link }}" style="color: {{ branding.primary_color | default('#007bff') }};">Read more →</a>
        </div>
        {% endfor %}

        {% endif %}

        {% if cta_button %}
        <div style="text-align: center; margin: 30px 0;">
            <a href="{{ cta_button.url }}" style="background: {{ branding.primary_color | default('#007bff') }}; color: white; padding: 15px 30px; text-decoration: none; border-radius: 5px;">
                {{ cta_button.text }}
            </a>
        </div>
        {% endif %}

        <p>Best regards,<br>The {{ company.name }} Team</p>
    </div>

    <!-- Footer -->
    <div style="text-align: center; padding: 20px; background: #f5f5f5; font-size: 12px; color: #666;">
        <p>{{ company.address }}</p>
        <p>
            <a href="{{ unsubscribe_link }}" style="color: #666;">Unsubscribe</a> |
            <a href="{{ preferences_link }}" style="color: #666;">Email Preferences</a> |
            <a href="{{ privacy_link }}" style="color: #666;">Privacy Policy</a>
        </p>
        <p>© {{ current_year }} {{ company.name }}. All rights reserved.</p>
    </div>
</body>
</html>
```

### C.9 Data Export Template (XML)

**Template:**
```xml
<?xml version="1.0" encoding="UTF-8"?>
<export xmlns="http://example.com/export"
        version="{{ export.version }}"
        timestamp="{{ export.timestamp | date('%Y-%m-%dT%H:%M:%SZ') }}"
        source="{{ export.source }}">

    <summary>
        <total_records>{{ records | length }}</total_records>
        <export_type>{{ export.type }}</export_type>
        {% if export.filters %}
        <filters>
            {% for key, value in export.filters %}
            <filter name="{{ key }}">{{ value }}</filter>
            {% endfor %}
        </filters>
        {% endif %}
    </summary>

    <records>
        {% for record in records %}
        <record id="{{ record.id }}">
            {% for key, value in record %}
            {% if key != "id" %}
            {% if value is mapping %}
            <{{ key }}>
                {% for subkey, subvalue in value %}
                <{{ subkey }}>{{ subvalue }}</{{ subkey }}>
                {% endfor %}
            </{{ key }}>
            {% elif value is iterable and value is not string %}
            <{{ key }}>
                {% for item in value %}
                <item>{{ item }}</item>
                {% endfor %}
            </{{ key }}>
            {% else %}
            <{{ key }}>{{ value }}</{{ key }}>
            {% endif %}
            {% endif %}
            {% endfor %}
        </record>
        {% endfor %}
    </records>
</export>
```

### C.10 Certificate Template (DOCX)

**Template:**
```
                    ╔═══════════════════════════════════════════╗
                    ║                                           ║
                    ║           CERTIFICATE OF COMPLETION       ║
                    ║                                           ║
                    ╚═══════════════════════════════════════════╝

This is to certify that

                         {{ recipient.name | upper }}

has successfully completed the

                    {{ course.name }}

{% if course.description %}
{{ course.description }}
{% endif %}

Course Duration: {{ course.duration }}
Completion Date: {{ completion_date | date("%B %d, %Y") }}
{% if score %}
Final Score: {{ score }}%
{% endif %}
{% if grade %}
Grade: {{ grade }}
{% endif %}

{% if skills %}
Skills Acquired:
{% for skill in skills %}
    • {{ skill }}
{% endfor %}
{% endif %}

Certificate ID: {{ certificate.id }}
Verification URL: {{ certificate.verification_url }}

                    _______________________
                    {{ issuer.name }}
                    {{ issuer.title }}
                    {{ issuer.organization }}

                    Issue Date: {{ issue_date | date("%B %d, %Y") }}
                    {% if expiry_date %}
                    Valid Until: {{ expiry_date | date("%B %d, %Y") }}
                    {% endif %}
```

---

## Appendix D: JSON Data Examples

### D.1 Simple Data

```json
{
  "name": "World",
  "greeting": "Hello"
}
```

### D.2 Nested Data

```json
{
  "user": {
    "profile": {
      "personal": {
        "first_name": "John",
        "last_name": "Doe",
        "age": 30
      },
      "contact": {
        "email": "john@example.com",
        "phone": "+1-555-1234"
      },
      "address": {
        "street": "123 Main St",
        "city": "Springfield",
        "state": "IL",
        "zip": "62701",
        "country": "USA"
      }
    },
    "settings": {
      "theme": "dark",
      "notifications": true,
      "language": "en"
    }
  }
}
```

### D.3 Array Data

```json
{
  "items": ["apple", "banana", "cherry"],
  "matrix": [[1, 2, 3], [4, 5, 6], [7, 8, 9]],
  "users": [
    {"name": "Alice", "role": "admin", "active": true},
    {"name": "Bob", "role": "user", "active": true},
    {"name": "Charlie", "role": "user", "active": false}
  ],
  "nested": [
    {
      "category": "Electronics",
      "products": [
        {"name": "Phone", "price": 999},
        {"name": "Laptop", "price": 1499}
      ]
    },
    {
      "category": "Clothing",
      "products": [
        {"name": "Shirt", "price": 49},
        {"name": "Jeans", "price": 79}
      ]
    }
  ]
}
```

### D.4 All JSON Types

```json
{
  "string_value": "Hello, World!",
  "integer_value": 42,
  "float_value": 3.14159,
  "boolean_true": true,
  "boolean_false": false,
  "null_value": null,
  "array_value": [1, "two", true, null],
  "object_value": {
    "nested_string": "nested",
    "nested_number": 123
  },
  "empty_string": "",
  "empty_array": [],
  "empty_object": {},
  "unicode_string": "日本語テスト 🎉",
  "special_chars": "<script>alert('test')</script>",
  "large_number": 9007199254740991,
  "negative_number": -42,
  "scientific_notation": 1.23e10
}
```

---

## Appendix E: Error Messages

### D.1 Syntax Errors

```
Error: Unclosed delimiter
  --> template.html:15:10
   |
15 |   Hello {{ name
   |         ^^ opening '{{' has no matching '}}'
```

```
Error: Invalid expression
  --> template.html:8:15
   |
 8 |   {% for in items %}
   |          ^^ expected variable name before 'in'
```

### D.2 Runtime Errors

```
Error: Missing variable 'user.email'
  --> template.html:12:15
   |
12 |   Email: {{ user.email }}
   |               ^^^^^^^^^
   |
   = note: 'user' object exists with fields: name, id, created_at
   = hint: did you mean 'user.name'?
```

```
Error: Type error in filter 'round'
  --> template.html:20:10
   |
20 |   {{ name | round(2) }}
   |             ^^^^^
   |
   = expected: number
   = found: string ("John Doe")
```

```
Error: Index out of bounds
  --> template.html:5:10
   |
 5 |   {{ items[10].name }}
   |            ^^
   |
   = index 10 is out of bounds for array of length 3
```

---

*End of Specification*
