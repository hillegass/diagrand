//! Reads and sets the text of every shape in the corpus.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use diagrand_corpus::{hostile_documents, installed_documents, repository_documents};
use diagrand_format::graffle::read_graffle_file;
use diagrand_model::Document;
use diagrand_text::attributed::{AttributedText, CharacterAttributes, ParagraphAttributes};
use diagrand_text::layout::{Fonts, LayoutOptions};
use diagrand_text::rtf;
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

/// Reads a text again with its styles, and checks that they describe the
/// same text and hold together.
fn check_styles(source: &str, plain: &rtf::Plain, place: &str) {
    let rich = rtf::read_attributed(source);
    assert!(!rich.truncated, "{place}");
    assert_eq!(rich.fonts, plain.fonts, "{place}");
    let attributed = &rich.attributed;
    let text = &attributed.text;
    assert_eq!(text, &plain.text, "{place}");

    // The runs cover the text exactly, each between characters.
    let mut at = 0;
    for run in &attributed.runs {
        assert_eq!(run.range.start, at, "{place}");
        assert!(run.range.end > at, "{place}: an empty run");
        assert!(text.is_char_boundary(run.range.end), "{place}");
        at = run.range.end;

        if let Some(size) = run.attributes.size {
            assert!(size.is_finite() && size > 0.0, "{place}: size {size}");
        }
        if let Some(font) = &run.attributes.font {
            assert!(rich.fonts.contains(font), "{place}: font {font:?}");
        }
    }
    assert_eq!(at, text.len(), "{place}");
    // No sample leaves its text without a font or a size.
    for run in &attributed.runs {
        assert!(run.attributes.font.is_some(), "{place}: {source:?}");
        assert!(run.attributes.size.is_some(), "{place}: {source:?}");
    }

    // So do the paragraphs, each ending after its line break.
    let mut at = 0;
    let last = attributed.paragraphs.len() - 1;
    for (index, paragraph) in attributed.paragraphs.iter().enumerate() {
        assert_eq!(paragraph.range.start, at, "{place}");
        assert!(text.is_char_boundary(paragraph.range.end), "{place}");
        let body = &text[paragraph.range.clone()];
        assert_eq!(body.ends_with('\n'), index < last, "{place}: {body:?}");
        assert_eq!(body.matches('\n').count(), usize::from(index < last));
        at = paragraph.range.end;
    }
    assert_eq!(at, text.len(), "{place}");

    assert!(attributed.is_consistent(), "{place}");
}

/// The RTF of every text and note in a document, each with where it is.
fn texts_of(path: &Path) -> Vec<(String, String)> {
    let file = read_graffle_file(path).unwrap();
    let document = Document::from_plist(&file.data).unwrap().document;
    let mut texts = Vec::new();
    for canvas in &document.canvases {
        canvas.walk(|graphic, _| {
            let text = graphic
                .as_shape()
                .and_then(|shape| shape.text.rtf.as_deref());
            for source in [text, graphic.notes.as_deref()].into_iter().flatten() {
                let place = format!("{} #{}", path.display(), graphic.id);
                texts.push((place, source.to_owned()));
            }
        });
    }
    texts
}

/// The RTF of every text and note in the corpus, each with where it is.
fn every_text() -> Vec<(String, String)> {
    let mut found = repository_documents();
    found.extend(installed_documents());
    let texts: Vec<_> = found.iter().flat_map(|path| texts_of(path)).collect();
    eprintln!("{} texts in {} documents", texts.len(), found.len());
    texts
}

#[test]
fn every_text_in_the_corpus_reads_cleanly() {
    for (place, source) in every_text() {
        let plain = rtf::read(&source);
        assert!(!plain.truncated, "{place}");
        assert!(!plain.fonts.is_empty(), "{place}: no fonts in {source:?}");
        // A brace or a backslash in the words is written escaped, so
        // the output has as many of each as the source has escaped: any
        // more means markup has leaked through. (`flowchart.graffle` was
        // the first sample with a backslash in its words.)
        for mark in ['{', '}', '\\'] {
            let escaped = source.matches(&format!("\\{mark}")).count();
            assert_eq!(
                plain.text.matches(mark).count(),
                escaped,
                "{place}: {:?} from {source:?}",
                plain.text
            );
        }
        assert!(
            !plain
                .text
                .contains(|c: char| c.is_control() && c != '\n' && c != '\t'),
            "{place}: {:?}",
            plain.text
        );
        check_styles(&source, &plain, &place);
    }
}

/// Every text, read with its styles, written with them and read again,
/// comes back the same: so editing one property of a text can keep the
/// rest of its styles. OmniGraffle's own documents are among them where it
/// is installed; the hostile ones too.
#[test]
fn every_text_in_the_corpus_is_written_with_all_its_styles() {
    let mut texts = every_text();
    texts.extend(hostile_documents().iter().flat_map(|path| texts_of(path)));
    let mut several = 0;
    for (place, source) in &texts {
        let read = rtf::read_attributed(source).attributed;
        several += usize::from(read.runs.len() > 1);
        let written = diagrand_text::rtf_write::write_attributed(&read);
        assert!(written.is_ascii(), "{place}");
        let again = rtf::read_attributed(&written);
        assert!(!again.truncated, "{place}");
        assert_eq!(again.attributed, read, "{place}: {written}");
    }
    eprintln!(
        "{} texts written again, {several} of several styles",
        texts.len()
    );
}

/// Sets every text, wrapped and not, with whatever fonts this machine has.
/// What comes out depends on those fonts, so this checks only what holds for
/// any: that nothing panics, and that the lines account for the whole text.
#[test]
fn every_text_in_the_corpus_can_be_set() {
    let mut fonts = Fonts::system();
    let mut substituted = BTreeSet::new();
    for (place, source) in every_text() {
        let text = rtf::read_attributed(&source).attributed;
        for max_width in [None, Some(120.0)] {
            let options = LayoutOptions {
                max_width,
                ..LayoutOptions::default()
            };
            let layout = fonts.layout(&text, &options);
            assert!(layout.width.is_finite() && layout.height > 0.0, "{place}");
            let mut at = 0;
            for line in &layout.lines {
                assert_eq!(line.range.start, at, "{place}");
                assert!(line.bottom > line.top, "{place}: {line:?}");
                at = line.range.end;
            }
            assert_eq!(at, text.text.len(), "{place}");
            // Text that has anything to draw draws something.
            let drawn = text.text.chars().any(|c| !c.is_whitespace());
            assert!(!drawn || !layout.runs.is_empty(), "{place}: {source:?}");
            for run in &layout.runs {
                assert!(!run.glyphs.is_empty() && run.size > 0.0, "{place}");
                assert!(text.text.contains(&run.text), "{place}: {:?}", run.text);
            }
            for substitution in layout.substitutions {
                substituted.insert((substitution.requested, substitution.family));
            }
        }
    }
    for (requested, family) in substituted {
        eprintln!("{requested} is not here, and was set in {family}");
    }
}

/// The hostile documents hold text made to trip a careless reader: control
/// characters, characters that reorder text, and the like.
#[test]
fn hostile_text_is_read_and_set() {
    let mut fonts = Fonts::system();
    let mut texts = 0;
    for path in hostile_documents() {
        for (place, source) in texts_of(&path) {
            let rich = rtf::read_attributed(&source);
            assert!(rich.attributed.is_consistent(), "{place}");
            assert_eq!(rich.attributed.text, rtf::read(&source).text, "{place}");
            for max_width in [None, Some(40.0)] {
                let options = LayoutOptions {
                    max_width,
                    ..LayoutOptions::default()
                };
                let layout = fonts.layout(&rich.attributed, &options);
                let end = layout.lines.last().map(|line| line.range.end);
                assert_eq!(end, Some(rich.attributed.text.len()), "{place}");
            }
            texts += 1;
        }
    }
    assert!(texts > 0, "the hostile documents have no text");
}

/// Run with `--ignored --nocapture` to see what each font the corpus names
/// comes to on this machine: the family and the face that draw it. `differs`
/// marks a font that was found and yet drawn in another face, which happens
/// honestly when the font has no glyphs for the two letters tried.
#[test]
#[ignore = "a report, not a test"]
fn report_the_fonts_of_the_corpus() {
    let mut names = BTreeMap::new();
    for (_, source) in every_text() {
        for run in rtf::read_attributed(&source).attributed.runs {
            *names.entry(run.attributes.font).or_insert(0) += 1;
        }
    }
    let mut fonts = Fonts::system();
    for (name, runs) in names {
        let text = AttributedText::uniform(
            "Hx",
            CharacterAttributes {
                font: name.clone(),
                ..Default::default()
            },
            ParagraphAttributes::default(),
        );
        let layout = fonts.layout(&text, &LayoutOptions::default());
        let name = name.unwrap_or_default();
        let Some(run) = layout.runs.first() else {
            println!("{runs:5} {name:34} draws nothing");
            continue;
        };
        let face = FontRef::from_index(run.font.data.data(), run.font.index)
            .ok()
            .and_then(|font| {
                font.localized_strings(StringId::POSTSCRIPT_NAME)
                    .english_or_first()
            })
            .map(|face| face.chars().collect::<String>())
            .unwrap_or_default();
        let verdict = match layout.substitutions.is_empty() {
            false => "substituted",
            true if face == name => "",
            true => "differs",
        };
        println!("{runs:5} {name:34} {:24} {face:34} {verdict}", run.family);
    }
}
