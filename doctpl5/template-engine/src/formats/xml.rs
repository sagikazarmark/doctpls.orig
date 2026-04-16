//! XML format processor

/// XML processor - mostly passthrough since XML is direct text
pub struct XmlProcessor;

impl XmlProcessor {
    pub fn new() -> Self {
        Self
    }
}

impl Default for XmlProcessor {
    fn default() -> Self {
        Self::new()
    }
}
