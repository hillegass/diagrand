//! The selection tool: choosing graphics by pointing at them or by dragging
//! a box round them, moving them by dragging, resizing one by its handles,
//! moving the points of a line and putting its ends on shapes, and sliding
//! a label along its line.

use super::*;

/// One of the eight places a selected graphic is resized from: which of its
/// edges move with the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    /// -1 for the left edge, 1 for the right, 0 for neither.
    pub across: i8,
    /// -1 for the top edge, 1 for the bottom, 0 for neither.
    pub down: i8,
}

impl Handle {
    /// All eight, from the top left round the edge.
    pub const ALL: [Handle; 8] = [
        Handle::at(-1, -1),
        Handle::at(0, -1),
        Handle::at(1, -1),
        Handle::at(1, 0),
        Handle::at(1, 1),
        Handle::at(0, 1),
        Handle::at(-1, 1),
        Handle::at(-1, 0),
    ];

    const fn at(across: i8, down: i8) -> Self {
        Self { across, down }
    }

    /// The handle that moves these edges: -1, 0 or 1 across and down.
    #[cfg(test)]
    pub(super) const fn at_side(across: i8, down: i8) -> Self {
        Self::at(across, down)
    }

    /// The handle across the box from this one, which stays where it is
    /// while this one is dragged.
    fn opposite(self) -> Self {
        Self::at(-self.across, -self.down)
    }

    /// Where the handle is on a box.
    pub fn place(self, of: &Rect) -> Point {
        Point::new(
            of.x + of.width * f64::from(self.across + 1) / 2.0,
            of.y + of.height * f64::from(self.down + 1) / 2.0,
        )
    }

    /// The box with this handle's edges moved by a distance. No edge
    /// passes the one opposite: the box is never less than a point across.
    ///
    /// With `in_proportion`, a corner keeps the box the shape it was: it
    /// grows or shrinks by whichever of the two ways the pointer has gone
    /// farther, about the corner opposite.
    pub(super) fn pulled(self, from: &Rect, by: Vec2, in_proportion: bool) -> Rect {
        const LEAST: f64 = 1.0;
        let (mut left, mut right) = (from.x, from.max_x());
        let (mut top, mut bottom) = (from.y, from.max_y());
        match self.across {
            -1 => left = (left + by.x).min(right - LEAST),
            1 => right = (right + by.x).max(left + LEAST),
            _ => {}
        }
        match self.down {
            -1 => top = (top + by.y).min(bottom - LEAST),
            1 => bottom = (bottom + by.y).max(top + LEAST),
            _ => {}
        }
        let is_corner = self.across != 0 && self.down != 0;
        if in_proportion && is_corner && from.width > 0.0 && from.height > 0.0 {
            let grown = ((right - left) / from.width).max((bottom - top) / from.height);
            let (width, height) = (from.width * grown, from.height * grown);
            // The corner opposite the handle stays where it is.
            if self.across < 0 {
                left = right - width;
            } else {
                right = left + width;
            }
            if self.down < 0 {
                top = bottom - height;
            } else {
                bottom = top + height;
            }
        }
        Rect::new(left, top, right - left, bottom - top)
    }
}

/// What the selection tool is doing with the pointer while it is held
/// down.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Press {
    /// Dragging what is selected. `graphics` is what of it can be moved:
    /// all but labels, which go where their lines go. `drop` is a graphic
    /// to take out of the selection if the press ends without a drag: one
    /// that was pointed at with the adding key held when it was already
    /// selected.
    Moving {
        graphics: Vec<i64>,
        drop: Option<i64>,
        /// The top left corner of the graphic that was pointed at, which
        /// is what lands on the grid where the canvas has things snap.
        anchor: Option<Point>,
        /// What is moved and what is round it, to line it up with.
        guides: Guides,
    },
    /// Sliding a label along its line. `along` is the line as it shows, in
    /// straight pieces, and `was` where on it the label sat.
    Sliding {
        label: i64,
        along: Vec<Point>,
        was: f64,
    },
    /// Dragging a handle: of the one graphic selected, or of the box that
    /// holds all that is selected, which are then stretched together.
    /// `frame` is that box as it was when the pointer went down, and, for
    /// one graphic, how it is turned and mirrored.
    Resizing {
        graphics: Vec<i64>,
        handle: Handle,
        frame: Frame,
        /// What is round it, to line the edges dragged up with.
        guides: Guides,
    },
    /// Dragging a point of the one line selected that is not an end, or
    /// pressing it to choose it, with `extend` to add it to those chosen.
    Pointing {
        line: i64,
        point: usize,
        was: Point,
        extend: bool,
    },
    /// Dragging an end of the one line selected: its head, or else its
    /// tail. `over` is what the pointer is over that the end could be
    /// attached to.
    Ending {
        line: i64,
        head: bool,
        over: Option<EndPlace>,
    },
    /// Dragging a box out from a place where there was nothing, to choose
    /// whatever it touches. `had` is what was selected before and is kept:
    /// nothing, unless the adding key was held.
    Banding { had: Vec<i64> },
}

// Whether a graphic has a size of its own to change: a shape that is not a
/// label, a group or a table, standing upright.
fn sizable(graphic: &Graphic) -> bool {
    // A turned shape is resized in its own frame (`trying`). A turned
    // group or table is not yet: what is in it is placed in its turned
    // frame, and would have to be carried with it.
    let upright = graphic.rotation == 0.0;
    match &graphic.kind {
        GraphicKind::Shape(shape) => shape.label_of.is_none(),
        GraphicKind::Group(_) | GraphicKind::Table(_) => upright,
        _ => false,
    }
}

/// The points of a line that can be dragged, each with its number and
/// where it is caught at: the points it passes through, and its two ends.
/// An end that is attached is caught where the line meets what it is
/// attached to, which is where it shows, and not at the middle of that,
/// where it is aimed.
fn vertices(graphic: &Graphic, canvas: &Canvas) -> Vec<(usize, Point)> {
    let Some(line) = graphic.as_line() else {
        return Vec::new();
    };
    let last = line.points.len().saturating_sub(1);
    let shown = route(graphic, canvas).map(|routed| pieces(&routed.between));
    let shown = shown.as_deref().unwrap_or(&[]);
    line.points
        .iter()
        .copied()
        .enumerate()
        .map(|(index, at)| {
            let meets = if index == 0 && line.tail.is_some() {
                shown.first()
            } else if index == last && line.head.is_some() {
                shown.last()
            } else {
                None
            };
            (index, meets.copied().unwrap_or(at))
        })
        .collect()
}

fn label_line(graphic: &Graphic) -> Option<i64> {
    graphic
        .as_shape()
        .and_then(|shape| shape.label_of.as_ref())
        .map(|label| label.line)
}

/// A path in straight pieces: the points it passes through.
pub(super) fn pieces(path: &BezPath) -> Vec<Point> {
    let mut points = Vec::new();
    kurbo::flatten(path, 0.25, |element| match element {
        kurbo::PathEl::MoveTo(point) | kurbo::PathEl::LineTo(point) => points.push(point),
        _ => {}
    });
    points
}

/// How far along a run of straight pieces the place nearest a point is,
/// from 0 at its start to 1 at its end.
pub(super) fn share_along(along: &[Point], point: Point) -> f64 {
    let mut total = 0.0;
    let mut nearest = (f64::INFINITY, 0.0);
    for pair in along.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let length = from.distance(to);
        if length > 0.0 {
            let step = to - from;
            let t = ((point - from).dot(step) / (length * length)).clamp(0.0, 1.0);
            let distance = (from + step * t).distance(point);
            if distance < nearest.0 {
                nearest = (distance, total + length * t);
            }
        }
        total += length;
    }
    if total > 0.0 { nearest.1 / total } else { 0.0 }
}

/// A distance in whole points. Things dragged by hand land on whole
/// numbers, which is where someone would have put them.
fn whole(by: Vec2) -> Vec2 {
    Vec2::new(by.x.round(), by.y.round())
}

/// A distance kept to the one of across and down that is the greater.
fn straight(by: Vec2) -> Vec2 {
    if by.x.abs() >= by.y.abs() {
        Vec2::new(by.x, 0.0)
    } else {
        Vec2::new(0.0, by.y)
    }
}

/// The one graphic selected.
fn only<'a>(selection: &[i64], canvas: &'a Canvas) -> Option<&'a Graphic> {
    let [only] = selection else {
        return None;
    };
    canvas.find(*only)
}

/// What can be resized by handles, and the frame the handles are on: the
/// one graphic selected, with its own box turned and mirrored as it is, if
/// it has a size to change; or all that is selected, with the upright box
/// that holds them all, which stretches them together. A label is left
/// out: it goes where its line goes.
pub(super) fn resizable(selection: &[i64], canvas: &Canvas) -> Option<(Vec<i64>, Frame)> {
    // What is locked has no handles, and nothing with it is resized.
    if selection
        .iter()
        .any(|id| canvas.find(*id).is_some_and(|graphic| graphic.locked))
    {
        return None;
    }
    if let Some(graphic) = only(selection, canvas) {
        let frame = Frame::of(Some(graphic).filter(|graphic| sizable(graphic))?)?;
        return Some((vec![graphic.id], frame));
    }
    let mut graphics = Vec::new();
    let mut around: Option<Rect> = None;
    for id in selection {
        let Some(graphic) = canvas.find(*id).filter(|found| label_line(found).is_none()) else {
            continue;
        };
        // A line by the points it goes through; anything else by its box
        // as it is turned.
        let extent = match graphic.as_line() {
            Some(line) => {
                let across = line.points.iter().map(|point| point.x);
                let down = line.points.iter().map(|point| point.y);
                let (left, right) = (
                    across.clone().fold(f64::INFINITY, f64::min),
                    across.fold(f64::NEG_INFINITY, f64::max),
                );
                let (top, bottom) = (
                    down.clone().fold(f64::INFINITY, f64::min),
                    down.fold(f64::NEG_INFINITY, f64::max),
                );
                (left <= right).then(|| Rect::new(left, top, right - left, bottom - top))
            }
            None => Frame::of(graphic).map(|frame| frame.extent()),
        };
        if let Some(extent) = extent {
            around = Some(around.map_or(extent, |so_far| so_far.union(&extent)));
            graphics.push(*id);
        }
    }
    // A box with no width or no height cannot be stretched that way.
    let around = around.filter(|around| around.width > 0.0 && around.height > 0.0)?;
    (graphics.len() >= 2).then_some((graphics, Frame::upright(around)))
}

/// The pointer goes down with the selection tool in hand. Returns what the
/// tool now holds, if it holds the pointer, and what came of it.
pub(super) fn down(
    _pointer: &Pointer,
    selection: &mut Vec<i64>,
    canvas: &Canvas,
    point: Point,
    reach: f64,
    extend: bool,
    clicks: u8,
) -> (Option<Press>, Down) {
    // What lies over the picture comes first: a point of the line
    // selected, or a handle of the shape selected.
    if let Some(line) = only(selection, canvas) {
        let points = vertices(line, canvas);
        let last = points.len().saturating_sub(1);
        let nearest = points
            .into_iter()
            .map(|(index, at)| (at.distance(point), index, at))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((distance, index, was)) = nearest
            && distance <= reach
        {
            // An end can be put on a shape, or taken off one; a point
            // on the way is only moved.
            let press = if index == 0 || index == last {
                Press::Ending {
                    line: line.id,
                    head: index == last,
                    over: None,
                }
            } else {
                Press::Pointing {
                    line: line.id,
                    point: index,
                    was,
                    extend,
                }
            };
            return (Some(press), Down::Held { selected: None });
        }
    }
    if let Some((graphics, frame)) = resizable(selection, canvas) {
        // Where each handle is on the canvas, the shape turned as it is.
        let turn = frame.to_canvas();
        let nearest = Handle::ALL
            .into_iter()
            .map(|handle| ((turn * handle.place(&frame.bounds)).distance(point), handle))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((distance, handle)) = nearest
            && distance <= reach
        {
            let press = Press::Resizing {
                guides: Guides::of(canvas, &graphics),
                graphics,
                handle,
                frame,
            };
            return (Some(press), Down::Held { selected: None });
        }
    }
    // A locked thing is chosen by a click, so that it can be unlocked or
    // looked at, but neither dragged nor resized: the click goes no
    // further (the owner found a locked shape could not be chosen, and so
    // not unlocked, 4 December 2026). What is on a locked layer is not.
    if hit(canvas, point, reach).is_none()
        && let Some(id) = locked_at(canvas, point, reach)
    {
        let was = selection.clone();
        if !extend {
            *selection = vec![id];
        } else if let Some(at) = selection.iter().position(|chosen| *chosen == id) {
            selection.remove(at);
        } else {
            selection.push(id);
        }
        let selected = (*selection != was).then(|| selection.clone());
        return (None, Down::Held { selected });
    }
    let Some(id) = hit(canvas, point, reach) else {
        // On nothing: what was selected goes, unless the adding key
        // is held, and a drag from here draws a box to choose by.
        let selected = (!extend && !selection.is_empty()).then(|| {
            selection.clear();
            Vec::new()
        });
        let press = Press::Banding {
            had: selection.clone(),
        };
        return (Some(press), Down::Held { selected });
    };
    let was = selection.clone();
    // A double click on a shape is to type over its words; on a group, or
    // a table, over those of the shape in it under the pointer, the group
    // staying what is selected (the owner's rule, 3 December 2026).
    if clicks >= 2 {
        let mut inner = id;
        while canvas.find(inner).is_some_and(|found| {
            matches!(found.kind, GraphicKind::Group(_) | GraphicKind::Table(_))
        }) {
            match diagrand_engine::hit::hit_within(canvas, inner, point, reach) {
                Some(member) => inner = member,
                None => break,
            }
        }
        if canvas.find(inner).is_some_and(writable) {
            *selection = vec![id];
            let down = Down::Edit {
                graphic: inner,
                selected: (*selection != was).then(|| selection.clone()),
            };
            return (None, down);
        }
    }
    // A double click on a line gives it a point there, to drag by.
    if clicks >= 2
        && canvas
            .find(id)
            .is_some_and(|found| found.as_line().is_some())
    {
        *selection = vec![id];
        let down = Down::Asked {
            gesture: Gesture::AddPoint {
                line: id,
                at: Point::new(point.x.round(), point.y.round()),
            },
            selected: (*selection != was).then(|| selection.clone()),
        };
        return (None, down);
    }
    let mut drop = None;
    if extend {
        // The key adds what is not selected. What is selected already
        // is taken away, but only when the pointer is let go without
        // having dragged: with the same key held, a drag moves it.
        if selection.contains(&id) {
            drop = Some(id);
        } else {
            selection.push(id);
        }
    } else if !selection.contains(&id) {
        *selection = vec![id];
    }
    // A label alone is slid along its line. It cannot be moved any
    // other way, since it goes where its line goes: so among other
    // things selected it stays put while they are dragged.
    let line_of = |id: i64| canvas.find(id).and_then(label_line);
    let sliding = (*selection == [id])
        .then(|| line_of(id))
        .flatten()
        .and_then(|line| {
            let routed = route(canvas.find(line)?, canvas)?;
            let label = canvas.find(id)?.as_shape()?.label_of.as_ref()?;
            Some(Press::Sliding {
                label: id,
                along: pieces(&routed.between),
                was: label.position,
            })
        });
    let press = sliding.unwrap_or_else(|| {
        let graphics: Vec<i64> = selection
            .iter()
            .copied()
            .filter(|other| line_of(*other).is_none())
            .collect();
        Press::Moving {
            guides: Guides::of(canvas, &graphics),
            graphics,
            drop,
            anchor: canvas
                .find(id)
                .and_then(Graphic::bounds)
                .map(|bounds| Point::new(bounds.x, bounds.y)),
        }
    });
    let down = Down::Held {
        selected: (*selection != was).then(|| selection.clone()),
    };
    (Some(press), down)
}

/// The box dragged out so far, if one is being dragged.
fn band(press: &Press, pointer: &Pointer) -> Option<Rect> {
    let by = pointer.dragged()?;
    matches!(press, Press::Banding { .. }).then(|| {
        Rect::new(
            pointer.from.x.min(pointer.to.x),
            pointer.from.y.min(pointer.to.y),
            by.x.abs(),
            by.y.abs(),
        )
    })
}

/// Looks at the canvas for what the drag has come to. For an end of a line
/// it finds what the pointer is over that the end could be attached to.
/// For a box being dragged out it chooses what the box touches, with what
/// was kept from before, and returns the selection if that changed it.
pub(super) fn follow(
    press: &mut Press,
    pointer: &Pointer,
    selection: &mut Vec<i64>,
    canvas: &Canvas,
) -> Option<Vec<i64>> {
    if let Press::Ending { line, head, over } = press {
        // Not the line itself, which is under the pointer too, and not
        // what its other end is on: a line does not join a thing to
        // itself.
        let found = canvas.find(*line).and_then(Graphic::as_line);
        let far = found.and_then(|ends| {
            let other = if *head { &ends.tail } else { &ends.head };
            other.as_ref().map(|connection| connection.target)
        });
        // A line whose ends may not be attached (OmniGraffle's "Allow
        // connections to other objects", off) is let go where it is.
        let connects = found.is_some_and(|line| line.ends_connect);
        let but = [Some(*line), far].into_iter().flatten().collect::<Vec<_>>();
        *over = pointer
            .dragged()
            .filter(|_| connects)
            .and_then(|_| end_at(canvas, pointer.to, &but, magnet_reach(pointer)));
        return None;
    }
    let Press::Banding { had } = &*press else {
        return None;
    };
    let mut chosen = had.clone();
    if let Some(band) = band(press, pointer) {
        for id in touched(canvas, &band) {
            if !chosen.contains(&id) {
                chosen.push(id);
            }
        }
    }
    (chosen != *selection).then(|| {
        *selection = chosen.clone();
        chosen
    })
}

/// What the press would come to if the pointer were let go now, having
/// been dragged by a distance.
pub(super) fn trying(press: &Press, pointer: &Pointer, by: Vec2) -> Option<Gesture> {
    match press {
        // A box chooses; it changes nothing in the document.
        Press::Banding { .. } => None,
        Press::Moving { graphics, .. } => {
            let (by, _) = moved_by(press, pointer, by);
            // With the key that copies held, the copy is what moves (the
            // owner's wish, 3 December 2026).
            (by != Vec2::ZERO && !graphics.is_empty()).then(|| {
                if pointer.copy {
                    Gesture::Copy {
                        graphics: graphics.clone(),
                        by,
                    }
                } else {
                    Gesture::Move {
                        graphics: graphics.clone(),
                        by,
                    }
                }
            })
        }
        Press::Sliding { label, along, was } => {
            // To the place on the line nearest the pointer, to the
            // nearest hundredth of the way along.
            let position = (share_along(along, pointer.to) * 100.0).round() / 100.0;
            ((position - was).abs() > 0.004).then_some(Gesture::SlideLabel {
                label: *label,
                position,
            })
        }
        Press::Resizing {
            graphics, frame, ..
        } => {
            let bounds = &frame.bounds;
            let (pulled, _) = resized(press, pointer, by);
            // One graphic is given the box; several are stretched as
            // the box that holds them is.
            (pulled != *bounds).then(|| match graphics.as_slice() {
                [graphic] => Gesture::Resize {
                    graphic: *graphic,
                    bounds: pulled,
                },
                _ => Gesture::Stretch {
                    graphics: graphics.clone(),
                    from: *bounds,
                    to: pulled,
                },
            })
        }
        Press::Pointing {
            line, point, was, ..
        } => {
            let by = if pointer.constrain { straight(by) } else { by };
            let to = match pointer.grid {
                Some(_) => pointer.snapped(*was + by),
                None => *was + whole(by),
            };
            (to != *was).then_some(Gesture::MovePoint {
                line: *line,
                point: *point,
                to,
            })
        }
        // Onto what the pointer is over, or else to where it is.
        Press::Ending { line, head, over } => Some(Gesture::SetEnd {
            line: *line,
            head: *head,
            to: over.unwrap_or_else(|| EndPlace::Free(pointer.snapped(pointer.to))),
        }),
    }
}

/// The graphic to take out of the selection if a press ends without a
/// drag: one pointed at with the adding key when it was selected already.
pub(super) fn dropped(press: &Press) -> Option<i64> {
    match press {
        Press::Moving { drop, .. } => *drop,
        _ => None,
    }
}

/// What to draw over a canvas to show what is selected on it, and what the
/// selection tool is doing, if it holds the pointer.
pub(super) fn overlay(
    press: Option<&Press>,
    pointer: &Pointer,
    selection: &[i64],
    points: &[usize],
    canvas: &Canvas,
) -> Overlay {
    let mut overlay = Overlay::default();
    for id in selection {
        let Some(graphic) = canvas.find(*id) else {
            continue;
        };
        if graphic.as_line().is_some() {
            if let Some(routed) = route(graphic, canvas) {
                overlay.lines.push(routed.path);
            }
        } else if label_line(graphic).is_some() {
            // A label, where it is drawn, and turned as it is drawn.
            if let Some(place) = label_place(graphic, canvas) {
                let label = graphic.as_shape().and_then(|shape| shape.label_of.as_ref());
                let turn = label.map_or(graphic.rotation, |label| {
                    let direction = canvas
                        .find(label.line)
                        .and_then(|line| route(line, canvas))
                        .and_then(|routed| routed.label_direction(label.position));
                    diagrand_geom::label_turn(label, graphic.rotation, direction)
                });
                if turn == 0.0 {
                    overlay.boxes.push(place);
                } else {
                    let frame = Frame {
                        bounds: place,
                        rotation: turn,
                        flipped_horizontally: false,
                        flipped_vertically: false,
                    };
                    let corners = kurbo::Rect::new(place.x, place.y, place.max_x(), place.max_y());
                    overlay
                        .outlines
                        .push(frame.to_canvas() * kurbo::Shape::to_path(&corners, 0.1));
                }
            }
        } else {
            outlines(graphic, canvas, &mut overlay.outlines);
        }
    }
    if let Some(only) = only(selection, canvas) {
        let vertices = vertices(only, canvas);
        // The points chosen are drawn filled.
        overlay.chosen = vertices
            .iter()
            .filter(|(index, _)| points.contains(index))
            .map(|(_, at)| *at)
            .collect();
        overlay.points = vertices.into_iter().map(|(_, at)| at).collect();
    }
    // While it is being moved, a shape has no handles to catch at.
    let moving = matches!(press, Some(Press::Moving { .. })) && pointer.dragged().is_some();
    if !moving && let Some((_, frame)) = resizable(selection, canvas) {
        overlay.handles = Some(frame.bounds);
        overlay.handles_turn = frame.to_canvas();
    }
    overlay.band = press.and_then(|press| band(press, pointer));
    // While something is moved or resized, what it has been lined up
    // with.
    if let (Some(press), Some(by)) = (press, pointer.dragged()) {
        overlay.guides = match press {
            Press::Moving { .. } => moved_by(press, pointer, by).1,
            Press::Resizing { .. } => resized(press, pointer, by).1,
            _ => Vec::new(),
        };
    }
    if let Some(Press::Ending { over, .. }) = press {
        show_end(&mut overlay, canvas, *over);
    }
    overlay
}

/// The outline of a graphic as it is drawn, turned and flipped with it; of
/// a group, its members'; of anything else, its box.
pub(super) fn outlines(graphic: &Graphic, canvas: &Canvas, into: &mut Vec<BezPath>) {
    match &graphic.kind {
        GraphicKind::Group(group) => {
            for member in &group.members {
                outlines(member, canvas, into);
            }
        }
        GraphicKind::Line(_) => {
            if let Some(routed) = route(graphic, canvas) {
                into.push(routed.path);
            }
        }
        GraphicKind::Shape(shape) => {
            if let Some(frame) = Frame::of(graphic) {
                let drawn =
                    diagrand_geom::outline(shape, graphic.style.stroke.corner_radius, Some(canvas));
                into.push(frame.to_canvas() * drawn.stroke);
            }
        }
        _ => {
            if let Some(frame) = Frame::of(graphic) {
                into.push(kurbo::Shape::to_path(
                    &kurbo::Rect::from(frame.extent()),
                    0.1,
                ));
            }
        }
    }
}

/// How far what is being moved goes, and the guides that show what it
/// has been lined up with: straight across or down with the key that
/// constrains; onto the grid where the canvas snaps to one; and otherwise
/// to whole points, and then, where an edge or the middle comes within
/// reach of another shape's, onto it (the smart guides).
pub(super) fn moved_by(press: &Press, pointer: &Pointer, by: Vec2) -> (Vec2, Vec<kurbo::Line>) {
    let Press::Moving { anchor, guides, .. } = press else {
        return (by, Vec::new());
    };
    // Straight across or straight down, with the key held.
    let by = if pointer.constrain { straight(by) } else { by };
    // Where things snap to the grid, what was pointed at lands on it; the
    // way it is not moving, it stays as it is.
    match (pointer.grid, anchor) {
        (Some(_), Some(anchor)) => {
            let lands = pointer.snapped(*anchor + by) - *anchor;
            let by = Vec2::new(
                if by.x == 0.0 { 0.0 } else { lands.x },
                if by.y == 0.0 { 0.0 } else { lands.y },
            );
            (by, Vec::new())
        }
        _ => {
            let by = whole(by);
            // Only the ways it is moving: straight across stays level.
            let ways = (
                !(pointer.constrain && by.x == 0.0),
                !(pointer.constrain && by.y == 0.0),
            );
            guides.snap(by, pointer.slack, ways)
        }
    }
}

/// What is being moved, and the shapes round it it may be lined up with,
/// each by the box it is drawn in.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Guides {
    moving: Option<Rect>,
    others: Vec<Rect>,
    /// The canvas's ruler guides: the x of each that runs up and down,
    /// and the y of each that runs across.
    upright: Vec<f64>,
    level: Vec<f64>,
}

impl Guides {
    /// For moving these graphics on a canvas: the box round them, and the
    /// box of everything else that shows and is not a line or a label.
    fn of(canvas: &Canvas, moving: &[i64]) -> Self {
        let extent = |graphic: &Graphic| Frame::of(graphic).map(|frame| frame.extent());
        let moving_box = moving
            .iter()
            .filter_map(|id| canvas.find(*id))
            .filter(|graphic| graphic.as_line().is_none())
            .filter_map(extent)
            .reduce(|so_far, next| so_far.union(&next));
        let others = canvas
            .layers
            .iter()
            .filter(|layer| layer.visible)
            .flat_map(|layer| &layer.graphics)
            .filter(|graphic| !moving.contains(&graphic.id))
            .filter(|graphic| graphic.as_line().is_none() && label_line(graphic).is_none())
            .filter_map(|graphic| extent(graphic))
            .collect();
        Self {
            moving: moving_box,
            others,
            upright: canvas.vertical_guides.clone(),
            level: canvas.horizontal_guides.clone(),
        }
    }

    /// The place nearest `at` (across, or down) among the edges and
    /// middles of the shapes round about, within `reach`, and a line
    /// through it from `box_` to that shape: for an edge being dragged.
    fn edge(&self, at: f64, across: bool, box_: &Rect, reach: f64) -> Option<(f64, kurbo::Line)> {
        let places = |rect: &Rect| {
            if across {
                [rect.x, rect.x + rect.width / 2.0, rect.max_x()]
            } else {
                [rect.y, rect.y + rect.height / 2.0, rect.max_y()]
            }
        };
        let guides = if across { &self.upright } else { &self.level };
        let (place, other) = self
            .others
            .iter()
            .flat_map(|other| places(other).map(|place| (place, Some(other))))
            .chain(guides.iter().map(|place| (*place, None)))
            .filter(|(place, _)| (place - at).abs() <= reach)
            .min_by(|a, b| (a.0 - at).abs().total_cmp(&(b.0 - at).abs()))?;
        // From the box to what it met; for a ruler guide, along the box.
        let line = match (across, other) {
            (true, Some(other)) => kurbo::Line::new(
                (place, box_.y.min(other.y)),
                (place, box_.max_y().max(other.max_y())),
            ),
            (true, None) => kurbo::Line::new((place, box_.y), (place, box_.max_y())),
            (false, Some(other)) => kurbo::Line::new(
                (box_.x.min(other.x), place),
                (box_.max_x().max(other.max_x()), place),
            ),
            (false, None) => kurbo::Line::new((box_.x, place), (box_.max_x(), place)),
        };
        Some((place, line))
    }

    /// The distance moved, brought onto the nearest edge or middle of
    /// another shape within `reach` each way that is moving, and a line
    /// for each that it now meets.
    fn snap(&self, by: Vec2, reach: f64, ways: (bool, bool)) -> (Vec2, Vec<kurbo::Line>) {
        let Some(moving) = self.moving else {
            return (by, Vec::new());
        };
        // The three places across (or down) of a box, and of another's:
        // the nearest pair within reach, how far apart, and which other.
        // `None` for the other is a ruler guide.
        let nearest = |mine: [f64; 3], theirs: &dyn Fn(&Rect) -> [f64; 3], guides: &[f64]| {
            let mut best: Option<(f64, f64, Option<usize>)> = None;
            let places = self
                .others
                .iter()
                .enumerate()
                .flat_map(|(index, other)| theirs(other).map(|place| (place, Some(index))))
                .chain(guides.iter().map(|place| (*place, None)));
            for (place, other) in places {
                for at in mine {
                    let off = place - at;
                    if off.abs() <= reach && best.is_none_or(|(was, ..)| off.abs() < was.abs()) {
                        best = Some((off, place, other));
                    }
                }
            }
            best
        };
        let across = |rect: &Rect| [rect.x, rect.x + rect.width / 2.0, rect.max_x()];
        let down = |rect: &Rect| [rect.y, rect.y + rect.height / 2.0, rect.max_y()];
        let moved = Rect {
            x: moving.x + by.x,
            y: moving.y + by.y,
            ..moving
        };
        let mut by = by;
        let found_x = ways
            .0
            .then(|| nearest(across(&moved), &across, &self.upright))
            .flatten();
        let found_y = ways
            .1
            .then(|| nearest(down(&moved), &down, &self.level))
            .flatten();
        if let Some((off, ..)) = found_x {
            by.x += off;
        }
        if let Some((off, ..)) = found_y {
            by.y += off;
        }
        let landed = Rect {
            x: moving.x + by.x,
            y: moving.y + by.y,
            ..moving
        };
        let mut lines = Vec::new();
        // A line from the shape to what it met; for a ruler guide, along
        // the shape.
        let span = |other: Option<usize>| other.map(|index| &self.others[index]);
        if let Some((_, x, other)) = found_x {
            let (top, bottom) = match span(other) {
                Some(other) => (landed.y.min(other.y), landed.max_y().max(other.max_y())),
                None => (landed.y, landed.max_y()),
            };
            lines.push(kurbo::Line::new((x, top), (x, bottom)));
        }
        if let Some((_, y, other)) = found_y {
            let (left, right) = match span(other) {
                Some(other) => (landed.x.min(other.x), landed.max_x().max(other.max_x())),
                None => (landed.x, landed.max_x()),
            };
            lines.push(kurbo::Line::new((left, y), (right, y)));
        }
        (by, lines)
    }
}

/// The box a handle being dragged gives, and the guides that show what its
/// edges have been lined up with. A turned shape is resized in its own
/// frame and put where the handle across from the one dragged stays; an
/// upright one has the edges dragged brought to whole points, or to the
/// grid where the canvas snaps to one, or else onto another shape's edges
/// and middles within reach (the smart guides). One kept in proportion is
/// left as the proportion makes it.
pub(super) fn resized(press: &Press, pointer: &Pointer, by: Vec2) -> (Rect, Vec<kurbo::Line>) {
    let Press::Resizing {
        handle,
        frame,
        guides,
        ..
    } = press
    else {
        return (Rect::new(0.0, 0.0, 0.0, 0.0), Vec::new());
    };
    let bounds = &frame.bounds;
    // A turned shape is resized in its own frame: the drag as the shape
    // sees it, upright.
    let turn = frame.to_canvas();
    let upright = frame.is_upright();
    let by = if upright {
        by
    } else {
        let back = turn.inverse();
        back * (pointer.from + by) - back * pointer.from
    };
    let pulled = handle.pulled(bounds, by, pointer.constrain);
    // To whole points, as a move is; or, where things snap to the grid,
    // the edges that are dragged go to its lines. A shape kept in
    // proportion cannot have both, and is; nor can a turned one, whose
    // edges do not lie along the grid.
    let grid = pointer.grid.filter(|_| !pointer.constrain && upright);
    let edge = |value: f64, dragged: bool| settled(value, grid.filter(|_| dragged));
    let mut left = edge(pulled.x, handle.across < 0);
    let mut top = edge(pulled.y, handle.down < 0);
    let mut right = edge(pulled.max_x(), handle.across > 0);
    let mut bottom = edge(pulled.max_y(), handle.down > 0);
    // Where there is no grid, the edges dragged go onto those of the
    // shapes round about, within reach.
    let mut lines = Vec::new();
    if upright && grid.is_none() && pointer.grid.is_none() && !pointer.constrain {
        let reach = pointer.slack;
        let now = Rect::new(left, top, right - left, bottom - top);
        if handle.across != 0 {
            let at = if handle.across < 0 { left } else { right };
            if let Some((to, line)) = guides.edge(at, true, &now, reach) {
                if handle.across < 0 {
                    left = to;
                } else {
                    right = to;
                }
                lines.push(line);
            }
        }
        if handle.down != 0 {
            let at = if handle.down < 0 { top } else { bottom };
            if let Some((to, line)) = guides.edge(at, false, &now, reach) {
                if handle.down < 0 {
                    top = to;
                } else {
                    bottom = to;
                }
                lines.push(line);
            }
        }
    }
    let mut pulled = Rect::new(
        left.min(right - 1.0),
        top.min(bottom - 1.0),
        (right - left).max(1.0),
        (bottom - top).max(1.0),
    );
    // A turned shape turns about its middle, which moves as it is
    // resized: it is put where the handle across from the one dragged
    // stays where it was on the canvas.
    if !upright {
        let stays = handle.opposite();
        let was = turn * stays.place(bounds);
        let now = Frame {
            bounds: pulled,
            ..*frame
        }
        .to_canvas()
            * stays.place(&pulled);
        pulled.x += was.x - now.x;
        pulled.y += was.y - now.y;
    }
    (pulled, lines)
}

/// The frontmost graphic at a point that is locked itself, on a layer that
/// shows and is not locked, if nothing else is in front of it there.
fn locked_at(canvas: &Canvas, point: Point, reach: f64) -> Option<i64> {
    let id = diagrand_engine::hit::hits(canvas, point, reach, true)
        .into_iter()
        .next()?;
    let layer = canvas
        .layers
        .iter()
        .find(|layer| layer.graphics.iter().any(|top| top.id == id))?;
    (!layer.locked && canvas.find(id)?.locked).then_some(id)
}
