//! Turning an edited document back into a file.

use diagrand_format::graffle::GraffleFile;
use diagrand_format::plist_io::Value;
use diagrand_model::Document;

/// The names under which a container holds a picture of its document. The
/// two under `QuickLook` are what older packages hold (unconfirmed by
/// OmniGraffle: no package it saved has been looked at).
const PREVIEWS: [&str; 4] = [
    "preview.jpeg",
    "preview.jpg",
    "QuickLook/Preview.pdf",
    "QuickLook/Thumbnail.jpg",
];

/// The key under which a flat document holds a picture of itself.
const FLAT_PREVIEW: &str = "!Preview";

/// The file that holds a document, given the file it was read from: the
/// same container, the same images, the document as it now stands.
///
/// A file may carry a picture of the document as it was when OmniGraffle
/// saved it. If the document has changed, that picture is of something else
/// now, and is left out: no picture is better than a wrong one. A document
/// that has not changed is written back exactly as it was read.
pub fn file_for(original: &GraffleFile, document: &Document) -> GraffleFile {
    let mut data = document.to_plist();
    let mut resources = original.resources.clone();
    if data != original.data {
        if let Some(root) = data.as_dictionary_mut() {
            root.remove(FLAT_PREVIEW);
        }
        for name in PREVIEWS {
            resources.remove(name);
        }
    }
    GraffleFile {
        data,
        resources,
        form: original.form,
    }
}

/// Whether a file's document differs from the one it was read from.
pub fn differs(original: &GraffleFile, document: &Document) -> bool {
    let data: Value = document.to_plist();
    data != original.data
}
