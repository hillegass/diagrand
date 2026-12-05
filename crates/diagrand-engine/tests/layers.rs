//! Layers and canvases by command. The document is
//! `corpus/features/flow.graffle`: its first canvas has the layer "Notes"
//! in front (layer 0 here, 1 to the command line) with the note #11 on it,
//! and "Flow" behind with everything else; "Notes" is the active one. Its
//! second canvas has one layer, which is locked.

use diagrand_corpus::repository_document;
use diagrand_engine::save::file_for;
use diagrand_engine::session::{Command, LayerSetting, Session};
use diagrand_format::graffle::read_graffle_file;
use diagrand_model::{Canvas, Document, Rect};

fn session() -> Session {
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    Session::new(Document::from_plist(&file.data).unwrap().document)
}

fn canvas(session: &Session) -> &Canvas {
    &session.document().canvases[0]
}

fn names(session: &Session) -> Vec<&str> {
    canvas(session)
        .layers
        .iter()
        .map(|layer| layer.name.as_str())
        .collect()
}

fn on_layer(session: &Session, layer: usize) -> Vec<i64> {
    canvas(session).layers[layer]
        .graphics
        .iter()
        .map(|graphic| graphic.id)
        .collect()
}

#[test]
fn a_layer_is_added_named_shown_locked_and_moved() {
    let mut session = session();
    assert_eq!(names(&session), ["Notes", "Flow"]);
    assert_eq!(canvas(&session).active_layer, 0);

    // A new layer goes in front, is given a name no other has, and is the
    // one new graphics are put on.
    let report = session
        .apply(&Command::AddLayer {
            canvas: 0,
            name: None,
        })
        .unwrap();
    assert_eq!(report.changes[0].property, "layer");
    assert_eq!(report.changes[0].after.as_deref(), Some("Layer 3"));
    assert_eq!(names(&session), ["Layer 3", "Notes", "Flow"]);
    assert_eq!(canvas(&session).active_layer, 0);
    session
        .apply(&Command::AddShape {
            canvas: 0,
            shape: "Rectangle".to_owned(),
            bounds: Rect::new(10.0, 10.0, 50.0, 50.0),
            name: None,
            text: None,
        })
        .unwrap();
    assert_eq!(on_layer(&session, 0).len(), 1);

    let set = |layer, to| Command::SetLayer {
        canvas: 0,
        layer,
        to,
    };
    session
        .apply(&set(0, LayerSetting::Name(" Sketches ".to_owned())))
        .unwrap();
    session
        .apply(&set(0, LayerSetting::Visible(false)))
        .unwrap();
    session.apply(&set(0, LayerSetting::Prints(false))).unwrap();
    let top = &canvas(&session).layers[0];
    assert_eq!(top.name, "Sketches");
    assert!(!top.visible && !top.prints && !top.locked);
    // What is so already is no change, and no step to undo.
    let again = session
        .apply(&set(0, LayerSetting::Visible(false)))
        .unwrap();
    assert!(again.changes.is_empty());
    assert!(
        session
            .apply(&set(0, LayerSetting::Name("  ".to_owned())))
            .is_err()
    );
    assert!(session.apply(&set(7, LayerSetting::Locked(true))).is_err());

    // Locked, nothing can be put on it.
    session.apply(&set(0, LayerSetting::Locked(true))).unwrap();
    let refused = session.apply(&Command::AddShape {
        canvas: 0,
        shape: "Rectangle".to_owned(),
        bounds: Rect::new(10.0, 10.0, 50.0, 50.0),
        name: None,
        text: None,
    });
    assert!(refused.is_err());
    // Another layer is made the active one, and takes what is added.
    session.apply(&set(2, LayerSetting::Active)).unwrap();
    assert_eq!(canvas(&session).active_layer, 2);

    // Moved to the back, the layers are in another order, and the active
    // one is still "Flow", wherever that now is.
    session
        .apply(&Command::MoveLayer {
            canvas: 0,
            layer: 0,
            to: 9,
        })
        .unwrap();
    assert_eq!(names(&session), ["Notes", "Flow", "Sketches"]);
    assert_eq!(canvas(&session).active_layer, 1);

    // It is all written as OmniGraffle writes layers, and read back.
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    let written = file_for(&file, session.document());
    let read = Document::from_plist(&written.data).unwrap().document;
    assert_eq!(read.canvases[0].layers.len(), 3);
    let back = &read.canvases[0].layers[2];
    assert_eq!(back.name, "Sketches");
    assert!(!back.visible && back.locked && !back.prints);
    assert_eq!(back.graphics.len(), 1);
    assert_eq!(read.canvases[0].active_layer, 1);
}

#[test]
fn a_layer_is_deleted_with_what_is_on_it() {
    let mut session = session();
    // The layer "Flow" goes, with all that is on it: the note is left.
    let report = session
        .apply(&Command::DeleteLayer {
            canvas: 0,
            layer: 1,
        })
        .unwrap();
    assert_eq!(names(&session), ["Notes"]);
    assert_eq!(on_layer(&session, 0), [11]);
    assert_eq!(canvas(&session).active_layer, 0);
    let removed = report
        .changes
        .iter()
        .filter(|change| change.property == "removed")
        .count();
    assert!(removed >= 9, "{removed}");
    // The last layer cannot go, and nor can one that is locked.
    assert!(
        session
            .apply(&Command::DeleteLayer {
                canvas: 0,
                layer: 0
            })
            .is_err()
    );
    assert!(session.undo());
    assert_eq!(names(&session), ["Notes", "Flow"]);
    session
        .apply(&Command::SetLayer {
            canvas: 0,
            layer: 0,
            to: LayerSetting::Locked(true),
        })
        .unwrap();
    assert!(
        session
            .apply(&Command::DeleteLayer {
                canvas: 0,
                layer: 0
            })
            .is_err()
    );
}

#[test]
fn graphics_are_moved_from_one_layer_to_another() {
    let mut session = session();
    let before = on_layer(&session, 1);
    // The circle #1 and the line #6, whose label #9 goes with it, to the
    // layer in front. They keep the order they had among themselves.
    let report = session
        .apply(&Command::Relayer {
            canvas: 0,
            graphics: vec![6, 1],
            layer: 0,
        })
        .unwrap();
    assert_eq!(on_layer(&session, 0), [11, 1, 6, 9]);
    assert_eq!(on_layer(&session, 1).len(), before.len() - 3);
    assert_eq!(report.changes.len(), 3);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.property == "layer")
    );
    // The line is still attached where it was.
    let line = canvas(&session).find(6).unwrap().as_line().unwrap();
    assert_eq!(line.head.as_ref().map(|head| head.target), Some(3));
    // There already, nothing moves.
    let again = session
        .apply(&Command::Relayer {
            canvas: 0,
            graphics: vec![1],
            layer: 0,
        })
        .unwrap();
    assert!(again.changes.is_empty());
    // Not what is in a group, nor onto a locked layer, nor one not there.
    let relayer = |graphics, layer| Command::Relayer {
        canvas: 0,
        graphics,
        layer,
    };
    assert!(session.apply(&relayer(vec![4], 0)).is_err());
    assert!(session.apply(&relayer(vec![2], 5)).is_err());
    session
        .apply(&Command::SetLayer {
            canvas: 0,
            layer: 0,
            to: LayerSetting::Locked(true),
        })
        .unwrap();
    assert!(session.apply(&relayer(vec![2], 0)).is_err());
}

#[test]
fn canvases_are_added_and_taken_away() {
    let mut session = session();
    assert_eq!(session.document().canvases.len(), 2);
    // A new canvas goes after the others, with one layer, nothing on it,
    // a name no other has, and the size and grid of the one it is like.
    let report = session
        .apply(&Command::AddCanvas {
            name: None,
            like: Some(0),
        })
        .unwrap();
    assert_eq!(report.changes[0].canvas, 2);
    assert_eq!(report.changes[0].after.as_deref(), Some("Canvas 3"));
    let document = session.document();
    let (model, made) = (&document.canvases[0], &document.canvases[2]);
    assert_eq!(made.name, "Canvas 3");
    assert_eq!(made.size, model.size);
    assert_eq!(made.grid.spacing, model.grid.spacing);
    assert_eq!(made.layers.len(), 1);
    assert_eq!(made.graphics().count(), 0);
    assert!(
        document
            .canvases
            .iter()
            .all(|other| other.id != made.id || std::ptr::eq(&**other, &**made))
    );
    // Something can be put on it at once.
    session
        .apply(&Command::AddShape {
            canvas: 2,
            shape: "Circle".to_owned(),
            bounds: Rect::new(10.0, 10.0, 50.0, 50.0),
            name: None,
            text: None,
        })
        .unwrap();
    // Written and read back, it is there with what is on it.
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    let written = file_for(&file, session.document());
    let read = Document::from_plist(&written.data).unwrap().document;
    assert_eq!(read.canvases.len(), 3);
    assert_eq!(read.canvases[2].graphics().count(), 1);

    // A canvas is taken away with all that is on it; the last cannot be.
    session.apply(&Command::DeleteCanvas { canvas: 0 }).unwrap();
    session.apply(&Command::DeleteCanvas { canvas: 0 }).unwrap();
    assert_eq!(session.document().canvases.len(), 1);
    assert_eq!(session.document().canvases[0].name, "Canvas 3");
    assert!(session.apply(&Command::DeleteCanvas { canvas: 0 }).is_err());
    assert!(session.apply(&Command::DeleteCanvas { canvas: 4 }).is_err());
    assert!(session.undo() && session.undo());
    assert_eq!(session.document().canvases.len(), 3);
}

#[test]
fn a_canvas_is_sized_and_its_grid_set() {
    use diagrand_engine::session::CanvasSetting;
    use diagrand_model::CanvasSizing;

    let mut session = session();
    let set = |session: &mut Session, canvas: usize, to: CanvasSetting| {
        session.apply(&Command::SetCanvas { canvas, to })
    };
    // The first canvas is 800 by 600, and fixed.
    assert_eq!(canvas(&session).sizing(), CanvasSizing::Fixed);
    let report = set(&mut session, 0, CanvasSetting::Width(1000.0)).unwrap();
    assert_eq!(report.changes[0].property, "canvas.width");
    assert_eq!(report.changes[0].before.as_deref(), Some("800"));
    assert_eq!(report.changes[0].after.as_deref(), Some("1000"));
    let size = canvas(&session).size.unwrap();
    assert_eq!((size.width, size.height), (1000.0, 600.0));
    // The same again is no change, and no step.
    assert!(
        set(&mut session, 0, CanvasSetting::Width(1000.0))
            .unwrap()
            .changes
            .is_empty()
    );
    set(
        &mut session,
        0,
        CanvasSetting::Sizing(CanvasSizing::Infinite),
    )
    .unwrap();
    assert_eq!(canvas(&session).sizing(), CanvasSizing::Infinite);
    assert!(session.undo() && session.undo());
    let size = canvas(&session).size.unwrap();
    assert_eq!(
        (size.width, canvas(&session).sizing()),
        (800.0, CanvasSizing::Fixed)
    );

    // The second canvas grows to hold what is on it. Made fixed, it is
    // given a size that holds it; given a height, it is fixed.
    let second = |session: &Session| session.document().canvases[1].clone();
    assert_eq!(second(&session).sizing(), CanvasSizing::Flexible);
    set(&mut session, 1, CanvasSetting::Height(500.0)).unwrap();
    assert_eq!(second(&session).sizing(), CanvasSizing::Fixed);
    assert_eq!(second(&session).size.map(|size| size.height), Some(500.0));

    // Its grid.
    let grid = canvas(&session).grid.clone();
    set(&mut session, 0, CanvasSetting::GridSpacing(25.0)).unwrap();
    set(&mut session, 0, CanvasSetting::GridSnaps(!grid.snaps)).unwrap();
    set(&mut session, 0, CanvasSetting::GridShows(!grid.visible)).unwrap();
    let now = &canvas(&session).grid;
    assert_eq!(now.spacing, Some(25.0));
    assert_eq!((now.snaps, now.visible), (!grid.snaps, !grid.visible));

    // What makes no sense is refused, and nothing changes.
    for to in [
        CanvasSetting::Width(0.0),
        CanvasSetting::Height(f64::NAN),
        CanvasSetting::GridSpacing(0.2),
        CanvasSetting::GridSpacing(f64::INFINITY),
    ] {
        assert!(set(&mut session, 0, to).is_err(), "{to:?}");
    }
    assert!(set(&mut session, 9, CanvasSetting::GridSnaps(true)).is_err());
    assert_eq!(canvas(&session).grid.spacing, Some(25.0));

    // And it is written: the file says what the canvas now is.
    let (_, file) = (
        0,
        read_graffle_file(repository_document("features/flow.graffle")).unwrap(),
    );
    let written = file_for(&file, session.document());
    let again = Document::from_plist(&written.data).unwrap().document;
    assert_eq!(again.canvases[0].grid.spacing, Some(25.0));
    assert_eq!(again.canvases[1].sizing(), CanvasSizing::Fixed);
}

#[test]
fn graphics_are_restacked_on_a_layer_and_onto_another() {
    let mut session = session();
    let flow = on_layer(&session, 1);
    let restack = |graphics: Vec<i64>, layer, in_front_of| Command::Restack {
        canvas: 0,
        graphics,
        layer,
        in_front_of,
    };
    // On its own layer: the circle #1, the backmost, to just in front of
    // the frontmost.
    assert_eq!(flow[0], 1);
    let frontmost = *flow.last().unwrap();
    session
        .apply(&restack(vec![1], 1, Some(frontmost)))
        .unwrap();
    let now = on_layer(&session, 1);
    assert_eq!(&now[now.len() - 2..], [frontmost, 1]);
    assert_eq!(now.len(), flow.len());
    // To the back of it: behind everything.
    session.apply(&restack(vec![1], 1, None)).unwrap();
    assert_eq!(on_layer(&session, 1)[0], 1);
    // Onto the layer in front, just in front of the note #11, with the
    // line #6 and its label #9 going with it, in the order they had.
    let report = session.apply(&restack(vec![6, 1], 0, Some(11))).unwrap();
    assert_eq!(on_layer(&session, 0), [11, 1, 6, 9]);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.property == "stacking")
    );
    // Behind the note.
    session.apply(&restack(vec![1], 0, None)).unwrap();
    assert_eq!(on_layer(&session, 0)[..2], [1, 11]);
    // Not in front of itself, nor of what is on another layer, nor what is
    // in a group, nor onto a locked layer.
    assert!(session.apply(&restack(vec![1], 0, Some(1))).is_err());
    assert!(session.apply(&restack(vec![1], 0, Some(2))).is_err());
    assert!(session.apply(&restack(vec![4], 0, None)).is_err());
    session
        .apply(&Command::SetLayer {
            canvas: 0,
            layer: 0,
            to: LayerSetting::Locked(true),
        })
        .unwrap();
    assert!(session.apply(&restack(vec![2], 0, None)).is_err());
}

#[test]
fn canvases_are_moved_and_graphics_moved_between_them() {
    let mut session = session();
    let names = |session: &Session| -> Vec<String> {
        session
            .document()
            .canvases
            .iter()
            .map(|canvas| canvas.name.clone())
            .collect()
    };
    let before = names(&session);
    assert!(before.len() >= 2);
    session
        .apply(&Command::MoveCanvas { from: 0, to: 1 })
        .unwrap();
    let after = names(&session);
    assert_eq!((&after[0], &after[1]), (&before[1], &before[0]));
    assert!(session.undo());
    assert_eq!(names(&session), before);

    // The circle #1 to the second canvas, whose one layer is unlocked
    // first: it is made there, new, and the line attached to it here goes.
    session
        .apply(&Command::SetLayer {
            canvas: 1,
            layer: 0,
            to: LayerSetting::Locked(false),
        })
        .unwrap();
    let there = session.document().canvases[1].graphics().count();
    let report = session
        .apply(&Command::MoveToCanvas {
            canvas: 0,
            graphics: vec![1],
            to: 1,
        })
        .unwrap();
    assert!(canvas(&session).find(1).is_none());
    assert!(canvas(&session).find(5).is_none(), "the line to it stayed");
    assert_eq!(session.document().canvases[1].graphics().count(), there + 1);
    assert!(report.changes.iter().any(|change| change.canvas == 1));
    // One step to undo.
    assert!(session.undo());
    assert!(canvas(&session).find(1).is_some());
    // Not to the canvas it is on.
    assert!(
        session
            .apply(&Command::MoveToCanvas {
                canvas: 0,
                graphics: vec![1],
                to: 0,
            })
            .is_err()
    );
}

#[test]
fn graphics_are_copied_to_a_place_on_a_layer() {
    let mut session = session();
    let flow = on_layer(&session, 1);
    // The circle #1 copied onto the layer in front, in front of the note.
    let report = session
        .apply(&Command::CopyTo {
            canvas: 0,
            graphics: vec![1],
            layer: 0,
            in_front_of: Some(11),
        })
        .unwrap();
    let front = on_layer(&session, 0);
    assert_eq!(front.len(), 2);
    assert_eq!(front[0], 11);
    let copy = front[1];
    assert_ne!(copy, 1);
    // The original stays where it was, and the copy is where it is.
    assert_eq!(on_layer(&session, 1), flow);
    let bounds = |id| canvas(&session).find(id).unwrap().bounds().unwrap();
    assert_eq!(bounds(copy), bounds(1));
    assert!(
        report
            .changes
            .iter()
            .any(|change| change.graphic == Some(copy))
    );
    // One step.
    assert!(session.undo());
    assert_eq!(on_layer(&session, 0), [11]);
}

#[test]
fn a_canvas_is_given_a_note_that_is_written_and_read_again() {
    let mut session = session();
    let note = "Drawn for the review\nsecond line";
    session
        .apply(&Command::SetCanvasNote {
            canvas: 0,
            note: Some(note.to_owned()),
        })
        .unwrap();
    assert_eq!(canvas(&session).note.as_deref(), Some(note));
    // Written, and read again: kept in its UserInfo, as OmniGraffle keeps
    // a key it does not know.
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    let written = file_for(&file, session.document());
    let again = Document::from_plist(&written.data).unwrap().document;
    assert_eq!(again.canvases[0].note.as_deref(), Some(note));
    // The same again is no change; empty takes it away.
    let same = session
        .apply(&Command::SetCanvasNote {
            canvas: 0,
            note: Some(note.to_owned()),
        })
        .unwrap();
    assert!(same.changes.is_empty());
    session
        .apply(&Command::SetCanvasNote {
            canvas: 0,
            note: Some("  ".to_owned()),
        })
        .unwrap();
    assert_eq!(canvas(&session).note, None);
}

#[test]
fn graphics_are_put_into_a_group() {
    let mut session = session();
    let into = |graphics: Vec<i64>, group| Command::IntoGroup {
        canvas: 0,
        graphics,
        group,
    };
    // The note #11, on the layer in front, into the group #12, at its
    // front.
    session.apply(&into(vec![11], 12)).unwrap();
    assert!(on_layer(&session, 0).is_empty());
    let members: Vec<i64> = canvas(&session)
        .find(12)
        .unwrap()
        .members()
        .iter()
        .map(|member| member.id)
        .collect();
    assert_eq!(members.last(), Some(&11), "{members:?}");
    assert!(session.undo());
    assert_eq!(on_layer(&session, 0), [11]);
    // Not into itself, nor what is in a group already, nor into what is no
    // group.
    assert!(session.apply(&into(vec![12], 12)).is_err());
    assert!(session.apply(&into(vec![4], 12)).is_err());
    assert!(session.apply(&into(vec![11], 1)).is_err());
}

#[test]
fn a_layer_is_moved_or_copied_to_another_canvas() {
    let mut session = session();
    let second = |session: &Session| session.document().canvases[1].clone();
    let layers_there = second(&session).layers.len();
    let move_it = |keep| Command::LayerToCanvas {
        canvas: 0,
        layer: 0,
        to: 1,
        keep,
    };
    // "Notes", with the note #11 on it, to the second canvas, in front.
    session.apply(&move_it(false)).unwrap();
    let there = second(&session);
    assert_eq!(there.layers.len(), layers_there + 1);
    assert_eq!(there.layers[0].name, "Notes");
    assert_eq!(there.layers[0].graphics.len(), 1);
    assert_eq!(names(&session), ["Flow"]);
    assert!(session.undo());
    assert_eq!(names(&session), ["Notes", "Flow"]);
    // Copied: it stays here too.
    session.apply(&move_it(true)).unwrap();
    assert_eq!(names(&session), ["Notes", "Flow"]);
    assert_eq!(second(&session).layers[0].name, "Notes");
    // Not to the canvas it is on.
    assert!(
        session
            .apply(&Command::LayerToCanvas {
                canvas: 0,
                layer: 0,
                to: 0,
                keep: false,
            })
            .is_err()
    );
}

/// A canvas is given a picture behind everything on it, fitted as a
/// shape's is; it is written and read back, undone, and taken away (4
/// December 2026). Its color stays as it was.
#[test]
fn a_canvas_is_given_a_picture_behind_everything() {
    use diagrand_engine::session::CanvasSetting;
    use diagrand_engine::session::NewImage;
    use diagrand_model::ImageSizing;
    let mut session = session();
    let before = canvas(&session).background.clone();
    let color = diagrand_engine::brand::background_of(canvas(&session));
    let earth = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/earth.jpg")).unwrap();
    session
        .apply(&Command::SetCanvasImage {
            canvas: 0,
            image: Some(NewImage {
                extension: "JPG".to_owned(),
                bytes: std::sync::Arc::new(earth),
            }),
        })
        .unwrap();
    let shape = |session: &Session| {
        canvas(session)
            .background
            .as_ref()
            .and_then(|graphic| graphic.as_shape().cloned())
    };
    let given = shape(&session).unwrap();
    assert!(given.image.is_some());
    assert_eq!(
        diagrand_engine::brand::background_of(canvas(&session)),
        color,
        "its color as it was"
    );
    session
        .apply(&Command::SetCanvas {
            canvas: 0,
            to: CanvasSetting::BackgroundSizing(ImageSizing::Tiled),
        })
        .unwrap();
    assert_eq!(shape(&session).unwrap().image_sizing, ImageSizing::Tiled);

    // Written and read back, the picture and its fit are kept.
    let written = session.document().to_plist();
    let reread = Document::from_plist(&written).unwrap().document;
    let back = reread.canvases[0]
        .background
        .as_ref()
        .and_then(|graphic| graphic.as_shape().cloned())
        .unwrap();
    assert_eq!(back.image, given.image);
    assert_eq!(back.image_sizing, ImageSizing::Tiled);

    // Taken away, and taking away what is not there changes nothing.
    session
        .apply(&Command::SetCanvasImage {
            canvas: 0,
            image: None,
        })
        .unwrap();
    assert_eq!(shape(&session).unwrap().image, None);
    let again = session
        .apply(&Command::SetCanvasImage {
            canvas: 0,
            image: None,
        })
        .unwrap();
    assert!(again.changes.is_empty());

    // Undone three times, the canvas is as it was.
    for _ in 0..3 {
        assert!(session.undo());
    }
    assert_eq!(canvas(&session).background, before);

    // A canvas without a background graphic is given one, white as it was
    // drawn.
    let mut document = Document::clone(self::session().document());
    std::sync::Arc::make_mut(&mut document.canvases[0]).background = None;
    let mut session = Session::new(document);
    session
        .apply(&Command::SetCanvasImage {
            canvas: 0,
            image: Some(NewImage {
                extension: "jpg".to_owned(),
                bytes: std::sync::Arc::new(vec![1, 2, 3]),
            }),
        })
        .unwrap();
    assert!(shape(&session).unwrap().image.is_some());
    assert_eq!(
        diagrand_engine::brand::background_of(canvas(&session)),
        Some([255, 255, 255])
    );
}
