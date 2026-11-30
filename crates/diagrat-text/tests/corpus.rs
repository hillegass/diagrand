//! Reads the text of every shape in the corpus.

use std::path::Path;

use diagrat_corpus::{installed_documents, repository_documents};
use diagrat_format::graffle::read_graffle_file;
use diagrat_model::Document;
use diagrat_text::rtf;

/// Reads every text and note in a document. Returns how many there were.
fn read_all(path: &Path) -> usize {
    let file = read_graffle_file(path).unwrap();
    let document = Document::from_plist(&file.data).unwrap().document;
    let mut texts = 0;
    for canvas in &document.canvases {
        canvas.walk(|graphic, _| {
            let text = graphic
                .as_shape()
                .and_then(|shape| shape.text.rtf.as_deref());
            for source in [text, graphic.notes.as_deref()].into_iter().flatten() {
                let plain = rtf::read(source);
                let place = format!("{} #{}", path.display(), graphic.id);
                assert!(!plain.truncated, "{place}");
                assert!(!plain.fonts.is_empty(), "{place}: no fonts in {source:?}");
                // No sample has a brace or a backslash in its text, so one in
                // the output means markup has leaked through.
                assert!(
                    !plain.text.contains(['{', '}', '\\']),
                    "{place}: {:?} from {source:?}",
                    plain.text
                );
                assert!(
                    !plain
                        .text
                        .contains(|c: char| c.is_control() && c != '\n' && c != '\t'),
                    "{place}: {:?}",
                    plain.text
                );
                texts += 1;
            }
        });
    }
    texts
}

#[test]
fn every_text_in_the_corpus_reads_cleanly() {
    let mut found = repository_documents();
    found.extend(installed_documents());
    let texts: usize = found.iter().map(|path| read_all(path)).sum();
    eprintln!("read {texts} texts from {} documents", found.len());
}
