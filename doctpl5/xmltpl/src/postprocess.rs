use crate::error::TemplateError;
use crate::xml_tree::{NodeId, XmlTree};

/// Post-process an XmlTree in place to remove elements marked with _remove="true".
/// This is the core postprocessing logic that operates directly on a tree.
#[allow(dead_code)] // Available for alternative pipelines that mutate the tree
pub fn postprocess_tree(tree: &mut XmlTree) {
    // Collect nodes to remove (can't modify while iterating)
    let to_remove: Vec<_> = tree
        .elements()
        .filter(|&e| tree.attribute(e, "_remove") == Some("true"))
        .collect();

    // Remove marked elements
    for node in to_remove {
        tree.remove(node);
    }
}

/// Check if a node should be removed (has _remove="true" attribute).
/// Used for filtered serialization.
pub fn should_remove(tree: &XmlTree, node: NodeId) -> bool {
    tree.attribute(node, "_remove") == Some("true")
}

/// Post-process XML to remove elements marked with _remove="true"
#[allow(dead_code)] // Available for standalone postprocessing use cases
pub fn postprocess(xml: &str) -> Result<String, TemplateError> {
    let mut tree = XmlTree::parse(xml)?;
    postprocess_tree(&mut tree);
    Ok(tree.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_marked_element() {
        let xml = r#"<root><item _remove="true">content</item><other>kept</other></root>"#;
        let result = postprocess(xml).unwrap();
        assert!(!result.contains("item"));
        assert!(result.contains("other"));
        assert!(result.contains("kept"));
    }

    #[test]
    fn preserves_unmarked_elements() {
        let xml = r"<root><item>content</item></root>";
        let result = postprocess(xml).unwrap();
        assert!(result.contains("item"));
        assert!(result.contains("content"));
    }

    #[test]
    fn removes_nested_marked_element() {
        let xml = r#"<root><wrapper _remove="true"><inner>text</inner></wrapper><other>kept</other></root>"#;
        let result = postprocess(xml).unwrap();
        assert!(!result.contains("wrapper"));
        assert!(!result.contains("inner"));
        assert!(result.contains("other"));
    }
}
