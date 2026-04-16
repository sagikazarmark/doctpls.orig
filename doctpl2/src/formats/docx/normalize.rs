//! DOCX XML normalization - handles fragmented template expressions.
//!
//! This module implements the critical normalization algorithm that makes WYSIWYG
//! template authoring possible. It reconstructs template expressions that Word
//! (or other DOCX editors) may split across multiple XML runs.

use crate::error::{Result, TemplateError};

/// Normalize DOCX XML content by merging fragmented template expressions.
///
/// This is the main entry point for XML normalization.
pub fn normalize_docx_xml(xml: &str) -> Result<String> {
    // Process each paragraph independently
    let mut result = String::new();
    let mut pos = 0;

    while pos < xml.len() {
        // Find next paragraph
        if let Some(p_start) = xml[pos..].find("<w:p") {
            let p_start_abs = pos + p_start;

            // Copy content before paragraph
            result.push_str(&xml[pos..p_start_abs]);

            // Find end of paragraph
            if let Some(p_end) = find_matching_close(&xml[p_start_abs..], "w:p") {
                let p_end_abs = p_start_abs + p_end;
                let paragraph = &xml[p_start_abs..p_end_abs];

                // Normalize this paragraph
                let normalized_p = normalize_paragraph(paragraph)?;
                result.push_str(&normalized_p);

                pos = p_end_abs;
            } else {
                // No closing tag found, copy rest
                result.push_str(&xml[p_start_abs..]);
                break;
            }
        } else {
            // No more paragraphs, copy rest
            result.push_str(&xml[pos..]);
            break;
        }
    }

    Ok(result)
}

/// Normalize a single paragraph's XML
fn normalize_paragraph(paragraph: &str) -> Result<String> {
    // Extract all runs from the paragraph
    let runs = extract_runs(paragraph);

    if runs.is_empty() {
        return Ok(paragraph.to_string());
    }

    // Concatenate all text to find template expressions
    let full_text: String = runs.iter().map(|r| r.text.as_str()).collect();

    // Find all template expressions
    let expressions = find_expressions(&full_text)?;

    if expressions.is_empty() {
        // No template expressions, return unchanged
        return Ok(paragraph.to_string());
    }

    // Check if any expression spans multiple runs
    let needs_normalization = expressions.iter().any(|expr| {
        let start_run = find_run_at_offset(&runs, expr.start);
        let end_run = find_run_at_offset(&runs, expr.end.saturating_sub(1));
        start_run != end_run
    });

    if !needs_normalization {
        return Ok(paragraph.to_string());
    }

    // Rebuild paragraph with merged runs
    rebuild_paragraph(paragraph, &runs, &expressions)
}

/// Information about a text run
#[derive(Debug)]
struct RunInfo {
    /// Full XML of the run element
    full_xml: String,
    /// Start position in the concatenated text
    text_start: usize,
    /// End position in the concatenated text
    text_end: usize,
    /// The text content
    text: String,
    /// Run properties (formatting)
    properties: Option<String>,
}

/// A detected template expression
#[derive(Debug)]
#[allow(dead_code)]
struct ExpressionSpan {
    start: usize,
    end: usize,
    text: String,
}

/// Extract all runs from a paragraph
fn extract_runs(paragraph: &str) -> Vec<RunInfo> {
    let mut runs = Vec::new();
    let mut text_offset = 0;
    let mut pos = 0;

    while pos < paragraph.len() {
        // Find next run
        if let Some(r_start) = paragraph[pos..].find("<w:r") {
            let r_start_abs = pos + r_start;

            // Make sure it's not a <w:rPr> tag
            let after_tag = &paragraph[r_start_abs..];
            if after_tag.starts_with("<w:rPr") {
                pos = r_start_abs + 1;
                continue;
            }

            // Check if it's a self-closing tag or has content
            if let Some(close_bracket) = after_tag.find('>') {
                let tag_content = &after_tag[..close_bracket];
                if tag_content.ends_with('/') {
                    // Self-closing, no content
                    pos = r_start_abs + close_bracket + 1;
                    continue;
                }
            }

            // Find end of run
            if let Some(r_end) = find_matching_close(&paragraph[r_start_abs..], "w:r") {
                let r_end_abs = r_start_abs + r_end;
                let run_xml = &paragraph[r_start_abs..r_end_abs];

                // Extract text and properties
                let text = extract_text_from_run(run_xml);
                let properties = extract_properties_from_run(run_xml);

                let text_len = text.chars().count();

                runs.push(RunInfo {
                    full_xml: run_xml.to_string(),
                    text_start: text_offset,
                    text_end: text_offset + text_len,
                    text,
                    properties,
                });

                text_offset += text_len;
                pos = r_end_abs;
            } else {
                pos = r_start_abs + 1;
            }
        } else {
            break;
        }
    }

    runs
}

/// Find the closing tag for an element
fn find_matching_close(xml: &str, tag_name: &str) -> Option<usize> {
    let open_tag = format!("<{}", tag_name);
    let close_tag = format!("</{}>", tag_name);

    let mut depth = 0;
    let mut pos = 0;

    while pos < xml.len() {
        // Check for opening tag
        if xml[pos..].starts_with(&open_tag) {
            let rest = &xml[pos + open_tag.len()..];
            // Make sure it's this tag and not a longer tag name
            if let Some(first_char) = rest.chars().next() {
                if first_char == '>' || first_char == ' ' || first_char == '/' {
                    // Check for self-closing
                    if let Some(close_bracket) = rest.find('>') {
                        if rest[..close_bracket].ends_with('/') {
                            pos += open_tag.len() + close_bracket + 1;
                            continue;
                        }
                    }
                    depth += 1;
                    pos += open_tag.len();
                    continue;
                }
            }
        }

        // Check for closing tag
        if xml[pos..].starts_with(&close_tag) {
            depth -= 1;
            if depth == 0 {
                return Some(pos + close_tag.len());
            }
            pos += close_tag.len();
            continue;
        }

        pos += 1;
    }

    None
}

/// Extract text content from a run
fn extract_text_from_run(run: &str) -> String {
    let mut text = String::new();
    let mut pos = 0;

    while pos < run.len() {
        // Find <w:t> elements
        if let Some(t_start) = run[pos..].find("<w:t") {
            let t_start_abs = pos + t_start;

            // Find the closing >
            if let Some(close_bracket) = run[t_start_abs..].find('>') {
                let content_start = t_start_abs + close_bracket + 1;

                // Find </w:t>
                if let Some(t_end) = run[content_start..].find("</w:t>") {
                    let content = &run[content_start..content_start + t_end];
                    text.push_str(content);
                    pos = content_start + t_end + 6;
                    continue;
                }
            }
        }

        pos += 1;
    }

    text
}

/// Extract run properties from a run
fn extract_properties_from_run(run: &str) -> Option<String> {
    if let Some(rpr_start) = run.find("<w:rPr") {
        if let Some(rpr_end) = find_matching_close(&run[rpr_start..], "w:rPr") {
            return Some(run[rpr_start..rpr_start + rpr_end].to_string());
        }
    }
    None
}

/// Find all template expressions in text
fn find_expressions(text: &str) -> Result<Vec<ExpressionSpan>> {
    let mut expressions = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '{' && i + 1 < chars.len() {
            let (delim_type, close_delim) = match chars[i + 1] {
                '{' => (Some("output"), "}}"),
                '%' => (Some("control"), "%}"),
                '#' => (Some("comment"), "#}"),
                _ => (None, ""),
            };

            if delim_type.is_some() {
                // Find closing delimiter
                let start_byte = chars[..i].iter().map(|c| c.len_utf8()).sum();
                if let Some((_end_byte, expr_text)) = find_closing_delimiter(text, start_byte, close_delim)? {
                    let expr_char_count = expr_text.chars().count();
                    expressions.push(ExpressionSpan {
                        start: i,
                        end: i + expr_char_count,
                        text: expr_text,
                    });
                    i += expr_char_count;
                    continue;
                } else {
                    return Err(TemplateError::UnmatchedDelimiter {
                        delimiter: format!("{}{}", chars[i], chars[i + 1]),
                        position: crate::error::Position::new(1, i + 1, start_byte),
                    });
                }
            }
        }
        i += 1;
    }

    Ok(expressions)
}

/// Find closing delimiter, handling nested structures and strings
fn find_closing_delimiter(text: &str, start: usize, close_delim: &str) -> Result<Option<(usize, String)>> {
    let chars: Vec<char> = text[start..].chars().collect();
    let mut i = 2; // Skip opening delimiter
    let mut in_string = false;
    let mut string_char = '"';
    let mut bracket_depth: u32 = 0;
    let mut paren_depth: u32 = 0;

    let close_chars: Vec<char> = close_delim.chars().collect();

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

        // Check for closing delimiter
        if bracket_depth == 0 && paren_depth == 0 {
            let remaining: String = chars[i..].iter().collect();
            if remaining.starts_with(close_delim) {
                let end_char_idx = i + close_chars.len();
                let expr: String = chars[..end_char_idx].iter().collect();
                let end_byte = start + expr.len();
                return Ok(Some((end_byte, expr)));
            }
        }

        i += 1;
    }

    Ok(None)
}

/// Find which run contains a given character offset
fn find_run_at_offset(runs: &[RunInfo], char_offset: usize) -> usize {
    for (i, run) in runs.iter().enumerate() {
        if char_offset >= run.text_start && char_offset < run.text_end {
            return i;
        }
    }
    runs.len().saturating_sub(1)
}

/// Rebuild paragraph with merged runs
fn rebuild_paragraph(
    original: &str,
    runs: &[RunInfo],
    _expressions: &[ExpressionSpan],
) -> Result<String> {
    // Build the merged text
    let full_text: String = runs.iter().map(|r| r.text.as_str()).collect();

    // Create a single run with all the text
    let first_run_props = runs.first().and_then(|r| r.properties.clone());

    let merged_run = create_run(&full_text, first_run_props.as_deref());

    // Find the position of the first run in the original paragraph
    if let Some(first_run) = runs.first() {
        if let Some(first_pos) = original.find(&first_run.full_xml) {
            // Find the position after the last run
            if let Some(last_run) = runs.last() {
                if let Some(last_start) = original.rfind(&last_run.full_xml) {
                    let last_end = last_start + last_run.full_xml.len();

                    // Build new paragraph
                    let mut result = String::new();
                    result.push_str(&original[..first_pos]);
                    result.push_str(&merged_run);
                    result.push_str(&original[last_end..]);
                    return Ok(result);
                }
            }
        }
    }

    // Fallback: return original
    Ok(original.to_string())
}

/// Create a run element with text and optional properties
fn create_run(text: &str, properties: Option<&str>) -> String {
    let mut run = String::from("<w:r>");

    if let Some(props) = properties {
        run.push_str(props);
    }

    // Escape XML entities in text
    let escaped_text = escape_xml_text(text);

    // Create text element with xml:space="preserve" if needed
    if text.starts_with(' ') || text.ends_with(' ') || text.contains("  ") {
        run.push_str(&format!("<w:t xml:space=\"preserve\">{}</w:t>", escaped_text));
    } else {
        run.push_str(&format!("<w:t>{}</w:t>", escaped_text));
    }

    run.push_str("</w:r>");
    run
}

/// Escape XML special characters in text
fn escape_xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_intact() {
        let xml = r#"<w:p><w:r><w:t>{{ name }}</w:t></w:r></w:p>"#;
        let result = normalize_docx_xml(xml).unwrap();
        // Should be essentially unchanged (may have minor formatting differences)
        assert!(result.contains("{{ name }}"));
    }

    #[test]
    fn test_normalize_two_runs() {
        let xml = r#"<w:p><w:r><w:t>{{</w:t></w:r><w:r><w:t> name }}</w:t></w:r></w:p>"#;
        let result = normalize_docx_xml(xml).unwrap();
        assert!(result.contains("{{ name }}"));
    }

    #[test]
    fn test_normalize_three_runs() {
        let xml = r#"<w:p><w:r><w:t>{</w:t></w:r><w:r><w:t>{</w:t></w:r><w:r><w:t>name}}</w:t></w:r></w:p>"#;
        let result = normalize_docx_xml(xml).unwrap();
        assert!(result.contains("{{name}}"));
    }

    #[test]
    fn test_normalize_control_statement() {
        let xml = r#"<w:p><w:r><w:t>{%</w:t></w:r><w:r><w:t> for item in items </w:t></w:r><w:r><w:t>%}</w:t></w:r></w:p>"#;
        let result = normalize_docx_xml(xml).unwrap();
        assert!(result.contains("{% for item in items %}"));
    }

    #[test]
    fn test_normalize_comment() {
        let xml = r#"<w:p><w:r><w:t>{#</w:t></w:r><w:r><w:t> comment </w:t></w:r><w:r><w:t>#}</w:t></w:r></w:p>"#;
        let result = normalize_docx_xml(xml).unwrap();
        assert!(result.contains("{# comment #}"));
    }

    #[test]
    fn test_normalize_with_formatting() {
        let xml = r#"<w:p><w:r><w:t>{{</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>name</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>"#;
        let result = normalize_docx_xml(xml).unwrap();
        assert!(result.contains("{{name}}") || result.contains("{{ name }}"));
    }

    #[test]
    fn test_normalize_preserves_text_outside() {
        let xml = r#"<w:p><w:r><w:t>Hello {{</w:t></w:r><w:r><w:t>name}}, welcome!</w:t></w:r></w:p>"#;
        let result = normalize_docx_xml(xml).unwrap();
        assert!(result.contains("Hello"));
        assert!(result.contains("welcome!"));
    }

    #[test]
    fn test_find_expressions() {
        let text = "Hello {{ name }}, your order total is {{ total | format_number(2) }}.";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 2);
        assert_eq!(exprs[0].text, "{{ name }}");
        assert_eq!(exprs[1].text, "{{ total | format_number(2) }}");
    }

    #[test]
    fn test_find_expressions_nested_brackets() {
        let text = "{{ items | default([]) }}";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 1);
        assert_eq!(exprs[0].text, "{{ items | default([]) }}");
    }

    #[test]
    fn test_extract_text_from_run() {
        let run = r#"<w:r><w:rPr><w:b/></w:rPr><w:t>Hello</w:t></w:r>"#;
        let text = extract_text_from_run(run);
        assert_eq!(text, "Hello");
    }

    #[test]
    fn test_extract_properties_from_run() {
        let run = r#"<w:r><w:rPr><w:b/></w:rPr><w:t>Hello</w:t></w:r>"#;
        let props = extract_properties_from_run(run);
        assert!(props.is_some());
        assert!(props.unwrap().contains("<w:b/>"));
    }
}
