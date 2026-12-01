//! Paints a display list into pixels, on the CPU.

use std::fmt;

use kurbo::Affine;
use std::sync::Arc;
use vello_cpu::color::{AlphaColor, Srgb};

use vello_cpu::peniko::{ColorStop, Fill, Gradient, ImageAlphaType, ImageSampler};
use vello_cpu::{Image, ImageSource, PixelMetadata, Pixmap, RenderContext, Resources};

use crate::display::{Brush, DisplayList, Item, Rgba, Stop};

/// The most pixels a picture may have. A picture is four bytes a pixel, so
/// this bounds the memory one document can ask for at about 400 MB.
pub const MAX_PIXELS: u64 = 100_000_000;

/// The longest side the renderer can paint, in pixels.
pub const MAX_SIDE: u32 = u16::MAX as u32;

/// Why a picture could not be painted.
#[derive(Debug)]
pub enum RasterError {
    /// The picture would have no pixels, or more than fit.
    Size {
        width: f64,
        height: f64,
    },
    /// The scale is not a positive number.
    Scale(f64),
    Png(String),
}

impl fmt::Display for RasterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { width, height } => write!(
                formatter,
                "a picture of {width:.0}×{height:.0} pixels cannot be painted: each side must be \
                 between 1 and {MAX_SIDE} pixels, and the whole no more than {MAX_PIXELS} pixels"
            ),
            Self::Scale(scale) => write!(formatter, "{scale} is not a usable scale"),
            Self::Png(message) => write!(formatter, "the PNG could not be written: {message}"),
        }
    }
}

impl std::error::Error for RasterError {}

/// A painted picture: rows of pixels from the top, four bytes each, with
/// colour multiplied by alpha.
pub struct Picture {
    pixmap: Pixmap,
}

impl Picture {
    pub fn width(&self) -> u32 {
        u32::from(self.pixmap.width())
    }

    pub fn height(&self) -> u32 {
        u32::from(self.pixmap.height())
    }

    /// The pixels: red, green, blue and alpha, colour multiplied by alpha.
    pub fn premultiplied_rgba(&self) -> &[u8] {
        self.pixmap.data_as_u8_slice()
    }

    /// The pixel at a place, as stored.
    pub fn pixel(&self, x: u32, y: u32) -> Rgba {
        let index = (y as usize * self.width() as usize + x as usize) * 4;
        let data = self.premultiplied_rgba();
        [
            data[index],
            data[index + 1],
            data[index + 2],
            data[index + 3],
        ]
    }

    /// The picture as a PNG file.
    pub fn into_png(self) -> Result<Vec<u8>, RasterError> {
        self.pixmap
            .into_png()
            .map_err(|error| RasterError::Png(error.to_string()))
    }
}

/// Paints a picture at a number of pixels to the point.
pub fn paint(list: &DisplayList, scale: f64) -> Result<Picture, RasterError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(RasterError::Scale(scale));
    }
    let width = (list.area.width() * scale).ceil();
    let height = (list.area.height() * scale).ceil();
    let fits = width >= 1.0
        && height >= 1.0
        && width <= f64::from(MAX_SIDE)
        && height <= f64::from(MAX_SIDE)
        && width * height <= MAX_PIXELS as f64;
    if !fits {
        return Err(RasterError::Size { width, height });
    }
    let (width, height) = (width as u16, height as u16);

    let mut context = RenderContext::new(width, height);
    let mut resources = Resources::new();
    // Points on the canvas to pixels in the picture.
    let view = Affine::scale(scale) * Affine::translate(-list.area.origin().to_vec2());

    let mut open = 0_usize;
    for item in &list.items {
        match item {
            Item::Fill {
                path,
                brush,
                transform,
            } => {
                context.set_transform(view * *transform);
                set_paint(&mut context, brush);
                context.set_fill_rule(Fill::NonZero);
                context.fill_path(path);
            }
            Item::Stroke {
                path,
                stroke,
                brush,
                transform,
            } => {
                context.set_transform(view * *transform);
                set_paint(&mut context, brush);
                context.set_stroke(stroke.clone());
                context.stroke_path(path);
            }
            Item::Image {
                image,
                rect,
                opacity,
                transform,
            } => {
                // Sizes were checked when the image was decoded.
                let pixmap = Pixmap::from_parts(
                    image.rgba.clone(),
                    image.width as u16,
                    image.height as u16,
                    PixelMetadata {
                        may_have_transparency: true,
                        alpha_type: ImageAlphaType::Alpha,
                    },
                );
                context.set_transform(view * *transform);
                context.set_paint(Image {
                    image: ImageSource::Pixmap(Arc::new(pixmap)),
                    sampler: ImageSampler {
                        alpha: opacity.clamp(0.0, 1.0),
                        ..ImageSampler::default()
                    },
                });
                // The image's own pixels, stretched over the rectangle.
                context.set_paint_transform(
                    Affine::translate(rect.origin().to_vec2())
                        * Affine::scale_non_uniform(
                            rect.width() / f64::from(image.width),
                            rect.height() / f64::from(image.height),
                        ),
                );
                context.fill_rect(rect);
                context.reset_paint_transform();
            }
            Item::Glyphs(run) => {
                context.set_transform(view * run.transform);
                context.set_paint(color_of(run.color));
                let mut builder = context
                    .glyph_run(&mut resources, &run.font)
                    .font_size(run.size)
                    .hint(false)
                    .normalized_coords(&run.normalized_coords);
                if let Some(degrees) = run.skew {
                    let slant = f64::from(degrees).to_radians().tan();
                    builder = builder.glyph_transform(Affine::skew(slant, 0.0));
                }
                // A glyph the font cannot draw is left out; the rest of the
                // picture is still worth having.
                let _ = builder.fill_glyphs(run.glyphs.iter().map(|glyph| vello_cpu::Glyph {
                    id: glyph.id,
                    x: glyph.x,
                    y: glyph.y,
                }));
            }
            Item::PushClip { path, transform } => {
                context.set_transform(view * *transform);
                context.push_clip_layer(path);
                open += 1;
            }
            Item::PushShadow {
                color,
                offset,
                blur,
            } => {
                // The filter takes its scale from the transform in force
                // when its layer is pushed.
                context.set_transform(view);
                context.push_filter_layer(vello_cpu::filter_effects::Filter::from_primitive(
                    vello_cpu::filter_effects::FilterPrimitive::DropShadowOnly {
                        dx: offset.x as f32,
                        dy: offset.y as f32,
                        std_deviation: *blur as f32,
                        color: color_of(*color),
                        edge_mode: vello_cpu::filter_effects::EdgeMode::None,
                    },
                ));
                open += 1;
            }
            Item::Pop => {
                if open > 0 {
                    open -= 1;
                    context.pop_layer();
                }
            }
        }
    }
    for _ in 0..open {
        context.pop_layer();
    }

    context.flush();
    let mut pixmap = Pixmap::new(width, height);
    context.render(&mut pixmap, &mut resources);
    Ok(Picture { pixmap })
}

/// Paints a picture and writes it as a PNG file.
pub fn to_png(list: &DisplayList, scale: f64) -> Result<Vec<u8>, RasterError> {
    paint(list, scale)?.into_png()
}

fn color_of(color: Rgba) -> AlphaColor<Srgb> {
    AlphaColor::from_rgba8(color[0], color[1], color[2], color[3])
}

fn stops_of(stops: &[Stop]) -> Vec<ColorStop> {
    stops
        .iter()
        .map(|stop| ColorStop::from((stop.offset, color_of(stop.color))))
        .collect()
}

fn set_paint(context: &mut RenderContext, brush: &Brush) {
    match brush {
        Brush::Solid(color) => context.set_paint(color_of(*color)),
        Brush::Linear { from, to, stops } => {
            let gradient = Gradient::new_linear(*from, *to).with_stops(stops_of(stops).as_slice());
            context.set_paint(gradient);
        }
        Brush::Radial {
            center,
            radius,
            stops,
        } => {
            let gradient = Gradient::new_radial(*center, *radius as f32)
                .with_stops(stops_of(stops).as_slice());
            context.set_paint(gradient);
        }
    }
}
