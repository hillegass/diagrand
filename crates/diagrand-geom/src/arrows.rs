//! Arrowheads.
//!
//! A line names the arrowhead at each end: `FilledArrow`, `Ball`,
//! `CrowsFeet`. Each is defined here for a line one point wide, with its tip
//! at the origin and its body running back along the positive x axis, the
//! way the line arrives. It grows with the width of the line and with the
//! scale the line sets for that end.
//!
//! The outlines are drawn for Diagrand from what each name means; the names
//! are OmniGraffle's, since documents refer to arrowheads by name.

use diagrand_model::BezPath;
use kurbo::Shape as _;

/// One arrowhead, as it is for a line one point wide.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrowhead {
    /// The outline, tip at the origin, body toward positive x.
    pub path: BezPath,
    /// Whether the outline is filled with the colour of the line. Filled or
    /// not, it is also stroked, with a stroke as wide as the line's.
    pub filled: bool,
    /// Clear space left between the head and the end of the line, in points
    /// whatever the width of the line.
    pub gap: f64,
    /// How far the stroke of the head reaches past its tip, for each point
    /// of the line's width: half a point for a blunt head, more for the
    /// mitred corner of a sharp one.
    pub reach: f64,
    /// How far back from the tip the line itself stops, so that it does not
    /// show through a hollow head or beside a sharp one.
    pub line_stops_at: f64,
}

impl Arrowhead {
    /// How much larger than its definition the head is drawn on a line of a
    /// given width. Measured from OmniGraffle's drawings: a head grows by a
    /// fifth for each point of width beyond the first, and shrinks with the
    /// line below one point.
    pub fn growth(width: f64) -> f64 {
        if width >= 1.0 {
            (4.0 + width) / 5.0
        } else {
            width.max(0.0)
        }
    }

    /// How far the tip sits back from the end of a line of a given width, so
    /// that the stroke of the head just reaches the end.
    pub fn setback(&self, width: f64) -> f64 {
        self.gap + self.reach * width.max(0.0)
    }
}

/// How far the mitred stroke of a point reaches past the point, for a stroke
/// one unit wide, given the half-width and length of the point.
fn mitre(half_width: f64, length: f64) -> f64 {
    0.5 / half_width.atan2(length).sin()
}

/// The names of the arrowheads, in the order OmniGraffle lists them.
pub fn arrowhead_names() -> &'static [&'static str] {
    &[
        "FilledArrow",
        "Arrow",
        "FilledBall",
        "Ball",
        "FilledDoubleArrow",
        "DoubleArrow",
        "FilledBox",
        "Box",
        "FilledDiamond",
        "Diamond",
        "CrowsFeet",
        "Fork",
        "StickArrow",
        "HalfStickArrow",
        "DoubleStickArrow",
        "Bar",
        "UMLInheritance",
        "SharpArrow",
        "SharpBackArrow",
        "SharpBackCross",
        "CrowBar",
        "CrowBall",
        "BarBall",
        "DoubleBar",
        "NegativeControls",
        "DimensionArrow",
        "EmptyCenterBall",
        "FilledCenterBall",
        "UML2Socket",
        "NonNavigable",
    ]
}

fn closed(points: &[(f64, f64)]) -> BezPath {
    let mut path = open(points);
    path.close_path();
    path
}

fn open(points: &[(f64, f64)]) -> BezPath {
    let mut path = BezPath::new();
    add(&mut path, points);
    path
}

fn add(path: &mut BezPath, points: &[(f64, f64)]) {
    for (index, &point) in points.iter().enumerate() {
        if index == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
}

fn circle(center: f64, radius: f64) -> BezPath {
    kurbo::Circle::new((center, 0.0), radius).to_path(1e-3)
}

/// The arrowhead with a name. `None` for a name Diagrand does not know, and
/// for `0`, which is how the file says "no arrowhead".
pub fn arrowhead(name: &str) -> Option<Arrowhead> {
    // A head with a sharp tip, one with a flat or round end, and one that
    // sits on the very end of the line.
    let sharp = |path: BezPath, filled: bool, reach: f64, line_stops_at: f64| Arrowhead {
        path,
        filled,
        gap: 0.5,
        reach,
        line_stops_at,
    };
    let blunt = |path: BezPath, filled: bool, line_stops_at: f64| Arrowhead {
        path,
        filled,
        gap: 0.0,
        reach: 0.5,
        line_stops_at,
    };
    let on_end = |path: BezPath, filled: bool, line_stops_at: f64| Arrowhead {
        path,
        filled,
        gap: 0.0,
        reach: 0.0,
        line_stops_at,
    };
    let point = mitre(3.0, 8.0);
    let triangle = |tip: f64| closed(&[(tip, 0.0), (tip + 8.0, 3.0), (tip + 8.0, -3.0)]);
    let barbs = |tip: f64| open(&[(tip + 8.0, 3.0), (tip, 0.0), (tip + 8.0, -3.0)]);
    let bar = |at: f64| open(&[(at, -4.0), (at, 4.0)]);
    let diamond = || closed(&[(0.0, 0.0), (4.0, 2.5), (8.0, 0.0), (4.0, -2.5)]);
    let square = || closed(&[(0.0, -3.0), (6.0, -3.0), (6.0, 3.0), (0.0, 3.0)]);
    // The three toes of a crow's foot, spreading toward the tip.
    let crow = || {
        let mut path = open(&[(0.0, -4.0), (8.0, 0.0), (0.0, 4.0)]);
        add(&mut path, &[(0.0, 0.0), (8.0, 0.0)]);
        path
    };
    // A sharp head that points back along the line, away from its end.
    let backward = || closed(&[(13.0, 0.0), (5.0, 3.0), (7.5, 0.0), (5.0, -3.0)]);

    Some(match name {
        "FilledArrow" => sharp(triangle(0.0), true, point, 6.0),
        "Arrow" => sharp(triangle(0.0), false, point, 8.0),
        "FilledBall" => blunt(circle(3.0, 3.0), true, 3.0),
        "Ball" => blunt(circle(3.0, 3.0), false, 6.0),
        "FilledDoubleArrow" => {
            let mut path = triangle(0.0);
            path.extend(triangle(8.0));
            sharp(path, true, point, 14.0)
        }
        "DoubleArrow" => {
            let mut path = triangle(0.0);
            path.extend(triangle(8.0));
            sharp(path, false, point, 16.0)
        }
        "FilledBox" => blunt(square(), true, 3.0),
        "Box" => blunt(square(), false, 6.0),
        "FilledDiamond" => sharp(diamond(), true, mitre(2.5, 4.0), 4.0),
        "Diamond" => sharp(diamond(), false, mitre(2.5, 4.0), 8.0),
        "CrowsFeet" => blunt(crow(), false, 8.0),
        "Fork" => {
            let mut path = open(&[(0.0, -4.0), (8.0, -4.0), (8.0, 4.0), (0.0, 4.0)]);
            add(&mut path, &[(0.0, 0.0), (8.0, 0.0)]);
            blunt(path, false, 8.0)
        }
        "StickArrow" => sharp(barbs(0.0), false, point, 0.0),
        // One barb only, on the right of the line as it travels.
        "HalfStickArrow" => sharp(open(&[(0.0, 0.0), (8.0, -3.0)]), false, point, 0.0),
        "DoubleStickArrow" => {
            let mut path = barbs(0.0);
            path.extend(barbs(8.0));
            sharp(path, false, point, 0.0)
        }
        "Bar" => on_end(bar(4.0), false, 0.0),
        "UMLInheritance" => sharp(
            closed(&[(0.0, 0.0), (12.0, 6.0), (12.0, -6.0)]),
            false,
            mitre(6.0, 12.0),
            12.0,
        ),
        "SharpArrow" => sharp(
            closed(&[(0.0, 0.0), (8.0, 3.0), (5.5, 0.0), (8.0, -3.0)]),
            true,
            point,
            4.5,
        ),
        "SharpBackArrow" => on_end(backward(), true, 0.0),
        "SharpBackCross" => {
            let mut path = backward();
            path.extend(bar(3.0));
            on_end(path, true, 0.0)
        }
        "CrowBar" => {
            let mut path = crow();
            path.extend(bar(12.0));
            blunt(path, false, 8.0)
        }
        "CrowBall" => {
            let mut path = crow();
            path.extend(circle(12.0, 3.0));
            blunt(path, false, 15.0)
        }
        "BarBall" => {
            let mut path = bar(4.0);
            path.extend(circle(11.0, 3.0));
            on_end(path, false, 14.0)
        }
        "DoubleBar" => {
            let mut path = bar(6.0);
            path.extend(bar(10.0));
            on_end(path, false, 0.0)
        }
        "NegativeControls" => blunt(bar(0.0), false, 0.0),
        // A light arrow that stops against a bar, as on a dimension line.
        "DimensionArrow" => {
            let mut path = barbs(0.5);
            path.extend(bar(0.0));
            blunt(path, false, 0.0)
        }
        "EmptyCenterBall" => on_end(circle(0.0, 3.0), false, 3.0),
        "FilledCenterBall" => on_end(circle(0.0, 3.0), true, 0.0),
        "UML2Socket" => {
            // A half circle open toward the tip, to receive a ball.
            let arc = kurbo::Arc::new(
                (2.0, 0.0),
                (5.0, 5.0),
                -std::f64::consts::FRAC_PI_2,
                std::f64::consts::PI,
                0.0,
            );
            on_end(arc.to_path(1e-3), false, 7.0)
        }
        "NonNavigable" => {
            let mut path = open(&[(6.0, -3.0), (12.0, 3.0)]);
            add(&mut path, &[(6.0, 3.0), (12.0, -3.0)]);
            on_end(path, false, 0.0)
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_named_arrowhead_exists_and_points_back_along_the_line() {
        assert_eq!(arrowhead_names().len(), 30);
        for name in arrowhead_names() {
            let head = arrowhead(name).unwrap_or_else(|| panic!("{name} is missing"));
            let extent = head.path.bounding_box();
            assert!(extent.x0 >= -3.5, "{name} reaches past its tip: {extent:?}");
            assert!(extent.x1 <= 20.5, "{name} is too long: {extent:?}");
            assert!(
                (extent.y0 + extent.y1).abs() < 3.5,
                "{name} is not centred on the line: {extent:?}"
            );
            assert!((0.0..3.0).contains(&head.setback(1.0)), "{name}");
            assert!(
                (0.0..=extent.x1.max(0.0) + 1e-9).contains(&head.line_stops_at),
                "{name}: the line stops outside the head"
            );
        }
    }

    #[test]
    fn heads_grow_slower_than_their_lines() {
        assert_eq!(Arrowhead::growth(1.0), 1.0);
        assert_eq!(Arrowhead::growth(6.0), 2.0);
        assert_eq!(Arrowhead::growth(0.5), 0.5);
        assert_eq!(Arrowhead::growth(-1.0), 0.0);
        // The triangle OmniGraffle draws on a one-point line sits 1.9 points
        // back from the end.
        let arrow = arrowhead("FilledArrow").unwrap();
        assert!((arrow.setback(1.0) - 1.92).abs() < 0.01);
        assert!((arrow.setback(4.0) - 6.2).abs() < 0.01);
    }

    #[test]
    fn no_arrowhead_and_unknown_names() {
        assert!(arrowhead("0").is_none());
        assert!(arrowhead("").is_none());
        assert!(arrowhead("SomethingNew").is_none());
    }
}
