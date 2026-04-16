//! Pre-processing for DOCX XML content.
//!
//! This module handles:
//! 1. Normalizing fragmented template expressions
//! 2. Marking control-only elements for removal

use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesStart, BytesText, Event};
use quick_xml::name::QName;
use quick_xml::{Reader, Writer};
use std::borrow::Cow;
use std::io::Cursor;

use super::normalize::{
    calculate_merge_instructions, contains_template_markers, find_expressions, is_control_only,
    TextRun,
};
use crate::error::Result;

/// Marker attribute for elements that should be removed.
const REMOVE_ATTR: &str = "_remove";
const REMOVE_VALUE: &str = "true";

/// Pre-processes XML content: normalizes expressions and marks control-only elements.
pub fn preprocess(xml: &str) -> Result<String> {
    // First pass: normalize fragmented expressions
    let normalized = normalize_xml(xml)?;

    // Second pass: mark control-only elements
    let marked = mark_control_elements(&normalized)?;

    Ok(marked)
}

/// Normalizes fragmented template expressions in XML.
fn normalize_xml(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    let mut writer = Writer::new(Cursor::new(Vec::new()));

    let mut in_paragraph = false;
    let mut paragraph_buffer: Vec<Event<'static>> = Vec::new();
    let mut depth: usize = 0;
    let mut para_depth: usize = 0;

    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();

                if name == "w:p" {
                    in_paragraph = true;
                    para_depth = depth;
                    paragraph_buffer.push(Event::Start(e.into_owned()));
                    depth += 1;
                    continue;
                }

                if in_paragraph {
                    paragraph_buffer.push(Event::Start(e.into_owned()));
                    depth += 1;
                } else {
                    writer.write_event(Event::Start(e))?;
                    depth += 1;
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                depth = depth.saturating_sub(1);

                if in_paragraph {
                    paragraph_buffer.push(Event::End(e.into_owned()));

                    if name == "w:p" && depth == para_depth {
                        // Process the collected paragraph
                        let processed = process_paragraph(&paragraph_buffer)?;
                        for event in processed {
                            writer.write_event(event)?;
                        }
                        paragraph_buffer.clear();
                        in_paragraph = false;
                    }
                } else {
                    writer.write_event(Event::End(e))?;
                }
            }
            Ok(Event::Empty(e)) => {
                if in_paragraph {
                    paragraph_buffer.push(Event::Empty(e.into_owned()));
                } else {
                    writer.write_event(Event::Empty(e))?;
                }
            }
            Ok(Event::Text(e)) => {
                if in_paragraph {
                    paragraph_buffer.push(Event::Text(BytesText::from_escaped(
                        String::from_utf8_lossy(&e).to_string(),
                    )));
                } else {
                    writer.write_event(Event::Text(e))?;
                }
            }
            Ok(Event::CData(e)) => {
                if in_paragraph {
                    paragraph_buffer.push(Event::CData(e.into_owned()));
                } else {
                    writer.write_event(Event::CData(e))?;
                }
            }
            Ok(Event::Comment(e)) => {
                if in_paragraph {
                    paragraph_buffer.push(Event::Comment(e.into_owned()));
                } else {
                    writer.write_event(Event::Comment(e))?;
                }
            }
            Ok(Event::Decl(e)) => {
                writer.write_event(Event::Decl(e))?;
            }
            Ok(Event::PI(e)) => {
                if in_paragraph {
                    paragraph_buffer.push(Event::PI(e.into_owned()));
                } else {
                    writer.write_event(Event::PI(e))?;
                }
            }
            Ok(Event::DocType(e)) => {
                writer.write_event(Event::DocType(e))?;
            }
            Err(e) => return Err(e.into()),
        }
    }

    let result = writer.into_inner().into_inner();
    Ok(String::from_utf8(result)?)
}

/// Processes a paragraph's events to normalize fragmented expressions.
fn process_paragraph(events: &[Event<'static>]) -> Result<Vec<Event<'static>>> {
    // Collect text content and run information
    let (full_text, runs) = collect_runs(events);

    // If no template markers, return events unchanged
    if !contains_template_markers(&full_text) {
        return Ok(events.to_vec());
    }

    // Find expressions
    let expressions = find_expressions(&full_text)?;

    // Calculate what needs to be merged
    let merge_instructions = calculate_merge_instructions(&expressions, &runs);

    // If nothing to merge, return unchanged
    if merge_instructions.is_empty() {
        return Ok(events.to_vec());
    }

    // Apply merges
    apply_merges(events, &runs, &merge_instructions)
}

/// Collects text runs from paragraph events.
/// Note: text_start and text_end use CHARACTER positions (not byte positions)
/// to match the character-based indexing used in find_expressions.
fn collect_runs(events: &[Event<'static>]) -> (String, Vec<TextRun>) {
    let mut runs = Vec::new();
    let mut full_text = String::new();
    let mut run_index = 0;
    let mut in_run = false;
    let mut in_text = false;
    let mut current_run_text = String::new();
    let mut run_start_pos: usize = 0;

    for event in events {
        match event {
            Event::Start(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if name == "w:r" {
                    in_run = true;
                    current_run_text.clear();
                    // Use character count, not byte length
                    run_start_pos = full_text.chars().count();
                } else if name == "w:t" && in_run {
                    in_text = true;
                }
            }
            Event::End(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if name == "w:t" && in_run {
                    in_text = false;
                } else if name == "w:r" && in_run {
                    if !current_run_text.is_empty() {
                        runs.push(TextRun {
                            index: run_index,
                            text_start: run_start_pos,
                            // Use character count, not byte length
                            text_end: full_text.chars().count(),
                            text: current_run_text.clone(),
                            merged: false,
                        });
                    }
                    run_index += 1;
                    in_run = false;
                }
            }
            Event::Text(e) if in_text => {
                let text = String::from_utf8_lossy(e.as_ref()).to_string();
                current_run_text.push_str(&text);
                full_text.push_str(&text);
            }
            _ => {}
        }
    }

    (full_text, runs)
}

/// Applies merge instructions to paragraph events.
fn apply_merges(
    events: &[Event<'static>],
    runs: &[TextRun],
    merges: &[super::normalize::MergeInstruction],
) -> Result<Vec<Event<'static>>> {
    // Build a map of which runs to skip and which to modify
    let mut skip_runs: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut merge_targets: std::collections::HashMap<usize, String> =
        std::collections::HashMap::new();

    for merge in merges {
        if merge.run_indices.is_empty() {
            continue;
        }

        let first_idx = merge.run_indices[0];
        let last_idx = *merge.run_indices.last().unwrap();

        // Calculate the merged text
        let mut merged_text = String::new();

        // Get the first run
        if let Some(first_run) = runs.iter().find(|r| r.index == first_idx) {
            // Text before the expression in the first run
            if merge.start_offset_in_first_run < first_run.text.len() {
                merged_text.push_str(
                    &first_run.text[..merge.start_offset_in_first_run.min(first_run.text.len())],
                );
            }
        }

        // Add the expression
        merged_text.push_str(&merge.expression_text);

        // Get the last run
        if let Some(last_run) = runs.iter().find(|r| r.index == last_idx) {
            // Text after the expression in the last run
            if merge.end_offset_in_last_run < last_run.text.len() {
                merged_text.push_str(&last_run.text[merge.end_offset_in_last_run..]);
            }
        }

        // Mark the first run to receive merged text
        merge_targets.insert(first_idx, merged_text);

        // Mark subsequent runs to be skipped
        for &idx in &merge.run_indices[1..] {
            skip_runs.insert(idx);
        }
    }

    // Reconstruct events with merges applied
    let mut result = Vec::new();
    let mut run_index = 0;
    let mut in_run = false;
    let mut in_text = false;
    let mut skip_current_run = false;

    for event in events {
        match event {
            Event::Start(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if name == "w:r" {
                    in_run = true;
                    skip_current_run = skip_runs.contains(&run_index);
                    if !skip_current_run {
                        result.push(event.clone());
                    }
                } else if name == "w:t" && in_run {
                    in_text = true;
                    if !skip_current_run {
                        result.push(event.clone());
                    }
                } else if !skip_current_run {
                    result.push(event.clone());
                }
            }
            Event::End(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if name == "w:t" && in_run {
                    in_text = false;
                    if !skip_current_run {
                        result.push(event.clone());
                    }
                } else if name == "w:r" {
                    if !skip_current_run {
                        result.push(event.clone());
                    }
                    run_index += 1;
                    in_run = false;
                    skip_current_run = false;
                } else if !skip_current_run {
                    result.push(event.clone());
                }
            }
            Event::Text(_) if in_text => {
                if !skip_current_run {
                    // Check if this run has merged text
                    if let Some(merged) = merge_targets.get(&run_index) {
                        result.push(Event::Text(BytesText::from_escaped(merged.clone())));
                    } else {
                        result.push(event.clone());
                    }
                }
            }
            _ => {
                if !skip_current_run {
                    result.push(event.clone());
                }
            }
        }
    }

    Ok(result)
}

/// Marks control-only elements (rows and paragraphs) for removal.
fn mark_control_elements(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    let mut writer = Writer::new(Cursor::new(Vec::new()));

    // We need to look ahead to determine if elements are control-only
    // So we collect events for rows and paragraphs first

    let mut event_buffer: Vec<Event<'static>> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(event) => {
                event_buffer.push(event.into_owned());
            }
            Err(e) => return Err(e.into()),
        }
    }

    // Process the buffer and mark control-only elements
    let marked_events = mark_elements_in_buffer(event_buffer)?;

    // Write out the marked events
    for event in marked_events {
        writer.write_event(event)?;
    }

    let result = writer.into_inner().into_inner();
    Ok(String::from_utf8(result)?)
}

/// Marks control-only elements in an event buffer.
fn mark_elements_in_buffer(events: Vec<Event<'static>>) -> Result<Vec<Event<'static>>> {
    let mut result = Vec::new();
    let mut i = 0;

    while i < events.len() {
        let event = &events[i];

        match event {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();

                // Check if this is a table row or paragraph
                if name == "w:tr" || name == "w:p" {
                    // Find the matching end tag and collect text
                    let (end_idx, text_content) = collect_element_text(&events, i);

                    // Check if control-only
                    if is_control_only(&text_content) && contains_template_markers(&text_content) {
                        // Add _remove attribute
                        let mut new_start = BytesStart::new(name.clone());
                        for attr in e.attributes().flatten() {
                            new_start.push_attribute(attr);
                        }
                        new_start.push_attribute(Attribute {
                            key: QName(REMOVE_ATTR.as_bytes()),
                            value: Cow::Borrowed(REMOVE_VALUE.as_bytes()),
                        });
                        result.push(Event::Start(new_start));
                        i += 1;

                        // Copy inner events unchanged
                        while i < end_idx {
                            result.push(events[i].clone());
                            i += 1;
                        }

                        // Copy end tag
                        result.push(events[i].clone());
                        i += 1;
                    } else {
                        result.push(event.clone());
                        i += 1;
                    }
                } else {
                    result.push(event.clone());
                    i += 1;
                }
            }
            _ => {
                result.push(event.clone());
                i += 1;
            }
        }
    }

    Ok(result)
}

/// Collects text content from an element starting at the given index.
/// Returns the index of the matching end tag and the collected text.
fn collect_element_text(events: &[Event<'static>], start_idx: usize) -> (usize, String) {
    let mut text = String::new();
    let mut depth = 0;
    let start_name = match &events[start_idx] {
        Event::Start(e) => String::from_utf8_lossy(e.name().as_ref()).to_string(),
        _ => return (start_idx, text),
    };

    for (i, event) in events.iter().enumerate().skip(start_idx) {
        match event {
            Event::Start(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref());
                if i == start_idx || name == start_name {
                    depth += 1;
                } else {
                    depth += 1;
                }
            }
            Event::End(e) => {
                let name_bytes = e.name();
                let name = String::from_utf8_lossy(name_bytes.as_ref()).to_string();
                depth -= 1;
                if name == start_name && depth == 0 {
                    return (i, text);
                }
            }
            Event::Text(t) => {
                text.push_str(&String::from_utf8_lossy(t.as_ref()));
            }
            _ => {}
        }
    }

    (events.len() - 1, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preprocess_simple() {
        let xml = r#"<?xml version="1.0"?><w:p><w:r><w:t>Hello</w:t></w:r></w:p>"#;
        let result = preprocess(xml).unwrap();
        assert!(result.contains("Hello"));
    }

    #[test]
    fn test_marks_control_paragraph() {
        let xml =
            r#"<?xml version="1.0"?><w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p>"#;
        let result = preprocess(xml).unwrap();
        assert!(result.contains(r#"_remove="true""#));
    }

    #[test]
    fn test_does_not_mark_output_paragraph() {
        let xml = r#"<?xml version="1.0"?><w:p><w:r><w:t>{{ name }}</w:t></w:r></w:p>"#;
        let result = preprocess(xml).unwrap();
        assert!(!result.contains(r#"_remove="true""#));
    }

    #[test]
    fn test_normalizes_fragmented_expression() {
        let xml = r#"<?xml version="1.0"?><w:p><w:r><w:t>{{</w:t></w:r><w:r><w:t> name }}</w:t></w:r></w:p>"#;
        let result = preprocess(xml).unwrap();
        // The expression should be merged
        assert!(result.contains("{{ name }}"));
    }
}
