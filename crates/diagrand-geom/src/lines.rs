//! Lines: from the points a document stores to the path that is drawn.
//!
//! ```text
//! points + connections
//!    │ 1. aim      where does each end go? a shape's centre, a magnet, a stored point
//!    │ 2. route    straight, curved, orthogonal or Bezier
//!    │ 3. cut      back to the outline of the shape at each end
//!    │ 4. heads    shorten for the arrowheads and place them
//!    ▼
//! path + arrowheads
//! ```
//!
//! OmniGraffle saves the result of the first two steps with each line, and
//! where a document has that route it is used as it stands: it is what the
//! author saw. A line Diagrand made or changed has none, and is routed here.

use diagrand_model::{
    BezPath, Canvas, Connection, Graphic, GraphicKind, Line, Point, Rect, Routing,
};
use kurbo::{Affine, Shape as _, Vec2};

use crate::arrows::{Arrowhead, arrowhead};
use crate::frame::{Frame, magnet_point};
use crate::path::{self, Position, round_corners};
use crate::shapes::outline;

/// A line worked out in full.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoutedLine {
    /// What is stroked: the route, cut back at the shapes it joins and at its
    /// arrowheads. Empty when nothing of the line shows.
    pub path: BezPath,
    /// The route before cutting: from where the line is aimed to where it is
    /// aimed, through shapes.
    pub logical: BezPath,
    /// The route cut back at the shapes it joins, but not for its arrowheads.
    /// Labels are placed along this.
    pub between: BezPath,
    pub tail_arrow: Option<PlacedArrow>,
    pub head_arrow: Option<PlacedArrow>,
}

/// An arrowhead in place on the canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedArrow {
    pub path: BezPath,
    /// Filled with the color of the line, or only stroked.
    pub filled: bool,
}

/// How much of the distance between its neighbours each handle of a curved
/// line spans. Measured from the routes OmniGraffle saves: at every interior
/// point the two handles are this share of the vector from the point before
/// to the point after, and the handles at the two ends have no length.
const CURVE_HANDLE: f64 = 0.283305;

/// Works a line out: its route, cut to the shapes at its ends, and its
/// arrowheads. `None` if the graphic is not a line or has too few points.
pub fn route(graphic: &Graphic, canvas: &Canvas) -> Option<RoutedLine> {
    let line = graphic.as_line()?;
    let stroke = &graphic.style.stroke;
    let logical = match &line.stored_path {
        Some(stored) if stored.segments().next().is_some() => stored.clone(),
        _ => {
            let computed = logical_path(graphic, canvas);
            match stroke.routing {
                Routing::Straight | Routing::Orthogonal | Routing::Other { .. } => {
                    round_corners(&computed, stroke.corner_radius)
                }
                Routing::Curved | Routing::Bezier => computed,
            }
        }
    };
    let run = path::segments(&logical);
    if run.is_empty() {
        return None;
    }

    // Cut at the outlines of the shapes the ends are attached to.
    let mut from = Position { segment: 0, t: 0.0 };
    let mut to = Position {
        segment: run.len() - 1,
        t: 1.0,
    };
    let mut hidden = false;
    // An orthogonal line between two points already ends on the sides of
    // its shapes. One with points of its own runs from their middles, and
    // is cut at their outlines like any other line.
    let orthogonal = stroke.routing == Routing::Orthogonal && line.points.len() <= 2;
    let (mut tail_reach, mut head_reach) = (0.0, 0.0);
    match cut_at_target(&run, line.tail.as_ref(), canvas, false, orthogonal) {
        Cut::None => {}
        Cut::At(cut) => {
            from = cut;
            tail_reach = stroke_reach(line.tail.as_ref(), canvas);
        }
        Cut::Hidden => hidden = true,
    }
    match cut_at_target(&run, line.head.as_ref(), canvas, true, orthogonal) {
        Cut::None => {}
        Cut::At(cut) => {
            to = cut;
            head_reach = stroke_reach(line.head.as_ref(), canvas);
        }
        Cut::Hidden => hidden = true,
    }
    if hidden || from >= to {
        // The shapes overlap, and none of the line is outside both.
        return Some(RoutedLine {
            logical,
            ..RoutedLine::default()
        });
    }
    let at_outlines = path::between(&run, from, to);
    let run = path::segments(&at_outlines);
    // Where the line was cut at an outline it gives up a little more: it
    // stops at the outer edge of that shape's stroke, not under it.
    let start = path::at_distance(&run, tail_reach, false);
    let end = path::at_distance(&run, head_reach, true);
    let between = match (start, end) {
        (Some(start), Some(end)) if start < end => path::between(&run, start, end),
        _ => BezPath::new(),
    };
    let run = path::segments(&between);
    if run.is_empty() {
        return Some(RoutedLine {
            logical,
            ..RoutedLine::default()
        });
    }

    // Shorten for the arrowheads, and place them.
    let total = path::length(&run);
    let (tail, head) = arrowheads(graphic);
    let tail_arrow = tail.as_ref().map(|sized| place(&run, total, sized, false));
    let head_arrow = head.as_ref().map(|sized| place(&run, total, sized, true));

    let (tail_cut, head_cut) = (cut_for(&tail), cut_for(&head));
    let path = if tail_cut + head_cut >= total {
        // The arrowheads cover the whole line.
        BezPath::new()
    } else {
        let start = path::at_distance(&run, tail_cut, false);
        let end = path::at_distance(&run, head_cut, true);
        match (start, end) {
            (Some(start), Some(end)) => path::between(&run, start, end),
            _ => BezPath::new(),
        }
    };

    Some(RoutedLine {
        path,
        logical,
        between,
        tail_arrow,
        head_arrow,
    })
}

impl RoutedLine {
    /// Where the middle of a label goes: a share of the way along the line
    /// from its tail, and then a distance to one side. A positive offset is
    /// to the left of the direction of travel. `None` if none of the line
    /// shows.
    pub fn label_center(&self, position: f64, offset: f64) -> Option<Point> {
        let run = path::segments(&self.between);
        let along = path::length(&run) * position.clamp(0.0, 1.0);
        let place = path::at_distance(&run, along, false)?;
        let (point, direction) = path::point_and_direction(&run, place);
        Some(point + Vec2::new(direction.y, -direction.x) * offset)
    }

    /// Which way the line runs where a label a share of the way along it
    /// sits, as a turn in degrees clockwise from across to the right, as a
    /// graphic's `Rotation` is measured. `None` if none of the line shows.
    pub fn label_direction(&self, position: f64) -> Option<f64> {
        let run = path::segments(&self.between);
        let along = path::length(&run) * position.clamp(0.0, 1.0);
        let place = path::at_distance(&run, along, false)?;
        let (_, direction) = path::point_and_direction(&run, place);
        Some(direction.y.atan2(direction.x).to_degrees())
    }
}

/// The turn a label is drawn at, in degrees clockwise, as its orientation
/// says (`RotationType`): none for horizontal; a quarter turn back for
/// vertical, so that it reads upward (OmniGraffle's own is not confirmed);
/// along its line or across it where it sits, the right way up; and with a
/// custom angle, its own turn, or Diagrand's angle from the line where it
/// keeps one. `own` is the label's own `Rotation`, `direction` its line's
/// where it sits (`RoutedLine::label_direction`), if known.
pub fn label_turn(
    label: &diagrand_model::LabelAttachment,
    own: f64,
    direction: Option<f64>,
) -> f64 {
    // A turn that would put the words upside down is turned half round.
    let upright = |turn: f64| {
        let turn = (turn + 180.0).rem_euclid(360.0) - 180.0;
        if turn > 90.0 {
            turn - 180.0
        } else if turn <= -90.0 {
            turn + 180.0
        } else {
            turn
        }
    };
    let turn = match (label.orientation, direction, label.relative) {
        (0, ..) => 0.0,
        (1, ..) => -90.0,
        (2, Some(along), _) => upright(along),
        (3, Some(along), _) => upright(along + 90.0),
        (4, Some(along), Some(relative)) => along + relative,
        _ => own,
    };
    let turn = turn.rem_euclid(360.0);
    // Tidied to a hundredth of a degree, so that a file says 45 and not
    // 44.99999999999999.
    let turn = (turn * 100.0).round() / 100.0;
    if turn >= 360.0 { 0.0 } else { turn }
}

/// An arrowhead on a particular line.
struct Sized {
    head: Arrowhead,
    /// How much larger than its definition it is drawn.
    scale: f64,
    /// How far its tip sits back from the end of the line.
    setback: f64,
}

impl Sized {
    /// How much shorter the head makes the line at its end.
    fn cut(&self) -> f64 {
        self.setback + self.head.line_stops_at * self.scale
    }
}

/// The arrowheads of a line, tail and head. A head grows with the width of
/// the line, and again by the scale the line sets for that end.
fn arrowheads(graphic: &Graphic) -> (Option<Sized>, Option<Sized>) {
    let stroke = &graphic.style.stroke;
    let width = stroke.width.max(0.0);
    let sized = |name: Option<&str>, scale: f64| {
        let head = name.and_then(arrowhead)?;
        let scale = Arrowhead::growth(width) * scale;
        (scale > 0.0).then(|| Sized {
            setback: head.setback(width),
            head,
            scale,
        })
    };
    (
        sized(stroke.tail_arrow.as_deref(), stroke.tail_scale),
        sized(stroke.head_arrow.as_deref(), stroke.head_scale),
    )
}

/// How much shorter an arrowhead makes the line at its end.
fn cut_for(end: &Option<Sized>) -> f64 {
    end.as_ref().map_or(0.0, Sized::cut)
}

/// Puts an arrowhead at one end of a run of segments: at the end when
/// `at_end` is set, and at the start otherwise.
fn place(run: &[kurbo::PathSeg], total: f64, sized: &Sized, at_end: bool) -> PlacedArrow {
    let end = if at_end {
        Position {
            segment: run.len() - 1,
            t: 1.0,
        }
    } else {
        Position { segment: 0, t: 0.0 }
    };
    // The tip sits a little back from the end of the line.
    let tip_distance = sized.setback.min(total);
    let tip_place = path::at_distance(run, tip_distance, at_end).unwrap_or(end);
    let (tip, tangent) = path::point_and_direction(run, tip_place);
    let along = if at_end { -tangent } else { tangent };
    // The head points along the chord from a little way into its body, so
    // that it sits squarely on a curve.
    let body_distance = tip_distance + sized.head.line_stops_at.max(1.0) * sized.scale;
    let toward_body = path::at_distance(run, body_distance.min(total), at_end)
        .map(|place| path::point_and_direction(run, place).0 - tip)
        .filter(|chord| chord.hypot() > 1e-9)
        .unwrap_or(along);
    let transform = Affine::translate(tip.to_vec2())
        * Affine::rotate(toward_body.atan2())
        * Affine::scale(sized.scale);
    PlacedArrow {
        path: transform * sized.head.path.clone(),
        filled: sized.head.filled,
    }
}

/// What the shape at one end does to a line.
enum Cut {
    /// Nothing: the end is free, on a magnet, or outside the shape.
    None,
    /// The line is cut here, where it crosses the outline.
    At(Position),
    /// The whole line lies inside the shape.
    Hidden,
}

/// Where a run of segments crosses the outline of the graphic one end is
/// attached to, if that end starts inside it.
///
/// An end on a magnet stays where the magnet is. An end attached to another
/// line is already where it should be.
///
/// **The cut is where the line last leaves the graphic**, counting from
/// that end: a line that comes back through the shape it started from is
/// not drawn until it is clear of it for good. That is how OmniGraffle drew
/// an orthogonal line of the owner's whose bar ran through the corner of
/// the turned box it left (`corpus/probes/squarerotated2.png`, 4 December
/// 2026): it began the line at the box's lower edge, where the bar comes
/// out. An orthogonal line begins on the outline already, and is cut only
/// if it comes back so. Only the tail of an orthogonal line has been seen;
/// the head, and the other kinds of line, are taken to be the same, and no
/// document of OmniGraffle's tells them apart.
fn cut_at_target(
    run: &[kurbo::PathSeg],
    connection: Option<&Connection>,
    canvas: &Canvas,
    at_end: bool,
    orthogonal: bool,
) -> Cut {
    use kurbo::ParamCurve as _;

    let Some(connection) = connection else {
        return Cut::None;
    };
    let Some(target) = canvas.find(connection.target) else {
        return Cut::None;
    };
    // A shape with magnets holds a line by one of them, named or not.
    if matches!(target.kind, GraphicKind::Line(_)) || !target.magnets.is_empty() {
        return Cut::None;
    }
    let (Some(outline), Some(first), Some(last)) =
        (target_outline(target, canvas), run.first(), run.last())
    else {
        return Cut::None;
    };
    let end = if at_end { last.end() } else { first.start() };
    // An orthogonal line's end is on the outline, not inside it.
    if !orthogonal && !outline.contains(end) {
        return Cut::None;
    }
    let crossings = path::crossings(run, &outline);
    // The crossing farthest from this end.
    let crossing = if at_end {
        crossings.first()
    } else {
        crossings.last()
    };
    match crossing {
        Some(&position) if orthogonal => {
            // Where it begins is itself a crossing, and no cut.
            let at = path::point_and_direction(run, position).0;
            if (at - end).hypot() < 0.5 {
                Cut::None
            } else {
                Cut::At(position)
            }
        }
        Some(&position) => Cut::At(position),
        None if orthogonal => Cut::None,
        None => Cut::Hidden,
    }
}

/// How far the stroke of the shape at one end reaches out from its outline
/// into the line's way.
///
/// Half the stroke's width, as one would expect, except that a stroke of one
/// point or less counts for nothing. That is what the labels OmniGraffle
/// placed say: between a box with a one-point stroke and a box with a
/// six-point stroke, the middle of the line is 1.5 points nearer the first.
fn stroke_reach(connection: Option<&Connection>, canvas: &Canvas) -> f64 {
    let stroke = connection
        .and_then(|connection| canvas.find(connection.target))
        .filter(|target| target.as_shape().is_some())
        .map(|target| &target.style.stroke);
    match stroke {
        Some(stroke) if stroke.draws && stroke.width > 1.0 => stroke.width / 2.0,
        _ => 0.0,
    }
}

/// The outline a line stops at, on the canvas.
fn target_outline(target: &Graphic, canvas: &Canvas) -> Option<BezPath> {
    let frame = Frame::of(target)?;
    let upright = match &target.kind {
        GraphicKind::Shape(shape) => {
            outline(shape, target.style.stroke.corner_radius, Some(canvas)).fill
        }
        // A group is met at its frame.
        _ => rect_path(&frame.bounds),
    };
    Some(frame.to_canvas() * upright)
}

fn rect_path(rect: &Rect) -> BezPath {
    kurbo::Rect::from(*rect).to_path(0.1)
}

/// Where a line that takes a magnet of a graphic meets it, on the canvas.
///
/// A magnet on the graphic or inside it is a place, and the line goes
/// there. One beyond its outline is not a place out in the open: it says
/// which way from the middle, and the line meets the graphic where that
/// way crosses its outline. OmniGraffle writes such magnets, a third again
/// as far out as the frame, for a shape given so many magnets to a side;
/// the ends it stored for the lines of a diagram of the owner's are on the
/// outlines, to a hundredth of a point of where this puts them (the test
/// `a_magnet_beyond_the_outline_is_met_at_the_outline` has its numbers).
/// Drawn to the magnets themselves, as they once were here, the lines
/// stopped short of the shapes.
pub fn magnet_place(target: &Graphic, magnet: Point, canvas: &Canvas) -> Option<Point> {
    let frame = Frame::of(target)?;
    let out = magnet_point(&frame, magnet);
    let Some(outline) = target_outline(target, canvas) else {
        return Some(out);
    };
    if outline.contains(out) {
        return Some(out);
    }
    Some(leaves_at(&outline, frame.bounds.center(), out).unwrap_or(out))
}

/// Where the straight way from the middle of a shape out to a place beyond
/// it leaves the shape for good: the crossing of its outline farthest from
/// the middle. `None` if the way does not cross it.
fn leaves_at(outline: &BezPath, middle: Point, beyond: Point) -> Option<Point> {
    let way = path::segments(&polyline(&[middle, beyond]));
    path::crossings(&way, outline)
        .last()
        .map(|place| path::point_and_direction(&way, *place).0)
}

/// The magnet a connection names, if the target has it.
fn magnet_of(target: &Graphic, connection: &Connection) -> Option<Point> {
    let index = usize::try_from(connection.magnet?).ok()?.checked_sub(1)?;
    target.magnets.get(index).copied()
}

/// One end of a line once it has been aimed.
struct End {
    point: Point,
    /// The direction in which an orthogonal line leaves this end, when the
    /// end is attached to something with sides.
    leaves: Option<Vec2>,
}

/// The route of a line as Diagrand works it out, ignoring any route saved in
/// the document: from where each end is aimed, through the points between,
/// the way the line's routing says. Bends are not rounded here.
pub fn logical_path(graphic: &Graphic, canvas: &Canvas) -> BezPath {
    let Some(line) = graphic.as_line() else {
        return BezPath::new();
    };
    if line.points.len() < 2 {
        return BezPath::new();
    }
    let routing = graphic.style.stroke.routing;
    let orthogonal = routing == Routing::Orthogonal;
    let mut points = line.points.clone();
    let last = points.len() - 1;

    // Aim each end, looking toward the next point of the line. Where that is
    // the other end and it is attached, look at where that end is held: the
    // magnet it names, or else the middle of what it is attached to. Its
    // stored point may be out of date. (The magnet matters when this end
    // names none and must choose the nearest: in a diagram of the owner's
    // OmniGraffle chose the one nearest the line from the other end's
    // magnet, not from the other shape's middle. The same test holds it.)
    let anchor = |connection: Option<&Connection>, stored: Point| -> Point {
        let Some(connection) = connection else {
            return stored;
        };
        let Some(target) = canvas
            .find(connection.target)
            .filter(|target| !matches!(target.kind, GraphicKind::Line(_)))
        else {
            return stored;
        };
        magnet_of(target, connection)
            .and_then(|magnet| magnet_place(target, magnet, canvas))
            .or_else(|| Frame::of(target).map(|frame| frame.bounds.center()))
            .unwrap_or(stored)
    };
    let toward_from_tail = if last == 1 {
        anchor(line.head.as_ref(), points[1])
    } else {
        points[1]
    };
    let toward_from_head = if last == 1 {
        anchor(line.tail.as_ref(), points[0])
    } else {
        points[last - 1]
    };
    let tail = aim(
        line.tail.as_ref(),
        points[0],
        toward_from_tail,
        canvas,
        orthogonal,
    );
    let head = aim(
        line.head.as_ref(),
        points[last],
        toward_from_head,
        canvas,
        orthogonal,
    );
    points[0] = tail.point;
    points[last] = head.point;
    // An orthogonal line with points of its own to pass through runs from
    // where each end is aimed, the middle of the shape or a magnet, as a
    // straight line does, and not from the side of the shape: so
    // OmniGraffle saved the two it was given (`corpus/probes/bar2.graffle`).
    // Which way it leaves and arrives is still decided by the side.
    if orthogonal && last > 1 {
        points[0] = aim(
            line.tail.as_ref(),
            line.points[0],
            toward_from_tail,
            canvas,
            false,
        )
        .point;
        points[last] = aim(
            line.head.as_ref(),
            line.points[last],
            toward_from_head,
            canvas,
            false,
        )
        .point;
    }

    match routing {
        Routing::Curved => curved(&points),
        Routing::Bezier if line.control_points.len() == 2 * last => bezier(line, &points),
        Routing::Bezier => curved(&points),
        Routing::Orthogonal => polyline(&orthogonal_route(&points, tail.leaves, head.leaves)),
        Routing::Straight | Routing::Other { .. } => polyline(&points),
    }
}

/// Where an end goes. `toward` is the next point along the line from it.
fn aim(
    connection: Option<&Connection>,
    stored: Point,
    toward: Point,
    canvas: &Canvas,
    orthogonal: bool,
) -> End {
    let free = End {
        point: stored,
        leaves: None,
    };
    let Some(connection) = connection else {
        return free;
    };
    let Some(target) = canvas.find(connection.target) else {
        return free;
    };
    if let GraphicKind::Line(other) = &target.kind {
        // Part way along another line, measured along its stored points.
        // Using those, and not that line's own route, keeps two lines
        // attached to each other from going round for ever.
        let along = path::segments(&polyline(&other.points));
        let position = connection.position.unwrap_or(0.5).clamp(0.0, 1.0);
        let point = path::at_distance(&along, path::length(&along) * position, false)
            .map(|place| path::point_and_direction(&along, place).0);
        return End {
            point: point.unwrap_or(stored),
            leaves: None,
        };
    }
    let Some(frame) = Frame::of(target) else {
        return free;
    };
    let center = frame.bounds.center();

    if let Some(magnet) = magnet_of(target, connection) {
        let point =
            magnet_place(target, magnet, canvas).unwrap_or_else(|| magnet_point(&frame, magnet));
        return End {
            point,
            leaves: side_of(point - center, &frame.extent()),
        };
    }
    // A line that names no magnet still takes one if the shape has any.
    let nearest = nearest_magnet(target, &frame, toward, canvas);
    if let (Some(point), false) = (nearest, orthogonal) {
        return End {
            point,
            leaves: None,
        };
    }
    if !orthogonal {
        // The line is aimed at the centre and cut at the outline later.
        return End {
            point: center,
            leaves: None,
        };
    }

    // An orthogonal line leaves from the middle of a side: the side its
    // nearest magnet is on, or with no magnets the side that faces where the
    // line is going.
    let extent = frame.extent();
    let leaves = nearest
        .and_then(|magnet| side_of(magnet - center, &extent))
        .unwrap_or_else(|| facing_side(&extent, toward));
    // The middle of that side of the box round the shape. For an upright
    // rectangle that is on its outline. For a shape that is turned it is
    // out in the open, the box round it being larger than it is: the line
    // then begins where the way out from the middle, level or upright,
    // crosses the outline. (The owner drew an orthogonal line between two
    // turned boxes, 4 December 2026, and it stopped short of both.)
    let out = Point::new(
        center.x + leaves.x * extent.width / 2.0,
        center.y + leaves.y * extent.height / 2.0,
    );
    let met = target_outline(target, canvas).and_then(|outline| leaves_at(&outline, center, out));
    End {
        point: met.unwrap_or(out),
        leaves: Some(leaves),
    }
}

/// The magnet a line takes when it is attached to a shape that has magnets
/// and names none: the one nearest to where a line aimed at the middle of the
/// shape would have met its outline.
fn nearest_magnet(
    target: &Graphic,
    frame: &Frame,
    toward: Point,
    canvas: &Canvas,
) -> Option<Point> {
    if target.magnets.is_empty() {
        return None;
    }
    let center = frame.bounds.center();
    let met = target_outline(target, canvas)
        .and_then(|outline| leaves_at(&outline, center, toward))
        .unwrap_or(toward);
    target
        .magnets
        .iter()
        .map(|&magnet| {
            magnet_place(target, magnet, canvas).unwrap_or_else(|| magnet_point(frame, magnet))
        })
        .min_by(|a, b| {
            let (a, b) = ((*a - met).hypot2(), (*b - met).hypot2());
            a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// Which side of a rectangle an offset from its centre points at, as a unit
/// vector along one axis. `None` for the centre itself.
fn side_of(offset: Vec2, extent: &Rect) -> Option<Vec2> {
    let x = offset.x / (extent.width / 2.0).max(1e-9);
    let y = offset.y / (extent.height / 2.0).max(1e-9);
    if x.abs() < 1e-6 && y.abs() < 1e-6 {
        None
    } else if x.abs() > y.abs() {
        Some(Vec2::new(x.signum(), 0.0))
    } else {
        Some(Vec2::new(0.0, y.signum()))
    }
}

/// The side of a rectangle that faces a point.
///
/// A point directly above or below (within the rectangle's width) is faced
/// by the top or bottom, and likewise for the sides. From a diagonal the
/// side across the larger gap is used.
fn facing_side(extent: &Rect, toward: Point) -> Vec2 {
    let gap_x = if toward.x < extent.x {
        toward.x - extent.x
    } else if toward.x > extent.max_x() {
        toward.x - extent.max_x()
    } else {
        0.0
    };
    let gap_y = if toward.y < extent.y {
        toward.y - extent.y
    } else if toward.y > extent.max_y() {
        toward.y - extent.max_y()
    } else {
        0.0
    };
    if gap_x == 0.0 && gap_y == 0.0 {
        // The point is inside; fall back on the direction from the centre.
        return side_of(toward - extent.center(), extent).unwrap_or(Vec2::new(0.0, 1.0));
    }
    if gap_y.abs() >= gap_x.abs() {
        Vec2::new(0.0, gap_y.signum())
    } else {
        Vec2::new(gap_x.signum(), 0.0)
    }
}

fn polyline(points: &[Point]) -> BezPath {
    let mut path = BezPath::new();
    for (index, &point) in points.iter().enumerate() {
        if index == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    path
}

/// A smooth curve through every point.
///
/// Two points make a straight line. With more, each interior point has a pair
/// of handles parallel to the line between its neighbours, and the ends have
/// none.
fn curved(points: &[Point]) -> BezPath {
    if points.len() < 3 {
        return polyline(points);
    }
    let last = points.len() - 1;
    let handle = |index: usize| -> Vec2 {
        if index == 0 || index == last {
            Vec2::ZERO
        } else {
            (points[index + 1] - points[index - 1]) * CURVE_HANDLE
        }
    };
    let mut path = BezPath::new();
    path.move_to(points[0]);
    for index in 0..last {
        path.curve_to(
            points[index] + handle(index),
            points[index + 1] - handle(index + 1),
            points[index + 1],
        );
    }
    path
}

/// A curve whose handles the document states: two for each segment, the
/// first an offset from where the segment starts and the second from where
/// it ends.
fn bezier(line: &Line, points: &[Point]) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(points[0]);
    for index in 0..points.len() - 1 {
        path.curve_to(
            points[index] + line.control_points[index * 2].to_vec2(),
            points[index + 1] + line.control_points[index * 2 + 1].to_vec2(),
            points[index + 1],
        );
    }
    path
}

/// The corners of an orthogonal route through some points.
///
/// Between two points the route runs level first and then upright, unless an
/// end is attached to the side of a shape: then it leaves that end square to
/// the side. Two ends that both leave upright, or both level, are joined by a
/// bar half way between them, whatever arrowheads the line has.
fn orthogonal_route(points: &[Point], tail: Option<Vec2>, head: Option<Vec2>) -> Vec<Point> {
    let mut route = vec![points[0]];
    let last = points.len() - 1;
    for index in 0..last {
        let (a, b) = (points[index], points[index + 1]);
        let leaves = if index == 0 { tail } else { None };
        let arrives = if index + 1 == last { head } else { None };
        let upright = |direction: Vec2| direction.x == 0.0;
        let bar_between = |from: f64, to: f64| (from + to) / 2.0;
        let corners: Vec<Point> = match (leaves, arrives) {
            (Some(out), Some(into)) if upright(out) == upright(into) => {
                if upright(out) {
                    let bar = bar_between(a.y, b.y);
                    vec![Point::new(a.x, bar), Point::new(b.x, bar)]
                } else {
                    let bar = bar_between(a.x, b.x);
                    vec![Point::new(bar, a.y), Point::new(bar, b.y)]
                }
            }
            (Some(out), _) => {
                if upright(out) {
                    vec![Point::new(a.x, b.y)]
                } else {
                    vec![Point::new(b.x, a.y)]
                }
            }
            (None, Some(into)) => {
                if upright(into) {
                    vec![Point::new(b.x, a.y)]
                } else {
                    vec![Point::new(a.x, b.y)]
                }
            }
            (None, None) => vec![Point::new(b.x, a.y)],
        };
        route.extend(corners);
        route.push(b);
    }
    simplify(route)
}

/// Drops repeated points and points that lie on a straight run between their
/// neighbours.
fn simplify(points: Vec<Point>) -> Vec<Point> {
    let mut kept: Vec<Point> = Vec::with_capacity(points.len());
    for point in points {
        if kept
            .last()
            .is_some_and(|last| (*last - point).hypot() < 1e-9)
        {
            continue;
        }
        while kept.len() >= 2 {
            let (a, b) = (kept[kept.len() - 2], kept[kept.len() - 1]);
            let turning = (b - a).cross(point - b).abs();
            let forward = (b - a).dot(point - b) >= 0.0;
            if turning < 1e-9 && forward {
                kept.pop();
            } else {
                break;
            }
        }
        kept.push(point);
    }
    kept
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use diagrand_model::{Layer, Shape};
    use kurbo::PathEl;

    use super::*;

    fn shape(id: i64, name: &str, bounds: Rect) -> Graphic {
        Graphic::new(
            id,
            GraphicKind::Shape(Shape {
                shape: name.into(),
                bounds,
                ..Shape::default()
            }),
        )
    }

    fn line(id: i64, points: &[(f64, f64)], tail: Option<i64>, head: Option<i64>) -> Graphic {
        Graphic::new(
            id,
            GraphicKind::Line(Line {
                points: points.iter().map(|&point| Point::from(point)).collect(),
                tail: tail.map(Connection::to),
                head: head.map(Connection::to),
                ..Line::default()
            }),
        )
    }

    fn canvas(graphics: Vec<Graphic>) -> Canvas {
        let mut canvas = Canvas::new(1, "Test");
        let mut layer = Layer::new("Layer 1");
        layer.graphics = graphics.into_iter().map(Arc::new).collect();
        canvas.layers = vec![Arc::new(layer)];
        canvas
    }

    fn ends(path: &BezPath) -> (Point, Point) {
        use kurbo::ParamCurve as _;
        let run = path::segments(path);
        (run[0].start(), run[run.len() - 1].end())
    }

    fn close(a: Point, b: Point) -> bool {
        (a - b).hypot() < 1e-6
    }

    #[test]
    fn a_free_straight_line_is_its_points() {
        let canvas = canvas(vec![line(
            1,
            &[(0.0, 0.0), (50.0, 0.0), (50.0, 40.0)],
            None,
            None,
        )]);
        let routed = route(canvas.find(1).unwrap(), &canvas).unwrap();
        assert_eq!(routed.path, routed.logical);
        assert_eq!(routed.path.elements().len(), 3);
        assert!(routed.head_arrow.is_none() && routed.tail_arrow.is_none());
    }

    #[test]
    fn an_attached_line_runs_between_outlines() {
        // Two boxes side by side; the stored points are stale on purpose.
        let canvas = canvas(vec![
            shape(1, "Rectangle", Rect::new(0.0, 0.0, 100.0, 100.0)),
            shape(2, "Circle", Rect::new(200.0, 0.0, 100.0, 100.0)),
            line(3, &[(7.0, 7.0), (9.0, 9.0)], Some(1), Some(2)),
        ]);
        let routed = route(canvas.find(3).unwrap(), &canvas).unwrap();
        let (aim_from, aim_at) = ends(&routed.logical);
        assert!(close(aim_from, Point::new(50.0, 50.0)));
        assert!(close(aim_at, Point::new(250.0, 50.0)));
        let (from, to) = ends(&routed.path);
        assert!(close(from, Point::new(100.0, 50.0)), "{from:?}");
        assert!((to - Point::new(200.0, 50.0)).hypot() < 0.01, "{to:?}");
    }

    #[test]
    fn an_orthogonal_line_meets_a_turned_shape_at_its_outline() {
        // Two boxes of a diagram of the owner's (4 December 2026), turned
        // 326 and 23 degrees, with an orthogonal line between them. The
        // line used to begin and end at the sides of the upright boxes
        // round them, out in the open, and so stopped short of both.
        let mut lost = shape(2, "Rectangle", Rect::new(106.0, 60.0, 158.0, 228.0));
        lost.rotation = 326.0;
        let mut found = shape(
            3,
            "Rectangle",
            Rect::new(426.280_075_735, 272.0, 199.0, 199.0),
        );
        found.rotation = 23.0;
        let mut joined = line(5, &[(0.0, 0.0), (1.0, 1.0)], Some(2), Some(3));
        joined.style.stroke.routing = Routing::Orthogonal;
        let diagram = canvas(vec![lost, found, joined]);
        let routed = route(diagram.find(5).unwrap(), &diagram).unwrap();
        let (start, end) = ends(&routed.logical);
        // Level with the middle of each box, on the side of it that is
        // turned toward the other: 79 / cos 34 and 99.5 / cos 23 from the
        // middles.
        let leaves = Point::new(185.0 + 79.0 / 34_f64.to_radians().cos(), 174.0);
        let arrives = Point::new(525.780_075_735 - 99.5 / 23_f64.to_radians().cos(), 371.5);
        assert!((start - leaves).hypot() < 0.05, "{start:?}");
        assert!((end - arrives).hypot() < 0.05, "{end:?}");
        // Each is on its box's outline, not short of it.
        for (id, point) in [(2, start), (3, end)] {
            let outline = target_outline(diagram.find(id).unwrap(), &diagram).unwrap();
            let near = path::segments(&outline)
                .iter()
                .map(|piece| {
                    use kurbo::ParamCurveNearest as _;
                    piece.nearest(point, 1e-6).distance_sq
                })
                .fold(f64::INFINITY, f64::min);
            assert!(
                near.sqrt() < 0.05,
                "#{id}: {} from its outline",
                near.sqrt()
            );
        }
        // The bar is half way between the two ends, as it always is.
        let run = path::segments(&routed.logical);
        use kurbo::ParamCurve as _;
        let bar = run[1].start().x;
        assert!((bar - (start.x + end.x) / 2.0).abs() < 0.05, "{bar}");
        // An upright box is met where it always was: the middle of its side.
        let mut upright = shape(2, "Rectangle", Rect::new(106.0, 60.0, 158.0, 228.0));
        upright.rotation = 0.0;
        let other = shape(3, "Rectangle", Rect::new(426.0, 272.0, 199.0, 199.0));
        let mut joined = line(5, &[(0.0, 0.0), (1.0, 1.0)], Some(2), Some(3));
        joined.style.stroke.routing = Routing::Orthogonal;
        let diagram = canvas(vec![upright, other, joined]);
        let routed = route(diagram.find(5).unwrap(), &diagram).unwrap();
        let (start, end) = ends(&routed.logical);
        assert!(
            (start - Point::new(264.0, 174.0)).hypot() < 0.01,
            "{start:?}"
        );
        assert!((end - Point::new(426.0, 371.5)).hypot() < 0.01, "{end:?}");
    }

    #[test]
    fn a_line_that_comes_back_through_its_shape_is_cut_where_it_last_leaves() {
        // The owner's second drawing of 4 December 2026: the same two
        // turned boxes nearer together, so that the bar of the orthogonal
        // line between them runs down through the corner of the box it
        // left. OmniGraffle, given this route, drew the line from where
        // the bar comes out of the box's lower edge, 285 points down in
        // its picture, and nothing of the level leg before it
        // (`corpus/probes/squarerotated2.png`).
        let mut lost = shape(2, "Rectangle", Rect::new(177.0, 112.0, 158.0, 228.0));
        lost.rotation = 326.0;
        let mut found = shape(
            3,
            "Rectangle",
            Rect::new(400.151_169_485, 290.828_125, 199.0, 199.0),
        );
        found.rotation = 23.0;
        let mut joined = line(9, &[(0.0, 0.0), (1.0, 1.0)], Some(2), Some(3));
        joined.style.stroke.routing = Routing::Orthogonal;
        let diagram = canvas(vec![lost, found, joined]);
        let routed = route(diagram.find(9).unwrap(), &diagram).unwrap();
        // The route is as Diagrand saved it and OmniGraffle kept it.
        let (start, end) = ends(&routed.logical);
        assert!(
            (start - Point::new(351.291, 226.0)).hypot() < 0.01,
            "{start:?}"
        );
        assert!(
            (end - Point::new(391.558, 390.328)).hypot() < 0.01,
            "{end:?}"
        );
        // What is drawn begins on the bar, where it leaves the box.
        let (drawn, _) = ends(&routed.path);
        assert!((drawn.x - 371.425).abs() < 0.01, "{drawn:?}");
        assert!((drawn.y - 284.5).abs() < 1.5, "{drawn:?}");
        let outline = target_outline(diagram.find(2).unwrap(), &diagram).unwrap();
        let near = path::segments(&outline)
            .iter()
            .map(|piece| {
                use kurbo::ParamCurveNearest as _;
                piece.nearest(drawn, 1e-6).distance_sq
            })
            .fold(f64::INFINITY, f64::min);
        assert!(near.sqrt() < 0.05, "{} from the outline", near.sqrt());
    }

    #[test]
    fn a_magnet_beyond_the_outline_is_met_at_the_outline() {
        // The owner's diagram of 15 September 2025, saved by OmniGraffle:
        // three of its boxes, with the magnets OmniGraffle gave them, a
        // third again as far out as their frames, and the two lines
        // between them. The ends it stored for those lines are the ends
        // wanted here. Before, the lines were drawn to the magnets
        // themselves, and stopped short of the boxes as soon as one moved.
        let ring = |around: &[(f64, f64)]| -> Vec<Point> {
            around.iter().map(|&(x, y)| Point::new(x, y)).collect()
        };
        let (a, b) = (0.596_284_793_999_943_9, 1.192_569_587_999_887_9);
        let twelve = ring(&[
            (-a, -b),
            (0.0, -4.0 / 3.0),
            (a, -b),
            (b, -a),
            (4.0 / 3.0, 0.0),
            (b, a),
            (a, b),
            (0.0, 4.0 / 3.0),
            (-a, b),
            (-b, a),
            (-4.0 / 3.0, 0.0),
            (-b, -a),
        ]);
        let (c, d) = (0.739_600_261_633_638_4, 1.109_400_392_450_458_5);
        let (e, f) = (0.421_637_021_355_784_6, 1.264_911_064_067_351_5);
        let twenty = ring(&[
            (-c, -d),
            (-e, -f),
            (0.0, -4.0 / 3.0),
            (e, -f),
            (c, -d),
            (d, -c),
            (f, -e),
            (4.0 / 3.0, 0.0),
            (f, e),
            (d, c),
            (c, d),
            (e, f),
            (0.0, 4.0 / 3.0),
            (-e, f),
            (-c, d),
            (-d, c),
            (-f, e),
            (-4.0 / 3.0, 0.0),
            (-f, -e),
            (-d, -c),
        ]);
        let boxed = |id: i64, bounds: Rect, magnets: &[Point]| {
            let mut made = shape(id, "Rectangle", bounds);
            made.magnets = magnets.to_vec();
            made
        };
        let joined = |id: i64, tail: (i64, Option<i64>), head: (i64, Option<i64>)| {
            // Stored points that say nothing: the ends must be found.
            let mut made = line(id, &[(0.0, 0.0), (1.0, 1.0)], Some(tail.0), Some(head.0));
            if let GraphicKind::Line(line) = &mut made.kind {
                line.tail.as_mut().unwrap().magnet = tail.1;
                line.head.as_mut().unwrap().magnet = head.1;
            }
            made
        };
        let sensors = Rect::new(364.5, 347.738_281_25, 117.785_156_25, 78.761_718_75);
        let actuators = Rect::new(364.5, 458.738_281_25, 117.785_156_25, 78.761_718_75);
        let environment = Rect::new(555.531_25, 352.359_375, 152.796_875, 189.761_718_75);
        let diagram = canvas(vec![
            boxed(7, sensors, &twelve),
            boxed(8, environment, &twenty),
            boxed(12, actuators, &twelve),
            joined(9, (7, Some(5)), (8, Some(19))),
            // Its head names no magnet, and takes the nearest: the one in
            // the middle of the side, as seen from the other end's magnet.
            joined(10, (8, Some(17)), (12, None)),
        ]);
        for (id, from, to) in [
            (
                9,
                (482.285_156_25, 387.119_140_625),
                (555.531_25, 415.613_281_25),
            ),
            (
                10,
                (555.531_25, 478.867_187_5),
                (482.285_156_25, 498.119_140_625),
            ),
        ] {
            let routed = route(diagram.find(id).unwrap(), &diagram).unwrap();
            for path in [&routed.logical, &routed.path] {
                let (start, end) = ends(path);
                assert!(
                    (start - Point::new(from.0, from.1)).hypot() < 0.01,
                    "line {id} starts at {start:?}"
                );
                assert!(
                    (end - Point::new(to.0, to.1)).hypot() < 0.01,
                    "line {id} ends at {end:?}"
                );
            }
        }

        {
            // What settled where the frame is: a rectangle of the owner's with
            // OmniGraffle's corner magnets and one the owner put inside it,
            // and where OmniGraffle stored the ends of the lines drawn to the
            // first and the fifth (`corpus/probes/byhand3.graffle`).
            let mut target = shape(2, "Rectangle", Rect::new(133.5, 195.5, 364.5, 255.0));
            target.magnets = vec![
                Point::new(0.5, -0.5),
                Point::new(0.5, 0.5),
                Point::new(-0.5, 0.5),
                Point::new(-0.5, -0.5),
                Point::new(-0.321_405_606_995_884_7, -0.012_653_186_274_509_842),
            ];
            let page = canvas(vec![target]);
            let target = page.find(2).unwrap();
            let place = |index: usize| magnet_place(target, target.magnets[index], &page).unwrap();
            assert!(
                (place(0) - Point::new(498.0, 195.5)).hypot() < 0.01,
                "{:?}",
                place(0)
            );
            assert!(
                (place(4) - Point::new(198.597_656_25, 319.773_437_5)).hypot() < 0.01,
                "{:?}",
                place(4)
            );
        }

        // A magnet on the outline or within it is a place, and stays one:
        // the frame is at a half.
        let mut target = shape(1, "Rectangle", Rect::new(0.0, 0.0, 100.0, 100.0));
        target.magnets = vec![
            Point::new(0.5, 0.0),
            Point::new(0.25, 0.25),
            Point::new(1.0, 1.0),
        ];
        let canvas = canvas(vec![target]);
        let target = canvas.find(1).unwrap();
        let place = |index: usize| magnet_place(target, target.magnets[index], &canvas).unwrap();
        assert!((place(0) - Point::new(100.0, 50.0)).hypot() < 0.01);
        assert!(close(place(1), Point::new(75.0, 75.0)));
        // Out past a corner, it is met at the corner.
        assert!(
            (place(2) - Point::new(100.0, 100.0)).hypot() < 0.01,
            "{:?}",
            place(2)
        );
    }

    #[test]
    fn a_magnet_holds_its_end() {
        let mut target = shape(1, "Rectangle", Rect::new(0.0, 0.0, 100.0, 100.0));
        target.magnets = vec![Point::new(0.0, 1.0), Point::new(0.0, -1.0)];
        let mut attached = line(2, &[(0.0, 0.0), (50.0, 300.0)], Some(1), None);
        if let GraphicKind::Line(line) = &mut attached.kind {
            line.tail.as_mut().unwrap().magnet = Some(1);
        }
        let canvas = canvas(vec![target, attached]);
        let routed = route(canvas.find(2).unwrap(), &canvas).unwrap();
        let (from, _) = ends(&routed.path);
        assert!(close(from, Point::new(50.0, 100.0)), "{from:?}");
    }

    #[test]
    fn an_arrowhead_shortens_the_line_and_points_along_it() {
        let mut arrow = line(1, &[(0.0, 0.0), (100.0, 0.0)], None, None);
        arrow.style.stroke.head_arrow = Some("FilledArrow".into());
        arrow.style.stroke.width = 2.0;
        let canvas = canvas(vec![arrow]);
        let routed = route(canvas.find(1).unwrap(), &canvas).unwrap();
        let definition = arrowhead("FilledArrow").unwrap();
        // The head grows by a fifth for the second point of width. Its tip
        // sits back from the end of the line, and the line stops inside it.
        let scale = Arrowhead::growth(2.0);
        assert!((scale - 1.2).abs() < 1e-12);
        let tip = 100.0 - definition.setback(2.0);
        let (_, to) = ends(&routed.path);
        assert!(
            close(to, Point::new(tip - definition.line_stops_at * scale, 0.0)),
            "{to:?}"
        );
        let head = routed.head_arrow.unwrap();
        assert!(head.filled);
        let extent = head.path.bounding_box();
        assert!((extent.x1 - tip).abs() < 1e-6 && (extent.x0 - (tip - 8.0 * scale)).abs() < 1e-6);
        assert!((extent.height() - 6.0 * scale).abs() < 1e-6);
    }

    #[test]
    fn overlapping_shapes_leave_no_line() {
        let canvas = canvas(vec![
            shape(1, "Rectangle", Rect::new(0.0, 0.0, 100.0, 100.0)),
            shape(2, "Rectangle", Rect::new(20.0, 20.0, 100.0, 100.0)),
            line(3, &[(0.0, 0.0), (1.0, 1.0)], Some(1), Some(2)),
        ]);
        let routed = route(canvas.find(3).unwrap(), &canvas).unwrap();
        assert!(routed.path.elements().is_empty());
    }

    #[test]
    fn a_curved_line_passes_through_its_points_as_omnigraffle_draws_it() {
        // The points and handles of a line saved by OmniGraffle.
        let mut wave = line(
            1,
            &[(10.0, 60.0), (40.0, 85.0), (75.0, 60.0), (105.0, 85.0)],
            None,
            None,
        );
        wave.style.stroke.routing = Routing::Curved;
        let canvas = canvas(vec![wave]);
        let path = logical_path(canvas.find(1).unwrap(), &canvas);
        let elements = path.elements();
        assert_eq!(elements.len(), 4);
        let PathEl::CurveTo(first, second, through) = elements[1] else {
            panic!("not a curve");
        };
        assert!(close(first, Point::new(10.0, 60.0)));
        assert!((second - Point::new(21.585_174_789_083, 85.0)).hypot() < 1e-4);
        assert!(close(through, Point::new(40.0, 85.0)));
        let PathEl::CurveTo(first, ..) = elements[2] else {
            panic!("not a curve");
        };
        assert!((first - Point::new(58.414_825_210_917, 85.0)).hypot() < 1e-4);
    }

    #[test]
    fn a_free_orthogonal_line_runs_level_then_upright() {
        let mut steps = line(
            1,
            &[(10.0, 115.0), (40.0, 130.0), (75.0, 110.0), (105.0, 125.0)],
            None,
            None,
        );
        steps.style.stroke.routing = Routing::Orthogonal;
        let canvas = canvas(vec![steps]);
        let path = logical_path(canvas.find(1).unwrap(), &canvas);
        let corners: Vec<Point> = path
            .elements()
            .iter()
            .filter_map(|element| match element {
                PathEl::MoveTo(point) | PathEl::LineTo(point) => Some(*point),
                _ => None,
            })
            .collect();
        let expected = [
            (10.0, 115.0),
            (40.0, 115.0),
            (40.0, 130.0),
            (75.0, 130.0),
            (75.0, 110.0),
            (105.0, 110.0),
            (105.0, 125.0),
        ];
        assert_eq!(corners, expected.map(Point::from));
    }

    #[test]
    fn an_orthogonal_line_between_stacked_shapes_uses_a_bar() {
        let mut link = line(3, &[(0.0, 0.0), (1.0, 1.0)], Some(1), Some(2));
        link.style.stroke.routing = Routing::Orthogonal;
        let canvas = canvas(vec![
            shape(1, "Rectangle", Rect::new(0.0, 0.0, 100.0, 40.0)),
            shape(2, "Rectangle", Rect::new(150.0, 140.0, 100.0, 40.0)),
            link,
        ]);
        let path = logical_path(canvas.find(3).unwrap(), &canvas);
        let corners: Vec<Point> = path
            .elements()
            .iter()
            .filter_map(|element| match element {
                PathEl::MoveTo(point) | PathEl::LineTo(point) => Some(*point),
                _ => None,
            })
            .collect();
        let expected = [(50.0, 40.0), (50.0, 90.0), (200.0, 90.0), (200.0, 140.0)];
        assert_eq!(corners, expected.map(Point::from));
    }

    #[test]
    fn a_label_sits_along_the_part_of_the_line_that_shows() {
        // The same arrangement OmniGraffle was given: its label came back
        // 8 points below a line heading right, for an offset of -8.
        let canvas = canvas(vec![
            shape(1, "Rectangle", Rect::new(0.0, 0.0, 100.0, 100.0)),
            shape(2, "Rectangle", Rect::new(200.0, 0.0, 100.0, 100.0)),
            line(3, &[(0.0, 0.0), (1.0, 1.0)], Some(1), Some(2)),
        ]);
        let routed = route(canvas.find(3).unwrap(), &canvas).unwrap();
        let middle = routed.label_center(0.5, 0.0).unwrap();
        assert!(close(middle, Point::new(150.0, 50.0)), "{middle:?}");
        let below = routed.label_center(0.4, -8.0).unwrap();
        assert!(close(below, Point::new(140.0, 58.0)), "{below:?}");
        assert!(RoutedLine::default().label_center(0.5, 0.0).is_none());
    }

    #[test]
    fn a_saved_route_is_used_as_it_stands() {
        let mut saved = line(1, &[(0.0, 0.0), (100.0, 0.0)], None, None);
        let mut stored = BezPath::new();
        stored.move_to((0.0, 0.0));
        stored.line_to((50.0, 20.0));
        stored.line_to((100.0, 0.0));
        if let GraphicKind::Line(line) = &mut saved.kind {
            line.stored_path = Some(stored.clone());
        }
        let canvas = canvas(vec![saved]);
        let routed = route(canvas.find(1).unwrap(), &canvas).unwrap();
        assert_eq!(routed.logical, stored);
        assert_eq!(routed.path, stored);
    }
}
