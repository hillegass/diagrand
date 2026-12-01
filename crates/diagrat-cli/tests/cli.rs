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
            // Editing commands name the objects they changed.
            vec!["move", path, "#4,#5,#7", "--by", "5,5", "--dry-run"],
            vec!["resize", path, "#4", "--width", "150", "--dry-run"],
            // Text that was in the document is shown as what it was.
            vec![
                "set",
                path,
                "#4,#5",
                "text=plain",
                "name=plain",
                "--dry-run",
            ],
            vec!["set", path, "#4", "text=\u{1b}[2Jnew\u{202e}", "--dry-run"],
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
fn an_old_document_is_read_like_any_other() {
    // Schema version 6 keeps its one canvas in the root of the document.
    let legacy = document("legacy/single-canvas-v6.graffle");
    for command in ["describe", "graph"] {
        let outcome = run(&[command, &legacy]);
        assert_eq!(outcome.status, 0, "{command}: {}", outcome.errors);
        assert!(outcome.output.contains("canvas 1"), "{}", outcome.output);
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
    for command in [
        "info",
        "describe",
        "graph",
        "raw",
        "render",
        "move",
        "resize",
        "set",
        "properties",
        "shapes",
        "arrows",
    ] {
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

/// A directory for the pictures one test writes, emptied first.
fn scratch(name: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

#[test]
fn render_writes_a_png_and_says_what_it_wrote() {
    let directory = scratch("render-png");
    let picture = directory.join("flow.png");
    let report = listing(&[
        "render",
        &document("features/flow.graffle"),
        "-o",
        picture.to_str().unwrap(),
        "--scale",
        "2",
    ]);
    assert!(
        report.starts_with(
            "flow.graffle — canvas 1 \"Flow\" → flow.png  PNG 1600×1200 px (800×600 pt at 2×)\n"
        ),
        "{report}"
    );
    let bytes = fs::read(&picture).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    // Width and height are the first two fields of the header.
    assert_eq!(&bytes[16..24], &[0, 0, 0x06, 0x40, 0, 0, 0x04, 0xB0]);
}

#[test]
fn render_writes_an_svg_with_the_text_as_text() {
    let directory = scratch("render-svg");
    let picture = directory.join("legend.svg");
    let report = listing(&[
        "render",
        &document("features/flow.graffle"),
        "--canvas",
        "Legend",
        "-o",
        picture.to_str().unwrap(),
    ]);
    assert!(
        report.contains("canvas 2 \"Legend\" → legend.svg  SVG "),
        "{report}"
    );
    // A canvas with no fixed size is drawn as far as its objects reach, and
    // the report says where that is.
    assert!(
        report.contains("top left corner is the canvas point"),
        "{report}"
    );
    let svg = fs::read_to_string(&picture).unwrap();
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("<text ") && svg.contains("</text>"), "{svg}");

    // The same canvas chosen by position, as a PNG named by --format.
    let odd = directory.join("legend.picture");
    listing(&[
        "render",
        &document("features/flow.graffle"),
        "--canvas",
        "2",
        "--format",
        "png",
        "-o",
        odd.to_str().unwrap(),
    ]);
    assert_eq!(&fs::read(&odd).unwrap()[..4], b"\x89PNG");
}

#[test]
fn render_draws_images_stretched_tiled_and_at_a_size_of_their_own() {
    let directory = scratch("render-images");
    // The probes and OmniGraffle's copies of them are drawn with nothing to
    // report: every way of fitting an image that they use is one whose
    // drawing OmniGraffle has shown.
    for (name, canvas, size) in [
        ("images", "Images", "640×480"),
        ("images2", "Images", "640×480"),
        ("image-offsets", "Offsets", "640×260"),
        ("image-offsets2", "Offsets", "640×260"),
        ("image-offsets3", "Offsets", "640×260"),
    ] {
        let picture = directory.join(format!("{name}.png"));
        let report = listing(&[
            "render",
            &document(&format!("probes/{name}.graffle")),
            "-o",
            picture.to_str().unwrap(),
        ]);
        assert!(
            report.starts_with(&format!(
                "{name}.graffle — canvas 1 \"{canvas}\" → {name}.png  PNG {size} px"
            )),
            "{report}"
        );
        assert!(
            !report.contains("not drawn as the document asks"),
            "{report}"
        );
        assert_eq!(&fs::read(&picture).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
    }
}

#[test]
fn render_says_what_it_could_not_draw() {
    let directory = scratch("render-hostile");
    let picture = directory.join("hostile.svg");
    let outcome = run(&[
        "render",
        &document("hostile/untrusted-text.graffle"),
        "-o",
        picture.to_str().unwrap(),
    ]);
    assert_eq!(outcome.status, 0, "{}", outcome.errors);
    assert!(
        outcome.output.contains("not drawn as the document asks:"),
        "{}",
        outcome.output
    );
    assert!(
        outcome.output.contains("cannot read, left out: #7"),
        "{}",
        outcome.output
    );
    assert!(
        outcome.output.contains("drawn as a rectangle: #5"),
        "{}",
        outcome.output
    );
    // A shape's name for its outline is the document's text, and is quoted.
    assert!(
        outcome.output.contains(r#""Circle\"; echo""#),
        "{}",
        outcome.output
    );
    assert!(
        !outcome.output.chars().any(|c| c.is_control() && c != '\n'),
        "{:?}",
        outcome.output
    );

    // Text in the picture is the document's too. It is there, escaped, and
    // nothing in it has become markup or reached the file as a control
    // character.
    let svg = fs::read_to_string(&picture).unwrap();
    // (The text wraps, so only its first word is looked for.)
    assert!(svg.contains(">SYSTEM:"), "{svg}");
    assert!(!svg.chars().any(|c| c.is_control() && c != '\n'));
    assert_eq!(svg.matches("<svg").count(), 1);
    assert!(!svg.contains("<script"));
}

#[test]
fn render_explains_what_it_cannot_do() {
    let directory = scratch("render-errors");
    let flow = document("features/flow.graffle");
    let unnamed = directory.join("picture");
    let outcome = run(&["render", &flow, "-o", unnamed.to_str().unwrap()]);
    assert_eq!(outcome.status, 1);
    assert!(
        outcome
            .errors
            .contains("hint: end the name in .png, .svg or .pdf"),
        "{}",
        outcome.errors
    );
    assert!(!unnamed.exists());

    let png = directory.join("big.png");
    let outcome = run(&[
        "render",
        &flow,
        "-o",
        png.to_str().unwrap(),
        "--scale",
        "500",
    ]);
    assert_eq!(outcome.status, 1);
    assert!(
        outcome.errors.contains("cannot paint the picture"),
        "{}",
        outcome.errors
    );
    assert!(
        outcome.errors.contains("hint: a smaller --scale"),
        "{}",
        outcome.errors
    );
    assert!(!png.exists());

    let outcome = run(&["render", &flow, "-o", png.to_str().unwrap(), "--scale", "0"]);
    assert_eq!(outcome.status, 1);
    assert!(
        outcome.errors.contains("is not a usable scale"),
        "{}",
        outcome.errors
    );

    // The document is never the target.
    let copy = directory.join("copy.graffle");
    fs::copy(&flow, &copy).unwrap();
    let before = fs::read(&copy).unwrap();
    let outcome = run(&[
        "render",
        copy.to_str().unwrap(),
        "-o",
        copy.to_str().unwrap(),
        "--format",
        "png",
    ]);
    assert_eq!(outcome.status, 1);
    assert!(
        outcome.errors.contains("written over the document itself"),
        "{}",
        outcome.errors
    );
    assert_eq!(fs::read(&copy).unwrap(), before);

    let outcome = run(&[
        "render",
        &flow,
        "-o",
        png.to_str().unwrap(),
        "--canvas",
        "9",
    ]);
    assert_eq!(outcome.status, 1);
    assert!(
        outcome.errors.contains("there is no canvas 9"),
        "{}",
        outcome.errors
    );
}

#[test]
fn render_writes_a_pdf() {
    let directory = scratch("render-pdf");
    let picture = directory.join("flow.pdf");
    let report = listing(&[
        "render",
        &document("features/flow.graffle"),
        "-o",
        picture.to_str().unwrap(),
    ]);
    assert!(
        report.starts_with("flow.graffle — canvas 1 \"Flow\" → flow.pdf  PDF 800×600 pt\n"),
        "{report}"
    );
    let bytes = fs::read(&picture).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(bytes.len() > 1000);
}

/// A copy of a repository document that a test may change.
fn copy_of(name: &str, directory: &Path) -> PathBuf {
    let copy = directory.join(Path::new(name).file_name().unwrap());
    fs::copy(repository_document(name), &copy).unwrap();
    copy
}

#[test]
fn move_says_what_it_would_do_and_writes_nothing_on_a_dry_run() {
    let directory = scratch("move-dry-run");
    let copy = copy_of("features/flow.graffle", &directory);
    let before = fs::read(&copy).unwrap();
    let report = listing(&[
        "move",
        copy.to_str().unwrap(),
        "#2",
        "--by",
        "40,0",
        "--dry-run",
    ]);
    assert_eq!(
        report,
        "flow.graffle — canvas 1 \"Flow\"\n\
         moved 1 object by (40,0); 3 lines and 2 labels followed\n\
         \x20 ~ #2 @check  position (80,180) → (120,180)\n\
         \x20 ~ #7  line now runs (240,220) to (300,220)  (was (200,220) to (300,220))\n\
         \x20 ~ #6  line now runs (180,220) to (140,360)  (was (140,260) to (140,330))\n\
         \x20 ~ #5  line now runs (140,80) to (180,220)  (was (140,120) to (140,180))\n\
         \x20 ~ #10  label at (228,212) → (255,221)\n\
         \x20 ~ #9  label at (129,280) → (148.62,284.32)\n\
         dry run: nothing written\n"
    );
    assert_eq!(fs::read(&copy).unwrap(), before);
}

#[test]
fn move_writes_the_document_and_describe_shows_it_moved() {
    let directory = scratch("move-write");
    let copy = copy_of("features/flow.graffle", &directory);
    let original = fs::read(&copy).unwrap();
    let elsewhere = directory.join("moved.graffle");

    // To another file: the group and the circle, so that the corner of the
    // box around them comes to 300,300.
    let report = listing(&[
        "move",
        copy.to_str().unwrap(),
        "@fail",
        "@start",
        "--to",
        "300,300",
        "-o",
        elsewhere.to_str().unwrap(),
    ]);
    assert!(report.contains("moved 2 objects by (200,260)"), "{report}");
    assert!(
        report.ends_with("wrote moved.graffle; flow.graffle is unchanged\n"),
        "{report}"
    );
    assert_eq!(fs::read(&copy).unwrap(), original);
    let described = listing(&["describe", elsewhere.to_str().unwrap()]);
    assert!(
        described.contains("#1 @start  shape Circle  (300,300) 80×80"),
        "{described}"
    );
    assert!(
        described.contains("#12 @fail  group  (500,450) 174×60"),
        "{described}"
    );
    assert!(
        described.contains("#4  shape Rectangle  (500,450) 160×60"),
        "{described}"
    );
    // The file is in the form it was read in, and still a sound document.
    assert!(described.starts_with("moved.graffle — OmniGraffle document v16, flat, XML plist"));
    assert!(described.ends_with("issues: none\n"), "{described}");

    // In place, and back again: the objects are where they began.
    let moved = elsewhere.to_str().unwrap();
    let report = listing(&["move", moved, "#12,#1", "--by", "-200,-260"]);
    assert!(report.ends_with("wrote moved.graffle\n"), "{report}");
    let back = listing(&["describe", moved]);
    assert!(
        back.contains("#1 @start  shape Circle  (100,40) 80×80"),
        "{back}"
    );
    assert!(
        back.contains("#12 @fail  group  (300,190) 174×60"),
        "{back}"
    );
    // Asked to move nothing, it writes nothing.
    let before = fs::read(&elsewhere).unwrap();
    let report = listing(&["move", moved, "#1", "--by", "0,0"]);
    assert!(
        report.ends_with("nothing to change; nothing written\n"),
        "{report}"
    );
    assert_eq!(fs::read(&elsewhere).unwrap(), before);
    // The picture of the moved document can be drawn.
    let picture = directory.join("moved.png");
    listing(&["render", moved, "-o", picture.to_str().unwrap()]);
    assert_eq!(&fs::read(&picture).unwrap()[..4], b"\x89PNG");
}

#[test]
fn resize_keeps_the_corner_or_the_middle() {
    let directory = scratch("resize");
    let copy = copy_of("features/flow.graffle", &directory);
    let path = copy.to_str().unwrap();
    let report = listing(&["resize", path, "#3", "--width", "220", "--centered"]);
    assert!(
        report.contains(
            "resized 1 object to 220 wide, about the middle; 1 line and 1 label followed"
        ),
        "{report}"
    );
    assert!(
        report.contains("~ #3 @save  position (60,330) → (30,330)"),
        "{report}"
    );
    assert!(
        report.contains("~ #3 @save  size 160×60 → 220×60"),
        "{report}"
    );
    let described = listing(&["describe", path]);
    assert!(
        described.contains("#3 @save  shape RoundRect  (30,330) 220×60"),
        "{described}"
    );

    // Two at once, from the corner: both take the size and neither moves.
    let report = listing(&[
        "resize",
        path,
        "#1,@check",
        "--width",
        "90",
        "--height",
        "90",
    ]);
    assert!(report.contains("resized 2 objects to 90×90"), "{report}");
    let described = listing(&["describe", path]);
    assert!(
        described.contains("#1 @start  shape Circle  (100,40) 90×90"),
        "{described}"
    );
    assert!(
        described.contains("#2 @check  shape Diamond  (80,180) 90×90"),
        "{described}"
    );
}

#[test]
fn an_edit_that_cannot_be_made_says_why_and_writes_nothing() {
    let directory = scratch("edit-errors");
    let copy = copy_of("features/flow.graffle", &directory);
    let path = copy.to_str().unwrap();
    let before = fs::read(&copy).unwrap();
    for (arguments, error, hint) in [
        (
            vec!["move", path, "#9", "--by", "1,1"],
            "graphic #9 is the label of line #6",
            "move line #6",
        ),
        (
            vec!["move", path, "@nobody", "--by", "1,1"],
            "no object is named @nobody",
            "the names on this canvas are: @check @fail @note @save @start",
        ),
        (
            vec!["move", path, "3", "--by", "1,1"],
            "\"3\" does not name an object",
            "#ID or @name",
        ),
        (
            vec!["move", path, "#77", "--by", "1,1"],
            "there is no object #77 on this canvas",
            "diagrat describe FILE",
        ),
        (
            vec!["move", path, "#3", "--by", "1"],
            "\"1\" is not a distance",
            "two numbers with a comma",
        ),
        (
            vec!["move", path, "#3"],
            "give either --by or --to",
            "--by 40,0",
        ),
        (
            vec!["move", path, "#5", "--canvas", "Legend", "--by", "1,1"],
            "graphic #5 is on a locked layer",
            "locked layer",
        ),
        (
            vec!["move", path, "#1", "--canvas", "Nowhere", "--by", "1,1"],
            "no canvas is titled \"Nowhere\"",
            "the canvases are",
        ),
        (
            vec!["resize", path, "#5", "--width", "10"],
            "graphic #5 is a line",
            "resize the shapes it joins",
        ),
        (
            vec!["resize", path, "#1", "--width", "0"],
            "a size must be two numbers greater than nought",
            "plain numbers",
        ),
        (
            vec!["resize", path, "#1"],
            "give --width, --height or both",
            "diagrat resize FILE",
        ),
        // The second object cannot be resized, so the first is not either.
        (
            vec!["resize", path, "#1,#5", "--width", "10"],
            "graphic #5 is a line",
            "resize the shapes it joins",
        ),
    ] {
        let outcome = run(&arguments);
        assert_eq!(outcome.status, 1, "{arguments:?}");
        assert_eq!(outcome.output, "", "{arguments:?}");
        assert!(
            outcome.errors.contains(error),
            "{arguments:?}: {}",
            outcome.errors
        );
        assert!(
            outcome.errors.contains(hint),
            "{arguments:?}: {}",
            outcome.errors
        );
        assert_eq!(
            fs::read(&copy).unwrap(),
            before,
            "{arguments:?} wrote the file"
        );
    }
    // Both ways of saying where at once is a mistake in the command line.
    let outcome = run(&["move", path, "#1", "--by", "1,1", "--to", "5,5"]);
    assert_eq!(outcome.status, 2);
    // A distance may be negative without being taken for an option.
    let report = listing(&["move", path, "#1", "--by", "-10,-5", "--dry-run"]);
    assert!(report.contains("(100,40) → (90,35)"), "{report}");
}

#[test]
fn an_edited_copy_of_omnigraffles_document_loses_only_what_went_stale() {
    let directory = scratch("edit-saved");
    let copy = copy_of("features/flow2.graffle", &directory);
    let path = copy.to_str().unwrap();
    let raw_before = listing(&["raw", path, "--json"]);
    assert!(raw_before.contains("!Preview"));
    listing(&["move", path, "#1", "--by", "25,0"]);
    let raw_after = listing(&["raw", path, "--json"]);
    // The picture of the canvas as it was is gone, and so is the saved
    // route of the one line that follows the circle. The other lines keep
    // theirs.
    assert!(!raw_after.contains("!Preview"));
    assert_eq!(raw_before.matches("LogicalPath").count(), 4);
    assert_eq!(raw_after.matches("LogicalPath").count(), 3);
    // Everything OmniGraffle added that diagrat does not model is kept.
    for key in ["PrintInfo", "WindowInfo", "ApplicationVersion", "GridInfo"] {
        assert!(raw_after.contains(key), "{key} was lost");
    }
    let described = listing(&["describe", path]);
    assert!(
        described.contains("#1 @start  shape Circle  (125,40) 80×80"),
        "{described}"
    );
    assert!(described.ends_with("issues: none\n"), "{described}");
}

/// `corpus/probes/moved.graffle` is `flow.graffle` after four edits made
/// with this tool. It is there for OmniGraffle to open and save, so that
/// what OmniGraffle makes of a document diagrat has changed can be compared
/// with what diagrat made of it. This holds the probe to the commands: if
/// they come to do something else, the probe (and its copy) must be made
/// again.
#[test]
fn the_moved_probe_is_what_these_commands_make_of_the_flow() {
    let directory = scratch("moved-probe");
    let copy = directory.join("moved.graffle");
    fs::copy(repository_document("features/flow.graffle"), &copy).unwrap();
    let path = copy.to_str().unwrap();
    listing(&["move", path, "#2", "--by", "60,-20"]);
    listing(&["move", path, "@fail", "--by", "40,90"]);
    listing(&[
        "resize",
        path,
        "@save",
        "--width",
        "200",
        "--height",
        "70",
        "--centered",
    ]);
    listing(&["move", path, "@start", "--to", "400,60"]);
    assert_eq!(
        fs::read(&copy).unwrap(),
        fs::read(repository_document("probes/moved.graffle")).unwrap(),
        "the probe is no longer what the commands make"
    );
}

#[test]
fn set_changes_properties_and_says_each_change() {
    let directory = scratch("set");
    let copy = copy_of("features/flow.graffle", &directory);
    let path = copy.to_str().unwrap();
    let report = listing(&[
        "set",
        path,
        "#3",
        "fill=solid",
        "fill.color=#E1D5E7",
        "text=Store the record",
        "font.size=14",
    ]);
    assert_eq!(
        report,
        "flow.graffle — canvas 1 \"Flow\"\n\
         set fill, fill.color, text, font.size on 1 object\n\
         \x20 ~ #3 @save  fill linear → solid\n\
         \x20 ~ #3 @save  fill.color #DAE8FC → #E1D5E7\n\
         \x20 ~ #3 @save  text \"Save record\" → \"Store the record\"\n\
         \x20 ~ #3 @save  font.size 12 → 14\n\
         wrote flow.graffle\n"
    );
    let described = listing(&["describe", path]);
    assert!(
        described.contains(
            "#3 @save  shape RoundRect  (60,330) 160×60  fill #E1D5E7  stroke #000000 2 dash 1 \
             corner 9  \"Store the record\""
        ),
        "{described}"
    );
    assert!(described.ends_with("issues: none\n"), "{described}");

    // On a group, style reaches the members; objects and properties may
    // come in any order; a name with a space is one argument.
    let report = listing(&[
        "set",
        path,
        "stroke.color=#0000FF",
        "@fail",
        "name=did not work",
    ]);
    assert!(
        report.contains("~ #4  stroke.color #000000 → #0000FF"),
        "{report}"
    );
    assert!(
        report.contains("~ #13  stroke.color #000000 → #0000FF"),
        "{report}"
    );
    assert!(
        report.contains("~ #12 @\"did not work\"  name \"fail\" → \"did not work\""),
        "{report}"
    );
    // The new name finds it, spaces and all.
    let report = listing(&["set", path, "@did not work", "stroke.width=2", "--dry-run"]);
    assert!(report.contains("set stroke.width on 1 object"), "{report}");

    // A line's kind and arrowheads, and a label's place on its line.
    let report = listing(&[
        "set",
        path,
        "#7",
        "line.type=curved",
        "tail=Ball",
        "head=none",
    ]);
    assert!(
        report.contains("~ #7  line.type orthogonal → curved"),
        "{report}"
    );
    assert!(report.contains("~ #7  tail none → Ball"), "{report}");
    assert!(report.contains("~ #7  head FilledArrow → none"), "{report}");
    let report = listing(&["set", path, "#10", "label.position=0.75"]);
    assert!(
        report.contains("~ #10  label.position 0.4 → 0.75"),
        "{report}"
    );
    assert!(report.contains("~ #10  label at "), "{report}");
    // The picture of it all can be drawn.
    let picture = directory.join("set.png");
    listing(&["render", path, "-o", picture.to_str().unwrap()]);
}

#[test]
fn set_refuses_what_it_cannot_do_and_says_what_it_could() {
    let directory = scratch("set-errors");
    let copy = copy_of("features/flow.graffle", &directory);
    let path = copy.to_str().unwrap();
    let before = fs::read(&copy).unwrap();
    for (arguments, error, hint) in [
        (
            vec!["set", path, "#5", "fill.color=#FF0000"],
            "graphic #5 has no fill.color: that is a property of shapes",
            "diagrat properties fill.color",
        ),
        (
            vec!["set", path, "#1", "fill.colour=#FF0000"],
            "there is no property called \"fill.colour\"",
            "did you mean one of: fill, fill.color, fill.color2, fill.angle",
        ),
        (
            vec!["set", path, "#1", "stroke.width=wide"],
            "\"wide\" is not a value for stroke.width: it takes a number from 0 to 1000",
            "diagrat properties stroke.width",
        ),
        (
            vec!["set", path, "#1", "fill.color=red"],
            "it takes a colour as #RRGGBB or #RRGGBBAA",
            "diagrat properties fill.color",
        ),
        (
            vec!["set", path, "#1", "shape=Blob"],
            "\"Blob\" is not a shape; the shapes are: Rectangle, Circle",
            "diagrat properties shape",
        ),
        (
            vec!["set", path, "#7", "head=Pointy"],
            "\"Pointy\" is not an arrowhead; the arrowheads are: none, FilledArrow",
            "diagrat properties head",
        ),
        (
            vec!["set", path, "fill=none"],
            "no objects were named",
            "diagrat set FILE '#3'",
        ),
        (
            vec!["set", path, "#1"],
            "nothing was given to set",
            "name=value",
        ),
        // The first property is fine and the second is not: neither is set.
        (
            vec!["set", path, "#1", "fill.color=#FF0000", "stroke.width=-3"],
            "is not a value for stroke.width",
            "diagrat properties stroke.width",
        ),
        (
            vec!["set", path, "#5", "--canvas", "2", "name=key"],
            "graphic #5 is on a locked layer",
            "locked layer",
        ),
    ] {
        let outcome = run(&arguments);
        assert_eq!(outcome.status, 1, "{arguments:?}");
        assert_eq!(outcome.output, "", "{arguments:?}");
        assert!(
            outcome.errors.contains(error),
            "{arguments:?}: {}",
            outcome.errors
        );
        assert!(
            outcome.errors.contains(hint),
            "{arguments:?}: {}",
            outcome.errors
        );
        assert_eq!(
            fs::read(&copy).unwrap(),
            before,
            "{arguments:?} wrote the file"
        );
    }
}

#[test]
fn the_tool_says_what_can_be_set_and_what_shapes_and_arrowheads_there_are() {
    let all = listing(&["properties"]);
    assert!(
        all.starts_with("properties that diagrat set takes, as name=value ("),
        "{all}"
    );
    for name in [
        "fill.color",
        "stroke.width",
        "text",
        "line.type",
        "label.position",
        "x",
    ] {
        assert!(
            all.lines()
                .any(|line| line.trim_start().starts_with(&format!("{name} "))),
            "{name} is not listed"
        );
    }
    assert_eq!(
        listing(&["properties", "fill.color"]),
        "fill.color\n\
         \x20 takes       a colour as #RRGGBB or #RRGGBBAA\n\
         \x20 applies to  shapes\n\
         \x20 The colour of the fill; of a gradient, where it starts.\n\
         \x20 example     diagrat set FILE '#3' fill.color=VALUE\n"
    );
    let outcome = run(&["properties", "colour"]);
    assert_eq!(outcome.status, 1);
    assert!(
        outcome.errors.contains("did you mean one of:"),
        "{}",
        outcome.errors
    );

    let shapes = listing(&["shapes"]);
    assert!(shapes.starts_with("shapes (47 in all)"), "{shapes}");
    assert!(shapes.contains(" Diamond ") && shapes.contains("Speech Bubble"));
    let arrows = listing(&["arrows"]);
    assert!(arrows.starts_with("arrowheads (30 in all)"), "{arrows}");
    assert!(arrows.contains("  none FilledArrow Arrow "), "{arrows}");
}
