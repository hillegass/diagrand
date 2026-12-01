//! Property lists and the container forms of OmniGraffle documents.
//!
//! This is the bottom layer of Diagrand: it turns bytes into [`plist_io::Value`]
//! trees and back, and knows how a document is packed on disk. It knows nothing
//! about what the keys of a document mean; that is `diagrand-model`.

pub mod graffle;
pub mod plist_io;

/// The root of this repository's `corpus/` directory, for tests.
#[cfg(test)]
pub(crate) fn corpus(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus")
        .join(name)
}
