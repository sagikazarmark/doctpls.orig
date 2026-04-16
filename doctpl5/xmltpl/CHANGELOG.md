# Changelog

## [Unreleased]

### Added

#### Feature 1: Configurable Removal Targets

Added optional `removal_targets` configuration that specifies which elements are valid removal targets during preprocessing. This is useful for document formats like Word DOCX where certain elements (e.g., table cells `w:tc`) cannot be empty.

**Files modified:**
- `src/options.rs` - Added `removal_targets: Option<HashSet<String>>` field to `Options`
- `src/preprocess.rs` - Added `matches_removal_target()` helper and updated `find_removal_target()` to accept targets
- `src/engine.rs` - Updated to pass options to preprocessing functions
- `src/xml_tree.rs` - Added `element_name()` method for element name retrieval

**Usage:**
```rust
use xml_template::{XmlTemplateEngine, Options};
use std::collections::HashSet;

let options = Options {
    // Only allow "p" and "tr" elements (any namespace) to be removed
    removal_targets: Some(["p", "tr"].into_iter().map(String::from).collect()),
    ..Default::default()
};

let engine = XmlTemplateEngine::with_options(&env, options);
```

**Matching behavior:**
- Local name matching: `"tr"` matches `<tr>`, `<w:tr>`, `<foo:tr>`
- Qualified name matching: `"w:tr"` matches only `<w:tr>`
- Mixed: `["p", "w:tr"]` - `"p"` matches any namespace, `"w:tr"` matches exactly

**Edge cases:**
- `None` (default): Any control-only element can be removed (existing behavior)
- `Some(empty_set)`: No elements will be removed

---

#### Feature 2: Error Location Reporting

Added `ErrorLocation` struct to provide XML context in error messages. Errors now include line/column numbers and surrounding context to help users locate issues in their templates.

**Files modified:**
- `src/error.rs` - Added `ErrorLocation` struct with `line`, `column`, `path`, and `context` fields
- `src/xml_tree.rs` - Updated XML parse errors to include position information
- `src/tag_merging/expression.rs` - Updated unclosed delimiter errors to include location and context
- `src/lib.rs` - Re-exported `ErrorLocation` for public API access

**New error format:**
```
// Before:
XML parsing error: Error at position 42: unexpected end of input

// After:
XML parsing error at line 5, column 10: unexpected end of input
```

```
// Before:
Unclosed delimiter '{{' starting at position 15

// After:
Unclosed delimiter '{{' at line 3, column 15
```

**ErrorLocation API:**
```rust
use xml_template::ErrorLocation;

// Create location with line and column
let loc = ErrorLocation::at_position(5, 10);

// Add optional context
let loc = loc.with_context("...{{ unclosed".to_string());

// Add optional path
let loc = loc.with_path("/root/items/item".to_string());
```

**Error handling example:**
```rust
match engine.render(template, &data) {
    Ok(result) => println!("{}", result),
    Err(TemplateError::XmlParse { message, location }) => {
        if let Some(loc) = location {
            eprintln!("Parse error at line {}, col {}: {}",
                loc.line.unwrap_or(0),
                loc.column.unwrap_or(0),
                message);
        }
    }
    Err(e) => eprintln!("Error: {}", e),
}
```

---

### Test Coverage

- 97 unit tests (all passing)
- 53 integration tests (all passing)
- New tests added for:
  - `matches_removal_target()` function (5 tests)
  - Removal targets integration (4 tests)
  - `ErrorLocation` display formatting (3 tests)
  - Error variant location fields (3 tests)
