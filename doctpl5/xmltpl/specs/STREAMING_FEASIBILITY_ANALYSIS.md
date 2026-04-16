# Streaming Parsing Feasibility Analysis for XML Template Engine

## Executive Summary

**Conclusion: True streaming parsing is NOT feasible** with the current template syntax design. The control-only element removal algorithm has fundamental requirements that necessitate full document knowledge before processing.

However, there are **optimization opportunities** to reduce memory usage and improve performance for large documents without changing the template syntax.

---

## Current Architecture

The engine uses a 3-phase pipeline with **2-4 full XML parses per render**:

```
Input XML → [Tag Merge*] → Preprocess → MiniJinja → Postprocess → Output
              parse          parse                      parse
              serialize      serialize                  serialize
```

### Key Data Structure: Full In-Memory DOM

```rust
// src/xml_tree.rs:43-47
pub struct XmlTree {
    nodes: Vec<XmlNode>,              // ALL nodes stored here
    root: Option<NodeId>,
    parents: HashMap<NodeId, NodeId>, // Parent tracking for every node
}
```

**Memory implications:**
- Entire document loaded into `Vec<XmlNode>`
- Every node ID tracked in parent HashMap
- Multiple complete string serializations between phases

---

## Why True Streaming Is NOT Feasible

### 1. Parent Chain Traversal Requirement

The removal algorithm in `preprocess.rs:47-67` walks UP the tree:

```rust
fn find_removal_target(node: NodeId, tree: &XmlTree) -> Option<NodeId> {
    let mut current = Some(node);
    while let Some(node_id) = current {
        if is_element_control_only(tree, node_id) {
            target = Some(node_id);
            current = tree.parent(node_id);  // ← Requires parent knowledge
        } else {
            break;
        }
    }
    target
}
```

**Problem**: In streaming, you only know about ancestors AFTER you've already passed them. You can't go back up.

### 2. Descendant Text Collection Requirement

Control-only detection in `xml_tree.rs:298-314` recursively collects ALL descendant text:

```rust
pub fn collect_all_text(&self, node: NodeId) -> String {
    let mut result = String::new();
    self.collect_text_recursive(node, &mut result);  // ← Visits all children
    result
}
```

**Problem**: You can't know if an element is control-only until you've seen ALL its descendants.

### 3. Pre-Marking Before Rendering

Elements must be marked with `_remove="true"` BEFORE MiniJinja rendering:

```
Template:  <_>{% for item in items %}</_>
                        ↓
Marked:    <_ _remove="true">{% for item in items %}</_>
                        ↓
Rendered:  <_ _remove="true"></_ repeated N times
                        ↓
Cleaned:   (removed)
```

**Problem**: The marking phase requires knowing the full tree structure to determine which elements are control-only ancestors.

### 4. Tag Merging (DOCX Support)

For Word documents, fragmented expressions like:
```xml
<w:r><w:t>{{</w:t></w:r>
<w:r><w:t>name}}</w:t></w:r>
```

Must be merged by examining ALL siblings in a paragraph.

**Problem**: Can't stream because you need to see all siblings before reassembly.

---

## Optimization Opportunities (Without True Streaming)

### Target Environments

The library needs to work in:
1. **Native Rust** - servers with filesystem access
2. **WASM/Cloudflare Workers** - no filesystem, memory constraints

### Option A: Single-Tree Pipeline (Recommended - High Impact)

**Current**: Parse → Serialize → Parse → Render → Parse → Serialize
**Optimized**: Parse → Preprocess in-place → Serialize → Render → Parse → Postprocess in-place → Serialize

Reduces from 2-4 parses to 2 parses by keeping the tree in memory between preprocess and serialize.

**Implementation**:
1. Modify `preprocess()` to return `XmlTree` instead of `String`
2. Add `to_string()` call only once before MiniJinja
3. Similarly for postprocess

**Estimated effort**: Low (interface changes only)
**Memory impact**: Same peak memory, fewer allocations
**WASM compatible**: Yes - works in all environments

### Option B: "Simple Mode" for Templates Without Control-Only Elements (Recommended)

For templates that don't use the `<_>{% ... %}</_>` pattern:

```rust
pub fn render_simple<S: Serialize>(&self, xml: &str, data: S) -> Result<String, TemplateError> {
    // Skip pre/post processing entirely
    self.render_template(xml, data)
}
```

**Estimated effort**: Very low
**Memory impact**: Eliminates 2 XML parses entirely
**WASM compatible**: Yes - ideal for Cloudflare Workers

### Option C: Streaming Serialization to Writer

Current `serialize()` builds a `Vec<u8>` in memory, then converts to String.

**Optimization**: Write directly to a `Write` trait object:

```rust
fn serialize_to<W: Write>(&self, writer: &mut W) -> Result<(), Error>
```

**Use cases**:
- **Native**: Write directly to file or network socket
- **Cloudflare**: Write to `Response` body stream (avoids buffering entire output)
- **In-memory**: Still works with `Vec<u8>` for string output

**Estimated effort**: Low
**Memory impact**: Reduces peak memory during output phase
**WASM compatible**: Yes - Cloudflare supports streaming responses

### Option D: Memory-Mapped Input (Native Only)

For very large input files on disk (native servers only):

```rust
#[cfg(not(target_arch = "wasm32"))]
use memmap2::Mmap;
```

**Estimated effort**: User-side change, feature-gated
**Memory impact**: OS manages paging for large files
**WASM compatible**: No - requires filesystem. Can be gated:

```toml
[features]
default = []
mmap = ["memmap2"]  # Only enable on native builds
```

### Option E: Chunk-Based Document Processing

For batch processing multiple documents:

```rust
pub fn render_batch<S: Serialize>(
    &self,
    templates: impl Iterator<Item = &str>,
    data: impl Iterator<Item = S>
) -> impl Iterator<Item = Result<String, TemplateError>>
```

Process documents one at a time, releasing memory between each.

**Estimated effort**: Medium
**Memory impact**: Caps memory at single-document size
**WASM compatible**: Yes

---

## Theoretical Alternative: Different Template Syntax

If you wanted true streaming (which would require spec changes), you'd need explicit markers:

```xml
<!-- Current (implicit removal) -->
<_>{% for item in items %}</_>
<item>{{ item.name }}</item>
<_>{% endfor %}</_>

<!-- Hypothetical streaming-friendly (explicit markers) -->
{% for item in items %}
<item>{{ item.name }}</item>
{% endfor %}
```

This would eliminate the need for control-only detection but would:
- Change the template syntax (breaking change)
- Lose the "valid XML" property of templates
- Require different post-processing for cleanup

**Not recommended** given the existing spec and implementation.

---

## Recommendation

### Implementation Plan

1. **Option A: Single-Tree Pipeline** - Reduces parsing from 4x to 2x, works in WASM
2. **Option C: Streaming Serialization** - Write to any `Write` impl, reduces peak memory
3. **Option D: Memory Mapping** - Feature-gated for native large file scenarios:
   ```toml
   [features]
   default = []
   mmap = ["memmap2"]
   ```

These optimizations reduce memory churn and improve performance without changing the template syntax or breaking the spec. Options A and C work in WASM; Option D is native-only.

---

## Files to Modify

| File | Change |
|------|--------|
| `src/engine.rs` | Modify `render()` to keep tree between phases |
| `src/preprocess.rs` | Return `XmlTree` instead of `String` |
| `src/postprocess.rs` | Accept `XmlTree`, return `XmlTree` |
| `src/xml_tree.rs` | Add streaming serialization method |
| `src/lib.rs` | Add `render_simple()` public API |

---

## Verification

After implementing optimizations:
1. Run existing test suite: `cargo test`
2. Add benchmark for large documents
3. Profile memory usage with `heaptrack` or similar
4. Compare before/after metrics
