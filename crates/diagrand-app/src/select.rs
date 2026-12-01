//! The selection tool: choosing graphics by pointing at them, moving them
//! by dragging, resizing one by its handles, moving the points of a line,
//! and sliding a label along its line.
//!
//! This is plain logic with nothing of the toolkit in it. The canvas widget
//! tells it where the pointer went down, where it is dragged and when it is
//! let go, all in the canvas's own coordinates. It says what a press would
//! come to if it ended now ([`SelectTool::trying`]), so that the window can
//! show the document as it would be, and at the end what it did come to
//! ([`SelectTool::up`]). The document is not changed here: what a press
//! comes to is a [`Gesture`], which the window turns into a command.
//!
//! What is drawn over the picture ([`SelectTool::overlay`]) is worked out
//! from the canvas it is given and nothing else. While something is being
//! dragged the window gives the canvas as it would be, so the boxes and the
//! picture agree.

use diagrand_engine::hit::{hit, label_place};
use diagrand_geom::{Frame, route};
use diagrand_model::{BezPath, Canvas, Graphic, GraphicKind, Point, Rect, Vec2};

/// What a press of the pointer came to, or would come to.
#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    /// Other graphics are selected now.
    Select(Vec<i64>),
    /// The selected graphics were dragged by a distance.
    Move { graphics: Vec<i64>, by: Vec2 },
    /// A graphic was given new bounds by one of its handles.
    Resize { graphic: i64, bounds: Rect },
    /// A point of a line, counting from 0 at its tail, was dragged to a
    /// place.
    MovePoint { line: i64, point: usize, to: Point },
    /// A line is to have one more point to pass through, at a place.
    AddPoint { line: i64, at: Point },
    /// A label was slid along its line to a place on it: 0 at the line's
    /// tail, 1 at its head.
    SlideLabel { label: i64, position: f64 },
}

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
    fn pulled(self, from: &Rect, by: Vec2, in_proportion: bool) -> Rect {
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

/// What the pointer is doing while it is held down.
#[derive(Debug, Clone, PartialEq)]
enum Press {
    /// Nothing of the tool's.
    Idle,
    /// Dragging what is selected. `graphics` is what of it can be moved:
    /// all but labels, which go where their lines go. `drop` is a graphic
    /// to take out of the selection if the press ends without a drag: one
    /// that was pointed at with the adding key held when it was already
    /// selected.
    Moving {
        graphics: Vec<i64>,
        drop: Option<i64>,
    },
    /// Sliding a label along its line. `along` is the line as it shows, in
    /// straight pieces, and `was` where on it the label sat.
    Sliding {
        label: i64,
        along: Vec<Point>,
        was: f64,
    },
    /// Dragging a handle of the one graphic selected.
    Resizing {
        graphic: i64,
        handle: Handle,
        bounds: Rect,
    },
    /// Dragging a point of the one line selected.
    Pointing { line: i64, point: usize, was: Point },
}

/// What came of the pointer going down.
#[derive(Debug, Clone, PartialEq)]
pub enum Down {
    /// It went down on something, which the tool now holds. `selected` is
    /// the new selection if that changed it.
    Held { selected: Option<Vec<i64>> },
    /// It went down on nothing. `selected` is the new, empty selection if
    /// there was one to lose. What a drag from here does is not the tool's
    /// affair.
    Missed { selected: Option<Vec<i64>> },
    /// It went down a second time on a line, which is to have a point
    /// added where it was pointed at. `selected` is as for `Held`.
    Asked {
        gesture: Gesture,
        selected: Option<Vec<i64>>,
    },
}

/// What to draw over the picture.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Overlay {
    /// A box round each selected graphic that is not a line.
    pub boxes: Vec<Rect>,
    /// The box that has handles: that of the one graphic selected, if it
    /// can be resized.
    pub handles: Option<Rect>,
    /// Each selected line, as it runs: it is drawn over itself to show
    /// that it is chosen.
    pub lines: Vec<BezPath>,
    /// The points of the one line selected that can be dragged.
    pub points: Vec<Point>,
}

/// The selection tool.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectTool {
    selection: Vec<i64>,
    press: Press,
    /// Where the pointer went down, and where it is now.
    from: Point,
    to: Point,
    /// Whether the key that constrains a drag is held.
    constrain: bool,
    /// How far the pointer must go before a press is a drag, in points.
    slack: f64,
}

impl Default for SelectTool {
    fn default() -> Self {
        Self {
            selection: Vec::new(),
            press: Press::Idle,
            from: Point::ZERO,
            to: Point::ZERO,
            constrain: false,
            slack: 0.0,
        }
    }
}

/// Whether a graphic has a size of its own to change: a shape that is not a
/// label, a group or a table, standing upright.
fn sizable(graphic: &Graphic) -> bool {
    let upright = graphic.rotation == 0.0;
    match &graphic.kind {
        GraphicKind::Shape(shape) => shape.label_of.is_none() && upright,
        GraphicKind::Group(_) | GraphicKind::Table(_) => upright,
        _ => false,
    }
}

/// The points of a line that can be dragged, each with its number: the
/// points it passes through, and an end that is attached to nothing.
fn vertices(graphic: &Graphic) -> Vec<(usize, Point)> {
    let Some(line) = graphic.as_line() else {
        return Vec::new();
    };
    let last = line.points.len().saturating_sub(1);
    line.points
        .iter()
        .copied()
        .enumerate()
        .filter(|(index, _)| {
            !((*index == 0 && line.tail.is_some()) || (*index == last && line.head.is_some()))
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
fn pieces(path: &BezPath) -> Vec<Point> {
    let mut points = Vec::new();
    kurbo::flatten(path, 0.25, |element| match element {
        kurbo::PathEl::MoveTo(point) | kurbo::PathEl::LineTo(point) => points.push(point),
        _ => {}
    });
    points
}

/// How far along a run of straight pieces the place nearest a point is,
/// from 0 at its start to 1 at its end.
fn share_along(along: &[Point], point: Point) -> f64 {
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

impl SelectTool {
    #[cfg(test)]
    pub fn selection(&self) -> &[i64] {
        &self.selection
    }

    /// Takes the selection from the window, which keeps it. A press in
    /// progress goes on.
    pub fn set_selection(&mut self, selection: Vec<i64>) {
        self.selection = selection;
    }

    /// Whether the tool holds the pointer.
    pub fn is_pressed(&self) -> bool {
        self.press != Press::Idle
    }

    /// The one graphic selected.
    fn only<'a>(&self, canvas: &'a Canvas) -> Option<&'a Graphic> {
        let [only] = self.selection.as_slice() else {
            return None;
        };
        canvas.find(*only)
    }

    /// The one graphic selected, with its box, if it can be resized.
    fn resizable<'a>(&self, canvas: &'a Canvas) -> Option<(&'a Graphic, Rect)> {
        let graphic = self.only(canvas).filter(|graphic| sizable(graphic))?;
        Some((graphic, graphic.bounds()?))
    }

    /// The pointer goes down at a point of the canvas. `reach` is how near
    /// a miss still counts, in points: a few pixels, at whatever the
    /// magnification is. `extend` is whether the key that adds to a
    /// selection is held, and `clicks` how many times in quick succession
    /// the pointer has gone down here: 2 for a double click.
    pub fn down(
        &mut self,
        canvas: &Canvas,
        point: Point,
        reach: f64,
        extend: bool,
        clicks: u8,
    ) -> Down {
        self.slack = reach;
        self.from = point;
        self.to = point;
        self.constrain = false;
        // What lies over the picture comes first: a point of the line
        // selected, or a handle of the shape selected.
        if let Some(line) = self.only(canvas) {
            let nearest = vertices(line)
                .into_iter()
                .map(|(index, at)| (at.distance(point), index, at))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((distance, index, was)) = nearest
                && distance <= reach
            {
                self.press = Press::Pointing {
                    line: line.id,
                    point: index,
                    was,
                };
                return Down::Held { selected: None };
            }
        }
        if let Some((graphic, bounds)) = self.resizable(canvas) {
            let nearest = Handle::ALL
                .into_iter()
                .map(|handle| (handle.place(&bounds).distance(point), handle))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((distance, handle)) = nearest
                && distance <= reach
            {
                self.press = Press::Resizing {
                    graphic: graphic.id,
                    handle,
                    bounds,
                };
                return Down::Held { selected: None };
            }
        }
        let Some(id) = hit(canvas, point, reach) else {
            self.press = Press::Idle;
            let selected = (!extend && !self.selection.is_empty()).then(|| {
                self.selection.clear();
                Vec::new()
            });
            return Down::Missed { selected };
        };
        let was = self.selection.clone();
        // A double click on a line gives it a point there, to drag by.
        if clicks >= 2
            && canvas
                .find(id)
                .is_some_and(|found| found.as_line().is_some())
        {
            self.selection = vec![id];
            self.press = Press::Idle;
            return Down::Asked {
                gesture: Gesture::AddPoint {
                    line: id,
                    at: Point::new(point.x.round(), point.y.round()),
                },
                selected: (self.selection != was).then(|| self.selection.clone()),
            };
        }
        let mut drop = None;
        if extend {
            // The key adds what is not selected. What is selected already
            // is taken away, but only when the pointer is let go without
            // having dragged: with the same key held, a drag moves it.
            if self.selection.contains(&id) {
                drop = Some(id);
            } else {
                self.selection.push(id);
            }
        } else if !self.selection.contains(&id) {
            self.selection = vec![id];
        }
        // A label alone is slid along its line. It cannot be moved any
        // other way, since it goes where its line goes: so among other
        // things selected it stays put while they are dragged.
        let line_of = |id: i64| canvas.find(id).and_then(label_line);
        let sliding = (self.selection == [id])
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
        self.press = sliding.unwrap_or_else(|| Press::Moving {
            graphics: self
                .selection
                .iter()
                .copied()
                .filter(|other| line_of(*other).is_none())
                .collect(),
            drop,
        });
        Down::Held {
            selected: (self.selection != was).then(|| self.selection.clone()),
        }
    }

    /// The pointer moves, held down. `constrain` is whether the key that
    /// keeps a drag straight, or a resizing in proportion, is held now.
    pub fn drag(&mut self, point: Point, constrain: bool) {
        if self.is_pressed() {
            self.to = point;
            self.constrain = constrain;
        }
    }

    /// How far the drag has gone, once it has gone far enough to count.
    fn dragged(&self) -> Option<Vec2> {
        let by = self.to - self.from;
        (self.is_pressed() && by.hypot() > self.slack).then_some(by)
    }

    /// What the press would come to if the pointer were let go now: the
    /// change to the document, if the drag has gone far enough to make
    /// one.
    pub fn trying(&self) -> Option<Gesture> {
        let by = self.dragged()?;
        match &self.press {
            Press::Idle => None,
            Press::Moving { graphics, .. } => {
                // Straight across or straight down, with the key held.
                let by = whole(if self.constrain { straight(by) } else { by });
                (by != Vec2::ZERO && !graphics.is_empty()).then(|| Gesture::Move {
                    graphics: graphics.clone(),
                    by,
                })
            }
            Press::Sliding { label, along, was } => {
                // To the place on the line nearest the pointer, to the
                // nearest hundredth of the way along.
                let position = (share_along(along, self.to) * 100.0).round() / 100.0;
                ((position - was).abs() > 0.004).then_some(Gesture::SlideLabel {
                    label: *label,
                    position,
                })
            }
            Press::Resizing {
                graphic,
                handle,
                bounds,
            } => {
                let pulled = handle.pulled(bounds, by, self.constrain);
                // To whole points, as a move is.
                let pulled = Rect::new(
                    pulled.x.round(),
                    pulled.y.round(),
                    pulled.width.round().max(1.0),
                    pulled.height.round().max(1.0),
                );
                (pulled != *bounds).then_some(Gesture::Resize {
                    graphic: *graphic,
                    bounds: pulled,
                })
            }
            Press::Pointing { line, point, was } => {
                let by = whole(if self.constrain { straight(by) } else { by });
                (by != Vec2::ZERO).then(|| Gesture::MovePoint {
                    line: *line,
                    point: *point,
                    to: *was + by,
                })
            }
        }
    }

    /// The pointer is let go. Returns what the press came to, if it came to
    /// anything: a change to the document, or one graphic fewer selected.
    pub fn up(&mut self) -> Option<Gesture> {
        let change = self.trying();
        let press = std::mem::replace(&mut self.press, Press::Idle);
        if change.is_some() {
            return change;
        }
        // Not a drag. Pointed at with the adding key when it was selected
        // already, a graphic is selected no longer.
        if let Press::Moving { drop: Some(id), .. } = press
            && self.dragged_nowhere()
        {
            self.selection.retain(|other| *other != id);
            return Some(Gesture::Select(self.selection.clone()));
        }
        None
    }

    /// Whether the pointer is, near enough, where it went down.
    fn dragged_nowhere(&self) -> bool {
        (self.to - self.from).hypot() <= self.slack
    }

    /// The press is given up: nothing comes of it.
    pub fn cancel(&mut self) {
        self.press = Press::Idle;
    }

    /// What to draw over a canvas to show what is selected on it.
    pub fn overlay(&self, canvas: &Canvas) -> Overlay {
        let mut overlay = Overlay::default();
        for id in &self.selection {
            let Some(graphic) = canvas.find(*id) else {
                continue;
            };
            if graphic.as_line().is_some() {
                if let Some(routed) = route(graphic, canvas) {
                    overlay.lines.push(routed.path);
                }
            } else if label_line(graphic).is_some() {
                // A label, where it is drawn.
                overlay.boxes.extend(label_place(graphic, canvas));
            } else if let Some(frame) = Frame::of(graphic) {
                overlay.boxes.push(frame.extent());
            }
        }
        if let Some(only) = self.only(canvas) {
            overlay.points = vertices(only).into_iter().map(|(_, at)| at).collect();
        }
        // While it is being moved, a shape has no handles to catch at.
        if !matches!(self.press, Press::Moving { .. }) || self.dragged().is_none() {
            overlay.handles = self.resizable(canvas).map(|(_, bounds)| bounds);
        }
        overlay
    }
}

#[cfg(test)]
mod tests {
    use diagrand_corpus::repository_document;
    use diagrand_engine::session::{Command, Session};
    use diagrand_format::graffle::read_graffle_file;
    use diagrand_model::Document;

    use super::*;

    /// The first canvas of the flow document: `#1` a circle at (100,40)
    /// 80×80, `#2` a diamond at (80,180) 120×80, `#3` at (60,330) 160×60,
    /// the group `#12` at (300,190), lines `#5` to `#7` and their labels.
    fn flow() -> Document {
        let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
        Document::from_plist(&file.data).unwrap().document
    }

    const ON_START: Point = Point::new(140.0, 80.0);
    const ON_CHECK: Point = Point::new(140.0, 220.0);
    const NOWHERE: Point = Point::new(500.0, 500.0);

    #[test]
    fn pointing_selects_and_pointing_at_nothing_deselects() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        let down = tool.down(canvas, ON_START, 4.0, false, 1);
        assert_eq!(
            down,
            Down::Held {
                selected: Some(vec![1])
            }
        );
        // Let go without dragging: nothing more comes of it.
        assert_eq!(tool.up(), None);
        assert_eq!(tool.selection(), [1]);
        // Pointing at it again changes nothing.
        assert_eq!(
            tool.down(canvas, ON_START, 4.0, false, 1),
            Down::Held { selected: None }
        );
        tool.up();
        // Another takes its place; with the key held, it is added.
        tool.down(canvas, ON_CHECK, 4.0, false, 1);
        tool.up();
        assert_eq!(tool.selection(), [2]);
        let down = tool.down(canvas, ON_START, 4.0, true, 1);
        assert_eq!(
            down,
            Down::Held {
                selected: Some(vec![2, 1])
            }
        );
        tool.up();
        // Pointed at again with the key, one is taken away: when the
        // pointer is let go, not when it goes down.
        assert_eq!(
            tool.down(canvas, ON_CHECK, 4.0, true, 1),
            Down::Held { selected: None }
        );
        assert_eq!(tool.selection(), [2, 1]);
        assert_eq!(tool.up(), Some(Gesture::Select(vec![1])));
        assert_eq!(tool.selection(), [1]);
        // Nothing there: the selection goes, unless the key is held.
        assert_eq!(
            tool.down(canvas, NOWHERE, 4.0, true, 1),
            Down::Missed { selected: None }
        );
        assert_eq!(tool.selection(), [1]);
        assert_eq!(
            tool.down(canvas, NOWHERE, 4.0, false, 1),
            Down::Missed {
                selected: Some(vec![])
            }
        );
        assert!(!tool.is_pressed());
        // A group is chosen whole, and a label is itself.
        tool.down(canvas, Point::new(380.0, 220.0), 4.0, false, 1);
        tool.up();
        assert_eq!(tool.selection(), [12]);
        let on_label = route(canvas.find(6).unwrap(), canvas)
            .unwrap()
            .label_center(0.5, 0.0)
            .unwrap();
        tool.down(canvas, on_label, 2.0, false, 1);
        tool.up();
        assert_eq!(tool.selection(), [9]);
    }

    #[test]
    fn dragging_moves_what_is_selected_by_whole_points() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        tool.down(canvas, ON_START, 4.0, false, 1);
        // A twitch of the hand is not a drag.
        tool.drag(ON_START + Vec2::new(2.0, 1.0), false);
        assert_eq!(tool.trying(), None);
        assert_eq!(tool.clone().up(), None);
        // Farther is, and what it would come to is known as it goes.
        tool.drag(ON_START + Vec2::new(30.4, -12.6), false);
        let moved = Gesture::Move {
            graphics: vec![1],
            by: Vec2::new(30.0, -13.0),
        };
        assert_eq!(tool.trying(), Some(moved.clone()));
        assert_eq!(tool.up(), Some(moved));
        assert!(!tool.is_pressed());
        assert_eq!(tool.trying(), None);

        // Several go together, dragged by any one of them.
        tool.down(canvas, ON_CHECK, 4.0, true, 1);
        tool.up();
        tool.down(canvas, ON_CHECK, 4.0, false, 1);
        tool.drag(ON_CHECK + Vec2::new(0.0, 50.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::Move {
                graphics: vec![1, 2],
                by: Vec2::new(0.0, 50.0)
            })
        );
        // Given up, a drag comes to nothing.
        tool.down(canvas, ON_CHECK, 4.0, false, 1);
        tool.drag(ON_CHECK + Vec2::new(90.0, 0.0), false);
        tool.cancel();
        assert_eq!(tool.up(), None);
    }

    #[test]
    fn the_key_keeps_a_drag_straight_and_still_selects() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        tool.down(canvas, ON_START, 4.0, false, 1);
        // Mostly across: across only.
        tool.drag(ON_START + Vec2::new(60.0, 22.0), true);
        assert_eq!(
            tool.trying(),
            Some(Gesture::Move {
                graphics: vec![1],
                by: Vec2::new(60.0, 0.0)
            })
        );
        // Mostly down: down only. And let go of the key, free again.
        tool.drag(ON_START + Vec2::new(-30.0, 80.0), true);
        assert_eq!(
            tool.trying(),
            Some(Gesture::Move {
                graphics: vec![1],
                by: Vec2::new(0.0, 80.0)
            })
        );
        tool.drag(ON_START + Vec2::new(-30.0, 80.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::Move {
                graphics: vec![1],
                by: Vec2::new(-30.0, 80.0)
            })
        );
        // The key held from the start, on a shape already selected: a drag
        // moves it and leaves it selected.
        tool.down(canvas, ON_START, 4.0, true, 1);
        tool.drag(ON_START + Vec2::new(5.0, 40.0), true);
        assert_eq!(
            tool.up(),
            Some(Gesture::Move {
                graphics: vec![1],
                by: Vec2::new(0.0, 40.0)
            })
        );
        assert_eq!(tool.selection(), [1]);
    }

    #[test]
    fn a_handle_resizes_the_one_shape_selected() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        // #3 is at (60,330), 160 by 60.
        tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
        tool.up();
        let bounds = Rect::new(60.0, 330.0, 160.0, 60.0);
        assert_eq!(tool.overlay(canvas).handles, Some(bounds));
        assert_eq!(tool.overlay(canvas).boxes, [bounds]);
        // Its bottom right corner, dragged out.
        let corner = Point::new(220.0, 390.0);
        assert_eq!(
            tool.down(canvas, corner + Vec2::new(2.0, 2.0), 4.0, false, 1),
            Down::Held { selected: None }
        );
        tool.drag(corner + Vec2::new(42.0, 22.0), false);
        let resized = Gesture::Resize {
            graphic: 3,
            bounds: Rect::new(60.0, 330.0, 200.0, 80.0),
        };
        assert_eq!(tool.trying(), Some(resized.clone()));
        assert_eq!(tool.up(), Some(resized));
        // The middle of its left edge moves that edge alone, and stops
        // short of the right one.
        tool.down(canvas, Point::new(60.0, 360.0), 4.0, false, 1);
        tool.drag(Point::new(100.0, 300.0), false);
        assert_eq!(
            tool.trying(),
            Some(Gesture::Resize {
                graphic: 3,
                bounds: Rect::new(100.0, 330.0, 120.0, 60.0)
            })
        );
        tool.drag(Point::new(900.0, 360.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::Resize {
                graphic: 3,
                bounds: Rect::new(219.0, 330.0, 1.0, 60.0)
            })
        );
        // Two shapes together have no handles.
        tool.down(canvas, ON_START, 4.0, false, 1);
        tool.up();
        tool.down(canvas, ON_CHECK, 4.0, true, 1);
        tool.up();
        assert_eq!(tool.overlay(canvas).handles, None);
        assert_eq!(tool.overlay(canvas).boxes.len(), 2);
    }

    #[test]
    fn the_key_keeps_a_shape_in_proportion_when_a_corner_is_dragged() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        // #3 is at (60,330), 160 by 60: eight to three.
        tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
        tool.up();
        let corner = Point::new(220.0, 390.0);
        // Dragged 80 across and 5 down: half as wide again, so half as
        // tall again, whatever the pointer did down the page.
        tool.down(canvas, corner, 4.0, false, 1);
        tool.drag(corner + Vec2::new(80.0, 5.0), true);
        assert_eq!(
            tool.trying(),
            Some(Gesture::Resize {
                graphic: 3,
                bounds: Rect::new(60.0, 330.0, 240.0, 90.0)
            })
        );
        // Without the key the two sides are free.
        tool.drag(corner + Vec2::new(80.0, 5.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::Resize {
                graphic: 3,
                bounds: Rect::new(60.0, 330.0, 240.0, 65.0)
            })
        );
        // From the top left, the bottom right corner is the one that stays.
        let corner = Point::new(60.0, 330.0);
        tool.down(canvas, corner, 4.0, false, 1);
        tool.drag(corner + Vec2::new(-3.0, -30.0), true);
        assert_eq!(
            tool.up(),
            Some(Gesture::Resize {
                graphic: 3,
                bounds: Rect::new(-20.0, 300.0, 240.0, 90.0)
            })
        );
        // The middle of an edge has one way to go, key or no key.
        let edge = Point::new(220.0, 360.0);
        tool.down(canvas, edge, 4.0, false, 1);
        tool.drag(edge + Vec2::new(40.0, 30.0), true);
        assert_eq!(
            tool.up(),
            Some(Gesture::Resize {
                graphic: 3,
                bounds: Rect::new(60.0, 330.0, 200.0, 60.0)
            })
        );
    }

    #[test]
    fn a_line_is_shown_as_it_runs_and_its_points_are_dragged() {
        let mut session = Session::new(flow());
        // A line of its own, through a point in the middle.
        let line = session
            .apply(&Command::AddLine {
                canvas: 0,
                points: vec![
                    Point::new(300.0, 500.0),
                    Point::new(400.0, 540.0),
                    Point::new(500.0, 500.0),
                ],
                name: None,
            })
            .unwrap()
            .changes[0]
            .graphic
            .unwrap();
        let document = session.document().clone();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        tool.down(canvas, Point::new(350.0, 520.0), 4.0, false, 1);
        tool.up();
        assert_eq!(tool.selection(), [line]);
        // No box: the line itself, and its three points.
        let overlay = tool.overlay(canvas);
        assert!(overlay.boxes.is_empty() && overlay.handles.is_none());
        assert_eq!(overlay.lines.len(), 1);
        assert_eq!(
            overlay.points,
            [
                Point::new(300.0, 500.0),
                Point::new(400.0, 540.0),
                Point::new(500.0, 500.0)
            ]
        );
        // The middle one, dragged; with the key, straight up.
        tool.down(canvas, Point::new(401.0, 541.0), 4.0, false, 1);
        tool.drag(Point::new(431.0, 471.0), false);
        assert_eq!(
            tool.trying(),
            Some(Gesture::MovePoint {
                line,
                point: 1,
                to: Point::new(430.0, 470.0)
            })
        );
        tool.drag(Point::new(431.0, 471.0), true);
        assert_eq!(
            tool.up(),
            Some(Gesture::MovePoint {
                line,
                point: 1,
                to: Point::new(400.0, 470.0)
            })
        );
        // Dragged anywhere else along it, the whole line moves.
        tool.down(canvas, Point::new(350.0, 520.0), 4.0, false, 1);
        tool.drag(Point::new(350.0, 560.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::Move {
                graphics: vec![line],
                by: Vec2::new(0.0, 40.0)
            })
        );

        // A line attached at both ends has no point to drag: #5 joins the
        // circle to the diamond.
        tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1);
        tool.up();
        assert_eq!(tool.selection(), [5]);
        let overlay = tool.overlay(canvas);
        assert_eq!(overlay.lines.len(), 1);
        assert!(overlay.points.is_empty() && overlay.boxes.is_empty());
    }

    #[test]
    fn a_label_is_slid_along_its_line() {
        let document = flow();
        let canvas = &document.canvases[0];
        // Line #6 runs straight down from the diamond to #3: what shows of
        // it is from y = 260 to y = 330, at x = 140. Its label #9 is half
        // way along.
        let routed = route(canvas.find(6).unwrap(), canvas).unwrap();
        let middle = routed.label_center(0.5, 0.0).unwrap();
        let mut tool = SelectTool::default();
        assert_eq!(
            tool.down(canvas, middle, 2.0, false, 1),
            Down::Held {
                selected: Some(vec![9])
            }
        );
        // It has a box where it is drawn, and nothing to resize it by.
        let overlay = tool.overlay(canvas);
        assert_eq!(overlay.boxes.len(), 1);
        assert!(overlay.boxes[0].center().distance(middle) < 0.01);
        assert!(overlay.handles.is_none() && overlay.lines.is_empty());

        // Dragged down the line, and a little to one side, which does not
        // matter: it goes to the place on the line nearest the pointer.
        let length = pieces(&routed.between)
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum::<f64>();
        tool.drag(middle + Vec2::new(9.0, length / 4.0), false);
        assert_eq!(
            tool.trying(),
            Some(Gesture::SlideLabel {
                label: 9,
                position: 0.75
            })
        );
        // Past the end of the line it stops at the end.
        tool.drag(middle + Vec2::new(0.0, 500.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::SlideLabel {
                label: 9,
                position: 1.0
            })
        );
        // Back where it was, nothing comes of it.
        tool.down(canvas, middle, 2.0, false, 1);
        tool.drag(middle + Vec2::new(30.0, 0.2), false);
        assert_eq!(tool.up(), None);

        // With a shape, a label is selected but not moved: it goes where
        // its line goes.
        tool.down(canvas, ON_START, 4.0, true, 1);
        tool.up();
        assert_eq!(tool.selection(), [9, 1]);
        tool.down(canvas, ON_START, 4.0, false, 1);
        tool.drag(ON_START + Vec2::new(40.0, 0.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::Move {
                graphics: vec![1],
                by: Vec2::new(40.0, 0.0)
            })
        );
    }

    #[test]
    fn the_way_along_a_bent_line_is_measured_along_it() {
        // Three across, then four down: seven in all.
        let along = [
            Point::new(0.0, 0.0),
            Point::new(3.0, 0.0),
            Point::new(3.0, 4.0),
        ];
        assert_eq!(share_along(&along, Point::new(0.0, 0.0)), 0.0);
        assert_eq!(share_along(&along, Point::new(3.0, 4.0)), 1.0);
        assert!((share_along(&along, Point::new(1.5, -9.0)) - 1.5 / 7.0).abs() < 1e-9);
        assert!((share_along(&along, Point::new(8.0, 2.0)) - 5.0 / 7.0).abs() < 1e-9);
        assert_eq!(share_along(&along, Point::new(-5.0, -5.0)), 0.0);
        assert_eq!(share_along(&[], Point::ZERO), 0.0);
    }

    #[test]
    fn a_double_click_on_a_line_asks_for_a_point_there() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        // #5 runs straight down at x = 140.
        let down = tool.down(canvas, Point::new(140.4, 150.2), 4.0, false, 2);
        assert_eq!(
            down,
            Down::Asked {
                gesture: Gesture::AddPoint {
                    line: 5,
                    at: Point::new(140.0, 150.0)
                },
                selected: Some(vec![5])
            }
        );
        // Nothing is held: the next press is a new one.
        assert!(!tool.is_pressed());
        assert_eq!(tool.up(), None);
        // A double click on a shape is two clicks on it.
        assert_eq!(
            tool.down(canvas, ON_START, 4.0, false, 2),
            Down::Held {
                selected: Some(vec![1])
            }
        );
    }

    #[test]
    fn every_handle_is_on_the_edge_it_moves() {
        let bounds = Rect::new(10.0, 20.0, 100.0, 40.0);
        let places: Vec<Point> = Handle::ALL.iter().map(|h| h.place(&bounds)).collect();
        assert_eq!(places[0], Point::new(10.0, 20.0));
        assert_eq!(places[1], Point::new(60.0, 20.0));
        assert_eq!(places[4], Point::new(110.0, 60.0));
        assert_eq!(places[7], Point::new(10.0, 40.0));
        for handle in Handle::ALL {
            let pulled = handle.pulled(&bounds, Vec2::new(6.0, 6.0), false);
            // An edge the handle is on moves; one it is not on stays.
            let moved_left = pulled.x != bounds.x;
            let moved_right = pulled.max_x() != bounds.max_x();
            let moved_top = pulled.y != bounds.y;
            let moved_bottom = pulled.max_y() != bounds.max_y();
            assert_eq!(moved_left, handle.across == -1, "{handle:?}");
            assert_eq!(moved_right, handle.across == 1, "{handle:?}");
            assert_eq!(moved_top, handle.down == -1, "{handle:?}");
            assert_eq!(moved_bottom, handle.down == 1, "{handle:?}");
        }
    }
}
