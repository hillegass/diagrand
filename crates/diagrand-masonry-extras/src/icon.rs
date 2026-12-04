//! An icon: a small picture made of a few paths, in one color.
//!
//! The picture is a [`Glyph`]: paths to be stroked and paths to be filled,
//! drawn on a square grid and written as the path data SVG uses, so that
//! one can be drawn in any drawing program and pasted in. The widget
//! scales it to whatever size it is given and paints it in whatever color
//! it is told, which is what lets one drawing serve on a light button, on
//! a dark one and at any size.
//!
//! An icon says what it is to whoever cannot see it
//! ([`Icon::with_description`]).

use std::sync::Arc;

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesRef, RegisterCtx,
    Widget, WidgetMut,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, BezPath, Cap, Join, Rect, Size, Stroke};
use masonry::layout::{LenReq, Length};
use masonry::peniko::Color;

/// A picture for an icon: what is stroked and what is filled, on a square
/// grid so many units across, in the color it is painted with; and under
/// those, parts in colors of their own, for a small picture of something
/// that has colors (a sample of a style in a list of them).
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    grid: f64,
    weight: f64,
    strokes: Vec<BezPath>,
    fills: Vec<BezPath>,
    colored: Vec<Colored>,
}

/// A part of a glyph in colors of its own: filled, then stroked, with
/// either left out.
#[derive(Debug, Clone, PartialEq)]
struct Colored {
    path: BezPath,
    fill: Option<Color>,
    /// The color and how thick, in units of the grid.
    stroke: Option<(Color, f64)>,
}

/// Paints a glyph in one color, as large as fits in the middle of `area`.
pub(crate) fn paint_glyph(painter: &mut Painter<'_>, glyph: &Glyph, area: Rect, color: Color) {
    let side = area.width().min(area.height());
    let scale = side / glyph.grid;
    let place = Affine::translate((
        area.x0 + (area.width() - side) / 2.0,
        area.y0 + (area.height() - side) / 2.0,
    )) * Affine::scale(scale);
    for part in &glyph.colored {
        let path = place * part.path.clone();
        if let Some(fill) = part.fill {
            painter.fill(&path, fill).draw();
        }
        if let Some((stroke, width)) = part.stroke {
            painter
                .stroke(&path, &Stroke::new(width * scale), stroke)
                .draw();
        }
    }
    for path in &glyph.fills {
        painter.fill(&(place * path.clone()), color).draw();
    }
    let line = Stroke::new(glyph.weight * scale)
        .with_caps(Cap::Round)
        .with_join(Join::Round);
    for path in &glyph.strokes {
        painter.stroke(&(place * path.clone()), &line, color).draw();
    }
}

impl Glyph {
    /// A picture with nothing in it yet, on a grid of so many units each
    /// way: 24 is what most sets of icons are drawn on. Lines are a unit
    /// and three quarters thick until told otherwise.
    pub fn new(grid: f64) -> Self {
        Self {
            grid: if grid.is_finite() && grid > 0.0 {
                grid
            } else {
                24.0
            },
            weight: 1.75,
            strokes: Vec::new(),
            fills: Vec::new(),
            colored: Vec::new(),
        }
    }

    /// How thick its lines are, in units of its grid.
    pub fn weight(mut self, weight: f64) -> Self {
        self.weight = weight;
        self
    }

    /// Adds a path to be drawn as a line, with round ends and corners, in
    /// SVG's path data: `M4 12h16`. Data that cannot be read adds nothing.
    pub fn stroke(mut self, data: &str) -> Self {
        self.strokes.extend(BezPath::from_svg(data).ok());
        self
    }

    /// Adds a path to be filled.
    pub fn fill(mut self, data: &str) -> Self {
        self.fills.extend(BezPath::from_svg(data).ok());
        self
    }

    /// Adds a path in colors of its own, whatever color the glyph is
    /// painted in: filled with `fill`, then stroked with `stroke`, a color
    /// and how thick in units of the grid. Such parts are painted first,
    /// in the order they were added.
    pub fn colored(
        mut self,
        path: BezPath,
        fill: Option<Color>,
        stroke: Option<(Color, f64)>,
    ) -> Self {
        self.colored.push(Colored { path, fill, stroke });
        self
    }

    /// How many paths it has, of every kind.
    pub fn len(&self) -> usize {
        self.strokes.len() + self.fills.len() + self.colored.len()
    }

    /// Whether there is nothing in it.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// How large an icon is when nothing says, in pixels each way.
const SIZE: f64 = 18.0;

/// A widget that shows a [`Glyph`], in one color, at one size.
pub struct Icon {
    glyph: Arc<Glyph>,
    color: Color,
    side: f64,
    description: String,
    size: Size,
}

impl Icon {
    /// The glyph, in a color, 18 pixels each way.
    pub fn new(glyph: Arc<Glyph>, color: Color) -> Self {
        Self {
            glyph,
            color,
            side: SIZE,
            description: String::new(),
            size: Size::ZERO,
        }
    }

    /// The same at another size, in pixels each way.
    pub fn with_side(mut self, side: f64) -> Self {
        self.side = side;
        self
    }

    /// What the icon stands for, in words, for whoever cannot see it: an
    /// icon on a button is the only name the button has.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// What the icon stands for, in words.
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Shows another picture.
    pub fn set_glyph(this: &mut WidgetMut<'_, Self>, glyph: Arc<Glyph>) {
        this.widget.glyph = glyph;
        this.ctx.request_paint_only();
    }

    /// Paints it in another color.
    pub fn set_color(this: &mut WidgetMut<'_, Self>, color: Color) {
        this.widget.color = color;
        this.ctx.request_paint_only();
    }

    /// Changes what it says it is.
    pub fn set_description(this: &mut WidgetMut<'_, Self>, description: String) {
        this.widget.description = description;
        this.ctx.request_accessibility_update();
    }

    /// Makes it another size.
    pub fn set_side(this: &mut WidgetMut<'_, Self>, side: f64) {
        this.widget.side = side;
        this.ctx.request_layout();
    }
}

impl Widget for Icon {
    type Action = NoAction;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        _axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        Length::const_px(self.side)
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.size = size;
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        paint_glyph(painter, &self.glyph, self.size.to_rect(), self.color);
    }

    fn accessibility_role(&self) -> Role {
        Role::Image
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if !self.description.is_empty() {
            node.set_label(self.description.clone());
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use masonry::core::{NewWidget, WidgetTag};
    use masonry::theme::default_property_set;
    use masonry_testing::{TestHarness, TestHarnessParams};

    fn plus() -> Arc<Glyph> {
        Arc::new(
            Glyph::new(24.0)
                .weight(2.0)
                .stroke("M12 4v16")
                .stroke("M4 12h16"),
        )
    }

    #[test]
    fn a_glyph_is_read_from_path_data_and_what_cannot_be_read_adds_nothing() {
        let glyph = Glyph::new(24.0)
            .stroke("M4 12h16")
            .fill("M12 2a10 10 0 1 0 0 20a10 10 0 0 0 0-20z")
            .stroke("this is not a path")
            .fill("");
        assert_eq!(glyph.len(), 3, "an empty path is a path; nonsense is not");
        assert!(!glyph.is_empty());
        assert!(Glyph::new(24.0).is_empty());
        // A grid of no size is taken to be the usual one.
        assert_eq!(Glyph::new(0.0), Glyph::new(24.0));
    }

    #[test]
    fn an_icon_is_painted_in_its_color_at_its_size() {
        let red = Color::from_rgb8(0xE0, 0x10, 0x10);
        let icon = Icon::new(plus(), red)
            .with_side(40.0)
            .with_description("Add");
        let tag = WidgetTag::named("icon");
        let mut harness = TestHarness::create_with(
            default_property_set(),
            NewWidget::new(icon).with_tag(tag),
            TestHarnessParams::default().with_size((40, 40)),
        );
        let picture = harness.render();
        let at = |x: u32, y: u32| picture.get_pixel(x, y).0;
        let is_red = |pixel: [u8; 4]| pixel[0] > 180 && pixel[1] < 80;
        // The two arms of the plus, and nothing in the corners.
        assert!(is_red(at(20, 20)), "{:?}", at(20, 20));
        assert!(is_red(at(20, 8)) && is_red(at(32, 20)));
        assert!(!is_red(at(4, 4)) && !is_red(at(35, 35)));
        // In another color, the same picture.
        harness.edit_root_widget(|mut root| {
            Icon::set_color(&mut root, Color::from_rgb8(0x10, 0x10, 0xE0));
        });
        let picture = harness.render();
        let pixel = picture.get_pixel(20, 20).0;
        assert!(pixel[2] > 180 && pixel[0] < 80, "{pixel:?}");
        // And it says what it is.
        let node = harness.access_node(tag).unwrap();
        assert_eq!(node.label().as_deref(), Some("Add"));
    }
}
