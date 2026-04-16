# Missing Features in xml-template Library

This document identifies features that were needed for the full doctpl implementation but are either missing or could be improved in the xml-template library.

## Currently Available in xml-template

The xml-template library provides:
- ✅ Generic XML template rendering
- ✅ Tag merging for fragmented expressions (configurable for Word DOCX)
- ✅ Automatic removal of control-only elements
- ✅ MiniJinja integration for template syntax
- ✅ Configurable passthrough elements for bookmarks/comments
- ✅ Formatting strategy options (KeepFirst, KeepOpener, RemoveAll)

## Missing Features / Improvement Suggestions

### 1. **No Missing Critical Features**

The xml-template library is well-designed and provides all the core XML templating functionality needed. The separation of concerns is excellent:
- xml-template handles: XML parsing, tag merging, control-only detection, element removal
- MiniJinja handles: template syntax, expressions, filters, control flow
- doctpl (this project) handles: DOCX ZIP archive management, format detection, CLI

### 2. **Potential Enhancements** (Nice to Have)

#### 2.1 Direct DOCX Support (Optional)
The library is intentionally generic XML-focused. Adding optional DOCX support would require:
- ZIP archive handling
- Multiple file processing (document.xml, headers, footers)
- File path filtering

**Recommendation**: Keep DOCX support in a separate crate (like this doctpl implementation) to maintain library simplicity.

#### 2.2 Streaming XML Processing
For very large documents (>10MB), streaming XML parsing could improve memory usage.

**Current State**: The library uses quick-xml with full document parsing.
**Potential Enhancement**: Add an optional streaming mode for large documents.

#### 2.3 Configurable Removal Target Elements
The library detects control-only elements and finds the topmost ancestor to remove. Adding configuration for which element types are valid removal targets could help with edge cases.

**Example**: In DOCX, only `<w:tr>` (table rows) and `<w:p>` (paragraphs) should be removed, never `<w:tc>` (table cells).

**Current State**: The library handles this reasonably well with its topmost-ancestor algorithm.

#### 2.4 Error Location Reporting
When template errors occur, providing the XML context (surrounding text, element path) would help debugging.

**Current State**: Errors report MiniJinja's error messages.
**Potential Enhancement**: Wrap errors with XML context information.

### 3. **Well-Designed Aspects**

The following design decisions in xml-template are excellent:

1. **User-Provided MiniJinja Environment**: Allows consumers to configure filters, globals, and auto-escape behavior.

2. **Optional Tag Merging**: Not all XML needs tag merging; making it opt-in is correct.

3. **Passthrough Elements**: Supporting bookmarks, comments, and other structural elements that can appear mid-expression.

4. **Three-Phase Pipeline**: Preprocess → Render → Postprocess is clean and testable.

5. **TagMergingConfig Builder Pattern**: Easy configuration with sensible defaults.

## Conclusion

The xml-template library is well-suited for document template processing. No critical features are missing. The suggestions above are enhancements that could be added in future versions but are not blockers for production use.

The doctpl project successfully uses xml-template for its core templating needs, demonstrating that the library API is well-designed and sufficient for real-world document processing applications.
