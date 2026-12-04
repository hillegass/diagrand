//! The line tool: a new line, drawn a point at a time. Clicked or dragged
//! from where it starts, it goes on: each click after that is a point it
//! passes through, and so is each place a drag is let go where there is no
//! shape; a double click ends it there (the owner's rule, 3 December 2026:
//! a line ends on the background only by a double click). Let go on a
//! shape, or clicked on one, it ends attached to that shape. Escape ends it
//! at the last point made.

use super::*;

/// A line being drawn: where it starts, the points it passes through so
/// far, and what the pointer is over that its head could be attached to.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Press {
    from: EndPlace,
    via: Vec<Point>,
    over: Option<EndPlace>,
    /// Whether it is drawn a point at a time: the pointer was let go
    /// without dragging, and the line goes on to wherever it is now.
    clicking: bool,
}

/// What a click with the line tool came to while a line is being drawn a
/// point at a time.
pub(super) enum Click {
    /// The line goes on, through one more point.
    Goes,
    /// The line is done.
    Done(Gesture),
    /// The line is given up: it would have been no line.
    GivenUp,
}

/// The pointer goes down with the line tool in hand: on a shape, which the
/// line then starts from, or at a place.
pub(super) fn down(pointer: &Pointer, canvas: &Canvas, point: Point) -> Press {
    let from = end_at(canvas, point, &[], magnet_reach(pointer))
        .unwrap_or_else(|| EndPlace::Free(pointer.snapped(point)));
    Press {
        from,
        via: Vec::new(),
        over: None,
        clicking: false,
    }
}

impl Press {
    /// Whether the line is being drawn a point at a time.
    pub(super) fn clicking(&self) -> bool {
        self.clicking
    }

    /// The pointer is let go without being dragged: from now on the line
    /// is drawn a point at a time.
    pub(super) fn go_on(&mut self) {
        self.clicking = true;
    }

    /// What it starts on, which it may not end on: a line does not join a
    /// thing to itself.
    fn but(&self) -> Vec<i64> {
        self.from.target().into_iter().collect()
    }

    /// Finds what the pointer is over that the line could end on.
    pub(super) fn follow(&mut self, pointer: &Pointer, canvas: &Canvas) {
        let but = self.but();
        let moved = self.clicking || pointer.dragged().is_some();
        self.over = moved
            .then(|| end_at(canvas, pointer.to, &but, magnet_reach(pointer)))
            .flatten();
    }

    /// What the press would come to if it ended now, with the pointer
    /// where it is.
    pub(super) fn trying(&self, pointer: &Pointer) -> Option<Gesture> {
        let head = self
            .over
            .unwrap_or_else(|| EndPlace::Free(pointer.snapped(pointer.to)));
        self.ending(head)
    }

    /// The line, ending at `head`, if that makes a line.
    fn ending(&self, head: EndPlace) -> Option<Gesture> {
        let same = match (self.via.last(), head) {
            (Some(last), EndPlace::Free(at)) => *last == at,
            (None, _) => head == self.from,
            _ => false,
        };
        (!same).then(|| Gesture::AddLine {
            tail: self.from,
            via: self.via.clone(),
            head,
        })
    }

    /// The pointer goes down again while the line is drawn a point at a
    /// time: `clicks` is 2 for the second press of a double click.
    pub(super) fn click(
        &mut self,
        pointer: &Pointer,
        canvas: &Canvas,
        point: Point,
        clicks: u8,
    ) -> Click {
        let but = self.but();
        if let Some(on) = end_at(canvas, point, &but, magnet_reach(pointer)) {
            // On a shape, or one of its magnets: the line ends there,
            // attached to it. The first press of a double click has done
            // that already.
            return match self.ending(on) {
                Some(line) => Click::Done(line),
                None => Click::GivenUp,
            };
        }
        let at = pointer.snapped(point);
        if clicks >= 2 {
            // The first press of the double click put a point here: it is
            // the head instead.
            if self.via.last() == Some(&at) {
                self.via.pop();
            }
            return match self.ending(EndPlace::Free(at)) {
                Some(line) => Click::Done(line),
                None => Click::GivenUp,
            };
        }
        let repeated = self.via.last() == Some(&at)
            || (self.via.is_empty() && self.from == EndPlace::Free(at));
        if !repeated {
            self.via.push(at);
        }
        Click::Goes
    }

    /// Escape: the line ends at the last point clicked, if it has one
    /// beyond where it starts.
    pub(super) fn finish(mut self) -> Option<Gesture> {
        let head = self.via.pop()?;
        self.ending(EndPlace::Free(head))
    }

    /// One more point for the line to pass through, unless it is where
    /// the last one, or where the line starts, is.
    pub(super) fn add_point(&mut self, at: Point) {
        let repeated = self.via.last() == Some(&at)
            || (self.via.is_empty() && self.from == EndPlace::Free(at));
        if !repeated {
            self.via.push(at);
        }
    }

    /// What the line would end on.
    pub(super) fn over(&self) -> Option<EndPlace> {
        self.over
    }
}
