//! The Magnet tool (`m`), after OmniGraffle's: a click on a shape (or a
//! group) gives it a magnet there, and a click on nothing places a
//! stand-alone magnet, a point lines attach to; a magnet is dragged to move
//! it, and taken away by a click with Option held (Alt elsewhere). While it
//! is in hand every magnet on the canvas shows.

use super::*;

/// What the Magnet tool's press is doing.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Press {
    /// Holding a magnet of a graphic, counting from 1, which was at a place.
    Holding {
        graphic: i64,
        magnet: i64,
        was: Point,
    },
    /// Pressed elsewhere: on a graphic, or on nothing.
    Adding { on: Option<i64> },
}

/// The pointer goes down with the Magnet tool in hand.
pub(super) fn down(pointer: &Pointer, canvas: &Canvas, point: Point) -> Press {
    match magnet_near(canvas, point, &[], magnet_reach(pointer)) {
        Some((graphic, magnet, was)) => Press::Holding {
            graphic,
            magnet,
            was,
        },
        None => Press::Adding {
            on: joint_at(canvas, point, &[]),
        },
    }
}

/// Where a magnet held is being dragged to: by as much as the pointer has
/// moved, on the grid where the canvas snaps.
fn dragged_to(was: Point, pointer: &Pointer) -> Point {
    pointer.snapped(was + (pointer.to - pointer.from))
}

/// What the press would come to if the pointer were let go now, dragged.
pub(super) fn trying(press: &Press, pointer: &Pointer) -> Option<Gesture> {
    match press {
        Press::Holding {
            graphic,
            magnet,
            was,
        } => pointer.dragged().map(|_| Gesture::MoveMagnet {
            graphic: *graphic,
            magnet: *magnet,
            to: dragged_to(*was, pointer),
        }),
        Press::Adding { .. } => None,
    }
}

/// What the press comes to when the pointer is let go.
pub(super) fn up(press: &Press, pointer: &Pointer) -> Option<Gesture> {
    if pointer.dragged().is_some() {
        return trying(press, pointer);
    }
    match press {
        // A click with Option takes it away; without, does nothing.
        Press::Holding {
            graphic, magnet, ..
        } => pointer.copy.then_some(Gesture::DeleteMagnet {
            graphic: *graphic,
            magnet: *magnet,
        }),
        Press::Adding { on } => Some(Gesture::AddMagnet {
            on: *on,
            at: pointer.snapped(pointer.from),
        }),
    }
}

/// What the tool shows: every magnet on the canvas, and the one held where
/// it is dragged to.
pub(super) fn overlay(
    overlay: &mut Overlay,
    press: Option<&Press>,
    pointer: &Pointer,
    canvas: &Canvas,
) {
    overlay.magnets = magnets_on(canvas);
    if let Some(Press::Holding { was, .. }) = press {
        overlay.magnet = Some(match pointer.dragged() {
            Some(_) => dragged_to(*was, pointer),
            None => *was,
        });
    }
}
