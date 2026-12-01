//! From a canvas to a display list.
//!
//! The order of painting:
//!
//! 1. the canvas's own background;
//! 2. layers, back to front, leaving out the ones that are switched off;
//! 3. in a layer, first the shadows that fall beneath the whole layer, then
//!    the graphics back to front, groups opening into their members;
//! 4. for each graphic: its shadow if that falls just beneath it, then its
//!    fill, its stroke and its text.

use diagrat_geom::{Frame, outline, route};
use diagrat_model::{
    Canvas, CanvasSizing, Cap, Color, Fill, FillKind, Graphic, GraphicKind, Join, Rect, Shadow,
    Shape,
};
use kurbo::{Affine, Point, Shape as _, Stroke, Vec2};

use crate::display::{Brush, DisplayList, Item, Omissions, Rgba, Stop};
use crate::image::{Images, NoImages};
use crate::text::TextPainter;

/// What to include in a picture of a canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// Paint the canvas's background. Without it the picture is transparent
    /// wherever nothing is drawn.
    pub background: bool,
    /// Draw layers that are switched off as well.
    pub hidden_layers: bool,
    /// Draw text.
    pub text: bool,
    /// Draw the canvas's grid, if the canvas shows one. A grid is an aid to
    /// drawing and not part of the drawing, so it is for the screen and not
    /// for export.
    pub grid: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            background: true,
            hidden_layers: false,
            text: true,
            grid: false,
        }
    }
}

/// How much room is left around the graphics of a canvas that has no fixed
/// size, in points.
const MARGIN: f64 = 10.0;

/// The size of the picture of a canvas with nothing on it and no size.
const EMPTY_SIZE: f64 = 100.0;

/// Makes the display list of a canvas, leaving out the images in shapes.
pub fn build(canvas: &Canvas, options: &Options, text: &mut dyn TextPainter) -> DisplayList {
    build_with(canvas, options, text, &mut NoImages)
}

/// Makes the display list of a canvas, with the images its shapes show.
pub fn build_with(
    canvas: &Canvas,
    options: &Options,
    text: &mut dyn TextPainter,
    images: &mut dyn Images,
) -> DisplayList {
    let mut builder = Builder {
        canvas,
        options,
        text,
        images,
        items: Vec::new(),
        omissions: Omissions::default(),
    };
    let area = area(canvas, options);

    if options.background {
        let fill = canvas
            .background
            .as_ref()
            .map(|graphic| &graphic.style.fill);
        if fill.is_none_or(|fill| fill.draws) {
            let bounds = diagrat_model::Rect::new(area.x0, area.y0, area.width(), area.height());
            let brush = match fill {
                Some(fill) => fill_brush(fill, &bounds),
                None => Brush::Solid(Color::white().to_rgba8()),
            };
            builder.items.push(Item::Fill {
                path: area.to_path(0.1),
                brush,
                transform: Affine::IDENTITY,
            });
        }
    }

    let grid = if options.grid && canvas.grid.visible {
        grid_lines(canvas, area)
    } else {
        Vec::new()
    };
    if !canvas.grid.in_front {
        builder.items.extend(grid.iter().cloned());
    }

    // The model keeps layers front to back, as the sidebar lists them.
    for layer in canvas.layers.iter().rev() {
        if !layer.visible && !options.hidden_layers {
            continue;
        }
        for graphic in &layer.graphics {
            builder.layer_shadows(graphic);
        }
        for graphic in &layer.graphics {
            builder.graphic(graphic);
        }
    }

    if canvas.grid.in_front {
        builder.items.extend(grid);
    }

    DisplayList {
        area,
        items: builder.items,
        omissions: builder.omissions,
    }
}

/// The fewest points apart grid lines are drawn. A finer grid than this is
/// drawn at every second, fourth or eighth line, so that a canvas of any
/// size has a bounded number of them.
const FINEST_GRID: f64 = 2.0;

/// The lines of a canvas's grid over a region: the minor lines as one item
/// and the major lines as another.
fn grid_lines(canvas: &Canvas, area: kurbo::Rect) -> Vec<Item> {
    let Some(mut spacing) = canvas.grid.spacing.filter(|spacing| *spacing > 0.0) else {
        return Vec::new();
    };
    let major_every = canvas
        .grid
        .major_every
        .filter(|every| *every > 0)
        .unwrap_or(0) as f64;
    let major = spacing * major_every;
    while spacing < FINEST_GRID || area.width().max(area.height()) / spacing > 2000.0 {
        spacing *= 2.0;
    }
    let lines = |step: f64| -> kurbo::BezPath {
        let mut path = kurbo::BezPath::new();
        let mut x = (area.x0 / step).ceil() * step;
        while x <= area.x1 {
            path.move_to((x, area.y0));
            path.line_to((x, area.y1));
            x += step;
        }
        let mut y = (area.y0 / step).ceil() * step;
        while y <= area.y1 {
            path.move_to((area.x0, y));
            path.line_to((area.x1, y));
            y += step;
        }
        path
    };
    let item = |path: kurbo::BezPath, width: f64, alpha: u8| Item::Stroke {
        path,
        stroke: Stroke::new(width).with_caps(kurbo::Cap::Butt),
        brush: Brush::Solid([40, 80, 160, alpha]),
        transform: Affine::IDENTITY,
    };
    let mut items = vec![item(lines(spacing), 0.25, 60)];
    if canvas.grid.draws_major && major > spacing {
        items.push(item(lines(major), 0.5, 90));
    }
    items
}

/// The region of a canvas a picture of it shows: the canvas itself when its
/// size is fixed, and otherwise whatever is on it, with a little room.
fn area(canvas: &Canvas, options: &Options) -> kurbo::Rect {
    if let (CanvasSizing::Fixed, Some(size)) = (canvas.sizing, canvas.size)
        && size.width > 0.0
        && size.height > 0.0
    {
        return kurbo::Rect::new(0.0, 0.0, size.width, size.height);
    }
    let mut extent: Option<kurbo::Rect> = None;
    for layer in &canvas.layers {
        if !layer.visible && !options.hidden_layers {
            continue;
        }
        for graphic in &layer.graphics {
            graphic.walk(0, &mut |graphic, _| {
                if let Some(reach) = reach(graphic) {
                    extent = Some(extent.map_or(reach, |extent| extent.union(reach)));
                }
            });
        }
    }
    match extent {
        Some(extent) if extent.width().is_finite() && extent.height().is_finite() => {
            extent.inflate(MARGIN, MARGIN).expand()
        }
        _ => {
            let size = canvas
                .size
                .filter(|size| size.width > 0.0 && size.height > 0.0);
            match size {
                Some(size) => kurbo::Rect::new(0.0, 0.0, size.width, size.height),
                None => kurbo::Rect::new(0.0, 0.0, EMPTY_SIZE, EMPTY_SIZE),
            }
        }
    }
}

/// How far the paint of one graphic reaches: its frame, widened by its
/// stroke, its arrowheads and its shadow. Groups have none of their own.
fn reach(graphic: &Graphic) -> Option<kurbo::Rect> {
    if matches!(
        graphic.kind,
        GraphicKind::Group(_) | GraphicKind::Table(_) | GraphicKind::Other(_)
    ) {
        return None;
    }
    let extent: kurbo::Rect = Frame::of(graphic)?.extent().into();
    let stroke = &graphic.style.stroke;
    let mut spread = if stroke.draws {
        stroke.width / 2.0
    } else {
        0.0
    };
    if graphic.as_line().is_some() {
        // Room for the widest arrowhead at its largest.
        spread += 6.0 * stroke.width * stroke.head_scale.max(stroke.tail_scale).max(1.0);
    }
    let mut reach = extent.inflate(spread, spread);
    let shadow = &graphic.style.shadow;
    if shadow.draws {
        let blur = shadow_deviation(shadow) * 3.0;
        let cast = reach.inflate(blur, blur) + shadow.offset;
        reach = reach.union(cast);
    }
    Some(reach)
}

/// The standard deviation of a shadow's blur. The file gives the blur as a
/// radius, the distance over which the shadow fades out; a Gaussian has
/// faded by about two deviations.
fn shadow_deviation(shadow: &Shadow) -> f64 {
    (shadow.blur / 2.0).max(0.0)
}

struct Builder<'a> {
    canvas: &'a Canvas,
    options: &'a Options,
    text: &'a mut dyn TextPainter,
    images: &'a mut dyn Images,
    items: Vec<Item>,
    omissions: Omissions,
}

impl Builder<'_> {
    /// The shadows of a graphic, and of everything in it, that fall beneath
    /// the whole layer.
    fn layer_shadows(&mut self, graphic: &Graphic) {
        match &graphic.kind {
            GraphicKind::Group(group) | GraphicKind::Table(group) => {
                for member in &group.members {
                    self.layer_shadows(member);
                }
            }
            _ => {
                let shadow = &graphic.style.shadow;
                if shadow.draws && !shadow.beneath {
                    self.shadow(graphic);
                }
            }
        }
    }

    fn graphic(&mut self, graphic: &Graphic) {
        match &graphic.kind {
            GraphicKind::Group(group) | GraphicKind::Table(group) => {
                for member in &group.members {
                    self.graphic(member);
                }
            }
            GraphicKind::Shape(_) | GraphicKind::Line(_) => {
                let shadow = &graphic.style.shadow;
                if shadow.draws && shadow.beneath {
                    self.shadow(graphic);
                }
                self.body(graphic, false);
            }
            GraphicKind::Other(_) => {}
        }
    }

    /// Paints a graphic's shadow: the graphic itself, as a silhouette.
    fn shadow(&mut self, graphic: &Graphic) {
        let shadow = &graphic.style.shadow;
        let before = self.items.len();
        self.items.push(Item::PushShadow {
            color: shadow.effective_color().to_rgba8(),
            offset: shadow.offset,
            blur: shadow_deviation(shadow),
        });
        let pushed = self.items.len();
        self.body(graphic, true);
        if self.items.len() == pushed {
            // Nothing to cast a shadow.
            self.items.truncate(before);
        } else {
            self.items.push(Item::Pop);
        }
    }

    /// Paints a shape or a line. As a silhouette, for a shadow, text is left
    /// out where a fill would hide its shadow anyway.
    fn body(&mut self, graphic: &Graphic, silhouette: bool) {
        match &graphic.kind {
            GraphicKind::Shape(shape) => self.shape(graphic, shape, silhouette),
            GraphicKind::Line(_) => self.line(graphic, silhouette),
            _ => {}
        }
    }

    /// Where a label belongs, if the document cannot be trusted to say.
    ///
    /// A label's bounds are worked out from its line. OmniGraffle saves the
    /// answer, and with it the route it measured along; a line with no saved
    /// route is one diagrat made or changed, and its labels are placed here.
    fn label_bounds(&self, shape: &Shape) -> Option<Rect> {
        let label = shape.label_of.as_ref()?;
        let line = self.canvas.find(label.line)?;
        if line.as_line()?.stored_path.is_some() {
            return None;
        }
        let center = route(line, self.canvas)?.label_center(label.position, label.offset)?;
        Some(Rect::new(
            center.x - shape.bounds.width / 2.0,
            center.y - shape.bounds.height / 2.0,
            shape.bounds.width,
            shape.bounds.height,
        ))
    }

    fn shape(&mut self, graphic: &Graphic, shape: &Shape, silhouette: bool) {
        let moved;
        let shape = match self.label_bounds(shape) {
            Some(bounds) => {
                moved = Shape {
                    bounds,
                    ..shape.clone()
                };
                &moved
            }
            None => shape,
        };
        let frame = Frame {
            bounds: shape.bounds,
            rotation: graphic.rotation,
            flipped_horizontally: graphic.flipped_horizontally,
            flipped_vertically: graphic.flipped_vertically,
        };
        let style = &graphic.style;
        let transform = frame.to_canvas();
        let outline = outline(shape, style.stroke.corner_radius, Some(self.canvas));
        // A shadow paints the shape a second time; note its shortfalls once.
        if !silhouette {
            self.note_omissions(graphic, shape, outline.known);
        }

        if style.fill.draws {
            self.items.push(Item::Fill {
                path: outline.fill.clone(),
                brush: fill_brush(&style.fill, &shape.bounds),
                transform,
            });
        }

        if let Some(id) = shape.image {
            match self.images.image(id) {
                Some(image) => {
                    // An image fills the frame of its shape and shows through
                    // the outline.
                    let clipped = !outline.fill.elements().is_empty();
                    if clipped {
                        self.items.push(Item::PushClip {
                            path: outline.fill.clone(),
                            transform,
                        });
                    }
                    self.items.push(Item::Image {
                        image,
                        rect: shape.bounds.into(),
                        opacity: 1.0,
                        transform,
                    });
                    if clipped {
                        self.items.push(Item::Pop);
                    }
                }
                None if !silhouette => self.omissions.images.push(graphic.id),
                None => {}
            }
        }

        if style.stroke.draws && style.stroke.width > 0.0 {
            let brush = Brush::Solid(style.stroke.effective_color().to_rgba8());
            let mut stroke = stroke_style(&style.stroke);
            let closed = !outline.open && !outline.fill.elements().is_empty();
            if style.stroke.inner && closed {
                // A stroke inside the outline is one of twice the width with
                // its outer half cut away.
                stroke.width *= 2.0;
                self.items.push(Item::PushClip {
                    path: outline.fill.clone(),
                    transform,
                });
                self.items.push(Item::Stroke {
                    path: outline.stroke,
                    stroke,
                    brush,
                    transform,
                });
                self.items.push(Item::Pop);
            } else if style.stroke.outer && closed {
                // And one outside it is the same stroke with its inner half
                // cut away: clipped to everything but the outline.
                let reach = stroke.width * 2.0 + 10.0;
                stroke.width *= 2.0;
                self.items.push(Item::PushClip {
                    path: everything_but(&outline.fill, reach),
                    transform,
                });
                self.items.push(Item::Stroke {
                    path: outline.stroke,
                    stroke,
                    brush,
                    transform,
                });
                self.items.push(Item::Pop);
            } else if let Some(ratio) = style.stroke.gap_ratio {
                // A double stroke is a stroke with a band of the gap's
                // colour down its middle.
                let gap = Stroke {
                    width: stroke.width * ratio.clamp(0.0, 1.0),
                    ..stroke.clone()
                };
                let gap_color = style
                    .stroke
                    .gap_color
                    .as_ref()
                    .map_or([255, 255, 255, 255], Color::to_rgba8);
                self.items.push(Item::Stroke {
                    path: outline.stroke.clone(),
                    stroke,
                    brush,
                    transform,
                });
                self.items.push(Item::Stroke {
                    path: outline.stroke,
                    stroke: gap,
                    brush: Brush::Solid(gap_color),
                    transform,
                });
            } else {
                self.items.push(Item::Stroke {
                    path: outline.stroke,
                    stroke,
                    brush,
                    transform,
                });
            }
        }

        if self.options.text && !(silhouette && style.fill.draws) {
            let drawn =
                self.text
                    .paint(graphic, shape, &outline.text_area, &frame, &mut self.items);
            if !drawn && !silhouette && shape.text.rtf.is_some() {
                self.omissions.texts.push(graphic.id);
            }
        }
    }

    fn note_omissions(&mut self, graphic: &Graphic, shape: &Shape, known: bool) {
        let style = &graphic.style;
        if !known {
            self.omissions
                .unknown_shapes
                .push((graphic.id, shape.shape.clone()));
        }
        if style.fill.draws
            && !matches!(
                style.fill.kind,
                FillKind::Solid | FillKind::Linear | FillKind::Radial
            )
        {
            self.omissions.fills.push(graphic.id);
        }
        let stroke = &style.stroke;
        if stroke.draws && stroke.freehand {
            self.omissions.strokes.push(graphic.id);
        }
    }

    fn line(&mut self, graphic: &Graphic, silhouette: bool) {
        let stroke = &graphic.style.stroke;
        if !stroke.draws || stroke.width <= 0.0 {
            return;
        }
        if !silhouette && stroke.freehand {
            self.omissions.strokes.push(graphic.id);
        }
        let Some(routed) = route(graphic, self.canvas) else {
            return;
        };
        let brush = Brush::Solid(stroke.effective_color().to_rgba8());
        let style = stroke_style(stroke);
        if !routed.path.elements().is_empty() {
            self.items.push(Item::Stroke {
                path: routed.path,
                stroke: style.clone(),
                brush: brush.clone(),
                transform: Affine::IDENTITY,
            });
        }
        // An arrowhead is drawn solid even on a dashed line, with sharp
        // corners, and is stroked whether or not it is filled.
        let solid = Stroke {
            dash_pattern: Default::default(),
            dash_offset: 0.0,
            join: kurbo::Join::Miter,
            ..style
        };
        for arrow in [routed.tail_arrow, routed.head_arrow].into_iter().flatten() {
            if arrow.filled {
                self.items.push(Item::Fill {
                    path: arrow.path.clone(),
                    brush: brush.clone(),
                    transform: Affine::IDENTITY,
                });
            }
            self.items.push(Item::Stroke {
                path: arrow.path,
                stroke: solid.clone(),
                brush: brush.clone(),
                transform: Affine::IDENTITY,
            });
        }
    }
}

/// A path that covers everything near an outline except its inside: a large
/// rectangle with the outline cut out of it. `reach` is how far beyond the
/// outline it must cover.
fn everything_but(outline: &kurbo::BezPath, reach: f64) -> kurbo::BezPath {
    let around = outline.bounding_box().inflate(reach, reach);
    let mut path = around.to_path(0.1);
    // The cut-out must wind the other way from the rectangle around it.
    let hole = if outline.area().signum() == path.area().signum() {
        outline.reverse_subpaths()
    } else {
        outline.clone()
    };
    path.extend(hole);
    path
}

/// The brush a fill paints with, for a shape with these bounds.
fn fill_brush(fill: &Fill, bounds: &Rect) -> Brush {
    let first = fill.effective_color().to_rgba8();
    let last = fill
        .gradient_color
        .as_ref()
        .map_or([0, 0, 0, 255], Color::to_rgba8);
    let stops = || -> Vec<Stop> {
        let mut stops = vec![Stop {
            offset: 0.0,
            color: first,
        }];
        let middle = fill.middle_fraction.unwrap_or(0.5).clamp(0.0, 1.0) as f32;
        // The middle of a gradient can be moved toward one end. (A colour
        // given for the middle is not used by a two-colour gradient;
        // OmniGraffle drops it on saving.)
        if fill.middle_fraction.is_some() {
            stops.push(Stop {
                offset: middle,
                color: blend(first, last),
            });
        }
        stops.push(Stop {
            offset: 1.0,
            color: last,
        });
        stops
    };
    let center = bounds.center();
    match fill.kind {
        FillKind::Linear => {
            let angle = fill.gradient_angle.to_radians();
            let direction = Vec2::new(angle.cos(), angle.sin());
            // Far enough that the gradient just spans the bounds.
            let half = (bounds.width / 2.0 * direction.x).abs()
                + (bounds.height / 2.0 * direction.y).abs();
            Brush::Linear {
                from: center - direction * half,
                to: center + direction * half,
                stops: stops(),
            }
        }
        FillKind::Radial => {
            let offset = fill.gradient_center.unwrap_or(Point::ZERO);
            Brush::Radial {
                center: Point::new(
                    center.x + offset.x * bounds.width / 2.0,
                    center.y + offset.y * bounds.height / 2.0,
                ),
                radius: (bounds.width.max(bounds.height) / 2.0).max(1e-6),
                stops: stops(),
            }
        }
        // The fills made of marks are not drawn yet; their first colour
        // stands in for them.
        FillKind::Solid | FillKind::Stipple | FillKind::Marker | FillKind::Other(_) => {
            Brush::Solid(first)
        }
    }
}

fn blend(a: Rgba, b: Rgba) -> Rgba {
    let mut mixed = [0; 4];
    for index in 0..4 {
        mixed[index] = ((u16::from(a[index]) + u16::from(b[index])) / 2) as u8;
    }
    mixed
}

/// The lengths of the dashes and gaps of a dash pattern, by its number in
/// OmniGraffle's list. The scripting interface names each pattern after its
/// lengths (`Dash8on4off1on4off`), which is where these come from.
pub fn dash_pattern(index: i64) -> &'static [f64] {
    match index {
        1 => &[4.0, 4.0],
        2 => &[1.0, 4.0],
        3 => &[8.0, 4.0, 1.0, 4.0],
        4 => &[8.0, 5.0],
        5 => &[1.0, 5.0],
        6 => &[4.0, 9.0, 1.0, 5.0],
        7 => &[4.0, 9.0, 1.0, 5.0, 1.0, 5.0],
        8 => &[8.0, 5.0, 8.0, 5.0, 1.0, 5.0],
        9 => &[20.0, 5.0, 4.0, 5.0],
        10 => &[20.0, 5.0, 4.0, 5.0, 4.0, 5.0],
        11 => &[1.0, 3.0],
        12 => &[4.0, 3.0, 1.0, 3.0],
        13 => &[4.0, 3.0, 1.0, 3.0, 1.0, 3.0],
        14 => &[4.0, 3.0, 4.0, 3.0, 1.0, 3.0],
        15 => &[10.0, 3.0, 2.0, 3.0],
        16 => &[10.0, 3.0, 2.0, 3.0, 2.0, 3.0],
        17 => &[16.0, 9.0],
        18 => &[1.0, 9.0],
        19 => &[16.0, 9.0, 1.0, 9.0],
        20 => &[16.0, 9.0, 1.0, 9.0, 1.0, 9.0],
        21 => &[16.0, 9.0, 16.0, 9.0, 1.0, 9.0],
        22 => &[40.0, 9.0, 8.0, 9.0],
        23 => &[40.0, 9.0, 8.0, 9.0, 8.0, 9.0],
        24 => &[2.0, 2.0],
        _ => &[],
    }
}

/// How a stroke is drawn: its width, ends, corners and dashes.
fn stroke_style(stroke: &diagrat_model::Stroke) -> Stroke {
    let cap = match stroke.cap {
        Cap::Butt => kurbo::Cap::Butt,
        Cap::Square => kurbo::Cap::Square,
        Cap::Round | Cap::Other(_) => kurbo::Cap::Round,
    };
    let join = match stroke.join {
        Join::Miter => kurbo::Join::Miter,
        Join::Bevel => kurbo::Join::Bevel,
        Join::Round | Join::Other(_) => kurbo::Join::Round,
    };
    let style = Stroke::new(stroke.width)
        .with_caps(cap)
        .with_join(join)
        .with_miter_limit(10.0);
    let dashes = dash_pattern(stroke.pattern);
    if dashes.is_empty() {
        style
    } else {
        // Dashes grow with the line: a pattern is given for a line one point
        // wide.
        let scale = stroke.width.max(0.0);
        style.with_dashes(0.0, dashes.iter().map(|dash| dash * scale))
    }
}
