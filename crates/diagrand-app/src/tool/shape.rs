//! The shape tool: a new shape, by dragging out its box.

use super::*;

/// What the press would come to if the pointer were let go now: a shape in
/// the box from where the pointer went down to where it is.
pub(super) fn trying(pointer: &Pointer) -> Option<Gesture> {
    let (from, to) = (pointer.snapped(pointer.from), pointer.snapped(pointer.to));
    let bounds = Rect::new(
        from.x.min(to.x),
        from.y.min(to.y),
        (to.x - from.x).abs(),
        (to.y - from.y).abs(),
    );
    (bounds.width >= 1.0 && bounds.height >= 1.0).then_some(Gesture::AddShape { bounds })
}
