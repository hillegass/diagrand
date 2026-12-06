//! Tests of the tools: each is fed where the pointer goes.

use diagrand_corpus::repository_document;
use diagrand_engine::session::{Command, Session};
use diagrand_format::graffle::read_graffle_file;
use diagrand_model::Document;

use super::select::{pieces, share_along};
use super::*;

/// The first canvas of the flow document: `#1` a circle at (100,40)
/// 80×80, `#2` a diamond at (80,180) 120×80, `#3` at (60,330) 160×60,
/// the group `#12` at (300,190), lines `#5` to `#7` and their labels.
///
/// The canvas has things snap to its grid of 10 points. That is turned
/// off here, so that these tests are of where the pointer went;
/// [`snapping`] gives the document as it is.
fn flow() -> Document {
    let mut document = snapping();
    std::sync::Arc::make_mut(&mut document.canvases[0])
        .grid
        .snaps = false;
    document
}

fn snapping() -> Document {
    let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
    Document::from_plist(&file.data).unwrap().document
}

const ON_START: Point = Point::new(140.0, 80.0);
const ON_CHECK: Point = Point::new(140.0, 220.0);
const NOWHERE: Point = Point::new(500.0, 500.0);

#[test]
fn pointing_selects_and_pointing_at_nothing_deselects() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    let down = tool.down(canvas, ON_START, 4.0, false, 1);
    assert_eq!(
        down,
        Down::Held {
            selected: Some(vec![1])
        }
    );
    // Let go without dragging: nothing more comes of it.
    assert_eq!(tool.up(), None);
    assert_eq!(tool.selection(), [1]);
    // Pointing at it again changes nothing.
    assert_eq!(
        tool.down(canvas, ON_START, 4.0, false, 1),
        Down::Held { selected: None }
    );
    tool.up();
    // Another takes its place; with the key held, it is added.
    tool.down(canvas, ON_CHECK, 4.0, false, 1);
    tool.up();
    assert_eq!(tool.selection(), [2]);
    let down = tool.down(canvas, ON_START, 4.0, true, 1);
    assert_eq!(
        down,
        Down::Held {
            selected: Some(vec![2, 1])
        }
    );
    tool.up();
    // Pointed at again with the key, one is taken away: when the
    // pointer is let go, not when it goes down.
    assert_eq!(
        tool.down(canvas, ON_CHECK, 4.0, true, 1),
        Down::Held { selected: None }
    );
    assert_eq!(tool.selection(), [2, 1]);
    assert_eq!(tool.up(), Some(Gesture::Select(vec![1])));
    assert_eq!(tool.selection(), [1]);
    // Nothing there: the selection goes, unless the key is held.
    assert_eq!(
        tool.down(canvas, NOWHERE, 4.0, true, 1),
        Down::Held { selected: None }
    );
    assert_eq!(tool.up(), None);
    assert_eq!(tool.selection(), [1]);
    assert_eq!(
        tool.down(canvas, NOWHERE, 4.0, false, 1),
        Down::Held {
            selected: Some(vec![])
        }
    );
    assert_eq!(tool.up(), None);
    assert!(!tool.is_pressed());
    // A group is chosen whole, and a label is itself.
    tool.down(canvas, Point::new(380.0, 220.0), 4.0, false, 1);
    tool.up();
    assert_eq!(tool.selection(), [12]);
    let on_label = route(canvas.find(6).unwrap(), canvas)
        .unwrap()
        .label_center(0.5, 0.0)
        .unwrap();
    tool.down(canvas, on_label, 2.0, false, 1);
    tool.up();
    assert_eq!(tool.selection(), [9]);
}

#[test]
fn dragging_from_nothing_draws_a_box_that_chooses_what_it_touches() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // From above and left of the circle #1, at (100,40) 80×80.
    tool.down(canvas, Point::new(70.0, 30.0), 4.0, false, 1);
    assert!(tool.is_pressed());
    assert_eq!(tool.overlay(canvas).band, None, "no box before a drag");
    // Not yet as far as the circle, though inside the corner of the
    // circle's own box: nothing is chosen.
    tool.drag(Point::new(105.0, 45.0), false);
    assert_eq!(tool.follow(canvas), None);
    assert_eq!(
        tool.overlay(canvas).band,
        Some(Rect::new(70.0, 30.0, 35.0, 15.0))
    );
    // Into the circle, without going round it: it is chosen, and said
    // once.
    tool.drag(Point::new(150.0, 100.0), false);
    assert_eq!(tool.follow(canvas), Some(vec![1]));
    assert_eq!(tool.follow(canvas), None);
    // On down into the diamond #2, across the line #5 between them.
    tool.drag(Point::new(150.0, 200.0), false);
    assert_eq!(tool.follow(canvas), Some(vec![1, 2, 5]));
    // Drawn back, what it no longer touches is let go.
    tool.drag(Point::new(150.0, 100.0), false);
    assert_eq!(tool.follow(canvas), Some(vec![1]));
    // A box changes nothing in the document, and is gone when the
    // pointer is let go; what it chose stays chosen.
    assert_eq!(tool.trying(), None);
    assert_eq!(tool.up(), None);
    assert_eq!(tool.overlay(canvas).band, None);
    assert_eq!(tool.selection(), [1]);

    // With the adding key, what was chosen before is kept, whichever
    // way the box is dragged: here up and to the left, into #3.
    tool.down(canvas, Point::new(230.0, 400.0), 4.0, true, 1);
    tool.drag(Point::new(210.0, 380.0), true);
    assert_eq!(tool.follow(canvas), Some(vec![1, 3]));
    tool.drag(Point::new(232.0, 401.0), true);
    assert_eq!(tool.follow(canvas), Some(vec![1]));
    tool.up();
    assert_eq!(tool.selection(), [1]);
    // Given up, the press is over.
    tool.down(canvas, NOWHERE, 4.0, false, 1);
    tool.cancel();
    assert!(!tool.is_pressed());
}

#[test]
fn where_the_canvas_snaps_what_is_dragged_lands_on_the_grid() {
    let document = snapping();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // The circle #1 is at (100,40): moved, its corner lands on a line
    // of the grid, every 10 points.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(33.0, -13.4), false);
    let moved = |x, y| {
        Some(Gesture::Move {
            graphics: vec![1],
            by: Vec2::new(x, y),
        })
    };
    assert_eq!(tool.trying(), moved(30.0, -10.0));
    // Too little to reach the next line, it does not move at all.
    tool.drag(ON_START + Vec2::new(4.0, 4.9), false);
    assert_eq!(tool.trying(), None);
    // Kept straight, it does not shift the other way to find a line.
    tool.drag(ON_START + Vec2::new(36.0, 9.0), true);
    assert_eq!(tool.up(), moved(40.0, 0.0));

    // A handle takes its edges to the grid and leaves the others: the
    // bottom right corner of #3, at (60,330) 160×60.
    tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
    tool.up();
    tool.down(canvas, Point::new(220.0, 390.0), 4.0, false, 1);
    tool.drag(Point::new(257.0, 404.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::Resize {
            graphic: 3,
            bounds: Rect::new(60.0, 330.0, 200.0, 70.0)
        })
    );
    // An end of a line let go where there is nothing lands on the grid
    // too: the head of #5.
    tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1);
    tool.up();
    tool.down(canvas, Point::new(140.0, 180.0), 4.0, false, 1);
    tool.drag(Point::new(403.0, 447.0), false);
    tool.follow(canvas);
    assert_eq!(
        tool.up(),
        Some(Gesture::SetEnd {
            line: 5,
            head: true,
            to: EndPlace::Free(Point::new(400.0, 450.0))
        })
    );
}

#[test]
fn the_shape_tool_drags_out_the_box_of_a_new_shape() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.set_selection(vec![1]);
    tool.set_mode(Mode::Shape);
    // Even on a shape, the press draws: it does not choose or move.
    assert_eq!(
        tool.down(canvas, ON_START, 4.0, false, 1),
        Down::Held { selected: None }
    );
    assert_eq!(tool.trying(), None);
    // Up and to the left as well as down and to the right.
    tool.drag(ON_START + Vec2::new(-60.4, -30.2), false);
    assert_eq!(
        tool.trying(),
        Some(Gesture::AddShape {
            bounds: Rect::new(80.0, 50.0, 60.0, 30.0)
        })
    );
    tool.drag(ON_START + Vec2::new(100.0, 50.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::AddShape {
            bounds: Rect::new(140.0, 80.0, 100.0, 50.0)
        })
    );
    // A press with no drag draws nothing, and nor does a box with no
    // width.
    tool.down(canvas, NOWHERE, 4.0, false, 1);
    assert_eq!(tool.up(), None);
    tool.down(canvas, NOWHERE, 4.0, false, 1);
    tool.drag(NOWHERE + Vec2::new(0.2, 50.0), false);
    assert_eq!(tool.up(), None);
    assert_eq!(tool.selection(), [1], "and the selection is left alone");

    // Where the canvas snaps, the box's corners are on the grid.
    let document = snapping();
    let canvas = &document.canvases[0];
    tool.down(canvas, Point::new(502.0, 498.0), 4.0, false, 1);
    tool.drag(Point::new(588.0, 544.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::AddShape {
            bounds: Rect::new(500.0, 500.0, 90.0, 40.0)
        })
    );
}

/// With the line tool in hand and no line begun, what the pointer is
/// over that a line could be drawn from is marked, with its magnets; once
/// the line appears that stops, and what it could end on is marked as it
/// is drawn (the owner's design, 5 December 2026).
#[test]
fn the_line_tool_marks_what_a_line_could_be_drawn_from_and_end_on() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // Another tool in hand marks nothing.
    assert!(!tool.hover(canvas, Some(ON_START), 4.0));
    assert_eq!(tool.overlay(canvas).target, None);

    tool.set_mode(Mode::Line);
    assert_eq!(tool.overlay(canvas).target, None, "the pointer is nowhere");
    // Over the circle #1: its box, its outline, and its magnets.
    assert!(tool.hover(canvas, Some(ON_START), 4.0));
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.target, Some(Rect::new(100.0, 40.0, 80.0, 80.0)));
    assert_eq!(overlay.target_outlines.len(), 1);
    assert_eq!(overlay.magnets.len(), canvas.find(1).unwrap().magnets.len());
    assert!(!tool.hover(canvas, Some(ON_START), 4.0), "nothing new");
    // Over a line, which nothing is drawn from, and over nothing.
    assert!(tool.hover(canvas, Some(Point::new(140.0, 150.0)), 4.0));
    assert_eq!(tool.overlay(canvas), Overlay::default());
    assert!(tool.hover(canvas, Some(ON_CHECK), 4.0));
    assert!(tool.hover(canvas, Some(NOWHERE), 4.0));
    assert_eq!(tool.overlay(canvas), Overlay::default());
    // Over the group #12, in the middle of #4 within it: the group is what
    // a line would be drawn from, both its members outlined, and the four
    // magnets of #4 are shown, none of them the one.
    assert!(tool.hover(canvas, Some(Point::new(380.0, 222.0)), 4.0));
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.target_outlines.len(), 2);
    assert_eq!(overlay.magnets.len(), 4);
    assert_eq!(overlay.magnet, None);
    // Within reach of a magnet of #4, beside it: that magnet is the one a
    // line pressed here would start on, and is marked so.
    assert!(tool.hover(canvas, Some(Point::new(297.0, 222.0)), 4.0));
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.magnets.len(), 4);
    assert_eq!(overlay.magnet, Some(Point::new(300.0, 220.0)));
    // The pointer leaves the canvas.
    assert!(tool.hover(canvas, None, 0.0));
    assert_eq!(tool.overlay(canvas), Overlay::default());

    // The line appears: what it starts from is marked no longer.
    tool.hover(canvas, Some(ON_START), 4.0);
    tool.down(canvas, ON_START, 4.0, false, 1);
    assert_eq!(tool.overlay(canvas).target, None);
    assert!(!tool.hover(canvas, Some(ON_START), 4.0), "a line is begun");
    // Drawn over the diamond #2, that is marked, outline and all; and
    // back over where it started, nothing: a line does not end there.
    tool.drag(ON_CHECK, false);
    tool.follow(canvas);
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.target, Some(Rect::new(80.0, 180.0, 120.0, 80.0)));
    assert_eq!(overlay.target_outlines.len(), 1);
    tool.drag(ON_START + Vec2::new(8.0, 8.0), false);
    tool.follow(canvas);
    assert_eq!(tool.overlay(canvas).target, None);
    // Another tool taken in hand: nothing is marked.
    tool.cancel();
    tool.hover(canvas, Some(ON_START), 4.0);
    assert!(tool.overlay(canvas).target.is_some());
    tool.set_mode(Mode::Select);
    assert_eq!(tool.overlay(canvas).target, None);
}

#[test]
fn the_line_tool_draws_from_shape_to_shape_or_place_to_place() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.set_mode(Mode::Line);
    let line = |tail, head| {
        Some(Gesture::AddLine {
            tail,
            via: Vec::new(),
            head,
        })
    };
    // From on the circle #1 to on #3: attached at both ends, and #3 is
    // marked while the pointer is over it.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(Point::new(100.0, 360.0), false);
    tool.follow(canvas);
    assert_eq!(
        tool.overlay(canvas).target,
        Some(Rect::new(60.0, 330.0, 160.0, 60.0))
    );
    assert_eq!(tool.up(), line(EndPlace::On(1), EndPlace::On(3)));
    // From a shape to where there is nothing: let go there, it has a
    // point there and goes on (the owner's rule, 3 December 2026), and a
    // double click there ends it.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(NOWHERE + Vec2::new(0.3, 0.3), false);
    tool.follow(canvas);
    assert_eq!(tool.overlay(canvas).target, None);
    assert_eq!(tool.up(), None, "it goes on");
    assert!(tool.is_clicking());
    assert_eq!(
        tool.down(canvas, NOWHERE, 4.0, false, 2),
        Down::Asked {
            gesture: line(EndPlace::On(1), EndPlace::Free(NOWHERE)).unwrap(),
            selected: None
        }
    );
    assert_eq!(tool.up(), None);
    // From nothing to a shape: let go on it, it ends there.
    tool.down(canvas, NOWHERE, 4.0, false, 1);
    tool.drag(ON_CHECK, false);
    tool.follow(canvas);
    assert_eq!(tool.up(), line(EndPlace::Free(NOWHERE), EndPlace::On(2)));
    // Dragged about inside the shape it starts on, it is not ended there,
    // since a line does not join a thing to itself: it has a point there,
    // and Escape ends it at that point.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(10.0, 10.0), false);
    tool.follow(canvas);
    assert_eq!(tool.up(), None);
    assert_eq!(
        tool.finish(),
        line(EndPlace::On(1), EndPlace::Free(Point::new(150.0, 90.0)))
    );
    // A press with no drag draws nothing.
    tool.down(canvas, NOWHERE, 4.0, false, 1);
    assert_eq!(tool.up(), None);
    // Another tool in hand gives up a press in progress.
    tool.down(canvas, NOWHERE, 4.0, false, 1);
    tool.set_mode(Mode::Select);
    assert!(!tool.is_pressed());
}

#[test]
fn a_locked_shape_is_chosen_by_a_click_and_not_moved() {
    let mut session = Session::new(flow());
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: vec![1],
            property: "locked".into(),
            value: diagrand_engine::properties::Value::Flag(true),
        })
        .unwrap();
    let canvas = &session.document().canvases[0];
    let mut tool = Tool::default();
    // Chosen, so that it can be unlocked (the owner found it could not
    // be, 4 December 2026).
    assert_eq!(
        tool.down(canvas, ON_START, 4.0, false, 1),
        Down::Held {
            selected: Some(vec![1])
        }
    );
    // A drag from it moves nothing.
    tool.drag(ON_START + Vec2::new(30.0, 20.0), false);
    assert_eq!(tool.trying(), None);
    assert_eq!(tool.up(), None);
    assert_eq!(tool.selection(), [1]);
    // Marked by its outline, with no handles to resize it by.
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.handles, None);
    assert_eq!(overlay.outlines.len(), 1);
    // With the key held it is added to what is chosen, and taken away.
    tool.down(canvas, ON_CHECK, 4.0, false, 1);
    tool.up();
    tool.down(canvas, ON_START, 4.0, true, 1);
    tool.up();
    assert_eq!(tool.selection(), [2, 1]);
    tool.down(canvas, ON_START, 4.0, true, 1);
    tool.up();
    assert_eq!(tool.selection(), [2]);
}

#[test]
fn dragging_moves_what_is_selected_by_whole_points() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.down(canvas, ON_START, 4.0, false, 1);
    // A twitch of the hand is not a drag.
    tool.drag(ON_START + Vec2::new(2.0, 1.0), false);
    assert_eq!(tool.trying(), None);
    assert_eq!(tool.clone().up(), None);
    // Farther is, and what it would come to is known as it goes: to
    // whole points, where it is lined up with nothing.
    tool.drag(ON_START + Vec2::new(30.4, -27.6), false);
    let moved = Gesture::Move {
        graphics: vec![1],
        by: Vec2::new(30.0, -28.0),
    };
    assert_eq!(tool.trying(), Some(moved.clone()));
    assert_eq!(tool.up(), Some(moved));
    assert!(!tool.is_pressed());
    assert_eq!(tool.trying(), None);

    // Several go together, dragged by any one of them.
    tool.down(canvas, ON_CHECK, 4.0, true, 1);
    tool.up();
    tool.down(canvas, ON_CHECK, 4.0, false, 1);
    tool.drag(ON_CHECK + Vec2::new(0.0, 50.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::Move {
            graphics: vec![1, 2],
            by: Vec2::new(0.0, 50.0)
        })
    );
    // Given up, a drag comes to nothing.
    tool.down(canvas, ON_CHECK, 4.0, false, 1);
    tool.drag(ON_CHECK + Vec2::new(90.0, 0.0), false);
    tool.cancel();
    assert_eq!(tool.up(), None);
}

#[test]
fn the_key_keeps_a_drag_straight_and_still_selects() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.down(canvas, ON_START, 4.0, false, 1);
    // Mostly across: across only.
    tool.drag(ON_START + Vec2::new(60.0, 22.0), true);
    assert_eq!(
        tool.trying(),
        Some(Gesture::Move {
            graphics: vec![1],
            by: Vec2::new(60.0, 0.0)
        })
    );
    // Mostly down: down only. And let go of the key, free again.
    tool.drag(ON_START + Vec2::new(-30.0, 80.0), true);
    assert_eq!(
        tool.trying(),
        Some(Gesture::Move {
            graphics: vec![1],
            by: Vec2::new(0.0, 80.0)
        })
    );
    tool.drag(ON_START + Vec2::new(-30.0, 80.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::Move {
            graphics: vec![1],
            by: Vec2::new(-30.0, 80.0)
        })
    );
    // The key held from the start, on a shape already selected: a drag
    // moves it and leaves it selected.
    tool.down(canvas, ON_START, 4.0, true, 1);
    tool.drag(ON_START + Vec2::new(5.0, 40.0), true);
    assert_eq!(
        tool.up(),
        Some(Gesture::Move {
            graphics: vec![1],
            by: Vec2::new(0.0, 40.0)
        })
    );
    assert_eq!(tool.selection(), [1]);
}

#[test]
fn a_handle_resizes_the_one_shape_selected() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // #3 is at (60,330), 160 by 60.
    tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
    tool.up();
    let bounds = Rect::new(60.0, 330.0, 160.0, 60.0);
    assert_eq!(tool.overlay(canvas).handles, Some(bounds));
    // It is marked by its own outline, with no box round it.
    let overlay = tool.overlay(canvas);
    assert!(overlay.boxes.is_empty());
    assert_eq!(overlay.outlines.len(), 1);
    assert!(
        kurbo::Shape::bounding_box(&overlay.outlines[0]).contains(kurbo::Point::new(140.0, 360.0))
    );
    // Its bottom right corner, dragged out.
    let corner = Point::new(220.0, 390.0);
    assert_eq!(
        tool.down(canvas, corner + Vec2::new(2.0, 2.0), 4.0, false, 1),
        Down::Held { selected: None }
    );
    tool.drag(corner + Vec2::new(42.0, 22.0), false);
    let resized = Gesture::Resize {
        graphic: 3,
        bounds: Rect::new(60.0, 330.0, 200.0, 80.0),
    };
    assert_eq!(tool.trying(), Some(resized.clone()));
    assert_eq!(tool.up(), Some(resized));
    // The middle of its left edge moves that edge alone, and stops
    // short of the right one.
    tool.down(canvas, Point::new(60.0, 360.0), 4.0, false, 1);
    tool.drag(Point::new(100.0, 300.0), false);
    assert_eq!(
        tool.trying(),
        Some(Gesture::Resize {
            graphic: 3,
            bounds: Rect::new(100.0, 330.0, 120.0, 60.0)
        })
    );
    tool.drag(Point::new(900.0, 360.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::Resize {
            graphic: 3,
            bounds: Rect::new(219.0, 330.0, 1.0, 60.0)
        })
    );
}

#[test]
fn several_shapes_have_handles_on_the_box_that_holds_them_all() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // The circle #1 at (100,40) 80×80 and the diamond #2 at (80,180)
    // 120×80: the box that holds both is (80,40) 120×220.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.up();
    tool.down(canvas, ON_CHECK, 4.0, true, 1);
    tool.up();
    let around = Rect::new(80.0, 40.0, 120.0, 220.0);
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.handles, Some(around));
    // The box is not drawn: each shape's own outline is.
    assert!(overlay.boxes.is_empty());
    assert_eq!(overlay.outlines.len(), 2);

    // Its bottom right handle, out where neither shape is, dragged
    // farther out: both are to be stretched as the box is.
    let corner = Point::new(200.0, 260.0);
    assert_eq!(
        tool.down(canvas, corner, 4.0, false, 1),
        Down::Held { selected: None }
    );
    assert_eq!(tool.selection(), [1, 2], "the selection is as it was");
    tool.drag(corner + Vec2::new(60.0, 110.0), false);
    let stretched = |to: Rect| {
        Some(Gesture::Stretch {
            graphics: vec![1, 2],
            from: around,
            to,
        })
    };
    assert_eq!(
        tool.trying(),
        stretched(Rect::new(80.0, 40.0, 180.0, 330.0))
    );
    // With the key held, a corner keeps the box the shape it was.
    tool.drag(corner + Vec2::new(60.0, 0.0), true);
    assert_eq!(tool.up(), stretched(Rect::new(80.0, 40.0, 180.0, 330.0)));
    // A handle in the middle of a side moves that side alone.
    let left = Point::new(80.0, 150.0);
    tool.down(canvas, left, 4.0, false, 1);
    tool.drag(left + Vec2::new(-40.0, 25.0), false);
    assert_eq!(tool.up(), stretched(Rect::new(40.0, 40.0, 160.0, 220.0)));

    // A line among them is stretched with them, and a label is not
    // counted: it goes where its line goes. #6 runs down from the
    // diamond to #3, and #9 is its label.
    // (The line is pointed at clear of its label, which lies over it.)
    tool.down(canvas, Point::new(140.0, 268.0), 4.0, true, 1);
    tool.up();
    let on_label = route(canvas.find(6).unwrap(), canvas)
        .unwrap()
        .label_center(0.5, 0.0)
        .unwrap();
    tool.down(canvas, on_label, 2.0, true, 1);
    tool.up();
    assert_eq!(tool.selection(), [1, 2, 6, 9]);
    let overlay = tool.overlay(canvas);
    let all = overlay.handles.unwrap();
    assert_eq!((all.x, all.y, all.width), (80.0, 40.0, 120.0));
    assert!(all.max_y() > 260.0, "the line reaches below the diamond");
    let corner = Point::new(all.max_x(), all.max_y());
    tool.down(canvas, corner, 4.0, false, 1);
    tool.drag(corner + Vec2::new(30.0, 30.0), false);
    assert!(matches!(
        tool.up(),
        Some(Gesture::Stretch { graphics, .. }) if graphics == [1, 2, 6]
    ));
}

#[test]
fn the_key_keeps_a_shape_in_proportion_when_a_corner_is_dragged() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // #3 is at (60,330), 160 by 60: eight to three.
    tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
    tool.up();
    let corner = Point::new(220.0, 390.0);
    // Dragged 80 across and 5 down: half as wide again, so half as
    // tall again, whatever the pointer did down the page.
    tool.down(canvas, corner, 4.0, false, 1);
    tool.drag(corner + Vec2::new(80.0, 5.0), true);
    assert_eq!(
        tool.trying(),
        Some(Gesture::Resize {
            graphic: 3,
            bounds: Rect::new(60.0, 330.0, 240.0, 90.0)
        })
    );
    // Without the key the two sides are free.
    tool.drag(corner + Vec2::new(80.0, 5.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::Resize {
            graphic: 3,
            bounds: Rect::new(60.0, 330.0, 240.0, 65.0)
        })
    );
    // From the top left, the bottom right corner is the one that stays.
    let corner = Point::new(60.0, 330.0);
    tool.down(canvas, corner, 4.0, false, 1);
    tool.drag(corner + Vec2::new(-3.0, -30.0), true);
    assert_eq!(
        tool.up(),
        Some(Gesture::Resize {
            graphic: 3,
            bounds: Rect::new(-20.0, 300.0, 240.0, 90.0)
        })
    );
    // The middle of an edge has one way to go, key or no key.
    let edge = Point::new(220.0, 360.0);
    tool.down(canvas, edge, 4.0, false, 1);
    tool.drag(edge + Vec2::new(40.0, 30.0), true);
    assert_eq!(
        tool.up(),
        Some(Gesture::Resize {
            graphic: 3,
            bounds: Rect::new(60.0, 330.0, 200.0, 60.0)
        })
    );
}

#[test]
fn a_line_is_shown_as_it_runs_and_its_points_are_dragged() {
    let mut session = Session::new(flow());
    // A line of its own, through a point in the middle.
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
    let document = session.document().clone();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.down(canvas, Point::new(350.0, 520.0), 4.0, false, 1);
    tool.up();
    assert_eq!(tool.selection(), [line]);
    // No box: the line itself, and its three points.
    let overlay = tool.overlay(canvas);
    assert!(overlay.boxes.is_empty() && overlay.handles.is_none());
    assert_eq!(overlay.lines.len(), 1);
    assert_eq!(
        overlay.points,
        [
            Point::new(300.0, 500.0),
            Point::new(400.0, 540.0),
            Point::new(500.0, 500.0)
        ]
    );
    // The middle one, dragged; with the key, straight up.
    tool.down(canvas, Point::new(401.0, 541.0), 4.0, false, 1);
    tool.drag(Point::new(431.0, 471.0), false);
    assert_eq!(
        tool.trying(),
        Some(Gesture::MovePoint {
            line,
            point: 1,
            to: Point::new(430.0, 470.0)
        })
    );
    tool.drag(Point::new(431.0, 471.0), true);
    assert_eq!(
        tool.up(),
        Some(Gesture::MovePoint {
            line,
            point: 1,
            to: Point::new(400.0, 470.0)
        })
    );
    // Dragged anywhere else along it, the whole line moves.
    tool.down(canvas, Point::new(350.0, 520.0), 4.0, false, 1);
    tool.drag(Point::new(350.0, 560.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::Move {
            graphics: vec![line],
            by: Vec2::new(0.0, 40.0)
        })
    );

    // A line attached at both ends is caught by its ends, where it
    // meets the shapes: #5 joins the circle to the diamond, and shows
    // from (140,120) to (140,180).
    tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1);
    tool.up();
    assert_eq!(tool.selection(), [5]);
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.lines.len(), 1);
    assert!(overlay.boxes.is_empty());
    assert_eq!(overlay.points.len(), 2);
    assert!(overlay.points[0].distance(Point::new(140.0, 120.0)) < 0.5);
    assert!(overlay.points[1].distance(Point::new(140.0, 180.0)) < 0.5);
}

#[test]
fn an_end_of_a_line_is_dragged_onto_a_shape_or_off_one() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1);
    tool.up();
    let (tail_at, head_at) = (Point::new(140.0, 120.0), Point::new(140.0, 180.0));
    let end = |head, to| Some(Gesture::SetEnd { line: 5, head, to });

    // The head of #5, where it meets the diamond, dragged out to where
    // there is nothing: it is let go there, at a whole point.
    assert_eq!(
        tool.down(canvas, head_at, 4.0, false, 1),
        Down::Held { selected: None }
    );
    assert_eq!(tool.trying(), None, "not before it is dragged");
    tool.drag(Point::new(400.3, 449.6), false);
    assert_eq!(tool.follow(canvas), None);
    assert_eq!(
        tool.trying(),
        end(true, EndPlace::Free(Point::new(400.0, 450.0)))
    );
    assert_eq!(tool.overlay(canvas).target, None);
    // On over #3, at (60,330) 160×60: it would be attached to it, and
    // the shape is marked.
    tool.drag(Point::new(100.0, 360.0), false);
    tool.follow(canvas);
    assert_eq!(
        tool.overlay(canvas).target,
        Some(Rect::new(60.0, 330.0, 160.0, 60.0))
    );
    assert_eq!(tool.up(), end(true, EndPlace::On(3)));
    assert_eq!(tool.overlay(canvas).target, None);

    // The tail dragged into the diamond the head is on is not attached
    // to it: a line does not join a thing to itself.
    tool.down(canvas, tail_at, 4.0, false, 1);
    tool.drag(Point::new(140.0, 220.0), false);
    tool.follow(canvas);
    assert_eq!(
        tool.up(),
        end(false, EndPlace::Free(Point::new(140.0, 220.0)))
    );
    // Nor is an end attached to a label or to another line: here over
    // the label #9 on the line #6.
    let on_label = route(canvas.find(6).unwrap(), canvas)
        .unwrap()
        .label_center(0.5, 0.0)
        .unwrap();
    tool.down(canvas, tail_at, 4.0, false, 1);
    tool.drag(on_label, false);
    tool.follow(canvas);
    assert!(matches!(
        tool.up(),
        Some(Gesture::SetEnd {
            to: EndPlace::Free(_),
            ..
        })
    ));
    // Dragged back over the circle it is on, it stays on it.
    tool.down(canvas, tail_at, 4.0, false, 1);
    tool.drag(ON_START, false);
    tool.follow(canvas);
    assert_eq!(tool.up(), end(false, EndPlace::On(1)));
    // Pressed and let go, an end does nothing.
    tool.down(canvas, head_at, 4.0, false, 1);
    assert_eq!(tool.up(), None);
}

#[test]
fn a_label_is_slid_along_its_line() {
    let document = flow();
    let canvas = &document.canvases[0];
    // Line #6 runs straight down from the diamond to #3: what shows of
    // it is from y = 260 to y = 330, at x = 140. Its label #9 is half
    // way along.
    let routed = route(canvas.find(6).unwrap(), canvas).unwrap();
    let middle = routed.label_center(0.5, 0.0).unwrap();
    let mut tool = Tool::default();
    assert_eq!(
        tool.down(canvas, middle, 2.0, false, 1),
        Down::Held {
            selected: Some(vec![9])
        }
    );
    // It has a box where it is drawn, and nothing to resize it by.
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.boxes.len(), 1);
    assert!(overlay.boxes[0].center().distance(middle) < 0.01);
    assert!(overlay.handles.is_none() && overlay.lines.is_empty());

    // Dragged down the line, and a little to one side, which does not
    // matter: it goes to the place on the line nearest the pointer.
    let length = pieces(&routed.between)
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum::<f64>();
    tool.drag(middle + Vec2::new(9.0, length / 4.0), false);
    assert_eq!(
        tool.trying(),
        Some(Gesture::SlideLabel {
            label: 9,
            position: 0.75
        })
    );
    // Past the end of the line it stops at the end.
    tool.drag(middle + Vec2::new(0.0, 500.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::SlideLabel {
            label: 9,
            position: 1.0
        })
    );
    // Back where it was, nothing comes of it.
    tool.down(canvas, middle, 2.0, false, 1);
    tool.drag(middle + Vec2::new(30.0, 0.2), false);
    assert_eq!(tool.up(), None);

    // With a shape, a label is selected but not moved: it goes where
    // its line goes.
    tool.down(canvas, ON_START, 4.0, true, 1);
    tool.up();
    assert_eq!(tool.selection(), [9, 1]);
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(40.0, 0.0), false);
    assert_eq!(
        tool.up(),
        Some(Gesture::Move {
            graphics: vec![1],
            by: Vec2::new(40.0, 0.0)
        })
    );
}

#[test]
fn the_way_along_a_bent_line_is_measured_along_it() {
    // Three across, then four down: seven in all.
    let along = [
        Point::new(0.0, 0.0),
        Point::new(3.0, 0.0),
        Point::new(3.0, 4.0),
    ];
    assert_eq!(share_along(&along, Point::new(0.0, 0.0)), 0.0);
    assert_eq!(share_along(&along, Point::new(3.0, 4.0)), 1.0);
    assert!((share_along(&along, Point::new(1.5, -9.0)) - 1.5 / 7.0).abs() < 1e-9);
    assert!((share_along(&along, Point::new(8.0, 2.0)) - 5.0 / 7.0).abs() < 1e-9);
    assert_eq!(share_along(&along, Point::new(-5.0, -5.0)), 0.0);
    assert_eq!(share_along(&[], Point::ZERO), 0.0);
}

#[test]
fn a_double_click_on_a_line_asks_for_a_point_there() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // #5 runs straight down at x = 140.
    let down = tool.down(canvas, Point::new(140.4, 150.2), 4.0, false, 2);
    assert_eq!(
        down,
        Down::Asked {
            gesture: Gesture::AddPoint {
                line: 5,
                at: Point::new(140.0, 150.0)
            },
            selected: Some(vec![5])
        }
    );
    // Nothing is held: the next press is a new one.
    assert!(!tool.is_pressed());
    assert_eq!(tool.up(), None);
    // A double click on a shape is to type over its words, and holds
    // nothing either. So is one on a label.
    assert_eq!(
        tool.down(canvas, ON_START, 4.0, false, 2),
        Down::Edit {
            graphic: 1,
            selected: Some(vec![1])
        }
    );
    assert!(!tool.is_pressed());
    let on_label = route(canvas.find(6).unwrap(), canvas)
        .unwrap()
        .label_center(0.5, 0.0)
        .unwrap();
    assert!(matches!(
        tool.down(canvas, on_label, 2.0, false, 2),
        Down::Edit { graphic: 9, .. }
    ));
    // On a group, the words of the shape in it under the pointer, the
    // group staying what is selected (the owner's rule, 3 December 2026).
    assert_eq!(
        tool.down(canvas, Point::new(380.0, 220.0), 4.0, false, 2),
        Down::Edit {
            graphic: 4,
            selected: Some(vec![12])
        }
    );
    tool.up();

    // With the text tool one press is enough, and on nothing it is to
    // type new words there.
    tool.set_mode(Mode::Text);
    assert_eq!(
        tool.down(canvas, ON_CHECK, 4.0, false, 1),
        Down::Edit {
            graphic: 2,
            selected: Some(vec![2])
        }
    );
    assert_eq!(
        tool.down(canvas, NOWHERE, 4.0, false, 1),
        Down::Write { at: NOWHERE }
    );
    // On a line, the words are to be a new label of it (the owner's
    // rule, 3 December 2026): #5 runs from the circle down to the
    // diamond.
    assert!(matches!(
        tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1),
        Down::Label { line: 5, .. }
    ));
    assert!(!tool.is_pressed());
}

#[test]
fn every_handle_is_on_the_edge_it_moves() {
    let bounds = Rect::new(10.0, 20.0, 100.0, 40.0);
    let places: Vec<Point> = Handle::ALL.iter().map(|h| h.place(&bounds)).collect();
    assert_eq!(places[0], Point::new(10.0, 20.0));
    assert_eq!(places[1], Point::new(60.0, 20.0));
    assert_eq!(places[4], Point::new(110.0, 60.0));
    assert_eq!(places[7], Point::new(10.0, 40.0));
    for handle in Handle::ALL {
        let pulled = handle.pulled(&bounds, Vec2::new(6.0, 6.0), false);
        // An edge the handle is on moves; one it is not on stays.
        let moved_left = pulled.x != bounds.x;
        let moved_right = pulled.max_x() != bounds.max_x();
        let moved_top = pulled.y != bounds.y;
        let moved_bottom = pulled.max_y() != bounds.max_y();
        assert_eq!(moved_left, handle.across == -1, "{handle:?}");
        assert_eq!(moved_right, handle.across == 1, "{handle:?}");
        assert_eq!(moved_top, handle.down == -1, "{handle:?}");
        assert_eq!(moved_bottom, handle.down == 1, "{handle:?}");
    }
}

#[test]
fn a_drag_with_the_copying_key_held_copies() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // The circle #1, at (100,40) 80×80, dragged 60 across and 20 down.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.copying(true);
    tool.drag(ON_START + Vec2::new(60.0, 20.0), false);
    let copied = Gesture::Copy {
        graphics: vec![1],
        by: Vec2::new(60.0, 20.0),
    };
    assert_eq!(tool.trying(), Some(copied.clone()));
    // Let go of the key before the pointer, and it is a move after all.
    tool.copying(false);
    tool.drag(ON_START + Vec2::new(60.0, 20.0), false);
    assert!(matches!(tool.trying(), Some(Gesture::Move { .. })));
    tool.copying(true);
    assert_eq!(tool.up(), Some(copied));
}

#[test]
fn a_turned_shape_has_its_handles_where_its_corners_are() {
    // #3, 160 by 60 at (60,330), turned a quarter clockwise about its
    // middle (140,360): its top left corner is now at (170,280), its right
    // side's middle at (140,440) and its left side's at (140,280).
    let mut session = Session::new(flow());
    session
        .apply(&Command::Set {
            canvas: 0,
            graphics: vec![3],
            property: "rotation".to_owned(),
            value: diagrand_engine::properties::Value::Number(90.0),
        })
        .unwrap();
    let document = session.document().clone();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
    tool.up();
    assert_eq!(tool.selection(), [3]);
    let overlay = tool.overlay(canvas);
    let bounds = overlay.handles.expect("it has handles");
    let corner = overlay.handles_turn * Handle::ALL[0].place(&bounds);
    assert!(
        corner.distance(Point::new(170.0, 280.0)) < 1e-9,
        "{corner:?}"
    );

    // Pressed there, that corner is what is held: a drag resizes.
    tool.down(canvas, Point::new(171.0, 281.0), 4.0, false, 1);
    tool.drag(Point::new(171.0, 261.0), false);
    assert!(
        matches!(tool.trying(), Some(Gesture::Resize { graphic: 3, .. })),
        "{:?}",
        tool.trying()
    );
    tool.cancel();

    // The right side's handle, dragged 20 down the page, which is along
    // the shape's own width: it is 20 wider, and its left side stays.
    tool.down(canvas, Point::new(140.0, 440.0), 4.0, false, 1);
    tool.drag(Point::new(140.0, 460.0), false);
    let Some(Gesture::Resize { graphic: 3, bounds }) = tool.up() else {
        panic!("not resized");
    };
    assert_eq!((bounds.width, bounds.height), (180.0, 60.0));
    let turned = Frame {
        bounds,
        rotation: 90.0,
        flipped_horizontally: false,
        flipped_vertically: false,
    };
    let left = turned.to_canvas() * Handle::at_side(-1, 0).place(&bounds);
    assert!(left.distance(Point::new(140.0, 280.0)) < 1e-9, "{left:?}");
}

#[test]
fn a_shape_moved_near_others_is_lined_up_with_them() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // The circle #1, the diamond #2 and #3 share a middle at x = 140. The
    // circle dragged a little off it, and down, comes back onto it, and a
    // guide shows the line.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(3.0, 50.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved: {:?}", tool.trying());
    };
    assert_eq!(by.x, 0.0, "{by:?}");
    let guides = tool.overlay(canvas).guides;
    assert!(
        guides
            .iter()
            .any(|guide| guide.p0.x == 140.0 && guide.p1.x == 140.0),
        "{guides:?}"
    );
    // Out of reach, it goes where it is dragged.
    tool.drag(ON_START + Vec2::new(30.0, 50.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved");
    };
    assert_eq!(by.x, 30.0);
    tool.cancel();

    // With the key that keeps a drag straight, only the way it moves is
    // lined up: dragged down, it stays where it is across.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(1.0, 50.0), true);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved");
    };
    assert_eq!(by.x, 0.0);
    tool.cancel();

    // With the smart guides off it goes where it is dragged, and nothing
    // is shown.
    tool.set_smart_guides(false);
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(3.0, 50.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved");
    };
    assert_eq!(by, Vec2::new(3.0, 50.0));
    assert!(tool.overlay(canvas).guides.is_empty());
    tool.cancel();
    tool.set_smart_guides(true);

    // **Where the canvas snaps to its grid, a guide within reach still
    // wins** (the owner's rule, 5 December 2026; until then the grid came
    // first and there were no guides), and the way no guide is met the
    // grid has it: across it comes onto the others' middle, and down,
    // where it is near nothing, onto the grid of 10.
    let document = snapping();
    let canvas = &document.canvases[0];
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(3.0, 47.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved");
    };
    assert_eq!(by, Vec2::new(0.0, 50.0));
    let guides = tool.overlay(canvas).guides;
    assert!(
        guides
            .iter()
            .any(|guide| guide.p0.x == 140.0 && guide.p1.x == 140.0),
        "{guides:?}"
    );
    // And with the guides off the grid has both ways.
    tool.cancel();
    tool.set_smart_guides(false);
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(13.0, 47.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved");
    };
    assert_eq!(by, Vec2::new(10.0, 50.0));
    assert!(tool.overlay(canvas).guides.is_empty());
}

#[test]
fn a_shape_moved_to_an_even_gap_is_held_there() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // Down the middle: the circle #1 ends at 120, the diamond #2 runs
    // from 180 to 260 and #3 begins at 330. The diamond and #3 are 70
    // apart. The circle dragged up 8 is 68 from the diamond: 2 more and
    // the two gaps are the same, and a line runs along each.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(0.0, -8.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved: {:?}", tool.trying());
    };
    assert_eq!(by, Vec2::new(0.0, -10.0));
    // (A third of the way across the circle, and not through its middle,
    // which the line through the three middles runs down.)
    let third = 100.0 + 80.0 / 3.0;
    let guides = tool.overlay(canvas).measures;
    for (from, to) in [(110.0, 180.0), (260.0, 330.0)] {
        assert!(
            guides.contains(&kurbo::Line::new((third, from), (third, to))),
            "{from} to {to}: {guides:?}"
        );
    }
    tool.cancel();

    // Across: the diamond ends at 200 and the group #12 begins at 300,
    // 100 apart, both level with a circle put at y = 190. The circle, 80
    // wide, dragged to 212 across is 12 from the one and 8 from the
    // other: 2 back and it is 10 from each.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(112.0, 150.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved: {:?}", tool.trying());
    };
    assert_eq!(by, Vec2::new(110.0, 150.0));
    let guides = tool.overlay(canvas).measures;
    for (from, to) in [(200.0, 210.0), (290.0, 300.0)] {
        assert!(
            guides.contains(&kurbo::Line::new((from, 230.0), (to, 230.0))),
            "{from} to {to}: {guides:?}"
        );
    }
    // Out of reach of an even gap, it stays where it is dragged.
    tool.drag(ON_START + Vec2::new(105.0, 150.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved");
    };
    assert_eq!(by.x, 105.0);
}

#[test]
fn an_edge_dragged_to_anothers_size_is_held_there() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // #3 is at (60,330), 160 by 60. The circle and the diamond are 80
    // tall. Its bottom dragged down 18 makes it 78 tall, near no other
    // edge: 2 more and it is as tall as they are.
    tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
    tool.up();
    tool.down(canvas, Point::new(140.0, 390.0), 4.0, false, 1);
    tool.drag(Point::new(140.0, 408.0), false);
    let Some(Gesture::Resize { graphic: 3, bounds }) = tool.trying() else {
        panic!("not resized: {:?}", tool.trying());
    };
    assert_eq!((bounds.y, bounds.height), (330.0, 80.0), "{bounds:?}");
    // A line down the side of each, a little way off: its own, and the
    // nearer of the two it is now as tall as, the diamond, from 180 to
    // 260.
    let guides = tool.overlay(canvas).measures;
    let down = |from: f64, to: f64| {
        guides
            .iter()
            .any(|guide| guide.p0.x == guide.p1.x && guide.p0.y == from && guide.p1.y == to)
    };
    assert!(down(330.0, 410.0) && down(180.0, 260.0), "{guides:?}");
    assert_eq!(guides.len(), 2, "{guides:?}");
    // Far from any other's size, it is as tall as it is dragged.
    tool.drag(Point::new(140.0, 440.0), false);
    let Some(Gesture::Resize { bounds, .. }) = tool.trying() else {
        panic!("not resized");
    };
    assert_eq!(bounds.height, 110.0);
    assert!(tool.overlay(canvas).measures.is_empty());
}

#[test]
fn what_is_in_hand_is_lined_up_with_what_is_round_it() {
    let shows_nothing = |tool: &Tool, canvas: &Canvas| {
        let overlay = tool.overlay(canvas);
        overlay.guides.is_empty() && overlay.measures.is_empty()
    };
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.set_placing_size(Some((80.0, 80.0)));
    tool.set_mode(Mode::Place);
    let placed = |x: f64, y: f64| {
        Some(Gesture::Place {
            at: Point::new(x, y),
        })
    };
    // Held between the diamond and the group, its corner at (212,188):
    // 2 down and its top is level with the group's, and 2 back and it is
    // as far from the one as from the other.
    assert_eq!(
        tool.place_at(canvas, Point::new(252.0, 228.0), 5.0),
        placed(210.0, 190.0)
    );
    // The two gaps are shown as gaps, and the tops that meet as a line
    // through them.
    let overlay = tool.overlay(canvas);
    for (from, to) in [(200.0, 210.0), (290.0, 300.0)] {
        assert!(
            overlay
                .measures
                .contains(&kurbo::Line::new((from, 230.0), (to, 230.0))),
            "{from} to {to}: {:?}",
            overlay.measures
        );
    }
    assert!(
        overlay
            .guides
            .iter()
            .any(|guide| guide.p0.y == 190.0 && guide.p1.y == 190.0),
        "{:?}",
        overlay.guides
    );
    // Over a shape, whose place it would take, it is lined up with
    // nothing: its middle is where the pointer is.
    assert_eq!(tool.place_at(canvas, ON_CHECK, 5.0), placed(100.0, 180.0));
    assert!(shows_nothing(&tool, canvas));
    // Nor over a line, which it would go into: #7 runs level at y = 220.
    assert_eq!(
        tool.place_at(canvas, Point::new(252.0, 222.0), 5.0),
        placed(212.0, 182.0)
    );
    assert!(shows_nothing(&tool, canvas));
    // Shown nowhere, it is lined up with nothing.
    tool.place_at(canvas, Point::new(252.0, 228.0), 5.0);
    tool.place_nowhere();
    assert!(shows_nothing(&tool, canvas));
    // And with the guides off it goes where the pointer is.
    tool.set_smart_guides(false);
    assert_eq!(
        tool.place_at(canvas, Point::new(252.0, 228.0), 5.0),
        placed(212.0, 188.0)
    );
    assert!(shows_nothing(&tool, canvas));
}

#[test]
fn an_edge_dragged_near_another_shape_is_lined_up_with_it() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // #3 is at (60,330), 160 by 60: its right edge is at 220. The diamond
    // #2 above it ends at 200.
    tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
    tool.up();
    tool.down(canvas, Point::new(220.0, 360.0), 4.0, false, 1);
    tool.drag(Point::new(202.0, 360.0), false);
    let Some(Gesture::Resize { graphic: 3, bounds }) = tool.trying() else {
        panic!("not resized: {:?}", tool.trying());
    };
    assert_eq!(bounds.max_x(), 200.0, "{bounds:?}");
    let guides = tool.overlay(canvas).guides;
    assert!(
        guides
            .iter()
            .any(|guide| guide.p0.x == 200.0 && guide.p1.x == 200.0),
        "{guides:?}"
    );
    // Nowhere near another's edge, it goes where it is dragged.
    tool.drag(Point::new(250.0, 360.0), false);
    let Some(Gesture::Resize { bounds, .. }) = tool.trying() else {
        panic!("not resized");
    };
    assert_eq!(bounds.max_x(), 250.0);
    assert!(tool.overlay(canvas).guides.is_empty());
}

#[test]
fn a_shape_moved_near_a_ruler_guide_is_lined_up_with_it() {
    let mut document = flow();
    // A guide up and down at x = 103, near the circle #1's left at 100.
    std::sync::Arc::make_mut(&mut document.canvases[0]).vertical_guides = vec![103.0];
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    // Dragged 2 across, its left is 1 from the guide and its middle 2
    // from the others' middles: the guide is nearer, and wins.
    tool.down(canvas, ON_START, 4.0, false, 1);
    tool.drag(ON_START + Vec2::new(2.0, 50.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved");
    };
    assert_eq!(by.x, 3.0);
    let guides = tool.overlay(canvas).guides;
    assert!(guides.iter().any(|guide| guide.p0.x == 103.0), "{guides:?}");
}

#[test]
fn an_end_of_a_line_goes_onto_the_magnet_near_it() {
    let document = flow();
    let canvas = &document.canvases[0];
    // #4, at (300,190) 160×60, has four magnets, met where lines meet
    // them: 1 at the foot (380,250), 2 at the top (380,190), 3 at the
    // right (460,220), 4 at the left (300,220).
    let mut tool = Tool::default();
    tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1);
    tool.up();
    // The head of #5 dragged to within reach of the left magnet: it would
    // go on that magnet, the magnets of #4 are shown and that one marked.
    tool.down(canvas, Point::new(140.0, 180.0), 4.0, false, 1);
    tool.drag(Point::new(303.0, 222.0), false);
    tool.follow(canvas);
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.magnets.len(), 4, "{overlay:?}");
    assert!(
        overlay
            .magnet
            .is_some_and(|at| at.distance(Point::new(300.0, 220.0)) < 0.5),
        "{overlay:?}"
    );
    assert_eq!(
        tool.up(),
        Some(Gesture::SetEnd {
            line: 5,
            head: true,
            to: EndPlace::Magnet(4, 4)
        })
    );
    // Over the middle of #4, far from any magnet, it goes on the shape.
    tool.down(canvas, Point::new(140.0, 180.0), 4.0, false, 1);
    tool.drag(Point::new(380.0, 222.0), false);
    tool.follow(canvas);
    assert!(tool.overlay(canvas).magnet.is_none());
    assert!(matches!(
        tool.up(),
        Some(Gesture::SetEnd {
            to: EndPlace::On(_),
            ..
        })
    ));

    // The line tool, dragged from nothing to the right magnet.
    tool.set_mode(Mode::Line);
    tool.down(canvas, Point::new(600.0, 300.0), 4.0, false, 1);
    tool.drag(Point::new(462.0, 218.0), false);
    tool.follow(canvas);
    assert!(tool.overlay(canvas).magnet.is_some());
    assert!(matches!(
        tool.up(),
        Some(Gesture::AddLine {
            head: EndPlace::Magnet(4, 3),
            ..
        })
    ));
}

#[test]
fn the_magnet_tool_adds_moves_and_takes_away_magnets() {
    let document = flow();
    let canvas = &document.canvases[0];
    let mut tool = Tool::default();
    tool.set_mode(Mode::Magnet);
    // Every magnet on the canvas shows while it is in hand: #4 has four.
    assert_eq!(tool.overlay(canvas).magnets.len(), 4);
    // A click on #3 gives it a magnet there.
    tool.down(canvas, Point::new(200.0, 340.0), 4.0, false, 1);
    assert_eq!(
        tool.up(),
        Some(Gesture::AddMagnet {
            on: 3,
            at: Point::new(200.0, 340.0)
        })
    );
    // A click on nothing does nothing: there are no magnets but a
    // shape's or a group's.
    tool.down(canvas, Point::new(600.4, 500.2), 4.0, false, 1);
    assert_eq!(tool.up(), None);
    // A magnet of #4, the left one at (300,220), dragged: it moves, and
    // shows where it is going.
    tool.down(canvas, Point::new(301.0, 221.0), 4.0, false, 1);
    tool.drag(Point::new(311.0, 241.0), false);
    assert_eq!(tool.overlay(canvas).magnet, Some(Point::new(310.0, 240.0)));
    assert_eq!(
        tool.up(),
        Some(Gesture::MoveMagnet {
            graphic: 4,
            magnet: 4,
            to: Point::new(310.0, 240.0)
        })
    );
    // Clicked, it does nothing; clicked with Option (Alt), it goes.
    tool.down(canvas, Point::new(301.0, 221.0), 4.0, false, 1);
    assert_eq!(tool.up(), None);
    tool.down(canvas, Point::new(301.0, 221.0), 4.0, false, 1);
    tool.copying(true);
    assert_eq!(
        tool.up(),
        Some(Gesture::DeleteMagnet {
            graphic: 4,
            magnet: 4
        })
    );
}

#[test]
fn points_of_a_line_are_chosen_by_pressing_them() {
    // A free line through two points on its way.
    let mut session = Session::new(flow());
    let report = session
        .apply(&Command::DrawLine {
            canvas: 0,
            tail: EndPlace::Free(Point::new(500.0, 400.0)),
            via: vec![Point::new(560.0, 400.0), Point::new(560.0, 460.0)],
            head: EndPlace::Free(Point::new(620.0, 460.0)),
        })
        .unwrap();
    let line = report.changes[0].graphic.unwrap();
    let canvas = &session.document().canvases[0];
    let mut tool = Tool::default();
    tool.set_selection(vec![line]);
    // Pressed and let go, a point between the ends is chosen, and drawn
    // filled.
    tool.down(canvas, Point::new(560.0, 401.0), 4.0, false, 1);
    assert_eq!(
        tool.up(),
        Some(Gesture::ChoosePoints {
            line,
            points: vec![1]
        })
    );
    assert_eq!(tool.overlay(canvas).chosen, [Point::new(560.0, 400.0)]);
    // With the adding key, another is added, and pressed again, taken out.
    tool.down(canvas, Point::new(560.0, 459.0), 4.0, true, 1);
    assert_eq!(
        tool.up(),
        Some(Gesture::ChoosePoints {
            line,
            points: vec![1, 2]
        })
    );
    tool.down(canvas, Point::new(560.0, 401.0), 4.0, true, 1);
    assert_eq!(
        tool.up(),
        Some(Gesture::ChoosePoints {
            line,
            points: vec![2]
        })
    );
    // An end is not chosen: pressed and let go, it does nothing.
    tool.down(canvas, Point::new(500.0, 400.0), 4.0, false, 1);
    assert_eq!(tool.up(), None);
    // Dragged, a point is moved, as it always was.
    tool.down(canvas, Point::new(560.0, 459.0), 4.0, false, 1);
    tool.drag(Point::new(580.0, 470.0), false);
    assert!(matches!(
        tool.up(),
        Some(Gesture::MovePoint { point: 2, .. })
    ));
}

#[test]
fn what_is_in_hand_is_placed_by_its_middle_on_the_grid_or_on_whole_points() {
    let free = flow();
    let snapped = snapping();
    let mut tool = Tool::default();
    // Nothing in hand, or another tool: nothing to place.
    assert_eq!(tool.place_at(&free.canvases[0], NOWHERE, 5.0), None);
    tool.set_placing_size(Some((100.0, 60.0)));
    assert_eq!(tool.place_at(&free.canvases[0], NOWHERE, 5.0), None);
    tool.set_mode(Mode::Place);
    // Its middle where the pointer is, its corner on a whole point.
    assert_eq!(
        tool.place_at(&free.canvases[0], Point::new(503.4, 398.2), 5.0),
        Some(Gesture::Place {
            at: Point::new(453.0, 368.0)
        })
    );
    // Where the canvas snaps, its corner on the grid of 10.
    assert_eq!(
        tool.place_at(&snapped.canvases[0], Point::new(503.4, 398.2), 5.0),
        Some(Gesture::Place {
            at: Point::new(450.0, 370.0)
        })
    );
    // A press with it in hand chooses nothing and holds nothing, even on
    // a shape: it is put down when the pointer is let go.
    let down = tool.down(&free.canvases[0], ON_START, 4.0, false, 1);
    assert_eq!(down, Down::Held { selected: None });
    assert!(!tool.is_pressed());
    assert_eq!(tool.up(), None);
    tool.set_placing_size(None);
    assert_eq!(tool.place_at(&free.canvases[0], NOWHERE, 5.0), None);
}

/// A document of boxes, each at a place and of a size: `#1`, `#2` and so
/// on in the order given.
fn boxes(at: &[(f64, f64, f64, f64)]) -> Document {
    let mut session = Session::new(Document::new());
    for &(x, y, width, height) in at {
        session
            .apply(&Command::AddShape {
                canvas: 0,
                shape: "Rectangle".to_owned(),
                bounds: Rect::new(x, y, width, height),
                name: None,
                text: None,
            })
            .unwrap();
    }
    Document::clone(session.document())
}

#[test]
fn everything_a_moved_shape_is_lined_up_with_is_shown() {
    // Three boxes in a row, their tops level; the middle one is 50 from
    // the first and 70 from the last. Dragged 8 across and 2 down, it
    // comes back level and to where it is 60 from each.
    let row = boxes(&[
        (100.0, 100.0, 100.0, 60.0),
        (250.0, 100.0, 100.0, 60.0),
        (420.0, 100.0, 100.0, 60.0),
    ]);
    let canvas = &row.canvases[0];
    let mut tool = Tool::default();
    tool.down(canvas, Point::new(300.0, 130.0), 5.0, false, 1);
    tool.drag(Point::new(308.0, 132.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved: {:?}", tool.trying());
    };
    assert_eq!(by, Vec2::new(10.0, 0.0));
    let overlay = tool.overlay(canvas);
    // **A gap line and an edge line at once** (the owner found them
    // together "more rarely than I expect", 5 December 2026). The two
    // gaps, through the middle of the box:
    assert_eq!(
        overlay.measures,
        [
            kurbo::Line::new((200.0, 130.0), (260.0, 130.0)),
            kurbo::Line::new((360.0, 130.0), (420.0, 130.0)),
        ]
    );
    // And its top and its bottom, each a line **through all three** and
    // not to one of them alone; its middle is not drawn besides, both its
    // edges being met.
    assert_eq!(
        overlay.guides,
        [
            kurbo::Line::new((100.0, 100.0), (520.0, 100.0)),
            kurbo::Line::new((100.0, 160.0), (520.0, 160.0)),
        ]
    );
    tool.cancel();

    // **Dragged straight, with the key held, what it is level with still
    // shows**: it is not brought level, having no way to go, but it is
    // level, and the lines say what is so.
    tool.down(canvas, Point::new(300.0, 130.0), 5.0, false, 1);
    tool.drag(Point::new(308.0, 131.0), true);
    let overlay = tool.overlay(canvas);
    assert_eq!(overlay.measures.len(), 2, "{:?}", overlay.measures);
    assert_eq!(overlay.guides.len(), 2, "{:?}", overlay.guides);
}

#[test]
fn what_a_moved_shape_lies_over_does_not_come_between_it_and_its_neighbors() {
    // The same row, with two boxes of a row below that reach 10 points up
    // into it, and a box behind all of it. None of them is beside the box
    // being moved: the first and the last of its own row still are, and
    // it comes to rest as far from each.
    let crowded = boxes(&[
        (100.0, 100.0, 100.0, 60.0),
        (250.0, 100.0, 100.0, 60.0),
        (420.0, 100.0, 100.0, 60.0),
        (180.0, 150.0, 100.0, 60.0),
        (330.0, 150.0, 100.0, 60.0),
    ]);
    let canvas = &crowded.canvases[0];
    let mut tool = Tool::default();
    tool.down(canvas, Point::new(300.0, 110.0), 5.0, false, 1);
    tool.drag(Point::new(308.0, 112.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved: {:?}", tool.trying());
    };
    assert_eq!(by, Vec2::new(10.0, 0.0));
    assert_eq!(
        tool.overlay(canvas).measures,
        [
            kurbo::Line::new((200.0, 130.0), (260.0, 130.0)),
            kurbo::Line::new((360.0, 130.0), (420.0, 130.0)),
        ]
    );
}

#[test]
fn a_gap_line_keeps_clear_of_a_line_through_the_middle() {
    // A column of three of different widths about one middle, x = 150:
    // the second is 40 from the first and 80 from the third. Dragged down
    // 18, it comes to where it is 60 from each.
    let column = boxes(&[
        (100.0, 100.0, 100.0, 60.0),
        (90.0, 200.0, 120.0, 60.0),
        (70.0, 340.0, 160.0, 60.0),
    ]);
    let canvas = &column.canvases[0];
    let mut tool = Tool::default();
    tool.down(canvas, Point::new(150.0, 230.0), 5.0, false, 1);
    tool.drag(Point::new(150.0, 248.0), false);
    let Some(Gesture::Move { by, .. }) = tool.trying() else {
        panic!("not moved: {:?}", tool.trying());
    };
    assert_eq!(by, Vec2::new(0.0, 20.0));
    let overlay = tool.overlay(canvas);
    // The line through the middles runs down x = 150, through all three.
    assert_eq!(
        overlay.guides,
        [kurbo::Line::new((150.0, 100.0), (150.0, 400.0))]
    );
    // So the gaps are shown a third of the way across the box, at 130,
    // where the one does not hide the other.
    assert_eq!(
        overlay.measures,
        [
            kurbo::Line::new((130.0, 160.0), (130.0, 220.0)),
            kurbo::Line::new((130.0, 280.0), (130.0, 340.0)),
        ]
    );
}

#[test]
fn a_shape_brought_back_to_where_it_started_has_its_handles_again() {
    let row = boxes(&[
        (100.0, 100.0, 100.0, 60.0),
        (250.0, 100.0, 100.0, 60.0),
        (420.0, 100.0, 100.0, 60.0),
    ]);
    let canvas = &row.canvases[0];
    let on = Point::new(300.0, 130.0);
    let mut tool = Tool::default();
    // Pressed and not yet dragged, it is selected and has its handles.
    tool.down(canvas, on, 5.0, false, 1);
    tool.drag(on + Vec2::new(2.0, 1.0), false);
    let overlay = tool.overlay(canvas);
    assert!(overlay.handles.is_some());
    // No lines for a press that has not been a drag: choosing a shape
    // draws none.
    assert!(overlay.guides.is_empty() && overlay.measures.is_empty());
    assert_eq!(tool.trying(), None);
    // Dragged, it has none.
    tool.drag(on + Vec2::new(30.0, 20.0), false);
    assert!(tool.overlay(canvas).handles.is_none());
    assert!(tool.trying().is_some());
    // **Brought back to within a few pixels of where it was picked up,
    // it is back where it started, and its handles say so**: it is moved
    // nowhere, and let go there nothing is done. This is meant (the
    // owner, 5 December 2026: "the handles mean 'This object is back
    // where it started from'. I'm OK with that"), and it is not for the
    // guides to change: where it started is most often where it is level
    // with its neighbors, which is why it can look like their doing.
    tool.drag(on + Vec2::new(3.0, 2.0), false);
    let overlay = tool.overlay(canvas);
    assert!(overlay.handles.is_some());
    assert_eq!(tool.trying(), None);
    // **What it is lined up with there is shown too, until it is let
    // go** (the owner's wish, the same evening): its top and its bottom,
    // level with the others'. Its gaps, 50 and 70, are not even, and no
    // gap is shown.
    assert_eq!(
        overlay.guides,
        [
            kurbo::Line::new((100.0, 100.0), (520.0, 100.0)),
            kurbo::Line::new((100.0, 160.0), (520.0, 160.0)),
        ]
    );
    assert!(overlay.measures.is_empty());
    // Not with the guides turned off.
    tool.set_smart_guides(false);
    tool.down(canvas, on, 5.0, false, 1);
    tool.drag(on + Vec2::new(30.0, 20.0), false);
    tool.drag(on + Vec2::new(3.0, 2.0), false);
    assert!(tool.overlay(canvas).guides.is_empty());
    tool.cancel();
    tool.set_smart_guides(true);
    // Let go there, nothing is done, and nothing is shown any more.
    tool.down(canvas, on, 5.0, false, 1);
    tool.drag(on + Vec2::new(30.0, 20.0), false);
    tool.drag(on + Vec2::new(3.0, 2.0), false);
    assert_eq!(tool.up(), None);
    let overlay = tool.overlay(canvas);
    assert!(overlay.guides.is_empty() && overlay.measures.is_empty());
}
