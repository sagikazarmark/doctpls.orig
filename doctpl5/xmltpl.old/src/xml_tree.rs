use crate::error::TemplateError;
use quick_xml::events::{BytesCData, BytesDecl, BytesEnd, BytesPI, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};
use std::collections::HashMap;
use std::fmt::{self, Display, Write as FmtWrite};
use std::io::Cursor;

/// A node identifier in the XML tree
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub(crate) usize);

impl NodeId {
    /// Create a new NodeId (primarily for testing)
    #[cfg(test)]
    pub fn new(id: usize) -> Self {
        Self(id)
    }
}

/// Types of nodes in the XML tree
#[derive(Debug, Clone)]
pub enum XmlNode {
    /// XML declaration (<?xml ...?>)
    Declaration(String),
    /// Element node with tag name and attributes
    Element {
        name: String,
        attributes: Vec<(String, String)>,
        children: Vec<NodeId>,
    },
    /// Text content
    Text(String),
    /// CDATA section
    CData(String),
    /// Comment
    Comment(String),
    /// Processing instruction
    ProcessingInstruction(String),
}

/// A simple XML tree structure for manipulation
#[derive(Debug)]
pub struct XmlTree {
    nodes: Vec<XmlNode>,
    root: Option<NodeId>,
    parents: HashMap<NodeId, NodeId>,
}

impl XmlTree {
    /// Parse XML string into a tree structure
    #[allow(clippy::too_many_lines)] // Event handling requires comprehensive matching
    pub fn parse(xml: &str) -> Result<Self, TemplateError> {
        let mut tree = Self {
            nodes: Vec::new(),
            root: None,
            parents: HashMap::new(),
        };

        let mut reader = Reader::from_str(xml);
        let mut element_stack: Vec<NodeId> = Vec::new();
        let mut text_buffer = String::new();

        // Helper to flush accumulated text
        let flush_text = |tree: &mut Self, buffer: &mut String, stack: &[NodeId]| {
            if !buffer.is_empty() {
                let node_id = tree.add_node(XmlNode::Text(std::mem::take(buffer)));
                if let Some(&parent_id) = stack.last() {
                    tree.add_child(parent_id, node_id);
                }
            }
        };

        loop {
            match reader.read_event() {
                Ok(Event::Decl(decl)) => {
                    flush_text(&mut tree, &mut text_buffer, &element_stack);
                    let decl_str = Self::decl_to_string(&decl)?;
                    tree.add_node(XmlNode::Declaration(decl_str));
                }
                Ok(Event::Start(e)) => {
                    flush_text(&mut tree, &mut text_buffer, &element_stack);
                    let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                    let attributes = Self::parse_attributes(&e)?;

                    let node_id = tree.add_node(XmlNode::Element {
                        name,
                        attributes,
                        children: Vec::new(),
                    });

                    if let Some(&parent_id) = element_stack.last() {
                        tree.add_child(parent_id, node_id);
                    } else if tree.root.is_none() {
                        tree.root = Some(node_id);
                    }

                    element_stack.push(node_id);
                }
                Ok(Event::End(_)) => {
                    flush_text(&mut tree, &mut text_buffer, &element_stack);
                    element_stack.pop();
                }
                Ok(Event::Empty(e)) => {
                    flush_text(&mut tree, &mut text_buffer, &element_stack);
                    let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                    let attributes = Self::parse_attributes(&e)?;

                    let node_id = tree.add_node(XmlNode::Element {
                        name,
                        attributes,
                        children: Vec::new(),
                    });

                    if let Some(&parent_id) = element_stack.last() {
                        tree.add_child(parent_id, node_id);
                    } else if tree.root.is_none() {
                        tree.root = Some(node_id);
                    }
                }
                Ok(Event::Text(e)) => {
                    // Accumulate text content
                    text_buffer.push_str(&String::from_utf8_lossy(&e));
                }
                Ok(Event::GeneralRef(e)) => {
                    // Handle entity references like &lt; &gt; &amp; &quot; &apos;
                    // Also handle numeric references like &#x27; &#39;
                    let entity = String::from_utf8_lossy(&e);
                    let decoded = match entity.as_ref() {
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "amp" => Some('&'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        other if other.starts_with("#x") || other.starts_with("#X") => {
                            // Hex numeric entity like #x27
                            u32::from_str_radix(&other[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
                        }
                        other if other.starts_with('#') => {
                            // Decimal numeric entity like #39
                            other[1..].parse::<u32>().ok().and_then(char::from_u32)
                        }
                        _ => None,
                    };

                    if let Some(c) = decoded {
                        text_buffer.push(c);
                    } else {
                        // Unknown entity - preserve as-is
                        text_buffer.push('&');
                        text_buffer.push_str(&entity);
                        text_buffer.push(';');
                    }
                }
                Ok(Event::CData(e)) => {
                    flush_text(&mut tree, &mut text_buffer, &element_stack);
                    let text = String::from_utf8_lossy(&e).to_string();
                    let node_id = tree.add_node(XmlNode::CData(text));
                    if let Some(&parent_id) = element_stack.last() {
                        tree.add_child(parent_id, node_id);
                    }
                }
                Ok(Event::Comment(e)) => {
                    flush_text(&mut tree, &mut text_buffer, &element_stack);
                    let text = String::from_utf8_lossy(&e).to_string();
                    let node_id = tree.add_node(XmlNode::Comment(text));
                    if let Some(&parent_id) = element_stack.last() {
                        tree.add_child(parent_id, node_id);
                    }
                }
                Ok(Event::PI(e)) => {
                    flush_text(&mut tree, &mut text_buffer, &element_stack);
                    let text = String::from_utf8_lossy(&e).to_string();
                    let node_id = tree.add_node(XmlNode::ProcessingInstruction(text));
                    if let Some(&parent_id) = element_stack.last() {
                        tree.add_child(parent_id, node_id);
                    }
                }
                Ok(Event::Eof) => {
                    flush_text(&mut tree, &mut text_buffer, &element_stack);
                    break;
                }
                Err(e) => {
                    return Err(TemplateError::XmlParse {
                        message: format!("Error at position {}: {}", reader.error_position(), e),
                    });
                }
                _ => {}
            }
        }

        Ok(tree)
    }

    fn decl_to_string(decl: &BytesDecl) -> Result<String, TemplateError> {
        let version = decl.version().map_err(|e| TemplateError::XmlParse {
            message: e.to_string(),
        })?;
        let version_str = String::from_utf8_lossy(&version);

        let mut result = format!("version=\"{version_str}\"");

        if let Some(encoding) = decl.encoding() {
            let encoding = encoding.map_err(|e| TemplateError::XmlParse {
                message: e.to_string(),
            })?;
            let _ = write!(
                result,
                " encoding=\"{}\"",
                String::from_utf8_lossy(&encoding)
            );
        }

        if let Some(standalone) = decl.standalone() {
            let standalone = standalone.map_err(|e| TemplateError::XmlParse {
                message: e.to_string(),
            })?;
            let _ = write!(
                result,
                " standalone=\"{}\"",
                String::from_utf8_lossy(&standalone)
            );
        }

        Ok(result)
    }

    fn parse_attributes(e: &BytesStart) -> Result<Vec<(String, String)>, TemplateError> {
        let mut attributes = Vec::new();
        for attr in e.attributes() {
            let attr = attr.map_err(|e| TemplateError::XmlParse {
                message: e.to_string(),
            })?;
            let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
            let value = attr.unescape_value().map_err(|e| TemplateError::XmlParse {
                message: e.to_string(),
            })?;
            attributes.push((key, value.to_string()));
        }
        Ok(attributes)
    }

    fn add_node(&mut self, node: XmlNode) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    fn add_child(&mut self, parent: NodeId, child: NodeId) {
        self.parents.insert(child, parent);
        if let Some(XmlNode::Element { children, .. }) = self.nodes.get_mut(parent.0) {
            children.push(child);
        }
    }

    /// Get the parent of a node
    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        self.parents.get(&node).copied()
    }

    /// Check if a node is the root element
    pub fn is_root(&self, node: NodeId) -> bool {
        self.root == Some(node)
    }

    /// Get a node by ID
    #[allow(dead_code)] // Public API for tree inspection
    pub fn get(&self, node: NodeId) -> Option<&XmlNode> {
        self.nodes.get(node.0)
    }

    /// Set an attribute on an element
    pub fn set_attribute(&mut self, node: NodeId, key: &str, value: &str) {
        if let Some(XmlNode::Element { attributes, .. }) = self.nodes.get_mut(node.0) {
            // Check if attribute exists and update, otherwise add
            if let Some(attr) = attributes.iter_mut().find(|(k, _)| k == key) {
                attr.1 = value.to_string();
            } else {
                attributes.push((key.to_string(), value.to_string()));
            }
        }
    }

    /// Get an attribute value from an element
    pub fn attribute(&self, node: NodeId, key: &str) -> Option<&str> {
        if let Some(XmlNode::Element { attributes, .. }) = self.nodes.get(node.0) {
            attributes
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        } else {
            None
        }
    }

    /// Collect all text content from an element and its descendants
    pub fn collect_all_text(&self, node: NodeId) -> String {
        let mut result = String::new();
        self.collect_text_recursive(node, &mut result);
        result
    }

    fn collect_text_recursive(&self, node: NodeId, result: &mut String) {
        match self.nodes.get(node.0) {
            Some(XmlNode::Text(text) | XmlNode::CData(text)) => result.push_str(text),
            Some(XmlNode::Element { children, .. }) => {
                for &child in children {
                    self.collect_text_recursive(child, result);
                }
            }
            _ => {}
        }
    }

    /// Iterate over all element nodes
    pub fn elements(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, node)| matches!(node, XmlNode::Element { .. }).then_some(NodeId(i)))
    }

    /// Iterate over all text nodes
    pub fn text_nodes(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, node)| matches!(node, XmlNode::Text(_)).then_some(NodeId(i)))
    }

    /// Get text content of a text node
    pub fn text_content(&self, node: NodeId) -> Option<&str> {
        match self.nodes.get(node.0) {
            Some(XmlNode::Text(text) | XmlNode::CData(text)) => Some(text),
            _ => None,
        }
    }

    /// Set text content of a text node
    pub fn set_text_content(&mut self, node: NodeId, content: String) {
        if let Some(XmlNode::Text(text)) = self.nodes.get_mut(node.0) {
            *text = content;
        }
    }

    /// Get the root node ID
    #[allow(dead_code)]
    pub fn root(&self) -> Option<NodeId> {
        self.root
    }

    /// Remove a node and all its descendants
    pub fn remove(&mut self, node: NodeId) {
        // Remove from parent's children list
        if let Some(parent_id) = self.parents.get(&node).copied() {
            if let Some(XmlNode::Element { children, .. }) = self.nodes.get_mut(parent_id.0) {
                children.retain(|&c| c != node);
            }
        }
        // Mark the node as removed by replacing it with an empty text node
        // We can't actually remove it because that would invalidate other NodeIds
        if let Some(n) = self.nodes.get_mut(node.0) {
            *n = XmlNode::Text(String::new());
        }
    }

    /// Serialize the tree back to XML string (internal implementation)
    fn serialize(&self) -> String {
        let mut writer = Writer::new(Cursor::new(Vec::new()));

        // Write declaration if present
        for node in &self.nodes {
            if let XmlNode::Declaration(decl) = node {
                let _ = writer.write_event(Event::Decl(BytesDecl::new(
                    Self::extract_version(decl),
                    Self::extract_encoding(decl),
                    Self::extract_standalone(decl),
                )));
                break;
            }
        }

        // Write the root element and its descendants
        if let Some(root) = self.root {
            self.write_node(&mut writer, root);
        }

        String::from_utf8(writer.into_inner().into_inner()).unwrap_or_default()
    }

    fn extract_version(decl: &str) -> &str {
        decl.split("version=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or("1.0")
    }

    fn extract_encoding(decl: &str) -> Option<&str> {
        decl.split("encoding=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
    }

    fn extract_standalone(decl: &str) -> Option<&str> {
        decl.split("standalone=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
    }

    /// Escape XML special characters while preserving template syntax
    /// Content inside {{ }} and {% %} is NOT escaped to preserve `MiniJinja` syntax
    /// For text content: only escape <, >, &
    fn escape_preserving_templates(text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();

        while let Some(c) = chars.next() {
            // Check for template delimiters
            if c == '{' {
                if let Some(&next) = chars.peek() {
                    if next == '{' || next == '%' {
                        // Found {{ or {% - copy until closing delimiter
                        let closing = if next == '{' { "}}" } else { "%}" };
                        result.push(c);
                        result.push(chars.next().unwrap()); // consume the { or %

                        // Copy until closing delimiter
                        let mut found_close = false;
                        while let Some(c) = chars.next() {
                            result.push(c);
                            if c == closing.chars().next().unwrap() {
                                if let Some(&nc) = chars.peek() {
                                    if nc == closing.chars().nth(1).unwrap() {
                                        result.push(chars.next().unwrap());
                                        found_close = true;
                                        break;
                                    }
                                }
                            }
                        }
                        if !found_close {
                            // Unclosed delimiter - already added all remaining chars
                        }
                        continue;
                    }
                }
            }

            // Normal character - escape if needed for XML
            // In text content: only <, >, & need escaping
            match c {
                '<' => result.push_str("&lt;"),
                '>' => result.push_str("&gt;"),
                '&' => result.push_str("&amp;"),
                _ => result.push(c),
            }
        }

        result
    }

    fn write_node(&self, writer: &mut Writer<Cursor<Vec<u8>>>, node: NodeId) {
        match self.nodes.get(node.0) {
            Some(XmlNode::Element {
                name,
                attributes,
                children,
            }) => {
                let mut elem = BytesStart::new(name.as_str());
                for (key, value) in attributes {
                    // Let quick-xml handle attribute value escaping
                    elem.push_attribute((key.as_str(), value.as_str()));
                }

                if children.is_empty() {
                    let _ = writer.write_event(Event::Empty(elem));
                } else {
                    let _ = writer.write_event(Event::Start(elem));
                    for &child in children {
                        self.write_node(writer, child);
                    }
                    let _ = writer.write_event(Event::End(BytesEnd::new(name.as_str())));
                }
            }
            Some(XmlNode::Text(text)) => {
                if !text.is_empty() {
                    // Use from_escaped to avoid double-escaping template syntax
                    // We manually escape only the parts outside template delimiters
                    let escaped = Self::escape_preserving_templates(text);
                    let _ =
                        writer.write_event(Event::Text(BytesText::from_escaped(escaped.as_str())));
                }
            }
            Some(XmlNode::CData(text)) => {
                let _ = writer.write_event(Event::CData(BytesCData::new(text)));
            }
            Some(XmlNode::Comment(text)) => {
                // Use from_escaped to preserve comment content literally without escaping
                let _ = writer.write_event(Event::Comment(BytesText::from_escaped(text)));
            }
            Some(XmlNode::ProcessingInstruction(text)) => {
                let _ = writer.write_event(Event::PI(BytesPI::new(text)));
            }
            _ => {}
        }
    }
}

impl Display for XmlTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.serialize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_element() {
        let xml = "<root>hello</root>";
        let tree = XmlTree::parse(xml).unwrap();
        assert!(tree.root.is_some());
    }

    #[test]
    fn parse_nested_elements() {
        let xml = "<root><child>text</child></root>";
        let tree = XmlTree::parse(xml).unwrap();
        let root = tree.root.unwrap();
        if let Some(XmlNode::Element { children, .. }) = tree.get(root) {
            assert_eq!(children.len(), 1);
        }
    }

    #[test]
    fn collect_text_content() {
        let xml = "<root><a>hello</a><b> world</b></root>";
        let tree = XmlTree::parse(xml).unwrap();
        let text = tree.collect_all_text(tree.root.unwrap());
        assert_eq!(text, "hello world");
    }

    #[test]
    fn set_and_get_attribute() {
        let xml = "<root></root>";
        let mut tree = XmlTree::parse(xml).unwrap();
        let root = tree.root.unwrap();
        tree.set_attribute(root, "test", "value");
        assert_eq!(tree.attribute(root, "test"), Some("value"));
    }
}

#[cfg(test)]
mod debug_tests {
    use super::*;

    #[test]
    fn test_escape_preserving_templates() {
        let text = "<script>alert('xss')</script>";
        let escaped = XmlTree::escape_preserving_templates(text);
        println!("Input: {text}");
        println!("Escaped: {escaped}");
        // In XML text content, only <, >, & need escaping. Single quotes don't need escaping.
        assert_eq!(escaped, "&lt;script&gt;alert('xss')&lt;/script&gt;");
    }

    #[test]
    fn test_roundtrip_special_chars() {
        let xml = "<root><text>Hello</text></root>";
        let tree = XmlTree::parse(xml).unwrap();
        let output = tree.to_string();
        println!("Input: {xml}");
        println!("Output: {output}");
    }

    #[test]
    fn test_text_with_special_chars() {
        // Simulate what happens after MiniJinja renders escaped content
        // MiniJinja outputs: &lt;script&gt;...
        // quick-xml parses this and unescapes to: <script>...
        // We need to re-escape when serializing

        let xml = "<root><text>&lt;script&gt;test&lt;/script&gt;</text></root>";
        let tree = XmlTree::parse(xml).unwrap();

        // Check what text content we have
        for node_id in tree.text_nodes() {
            if let Some(text) = tree.text_content(node_id) {
                println!("Parsed text content: {text:?}");
            }
        }

        let output = tree.to_string();
        println!("Input XML: {xml}");
        println!("Output XML: {output}");

        // The output should have the escaped entities preserved
        assert!(output.contains("&lt;script&gt;"));
    }
}

#[cfg(test)]
mod parse_debug_tests {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    #[test]
    fn debug_quick_xml_parsing() {
        let xml = "<root><text>&lt;script&gt;test&lt;/script&gt;</text></root>";
        let mut reader = Reader::from_str(xml);

        println!("Parsing XML: {xml}");
        loop {
            match reader.read_event() {
                Ok(Event::Start(e)) => {
                    println!("Start: {:?}", String::from_utf8_lossy(e.name().as_ref()));
                }
                Ok(Event::End(e)) => {
                    println!("End: {:?}", String::from_utf8_lossy(e.name().as_ref()));
                }
                Ok(Event::Text(e)) => {
                    let raw = String::from_utf8_lossy(&e);
                    println!("Text (raw bytes): {raw:?}");
                }
                Ok(Event::Eof) => break,
                Ok(other) => {
                    println!("Other event: {other:?}");
                }
                Err(e) => {
                    println!("Error: {e:?}");
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod numeric_entity_tests {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    #[test]
    fn debug_numeric_entities() {
        let xml = "<root><text>hello&#x27;world&#x2f;test</text></root>";
        let mut reader = Reader::from_str(xml);

        println!("Parsing XML: {xml}");
        loop {
            match reader.read_event() {
                Ok(Event::Start(e)) => {
                    println!("Start: {:?}", String::from_utf8_lossy(e.name().as_ref()));
                }
                Ok(Event::End(e)) => {
                    println!("End: {:?}", String::from_utf8_lossy(e.name().as_ref()));
                }
                Ok(Event::Text(e)) => {
                    let raw = String::from_utf8_lossy(&e);
                    println!("Text: {raw:?}");
                }
                Ok(Event::GeneralRef(e)) => {
                    let entity = String::from_utf8_lossy(&e);
                    println!("GeneralRef: {entity:?}");
                }
                Ok(Event::Eof) => break,
                Ok(other) => {
                    println!("Other: {other:?}");
                }
                Err(e) => {
                    println!("Error: {e:?}");
                    break;
                }
            }
        }
    }
}
