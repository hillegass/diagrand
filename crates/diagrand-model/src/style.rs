//! Fill, stroke and shadow: the `Style` dictionary of a graphic.
//!
//! The file writes style sparsely: a key appears only when its value is not
//! the default, and all three parts draw unless they say otherwise. Fields here
//! always hold a value, except colors: a color is `None` when the file states
//! none, and `effective_color` supplies the default.
//!
//! The defaults were confirmed by OmniGraffle itself. It does not write a
//! value equal to the default, so a document stating candidates was opened and
//! saved in it, and the values it dropped are the ones used here
//! (`corpus/probes/`).

use diagrand_format::plist_io::Dictionary;

use crate::color::Color;
use crate::geometry::{Point, Vec2};
use crate::raw::{self, Fields, Node, Source, Written};

/// The style of one graphic.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub fill: Fill,
    pub stroke: Stroke,
    pub shadow: Shadow,
    source: Source,
}

impl Default for Style {
    fn default() -> Self {
        Self::with_source(Source::New)
    }
}

impl Node for Style {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            fill: Fill::parse_optional(raw::dictionary(dict, "fill")),
            stroke: Stroke::parse_optional(raw::dictionary(dict, "stroke")),
            shadow: Shadow::parse_optional(raw::dictionary(dict, "shadow")),
            source: Source::read(dict, |key, value| {
                matches!(key, "fill" | "stroke" | "shadow") && value.as_dictionary().is_some()
            }),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl Style {
    pub(crate) fn forget_source(&mut self) {
        self.source = Source::New;
        self.fill.source = Source::New;
        self.stroke.source = Source::New;
        self.shadow.source = Source::New;
        let colors = [
            &mut self.fill.color,
            &mut self.fill.gradient_color,
            &mut self.fill.middle_color,
            &mut self.stroke.color,
            &mut self.stroke.gap_color,
            &mut self.shadow.color,
        ];
        for color in colors.into_iter().flatten() {
            color.forget_source();
        }
    }

    pub(crate) fn write(&self) -> Option<Written> {
        // A style has no fields of its own, only its three parts.
        let mut written = raw::merge(&self.source, |_| Dictionary::new(), Dictionary::new());
        written.child("fill", self.fill.write());
        written.child("stroke", self.stroke.write());
        written.child("shadow", self.shadow.write());
        written.unless_empty(&self.source)
    }
}

/// How the inside of a shape is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FillKind {
    Solid,
    Linear,
    Radial,
    Stipple,
    Marker,
    /// A `FillType` Diagrand does not know.
    Other(i64),
}

impl FillKind {
    fn from_code(code: Option<i64>) -> Self {
        match code {
            None | Some(1) => Self::Solid,
            Some(2) => Self::Linear,
            Some(3) => Self::Radial,
            Some(4) => Self::Stipple,
            Some(7) => Self::Marker,
            Some(code) => Self::Other(code),
        }
    }

    fn code(self) -> Option<i64> {
        match self {
            Self::Solid => None,
            Self::Linear => Some(2),
            Self::Radial => Some(3),
            Self::Stipple => Some(4),
            Self::Marker => Some(7),
            Self::Other(code) => Some(code),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Linear => "linear",
            Self::Radial => "radial",
            Self::Stipple => "stipple",
            Self::Marker => "marker",
            Self::Other(_) => "other",
        }
    }
}

/// The fill of a shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub draws: bool,
    pub kind: FillKind,
    /// The fill color, or the first color of a gradient. `None` is the
    /// default, white.
    pub color: Option<Color>,
    /// The last color of a gradient.
    pub gradient_color: Option<Color>,
    /// The direction of a linear gradient, in degrees.
    pub gradient_angle: f64,
    /// The color between the two ends of a three-color gradient.
    pub middle_color: Option<Color>,
    /// Where between the ends the gradient is halfway, from 0 to 1. `None`
    /// is the middle.
    pub middle_fraction: Option<f64>,
    /// The centre of a radial gradient, from -1 to 1 across the shape with
    /// `{0, 0}` its centre. `None` is the centre.
    pub gradient_center: Option<Point>,
    source: Source,
}

impl Default for Fill {
    fn default() -> Self {
        Self::with_source(Source::New)
    }
}

impl Node for Fill {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            draws: raw::flag(dict, "Draws").unwrap_or(true),
            kind: FillKind::from_code(raw::integer(dict, "FillType")),
            color: Color::read_key(dict, "Color"),
            gradient_color: Color::read_key(dict, "GradientColor"),
            // A linear gradient that states no angle runs from top to bottom.
            gradient_angle: raw::number(dict, "GradientAngle").unwrap_or(
                if raw::integer(dict, "FillType") == Some(2) {
                    90.0
                } else {
                    0.0
                },
            ),
            middle_color: Color::read_key(dict, "MiddleColor"),
            middle_fraction: raw::number(dict, "MiddleFraction"),
            gradient_center: raw::point(dict, "GradientCenter"),
            source: Source::read(dict, |key, value| {
                matches!(key, "Color" | "GradientColor" | "MiddleColor")
                    && Color::understands(value)
            }),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl Fill {
    /// The color the fill paints with, the default included: lent, not
    /// copied, where the fill has one, since a color copied brings the
    /// dictionary it was read from (every drawing asks this of every
    /// graphic).
    pub fn effective_color(&self) -> std::borrow::Cow<'_, Color> {
        match &self.color {
            Some(color) => std::borrow::Cow::Borrowed(color),
            None => std::borrow::Cow::Owned(Color::white()),
        }
    }

    fn canonical(&self) -> Dictionary {
        let mut fields = Fields::default();
        fields.yes_no_unless("Draws", self.draws, true);
        if let Some(code) = self.kind.code() {
            fields.integer("FillType", code);
        }
        if matches!(self.kind, FillKind::Linear | FillKind::Marker) {
            fields.real("GradientAngle", self.gradient_angle);
        } else {
            fields.real_unless("GradientAngle", self.gradient_angle, 0.0);
        }
        fields.optional_real("MiddleFraction", self.middle_fraction);
        if let Some(center) = self.gradient_center {
            fields.pair("GradientCenter", center.x, center.y);
        }
        fields.finish()
    }

    pub(crate) fn write(&self) -> Option<Written> {
        let mut written = raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        );
        written.child("Color", self.color.as_ref().and_then(Color::write));
        written.child(
            "GradientColor",
            self.gradient_color.as_ref().and_then(Color::write),
        );
        written.child(
            "MiddleColor",
            self.middle_color.as_ref().and_then(Color::write),
        );
        written.unless_empty(&self.source)
    }
}

/// How the end of a stroke is finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cap {
    Butt,
    Round,
    Square,
    Other(i64),
}

/// How two segments of a stroke meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Join {
    Miter,
    Round,
    Bevel,
    Other(i64),
}

/// How a line travels between its points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Routing {
    Straight,
    /// A smooth curve through the points.
    Curved,
    /// Horizontal and vertical segments only.
    Orthogonal,
    /// A curve with explicit control points.
    Bezier,
    /// A combination of `LineType` and `Bezier` Diagrand does not know.
    Other {
        line_type: i64,
        bezier: bool,
    },
}

impl Routing {
    fn from_keys(line_type: i64, bezier: bool) -> Self {
        match (line_type, bezier) {
            (0, false) => Self::Straight,
            (1, false) => Self::Curved,
            (2, false) => Self::Orthogonal,
            (1, true) => Self::Bezier,
            _ => Self::Other { line_type, bezier },
        }
    }

    fn keys(self) -> (i64, bool) {
        match self {
            Self::Straight => (0, false),
            Self::Curved => (1, false),
            Self::Orthogonal => (2, false),
            Self::Bezier => (1, true),
            Self::Other { line_type, bezier } => (line_type, bezier),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::Curved => "curved",
            Self::Orthogonal => "orthogonal",
            Self::Bezier => "bezier",
            Self::Other { .. } => "other",
        }
    }
}

/// The outline of a shape, or the stroke of a line.
///
/// The file keeps a line's routing and arrowheads in the same dictionary as
/// its stroke, and so does this struct. They mean nothing on a shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub draws: bool,
    /// `None` is the default, black.
    pub color: Option<Color>,
    pub width: f64,
    pub corner_radius: f64,
    pub cap: Cap,
    pub join: Join,
    /// The dash pattern, as an index into OmniGraffle's list. 0 is solid.
    pub pattern: i64,
    /// Drawn inside the outline.
    pub inner: bool,
    /// Drawn outside the outline.
    pub outer: bool,
    /// Drawn as if by hand.
    pub freehand: bool,
    /// For a double stroke, the share of the width that is the gap between
    /// the two lines. `None` for a single stroke.
    pub gap_ratio: Option<f64>,
    /// The color of that gap. `None` is the default, white.
    pub gap_color: Option<Color>,
    pub routing: Routing,
    /// The arrowhead at the last point, by name. `None` for no arrowhead.
    pub head_arrow: Option<String>,
    /// The arrowhead at the first point.
    pub tail_arrow: Option<String>,
    pub head_scale: f64,
    pub tail_scale: f64,
    source: Source,
}

impl Default for Stroke {
    fn default() -> Self {
        Self::with_source(Source::New)
    }
}

impl Node for Stroke {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            draws: raw::flag(dict, "Draws").unwrap_or(true),
            color: Color::read_key(dict, "Color"),
            width: raw::number(dict, "Width").unwrap_or(1.0),
            corner_radius: raw::number(dict, "CornerRadius").unwrap_or(0.0),
            cap: match raw::integer(dict, "Cap") {
                Some(0) => Cap::Butt,
                None | Some(1) => Cap::Round,
                Some(2) => Cap::Square,
                Some(code) => Cap::Other(code),
            },
            join: match raw::integer(dict, "Join") {
                Some(0) => Join::Miter,
                None | Some(1) => Join::Round,
                Some(2) => Join::Bevel,
                Some(code) => Join::Other(code),
            },
            pattern: raw::integer(dict, "Pattern").unwrap_or(0),
            inner: raw::flag(dict, "Inner").unwrap_or(false),
            outer: raw::flag(dict, "Outer").unwrap_or(false),
            freehand: raw::flag(dict, "FreeHand").unwrap_or(false),
            gap_ratio: raw::number(dict, "GapRatio"),
            gap_color: Color::read_key(dict, "GapColor"),
            routing: Routing::from_keys(
                raw::integer(dict, "LineType").unwrap_or(0),
                raw::flag(dict, "Bezier").unwrap_or(false),
            ),
            head_arrow: arrow(dict, "HeadArrow"),
            tail_arrow: arrow(dict, "TailArrow"),
            head_scale: raw::number(dict, "HeadScale").unwrap_or(1.0),
            tail_scale: raw::number(dict, "TailScale").unwrap_or(1.0),
            source: Source::read(dict, |key, value| {
                matches!(key, "Color" | "GapColor") && Color::understands(value)
            }),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

/// Reads an arrowhead name. `"0"` and an empty name both mean no arrowhead;
/// old files number their arrowheads instead of naming them.
fn arrow(dict: &Dictionary, key: &str) -> Option<String> {
    let name = match dict.get(key)? {
        value if value.as_string().is_some() => value.as_string()?.to_owned(),
        value => raw::as_integer(value)?.to_string(),
    };
    (!name.is_empty() && name != "0").then_some(name)
}

impl Stroke {
    /// The color the stroke paints with, the default included: lent, not
    /// copied, where the stroke has one, since a color copied brings the
    /// dictionary it was read from (every drawing asks this of every
    /// graphic).
    pub fn effective_color(&self) -> std::borrow::Cow<'_, Color> {
        match &self.color {
            Some(color) => std::borrow::Cow::Borrowed(color),
            None => std::borrow::Cow::Owned(Color::black()),
        }
    }

    fn canonical(&self) -> Dictionary {
        let mut fields = Fields::default();
        fields.yes_no_unless("Draws", self.draws, true);
        fields.real_unless("Width", self.width, 1.0);
        fields.real_unless("CornerRadius", self.corner_radius, 0.0);
        fields.integer_unless(
            "Cap",
            match self.cap {
                Cap::Butt => 0,
                Cap::Round => 1,
                Cap::Square => 2,
                Cap::Other(code) => code,
            },
            1,
        );
        fields.integer_unless(
            "Join",
            match self.join {
                Join::Miter => 0,
                Join::Round => 1,
                Join::Bevel => 2,
                Join::Other(code) => code,
            },
            1,
        );
        fields.integer_unless("Pattern", self.pattern, 0);
        fields.boolean_if_set("Inner", self.inner);
        fields.boolean_if_set("Outer", self.outer);
        fields.boolean_if_set("FreeHand", self.freehand);
        fields.optional_real("GapRatio", self.gap_ratio);
        let (line_type, bezier) = self.routing.keys();
        fields.integer_unless("LineType", line_type, 0);
        fields.boolean_if_set("Bezier", bezier);
        fields.optional_string("HeadArrow", self.head_arrow.as_deref());
        fields.optional_string("TailArrow", self.tail_arrow.as_deref());
        fields.real_unless("HeadScale", self.head_scale, 1.0);
        fields.real_unless("TailScale", self.tail_scale, 1.0);
        fields.finish()
    }

    pub(crate) fn write(&self) -> Option<Written> {
        let mut written = raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        );
        written.child("Color", self.color.as_ref().and_then(Color::write));
        written.child("GapColor", self.gap_color.as_ref().and_then(Color::write));
        written.unless_empty(&self.source)
    }
}

/// The shadow a graphic casts.
#[derive(Debug, Clone, PartialEq)]
pub struct Shadow {
    pub draws: bool,
    /// `None` is the default, black at half strength.
    pub color: Option<Color>,
    /// How far the shadow is displaced, in points. Two points down by default.
    pub offset: Vec2,
    /// The blur radius. Three points by default.
    pub blur: f64,
    /// Drawn directly beneath this graphic, instead of beneath everything on
    /// its layer.
    pub beneath: bool,
    source: Source,
}

impl Default for Shadow {
    fn default() -> Self {
        Self::with_source(Source::New)
    }
}

impl Node for Shadow {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            draws: raw::flag(dict, "Draws").unwrap_or(true),
            color: Color::read_key(dict, "Color"),
            offset: raw::point(dict, "ShadowVector")
                .map_or(Self::DEFAULT_OFFSET, |point| point.to_vec2()),
            blur: raw::number(dict, "Fuzziness").unwrap_or(Self::DEFAULT_BLUR),
            beneath: raw::flag(dict, "Beneath").unwrap_or(false),
            source: Source::read(dict, |key, value| {
                key == "Color" && Color::understands(value)
            }),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl Shadow {
    pub const DEFAULT_OFFSET: Vec2 = Vec2::new(0.0, 2.0);
    pub const DEFAULT_BLUR: f64 = 3.0;

    /// The color the shadow is cast in, the default included.
    pub fn effective_color(&self) -> Color {
        self.color.clone().unwrap_or_else(|| {
            let mut color = Color::black();
            color.alpha = 0.5;
            color
        })
    }

    fn canonical(&self) -> Dictionary {
        let mut fields = Fields::default();
        fields.yes_no_unless("Draws", self.draws, true);
        if self.offset != Self::DEFAULT_OFFSET {
            fields.pair("ShadowVector", self.offset.x, self.offset.y);
        }
        fields.real_unless("Fuzziness", self.blur, Self::DEFAULT_BLUR);
        fields.yes_no_unless("Beneath", self.beneath, false);
        fields.finish()
    }

    pub(crate) fn write(&self) -> Option<Written> {
        let mut written = raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        );
        written.child("Color", self.color.as_ref().and_then(Color::write));
        written.unless_empty(&self.source)
    }
}

impl Style {
    /// A style in which nothing draws: what OmniGraffle gives a group.
    pub fn invisible() -> Self {
        let mut style = Self::default();
        style.fill.draws = false;
        style.stroke.draws = false;
        style.shadow.draws = false;
        style
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diagrand_format::plist_io::Value;

    fn dict(entries: &[(&str, Value)]) -> Dictionary {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    fn color(r: f64, g: f64, b: f64) -> Value {
        Value::Dictionary(dict(&[
            ("r", Value::Real(r)),
            ("g", Value::Real(g)),
            ("b", Value::Real(b)),
            ("space", "srgb".into()),
        ]))
    }

    /// A typical style as OmniGraffle writes it for a connecting line.
    fn line_style() -> Dictionary {
        dict(&[
            (
                "stroke",
                Value::Dictionary(dict(&[
                    ("Color", color(0.2, 0.4, 0.6)),
                    ("HeadArrow", "FilledArrow".into()),
                    ("TailArrow", "0".into()),
                    ("Legacy", true.into()),
                    ("LineType", 1.into()),
                    ("Width", Value::Real(2.0)),
                ])),
            ),
            ("shadow", Value::Dictionary(dict(&[("Draws", "NO".into())]))),
        ])
    }

    fn written(style: &Style) -> Dictionary {
        style.write().unwrap().dict
    }

    #[test]
    fn everything_draws_by_default() {
        let style = Style::parse(&Dictionary::new());
        assert!(style.fill.draws && style.stroke.draws && style.shadow.draws);
        assert_eq!(style.fill.kind, FillKind::Solid);
        assert_eq!(style.fill.effective_color().hex(), "#FFFFFF");
        assert_eq!(style.stroke.width, 1.0);
        assert_eq!(style.stroke.cap, Cap::Round);
        assert_eq!(style.stroke.join, Join::Round);
        assert_eq!(style.stroke.routing, Routing::Straight);
        assert_eq!(style.stroke.effective_color().hex(), "#000000");
        assert_eq!(style.shadow.offset, Vec2::new(0.0, 2.0));
        assert_eq!(style.shadow.blur, 3.0);
        assert_eq!(style.shadow.effective_color().hex(), "#00000080");
    }

    #[test]
    fn a_shadow_states_only_what_is_not_the_default() {
        let original = dict(&[(
            "shadow",
            Value::Dictionary(dict(&[
                ("Fuzziness", Value::Real(8.0)),
                ("ShadowVector", "{3, 3}".into()),
            ])),
        )]);
        let mut style = Style::parse(&original);
        assert_eq!(style.shadow.blur, 8.0);
        assert_eq!(style.shadow.offset, Vec2::new(3.0, 3.0));
        assert_eq!(written(&style), original);

        style.shadow.blur = Shadow::DEFAULT_BLUR;
        style.shadow.offset = Vec2::new(0.0, 6.0);
        assert_eq!(
            written(&style),
            dict(&[(
                "shadow",
                Value::Dictionary(dict(&[("ShadowVector", "{0, 6}".into())])),
            )])
        );
    }

    #[test]
    fn reads_a_line_style() {
        let style = Style::parse(&line_style());
        assert_eq!(style.stroke.width, 2.0);
        assert_eq!(style.stroke.routing, Routing::Curved);
        assert_eq!(style.stroke.head_arrow.as_deref(), Some("FilledArrow"));
        assert_eq!(style.stroke.tail_arrow, None);
        assert_eq!(style.stroke.effective_color().hex(), "#336699");
        assert!(!style.shadow.draws);
    }

    #[test]
    fn an_unchanged_style_is_written_as_read() {
        let style = Style::parse(&line_style());
        let result = style.write().unwrap();
        assert_eq!(result.dict, line_style());
        assert!(!result.changed);
    }

    #[test]
    fn an_edit_touches_only_what_it_changes() {
        let mut style = Style::parse(&line_style());
        style.stroke.routing = Routing::Orthogonal;
        style.stroke.width = 1.0;
        style.stroke.tail_arrow = Some("Ball".into());
        style.fill.draws = false;

        let result = style.write().unwrap();
        assert!(result.changed);
        let mut expected = line_style();
        let stroke = expected["stroke"].as_dictionary_mut().unwrap();
        stroke.insert("LineType".into(), 2.into());
        stroke.insert("TailArrow".into(), "Ball".into());
        stroke.remove("Width");
        expected.insert(
            "fill".into(),
            Value::Dictionary(dict(&[("Draws", "NO".into())])),
        );
        assert_eq!(result.dict, expected);
    }

    #[test]
    fn a_default_style_writes_nothing_at_all() {
        assert!(Style::default().write().is_none());
        assert_eq!(
            written(&Style::invisible()),
            dict(&[
                ("fill", Value::Dictionary(dict(&[("Draws", "NO".into())]))),
                ("stroke", Value::Dictionary(dict(&[("Draws", "NO".into())]))),
                ("shadow", Value::Dictionary(dict(&[("Draws", "NO".into())]))),
            ])
        );
    }

    #[test]
    fn removing_a_color_removes_its_key() {
        let mut style = Style::parse(&line_style());
        style.stroke.color = None;
        assert!(
            !written(&style)["stroke"]
                .as_dictionary()
                .unwrap()
                .contains_key("Color")
        );
    }

    #[test]
    fn unknown_codes_survive_and_can_be_replaced() {
        let original = dict(&[(
            "stroke",
            Value::Dictionary(dict(&[
                ("LineType", 9.into()),
                ("Bezier", true.into()),
                ("Cap", 5.into()),
            ])),
        )]);
        let mut style = Style::parse(&original);
        assert_eq!(
            style.stroke.routing,
            Routing::Other {
                line_type: 9,
                bezier: true
            }
        );
        assert_eq!(style.stroke.cap, Cap::Other(5));
        assert_eq!(written(&style), original);

        style.stroke.routing = Routing::Straight;
        style.stroke.cap = Cap::Round;
        assert_eq!(
            written(&style),
            dict(&[("stroke", Value::Dictionary(Dictionary::new()))])
        );
    }

    #[test]
    fn a_pattern_color_is_kept_until_replaced() {
        let pattern = Value::Dictionary(dict(&[("tiff", Value::Data(vec![1, 2, 3]))]));
        let original = dict(&[("fill", Value::Dictionary(dict(&[("Color", pattern)])))]);
        let mut style = Style::parse(&original);
        assert_eq!(style.fill.color, None);
        assert_eq!(written(&style), original);

        style.fill.color = Some(Color::srgb(1.0, 0.0, 0.0));
        let fill = written(&style)["fill"].as_dictionary().unwrap().clone();
        assert_eq!(fill["Color"], color(1.0, 0.0, 0.0));
    }

    #[test]
    fn gradients_state_their_angle() {
        let fill = Fill {
            kind: FillKind::Linear,
            gradient_color: Some(Color::black()),
            ..Fill::default()
        };
        let written = fill.write().unwrap().dict;
        assert_eq!(written["FillType"], 2.into());
        assert_eq!(written["GradientAngle"], Value::Real(0.0));
        assert!(written.contains_key("GradientColor"));
    }

    #[test]
    fn a_linear_gradient_with_no_angle_runs_downward() {
        // OmniGraffle drew such a fill from top to bottom, and wrote the
        // angle in as 90 when it saved.
        let unstated = dict(&[("FillType", 2.into())]);
        let fill = Fill::parse(&unstated);
        assert_eq!(fill.gradient_angle, 90.0);
        assert_eq!(fill.write().unwrap().dict, unstated);
        assert_eq!(
            Fill::parse(&dict(&[("FillType", 3.into())])).gradient_angle,
            0.0
        );
    }

    #[test]
    fn a_double_stroke_keeps_the_color_of_its_gap() {
        let original = dict(&[
            ("GapRatio", Value::Real(0.5)),
            ("GapColor", color(1.0, 1.0, 0.0)),
            ("Width", Value::Real(8.0)),
        ]);
        let mut stroke = Stroke::parse(&original);
        assert_eq!(stroke.gap_ratio, Some(0.5));
        assert!(
            stroke
                .gap_color
                .as_ref()
                .unwrap()
                .same(&Color::srgb(1.0, 1.0, 0.0))
        );
        assert_eq!(stroke.write().unwrap().dict, original);
        stroke.gap_color = None;
        assert!(!stroke.write().unwrap().dict.contains_key("GapColor"));
    }
}
