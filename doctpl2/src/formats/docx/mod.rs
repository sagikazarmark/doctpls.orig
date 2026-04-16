//! DOCX format processor.

mod normalize;
mod zip_handler;

pub use normalize::normalize_docx_xml;
pub use zip_handler::DocxArchive;

use crate::ast::TemplateAst;
use crate::error::{Result, TemplateError};
use crate::parser::parse;
use crate::renderer::{render, MissingVariableBehavior, RenderContext};
use crate::value::Value;
use regex::Regex;

/// DOCX template processor
pub struct DocxProcessor {
    pub missing_behavior: MissingVariableBehavior,
}

impl Default for DocxProcessor {
    fn default() -> Self {
        Self {
            missing_behavior: MissingVariableBehavior::Strict,
        }
    }
}

impl DocxProcessor {
    /// Create a new DOCX processor
    pub fn new() -> Self {
        Self::default()
    }

    /// Compile a DOCX template from bytes
    pub fn compile(&self, bytes: &[u8]) -> Result<CompiledDocx> {
        let archive = DocxArchive::from_bytes(bytes)?;
        let mut compiled_parts = Vec::new();

        // Process each content file
        for file_name in archive.content_files() {
            let content = archive.read_file(&file_name)?;
            let content_str = String::from_utf8(content).map_err(|e| {
                TemplateError::XmlParseError {
                    file: file_name.clone(),
                    message: e.to_string(),
                }
            })?;

            // Normalize XML to fix fragmented template expressions
            let normalized = normalize_docx_xml(&content_str)?;

            // Parse the template
            let ast = parse(&normalized)?;

            compiled_parts.push(CompiledPart {
                file_name,
                ast,
            });
        }

        Ok(CompiledDocx {
            archive,
            parts: compiled_parts,
        })
    }

    /// Render a compiled DOCX template with data
    pub fn render(&self, compiled: &CompiledDocx, data: Value) -> Result<Vec<u8>> {
        let mut archive = compiled.archive.clone();

        // Render each part
        for part in &compiled.parts {
            let mut context = RenderContext::new(data.clone());
            context.auto_escape = false; // DOCX content is XML, we handle escaping differently
            context.missing_behavior = self.missing_behavior;

            let rendered = render(&part.ast, &mut context)?;

            // Post-process to remove empty table rows (from consumed control flow tags)
            let cleaned = remove_empty_table_rows(&rendered);

            archive.write_file(&part.file_name, cleaned.into_bytes())?;
        }

        archive.to_bytes()
    }

    /// Compile and render in one step
    pub fn render_bytes(&self, template_bytes: &[u8], data: Value) -> Result<Vec<u8>> {
        let compiled = self.compile(template_bytes)?;
        self.render(&compiled, data)
    }
}

/// A compiled DOCX template
pub struct CompiledDocx {
    archive: DocxArchive,
    parts: Vec<CompiledPart>,
}

/// A compiled part of a DOCX template
struct CompiledPart {
    file_name: String,
    ast: TemplateAst,
}

/// Remove table rows that contain only empty or whitespace text.
/// This cleans up rows left behind after control flow tags are processed.
fn remove_empty_table_rows(xml: &str) -> String {
    // Match table rows that have no meaningful text content
    // A row is empty if all its <w:t> elements contain only whitespace
    // Using (?s) for DOTALL mode to match across newlines
    let row_re = Regex::new(r"(?s)<w:tr\b[^>]*>.*?</w:tr>").unwrap();

    row_re
        .replace_all(xml, |caps: &regex::Captures| {
            let row = &caps[0];

            // Extract all text content from <w:t> elements
            let text_re = Regex::new(r"<w:t[^>]*>([^<]*)</w:t>").unwrap();
            let has_content = text_re.captures_iter(row).any(|c| {
                let text = c.get(1).map_or("", |m| m.as_str());
                !text.trim().is_empty()
            });

            if has_content {
                row.to_string()
            } else {
                // Remove empty rows
                String::new()
            }
        })
        .to_string()
}

/// Remove paragraphs that contain only empty or whitespace text.
/// This cleans up paragraphs left behind after control flow tags are processed.
#[allow(dead_code)]
fn remove_empty_paragraphs(xml: &str) -> String {
    // Match paragraphs that have no meaningful text content
    // Using (?s) for DOTALL mode to match across newlines
    let para_re = Regex::new(r"(?s)<w:p\b[^>]*>.*?</w:p>").unwrap();

    para_re
        .replace_all(xml, |caps: &regex::Captures| {
            let para = &caps[0];

            // Extract all text content from <w:t> elements
            let text_re = Regex::new(r"<w:t[^>]*>([^<]*)</w:t>").unwrap();
            let has_content = text_re.captures_iter(para).any(|c| {
                let text = c.get(1).map_or("", |m| m.as_str());
                !text.trim().is_empty()
            });

            if has_content {
                para.to_string()
            } else {
                // Keep empty paragraphs for now (they might be intentional spacing)
                // Only remove if they have the control flow marker background
                if para.contains("FFFFC0") {
                    String::new()
                } else {
                    para.to_string()
                }
            }
        })
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Tests would require actual DOCX files
    // Basic structure tests can be done without actual files

    #[test]
    fn test_processor_creation() {
        let processor = DocxProcessor::new();
        assert_eq!(processor.missing_behavior, MissingVariableBehavior::Strict);
    }
}
