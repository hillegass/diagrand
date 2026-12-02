//! The selection tool: choosing graphics by pointing at them or by dragging
//! a box round them, moving them by dragging, resizing one by its handles, moving the points of a line,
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

use diagrand_engine::hit::{hit, hits, label_place, touched};
use diagrand_engine::session::EndPlace;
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
    /// An end of a line, its head or else its tail, was dragged onto a
    /// graphic, to be attached to it, or to a place where there is none,
    /// to be attached to nothing.
    SetEnd { line: i64, head: bool, to: EndPlace },
    /// A label was slid along its line to a place on it: 0 at the line's
    /// tail, 1 at its head.
    SlideLabel { label: i64, position: f64 },
    /// A shape was drawn: a box dragged out with the shape tool.
    AddShape { bounds: Rect },
    /// A line was drawn with the line tool, from one place to another:
    /// each a graphic to be attached to, or a point.
    AddLine { tail: EndPlace, head: EndPlace },
    /// The words of a shape or a label were typed over: what they are now.
    /// With none, it has no text.
    SetText { graphic: i64, text: String },
    /// Words were typed where there was nothing, to stand there alone.
    AddText { at: Point, text: String },
}

/// What the pointer does: which tool is in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Choosing, moving and resizing what is there.
    #[default]
    Select,
    /// Drawing a shape, by dragging out its box.
    Shape,
    /// Drawing a line, by dragging from where it starts to where it ends.
    Line,
    /// Typing: into the shape that is pointed at, or where there is
    /// nothing, new words that stand alone.
    Text,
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
        /// The top left corner of the graphic that was pointed at, which
        /// is what lands on the grid where the canvas has things snap.
        anchor: Option<Point>,
    },
    /// Dragging out the box of a new shape.
    Boxing,
    /// Drawing a new line from a place. `over` is what the pointer is
    /// over that its head could be attached to.
    Lining { from: EndPlace, over: Option<i64> },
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
    /// Dragging a point of the one line selected that is not an end.
    Pointing { line: i64, point: usize, was: Point },
    /// Dragging an end of the one line selected: its head, or else its
    /// tail. `over` is what the pointer is over that the end could be
    /// attached to.
    Ending {
        line: i64,
        head: bool,
        over: Option<i64>,
    },
    /// Dragging a box out from a place where there was nothing, to choose
    /// whatever it touches. `had` is what was selected before and is kept:
    /// nothing, unless the adding key was held.
    Banding { had: Vec<i64> },
}

/// What came of the pointer going down.
#[derive(Debug, Clone, PartialEq)]
pub enum Down {
    /// The tool now holds the pointer: it went down on something, or on
    /// nothing, from where a drag draws a box to choose by. `selected` is
    /// the new selection if that changed it; on nothing, without the
    /// adding key, it is empty.
    Held { selected: Option<Vec<i64>> },
    /// It went down on a shape whose words are to be typed over: a second
    /// time in quick succession, or with the text tool in hand. The tool
    /// does not hold the pointer. `selected` is as for `Held`.
    Edit {
        graphic: i64,
        selected: Option<Vec<i64>>,
    },
    /// It went down on nothing with the text tool in hand: words are to
    /// be typed there. The tool does not hold the pointer.
    Write { at: Point },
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
    /// The box being dragged out to choose by.
    pub band: Option<Rect>,
    /// The box of what an end of a line being dragged would be attached
    /// to if it were let go now.
    pub target: Option<Rect>,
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
    /// Which tool is in hand.
    mode: Mode,
    /// How far apart the lines of the grid are, if the canvas has things
    /// snap to it: as it was when the pointer went down.
    grid: Option<f64>,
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
            mode: Mode::Select,
            grid: None,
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

/// Whether a graphic has words that can be typed over: a shape, which a
/// label is too.
fn writable(graphic: &Graphic) -> bool {
    matches!(graphic.kind, GraphicKind::Shape(_))
}

/// Whether a line can be attached to a graphic: a shape that is not a
/// label, a group or a table.
fn joinable(graphic: &Graphic) -> bool {
    match &graphic.kind {
        GraphicKind::Shape(shape) => shape.label_of.is_none(),
        GraphicKind::Group(_) | GraphicKind::Table(_) => true,
        _ => false,
    }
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

/// A number brought to the nearest line of a grid, or with no grid to the
/// nearest whole point.
fn settled(value: f64, grid: Option<f64>) -> f64 {
    match grid {
        Some(spacing) => (value / spacing).round() * spacing,
        None => value.round(),
    }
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

    /// Takes another tool in hand. A press in progress is given up.
    pub fn set_mode(&mut self, mode: Mode) {
        if mode != self.mode {
            self.mode = mode;
            self.press = Press::Idle;
        }
    }

    /// A place brought to the grid, if things snap to it, and otherwise to
    /// whole points.
    fn snapped(&self, point: Point) -> Point {
        Point::new(settled(point.x, self.grid), settled(point.y, self.grid))
    }

    /// What a line could be attached to at a place, if anything: the
    /// frontmost shape, group or table there, leaving out `but`.
    fn joint_at(canvas: &Canvas, point: Point, but: &[i64]) -> Option<i64> {
        hits(canvas, point, 0.0, false)
            .into_iter()
            .find(|id| !but.contains(id) && canvas.find(*id).is_some_and(joinable))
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
        self.grid = canvas
            .grid
            .snaps
            .then_some(canvas.grid.spacing)
            .flatten()
            .filter(|spacing| spacing.is_finite() && *spacing > 0.0);
        // A tool that draws takes the press wherever it lands.
        match self.mode {
            Mode::Select => {}
            Mode::Shape => {
                self.press = Press::Boxing;
                return Down::Held { selected: None };
            }
            Mode::Line => {
                let from = match Self::joint_at(canvas, point, &[]) {
                    Some(target) => EndPlace::On(target),
                    None => EndPlace::Free(self.snapped(point)),
                };
                self.press = Press::Lining { from, over: None };
                return Down::Held { selected: None };
            }
            Mode::Text => {
                self.press = Press::Idle;
                let was = self.selection.clone();
                let on =
                    hit(canvas, point, reach).filter(|id| canvas.find(*id).is_some_and(writable));
                return match on {
                    Some(graphic) => {
                        self.selection = vec![graphic];
                        Down::Edit {
                            graphic,
                            selected: (self.selection != was).then(|| self.selection.clone()),
                        }
                    }
                    None => Down::Write {
                        at: self.snapped(point),
                    },
                };
            }
        }
        // What lies over the picture comes first: a point of the line
        // selected, or a handle of the shape selected.
        if let Some(line) = self.only(canvas) {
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
                self.press = if index == 0 || index == last {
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
                    }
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
            // On nothing: what was selected goes, unless the adding key
            // is held, and a drag from here draws a box to choose by.
            let selected = (!extend && !self.selection.is_empty()).then(|| {
                self.selection.clear();
                Vec::new()
            });
            self.press = Press::Banding {
                had: self.selection.clone(),
            };
            return Down::Held { selected };
        };
        let was = self.selection.clone();
        // A double click on a shape is to type over its words.
        if clicks >= 2 && canvas.find(id).is_some_and(writable) {
            self.selection = vec![id];
            self.press = Press::Idle;
            return Down::Edit {
                graphic: id,
                selected: (self.selection != was).then(|| self.selection.clone()),
            };
        }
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
            anchor: canvas
                .find(id)
                .and_then(Graphic::bounds)
                .map(|bounds| Point::new(bounds.x, bounds.y)),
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

    /// The box dragged out so far, if one is being dragged.
    fn band(&self) -> Option<Rect> {
        let by = self.dragged()?;
        matches!(self.press, Press::Banding { .. }).then(|| {
            Rect::new(
                self.from.x.min(self.to.x),
                self.from.y.min(self.to.y),
                by.x.abs(),
                by.y.abs(),
            )
        })
    }

    /// Looks at the canvas for what the drag has come to, which is to be
    /// done after each [`drag`](Self::drag). For an end of a line it finds
    /// what the pointer is over that the end could be attached to. For a
    /// box being dragged out it chooses what the box touches, with what
    /// was kept from before, and returns the selection if that changed it.
    pub fn follow(&mut self, canvas: &Canvas) -> Option<Vec<i64>> {
        if let Press::Ending { line, head, .. } = self.press {
            // Not the line itself, which is under the pointer too, and not
            // what its other end is on: a line does not join a thing to
            // itself.
            let far = canvas
                .find(line)
                .and_then(Graphic::as_line)
                .and_then(|ends| {
                    let other = if head { &ends.tail } else { &ends.head };
                    other.as_ref().map(|connection| connection.target)
                });
            let but = [Some(line), far].into_iter().flatten().collect::<Vec<_>>();
            let found = self
                .dragged()
                .and_then(|_| Self::joint_at(canvas, self.to, &but));
            if let Press::Ending { over, .. } = &mut self.press {
                *over = found;
            }
            return None;
        }
        if let Press::Lining { from, .. } = self.press {
            // Not what it starts on: a line does not join a thing to
            // itself.
            let but = match from {
                EndPlace::On(target) => vec![target],
                EndPlace::Free(_) => Vec::new(),
            };
            let found = self
                .dragged()
                .and_then(|_| Self::joint_at(canvas, self.to, &but));
            if let Press::Lining { over, .. } = &mut self.press {
                *over = found;
            }
            return None;
        }
        let Press::Banding { had } = &self.press else {
            return None;
        };
        let mut chosen = had.clone();
        if let Some(band) = self.band() {
            for id in touched(canvas, &band) {
                if !chosen.contains(&id) {
                    chosen.push(id);
                }
            }
        }
        (chosen != self.selection).then(|| {
            self.selection = chosen.clone();
            chosen
        })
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
            // A box chooses; it changes nothing in the document.
            Press::Idle | Press::Banding { .. } => None,
            Press::Moving {
                graphics, anchor, ..
            } => {
                // Straight across or straight down, with the key held.
                let by = if self.constrain { straight(by) } else { by };
                // Where things snap to the grid, what was pointed at lands
                // on it; the way it is not moving, it stays as it is.
                let by = match (self.grid, anchor) {
                    (Some(_), Some(anchor)) => {
                        let lands = self.snapped(*anchor + by) - *anchor;
                        Vec2::new(
                            if by.x == 0.0 { 0.0 } else { lands.x },
                            if by.y == 0.0 { 0.0 } else { lands.y },
                        )
                    }
                    _ => whole(by),
                };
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
                // To whole points, as a move is; or, where things snap to
                // the grid, the edges that are dragged go to its lines. A
                // shape kept in proportion cannot have both, and is.
                let grid = self.grid.filter(|_| !self.constrain);
                let edge = |value: f64, dragged: bool| settled(value, grid.filter(|_| dragged));
                let left = edge(pulled.x, handle.across < 0);
                let top = edge(pulled.y, handle.down < 0);
                let right = edge(pulled.max_x(), handle.across > 0);
                let bottom = edge(pulled.max_y(), handle.down > 0);
                let pulled = Rect::new(
                    left.min(right - 1.0),
                    top.min(bottom - 1.0),
                    (right - left).max(1.0),
                    (bottom - top).max(1.0),
                );
                (pulled != *bounds).then_some(Gesture::Resize {
                    graphic: *graphic,
                    bounds: pulled,
                })
            }
            Press::Pointing { line, point, was } => {
                let by = if self.constrain { straight(by) } else { by };
                let to = match self.grid {
                    Some(_) => self.snapped(*was + by),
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
                to: match over {
                    Some(target) => EndPlace::On(*target),
                    None => EndPlace::Free(self.snapped(self.to)),
                },
            }),
            // A box from where the pointer went down to where it is.
            Press::Boxing => {
                let (from, to) = (self.snapped(self.from), self.snapped(self.to));
                let bounds = Rect::new(
                    from.x.min(to.x),
                    from.y.min(to.y),
                    (to.x - from.x).abs(),
                    (to.y - from.y).abs(),
                );
                (bounds.width >= 1.0 && bounds.height >= 1.0)
                    .then_some(Gesture::AddShape { bounds })
            }
            Press::Lining { from, over } => {
                let head = match over {
                    Some(target) => EndPlace::On(*target),
                    None => EndPlace::Free(self.snapped(self.to)),
                };
                (head != *from).then_some(Gesture::AddLine { tail: *from, head })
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
            overlay.points = vertices(only, canvas)
                .into_iter()
                .map(|(_, at)| at)
                .collect();
        }
        // While it is being moved, a shape has no handles to catch at.
        if !matches!(self.press, Press::Moving { .. }) || self.dragged().is_none() {
            overlay.handles = self.resizable(canvas).map(|(_, bounds)| bounds);
        }
        overlay.band = self.band();
        if let Press::Ending {
            over: Some(target), ..
        }
        | Press::Lining {
            over: Some(target), ..
        } = self.press
        {
            overlay.target = canvas
                .find(target)
                .and_then(Frame::of)
                .map(|frame| frame.extent());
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
    ///
    /// The canvas has things snap to its grid of 10 points. That is turned
    /// off here, so that these tests are of where the pointer went;
    /// [`snapping`] gives the document as it is.
    fn flow() -> Document {
        let mut document = snapping();
        std::sync::Arc::make_mut(&mut document.canvases[0])
            .grid
            .snaps = false;
        document
    }

    fn snapping() -> Document {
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
            Down::Held { selected: None }
        );
        assert_eq!(tool.up(), None);
        assert_eq!(tool.selection(), [1]);
        assert_eq!(
            tool.down(canvas, NOWHERE, 4.0, false, 1),
            Down::Held {
                selected: Some(vec![])
            }
        );
        assert_eq!(tool.up(), None);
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
    fn dragging_from_nothing_draws_a_box_that_chooses_what_it_touches() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        // From above and left of the circle #1, at (100,40) 80×80.
        tool.down(canvas, Point::new(70.0, 30.0), 4.0, false, 1);
        assert!(tool.is_pressed());
        assert_eq!(tool.overlay(canvas).band, None, "no box before a drag");
        // Not yet as far as the circle, though inside the corner of the
        // circle's own box: nothing is chosen.
        tool.drag(Point::new(105.0, 45.0), false);
        assert_eq!(tool.follow(canvas), None);
        assert_eq!(
            tool.overlay(canvas).band,
            Some(Rect::new(70.0, 30.0, 35.0, 15.0))
        );
        // Into the circle, without going round it: it is chosen, and said
        // once.
        tool.drag(Point::new(150.0, 100.0), false);
        assert_eq!(tool.follow(canvas), Some(vec![1]));
        assert_eq!(tool.follow(canvas), None);
        // On down into the diamond #2, across the line #5 between them.
        tool.drag(Point::new(150.0, 200.0), false);
        assert_eq!(tool.follow(canvas), Some(vec![1, 2, 5]));
        // Drawn back, what it no longer touches is let go.
        tool.drag(Point::new(150.0, 100.0), false);
        assert_eq!(tool.follow(canvas), Some(vec![1]));
        // A box changes nothing in the document, and is gone when the
        // pointer is let go; what it chose stays chosen.
        assert_eq!(tool.trying(), None);
        assert_eq!(tool.up(), None);
        assert_eq!(tool.overlay(canvas).band, None);
        assert_eq!(tool.selection(), [1]);

        // With the adding key, what was chosen before is kept, whichever
        // way the box is dragged: here up and to the left, into #3.
        tool.down(canvas, Point::new(230.0, 400.0), 4.0, true, 1);
        tool.drag(Point::new(210.0, 380.0), true);
        assert_eq!(tool.follow(canvas), Some(vec![1, 3]));
        tool.drag(Point::new(232.0, 401.0), true);
        assert_eq!(tool.follow(canvas), Some(vec![1]));
        tool.up();
        assert_eq!(tool.selection(), [1]);
        // Given up, the press is over.
        tool.down(canvas, NOWHERE, 4.0, false, 1);
        tool.cancel();
        assert!(!tool.is_pressed());
    }

    #[test]
    fn where_the_canvas_snaps_what_is_dragged_lands_on_the_grid() {
        let document = snapping();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        // The circle #1 is at (100,40): moved, its corner lands on a line
        // of the grid, every 10 points.
        tool.down(canvas, ON_START, 4.0, false, 1);
        tool.drag(ON_START + Vec2::new(33.0, -13.4), false);
        let moved = |x, y| {
            Some(Gesture::Move {
                graphics: vec![1],
                by: Vec2::new(x, y),
            })
        };
        assert_eq!(tool.trying(), moved(30.0, -10.0));
        // Too little to reach the next line, it does not move at all.
        tool.drag(ON_START + Vec2::new(4.0, 4.9), false);
        assert_eq!(tool.trying(), None);
        // Kept straight, it does not shift the other way to find a line.
        tool.drag(ON_START + Vec2::new(36.0, 9.0), true);
        assert_eq!(tool.up(), moved(40.0, 0.0));

        // A handle takes its edges to the grid and leaves the others: the
        // bottom right corner of #3, at (60,330) 160×60.
        tool.down(canvas, Point::new(140.0, 360.0), 4.0, false, 1);
        tool.up();
        tool.down(canvas, Point::new(220.0, 390.0), 4.0, false, 1);
        tool.drag(Point::new(257.0, 404.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::Resize {
                graphic: 3,
                bounds: Rect::new(60.0, 330.0, 200.0, 70.0)
            })
        );
        // An end of a line let go where there is nothing lands on the grid
        // too: the head of #5.
        tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1);
        tool.up();
        tool.down(canvas, Point::new(140.0, 180.0), 4.0, false, 1);
        tool.drag(Point::new(403.0, 447.0), false);
        tool.follow(canvas);
        assert_eq!(
            tool.up(),
            Some(Gesture::SetEnd {
                line: 5,
                head: true,
                to: EndPlace::Free(Point::new(400.0, 450.0))
            })
        );
    }

    #[test]
    fn the_shape_tool_drags_out_the_box_of_a_new_shape() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        tool.set_selection(vec![1]);
        tool.set_mode(Mode::Shape);
        // Even on a shape, the press draws: it does not choose or move.
        assert_eq!(
            tool.down(canvas, ON_START, 4.0, false, 1),
            Down::Held { selected: None }
        );
        assert_eq!(tool.trying(), None);
        // Up and to the left as well as down and to the right.
        tool.drag(ON_START + Vec2::new(-60.4, -30.2), false);
        assert_eq!(
            tool.trying(),
            Some(Gesture::AddShape {
                bounds: Rect::new(80.0, 50.0, 60.0, 30.0)
            })
        );
        tool.drag(ON_START + Vec2::new(100.0, 50.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::AddShape {
                bounds: Rect::new(140.0, 80.0, 100.0, 50.0)
            })
        );
        // A press with no drag draws nothing, and nor does a box with no
        // width.
        tool.down(canvas, NOWHERE, 4.0, false, 1);
        assert_eq!(tool.up(), None);
        tool.down(canvas, NOWHERE, 4.0, false, 1);
        tool.drag(NOWHERE + Vec2::new(0.2, 50.0), false);
        assert_eq!(tool.up(), None);
        assert_eq!(tool.selection(), [1], "and the selection is left alone");

        // Where the canvas snaps, the box's corners are on the grid.
        let document = snapping();
        let canvas = &document.canvases[0];
        tool.down(canvas, Point::new(502.0, 498.0), 4.0, false, 1);
        tool.drag(Point::new(588.0, 544.0), false);
        assert_eq!(
            tool.up(),
            Some(Gesture::AddShape {
                bounds: Rect::new(500.0, 500.0, 90.0, 40.0)
            })
        );
    }

    #[test]
    fn the_line_tool_draws_from_shape_to_shape_or_place_to_place() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        tool.set_mode(Mode::Line);
        let line = |tail, head| Some(Gesture::AddLine { tail, head });
        // From on the circle #1 to on #3: attached at both ends, and #3 is
        // marked while the pointer is over it.
        tool.down(canvas, ON_START, 4.0, false, 1);
        tool.drag(Point::new(100.0, 360.0), false);
        tool.follow(canvas);
        assert_eq!(
            tool.overlay(canvas).target,
            Some(Rect::new(60.0, 330.0, 160.0, 60.0))
        );
        assert_eq!(tool.up(), line(EndPlace::On(1), EndPlace::On(3)));
        // From a shape to where there is nothing, and from nothing to a
        // shape.
        tool.down(canvas, ON_START, 4.0, false, 1);
        tool.drag(NOWHERE + Vec2::new(0.3, 0.3), false);
        tool.follow(canvas);
        assert_eq!(tool.overlay(canvas).target, None);
        assert_eq!(tool.up(), line(EndPlace::On(1), EndPlace::Free(NOWHERE)));
        tool.down(canvas, NOWHERE, 4.0, false, 1);
        tool.drag(ON_CHECK, false);
        tool.follow(canvas);
        assert_eq!(tool.up(), line(EndPlace::Free(NOWHERE), EndPlace::On(2)));
        // Dragged about inside the shape it starts on, it ends there, at
        // a place: a line does not join a thing to itself.
        tool.down(canvas, ON_START, 4.0, false, 1);
        tool.drag(ON_START + Vec2::new(10.0, 10.0), false);
        tool.follow(canvas);
        assert_eq!(
            tool.up(),
            line(EndPlace::On(1), EndPlace::Free(Point::new(150.0, 90.0)))
        );
        // A press with no drag draws nothing.
        tool.down(canvas, NOWHERE, 4.0, false, 1);
        assert_eq!(tool.up(), None);
        // Another tool in hand gives up a press in progress.
        tool.down(canvas, NOWHERE, 4.0, false, 1);
        tool.set_mode(Mode::Select);
        assert!(!tool.is_pressed());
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

        // A line attached at both ends is caught by its ends, where it
        // meets the shapes: #5 joins the circle to the diamond, and shows
        // from (140,120) to (140,180).
        tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1);
        tool.up();
        assert_eq!(tool.selection(), [5]);
        let overlay = tool.overlay(canvas);
        assert_eq!(overlay.lines.len(), 1);
        assert!(overlay.boxes.is_empty());
        assert_eq!(overlay.points.len(), 2);
        assert!(overlay.points[0].distance(Point::new(140.0, 120.0)) < 0.5);
        assert!(overlay.points[1].distance(Point::new(140.0, 180.0)) < 0.5);
    }

    #[test]
    fn an_end_of_a_line_is_dragged_onto_a_shape_or_off_one() {
        let document = flow();
        let canvas = &document.canvases[0];
        let mut tool = SelectTool::default();
        tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1);
        tool.up();
        let (tail_at, head_at) = (Point::new(140.0, 120.0), Point::new(140.0, 180.0));
        let end = |head, to| Some(Gesture::SetEnd { line: 5, head, to });

        // The head of #5, where it meets the diamond, dragged out to where
        // there is nothing: it is let go there, at a whole point.
        assert_eq!(
            tool.down(canvas, head_at, 4.0, false, 1),
            Down::Held { selected: None }
        );
        assert_eq!(tool.trying(), None, "not before it is dragged");
        tool.drag(Point::new(400.3, 449.6), false);
        assert_eq!(tool.follow(canvas), None);
        assert_eq!(
            tool.trying(),
            end(true, EndPlace::Free(Point::new(400.0, 450.0)))
        );
        assert_eq!(tool.overlay(canvas).target, None);
        // On over #3, at (60,330) 160×60: it would be attached to it, and
        // the shape is marked.
        tool.drag(Point::new(100.0, 360.0), false);
        tool.follow(canvas);
        assert_eq!(
            tool.overlay(canvas).target,
            Some(Rect::new(60.0, 330.0, 160.0, 60.0))
        );
        assert_eq!(tool.up(), end(true, EndPlace::On(3)));
        assert_eq!(tool.overlay(canvas).target, None);

        // The tail dragged into the diamond the head is on is not attached
        // to it: a line does not join a thing to itself.
        tool.down(canvas, tail_at, 4.0, false, 1);
        tool.drag(Point::new(140.0, 220.0), false);
        tool.follow(canvas);
        assert_eq!(
            tool.up(),
            end(false, EndPlace::Free(Point::new(140.0, 220.0)))
        );
        // Nor is an end attached to a label or to another line: here over
        // the label #9 on the line #6.
        let on_label = route(canvas.find(6).unwrap(), canvas)
            .unwrap()
            .label_center(0.5, 0.0)
            .unwrap();
        tool.down(canvas, tail_at, 4.0, false, 1);
        tool.drag(on_label, false);
        tool.follow(canvas);
        assert!(matches!(
            tool.up(),
            Some(Gesture::SetEnd {
                to: EndPlace::Free(_),
                ..
            })
        ));
        // Dragged back over the circle it is on, it stays on it.
        tool.down(canvas, tail_at, 4.0, false, 1);
        tool.drag(ON_START, false);
        tool.follow(canvas);
        assert_eq!(tool.up(), end(false, EndPlace::On(1)));
        // Pressed and let go, an end does nothing.
        tool.down(canvas, head_at, 4.0, false, 1);
        assert_eq!(tool.up(), None);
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
        // A double click on a shape is to type over its words, and holds
        // nothing either. So is one on a label; one on a group is not.
        assert_eq!(
            tool.down(canvas, ON_START, 4.0, false, 2),
            Down::Edit {
                graphic: 1,
                selected: Some(vec![1])
            }
        );
        assert!(!tool.is_pressed());
        let on_label = route(canvas.find(6).unwrap(), canvas)
            .unwrap()
            .label_center(0.5, 0.0)
            .unwrap();
        assert!(matches!(
            tool.down(canvas, on_label, 2.0, false, 2),
            Down::Edit { graphic: 9, .. }
        ));
        assert_eq!(
            tool.down(canvas, Point::new(380.0, 220.0), 4.0, false, 2),
            Down::Held {
                selected: Some(vec![12])
            }
        );
        tool.up();

        // With the text tool one press is enough, and on nothing it is to
        // type new words there.
        tool.set_mode(Mode::Text);
        assert_eq!(
            tool.down(canvas, ON_CHECK, 4.0, false, 1),
            Down::Edit {
                graphic: 2,
                selected: Some(vec![2])
            }
        );
        assert_eq!(
            tool.down(canvas, NOWHERE, 4.0, false, 1),
            Down::Write { at: NOWHERE }
        );
        // A line has no words of its own: the press there is on nothing.
        assert!(matches!(
            tool.down(canvas, Point::new(140.0, 150.0), 4.0, false, 1),
            Down::Write { .. }
        ));
        assert!(!tool.is_pressed());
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
