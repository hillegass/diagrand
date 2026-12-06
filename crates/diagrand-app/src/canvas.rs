//! The canvas: a widget that shows a picture of a diagram and lets it be
//! moved about and magnified.
//!
//! The widget owns the view of the picture: how large, and which part. A
//! drag on nothing or a turn of the wheel changes that and repaints,
//! without the rest of the window hearing of it. A change of magnification
//! is reported, so that the window can show the figure.
//!
//! Given the canvas the picture is of, it also lets graphics be chosen,
//! dragged and resized (`select`). While something is dragged the window is
//! told what the drag would come to, so that it can show the document as
//! it would be; when the pointer is let go it is told what the press did
//! come to, and changes the document.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::rich::{Clip, EditorAction, Format, RichEditor};
use diagrand_engine::hit::label_place;
use diagrand_geom::outline;
use diagrand_model::{Canvas, RulerScale};
use diagrand_render::DisplayList;
use diagrand_ui_kit::theme::colors;
use kurbo::{Affine, Axis, Line, Point, Rect, Size, Stroke, Vec2};
use xilem::TextAlign;
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::masonry::accesskit::{Node, Role};
use xilem::masonry::core::keyboard::Key;
use xilem::masonry::core::{
    AccessCtx, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerButton,
    PointerButtonEvent, PointerEvent, PointerGesture, PointerScrollEvent, PointerUpdate,
    PropertiesMut, PropertiesRef, RegisterCtx, ScrollDelta, TextEvent, Widget, WidgetMut,
    render_text,
};
use xilem::masonry::core::{
    ActionCtx, ErasedAction, NewWidget, Update, UpdateCtx, WidgetId, WidgetPod,
};
use xilem::masonry::imaging::Painter;
use xilem::masonry::layout::{LenDef, SizeDef};
use xilem::masonry::layout::{LenReq, Length};
use xilem::masonry::parley::{GenericFamily, Layout, StyleProperty};
use xilem::peniko::Color;
use xilem::{Pod, ViewCtx};

use crate::replay::{Extents, Images, replay};
use crate::ruler::marks;
use crate::tool::{Down, Gesture, Handle, Mode, Tool};

/// The smallest and largest magnification: 5% and 6,400%.
const ZOOM_RANGE: (f64, f64) = (0.05, 64.0);

/// How much of the widget a picture fills when it is fitted to it.
const FIT_SHARE: f64 = 0.94;

/// The distance one notch of a wheel, or one press of an arrow key, moves
/// the picture, in pixels.
pub const LINE: f64 = 40.0;

/// How wide a ruler is, in pixels.
pub const RULER: f64 = 18.0;

/// The size of the numbers on a ruler.
const RULER_TEXT: f32 = 9.5;

/// How long the marks on a ruler are: one with a number, and one between.
const MARK_LENGTHS: (f64, f64) = (RULER, 5.0);

/// No more numbers than this are kept set, ready to paint.
const MOST_KEPT_NUMBERS: usize = 512;

/// How much one step of magnifying magnifies.
pub const ZOOM_STEP: f64 = 1.25;

/// Something the window asks of the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewCommand {
    /// Show the whole picture.
    Fit,
    /// One point to a pixel.
    ActualSize,
    /// Magnify by a factor about the middle of the view.
    ZoomBy(f64),
    /// Move the view over the picture, by so many pixels.
    PanBy(Vec2),
    /// Change how the words being typed are set, where they are selected.
    Format(Format),
    /// Cut, copy, paste or select within the words being typed.
    Clip(Clip),
    /// Move the view by as little as shows a part of the canvas, in
    /// points, with a little room round it; not if it shows already.
    Reveal(Rect),
}

/// What the canvas tells the window.
#[derive(Debug)]
pub enum CanvasAction {
    /// The magnification changed.
    Zoom(f64),
    /// News of a press of the pointer.
    Press(Report),
}

/// News of a press of the pointer on the canvas.
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    /// What the press would come to if the pointer were let go now: a
    /// change to show without making it, or with `None` no change after
    /// all.
    Trying(Option<Gesture>),
    /// What it came to.
    Done(Gesture),
    /// Words are being typed on the canvas, or no longer are. While they
    /// are, the keys are the editor's: a key that would run a command by
    /// itself must not.
    Typing(bool),
    /// The words being typed, what is selected in them, and the style
    /// chosen for what is typed next if one was: what the inspector reads
    /// and sets while they are typed. `on` is whose they are, if anyone's
    /// yet. Said whenever the selection changes.
    Words {
        on: Option<i64>,
        text: diagrand_text::attributed::AttributedText,
        selection: std::ops::Range<usize>,
        typing: Option<Box<diagrand_text::attributed::CharacterAttributes>>,
    },
    /// The second button was pressed, for a menu of what can be done to
    /// what was pressed on, which has been chosen as a click chooses it:
    /// where, in the window.
    Context(Point),
    /// A shape whose words are an equation was pressed twice: its words
    /// are edited in a panel of their own, not typed over on the canvas
    /// (Plan/20, section 6). Where the shape is, in the window.
    Equation { graphic: i64, place: Rect },
}

/// Words being typed, in the editor that lies over the picture.
#[derive(Debug, Clone, PartialEq)]
struct Typing {
    /// Whose they are.
    target: Written,
    /// What the words were when typing began, and what they are now,
    /// styles and all.
    was: diagrand_text::attributed::AttributedText,
    text: diagrand_text::attributed::AttributedText,
    /// The room they have on the canvas, in points.
    room: diagrand_model::Rect,
    /// Whether they are broken to the room's width, or run on.
    wraps: bool,
    /// Where across the room they are set: 0 for the left, 1 for the right.
    across: f64,
    /// Where upright in the room: 0 for the top, 1 for the bottom.
    down: f64,
    /// The magnification the editor's type was set for.
    zoom: f64,
    /// How big the words are as the editor last set them, in points.
    measured: Option<(f64, f64)>,
    /// How the shape grows if the words need more room than it has, if it
    /// is one that does; and its bounds now, if it has grown.
    grows: Option<Grows>,
    grown: Option<diagrand_model::Rect>,
    /// Whether the keys have gone elsewhere, to the inspector say, and not
    /// yet come back.
    away: bool,
}

/// How a shape grows taller to hold the words typed into it (the owner's
/// rule, 3 December 2026): never smaller than it was drawn, from its top
/// edge, its room for words keeping its share of its height.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Grows {
    /// Its bounds as they were when the typing began.
    bounds: diagrand_model::Rect,
    /// The room its outline gives words then, padding and all.
    area: diagrand_model::Rect,
    /// The padding kept clear above and below the words.
    padding: f64,
}

/// A shape's room for words, mirrored as its outline is where the shape is
/// turned over.
fn mirrored(
    mut area: diagrand_model::Rect,
    bounds: &diagrand_model::Rect,
    graphic: &diagrand_model::Graphic,
) -> diagrand_model::Rect {
    if graphic.flipped_horizontally {
        area.x = bounds.x + bounds.max_x() - area.max_x();
    }
    if graphic.flipped_vertically {
        area.y = bounds.y + bounds.max_y() - area.max_y();
    }
    area
}

impl Grows {
    /// The bounds the shape needs for words of a height, and the room the
    /// words then have: `None` if it has room enough as it was.
    fn for_words(&self, height: f64) -> Option<(diagrand_model::Rect, diagrand_model::Rect)> {
        let share = self.area.height / self.bounds.height;
        let needed = (height + 2.0 * self.padding) / share;
        if needed <= self.bounds.height + 0.5 {
            return None;
        }
        let needed = needed.ceil();
        let scale = needed / self.bounds.height;
        let bounds = diagrand_model::Rect {
            height: needed,
            ..self.bounds
        };
        let area = diagrand_model::Rect {
            y: self.bounds.y + (self.area.y - self.bounds.y) * scale,
            height: self.area.height * scale,
            ..self.area
        };
        Some((bounds, area))
    }
}

/// A ruler guide being dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
struct GuideDrag {
    /// Whether it runs up and down, at an x; else across, at a y.
    upright: bool,
    /// Which of the canvas's guides it is, if it is one already.
    index: Option<usize>,
    /// Where it is, on the canvas.
    at: f64,
    /// Whether the pointer is over a ruler, where letting go of it takes
    /// it away.
    over_ruler: bool,
}

/// What words being typed belong to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Written {
    /// A shape or a label that is there.
    Over(i64),
    /// Nothing yet: new words, to stand at a place.
    At(diagrand_model::Point),
    /// Nothing yet: new words, to be a label of a line, a share of the way
    /// along it, whose middle is at a place.
    OnLine {
        line: i64,
        position: f64,
        at: diagrand_model::Point,
    },
}

impl Written {
    /// Whether the words are new, set in the text tool's style.
    fn is_new(self) -> bool {
        !matches!(self, Written::Over(_))
    }
}

/// How the words of a graphic are set, as far as the editor can follow.
struct Set {
    color: Color,
    align: TextAlign,
}

/// How wide the editor is for words that have no room given them yet, and
/// the least it is ever given, in pixels.
const EDITOR_WIDTHS: (f64, f64) = (240.0, 24.0);

/// Reads how a graphic's words are set, through the same table the tool's
/// `set` command uses.
fn set_of(graphic: Option<&diagrand_model::Graphic>) -> Set {
    let read = |name: &str| {
        let graphic = graphic?;
        diagrand_engine::properties::find(name)?.read(graphic)
    };
    let color = read("text.color")
        .and_then(|hex| {
            let digits = hex.strip_prefix('#')?;
            let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
            Some(Color::from_rgb8(part(0)?, part(2)?, part(4)?))
        })
        .unwrap_or(Color::BLACK);
    let align = match read("text.align").as_deref() {
        Some("left") => TextAlign::Left,
        Some("right") => TextAlign::Right,
        Some("justify") => TextAlign::Justify,
        _ => TextAlign::Center,
    };
    Set { color, align }
}

/// The style words typed into a graphic that has none yet are to have, and
/// their alignment: as the table of properties reads them, so that they are
/// what the inspector shows (OmniGraffle's defaults where it states none).
fn style_of_words(
    graphic: Option<&diagrand_model::Graphic>,
) -> (
    diagrand_text::attributed::CharacterAttributes,
    diagrand_text::attributed::Alignment,
) {
    use diagrand_text::attributed::{Alignment, CharacterAttributes, Color, ColorSpace};
    let read = |name: &str| {
        let graphic = graphic?;
        diagrand_engine::properties::find(name)?.read(graphic)
    };
    let color = read("text.color").and_then(|hex| {
        let digits = hex.strip_prefix('#')?;
        let part = |at: usize| {
            u8::from_str_radix(digits.get(at..at + 2)?, 16)
                .ok()
                .map(|byte| f64::from(byte) / 255.0)
        };
        Some(Color {
            red: part(0)?,
            green: part(2)?,
            blue: part(4)?,
            alpha: part(6).unwrap_or(1.0),
            space: ColorSpace::Srgb,
        })
    });
    let character = CharacterAttributes {
        font: Some(read("font").unwrap_or_else(|| "HelveticaNeue".to_owned())),
        size: Some(
            read("font.size")
                .and_then(|size| size.parse().ok())
                .unwrap_or(16.0),
        ),
        color: color.or(Some(Color {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
            space: ColorSpace::Srgb,
        })),
        ..Default::default()
    };
    let alignment = match read("text.align").as_deref() {
        Some("left") => Alignment::Left,
        Some("right") => Alignment::Right,
        Some("justify") => Alignment::Justified,
        _ => Alignment::Center,
    };
    (character, alignment)
}

/// How near the pointer must be to a graphic or a handle to have it, in
/// pixels.
pub(crate) const REACH: f64 = 5.0;

/// How a smart guide is drawn: how strongly, of its own lighter blue (the
/// rest of it is what is under it, showing through; six tenths of the
/// selection's blue at first, which the owner found "a little harder to
/// see" on a black canvas, 5 December 2026); how wide, in
/// pixels; the dashes of a line through edges that meet; and, for a line
/// along a gap or a size, how far short of the shapes it stops and how
/// long the stroke across each of its ends is.
const GUIDE_STRENGTH: f32 = 0.8;
const GUIDE_WIDTH: f64 = 1.5;
const GUIDE_DASHES: [f64; 2] = [5.0, 3.0];
const GUIDE_SHORT: f64 = 4.0;
const GUIDE_END: f64 = 7.0;

/// The strokes that show a gap or a size, for the line along it in
/// pixels: the line itself, stopped a little short of each end so that it
/// does not touch the shapes the gap is between (the owner's wish, 5
/// December 2026), and a short stroke across it where it then begins and
/// ends. A gap too small to be short of both ends by so much is short by a
/// quarter of itself; a line of no length has no strokes.
fn measure_strokes(line: Line) -> [Option<Line>; 3] {
    let along = line.p1 - line.p0;
    let length = along.hypot();
    if length <= 0.0 {
        return [None; 3];
    }
    let along = along / length;
    let short = GUIDE_SHORT.min(length / 4.0);
    let (from, to) = (line.p0 + along * short, line.p1 - along * short);
    let side = Vec2::new(-along.y, along.x) * (GUIDE_END / 2.0);
    [
        Some(Line::new(from, to)),
        Some(Line::new(from - side, from + side)),
        Some(Line::new(to - side, to + side)),
    ]
}

/// How big a handle is drawn, in pixels.
const HANDLE: f64 = 7.0;

/// How wide a selected line is drawn over, in pixels.
const LINE_GLOW: f64 = 2.5;

/// How thick the mark is over what a line would be drawn from or end on.
const TARGET_GLOW: f64 = 3.0;

/// The widget.
pub struct DiagramWidget {
    list: Arc<DisplayList>,
    extents: Extents,
    images: Images,
    /// How many items the last painting drew.
    drawn: usize,
    /// Pixels to the point.
    zoom: f64,
    /// The point of the canvas at the widget's top left corner.
    origin: Point,
    size: Size,
    /// Whether the picture is still to be fitted to the widget: it is
    /// fitted once, when first there is room to fit it to, and after that
    /// only when it is asked for or the picture is of something else.
    /// Nothing else moves the view: not the window changing size, not the
    /// drawing growing or shrinking as it is edited.
    to_fit: bool,
    /// Until when the picture is fitted again whenever the widget changes
    /// size: the window has been asked to change size and has not yet.
    refit_until: Option<std::time::Instant>,
    /// While dragging: where the pointer went down, and the origin then.
    drag: Option<(Point, Point)>,
    /// What the rulers measure in, if they are showing.
    rulers: Option<RulerScale>,
    /// Whether every magnet on the canvas is shown (View ▸ Magnets).
    magnets: bool,
    /// The numbers on the rulers, set and kept from one painting to the
    /// next.
    numbers: HashMap<String, Layout<BrushIndex>>,
    /// The canvas the picture is of, when what is on it may be chosen and
    /// moved.
    canvas: Option<Arc<Canvas>>,
    /// What is selected, and what the pointer is doing to it.
    tool: Tool,
    /// What the window was last told the press in hand would come to.
    trying: Option<Gesture>,
    /// Whether the space bar is held: a drag then moves the picture,
    /// whatever is under the pointer.
    space: bool,
    /// A ruler guide being dragged: out of a ruler, or one there already
    /// (by its place in its canvas's list), and where it is now.
    guide: Option<GuideDrag>,
    /// The editor words are typed in. It lies over the picture where the
    /// words belong while they are typed, and is put away otherwise.
    editor: WidgetPod<RichEditor>,
    /// The words being typed, if any are.
    typing: Option<Typing>,
    /// How new words typed where there is nothing are set: the text
    /// tool's style, if the window gave one.
    new_words: Option<Arc<diagrand_model::Graphic>>,
}

impl DiagramWidget {
    pub fn new(list: Arc<DisplayList>) -> Self {
        Self {
            extents: Extents::of(&list),
            list,
            images: Images::default(),
            drawn: 0,
            zoom: 1.0,
            origin: Point::ZERO,
            size: Size::ZERO,
            to_fit: true,
            refit_until: None,
            drag: None,
            rulers: None,
            magnets: false,
            numbers: HashMap::new(),
            canvas: None,
            tool: Tool::default(),
            trying: None,
            guide: None,
            space: false,
            editor: NewWidget::new(RichEditor::new()).to_pod(),
            typing: None,
            new_words: None,
        }
    }

    /// Lets what is on a canvas be chosen and moved.
    pub fn with_editing(mut self, canvas: Arc<Canvas>, selection: Vec<i64>) -> Self {
        self.canvas = Some(canvas);
        self.tool.set_selection(selection);
        self
    }

    /// Has the picture fitted again whenever the widget changes size,
    /// until a time: while the window is coming to a size it was asked for.
    pub fn with_refit_until(mut self, until: Option<std::time::Instant>) -> Self {
        self.refit_until = until;
        self
    }

    /// As [`with_refit_until`](Self::with_refit_until), for a widget that is
    /// there already.
    pub fn set_refit_until(this: &mut WidgetMut<'_, Self>, until: Option<std::time::Instant>) {
        this.widget.refit_until = until;
    }

    /// Puts a tool in hand.
    pub fn with_mode(mut self, mode: Mode) -> Self {
        self.tool.set_mode(mode);
        self
    }

    /// Says how new words are to be set: as a graphic is, the text tool's
    /// style say.
    pub fn set_new_words(
        this: &mut WidgetMut<'_, Self>,
        like: Option<Arc<diagrand_model::Graphic>>,
    ) {
        this.widget.new_words = like;
    }

    /// Puts another tool in hand. What the tool before was trying is
    /// given up with it, the window having put its picture away.
    pub fn set_mode(this: &mut WidgetMut<'_, Self>, mode: Mode) {
        if this.widget.tool.mode() != mode {
            this.widget.trying = None;
        }
        this.widget.tool.set_mode(mode);
        this.ctx.request_render();
    }

    /// Says how large what is in hand to be placed is, or that nothing is.
    pub fn set_placing_size(this: &mut WidgetMut<'_, Self>, size: Option<(f64, f64)>) {
        this.widget.tool.set_placing_size(size);
    }

    /// Turns the smart guides on or off.
    pub fn set_smart_guides(this: &mut WidgetMut<'_, Self>, on: bool) {
        this.widget.tool.set_smart_guides(on);
        this.ctx.request_render();
    }

    /// With something in hand to place, shows it where it would be put
    /// were it let go with the pointer at a place of the widget, or with
    /// `None`, the pointer being elsewhere, shows it no longer. It is
    /// shown as anything dragged is: the window tries the change and draws
    /// what comes of it.
    fn show_placing(&mut self, ctx: &mut EventCtx<'_>, now: Option<Point>) {
        let gesture = now.and_then(|now| self.placing_at(now));
        // What it is lined up with is drawn here, over the picture.
        ctx.request_render();
        if gesture != self.trying {
            self.trying = gesture.clone();
            ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Trying(gesture)));
        }
    }

    /// What putting down what is in hand at a place of the widget would
    /// come to: nothing in a ruler or off the widget.
    fn placing_at(&mut self, now: Point) -> Option<Gesture> {
        let ruler = if self.rulers.is_some() { RULER } else { 0.0 };
        let inside = now.x >= ruler
            && now.y >= ruler
            && now.x <= self.size.width
            && now.y <= self.size.height;
        let Some(canvas) = self.canvas.clone().filter(|_| inside) else {
            self.tool.place_nowhere();
            return None;
        };
        let point = self.view().inverse() * now;
        self.tool.place_at(&canvas, point, REACH / self.zoom)
    }

    /// Shows rulers along the top and the left, or takes them away.
    pub fn with_rulers(mut self, rulers: Option<RulerScale>) -> Self {
        self.rulers = rulers;
        self
    }

    /// The part of the widget the picture shows through: all of it but the
    /// rulers.
    fn window(&self) -> Rect {
        let edge = if self.rulers.is_some() { RULER } else { 0.0 };
        Rect::new(
            edge.min(self.size.width),
            edge.min(self.size.height),
            self.size.width,
            self.size.height,
        )
    }

    /// Magnification and place that show the whole picture in the widget.
    fn fit(&mut self) {
        let area = self.list.area;
        let window = self.window();
        if window.is_zero_area() || area.is_zero_area() {
            // Nothing to fit, or nothing to fit it to, yet.
            self.to_fit = true;
            return;
        }
        self.to_fit = false;
        let zoom = (window.width() / area.width()).min(window.height() / area.height()) * FIT_SHARE;
        self.zoom = zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        self.center_on(area.center());
    }

    /// Moves the view by as little as brings `area`, in points, into what
    /// shows, with a margin round it; where it is larger than what shows,
    /// its top and left are shown. Not centred: as little as will do (the
    /// owner's wish, 4 December 2026).
    fn reveal(&mut self, area: Rect) {
        /// The room left round it, in pixels.
        const MARGIN: f64 = 24.0;
        if !area.is_finite() || self.zoom <= 0.0 {
            return;
        }
        let window = self.window();
        let shows = Rect::new(
            self.origin.x + window.x0 / self.zoom,
            self.origin.y + window.y0 / self.zoom,
            self.origin.x + window.x1 / self.zoom,
            self.origin.y + window.y1 / self.zoom,
        );
        let room = MARGIN / self.zoom;
        let wanted = area.inflate(room, room);
        // How far along one way: to its far end if that is out of sight,
        // but never so far that its near end goes.
        let along = |near: f64, far: f64, from: f64, to: f64| {
            if near < from {
                near - from
            } else if far > to {
                (far - to).min(near - from)
            } else {
                0.0
            }
        };
        self.origin.x += along(wanted.x0, wanted.x1, shows.x0, shows.x1);
        self.origin.y += along(wanted.y0, wanted.y1, shows.y0, shows.y1);
    }

    fn center_on(&mut self, point: Point) {
        self.origin = point - self.middle().to_vec2() / self.zoom;
    }

    /// Magnifies by a factor, keeping the point under `anchor` (in the
    /// widget's own coordinates) where it is. Returns whether the
    /// magnification changed.
    fn zoom_about(&mut self, factor: f64, anchor: Point) -> bool {
        self.zoom_to(self.zoom * factor, anchor)
    }

    /// Sets the magnification, keeping the point under `anchor` where it is.
    /// Returns whether the magnification changed.
    fn zoom_to(&mut self, zoom: f64, anchor: Point) -> bool {
        if !zoom.is_finite() {
            return false;
        }
        let zoom = zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        if zoom == self.zoom {
            return false;
        }
        let held = self.origin + anchor.to_vec2() / self.zoom;
        self.zoom = zoom;
        self.origin = held - anchor.to_vec2() / zoom;
        true
    }

    /// The middle of the part the picture shows through.
    fn middle(&self) -> Point {
        self.window().center()
    }

    /// Carries points on the canvas to the widget's coordinates.
    /// The ruler guide a press at a place takes up: a new one out of a
    /// ruler, or one of the canvas's own, where nothing else is under the
    /// pointer and the selection tool is in hand.
    fn guide_at(&self, at: Point) -> Option<GuideDrag> {
        let canvas = self.canvas.as_ref()?;
        let point = self.view().inverse() * at;
        let new = |upright: bool| GuideDrag {
            upright,
            index: None,
            at: if upright { point.x } else { point.y }.round(),
            over_ruler: true,
        };
        if self.rulers.is_some() {
            match (at.x < RULER, at.y < RULER) {
                (true, true) => return None,
                (false, true) => return Some(new(false)),
                (true, false) => return Some(new(true)),
                (false, false) => {}
            }
        }
        if self.tool.mode() != Mode::Select {
            return None;
        }
        let reach = REACH / self.zoom;
        if diagrand_engine::hit::hit(canvas, point, reach).is_some() {
            return None;
        }
        let near = |list: &[f64], at: f64| {
            list.iter()
                .enumerate()
                .filter(|(_, place)| (*place - at).abs() <= reach)
                .min_by(|a, b| (a.1 - at).abs().total_cmp(&(b.1 - at).abs()))
                .map(|(index, place)| (index, *place))
        };
        if let Some((index, place)) = near(&canvas.vertical_guides, point.x) {
            return Some(GuideDrag {
                upright: true,
                index: Some(index),
                at: place,
                over_ruler: false,
            });
        }
        near(&canvas.horizontal_guides, point.y).map(|(index, place)| GuideDrag {
            upright: false,
            index: Some(index),
            at: place,
            over_ruler: false,
        })
    }

    /// Paints the canvas's ruler guides across the picture, and one being
    /// dragged where it is now.
    fn paint_guides(&self, painter: &mut Painter<'_>, view: Affine) {
        let Some(canvas) = &self.canvas else {
            return;
        };
        let dragged = self.guide;
        let mut lines: Vec<(bool, f64)> = Vec::new();
        for (upright, list) in [
            (true, &canvas.vertical_guides),
            (false, &canvas.horizontal_guides),
        ] {
            for (index, at) in list.iter().enumerate() {
                let taken_up = dragged
                    .is_some_and(|guide| guide.upright == upright && guide.index == Some(index));
                if !taken_up {
                    lines.push((upright, *at));
                }
            }
        }
        if let Some(guide) = dragged.filter(|guide| !guide.over_ruler) {
            lines.push((guide.upright, guide.at));
        }
        let size = self.size;
        for (upright, at) in lines {
            let place = view * Point::new(at, at);
            let line = if upright {
                let x = place.x.round() + 0.5;
                Line::new((x, 0.0), (x, size.height))
            } else {
                let y = place.y.round() + 0.5;
                Line::new((0.0, y), (size.width, y))
            };
            painter
                .stroke(line, &Stroke::new(1.0), colors::GUIDE)
                .draw();
        }
    }

    fn view(&self) -> Affine {
        Affine::scale(self.zoom) * Affine::translate(-self.origin.to_vec2())
    }

    /// Shows another picture. With `refit` it is fitted to the widget, as
    /// a picture of something else should be. Without, the view stays
    /// exactly as it is, however much larger or smaller the drawing has
    /// become: a picture of the same canvas after a change should not
    /// jump, and is fitted again only when that is asked for.
    pub fn set_picture(this: &mut WidgetMut<'_, Self>, list: Arc<DisplayList>, refit: bool) {
        this.widget.extents = Extents::of(&list);
        this.widget.list = list;
        this.widget.images.clear();
        if refit {
            this.widget.fit();
        }
        let zoom = this.widget.zoom;
        this.ctx
            .submit_action::<CanvasAction>(CanvasAction::Zoom(zoom));
        this.ctx.request_render();
    }

    /// Takes the points chosen of the line selected.
    pub fn set_points(this: &mut WidgetMut<'_, Self>, points: Vec<usize>) {
        this.widget.tool.set_points(points);
        this.ctx.request_render();
    }

    /// Shows every magnet on the canvas, or only those of what a line's
    /// end is dragged near.
    pub fn set_magnets(this: &mut WidgetMut<'_, Self>, shown: bool) {
        if this.widget.magnets != shown {
            this.widget.magnets = shown;
            this.ctx.request_render();
        }
    }

    /// Shows rulers, or takes them away. The view stays as it is.
    pub fn set_rulers(this: &mut WidgetMut<'_, Self>, rulers: Option<RulerScale>) {
        if this.widget.rulers == rulers {
            return;
        }
        this.widget.rulers = rulers;
        this.ctx.request_render();
    }

    /// Takes the canvas the picture is of and what is selected on it, or
    /// with no canvas stops anything being chosen.
    pub fn set_editing(
        this: &mut WidgetMut<'_, Self>,
        canvas: Option<Arc<Canvas>>,
        selection: Vec<i64>,
    ) {
        if canvas.is_none() {
            this.widget.tool.cancel();
        }
        this.widget.canvas = canvas;
        this.widget.tool.set_selection(selection);
        this.ctx.request_render();
    }

    /// Carries out what the window asked.
    pub fn apply(this: &mut WidgetMut<'_, Self>, command: ViewCommand) {
        // A style for the words being typed is the editor's affair; with
        // none being typed, there is nothing to do.
        if let ViewCommand::Format(format) = command {
            if this.widget.typing.is_some() {
                let mut editor = this.ctx.get_mut(&mut this.widget.editor);
                RichEditor::format(&mut editor, format);
            }
            return;
        }
        if let ViewCommand::Clip(clip) = command {
            if this.widget.typing.is_some() {
                let mut editor = this.ctx.get_mut(&mut this.widget.editor);
                RichEditor::clip(&mut editor, clip);
            }
            return;
        }
        let widget = &mut *this.widget;
        match command {
            ViewCommand::Fit => widget.fit(),
            ViewCommand::ActualSize => {
                let middle = widget.middle();
                widget.zoom_to(1.0, middle);
            }
            ViewCommand::ZoomBy(factor) => {
                let middle = widget.middle();
                widget.zoom_about(factor, middle);
            }
            ViewCommand::Reveal(area) => widget.reveal(area),
            ViewCommand::PanBy(pixels) => {
                if pixels.x.is_finite() && pixels.y.is_finite() {
                    widget.origin += pixels / widget.zoom;
                }
            }
            ViewCommand::Format(_) | ViewCommand::Clip(_) => {}
        }
        let zoom = widget.zoom;
        this.ctx
            .submit_action::<CanvasAction>(CanvasAction::Zoom(zoom));
        this.ctx.request_render();
    }
}

impl DiagramWidget {
    /// A number, or the name of a unit, set in the small type of the
    /// rulers. Each is set once and kept.
    fn number(&mut self, ctx: &mut PaintCtx<'_>, text: &str) -> &Layout<BrushIndex> {
        // Looked for before a key is made, which would be a copy of the
        // words at every paint.
        if self.numbers.contains_key(text) {
            return &self.numbers[text];
        }
        if self.numbers.len() >= MOST_KEPT_NUMBERS {
            self.numbers.clear();
        }
        self.numbers.entry(text.to_owned()).or_insert_with(|| {
            let (font_ctx, layout_ctx) = ctx.text_contexts();
            let mut builder = layout_ctx.ranged_builder(font_ctx, text, 1.0, true);
            builder.push_default(StyleProperty::FontSize(RULER_TEXT));
            builder.push_default(GenericFamily::SystemUi);
            let mut layout = Layout::new();
            builder.build_into(&mut layout, text);
            layout.break_all_lines(None);
            layout
        })
    }

    /// Paints the rulers over the edges of the picture: one along the top,
    /// one down the left, and the name of the unit where they meet.
    fn paint_rulers(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        painter: &mut Painter<'_>,
        scale: RulerScale,
    ) {
        const PAPER: Color = colors::PANEL;
        const INK: Color = Color::from_rgb8(0xA8, 0xA8, 0xA8);
        const NUMBERS: Color = Color::from_rgb8(0x6A, 0x6A, 0x6A);
        let size = self.size;
        let stroke = Stroke::new(1.0);
        painter.fill_rect(Rect::new(0.0, 0.0, size.width, RULER), PAPER);
        painter.fill_rect(Rect::new(0.0, 0.0, RULER, size.height), PAPER);

        // Along the top. The ruler begins where the left one ends.
        let start = self.origin.x + RULER / self.zoom;
        for mark in marks(start, self.zoom, size.width - RULER, scale) {
            // Marks sit on whole pixels, so that they are sharp.
            let x = (RULER + mark.at).floor() + 0.5;
            let length = if mark.label.is_some() {
                MARK_LENGTHS.0
            } else {
                MARK_LENGTHS.1
            };
            painter
                .stroke(Line::new((x, RULER - length), (x, RULER)), &stroke, INK)
                .draw();
            if let Some(label) = &mark.label {
                let number = self.number(ctx, label);
                render_text(
                    painter,
                    Affine::translate((x + 3.0, 1.0)),
                    number,
                    &[NUMBERS.into()],
                    true,
                );
            }
        }

        // Down the left, with its numbers turned to read upward.
        let start = self.origin.y + RULER / self.zoom;
        for mark in marks(start, self.zoom, size.height - RULER, scale) {
            let y = (RULER + mark.at).floor() + 0.5;
            let length = if mark.label.is_some() {
                MARK_LENGTHS.0
            } else {
                MARK_LENGTHS.1
            };
            painter
                .stroke(Line::new((RULER - length, y), (RULER, y)), &stroke, INK)
                .draw();
            if let Some(label) = &mark.label {
                let number = self.number(ctx, label);
                let turned = Affine::translate((1.0, y - 3.0))
                    * Affine::rotate(-std::f64::consts::FRAC_PI_2);
                render_text(painter, turned, number, &[NUMBERS.into()], true);
            }
        }

        // The corner, over the ends of both, says what the numbers count.
        painter.fill_rect(Rect::new(0.0, 0.0, RULER, RULER), PAPER);
        let unit = self.number(ctx, scale.unit.abbreviation());
        let across = (RULER - f64::from(unit.width())) / 2.0;
        let down = (RULER - f64::from(unit.height())) / 2.0;
        render_text(
            painter,
            Affine::translate((across.max(0.0), down.max(0.0))),
            unit,
            &[INK.into()],
            true,
        );
        painter
            .stroke(
                Line::new((0.0, RULER - 0.5), (size.width, RULER - 0.5)),
                &stroke,
                INK,
            )
            .draw();
        painter
            .stroke(
                Line::new((RULER - 0.5, 0.0), (RULER - 0.5, size.height)),
                &stroke,
                INK,
            )
            .draw();
    }
}

/// Puts the editor away, if words are being typed, and reports what was
/// typed. A macro, since each of the toolkit's contexts is a type of its
/// own.
macro_rules! put_away {
    ($widget:ident, $ctx:ident) => {{
        let reports = $widget.end_typing();
        if !reports.is_empty() {
            for report in reports {
                $ctx.submit_action::<CanvasAction>(CanvasAction::Press(report));
            }
            $ctx.set_stashed(&mut $widget.editor, true);
        }
    }};
}

impl DiagramWidget {
    /// Begins typing: over the words of a shape or a label, or at a place
    /// where there is nothing. The editor is set as the words are, as
    /// nearly as it can be, and laid over where they belong.
    fn begin_typing(&mut self, ctx: &mut EventCtx<'_>, target: Written, canvas: &Canvas) {
        let graphic = match target {
            Written::Over(id) => canvas.find(id),
            _ => None,
        };
        // New words are set in the text tool's style, but are new.
        let set = if target.is_new() {
            set_of(self.new_words.as_deref())
        } else {
            set_of(graphic)
        };
        let mut grows = None;
        let (room, wraps, down) = match (target, graphic) {
            // New words are set where they will stand: inside the room a
            // box keeps clear round its words, the box's corner where the
            // pointer went down. So the caret is about where the pointer
            // was, and nothing moves when the typing is done.
            (Written::At(at), _) => {
                let padding = diagrand_model::Shape::default().text;
                let corner = diagrand_model::Rect::new(
                    at.x + padding.side_padding,
                    at.y + padding.vertical_padding,
                    0.0,
                    0.0,
                );
                (corner, false, 0.0)
            }
            // A new label is set with its middle on the line, where it will
            // be placed.
            (Written::OnLine { at, .. }, _) => {
                (diagrand_model::Rect::new(at.x, at.y, 0.0, 0.0), false, 0.5)
            }
            (Written::Over(_), Some(graphic)) => {
                let Some(shape) = graphic.as_shape() else {
                    return;
                };
                // The room the outline gives to words, less the padding
                // kept clear; for a label, where its line carries it.
                let area = if shape.label_of.is_some() {
                    label_place(graphic, canvas).unwrap_or(shape.bounds)
                } else {
                    // The room belongs to the outline, and is mirrored with
                    // it, as the canvas draws the words (`ShapeText`): the
                    // words are typed where they are drawn (the owner found
                    // them typed on the other side of the middle of a shape
                    // turned over, 4 December 2026).
                    let room =
                        outline(shape, graphic.style.stroke.corner_radius, Some(canvas)).text_area;
                    mirrored(room, &shape.bounds, graphic)
                };
                let side = shape.text.side_padding.max(0.0);
                let upright = shape.text.vertical_padding.max(0.0);
                let room = diagrand_model::Rect::new(
                    area.x + side,
                    area.y + upright,
                    (area.width - 2.0 * side).max(0.0),
                    (area.height - 2.0 * upright).max(0.0),
                );
                let placement = diagrand_engine::properties::find("text.placement")
                    .and_then(|property| property.read(graphic));
                let down = match placement.as_deref() {
                    Some("top") => 0.0,
                    Some("bottom") => 1.0,
                    _ => 0.5,
                };
                // A shape grows to hold more words than it has room for;
                // not a label, which is placed by its line, nor words that
                // stand alone, which fit themselves, nor a turned shape.
                grows = (shape.label_of.is_none()
                    && shape.text_fit != diagrand_model::TextFit::ResizeBoth
                    && graphic.rotation == 0.0
                    && shape.bounds.height > 0.0
                    && area.height > 0.0)
                    .then_some(Grows {
                        bounds: shape.bounds,
                        area,
                        padding: upright,
                    });
                (room, shape.wraps, down)
            }
            (Written::Over(_), None) => return,
        };
        // New words grow from their left: the box made for them is as wide
        // as they are, so however they are aligned in it, they begin at its
        // left.
        let across = match (target, set.align) {
            (Written::At(_), _) => 0.0,
            (Written::OnLine { .. }, _) => 0.5,
            (_, TextAlign::Center) => 0.5,
            (_, TextAlign::Right) => 1.0,
            _ => 0.0,
        };
        // The words as the document has them, styles and all, set as the
        // canvas sets them; new words begin empty, in the text tool's
        // style.
        let read = |graphic: &diagrand_model::Graphic| {
            graphic
                .as_shape()
                .and_then(|shape| shape.text.rtf.as_deref())
                .map(|rtf| diagrand_text::rtf::read_attributed(rtf).attributed)
                .unwrap_or_default()
        };
        let options = |graphic: &diagrand_model::Graphic| {
            graphic
                .as_shape()
                .map(|shape| diagrand_text::shape::setting(graphic, shape, &shape.bounds).options)
        };
        let (rich, options, typing_style) = match target {
            Written::Over(_) => {
                let graphic = graphic.expect("found above");
                (read(graphic), options(graphic), None)
            }
            Written::At(_) | Written::OnLine { .. } => {
                let template = self.new_words.as_deref();
                let style = template
                    .map(read)
                    .and_then(|rich| rich.runs.first().map(|run| run.attributes.clone()));
                (
                    diagrand_text::attributed::AttributedText::default(),
                    template.and_then(options),
                    style,
                )
            }
        };
        // Words not yet there begin in the style of the shape, or of the
        // text tool: its alignment, which an empty text could not say, and
        // its font, size and color for the first character typed. Left with
        // nothing stated, a paragraph would be set at the left, and new
        // words in a shape that centres them would go there.
        let (rich, typing_style) = if rich.text.is_empty() {
            let source = match target {
                Written::Over(_) => graphic,
                _ => self.new_words.as_deref(),
            };
            let (character, alignment) = style_of_words(source);
            let empty = diagrand_text::attributed::AttributedText::uniform(
                "",
                character.clone(),
                diagrand_text::attributed::ParagraphAttributes {
                    alignment,
                    ..Default::default()
                },
            );
            (empty, typing_style.or(Some(character)))
        } else {
            (rich, typing_style)
        };
        let mut options = options.unwrap_or_default();
        options.max_width = wraps.then_some(room.width);
        self.typing = Some(Typing {
            target,
            was: rich.clone(),
            text: rich.clone(),
            room,
            wraps,
            across,
            down,
            zoom: self.zoom,
            measured: None,
            grows,
            grown: None,
            away: false,
        });
        let (zoom, caret) = (self.zoom, set.color);
        ctx.mutate_child_later(&mut self.editor, move |mut editor| {
            RichEditor::begin(&mut editor, rich, options, zoom, caret, typing_style);
        });
        ctx.set_stashed(&mut self.editor, false);
        ctx.set_focus(self.editor.id());
        ctx.request_layout();
        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Typing(true)));
        if let Written::Over(graphic) = target {
            // The words show in the editor, and are not to show under it
            // as well: the picture is drawn without them meanwhile.
            ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Trying(Some(
                Gesture::SetText {
                    graphic,
                    text: String::new(),
                    grown: None,
                },
            ))));
        }
    }

    /// Ends typing, if words are being typed, and says what to report:
    /// what the words are now, if they are not what they were.
    fn end_typing(&mut self) -> Vec<Report> {
        let Some(typing) = self.typing.take() else {
            return Vec::new();
        };
        let came_to = match typing.target {
            Written::Over(graphic) if typing.text != typing.was => {
                Some(Report::Done(Gesture::SetRich {
                    graphic,
                    text: typing.text,
                    grown: typing.grown,
                }))
            }
            // Nothing was changed: the picture shows the words again.
            Written::Over(_) => Some(Report::Trying(None)),
            // The box is as big as the words were when last set, with the
            // room kept clear round them.
            Written::At(at) if !typing.text.text.trim().is_empty() => {
                let padding = diagrand_model::Shape::default().text;
                let size = typing.measured.map(|(width, height)| {
                    (
                        (width + 2.0 * padding.side_padding).ceil(),
                        (height + 2.0 * padding.vertical_padding).ceil(),
                    )
                });
                Some(Report::Done(Gesture::AddText {
                    at,
                    text: typing.text,
                    size,
                }))
            }
            Written::OnLine { line, position, .. } if !typing.text.text.trim().is_empty() => {
                let padding = diagrand_model::Shape::default().text;
                let size = typing.measured.map(|(width, height)| {
                    (
                        (width + 2.0 * padding.side_padding).ceil(),
                        (height + 2.0 * padding.vertical_padding).ceil(),
                    )
                });
                Some(Report::Done(Gesture::AddLabel {
                    line,
                    position,
                    text: typing.text,
                    size,
                }))
            }
            Written::At(_) | Written::OnLine { .. } => None,
        };
        came_to.into_iter().chain([Report::Typing(false)]).collect()
    }

    /// Whether words are being typed.
    #[cfg(test)]
    fn is_typing(&self) -> bool {
        self.typing.is_some()
    }
}

impl Widget for DiagramWidget {
    type Action = CanvasAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            // The editor is put away until there are words to type.
            Update::WidgetAdded => ctx.set_stashed(&mut self.editor, true),
            // The keys have gone elsewhere: to a button, to another part
            // of the window. What was typed is kept.
            // The keys going elsewhere, to a menu or to the inspector, do
            // not end the typing: what is chosen there is done to the words
            // still being typed, which are selected as they were, and the
            // keys come back to them. Escape, Tab, a press on the canvas
            // outside them or a change of tool ends it.
            Update::ChildFocusChanged(false) => {
                if let Some(typing) = &mut self.typing {
                    typing.away = true;
                }
            }
            // Back with the words, the keys are theirs again.
            Update::ChildFocusChanged(true) => {
                if let Some(typing) = &mut self.typing
                    && std::mem::take(&mut typing.away)
                {
                    ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Typing(true)));
                }
            }
            _ => {}
        }
    }

    fn on_action(
        &mut self,
        ctx: &mut ActionCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        action: &ErasedAction,
        source: WidgetId,
    ) {
        if source != self.editor.id() {
            return;
        }
        // What the editor says is this widget's business and nobody
        // else's.
        ctx.set_handled();
        match action.downcast_ref::<EditorAction>() {
            Some(EditorAction::Changed(text, measured)) => {
                if let Some(typing) = &mut self.typing {
                    typing.text = text.clone();
                    typing.measured = Some(*measured);
                    // A shape too small for its words grows to hold them,
                    // as they are typed: the room for them with it, and
                    // the picture shows it taller.
                    if let (Some(grows), Written::Over(graphic)) = (typing.grows, typing.target) {
                        let now = grows.for_words(measured.1);
                        let grown = now.map(|(bounds, _)| bounds);
                        if grown != typing.grown {
                            typing.grown = grown;
                            let area = now.map_or(grows.area, |(_, area)| area);
                            let side = typing.room.x - area.x;
                            typing.room = diagrand_model::Rect::new(
                                area.x + side,
                                area.y + grows.padding,
                                typing.room.width,
                                (area.height - 2.0 * grows.padding).max(0.0),
                            );
                            ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Trying(
                                Some(Gesture::SetText {
                                    graphic,
                                    text: String::new(),
                                    grown,
                                }),
                            )));
                        }
                    }
                }
                // Changed from the inspector or a menu, the words have the
                // keys back, to go on typing.
                ctx.set_focus(self.editor.id());
                // More words, or fewer, sit elsewhere in their room.
                ctx.request_layout();
            }
            // Escape ends the typing, and keeps what was typed.
            Some(EditorAction::Selected(selection, style)) => {
                if let Some(typing) = &self.typing {
                    let on = match typing.target {
                        Written::Over(graphic) => Some(graphic),
                        _ => None,
                    };
                    ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Words {
                        on,
                        text: typing.text.clone(),
                        selection: selection.clone(),
                        typing: style.clone().map(Box::new),
                    }));
                }
            }
            Some(EditorAction::Cancelled) => {
                put_away!(self, ctx);
                ctx.request_focus();
                ctx.request_layout();
            }
            _ => {}
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        // What the pointer does in the editor is the editor's affair: it
        // puts the caret, drags across words to select them, and selects
        // a word at a double click. The toolkit passes each such event on
        // to this widget afterwards, as the editor's parent, and it must
        // not be taken for a press on the canvas, which ends the typing.
        if ctx.target() != ctx.widget_id() {
            return;
        }
        if self.typing.is_some() {
            // The editor lies where the picture is, which this may move.
            ctx.request_layout();
        }
        match event {
            // The second button, or a press with Control held for whoever
            // has one button (the owner's wish, 3 December 2026, on a Mac
            // and elsewhere): what is under the pointer is chosen as a
            // click chooses it (what is chosen already stays so), and a
            // menu of what can be done to it is asked for. Nothing is
            // dragged or drawn.
            PointerEvent::Down(PointerButtonEvent { state, button, .. })
                if *button == Some(PointerButton::Secondary) || state.modifiers.ctrl() =>
            {
                put_away!(self, ctx);
                ctx.request_focus();
                let at = ctx.local_position(state.position);
                if let Some(canvas) = self.canvas.clone() {
                    let point = self.view().inverse() * at;
                    let down = self.tool.down(&canvas, point, REACH / self.zoom, false, 1);
                    self.tool.cancel();
                    if let Down::Held {
                        selected: Some(selected),
                    } = down
                    {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Done(
                            Gesture::Select(selected),
                        )));
                    }
                }
                ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Context(
                    ctx.to_window(at),
                )));
                ctx.request_paint_only();
                ctx.set_handled();
            }
            PointerEvent::Down(PointerButtonEvent { state, button, .. }) => {
                // A press outside the editor ends the typing, and is then
                // whatever it would have been.
                put_away!(self, ctx);
                ctx.capture_pointer();
                ctx.request_focus();
                let at = ctx.local_position(state.position);
                // In a ruler, a new guide is dragged out of it; on a guide
                // where nothing else is, that guide is taken up.
                if *button != Some(PointerButton::Auxiliary)
                    && !self.space
                    && let Some(guide) = self.guide_at(at)
                {
                    self.guide = Some(guide);
                    ctx.request_paint_only();
                    ctx.set_handled();
                    return;
                }
                // The press is the tool's: on a graphic to choose it and
                // drag it, on nothing to drag out a box that chooses. With
                // the space bar held, or by the middle button, or where
                // there is nothing to choose, a drag moves the picture.
                let hand = self.space || *button == Some(PointerButton::Auxiliary);
                let canvas = self.canvas.clone().filter(|_| !hand);
                let held = canvas.is_some_and(|canvas| {
                    let point = self.view().inverse() * at;
                    let reach = REACH / self.zoom;
                    // Shift adds to what is selected, and so on a Mac does
                    // Command. (Control, which elsewhere runs commands, is
                    // the context menu's, above.)
                    let command = cfg!(target_os = "macos") && state.modifiers.meta();
                    let extend = state.modifiers.shift() || command;
                    let down = self.tool.down(&canvas, point, reach, extend, state.count);
                    // Option (Alt) held as it goes down counts as well as
                    // while it is dragged: the Magnet tool takes a magnet
                    // away by such a click.
                    self.tool.copying(state.modifiers.alt());
                    let (selected, asked, written) = match down {
                        Down::Held { selected } => (selected, None, None),
                        Down::Asked { gesture, selected } => (selected, Some(gesture), None),
                        Down::Edit { graphic, selected } => {
                            (selected, None, Some(Written::Over(graphic)))
                        }
                        Down::Write { at } => (None, None, Some(Written::At(at))),
                        Down::Label { line, position, at } => {
                            (None, None, Some(Written::OnLine { line, position, at }))
                        }
                    };
                    if let Some(selected) = selected {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Done(
                            Gesture::Select(selected),
                        )));
                    }
                    // An equation's words are edited in their panel.
                    let equation = match written {
                        Some(Written::Over(graphic)) => canvas
                            .find(graphic)
                            .filter(|found| found.as_shape().is_some_and(|shape| shape.equation))
                            .and_then(diagrand_model::Graphic::bounds),
                        _ => None,
                    };
                    match (written, equation) {
                        (Some(Written::Over(graphic)), Some(bounds)) => {
                            let on_widget = self.view().transform_rect_bbox(Rect::from(bounds));
                            let place = Rect::from_points(
                                ctx.to_window(on_widget.origin()),
                                ctx.to_window(Point::new(on_widget.x1, on_widget.y1)),
                            );
                            ctx.submit_action::<CanvasAction>(CanvasAction::Press(
                                Report::Equation { graphic, place },
                            ));
                        }
                        (Some(written), _) => self.begin_typing(ctx, written, &canvas),
                        (None, _) => {}
                    }
                    // A line drawn a point at a time that this press ended
                    // or gave up: what was shown of it goes, either for
                    // the line made (below) or for nothing.
                    // (Not what is in hand to place, which is shown
                    // until it is put down.)
                    if !self.tool.is_pressed()
                        && self.tool.mode() != Mode::Place
                        && self.trying.take().is_some()
                        && asked.is_none()
                    {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Trying(
                            None,
                        )));
                    }
                    if let Some(gesture) = asked {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Done(
                            gesture,
                        )));
                    }
                    true
                });
                self.drag = (!held).then_some((at, self.origin));
                ctx.request_paint_only();
                ctx.set_handled();
            }
            // With something in hand to place, a piece of a stencil, it
            // is shown where the pointer is, whether or not a button is
            // held: a press that began on the piece in its panel is not
            // this widget's, and its moves come here all the same, since
            // nothing there holds the pointer.
            PointerEvent::Move(PointerUpdate { current, .. })
                if self.tool.mode() == Mode::Place && self.guide.is_none() =>
            {
                let now = ctx.local_position(current.position);
                self.show_placing(ctx, Some(now));
            }
            // And put down where the pointer is let go: after a press
            // here, or after one that began on the piece and was dragged
            // here.
            PointerEvent::Up(PointerButtonEvent { state, .. })
                if self.tool.mode() == Mode::Place && self.guide.is_none() =>
            {
                self.drag = None;
                let now = ctx.local_position(state.position);
                let was_trying = self.trying.take().is_some();
                match self.placing_at(now) {
                    Some(gesture) => {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Done(
                            gesture,
                        )));
                    }
                    None if was_trying => {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Trying(
                            None,
                        )));
                    }
                    None => {}
                }
                // Put down, it is lined up with nothing any more.
                self.tool.place_nowhere();
                ctx.request_render();
            }
            // While a line is drawn a point at a time, the pointer is
            // followed with no button held.
            PointerEvent::Move(PointerUpdate { current, .. })
                if ctx.is_active() || self.tool.is_clicking() =>
            {
                let now = ctx.local_position(current.position);
                let on_canvas = self.view().inverse() * now;
                let grid = self
                    .canvas
                    .as_ref()
                    .filter(|canvas| canvas.grid.snaps)
                    .and_then(|canvas| canvas.grid.spacing)
                    .filter(|spacing| *spacing > 0.0);
                let ruler = if self.rulers.is_some() { RULER } else { 0.0 };
                let size = self.size;
                if let Some(guide) = &mut self.guide {
                    let along = if guide.upright {
                        on_canvas.x
                    } else {
                        on_canvas.y
                    };
                    // On whole points, or on the grid where things snap.
                    guide.at = match grid {
                        Some(spacing) => (along / spacing).round() * spacing,
                        None => along.round(),
                    };
                    guide.over_ruler = now.x < ruler
                        || now.y < ruler
                        || now.x < 0.0
                        || now.y < 0.0
                        || now.x > size.width
                        || now.y > size.height;
                    ctx.request_paint_only();
                    return;
                }
                if self.tool.is_pressed() {
                    // Shift keeps a drag straight, or a resizing in
                    // proportion.
                    let constrain = current.modifiers.shift();
                    // Option on a Mac, Alt elsewhere, copies what is
                    // dragged.
                    self.tool.copying(current.modifiers.alt());
                    self.tool.drag(self.view().inverse() * now, constrain);
                    // A box being dragged out chooses as it goes, and an
                    // end of a line finds what it is over.
                    let banded = self
                        .canvas
                        .as_ref()
                        .and_then(|canvas| self.tool.follow(canvas));
                    if let Some(selected) = banded {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Done(
                            Gesture::Select(selected),
                        )));
                    }
                    let trying = self.tool.trying();
                    if trying != self.trying {
                        self.trying = trying.clone();
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Trying(
                            trying,
                        )));
                    }
                    ctx.request_paint_only();
                } else if let Some((start, origin)) = self.drag {
                    self.origin = origin - (now - start) / self.zoom;
                    ctx.request_paint_only();
                }
            }
            // With the line tool in hand and no line begun, what the
            // pointer is over that a line could be drawn from is marked
            // (the owner's design, 5 December 2026).
            PointerEvent::Move(PointerUpdate { current, .. }) if self.tool.mode() == Mode::Line => {
                let now = ctx.local_position(current.position);
                let ruler = if self.rulers.is_some() { RULER } else { 0.0 };
                let at = (now.x >= ruler && now.y >= ruler).then(|| self.view().inverse() * now);
                let reach = REACH / self.zoom;
                let changed = self
                    .canvas
                    .as_ref()
                    .is_some_and(|canvas| self.tool.hover(canvas, at, reach));
                if changed {
                    ctx.request_paint_only();
                }
            }
            // What is in hand to place is shown no longer once the pointer
            // has left.
            PointerEvent::Leave(..) if self.tool.mode() == Mode::Place => {
                self.show_placing(ctx, None);
            }
            PointerEvent::Leave(..) => {
                let changed = self
                    .canvas
                    .as_ref()
                    .is_some_and(|canvas| self.tool.hover(canvas, None, 0.0));
                if changed {
                    ctx.request_paint_only();
                }
            }
            PointerEvent::Up(..) if self.guide.is_some() => {
                if let (Some(guide), Some(canvas)) = (self.guide.take(), &self.canvas) {
                    // Let go over a ruler, or out of the window, it is
                    // taken away; anywhere else, it is put there.
                    let mut vertical = canvas.vertical_guides.clone();
                    let mut horizontal = canvas.horizontal_guides.clone();
                    let list = if guide.upright {
                        &mut vertical
                    } else {
                        &mut horizontal
                    };
                    match (guide.index, guide.over_ruler) {
                        (Some(index), true) => {
                            list.remove(index);
                        }
                        (Some(index), false) => list[index] = guide.at,
                        (None, false) => list.push(guide.at),
                        (None, true) => {}
                    }
                    if vertical != canvas.vertical_guides || horizontal != canvas.horizontal_guides
                    {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Done(
                            Gesture::Guides {
                                vertical,
                                horizontal,
                            },
                        )));
                    }
                }
                ctx.request_paint_only();
            }
            PointerEvent::Up(..) => {
                self.drag = None;
                let was_trying = self.trying.take().is_some();
                match self.tool.up() {
                    Some(gesture) => {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Done(
                            gesture,
                        )));
                    }
                    // Dragged back to where it began: nothing after all.
                    None if was_trying => {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Trying(
                            None,
                        )));
                    }
                    None => {}
                }
                ctx.request_paint_only();
            }
            PointerEvent::Cancel(..) => {
                self.drag = None;
                self.guide = None;
                self.tool.cancel();
                if self.trying.take().is_some() {
                    ctx.submit_action::<CanvasAction>(CanvasAction::Press(Report::Trying(None)));
                }
                ctx.request_paint_only();
            }
            PointerEvent::Scroll(PointerScrollEvent { delta, state, .. }) => {
                let moved = match *delta {
                    ScrollDelta::PixelDelta(pixels) => Vec2::new(pixels.x, pixels.y),
                    ScrollDelta::LineDelta(x, y) => Vec2::new(f64::from(x), f64::from(y)) * LINE,
                    ScrollDelta::PageDelta(x, y) => Vec2::new(
                        f64::from(x) * self.size.width,
                        f64::from(y) * self.size.height,
                    ),
                };
                if state.modifiers.ctrl() || state.modifiers.meta() {
                    // With the key held, the wheel magnifies about the pointer.
                    let anchor = ctx.local_position(state.position);
                    if self.zoom_about((moved.y / 240.0).exp(), anchor) {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Zoom(self.zoom));
                    }
                } else {
                    self.origin -= moved / self.zoom;
                }
                ctx.request_paint_only();
                ctx.set_handled();
            }
            PointerEvent::Gesture(gesture) => {
                if let PointerGesture::Pinch(amount) = gesture.gesture {
                    let anchor = ctx.local_position(gesture.state.position);
                    if self.zoom_about(1.0 + f64::from(amount), anchor) {
                        ctx.submit_action::<CanvasAction>(CanvasAction::Zoom(self.zoom));
                    }
                    ctx.request_paint_only();
                    ctx.set_handled();
                }
            }
            _ => {}
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        // The space bar, held, makes a drag move the picture. The key is
        // left for whatever else may want it.
        match event {
            // Escape ends a line drawn a point at a time at the last point
            // clicked.
            TextEvent::Keyboard(key)
                if key.key == Key::Named(xilem::masonry::core::keyboard::NamedKey::Escape)
                    && key.state.is_down()
                    && self.tool.is_clicking() =>
            {
                self.trying = None;
                let report = match self.tool.finish() {
                    Some(line) => Report::Done(line),
                    None => Report::Trying(None),
                };
                ctx.submit_action::<CanvasAction>(CanvasAction::Press(report));
                ctx.request_paint_only();
                ctx.set_handled();
            }
            TextEvent::Keyboard(key) if key.key == Key::Character(" ".into()) => {
                self.space = key.state.is_down();
            }
            // A key let go while another window was in front is not heard.
            TextEvent::WindowFocusChange(false) => self.space = false,
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.editor);
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        _axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        // The canvas takes whatever room it is given.
        match len_req {
            LenReq::FitContent(space) => space,
            _ => Length::const_px(200.0),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        if self.size != size {
            self.size = size;
            let settling = self
                .refit_until
                .is_some_and(|until| std::time::Instant::now() < until);
            if self.to_fit || settling {
                self.fit();
                ctx.submit_action::<CanvasAction>(CanvasAction::Zoom(self.zoom));
            }
        }
        // The editor's type was set for one magnification. At another,
        // the typing is over.
        if self
            .typing
            .as_ref()
            .is_some_and(|typing| typing.zoom != self.zoom)
        {
            put_away!(self, ctx);
        }
        let view = self.view();
        if let Some(typing) = &mut self.typing {
            // The editor is as wide as the words' room, or for words that
            // run on as wide as they are, and as tall as they need.
            let room = view.transform_rect_bbox(Rect::from(typing.room));
            let wide = if typing.wraps {
                LenDef::Fixed(Length::const_px(room.width().max(EDITOR_WIDTHS.1)))
            } else {
                LenDef::MaxContent
            };
            let auto = SizeDef::new(wide, LenDef::MaxContent);
            let mut needs = ctx.compute_size(&mut self.editor, auto, size.into());
            // New words are given no more width than they take, so that
            // they are set in the editor as they will be in their box; only
            // room for the caret is added.
            let least = match typing.target {
                Written::At(_) | Written::OnLine { .. } => 2.0,
                Written::Over(_) => EDITOR_WIDTHS.1,
            };
            if !typing.wraps {
                needs.width = needs.width.max(least);
            }
            ctx.run_layout(&mut self.editor, needs);
            // Set in the room as the words are: to one side or in the
            // middle, at the top, the middle or the bottom.
            let corner = Point::new(
                room.x0 + (room.width() - needs.width) * typing.across,
                room.y0 + (room.height() - needs.height) * typing.down,
            );
            ctx.place_child(&mut self.editor, corner);
        }
        ctx.set_clip_path(size.to_rect());
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        // The desk the canvas lies on.
        painter.fill_rect(self.size.to_rect(), colors::DESK);
        let view = self.view();
        // The part of the canvas the widget shows.
        let showing = kurbo::Rect::from_origin_size(self.origin, self.size / self.zoom);
        self.drawn = replay(
            painter,
            &self.list,
            &self.extents,
            view,
            showing,
            &mut self.images,
        );
        // Over the picture: each thing selected drawn over itself in blue,
        // its outline or its path (a label, its box), and small blue
        // squares to drag by: eight handles round what can be resized,
        // with no box between them, and the points of the one line (the
        // owner's rule, 3 December 2026). These are drawn in pixels, so
        // that they are as thin and as small at any magnification.
        if let Some(canvas) = &self.canvas {
            let accent = colors::ACCENT;
            let overlay = self.tool.overlay(canvas);
            // What is selected is marked at half strength, so that it
            // does not hide what it marks (the owner's rule, 3 December
            // 2026).
            let highlight = accent.with_alpha(0.5);
            for place in &overlay.boxes {
                let on_screen = view.transform_rect_bbox(Rect::from(*place));
                painter
                    .stroke(on_screen, &Stroke::new(1.5), highlight)
                    .draw();
            }
            for line in overlay.lines.iter().chain(&overlay.outlines) {
                painter
                    .stroke(view * line.clone(), &Stroke::new(LINE_GLOW), highlight)
                    .draw();
            }
            let turn = overlay.handles_turn;
            let handles = overlay
                .handles
                .iter()
                .flat_map(|place| Handle::ALL.map(|handle| turn * handle.place(place)));
            for at in handles.chain(overlay.points.iter().copied()) {
                // Small squares, a blue edge and nothing inside.
                let square = Rect::from_center_size(view * at, (HANDLE, HANDLE));
                painter.stroke(square, &Stroke::new(0.75), accent).draw();
            }
            // The points of a line that are chosen, filled.
            for at in &overlay.chosen {
                let square = Rect::from_center_size(view * *at, (HANDLE, HANDLE));
                painter.fill(square, accent).draw();
            }
            // What a shape being moved, resized or put down has been lined
            // up with, in a blue a little lighter than the selection's
            // with what is under it showing through, and of two kinds
            // told apart (the owner, 5
            // December 2026: "It is hard to tell alignment lines from gap
            // lines"). **Dashed**, through the edges or the middles that
            // now meet. **Solid**, along a gap or a size that is now the
            // same as another: it stops a couple of pixels short of the
            // shapes and has a short stroke across each end.
            let faint = colors::SMART_GUIDE.with_alpha(GUIDE_STRENGTH);
            let dashed = Stroke::new(GUIDE_WIDTH).with_dashes(0.0, GUIDE_DASHES);
            let solid = Stroke::new(GUIDE_WIDTH);
            for guide in &overlay.guides {
                painter.stroke(view * *guide, &dashed, faint).draw();
            }
            for measure in &overlay.measures {
                for stroke in measure_strokes(view * *measure).into_iter().flatten() {
                    painter.stroke(stroke, &solid, faint).draw();
                }
            }
            // What an end of a line being dragged would be attached to,
            // and with the line tool in hand what a line would be drawn
            // from: its outline, in the magnets' color (the owner's
            // design, 5 December 2026; its box in blue before).
            let marked = colors::MAGNET.with_alpha(0.7);
            for outline in &overlay.target_outlines {
                painter
                    .stroke(view * outline.clone(), &Stroke::new(TARGET_GLOW), marked)
                    .draw();
            }
            if let (Some(target), true) = (&overlay.target, overlay.target_outlines.is_empty()) {
                let on_screen = view.transform_rect_bbox(Rect::from(*target));
                painter
                    .stroke(on_screen, &Stroke::new(TARGET_GLOW), marked)
                    .draw();
            }
            // Magnets, where lines attach: every one on the canvas when
            // they are shown, and those of what an end being dragged is
            // near; the one it would be put on, filled.
            let mut shown = overlay.magnets.clone();
            if self.magnets {
                shown.extend(crate::tool::magnets_on(canvas));
            }
            for at in &shown {
                let circle = kurbo::Circle::new(view * *at, MAGNET_RADIUS);
                painter.fill(circle, colors::MAGNET.with_alpha(0.25)).draw();
                painter
                    .stroke(circle, &Stroke::new(1.0), colors::MAGNET)
                    .draw();
            }
            if let Some(at) = overlay.magnet {
                let circle = kurbo::Circle::new(view * at, MAGNET_RADIUS);
                painter.fill(circle, colors::MAGNET).draw();
            }
            // The box being dragged out to choose by.
            if let Some(band) = &overlay.band {
                let on_screen = view.transform_rect_bbox(Rect::from(*band));
                painter.fill_rect(on_screen, accent.with_alpha(0.12));
                painter.stroke(on_screen, &Stroke::new(1.0), accent).draw();
            }
        }
        self.paint_guides(painter, view);
        if let Some(scale) = self.rulers {
            self.paint_rulers(ctx, painter, scale);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Canvas
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_description("The diagram");
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.editor.id()])
    }
}

/// How large a magnet is drawn, in pixels from its middle.
const MAGNET_RADIUS: f64 = 4.0;

/// A view of a picture. `command` is carried out when its number changes,
/// and `on_zoom` hears of every change of magnification.
pub fn diagram<State, Action, F>(
    list: Arc<DisplayList>,
    command: (u64, ViewCommand),
    on_zoom: F,
) -> Diagram<State, Action, F>
where
    F: Fn(&mut State, f64) -> Action + Send + Sync + 'static,
{
    Diagram {
        list,
        command,
        rulers: None,
        magnets: false,
        points: Vec::new(),
        page: 0,
        editing: None,
        mode: Mode::Select,
        new_words: None,
        placing_size: None,
        smart_guides: true,
        refit_until: None,
        on_gesture: None,
        on_zoom,
        phantom: PhantomData,
    }
}

/// What hears of a press that came to something.
type OnGesture<State, Action> = Box<dyn Fn(&mut State, Report) -> Action + Send + Sync>;

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Diagram<State, Action, F> {
    list: Arc<DisplayList>,
    command: (u64, ViewCommand),
    rulers: Option<RulerScale>,
    magnets: bool,
    /// The points chosen of the line selected.
    points: Vec<usize>,
    /// Which picture this is of several: a picture of another page is
    /// fitted to the widget, and another picture of the same one is not.
    page: usize,
    /// The tool in hand.
    mode: Mode,
    /// How new words are set.
    new_words: Option<Arc<diagrand_model::Graphic>>,
    /// How large what is in hand to be placed is.
    placing_size: Option<(f64, f64)>,
    smart_guides: bool,
    /// Until when the picture is fitted to every size the widget comes to.
    refit_until: Option<std::time::Instant>,
    /// The canvas the picture is of and what is selected on it, if what is
    /// on it may be chosen and moved.
    editing: Option<(Arc<Canvas>, Vec<i64>)>,
    on_gesture: Option<OnGesture<State, Action>>,
    on_zoom: F,
    phantom: PhantomData<fn() -> State>,
}

impl<State, Action, F> Diagram<State, Action, F> {
    /// Shows rulers along the top and the left, measuring in a unit.
    pub fn rulers(mut self, rulers: Option<RulerScale>) -> Self {
        self.rulers = rulers;
        self
    }

    /// Says which points of the line selected are chosen.
    pub fn points(mut self, points: Vec<usize>) -> Self {
        self.points = points;
        self
    }

    /// Shows every magnet on the canvas.
    pub fn magnets(mut self, shown: bool) -> Self {
        self.magnets = shown;
        self
    }

    /// Has the picture fitted to every size the widget comes to, until a
    /// time.
    pub fn refit_until(mut self, until: Option<std::time::Instant>) -> Self {
        self.refit_until = until;
        self
    }

    /// Says which tool is in hand.
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Says how new words typed where there is nothing are set: as a
    /// graphic's are.
    pub fn new_words(mut self, like: Option<Arc<diagrand_model::Graphic>>) -> Self {
        self.new_words = like;
        self
    }

    /// Says how large what is in hand to be placed is, with
    /// [`Mode::Place`]: a piece of a stencil.
    pub fn placing_size(mut self, size: Option<(f64, f64)>) -> Self {
        self.placing_size = size;
        self
    }

    /// Says whether what is moved, resized or put down is lined up with
    /// what is round it: View ▸ Smart Guides.
    pub fn smart_guides(mut self, on: bool) -> Self {
        self.smart_guides = on;
        self
    }

    /// Says which of several pictures this is.
    pub fn page(mut self, page: usize) -> Self {
        self.page = page;
        self
    }

    /// Lets what is on the canvas be chosen, dragged and resized.
    /// `selection` is what is selected now, and `on_gesture` hears what
    /// each press came to: another selection, a move, a resize.
    pub fn editing(
        mut self,
        canvas: Arc<Canvas>,
        selection: Vec<i64>,
        on_gesture: impl Fn(&mut State, Report) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.editing = Some((canvas, selection));
        self.on_gesture = Some(Box::new(on_gesture));
        self
    }
}

impl<State, Action, F> ViewMarker for Diagram<State, Action, F> {}

impl<State, Action, F> View<State, Action, ViewCtx> for Diagram<State, Action, F>
where
    State: 'static,
    Action: 'static,
    F: Fn(&mut State, f64) -> Action + Send + Sync + 'static,
{
    type Element = Pod<DiagramWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        (
            ctx.with_action_widget(|ctx| {
                let mut widget = DiagramWidget::new(self.list.clone())
                    .with_rulers(self.rulers)
                    .with_mode(self.mode)
                    .with_refit_until(self.refit_until);
                if let Some((canvas, selection)) = &self.editing {
                    widget = widget.with_editing(canvas.clone(), selection.clone());
                }
                widget.new_words = self.new_words.clone();
                widget.tool.set_placing_size(self.placing_size);
                widget.tool.set_smart_guides(self.smart_guides);
                widget.magnets = self.magnets;
                widget.tool.set_points(self.points.clone());
                ctx.create_pod(widget)
            }),
            (),
        )
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        if prev.rulers != self.rulers {
            DiagramWidget::set_rulers(&mut element, self.rulers);
        }
        if prev.magnets != self.magnets {
            DiagramWidget::set_magnets(&mut element, self.magnets);
        }
        if prev.points != self.points {
            DiagramWidget::set_points(&mut element, self.points.clone());
        }
        if prev.mode != self.mode {
            DiagramWidget::set_mode(&mut element, self.mode);
        }
        if prev.placing_size != self.placing_size {
            DiagramWidget::set_placing_size(&mut element, self.placing_size);
        }
        if prev.smart_guides != self.smart_guides {
            DiagramWidget::set_smart_guides(&mut element, self.smart_guides);
        }
        let same = |a: &Option<Arc<_>>, b: &Option<Arc<_>>| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same(&prev.new_words, &self.new_words) {
            DiagramWidget::set_new_words(&mut element, self.new_words.clone());
        }
        if prev.refit_until != self.refit_until {
            DiagramWidget::set_refit_until(&mut element, self.refit_until);
        }
        if !Arc::ptr_eq(&prev.list, &self.list) {
            DiagramWidget::set_picture(&mut element, self.list.clone(), prev.page != self.page);
        }
        let same = match (&prev.editing, &self.editing) {
            (None, None) => true,
            (Some((was, chosen)), Some((is, choose))) => Arc::ptr_eq(was, is) && chosen == choose,
            _ => false,
        };
        if !same {
            let (canvas, selection) = match &self.editing {
                Some((canvas, selection)) => (Some(canvas.clone()), selection.clone()),
                None => (None, Vec::new()),
            };
            DiagramWidget::set_editing(&mut element, canvas, selection);
        }
        if prev.command.0 != self.command.0 {
            DiagramWidget::apply(&mut element, self.command.1);
        }
    }

    fn teardown(&self, (): &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}

    fn message(
        &self,
        (): &mut Self::ViewState,
        message: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_message::<CanvasAction>().map(|action| *action) {
            // Actions, so that the application is asked again what it
            // shows: what a press changed is seen at once.
            Some(CanvasAction::Zoom(zoom)) => MessageResult::Action((self.on_zoom)(state, zoom)),
            Some(CanvasAction::Press(report)) => match &self.on_gesture {
                Some(on_gesture) => MessageResult::Action(on_gesture(state, report)),
                None => MessageResult::Nop,
            },
            None => MessageResult::Stale,
        }
    }
}

#[cfg(test)]
mod tests {
    use diagrand_corpus::repository_document;
    use diagrand_format::graffle::read_graffle_file;
    use diagrand_model::Document;
    use diagrand_render::{NoText, Options, build};
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::masonry::core::{DefaultProperties, PropertySet};

    use super::*;

    const DESK: [u8; 4] = [0xBF, 0xBF, 0xBF, 0xFF];
    const PAGE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    /// The fill of the circle named `start` in the flow document.
    const START: [u8; 4] = [0xD5, 0xE8, 0xD4, 0xFF];
    /// The middle of that circle, on the canvas.
    const START_AT: Point = Point::new(140.0, 80.0);

    /// The flow document's first canvas, 800 by 600, in a window of the
    /// given size. Text is left out so that no font matters.
    fn harness(width: u32, height: u32) -> TestHarness<DiagramWidget> {
        let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
        let loaded = Document::from_plist(&file.data).unwrap();
        let list = build(
            &loaded.document.canvases[0],
            &Options::default(),
            &mut NoText,
        );
        let widget = DiagramWidget::new(Arc::new(list.with_shadows_as_images(3.0)));
        TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((width, height)),
        )
    }

    /// The same, with what is on the canvas there to be chosen and moved.
    fn editing(width: u32, height: u32) -> TestHarness<DiagramWidget> {
        let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
        let loaded = Document::from_plist(&file.data).unwrap();
        let canvas = loaded.document.canvases[0].clone();
        let list = build(&canvas, &Options::default(), &mut NoText);
        let widget = DiagramWidget::new(Arc::new(list.with_shadows_as_images(3.0)))
            .with_editing(canvas, Vec::new());
        TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((width, height)),
        )
    }

    /// The news of presses so far, leaving out news of the magnification.
    /// What the canvas said, but for what is selected in words being
    /// typed, which [`selections`] gives.
    fn reports(harness: &mut TestHarness<DiagramWidget>) -> Vec<Report> {
        let mut reports = Vec::new();
        while let Some((action, _)) = harness.pop_action::<CanvasAction>() {
            if let CanvasAction::Press(report) = action
                && !matches!(report, Report::Words { .. })
            {
                reports.push(report);
            }
        }
        reports
    }

    /// What was said of what is selected in the words being typed, from
    /// the first to the last, and nothing else.
    fn selections(harness: &mut TestHarness<DiagramWidget>) -> Vec<std::ops::Range<usize>> {
        let mut said = Vec::new();
        while let Some((action, _)) = harness.pop_action::<CanvasAction>() {
            if let CanvasAction::Press(Report::Words { selection, .. }) = action {
                said.push(selection);
            }
        }
        said
    }

    /// What the presses so far came to.
    fn gestures(harness: &mut TestHarness<DiagramWidget>) -> Vec<Gesture> {
        reports(harness)
            .into_iter()
            .filter_map(|report| match report {
                Report::Done(gesture) => Some(gesture),
                Report::Trying(_)
                | Report::Typing(_)
                | Report::Words { .. }
                | Report::Context(_)
                | Report::Equation { .. } => None,
            })
            .collect()
    }

    /// Whether a pixel is the color selections are drawn in.
    fn accented(pixel: [u8; 4]) -> bool {
        // The blue the selection is drawn in, or that blue thinned over
        // the grey of the desk at the edge of a line.
        pixel[2] > 200 && pixel[0] < 170 && pixel[2] > pixel[0] + 40
    }

    #[test]
    fn pointing_at_a_shape_selects_it_and_draws_its_outline_in_blue() {
        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        gestures(&mut harness);
        // The left edge of the circle's box, a quarter of the way down
        // (half way down there is a handle): nothing there until the
        // circle is chosen.
        let edge = view * Point::new(100.0, 60.0);
        let before = harness.render().get_pixel(edge.x as u32, edge.y as u32).0;
        assert!(!accented(before), "{before:?}");

        harness.mouse_move(view * START_AT);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert_eq!(gestures(&mut harness), [Gesture::Select(vec![1])]);
        let picture = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            picture
                .save(std::path::Path::new(&directory).join("canvas-selected.png"))
                .unwrap();
        }
        // No box is drawn round it: its own outline is, at its top.
        let near = |at: Point| {
            (-1..=1).any(|by| accented(picture.get_pixel(at.x as u32, (at.y as i32 + by) as u32).0))
        };
        assert!(!near(edge), "a box was drawn at {edge:?}");
        let top = view * Point::new(140.0, 40.0);
        assert!(near(top), "no outline was drawn at {top:?}");
        // The view has not moved: a press on a shape is not a drag of the
        // picture.
        assert_eq!(view_of(&mut harness).1, view);

        // Pointing at nothing lets it go.
        harness.mouse_move(view * Point::new(600.0, 500.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert_eq!(gestures(&mut harness), [Gesture::Select(vec![])]);
        let after = harness.render().get_pixel(edge.x as u32, edge.y as u32).0;
        assert!(!accented(after), "{after:?}");
    }

    #[test]
    fn dragging_a_shape_asks_for_it_to_be_moved() {
        let mut harness = editing(400, 400);
        let (zoom, view) = view_of(&mut harness);
        // Without the smart guides, which would have it first: at this
        // size a few pixels are as many points as the grid's lines are
        // apart.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_smart_guides(&mut widget, false);
        });
        gestures(&mut harness);
        let grabbed = view * START_AT;
        harness.mouse_move(grabbed);
        harness.mouse_button_press(None);
        // 47 pixels across and 94 down, which at this size is 100 points
        // and 200.
        let by = Vec2::new(100.0, 200.0) * zoom;
        harness.mouse_move(grabbed + by / 2.0);
        harness.mouse_move(grabbed + by);
        harness.mouse_button_release(None);
        // The window hears what the drag would come to as it goes, and
        // then what it came to.
        let moved = |x: f64, y: f64| Gesture::Move {
            graphics: vec![1],
            by: Vec2::new(x, y),
        };
        assert_eq!(
            reports(&mut harness),
            [
                Report::Done(Gesture::Select(vec![1])),
                Report::Trying(Some(moved(50.0, 100.0))),
                Report::Trying(Some(moved(100.0, 200.0))),
                Report::Done(moved(100.0, 200.0)),
            ]
        );
        // Given the canvas as it would be, the box is drawn where the
        // shape would be: the window does this while the drag goes on.
        let moved_canvas = {
            let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
            let loaded = Document::from_plist(&file.data).unwrap();
            let mut session = diagrand_engine::session::Session::new(loaded.document);
            session
                .apply(&diagrand_engine::session::Command::Move {
                    canvas: 0,
                    graphics: vec![1],
                    by: Vec2::new(100.0, 200.0),
                })
                .unwrap();
            session.document().canvases[0].clone()
        };
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_editing(&mut widget, Some(moved_canvas), vec![1]);
        });
        let top = view * Point::new(240.0, 240.0);
        let picture = harness.render();
        let found = (-1..=1).any(|down| {
            accented(
                picture
                    .get_pixel(top.x as u32, (top.y as i32 + down) as u32)
                    .0,
            )
        });
        assert!(found, "no outline was drawn at {top:?}");
        // The picture itself did not move.
        assert_eq!(view_of(&mut harness).1, view);
    }

    #[test]
    fn dragging_from_nothing_draws_a_box_and_chooses_what_it_touches() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent};

        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        gestures(&mut harness);
        // From above and left of the circle #1, at (100,40) 80×80, into
        // the middle of it.
        let (from, to) = (Point::new(70.0, 30.0), Point::new(140.0, 115.0));
        harness.mouse_move(view * from);
        harness.mouse_button_press(None);
        harness.mouse_move(view * Point::new(95.0, 60.0));
        assert_eq!(gestures(&mut harness), [], "it touches nothing yet");
        harness.mouse_move(view * to);
        assert_eq!(gestures(&mut harness), [Gesture::Select(vec![1])]);
        // The box is drawn: its edge shows where no shape is.
        let picture = harness.render();
        let edge = view * Point::new(70.0, 110.0);
        let found = (-1..=1).any(|across| {
            accented(
                picture
                    .get_pixel((edge.x as i32 + across) as u32, edge.y as u32)
                    .0,
            )
        });
        assert!(found, "no box was drawn at {edge:?}");
        harness.mouse_button_release(None);
        assert_eq!(gestures(&mut harness), [], "letting go changes nothing");
        // The picture did not move.
        assert_eq!(view_of(&mut harness).1, view);

        // By the middle button a drag moves the picture instead.
        harness.mouse_move(view * from);
        harness.mouse_button_press(Some(PointerButton::Auxiliary));
        harness.mouse_move(view * from + Vec2::new(30.0, 10.0));
        harness.mouse_button_release(Some(PointerButton::Auxiliary));
        let moved = view_of(&mut harness).1;
        assert_ne!(moved, view);
        // And so it does with the space bar held, even from on a shape.
        let space = |state| {
            TextEvent::Keyboard(KeyboardEvent {
                state,
                key: Key::Character(" ".into()),
                ..KeyboardEvent::default()
            })
        };
        harness.process_text_event(space(KeyState::Down));
        let on_start = moved * START_AT;
        harness.mouse_move(on_start);
        harness.mouse_button_press(None);
        harness.mouse_move(on_start + Vec2::new(-20.0, 5.0));
        harness.mouse_button_release(None);
        harness.process_text_event(space(KeyState::Up));
        assert_ne!(view_of(&mut harness).1, moved);
        assert_eq!(gestures(&mut harness), [], "and chooses nothing");
        // With the bar let go, the press is the tool's again.
        let on_start = view_of(&mut harness).1 * START_AT;
        harness.mouse_move(on_start);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert_eq!(gestures(&mut harness), []);
    }

    /// With the line tool in hand, what the pointer rests over that a
    /// line could be drawn from is drawn over in the magnets' color, and
    /// with any other tool it is not (the owner's design, 5 December
    /// 2026). Once the line appears the mark goes, and what the line
    /// could end on is marked in its turn.
    #[test]
    fn the_line_tool_marks_what_it_is_over_in_the_magnets_color() {
        let mut harness = editing(800, 800);
        let (_, view) = view_of(&mut harness);
        // Whether the picture has the magnets' pink about a point of the
        // canvas: within a few pixels of it, the mark being some of the
        // color over whatever is under it.
        let pink = |harness: &mut TestHarness<DiagramWidget>, at: Point| -> bool {
            let picture = harness.render();
            let at = view * at;
            (-3..=3_i32).any(|across| {
                (-3..=3_i32).any(|down| {
                    let [red, green, blue, _] = picture
                        .get_pixel((at.x as i32 + across) as u32, (at.y as i32 + down) as u32)
                        .0;
                    red > 200 && green < 160 && blue > 110 && blue < 200 && red > blue + 40
                })
            })
        };
        // The top of the circle #1 and of the diamond #2, on their
        // outlines.
        let (start_top, check_top) = (Point::new(140.0, 40.0), Point::new(140.0, 180.0));
        let on_check = Point::new(140.0, 220.0);
        harness.mouse_move(view * START_AT);
        assert!(
            !pink(&mut harness, start_top),
            "the select tool marks nothing"
        );
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_mode(&mut widget, Mode::Line);
        });
        harness.mouse_move(view * (START_AT + Vec2::new(2.0, 2.0)));
        assert!(pink(&mut harness, start_top), "the circle is marked");
        assert!(!pink(&mut harness, check_top));
        // Over #4 in its group, which has four magnets: each a small
        // circle of the same color, the top one at (380,190), which
        // stands out beyond the outline it is on.
        let above_magnet = Point::new(380.0, 190.0 - 3.0 - MAGNET_RADIUS);
        assert!(!pink(&mut harness, above_magnet));
        harness.mouse_move(view * Point::new(380.0, 222.0));
        assert!(pink(&mut harness, above_magnet), "a magnet");
        assert!(!pink(
            &mut harness,
            Point::new(340.0, 190.0 - 3.0 - MAGNET_RADIUS)
        ));
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            let file = std::path::Path::new(&directory).join("line-tool-over-a-shape.png");
            harness.render().save(file).unwrap();
        }
        // Over nothing, nothing is marked.
        harness.mouse_move(view * Point::new(600.0, 500.0));
        assert!(!pink(&mut harness, start_top));
        // Pressed on the circle, the line appears and the mark goes; drawn
        // over the diamond, that is marked.
        harness.mouse_move(view * START_AT);
        assert!(pink(&mut harness, start_top));
        harness.mouse_button_press(None);
        assert!(!pink(&mut harness, start_top), "the line has begun");
        harness.mouse_move(view * on_check);
        assert!(pink(&mut harness, check_top), "what it would end on");
        assert!(!pink(&mut harness, start_top));
        harness.mouse_button_release(None);
    }

    #[test]
    fn a_line_is_clicked_out_a_point_at_a_time() {
        use diagrand_engine::session::EndPlace;
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, NamedKey};
        let mut harness = editing(800, 800);
        let (_, view) = view_of(&mut harness);
        let click = |harness: &mut TestHarness<DiagramWidget>, at: Point| {
            harness.mouse_move(view * at);
            harness.mouse_button_press(None);
            harness.mouse_button_release(None);
        };
        let (a, b, c, d) = (
            Point::new(500.0, 400.0),
            Point::new(600.0, 400.0),
            Point::new(600.0, 500.0),
            Point::new(500.0, 500.0),
        );
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_mode(&mut widget, Mode::Line);
        });
        reports(&mut harness);

        // Clicked where it starts and at two points, and double-clicked
        // where it ends. Between the clicks it follows the pointer.
        click(&mut harness, a);
        assert_eq!(reports(&mut harness), []);
        click(&mut harness, b);
        harness.mouse_move(view * Point::new(640.0, 480.0));
        assert!(matches!(
            reports(&mut harness).last(),
            Some(Report::Trying(Some(Gesture::AddLine { via, .. }))) if via == &[b]
        ));
        click(&mut harness, c);
        click(&mut harness, d);
        double_click(&mut harness, view * d);
        let drawn = Gesture::AddLine {
            tail: EndPlace::Free(a),
            via: vec![b, c],
            head: EndPlace::Free(d),
        };
        assert_eq!(gestures(&mut harness), [drawn]);
        // And it is over: moving the pointer shows nothing.
        harness.mouse_move(view * Point::new(700.0, 700.0));
        assert_eq!(reports(&mut harness), []);

        // Escape ends it at the last point clicked.
        click(&mut harness, a);
        click(&mut harness, b);
        click(&mut harness, c);
        harness.mouse_move(view * Point::new(700.0, 700.0));
        reports(&mut harness);
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        }));
        let drawn = Gesture::AddLine {
            tail: EndPlace::Free(a),
            via: vec![b],
            head: EndPlace::Free(c),
        };
        assert_eq!(reports(&mut harness), [Report::Done(drawn)]);

        // A click on a shape ends it there, attached.
        click(&mut harness, a);
        click(&mut harness, START_AT);
        let drawn = Gesture::AddLine {
            tail: EndPlace::Free(a),
            via: Vec::new(),
            head: EndPlace::On(1),
        };
        assert_eq!(gestures(&mut harness), [drawn]);

        // Escape after the first click alone draws nothing.
        click(&mut harness, a);
        harness.mouse_move(view * b);
        reports(&mut harness);
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        }));
        assert_eq!(reports(&mut harness), [Report::Trying(None)]);

        // Dragged and let go where there is nothing, it is not ended: it
        // has a point there and goes on (the owner's rule, 3 December
        // 2026). Escape ends it at that point.
        harness.mouse_move(view * a);
        harness.mouse_button_press(None);
        harness.mouse_move(view * b);
        harness.mouse_button_release(None);
        assert!(gestures(&mut harness).is_empty(), "it goes on");
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        }));
        let drawn = Gesture::AddLine {
            tail: EndPlace::Free(a),
            via: Vec::new(),
            head: EndPlace::Free(b),
        };
        assert_eq!(gestures(&mut harness), [drawn]);
    }

    #[test]
    fn a_piece_in_hand_follows_the_pointer_and_is_put_down_where_it_is_let_go() {
        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_mode(&mut widget, Mode::Place);
            DiagramWidget::set_placing_size(&mut widget, Some((100.0, 60.0)));
            // Without the smart guides, which have a test of their own.
            DiagramWidget::set_smart_guides(&mut widget, false);
        });
        reports(&mut harness);
        let placed = |x: f64, y: f64| Gesture::Place {
            at: Point::new(x, y),
        };
        // With no button held it is shown under the pointer, its middle
        // there and its corner on the canvas's grid of 10 points.
        harness.mouse_move(view * Point::new(503.0, 398.0));
        assert_eq!(
            reports(&mut harness),
            [Report::Trying(Some(placed(450.0, 370.0)))]
        );
        // A move that leaves it on the same place of the grid says no more.
        harness.mouse_move(view * Point::new(504.0, 399.0));
        assert_eq!(reports(&mut harness), []);
        // Let go here though it was never pressed here, as a press that
        // began on the piece in its panel is: it is put down.
        harness.mouse_button_release(None);
        assert_eq!(reports(&mut harness), [Report::Done(placed(450.0, 370.0))]);

        // Pressed and let go here, the same; and though the press is on
        // the circle #1, nothing is chosen and nothing dragged.
        harness.mouse_move(view * START_AT);
        harness.mouse_button_press(None);
        harness.mouse_move(view * (START_AT + Vec2::new(30.0, 0.0)));
        harness.mouse_button_release(None);
        let (first, second) = (
            placed(START_AT.x - 50.0, START_AT.y - 30.0),
            placed(START_AT.x - 20.0, START_AT.y - 30.0),
        );
        assert_eq!(
            reports(&mut harness),
            [
                Report::Trying(Some(first)),
                Report::Trying(Some(second.clone())),
                Report::Done(second)
            ]
        );
        assert_eq!(view_of(&mut harness).1, view, "the picture did not move");

        // With nothing in hand the tool places nothing.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_placing_size(&mut widget, None);
        });
        harness.mouse_move(view * Point::new(300.0, 300.0));
        harness.mouse_button_release(None);
        assert_eq!(reports(&mut harness), []);
    }

    #[test]
    fn with_a_drawing_tool_in_hand_a_drag_draws() {
        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_mode(&mut widget, Mode::Shape);
        });
        gestures(&mut harness);
        // A box dragged out where there is nothing: the canvas snaps to a
        // grid of 10 points, so its corners are on the grid.
        harness.mouse_move(view * Point::new(502.0, 398.0));
        harness.mouse_button_press(None);
        harness.mouse_move(view * Point::new(588.0, 462.0));
        harness.mouse_button_release(None);
        let shape = Gesture::AddShape {
            bounds: diagrand_model::Rect::new(500.0, 400.0, 90.0, 60.0),
        };
        assert_eq!(
            reports(&mut harness),
            [Report::Trying(Some(shape.clone())), Report::Done(shape)]
        );
        // The picture did not move, and nothing was chosen.
        assert_eq!(view_of(&mut harness).1, view);

        // The line tool, from on the circle #1 to on the diamond #2.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_mode(&mut widget, Mode::Line);
        });
        harness.mouse_move(view * START_AT);
        harness.mouse_button_press(None);
        harness.mouse_move(view * Point::new(140.0, 220.0));
        harness.mouse_button_release(None);
        use diagrand_engine::session::EndPlace;
        assert_eq!(
            gestures(&mut harness),
            [Gesture::AddLine {
                tail: EndPlace::On(1),
                via: Vec::new(),
                head: EndPlace::On(2)
            }]
        );
    }

    /// Presses the pointer where it is, as the second press of a double
    /// click, and lets it go.
    fn double_click(harness: &mut TestHarness<DiagramWidget>, at: Point) {
        use xilem::masonry::core::{PointerInfo, PointerState, PointerType};
        harness.mouse_move(at);
        let state = PointerState {
            position: (at.x, at.y).into(),
            count: 2,
            ..PointerState::default()
        };
        let pointer = PointerInfo {
            pointer_id: None,
            persistent_device_id: None,
            pointer_type: PointerType::Mouse,
        };
        harness.process_pointer_event(PointerEvent::Down(PointerButtonEvent {
            pointer,
            button: Some(PointerButton::Primary),
            state: state.clone(),
        }));
        harness.process_pointer_event(PointerEvent::Up(PointerButtonEvent {
            pointer,
            button: Some(PointerButton::Primary),
            state,
        }));
    }

    /// Presses the pointer at a place with keys held, and lets it go.
    fn click_holding(
        harness: &mut TestHarness<DiagramWidget>,
        at: Point,
        modifiers: xilem::masonry::core::keyboard::Modifiers,
    ) {
        use xilem::masonry::core::{PointerInfo, PointerState, PointerType};
        harness.mouse_move(at);
        let state = PointerState {
            position: (at.x, at.y).into(),
            count: 1,
            modifiers,
            ..PointerState::default()
        };
        let pointer = PointerInfo {
            pointer_id: None,
            persistent_device_id: None,
            pointer_type: PointerType::Mouse,
        };
        for down in [true, false] {
            let event = PointerButtonEvent {
                pointer,
                button: Some(PointerButton::Primary),
                state: state.clone(),
            };
            harness.process_pointer_event(if down {
                PointerEvent::Down(event)
            } else {
                PointerEvent::Up(event)
            });
        }
    }

    #[test]
    fn the_command_key_adds_to_what_is_selected_as_shift_does() {
        use xilem::masonry::core::keyboard::Modifiers;

        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        gestures(&mut harness);
        let (on_start, on_check) = (view * START_AT, view * Point::new(140.0, 220.0));
        // Control, on a Mac and elsewhere, is for the menu of the second
        // button, for whoever has one button (the owner's wish, 3 December
        // 2026): the diamond pressed with it is chosen as a right-click
        // chooses it, and the menu asked for.
        click_holding(&mut harness, on_start, Modifiers::default());
        reports(&mut harness);
        click_holding(&mut harness, on_check, Modifiers::CONTROL);
        let reported = reports(&mut harness);
        assert!(
            matches!(
                &reported[..],
                [Report::Done(Gesture::Select(chosen)), Report::Context(_)] if chosen == &[2]
            ),
            "{reported:?}"
        );
        // On a Mac, Command adds to what is selected, as Shift does
        // everywhere; elsewhere it is Shift alone.
        let command = if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::SHIFT
        };
        // The circle #1 is selected; the diamond #2, pressed with the key
        // held, is selected with it.
        click_holding(&mut harness, on_start, Modifiers::default());
        click_holding(&mut harness, on_check, command);
        assert_eq!(
            gestures(&mut harness),
            [Gesture::Select(vec![1]), Gesture::Select(vec![1, 2])]
        );
        // Pressed again with the key, it is taken out again; and Shift
        // does the same as the key.
        click_holding(&mut harness, on_check, command);
        assert_eq!(gestures(&mut harness), [Gesture::Select(vec![1])]);
        click_holding(&mut harness, on_check, Modifiers::SHIFT);
        assert_eq!(gestures(&mut harness), [Gesture::Select(vec![1, 2])]);
        // With no key, the one pressed is selected alone.
        click_holding(&mut harness, on_check, Modifiers::default());
        // (It was selected already, among others: nothing is said until
        // something changes, and here nothing does.)
        click_holding(
            &mut harness,
            view * Point::new(140.0, 360.0),
            Modifiers::default(),
        );
        assert_eq!(
            gestures(&mut harness).last(),
            Some(&Gesture::Select(vec![3]))
        );
    }

    fn typing(harness: &mut TestHarness<DiagramWidget>) -> bool {
        harness.edit_root_widget(|widget| widget.widget.is_typing())
    }

    #[test]
    fn a_double_click_in_a_group_types_over_the_words_of_the_shape_there() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, NamedKey};

        let mut harness = editing(600, 400);
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        let escape = TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        });
        // The group #12 holds #4, "Show error", at (300,190) 160×60, and
        // the circle #13, "!", at (446,206) 28×28. Double-clicked on the
        // box, the group is what is selected and the box's words are typed
        // over (the owner's rule, 3 December 2026).
        for (at, graphic, said) in [
            (Point::new(350.0, 220.0), 4, "Oops"),
            (Point::new(460.0, 220.0), 13, "?"),
        ] {
            double_click(&mut harness, view * at);
            assert!(typing(&mut harness), "{graphic}");
            let reported = reports(&mut harness);
            assert!(
                reported.contains(&Report::Done(Gesture::Select(vec![12])))
                    || !reported
                        .iter()
                        .any(|report| matches!(report, Report::Done(Gesture::Select(_)))),
                "{reported:?}"
            );
            harness.keyboard_type_chars(said);
            harness.process_text_event(escape.clone());
            let reported = reports(&mut harness);
            assert!(
                reported.iter().any(|report| matches!(
                    report,
                    Report::Done(Gesture::SetRich { graphic: g, text, .. })
                        if *g == graphic && text.text == said
                )),
                "{graphic}: {reported:?}"
            );
        }
    }

    /// A double click on a shape whose words are an equation asks for the
    /// panel it is edited in, with where the shape is, and types nothing
    /// on the canvas (Plan/20, section 6).
    #[test]
    fn a_double_click_on_an_equation_asks_for_its_panel() {
        let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
        let loaded = Document::from_plist(&file.data).unwrap();
        let mut canvas = loaded.document.canvases[0].clone();
        Arc::make_mut(&mut canvas).modify(1, |graphic| {
            if let diagrand_model::GraphicKind::Shape(shape) = &mut graphic.kind {
                shape.equation = true;
            }
        });
        let list = build(&canvas, &Options::default(), &mut NoText);
        let widget = DiagramWidget::new(Arc::new(list.with_shadows_as_images(3.0)))
            .with_editing(canvas, Vec::new());
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((400, 400)),
        );
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        double_click(&mut harness, view * START_AT);
        assert!(!typing(&mut harness));
        let said = reports(&mut harness);
        let asked = said.iter().find_map(|report| match report {
            Report::Equation { graphic, place } => Some((*graphic, *place)),
            _ => None,
        });
        let (graphic, place) = asked.unwrap_or_else(|| panic!("{said:?}"));
        assert_eq!(graphic, 1);
        // The circle is 80 points across, drawn at the view's scale.
        let across = view.as_coeffs()[0] * 80.0;
        assert!((place.width() - across).abs() < 1.0, "{place:?}");
        assert!(place.contains(view * START_AT), "{place:?}");
        assert!(!said.contains(&Report::Typing(true)), "{said:?}");
    }

    #[test]
    fn a_double_click_on_a_shape_types_over_its_words() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, NamedKey};

        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        let set = |graphic: i64, text: &str| Gesture::SetText {
            graphic,
            text: text.to_owned(),
            grown: None,
        };
        // The circle #1 says "Start". Double-clicked, it is selected, the
        // window is told that words are being typed, and the picture is
        // to be drawn without the words, which the editor now shows.
        double_click(&mut harness, view * START_AT);
        assert!(typing(&mut harness));
        assert_eq!(
            reports(&mut harness),
            [
                Report::Done(Gesture::Select(vec![1])),
                Report::Typing(true),
                Report::Trying(Some(set(1, ""))),
            ]
        );
        // All the words are selected, so what is typed takes their place.
        harness.keyboard_type_chars("Go");
        assert_eq!(
            reports(&mut harness),
            [],
            "nothing is said until it is done"
        );
        // To look at the editor over the shape, ask for the picture.
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            let picture = harness.render();
            picture
                .save(std::path::Path::new(&directory).join("typing.png"))
                .unwrap();
        }
        // Escape ends it, and the words are what was typed.
        let escape = TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        });
        harness.process_text_event(escape.clone());
        assert!(!typing(&mut harness));
        let reported = reports(&mut harness);
        assert!(
            matches!(
                &reported[..],
                [Report::Done(Gesture::SetRich { graphic: 1, text, grown: None }), Report::Typing(false)]
                    if text.text == "Go"
            ),
            "{reported:?}"
        );

        // Typing begun and ended with nothing typed changes nothing: the
        // picture is to show the words again.
        double_click(&mut harness, view * START_AT);
        reports(&mut harness);
        harness.process_text_event(escape);
        assert_eq!(
            reports(&mut harness),
            [Report::Trying(None), Report::Typing(false)]
        );

        // A press somewhere else ends the typing too, and is then what it
        // would have been: here it chooses the diamond #2.
        double_click(&mut harness, view * START_AT);
        harness.keyboard_type_chars("Begin");
        reports(&mut harness);
        harness.mouse_move(view * Point::new(140.0, 220.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert!(!typing(&mut harness));
        let reported = reports(&mut harness);
        assert!(
            matches!(
                &reported[..],
                [
                    Report::Done(Gesture::SetRich { graphic: 1, text, grown: None }),
                    Report::Typing(false),
                    Report::Done(Gesture::Select(chosen)),
                ] if text.text == "Begin" && chosen == &[2]
            ),
            "{reported:?}"
        );
    }

    #[test]
    fn words_selected_while_typing_are_set_from_the_format_menu() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, NamedKey};
        let mut harness = editing(900, 900);
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        let key = |key: Key, shift: bool| {
            TextEvent::Keyboard(KeyboardEvent {
                state: KeyState::Down,
                key,
                modifiers: if shift {
                    xilem::masonry::core::keyboard::Modifiers::SHIFT
                } else {
                    xilem::masonry::core::keyboard::Modifiers::default()
                },
                ..KeyboardEvent::default()
            })
        };
        // #3 says "Save record"; typed over, it says "Keep it".
        double_click(&mut harness, view * Point::new(140.0, 360.0));
        assert!(typing(&mut harness));
        harness.keyboard_type_chars("Keep it");
        // "it" selected by Shift and the left arrow, and made bold from the
        // menu while the typing goes on; then more is typed after it.
        for _ in 0..2 {
            harness.process_text_event(key(Key::Named(NamedKey::ArrowLeft), true));
        }
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::Format(Format::Bold));
        });
        assert!(typing(&mut harness), "the typing goes on");
        if let Ok(directory) = std::env::var("DIAGRAND_APP_DUMP") {
            let picture = harness.render();
            let _ = picture.save(std::path::Path::new(&directory).join("typing-bold.png"));
        }
        harness.process_text_event(key(Key::Named(NamedKey::End), false));
        harness.keyboard_type_chars("!");
        // Tab ends the typing, as Escape does (the owner's rule).
        harness.process_text_event(key(Key::Named(NamedKey::Tab), false));
        assert!(!typing(&mut harness));
        let text = reports(&mut harness)
            .into_iter()
            .find_map(|report| match report {
                Report::Done(Gesture::SetRich { text, .. }) => Some(text),
                _ => None,
            })
            .expect("the words, with their styles");
        assert_eq!(text.text, "Keep it!");
        assert!(!text.attributes_at(0).unwrap().bold, "{:?}", text.runs);
        assert!(text.attributes_at(5).unwrap().bold, "{:?}", text.runs);
        // What is typed after bold words is bold as they are.
        assert!(text.attributes_at(7).unwrap().bold, "{:?}", text.runs);
    }

    #[test]
    fn what_is_selected_in_the_words_is_said_as_it_changes() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, Modifiers, NamedKey};
        let mut harness = editing(900, 900);
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        // Typing begins with all the words selected: "Save record".
        double_click(&mut harness, view * Point::new(140.0, 360.0));
        assert_eq!(selections(&mut harness).last(), Some(&(0..11)));
        // The caret moved to the start, and one character taken.
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Home),
            ..KeyboardEvent::default()
        }));
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::ArrowRight),
            modifiers: Modifiers::SHIFT,
            ..KeyboardEvent::default()
        }));
        assert_eq!(selections(&mut harness), [0..0, 0..1]);
        // Nothing moved, nothing is said.
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Home),
            modifiers: Modifiers::SHIFT,
            ..KeyboardEvent::default()
        }));
        let said = selections(&mut harness);
        assert_eq!((said.len(), said.first()), (1, Some(&(0..0))));
    }

    #[test]
    fn words_typed_into_an_empty_shape_begin_in_its_own_style() {
        let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
        let document = Document::from_plist(&file.data).unwrap().document;
        let mut shape = document.canvases[0].find(13).unwrap().clone();
        if let diagrand_model::GraphicKind::Shape(inner) = &mut shape.kind {
            inner.text.rtf = None;
            inner.text.alignment = diagrand_model::Alignment::Right;
        }
        shape.font.size = Some(24.0);
        let mut red = diagrand_model::Color::srgb(0.8, 0.0, 0.0);
        red.alpha = 1.0;
        shape.font.color = Some(red);
        let (character, alignment) = style_of_words(Some(&shape));
        assert_eq!(character.size, Some(24.0));
        assert!(
            character
                .color
                .is_some_and(|color| (color.red - 0.8).abs() < 0.01)
        );
        assert_eq!(alignment, diagrand_text::attributed::Alignment::Right);
    }

    #[test]
    fn the_pointer_selects_words_in_the_editor() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, NamedKey};

        // Large, so that the words are big enough to point at.
        let mut harness = editing(900, 900);
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        let escape = TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        });
        let came_to = |harness: &mut TestHarness<DiagramWidget>| {
            reports(harness)
                .into_iter()
                .find_map(|report| match report {
                    Report::Done(Gesture::SetRich { text, .. }) => Some(text.text),
                    _ => None,
                })
        };
        // #3 says "Save record", in the middle of (60,330) 160×60.
        let middle = view * Point::new(140.0, 360.0);
        double_click(&mut harness, middle);
        assert!(typing(&mut harness));
        reports(&mut harness);

        // A double click on the first word selects that word, and the
        // typing goes on: what is typed next takes the word's place.
        let on_first_word = middle - Vec2::new(22.0, 0.0);
        double_click(&mut harness, on_first_word);
        assert!(
            typing(&mut harness),
            "a press in the editor is the editor's"
        );
        assert_eq!(reports(&mut harness), []);
        harness.keyboard_type_chars("Keep");
        harness.process_text_event(escape.clone());
        assert_eq!(came_to(&mut harness).as_deref(), Some("Keep record"));

        // A drag from the middle of the words out past their end selects
        // from there to the end: the editor keeps the pointer until it is
        // let go, wherever it goes. (The document is not changed here: the
        // widget is still shown "Save record".) Where the middle falls
        // depends on the font, so only so much is held.
        double_click(&mut harness, middle);
        harness.mouse_move(middle);
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_move(middle + Vec2::new(300.0, 0.0));
        harness.mouse_button_release(Some(PointerButton::Primary));
        assert!(
            typing(&mut harness),
            "the editor's drag is not the canvas's"
        );
        harness.keyboard_type_chars("!");
        harness.process_text_event(escape.clone());
        let text = came_to(&mut harness).unwrap();
        assert!(
            text.starts_with('S') && text.ends_with('!') && text.len() < "Save record".len(),
            "{text:?}"
        );
        // The picture was not moved by it, as a drag on the canvas would.
        assert_eq!(view_of(&mut harness).1, view);

        // One press puts the caret there, and typing adds to the words.
        double_click(&mut harness, middle);
        harness.mouse_move(middle + Vec2::new(8.0, 0.0));
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_button_release(Some(PointerButton::Primary));
        assert!(typing(&mut harness));
        harness.keyboard_type_chars("x");
        harness.process_text_event(escape);
        let text = came_to(&mut harness).unwrap();
        assert!(
            text.len() == "Save record".len() + 1 && text.contains('x'),
            "{text:?}"
        );
    }

    #[test]
    fn words_are_typed_where_a_shape_turned_over_draws_them() {
        use diagrand_model::{Graphic, GraphicKind, Rect, Shape};
        let bounds = Rect::new(100.0, 100.0, 200.0, 100.0);
        // A room for words in the lower part of the shape, and to the left.
        let room = Rect::new(110.0, 160.0, 120.0, 30.0);
        let mut graphic = Graphic::new(
            1,
            GraphicKind::Shape(Shape {
                bounds,
                ..Shape::default()
            }),
        );
        assert_eq!(mirrored(room, &bounds, &graphic), room);
        graphic.flipped_vertically = true;
        assert_eq!(
            mirrored(room, &bounds, &graphic),
            Rect::new(110.0, 110.0, 120.0, 30.0)
        );
        graphic.flipped_horizontally = true;
        assert_eq!(
            mirrored(room, &bounds, &graphic),
            Rect::new(170.0, 110.0, 120.0, 30.0)
        );
    }

    #[test]
    fn words_being_typed_are_cut_copied_and_pasted() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, Modifiers, NamedKey};

        let mut harness = editing(900, 900);
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        let key = |key: Key, modifiers: Modifiers| {
            TextEvent::Keyboard(KeyboardEvent {
                state: KeyState::Down,
                key,
                modifiers,
                ..KeyboardEvent::default()
            })
        };
        let primary = if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        let with_primary = |letter: &str| key(Key::Character(letter.into()), primary);
        // #3 says "Save record"; a double click selects all of it to type.
        double_click(&mut harness, view * Point::new(140.0, 360.0));
        assert!(typing(&mut harness));
        reports(&mut harness);

        harness.process_text_event(with_primary("c"));
        assert_eq!(harness.clipboard_contents(), "Save record");
        harness.process_text_event(with_primary("x"));
        // The toolkit sends the paste key as what the clipboard held, here
        // twice over.
        harness.process_text_event(TextEvent::ClipboardPaste("Save record".into()));
        harness.process_text_event(TextEvent::ClipboardPaste(" twice".into()));
        assert!(typing(&mut harness), "the keys were the editor's");
        harness.process_text_event(key(Key::Named(NamedKey::Escape), Modifiers::empty()));
        let text = reports(&mut harness)
            .into_iter()
            .find_map(|report| match report {
                Report::Done(Gesture::SetRich { text, .. }) => Some(text.text),
                _ => None,
            });
        assert_eq!(text.as_deref(), Some("Save record twice"));
    }

    #[test]
    fn a_ruler_guide_is_dragged_out_of_a_ruler_and_back_into_it() {
        let mut harness = editing(400, 400);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_rulers(&mut widget, Some(RulerScale::default()));
        });
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        // Out of the top ruler, down to y = 300 on the canvas: a guide
        // across there.
        let in_ruler = Point::new((view * Point::new(400.0, 0.0)).x, RULER / 2.0);
        harness.mouse_move(in_ruler);
        harness.mouse_button_press(None);
        harness.mouse_move(view * Point::new(400.0, 300.0));
        harness.mouse_button_release(None);
        let made = Gesture::Guides {
            vertical: Vec::new(),
            horizontal: vec![300.0],
        };
        assert_eq!(gestures(&mut harness), [made]);
        // The canvas as the window then gives it: taken up where nothing
        // else is, moved, and dragged back into the ruler, it goes.
        harness.edit_root_widget(|mut widget| {
            let mut canvas = Canvas::clone(widget.widget.canvas.as_deref().unwrap());
            canvas.horizontal_guides = vec![300.0];
            DiagramWidget::set_editing(&mut widget, Some(Arc::new(canvas)), Vec::new());
        });
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            harness
                .render()
                .save(std::path::Path::new(&directory).join("canvas-ruler-guide.png"))
                .unwrap();
        }
        harness.mouse_move(view * Point::new(600.0, 300.0));
        harness.mouse_button_press(None);
        harness.mouse_move(view * Point::new(600.0, 320.0));
        harness.mouse_button_release(None);
        assert_eq!(
            gestures(&mut harness),
            [Gesture::Guides {
                vertical: Vec::new(),
                horizontal: vec![320.0],
            }]
        );
        harness.mouse_move(view * Point::new(600.0, 300.0));
        harness.mouse_button_press(None);
        harness.mouse_move(Point::new(200.0, RULER / 2.0));
        harness.mouse_button_release(None);
        assert_eq!(
            gestures(&mut harness),
            [Gesture::Guides {
                vertical: Vec::new(),
                horizontal: Vec::new(),
            }]
        );
        // A press on a shape over a guide is the shape's.
        harness.edit_root_widget(|mut widget| {
            let mut canvas = Canvas::clone(widget.widget.canvas.as_deref().unwrap());
            canvas.vertical_guides = vec![140.0];
            DiagramWidget::set_editing(&mut widget, Some(Arc::new(canvas)), Vec::new());
        });
        harness.mouse_move(view * START_AT);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert_eq!(gestures(&mut harness), [Gesture::Select(vec![1])]);
    }

    #[test]
    fn guides_are_drawn_while_a_shape_is_lined_up() {
        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        // Without the grid, which would come first.
        harness.edit_root_widget(|mut widget| {
            let mut canvas = Canvas::clone(widget.widget.canvas.as_deref().unwrap());
            canvas.grid.snaps = false;
            DiagramWidget::set_editing(&mut widget, Some(Arc::new(canvas)), Vec::new());
        });
        // The circle, dragged a little off the line through the middles
        // of it and the shapes under it, and down.
        harness.mouse_move(view * START_AT);
        harness.mouse_button_press(None);
        harness.mouse_move(view * (START_AT + Vec2::new(3.0, 40.0)));
        let picture = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            picture
                .save(std::path::Path::new(&directory).join("canvas-guides.png"))
                .unwrap();
        }
        // What is drawn of the guides is bluer than anything under it.
        let bluish = |pixel: [u8; 4]| pixel[2] > pixel[0].saturating_add(40) && pixel[2] > pixel[1];
        // How many pixels down a run of a picture, a pixel either side
        // counting, are of a guide, and how many are not.
        let down = |read: &dyn Fn(f64, f64) -> [u8; 4], at: Point, to: Point| {
            let rows = (at.y as i32 + 1)..(to.y as i32);
            let blue = rows
                .clone()
                .filter(|y| {
                    (-1..=1).any(|across| bluish(read(at.x + f64::from(across), f64::from(*y))))
                })
                .count();
            (blue, rows.count() - blue)
        };
        // **A line through middles that meet is dashed.** It runs down
        // x = 140, between the shapes as well as through them: between
        // the circle's old place and the diamond some of it is drawn and
        // some is not.
        let read = |x: f64, y: f64| picture.get_pixel(x as u32, y as u32).0;
        let (blue, bare) = down(
            &read,
            view * Point::new(140.0, 125.0),
            view * Point::new(140.0, 175.0),
        );
        assert!(blue >= 6 && bare >= 4, "dashed: {blue} drawn, {bare} not");
        harness.mouse_button_release(None);

        // **A line along a gap is solid, and has ends.** The circle is
        // dragged up to where it is as far from the diamond as the diamond
        // is from the box under it, 70 points: the second of the two gaps
        // runs down from 260 to 330, a third of the way across the circle
        // (the line through the three middles has the middle).
        harness.mouse_move(view * START_AT);
        harness.mouse_button_press(None);
        // (Far enough to count as a drag at this size, and 2 points past
        // the place.)
        harness.mouse_move(view * (START_AT + Vec2::new(0.0, -12.0)));
        let picture = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            picture
                .save(std::path::Path::new(&directory).join("canvas-guides-gap.png"))
                .unwrap();
        }
        let read = |x: f64, y: f64| picture.get_pixel(x as u32, y as u32).0;
        let third = 100.0 + 80.0 / 3.0;
        let (from, to) = (
            view * Point::new(third, 260.0),
            view * Point::new(third, 330.0),
        );
        let (blue, bare) = down(&read, from + Vec2::new(0.0, 6.0), to - Vec2::new(0.0, 6.0));
        assert!(blue >= 10 && bare == 0, "solid: {blue} drawn, {bare} not");
        // A short stroke across it where it does begin: three pixels to
        // the side there is blue near the end, and none in the middle of
        // the gap.
        let beside = |y: f64| (0..=6).any(|more| bluish(read(from.x + 3.0, y + f64::from(more))));
        assert!(beside(from.y), "no stroke across the end at {from:?}");
        assert!(!beside((from.y + to.y) / 2.0), "the stroke is short");
        harness.mouse_button_release(None);
    }

    #[test]
    fn a_line_along_a_gap_stops_short_of_the_shapes_and_has_ends() {
        // A gap of 40 pixels across: the line is 4 short at each end, and
        // a stroke 7 long crosses it there.
        let [Some(line), Some(first), Some(last)] =
            measure_strokes(Line::new((100.0, 50.0), (140.0, 50.0)))
        else {
            panic!("three strokes");
        };
        assert_eq!(line, Line::new((104.0, 50.0), (136.0, 50.0)));
        assert_eq!(first, Line::new((104.0, 46.5), (104.0, 53.5)));
        assert_eq!(last, Line::new((136.0, 46.5), (136.0, 53.5)));
        // A gap of 8 pixels has not room for that: a quarter of it.
        let [Some(line), ..] = measure_strokes(Line::new((0.0, 0.0), (0.0, 8.0))) else {
            panic!("a line");
        };
        assert_eq!(line, Line::new((0.0, 2.0), (0.0, 6.0)));
        // And no gap at all has nothing to show.
        assert_eq!(
            measure_strokes(Line::new((5.0, 5.0), (5.0, 5.0))),
            [None; 3]
        );
    }

    #[test]
    fn the_second_button_chooses_and_asks_for_a_menu() {
        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        reports(&mut harness);
        // On the circle #1, which is not chosen: it is, and a menu is
        // asked for where the pointer is.
        let at = view * START_AT;
        harness.mouse_move(at);
        harness.mouse_button_press(Some(PointerButton::Secondary));
        let reported = reports(&mut harness);
        let [
            Report::Done(Gesture::Select(chosen)),
            Report::Context(where_),
        ] = &reported[..]
        else {
            panic!("{reported:?}");
        };
        assert_eq!(chosen, &[1]);
        assert!(where_.distance(at) < 1.0, "{where_:?} against {at:?}");
        // Moved and let go, it is not dragged.
        harness.mouse_move(at + Vec2::new(60.0, 40.0));
        harness.mouse_button_release(Some(PointerButton::Secondary));
        assert_eq!(gestures(&mut harness), []);
    }

    #[test]
    fn a_shape_grows_from_its_top_to_hold_the_words_typed_into_it() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, NamedKey};

        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_mode(&mut widget, Mode::Text);
        });
        reports(&mut harness);
        let key = |named: NamedKey| {
            TextEvent::Keyboard(KeyboardEvent {
                state: KeyState::Down,
                key: Key::Named(named),
                ..KeyboardEvent::default()
            })
        };
        // #3 says "Save record", in 160 by 60 at (60,330): room for a line
        // or two. Four lines more need more.
        harness.mouse_move(view * Point::new(140.0, 360.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert!(typing(&mut harness));
        reports(&mut harness);
        for line in ["one", "two", "three", "four"] {
            harness.process_text_event(key(NamedKey::Enter));
            harness.keyboard_type_chars(line);
        }
        // As it is typed it is shown taller, its top where it was.
        let tried = reports(&mut harness);
        let taller = tried.iter().rev().find_map(|report| match report {
            Report::Trying(Some(Gesture::SetText {
                graphic: 3,
                grown: Some(bounds),
                ..
            })) => Some(*bounds),
            _ => None,
        });
        let taller = taller.unwrap_or_else(|| panic!("not shown growing: {tried:?}"));
        assert_eq!((taller.x, taller.y, taller.width), (60.0, 330.0, 160.0));
        assert!(taller.height > 60.0, "{taller:?}");
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            harness
                .render()
                .save(std::path::Path::new(&directory).join("canvas-growing.png"))
                .unwrap();
        }
        // Done, the words and the new height go together.
        harness.process_text_event(key(NamedKey::Escape));
        let reported = reports(&mut harness);
        let [
            Report::Done(Gesture::SetRich {
                graphic: 3,
                text,
                grown: Some(bounds),
            }),
            Report::Typing(false),
        ] = &reported[..]
        else {
            panic!("{reported:?}");
        };
        assert!(text.text.ends_with("four"));
        assert_eq!(*bounds, taller);

        // A word or two more, which it has room for, and it is the size it
        // was drawn.
        harness.mouse_move(view * Point::new(140.0, 360.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        reports(&mut harness);
        harness.keyboard_type_chars("!");
        harness.process_text_event(key(NamedKey::Escape));
        assert!(matches!(
            &reports(&mut harness)[..],
            [
                Report::Done(Gesture::SetRich { grown: None, .. }),
                Report::Typing(false)
            ]
        ));
    }

    #[test]
    fn the_text_tool_on_a_line_types_a_new_label_for_it() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, NamedKey};

        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_mode(&mut widget, Mode::Text);
        });
        reports(&mut harness);
        // The line #6 runs down from the diamond to #3, at x = 140, from
        // y = 260 to y = 330; its label #9 is half way. Near the top,
        // clear of the label (pressed on, the label's own words would be
        // typed over):
        let on_line = Point::new(140.0, 266.0);
        harness.mouse_move(view * on_line);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert!(typing(&mut harness));
        assert_eq!(reports(&mut harness), [Report::Typing(true)]);
        harness.keyboard_type_chars("Yes");
        // The words are centred on the line where it was pointed at.
        let mut editor = None;
        harness.inspect_widgets(|widget| {
            if widget.downcast::<RichEditor>().is_some() {
                editor = Some(widget.ctx().bounding_box());
            }
        });
        let editor = editor.expect("the editor is shown");
        let middle = editor.center();
        let pointed = view * on_line;
        assert!(
            (middle.x - pointed.x).abs() < 1.5 && (middle.y - pointed.y).abs() < 1.5,
            "{editor:?} against {pointed:?}"
        );
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        }));
        let reported = reports(&mut harness);
        let [
            Report::Done(Gesture::AddLabel {
                line,
                position,
                text,
                size,
            }),
            Report::Typing(false),
        ] = &reported[..]
        else {
            panic!("{reported:?}");
        };
        assert_eq!(*line, 6);
        assert!((0.0..0.3).contains(position), "{position}");
        assert_eq!(text.text, "Yes");
        assert!(size.is_some());

        // Nothing typed, nothing made.
        harness.mouse_move(view * on_line);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        reports(&mut harness);
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        }));
        assert_eq!(reports(&mut harness), [Report::Typing(false)]);
    }

    #[test]
    fn the_text_tool_types_where_it_is_pointed() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, NamedKey};

        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_mode(&mut widget, Mode::Text);
        });
        reports(&mut harness);
        let escape = TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        });
        // Where there is nothing, new words: the canvas snaps to its grid,
        // so they stand at a crossing.
        harness.mouse_move(view * Point::new(502.0, 398.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert!(typing(&mut harness));
        assert_eq!(reports(&mut harness), [Report::Typing(true)]);
        harness.keyboard_type_chars("A note");
        // The words are set where their box will put them: inside its
        // padding, from its corner at the crossing, and the editor is as
        // wide as they are. (The owner found new words leaping to the
        // right when the typing was done: the editor had been centred on
        // the point, and the box was made from it.)
        let mut editor = None;
        harness.inspect_widgets(|widget| {
            if widget.downcast::<RichEditor>().is_some() {
                editor = Some(widget.ctx().bounding_box());
            }
        });
        let editor = editor.expect("the editor is shown");
        let words_at = view * Point::new(505.0, 405.0);
        assert!(
            (editor.x0 - words_at.x).abs() < 0.5 && (editor.y0 - words_at.y).abs() < 0.5,
            "{editor:?} against {words_at:?}"
        );
        harness.process_text_event(escape.clone());
        let reported = reports(&mut harness);
        let [
            Report::Done(Gesture::AddText { at, text, size }),
            Report::Typing(false),
        ] = &reported[..]
        else {
            panic!("{reported:?}");
        };
        assert_eq!(*at, diagrand_model::Point::new(500.0, 400.0));
        assert_eq!(text.text, "A note");
        // New words are set as words with no style of their own are:
        // centred, in OmniGraffle's font and size, and not at the left, as a
        // paragraph that states nothing would be (the owner found them there).
        assert_eq!(
            text.paragraphs[0].attributes.alignment,
            diagrand_text::attributed::Alignment::Center
        );
        let first = &text.runs[0].attributes;
        assert_eq!(
            (first.font.as_deref(), first.size),
            (Some("HelveticaNeue"), Some(16.0))
        );
        // The box is as big as the words were set, and its padding. The
        // editor's box on the screen is in whole pixels, and less the room
        // it keeps for the caret: within a pixel of it, and a point for the
        // rounding up of the box.
        let (width, height) = size.expect("measured as typed");
        let zoom = view.as_coeffs()[0];
        let near = 1.0 / zoom + 1.0;
        assert!(
            (width - ((editor.width() - 2.0) / zoom + 10.0)).abs() <= near
                && (height - (editor.height() / zoom + 10.0)).abs() <= near,
            "{size:?} against {editor:?} at {zoom}"
        );
        // With nothing typed, nothing is made.
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        harness.process_text_event(escape.clone());
        assert_eq!(
            reports(&mut harness),
            [Report::Typing(true), Report::Typing(false)]
        );
        // On a shape, one press is enough to type over its words.
        harness.mouse_move(view * START_AT);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert!(typing(&mut harness));
        harness.process_text_event(escape);
    }

    #[test]
    fn a_line_selected_is_drawn_over_and_has_no_box() {
        let mut harness = editing(400, 400);
        let (_, view) = view_of(&mut harness);
        // #5 runs straight down from the circle to the diamond, at x = 140.
        let on_line = view * Point::new(140.0, 150.0);
        harness.mouse_move(on_line);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert_eq!(gestures(&mut harness), [Gesture::Select(vec![5])]);
        let picture = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            picture
                .save(std::path::Path::new(&directory).join("canvas-line-selected.png"))
                .unwrap();
        }
        // The line is drawn over in the color of a selection, at half
        // strength: wider than the line, so it shows beside it, where it
        // is over white.
        let x = on_line.x as i32;
        let found =
            (x - 2..=x + 2).any(|x| accented(picture.get_pixel(x as u32, on_line.y as u32).0));
        assert!(found, "no highlight at {on_line:?}");
        // Nothing is drawn beside it: a line has no box. Six points to the
        // side is clear of the line and inside where a box would be drawn
        // only if it were as wide as the shapes it joins.
        let beside = view * Point::new(152.0, 150.0);
        assert!(!accented(
            picture.get_pixel(beside.x as u32, beside.y as u32).0
        ));
    }

    #[test]
    fn a_handle_of_the_shape_selected_resizes_it() {
        let mut harness = editing(400, 400);
        let (zoom, view) = view_of(&mut harness);
        // #3 is at (60,330), 160 by 60. Choose it, then drag its bottom
        // right handle 40 points out and 20 down.
        harness.mouse_move(view * Point::new(140.0, 360.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        let corner = view * Point::new(220.0, 390.0);
        // The handle is drawn: a blue edge, half its width out from its
        // middle, and nothing inside.
        let picture = harness.render();
        let edge = (corner.x + HANDLE / 2.0) as u32;
        let found =
            (edge - 1..=edge + 1).any(|x| accented(picture.get_pixel(x, corner.y as u32).0));
        assert!(found, "no handle at {corner:?}");
        gestures(&mut harness);
        harness.mouse_move(corner);
        harness.mouse_button_press(None);
        harness.mouse_move(corner + Vec2::new(40.0, 20.0) * zoom);
        harness.mouse_button_release(None);
        assert_eq!(
            gestures(&mut harness),
            [Gesture::Resize {
                graphic: 3,
                bounds: diagrand_model::Rect::new(60.0, 330.0, 200.0, 80.0)
            }]
        );
    }

    #[test]
    fn another_picture_of_the_same_page_leaves_the_view_where_it_was() {
        let mut harness = editing(400, 400);
        // The picture as it opened, fitted. The drawing then grows: a
        // picture of the same canvas, twice as far across. The view stays
        // exactly where it was, though nothing had moved it since it was
        // fitted.
        let (fitted, at_first) = view_of(&mut harness);
        let list = harness.edit_root_widget(|widget| widget.widget.list.clone());
        let mut grown = (*list).clone();
        grown.area = kurbo::Rect::new(0.0, 0.0, 1600.0, 600.0);
        let grown = Arc::new(grown);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_picture(&mut widget, grown.clone(), false);
        });
        assert_eq!(view_of(&mut harness), (fitted, at_first));
        // Asked to fit, it is fitted, once.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::Fit);
        });
        let (smaller, _) = view_of(&mut harness);
        assert!((smaller - fitted / 2.0).abs() < 1e-9, "{smaller}");
        // And when the drawing shrinks again, the view stays again.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_picture(&mut widget, list.clone(), false);
        });
        assert_eq!(view_of(&mut harness).0, smaller);

        // Magnified, likewise.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::ZoomBy(2.0));
        });
        let (zoom, view) = view_of(&mut harness);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_picture(&mut widget, list.clone(), false);
        });
        assert_eq!(view_of(&mut harness), (zoom, view));
        // The picture of another page is fitted afresh. Moved first, so
        // that it has somewhere to come back from.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::PanBy(Vec2::new(90.0, 40.0)));
        });
        assert_ne!(view_of(&mut harness).1, at_first);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_picture(&mut widget, list.clone(), true);
        });
        assert_eq!(view_of(&mut harness), (fitted, at_first));
    }

    fn view_of(harness: &mut TestHarness<DiagramWidget>) -> (f64, Affine) {
        harness.edit_root_widget(|widget| (widget.widget.zoom, widget.widget.view()))
    }

    /// The color the window shows where a point of the canvas is.
    fn seen(harness: &mut TestHarness<DiagramWidget>, on_canvas: Point) -> [u8; 4] {
        let (_, view) = view_of(harness);
        let at = view * on_canvas;
        harness.render().get_pixel(at.x as u32, at.y as u32).0
    }

    #[test]
    fn while_the_window_settles_the_picture_is_fitted_to_each_size() {
        use std::time::{Duration, Instant};
        use xilem::dpi::PhysicalSize;
        use xilem::masonry::core::WindowEvent;

        let mut harness = harness(400, 400);
        let resize = |harness: &mut TestHarness<DiagramWidget>, side: u32| {
            harness.process_window_event(WindowEvent::Resize(PhysicalSize::new(side, side)));
        };
        let (small, _) = view_of(&mut harness);
        // Once fitted, a change of size leaves the view alone...
        resize(&mut harness, 800);
        assert_eq!(view_of(&mut harness).0, small);
        // ...unless the window has just been asked to change size: then
        // the picture is fitted to the size it comes to.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_refit_until(
                &mut widget,
                Some(Instant::now() + Duration::from_secs(5)),
            );
        });
        resize(&mut harness, 600);
        let (settled, _) = view_of(&mut harness);
        assert!(
            (settled / small - 1.5).abs() < 1e-9,
            "{settled} from {small}"
        );
        // When that moment is over, it is left alone again.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_refit_until(
                &mut widget,
                Some(Instant::now() - Duration::from_secs(1)),
            );
        });
        resize(&mut harness, 900);
        assert_eq!(view_of(&mut harness).0, settled);
    }

    #[test]
    fn a_picture_opens_fitted_to_the_window() {
        let mut harness = harness(400, 400);
        let (zoom, _) = view_of(&mut harness);
        // 800 points across in 400 pixels, with a little room around it.
        assert!((zoom - 0.5 * FIT_SHARE).abs() < 1e-9, "{zoom}");
        let picture = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            picture
                .save(std::path::Path::new(&directory).join("canvas-fitted.png"))
                .unwrap();
        }
        // The page is centred: desk above and below it, page in the middle.
        assert_eq!(picture.get_pixel(200, 10).0, DESK);
        assert_eq!(picture.get_pixel(200, 390).0, DESK);
        assert_eq!(picture.get_pixel(200, 200).0, PAGE);
        assert_eq!(seen(&mut harness, START_AT), START);
    }

    #[test]
    fn dragging_moves_the_picture_with_the_pointer() {
        let mut harness = harness(400, 400);
        let (zoom, before) = view_of(&mut harness);
        let grabbed = before * START_AT;
        harness.mouse_move(grabbed);
        harness.mouse_button_press(None);
        harness.mouse_move(grabbed + Vec2::new(60.0, -25.0));
        harness.mouse_button_release(None);
        let (zoom_after, after) = view_of(&mut harness);
        assert_eq!(zoom_after, zoom);
        // The point that was grabbed is still under the pointer.
        let now = after * START_AT;
        assert!(
            (now - (grabbed + Vec2::new(60.0, -25.0))).hypot() < 1e-6,
            "{now:?}"
        );
        assert_eq!(seen(&mut harness, START_AT), START);
        // Without a button held, moving the pointer moves nothing.
        harness.mouse_move(grabbed);
        assert_eq!(view_of(&mut harness).1, after);
    }

    #[test]
    fn the_window_can_ask_for_a_size_and_for_the_whole_picture() {
        let mut harness = harness(400, 300);
        let (fitted, _) = view_of(&mut harness);
        let middle = Point::new(200.0, 150.0);

        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::ActualSize);
        });
        let (zoom, view) = view_of(&mut harness);
        assert_eq!(zoom, 1.0);
        // Magnifying keeps the middle of the view where it was: the middle
        // of the canvas.
        assert!((view * Point::new(400.0, 300.0) - middle).hypot() < 1e-6);
        assert_eq!(seen(&mut harness, Point::new(400.0, 300.0)), PAGE);

        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::ZoomBy(2.0));
        });
        assert_eq!(view_of(&mut harness).0, 2.0);

        // However hard it is pushed, the magnification stays in range.
        for _ in 0..40 {
            harness.edit_root_widget(|mut widget| {
                DiagramWidget::apply(&mut widget, ViewCommand::ZoomBy(10.0));
            });
        }
        assert_eq!(view_of(&mut harness).0, ZOOM_RANGE.1);

        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::Fit);
        });
        assert_eq!(view_of(&mut harness).0, fitted);
        assert_eq!(seen(&mut harness, START_AT), START);
    }

    #[test]
    fn the_window_can_move_the_view_by_a_step() {
        let mut harness = harness(400, 400);
        let (fitted, before) = view_of(&mut harness);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::PanBy(Vec2::new(LINE, 0.0)));
        });
        let (zoom, after) = view_of(&mut harness);
        assert_eq!(zoom, fitted);
        // The view moves right, so the picture moves left, by one step.
        let moved = after * START_AT - before * START_AT;
        assert!(
            (moved.x + LINE).abs() < 1e-9 && moved.y.abs() < 1e-9,
            "{moved:?}"
        );
        // A step that is no number moves nothing.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::PanBy(Vec2::new(f64::NAN, 0.0)));
        });
        assert_eq!(view_of(&mut harness).1, after);
    }

    #[test]
    fn the_view_moves_by_as_little_as_shows_what_is_asked_for() {
        let mut harness = harness(400, 400);
        for _ in 0..3 {
            harness.edit_root_widget(|mut widget| {
                DiagramWidget::apply(&mut widget, ViewCommand::ZoomBy(2.0));
            });
        }
        let shows = |harness: &mut TestHarness<DiagramWidget>, area: Rect| {
            let (_, view) = view_of(harness);
            let seen = view.transform_rect_bbox(area);
            seen.x0 >= 0.0 && seen.y0 >= 0.0 && seen.x1 <= 400.0 && seen.y1 <= 400.0
        };
        let (_, before) = view_of(&mut harness);
        // Something in sight already: nothing moves.
        let middle = before.inverse() * Point::new(200.0, 200.0);
        let near = Rect::from_center_size(middle, (10.0, 10.0));
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::Reveal(near));
        });
        assert_eq!(view_of(&mut harness).1, before);
        // Something out of sight to the right and below is brought just
        // inside, by its far corner, with a margin: not to the middle.
        let far = before.inverse() * Point::new(900.0, 700.0);
        let away = Rect::from_origin_size(far, (10.0, 10.0));
        assert!(!shows(&mut harness, away));
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::Reveal(away));
        });
        assert!(shows(&mut harness, away));
        let (zoom, after) = view_of(&mut harness);
        let corner = after * Point::new(away.x1, away.y1);
        assert!((corner.x - (400.0 - 24.0)).abs() < 1e-6, "{corner:?}");
        assert!((corner.y - (400.0 - 24.0)).abs() < 1e-6, "{corner:?}");
        assert_eq!(zoom, view_of(&mut harness).0);
    }

    #[test]
    fn rulers_take_the_top_and_left_and_the_picture_fits_in_the_rest() {
        let mut harness = harness(400, 400);
        let (plain, before) = view_of(&mut harness);
        let without = harness.render();
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_rulers(&mut widget, Some(RulerScale::default()));
        });
        // Showing them moves nothing: the view changes only when asked.
        assert_eq!(view_of(&mut harness), (plain, before));
        // Asked to fit, the picture is fitted to the room that is left.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::Fit);
        });
        let (ruled, view) = view_of(&mut harness);
        // 800 points across in what is left of 400 pixels.
        assert!(
            (ruled - (400.0 - RULER) / 800.0 * FIT_SHARE).abs() < 1e-9,
            "{ruled}"
        );
        // The middle of the canvas is in the middle of what is left.
        let middle = view * Point::new(400.0, 300.0);
        let expected = Point::new((400.0 + RULER) / 2.0, (400.0 + RULER) / 2.0);
        assert!((middle - expected).hypot() < 1e-6, "{middle:?}");

        let with = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            with.save(std::path::Path::new(&directory).join("canvas-rulers.png"))
                .unwrap();
        }
        // The rulers cover the desk along the top and the left, and leave
        // the rest alone.
        assert_eq!(without.get_pixel(200, 5).0, DESK);
        assert_ne!(with.get_pixel(200, 5).0, DESK);
        assert_ne!(with.get_pixel(5, 200).0, DESK);
        assert_eq!(with.get_pixel(395, 395).0, DESK);
        assert_eq!(seen(&mut harness, START_AT), START);
        // Somewhere along the top there is a mark: not all one color.
        let top: std::collections::HashSet<[u8; 4]> = (RULER as u32 + 1..400)
            .map(|x| with.get_pixel(x, RULER as u32 - 3).0)
            .collect();
        assert!(top.len() > 1, "the top ruler has no marks");

        // Taking them away leaves the view as it is; fitting again takes
        // the room back.
        harness.edit_root_widget(|mut widget| DiagramWidget::set_rulers(&mut widget, None));
        assert_eq!(view_of(&mut harness).0, ruled);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::Fit);
        });
        assert_eq!(view_of(&mut harness).0, plain);
    }

    #[test]
    fn only_what_is_in_view_is_drawn() {
        use diagrand_model::{Canvas, Graphic, GraphicKind, Layer, Rect, Shape, Size};

        // Ten thousand boxes, a hundred to a row.
        let mut layer = Layer::new("Layer 1");
        for index in 0..10_000 {
            let (column, row) = (index % 100, index / 100);
            let mut graphic = Graphic::new(
                index + 1,
                GraphicKind::Shape(Shape {
                    bounds: Rect::new(column as f64 * 30.0, row as f64 * 30.0, 20.0, 20.0),
                    ..Shape::default()
                }),
            );
            graphic.style.shadow.draws = false;
            layer.graphics.push(Arc::new(graphic));
        }
        let mut canvas = Canvas::new(1, "Many");
        canvas.size = Some(Size::new(3000.0, 3000.0));
        canvas.layers = vec![Arc::new(layer)];
        let list = build(&canvas, &Options::default(), &mut NoText);
        // The page, and a fill and a stroke for each box.
        assert_eq!(list.items.len(), 20_001);

        let widget = DiagramWidget::new(Arc::new(list));
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((600, 600)),
        );
        let drawn = |harness: &mut TestHarness<DiagramWidget>| {
            harness.render();
            harness.edit_root_widget(|widget| widget.widget.drawn)
        };
        // Fitted, everything shows.
        let started = std::time::Instant::now();
        assert_eq!(drawn(&mut harness), 20_001);
        let whole = started.elapsed();

        // At actual size the window shows 600 points of 3,000 each way:
        // about four hundred boxes of the ten thousand.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::ActualSize);
        });
        let started = std::time::Instant::now();
        let shown = drawn(&mut harness);
        let part = started.elapsed();
        assert!((700..1100).contains(&shown), "{shown} items drawn");
        eprintln!("10,000 boxes: all of them in {whole:?}, the part in view in {part:?}");
    }

    #[test]
    fn the_wheel_moves_the_picture() {
        let mut harness = harness(400, 400);
        let (_, before) = view_of(&mut harness);
        harness.mouse_move(Point::new(200.0, 200.0));
        harness.mouse_wheel(Vec2::new(0.0, 30.0));
        let (_, after) = view_of(&mut harness);
        let moved = after * START_AT - before * START_AT;
        assert!(moved.x.abs() < 1e-9 && moved.y.abs() > 1.0, "{moved:?}");
    }
}
