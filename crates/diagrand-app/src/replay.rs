//! Replays a display list into the toolkit's painter.
//!
//! This is the one place where Diagrand's pictures meet the window toolkit's
//! drawing interface, which is young and changes. Everything a picture needs
//! was decided when its display list was built; this only passes it on.

use std::collections::HashMap;
use std::sync::Arc;

use diagrand_render::{Bitmap, Brush, DisplayList, Item, Rgba};
use kurbo::{Affine, Rect};
use xilem::masonry::imaging::{PaintSink, Painter, record};
use xilem::peniko::{
    self, Blob, Color, ColorStop, Fill, Gradient, ImageAlphaType, ImageBrush, ImageData,
    ImageFormat, Style,
};

/// The images of one picture, in the form the painter takes, made once.
#[derive(Default)]
pub struct Images {
    /// By the address of the bitmap each was made from.
    made: HashMap<usize, ImageBrush>,
}

impl Images {
    pub fn clear(&mut self) {
        self.made.clear();
    }

    fn brush(&mut self, bitmap: &Arc<Bitmap>) -> &ImageBrush {
        self.made
            .entry(Arc::as_ptr(bitmap) as usize)
            .or_insert_with(|| {
                ImageBrush::new(ImageData {
                    data: Blob::new(Arc::new(bitmap.rgba.clone())),
                    format: ImageFormat::Rgba8,
                    alpha_type: ImageAlphaType::Alpha,
                    width: bitmap.width,
                    height: bitmap.height,
                })
            })
    }
}

fn color(color: Rgba) -> Color {
    Color::from_rgba8(color[0], color[1], color[2], color[3])
}

fn brush(brush: &Brush) -> peniko::Brush {
    let stops = |stops: &[diagrand_render::Stop]| -> Vec<ColorStop> {
        stops
            .iter()
            .map(|stop| ColorStop::from((stop.offset, color(stop.color))))
            .collect()
    };
    match brush {
        Brush::Solid(solid) => peniko::Brush::Solid(color(*solid)),
        Brush::Linear { from, to, stops: s } => Gradient::new_linear(*from, *to)
            .with_stops(stops(s).as_slice())
            .into(),
        Brush::Radial {
            center,
            radius,
            stops: s,
        } => Gradient::new_radial(*center, *radius as f32)
            .with_stops(stops(s).as_slice())
            .into(),
    }
}

/// Where each item of a picture paints, worked out once for the picture.
pub struct Extents(Vec<Option<Rect>>);

impl Extents {
    pub fn of(list: &DisplayList) -> Self {
        Self(list.items.iter().map(|item| item.bounds()).collect())
    }
}

/// Draws the part of a picture that shows. `view` carries points on the
/// canvas to where they are to appear, and `showing` is the region of the
/// canvas in view: an item that paints wholly outside it is passed over.
/// Returns how many items were drawn.
///
/// Shadows must have been turned into images beforehand
/// (`DisplayList::with_shadows_as_images`); one that has not is skipped.
pub fn replay<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    list: &DisplayList,
    extents: &Extents,
    view: Affine,
    showing: Rect,
    images: &mut Images,
) -> usize {
    let mut drawn = 0;
    // For each push still open, whether it pushed a clip onto the painter.
    let mut open: Vec<bool> = Vec::new();
    // Inside a shadow that was not lowered, nothing is drawn.
    let mut skipping = 0_usize;
    for (index, item) in list.items.iter().enumerate() {
        let out_of_view = extents
            .0
            .get(index)
            .copied()
            .flatten()
            .is_some_and(|extent| !extent.overlaps(showing));
        if out_of_view {
            continue;
        }
        drawn += usize::from(!matches!(item, Item::PushClip { .. } | Item::Pop));
        match item {
            Item::PushShadow { .. } => {
                skipping += 1;
                open.push(false);
                continue;
            }
            Item::PushClip { .. } if skipping > 0 => {
                open.push(false);
                continue;
            }
            Item::Pop => {
                match open.pop() {
                    Some(true) => painter.pop_clip(),
                    Some(false) => skipping = skipping.saturating_sub(usize::from(skipping > 0)),
                    None => {}
                }
                continue;
            }
            _ if skipping > 0 => continue,
            _ => {}
        }
        match item {
            Item::Fill {
                path,
                brush: paint,
                transform,
            } => {
                let paint = brush(paint);
                painter
                    .fill(path, &paint)
                    .transform(view * *transform)
                    .fill_rule(Fill::NonZero)
                    .draw();
            }
            Item::Stroke {
                path,
                stroke,
                brush: paint,
                transform,
            } => {
                let paint = brush(paint);
                painter
                    .stroke(path, stroke, &paint)
                    .transform(view * *transform)
                    .draw();
            }
            Item::Image {
                image,
                rect,
                opacity,
                transform,
            } => {
                let picture = images.brush(image).clone().with_alpha(*opacity);
                // From the image's own pixels to its rectangle on the canvas.
                let place = view
                    * *transform
                    * Affine::translate(rect.origin().to_vec2())
                    * Affine::scale_non_uniform(
                        rect.width() / f64::from(image.width.max(1)),
                        rect.height() / f64::from(image.height.max(1)),
                    );
                painter.draw_image(&picture, place);
            }
            Item::Glyphs(run) => {
                let slant = run
                    .skew
                    .map(|degrees| Affine::skew(f64::from(degrees).to_radians().tan(), 0.0));
                painter
                    .glyphs(&run.font, color(run.color))
                    .transform(view * run.transform)
                    .glyph_transform(slant)
                    .font_size(run.size)
                    .normalized_coords(&run.normalized_coords)
                    .draw(
                        &Style::Fill(Fill::NonZero),
                        run.glyphs.iter().map(|glyph| record::Glyph {
                            id: glyph.id,
                            x: glyph.x,
                            y: glyph.y,
                        }),
                    );
            }
            Item::PushClip { path, transform } => {
                painter.push_fill_clip_transformed(path, view * *transform);
                open.push(true);
            }
            Item::PushShadow { .. } | Item::Pop => {}
        }
    }
    for pushed in open.into_iter().rev() {
        if pushed {
            painter.pop_clip();
        }
    }
    drawn
}
