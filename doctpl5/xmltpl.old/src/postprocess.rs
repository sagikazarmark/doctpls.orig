use crate::error::TemplateError;
use crate::xml_tree::XmlTree;

/// Post-process XML to remove elements marked with _remove="true"
pub fn postprocess(xml: &str) -> Result<String, TemplateError> {
    let mut tree = XmlTree::parse(xml)?;

    // Collect nodes to remove (can't modify while iterating)
    let to_remove: Vec<_> = tree
        .elements()
        .filter(|&e| tree.attribute(e, "_remove") == Some("true"))
        .collect();

    // Remove marked elements
    for node in to_remove {
        tree.remove(node);
    }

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
