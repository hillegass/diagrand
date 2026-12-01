//! The outlines of shapes.
//!
//! A shape names its outline: `Circle`, `Diamond`, `Cloud`. Built-in outlines
//! are defined here in the unit square, with x running right and y down, and
//! are stretched to the shape's bounds. Each also has a text area, the part of
//! the square where text sits unless the shape says otherwise.
//!
//! Every outline is drawn for Diagrand. The geometric ones (rectangle, circle,
//! the polygons) are whatever their geometry says; the drawn ones (cloud,
//! heart, puzzle piece) are our own drawings of the same thing, so a document
//! made elsewhere shows the right kind of shape in the right place with
//! curves that differ a little.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use diagrand_model::{BezPath, Canvas, Point, Rect, Shape, ShapeData};
use kurbo::{Affine, Arc, Vec2};

use crate::path::round_corners;

/// The outline of one shape, in canvas coordinates before the shape is turned
/// or mirrored.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// What the fill covers.
    pub fill: BezPath,
    /// What the stroke follows. For most shapes this is the same path; a
    /// cylinder, say, strokes an extra edge that the fill does not need.
    pub stroke: BezPath,
    /// Whether the stroke is an open path, as for brackets.
    pub open: bool,
    /// Where text goes.
    pub text_area: Rect,
    /// Whether the shape's name was recognised. If not, the outline is a
    /// plain rectangle, so that the shape is at least seen.
    pub known: bool,
}

/// A built-in outline in the unit square.
struct Unit {
    fill: BezPath,
    /// Set only when the stroke differs from the fill.
    stroke: Option<BezPath>,
    open: bool,
    text_area: Rect,
}

impl Unit {
    fn closed(path: BezPath, text_area: Rect) -> Self {
        Self {
            fill: path,
            stroke: None,
            open: false,
            text_area,
        }
    }

    fn with_stroke(fill: BezPath, stroke: BezPath, open: bool, text_area: Rect) -> Self {
        Self {
            fill,
            stroke: Some(stroke),
            open,
            text_area,
        }
    }
}

const FULL: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

/// The names of the built-in shapes, in the order OmniGraffle offers them.
pub fn builtin_names() -> &'static [&'static str] {
    &[
        "Rectangle",
        "Circle",
        "RoundRect",
        "Diamond",
        "Pentagon",
        "Hexagon",
        "Octagon",
        "HorizontalTriangle",
        "VerticalTriangle",
        "RightTriangle",
        "House",
        "Subprocess",
        "ParallelLines",
        "VerticalParallelLines",
        "Parallelogram",
        "Trapazoid",
        "SlopedRect",
        "Cylinder",
        "DisplayShape",
        "DocumentShape",
        "NoteShape",
        "iOSAppIcon",
        "Cloud",
        "Cross",
        "SemiCircle",
        "Cube",
        "HorizontalBrackets",
        "VerticalBrackets",
        "RoundedStack",
        "AndGate",
        "OrGate",
        "Heart",
        "Patch",
        "Speech Bubble",
        "Think Bubble",
        "Bolt",
        "Sticky",
        "Puzzle Piece",
        "Delete",
        "SingleLine",
        "QuarterCircle",
        "QuarterArc",
        "Star",
        "VerticalArrow",
        "HorizontalArrow",
        "DoubleHorizontalArrow",
        "Lightning Bolt",
    ]
}

/// Whether a shape name is one Diagrand can draw without help from the canvas.
pub fn is_known_shape(name: &str) -> bool {
    builtin_names().contains(&name)
        || matches!(
            name,
            "Bezier"
                | "RoundedRectangle"
                | "AdjustableArrow"
                | "AdjustableDoubleArrow"
                | "AdjustableStar"
                | "AdjustableWedge"
                | "AdjustableArc"
                | "Thought Bubble"
        )
}

/// The outline of a shape, stretched to its bounds and with its corners
/// rounded, but not yet turned or mirrored.
///
/// `corner_radius` is the stroke's, in points. `canvas` supplies the outlines
/// a canvas defines for itself.
pub fn outline(shape: &Shape, corner_radius: f64, canvas: Option<&Canvas>) -> Outline {
    let bounds = shape.bounds;
    let stretch = Affine::new([bounds.width, 0.0, 0.0, bounds.height, bounds.x, bounds.y]);
    // Bezier and custom outlines are measured from the centre of the bounds.
    let from_center = stretch * Affine::translate((0.5, 0.5));

    let (mut fill, mut stroke, open, unit_text, known) = if let Some(unit) =
        builtin(&shape.shape).or_else(|| adjustable(&shape.shape, &shape.data, &bounds))
    {
        let fill = stretch * unit.fill;
        let stroke = match unit.stroke {
            Some(stroke) => stretch * stroke,
            None => fill.clone(),
        };
        (fill, stroke, unit.open, unit.text_area, true)
    } else if shape.shape == "Bezier" && !shape.data.unit_points.is_empty() {
        let path = from_center * bezier(&shape.data);
        (path.clone(), path, shape.data.open, FULL, true)
    } else if let Some(custom) = canvas.and_then(|canvas| canvas.custom_shape(&shape.shape)) {
        let path = from_center * custom.outline.clone();
        let text_area = custom.text_area.unwrap_or(FULL);
        (path.clone(), path, false, text_area, true)
    } else {
        let path = stretch * polygon(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
        (path.clone(), path, false, FULL, false)
    };

    if corner_radius > 0.0 {
        fill = round_corners(&fill, corner_radius);
        stroke = round_corners(&stroke, corner_radius);
    }

    let unit_text = shape.text_area.unwrap_or(unit_text);
    Outline {
        fill,
        stroke,
        open,
        text_area: Rect::new(
            bounds.x + unit_text.x * bounds.width,
            bounds.y + unit_text.y * bounds.height,
            unit_text.width * bounds.width,
            unit_text.height * bounds.height,
        ),
        known,
    }
}

/// A Bezier shape's outline from the points the file stores, in a frame
/// centred on the origin.
///
/// The points come in threes, one for each segment: where it starts, and its
/// two control points. A closed outline returns to its first vertex. An open
/// one ends with its last vertex and one trailing point.
fn bezier(data: &ShapeData) -> BezPath {
    let mut path = BezPath::new();
    append_bezier(&mut path, &data.unit_points, data.open);
    for hole in &data.additional_unit_points {
        append_bezier(&mut path, hole, false);
    }
    path
}

fn append_bezier(path: &mut BezPath, points: &[Point], open: bool) {
    let Some(&first) = points.first() else {
        return;
    };
    path.move_to(first);
    let segments = points.len() / 3;
    for index in 0..segments {
        let control1 = points[index * 3 + 1];
        let control2 = points[index * 3 + 2];
        let end = match points.get(index * 3 + 3) {
            Some(&next) => next,
            None if open => break,
            None => first,
        };
        path.curve_to(control1, control2, end);
    }
    if !open {
        path.close_path();
    }
}

fn polygon(points: &[(f64, f64)]) -> BezPath {
    let mut path = BezPath::new();
    append_polyline(&mut path, points);
    path.close_path();
    path
}

fn append_polyline(path: &mut BezPath, points: &[(f64, f64)]) {
    for (index, &point) in points.iter().enumerate() {
        if index == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
}

/// Continues a path along an ellipse, from one angle through a sweep. Angles
/// are in radians, measured clockwise on screen from the positive x axis.
fn arc_to(path: &mut BezPath, center: (f64, f64), radii: (f64, f64), start: f64, sweep: f64) {
    let arc = Arc::new(center, radii, start, sweep, 0.0);
    arc.to_cubic_beziers(1e-4, |control1, control2, end| {
        path.curve_to(control1, control2, end);
    });
}

fn ellipse(center: (f64, f64), radii: (f64, f64)) -> BezPath {
    let mut path = BezPath::new();
    path.move_to((center.0 + radii.0, center.1));
    arc_to(&mut path, center, radii, 0.0, TAU);
    path.close_path();
    path
}

/// A rectangle in the unit square whose corners are quarter ellipses.
fn unit_round_rect(rect: Rect, rx: f64, ry: f64) -> BezPath {
    let (x0, y0, x1, y1) = (rect.x, rect.y, rect.max_x(), rect.max_y());
    let mut path = BezPath::new();
    path.move_to((x0 + rx, y0));
    path.line_to((x1 - rx, y0));
    arc_to(
        &mut path,
        (x1 - rx, y0 + ry),
        (rx, ry),
        -FRAC_PI_2,
        FRAC_PI_2,
    );
    path.line_to((x1, y1 - ry));
    arc_to(&mut path, (x1 - rx, y1 - ry), (rx, ry), 0.0, FRAC_PI_2);
    path.line_to((x0 + rx, y1));
    arc_to(
        &mut path,
        (x0 + rx, y1 - ry),
        (rx, ry),
        FRAC_PI_2,
        FRAC_PI_2,
    );
    path.line_to((x0, y0 + ry));
    arc_to(&mut path, (x0 + rx, y0 + ry), (rx, ry), PI, FRAC_PI_2);
    path.close_path();
    path
}

/// A closed outline that bulges outward between each pair of points, as the
/// edge of a cloud does. `bulge` is the height of each bump as a share of the
/// distance it spans.
fn scalloped(points: &[(f64, f64)], center: (f64, f64), bulge: f64) -> BezPath {
    let mut path = BezPath::new();
    let center = Point::from(center);
    for (index, &point) in points.iter().enumerate() {
        let a = Point::from(point);
        let b = Point::from(points[(index + 1) % points.len()]);
        if index == 0 {
            path.move_to(a);
        }
        let chord = b - a;
        let mut normal = Vec2::new(chord.y, -chord.x);
        // Bumps point away from the middle of the cloud.
        if normal.dot(a.midpoint(b) - center) < 0.0 {
            normal = -normal;
        }
        let lift = normal * (bulge * 4.0 / 3.0);
        path.curve_to(a + lift, b + lift, b);
    }
    path.close_path();
    path
}

/// The points of a star, alternating outer and inner, fitted to the unit
/// square so that its tips touch the edges.
fn star(points: usize, inner: f64) -> BezPath {
    let points = points.clamp(3, 100);
    let inner = inner.clamp(0.01, 1.0);
    let raw: Vec<(f64, f64)> = (0..points * 2)
        .map(|index| {
            let angle = -FRAC_PI_2 + PI * index as f64 / points as f64;
            let radius = if index % 2 == 0 { 1.0 } else { inner };
            (radius * angle.cos(), radius * angle.sin())
        })
        .collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in &raw {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let fitted: Vec<(f64, f64)> = raw
        .iter()
        .map(|&(x, y)| ((x - x0) / (x1 - x0), (y - y0) / (y1 - y0)))
        .collect();
    polygon(&fitted)
}

/// One side of a jigsaw piece from `a` to `b`, with a tab that sticks out to
/// the left of the direction of travel when `out` is positive and cuts in
/// when it is negative.
fn jigsaw_side(path: &mut BezPath, a: (f64, f64), b: (f64, f64), out: f64) {
    let a = Point::from(a);
    let along = Point::from(b) - a;
    let across = Vec2::new(along.y, -along.x) * out;
    let at = |t: f64, h: f64| a + along * t + across * h;
    path.line_to(at(0.36, 0.0));
    path.curve_to(at(0.46, 0.0), at(0.42, 0.10), at(0.38, 0.16));
    path.curve_to(at(0.30, 0.30), at(0.38, 0.42), at(0.50, 0.42));
    path.curve_to(at(0.62, 0.42), at(0.70, 0.30), at(0.62, 0.16));
    path.curve_to(at(0.58, 0.10), at(0.54, 0.0), at(0.64, 0.0));
    path.line_to(at(1.0, 0.0));
}

/// The built-in outline with a name, if there is one.
fn builtin(name: &str) -> Option<Unit> {
    let rect = || polygon(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
    Some(match name {
        "Rectangle" | "RoundedRectangle" => Unit::closed(rect(), FULL),
        "Circle" => Unit::closed(
            ellipse((0.5, 0.5), (0.5, 0.5)),
            Rect::new(0.1, 0.15, 0.8, 0.7),
        ),
        // A box whose sides bow outward.
        "RoundRect" => {
            let mut path = BezPath::new();
            path.move_to((0.1, 0.0));
            path.line_to((0.9, 0.0));
            path.curve_to((1.0 + 1.0 / 30.0, 0.0), (1.0 + 1.0 / 30.0, 1.0), (0.9, 1.0));
            path.line_to((0.1, 1.0));
            path.curve_to((-1.0 / 30.0, 1.0), (-1.0 / 30.0, 0.0), (0.1, 0.0));
            path.close_path();
            Unit::closed(path, Rect::new(0.1, 0.0, 0.8, 1.0))
        }
        "Diamond" => Unit::closed(
            polygon(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]),
            Rect::new(0.135, 0.115, 0.75, 0.75),
        ),
        "Pentagon" => Unit::closed(
            polygon(&[(0.5, 0.0), (1.0, 0.35), (0.8, 0.9), (0.2, 0.9), (0.0, 0.35)]),
            Rect::new(0.1, 0.2, 0.8, 0.7),
        ),
        "Hexagon" => Unit::closed(
            polygon(&[
                (0.25, 0.0),
                (0.75, 0.0),
                (1.0, 0.5),
                (0.75, 1.0),
                (0.25, 1.0),
                (0.0, 0.5),
            ]),
            Rect::new(0.25, 0.0, 0.5, 1.0),
        ),
        "Octagon" => {
            // A regular octagon cuts each corner by 1 - 1/sqrt(2) of half a side.
            let k = 1.0 - std::f64::consts::FRAC_1_SQRT_2;
            Unit::closed(
                polygon(&[
                    (k, 0.0),
                    (1.0 - k, 0.0),
                    (1.0, k),
                    (1.0, 1.0 - k),
                    (1.0 - k, 1.0),
                    (k, 1.0),
                    (0.0, 1.0 - k),
                    (0.0, k),
                ]),
                Rect::new(0.0, 0.1, 1.0, 0.8),
            )
        }
        "HorizontalTriangle" => Unit::closed(
            polygon(&[(0.0, 0.0), (1.0, 0.5), (0.0, 1.0)]),
            Rect::new(0.0, 0.25, 0.875, 0.5),
        ),
        "VerticalTriangle" => Unit::closed(
            polygon(&[(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)]),
            Rect::new(0.25, 0.0, 0.5, 0.6),
        ),
        "RightTriangle" => Unit::closed(
            polygon(&[(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
            Rect::new(0.0, 0.5, 0.6, 0.5),
        ),
        "House" => Unit::closed(
            polygon(&[
                (0.5, 0.0),
                (1.0, 1.0 / 3.0),
                (1.0, 1.0),
                (0.0, 1.0),
                (0.0, 1.0 / 3.0),
            ]),
            Rect::new(0.0, 0.333, 1.0, 0.666),
        ),
        "Subprocess" => {
            let mut stroke = rect();
            append_polyline(&mut stroke, &[(0.1, 0.0), (0.1, 1.0)]);
            append_polyline(&mut stroke, &[(0.9, 0.0), (0.9, 1.0)]);
            Unit::with_stroke(rect(), stroke, false, Rect::new(0.1, 0.0, 0.8, 1.0))
        }
        "ParallelLines" => {
            let mut stroke = BezPath::new();
            append_polyline(&mut stroke, &[(0.0, 0.0), (1.0, 0.0)]);
            append_polyline(&mut stroke, &[(0.0, 1.0), (1.0, 1.0)]);
            Unit::with_stroke(rect(), stroke, true, FULL)
        }
        "VerticalParallelLines" => {
            let mut stroke = BezPath::new();
            append_polyline(&mut stroke, &[(0.0, 0.0), (0.0, 1.0)]);
            append_polyline(&mut stroke, &[(1.0, 0.0), (1.0, 1.0)]);
            Unit::with_stroke(rect(), stroke, true, FULL)
        }
        "Parallelogram" => Unit::closed(
            polygon(&[(0.2, 0.0), (1.0, 0.0), (0.8, 1.0), (0.0, 1.0)]),
            Rect::new(0.2, 0.0, 0.6, 1.0),
        ),
        "Trapazoid" => Unit::closed(
            polygon(&[(0.0, 0.0), (1.0, 0.0), (0.8, 1.0), (0.2, 1.0)]),
            Rect::new(0.07, 0.03, 0.9, 0.9),
        ),
        "SlopedRect" => Unit::closed(
            polygon(&[(0.0, 0.2), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
            Rect::new(0.0, 0.1, 1.0, 0.9),
        ),
        "Cylinder" => {
            let mut fill = BezPath::new();
            fill.move_to((0.0, 0.1));
            arc_to(&mut fill, (0.5, 0.1), (0.5, 0.1), PI, PI);
            fill.line_to((1.0, 0.9));
            arc_to(&mut fill, (0.5, 0.9), (0.5, 0.1), 0.0, PI);
            fill.close_path();
            // The near rim of the top.
            let mut stroke = fill.clone();
            stroke.move_to((1.0, 0.1));
            arc_to(&mut stroke, (0.5, 0.1), (0.5, 0.1), 0.0, PI);
            Unit::with_stroke(fill, stroke, false, Rect::new(0.0, 0.2, 1.0, 0.7))
        }
        "DisplayShape" => {
            let mut path = BezPath::new();
            path.move_to((0.2, 0.0));
            path.line_to((0.8, 0.0));
            arc_to(&mut path, (0.8, 0.5), (0.2, 0.5), -FRAC_PI_2, PI);
            path.line_to((0.2, 1.0));
            path.line_to((0.0, 0.5));
            path.close_path();
            Unit::closed(path, Rect::new(0.1, 0.0, 0.8, 1.0))
        }
        "DocumentShape" => {
            let mut path = BezPath::new();
            path.move_to((0.0, 0.0));
            path.line_to((1.0, 0.0));
            path.line_to((1.0, 0.86));
            path.curve_to((0.8, 0.74), (0.66, 0.78), (0.5, 0.88));
            path.curve_to((0.34, 0.98), (0.18, 1.04), (0.0, 0.93));
            path.close_path();
            Unit::closed(path, Rect::new(0.0, 0.0, 1.0, 0.9))
        }
        "NoteShape" => {
            let fill = polygon(&[(0.0, 0.0), (0.8, 0.0), (1.0, 0.2), (1.0, 1.0), (0.0, 1.0)]);
            // The turned-down corner.
            let mut stroke = fill.clone();
            append_polyline(&mut stroke, &[(0.8, 0.0), (0.8, 0.2), (1.0, 0.2)]);
            Unit::with_stroke(fill, stroke, false, FULL)
        }
        "iOSAppIcon" => Unit::closed(unit_round_rect(FULL, 0.225, 0.225), FULL),
        "Cloud" => Unit::closed(
            scalloped(
                &[
                    (0.14, 0.62),
                    (0.08, 0.36),
                    (0.30, 0.20),
                    (0.52, 0.10),
                    (0.76, 0.22),
                    (0.93, 0.44),
                    (0.84, 0.72),
                    (0.60, 0.84),
                    (0.34, 0.86),
                ],
                (0.5, 0.5),
                0.32,
            ),
            Rect::new(0.15, 0.15, 0.7, 0.7),
        ),
        "Cross" => {
            let (a, b) = (1.0 / 3.0, 2.0 / 3.0);
            Unit::closed(
                polygon(&[
                    (a, 0.0),
                    (b, 0.0),
                    (b, a),
                    (1.0, a),
                    (1.0, b),
                    (b, b),
                    (b, 1.0),
                    (a, 1.0),
                    (a, b),
                    (0.0, b),
                    (0.0, a),
                    (a, a),
                ]),
                Rect::new(0.0, 0.333, 1.0, 0.333),
            )
        }
        "SemiCircle" => {
            let mut path = BezPath::new();
            path.move_to((0.0, 1.0));
            arc_to(&mut path, (0.5, 1.0), (0.5, 1.0), PI, PI);
            path.close_path();
            Unit::closed(path, Rect::new(0.1, 0.3, 0.8, 0.7))
        }
        "Cube" => {
            let fill = polygon(&[
                (0.1, 0.0),
                (1.0, 0.0),
                (1.0, 0.9),
                (0.9, 1.0),
                (0.0, 1.0),
                (0.0, 0.1),
            ]);
            // The three edges that meet at the near corner.
            let mut stroke = fill.clone();
            append_polyline(&mut stroke, &[(0.0, 0.1), (0.9, 0.1), (0.9, 1.0)]);
            append_polyline(&mut stroke, &[(0.9, 0.1), (1.0, 0.0)]);
            Unit::with_stroke(fill, stroke, false, Rect::new(0.0, 0.1, 0.9, 0.9))
        }
        "HorizontalBrackets" => {
            let mut stroke = BezPath::new();
            append_polyline(
                &mut stroke,
                &[(0.1, 0.0), (0.0, 0.0), (0.0, 1.0), (0.1, 1.0)],
            );
            append_polyline(
                &mut stroke,
                &[(0.9, 0.0), (1.0, 0.0), (1.0, 1.0), (0.9, 1.0)],
            );
            Unit::with_stroke(rect(), stroke, true, FULL)
        }
        "VerticalBrackets" => {
            let mut stroke = BezPath::new();
            append_polyline(
                &mut stroke,
                &[(0.0, 0.1), (0.0, 0.0), (1.0, 0.0), (1.0, 0.1)],
            );
            append_polyline(
                &mut stroke,
                &[(0.0, 0.9), (0.0, 1.0), (1.0, 1.0), (1.0, 0.9)],
            );
            Unit::with_stroke(rect(), stroke, true, FULL)
        }
        "RoundedStack" => {
            // Three cards, each a little down and to the right of the one in
            // front, so that only their edges show.
            let (size, step, r) = (0.95, 0.025, 0.05);
            let card = |offset: f64| unit_round_rect(Rect::new(offset, offset, size, size), r, r);
            let mut fill = card(0.0);
            fill.extend(card(step));
            fill.extend(card(step * 2.0));
            let mut stroke = card(0.0);
            for index in 1..3 {
                let o = step * index as f64;
                let previous = o - step + size;
                let far = o + size;
                // The part of a card that shows past the card in front of it.
                stroke.move_to((previous, o + r));
                stroke.line_to((far, o + r));
                stroke.line_to((far, far - r));
                arc_to(&mut stroke, (far - r, far - r), (r, r), 0.0, FRAC_PI_2);
                stroke.line_to((o + r, far));
                stroke.line_to((o + r, previous));
            }
            Unit::with_stroke(fill, stroke, false, Rect::new(0.02, 0.02, 0.855, 0.855))
        }
        "AndGate" => {
            let mut path = BezPath::new();
            path.move_to((0.0, 0.0));
            path.line_to((0.5, 0.0));
            arc_to(&mut path, (0.5, 0.5), (0.5, 0.5), -FRAC_PI_2, PI);
            path.line_to((0.0, 1.0));
            path.close_path();
            Unit::closed(path, FULL)
        }
        "OrGate" => {
            let mut path = BezPath::new();
            path.move_to((0.0, 0.0));
            path.curve_to((0.4, 0.0), (0.78, 0.12), (1.0, 0.5));
            path.curve_to((0.78, 0.88), (0.4, 1.0), (0.0, 1.0));
            path.curve_to((0.22, 0.7), (0.22, 0.3), (0.0, 0.0));
            path.close_path();
            Unit::closed(path, FULL)
        }
        "Heart" => {
            let mut path = BezPath::new();
            path.move_to((0.5, 1.0));
            path.curve_to((0.15, 0.75), (0.0, 0.5), (0.0, 0.3));
            path.curve_to((0.0, 0.1), (0.15, 0.0), (0.28, 0.0));
            path.curve_to((0.38, 0.0), (0.46, 0.06), (0.5, 0.18));
            path.curve_to((0.54, 0.06), (0.62, 0.0), (0.72, 0.0));
            path.curve_to((0.85, 0.0), (1.0, 0.1), (1.0, 0.3));
            path.curve_to((1.0, 0.5), (0.85, 0.75), (0.5, 1.0));
            path.close_path();
            Unit::closed(path, FULL)
        }
        // A seal with a jagged edge.
        "Patch" => {
            let points = 32;
            let corners: Vec<(f64, f64)> = (0..points * 2)
                .map(|index| {
                    let angle = PI * index as f64 / points as f64;
                    let radius = if index % 2 == 0 { 0.5 } else { 0.44 };
                    (0.5 + radius * angle.cos(), 0.5 + radius * angle.sin())
                })
                .collect();
            Unit::closed(polygon(&corners), Rect::new(0.09, 0.09, 0.82, 0.82))
        }
        "Speech Bubble" => {
            // A balloon, with a tail toward the speaker below and to the left.
            // The tail leaves the balloon between two points on its lower edge.
            let (center, radii) = ((0.5, 0.42), (0.5, 0.42));
            let (from, to) = (112.0_f64.to_radians(), 134.0_f64.to_radians());
            let at = |angle: f64| {
                (
                    center.0 + radii.0 * angle.cos(),
                    center.1 + radii.1 * angle.sin(),
                )
            };
            let mut path = BezPath::new();
            path.move_to(at(to));
            arc_to(&mut path, center, radii, to, TAU - (to - from));
            path.line_to((0.2, 1.0));
            path.close_path();
            Unit::closed(path, Rect::new(0.0, 0.0, 1.0, 0.8))
        }
        "Think Bubble" | "Thought Bubble" => {
            let mut path = scalloped(
                &[
                    (0.10, 0.44),
                    (0.07, 0.25),
                    (0.28, 0.12),
                    (0.52, 0.08),
                    (0.76, 0.13),
                    (0.93, 0.30),
                    (0.87, 0.48),
                    (0.64, 0.57),
                    (0.36, 0.57),
                ],
                (0.5, 0.32),
                0.3,
            );
            // Bubbles trailing off toward the thinker.
            path.extend(ellipse((0.26, 0.76), (0.08, 0.06)));
            path.extend(ellipse((0.13, 0.92), (0.05, 0.04)));
            Unit::closed(path, Rect::new(0.15, 0.16, 0.74, 0.32))
        }
        // A flash across the shape, left to right.
        "Bolt" => Unit::closed(
            polygon(&[
                (0.0, 0.50),
                (0.30, 0.22),
                (0.40, 0.64),
                (0.62, 0.02),
                (1.0, 0.50),
                (0.72, 0.42),
                (0.76, 0.98),
                (0.50, 0.52),
                (0.42, 1.0),
                (0.26, 0.62),
            ]),
            FULL,
        ),
        // A thinner flash, falling from the top left.
        "Lightning Bolt" => Unit::closed(
            polygon(&[
                (0.0, 0.25),
                (0.36, 0.55),
                (0.34, 0.32),
                (0.56, 0.52),
                (0.54, 0.28),
                (1.0, 0.80),
                (0.62, 0.55),
                (0.66, 0.78),
                (0.44, 0.60),
                (0.46, 0.85),
            ]),
            FULL,
        ),
        // A note stuck to the wall by its top edge, its sides curling out.
        "Sticky" => {
            let mut path = BezPath::new();
            path.move_to((0.12, 0.0));
            path.line_to((0.88, 0.0));
            path.curve_to((0.88, 0.45), (0.92, 0.8), (1.0, 1.0));
            path.line_to((0.0, 1.0));
            path.curve_to((0.08, 0.8), (0.12, 0.45), (0.12, 0.0));
            path.close_path();
            Unit::closed(path, Rect::new(0.14, 0.11, 0.72, 0.78))
        }
        "Puzzle Piece" => {
            // Tabs on the right and the bottom, sockets on the top and left.
            // The tabs reach the edges of the square.
            let (a, b) = (0.02, 0.78);
            let out = (1.0 - b) / (0.42 * (b - a));
            let mut path = BezPath::new();
            path.move_to((a, a));
            jigsaw_side(&mut path, (a, a), (b, a), -out);
            jigsaw_side(&mut path, (b, a), (b, b), out);
            jigsaw_side(&mut path, (b, b), (a, b), out);
            jigsaw_side(&mut path, (a, b), (a, a), -out);
            path.close_path();
            Unit::closed(path, Rect::new(0.28, 0.28, 0.44, 0.44))
        }
        // The sign for "not allowed": a ring with a bar across it.
        "Delete" => {
            let (center, outer, inner) = ((0.5, 0.5), (0.5, 0.5), (0.38, 0.38));
            let mut path = ellipse(center, outer);
            // The bar runs from the top left to the bottom right, and leaves
            // an opening in the ring on each side of it. Each opening is cut
            // the other way round from the ring, so that it is a hole.
            let half_bar: f64 = 0.3;
            let reach = half_bar.acos();
            for middle in [-FRAC_PI_2 / 2.0, PI - FRAC_PI_2 / 2.0] {
                let start = middle + reach;
                path.move_to((
                    center.0 + inner.0 * start.cos(),
                    center.1 + inner.1 * start.sin(),
                ));
                arc_to(&mut path, center, inner, start, -2.0 * reach);
                path.close_path();
            }
            Unit::closed(path, FULL)
        }
        // A rule across the middle. Nothing is filled.
        "SingleLine" => {
            let mut stroke = BezPath::new();
            append_polyline(&mut stroke, &[(0.0, 0.5), (1.0, 0.5)]);
            Unit::with_stroke(BezPath::new(), stroke, true, FULL)
        }
        "QuarterCircle" => {
            let mut path = BezPath::new();
            path.move_to((0.0, 1.0));
            path.line_to((0.0, 0.0));
            arc_to(&mut path, (0.0, 1.0), (1.0, 1.0), -FRAC_PI_2, FRAC_PI_2);
            path.close_path();
            Unit::closed(path, FULL)
        }
        "QuarterArc" => {
            let mut fill = BezPath::new();
            fill.move_to((0.0, 1.0));
            fill.line_to((0.0, 0.0));
            arc_to(&mut fill, (0.0, 1.0), (1.0, 1.0), -FRAC_PI_2, FRAC_PI_2);
            fill.close_path();
            let mut stroke = BezPath::new();
            stroke.move_to((0.0, 0.0));
            arc_to(&mut stroke, (0.0, 1.0), (1.0, 1.0), -FRAC_PI_2, FRAC_PI_2);
            Unit::with_stroke(fill, stroke, true, Rect::new(0.1, 0.3, 0.8, 0.7))
        }
        "Star" => Unit::closed(star(5, 0.382), Rect::new(0.32, 0.345, 0.36, 0.345)),
        "VerticalArrow" => Unit::closed(
            polygon(&[
                (0.25, 0.0),
                (0.75, 0.0),
                (0.75, 0.7),
                (1.0, 0.7),
                (0.5, 1.0),
                (0.0, 0.7),
                (0.25, 0.7),
            ]),
            Rect::new(0.25, 0.0, 0.5, 0.875),
        ),
        "HorizontalArrow" => Unit::closed(
            polygon(&[
                (0.0, 0.25),
                (0.75, 0.25),
                (0.75, 0.0),
                (1.0, 0.5),
                (0.75, 1.0),
                (0.75, 0.75),
                (0.0, 0.75),
            ]),
            Rect::new(0.0, 0.25, 0.875, 0.5),
        ),
        "DoubleHorizontalArrow" => Unit::closed(
            polygon(&[
                (0.0, 0.5),
                (0.25, 0.0),
                (0.25, 0.25),
                (0.75, 0.25),
                (0.75, 0.0),
                (1.0, 0.5),
                (0.75, 1.0),
                (0.75, 0.75),
                (0.25, 0.75),
                (0.25, 1.0),
            ]),
            Rect::new(0.125, 0.25, 0.75, 0.5),
        ),
        _ => return None,
    })
}

/// The outline of a shape whose proportions the document sets: arrows whose
/// head and shaft can be changed, stars, arcs and wedges. These depend on the
/// real size of the bounds, since the head of an arrow is given in points.
fn adjustable(name: &str, data: &ShapeData, bounds: &Rect) -> Option<Unit> {
    let (width, height) = (bounds.width.max(1e-9), bounds.height.max(1e-9));
    Some(match name {
        "AdjustableArrow" | "AdjustableDoubleArrow" => {
            // The head's length along the arrow, as a share of the width.
            let head = data
                .arrow_width
                .map_or(height / 2.0, |points| points.max(0.0));
            let double = name == "AdjustableDoubleArrow";
            let limit = if double { 0.5 } else { 1.0 };
            let head = (head / width).clamp(0.0, limit);
            let shaft = data.shaft_ratio.unwrap_or(0.5).clamp(0.0, 1.0);
            let (top, bottom) = (0.5 - shaft / 2.0, 0.5 + shaft / 2.0);
            let path = if double {
                polygon(&[
                    (0.0, 0.5),
                    (head, 0.0),
                    (head, top),
                    (1.0 - head, top),
                    (1.0 - head, 0.0),
                    (1.0, 0.5),
                    (1.0 - head, 1.0),
                    (1.0 - head, bottom),
                    (head, bottom),
                    (head, 1.0),
                ])
            } else {
                polygon(&[
                    (0.0, top),
                    (1.0 - head, top),
                    (1.0 - head, 0.0),
                    (1.0, 0.5),
                    (1.0 - head, 1.0),
                    (1.0 - head, bottom),
                    (0.0, bottom),
                ])
            };
            let left = if double { head / 2.0 } else { 0.0 };
            Unit::closed(
                path,
                Rect::new(left, top, 1.0 - head / 2.0 - left, bottom - top),
            )
        }
        "AdjustableStar" => {
            let points = data.star_points.unwrap_or(5).clamp(3, 100) as usize;
            Unit::closed(
                star(points, data.inner_radius.unwrap_or(0.382)),
                Rect::new(0.3, 0.33, 0.4, 0.36),
            )
        }
        "AdjustableWedge" | "AdjustableArc" => {
            // The angles are bearings: 0 is straight up, and they grow
            // clockwise, so 0 to 90 is the upper right quarter.
            let bearing = |degrees: f64| (degrees - 90.0).to_radians();
            let start = bearing(data.start_angle.unwrap_or(0.0));
            let end = bearing(data.end_angle.unwrap_or(90.0));
            let mut sweep = (end - start) % TAU;
            if sweep <= 0.0 {
                sweep += TAU;
            }
            let at = |angle: f64| (0.5 + 0.5 * angle.cos(), 0.5 + 0.5 * angle.sin());
            let mut wedge = BezPath::new();
            wedge.move_to((0.5, 0.5));
            wedge.line_to(at(start));
            arc_to(&mut wedge, (0.5, 0.5), (0.5, 0.5), start, sweep);
            wedge.close_path();
            if name == "AdjustableWedge" {
                Unit::closed(wedge, FULL)
            } else {
                let mut arc = BezPath::new();
                arc.move_to(at(start));
                arc_to(&mut arc, (0.5, 0.5), (0.5, 0.5), start, sweep);
                Unit::with_stroke(wedge, arc, true, FULL)
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use kurbo::Shape as _;

    use super::*;

    fn shape(name: &str, bounds: Rect) -> Shape {
        Shape {
            shape: name.into(),
            bounds,
            ..Shape::default()
        }
    }

    #[test]
    fn every_built_in_shape_fits_its_bounds() {
        let bounds = Rect::new(100.0, 50.0, 200.0, 120.0);
        for name in builtin_names() {
            let outline = outline(&shape(name, bounds), 0.0, None);
            assert!(outline.known, "{name}");
            for (which, path) in [("fill", &outline.fill), ("stroke", &outline.stroke)] {
                if path.elements().is_empty() {
                    continue;
                }
                let extent = path.bounding_box();
                assert!(
                    extent.x0 >= bounds.x - 0.5
                        && extent.y0 >= bounds.y - 0.5
                        && extent.x1 <= bounds.max_x() + 0.5
                        && extent.y1 <= bounds.max_y() + 6.0,
                    "{name} {which}: {extent:?}"
                );
                assert!(
                    extent.width() > 150.0 || extent.height() > 90.0,
                    "{name} {which} is far smaller than its bounds: {extent:?}"
                );
            }
            // The fill is an area, whatever the stroke is; only a bare rule
            // has none.
            if *name == "SingleLine" {
                assert!(outline.fill.elements().is_empty());
            } else {
                assert!(outline.fill.area().abs() > 1000.0, "{name}");
            }
            let text = outline.text_area;
            assert!(
                text.x >= bounds.x - 1e-9
                    && text.y >= bounds.y - 1e-9
                    && text.max_x() <= bounds.max_x() + 1.0
                    && text.max_y() <= bounds.max_y() + 1.0
                    && text.width > 0.0
                    && text.height > 0.0,
                "{name}: {text:?}"
            );
        }
    }

    #[test]
    fn the_names_are_distinct() {
        let mut names = builtin_names().to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 47);
        assert!(is_known_shape("Bezier") && is_known_shape("AdjustableStar"));
        assert!(!is_known_shape("pdfImport-1"));
    }

    #[test]
    fn simple_shapes_are_what_their_names_say() {
        let bounds = Rect::new(0.0, 0.0, 100.0, 60.0);
        let circle = outline(&shape("Circle", bounds), 0.0, None);
        assert!(circle.fill.contains(Point::new(50.0, 30.0)));
        assert!(!circle.fill.contains(Point::new(3.0, 3.0)));
        let expected = PI * 50.0 * 30.0;
        assert!((circle.fill.area().abs() - expected).abs() < 1.0);

        let diamond = outline(&shape("Diamond", bounds), 0.0, None);
        assert!((diamond.fill.area().abs() - 3000.0).abs() < 1e-6);

        let rectangle = outline(&shape("Rectangle", bounds), 0.0, None);
        assert!((rectangle.fill.area().abs() - 6000.0).abs() < 1e-6);
        assert_eq!(rectangle.text_area, bounds);
    }

    #[test]
    fn corners_are_rounded_in_points() {
        let bounds = Rect::new(0.0, 0.0, 100.0, 60.0);
        let rounded = outline(&shape("Rectangle", bounds), 10.0, None);
        assert!(!rounded.fill.contains(Point::new(1.0, 1.0)));
        assert!(rounded.fill.contains(Point::new(5.0, 5.0)));
    }

    #[test]
    fn an_unknown_shape_is_a_rectangle_and_says_so() {
        let bounds = Rect::new(0.0, 0.0, 10.0, 10.0);
        let unknown = outline(&shape("NoSuchShape", bounds), 0.0, None);
        assert!(!unknown.known);
        assert!((unknown.fill.area().abs() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn a_bezier_shape_follows_its_points() {
        // A square, each side a straight segment written as a curve.
        let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
        let mut points = Vec::new();
        for index in 0..4 {
            let here = Point::from(corners[index]);
            let next = Point::from(corners[(index + 1) % 4]);
            points.extend([here, here, next]);
        }
        let mut square = shape("Bezier", Rect::new(10.0, 10.0, 40.0, 20.0));
        square.data.unit_points = points.clone();
        let closed = outline(&square, 0.0, None);
        assert!(closed.known && !closed.open);
        assert!((closed.fill.area().abs() - 800.0).abs() < 1e-6);
        let extent = closed.fill.bounding_box();
        assert_eq!(
            (extent.x0, extent.y0, extent.x1, extent.y1),
            (10.0, 10.0, 50.0, 30.0)
        );

        // An open path of two vertices: one triple, the last vertex, one more.
        let (a, b) = (Point::new(-0.5, 0.0), Point::new(0.5, 0.0));
        square.data.unit_points = vec![a, a, b, b, b];
        square.data.open = true;
        let open = outline(&square, 0.0, None);
        assert!(open.open);
        assert_eq!(open.stroke.segments().count(), 1);
    }

    #[test]
    fn adjustable_shapes_follow_their_data() {
        let bounds = Rect::new(0.0, 0.0, 200.0, 100.0);
        let mut arrow = shape("AdjustableArrow", bounds);
        arrow.data.arrow_width = Some(50.0);
        arrow.data.shaft_ratio = Some(0.4);
        let outline_ = outline(&arrow, 0.0, None);
        // The head starts 50 points from the tip, and the shaft is 40 high.
        assert!(outline_.fill.contains(Point::new(160.0, 20.0)));
        assert!(!outline_.fill.contains(Point::new(140.0, 20.0)));
        assert!(outline_.fill.contains(Point::new(20.0, 50.0)));
        assert!(!outline_.fill.contains(Point::new(20.0, 25.0)));

        let mut star = shape("AdjustableStar", bounds);
        star.data.star_points = Some(8);
        assert_eq!(outline(&star, 0.0, None).fill.segments().count(), 16);

        let mut wedge = shape("AdjustableWedge", Rect::new(0.0, 0.0, 100.0, 100.0));
        wedge.data.start_angle = Some(0.0);
        wedge.data.end_angle = Some(90.0);
        let quarter = outline(&wedge, 0.0, None);
        assert!((quarter.fill.area().abs() - PI * 2500.0 / 4.0).abs() < 1.0);
        // Angles are bearings, clockwise from straight up: this is the
        // upper right quarter.
        assert!(quarter.fill.contains(Point::new(70.0, 30.0)));
        assert!(!quarter.fill.contains(Point::new(70.0, 70.0)));
        assert!(!quarter.fill.contains(Point::new(30.0, 30.0)));
    }
}
