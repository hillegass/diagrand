//! Where a graphic is among the others. The document is
//! `corpus/features/flow.graffle`; `tests/arrange.rs` says what is on its
//! first canvas.

use diagrand_corpus::repository_document;
use diagrand_engine::relations::{Edge, Lined, Side, relations};
use diagrand_engine::session::{Command, Session};
use diagrand_format::graffle::read_graffle_file;
use diagrand_model::{Document, Rect};

fn flow() -> Document {
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    Document::from_plist(&file.data).unwrap().document
}

#[test]
fn what_is_beside_a_shape_is_found_with_how_far_and_how_lined_up() {
    let document = flow();
    let canvas = &document.canvases[0];
    // #2 is the diamond in the middle of the column: #1 above it, #3 below,
    // the group #12 to its right, and the note far off up and to the right.
    let found = relations(canvas, 2).unwrap();
    assert_eq!(found.bounds, Rect::new(80.0, 180.0, 120.0, 80.0));
    let beside: Vec<(i64, Side, f64)> = found
        .neighbours
        .iter()
        .map(|neighbour| (neighbour.id, neighbour.side, neighbour.gap.round()))
        .collect();
    assert_eq!(
        beside,
        [
            (1, Side::Above, 60.0),
            (3, Side::Below, 70.0),
            (12, Side::Right, 100.0),
            (11, Side::AboveRight, 374.0),
        ]
    );
    let middle = |at: f64| {
        Some(Lined {
            edge: Edge::Middle,
            at,
            apart: 0.0,
        })
    };
    assert_eq!(found.neighbours[0].lined, middle(140.0));
    assert_eq!(found.neighbours[2].lined, middle(220.0));
    assert_eq!(found.neighbours[3].lined, None);
    assert!(found.groups.is_empty() && found.inside.is_empty() && found.overlaps.is_empty());

    // Its lines: two leave it and one arrives.
    let lines: Vec<(i64, Option<i64>, bool)> = found
        .links
        .iter()
        .map(|link| (link.line, link.other, link.leaving))
        .collect();
    assert_eq!(
        lines,
        [(7, Some(4), true), (6, Some(3), true), (5, Some(1), false)]
    );
    assert_eq!(found.links[1].labels, ["yes"]);
}

#[test]
fn members_groups_and_lines_have_relations_of_their_own() {
    let document = flow();
    let canvas = &document.canvases[0];
    // #4 is in the group #12, with #13, which sits over its corner.
    let member = relations(canvas, 4).unwrap();
    assert_eq!(member.groups, [12]);
    assert_eq!(member.overlaps.len(), 1);
    assert_eq!(member.overlaps[0].0, 13);
    assert!(member.neighbours.iter().all(|other| other.id != 12));
    assert_eq!(member.neighbours[0].id, 2);
    assert_eq!(member.neighbours[0].side, Side::Left);

    // The group has the line that goes to its member.
    let group = relations(canvas, 12).unwrap();
    assert_eq!(group.links.len(), 1);
    assert_eq!((group.links[0].line, group.links[0].other), (7, Some(2)));
    assert!(!group.links[0].leaving);

    // A line has its two ends and nothing beside it.
    let line = relations(canvas, 7).unwrap();
    assert!(line.neighbours.is_empty());
    assert_eq!(line.links[0].other, Some(2));
    assert_eq!(line.links[1].other, Some(4));
    assert!(line.links[1].leaving);

    assert_eq!(relations(canvas, 99), None);
}

#[test]
fn holding_overlapping_and_nearly_lined_up_are_told_apart() {
    let mut session = Session::new(flow());
    let mut add = |bounds: Rect| {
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
    };
    // A box round #1 and #2, a shape over the corner of #3, and one below
    // #3 whose left edge is 2 points from that of #3 (at 60).
    let frame = add(Rect::new(40.0, 20.0, 200.0, 260.0));
    let over = add(Rect::new(200.0, 370.0, 60.0, 60.0));
    let below = add(Rect::new(62.0, 450.0, 100.0, 40.0));
    let canvas = &session.document().canvases[0];

    let inner = relations(canvas, 2).unwrap();
    assert_eq!(inner.inside, [frame]);
    let outer = relations(canvas, frame).unwrap();
    assert_eq!(outer.holds, [1, 2]);

    let third = relations(canvas, 3).unwrap();
    assert_eq!(
        third.overlaps,
        [(over, Rect::new(200.0, 370.0, 20.0, 20.0))]
    );
    let under = third
        .neighbours
        .iter()
        .find(|neighbour| neighbour.id == below)
        .unwrap();
    assert_eq!(under.side, Side::Below);
    assert_eq!(under.gap, 60.0);
    assert_eq!(
        under.lined,
        Some(Lined {
            edge: Edge::Low,
            at: 60.0,
            apart: 2.0
        })
    );
}
