//! The text tool: words typed over a shape that is pointed at, or new
//! words where there is nothing. The typing itself is the canvas widget's
//! affair; this says where.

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
    let on = hit(canvas, point, reach).filter(|id| canvas.find(*id).is_some_and(writable));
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
