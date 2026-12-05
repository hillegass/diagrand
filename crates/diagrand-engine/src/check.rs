//! Looking a canvas over for things a person would see as mistakes.
//!
//! Whoever builds a diagram by command cannot see it. These checks stand in
//! for a glance at the picture: text too long for its shape, shapes that
//! overlap, a line that runs through a shape it has nothing to do with, a
//! line that stops just short of a shape, things nearly but not quite lined
//! up, things off the edge of the canvas.
//!
//! Each check has a name that does not change, so that it can be switched
//! off and talked about. A finding names the graphics it is about and says
//! in words what is wrong; where one command would put it right, it gives
//! that command.
//!
//! Whether text fits depends on the fonts of the machine, so the checks of
//! text are made only when fonts are given, and their answers belong to the
//! machine they were made on. Everything else is geometry and connections,
//! and is the same everywhere.

use std::collections::BTreeMap;

use diagrand_geom::{Frame, RoutedLine, outline, route};
use diagrand_model::{
    Alignment, Canvas, CanvasSizing, Graphic, GraphicKind, Point, Rect, TextFit, VerticalPlacement,
};
use diagrand_text::layout::Fonts;
use diagrand_text::rtf;
use diagrand_text::shape::{Setting, setting};
use kurbo::{ParamCurve as _, ParamCurveArclen as _, ParamCurveNearest as _};

/// How much a finding matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Something that looks wrong.
    Warning,
    /// Something that may be meant, and is worth a look.
    Note,
}

/// One kind of thing that is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub severity: Severity,
    /// What it finds, in a sentence.
    pub about: &'static str,
    /// Whether it needs fonts, and so is left out when none are given.
    pub needs_fonts: bool,
}

const fn warning(name: &'static str, about: &'static str) -> Check {
    Check {
        name,
        severity: Severity::Warning,
        about,
        needs_fonts: false,
    }
}

const fn note(name: &'static str, about: &'static str) -> Check {
    Check {
        name,
        severity: Severity::Note,
        about,
        needs_fonts: false,
    }
}

const fn with_fonts(check: Check) -> Check {
    Check {
        needs_fonts: true,
        ..check
    }
}

/// Every check, in the order findings are reported.
pub static CHECKS: &[Check] = &[
    with_fonts(warning(
        "text-overflow",
        "Text needs more room than its shape gives it.",
    )),
    warning(
        "low-contrast",
        "Text is too nearly the color of what is behind it to be read.",
    ),
    warning(
        "overlap",
        "Two shapes partly cover each other without being grouped.",
    ),
    warning(
        "covered",
        "A shape is wholly behind another that is filled, and cannot be seen.",
    ),
    warning(
        "line-through-shape",
        "A line runs through a shape it is not attached to.",
    ),
    warning(
        "hidden-line",
        "Nothing of a line shows: it has no length, or the shapes it joins overlap.",
    ),
    warning(
        "doubled-line",
        "Two lines lie on one another for part of their way, and read as one line.",
    ),
    warning(
        "loose-end",
        "A line ends at or near a shape without being attached to it.",
    ),
    warning(
        "stray-label",
        "A label is drawn away from the line it belongs to.",
    ),
    warning(
        "label-overlap",
        "A label lies over a shape or over another label.",
    ),
    warning(
        "off-canvas",
        "An object reaches beyond the edge of a canvas of fixed size.",
    ),
    warning(
        "dangling",
        "A line is attached to an object that is not there, or a label belongs to no line.",
    ),
    warning(
        "duplicate-id",
        "Two objects on a canvas have the same number.",
    ),
    note(
        "duplicate-name",
        "Two objects have the same name, so neither can be found by it.",
    ),
    note("crossing", "Two lines cross."),
    note(
        "near-miss",
        "Two objects are almost, but not exactly, lined up.",
    ),
    note(
        "uneven-gaps",
        "Shapes in a row or a column are almost, but not exactly, evenly spaced.",
    ),
    note(
        "odd-size",
        "A shape is almost, but not exactly, the size of several others like it.",
    ),
    note("small-text", "Text is smaller than can be read with ease."),
    note(
        "invisible",
        "A shape has no fill, no stroke, no text and no image: nothing of it shows.",
    ),
    with_fonts(note(
        "font-missing",
        "Text asks for a font this machine does not have, so its size here is a guess.",
    )),
];

/// One thing found.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// The name of the check that found it.
    pub check: &'static str,
    pub severity: Severity,
    /// The graphics it is about, the one to act on first.
    pub graphics: Vec<i64>,
    /// What is wrong, in words. It names graphics only by number, so that a
    /// front end can say more of each in its own way, and it holds nothing
    /// taken from the document.
    pub message: String,
    /// Text from the document that the message is about and leads up to: a
    /// name, a font. Kept apart so that a front end can quote it safely.
    pub subject: Option<String>,
    /// A command that would put it right, as the words that follow the
    /// document on a command line: `set`, `#3`, `x=40`. `None` where
    /// putting it right is a matter of judgement.
    pub fix: Option<Vec<String>>,
}

/// How far apart two things may be and still be "nearly lined up", in
/// points.
const NEAR: f64 = 3.0;

/// How close to a shape a free end of a line counts as meant for it.
const REACH: f64 = 8.0;

/// How far inside a shape a line must go to count as running through it.
const INSIDE: f64 = 2.0;

/// How far a label may be from its line before it counts as astray, in
/// points.
const ASTRAY: f64 = 6.0;

/// How far along its line a label may be from its place before it counts
/// as astray. This is generous: where exactly OmniGraffle puts a label on a
/// curved line is not fully understood, and its own are up to 20 points
/// from where Diagrand would put them.
const MISPLACED: f64 = 25.0;

/// How much more room text may need than it has before it counts. Fonts
/// differ a little from one machine to the next.
const SLACK: f64 = 1.0;

/// How far a label must lie over something, each way, to count.
const OVER: f64 = 2.0;

/// No more findings than this are given for one check: after them, one more
/// says how many were left out. No finding names more graphics than this,
/// either.
const MOST: usize = 12;

/// A shape that is drawn, with where it is and what it belongs to.
struct Solid<'a> {
    graphic: &'a Graphic,
    /// The box around it as drawn, turned if it is turned.
    extent: Rect,
    /// Whether it is neither turned nor mirrored, so that its outline is
    /// where its bounds say.
    upright: bool,
    /// The top-level graphic it is, or is inside.
    top: i64,
}

/// A label on a line.
struct Label<'a> {
    graphic: &'a Graphic,
    line: i64,
    /// Where it is drawn: where the document says, if the document also
    /// says where its line runs, and otherwise where the line carries it.
    drawn: Rect,
    /// What of it is seen: all of it if it has a fill or a stroke, and
    /// otherwise only its words, which keep clear of its edges.
    seen: Rect,
    /// How far that is from where its line carries it.
    astray: f64,
    /// How far it is from its line, beyond what it is meant to be.
    off_line: f64,
}

/// What is on the layers of a canvas that show, back to front.
struct Scene<'a> {
    canvas: &'a Canvas,
    solids: Vec<Solid<'a>>,
    labels: Vec<Label<'a>>,
    /// Labels whose line is not on the canvas.
    orphans: Vec<&'a Graphic>,
    /// Each line with its route as it is seen.
    lines: Vec<(&'a Graphic, Option<RoutedLine>)>,
    /// The top-level graphics, labels apart.
    tops: Vec<&'a Graphic>,
}

impl<'a> Scene<'a> {
    fn of(canvas: &'a Canvas) -> Self {
        let mut solids = Vec::new();
        let mut tops: Vec<&Graphic> = Vec::new();
        let mut line_graphics: Vec<&Graphic> = Vec::new();
        let mut label_graphics: Vec<&Graphic> = Vec::new();
        for layer in canvas.layers.iter().rev().filter(|layer| layer.visible) {
            for top in &layer.graphics {
                if !is_label(top) {
                    tops.push(top);
                }
                top.walk(0, &mut |graphic: &Graphic, _| match &graphic.kind {
                    GraphicKind::Shape(_) if is_label(graphic) => label_graphics.push(graphic),
                    GraphicKind::Shape(_) => {
                        if let Some(frame) = Frame::of(graphic) {
                            solids.push(Solid {
                                graphic,
                                extent: frame.extent(),
                                upright: frame.rotation == 0.0
                                    && !frame.flipped_horizontally
                                    && !frame.flipped_vertically,
                                top: top.id,
                            });
                        }
                    }
                    GraphicKind::Line(_) => line_graphics.push(graphic),
                    _ => {}
                });
            }
        }
        let lines: Vec<(&Graphic, Option<RoutedLine>)> = line_graphics
            .into_iter()
            .map(|line| (line, route(line, canvas)))
            .collect();

        let mut labels = Vec::new();
        let mut orphans = Vec::new();
        for graphic in label_graphics {
            let Some(shape) = graphic.as_shape() else {
                continue;
            };
            let Some(label) = shape.label_of.as_ref() else {
                continue;
            };
            let Some((line, routed)) = lines.iter().find(|(line, _)| line.id == label.line) else {
                // On a layer that does not show, it is merely not seen.
                if canvas
                    .find(label.line)
                    .is_none_or(|line| line.as_line().is_none())
                {
                    orphans.push(graphic);
                }
                continue;
            };
            // Nothing of the line shows: the label has no place to be.
            let Some(carried) = routed
                .as_ref()
                .and_then(|routed| routed.label_center(label.position, label.offset))
            else {
                continue;
            };
            let stored = shape.bounds;
            let believed = line
                .as_line()
                .is_some_and(|line| line.stored_path.is_some());
            let (drawn, astray, off_line) = if believed {
                let center = stored.center();
                let from_line = routed
                    .iter()
                    .flat_map(|routed| routed.between.segments())
                    .map(|segment| segment.nearest(center, 0.01).distance_sq.sqrt())
                    .fold(f64::INFINITY, f64::min);
                let off_line = if from_line.is_finite() {
                    (from_line - label.offset.abs()).max(0.0)
                } else {
                    0.0
                };
                (stored, (center - carried).hypot(), off_line)
            } else {
                let placed = Rect::new(
                    carried.x - stored.width / 2.0,
                    carried.y - stored.height / 2.0,
                    stored.width,
                    stored.height,
                );
                (placed, 0.0, 0.0)
            };
            let bare = !graphic.style.fill.draws && !graphic.style.stroke.draws;
            let (across, down) = if bare {
                (
                    shape.text.side_padding.clamp(0.0, drawn.width / 2.0),
                    shape.text.vertical_padding.clamp(0.0, drawn.height / 2.0),
                )
            } else {
                (0.0, 0.0)
            };
            let seen = Rect::new(
                drawn.x + across,
                drawn.y + down,
                drawn.width - 2.0 * across,
                drawn.height - 2.0 * down,
            );
            labels.push(Label {
                graphic,
                line: label.line,
                drawn,
                seen,
                astray,
                off_line,
            });
        }

        Self {
            canvas,
            solids,
            labels,
            orphans,
            lines,
            tops,
        }
    }

    /// The top-level graphic a shape is, or is inside.
    fn top_of(&self, id: i64) -> Option<i64> {
        self.solids
            .iter()
            .find(|solid| solid.graphic.id == id)
            .map(|solid| solid.top)
    }

    /// The graphics a line is attached to.
    fn ends_of(&self, line: i64) -> Vec<i64> {
        self.lines
            .iter()
            .find(|(graphic, _)| graphic.id == line)
            .and_then(|(graphic, _)| graphic.as_line())
            .map(|line| {
                [&line.tail, &line.head]
                    .into_iter()
                    .flatten()
                    .map(|connection| connection.target)
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn number(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    let text = format!("{rounded:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Graphics by number, as a sentence lists them: `#1, #2 and #3`.
fn listed(ids: &[i64]) -> String {
    let names: Vec<String> = ids.iter().map(|id| format!("#{id}")).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

fn is_label(graphic: &Graphic) -> bool {
    graphic
        .as_shape()
        .is_some_and(|shape| shape.label_of.is_some())
}

/// Whether a shape's fill hides what is behind it.
fn opaque(graphic: &Graphic) -> bool {
    let fill = &graphic.style.fill;
    fill.draws && fill.color.as_ref().is_none_or(|color| color.alpha >= 0.95)
}

/// The part two rectangles share, if any.
fn shared(a: &Rect, b: &Rect) -> Option<Rect> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let width = a.max_x().min(b.max_x()) - x;
    let height = a.max_y().min(b.max_y()) - y;
    (width > 0.0 && height > 0.0).then(|| Rect::new(x, y, width, height))
}

/// What two shapes share of the canvas by their outlines as they are
/// drawn, turned and mirrored.
enum Shared {
    /// Nothing.
    Apart,
    /// One lies wholly within the other.
    Within,
    /// So much: the box round what they share.
    Part(Rect),
}

/// What two shapes share by their outlines, worked out over `part`, the
/// rectangle where the boxes round them meet: a grid of points across it,
/// each counted inside or outside each outline. A grid of 48 each way is
/// well under a point apart for shapes of the usual sizes, and what it
/// misses is a sliver that no one would call an overlap.
fn shared_outlines(scene: &Scene<'_>, a: &Solid<'_>, b: &Solid<'_>, part: &Rect) -> Shared {
    const STEPS: usize = 48;
    let drawn = |solid: &Solid<'_>| -> Option<kurbo::BezPath> {
        let shape = solid.graphic.as_shape()?;
        let frame = Frame::of(solid.graphic)?;
        let fill = outline(
            shape,
            solid.graphic.style.stroke.corner_radius,
            Some(scene.canvas),
        )
        .fill;
        Some(frame.to_canvas() * fill)
    };
    let (Some(first), Some(second)) = (drawn(a), drawn(b)) else {
        return Shared::Apart;
    };
    let (mut in_first, mut in_second, mut in_both) = (0usize, 0usize, 0usize);
    let mut both: Option<kurbo::Rect> = None;
    let step = (part.width / STEPS as f64, part.height / STEPS as f64);
    for row in 0..STEPS {
        for column in 0..STEPS {
            // The middle of each cell of the grid.
            let point = kurbo::Point::new(
                part.x + (column as f64 + 0.5) * step.0,
                part.y + (row as f64 + 0.5) * step.1,
            );
            let one = kurbo::Shape::contains(&first, point);
            let other = kurbo::Shape::contains(&second, point);
            in_first += usize::from(one);
            in_second += usize::from(other);
            if one && other {
                in_both += 1;
                let cell = kurbo::Rect::from_center_size(point, step);
                both = Some(both.map_or(cell, |both| both.union(cell)));
            }
        }
    }
    let Some(both) = both else {
        return Shared::Apart;
    };
    // Wholly within: every point of one that the grid saw is in the other,
    // and the grid saw all of it, its box being inside where they meet.
    let first_within = in_both == in_first && holds(part, &a.extent);
    let second_within = in_both == in_second && holds(part, &b.extent);
    if first_within || second_within {
        return Shared::Within;
    }
    Shared::Part(Rect::new(both.x0, both.y0, both.width(), both.height()))
}

/// Whether one rectangle holds another, give or take half a point.
fn holds(outer: &Rect, inner: &Rect) -> bool {
    const SLACK: f64 = 0.5;
    inner.x >= outer.x - SLACK
        && inner.y >= outer.y - SLACK
        && inner.max_x() <= outer.max_x() + SLACK
        && inner.max_y() <= outer.max_y() + SLACK
}

fn inside(rect: &Rect, point: Point, margin: f64) -> bool {
    point.x > rect.x + margin
        && point.x < rect.max_x() - margin
        && point.y > rect.y + margin
        && point.y < rect.max_y() - margin
}

/// How far a point is from a rectangle: nought inside it.
fn distance(rect: &Rect, point: Point) -> f64 {
    let dx = (rect.x - point.x).max(0.0).max(point.x - rect.max_x());
    let dy = (rect.y - point.y).max(0.0).max(point.y - rect.max_y());
    dx.hypot(dy)
}

/// A path as straight pieces.
fn pieces(path: &kurbo::BezPath) -> Vec<kurbo::Line> {
    let mut lines = Vec::new();
    let mut start = Point::ZERO;
    let mut last = Point::ZERO;
    kurbo::flatten(path, 0.25, |element| match element {
        kurbo::PathEl::MoveTo(point) => {
            start = point;
            last = point;
        }
        kurbo::PathEl::LineTo(point) => {
            lines.push(kurbo::Line::new(last, point));
            last = point;
        }
        kurbo::PathEl::ClosePath => {
            if last != start {
                lines.push(kurbo::Line::new(last, start));
            }
            last = start;
        }
        _ => {}
    });
    lines
}

/// Where two straight pieces cross, if they do.
fn meeting(a: kurbo::Line, b: kurbo::Line) -> Option<Point> {
    let (along_a, along_b) = (a.p1 - a.p0, b.p1 - b.p0);
    let denominator = along_a.cross(along_b);
    if denominator.abs() < 1e-9 {
        return None;
    }
    let between = b.p0 - a.p0;
    let t = between.cross(along_b) / denominator;
    let u = between.cross(along_a) / denominator;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a.p0 + along_a * t)
}

/// Collects findings for one check, and stops at the most that are given.
struct Found<'a> {
    check: &'static Check,
    all: &'a mut Vec<Finding>,
    count: usize,
}

impl<'a> Found<'a> {
    fn new(name: &str, all: &'a mut Vec<Finding>) -> Self {
        let check = CHECKS
            .iter()
            .find(|check| check.name == name)
            .expect("every check that is run is in the table");
        Self {
            check,
            all,
            count: 0,
        }
    }

    fn add(&mut self, graphics: Vec<i64>, message: String, fix: Option<Vec<String>>) {
        self.add_about(graphics, message, None, fix);
    }

    fn add_about(
        &mut self,
        mut graphics: Vec<i64>,
        message: String,
        subject: Option<String>,
        fix: Option<Vec<String>>,
    ) {
        self.count += 1;
        if self.count <= MOST {
            graphics.truncate(MOST);
            self.all.push(Finding {
                check: self.check.name,
                severity: self.check.severity,
                graphics,
                message,
                subject,
                fix,
            });
        }
    }
}

impl Drop for Found<'_> {
    fn drop(&mut self) {
        if self.count > MOST {
            self.all.push(Finding {
                check: self.check.name,
                severity: self.check.severity,
                graphics: Vec::new(),
                message: format!("and {} more of the same kind", self.count - MOST),
                subject: None,
                fix: None,
            });
        }
    }
}

/// How many times a shape is made bigger for its words before that is
/// given up: each time it grows by what the last measuring found lacking,
/// which is not always enough at once, the words wrapping anew.
const GROWTHS: usize = 4;

/// The bounds a shape must have for its words to fit in it, grown about
/// its middle and in its own proportions by the least that will do, to
/// whole points: `None` if they fit as it is, or it has none, or it is no
/// shape. It is what
/// `text-overflow` would find and its fix would give, asked of one shape
/// by itself: for a shape just given another outline in the same frame
/// ([`crate::session::Command::Replace`]), which may hold fewer words
/// than the old one did.
pub fn fitting_words(canvas: &Canvas, id: i64, fonts: &mut Fonts) -> Option<Rect> {
    let graphic = canvas.find(id)?;
    let was = graphic.as_shape()?.bounds;
    // The shape alone on the canvas, so that nothing else is measured.
    let mut alone = canvas.clone();
    for layer in &mut alone.layers {
        let layer = std::sync::Arc::make_mut(layer);
        layer.graphics.clear();
        layer.visible = true;
    }
    std::sync::Arc::make_mut(alone.layers.first_mut()?)
        .graphics
        .push(std::sync::Arc::new(graphic.clone()));
    let mut now = was;
    for _ in 0..GROWTHS {
        let found = check(&alone, Some(fonts));
        let Some(fix) = found
            .iter()
            .find(|finding| finding.check == "text-overflow" && finding.graphics == [id])
            .and_then(|finding| finding.fix.as_ref())
        else {
            break;
        };
        let side = |name: &str| {
            fix.iter()
                .filter_map(|word| word.strip_prefix(name)?.strip_prefix('='))
                .find_map(|value| value.parse::<f64>().ok())
        };
        // In its own proportions: by as many times as the side that
        // lacks most must grow, both sides alike, to whole points.
        let times = [(side("width"), now.width), (side("height"), now.height)]
            .into_iter()
            .filter_map(|(want, have)| Some(want? / have).filter(|times| times.is_finite()))
            .fold(1.0_f64, f64::max);
        let (width, height) = if times > 1.0 {
            ((now.width * times).ceil(), (now.height * times).ceil())
        } else {
            (now.width, now.height)
        };
        if (width, height) == (now.width, now.height) {
            break;
        }
        let middle = now.center();
        now = Rect::new(
            middle.x - width / 2.0,
            middle.y - height / 2.0,
            width,
            height,
        );
        alone.modify(id, |graphic| {
            if let diagrand_model::GraphicKind::Shape(shape) = &mut graphic.kind {
                shape.bounds = now;
            }
        });
    }
    (now != was).then_some(now)
}

/// Looks a canvas over. Findings come in the order of [`CHECKS`], and
/// within a check in the order the graphics are painted. Only layers that
/// are showing are looked at.
///
/// With `fonts`, text is measured too. Without, the checks that need fonts
/// are left out.
pub fn check(canvas: &Canvas, fonts: Option<&mut Fonts>) -> Vec<Finding> {
    let scene = Scene::of(canvas);
    let mut all = Vec::new();
    let font_missing = fonts.map(|fonts| text(&scene, fonts, &mut all));
    low_contrast(&scene, &mut all);
    overlap(&scene, &mut all);
    covered(&scene, &mut all);
    line_through_shape(&scene, &mut all);
    hidden_line(&scene, &mut all);
    doubled_line(&scene, &mut all);
    loose_end(&scene, &mut all);
    stray_label(&scene, &mut all);
    label_overlap(&scene, &mut all);
    off_canvas(&scene, &mut all);
    dangling(&scene, &mut all);
    duplicate_id(&scene, &mut all);
    duplicate_name(&scene, &mut all);
    crossing(&scene, &mut all);
    near_miss(&scene, &mut all);
    uneven_gaps(&scene, &mut all);
    odd_size(&scene, &mut all);
    small_text(&scene, &mut all);
    invisible(&scene, &mut all);
    all.extend(font_missing.unwrap_or_default());
    all
}

/// Measures the text of every shape. Adds what does not fit to `all`, and
/// returns what is to be said of fonts the machine lacks.
///
/// Only text in a shape that shows an edge is asked to fit: text standing
/// alone has nothing to run out of. Text that makes its shape grow, or that
/// follows its outline, is left alone too.
fn text(scene: &Scene<'_>, fonts: &mut Fonts, all: &mut Vec<Finding>) -> Vec<Finding> {
    // Each font asked for and not found: what was used, and by whom.
    let mut lacking: BTreeMap<String, (String, Vec<i64>)> = BTreeMap::new();
    {
        let mut found = Found::new("text-overflow", all);
        let labels = scene.labels.iter().map(|label| label.graphic);
        for graphic in scene.solids.iter().map(|solid| solid.graphic).chain(labels) {
            let Some(shape) = graphic.as_shape() else {
                continue;
            };
            let Some(source) = shape.text.rtf.as_deref() else {
                continue;
            };
            let rich = rtf::read_shared(source);
            if rich.attributed.text.trim().is_empty() {
                continue;
            }
            let area = outline(
                shape,
                graphic.style.stroke.corner_radius,
                Some(scene.canvas),
            )
            .text_area;
            let Setting { mut options, .. } = setting(graphic, shape, &area);
            // An equation is measured as it is drawn, and does not wrap;
            // the font its words name is not used.
            let (width, height, substituted) = match crate::create::equation_of(graphic, shape) {
                Some(equation) => {
                    options.max_width = None;
                    (equation.width, equation.height(), false)
                }
                None => {
                    let layout = fonts.measure(source, &rich.attributed, &options);
                    for substitution in &layout.substitutions {
                        lacking
                            .entry(substitution.requested.clone())
                            .or_insert_with(|| (substitution.family.clone(), Vec::new()))
                            .1
                            .push(graphic.id);
                    }
                    (
                        layout.width,
                        layout.height,
                        !layout.substitutions.is_empty(),
                    )
                }
            };

            let edged = graphic.style.fill.draws || graphic.style.stroke.draws;
            let sized_by_hand = matches!(
                shape.text_fit,
                TextFit::Overflow | TextFit::Clip | TextFit::Other { .. }
            );
            if is_label(graphic) || !edged || !sized_by_hand {
                continue;
            }
            // The room it has is the text area. Padding is room the text
            // is asked to leave, and text that runs into it is cramped but
            // still inside its shape; what counts is passing the edge.
            // Text set against one side starts a padding in from it.
            let centred = matches!(
                shape.text.alignment,
                Alignment::Center | Alignment::Other(_)
            );
            let middle = matches!(
                shape.text_placement,
                VerticalPlacement::Middle | VerticalPlacement::Other(_)
            );
            let room_across = if centred {
                area.width
            } else {
                area.width - shape.text.side_padding.max(0.0)
            };
            let room_down = if middle {
                area.height
            } else {
                area.height - shape.text.vertical_padding.max(0.0)
            };
            let wide = width - room_across;
            let tall = height - room_down;
            if wide <= SLACK && tall <= SLACK {
                continue;
            }

            // The size that would hold it, padding and all. The text area
            // is a share of the shape, so the shape must grow by more than
            // the text lacks.
            let bounds = shape.bounds;
            let share = |part: f64, whole: f64| {
                if part > 0.0 && whole > 0.0 {
                    part / whole
                } else {
                    1.0
                }
            };
            let across = share(area.width, bounds.width);
            let down = share(area.height, bounds.height);
            let padding_across = 2.0 * shape.text.side_padding.max(0.0);
            let padding_down = 2.0 * shape.text.vertical_padding.max(0.0);
            let mut words = vec!["set".to_owned(), format!("#{}", graphic.id)];
            if options.max_width.is_some() && bounds.width > 0.0 && bounds.height > 0.0 {
                // Text that wraps fits a box of any shape that is big
                // enough. The one offered keeps the proportions the shape
                // has: the smallest such that holds the text.
                let mut holds = |times: f64| {
                    let room = (
                        (bounds.width * times * across - padding_across).max(0.0),
                        (bounds.height * times * down - padding_down).max(0.0),
                    );
                    options.max_width = Some(room.0);
                    let set = fonts.layout(&rich.attributed, &options);
                    set.width <= room.0 + 0.01 && set.height <= room.1 + 0.01
                };
                let mut enough = 2.0;
                while enough < 256.0 && !holds(enough) {
                    enough *= 2.0;
                }
                let mut short = enough / 2.0;
                for _ in 0..12 {
                    let middle = (short + enough) / 2.0;
                    if holds(middle) {
                        enough = middle;
                    } else {
                        short = middle;
                    }
                }
                let width = (bounds.width * enough + 0.5).ceil();
                let height = (bounds.height * enough + 0.5).ceil();
                words.push(format!("width={}", number(width)));
                words.push(format!("height={}", number(height)));
            } else {
                // Text that does not wrap needs what it needs, each way.
                if wide > SLACK {
                    let width = ((width + padding_across) / across + 0.5).ceil();
                    words.push(format!("width={}", number(width)));
                }
                if tall > SLACK {
                    let height = ((height + padding_down) / down + 0.5).ceil();
                    words.push(format!("height={}", number(height)));
                }
            }

            let mut message = format!(
                "the text of #{} needs {}×{}, and its shape has room for {}×{}",
                graphic.id,
                number(width),
                number(height),
                number(room_across.max(0.0)),
                number(room_down.max(0.0))
            );
            if shape.text_fit == TextFit::Clip {
                message.push_str("; what does not fit is cut off");
            }
            if substituted {
                message.push_str("; measured in a font other than the one it asks for");
            }
            found.add(vec![graphic.id], message, Some(words));
        }
    }

    let mut findings = Vec::new();
    let mut found = Found::new("font-missing", &mut findings);
    for (requested, (family, ids)) in lacking {
        let who = if ids.len() == 1 {
            "1 object asks".to_owned()
        } else {
            format!("{} objects ask", ids.len())
        };
        found.add_about(
            ids,
            format!(
                "this machine lacks this font; {who} for it, and their text is measured and \
                 drawn in {family:?}"
            ),
            Some(requested),
            None,
        );
    }
    drop(found);
    findings
}

fn overlap(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("overlap", all);
    for (index, a) in scene.solids.iter().enumerate() {
        for b in &scene.solids[index + 1..] {
            if a.top == b.top {
                // In one group: put together on purpose.
                continue;
            }
            let Some(part) = shared(&a.extent, &b.extent) else {
                continue;
            };
            // A shape turned or mirrored is judged by its outline, not by
            // the upright box round it, which reaches well beyond it (an
            // ellipse turned 45° was said to overlap what its outline did
            // not reach, 4 December 2026).
            let part = if a.upright && b.upright {
                // One wholly inside the other is a box with something in
                // it, which is how diagrams are drawn. (If the box is in
                // front and filled, that is `covered`.)
                if holds(&a.extent, &b.extent) || holds(&b.extent, &a.extent) {
                    continue;
                }
                part
            } else {
                match shared_outlines(scene, a, b, &part) {
                    Shared::Part(part) => part,
                    Shared::Within | Shared::Apart => continue,
                }
            };
            if part.width <= 1.0 || part.height <= 1.0 {
                continue;
            }
            found.add(
                vec![a.graphic.id, b.graphic.id],
                format!(
                    "#{} and #{} overlap by {}×{}",
                    a.graphic.id,
                    b.graphic.id,
                    number(part.width),
                    number(part.height)
                ),
                None,
            );
        }
    }
}

fn covered(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("covered", all);
    for (index, behind) in scene.solids.iter().enumerate() {
        let corners = [
            Point::new(behind.extent.x, behind.extent.y),
            Point::new(behind.extent.max_x(), behind.extent.y),
            Point::new(behind.extent.x, behind.extent.max_y()),
            Point::new(behind.extent.max_x(), behind.extent.max_y()),
        ];
        let cover = scene.solids[index + 1..].iter().find(|front| {
            if front.top == behind.top
                || !front.upright
                || !opaque(front.graphic)
                || !holds(&front.extent, &behind.extent)
            {
                return false;
            }
            // Inside the box is not enough: a circle does not cover the
            // corners of its box.
            let Some(shape) = front.graphic.as_shape() else {
                return false;
            };
            let fill = outline(
                shape,
                front.graphic.style.stroke.corner_radius,
                Some(scene.canvas),
            )
            .fill;
            let center = front.extent.center();
            corners.iter().all(|corner| {
                // A hair toward the middle, so that a corner on the very
                // edge counts as covered.
                let point = *corner + (center - *corner) * 0.001;
                kurbo::Shape::contains(&fill, point)
            })
        });
        if let Some(front) = cover {
            found.add(
                vec![behind.graphic.id, front.graphic.id],
                format!(
                    "#{} is wholly behind #{}, which is filled",
                    behind.graphic.id, front.graphic.id
                ),
                Some(vec![
                    "order".to_owned(),
                    format!("#{}", behind.graphic.id),
                    "--front".to_owned(),
                ]),
            );
        }
    }
}

fn line_through_shape(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("line-through-shape", all);
    for (line, routed) in &scene.lines {
        let Some(routed) = routed else {
            continue;
        };
        let attached = scene.ends_of(line.id);
        let attached_tops: Vec<i64> = attached
            .iter()
            .map(|id| scene.top_of(*id).unwrap_or(*id))
            .collect();
        // Points along what shows of the line, a couple of points apart.
        let mut points = Vec::new();
        for segment in routed.path.segments() {
            let length = segment.arclen(0.1);
            let steps = (length / 2.0).ceil().max(1.0) as usize;
            for step in 0..=steps {
                points.push(segment.eval(step as f64 / steps as f64));
            }
        }
        let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else {
            continue;
        };
        // The box round the line's points: a shape it does not reach holds
        // none of them, and is passed over without trying each (a canvas of
        // thousands of lines and shapes took most of a second, 4 December
        // 2026).
        let (low, high) = points.iter().fold((first, first), |(low, high), point| {
            (
                Point::new(low.x.min(point.x), low.y.min(point.y)),
                Point::new(high.x.max(point.x), high.y.max(point.y)),
            )
        });
        for solid in &scene.solids {
            let extent = &solid.extent;
            if high.x <= extent.x
                || low.x >= extent.max_x()
                || high.y <= extent.y
                || low.y >= extent.max_y()
            {
                continue;
            }
            let id = solid.graphic.id;
            if attached.contains(&id) || attached_tops.contains(&solid.top) {
                continue;
            }
            // A shape that holds an end of the line holds what the line
            // joins: a box around part of the diagram.
            if inside(&solid.extent, first, 0.0) || inside(&solid.extent, last, 0.0) {
                continue;
            }
            if points
                .iter()
                .any(|point| inside(&solid.extent, *point, INSIDE))
            {
                found.add(
                    vec![line.id, id],
                    format!("line #{} runs through #{id}", line.id),
                    None,
                );
            }
        }
    }
}

fn hidden_line(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("hidden-line", all);
    for (line, routed) in &scene.lines {
        let shows = routed
            .as_ref()
            .is_some_and(|routed| routed.between.segments().next().is_some());
        if !shows {
            let why = match line.as_line() {
                Some(inner) if inner.tail.is_some() && inner.head.is_some() => {
                    "the shapes it joins overlap or touch"
                }
                _ => "it has no length",
            };
            found.add(
                vec![line.id],
                format!("nothing of line #{} shows: {why}", line.id),
                None,
            );
        }
    }
}

fn loose_end(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("loose-end", all);
    for (line, _) in &scene.lines {
        let Some(inner) = line.as_line() else {
            continue;
        };
        let ends = [
            ("tail", inner.tail.is_none(), inner.points.first()),
            ("head", inner.head.is_none(), inner.points.last()),
        ];
        for (which, free, point) in ends {
            let Some(point) = point.filter(|_| free) else {
                continue;
            };
            // The nearest shape within reach, if any.
            let near = scene
                .solids
                .iter()
                .map(|solid| (distance(&solid.extent, *point), solid))
                .filter(|(distance, _)| *distance <= REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((distance, solid)) = near {
                let how = if distance == 0.0 {
                    "inside".to_owned()
                } else {
                    format!("{} from", number(distance))
                };
                found.add(
                    vec![line.id, solid.graphic.id],
                    format!(
                        "the {which} of line #{} ends {how} #{} but is not attached to it",
                        line.id, solid.graphic.id
                    ),
                    None,
                );
            }
        }
    }
}

fn stray_label(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("stray-label", all);
    for label in &scene.labels {
        let message = if label.off_line > ASTRAY {
            format!(
                "label #{} is drawn {} away from line #{}",
                label.graphic.id,
                number(label.off_line),
                label.line
            )
        } else if label.astray > MISPLACED {
            format!(
                "label #{} is drawn {} along line #{} from where it belongs",
                label.graphic.id,
                number(label.astray),
                label.line
            )
        } else {
            continue;
        };
        found.add(vec![label.graphic.id, label.line], message, None);
    }
}

fn label_overlap(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("label-overlap", all);
    let over = |a: &Rect, b: &Rect| {
        shared(a, b).is_some_and(|part| part.width > OVER && part.height > OVER)
    };
    for (index, label) in scene.labels.iter().enumerate() {
        let ends = scene.ends_of(label.line);
        for solid in &scene.solids {
            if !over(&label.seen, &solid.extent) {
                continue;
            }
            // A shape that holds the whole label is a box around that part
            // of the diagram, unless it is one the line joins.
            if holds(&solid.extent, &label.drawn) && !ends.contains(&solid.graphic.id) {
                continue;
            }
            found.add(
                vec![label.graphic.id, solid.graphic.id],
                format!(
                    "label #{} of line #{} lies over #{}",
                    label.graphic.id, label.line, solid.graphic.id
                ),
                None,
            );
        }
        for other in &scene.labels[index + 1..] {
            if over(&label.seen, &other.seen) {
                found.add(
                    vec![label.graphic.id, other.graphic.id],
                    format!(
                        "labels #{} and #{} lie over each other",
                        label.graphic.id, other.graphic.id
                    ),
                    None,
                );
            }
        }
    }
}

fn off_canvas(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let (CanvasSizing::Fixed, Some(size)) = (scene.canvas.sizing(), scene.canvas.size) else {
        return;
    };
    let mut found = Found::new("off-canvas", all);
    for top in &scene.tops {
        let Some(bounds) = top.bounds() else {
            continue;
        };
        let over = [
            ("left", -bounds.x),
            ("top", -bounds.y),
            ("right", bounds.max_x() - size.width),
            ("bottom", bounds.max_y() - size.height),
        ];
        let sides: Vec<String> = over
            .iter()
            .filter(|(_, by)| *by > 0.5)
            .map(|(side, by)| format!("{} past the {side}", number(*by)))
            .collect();
        if sides.is_empty() {
            continue;
        }
        // Moving it back in is a fix when it would fit.
        let fits = bounds.width <= size.width && bounds.height <= size.height;
        let fix = (fits && top.as_line().is_none()).then(|| {
            let x = bounds.x.clamp(0.0, size.width - bounds.width);
            let y = bounds.y.clamp(0.0, size.height - bounds.height);
            vec![
                "move".to_owned(),
                format!("#{}", top.id),
                "--to".to_owned(),
                format!("{},{}", number(x), number(y)),
            ]
        });
        found.add(
            vec![top.id],
            format!(
                "#{} reaches beyond the canvas ({}×{}): {}",
                top.id,
                number(size.width),
                number(size.height),
                sides.join(", ")
            ),
            fix,
        );
    }
}

fn dangling(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("dangling", all);
    for (line, _) in &scene.lines {
        let Some(inner) = line.as_line() else {
            continue;
        };
        for (which, connection) in [("tail", &inner.tail), ("head", &inner.head)] {
            if let Some(connection) = connection
                && scene.canvas.find(connection.target).is_none()
            {
                found.add(
                    vec![line.id],
                    format!(
                        "the {which} of line #{} is attached to #{}, and the canvas has no such \
                         object",
                        line.id, connection.target
                    ),
                    None,
                );
            }
        }
    }
    for label in &scene.orphans {
        let line = label
            .as_shape()
            .and_then(|shape| shape.label_of.as_ref())
            .map_or(0, |label| label.line);
        found.add(
            vec![label.id],
            format!(
                "#{} is a label of line #{line}, and the canvas has no such line",
                label.id
            ),
            Some(vec!["delete".to_owned(), format!("#{}", label.id)]),
        );
    }
}

fn duplicate_id(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("duplicate-id", all);
    let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
    scene.canvas.walk(|graphic, _| {
        *counts.entry(graphic.id).or_default() += 1;
    });
    for (id, count) in counts {
        if count > 1 {
            found.add(
                vec![id],
                format!("{count} objects are numbered #{id}, so no command can tell them apart"),
                None,
            );
        }
    }
}

fn duplicate_name(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("duplicate-name", all);
    let mut named: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
    scene.canvas.walk(|graphic, _| {
        if let Some(name) = graphic.name.as_deref() {
            named.entry(name).or_default().push(graphic.id);
        }
    });
    for (name, ids) in named {
        if ids.len() < 2 {
            continue;
        }
        let message = if ids.len() == 2 {
            format!("{} both have this name, so it finds neither", listed(&ids))
        } else {
            let shown = &ids[..ids.len().min(MOST)];
            format!(
                "{} objects have this name, so it finds none of them: {}{}",
                ids.len(),
                listed(shown),
                if shown.len() < ids.len() { " …" } else { "" }
            )
        };
        let fix = vec![
            "set".to_owned(),
            format!("#{}", ids[1]),
            format!("name={name}-{}", ids[1]),
        ];
        found.add_about(ids, message, Some(name.to_owned()), Some(fix));
    }
}

fn crossing(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("crossing", all);
    // What shows of each line, as straight pieces, with its two ends.
    let drawn: Vec<(i64, Vec<kurbo::Line>, kurbo::Rect)> = scene
        .lines
        .iter()
        .filter_map(|(line, routed)| {
            let path = &routed.as_ref()?.path;
            let pieces = pieces(path);
            (!pieces.is_empty()).then(|| (line.id, pieces, kurbo::Shape::bounding_box(path)))
        })
        .collect();
    // Lines that meet at their ends are joined there, not crossing.
    const END: f64 = 2.0;
    let at_an_end = |pieces: &[kurbo::Line], point: Point| {
        let first = pieces.first().map(|piece| piece.p0);
        let last = pieces.last().map(|piece| piece.p1);
        [first, last]
            .into_iter()
            .flatten()
            .any(|end| end.distance(point) <= END)
    };
    for (index, (a, a_pieces, a_box)) in drawn.iter().enumerate() {
        for (b, b_pieces, b_box) in &drawn[index + 1..] {
            let apart = a_box.x1 < b_box.x0
                || b_box.x1 < a_box.x0
                || a_box.y1 < b_box.y0
                || b_box.y1 < a_box.y0;
            if apart {
                continue;
            }
            let mut places: Vec<Point> = Vec::new();
            for a_piece in a_pieces {
                for b_piece in b_pieces {
                    if let Some(point) = meeting(*a_piece, *b_piece)
                        && !at_an_end(a_pieces, point)
                        && !at_an_end(b_pieces, point)
                        && !places.iter().any(|place| place.distance(point) < 0.5)
                    {
                        places.push(point);
                    }
                }
            }
            if let Some(place) = places.first() {
                let times = match places.len() {
                    1 => String::new(),
                    more => format!(" {more} times, first"),
                };
                found.add(
                    vec![*a, *b],
                    format!(
                        "lines #{a} and #{b} cross{times} at ({}, {})",
                        number(place.x),
                        number(place.y)
                    ),
                    None,
                );
            }
        }
    }
}

/// How far two lines must lie on one another to be taken for one, in
/// points: more than an arrowhead is long, so that lines which only meet
/// at a shape are not caught.
const DOUBLED: f64 = 12.0;

/// How far apart two lines may be and still be on one another: less than
/// can be seen between them.
const ON_TOP: f64 = 0.75;

fn doubled_line(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("doubled-line", all);
    let drawn: Vec<(i64, Vec<kurbo::Line>, kurbo::Rect)> = scene
        .lines
        .iter()
        .filter_map(|(line, routed)| {
            let path = &routed.as_ref()?.path;
            let pieces = pieces(path);
            (!pieces.is_empty()).then(|| (line.id, pieces, kurbo::Shape::bounding_box(path)))
        })
        .collect();
    // How much of one straight piece lies on another, and the middle of
    // that much.
    let shared = |a: kurbo::Line, b: kurbo::Line| -> Option<(f64, Point)> {
        let along = a.p1 - a.p0;
        let length = along.hypot();
        if length < 1e-6 {
            return None;
        }
        let unit = along / length;
        let off = |point: Point| (point - a.p0).cross(unit).abs();
        if off(b.p0) > ON_TOP || off(b.p1) > ON_TOP {
            return None;
        }
        let place = |point: Point| (point - a.p0).dot(unit);
        let (low, high) = (place(b.p0).min(place(b.p1)), place(b.p0).max(place(b.p1)));
        let (from, to) = (low.max(0.0), high.min(length));
        (to > from).then(|| (to - from, a.p0 + unit * ((from + to) / 2.0)))
    };
    for (index, (a, a_pieces, a_box)) in drawn.iter().enumerate() {
        for (b, b_pieces, b_box) in &drawn[index + 1..] {
            let apart = a_box.x1 + ON_TOP < b_box.x0
                || b_box.x1 + ON_TOP < a_box.x0
                || a_box.y1 + ON_TOP < b_box.y0
                || b_box.y1 + ON_TOP < a_box.y0;
            if apart {
                continue;
            }
            let mut together = 0.0;
            let mut longest: Option<(f64, Point, kurbo::Line)> = None;
            for a_piece in a_pieces {
                for b_piece in b_pieces {
                    if let Some((length, middle)) = shared(*a_piece, *b_piece) {
                        together += length;
                        if longest.is_none_or(|(most, ..)| length > most) {
                            longest = Some((length, middle, *a_piece));
                        }
                    }
                }
            }
            let Some((_, middle, piece)) = longest.filter(|_| together >= DOUBLED) else {
                continue;
            };
            // To part them, the second is bent out to one side of where
            // they run together, as far as a label is tall and more.
            let along = piece.p1 - piece.p0;
            let aside = kurbo::Vec2::new(-along.y, along.x) / along.hypot().max(1e-6) * 40.0;
            let by_way_of = middle + aside;
            found.add(
                vec![*b, *a],
                format!(
                    "lines #{a} and #{b} lie on one another for {} points, and read as one \
                     line",
                    number(together)
                ),
                Some(vec![
                    "bend".into(),
                    format!("#{b}"),
                    "--via".into(),
                    format!("{},{}", number(by_way_of.x), number(by_way_of.y)),
                ]),
            );
        }
    }
}

fn near_miss(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("near-miss", all);
    let placed: Vec<(&Graphic, Rect)> = scene
        .tops
        .iter()
        .filter(|top| top.as_line().is_none())
        .filter_map(|top| Some((*top, top.bounds()?)))
        .collect();
    for (index, (a, a_bounds)) in placed.iter().enumerate() {
        for (b, b_bounds) in &placed[index + 1..] {
            let axes = [
                (
                    "x",
                    ["left edges", "middles", "right edges"],
                    (a_bounds.x, a_bounds.max_x()),
                    (b_bounds.x, b_bounds.max_x()),
                ),
                (
                    "y",
                    ["tops", "middles", "bottoms"],
                    (a_bounds.y, a_bounds.max_y()),
                    (b_bounds.y, b_bounds.max_y()),
                ),
            ];
            for (axis, names, (a_low, a_high), (b_low, b_high)) in axes {
                // How far b is from a, by each thing that could line up.
                let apart = [
                    b_low - a_low,
                    (b_low + b_high) / 2.0 - (a_low + a_high) / 2.0,
                    b_high - a_high,
                ];
                // Lined up one way, they are lined up.
                if apart.iter().any(|by| by.abs() <= 0.01) {
                    continue;
                }
                let Some((what, by)) = names
                    .into_iter()
                    .zip(apart)
                    .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                else {
                    continue;
                };
                if by.abs() > NEAR {
                    continue;
                }
                let on = if what == "middles" {
                    format!(" on {axis}")
                } else {
                    String::new()
                };
                found.add(
                    vec![b.id, a.id],
                    format!(
                        "the {what} of #{} and #{} are {} apart{on}; they were probably meant \
                         to line up",
                        a.id,
                        b.id,
                        number(by.abs())
                    ),
                    Some(vec![
                        "set".to_owned(),
                        format!("#{}", b.id),
                        format!("{axis}={}", number(b_low - by)),
                    ]),
                );
            }
        }
    }
}

// A shape with no lines to or from it is no finding (the owner's word, 5
// December 2026: "it is not uncommon to have shapes with no lines to or
// from them"). There was a check for it, `isolated`, until that day;
// `diagrand graph` still says which shapes are unconnected, as a fact
// about the graph.

/// How unlike two gaps in a row may be and still look meant to be the
/// same: a tenth of the gaps themselves, or four points where that is
/// less. Further apart than that, they were meant to differ.
fn nearly_even(least: f64, most: f64) -> bool {
    let spread = most - least;
    spread > 0.5 && spread <= ((least + most) / 20.0).max(4.0)
}

fn uneven_gaps(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("uneven-gaps", all);
    let placed: Vec<(i64, Rect)> = scene
        .tops
        .iter()
        .filter(|top| top.as_line().is_none())
        .filter_map(|top| Some((top.id, top.bounds()?)))
        .collect();
    // Across, shapes whose middles are level; down, those whose middles
    // are one above another. (`across`: along x.)
    for across in [true, false] {
        let along = |bounds: &Rect| {
            if across {
                (bounds.x, bounds.max_x())
            } else {
                (bounds.y, bounds.max_y())
            }
        };
        let level = |bounds: &Rect| {
            if across {
                bounds.y + bounds.height / 2.0
            } else {
                bounds.x + bounds.width / 2.0
            }
        };
        let mut left: Vec<&(i64, Rect)> = placed.iter().collect();
        left.sort_by(|a, b| level(&a.1).total_cmp(&level(&b.1)));
        // Runs of shapes on one level.
        let mut from = 0;
        while from < left.len() {
            let mut to = from + 1;
            while to < left.len() && (level(&left[to].1) - level(&left[from].1)).abs() <= 0.01 {
                to += 1;
            }
            let mut row: Vec<&(i64, Rect)> = left[from..to].to_vec();
            from = to;
            if row.len() < 3 {
                continue;
            }
            row.sort_by(|a, b| along(&a.1).0.total_cmp(&along(&b.1).0));
            let gaps: Vec<f64> = row
                .windows(2)
                .map(|pair| along(&pair[1].1).0 - along(&pair[0].1).1)
                .collect();
            // Shapes that touch or overlap are another matter.
            if gaps.iter().any(|gap| *gap <= 0.0) {
                continue;
            }
            let least = gaps.iter().copied().fold(f64::INFINITY, f64::min);
            let most = gaps.iter().copied().fold(0.0, f64::max);
            if !nearly_even(least, most) {
                continue;
            }
            let ids: Vec<i64> = row.iter().map(|(id, _)| *id).collect();
            let mut fix = vec!["distribute".to_owned()];
            fix.extend(ids.iter().map(|id| format!("#{id}")));
            fix.push(if across { "--across" } else { "--down" }.to_owned());
            found.add(
                ids.clone(),
                format!(
                    "{} are in a {} with gaps from {} to {}; they were probably meant to be \
                     evenly spaced",
                    listed(&ids),
                    if across { "row" } else { "column" },
                    number(least),
                    number(most)
                ),
                Some(fix),
            );
        }
    }
}

fn odd_size(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("odd-size", all);
    // Shapes that stand by themselves, by their outline.
    let mut kinds: BTreeMap<&str, Vec<(i64, f64, f64)>> = BTreeMap::new();
    for top in &scene.tops {
        if let (Some(shape), Some(bounds)) = (top.as_shape(), top.bounds())
            && shape.image.is_none()
        {
            kinds.entry(shape.shape.as_str()).or_default().push((
                top.id,
                bounds.width,
                bounds.height,
            ));
        }
    }
    for like in kinds.values() {
        // The size most of them are, if three or more are exactly it.
        let mut sizes: Vec<((f64, f64), usize)> = Vec::new();
        for (_, width, height) in like {
            match sizes
                .iter_mut()
                .find(|(size, _)| (size.0 - width).abs() < 0.01 && (size.1 - height).abs() < 0.01)
            {
                Some((_, times)) => *times += 1,
                None => sizes.push(((*width, *height), 1)),
            }
        }
        let Some(((width, height), times)) = sizes
            .into_iter()
            .max_by_key(|(_, times)| *times)
            .filter(|(_, times)| *times >= 3)
        else {
            continue;
        };
        // Near enough that it was surely meant to be the same: within a
        // tenth each way, or six points.
        let near = |own: f64, usual: f64| (own - usual).abs() <= (usual / 10.0).max(6.0);
        for (id, own_width, own_height) in like {
            let same = (own_width - width).abs() < 0.01 && (own_height - height).abs() < 0.01;
            if same || !near(*own_width, width) || !near(*own_height, height) {
                continue;
            }
            found.add(
                vec![*id],
                format!(
                    "#{id} is {}×{} where {times} others like it are {}×{}",
                    number(*own_width),
                    number(*own_height),
                    number(width),
                    number(height)
                ),
                Some(vec![
                    "resize".to_owned(),
                    format!("#{id}"),
                    "--width".to_owned(),
                    number(width),
                    "--height".to_owned(),
                    number(height),
                ]),
            );
        }
    }
}

/// The smallest text that is read with ease, in points.
const SMALLEST_TEXT: f64 = 8.0;

/// A property of a graphic, as `set` would take it.
fn read(graphic: &Graphic, name: &str) -> Option<String> {
    crate::properties::find(name)?.read(graphic)
}

fn small_text(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("small-text", all);
    let labels = scene.labels.iter().map(|label| label.graphic);
    for graphic in scene.solids.iter().map(|solid| solid.graphic).chain(labels) {
        if read(graphic, "text").is_none_or(|text| text.trim().is_empty()) {
            continue;
        }
        let Some(size) = read(graphic, "font.size").and_then(|size| size.parse::<f64>().ok())
        else {
            continue;
        };
        if size < SMALLEST_TEXT {
            found.add(
                vec![graphic.id],
                format!(
                    "the text of #{} is {} points, which is small to read",
                    graphic.id,
                    number(size)
                ),
                Some(vec![
                    "set".to_owned(),
                    format!("#{}", graphic.id),
                    format!("font.size={}", number(SMALLEST_TEXT)),
                ]),
            );
        }
    }
}

/// A color written `#RRGGBB` or `#RRGGBBAA`, as red, green, blue and how
/// much of it shows, each from 0 to 1.
fn color(written: &str) -> Option<[f64; 4]> {
    let digits = written.strip_prefix('#')?;
    let part = |at: usize| {
        let pair = digits.get(at..at + 2)?;
        Some(f64::from(u8::from_str_radix(pair, 16).ok()?) / 255.0)
    };
    match digits.len() {
        6 => Some([part(0)?, part(2)?, part(4)?, 1.0]),
        8 => Some([part(0)?, part(2)?, part(4)?, part(6)?]),
        _ => None,
    }
}

/// One color laid over another that shows all of itself.
fn over(top: [f64; 4], under: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|part| top[part] * top[3] + under[part] * (1.0 - top[3]))
}

/// How unlike two colors are in lightness, from 1 (the same) to 21
/// (black on white): the measure the Web's accessibility guidelines use.
fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let light = |color: [f64; 3]| {
        let linear = color.map(|part| {
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Less contrast than this between text and what is behind it, and the
/// text is hard to make out at all. (The guidelines ask for 4.5 for
/// comfort; this is the point of plain mistake, pale grey on white.)
const LEAST_CONTRAST: f64 = 1.6;

fn low_contrast(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("low-contrast", all);
    // What is behind everything: the canvas's own color, or white.
    let paper = scene
        .canvas
        .background
        .as_deref()
        .filter(|background| background.style.fill.draws)
        .and_then(|background| color(&read(background, "fill.color")?))
        .map_or([1.0, 1.0, 1.0], |fill| over(fill, [1.0, 1.0, 1.0]));
    let labels = scene.labels.iter().map(|label| label.graphic);
    for graphic in scene.solids.iter().map(|solid| solid.graphic).chain(labels) {
        if read(graphic, "text").is_none_or(|text| text.trim().is_empty()) {
            continue;
        }
        let Some(ink) = read(graphic, "text.color").and_then(|written| color(&written)) else {
            continue;
        };
        // Behind the text: the shape's fill over the paper, or the paper.
        // A fill that shades from one color to another is taken at the
        // mean of the two.
        let fill = |name: &str| read(graphic, name).and_then(|written| color(&written));
        let behind = match read(graphic, "fill").as_deref() {
            Some("solid") => fill("fill.color").map(|fill| over(fill, paper)),
            Some("linear" | "radial") => match (fill("fill.color"), fill("fill.color2")) {
                (Some(a), Some(b)) => {
                    let (a, b) = (over(a, paper), over(b, paper));
                    Some([0, 1, 2].map(|part| (a[part] + b[part]) / 2.0))
                }
                _ => None,
            },
            _ => None,
        }
        .unwrap_or(paper);
        let seen = over(ink, behind);
        let ratio = contrast(seen, behind);
        if ratio >= LEAST_CONTRAST {
            continue;
        }
        // Black or white, whichever stands out more from what is behind.
        let better = if contrast([0.0; 3], behind) >= contrast([1.0; 3], behind) {
            "#000000"
        } else {
            "#FFFFFF"
        };
        found.add(
            vec![graphic.id],
            format!(
                "the text of #{} is nearly the color of what is behind it (a contrast of {} \
                 to 1)",
                graphic.id,
                number(ratio)
            ),
            Some(vec![
                "set".to_owned(),
                format!("#{}", graphic.id),
                format!("text.color={better}"),
            ]),
        );
    }
}

fn invisible(scene: &Scene<'_>, all: &mut Vec<Finding>) {
    let mut found = Found::new("invisible", all);
    for solid in &scene.solids {
        let graphic = solid.graphic;
        let Some(shape) = graphic.as_shape() else {
            continue;
        };
        let style = &graphic.style;
        let stroked = style.stroke.draws && style.stroke.width > 0.0;
        if !style.fill.draws && !stroked && shape.text.rtf.is_none() && shape.image.is_none() {
            found.add(
                vec![graphic.id],
                format!("#{} has no fill, stroke, text or image", graphic.id),
                Some(vec!["delete".to_owned(), format!("#{}", graphic.id)]),
            );
        }
    }
}

/// The engine's commands that a finding's fix stands for, to be carried
/// out as one step in a window, where the words a command line would take
/// cannot be. `None` for a fix in words this does not know, or that names
/// what is not on the canvas. It reads the fixes the checks above give:
/// `set`, `move --to`, `resize --width --height`, `order --front`, `bend
/// --via`, `distribute`, `delete`.
pub fn fix_commands(
    fix: &[String],
    canvas: &Canvas,
    index: usize,
) -> Option<Vec<crate::session::Command>> {
    use crate::session::Command;
    let id = |word: &String| word.strip_prefix('#')?.parse::<i64>().ok();
    let pair = |word: &String| {
        let (x, y) = word.split_once(',')?;
        Some(Point::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
    };
    let (verb, rest) = fix.split_first()?;
    let commands = match (verb.as_str(), rest) {
        ("set", [graphic, settings @ ..]) if !settings.is_empty() => {
            let graphic = id(graphic)?;
            canvas.find(graphic)?;
            settings
                .iter()
                .map(|setting| {
                    let (name, value) = setting.split_once('=')?;
                    let property = crate::properties::find(name)?;
                    Some(Command::Set {
                        canvas: index,
                        graphics: vec![graphic],
                        property: name.to_owned(),
                        value: property.parse(value).ok()?,
                    })
                })
                .collect::<Option<Vec<_>>>()?
        }
        ("move", [graphic, to, place]) if to == "--to" => {
            let graphic = id(graphic)?;
            let from = canvas.find(graphic)?.bounds()?;
            let place = pair(place)?;
            vec![Command::Move {
                canvas: index,
                graphics: vec![graphic],
                by: diagrand_model::Vec2::new(place.x - from.x, place.y - from.y),
            }]
        }
        ("resize", [graphic, width_word, width, height_word, height])
            if width_word == "--width" && height_word == "--height" =>
        {
            let graphic = id(graphic)?;
            let old = canvas.find(graphic)?.bounds()?;
            vec![Command::SetBounds {
                canvas: index,
                graphic,
                bounds: Rect::new(old.x, old.y, width.parse().ok()?, height.parse().ok()?),
            }]
        }
        ("order", [graphic, front]) if front == "--front" => vec![Command::Order {
            canvas: index,
            graphics: vec![id(graphic)?],
            to: crate::structure::Depth::Front,
        }],
        ("bend", [line, via, place]) if via == "--via" => vec![Command::SetLineVia {
            canvas: index,
            line: id(line)?,
            via: vec![pair(place)?],
        }],
        ("distribute", [graphics @ .., way]) if graphics.len() >= 3 => {
            let axis = match way.as_str() {
                "--across" => crate::arrange::Axis::Across,
                "--down" => crate::arrange::Axis::Down,
                _ => return None,
            };
            vec![Command::Distribute {
                canvas: index,
                graphics: graphics.iter().map(id).collect::<Option<Vec<_>>>()?,
                axis,
                gap: None,
            }]
        }
        ("delete", [graphic]) => vec![Command::Delete {
            canvas: index,
            graphics: vec![id(graphic)?],
            keep_lines: false,
        }],
        _ => return None,
    };
    Some(commands)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_compared_as_the_eye_compares_them() {
        let (black, white) = ([0.0; 3], [1.0; 3]);
        assert!((contrast(black, white) - 21.0).abs() < 0.01);
        assert!((contrast(white, white) - 1.0).abs() < 1e-9);
        assert_eq!(contrast(black, white), contrast(white, black));
        // Pale grey on white is past reading; mid grey is not.
        let grey = |level: u8| [f64::from(level) / 255.0; 3];
        assert!(contrast(grey(0xE6), white) < LEAST_CONTRAST);
        assert!(contrast(grey(0x99), white) > LEAST_CONTRAST);
        // Yellow on white is poor though it is a strong color; blue is not.
        assert!(contrast([1.0, 1.0, 0.0], white) < LEAST_CONTRAST);
        assert!(contrast([0.0, 0.0, 1.0], white) > 8.0);

        assert_eq!(color("#FF0080"), Some([1.0, 0.0, 128.0 / 255.0, 1.0]));
        assert_eq!(color("#00000080").map(|c| c[3]), Some(128.0 / 255.0));
        assert_eq!(color("FF0080"), None);
        assert_eq!(color("#FFF"), None);
        // Half of black over white is mid grey; all of it is black.
        assert_eq!(over([0.0, 0.0, 0.0, 0.5], white), [0.5; 3]);
        assert_eq!(over([0.0, 0.0, 0.0, 1.0], white), black);
    }

    #[test]
    fn gaps_are_nearly_even_when_they_differ_by_little() {
        assert!(!nearly_even(40.0, 40.0), "even is even");
        assert!(!nearly_even(40.0, 40.3), "and so is all but even");
        assert!(nearly_even(40.0, 42.0));
        assert!(nearly_even(40.0, 44.0));
        assert!(!nearly_even(40.0, 60.0), "meant to differ");
        // A tenth of the gaps, where that is more than four points.
        assert!(nearly_even(200.0, 215.0));
        assert!(!nearly_even(200.0, 230.0));
    }

    #[test]
    fn every_check_has_a_name_of_its_own_and_says_what_it_finds() {
        for (index, check) in CHECKS.iter().enumerate() {
            assert!(!CHECKS[..index].iter().any(|other| other.name == check.name));
            assert!(check.about.ends_with('.'), "{}", check.name);
            assert!(
                check
                    .name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '-')
            );
        }
    }

    #[test]
    fn rectangles_are_compared_as_the_checks_need() {
        let a = Rect::new(0.0, 0.0, 100.0, 50.0);
        let b = Rect::new(90.0, 40.0, 100.0, 50.0);
        assert_eq!(shared(&a, &b), Some(Rect::new(90.0, 40.0, 10.0, 10.0)));
        assert_eq!(shared(&a, &Rect::new(100.0, 0.0, 10.0, 10.0)), None);
        assert!(holds(&a, &Rect::new(10.0, 10.0, 20.0, 20.0)));
        assert!(holds(&a, &Rect::new(-0.3, 0.0, 20.0, 20.0)));
        assert!(!holds(&a, &b));
        assert_eq!(distance(&a, Point::new(50.0, 25.0)), 0.0);
        assert_eq!(distance(&a, Point::new(103.0, 54.0)), 5.0);
        assert!(inside(&a, Point::new(50.0, 25.0), 2.0));
        assert!(!inside(&a, Point::new(1.0, 25.0), 2.0));
    }
}
