//! HTML format processor

/// HTML processor - mostly passthrough since HTML is direct text
pub struct HtmlProcessor;

impl HtmlProcessor {
    pub fn new() -> Self {
        Self
    }
}

impl Default for HtmlProcessor {
    fn default() -> Self {
        Self::new()
    }
}
