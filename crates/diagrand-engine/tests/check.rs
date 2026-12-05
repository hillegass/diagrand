//! Looking a canvas over for mistakes.
//!
//! Most of these start from `corpus/features/flow.graffle`, which has no
//! mistakes in it, make one with the commands a builder would use, and ask
//! that it be found. `tests/arrange.rs` says what is on its first canvas.

use diagrand_corpus::repository_document;
use diagrand_engine::check::{CHECKS, Finding, Severity, check};
use diagrand_engine::properties::find;
use diagrand_engine::session::{Command, Session};
use diagrand_format::graffle::read_graffle_file;
use diagrand_model::{CanvasSizing, Document, Rect};
use diagrand_text::layout::Fonts;
use kurbo::Vec2;

fn open(name: &str) -> Document {
    let file = read_graffle_file(repository_document(name)).unwrap();
    Document::from_plist(&file.data).unwrap().document
}

fn flow() -> Session {
    Session::new(open("features/flow.graffle"))
}

fn add(session: &mut Session, shape: &str, bounds: Rect, text: Option<&str>) -> i64 {
    let report = session
        .apply(&Command::AddShape {
            canvas: 0,
            shape: shape.to_owned(),
            bounds,
            name: None,
            text: text.map(str::to_owned),
        })
        .unwrap();
    report.changes[0].graphic.unwrap()
}

/// Joins two graphics. Returns the line, and its label if it was given one.
fn connect(session: &mut Session, tail: i64, head: i64, label: Option<&str>) -> (i64, Option<i64>) {
    let report = session
        .apply(&Command::Connect {
            canvas: 0,
            tail,
            head,
            label: label.map(str::to_owned),
            tail_magnet: None,
            head_magnet: None,
        })
        .unwrap();
    let made: Vec<i64> = report
        .changes
        .iter()
        .filter(|change| change.property == "created")
        .filter_map(|change| change.graphic)
        .collect();
    (made[0], made.get(1).copied())
}

fn set(session: &mut Session, graphics: &[i64], name: &str, value: &str) {
    let value = find(name).unwrap().parse(value).unwrap();
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: graphics.to_vec(),
            property: name.to_owned(),
            value,
        })
        .unwrap();
}

/// What is found on the first canvas, without measuring text.
fn found(session: &Session) -> Vec<Finding> {
    let canvas = &session.document().canvases[0];
    let findings = check(canvas, None);
    // Every fix found is one the window can carry out (`fix_commands`).
    for finding in &findings {
        if let Some(fix) = &finding.fix {
            let commands = diagrand_engine::check::fix_commands(fix, canvas, 0)
                .unwrap_or_else(|| panic!("{fix:?} is not understood"));
            Session::new(Document::clone(session.document()))
                .apply_all(&commands)
                .unwrap_or_else(|error| panic!("{fix:?} cannot be carried out: {error}"));
        }
    }
    findings
}

fn of<'a>(findings: &'a [Finding], name: &str) -> Vec<&'a Finding> {
    assert!(CHECKS.iter().any(|check| check.name == name), "{name}");
    findings
        .iter()
        .filter(|finding| finding.check == name)
        .collect()
}

/// The graphics each finding of one check is about.
fn about(findings: &[Finding], name: &str) -> Vec<Vec<i64>> {
    of(findings, name)
        .iter()
        .map(|finding| finding.graphics.clone())
        .collect()
}

#[test]
fn a_diagram_with_nothing_wrong_has_nothing_found() {
    let document = open("features/flow.graffle");
    let mut fonts = Fonts::system();
    for canvas in &document.canvases {
        assert_eq!(check(canvas, None), Vec::new());
        // With text measured, nothing more is found but what depends on
        // the fonts of the machine: one it lacks, or one so large that the
        // smallest shape here cannot hold its text.
        let measured = check(canvas, Some(&mut fonts));
        let needs_fonts = |finding: &Finding| {
            CHECKS
                .iter()
                .any(|check| check.name == finding.check && check.needs_fonts)
        };
        assert!(measured.iter().all(needs_fonts), "{measured:?}");
    }
}

#[test]
fn findings_come_in_the_order_of_the_table_with_its_severities() {
    let mut session = flow();
    // Several mistakes at once: two shapes that overlap and are joined to
    // nothing, one of them off the canvas.
    add(
        &mut session,
        "Rectangle",
        Rect::new(700.0, 500.0, 120.0, 60.0),
        None,
    );
    add(
        &mut session,
        "Rectangle",
        Rect::new(650.0, 530.0, 120.0, 60.0),
        None,
    );
    let findings = found(&session);
    let place = |finding: &Finding| {
        CHECKS
            .iter()
            .position(|check| check.name == finding.check)
            .unwrap()
    };
    assert!(
        findings
            .windows(2)
            .all(|pair| place(&pair[0]) <= place(&pair[1]))
    );
    for finding in &findings {
        assert_eq!(finding.severity, CHECKS[place(finding)].severity);
    }
    let names: Vec<&str> = findings.iter().map(|finding| finding.check).collect();
    assert!(names.contains(&"overlap") && names.contains(&"off-canvas"));
    assert_eq!(of(&findings, "overlap")[0].severity, Severity::Warning);
}

#[test]
fn shapes_that_partly_cover_each_other_are_found() {
    let mut session = flow();
    let a = add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 300.0, 120.0, 60.0),
        None,
    );
    let b = add(
        &mut session,
        "Rectangle",
        Rect::new(560.0, 330.0, 120.0, 60.0),
        None,
    );
    let findings = found(&session);
    assert_eq!(about(&findings, "overlap"), [[a, b]]);
    assert!(of(&findings, "overlap")[0].message.contains("60×30"));

    // Side by side and touching, they do not overlap.
    session.undo();
    add(
        &mut session,
        "Rectangle",
        Rect::new(620.0, 300.0, 120.0, 60.0),
        None,
    );
    assert!(about(&found(&session), "overlap").is_empty());
}

/// A turned shape is judged by its outline, not by the upright box round
/// it (4 December 2026: an ellipse turned 45° was said to overlap squares
/// its outline did not reach).
#[test]
fn a_turned_shape_overlaps_only_where_its_outline_reaches() {
    // An ellipse 250 by 110, turned 45° about its middle (625, 355): its
    // long axis runs from the upper left to the lower right, and the box
    // round it, from (498, 228) to (752, 482), is empty at the lower left.
    let turned = |session: &mut Session| {
        let ellipse = add(
            session,
            "Circle",
            Rect::new(500.0, 300.0, 250.0, 110.0),
            None,
        );
        set(session, &[ellipse], "rotation", "45");
        ellipse
    };
    // A square across that empty corner of the box, partly in it and
    // partly out (as the boxes alone go, an overlap of 22×32), is clear of
    // the ellipse itself.
    let mut session = flow();
    turned(&mut session);
    add(
        &mut session,
        "Rectangle",
        Rect::new(480.0, 450.0, 40.0, 40.0),
        None,
    );
    assert!(about(&found(&session), "overlap").is_empty());

    // One across its edge, half in and half out, overlaps it, by about
    // what it covers and no more than the square.
    let mut session = flow();
    let ellipse = turned(&mut session);
    let square = add(
        &mut session,
        "Rectangle",
        Rect::new(566.0, 374.0, 40.0, 40.0),
        None,
    );
    let findings = found(&session);
    assert_eq!(about(&findings, "overlap"), [[ellipse, square]]);
    let message = &of(&findings, "overlap")[0].message;
    let size: Vec<f64> = message
        .rsplit(' ')
        .next()
        .unwrap()
        .split('×')
        .map(|number| number.parse().unwrap())
        .collect();
    assert!(
        size.iter().all(|side| *side > 5.0 && *side <= 41.0),
        "{message}"
    );

    // One wholly inside it is a shape with something in it.
    let mut session = flow();
    turned(&mut session);
    add(
        &mut session,
        "Rectangle",
        Rect::new(605.0, 335.0, 40.0, 40.0),
        None,
    );
    assert!(about(&found(&session), "overlap").is_empty());
}

#[test]
fn a_shape_inside_another_is_a_box_with_something_in_it_unless_it_is_hidden() {
    // The box behind and what it holds in front: how diagrams are drawn.
    let mut session = flow();
    add(
        &mut session,
        "Rectangle",
        Rect::new(480.0, 280.0, 200.0, 200.0),
        None,
    );
    add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 300.0, 40.0, 40.0),
        None,
    );
    let findings = found(&session);
    assert!(about(&findings, "overlap").is_empty());
    assert!(about(&findings, "covered").is_empty());

    // The other way round, the small one cannot be seen.
    let mut session = flow();
    let small = add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 300.0, 40.0, 40.0),
        None,
    );
    let big = add(
        &mut session,
        "Rectangle",
        Rect::new(480.0, 280.0, 200.0, 200.0),
        None,
    );
    let findings = found(&session);
    assert!(about(&findings, "overlap").is_empty());
    assert_eq!(about(&findings, "covered"), [[small, big]]);

    // Unless the one in front has no fill.
    set(&mut session, &[big], "fill", "none");
    assert!(about(&found(&session), "covered").is_empty());

    // A circle does not cover the corners of its box.
    let mut session = flow();
    add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 300.0, 12.0, 12.0),
        None,
    );
    add(
        &mut session,
        "Circle",
        Rect::new(500.0, 300.0, 200.0, 200.0),
        None,
    );
    assert!(about(&found(&session), "covered").is_empty());
    // It does cover what is in its middle.
    let mut session = flow();
    let middle = add(
        &mut session,
        "Rectangle",
        Rect::new(580.0, 380.0, 40.0, 40.0),
        None,
    );
    let circle = add(
        &mut session,
        "Circle",
        Rect::new(500.0, 300.0, 200.0, 200.0),
        None,
    );
    assert_eq!(about(&found(&session), "covered"), [[middle, circle]]);
}

#[test]
fn a_line_through_a_shape_it_does_not_join_is_found() {
    // Line #6 runs straight down from #2 to #3, at x = 140 from y = 260 to
    // 330. A shape put in its way is run through.
    let mut session = flow();
    let block = add(
        &mut session,
        "Rectangle",
        Rect::new(110.0, 280.0, 60.0, 30.0),
        None,
    );
    let findings = found(&session);
    assert_eq!(about(&findings, "line-through-shape"), [[6, block]]);

    // Beside the line, it is not.
    let mut session = flow();
    add(
        &mut session,
        "Rectangle",
        Rect::new(150.0, 280.0, 60.0, 30.0),
        None,
    );
    assert!(about(&found(&session), "line-through-shape").is_empty());

    // A box around both ends of a line is not run through by it.
    let mut session = flow();
    add(
        &mut session,
        "Rectangle",
        Rect::new(40.0, 20.0, 220.0, 400.0),
        None,
    );
    assert!(about(&found(&session), "line-through-shape").is_empty());
}

#[test]
fn a_line_that_cannot_be_seen_is_found() {
    // #1 is moved down onto #2: nothing is left of line #5 between them.
    let mut session = flow();
    session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![1],
            by: Vec2::new(0.0, 130.0),
        })
        .unwrap();
    let findings = found(&session);
    assert_eq!(about(&findings, "hidden-line"), [[5]]);
    assert!(of(&findings, "hidden-line")[0].message.contains("overlap"));
    assert_eq!(about(&findings, "overlap"), [[1, 2]]);
}

#[test]
fn a_free_end_at_a_shape_is_found() {
    // Deleting #3 lets go the head of line #6, which stays where it met
    // the outline of #3: (140, 329).
    let mut session = flow();
    session
        .apply(&Command::Delete {
            canvas: 0,
            graphics: vec![3],
            keep_lines: true,
        })
        .unwrap();
    assert!(about(&found(&session), "loose-end").is_empty());

    // A shape put under that end looks joined and is not.
    let under = add(
        &mut session,
        "Rectangle",
        Rect::new(100.0, 320.0, 80.0, 40.0),
        None,
    );
    let findings = found(&session);
    assert_eq!(about(&findings, "loose-end"), [[6, under]]);
    let message = &of(&findings, "loose-end")[0].message;
    assert!(
        message.contains("head") && message.contains("inside"),
        "{message}"
    );

    // So does one that stops a few points short of it.
    session.undo();
    let short = add(
        &mut session,
        "Rectangle",
        Rect::new(100.0, 334.0, 80.0, 40.0),
        None,
    );
    let findings = found(&session);
    assert_eq!(about(&findings, "loose-end"), [[6, short]]);
    assert!(of(&findings, "loose-end")[0].message.contains("5 from"));

    // One well away does not.
    session.undo();
    add(
        &mut session,
        "Rectangle",
        Rect::new(100.0, 400.0, 80.0, 40.0),
        None,
    );
    assert!(about(&found(&session), "loose-end").is_empty());
}

#[test]
fn a_label_off_its_line_is_found_where_the_document_is_believed() {
    // OmniGraffle saved `moved2` with one label where a rough route put it,
    // well off its line, and that is where it is drawn.
    let moved = open("probes/moved2.graffle");
    let findings = check(&moved.canvases[0], None);
    assert_eq!(about(&findings, "stray-label"), [[10, 7]]);
    assert!(
        of(&findings, "stray-label")[0]
            .message
            .contains("away from line #7")
    );

    // Given the route, it kept the label on the line. Given none, it saved
    // a rough route of its own, from the middle of the diamond down and
    // across, and put the label two fifths of the way along what is left
    // of that once it is cut at the diamond: 84 of 210 points, which is 14
    // along the level leg, and the label's middle is at 214. That is where
    // Diagrand reckons it too, now that an orthogonal line is cut where it
    // leaves its shape (4 December 2026); before, it counted from the
    // middle of the diamond, and called this label some way from its place.
    let routed = open("probes/moved-routed2.graffle");
    assert!(about(&check(&routed.canvases[0], None), "stray-label").is_empty());
    assert!(about(&check(&routed.canvases[1], None), "stray-label").is_empty());
    let label = routed.canvases[1].find(10).unwrap().bounds().unwrap();
    assert!((label.center().x - 214.0).abs() < 0.01);

    // A label whose line has no saved route is drawn where the line
    // carries it, whatever the document says of it: `flow.graffle` gives
    // its labels bounds that are a little off, and nothing is found.
    let flow = open("features/flow.graffle");
    assert!(about(&check(&flow.canvases[0], None), "stray-label").is_empty());
}

#[test]
fn a_label_over_a_shape_is_found() {
    // Two shapes 20 points apart, joined by a line whose label is far
    // wider than the gap.
    let mut session = flow();
    let a = add(
        &mut session,
        "Rectangle",
        Rect::new(400.0, 400.0, 100.0, 60.0),
        None,
    );
    let b = add(
        &mut session,
        "Rectangle",
        Rect::new(520.0, 400.0, 100.0, 60.0),
        None,
    );
    let (_, label) = connect(&mut session, a, b, Some("a label that is long"));
    let label = label.unwrap();
    let findings = found(&session);
    assert_eq!(about(&findings, "label-overlap"), [[label, a], [label, b]]);

    // With room for it, nothing is found.
    session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![b],
            by: Vec2::new(170.0, 0.0),
        })
        .unwrap();
    assert!(about(&found(&session), "label-overlap").is_empty());
}

#[test]
fn what_is_off_a_fixed_canvas_is_found_with_the_move_that_brings_it_back() {
    // The canvas is 800 by 600. #3 is 160 wide.
    let mut session = flow();
    set(&mut session, &[3], "x", "700");
    let findings = found(&session);
    let off = of(&findings, "off-canvas");
    assert_eq!(off.len(), 1);
    assert_eq!(off[0].graphics, [3]);
    assert!(
        off[0].message.contains("60 past the right"),
        "{}",
        off[0].message
    );
    assert_eq!(
        off[0].fix.as_deref(),
        Some(&["move", "#3", "--to", "640,330"].map(str::to_owned)[..])
    );

    // A canvas that grows to fit has no edge to pass.
    let mut document = (**session.document()).clone();
    std::sync::Arc::make_mut(&mut document.canvases[0]).set_sizing(CanvasSizing::Flexible);
    let findings = check(&document.canvases[0], None);
    assert!(about(&findings, "off-canvas").is_empty());
}

#[test]
fn broken_references_are_found() {
    // The hostile document has a line attached to a graphic that is not
    // there, a label of a line that is not there, and two graphics with
    // one number.
    let file = read_graffle_file(repository_document("hostile/untrusted-text.graffle")).unwrap();
    let document = Document::from_plist(&file.data).unwrap().document;
    let findings = check(&document.canvases[0], None);
    let dangling = of(&findings, "dangling");
    assert_eq!(dangling.len(), 2);
    assert!(dangling[0].message.contains("#404"));
    assert_eq!(dangling[1].graphics, [6]);
    assert_eq!(
        dangling[1].fix.as_deref(),
        Some(&["delete", "#6"].map(str::to_owned)[..])
    );
    assert_eq!(about(&findings, "duplicate-id"), [[3]]);
    // Nothing a message says comes from the document.
    for finding in &findings {
        assert!(
            finding.message.chars().all(|c| !c.is_control()),
            "{finding:?}"
        );
    }
}

#[test]
fn a_name_used_twice_is_found_with_a_new_name_for_one() {
    let mut session = flow();
    set(&mut session, &[2], "name", "start");
    let findings = found(&session);
    let twice = of(&findings, "duplicate-name");
    assert_eq!(twice.len(), 1);
    assert_eq!(twice[0].graphics, [1, 2]);
    assert_eq!(twice[0].subject.as_deref(), Some("start"));
    assert!(twice[0].message.contains("#1 and #2 both"));
    assert_eq!(
        twice[0].fix.as_deref(),
        Some(&["set", "#2", "name=start-2"].map(str::to_owned)[..])
    );
    assert_eq!(twice[0].severity, Severity::Note);
}

#[test]
fn lines_that_cross_are_found() {
    let mut session = flow();
    let a = add(
        &mut session,
        "Rectangle",
        Rect::new(400.0, 300.0, 60.0, 40.0),
        None,
    );
    let b = add(
        &mut session,
        "Rectangle",
        Rect::new(700.0, 500.0, 60.0, 40.0),
        None,
    );
    let c = add(
        &mut session,
        "Rectangle",
        Rect::new(700.0, 300.0, 60.0, 40.0),
        None,
    );
    let d = add(
        &mut session,
        "Rectangle",
        Rect::new(400.0, 500.0, 60.0, 40.0),
        None,
    );
    let (down, _) = connect(&mut session, a, b, None);
    let (up, _) = connect(&mut session, c, d, None);
    let findings = found(&session);
    assert_eq!(about(&findings, "crossing"), [[down, up]]);
    assert!(of(&findings, "crossing")[0].message.contains("(580, 420)"));

    // Two lines from one shape meet there and do not cross.
    let mut session = flow();
    let a = add(
        &mut session,
        "Rectangle",
        Rect::new(400.0, 300.0, 60.0, 40.0),
        None,
    );
    let b = add(
        &mut session,
        "Rectangle",
        Rect::new(700.0, 500.0, 60.0, 40.0),
        None,
    );
    let c = add(
        &mut session,
        "Rectangle",
        Rect::new(700.0, 300.0, 60.0, 40.0),
        None,
    );
    connect(&mut session, a, b, None);
    connect(&mut session, a, c, None);
    assert!(about(&found(&session), "crossing").is_empty());
}

#[test]
fn things_almost_lined_up_are_found_with_the_place_that_lines_them_up() {
    // #1, #2 and #3 share a middle, at x = 140. #3 is nudged 2 to the
    // right.
    let mut session = flow();
    set(&mut session, &[3], "x", "62");
    let findings = found(&session);
    let near = of(&findings, "near-miss");
    assert_eq!(about(&findings, "near-miss"), [[3, 1], [3, 2]]);
    assert!(
        near[0]
            .message
            .contains("middles of #1 and #3 are 2 apart on x")
    );
    let fix = ["set", "#3", "x=60"].map(str::to_owned);
    assert!(
        near.iter()
            .all(|finding| finding.fix.as_deref() == Some(&fix[..]))
    );
    assert!(
        near.iter()
            .all(|finding| finding.severity == Severity::Note)
    );

    // Edges count too: a shape of another width whose left edge is a point
    // from that of #3, which is at 60.
    let mut session = flow();
    let below = add(
        &mut session,
        "Rectangle",
        Rect::new(61.0, 450.0, 100.0, 40.0),
        None,
    );
    let findings = found(&session);
    assert_eq!(about(&findings, "near-miss"), [[below, 3]]);
    let near = of(&findings, "near-miss");
    assert!(
        near[0].message.contains("left edges of #3"),
        "{}",
        near[0].message
    );
    assert_eq!(
        near[0].fix.as_deref(),
        Some(&["set".to_owned(), format!("#{below}"), "x=60".to_owned()][..])
    );

    // Lined up one way, two things are lined up, however near a miss they
    // are another way.
    // (#11 is 180 wide, at x = 560.)
    let mut session = flow();
    add(
        &mut session,
        "Rectangle",
        Rect::new(560.0, 450.0, 179.0, 40.0),
        None,
    );
    assert!(about(&found(&session), "near-miss").is_empty());
}

/// A shape with no lines to or from it is common in a diagram, and is no
/// finding (the owner's word, 5 December 2026): there was a check for it
/// until then.
#[test]
fn a_shape_joined_to_nothing_is_no_finding() {
    let mut session = flow();
    let before = found(&session).len();
    let alone = add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 400.0, 100.0, 60.0),
        None,
    );
    let findings = found(&session);
    assert_eq!(findings.len(), before);
    assert!(
        findings
            .iter()
            .all(|finding| !finding.graphics.contains(&alone))
    );
    assert!(CHECKS.iter().all(|check| check.name != "isolated"));
}

#[test]
fn a_shape_of_which_nothing_shows_is_noted_with_the_command_that_removes_it() {
    let mut session = flow();
    let ghost = add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 400.0, 100.0, 60.0),
        None,
    );
    set(&mut session, &[ghost], "fill", "none");
    assert!(about(&found(&session), "invisible").is_empty());
    set(&mut session, &[ghost], "stroke", "none");
    let findings = found(&session);
    let invisible = of(&findings, "invisible");
    assert_eq!(invisible.len(), 1);
    assert_eq!(
        invisible[0].fix.as_deref(),
        Some(&["delete".to_owned(), format!("#{ghost}")][..])
    );
    // With text, it is a caption.
    set(&mut session, &[ghost], "text", "seen");
    assert!(about(&found(&session), "invisible").is_empty());
}

#[test]
fn only_so_many_findings_of_a_kind_are_given() {
    let mut session = flow();
    // Twenty shapes of which nothing shows, in a staggered column.
    for index in 0..20 {
        let step = f64::from(index);
        let bounds = Rect::new(300.0 + step * 17.0, 300.0 + step * 13.0, 9.0, 7.0);
        let ghost = add(&mut session, "Rectangle", bounds, None);
        set(&mut session, &[ghost], "fill", "none");
        set(&mut session, &[ghost], "stroke", "none");
    }
    let findings = found(&session);
    let invisible = of(&findings, "invisible");
    assert_eq!(invisible.len(), 13);
    assert_eq!(invisible[12].message, "and 8 more of the same kind");
    assert!(invisible[12].graphics.is_empty());
}

#[test]
fn layers_that_do_not_show_are_not_looked_at() {
    let mut session = flow();
    add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 300.0, 120.0, 60.0),
        None,
    );
    add(
        &mut session,
        "Rectangle",
        Rect::new(560.0, 330.0, 120.0, 60.0),
        None,
    );
    assert!(!found(&session).is_empty());
    let mut document = (**session.document()).clone();
    let canvas = std::sync::Arc::make_mut(&mut document.canvases[0]);
    for layer in &mut canvas.layers {
        std::sync::Arc::make_mut(layer).visible = false;
    }
    assert_eq!(check(&document.canvases[0], None), Vec::new());
}

#[test]
fn text_too_long_for_its_shape_is_found_with_the_size_that_holds_it() {
    let mut fonts = Fonts::system();
    let mut measured = |session: &Session| -> Vec<Finding> {
        check(&session.document().canvases[0], Some(&mut fonts))
    };
    // Whatever the font, this does not fit in a box 60 by 24.
    let mut session = flow();
    let long = "A sentence far too long to be held by so small a box as this one";
    let small = add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 300.0, 60.0, 24.0),
        Some(long),
    );
    let findings = measured(&session);
    let overflow = of(&findings, "text-overflow");
    assert_eq!(overflow.len(), 1);
    assert_eq!(overflow[0].graphics, [small]);
    assert_eq!(overflow[0].severity, Severity::Warning);

    // The fix is a `set` of a height, and with it the text fits.
    let fix = overflow[0].fix.clone().unwrap();
    assert_eq!(&fix[..2], ["set".to_owned(), format!("#{small}")]);
    for word in &fix[2..] {
        let (name, value) = word.split_once('=').unwrap();
        assert!(matches!(name, "width" | "height"), "{word}");
        set(&mut session, &[small], name, value);
    }
    assert!(of(&measured(&session), "text-overflow").is_empty());

    // Without wrapping, it is the width that must grow.
    let mut session = flow();
    let wide = add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 300.0, 60.0, 40.0),
        Some(long),
    );
    set(&mut session, &[wide], "text.wrap", "no");
    let findings = measured(&session);
    let fix = of(&findings, "text-overflow")[0].fix.clone().unwrap();
    assert!(fix[2].starts_with("width="), "{fix:?}");
    for word in &fix[2..] {
        let (name, value) = word.split_once('=').unwrap();
        set(&mut session, &[wide], name, value);
    }
    assert!(of(&measured(&session), "text-overflow").is_empty());

    // A word in a roomy box is fine, and text with no box around it has
    // nothing to run out of.
    let mut session = flow();
    add(
        &mut session,
        "Rectangle",
        Rect::new(400.0, 300.0, 300.0, 200.0),
        Some("Fits"),
    );
    let bare = add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 550.0, 30.0, 12.0),
        Some(long),
    );
    set(&mut session, &[bare], "fill", "none");
    set(&mut session, &[bare], "stroke", "none");
    assert!(of(&measured(&session), "text-overflow").is_empty());

    // Without fonts, text is not measured at all.
    let mut session = flow();
    add(
        &mut session,
        "Rectangle",
        Rect::new(500.0, 300.0, 60.0, 24.0),
        Some(long),
    );
    assert!(of(&found(&session), "text-overflow").is_empty());
}

#[test]
fn a_font_the_machine_lacks_is_noted_once_with_who_asks_for_it() {
    // No machine has this font.
    let mut fonts = Fonts::system();
    let mut session = flow();
    let a = add(
        &mut session,
        "Rectangle",
        Rect::new(400.0, 300.0, 200.0, 100.0),
        Some("One"),
    );
    let b = add(
        &mut session,
        "Rectangle",
        Rect::new(400.0, 450.0, 200.0, 100.0),
        Some("Two"),
    );
    set(&mut session, &[a, b], "font", "NoSuchFontAnywhere-Regular");
    let findings = check(&session.document().canvases[0], Some(&mut fonts));
    let missing: Vec<&Finding> = of(&findings, "font-missing")
        .into_iter()
        .filter(|finding| finding.subject.as_deref() == Some("NoSuchFontAnywhere-Regular"))
        .collect();
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].graphics, [a, b]);
    assert!(missing[0].message.contains("2 objects ask"));
    assert_eq!(missing[0].severity, Severity::Note);
}

/// Every fix a check gives, over every document of the repository's, is
/// one `fix_commands` turns into the engine's commands, which can be
/// carried out; and carried out, nearly every one puts its finding right
/// (4 December 2026, for the window, which cannot run a command line's
/// words). A fix that leaves its finding is counted, and there are few.
#[test]
fn every_fix_a_check_gives_is_one_the_engine_can_carry_out() {
    use diagrand_engine::check::fix_commands;
    let mut fonts = Fonts::system();
    let (mut fixes, mut righted) = (0, 0);
    for path in diagrand_corpus::repository_documents() {
        let Ok(file) = read_graffle_file(&path) else {
            continue;
        };
        let Ok(loaded) = Document::from_plist(&file.data) else {
            continue;
        };
        let document = loaded.document;
        for (index, canvas) in document.canvases.iter().enumerate() {
            for finding in check(canvas, Some(&mut fonts)) {
                let Some(fix) = &finding.fix else {
                    continue;
                };
                fixes += 1;
                let commands = fix_commands(fix, canvas, index)
                    .unwrap_or_else(|| panic!("{}: {fix:?} is not understood", path.display()));
                let mut session = Session::new(document.clone());
                session.apply_all(&commands).unwrap_or_else(|error| {
                    panic!("{}: {fix:?} cannot be carried out: {error}", path.display())
                });
                let after = check(&session.document().canvases[index], Some(&mut fonts));
                if !after
                    .iter()
                    .any(|other| other.check == finding.check && other.graphics == finding.graphics)
                {
                    righted += 1;
                }
            }
        }
    }
    assert!(fixes >= 8, "{fixes} fixes found");
    assert!(
        righted * 10 >= fixes * 8,
        "only {righted} of {fixes} fixes put their finding right"
    );
    eprintln!("{righted} of {fixes} fixes put their finding right");
}

/// The fixes no document of the repository's calls for are carried out
/// too: a shape a little off the size of three like it is resized, a row
/// spaced a little unevenly is spaced out, and a line laid over another is
/// bent aside; each then put right.
#[test]
fn resizing_spacing_and_bending_fixes_are_carried_out() {
    use diagrand_engine::check::fix_commands;
    let mut session = Session::new(Document::new());
    let row: Vec<i64> = [0.0, 140.0, 280.0, 423.0]
        .iter()
        .map(|x| {
            add(
                &mut session,
                "Rectangle",
                Rect::new(*x, 0.0, 100.0, 60.0),
                None,
            )
        })
        .collect();
    let odd = add(
        &mut session,
        "Rectangle",
        Rect::new(0.0, 300.0, 104.0, 60.0),
        None,
    );
    let (a, b) = (
        add(
            &mut session,
            "Circle",
            Rect::new(0.0, 500.0, 40.0, 40.0),
            None,
        ),
        add(
            &mut session,
            "Circle",
            Rect::new(300.0, 500.0, 40.0, 40.0),
            None,
        ),
    );
    connect(&mut session, a, b, None);
    connect(&mut session, a, b, None);
    let findings = found(&session);
    for (name, verb) in [
        ("odd-size", "resize"),
        ("uneven-gaps", "distribute"),
        ("doubled-line", "bend"),
    ] {
        let finding = of(&findings, name)
            .first()
            .copied()
            .unwrap_or_else(|| panic!("no {name} in {findings:#?}"));
        let fix = finding.fix.clone().unwrap();
        assert_eq!(fix[0], verb, "{fix:?}");
        let canvas = &session.document().canvases[0];
        let commands = fix_commands(&fix, canvas, 0).unwrap();
        let mut fixed = Session::new(Document::clone(session.document()));
        fixed.apply_all(&commands).unwrap();
        assert!(
            !of(&found(&fixed), name)
                .iter()
                .any(|after| after.graphics == finding.graphics),
            "{name} is still found after {fix:?}"
        );
    }
    let _ = (row, odd);
}
