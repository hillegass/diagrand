//! Finds the documents the tests read. Used only by tests.
//!
//! Those under `corpus/` belong to this repository and are available
//! everywhere:
//!
//! - `features/`: well-formed documents, each exercising some features;
//! - `hostile/`: documents a careful reader must cope with;
//! - `legacy/`: documents in layouts Diagrand does not read yet.
//!
//! Those shipped inside OmniGraffle are its publisher's and are never copied
//! here: they are read in place where the application is installed, and tests
//! that want them skip where it is not.

use std::fs;
use std::path::{Path, PathBuf};

const EXTENSIONS: [&str; 3] = ["graffle", "gstencil", "gtemplate"];
const INSTALLED: &str = "/Applications/OmniGraffle.app/Contents";

/// The `corpus/` directory of this repository.
pub fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

/// One document of this repository's corpus, by its path below `corpus/`.
pub fn repository_document(name: &str) -> PathBuf {
    repository_root().join(name)
}

/// Every well-formed document in this repository's corpus, in name order.
/// A document kept on this machine only, under `corpus/local/`, which git
/// ignores: the copies of probes that carry OmniGraffle's own pictures of
/// its shapes and arrowheads. `None`, with a note, where there is no such
/// file, so that a test can pass without it.
pub fn local_document(name: &str) -> Option<PathBuf> {
    let path = repository_root().join("local").join(name);
    if path.exists() {
        Some(path)
    } else {
        eprintln!("corpus/local/{name} is not on this machine; skipping what needs it");
        None
    }
}

pub fn repository_documents() -> Vec<PathBuf> {
    let found = documents_below(&repository_root().join("features"));
    assert!(!found.is_empty(), "the corpus has gone missing");
    found
}

/// Every document in this repository's corpus that is there to be coped with.
pub fn hostile_documents() -> Vec<PathBuf> {
    let found = documents_below(&repository_root().join("hostile"));
    assert!(!found.is_empty(), "the hostile corpus has gone missing");
    found
}

/// Every document shipped inside the installed OmniGraffle, in name order.
/// Empty, with a note on standard error, where it is not installed.
pub fn installed_documents() -> Vec<PathBuf> {
    let found = documents_below(Path::new(INSTALLED));
    if found.is_empty() {
        eprintln!("OmniGraffle is not installed; skipping its documents");
    }
    found
}

/// Every document at or below a directory. A document may itself be a
/// directory (a package), which is not searched further.
fn documents_below(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_document = path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| EXTENSIONS.contains(&extension));
            if is_document {
                found.push(path);
            } else if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                pending.push(path);
            }
        }
    }
    found.sort();
    found
}
