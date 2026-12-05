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

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use diagrand_geom::{Frame, logical_path, magnet_place, route};
use diagrand_model::{Canvas, Connection, Graphic, GraphicKind, Point, Rect, Routing, Vec2};

use crate::session::CommandError;

/// A point, rounded as a listing shows it: enough to tell that something
/// moved, without noise in the last digits.
pub(crate) fn point_text(point: Point) -> String {
    format!("({},{})", number(point.x), number(point.y))
}

fn size_text(rect: &Rect) -> String {
    format!("{}×{}", number(rect.width), number(rect.height))
}

/// A number with at most two decimals and no trailing noughts.
pub(crate) fn number(value: f64) -> String {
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

    /// The bounds of a shape turned so many degrees, carried by the map:
    /// its middle goes where the map takes it, and its own width and
    /// height are scaled by how much of each lies across and how much up
    /// and down, as it is turned. That is exact for a quarter turn or a
    /// half, where a shape turned on its side stretched across grows in
    /// its own height; between, a turned rectangle stretched one way would
    /// be no rectangle, and this is the nearest one.
    fn turned_rect(&self, bounds: &Rect, turn: f64) -> Rect {
        let (sine, cosine) = turn.to_radians().sin_cos();
        // A quarter turn's cosine is not quite nought in floating point:
        // what little is left is taken for none, so that a shape on its
        // side keeps whole numbers.
        let exact = |value: f64| {
            if value.abs() < 1e-12 {
                0.0
            } else {
                value.abs()
            }
        };
        let (sine, cosine) = (exact(sine), exact(cosine));
        // Each of its own sides is as long as it is once stretched: its
        // width runs along (cos, sin), its height along (-sin, cos). With
        // nothing stretched, nothing changes, at any turn (adding the
        // shares had made a turned shape larger at each move, 3 December
        // 2026).
        let stretched = |along: f64, up: f64| {
            ((along * self.scale.x).powi(2) + (up * self.scale.y).powi(2)).sqrt()
        };
        let across = stretched(cosine, sine);
        let down = stretched(sine, cosine);
        let (width, height) = (bounds.width * across, bounds.height * down);
        let middle = self.point(bounds.center());
        Rect::new(
            middle.x - width / 2.0,
            middle.y - height / 2.0,
            width,
            height,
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
    let turn = graphic.rotation;
    match &mut graphic.kind {
        GraphicKind::Shape(shape) => {
            let mapped = if turn.rem_euclid(360.0) == 0.0 {
                map.rect(&shape.bounds)
            } else {
                map.turned_rect(&shape.bounds, turn)
            };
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

/// Whether a graphic may be changed at all: whether it is there, and
/// neither it nor its layer is locked. What the engine refuses of a locked
/// graphic, a front end can grey before it is asked.
pub fn may_change(canvas: &Canvas, id: i64) -> bool {
    editable(canvas, 0, id).is_ok()
}

/// Checks that a graphic may be moved or resized, and returns it.
pub(crate) fn movable(canvas: &Canvas, index: usize, id: i64) -> Result<&Graphic, CommandError> {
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

    let moves: Vec<(i64, Vec2)> = top.into_iter().map(|id| (id, by)).collect();
    Ok(move_each(canvas, &moves))
}

/// The command that has two things exchange places, the middle of each
/// going where the other's was, with their lines following: two moves as
/// one step. Neither may be a line or a line's label, which have no place
/// of their own to exchange.
pub fn swap(
    canvas: &Canvas,
    index: usize,
    first: i64,
    second: i64,
) -> Result<crate::session::Command, CommandError> {
    let middle = |id: i64| -> Result<Point, CommandError> {
        let graphic = editable(canvas, index, id)?;
        let label = graphic
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some());
        match graphic.bounds() {
            Some(bounds) if graphic.as_line().is_none() && !label => Ok(bounds.center()),
            _ => Err(CommandError::BadValue(format!(
                "graphic #{id} has no place to exchange: a line goes where its ends are, and a \
                 label where its line is"
            ))),
        }
    };
    if first == second {
        return Err(CommandError::BadValue(
            "two different things exchange places".to_owned(),
        ));
    }
    let (a, b) = (middle(first)?, middle(second)?);
    let by = Vec2::new(b.x - a.x, b.y - a.y);
    Ok(crate::session::Command::Together(vec![
        crate::session::Command::Move {
            canvas: index,
            graphics: vec![first],
            by,
        },
        crate::session::Command::Move {
            canvas: index,
            graphics: vec![second],
            by: Vec2::new(-by.x, -by.y),
        },
    ]))
}

/// Moves graphics, each by a distance of its own. Returns what moved, and
/// the IDs of every graphic whose geometry changed.
pub(crate) fn move_each(
    canvas: &mut Canvas,
    moves: &[(i64, Vec2)],
) -> (Vec<Effect>, BTreeSet<i64>) {
    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    for &(id, by) in moves {
        if by == Vec2::ZERO {
            continue;
        }
        let map = Map::shift(by);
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
    (effects, changed)
}

/// Moves one point of a line: a free end, or a point it passes through on
/// the way. An end that is attached stays with what it is attached to.
/// Returns what moved, as [`move_graphics`] does.
pub(crate) fn move_line_point(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    point: usize,
    to: Point,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    if !(to.x.is_finite() && to.y.is_finite()) {
        return Err(CommandError::BadValue("a place must be two numbers".into()));
    }
    let graphic = movable(canvas, index, id)?;
    let Some(line) = graphic.as_line() else {
        return Err(CommandError::BadValue(format!(
            "graphic #{id} is not a line, and has no points to move"
        )));
    };
    let Some(&was) = line.points.get(point) else {
        return Err(CommandError::BadValue(format!(
            "line #{id} has {} points, and no point {}",
            line.points.len(),
            point + 1
        )));
    };
    let last = line.points.len() - 1;
    let attached = (point == 0 && line.tail.is_some()) || (point == last && line.head.is_some());
    if attached {
        return Err(CommandError::BadValue(format!(
            "that end of line #{id} is attached, and goes where what it is attached to goes"
        )));
    }
    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    if was == to {
        return Ok((effects, changed));
    }
    canvas.modify(id, |graphic| {
        if let GraphicKind::Line(line) = &mut graphic.kind {
            line.points[point] = to;
            line.forget_route();
        }
    });
    changed.insert(id);
    effects.push(Effect {
        graphic: id,
        property: "point",
        before: point_text(was),
        after: point_text(to),
    });
    Ok((effects, changed))
}

/// Where an end of a line is put.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EndPlace {
    /// At a place, attached to nothing.
    Free(Point),
    /// On a graphic, by its ID: attached to it, and aimed at its middle.
    On(i64),
    /// On one of a graphic's magnets, by the graphic's ID and the magnet's
    /// place among its magnets, counting from 1 as the file does.
    Magnet(i64, i64),
}

/// What an end put somewhere is attached to, if anything, where it is put
/// for now (the line is aimed again when the canvas is settled), and how a
/// report says it.
pub(crate) fn end_at(
    canvas: &Canvas,
    index: usize,
    place: EndPlace,
) -> Result<(Option<Connection>, Point, String), CommandError> {
    match place {
        EndPlace::Free(point) => {
            if !(point.x.is_finite() && point.y.is_finite()) {
                return Err(CommandError::BadValue("a place must be two numbers".into()));
            }
            Ok((None, point, point_text(point)))
        }
        EndPlace::On(target) => Ok((
            Some(Connection::to(target)),
            joint(canvas, index, target)?,
            format!("#{target}"),
        )),
        EndPlace::Magnet(target, magnet) => {
            let middle = joint(canvas, index, target)?;
            let count = canvas
                .find(target)
                .map_or(0, |graphic| graphic.magnets.len());
            if magnet < 1 || magnet as usize > count {
                return Err(CommandError::BadValue(if count == 0 {
                    format!("graphic #{target} has no magnets")
                } else {
                    format!(
                        "graphic #{target} has magnets 1 to {count}; there is no magnet {magnet}"
                    )
                }));
            }
            let mut connection = Connection::to(target);
            connection.magnet = Some(magnet);
            Ok((
                Some(connection),
                middle,
                format!("#{target} magnet {magnet}"),
            ))
        }
    }
}

impl EndPlace {
    /// The graphic it is on, if any.
    pub fn target(self) -> Option<i64> {
        match self {
            Self::Free(_) => None,
            Self::On(target) | Self::Magnet(target, _) => Some(target),
        }
    }
}

/// The middle of a graphic that a line can be attached to: a shape that is
/// not a label, a group or a table.
pub(crate) fn joint(canvas: &Canvas, index: usize, id: i64) -> Result<Point, CommandError> {
    let graphic = canvas.find(id).ok_or(CommandError::NoSuchGraphic {
        canvas: index,
        graphic: id,
    })?;
    let is_label = graphic
        .as_shape()
        .is_some_and(|shape| shape.label_of.is_some());
    let joinable = !is_label
        && matches!(
            graphic.kind,
            GraphicKind::Shape(_) | GraphicKind::Group(_) | GraphicKind::Table(_)
        );
    let bounds = graphic.bounds().filter(|_| joinable).ok_or_else(|| {
        CommandError::BadValue(format!(
            "graphic #{id} is not something a line can join: lines join shapes, groups and \
             tables"
        ))
    })?;
    // OmniGraffle's "Allow connections from lines", turned off.
    if !graphic.allows_connections {
        return Err(CommandError::BadValue(format!(
            "graphic #{id} takes no lines (connections=yes would let it)"
        )));
    }
    Ok(bounds.center())
}

/// Puts one end of a line somewhere: on a graphic, which it is then
/// attached to, or at a place, where it is attached to nothing. Returns
/// what changed, as [`move_graphics`] does.
pub(crate) fn set_line_end(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    head: bool,
    to: EndPlace,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    let graphic = movable(canvas, index, id)?;
    let Some(line) = graphic.as_line().filter(|line| line.points.len() >= 2) else {
        return Err(CommandError::BadValue(format!(
            "graphic #{id} is not a line, and has no ends to move"
        )));
    };
    // OmniGraffle's "Allow connections to other objects", turned off: an
    // end may still be moved, but not put on anything.
    if !line.ends_connect && to.target().is_some() {
        return Err(CommandError::BadValue(format!(
            "the ends of line #{id} are not to be attached (line.connects=yes would let them)"
        )));
    }
    let (this, other) = if head {
        (&line.head, &line.tail)
    } else {
        (&line.tail, &line.head)
    };
    let at = if head { line.points.len() - 1 } else { 0 };
    let before = match this {
        Some(connection) => match connection.magnet {
            Some(magnet) => format!("#{} magnet {magnet}", connection.target),
            None => format!("#{}", connection.target),
        },
        None => point_text(line.points[at]),
    };
    if let Some(target) = to.target()
        && other.as_ref().is_some_and(|far| far.target == target)
    {
        return Err(CommandError::BadValue(format!(
            "a line cannot join graphic #{target} to itself"
        )));
    }
    let (mut attached, place, mut after) = end_at(canvas, index, to)?;
    // Put on what it is attached to already, it stays as it is, magnet and
    // all.
    if let EndPlace::On(target) = to
        && let Some(now) = this.clone().filter(|now| now.target == target)
    {
        after.clone_from(&before);
        attached = Some(now);
    }
    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    if before == after {
        return Ok((effects, changed));
    }
    canvas.modify(id, |graphic| {
        if let GraphicKind::Line(line) = &mut graphic.kind {
            line.points[at] = place;
            if head {
                line.head = attached;
            } else {
                line.tail = attached;
            }
            line.forget_route();
        }
    });
    changed.insert(id);
    effects.push(Effect {
        graphic: id,
        property: if head { "head" } else { "tail" },
        before,
        after,
    });
    Ok((effects, changed))
}

/// Gives a line one more point to pass through, at a place, between the
/// two of its points that the place lies most nearly between. Returns what
/// changed, as [`move_graphics`] does.
pub(crate) fn add_line_point(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    at: Point,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    if !(at.x.is_finite() && at.y.is_finite()) {
        return Err(CommandError::BadValue("a place must be two numbers".into()));
    }
    let graphic = movable(canvas, index, id)?;
    let Some(line) = graphic.as_line() else {
        return Err(CommandError::BadValue(format!(
            "graphic #{id} is not a line, and has no points to add to"
        )));
    };
    if !line.control_points.is_empty() {
        return Err(CommandError::BadValue(format!(
            "line #{id} is a curve drawn by hand, with handles of its own at each point; \
             Diagrand cannot add a point to one yet"
        )));
    }
    if line.points.len() < 2 || line.points.contains(&at) {
        return Err(CommandError::BadValue(format!(
            "line #{id} already has a point there"
        )));
    }
    // Between which two: where going by way of the new point is the least
    // out of the way.
    let detour =
        |pair: &[Point]| pair[0].distance(at) + at.distance(pair[1]) - pair[0].distance(pair[1]);
    let after = line
        .points
        .windows(2)
        .enumerate()
        .min_by(|a, b| detour(a.1).total_cmp(&detour(b.1)))
        .map_or(0, |(place, _)| place);
    let count = line.points.len();
    canvas.modify(id, |graphic| {
        if let GraphicKind::Line(line) = &mut graphic.kind {
            line.points.insert(after + 1, at);
            line.forget_route();
        }
    });
    let effects = vec![Effect {
        graphic: id,
        property: "points",
        before: count.to_string(),
        after: (count + 1).to_string(),
    }];
    Ok((effects, BTreeSet::from([id])))
}

/// Lays graphics out by the lines between them ([`crate::layout`]): all
/// that can be moved, or only those named. What is moved is what stands on
/// a layer by itself, a group or a table as one thing; a line attached to
/// something inside a group counts as attached to the group. What is
/// locked, or on a layer that is locked or hidden, stays where it is and is
/// left out. The whole keeps its top left corner where it was.
///
/// A line between two things laid out loses the points it passed through,
/// which made sense only where things were, and is given new ones where
/// the layout needs it bent. Returns what changed, as [`move_graphics`]
/// does.
pub(crate) fn lay_out(
    canvas: &mut Canvas,
    index: usize,
    only: &[i64],
    settings: &crate::layout::Settings,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    use crate::layout::{Edge, Node, hierarchical};

    for wanted in [settings.rank_gap, settings.gap] {
        if !(wanted.is_finite() && (0.0..=10_000.0).contains(&wanted)) {
            return Err(CommandError::BadValue(
                "a gap is a number of points, nought or more".into(),
            ));
        }
    }
    for id in only {
        editable(canvas, index, *id)?;
    }
    // What stands on a layer by itself, for everything: itself, or the
    // group it is in.
    let mut top_of: HashMap<i64, i64> = HashMap::new();
    let mut tops: Vec<(i64, Rect)> = Vec::new();
    for layer in canvas.layers.iter().rev() {
        for graphic in &layer.graphics {
            graphic.walk(0, &mut |inner, _| {
                top_of.entry(inner.id).or_insert(graphic.id);
            });
            let is_label = graphic
                .as_shape()
                .is_some_and(|shape| shape.label_of.is_some());
            let stays = layer.locked || !layer.visible || graphic.locked;
            if let (false, false, false, Some(bounds)) = (
                stays,
                is_label,
                graphic.as_line().is_some(),
                graphic.bounds(),
            ) {
                tops.push((graphic.id, bounds));
            }
        }
    }
    if !only.is_empty() {
        let wanted: BTreeSet<i64> = only
            .iter()
            .filter_map(|id| top_of.get(id).copied())
            .collect();
        tops.retain(|(id, _)| wanted.contains(id));
    }
    let placed: BTreeSet<i64> = tops.iter().map(|(id, _)| *id).collect();
    // The lines between them, each with whether it can be bent.
    let mut edges: Vec<Edge> = Vec::new();
    let mut lines: Vec<(i64, Vec<Point>)> = Vec::new();
    canvas.walk(|graphic, _| {
        let Some(line) = graphic.as_line() else {
            return;
        };
        let end = |end: &Option<diagrand_model::Connection>| -> Option<i64> {
            let top = *top_of.get(&end.as_ref()?.target)?;
            placed.contains(&top).then_some(top)
        };
        if let (Some(tail), Some(head)) = (end(&line.tail), end(&line.head))
            && tail != head
        {
            edges.push(Edge {
                tail,
                head,
                room: 0.0,
            });
            let via = line.points.get(1..line.points.len().saturating_sub(1));
            lines.push((graphic.id, via.unwrap_or_default().to_vec()));
        }
    });
    if edges.is_empty() {
        return Err(CommandError::BadValue(
            "no line joins any two of these objects, so there is nothing to lay them out by".into(),
        ));
    }
    // Room between ranks for the labels of the lines that join them.
    let across = matches!(
        settings.direction,
        crate::layout::Direction::Right | crate::layout::Direction::Left
    );
    canvas.walk(|graphic, _| {
        let Some(shape) = graphic.as_shape() else {
            return;
        };
        let (Some(label), Some(bounds)) = (&shape.label_of, graphic.bounds()) else {
            return;
        };
        if let Some(at) = lines.iter().position(|(line, _)| *line == label.line) {
            let room = if across { bounds.width } else { bounds.height };
            edges[at].room = edges[at].room.max(room);
        }
    });
    let nodes: Vec<Node> = tops
        .iter()
        .map(|(id, bounds)| Node {
            id: *id,
            width: bounds.width,
            height: bounds.height,
        })
        .collect();
    let placement = hierarchical(&nodes, &edges, settings);

    // The corner the whole had is the corner it keeps. Places are whole
    // points: a layout is not so exact that a third of a point means
    // anything, and whole numbers are easier to read and to line up with.
    let corner = Point::new(
        tops.iter()
            .map(|(_, bounds)| bounds.x)
            .fold(f64::INFINITY, f64::min),
        tops.iter()
            .map(|(_, bounds)| bounds.y)
            .fold(f64::INFINITY, f64::min),
    );
    let (mut effects, mut changed) = (Vec::new(), BTreeSet::new());
    for (id, centre) in &placement.centres {
        let Some((_, bounds)) = tops.iter().find(|(top, _)| top == id) else {
            continue;
        };
        let to = Point::new(
            (corner.x + centre.x - bounds.width / 2.0).round(),
            (corner.y + centre.y - bounds.height / 2.0).round(),
        );
        let by = Vec2::new(to.x - bounds.x, to.y - bounds.y);
        if by.x != 0.0 || by.y != 0.0 {
            let (moved, touched) = move_graphics(canvas, index, &[*id], by)?;
            effects.extend(moved);
            changed.extend(touched);
        }
    }
    for ((line, had), bends) in lines.iter().zip(&placement.bends) {
        let via: Vec<Point> = bends
            .iter()
            .map(|bend| Point::new((corner.x + bend.x).round(), (corner.y + bend.y).round()))
            .collect();
        // A line that cannot be bent (a curve drawn by hand, one that is
        // locked) is left as it is, and follows its ends as it can.
        if *had != via
            && let Ok((bent, touched)) = set_line_via(canvas, index, *line, &via)
        {
            effects.extend(bent);
            changed.extend(touched);
        }
    }
    Ok((effects, changed))
}

/// The most points a line is given to pass through by one command.
const MOST_VIA: usize = 64;

/// Gives a line the points it passes through between its ends, in order
/// from its tail, in place of any it had: none makes it run straight from
/// end to end again. This is how a line is bent, here as in OmniGraffle.
/// Returns what changed, as [`move_graphics`] does.
pub(crate) fn set_line_via(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    via: &[Point],
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    if via.iter().any(|at| !(at.x.is_finite() && at.y.is_finite())) {
        return Err(CommandError::BadValue("a place must be two numbers".into()));
    }
    if via.len() > MOST_VIA {
        return Err(CommandError::BadValue(format!(
            "a line passes through no more than {MOST_VIA} points"
        )));
    }
    let graphic = movable(canvas, index, id)?;
    let Some(line) = graphic.as_line() else {
        return Err(CommandError::BadValue(format!(
            "graphic #{id} is not a line, and cannot be bent"
        )));
    };
    if !line.control_points.is_empty() {
        return Err(CommandError::BadValue(format!(
            "line #{id} is a curve drawn by hand, with handles of its own at each point; \
             Diagrand cannot bend one yet"
        )));
    }
    let (Some(first), Some(last)) = (line.points.first(), line.points.last()) else {
        return Err(CommandError::BadValue(format!("line #{id} has no ends")));
    };
    let (first, last) = (*first, *last);
    let had = line.points.get(1..line.points.len().saturating_sub(1));
    let had = had.unwrap_or_default().to_vec();
    if had == via {
        return Ok((Vec::new(), BTreeSet::new()));
    }
    let said = |points: &[Point]| match points {
        [] => "none".to_owned(),
        points => {
            let points: Vec<String> = points.iter().map(|at| point_text(*at)).collect();
            points.join(" ")
        }
    };
    canvas.modify(id, |graphic| {
        if let GraphicKind::Line(line) = &mut graphic.kind {
            line.points = std::iter::once(first)
                .chain(via.iter().copied())
                .chain(std::iter::once(last))
                .collect();
            line.forget_route();
        }
    });
    let effects = vec![Effect {
        graphic: id,
        property: "via",
        before: said(&had),
        after: said(via),
    }];
    Ok((effects, BTreeSet::from([id])))
}

/// Reverses lines (OmniGraffle's Reverse, which "swaps the line's source
/// and destination"): each runs the other way, its points and handles in
/// the other order and what its ends were on swapped, its arrowheads
/// staying with its head and tail, so that it points back. Its labels stay
/// where they are, measured from its other end and on its other side.
pub(crate) fn reverse_lines(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    for id in ids {
        if movable(canvas, index, *id)?.as_line().is_none() {
            return Err(CommandError::BadValue(format!(
                "graphic #{id} is not a line, and runs no way to be reversed"
            )));
        }
    }
    let said = |line: &diagrand_model::Line| {
        let end = |connection: &Option<diagrand_model::Connection>, at: Option<&Point>| {
            match connection {
                Some(connection) => format!("#{}", connection.target),
                None => at.map_or_else(|| "nowhere".to_owned(), |at| point_text(*at)),
            }
        };
        format!(
            "from {} to {}",
            end(&line.tail, line.points.first()),
            end(&line.head, line.points.last())
        )
    };
    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    for id in ids {
        let mut before = String::new();
        let mut after = String::new();
        canvas.modify(*id, |graphic| {
            if let GraphicKind::Line(line) = &mut graphic.kind {
                before = said(line);
                line.points.reverse();
                // A segment's handles are offsets from its own two ends, so
                // the whole list reversed is right for the line reversed.
                line.control_points.reverse();
                std::mem::swap(&mut line.tail, &mut line.head);
                line.forget_route();
                after = said(line);
            }
        });
        let mut labels = Vec::new();
        canvas.walk(|graphic, _| {
            if graphic
                .as_shape()
                .and_then(|shape| shape.label_of.as_ref())
                .is_some_and(|label| label.line == *id)
            {
                labels.push(graphic.id);
            }
        });
        for label in labels {
            canvas.modify(label, |graphic| {
                if let GraphicKind::Shape(shape) = &mut graphic.kind
                    && let Some(on) = &mut shape.label_of
                {
                    on.position = 1.0 - on.position;
                    on.offset = -on.offset;
                }
            });
        }
        effects.push(Effect {
            graphic: *id,
            property: "direction",
            before,
            after,
        });
        changed.insert(*id);
    }
    Ok((effects, changed))
}

/// What of graphics is lined up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Along {
    /// Their left edges.
    Left,
    /// Their middles, on a line that runs up and down.
    Center,
    /// Their right edges.
    Right,
    /// Their top edges.
    Top,
    /// Their middles, on a line that runs across.
    Middle,
    /// Their bottom edges.
    Bottom,
}

/// Which way graphics are spread out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// In a row, from left to right.
    Across,
    /// In a column, from top to bottom.
    Down,
}

/// The graphics a command about arrangement is to move, each with the box
/// round it as drawn: those asked for that may be moved, once each, and
/// none that is inside another of them.
fn arrangeable(
    canvas: &Canvas,
    index: usize,
    ids: &[i64],
) -> Result<Vec<(i64, Rect)>, CommandError> {
    let mut chosen: Vec<i64> = Vec::new();
    for &id in ids {
        movable(canvas, index, id)?;
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    let mut boxes = Vec::new();
    for &id in &chosen {
        let inside_another = chosen.iter().any(|&other| {
            other != id && canvas.find(other).is_some_and(|other| other.contains(id))
        });
        if inside_another {
            continue;
        }
        let extent = canvas
            .find(id)
            .and_then(Frame::of)
            .map(|frame| frame.extent())
            .ok_or_else(|| {
                CommandError::BadValue(format!("graphic #{id} has nothing in it to place"))
            })?;
        boxes.push((id, extent));
    }
    Ok(boxes)
}

/// Lines graphics up with the first of them, which stays where it is.
/// Returns what moved, as [`move_graphics`] does.
pub(crate) fn align(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    along: Along,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    let boxes = arrangeable(canvas, index, ids)?;
    let Some(((_, anchor), rest)) = boxes.split_first().filter(|(_, rest)| !rest.is_empty()) else {
        return Err(CommandError::BadValue(
            "lining up takes at least two objects: the first stays, and the others line up \
             with it"
                .into(),
        ));
    };
    let place = |bounds: &Rect| match along {
        Along::Left => bounds.x,
        Along::Center => bounds.x + bounds.width / 2.0,
        Along::Right => bounds.max_x(),
        Along::Top => bounds.y,
        Along::Middle => bounds.y + bounds.height / 2.0,
        Along::Bottom => bounds.max_y(),
    };
    let moves: Vec<(i64, Vec2)> = rest
        .iter()
        .map(|(id, bounds)| {
            let by = place(anchor) - place(bounds);
            let by = match along {
                Along::Left | Along::Center | Along::Right => Vec2::new(by, 0.0),
                Along::Top | Along::Middle | Along::Bottom => Vec2::new(0.0, by),
            };
            (*id, by)
        })
        .collect();
    Ok(move_each(canvas, &moves))
}

/// Turns graphics over, left to right (`across`) or top to bottom: a shape
/// where it is, a group as a whole about its own middle, a line alone
/// about its own. Returns what was turned over and what moved, for
/// [`settle`].
pub(crate) fn flip(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    across: bool,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    let boxes = arrangeable(canvas, index, ids)?;
    let way = if across {
        "left to right"
    } else {
        "top to bottom"
    };
    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    for (id, extent) in boxes {
        let Some(graphic) = canvas.find(id) else {
            continue;
        };
        if graphic
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some())
        {
            return Err(CommandError::BadValue(format!(
                "#{id} is a label, which is not turned over; turn over its line"
            )));
        }
        let middle = extent.center();
        canvas.modify(id, |graphic| match graphic.kind {
            // A shape alone is turned over in its own frame, where it is.
            GraphicKind::Shape(_) => {
                if across {
                    graphic.flipped_horizontally = !graphic.flipped_horizontally;
                } else {
                    graphic.flipped_vertically = !graphic.flipped_vertically;
                }
            }
            _ => mirror(graphic, middle, across, &mut changed),
        });
        changed.insert(id);
        effects.push(Effect {
            graphic: id,
            property: "flip",
            before: String::new(),
            after: format!("turned over {way}"),
        });
    }
    Ok((effects, changed))
}

/// Puts a graphic where its mirror image is across a line through
/// `middle`, upright (`across`) or level, and turns it over: a shape is
/// turned over in its frame and its turn made the other way, a line's
/// points and handles are mirrored, and a group's members each so.
/// Labels are left: they follow their lines when the canvas is settled.
fn mirror(graphic: &mut Graphic, middle: Point, across: bool, changed: &mut BTreeSet<i64>) {
    let reflect = |point: Point| {
        if across {
            Point::new(2.0 * middle.x - point.x, point.y)
        } else {
            Point::new(point.x, 2.0 * middle.y - point.y)
        }
    };
    match &mut graphic.kind {
        GraphicKind::Shape(shape) => {
            if shape.label_of.is_some() {
                return;
            }
            let center = reflect(shape.bounds.center());
            shape.bounds = Rect::new(
                center.x - shape.bounds.width / 2.0,
                center.y - shape.bounds.height / 2.0,
                shape.bounds.width,
                shape.bounds.height,
            );
            // Mirrored on the canvas, a shape turned one way is turned the
            // other, and turned over in its own frame.
            if graphic.rotation != 0.0 {
                graphic.rotation = (-graphic.rotation).rem_euclid(360.0);
            }
            if across {
                graphic.flipped_horizontally = !graphic.flipped_horizontally;
            } else {
                graphic.flipped_vertically = !graphic.flipped_vertically;
            }
            changed.insert(graphic.id);
        }
        GraphicKind::Line(line) => {
            // An end that is attached is aimed again when the canvas is
            // settled, at where what it is attached to now is.
            let last = line.points.len().saturating_sub(1);
            let (tail, head) = (line.tail.is_some(), line.head.is_some());
            for (at, point) in line.points.iter_mut().enumerate() {
                if !((at == 0 && tail) || (at == last && head)) {
                    *point = reflect(*point);
                }
            }
            // A handle is an offset from its end, mirrored with it.
            for handle in &mut line.control_points {
                *handle = if across {
                    Point::new(-handle.x, handle.y)
                } else {
                    Point::new(handle.x, -handle.y)
                };
            }
            line.forget_route();
            changed.insert(graphic.id);
        }
        GraphicKind::Group(group) | GraphicKind::Table(group) => {
            for member in &mut group.members {
                mirror(Arc::make_mut(member), middle, across, changed);
            }
            changed.insert(graphic.id);
        }
        GraphicKind::Other(_) => {}
    }
}

/// Lines each graphic up with the canvas, as `along` says: its left edge
/// with the canvas's left, its middle with the canvas's, and so on. The
/// canvas must have a set size. Lines are left where they are, and follow
/// what they are attached to. Returns what moved, as [`move_graphics`]
/// does.
pub(crate) fn align_to_canvas(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    along: Along,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    let Some(size) = canvas
        .size
        .filter(|_| canvas.sizing() == diagrand_model::CanvasSizing::Fixed)
    else {
        return Err(CommandError::BadValue(
            "the canvas has no edges to line up with; give it a size first".into(),
        ));
    };
    let page = Rect::new(0.0, 0.0, size.width, size.height);
    let not_lines: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| {
            canvas
                .find(*id)
                .is_some_and(|graphic| graphic.as_line().is_none())
        })
        .collect();
    let boxes = arrangeable(canvas, index, &not_lines)?;
    let place = |bounds: &Rect| match along {
        Along::Left => bounds.x,
        Along::Center => bounds.x + bounds.width / 2.0,
        Along::Right => bounds.max_x(),
        Along::Top => bounds.y,
        Along::Middle => bounds.y + bounds.height / 2.0,
        Along::Bottom => bounds.max_y(),
    };
    let moves: Vec<(i64, Vec2)> = boxes
        .iter()
        .map(|(id, bounds)| {
            let by = place(&page) - place(bounds);
            let by = match along {
                Along::Left | Along::Center | Along::Right => Vec2::new(by, 0.0),
                Along::Top | Along::Middle | Along::Bottom => Vec2::new(0.0, by),
            };
            (*id, by)
        })
        .filter(|(_, by)| by.x.abs() > 1e-9 || by.y.abs() > 1e-9)
        .collect();
    Ok(move_each(canvas, &moves))
}

/// Puts the top left corner of each graphic's extent on the nearest point
/// of the canvas's grid. Lines are left where they are, and follow what
/// they are attached to. Returns what moved, as [`move_graphics`] does.
pub(crate) fn align_to_grid(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    let Some(spacing) = canvas
        .grid
        .spacing
        .filter(|spacing| spacing.is_finite() && *spacing > 0.0)
    else {
        return Err(CommandError::BadValue(
            "the canvas has no grid spacing to line up with; give it one first".into(),
        ));
    };
    let not_lines: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| {
            canvas
                .find(*id)
                .is_some_and(|graphic| graphic.as_line().is_none())
        })
        .collect();
    let boxes = arrangeable(canvas, index, &not_lines)?;
    let on_grid = |at: f64| (at / spacing).round() * spacing - at;
    let moves: Vec<(i64, Vec2)> = boxes
        .iter()
        .map(|(id, bounds)| (*id, Vec2::new(on_grid(bounds.x), on_grid(bounds.y))))
        .filter(|(_, by)| by.x.abs() > 1e-9 || by.y.abs() > 1e-9)
        .collect();
    Ok(move_each(canvas, &moves))
}

/// Spreads graphics out in a row or a column with the same gap between
/// each and the next. Lines among them are left where they are and not
/// counted (the owner's rule, 3 December 2026): those attached follow
/// what they are attached to. With no gap given, the two at the ends stay where
/// they are and the others are spaced between them. With one, the first
/// (the leftmost, or the topmost) stays and each of the others is put that
/// far beyond the one before. Returns what moved, as [`move_graphics`]
/// does.
pub(crate) fn distribute(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    axis: Axis,
    gap: Option<f64>,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    if gap.is_some_and(|gap| !gap.is_finite()) {
        return Err(CommandError::BadValue("a gap must be a number".into()));
    }
    let mut boxes = arrangeable(canvas, index, ids)?;
    boxes.retain(|(id, _)| {
        canvas
            .find(*id)
            .is_some_and(|graphic| graphic.as_line().is_none())
    });
    let least = if gap.is_some() { 2 } else { 3 };
    if boxes.len() < least {
        return Err(CommandError::BadValue(if gap.is_some() {
            "spacing takes at least two objects that are not lines".to_owned()
        } else {
            "spacing evenly takes at least three objects that are not lines: the two at the \
             ends stay, and the others are spaced between them. Or give the gap, for two or \
             more"
                .to_owned()
        }));
    }
    let span = |bounds: &Rect| match axis {
        Axis::Across => (bounds.x, bounds.width),
        Axis::Down => (bounds.y, bounds.height),
    };
    // In the order they lie in, whatever order they were named in.
    boxes.sort_by(|a, b| span(&a.1).0.total_cmp(&span(&b.1).0).then(a.0.cmp(&b.0)));
    let gap = gap.unwrap_or_else(|| {
        let (first, last) = (span(&boxes[0].1), span(&boxes[boxes.len() - 1].1));
        let between: f64 = boxes[1..boxes.len() - 1]
            .iter()
            .map(|(_, bounds)| span(bounds).1)
            .sum();
        (last.0 - (first.0 + first.1) - between) / (boxes.len() - 1) as f64
    });
    let mut moves = Vec::new();
    let mut next = span(&boxes[0].1).0;
    for (id, bounds) in &boxes {
        let (at, size) = span(bounds);
        let by = next - at;
        // Less than a hair is arithmetic, not a move.
        if by.abs() > 1e-9 {
            moves.push((
                *id,
                match axis {
                    Axis::Across => Vec2::new(by, 0.0),
                    Axis::Down => Vec2::new(0.0, by),
                },
            ));
        }
        next += size + gap;
    }
    Ok(move_each(canvas, &moves))
}

/// Makes graphics as wide (across) or as tall (down) as the widest or
/// tallest of them, each keeping its middle where it was. Lines, which
/// have no size of their own, are passed over. Returns what changed, as
/// [`move_graphics`] does.
pub(crate) fn match_size(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    axis: Axis,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    let mut boxes: Vec<(i64, Rect)> = Vec::new();
    for &id in ids {
        let graphic = movable(canvas, index, id)?;
        if graphic.as_line().is_some() || boxes.iter().any(|(seen, _)| *seen == id) {
            continue;
        }
        if let Some(bounds) = graphic.bounds() {
            boxes.push((id, bounds));
        }
    }
    if boxes.len() < 2 {
        return Err(CommandError::BadValue(
            "making the same size takes at least two objects that are not lines".into(),
        ));
    }
    let size = |bounds: &Rect| match axis {
        Axis::Across => bounds.width,
        Axis::Down => bounds.height,
    };
    let largest = boxes
        .iter()
        .map(|(_, bounds)| size(bounds))
        .fold(0.0, f64::max);
    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    for (id, bounds) in boxes {
        if size(&bounds) == largest {
            continue;
        }
        let grown = match axis {
            Axis::Across => Rect {
                x: bounds.x - (largest - bounds.width) / 2.0,
                width: largest,
                ..bounds
            },
            Axis::Down => Rect {
                y: bounds.y - (largest - bounds.height) / 2.0,
                height: largest,
                ..bounds
            },
        };
        let (said, moved) = set_bounds(canvas, index, id, grown)?;
        effects.extend(said);
        changed.extend(moved);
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

/// Stretches several graphics together, as if they were drawn on a sheet
/// of rubber the shape of `from` that is pulled to the shape of `to`: each
/// is moved and scaled by where it was on the sheet. A line's free ends
/// and the points it passes through go with the sheet; an end that is
/// attached stays with what it is attached to. Returns what changed, as
/// [`move_graphics`] does.
pub(crate) fn stretch(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    from: &Rect,
    to: &Rect,
) -> Result<(Vec<Effect>, BTreeSet<i64>), CommandError> {
    let finite = [from, to].iter().all(|rect| {
        [rect.x, rect.y, rect.width, rect.height]
            .iter()
            .all(|value| value.is_finite())
    });
    if !finite || to.width <= 0.0 || to.height <= 0.0 || from.width < 0.0 || from.height < 0.0 {
        return Err(CommandError::BadValue(
            "a size must be two numbers greater than nought".into(),
        ));
    }
    let mut chosen = Vec::new();
    for &id in ids {
        movable(canvas, index, id)?;
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    let map = Map::between(from, to);
    for id in chosen {
        let before = canvas
            .find(id)
            .map(|graphic| (graphic.bounds(), place(graphic)));
        canvas.modify(id, |graphic| apply(graphic, &map, &mut changed));
        let (Some((was, placed)), Some(graphic)) = (before, canvas.find(id)) else {
            continue;
        };
        let said = effects.len();
        match (was, graphic.bounds()) {
            (Some(old), Some(new)) => {
                if old.origin() != new.origin() {
                    effects.push(Effect {
                        graphic: id,
                        property: "position",
                        before: point_text(old.origin()),
                        after: point_text(new.origin()),
                    });
                }
                if old.size() != new.size() {
                    effects.push(Effect {
                        graphic: id,
                        property: "size",
                        before: size_text(&old),
                        after: size_text(&new),
                    });
                }
            }
            // A line has no box: it is said to have moved.
            _ => {
                let now = place(graphic);
                if now != placed {
                    effects.push(Effect {
                        graphic: id,
                        property: "position",
                        before: placed,
                        after: now,
                    });
                }
            }
        }
        // Whatever changed is said to have, or the change would not count
        // as one: a line whose points moved with nothing else to show it.
        if effects.len() == said && changed.contains(&id) {
            effects.push(Effect {
                graphic: id,
                property: "points",
                before: String::new(),
                after: String::new(),
            });
        }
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

/// Every graphic that changed, or that is in a group that changed: those
/// whose lines are to follow. One walk of the canvas, so that a canvas of
/// thousands of lines is not searched once for each end of each.
fn within(canvas: &Canvas, changed: &BTreeSet<i64>) -> BTreeSet<i64> {
    fn visit(graphic: &Graphic, inside: bool, changed: &BTreeSet<i64>, out: &mut BTreeSet<i64>) {
        let inside = inside || changed.contains(&graphic.id);
        if inside {
            out.insert(graphic.id);
        }
        for member in graphic.members() {
            visit(member, inside, changed, out);
        }
    }
    let mut out = changed.clone();
    for graphic in canvas.graphics() {
        visit(graphic, false, changed, &mut out);
    }
    out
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
        Some(magnet) => magnet_place(target, *magnet, canvas)?,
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
        let touched = within(canvas, &changed);
        let due: Vec<i64> = lines(canvas)
            .into_iter()
            .filter(|(id, tail, head)| {
                !aimed.contains(id)
                    && (changed.contains(id)
                        || [tail, head]
                            .into_iter()
                            .flatten()
                            .any(|target| touched.contains(target)))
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
    let routed = canvas.find(label.line).and_then(|line| route(line, canvas));
    let center = routed
        .as_ref()
        .and_then(|routed| routed.label_center(label.position, label.offset))?;
    if !(center.x.is_finite() && center.y.is_finite()) {
        return None;
    }
    // Turned as its orientation says, where the line now runs: what the
    // file says of its turn is what is drawn, and a label kept at an angle
    // to its line has that angle again (written as OmniGraffle's custom
    // angle, which it draws as it is).
    let direction = routed
        .as_ref()
        .and_then(|routed| routed.label_direction(label.position));
    let own = canvas.find(id).map_or(0.0, |graphic| graphic.rotation);
    let turn = diagrand_geom::label_turn(&label, own, direction);
    if turn != own {
        canvas.modify(id, |graphic| graphic.rotation = turn);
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
