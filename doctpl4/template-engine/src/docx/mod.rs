//! DOCX handling module.
//!
//! This module contains all the functionality for working with DOCX files:
//! - Archive extraction and repackaging
//! - XML normalization for fragmented expressions
//! - Pre-processing (normalize + mark control elements)
//! - Post-processing (remove marked elements + cleanup)

pub mod archive;
pub mod normalize;
pub mod postprocess;
pub mod preprocess;

pub use archive::DocxArchive;
pub use normalize::{
    contains_output_expressions, contains_template_markers, find_expressions, is_control_only,
    Expression, ExpressionKind,
};
pub use postprocess::postprocess;
pub use preprocess::preprocess;
