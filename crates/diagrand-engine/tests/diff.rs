//! What differs between two documents, and how things are sorted by
//! style. The document edited is `corpus/features/flow.graffle`.

use diagrand_corpus::{repository_document, repository_documents};
use diagrand_engine::diff::{Change, diff};
use diagrand_engine::properties::Value;
use diagrand_engine::session::{Command, Depth, LayerSetting, Session};
use diagrand_engine::styles::styles;
use diagrand_format::graffle::read_graffle_file;
use diagrand_model::{Document, Vec2};

fn flow() -> Session {
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    Session::new(Document::from_plist(&file.data).unwrap().document)
}

/// What a command changes on the first canvas, as `diff` tells it.
fn after(commands: &[Command]) -> Vec<Change> {
    let mut session = flow();
    let before = session.document().clone();
    session.apply_all(commands).unwrap();
    let found = diff(&before, session.document());
    found.canvases[0].changes.clone()
}

fn set(graphic: i64, what: &'static str, before: &str, after: &str) -> Change {
    Change::Set {
        graphic,
        what,
        before: Some(before.into()),
        after: Some(after.into()),
    }
}

#[test]
fn no_document_differs_from_itself() {
    for path in repository_documents() {
        let Ok(file) = read_graffle_file(&path) else {
            continue;
        };
        let Ok(loaded) = Document::from_plist(&file.data) else {
            continue;
        };
        let found = diff(&loaded.document, &loaded.document);
        assert!(found.is_empty(), "{}: {found:?}", path.display());
    }
}

#[test]
fn a_move_is_told_as_a_move_and_what_followed_as_not_the_same() {
    let changes = after(&[Command::Move {
        canvas: 0,
        graphics: vec![2],
        by: Vec2::new(40.0, 0.0),
    }]);
    assert_eq!(changes[0], set(2, "position", "(80,180)", "(120,180)"));
    // The three lines on the diamond and their two labels went with it;
    // nothing about them that has a name changed.
    let mut others: Vec<i64> = changes[1..]
        .iter()
        .map(|change| match change {
            Change::Other(id) => *id,
            other => panic!("{other:?}"),
        })
        .collect();
    others.sort_unstable();
    assert_eq!(others, [5, 6, 7, 9, 10]);
}

#[test]
fn what_is_made_deleted_restyled_and_reordered_is_each_told_once() {
    let mut session = flow();
    let before = session.document().clone();
    session
        .apply(&Command::Delete {
            canvas: 0,
            graphics: vec![3],
            keep_lines: false,
        })
        .unwrap();
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: vec![1],
            property: "fill.color".into(),
            value: Value::Color([
                f64::from(0xFF_u8) / 255.0,
                f64::from(0x00_u8) / 255.0,
                f64::from(0x00_u8) / 255.0,
                1.0,
            ]),
        })
        .unwrap();
    session
        .apply(&Command::Order {
            canvas: 0,
            graphics: vec![2],
            to: Depth::Front,
        })
        .unwrap();
    let found = diff(&before, session.document());
    let changes = &found.canvases[0].changes;
    // The shape went, and with it the line to it and that line's label.
    for id in [3, 6, 9] {
        assert!(changes.contains(&Change::Removed(id)), "{changes:?}");
    }
    assert!(
        changes.contains(&set(1, "fill.color", "#D5E8D4", "#FF0000")),
        "{changes:?}"
    );
    // One thing was brought to the front, and one thing is said to have
    // moved: not everything it passed.
    let reordered: Vec<&Change> = changes
        .iter()
        .filter(|change| matches!(change, Change::Reordered { .. }))
        .collect();
    assert_eq!(reordered.len(), 1, "{changes:?}");
    assert!(
        matches!(
            reordered[0],
            Change::Reordered {
                graphic: 2,
                in_front_of: Some(_)
            }
        ),
        "{reordered:?}"
    );
    assert!(found.canvases[1].changes.is_empty());
}

#[test]
fn a_layer_renamed_is_the_same_layer_and_what_is_on_it_has_not_moved() {
    let changes = after(&[
        Command::AddLayer {
            canvas: 0,
            name: Some("Front".into()),
        },
        // "Flow" is now the third from the front.
        Command::SetLayer {
            canvas: 0,
            layer: 2,
            to: LayerSetting::Name("Main".into()),
        },
        Command::SetLayer {
            canvas: 0,
            layer: 2,
            to: LayerSetting::Visible(false),
        },
        Command::Relayer {
            canvas: 0,
            graphics: vec![1],
            layer: 0,
        },
    ]);
    assert_eq!(
        changes,
        [
            Change::LayerAdded("Front".into()),
            Change::Layer {
                layer: 2,
                what: "name",
                before: "Flow".into(),
                after: "Main".into()
            },
            Change::Layer {
                layer: 2,
                what: "visible",
                before: "yes".into(),
                after: "no".into()
            },
            set(1, "layer", "Flow", "Front"),
        ]
    );
}

#[test]
fn canvases_are_told_apart_by_their_ids() {
    let mut session = flow();
    let before = session.document().clone();
    session
        .apply_all(&[
            Command::AddCanvas {
                name: Some("Extra".into()),
                like: None,
            },
            Command::DeleteCanvas { canvas: 0 },
            Command::RenameCanvas {
                canvas: 0,
                name: "Key".into(),
            },
        ])
        .unwrap();
    let found = diff(&before, session.document());
    let places: Vec<(Option<usize>, Option<usize>)> = found
        .canvases
        .iter()
        .map(|canvas| (canvas.was, canvas.now))
        .collect();
    assert_eq!(
        places,
        [(Some(1), Some(0)), (None, Some(1)), (Some(0), None)]
    );
    assert_eq!(
        found.canvases[0].changes,
        [Change::Canvas {
            what: "name",
            before: "Legend".into(),
            after: "Key".into()
        }]
    );
    assert!(!found.is_empty());
}

#[test]
fn a_style_is_what_shows() {
    let mut session = flow();
    // Two shapes with no fill are drawn alike whatever colour each would
    // have been filled with.
    session
        .apply_all(&[
            Command::Set {
                canvas: 0,
                graphics: vec![1, 2],
                property: "fill".into(),
                value: Value::Choice("none".into()),
            },
            Command::Set {
                canvas: 0,
                graphics: vec![1],
                property: "fill.color".into(),
                value: Value::Color([
                    f64::from(0x12_u8) / 255.0,
                    f64::from(0x34_u8) / 255.0,
                    f64::from(0x56_u8) / 255.0,
                    1.0,
                ]),
            },
        ])
        .unwrap();
    // Setting a colour turns the fill on, so turn it off again.
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: vec![1],
            property: "fill".into(),
            value: Value::Choice("none".into()),
        })
        .unwrap();
    let sorts = styles(&session.document().canvases[0]);
    let names: Vec<&str> = sorts.iter().map(|sort| sort.what).collect();
    assert_eq!(names, ["shapes", "lines", "labels"]);
    let shapes = &sorts[0];
    assert_eq!(shapes.count(), 6);
    assert_eq!(shapes.styles[0].graphics, [1, 2], "{shapes:?}");
    assert!(
        shapes.styles[0]
            .values
            .iter()
            .all(|(name, _)| *name != "fill.color"),
        "{shapes:?}"
    );
    // What every shape has is not what tells them apart.
    assert!(shapes.shared().contains(&("shadow", "no".into())));
    // Two lines are black and straight; the third is neither.
    let lines = &sorts[1];
    assert_eq!(lines.styles[0].graphics.len(), 2);
    assert_eq!(lines.styles[1].graphics, [7]);
    assert_eq!(sorts[2].styles.len(), 1);
}
