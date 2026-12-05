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

use diagrand_geom::{Frame, outline, route};
use std::sync::Arc;

use diagrand_model::{
    Canvas, CanvasSizing, Cap, Fill, FillKind, Graphic, GraphicKind, ImageSizing, Join, Rect,
    Shadow, Shape,
};
use kurbo::{Affine, Point, Shape as _, Stroke, Vec2};

use crate::color::{Colors, Converter};
use crate::display::{Brush, DisplayList, Item, Omissions, Rgba, Stop};
use crate::image::{Bitmap, Images, NoImages};
use crate::text::TextPainter;

/// What to include in a picture of a canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// Paint the canvas's background. Without it the picture is transparent
    /// wherever nothing is drawn.
    pub background: bool,
    /// Draw layers that are switched off as well.
    pub hidden_layers: bool,
    /// Draw layers that are marked as not to be printed. The screen does;
    /// an export does only when asked.
    pub non_printing: bool,
    /// Draw text.
    pub text: bool,
    /// Draw the canvas's grid, if the canvas shows one. A grid is an aid to
    /// drawing and not part of the drawing, so it is for the screen and not
    /// for export.
    pub grid: bool,
    /// The color spaces of the document the canvas is from: see
    /// [`Colors::of`]. Without them a color in a profile the document
    /// carries, such as Display P3, is drawn as if its numbers were sRGB.
    pub colors: Colors,
    /// The region of the canvas the picture is to show, when that is not
    /// to be left to the canvas: so that several pictures of parts of one
    /// canvas, a layer at a time, all show the same region and can be
    /// compared. See [`canvas_area`].
    pub area: Option<kurbo::Rect>,
}

impl Options {
    /// Whether a layer is part of the picture.
    fn draws(&self, layer: &diagrand_model::Layer) -> bool {
        (layer.visible || self.hidden_layers) && (layer.prints || self.non_printing)
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            background: true,
            hidden_layers: false,
            non_printing: true,
            text: true,
            grid: false,
            colors: Colors::default(),
            area: None,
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
        colors: Converter::new(&options.colors),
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
            let bounds = diagrand_model::Rect::new(area.x0, area.y0, area.width(), area.height());
            let brush = match (fill, canvas.canvas_color()) {
                (Some(fill), _) => fill_brush(fill, &bounds, &mut builder.colors),
                // The oldest documents state the color of the canvas alone.
                (None, Some(color)) => Brush::Solid(builder.colors.rgba(color)),
                (None, None) => Brush::Solid([255, 255, 255, 255]),
            };
            builder.items.push(Item::Fill {
                path: area.to_path(0.1),
                brush,
                transform: Affine::IDENTITY,
            });
        }
        // Its picture, over its color and fitted to the whole of it, as a
        // shape's is fitted to its bounds.
        let pictured = canvas
            .background
            .as_ref()
            .and_then(|graphic| Some((graphic.id, graphic.as_shape()?)))
            .and_then(|(id, shape)| Some((id, shape, shape.image?)));
        if let Some((id, shape, image)) = pictured {
            match builder.images.image(image) {
                Some(image) => {
                    let over = diagrand_model::Shape {
                        bounds: diagrand_model::Rect::new(
                            area.x0,
                            area.y0,
                            area.width(),
                            area.height(),
                        ),
                        ..shape.clone()
                    };
                    let (image, rect) = placed(image, &over);
                    builder.items.push(Item::PushClip {
                        path: area.to_path(0.1),
                        transform: Affine::IDENTITY,
                    });
                    let opacity = shape.image_opacity;
                    builder.items.push(Item::Image {
                        image,
                        rect,
                        opacity: if opacity.is_nan() {
                            1.0
                        } else {
                            opacity.clamp(0.0, 1.0) as f32
                        },
                        transform: Affine::IDENTITY,
                    });
                    builder.items.push(Item::Pop);
                }
                None => builder.omissions.images.push(id),
            }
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
        if !options.draws(layer) {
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

/// The region of a canvas that a picture of it drawn with these options
/// shows.
pub fn canvas_area(canvas: &Canvas, options: &Options) -> kurbo::Rect {
    area(canvas, options)
}

/// The region of a canvas a picture of it shows: the canvas itself when its
/// size is fixed, and otherwise whatever is on it, with a little room;
/// unless the options say which region.
fn area(canvas: &Canvas, options: &Options) -> kurbo::Rect {
    if let Some(told) = options.area {
        return told;
    }
    if let (CanvasSizing::Fixed, Some(size)) = (canvas.sizing(), canvas.size)
        && size.width > 0.0
        && size.height > 0.0
    {
        return kurbo::Rect::new(0.0, 0.0, size.width, size.height);
    }
    let mut extent: Option<kurbo::Rect> = None;
    for layer in &canvas.layers {
        if !options.draws(layer) {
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
    colors: Converter<'a>,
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
        let color = self.colors.rgba(&shadow.effective_color());
        self.items.push(Item::PushShadow {
            color,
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
    /// route is one Diagrand made or changed, and its labels are placed here.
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

    /// The turn a label is drawn at, from its orientation and where its
    /// line runs; `None` for what is not a label.
    fn label_rotation(&self, graphic: &Graphic, shape: &Shape) -> Option<f64> {
        let label = shape.label_of.as_ref()?;
        let direction = self
            .canvas
            .find(label.line)
            .and_then(|line| route(line, self.canvas))
            .and_then(|routed| routed.label_direction(label.position));
        Some(diagrand_geom::label_turn(
            label,
            graphic.rotation,
            direction,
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
        // A label is turned as its orientation says: along its line, say.
        let rotation = self
            .label_rotation(graphic, shape)
            .unwrap_or(graphic.rotation);
        let frame = Frame {
            bounds: shape.bounds,
            rotation,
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
            let brush = fill_brush(&style.fill, &shape.bounds, &mut self.colors);
            self.items.push(Item::Fill {
                path: outline.fill.clone(),
                brush,
                transform,
            });
        }

        if let Some(id) = shape.image {
            match self.images.image(id).map(|image| placed(image, shape)) {
                Some((image, rect)) => {
                    // An image shows through the outline of its shape.
                    let clipped = !outline.fill.elements().is_empty();
                    if clipped {
                        self.items.push(Item::PushClip {
                            path: outline.fill.clone(),
                            transform,
                        });
                    }
                    let opacity = shape.image_opacity;
                    self.items.push(Item::Image {
                        image,
                        rect,
                        opacity: if opacity.is_nan() {
                            1.0
                        } else {
                            opacity.clamp(0.0, 1.0) as f32
                        },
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
            let brush = Brush::Solid(self.colors.rgba(&style.stroke.effective_color()));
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
                // A double stroke is two strokes, with nothing between them
                // unless the document gives the gap a color.
                let gap_color = style.stroke.gap_color.as_ref().map(|c| self.colors.rgba(c));
                double(
                    &mut self.items,
                    &outline.stroke,
                    &stroke,
                    ratio,
                    &brush,
                    gap_color,
                    transform,
                );
            } else {
                self.items.push(Item::Stroke {
                    path: outline.stroke,
                    stroke,
                    brush,
                    transform,
                });
            }
        }

        // Words marked as an equation are drawn as one, whatever paints
        // words; LaTeX that cannot be set is drawn as its words.
        if self.options.text && !(silhouette && style.fill.draws) && shape.equation {
            match crate::equation::draw(graphic, shape, &outline.text_area, &frame, &mut self.items)
            {
                crate::equation::Drawn::Equation { missing } => {
                    if missing > 0 {
                        self.omissions.texts.push(graphic.id);
                    }
                    return;
                }
                crate::equation::Drawn::Words => {}
            }
        }
        if self.options.text && !(silhouette && style.fill.draws) {
            let drawn = self.text.paint(
                graphic,
                shape,
                &outline.text_area,
                &outline.fill,
                &frame,
                &mut self.items,
            );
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
        let brush = Brush::Solid(self.colors.rgba(&stroke.effective_color()));
        let style = stroke_style(stroke);
        if !routed.path.elements().is_empty() {
            // A double line, as a shape's double stroke is drawn: two
            // lines with nothing between them (4 December 2026). A shadow
            // is of the whole line.
            match stroke.gap_ratio.filter(|_| !silhouette) {
                Some(ratio) => {
                    let gap_color = stroke.gap_color.as_ref().map(|c| self.colors.rgba(c));
                    double(
                        &mut self.items,
                        &routed.path,
                        &style,
                        ratio,
                        &brush,
                        gap_color,
                        Affine::IDENTITY,
                    );
                }
                None => self.items.push(Item::Stroke {
                    path: routed.path.clone(),
                    stroke: style.clone(),
                    brush: brush.clone(),
                    transform: Affine::IDENTITY,
                }),
            }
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

/// The most pixels in the picture made by tiling an image over a shape.
const MAX_TILED_PIXELS: f64 = 16_000_000.0;

/// Where the image of a shape is drawn: the picture and the rectangle to
/// draw it in.
///
/// These are the rules OmniGraffle's pictures of its copies of
/// `corpus/probes/images.graffle` and `image-offsets.graffle` show.
/// Stretched, the image fills the bounds. At a manual size it is drawn once,
/// at its own size times its scale, in the middle of the shape unless an
/// offset moves it. Tiled, copies at that size cover the shape, and one of
/// them is where the single image would be.
fn placed(image: Arc<Bitmap>, shape: &diagrand_model::Shape) -> (Arc<Bitmap>, kurbo::Rect) {
    let whole: kurbo::Rect = shape.bounds.into();
    match shape.image_sizing {
        ImageSizing::Stretched => (image, whole),
        ImageSizing::Manual => {
            let place = manual_place(shape, image.natural_size());
            (image, place)
        }
        ImageSizing::Tiled => {
            let place = manual_place(shape, image.natural_size());
            tiled(&image, &shape.bounds, place).unwrap_or((image, whole))
        }
    }
}

/// Where an image at a manual size goes: its own size times the shape's
/// scale, in the middle of the shape, moved by the shape's offset. An
/// offset of one carries the image just out of the shape, to the right or
/// upward, and no offset counts for more than that.
fn manual_place(shape: &diagrand_model::Shape, natural: kurbo::Size) -> kurbo::Rect {
    let whole: kurbo::Rect = shape.bounds.into();
    let (across, down) = shape.image_scale.unwrap_or((1.0, 1.0));
    let size = kurbo::Size::new(natural.width * across, natural.height * down);
    let within = |offset: f64| {
        if offset.is_nan() {
            0.0
        } else {
            offset.clamp(-1.0, 1.0)
        }
    };
    let offset = shape.image_offset.unwrap_or(Point::new(0.0, 0.0));
    let moved = kurbo::Vec2::new(
        within(offset.x) * (whole.width() + size.width) / 2.0,
        -within(offset.y) * (whole.height() + size.height) / 2.0,
    );
    kurbo::Rect::from_center_size(whole.center() + moved, size)
}

/// Copies of an image laid side by side over the bounds of a shape as one
/// picture, one of the copies being at `place`. `None` for a shape too
/// large to tile, or with no size, or an image with none; such an image is
/// stretched instead.
fn tiled(image: &Bitmap, bounds: &Rect, place: kurbo::Rect) -> Option<(Arc<Bitmap>, kurbo::Rect)> {
    let (tile_width, tile_height) = (image.width as usize, image.height as usize);
    let tile = place.size();
    if tile_width == 0 || tile_height == 0 || !(tile.width > 0.0 && tile.height > 0.0) {
        return None;
    }
    // The shape, measured in pixels of the image.
    let across = bounds.width * tile_width as f64 / tile.width;
    let down = bounds.height * tile_height as f64 / tile.height;
    let (width, height) = (across.ceil(), down.ceil());
    if !(width >= 1.0 && height >= 1.0 && width * height <= MAX_TILED_PIXELS) {
        return None;
    }
    // Where in a copy the picture's first pixel falls, each way: as far
    // into a copy as the shape's corner is from the corner of `place`.
    let start = |from_place: f64, length: f64, pixels: usize| -> usize {
        let into = from_place.rem_euclid(length) / length * pixels as f64;
        if into.is_finite() {
            into.round() as usize % pixels
        } else {
            0
        }
    };
    let start_x = start(bounds.x - place.x0, tile.width, tile_width);
    let start_y = start(bounds.y - place.y0, tile.height, tile_height);
    let (width, height) = (width as usize, height as usize);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let row = ((y + start_y) % tile_height) * tile_width * 4;
        let row = &image.rgba[row..row + tile_width * 4];
        let mut x = 0;
        let mut from = start_x;
        while x < width {
            let count = (tile_width - from).min(width - x);
            rgba.extend_from_slice(&row[from * 4..(from + count) * 4]);
            x += count;
            from = 0;
        }
    }
    let size = kurbo::Size::new(
        bounds.width * width as f64 / across,
        bounds.height * height as f64 / down,
    );
    let origin = Point::new(bounds.x, bounds.y);
    Some((
        Arc::new(Bitmap::new(width as u32, height as u32, rgba)),
        kurbo::Rect::from_origin_size(origin, size),
    ))
}

/// A path that covers everything near an outline except its inside: a large
/// rectangle with the outline cut out of it. `reach` is how far beyond the
/// outline it must cover.
/// Draws a double stroke: two strokes, each `(1 - ratio) / 2` of the
/// width, either side of a gap `ratio` of it. The gap is left empty, so
/// what is behind shows through, unless a color is given for it (OmniGraffle's
/// `GapColor`), which is then painted there first.
fn double(
    items: &mut Vec<Item>,
    path: &kurbo::BezPath,
    stroke: &Stroke,
    ratio: f64,
    brush: &Brush,
    gap_color: Option<Rgba>,
    transform: Affine,
) {
    let ratio = ratio.clamp(0.0, 1.0);
    if let Some(color) = gap_color {
        items.push(Item::Stroke {
            path: path.clone(),
            stroke: Stroke {
                width: stroke.width * ratio,
                ..stroke.clone()
            },
            brush: Brush::Solid(color),
            transform,
        });
    }
    let rail = stroke.width * (1.0 - ratio) / 2.0;
    // From the middle of the line to the middle of each rail.
    let apart = (stroke.width - rail) / 2.0;
    let mut rails = kurbo::BezPath::new();
    for side in [apart, -apart] {
        rails.extend(offset(path, side));
    }
    items.push(Item::Stroke {
        path: rails,
        stroke: Stroke {
            width: rail,
            ..stroke.clone()
        },
        brush: brush.clone(),
        transform,
    });
}

/// A path moved sideways by `by`, to the left of its direction for a
/// positive `by`: flattened, each corner mitred so that the new path stays
/// `by` from each side of it. Kurbo's stroker would do it, but takes the
/// inside of a corner through the middle of the line, which here is the
/// gap.
fn offset(path: &kurbo::BezPath, by: f64) -> kurbo::BezPath {
    use kurbo::{PathEl, Point};
    // Fine enough that a curve looks smooth at any size it is drawn at.
    const TOLERANCE: f64 = 0.02;
    let mut lines: Vec<(Vec<Point>, bool)> = Vec::new();
    kurbo::flatten(path.elements().iter().copied(), TOLERANCE, |el| match el {
        PathEl::MoveTo(p) => lines.push((vec![p], false)),
        PathEl::LineTo(p) => {
            if let Some((points, _)) = lines.last_mut()
                && points.last().is_none_or(|last| last.distance(p) > 1e-9)
            {
                points.push(p);
            }
        }
        PathEl::ClosePath => {
            if let Some((points, closed)) = lines.last_mut() {
                *closed = true;
                if points.len() > 1 && points[0].distance(*points.last().unwrap()) < 1e-9 {
                    points.pop();
                }
            }
        }
        _ => {}
    });
    let mut moved = kurbo::BezPath::new();
    for (points, closed) in lines {
        let count = points.len();
        if count < 2 {
            continue;
        }
        // The left-hand normal of the segment from point i to i + 1.
        let normal = |i: usize| {
            let along = (points[(i + 1) % count] - points[i]).normalize();
            kurbo::Vec2::new(-along.y, along.x)
        };
        let segments = if closed { count } else { count - 1 };
        for (i, point) in points.iter().enumerate() {
            let before = if i > 0 {
                Some(normal(i - 1))
            } else if closed {
                Some(normal(count - 1))
            } else {
                None
            };
            let after = (i < segments).then(|| normal(i));
            let shift = match (before, after) {
                (Some(a), Some(b)) => {
                    let sum = a + b;
                    let cosine = a.dot(b);
                    // A mitre, but no longer than four times the distance:
                    // a turn back on itself is cut short.
                    if 1.0 + cosine > 0.125 {
                        sum * (by / (1.0 + cosine))
                    } else if sum.hypot() > 1e-9 {
                        sum.normalize() * (by * 4.0)
                    } else {
                        a * by
                    }
                }
                (Some(a), None) | (None, Some(a)) => a * by,
                (None, None) => continue,
            };
            let at = *point + shift;
            if i == 0 {
                moved.move_to(at);
            } else {
                moved.line_to(at);
            }
        }
        if closed {
            moved.close_path();
        }
    }
    moved
}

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
fn fill_brush(fill: &Fill, bounds: &Rect, colors: &mut Converter<'_>) -> Brush {
    let first = colors.rgba(&fill.effective_color());
    let last = match &fill.gradient_color {
        Some(color) => colors.rgba(color),
        None => [0, 0, 0, 255],
    };
    let stops = || -> Vec<Stop> {
        let mut stops = vec![Stop {
            offset: 0.0,
            color: first,
        }];
        let middle = fill.middle_fraction.unwrap_or(0.5).clamp(0.0, 1.0) as f32;
        // The middle of a gradient can be moved toward one end. (A color
        // given for the middle is not used by a two-color gradient;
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
        // The fills made of marks are not drawn yet; their first color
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
fn stroke_style(stroke: &diagrand_model::Stroke) -> Stroke {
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
