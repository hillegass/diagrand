//! A brand: how an organization's diagrams look, for the program to make
//! easy (the owner's design, 3 December 2026). Its colors, which are the
//! palette colors are picked from; its fonts; and its named styles, each a
//! set of properties as `diagrand set` takes them. One brand is in use at
//! a time, the program's and not a document's; nothing in a brand is ever
//! written into a document, and nothing off the brand is ever refused or
//! marked: what is on it is only first and nearest to hand.
//!
//! A brand is kept as TOML, for people to edit by hand:
//!
//! ```toml
//! name = "Acme"
//! background = "#FFFFFF"
//!
//! [[color]]
//! name = "Navy"
//! hex = "#1F4E79"
//!
//! [[font]]
//! name = "Body"
//! family = "Helvetica Neue"
//! size = 14
//!
//! [[style]]
//! name = "Process"
//! shape = "RoundRect"
//! "fill.color" = "#DAE8FC"
//! "stroke.width" = 1
//! ```
//!
//! A style may say what it is `for`: `"shapes"`, `"lines"` or `"text"`
//! (words with no box), or a list of them. A drawing tool begins in the
//! first style for what it makes; a style that says nothing is offered
//! wherever all its settings apply.
//!
//! A style's settings are read in the order they are written. A property
//! whose name has a dot in it is quoted, since TOML would otherwise take
//! `fill.color` for a table inside `fill`, which is a property too. A GIMP
//! palette file is read as a brand with colors and nothing else, which is
//! what a palette was before brands took their place.

use std::sync::Arc;

use diagrand_model::{Canvas, Graphic};

use crate::palette::{LARGEST_FILE, MOST_COLORS, Palette, Swatch};
use crate::properties;
use crate::session::Command;

/// A font of a brand: what it is for, and the family and size.
#[derive(Debug, Clone, PartialEq)]
pub struct BrandFont {
    pub name: String,
    pub family: String,
    pub size: Option<f64>,
}

/// What a style of a brand is for: what a drawing tool makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleFor {
    Shapes,
    Lines,
    /// Words with no box, as the text tool makes them.
    Text,
}

impl StyleFor {
    /// As a brand file says it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Shapes => "shapes",
            Self::Lines => "lines",
            Self::Text => "text",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        [Self::Shapes, Self::Lines, Self::Text]
            .into_iter()
            .find(|kind| kind.word().eq_ignore_ascii_case(word.trim()))
    }
}

/// A named style of a brand: what it is for (nothing said, wherever it
/// applies), and its settings, each a property's name and a value as
/// `diagrand set` takes it, in the order they are written.
#[derive(Debug, Clone, PartialEq)]
pub struct BrandStyle {
    pub name: String,
    pub for_: Vec<StyleFor>,
    pub settings: Vec<(String, String)>,
}

impl BrandStyle {
    /// Its settings as properties and values: those that name no property,
    /// or give one a value it does not take, are passed over.
    pub fn values(&self) -> Vec<(&'static properties::Property, properties::Value)> {
        self.settings
            .iter()
            .filter_map(|(name, text)| {
                let property = properties::find(name)?;
                Some((property, property.parse(text).ok()?))
            })
            .collect()
    }

    /// Whether every setting it has applies to a graphic.
    pub fn fits(&self, graphic: &Graphic) -> bool {
        self.values()
            .iter()
            .all(|(property, _)| property.read(graphic).is_some())
    }

    /// Whether it is for what a tool makes: it says so, or it says nothing
    /// and fits the tool's own graphic.
    pub fn is_for(&self, kind: StyleFor, graphic: &Graphic) -> bool {
        if self.for_.is_empty() {
            self.fits(graphic)
        } else {
            self.for_.contains(&kind)
        }
    }

    /// Gives a graphic that need be on no canvas each setting that applies
    /// to it. A color for a fill or a stroke there is none of turns it on,
    /// unless the style says otherwise. Returns whether anything changed.
    pub fn give(&self, graphic: &mut Graphic) -> bool {
        let before = graphic.clone();
        let values = self.values();
        let says = |name: &str| values.iter().any(|(property, _)| property.name == name);
        for (color, switch, off, on) in [
            ("fill.color", "fill", "none", "solid"),
            ("stroke.color", "stroke", "none", "single"),
            ("stroke.width", "stroke", "none", "single"),
        ] {
            if says(color)
                && !says(switch)
                && let Some(switch) = properties::find(switch)
                && switch.read(graphic).as_deref() == Some(off)
            {
                properties::set_on(graphic, switch, &properties::Value::Choice(on.to_owned()));
            }
        }
        for (property, value) in &values {
            properties::set_on(graphic, property, value);
        }
        *graphic != before
    }

    /// The commands that give graphics on a canvas this style, a `Set` to
    /// each setting, given only to those it applies to (to a group, to
    /// whatever in it it applies to). Empty if it applies to none of them.
    /// Run together, they are one step.
    pub fn commands(&self, index: usize, canvas: &Canvas, ids: &[i64]) -> Vec<Command> {
        let mut values = self.values();
        // A fill or stroke turned on by its color, as `give` does.
        let says = |values: &[(&'static properties::Property, properties::Value)], name: &str| {
            values.iter().any(|(property, _)| property.name == name)
        };
        for (color, switch, on) in [
            ("fill.color", "fill", "solid"),
            ("stroke.color", "stroke", "single"),
            ("stroke.width", "stroke", "single"),
        ] {
            if says(&values, color)
                && !says(&values, switch)
                && let Some(switch) = properties::find(switch)
            {
                values.insert(0, (switch, properties::Value::Choice(on.to_owned())));
            }
        }
        let mut commands = Vec::new();
        for (property, value) in values {
            let takes = |graphic: &Graphic| {
                let mut any = false;
                graphic.walk(0, &mut |inner: &Graphic, _| {
                    any |= property.read(inner).is_some();
                });
                any
            };
            let graphics: Vec<i64> = ids
                .iter()
                .copied()
                .filter(|&id| canvas.find(id).is_some_and(takes))
                .filter(|&id| {
                    // A switch is turned on only where it is off.
                    !matches!(property.name, "fill" | "stroke")
                        || canvas
                            .find(id)
                            .and_then(|graphic| property.read(graphic))
                            .is_none_or(|now| now == "none")
                })
                .collect();
            if !graphics.is_empty() {
                commands.push(Command::Set {
                    canvas: index,
                    graphics,
                    property: property.name.to_owned(),
                    value,
                });
            }
        }
        commands
    }

    /// The style given to a graphic, made anew.
    pub fn on(&self, graphic: &Graphic) -> Arc<Graphic> {
        let mut made = graphic.clone();
        self.give(&mut made);
        Arc::new(made)
    }
}

/// A brand.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Brand {
    pub name: String,
    /// The color new canvases are given, as red, green and blue.
    pub background: Option<[u8; 3]>,
    pub colors: Vec<Swatch>,
    pub fonts: Vec<BrandFont>,
    pub styles: Vec<BrandStyle>,
}

/// The most fonts, and styles, a brand is read with.
pub const MOST_FONTS: usize = 64;
pub const MOST_STYLES: usize = 256;

impl Brand {
    /// The brands that come with the program (the owner's design, 3
    /// December 2026): `Light`, the one it begins with, and `Dark`. Each is
    /// kept as a brand file is, which makes them examples of one.
    pub fn standard() -> Vec<Self> {
        vec![Self::light(), Self::dark()]
    }

    /// White canvases; pale colors; a font without serifs and one with;
    /// rectangles with corners a little rounded; borders and lines two
    /// points wide in dark gray; black words; no shadows.
    pub fn light() -> Self {
        Self::parse(include_str!("brands/light.toml"), "Light").expect("Light is a brand")
    }

    /// Black canvases; deep colors; the same fonts; rectangles filled in
    /// dark gray with thin white borders; white lines two points wide;
    /// white words; no shadows.
    pub fn dark() -> Self {
        Self::parse(include_str!("brands/dark.toml"), "Dark").expect("Dark is a brand")
    }

    /// A brand of a palette's colors, and nothing else.
    pub fn from_palette(palette: Palette) -> Self {
        Self {
            name: palette.name,
            background: None,
            colors: palette.colors,
            fonts: Vec::new(),
            styles: Vec::new(),
        }
    }

    /// The first style for what a tool makes, `graphic` being one such as
    /// it makes: the first that says it is for that, or else the first that
    /// says nothing and fits.
    pub fn first_for(&self, kind: StyleFor, graphic: &Graphic) -> Option<&BrandStyle> {
        self.styles
            .iter()
            .find(|style| style.for_.contains(&kind))
            .or_else(|| {
                self.styles
                    .iter()
                    .find(|style| style.for_.is_empty() && style.fits(graphic))
            })
    }

    /// Its colors as a palette, which is what colors are picked from.
    pub fn palette(&self) -> Palette {
        Palette {
            name: self.name.clone(),
            colors: self.colors.clone(),
        }
    }

    /// Whether a color is among its colors.
    pub fn has(&self, rgb: [u8; 3]) -> bool {
        self.colors.iter().any(|swatch| swatch.rgb == rgb)
    }

    /// Adds a color, named for what it looks like. Returns whether it was
    /// added: not if it is there, or there are as many as there may be.
    pub fn add(&mut self, rgb: [u8; 3]) -> bool {
        let mut palette = self.palette();
        let added = palette.add(rgb);
        self.colors = palette.colors;
        added
    }

    /// Takes a color out. Returns whether it was there.
    pub fn remove(&mut self, rgb: [u8; 3]) -> bool {
        let had = self.colors.len();
        self.colors.retain(|swatch| swatch.rgb != rgb);
        self.colors.len() != had
    }

    /// Reads a brand from what a file holds: TOML, or a GIMP palette.
    /// `called` is its name if it says none, from the file's name. What
    /// cannot be read is said; parts it does not know are passed over.
    pub fn parse(text: &str, called: &str) -> Result<Self, String> {
        if text.len() as u64 > LARGEST_FILE {
            return Err("it is too large to be a brand".into());
        }
        if text.trim_start().starts_with("GIMP Palette") {
            return Palette::parse(text, called).map(Self::from_palette);
        }
        let table: toml::Table = text
            .parse()
            .map_err(|error: toml::de::Error| format!("it is not a brand: {}", error.message()))?;
        let words = |value: &toml::Value| -> Option<String> {
            match value {
                toml::Value::String(text) => Some(text.clone()),
                toml::Value::Integer(number) => Some(number.to_string()),
                toml::Value::Float(number) => Some(number.to_string()),
                toml::Value::Boolean(yes) => Some(if *yes { "yes" } else { "no" }.to_owned()),
                _ => None,
            }
        };
        let name = table
            .get("name")
            .and_then(toml::Value::as_str)
            .map(tidy)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| tidy(called));
        let tables = |key: &str| -> Vec<&toml::Table> {
            table
                .get(key)
                .and_then(toml::Value::as_array)
                .map(|items| items.iter().filter_map(toml::Value::as_table).collect())
                .unwrap_or_default()
        };
        let mut colors: Vec<Swatch> = Vec::new();
        for color in tables("color") {
            let Some(rgb) = color.get("hex").and_then(toml::Value::as_str).and_then(hex) else {
                continue;
            };
            if colors.iter().any(|had| had.rgb == rgb) || colors.len() >= MOST_COLORS {
                continue;
            }
            let name = color
                .get("name")
                .and_then(toml::Value::as_str)
                .map(tidy)
                .unwrap_or_default();
            colors.push(Swatch { name, rgb });
        }
        let fonts = tables("font")
            .into_iter()
            .filter_map(|font| {
                Some(BrandFont {
                    name: font
                        .get("name")
                        .and_then(toml::Value::as_str)
                        .map(tidy)
                        .unwrap_or_default(),
                    family: font.get("family").and_then(toml::Value::as_str).map(tidy)?,
                    size: font
                        .get("size")
                        .and_then(|size| size.as_float().or(size.as_integer().map(|n| n as f64)))
                        .filter(|size| size.is_finite() && *size > 0.0),
                })
            })
            .take(MOST_FONTS)
            .collect();
        let styles = tables("style")
            .into_iter()
            .filter_map(|style| {
                let name = style
                    .get("name")
                    .and_then(toml::Value::as_str)
                    .map(tidy)
                    .filter(|name| !name.is_empty())?;
                let settings = style
                    .iter()
                    .filter(|(key, _)| !matches!(key.as_str(), "name" | "for"))
                    .filter_map(|(key, value)| Some((key.clone(), words(value)?)))
                    .collect();
                let for_ = match style.get("for") {
                    Some(toml::Value::String(word)) => {
                        StyleFor::from_word(word).into_iter().collect()
                    }
                    Some(toml::Value::Array(words)) => {
                        let mut kinds: Vec<StyleFor> = Vec::new();
                        for kind in words
                            .iter()
                            .filter_map(toml::Value::as_str)
                            .filter_map(StyleFor::from_word)
                        {
                            if !kinds.contains(&kind) {
                                kinds.push(kind);
                            }
                        }
                        kinds
                    }
                    _ => Vec::new(),
                };
                Some(BrandStyle {
                    name,
                    for_,
                    settings,
                })
            })
            .take(MOST_STYLES)
            .collect();
        let background = table
            .get("background")
            .and_then(toml::Value::as_str)
            .and_then(hex);
        Ok(Self {
            name,
            background,
            colors,
            fonts,
            styles,
        })
    }

    /// The brand as its file holds it, in TOML.
    pub fn write(&self) -> String {
        let quoted = |text: &str| toml::Value::String(text.to_owned()).to_string();
        let key = |name: &str| {
            let bare = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if bare { name.to_owned() } else { quoted(name) }
        };
        let value = |text: &str| match text.parse::<f64>() {
            Ok(number) if number.is_finite() && !text.starts_with('+') => text.to_owned(),
            _ => quoted(text),
        };
        let mut out = String::new();
        out.push_str("# A brand for Diagrand: its colors, fonts and named styles.\n");
        out.push_str("# A style's settings are properties as `diagrand set` takes them;\n");
        out.push_str("# `diagrand properties` lists them.\n\n");
        out.push_str(&format!("name = {}\n", quoted(&self.name)));
        if let Some([red, green, blue]) = self.background {
            out.push_str(&format!(
                "background = \"#{red:02X}{green:02X}{blue:02X}\"\n"
            ));
        }
        for color in &self.colors {
            out.push_str("\n[[color]]\n");
            if !color.name.is_empty() {
                out.push_str(&format!("name = {}\n", quoted(&color.name)));
            }
            out.push_str(&format!("hex = {}\n", quoted(&color.hex())));
        }
        for font in &self.fonts {
            out.push_str("\n[[font]]\n");
            out.push_str(&format!("name = {}\n", quoted(&font.name)));
            out.push_str(&format!("family = {}\n", quoted(&font.family)));
            if let Some(size) = font.size {
                out.push_str(&format!("size = {size}\n"));
            }
        }
        for style in &self.styles {
            out.push_str("\n[[style]]\n");
            out.push_str(&format!("name = {}\n", quoted(&style.name)));
            match style.for_.as_slice() {
                [] => {}
                [one] => out.push_str(&format!("for = {}\n", quoted(one.word()))),
                many => {
                    let words: Vec<String> = many.iter().map(|kind| quoted(kind.word())).collect();
                    out.push_str(&format!("for = [{}]\n", words.join(", ")));
                }
            }
            for (name, setting) in &style.settings {
                out.push_str(&format!("{} = {}\n", key(name), value(setting)));
            }
        }
        out
    }
}

/// A color written `#RRGGBB`.
fn hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// A name fit to show: no control characters, nothing that turns the
/// direction of the text, and not too long.
fn tidy(name: &str) -> String {
    crate::palette::tidy_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brand_is_read_and_written_back_the_same() {
        let text = r##"
name = "Acme"

[[color]]
name = "Navy"
hex = "#1F4E79"

[[color]]
hex = "#F2A900"

[[font]]
name = "Body"
family = "Helvetica Neue"
size = 14

[[font]]
name = "Headings"
family = "Georgia"

[[style]]
name = "Process"
for = "shapes"
shape = "RoundRect"
"fill.color" = "#DAE8FC"
"stroke.width" = 1
shadow = false
"##;
        let brand = Brand::parse(text, "acme").unwrap();
        assert_eq!(brand.name, "Acme");
        assert_eq!(brand.colors.len(), 2);
        assert_eq!(brand.colors[0].rgb, [0x1F, 0x4E, 0x79]);
        assert_eq!(brand.fonts[0].family, "Helvetica Neue");
        assert_eq!(brand.fonts[0].size, Some(14.0));
        // As many fonts as it likes, in the order written.
        assert_eq!(brand.fonts.len(), 2);
        assert_eq!(brand.fonts[1].family, "Georgia");
        assert_eq!(brand.fonts[1].size, None);
        let style = &brand.styles[0];
        assert_eq!(style.name, "Process");
        assert_eq!(style.for_, [StyleFor::Shapes]);
        // In the order written, values as `set` takes them.
        assert_eq!(
            style.settings,
            [
                ("shape".to_owned(), "RoundRect".to_owned()),
                ("fill.color".to_owned(), "#DAE8FC".to_owned()),
                ("stroke.width".to_owned(), "1".to_owned()),
                ("shadow".to_owned(), "no".to_owned()),
            ]
        );
        // Written and read again, it is the same brand.
        let again = Brand::parse(&brand.write(), "x").unwrap();
        assert_eq!(again, brand);
    }

    #[test]
    fn a_style_is_given_to_what_it_applies_to_in_one_step() {
        use crate::session::Session;
        let default = Brand::light();
        let shape = default.first_for(StyleFor::Shapes, &dummy_line()).unwrap();
        assert_eq!(shape.name, "Shape");
        let line = default.first_for(StyleFor::Lines, &dummy_line()).unwrap();
        assert_eq!(line.name, "Line");
        assert_eq!(
            default
                .first_for(StyleFor::Text, &dummy_line())
                .unwrap()
                .name,
            "Text"
        );
        assert!(!shape.fits(&dummy_line()), "a line has no outline");
        assert!(line.fits(&dummy_line()));

        let mut session = Session::new(example());
        let canvas = &session.document().canvases[0];
        let mut ids = Vec::new();
        canvas.walk(|graphic, depth| {
            if depth == 0 {
                ids.push(graphic.id);
            }
        });
        let commands = shape.commands(0, canvas, &ids);
        assert!(!commands.is_empty());
        session.apply(&Command::Together(commands)).unwrap();
        let canvas = &session.document().canvases[0];
        let read = |graphic: &Graphic, name: &str| properties::find(name)?.read(graphic);
        let mut shapes = 0;
        canvas.walk(|graphic, _| {
            if graphic
                .as_shape()
                .is_some_and(|shape| shape.label_of.is_none())
                && read(graphic, "stroke").as_deref() != Some("none")
            {
                shapes += 1;
                assert_eq!(read(graphic, "stroke.width").as_deref(), Some("2"));
                assert_eq!(read(graphic, "shadow").as_deref(), Some("no"));
                assert_eq!(read(graphic, "shape").as_deref(), Some("Rectangle"));
            }
        });
        assert!(shapes > 0);
        // One step to undo.
        session.undo();
        assert!(!session.can_undo());
    }

    fn example() -> diagrand_model::Document {
        diagrand_model::Document::from_plist(&crate::example::showcase().data)
            .unwrap()
            .document
    }

    fn dummy_line() -> Graphic {
        let document = example();
        let mut found = None;
        for canvas in &document.canvases {
            canvas.walk(|graphic, _| {
                if found.is_none() && graphic.as_line().is_some() {
                    found = Some(graphic.clone());
                }
            });
        }
        found.expect("the example has a line")
    }

    #[test]
    fn a_palette_is_a_brand_of_colors_alone() {
        let gimp = "GIMP Palette\nName: Warm\n#\n255 0 0 Red\n";
        let brand = Brand::parse(gimp, "warm").unwrap();
        assert_eq!(brand.name, "Warm");
        assert_eq!(brand.colors.len(), 1);
        assert!(brand.fonts.is_empty() && brand.styles.is_empty());
        let names: Vec<String> = Brand::standard()
            .into_iter()
            .map(|brand| brand.name)
            .collect();
        assert_eq!(names, ["Light", "Dark"]);
    }

    #[test]
    fn light_and_dark_come_with_the_program() {
        let (light, dark) = (Brand::light(), Brand::dark());
        assert_eq!((light.name.as_str(), dark.name.as_str()), ("Light", "Dark"));
        assert_eq!(light.background, Some([255, 255, 255]));
        assert_eq!(dark.background, Some([0, 0, 0]));
        for brand in [&light, &dark] {
            assert_eq!(brand.colors.len(), 11, "{}", brand.name);
            let families: Vec<&str> = brand
                .fonts
                .iter()
                .map(|font| font.family.as_str())
                .collect();
            assert_eq!(families, ["Helvetica Neue", "Georgia"]);
            // Every setting names a property and gives it a value it takes.
            for style in &brand.styles {
                assert_eq!(style.values().len(), style.settings.len(), "{}", style.name);
            }
            // Written and read again, it is the same.
            assert_eq!(Brand::parse(&brand.write(), "x").unwrap(), *brand);
        }
        let style = |brand: &Brand, name: &str| {
            brand
                .styles
                .iter()
                .find(|style| style.name == name)
                .unwrap()
                .settings
                .clone()
        };
        let has = |brand: &Brand, name: &str, pair: (&str, &str)| {
            style(brand, name).contains(&(pair.0.to_owned(), pair.1.to_owned()))
        };
        // Light: rectangles, rounded a little; dark gray two points wide;
        // black words; no shadows.
        assert!(has(&light, "Shape", ("shape", "Rectangle")));
        assert!(has(&light, "Shape", ("stroke.corner", "4")));
        for name in ["Shape", "Line"] {
            assert!(has(&light, name, ("shadow", "no")));
            assert!(has(&light, name, ("stroke.width", "2")));
            assert!(has(&light, name, ("stroke.color", "#666666")));
        }
        assert!(has(&light, "Text", ("text.color", "#000000")));
        // Dark: dark gray shapes with thin white borders, white lines,
        // white words.
        assert!(has(&dark, "Shape", ("fill.color", "#333333")));
        assert!(has(&dark, "Shape", ("stroke.width", "1")));
        assert!(has(&dark, "Shape", ("stroke.color", "#FFFFFF")));
        assert!(has(&dark, "Shape", ("text.color", "#FFFFFF")));
        assert!(has(&dark, "Line", ("stroke.color", "#FFFFFF")));
        assert!(has(&dark, "Text", ("text.color", "#FFFFFF")));
        for name in ["Shape", "Line"] {
            assert!(has(&dark, name, ("shadow", "no")));
        }
    }

    #[test]
    fn what_is_not_a_brand_is_said_to_be_none() {
        assert!(Brand::parse("name = ", "x").is_err());
        // What it does not know is passed over.
        let odd = Brand::parse("name = \"Odd\"\n[[color]]\nhex = \"blue\"\n", "x").unwrap();
        assert!(odd.colors.is_empty());
        // With no name, it is named for its file.
        assert_eq!(Brand::parse("", "Plain").unwrap().name, "Plain");
    }
}
