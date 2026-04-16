//! DOCX format processor with XML normalization

use std::io::{Cursor, Read, Write};

use serde_json::Value as JsonValue;
use zip::read::ZipArchive;
use zip::write::FileOptions;
use zip::ZipWriter;

use crate::engine::EngineConfig;
use crate::error::TemplateError;
use crate::parser::Parser;
use crate::renderer::{RenderContext, RenderFormat, Renderer};
use crate::value::Value;

/// DOCX processor
pub struct DocxProcessor;

impl DocxProcessor {
    pub fn new() -> Self {
        Self
    }

    /// Extract template content from DOCX bytes
    pub fn extract(&self, bytes: &[u8]) -> Result<(String, DocxMetadata), TemplateError> {
        let cursor = Cursor::new(bytes);
        let mut archive = ZipArchive::new(cursor).map_err(|e| TemplateError::CorruptedZip {
            message: e.to_string(),
        })?;

        // Read document.xml
        let document_xml = self.read_file(&mut archive, "word/document.xml")?;

        // Normalize XML to handle fragmented template expressions
        let normalized = self.normalize_xml(&document_xml)?;

        // Check for headers and footers (must be done separately due to borrow checker)
        let has_headers = archive.by_name("word/header1.xml").is_ok();
        let has_footers = archive.by_name("word/footer1.xml").is_ok();

        let metadata = DocxMetadata {
            has_headers,
            has_footers,
        };

        Ok((normalized, metadata))
    }

    /// Render DOCX template with data
    pub fn render(
        &self,
        bytes: &[u8],
        data: &JsonValue,
        config: &EngineConfig,
    ) -> Result<Vec<u8>, TemplateError> {
        let cursor = Cursor::new(bytes);
        let mut archive = ZipArchive::new(cursor).map_err(|e| TemplateError::CorruptedZip {
            message: e.to_string(),
        })?;

        let mut output = Vec::new();
        let mut writer = ZipWriter::new(Cursor::new(&mut output));

        let value = Value::from(data.clone());

        // Process each file in the archive
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).map_err(|e| TemplateError::CorruptedZip {
                message: e.to_string(),
            })?;

            let name = file.name().to_string();
            let options = FileOptions::<()>::default()
                .compression_method(file.compression());

            if self.should_process_file(&name) {
                // Read and process XML content
                let mut content = String::new();
                file.read_to_string(&mut content)
                    .map_err(|e| TemplateError::XmlParseError {
                        file: name.clone(),
                        message: e.to_string(),
                    })?;

                // Normalize and render
                let normalized = self.normalize_xml(&content)?;
                let rendered = self.render_xml(&normalized, &value, config)?;

                writer.start_file(&name, options).map_err(|e| {
                    TemplateError::IoError {
                        operation: "write".to_string(),
                        path: name.clone().into(),
                        message: e.to_string(),
                    }
                })?;
                writer.write_all(rendered.as_bytes()).map_err(|e| {
                    TemplateError::IoError {
                        operation: "write".to_string(),
                        path: name.clone().into(),
                        message: e.to_string(),
                    }
                })?;
            } else {
                // Copy file unchanged
                let mut content = Vec::new();
                file.read_to_end(&mut content)
                    .map_err(|e| TemplateError::IoError {
                        operation: "read".to_string(),
                        path: name.clone().into(),
                        message: e.to_string(),
                    })?;

                writer.start_file(&name, options).map_err(|e| {
                    TemplateError::IoError {
                        operation: "write".to_string(),
                        path: name.clone().into(),
                        message: e.to_string(),
                    }
                })?;
                writer.write_all(&content).map_err(|e| {
                    TemplateError::IoError {
                        operation: "write".to_string(),
                        path: name.clone().into(),
                        message: e.to_string(),
                    }
                })?;
            }
        }

        writer.finish().map_err(|e| TemplateError::IoError {
            operation: "finish".to_string(),
            path: "output.docx".into(),
            message: e.to_string(),
        })?;

        Ok(output)
    }

    fn read_file<R: Read + std::io::Seek>(
        &self,
        archive: &mut ZipArchive<R>,
        name: &str,
    ) -> Result<String, TemplateError> {
        let mut file = archive.by_name(name).map_err(|e| TemplateError::InvalidDocx {
            message: format!("Missing {}: {}", name, e),
        })?;

        let mut content = String::new();
        file.read_to_string(&mut content)
            .map_err(|e| TemplateError::XmlParseError {
                file: name.to_string(),
                message: e.to_string(),
            })?;

        Ok(content)
    }

    fn should_process_file(&self, name: &str) -> bool {
        // Process XML files that may contain template content
        name == "word/document.xml"
            || name.starts_with("word/header")
            || name.starts_with("word/footer")
    }

    /// Normalize XML to merge fragmented template expressions
    pub fn normalize_xml(&self, xml: &str) -> Result<String, TemplateError> {
        // Find and merge fragmented template expressions across <w:t> elements
        let mut result = xml.to_string();

        // Process each paragraph
        result = self.normalize_paragraphs(&result)?;

        Ok(result)
    }

    fn normalize_paragraphs(&self, xml: &str) -> Result<String, TemplateError> {
        let mut result = String::new();
        let mut pos = 0;

        while pos < xml.len() {
            // Find next paragraph
            if let Some(p_start) = xml[pos..].find("<w:p") {
                let p_start = pos + p_start;

                // Copy content before paragraph
                result.push_str(&xml[pos..p_start]);

                // Find end of paragraph
                if let Some(p_end) = find_matching_tag(&xml[p_start..], "w:p") {
                    let p_end = p_start + p_end;
                    let paragraph = &xml[p_start..p_end];

                    // Normalize this paragraph
                    let normalized = self.normalize_paragraph(paragraph)?;
                    result.push_str(&normalized);

                    pos = p_end;
                } else {
                    // No matching end tag, copy as-is
                    result.push_str(&xml[p_start..]);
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

    fn normalize_paragraph(&self, paragraph: &str) -> Result<String, TemplateError> {
        // Extract all text content from runs
        let texts = self.extract_run_texts(paragraph);

        // Check if there are any fragmented expressions
        let full_text: String = texts.iter().map(|t| t.text.as_str()).collect();

        if !self.has_fragmented_expressions(&full_text, &texts) {
            return Ok(paragraph.to_string());
        }

        // Rebuild paragraph with merged runs
        self.rebuild_paragraph(paragraph, &texts)
    }

    fn extract_run_texts(&self, paragraph: &str) -> Vec<RunText> {
        let mut runs = Vec::new();
        let mut pos = 0;
        let mut char_offset = 0;

        while pos < paragraph.len() {
            // Find next run
            if let Some(r_start) = paragraph[pos..].find("<w:r") {
                let r_start = pos + r_start;

                if let Some(r_end) = find_matching_tag(&paragraph[r_start..], "w:r") {
                    let r_end = r_start + r_end;
                    let run = &paragraph[r_start..r_end];

                    // Extract text from this run
                    let text = self.extract_text_from_run(run);
                    let text_len = text.chars().count();

                    runs.push(RunText {
                        text,
                        char_offset,
                        run_start: r_start,
                        run_end: r_end,
                        run_content: run.to_string(),
                    });

                    char_offset += text_len;
                    pos = r_end;
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        runs
    }

    fn extract_text_from_run(&self, run: &str) -> String {
        let mut text = String::new();
        let mut pos = 0;

        while pos < run.len() {
            // Find <w:t> or <w:t ...>
            if let Some(t_start) = run[pos..].find("<w:t") {
                let t_start = pos + t_start;

                // Find end of opening tag
                if let Some(tag_end) = run[t_start..].find('>') {
                    let content_start = t_start + tag_end + 1;

                    // Find closing </w:t>
                    if let Some(t_end) = run[content_start..].find("</w:t>") {
                        let t_end = content_start + t_end;
                        text.push_str(&run[content_start..t_end]);
                        pos = t_end + 6; // Skip </w:t>
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        text
    }

    fn has_fragmented_expressions(&self, full_text: &str, runs: &[RunText]) -> bool {
        // Check if any template expression spans multiple runs
        let expressions = self.find_expressions(full_text);

        for expr in expressions {
            // Find which runs this expression spans
            let start_run = runs
                .iter()
                .position(|r| expr.start >= r.char_offset && expr.start < r.char_offset + r.text.chars().count());
            let end_run = runs.iter().position(|r| {
                expr.end > r.char_offset && expr.end <= r.char_offset + r.text.chars().count()
            });

            if let (Some(s), Some(e)) = (start_run, end_run) {
                if s != e {
                    return true;
                }
            }
        }

        false
    }

    fn find_expressions(&self, text: &str) -> Vec<ExpressionSpan> {
        let mut expressions = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;

        while i < chars.len() {
            if chars[i] == '{' && i + 1 < chars.len() {
                let next = chars[i + 1];
                let (close_delim, _delim_len) = match next {
                    '{' => ("}}", 2),
                    '%' => ("%}", 2),
                    '#' => ("#}", 2),
                    _ => {
                        i += 1;
                        continue;
                    }
                };

                if let Some(end) = self.find_closing(&text[i..], close_delim) {
                    expressions.push(ExpressionSpan {
                        start: i,
                        end: i + end,
                    });
                    i += end;
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
        }

        expressions
    }

    fn find_closing(&self, text: &str, close: &str) -> Option<usize> {
        let chars: Vec<char> = text.chars().collect();
        let mut i = 2; // Skip opening delimiter
        let mut in_string = false;
        let mut string_char = '"';

        while i < chars.len() {
            let c = chars[i];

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

            if text[i..].starts_with(close) {
                return Some(i + close.len());
            }

            i += 1;
        }

        None
    }

    fn rebuild_paragraph(
        &self,
        paragraph: &str,
        runs: &[RunText],
    ) -> Result<String, TemplateError> {
        if runs.is_empty() {
            return Ok(paragraph.to_string());
        }

        // Concatenate all text and create a single run
        let full_text: String = runs.iter().map(|r| r.text.as_str()).collect();

        // Find paragraph content boundaries
        let _content_start = paragraph.find(">").map(|p| p + 1).unwrap_or(0);

        // Keep paragraph properties (<w:pPr>) if present
        let p_pr = if let Some(pr_start) = paragraph.find("<w:pPr") {
            if let Some(pr_end) = find_matching_tag(&paragraph[pr_start..], "w:pPr") {
                Some(&paragraph[pr_start..pr_start + pr_end])
            } else {
                None
            }
        } else {
            None
        };

        // Build new paragraph
        let mut result = String::new();

        // Opening tag
        if let Some(tag_end) = paragraph.find('>') {
            result.push_str(&paragraph[..=tag_end]);
        } else {
            return Ok(paragraph.to_string());
        }

        // Paragraph properties
        if let Some(pr) = p_pr {
            result.push_str(pr);
        }

        // Single merged run with full text
        result.push_str("<w:r><w:t");
        if full_text.starts_with(' ') || full_text.ends_with(' ') || full_text.contains("  ") {
            result.push_str(" xml:space=\"preserve\"");
        }
        result.push('>');
        result.push_str(&escape_xml_text(&full_text));
        result.push_str("</w:t></w:r>");

        // Closing tag
        result.push_str("</w:p>");

        Ok(result)
    }

    fn render_xml(
        &self,
        xml: &str,
        data: &Value,
        config: &EngineConfig,
    ) -> Result<String, TemplateError> {
        let mut parser = Parser::new(xml);
        let ast = parser.parse()?;

        let mut ctx = RenderContext::new(data.clone())
            .with_missing_behavior(config.missing_variable_behavior)
            .with_auto_escape(false) // DOCX has its own XML escaping
            .with_format(RenderFormat::Docx);

        let renderer = Renderer::new();
        renderer.render(&ast, &mut ctx)
    }
}

impl Default for DocxProcessor {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
struct RunText {
    text: String,
    char_offset: usize,
    run_start: usize,
    run_end: usize,
    run_content: String,
}

#[derive(Debug)]
struct ExpressionSpan {
    start: usize,
    end: usize,
}

/// Metadata about DOCX structure
pub struct DocxMetadata {
    pub has_headers: bool,
    pub has_footers: bool,
}

/// Find the end position of a matching closing tag
fn find_matching_tag(xml: &str, tag_name: &str) -> Option<usize> {
    let open_tag = format!("<{}", tag_name);
    let close_tag = format!("</{}>", tag_name);

    let mut depth = 0;
    let mut pos = 0;

    while pos < xml.len() {
        if xml[pos..].starts_with(&open_tag) {
            // Check if self-closing
            if let Some(tag_end) = xml[pos..].find('>') {
                if xml[pos..pos + tag_end].ends_with('/') {
                    pos += tag_end + 1;
                    continue;
                }
            }
            depth += 1;
            pos += open_tag.len();
        } else if xml[pos..].starts_with(&close_tag) {
            depth -= 1;
            if depth == 0 {
                return Some(pos + close_tag.len());
            }
            pos += close_tag.len();
        } else {
            pos += 1;
        }
    }

    None
}

/// Escape text for XML content
fn escape_xml_text(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '&' => result.push_str("&amp;"),
            _ => result.push(c),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_text_from_run() {
        let processor = DocxProcessor::new();
        let run = r#"<w:r><w:t>Hello</w:t></w:r>"#;
        let text = processor.extract_text_from_run(run);
        assert_eq!(text, "Hello");
    }

    #[test]
    fn test_extract_text_with_space() {
        let processor = DocxProcessor::new();
        let run = r#"<w:r><w:t xml:space="preserve"> World</w:t></w:r>"#;
        let text = processor.extract_text_from_run(run);
        assert_eq!(text, " World");
    }

    #[test]
    fn test_find_expressions() {
        let processor = DocxProcessor::new();
        let exprs = processor.find_expressions("Hello {{ name }}!");
        assert_eq!(exprs.len(), 1);
        assert_eq!(exprs[0].start, 6);
        assert_eq!(exprs[0].end, 16); // Exclusive end: "{{ name }}" is indices 6-15
    }

    #[test]
    fn test_find_matching_tag() {
        let xml = r#"<w:p><w:r><w:t>Hello</w:t></w:r></w:p>"#;
        let end = find_matching_tag(xml, "w:p");
        assert_eq!(end, Some(xml.len()));
    }

    #[test]
    fn test_escape_xml_text() {
        assert_eq!(escape_xml_text("<>&"), "&lt;&gt;&amp;");
        assert_eq!(escape_xml_text("hello"), "hello");
    }

    #[test]
    fn test_normalize_simple() {
        let processor = DocxProcessor::new();
        let xml = r#"<w:p><w:r><w:t>{{ name }}</w:t></w:r></w:p>"#;
        let result = processor.normalize_xml(xml).unwrap();
        assert!(result.contains("{{ name }}"));
    }
}
