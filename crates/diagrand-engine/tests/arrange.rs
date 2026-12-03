//! Moving and resizing graphics, with the lines and labels that follow.
//!
//! The documents are `corpus/features/flow.graffle`, written by
//! `corpus/make_fixtures.py`, and `flow2.graffle`, OmniGraffle's copy of it,
//! which carries the routes OmniGraffle saved. On the first canvas:
//!
//! - `#1` a circle at (100,40), `#2` a diamond at (80,180), `#3` a rounded
//!   rectangle at (60,330);
//! - `#12` a group holding the rectangle `#4` and the circle `#13`;
//! - `#5` a straight line from `#1` to `#2`, `#6` one from `#2` to `#3`
//!   with the label `#9`, and `#7` an orthogonal line from `#2` to a magnet
//!   of `#4` with the label `#10`.
//!
//! The second canvas has one locked layer.

use diagrand_corpus::repository_document;
use diagrand_engine::save::{differs, file_for};
use diagrand_engine::session::{Command, CommandError, Session};
use diagrand_format::graffle::{GraffleFile, read_graffle_file};
use diagrand_geom::{logical_path, route};
use diagrand_model::{Canvas, Document, Graphic, Point, Rect, Vec2};

fn open(name: &str) -> (Document, GraffleFile) {
    let file = read_graffle_file(repository_document(name)).unwrap();
    let loaded = Document::from_plist(&file.data).unwrap();
    (loaded.document, file)
}

fn session(name: &str) -> Session {
    Session::new(open(name).0)
}

fn bounds(session: &Session, id: i64) -> Rect {
    session.document().canvases[0]
        .find(id)
        .and_then(Graphic::bounds)
        .unwrap()
}

fn ends(session: &Session, id: i64) -> (Point, Point) {
    let canvas = &session.document().canvases[0];
    let line = canvas.find(id).and_then(Graphic::as_line).unwrap();
    (line.points[0], *line.points.last().unwrap())
}

fn move_by(graphics: &[i64], x: f64, y: f64) -> Command {
    Command::Move {
        canvas: 0,
        graphics: graphics.to_vec(),
        by: Vec2::new(x, y),
    }
}

/// What a report says changed: each graphic with the property.
fn changed(report: &diagrand_engine::session::ChangeReport) -> Vec<(i64, &'static str)> {
    report
        .changes
        .iter()
        .map(|change| (change.graphic.unwrap(), change.property))
        .collect()
}

/// Where a label should be: where its line now carries it.
fn label_place(canvas: &Canvas, label: i64) -> Point {
    let attachment = canvas
        .find(label)
        .and_then(Graphic::as_shape)
        .and_then(|shape| shape.label_of.clone())
        .unwrap();
    let line = canvas.find(attachment.line).unwrap();
    route(line, canvas)
        .unwrap()
        .label_center(attachment.position, attachment.offset)
        .unwrap()
}

#[test]
fn a_shape_moves_and_its_lines_and_their_labels_follow() {
    let mut session = session("features/flow.graffle");
    assert_eq!(bounds(&session, 2), Rect::new(80.0, 180.0, 120.0, 80.0));
    let label_before = bounds(&session, 9);

    let report = session.apply(&move_by(&[2], 40.0, 0.0)).unwrap();
    assert_eq!(bounds(&session, 2), Rect::new(120.0, 180.0, 120.0, 80.0));
    // The shape is reported first, then what followed it.
    assert_eq!(
        changed(&report),
        [
            (2, "position"),
            (7, "route"),
            (6, "route"),
            (5, "route"),
            (10, "label"),
            (9, "label"),
        ]
    );
    assert_eq!(report.changes[0].before.as_deref(), Some("(80,180)"));
    assert_eq!(report.changes[0].after.as_deref(), Some("(120,180)"));

    // A straight line stores, for an attached end, the middle of what it
    // is attached to. The diamond's middle moved; the circle's did not.
    let (tail, head) = ends(&session, 5);
    assert_eq!(tail, Point::new(140.0, 80.0));
    assert_eq!(head, Point::new(180.0, 220.0));
    assert_eq!(ends(&session, 6).0, Point::new(180.0, 220.0));

    // Each label is centred where its line now carries it, and kept its
    // size.
    let canvas = &session.document().canvases[0];
    for label in [9, 10] {
        let now = bounds(&session, label);
        let wanted = label_place(canvas, label);
        assert!((now.center() - wanted).hypot() < 1e-9, "label {label}");
    }
    let label_after = bounds(&session, 9);
    assert_eq!(label_after.size(), label_before.size());
    assert_ne!(label_after.origin(), label_before.origin());

    // What was not attached to the diamond is as it was.
    assert_eq!(bounds(&session, 1), Rect::new(100.0, 40.0, 80.0, 80.0));
    assert_eq!(bounds(&session, 11), Rect::new(560.0, 40.0, 180.0, 40.0));
}

#[test]
fn undo_puts_everything_back_exactly() {
    let (document, file) = open("features/flow2.graffle");
    let original = document.clone();
    let mut session = Session::new(document);
    session.apply(&move_by(&[2, 12], 35.5, -12.25)).unwrap();
    session
        .apply(&Command::SetBounds {
            canvas: 0,
            graphic: 3,
            bounds: Rect::new(10.0, 300.0, 240.0, 90.0),
        })
        .unwrap();
    assert!(differs(&file, session.document()));

    assert!(session.undo());
    assert!(session.undo());
    assert!(!session.undo());
    assert_eq!(**session.document(), original);
    // And the file it would be written to is the file it was read from,
    // saved routes and picture and all.
    assert!(!differs(&file, session.document()));
    assert_eq!(file_for(&file, session.document()), file);

    assert!(session.redo());
    assert_eq!(bounds(&session, 2).x, 80.0 + 35.5);
    assert_eq!(bounds(&session, 3), Rect::new(60.0, 330.0, 160.0, 60.0));
}

#[test]
fn a_group_moves_as_one_and_a_member_named_with_it_moves_once() {
    let mut session = session("features/flow.graffle");
    // Naming the group and the rectangle inside it moves the rectangle
    // once, with its group.
    let report = session.apply(&move_by(&[12, 4], 0.0, 50.0)).unwrap();
    assert_eq!(bounds(&session, 4), Rect::new(300.0, 240.0, 160.0, 60.0));
    assert_eq!(bounds(&session, 13), Rect::new(446.0, 256.0, 28.0, 28.0));
    assert_eq!(bounds(&session, 12), Rect::new(300.0, 240.0, 174.0, 60.0));
    // The line attached to the rectangle follows, and its label with it.
    assert_eq!(
        changed(&report),
        [(12, "position"), (7, "route"), (10, "label")]
    );
    // A member can be moved inside its group, too.
    session.apply(&move_by(&[13], -6.0, 0.0)).unwrap();
    assert_eq!(bounds(&session, 13).x, 440.0);
    assert_eq!(bounds(&session, 4).x, 300.0);
}

#[test]
fn moving_everything_moves_every_route_and_label_by_the_same_distance() {
    for name in [
        "features/flow.graffle",
        "features/flow2.graffle",
        "probes/arrows2.graffle",
        "probes/strokes2.graffle",
    ] {
        let (document, _) = open(name);
        let by = Vec2::new(30.0, -20.0);
        for (index, canvas) in document.canvases.iter().enumerate() {
            let movable = |graphic: &Graphic| {
                !graphic.locked
                    && graphic
                        .as_shape()
                        .is_none_or(|shape| shape.label_of.is_none())
            };
            let locked_layer = canvas.layers.iter().any(|layer| layer.locked);
            if locked_layer {
                continue;
            }
            let all: Vec<i64> = canvas
                .graphics()
                .filter(|graphic| movable(graphic))
                .map(|graphic| graphic.id)
                .collect();
            // The routes as Diagrand works them out, before and after.
            let mut before = Vec::new();
            canvas.walk(|graphic, _| {
                if graphic.as_line().is_some() {
                    before.push((graphic.id, logical_path(graphic, canvas)));
                }
            });
            let mut labels = Vec::new();
            canvas.walk(|graphic, _| {
                if graphic
                    .as_shape()
                    .is_some_and(|shape| shape.label_of.is_some())
                {
                    labels.push((graphic.id, label_place(canvas, graphic.id)));
                }
            });

            let mut session = Session::new(document.clone());
            session
                .apply(&Command::Move {
                    canvas: index,
                    graphics: all,
                    by,
                })
                .unwrap();
            let moved = &session.document().canvases[index];
            for (id, route_before) in before {
                let line = moved.find(id).unwrap();
                // The route that goes into the file is the line's route as
                // it now stands, not the one it was read with.
                let kept = line.as_line().unwrap().stored_path.clone();
                assert_eq!(
                    kept,
                    diagrand_geom::route(
                        &{
                            let mut bare = line.clone();
                            if let diagrand_model::GraphicKind::Line(inner) = &mut bare.kind {
                                inner.forget_route();
                            }
                            bare
                        },
                        moved
                    )
                    .map(|routed| routed.logical),
                    "{name}: line {id} has a stale route"
                );
                let route_after = logical_path(line, moved);
                let wanted = kurbo::Affine::translate(by) * route_before;
                let close = wanted.elements().len() == route_after.elements().len()
                    && wanted.segments().zip(route_after.segments()).all(|(a, b)| {
                        use kurbo::ParamCurve as _;
                        (a.start() - b.start()).hypot() < 1e-6 && (a.end() - b.end()).hypot() < 1e-6
                    });
                assert!(
                    close,
                    "{name} canvas {index}: line {id} did not keep its shape"
                );
            }
            for (id, place_before) in labels {
                let now = moved.find(id).and_then(Graphic::bounds).unwrap().center();
                assert!(
                    (now - (place_before + by)).hypot() < 1e-6,
                    "{name} canvas {index}: label {id} is at {now:?}"
                );
            }
        }
    }
}

#[test]
fn a_shape_takes_new_bounds_and_a_group_is_scaled_to_them() {
    let mut session = session("features/flow.graffle");
    let report = session
        .apply(&Command::SetBounds {
            canvas: 0,
            graphic: 3,
            bounds: Rect::new(60.0, 330.0, 200.0, 80.0),
        })
        .unwrap();
    assert_eq!(bounds(&session, 3), Rect::new(60.0, 330.0, 200.0, 80.0));
    // Only the size is reported: the corner did not move. The line into
    // the shape is aimed at its new middle.
    assert_eq!(changed(&report)[..2], [(3, "size"), (6, "route")]);
    assert_eq!(report.changes[0].before.as_deref(), Some("160×60"));
    assert_eq!(report.changes[0].after.as_deref(), Some("200×80"));
    assert_eq!(ends(&session, 6).1, Point::new(160.0, 370.0));

    // A group twice as wide: its members are twice as wide and twice as
    // far from its corner.
    session
        .apply(&Command::SetBounds {
            canvas: 0,
            graphic: 12,
            bounds: Rect::new(300.0, 190.0, 348.0, 60.0),
        })
        .unwrap();
    assert_eq!(bounds(&session, 4), Rect::new(300.0, 190.0, 320.0, 60.0));
    assert_eq!(bounds(&session, 13), Rect::new(592.0, 206.0, 56.0, 28.0));
    assert_eq!(bounds(&session, 12), Rect::new(300.0, 190.0, 348.0, 60.0));

    // Asking for the bounds a thing already has changes nothing, and is no
    // step to undo.
    let steps = |session: &mut Session| {
        let mut count = 0;
        while session.undo() {
            count += 1;
        }
        for _ in 0..count {
            session.redo();
        }
        count
    };
    let before = steps(&mut session);
    let report = session
        .apply(&Command::SetBounds {
            canvas: 0,
            graphic: 12,
            bounds: Rect::new(300.0, 190.0, 348.0, 60.0),
        })
        .unwrap();
    assert!(report.changes.is_empty());
    let report = session.apply(&move_by(&[1, 2], 0.0, 0.0)).unwrap();
    assert!(report.changes.is_empty());
    assert_eq!(steps(&mut session), before);
}

#[test]
fn what_cannot_be_moved_is_refused_and_nothing_changes() {
    let (document, _) = open("features/flow.graffle");
    let original = document.clone();
    let mut session = Session::new(document);
    let refused = |session: &mut Session, command: Command| {
        let error = session.apply(&command).unwrap_err();
        assert!(!session.can_undo());
        error
    };

    // A label goes where its line goes.
    assert_eq!(
        refused(&mut session, move_by(&[1, 9], 5.0, 5.0)),
        CommandError::IsLabel {
            canvas: 0,
            graphic: 9,
            line: 6
        }
    );
    assert_eq!(
        refused(&mut session, move_by(&[1, 99], 5.0, 5.0)),
        CommandError::NoSuchGraphic {
            canvas: 0,
            graphic: 99
        }
    );
    assert!(matches!(
        refused(&mut session, move_by(&[1], f64::NAN, 0.0)),
        CommandError::BadValue(_)
    ));
    // The second canvas's only layer is locked.
    let on_locked = Command::Move {
        canvas: 1,
        graphics: vec![5],
        by: Vec2::new(1.0, 1.0),
    };
    assert_eq!(
        refused(&mut session, on_locked),
        CommandError::Locked {
            canvas: 1,
            graphic: 5,
            layer: true
        }
    );
    // A line has no size to set, and a size must be a size.
    let sized = |graphic, bounds| Command::SetBounds {
        canvas: 0,
        graphic,
        bounds,
    };
    assert_eq!(
        refused(&mut session, sized(5, Rect::new(0.0, 0.0, 10.0, 10.0))),
        CommandError::NotSizable {
            canvas: 0,
            graphic: 5
        }
    );
    for bad in [
        Rect::new(0.0, 0.0, 0.0, 10.0),
        Rect::new(0.0, 0.0, 10.0, -1.0),
        Rect::new(f64::INFINITY, 0.0, 10.0, 10.0),
    ] {
        assert!(matches!(
            refused(&mut session, sized(1, bad)),
            CommandError::BadValue(_)
        ));
    }
    let off_the_end = Command::Move {
        canvas: 7,
        graphics: vec![1],
        by: Vec2::new(1.0, 1.0),
    };
    assert!(matches!(
        refused(&mut session, off_the_end),
        CommandError::NoSuchCanvas { .. }
    ));
    assert_eq!(**session.document(), original);
}

#[test]
fn a_moved_document_is_written_without_stale_routes_or_picture() {
    // OmniGraffle's copy has a saved route on every line and, being flat, a
    // picture of the canvas in its property list.
    let (document, file) = open("features/flow2.graffle");
    let root = file.data.as_dictionary().unwrap();
    assert!(root.contains_key("!Preview"));
    let saved_routes = |file: &GraffleFile| -> Vec<i64> {
        let loaded = Document::from_plist(&file.data).unwrap().document;
        let mut with_route = Vec::new();
        loaded.canvases[0].walk(|graphic, _| {
            if graphic
                .as_line()
                .is_some_and(|line| line.stored_path.is_some())
            {
                with_route.push(graphic.id);
            }
        });
        with_route.sort_unstable();
        with_route
    };
    assert_eq!(saved_routes(&file), [5, 6, 7]);

    // Moving the circle changes the one line attached to it, which is
    // written with its new route in place of the old.
    let old_route = document.canvases[0]
        .find(5)
        .and_then(Graphic::as_line)
        .and_then(|line| line.stored_path.clone())
        .unwrap();
    let mut session = Session::new(document);
    session.apply(&move_by(&[1], 25.0, 0.0)).unwrap();
    let written = file_for(&file, session.document());
    assert_eq!(saved_routes(&written), [5, 6, 7]);
    let reread = Document::from_plist(&written.data).unwrap().document;
    let new_route = reread.canvases[0]
        .find(5)
        .and_then(Graphic::as_line)
        .and_then(|line| line.stored_path.clone())
        .unwrap();
    assert_ne!(new_route, old_route);
    assert_eq!(
        new_route,
        logical_path(reread.canvases[0].find(5).unwrap(), &reread.canvases[0])
    );
    assert!(
        !written
            .data
            .as_dictionary()
            .unwrap()
            .contains_key("!Preview")
    );
    assert_eq!(written.form, file.form);

    // Read back, the document is as the session holds it.
    let again = Document::from_plist(&written.data).unwrap().document;
    let circle = again.canvases[0].find(1).and_then(Graphic::bounds).unwrap();
    assert_eq!(circle, Rect::new(125.0, 40.0, 80.0, 80.0));
    let line = again.canvases[0]
        .find(5)
        .and_then(Graphic::as_line)
        .unwrap();
    assert_eq!(line.points[0], Point::new(165.0, 80.0));
    assert_eq!(
        again.canvases[0]
            .find(5)
            .map(|line| logical_path(line, &again.canvases[0])),
        session.document().canvases[0]
            .find(5)
            .map(|line| logical_path(line, &session.document().canvases[0]))
    );
}

#[test]
fn an_end_of_a_line_is_put_on_a_shape_or_let_go() {
    use diagrand_engine::session::EndPlace;

    let mut session = session("features/flow.graffle");
    let line = |session: &Session, id: i64| {
        session.document().canvases[0]
            .find(id)
            .unwrap()
            .as_line()
            .unwrap()
            .clone()
    };
    let end = |line: i64, head: bool, to: EndPlace| Command::SetLineEnd {
        canvas: 0,
        line,
        head,
        to,
    };
    // #6 runs from the diamond #2 to #3, with the label #9 half way.
    let label_before = session.document().canvases[0].find(9).unwrap().bounds();

    // Its head is let go at a place: attached to nothing, and there.
    let report = session
        .apply(&end(6, true, EndPlace::Free(Point::new(400.0, 400.0))))
        .unwrap();
    assert_eq!(report.changes[0].graphic, Some(6));
    let now = line(&session, 6);
    assert!(now.head.is_none() && now.tail.is_some());
    assert_eq!(now.points.last(), Some(&Point::new(400.0, 400.0)));
    // The label went with the line.
    let label_after = session.document().canvases[0].find(9).unwrap().bounds();
    assert_ne!(label_before, label_after);

    // Put on the circle #1, it is attached to it and aimed at its middle,
    // and its route stops at the circle's edge.
    session.apply(&end(6, true, EndPlace::On(1))).unwrap();
    let now = line(&session, 6);
    assert_eq!(now.head.as_ref().map(|head| head.target), Some(1));
    assert_eq!(now.points.last(), Some(&Point::new(140.0, 80.0)));
    let canvas = &session.document().canvases[0];
    let routed = diagrand_geom::route(canvas.find(6).unwrap(), canvas).unwrap();
    let stops = kurbo::Shape::bounding_box(&routed.between);
    assert!((stops.y0 - 120.0).abs() < 0.5, "{stops:?}");
    // Put there again, nothing changes; and that is no step to undo.
    let again = session.apply(&end(6, true, EndPlace::On(1))).unwrap();
    assert!(again.changes.is_empty());

    // A line does not join a shape to itself, nor join a label or a line.
    for to in [
        EndPlace::On(2),
        EndPlace::On(9),
        EndPlace::On(5),
        EndPlace::On(99),
    ] {
        assert!(session.apply(&end(6, true, to)).is_err(), "{to:?}");
    }
    assert!(session.apply(&end(1, true, EndPlace::On(2))).is_err());
    assert!(
        session
            .apply(&end(6, false, EndPlace::Free(Point::new(f64::NAN, 0.0))))
            .is_err()
    );
    // The tail can be moved the same way.
    session.apply(&end(6, false, EndPlace::On(3))).unwrap();
    assert_eq!(
        line(&session, 6).tail.as_ref().map(|tail| tail.target),
        Some(3)
    );

    // Each is a step, and undone the line is as it was.
    assert!(session.undo() && session.undo() && session.undo());
    assert!(!session.can_undo());
    let back = line(&session, 6);
    assert_eq!(back.head.as_ref().map(|head| head.target), Some(3));
    assert_eq!(
        session.document().canvases[0].find(9).unwrap().bounds(),
        label_before
    );
}

#[test]
fn several_graphics_are_stretched_together() {
    let mut session = session("features/flow.graffle");
    // The circle #1 at (100,40) 80×80 and #3 at (60,330) 160×60 are held
    // by the box (60,40) 160×350. Pulled to twice the width and half as
    // far again down, from the same corner, each is where it was on the
    // sheet: twice as far across, twice as wide, and half as tall again.
    let from = Rect::new(60.0, 40.0, 160.0, 350.0);
    let to = Rect::new(60.0, 40.0, 320.0, 525.0);
    let report = session
        .apply(&Command::Stretch {
            canvas: 0,
            graphics: vec![1, 3],
            from,
            to,
        })
        .unwrap();
    assert_eq!(bounds(&session, 1), Rect::new(140.0, 40.0, 160.0, 120.0));
    assert_eq!(bounds(&session, 3), Rect::new(60.0, 475.0, 320.0, 90.0));
    // The diamond between them was not selected, and stays; the lines
    // that join it to the two follow them.
    assert_eq!(bounds(&session, 2), Rect::new(80.0, 180.0, 120.0, 80.0));
    let canvas = &session.document().canvases[0];
    let down = route(canvas.find(6).unwrap(), canvas).unwrap();
    let reaches = kurbo::Shape::bounding_box(&down.between);
    assert!((reaches.y1 - 474.0).abs() < 1.5, "{reaches:?}");
    assert!(
        report
            .changes
            .iter()
            .any(|change| change.graphic == Some(1))
    );
    // It is one step: undone, both are as they were.
    assert!(session.undo());
    assert_eq!(bounds(&session, 1), Rect::new(100.0, 40.0, 80.0, 80.0));
    assert!(!session.can_undo());

    // A line with ends of its own is stretched by them; and that alone is
    // a change that can be undone.
    let report = session
        .apply(&Command::AddLine {
            canvas: 0,
            points: vec![Point::new(500.0, 400.0), Point::new(600.0, 500.0)],
            name: None,
        })
        .unwrap();
    let line = report.changes[0].graphic.unwrap();
    session
        .apply(&Command::Stretch {
            canvas: 0,
            graphics: vec![line],
            from: Rect::new(500.0, 400.0, 100.0, 100.0),
            to: Rect::new(500.0, 400.0, 200.0, 50.0),
        })
        .unwrap();
    assert_eq!(
        ends(&session, line),
        (Point::new(500.0, 400.0), Point::new(700.0, 450.0))
    );
    assert!(session.undo());
    assert_eq!(ends(&session, line).1, Point::new(600.0, 500.0));

    // No size at all is no shape to stretch to, and what is locked or not
    // there is not stretched.
    let bad = |graphics, to| Command::Stretch {
        canvas: 0,
        graphics,
        from,
        to,
    };
    assert!(
        session
            .apply(&bad(vec![1], Rect::new(0.0, 0.0, 0.0, 10.0)))
            .is_err()
    );
    assert!(session.apply(&bad(vec![99], to)).is_err());
}

#[test]
fn a_line_is_given_points_to_pass_through_and_made_straight_again() {
    let mut session = session("features/flow.graffle");
    let points = |session: &Session, id: i64| -> Vec<Point> {
        let line = session.document().canvases[0].find(id).unwrap();
        line.as_line().unwrap().points.clone()
    };
    let label = |session: &Session| bounds(session, 9);
    let before = points(&session, 6);
    let was = label(&session);
    assert_eq!(before.len(), 2);

    // Line #6 runs from the diamond to the rounded rectangle, with a
    // label. Bent out to the right, it still ends on both, and its label
    // has gone with it.
    let report = session
        .apply(&Command::SetLineVia {
            canvas: 0,
            line: 6,
            via: vec![Point::new(300.0, 250.0), Point::new(300.0, 320.0)],
        })
        .unwrap();
    let bent = points(&session, 6);
    assert_eq!(bent.len(), 4);
    assert_eq!(
        bent[1..3],
        [Point::new(300.0, 250.0), Point::new(300.0, 320.0)]
    );
    let changed = &report.changes[0];
    assert_eq!((changed.graphic, changed.property), (Some(6), "via"));
    assert_eq!(changed.before.as_deref(), Some("none"));
    assert_eq!(changed.after.as_deref(), Some("(300,250) (300,320)"));
    assert!(label(&session).x > was.x + 50.0, "{:?}", label(&session));
    let line = session.document().canvases[0].find(6).unwrap();
    let (tail, head) = {
        let line = line.as_line().unwrap();
        (
            line.tail.as_ref().unwrap().target,
            line.head.as_ref().unwrap().target,
        )
    };
    assert_eq!((tail, head), (2, 3), "its ends are where they were held");
    // What is drawn goes by way of both points.
    let drawn = route(line, &session.document().canvases[0]).unwrap();
    let passes = |at: Point| {
        drawn
            .path
            .segments()
            .any(|piece| kurbo::ParamCurveNearest::nearest(&piece, at, 0.1).distance_sq < 0.01)
    };
    assert!(passes(Point::new(300.0, 250.0)) && passes(Point::new(300.0, 320.0)));

    // The same again changes nothing, and is no step to undo.
    let again = session
        .apply(&Command::SetLineVia {
            canvas: 0,
            line: 6,
            via: vec![Point::new(300.0, 250.0), Point::new(300.0, 320.0)],
        })
        .unwrap();
    assert!(again.changes.is_empty());

    // Straight again, it is as it was, label and all; and so it is undone.
    session
        .apply(&Command::SetLineVia {
            canvas: 0,
            line: 6,
            via: Vec::new(),
        })
        .unwrap();
    assert_eq!(points(&session, 6).len(), 2);
    // (The file's own place for the label is a little off where a label
    // at the middle of this line goes, so it is not quite where it began.)
    let back = label(&session);
    assert!(back.x == was.x && (back.y - was.y).abs() < 10.0, "{back:?}");
    assert!(session.undo());
    assert_eq!(points(&session, 6).len(), 4);
    assert!(session.undo());
    assert_eq!(points(&session, 6), before);

    // What is not a line is not bent, nor a line's label, nor anything to
    // a place that is no place.
    for (line, via) in [
        (2, vec![Point::new(1.0, 1.0)]),
        (9, vec![Point::new(1.0, 1.0)]),
        (6, vec![Point::new(f64::NAN, 1.0)]),
        (6, vec![Point::new(1.0, 1.0); 65]),
        (404, vec![Point::new(1.0, 1.0)]),
    ] {
        assert!(
            session
                .apply(&Command::SetLineVia {
                    canvas: 0,
                    line,
                    via
                })
                .is_err(),
            "{line}"
        );
    }
    assert_eq!(points(&session, 6), before);
}

#[test]
fn a_diagram_is_laid_out_by_its_lines_and_keeps_its_corner() {
    use diagrand_engine::layout::{Direction, Settings};

    let mut session = session("features/flow.graffle");
    let layout = |graphics: Vec<i64>, direction| Command::Layout {
        canvas: 0,
        graphics,
        settings: Settings {
            direction,
            ..Settings::default()
        },
    };
    let corner = |session: &Session| {
        let all = [1, 2, 3, 12, 11].map(|id| bounds(session, id));
        (
            all.iter().map(|b| b.x).fold(f64::INFINITY, f64::min),
            all.iter().map(|b| b.y).fold(f64::INFINITY, f64::min),
        )
    };
    let was = corner(&session);
    let inside = bounds(&session, 13).x - bounds(&session, 12).x;
    // Line #6 is bent first, to see that a layout straightens it.
    session
        .apply(&Command::SetLineVia {
            canvas: 0,
            line: 6,
            via: vec![Point::new(20.0, 300.0)],
        })
        .unwrap();

    let report = session.apply(&layout(Vec::new(), Direction::Down)).unwrap();
    // The circle leads to the diamond, which leads to the rounded box and
    // to the group: three ranks, the last two side by side.
    let (start, check, save, fail) = (
        bounds(&session, 1),
        bounds(&session, 2),
        bounds(&session, 3),
        bounds(&session, 12),
    );
    assert!(start.y + start.height < check.y && check.y + check.height < save.y);
    assert_eq!(save.y, fail.y);
    assert!(save.x + save.width <= fail.x || fail.x + fail.width <= save.x);
    // The whole is where it was, and the group went as one thing.
    assert_eq!(corner(&session), was);
    assert_eq!(bounds(&session, 13).x - bounds(&session, 12).x, inside);
    // The note is joined to nothing, and stands to one side.
    assert!(bounds(&session, 11).x > fail.x.max(save.x));
    // The line that was bent runs straight again, and every line is still
    // joined to what it joined.
    let line = |id: i64| {
        let graphic = session.document().canvases[0].find(id).unwrap();
        graphic.as_line().unwrap().clone()
    };
    assert_eq!(line(6).points.len(), 2);
    assert_eq!(
        (line(6).tail.unwrap().target, line(6).head.unwrap().target),
        (2, 3)
    );
    assert_eq!(
        line(7).head.unwrap().target,
        4,
        "to the box inside the group"
    );
    assert!(
        report
            .changes
            .iter()
            .any(|c| c.graphic == Some(6) && c.property == "via")
    );
    // Places are whole points.
    for id in [1, 2, 3, 12, 11] {
        let b = bounds(&session, id);
        assert!(b.x.fract() == 0.0 && b.y.fract() == 0.0, "{b:?}");
    }

    // Laid out again it does not move: and that is no step to undo.
    let again = session.apply(&layout(Vec::new(), Direction::Down)).unwrap();
    assert!(again.changes.is_empty(), "{:?}", again.changes);
    // Sideways, the same ranks run left to right.
    session
        .apply(&layout(Vec::new(), Direction::Right))
        .unwrap();
    let (start, check, save) = (
        bounds(&session, 1),
        bounds(&session, 2),
        bounds(&session, 3),
    );
    assert!(start.x + start.width < check.x && check.x + check.width < save.x);
    assert_eq!(corner(&session), was);
    // One step back is the layout that ran down; another, the bent line.
    assert!(session.undo());
    assert_eq!(bounds(&session, 3).y, bounds(&session, 12).y);
    assert!(session.undo());
    assert_eq!(line_points(&session, 6), 3);

    // Only what is named is moved: here two of the three in the chain.
    let mut session = self::session("features/flow.graffle");
    let before = bounds(&session, 3);
    session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![2],
            by: Vec2::new(300.0, -100.0),
        })
        .unwrap();
    session.apply(&layout(vec![1, 2], Direction::Down)).unwrap();
    assert_eq!(bounds(&session, 3), before);
    assert_eq!(
        bounds(&session, 1).x + bounds(&session, 1).width / 2.0,
        bounds(&session, 2).x + bounds(&session, 2).width / 2.0,
        "one over the other"
    );

    // With no line between what is named, or on a layer that is locked,
    // there is nothing to go by; and what is not there is not laid out.
    for (canvas, graphics) in [(0, vec![1, 11]), (1, Vec::new()), (0, vec![404])] {
        let refused = session.apply(&Command::Layout {
            canvas,
            graphics,
            settings: Settings::default(),
        });
        assert!(refused.is_err());
    }
    let refused = session.apply(&Command::Layout {
        canvas: 0,
        graphics: Vec::new(),
        settings: Settings {
            gap: f64::NAN,
            ..Settings::default()
        },
    });
    assert!(matches!(refused, Err(CommandError::BadValue(_))));
}

fn line_points(session: &Session, id: i64) -> usize {
    let graphic = session.document().canvases[0].find(id).unwrap();
    graphic.as_line().unwrap().points.len()
}

#[test]
fn shapes_are_made_as_wide_or_as_tall_as_the_largest_keeping_their_middles() {
    use diagrand_engine::session::Axis;
    let mut session = session("features/flow.graffle");
    let middle = |bounds: Rect| {
        (
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        )
    };
    let ids = [1, 2, 3, 5];
    let was: Vec<Rect> = [1, 2, 3].iter().map(|&id| bounds(&session, id)).collect();
    let widest = was.iter().map(|b| b.width).fold(0.0, f64::max);
    session
        .apply(&Command::MatchSize {
            canvas: 0,
            graphics: ids.to_vec(),
            axis: Axis::Across,
        })
        .unwrap();
    for (&id, old) in [1, 2, 3].iter().zip(&was) {
        let now = bounds(&session, id);
        assert_eq!(now.width, widest, "#{id}");
        assert_eq!(now.height, old.height, "#{id}");
        assert_eq!(middle(now), middle(*old), "#{id}");
    }
    let tallest = was.iter().map(|b| b.height).fold(0.0, f64::max);
    session
        .apply(&Command::MatchSize {
            canvas: 0,
            graphics: ids.to_vec(),
            axis: Axis::Down,
        })
        .unwrap();
    for id in [1, 2, 3] {
        assert_eq!(bounds(&session, id).height, tallest, "#{id}");
        assert_eq!(bounds(&session, id).width, widest, "#{id}");
    }
    // One shape and a line are not enough.
    assert!(
        session
            .apply(&Command::MatchSize {
                canvas: 0,
                graphics: vec![1, 5],
                axis: Axis::Across,
            })
            .is_err()
    );
}

#[test]
fn spacing_evenly_down_leaves_out_the_lines_and_keeps_the_ends_and_the_sizes() {
    use diagrand_engine::session::Axis;
    let mut session = session("features/flow.graffle");
    // The circle #1, the diamond #2 and #3, with the lines #5 and #6
    // between them selected too.
    let shapes = [1, 2, 3];
    let was: Vec<Rect> = shapes.iter().map(|&id| bounds(&session, id)).collect();
    session
        .apply(&Command::Distribute {
            canvas: 0,
            graphics: vec![1, 5, 2, 6, 3],
            axis: Axis::Down,
            gap: None,
        })
        .unwrap();
    let now: Vec<Rect> = shapes.iter().map(|&id| bounds(&session, id)).collect();
    // The top of the top one and the bottom of the bottom one stay.
    assert_eq!(now[0].y, was[0].y);
    assert_eq!(now[2].y + now[2].height, was[2].y + was[2].height);
    // Nothing changes size, or moves across.
    for (old, new) in was.iter().zip(&now) {
        assert_eq!(
            (new.x, new.width, new.height),
            (old.x, old.width, old.height)
        );
    }
    // The gaps are the same.
    let first = now[1].y - (now[0].y + now[0].height);
    let second = now[2].y - (now[1].y + now[1].height);
    assert!((first - second).abs() < 1e-9, "{first} and {second}");
    // Two shapes and lines are not enough to space evenly.
    assert!(
        session
            .apply(&Command::Distribute {
                canvas: 0,
                graphics: vec![1, 5, 2, 6],
                axis: Axis::Down,
                gap: None,
            })
            .is_err()
    );
}

#[test]
fn a_turned_shape_stretched_with_others_grows_the_way_it_now_lies() {
    let mut session = session("features/flow.graffle");
    // #3, 160 by 60 at (60,330), on its side: its own height lies across.
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: vec![3],
            property: "rotation".to_owned(),
            value: diagrand_engine::properties::Value::Number(90.0),
        })
        .unwrap();
    // With the circle #1, stretched twice as wide about the left of a box.
    let from = Rect::new(0.0, 0.0, 400.0, 500.0);
    let to = Rect::new(0.0, 0.0, 800.0, 500.0);
    session
        .apply(&Command::Stretch {
            canvas: 0,
            graphics: vec![1, 3],
            from,
            to,
        })
        .unwrap();
    let turned = bounds(&session, 3);
    assert_eq!((turned.width, turned.height), (160.0, 120.0));
    // Its middle went where the stretch took it.
    let middle = turned.center();
    assert_eq!((middle.x, middle.y), (280.0, 360.0));
    // The upright circle is stretched as it always was.
    assert_eq!(bounds(&session, 1).width, 160.0);
}

#[test]
fn a_canvas_is_given_its_ruler_guides_in_one_step() {
    let mut session = session("features/flow.graffle");
    let report = session
        .apply(&Command::SetGuides {
            canvas: 0,
            vertical: vec![100.0, 250.5],
            horizontal: vec![300.0],
        })
        .unwrap();
    assert_eq!(report.changes.len(), 2);
    let canvas = &session.document().canvases[0];
    assert_eq!(canvas.vertical_guides, [100.0, 250.5]);
    assert_eq!(canvas.horizontal_guides, [300.0]);
    session.undo();
    assert!(session.document().canvases[0].vertical_guides.is_empty());
    // A guide must be at a number.
    assert!(
        session
            .apply(&Command::SetGuides {
                canvas: 0,
                vertical: vec![f64::NAN],
                horizontal: Vec::new(),
            })
            .is_err()
    );
}

#[test]
fn a_turned_shape_moved_keeps_its_size() {
    let mut session = session("features/flow.graffle");
    // #3, 160 by 60, turned 30 degrees: moved, and moved with another, it
    // is as large as it was (it had grown at each move, 3 December 2026).
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: vec![3],
            property: "rotation".to_owned(),
            value: diagrand_engine::properties::Value::Number(30.0),
        })
        .unwrap();
    for graphics in [vec![3], vec![1, 3]] {
        session
            .apply(&Command::Move {
                canvas: 0,
                graphics,
                by: diagrand_model::Vec2::new(17.0, -9.0),
            })
            .unwrap();
        let moved = bounds(&session, 3);
        assert!(
            (moved.width - 160.0).abs() < 1e-9 && (moved.height - 60.0).abs() < 1e-9,
            "{moved:?}"
        );
    }
    // Stretched to twice its width with nothing else, a shape turned 30
    // degrees grows by as much of its own sides as lie across.
    session
        .apply(&Command::Stretch {
            canvas: 0,
            graphics: vec![1, 3],
            from: Rect::new(0.0, 0.0, 400.0, 500.0),
            to: Rect::new(0.0, 0.0, 800.0, 500.0),
        })
        .unwrap();
    let stretched = bounds(&session, 3);
    let (sine, cosine) = 30f64.to_radians().sin_cos();
    let wide = 160.0 * ((2.0 * cosine).powi(2) + sine.powi(2)).sqrt();
    assert!((stretched.width - wide).abs() < 1e-9, "{stretched:?}");
}
