use crate::error::TemplateError;
use crate::options::Options;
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

/// Check if an element name matches any removal target.
///
/// Supports both:
/// - Direct/qualified name matching: `"w:tr"` matches only `<w:tr>`
/// - Local name matching: `"tr"` matches `<tr>`, `<w:tr>`, `<foo:tr>`
fn matches_removal_target(element_name: &str, targets: &HashSet<String>) -> bool {
    // Direct match (qualified name like "w:tr" or local name like "tr")
    if targets.contains(element_name) {
        return true;
    }

    // Local name match: extract local part after colon
    // e.g., "w:tr" -> "tr", then check if "tr" is in targets
    if let Some(local_name) = element_name.split(':').next_back() {
        // Only check if there was actually a colon (i.e., it's a qualified name)
        if local_name != element_name && targets.contains(local_name) {
            return true;
        }
    }

    false
}

/// Find the topmost ancestor that is also control-only and matches removal targets.
///
/// If `targets` is `None`, any control-only element can be removed (default behavior).
/// If `targets` is `Some(set)`, only elements whose names match the set are valid targets.
/// Returns `None` if the node itself is the root, not control-only, or no valid target found.
fn find_removal_target(
    node: NodeId,
    tree: &XmlTree,
    targets: Option<&HashSet<String>>,
) -> Option<NodeId> {
    let mut current = Some(node);
    let mut target = None;

    while let Some(node_id) = current {
        // Don't remove root element
        if tree.is_root(node_id) {
            break;
        }

        if !is_element_control_only(tree, node_id) {
            // Ancestor has other content, stop
            break;
        }

        // Check if this element is a valid removal target
        let is_valid_target = match targets {
            None => true, // No restriction, any element can be removed
            Some(target_set) => {
                if let Some(name) = tree.element_name(node_id) {
                    matches_removal_target(name, target_set)
                } else {
                    false
                }
            }
        };

        if is_valid_target {
            target = Some(node_id);
        }
        current = tree.parent(node_id);
    }

    target
}

/// Pre-process an XmlTree in place to mark control-only elements for removal.
/// This is the core preprocessing logic that operates directly on a tree.
///
/// If `options` is provided and has `removal_targets` set, only elements
/// matching those names can be removed.
pub fn preprocess_tree(tree: &mut XmlTree, options: Option<&Options>) {
    let removal_targets = options.and_then(|o| o.removal_targets.as_ref());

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
        if is_element_control_only(tree, element) {
            // Find topmost control-only ancestor that matches removal targets
            if let Some(target) = find_removal_target(element, tree, removal_targets) {
                to_mark.insert(target);
            }
        }
    }

    // Mark elements for removal
    for node in to_mark {
        tree.set_attribute(node, "_remove", "true");
    }
}

/// Pre-process XML to mark control-only elements for removal.
///
/// If `options` is provided and has `removal_targets` set, only elements
/// matching those names can be removed.
pub fn preprocess(xml: &str, options: Option<&Options>) -> Result<String, TemplateError> {
    let mut tree = XmlTree::parse(xml)?;
    preprocess_tree(&mut tree, options);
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
                        let target = find_removal_target(node, &tree, None);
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
                        let target = find_removal_target(node, &tree, None);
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
                        let target = find_removal_target(node, &tree, None);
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
            let target = find_removal_target(root, &tree, None);
            // Root should never be marked for removal
            assert!(target.is_none());
        }
    }

    mod preprocess_tests {
        use super::*;

        #[test]
        fn marks_control_only_element() {
            let xml = "<root><item>{% for x in y %}</item></root>";
            let result = preprocess(xml, None).unwrap();
            assert!(result.contains("_remove=\"true\""));
        }

        #[test]
        fn does_not_mark_mixed_content() {
            let xml = "<root><item>{% for x in y %}{{ x }}{% endfor %}</item></root>";
            let result = preprocess(xml, None).unwrap();
            assert!(!result.contains("_remove"));
        }
    }

    mod matches_removal_target_tests {
        use super::*;

        #[test]
        fn matches_exact_local_name() {
            let targets: HashSet<String> = ["p", "tr"].iter().map(|s| s.to_string()).collect();
            assert!(matches_removal_target("p", &targets));
            assert!(matches_removal_target("tr", &targets));
            assert!(!matches_removal_target("td", &targets));
        }

        #[test]
        fn matches_local_name_from_qualified() {
            let targets: HashSet<String> = ["p", "tr"].iter().map(|s| s.to_string()).collect();
            assert!(matches_removal_target("w:p", &targets));
            assert!(matches_removal_target("w:tr", &targets));
            assert!(matches_removal_target("foo:tr", &targets));
            assert!(!matches_removal_target("w:tc", &targets));
        }

        #[test]
        fn matches_exact_qualified_name() {
            let targets: HashSet<String> = ["w:tr"].iter().map(|s| s.to_string()).collect();
            assert!(matches_removal_target("w:tr", &targets));
            assert!(!matches_removal_target("foo:tr", &targets));
            assert!(!matches_removal_target("tr", &targets));
        }

        #[test]
        fn mixed_targets() {
            let targets: HashSet<String> = ["p", "w:tr"].iter().map(|s| s.to_string()).collect();
            // "p" matches any namespace
            assert!(matches_removal_target("p", &targets));
            assert!(matches_removal_target("w:p", &targets));
            // "w:tr" only matches exactly
            assert!(matches_removal_target("w:tr", &targets));
            assert!(!matches_removal_target("foo:tr", &targets));
        }

        #[test]
        fn empty_targets() {
            let targets: HashSet<String> = HashSet::new();
            assert!(!matches_removal_target("p", &targets));
            assert!(!matches_removal_target("w:p", &targets));
        }
    }

    mod removal_targets_tests {
        use super::*;
        use crate::xml_tree::XmlNode;

        #[test]
        fn with_targets_restricts_removal() {
            // XML with namespaced elements like Word DOCX
            let xml = "<w:document><w:tc><w:p>{% for x in y %}</w:p></w:tc></w:document>";
            let tree = XmlTree::parse(xml).unwrap();

            // Only allow "p" (local name) to be removed, not "tc"
            let targets: HashSet<String> = ["p"].iter().map(|s| s.to_string()).collect();

            // Find the w:p element
            for node in tree.elements() {
                if let Some(XmlNode::Element { name, .. }) = tree.get(node) {
                    if name == "w:p" {
                        let target = find_removal_target(node, &tree, Some(&targets));
                        assert!(target.is_some());
                        // Target should be w:p, not w:tc
                        if let Some(t) = target {
                            assert_eq!(tree.element_name(t), Some("w:p"));
                        }
                    }
                }
            }
        }

        #[test]
        fn without_targets_removes_topmost() {
            // Same XML without target restrictions
            let xml = "<w:document><w:tc><w:p>{% for x in y %}</w:p></w:tc></w:document>";
            let tree = XmlTree::parse(xml).unwrap();

            // Find the w:p element
            for node in tree.elements() {
                if let Some(XmlNode::Element { name, .. }) = tree.get(node) {
                    if name == "w:p" {
                        let target = find_removal_target(node, &tree, None);
                        assert!(target.is_some());
                        // Target should be w:tc (topmost control-only)
                        if let Some(t) = target {
                            assert_eq!(tree.element_name(t), Some("w:tc"));
                        }
                    }
                }
            }
        }

        #[test]
        fn empty_targets_removes_nothing() {
            let xml = "<root><item>{% for x in y %}</item></root>";
            let tree = XmlTree::parse(xml).unwrap();
            let targets: HashSet<String> = HashSet::new();

            for node in tree.elements() {
                if let Some(XmlNode::Element { name, .. }) = tree.get(node) {
                    if name == "item" {
                        let target = find_removal_target(node, &tree, Some(&targets));
                        // Empty targets means nothing matches, so no removal target
                        assert!(target.is_none());
                    }
                }
            }
        }

        #[test]
        fn preprocess_with_targets() {
            let xml = "<w:document><w:tc><w:p>{% for x in y %}</w:p></w:tc></w:document>";
            let options = Options {
                removal_targets: Some(["p"].iter().map(|s| s.to_string()).collect()),
                ..Default::default()
            };

            let result = preprocess(xml, Some(&options)).unwrap();
            // w:p should be marked for removal
            assert!(result.contains("<w:p _remove=\"true\">"));
            // w:tc should NOT be marked
            assert!(!result.contains("w:tc _remove"));
        }
    }
}
