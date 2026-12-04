//! Making shapes and connections, and deleting.
//!
//! The document is `corpus/features/flow.graffle`; `tests/arrange.rs` says
//! what is on its first canvas.

use diagrand_corpus::repository_document;
use diagrand_engine::graph::Graph;
use diagrand_engine::save::file_for;
use diagrand_engine::session::{ChangeReport, Command, CommandError, Session};
use diagrand_format::graffle::{GraffleFile, read_graffle_file};
use diagrand_geom::route;
use diagrand_model::{Document, Graphic, Rect};
use diagrand_text::rtf::plain_text;

fn open(name: &str) -> (Document, GraffleFile) {
    let file = read_graffle_file(repository_document(name)).unwrap();
    let loaded = Document::from_plist(&file.data).unwrap();
    (loaded.document, file)
}

fn graphic(session: &Session, id: i64) -> Option<&Graphic> {
    session.document().canvases[0].find(id)
}

fn said(report: &ChangeReport) -> Vec<(i64, &'static str)> {
    report
        .changes
        .iter()
        .map(|change| (change.graphic.unwrap(), change.property))
        .collect()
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
    assert_eq!(report.changes.len(), 1);
    assert_eq!(report.changes[0].property, "created");
    report.changes[0].graphic.unwrap()
}

#[test]
fn a_shape_is_made_with_the_next_id_and_survives_a_save() {
    let (document, file) = open("features/flow.graffle");
    let original = document.clone();
    let mut session = Session::new(document);
    let bounds = Rect::new(500.0, 300.0, 120.0, 60.0);
    let id = add(&mut session, "Diamond", bounds, Some("New"));
    // The largest ID on the canvas was 13.
    assert_eq!(id, 14);
    let made = graphic(&session, id).unwrap();
    let shape = made.as_shape().unwrap();
    assert_eq!((shape.shape.as_str(), shape.bounds), ("Diamond", bounds));
    assert_eq!(plain_text(shape.text.rtf.as_deref().unwrap()), "New");
    assert!(!made.style.shadow.draws, "a new shape casts no shadow");
    assert!(made.style.fill.draws && made.style.stroke.draws);
    // The next one made has the next ID.
    assert_eq!(add(&mut session, "Circle", bounds, None), 15);

    // Written and read again, both are there as made, and the document
    // has no faults.
    let written = file_for(&file, session.document());
    let loaded = Document::from_plist(&written.data).unwrap();
    assert!(loaded.issues.is_empty(), "{:?}", loaded.issues);
    let again = loaded.document.canvases[0].find(14).unwrap();
    assert_eq!(again.as_shape().unwrap().bounds, bounds);
    assert_eq!(again.as_shape().unwrap().shape, "Diamond");
    assert!(!again.style.shadow.draws);
    assert!(loaded.document.canvases[0].find(15).is_some());

    assert!(session.undo() && session.undo());
    assert_eq!(**session.document(), original);
}

#[test]
fn a_connection_is_attached_aimed_and_labelled() {
    let mut session = Session::new(open("features/flow.graffle").0);
    let report = session
        .apply(&Command::Connect {
            canvas: 0,
            tail: 3,
            head: 12,
            label: Some("then".into()),
            tail_magnet: None,
            head_magnet: None,
        })
        .unwrap();
    assert_eq!(said(&report), [(14, "created"), (15, "created")]);

    let canvas = &session.document().canvases[0];
    let line = canvas.find(14).unwrap();
    let ends = line.as_line().unwrap();
    assert_eq!(ends.tail.as_ref().map(|tail| tail.target), Some(3));
    assert_eq!(ends.head.as_ref().map(|head| head.target), Some(12));
    // Stored ends are the middles of what they are attached to.
    assert_eq!(
        ends.points[0],
        canvas.find(3).unwrap().bounds().unwrap().center()
    );
    assert_eq!(
        ends.points[1],
        canvas.find(12).unwrap().bounds().unwrap().center()
    );
    assert_eq!(line.style.stroke.head_arrow.as_deref(), Some("FilledArrow"));
    assert!(!line.style.fill.draws && !line.style.shadow.draws);

    // The label is a label of that line, at its middle, drawn as text
    // alone.
    let label = canvas.find(15).unwrap();
    let attachment = label.as_shape().unwrap().label_of.clone().unwrap();
    assert_eq!((attachment.line, attachment.position), (14, 0.5));
    let wanted = route(line, canvas).unwrap().label_center(0.5, 0.0).unwrap();
    assert!((label.bounds().unwrap().center() - wanted).hypot() < 1e-9);
    assert!(!label.style.fill.draws && !label.style.stroke.draws);

    // The canvas's graph has the new edge.
    let graph = Graph::of(canvas);
    assert!(
        graph
            .edges
            .iter()
            .any(|edge| edge.line == 14 && edge.tail == Some(3) && edge.head == Some(12)),
        "{:?}",
        graph.edges
    );
    // And the line follows its shapes like any other.
    let report = session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![3],
            by: diagrand_model::Vec2::new(0.0, 100.0),
        })
        .unwrap();
    assert!(said(&report).contains(&(14, "route")));
    assert!(said(&report).contains(&(15, "label")));
}

#[test]
fn what_cannot_be_made_is_refused() {
    let (document, _) = open("features/flow.graffle");
    let original = document.clone();
    let mut session = Session::new(document);
    let shape = |shape: &str, bounds: Rect, canvas: usize| Command::AddShape {
        canvas,
        shape: shape.to_owned(),
        bounds,
        name: None,
        text: None,
    };
    let fine = Rect::new(0.0, 0.0, 10.0, 10.0);
    for command in [
        shape("Blob", fine, 0),
        shape("Circle", Rect::new(0.0, 0.0, 0.0, 10.0), 0),
        shape("Circle", Rect::new(f64::NAN, 0.0, 10.0, 10.0), 0),
    ] {
        assert!(matches!(
            session.apply(&command),
            Err(CommandError::BadValue(_))
        ));
    }
    // The second canvas's active layer is locked.
    assert_eq!(
        session.apply(&shape("Circle", fine, 1)),
        Err(CommandError::LayerLocked {
            canvas: 1,
            layer: "Layer 1".into()
        })
    );
    let connect = |tail, head| Command::Connect {
        canvas: 0,
        tail,
        head,
        label: None,
        tail_magnet: None,
        head_magnet: None,
    };
    // To itself, to a line, to a label, to nothing.
    for (tail, head) in [(3, 3), (3, 5), (9, 3)] {
        assert!(matches!(
            session.apply(&connect(tail, head)),
            Err(CommandError::BadValue(_))
        ));
    }
    assert!(matches!(
        session.apply(&connect(3, 99)),
        Err(CommandError::NoSuchGraphic { .. })
    ));
    assert!(!session.can_undo());
    assert_eq!(**session.document(), original);
}

#[test]
fn deleting_takes_labels_with_lines_and_lets_go_of_lines_that_stay() {
    let (document, file) = open("features/flow.graffle");
    let original = document.clone();
    let mut session = Session::new(document);

    // A line goes with its label.
    let report = session
        .apply(&Command::Delete {
            canvas: 0,
            graphics: vec![6],
            keep_lines: true,
        })
        .unwrap();
    assert_eq!(said(&report), [(6, "removed"), (9, "removed")]);
    assert!(graphic(&session, 6).is_none() && graphic(&session, 9).is_none());

    // A shape goes; the lines attached to it stay, let go at that end and
    // left where they were seen to end.
    let seen = {
        let canvas = &session.document().canvases[0];
        let routed = route(canvas.find(5).unwrap(), canvas).unwrap();
        use kurbo::ParamCurve as _;
        routed.between.segments().last().unwrap().end()
    };
    let report = session
        .apply(&Command::Delete {
            canvas: 0,
            graphics: vec![2],
            keep_lines: true,
        })
        .unwrap();
    assert_eq!(said(&report)[0], (2, "removed"));
    assert!(said(&report).contains(&(5, "attachment")));
    assert!(said(&report).contains(&(7, "attachment")));
    let line = graphic(&session, 5).unwrap().as_line().unwrap();
    assert!(line.head.is_none() && line.tail.is_some());
    assert!((*line.points.last().unwrap() - seen).hypot() < 1e-9);
    let other = graphic(&session, 7).unwrap().as_line().unwrap();
    assert!(other.tail.is_none() && other.head.is_some());

    // One member of a group goes and the group stays; then the group goes
    // with what is left in it.
    session
        .apply(&Command::Delete {
            canvas: 0,
            graphics: vec![13],
            keep_lines: true,
        })
        .unwrap();
    assert_eq!(graphic(&session, 12).unwrap().members().len(), 1);
    let report = session
        .apply(&Command::Delete {
            canvas: 0,
            graphics: vec![12],
            keep_lines: true,
        })
        .unwrap();
    assert_eq!(said(&report)[..2], [(12, "removed"), (4, "removed")]);

    // What is left is a sound document.
    let written = file_for(&file, session.document());
    let loaded = Document::from_plist(&written.data).unwrap();
    assert!(loaded.issues.is_empty(), "{:?}", loaded.issues);
    assert!(loaded.document.canvases[0].find(2).is_none());

    // Deleting is undone like anything else.
    while session.undo() {}
    assert_eq!(**session.document(), original);

    // What is locked, or not there, is not deleted.
    assert!(matches!(
        session.apply(&Command::Delete {
            canvas: 1,
            graphics: vec![5],
            keep_lines: true,
        }),
        Err(CommandError::Locked { .. })
    ));
    assert!(matches!(
        session.apply(&Command::Delete {
            canvas: 0,
            graphics: vec![1, 99],
            keep_lines: true,
        }),
        Err(CommandError::NoSuchGraphic { .. })
    ));
    assert!(graphic(&session, 1).is_some());
}

#[test]
fn deleting_a_shape_takes_the_lines_attached_to_it() {
    let (document, file) = open("features/flow.graffle");
    let original = document.clone();
    let mut session = Session::new(document);
    // #2 has three lines: #5 to it, #6 and #7 from it, and the last two
    // have labels, #9 and #10.
    let report = session
        .apply(&Command::Delete {
            canvas: 0,
            graphics: vec![2],
            keep_lines: false,
        })
        .unwrap();
    let mut gone: Vec<i64> = said(&report)
        .into_iter()
        .map(|(id, what)| {
            assert_eq!(what, "removed");
            id
        })
        .collect();
    gone.sort_unstable();
    assert_eq!(gone, [2, 5, 6, 7, 9, 10]);
    // What they joined it to is untouched, and nothing is left hanging.
    for id in [1, 3, 12, 4] {
        assert!(graphic(&session, id).is_some(), "#{id}");
    }
    let written = file_for(&file, session.document());
    let loaded = Document::from_plist(&written.data).unwrap();
    assert!(loaded.issues.is_empty(), "{:?}", loaded.issues);
    assert!(Graph::of(&loaded.document.canvases[0]).edges.is_empty());

    // One undo brings back the shape and every line and label.
    assert!(session.undo());
    assert_eq!(**session.document(), original);

    // A line attached to a line that goes, goes too. Join #1 to #3, and
    // hang another line on that one.
    let made = session
        .apply(&Command::Connect {
            canvas: 0,
            tail: 1,
            head: 3,
            label: None,
            tail_magnet: None,
            head_magnet: None,
        })
        .unwrap();
    let first = made.changes[0].graphic.unwrap();
    let mut document = (**session.document()).clone();
    std::sync::Arc::make_mut(&mut document.canvases[0]).modify(5, |graphic| {
        if let diagrand_model::GraphicKind::Line(line) = &mut graphic.kind {
            line.head = Some(diagrand_model::Connection::to(first));
        }
    });
    let mut session = Session::new(document);
    let report = session
        .apply(&Command::Delete {
            canvas: 0,
            graphics: vec![3],
            keep_lines: false,
        })
        .unwrap();
    let gone: Vec<i64> = said(&report).into_iter().map(|(id, _)| id).collect();
    assert!(gone.contains(&first) && gone.contains(&5), "{gone:?}");
}

#[test]
fn a_line_drawn_by_hand_is_attached_where_it_starts_or_ends_on_a_shape() {
    use diagrand_engine::session::EndPlace;
    use diagrand_model::Point;

    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    let mut session = Session::new(Document::from_plist(&file.data).unwrap().document);
    let draw = |tail, head| Command::DrawLine {
        canvas: 0,
        tail,
        via: Vec::new(),
        head,
    };
    let line_of = |session: &Session, id: i64| {
        session.document().canvases[0]
            .find(id)
            .unwrap()
            .as_line()
            .unwrap()
            .clone()
    };
    // From the circle #1 to a place: attached at its tail, free at its
    // head, with an arrowhead there.
    let report = session
        .apply(&draw(
            EndPlace::On(1),
            EndPlace::Free(Point::new(400.0, 60.0)),
        ))
        .unwrap();
    assert_eq!(report.changes.len(), 1);
    assert_eq!(report.changes[0].property, "created");
    let id = report.changes[0].graphic.unwrap();
    let line = line_of(&session, id);
    assert_eq!(line.tail.as_ref().map(|tail| tail.target), Some(1));
    assert!(line.head.is_none());
    assert_eq!(
        line.points,
        [Point::new(140.0, 80.0), Point::new(400.0, 60.0)]
    );
    let drawn = session.document().canvases[0].find(id).unwrap();
    assert!(drawn.style.stroke.head_arrow.is_some() && !drawn.style.fill.draws);

    // From a place to a shape, between two shapes, and between two places.
    let report = session
        .apply(&draw(
            EndPlace::Free(Point::new(500.0, 500.0)),
            EndPlace::On(3),
        ))
        .unwrap();
    let line = line_of(&session, report.changes[0].graphic.unwrap());
    assert!(line.tail.is_none() && line.head.is_some());
    let report = session
        .apply(&draw(EndPlace::On(1), EndPlace::On(3)))
        .unwrap();
    let line = line_of(&session, report.changes[0].graphic.unwrap());
    assert!(line.tail.is_some() && line.head.is_some());
    let free = draw(
        EndPlace::Free(Point::new(10.0, 10.0)),
        EndPlace::Free(Point::new(90.0, 10.0)),
    );
    assert!(session.apply(&free).is_ok());

    // What is no line is refused: from a shape to itself, onto a label or
    // a line, or from a point to the same point.
    let nowhere = EndPlace::Free(Point::new(10.0, 10.0));
    for (tail, head) in [
        (EndPlace::On(1), EndPlace::On(1)),
        (EndPlace::On(1), EndPlace::On(9)),
        (EndPlace::On(5), EndPlace::On(1)),
        (nowhere, nowhere),
        (nowhere, EndPlace::Free(Point::new(f64::NAN, 0.0))),
    ] {
        assert!(
            session.apply(&draw(tail, head)).is_err(),
            "{tail:?} {head:?}"
        );
    }
}

#[test]
fn the_box_of_words_that_stand_alone_follows_the_words() {
    use diagrand_engine::properties::{self, Value};
    use diagrand_model::Point;

    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    let mut session = Session::new(Document::from_plist(&file.data).unwrap().document);
    let report = session
        .apply(&Command::AddText {
            canvas: 0,
            at: Point::new(300.0, 400.0),
            size: None,
            text: "Title".to_owned(),
            name: None,
        })
        .unwrap();
    let id = report.changes[0].graphic.unwrap();
    let bounds = |session: &Session| {
        session.document().canvases[0]
            .find(id)
            .unwrap()
            .bounds()
            .unwrap()
    };
    let set = |name: &str, value: Value| Command::Set {
        canvas: 0,
        graphics: vec![id],
        property: name.to_owned(),
        value,
    };
    let small = bounds(&session);
    // Made twice as large, the words have a box twice as large, from the
    // same top left corner: they do not run out of the old one.
    session
        .apply(&set("font.size", Value::Number(32.0)))
        .unwrap();
    let large = bounds(&session);
    assert_eq!((large.x, large.y), (300.0, 400.0));
    assert!(large.width > small.width * 1.5 && large.height > small.height * 1.5);
    // More words, a wider box; fewer, a narrower.
    session
        .apply(&set("text", Value::Text("A longer title".to_owned())))
        .unwrap();
    assert!(bounds(&session).width > large.width * 2.0);
    // A color changes nothing about how much room the words need.
    let before = bounds(&session);
    let color = properties::find("text.color")
        .unwrap()
        .parse("#CC0000")
        .unwrap();
    session.apply(&set("text.color", color)).unwrap();
    assert_eq!(bounds(&session), before);

    // The words of a shape with a box of its own leave the box alone.
    let shape = Command::Set {
        canvas: 0,
        graphics: vec![3],
        property: "font.size".to_owned(),
        value: Value::Number(30.0),
    };
    let was = session.document().canvases[0].find(3).unwrap().bounds();
    session.apply(&shape).unwrap();
    assert_eq!(
        session.document().canvases[0].find(3).unwrap().bounds(),
        was
    );
}

#[test]
fn a_graphic_is_made_in_the_style_of_another() {
    use diagrand_engine::properties::find;
    use diagrand_engine::styles::DRAWN;
    use diagrand_model::Point;
    use std::sync::Arc;
    let (document, _) = open("features/flow.graffle");
    let mut session = Session::new(document);
    // What a graphic's drawn properties come to, as `set` would take them.
    let drawn = |graphic: &Graphic| -> Vec<(&str, String)> {
        DRAWN
            .iter()
            .filter_map(|name| Some((*name, find(name)?.read(graphic)?)))
            .collect()
    };
    let canvas = &session.document().canvases[0];
    // #3 is the dashed box "Save record", filled; and a line of the flow.
    let boxed = Arc::new(canvas.find(3).unwrap().clone());
    let mut line = None;
    canvas.walk(|graphic: &Graphic, _| {
        if line.is_none() && graphic.as_line().is_some() {
            line = Some(graphic.clone());
        }
    });
    let mut line = line.unwrap();
    // A line drawn in a style of its own: wider, red, with a head.
    for (name, value) in [
        ("stroke.width", "3"),
        ("stroke.color", "#C00000"),
        ("head", "FilledArrow"),
    ] {
        let property = find(name).unwrap();
        let value = property.parse(value).unwrap();
        diagrand_engine::properties::set_on(&mut line, property, &value);
    }
    let line = Arc::new(line);

    // A shape in the box's style has its fill, stroke and dash, and has
    // words of its own in the box's font.
    let report = session
        .apply(&Command::Like {
            made: Box::new(Command::AddShape {
                canvas: 0,
                shape: "Rectangle".to_owned(),
                bounds: Rect::new(500.0, 300.0, 120.0, 60.0),
                name: None,
                text: Some("Like it".to_owned()),
            }),
            like: boxed.clone(),
        })
        .unwrap();
    let made = report.changes[0].graphic.unwrap();
    assert_eq!(said(&report), [(made, "created")]);
    assert_eq!(drawn(graphic(&session, made).unwrap()), drawn(&boxed));
    // Undone in one step.
    session.undo();
    assert!(graphic(&session, made).is_none());

    // A free line in the line's style.
    let report = session
        .apply(&Command::Like {
            made: Box::new(Command::AddLine {
                canvas: 0,
                points: vec![Point::new(500.0, 500.0), Point::new(600.0, 520.0)],
                name: None,
            }),
            like: line.clone(),
        })
        .unwrap();
    let made = report.changes[0].graphic.unwrap();
    assert_eq!(drawn(graphic(&session, made).unwrap()), drawn(&line));
}

#[test]
fn a_line_drawn_by_hand_passes_through_the_points_clicked() {
    use diagrand_engine::session::EndPlace;
    use diagrand_model::Point;

    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    let mut session = Session::new(Document::from_plist(&file.data).unwrap().document);
    let via = vec![Point::new(600.0, 400.0), Point::new(600.0, 500.0)];
    let report = session
        .apply(&Command::DrawLine {
            canvas: 0,
            tail: EndPlace::Free(Point::new(500.0, 400.0)),
            via: via.clone(),
            head: EndPlace::On(1),
        })
        .unwrap();
    let id = report.changes[0].graphic.unwrap();
    let line = session.document().canvases[0].find(id).unwrap();
    let points = &line.as_line().unwrap().points;
    assert_eq!(points[1..points.len() - 1], via[..]);
    assert_eq!(points[0], Point::new(500.0, 400.0));
    // One step undoes it.
    session.undo();
    assert!(session.document().canvases[0].find(id).is_none());
}

#[test]
fn a_label_is_put_on_a_line_where_it_was_typed() {
    use diagrand_text::attributed::AttributedText;

    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    let mut session = Session::new(Document::from_plist(&file.data).unwrap().document);
    let report = session
        .apply(&Command::AddLabel {
            canvas: 0,
            line: 5,
            position: 0.25,
            size: Some((40.0, 24.0)),
            text: AttributedText::plain("Yes"),
        })
        .unwrap();
    let id = report.changes[0].graphic.unwrap();
    let canvas = &session.document().canvases[0];
    let label = canvas.find(id).unwrap();
    let shape = label.as_shape().unwrap();
    let on = shape.label_of.as_ref().unwrap();
    assert_eq!((on.line, on.position), (5, 0.25));
    assert_eq!((shape.bounds.width, shape.bounds.height), (40.0, 24.0));
    assert!(!label.style.fill.draws && !label.style.stroke.draws);
    // Its middle is on the line, a quarter of the way along.
    let routed = diagrand_geom::route(canvas.find(5).unwrap(), canvas).unwrap();
    let middle = routed.label_center(0.25, 0.0).unwrap();
    let center = shape.bounds.center();
    assert!(
        center.distance(middle) < 0.01,
        "{center:?} against {middle:?}"
    );
    // Only a line has labels.
    assert!(
        session
            .apply(&Command::AddLabel {
                canvas: 0,
                line: 1,
                position: 0.5,
                size: None,
                text: AttributedText::plain("No"),
            })
            .is_err()
    );
}

/// A line's end may be put on a particular magnet, by its place among the
/// magnets counting from 1, as the file counts: by `Connect`, `DrawLine`
/// and `SetLineEnd`. A magnet the graphic has not is refused, saying which
/// it has.
#[test]
fn a_line_end_goes_on_a_particular_magnet() {
    use diagrand_engine::session::EndPlace;
    let (document, _) = open("features/flow.graffle");
    let mut session = Session::new(document);
    let magnets = graphic(&session, 4).unwrap().magnets.len();
    assert!(magnets >= 2, "#4 has magnets");
    let head_of = |session: &Session, id: i64| {
        graphic(session, id)
            .and_then(Graphic::as_line)
            .and_then(|line| line.head.as_ref())
            .map(|head| (head.target, head.magnet))
    };
    let report = session
        .apply(&Command::Connect {
            canvas: 0,
            tail: 1,
            head: 4,
            label: None,
            tail_magnet: None,
            head_magnet: Some(2),
        })
        .unwrap();
    let line = report.changes[0].graphic.unwrap();
    assert_eq!(head_of(&session, line), Some((4, Some(2))));
    // Settled, its stored end is where it is aimed: that magnet.
    let canvas = &session.document().canvases[0];
    let shape = canvas.find(4).unwrap();
    let magnet = diagrand_geom::magnet_place(shape, shape.magnets[1], canvas).unwrap();
    let points = &graphic(&session, line).unwrap().as_line().unwrap().points;
    let end = *points.last().unwrap();
    assert!((end - magnet).hypot() < 0.01, "{end:?} at {magnet:?}");

    // Moved to another magnet, and the report says which.
    let report = session
        .apply(&Command::SetLineEnd {
            canvas: 0,
            line,
            head: true,
            to: EndPlace::Magnet(4, 1),
        })
        .unwrap();
    assert_eq!(head_of(&session, line), Some((4, Some(1))));
    let said: Vec<&str> = report
        .changes
        .iter()
        .filter_map(|change| change.after.as_deref())
        .collect();
    assert!(said.contains(&"#4 magnet 1"), "{said:?}");
    // Put on the shape as a whole, where it is already, it keeps its magnet.
    session
        .apply(&Command::SetLineEnd {
            canvas: 0,
            line,
            head: true,
            to: EndPlace::On(4),
        })
        .unwrap();
    assert_eq!(head_of(&session, line), Some((4, Some(1))));

    // Drawn by hand onto a magnet.
    let report = session
        .apply(&Command::DrawLine {
            canvas: 0,
            tail: EndPlace::Free(diagrand_model::Point::new(600.0, 500.0)),
            via: Vec::new(),
            head: EndPlace::Magnet(4, 2),
        })
        .unwrap();
    let drawn = report.changes[0].graphic.unwrap();
    assert_eq!(head_of(&session, drawn), Some((4, Some(2))));

    // A magnet it has not is refused.
    let refused = session
        .apply(&Command::SetLineEnd {
            canvas: 0,
            line,
            head: true,
            to: EndPlace::Magnet(4, 99),
        })
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains(&format!("has magnets 1 to {magnets}")),
        "{refused}"
    );
    let refused = session
        .apply(&Command::SetLineEnd {
            canvas: 0,
            line,
            head: true,
            to: EndPlace::Magnet(2, 1),
        })
        .unwrap_err();
    assert!(refused.to_string().contains("has no magnets"), "{refused}");
}

/// Magnets are added to a shape where it is pressed, moved, and taken
/// away, the lines on them following.
#[test]
fn magnets_are_added_moved_and_taken_away() {
    use diagrand_engine::session::EndPlace;
    use diagrand_model::Point;
    let (document, _) = open("features/flow.graffle");
    let mut session = Session::new(document);
    // #3, at (60,330) 160×60, has none: one at its right edge's middle.
    assert!(graphic(&session, 3).unwrap().magnets.is_empty());
    session
        .apply(&Command::AddMagnet {
            canvas: 0,
            graphic: 3,
            at: Point::new(220.0, 360.0),
        })
        .unwrap();
    assert_eq!(
        graphic(&session, 3).unwrap().magnets,
        [Point::new(0.5, 0.0)]
    );
    // A line put on it is aimed there; the magnet moved to the foot, the
    // line follows.
    let report = session
        .apply(&Command::DrawLine {
            canvas: 0,
            tail: EndPlace::Free(Point::new(400.0, 500.0)),
            via: Vec::new(),
            head: EndPlace::Magnet(3, 1),
        })
        .unwrap();
    let line = report.changes[0].graphic.unwrap();
    let head = |session: &Session| {
        let line = graphic(session, line).unwrap().as_line().unwrap();
        (
            *line.points.last().unwrap(),
            line.head.clone().unwrap().magnet,
        )
    };
    let near = |(at, magnet): (Point, Option<i64>), want: Point| {
        assert!((at - want).hypot() < 0.05, "{at:?} near {want:?}");
        magnet
    };
    assert_eq!(near(head(&session), Point::new(220.0, 360.0)), Some(1));
    session
        .apply(&Command::MoveMagnet {
            canvas: 0,
            graphic: 3,
            magnet: 1,
            to: Point::new(140.0, 390.0),
        })
        .unwrap();
    assert_eq!(
        graphic(&session, 3).unwrap().magnets,
        [Point::new(0.0, 0.5)]
    );
    assert_eq!(near(head(&session), Point::new(140.0, 390.0)), Some(1));
    // Taken away, the line is on the shape as a whole.
    session
        .apply(&Command::DeleteMagnet {
            canvas: 0,
            graphic: 3,
            magnet: 1,
        })
        .unwrap();
    assert!(graphic(&session, 3).unwrap().magnets.is_empty());
    assert_eq!(head(&session).1, None);
    // The magnets after one taken away keep their lines.
    let line_on = |session: &mut Session, magnet| {
        let report = session
            .apply(&Command::DrawLine {
                canvas: 0,
                tail: EndPlace::Free(Point::new(700.0, 500.0)),
                via: Vec::new(),
                head: EndPlace::Magnet(4, magnet),
            })
            .unwrap();
        report.changes[0].graphic.unwrap()
    };
    let on_third = line_on(&mut session, 3);
    session
        .apply(&Command::DeleteMagnet {
            canvas: 0,
            graphic: 4,
            magnet: 1,
        })
        .unwrap();
    let magnet_of = |session: &Session, id| {
        graphic(session, id)
            .unwrap()
            .as_line()
            .unwrap()
            .head
            .clone()
            .unwrap()
            .magnet
    };
    assert_eq!(magnet_of(&session, on_third), Some(2));

    // What has no magnets, or is not there, is said.
    assert!(
        session
            .apply(&Command::MoveMagnet {
                canvas: 0,
                graphic: 1,
                magnet: 1,
                to: Point::new(0.0, 0.0),
            })
            .unwrap_err()
            .to_string()
            .contains("has no magnets")
    );
    assert!(
        session
            .apply(&Command::AddMagnet {
                canvas: 0,
                graphic: 5,
                at: Point::new(0.0, 0.0),
            })
            .unwrap_err()
            .to_string()
            .contains("cannot have magnets")
    );
}

/// The `magnets` property: OmniGraffle's sets by name, or points; a line
/// on a magnet that is gone is on the shape as a whole.
#[test]
fn magnets_are_set_by_name_or_as_points() {
    use diagrand_engine::properties::find;
    use diagrand_model::Point;
    let (document, _) = open("features/flow.graffle");
    let mut session = Session::new(document);
    let property = find("magnets").unwrap();
    let read = |session: &Session, id| property.read(graphic(session, id).unwrap());
    // #4 has the four middles, as most of OmniGraffle's shapes do.
    assert_eq!(read(&session, 4).as_deref(), Some("compass"));
    assert_eq!(read(&session, 3).as_deref(), Some("none"));
    assert_eq!(
        property.read(graphic(&session, 5).unwrap()),
        None,
        "a line has none"
    );
    let set = |session: &mut Session, id, text: &str| {
        session.apply(&Command::Set {
            canvas: 0,
            graphics: vec![id],
            property: "magnets".into(),
            value: property.parse(text).unwrap(),
        })
    };
    set(&mut session, 3, "3-per-side").unwrap();
    assert_eq!(graphic(&session, 3).unwrap().magnets.len(), 12);
    assert_eq!(read(&session, 3).as_deref(), Some("3-per-side"));
    // As OmniGraffle wrote them for a diagram of the owner's: the second,
    // the middle of the top, a third again as far out as the frame.
    assert_eq!(
        graphic(&session, 3).unwrap().magnets[1],
        Point::new(0.0, -4.0 / 3.0)
    );
    set(&mut session, 3, "0.5,-1; -0.5,1").unwrap();
    assert_eq!(read(&session, 3).as_deref(), Some("0.5,-1; -0.5,1"));
    // #7 is on magnet 4 of #4: with two magnets left, it is let go of it.
    let magnet_of_7 = |session: &Session| {
        graphic(session, 7)
            .unwrap()
            .as_line()
            .unwrap()
            .head
            .as_ref()
            .unwrap()
            .magnet
    };
    assert_eq!(magnet_of_7(&session), Some(4));
    set(&mut session, 4, "top-bottom").unwrap();
    assert_eq!(magnet_of_7(&session), None);
    // What is not a set nor points is refused, saying what is taken.
    let refused = property.parse("lots").unwrap_err();
    assert!(
        refused.contains("compass") && refused.contains("x,y"),
        "{refused}"
    );
    assert!(property.parse("3,0").is_err(), "beyond -2 to 2");
    assert!(property.parse("11-per-side").is_err());
}

#[test]
fn moving_a_shape_with_lines_on_its_magnet_moves_only_their_ends_on_it() {
    use diagrand_engine::session::EndPlace;
    use diagrand_model::{Point, Vec2};
    let (document, _) = open("features/flow.graffle");
    let mut session = Session::new(document);
    // #3, at (60,330) 160×60, is given a magnet at the middle of its right
    // edge.
    let magnet = 3;
    session
        .apply(&Command::AddMagnet {
            canvas: 0,
            graphic: magnet,
            at: Point::new(220.0, 360.0),
        })
        .unwrap();
    let mut lines = Vec::new();
    for (tail, head) in [
        (
            EndPlace::Free(Point::new(500.0, 200.0)),
            EndPlace::Magnet(magnet, 1),
        ),
        (EndPlace::On(1), EndPlace::Magnet(magnet, 1)),
        (
            EndPlace::Magnet(magnet, 1),
            EndPlace::Free(Point::new(700.0, 400.0)),
        ),
    ] {
        let report = session
            .apply(&Command::DrawLine {
                canvas: 0,
                tail,
                via: Vec::new(),
                head,
            })
            .unwrap();
        lines.push(report.changes[0].graphic.unwrap());
    }
    let points = |session: &Session, id| {
        graphic(session, id)
            .unwrap()
            .as_line()
            .unwrap()
            .points
            .clone()
    };
    let before: Vec<_> = lines.iter().map(|id| points(&session, *id)).collect();
    session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![magnet],
            by: Vec2::new(30.0, 20.0),
        })
        .unwrap();
    let after: Vec<_> = lines.iter().map(|id| points(&session, *id)).collect();
    // The ends away from the magnet stay where they were.
    assert_eq!(after[0][0], before[0][0], "a free tail");
    assert_eq!(after[2][1], before[2][1], "a free head");
    // Each end on the magnet is where it went.
    let at = Point::new(250.0, 380.0);
    for (index, end) in [(0, 1), (1, 1), (2, 0)] {
        assert!(
            (after[index][end] - at).hypot() < 0.05,
            "{index}: {:?}",
            after[index]
        );
    }
}

/// What may be attached to what, as OmniGraffle's Connections inspector
/// says (4 December 2026): a graphic that takes no lines refuses a new one,
/// and a line whose ends may not be attached keeps them free; what is
/// attached already stays.
#[test]
fn what_takes_no_lines_and_what_may_not_attach_are_refused() {
    use diagrand_engine::properties::find;
    use diagrand_engine::session::EndPlace;
    let (document, _) = open("features/flow.graffle");
    let mut session = Session::new(document);
    let set = |session: &mut Session, id: i64, name: &str, value: bool| {
        let property = find(name).unwrap();
        session
            .apply(&Command::Set {
                canvas: 0,
                graphics: vec![id],
                property: name.to_owned(),
                value: property.parse(if value { "yes" } else { "no" }).unwrap(),
            })
            .unwrap();
    };
    let connect = |session: &mut Session, tail: i64, head: i64| {
        session.apply(&Command::Connect {
            canvas: 0,
            tail,
            head,
            label: None,
            tail_magnet: None,
            head_magnet: None,
        })
    };
    // #1 and #2 are joined by #5. #1 says it takes no lines: #5 stays on
    // it, and a new line to it is refused, saying how to allow it.
    set(&mut session, 1, "connections", false);
    assert_eq!(
        graphic(&session, 5)
            .unwrap()
            .as_line()
            .unwrap()
            .tail
            .as_ref()
            .map(|c| c.target),
        Some(1)
    );
    let refused = connect(&mut session, 3, 1).unwrap_err();
    assert!(refused.to_string().contains("connections=yes"), "{refused}");
    assert!(connect(&mut session, 3, 2).is_ok(), "#2 still takes lines");
    set(&mut session, 1, "connections", true);
    assert!(connect(&mut session, 3, 1).is_ok());

    // #5's ends may not be attached: its head stays on #2, it may be let
    // go at a place, and it may not be put on anything.
    set(&mut session, 5, "line.connects", false);
    let put = |session: &mut Session, to: EndPlace| {
        session.apply(&Command::SetLineEnd {
            canvas: 0,
            line: 5,
            head: true,
            to,
        })
    };
    let refused = put(&mut session, EndPlace::On(3)).unwrap_err();
    assert!(
        refused.to_string().contains("line.connects=yes"),
        "{refused}"
    );
    assert!(
        put(
            &mut session,
            EndPlace::Free(diagrand_model::Point::new(600.0, 500.0))
        )
        .is_ok()
    );
    assert!(put(&mut session, EndPlace::On(3)).is_err());
    set(&mut session, 5, "line.connects", true);
    assert!(put(&mut session, EndPlace::On(3)).is_ok());

    // Whether a shape dropped on it becomes its label is kept and read.
    set(&mut session, 5, "line.labels", false);
    assert!(
        !graphic(&session, 5)
            .unwrap()
            .as_line()
            .unwrap()
            .takes_labels
    );
}

/// A picture given to a shape is added to the document, numbered after
/// those it has, and written beside its plist; a flat file that gains one
/// is written zipped. One undo takes it back. A line takes none, and a file
/// of another kind is refused (4 December 2026).
#[test]
fn a_picture_given_to_a_shape_is_added_and_written_with_it() {
    use diagrand_engine::session::NewImage;
    use std::sync::Arc;
    let (document, original) = open("features/flow.graffle");
    let mut session = Session::new(document);
    let picture = NewImage {
        extension: "png".to_owned(),
        bytes: Arc::new(vec![0x89, b'P', b'N', b'G']),
    };
    session
        .apply(&Command::SetImage {
            canvas: 0,
            graphics: vec![3],
            image: Some(picture.clone()),
        })
        .unwrap();
    let document = session.document();
    let number = graphic(&session, 3)
        .unwrap()
        .as_shape()
        .unwrap()
        .image
        .unwrap();
    let name = format!("image{number}.png");
    assert!(document.images.contains(&name), "{:?}", document.images);

    let file = file_for(&original, document);
    assert_eq!(file.resources.get(&name), Some(&*picture.bytes));
    assert_eq!(
        file.form.container,
        diagrand_format::graffle::Container::Zip,
        "flow.graffle is flat; it is written zipped"
    );
    let back = Document::from_plist(&file.data).unwrap().document;
    assert!(back.images.contains(&name));

    // Taken away, and back by undo.
    session
        .apply(&Command::SetImage {
            canvas: 0,
            graphics: vec![3],
            image: None,
        })
        .unwrap();
    assert_eq!(
        graphic(&session, 3).unwrap().as_shape().unwrap().image,
        None
    );
    session.undo();
    assert_eq!(
        graphic(&session, 3).unwrap().as_shape().unwrap().image,
        Some(number)
    );

    // A line takes no picture, and a text file is no picture.
    let refused = session.apply(&Command::SetImage {
        canvas: 0,
        graphics: vec![5],
        image: Some(picture.clone()),
    });
    assert!(
        matches!(&refused, Err(CommandError::BadValue(said)) if said.contains("fills a shape")),
        "{refused:?}"
    );
    let refused = session.apply(&Command::SetImage {
        canvas: 0,
        graphics: vec![3],
        image: Some(NewImage {
            extension: "txt".to_owned(),
            bytes: Arc::new(vec![1]),
        }),
    });
    assert!(
        matches!(refused, Err(CommandError::BadValue(_))),
        "{refused:?}"
    );
}

/// A line reversed runs the other way: what its ends were on swapped, its
/// arrowheads staying with its head and tail; its label stays where it was,
/// measured from the other end. Reversed twice it is as it was; one undo
/// takes a reversing back; a shape cannot be reversed (4 December 2026).
#[test]
fn a_line_reversed_runs_the_other_way_and_its_label_stays() {
    let (document, _) = open("features/flow.graffle");
    let mut session = Session::new(document);
    let ends = |session: &Session| {
        let line = graphic(session, 6).unwrap().as_line().unwrap().clone();
        (
            line.tail.map(|c| c.target),
            line.head.map(|c| c.target),
            line.points.clone(),
        )
    };
    let label = |session: &Session| {
        let shape = graphic(session, 9).unwrap().as_shape().unwrap();
        let on = shape.label_of.clone().unwrap();
        (on.position, on.offset, shape.bounds.center())
    };
    let (tail, head, points) = ends(&session);
    let was = label(&session);
    let arrow = graphic(&session, 6)
        .unwrap()
        .style
        .stroke
        .head_arrow
        .clone();
    let reverse = Command::ReverseLines {
        canvas: 0,
        lines: vec![6],
    };
    session.apply(&reverse).unwrap();
    let (tail2, head2, _) = ends(&session);
    assert_eq!((tail2, head2), (head, tail));
    assert_eq!(points.len(), ends(&session).2.len());
    assert_eq!(
        graphic(&session, 6).unwrap().style.stroke.head_arrow,
        arrow,
        "the head keeps its arrow"
    );
    let now = label(&session);
    assert!((now.0 - (1.0 - was.0)).abs() < 1e-9);
    // Near where it was: a label's place is measured along what is left of
    // its line once it is cut back for its arrowhead, which is now at the
    // other end, so it moves by half that arrowhead's length.
    assert!(
        (now.2.x - was.2.x).abs() < 10.0 && (now.2.y - was.2.y).abs() < 10.0,
        "{was:?} {now:?}"
    );

    session.apply(&reverse).unwrap();
    assert_eq!(ends(&session).0, tail);
    assert!((label(&session).0 - was.0).abs() < 1e-9);
    session.undo();
    assert_eq!(ends(&session).0, head);

    let refused = session.apply(&Command::ReverseLines {
        canvas: 0,
        lines: vec![3],
    });
    assert!(
        matches!(refused, Err(CommandError::BadValue(_))),
        "{refused:?}"
    );
}

/// A stroke may be double, as OmniGraffle's are: marked by the share of its
/// width that is the gap, a half, on a line as on a shape; and single
/// again without it (4 December 2026).
#[test]
fn a_stroke_is_made_double_and_single_again() {
    use diagrand_engine::properties::find;
    let (document, original) = open("features/flow.graffle");
    let mut session = Session::new(document);
    let set = |session: &mut Session, id: i64, value: &str| {
        session
            .apply(&Command::Set {
                canvas: 0,
                graphics: vec![id],
                property: "stroke".to_owned(),
                value: find("stroke").unwrap().parse(value).unwrap(),
            })
            .unwrap();
    };
    let read =
        |session: &Session, id: i64| find("stroke").unwrap().read(graphic(session, id).unwrap());
    for id in [5, 4] {
        set(&mut session, id, "double");
        assert_eq!(read(&session, id).as_deref(), Some("double"));
        assert_eq!(
            graphic(&session, id).unwrap().style.stroke.gap_ratio,
            Some(0.5)
        );
    }
    // Written as OmniGraffle writes it, and read back so.
    let file = file_for(&original, session.document());
    let back = Document::from_plist(&file.data).unwrap().document;
    let line = back.canvases[0].find(5).unwrap();
    assert_eq!(line.style.stroke.gap_ratio, Some(0.5));
    set(&mut session, 5, "single");
    assert_eq!(graphic(&session, 5).unwrap().style.stroke.gap_ratio, None);
    assert_eq!(read(&session, 5).as_deref(), Some("single"));
}

/// How a shape's words fit it is set by name and read back, and written in
/// OmniGraffle's keys (4 December 2026); words that stand alone set to fit
/// take their size at once.
#[test]
fn how_words_fit_their_shape_is_set_and_written() {
    use diagrand_engine::properties::find;
    let (document, original) = open("features/flow.graffle");
    let mut session = Session::new(document);
    let set = |session: &mut Session, value: &str| {
        session
            .apply(&Command::Set {
                canvas: 0,
                graphics: vec![3],
                property: "text.fit".to_owned(),
                value: find("text.fit").unwrap().parse(value).unwrap(),
            })
            .unwrap();
    };
    let read = |session: &Session| find("text.fit").unwrap().read(graphic(session, 3).unwrap());
    for value in ["clip", "grow", "follow", "overflow", "fit"] {
        set(&mut session, value);
        assert_eq!(read(&session).as_deref(), Some(value));
        let file = file_for(&original, session.document());
        let back = Document::from_plist(&file.data).unwrap().document;
        let again = find("text.fit")
            .unwrap()
            .read(back.canvases[0].find(3).unwrap());
        assert_eq!(again.as_deref(), Some(value), "written and read back");
    }
    // A label has no say: it is sized by its words, always.
    assert!(
        find("text.fit")
            .unwrap()
            .read(graphic(&session, 9).unwrap())
            .is_none()
    );
}
