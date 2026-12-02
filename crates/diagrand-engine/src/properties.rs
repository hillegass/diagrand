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
    Alignment, Canvas, Cap, Color, FillKind, Graphic, GraphicKind, Join, Routing, Shape, Vec2,
    VerticalPlacement,
};
use diagrand_text::attributed::{Alignment as ParagraphAlignment, AttributedText};
use diagrand_text::rtf::read_attributed;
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
    let rich = read_attributed(rtf).attributed;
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
    (rich.text, style)
}

/// Whether a text has more than one style: runs of several kinds, or
/// paragraphs not all set alike. Such a text is made one style when its
/// words are replaced.
pub fn has_several_styles(graphic: &Graphic) -> bool {
    let Some(rtf) = shape(graphic).and_then(|shape| shape.text.rtf.as_deref()) else {
        return false;
    };
    let rich = read_attributed(rtf).attributed;
    rich.runs.len() > 1
        || rich
            .paragraphs
            .windows(2)
            .any(|pair| pair[0].attributes != pair[1].attributes)
}

/// Changes one thing about how the text of a shape is set, keeping every
/// other style it has: `edit` is given the text with all its runs and
/// paragraphs. A text left in one style is written as one style always
/// was; only one of several styles is written with them all.
fn restyle(graphic: &mut Graphic, edit: impl FnOnce(&mut AttributedText)) -> bool {
    let several = has_several_styles(graphic);
    let Some(shape) = shape_mut(graphic) else {
        return false;
    };
    let Some(rtf) = shape.text.rtf.as_deref() else {
        return false;
    };
    if !several {
        // One style: as it was always done.
        return retext_shape(shape, |_, style| {
            let mut rich = AttributedText::uniform(
                "x",
                diagrand_text::attributed::CharacterAttributes {
                    font: Some(style.font.clone()),
                    size: Some(style.size),
                    color: Some(srgb(style.color)),
                    ..Default::default()
                },
                diagrand_text::attributed::ParagraphAttributes {
                    alignment: style.alignment,
                    ..Default::default()
                },
            );
            edit(&mut rich);
            let run = &rich.runs[0].attributes;
            style.font = run.font.clone().unwrap_or(style.font.clone());
            style.size = run.size.unwrap_or(style.size);
            style.color = run
                .color
                .map_or(style.color, |color| color.to_srgb().map(f64::from));
            style.alignment = rich.paragraphs[0].attributes.alignment;
        });
    }
    let mut rich = read_attributed(rtf).attributed;
    let (was, was_style) = text_of(shape);
    edit(&mut rich);
    merge_runs(&mut rich);
    shape.text.rtf = Some(write_attributed(&rich));
    if let Some(paragraph) = rich.paragraphs.first() {
        shape.text.alignment = match paragraph.attributes.alignment {
            ParagraphAlignment::Left => Alignment::Left,
            ParagraphAlignment::Right => Alignment::Right,
            ParagraphAlignment::Justified => Alignment::Justified,
            ParagraphAlignment::Center => Alignment::Center,
            ParagraphAlignment::Natural => shape.text.alignment,
        };
    }
    let style = text_of(shape).1;
    let measures_differently = (was_style.size, &was_style.font) != (style.size, &style.font);
    fit_words(shape, &was, style.size, measures_differently)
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
        let (width, height) = crate::create::text_size(text, size);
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
    let Some(shape) = shape_mut(graphic) else {
        return false;
    };
    retext_shape(shape, edit)
}

fn retext_shape(shape: &mut Shape, edit: impl FnOnce(&mut String, &mut PlainStyle)) -> bool {
    let (mut text, mut style) = text_of(shape);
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
const STROKES: &[&str] = &["none", "single", "inner", "outer"];
const CAPS: &[&str] = &["butt", "round", "square"];
const JOINS: &[&str] = &["miter", "round", "bevel"];
const ROUTINGS: &[&str] = &["straight", "curved", "orthogonal"];
const ALIGNMENTS: &[&str] = &["left", "center", "right", "justify"];
const PLACEMENTS: &[&str] = &["top", "middle", "bottom"];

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
        "Whether the outline is drawn, and on which side of it: single is on the outline.",
        |graphic| {
            drawn(graphic).then(|| {
                let stroke = &graphic.style.stroke;
                let name = if !stroke.draws {
                    "none"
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
         All the text takes it.",
        |graphic| shape(graphic).map(|shape| text_of(shape).1.font),
        |graphic, value| {
            let font = as_text(value).to_owned();
            restyle(graphic, |rich| {
                for run in &mut rich.runs {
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
        |graphic| shape(graphic).map(|shape| number(text_of(shape).1.size)),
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
        |graphic| shape(graphic).map(|shape| hex(text_of(shape).1.color)),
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
                match text_of(shape).1.alignment {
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
                for target in targets {
                    let before = canvas.find(target).and_then(get).unwrap_or_default();
                    let mut reshaped = false;
                    canvas.modify(target, |graphic| reshaped = set(graphic, value));
                    let after = canvas.find(target).and_then(get).unwrap_or_default();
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
