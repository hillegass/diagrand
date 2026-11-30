//! Runs the command-line tool as a user would, in process.
//!
//! The listings for this repository's own documents are compared with stored
//! snapshots under `tests/snapshots/`. When a listing is meant to change, run
//! the tests with `DIAGRAT_BLESS=1` to rewrite them, and review the diff.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use diagrat_corpus::{hostile_documents, installed_documents, repository_document};

struct Outcome {
    status: u8,
    output: String,
    errors: String,
}

fn run(arguments: &[&str]) -> Outcome {
    let arguments = std::iter::once("diagrat")
        .chain(arguments.iter().copied())
        .map(OsString::from);
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    let status = diagrat_cli::run(arguments, &mut output, &mut errors);
    Outcome {
        status,
        output: String::from_utf8(output).unwrap(),
        errors: String::from_utf8(errors).unwrap(),
    }
}

/// Runs a command that must succeed and returns what it printed.
fn listing(arguments: &[&str]) -> String {
    let outcome = run(arguments);
    assert_eq!(outcome.status, 0, "{arguments:?}: {}", outcome.errors);
    assert_eq!(outcome.errors, "", "{arguments:?}");
    outcome.output
}

fn document(name: &str) -> String {
    repository_document(name).to_str().unwrap().to_owned()
}

/// Compares a listing with its stored snapshot.
fn snapshot(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.txt"));
    if std::env::var_os("DIAGRAT_BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "there is no snapshot {}; run the tests with DIAGRAT_BLESS=1 to make it",
            path.display()
        )
    });
    assert!(
        expected == actual,
        "the listing no longer matches {}\n--- expected\n{expected}\n--- actual\n{actual}",
        path.display()
    );
}

/// Whether a character could act on a terminal or disguise text.
fn is_unsafe(c: char) -> bool {
    (c.is_control() && c != '\n')
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

#[test]
fn info_snapshots() {
    snapshot(
        "flow.info",
        &listing(&["info", &document("features/flow.graffle")]),
    );
    snapshot(
        "untrusted-text.info",
        &listing(&["info", &document("hostile/untrusted-text.graffle")]),
    );
    snapshot(
        "single-canvas-v6.info",
        &listing(&["info", &document("legacy/single-canvas-v6.graffle")]),
    );
}

#[test]
fn describe_snapshots() {
    snapshot(
        "flow.describe",
        &listing(&["describe", &document("features/flow.graffle")]),
    );
    snapshot(
        "flow.describe-legend",
        &listing(&[
            "describe",
            &document("features/flow.graffle"),
            "--canvas",
            "Legend",
        ]),
    );
    // The same flowchart after OmniGraffle opened and saved it.
    snapshot(
        "flow2.describe",
        &listing(&["describe", &document("features/flow2.graffle")]),
    );
    snapshot(
        "test.describe",
        &listing(&["describe", &document("features/test.graffle")]),
    );
    snapshot(
        "concentric-circles.describe",
        &listing(&["describe", &document("features/Concentric Circles.graffle")]),
    );
    snapshot(
        "untrusted-text.describe",
        &listing(&["describe", &document("hostile/untrusted-text.graffle")]),
    );
}

#[test]
fn graph_snapshots() {
    snapshot(
        "flow.graph",
        &listing(&["graph", &document("features/flow.graffle")]),
    );
    snapshot(
        "flow.graph-dot",
        &listing(&["graph", &document("features/flow.graffle"), "--dot"]),
    );
    snapshot(
        "flow.graph-legend",
        &listing(&["graph", &document("features/flow.graffle"), "--canvas", "2"]),
    );
    snapshot(
        "untrusted-text.graph",
        &listing(&["graph", &document("hostile/untrusted-text.graffle")]),
    );
}

#[test]
fn raw_snapshots() {
    let flow = document("features/flow.graffle");
    snapshot("flow.raw", &listing(&["raw", &flow]));
    snapshot(
        "flow.raw-sheet",
        &listing(&["raw", &flow, "Sheets.0", "--depth", "1"]),
    );
    snapshot(
        "flow.raw-style",
        &listing(&["raw", &flow, "Sheets.0.GraphicsList.4.Style", "--json"]),
    );
    snapshot(
        "single-canvas-v6.raw",
        &listing(&[
            "raw",
            &document("legacy/single-canvas-v6.graffle"),
            "--depth",
            "3",
        ]),
    );
}

#[test]
fn raw_reaches_a_single_value() {
    let flow = document("features/flow.graffle");
    assert_eq!(
        listing(&["raw", &flow, "Sheets.0.SheetTitle"]),
        "\"Flow\"\n"
    );
    assert_eq!(listing(&["raw", &flow, "GraphDocumentVersion"]), "16\n");
    assert_eq!(
        listing(&["raw", &flow, "Sheets.0.GraphicsList.1.Bounds"]),
        "\"{{129, 280}, {22, 14}}\"\n"
    );
    // A string asked for by name comes whole, however long.
    let text = listing(&["raw", &flow, "Sheets.0.GraphicsList.0.Text.Text"]);
    assert!(text.starts_with("\"{\\\\rtf1"), "{text}");
    assert!(text.contains("Reviewed"), "{text}");
    assert_eq!(
        text.lines().count(),
        1,
        "line ends inside the text are escaped"
    );
}

#[test]
fn listings_are_the_same_every_time() {
    for command in ["info", "describe", "graph", "raw"] {
        let arguments = [command, &document("features/flow.graffle")];
        assert_eq!(listing(&arguments), listing(&arguments));
    }
}

#[test]
fn text_from_a_document_cannot_act_on_the_reader() {
    for path in hostile_documents() {
        let path = path.to_str().unwrap();
        for arguments in [
            vec!["info", path],
            vec!["describe", path, "--text-limit", "0"],
            vec!["graph", path],
            vec!["graph", path, "--dot"],
            vec!["raw", path, "--depth", "9"],
            vec!["raw", path, "--json"],
        ] {
            let output = listing(&arguments);
            let found = output.chars().find(|c| is_unsafe(*c));
            assert_eq!(found, None, "{arguments:?} printed an unsafe character");

            // Text that reads like instructions stays inside its quotes: no
            // line of the output begins with it.
            for line in output.lines() {
                let line = line.trim_start();
                assert!(!line.starts_with("SYSTEM:"), "{arguments:?}: {line}");
                assert!(!line.starts_with("Reply only"), "{arguments:?}: {line}");
            }
        }
    }
}

#[test]
fn a_missing_file_is_explained() {
    let outcome = run(&["describe", "/nonexistent/flow.graffle"]);
    assert_eq!(outcome.status, 1);
    assert_eq!(outcome.output, "");
    assert!(
        outcome
            .errors
            .starts_with("error: cannot open /nonexistent/flow.graffle: "),
        "{}",
        outcome.errors
    );
    assert!(
        outcome.errors.contains("hint: check the path"),
        "{}",
        outcome.errors
    );
}

#[test]
fn a_file_that_is_not_a_document_is_explained() {
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let outcome = run(&["info", manifest]);
    assert_eq!(outcome.status, 1);
    assert!(
        outcome.errors.contains("invalid document plist"),
        "{}",
        outcome.errors
    );
    assert!(
        outcome.errors.contains("hint: diagrat reads .graffle"),
        "{}",
        outcome.errors
    );
}

#[test]
fn an_old_document_is_declined_with_a_way_forward() {
    let legacy = document("legacy/single-canvas-v6.graffle");
    for command in ["describe", "graph"] {
        let outcome = run(&[command, &legacy]);
        assert_eq!(outcome.status, 1, "{command}");
        assert!(
            outcome.errors.contains("schema version 6"),
            "{}",
            outcome.errors
        );
        assert!(
            outcome.errors.contains("hint: `diagrat raw"),
            "{}",
            outcome.errors
        );
    }
}

#[test]
fn a_wrong_canvas_lists_the_right_ones() {
    let flow = document("features/flow.graffle");
    let outcome = run(&["describe", &flow, "--canvas", "Legnd"]);
    assert_eq!(outcome.status, 1);
    assert_eq!(
        outcome.errors,
        "error: no canvas is titled \"Legnd\"\nhint: the canvases are: 1 \"Flow\", 2 \"Legend\"\n"
    );

    let outcome = run(&["graph", &flow, "--canvas", "3"]);
    assert_eq!(
        outcome.errors,
        "error: there is no canvas 3; the document has 2\nhint: the canvases are: 1 \"Flow\", 2 \"Legend\"\n"
    );
}

#[test]
fn a_wrong_keypath_lists_what_is_there() {
    let flow = document("features/flow.graffle");
    let outcome = run(&["raw", &flow, "Sheets.0.Layers.0.Colour"]);
    assert_eq!(outcome.status, 1);
    assert_eq!(
        outcome.errors,
        "error: Sheets.0.Layers.0 has no key \"Colour\"\nhint: its keys are: Artboards, Lock, Name, Print, View\n"
    );

    let outcome = run(&["raw", &flow, "Sheets.7"]);
    assert_eq!(
        outcome.errors,
        "error: Sheets has no item \"7\"\nhint: it is a list of 2 items, counted from 0\n"
    );

    let outcome = run(&["raw", &flow, "GraphDocumentVersion.x"]);
    assert_eq!(
        outcome.errors,
        "error: GraphDocumentVersion is a number, so \"x\" cannot be looked up in it\n"
    );
}

#[test]
fn the_command_line_is_checked() {
    let outcome = run(&["frobnicate"]);
    assert_eq!(outcome.status, 2);
    assert_eq!(outcome.output, "");
    assert!(
        outcome.errors.contains("unrecognized subcommand"),
        "{}",
        outcome.errors
    );

    let outcome = run(&["describe"]);
    assert_eq!(outcome.status, 2);

    let help = listing(&["--help"]);
    for command in ["info", "describe", "graph", "raw"] {
        assert!(help.contains(command), "{help}");
    }
    assert!(listing(&["describe", "--help"]).contains("back to front"));
}

#[test]
fn long_canvases_are_cut_short_and_say_so() {
    // The largest stencil in the application has several hundred objects on a canvas.
    let Some(largest) = installed_documents()
        .into_iter()
        .find(|path| path.ends_with("Square Foot Gardening.gstencil"))
    else {
        return;
    };
    let largest = largest.to_str().unwrap();
    let short = listing(&["describe", largest]);
    let full = listing(&["describe", largest, "--all"]);
    assert!(
        short.contains("more objects not listed"),
        "the listing was not cut"
    );
    assert!(short.contains("add --all to list every object"));
    assert!(!full.contains("not listed"));
    assert!(full.lines().count() > short.lines().count());
}

#[test]
fn every_installed_document_can_be_listed() {
    let found: Vec<PathBuf> = installed_documents();
    for path in &found {
        let path = path.to_str().unwrap();
        for arguments in [
            vec!["info", path],
            vec!["describe", path, "--all"],
            vec!["graph", path],
            vec!["graph", path, "--dot"],
            vec!["raw", path],
        ] {
            let output = listing(&arguments);
            assert!(!output.is_empty(), "{arguments:?}");
            let found = output.chars().find(|c| is_unsafe(*c));
            assert_eq!(found, None, "{arguments:?} printed an unsafe character");
        }
    }
    if !found.is_empty() {
        eprintln!("listed {} installed documents five ways each", found.len());
    }
}
