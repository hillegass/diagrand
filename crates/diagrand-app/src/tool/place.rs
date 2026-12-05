//! Placing: something of a known size, in hand, is put where the pointer
//! is. A piece of a stencil is such a thing. The tool knows only its
//! size: what it is, and the command that puts it there, are the
//! window's.

use super::*;

/// Where the top left corner of something of a size goes when its middle
/// is put at a point: on the grid where the canvas snaps, and otherwise
/// on whole points.
pub(super) fn at(size: (f64, f64), point: Point, grid: Option<f64>) -> Gesture {
    Gesture::Place {
        at: Point::new(
            settled(point.x - size.0 / 2.0, grid),
            settled(point.y - size.1 / 2.0, grid),
        ),
    }
}
