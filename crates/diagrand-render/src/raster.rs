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
    // A point is a seventy-second of an inch, so a picture of so many
    // pixels to the point has seventy-two times that to the inch, and
    // says so: a program that opens it then knows how large it is meant
    // to be, and not only how many pixels it has.
    Ok(with_resolution(
        paint(list, scale)?.into_png()?,
        scale * 72.0,
    ))
}

/// The check that ends every part of a PNG file: CRC-32, as zlib has it.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let low = crc & 1;
            crc >>= 1;
            if low == 1 {
                crc ^= 0xEDB8_8320;
            }
        }
    }
    !crc
}

/// A PNG file with its resolution written into it, in pixels per inch:
/// the `pHYs` part, which goes after the header. A file that is not a PNG
/// with its header first, or a resolution that is no number, is given
/// back as it came.
pub fn with_resolution(mut png: Vec<u8>, pixels_per_inch: f64) -> Vec<u8> {
    // The signature, then the header: its length, its name, thirteen
    // bytes and its check.
    const HEADER_ENDS: usize = 8 + 4 + 4 + 13 + 4;
    let is_png = png.len() >= HEADER_ENDS && png[12..16] == *b"IHDR";
    if !is_png || !pixels_per_inch.is_finite() || pixels_per_inch <= 0.0 {
        return png;
    }
    // The file counts in pixels to the metre.
    let per_metre = (pixels_per_inch / 0.0254)
        .round()
        .clamp(1.0, f64::from(u32::MAX)) as u32;
    let mut part = Vec::with_capacity(21);
    part.extend_from_slice(b"pHYs");
    part.extend_from_slice(&per_metre.to_be_bytes());
    part.extend_from_slice(&per_metre.to_be_bytes());
    // The unit is the metre.
    part.push(1);
    let check = crc32(&part);
    let mut whole = 9_u32.to_be_bytes().to_vec();
    whole.extend_from_slice(&part);
    whole.extend_from_slice(&check.to_be_bytes());
    png.splice(HEADER_ENDS..HEADER_ENDS, whole);
    png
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bitmap;

    #[test]
    fn a_png_says_how_many_pixels_it_has_to_the_inch() {
        // The check of the part that ends every PNG is well known.
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        let list = DisplayList {
            area: kurbo::Rect::new(0.0, 0.0, 10.0, 5.0),
            items: Vec::new(),
            omissions: crate::Omissions::default(),
        };
        let png = to_png(&list, 2.0).unwrap();
        // After the header: a part nine bytes long, named pHYs, holding
        // 144 pixels to the inch each way as pixels to the metre.
        assert_eq!(png[33..37], 9_u32.to_be_bytes());
        assert_eq!(&png[37..41], b"pHYs");
        let across = u32::from_be_bytes(png[41..45].try_into().unwrap());
        let down = u32::from_be_bytes(png[45..49].try_into().unwrap());
        assert_eq!((across, down, png[49]), (5669, 5669, 1));
        assert_eq!(
            u32::from_be_bytes(png[50..54].try_into().unwrap()),
            crc32(&png[37..50])
        );
        // It is still a picture, of twice as many pixels as points.
        let read = Bitmap::decode(&png).unwrap();
        assert_eq!((read.width, read.height), (20, 10));
        // What is not a PNG, and a resolution that is none, are let be.
        assert_eq!(with_resolution(b"not a png".to_vec(), 144.0), b"not a png");
        let plain = paint(&list, 1.0).unwrap().into_png().unwrap();
        assert_eq!(with_resolution(plain.clone(), f64::NAN), plain);
        assert_eq!(with_resolution(plain.clone(), 72.0).len(), plain.len() + 21);
    }
}
