//! Placing: something of a known size, in hand, is put where the pointer
//! is. A piece of a stencil is such a thing. The tool knows only its
//! size: what it is, and the command that puts it there, are the
//! window's.

use super::guides::{Guides, Shown};
use super::*;

/// What something put down with its middle at a point would be put on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Under {
    /// A shape, a group or a table, whose place it would take.
    Thing(i64),
    /// A line, which it would go into.
    Line(i64),
    Nothing,
}

/// What is under the middle of something being put down: a shape, a group
/// or a table exactly there, the frontmost; or else a line within `reach`,
/// a line being thin, the nearest the front. A label is not a thing to
/// put anything on, but the line under it is.
pub(crate) fn under(canvas: &Canvas, middle: Point, reach: f64) -> Under {
    let is_label = |graphic: &Graphic| {
        graphic
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some())
    };
    let thing = hit(canvas, middle, 0.0)
        .and_then(|id| canvas.find(id))
        .filter(|on| on.as_line().is_none() && !is_label(on));
    if let Some(thing) = thing {
        return Under::Thing(thing.id);
    }
    hits(canvas, middle, reach, false)
        .into_iter()
        .find(|id| canvas.find(*id).is_some_and(|on| on.as_line().is_some()))
        .map_or(Under::Nothing, Under::Line)
}

/// Where the top left corner of something of a size goes when its middle
/// is put at a point, and the lines that show what it has been lined up
/// with: on whole points; then, each way, onto what the smart guides find
/// within reach, if they are given; and the way they find nothing, onto
/// the grid where the canvas snaps.
pub(super) fn at(
    size: (f64, f64),
    point: Point,
    grid: Option<f64>,
    guides: Option<(&Guides, f64)>,
) -> (Gesture, Shown) {
    let corner = Point::new(point.x - size.0 / 2.0, point.y - size.1 / 2.0);
    let boxed = |at: Point| Rect::new(at.x, at.y, size.0, size.1);
    let mut at = Point::new(settled(corner.x, None), settled(corner.y, None));
    let met = guides.map(|(guides, reach)| guides.meet(&boxed(at), reach, (true, true)));
    let ways = met.as_ref().map_or((false, false), |met| met.ways);
    if let Some(met) = &met {
        at += met.by;
    }
    if !ways.0 {
        at.x = settled(corner.x, grid);
    }
    if !ways.1 {
        at.y = settled(corner.y, grid);
    }
    let lines = guides
        .map(|(guides, _)| guides.shown(&boxed(at)))
        .unwrap_or_default();
    (Gesture::Place { at }, lines)
}
