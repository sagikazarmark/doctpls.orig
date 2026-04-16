//! XML normalization for DOCX documents.
//!
//! This module handles the critical task of normalizing DOCX XML to merge
//! fragmented template expressions. When users type `{{ name }}` in Word,
//! the underlying XML often splits this across multiple `<w:r>` (run) elements
//! due to spell checking, formatting changes, or revision tracking.
//!
//! The normalization algorithm:
//! 1. Finds all paragraphs (`<w:p>`) in the document
//! 2. For each paragraph, concatenates all text from runs
//! 3. Identifies template expressions that span multiple runs
//! 4. Merges the text into a single run, preserving the expression

use crate::error::NormalizeError;
use regex::Regex;
use std::sync::OnceLock;

/// Type of template delimiter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelimiterType {
    /// Output expression: `{{ }}`
    Output,
    /// Control statement: `{% %}`
    Control,
    /// Comment: `{# #}`
    Comment,
}

impl DelimiterType {
    /// Returns the opening delimiter string.
    pub fn open(&self) -> &'static str {
        match self {
            DelimiterType::Output => "{{",
            DelimiterType::Control => "{%",
            DelimiterType::Comment => "{#",
        }
    }

    /// Returns the closing delimiter string.
    pub fn close(&self) -> &'static str {
        match self {
            DelimiterType::Output => "}}",
            DelimiterType::Control => "%}",
            DelimiterType::Comment => "#}",
        }
    }
}

/// Information about a detected expression span.
#[derive(Debug, Clone)]
struct ExpressionSpan {
    /// Start position in the concatenated text.
    start: usize,
    /// End position (exclusive) in the concatenated text.
    end: usize,
    /// The delimiter type.
    #[allow(dead_code)]
    delimiter_type: DelimiterType,
}

/// Normalize an entire DOCX XML document.
///
/// This processes all paragraphs in the document, merging any template
/// expressions that have been split across multiple runs.
pub fn normalize_docx_xml(xml: &str) -> Result<String, NormalizeError> {
    // Use regex to find and process each paragraph
    static PARAGRAPH_RE: OnceLock<Regex> = OnceLock::new();
    let para_re = PARAGRAPH_RE.get_or_init(|| {
        Regex::new(r"<w:p[^>]*>.*?</w:p>").unwrap()
    });

    let mut result = xml.to_string();
    let mut offset: i64 = 0;

    // Find all paragraphs and normalize them
    for cap in para_re.find_iter(xml) {
        let original = cap.as_str();
        match normalize_paragraph(original) {
            Ok(normalized) => {
                if normalized != original {
                    let start = (cap.start() as i64 + offset) as usize;
                    let end = (cap.end() as i64 + offset) as usize;
                    result.replace_range(start..end, &normalized);
                    offset += normalized.len() as i64 - original.len() as i64;
                }
            }
            Err(e) => return Err(e),
        }
    }

    Ok(result)
}

/// Normalize a single paragraph, merging fragmented expressions.
pub fn normalize_paragraph(paragraph: &str) -> Result<String, NormalizeError> {
    // Extract all text content and run information
    let runs = extract_runs(paragraph);
    if runs.is_empty() {
        return Ok(paragraph.to_string());
    }

    // Concatenate all text to find expressions
    let full_text: String = runs.iter().map(|r| r.text.as_str()).collect();

    // Find all template expressions
    let expressions = find_expressions(&full_text)?;

    // If no expressions span multiple runs, return unchanged
    if expressions.iter().all(|expr| {
        let runs_involved = find_runs_for_span(&runs, expr.start, expr.end);
        runs_involved.len() <= 1
    }) {
        return Ok(paragraph.to_string());
    }

    // Build the normalized paragraph
    let mut result = paragraph.to_string();

    // Process expressions in reverse order to maintain indices
    for expr in expressions.iter().rev() {
        let runs_involved = find_runs_for_span(&runs, expr.start, expr.end);
        if runs_involved.len() > 1 {
            result = merge_runs_for_expression(&result, &runs, &runs_involved, expr)?;
        }
    }

    Ok(result)
}

/// Information about a single text run.
#[derive(Debug, Clone)]
struct RunInfo {
    /// The text content of this run.
    text: String,
    /// Start offset in concatenated paragraph text.
    start_offset: usize,
    /// End offset (exclusive) in concatenated paragraph text.
    end_offset: usize,
    /// Start position of the run's text element in the original XML.
    xml_text_start: usize,
    /// End position of the run's text element in the original XML.
    xml_text_end: usize,
    /// The original text element XML (e.g., "<w:t>hello</w:t>").
    xml_text_element: String,
}

/// Extract run information from a paragraph.
fn extract_runs(paragraph: &str) -> Vec<RunInfo> {
    static TEXT_RE: OnceLock<Regex> = OnceLock::new();
    let text_re = TEXT_RE.get_or_init(|| {
        // Match <w:t> elements, including those with xml:space attribute
        Regex::new(r#"<w:t(?:\s+[^>]*)?>([^<]*)</w:t>"#).unwrap()
    });

    let mut runs = Vec::new();
    let mut offset = 0;

    for cap in text_re.captures_iter(paragraph) {
        let full_match = cap.get(0).unwrap();
        let text = cap.get(1).map(|m| m.as_str()).unwrap_or("");

        runs.push(RunInfo {
            text: text.to_string(),
            start_offset: offset,
            end_offset: offset + text.len(),
            xml_text_start: full_match.start(),
            xml_text_end: full_match.end(),
            xml_text_element: full_match.as_str().to_string(),
        });

        offset += text.len();
    }

    runs
}

/// Find all template expressions in concatenated text.
fn find_expressions(text: &str) -> Result<Vec<ExpressionSpan>, NormalizeError> {
    let mut expressions = Vec::new();
    let mut pos = 0;
    let chars: Vec<char> = text.chars().collect();

    while pos < chars.len() {
        // Look for opening delimiters
        if pos + 1 < chars.len() && chars[pos] == '{' {
            let delimiter_type = match chars[pos + 1] {
                '{' => Some(DelimiterType::Output),
                '%' => Some(DelimiterType::Control),
                '#' => Some(DelimiterType::Comment),
                _ => None,
            };

            if let Some(dtype) = delimiter_type {
                let start = pos;
                // Find the matching closing delimiter
                let search_start = pos + 2;
                let remaining: String = chars[search_start..].iter().collect();

                if let Some(close_offset) = find_closing_delimiter(&remaining, dtype.close()) {
                    let end = search_start + close_offset + 2;
                    expressions.push(ExpressionSpan {
                        start,
                        end,
                        delimiter_type: dtype,
                    });
                    pos = end;
                    continue;
                } else {
                    return Err(NormalizeError::UnclosedDelimiter {
                        delimiter: dtype.open().to_string(),
                        position: start,
                    });
                }
            }
        }
        pos += 1;
    }

    Ok(expressions)
}

/// Find the position of a closing delimiter, respecting nesting and strings.
fn find_closing_delimiter(text: &str, pattern: &str) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();
    let mut pos = 0;
    let mut in_string = false;
    let mut string_char = ' ';
    let mut brace_depth = 0;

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

/// Find which runs are involved in a text span.
fn find_runs_for_span(runs: &[RunInfo], start: usize, end: usize) -> Vec<usize> {
    runs.iter()
        .enumerate()
        .filter(|(_, run)| {
            // Run overlaps with the span
            run.start_offset < end && run.end_offset > start
        })
        .map(|(i, _)| i)
        .collect()
}

/// Merge runs for an expression, returning the modified paragraph XML.
fn merge_runs_for_expression(
    paragraph: &str,
    runs: &[RunInfo],
    run_indices: &[usize],
    expr: &ExpressionSpan,
) -> Result<String, NormalizeError> {
    if run_indices.is_empty() {
        return Ok(paragraph.to_string());
    }

    let first_idx = run_indices[0];
    let first_run = &runs[first_idx];

    // Build the merged text from the expression
    let mut merged_text = String::new();
    for &idx in run_indices {
        let run = &runs[idx];
        let run_start = run.start_offset;
        let run_end = run.end_offset;

        // Calculate which portion of this run is part of the expression
        let take_start = expr.start.max(run_start).saturating_sub(run_start);
        let take_end = expr.end.min(run_end).saturating_sub(run_start);

        if take_start < run.text.len() {
            let end = take_end.min(run.text.len());
            merged_text.push_str(&run.text[take_start..end]);
        }
    }

    let mut result = paragraph.to_string();

    // Clear text from subsequent runs (in reverse order to maintain indices)
    for &idx in run_indices.iter().skip(1).rev() {
        let run = &runs[idx];

        // Calculate what text to keep (outside the expression)
        let run_start = run.start_offset;
        let run_end = run.end_offset;

        let mut remaining = String::new();

        // Text before the expression in this run
        if run_start < expr.start {
            let keep_end = (expr.start - run_start).min(run.text.len());
            remaining.push_str(&run.text[..keep_end]);
        }

        // Text after the expression in this run
        if run_end > expr.end {
            let keep_start = (expr.end - run_start).min(run.text.len());
            if keep_start < run.text.len() {
                remaining.push_str(&run.text[keep_start..]);
            }
        }

        // Replace the text element
        let new_element = create_text_element(&remaining, &run.xml_text_element);
        result.replace_range(run.xml_text_start..run.xml_text_end, &new_element);
    }

    // Update the first run to contain the merged text
    let mut new_first_text = String::new();

    // Text before the expression
    if first_run.start_offset < expr.start {
        let keep_end = expr.start - first_run.start_offset;
        new_first_text.push_str(&first_run.text[..keep_end]);
    }

    // The merged expression text
    new_first_text.push_str(&merged_text);

    // Text after the expression in the first run (this would be unusual)
    // For simplicity, we assume the expression spans to the end or beyond

    let new_first_element = create_text_element(&new_first_text, &first_run.xml_text_element);

    // Recalculate the position after previous replacements
    // This is a simplification; in a production system, we'd track offsets more carefully
    let first_element_pos = result.find(&first_run.xml_text_element);
    if let Some(pos) = first_element_pos {
        result.replace_range(pos..pos + first_run.xml_text_element.len(), &new_first_element);
    }

    Ok(result)
}

/// Create a new text element with the given content.
fn create_text_element(text: &str, original: &str) -> String {
    // Preserve any attributes from the original element
    if original.starts_with("<w:t ") {
        // Has attributes (like xml:space="preserve")
        if let Some(close_bracket) = original.find('>') {
            let attrs = &original[4..close_bracket + 1];
            return format!("<w:t{}{}</w:t>", attrs, xml_escape(text));
        }
    }

    // Simple element without attributes
    if text.is_empty() {
        "<w:t></w:t>".to_string()
    } else if text.starts_with(' ') || text.ends_with(' ') {
        // Preserve spaces
        format!("<w:t xml:space=\"preserve\">{}</w:t>", xml_escape(text))
    } else {
        format!("<w:t>{}</w:t>", xml_escape(text))
    }
}

/// Escape text for use in XML.
fn xml_escape(text: &str) -> String {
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
    fn test_find_closing_delimiter_simple() {
        assert_eq!(find_closing_delimiter("name }}", "}}"), Some(5));
        assert_eq!(find_closing_delimiter("for x in items %}", "%}"), Some(15));
    }

    #[test]
    fn test_find_closing_delimiter_nested_braces() {
        assert_eq!(
            find_closing_delimiter("items | default([]) }}", "}}"),
            Some(20)
        );
    }

    #[test]
    fn test_find_closing_delimiter_string_literal() {
        assert_eq!(
            find_closing_delimiter(r#""hello }}" }}"#, "}}"),
            Some(11)
        );
    }

    #[test]
    fn test_extract_runs() {
        let para = r#"<w:p><w:r><w:t>Hello</w:t></w:r><w:r><w:t> World</w:t></w:r></w:p>"#;
        let runs = extract_runs(para);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].text, "Hello");
        assert_eq!(runs[1].text, " World");
    }

    #[test]
    fn test_find_expressions() {
        let text = "Hello {{ name }}, welcome!";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 1);
        assert_eq!(exprs[0].start, 6);
        assert_eq!(exprs[0].end, 16);
    }

    #[test]
    fn test_find_expressions_multiple() {
        let text = "{{ a }} and {{ b }}";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 2);
    }

    #[test]
    fn test_find_expressions_control() {
        let text = "{% for x in items %}{{ x }}{% endfor %}";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 3);
    }

    #[test]
    fn test_normalize_no_change_needed() {
        let para = r#"<w:p><w:r><w:t>{{ name }}</w:t></w:r></w:p>"#;
        let result = normalize_paragraph(para).unwrap();
        assert_eq!(result, para);
    }

    #[test]
    fn test_xml_escape() {
        assert_eq!(xml_escape("<test>"), "&lt;test&gt;");
        assert_eq!(xml_escape("a & b"), "a &amp; b");
    }
}
