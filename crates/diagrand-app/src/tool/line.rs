//! The line tool: a new line, by dragging from where it starts to where it
//! ends. An end that is on a shape is attached to it.

use super::*;

/// A line being drawn: where it starts, and what the pointer is over that
/// its head could be attached to.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Press {
    from: EndPlace,
    over: Option<i64>,
}

/// The pointer goes down with the line tool in hand: on a shape, which the
/// line then starts from, or at a place.
pub(super) fn down(pointer: &Pointer, canvas: &Canvas, point: Point) -> Press {
    let from = match joint_at(canvas, point, &[]) {
        Some(target) => EndPlace::On(target),
        None => EndPlace::Free(pointer.snapped(point)),
    };
    Press { from, over: None }
}

impl Press {
    /// Finds what the pointer is over that the line could end on.
    pub(super) fn follow(&mut self, pointer: &Pointer, canvas: &Canvas) {
        // Not what it starts on: a line does not join a thing to itself.
        let but = match self.from {
            EndPlace::On(target) => vec![target],
            EndPlace::Free(_) => Vec::new(),
        };
        self.over = pointer
            .dragged()
            .and_then(|_| joint_at(canvas, pointer.to, &but));
    }

    /// What the press would come to if the pointer were let go now.
    pub(super) fn trying(&self, pointer: &Pointer) -> Option<Gesture> {
        let head = match self.over {
            Some(target) => EndPlace::On(target),
            None => EndPlace::Free(pointer.snapped(pointer.to)),
        };
        (head != self.from).then_some(Gesture::AddLine {
            tail: self.from,
            head,
        })
    }

    /// What the line would end on.
    pub(super) fn over(&self) -> Option<i64> {
        self.over
    }
}
