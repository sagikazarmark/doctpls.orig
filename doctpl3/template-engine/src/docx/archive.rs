//! DOCX archive handling.
//!
//! DOCX files are ZIP archives containing XML files and other resources.
//! This module handles extraction and repackaging of DOCX archives.

use crate::error::DocxError;
use std::collections::HashMap;
use std::io::{Read, Seek, Write};
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Files within a DOCX that should be processed as templates.
const TEMPLATE_FILES: &[&str] = &[
    "word/document.xml",
    "word/header1.xml",
    "word/header2.xml",
    "word/header3.xml",
    "word/footer1.xml",
    "word/footer2.xml",
    "word/footer3.xml",
];

/// Represents a DOCX archive with its contents.
#[derive(Debug)]
pub struct DocxArchive {
    /// Files that need template processing (XML content files).
    pub template_files: HashMap<String, String>,

    /// Files to copy unchanged (styles, themes, images, etc.).
    pub static_files: HashMap<String, Vec<u8>>,
}

impl DocxArchive {
    /// Create a new empty DocxArchive.
    pub fn new() -> Self {
        Self {
            template_files: HashMap::new(),
            static_files: HashMap::new(),
        }
    }

    /// Extract a DOCX archive from a reader.
    ///
    /// Separates files into:
    /// - `template_files`: XML content files that will be processed
    /// - `static_files`: All other files (styles, themes, images)
    pub fn from_reader<R: Read + Seek>(reader: R) -> Result<Self, DocxError> {
        let mut archive = ZipArchive::new(reader)?;
        let mut docx = DocxArchive::new();

        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let name = file.name().to_string();

            if is_template_file(&name) {
                // Read as UTF-8 string for template processing
                let mut content = String::new();
                file.read_to_string(&mut content)?;
                docx.template_files.insert(name, content);
            } else {
                // Read as raw bytes for preservation
                let mut content = Vec::new();
                file.read_to_end(&mut content)?;
                docx.static_files.insert(name, content);
            }
        }

        // Verify that we have at least document.xml
        if !docx.template_files.contains_key("word/document.xml") {
            return Err(DocxError::MissingFile("word/document.xml".to_string()));
        }

        Ok(docx)
    }

    /// Write the DOCX archive to a writer.
    ///
    /// Combines template files and static files back into a valid DOCX.
    pub fn to_writer<W: Write + Seek>(&self, writer: W) -> Result<(), DocxError> {
        let mut zip = ZipWriter::new(writer);

        let options = FileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o644);

        // Write static files first
        for (name, content) in &self.static_files {
            zip.start_file(name, options)?;
            zip.write_all(content)?;
        }

        // Write template files
        for (name, content) in &self.template_files {
            zip.start_file(name, options)?;
            zip.write_all(content.as_bytes())?;
        }

        zip.finish()?;
        Ok(())
    }

    /// Get a reference to a template file's content.
    pub fn get_template(&self, name: &str) -> Option<&String> {
        self.template_files.get(name)
    }

    /// Get a mutable reference to a template file's content.
    pub fn get_template_mut(&mut self, name: &str) -> Option<&mut String> {
        self.template_files.get_mut(name)
    }

    /// Set the content of a template file.
    pub fn set_template(&mut self, name: &str, content: String) {
        self.template_files.insert(name.to_string(), content);
    }

    /// Get the main document content.
    pub fn document(&self) -> Option<&String> {
        self.template_files.get("word/document.xml")
    }

    /// Get a mutable reference to the main document content.
    pub fn document_mut(&mut self) -> Option<&mut String> {
        self.template_files.get_mut("word/document.xml")
    }

    /// Iterate over all template file names.
    pub fn template_names(&self) -> impl Iterator<Item = &String> {
        self.template_files.keys()
    }
}

impl Default for DocxArchive {
    fn default() -> Self {
        Self::new()
    }
}

/// Check if a file path should be processed as a template.
fn is_template_file(path: &str) -> bool {
    // Check exact matches first
    if TEMPLATE_FILES.contains(&path) {
        return true;
    }

    // Check for additional header/footer files with other numbers
    if path.starts_with("word/header") && path.ends_with(".xml") {
        return true;
    }
    if path.starts_with("word/footer") && path.ends_with(".xml") {
        return true;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_template_file() {
        assert!(is_template_file("word/document.xml"));
        assert!(is_template_file("word/header1.xml"));
        assert!(is_template_file("word/header2.xml"));
        assert!(is_template_file("word/footer1.xml"));
        assert!(is_template_file("word/header10.xml")); // Additional headers

        assert!(!is_template_file("word/styles.xml"));
        assert!(!is_template_file("word/settings.xml"));
        assert!(!is_template_file("[Content_Types].xml"));
        assert!(!is_template_file("word/media/image1.png"));
    }

    #[test]
    fn test_docx_archive_new() {
        let archive = DocxArchive::new();
        assert!(archive.template_files.is_empty());
        assert!(archive.static_files.is_empty());
    }
}
