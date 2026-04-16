//! Core tag merging algorithm.

use crate::error::TemplateError;
use crate::tag_merging::config::{EmptyElementHandling, TagMergingConfig};
use crate::tag_merging::expression::{find_expressions, Expression};
use crate::xml_tree::{NodeId, XmlNode, XmlTree};

/// Information about a merge element and its text content
#[derive(Debug)]
struct MergeElementInfo {
    /// NodeId of the merge element (e.g., `<w:r>`)
    node_id: NodeId,
    /// Combined text from all text elements within this merge element
    text: String,
    /// Start offset in the concatenated parent text
    start_offset: usize,
    /// End offset (exclusive) in the concatenated parent text
    end_offset: usize,
    /// NodeId of the first text element within this merge element (if any)
    first_text_node: Option<NodeId>,
}

/// Merge fragmented template expressions in the XML tree.
///
/// This function finds template expressions (`{{ }}`, `{% %}`, `{# #}`) that are
/// fragmented across multiple sibling elements and merges them into single elements.
pub fn merge_fragmented_tags(
    tree: &mut XmlTree,
    config: &TagMergingConfig,
) -> Result<(), TemplateError> {
    // Find all elements that could be parents of merge elements
    let parent_candidates: Vec<NodeId> = find_parent_candidates(tree, config);

    for parent_id in parent_candidates {
        merge_within_parent(tree, parent_id, config)?;
    }

    Ok(())
}

/// Find all elements that contain merge elements as children
fn find_parent_candidates(tree: &XmlTree, config: &TagMergingConfig) -> Vec<NodeId> {
    let mut parents = Vec::new();

    for node_id in tree.elements() {
        if let Some(XmlNode::Element { children, .. }) = tree.get(node_id) {
            // Check if any child is a merge element
            let has_merge_child = children
                .iter()
                .any(|&child_id| is_merge_element(tree, child_id, config));

            if has_merge_child {
                parents.push(node_id);
            }
        }
    }

    parents
}

/// Check if an element matches the merge element criteria
fn is_merge_element(tree: &XmlTree, node_id: NodeId, config: &TagMergingConfig) -> bool {
    if let Some(XmlNode::Element { name, .. }) = tree.get(node_id) {
        // Extract local name (strip namespace prefix)
        let local_name = name.split(':').last().unwrap_or(name);

        if local_name == config.merge_element {
            // If namespace is specified, check it matches
            if let Some(ref expected_ns) = config.namespace {
                // Check if element has matching namespace via xmlns attribute or prefix
                return element_matches_namespace(tree, node_id, name, expected_ns);
            }
            return true;
        }
    }
    false
}

/// Check if an element matches the expected namespace
fn element_matches_namespace(
    tree: &XmlTree,
    node_id: NodeId,
    element_name: &str,
    expected_ns: &str,
) -> bool {
    // If element has a prefix (e.g., "w:r"), look for xmlns:w declaration
    if let Some(prefix) = element_name.split(':').next() {
        if prefix != element_name {
            // Has a prefix
            let xmlns_attr = format!("xmlns:{prefix}");

            // Check this element and ancestors for the namespace declaration
            let mut current = Some(node_id);
            while let Some(id) = current {
                if let Some(ns) = tree.attribute(id, &xmlns_attr) {
                    return ns == expected_ns;
                }
                current = tree.parent(id);
            }
        }
    }

    // Check default namespace
    let mut current = Some(node_id);
    while let Some(id) = current {
        if let Some(ns) = tree.attribute(id, "xmlns") {
            return ns == expected_ns;
        }
        current = tree.parent(id);
    }

    // No namespace found - if we require a specific namespace, this doesn't match
    false
}

/// Check if an element is a passthrough element
fn is_passthrough_element(tree: &XmlTree, node_id: NodeId, config: &TagMergingConfig) -> bool {
    if let Some(XmlNode::Element { name, .. }) = tree.get(node_id) {
        let local_name = name.split(':').last().unwrap_or(name);
        config.passthrough_elements.contains(&local_name.to_string())
    } else {
        false
    }
}

/// Merge fragmented expressions within a single parent element
fn merge_within_parent(
    tree: &mut XmlTree,
    parent_id: NodeId,
    config: &TagMergingConfig,
) -> Result<(), TemplateError> {
    // Collect merge elements and their text content
    let merge_elements = collect_merge_elements(tree, parent_id, config);

    if merge_elements.is_empty() {
        return Ok(());
    }

    // Concatenate all text
    let full_text: String = merge_elements.iter().map(|e| e.text.as_str()).collect();

    // Skip if no template syntax
    if !full_text.contains('{') {
        return Ok(());
    }

    // Find template expressions
    let expressions = find_expressions(&full_text)?;

    // Find which elements each expression spans
    let spanning_expressions: Vec<(Expression, Vec<usize>)> = expressions
        .into_iter()
        .filter_map(|expr| {
            let indices = find_element_indices_for_expression(&merge_elements, &expr);
            if indices.len() > 1 {
                Some((expr, indices))
            } else {
                None
            }
        })
        .collect();

    // Merge each spanning expression (in reverse order to maintain indices)
    for (expr, element_indices) in spanning_expressions.into_iter().rev() {
        merge_expression(tree, &merge_elements, &expr, &element_indices, config)?;
    }

    Ok(())
}

/// Collect merge elements within a parent, along with their text content
fn collect_merge_elements(
    tree: &XmlTree,
    parent_id: NodeId,
    config: &TagMergingConfig,
) -> Vec<MergeElementInfo> {
    let mut result = Vec::new();
    let mut offset = 0;

    if let Some(XmlNode::Element { children, .. }) = tree.get(parent_id) {
        for &child_id in children {
            if is_merge_element(tree, child_id, config) {
                let text = collect_text_from_text_elements(tree, child_id, config);
                let first_text_node = find_first_text_element(tree, child_id, config);
                let len = text.len();

                result.push(MergeElementInfo {
                    node_id: child_id,
                    text,
                    start_offset: offset,
                    end_offset: offset + len,
                    first_text_node,
                });
                offset += len;
            } else if is_passthrough_element(tree, child_id, config) {
                // Passthrough elements don't contribute text but don't break the chain
                continue;
            }
            // Other elements break the merge chain - we could handle this by
            // processing in segments, but for now we continue collecting
        }
    }

    result
}

/// Collect text from text elements within a merge element
fn collect_text_from_text_elements(
    tree: &XmlTree,
    merge_element_id: NodeId,
    config: &TagMergingConfig,
) -> String {
    let mut result = String::new();
    collect_text_recursive(tree, merge_element_id, config, &mut result);
    result
}

fn collect_text_recursive(
    tree: &XmlTree,
    node_id: NodeId,
    config: &TagMergingConfig,
    result: &mut String,
) {
    match tree.get(node_id) {
        Some(XmlNode::Text(text)) => {
            result.push_str(text);
        }
        Some(XmlNode::Element { children, .. }) => {
            // Always recurse into children to find text nodes
            for &child_id in children {
                collect_text_recursive(tree, child_id, config, result);
            }
        }
        _ => {}
    }
}

/// Find the first text element within a merge element
fn find_first_text_element(
    tree: &XmlTree,
    merge_element_id: NodeId,
    config: &TagMergingConfig,
) -> Option<NodeId> {
    find_first_text_element_recursive(tree, merge_element_id, config)
}

fn find_first_text_element_recursive(
    tree: &XmlTree,
    node_id: NodeId,
    config: &TagMergingConfig,
) -> Option<NodeId> {
    match tree.get(node_id) {
        Some(XmlNode::Element { name, children, .. }) => {
            let local_name = name.split(':').last().unwrap_or(name);

            // If this is a text element (e.g., w:t), look for text node inside
            if local_name == config.text_element {
                for &child_id in children {
                    if matches!(tree.get(child_id), Some(XmlNode::Text(_))) {
                        return Some(child_id);
                    }
                }
            }

            // Otherwise recurse into children
            for &child_id in children {
                if let Some(found) = find_first_text_element_recursive(tree, child_id, config) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

/// Find which merge element indices an expression spans
fn find_element_indices_for_expression(
    elements: &[MergeElementInfo],
    expr: &Expression,
) -> Vec<usize> {
    elements
        .iter()
        .enumerate()
        .filter(|(_, elem)| {
            // Expression overlaps this element if:
            // expr.start < elem.end_offset AND expr.end > elem.start_offset
            expr.start < elem.end_offset && expr.end > elem.start_offset
        })
        .map(|(idx, _)| idx)
        .collect()
}

/// Merge an expression that spans multiple elements
fn merge_expression(
    tree: &mut XmlTree,
    elements: &[MergeElementInfo],
    expr: &Expression,
    element_indices: &[usize],
    config: &TagMergingConfig,
) -> Result<(), TemplateError> {
    if element_indices.is_empty() {
        return Ok(());
    }

    let first_idx = element_indices[0];
    let first_element = &elements[first_idx];

    // Build the merged text for this expression
    let mut merged_text = String::new();
    for &idx in element_indices {
        let elem = &elements[idx];

        // Calculate which portion of this element's text is part of the expression
        let elem_start = elem.start_offset;
        let elem_end = elem.end_offset;

        // Portion of expression within this element
        let take_start = if expr.start > elem_start {
            expr.start - elem_start
        } else {
            0
        };
        let take_end = if expr.end < elem_end {
            expr.end - elem_start
        } else {
            elem.text.len()
        };

        if take_start < take_end && take_end <= elem.text.len() {
            merged_text.push_str(&elem.text[take_start..take_end]);
        }
    }

    // Update the first element's text node with the merged text
    // We need to handle the case where there's text before the expression in the first element
    if let Some(text_node_id) = first_element.first_text_node {
        let first_elem_start = first_element.start_offset;

        // Text before the expression in the first element
        let prefix = if expr.start > first_elem_start {
            &first_element.text[..expr.start - first_elem_start]
        } else {
            ""
        };

        // Text after the expression in the first element (if expression ends within first element)
        let suffix = if expr.end < first_element.end_offset {
            &first_element.text[expr.end - first_elem_start..]
        } else {
            ""
        };

        let new_text = format!("{prefix}{merged_text}{suffix}");
        tree.set_text_content(text_node_id, new_text);
    }

    // Clear text from subsequent elements
    for &idx in &element_indices[1..] {
        let elem = &elements[idx];

        // Calculate what text to keep (text outside the expression)
        let elem_start = elem.start_offset;
        let elem_end = elem.end_offset;

        let mut remaining = String::new();

        // Text before the expression
        if elem_start < expr.start {
            let keep_end = expr.start - elem_start;
            if keep_end <= elem.text.len() {
                remaining.push_str(&elem.text[..keep_end]);
            }
        }

        // Text after the expression
        if expr.end < elem_end {
            let keep_start = expr.end - elem_start;
            if keep_start < elem.text.len() {
                remaining.push_str(&elem.text[keep_start..]);
            }
        }

        if let Some(text_node_id) = elem.first_text_node {
            tree.set_text_content(text_node_id, remaining.clone());
        }

        // Remove empty elements if configured
        if remaining.is_empty() && config.empty_element_handling == EmptyElementHandling::Remove {
            tree.remove(elem.node_id);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_config() -> TagMergingConfig {
        TagMergingConfig::new("t", "r")
    }

    #[allow(dead_code)]
    fn make_word_config() -> TagMergingConfig {
        TagMergingConfig::word()
    }

    mod collect_merge_elements_tests {
        use super::*;

        #[test]
        fn collects_sibling_merge_elements() {
            let xml = r#"<p><r><t>Hello</t></r><r><t> World</t></r></p>"#;
            let tree = XmlTree::parse(xml).unwrap();
            let config = make_config();

            let parent_id = tree.root().unwrap();
            let elements = collect_merge_elements(&tree, parent_id, &config);

            assert_eq!(elements.len(), 2);
            assert_eq!(elements[0].text, "Hello");
            assert_eq!(elements[1].text, " World");
        }

        #[test]
        fn tracks_offsets_correctly() {
            let xml = r#"<p><r><t>abc</t></r><r><t>def</t></r><r><t>ghi</t></r></p>"#;
            let tree = XmlTree::parse(xml).unwrap();
            let config = make_config();

            let parent_id = tree.root().unwrap();
            let elements = collect_merge_elements(&tree, parent_id, &config);

            assert_eq!(elements.len(), 3);
            assert_eq!(elements[0].start_offset, 0);
            assert_eq!(elements[0].end_offset, 3);
            assert_eq!(elements[1].start_offset, 3);
            assert_eq!(elements[1].end_offset, 6);
            assert_eq!(elements[2].start_offset, 6);
            assert_eq!(elements[2].end_offset, 9);
        }
    }

    mod find_element_indices_tests {
        use super::*;
        use crate::tag_merging::expression::DelimiterType;

        #[test]
        fn finds_single_element() {
            let elements = vec![
                MergeElementInfo {
                    node_id: NodeId::new(1),
                    text: "{{ name }}".to_string(),
                    start_offset: 0,
                    end_offset: 10,
                    first_text_node: None,
                },
            ];

            let expr = Expression {
                start: 0,
                end: 10,
                delimiter_type: DelimiterType::Expression,
            };

            let indices = find_element_indices_for_expression(&elements, &expr);
            assert_eq!(indices, vec![0]);
        }

        #[test]
        fn finds_spanning_elements() {
            let elements = vec![
                MergeElementInfo {
                    node_id: NodeId::new(1),
                    text: "{{".to_string(),
                    start_offset: 0,
                    end_offset: 2,
                    first_text_node: None,
                },
                MergeElementInfo {
                    node_id: NodeId::new(2),
                    text: " name ".to_string(),
                    start_offset: 2,
                    end_offset: 8,
                    first_text_node: None,
                },
                MergeElementInfo {
                    node_id: NodeId::new(3),
                    text: "}}".to_string(),
                    start_offset: 8,
                    end_offset: 10,
                    first_text_node: None,
                },
            ];

            let expr = Expression {
                start: 0,
                end: 10,
                delimiter_type: DelimiterType::Expression,
            };

            let indices = find_element_indices_for_expression(&elements, &expr);
            assert_eq!(indices, vec![0, 1, 2]);
        }
    }

    mod integration_tests {
        use super::*;

        #[test]
        fn merge_simple_fragmented_expression() {
            let xml = r#"<p><r><t>{{</t></r><r><t> name }}</t></r></p>"#;
            let mut tree = XmlTree::parse(xml).unwrap();
            let config = make_config();

            merge_fragmented_tags(&mut tree, &config).unwrap();

            let output = tree.to_string();
            // The merged expression should be in the first element
            assert!(output.contains("{{ name }}"));
        }

        #[test]
        fn preserves_non_fragmented_content() {
            let xml = r#"<p><r><t>Hello {{ name }}</t></r></p>"#;
            let mut tree = XmlTree::parse(xml).unwrap();
            let config = make_config();

            merge_fragmented_tags(&mut tree, &config).unwrap();

            let output = tree.to_string();
            assert!(output.contains("Hello {{ name }}"));
        }

        #[test]
        fn handles_multiple_fragmented_expressions() {
            let xml = r#"<p><r><t>{{</t></r><r><t>a}}</t></r><r><t> and {{</t></r><r><t>b}}</t></r></p>"#;
            let mut tree = XmlTree::parse(xml).unwrap();
            let config = make_config();

            merge_fragmented_tags(&mut tree, &config).unwrap();

            let text = tree.collect_all_text(tree.root().unwrap());
            assert!(text.contains("{{a}}"));
            assert!(text.contains("{{b}}"));
        }

        #[test]
        fn no_merge_when_expression_in_single_element() {
            let xml = r#"<p><r><t>{{ name }}</t></r><r><t>other</t></r></p>"#;
            let mut tree = XmlTree::parse(xml).unwrap();
            let config = make_config();

            merge_fragmented_tags(&mut tree, &config).unwrap();

            let output = tree.to_string();
            // Structure should be essentially the same (may have minor whitespace differences)
            assert!(output.contains("{{ name }}"));
            assert!(output.contains("other"));
        }
    }
}
