//! Colours.
//!
//! A colour keeps what the file said: its components, its colour model and
//! the name of its colour space. Nothing is converted on reading, so a Display
//! P3 or CMYK colour in a document that merely passes through is not altered.

use diagrand_format::plist_io::{Dictionary, Value};

use crate::raw::{self, Fields, Source, Written};

/// The components of a colour, in its own model. They are nominally 0 to 1 but
/// are not clamped: extended-range values occur in real files.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Components {
    Rgb {
        r: f64,
        g: f64,
        b: f64,
    },
    /// A white level: 0 is black.
    Gray {
        w: f64,
    },
    Cmyk {
        c: f64,
        m: f64,
        y: f64,
        k: f64,
    },
}

/// A colour as a document stores it.
#[derive(Debug, Clone, PartialEq)]
pub struct Color {
    pub components: Components,
    pub alpha: f64,
    /// The colour space: `srgb`, `gg22` (generic grey), another short name, or
    /// the SHA-1 of an ICC profile held in the document. `None` in old files.
    pub space: Option<String>,
    source: Source,
}

impl Color {
    /// An opaque sRGB colour.
    pub fn srgb(r: f64, g: f64, b: f64) -> Self {
        Self {
            components: Components::Rgb { r, g, b },
            alpha: 1.0,
            space: Some("srgb".into()),
            source: Source::New,
        }
    }

    pub fn black() -> Self {
        Self::srgb(0.0, 0.0, 0.0)
    }

    pub fn white() -> Self {
        Self::srgb(1.0, 1.0, 1.0)
    }

    /// Whether a plist value is a colour this type understands. Pattern
    /// colours and catalogue colours are not, and are left alone.
    pub(crate) fn understands(value: &Value) -> bool {
        value
            .as_dictionary()
            .is_some_and(|dict| components(dict).is_some())
    }

    pub(crate) fn read(dict: &Dictionary) -> Option<Self> {
        Some(Self {
            components: components(dict)?,
            alpha: raw::number(dict, "a").unwrap_or(1.0),
            space: raw::string(dict, "space"),
            source: Source::read(dict, |_, _| false),
        })
    }

    /// Reads the colour under a key, if there is one this type understands.
    pub(crate) fn read_key(dict: &Dictionary, key: &str) -> Option<Self> {
        raw::dictionary(dict, key).and_then(Self::read)
    }

    fn canonical(&self) -> Dictionary {
        let mut fields = Fields::default();
        match self.components {
            Components::Rgb { r, g, b } => {
                fields.real("r", r);
                fields.real("g", g);
                fields.real("b", b);
            }
            Components::Gray { w } => fields.real("w", w),
            Components::Cmyk { c, m, y, k } => {
                fields.real("c", c);
                fields.real("m", m);
                fields.real("y", y);
                fields.real("k", k);
            }
        }
        fields.real_unless("a", self.alpha, 1.0);
        fields.optional_string("space", self.space.as_deref());
        fields.finish()
    }

    pub(crate) fn write(&self) -> Option<Written> {
        let mut written = raw::merge(
            &self.source,
            |dict| {
                Self::read(dict)
                    .map(|color| color.canonical())
                    .unwrap_or_default()
            },
            self.canonical(),
        );
        if written.changed {
            // An archived NSColor restates the colour and outranks the plain
            // components, so it must not outlive a change to them.
            written.dict.remove("archive");
        }
        written.unless_empty(&self.source)
    }

    pub(crate) fn forget_source(&mut self) {
        self.source = Source::New;
    }

    /// Whether two colours are the same colour, wherever they came from.
    pub fn same(&self, other: &Color) -> bool {
        self.components == other.components
            && self.alpha == other.alpha
            && self.space == other.space
    }

    /// The colour as 8-bit red, green, blue and alpha.
    ///
    /// The components are used as they stand: no ICC profile is applied, and
    /// CMYK is converted naively. Good enough to name a colour in a listing;
    /// rendering will convert properly.
    pub fn to_rgba8(&self) -> [u8; 4] {
        let (r, g, b) = match self.components {
            Components::Rgb { r, g, b } => (r, g, b),
            Components::Gray { w } => (w, w, w),
            Components::Cmyk { c, m, y, k } => (
                (1.0 - c) * (1.0 - k),
                (1.0 - m) * (1.0 - k),
                (1.0 - y) * (1.0 - k),
            ),
        };
        [r, g, b, self.alpha].map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    /// `#RRGGBB`, or `#RRGGBBAA` when the colour is not opaque.
    pub fn hex(&self) -> String {
        let [r, g, b, a] = self.to_rgba8();
        if a == 255 {
            format!("#{r:02X}{g:02X}{b:02X}")
        } else {
            format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
        }
    }
}

fn components(dict: &Dictionary) -> Option<Components> {
    let get = |key| raw::number(dict, key);
    if let (Some(r), Some(g), Some(b)) = (get("r"), get("g"), get("b")) {
        Some(Components::Rgb { r, g, b })
    } else if let Some(w) = get("w") {
        Some(Components::Gray { w })
    } else if let (Some(c), Some(m), Some(y), Some(k)) = (get("c"), get("m"), get("y"), get("k")) {
        Some(Components::Cmyk { c, m, y, k })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict(entries: &[(&str, Value)]) -> Dictionary {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    fn written(color: &Color) -> Dictionary {
        color.write().unwrap().dict
    }

    #[test]
    fn reads_every_model() {
        let rgb = Color::read(&dict(&[
            ("r", Value::Real(1.0)),
            ("g", Value::Real(0.5)),
            ("b", Value::Real(0.0)),
            ("a", Value::Real(0.25)),
            ("space", "srgb".into()),
        ]))
        .unwrap();
        assert_eq!(
            rgb.components,
            Components::Rgb {
                r: 1.0,
                g: 0.5,
                b: 0.0
            }
        );
        assert_eq!(rgb.alpha, 0.25);
        assert_eq!(rgb.space.as_deref(), Some("srgb"));
        assert_eq!(rgb.hex(), "#FF800040");

        // Text and grid colours write their components as strings.
        let gray = Color::read(&dict(&[("w", "0".into()), ("space", "gg22".into())])).unwrap();
        assert_eq!(gray.components, Components::Gray { w: 0.0 });
        assert_eq!(gray.hex(), "#000000");

        let cmyk = Color::read(&dict(&[
            ("c", "0".into()),
            ("m", "1".into()),
            ("y", "1".into()),
            ("k", "0".into()),
        ]))
        .unwrap();
        assert_eq!(cmyk.hex(), "#FF0000");
    }

    #[test]
    fn leaves_other_colours_alone() {
        let pattern = Value::Dictionary(dict(&[("tiff", Value::Data(vec![1, 2, 3]))]));
        assert!(!Color::understands(&pattern));
        assert!(!Color::understands(&"red".into()));
        assert!(Color::understands(&Value::Dictionary(dict(&[(
            "w",
            1.into()
        )]))));
    }

    #[test]
    fn out_of_range_components_are_kept_but_shown_clamped() {
        let color = Color::read(&dict(&[
            ("r", Value::Real(1.0115)),
            ("g", Value::Real(-0.18)),
            ("b", Value::Real(0.0)),
        ]))
        .unwrap();
        assert_eq!(
            color.components,
            Components::Rgb {
                r: 1.0115,
                g: -0.18,
                b: 0.0
            }
        );
        assert_eq!(color.hex(), "#FF0000");
    }

    #[test]
    fn an_unchanged_colour_is_written_as_read() {
        let original = dict(&[
            ("archive", Value::Data(vec![9; 40])),
            ("r", "0.949754".into()),
            ("g", "0".into()),
            ("b", "0".into()),
        ]);
        let color = Color::read(&original).unwrap();
        assert_eq!(written(&color), original);
    }

    #[test]
    fn a_changed_colour_drops_its_archive() {
        let original = dict(&[
            ("archive", Value::Data(vec![9; 40])),
            ("r", "0.949754".into()),
            ("g", "0".into()),
            ("b", "0".into()),
        ]);
        let mut color = Color::read(&original).unwrap();
        color.components = Components::Rgb {
            r: 0.0,
            g: 0.0,
            b: 1.0,
        };
        assert_eq!(
            written(&color),
            dict(&[
                ("r", Value::Real(0.0)),
                ("g", "0".into()),
                ("b", Value::Real(1.0)),
            ])
        );
    }

    #[test]
    fn a_new_colour_is_written_in_the_plain_form() {
        assert_eq!(
            written(&Color::srgb(0.5, 0.25, 1.0)),
            dict(&[
                ("r", Value::Real(0.5)),
                ("g", Value::Real(0.25)),
                ("b", Value::Real(1.0)),
                ("space", "srgb".into()),
            ])
        );
    }

    #[test]
    fn changing_the_model_removes_the_old_components() {
        let mut color =
            Color::read(&dict(&[("w", "0.5".into()), ("space", "gg22".into())])).unwrap();
        color.components = Components::Rgb {
            r: 1.0,
            g: 0.0,
            b: 0.0,
        };
        color.space = Some("srgb".into());
        assert_eq!(
            written(&color),
            dict(&[
                ("r", Value::Real(1.0)),
                ("g", Value::Real(0.0)),
                ("b", Value::Real(0.0)),
                ("space", "srgb".into()),
            ])
        );
    }
}
