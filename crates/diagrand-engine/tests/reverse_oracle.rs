//! What OmniGraffle made of a document that it did not write.
//!
//! `corpus/features/flow.graffle` is written by `corpus/make_fixtures.py`,
//! with only the keys a diagram needs. `flow2.graffle` is that document after
//! OmniGraffle 7.26.1 opened it and saved it again. Comparing the two shows
//! what OmniGraffle accepts, what it keeps, and what it works out for itself.
//!
//! If `flow.graffle` is ever changed, `flow2.graffle` must be made again by
//! hand, and this test will say so.

use diagrand_corpus::repository_document;
use diagrand_engine::graph::{Graph, text_of};
use diagrand_format::graffle::read_graffle_file;
use diagrand_format::plist_io::Value;
use diagrand_model::{Canvas, Color, Document, Graphic, GraphicKind, ImageSizing};

fn open(name: &str) -> (Document, Value) {
    let file = read_graffle_file(repository_document(name)).unwrap();
    let loaded = Document::from_plist(&file.data).unwrap();
    assert!(loaded.issues.is_empty(), "{name}: {:?}", loaded.issues);
    (loaded.document, file.data)
}

/// Every graphic of a canvas with its depth, back to front.
fn graphics(canvas: &Canvas) -> Vec<(&Graphic, usize)> {
    let mut all = Vec::new();
    canvas.walk(|graphic, depth| all.push((graphic, depth)));
    all
}

fn hex(color: &Option<Color>) -> Option<String> {
    color.as_ref().map(Color::hex)
}

#[test]
fn omnigraffle_keeps_what_diagrand_wrote() {
    let (ours, _) = open("features/flow.graffle");
    let (theirs, _) = open("features/flow2.graffle");
    assert_eq!(ours.version, theirs.version);
    assert_eq!(ours.canvases.len(), theirs.canvases.len());

    for (ours, theirs) in ours.canvases.iter().zip(&theirs.canvases) {
        let canvas = &ours.name;
        assert_eq!(ours.id, theirs.id);
        assert_eq!(ours.name, theirs.name);
        assert_eq!(ours.size, theirs.size, "{canvas}");
        assert_eq!(ours.sizing, theirs.sizing, "{canvas}");
        assert_eq!(ours.grid.spacing, theirs.grid.spacing, "{canvas}");
        assert_eq!(ours.grid.snaps, theirs.grid.snaps, "{canvas}");

        assert_eq!(ours.layers.len(), theirs.layers.len(), "{canvas}");
        for (ours, theirs) in ours.layers.iter().zip(&theirs.layers) {
            assert_eq!(ours.name, theirs.name);
            assert_eq!(
                (ours.visible, ours.prints, ours.locked),
                (theirs.visible, theirs.prints, theirs.locked),
                "{canvas} / {}",
                ours.name
            );
            let ids = |layer: &diagrand_model::Layer| -> Vec<i64> {
                layer.graphics.iter().map(|graphic| graphic.id).collect()
            };
            assert_eq!(ids(ours), ids(theirs), "IDs and stacking order are kept");
        }

        let (ours_all, theirs_all) = (graphics(ours), graphics(theirs));
        assert_eq!(ours_all.len(), theirs_all.len(), "{canvas}");
        for ((ours, depth), (theirs, their_depth)) in ours_all.into_iter().zip(theirs_all) {
            let place = format!("{canvas} #{}", ours.id);
            assert_eq!((ours.id, depth), (theirs.id, their_depth), "{place}");
            assert_eq!(ours.name, theirs.name, "{place}");
            assert_eq!(ours.rotation, theirs.rotation, "{place}");
            assert_eq!(
                (ours.flipped_horizontally, ours.flipped_vertically),
                (theirs.flipped_horizontally, theirs.flipped_vertically),
                "{place}"
            );
            assert_eq!(ours.magnets, theirs.magnets, "{place}");
            assert_eq!(text_of(ours), text_of(theirs), "{place}");

            // Style comes back meaning the same, though not always spelled
            // the same: a white fill and an arrowhead of "0" are defaults,
            // and OmniGraffle does not write defaults.
            let (style, their_style) = (&ours.style, &theirs.style);
            let is_group = matches!(ours.kind, GraphicKind::Group(_) | GraphicKind::Table(_));
            // A group draws nothing of its own. We left the table without a
            // style; OmniGraffle gave it one that says so.
            if !is_group {
                assert_eq!(style.fill.draws, their_style.fill.draws, "{place}");
                assert_eq!(style.stroke.draws, their_style.stroke.draws, "{place}");
                assert_eq!(style.shadow.draws, their_style.shadow.draws, "{place}");
            }
            assert_eq!(style.fill.kind, their_style.fill.kind, "{place}");
            assert_eq!(
                style.fill.effective_color().hex(),
                their_style.fill.effective_color().hex(),
                "{place}"
            );
            assert_eq!(
                hex(&style.fill.gradient_color),
                hex(&their_style.fill.gradient_color),
                "{place}"
            );
            assert_eq!(
                hex(&style.stroke.color),
                hex(&their_style.stroke.color),
                "{place}"
            );
            assert_eq!(style.stroke.width, their_style.stroke.width, "{place}");
            assert_eq!(style.stroke.pattern, their_style.stroke.pattern, "{place}");
            assert_eq!(
                style.stroke.corner_radius, their_style.stroke.corner_radius,
                "{place}"
            );
            assert_eq!(style.stroke.routing, their_style.stroke.routing, "{place}");
            assert_eq!(
                style.stroke.head_arrow, their_style.stroke.head_arrow,
                "{place}"
            );
            assert_eq!(
                style.stroke.tail_arrow, their_style.stroke.tail_arrow,
                "{place}"
            );

            match (&ours.kind, &theirs.kind) {
                (GraphicKind::Shape(ours), GraphicKind::Shape(theirs)) => {
                    // `Star` is an old name that OmniGraffle replaces.
                    let renamed =
                        (ours.shape.as_str(), theirs.shape.as_str()) == ("Star", "AdjustableStar");
                    assert!(ours.shape == theirs.shape || renamed, "{place}");
                    assert_eq!(ours.text_fit, theirs.text_fit, "{place}");
                    assert_eq!(ours.wraps, theirs.wraps, "{place}");
                    assert_eq!(ours.image, theirs.image, "{place}");
                    match (&ours.label_of, &theirs.label_of) {
                        (None, None) => assert_eq!(ours.bounds, theirs.bounds, "{place}"),
                        (Some(ours), Some(theirs)) => {
                            // A label's bounds are worked out from its line,
                            // so OmniGraffle moved ours; and it keeps the
                            // position in single precision.
                            assert_eq!(ours.line, theirs.line, "{place}");
                            assert_eq!(ours.offset, theirs.offset, "{place}");
                            assert_eq!(ours.orientation, theirs.orientation, "{place}");
                            assert_eq!(ours.position as f32, theirs.position as f32, "{place}");
                        }
                        _ => panic!("{place}: a label is no longer one"),
                    }
                }
                (GraphicKind::Line(ours), GraphicKind::Line(theirs)) => {
                    assert_eq!(ours.points.len(), theirs.points.len(), "{place}");
                    for (ours, theirs) in [(&ours.tail, &theirs.tail), (&ours.head, &theirs.head)] {
                        let end = |end: &Option<diagrand_model::Connection>| {
                            end.as_ref().map(|end| (end.target, end.magnet))
                        };
                        assert_eq!(end(ours), end(theirs), "{place}");
                    }
                    if ours.tail.is_none() && ours.head.is_none() {
                        assert_eq!(ours.points, theirs.points, "{place}");
                    }
                }
                (GraphicKind::Group(ours), GraphicKind::Group(theirs))
                | (GraphicKind::Table(ours), GraphicKind::Table(theirs)) => {
                    assert_eq!(ours.connects_as_one, theirs.connects_as_one, "{place}");
                }
                _ => panic!("{place}: the kind of graphic changed"),
            }
        }

        assert_eq!(
            Graph::of(ours),
            Graph::of(theirs),
            "{canvas}: the same graph"
        );
    }
}

/// OmniGraffle recomputes the stored points of attached ends when it opens a
/// document. What it stores is where the end is *aimed*, not where the line
/// is seen to stop: the centre of the target, or the magnet.
#[test]
fn omnigraffle_aims_attached_ends_at_centres_and_magnets() {
    let (theirs, _) = open("features/flow2.graffle");
    let canvas = &theirs.canvases[0];
    let mut checked = 0;
    canvas.walk(|graphic, _| {
        let Some(line) = graphic.as_line() else {
            return;
        };
        let ends = [
            (&line.tail, line.points.first().unwrap()),
            (&line.head, line.points.last().unwrap()),
        ];
        for (connection, point) in ends {
            let connection = connection.as_ref().unwrap();
            let target = canvas.find(connection.target).unwrap();
            let bounds = target.bounds().unwrap();
            let expected = match connection.magnet {
                // A magnet is given in a square from -1 to 1 across the bounds.
                Some(magnet) => {
                    let magnet = target.magnets[magnet as usize - 1];
                    let centre = bounds.center();
                    diagrand_model::Point::new(
                        centre.x + magnet.x * bounds.width / 2.0,
                        centre.y + magnet.y * bounds.height / 2.0,
                    )
                }
                None => bounds.center(),
            };
            // Whatever the line's kind: an orthogonal line's route begins on
            // the outline, but its stored end is the middle like any other.
            assert_eq!(*point, expected, "#{}", graphic.id);
            checked += 1;
        }
    });
    assert_eq!(checked, 6);
}

/// What OmniGraffle adds for itself: a routed path for every line, a preview,
/// and the settings it keeps in every document.
#[test]
fn omnigraffle_adds_what_it_derives() {
    let (_, ours) = open("features/flow.graffle");
    let (_, theirs) = open("features/flow2.graffle");
    let (ours, theirs) = (
        ours.as_dictionary().unwrap(),
        theirs.as_dictionary().unwrap(),
    );

    // None of these were in the document it opened, so none are required.
    for key in [
        "ApplicationVersion",
        "PrintInfo",
        "WindowInfo",
        "MasterSheets",
        "!Preview",
    ] {
        assert!(!ours.contains_key(key), "{key}");
        assert!(theirs.contains_key(key), "{key}");
    }
    // A flat document carries its preview inside the plist.
    let preview = theirs["!Preview"].as_dictionary().unwrap();
    assert_eq!(preview["type"].as_string(), Some("public.jpeg"));
    assert!(
        preview["data"]
            .as_data()
            .unwrap()
            .starts_with(&[0xFF, 0xD8])
    );

    fn lines(value: &Value, found: &mut Vec<bool>) {
        match value {
            Value::Dictionary(dict) => {
                if dict.get("Class").and_then(Value::as_string) == Some("LineGraphic") {
                    found.push(dict.contains_key("LogicalPath"));
                }
                dict.values().for_each(|value| lines(value, found));
            }
            Value::Array(array) => array.iter().for_each(|value| lines(value, found)),
            _ => {}
        }
    }
    let (mut before, mut after) = (Vec::new(), Vec::new());
    lines(&Value::Dictionary(ours.clone()), &mut before);
    lines(&Value::Dictionary(theirs.clone()), &mut after);
    assert_eq!(before, [false; 4], "we wrote no routed paths");
    assert_eq!(after, [true; 4], "OmniGraffle routed every line itself");
}

/// OmniGraffle does not write a value that equals its default. So
/// `corpus/probes/defaults.graffle` states candidate values, one to a shape,
/// and `defaults2.graffle` is that document as OmniGraffle saved it: where a
/// key has gone, the value it held was the default.
///
/// That makes the pair a test of the defaults in the model. If the model has
/// a default right, a shape reads the same whether the value is stated or
/// left out, and so the two documents read the same throughout.
#[test]
fn the_models_defaults_are_omnigraffles() {
    let (stated, _) = open("probes/defaults.graffle");
    let (saved, _) = open("probes/defaults2.graffle");
    let (stated, saved) = (graphics(&stated.canvases[0]), graphics(&saved.canvases[0]));
    assert_eq!(stated.len(), saved.len());

    let mut compared = 0;
    for ((stated, _), (saved, _)) in stated.into_iter().zip(saved) {
        assert_eq!(stated.id, saved.id);
        let place = format!("#{} {:?}", stated.id, stated.name.as_deref().unwrap_or(""));

        assert_eq!(stated.rotation, saved.rotation, "{place}");
        assert_eq!(
            stated.flipped_horizontally, saved.flipped_horizontally,
            "{place}"
        );
        assert_eq!(
            stated.flipped_vertically, saved.flipped_vertically,
            "{place}"
        );
        assert_eq!(stated.locked, saved.locked, "{place}");
        assert_eq!(
            stated.allows_connections, saved.allows_connections,
            "{place}"
        );
        assert_eq!(
            stated.font.effective_font(),
            saved.font.effective_font(),
            "{place}"
        );
        assert_eq!(
            stated.font.effective_size(),
            saved.font.effective_size(),
            "{place}"
        );

        // OmniGraffle gives every group a style in which nothing draws, and
        // every line a fill that does not draw; neither has anything to show.
        let (style, saved_style) = (&stated.style, &saved.style);
        let is_group = matches!(stated.kind, GraphicKind::Group(_));
        let is_line = matches!(stated.kind, GraphicKind::Line(_));
        if !is_group {
            if !is_line {
                assert_eq!(style.fill.draws, saved_style.fill.draws, "{place}");
            }
            assert_eq!(style.stroke.draws, saved_style.stroke.draws, "{place}");
            assert_eq!(style.shadow.draws, saved_style.shadow.draws, "{place}");
        }
        assert_eq!(style.fill.kind, saved_style.fill.kind, "{place}");
        assert_eq!(
            style.fill.effective_color().to_rgba8(),
            saved_style.fill.effective_color().to_rgba8(),
            "{place}"
        );

        let (stroke, saved_stroke) = (&style.stroke, &saved_style.stroke);
        assert_eq!(
            stroke.effective_color().to_rgba8(),
            saved_stroke.effective_color().to_rgba8(),
            "{place}"
        );
        assert_eq!(stroke.width, saved_stroke.width, "{place}");
        assert_eq!(stroke.cap, saved_stroke.cap, "{place}");
        assert_eq!(stroke.join, saved_stroke.join, "{place}");
        assert_eq!(stroke.pattern, saved_stroke.pattern, "{place}");
        assert_eq!(stroke.corner_radius, saved_stroke.corner_radius, "{place}");
        assert_eq!(stroke.routing, saved_stroke.routing, "{place}");
        assert_eq!(stroke.head_arrow, saved_stroke.head_arrow, "{place}");
        assert_eq!(stroke.tail_arrow, saved_stroke.tail_arrow, "{place}");
        assert_eq!(stroke.head_scale, saved_stroke.head_scale, "{place}");
        assert_eq!(stroke.tail_scale, saved_stroke.tail_scale, "{place}");

        let (shadow, saved_shadow) = (&style.shadow, &saved_style.shadow);
        assert_eq!(shadow.offset, saved_shadow.offset, "{place}");
        assert_eq!(shadow.blur, saved_shadow.blur, "{place}");
        assert_eq!(shadow.beneath, saved_shadow.beneath, "{place}");
        assert_eq!(
            shadow.effective_color().to_rgba8(),
            saved_shadow.effective_color().to_rgba8(),
            "{place}"
        );

        match (&stated.kind, &saved.kind) {
            (GraphicKind::Shape(stated), GraphicKind::Shape(saved)) => {
                assert_eq!(stated.shape, saved.shape, "{place}");
                assert_eq!(stated.text.alignment, saved.text.alignment, "{place}");
                assert_eq!(stated.text.side_padding, saved.text.side_padding, "{place}");
                assert_eq!(
                    stated.text.vertical_padding, saved.text.vertical_padding,
                    "{place}"
                );
                assert_eq!(stated.text_placement, saved.text_placement, "{place}");
                assert_eq!(stated.text_fit, saved.text_fit, "{place}");
                assert_eq!(stated.wraps, saved.wraps, "{place}");
                let position = |shape: &diagrand_model::Shape| {
                    shape
                        .label_of
                        .as_ref()
                        .map(|label| (label.position as f32, label.offset))
                };
                assert_eq!(position(stated), position(saved), "{place}");
            }
            (GraphicKind::Line(stated), GraphicKind::Line(saved)) => {
                let end = |end: &Option<diagrand_model::Connection>| {
                    end.as_ref().map(|end| (end.target, end.magnet))
                };
                assert_eq!(end(&stated.tail), end(&saved.tail), "{place}");
                assert_eq!(end(&stated.head), end(&saved.head), "{place}");
            }
            (GraphicKind::Group(stated), GraphicKind::Group(saved)) => {
                assert_eq!(stated.connects_as_one, saved.connects_as_one, "{place}");
            }
            _ => panic!("{place}: the kind of graphic changed"),
        }
        compared += 1;
    }
    assert_eq!(compared, 101);
}

/// `corpus/probes/images.graffle` gives sixteen shapes the same image and
/// says in sixteen ways how it should be fitted; `images2.graffle` is
/// OmniGraffle's copy. The copy is OmniGraffle's own reading, so the model
/// must read each shape of the two documents alike: what OmniGraffle took a
/// spelling to mean is what Diagrand takes it to mean. The picture that came
/// with the copy shows how each is drawn (`Plan/research/reverse-oracle.md`).
#[test]
fn the_model_reads_image_sizes_as_omnigraffle_did() {
    use ImageSizing::{Manual, Stretched, Tiled};
    let (ours, _) = open("probes/images.graffle");
    let (theirs, _) = open("probes/images2.graffle");
    // What OmniGraffle made of each shape, by the shape's number.
    let made = [
        (1, Stretched, None),
        (2, Stretched, None),
        (3, Tiled, None),
        (4, Tiled, None),
        // A manual size with no scale and no offset was taken back.
        (5, Stretched, None),
        (6, Stretched, None),
        // `ImageSizing` is not a key.
        (7, Stretched, None),
        (8, Stretched, None),
        (9, Stretched, None),
        (10, Stretched, None),
        (11, Manual, Some((2.0, 2.0))),
        (12, Manual, Some((2.0, 1.0))),
        // Kept as manual. Its offset carries it out of the shape.
        (13, Manual, None),
        (14, Tiled, Some((0.5, 0.5))),
        (15, Tiled, None),
        // `Crop` is not a key either.
        (16, Stretched, None),
    ];
    for document in [&ours, &theirs] {
        let canvas = &document.canvases[0];
        let shapes = graphics(canvas);
        assert_eq!(shapes.len(), made.len());
        for (id, sizing, scale) in made {
            let shape = shapes
                .iter()
                .find(|(graphic, _)| graphic.id == id)
                .and_then(|(graphic, _)| graphic.as_shape())
                .unwrap_or_else(|| panic!("shape {id} is missing"));
            assert_eq!(shape.image, Some(1), "shape {id}");
            assert_eq!(shape.image_sizing, sizing, "shape {id}");
            assert_eq!(shape.image_scale, scale, "shape {id}");
            let opacity = if id == 10 { 0.5 } else { 1.0 };
            assert_eq!(shape.image_opacity, opacity, "shape {id}");
        }
    }
    // OmniGraffle kept the offset it was given.
    let moved = graphics(&theirs.canvases[0])
        .into_iter()
        .find(|(graphic, _)| graphic.id == 13)
        .and_then(|(graphic, _)| graphic.as_shape())
        .and_then(|shape| shape.image_offset);
    assert_eq!(moved, Some(diagrand_model::Point::new(10.0, 5.0)));
}

/// `corpus/probes/image-offsets.graffle` gives every image a scale and most
/// an offset. `image-offsets2.graffle` is OmniGraffle's copy, and
/// `image-offsets3.graffle` its copy of that copy.
///
/// In the first copy it left out each scale of one and kept each manual size
/// and offset; its picture shows what an offset does. The second copy shows
/// what leaving out the scale costs: the first shape, a manual size at scale
/// one with no offset, has nothing left to mark it but `ManualSizeImage`, and
/// OmniGraffle read it back as stretched. Diagrand reads each generation as
/// OmniGraffle went on to (`Plan/research/reverse-oracle.md`).
#[test]
fn a_manual_size_needs_a_scale_or_an_offset_to_be_read_as_one() {
    use ImageSizing::{Manual, Stretched, Tiled};
    let (ours, _) = open("probes/image-offsets.graffle");
    let (second, _) = open("probes/image-offsets2.graffle");
    let (third, _) = open("probes/image-offsets3.graffle");
    let shape_of = |document: &Document, id: i64| {
        graphics(&document.canvases[0])
            .into_iter()
            .find(|(graphic, _)| graphic.id == id)
            .and_then(|(graphic, _)| graphic.as_shape().cloned())
            .unwrap_or_else(|| panic!("shape {id} is missing"))
    };
    let point = |x, y| Some(diagrand_model::Point::new(x, y));
    // Each shape after the first: how it is fitted, the scale OmniGraffle
    // kept, the offset. These came through both copies unchanged.
    let kept = [
        (2, Manual, None, point(10.0, 5.0)),
        (3, Manual, None, point(-20.0, 0.0)),
        (4, Manual, None, point(0.0, 15.0)),
        (5, Manual, None, point(0.25, 0.25)),
        (6, Manual, Some((2.0, 2.0)), point(10.0, 5.0)),
        (7, Tiled, None, point(10.0, 5.0)),
        (8, Tiled, Some((0.5, 0.5)), point(10.0, 5.0)),
    ];
    for (id, sizing, scale, offset) in kept {
        for (document, generation) in [(&ours, 1), (&second, 2), (&third, 3)] {
            let shape = shape_of(document, id);
            assert_eq!(
                shape.image_sizing, sizing,
                "shape {id}, generation {generation}"
            );
            assert_eq!(
                shape.image_offset, offset,
                "shape {id}, generation {generation}"
            );
            // Diagrand stated a scale of one for each manual size;
            // OmniGraffle did not keep it.
            let stated = generation == 1 && scale.is_none() && sizing == Manual;
            let wanted = if stated { Some((1.0, 1.0)) } else { scale };
            assert_eq!(
                shape.image_scale, wanted,
                "shape {id}, generation {generation}"
            );
        }
    }

    // The first shape. As Diagrand wrote it, with its scale, it is manual,
    // and OmniGraffle drew it so.
    assert_eq!(shape_of(&ours, 1).image_sizing, Manual);
    assert_eq!(shape_of(&ours, 1).image_scale, Some((1.0, 1.0)));
    // As OmniGraffle saved it, without the scale, it is one OmniGraffle
    // reads as stretched: so it is read here, and so the third generation
    // says outright.
    let saved = shape_of(&second, 1);
    assert_eq!(saved.image_sizing, Stretched);
    assert_eq!((saved.image_scale, saved.image_offset), (None, None));
    assert_eq!(shape_of(&third, 1).image_sizing, Stretched);
}

/// What OmniGraffle made of a document Diagrand had edited.
///
/// `corpus/probes/moved.graffle` was `flow.graffle` after four edits by
/// `diagrand move` and `resize`; `moved2.graffle` is OmniGraffle's copy. The
/// same four edits are made here, and what they leave is held to what
/// OmniGraffle kept: every shape where Diagrand put it, every line stored
/// as Diagrand stores it, and the label of the straight line exactly where
/// Diagrand placed it.
///
/// Two things were learned from the copy. OmniGraffle stores the end of an
/// orthogonal line at the middle of its shape, where Diagrand had stored the
/// point on the outline; Diagrand now does as OmniGraffle does. And
/// OmniGraffle drew the label of the orthogonal line away from that line,
/// though the route it saved for the line is the one Diagrand works out: see
/// `Plan/research/reverse-oracle.md`.
#[test]
fn omnigraffle_keeps_what_diagrand_moved() {
    use diagrand_engine::session::{Command, Session};
    use diagrand_model::{Point, Rect, Vec2};

    let (flow, _) = open("features/flow.graffle");
    let (theirs, _) = open("probes/moved2.graffle");
    let mut session = Session::new(flow);
    let by = |graphics: &[i64], x: f64, y: f64| Command::Move {
        canvas: 0,
        graphics: graphics.to_vec(),
        by: Vec2::new(x, y),
    };
    for command in [
        by(&[2], 60.0, -20.0),
        by(&[12], 40.0, 90.0),
        // 200 by 70 about its middle.
        Command::SetBounds {
            canvas: 0,
            graphic: 3,
            bounds: Rect::new(40.0, 325.0, 200.0, 70.0),
        },
        // To 400,60.
        by(&[1], 300.0, 20.0),
    ] {
        session.apply(&command).unwrap();
    }
    let ours = &session.document().canvases[0];
    let theirs = &theirs.canvases[0];

    let mut compared = 0;
    for (graphic, _) in graphics(theirs) {
        let mine = ours
            .find(graphic.id)
            .unwrap_or_else(|| panic!("#{} is missing", graphic.id));
        match (&graphic.kind, &mine.kind) {
            (GraphicKind::Line(their_line), GraphicKind::Line(my_line)) => {
                assert_eq!(my_line.points, their_line.points, "line #{}", graphic.id);
                compared += 1;
            }
            (GraphicKind::Shape(their_shape), GraphicKind::Shape(my_shape)) => {
                if their_shape.label_of.is_some() && graphic.id == 10 {
                    // The label of the orthogonal line, below.
                    continue;
                }
                let (a, b) = (my_shape.bounds, their_shape.bounds);
                let close =
                    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6 && a.size() == b.size();
                assert!(close, "#{}: {a:?} against {b:?}", graphic.id);
                compared += 1;
            }
            _ => {}
        }
    }
    // Six shapes, three lines and one label.
    assert_eq!(compared, 10);

    // The route OmniGraffle saved for the orthogonal line is the one
    // Diagrand works out for it: out of the diamond's right corner, down,
    // and into the magnet on the rectangle's left.
    let saved = theirs
        .find(7)
        .unwrap()
        .as_line()
        .unwrap()
        .stored_path
        .clone()
        .unwrap();
    let worked_out = diagrand_geom::logical_path(ours.find(7).unwrap(), ours);
    let corners = |path: &diagrand_model::BezPath| -> Vec<Point> {
        let mut corners: Vec<Point> = Vec::new();
        for segment in path.segments() {
            use kurbo::ParamCurve as _;
            for point in [segment.start(), segment.end()] {
                if corners
                    .last()
                    .is_none_or(|last| (*last - point).hypot() > 1e-6)
                {
                    corners.push(point);
                }
            }
        }
        // Points along a straight run are not corners.
        let mut turns: Vec<Point> = Vec::new();
        for (index, point) in corners.iter().enumerate() {
            let straight = index > 0
                && index + 1 < corners.len()
                && ((corners[index - 1].x == point.x && point.x == corners[index + 1].x)
                    || (corners[index - 1].y == point.y && point.y == corners[index + 1].y));
            if !straight {
                turns.push(*point);
            }
        }
        turns
    };
    let expected = [
        Point::new(260.0, 200.0),
        Point::new(300.0, 200.0),
        Point::new(300.0, 310.0),
        Point::new(340.0, 310.0),
    ];
    assert_eq!(corners(&saved), expected);
    assert_eq!(corners(&worked_out), expected);

    // Diagrand puts that line's label on the line: two fifths of the way
    // along what shows of it, eight points to the right of its travel.
    let mine = ours.find(10).unwrap().bounds().unwrap();
    assert!(
        (mine.center() - Point::new(292.0, 236.0)).hypot() < 1e-6,
        "{mine:?}"
    );
    // OmniGraffle drew it as if the line left the bottom of the diamond
    // and ran down and then across: at 214,318, off the line it belongs to.
    let other = theirs.find(10).unwrap().bounds().unwrap();
    assert!(
        (other.center() - Point::new(214.0, 318.0)).hypot() < 1e-3,
        "{other:?}"
    );
}

/// Whether a route saved with a line keeps its label on the line.
///
/// `corpus/probes/arranged.graffle` is `flow.graffle` after the script
/// beside it: a group made, a shape copied, text and a free line added, a
/// group sent to the back, three shapes lined up and spaced.
/// `arranged2.graffle` is OmniGraffle's copy, and it kept all of it: the
/// same graphics in the same order front to back, the group with its
/// members and its name, the copy, the text at the size Diagrand measured
/// for it, and the line with the route Diagrand gave it.
///
/// What it changed is what it changes in any document: it worked out again
/// the stored ends and routes of the lines Diagrand had not touched, and so
/// their labels. And it took the `Layer` key off the members of the new
/// group, which Diagrand now leaves off too.
#[test]
fn omnigraffle_keeps_what_diagrand_arranged() {
    let (ours, _) = open("probes/arranged.graffle");
    let (theirs, raw) = open("probes/arranged2.graffle");
    let (ours, theirs) = (&ours.canvases[0], &theirs.canvases[0]);

    // The same graphics, nested the same way, in the same order.
    let listed = |canvas: &Canvas| -> Vec<(i64, usize, Option<String>)> {
        graphics(canvas)
            .into_iter()
            .map(|(graphic, depth)| (graphic.id, depth, graphic.name.clone()))
            .collect()
    };
    assert_eq!(listed(ours), listed(theirs));
    assert_eq!(listed(theirs).len(), 19);

    // Everything Diagrand made or moved is where Diagrand put it: the
    // group #14, the copy #15, the text #16, the line #17, and the three
    // shapes that were lined up and spaced, #18 to #20.
    for id in 14..=20 {
        let (mine, saved) = (ours.find(id).unwrap(), theirs.find(id).unwrap());
        assert_eq!(mine.bounds(), saved.bounds(), "#{id}");
        assert_eq!(
            std::mem::discriminant(&mine.kind),
            std::mem::discriminant(&saved.kind),
            "#{id}"
        );
    }
    let group = theirs.find(14).unwrap();
    assert!(matches!(group.kind, GraphicKind::Group(_)));
    let members: Vec<i64> = group.members().iter().map(|member| member.id).collect();
    assert_eq!(members, [1, 2, 5]);
    assert_eq!(group.name.as_deref(), Some("top"));

    // The text is still text that fits itself, at the size it was given.
    let (mine, saved) = (ours.find(16).unwrap(), theirs.find(16).unwrap());
    let (mine, saved) = (mine.as_shape().unwrap(), saved.as_shape().unwrap());
    assert_eq!(saved.text_fit, diagrand_model::TextFit::ResizeBoth);
    assert_eq!((saved.wraps, saved.bounds), (false, mine.bounds));
    assert_eq!(text_of(theirs.find(16).unwrap()), "Reviewed in May");

    // The free line has its points, its arrowhead and its curve.
    let (mine, saved) = (ours.find(17).unwrap(), theirs.find(17).unwrap());
    assert_eq!(
        mine.as_line().unwrap().points,
        saved.as_line().unwrap().points
    );
    assert_eq!(
        saved.style.stroke.head_arrow.as_deref(),
        Some("FilledArrow")
    );
    let route = |graphic: &Graphic| -> Vec<kurbo::Point> {
        let path = graphic.as_line().unwrap().stored_path.clone().unwrap();
        path.elements()
            .iter()
            .flat_map(|element| match *element {
                kurbo::PathEl::MoveTo(p) | kurbo::PathEl::LineTo(p) => vec![p],
                kurbo::PathEl::QuadTo(a, b) => vec![a, b],
                kurbo::PathEl::CurveTo(a, b, c) => vec![a, b, c],
                kurbo::PathEl::ClosePath => Vec::new(),
            })
            .collect()
    };
    let (my_route, their_route) = (route(mine), route(saved));
    assert_eq!(my_route.len(), their_route.len());
    for (a, b) in my_route.iter().zip(&their_route) {
        assert!(a.distance(*b) < 1e-4, "{a:?} against {b:?}");
    }

    // In OmniGraffle's copy no member of a group says which layer it is on.
    let sheets = raw.as_dictionary().unwrap()["Sheets"].as_array().unwrap();
    let list = sheets[0].as_dictionary().unwrap()["GraphicsList"]
        .as_array()
        .unwrap();
    let mut members = 0;
    for graphic in list.iter().filter_map(|graphic| graphic.as_dictionary()) {
        for member in graphic
            .get("Graphics")
            .and_then(|members| members.as_array())
            .into_iter()
            .flatten()
        {
            assert!(!member.as_dictionary().unwrap().contains_key("Layer"));
            members += 1;
        }
    }
    assert_eq!(members, 5);
}

/// `corpus/probes/scratch.graffle` was made from nothing by `diagrand new`
/// and the script beside it: four keys at its root and six on its canvas,
/// no dates, no background, no canvas size. `scratch2.graffle` is
/// OmniGraffle's copy. It opened the document, supplied what was missing,
/// and kept every graphic as Diagrand made it: the same ten, in the same
/// order, each shape and label with the same bounds and each line with the
/// same points and the same route.
///
/// Its picture showed one thing the file does not: the words of the two
/// labels sat five points low. Diagrand had made each label only as tall
/// as its words, and OmniGraffle sets a label's text inside its padding.
/// New labels are now made with room for it (`create::text_size`).
///
/// `scratch3.graffle` is the same document saved again with another choice
/// in OmniGraffle's save panel. It is the same kind of file, a zip archive
/// round a binary property list, and reads the same.
#[test]
fn omnigraffle_opens_what_diagrand_made_from_nothing() {
    let (ours, ours_raw) = open("probes/scratch.graffle");
    let (theirs, theirs_raw) = open("probes/scratch2.graffle");
    let (again, _) = open("probes/scratch3.graffle");
    // What Diagrand wrote was very little, and OmniGraffle wanted no more.
    let root = ours_raw.as_dictionary().unwrap();
    let mut keys: Vec<&str> = root.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["Creator", "GraphDocumentVersion", "Modifier", "Sheets"]
    );
    assert!(theirs_raw.as_dictionary().unwrap().len() > 40);

    assert_eq!((ours.canvases.len(), theirs.canvases.len()), (1, 1));
    let (mine, saved) = (&ours.canvases[0], &theirs.canvases[0]);
    assert_eq!(saved.name, "From nothing");
    assert_eq!(saved.sizing, diagrand_model::CanvasSizing::Flexible);
    assert_eq!(saved.layers.len(), 1);
    // It gave the canvas a background, which Diagrand had not.
    assert!(mine.background.is_none() && saved.background.is_some());

    let (mine, saved) = (graphics(mine), graphics(saved));
    assert_eq!(mine.len(), 10);
    assert_eq!(mine.len(), saved.len());
    for ((a, a_depth), (b, b_depth)) in mine.iter().zip(&saved) {
        assert_eq!((a.id, a_depth, &a.name), (b.id, b_depth, &b.name));
        assert_eq!(a.bounds(), b.bounds(), "#{}", a.id);
        match (&a.kind, &b.kind) {
            (GraphicKind::Line(a_line), GraphicKind::Line(b_line)) => {
                assert_eq!(a_line.points, b_line.points, "#{}", a.id);
                assert_eq!(a_line.stored_path, b_line.stored_path, "#{}", a.id);
                assert_eq!(
                    (
                        a_line.tail.as_ref().map(|end| end.target),
                        a_line.head.as_ref().map(|end| end.target)
                    ),
                    (
                        b_line.tail.as_ref().map(|end| end.target),
                        b_line.head.as_ref().map(|end| end.target)
                    )
                );
            }
            (GraphicKind::Shape(a_shape), GraphicKind::Shape(b_shape)) => {
                assert_eq!(a_shape.shape, b_shape.shape, "#{}", a.id);
                assert_eq!(text_of(a), text_of(b));
            }
            _ => panic!("#{} changed its kind", a.id),
        }
    }
    // The graph is the one that was built.
    let graph = Graph::of(&theirs.canvases[0]);
    assert_eq!((graph.nodes.len(), graph.edges.len()), (5, 3));

    // The second copy holds the same canvas.
    assert_eq!(
        graphics(&again.canvases[0]).len(),
        graphics(&theirs.canvases[0]).len()
    );
    for ((a, _), (b, _)) in graphics(&again.canvases[0])
        .iter()
        .zip(graphics(&theirs.canvases[0]))
    {
        assert_eq!((a.id, a.bounds()), (b.id, b.bounds()));
    }
}

/// `corpus/features/flowchart.graffle` is the flowchart the owner drew in
/// Diagrand's window on Linux, from nothing, on 3 December 2026, and
/// `flowchart2.graffle` what OmniGraffle saved of it on the Mac the next
/// day: the flowchart test. Every shape, line and label is where it was
/// drawn, and its picture is ours but for the font.
///
/// One thing did not come through: the canvas, which Diagrand had written
/// as without edges (`CanvasSizingMode` 2, 800 by 600, and no background),
/// OmniGraffle took for a fixed one a point across. What such a canvas
/// needs is asked by `probes/canvases.graffle`.
#[test]
fn omnigraffle_keeps_a_flowchart_drawn_in_the_window() {
    let (ours, _) = open("features/flowchart.graffle");
    let (theirs, _) = open("features/flowchart2.graffle");
    assert_eq!((ours.canvases.len(), theirs.canvases.len()), (1, 1));
    let (mine, saved) = (&ours.canvases[0], &theirs.canvases[0]);
    assert_eq!(mine.sizing, diagrand_model::CanvasSizing::Infinite);
    assert_eq!(saved.sizing, diagrand_model::CanvasSizing::Fixed);
    assert_eq!(
        saved.size.map(|size| (size.width, size.height)),
        Some((1.0, 1.0))
    );

    let (mine, saved) = (graphics(mine), graphics(saved));
    assert_eq!(mine.len(), 14);
    assert_eq!(mine.len(), saved.len());
    for ((a, a_depth), (b, b_depth)) in mine.iter().zip(&saved) {
        assert_eq!((a.id, a_depth, &a.name), (b.id, b_depth, &b.name));
        assert_eq!(a.bounds(), b.bounds(), "#{}", a.id);
        assert_eq!(a.rotation, b.rotation, "#{}", a.id);
        match (&a.kind, &b.kind) {
            (GraphicKind::Line(a_line), GraphicKind::Line(b_line)) => {
                assert_eq!(a_line.points, b_line.points, "#{}", a.id);
                assert_eq!(a_line.stored_path, b_line.stored_path, "#{}", a.id);
                assert_eq!(
                    (
                        a_line.tail.as_ref().map(|end| end.target),
                        a_line.head.as_ref().map(|end| end.target)
                    ),
                    (
                        b_line.tail.as_ref().map(|end| end.target),
                        b_line.head.as_ref().map(|end| end.target)
                    )
                );
            }
            (GraphicKind::Shape(a_shape), GraphicKind::Shape(b_shape)) => {
                assert_eq!(a_shape.shape, b_shape.shape, "#{}", a.id);
                assert_eq!(text_of(a), text_of(b));
                assert_eq!(
                    hex(&a.style.fill.color),
                    hex(&b.style.fill.color),
                    "#{}",
                    a.id
                );
            }
            _ => panic!("#{} changed its kind", a.id),
        }
    }
}

/// `corpus/probes/turned.graffle` has one slanting line with a label turned
/// each of the six ways Diagrand knows, made by the script beside it.
/// OmniGraffle opened it and drew each label as Diagrand does
/// (`turned2.png`, its picture, 4 December 2026): upright reads upward,
/// along the line the right way up, an angle from the page. Its first copy
/// kept every label's place, kind of turn and angle exactly; that copy was
/// then written over by the next, so the picture is what is left of it.
///
/// `turned3.graffle` is the copy after the owner dragged the line's head
/// elsewhere in OmniGraffle, so that it had to work each turn out for
/// itself. Diagrand, given the same drag, puts every label where
/// OmniGraffle did and turns it the same: along the line and across it
/// follow the line, upright and an angle from the page stay.
///
/// The sixth label is Diagrand's own kind, at an angle from the line. The
/// probe was written when Diagrand kept that angle among the label's
/// `Line` keys, where OmniGraffle dropped it, and so left the label at
/// the angle it had. Diagrand has since kept it in the label's `UserInfo`,
/// which OmniGraffle keeps, and no longer reads the old place: so it too
/// takes that label for one at an angle from the page, and leaves it.
#[test]
fn omnigraffle_turns_labels_as_diagrand_does_when_their_line_moves() {
    use diagrand_engine::session::{Command, EndPlace, Session};
    let (ours, _) = open("probes/turned.graffle");
    let (theirs, _) = open("probes/turned3.graffle");
    let saved = graphics(&theirs.canvases[0]);
    let head = *saved
        .iter()
        .find_map(|(graphic, _)| graphic.as_line())
        .unwrap()
        .points
        .last()
        .unwrap();
    assert_eq!((head.x, head.y), (565.125, 326.0));

    let mut session = Session::new(ours);
    session
        .apply(&Command::SetLineEnd {
            canvas: 0,
            line: 1,
            head: true,
            to: EndPlace::Free(head),
        })
        .unwrap();
    let moved = session.document().canvases[0].clone();
    let mine = graphics(&moved);
    assert_eq!(mine.len(), 7);
    assert_eq!(mine.len(), saved.len());

    let on = |graphic: &Graphic| graphic.as_shape().and_then(|shape| shape.label_of.clone());
    let mut turns = Vec::new();
    for ((a, _), (b, _)) in mine.iter().zip(&saved) {
        assert_eq!(a.id, b.id);
        let (Some(a_on), Some(b_on)) = (on(a), on(b)) else {
            assert!(on(a).is_none() && on(b).is_none(), "#{}", a.id);
            continue;
        };
        assert_eq!(a_on.orientation, b_on.orientation, "#{}", a.id);
        // It writes how far along as a single-precision number.
        assert!((a_on.position - b_on.position).abs() < 1e-6, "#{}", a.id);
        // The label is where OmniGraffle carried it.
        let (ours, theirs) = (a.bounds().unwrap(), b.bounds().unwrap());
        assert!(
            (ours.x - theirs.x).abs() < 0.01 && (ours.y - theirs.y).abs() < 0.01,
            "#{}: {ours:?} and {theirs:?}",
            a.id
        );
        turns.push((a.id, a.rotation, b.rotation, a_on.relative, b_on.relative));
    }
    turns.sort_by(|a, b| a.partial_cmp(b).unwrap());
    // The line now rises 3.85 degrees.
    let along = 356.149_225;
    for (id, ours, theirs, relative, kept) in turns {
        let expected = match id {
            2 => 0.0,
            3 => 270.0,
            4 => along,
            5 => along - 270.0,
            6 => 30.0,
            // Once 30 from the line; now an angle from the page to both.
            7 => 3.43,
            _ => panic!("#{id} is no label"),
        };
        assert_eq!((relative, kept), (None, None), "#{id}");
        assert!((theirs - expected).abs() < 0.001, "#{id}: {theirs}");
        assert!((ours - theirs).abs() < 0.01, "#{id}: {ours} and {theirs}");
    }
}

/// `corpus/probes/canvases.graffle` has eight canvases, each named for what
/// it states, and `canvases2.graffle` is OmniGraffle's copy (4 December
/// 2026). It asked what a canvas without edges must state to be kept as
/// one, and the answer was that nothing tried is enough: every canvas of
/// `CanvasSizingMode` 2 came back fixed, and a point across where it had
/// stated a size, with a `CanvasDimensionsOrigin` and a background or
/// without. The fixed and the flexible ones were kept as they were.
///
/// What was wanting was none of those: it was `AutoAdjust`, which says
/// which ways a canvas may grow (`a_canvas_without_edges_says_which_ways_it_grows`).
/// This holds what a canvas that does not say it comes to.
#[test]
fn omnigraffle_does_not_keep_a_canvas_of_mode_two() {
    use diagrand_model::CanvasSizing::{Fixed, Flexible, Infinite};
    let (ours, _) = open("probes/canvases.graffle");
    let (theirs, _) = open("probes/canvases2.graffle");
    assert_eq!((ours.canvases.len(), theirs.canvases.len()), (8, 8));
    let whole = Some((800.0, 600.0));
    let speck = Some((1.0, 1.0));
    let expected = [
        ("infinite, size", Infinite, Fixed, speck),
        ("infinite, no size", Infinite, Fixed, None),
        ("infinite, size, origin", Infinite, Fixed, speck),
        ("infinite, size, background", Infinite, Fixed, speck),
        ("infinite, size, origin, background", Infinite, Fixed, speck),
        ("fixed, size", Fixed, Fixed, whole),
        ("fixed, size, background", Fixed, Fixed, whole),
        ("flexible, size", Flexible, Flexible, whole),
    ];
    for ((mine, saved), (name, was, is, size)) in
        ours.canvases.iter().zip(&theirs.canvases).zip(expected)
    {
        assert_eq!((mine.name.as_str(), saved.name.as_str()), (name, name));
        assert_eq!((mine.sizing, saved.sizing), (was, is), "{name}");
        assert_eq!(
            saved.size.map(|size| (size.width, size.height)),
            size,
            "{name}"
        );
        // Nothing on a canvas moved, whatever became of the canvas.
        let (mine, saved) = (graphics(mine), graphics(saved));
        assert_eq!(mine.len(), 2);
        for ((a, _), (b, _)) in mine.iter().zip(&saved) {
            assert_eq!((a.id, a.bounds()), (b.id, b.bounds()), "{name}");
        }
    }
}

/// `corpus/probes/dark.graffle` states the brand a document was made in as
/// Diagrand's window writes it, `Brand` in the document's `UserInfo`, and
/// gives its one shape a `UserInfo` with a key of Diagrand's own.
/// `dark2.graffle` is OmniGraffle's copy (4 December 2026): it kept both.
/// So what Diagrand must have survive OmniGraffle can be kept in a
/// `UserInfo`, the document's or a graphic's; a key of its own elsewhere
/// (a label's `Line`) is dropped.
#[test]
fn omnigraffle_keeps_what_it_does_not_know_in_user_info() {
    let (ours, ours_raw) = open("probes/dark.graffle");
    let (theirs, theirs_raw) = open("probes/dark2.graffle");
    assert_eq!(ours.brand(), Some("Dark"));
    assert_eq!(theirs.brand(), Some("Dark"));
    let of_shape = |raw: &Value| {
        let sheet = raw.as_dictionary().unwrap()["Sheets"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap();
        let shape = sheet["GraphicsList"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap();
        shape["UserInfo"].as_dictionary().unwrap()["DiagrandProbe"]
            .as_string()
            .map(str::to_owned)
    };
    assert_eq!(of_shape(&ours_raw).as_deref(), Some("kept"));
    assert_eq!(of_shape(&theirs_raw).as_deref(), Some("kept"));
}

/// `corpus/probes/sizing.graffle` the owner made by hand in OmniGraffle (4
/// December 2026): a canvas of each kind its Canvas inspector offers, each
/// named for what it is, with one shape on it. It is how OmniGraffle itself
/// writes them, and the model reads each as what it is named.
///
/// What the file shows beyond that is in `Plan/research/reverse-oracle.md`
/// (sixteenth run): a flexible canvas and one without edges both state
/// `AutoAdjust` 15 and, as their size and `CanvasDimensionsOrigin`, the
/// extent of what is on them; a fixed canvas sized in printer's pages
/// states no size at all, only how many pages.
#[test]
fn the_model_reads_each_kind_of_canvas_omnigraffle_makes() {
    use diagrand_model::CanvasSizing::{Fixed, Flexible, Infinite};
    let (document, raw) = open("probes/sizing.graffle");
    let sheets = raw.as_dictionary().unwrap()["Sheets"].as_array().unwrap();
    let stated = |index: usize, key: &str| sheets[index].as_dictionary().unwrap().get(key).cloned();
    let expected = [
        ("Fixed", Fixed, Some((653.0, 655.0)), 0),
        ("Flexible", Flexible, Some((269.0, 185.0)), 15),
        ("Infinite", Infinite, Some((299.0, 265.0)), 15),
        ("Fixed with \"Size uses printer pages\"", Fixed, None, 0),
    ];
    assert_eq!(document.canvases.len(), expected.len());
    for (index, (canvas, (name, sizing, size, grows))) in
        document.canvases.iter().zip(expected).enumerate()
    {
        assert_eq!(canvas.name, name);
        assert_eq!(canvas.sizing, sizing, "{name}");
        assert_eq!(
            canvas.size.map(|size| (size.width, size.height)),
            size,
            "{name}"
        );
        assert_eq!(
            stated(index, "AutoAdjust").and_then(|value| value.as_signed_integer()),
            Some(grows),
            "{name}"
        );
    }
    // The size and origin of the two that grow are the extent of the one
    // shape on each, its stroke counted.
    let origin = |index| {
        stated(index, "CanvasDimensionsOrigin")
            .and_then(|value| value.as_string().map(str::to_owned))
    };
    assert_eq!(origin(1).as_deref(), Some("{130, 226}"));
    assert_eq!(origin(2).as_deref(), Some("{224, 270}"));
    assert_eq!(
        graphics(&document.canvases[2])[0].0.bounds(),
        Some(diagrand_model::Rect::new(224.5, 271.0, 298.0, 263.0))
    );
}

/// `corpus/probes/byhand.graffle` the owner made by hand in OmniGraffle (4
/// December 2026), filling in its Document Data: the five fields, and two
/// authors. The model reads each under the key OmniGraffle wrote it with.
/// (The owner's name was changed in it before it was kept.) The other
/// lists, Organizations, Languages, Keywords and Projects, were left
/// empty, and their keys are still Spotlight's names, unseen.
///
/// Its one shape has the four magnets OmniGraffle's corner preset gave it:
/// half way out to each corner as the file counts, round from the top
/// right.
#[test]
fn the_model_reads_document_data_as_omnigraffle_writes_it() {
    let (document, raw) = open("probes/byhand.graffle");
    for (name, words) in [
        ("Subject", "Stock Analysis"),
        ("Copyright", "A. N. Author, 2024"),
        ("Version", "3.4"),
        ("Description", "My best thoughts"),
        ("Comments", "This is a comment!"),
        ("Authors", "A. N. Author, Phil Woods"),
    ] {
        let (_, key, _) = diagrand_model::DOCUMENT_DATA
            .iter()
            .find(|(shown, _, _)| *shown == name)
            .unwrap();
        assert_eq!(document.data(key).as_deref(), Some(words), "{name}");
    }
    // It wrote nothing else there: the lists left empty have no key.
    let info = raw.as_dictionary().unwrap()["UserInfo"]
        .as_dictionary()
        .unwrap();
    assert_eq!(info.len(), 6);

    let shape = graphics(&document.canvases[0])[0].0;
    let magnets: Vec<(f64, f64)> = shape
        .magnets
        .iter()
        .map(|magnet| {
            (
                (magnet.x * 2.0).round() / 2.0,
                (magnet.y * 2.0).round() / 2.0,
            )
        })
        .collect();
    assert_eq!(
        magnets,
        [(0.5, -0.5), (0.5, 0.5), (-0.5, 0.5), (-0.5, -0.5)]
    );
}

/// `corpus/probes/edgeless.graffle` asked again what a canvas without edges
/// needs, after `sizing.graffle` had shown what OmniGraffle states for one:
/// six canvases of `CanvasSizingMode` 2, each named for which of those it
/// states. `edgeless2.graffle` is OmniGraffle's copy (4 December 2026).
/// **Every one that states `AutoAdjust` 15 was kept as without edges, and
/// the one that does not was taken for a fixed canvas a point across.**
/// Nothing else is needed: not a count of pages, not the extent as its
/// size, not a background.
///
/// So Diagrand says every way a canvas may grow whenever it makes one
/// flexible or without edges, and this holds that it does.
#[test]
fn a_canvas_without_edges_says_which_ways_it_grows() {
    use diagrand_engine::session::{CanvasSetting, Command, Session};
    use diagrand_model::CanvasSizing::{Fixed, Flexible, Infinite};
    let (ours, _) = open("probes/edgeless.graffle");
    let (theirs, _) = open("probes/edgeless2.graffle");
    assert_eq!((ours.canvases.len(), theirs.canvases.len()), (6, 6));
    for (mine, saved) in ours.canvases.iter().zip(&theirs.canvases) {
        assert_eq!(mine.name, saved.name);
        assert_eq!(mine.sizing, Infinite, "{}", mine.name);
        let kept = if mine.grows == 15 { Infinite } else { Fixed };
        assert_eq!(saved.sizing, kept, "{}", mine.name);
        assert_eq!(saved.grows, mine.grows.max(0), "{}", mine.name);
    }
    assert_eq!(
        ours.canvases
            .iter()
            .filter(|canvas| canvas.grows == 15)
            .count(),
        5
    );

    // A canvas of Diagrand's made without edges, or flexible, says every
    // way; made fixed again, it says none, and the key is gone.
    let (document, _) = open("features/flow.graffle");
    let mut session = Session::new(document);
    let written = |session: &Session| {
        let plist = session.document().to_plist();
        let sheet = plist.as_dictionary().unwrap()["Sheets"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap()
            .clone();
        (
            sheet["CanvasSizingMode"].as_signed_integer(),
            sheet
                .get("AutoAdjust")
                .and_then(|value| value.as_signed_integer()),
        )
    };
    assert_eq!(written(&session), (Some(0), None));
    for (sizing, expected) in [
        (Infinite, (Some(2), Some(15))),
        (Flexible, (Some(1), Some(15))),
        (Fixed, (Some(0), None)),
    ] {
        session
            .apply(&Command::SetCanvas {
                canvas: 0,
                to: CanvasSetting::Sizing(sizing),
            })
            .unwrap();
        assert_eq!(written(&session), expected, "{sizing:?}");
    }
}

/// `corpus/probes/byhand3.graffle` is the owner's hand-made rectangle with
/// OmniGraffle's four corner magnets and a fifth the owner put inside it
/// with the Magnet tool, and a line drawn in OmniGraffle to the first and
/// to the fifth (4 December 2026). Where it stored those ends is where
/// Diagrand puts a line on each: at the corner, and inside the rectangle.
/// It is what showed that a magnet's coordinates count the whole width and
/// height as 1, the frame being at a half.
#[test]
fn omnigraffle_stores_a_line_on_a_magnet_where_diagrand_puts_it() {
    let (document, _) = open("probes/byhand3.graffle");
    let canvas = &document.canvases[0];
    let mut seen = Vec::new();
    for (graphic, _) in graphics(canvas) {
        let Some(line) = graphic.as_line() else {
            continue;
        };
        let head = line.head.as_ref().unwrap();
        let target = canvas.find(head.target).unwrap();
        let magnet = head.magnet.unwrap();
        let place =
            diagrand_geom::magnet_place(target, target.magnets[magnet as usize - 1], canvas)
                .unwrap();
        let stored = *line.points.last().unwrap();
        assert!(
            (place - stored).hypot() < 0.01,
            "magnet {magnet}: {place:?} and {stored:?}"
        );
        seen.push(magnet);
    }
    seen.sort_unstable();
    assert_eq!(seen, [1, 5]);
    // The corner magnets read as the set they are.
    let shape = canvas.find(2).unwrap();
    assert_eq!(
        diagrand_engine::magnets::describe(&shape.magnets[..4]),
        "corners"
    );
}

/// `corpus/probes/written.graffle` was made from nothing by Diagrand, with
/// the script beside it, after the sitting of 4 December 2026 had changed
/// three things it writes: a magnet inside a shape, with the frame at a
/// half, and a line on it; a label's angle to its line, in the label's
/// `UserInfo`; and a canvas without edges that says which ways it grows.
/// `written2.graffle` is OmniGraffle's copy, the same day. **It kept all
/// three as written.**
#[test]
fn omnigraffle_keeps_a_magnet_an_angle_to_the_line_and_a_canvas_without_edges() {
    let (ours, _) = open("probes/written.graffle");
    let (theirs, raw) = open("probes/written2.graffle");
    let (mine, saved) = (&ours.canvases[0], &theirs.canvases[0]);

    // The canvas is still without edges, growing every way.
    assert_eq!(mine.sizing, diagrand_model::CanvasSizing::Infinite);
    assert_eq!((saved.sizing, saved.grows), (mine.sizing, 15));

    // The magnet is where it was put, a quarter in from the middle each
    // way, and the line on it ends there: OmniGraffle works such an end
    // out again on opening, and came to the same place.
    let magnet = diagrand_model::Point::new(-0.25, -0.25);
    for canvas in [mine, saved] {
        let shape = canvas.find(1).unwrap();
        assert_eq!(shape.magnets, [magnet]);
        let line = canvas.find(3).unwrap().as_line().unwrap();
        assert_eq!(line.head.as_ref().unwrap().magnet, Some(1));
        assert_eq!(
            *line.points.last().unwrap(),
            diagrand_model::Point::new(130.0, 110.0)
        );
        assert_eq!(
            diagrand_geom::magnet_place(shape, magnet, canvas),
            Some(diagrand_model::Point::new(130.0, 110.0))
        );
    }

    // The label is still 30 from its line, to Diagrand; to OmniGraffle it
    // is at the angle that comes to.
    for canvas in [mine, saved] {
        let label = canvas.find(4).unwrap();
        let on = label.as_shape().unwrap().label_of.clone().unwrap();
        assert_eq!((on.orientation, on.relative), (4, Some(30.0)));
        assert_eq!(label.rotation, 237.18);
    }
    let sheet = raw.as_dictionary().unwrap()["Sheets"].as_array().unwrap()[0]
        .as_dictionary()
        .unwrap()
        .clone();
    let label = sheet["GraphicsList"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|graphic| graphic.as_dictionary())
        .find(|graphic| graphic["ID"].as_signed_integer() == Some(4))
        .unwrap()
        .clone();
    assert_eq!(
        label["UserInfo"].as_dictionary().unwrap()["DiagrandAngleToLine"].as_string(),
        Some("30")
    );
}

/// `corpus/probes/moved-routed.graffle` has the moved flow on two canvases.
/// On the first the orthogonal line carries its route; on the second it
/// does not. `moved-routed2.graffle` is OmniGraffle's copy. With the route,
/// OmniGraffle left the label where Diagrand had put it, on the line.
/// Without, it moved the label off the line, as it had in `moved2`. So
/// Diagrand writes the route of every line it aims again, and this holds
/// that it does.
#[test]
fn a_saved_route_keeps_omnigraffle_from_moving_a_label_off_its_line() {
    use diagrand_engine::save::file_for;
    use diagrand_engine::session::{Command, Session};
    use diagrand_model::{Point, Vec2};

    let (theirs, _) = open("probes/moved-routed2.graffle");
    let label = |canvas: usize| {
        theirs.canvases[canvas]
            .find(10)
            .and_then(|graphic| graphic.bounds())
            .unwrap()
            .center()
    };
    // On the line: two fifths along, eight points to its right.
    assert!(
        (label(0) - Point::new(292.0, 236.0)).hypot() < 1e-3,
        "{:?}",
        label(0)
    );
    // Off it.
    assert!(
        (label(1) - Point::new(214.0, 318.0)).hypot() < 1e-3,
        "{:?}",
        label(1)
    );
    // The route OmniGraffle was given on the first canvas it kept as given.
    let kept = theirs.canvases[0]
        .find(7)
        .and_then(|graphic| graphic.as_line())
        .and_then(|line| line.stored_path.clone())
        .unwrap();
    let ends: Vec<Point> = kept
        .segments()
        .map(|segment| kurbo::ParamCurve::end(&segment))
        .collect();
    assert_eq!(
        ends,
        [
            Point::new(300.0, 200.0),
            Point::new(300.0, 310.0),
            Point::new(340.0, 310.0)
        ]
    );

    // What Diagrand writes after moving the diamond has that route in it,
    // for the orthogonal line and for the straight ones alike.
    let file =
        diagrand_format::graffle::read_graffle_file(repository_document("features/flow.graffle"))
            .unwrap();
    let flow = Document::from_plist(&file.data).unwrap().document;
    let mut session = Session::new(flow);
    session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![2],
            by: Vec2::new(60.0, -20.0),
        })
        .unwrap();
    session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![12],
            by: Vec2::new(40.0, 90.0),
        })
        .unwrap();
    let written = file_for(&file, session.document());
    let reread = Document::from_plist(&written.data).unwrap().document;
    for id in [5, 6, 7] {
        let line = reread.canvases[0].find(id).unwrap();
        let route = line
            .as_line()
            .and_then(|line| line.stored_path.clone())
            .unwrap_or_else(|| panic!("line #{id} was written without its route"));
        if id == 7 {
            assert_eq!(route, kept);
        }
        // Read back, the route is taken as the file's own, and writing the
        // document again changes nothing.
        assert_eq!(
            line.as_line().unwrap().route,
            diagrand_model::RouteState::AsRead
        );
    }
    assert_eq!(reread.to_plist(), written.data);
}

/// `features/styled.graffle` has one shape whose words are of several
/// styles; `styled2.graffle` is OmniGraffle's save of it, and
/// `styled2.png` its picture of the canvas. It kept every style, and wrote
/// the paragraph Diagrand had said was left as saying nothing at all,
/// which it drew at the left though the shape's alignment is at its
/// default, centred.
#[test]
fn omnigraffle_keeps_the_styles_of_a_text_and_sets_an_unaligned_paragraph_at_the_left() {
    use diagrand_text::attributed::Alignment;
    use diagrand_text::rtf::read_attributed;
    let text = |name: &str| {
        let (document, _) = open(name);
        let canvas = &document.canvases[0];
        let graphic = canvas.find(1).unwrap().clone();
        let rtf = graphic.as_shape().unwrap().text.rtf.clone().unwrap();
        (graphic, read_attributed(&rtf).attributed)
    };
    let (_, ours) = text("features/styled.graffle");
    let (graphic, theirs) = text("features/styled2.graffle");
    assert_eq!(theirs.text, ours.text);
    // "Save" bold, "record" red, the rest plain.
    let at = |rich: &diagrand_text::attributed::AttributedText, word: &str| {
        let offset = rich.text.find(word).unwrap();
        rich.attributes_at(offset).unwrap().clone()
    };
    assert!(at(&theirs, "Save").font.as_deref() == Some("HelveticaNeue-Bold"));
    assert!(at(&theirs, "record").color.is_some());
    assert!(
        at(&theirs, "then")
            .color
            .is_none_or(|color| color.red == 0.0)
    );
    // Centred, then left: which OmniGraffle writes as nothing.
    let alignments: Vec<Alignment> = theirs
        .paragraphs
        .iter()
        .map(|paragraph| paragraph.attributes.alignment)
        .collect();
    assert_eq!(alignments, [Alignment::Center, Alignment::Natural]);
    // And such a paragraph is set at the left, as its picture shows.
    let shape = graphic.as_shape().unwrap();
    let setting = diagrand_text::shape::setting(&graphic, shape, &shape.bounds);
    assert_eq!(setting.options.default_alignment, Alignment::Natural);
}

/// `probes/styled-set.graffle` is `features/styled.graffle` with its font
/// size set to 14 by `diagrand set`, which wrote its text of several styles
/// run by run, each in a group of its own (`write_attributed`), as Cocoa
/// never does; `styled-set2.graffle` is OmniGraffle's save of it, and
/// `styled-set2.png` its picture. OmniGraffle read it all, and wrote back
/// the same text in the same styles.
#[test]
fn omnigraffle_reads_a_text_of_several_styles_as_diagrand_writes_it() {
    use diagrand_text::attributed::Alignment;
    use diagrand_text::rtf::read_attributed;
    let text = |name: &str| {
        let (document, _) = open(name);
        let graphic = document.canvases[0].find(1).unwrap().clone();
        let rtf = graphic.as_shape().unwrap().text.rtf.clone().unwrap();
        read_attributed(&rtf).attributed
    };
    let ours = text("probes/styled-set.graffle");
    let theirs = text("probes/styled-set2.graffle");
    // What Diagrand wrote is in groups, which is the question.
    let (document, _) = open("probes/styled-set.graffle");
    let rtf = document.canvases[0]
        .find(1)
        .unwrap()
        .as_shape()
        .unwrap()
        .text
        .rtf
        .clone();
    assert!(rtf.unwrap().contains("{\\f0\\fs28 Save}"));
    // OmniGraffle's has the same words, all at 14 points, in the same
    // fonts and colors, a run at a time.
    assert_eq!(theirs.text, ours.text);
    let style = |rich: &diagrand_text::attributed::AttributedText, word: &str| {
        let attributes = rich.attributes_at(rich.text.find(word).unwrap()).unwrap();
        let red = attributes.color.map(|color| (color.red * 100.0).round());
        (attributes.font.clone(), attributes.size, red)
    };
    for word in ["Save", "the", "record", "then"] {
        let (font, size, red) = style(&theirs, word);
        assert_eq!(size, Some(14.0), "{word}");
        assert_eq!((font, size), (style(&ours, word).0, Some(14.0)), "{word}");
        let ours_red = style(&ours, word).2;
        assert_eq!(
            red.filter(|red| *red > 0.0),
            ours_red.filter(|red| *red > 0.0),
            "{word}"
        );
    }
    // Centred, then left, which it writes as stating nothing.
    let alignments: Vec<Alignment> = theirs
        .paragraphs
        .iter()
        .map(|paragraph| paragraph.attributes.alignment)
        .collect();
    assert_eq!(alignments, [Alignment::Center, Alignment::Natural]);
}
