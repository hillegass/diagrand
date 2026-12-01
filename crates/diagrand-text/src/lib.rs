//! Text in diagrams.
//!
//! OmniGraffle stores the text of a shape as a Cocoa RTF document inside a
//! plist string. This crate takes it from there to glyphs in three steps,
//! each usable alone:
//!
//! - [`rtf`] reads the RTF, either for its plain text and font names or for
//!   the styles as well;
//! - [`attributed`] is the styled text itself, Diagrand's own model;
//! - [`layout`] sets an attributed text in lines with Parley and hands back
//!   positioned glyphs that a renderer can draw without knowing Parley.
//!
//! Nothing here needs a window or a GPU. Writing RTF and editing come later.

pub mod attributed;
pub mod layout;
pub mod rtf;
pub mod rtf_write;
pub mod shape;
