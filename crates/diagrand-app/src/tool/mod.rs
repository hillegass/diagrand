//! The tools: what the pointer does on the canvas.
//!
//! This is plain logic with nothing of the toolkit in it. The canvas widget
//! tells the tool in hand where the pointer went down, where it is dragged
//! and when it is let go, all in the canvas's own coordinates. The tool
//! says what the press would come to if it ended now ([`Tool::trying`]),
//! so that the window can show the document as it would be, and at the end
//! what it did come to ([`Tool::up`]). The document is not changed here:
//! what a press comes to is a [`Gesture`], which the window turns into a
//! command.
//!
//! There is one file to a tool: [`select`] chooses, moves and resizes what
//! is there; [`shape`] and [`line`] draw; [`text`] says where words are to
//! be typed; [`place`] puts down what is in hand. Each is given the pointer as it stands ([`Pointer`]) and says
//! the same few things about a press: what it holds, what it is over, what
//! it would come to. [`Tool`] is the one in hand, and passes each thing on.
//!
//! What is drawn over the picture ([`Tool::overlay`]) is worked out from
//! the canvas it is given and nothing else. While something is being
//! dragged the window gives the canvas as it would be, so the boxes and the
//! picture agree.

use diagrand_engine::hit::{hit, hits, label_place, touched};
use diagrand_engine::session::EndPlace;
use diagrand_geom::{Frame, route};
use diagrand_model::{BezPath, Canvas, Graphic, GraphicKind, Point, Rect, Vec2};

mod guides;
mod line;
mod magnet;
pub(crate) mod place;
mod select;
mod shape;
#[cfg(test)]
mod tests;
mod text;

pub use select::Handle;

/// What a press of the pointer came to, or would come to.
#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    /// Other graphics are selected now.
    Select(Vec<i64>),
    /// The selected graphics were dragged by a distance.
    Move { graphics: Vec<i64>, by: Vec2 },
    /// The selected graphics were dragged by a distance with the key that
    /// copies held: a copy of them is to be put there, and they stay.
    Copy { graphics: Vec<i64>, by: Vec2 },
    /// A graphic was given new bounds by one of its handles.
    Resize { graphic: i64, bounds: Rect },
    /// Several graphics were stretched together, by a handle of the box
    /// that holds them: the box as it was, and as it now is.
    Stretch {
        graphics: Vec<i64>,
        from: Rect,
        to: Rect,
    },
    /// A point of a line, counting from 0 at its tail, was dragged to a
    /// place.
    MovePoint { line: i64, point: usize, to: Point },
    /// A line is to have one more point to pass through, at a place.
    AddPoint { line: i64, at: Point },
    /// Points of a line between its ends were chosen, by their places
    /// among its points (its tail is 0): to be moved by the inspector, or
    /// deleted. The line is what is selected.
    ChoosePoints { line: i64, points: Vec<usize> },
    /// An end of a line, its head or else its tail, was dragged onto a
    /// graphic, to be attached to it, or to a place where there is none,
    /// to be attached to nothing.
    SetEnd { line: i64, head: bool, to: EndPlace },
    /// A label was slid along its line to a place on it: 0 at the line's
    /// tail, 1 at its head.
    SlideLabel { label: i64, position: f64 },
    /// A shape was drawn: a box dragged out with the shape tool.
    AddShape { bounds: Rect },
    /// The Magnet tool clicked on a graphic, which is to have a magnet
    /// there.
    AddMagnet { on: i64, at: Point },
    /// A magnet of a graphic, counting from 1, was dragged to a place.
    MoveMagnet {
        graphic: i64,
        magnet: i64,
        to: Point,
    },
    /// A magnet of a graphic was clicked with Option held, to be taken away.
    DeleteMagnet { graphic: i64, magnet: i64 },
    /// A canvas's ruler guides, as a guide was dragged out of a ruler,
    /// moved, or dragged back into one: the x of each that runs up and
    /// down, and the y of each that runs across.
    Guides {
        vertical: Vec<f64>,
        horizontal: Vec<f64>,
    },
    /// A line was drawn with the line tool, from one place to another:
    /// each a graphic to be attached to, or a point, through the points
    /// clicked between them.
    AddLine {
        tail: EndPlace,
        via: Vec<Point>,
        head: EndPlace,
    },
    /// What is in hand, a piece of a stencil, is put with its top left
    /// corner at a place.
    Place { at: Point },
    /// The words of a shape or a label were typed over: what they are now.
    /// With none, it has no text. `grown` is the shape's bounds if it grew
    /// to hold them.
    SetText {
        graphic: i64,
        text: String,
        grown: Option<Rect>,
    },
    /// The words of a shape or a label were typed over, styles and all:
    /// what they are now, and as for `SetText` the shape's bounds if it
    /// grew to hold them.
    SetRich {
        graphic: i64,
        text: diagrand_text::attributed::AttributedText,
        grown: Option<Rect>,
    },
    /// Words were typed on a line with the text tool, to be a new label of
    /// it, a share of the way along it from its tail: the words with their
    /// styles, and their size with the room round them if they were
    /// measured as they were typed.
    AddLabel {
        line: i64,
        position: f64,
        text: diagrand_text::attributed::AttributedText,
        size: Option<(f64, f64)>,
    },
    /// Words were typed where there was nothing, to stand there alone:
    /// their box's top left corner, its size if the words were measured as
    /// they were typed, and the words with their styles.
    AddText {
        at: Point,
        text: diagrand_text::attributed::AttributedText,
        size: Option<(f64, f64)>,
    },
}

/// What the pointer does: which tool is in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Choosing, moving and resizing what is there.
    #[default]
    Select,
    /// Drawing a shape, by dragging out its box.
    Shape,
    /// Drawing a line, by dragging from where it starts to where it ends,
    /// or by clicking where it starts and at each point it passes through.
    Line,
    /// Typing: into the shape that is pointed at, or where there is
    /// nothing, new words that stand alone.
    Text,
    /// Adding, moving and taking away the magnets of shapes and groups.
    Magnet,
    /// Putting down what is in hand, a piece of a stencil, where the
    /// pointer is let go or pressed.
    Place,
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
    /// It went down on a line with the text tool in hand: the words typed
    /// are to be a new label of that line, a share of the way along it
    /// from its tail (`position`), whose middle is at `at`. The tool does
    /// not hold the pointer.
    Label { line: i64, position: f64, at: Point },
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
    /// The box of each selected label, where it is drawn.
    pub boxes: Vec<Rect>,
    /// The outline of each selected graphic that is neither a line nor a
    /// label, as it is drawn (a group's, each of its members'): it is drawn
    /// over itself to show that it is chosen.
    pub outlines: Vec<BezPath>,
    /// The box whose corners and sides have handles: that of the one
    /// graphic selected, if it can be resized, or the box that holds all
    /// that is selected. The box itself is not drawn.
    pub handles: Option<Rect>,
    /// How that box is turned and mirrored onto the canvas: a turned
    /// shape's handles are at its corners as they now are.
    pub handles_turn: kurbo::Affine,
    /// Each selected line, as it runs: it is drawn over itself to show
    /// that it is chosen.
    pub lines: Vec<BezPath>,
    /// The points of the one line selected that can be dragged.
    pub points: Vec<Point>,
    /// Those of them that are chosen, which are drawn filled.
    pub chosen: Vec<Point>,
    /// The box being dragged out to choose by.
    pub band: Option<Rect>,
    /// The lines that show what a shape being moved has been lined up
    /// with: an edge or the middle of another (the smart guides). Drawn
    /// dashed.
    pub guides: Vec<kurbo::Line>,
    /// The lines along each gap, or each size, that the smart guides have
    /// made the same as another. Drawn solid, a little short of the
    /// shapes, with a stroke across each end.
    pub measures: Vec<kurbo::Line>,
    /// The box of what an end of a line being dragged would be attached
    /// to if it were let go now; or, with the line tool in hand and no
    /// line begun, of what a line pressed where the pointer is would be
    /// drawn from.
    pub target: Option<Rect>,
    /// The outline of that, as it is drawn (a group's, each of its
    /// members'): it is drawn over itself in the magnets' color.
    pub target_outlines: Vec<BezPath>,
    /// The magnets of that, where lines meet them, shown while the end is
    /// dragged near; and the one the end would be put on, if any.
    pub magnets: Vec<Point>,
    pub magnet: Option<Point>,
}

/// The pointer while it is held down, as every tool sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pointer {
    /// Where it went down, and where it is now.
    from: Point,
    to: Point,
    /// Whether the key that constrains a drag is held.
    constrain: bool,
    /// Whether the key that copies what is dragged is held: Option on a
    /// Mac, Alt elsewhere.
    copy: bool,
    /// How far it must go before a press is a drag, in points.
    slack: f64,
    /// How far apart the lines of the grid are, if the canvas has things
    /// snap to it: as it was when the pointer went down.
    grid: Option<f64>,
    /// Whether what is moved or resized is lined up with what is round
    /// it: the smart guides, which View ▸ Smart Guides turns off.
    guides: bool,
    /// Whether it has gone far enough to count as a drag at any time
    /// since it went down. A shape brought back to where it started is
    /// not being moved, but it has been, and what it is lined up with
    /// there is still shown ([`select::overlay`]).
    gone: bool,
}

impl Pointer {
    /// How far it has been dragged, once that is far enough to count.
    fn dragged(&self) -> Option<Vec2> {
        let by = self.to - self.from;
        (by.hypot() > self.slack).then_some(by)
    }

    /// Whether it is, near enough, where it went down.
    ///
    /// **A shape being moved that is brought back to within a few pixels
    /// of where it was picked up is back where it started, and has its
    /// handles again**: whether a press is a drag is asked afresh at every
    /// move, on purpose. The owner, on seeing it (5 December 2026): "the
    /// handles mean 'This object is back where it started from'. I'm OK
    /// with that." What it is lined up with there is shown all the same,
    /// until it is let go (`gone`).
    fn dragged_nowhere(&self) -> bool {
        (self.to - self.from).hypot() <= self.slack
    }

    /// A place brought to the grid, if things snap to it, and otherwise to
    /// whole points.
    fn snapped(&self, point: Point) -> Point {
        Point::new(settled(point.x, self.grid), settled(point.y, self.grid))
    }
}

/// What the tool in hand is doing with the pointer while it is held down.
#[derive(Debug, Clone, PartialEq)]
enum Press {
    /// Nothing.
    Idle,
    /// Choosing, moving, resizing: whatever the selection tool is doing.
    Select(select::Press),
    /// Dragging out the box of a new shape.
    Shape,
    /// Drawing a new line.
    Line(line::Press),
    /// Adding or moving a magnet.
    Magnet(magnet::Press),
}

/// The tool in hand, and what is selected.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    selection: Vec<i64>,
    /// The points chosen of the one line selected, by their places among
    /// its points.
    points: Vec<usize>,
    press: Press,
    pointer: Pointer,
    /// Which tool is in hand.
    mode: Mode,
    /// With the line tool in hand and no line begun, what the pointer is
    /// over that a line pressed there would be drawn from.
    hover: Option<EndPlace>,
    /// How wide and how tall what is in hand to be placed is.
    placing_size: Option<(f64, f64)>,
    /// Whether the smart guides are on.
    smart_guides: bool,
    /// What the thing in hand to be placed has been lined up with, where
    /// it was last shown.
    placing_guides: guides::Shown,
}

impl Default for Tool {
    fn default() -> Self {
        Self {
            selection: Vec::new(),
            points: Vec::new(),
            press: Press::Idle,
            pointer: Pointer {
                from: Point::ZERO,
                to: Point::ZERO,
                constrain: false,
                copy: false,
                slack: 0.0,
                grid: None,
                guides: true,
                gone: false,
            },
            mode: Mode::Select,
            hover: None,
            placing_size: None,
            smart_guides: true,
            placing_guides: guides::Shown::default(),
        }
    }
}

/// How far apart the lines of a canvas's grid are, if things snap to it.
fn grid_of(canvas: &Canvas) -> Option<f64> {
    canvas
        .grid
        .snaps
        .then_some(canvas.grid.spacing)
        .flatten()
        .filter(|spacing| spacing.is_finite() && *spacing > 0.0)
}

/// Whether a graphic has words that can be typed over: a shape, which a
/// label is too.
fn writable(graphic: &Graphic) -> bool {
    matches!(graphic.kind, GraphicKind::Shape(_))
}

/// Whether a line can be attached to a graphic: a shape that is not a
/// label, a group or a table, that takes lines (OmniGraffle's "Allow
/// connections from lines").
fn joinable(graphic: &Graphic) -> bool {
    graphic.allows_connections
        && match &graphic.kind {
            GraphicKind::Shape(shape) => shape.label_of.is_none(),
            GraphicKind::Group(_) | GraphicKind::Table(_) => true,
            _ => false,
        }
}

/// A number brought to the nearest line of a grid, or with no grid to the
/// nearest whole point.
fn settled(value: f64, grid: Option<f64>) -> f64 {
    match grid {
        Some(spacing) => (value / spacing).round() * spacing,
        None => value.round(),
    }
}

/// What a line could be attached to at a place, if anything: the
/// frontmost shape, group or table there, leaving out `but`.
/// What an end of a line let go at a point would be put on: the nearest
/// magnet within reach (`reach`, in points) of something it may be attached
/// to on a visible layer, a magnet beyond a shape's outline met where lines
/// meet it; or else what is under the point; or nothing. `but` is what it
/// may not be put on.
fn end_at(canvas: &Canvas, point: Point, but: &[i64], reach: f64) -> Option<EndPlace> {
    match magnet_near(canvas, point, but, reach) {
        Some((id, magnet, _)) => Some(EndPlace::Magnet(id, magnet)),
        None => joint_at(canvas, point, but).map(EndPlace::On),
    }
}

/// The magnet nearest a point, within reach, of something on a visible
/// layer that lines may be attached to, other than `but`: its graphic, its
/// place among the graphic's magnets counting from 1, and where it is.
fn magnet_near(
    canvas: &Canvas,
    point: Point,
    but: &[i64],
    reach: f64,
) -> Option<(i64, i64, Point)> {
    let mut nearest: Option<(f64, i64, i64, Point)> = None;
    for layer in canvas.layers.iter().filter(|layer| layer.visible) {
        for top in &layer.graphics {
            top.walk(0, &mut |graphic: &Graphic, _| {
                if but.contains(&graphic.id) || !joinable(graphic) {
                    return;
                }
                for (at, magnet) in graphic.magnets.iter().enumerate() {
                    let Some(place) = diagrand_geom::magnet_place(graphic, *magnet, canvas) else {
                        continue;
                    };
                    let distance = (place - point).hypot();
                    if distance <= reach && nearest.is_none_or(|(best, ..)| distance < best) {
                        nearest = Some((distance, graphic.id, at as i64 + 1, place));
                    }
                }
            });
        }
    }
    nearest.map(|(_, id, magnet, place)| (id, magnet, place))
}

/// Where every magnet on a canvas's visible layers is, as lines meet it.
pub fn magnets_on(canvas: &Canvas) -> Vec<Point> {
    let mut places = Vec::new();
    for layer in canvas.layers.iter().filter(|layer| layer.visible) {
        for top in &layer.graphics {
            top.walk(0, &mut |graphic: &Graphic, _| {
                places.extend(
                    graphic
                        .magnets
                        .iter()
                        .filter_map(|magnet| diagrand_geom::magnet_place(graphic, *magnet, canvas)),
                );
            });
        }
    }
    places
}

/// How near a magnet a line's end must be let go to be put on it: a little
/// more than a press must miss by to count.
fn magnet_reach(pointer: &Pointer) -> f64 {
    reach_of_magnets(pointer.slack)
}

/// The same, from how near a miss of a press still counts.
fn reach_of_magnets(slack: f64) -> f64 {
    slack * 2.0
}

/// Where the magnets of a graphic are, as lines meet them: its own first,
/// in their order, and then, for a group, those of whatever in it lines
/// may be attached to, since an end let go near one of those is put on it.
fn magnets_of(canvas: &Canvas, id: i64) -> Vec<Point> {
    let mut places = Vec::new();
    if let Some(graphic) = canvas.find(id) {
        graphic.walk(0, &mut |within: &Graphic, depth| {
            if depth == 0 || joinable(within) {
                places.extend(
                    within
                        .magnets
                        .iter()
                        .filter_map(|magnet| diagrand_geom::magnet_place(within, *magnet, canvas)),
                );
            }
        });
    }
    places
}

/// What a line's end on something shows over the canvas: the box and the
/// outline of what it would be attached to, its magnets, and the magnet
/// it would be on.
fn show_end(overlay: &mut Overlay, canvas: &Canvas, over: Option<EndPlace>) {
    let Some(target) = over.and_then(EndPlace::target) else {
        return;
    };
    overlay.target = extent_of(canvas, target);
    if let Some(graphic) = canvas.find(target) {
        select::outlines(graphic, canvas, &mut overlay.target_outlines);
    }
    overlay.magnets = magnets_of(canvas, target);
    if let Some(EndPlace::Magnet(_, magnet)) = over {
        overlay.magnet = usize::try_from(magnet - 1)
            .ok()
            .and_then(|at| overlay.magnets.get(at).copied());
    }
}

fn joint_at(canvas: &Canvas, point: Point, but: &[i64]) -> Option<i64> {
    hits(canvas, point, 0.0, false)
        .into_iter()
        .find(|id| !but.contains(id) && canvas.find(*id).is_some_and(joinable))
}

/// The box a graphic is drawn in, by its ID.
fn extent_of(canvas: &Canvas, id: i64) -> Option<Rect> {
    canvas
        .find(id)
        .and_then(Frame::of)
        .map(|frame| frame.extent())
}

impl Tool {
    #[cfg(test)]
    pub fn selection(&self) -> &[i64] {
        &self.selection
    }

    /// Takes the selection from the window, which keeps it. A press in
    /// progress goes on.
    /// Takes from the window the points chosen of the line selected.
    pub fn set_points(&mut self, points: Vec<usize>) {
        self.points = points;
    }

    pub fn set_selection(&mut self, selection: Vec<i64>) {
        self.selection = selection;
    }

    /// Which tool is in hand.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Takes another tool in hand. A press in progress is given up.
    pub fn set_mode(&mut self, mode: Mode) {
        if mode != self.mode {
            self.mode = mode;
            self.press = Press::Idle;
            self.hover = None;
            self.placing_guides = guides::Shown::default();
        }
    }

    /// The pointer is at a point of the canvas with no button held, or
    /// has left it (`None`). With the line tool in hand and no line begun,
    /// what a line pressed there would be drawn from is found, to be
    /// marked in the magnets' color with its magnets (the owner's design,
    /// 5 December 2026): exactly what [`down`](Self::down) would start the
    /// line on, the magnet within reach or the thing as a whole. `reach`
    /// is as for a press. Returns whether what is marked changed.
    pub fn hover(&mut self, canvas: &Canvas, at: Option<Point>, reach: f64) -> bool {
        let over = match at {
            Some(at) if self.mode == Mode::Line && self.press == Press::Idle => {
                end_at(canvas, at, &[], reach_of_magnets(reach))
            }
            _ => None,
        };
        let changed = over != self.hover;
        self.hover = over;
        changed
    }

    /// Whether the tool holds the pointer.
    pub fn is_pressed(&self) -> bool {
        self.press != Press::Idle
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
        self.pointer = Pointer {
            from: point,
            to: point,
            constrain: false,
            copy: false,
            slack: reach,
            grid: grid_of(canvas),
            guides: self.smart_guides,
            gone: false,
        };
        let pointer = &self.pointer;
        match self.mode {
            Mode::Select => {
                let (press, down) = select::down(
                    pointer,
                    &mut self.selection,
                    canvas,
                    point,
                    reach,
                    extend,
                    clicks,
                );
                self.press = press.map_or(Press::Idle, Press::Select);
                down
            }
            // A tool that draws takes the press wherever it lands.
            Mode::Shape => {
                self.press = Press::Shape;
                Down::Held { selected: None }
            }
            Mode::Line => {
                // A line drawn a point at a time takes the press as its
                // next point, or as its end.
                if let Press::Line(press) = &mut self.press
                    && press.clicking()
                {
                    return match press.click(pointer, canvas, point, clicks) {
                        line::Click::Goes => Down::Held { selected: None },
                        line::Click::Done(gesture) => {
                            self.press = Press::Idle;
                            Down::Asked {
                                gesture,
                                selected: None,
                            }
                        }
                        line::Click::GivenUp => {
                            self.press = Press::Idle;
                            Down::Held { selected: None }
                        }
                    };
                }
                self.hover = None;
                self.press = Press::Line(line::down(pointer, canvas, point));
                Down::Held { selected: None }
            }
            Mode::Text => {
                self.press = Press::Idle;
                text::down(pointer, &mut self.selection, canvas, point, reach)
            }
            Mode::Magnet => {
                self.press = Press::Magnet(magnet::down(pointer, canvas, point));
                Down::Held { selected: None }
            }
            // What is in hand is put down where the pointer is let go
            // ([`place_at`](Self::place_at)), whether or not it went down
            // here: the press chooses nothing and drags nothing.
            Mode::Place => {
                self.press = Press::Idle;
                Down::Held { selected: None }
            }
        }
    }

    /// Says how large what is in hand to be placed is, or that nothing is.
    pub fn set_placing_size(&mut self, size: Option<(f64, f64)>) {
        self.placing_size = size;
    }

    /// Turns the smart guides on or off: whether what is moved, resized
    /// or put down is lined up with what is round it.
    pub fn set_smart_guides(&mut self, on: bool) {
        self.smart_guides = on;
        if !on {
            self.placing_guides = guides::Shown::default();
        }
    }

    /// With something in hand to place, what putting it down with the
    /// pointer at a point of the canvas would come to: its middle there,
    /// and then lined up with what is round it by the smart guides, or
    /// its corner on the grid where the canvas snaps. `reach` is how near
    /// counts, in points. What it was lined up with is kept, to be shown
    /// ([`overlay`](Self::overlay)).
    ///
    /// **Over a shape or a line it is lined up with nothing**: there it
    /// takes the shape's place or goes into the line, and where exactly it
    /// is let go does not matter. Nor is it lined up where that would put
    /// it on one it was not on, so that whoever reads the place it was
    /// put at finds under it what the pointer was over.
    pub fn place_at(&mut self, canvas: &Canvas, point: Point, reach: f64) -> Option<Gesture> {
        self.placing_guides = guides::Shown::default();
        let size = self.placing_size.filter(|_| self.mode == Mode::Place)?;
        let grid = grid_of(canvas);
        let (plain, _) = place::at(size, point, grid, None);
        if !self.smart_guides || place::under(canvas, point, reach) != place::Under::Nothing {
            return Some(plain);
        }
        let guides = guides::Guides::of(canvas, &[]);
        let (lined, lines) = place::at(size, point, grid, Some((&guides, reach)));
        let Gesture::Place { at } = &lined else {
            return Some(plain);
        };
        let middle = Point::new(at.x + size.0 / 2.0, at.y + size.1 / 2.0);
        if place::under(canvas, middle, reach) != place::Under::Nothing {
            return Some(plain);
        }
        self.placing_guides = lines;
        Some(lined)
    }

    /// What is in hand to place is shown nowhere: the pointer has left,
    /// or it has been put down.
    pub fn place_nowhere(&mut self) {
        self.placing_guides = guides::Shown::default();
    }

    /// The pointer moves, held down. `constrain` is whether the key that
    /// keeps a drag straight, or a resizing in proportion, is held now.
    pub fn drag(&mut self, point: Point, constrain: bool) {
        if self.is_pressed() {
            self.pointer.to = point;
            self.pointer.constrain = constrain;
            if self.pointer.dragged().is_some() {
                self.pointer.gone = true;
            }
        }
    }

    /// Whether the key that copies what is dragged is held now: Option on
    /// a Mac, Alt elsewhere. Held when the pointer is let go, what was
    /// dragged is copied and the copy is put there; the originals stay.
    pub fn copying(&mut self, copy: bool) {
        self.pointer.copy = copy;
    }

    /// Looks at the canvas for what the drag has come to, which is to be
    /// done after each [`drag`](Self::drag). For an end of a line, or a
    /// line being drawn, it finds what the pointer is over that the end
    /// could be attached to. For a box being dragged out it chooses what
    /// the box touches, with what was kept from before, and returns the
    /// selection if that changed it.
    pub fn follow(&mut self, canvas: &Canvas) -> Option<Vec<i64>> {
        match &mut self.press {
            Press::Select(press) => {
                select::follow(press, &self.pointer, &mut self.selection, canvas)
            }
            Press::Line(press) => {
                press.follow(&self.pointer, canvas);
                None
            }
            Press::Idle | Press::Shape | Press::Magnet(_) => None,
        }
    }

    /// What the press would come to if the pointer were let go now: the
    /// change to the document, if the drag has gone far enough to make
    /// one.
    pub fn trying(&self) -> Option<Gesture> {
        let pointer = &self.pointer;
        match &self.press {
            Press::Idle => None,
            Press::Select(press) => select::trying(press, pointer, pointer.dragged()?),
            Press::Shape => pointer.dragged().and(shape::trying(pointer)),
            Press::Line(press) if press.clicking() => press.trying(pointer),
            Press::Line(press) => pointer.dragged().and(press.trying(pointer)),
            Press::Magnet(press) => magnet::trying(press, pointer),
        }
    }

    /// Whether a line is being drawn a point at a time, which goes on
    /// while the pointer is up: it is to be told where the pointer goes
    /// ([`drag`](Self::drag), [`follow`](Self::follow)) whether or not it
    /// is held down.
    pub fn is_clicking(&self) -> bool {
        matches!(&self.press, Press::Line(press) if press.clicking())
    }

    /// Escape, while a line is drawn a point at a time: it ends at the
    /// last point clicked. `None` if that makes no line, which is given up.
    pub fn finish(&mut self) -> Option<Gesture> {
        match std::mem::replace(&mut self.press, Press::Idle) {
            Press::Line(press) => press.finish(),
            other => {
                self.press = other;
                None
            }
        }
    }

    /// The pointer is let go. Returns what the press came to, if it came to
    /// anything: a change to the document, or one graphic fewer selected.
    pub fn up(&mut self) -> Option<Gesture> {
        // A line is ended by letting go on a shape; let go anywhere else
        // after a drag, it has a point there and goes on, a point at a
        // time, until a double click ends it (the owner's rule, 3 December
        // 2026). Clicked and let go, it goes on a point at a time too.
        if let Press::Line(press) = &mut self.press {
            if self.pointer.dragged().is_some() {
                if press.over().is_some() {
                    let done = press.trying(&self.pointer);
                    self.press = Press::Idle;
                    return done;
                }
                press.add_point(self.pointer.snapped(self.pointer.to));
            }
            press.go_on();
            return None;
        }
        if let Press::Magnet(press) = &self.press {
            let done = magnet::up(press, &self.pointer);
            self.press = Press::Idle;
            return done;
        }
        // A point of a line pressed and let go without being dragged is
        // chosen; with the adding key, added to those chosen, or taken out.
        if let Press::Select(select::Press::Pointing {
            line,
            point,
            extend,
            ..
        }) = &self.press
            && self.pointer.dragged().is_none()
        {
            let mut points = if *extend {
                self.points.clone()
            } else {
                Vec::new()
            };
            match points.iter().position(|chosen| chosen == point) {
                Some(at) if *extend => {
                    points.remove(at);
                }
                Some(_) => {}
                None => points.push(*point),
            }
            points.sort_unstable();
            let line = *line;
            self.press = Press::Idle;
            self.points.clone_from(&points);
            return Some(Gesture::ChoosePoints { line, points });
        }
        let change = self.trying();
        let press = std::mem::replace(&mut self.press, Press::Idle);
        if change.is_some() {
            return change;
        }
        // Not a drag. Pointed at with the adding key when it was selected
        // already, a graphic is selected no longer.
        if let Press::Select(press) = press
            && let Some(id) = select::dropped(&press)
            && self.pointer.dragged_nowhere()
        {
            self.selection.retain(|other| *other != id);
            return Some(Gesture::Select(self.selection.clone()));
        }
        None
    }

    /// The press is given up: nothing comes of it.
    pub fn cancel(&mut self) {
        self.press = Press::Idle;
    }

    /// What to draw over a canvas to show what is selected on it, and what
    /// the tool in hand is doing.
    pub fn overlay(&self, canvas: &Canvas) -> Overlay {
        let selecting = match &self.press {
            Press::Select(press) => Some(press),
            _ => None,
        };
        let mut overlay = select::overlay(
            selecting,
            &self.pointer,
            &self.selection,
            &self.points,
            canvas,
        );
        match &self.press {
            // A line being drawn: what it would end on.
            Press::Line(press) => show_end(&mut overlay, canvas, press.over()),
            // None begun yet: what one would be drawn from. Once the line
            // appears this is shown no longer.
            Press::Idle if self.mode == Mode::Line => show_end(&mut overlay, canvas, self.hover),
            _ => {}
        }
        // What is in hand to place has been lined up with.
        if self.mode == Mode::Place {
            overlay.guides.clone_from(&self.placing_guides.lined);
            overlay.measures.clone_from(&self.placing_guides.measured);
        }
        if self.mode == Mode::Magnet {
            let press = match &self.press {
                Press::Magnet(press) => Some(press),
                _ => None,
            };
            magnet::overlay(&mut overlay, press, &self.pointer, canvas);
        }
        overlay
    }
}
