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
//! family = ["Helvetica Neue", "Inter"]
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

use crate::properties;
use crate::session::Command;

/// The most colors taken from a file. More are passed over.
pub const MOST_COLORS: usize = 256;

/// The most characters kept of a name, a palette's or a color's.
const MOST_NAME: usize = 64;

/// The largest file read as a palette, in bytes.
pub const LARGEST_FILE: u64 = 256 * 1024;

/// One color of a palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swatch {
    /// What the color is called, if anything: `Light gray`.
    pub name: String,
    /// Red, green and blue in sRGB.
    pub rgb: [u8; 3],
}

impl Swatch {
    /// The color as `set` takes it: `#RRGGBB`.
    pub fn hex(&self) -> String {
        let [red, green, blue] = self.rgb;
        format!("#{red:02X}{green:02X}{blue:02X}")
    }
}

/// A font of a brand: what it is for, and the family and size.
#[derive(Debug, Clone, PartialEq)]
pub struct BrandFont {
    pub name: String,
    /// The family it is set in where the machine has it.
    pub family: String,
    /// Families to use, in turn, where the machine has not the first: a
    /// brand file gives them all as a list, `family = ["Helvetica Neue",
    /// "Inter"]` (the owner's wish, 3 December 2026).
    pub fallbacks: Vec<String>,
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

    /// What a graphic is, as a style would be for it: a line a line,
    /// words with no box (no fill, no stroke, and a box that fits them)
    /// text, any other shape a shape. A label, a group or a table is none
    /// of them.
    pub fn of(graphic: &Graphic) -> Option<Self> {
        match &graphic.kind {
            diagrand_model::GraphicKind::Line(_) => Some(Self::Lines),
            diagrand_model::GraphicKind::Shape(shape) if shape.label_of.is_some() => None,
            diagrand_model::GraphicKind::Shape(shape) => Some(
                if shape.text_fit == diagrand_model::TextFit::ResizeBoth
                    && !graphic.style.fill.draws
                    && !graphic.style.stroke.draws
                {
                    Self::Text
                } else {
                    Self::Shapes
                },
            ),
            _ => None,
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        [Self::Shapes, Self::Lines, Self::Text]
            .into_iter()
            .find(|kind| kind.word().eq_ignore_ascii_case(word.trim()))
    }
}

impl BrandFont {
    /// The name a document gives the font by, where nothing better is
    /// known: its family with no spaces, as a PostScript name is written
    /// ("Helvetica Neue" as `HelveticaNeue`).
    pub fn postscript(&self) -> String {
        self.family.replace(' ', "")
    }

    /// Its families, the first and then its fallbacks.
    pub fn families(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.family.as_str()).chain(self.fallbacks.iter().map(String::as_str))
    }

    /// The family it is set in on a machine: the first of its families
    /// the machine has (`installed`), or with none of them the first,
    /// which the machine draws in a font of its own. Says which, and
    /// whether the machine has it.
    pub fn chosen(&self, installed: &mut dyn FnMut(&str) -> bool) -> (&str, bool) {
        match self.families().find(|family| installed(family)) {
            Some(family) => (family, true),
            None => (&self.family, false),
        }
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

    /// Whether a graphic has this style already: giving it would change
    /// none of what the style says, nor turn a fill or a stroke on or off.
    /// Whatever else the graphic has does not count, since a style changes
    /// only what it says (the owner's rule, 4 December 2026). A group has
    /// it where everything in it that the style is for has it, and there
    /// is something.
    pub fn is_on(&self, graphic: &Graphic) -> bool {
        let values = self.values();
        if values.is_empty() {
            return false;
        }
        let mut read: Vec<&'static properties::Property> =
            values.iter().map(|(property, _)| *property).collect();
        for switch in ["fill", "stroke"] {
            if let Some(switch) = properties::find(switch)
                && !read.iter().any(|property| property.name == switch.name)
            {
                read.push(switch);
            }
        }
        let (mut any, mut all) = (false, true);
        graphic.walk(0, &mut |inner: &Graphic, _| {
            let for_it = StyleFor::of(inner)
                .is_some_and(|kind| self.for_.is_empty() || self.for_.contains(&kind));
            if !for_it
                || !values
                    .iter()
                    .any(|(property, _)| property.read(inner).is_some())
            {
                return;
            }
            any = true;
            let mut given = inner.clone();
            self.give(&mut given);
            all &= read
                .iter()
                .all(|property| property.read(inner) == property.read(&given));
        });
        any && all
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

    /// The commands that give this style to those of some graphics on a
    /// canvas that it is for: a shape, a line or words with no box where it
    /// says it is for that, or where it says nothing; and a group or a
    /// table, by whatever in it the style applies to. A label is never
    /// given it. Empty if it would give nothing to any of them. This is
    /// what the window does to what is selected and the command line to
    /// what it has just made.
    pub fn given_to(&self, index: usize, canvas: &Canvas, ids: &[i64]) -> Vec<Command> {
        let for_it: Vec<i64> = ids
            .iter()
            .copied()
            .filter(|&id| {
                canvas.find(id).is_some_and(|graphic| {
                    matches!(
                        graphic.kind,
                        diagrand_model::GraphicKind::Group(_)
                            | diagrand_model::GraphicKind::Table(_)
                    ) || StyleFor::of(graphic)
                        .is_some_and(|kind| self.for_.is_empty() || self.for_.contains(&kind))
                })
            })
            .collect();
        self.commands(index, canvas, &for_it)
    }

    /// Whether [`given_to`](Self::given_to) would give anything to those
    /// graphics, worked out without making the commands: cheap enough to
    /// ask each time the window's menus and inspector are built.
    pub fn applies_to(&self, canvas: &Canvas, ids: &[i64]) -> bool {
        let values = self.values();
        if values.is_empty() {
            return false;
        }
        ids.iter().filter_map(|id| canvas.find(*id)).any(|graphic| {
            let for_it = matches!(
                graphic.kind,
                diagrand_model::GraphicKind::Group(_) | diagrand_model::GraphicKind::Table(_)
            ) || StyleFor::of(graphic)
                .is_some_and(|kind| self.for_.is_empty() || self.for_.contains(&kind));
            if !for_it {
                return false;
            }
            let mut takes = false;
            graphic.walk(0, &mut |inner: &Graphic, _| {
                takes |= values
                    .iter()
                    .any(|(property, _)| property.read(inner).is_some());
            });
            takes
        })
    }

    /// The style given to a graphic, made anew.
    pub fn on(&self, graphic: &Graphic) -> Arc<Graphic> {
        let mut made = graphic.clone();
        self.give(&mut made);
        Arc::new(made)
    }
}

/// Lines of a brand's text, the first and the last, counting from 1.
pub type Lines = (usize, usize);

/// Where the things a brand has are in its text ([`Brand::places`]): the
/// lines of each, in the brand's order, where they could be found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Places {
    pub background: Option<Lines>,
    pub colors: Vec<Option<Lines>>,
    pub fonts: Vec<Option<Lines>>,
    pub styles: Vec<Option<Lines>>,
}

/// Something worth saying of a brand's text ([`Brand::remarks`]), and the
/// lines of the text it is about, where they could be found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remark {
    pub words: String,
    pub lines: Option<Lines>,
}

/// A table of a brand's text as it is written, under a heading of its own
/// (`[[color]]`): what it is a table of, the line its heading is on and
/// the last line that says anything of it, counting from 0, and the line
/// each of its keys is on.
struct Written {
    kind: String,
    first: usize,
    last: usize,
    keys: Vec<(String, usize)>,
}

/// A brand's text as it is written: the keys it says of itself before any
/// table, each with its line from 0, and its tables in their order. Read
/// a line at a time, which finds what is written as brand files are and
/// is not a reading of TOML: where it disagrees with one, nothing is made
/// of it.
fn written(text: &str) -> (Vec<(String, usize)>, Vec<Written>) {
    // The key a line gives a value to, bare or in quotes.
    let key_of = |line: &str| -> Option<String> {
        if let Some(rest) = line.strip_prefix('"') {
            let end = rest.find('"')?;
            rest[end + 1..]
                .trim_start()
                .starts_with('=')
                .then(|| rest[..end].to_owned())
        } else {
            let key = line.split_once('=')?.0.trim();
            (!key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.')))
            .then(|| key.to_owned())
        }
    };
    let mut top = Vec::new();
    let mut tables: Vec<Written> = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let kind = line
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            tables.push(Written {
                kind,
                first: at,
                last: at,
                keys: Vec::new(),
            });
            continue;
        }
        let key = key_of(line);
        match tables.last_mut() {
            Some(table) => {
                table.last = at;
                table.keys.extend(key.map(|key| (key, at)));
            }
            None => top.extend(key.map(|key| (key, at))),
        }
    }
    (top, tables)
}

/// The tables of a brand's text as they are written, and those of them
/// that are its colors, where the text can be read and as many colors are
/// written under headings of their own as TOML reads: so that the one at
/// a place among those written is the one at that place among those read.
fn written_colors(text: &str) -> Option<(Vec<Written>, Vec<Written>)> {
    if text.trim_start().starts_with("GIMP Palette") {
        return None;
    }
    let table = text.parse::<toml::Table>().ok()?;
    let (_, tables) = written(text);
    let colors: Vec<Written> = tables
        .iter()
        .filter(|table| table.kind == "color")
        .map(|table| Written {
            kind: table.kind.clone(),
            first: table.first,
            last: table.last,
            keys: table.keys.clone(),
        })
        .collect();
    (colors.len() == tables_of(&table, "color").len()).then_some((tables, colors))
}

/// The tables a brand's text has under a name, as TOML reads them.
fn tables_of<'a>(table: &'a toml::Table, key: &str) -> Vec<&'a toml::Table> {
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .map(|items| items.iter().filter_map(toml::Value::as_table).collect())
        .unwrap_or_default()
}

/// Which of a brand's tables of colors [`Brand::parse`] keeps, by their
/// places among them: those with a hex that is a color not had already,
/// as many as a brand may have.
fn kept_colors(tables: &[&toml::Table]) -> Vec<usize> {
    let mut had: Vec<[u8; 3]> = Vec::new();
    let mut kept = Vec::new();
    for (at, color) in tables.iter().enumerate() {
        let Some(rgb) = color.get("hex").and_then(toml::Value::as_str).and_then(hex) else {
            continue;
        };
        if had.contains(&rgb) || had.len() >= MOST_COLORS {
            continue;
        }
        had.push(rgb);
        kept.push(at);
    }
    kept
}

/// Which of its tables of fonts are kept: those that name a family.
fn kept_fonts(tables: &[&toml::Table]) -> Vec<usize> {
    tables
        .iter()
        .enumerate()
        .filter(|(_, font)| match font.get("family") {
            Some(toml::Value::String(_)) => true,
            Some(toml::Value::Array(families)) => families
                .iter()
                .filter_map(toml::Value::as_str)
                .any(|family| !tidy(family).is_empty()),
            _ => false,
        })
        .map(|(at, _)| at)
        .take(MOST_FONTS)
        .collect()
}

/// Which of its tables of styles are kept: those with a name.
fn kept_styles(tables: &[&toml::Table]) -> Vec<usize> {
    tables
        .iter()
        .enumerate()
        .filter(|(_, style)| {
            style
                .get("name")
                .and_then(toml::Value::as_str)
                .is_some_and(|name| !tidy(name).is_empty())
        })
        .map(|(at, _)| at)
        .take(MOST_STYLES)
        .collect()
}

/// How big the canvas of a brand's specimen is, in points.
pub const SPECIMEN: (f64, f64) = (360.0, 140.0);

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

    /// Black canvases; the Bold palette's strong colors; the same fonts;
    /// rectangles filled in dark gray with thin white borders and bold white
    /// words; light yellow lines two points wide; no shadows.
    pub fn dark() -> Self {
        Self::parse(include_str!("brands/dark.toml"), "Dark").expect("Dark is a brand")
    }

    /// The file of a brand that comes with the program, as it came, by the
    /// brand's name: its comments and all, for whoever edits it as text.
    pub fn standard_text(name: &str) -> Option<&'static str> {
        match name {
            "Light" => Some(include_str!("brands/light.toml")),
            "Dark" => Some(include_str!("brands/dark.toml")),
            _ => None,
        }
    }

    /// A small diagram drawn in the brand, to show what it looks like (the
    /// owner's design, 5 December 2026): two shapes with words in them, a
    /// line from the one to the other, and a line of words standing alone,
    /// each in the brand's first style for it and in its font for words, on
    /// a canvas of its background. What a new document's first shapes,
    /// line and words would look like. `installed` says whether the machine
    /// has a font family.
    pub fn specimen(&self, installed: &mut dyn FnMut(&str) -> bool) -> diagrand_model::Document {
        use crate::session::{CanvasSetting, Session};
        use diagrand_model::{CanvasSizing, Document, Point, Rect, Size};
        let mut document = Document::new();
        {
            let canvas = Arc::make_mut(&mut document.canvases[0]);
            canvas.size = Some(Size::new(SPECIMEN.0, SPECIMEN.1));
            canvas.set_sizing(CanvasSizing::Fixed);
        }
        let mut session = Session::new(document);
        // Whatever cannot be done is left out: the picture is of what the
        // brand does say.
        let run = |session: &mut Session, command: Command| {
            let _ = session.apply(&command);
        };
        if let Some(rgb) = self.background {
            run(
                &mut session,
                Command::SetCanvas {
                    canvas: 0,
                    to: CanvasSetting::Background(rgb),
                },
            );
        }
        for (x, words) in [(20.0, "Start"), (220.0, "Done")] {
            run(
                &mut session,
                Command::AddShape {
                    canvas: 0,
                    shape: "Rectangle".to_owned(),
                    bounds: Rect::new(x, 58.0, 120.0, 64.0),
                    name: None,
                    text: Some(words.to_owned()),
                },
            );
        }
        let shapes: Vec<i64> = session.document().canvases[0]
            .graphics()
            .filter(|graphic| StyleFor::of(graphic) == Some(StyleFor::Shapes))
            .map(|graphic| graphic.id)
            .collect();
        if let [tail, head] = shapes[..] {
            run(
                &mut session,
                Command::Connect {
                    canvas: 0,
                    tail,
                    head,
                    label: None,
                    tail_magnet: None,
                    head_magnet: None,
                },
            );
        }
        run(
            &mut session,
            Command::AddText {
                canvas: 0,
                at: Point::new(20.0, 16.0),
                size: None,
                text: "Words that stand alone".to_owned(),
                name: None,
            },
        );
        // Each thing in the first style for what it is.
        let made: Vec<(i64, StyleFor)> = session.document().canvases[0]
            .graphics()
            .filter_map(|graphic| Some((graphic.id, StyleFor::of(graphic)?)))
            .collect();
        for (id, kind) in made {
            let canvas = session.document().canvases[0].clone();
            let Some(graphic) = canvas.find(id) else {
                continue;
            };
            let Some(style) = self.first_for(kind, graphic) else {
                continue;
            };
            let style = self.with_words_font(style, installed);
            let _ = session.apply_all(&style.given_to(0, &canvas, &[id]));
        }
        Document::clone(session.document())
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

    /// The font words are set in unless a style says otherwise (the owner's
    /// design, 3 December 2026): the first of its fonts.
    pub fn words_font(&self) -> Option<&BrandFont> {
        self.fonts.first()
    }

    /// A style with the brand's font for words added where it says none,
    /// so that what is made in it is set in the brand's font. A style for
    /// lines alone is left as it is.
    /// `installed` says whether the machine has a family: the font is the
    /// first of its families that it has.
    pub fn with_words_font(
        &self,
        style: &BrandStyle,
        installed: &mut dyn FnMut(&str) -> bool,
    ) -> BrandStyle {
        let mut style = style.clone();
        let Some(font) = self.words_font() else {
            return style;
        };
        if style.for_ == [StyleFor::Lines] {
            return style;
        }
        let says = |settings: &[(String, String)], name: &str| {
            settings.iter().any(|(said, _)| said == name)
        };
        if !says(&style.settings, "font") {
            let (family, _) = font.chosen(installed);
            style
                .settings
                .push(("font".to_owned(), family.replace(' ', "")));
            if let Some(size) = font.size
                && !says(&style.settings, "font.size")
            {
                style
                    .settings
                    .push(("font.size".to_owned(), size.to_string()));
            }
        }
        style
    }

    /// Whether a color is among its colors.
    pub fn has(&self, rgb: [u8; 3]) -> bool {
        self.colors.iter().any(|swatch| swatch.rgb == rgb)
    }

    /// Adds a color, named for what it looks like. Returns whether it was
    /// added: not if it is there, or there are as many as there may be.
    pub fn add(&mut self, rgb: [u8; 3]) -> bool {
        if self.has(rgb) || self.colors.len() >= MOST_COLORS {
            return false;
        }
        self.colors.push(Swatch {
            name: String::new(),
            rgb,
        });
        true
    }

    /// Takes a color out. Returns whether it was there.
    pub fn remove(&mut self, rgb: [u8; 3]) -> bool {
        let had = self.colors.len();
        self.colors.retain(|swatch| swatch.rgb != rgb);
        self.colors.len() != had
    }

    /// A brand's text with a color added after the colors it has, and all
    /// the rest left as it is written, comments and all (the owner's wish,
    /// 5 December 2026: a color added from the color panel wrote the brand
    /// out afresh, and what a person had written beside it was lost).
    /// `None` where the text is not written as brand files are, a table to
    /// each color under a heading of its own, or cannot be read.
    pub fn text_with_color(text: &str, swatch: &Swatch) -> Option<String> {
        let (tables, colors) = written_colors(text)?;
        let mut added = vec!["[[color]]".to_owned()];
        if !swatch.name.is_empty() {
            added.push(format!(
                "name = {}",
                toml::Value::String(swatch.name.clone())
            ));
        }
        added.push(format!("hex = {}", toml::Value::String(swatch.hex())));
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        match colors.last() {
            // After the last color, parted from it by a line.
            Some(last) => {
                added.insert(0, String::new());
                lines.splice(last.last + 1..last.last + 1, added);
            }
            // Before whatever table comes first, or at the end.
            None => match tables.first() {
                Some(first) => {
                    added.push(String::new());
                    lines.splice(first.first..first.first, added);
                }
                None => {
                    if lines.last().is_some_and(|line| !line.trim().is_empty()) {
                        lines.push(String::new());
                    }
                    lines.extend(added);
                }
            },
        }
        Some(lines.join("\n") + "\n")
    }

    /// A brand's text with a color taken out: every table that gives it,
    /// with the empty line that parted it from the next, and all the rest
    /// left as it is written. `None` as for
    /// [`text_with_color`](Self::text_with_color).
    pub fn text_without_color(text: &str, rgb: [u8; 3]) -> Option<String> {
        let (_, colors) = written_colors(text)?;
        let table = text.parse::<toml::Table>().ok()?;
        let read = tables_of(&table, "color");
        let mut lines: Vec<&str> = text.lines().collect();
        // From the foot up, so that the lines above keep their places.
        for (wrote, color) in colors.iter().zip(&read).rev() {
            if color.get("hex").and_then(toml::Value::as_str).and_then(hex) != Some(rgb) {
                continue;
            }
            let (mut first, mut last) = (wrote.first, wrote.last);
            if lines
                .get(last + 1)
                .is_some_and(|line| line.trim().is_empty())
            {
                last += 1;
            } else if first > 0 && lines[first - 1].trim().is_empty() {
                first -= 1;
            }
            lines.drain(first..=last);
        }
        Some(lines.join("\n") + "\n")
    }

    /// Reads a brand from what a file holds: TOML, or a GIMP palette.
    /// `called` is its name if it says none, from the file's name. What
    /// cannot be read is said; parts it does not know are passed over.
    pub fn parse(text: &str, called: &str) -> Result<Self, String> {
        if text.len() as u64 > LARGEST_FILE {
            return Err("it is too large to be a brand".into());
        }
        if text.trim_start().starts_with("GIMP Palette") {
            return parse_gimp(text, called);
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
                // One family, or a list of them to use in turn.
                let families: Vec<String> = match font.get("family") {
                    Some(toml::Value::String(family)) => vec![tidy(family)],
                    Some(toml::Value::Array(families)) => families
                        .iter()
                        .filter_map(toml::Value::as_str)
                        .map(tidy)
                        .filter(|family| !family.is_empty())
                        .take(8)
                        .collect(),
                    _ => Vec::new(),
                };
                Some(BrandFont {
                    name: font
                        .get("name")
                        .and_then(toml::Value::as_str)
                        .map(tidy)
                        .unwrap_or_default(),
                    family: families.first()?.clone(),
                    fallbacks: families.get(1..).unwrap_or_default().to_vec(),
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

    /// The line a brand's text cannot be read at, counting from 1, if it
    /// is TOML that cannot be read and the fault has a place.
    pub fn wrong_line(text: &str) -> Option<usize> {
        if text.trim_start().starts_with("GIMP Palette") {
            return None;
        }
        let error = text.parse::<toml::Table>().err()?;
        let at = error.span()?.start.min(text.len());
        Some(
            text.as_bytes()[..at]
                .iter()
                .filter(|byte| **byte == b'\n')
                .count()
                + 1,
        )
    }

    /// Where the things a brand has are in its text, for whoever points at
    /// one and wants its lines (the owner's wish, 5 December 2026: a press
    /// on a color in the specimen selects it in the text): the background,
    /// and each color, font and style the brand has, in its order. Found
    /// where the text is written as brand files are, a table to each under
    /// a heading of its own (`[[color]]`); written otherwise, or not to be
    /// read, nothing is found.
    pub fn places(text: &str) -> Places {
        let Ok(table) = text.parse::<toml::Table>() else {
            return Places::default();
        };
        let (said, written) = written(text);
        let lines_of = |kind: &str, kept: Vec<usize>, among: usize| -> Vec<Option<Lines>> {
            let wrote: Vec<&Written> = written.iter().filter(|table| table.kind == kind).collect();
            kept.into_iter()
                .map(|at| {
                    (wrote.len() == among)
                        .then(|| wrote.get(at).map(|table| (table.first + 1, table.last + 1)))
                        .flatten()
                })
                .collect()
        };
        let (colors, fonts, styles) = (
            tables_of(&table, "color"),
            tables_of(&table, "font"),
            tables_of(&table, "style"),
        );
        Places {
            background: said
                .iter()
                .find(|(key, _)| key == "background")
                .map(|(_, line)| (line + 1, line + 1)),
            colors: lines_of("color", kept_colors(&colors), colors.len()),
            fonts: lines_of("font", kept_fonts(&fonts), fonts.len()),
            styles: lines_of("style", kept_styles(&styles), styles.len()),
        }
    }

    /// What is worth saying of a brand's text that can be read (the
    /// owner's wish, 5 December 2026: a place to say such things as
    /// `"Foodlle" is not a font on your system`): whatever in it
    /// [`parse`](Self::parse) passes over without a word, a color or a
    /// background that is no color, a style with no name, a setting that
    /// is no property or gives one a value it does not take; and the fonts
    /// it names that the machine has not, by `installed`. Each is a
    /// sentence, with the lines of the text it is about where they are
    /// found (as [`places`](Self::places) finds them). Nothing for text
    /// that cannot be read, or for a palette.
    pub fn remarks(text: &str, installed: &mut dyn FnMut(&str) -> bool) -> Vec<Remark> {
        let Ok(table) = text.parse::<toml::Table>() else {
            return Vec::new();
        };
        let (top, written) = written(text);
        let mut remarks: Vec<Remark> = Vec::new();
        // The table a remark is about, as it is written: the one of its
        // kind at that place, where as many are written as were read.
        let wrote = |kind: &str, at: usize, among: usize| -> Option<&Written> {
            let of_kind: Vec<&Written> =
                written.iter().filter(|table| table.kind == kind).collect();
            (of_kind.len() == among)
                .then(|| of_kind.get(at).copied())
                .flatten()
        };
        // The line of a key in it, or else its heading's.
        let at_key = |table: Option<&Written>, key: &str| -> Option<Lines> {
            let table = table?;
            let line = table
                .keys
                .iter()
                .find(|(said, _)| said == key)
                .map_or(table.first, |(_, line)| *line);
            Some((line + 1, line + 1))
        };
        let said = |table: &toml::Table, key: &str| -> Option<String> {
            table.get(key).and_then(toml::Value::as_str).map(tidy)
        };
        if let Some(background) = table.get("background")
            && background.as_str().and_then(hex).is_none()
        {
            remarks.push(Remark {
                words: format!(
                    "The background, {background}, is not a color: write it as \"#RRGGBB\"."
                ),
                lines: top
                    .iter()
                    .find(|(key, _)| key == "background")
                    .map(|(_, line)| (line + 1, line + 1)),
            });
        }
        let all = tables_of(&table, "color");
        let mut colors: Vec<[u8; 3]> = Vec::new();
        for (at, color) in all.iter().enumerate() {
            let called = said(color, "name")
                .filter(|name| !name.is_empty())
                .map_or_else(|| format!("Color {}", at + 1), |name| format!("{name:?}"));
            let lines = at_key(wrote("color", at, all.len()), "hex");
            let words = match color.get("hex") {
                None => format!("{called} has no hex, and is left out."),
                Some(given) => match given.as_str().and_then(hex) {
                    None => format!(
                        "{called}: {given} is not a color, and is left out: write it as \"#RRGGBB\"."
                    ),
                    Some(rgb) if colors.contains(&rgb) => {
                        format!("{called} is the same color as one before it, and is left out.")
                    }
                    Some(rgb) => {
                        colors.push(rgb);
                        continue;
                    }
                },
            };
            remarks.push(Remark { words, lines });
        }
        let all = tables_of(&table, "font");
        for (at, font) in all.iter().enumerate() {
            let lines = at_key(wrote("font", at, all.len()), "family");
            let families: Vec<String> = match font.get("family") {
                Some(toml::Value::String(family)) => vec![tidy(family)],
                Some(toml::Value::Array(families)) => families
                    .iter()
                    .filter_map(toml::Value::as_str)
                    .map(tidy)
                    .filter(|family| !family.is_empty())
                    .collect(),
                _ => Vec::new(),
            };
            let called = said(font, "name").filter(|name| !name.is_empty());
            let Some(first) = families.first() else {
                remarks.push(Remark {
                    words: match &called {
                        Some(name) => {
                            format!("The font {name:?} names no family, and is left out.")
                        }
                        None => "A font names no family, and is left out.".to_owned(),
                    },
                    lines,
                });
                continue;
            };
            if installed(first) {
                continue;
            }
            // The first is not here: what is used in its place, if any of
            // the others is.
            let words = match families[1..].iter().find(|family| installed(family)) {
                Some(used) => format!(
                    "{first:?} is not a font on your system: {used:?} is used in its place."
                ),
                None if families.len() == 1 => {
                    format!("{first:?} is not a font on your system.")
                }
                None => {
                    let all: Vec<String> = families
                        .iter()
                        .map(|family| format!("{family:?}"))
                        .collect();
                    format!(
                        "None of these is a font on your system: {}.",
                        all.join(", ")
                    )
                }
            };
            remarks.push(Remark { words, lines });
        }
        let all = tables_of(&table, "style");
        for (at, style) in all.iter().enumerate() {
            let wrote = wrote("style", at, all.len());
            let Some(name) = said(style, "name").filter(|name| !name.is_empty()) else {
                remarks.push(Remark {
                    words: format!("Style {} has no name, and is left out.", at + 1),
                    lines: at_key(wrote, "name"),
                });
                continue;
            };
            let kinds: Vec<&str> = match style.get("for") {
                Some(toml::Value::String(word)) => vec![word.as_str()],
                Some(toml::Value::Array(words)) => {
                    words.iter().filter_map(toml::Value::as_str).collect()
                }
                _ => Vec::new(),
            };
            for kind in kinds {
                if StyleFor::from_word(kind).is_none() {
                    remarks.push(Remark {
                        words: format!(
                            "The style {name:?} is for {kind:?}, which is none of \"shapes\", \"lines\" and \"text\"."
                        ),
                        lines: at_key(wrote, "for"),
                    });
                }
            }
            for (key, value) in *style {
                if matches!(key.as_str(), "name" | "for") {
                    continue;
                }
                let lines = at_key(wrote, key);
                let Some(property) = properties::find(key) else {
                    let near = properties::suggestions(key);
                    let hint = match near.as_slice() {
                        [] => String::new(),
                        names if names.len() <= 4 => format!(" (perhaps {})", names.join(", ")),
                        _ => String::new(),
                    };
                    remarks.push(Remark {
                        words: format!("The style {name:?}: {key:?} is not a property{hint}."),
                        lines,
                    });
                    continue;
                };
                let text = match value {
                    toml::Value::String(text) => text.clone(),
                    toml::Value::Integer(number) => number.to_string(),
                    toml::Value::Float(number) => number.to_string(),
                    toml::Value::Boolean(yes) => if *yes { "yes" } else { "no" }.to_owned(),
                    _ => {
                        remarks.push(Remark {
                            words: format!("The style {name:?}: {key} is given no single value."),
                            lines,
                        });
                        continue;
                    }
                };
                if let Err(why) = property.parse(&text) {
                    remarks.push(Remark {
                        words: format!("The style {name:?}: {why}."),
                        lines,
                    });
                } else if key == "font" && !installed(&text) {
                    remarks.push(Remark {
                        words: format!(
                            "The style {name:?}: {text:?} is not a font on your system."
                        ),
                        lines,
                    });
                }
            }
        }
        remarks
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
            if font.fallbacks.is_empty() {
                out.push_str(&format!("family = {}\n", quoted(&font.family)));
            } else {
                let all: Vec<String> = font.families().map(quoted).collect();
                out.push_str(&format!("family = [{}]\n", all.join(", ")));
            }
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

/// The most colors, and styles, a brand made from a document is given.
const MOST_COLORS_MADE: usize = 24;
const MOST_STYLES_MADE: usize = 32;

impl Brand {
    /// A brand made from a document (the owner's design, 3 December 2026):
    /// everything in it is taken to be on the brand. Its background is that
    /// of the canvas given; its colors those the document's graphics are
    /// drawn in, the most used first; its fonts the families its words are
    /// set in; and its styles each different way the canvas's shapes, words
    /// and lines are drawn ([`crate::styles::styles`]), the most used first,
    /// named for what they are for and numbered ("Shape 1", "Line 2"), for a
    /// person to prune and name in the file.
    pub fn from_document(document: &diagrand_model::Document, canvas: usize, name: &str) -> Self {
        let read = |graphic: &Graphic, name: &str| {
            properties::find(name).and_then(|property| property.read(graphic))
        };
        let mut colors: Vec<([u8; 3], usize)> = Vec::new();
        let mut fonts: Vec<String> = Vec::new();
        for on in &document.canvases {
            on.walk(|graphic, _| {
                for property in ["fill.color", "fill.color2", "stroke.color", "text.color"] {
                    if !crate::styles::shows(graphic, property) {
                        continue;
                    }
                    if let Some(rgb) = read(graphic, property).as_deref().and_then(hex) {
                        match colors.iter_mut().find(|(had, _)| *had == rgb) {
                            Some((_, times)) => *times += 1,
                            None => colors.push((rgb, 1)),
                        }
                    }
                }
                if crate::styles::shows(graphic, "font")
                    && let Some(font) = read(graphic, "font")
                {
                    let family = font.split('-').next().unwrap_or(&font).to_owned();
                    if !family.is_empty() && !fonts.contains(&family) {
                        fonts.push(family);
                    }
                }
            });
        }
        // The most used first; as often used, in the order met.
        colors.sort_by_key(|(_, times)| std::cmp::Reverse(*times));
        let colors = colors
            .into_iter()
            .take(MOST_COLORS_MADE)
            .map(|(rgb, _)| Swatch {
                name: crate::colors::color_name(rgb).to_owned(),
                rgb,
            })
            .collect();
        let fonts = fonts
            .into_iter()
            .take(MOST_FONTS)
            .enumerate()
            .map(|(at, family)| BrandFont {
                fallbacks: Vec::new(),
                name: format!("Font {}", at + 1),
                family: tidy(&family),
                size: None,
            })
            .collect();
        let mut styles = Vec::new();
        let mut counted = [0usize; 3];
        if let Some(on) = document.canvases.get(canvas) {
            for sort in crate::styles::styles(on) {
                for style in sort.styles {
                    let graphics: Vec<&Graphic> = style
                        .graphics
                        .iter()
                        .filter_map(|id| on.find(*id))
                        .collect();
                    let Some(kind) = graphics.first().and_then(|graphic| StyleFor::of(graphic))
                    else {
                        continue;
                    };
                    let mut settings: Vec<(String, String)> = Vec::new();
                    // The outline, where everything drawn this way has the
                    // same; words with no box have none worth keeping.
                    if kind == StyleFor::Shapes {
                        let outlines: Vec<String> = graphics
                            .iter()
                            .filter_map(|graphic| {
                                graphic.as_shape().map(|shape| shape.shape.clone())
                            })
                            .collect();
                        if let Some(first) = outlines.first()
                            && outlines.iter().all(|outline| outline == first)
                        {
                            settings.push(("shape".to_owned(), first.clone()));
                        }
                    }
                    settings.extend(
                        style
                            .values
                            .into_iter()
                            .map(|(name, value)| (name.to_owned(), value)),
                    );
                    let (word, slot) = match kind {
                        StyleFor::Shapes => ("Shape", 0),
                        StyleFor::Lines => ("Line", 1),
                        StyleFor::Text => ("Text", 2),
                    };
                    counted[slot] += 1;
                    styles.push(BrandStyle {
                        name: format!("{word} {}", counted[slot]),
                        for_: vec![kind],
                        settings,
                    });
                }
            }
        }
        styles.truncate(MOST_STYLES_MADE);
        Self {
            name: tidy(name),
            background: document
                .canvases
                .get(canvas)
                .and_then(|on| background_of(on)),
            colors,
            fonts,
            styles,
        }
    }
}

/// The color a canvas's background shows, as red, green and blue: its
/// background's fill, white where it has none or states no color, and
/// `None` where its fill is not drawn. (The oldest documents state a
/// canvas's color alone, and are read here as white.)
pub fn background_of(canvas: &Canvas) -> Option<[u8; 3]> {
    match &canvas.background {
        Some(graphic) if !graphic.style.fill.draws => None,
        Some(graphic) => Some(
            properties::find("fill.color")
                .and_then(|property| property.read(graphic))
                .as_deref()
                .and_then(hex)
                .unwrap_or([255, 255, 255]),
        ),
        None => Some([255, 255, 255]),
    }
}

/// Why a brand could not be read from a file.
#[derive(Debug)]
pub enum ReadError {
    /// There is no such file, nor a brand of that name.
    Missing,
    /// It is larger than a brand could be.
    TooLarge,
    /// It is there and could not be read.
    Unreadable(std::io::Error),
    /// It was read and is not a brand, for the reason given.
    NotABrand(String),
}

impl Brand {
    /// Reads a brand from a file: TOML, or a GIMP palette, named for the
    /// file if it says no name. One larger than a brand could be is not
    /// read at all.
    pub fn read_file(path: &std::path::Path) -> Result<Self, ReadError> {
        let size = std::fs::metadata(path)
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => ReadError::Missing,
                _ => ReadError::Unreadable(error),
            })?
            .len();
        if size > LARGEST_FILE {
            return Err(ReadError::TooLarge);
        }
        let text = std::fs::read_to_string(path).map_err(ReadError::Unreadable)?;
        let called = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self::parse(&text, &called).map_err(ReadError::NotABrand)
    }

    /// A brand by name, as a person names one: one that comes with the
    /// program, by its name in any capitals; one of theirs, by the name of
    /// its file in [`user_folder`]; or a file anywhere.
    pub fn find(which: &str) -> Result<Self, ReadError> {
        if let Some(brand) = Self::standard()
            .into_iter()
            .find(|brand| brand.name.eq_ignore_ascii_case(which))
        {
            return Ok(brand);
        }
        let theirs = user_folder()
            .filter(|_| !which.contains(['/', '\\']) && !which.starts_with('.'))
            .and_then(|folder| {
                ["toml", "gpl"]
                    .iter()
                    .map(|kind| folder.join(format!("{which}.{kind}")))
                    .find(|path| path.is_file())
            });
        Self::read_file(&theirs.unwrap_or_else(|| std::path::PathBuf::from(which)))
    }
}

/// The folder a person's brands are kept in, on this kind of machine:
/// among the program's own files in their home folder
/// (`~/.config/diagrand/brands` on Linux, or under `XDG_CONFIG_HOME`;
/// `~/Library/Application Support/Diagrand/brands` on a Mac). The window
/// keeps them there, and the command line looks there for a brand named.
pub fn user_folder() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let folder = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support/Diagrand")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .or_else(|| Some(home()?.join(".config")))?
            .join("diagrand")
    };
    Some(folder.join("brands"))
}

/// Reads a GIMP palette as a brand of colors alone, which is what a palette
/// was before brands took its place. `called` is its name if the file gives none:
/// the name of the file, usually.
///
/// What is wanted of the file is little, since such files are written
/// by many programs and by hand: the first line says what it is, and
/// each line that begins with three numbers from 0 to 255 is a color,
/// with whatever follows them as its name. Everything else is passed
/// over. A color given twice is kept once.
fn parse_gimp(text: &str, called: &str) -> Result<Brand, String> {
    let mut lines = text.lines();
    let first = lines.next().unwrap_or_default();
    if !first
        .trim_start_matches('\u{feff}')
        .trim()
        .eq_ignore_ascii_case("GIMP Palette")
    {
        return Err("it is not a GIMP palette: the first line of one says \"GIMP Palette\"".into());
    }
    let mut palette = Brand {
        name: tidy(called),
        ..Brand::default()
    };
    for line in lines {
        let line = line.trim();
        if let Some(name) = line.strip_prefix("Name:") {
            let name = tidy(name);
            if !name.is_empty() {
                palette.name = name;
            }
            continue;
        }
        let mut words = line.split_whitespace();
        let mut part = || words.next().and_then(|word| word.parse::<u8>().ok());
        let (Some(red), Some(green), Some(blue)) = (part(), part(), part()) else {
            continue;
        };
        let rgb = [red, green, blue];
        if palette.has(rgb) || palette.colors.len() >= MOST_COLORS {
            continue;
        }
        // What is left of the line, with its spaces as they were.
        let name = words.collect::<Vec<_>>().join(" ");
        palette.colors.push(Swatch {
            // GIMP writes this for a color with no name.
            name: if name == "Untitled" {
                String::new()
            } else {
                tidy(&name)
            },
            rgb,
        });
    }
    if palette.name.is_empty() {
        palette.name = "Brand".into();
    }
    if palette.colors.is_empty() {
        return Err("there are no colors in it".into());
    }
    Ok(palette)
}

/// A color written `#RRGGBB`.
fn hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().strip_prefix('#')?;
    // A color with some of it showing is taken whole.
    let digits = if digits.len() == 8 {
        &digits[..6]
    } else {
        digits
    };
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// A name fit to show: no control characters, nothing that turns the
/// direction of the text, and not too long.
fn tidy(name: &str) -> String {
    crate::shown::fit_to_show(name, MOST_NAME)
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
        assert_eq!(shape.name, "Standard Shape");
        let line = default.first_for(StyleFor::Lines, &dummy_line()).unwrap();
        assert_eq!(line.name, "Standard Line");
        assert_eq!(
            default
                .first_for(StyleFor::Text, &dummy_line())
                .unwrap()
                .name,
            "Standard Text"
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

    /// A style changes only what it says, and Light's Standard Shape says
    /// that a shape is white, as the tool draws it (the owner's decisions,
    /// 4 December 2026, after it left a blue shape blue). A style for text
    /// is not given to a shape.
    #[test]
    fn a_style_changes_what_it_says_and_nothing_else() {
        use crate::session::Session;
        let light = Brand::light();
        let style = |name: &str| {
            light
                .styles
                .iter()
                .find(|style| style.name == name)
                .unwrap()
        };
        let mut session = Session::new(example());
        let canvas = &session.document().canvases[0];
        let mut id = None;
        canvas.walk(|graphic, depth| {
            if depth == 0
                && id.is_none()
                && graphic
                    .as_shape()
                    .is_some_and(|shape| shape.label_of.is_none())
            {
                id = Some(graphic.id);
            }
        });
        let id = id.expect("a shape");
        let set = |property: &str, text: &str| Command::Set {
            canvas: 0,
            graphics: vec![id],
            property: property.to_owned(),
            value: properties::find(property).unwrap().parse(text).unwrap(),
        };
        session
            .apply(&Command::Together(vec![
                set("fill", "solid"),
                set("fill.color", "#0000FF"),
                set("stroke.cap", "round"),
            ]))
            .unwrap();
        let read = |session: &Session, name: &str| {
            let graphic = session.document().canvases[0].find(id).unwrap();
            properties::find(name).unwrap().read(graphic)
        };
        let give = |session: &mut Session, name: &str| {
            let commands = style(name).given_to(0, &session.document().canvases[0], &[id]);
            assert!(!commands.is_empty(), "{name} gives nothing");
            session.apply(&Command::Together(commands)).unwrap();
        };

        give(&mut session, "Standard Shape");
        assert_eq!(read(&session, "fill").as_deref(), Some("solid"));
        assert_eq!(read(&session, "fill.color").as_deref(), Some("#FFFFFF"));
        // What the style does not say is as it was.
        assert_eq!(read(&session, "stroke.cap").as_deref(), Some("round"));

        let canvas = &session.document().canvases[0];
        assert!(style("Standard Text").given_to(0, canvas, &[id]).is_empty());
        // It has the style now, though its ends are still round; and has
        // it no longer once something the style says is changed.
        let shape = |session: &Session| session.document().canvases[0].find(id).unwrap().clone();
        assert!(style("Standard Shape").is_on(&shape(&session)));
        assert!(!style("Standard Line").is_on(&shape(&session)));
        session.apply(&set("fill.color", "#0000FF")).unwrap();
        assert!(!style("Standard Shape").is_on(&shape(&session)));
        // A fill turned off is a change, though its color is still white.
        session.apply(&set("fill.color", "#FFFFFF")).unwrap();
        session.apply(&set("fill", "none")).unwrap();
        assert!(!style("Standard Shape").is_on(&shape(&session)));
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
    fn a_brand_is_made_from_a_document_for_a_person_to_prune() {
        let document = example();
        let brand = Brand::from_document(&document, 0, "Example");
        assert_eq!(brand.name, "Example");
        assert_eq!(brand.background, Some([255, 255, 255]));
        assert!(!brand.colors.is_empty() && brand.colors.len() <= 24);
        assert!(!brand.fonts.is_empty());
        assert!(!brand.styles.is_empty());
        for style in &brand.styles {
            // Each named for what it is for and numbered, and every setting
            // one `set` takes.
            let word = match style.for_.as_slice() {
                [StyleFor::Shapes] => "Shape ",
                [StyleFor::Lines] => "Line ",
                [StyleFor::Text] => "Text ",
                other => panic!("{other:?}"),
            };
            assert!(style.name.starts_with(word), "{}", style.name);
            assert_eq!(style.values().len(), style.settings.len(), "{style:?}");
        }
        assert!(brand.styles.iter().any(|style| style.name == "Shape 1"));
        // Written, it reads back as the same brand.
        assert_eq!(Brand::parse(&brand.write(), "x").unwrap(), brand);
        // A style made so, given back to what it came from, changes little:
        // its first shape is already drawn that way.
        let first = &brand.styles[0];
        let canvas = &document.canvases[0];
        let mut found = None;
        canvas.walk(|graphic, _| {
            if found.is_none() && StyleFor::of(graphic) == Some(first.for_[0]) && {
                let mut again = graphic.clone();
                !first.give(&mut again)
            } {
                found = Some(graphic.id);
            }
        });
        assert!(found.is_some(), "something is drawn as {first:?}");
    }

    #[test]
    fn words_are_set_in_the_brands_first_font_unless_a_style_says() {
        let brand = Brand::parse(
            "[[font]]\nname = \"Body\"\nfamily = \"Fira Sans\"\nsize = 13\n\
             [[font]]\nname = \"Headings\"\nfamily = \"Georgia\"\n\
             [[style]]\nname = \"Box\"\nfor = \"shapes\"\n\"fill.color\" = \"#FFFFFF\"\n\
             [[style]]\nname = \"Title\"\nfor = \"text\"\nfont = \"Georgia\"\n\
             [[style]]\nname = \"Arrow\"\nfor = \"lines\"\n\"stroke.width\" = 2\n",
            "x",
        )
        .unwrap();
        assert_eq!(brand.words_font().unwrap().postscript(), "FiraSans");
        let has = |style: &BrandStyle, name: &str, value: &str| {
            style
                .settings
                .contains(&(name.to_owned(), value.to_owned()))
        };
        let boxed = brand.with_words_font(&brand.styles[0], &mut |_| true);
        assert!(has(&boxed, "font", "FiraSans") && has(&boxed, "font.size", "13"));
        // A style that names a font keeps it, and its size is its own.
        let title = brand.with_words_font(&brand.styles[1], &mut |_| true);
        assert!(has(&title, "font", "Georgia"));
        assert!(!title.settings.iter().any(|(name, _)| name == "font.size"));
        // Lines have no words.
        assert_eq!(
            brand.with_words_font(&brand.styles[2], &mut |_| true),
            brand.styles[2]
        );
        // A brand with no fonts changes nothing.
        let light = Brand::light();
        let bare = Brand {
            fonts: Vec::new(),
            ..light.clone()
        };
        assert_eq!(
            bare.with_words_font(&light.styles[0], &mut |_| true),
            light.styles[0]
        );
    }

    #[test]
    fn a_palette_from_elsewhere_is_read_for_what_it_has() {
        // As GIMP and Inkscape write them, with what we do not use.
        let text = "GIMP Palette\r\nName: Acme Brand\r\nColumns: 4\r\n# The corporate colors\r\n\
                    \x20 0  82 155\tAcme blue\r\n255 184  28 Acme gold\r\n\r\n\
                    0 82 155 Blue again\r\n300 0 0 not a color\r\n12 34\r\n\
                    128 128 128\r\n90 90 90 Untitled\r\n";
        let palette = parse_gimp(text, "acme").unwrap();
        assert_eq!(palette.name, "Acme Brand");
        let colors: Vec<(String, &str)> = palette
            .colors
            .iter()
            .map(|swatch| (swatch.hex(), swatch.name.as_str()))
            .collect();
        assert_eq!(
            colors,
            [
                ("#00529B".to_owned(), "Acme blue"),
                ("#FFB81C".to_owned(), "Acme gold"),
                ("#808080".to_owned(), ""),
                ("#5A5A5A".to_owned(), ""),
            ]
        );
        // With no name of its own, it is called what it was said to be.
        let unnamed = parse_gimp("GIMP Palette\n1 2 3\n", "from-a-file").unwrap();
        assert_eq!(unnamed.name, "from-a-file");
    }

    #[test]
    fn what_is_not_a_gimp_palette_is_refused_and_too_much_is_cut() {
        assert!(parse_gimp("", "x").is_err());
        assert!(parse_gimp("<html>", "x").is_err());
        assert!(
            parse_gimp("GIMP Palette\nName: Empty\n#\n", "x")
                .unwrap_err()
                .contains("no colors")
        );
        // More colors than are taken, and names with what is not for
        // showing.
        let mut text = String::from("GIMP Palette\nName: A\u{1b}[31mB\u{7}\u{202e}\n");
        for index in 0..1000_u32 {
            text.push_str(&format!(
                "{} {} {} c\u{0}{}\n",
                index % 256,
                index / 256,
                7,
                "n".repeat(500)
            ));
        }
        let palette = parse_gimp(&text, "x").unwrap();
        assert_eq!(palette.colors.len(), MOST_COLORS);
        assert_eq!(palette.name, "A[31mB");
        assert!(palette.colors.iter().all(|c| c.name.chars().count() <= 64));
        assert!(
            palette
                .colors
                .iter()
                .all(|c| !c.name.chars().any(char::is_control))
        );
    }

    #[test]
    fn a_font_may_name_families_to_use_in_turn() {
        let brand = Brand::parse(
            "[[font]]\nname = \"Body\"\nfamily = [\"Nope Sans\", \"Fira Sans\", \"Arial\"]\n\
             [[style]]\nname = \"Box\"\nfor = \"shapes\"\n\"fill.color\" = \"#FFFFFF\"\n",
            "x",
        )
        .unwrap();
        let font = &brand.fonts[0];
        assert_eq!(font.family, "Nope Sans");
        assert_eq!(font.fallbacks, ["Fira Sans", "Arial"]);
        // The first the machine has.
        let mut has = |family: &str| family != "Nope Sans";
        assert_eq!(font.chosen(&mut has), ("Fira Sans", true));
        let styled = brand.with_words_font(&brand.styles[0], &mut has);
        assert!(
            styled
                .settings
                .contains(&("font".to_owned(), "FiraSans".to_owned()))
        );
        // With none of them, the first, which the machine draws in another.
        assert_eq!(font.chosen(&mut |_| false), ("Nope Sans", false));
        // Written and read again, the list is kept.
        let again = Brand::parse(&brand.write(), "x").unwrap();
        assert_eq!(again, brand);
        assert!(
            brand
                .write()
                .contains("family = [\"Nope Sans\", \"Fira Sans\", \"Arial\"]")
        );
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
            assert!((11..=13).contains(&brand.colors.len()), "{}", brand.name);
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
        assert!(has(&light, "Standard Shape", ("shape", "Rectangle")));
        assert!(has(&light, "Standard Shape", ("stroke.corner", "4")));
        for name in ["Standard Shape", "Standard Line"] {
            assert!(has(&light, name, ("shadow", "no")));
            assert!(has(&light, name, ("stroke.width", "2")));
            assert!(has(&light, name, ("stroke.color", "#666666")));
        }
        assert!(has(&light, "Standard Text", ("text.color", "#000000")));
        // Dark: dark gray shapes with thin white borders, white lines,
        // white words.
        assert!(has(&dark, "Standard Shape", ("fill.color", "#333333")));
        assert!(has(&dark, "Standard Shape", ("stroke.width", "1")));
        assert!(has(&dark, "Standard Shape", ("stroke.color", "#FFFFFF")));
        assert!(has(&dark, "Standard Shape", ("text.color", "#FFFFFF")));
        assert!(
            has(&dark, "Standard Line", ("stroke.color", "#FFF2A8")),
            "light yellow"
        );
        assert!(has(&dark, "Standard Text", ("text.color", "#FFFFFF")));
        // Words bold, so that they show on dark gray and on black.
        for name in ["Standard Shape", "Standard Text"] {
            assert!(has(&dark, name, ("font", "HelveticaNeue-Bold")));
        }
        for name in ["Standard Shape", "Standard Line"] {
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
    /// A brand's specimen is a small diagram in its first styles, on its
    /// background, and its file as it came is at hand for the two that come
    /// with the program.
    #[test]
    fn a_brand_draws_a_specimen_of_itself() {
        let dark = Brand::dark();
        let specimen = dark.specimen(&mut |_| true);
        let canvas = &specimen.canvases[0];
        assert_eq!(background_of(canvas), dark.background);
        let kinds: Vec<StyleFor> = canvas
            .graphics()
            .filter_map(|graphic| StyleFor::of(graphic))
            .collect();
        assert_eq!(
            kinds
                .iter()
                .filter(|kind| **kind == StyleFor::Shapes)
                .count(),
            2
        );
        assert!(kinds.contains(&StyleFor::Lines));
        assert!(kinds.contains(&StyleFor::Text));
        // Each is in the brand's first style for it.
        for graphic in canvas.graphics() {
            let Some(kind) = StyleFor::of(graphic) else {
                continue;
            };
            let style = dark.first_for(kind, graphic).unwrap();
            assert!(style.is_on(graphic), "{} on #{}", style.name, graphic.id);
        }
        // A brand with nothing in it still draws one.
        let bare = Brand::parse("name = \"Bare\"\n[[color]]\nhex = \"#112233\"\n", "Bare").unwrap();
        assert_eq!(
            bare.specimen(&mut |_| false).canvases[0].graphics().count(),
            4
        );

        assert_eq!(
            Brand::parse(Brand::standard_text("Light").unwrap(), "x").unwrap(),
            Brand::light()
        );
        assert!(Brand::standard_text("Dark").unwrap().starts_with('#'));
        assert_eq!(Brand::standard_text("Mine"), None);
    }

    /// What `parse` passes over is said, and fonts the machine has not,
    /// each in a sentence; and the line a fault in the TOML is on.
    #[test]
    fn what_is_wrong_with_a_brands_text_is_remarked_on() {
        let text = r##"name = "Odd"
background = "paper"

[[color]]
name = "Mauve"
hex = "#GGHHII"

[[color]]
name = "Red"
hex = "#FF0000"

[[color]]
hex = "#ff0000"

[[font]]
name = "Body"
family = "Foodlle"

[[font]]
name = "Heading"
family = ["Missing One", "Here"]

[[font]]
name = "Fine"
family = "Here"

[[style]]
name = "Shape"
for = "blobs"
"fil.color" = "#FFFFFF"
"stroke.width" = "wide"
font = "Nowhere-Bold"

[[style]]
"fill.color" = "#000000"
"##;
        let remarks = Brand::remarks(text, &mut |family| family == "Here");
        let has = |words: &str| remarks.iter().any(|remark| remark.words.contains(words));
        assert!(
            has("The background, \"paper\", is not a color"),
            "{remarks:#?}"
        );
        assert!(has("\"Mauve\": \"#GGHHII\" is not a color"), "{remarks:#?}");
        assert!(
            has("Color 3 is the same color as one before it"),
            "{remarks:#?}"
        );
        assert!(
            has("\"Foodlle\" is not a font on your system."),
            "{remarks:#?}"
        );
        assert!(
            has("\"Missing One\" is not a font on your system: \"Here\" is used in its place."),
            "{remarks:#?}"
        );
        assert!(has("is for \"blobs\""), "{remarks:#?}");
        assert!(has("\"fil.color\" is not a property"), "{remarks:#?}");
        assert!(has("is not a value for stroke.width"), "{remarks:#?}");
        assert!(
            has("\"Nowhere-Bold\" is not a font on your system"),
            "{remarks:#?}"
        );
        assert!(has("Style 2 has no name"), "{remarks:#?}");
        assert_eq!(remarks.len(), 10, "{remarks:#?}");
        // Each says which line of the text it is about.
        let line_of = |words: &str| {
            let remark = remarks
                .iter()
                .find(|remark| remark.words.contains(words))
                .unwrap();
            let (first, last) = remark.lines.unwrap();
            assert_eq!(first, last);
            text.lines().nth(first - 1).unwrap()
        };
        assert_eq!(line_of("The background"), "background = \"paper\"");
        assert_eq!(line_of("\"Mauve\""), "hex = \"#GGHHII\"");
        assert_eq!(line_of("Color 3"), "hex = \"#ff0000\"");
        assert_eq!(line_of("\"Foodlle\""), "family = \"Foodlle\"");
        assert_eq!(
            line_of("\"Missing One\""),
            "family = [\"Missing One\", \"Here\"]"
        );
        assert_eq!(line_of("\"blobs\""), "for = \"blobs\"");
        assert_eq!(
            line_of("\"fil.color\" is not"),
            "\"fil.color\" = \"#FFFFFF\""
        );
        assert_eq!(line_of("stroke.width"), "\"stroke.width\" = \"wide\"");
        assert_eq!(line_of("Nowhere-Bold"), "font = \"Nowhere-Bold\"");
        assert_eq!(line_of("Style 2"), "[[style]]");
        // And where what the brand has is: as many places as it has of
        // each, each the lines of its table.
        let brand = Brand::parse(text, "x").unwrap();
        let places = Brand::places(text);
        assert_eq!(places.colors.len(), brand.colors.len());
        assert_eq!(places.fonts.len(), brand.fonts.len());
        assert_eq!(places.styles.len(), brand.styles.len());
        let block = |lines: Option<Lines>| {
            let (first, last) = lines.unwrap();
            text.lines().collect::<Vec<_>>()[first - 1..last].join("|")
        };
        assert_eq!(block(places.background), "background = \"paper\"");
        // The one color kept is the second written.
        assert_eq!(
            block(places.colors[0]),
            "[[color]]|name = \"Red\"|hex = \"#FF0000\""
        );
        assert_eq!(
            block(places.fonts[1]),
            "[[font]]|name = \"Heading\"|family = [\"Missing One\", \"Here\"]"
        );
        assert!(block(places.styles[0]).starts_with("[[style]]|name = \"Shape\""));
        assert!(block(places.styles[0]).ends_with("font = \"Nowhere-Bold\""));
        for name in ["Light", "Dark"] {
            let text = Brand::standard_text(name).unwrap();
            let (brand, places) = (Brand::parse(text, name).unwrap(), Brand::places(text));
            assert_eq!(places.colors.len(), brand.colors.len());
            assert!(places.colors.iter().all(Option::is_some));
            assert!(places.fonts.iter().all(Option::is_some));
            assert!(places.styles.iter().all(Option::is_some));
            assert_eq!(places.styles.len(), brand.styles.len());
            assert!(places.background.is_some());
        }
        // Written another way, nothing is found, and nothing is wrong.
        let inline = "color = [{ name = \"A\", hex = \"#010203\" }]\n";
        assert_eq!(Brand::places(inline).colors, [None]);
        assert_eq!(Brand::places("[[color"), Places::default());
        // The brands that come with the program give nothing to remark on
        // where their fonts are.
        for name in ["Light", "Dark"] {
            let text = Brand::standard_text(name).unwrap();
            assert_eq!(Brand::remarks(text, &mut |_| true), Vec::<Remark>::new());
        }
        // A fault in the TOML is on a line.
        assert_eq!(
            Brand::wrong_line("name = \"A\"\n[[color]\nhex = 1\n"),
            Some(2)
        );
        assert_eq!(Brand::wrong_line(text), None);
        assert_eq!(
            Brand::remarks("name = ", &mut |_| true),
            Vec::<Remark>::new()
        );
    }
    /// A color is added to a brand's text, or taken out of it, with the
    /// rest left as it is written: the text then reads as the brand does
    /// with the color added or taken out.
    #[test]
    fn a_color_is_added_to_a_brands_text_and_taken_out_with_the_rest_kept() {
        let text = Brand::standard_text("Light").unwrap();
        let mut brand = Brand::light();
        let teal = [0x12, 0x9A, 0x8C];
        assert!(brand.add(teal));
        let added = Brand::text_with_color(text, brand.colors.last().unwrap()).unwrap();
        assert_eq!(Brand::parse(&added, "x").unwrap(), brand);
        // Nothing else is touched: but for the new table, the same lines.
        assert!(added.contains("\n[[color]]\nhex = \"#129A8C\"\n\n[[font]]\n"));
        assert_eq!(added.replace("[[color]]\nhex = \"#129A8C\"\n\n", ""), text);
        // Taken out again, it is the text it was.
        assert_eq!(Brand::text_without_color(&added, teal).unwrap(), text);
        // One in the middle, with a comment over the next, which stays.
        let noted = text.replace(
            "[[color]]\nname = \"Black\"",
            "# Darkest.\n[[color]]\nname = \"Black\"",
        );
        let without = Brand::text_without_color(&noted, [0x66, 0x66, 0x66]).unwrap();
        assert!(!without.contains("Dark gray"));
        assert!(without.contains("hex = \"#E6E6E6\"\n\n# Darkest.\n[[color]]\nname = \"Black\""));
        brand = Brand::light();
        brand.remove([0x66, 0x66, 0x66]);
        assert_eq!(Brand::parse(&without, "x").unwrap(), brand);
        // A color written twice goes both times, or the second would show.
        let twice = format!("{text}\n[[color]]\nhex = \"#ffffff\"\n");
        let gone = Brand::text_without_color(&twice, [255, 255, 255]).unwrap();
        assert!(!Brand::parse(&gone, "x").unwrap().has([255, 255, 255]));
        // With a name, and into text with no colors yet, or nothing at all.
        let named = Swatch {
            name: "Sea \"green\"".to_owned(),
            rgb: teal,
        };
        let bare = "# Mine.\nname = \"Bare\"\n\n[[font]]\nfamily = \"Georgia\"\n";
        let first = Brand::text_with_color(bare, &named).unwrap();
        assert!(
            first.starts_with("# Mine.\nname = \"Bare\"\n\n[[color]]\nname = "),
            "{first}"
        );
        assert!(
            first.contains("\nhex = \"#129A8C\"\n\n[[font]]\n"),
            "{first}"
        );
        assert_eq!(
            Brand::parse(&first, "x").unwrap().colors,
            std::slice::from_ref(&named)
        );
        let only = Brand::text_with_color("name = \"Only\"\n", &named).unwrap();
        assert_eq!(
            Brand::parse(&only, "x").unwrap().colors,
            std::slice::from_ref(&named)
        );
        // Written another way, or not to be read, or a palette: not done
        // here, and whoever asked writes the brand out instead.
        assert_eq!(
            Brand::text_with_color("color = [{ hex = \"#010203\" }]\n", &named),
            None
        );
        assert_eq!(Brand::text_with_color("[[color", &named), None);
        assert_eq!(
            Brand::text_without_color("GIMP Palette\n1 2 3 a\n", teal),
            None
        );
    }
}
