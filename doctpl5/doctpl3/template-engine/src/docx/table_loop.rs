//! Table row loop handling for DOCX documents.
//!
//! In DOCX tables, a for loop like `{% for item in items %}...{% endfor %}`
//! needs special handling. Instead of just rendering the text, we need to
//! duplicate the entire table row (`<w:tr>`) for each iteration.
//!
//! This module detects such loops and expands them before template rendering.

use crate::error::RenderError;
use minijinja::Environment;
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

/// Represents a detected table row loop.
#[derive(Debug, Clone)]
pub struct TableRowLoop {
    /// Index of the table in the document (0-based).
    pub table_index: usize,
    /// Index of the row within the table (0-based).
    pub row_index: usize,
    /// The full for-loop expression (e.g., "item in items").
    pub loop_expr: String,
    /// The iteration variable name (e.g., "item").
    pub iter_var: String,
    /// The collection expression (e.g., "items").
    pub collection_expr: String,
    /// The row XML with {% for %} and {% endfor %} removed.
    pub row_template: String,
    /// Original row XML for replacement.
    pub original_row: String,
}

/// Detect table row loops in the XML document.
///
/// A row loop is detected when:
/// 1. A `{% for ... %}` tag appears in a table row (`<w:tr>`)
/// 2. The corresponding `{% endfor %}` is in the same row
pub fn detect_table_row_loops(xml: &str) -> Vec<TableRowLoop> {
    let mut loops = Vec::new();

    static TABLE_RE: OnceLock<Regex> = OnceLock::new();
    let table_re = TABLE_RE.get_or_init(|| Regex::new(r"<w:tbl[^>]*>.*?</w:tbl>").unwrap());

    static ROW_RE: OnceLock<Regex> = OnceLock::new();
    let row_re = ROW_RE.get_or_init(|| Regex::new(r"<w:tr[^>]*>.*?</w:tr>").unwrap());

    for (table_idx, table_match) in table_re.find_iter(xml).enumerate() {
        let table_content = table_match.as_str();

        for (row_idx, row_match) in row_re.find_iter(table_content).enumerate() {
            let row_content = row_match.as_str();

            if let Some(loop_info) = parse_row_loop(row_content) {
                loops.push(TableRowLoop {
                    table_index: table_idx,
                    row_index: row_idx,
                    loop_expr: loop_info.full_expr,
                    iter_var: loop_info.iter_var,
                    collection_expr: loop_info.collection,
                    row_template: loop_info.row_template,
                    original_row: row_content.to_string(),
                });
            }
        }
    }

    loops
}

/// Parsed loop information.
struct LoopInfo {
    full_expr: String,
    iter_var: String,
    collection: String,
    row_template: String,
}

/// Parse a row to check if it contains a for loop.
fn parse_row_loop(row: &str) -> Option<LoopInfo> {
    // Extract all text content to find the loop
    let text = extract_text_content(row);

    // Look for {% for ... %} ... {% endfor %} pattern
    static FOR_RE: OnceLock<Regex> = OnceLock::new();
    let for_re = FOR_RE
        .get_or_init(|| Regex::new(r"\{%\s*for\s+(\w+)\s+in\s+([^%]+?)\s*%\}").unwrap());

    static ENDFOR_RE: OnceLock<Regex> = OnceLock::new();
    let endfor_re = ENDFOR_RE.get_or_init(|| Regex::new(r"\{%\s*endfor\s*%\}").unwrap());

    // Check if both for and endfor are in this row
    let for_match = for_re.captures(&text)?;
    if !endfor_re.is_match(&text) {
        return None;
    }

    let iter_var = for_match.get(1)?.as_str().to_string();
    let collection = for_match.get(2)?.as_str().trim().to_string();
    let full_expr = format!("{} in {}", iter_var, collection);

    // Remove the for and endfor tags from the row template
    let row_template = remove_for_tags(row);

    Some(LoopInfo {
        full_expr,
        iter_var,
        collection,
        row_template,
    })
}

/// Extract text content from XML (strips all tags).
fn extract_text_content(xml: &str) -> String {
    static TEXT_RE: OnceLock<Regex> = OnceLock::new();
    let text_re = TEXT_RE.get_or_init(|| Regex::new(r"<w:t[^>]*>([^<]*)</w:t>").unwrap());

    text_re
        .captures_iter(xml)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str()))
        .collect::<Vec<_>>()
        .join("")
}

/// Remove {% for ... %} and {% endfor %} tags from the row.
fn remove_for_tags(row: &str) -> String {
    static FOR_TAG_RE: OnceLock<Regex> = OnceLock::new();
    let for_tag_re =
        FOR_TAG_RE.get_or_init(|| Regex::new(r"\{%\s*for\s+\w+\s+in\s+[^%]+?\s*%\}").unwrap());

    static ENDFOR_TAG_RE: OnceLock<Regex> = OnceLock::new();
    let endfor_tag_re = ENDFOR_TAG_RE.get_or_init(|| Regex::new(r"\{%\s*endfor\s*%\}").unwrap());

    let result = for_tag_re.replace_all(row, "");
    endfor_tag_re.replace_all(&result, "").to_string()
}

/// Expand table row loops by duplicating rows for each item.
pub fn expand_table_row_loops(
    xml: &str,
    data: &Value,
    env: &Environment,
) -> Result<String, RenderError> {
    let loops = detect_table_row_loops(xml);
    if loops.is_empty() {
        return Ok(xml.to_string());
    }

    let mut result = xml.to_string();

    // Process in reverse order to maintain indices
    for row_loop in loops.into_iter().rev() {
        // Evaluate the collection expression
        let collection = eval_collection_expression(&row_loop.collection_expr, data)?;

        let items = collection
            .as_array()
            .ok_or_else(|| RenderError::NotAnArray(row_loop.collection_expr.clone()))?;

        // Render the row template for each item
        let mut expanded_rows = String::new();

        for (index, item) in items.iter().enumerate() {
            // Create context with item and loop variables
            let mut context = data.clone();
            if let Value::Object(ref mut map) = context {
                map.insert(row_loop.iter_var.clone(), item.clone());
                map.insert(
                    "loop".to_string(),
                    serde_json::json!({
                        "index": index + 1,
                        "index0": index,
                        "first": index == 0,
                        "last": index == items.len() - 1,
                        "length": items.len(),
                        "revindex": items.len() - index,
                        "revindex0": items.len() - index - 1,
                    }),
                );
            }

            // Render this iteration
            let rendered = env.render_str(&row_loop.row_template, context)?;
            expanded_rows.push_str(&rendered);
        }

        // Replace the original row with expanded rows
        if let Some(pos) = result.find(&row_loop.original_row) {
            result.replace_range(pos..pos + row_loop.original_row.len(), &expanded_rows);
        }
    }

    Ok(result)
}

/// Evaluate a collection expression against the data.
fn eval_collection_expression(expr: &str, data: &Value) -> Result<Value, RenderError> {
    // Simple path evaluation (e.g., "items", "order.items", "data.nested.list")
    let parts: Vec<&str> = expr.trim().split('.').collect();

    let mut current = data;
    for part in parts {
        // Handle array indexing
        if part.contains('[') {
            if let Some(bracket_pos) = part.find('[') {
                let key = &part[..bracket_pos];
                let index_str = &part[bracket_pos + 1..part.len() - 1];

                current = current.get(key).ok_or_else(|| {
                    RenderError::MissingVariable {
                        name: key.to_string(),
                    }
                })?;

                if let Ok(index) = index_str.parse::<usize>() {
                    current = current.get(index).ok_or_else(|| {
                        RenderError::MissingVariable {
                            name: format!("{}[{}]", key, index),
                        }
                    })?;
                }
            }
        } else {
            current = current.get(part).ok_or_else(|| RenderError::MissingVariable {
                name: part.to_string(),
            })?;
        }
    }

    Ok(current.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_text_content() {
        let xml = r#"<w:r><w:t>Hello</w:t></w:r><w:r><w:t> World</w:t></w:r>"#;
        assert_eq!(extract_text_content(xml), "Hello World");
    }

    #[test]
    fn test_parse_row_loop() {
        let row = r#"<w:tr><w:tc><w:p><w:r><w:t>{% for item in items %}{{ item.name }}{% endfor %}</w:t></w:r></w:p></w:tc></w:tr>"#;
        let info = parse_row_loop(row).unwrap();
        assert_eq!(info.iter_var, "item");
        assert_eq!(info.collection, "items");
    }

    #[test]
    fn test_parse_row_loop_no_endfor() {
        let row = r#"<w:tr><w:tc><w:p><w:r><w:t>{% for item in items %}{{ item.name }}</w:t></w:r></w:p></w:tc></w:tr>"#;
        assert!(parse_row_loop(row).is_none());
    }

    #[test]
    fn test_remove_for_tags() {
        let row = "{% for x in items %}{{ x.name }}{% endfor %}";
        let cleaned = remove_for_tags(row);
        assert_eq!(cleaned, "{{ x.name }}");
    }

    #[test]
    fn test_eval_collection_expression() {
        let data = serde_json::json!({
            "items": [1, 2, 3],
            "nested": {
                "list": ["a", "b"]
            }
        });

        let result = eval_collection_expression("items", &data).unwrap();
        assert_eq!(result, serde_json::json!([1, 2, 3]));

        let result = eval_collection_expression("nested.list", &data).unwrap();
        assert_eq!(result, serde_json::json!(["a", "b"]));
    }

    #[test]
    fn test_detect_table_row_loops() {
        let xml = r#"<w:document>
            <w:tbl>
                <w:tr><w:tc><w:p><w:r><w:t>Header</w:t></w:r></w:p></w:tc></w:tr>
                <w:tr><w:tc><w:p><w:r><w:t>{% for item in items %}{{ item.name }}{% endfor %}</w:t></w:r></w:p></w:tc></w:tr>
            </w:tbl>
        </w:document>"#;

        let loops = detect_table_row_loops(xml);
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0].iter_var, "item");
        assert_eq!(loops[0].collection_expr, "items");
    }
}
