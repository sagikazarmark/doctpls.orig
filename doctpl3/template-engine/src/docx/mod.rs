//! DOCX processing module.
//!
//! This module handles the extraction, normalization, and repackaging of
//! DOCX (Microsoft Word) documents for template rendering.

pub mod archive;
pub mod normalize;
pub mod table_loop;

pub use archive::DocxArchive;
pub use normalize::{normalize_docx_xml, normalize_paragraph};
pub use table_loop::{detect_table_row_loops, expand_table_row_loops, TableRowLoop};
