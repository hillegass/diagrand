//! Moving and resizing graphics, and what follows from it.
//!
//! A change of geometry happens in two steps. First the graphics that were
//! asked for are moved or resized ([`move_graphics`], [`set_bounds`]). Then
//! the canvas is settled ([`settle`]): every line attached to something that
//! changed is aimed again, and every label on such a line is put back where
//! its line now runs. Without the second step a document would be left with
//! lines pointing at where shapes used to be.
//!
//! A line that is aimed again is also given its route as it now stands
//! (`Line::set_route`), which is written with it. OmniGraffle, opening a
//! document in which a line has no route, draws the line rightly but places
//! its labels along a rougher route of its own; given the route, it keeps
//! the labels where Diagrand put them (`corpus/probes/moved-routed2.graffle`).
//!
//! What a line stores for an attached end is where it is aimed: the middle
//! of the shape, or a magnet. That is so for an orthogonal line too, though
//! its route begins on the outline. The route OmniGraffle saved with a line is a cache of
//! that, and is dropped whenever the line is aimed again.

use std::collections::BTreeSet;
use std::sync::Arc;

use diagrand_geom::{Frame, logical_path, magnet_point, route};
use diagrand_model::{Canvas, Connection, Graphic, GraphicKind, Point, Rect, Routing, Vec2};

use crate::session::CommandError;

/// A point, rounded as a listing shows it: enough to tell that something
/// moved, without noise in the last digits.
fn point_text(point: Point) -> String {
    format!("({},{})", number(point.x), number(point.y))
}

fn size_text(rect: &Rect) -> String {
    format!("{}×{}", number(rect.width), number(rect.height))
}

/// A number with at most two decimals and no trailing noughts.
fn number(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    // Nothing is "minus nought".
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    let text = format!("{rounded:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// What happened to one graphic.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Effect {
    pub graphic: i64,
    pub property: &'static str,
    pub before: String,
    pub after: String,
}

/// A change of place and scale: a point at `from` goes to `to`, and
/// distances from it are multiplied by `scale`.
#[derive(Debug, Clone, Copy)]
struct Map {
    from: Point,
    to: Point,
    scale: Vec2,
}

impl Map {
    fn shift(by: Vec2) -> Self {
        Self {
            from: Point::ZERO,
            to: Point::ZERO + by,
            scale: Vec2::new(1.0, 1.0),
        }
    }

    /// The map that carries one rectangle onto another.
    fn between(old: &Rect, new: &Rect) -> Self {
        let ratio = |new: f64, old: f64| if old == 0.0 { 1.0 } else { new / old };
        Self {
            from: old.origin(),
            to: new.origin(),
            scale: Vec2::new(ratio(new.width, old.width), ratio(new.height, old.height)),
        }
    }

    fn is_shift(&self) -> bool {
        self.scale == Vec2::new(1.0, 1.0)
    }

    fn point(&self, point: Point) -> Point {
        Point::new(
            self.to.x + (point.x - self.from.x) * self.scale.x,
            self.to.y + (point.y - self.from.y) * self.scale.y,
        )
    }

    /// A handle of a Bezier line is an offset, so it is scaled and not
    /// moved.
    fn offset(&self, offset: Point) -> Point {
        Point::new(offset.x * self.scale.x, offset.y * self.scale.y)
    }

    fn rect(&self, rect: &Rect) -> Rect {
        let origin = self.point(rect.origin());
        Rect::new(
            origin.x,
            origin.y,
            rect.width * self.scale.x,
            rect.height * self.scale.y,
        )
    }
}

/// Applies a map to a graphic and everything in it, noting each graphic
/// whose geometry changed.
fn apply(graphic: &mut Graphic, map: &Map, changed: &mut BTreeSet<i64>) {
    match &mut graphic.kind {
        GraphicKind::Shape(shape) => {
            let mapped = map.rect(&shape.bounds);
            if mapped != shape.bounds {
                shape.bounds = mapped;
                changed.insert(graphic.id);
            }
        }
        GraphicKind::Line(line) => {
            let before = (line.points.clone(), line.control_points.clone());
            // An end that is attached stays with what it is attached to;
            // if that moved too, the end is aimed again when the canvas is
            // settled. So a line joined at both ends moves only in its
            // middle, and one with nothing in its middle not at all.
            let last = line.points.len().saturating_sub(1);
            let (tail, head) = (line.tail.is_some(), line.head.is_some());
            for (index, point) in line.points.iter_mut().enumerate() {
                let held = (index == 0 && tail) || (index == last && head);
                if !held {
                    *point = map.point(*point);
                }
            }
            if !map.is_shift() {
                for handle in &mut line.control_points {
                    *handle = map.offset(*handle);
                }
            }
            if before != (line.points.clone(), line.control_points.clone()) {
                line.forget_route();
                changed.insert(graphic.id);
            }
        }
        GraphicKind::Group(group) | GraphicKind::Table(group) => {
            let before = changed.len();
            for member in &mut group.members {
                apply(Arc::make_mut(member), map, changed);
            }
            if changed.len() != before {
                changed.insert(graphic.id);
            }
        }
        GraphicKind::Other(_) => {}
    }
}

/// Checks that a graphic is there and may be changed: that neither it nor
/// its layer is locked. Returns it.
pub(crate) fn editable(canvas: &Canvas, index: usize, id: i64) -> Result<&Graphic, CommandError> {
    let graphic = canvas.find(id).ok_or(CommandError::NoSuchGraphic {
        canvas: index,
        graphic: id,
    })?;
    let on_locked_layer = canvas
        .layers
        .iter()
        .any(|layer| layer.locked && layer.graphics.iter().any(|top| top.contains(id)));
    if graphic.locked || on_locked_layer {
        return Err(CommandError::Locked {
            canvas: index,
            graphic: id,
            layer: on_locked_layer,
        });
    }
    Ok(graphic)
}

/// Checks that a graphic may be moved or resized, and returns it.
fn movable(canvas: &Canvas, index: usize, id: i64) -> Result<&Graphic, CommandError> {
    let graphic = editable(canvas, index, id)?;
    if let Some(label) = graphic.as_shape().and_then(|shape| shape.label_of.as_ref()) {
        return Err(CommandError::IsLabel {
            canvas: index,
            graphic: id,
            line: label.line,
        });
    }
    if let GraphicKind::Other(class) = &graphic.kind {
        return Err(CommandError::UnknownKind {
            canvas: index,
            graphic: id,
            class: class.clone(),
        });
    }
    Ok(graphic)
}

/// Where a graphic is, for a report: the corner of its bounds.
fn place(graphic: &Graphic) -> String {
    graphic
        .bounds()
        .map_or_else(String::new, |bounds| point_text(bounds.origin()))
}

/// Moves graphics by a distance. A graphic inside a group that is also
/// being moved goes with its group, once. Returns what moved, and the IDs
/// of every graphic whose geometry changed.
pub(crate) fn move_graphics(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    by: Vec2,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    if !(by.x.is_finite() && by.y.is_finite()) {
        return Err(CommandError::BadValue("a distance must be a number".into()));
    }
    // Look at everything before touching anything.
    let mut chosen: Vec<i64> = Vec::new();
    for &id in ids {
        movable(canvas, index, id)?;
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    let inside_another = |id: i64| {
        chosen
            .iter()
            .any(|&other| other != id && canvas.find(other).is_some_and(|other| other.contains(id)))
    };
    let top: Vec<i64> = chosen
        .iter()
        .copied()
        .filter(|&id| !inside_another(id))
        .collect();

    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    if by == Vec2::ZERO {
        return Ok((effects, changed));
    }
    let map = Map::shift(by);
    for id in top {
        let before = canvas.find(id).map(place).unwrap_or_default();
        canvas.modify(id, |graphic| apply(graphic, &map, &mut changed));
        let after = canvas.find(id).map(place).unwrap_or_default();
        if changed.contains(&id) {
            effects.push(Effect {
                graphic: id,
                property: "position",
                before,
                after,
            });
        }
    }
    Ok((effects, changed))
}

/// Gives a shape, a group or a table new bounds. What is inside a group is
/// moved and scaled with it. Returns what changed, as [`move_graphics`]
/// does.
pub(crate) fn set_bounds(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    bounds: Rect,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    let finite = [bounds.x, bounds.y, bounds.width, bounds.height]
        .iter()
        .all(|value| value.is_finite());
    if !finite || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return Err(CommandError::BadValue(
            "a size must be two numbers greater than nought".into(),
        ));
    }
    let graphic = movable(canvas, index, id)?;
    if graphic.as_line().is_some() {
        return Err(CommandError::NotSizable {
            canvas: index,
            graphic: id,
        });
    }
    let old = graphic.bounds().ok_or(CommandError::NotSizable {
        canvas: index,
        graphic: id,
    })?;

    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    if old == bounds {
        return Ok((effects, changed));
    }
    let map = Map::between(&old, &bounds);
    canvas.modify(id, |graphic| match &mut graphic.kind {
        // A shape takes the bounds exactly, with no arithmetic to disturb
        // their last digits.
        GraphicKind::Shape(shape) => {
            shape.bounds = bounds;
            changed.insert(id);
        }
        _ => apply(graphic, &map, &mut changed),
    });
    if old.origin() != bounds.origin() {
        effects.push(Effect {
            graphic: id,
            property: "position",
            before: point_text(old.origin()),
            after: point_text(bounds.origin()),
        });
    }
    if old.size() != bounds.size() {
        effects.push(Effect {
            graphic: id,
            property: "size",
            before: size_text(&old),
            after: size_text(&bounds),
        });
    }
    Ok((effects, changed))
}

/// Every line on a canvas, at any depth, with what its ends are attached to.
fn lines(canvas: &Canvas) -> Vec<(i64, Option<i64>, Option<i64>)> {
    let mut all = Vec::new();
    canvas.walk(|graphic, _| {
        if let Some(line) = graphic.as_line() {
            all.push((
                graphic.id,
                line.tail.as_ref().map(|tail| tail.target),
                line.head.as_ref().map(|head| head.target),
            ));
        }
    });
    all
}

/// Whether a graphic, or a group it is in, is among those that changed.
fn touched(canvas: &Canvas, changed: &BTreeSet<i64>, id: i64) -> bool {
    changed.contains(&id)
        || changed.iter().any(|&other| {
            canvas
                .find(other)
                .is_some_and(|other| other.id != id && other.contains(id))
        })
}

/// Where an end attached to a shape is aimed: the magnet it names, or the
/// middle of the shape. `None` if what it is attached to is not there, or
/// is a line.
fn aim_of(connection: &Connection, canvas: &Canvas) -> Option<Point> {
    let target = canvas.find(connection.target)?;
    if target.as_line().is_some() {
        return None;
    }
    let frame = Frame::of(target)?;
    let magnet = connection
        .magnet
        .and_then(|number| usize::try_from(number).ok())
        .and_then(|number| number.checked_sub(1))
        .and_then(|index| target.magnets.get(index));
    let aim = match magnet {
        Some(magnet) => magnet_point(&frame, *magnet),
        None => frame.bounds.center(),
    };
    (aim.x.is_finite() && aim.y.is_finite()).then_some(aim)
}

/// The most times lines are aimed again in one settling. A line attached to
/// a line attached to a line needs three; a document that needs more than
/// this is left as far as it got.
const MOST_PASSES: usize = 8;

/// Puts lines and labels right after graphics have changed.
///
/// `changed` holds every graphic whose geometry changed. Each line that is
/// one of them, or is attached to one of them, has the route it was saved
/// with dropped and its attached ends aimed again; a line attached to such a
/// line follows in turn. Then each label on a line that was aimed again is
/// centred where that line now carries it.
pub(crate) fn settle(canvas: &mut Canvas, changed: &BTreeSet<i64>) -> Vec<Effect> {
    let mut effects = Vec::new();
    let mut changed = changed.clone();
    let mut aimed: BTreeSet<i64> = BTreeSet::new();

    for _ in 0..MOST_PASSES {
        let due: Vec<i64> = lines(canvas)
            .into_iter()
            .filter(|(id, tail, head)| {
                !aimed.contains(id)
                    && (changed.contains(id)
                        || [tail, head]
                            .into_iter()
                            .flatten()
                            .any(|target| touched(canvas, &changed, *target)))
            })
            .map(|(id, ..)| id)
            .collect();
        if due.is_empty() {
            break;
        }
        for id in due {
            aimed.insert(id);
            // Without the saved route, the line is worked out afresh.
            let had_route = canvas
                .find(id)
                .and_then(Graphic::as_line)
                .is_some_and(|line| line.stored_path.is_some());
            if had_route {
                canvas.modify(id, |graphic| {
                    if let GraphicKind::Line(line) = &mut graphic.kind {
                        line.forget_route();
                    }
                });
            }
            let Some(graphic) = canvas.find(id) else {
                continue;
            };
            let Some(line) = graphic.as_line() else {
                continue;
            };
            let Some((&first, &last)) = line.points.first().zip(line.points.last()) else {
                continue;
            };
            // Where each attached end is now aimed is where the route
            // begins and ends.
            let logical = logical_path(graphic, canvas);
            let ends = logical
                .segments()
                .next()
                .map(|segment| kurbo::ParamCurve::start(&segment))
                .zip(
                    logical
                        .segments()
                        .last()
                        .map(|segment| kurbo::ParamCurve::end(&segment)),
                );
            let (mut new_first, mut new_last) = (first, last);
            if let Some((start, end)) = ends {
                if line.tail.is_some() && start.x.is_finite() && start.y.is_finite() {
                    new_first = start;
                }
                if line.head.is_some() && end.x.is_finite() && end.y.is_finite() {
                    new_last = end;
                }
            }
            // An orthogonal line's route begins on the outline of what it
            // is attached to, but what the file stores for that end is,
            // as for any line, the magnet it names or the middle of the
            // shape. (So OmniGraffle writes it, in every one of the 142
            // such ends it has saved for us.)
            if graphic.style.stroke.routing == Routing::Orthogonal {
                if let Some(aim) = line.tail.as_ref().and_then(|tail| aim_of(tail, canvas)) {
                    new_first = aim;
                }
                if let Some(aim) = line.head.as_ref().and_then(|head| aim_of(head, canvas)) {
                    new_last = aim;
                }
            }
            let moved = (new_first, new_last) != (first, last);
            if moved {
                canvas.modify(id, |graphic| {
                    if let GraphicKind::Line(line) = &mut graphic.kind {
                        let end = line.points.len() - 1;
                        line.points[0] = new_first;
                        line.points[end] = new_last;
                    }
                });
            }
            // The line's route as it now stands goes with it into the
            // file, so that whatever opens the document has it.
            let fresh = canvas
                .find(id)
                .and_then(|graphic| route(graphic, canvas))
                .map(|routed| routed.logical)
                .filter(|path| path.segments().next().is_some());
            if let Some(fresh) = fresh {
                canvas.modify(id, |graphic| {
                    if let GraphicKind::Line(line) = &mut graphic.kind {
                        line.set_route(fresh);
                    }
                });
            }
            // Whatever is attached to this line must follow it.
            changed.insert(id);
            if moved || had_route {
                effects.push(Effect {
                    graphic: id,
                    property: "route",
                    before: format!("{} to {}", point_text(first), point_text(last)),
                    after: format!("{} to {}", point_text(new_first), point_text(new_last)),
                });
            }
        }
    }

    // Labels go where their lines now carry them.
    let mut labels = Vec::new();
    canvas.walk(|graphic, _| {
        if let Some(label) = graphic.as_shape().and_then(|shape| shape.label_of.as_ref())
            && aimed.contains(&label.line)
        {
            labels.push(graphic.id);
        }
    });
    for id in labels {
        effects.extend(place_label(canvas, id));
    }
    effects
}

/// Centres a label where its line carries it. Returns what changed, if the
/// graphic is a label, its line can be found and shows, and the label was
/// not there already.
pub(crate) fn place_label(canvas: &mut Canvas, id: i64) -> Option<Effect> {
    let label = canvas.find(id)?.as_shape()?.label_of.clone()?;
    let center = canvas
        .find(label.line)
        .and_then(|line| route(line, canvas))
        .and_then(|routed| routed.label_center(label.position, label.offset))?;
    if !(center.x.is_finite() && center.y.is_finite()) {
        return None;
    }
    let old = canvas.find(id).and_then(Graphic::bounds)?;
    let new = Rect::new(
        center.x - old.width / 2.0,
        center.y - old.height / 2.0,
        old.width,
        old.height,
    );
    if new == old {
        return None;
    }
    canvas.modify(id, |graphic| {
        if let GraphicKind::Shape(shape) = &mut graphic.kind {
            shape.bounds = new;
        }
    });
    Some(Effect {
        graphic: id,
        property: "label",
        before: point_text(old.origin()),
        after: point_text(new.origin()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short_and_never_minus_nought() {
        assert_eq!(number(100.0), "100");
        assert_eq!(number(12.5), "12.5");
        assert_eq!(number(1.0 / 3.0), "0.33");
        assert_eq!(number(-0.001), "0");
        assert_eq!(number(-2.25), "-2.25");
        assert_eq!(point_text(Point::new(10.0, -0.5)), "(10,-0.5)");
        assert_eq!(size_text(&Rect::new(0.0, 0.0, 160.0, 60.0)), "160×60");
    }

    #[test]
    fn a_map_carries_one_rectangle_onto_another() {
        let old = Rect::new(10.0, 20.0, 100.0, 50.0);
        let new = Rect::new(0.0, 0.0, 200.0, 25.0);
        let map = Map::between(&old, &new);
        assert_eq!(map.rect(&old), new);
        assert_eq!(map.point(Point::new(60.0, 45.0)), Point::new(100.0, 12.5));
        assert_eq!(map.offset(Point::new(10.0, 10.0)), Point::new(20.0, 5.0));
        assert!(!map.is_shift());
        // A rectangle with no width is moved and not stretched.
        let flat = Rect::new(10.0, 20.0, 0.0, 50.0);
        let map = Map::between(&flat, &new);
        assert_eq!(map.point(Point::new(10.0, 70.0)), Point::new(0.0, 25.0));
        assert!(Map::shift(Vec2::new(3.0, 4.0)).is_shift());
    }
}
