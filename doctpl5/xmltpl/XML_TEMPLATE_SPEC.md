# xml-template - Implementation Specification

## 1. Overview

A Rust library for rendering XML templates with JSON data using MiniJinja. Supports Jinja-style syntax with automatic removal of control-flow-only elements.

### 1.1 Design Goals

- **Generic XML**: Works with any XML structure
- **Visible Control Flow**: Control tags (`{% for %}`, `{% if %}`) can be placed on dedicated elements
- **Automatic Cleanup**: Elements containing only control flow are removed after rendering
- **MiniJinja Integration**: User provides configured MiniJinja environment

### 1.2 Non-Goals (Out of Scope for v1)

- DOCX support (future)
- HTML support
- CLI interface
- Custom XML parsers

---

## 2. Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        xml-template                              │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  XML Input + JSON Data                                           │
│      │                                                           │
│      ▼                                                           │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │  1. Pre-process                                          │    │
│  │     - Parse XML into tree                                │    │
│  │     - Find control-only elements                         │    │
│  │     - Mark topmost control-only ancestors for removal    │    │
│  │     - Serialize back to string with _remove attributes   │    │
│  └─────────────────────────────────────────────────────────┘    │
│      │                                                           │
│      ▼                                                           │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │  2. Render                                               │    │
│  │     - MiniJinja processes template                       │    │
│  │     - Expressions evaluated                              │    │
│  │     - Control flow executed                              │    │
│  │     - Control-only elements become empty                 │    │
│  └─────────────────────────────────────────────────────────┘    │
│      │                                                           │
│      ▼                                                           │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │  3. Post-process                                         │    │
│  │     - Parse rendered XML                                 │    │
│  │     - Remove elements with _remove="true"                │    │
│  │     - Serialize final output                             │    │
│  └─────────────────────────────────────────────────────────┘    │
│      │                                                           │
│      ▼                                                           │
│  XML Output                                                      │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

---

## 3. Public API

### 3.1 Core Types

```rust
use minijinja::Environment;
use serde::Serialize;

/// Main template engine
pub struct XmlTemplateEngine<'a> {
    env: &'a Environment<'a>,
    options: Options,
}

/// Configuration options
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// How to handle missing variables
    pub missing_variable: MissingVariableBehavior,
}

/// Behavior when a variable is not found in data
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MissingVariableBehavior {
    /// Return an error (default)
    #[default]
    Strict,
    /// Replace with empty string
    Empty,
    /// Preserve the original expression in output
    Preserve,
}
```

### 3.2 Implementation

```rust
impl<'a> XmlTemplateEngine<'a> {
    /// Create engine with default options
    pub fn new(env: &'a Environment<'a>) -> Self {
        Self {
            env,
            options: Options::default(),
        }
    }

    /// Create engine with custom options
    pub fn with_options(env: &'a Environment<'a>, options: Options) -> Self {
        Self { env, options }
    }

    /// Render XML template with data
    pub fn render<S: Serialize>(
        &self,
        xml: &str,
        data: S,
    ) -> Result<String, TemplateError> {
        // 1. Pre-process: mark control-only elements
        let marked_xml = self.preprocess(xml)?;

        // 2. Render with MiniJinja
        let rendered = self.env.render_str(&marked_xml, &data)?;

        // 3. Post-process: remove marked elements
        let output = self.postprocess(&rendered)?;

        Ok(output)
    }
}
```

### 3.3 Error Types

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum TemplateError {
    /// XML parsing failed
    #[error("XML parsing error: {message}")]
    XmlParse { message: String },

    /// Template syntax error
    #[error("Template syntax error: {message}")]
    TemplateSyntax { message: String },

    /// Missing variable in strict mode
    #[error("Missing variable: {name}")]
    MissingVariable { name: String },

    /// MiniJinja rendering error
    #[error("Render error: {0}")]
    Render(#[from] minijinja::Error),

    /// Unclosed template delimiter
    #[error("Unclosed delimiter '{delimiter}' starting at position {position}")]
    UnclosedDelimiter { delimiter: String, position: usize },
}
```

---

## 4. Template Syntax

All syntax is native MiniJinja/Jinja2.

### 4.1 Expressions

```xml
<name>{{ user.name }}</name>
<price>{{ item.price | round(2) }}</price>
<status>{{ "active" if enabled else "inactive" }}</status>
```

### 4.2 Loops

**Single element per iteration:**
```xml
<items>
  <_>{% for item in items %}</_>
  <item>
    <name>{{ item.name }}</name>
    <price>{{ item.price }}</price>
  </item>
  <_>{% endfor %}</_>
</items>
```

**Or using any element name:**
```xml
<items>
  <row>{% for item in items %}</row>
  <item>{{ item.name }}</item>
  <row>{% endfor %}</row>
</items>
```

### 4.3 Conditionals

```xml
<user>
  <name>{{ user.name }}</name>
  <_>{% if user.is_admin %}</_>
  <role>Administrator</role>
  <_>{% endif %}</_>
</user>
```

**With else:**
```xml
<_>{% if premium %}</_>
<discount>20%</discount>
<_>{% else %}</_>
<discount>0%</discount>
<_>{% endif %}</_>
```

### 4.4 Nested Loops

```xml
<categories>
  <_>{% for cat in categories %}</_>
  <category>
    <name>{{ cat.name }}</name>
    <items>
      <_>{% for item in cat.items %}</_>
      <item>{{ item.name }}</item>
      <_>{% endfor %}</_>
    </items>
  </category>
  <_>{% endfor %}</_>
</categories>
```

### 4.5 Loop Variables

```xml
<items>
  <_>{% for item in items %}</_>
  <item index="{{ loop.index }}" first="{{ loop.first }}" last="{{ loop.last }}">
    {{ item.name }}
  </item>
  <_>{% endfor %}</_>
</items>
```

Available loop variables:
- `loop.index` - 1-based index
- `loop.index0` - 0-based index
- `loop.first` - true if first iteration
- `loop.last` - true if last iteration
- `loop.length` - total items

---

## 5. Control-Only Element Detection

### 5.1 Definition

An element is **control-only** if its text content (including descendants) contains:
- Only `{% ... %}` control tags
- Whitespace
- No `{{ ... }}` expressions
- No other text content

### 5.2 Detection Regex

```rust
/// Matches control tags: {% ... %}
const CONTROL_TAG_PATTERN: &str = r"\{%.*?%\}";

/// Check if text is control-only
fn is_control_only(text: &str) -> bool {
    let without_control = regex.replace_all(text, "");
    without_control.trim().is_empty()
}
```

### 5.3 Examples

| Content | Control-Only? |
|---------|---------------|
| `{% for x in items %}` | Yes |
| `{% if active %}` | Yes |
| `  {% endif %}  ` | Yes (whitespace allowed) |
| `{{ name }}` | No (has expression) |
| `{% for x in items %}{{ x }}{% endfor %}` | No (has expression) |
| `Hello {% if x %}` | No (has text) |
| (empty) | No |

---

## 6. Removal Target Algorithm

### 6.1 Logic

For each control-only element, find the **topmost ancestor** that is also control-only:

```rust
fn find_removal_target(node: NodeId, tree: &XmlTree) -> Option<NodeId> {
    let mut current = Some(node);
    let mut target = None;

    while let Some(node_id) = current {
        // Don't remove root element
        if tree.is_root(node_id) {
            break;
        }

        if is_element_control_only(tree, node_id) {
            target = Some(node_id);
            current = tree.parent(node_id);
        } else {
            // Ancestor has other content, stop
            break;
        }
    }

    target
}

fn is_element_control_only(tree: &XmlTree, node: NodeId) -> bool {
    let text = tree.collect_all_text(node);
    is_control_only(&text)
}
```

### 6.2 Walkthrough Example

```xml
<root>
  <section>
    <wrapper>
      <row>{% for item in items %}</row>
    </wrapper>
    <row><name>{{ item.name }}</name></row>
    <wrapper>
      <row>{% endfor %}</row>
    </wrapper>
  </section>
</root>
```

For `{% for item in items %}`:
1. `<row>` contains only `{% for item in items %}` → control-only ✓
2. `<wrapper>` contains only `<row>{% for item in items %}</row>` → control-only ✓
3. `<section>` contains `<wrapper>`, data `<row>`, another `<wrapper>` → has content ✗

**Result**: Mark `<wrapper>` for removal (topmost control-only ancestor).

### 6.3 Marking

Add `_remove="true"` attribute:

```xml
<root>
  <section>
    <wrapper _remove="true">
      <row>{% for item in items %}</row>
    </wrapper>
    <row><name>{{ item.name }}</name></row>
    <wrapper _remove="true">
      <row>{% endfor %}</row>
    </wrapper>
  </section>
</root>
```

---

## 7. Processing Pipeline

### 7.1 Pre-process

```rust
fn preprocess(&self, xml: &str) -> Result<String, TemplateError> {
    // Parse XML
    let mut tree = XmlTree::parse(xml)?;

    // Find all text nodes
    for text_node in tree.text_nodes() {
        let text = tree.text_content(text_node);

        // Skip if no control tags
        if !contains_control_tag(&text) {
            continue;
        }

        // Get parent element
        let element = tree.parent(text_node)?;

        // Check if element is control-only
        if is_element_control_only(&tree, element) {
            // Find topmost control-only ancestor
            if let Some(target) = find_removal_target(element, &tree) {
                tree.set_attribute(target, "_remove", "true");
            }
        }
    }

    Ok(tree.to_string())
}
```

### 7.2 Render

```rust
fn render_template<S: Serialize>(
    &self,
    xml: &str,
    data: S,
) -> Result<String, TemplateError> {
    // Configure undefined behavior based on options
    let result = self.env.render_str(xml, &data)?;
    Ok(result)
}
```

### 7.3 Post-process

```rust
fn postprocess(&self, xml: &str) -> Result<String, TemplateError> {
    let mut tree = XmlTree::parse(xml)?;

    // Collect nodes to remove (can't modify while iterating)
    let to_remove: Vec<NodeId> = tree
        .elements()
        .filter(|e| tree.attribute(e, "_remove") == Some("true"))
        .collect();

    // Remove marked elements
    for node in to_remove {
        tree.remove(node);
    }

    Ok(tree.to_string())
}
```

---

## 8. Project Structure

```
xml-template/
├── Cargo.toml
├── src/
│   ├── lib.rs           # Public exports
│   ├── engine.rs        # XmlTemplateEngine implementation
│   ├── options.rs       # Options, MissingVariableBehavior
│   ├── error.rs         # TemplateError
│   ├── preprocess.rs    # Control-only detection, marking
│   ├── postprocess.rs   # Element removal
│   └── xml_tree.rs      # XML parsing/manipulation wrapper
├── tests/
│   ├── integration.rs   # Main test runner
│   └── fixtures/
│       ├── simple_variable/
│       │   ├── template.xml
│       │   ├── data.json
│       │   └── expected.xml
│       ├── loop_basic/
│       ├── loop_nested/
│       ├── loop_empty/
│       ├── conditional_if/
│       ├── conditional_if_else/
│       ├── conditional_nested/
│       ├── mixed_loop_conditional/
│       ├── removal_single_level/
│       ├── removal_multi_level/
│       ├── removal_preserves_siblings/
│       ├── no_removal_mixed_content/
│       ├── filters_basic/
│       ├── loop_variables/
│       └── edge_cases/
└── README.md
```

---

## 9. Dependencies

```toml
[package]
name = "xml-template"
version = "0.1.0"
edition = "2021"

[dependencies]
minijinja = { version = "2", features = ["json"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
quick-xml = "0.31"
thiserror = "1"
regex = "1"

[dev-dependencies]
pretty_assertions = "1"
```

---

## 10. Test Fixtures

### 10.1 simple_variable

**template.xml:**
```xml
<root>
  <greeting>Hello, {{ name }}!</greeting>
  <count>{{ count }}</count>
</root>
```

**data.json:**
```json
{
  "name": "World",
  "count": 42
}
```

**expected.xml:**
```xml
<root>
  <greeting>Hello, World!</greeting>
  <count>42</count>
</root>
```

---

### 10.2 nested_property

**template.xml:**
```xml
<root>
  <user>
    <name>{{ user.name }}</name>
    <email>{{ user.contact.email }}</email>
    <city>{{ user.address.city }}</city>
  </user>
</root>
```

**data.json:**
```json
{
  "user": {
    "name": "Alice",
    "contact": { "email": "alice@example.com" },
    "address": { "city": "Portland" }
  }
}
```

**expected.xml:**
```xml
<root>
  <user>
    <name>Alice</name>
    <email>alice@example.com</email>
    <city>Portland</city>
  </user>
</root>
```

---

### 10.3 loop_basic

**template.xml:**
```xml
<root>
  <items>
    <_>{% for item in items %}</_>
    <item>
      <name>{{ item.name }}</name>
      <price>{{ item.price }}</price>
    </item>
    <_>{% endfor %}</_>
  </items>
</root>
```

**data.json:**
```json
{
  "items": [
    { "name": "Apple", "price": 1.50 },
    { "name": "Banana", "price": 0.75 }
  ]
}
```

**expected.xml:**
```xml
<root>
  <items>
    <item>
      <name>Apple</name>
      <price>1.5</price>
    </item>
    <item>
      <name>Banana</name>
      <price>0.75</price>
    </item>
  </items>
</root>
```

---

### 10.4 loop_empty

**template.xml:**
```xml
<root>
  <items>
    <_>{% for item in items %}</_>
    <item>{{ item.name }}</item>
    <_>{% endfor %}</_>
  </items>
</root>
```

**data.json:**
```json
{
  "items": []
}
```

**expected.xml:**
```xml
<root>
  <items>
  </items>
</root>
```

---

### 10.5 loop_nested

**template.xml:**
```xml
<root>
  <_>{% for category in categories %}</_>
  <category>
    <name>{{ category.name }}</name>
    <products>
      <_>{% for product in category.products %}</_>
      <product>{{ product }}</product>
      <_>{% endfor %}</_>
    </products>
  </category>
  <_>{% endfor %}</_>
</root>
```

**data.json:**
```json
{
  "categories": [
    {
      "name": "Fruits",
      "products": ["Apple", "Banana"]
    },
    {
      "name": "Vegetables",
      "products": ["Carrot"]
    }
  ]
}
```

**expected.xml:**
```xml
<root>
  <category>
    <name>Fruits</name>
    <products>
      <product>Apple</product>
      <product>Banana</product>
    </products>
  </category>
  <category>
    <name>Vegetables</name>
    <products>
      <product>Carrot</product>
    </products>
  </category>
</root>
```

---

### 10.6 loop_variables

**template.xml:**
```xml
<root>
  <_>{% for item in items %}</_>
  <item index="{{ loop.index }}" first="{{ loop.first }}" last="{{ loop.last }}">
    {{ item }}
  </item>
  <_>{% endfor %}</_>
</root>
```

**data.json:**
```json
{
  "items": ["a", "b", "c"]
}
```

**expected.xml:**
```xml
<root>
  <item index="1" first="true" last="false">
    a
  </item>
  <item index="2" first="false" last="false">
    b
  </item>
  <item index="3" first="false" last="true">
    c
  </item>
</root>
```

---

### 10.7 conditional_if

**template.xml:**
```xml
<root>
  <user>{{ user.name }}</user>
  <_>{% if user.is_admin %}</_>
  <admin-panel>Welcome, admin!</admin-panel>
  <_>{% endif %}</_>
</root>
```

**data.json (admin):**
```json
{
  "user": { "name": "Alice", "is_admin": true }
}
```

**expected.xml (admin):**
```xml
<root>
  <user>Alice</user>
  <admin-panel>Welcome, admin!</admin-panel>
</root>
```

**data.json (non-admin):**
```json
{
  "user": { "name": "Bob", "is_admin": false }
}
```

**expected.xml (non-admin):**
```xml
<root>
  <user>Bob</user>
</root>
```

---

### 10.8 conditional_if_else

**template.xml:**
```xml
<root>
  <_>{% if premium %}</_>
  <status>Premium Member</status>
  <_>{% else %}</_>
  <status>Free Tier</status>
  <_>{% endif %}</_>
</root>
```

**data.json (premium):**
```json
{ "premium": true }
```

**expected.xml (premium):**
```xml
<root>
  <status>Premium Member</status>
</root>
```

**data.json (free):**
```json
{ "premium": false }
```

**expected.xml (free):**
```xml
<root>
  <status>Free Tier</status>
</root>
```

---

### 10.9 conditional_elif

**template.xml:**
```xml
<root>
  <_>{% if level == "gold" %}</_>
  <badge>Gold Member</badge>
  <_>{% elif level == "silver" %}</_>
  <badge>Silver Member</badge>
  <_>{% else %}</_>
  <badge>Bronze Member</badge>
  <_>{% endif %}</_>
</root>
```

**data.json:**
```json
{ "level": "silver" }
```

**expected.xml:**
```xml
<root>
  <badge>Silver Member</badge>
</root>
```

---

### 10.10 removal_single_level

Control element removed, wrapper preserved:

**template.xml:**
```xml
<root>
  <section>
    <row>{% for x in items %}</row>
    <row>{{ x }}</row>
    <row>{% endfor %}</row>
  </section>
</root>
```

**data.json:**
```json
{ "items": ["a", "b"] }
```

**expected.xml:**
```xml
<root>
  <section>
    <row>a</row>
    <row>b</row>
  </section>
</root>
```

---

### 10.11 removal_multi_level

Nested control-only elements - topmost is removed:

**template.xml:**
```xml
<root>
  <section>
    <wrapper><inner>{% for x in items %}</inner></wrapper>
    <data>{{ x }}</data>
    <wrapper><inner>{% endfor %}</inner></wrapper>
  </section>
</root>
```

**data.json:**
```json
{ "items": ["a"] }
```

**expected.xml:**
```xml
<root>
  <section>
    <data>a</data>
  </section>
</root>
```

---

### 10.12 removal_preserves_siblings

Only control-only branch is removed:

**template.xml:**
```xml
<root>
  <row>
    <cell>{% for x in items %}</cell>
    <cell>Header</cell>
  </row>
  <row>
    <cell>{{ x }}</cell>
  </row>
  <row>
    <cell>{% endfor %}</cell>
    <cell>Footer</cell>
  </row>
</root>
```

**data.json:**
```json
{ "items": ["a"] }
```

**expected.xml:**
```xml
<root>
  <row>
    <cell>Header</cell>
  </row>
  <row>
    <cell>a</cell>
  </row>
  <row>
    <cell>Footer</cell>
  </row>
</root>
```

Note: Only the control-only `<cell>` is removed, not the entire `<row>`.

---

### 10.13 no_removal_mixed_content

Element with control AND content is not removed:

**template.xml:**
```xml
<root>
  <item>{% for x in items %}{{ x }}{% endfor %}</item>
</root>
```

**data.json:**
```json
{ "items": ["a", "b", "c"] }
```

**expected.xml:**
```xml
<root>
  <item>abc</item>
</root>
```

---

### 10.14 filters_basic

**template.xml:**
```xml
<root>
  <upper>{{ name | upper }}</upper>
  <lower>{{ name | lower }}</lower>
  <rounded>{{ price | round(2) }}</rounded>
  <default>{{ missing | default("N/A") }}</default>
</root>
```

**data.json:**
```json
{
  "name": "Hello World",
  "price": 19.99999
}
```

**expected.xml:**
```xml
<root>
  <upper>HELLO WORLD</upper>
  <lower>hello world</lower>
  <rounded>20.0</rounded>
  <default>N/A</default>
</root>
```

---

### 10.15 array_access

**template.xml:**
```xml
<root>
  <first>{{ items[0] }}</first>
  <second>{{ items[1].name }}</second>
  <last>{{ items[-1] }}</last>
</root>
```

**data.json:**
```json
{
  "items": [
    "plain",
    { "name": "nested" },
    "final"
  ]
}
```

**expected.xml:**
```xml
<root>
  <first>plain</first>
  <second>nested</second>
  <last>final</last>
</root>
```

---

### 10.16 expressions

**template.xml:**
```xml
<root>
  <sum>{{ a + b }}</sum>
  <product>{{ a * b }}</product>
  <ternary>{{ "yes" if flag else "no" }}</ternary>
  <comparison>{{ a > b }}</comparison>
</root>
```

**data.json:**
```json
{
  "a": 10,
  "b": 3,
  "flag": true
}
```

**expected.xml:**
```xml
<root>
  <sum>13</sum>
  <product>30</product>
  <ternary>yes</ternary>
  <comparison>true</comparison>
</root>
```

---

### 10.17 whitespace_in_control

Control tags with various whitespace patterns:

**template.xml:**
```xml
<root>
  <_>  {% for x in items %}  </_>
  <item>{{ x }}</item>
  <_>
    {% endfor %}
  </_>
</root>
```

**data.json:**
```json
{ "items": ["a"] }
```

**expected.xml:**
```xml
<root>
  <item>a</item>
</root>
```

---

### 10.18 special_characters

**template.xml:**
```xml
<root>
  <text>{{ content }}</text>
  <attr value="{{ attr_value }}"/>
</root>
```

**data.json:**
```json
{
  "content": "<script>alert('xss')</script>",
  "attr_value": "quote\"here"
}
```

**expected.xml:**
```xml
<root>
  <text>&lt;script&gt;alert('xss')&lt;/script&gt;</text>
  <attr value="quote&quot;here"/>
</root>
```

---

### 10.19 mixed_loop_conditional

**template.xml:**
```xml
<root>
  <_>{% for user in users %}</_>
  <user>
    <name>{{ user.name }}</name>
    <_>{% if user.active %}</_>
    <status>Active</status>
    <_>{% endif %}</_>
  </user>
  <_>{% endfor %}</_>
</root>
```

**data.json:**
```json
{
  "users": [
    { "name": "Alice", "active": true },
    { "name": "Bob", "active": false }
  ]
}
```

**expected.xml:**
```xml
<root>
  <user>
    <name>Alice</name>
    <status>Active</status>
  </user>
  <user>
    <name>Bob</name>
  </user>
</root>
```

---

### 10.20 root_not_removed

Root element should never be removed even if control-only:

**template.xml:**
```xml
<root>{% for x in items %}{{ x }}{% endfor %}</root>
```

**data.json:**
```json
{ "items": ["a", "b"] }
```

**expected.xml:**
```xml
<root>ab</root>
```

---

### 10.21 deeply_nested_removal

**template.xml:**
```xml
<root>
  <a>
    <b>
      <c>
        <d>
          <e>{% if show %}</e>
        </d>
      </c>
    </b>
    <content>{{ message }}</content>
    <b>
      <c>
        <d>
          <e>{% endif %}</e>
        </d>
      </c>
    </b>
  </a>
</root>
```

**data.json:**
```json
{ "show": true, "message": "Hello" }
```

**expected.xml:**
```xml
<root>
  <a>
    <content>Hello</content>
  </a>
</root>
```

The entire `<b><c><d><e>` chain is removed because all levels are control-only.

---

## 11. Integration Test Runner

```rust
// tests/integration.rs

use std::fs;
use std::path::Path;
use xml_template::{XmlTemplateEngine, Options};
use minijinja::Environment;
use pretty_assertions::assert_eq;

fn run_fixture(name: &str) {
    let fixture_dir = Path::new("tests/fixtures").join(name);

    let template = fs::read_to_string(fixture_dir.join("template.xml"))
        .expect("template.xml not found");
    let data: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(fixture_dir.join("data.json"))
            .expect("data.json not found")
    ).expect("invalid JSON");
    let expected = fs::read_to_string(fixture_dir.join("expected.xml"))
        .expect("expected.xml not found");

    let env = Environment::new();
    let engine = XmlTemplateEngine::new(&env);
    let result = engine.render(&template, &data).expect("render failed");

    assert_eq!(normalize_xml(&result), normalize_xml(&expected));
}

fn normalize_xml(xml: &str) -> String {
    // Normalize whitespace for comparison
    xml.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test] fn test_simple_variable() { run_fixture("simple_variable"); }
#[test] fn test_nested_property() { run_fixture("nested_property"); }
#[test] fn test_loop_basic() { run_fixture("loop_basic"); }
#[test] fn test_loop_empty() { run_fixture("loop_empty"); }
#[test] fn test_loop_nested() { run_fixture("loop_nested"); }
#[test] fn test_loop_variables() { run_fixture("loop_variables"); }
#[test] fn test_conditional_if() { run_fixture("conditional_if"); }
#[test] fn test_conditional_if_else() { run_fixture("conditional_if_else"); }
#[test] fn test_conditional_elif() { run_fixture("conditional_elif"); }
#[test] fn test_removal_single_level() { run_fixture("removal_single_level"); }
#[test] fn test_removal_multi_level() { run_fixture("removal_multi_level"); }
#[test] fn test_removal_preserves_siblings() { run_fixture("removal_preserves_siblings"); }
#[test] fn test_no_removal_mixed_content() { run_fixture("no_removal_mixed_content"); }
#[test] fn test_filters_basic() { run_fixture("filters_basic"); }
#[test] fn test_array_access() { run_fixture("array_access"); }
#[test] fn test_expressions() { run_fixture("expressions"); }
#[test] fn test_whitespace_in_control() { run_fixture("whitespace_in_control"); }
#[test] fn test_special_characters() { run_fixture("special_characters"); }
#[test] fn test_mixed_loop_conditional() { run_fixture("mixed_loop_conditional"); }
#[test] fn test_root_not_removed() { run_fixture("root_not_removed"); }
#[test] fn test_deeply_nested_removal() { run_fixture("deeply_nested_removal"); }
```

---

## 12. Unit Tests

```rust
// In src/preprocess.rs or separate test module

#[cfg(test)]
mod tests {
    use super::*;

    mod is_control_only {
        use super::*;

        #[test]
        fn simple_for() {
            assert!(is_control_only("{% for x in items %}"));
        }

        #[test]
        fn simple_endfor() {
            assert!(is_control_only("{% endfor %}"));
        }

        #[test]
        fn simple_if() {
            assert!(is_control_only("{% if condition %}"));
        }

        #[test]
        fn with_whitespace() {
            assert!(is_control_only("  {% for x in items %}  "));
        }

        #[test]
        fn with_newlines() {
            assert!(is_control_only("\n{% for x in items %}\n"));
        }

        #[test]
        fn expression_not_control() {
            assert!(!is_control_only("{{ name }}"));
        }

        #[test]
        fn mixed_not_control() {
            assert!(!is_control_only("{% for x in items %}{{ x }}{% endfor %}"));
        }

        #[test]
        fn text_not_control() {
            assert!(!is_control_only("Hello {% if x %}"));
        }

        #[test]
        fn empty_not_control() {
            assert!(!is_control_only(""));
        }

        #[test]
        fn whitespace_only_not_control() {
            assert!(!is_control_only("   "));
        }
    }

    mod find_removal_target {
        use super::*;

        #[test]
        fn single_level() {
            let xml = "<root><item>{% for x in y %}</item></root>";
            // Should mark <item> for removal
        }

        #[test]
        fn multi_level() {
            let xml = "<root><a><b>{% for x in y %}</b></a></root>";
            // Should mark <a> for removal (topmost control-only)
        }

        #[test]
        fn stops_at_content() {
            let xml = "<root><a><b>{% for x in y %}</b><c>text</c></a></root>";
            // Should mark <b> only (a has content sibling)
        }

        #[test]
        fn never_removes_root() {
            let xml = "<root>{% for x in y %}</root>";
            // Should not mark root
        }
    }
}
```

---

## 13. Error Test Cases

```rust
#[cfg(test)]
mod error_tests {
    use super::*;

    #[test]
    fn unclosed_expression() {
        let template = "<root>{{ name</root>";
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);
        let result = engine.render(template, &json!({"name": "test"}));
        assert!(matches!(result, Err(TemplateError::TemplateSyntax { .. })));
    }

    #[test]
    fn unclosed_control() {
        let template = "<root>{% for x in items %}</root>";
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);
        let result = engine.render(template, &json!({"items": []}));
        assert!(matches!(result, Err(TemplateError::TemplateSyntax { .. })));
    }

    #[test]
    fn missing_variable_strict() {
        let template = "<root>{{ undefined }}</root>";
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);
        let result = engine.render(template, &json!({}));
        assert!(result.is_err());
    }

    #[test]
    fn invalid_xml() {
        let template = "<root><unclosed></root>";
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);
        let result = engine.render(template, &json!({}));
        assert!(matches!(result, Err(TemplateError::XmlParse { .. })));
    }
}
```

---

## 14. Implementation Phases

### Phase 1: Project Setup
- [ ] Initialize Cargo project
- [ ] Add dependencies
- [ ] Create module structure
- [ ] Define public types (XmlTemplateEngine, Options, TemplateError)

### Phase 2: Core Logic
- [ ] Implement is_control_only function
- [ ] Implement XML tree wrapper (using quick-xml)
- [ ] Implement find_removal_target algorithm
- [ ] Implement preprocess (mark elements)
- [ ] Implement postprocess (remove elements)
- [ ] Wire up render method

### Phase 3: Test Fixtures
- [ ] Create all fixture directories
- [ ] Write template.xml, data.json, expected.xml for each
- [ ] Implement test runner
- [ ] Run and fix failing tests

### Phase 4: Edge Cases & Polish
- [ ] Handle XML special characters
- [ ] Handle deeply nested structures
- [ ] Error messages with context
- [ ] Documentation

---

## 15. Usage Example

```rust
use xml_template::{XmlTemplateEngine, Options, MissingVariableBehavior};
use minijinja::Environment;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create and configure MiniJinja environment
    let mut env = Environment::new();
    env.add_filter("currency", |value: f64| format!("${:.2}", value));

    // Create template engine
    let engine = XmlTemplateEngine::new(&env);

    // Template with visible control flow
    let template = r#"
        <invoice>
            <customer>{{ customer.name }}</customer>
            <items>
                <_>{% for item in items %}</_>
                <item>
                    <name>{{ item.name }}</name>
                    <price>{{ item.price | currency }}</price>
                </item>
                <_>{% endfor %}</_>
            </items>
            <_>{% if notes %}</_>
            <notes>{{ notes }}</notes>
            <_>{% endif %}</_>
        </invoice>
    "#;

    // Data
    let data = json!({
        "customer": { "name": "Acme Corp" },
        "items": [
            { "name": "Widget", "price": 9.99 },
            { "name": "Gadget", "price": 24.99 }
        ],
        "notes": "Rush delivery requested"
    });

    // Render
    let result = engine.render(template, &data)?;
    println!("{}", result);

    Ok(())
}
```

Output:
```xml
<invoice>
    <customer>Acme Corp</customer>
    <items>
        <item>
            <name>Widget</name>
            <price>$9.99</price>
        </item>
        <item>
            <name>Gadget</name>
            <price>$24.99</price>
        </item>
    </items>
    <notes>Rush delivery requested</notes>
</invoice>
```
