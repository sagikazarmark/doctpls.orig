use crate::error::TemplateError;
use crate::xml_tree::{NodeId, XmlTree};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// Regex pattern for control tags: {% ... %}
/// Uses (?s) flag to make . match newlines
static CONTROL_TAG_REGEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\{%.*?%\}").unwrap());

/// Regex pattern for expression tags: {{ ... }}
/// Uses (?s) flag to make . match newlines
static EXPRESSION_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)\{\{.*?\}\}").unwrap());

/// Check if text contains only control flow tags (and whitespace)
/// Returns true if the text contains at least one control tag and no expressions or other text
pub fn is_control_only(text: &str) -> bool {
    // Must have at least one control tag
    if !CONTROL_TAG_REGEX.is_match(text) {
        return false;
    }

    // Must not have any expression tags
    if EXPRESSION_REGEX.is_match(text) {
        return false;
    }

    // After removing control tags, only whitespace should remain
    let without_control = CONTROL_TAG_REGEX.replace_all(text, "");
    without_control.trim().is_empty()
}

/// Check if text contains any control tags
pub fn contains_control_tag(text: &str) -> bool {
    CONTROL_TAG_REGEX.is_match(text)
}

/// Check if an element is control-only by examining all its text content
fn is_element_control_only(tree: &XmlTree, node: NodeId) -> bool {
    let text = tree.collect_all_text(node);
    is_control_only(&text)
}

/// Find the topmost ancestor that is also control-only
/// Returns None if the node itself is the root or not control-only
fn find_removal_target(node: NodeId, tree: &XmlTree) -> Option<NodeId> {
    let mut current = Some(node);
    let mut target = None;

    while let Some(node_id) = current {
        // Don't remove root element
        if tree.is_root(node_id) {
            break;
        }

        if is_element_control_only(tree, node_id) {
            target = Some(node_id);
            current = tree.parent(node_id);
        } else {
            // Ancestor has other content, stop
            break;
        }
    }

    target
}

/// Pre-process XML to mark control-only elements for removal
pub fn preprocess(xml: &str) -> Result<String, TemplateError> {
    let mut tree = XmlTree::parse(xml)?;

    // Collect elements that need the _remove attribute (HashSet for O(1) dedup)
    let mut to_mark: HashSet<NodeId> = HashSet::new();

    // Find all text nodes and check their parent elements
    for text_node in tree.text_nodes() {
        let Some(text) = tree.text_content(text_node) else {
            continue;
        };

        // Skip if no control tags
        if !contains_control_tag(text) {
            continue;
        }

        // Get parent element
        let Some(element) = tree.parent(text_node) else {
            continue;
        };

        // Check if element is control-only
        if is_element_control_only(&tree, element) {
            // Find topmost control-only ancestor
            if let Some(target) = find_removal_target(element, &tree) {
                to_mark.insert(target);
            }
        }
    }

    // Mark elements for removal
    for node in to_mark {
        tree.set_attribute(node, "_remove", "true");
    }

    Ok(tree.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    mod is_control_only_tests {
        use super::*;

        #[test]
        fn simple_for() {
            assert!(is_control_only("{% for x in items %}"));
        }

        #[test]
        fn simple_endfor() {
            assert!(is_control_only("{% endfor %}"));
        }

        #[test]
        fn simple_if() {
            assert!(is_control_only("{% if condition %}"));
        }

        #[test]
        fn with_whitespace() {
            assert!(is_control_only("  {% for x in items %}  "));
        }

        #[test]
        fn with_newlines() {
            assert!(is_control_only("\n{% for x in items %}\n"));
        }

        #[test]
        fn expression_not_control() {
            assert!(!is_control_only("{{ name }}"));
        }

        #[test]
        fn mixed_not_control() {
            assert!(!is_control_only("{% for x in items %}{{ x }}{% endfor %}"));
        }

        #[test]
        fn text_not_control() {
            assert!(!is_control_only("Hello {% if x %}"));
        }

        #[test]
        fn empty_not_control() {
            assert!(!is_control_only(""));
        }

        #[test]
        fn whitespace_only_not_control() {
            assert!(!is_control_only("   "));
        }

        #[test]
        fn multiple_control_tags() {
            assert!(is_control_only("{% if a %}{% endif %}"));
        }
    }

    mod find_removal_target_tests {
        use super::*;
        use crate::xml_tree::XmlNode;

        #[test]
        fn single_level() {
            let xml = "<root><item>{% for x in y %}</item></root>";
            let tree = XmlTree::parse(xml).unwrap();
            // Find the item element
            for node in tree.elements() {
                if let Some(XmlNode::Element { name, .. }) = tree.get(node) {
                    if name == "item" {
                        let target = find_removal_target(node, &tree);
                        assert!(target.is_some());
                        // Target should be the item element itself since root has other content
                        assert_eq!(target, Some(node));
                    }
                }
            }
        }

        #[test]
        fn multi_level() {
            let xml = "<root><a><b>{% for x in y %}</b></a></root>";
            let tree = XmlTree::parse(xml).unwrap();
            // Find the b element
            for node in tree.elements() {
                if let Some(XmlNode::Element { name, .. }) = tree.get(node) {
                    if name == "b" {
                        let target = find_removal_target(node, &tree);
                        assert!(target.is_some());
                        // Target should be the 'a' element (topmost control-only)
                        if let Some(t) = target {
                            if let Some(XmlNode::Element {
                                name: target_name, ..
                            }) = tree.get(t)
                            {
                                assert_eq!(target_name, "a");
                            }
                        }
                    }
                }
            }
        }

        #[test]
        fn stops_at_content() {
            let xml = "<root><a><b>{% for x in y %}</b><c>text</c></a></root>";
            let tree = XmlTree::parse(xml).unwrap();
            // Find the b element
            for node in tree.elements() {
                if let Some(XmlNode::Element { name, .. }) = tree.get(node) {
                    if name == "b" {
                        let target = find_removal_target(node, &tree);
                        assert!(target.is_some());
                        // Target should be 'b' only since 'a' has other content
                        if let Some(t) = target {
                            if let Some(XmlNode::Element {
                                name: target_name, ..
                            }) = tree.get(t)
                            {
                                assert_eq!(target_name, "b");
                            }
                        }
                    }
                }
            }
        }

        #[test]
        fn never_removes_root() {
            let xml = "<root>{% for x in y %}</root>";
            let tree = XmlTree::parse(xml).unwrap();
            let root = tree.elements().next().unwrap();
            let target = find_removal_target(root, &tree);
            // Root should never be marked for removal
            assert!(target.is_none());
        }
    }

    mod preprocess_tests {
        use super::*;

        #[test]
        fn marks_control_only_element() {
            let xml = "<root><item>{% for x in y %}</item></root>";
            let result = preprocess(xml).unwrap();
            assert!(result.contains("_remove=\"true\""));
        }

        #[test]
        fn does_not_mark_mixed_content() {
            let xml = "<root><item>{% for x in y %}{{ x }}{% endfor %}</item></root>";
            let result = preprocess(xml).unwrap();
            assert!(!result.contains("_remove"));
        }
    }
}
