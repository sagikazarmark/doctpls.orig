//! ZIP archive handling for DOCX files.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use zip::read::ZipArchive;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::error::{Result, TemplateError};

/// DOCX archive handler
#[derive(Clone)]
pub struct DocxArchive {
    /// All files in the archive
    files: HashMap<String, Vec<u8>>,
    /// Original file order (for consistent output)
    file_order: Vec<String>,
}

impl DocxArchive {
    /// Create a DocxArchive from bytes
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let cursor = Cursor::new(bytes);
        let mut archive = ZipArchive::new(cursor).map_err(|e| TemplateError::CorruptedZip {
            message: e.to_string(),
        })?;

        let mut files = HashMap::new();
        let mut file_order = Vec::new();

        for i in 0..archive.len() {
            let mut file = archive.by_index(i).map_err(|e| TemplateError::CorruptedZip {
                message: e.to_string(),
            })?;

            let name = file.name().to_string();
            file_order.push(name.clone());

            if !file.is_dir() {
                let mut contents = Vec::new();
                file.read_to_end(&mut contents).map_err(|e| TemplateError::CorruptedZip {
                    message: e.to_string(),
                })?;
                files.insert(name, contents);
            }
        }

        // Validate that this is a valid DOCX
        if !files.contains_key("[Content_Types].xml") {
            return Err(TemplateError::InvalidDocx {
                message: "missing [Content_Types].xml".to_string(),
            });
        }

        if !files.contains_key("word/document.xml") {
            return Err(TemplateError::InvalidDocx {
                message: "missing word/document.xml".to_string(),
            });
        }

        Ok(Self { files, file_order })
    }

    /// Get list of content files that need template processing
    pub fn content_files(&self) -> Vec<String> {
        let mut result = Vec::new();

        // Main document
        if self.files.contains_key("word/document.xml") {
            result.push("word/document.xml".to_string());
        }

        // Headers
        for i in 1..=10 {
            let name = format!("word/header{}.xml", i);
            if self.files.contains_key(&name) {
                result.push(name);
            }
        }

        // Footers
        for i in 1..=10 {
            let name = format!("word/footer{}.xml", i);
            if self.files.contains_key(&name) {
                result.push(name);
            }
        }

        result
    }

    /// Read a file from the archive
    pub fn read_file(&self, name: &str) -> Result<Vec<u8>> {
        self.files
            .get(name)
            .cloned()
            .ok_or_else(|| TemplateError::InvalidDocx {
                message: format!("file not found: {}", name),
            })
    }

    /// Write a file to the archive
    pub fn write_file(&mut self, name: &str, contents: Vec<u8>) -> Result<()> {
        self.files.insert(name.to_string(), contents);
        Ok(())
    }

    /// Convert archive back to bytes
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut buffer = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(&mut buffer);
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        // Write files in original order
        for name in &self.file_order {
            if let Some(contents) = self.files.get(name) {
                writer.start_file(name, options).map_err(|e| TemplateError::CorruptedZip {
                    message: e.to_string(),
                })?;
                writer.write_all(contents).map_err(|e| TemplateError::CorruptedZip {
                    message: e.to_string(),
                })?;
            }
        }

        // Write any new files that weren't in the original
        for (name, contents) in &self.files {
            if !self.file_order.contains(name) {
                writer.start_file(name, options).map_err(|e| TemplateError::CorruptedZip {
                    message: e.to_string(),
                })?;
                writer.write_all(contents).map_err(|e| TemplateError::CorruptedZip {
                    message: e.to_string(),
                })?;
            }
        }

        writer.finish().map_err(|e| TemplateError::CorruptedZip {
            message: e.to_string(),
        })?;

        Ok(buffer.into_inner())
    }
}

#[cfg(test)]
mod tests {
    // Integration tests with actual DOCX files would go here
    // For unit tests, we can test the structure

    #[test]
    fn test_content_files_detection() {
        // This would require a mock or actual DOCX file
    }
}
