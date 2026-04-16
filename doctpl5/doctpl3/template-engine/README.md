# Template Engine

A Rust library and CLI tool for rendering document templates with JSON data. Supports HTML, XML, and DOCX formats with Jinja-style template syntax.

## Features

- **Jinja2-compatible syntax** via MiniJinja
- **DOCX support** with automatic XML normalization (handles Word's internal fragmentation)
- **Table row loops** for dynamic table generation in DOCX
- **Custom filters** for date, number, and currency formatting
- **Dual interface** - usable as both a library and CLI tool

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
template-engine = "0.1.0"
```

Or install the CLI:

```bash
cargo install template-engine
```

## Quick Start

### Library Usage

```rust
use template_engine::{TemplateEngine, EngineConfig};
use serde_json::json;

let engine = TemplateEngine::new(EngineConfig::default());

// Render an HTML template
let template = b"Hello {{ name }}!";
let data = json!({"name": "World"});
let result = engine.render(template, &data).unwrap();
assert_eq!(result, b"Hello World!");
```

### CLI Usage

```bash
# HTML template with JSON file
template-engine template.html data.json -o output.html

# DOCX template with inline data
template-engine invoice.docx -d '{"name": "John"}' -o invoice_filled.docx

# XML template with stdin data
cat data.json | template-engine config.xml - -o config_rendered.xml
```

## Template Syntax

| Delimiter | Purpose | Example |
|-----------|---------|---------|
| `{{ ... }}` | Expression/variable output | `{{ user.name }}` |
| `{% ... %}` | Control statements | `{% for item in items %}` |
| `{# ... #}` | Comments | `{# TODO: fix this #}` |

### Variable Access

```jinja
{{ name }}                      {# Simple variable #}
{{ customer.name }}             {# Nested property #}
{{ order.items[0].name }}       {# Array index + property #}
{{ items[-1] }}                 {# Negative indexing (last item) #}
```

### Control Structures

#### For Loops

```jinja
{% for item in items %}
  {{ loop.index }}. {{ item.name }}
{% endfor %}
```

Loop variables:
- `loop.index` - Current iteration (1-indexed)
- `loop.index0` - Current iteration (0-indexed)
- `loop.first` - True if first iteration
- `loop.last` - True if last iteration
- `loop.length` - Total number of items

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

### Expressions

```jinja
{{ price * quantity }}              {# Arithmetic #}
{{ "Yes" if active else "No" }}     {# Ternary #}
{{ items | length > 0 }}            {# Comparison #}
```

## Filters

### Built-in Filters (MiniJinja)

**String:** `lower`, `upper`, `title`, `capitalize`, `trim`, `replace`, `truncate`

**Number:** `abs`, `round`, `int`, `float`

**Collection:** `length`, `first`, `last`, `reverse`, `sort`, `join`, `sum`, `min`, `max`

### Custom Filters

```jinja
{{ date | format_date("%B %d, %Y") }}           {# January 15, 2024 #}
{{ datetime | format_datetime("%m/%d/%Y %H:%M") }}
{{ 1234.56 | format_number(2) }}                {# 1,234.56 #}
{{ 1234.56 | format_currency("$") }}            {# $1,234.56 #}
{{ "42" | pad_start(5, "0") }}                  {# 00042 #}
{{ "Hello" | pad_end(10, ".") }}                {# Hello..... #}
```

## DOCX Templates

DOCX templates are created in Microsoft Word. Simply type template syntax directly in the document:

```
Dear {{ customer.name }},

Thank you for your order #{{ order.id }}.

{% for item in order.items %}
- {{ item.name }} - ${{ item.price | round(2) }}
{% endfor %}

Total: ${{ order.total | round(2) }}
```

The engine handles:
- **XML fragmentation** - When Word splits `{{ name }}` across multiple XML elements
- **Table row loops** - Duplicates `<w:tr>` elements for each iteration
- **Preserves formatting** - Bold, italic, colors, etc. are maintained

## Configuration

### Missing Variable Behavior

```rust
use template_engine::{EngineConfig, MissingVariableBehavior};

// Strict mode (default) - raises an error
let config = EngineConfig::new()
    .with_missing_variable_behavior(MissingVariableBehavior::Strict);

// Empty mode - outputs empty string
let config = EngineConfig::new()
    .with_missing_variable_behavior(MissingVariableBehavior::Empty);

// Preserve mode - keeps the original expression
let config = EngineConfig::new()
    .with_missing_variable_behavior(MissingVariableBehavior::Preserve);
```

## CLI Options

```
template-engine [OPTIONS] <TEMPLATE> [DATA]

Arguments:
  <TEMPLATE>  Path to template file (.html, .xml, .docx)
  [DATA]      Path to JSON data file (or - for stdin)

Options:
  -o, --output <FILE>     Output file path (required for DOCX)
  -d, --inline-data <JSON>  Inline JSON data string
  -s, --strict            Error on missing variables (default)
  -e, --empty             Replace missing variables with empty string
  -p, --preserve          Preserve missing variable expressions
  -h, --help              Print help
  -V, --version           Print version
```

## License

MIT License
