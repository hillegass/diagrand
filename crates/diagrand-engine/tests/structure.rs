//! Lining up, spacing, ordering, grouping and copying. The document is
//! `corpus/features/flow.graffle`; `tests/arrange.rs` says what is on its
//! first canvas.

use diagrand_corpus::repository_document;
use diagrand_engine::save::file_for;
use diagrand_engine::session::{
    Along, Axis, CanvasSetting, ChangeReport, Clip, Command, CommandError, Depth, Session,
};
use diagrand_format::graffle::{GraffleFile, read_graffle_file};
use diagrand_geom::route;
use diagrand_model::{Canvas, Document, Graphic, GraphicKind, Point, Rect, TextFit, Vec2};
use diagrand_text::rtf::plain_text;

fn open() -> (Session, GraffleFile) {
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    let loaded = Document::from_plist(&file.data).unwrap();
    (Session::new(loaded.document), file)
}

fn canvas(session: &Session) -> &Canvas {
    &session.document().canvases[0]
}

fn bounds(session: &Session, id: i64) -> Rect {
    canvas(session).find(id).unwrap().bounds().unwrap()
}

/// The IDs on the layer called "Flow", back to front.
fn stacked(session: &Session) -> Vec<i64> {
    let layer = canvas(session)
        .layers
        .iter()
        .find(|layer| layer.name == "Flow")
        .unwrap();
    layer.graphics.iter().map(|graphic| graphic.id).collect()
}

fn said(report: &ChangeReport) -> Vec<(i64, &'static str)> {
    report
        .changes
        .iter()
        .map(|change| (change.graphic.unwrap(), change.property))
        .collect()
}

fn add(session: &mut Session, bounds: Rect) -> i64 {
    let report = session
        .apply(&Command::AddShape {
            canvas: 0,
            shape: "Rectangle".to_owned(),
            bounds,
            name: None,
            text: None,
        })
        .unwrap();
    report.changes[0].graphic.unwrap()
}

/// Written and read again, the document has no faults; returns it.
fn reread(file: &GraffleFile, session: &Session) -> Document {
    let written = file_for(file, session.document());
    let loaded = Document::from_plist(&written.data).unwrap();
    assert!(loaded.issues.is_empty(), "{:?}", loaded.issues);
    loaded.document
}

#[test]
fn a_group_is_turned_over_as_a_whole() {
    let (mut session, file) = open();
    // One above the other, the lower one smaller and turned.
    let high = add(&mut session, Rect::new(600.0, 100.0, 100.0, 40.0));
    let low = add(&mut session, Rect::new(620.0, 200.0, 60.0, 60.0));
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: vec![low],
            property: "rotation".into(),
            value: diagrand_engine::properties::Value::Number(30.0),
        })
        .unwrap();
    let report = session
        .apply(&Command::Group {
            canvas: 0,
            graphics: vec![high, low],
            name: None,
        })
        .unwrap();
    let group = report
        .changes
        .iter()
        .find_map(|change| change.graphic.filter(|id| ![high, low].contains(id)))
        .unwrap();
    let flip = |across| Command::Flip {
        canvas: 0,
        graphics: vec![group],
        across,
    };
    let turned = |session: &Session, id| {
        let graphic = canvas(session).find(id).unwrap();
        (
            graphic.flipped_horizontally,
            graphic.flipped_vertically,
            graphic.rotation,
        )
    };
    // Top to bottom about the group's middle: the one that was lower is
    // now higher (the owner, looking at OmniGraffle, 4 December 2026),
    // each turned over, the turned one turned the other way. The low one,
    // turned, reaches above 200 and below 260; the group is what it covers.
    let before = (bounds(&session, high), bounds(&session, low));
    session.apply(&flip(false)).unwrap();
    let (now_high, now_low) = (bounds(&session, high), bounds(&session, low));
    assert!(now_low.y < now_high.y, "{now_low:?} {now_high:?}");
    assert_eq!((now_high.width, now_high.height), (100.0, 40.0));
    assert_eq!(now_high.x, before.0.x);
    assert_eq!(now_low.x, before.1.x);
    // Mirrored: the gap between them is the same.
    let gap = |a: Rect, b: Rect| (b.center().y - a.center().y).abs();
    assert!((gap(now_high, now_low) - gap(before.0, before.1)).abs() < 1e-9);
    assert_eq!(turned(&session, high), (false, true, 0.0));
    assert_eq!(turned(&session, low), (false, true, 330.0));

    // Left to right, and then each way again, it is as it was.
    session.apply(&flip(true)).unwrap();
    assert_eq!(turned(&session, high), (true, true, 0.0));
    session.apply(&flip(true)).unwrap();
    session.apply(&flip(false)).unwrap();
    assert_eq!((bounds(&session, high), bounds(&session, low)), before);
    assert_eq!(turned(&session, low), (false, false, 30.0));
    reread(&file, &session);

    // A shape alone is turned over where it is; a label is not.
    session.apply(&flip(true)).unwrap();
    let report = session
        .apply(&Command::Flip {
            canvas: 0,
            graphics: vec![1],
            across: false,
        })
        .unwrap();
    assert_eq!(bounds(&session, 1), Rect::new(100.0, 40.0, 80.0, 80.0));
    assert!(canvas(&session).find(1).unwrap().flipped_vertically);
    assert!(said(&report).contains(&(1, "flip")));
    assert!(
        session
            .apply(&Command::Flip {
                canvas: 0,
                graphics: vec![9],
                across: true,
            })
            .is_err()
    );
}

#[test]
fn choosing_a_layer_is_no_step_to_undo() {
    let (mut session, _) = open();
    let layers = canvas(&session).layers.len();
    assert!(layers > 1);
    let other = (canvas(&session).active_layer + 1) % layers;
    assert!(session.choose_layer(0, other).unwrap());
    assert!(!session.can_undo());
    assert_eq!(canvas(&session).active_layer, other);
    assert!(!session.choose_layer(0, other).unwrap(), "chosen already");
    assert!(session.choose_layer(0, layers).is_err());
    // A change, and then another layer chosen: undo takes the change back
    // and keeps the choice, and so does redo.
    let moved = Command::Move {
        canvas: 0,
        graphics: vec![1],
        by: Vec2::new(10.0, 0.0),
    };
    session.apply(&moved).unwrap();
    let back = (other + 1) % layers;
    session.choose_layer(0, back).unwrap();
    assert!(session.undo());
    assert_eq!(canvas(&session).active_layer, back);
    assert_eq!(bounds(&session, 1).x, 100.0);
    assert!(session.redo());
    assert_eq!(canvas(&session).active_layer, back);
    assert_eq!(bounds(&session, 1).x, 110.0);
}

#[test]
fn objects_line_up_with_the_canvas() {
    let (mut session, _) = open();
    let to = |graphics: &[i64], along| Command::AlignToCanvas {
        canvas: 0,
        graphics: graphics.to_vec(),
        along,
    };
    // A canvas of a set size.
    session
        .apply(&Command::SetCanvas {
            canvas: 0,
            to: CanvasSetting::Width(800.0),
        })
        .unwrap();
    session
        .apply(&Command::SetCanvas {
            canvas: 0,
            to: CanvasSetting::Height(600.0),
        })
        .unwrap();
    session.apply(&to(&[1, 2], Along::Left)).unwrap();
    assert_eq!((bounds(&session, 1).x, bounds(&session, 2).x), (0.0, 0.0));
    session.apply(&to(&[1, 2], Along::Center)).unwrap();
    assert_eq!(bounds(&session, 1).center().x, 400.0);
    assert_eq!(bounds(&session, 2).center().x, 400.0);
    session.apply(&to(&[3], Along::Bottom)).unwrap();
    assert_eq!(bounds(&session, 3).max_y(), 600.0);
    // A canvas with no edges has nothing to line up with.
    session
        .apply(&Command::SetCanvas {
            canvas: 0,
            to: CanvasSetting::Sizing(diagrand_model::CanvasSizing::Infinite),
        })
        .unwrap();
    assert!(session.apply(&to(&[1], Along::Top)).is_err());
}

#[test]
fn objects_are_put_on_the_grid() {
    let (mut session, file) = open();
    let to_grid = |graphics: &[i64]| Command::AlignToGrid {
        canvas: 0,
        graphics: graphics.to_vec(),
    };
    // Without a spacing there is no grid to put things on.
    let mut bare = Document::clone(session.document());
    std::sync::Arc::make_mut(&mut bare.canvases[0]).grid.spacing = None;
    assert!(matches!(
        Session::new(bare).apply(&to_grid(&[1])),
        Err(CommandError::BadValue(_))
    ));
    session
        .apply(&Command::SetCanvas {
            canvas: 0,
            to: CanvasSetting::GridSpacing(25.0),
        })
        .unwrap();
    session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![1, 12],
            by: Vec2::new(7.0, -11.0),
        })
        .unwrap();
    let report = session.apply(&to_grid(&[1, 12, 6])).unwrap();
    for id in [1, 12] {
        let at = bounds(&session, id);
        assert_eq!((at.x % 25.0, at.y % 25.0), (0.0, 0.0), "#{id} at {at:?}");
    }
    // The line named is left, and follows what it is attached to.
    assert!(!said(&report).contains(&(6, "position")));
    reread(&file, &session);
}

#[test]
fn objects_line_up_with_the_first_which_stays() {
    let (mut session, _) = open();
    // #1 is at x 100..180, #3 at 60..220, #4 (in a group) at 300..460.
    let align = |graphics: &[i64], along| Command::Align {
        canvas: 0,
        graphics: graphics.to_vec(),
        along,
    };
    let report = session.apply(&align(&[1, 3, 12], Along::Left)).unwrap();
    assert_eq!(bounds(&session, 1).x, 100.0);
    assert_eq!(bounds(&session, 3).x, 100.0);
    assert_eq!(bounds(&session, 12).x, 100.0);
    // What is in the group went with it, and the lines to what moved
    // followed with their labels.
    assert_eq!(bounds(&session, 4).x, 100.0);
    let told = said(&report);
    assert_eq!(&told[..2], [(3, "position"), (12, "position")]);
    assert!(told.contains(&(6, "route")) && told.contains(&(7, "route")));
    assert!(told.contains(&(9, "label")));
    assert!(!told.iter().any(|(id, _)| *id == 1));

    // Each way of lining up.
    let (mut session, _) = open();
    let first = bounds(&session, 1);
    for (along, expected) in [
        (Along::Right, Rect::new(20.0, 330.0, 160.0, 60.0)),
        (Along::Center, Rect::new(60.0, 330.0, 160.0, 60.0)),
        (Along::Top, Rect::new(60.0, 40.0, 160.0, 60.0)),
        (Along::Middle, Rect::new(60.0, 50.0, 160.0, 60.0)),
        (Along::Bottom, Rect::new(60.0, 60.0, 160.0, 60.0)),
    ] {
        session.apply(&align(&[1, 3], along)).unwrap();
        assert_eq!(bounds(&session, 3), expected, "{along:?}");
        assert_eq!(bounds(&session, 1), first);
    }
    // Already lined up, nothing changes and there is nothing to undo.
    let report = session.apply(&align(&[1, 3], Along::Bottom)).unwrap();
    assert!(report.changes.is_empty());

    // One object has nothing to line up with, and a label goes where its
    // line goes.
    let (mut session, _) = open();
    let error = session.apply(&align(&[1], Along::Left)).unwrap_err();
    assert!(matches!(error, CommandError::BadValue(_)), "{error:?}");
    let error = session.apply(&align(&[1, 9], Along::Left)).unwrap_err();
    assert!(matches!(error, CommandError::IsLabel { graphic: 9, .. }));
}

#[test]
fn objects_are_spaced_evenly_or_by_a_gap() {
    let (mut session, _) = open();
    // Three shapes in a ragged row, named out of order.
    let a = add(&mut session, Rect::new(300.0, 400.0, 40.0, 30.0));
    let b = add(&mut session, Rect::new(350.0, 420.0, 60.0, 30.0));
    let c = add(&mut session, Rect::new(500.0, 410.0, 100.0, 30.0));
    let report = session
        .apply(&Command::Distribute {
            canvas: 0,
            graphics: vec![c, a, b],
            axis: Axis::Across,
            gap: None,
        })
        .unwrap();
    // The ends stay; the middle one has 50 either side: 340 to 500 less 60.
    assert_eq!(said(&report), [(b, "position")]);
    assert_eq!(bounds(&session, a).x, 300.0);
    assert_eq!(bounds(&session, b), Rect::new(390.0, 420.0, 60.0, 30.0));
    assert_eq!(bounds(&session, c).x, 500.0);

    // By a gap, the first stays and the others follow it.
    session
        .apply(&Command::Distribute {
            canvas: 0,
            graphics: vec![a, b, c],
            axis: Axis::Across,
            gap: Some(10.0),
        })
        .unwrap();
    assert_eq!(bounds(&session, a).x, 300.0);
    assert_eq!(bounds(&session, b).x, 350.0);
    assert_eq!(bounds(&session, c).x, 420.0);

    // Down the page, with the shapes of the diagram: lines follow.
    let report = session
        .apply(&Command::Distribute {
            canvas: 0,
            graphics: vec![1, 2, 3],
            axis: Axis::Down,
            gap: Some(20.0),
        })
        .unwrap();
    assert_eq!(bounds(&session, 1).y, 40.0);
    assert_eq!(bounds(&session, 2).y, 140.0);
    assert_eq!(bounds(&session, 3).y, 240.0);
    assert!(said(&report).contains(&(5, "route")));

    // Two objects cannot be spaced evenly: there is nothing between them.
    let error = session
        .apply(&Command::Distribute {
            canvas: 0,
            graphics: vec![1, 2],
            axis: Axis::Down,
            gap: None,
        })
        .unwrap_err();
    assert!(matches!(error, CommandError::BadValue(_)));
}

#[test]
fn objects_are_sent_forward_and_back_and_labels_go_with_their_lines() {
    let (mut session, _) = open();
    assert_eq!(stacked(&session), [1, 2, 3, 12, 7, 6, 5, 10, 9]);
    let order = |graphics: &[i64], to| Command::Order {
        canvas: 0,
        graphics: graphics.to_vec(),
        to,
    };
    let report = session.apply(&order(&[2], Depth::Front)).unwrap();
    assert_eq!(stacked(&session), [1, 3, 12, 7, 6, 5, 10, 9, 2]);
    assert_eq!(said(&report), [(2, "order")]);
    assert_eq!(report.changes[0].before.as_deref(), Some("2 of 9"));
    assert_eq!(report.changes[0].after.as_deref(), Some("9 of 9"));

    // A line takes its label with it.
    session.apply(&order(&[7], Depth::Back)).unwrap();
    assert_eq!(stacked(&session), [7, 10, 1, 3, 12, 6, 5, 9, 2]);
    session.apply(&order(&[7], Depth::Forward)).unwrap();
    assert_eq!(stacked(&session), [1, 7, 10, 3, 12, 6, 5, 9, 2]);
    session.apply(&order(&[3, 12], Depth::Backward)).unwrap();
    assert_eq!(stacked(&session), [1, 7, 3, 12, 10, 6, 5, 9, 2]);

    // At the front already, there is nothing to do.
    let report = session.apply(&order(&[2], Depth::Front)).unwrap();
    assert!(report.changes.is_empty());
    // Inside a group, order is among the members.
    let report = session.apply(&order(&[13], Depth::Back)).unwrap();
    assert_eq!(report.changes[0].after.as_deref(), Some("1 of 2"));
    let group = canvas(&session).find(12).unwrap();
    let members: Vec<i64> = group.members().iter().map(|member| member.id).collect();
    assert_eq!(members, [13, 4]);
    // A label is not ordered by itself.
    let error = session.apply(&order(&[9], Depth::Front)).unwrap_err();
    assert!(matches!(error, CommandError::IsLabel { .. }));
}

#[test]
fn a_group_is_made_and_taken_apart() {
    let (mut session, file) = open();
    let original = session.document().clone();
    let report = session
        .apply(&Command::Group {
            canvas: 0,
            graphics: vec![1, 2, 5],
            name: Some("top".to_owned()),
        })
        .unwrap();
    // The next ID after 13, where the frontmost of them (the line) was.
    assert_eq!(said(&report), [(14, "created")]);
    assert_eq!(stacked(&session), [3, 12, 7, 6, 14, 10, 9]);
    let group = canvas(&session).find(14).unwrap();
    assert!(matches!(group.kind, GraphicKind::Group(_)));
    assert_eq!(group.name.as_deref(), Some("top"));
    let members: Vec<i64> = group.members().iter().map(|member| member.id).collect();
    assert_eq!(members, [1, 2, 5]);
    assert_eq!(group.bounds(), Some(Rect::new(80.0, 40.0, 120.0, 220.0)));
    // Nothing moved: the lines to its members run as they did.
    let before = route(original.canvases[0].find(6).unwrap(), &original.canvases[0]).unwrap();
    let after = route(canvas(&session).find(6).unwrap(), canvas(&session)).unwrap();
    assert_eq!(before.path, after.path);

    // It moves as one, and survives a save.
    session
        .apply(&Command::Move {
            canvas: 0,
            graphics: vec![14],
            by: Vec2::new(30.0, 0.0),
        })
        .unwrap();
    assert_eq!(bounds(&session, 1).x, 130.0);
    let again = reread(&file, &session);
    let read = again.canvases[0].find(14).unwrap();
    assert_eq!(read.members().len(), 3);
    assert_eq!(read.name.as_deref(), Some("top"));
    // As written, the group says which layer it is on and its members do
    // not, though each did when it stood alone: OmniGraffle writes it so.
    let written = file_for(&file, session.document());
    let sheets = written.data.as_dictionary().unwrap()["Sheets"]
        .as_array()
        .unwrap();
    let list = sheets[0].as_dictionary().unwrap()["GraphicsList"]
        .as_array()
        .unwrap();
    let group = list
        .iter()
        .filter_map(|graphic| graphic.as_dictionary())
        .find(|graphic| graphic["ID"].as_signed_integer() == Some(14))
        .unwrap();
    assert!(group.contains_key("Layer"));
    let members = group["Graphics"].as_array().unwrap();
    assert_eq!(members.len(), 3);
    for member in members {
        assert!(!member.as_dictionary().unwrap().contains_key("Layer"));
    }
    session.undo();

    // A line's labels go in with it.
    session
        .apply(&Command::Group {
            canvas: 0,
            graphics: vec![3, 6],
            name: None,
        })
        .unwrap();
    let with_label = canvas(&session).find(15).unwrap();
    let members: Vec<i64> = with_label.members().iter().map(|m| m.id).collect();
    assert_eq!(members, [3, 6, 9]);

    // Taken apart, a group leaves its members where it was.
    let report = session
        .apply(&Command::Ungroup {
            canvas: 0,
            graphics: vec![14],
        })
        .unwrap();
    assert_eq!(said(&report), [(14, "removed")]);
    assert_eq!(stacked(&session), [12, 7, 1, 2, 5, 10, 15]);
    assert!(canvas(&session).find(14).is_none());
    reread(&file, &session);
}

#[test]
fn grouping_and_ungrouping_refuse_what_makes_no_sense() {
    let (mut session, _) = open();
    let group = |graphics: &[i64]| Command::Group {
        canvas: 0,
        graphics: graphics.to_vec(),
        name: None,
    };
    let refused = |session: &mut Session, command: &Command, word: &str| {
        let before = session.document().clone();
        match session.apply(command).unwrap_err() {
            CommandError::BadValue(why) => assert!(why.contains(word), "{why}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(*session.document(), before);
    };
    refused(&mut session, &group(&[1]), "at least two");
    // #4 is inside the group #12; #11 is on another layer.
    refused(&mut session, &group(&[1, 4]), "inside the group #12");
    refused(&mut session, &group(&[1, 11]), "different layers");
    let ungroup = |graphics: &[i64]| Command::Ungroup {
        canvas: 0,
        graphics: graphics.to_vec(),
    };
    refused(&mut session, &ungroup(&[1]), "not a group");
    // A line attached to the group itself would be left hanging.
    session
        .apply(&Command::Connect {
            canvas: 0,
            tail: 1,
            head: 12,
            label: None,
            tail_magnet: None,
            head_magnet: None,
        })
        .unwrap();
    refused(&mut session, &ungroup(&[12]), "attached to the group #12");
}

#[test]
fn copies_have_new_numbers_and_join_each_other() {
    let (mut session, file) = open();
    // #2 and #3, the line between them and so its label.
    let report = session
        .apply(&Command::Duplicate {
            canvas: 0,
            graphics: vec![2, 3, 6],
            by: Vec2::new(300.0, 100.0),
        })
        .unwrap();
    assert_eq!(
        said(&report),
        [
            (14, "created"),
            (15, "created"),
            (16, "created"),
            (17, "created")
        ]
    );
    assert_eq!(
        stacked(&session),
        [1, 2, 3, 12, 7, 6, 5, 10, 9, 14, 15, 16, 17]
    );
    assert_eq!(bounds(&session, 14), Rect::new(380.0, 280.0, 120.0, 80.0));
    assert_eq!(bounds(&session, 15), Rect::new(360.0, 430.0, 160.0, 60.0));
    // The originals are as they were, names and all; the copies have none.
    assert_eq!(bounds(&session, 2), Rect::new(80.0, 180.0, 120.0, 80.0));
    assert_eq!(
        canvas(&session).find(2).unwrap().name.as_deref(),
        Some("check")
    );
    assert_eq!(canvas(&session).find(14).unwrap().name, None);
    // The copied line joins the copies, and its label is on it.
    let line = canvas(&session).find(16).unwrap().as_line().unwrap();
    assert_eq!(line.tail.as_ref().unwrap().target, 14);
    assert_eq!(line.head.as_ref().unwrap().target, 15);
    let label = canvas(&session).find(17).unwrap();
    let attachment = label.as_shape().unwrap().label_of.as_ref().unwrap();
    assert_eq!(attachment.line, 16);
    let routed = route(canvas(&session).find(16).unwrap(), canvas(&session)).unwrap();
    let carried = routed
        .label_center(attachment.position, attachment.offset)
        .unwrap();
    assert!((label.bounds().unwrap().center() - carried).hypot() < 0.01);
    // The other line from #2 was not copied, and still leaves #2 alone.
    let other = canvas(&session).find(7).unwrap().as_line().unwrap();
    assert_eq!(other.tail.as_ref().unwrap().target, 2);

    let again = reread(&file, &session);
    assert_eq!(
        again.canvases[0]
            .find(16)
            .unwrap()
            .as_line()
            .unwrap()
            .points
            .len(),
        2
    );

    // A line copied alone stays attached where its original is; a group is
    // copied with what is in it.
    let (mut session, file) = open();
    session
        .apply(&Command::Duplicate {
            canvas: 0,
            graphics: vec![5, 12],
            by: Vec2::new(0.0, 100.0),
        })
        .unwrap();
    let copy = canvas(&session).find(14).unwrap().as_line().unwrap();
    assert_eq!(copy.tail.as_ref().unwrap().target, 1);
    assert_eq!(copy.head.as_ref().unwrap().target, 2);
    let group = canvas(&session).find(15).unwrap();
    let members: Vec<i64> = group.members().iter().map(|member| member.id).collect();
    assert_eq!(members, [16, 17]);
    assert_eq!(bounds(&session, 16), Rect::new(300.0, 290.0, 160.0, 60.0));
    assert_eq!(group.name, None);
    reread(&file, &session);
    assert!(session.undo());
    assert!(canvas(&session).find(14).is_none());
}

#[test]
fn text_and_lines_that_stand_alone_are_made() {
    let (mut session, file) = open();
    let report = session
        .apply(&Command::AddText {
            canvas: 0,
            at: Point::new(400.0, 400.0),
            size: Some((90.0, 30.0)),
            text: "A note".to_owned(),
            name: Some("aside".to_owned()),
        })
        .unwrap();
    assert_eq!(said(&report), [(14, "created")]);
    let text: &Graphic = canvas(&session).find(14).unwrap();
    let shape = text.as_shape().unwrap();
    assert_eq!(shape.bounds, Rect::new(400.0, 400.0, 90.0, 30.0));
    assert_eq!(plain_text(shape.text.rtf.as_deref().unwrap()), "A note");
    assert!(!text.style.fill.draws && !text.style.stroke.draws && !text.style.shadow.draws);
    assert_eq!(
        (&shape.text_fit, shape.wraps),
        (&TextFit::ResizeBoth, false)
    );
    // With no size given, one is estimated, the same on every machine.
    session
        .apply(&Command::AddText {
            canvas: 0,
            at: Point::new(400.0, 450.0),
            size: None,
            text: "A note".to_owned(),
            name: None,
        })
        .unwrap();
    assert_eq!(bounds(&session, 15), Rect::new(400.0, 450.0, 63.0, 30.0));

    let report = session
        .apply(&Command::AddLine {
            canvas: 0,
            points: vec![
                Point::new(300.0, 500.0),
                Point::new(400.0, 540.0),
                Point::new(500.0, 500.0),
            ],
            name: None,
        })
        .unwrap();
    assert_eq!(said(&report), [(16, "created")]);
    let line = canvas(&session).find(16).unwrap();
    let inner = line.as_line().unwrap();
    assert_eq!(inner.points.len(), 3);
    assert!(inner.tail.is_none() && inner.head.is_none());
    assert_eq!(line.style.stroke.head_arrow, None);
    assert!(route(line, canvas(&session)).is_some());

    let again = reread(&file, &session);
    let read = again.canvases[0].find(14).unwrap();
    assert_eq!(read.as_shape().unwrap().text_fit, TextFit::ResizeBoth);
    assert!(!read.style.fill.draws);
    assert_eq!(
        again.canvases[0]
            .find(16)
            .unwrap()
            .as_line()
            .unwrap()
            .points
            .len(),
        3
    );

    // What makes no sense is refused.
    for command in [
        Command::AddText {
            canvas: 0,
            at: Point::new(0.0, 0.0),
            size: None,
            text: "  ".to_owned(),
            name: None,
        },
        Command::AddLine {
            canvas: 0,
            points: vec![Point::new(1.0, 1.0)],
            name: None,
        },
        Command::AddLine {
            canvas: 0,
            points: vec![Point::new(1.0, 1.0), Point::new(1.0, 1.0)],
            name: None,
        },
    ] {
        let error = session.apply(&command).unwrap_err();
        assert!(matches!(error, CommandError::BadValue(_)), "{error:?}");
    }
}

#[test]
fn a_point_of_a_line_is_moved_and_an_attached_end_is_not() {
    let (mut session, file) = open();
    let line = session
        .apply(&Command::AddLine {
            canvas: 0,
            points: vec![
                Point::new(300.0, 500.0),
                Point::new(400.0, 540.0),
                Point::new(500.0, 500.0),
            ],
            name: None,
        })
        .unwrap()
        .changes[0]
        .graphic
        .unwrap();
    let point = |line: i64, point: usize, x: f64, y: f64| Command::MoveLinePoint {
        canvas: 0,
        line,
        point,
        to: Point::new(x, y),
    };
    // Its middle, and then an end.
    let report = session.apply(&point(line, 1, 400.0, 460.0)).unwrap();
    assert_eq!(said(&report), [(line, "point")]);
    assert_eq!(report.changes[0].before.as_deref(), Some("(400,540)"));
    assert_eq!(report.changes[0].after.as_deref(), Some("(400,460)"));
    session.apply(&point(line, 2, 520.0, 480.0)).unwrap();
    let points = &canvas(&session)
        .find(line)
        .unwrap()
        .as_line()
        .unwrap()
        .points;
    assert_eq!(
        points[..],
        [
            Point::new(300.0, 500.0),
            Point::new(400.0, 460.0),
            Point::new(520.0, 480.0)
        ]
    );
    // The route it is written with is the new one.
    let again = reread(&file, &session);
    let read = again.canvases[0].find(line).unwrap().as_line().unwrap();
    assert_eq!(read.points[1], Point::new(400.0, 460.0));
    assert!(read.stored_path.is_some());
    // To where it already is changes nothing.
    assert!(
        session
            .apply(&point(line, 2, 520.0, 480.0))
            .unwrap()
            .changes
            .is_empty()
    );

    // #5 is attached at both ends: neither can be dragged off. A point
    // that is not there, and a shape, are refused too.
    for command in [
        point(5, 0, 1.0, 1.0),
        point(5, 1, 1.0, 1.0),
        point(line, 7, 1.0, 1.0),
        point(1, 0, 1.0, 1.0),
    ] {
        let error = session.apply(&command).unwrap_err();
        assert!(matches!(error, CommandError::BadValue(_)), "{error:?}");
    }
    assert!(session.undo() && session.undo());
    let points = &canvas(&session)
        .find(line)
        .unwrap()
        .as_line()
        .unwrap()
        .points;
    assert_eq!(points[1], Point::new(400.0, 540.0));
}

#[test]
fn text_that_did_not_wrap_wraps_once_it_is_resized_by_hand() {
    let (mut session, file) = open();
    let text = session
        .apply(&Command::AddText {
            canvas: 0,
            at: Point::new(400.0, 400.0),
            size: Some((150.0, 30.0)),
            text: "Made from nothing".to_owned(),
            name: None,
        })
        .unwrap()
        .changes[0]
        .graphic
        .unwrap();
    let shape = |session: &Session| {
        canvas(session)
            .find(text)
            .unwrap()
            .as_shape()
            .unwrap()
            .clone()
    };
    assert_eq!(
        (shape(&session).wraps, shape(&session).text_fit),
        (false, TextFit::ResizeBoth)
    );
    // Made taller only, it is as it was: its width is still its words'.
    session
        .apply(&Command::ResizeByHand {
            canvas: 0,
            graphic: text,
            bounds: Rect::new(400.0, 400.0, 150.0, 60.0),
        })
        .unwrap();
    assert!(!shape(&session).wraps);
    // Made narrower, it wraps, and one undo takes back both the size and
    // the wrapping.
    session
        .apply(&Command::ResizeByHand {
            canvas: 0,
            graphic: text,
            bounds: Rect::new(400.0, 400.0, 70.0, 60.0),
        })
        .unwrap();
    let narrowed = shape(&session);
    assert_eq!(
        (narrowed.wraps, narrowed.text_fit),
        (true, TextFit::ResizeVertically)
    );
    assert_eq!(narrowed.bounds.width, 70.0);
    let again = reread(&file, &session);
    assert!(
        again.canvases[0]
            .find(text)
            .unwrap()
            .as_shape()
            .unwrap()
            .wraps
    );
    assert!(session.undo());
    assert_eq!(
        (shape(&session).wraps, shape(&session).bounds.width),
        (false, 150.0)
    );

    // A shape that wraps already is only resized.
    let before = canvas(&session)
        .find(3)
        .unwrap()
        .as_shape()
        .unwrap()
        .text_fit
        .clone();
    session
        .apply(&Command::ResizeByHand {
            canvas: 0,
            graphic: 3,
            bounds: Rect::new(60.0, 330.0, 90.0, 60.0),
        })
        .unwrap();
    let after = canvas(&session).find(3).unwrap().as_shape().unwrap();
    assert_eq!((after.wraps, &after.text_fit), (true, &before));

    // And a shape told not to wrap stays so, however it is resized (the
    // owner found it wrapping again, 4 December 2026).
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: vec![3],
            property: "text.wrap".into(),
            value: diagrand_engine::properties::Value::Flag(false),
        })
        .unwrap();
    session
        .apply(&Command::ResizeByHand {
            canvas: 0,
            graphic: 3,
            bounds: Rect::new(60.0, 330.0, 200.0, 60.0),
        })
        .unwrap();
    let after = canvas(&session).find(3).unwrap().as_shape().unwrap();
    assert_eq!((after.wraps, after.bounds.width), (false, 200.0));
}

#[test]
fn a_line_is_given_a_point_to_pass_through() {
    let (mut session, file) = open();
    let add = |line: i64, x: f64, y: f64| Command::AddLinePoint {
        canvas: 0,
        line,
        at: Point::new(x, y),
    };
    let points = |session: &Session, line: i64| {
        canvas(session)
            .find(line)
            .unwrap()
            .as_line()
            .unwrap()
            .points
            .clone()
    };
    // #7 is orthogonal, from the diamond #2 to #4 in the group, which is
    // level with it: a straight run. A point on it changes nothing that
    // is seen, and can then be dragged to make the line go round.
    let before = route(canvas(&session).find(7).unwrap(), canvas(&session)).unwrap();
    let report = session.apply(&add(7, 250.0, 220.0)).unwrap();
    assert_eq!(said(&report)[0], (7, "points"));
    assert_eq!(points(&session, 7).len(), 3);
    assert_eq!(points(&session, 7)[1], Point::new(250.0, 220.0));
    let after = route(canvas(&session).find(7).unwrap(), canvas(&session)).unwrap();
    assert_eq!(before.path, after.path);
    session
        .apply(&Command::MoveLinePoint {
            canvas: 0,
            line: 7,
            point: 1,
            to: Point::new(250.0, 150.0),
        })
        .unwrap();
    // Out of the diamond level, up to the point, on level and down into
    // the rectangle: each stretch level first, then upright.
    let bent = route(canvas(&session).find(7).unwrap(), canvas(&session)).unwrap();
    let corners: Vec<Point> = bent
        .logical
        .elements()
        .iter()
        .filter_map(|element| match *element {
            kurbo::PathEl::MoveTo(point) | kurbo::PathEl::LineTo(point) => Some(point),
            _ => None,
        })
        .collect();
    assert_eq!(corners[1], Point::new(250.0, 220.0));
    assert_eq!(corners[2], Point::new(250.0, 150.0));
    assert!(corners.len() >= 5, "{corners:?}");
    // Its label is still on it, and it is written with its route.
    let again = reread(&file, &session);
    let read = again.canvases[0].find(7).unwrap().as_line().unwrap();
    assert_eq!(read.points.len(), 3);
    assert!(read.stored_path.is_some());

    // A second point goes between the two it lies most nearly between.
    session.apply(&add(7, 280.0, 150.0)).unwrap();
    let now = points(&session, 7);
    assert_eq!(now[1], Point::new(250.0, 150.0));
    assert_eq!(now[2], Point::new(280.0, 150.0));
    // Where there is a point already, and on what is not a line, no.
    for command in [add(7, 280.0, 150.0), add(1, 5.0, 5.0)] {
        let error = session.apply(&command).unwrap_err();
        assert!(matches!(error, CommandError::BadValue(_)), "{error:?}");
    }
}

#[test]
fn what_is_copied_can_be_pasted_here_or_in_another_document() {
    let (mut session, _) = open();
    let before = session.document().canvases[0].graphics().count();
    // The circle #1, the diamond #2 and the line #5 between them; and the
    // line #6 from the diamond to #3, which is not coming, with its label.
    let clip = session.copy(0, &[1, 2, 5, 6]).unwrap();
    assert_eq!(clip.len(), 4);
    assert_eq!(
        session.document().canvases[0].graphics().count(),
        before,
        "copying changes nothing"
    );
    assert!(!session.can_undo());
    // A label by itself is nothing to copy, and nor is what is not there.
    assert!(session.copy(0, &[9]).unwrap().is_empty());
    assert!(session.copy(0, &[99]).is_err() && session.copy(7, &[1]).is_err());

    let paste = |clip: &std::sync::Arc<Clip>, by: Vec2| Command::Paste {
        canvas: 0,
        clip: clip.clone(),
        by,
    };
    let report = session.apply(&paste(&clip, Vec2::new(300.0, 0.0))).unwrap();
    let made: Vec<i64> = report
        .changes
        .iter()
        .filter(|change| change.property == "created")
        .filter_map(|change| change.graphic)
        .collect();
    // Four graphics and the label of #6: five in all, with new IDs.
    assert_eq!(made.len(), 5);
    let canvas = &session.document().canvases[0];
    let find = |id: i64| canvas.find(id).unwrap();
    let shapes: Vec<i64> = made
        .iter()
        .copied()
        .filter(|id| {
            find(*id)
                .as_shape()
                .is_some_and(|shape| shape.label_of.is_none())
        })
        .collect();
    let lines: Vec<i64> = made
        .iter()
        .copied()
        .filter(|id| find(*id).as_line().is_some())
        .collect();
    assert_eq!((shapes.len(), lines.len()), (2, 2));
    // The copies are where the originals are, moved; and have no names.
    let circle = find(shapes[0]);
    assert_eq!(circle.bounds().unwrap(), Rect::new(400.0, 40.0, 80.0, 80.0));
    assert!(circle.name.is_none());
    // The line between the two copies joins the copies, not the originals.
    let between = find(lines[1]).as_line().unwrap();
    assert_eq!(between.tail.as_ref().map(|end| end.target), Some(shapes[0]));
    assert_eq!(between.head.as_ref().map(|end| end.target), Some(shapes[1]));
    // The other line's head was on #3, which did not come: it is let go
    // where it met #3 (the outside of its stroke, two points wide, a
    // point above its box at y = 330), moved with the rest. Its label
    // came with it.
    let loose = find(lines[0]).as_line().unwrap();
    assert_eq!(loose.tail.as_ref().map(|end| end.target), Some(shapes[1]));
    assert!(loose.head.is_none());
    assert_eq!(loose.points.last(), Some(&Point::new(440.0, 329.0)));
    let label = made
        .iter()
        .copied()
        .find(|id| {
            find(*id)
                .as_shape()
                .is_some_and(|shape| shape.label_of.is_some())
        })
        .unwrap();
    let on = find(label).as_shape().unwrap().label_of.as_ref().unwrap();
    assert_eq!(on.line, lines[0]);
    // One step: undone, none of it is there.
    assert!(session.undo());
    assert_eq!(session.document().canvases[0].graphics().count(), before);

    // Into another canvas, and into another document altogether.
    let mut other = Session::new(Document::new());
    let report = other
        .apply(&Command::Paste {
            canvas: 0,
            clip: clip.clone(),
            by: Vec2::ZERO,
        })
        .unwrap();
    assert_eq!(report.changes.len(), 5);
    let pasted = &other.document().canvases[0];
    assert_eq!(pasted.graphics().count(), 5);
    assert!(pasted.find(1).is_some(), "numbered from the start there");
    // What is pasted can be found by a check to be whole.
    assert!(
        diagrand_engine::check::check(pasted, None)
            .iter()
            .all(|found| { found.check != "dangling" && found.check != "duplicate-id" })
    );
}
