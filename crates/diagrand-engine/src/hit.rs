//! What is at a point of a canvas.
//!
//! A point is tried against what is really drawn, not against boxes: a
//! filled shape by its outline, a shape with no fill by its edge, a line by
//! its route and its arrowheads. A shape that is turned or mirrored is
//! tried as it is drawn.

use diagrand_geom::{Frame, outline, route};
use diagrand_model::{Canvas, Graphic, GraphicKind, Point, Rect};
use kurbo::{ParamCurveNearest as _, Shape as _};

/// Where a label is drawn: where the document says, if the document also
/// says where its line runs, and otherwise where the line carries it.
/// `None` for what is not a label, or one whose line cannot be found.
pub fn label_place(graphic: &Graphic, canvas: &Canvas) -> Option<Rect> {
    let shape = graphic.as_shape()?;
    let label = shape.label_of.as_ref()?;
    let line = canvas.find(label.line)?;
    let believed = line.as_line()?.stored_path.is_some();
    if believed {
        return Some(shape.bounds);
    }
    let center = route(line, canvas)?.label_center(label.position, label.offset)?;
    Some(Rect::new(
        center.x - shape.bounds.width / 2.0,
        center.y - shape.bounds.height / 2.0,
        shape.bounds.width,
        shape.bounds.height,
    ))
}

fn within(rect: &Rect, point: Point, reach: f64) -> bool {
    point.x >= rect.x - reach
        && point.x <= rect.max_x() + reach
        && point.y >= rect.y - reach
        && point.y <= rect.max_y() + reach
}

/// How far a point is from a path's edge.
fn distance(path: &kurbo::BezPath, point: Point) -> f64 {
    path.segments()
        .map(|segment| segment.nearest(point, 0.01).distance_sq)
        .fold(f64::INFINITY, f64::min)
        .sqrt()
}

/// Whether a graphic, or anything in it, is drawn at a point. `reach` is
/// how near a miss still counts, in points.
fn covers(graphic: &Graphic, canvas: &Canvas, point: Point, reach: f64) -> bool {
    match &graphic.kind {
        GraphicKind::Shape(shape) => {
            if shape.label_of.is_some() {
                return label_place(graphic, canvas)
                    .is_some_and(|place| within(&place, point, reach));
            }
            let Some(frame) = Frame::of(graphic) else {
                return false;
            };
            if !within(&frame.extent(), point, reach + graphic.style.stroke.width) {
                return false;
            }
            // A stand-alone magnet draws nothing, and is pointed at where
            // it is.
            if crate::magnets::is_stand_alone(graphic) {
                return true;
            }
            // The point as the shape sees it, before it was turned.
            let local = frame.to_canvas().inverse() * point;
            let style = &graphic.style;
            let drawn = outline(shape, style.stroke.corner_radius, Some(canvas));
            let filled = style.fill.draws || shape.image.is_some();
            if filled && drawn.fill.contains(local) {
                return true;
            }
            if style.stroke.draws {
                let edge = reach + style.stroke.width.max(0.0) / 2.0;
                if distance(&drawn.stroke, local) <= edge {
                    return true;
                }
            }
            // Words with no box round them are found by the room they
            // have.
            let bare = !style.fill.draws && !style.stroke.draws;
            bare && shape.text.rtf.is_some() && within(&shape.bounds, local, 0.0)
        }
        GraphicKind::Line(_) => {
            let Some(routed) = route(graphic, canvas) else {
                return false;
            };
            let edge = reach + graphic.style.stroke.width.max(0.0) / 2.0;
            if distance(&routed.path, point) <= edge {
                return true;
            }
            [&routed.tail_arrow, &routed.head_arrow]
                .into_iter()
                .flatten()
                .any(|arrow| arrow.path.contains(point) || distance(&arrow.path, point) <= reach)
        }
        GraphicKind::Group(group) | GraphicKind::Table(group) => group
            .members
            .iter()
            .any(|member| covers(member, canvas, point, reach)),
        GraphicKind::Other(_) => false,
    }
}

/// Everything at a point, the frontmost first: the graphics at the top of
/// each layer that shows, a group counting as one. A label counts as
/// itself. `reach` is how near a miss still counts, in points: a line is
/// thin, and whoever points at it is not exact.
///
/// With `locked` false, what is locked or on a locked layer is passed
/// over, as it is when choosing what to edit.
pub fn hits(canvas: &Canvas, point: Point, reach: f64, locked: bool) -> Vec<i64> {
    let mut found = Vec::new();
    if !(point.x.is_finite() && point.y.is_finite()) {
        return found;
    }
    let reach = if reach.is_finite() {
        reach.max(0.0)
    } else {
        0.0
    };
    // Layers are kept front to back, and the graphics of one back to front.
    for layer in canvas.layers.iter().filter(|layer| layer.visible) {
        if layer.locked && !locked {
            continue;
        }
        for top in layer.graphics.iter().rev() {
            if top.locked && !locked {
                continue;
            }
            if covers(top, canvas, point, reach) {
                found.push(top.id);
            }
        }
    }
    // A stand-alone magnet first, whatever is in front of it: the lines on
    // it run through its point, and a press there is for it (the owner
    // dragged one and moved a line, 3 December 2026).
    found.sort_by_key(|id| !canvas.find(*id).is_some_and(crate::magnets::is_stand_alone));
    found
}

/// Whether two boxes have anything in common.
fn overlap(one: &Rect, other: &Rect) -> bool {
    one.x <= other.max_x()
        && other.x <= one.max_x()
        && one.y <= other.max_y()
        && other.y <= one.max_y()
}

/// Whether any of a straight piece from one point to another is in a box.
fn piece_in(from: Point, to: Point, area: &Rect) -> bool {
    // The part of the piece that is inside is narrowed by each side of
    // the box in turn, until none is left or all four have had their say.
    let (mut enters, mut leaves) = (0.0_f64, 1.0_f64);
    let step = to - from;
    for (toward, room) in [
        (-step.x, from.x - area.x),
        (step.x, area.max_x() - from.x),
        (-step.y, from.y - area.y),
        (step.y, area.max_y() - from.y),
    ] {
        if toward == 0.0 {
            if room < 0.0 {
                return false;
            }
        } else if toward < 0.0 {
            enters = enters.max(room / toward);
        } else {
            leaves = leaves.min(room / toward);
        }
    }
    enters <= leaves
}

/// Whether a path has anything in a box: a piece of its edge or, for one
/// that is filled, the box lying inside it.
fn path_in(path: &kurbo::BezPath, area: &Rect, filled: bool) -> bool {
    let mut found = false;
    let (mut began, mut last) = (None, None);
    kurbo::flatten(path, 0.25, |element| {
        let to = match element {
            kurbo::PathEl::MoveTo(point) => {
                began = Some(point);
                last = Some(point);
                return;
            }
            kurbo::PathEl::LineTo(point) => Some(point),
            kurbo::PathEl::ClosePath => began,
            _ => None,
        };
        if let (Some(from), Some(to)) = (last, to) {
            found = found || piece_in(from, to, area);
            last = Some(to);
        }
    });
    let middle = Point::new(area.x + area.width / 2.0, area.y + area.height / 2.0);
    found || (filled && path.contains(middle))
}

/// Whether a graphic, or anything in it, is drawn anywhere in a box.
fn touches(graphic: &Graphic, canvas: &Canvas, area: &Rect) -> bool {
    match &graphic.kind {
        GraphicKind::Shape(shape) => {
            if shape.label_of.is_some() {
                return label_place(graphic, canvas).is_some_and(|place| overlap(&place, area));
            }
            let Some(frame) = Frame::of(graphic) else {
                return false;
            };
            // Nowhere near it: nothing more to work out.
            let style = &graphic.style;
            let edge = style.stroke.width.max(0.0);
            let around = frame.extent();
            let near = Rect::new(
                around.x - edge,
                around.y - edge,
                around.width + 2.0 * edge,
                around.height + 2.0 * edge,
            );
            if !overlap(&near, area) {
                return false;
            }
            // A stand-alone magnet draws nothing: a box round where it is
            // takes it, as OmniGraffle's does (the owner, 3 December 2026),
            // so that it can be moved or deleted with what is round it.
            if crate::magnets::is_stand_alone(graphic) {
                return true;
            }
            // The outline as it is drawn, turned as the shape is.
            let drawn = outline(shape, style.stroke.corner_radius, Some(canvas));
            let turned = frame.to_canvas();
            let filled = style.fill.draws || shape.image.is_some();
            if filled && path_in(&(turned * drawn.fill), area, true) {
                return true;
            }
            if style.stroke.draws && path_in(&(turned * drawn.stroke), area, false) {
                return true;
            }
            // Words with no box round them, by the room they have.
            let bare = !style.fill.draws && !style.stroke.draws;
            bare && shape.text.rtf.is_some()
        }
        GraphicKind::Line(_) => {
            let Some(routed) = route(graphic, canvas) else {
                return false;
            };
            path_in(&routed.path, area, false)
                || [&routed.tail_arrow, &routed.head_arrow]
                    .into_iter()
                    .flatten()
                    .any(|arrow| path_in(&arrow.path, area, true))
        }
        GraphicKind::Group(group) | GraphicKind::Table(group) => group
            .members
            .iter()
            .any(|member| touches(member, canvas, area)),
        GraphicKind::Other(_) => false,
    }
}

/// Everything with any part in a box that may be edited, back to front:
/// what a box dragged out over the canvas chooses. It need not hold a
/// thing whole, only touch it; and it is tried against what is drawn, as a
/// point is, so the corner of a circle's own box does not count, nor the
/// empty middle of a shape with no fill. As with [`hits`], a group counts
/// as one and a label as itself, and what is locked, on a locked layer or
/// on a layer that does not show is passed over.
pub fn touched(canvas: &Canvas, area: &Rect) -> Vec<i64> {
    let mut found = Vec::new();
    let sides = [area.x, area.y, area.width, area.height];
    if sides.iter().any(|side| !side.is_finite()) {
        return found;
    }
    // Layers are kept front to back, and the graphics of one back to front.
    for layer in canvas.layers.iter().rev() {
        if !layer.visible || layer.locked {
            continue;
        }
        for top in layer.graphics.iter().filter(|top| !top.locked) {
            if touches(top, canvas, area) {
                found.push(top.id);
            }
        }
    }
    found
}

/// The frontmost thing at a point that may be edited, if there is one.
pub fn hit(canvas: &Canvas, point: Point, reach: f64) -> Option<i64> {
    hits(canvas, point, reach, false).into_iter().next()
}

/// The member of a group that is at a point, the frontmost first and the
/// group's own members only: for reaching into a group by a second click.
pub fn hit_within(canvas: &Canvas, group: i64, point: Point, reach: f64) -> Option<i64> {
    canvas
        .find(group)?
        .members()
        .iter()
        .rev()
        .find(|member| covers(member, canvas, point, reach))
        .map(|member| member.id)
}
