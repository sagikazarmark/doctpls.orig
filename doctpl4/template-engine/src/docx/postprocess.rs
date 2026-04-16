//! Post-processing for rendered DOCX XML content.
//!
//! This module handles:
//! 1. Removing elements marked with `_remove="true"`
//! 2. Cleaning up empty structures (optional)

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, Writer};
use std::io::Cursor;

use crate::error::Result;

/// Marker attribute for elements that should be removed.
const REMOVE_ATTR: &[u8] = b"_remove";

/// Post-processes rendered XML: removes marked elements and optionally cleans up.
pub fn postprocess(xml: &str, cleanup_empty: bool) -> Result<String> {
    // First pass: remove marked elements
    let cleaned = remove_marked_elements(xml)?;

    // Optional second pass: clean up empty structures
    if cleanup_empty {
        cleanup_empty_structures(&cleaned)
    } else {
        Ok(cleaned)
    }
}

/// Removes all elements with `_remove="true"` attribute.
fn remove_marked_elements(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    let mut writer = Writer::new(Cursor::new(Vec::new()));

    let mut skip_depth: Option<usize> = None;
    let mut current_depth = 0;

    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                current_depth += 1;

                if skip_depth.is_some() {
                    // Already skipping, continue
                    continue;
                }

                // Check for _remove attribute
                let should_remove = e
                    .attributes()
                    .flatten()
                    .any(|attr| attr.key.as_ref() == REMOVE_ATTR && attr.value.as_ref() == b"true");

                if should_remove {
                    skip_depth = Some(current_depth);
                } else {
                    // Write without the _remove attribute (if it exists but isn't "true")
                    let clean = remove_internal_attrs(&e);
                    writer.write_event(Event::Start(clean))?;
                }
            }
            Ok(Event::End(e)) => {
                if let Some(skip_at) = skip_depth {
                    if current_depth == skip_at {
                        skip_depth = None;
                    }
                } else {
                    writer.write_event(Event::End(e))?;
                }
                current_depth = current_depth.saturating_sub(1);
            }
            Ok(Event::Empty(e)) => {
                if skip_depth.is_none() {
                    // Check for _remove attribute
                    let should_remove = e.attributes().flatten().any(|attr| {
                        attr.key.as_ref() == REMOVE_ATTR && attr.value.as_ref() == b"true"
                    });

                    if !should_remove {
                        let clean = remove_internal_attrs_empty(&e);
                        writer.write_event(Event::Empty(clean))?;
                    }
                }
            }
            Ok(event) => {
                if skip_depth.is_none() {
                    writer.write_event(event)?;
                }
            }
            Err(e) => return Err(e.into()),
        }
    }

    let result = writer.into_inner().into_inner();
    Ok(String::from_utf8(result)?)
}

/// Removes internal attributes (like `_remove`) from a start tag.
fn remove_internal_attrs(e: &BytesStart) -> BytesStart<'static> {
    let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
    let mut new_start = BytesStart::new(name);

    for attr in e.attributes().flatten() {
        if !attr.key.as_ref().starts_with(b"_") {
            let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
            let val = String::from_utf8_lossy(&attr.value).to_string();
            new_start.push_attribute((key.as_str(), val.as_str()));
        }
    }

    new_start
}

/// Removes internal attributes from an empty tag.
fn remove_internal_attrs_empty(e: &BytesStart) -> BytesStart<'static> {
    remove_internal_attrs(e)
}

/// Cleans up empty structures after removal.
fn cleanup_empty_structures(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    let mut events: Vec<Event<'static>> = Vec::new();

    // Collect all events
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(event) => events.push(event.into_owned()),
            Err(e) => return Err(e.into()),
        }
    }

    // Remove empty tables (tables with no rows)
    let events = remove_empty_tables(events)?;

    // Remove consecutive empty paragraphs (keep at most one)
    let events = collapse_empty_paragraphs(events)?;

    // Write out
    let mut writer = Writer::new(Cursor::new(Vec::new()));
    for event in events {
        writer.write_event(event)?;
    }

    let result = writer.into_inner().into_inner();
    Ok(String::from_utf8(result)?)
}

/// Removes tables that have no row children.
fn remove_empty_tables(events: Vec<Event<'static>>) -> Result<Vec<Event<'static>>> {
    let mut result = Vec::new();
    let mut i = 0;

    while i < events.len() {
        match &events[i] {
            Event::Start(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if name == "w:tbl" {
                    // Look ahead to see if this table has any rows
                    let (end_idx, has_rows) = check_table_has_rows(&events, i);

                    if has_rows {
                        // Keep the table
                        while i <= end_idx {
                            result.push(events[i].clone());
                            i += 1;
                        }
                    } else {
                        // Skip the entire table
                        i = end_idx + 1;
                    }
                } else {
                    result.push(events[i].clone());
                    i += 1;
                }
            }
            _ => {
                result.push(events[i].clone());
                i += 1;
            }
        }
    }

    Ok(result)
}

/// Checks if a table (starting at index) has any row children.
fn check_table_has_rows(events: &[Event<'static>], start_idx: usize) -> (usize, bool) {
    let mut depth = 0;
    let mut has_rows = false;

    for (i, event) in events.iter().enumerate().skip(start_idx) {
        match event {
            Event::Start(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                depth += 1;
                if name == "w:tr" && depth == 2 {
                    // Direct child row
                    has_rows = true;
                }
            }
            Event::End(e) => {
                depth -= 1;
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if name == "w:tbl" && depth == 0 {
                    return (i, has_rows);
                }
            }
            _ => {}
        }
    }

    (events.len() - 1, has_rows)
}

/// Collapses consecutive empty paragraphs, keeping at most one.
fn collapse_empty_paragraphs(events: Vec<Event<'static>>) -> Result<Vec<Event<'static>>> {
    let mut result = Vec::new();
    let mut i = 0;
    let mut last_was_empty_para = false;

    while i < events.len() {
        match &events[i] {
            Event::Start(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if name == "w:p" {
                    // Check if this paragraph is empty
                    let (end_idx, is_empty) = check_paragraph_empty(&events, i);

                    if is_empty && last_was_empty_para {
                        // Skip this empty paragraph
                        i = end_idx + 1;
                    } else {
                        // Keep the paragraph
                        while i <= end_idx {
                            result.push(events[i].clone());
                            i += 1;
                        }
                        last_was_empty_para = is_empty;
                    }
                } else {
                    last_was_empty_para = false;
                    result.push(events[i].clone());
                    i += 1;
                }
            }
            _ => {
                result.push(events[i].clone());
                i += 1;
            }
        }
    }

    Ok(result)
}

/// Checks if a paragraph has no text content.
fn check_paragraph_empty(events: &[Event<'static>], start_idx: usize) -> (usize, bool) {
    let mut depth = 0;
    let mut has_text = false;

    for (i, event) in events.iter().enumerate().skip(start_idx) {
        match event {
            Event::Start(_) => {
                depth += 1;
            }
            Event::End(e) => {
                depth -= 1;
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if name == "w:p" && depth == 0 {
                    return (i, !has_text);
                }
            }
            Event::Text(t) => {
                let text = String::from_utf8_lossy(t.as_ref());
                if !text.trim().is_empty() {
                    has_text = true;
                }
            }
            _ => {}
        }
    }

    (events.len() - 1, !has_text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_removes_marked_element() {
        let xml = r#"<?xml version="1.0"?><root><w:p _remove="true">remove me</w:p><w:p>keep me</w:p></root>"#;
        let result = postprocess(xml, false).unwrap();
        assert!(!result.contains("remove me"));
        assert!(result.contains("keep me"));
    }

    #[test]
    fn test_removes_marked_row() {
        let xml = r#"<?xml version="1.0"?><w:tbl><w:tr _remove="true"><w:tc>remove</w:tc></w:tr><w:tr><w:tc>keep</w:tc></w:tr></w:tbl>"#;
        let result = postprocess(xml, false).unwrap();
        assert!(!result.contains("remove"));
        assert!(result.contains("keep"));
    }

    #[test]
    fn test_removes_internal_attributes() {
        let xml = r#"<?xml version="1.0"?><w:p _internal="data">keep</w:p>"#;
        let result = postprocess(xml, false).unwrap();
        assert!(!result.contains("_internal"));
        assert!(result.contains("keep"));
    }

    #[test]
    fn test_cleanup_empty_table() {
        let xml = r#"<?xml version="1.0"?><root><w:tbl><w:tblPr/></w:tbl><w:p>after</w:p></root>"#;
        let result = postprocess(xml, true).unwrap();
        assert!(!result.contains("w:tbl"));
        assert!(result.contains("after"));
    }
}
