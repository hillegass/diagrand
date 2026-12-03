//! The text tool: words typed over a shape that is pointed at, a new label
//! on a line that is pointed at (the owner's rule, 3 December 2026, after
//! OmniGraffle), or new words that stand alone where there is nothing. The
//! typing itself is the canvas widget's affair; this says where.

use super::*;

/// The pointer goes down with the text tool in hand. It holds nothing:
/// what comes of it is where words are to be typed.
pub(super) fn down(
    pointer: &Pointer,
    selection: &mut Vec<i64>,
    canvas: &Canvas,
    point: Point,
    reach: f64,
) -> Down {
    let was = selection.clone();
    let hit = hit(canvas, point, reach);
    // On a line: a label for it, where along it the pointer is.
    if let Some(line) = hit
        .and_then(|id| canvas.find(id))
        .filter(|g| g.as_line().is_some())
        && let Some(routed) = route(line, canvas)
    {
        let along = select::pieces(&routed.between);
        let position = (select::share_along(&along, point) * 100.0).round() / 100.0;
        if let Some(at) = routed.label_center(position, 0.0) {
            return Down::Label {
                line: line.id,
                position,
                at,
            };
        }
    }
    let on = hit.filter(|id| canvas.find(*id).is_some_and(writable));
    match on {
        Some(graphic) => {
            *selection = vec![graphic];
            Down::Edit {
                graphic,
                selected: (*selection != was).then(|| selection.clone()),
            }
        }
        None => Down::Write {
            at: pointer.snapped(point),
        },
    }
}
