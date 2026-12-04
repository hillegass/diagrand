//! The properties of graphics that can be set by name.
//!
//! One table says what every property is called, what kind of value it
//! takes, what it applies to, and how it is read and changed. The command
//! line's `set` and `properties` are driven by it, and the inspectors of the
//! window will be: so a property has one name and one set of rules wherever
//! it is met.
//!
//! A value arrives as text ([`Property::parse`]) or already typed
//! ([`Value`]). Reading a property gives it back as text, in the form `set`
//! takes.

use std::collections::BTreeSet;

use diagrand_geom::{arrowhead_names, builtin_names, is_known_shape};
use diagrand_model::{
    Alignment, Canvas, Cap, Color, FillKind, Graphic, GraphicKind, ImageSizing, Join, Point,
    Routing, Shape, TextFit, Vec2, VerticalPlacement,
};
use diagrand_text::attributed::{Alignment as ParagraphAlignment, AttributedText};
use diagrand_text::rtf::{read_attributed, read_shared};
use diagrand_text::rtf_write::{PlainStyle, write_attributed, write_plain};

use crate::arrange::{self, Effect};
use crate::session::CommandError;

/// A value for a property.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
    Flag(bool),
    /// Red, green, blue and alpha in sRGB, each from 0 to 1.
    Color([f64; 4]),
    /// One of a property's named choices, as the table spells it.
    Choice(String),
}

/// What kind of value a property takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    /// A number between two bounds, both allowed.
    Number {
        least: f64,
        most: f64,
    },
    Flag,
    Color,
    Choice(&'static [&'static str]),
    /// The name of an outline: a built-in shape, or one the canvas defines.
    ShapeName,
    /// The name of an arrowhead, or `none`.
    ArrowName,
    /// Magnets: a preset's name or a list of points ([`crate::magnets`]).
    Magnets,
}

/// Which graphics a property is set on, when the object named is a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// The object named, whatever it is.
    Whole,
    /// Everything in a group that the property applies to, at any depth.
    Leaves,
}

/// Which side of a graphic's bounds a geometric property is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    X,
    Y,
    Width,
    Height,
}

/// How a property is read and changed.
#[derive(Clone, Copy)]
pub(crate) enum Access {
    /// Through the bounds of the graphic, which takes the rest of the
    /// canvas with it: lines follow.
    Bounds(Side),
    /// Through the graphic alone. `get` is `None` where the property does
    /// not apply; `set` returns whether the graphic's outline or route may
    /// have changed, so that lines must be settled.
    Field {
        get: fn(&Graphic) -> Option<String>,
        set: fn(&mut Graphic, &Value) -> bool,
    },
}

/// One property.
pub struct Property {
    pub name: &'static str,
    pub kind: Kind,
    /// What it applies to, in words.
    pub applies: &'static str,
    pub help: &'static str,
    pub(crate) reach: Reach,
    pub(crate) access: Access,
}

const NO: &str = "no";
const YES: &str = "yes";

fn flag(value: bool) -> String {
    if value { YES } else { NO }.to_owned()
}

fn number(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    let text = format!("{rounded:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A color of the model from a value. Anything else leaves black, which
/// cannot happen for a value the table parsed.
fn color(value: &Value) -> Color {
    let Value::Color([red, green, blue, alpha]) = value else {
        return Color::black();
    };
    let mut color = Color::srgb(*red, *green, *blue);
    color.alpha = *alpha;
    color
}

fn as_number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => *number,
        _ => 0.0,
    }
}

fn as_flag(value: &Value) -> bool {
    matches!(value, Value::Flag(true))
}

fn as_text(value: &Value) -> &str {
    match value {
        Value::Text(text) | Value::Choice(text) => text,
        _ => "",
    }
}

fn shape(graphic: &Graphic) -> Option<&Shape> {
    graphic.as_shape()
}

fn shape_mut(graphic: &mut Graphic) -> Option<&mut Shape> {
    match &mut graphic.kind {
        GraphicKind::Shape(shape) => Some(shape),
        _ => None,
    }
}

fn is_line(graphic: &Graphic) -> bool {
    graphic.as_line().is_some()
}

/// A shape or a line: what has a stroke and a shadow.
fn drawn(graphic: &Graphic) -> bool {
    graphic.as_shape().is_some() || is_line(graphic)
}

/// The text of a shape and the one style it is taken to have: that of its
/// first character and first paragraph, or OmniGraffle's defaults.
fn text_of(shape: &Shape) -> (String, PlainStyle) {
    let mut style = PlainStyle::default();
    let Some(rtf) = &shape.text.rtf else {
        return (String::new(), style);
    };
    let read = read_shared(rtf);
    let rich = &read.attributed;
    if let Some(run) = rich.runs.first() {
        if let Some(font) = &run.attributes.font {
            style.font = font.clone();
        }
        if let Some(size) = run.attributes.size {
            style.size = size;
        }
        if let Some(color) = &run.attributes.color {
            style.color = color.to_srgb().map(f64::from);
        }
    }
    if let Some(paragraph) = rich.paragraphs.first() {
        style.alignment = match paragraph.attributes.alignment {
            // A paragraph that says nothing takes the shape's alignment
            // where that says left, right or justified, and otherwise starts
            // at the left, as OmniGraffle sets it (`text::shape::setting`).
            ParagraphAlignment::Natural => match shape.text.alignment {
                Alignment::Right => ParagraphAlignment::Right,
                Alignment::Justified => ParagraphAlignment::Justified,
                Alignment::Left | Alignment::Center | Alignment::Other(_) => {
                    ParagraphAlignment::Left
                }
            },
            stated => stated,
        };
    }
    (rich.text.clone(), style)
}

/// Whether a text has more than one style: runs of several kinds, or
/// paragraphs not all set alike. Such a text is made one style when its
/// words are replaced.
pub fn has_several_styles(graphic: &Graphic) -> bool {
    let Some(rtf) = shape(graphic).and_then(|shape| shape.text.rtf.as_deref()) else {
        return false;
    };
    let read = read_shared(rtf);
    let rich = &read.attributed;
    rich.runs.len() > 1
        || rich
            .paragraphs
            .windows(2)
            .any(|pair| pair[0].attributes != pair[1].attributes)
}

/// Changes one thing about how the text of a shape is set, keeping every
/// other style it has: `edit` is given the text with all its runs and
/// paragraphs.
fn restyle(graphic: &mut Graphic, edit: impl FnOnce(&mut AttributedText)) -> bool {
    let rich = shape(graphic)
        .and_then(|shape| shape.text.rtf.as_deref())
        .map(|rtf| read_attributed(rtf).attributed)
        .filter(|rich| !rich.text.is_empty());
    let Some(mut rich) = rich else {
        // No words: the shape's own text style is what is changed, for the
        // words typed into it later (and for a drawing tool's template,
        // the shapes it draws).
        restyle_defaults(graphic, edit);
        return false;
    };
    edit(&mut rich);
    merge_runs(&mut rich);
    rewrite(graphic, &rich)
}

/// The style of a shape's words as it is shown and set: that of its first
/// character and paragraph where it has words, and where it has none, the
/// shape's own (`FontInfo` and its alignment), which words typed into it
/// take.
fn words_style(graphic: &Graphic, shape: &Shape) -> PlainStyle {
    let words = text_of(shape);
    if !words.0.is_empty() {
        return words.1;
    }
    PlainStyle {
        font: graphic.font.effective_font().to_owned(),
        size: graphic.font.effective_size(),
        color: graphic
            .font
            .color
            .as_ref()
            .map_or([0.0, 0.0, 0.0, 1.0], |color| {
                color.to_rgba8().map(|part| f64::from(part) / 255.0)
            }),
        alignment: match shape.text.alignment {
            Alignment::Left => ParagraphAlignment::Left,
            Alignment::Right => ParagraphAlignment::Right,
            Alignment::Justified => ParagraphAlignment::Justified,
            Alignment::Center | Alignment::Other(_) => ParagraphAlignment::Center,
        },
    }
}

/// Changes the text style of a shape with no words: its own font, size,
/// color and alignment, as `edit` changes a word in that style.
fn restyle_defaults(graphic: &mut Graphic, edit: impl FnOnce(&mut AttributedText)) {
    use diagrand_text::attributed::{CharacterAttributes, ParagraphAttributes};
    let Some(shape) = shape(graphic) else {
        return;
    };
    let style = words_style(graphic, shape);
    let mut rich = AttributedText::uniform(
        "x",
        CharacterAttributes {
            font: Some(style.font),
            size: Some(style.size),
            color: Some(srgb(style.color)),
            ..Default::default()
        },
        ParagraphAttributes {
            alignment: style.alignment,
            ..Default::default()
        },
    );
    edit(&mut rich);
    let (Some(run), Some(paragraph)) = (rich.runs.first(), rich.paragraphs.first()) else {
        return;
    };
    let run = run.attributes.clone();
    let alignment = paragraph.attributes.alignment;
    if run.font.as_deref() != Some(graphic.font.effective_font()) {
        graphic.font.font = run.font.clone();
    }
    if run.size != Some(graphic.font.effective_size()) {
        graphic.font.size = run.size;
    }
    if let Some(color) = run.color {
        let [red, green, blue, alpha] = color.to_srgb().map(f64::from);
        let mut model = Color::srgb(red, green, blue);
        model.alpha = alpha;
        let same = graphic.font.color.as_ref().map(Color::hex) == Some(model.hex())
            || (graphic.font.color.is_none() && model.hex() == Color::black().hex());
        if !same {
            graphic.font.color = Some(model);
        }
    }
    if let Some(shape) = shape_mut(graphic) {
        shape.text.alignment = match alignment {
            ParagraphAlignment::Left => Alignment::Left,
            ParagraphAlignment::Right => Alignment::Right,
            ParagraphAlignment::Justified => Alignment::Justified,
            ParagraphAlignment::Center | ParagraphAlignment::Natural => Alignment::Center,
        };
    }
}

/// What a property comes to over a scope: one value throughout it, or more
/// than one, which a person is shown as "Mixed".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    One(String),
    Mixed,
}

impl Reading {
    /// What two readings come to together.
    pub fn and(self, other: Reading) -> Reading {
        match (self, other) {
            (Reading::One(a), Reading::One(b)) if a == b => Reading::One(a),
            _ => Reading::Mixed,
        }
    }

    /// The value, where there is one.
    pub fn one(&self) -> Option<&str> {
        match self {
            Reading::One(value) => Some(value),
            Reading::Mixed => None,
        }
    }
}

/// The properties that words have, each character or paragraph its own:
/// a shape's are a default its words may override, a range at a time.
pub const OF_WORDS: [&str; 4] = ["font", "font.size", "text.color", "text.align"];

/// Reads a property of words over a stretch of a text that belongs, or is
/// to belong, to a graphic: one value if every character (or for
/// `text.align` every paragraph) touched has it, Mixed if not. What a run
/// does not state it has from the graphic, as it is drawn. An empty
/// stretch reads the character typed there. `None` for a property that is
/// not of words.
pub fn read_words(
    name: &str,
    rich: &AttributedText,
    range: std::ops::Range<usize>,
    graphic: &Graphic,
) -> Option<Reading> {
    let shape = shape(graphic)?;
    let character = |attributes: &diagrand_text::attributed::CharacterAttributes| match name {
        "font" => Some(
            attributes
                .font
                .clone()
                .unwrap_or_else(|| graphic.font.effective_font().to_owned()),
        ),
        "font.size" => Some(number(
            attributes
                .size
                .unwrap_or_else(|| graphic.font.effective_size()),
        )),
        "text.color" => Some(hex(attributes
            .color
            .map_or([0.0, 0.0, 0.0, 1.0], |color| color.to_srgb().map(f64::from)))),
        _ => None,
    };
    let values: Vec<String> = match name {
        "font" | "font.size" | "text.color" if range.is_empty() => {
            vec![character(&rich.style_at(range.start))?]
        }
        "font" | "font.size" | "text.color" => rich
            .runs
            .iter()
            .filter(|run| run.range.start < range.end && range.start < run.range.end)
            .filter_map(|run| character(&run.attributes))
            .collect(),
        "text.align" => {
            let said = |alignment| match alignment {
                ParagraphAlignment::Left => "left",
                ParagraphAlignment::Right => "right",
                ParagraphAlignment::Justified => "justify",
                ParagraphAlignment::Center => "center",
                // Stating nothing, set as the shape says or at the left.
                ParagraphAlignment::Natural => match shape.text.alignment {
                    Alignment::Right => "right",
                    Alignment::Justified => "justify",
                    _ => "left",
                },
            };
            rich.paragraphs
                .iter()
                .filter(|paragraph| {
                    if range.is_empty() {
                        rich.paragraph_at(range.start).map(|at| &at.range) == Some(&paragraph.range)
                    } else {
                        range.start < paragraph.range.end && paragraph.range.start < range.end
                    }
                })
                .map(|paragraph| said(paragraph.attributes.alignment).to_owned())
                .collect()
        }
        _ => return None,
    };
    values.into_iter().map(Reading::One).reduce(Reading::and)
}

/// Reads a property over the whole of a graphic: for one of words, over all
/// its words, so that a text of several fonts reads Mixed; for any other,
/// its value. `None` where the property does not apply.
pub fn read_over(name: &str, graphic: &Graphic) -> Option<Reading> {
    if OF_WORDS.contains(&name)
        && let Some(rtf) = shape(graphic).and_then(|shape| shape.text.rtf.as_deref())
    {
        let read = read_shared(rtf);
        let rich = &read.attributed;
        if !rich.text.is_empty() {
            return read_words(name, rich, 0..rich.text.len(), graphic);
        }
    }
    find(name)?.read(graphic).map(Reading::One)
}

/// Gives a shape a text with all its styles, and fits a box of words that
/// stand alone to it. A text that the one-style form can hold whole (one
/// font, size and color, one alignment, nothing else) is written in that
/// form, as OmniGraffle has long been given; any other with every style.
/// Returns whether the box changed.
pub(crate) fn rewrite(graphic: &mut Graphic, rich: &AttributedText) -> bool {
    if shape(graphic).is_none() {
        return false;
    }
    // Where every character agrees on a font or a size, the shape has it
    // as its own too, as OmniGraffle keeps it: its words all made red, a
    // shape's text is red.
    let all =
        |value: &dyn Fn(&diagrand_text::attributed::CharacterAttributes) -> Option<String>| {
            let mut values = rich.runs.iter().map(|run| value(&run.attributes));
            let first = values.next().flatten()?;
            values
                .all(|other| other.as_deref() == Some(first.as_str()))
                .then_some(first)
        };
    if let Some(font) = all(&|attributes| attributes.font.clone()) {
        graphic.font.font = Some(font);
    }
    if let Some(size) = all(&|attributes| attributes.size.map(|size| size.to_string()))
        .and_then(|size| size.parse().ok())
    {
        graphic.font.size = Some(size);
    }
    if let Some(color) = all(&|attributes| {
        attributes
            .color
            .map(|color| hex(color.to_srgb().map(f64::from)))
    }) && graphic.font.color.as_ref().map(Color::hex) != Some(color.clone())
    {
        let rgba = rich.runs[0]
            .attributes
            .color
            .map_or([0.0, 0.0, 0.0, 1.0], |color| color.to_srgb().map(f64::from));
        let mut model = Color::srgb(rgba[0], rgba[1], rgba[2]);
        model.alpha = rgba[3];
        graphic.font.color = Some(model);
    }
    let Some(shape) = shape_mut(graphic) else {
        return false;
    };
    let (was, was_style) = text_of(shape);
    shape.text.rtf = if rich.text.is_empty() {
        None
    } else if let Some(style) = plain_style(rich, &was_style) {
        Some(write_plain(&rich.text, &style))
    } else {
        Some(write_attributed(rich))
    };
    // So with the alignment: the shape's is its paragraphs', where they all
    // agree, and is left as it was where they do not.
    let first = rich
        .paragraphs
        .first()
        .map(|paragraph| paragraph.attributes.alignment);
    let agree = rich
        .paragraphs
        .iter()
        .all(|paragraph| Some(paragraph.attributes.alignment) == first);
    if let Some(alignment) = first.filter(|_| agree) {
        shape.text.alignment = match alignment {
            ParagraphAlignment::Left => Alignment::Left,
            ParagraphAlignment::Right => Alignment::Right,
            ParagraphAlignment::Justified => Alignment::Justified,
            ParagraphAlignment::Center => Alignment::Center,
            ParagraphAlignment::Natural => shape.text.alignment,
        };
    }
    let style = text_of(shape).1;
    let measures_differently =
        (&was, was_style.size, &was_style.font) != (&rich.text, style.size, &style.font);
    fit_words(shape, &rich.text, style.size, measures_differently)
}

/// The one style a text has, if the one-style form can hold it whole: one
/// run with a font, a size and a color and nothing more, and paragraphs all
/// aligned alike and set no other way. What a run does not state is taken
/// from `fallback`, as it always was.
fn plain_style(rich: &AttributedText, fallback: &PlainStyle) -> Option<PlainStyle> {
    use diagrand_text::attributed::{CharacterAttributes, ParagraphAttributes};
    let [run] = rich.runs.as_slice() else {
        return None;
    };
    let character = &run.attributes;
    let only = CharacterAttributes {
        font: character.font.clone(),
        size: character.size,
        color: character.color,
        ..Default::default()
    };
    let first = rich.paragraphs.first()?.attributes;
    let alike = rich
        .paragraphs
        .iter()
        .all(|paragraph| paragraph.attributes == first);
    let plain = ParagraphAttributes {
        alignment: first.alignment,
        ..Default::default()
    };
    if *character != only
        || !alike
        || first != plain
        || first.alignment == ParagraphAlignment::Natural
    {
        return None;
    }
    Some(PlainStyle {
        font: character
            .font
            .clone()
            .unwrap_or_else(|| fallback.font.clone()),
        size: character.size.unwrap_or(fallback.size),
        color: character
            .color
            .map_or(fallback.color, |color| color.to_srgb().map(f64::from)),
        alignment: first.alignment,
    })
}

/// Gives a shape on a canvas a text with all its styles, as one change:
/// the words a window's editor hands back, say. What follows is settled.
pub(crate) fn set_rich(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    rich: &AttributedText,
) -> Result<(Vec<Effect>, Vec<Effect>), CommandError> {
    let graphic = arrange::editable(canvas, index, id)?;
    let Some(shape) = shape(graphic) else {
        return Err(CommandError::DoesNotApply {
            canvas: index,
            graphic: id,
            property: "text",
            applies: "shapes",
        });
    };
    let before = (shape.text.rtf.clone(), text_of(shape).0);
    let mut reshaped = false;
    canvas.modify(id, |graphic| reshaped = rewrite(graphic, rich));
    let Some(shape) = canvas.find(id).and_then(Graphic::as_shape) else {
        return Ok((Vec::new(), Vec::new()));
    };
    if shape.text.rtf == before.0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let label = shape.label_of.is_some();
    let after = text_of(shape).0;
    // Words that are the same words differ in how they are set: that is
    // said by how many styles they have.
    let done = if after == before.1 {
        let styles = |rtf: Option<&str>| {
            let rich = rtf
                .map(|rtf| read_attributed(rtf).attributed)
                .unwrap_or_default();
            let mut kinds: Vec<&diagrand_text::attributed::CharacterAttributes> = Vec::new();
            for run in &rich.runs {
                if !kinds.contains(&&run.attributes) {
                    kinds.push(&run.attributes);
                }
            }
            kinds.len().to_string()
        };
        vec![Effect {
            graphic: id,
            property: "text styles",
            before: styles(before.0.as_deref()),
            after: styles(shape.text.rtf.as_deref()),
        }]
    } else {
        vec![Effect {
            graphic: id,
            property: "text",
            before: before.1,
            after,
        }]
    };
    let followed = if label {
        arrange::place_label(canvas, id).into_iter().collect()
    } else if reshaped {
        arrange::settle(canvas, &BTreeSet::from([id]))
    } else {
        Vec::new()
    };
    Ok((done, followed))
}

/// A color of the text in sRGB, from red, green, blue and alpha.
fn srgb([red, green, blue, alpha]: [f64; 4]) -> diagrand_text::attributed::Color {
    diagrand_text::attributed::Color {
        red,
        green,
        blue,
        alpha,
        space: diagrand_text::attributed::ColorSpace::Srgb,
    }
}

/// Joins runs that an edit has left alike, as a text of several styles
/// promises they are not.
fn merge_runs(rich: &mut AttributedText) {
    let mut merged: Vec<diagrand_text::attributed::Run> = Vec::new();
    for run in rich.runs.drain(..) {
        match merged.last_mut() {
            Some(last) if last.attributes == run.attributes => last.range.end = run.range.end,
            _ => merged.push(run),
        }
    }
    rich.runs = merged;
}

/// Words that stand alone are in a box as big as they are and no bigger:
/// when the words change, or their size, the box follows, from its top
/// left corner. Left as it was, larger words would run out of it on both
/// sides, since they are set in its middle. (A label is left alone: it is
/// placed by its line, and fitted by whoever draws it.) Returns whether the
/// box changed, so that what is attached to it is aimed again.
fn fit_words(shape: &mut Shape, text: &str, size: f64, measures_differently: bool) -> bool {
    let follows = shape.text_fit == diagrand_model::TextFit::ResizeBoth
        && !shape.wraps
        && shape.label_of.is_none();
    if follows && measures_differently && !text.is_empty() {
        // An equation's box is the size of what is drawn, not of its
        // LaTeX, which may be several times as long.
        let (width, height) = shape
            .equation
            .then(|| crate::create::equation_size(text, size))
            .flatten()
            .unwrap_or_else(|| crate::create::text_size(text, size));
        if (width, height) != (shape.bounds.width, shape.bounds.height) {
            shape.bounds.width = width;
            shape.bounds.height = height;
            return true;
        }
    }
    false
}

/// Rewrites the text of a shape in one style, after `edit` has changed the
/// text or the style.
fn retext(graphic: &mut Graphic, edit: impl FnOnce(&mut String, &mut PlainStyle)) -> bool {
    // A shape with no words gives the words it is given its own style: a
    // brand's white bold, a tool's red (found on 3 December 2026, when
    // words set on a Dark shape came out black).
    let own = shape(graphic).map(|shape| words_style(graphic, shape));
    let Some(shape) = shape_mut(graphic) else {
        return false;
    };
    retext_shape(shape, own, edit)
}

fn retext_shape(
    shape: &mut Shape,
    own: Option<PlainStyle>,
    edit: impl FnOnce(&mut String, &mut PlainStyle),
) -> bool {
    let (mut text, mut style) = text_of(shape);
    if text.is_empty()
        && let Some(own) = own
    {
        style = own;
    }
    let was = (text.clone(), style.size, style.font.clone());
    edit(&mut text, &mut style);
    let measures_differently = was != (text.clone(), style.size, style.font.clone());
    shape.text.alignment = match style.alignment {
        ParagraphAlignment::Left => Alignment::Left,
        ParagraphAlignment::Right => Alignment::Right,
        ParagraphAlignment::Justified => Alignment::Justified,
        ParagraphAlignment::Center | ParagraphAlignment::Natural => Alignment::Center,
    };
    shape.text.rtf = if text.is_empty() {
        None
    } else {
        Some(write_plain(&text, &style))
    };
    fit_words(shape, &text, style.size, measures_differently)
}

fn hex(rgba: [f64; 4]) -> String {
    let mut color = Color::srgb(rgba[0], rgba[1], rgba[2]);
    color.alpha = rgba[3];
    color.hex()
}

const FILLS: &[&str] = &["none", "solid", "linear", "radial"];
const LABEL_TURNS: &[&str] = &[
    "horizontal",
    "vertical",
    "along",
    "across",
    "angle",
    "angle-to-line",
];
const STROKES: &[&str] = &["none", "single", "double", "inner", "outer"];
const CAPS: &[&str] = &["butt", "round", "square"];
const JOINS: &[&str] = &["miter", "round", "bevel"];
const ROUTINGS: &[&str] = &["straight", "curved", "orthogonal"];
const ALIGNMENTS: &[&str] = &["left", "center", "right", "justify"];
const PLACEMENTS: &[&str] = &["top", "middle", "bottom"];
const IMAGE_SIZINGS: &[&str] = &["stretched", "tiled", "natural"];
/// What a shadow falls behind: OmniGraffle's "behind layer" and "behind object".
const SHADOW_BEHIND: &[&str] = &["layer", "object"];
const TEXT_FITS: &[&str] = &["overflow", "clip", "grow", "fit", "follow"];

const ANY: Kind = Kind::Number {
    least: -1_000_000.0,
    most: 1_000_000.0,
};
const SIZE: Kind = Kind::Number {
    least: 0.01,
    most: 1_000_000.0,
};
const WIDTH: Kind = Kind::Number {
    least: 0.0,
    most: 1000.0,
};

/// A property read and set through the graphic alone.
const fn field(
    name: &'static str,
    kind: Kind,
    applies: &'static str,
    help: &'static str,
    get: fn(&Graphic) -> Option<String>,
    set: fn(&mut Graphic, &Value) -> bool,
) -> Property {
    Property {
        name,
        kind,
        applies,
        help,
        reach: Reach::Leaves,
        access: Access::Field { get, set },
    }
}

const fn bounds(name: &'static str, kind: Kind, side: Side, help: &'static str) -> Property {
    Property {
        name,
        kind,
        applies: "shapes, groups and tables; x and y also lines",
        help,
        reach: Reach::Whole,
        access: Access::Bounds(side),
    }
}

/// Every property, in the order `properties` lists them.
pub static PROPERTIES: &[Property] = &[
    Property {
        name: "name",
        kind: Kind::Text,
        applies: "any object",
        help: "The name it is referred to by, as @name. Empty takes the name away.",
        reach: Reach::Whole,
        access: Access::Field {
            get: |graphic| Some(graphic.name.clone().unwrap_or_default()),
            set: |graphic, value| {
                let name = as_text(value);
                graphic.name = (!name.is_empty()).then(|| name.to_owned());
                false
            },
        },
    },
    // OmniGraffle's note, in its Object Data: words kept with the object
    // and drawn nowhere. It is RTF; here it is plain words, and words the
    // same as it has leave it as it was, styles and all.
    Property {
        name: "note",
        kind: Kind::Text,
        applies: "any object",
        help: "A note kept with it, drawn nowhere: plain words, of several lines if need be. Empty takes it away.",
        reach: Reach::Whole,
        access: Access::Field {
            get: |graphic| {
                Some(
                    graphic
                        .notes
                        .as_deref()
                        .map(diagrand_text::rtf::plain_text)
                        .unwrap_or_default(),
                )
            },
            set: |graphic, value| {
                let words = as_text(value).trim_end();
                let now = graphic
                    .notes
                    .as_deref()
                    .map(diagrand_text::rtf::plain_text)
                    .unwrap_or_default();
                if now.trim_end() != words {
                    graphic.notes = (!words.is_empty()).then(|| {
                        diagrand_text::rtf_write::write_attributed(&AttributedText::plain(words))
                    });
                }
                false
            },
        },
    },
    Property {
        name: "locked",
        kind: Kind::Flag,
        applies: "any object",
        help: "Whether it is protected from change.",
        reach: Reach::Whole,
        access: Access::Field {
            get: |graphic| Some(flag(graphic.locked)),
            set: |graphic, value| {
                graphic.locked = as_flag(value);
                false
            },
        },
    },
    bounds("x", ANY, Side::X, "The left edge, in points."),
    bounds(
        "y",
        ANY,
        Side::Y,
        "The top edge, in points. Y grows downward.",
    ),
    bounds(
        "width",
        SIZE,
        Side::Width,
        "The width, in points; the left edge stays.",
    ),
    bounds(
        "height",
        SIZE,
        Side::Height,
        "The height, in points; the top edge stays.",
    ),
    field(
        "rotation",
        Kind::Number {
            least: -360.0,
            most: 360.0,
        },
        "shapes",
        "Degrees clockwise about the middle.",
        |graphic| shape(graphic).map(|_| number(graphic.rotation)),
        |graphic, value| {
            graphic.rotation = as_number(value);
            true
        },
    ),
    // A shape's picture: how it is fitted, how large, and how much of what
    // is behind it shows through (OmniGraffle's Image inspector; 4
    // December 2026). Only a shape with a picture has them: the picture
    // itself is given by `Command::SetImage` (`diagrand image`).
    field(
        "image.sizing",
        Kind::Choice(IMAGE_SIZINGS),
        "shapes with a picture",
        "How its picture fills it: stretched to its shape, tiled, or at its natural size in its middle.",
        |graphic| {
            let shape = shape(graphic).filter(|shape| shape.image.is_some())?;
            Some(
                match shape.image_sizing {
                    ImageSizing::Stretched => "stretched",
                    ImageSizing::Tiled => "tiled",
                    ImageSizing::Manual => "natural",
                }
                .to_owned(),
            )
        },
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic).filter(|shape| shape.image.is_some()) {
                shape.image_sizing = match as_text(value) {
                    "tiled" => ImageSizing::Tiled,
                    "natural" => ImageSizing::Manual,
                    _ => ImageSizing::Stretched,
                };
            }
            false
        },
    ),
    field(
        "image.scale",
        Kind::Number {
            least: 0.01,
            most: 100.0,
        },
        "shapes with a picture",
        "How much larger than its own size its picture is drawn, tiled or at its natural size: 1 is its own size.",
        |graphic| {
            let shape = shape(graphic).filter(|shape| shape.image.is_some())?;
            Some(number(shape.image_scale.map_or(1.0, |(across, _)| across)))
        },
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic).filter(|shape| shape.image.is_some()) {
                let scale = as_number(value);
                shape.image_scale = Some((scale, scale));
            }
            false
        },
    ),
    // Where a picture at its natural size, or the one of a tiling that
    // the others are laid from, is in its shape: 0 in the middle, 1 just
    // out of it to the right or upward, -1 to the left or downward, as
    // OmniGraffle writes it (`Offset`).
    field(
        "image.offset.x",
        Kind::Number {
            least: -1.0,
            most: 1.0,
        },
        "shapes with a picture",
        "Where its picture is across the shape, natural or tiled: 0 in the middle, 1 just out of it to the right, -1 to the left.",
        |graphic| {
            let shape = shape(graphic).filter(|shape| shape.image.is_some())?;
            Some(number(shape.image_offset.map_or(0.0, |offset| offset.x)))
        },
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic).filter(|shape| shape.image.is_some()) {
                let y = shape.image_offset.map_or(0.0, |offset| offset.y);
                shape.image_offset = Some(Point::new(as_number(value), y));
            }
            false
        },
    ),
    field(
        "image.offset.y",
        Kind::Number {
            least: -1.0,
            most: 1.0,
        },
        "shapes with a picture",
        "Where its picture is up and down the shape, natural or tiled: 0 in the middle, 1 just out of it upward, -1 downward.",
        |graphic| {
            let shape = shape(graphic).filter(|shape| shape.image.is_some())?;
            Some(number(shape.image_offset.map_or(0.0, |offset| offset.y)))
        },
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic).filter(|shape| shape.image.is_some()) {
                let x = shape.image_offset.map_or(0.0, |offset| offset.x);
                shape.image_offset = Some(Point::new(x, as_number(value)));
            }
            false
        },
    ),
    field(
        "image.opacity",
        Kind::Number {
            least: 0.0,
            most: 1.0,
        },
        "shapes with a picture",
        "How much of what is behind its picture it hides: 1 hides it all, 0 shows the picture not at all.",
        |graphic| {
            let shape = shape(graphic).filter(|shape| shape.image.is_some())?;
            Some(number(shape.image_opacity))
        },
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic).filter(|shape| shape.image.is_some()) {
                shape.image_opacity = as_number(value);
            }
            false
        },
    ),
    // Turned over, as OmniGraffle's Geometry inspector turns a shape: its
    // outline mirrored about its middle, its words not (4 December 2026).
    field(
        "flip.horizontal",
        Kind::Flag,
        "shapes",
        "Whether it is turned over left to right, its outline mirrored about its middle. Its words read as before.",
        |graphic| shape(graphic).map(|_| flag(graphic.flipped_horizontally)),
        |graphic, value| {
            graphic.flipped_horizontally = as_flag(value);
            true
        },
    ),
    field(
        "flip.vertical",
        Kind::Flag,
        "shapes",
        "Whether it is turned over top to bottom, its outline mirrored about its middle. Its words read as before.",
        |graphic| shape(graphic).map(|_| flag(graphic.flipped_vertically)),
        |graphic, value| {
            graphic.flipped_vertically = as_flag(value);
            true
        },
    ),
    field(
        "shape",
        Kind::ShapeName,
        "shapes",
        "The outline: Rectangle, Circle, Diamond and the rest (diagrand shapes lists them).",
        |graphic| shape(graphic).map(|shape| shape.shape.clone()),
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic) {
                shape.shape = as_text(value).to_owned();
            }
            true
        },
    ),
    field(
        "fill",
        Kind::Choice(FILLS),
        "shapes",
        "How the inside is painted.",
        |graphic| {
            shape(graphic).map(|_| {
                let fill = &graphic.style.fill;
                if fill.draws {
                    fill.kind.name().to_owned()
                } else {
                    "none".to_owned()
                }
            })
        },
        |graphic, value| {
            let fill = &mut graphic.style.fill;
            match as_text(value) {
                "none" => fill.draws = false,
                kind => {
                    fill.draws = true;
                    fill.kind = match kind {
                        "linear" => FillKind::Linear,
                        "radial" => FillKind::Radial,
                        _ => FillKind::Solid,
                    };
                }
            }
            false
        },
    ),
    field(
        "fill.color",
        Kind::Color,
        "shapes",
        "The color of the fill; of a gradient, where it starts.",
        |graphic| shape(graphic).map(|_| graphic.style.fill.effective_color().hex()),
        |graphic, value| {
            graphic.style.fill.color = Some(color(value));
            false
        },
    ),
    field(
        "fill.color2",
        Kind::Color,
        "shapes",
        "Where a gradient ends.",
        |graphic| {
            shape(graphic).map(|_| {
                let end = graphic.style.fill.gradient_color.clone();
                end.unwrap_or_else(Color::black).hex()
            })
        },
        |graphic, value| {
            graphic.style.fill.gradient_color = Some(color(value));
            false
        },
    ),
    field(
        "fill.angle",
        Kind::Number {
            least: -360.0,
            most: 360.0,
        },
        "shapes",
        "The direction of a linear gradient, in degrees: 0 runs to the right, 90 downward.",
        |graphic| shape(graphic).map(|_| number(graphic.style.fill.gradient_angle)),
        |graphic, value| {
            graphic.style.fill.gradient_angle = as_number(value);
            false
        },
    ),
    field(
        "stroke",
        Kind::Choice(STROKES),
        "shapes and lines",
        "Whether the outline is drawn, and how: single is on the outline; double is two lines \
         with a gap between them, a half of the width, seen as two from a width of 3 or so.",
        |graphic| {
            drawn(graphic).then(|| {
                let stroke = &graphic.style.stroke;
                let name = if !stroke.draws {
                    "none"
                } else if stroke.gap_ratio.is_some() {
                    "double"
                } else if stroke.inner {
                    "inner"
                } else if stroke.outer {
                    "outer"
                } else {
                    "single"
                };
                name.to_owned()
            })
        },
        |graphic, value| {
            let stroke = &mut graphic.style.stroke;
            let choice = as_text(value);
            stroke.draws = choice != "none";
            if stroke.draws {
                stroke.inner = choice == "inner";
                stroke.outer = choice == "outer";
                // A double stroke is marked by the share of its width that
                // is the gap, a half in every document OmniGraffle wrote
                // (`GapRatio`; 4 December 2026).
                stroke.gap_ratio = (choice == "double").then(|| stroke.gap_ratio.unwrap_or(0.5));
            }
            // A line stops at the outer edge of the stroke of what it joins.
            true
        },
    ),
    field(
        "stroke.color",
        Kind::Color,
        "shapes and lines",
        "The color of the outline, or of the line.",
        |graphic| drawn(graphic).then(|| graphic.style.stroke.effective_color().hex()),
        |graphic, value| {
            graphic.style.stroke.color = Some(color(value));
            false
        },
    ),
    field(
        "stroke.width",
        WIDTH,
        "shapes and lines",
        "The thickness of the outline or line, in points.",
        |graphic| drawn(graphic).then(|| number(graphic.style.stroke.width)),
        |graphic, value| {
            graphic.style.stroke.width = as_number(value);
            true
        },
    ),
    field(
        "stroke.dash",
        Kind::Number {
            least: 0.0,
            most: 24.0,
        },
        "shapes and lines",
        "The dash pattern, by number: 0 is solid, 1 to 24 are dashes and dots.",
        |graphic| drawn(graphic).then(|| graphic.style.stroke.pattern.to_string()),
        |graphic, value| {
            graphic.style.stroke.pattern = as_number(value).round() as i64;
            false
        },
    ),
    field(
        "stroke.corner",
        WIDTH,
        "shapes and lines",
        "How far the corners are rounded, in points.",
        |graphic| drawn(graphic).then(|| number(graphic.style.stroke.corner_radius)),
        |graphic, value| {
            graphic.style.stroke.corner_radius = as_number(value);
            true
        },
    ),
    field(
        "stroke.cap",
        Kind::Choice(CAPS),
        "shapes and lines",
        "How the ends of a line or of its dashes are finished.",
        |graphic| {
            drawn(graphic).then(|| {
                match graphic.style.stroke.cap {
                    Cap::Butt => "butt",
                    Cap::Round => "round",
                    Cap::Square => "square",
                    Cap::Other(_) => "other",
                }
                .to_owned()
            })
        },
        |graphic, value| {
            graphic.style.stroke.cap = match as_text(value) {
                "butt" => Cap::Butt,
                "square" => Cap::Square,
                _ => Cap::Round,
            };
            false
        },
    ),
    field(
        "stroke.join",
        Kind::Choice(JOINS),
        "shapes and lines",
        "How corners are finished.",
        |graphic| {
            drawn(graphic).then(|| {
                match graphic.style.stroke.join {
                    Join::Miter => "miter",
                    Join::Round => "round",
                    Join::Bevel => "bevel",
                    Join::Other(_) => "other",
                }
                .to_owned()
            })
        },
        |graphic, value| {
            graphic.style.stroke.join = match as_text(value) {
                "miter" => Join::Miter,
                "bevel" => Join::Bevel,
                _ => Join::Round,
            };
            false
        },
    ),
    field(
        "line.type",
        Kind::Choice(ROUTINGS),
        "lines",
        "How a line gets from end to end.",
        |graphic| is_line(graphic).then(|| graphic.style.stroke.routing.name().to_owned()),
        |graphic, value| {
            graphic.style.stroke.routing = match as_text(value) {
                "curved" => Routing::Curved,
                "orthogonal" => Routing::Orthogonal,
                _ => Routing::Straight,
            };
            if let GraphicKind::Line(line) = &mut graphic.kind {
                line.forget_route();
            }
            true
        },
    ),
    // What may be attached to what: OmniGraffle's Connections inspector
    // (the owner's request, 4 December 2026). Turned off, they refuse what
    // would be attached from then on; what is attached already stays.
    field(
        "connections",
        Kind::Flag,
        "shapes, lines, groups and tables",
        "Whether lines may be attached to it. What is attached already stays.",
        |graphic| {
            matches!(
                graphic.kind,
                GraphicKind::Shape(_)
                    | GraphicKind::Line(_)
                    | GraphicKind::Group(_)
                    | GraphicKind::Table(_)
            )
            .then(|| flag(graphic.allows_connections))
        },
        |graphic, value| {
            graphic.allows_connections = as_flag(value);
            false
        },
    ),
    field(
        "line.connects",
        Kind::Flag,
        "lines",
        "Whether a line's own ends may be attached to objects. Ends attached already stay.",
        |graphic| graphic.as_line().map(|line| flag(line.ends_connect)),
        |graphic, value| {
            if let GraphicKind::Line(line) = &mut graphic.kind {
                line.ends_connect = as_flag(value);
            }
            false
        },
    ),
    field(
        "line.labels",
        Kind::Flag,
        "lines",
        "Whether a shape dropped on a line becomes its label.",
        |graphic| graphic.as_line().map(|line| flag(line.takes_labels)),
        |graphic, value| {
            if let GraphicKind::Line(line) = &mut graphic.kind {
                line.takes_labels = as_flag(value);
            }
            false
        },
    ),
    field(
        "head",
        Kind::ArrowName,
        "lines",
        "The arrowhead at the end of a line, or none (diagrand arrows lists them).",
        |graphic| is_line(graphic).then(|| arrow_name(graphic.style.stroke.head_arrow.as_deref())),
        |graphic, value| {
            graphic.style.stroke.head_arrow = arrow_value(as_text(value));
            false
        },
    ),
    field(
        "tail",
        Kind::ArrowName,
        "lines",
        "The arrowhead at the start of a line, or none.",
        |graphic| is_line(graphic).then(|| arrow_name(graphic.style.stroke.tail_arrow.as_deref())),
        |graphic, value| {
            graphic.style.stroke.tail_arrow = arrow_value(as_text(value));
            false
        },
    ),
    // How large each arrowhead is drawn, as OmniGraffle's Line inspector
    // sizes it under its pop-up (4 December 2026). The line is cut back by
    // as much more, so what follows it is settled.
    field(
        "head.scale",
        Kind::Number {
            least: 0.1,
            most: 10.0,
        },
        "lines",
        "How much larger than its usual size the arrowhead at the end of a line is drawn: 1 is its usual size.",
        |graphic| is_line(graphic).then(|| number(graphic.style.stroke.head_scale)),
        |graphic, value| {
            graphic.style.stroke.head_scale = as_number(value);
            if let GraphicKind::Line(line) = &mut graphic.kind {
                line.forget_route();
            }
            true
        },
    ),
    field(
        "tail.scale",
        Kind::Number {
            least: 0.1,
            most: 10.0,
        },
        "lines",
        "How much larger than its usual size the arrowhead at the start of a line is drawn: 1 is its usual size.",
        |graphic| is_line(graphic).then(|| number(graphic.style.stroke.tail_scale)),
        |graphic, value| {
            graphic.style.stroke.tail_scale = as_number(value);
            if let GraphicKind::Line(line) = &mut graphic.kind {
                line.forget_route();
            }
            true
        },
    ),
    field(
        "shadow",
        Kind::Flag,
        "shapes and lines",
        "Whether it casts a shadow.",
        |graphic| drawn(graphic).then(|| flag(graphic.style.shadow.draws)),
        |graphic, value| {
            graphic.style.shadow.draws = as_flag(value);
            false
        },
    ),
    // OmniGraffle's shadow behind the object, falling on what is just
    // under it, or behind the layer, under everything on its layer
    // (`Beneath`).
    field(
        "shadow.behind",
        Kind::Choice(SHADOW_BEHIND),
        "shapes and lines",
        "What its shadow falls behind: the whole layer it is on, so that it darkens nothing on that layer, or only the object itself.",
        |graphic| {
            drawn(graphic).then(|| {
                if graphic.style.shadow.beneath {
                    "object"
                } else {
                    "layer"
                }
                .to_owned()
            })
        },
        |graphic, value| {
            graphic.style.shadow.beneath = as_text(value) == "object";
            false
        },
    ),
    field(
        "shadow.color",
        Kind::Color,
        "shapes and lines",
        "The color of the shadow.",
        |graphic| drawn(graphic).then(|| graphic.style.shadow.effective_color().hex()),
        |graphic, value| {
            graphic.style.shadow.color = Some(color(value));
            false
        },
    ),
    field(
        "shadow.blur",
        WIDTH,
        "shapes and lines",
        "How soft the shadow's edge is, in points.",
        |graphic| drawn(graphic).then(|| number(graphic.style.shadow.blur)),
        |graphic, value| {
            graphic.style.shadow.blur = as_number(value);
            false
        },
    ),
    field(
        "shadow.x",
        ANY,
        "shapes and lines",
        "How far to the right the shadow falls, in points.",
        |graphic| drawn(graphic).then(|| number(graphic.style.shadow.offset.x)),
        |graphic, value| {
            graphic.style.shadow.offset.x = as_number(value);
            false
        },
    ),
    field(
        "shadow.y",
        ANY,
        "shapes and lines",
        "How far down the shadow falls, in points.",
        |graphic| drawn(graphic).then(|| number(graphic.style.shadow.offset.y)),
        |graphic, value| {
            graphic.style.shadow.offset.y = as_number(value);
            false
        },
    ),
    field(
        "text",
        Kind::Text,
        "shapes",
        "The text in the shape. All of it takes the style of its first character. \
         Empty takes the text away.",
        |graphic| shape(graphic).map(|shape| text_of(shape).0),
        |graphic, value| {
            let new = as_text(value).to_owned();
            retext(graphic, |text, _| *text = new)
        },
    ),
    field(
        "font",
        Kind::Text,
        "shapes",
        "The font of the text, by its PostScript name, such as Helvetica-Bold. \
         All the text takes it; words that were bold or italic stay so.",
        |graphic| shape(graphic).map(|shape| words_style(graphic, shape).font),
        |graphic, value| {
            let font = as_text(value).to_owned();
            restyle(graphic, |rich| {
                for run in &mut rich.runs {
                    // Words in a bold or italic face stay bold or italic
                    // in the new one (the owner's rule, 4 December 2026,
                    // for a brand's style), held now as the run's own.
                    if let Some(was) = &run.attributes.font {
                        run.attributes.bold |= was.contains("Bold");
                        run.attributes.italic |= was.contains("Italic") || was.contains("Oblique");
                    }
                    run.attributes.font = Some(font.clone());
                }
            })
        },
    ),
    field(
        "font.size",
        Kind::Number {
            least: 1.0,
            most: 2000.0,
        },
        "shapes",
        "The size of the text, in points. All the text takes it.",
        |graphic| shape(graphic).map(|shape| number(words_style(graphic, shape).size)),
        |graphic, value| {
            let size = as_number(value);
            restyle(graphic, |rich| {
                for run in &mut rich.runs {
                    run.attributes.size = Some(size);
                }
            })
        },
    ),
    field(
        "text.color",
        Kind::Color,
        "shapes",
        "The color of the text. All the text takes it.",
        |graphic| shape(graphic).map(|shape| hex(words_style(graphic, shape).color)),
        |graphic, value| {
            let Value::Color(rgba) = value else {
                return false;
            };
            let rgba = *rgba;
            restyle(graphic, |rich| {
                for run in &mut rich.runs {
                    run.attributes.color = Some(srgb(rgba));
                }
            })
        },
    ),
    field(
        "text.align",
        Kind::Choice(ALIGNMENTS),
        "shapes",
        "Where lines of text sit between the left and right. All the text takes it.",
        |graphic| {
            shape(graphic).map(|shape| {
                match words_style(graphic, shape).alignment {
                    ParagraphAlignment::Left => "left",
                    ParagraphAlignment::Right => "right",
                    ParagraphAlignment::Justified => "justify",
                    ParagraphAlignment::Center | ParagraphAlignment::Natural => "center",
                }
                .to_owned()
            })
        },
        |graphic, value| {
            let alignment = match as_text(value) {
                "left" => ParagraphAlignment::Left,
                "right" => ParagraphAlignment::Right,
                "justify" => ParagraphAlignment::Justified,
                _ => ParagraphAlignment::Center,
            };
            restyle(graphic, |rich| {
                for paragraph in &mut rich.paragraphs {
                    paragraph.attributes.alignment = alignment;
                }
            })
        },
    ),
    // The space between letters and between lines, as OmniGraffle's Font
    // inspector sets them (4 December 2026). Read from the first letter
    // and the first paragraph; set on all, every other style kept.
    field(
        "font.kerning",
        Kind::Number {
            least: -50.0,
            most: 500.0,
        },
        "shapes",
        "Space added after each letter, in points: 0 is the font's own spacing, more spreads the \
         letters, less draws them together. All the text takes it.",
        |graphic| {
            let shape = shape(graphic)?;
            let kerning = shape
                .text
                .rtf
                .as_deref()
                .and_then(|rtf| read_shared(rtf).attributed.runs.first()?.attributes.kerning);
            Some(number(kerning.unwrap_or(0.0)))
        },
        |graphic, value| {
            let kerning = as_number(value);
            restyle(graphic, |rich| {
                for run in &mut rich.runs {
                    run.attributes.kerning = Some(kerning);
                }
            })
        },
    ),
    field(
        "text.leading",
        Kind::Number {
            least: 0.0,
            most: 1000.0,
        },
        "shapes",
        "Space added between lines, in points: 0 sets them as close as the font does. All the \
         text takes it.",
        |graphic| {
            let shape = shape(graphic)?;
            let leading = shape.text.rtf.as_deref().and_then(|rtf| {
                Some(
                    read_shared(rtf)
                        .attributed
                        .paragraphs
                        .first()?
                        .attributes
                        .line_spacing,
                )
            });
            Some(number(leading.unwrap_or(0.0)))
        },
        |graphic, value| {
            let leading = as_number(value);
            restyle(graphic, |rich| {
                for paragraph in &mut rich.paragraphs {
                    paragraph.attributes.line_spacing = leading;
                }
            })
        },
    ),
    field(
        "text.placement",
        Kind::Choice(PLACEMENTS),
        "shapes",
        "Where the text sits between the top and bottom of the shape.",
        |graphic| {
            shape(graphic).map(|shape| {
                match shape.text_placement {
                    VerticalPlacement::Top => "top",
                    VerticalPlacement::Middle => "middle",
                    VerticalPlacement::Bottom => "bottom",
                    VerticalPlacement::Other(_) => "other",
                }
                .to_owned()
            })
        },
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic) {
                shape.text_placement = match as_text(value) {
                    "top" => VerticalPlacement::Top,
                    "bottom" => VerticalPlacement::Bottom,
                    _ => VerticalPlacement::Middle,
                };
            }
            false
        },
    ),
    field(
        "text.padding.x",
        WIDTH,
        "shapes",
        "Room kept clear at the left and right of the text, in points.",
        |graphic| shape(graphic).map(|shape| number(shape.text.side_padding)),
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic) {
                shape.text.side_padding = as_number(value);
            }
            false
        },
    ),
    field(
        "text.padding.y",
        WIDTH,
        "shapes",
        "Room kept clear above and below the text, in points.",
        |graphic| shape(graphic).map(|shape| number(shape.text.vertical_padding)),
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic) {
                shape.text.vertical_padding = as_number(value);
            }
            false
        },
    ),
    // What happens when words and their shape disagree about size, as
    // OmniGraffle's Text Position says (4 December 2026).
    field(
        "text.fit",
        Kind::Choice(TEXT_FITS),
        "shapes",
        "What happens when its words need more room than it has: overflow runs past its edge, \
         clip cuts them off, grow makes it taller to hold them, fit makes it as big as they are, \
         and follow sets them in its outline.",
        |graphic| {
            let shape = shape(graphic).filter(|shape| shape.label_of.is_none())?;
            Some(
                match &shape.text_fit {
                    TextFit::Overflow | TextFit::Other { .. } => "overflow",
                    TextFit::Clip => "clip",
                    TextFit::ResizeVertically => "grow",
                    TextFit::ResizeBoth => "fit",
                    TextFit::FillsShape => "follow",
                }
                .to_owned(),
            )
        },
        |graphic, value| {
            let Some(shape) = shape_mut(graphic).filter(|shape| shape.label_of.is_none()) else {
                return false;
            };
            shape.text_fit = match as_text(value) {
                "clip" => TextFit::Clip,
                "grow" => TextFit::ResizeVertically,
                "fit" => TextFit::ResizeBoth,
                "follow" => TextFit::FillsShape,
                _ => TextFit::Overflow,
            };
            // Words that stand alone take their size at once; a shape that
            // grows does so when its words next change.
            let (text, style) = text_of(shape);
            fit_words(shape, &text, style.size, true)
        },
    ),
    field(
        "text.wrap",
        Kind::Flag,
        "shapes",
        "Whether text wraps to the width of the shape.",
        |graphic| shape(graphic).map(|shape| flag(shape.wraps)),
        |graphic, value| {
            if let Some(shape) = shape_mut(graphic) {
                shape.wraps = as_flag(value);
            }
            false
        },
    ),
    field(
        "equation",
        Kind::Flag,
        "shapes",
        "Whether its words are an equation: LaTeX, such as $E = mc^2$, drawn as \
         mathematics. The words stay as they are, and other programs show them.",
        |graphic| shape(graphic).map(|shape| flag(shape.equation)),
        |graphic, value| {
            let Some(shape) = shape_mut(graphic) else {
                return false;
            };
            let equation = as_flag(value);
            if shape.equation == equation {
                return false;
            }
            shape.equation = equation;
            // Words that stand alone take the size of what is now drawn.
            let (text, style) = text_of(shape);
            fit_words(shape, &text, style.size, true)
        },
    ),
    field(
        "label.position",
        Kind::Number {
            least: 0.0,
            most: 1.0,
        },
        "labels of lines",
        "How far along its line a label sits: 0 at the tail, 1 at the head.",
        |graphic| {
            let label = shape(graphic)?.label_of.as_ref()?;
            Some(number(label.position))
        },
        |graphic, value| {
            if let Some(label) = shape_mut(graphic).and_then(|shape| shape.label_of.as_mut()) {
                label.position = as_number(value);
            }
            true
        },
    ),
    field(
        "label.offset",
        ANY,
        "labels of lines",
        "How far to the left of its line's direction a label sits, in points.",
        |graphic| {
            let label = shape(graphic)?.label_of.as_ref()?;
            Some(number(label.offset))
        },
        |graphic, value| {
            if let Some(label) = shape_mut(graphic).and_then(|shape| shape.label_of.as_mut()) {
                label.offset = as_number(value);
            }
            true
        },
    ),
    field(
        "label.turn",
        Kind::Choice(LABEL_TURNS),
        "labels of lines",
        "How a label is turned: horizontal, vertical, along its line, across it, at an angle \
         of its own (label.angle), or at an angle to its line that it keeps as the line turns \
         (angle-to-line, with label.angle).",
        |graphic| {
            let label = shape(graphic)?.label_of.as_ref()?;
            Some(
                match (label.orientation, label.relative) {
                    (0, _) => "horizontal",
                    (1, _) => "vertical",
                    (2, _) => "along",
                    (3, _) => "across",
                    (_, Some(_)) => "angle-to-line",
                    _ => "angle",
                }
                .to_owned(),
            )
        },
        |graphic, value| {
            let Value::Choice(choice) = value else {
                return false;
            };
            if let Some(label) = shape_mut(graphic).and_then(|shape| shape.label_of.as_mut()) {
                let (orientation, relative) = match choice.as_str() {
                    "horizontal" => (0, None),
                    "vertical" => (1, None),
                    "along" => (2, None),
                    "across" => (3, None),
                    // At the angle it has now, so that nothing jumps.
                    "angle" => (4, None),
                    // Along its line to begin with, ready to be turned from it.
                    _ => (4, Some(label.relative.unwrap_or(0.0))),
                };
                label.orientation = orientation;
                label.relative = relative;
            }
            true
        },
    ),
    field(
        "label.angle",
        Kind::Number {
            least: -180.0,
            most: 180.0,
        },
        "labels of lines at an angle",
        "The angle of a label turned at an angle (label.turn=angle), in degrees clockwise from \
         horizontal; or kept at an angle to its line (angle-to-line), from the line's direction.",
        |graphic| {
            let label = shape(graphic)?.label_of.as_ref()?;
            if label.orientation != 4 {
                return None;
            }
            let angle = label
                .relative
                .unwrap_or((graphic.rotation + 180.0).rem_euclid(360.0) - 180.0);
            Some(number(angle))
        },
        |graphic, value| {
            let angle = as_number(value);
            let relative = shape(graphic)
                .and_then(|shape| shape.label_of.as_ref())
                .is_some_and(|label| label.relative.is_some());
            if relative {
                if let Some(label) = shape_mut(graphic).and_then(|shape| shape.label_of.as_mut()) {
                    label.relative = Some(angle);
                }
            } else {
                if let Some(label) = shape_mut(graphic).and_then(|shape| shape.label_of.as_mut()) {
                    label.orientation = 4;
                }
                graphic.rotation = angle.rem_euclid(360.0);
            }
            true
        },
    ),
    Property {
        name: "magnets",
        kind: Kind::Magnets,
        applies: "shapes, groups and tables",
        help: "Where lines attach: a set of OmniGraffle's (compass, corners, 3-per-side and \
               so on), or points counted from the object's middle, its width and height as 1, so that 0.5 is its edge. A line with no \
               magnet named goes to the nearest.",
        reach: Reach::Whole,
        access: Access::Field {
            get: |graphic| {
                crate::magnets::has_magnets(graphic)
                    .then(|| crate::magnets::describe(&graphic.magnets))
            },
            set: |graphic, value| {
                if let Value::Text(text) = value
                    && let Some(points) = crate::magnets::parse(text)
                {
                    graphic.magnets = points;
                }
                true
            },
        },
    },
];

fn arrow_name(arrow: Option<&str>) -> String {
    match arrow {
        None | Some("0") | Some("") => "none".to_owned(),
        Some(name) => name.to_owned(),
    }
}

fn arrow_value(name: &str) -> Option<String> {
    (name != "none").then(|| name.to_owned())
}

/// The property with a name.
pub fn find(name: &str) -> Option<&'static Property> {
    PROPERTIES.iter().find(|property| property.name == name)
}

/// The names of the properties nearest to one that does not exist: those
/// that share its first part, or failing that all of them.
pub fn suggestions(name: &str) -> Vec<&'static str> {
    let stem = name.split('.').next().unwrap_or(name);
    let near: Vec<&str> = PROPERTIES
        .iter()
        .map(|property| property.name)
        .filter(|candidate| {
            let candidate_stem = candidate.split('.').next().unwrap_or(candidate);
            !stem.is_empty() && (candidate_stem == stem || candidate.contains(name))
        })
        .collect();
    if near.is_empty() {
        PROPERTIES.iter().map(|property| property.name).collect()
    } else {
        near
    }
}

/// Reads a color written `#RGB`, `#RRGGBB` or `#RRGGBBAA`.
fn parse_color(text: &str) -> Option<[f64; 4]> {
    let digits = text.strip_prefix('#')?;
    if !digits.is_ascii() {
        return None;
    }
    let value = |pair: &str| {
        u8::from_str_radix(pair, 16)
            .ok()
            .map(|v| f64::from(v) / 255.0)
    };
    match digits.len() {
        3 => {
            let mut parts = digits.chars().map(|digit| {
                let doubled: String = [digit, digit].iter().collect();
                value(&doubled)
            });
            Some([parts.next()??, parts.next()??, parts.next()??, 1.0])
        }
        6 | 8 => {
            let alpha = if digits.len() == 8 {
                value(&digits[6..8])?
            } else {
                1.0
            };
            Some([
                value(&digits[0..2])?,
                value(&digits[2..4])?,
                value(&digits[4..6])?,
                alpha,
            ])
        }
        _ => None,
    }
}

impl Kind {
    /// What a value of this kind looks like, for help and for errors.
    pub fn describe(&self) -> String {
        match self {
            Self::Text => "text".to_owned(),
            Self::Number { least, most } => {
                format!("a number from {} to {}", number(*least), number(*most))
            }
            Self::Flag => "yes or no".to_owned(),
            Self::Color => "a color as #RRGGBB or #RRGGBBAA".to_owned(),
            Self::Choice(choices) => format!("one of: {}", choices.join(", ")),
            Self::ShapeName => "the name of a shape, such as Rectangle or Diamond".to_owned(),
            Self::ArrowName => "the name of an arrowhead, such as FilledArrow, or none".to_owned(),
            Self::Magnets => format!(
                "one of: {}; or points as x,y;x,y from the object's middle, its width and height as 1",
                crate::magnets::PRESETS.join(", ")
            ),
        }
    }
}

impl Property {
    /// Reads a value for this property from text. The error says what was
    /// wrong and what would be right.
    ///
    /// The name of a shape is checked against the built-in shapes here; a
    /// shape the canvas defines is accepted when the value is applied.
    pub fn parse(&self, text: &str) -> Result<Value, String> {
        let wrong = || {
            format!(
                "{text:?} is not a value for {}: it takes {}",
                self.name,
                self.kind.describe()
            )
        };
        match self.kind {
            Kind::Text => Ok(Value::Text(text.to_owned())),
            Kind::Number { least, most } => {
                let number: f64 = text.trim().parse().map_err(|_| wrong())?;
                if number.is_finite() && (least..=most).contains(&number) {
                    Ok(Value::Number(number))
                } else {
                    Err(wrong())
                }
            }
            Kind::Flag => match text.trim().to_ascii_lowercase().as_str() {
                "yes" | "true" | "on" | "1" => Ok(Value::Flag(true)),
                "no" | "false" | "off" | "0" => Ok(Value::Flag(false)),
                _ => Err(wrong()),
            },
            Kind::Color => parse_color(text.trim()).map(Value::Color).ok_or_else(wrong),
            Kind::Choice(choices) => {
                let lowered = text.trim().to_ascii_lowercase();
                choices
                    .iter()
                    .find(|choice| **choice == lowered)
                    .map(|choice| Value::Choice((*choice).to_owned()))
                    .ok_or_else(wrong)
            }
            Kind::ShapeName => {
                let name = text.trim();
                if name.is_empty() {
                    Err(wrong())
                } else {
                    Ok(Value::Choice(name.to_owned()))
                }
            }
            Kind::Magnets => crate::magnets::parse(text)
                .map(|points| Value::Text(crate::magnets::describe(&points)))
                .ok_or_else(wrong),
            Kind::ArrowName => {
                let name = text.trim();
                if name.eq_ignore_ascii_case("none") {
                    return Ok(Value::Choice("none".to_owned()));
                }
                arrowhead_names()
                    .iter()
                    .find(|known| known.eq_ignore_ascii_case(name))
                    .map(|known| Value::Choice((*known).to_owned()))
                    .ok_or_else(|| {
                        format!(
                            "{text:?} is not an arrowhead; the arrowheads are: none, {}",
                            arrowhead_names().join(", ")
                        )
                    })
            }
        }
    }

    /// Checks a value against this property and the canvas it is for.
    pub(crate) fn check(&self, value: &Value, canvas: &Canvas) -> Result<(), String> {
        let fits = match (&self.kind, value) {
            (Kind::Text, Value::Text(_)) | (Kind::Flag, Value::Flag(_)) => true,
            (Kind::Number { least, most }, Value::Number(number)) => {
                number.is_finite() && (*least..=*most).contains(number)
            }
            (Kind::Color, Value::Color(rgba)) => rgba.iter().all(|part| part.is_finite()),
            (Kind::Magnets, Value::Text(text)) => crate::magnets::parse(text).is_some(),
            (Kind::Choice(choices), Value::Choice(choice)) => choices.contains(&choice.as_str()),
            (Kind::ArrowName, Value::Choice(name)) => {
                name == "none" || arrowhead_names().contains(&name.as_str())
            }
            (Kind::ShapeName, Value::Choice(name)) => {
                if is_known_shape(name) || canvas.custom_shape(name).is_some() {
                    true
                } else {
                    return Err(format!(
                        "{name:?} is not a shape; the shapes are: {}",
                        builtin_names().join(", ")
                    ));
                }
            }
            _ => false,
        };
        if fits {
            Ok(())
        } else {
            Err(format!("{} takes {}", self.name, self.kind.describe()))
        }
    }

    /// The value of this property on a graphic, as `set` would take it.
    /// `None` where the property does not apply.
    pub fn read(&self, graphic: &Graphic) -> Option<String> {
        match self.access {
            Access::Field { get, .. } => get(graphic),
            Access::Bounds(side) => {
                // A label has no place of its own: it goes where its line
                // goes.
                if shape(graphic).is_some_and(|shape| shape.label_of.is_some()) {
                    return None;
                }
                let bounds = graphic.bounds()?;
                let sized = !matches!(graphic.kind, GraphicKind::Line(_));
                match side {
                    Side::X => Some(number(bounds.x)),
                    Side::Y => Some(number(bounds.y)),
                    Side::Width => sized.then(|| number(bounds.width)),
                    Side::Height => sized.then(|| number(bounds.height)),
                }
            }
        }
    }
}

/// Sets a property on one graphic that need be on no canvas, such as the
/// one a drawing tool keeps to make others like: nothing is settled, since
/// there is nothing round it. A property of where or how big it is, or one
/// that does not apply, is not set. Returns whether it was set.
pub fn set_on(graphic: &mut Graphic, property: &Property, value: &Value) -> bool {
    match property.access {
        Access::Field { get, set } if get(graphic).is_some() => {
            set(graphic, value);
            true
        }
        _ => false,
    }
}

/// Sets a property on graphics, and settles what follows from it. Returns
/// what was changed and then what followed: lines aimed again, labels
/// moved. A property is set on the object named, or for a matter of style on
/// everything in it that the property applies to.
pub(crate) fn apply(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    property: &'static Property,
    value: &Value,
) -> Result<(Vec<Effect>, Vec<Effect>), CommandError> {
    let mut done = Vec::new();
    let mut changed = BTreeSet::new();
    let mut labels = Vec::new();
    // Look at everything before touching anything.
    for &id in ids {
        if property.name == "locked" {
            canvas.find(id).ok_or(CommandError::NoSuchGraphic {
                canvas: index,
                graphic: id,
            })?;
        } else {
            arrange::editable(canvas, index, id)?;
        }
    }
    match property.access {
        Access::Bounds(side) => {
            let number = as_number(value);
            for &id in ids {
                let not_sizable = CommandError::NotSizable {
                    canvas: index,
                    graphic: id,
                };
                let graphic = arrange::editable(canvas, index, id)?;
                let old = graphic.bounds().ok_or(not_sizable.clone())?;
                let (effects, touched) = if graphic.as_line().is_some() {
                    let by = match side {
                        Side::X => Vec2::new(number - old.x, 0.0),
                        Side::Y => Vec2::new(0.0, number - old.y),
                        Side::Width | Side::Height => return Err(not_sizable),
                    };
                    arrange::move_graphics(canvas, index, &[id], by)?
                } else {
                    let mut new = old;
                    match side {
                        Side::X => new.x = number,
                        Side::Y => new.y = number,
                        Side::Width => new.width = number,
                        Side::Height => new.height = number,
                    }
                    arrange::set_bounds(canvas, index, id, new)?
                };
                done.extend(effects);
                changed.extend(touched);
            }
        }
        Access::Field { get, set } => {
            for &id in ids {
                let Some(graphic) = canvas.find(id) else {
                    continue;
                };
                let mut targets = Vec::new();
                match property.reach {
                    Reach::Whole => targets.push(id),
                    Reach::Leaves => graphic.walk(0, &mut |inner: &Graphic, _| {
                        if get(inner).is_some() {
                            targets.push(inner.id);
                        }
                    }),
                }
                targets.retain(|target| canvas.find(*target).is_some_and(|g| get(g).is_some()));
                if targets.is_empty() {
                    return Err(CommandError::DoesNotApply {
                        canvas: index,
                        graphic: id,
                        property: property.name,
                        applies: property.applies,
                    });
                }
                // A property of words is compared over all the words: a
                // text whose first paragraph is already right but whose
                // second is left is changed by being made right, though
                // its first reads the same before and after.
                let now = |graphic: &Graphic| {
                    if OF_WORDS.contains(&property.name) {
                        match read_over(property.name, graphic) {
                            Some(Reading::One(value)) => Some(value),
                            Some(Reading::Mixed) => Some("mixed".to_owned()),
                            None => get(graphic),
                        }
                    } else {
                        get(graphic)
                    }
                };
                for target in targets {
                    let before = canvas.find(target).and_then(now).unwrap_or_default();
                    let mut reshaped = false;
                    canvas.modify(target, |graphic| reshaped = set(graphic, value));
                    let after = canvas.find(target).and_then(now).unwrap_or_default();
                    if before == after {
                        continue;
                    }
                    done.push(Effect {
                        graphic: target,
                        property: property.name,
                        before,
                        after,
                    });
                    let is_label = canvas
                        .find(target)
                        .and_then(Graphic::as_shape)
                        .is_some_and(|shape| shape.label_of.is_some());
                    if is_label {
                        labels.push(target);
                    } else if reshaped {
                        changed.insert(target);
                    }
                }
            }
        }
    }
    // A line on a magnet a graphic no longer has is on the graphic as a
    // whole.
    if property.name == "magnets" {
        crate::magnets::let_go_of_missing(canvas, &changed);
    }
    let mut followed = arrange::settle(canvas, &changed);
    for label in labels {
        followed.extend(arrange::place_label(canvas, label));
    }
    Ok((done, followed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_every_property_explains_itself() {
        for (index, property) in PROPERTIES.iter().enumerate() {
            assert!(
                !PROPERTIES[..index]
                    .iter()
                    .any(|other| other.name == property.name),
                "{} is there twice",
                property.name
            );
            assert!(property.help.ends_with('.'), "{}", property.name);
            assert!(!property.applies.is_empty());
            assert_eq!(
                find(property.name).map(|found| found.name),
                Some(property.name)
            );
        }
        assert!(find("fill.colour").is_none());
    }

    /// A font set over words keeps those that were bold or italic so,
    /// whether their face said it or they did (the owner's rule, 4
    /// December 2026).
    #[test]
    fn words_set_in_another_font_stay_bold_and_italic() {
        use diagrand_model::{GraphicKind, Shape, TextBlock};
        let rtf = r"{\rtf1\ansi{\fonttbl\f0\fswiss Helvetica-Bold;\f1\fswiss Helvetica;}\f0 Bold \f1\i slanted \i0 plain}";
        let mut text = TextBlock::default();
        text.rtf = Some(rtf.to_owned());
        let mut graphic = Graphic::new(
            1,
            GraphicKind::Shape(Shape {
                text,
                ..Shape::default()
            }),
        );
        let font = find("font").unwrap();
        set_on(&mut graphic, font, &font.parse("Georgia").unwrap());
        let rich =
            read_attributed(graphic.as_shape().unwrap().text.rtf.as_deref().unwrap()).attributed;
        let runs: Vec<_> = rich
            .runs
            .iter()
            .map(|run| {
                (
                    &rich.text[run.range.clone()],
                    run.attributes.font.as_deref(),
                    run.attributes.bold,
                    run.attributes.italic,
                )
            })
            .collect();
        assert_eq!(
            runs,
            [
                ("Bold ", Some("Georgia"), true, false),
                ("slanted ", Some("Georgia"), false, true),
                ("plain", Some("Georgia"), false, false),
            ]
        );
    }

    #[test]
    fn values_are_read_from_text_and_wrong_ones_say_what_is_right() {
        let parse = |name: &str, text: &str| find(name).unwrap().parse(text);
        assert_eq!(parse("stroke.width", " 2.5 "), Ok(Value::Number(2.5)));
        assert_eq!(parse("shadow", "Yes"), Ok(Value::Flag(true)));
        assert_eq!(parse("shadow", "off"), Ok(Value::Flag(false)));
        assert_eq!(parse("fill", "LINEAR"), Ok(Value::Choice("linear".into())));
        assert_eq!(
            parse("text", "  kept as typed "),
            Ok(Value::Text("  kept as typed ".into()))
        );
        assert_eq!(
            parse("fill.color", "#DAE8FC"),
            Ok(Value::Color([
                218.0 / 255.0,
                232.0 / 255.0,
                252.0 / 255.0,
                1.0
            ]))
        );
        assert_eq!(
            parse("fill.color", "#f00"),
            Ok(Value::Color([1.0, 0.0, 0.0, 1.0]))
        );
        assert_eq!(
            parse("fill.color", "#00000080"),
            Ok(Value::Color([0.0, 0.0, 0.0, 128.0 / 255.0]))
        );
        assert_eq!(
            parse("head", "filledarrow"),
            Ok(Value::Choice("FilledArrow".into()))
        );
        assert_eq!(parse("tail", "None"), Ok(Value::Choice("none".into())));

        for (name, text, part) in [
            ("stroke.width", "thick", "a number from 0 to 1000"),
            ("stroke.width", "-1", "a number from 0 to 1000"),
            ("stroke.width", "inf", "a number"),
            ("shadow", "maybe", "yes or no"),
            ("fill", "plaid", "one of: none, solid, linear, radial"),
            ("fill.color", "red", "#RRGGBB"),
            ("fill.color", "#12", "#RRGGBB"),
            ("fill.color", "#GGGGGG", "#RRGGBB"),
            ("fill.color", "#\u{e9}\u{e9}\u{e9}", "#RRGGBB"),
            ("head", "Pointy", "the arrowheads are: none, FilledArrow"),
            ("label.position", "2", "from 0 to 1"),
        ] {
            let error = parse(name, text).unwrap_err();
            assert!(error.contains(part), "{name}={text}: {error}");
        }
    }

    #[test]
    fn a_property_that_does_not_exist_suggests_its_neighbours() {
        assert_eq!(
            suggestions("fill.colour"),
            ["fill", "fill.color", "fill.color2", "fill.angle"]
        );
        assert_eq!(
            suggestions("color"),
            [
                "fill.color",
                "fill.color2",
                "stroke.color",
                "shadow.color",
                "text.color"
            ]
        );
        assert_eq!(suggestions("zzz").len(), PROPERTIES.len());
    }
}
