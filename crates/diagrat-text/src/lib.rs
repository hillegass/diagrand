//! Text in diagrams.
//!
//! OmniGraffle stores the text of a shape as a Cocoa RTF document inside a
//! plist string. For now this crate reads that RTF far enough to recover the
//! plain text and the fonts it names. Styled text, layout and editing come
//! later.

pub mod rtf;
