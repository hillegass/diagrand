//! What a ruler shows: where its marks fall and what they say.
//!
//! A ruler runs along one side of the canvas. Its marks are at round numbers
//! of the canvas's unit, far enough apart to read at whatever magnification,
//! with shorter marks between them.

use diagrand_model::RulerScale;

/// The least distance between two numbered marks, in pixels.
const NUMBERED_GAP: f64 = 64.0;

/// The least distance between two marks of any kind, in pixels.
const MARK_GAP: f64 = 5.0;

/// More marks than this are never made, whatever is asked.
const MOST_MARKS: usize = 4_000;

/// One mark on a ruler.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// How far along the ruler, in pixels.
    pub at: f64,
    /// The number beside it, for a numbered mark.
    pub label: Option<String>,
}

/// The step between numbered marks, in units, and how many parts it is cut
/// into by the marks between: the smallest of 1, 2 and 5 times a power of
/// ten that keeps numbers from crowding.
fn step(pixels_per_unit: f64) -> (f64, u32) {
    let least = NUMBERED_GAP / pixels_per_unit;
    let power = 10f64.powf(least.log10().floor());
    for (multiple, parts) in [(1.0, 5), (2.0, 4), (5.0, 5)] {
        if multiple * power >= least {
            return (multiple * power, parts);
        }
    }
    (10.0 * power, 5)
}

/// The marks of a ruler `length` pixels long, whose start is at `start` on
/// the canvas (in points), with the canvas shown at `zoom` pixels to the
/// point.
pub fn marks(start: f64, zoom: f64, length: f64, scale: RulerScale) -> Vec<Mark> {
    let pixels_per_unit = zoom * scale.points_per_unit;
    let usable = [start, zoom, length, pixels_per_unit]
        .iter()
        .all(|value| value.is_finite());
    if !usable || pixels_per_unit <= 0.0 || length <= 0.0 {
        return Vec::new();
    }
    let (numbered, mut parts) = step(pixels_per_unit);
    if numbered / f64::from(parts) * pixels_per_unit < MARK_GAP {
        parts = 1;
    }
    let between = numbered / f64::from(parts);
    let decimals = (-numbered.log10()).ceil().clamp(0.0, 6.0) as usize;

    let start_units = start / scale.points_per_unit;
    let first = (start_units / between).ceil();
    let last = ((start_units + length / pixels_per_unit) / between).floor();
    if !first.is_finite() || !last.is_finite() || first.abs() > 1e15 || last.abs() > 1e15 {
        return Vec::new();
    }
    let (first, last) = (first as i64, last as i64);
    (first..=last)
        .take(MOST_MARKS)
        .map(|count| {
            let value = count as f64 * between;
            let label = (count.rem_euclid(i64::from(parts)) == 0).then(|| {
                let text = format!("{value:.decimals$}");
                // Nothing is "minus nought".
                if text
                    .trim_start_matches('-')
                    .chars()
                    .all(|c| c == '0' || c == '.')
                {
                    text.trim_start_matches('-').to_owned()
                } else {
                    text
                }
            });
            Mark {
                at: (value - start_units) * pixels_per_unit,
                label,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use diagrand_model::Unit;

    use super::*;

    fn labels(marks: &[Mark]) -> Vec<(i64, &str)> {
        marks
            .iter()
            .filter_map(|mark| Some((mark.at.round() as i64, mark.label.as_deref()?)))
            .collect()
    }

    #[test]
    fn points_at_actual_size_are_numbered_by_the_hundred() {
        let marks = marks(0.0, 1.0, 400.0, RulerScale::default());
        assert_eq!(
            labels(&marks),
            [
                (0, "0"),
                (100, "100"),
                (200, "200"),
                (300, "300"),
                (400, "400")
            ]
        );
        // Five parts to each hundred: a mark every twenty points.
        assert_eq!(marks.len(), 21);
        assert_eq!(marks[1].at, 20.0);
        assert!(marks[1].label.is_none());
    }

    #[test]
    fn numbers_get_finer_as_the_canvas_is_magnified() {
        let twice = marks(0.0, 2.0, 400.0, RulerScale::default());
        assert_eq!(
            labels(&twice),
            [
                (0, "0"),
                (100, "50"),
                (200, "100"),
                (300, "150"),
                (400, "200")
            ]
        );
        let small = marks(0.0, 0.1, 400.0, RulerScale::default());
        assert_eq!(
            labels(&small),
            [
                (0, "0"),
                (100, "1000"),
                (200, "2000"),
                (300, "3000"),
                (400, "4000")
            ]
        );
    }

    #[test]
    fn a_ruler_starts_where_the_view_does() {
        // The view starts 30 points left of the canvas's edge.
        let marks = marks(-30.0, 1.0, 200.0, RulerScale::default());
        assert_eq!(labels(&marks), [(30, "0"), (130, "100")]);
        assert_eq!(marks[0].at, 10.0, "the mark at minus twenty");
    }

    #[test]
    fn inches_are_numbered_in_inches() {
        let inches = RulerScale {
            unit: Unit::Inches,
            points_per_unit: 72.0,
        };
        let marks = marks(0.0, 1.0, 300.0, inches);
        assert_eq!(
            labels(&marks),
            [(0, "0"), (72, "1"), (144, "2"), (216, "3"), (288, "4")]
        );
        // Magnified four times an inch is 288 pixels: numbers every quarter
        // would crowd nothing, so the step is half an inch.
        let close = super::marks(0.0, 4.0, 300.0, inches);
        assert_eq!(labels(&close), [(0, "0.0"), (144, "0.5"), (288, "1.0")]);
    }

    #[test]
    fn nonsense_makes_no_marks_and_nothing_makes_too_many() {
        let scale = RulerScale::default();
        assert!(marks(f64::NAN, 1.0, 100.0, scale).is_empty());
        assert!(marks(0.0, 0.0, 100.0, scale).is_empty());
        assert!(marks(0.0, 1.0, -5.0, scale).is_empty());
        assert!(marks(0.0, f64::INFINITY, 100.0, scale).is_empty());
        assert!(marks(1e300, 1.0, 100.0, scale).is_empty());
        assert!(marks(0.0, 1.0, 1e9, scale).len() <= MOST_MARKS);
        assert_eq!(labels(&marks(-0.4, 1.0, 50.0, scale)), [(0, "0")]);
    }
}
