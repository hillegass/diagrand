//! Reads every corpus document into the model and writes it back.

use std::path::Path;

use diagrand_corpus::{installed_documents, repository_documents};
use diagrand_format::graffle::{
    Container, GraffleFile, read_graffle_bytes, read_graffle_file, write_graffle_bytes,
    write_graffle_file,
};
use diagrand_model::{Document, GraphicKind, IssueKind};

/// Loads one document and checks that writing it back changes nothing.
/// Returns the number of graphics in it, at every level of nesting.
fn round_trip(path: &Path) -> usize {
    let file =
        read_graffle_file(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let loaded = match Document::from_plist(&file.data) {
        Ok(loaded) => loaded,
        Err(error) => panic!("{}: {error}", path.display()),
    };

    let unexpected: Vec<String> = loaded
        .issues
        .iter()
        .filter(|issue| issue.kind != IssueKind::NewerVersion)
        .map(|issue| issue.to_string())
        .collect();
    assert!(unexpected.is_empty(), "{}: {unexpected:#?}", path.display());

    let written = loaded.document.to_plist();
    assert!(
        written == file.data,
        "{}: the document changed on its way through the model",
        path.display()
    );

    // Saved in the form it came in and opened again, the file is the same too.
    // A package is a directory, and is written to one.
    {
        let saved = GraffleFile {
            data: written.clone(),
            ..file.clone()
        };
        let reopened = if file.form.container == Container::Package {
            let place = std::env::temp_dir().join(format!(
                "diagrand-corpus-{}-{}",
                std::process::id(),
                path.file_name().unwrap().to_string_lossy()
            ));
            write_graffle_file(&saved, &place).unwrap();
            let reopened = read_graffle_file(&place).unwrap();
            std::fs::remove_dir_all(&place).unwrap();
            reopened
        } else {
            read_graffle_bytes(&write_graffle_bytes(&saved).unwrap()).unwrap()
        };
        assert!(
            reopened == file,
            "{}: the file changed on being saved",
            path.display()
        );
    }

    // And the model itself survives the trip.
    let again = Document::from_plist(&written).unwrap();
    assert!(again.document == loaded.document, "{}", path.display());

    let mut graphics = 0;
    for canvas in &loaded.document.canvases {
        canvas.walk(|graphic, _| {
            assert!(
                !matches!(graphic.kind, GraphicKind::Other(_)),
                "{}: #{} has an unknown class",
                path.display(),
                graphic.id
            );
            graphics += 1;
        });
    }
    graphics
}

#[test]
fn repository_documents_round_trip() {
    for path in repository_documents() {
        round_trip(&path);
    }
}

#[test]
fn installed_documents_round_trip() {
    let found = installed_documents();
    if found.is_empty() {
        return;
    }
    let graphics: usize = found.iter().map(|path| round_trip(path)).sum();
    eprintln!(
        "{} installed documents and {graphics} graphics passed through unchanged",
        found.len()
    );
    assert!(found.len() >= 50, "found only {} documents", found.len());
}

/// Compares a document as OmniGraffle wrote it with the canonical form
/// Diagrand would write. `path` names the place without array positions.
fn compare(
    original: &diagrand_format::plist_io::Value,
    canonical: &diagrand_format::plist_io::Value,
    path: &str,
    tally: &mut std::collections::BTreeMap<String, (usize, usize, String)>,
) {
    use diagrand_format::plist_io::Value;
    match (original, canonical) {
        (Value::Dictionary(original), Value::Dictionary(canonical)) => {
            for (key, value) in canonical {
                let path = format!("{path}/{key}");
                match original.get(key) {
                    Some(theirs) => compare(theirs, value, &path, tally),
                    None => {
                        let entry = tally.entry(path).or_default();
                        entry.1 += 1;
                        entry.2 = format!("only Diagrand writes it: {value:?}");
                    }
                }
            }
        }
        (Value::Array(original), Value::Array(canonical)) if original.len() == canonical.len() => {
            for (theirs, ours) in original.iter().zip(canonical) {
                compare(theirs, ours, path, tally);
            }
        }
        (theirs, ours) => {
            let entry = tally.entry(path.to_owned()).or_default();
            if theirs == ours {
                entry.0 += 1;
            } else {
                entry.1 += 1;
                entry.2 = format!("{theirs:?} became {ours:?}");
            }
        }
    }
}

/// Not a pass-or-fail test: a report on how the canonical form differs from
/// what OmniGraffle wrote. Run with `--ignored --nocapture`.
#[test]
#[ignore = "a report, not a check"]
fn canonical_form_report() {
    let mut found = installed_documents();
    found.extend(repository_documents());

    let mut tally = std::collections::BTreeMap::new();
    for path in &found {
        let file = read_graffle_file(path).unwrap();
        let Ok(loaded) = Document::from_plist(&file.data) else {
            continue;
        };
        let canonical = loaded.document.canonical_form().to_plist();
        compare(&file.data, &canonical, "", &mut tally);
    }

    // Pool graphics at every depth of nesting.
    let mut pooled: std::collections::BTreeMap<String, (usize, usize, String)> = Default::default();
    for (path, (same, differ, example)) in tally {
        let path = path.replace("/GraphicsList", "/Graphic");
        let mut path = path.replace("/Graphics", "");
        if let Some(rest) = path.strip_prefix("/Sheets/BackgroundGraphic") {
            path = format!("/Background{rest}");
        }
        let entry = pooled.entry(path).or_default();
        entry.0 += same;
        entry.1 += differ;
        if !example.is_empty() {
            entry.2 = example;
        }
    }

    let (mut same_total, mut differ_total) = (0, 0);
    println!("{:>7} {:>7}  where", "same", "differ");
    for (path, (same, differ, example)) in &pooled {
        same_total += same;
        differ_total += differ;
        if *differ > 0 {
            let example: String = example.chars().take(100).collect();
            println!("{same:>7} {differ:>7}  {path}    e.g. {example}");
        }
    }
    println!(
        "{same_total:>7} {differ_total:>7}  in all, over {} documents",
        found.len()
    );
}

#[test]
fn hostile_documents_are_read_reported_and_kept() {
    for path in diagrand_corpus::hostile_documents() {
        let file = read_graffle_file(&path).unwrap();
        let loaded = Document::from_plist(&file.data).unwrap();
        assert!(!loaded.issues.is_empty(), "{}", path.display());
        // Whatever is wrong with a document, saving it changes nothing.
        assert!(
            loaded.document.to_plist() == file.data,
            "{}",
            path.display()
        );
    }
}

#[test]
fn the_old_layout_is_read_and_written_back_as_it_was() {
    // Schema versions 4 and 6 keep one canvas in the root of the document.
    let path = diagrand_corpus::repository_document("legacy/single-canvas-v6.graffle");
    let graphics = round_trip(&path);
    assert!(graphics > 0);

    let file = read_graffle_file(&path).unwrap();
    let loaded = Document::from_plist(&file.data).unwrap();
    assert_eq!(loaded.document.version, 6);
    assert_eq!(loaded.document.canvases.len(), 1);

    // An edit to the canvas lands in the root, where the canvas lives, and
    // no `Sheets` appears.
    let mut edited = loaded.document.clone();
    std::sync::Arc::make_mut(&mut edited.canvases[0]).name = "Renamed".into();
    let written = edited.to_plist();
    let root = written.as_dictionary().unwrap();
    assert_eq!(root["SheetTitle"].as_string(), Some("Renamed"));
    assert!(!root.contains_key("Sheets"));
    let original = file.data.as_dictionary().unwrap();
    for (key, value) in original {
        if key != "SheetTitle" {
            assert_eq!(&root[key.as_str()], value, "{key} changed");
        }
    }
    assert_eq!(root.len(), original.len());

    // A second canvas does not fit the old layout, so both go in a list.
    let mut grown = loaded.document.clone();
    grown
        .canvases
        .push(std::sync::Arc::new(diagrand_model::Canvas::new(
            2, "Second",
        )));
    let written = grown.to_plist();
    let sheets = written.as_dictionary().unwrap()["Sheets"]
        .as_array()
        .unwrap();
    assert_eq!(sheets.len(), 2);
    assert!(
        !written
            .as_dictionary()
            .unwrap()
            .contains_key("GraphicsList")
    );
}
