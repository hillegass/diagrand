//! Units of measurement, and the scale a canvas is drawn to.
//!
//! Everything in a document is measured in points. A canvas may say that it
//! is to be read in another unit, and at a scale: `1 in = 1 ft` for a floor
//! plan. That changes no geometry, only what the rulers say.

/// A unit of length a canvas can be measured in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Points,
    Picas,
    Pixels,
    Inches,
    Feet,
    Yards,
    Miles,
    Millimetres,
    Centimetres,
    Metres,
    Kilometres,
}

impl Unit {
    /// The unit with an abbreviation, as OmniGraffle writes them.
    pub fn from_abbreviation(abbreviation: &str) -> Option<Self> {
        Some(match abbreviation {
            "pt" => Self::Points,
            "pc" | "p" => Self::Picas,
            "px" => Self::Pixels,
            "in" => Self::Inches,
            "ft" => Self::Feet,
            "yd" => Self::Yards,
            "mi" => Self::Miles,
            "mm" => Self::Millimetres,
            "cm" => Self::Centimetres,
            "m" => Self::Metres,
            "km" => Self::Kilometres,
            _ => return None,
        })
    }

    pub fn abbreviation(self) -> &'static str {
        match self {
            Self::Points => "pt",
            Self::Picas => "pc",
            Self::Pixels => "px",
            Self::Inches => "in",
            Self::Feet => "ft",
            Self::Yards => "yd",
            Self::Miles => "mi",
            Self::Millimetres => "mm",
            Self::Centimetres => "cm",
            Self::Metres => "m",
            Self::Kilometres => "km",
        }
    }

    /// How many points one of the unit is. A pixel is taken as a point, as
    /// OmniGraffle takes it.
    pub fn points(self) -> f64 {
        const INCH: f64 = 72.0;
        const MILLIMETRE: f64 = INCH / 25.4;
        match self {
            Self::Points | Self::Pixels => 1.0,
            Self::Picas => 12.0,
            Self::Inches => INCH,
            Self::Feet => INCH * 12.0,
            Self::Yards => INCH * 36.0,
            Self::Miles => INCH * 63_360.0,
            Self::Millimetres => MILLIMETRE,
            Self::Centimetres => MILLIMETRE * 10.0,
            Self::Metres => MILLIMETRE * 1_000.0,
            Self::Kilometres => MILLIMETRE * 1_000_000.0,
        }
    }
}

/// What a canvas's rulers measure in: a unit, and how many points of the
/// canvas stand for one of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RulerScale {
    pub unit: Unit,
    pub points_per_unit: f64,
}

/// A canvas's scale as it says it: so much on the page stands for so much
/// of what is drawn, `1 in = 1 ft`. Kept as OmniGraffle keeps it, in words
/// (`Canvas::display_scale`); [`RulerScale`] is what the rulers make of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub drawn: f64,
    pub drawn_unit: Unit,
    pub meant: f64,
    pub meant_unit: Unit,
}

impl Scale {
    /// One of a unit for one of the same: the canvas measured in it.
    pub fn one_to_one(unit: Unit) -> Self {
        Self {
            drawn: 1.0,
            drawn_unit: unit,
            meant: 1.0,
            meant_unit: unit,
        }
    }

    /// Reads `1 in = 1 ft`, `1.0 pt = 1.0 px`, `2.5cm=1m`.
    pub fn parse(text: &str) -> Option<Self> {
        let (drawn, meant) = text.split_once('=')?;
        let (drawn, drawn_unit) = RulerScale::length(drawn)?;
        let (meant, meant_unit) = RulerScale::length(meant)?;
        Some(Self {
            drawn,
            drawn_unit,
            meant,
            meant_unit,
        })
    }

    /// In words, as a canvas keeps it: `1 in = 1 ft`.
    pub fn words(&self) -> String {
        let number = |value: f64| {
            let text = format!("{value:.4}");
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        };
        format!(
            "{} {} = {} {}",
            number(self.drawn),
            self.drawn_unit.abbreviation(),
            number(self.meant),
            self.meant_unit.abbreviation()
        )
    }
}

impl Default for RulerScale {
    /// Points, one to one.
    fn default() -> Self {
        Self {
            unit: Unit::Points,
            points_per_unit: 1.0,
        }
    }
}

impl RulerScale {
    /// Reads a scale as a canvas states it: `1 in = 1 ft`, a length on the
    /// canvas and the length it stands for. `None` for anything else,
    /// including a scale that is not a positive, finite number.
    pub fn parse(scale: &str) -> Option<Self> {
        let (drawn, meant) = scale.split_once('=')?;
        let (drawn, drawn_unit) = Self::length(drawn)?;
        let (meant, meant_unit) = Self::length(meant)?;
        let points_per_unit = drawn * drawn_unit.points() / meant;
        (points_per_unit.is_finite() && points_per_unit > 0.0).then_some(Self {
            unit: meant_unit,
            points_per_unit,
        })
    }

    /// A number and a unit: `1 in`, `2.5cm`.
    fn length(text: &str) -> Option<(f64, Unit)> {
        let text = text.trim();
        let split = text
            .find(|character: char| character.is_alphabetic())
            .unwrap_or(text.len());
        let (number, unit) = text.split_at(split);
        let number: f64 = number.trim().parse().ok()?;
        let unit = Unit::from_abbreviation(unit.trim())?;
        (number.is_finite() && number > 0.0).then_some((number, unit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_is_a_length_drawn_and_the_length_it_stands_for() {
        let plain = RulerScale::parse("1 in = 1 in").unwrap();
        assert_eq!(plain.unit, Unit::Inches);
        assert_eq!(plain.points_per_unit, 72.0);

        // A floor plan: an inch on the canvas is a foot.
        let plan = RulerScale::parse("1 in = 1 ft").unwrap();
        assert_eq!(plan.unit, Unit::Feet);
        assert_eq!(plan.points_per_unit, 72.0);

        let map = RulerScale::parse("2.5cm=100 m").unwrap();
        assert_eq!(map.unit, Unit::Metres);
        assert!((map.points_per_unit - 2.5 * 72.0 / 2.54 / 100.0).abs() < 1e-12);

        assert_eq!(
            RulerScale::parse("1 pt = 1 pt"),
            Some(RulerScale::default())
        );
    }

    #[test]
    fn what_is_not_a_scale_is_refused() {
        for bad in [
            "",
            "1 in",
            "1 in = ",
            "in = 1 ft",
            "1 furlong = 1 ft",
            "0 in = 1 ft",
            "1 in = 0 ft",
            "-1 in = 1 ft",
            "inf in = 1 ft",
            "nan in = 1 ft",
            "1 in = 1 ft = 1 m",
        ] {
            assert_eq!(RulerScale::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn units_have_their_lengths() {
        assert_eq!(Unit::Feet.points(), 864.0);
        assert!((Unit::Centimetres.points() - 28.346_456_692_913_385).abs() < 1e-9);
        for unit in [
            Unit::Points,
            Unit::Picas,
            Unit::Pixels,
            Unit::Inches,
            Unit::Feet,
            Unit::Yards,
            Unit::Miles,
            Unit::Millimetres,
            Unit::Centimetres,
            Unit::Metres,
            Unit::Kilometres,
        ] {
            assert_eq!(Unit::from_abbreviation(unit.abbreviation()), Some(unit));
        }
    }
}
