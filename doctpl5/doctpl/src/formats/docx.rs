//! DOCX file format handling.
//!
//! DOCX files are ZIP archives containing XML files. The main content is in:
//! - `word/document.xml` - Main document content
//! - `word/header*.xml` - Headers
//! - `word/footer*.xml` - Footers
//!
//! All other files are preserved unchanged during processing.

use crate::error::{DocTemplateError, Result};
use minijinja::Environment;
use serde::Serialize;
use std::collections::HashSet;
use std::io::{self, Cursor, Read, Seek, Write};
use xmljinja::{Options, TagMergingConfig, TemplateEngine};
use zip::read::ZipArchive;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

/// Files that contain template content and should be processed.
const TEMPLATE_FILES: &[&str] = &["word/document.xml"];

/// File patterns for headers and footers (checked with starts_with/ends_with).
const HEADER_PREFIX: &str = "word/header";
const FOOTER_PREFIX: &str = "word/footer";
const XML_SUFFIX: &str = ".xml";

/// Process a DOCX file with template data.
///
/// # Arguments
///
/// * `docx_data` - The raw bytes of the DOCX file
/// * `data` - The JSON data to render into the template
///
/// # Returns
///
/// The rendered DOCX file as bytes.
pub fn process_docx<S: Serialize>(docx_data: &[u8], data: &S) -> Result<Vec<u8>> {
    let cursor = Cursor::new(docx_data);
    let mut archive = ZipArchive::new(cursor)?;

    // Set up MiniJinja environment with auto-escape for XML
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);

    // Configure for DOCX processing with tag merging
    // Restrict element removal to only paragraphs and table rows (not table cells)
    let removal_targets: HashSet<String> = ["w:p", "w:tr"].iter().map(|s| s.to_string()).collect();

    let options = Options::default()
        .with_tag_merging(TagMergingConfig::word())
        .with_removal_targets(removal_targets);
    let engine = TemplateEngine::with_owned_environment(env, options);

    // Identify which files need processing
    let files_to_process = identify_template_files(&archive);

    // Create output buffer
    let mut output = Vec::with_capacity(docx_data.len());
    {
        let cursor = Cursor::new(&mut output);
        let mut writer = ZipWriter::new(cursor);

        // Process each file in the archive
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let name = file.name().to_string();

            if files_to_process.contains(&name) {
                // Read and process template file
                let mut content = String::new();
                file.read_to_string(&mut content)?;

                let rendered = engine.render(&content, data)?;

                // Write processed content
                let mut options =
                    SimpleFileOptions::default().compression_method(file.compression());
                if let Some(time) = file.last_modified() {
                    options = options.last_modified_time(time);
                }

                writer.start_file(&name, options)?;
                writer.write_all(rendered.as_bytes())?;
            } else {
                // Copy file unchanged
                let mut options =
                    SimpleFileOptions::default().compression_method(file.compression());
                if let Some(time) = file.last_modified() {
                    options = options.last_modified_time(time);
                }

                writer.start_file(&name, options)?;
                io::copy(&mut file, &mut writer)?;
            }
        }

        writer.finish()?;
    }

    Ok(output)
}

/// Identify which files in the DOCX archive should be processed as templates.
fn identify_template_files<R: Read + Seek>(archive: &ZipArchive<R>) -> HashSet<String> {
    let mut files = HashSet::new();

    for name in archive.file_names() {
        // Check if it's a known template file
        if TEMPLATE_FILES.contains(&name) {
            files.insert(name.to_string());
            continue;
        }

        // Check if it's a header or footer
        if (name.starts_with(HEADER_PREFIX) || name.starts_with(FOOTER_PREFIX))
            && name.ends_with(XML_SUFFIX)
        {
            files.insert(name.to_string());
        }
    }

    files
}

/// Validate that the provided bytes represent a valid DOCX file.
pub fn validate_docx(data: &[u8]) -> Result<()> {
    let cursor = Cursor::new(data);
    let archive = ZipArchive::new(cursor)?;

    // Check for required files
    let mut has_document = false;
    let mut has_content_types = false;

    for name in archive.file_names() {
        match name {
            "word/document.xml" => has_document = true,
            "[Content_Types].xml" => has_content_types = true,
            _ => {}
        }
    }

    if !has_document {
        return Err(DocTemplateError::MissingFile(
            "word/document.xml".to_string(),
        ));
    }

    if !has_content_types {
        return Err(DocTemplateError::MissingFile(
            "[Content_Types].xml".to_string(),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn create_minimal_docx(document_content: &str) -> Vec<u8> {
        let mut buffer = Vec::new();
        {
            let cursor = Cursor::new(&mut buffer);
            let mut writer = ZipWriter::new(cursor);

            // [Content_Types].xml
            writer
                .start_file("[Content_Types].xml", SimpleFileOptions::default())
                .unwrap();
            writer
                .write_all(
                    br#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
    <Default Extension="xml" ContentType="application/xml"/>
    <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
    <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#,
                )
                .unwrap();

            // _rels/.rels
            writer
                .start_file("_rels/.rels", SimpleFileOptions::default())
                .unwrap();
            writer
                .write_all(
                    br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
    <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#,
                )
                .unwrap();

            // word/document.xml
            writer
                .start_file("word/document.xml", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(document_content.as_bytes()).unwrap();

            writer.finish().unwrap();
        }
        buffer
    }

    #[test]
    fn test_simple_variable_substitution() {
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:p><w:r><w:t>Hello {{ name }}!</w:t></w:r></w:p>
    </w:body>
</w:document>"#;

        let docx = create_minimal_docx(doc);
        let data = json!({"name": "World"});

        let result = process_docx(&docx, &data).unwrap();

        // Extract and verify document.xml
        let cursor = Cursor::new(&result);
        let mut archive = ZipArchive::new(cursor).unwrap();
        let mut document = archive.by_name("word/document.xml").unwrap();
        let mut content = String::new();
        document.read_to_string(&mut content).unwrap();

        assert!(content.contains("Hello World!"));
    }

    #[test]
    fn test_loop_rendering() {
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:tbl>
            <w:tr><w:tc><w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>{{ item.name }}</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>{% endfor %}</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl>
    </w:body>
</w:document>"#;

        let docx = create_minimal_docx(doc);
        let data = json!({
            "items": [
                {"name": "Apple"},
                {"name": "Banana"}
            ]
        });

        let result = process_docx(&docx, &data).unwrap();

        let cursor = Cursor::new(&result);
        let mut archive = ZipArchive::new(cursor).unwrap();
        let mut document = archive.by_name("word/document.xml").unwrap();
        let mut content = String::new();
        document.read_to_string(&mut content).unwrap();

        assert!(content.contains("Apple"));
        assert!(content.contains("Banana"));
        // Control rows should be removed
        assert!(!content.contains("{% for"));
        assert!(!content.contains("{% endfor"));
    }

    #[test]
    fn test_fragmented_expression_merging() {
        // Simulates Word fragmenting {{ name }} across multiple runs
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:p>
            <w:r><w:t>{{</w:t></w:r>
            <w:r><w:rPr><w:b/></w:rPr><w:t> na</w:t></w:r>
            <w:r><w:t>me }}</w:t></w:r>
        </w:p>
    </w:body>
</w:document>"#;

        let docx = create_minimal_docx(doc);
        let data = json!({"name": "Test"});

        let result = process_docx(&docx, &data).unwrap();

        let cursor = Cursor::new(&result);
        let mut archive = ZipArchive::new(cursor).unwrap();
        let mut document = archive.by_name("word/document.xml").unwrap();
        let mut content = String::new();
        document.read_to_string(&mut content).unwrap();

        assert!(content.contains("Test"));
    }

    #[test]
    fn test_validate_valid_docx() {
        let doc = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#;
        let docx = create_minimal_docx(doc);

        assert!(validate_docx(&docx).is_ok());
    }

    #[test]
    fn test_validate_invalid_docx() {
        let invalid_data = b"not a zip file";
        assert!(validate_docx(invalid_data).is_err());
    }
}
