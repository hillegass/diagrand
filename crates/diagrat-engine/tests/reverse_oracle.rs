//! What OmniGraffle made of a document that it did not write.
//!
//! `corpus/features/flow.graffle` is written by `corpus/make_fixtures.py`,
//! with only the keys a diagram needs. `flow2.graffle` is that document after
//! OmniGraffle 7.26.1 opened it and saved it again. Comparing the two shows
//! what OmniGraffle accepts, what it keeps, and what it works out for itself.
//!
//! If `flow.graffle` is ever changed, `flow2.graffle` must be made again by
//! hand, and this test will say so.

use diagrat_corpus::repository_document;
use diagrat_engine::graph::{Graph, text_of};
use diagrat_format::graffle::read_graffle_file;
use diagrat_format::plist_io::Value;
use diagrat_model::{Canvas, Color, Document, Graphic, GraphicKind, ImageSizing, Routing};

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
fn omnigraffle_keeps_what_diagrat_wrote() {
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
            let ids = |layer: &diagrat_model::Layer| -> Vec<i64> {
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
                        let end = |end: &Option<diagrat_model::Connection>| {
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
                    diagrat_model::Point::new(
                        centre.x + magnet.x * bounds.width / 2.0,
                        centre.y + magnet.y * bounds.height / 2.0,
                    )
                }
                None => bounds.center(),
            };
            // Orthogonal lines are the exception: they store a point on the
            // outline, which is not checked here.
            let orthogonal = graphic.style.stroke.routing == Routing::Orthogonal;
            if !orthogonal || connection.magnet.is_some() {
                assert_eq!(*point, expected, "#{}", graphic.id);
                checked += 1;
            }
        }
    });
    assert_eq!(checked, 5);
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
                let position = |shape: &diagrat_model::Shape| {
                    shape
                        .label_of
                        .as_ref()
                        .map(|label| (label.position as f32, label.offset))
                };
                assert_eq!(position(stated), position(saved), "{place}");
            }
            (GraphicKind::Line(stated), GraphicKind::Line(saved)) => {
                let end = |end: &Option<diagrat_model::Connection>| {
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
/// spelling to mean is what diagrat takes it to mean. The picture that came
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
    assert_eq!(moved, Some(diagrat_model::Point::new(10.0, 5.0)));
}

/// `corpus/probes/image-offsets.graffle` gives every image a scale and most
/// an offset. `image-offsets2.graffle` is OmniGraffle's copy, and
/// `image-offsets3.graffle` its copy of that copy.
///
/// In the first copy it left out each scale of one and kept each manual size
/// and offset; its picture shows what an offset does. The second copy shows
/// what leaving out the scale costs: the first shape, a manual size at scale
/// one with no offset, has nothing left to mark it but `ManualSizeImage`, and
/// OmniGraffle read it back as stretched. Diagrat reads each generation as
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
    let point = |x, y| Some(diagrat_model::Point::new(x, y));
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
            // Diagrat stated a scale of one for each manual size;
            // OmniGraffle did not keep it.
            let stated = generation == 1 && scale.is_none() && sizing == Manual;
            let wanted = if stated { Some((1.0, 1.0)) } else { scale };
            assert_eq!(
                shape.image_scale, wanted,
                "shape {id}, generation {generation}"
            );
        }
    }

    // The first shape. As diagrat wrote it, with its scale, it is manual,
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
