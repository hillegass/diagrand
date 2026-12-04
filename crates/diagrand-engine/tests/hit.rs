//! What is at a point. The document is `corpus/features/flow.graffle`;
//! `tests/arrange.rs` says what is on its first canvas.

use diagrand_corpus::repository_document;
use diagrand_engine::hit::{hit, hit_within, hits, touched};
use diagrand_engine::session::{Command, Session};
use diagrand_format::graffle::read_graffle_file;
use diagrand_model::{Document, Point, Rect};

fn flow() -> Document {
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    Document::from_plist(&file.data).unwrap().document
}

#[test]
fn a_shape_is_found_by_its_outline_and_not_by_its_box() {
    let document = flow();
    let canvas = &document.canvases[0];
    // #1 is a circle in the box (100,40) 80×80.
    assert_eq!(hit(canvas, Point::new(140.0, 80.0), 0.0), Some(1));
    // The corner of its box is outside the circle.
    assert_eq!(hit(canvas, Point::new(103.0, 43.0), 0.0), None);
    // #2 is a diamond in (80,180) 120×80: its middle, and not its corner.
    assert_eq!(hit(canvas, Point::new(140.0, 220.0), 0.0), Some(2));
    assert_eq!(hit(canvas, Point::new(85.0, 185.0), 0.0), None);
    // Nothing is in the empty middle of the canvas, nor off it.
    assert_eq!(hit(canvas, Point::new(400.0, 400.0), 4.0), None);
    assert_eq!(hit(canvas, Point::new(-50.0, f64::NAN), 4.0), None);
}

#[test]
fn a_line_is_found_along_its_route_within_reach() {
    let document = flow();
    let canvas = &document.canvases[0];
    // #5 runs straight down from the circle to the diamond, at x = 140.
    assert_eq!(hit(canvas, Point::new(140.0, 150.0), 0.0), Some(5));
    assert_eq!(hit(canvas, Point::new(143.0, 150.0), 4.0), Some(5));
    assert_eq!(hit(canvas, Point::new(150.0, 150.0), 4.0), None);
    // #7 is orthogonal, from the diamond's right corner to the group.
    // (Its label lies over it nearer the diamond.)
    assert_eq!(hit(canvas, Point::new(280.0, 221.0), 3.0), Some(7));
    assert_eq!(hit(canvas, Point::new(280.0, 230.0), 3.0), None);
}

#[test]
fn a_group_counts_as_one_and_can_be_reached_into() {
    let document = flow();
    let canvas = &document.canvases[0];
    // #12 holds the rectangle #4 and, over its corner, the circle #13.
    assert_eq!(hit(canvas, Point::new(380.0, 220.0), 0.0), Some(12));
    assert_eq!(
        hit_within(canvas, 12, Point::new(380.0, 220.0), 0.0),
        Some(4)
    );
    // Where the two overlap, the one in front.
    assert_eq!(
        hit_within(canvas, 12, Point::new(452.0, 220.0), 0.0),
        Some(13)
    );
    assert_eq!(hit_within(canvas, 12, Point::new(100.0, 100.0), 0.0), None);
    assert_eq!(hit_within(canvas, 1, Point::new(140.0, 80.0), 0.0), None);
}

#[test]
fn text_and_labels_are_found_and_the_frontmost_comes_first() {
    let document = flow();
    let canvas = &document.canvases[0];
    // #11 is text with no box, in (560,40) 180×40.
    assert_eq!(hit(canvas, Point::new(650.0, 60.0), 0.0), Some(11));
    // The label #9 lies over its line #6: both are there, the label in
    // front.
    let label = canvas.find(9).unwrap();
    let line = canvas.find(6).unwrap();
    let place = diagrand_geom::route(line, canvas)
        .unwrap()
        .label_center(0.5, 0.0)
        .unwrap();
    assert!(label.as_shape().unwrap().label_of.is_some());
    assert_eq!(hits(canvas, place, 2.0, false), [9, 6]);
}

#[test]
fn what_is_in_front_hides_what_is_behind_and_locked_things_are_passed_over() {
    let mut session = Session::new(flow());
    // A shape put over the circle #1.
    let report = session
        .apply(&Command::AddShape {
            canvas: 0,
            shape: "Rectangle".to_owned(),
            bounds: Rect::new(110.0, 50.0, 60.0, 60.0),
            name: None,
            text: None,
        })
        .unwrap();
    let over = report.changes[0].graphic.unwrap();
    let at = Point::new(140.0, 80.0);
    // New shapes go on the active layer, which here is the one in front.
    let canvas = &session.document().canvases[0];
    assert_eq!(hits(canvas, at, 0.0, false), [over, 1]);
    assert_eq!(hit(canvas, at, 0.0), Some(over));

    // The second canvas's layer is locked: nothing on it is found for
    // editing, and all of it is found for looking.
    let legend = &session.document().canvases[1];
    let on_table = Point::new(100.0, 55.0);
    assert_eq!(hit(legend, on_table, 0.0), None);
    assert_eq!(hits(legend, on_table, 0.0, true), [5]);
    // The star #6 there is turned and mirrored: its middle is still it.
    assert_eq!(hits(legend, Point::new(320.0, 80.0), 0.0, true), [6]);
}

#[test]
fn a_box_chooses_whatever_it_touches() {
    let document = flow();
    let canvas = &document.canvases[0];
    // Round everything: every top graphic, back to front, a group as one.
    let all = touched(canvas, &Rect::new(-1000.0, -1000.0, 3000.0, 3000.0));
    let tops: Vec<i64> = canvas
        .layers
        .iter()
        .rev()
        .flat_map(|layer| layer.graphics.iter().map(|top| top.id))
        .collect();
    assert_eq!(all, tops);
    assert!(all.contains(&12) && !all.contains(&4), "a group as one");
    assert!(all.contains(&10), "and a label as itself");

    // #1 is a circle in the box (100,40) 80×80. A box round it has it,
    // and so has one that only crosses its edge, and one wholly inside
    // it, since it is filled.
    assert_eq!(touched(canvas, &Rect::new(90.0, 30.0, 100.0, 85.0)), [1]);
    assert_eq!(touched(canvas, &Rect::new(90.0, 60.0, 20.0, 20.0)), [1]);
    assert_eq!(touched(canvas, &Rect::new(130.0, 70.0, 10.0, 10.0)), [1]);
    // The corner of the circle's own box is not the circle.
    assert_eq!(
        touched(canvas, &Rect::new(95.0, 35.0, 10.0, 10.0)),
        Vec::<i64>::new()
    );
    // A box across the line #5, which runs down at x = 140 from the
    // circle to the diamond, has the line and neither shape.
    assert_eq!(touched(canvas, &Rect::new(130.0, 140.0, 20.0, 10.0)), [5]);
    // And one beside the line has nothing.
    assert_eq!(
        touched(canvas, &Rect::new(150.0, 140.0, 20.0, 10.0)),
        Vec::<i64>::new()
    );
    // Reaching the group #12 at (300,190) by one member is reaching it.
    assert_eq!(touched(canvas, &Rect::new(465.0, 215.0, 30.0, 10.0)), [12]);
    // A box that is no box chooses nothing.
    assert_eq!(
        touched(canvas, &Rect::new(0.0, 0.0, f64::NAN, 10.0)),
        Vec::<i64>::new()
    );

    // What is on a locked layer is passed over, as it is when pointing:
    // the second canvas's only layer is locked.
    let everywhere = Rect::new(-1000.0, -1000.0, 3000.0, 3000.0);
    assert_eq!(
        touched(&document.canvases[1], &everywhere),
        Vec::<i64>::new()
    );
}
