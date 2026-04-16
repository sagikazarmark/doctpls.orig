//! Format-specific template processing.

pub mod docx;
pub mod html;
pub mod xml;

pub use docx::{process_docx, validate_docx};
pub use html::{process_html, process_html_raw};
pub use xml::{process_xml, process_xml_with_options};
