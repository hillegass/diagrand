//! Setting attributed text in lines.
//!
//! Parley does the hard parts: shaping, bidirectional text, line breaking
//! and falling back to another font for characters a font lacks. This module
//! hands it one paragraph at a time, because alignment, indents and spacing
//! belong to paragraphs and a Parley layout has one of each, and stacks the
//! results.
//!
//! What comes back is plain data: lines, and runs of positioned glyphs that
//! carry the bytes of their font. A renderer draws it without knowing that
//! Parley exists, and Parley's API, which changes with most releases, stays
//! inside this file.
//!
//! Font files are untrusted. They are parsed, by Fontique and Skrifa, and
//! never executed. The one thing done to them here is to copy a face out of a
//! collection, table by table, without looking inside the tables.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::ops::Range;

use parley::fontique::{
    Blob, Collection, CollectionOptions, FamilyInfo, FontInfo, FontInfoOverride, SourceCache,
};
use parley::{
    AlignmentOptions, FontContext, FontFamily, FontFamilyName, FontStyle, FontWeight, FontWidth,
    GenericFamily, IndentOptions, LayoutContext, OverflowWrap, PositionedLayoutItem, TextStyle,
    VerticalAlign,
};
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

use crate::attributed::{
    Alignment, AttributedText, CharacterAttributes, LineHeight, Paragraph, ScriptPosition,
};

/// The bytes of a font file and the index of a face in it. Cloning shares
/// the bytes.
pub use parley::FontData;

/// The most styles a paragraph may have. Parley counts the styles of a layout
/// in sixteen bits, and one of them is not the paragraph's own. A paragraph
/// with more runs than this sets the rest in the last style.
const MAX_STYLES: usize = u16::MAX as usize - 1;

/// The most answers about fonts that are remembered before starting again.
/// The names come from documents, so they are not to be trusted to be few.
const MAX_REMEMBERED: usize = 4096;

/// The smallest and largest font sizes, in points, that are passed on as
/// they are.
const MIN_SIZE: f64 = 0.01;
const MAX_SIZE: f64 = 10_000.0;

/// Families that have the symbols most fonts lack: arrows, ticks, stars,
/// boxes, the signs on keys. A symbol that the font asked for cannot draw is
/// looked for in these, in this order, and those a machine does not have are
/// passed over. The first few come with macOS, the next with most Linux
/// desktops, the last with Windows.
///
/// Parley's own search is by script, and symbols belong to none, so without
/// these a tick in Helvetica is drawn as an empty box. They are offered for
/// symbols only ([`is_symbol`]): several of them cover whole scripts as well,
/// and must not come before the system's choice of font for a script.
const LAST_RESORTS: [&str; 19] = [
    "Lucida Grande",
    "Apple Symbols",
    "Zapf Dingbats",
    "Menlo",
    "STIX Two Math",
    "STIXGeneral",
    "Arial Unicode MS",
    "Hiragino Sans",
    "DejaVu Sans",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "Noto Sans Symbols2",
    "Noto Sans Math",
    "FreeSans",
    "FreeSerif",
    "Symbola",
    "Unifont",
    "Segoe UI Symbol",
    "Segoe UI",
];

/// The fonts text can be set in, and the working space for setting it.
///
/// Making one is not cheap, since it looks at every font on the system, and
/// it remembers what it has learned, so make one and keep it.
pub struct Fonts {
    context: FontContext,
    scratch: LayoutContext<()>,
    /// One Parley layout, reused for every paragraph to spare allocation.
    paragraph: parley::Layout<()>,
    /// What each PostScript name asked for so far came to.
    resolved: HashMap<String, Face>,
    /// Every face of every family, by PostScript name in lower case. Built
    /// the first time a name cannot be found more cheaply.
    index: Option<HashMap<String, Found>>,
    /// The family name of each font that has been drawn with, by the
    /// identity of its bytes and its index among them.
    families: HashMap<(u64, u32), String>,
    /// The private family made for each face that its own family cannot
    /// single out, by PostScript name in lower case. `None` where making
    /// one failed.
    alone: HashMap<String, Option<String>>,
    /// The families of [`LAST_RESORTS`] that are here, in that order.
    last_resorts: Vec<String>,
    /// What each text measured came to, by its source and how it was set
    /// (`Fonts::measure`).
    measured: HashMap<MeasureKey, Measure>,
}

/// How large a text is when set, and the fonts it asked for and lacked:
/// what checking a canvas wants of a layout, without its glyphs.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    pub width: f64,
    pub height: f64,
    pub substitutions: Vec<Substitution>,
}

/// A text measured, by its source and the options it was set with, the
/// numbers by their bits.
#[derive(PartialEq, Eq, Hash)]
struct MeasureKey {
    source: Box<str>,
    max_width: Option<u64>,
    default_font: String,
    default_size: u64,
    default_color: [u32; 4],
    default_alignment: Alignment,
}

/// The most measures remembered before they are all forgotten.
const MEASURES_REMEMBERED: usize = 20_000;

/// What a PostScript name came to: a family and the traits that pick a face
/// of it.
#[derive(Clone, Debug)]
struct Face {
    /// The family, or `None` to fall back to a generic sans-serif.
    family: Option<String>,
    /// A family that holds this face and no other, where there is one.
    alone: Option<String>,
    traits: Traits,
    /// Whether this is the very font that was asked for.
    exact: bool,
}

/// The traits that tell the faces of a family apart.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Traits {
    weight: FontWeight,
    style: FontStyle,
    width: FontWidth,
}

impl Default for Traits {
    fn default() -> Self {
        Self {
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
            width: FontWidth::NORMAL,
        }
    }
}

/// How text is to be set.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutOptions {
    /// The width to wrap at. With `None`, lines end only where the text says
    /// so.
    pub max_width: Option<f64>,
    /// The PostScript name of the font for text that names none.
    pub default_font: String,
    /// The size in points for text that states none.
    pub default_size: f64,
    /// The color of text that states none: straight red, green, blue and
    /// alpha, each from 0 to 1, in sRGB.
    pub default_color: [f32; 4],
    /// The alignment of paragraphs that state none, or state the natural
    /// one. If this too is natural, lines start where their direction of
    /// writing starts.
    pub default_alignment: Alignment,
}

impl Default for LayoutOptions {
    /// What OmniGraffle gives the text of a shape that says nothing: Helvetica
    /// Neue at 16 points, black and centred, with no wrapping.
    fn default() -> Self {
        Self {
            max_width: None,
            default_font: "HelveticaNeue".into(),
            default_size: 16.0,
            default_color: [0.0, 0.0, 0.0, 1.0],
            default_alignment: Alignment::Center,
        }
    }
}

/// Where a line is to go, when lines are not all of one width: see
/// [`Fonts::layout_in`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The top of the line: where it was asked for, or lower.
    pub top: f64,
    /// The left end of the room the line has.
    pub x: f64,
    /// The width of that room.
    pub width: f64,
}

/// The furthest down a line may be moved to find room, in points.
const MAX_MOVE: f64 = 100_000.0;

/// How many times one line is set again in search of a place it fits.
const MAX_ATTEMPTS: u32 = 64;

/// Text set in lines. Coordinates are in points from the top left corner of
/// the box the text was set in, with y downward. That box is `max_width` wide
/// if one was given, and `width` wide otherwise.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    /// The width the text needs: that of its widest line, with the indents
    /// of that line's paragraph. Space at the end of a line does not count.
    pub width: f64,
    pub height: f64,
    /// The lines, from the top. A text that has been set always has at least
    /// one, even if it is empty.
    pub lines: Vec<LineBox>,
    /// The glyphs, line by line and from left to right within a line.
    pub runs: Vec<GlyphRun>,
    /// The fonts that were asked for and not found, each once.
    pub substitutions: Vec<Substitution>,
    /// The families of last resort that drew characters the fonts asked for
    /// lack, each once. See [`Fonts::last_resorts`].
    pub last_resorts: Vec<String>,
    /// How many characters no font here could draw. Each is drawn as its
    /// font draws what it lacks, most often an empty box.
    pub missing: usize,
}

/// One line of a layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LineBox {
    pub top: f64,
    pub baseline: f64,
    pub bottom: f64,
    /// The left end of what the line draws.
    pub x: f64,
    /// The length of what the line draws, without space at its end.
    pub width: f64,
    /// The text of the line, in bytes of the whole text. The lines cover the
    /// text exactly: a `\n` belongs to the line it ends.
    pub range: Range<usize>,
}

/// Glyphs that share a font, a size and a style, in the order they are
/// drawn.
#[derive(Debug, Clone)]
pub struct GlyphRun {
    /// Where a caret can stand among these glyphs: the offset in bytes of
    /// the whole text before which it stands, and its x, in the order the
    /// glyphs are drawn, the last after them all. For an editor.
    pub carets: Vec<(usize, f64)>,
    pub font: FontData,
    /// The family of that font, read from the font itself. It is what was
    /// asked for unless the font was substituted or lacked the characters.
    pub family: String,
    /// The weight that was asked of the family, on the scale where 400 is
    /// regular and 700 is bold.
    pub weight: f32,
    /// Whether an italic or oblique face was asked for.
    pub italic: bool,
    /// The size in points.
    pub size: f32,
    /// Straight red, green, blue and alpha in sRGB.
    pub color: [f32; 4],
    /// The characters the run draws, in the order they are read.
    pub text: String,
    /// The left end of the run.
    pub x: f64,
    /// The baseline of the run. It differs from its line's where the text is
    /// raised or lowered.
    pub baseline: f64,
    /// The length of the run.
    pub advance: f64,
    pub glyphs: Vec<Glyph>,
    /// What the renderer must fake because the font has no such face.
    pub synthesis: Synthesis,
    /// Where on its axes a variable font is set, in the font's own
    /// normalised form (2.14 fixed point). Empty for an ordinary font.
    pub normalized_coords: Vec<i16>,
    pub underline: Option<Decoration>,
    pub strikethrough: Option<Decoration>,
}

/// A glyph and the point its origin is drawn at, which is on the baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub id: u32,
    pub x: f64,
    pub y: f64,
}

/// What a renderer must do to a font that has no bold or no italic face.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Synthesis {
    /// Thicken the outlines.
    pub embolden: bool,
    /// Slant the outlines by this many degrees, clockwise.
    pub skew: Option<f32>,
}

/// A line under or through a run, as long as the run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decoration {
    /// The top edge of the line.
    pub y: f64,
    pub thickness: f64,
}

/// A font that was asked for and not found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Substitution {
    /// The PostScript name the text asked for.
    pub requested: String,
    /// The family used in its place.
    pub family: String,
}

/// One style of a paragraph, ready for Parley.
#[derive(Clone)]
struct Style {
    /// The family to ask Parley for, or `None` for a generic sans-serif.
    family: Option<String>,
    /// The family the font that was asked for, or its stand-in, belongs to.
    named: Option<String>,
    /// Whether the text is symbols, for which the families of last resort
    /// are offered.
    symbols: bool,
    traits: Traits,
    size: f32,
    color: [f32; 4],
    underline: bool,
    strikethrough: bool,
    letter_spacing: f32,
    /// How far the baseline is raised above that of the line.
    raised: f32,
    /// The text the style covers, in bytes of the paragraph.
    range: Range<usize>,
}

/// A paragraph that has been set, and is waiting to learn how wide the whole
/// text is before its lines can be aligned in it.
struct Waiting {
    lines: Range<usize>,
    runs: Range<usize>,
    /// The width the paragraph was aligned in.
    width: f64,
    /// How much of any further width goes to the left of its lines.
    share: f64,
}

impl Default for Fonts {
    fn default() -> Self {
        Self::system()
    }
}

impl fmt::Debug for Fonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fonts").finish_non_exhaustive()
    }
}

impl Fonts {
    /// The fonts installed on this system.
    pub fn system() -> Self {
        Self::with(Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        }))
    }

    /// No fonts but those that are then registered. Text set with these
    /// comes out the same on every machine.
    pub fn empty() -> Self {
        Self::with(Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        }))
    }

    fn with(mut collection: Collection) -> Self {
        Self {
            last_resorts: last_resorts(&mut collection),
            measured: HashMap::new(),
            context: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            scratch: LayoutContext::new(),
            paragraph: parley::Layout::new(),
            resolved: HashMap::new(),
            index: None,
            families: HashMap::new(),
            alone: HashMap::new(),
        }
    }

    /// Adds the fonts in the bytes of a font file. Returns the names of
    /// their families; none, if the bytes are not a font.
    pub fn register(&mut self, data: Vec<u8>) -> Vec<String> {
        let added = self
            .context
            .collection
            .register_fonts(Blob::from(data), None);
        self.resolved.clear();
        self.index = None;
        self.last_resorts = last_resorts(&mut self.context.collection);
        let mut names = Vec::new();
        for (family, _) in added {
            if let Some(name) = self.context.collection.family_name(family)
                && !names.iter().any(|known| known == name)
            {
                names.push(name.to_owned());
            }
        }
        names
    }

    /// Names the family that stands in for fonts that are not found: the
    /// generic sans-serif. The system's fonts come with one; fonts that were
    /// registered do not, and without one a font that is not found draws
    /// nothing. Returns whether there is such a family.
    pub fn set_fallback(&mut self, family: &str) -> bool {
        let collection = &mut self.context.collection;
        let Some(id) = collection.family_id(family) else {
            return false;
        };
        collection.set_generic_families(GenericFamily::SansSerif, std::iter::once(id));
        self.resolved.clear();
        true
    }

    /// Whether this machine has a family of fonts by this name.
    pub fn has_family(&mut self, name: &str) -> bool {
        self.context.collection.family_by_name(name).is_some()
    }

    /// Every family of fonts this machine has, in alphabetical order, each
    /// with the PostScript name of its plainest face (upright, of regular
    /// weight and width), which is how a document names the font.
    ///
    /// A family is what the fonts call their typographic family: a font
    /// may also give an older family name with its weight in it, for
    /// programs that know only regular, bold and italic ("Fira Sans
    /// ExtraBold"), and the system lists both. Here the faces of all those
    /// go under the one family ("Fira Sans"). A family none of whose faces
    /// has a PostScript name is given by its own name.
    pub fn families(&mut self) -> Vec<(String, String)> {
        let names: Vec<String> = self
            .context
            .collection
            .family_names()
            .filter(|name| !name.contains('\0') && !name.starts_with('.'))
            .map(str::to_owned)
            .collect();
        // Each face once, under its typographic family.
        let mut seen = std::collections::HashSet::new();
        let mut grouped: BTreeMap<String, (String, Vec<(String, Traits)>)> = BTreeMap::new();
        for name in names {
            let Some(family) = self.context.collection.family_by_name(&name) else {
                continue;
            };
            for font in family.fonts() {
                let Some(data) = font.load(Some(&mut self.context.source_cache)) else {
                    continue;
                };
                let bytes = data.data();
                let Some(postscript) = name_of(bytes, font.index(), StringId::POSTSCRIPT_NAME)
                else {
                    continue;
                };
                if !seen.insert(postscript.clone()) {
                    continue;
                }
                let typographic = name_of(bytes, font.index(), StringId::TYPOGRAPHIC_FAMILY_NAME)
                    .or_else(|| name_of(bytes, font.index(), StringId::FAMILY_NAME))
                    .unwrap_or_else(|| name.clone());
                let traits = Traits {
                    weight: font.weight(),
                    style: font.style(),
                    width: font.width(),
                };
                grouped
                    .entry(typographic.to_lowercase())
                    .or_insert_with(|| (typographic.clone(), Vec::new()))
                    .1
                    .push((postscript, traits));
            }
            // A family with no face that names itself is still a family.
            if family.fonts().iter().all(|font| {
                font.load(Some(&mut self.context.source_cache))
                    .and_then(|data| name_of(data.data(), font.index(), StringId::POSTSCRIPT_NAME))
                    .is_none()
            }) {
                grouped
                    .entry(name.to_lowercase())
                    .or_insert_with(|| (name.clone(), vec![(name.clone(), Traits::default())]));
            }
        }
        let plain = Traits::default();
        let distance = |traits: &Traits| {
            let weight = (traits.weight.value() - plain.weight.value()).abs();
            let slanted = if traits.style == plain.style {
                0.0
            } else {
                1000.0
            };
            let width = (traits.width.ratio() - plain.width.ratio()).abs() * 1000.0;
            weight + slanted + width
        };
        grouped
            .into_values()
            .filter_map(|(family, faces)| {
                let plainest = faces
                    .into_iter()
                    .min_by(|a, b| distance(&a.1).total_cmp(&distance(&b.1)))?;
                Some((family, plainest.0))
            })
            .collect()
    }

    /// The families that are looked in, in order, for a character that the
    /// font asked for lacks and the system offers no other font for. They
    /// are the ones of a fixed list that this collection has.
    pub fn last_resorts(&self) -> &[String] {
        &self.last_resorts
    }

    /// Sets a text in lines.
    pub fn layout(&mut self, text: &AttributedText, options: &LayoutOptions) -> Layout {
        self.set_all(text, options, None)
    }

    /// How large a text is when set as [`Fonts::layout`] sets it, and the
    /// fonts it lacked, remembered by `source`, which must say the text
    /// (its RTF, as a document holds it): the same text set the same way
    /// again is not set again. Checking a canvas before an edit and after
    /// it measures nearly every text twice (4 December 2026).
    pub fn measure(
        &mut self,
        source: &str,
        text: &AttributedText,
        options: &LayoutOptions,
    ) -> Measure {
        let key = MeasureKey {
            source: source.into(),
            max_width: options.max_width.map(f64::to_bits),
            default_font: options.default_font.clone(),
            default_size: options.default_size.to_bits(),
            default_color: options.default_color.map(f32::to_bits),
            default_alignment: options.default_alignment,
        };
        if let Some(measure) = self.measured.get(&key) {
            return measure.clone();
        }
        let layout = self.layout(text, options);
        let measure = Measure {
            width: layout.width,
            height: layout.height,
            substitutions: layout.substitutions,
        };
        if self.measured.len() >= MEASURES_REMEMBERED {
            self.measured.clear();
        }
        self.measured.insert(key, measure.clone());
        measure
    }

    /// Sets a text in lines that each have their own room, as text does
    /// when it follows the outline of a circle.
    ///
    /// `room` says where each line is to go. It is given the top a line
    /// would have, straight after the one before, and how tall the line is,
    /// and answers with the place it is to have. Paragraphs keep their
    /// indents, spacing and alignment within the room their lines are given.
    /// `options.max_width` is not used to break lines, but should still say
    /// how wide the whole box is.
    pub fn layout_in(
        &mut self,
        text: &AttributedText,
        options: &LayoutOptions,
        room: &mut dyn FnMut(f64, f64) -> Place,
    ) -> Layout {
        self.set_all(text, options, Some(room))
    }

    fn set_all(
        &mut self,
        text: &AttributedText,
        options: &LayoutOptions,
        mut room: Option<&mut (dyn FnMut(f64, f64) -> Place + '_)>,
    ) -> Layout {
        // A text assembled by hand may not hold together. Its styles cannot
        // then be trusted to say where they apply, so it is set without them.
        let plain;
        let text = if text.is_consistent() {
            text
        } else {
            plain = AttributedText::plain(text.text.clone());
            &plain
        };
        let max_width = options
            .max_width
            .filter(|width| !width.is_nan())
            .map(|width| width.clamp(0.0, f64::from(f32::MAX)));

        let mut layout = Layout::default();
        let mut waiting = Vec::new();
        let mut y = 0.0;
        // The space between lines that was left after the last line.
        let mut trailing = 0.0;
        for paragraph in &text.paragraphs {
            let attributes = &paragraph.attributes;
            let left = finite(attributes.left_indent).max(0.0);
            let right = finite(attributes.right_indent).max(0.0);
            let leading = finite(attributes.line_spacing).max(0.0);
            let styles = self.styles(text, paragraph, options, &mut layout.substitutions);
            // `y` is the top of the next line throughout.
            y += finite(attributes.space_before).max(0.0);
            let (share, tops) = self.set(
                text,
                paragraph,
                &styles,
                options,
                max_width,
                y,
                room.as_deref_mut(),
            );
            let first_line = layout.lines.len();
            let first_run = layout.runs.len();
            let body = paragraph_body(text, paragraph);
            let set = &self.paragraph;
            let count = set.len();
            // The height of a line that no font gives one: that of the
            // metrics Parley makes up for want of a font.
            let fontless = styles.first().map_or(16.0, |style| f64::from(style.size));
            for (index, line) in set.lines().enumerate() {
                // A line that was given a place of its own may have been
                // moved down to find room.
                if let Some(top) = tops.get(index) {
                    y = y.max(*top);
                }
                let metrics = line.metrics();
                let mut natural = f64::from(metrics.block_max_coord - metrics.block_min_coord);
                let mut ascent = f64::from(metrics.baseline - metrics.block_min_coord);
                if natural <= 0.0 {
                    // With no font at all nothing is shaped, and the line
                    // has no height of its own.
                    natural = fontless;
                    ascent = fontless * 0.8;
                }
                // Parley sets every line at its natural height. A line of
                // another height grows or shrinks at the top, as Cocoa's do:
                // what it draws keeps its distance from the line's bottom.
                let height = line_height(attributes.line_height, natural);
                let grown = height - natural;
                // What to add to Parley's coordinates for this line to put
                // them on the page.
                let down = y + grown - f64::from(metrics.block_min_coord);
                let hanging = f64::from(metrics.hanging_advance);
                let advance: f64 = line.runs().map(|run| f64::from(run.advance())).sum();
                let start = layout
                    .lines
                    .last()
                    .map_or(0, |last: &LineBox| last.range.end);
                let end = if index + 1 == count {
                    paragraph.range.end
                } else {
                    (paragraph.range.start + line.text_range().end)
                        .clamp(start, paragraph.range.end)
                };
                // Space at the end of a line hangs outside it: to the right,
                // or to the left where the text runs from the right.
                let lead = if set.is_rtl() { hanging } else { 0.0 };
                layout.lines.push(LineBox {
                    top: y,
                    baseline: y + grown + ascent,
                    bottom: y + height,
                    x: left
                        + f64::from(metrics.offset)
                        + f64::from(metrics.inline_min_coord)
                        + lead,
                    width: (advance - hanging).max(0.0),
                    range: start..end,
                });
                for item in line.items() {
                    let PositionedLayoutItem::GlyphRun(run) = item else {
                        continue;
                    };
                    // The first of Parley's styles is the root, and the
                    // paragraph's own follow it.
                    let style = usize::from(run.style_index())
                        .checked_sub(1)
                        .and_then(|index| styles.get(index));
                    let glyph_run = glyph_run(
                        &run,
                        style,
                        (body, paragraph.range.start),
                        left,
                        down,
                        &mut self.families,
                        options,
                    );
                    // A run that draws something visible in a font of last
                    // resort, or with the glyph a font keeps for what it
                    // lacks, is worth telling of.
                    let visible = glyph_run
                        .text
                        .chars()
                        .any(|c| !c.is_whitespace() && !c.is_control());
                    let family = &glyph_run.family;
                    let same = |other: &String| other.eq_ignore_ascii_case(family);
                    if visible
                        && self.last_resorts.iter().any(same)
                        && !style.is_some_and(|style| style.named.as_ref().is_some_and(same))
                        && !layout.last_resorts.iter().any(same)
                    {
                        layout.last_resorts.push(family.clone());
                    }
                    if visible {
                        layout.missing += glyph_run
                            .glyphs
                            .iter()
                            .filter(|glyph| glyph.id == 0)
                            .count();
                    }
                    layout.runs.push(glyph_run);
                }
                y += height + leading;
                trailing = leading;
            }
            if count == 0 {
                // Parley gives every text a line, even an empty one. Should
                // it ever not, the paragraph still takes up its line.
                let at = layout.lines.last().map_or(0, |last| last.range.end);
                layout.lines.push(LineBox {
                    top: y,
                    baseline: y + fontless * 0.8,
                    bottom: y + fontless,
                    x: left,
                    width: 0.0,
                    range: at..paragraph.range.end,
                });
                y += fontless + leading;
                trailing = leading;
            }
            // The space between lines is not wanted after the last of them,
            // but the space after a paragraph is.
            y += finite(attributes.space_after).max(0.0);

            let width = left + f64::from(set.width()) + right;
            layout.width = layout.width.max(width);
            waiting.push(Waiting {
                lines: first_line..layout.lines.len(),
                runs: first_run..layout.runs.len(),
                width,
                share,
            });
            // Hold on to no font longer than the text needs it.
            self.paragraph.clear();
        }
        layout.height = (y - trailing).max(0.0);

        if max_width.is_none() {
            // Each paragraph was aligned within its own width. Now that the
            // width of the whole text is known, align them within that.
            for paragraph in waiting {
                let shift = (layout.width - paragraph.width) * paragraph.share;
                if shift == 0.0 {
                    continue;
                }
                for line in &mut layout.lines[paragraph.lines] {
                    line.x += shift;
                }
                for run in &mut layout.runs[paragraph.runs] {
                    run.x += shift;
                    for glyph in &mut run.glyphs {
                        glyph.x += shift;
                    }
                }
            }
        }
        layout
    }

    /// Shapes one paragraph, breaks it into lines and aligns them, leaving
    /// the result in `self.paragraph`. Returns the share of any spare width
    /// that belongs to the left of its lines: 0 for lines at the left, a half
    /// for centred ones, 1 for lines at the right.
    ///
    /// With `room`, each line is broken to the room it is given, starting
    /// with a line whose top is at `top`, and the tops the lines were given
    /// are returned as well.
    #[allow(clippy::too_many_arguments)]
    fn set(
        &mut self,
        text: &AttributedText,
        paragraph: &Paragraph,
        styles: &[Style],
        options: &LayoutOptions,
        max_width: Option<f64>,
        top: f64,
        room: Option<&mut (dyn FnMut(f64, f64) -> Place + '_)>,
    ) -> (f64, Vec<f64>) {
        let attributes = &paragraph.attributes;
        let body = paragraph_body(text, paragraph);
        let mut builder = self
            .scratch
            .style_run_builder(&mut self.context, body, 1.0, false);
        let last_resorts = &self.last_resorts;
        let family = |style: &Style| {
            let sans = FontFamilyName::Generic(GenericFamily::SansSerif);
            let mut families = match &style.family {
                Some(family) => vec![FontFamilyName::Named(Cow::Owned(family.clone())), sans],
                None => vec![sans],
            };
            if style.symbols {
                families.extend(
                    last_resorts
                        .iter()
                        .map(|family| FontFamilyName::Named(Cow::Owned(family.clone()))),
                );
            }
            FontFamily::List(Cow::Owned(families))
        };
        // Parley's first style is the root of the others, and its font makes
        // every line at least as tall as a line of that font, as the font of
        // a block does in CSS. Cocoa has no such thing: a line is as tall as
        // what is on it. So unless the paragraph is empty, and its one style
        // is there to give its line a height, the root is a style of no size
        // that no text is set in.
        if !body.is_empty()
            && let Some(first) = styles.first()
        {
            builder.push_style(TextStyle {
                font_family: family(first),
                font_size: 0.0,
                ..TextStyle::default()
            });
        }
        // A word too long for a line is broken where the line ends, as
        // Cocoa breaks it, and does not stick out. Where each line has room
        // of its own, a word that does not fit is first tried lower down,
        // where there may be more, and so is kept whole.
        let overflow_wrap = if room.is_some() {
            OverflowWrap::Normal
        } else {
            OverflowWrap::BreakWord
        };
        for style in styles {
            let traits = style.traits;
            let index = builder.push_style(TextStyle {
                font_family: family(style),
                font_size: style.size,
                font_width: traits.width,
                font_style: traits.style,
                font_weight: traits.weight,
                has_underline: style.underline,
                has_strikethrough: style.strikethrough,
                vertical_align: VerticalAlign::length(style.raised),
                letter_spacing: style.letter_spacing,
                overflow_wrap,
                ..TextStyle::default()
            });
            if !style.range.is_empty() {
                builder.push_style_run(index, style.range.clone());
            }
        }
        builder.build_into(&mut self.paragraph, body);

        let stated = match attributes.alignment {
            Alignment::Natural => options.default_alignment,
            stated => stated,
        };
        let alignment = match stated {
            Alignment::Natural => parley::Alignment::Start,
            Alignment::Left => parley::Alignment::Left,
            Alignment::Center => parley::Alignment::Center,
            Alignment::Right => parley::Alignment::Right,
            Alignment::Justified => parley::Alignment::Justify,
        };
        let set = &mut self.paragraph;
        set.set_alignment(alignment, AlignmentOptions::default());
        let indent = finite(attributes.first_line_indent);
        if indent != 0.0 {
            set.set_text_indent(indent as f32, IndentOptions::default());
        }
        let left = finite(attributes.left_indent).max(0.0);
        let right = finite(attributes.right_indent).max(0.0);
        let mut tops = Vec::new();
        match room {
            None => {
                set.break_all_lines(max_width.map(|width| (width - left - right).max(0.0) as f32));
            }
            Some(room) => {
                let leading = finite(attributes.line_spacing).max(0.0);
                let fontless = styles.first().map_or(16.0, |style| f64::from(style.size));
                // How tall the next line is taken to be before it is set:
                // as tall as the one before it.
                let mut guess = fontless * 1.2;
                let mut top = top;
                let mut ask = |top: f64, height: f64| {
                    let place = room(top, height);
                    Place {
                        top: finite(place.top).clamp(top, top + MAX_MOVE),
                        x: finite(place.x),
                        width: (finite(place.width) - left - right).max(0.0),
                    }
                };
                let mut breaker = set.break_lines();
                breaker.state_mut().set_layout_max_advance(f32::INFINITY);
                let put = |breaker: &mut parley::BreakLines<'_, ()>, place: &Place| {
                    let state = breaker.state_mut();
                    state.set_line_x(place.x as f32);
                    state.set_line_max_advance(place.width as f32);
                };
                // How tall a line came out, and how long what is on it is.
                let measure = |yielded: &parley::YieldData| match yielded {
                    parley::YieldData::LineBreak(line) => {
                        let natural = line.line_y_end - line.line_y_start;
                        let natural = if natural > 0.0 { natural } else { fontless };
                        let metrics = &line.metrics;
                        Some((
                            line_height(attributes.line_height, natural),
                            f64::from(metrics.advance - metrics.hanging_advance),
                        ))
                    }
                    _ => None,
                };
                // No paragraph has more lines than it has bytes, and one.
                'lines: for _ in 0..=body.len() {
                    let mut from = top;
                    let mut asked = guess;
                    let mut place = ask(from, asked);
                    put(&mut breaker, &place);
                    let Some(yielded) = breaker.break_next() else {
                        break;
                    };
                    let Some((mut tall, mut long)) = measure(&yielded) else {
                        // The text has nothing in it that stops a line for
                        // any other reason; should it ever, go on.
                        continue;
                    };
                    // A line may have to be set again: in the room a line of
                    // its true height has, if it is not as tall as it was
                    // taken to be, or lower down, if it does not fit where
                    // it is and there is more room below, as there is under
                    // the top of a circle.
                    for attempt in 0..MAX_ATTEMPTS {
                        let better = if (tall - asked).abs() > 0.25 {
                            asked = tall;
                            let again = ask(from, tall);
                            if again == place {
                                // A line of its true height has the same
                                // room. It need not be set again for that,
                                // but it may still not fit there.
                                continue;
                            }
                            again
                        } else if long > place.width + 0.5 {
                            let step = (tall / 4.0).max(1.0) * (1.0 + f64::from(attempt) / 8.0);
                            from = place.top + step;
                            let lower = ask(from, tall);
                            if lower.width <= place.width {
                                break;
                            }
                            lower
                        } else {
                            break;
                        };
                        if better == place || !breaker.revert() {
                            break;
                        }
                        put(&mut breaker, &better);
                        let Some(again) = breaker.break_next() else {
                            break 'lines;
                        };
                        let Some(measured) = measure(&again) else {
                            break;
                        };
                        (tall, long) = measured;
                        place = better;
                    }
                    tops.push(place.top);
                    guess = tall;
                    top = place.top + tall + leading;
                }
                breaker.finish();
            }
        }

        let from_the_right = if set.is_rtl() { 1.0 } else { 0.0 };
        let share = match stated {
            Alignment::Left => 0.0,
            Alignment::Center => 0.5,
            Alignment::Right => 1.0,
            Alignment::Natural | Alignment::Justified => from_the_right,
        };
        (share, tops)
    }

    /// The styles of a paragraph, in the order of its text.
    fn styles(
        &mut self,
        text: &AttributedText,
        paragraph: &Paragraph,
        options: &LayoutOptions,
        substitutions: &mut Vec<Substitution>,
    ) -> Vec<Style> {
        let start = paragraph.range.start;
        let end = start + paragraph_body(text, paragraph).len();
        let mut styles = Vec::new();
        if start == end {
            // An empty line is as tall as its line break, or failing that
            // the character before it, would have been.
            let attributes = text
                .attributes_at(start)
                .or_else(|| text.runs.last().map(|run| &run.attributes));
            let style = self.style(attributes, 0..0, options, substitutions);
            styles.push(style);
            return styles;
        }
        let first = text.runs.partition_point(|run| run.range.end <= start);
        for run in &text.runs[first..] {
            if run.range.start >= end {
                break;
            }
            let range = run.range.start.max(start) - start..run.range.end.min(end) - start;
            if styles.len() == MAX_STYLES {
                // Too many to tell apart: the last style takes the rest.
                if let Some(last) = styles.last_mut() {
                    last.range.end = end - start;
                }
                break;
            }
            let style = self.style(Some(&run.attributes), range, options, substitutions);
            // Symbols are set apart, since they alone are offered the
            // families of last resort.
            let body = text.text.get(start..end).unwrap_or("");
            for (range, symbols) in symbol_stretches(body, style.range.clone()) {
                if styles.len() == MAX_STYLES {
                    break;
                }
                styles.push(Style {
                    range,
                    symbols,
                    ..style.clone()
                });
            }
            if let Some(last) = styles.last_mut() {
                // Whatever the limit cut off stays in the last style.
                last.range.end = style.range.end;
            }
        }
        styles
    }

    /// One style: the attributes of a run, with the defaults filled in and
    /// the font found.
    fn style(
        &mut self,
        attributes: Option<&CharacterAttributes>,
        range: Range<usize>,
        options: &LayoutOptions,
        substitutions: &mut Vec<Substitution>,
    ) -> Style {
        let default = CharacterAttributes::default();
        let attributes = attributes.unwrap_or(&default);
        let name = attributes.font.as_deref().unwrap_or(&options.default_font);
        let face = self.face(name);
        if !face.exact && !substitutions.iter().any(|known| known.requested == name) {
            let family = match &face.family {
                Some(family) => family.clone(),
                None => self.sans_serif(),
            };
            substitutions.push(Substitution {
                requested: name.to_owned(),
                family,
            });
        }
        // Bold and italic add to what the name of the font says. Where they
        // change nothing, the very face that was named is wanted, and where
        // they do, another face of its family is.
        let mut traits = face.traits;
        if attributes.bold && traits.weight.value() < FontWeight::BOLD.value() {
            traits.weight = FontWeight::BOLD;
        }
        if attributes.italic && traits.style == FontStyle::Normal {
            traits.style = FontStyle::Italic;
        }
        let named = face.family.clone();
        let family = if traits == face.traits {
            face.alone.or(face.family)
        } else {
            face.family
        };

        let usable = |size: &f64| size.is_finite() && *size > 0.0;
        let size = attributes
            .size
            .filter(usable)
            .or(Some(options.default_size).filter(usable))
            .unwrap_or(16.0)
            .clamp(MIN_SIZE, MAX_SIZE);
        // Cocoa raises a superscript and lowers a subscript without making
        // it smaller. A stated shift moves it from there.
        let script = match attributes.script {
            ScriptPosition::Normal => 0.0,
            ScriptPosition::Superscript => size / 3.0,
            ScriptPosition::Subscript => -size / 5.0,
        };
        let raised = (finite(attributes.baseline_shift) + script) as f32;
        Style {
            family,
            named,
            symbols: false,
            traits,
            size: size as f32,
            color: attributes
                .color
                .map_or(options.default_color, |color| color.to_srgb()),
            underline: attributes.underline,
            strikethrough: attributes.strikethrough,
            letter_spacing: finite(attributes.kerning.unwrap_or(0.0)) as f32,
            raised,
            range,
        }
    }

    /// The name of the family a generic sans-serif comes to here.
    fn sans_serif(&mut self) -> String {
        let collection = &mut self.context.collection;
        let first = collection.generic_families(GenericFamily::SansSerif).next();
        first
            .and_then(|family| collection.family_name(family))
            .unwrap_or("sans-serif")
            .to_owned()
    }

    /// Finds the font a PostScript name asks for, or the nearest thing.
    fn face(&mut self, name: &str) -> Face {
        if let Some(face) = self.resolved.get(name) {
            return face.clone();
        }
        let face = self.find(name);
        if self.resolved.len() >= MAX_REMEMBERED {
            self.resolved.clear();
        }
        self.resolved.insert(name.to_owned(), face.clone());
        face
    }

    /// Fontique knows fonts by family, not by PostScript name, so the name
    /// is taken apart to guess the family, and the guess is checked against
    /// the PostScript names in the font files themselves.
    fn find(&mut self, name: &str) -> Face {
        // A PostScript name is a family and, after a hyphen, a style:
        // `HelveticaNeue-CondensedBold`.
        let (base, style) = name.split_once('-').unwrap_or((name, ""));
        let base_words = words(base);
        let traits = if style.is_empty() {
            // With no hyphen, any words after the first may be the style.
            Traits::parse(base_words.get(1..).unwrap_or(&[]))
        } else {
            Traits::parse(&words(style))
        };

        // The name may itself be a family (`Helvetica`), and so may the part
        // before the hyphen, as it stands or with its words apart
        // (`Helvetica Neue`).
        let mut candidates = vec![name.to_owned()];
        if !style.is_empty() {
            candidates.push(base.to_owned());
        }
        candidates.push(base_words.join(" "));
        candidates.dedup();
        let mut nearest = None;
        for candidate in &candidates {
            let Some(family) = self.context.collection.family_by_name(candidate) else {
                continue;
            };
            let found = faces(&family, &mut self.context.source_cache)
                .into_iter()
                .find(|found| found.postscript.eq_ignore_ascii_case(name));
            if let Some(found) = found {
                return self.exact(found);
            }
            let face = Face {
                family: Some(family.name().to_owned()),
                alone: None,
                traits,
                exact: candidate == name,
            };
            if face.exact {
                // A family asked for by its own name is what was asked for.
                return face;
            }
            // The family is here, but it has no such face. Keep it in case
            // nothing better turns up.
            nearest.get_or_insert(face);
        }

        // Some names do not lead to their family: `ArialMT` is in Arial,
        // `Arial-Black` is not, and `STHeitiSC-Light` is in Heiti SC. For
        // those, look through everything; but only where some family here
        // has a name the font's could hold, which looking through every
        // font file on the machine costs a fifth of a second to find out
        // otherwise (4 December 2026: a document from a Mac, its fonts
        // all missing here, paid that at every command on Linux).
        if self.index.is_none() && !self.might_have(base) {
            return nearest.unwrap_or(Face {
                family: None,
                alone: None,
                traits,
                exact: false,
            });
        }
        let context = &mut self.context;
        let index = self.index.get_or_insert_with(|| every_face(context));
        if let Some(found) = index.get(&name.to_lowercase()).cloned() {
            return self.exact(found);
        }
        nearest.unwrap_or(Face {
            family: None,
            alone: None,
            traits,
            exact: false,
        })
    }

    /// Whether a family here could hold a face whose PostScript name begins
    /// so: whether, in small letters and digits alone, some family's name
    /// is in it (`heitisc` in `stheitisc`, `arial` in `arialmt`), or it
    /// begins one (`arial` of `arialblack`).
    fn might_have(&mut self, base: &str) -> bool {
        let squash = |name: &str| -> String {
            name.chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|c| c.to_ascii_lowercase())
                .collect()
        };
        let wanted = squash(base);
        if wanted.is_empty() {
            return true;
        }
        self.context.collection.family_names().any(|family| {
            let family = squash(family);
            !family.is_empty() && (wanted.contains(&family) || family.starts_with(&wanted))
        })
    }

    /// The face for a font that was found by its PostScript name.
    fn exact(&mut self, found: Found) -> Face {
        let alone = found
            .rivalled
            .then(|| self.alone(&found.postscript, &found.font))
            .flatten();
        Face {
            family: Some(found.family),
            alone,
            traits: found.traits,
            exact: true,
        }
    }

    /// Makes a family that holds one face and no other, and returns its
    /// name.
    ///
    /// Parley chooses a face by family, weight, slant and width, and some
    /// families have two faces alike in all of those: Avenir's Book and Roman
    /// are both of weight 400. The only way to be sure of one is to register
    /// it again under a name of its own.
    fn alone(&mut self, postscript: &str, font: &FontInfo) -> Option<String> {
        let key = postscript.to_lowercase();
        if let Some(family) = self.alone.get(&key) {
            return family.clone();
        }
        let family = self.set_alone(postscript, font);
        // A failure is remembered too, so that it is not tried again.
        self.alone.insert(key, family.clone());
        family
    }

    fn set_alone(&mut self, postscript: &str, font: &FontInfo) -> Option<String> {
        let data = font.load(Some(&mut self.context.source_cache))?;
        let face = FontRef::from_index(data.data(), font.index()).ok()?;
        // A face in a file of its own can be registered as it is. One in a
        // collection has to be taken out of it first.
        let data = match face.ttc_index() {
            None => data,
            Some(_) => Blob::from(lone_face(data.data(), font.index())?),
        };
        // A name no honest font file gives a family. Should one do so all
        // the same, the family has more than this face and is not used.
        let family = format!("{postscript}\u{0}alone");
        let collection = &mut self.context.collection;
        collection.register_fonts(
            data,
            Some(FontInfoOverride {
                family_name: Some(&family),
                ..FontInfoOverride::default()
            }),
        );
        let registered = collection.family_by_name(&family)?;
        (registered.fonts().len() == 1).then_some(family)
    }
}

/// Whether a character is a symbol and not writing: an arrow, a sign of
/// mathematics or of a keyboard, a box, a shape, a dingbat. These belong to
/// no script.
fn is_symbol(c: char) -> bool {
    matches!(
        u32::from(c),
        // Daggers, bullets, reference marks and the like, but not the
        // dashes and quotation marks of ordinary prose, which every font
        // for prose has, nor the spaces and invisible marks around them.
        0x2020..=0x2023 | 0x203B..=0x205E
        // Currency, letterlike signs, number forms.
        | 0x20A0..=0x20CF | 0x2100..=0x218F
        // Arrows, mathematics, technical signs, pictures of controls,
        // enclosed numbers, boxes, blocks, shapes, miscellaneous symbols and
        // dingbats, and more mathematics and arrows.
        | 0x2190..=0x27FF | 0x2900..=0x2BFF
        // The sign that stands for a character that could not be read.
        | 0xFFFD
    )
}

/// Whether a character belongs with the one before it, whatever that is: a
/// mark that combines with it, or one that chooses how it looks.
fn joins(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0300..=0x036F | 0x200D | 0x20D0..=0x20FF | 0xFE00..=0xFE0F
    )
}

/// Divides a stretch of a paragraph into stretches of symbols and stretches
/// of everything else, in order. An empty stretch comes back as it is.
fn symbol_stretches(body: &str, range: Range<usize>) -> Vec<(Range<usize>, bool)> {
    let text = body.get(range.clone()).unwrap_or("");
    let mut stretches: Vec<(Range<usize>, bool)> = Vec::new();
    for (at, c) in text.char_indices() {
        let at = range.start + at;
        let end = at + c.len_utf8();
        match stretches.last_mut() {
            Some((last, symbols)) if joins(c) || *symbols == is_symbol(c) => last.end = end,
            _ => stretches.push((at..end, is_symbol(c))),
        }
    }
    if stretches.is_empty() {
        stretches.push((range, false));
    }
    stretches
}

/// The families of last resort that a collection has.
fn last_resorts(collection: &mut Collection) -> Vec<String> {
    LAST_RESORTS
        .iter()
        .filter_map(|name| {
            let id = collection.family_id(name)?;
            Some(collection.family_name(id)?.to_owned())
        })
        .collect()
}

/// A face as its font file describes it.
#[derive(Clone)]
struct Found {
    postscript: String,
    family: String,
    traits: Traits,
    /// Whether another face of the family, with another name, has the same
    /// traits, so that the traits do not single this one out.
    rivalled: bool,
    font: FontInfo,
}

/// The faces of a family that have PostScript names.
fn faces(family: &FamilyInfo, cache: &mut SourceCache) -> Vec<Found> {
    let mut faces: Vec<Found> = family
        .fonts()
        .iter()
        .filter_map(|font| {
            Some(Found {
                postscript: postscript_name(font, cache)?,
                family: family.name().to_owned(),
                traits: Traits {
                    weight: font.weight(),
                    style: font.style(),
                    width: font.width(),
                },
                rivalled: false,
                font: font.clone(),
            })
        })
        .collect();
    for index in 0..faces.len() {
        let face = &faces[index];
        let rivalled = faces
            .iter()
            .any(|other| other.traits == face.traits && other.postscript != face.postscript);
        faces[index].rivalled = rivalled;
    }
    faces
}

/// Every face in a collection, by its PostScript name in lower case.
fn every_face(context: &mut FontContext) -> HashMap<String, Found> {
    // The families made to hold one face each are not the font's own.
    let names: Vec<String> = context
        .collection
        .family_names()
        .filter(|name| !name.contains('\0'))
        .map(str::to_owned)
        .collect();
    let mut index = HashMap::new();
    for name in names {
        let Some(family) = context.collection.family_by_name(&name) else {
            continue;
        };
        for face in faces(&family, &mut context.source_cache) {
            index.entry(face.postscript.to_lowercase()).or_insert(face);
        }
    }
    index
}

/// The PostScript name a font file gives one of its faces.
fn postscript_name(font: &FontInfo, cache: &mut SourceCache) -> Option<String> {
    let data = font.load(Some(cache))?;
    name_of(data.data(), font.index(), StringId::POSTSCRIPT_NAME)
}

/// Copies one face out of a collection of them, as a font file of its own.
///
/// The faces of a collection share tables, and each has a directory saying
/// where its tables are. The new file has that directory and those tables
/// and nothing else. The tables are copied whole and unread.
fn lone_face(data: &[u8], index: u32) -> Option<Vec<u8>> {
    let font = FontRef::from_index(data, index).ok()?;
    let records = font.table_directory.table_records();
    let count = u16::try_from(records.len())
        .ok()
        .filter(|count| *count > 0)?;
    let directory = 12 + 16 * records.len();
    let mut tables = Vec::with_capacity(records.len());
    let mut length = directory;
    for record in records {
        let table = font.table_data(record.tag())?.as_bytes();
        length = length.checked_add(table.len().checked_next_multiple_of(4)?)?;
        tables.push((record, table));
    }
    // The tables of an honest face do not overlap, so together they are no
    // larger than the file. A dishonest one must not make this copy huge.
    if length > directory + data.len().checked_add(4 * records.len())? {
        return None;
    }

    let mut file = Vec::with_capacity(length);
    file.extend(font.table_directory.sfnt_version().to_be_bytes());
    file.extend(count.to_be_bytes());
    // Three numbers that once sped a search of the directory. Nothing reads
    // them now, but a well-formed file has them.
    let selector = count.ilog2();
    let range = 16 * (1_u32 << selector);
    let short = |number: u32| u16::try_from(number).unwrap_or(u16::MAX).to_be_bytes();
    file.extend(short(range));
    file.extend(short(selector));
    file.extend(short(u32::from(count) * 16 - range));
    let mut offset = directory;
    for (record, table) in &tables {
        file.extend(record.tag().to_be_bytes());
        file.extend(record.checksum().to_be_bytes());
        file.extend(u32::try_from(offset).ok()?.to_be_bytes());
        file.extend(u32::try_from(table.len()).ok()?.to_be_bytes());
        offset += table.len().next_multiple_of(4);
    }
    for (_, table) in &tables {
        file.extend(*table);
        file.resize(file.len().next_multiple_of(4), 0);
    }
    Some(file)
}

/// One of the names in a font file, in English if it has it in English.
fn name_of(data: &[u8], index: u32, id: StringId) -> Option<String> {
    let font = FontRef::from_index(data, index).ok()?;
    let name: String = font
        .localized_strings(id)
        .english_or_first()?
        .chars()
        .take(200)
        .collect();
    (!name.is_empty()).then_some(name)
}

impl Traits {
    /// Reads traits from the words of the style part of a PostScript name:
    /// `Bold`, `Demi Bold Italic`, `Condensed Black`, `W3`.
    fn parse(words: &[&str]) -> Self {
        let words: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
        let mut traits = Self::default();
        let mut at = 0;
        while at < words.len() {
            // `Semi Bold` and `Ultra Light` are one trait in two words.
            let pair = words
                .get(at + 1)
                .and_then(|next| Trait::named(&format!("{}{next}", words[at])));
            let found = match pair {
                Some(found) => {
                    at += 2;
                    Some(found)
                }
                None => {
                    at += 1;
                    Trait::named(&words[at - 1])
                }
            };
            match found {
                Some(Trait::Weight(weight)) => traits.weight = FontWeight::new(weight),
                Some(Trait::Style(style)) => traits.style = style,
                Some(Trait::Width(ratio)) => traits.width = FontWidth::from_ratio(ratio),
                None => {}
            }
        }
        traits
    }
}

/// One thing a word in the name of a font says about it.
enum Trait {
    Weight(f32),
    Style(FontStyle),
    Width(f32),
}

impl Trait {
    /// What a word, in lower case, says. These are the words type foundries
    /// use, with the weights CSS gives them.
    fn named(word: &str) -> Option<Self> {
        Some(match word {
            "thin" | "hairline" => Self::Weight(100.0),
            "ultralight" | "extralight" => Self::Weight(200.0),
            "light" => Self::Weight(300.0),
            "semilight" | "demilight" => Self::Weight(350.0),
            "regular" | "roman" | "normal" | "plain" | "book" => Self::Weight(400.0),
            "medium" => Self::Weight(500.0),
            "semibold" | "demibold" | "demi" => Self::Weight(600.0),
            "bold" => Self::Weight(700.0),
            "extrabold" | "ultrabold" | "heavy" => Self::Weight(800.0),
            "black" => Self::Weight(900.0),
            "extrablack" | "ultrablack" => Self::Weight(950.0),
            "italic" | "ital" | "it" => Self::Style(FontStyle::Italic),
            "oblique" | "obl" | "slanted" | "inclined" => Self::Style(FontStyle::Oblique(None)),
            "ultracondensed" => Self::Width(0.5),
            "extracondensed" => Self::Width(0.625),
            "condensed" | "cond" | "narrow" | "compressed" => Self::Width(0.75),
            "semicondensed" => Self::Width(0.875),
            "semiexpanded" | "semiextended" => Self::Width(1.125),
            "expanded" | "extended" | "wide" => Self::Width(1.25),
            "extraexpanded" | "extraextended" => Self::Width(1.5),
            "ultraexpanded" | "ultraextended" => Self::Width(2.0),
            // The Hiragino fonts number their weights: `W3`, `W6`.
            _ => {
                let digit = word.strip_prefix('w')?;
                let number: u8 = digit.parse().ok().filter(|number| *number <= 9)?;
                Self::Weight(f32::from(number.max(1)) * 100.0)
            }
        })
    }
}

/// Splits a name where its words run together: `HelveticaNeue` is
/// `Helvetica` and `Neue`, and `SFProText` is `SF`, `Pro` and `Text`.
fn words(name: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = 0;
    let mut before: Option<char> = None;
    let mut characters = name.char_indices().peekable();
    while let Some((at, c)) = characters.next() {
        let after = characters.peek().map(|(_, next)| *next);
        let separator = c == ' ' || c == '-' || c == '_';
        // A capital starts a word after a small letter, and so does the last
        // capital of a run of them when a small letter follows it.
        let starts = c.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || (before.is_uppercase() && after.is_some_and(char::is_lowercase))
            });
        if separator || starts {
            if start < at {
                words.push(&name[start..at]);
            }
            start = if separator { at + c.len_utf8() } else { at };
        }
        before = Some(c);
    }
    if start < name.len() {
        words.push(&name[start..]);
    }
    words
}

/// How tall a line is to be, given how tall what is on it makes it.
fn line_height(stated: LineHeight, natural: f64) -> f64 {
    let positive = |number: f64| Some(finite(number)).filter(|number| *number > 0.0);
    let height = match stated {
        LineHeight::Natural => None,
        LineHeight::Multiple(multiple) => {
            positive(multiple).map(|multiple| natural * multiple.min(1000.0))
        }
        LineHeight::AtLeast(least) => positive(least).map(|least| least.max(natural)),
        LineHeight::Exactly(height) => positive(height),
    };
    height.unwrap_or(natural)
}

/// The text of a paragraph without the `\n` that ends it.
fn paragraph_body<'a>(text: &'a AttributedText, paragraph: &Paragraph) -> &'a str {
    let whole = text.text.get(paragraph.range.clone()).unwrap_or("");
    whole.strip_suffix('\n').unwrap_or(whole)
}

/// A length a document stated, or zero if it is not a number at all.
fn finite(length: f64) -> f64 {
    if length.is_finite() {
        length.clamp(-MAX_SIZE * 100.0, MAX_SIZE * 100.0)
    } else {
        0.0
    }
}

/// Copies one of Parley's glyph runs out, moved to its place in the whole
/// text: `left` and `down` are where its paragraph's line begins.
fn glyph_run(
    run: &parley::GlyphRun<'_, ()>,
    style: Option<&Style>,
    // The paragraph's words, and where they begin in the whole text.
    (body, body_start): (&str, usize),
    left: f64,
    down: f64,
    families: &mut HashMap<(u64, u32), String>,
    options: &LayoutOptions,
) -> GlyphRun {
    let shaped = run.run();
    let font = shaped.font().clone();
    let metrics = shaped.font_metrics();
    let baseline = down + f64::from(run.baseline());

    let key = (font.data.id(), font.index);
    if families.len() >= MAX_REMEMBERED && !families.contains_key(&key) {
        families.clear();
    }
    let family = families
        .entry(key)
        .or_insert_with(|| {
            let data = font.data.data();
            name_of(data, font.index, StringId::TYPOGRAPHIC_FAMILY_NAME)
                .or_else(|| name_of(data, font.index, StringId::FAMILY_NAME))
                .unwrap_or_default()
        })
        .clone();

    // Within one of Parley's runs a style covers one stretch of text, so the
    // characters of this glyph run are those the two have in common.
    let all = shaped.text_range();
    let text = style
        .map(|style| all.start.max(style.range.start)..all.end.min(style.range.end))
        .and_then(|range| body.get(range))
        .unwrap_or("")
        .to_owned();

    let decoration = |decoration: &Option<parley::Decoration<()>>, offset: f32, size: f32| {
        decoration.as_ref().map(|decoration| Decoration {
            // The offset is how far the top of the line is above the
            // baseline.
            y: baseline - f64::from(decoration.offset.unwrap_or(offset)),
            thickness: f64::from(decoration.size.unwrap_or(size)),
        })
    };
    // Where a caret can stand in this run: before each of its clusters, in
    // the order they are drawn, and after the last.
    let mut carets = Vec::new();
    let mut x = left + f64::from(run.offset());
    let range = style.map_or(all.clone(), |style| {
        all.start.max(style.range.start)..all.end.min(style.range.end)
    });
    for cluster in shaped.visual_clusters() {
        let cluster_range = cluster.text_range();
        if cluster_range.start < range.start || cluster_range.start >= range.end {
            continue;
        }
        carets.push((body_start + cluster_range.start, x));
        x += f64::from(cluster.advance());
    }
    carets.push((body_start + range.end, x));
    let drawn = run.style();
    let attributes = shaped.font_attrs();
    let synthesis = shaped.synthesis();
    GlyphRun {
        carets,
        family,
        weight: attributes.weight.value(),
        italic: attributes.style != FontStyle::Normal,
        size: shaped.font_size(),
        color: style.map_or(options.default_color, |style| style.color),
        text,
        x: left + f64::from(run.offset()),
        baseline,
        advance: f64::from(run.advance()),
        glyphs: run
            .positioned_glyphs()
            .map(|glyph| Glyph {
                id: glyph.id,
                x: left + f64::from(glyph.x),
                y: down + f64::from(glyph.y),
            })
            .collect(),
        synthesis: Synthesis {
            embolden: synthesis.embolden(),
            skew: synthesis.skew(),
        },
        normalized_coords: shaped
            .normalized_coords()
            .iter()
            .map(|coord| coord.to_bits())
            .collect(),
        underline: decoration(
            &drawn.underline,
            metrics.underline_offset,
            metrics.underline_size,
        ),
        strikethrough: decoration(
            &drawn.strikethrough,
            metrics.strikethrough_offset,
            metrics.strikethrough_size,
        ),
        font,
    }
}

#[cfg(test)]
mod tests;
