//! Graphics: the shapes, lines, groups and tables on a canvas.

use std::sync::Arc;

use diagrand_format::plist_io::{Dictionary, Value};

use crate::Color;
use crate::geometry::{self, BezPath, Point, Rect};
use crate::issue::{Issue, IssueKind};
use crate::raw::{self, Fields, Node, Source, Written};
use crate::style::Style;

/// How deeply groups may nest. Deeper content is kept, but not interpreted.
pub const MAX_NESTING: usize = 64;

/// What a graphic is. The file has few kinds: a text box, an image, a line
/// label and a table cell are all shapes.
// Most graphics are shapes, so boxing the largest variant would save little
// and cost a pointer hop on every access.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum GraphicKind {
    Shape(Shape),
    Line(Line),
    Group(Group),
    /// A table: a group whose members are laid out as cells.
    Table(Group),
    /// A `Class` Diagrand does not know, kept exactly as read.
    Other(String),
}

/// One graphic.
#[derive(Debug, Clone, PartialEq)]
pub struct Graphic {
    /// Unique within the canvas, at every level of nesting.
    pub id: i64,
    pub name: Option<String>,
    pub kind: GraphicKind,
    /// Clockwise, in degrees, about the centre of the bounds.
    pub rotation: f64,
    pub flipped_horizontally: bool,
    pub flipped_vertically: bool,
    pub locked: bool,
    /// Whether lines may attach to this graphic.
    pub allows_connections: bool,
    /// Where lines attach, each counted from the middle of the bounds with
    /// their whole width and height as 1, so that a half is the frame.
    pub magnets: Vec<Point>,
    /// The note attached to the graphic, as RTF.
    pub notes: Option<String>,
    pub style: Style,
    pub font: FontInfo,
    /// What Diagrand keeps of its own in the graphic's `UserInfo`.
    own: OwnData,
    source: Source,
}

/// What Diagrand keeps of its own among a graphic's `UserInfo`, the
/// dictionary in which OmniGraffle keeps a person's data for an object.
/// OmniGraffle keeps a key it does not know there, and drops one anywhere
/// else (`corpus/probes/dark2.graffle` and `turned2.graffle`, 4 December
/// 2026), so what must survive it is kept here, as words, as its own data
/// are. Whatever else is in the dictionary stays as it was read.
#[derive(Debug, Clone, PartialEq)]
struct OwnData {
    /// A label's angle to its line as the file had it
    /// ([`LabelAttachment::relative`], which is what is written).
    angle_to_line: Option<f64>,
    /// Whether the shape's words are an equation as the file had it
    /// ([`Shape::equation`], which is what is written).
    equation: bool,
    source: Source,
}

impl Node for OwnData {
    fn parse(dict: &Dictionary) -> Self {
        let angle = match dict.get(RELATIVE_ANGLE_KEY) {
            Some(Value::String(words)) => words.trim().parse().ok(),
            Some(_) => raw::number(dict, RELATIVE_ANGLE_KEY),
            None => None,
        };
        // The word that OmniGraffle has been seen to keep; a true
        // boolean is taken too, should anything write one.
        let equation = match dict.get(EQUATION_KEY) {
            Some(Value::String(words)) => words.trim().eq_ignore_ascii_case("yes"),
            Some(Value::Boolean(yes)) => *yes,
            _ => false,
        };
        Self {
            angle_to_line: angle.filter(|angle: &f64| angle.is_finite()),
            equation,
            source: Source::read(dict, |_, _| false),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl OwnData {
    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        let words = self.angle_to_line.map(|angle| format!("{angle}"));
        fields.optional_string(RELATIVE_ANGLE_KEY, words.as_deref());
        fields.optional_string(EQUATION_KEY, self.equation.then_some("YES"));
        fields.finish()
    }

    /// The dictionary to write, saying this angle to the line and whether
    /// the words are an equation.
    fn write(&self, angle_to_line: Option<f64>, equation: bool) -> Option<Written> {
        let now = Self {
            angle_to_line,
            equation,
            source: Source::Absent,
        };
        raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            now.canonical(),
        )
        .unless_empty(&self.source)
    }
}

/// Which of the file's classes of solid a shape is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ShapeClass {
    /// An ordinary shape: `ShapedGraphic`.
    #[default]
    Ordinary,
    /// The background of a canvas, as schema versions 15 and 16 write it.
    CanvasBackground,
    /// The background of a canvas, as schema version 6 wrote it.
    LegacySolid,
}

impl ShapeClass {
    fn name(self) -> &'static str {
        match self {
            Self::Ordinary => "ShapedGraphic",
            Self::CanvasBackground => "GraffleShapes.CanvasBackgroundGraphic",
            Self::LegacySolid => "SolidGraphic",
        }
    }
}

/// A solid: an outline with a fill, a stroke and text.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub class: ShapeClass,
    /// The frame before rotation and flipping.
    pub bounds: Rect,
    /// The name of the outline: a built-in shape such as `Circle`, or a custom
    /// shape defined on the canvas.
    pub shape: String,
    /// What the outline needs beyond its name: the points of a Bezier shape,
    /// the proportions of an adjustable one.
    pub data: ShapeData,
    /// Where text goes, as a rectangle in fractions of the frame. `None` uses
    /// the text area that belongs to the outline.
    pub text_area: Option<Rect>,
    pub text: TextBlock,
    pub text_placement: VerticalPlacement,
    pub text_fit: TextFit,
    /// Whether text wraps to the width of the shape.
    pub wraps: bool,
    /// The image that fills the shape, by its number in the document.
    pub image: Option<i64>,
    /// How much of what is behind the image it hides: 1 hides it all.
    pub image_opacity: f64,
    /// How the image is fitted to the shape.
    ///
    /// For reading only, so far, like the scale and offset below: a change
    /// here is not written.
    pub image_sizing: ImageSizing,
    /// How much larger than its own size an image that is not stretched is
    /// drawn, across and down. `None` when the document gives no scale,
    /// which means its own size.
    pub image_scale: Option<(f64, f64)>,
    /// How far an image that is not stretched is moved from the middle of
    /// the shape, as the document states it: 1 across puts it just outside
    /// the right edge and -1 just outside the left; 1 down the page puts it
    /// just above the top. `None` leaves it in the middle.
    pub image_offset: Option<Point>,
    /// Set when this shape is the label of a line.
    pub label_of: Option<LabelAttachment>,
    /// Whether its words are an equation: LaTeX, drawn as mathematics and
    /// not as words (Plan/20, section 6). Diagrand's own, kept in the
    /// graphic's `UserInfo` under [`EQUATION_KEY`] so that OmniGraffle
    /// keeps it; the words stay the shape's ordinary text.
    pub equation: bool,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            class: ShapeClass::Ordinary,
            bounds: Rect::default(),
            shape: DEFAULT_SHAPE.into(),
            data: ShapeData::default(),
            text_area: None,
            text: TextBlock::default(),
            text_placement: VerticalPlacement::Middle,
            text_fit: TextFit::Overflow,
            wraps: true,
            image: None,
            image_opacity: 1.0,
            image_sizing: ImageSizing::Stretched,
            image_scale: None,
            image_offset: None,
            label_of: None,
            equation: false,
        }
    }
}

/// How an image is fitted to its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImageSizing {
    /// Stretched to the bounds of the shape, whatever its own proportions.
    #[default]
    Stretched,
    /// At its own size times a scale, repeated to cover the shape, with one
    /// copy in the middle of the shape.
    Tiled,
    /// At its own size times a scale, once, in the middle of the shape.
    Manual,
}

impl ImageSizing {
    /// Reads the sizing from a shape's dictionary, the way OmniGraffle was
    /// seen to (`corpus/probes/images2.graffle` and the three generations
    /// of `image-offsets.graffle`):
    ///
    /// - `TiledImage` makes it tiled; OmniGraffle writes `StretchImage`
    ///   false beside it.
    /// - `ManualSizeImage` makes it manual only with a `Scale` or an
    ///   `Offset` beside it. Without either the image is stretched, even
    ///   when OmniGraffle wrote the key itself: it leaves out a scale of
    ///   one, and so does not read back its own manual size at scale one
    ///   with no offset. `StretchImage` is true beside every manual size it
    ///   writes, and decides nothing.
    /// - Anything else, or nothing, is stretched.
    ///
    /// Whoever comes to write a manual size should always write its scale.
    fn read(dict: &Dictionary) -> Self {
        let flag = |key| raw::flag(dict, key).unwrap_or(false);
        if flag("TiledImage") {
            Self::Tiled
        } else if flag("ManualSizeImage")
            && (dict.contains_key("Scale") || dict.contains_key("Offset"))
        {
            Self::Manual
        } else {
            Self::Stretched
        }
    }

    /// The scale of an image that is not stretched: `Scale` across, and
    /// `ScaleY` down where it differs. `None` unless both are positive.
    fn scale(dict: &Dictionary) -> Option<(f64, f64)> {
        let across = raw::number(dict, "Scale")?;
        let down = raw::number(dict, "ScaleY").unwrap_or(across);
        let usable = |scale: f64| scale.is_finite() && scale > 0.0;
        (usable(across) && usable(down)).then_some((across, down))
    }
}

/// The outline of a shape that names none.
const DEFAULT_SHAPE: &str = "Rectangle";

/// Where text sits between the top and bottom of its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VerticalPlacement {
    Top,
    Middle,
    Bottom,
    Other(i64),
}

/// What happens when text and shape disagree about size.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TextFit {
    /// The text may spill outside the shape.
    Overflow,
    /// The shape grows and shrinks vertically to fit.
    ResizeVertically,
    /// The shape takes the size of the text in both directions.
    ResizeBoth,
    /// The text follows the outline of the shape.
    FillsShape,
    /// The text is cut off at the edge of the shape.
    Clip,
    /// A combination of `FitText` and `Flow` Diagrand does not know.
    Other {
        fit_text: Option<String>,
        flow: Option<String>,
    },
}

impl TextFit {
    fn from_keys(fit_text: Option<String>, flow: Option<String>) -> Self {
        match (fit_text.as_deref(), flow.as_deref()) {
            (None, None) => Self::Overflow,
            (Some("Vertical"), Some("Resize")) => Self::ResizeVertically,
            (Some("YES"), Some("Resize")) => Self::ResizeBoth,
            (None, Some("Fills Shape")) => Self::FillsShape,
            (Some("Clip"), Some("Clip")) => Self::Clip,
            _ => Self::Other { fit_text, flow },
        }
    }

    fn keys(&self) -> (Option<&str>, Option<&str>) {
        match self {
            Self::Overflow => (None, None),
            Self::ResizeVertically => (Some("Vertical"), Some("Resize")),
            Self::ResizeBoth => (Some("YES"), Some("Resize")),
            Self::FillsShape => (None, Some("Fills Shape")),
            Self::Clip => (Some("Clip"), Some("Clip")),
            Self::Other { fit_text, flow } => (fit_text.as_deref(), flow.as_deref()),
        }
    }
}

/// What an outline needs beyond its name: the `ShapeData` dictionary.
///
/// Which fields mean anything depends on the shape. They are kept side by
/// side, as the file keeps them, so that changing a shape's name loses none.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeData {
    /// A Bezier shape's outline, as the file stores it: for each segment its
    /// starting vertex and two control points, in a frame whose origin is the
    /// centre of the bounds and whose unit is their full width and height.
    pub unit_points: Vec<Point>,
    /// Whether the Bezier outline is left open.
    pub open: bool,
    /// Further closed outlines of a Bezier shape, which cut holes in it.
    pub additional_unit_points: Vec<Vec<Point>>,
    /// The width of an adjustable arrow's head, in points.
    pub arrow_width: Option<f64>,
    /// The share of an adjustable arrow's height taken by its shaft.
    pub shaft_ratio: Option<f64>,
    /// Where an adjustable arc or wedge starts and ends, in degrees.
    pub start_angle: Option<f64>,
    pub end_angle: Option<f64>,
    /// The number of points of an adjustable star.
    pub star_points: Option<i64>,
    /// How far in the inner corners of an adjustable star sit, from 0 to 1.
    pub inner_radius: Option<f64>,
    source: Source,
}

impl Default for ShapeData {
    fn default() -> Self {
        Self::with_source(Source::New)
    }
}

impl Node for ShapeData {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            unit_points: raw::list(dict, "UnitPoints", raw::as_point).unwrap_or_default(),
            open: raw::flag(dict, "open").unwrap_or(false),
            additional_unit_points: raw::list(dict, "AdditionalUnitPoints", raw::as_points)
                .unwrap_or_default(),
            arrow_width: raw::number(dict, "width"),
            shaft_ratio: raw::number(dict, "ratio"),
            start_angle: raw::number(dict, "startAngle"),
            end_angle: raw::number(dict, "endAngle"),
            star_points: raw::integer(dict, "starPoints"),
            inner_radius: raw::number(dict, "innerRadius"),
            source: Source::read(dict, |_, _| false),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl ShapeData {
    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        if !self.unit_points.is_empty() {
            fields.points("UnitPoints", &self.unit_points);
        }
        fields.boolean_if_set("open", self.open);
        if !self.additional_unit_points.is_empty() {
            let outlines = self
                .additional_unit_points
                .iter()
                .map(|points| {
                    let points = points
                        .iter()
                        .map(|point| Value::String(geometry::format_pair(point.x, point.y)));
                    Value::Array(points.collect())
                })
                .collect();
            fields.value("AdditionalUnitPoints", Value::Array(outlines));
        }
        fields.optional_real("width", self.arrow_width);
        fields.optional_real("ratio", self.shaft_ratio);
        fields.optional_real("startAngle", self.start_angle);
        fields.optional_real("endAngle", self.end_angle);
        if let Some(points) = self.star_points {
            fields.integer("starPoints", points);
        }
        fields.optional_real("innerRadius", self.inner_radius);
        fields.finish()
    }

    fn write(&self) -> Option<Written> {
        raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        )
        .unless_empty(&self.source)
    }
}

/// A line: a path through points, whose ends may be attached to graphics.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The tail first, the head last. Stored even for attached ends.
    pub points: Vec<Point>,
    /// The handles of a Bezier line, two for each segment, as offsets: the
    /// first from the segment's starting point and the second from its end.
    pub control_points: Vec<Point>,
    /// The route of the line before it is cut back at the shapes it joins:
    /// the one OmniGraffle saved with it, or one worked out since. This is a
    /// cache of what the rest of the line implies. Whoever changes a line,
    /// or moves what it is attached to, must drop it with
    /// [`Line::forget_route`] or replace it with [`Line::set_route`].
    pub stored_path: Option<BezPath>,
    /// Where the route came from, which decides whether it is written.
    pub route: RouteState,
    /// What the first point is attached to: the source of a connection.
    pub tail: Option<Connection>,
    /// What the last point is attached to: the destination.
    pub head: Option<Connection>,
    /// Whether its own ends may be attached to objects: OmniGraffle's
    /// "Allow connections to other objects" (`AllowToConnect`, a real
    /// boolean, written only when false).
    pub ends_connect: bool,
    /// Whether a shape dropped on it becomes its label: OmniGraffle's
    /// "Allow shapes to become labels" (`AllowLabelDrop`, likewise).
    pub takes_labels: bool,
}

impl Default for Line {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            control_points: Vec::new(),
            stored_path: None,
            route: RouteState::default(),
            tail: None,
            head: None,
            ends_connect: true,
            takes_labels: true,
        }
    }
}

/// Where the route held with a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RouteState {
    /// It is the file's, or there is none. The file's own copy is written
    /// back as it was, unless the line has changed, when it is left out.
    #[default]
    AsRead,
    /// It was dropped as stale. None is written.
    Forgotten,
    /// It was worked out for the line as it now stands, and is written.
    Computed,
}

impl Line {
    /// Drops the route held with the line, because the line or something it
    /// is attached to has changed. The line is then routed afresh wherever
    /// its route is wanted, and written without one.
    pub fn forget_route(&mut self) {
        self.stored_path = None;
        self.route = RouteState::Forgotten;
    }

    /// Gives the line a route worked out for it as it now stands. It is
    /// written with the line, so that whatever opens the document next has
    /// the route and need not guess at it. (OmniGraffle, given a line with
    /// no route, places the line's labels along a rough one of its own.)
    pub fn set_route(&mut self, route: BezPath) {
        self.stored_path = Some(route);
        self.route = RouteState::Computed;
    }
}

/// A group of graphics, or the cells of a table.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Group {
    /// The members, back to front.
    pub members: Vec<Arc<Graphic>>,
    /// Whether lines attach to the group as a whole and not to its members.
    pub connects_as_one: bool,
}

/// The attachment of one end of a line.
#[derive(Debug, Clone, PartialEq)]
pub struct Connection {
    /// The `id` of the graphic attached to, on the same canvas.
    pub target: i64,
    /// Which of the target's magnets, counting from 1. `None` aims at the
    /// centre and stops at the outline.
    pub magnet: Option<i64>,
    /// How far along the target, from 0 to 1, when the target is a line.
    pub position: Option<f64>,
    source: Source,
}

impl Connection {
    /// A connection to the centre of a graphic.
    pub fn to(target: i64) -> Self {
        Self {
            target,
            magnet: None,
            position: None,
            source: Source::New,
        }
    }

    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        fields.integer("ID", self.target);
        if let Some(magnet) = self.magnet {
            fields.integer("Info", magnet);
        }
        fields.optional_real("Position", self.position);
        fields.finish()
    }

    fn write(&self) -> Option<Written> {
        raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        )
        .unless_empty(&self.source)
    }
}

impl Node for Connection {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            target: raw::integer(dict, "ID").unwrap_or(0),
            magnet: raw::integer(dict, "Info").filter(|&magnet| magnet != 0),
            position: raw::number(dict, "Position"),
            source: Source::read(dict, |_, _| false),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

/// What makes a shape the label of a line.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelAttachment {
    /// The `id` of the line.
    pub line: i64,
    /// How far along the visible part of the line, from 0 at the tail to 1
    /// at the head. 0 when the file does not say.
    pub position: f64,
    /// How far to the side of the line, in points.
    pub offset: f64,
    /// 0 horizontal, 1 vertical, 2 parallel to the line, 3 perpendicular,
    /// 4 a custom angle.
    pub orientation: i64,
    /// Diagrand's own: with a custom angle, that angle is kept from the
    /// line's direction and not from the page, in degrees, so that the
    /// label turns as its line does (the owner's design, 3 December 2026).
    /// OmniGraffle knows no such thing: the label's own `Rotation` is
    /// written as the angle it has now, which is what it draws. Kept under
    /// the key [`RELATIVE_ANGLE_KEY`] in the label's `UserInfo`, where
    /// OmniGraffle leaves it be: its graphic reads it into here and writes
    /// it from here. (For a day it was among the `Line` keys, where
    /// OmniGraffle dropped it; it is no longer read from there.)
    pub relative: Option<f64>,
    source: Source,
}

/// The key, in a label's `UserInfo`, that keeps its angle from its line.
pub const RELATIVE_ANGLE_KEY: &str = "DiagrandAngleToLine";

/// The key, in a shape's `UserInfo`, that says its words are an equation:
/// the word `YES` ([`Shape::equation`]).
pub const EQUATION_KEY: &str = "DiagrandEquation";

impl LabelAttachment {
    /// A horizontal label at the middle of a line.
    pub fn on(line: i64) -> Self {
        Self {
            line,
            position: 0.5,
            offset: 0.0,
            orientation: 0,
            relative: None,
            source: Source::New,
        }
    }

    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        fields.integer("ID", self.line);
        fields.real_unless("Position", self.position, 0.0);
        fields.real_unless("Offset", self.offset, 0.0);
        fields.integer("RotationType", self.orientation);
        fields.finish()
    }

    fn write(&self) -> Option<Written> {
        raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        )
        .unless_empty(&self.source)
    }
}

impl Node for LabelAttachment {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            line: raw::integer(dict, "ID").unwrap_or(0),
            position: raw::number(dict, "Position").unwrap_or(0.0),
            offset: raw::number(dict, "Offset").unwrap_or(0.0),
            orientation: raw::integer(dict, "RotationType").unwrap_or(0),
            relative: None,
            source: Source::read(dict, |_, _| false),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

/// How text is set across its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Alignment {
    Left,
    Center,
    Right,
    Justified,
    Other(i64),
}

/// The text of a shape: the `Text` dictionary.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBlock {
    /// The text itself, as a Cocoa RTF document. `None` for no text.
    pub rtf: Option<String>,
    pub alignment: Alignment,
    /// Space kept clear at the left and right, in points. 5 by default.
    pub side_padding: f64,
    /// Space kept clear at the top and bottom. 5 by default.
    pub vertical_padding: f64,
    source: Source,
}

impl Default for TextBlock {
    fn default() -> Self {
        Self::with_source(Source::New)
    }
}

impl Node for TextBlock {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            rtf: raw::string(dict, "Text"),
            alignment: match raw::integer(dict, "Align") {
                Some(0) => Alignment::Left,
                None | Some(1) => Alignment::Center,
                Some(2) => Alignment::Right,
                Some(3) => Alignment::Justified,
                Some(code) => Alignment::Other(code),
            },
            side_padding: raw::number(dict, "Pad").unwrap_or(Self::DEFAULT_PADDING),
            vertical_padding: raw::number(dict, "VerticalPad").unwrap_or(Self::DEFAULT_PADDING),
            source: Source::read(dict, |_, _| false),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl TextBlock {
    pub const DEFAULT_PADDING: f64 = 5.0;

    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        fields.optional_string("Text", self.rtf.as_deref());
        fields.integer_unless(
            "Align",
            match self.alignment {
                Alignment::Left => 0,
                Alignment::Center => 1,
                Alignment::Right => 2,
                Alignment::Justified => 3,
                Alignment::Other(code) => code,
            },
            1,
        );
        fields.real_unless("Pad", self.side_padding, Self::DEFAULT_PADDING);
        fields.real_unless("VerticalPad", self.vertical_padding, Self::DEFAULT_PADDING);
        fields.finish()
    }

    fn write(&self) -> Option<Written> {
        let mut written = raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        );
        let old_text = match &self.source {
            Source::Read { rest, .. } => rest.get("Text").and_then(Value::as_string),
            _ => None,
        };
        if written.changed && old_text != self.rtf.as_deref() {
            // Older writers stored the text a second time, as an archive.
            // Once the text changes the archive is stale.
            written.dict.remove("RTFD");
        }
        written.unless_empty(&self.source)
    }
}

/// The default text attributes of a graphic: the `FontInfo` dictionary.
///
/// For a shape with text these repeat the attributes of its first run. They
/// are the only record of the font when the text is empty.
#[derive(Debug, Clone, PartialEq)]
pub struct FontInfo {
    /// The PostScript name of the font. `None` for the default, Helvetica Neue.
    pub font: Option<String>,
    /// The size in points. `None` for the default, 16.
    pub size: Option<f64>,
    /// The color of the text. `None` for the default, black.
    pub color: Option<Color>,
    source: Source,
}

impl Default for FontInfo {
    fn default() -> Self {
        Self::with_source(Source::New)
    }
}

impl Node for FontInfo {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            font: raw::string(dict, "Font"),
            size: raw::number(dict, "Size"),
            color: Color::read_key(dict, "Color"),
            source: Source::read(dict, |key, value| {
                key == "Color" && Color::understands(value)
            }),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl FontInfo {
    pub const DEFAULT_FONT: &str = "HelveticaNeue";
    pub const DEFAULT_SIZE: f64 = 16.0;

    /// The font new text is set in, the default included.
    pub fn effective_font(&self) -> &str {
        self.font.as_deref().unwrap_or(Self::DEFAULT_FONT)
    }

    /// The size new text is set in, the default included.
    pub fn effective_size(&self) -> f64 {
        self.size.unwrap_or(Self::DEFAULT_SIZE)
    }

    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        fields.optional_string("Font", self.font.as_deref());
        fields.optional_real("Size", self.size);
        fields.finish()
    }

    fn write(&self) -> Option<Written> {
        let mut written = raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        );
        written.child("Color", self.color.as_ref().and_then(Color::write));
        written.unless_empty(&self.source)
    }
}

impl Graphic {
    /// A new graphic of a given kind, styled with OmniGraffle's defaults.
    pub fn new(id: i64, kind: GraphicKind) -> Self {
        let style = match kind {
            GraphicKind::Group(_) | GraphicKind::Table(_) => Style::invisible(),
            _ => Style::default(),
        };
        Self {
            id,
            name: None,
            kind,
            rotation: 0.0,
            flipped_horizontally: false,
            flipped_vertically: false,
            locked: false,
            allows_connections: true,
            magnets: Vec::new(),
            notes: None,
            style,
            font: FontInfo::default(),
            own: OwnData::with_source(Source::Absent),
            source: Source::New,
        }
    }

    pub fn as_shape(&self) -> Option<&Shape> {
        match &self.kind {
            GraphicKind::Shape(shape) => Some(shape),
            _ => None,
        }
    }

    pub fn as_line(&self) -> Option<&Line> {
        match &self.kind {
            GraphicKind::Line(line) => Some(line),
            _ => None,
        }
    }

    /// The members of a group or the cells of a table, back to front.
    pub fn members(&self) -> &[Arc<Graphic>] {
        match &self.kind {
            GraphicKind::Group(group) | GraphicKind::Table(group) => &group.members,
            _ => &[],
        }
    }

    /// The frame of the graphic before rotation: a shape's bounds, the box
    /// around a line's points, or the box around a group's members.
    ///
    /// For a line this is the box around the stored points, not around the
    /// routed path, which may bulge beyond them.
    pub fn bounds(&self) -> Option<Rect> {
        match &self.kind {
            GraphicKind::Shape(shape) => Some(shape.bounds),
            GraphicKind::Line(line) => Rect::around(line.points.iter().copied()),
            GraphicKind::Group(group) | GraphicKind::Table(group) => group
                .members
                .iter()
                .filter_map(|member| member.bounds())
                .reduce(|all, bounds| all.union(&bounds)),
            GraphicKind::Other(_) => None,
        }
    }

    /// Calls `visit` for this graphic and everything nested in it, back to
    /// front, with the depth of nesting.
    pub fn walk<'a>(&'a self, depth: usize, visit: &mut impl FnMut(&'a Graphic, usize)) {
        visit(self, depth);
        for member in self.members() {
            member.walk(depth + 1, visit);
        }
    }

    /// This graphic, or the first nested in it, with an ID: the first in
    /// the order `walk` visits them, found without visiting the rest.
    pub fn find(&self, id: i64) -> Option<&Graphic> {
        if self.id == id {
            return Some(self);
        }
        self.members().iter().find_map(|member| member.find(id))
    }

    /// Whether this graphic, or one nested in it, has an ID.
    pub fn contains(&self, id: i64) -> bool {
        self.id == id || self.members().iter().any(|member| member.contains(id))
    }

    /// Edits the graphic with an ID, which is `this` or nested in it,
    /// copying only the groups on the way there.
    pub(crate) fn modify_within(
        this: &mut Arc<Graphic>,
        id: i64,
        edit: impl FnOnce(&mut Graphic),
    ) -> bool {
        let graphic = Arc::make_mut(this);
        if graphic.id == id {
            edit(graphic);
            return true;
        }
        if let GraphicKind::Group(group) | GraphicKind::Table(group) = &mut graphic.kind {
            for member in &mut group.members {
                if member.contains(id) {
                    return Self::modify_within(member, id, edit);
                }
            }
        }
        false
    }

    pub(crate) fn is_new(&self) -> bool {
        self.source.is_new()
    }

    pub(crate) fn forget_source(&mut self) {
        self.source = Source::New;
        self.style.forget_source();
        self.font.source = Source::New;
        match &mut self.kind {
            GraphicKind::Shape(shape) => {
                shape.text.source = Source::New;
                shape.data.source = Source::New;
                if let Some(label) = &mut shape.label_of {
                    label.source = Source::New;
                }
            }
            GraphicKind::Line(line) => {
                for connection in [&mut line.tail, &mut line.head].into_iter().flatten() {
                    connection.source = Source::New;
                }
            }
            GraphicKind::Group(group) | GraphicKind::Table(group) => {
                for member in &mut group.members {
                    Arc::make_mut(member).forget_source();
                }
            }
            GraphicKind::Other(_) => {}
        }
    }

    /// Reads a graphic and everything nested in it.
    pub(crate) fn read(dict: &Dictionary, depth: usize, issues: &mut Vec<Issue>) -> Self {
        let mut graphic = Self::parse_shallow(dict, depth < MAX_NESTING);
        let nested = match &mut graphic.kind {
            GraphicKind::Group(group) | GraphicKind::Table(group) => Some(group),
            _ => None,
        };
        if let Some(group) = nested {
            if depth >= MAX_NESTING {
                if dict.contains_key("Graphics") {
                    issues.push(Issue::graphic(
                        IssueKind::NestingTooDeep,
                        graphic.id,
                        format!("groups nest more than {MAX_NESTING} deep; the rest is kept but not read"),
                    ));
                }
            } else if let Some(members) = raw::dictionaries(dict, "Graphics") {
                // The file lists members front to back.
                group.members = members
                    .into_iter()
                    .rev()
                    .map(|member| Arc::new(Self::read(member, depth + 1, issues)))
                    .collect();
            } else if dict.contains_key("Graphics") {
                issues.push(Issue::graphic(
                    IssueKind::MalformedList,
                    graphic.id,
                    "`Graphics` is not a list of graphics; it is kept but not read".into(),
                ));
            }
        }
        if let GraphicKind::Other(class) = &graphic.kind {
            issues.push(Issue::graphic(
                IssueKind::UnknownClass,
                graphic.id,
                if class.is_empty() {
                    "the graphic has no `Class`".into()
                } else {
                    format!("unknown class {class:?}")
                },
            ));
        }
        graphic
    }

    /// Reads a graphic without the graphics nested in it. `nest` says whether
    /// a list of members would be read, and so whether it is left out of the
    /// source.
    fn parse_shallow(dict: &Dictionary, nest: bool) -> Self {
        let class = raw::string(dict, "Class").unwrap_or_default();
        let shape_class = [
            ShapeClass::Ordinary,
            ShapeClass::CanvasBackground,
            ShapeClass::LegacySolid,
        ]
        .into_iter()
        .find(|candidate| candidate.name() == class);
        let kind = match class.as_str() {
            _ if shape_class.is_some() => GraphicKind::Shape(Shape {
                class: shape_class.unwrap_or_default(),
                bounds: raw::rect(dict, "Bounds").unwrap_or_default(),
                shape: raw::string(dict, "Shape").unwrap_or_else(|| DEFAULT_SHAPE.into()),
                data: ShapeData::parse_optional(raw::dictionary(dict, "ShapeData")),
                text_area: raw::rect(dict, "TextRelativeArea"),
                text: TextBlock::parse_optional(raw::dictionary(dict, "Text")),
                text_placement: match raw::integer(dict, "TextPlacement") {
                    Some(0) => VerticalPlacement::Top,
                    None | Some(1) => VerticalPlacement::Middle,
                    Some(2) => VerticalPlacement::Bottom,
                    Some(code) => VerticalPlacement::Other(code),
                },
                text_fit: TextFit::from_keys(
                    raw::string(dict, "FitText"),
                    raw::string(dict, "Flow"),
                ),
                wraps: raw::flag(dict, "Wrap").unwrap_or(true),
                image: raw::integer(dict, "ImageID"),
                image_opacity: raw::number(dict, "Opacity").unwrap_or(1.0),
                image_sizing: ImageSizing::read(dict),
                image_scale: ImageSizing::scale(dict),
                image_offset: raw::point(dict, "Offset"),
                label_of: raw::dictionary(dict, "Line").map(LabelAttachment::parse),
                // From the `UserInfo`, below.
                equation: false,
            }),
            "LineGraphic" => GraphicKind::Line(Line {
                points: raw::list(dict, "Points", raw::as_point).unwrap_or_default(),
                control_points: raw::list(dict, "ControlPoints", raw::as_point).unwrap_or_default(),
                stored_path: raw::path(dict, "LogicalPath"),
                route: RouteState::AsRead,
                tail: raw::dictionary(dict, "Tail").map(Connection::parse),
                head: raw::dictionary(dict, "Head").map(Connection::parse),
                ends_connect: raw::flag(dict, "AllowToConnect").unwrap_or(true),
                takes_labels: raw::flag(dict, "AllowLabelDrop").unwrap_or(true),
            }),
            "Group" | "TableGroup" => {
                let group = Group {
                    members: Vec::new(),
                    connects_as_one: raw::flag(dict, "GroupConnect").unwrap_or(false),
                };
                if class == "Group" {
                    GraphicKind::Group(group)
                } else {
                    GraphicKind::Table(group)
                }
            }
            _ => GraphicKind::Other(class),
        };

        let children: &[&str] = match &kind {
            GraphicKind::Shape(_) => {
                &["Style", "FontInfo", "Text", "Line", "ShapeData", "UserInfo"]
            }
            GraphicKind::Line(_) => &["Style", "FontInfo", "Tail", "Head"],
            GraphicKind::Group(_) | GraphicKind::Table(_) => &["Style", "FontInfo", "Graphics"],
            GraphicKind::Other(_) => &["Style", "FontInfo"],
        };
        let source = Source::read(dict, |key, value| {
            children.contains(&key)
                && if key == "Graphics" {
                    nest && raw::as_dictionaries(value).is_some()
                } else {
                    value.as_dictionary().is_some()
                }
        });

        let own = match &kind {
            GraphicKind::Shape(_) => OwnData::parse_optional(raw::dictionary(dict, "UserInfo")),
            _ => OwnData::with_source(Source::Absent),
        };
        let mut kind = kind;
        if let GraphicKind::Shape(shape) = &mut kind {
            if let Some(label) = &mut shape.label_of {
                label.relative = own.angle_to_line;
            }
            shape.equation = own.equation;
        }

        Self {
            id: raw::integer(dict, "ID").unwrap_or(0),
            name: raw::string(dict, "Name"),
            kind,
            rotation: raw::number(dict, "Rotation").unwrap_or(0.0),
            flipped_horizontally: raw::flag(dict, "HFlip").unwrap_or(false),
            flipped_vertically: raw::flag(dict, "VFlip").unwrap_or(false),
            locked: raw::flag(dict, "IsLocked").unwrap_or(false),
            allows_connections: raw::flag(dict, "AllowConnections").unwrap_or(true),
            magnets: raw::list(dict, "Magnets", raw::as_point).unwrap_or_default(),
            notes: raw::string(dict, "Notes"),
            style: Style::parse_optional(raw::dictionary(dict, "Style")),
            font: FontInfo::parse_optional(raw::dictionary(dict, "FontInfo")),
            own,
            source,
        }
    }

    /// The canonical form of the graphic's own fields.
    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        match &self.kind {
            GraphicKind::Shape(shape) => fields.string("Class", shape.class.name()),
            GraphicKind::Line(_) => fields.string("Class", "LineGraphic"),
            GraphicKind::Group(_) => fields.string("Class", "Group"),
            GraphicKind::Table(_) => fields.string("Class", "TableGroup"),
            GraphicKind::Other(class) if class.is_empty() => {}
            GraphicKind::Other(class) => fields.string("Class", class),
        }
        fields.integer("ID", self.id);
        fields.optional_string("Name", self.name.as_deref());
        fields.real_unless("Rotation", self.rotation, 0.0);
        fields.yes_no_unless("HFlip", self.flipped_horizontally, false);
        fields.yes_no_unless("VFlip", self.flipped_vertically, false);
        fields.yes_no_unless("IsLocked", self.locked, false);
        fields.yes_no_unless("AllowConnections", self.allows_connections, true);
        if !self.magnets.is_empty() {
            fields.points("Magnets", &self.magnets);
        }
        fields.optional_string("Notes", self.notes.as_deref());

        match &self.kind {
            GraphicKind::Shape(shape) => {
                fields.rect("Bounds", &shape.bounds);
                // A shape that names no outline is a rectangle.
                if shape.shape != DEFAULT_SHAPE {
                    fields.string("Shape", &shape.shape);
                }
                if let Some(area) = &shape.text_area {
                    fields.rect("TextRelativeArea", area);
                }
                fields.integer_unless(
                    "TextPlacement",
                    match shape.text_placement {
                        VerticalPlacement::Top => 0,
                        VerticalPlacement::Middle => 1,
                        VerticalPlacement::Bottom => 2,
                        VerticalPlacement::Other(code) => code,
                    },
                    1,
                );
                let (fit_text, flow) = shape.text_fit.keys();
                fields.optional_string("FitText", fit_text);
                fields.optional_string("Flow", flow);
                fields.yes_no_unless("Wrap", shape.wraps, true);
                if let Some(image) = shape.image {
                    fields.integer("ImageID", image);
                    // How it is fitted, as OmniGraffle writes each
                    // (`corpus/probes/images2.graffle`): a manual size
                    // always with its scale, which OmniGraffle needs to
                    // read it back as manual.
                    let scale = shape.image_scale;
                    match shape.image_sizing {
                        ImageSizing::Stretched => {
                            fields.string("ManualSizeImage", "NO");
                            fields.boolean("StretchImage", true);
                        }
                        ImageSizing::Tiled => {
                            fields.string("TiledImage", "YES");
                            fields.boolean("StretchImage", false);
                        }
                        ImageSizing::Manual => {
                            fields.string("ManualSizeImage", "YES");
                            fields.boolean("StretchImage", true);
                        }
                    }
                    let scale = match (shape.image_sizing, scale) {
                        (ImageSizing::Manual, None) => Some((1.0, 1.0)),
                        (_, scale) => scale,
                    };
                    if let Some((across, down)) = scale {
                        fields.real("Scale", across);
                        if down != across {
                            fields.real("ScaleY", down);
                        }
                    }
                    if let Some(offset) = shape.image_offset {
                        fields.pair("Offset", offset.x, offset.y);
                    }
                }
                fields.real_unless("Opacity", shape.image_opacity, 1.0);
            }
            GraphicKind::Line(line) => {
                fields.points("Points", &line.points);
                if !line.control_points.is_empty() {
                    fields.points("ControlPoints", &line.control_points);
                }
                fields.boolean_unless("AllowToConnect", line.ends_connect, true);
                fields.boolean_unless("AllowLabelDrop", line.takes_labels, true);
            }
            GraphicKind::Group(group) | GraphicKind::Table(group) => {
                fields.yes_no_unless("GroupConnect", group.connects_as_one, false);
            }
            GraphicKind::Other(_) => {}
        }
        fields.finish()
    }

    /// Whether this graphic and another would be written to a file alike,
    /// whichever layer each is on: the test of whether anything about a
    /// graphic has changed, including what the model keeps without
    /// understanding. (Comparing the two as values would count the layer
    /// each was read from, which changes whenever a layer is added in
    /// front.)
    pub fn written_alike(&self, other: &Self) -> bool {
        let written = |graphic: &Self| {
            let mut dict = graphic.write().dict;
            dict.remove("Layer");
            dict
        };
        written(self) == written(other)
    }

    pub(crate) fn write(&self) -> Written {
        let mut written = raw::merge(
            &self.source,
            |dict| Self::parse_shallow(dict, true).canonical(),
            self.canonical(),
        );
        written.child("Style", self.style.write());
        written.child("FontInfo", self.font.write());
        match &self.kind {
            GraphicKind::Shape(shape) => {
                written.child("Text", shape.text.write());
                written.child("ShapeData", shape.data.write());
                written.child(
                    "Line",
                    shape.label_of.as_ref().and_then(|label| label.write()),
                );
                // A label's angle to its line is the label's to say; what
                // is no label is written with whatever it was read with.
                let angle = match &shape.label_of {
                    Some(label) => label.relative,
                    None => self.own.angle_to_line,
                };
                written.child("UserInfo", self.own.write(angle, shape.equation));
            }
            GraphicKind::Line(line) => {
                written.child("Tail", line.tail.as_ref().and_then(Connection::write));
                written.child("Head", line.head.as_ref().and_then(Connection::write));
                // The route is a cache of what the fields imply. One worked
                // out for the line as it stands is written. Otherwise a line
                // that has changed, or whose route was dropped because
                // something it is attached to changed, is written without
                // one rather than with a stale one.
                match (line.route, &line.stored_path) {
                    (RouteState::Computed, Some(route)) => {
                        written
                            .dict
                            .insert("LogicalPath".into(), raw::path_value(route));
                    }
                    (RouteState::AsRead, _) if !written.changed => {}
                    _ => {
                        written.dict.remove("LogicalPath");
                    }
                }
            }
            GraphicKind::Group(group) | GraphicKind::Table(group) => {
                // What is in a group is on the group's layer, and says
                // nothing of its own: no member in any document OmniGraffle
                // wrote has a `Layer`. One that was put in a group here
                // still has the key it had on its own.
                let members = group.members.iter().rev().map(|member| {
                    let mut member = member.write();
                    if member.dict.remove("Layer").is_some() {
                        member.changed = true;
                    }
                    member
                });
                written.children(&self.source, "Graphics", members);
            }
            GraphicKind::Other(_) => {}
        }
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Routing;

    fn dict(entries: &[(&str, Value)]) -> Dictionary {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    fn no_draw() -> Value {
        Value::Dictionary(dict(&[("Draws", "NO".into())]))
    }

    fn circle() -> Dictionary {
        dict(&[
            ("Bounds", "{{175, 175}, {150, 150}}".into()),
            ("Class", "ShapedGraphic".into()),
            ("ID", 3.into()),
            ("Shape", "Circle".into()),
            ("Scaling", 1.into()),
            ("Style", Value::Dictionary(dict(&[("shadow", no_draw())]))),
            (
                "Text",
                Value::Dictionary(dict(&[
                    ("Text", "{\\rtf1 Hello}".into()),
                    ("RTFD", Value::Data(vec![4, 11])),
                    ("VerticalPad", 0.into()),
                    ("TextAlongPathGlyphAnchor", "center".into()),
                ])),
            ),
        ])
    }

    fn line() -> Dictionary {
        dict(&[
            ("Class", "LineGraphic".into()),
            ("ID", 7.into()),
            (
                "Points",
                Value::Array(vec!["{10, 20}".into(), "{110, 20.5}".into()]),
            ),
            ("Tail", Value::Dictionary(dict(&[("ID", 3.into())]))),
            (
                "Head",
                Value::Dictionary(dict(&[("ID", 4.into()), ("Info", 2.into())])),
            ),
            (
                "LogicalPath",
                Value::Dictionary(dict(&[("elements", Value::Array(Vec::new()))])),
            ),
            (
                "Style",
                Value::Dictionary(dict(&[(
                    "stroke",
                    Value::Dictionary(dict(&[("HeadArrow", "FilledArrow".into())])),
                )])),
            ),
        ])
    }

    fn group() -> Dictionary {
        dict(&[
            ("Class", "Group".into()),
            ("ID", 9.into()),
            (
                "Graphics",
                Value::Array(vec![Value::Dictionary(line()), Value::Dictionary(circle())]),
            ),
        ])
    }

    /// A picture's sizing, scale and place are written as OmniGraffle wrote
    /// each (`corpus/probes/images2.graffle`), and read back the same.
    #[test]
    fn a_pictures_sizing_is_written_as_omnigraffle_writes_it() {
        let mut with_image = circle();
        with_image.insert("ImageID".to_owned(), 1.into());
        let base = read(&with_image);
        let written = |sizing, scale, offset| {
            let mut graphic = base.clone();
            if let GraphicKind::Shape(shape) = &mut graphic.kind {
                shape.image_sizing = sizing;
                shape.image_scale = scale;
                shape.image_offset = offset;
            }
            let dict = graphic.write().dict;
            let back = read(&dict);
            let shape = back.as_shape().unwrap();
            assert_eq!(
                (shape.image_sizing, shape.image_scale, shape.image_offset),
                (
                    sizing,
                    scale.or((sizing == ImageSizing::Manual).then_some((1.0, 1.0))),
                    offset
                )
            );
            dict
        };
        let get = |dict: &Dictionary, key: &str| dict.get(key).cloned();
        let tiled = written(ImageSizing::Tiled, Some((0.5, 0.5)), None);
        assert_eq!(get(&tiled, "TiledImage"), Some("YES".into()));
        assert_eq!(get(&tiled, "StretchImage"), Some(Value::Boolean(false)));
        assert_eq!(get(&tiled, "Scale"), Some(Value::Real(0.5)));
        let manual = written(ImageSizing::Manual, None, Some(Point::new(10.0, 5.0)));
        assert_eq!(get(&manual, "ManualSizeImage"), Some("YES".into()));
        assert_eq!(
            get(&manual, "Scale"),
            Some(Value::Real(1.0)),
            "always its scale"
        );
        assert_eq!(get(&manual, "Offset"), Some("{10, 5}".into()));
        let stretched = written(ImageSizing::Manual, Some((2.0, 1.0)), None);
        assert_eq!(get(&stretched, "ScaleY"), Some(Value::Real(1.0)));
        // Stretched again from tiled: the keys of tiling go.
        let mut was_tiled = read(&tiled);
        if let GraphicKind::Shape(shape) = &mut was_tiled.kind {
            shape.image_sizing = ImageSizing::Stretched;
            shape.image_scale = None;
        }
        let back = was_tiled.write().dict;
        assert_eq!(get(&back, "ManualSizeImage"), Some("NO".into()));
        assert_eq!(get(&back, "StretchImage"), Some(Value::Boolean(true)));
        assert!(get(&back, "TiledImage").is_none());
        // A shape with no picture says nothing of one.
        assert!(get(&read(&circle()).write().dict, "StretchImage").is_none());
    }

    /// A line says whether its own ends may attach to objects and whether a
    /// shape dropped on it becomes its label, as real booleans written only
    /// when false, as OmniGraffle writes them; and whether other lines may
    /// attach to it, as any graphic does.
    #[test]
    fn a_line_says_what_may_connect_and_what_may_become_its_label() {
        let mut closed = line();
        closed.insert("AllowToConnect".to_owned(), false.into());
        closed.insert("AllowLabelDrop".to_owned(), false.into());
        closed.insert("AllowConnections".to_owned(), "NO".into());
        let graphic = read(&closed);
        let it = graphic.as_line().unwrap();
        assert!(!it.ends_connect && !it.takes_labels && !graphic.allows_connections);
        assert_eq!(graphic.write().dict, closed, "untouched, written as read");

        let open = read(&line());
        let it = open.as_line().unwrap();
        assert!(it.ends_connect && it.takes_labels && open.allows_connections);
        let mut changed = open.clone();
        if let GraphicKind::Line(line) = &mut changed.kind {
            line.ends_connect = false;
            line.takes_labels = false;
        }
        changed.allows_connections = false;
        let written = changed.write().dict;
        assert_eq!(written.get("AllowToConnect"), Some(&Value::Boolean(false)));
        assert_eq!(written.get("AllowLabelDrop"), Some(&Value::Boolean(false)));
        assert_eq!(written.get("AllowConnections"), Some(&Value::from("NO")));
        let back = read(&written);
        let it = back.as_line().unwrap();
        assert!(!it.ends_connect && !it.takes_labels && !back.allows_connections);
    }

    /// The mark that a shape's words are an equation is kept as a word in
    /// its `UserInfo`, beside whatever else is there, and is written only
    /// where it is said (Plan/20, section 6).
    #[test]
    fn an_equation_is_marked_in_the_user_info_and_nowhere_else() {
        // Read, with a person's own data beside it.
        let mut marked = circle();
        marked.insert(
            "UserInfo".to_owned(),
            Value::Dictionary(dict(&[
                (EQUATION_KEY, "YES".into()),
                ("Owner", "someone".into()),
            ])),
        );
        let graphic = read(&marked);
        assert!(graphic.as_shape().unwrap().equation);
        // Untouched, it is written back as it was.
        assert_eq!(graphic.write().dict, marked);

        // Unmarked, the key goes and the person's data stays.
        let mut graphic = graphic;
        if let GraphicKind::Shape(shape) = &mut graphic.kind {
            shape.equation = false;
        }
        let written = graphic.write().dict;
        let user = written
            .get("UserInfo")
            .and_then(Value::as_dictionary)
            .unwrap();
        assert!(!user.contains_key(EQUATION_KEY));
        assert_eq!(user.get("Owner"), Some(&Value::from("someone")));

        // Marked where there was no `UserInfo`: one is made, with the word.
        let mut plain = read(&circle());
        assert!(!plain.as_shape().unwrap().equation);
        assert!(!plain.write().dict.contains_key("UserInfo"));
        if let GraphicKind::Shape(shape) = &mut plain.kind {
            shape.equation = true;
        }
        let written = plain.write().dict;
        let user = written
            .get("UserInfo")
            .and_then(Value::as_dictionary)
            .unwrap();
        assert_eq!(user.get(EQUATION_KEY), Some(&Value::from("YES")));
        assert!(read(&written).as_shape().unwrap().equation);
    }

    fn read(dict: &Dictionary) -> Graphic {
        let mut issues = Vec::new();
        let graphic = Graphic::read(dict, 0, &mut issues);
        assert!(issues.is_empty(), "{issues:?}");
        graphic
    }

    #[test]
    fn reads_a_shape() {
        let graphic = read(&circle());
        assert_eq!(graphic.id, 3);
        let shape = graphic.as_shape().unwrap();
        assert_eq!(shape.shape, "Circle");
        assert_eq!(shape.bounds, Rect::new(175.0, 175.0, 150.0, 150.0));
        assert_eq!(shape.text.rtf.as_deref(), Some("{\\rtf1 Hello}"));
        assert_eq!(shape.text.vertical_padding, 0.0);
        assert_eq!(shape.text.side_padding, 5.0, "the default");
        assert_eq!(graphic.font.effective_font(), "HelveticaNeue");
        assert_eq!(graphic.font.effective_size(), 16.0);
        assert_eq!(shape.text_fit, TextFit::Overflow);
        assert!(graphic.style.fill.draws);
        assert!(!graphic.style.shadow.draws);
    }

    #[test]
    fn reads_how_an_image_is_shown() {
        let with = |entries: &[(&str, Value)]| {
            let mut dict = circle();
            dict.insert("ImageID".into(), 7.into());
            for (key, value) in entries {
                dict.insert((*key).to_owned(), value.clone());
            }
            dict
        };
        // A document that says nothing has its image stretched and solid.
        let plain = read(&with(&[]));
        let shape = plain.as_shape().unwrap();
        assert_eq!(shape.image, Some(7));
        assert_eq!(shape.image_opacity, 1.0);
        assert_eq!(shape.image_sizing, ImageSizing::Stretched);

        // As the current OmniGraffle writes a stretched image.
        let stretched = with(&[
            ("ManualSizeImage", "NO".into()),
            ("StretchImage", true.into()),
            ("Opacity", Value::Real(0.25)),
        ]);
        let graphic = read(&stretched);
        let shape = graphic.as_shape().unwrap();
        assert_eq!(shape.image_sizing, ImageSizing::Stretched);
        assert_eq!(shape.image_opacity, 0.25);
        // Unchanged, every key goes back as it came.
        assert_eq!(graphic.write().dict, stretched);

        // What OmniGraffle made of each spelling it was shown.
        let manual = ("ManualSizeImage", Value::from("YES"));
        for (entries, sizing, scale) in [
            (
                vec![("TiledImage", Value::from(true))],
                ImageSizing::Tiled,
                None,
            ),
            (
                vec![("TiledImage", "YES".into()), ("StretchImage", false.into())],
                ImageSizing::Tiled,
                None,
            ),
            (
                vec![("TiledImage", true.into()), ("Scale", Value::Real(0.5))],
                ImageSizing::Tiled,
                Some((0.5, 0.5)),
            ),
            // A manual size with nothing beside it is no manual size.
            (vec![manual.clone()], ImageSizing::Stretched, None),
            // As OmniGraffle writes one at the image's own size: with no
            // scale. It reads that back as stretched, and so does Diagrand.
            (
                vec![manual.clone(), ("StretchImage", true.into())],
                ImageSizing::Stretched,
                None,
            ),
            (
                vec![
                    manual.clone(),
                    ("StretchImage", true.into()),
                    ("Offset", "{0.25, 0.25}".into()),
                ],
                ImageSizing::Manual,
                None,
            ),
            (
                vec![manual.clone(), ("Crop", "{{5, 5}, {20, 10}}".into())],
                ImageSizing::Stretched,
                None,
            ),
            // As OmniGraffle writes one: with `StretchImage` true.
            (
                vec![
                    manual.clone(),
                    ("Scale", Value::Real(2.0)),
                    ("StretchImage", true.into()),
                ],
                ImageSizing::Manual,
                Some((2.0, 2.0)),
            ),
            (
                vec![
                    manual.clone(),
                    ("Scale", Value::Real(2.0)),
                    ("ScaleY", Value::Real(1.0)),
                ],
                ImageSizing::Manual,
                Some((2.0, 1.0)),
            ),
            (
                vec![manual.clone(), ("Offset", "{10, 5}".into())],
                ImageSizing::Manual,
                None,
            ),
            (
                vec![manual.clone(), ("Scale", Value::Real(-1.0))],
                ImageSizing::Manual,
                None,
            ),
            // Not keys at all.
            (
                vec![("ImageSizing", 0.into())],
                ImageSizing::Stretched,
                None,
            ),
            (
                vec![("ImageSizing", 2.into())],
                ImageSizing::Stretched,
                None,
            ),
        ] {
            let graphic = read(&with(&entries));
            let shape = graphic.as_shape().unwrap();
            assert_eq!(shape.image_sizing, sizing, "{entries:?}");
            assert_eq!(shape.image_scale, scale, "{entries:?}");
            // None of it is touched on the way back out.
            assert_eq!(graphic.write().dict, with(&entries), "{entries:?}");
        }
        let moved = read(&with(&[manual, ("Offset", "{10, 5}".into())]));
        assert_eq!(
            moved.as_shape().unwrap().image_offset,
            Some(Point::new(10.0, 5.0))
        );

        // A change of opacity reaches the file, and going back to solid
        // takes the key away again.
        let mut graphic = read(&stretched);
        if let GraphicKind::Shape(shape) = &mut graphic.kind {
            shape.image_opacity = 0.5;
        }
        let written = graphic.write().dict;
        assert_eq!(written.get("Opacity"), Some(&Value::Real(0.5)));
        if let GraphicKind::Shape(shape) = &mut graphic.kind {
            shape.image_opacity = 1.0;
        }
        assert!(!graphic.write().dict.contains_key("Opacity"));
    }

    #[test]
    fn reads_a_line() {
        let graphic = read(&line());
        let line = graphic.as_line().unwrap();
        assert_eq!(
            line.points,
            [Point::new(10.0, 20.0), Point::new(110.0, 20.5)]
        );
        assert_eq!(line.tail.as_ref().unwrap().target, 3);
        assert_eq!(line.tail.as_ref().unwrap().magnet, None);
        assert_eq!(line.head.as_ref().unwrap().target, 4);
        assert_eq!(line.head.as_ref().unwrap().magnet, Some(2));
        assert_eq!(
            graphic.style.stroke.head_arrow.as_deref(),
            Some("FilledArrow")
        );
        assert_eq!(graphic.bounds(), Some(Rect::new(10.0, 20.0, 100.0, 0.5)));
    }

    #[test]
    fn reads_a_group_back_to_front() {
        let graphic = read(&group());
        let ids: Vec<i64> = graphic.members().iter().map(|member| member.id).collect();
        assert_eq!(ids, [3, 7], "the file lists the front graphic first");
        assert_eq!(graphic.bounds(), Some(Rect::new(10.0, 20.0, 315.0, 305.0)));

        let mut seen = Vec::new();
        graphic.walk(0, &mut |graphic, depth| seen.push((graphic.id, depth)));
        assert_eq!(seen, [(9, 0), (3, 1), (7, 1)]);
    }

    #[test]
    fn unchanged_graphics_are_written_as_read() {
        for original in [circle(), line(), group()] {
            let written = read(&original).write();
            assert_eq!(written.dict, original);
            assert!(!written.changed);
        }
    }

    #[test]
    fn moving_a_shape_rewrites_only_its_bounds() {
        let mut graphic = read(&circle());
        let GraphicKind::Shape(shape) = &mut graphic.kind else {
            unreachable!()
        };
        shape.bounds.x += 10.5;

        let mut expected = circle();
        expected.insert("Bounds".into(), "{{185.5, 175}, {150, 150}}".into());
        assert_eq!(graphic.write().dict, expected);
    }

    #[test]
    fn editing_text_drops_the_stale_archive() {
        let mut graphic = read(&circle());
        let GraphicKind::Shape(shape) = &mut graphic.kind else {
            unreachable!()
        };
        shape.text.side_padding = 4.0;
        let text = graphic.write().dict["Text"]
            .as_dictionary()
            .unwrap()
            .clone();
        assert!(text.contains_key("RTFD"), "padding does not touch the text");

        let GraphicKind::Shape(shape) = &mut graphic.kind else {
            unreachable!()
        };
        shape.text.rtf = Some("{\\rtf1 Goodbye}".into());
        let text = graphic.write().dict["Text"]
            .as_dictionary()
            .unwrap()
            .clone();
        assert!(!text.contains_key("RTFD"));
        assert_eq!(text["Text"].as_string(), Some("{\\rtf1 Goodbye}"));
        assert_eq!(text["TextAlongPathGlyphAnchor"].as_string(), Some("center"));
    }

    #[test]
    fn a_route_worked_out_for_a_line_is_written_and_read_back() {
        let mut graphic = read(&line());
        let mut route = BezPath::new();
        route.move_to((10.0, 20.0));
        route.line_to((60.0, 20.0));
        route.curve_to((70.0, 20.0), (70.0, 30.0), (70.0, 40.5));
        route.quad_to((70.0, 50.0), (110.0, 50.0));
        route.close_path();
        if let GraphicKind::Line(line) = &mut graphic.kind {
            line.points[1] = Point::new(110.0, 50.0);
            line.set_route(route.clone());
            assert_eq!(line.route, RouteState::Computed);
        }
        let written = graphic.write().dict;
        let elements = written["LogicalPath"].as_dictionary().unwrap()["elements"]
            .as_array()
            .unwrap();
        let names: Vec<&str> = elements
            .iter()
            .map(|element| {
                element.as_dictionary().unwrap()["element"]
                    .as_string()
                    .unwrap()
            })
            .collect();
        assert_eq!(names, ["MOVETO", "LINETO", "CURVETO", "CURVETO", "CLOSE"]);
        assert_eq!(
            elements[2].as_dictionary().unwrap()["point"].as_string(),
            Some("{70, 40.5}")
        );
        // Read back, it is the same path, but for the one curve the file
        // has no name for, which comes back as its equal of the next degree.
        let again = read(&written);
        let line = again.as_line().unwrap();
        assert_eq!(line.route, RouteState::AsRead);
        let read_back = line.stored_path.clone().unwrap();
        assert_eq!(read_back.elements().len(), route.elements().len());
        use kurbo::{ParamCurve as _, Shape as _};
        for (a, b) in read_back.segments().zip(route.segments()) {
            for t in [0.0, 0.3, 0.7, 1.0] {
                assert!((a.eval(t) - b.eval(t)).hypot() < 1e-9);
            }
        }
        assert!((read_back.area() - route.area()).abs() < 1e-9);
        // And a route that was dropped is not written, whatever the file had.
        let mut dropped = read(&written);
        if let GraphicKind::Line(line) = &mut dropped.kind {
            line.forget_route();
        }
        assert!(!dropped.write().dict.contains_key("LogicalPath"));
    }

    #[test]
    fn a_changed_line_loses_its_cached_path() {
        let mut restyled = read(&line());
        restyled.style.stroke.routing = Routing::Orthogonal;
        assert!(!restyled.write().dict.contains_key("LogicalPath"));

        let mut reconnected = read(&line());
        let GraphicKind::Line(path) = &mut reconnected.kind else {
            unreachable!()
        };
        path.head = None;
        let written = reconnected.write().dict;
        assert!(!written.contains_key("Head"));
        assert!(written.contains_key("Tail"));

        // Renaming a line does not move it, but any change is taken as a
        // reason to drop the cache; that errs on the safe side.
        let mut renamed = read(&line());
        renamed.name = Some("link".into());
        assert!(!renamed.write().dict.contains_key("LogicalPath"));
    }

    #[test]
    fn a_new_shape_is_written_in_full() {
        let mut graphic = Graphic::new(
            12,
            GraphicKind::Shape(Shape {
                bounds: Rect::new(0.0, 0.0, 80.0, 40.0),
                shape: "Diamond".into(),
                ..Shape::default()
            }),
        );
        graphic.name = Some("check".into());
        assert_eq!(
            graphic.write().dict,
            dict(&[
                ("Class", "ShapedGraphic".into()),
                ("ID", 12.into()),
                ("Name", "check".into()),
                ("Bounds", "{{0, 0}, {80, 40}}".into()),
                ("Shape", "Diamond".into()),
            ])
        );
    }

    #[test]
    fn a_new_line_and_group_are_written_in_full() {
        let line = Graphic::new(
            5,
            GraphicKind::Line(Line {
                points: vec![Point::new(0.0, 0.0), Point::new(50.0, 0.0)],
                tail: Some(Connection::to(1)),
                ..Line::default()
            }),
        );
        assert_eq!(
            line.write().dict,
            dict(&[
                ("Class", "LineGraphic".into()),
                ("ID", 5.into()),
                (
                    "Points",
                    Value::Array(vec!["{0, 0}".into(), "{50, 0}".into()])
                ),
                ("Tail", Value::Dictionary(dict(&[("ID", 1.into())]))),
            ])
        );

        let group = Graphic::new(
            6,
            GraphicKind::Group(Group {
                members: vec![Arc::new(line)],
                connects_as_one: true,
            }),
        );
        let written = group.write().dict;
        assert_eq!(written["GroupConnect"].as_string(), Some("YES"));
        assert_eq!(written["Graphics"].as_array().unwrap().len(), 1);
        let style = written["Style"].as_dictionary().unwrap();
        assert_eq!(style.len(), 3, "a group's style draws nothing");
    }

    #[test]
    fn unknown_classes_are_kept_and_reported() {
        let original = dict(&[
            ("Class", "PolygonGraphic".into()),
            ("ID", 2.into()),
            ("Sides", 7.into()),
            ("Graphics", Value::Array(vec![Value::Dictionary(circle())])),
        ]);
        let mut issues = Vec::new();
        let graphic = Graphic::read(&original, 0, &mut issues);
        assert_eq!(graphic.kind, GraphicKind::Other("PolygonGraphic".into()));
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, IssueKind::UnknownClass);
        assert_eq!(graphic.write().dict, original);
    }

    #[test]
    fn malformed_values_fall_back_without_being_lost() {
        let original = dict(&[
            ("Class", "ShapedGraphic".into()),
            ("ID", "eleven".into()),
            ("Bounds", "wide".into()),
            ("Style", "bold".into()),
            ("Rotation", Value::Real(f64::INFINITY)),
        ]);
        let graphic = read(&original);
        assert_eq!(graphic.id, 0);
        assert_eq!(graphic.rotation, 0.0);
        assert_eq!(graphic.as_shape().unwrap().bounds, Rect::default());
        assert_eq!(graphic.write().dict, original);
    }

    #[test]
    fn nesting_is_bounded() {
        let mut nested = circle();
        for id in 0..(MAX_NESTING as i64 + 5) {
            nested = dict(&[
                ("Class", "Group".into()),
                ("ID", (100 + id).into()),
                ("Graphics", Value::Array(vec![Value::Dictionary(nested)])),
            ]);
        }
        let mut issues = Vec::new();
        let graphic = Graphic::read(&nested, 0, &mut issues);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, IssueKind::NestingTooDeep);

        let mut deepest = 0;
        graphic.walk(0, &mut |_, depth| deepest = deepest.max(depth));
        assert_eq!(deepest, MAX_NESTING);
        assert_eq!(
            graphic.write().dict,
            nested,
            "what was not read is still written"
        );
    }

    fn strings(values: &[&str]) -> Value {
        Value::Array(values.iter().map(|&value| value.into()).collect())
    }

    #[test]
    fn reads_what_an_outline_needs_and_writes_back_only_what_changes() {
        let mut original = circle();
        original.insert("Shape".into(), "Bezier".into());
        original.insert(
            "TextRelativeArea".into(),
            "{{0.10000000000000001, 0.15}, {0.8, 0.7}}".into(),
        );
        original.insert(
            "ShapeData".into(),
            Value::Dictionary(dict(&[
                (
                    "UnitPoints",
                    strings(&["{-0.5, 0}", "{-0.5, 0}", "{0.5, 0}", "{0.5, 0}", "{0.5, 0}"]),
                ),
                ("open", true.into()),
                ("SomethingNew", 7.into()),
            ])),
        );
        let graphic = Graphic::read(&original, 0, &mut Vec::new());
        let shape = graphic.as_shape().unwrap();
        assert_eq!(shape.data.unit_points.len(), 5);
        assert_eq!(shape.data.unit_points[2], Point::new(0.5, 0.0));
        assert!(shape.data.open);
        assert_eq!(shape.text_area, Some(Rect::new(0.1, 0.15, 0.8, 0.7)));
        assert_eq!(graphic.write().dict, original);

        // Closing the outline changes one key and keeps the one Diagrand
        // does not know.
        let mut closed = graphic.clone();
        if let GraphicKind::Shape(shape) = &mut closed.kind {
            shape.data.open = false;
        }
        let written = closed.write().dict;
        let data = written["ShapeData"].as_dictionary().unwrap();
        assert!(!data.contains_key("open"));
        assert_eq!(data["SomethingNew"], Value::from(7));
        assert_eq!(
            data["UnitPoints"],
            original["ShapeData"].as_dictionary().unwrap()["UnitPoints"]
        );
        assert_eq!(written["TextRelativeArea"], original["TextRelativeArea"]);
    }

    #[test]
    fn a_shape_with_no_shape_data_gains_none() {
        let original = circle();
        let graphic = Graphic::read(&original, 0, &mut Vec::new());
        assert_eq!(
            graphic.as_shape().unwrap().data,
            ShapeData::with_source(Source::Absent)
        );
        assert!(!graphic.write().dict.contains_key("ShapeData"));

        let mut star = graphic.clone();
        if let GraphicKind::Shape(shape) = &mut star.kind {
            shape.data.star_points = Some(7);
        }
        let written = star.write().dict;
        assert_eq!(
            written["ShapeData"],
            Value::Dictionary(dict(&[("starPoints", 7.into())]))
        );
    }

    #[test]
    fn reads_the_handles_and_the_saved_route_of_a_line() {
        let mut original = line();
        original.insert("ControlPoints".into(), strings(&["{10, 0}", "{-10, 5}"]));
        let element = |kind: &str, points: &[(&str, &str)]| {
            let mut entries = vec![("element", Value::from(kind))];
            entries.extend(points.iter().map(|&(key, point)| (key, Value::from(point))));
            Value::Dictionary(dict(&entries))
        };
        original.insert(
            "LogicalPath".into(),
            Value::Dictionary(dict(&[(
                "elements",
                Value::Array(vec![
                    element("MOVETO", &[("point", "{10, 20}")]),
                    element(
                        "CURVETO",
                        &[
                            ("control1", "{20, 20}"),
                            ("control2", "{100, 25.5}"),
                            ("point", "{110, 20.5}"),
                        ],
                    ),
                ]),
            )])),
        );
        let graphic = Graphic::read(&original, 0, &mut Vec::new());
        let line = graphic.as_line().unwrap();
        assert_eq!(
            line.control_points,
            [Point::new(10.0, 0.0), Point::new(-10.0, 5.0)]
        );
        let route = line.stored_path.as_ref().unwrap();
        assert_eq!(route.elements().len(), 2);
        assert_eq!(graphic.write().dict, original);

        // A route with a piece Diagrand cannot read is not half used.
        let mut odd = original.clone();
        odd.insert(
            "LogicalPath".into(),
            Value::Dictionary(dict(&[(
                "elements",
                Value::Array(vec![
                    element("MOVETO", &[("point", "{10, 20}")]),
                    element("ARCTO", &[("point", "{110, 20.5}")]),
                ]),
            )])),
        );
        let graphic = Graphic::read(&odd, 0, &mut Vec::new());
        assert_eq!(graphic.as_line().unwrap().stored_path, None);
        assert_eq!(graphic.write().dict, odd);
    }
}
