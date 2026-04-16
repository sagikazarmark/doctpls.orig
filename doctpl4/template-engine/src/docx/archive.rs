//! ZIP archive handling for DOCX files.
//!
//! DOCX files are ZIP archives containing XML files. This module handles
//! extraction and repackaging of these archives.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{Result, TemplateError};

/// Files within a DOCX that may contain template content.
pub const TEMPLATE_FILES: &[&str] = &[
    "word/document.xml",
    "word/header1.xml",
    "word/header2.xml",
    "word/header3.xml",
    "word/footer1.xml",
    "word/footer2.xml",
    "word/footer3.xml",
    "word/comments.xml",
    "word/endnotes.xml",
    "word/footnotes.xml",
];

/// Represents an extracted DOCX archive in memory.
#[derive(Debug, Clone)]
pub struct DocxArchive {
    /// Map of file paths to their contents.
    files: HashMap<String, Vec<u8>>,
    /// Original file order for consistent output.
    file_order: Vec<String>,
}

impl DocxArchive {
    /// Extracts a DOCX file from bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let cursor = Cursor::new(data);
        let mut archive = ZipArchive::new(cursor)?;

        let mut files = HashMap::new();
        let mut file_order = Vec::new();

        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let name = file.name().to_string();

            let mut contents = Vec::new();
            file.read_to_end(&mut contents)?;

            file_order.push(name.clone());
            files.insert(name, contents);
        }

        // Validate that this is a DOCX file
        if !files.contains_key("[Content_Types].xml") {
            return Err(TemplateError::invalid_docx(
                "Missing [Content_Types].xml - not a valid DOCX file",
            ));
        }

        if !files.contains_key("word/document.xml") {
            return Err(TemplateError::invalid_docx(
                "Missing word/document.xml - not a valid DOCX file",
            ));
        }

        Ok(Self { files, file_order })
    }

    /// Reads a DOCX file from disk.
    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        let data = std::fs::read(path)?;
        Self::from_bytes(&data)
    }

    /// Gets the content of a file within the archive.
    pub fn get_file(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(|v| v.as_slice())
    }

    /// Gets the content of a file as a UTF-8 string.
    pub fn get_file_str(&self, path: &str) -> Result<Option<&str>> {
        match self.files.get(path) {
            Some(bytes) => Ok(Some(std::str::from_utf8(bytes)?)),
            None => Ok(None),
        }
    }

    /// Sets the content of a file within the archive.
    pub fn set_file(&mut self, path: &str, content: Vec<u8>) {
        if !self.files.contains_key(path) {
            self.file_order.push(path.to_string());
        }
        self.files.insert(path.to_string(), content);
    }

    /// Sets the content of a file from a string.
    pub fn set_file_str(&mut self, path: &str, content: &str) {
        self.set_file(path, content.as_bytes().to_vec());
    }

    /// Returns an iterator over files that may contain templates.
    pub fn template_files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        TEMPLATE_FILES.iter().filter_map(|&path| {
            self.files
                .get(path)
                .map(|content| (path, content.as_slice()))
        })
    }

    /// Returns all file paths in the archive.
    pub fn file_paths(&self) -> impl Iterator<Item = &str> {
        self.file_order.iter().map(|s| s.as_str())
    }

    /// Checks if a file exists in the archive.
    pub fn contains_file(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }

    /// Writes the archive to bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut buffer = Vec::new();
        {
            let cursor = Cursor::new(&mut buffer);
            let mut writer = ZipWriter::new(cursor);

            for path in &self.file_order {
                if let Some(content) = self.files.get(path) {
                    let options = SimpleFileOptions::default().compression_method(
                        if path.ends_with(".xml") || path.ends_with(".rels") {
                            CompressionMethod::Deflated
                        } else {
                            CompressionMethod::Stored
                        },
                    );

                    writer.start_file(path, options)?;
                    writer.write_all(content)?;
                }
            }

            writer.finish()?;
        }

        Ok(buffer)
    }

    /// Writes the archive to a file.
    pub fn to_file(&self, path: &std::path::Path) -> Result<()> {
        let bytes = self.to_bytes()?;
        std::fs::write(path, bytes)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_template_files_constant() {
        assert!(TEMPLATE_FILES.contains(&"word/document.xml"));
        assert!(TEMPLATE_FILES.contains(&"word/header1.xml"));
        assert!(TEMPLATE_FILES.contains(&"word/footer1.xml"));
    }
}
