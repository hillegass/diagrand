//! Points, sizes and rectangles, and the strings the file format writes them as.
//!
//! All geometry is in points, with the origin at the top left and y growing
//! downward, exactly as the file stores it.

use std::fmt::Write as _;

pub use kurbo::{BezPath, Point, Size, Vec2};

/// A rectangle stored the way the file stores it: an origin and a size.
///
/// Kurbo's rectangle keeps two corners instead, which cannot hold a width
/// without rounding it against the origin, so moving a shape would disturb the
/// last digit of its size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn origin(&self) -> Point {
        Point::new(self.x, self.y)
    }

    pub fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }

    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub fn max_x(&self) -> f64 {
        self.x + self.width
    }

    pub fn max_y(&self) -> f64 {
        self.y + self.height
    }

    /// The smallest rectangle holding both.
    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect::new(
            x,
            y,
            self.max_x().max(other.max_x()) - x,
            self.max_y().max(other.max_y()) - y,
        )
    }

    /// The smallest rectangle holding every point, or `None` if there are none.
    pub fn around(points: impl IntoIterator<Item = Point>) -> Option<Rect> {
        let mut points = points.into_iter();
        let first = points.next()?;
        let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
        for point in points {
            x0 = x0.min(point.x);
            y0 = y0.min(point.y);
            x1 = x1.max(point.x);
            y1 = y1.max(point.y);
        }
        Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

impl From<Rect> for kurbo::Rect {
    fn from(rect: Rect) -> Self {
        kurbo::Rect::new(rect.x, rect.y, rect.max_x(), rect.max_y())
    }
}

/// Parses `{a, b}`, the form of points, sizes and offsets.
pub fn parse_pair(text: &str) -> Option<(f64, f64)> {
    let inner = text.trim().strip_prefix('{')?.strip_suffix('}')?;
    let (a, b) = inner.split_once(',')?;
    Some((parse_number(a)?, parse_number(b)?))
}

/// Parses `{{x, y}, {w, h}}`.
pub fn parse_rect(text: &str) -> Option<Rect> {
    let inner = text.trim().strip_prefix('{')?.strip_suffix('}')?;
    let split = inner.find('}')? + 1;
    let (origin, rest) = inner.split_at(split);
    let (x, y) = parse_pair(origin)?;
    let (width, height) = parse_pair(rest.trim_start().strip_prefix(',')?)?;
    Some(Rect::new(x, y, width, height))
}

/// Parses one finite number. `inf` and `nan` are not geometry.
fn parse_number(text: &str) -> Option<f64> {
    text.trim()
        .parse()
        .ok()
        .filter(|value: &f64| value.is_finite())
}

/// Writes a number as OmniGraffle does: up to 17 significant digits with
/// trailing zeros removed, which is C's `%.17g`. `0.1` becomes
/// `0.10000000000000001`.
pub fn format_number(value: f64) -> String {
    let mut text = String::new();
    push_number(&mut text, value);
    text
}

/// Writes a number as `format_number` does, onto the end of `text`.
fn push_number(text: &mut String, value: f64) {
    if value == 0.0 || !value.is_finite() {
        text.push('0');
        return;
    }
    // A whole number, as most in a document are, is written as one: below
    // 10^16 it has fewer than seventeen digits, so rounding to seventeen
    // leaves it as it is (4 December 2026, to spare the allocations below).
    if value.fract() == 0.0 && value.abs() < 1e16 {
        write!(text, "{}", value as i64).expect("writing to a string cannot fail");
        return;
    }
    text.push_str(&format_fraction(value));
}

/// `format_number` for a number that is not whole.
fn format_fraction(value: f64) -> String {
    let scientific = format!("{value:.16e}");
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("`{:e}` always writes an exponent");
    let exponent: i32 = exponent.parse().expect("the exponent is an integer");

    if (-4..17).contains(&exponent) {
        let decimals = (16 - exponent) as usize;
        trim_zeros(format!("{value:.decimals$}"))
    } else {
        let mut text = trim_zeros(mantissa.to_owned());
        let sign = if exponent < 0 { '-' } else { '+' };
        write!(text, "e{sign}{:02}", exponent.abs()).expect("writing to a string cannot fail");
        text
    }
}

/// Removes zeros after the decimal point, and the point if nothing follows it.
fn trim_zeros(mut text: String) -> String {
    if text.contains('.') {
        let kept = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(kept);
    }
    text
}

/// Writes `{a, b}`.
pub fn format_pair(a: f64, b: f64) -> String {
    let mut text = String::with_capacity(16);
    push_pair(&mut text, a, b);
    text
}

fn push_pair(text: &mut String, a: f64, b: f64) {
    text.push('{');
    push_number(text, a);
    text.push_str(", ");
    push_number(text, b);
    text.push('}');
}

/// Writes `{{x, y}, {w, h}}`.
pub fn format_rect(rect: &Rect) -> String {
    let mut text = String::with_capacity(32);
    text.push('{');
    push_pair(&mut text, rect.x, rect.y);
    text.push_str(", ");
    push_pair(&mut text, rect.width, rect.height);
    text.push('}');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers_are_written_as_seventeen_digits_would_write_them() {
        let mut wholes: Vec<f64> = vec![1.0, -1.0, 7.0, 10.0, 612.0, -40_000.0, 1e15, -1e15];
        wholes.extend((0..64).map(|power| (2f64).powi(power).min(9.999_999_999_999_998e15)));
        wholes.extend((1..2000).map(|n| f64::from(n * 37 - 30_000)));
        wholes.push(9_999_999_999_999_998.0);
        for value in wholes {
            assert_eq!(format_number(value), format_fraction(value), "{value}");
        }
        // Past the fast way, and not whole: the same as ever.
        assert_eq!(format_number(1e16), "10000000000000000");
        assert_eq!(format_number(1e17), "1e+17");
        assert_eq!(format_number(0.1), "0.10000000000000001");
        assert_eq!(format_number(-2.5), "-2.5");
        assert_eq!(format_pair(3.0, -0.5), "{3, -0.5}");
        assert_eq!(
            format_rect(&Rect::new(0.0, 1.5, 100.0, 2.0)),
            "{{0, 1.5}, {100, 2}}"
        );
    }

    #[test]
    fn parses_pairs() {
        assert_eq!(parse_pair("{0, 0}"), Some((0.0, 0.0)));
        assert_eq!(
            parse_pair("{611.99999904632568, 792}"),
            Some((611.999_999_046_325_7, 792.0))
        );
        assert_eq!(
            parse_pair(" {-0.294118,-0.264706} "),
            Some((-0.294118, -0.264706))
        );
        assert_eq!(
            parse_pair("{-1.4210854715202004e-14, 3}"),
            Some((-1.421_085_471_520_200_4e-14, 3.0))
        );
    }

    #[test]
    fn rejects_malformed_pairs() {
        for text in [
            "",
            "{}",
            "{1}",
            "{1, 2",
            "1, 2}",
            "{1, 2, 3}",
            "{a, b}",
            "{inf, 0}",
            "{nan, 0}",
        ] {
            assert_eq!(parse_pair(text), None, "{text:?}");
        }
    }

    #[test]
    fn parses_rects() {
        assert_eq!(
            parse_rect("{{175, 175}, {150, 150}}"),
            Some(Rect::new(175.0, 175.0, 150.0, 150.0))
        );
        assert_eq!(
            parse_rect("{{-1001, -679},{3161, 2555}}"),
            Some(Rect::new(-1001.0, -679.0, 3161.0, 2555.0))
        );
    }

    #[test]
    fn rejects_malformed_rects() {
        for text in [
            "",
            "{{1, 2}}",
            "{{1, 2}, {3}}",
            "{1, 2}, {3, 4}",
            "{{1, 2} {3, 4}}",
            "{{1, 2}, {3, 4}, {5, 6}}",
        ] {
            assert_eq!(parse_rect(text), None, "{text:?}");
        }
    }

    #[test]
    fn formats_numbers_as_omnigraffle_does() {
        for (value, text) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-40.0, "-40"),
            (0.5, "0.5"),
            (0.1, "0.10000000000000001"),
            (60.9023, "60.902299999999997"),
            (611.999_999_046_325_7, "611.99999904632568"),
            (595.275_572_776_794_4, "595.27557277679443"),
            (-1.421_085_471_520_200_4e-14, "-1.4210854715202004e-14"),
            (0.0001, "0.0001"),
            (0.00001, "1.0000000000000001e-05"),
            (1e16, "10000000000000000"),
            (1e17, "1e+17"),
            (123_456_789.0, "123456789"),
        ] {
            assert_eq!(format_number(value), text);
        }
    }

    #[test]
    fn numbers_survive_formatting() {
        for value in [
            0.1,
            1.0 / 3.0,
            2.0_f64.sqrt() * 1e-9,
            6.02e23,
            -123.456,
            f64::MIN_POSITIVE,
        ] {
            assert_eq!(format_number(value).parse::<f64>().unwrap(), value);
        }
    }

    #[test]
    fn formats_geometry() {
        assert_eq!(format_pair(0.0, 6.0), "{0, 6}");
        assert_eq!(
            format_rect(&Rect::new(175.0, 175.5, 150.0, 150.0)),
            "{{175, 175.5}, {150, 150}}"
        );
        let rect = Rect::new(0.1, -2.0, 0.2, 3e-7);
        assert_eq!(parse_rect(&format_rect(&rect)), Some(rect));
    }

    #[test]
    fn rect_arithmetic() {
        let a = Rect::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(a.center(), Point::new(25.0, 40.0));
        assert_eq!(
            a.union(&Rect::new(0.0, 30.0, 5.0, 50.0)),
            Rect::new(0.0, 20.0, 40.0, 60.0)
        );
        assert_eq!(
            Rect::around([Point::new(3.0, 9.0), Point::new(-1.0, 4.0)]),
            Some(Rect::new(-1.0, 4.0, 4.0, 5.0))
        );
        assert_eq!(Rect::around([]), None);
    }
}
