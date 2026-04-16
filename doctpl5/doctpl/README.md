# doctpl - Document Template Engine

A Rust library and CLI for rendering document templates with JSON data. Supports DOCX, XML, and HTML formats with Jinja-style template syntax.

## Features

- **DOCX Support**: Full Microsoft Word document processing with automatic handling of fragmented template expressions
- **XML/HTML Support**: Direct template processing for plain XML and HTML files
- **Jinja Syntax**: Familiar template syntax compatible with Jinja2/MiniJinja
- **Auto-escaping**: Automatic escaping of special characters for the output format
- **CLI Tool**: Command-line interface for batch processing

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
doctpl = { path = "../doctpl" }
```

Or build the CLI:

```bash
cargo build --release
```

## Quick Start

### Library Usage

```rust
use doctpl::DocTemplateEngine;
use serde_json::json;
use std::path::Path;

let engine = DocTemplateEngine::new();

// Render XML directly
let xml = r#"<root><name>{{ name }}</name></root>"#;
let data = json!({"name": "World"});
let result = engine.render_xml(xml, &data).unwrap();

// Render HTML
let html = r#"<h1>{{ title }}</h1>"#;
let result = engine.render_html(html, &json!({"title": "Hello"})).unwrap();

// Render from file (format auto-detected from extension)
let result = engine.render_file(Path::new("template.docx"), &data).unwrap();
```

### CLI Usage

```bash
# Render a template with JSON file
doctpl render template.docx data.json -o output.docx

# Render with inline JSON
doctpl render template.html '{"name": "World"}' -o output.html

# Read JSON from stdin
cat data.json | doctpl render template.xml - -o output.xml

# Validate a DOCX file
doctpl validate document.docx
```

## Template Syntax

doctpl uses Jinja-style template syntax powered by [MiniJinja](https://github.com/mitsuhiko/minijinja):

### Variables

```jinja
{{ name }}                 {# Simple variable #}
{{ user.email }}           {# Nested property #}
{{ items[0] }}             {# Array access #}
{{ items[-1] }}            {# Negative indexing (last item) #}
```

### Loops

```jinja
{% for item in items %}
  {{ item.name }}: ${{ item.price }}
{% endfor %}

{# With loop variables #}
{% for item in items %}
  {{ loop.index }}: {{ item }}   {# 1-based index #}
  {{ loop.index0 }}: {{ item }}  {# 0-based index #}
  {{ loop.first }}               {# true if first iteration #}
  {{ loop.last }}                {# true if last iteration #}
{% endfor %}
```

### Conditionals

```jinja
{% if condition %}
  Shown when true
{% elif other_condition %}
  Alternative
{% else %}
  Default
{% endif %}
```

### Filters

```jinja
{{ name | upper }}              {# HELLO #}
{{ name | lower }}              {# hello #}
{{ items | length }}            {# 3 #}
{{ items | join(", ") }}        {# a, b, c #}
{{ price | round(2) }}          {# 19.99 #}
{{ value | default("N/A") }}    {# fallback for missing #}
```

### Expressions

```jinja
{{ price * quantity }}          {# arithmetic #}
{{ first ~ " " ~ last }}        {# string concatenation #}
{{ "Yes" if active else "No" }} {# ternary #}
```

## DOCX Template Authoring

Templates are authored in Microsoft Word as normal documents:

1. Open Word and create your template
2. Type template syntax directly: `{{ customer.name }}`, `{% for item in items %}`
3. Apply any desired formatting (bold, italic, fonts, colors)
4. Save as `.docx`

The engine automatically handles Word's internal XML fragmentation.

### Table Loops in DOCX

For loops in tables, place control tags on dedicated rows:

```
┌────────────────┬──────────┐
│ Name           │ Price    │
├────────────────┼──────────┤
│ {% for item in items %}   │  ← Control row (removed after render)
├────────────────┼──────────┤
│ {{ item.name }}│ {{ item.price }} │  ← Data row (repeated)
├────────────────┼──────────┤
│ {% endfor %}              │  ← Control row (removed after render)
└────────────────┴──────────┘
```

## Architecture

doctpl uses the [xmljinja](../../xmltpl) library for core XML processing:

```
DOCX/XML/HTML Input
       │
       ▼
┌──────────────────────────────────────┐
│ Format Detection & Extraction        │
│ (DOCX: ZIP extraction)               │
└──────────────────────────────────────┘
       │
       ▼
┌──────────────────────────────────────┐
│ xmljinja Engine                      │
│ ├── Tag Merging (for DOCX)           │
│ ├── Control-Only Detection           │
│ ├── MiniJinja Rendering              │
│ └── Element Removal                  │
└──────────────────────────────────────┘
       │
       ▼
┌──────────────────────────────────────┐
│ Output Assembly                      │
│ (DOCX: ZIP repackaging)              │
└──────────────────────────────────────┘
       │
       ▼
   Rendered Output
```

## Error Handling

```rust
use doctpl::{DocTemplateEngine, DocTemplateError};

let engine = DocTemplateEngine::new();
match engine.render_xml(template, &data) {
    Ok(result) => println!("{}", result),
    Err(DocTemplateError::Template(e)) => eprintln!("Template error: {}", e),
    Err(DocTemplateError::Json(e)) => eprintln!("JSON error: {}", e),
    Err(e) => eprintln!("Error: {}", e),
}
```

## Dependencies

- [xmljinja](../../xmltpl) - XML template rendering engine
- [minijinja](https://crates.io/crates/minijinja) - Jinja template engine
- [zip](https://crates.io/crates/zip) - ZIP archive handling for DOCX
- [clap](https://crates.io/crates/clap) - CLI argument parsing
- [serde_json](https://crates.io/crates/serde_json) - JSON parsing

## License

MIT
