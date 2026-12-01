//! Work on paths that shapes and lines share: rounding corners, cutting a
//! path short, and finding where two paths cross.

use diagrand_model::{BezPath, Point, Rect};
use kurbo::{ParamCurve, ParamCurveArclen, PathEl, PathSeg, Shape as _, Vec2};

/// How finely a curve is measured, in points. Far below anything visible.
pub(crate) const ACCURACY: f64 = 1e-3;

/// A rectangle with its corners rounded to a radius, which is cut down where
/// the rectangle is too small for it.
pub fn rounded_rect(rect: &Rect, radius: f64) -> BezPath {
    let mut path = BezPath::new();
    path.move_to((rect.x, rect.y));
    path.line_to((rect.max_x(), rect.y));
    path.line_to((rect.max_x(), rect.max_y()));
    path.line_to((rect.x, rect.max_y()));
    path.close_path();
    round_corners(&path, radius)
}

/// Rounds the corners of a path where two straight pieces meet.
///
/// Each such corner is replaced by an arc of the radius, or of the largest
/// radius for which the arc uses no more than half of either piece, so that
/// two rounded corners never overlap. Corners that touch a curve are left
/// alone: a curve already says how it wants to turn.
pub fn round_corners(path: &BezPath, radius: f64) -> BezPath {
    if radius.is_nan() || radius <= 0.0 {
        return path.clone();
    }
    let mut rounded = BezPath::new();
    for subpath in subpaths(path) {
        round_subpath(&subpath, radius, &mut rounded);
    }
    rounded
}

/// One piece of a path from a move to the next, and whether it was closed.
struct Subpath {
    start: Point,
    /// The pieces after the start.
    elements: Vec<PathEl>,
    closed: bool,
}

fn subpaths(path: &BezPath) -> Vec<Subpath> {
    let mut all: Vec<Subpath> = Vec::new();
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(start) => all.push(Subpath {
                start,
                elements: Vec::new(),
                closed: false,
            }),
            PathEl::ClosePath => {
                if let Some(last) = all.last_mut() {
                    last.closed = true;
                }
            }
            element => {
                if let Some(last) = all.last_mut()
                    && !last.closed
                {
                    last.elements.push(element);
                }
            }
        }
    }
    all
}

fn end_point(element: &PathEl) -> Option<Point> {
    match *element {
        PathEl::MoveTo(point) | PathEl::LineTo(point) => Some(point),
        PathEl::QuadTo(_, point) | PathEl::CurveTo(_, _, point) => Some(point),
        PathEl::ClosePath => None,
    }
}

fn round_subpath(subpath: &Subpath, radius: f64, out: &mut BezPath) {
    // The vertices in order, each with the piece that arrives at it. A closed
    // path gets its closing edge spelled out as a line.
    let mut pieces: Vec<PathEl> = subpath.elements.clone();
    if subpath.closed
        && pieces
            .last()
            .and_then(end_point)
            .is_some_and(|last| last != subpath.start)
    {
        pieces.push(PathEl::LineTo(subpath.start));
    }
    if pieces.is_empty() {
        out.move_to(subpath.start);
        if subpath.closed {
            out.close_path();
        }
        return;
    }

    let count = pieces.len();
    let start_of = |index: usize| -> Point {
        if index == 0 {
            subpath.start
        } else {
            end_point(&pieces[index - 1]).unwrap_or(subpath.start)
        }
    };
    let is_line = |index: usize| matches!(pieces[index], PathEl::LineTo(_));

    // For the corner at the end of piece `index`, how far back along each
    // straight piece the arc begins and ends, if the corner is rounded.
    let cut_at = |index: usize| -> Option<Cut> {
        let next = if index + 1 < count {
            index + 1
        } else if subpath.closed {
            0
        } else {
            return None;
        };
        if !is_line(index) || !is_line(next) {
            return None;
        }
        let corner = end_point(&pieces[index])?;
        let before = start_of(index);
        let after = end_point(&pieces[next])?;
        Cut::new(before, corner, after, radius)
    };

    let last_cut = if subpath.closed {
        cut_at(count - 1)
    } else {
        None
    };
    match &last_cut {
        Some(cut) => out.move_to(cut.leave),
        None => out.move_to(subpath.start),
    }
    for (index, piece) in pieces.iter().enumerate() {
        let cut = cut_at(index);
        match (piece, &cut) {
            (PathEl::LineTo(_), Some(cut)) => {
                out.line_to(cut.enter);
                out.curve_to(cut.control1, cut.control2, cut.leave);
            }
            (element, _) => out.push(*element),
        }
    }
    if subpath.closed {
        out.close_path();
    }
}

/// The arc that replaces one corner.
struct Cut {
    enter: Point,
    control1: Point,
    control2: Point,
    leave: Point,
}

impl Cut {
    fn new(before: Point, corner: Point, after: Point, radius: f64) -> Option<Self> {
        let incoming = corner - before;
        let outgoing = after - corner;
        let (length_in, length_out) = (incoming.hypot(), outgoing.hypot());
        if length_in < 1e-9 || length_out < 1e-9 {
            return None;
        }
        let (toward, away) = (incoming / length_in, outgoing / length_out);
        // The angle the path turns through at the corner.
        let turn = toward.cross(away).atan2(toward.dot(away)).abs();
        if !(1e-6..std::f64::consts::PI - 1e-6).contains(&turn) {
            return None;
        }
        let half_tangent = (turn / 2.0).tan();
        // The arc may use at most half of each piece.
        let reach = (radius * half_tangent)
            .min(length_in / 2.0)
            .min(length_out / 2.0);
        let radius = reach / half_tangent;
        let handle = 4.0 / 3.0 * (turn / 4.0).tan() * radius;
        let enter = corner - toward * reach;
        let leave = corner + away * reach;
        Some(Self {
            enter,
            control1: enter + toward * handle,
            control2: leave - away * handle,
            leave,
        })
    }
}

/// A place on a path: which segment, and how far along it from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub(crate) struct Position {
    pub segment: usize,
    pub t: f64,
}

/// The segments of an open path that is a single run from start to end.
///
/// Segments with no length are left out. Documents do contain them (a line
/// whose last two points coincide), and they have no direction, which every
/// later step would trip over.
pub(crate) fn segments(path: &BezPath) -> Vec<PathSeg> {
    path.segments()
        .filter(|segment| segment.arclen(ACCURACY) > 1e-9)
        .collect()
}

/// The part of a run of segments between two places.
pub(crate) fn between(segments: &[PathSeg], from: Position, to: Position) -> BezPath {
    let mut path = BezPath::new();
    if segments.is_empty() || from >= to {
        return path;
    }
    for (index, segment) in segments.iter().enumerate() {
        if index < from.segment || index > to.segment {
            continue;
        }
        let start = if index == from.segment { from.t } else { 0.0 };
        let end = if index == to.segment { to.t } else { 1.0 };
        if end <= start {
            continue;
        }
        let piece = segment.subsegment(start..end);
        if path.elements().is_empty() {
            path.move_to(piece.start());
        }
        path.push(piece.as_path_el());
    }
    path
}

/// The place a distance along a run of segments from its start, or from its
/// end when `from_end` is set. `None` if the run is shorter than that.
pub(crate) fn at_distance(segments: &[PathSeg], distance: f64, from_end: bool) -> Option<Position> {
    let mut remaining = distance.max(0.0);
    let order: Box<dyn Iterator<Item = usize>> = if from_end {
        Box::new((0..segments.len()).rev())
    } else {
        Box::new(0..segments.len())
    };
    for index in order {
        let segment = &segments[index];
        let length = segment.arclen(ACCURACY);
        if remaining <= length {
            let t = if from_end {
                segment.reverse().inv_arclen(remaining, ACCURACY)
            } else {
                segment.inv_arclen(remaining, ACCURACY)
            };
            let t = if from_end { 1.0 - t } else { t };
            // A measure that fails gives the near end, never a number that
            // is not one.
            let t = if t.is_finite() {
                t.clamp(0.0, 1.0)
            } else if from_end {
                1.0
            } else {
                0.0
            };
            return Some(Position { segment: index, t });
        }
        remaining -= length;
    }
    None
}

/// The point at a place, and the direction of travel there.
pub(crate) fn point_and_direction(segments: &[PathSeg], position: Position) -> (Point, Vec2) {
    let segment = &segments[position.segment.min(segments.len() - 1)];
    let point = segment.eval(position.t);
    // The derivative vanishes where a control point sits on its end point,
    // which OmniGraffle's own curves do at both ends; look a little way along.
    let step = 1e-3;
    let (a, b) = if position.t + step <= 1.0 {
        (point, segment.eval(position.t + step))
    } else {
        (segment.eval(position.t - step), point)
    };
    let direction = b - a;
    let length = direction.hypot();
    if length > 1e-12 {
        (point, direction / length)
    } else {
        let chord = segment.end() - segment.start();
        let length = chord.hypot();
        (
            point,
            if length > 1e-12 {
                chord / length
            } else {
                Vec2::new(1.0, 0.0)
            },
        )
    }
}

/// The total length of a run of segments.
pub(crate) fn length(segments: &[PathSeg]) -> f64 {
    segments
        .iter()
        .map(|segment| segment.arclen(ACCURACY))
        .sum()
}

/// Every place where a run of segments crosses an outline.
///
/// The outline is flattened to straight edges first, which is exact for the
/// polygons most shapes are and close to a thousandth of a point for the rest.
pub(crate) fn crossings(segments: &[PathSeg], outline: &BezPath) -> Vec<Position> {
    let mut edges = Vec::new();
    let mut start = Point::ZERO;
    let mut current = Point::ZERO;
    kurbo::flatten(
        outline.elements().iter().copied(),
        0.01,
        |element| match element {
            PathEl::MoveTo(point) => {
                start = point;
                current = point;
            }
            PathEl::LineTo(point) => {
                edges.push(kurbo::Line::new(current, point));
                current = point;
            }
            PathEl::ClosePath => {
                if current != start {
                    edges.push(kurbo::Line::new(current, start));
                }
                current = start;
            }
            _ => {}
        },
    );

    let mut found = Vec::new();
    for (index, segment) in segments.iter().enumerate() {
        let bounds = segment.bounding_box().inflate(0.5, 0.5);
        for edge in &edges {
            if !bounds.overlaps(edge.bounding_box().inflate(0.5, 0.5)) {
                continue;
            }
            for hit in segment.intersect_line(*edge) {
                found.push(Position {
                    segment: index,
                    t: hit.segment_t,
                });
            }
        }
    }
    found.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_a_square_gives_four_arcs() {
        let path = rounded_rect(&Rect::new(0.0, 0.0, 100.0, 60.0), 10.0);
        let curves = path
            .elements()
            .iter()
            .filter(|element| matches!(element, PathEl::CurveTo(..)))
            .count();
        assert_eq!(curves, 4);
        let bounds = path.bounding_box();
        assert!((bounds.width() - 100.0).abs() < 1e-9 && (bounds.height() - 60.0).abs() < 1e-9);
        // The corner itself is cut off; a point just inside the arc remains.
        assert!(!path.contains(Point::new(1.0, 1.0)));
        assert!(path.contains(Point::new(4.0, 4.0)));
        assert!(path.contains(Point::new(50.0, 1.0)));
    }

    #[test]
    fn a_radius_too_large_is_cut_down() {
        let path = rounded_rect(&Rect::new(0.0, 0.0, 100.0, 20.0), 500.0);
        let bounds = path.bounding_box();
        assert!((bounds.width() - 100.0).abs() < 1e-9 && (bounds.height() - 20.0).abs() < 1e-9);
        // The ends become half circles of radius 10.
        assert!(!path.contains(Point::new(2.0, 2.0)));
        assert!(path.contains(Point::new(10.0, 10.0)));
    }

    #[test]
    fn rounding_leaves_curves_and_open_ends_alone() {
        let mut path = BezPath::new();
        path.move_to((0.0, 0.0));
        path.line_to((50.0, 0.0));
        path.line_to((50.0, 50.0));
        let rounded = round_corners(&path, 5.0);
        assert_eq!(
            rounded.elements().first(),
            Some(&PathEl::MoveTo(Point::ZERO))
        );
        assert_eq!(
            rounded.elements().last(),
            Some(&PathEl::LineTo(Point::new(50.0, 50.0)))
        );
        assert_eq!(rounded.elements().len(), 4);

        let circle = kurbo::Circle::new((0.0, 0.0), 10.0).to_path(0.1);
        assert_eq!(round_corners(&circle, 3.0), circle);
        assert_eq!(round_corners(&path, 0.0), path);
    }

    #[test]
    fn cutting_and_measuring_a_path() {
        let mut path = BezPath::new();
        path.move_to((0.0, 0.0));
        path.line_to((100.0, 0.0));
        path.line_to((100.0, 50.0));
        let run = segments(&path);
        assert!((length(&run) - 150.0).abs() < 1e-6);

        let near_end = at_distance(&run, 10.0, true).unwrap();
        let (point, direction) = point_and_direction(&run, near_end);
        assert!((point - Point::new(100.0, 40.0)).hypot() < 1e-6);
        assert!((direction - Vec2::new(0.0, 1.0)).hypot() < 1e-6);

        let from = at_distance(&run, 20.0, false).unwrap();
        let cut = between(&run, from, near_end);
        assert!((length(&segments(&cut)) - 120.0).abs() < 1e-6);
        assert!(at_distance(&run, 151.0, false).is_none());
    }

    #[test]
    fn segments_without_length_are_dropped() {
        let mut path = BezPath::new();
        path.move_to((0.0, 0.0));
        path.line_to((0.0, 0.0));
        path.line_to((10.0, 0.0));
        path.line_to((10.0, 0.0));
        let run = segments(&path);
        assert_eq!(run.len(), 1);
        let end = at_distance(&run, 0.0, true).unwrap();
        let (point, direction) = point_and_direction(&run, end);
        assert_eq!(point, Point::new(10.0, 0.0));
        assert!(direction.x.is_finite() && direction.y.is_finite());

        let mut nothing = BezPath::new();
        nothing.move_to((5.0, 5.0));
        nothing.line_to((5.0, 5.0));
        assert!(segments(&nothing).is_empty());
    }

    #[test]
    fn finds_where_a_line_leaves_a_box() {
        let mut path = BezPath::new();
        path.move_to((50.0, 50.0));
        path.line_to((200.0, 50.0));
        let outline = rounded_rect(&Rect::new(0.0, 0.0, 100.0, 100.0), 0.0);
        let run = segments(&path);
        let hits = crossings(&run, &outline);
        assert_eq!(hits.len(), 1);
        let (point, _) = point_and_direction(&run, hits[0]);
        assert!((point - Point::new(100.0, 50.0)).hypot() < 1e-6);
    }
}
