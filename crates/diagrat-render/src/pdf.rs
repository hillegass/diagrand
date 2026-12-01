//! Writes a display list as a one-page PDF.
//!
//! Paths, gradients, clips, images and text map onto what PDF has. A blurred
//! shadow does not: PDF has no blur, so each shadow is painted into a small
//! bitmap by the pixel renderer and placed on the page as an image.

use std::collections::HashMap;
use std::fmt;

use krilla::Document;
use krilla::color::rgb;
use krilla::geom::{Path, PathBuilder, Point, Size, Transform};
use krilla::image::Image;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{
    Fill, FillRule, LineCap, LineJoin, LinearGradient, Paint, RadialGradient, SpreadMethod, Stop,
    Stroke, StrokeDash,
};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use kurbo::{Affine, BezPath, PathEl, Rect, Shape as _};

use crate::display::{Brush, DisplayList, GlyphRun, Item, Rgba};
use crate::raster;

/// How finely a shadow is painted, in pixels to the point. A shadow is
/// soft, so it needs few.
const SHADOW_SCALE: f64 = 3.0;

/// Why a PDF could not be written.
#[derive(Debug)]
pub struct PdfError(String);

impl fmt::Display for PdfError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the PDF could not be written: {}", self.0)
    }
}

impl std::error::Error for PdfError {}

/// Writes a picture as a PDF of one page, the size of the picture.
pub fn to_pdf(list: &DisplayList) -> Result<Vec<u8>, PdfError> {
    let area = list.area;
    let settings = PageSettings::from_wh(area.width() as f32, area.height() as f32)
        .ok_or_else(|| PdfError("the picture has no area".into()))?;
    let mut document = Document::new();
    let mut page = document.start_page_with(settings);
    let mut surface = page.surface();
    let mut writer = Writer {
        fonts: HashMap::new(),
        // Points on the canvas to points on the page.
        view: Affine::translate(-area.origin().to_vec2()),
    };
    writer.items(&mut surface, &list.items);
    surface.finish();
    page.finish();
    document
        .finish()
        .map_err(|error| PdfError(format!("{error:?}")))
}

struct Writer {
    /// Fonts already handed to the PDF, by the identity of their data.
    fonts: HashMap<(u64, u32), Option<Font>>,
    view: Affine,
}

impl Writer {
    fn items(&mut self, surface: &mut Surface<'_>, items: &[Item]) {
        let mut open = 0_usize;
        let mut index = 0;
        while index < items.len() {
            match &items[index] {
                Item::Fill {
                    path,
                    brush,
                    transform,
                } => {
                    let place = self.view * *transform;
                    if let Some(path) = convert(&(place * path.clone())) {
                        let (paint, opacity) = paint_of(brush, &place);
                        surface.set_stroke(None);
                        surface.set_fill(Some(Fill {
                            paint,
                            opacity,
                            rule: FillRule::NonZero,
                        }));
                        surface.draw_path(&path);
                    }
                }
                Item::Stroke {
                    path,
                    stroke,
                    brush,
                    transform,
                } => {
                    let place = self.view * *transform;
                    if let Some(path) = convert(&(place * path.clone())) {
                        let (paint, opacity) = paint_of(brush, &place);
                        // A stroke keeps its width under the turns and
                        // mirrorings that place a shape.
                        let dash = (!stroke.dash_pattern.is_empty()).then(|| StrokeDash {
                            array: stroke
                                .dash_pattern
                                .iter()
                                .map(|&dash| dash as f32)
                                .collect(),
                            offset: stroke.dash_offset as f32,
                        });
                        surface.set_fill(None);
                        surface.set_stroke(Some(Stroke {
                            paint,
                            width: stroke.width as f32,
                            miter_limit: stroke.miter_limit as f32,
                            line_cap: match stroke.start_cap {
                                kurbo::Cap::Butt => LineCap::Butt,
                                kurbo::Cap::Round => LineCap::Round,
                                kurbo::Cap::Square => LineCap::Square,
                            },
                            line_join: match stroke.join {
                                kurbo::Join::Miter => LineJoin::Miter,
                                kurbo::Join::Round => LineJoin::Round,
                                kurbo::Join::Bevel => LineJoin::Bevel,
                            },
                            opacity,
                            dash,
                        }));
                        surface.draw_path(&path);
                    }
                }
                Item::Image {
                    image,
                    rect,
                    opacity,
                    transform,
                } => {
                    let place = self.view * *transform * Affine::translate(rect.origin().to_vec2());
                    let size = Size::from_wh(rect.width() as f32, rect.height() as f32);
                    if let Some(size) = size {
                        let picture =
                            Image::from_rgba8(image.rgba.clone(), image.width, image.height);
                        surface.push_transform(&matrix(&place));
                        surface.push_opacity(unit(f64::from(*opacity)));
                        surface.draw_image(picture, size);
                        surface.pop();
                        surface.pop();
                    }
                }
                Item::Glyphs(run) => self.glyphs(surface, run),
                Item::PushClip { path, transform } => {
                    // A clip that cannot be made still has to be matched by
                    // its pop, so an empty one is pushed in its place.
                    let clip = convert(&(self.view * *transform * path.clone()))
                        .or_else(|| convert(&Rect::new(0.0, 0.0, 0.0, 0.0).to_path(0.1)));
                    if let Some(clip) = clip {
                        surface.push_clip_path(&clip, &FillRule::NonZero);
                        open += 1;
                    }
                }
                Item::PushShadow { .. } => {
                    // Everything up to the matching pop casts the shadow.
                    let mut depth = 1;
                    let mut end = index + 1;
                    while end < items.len() && depth > 0 {
                        match items[end] {
                            Item::PushClip { .. } | Item::PushShadow { .. } => depth += 1,
                            Item::Pop => depth -= 1,
                            _ => {}
                        }
                        end += 1;
                    }
                    self.shadow(surface, &items[index..end]);
                    index = end;
                    continue;
                }
                Item::Pop => {
                    if open > 0 {
                        open -= 1;
                        surface.pop();
                    }
                }
            }
            index += 1;
        }
        for _ in 0..open {
            surface.pop();
        }
    }

    /// Paints a shadow group into a bitmap and places the bitmap.
    fn shadow(&mut self, surface: &mut Surface<'_>, group: &[Item]) {
        let Some(Item::PushShadow { offset, blur, .. }) = group.first() else {
            return;
        };
        let mut extent: Option<Rect> = None;
        for item in group {
            let bounds = match item {
                Item::Fill {
                    path, transform, ..
                } => (*transform * path.clone()).bounding_box(),
                Item::Stroke {
                    path,
                    stroke,
                    transform,
                    ..
                } => (*transform * path.clone())
                    .bounding_box()
                    .inflate(stroke.width, stroke.width),
                Item::Image {
                    rect, transform, ..
                } => transform.transform_rect_bbox(*rect),
                Item::Glyphs(run) => {
                    let size = f64::from(run.size);
                    run.transform.transform_rect_bbox(Rect::new(
                        run.origin.x,
                        run.origin.y - size,
                        run.origin.x + run.advance,
                        run.origin.y + size,
                    ))
                }
                _ => continue,
            };
            if bounds.width().is_finite() && bounds.height().is_finite() {
                extent = Some(extent.map_or(bounds, |extent| extent.union(bounds)));
            }
        }
        let Some(extent) = extent else {
            return;
        };
        let spread = blur * 3.0 + 1.0;
        let region = (extent.inflate(spread, spread) + *offset).expand();
        let list = DisplayList {
            area: region,
            items: group.to_vec(),
            omissions: Default::default(),
        };
        // A shadow too large to paint is left out; the page is still good.
        let Ok(picture) = raster::paint(&list, SHADOW_SCALE) else {
            return;
        };
        let (width, height) = (picture.width(), picture.height());
        let mut rgba = picture.premultiplied_rgba().to_vec();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            if alpha > 0 && alpha < 255 {
                for channel in &mut pixel[..3] {
                    *channel = (u32::from(*channel) * 255 / alpha).min(255) as u8;
                }
            }
        }
        let size = Size::from_wh(region.width() as f32, region.height() as f32);
        if let Some(size) = size {
            let place = self.view * Affine::translate(region.origin().to_vec2());
            surface.push_transform(&matrix(&place));
            surface.draw_image(Image::from_rgba8(rgba, width, height), size);
            surface.pop();
        }
    }

    fn glyphs(&mut self, surface: &mut Surface<'_>, run: &GlyphRun) {
        let key = (run.font.data.id(), run.font.index);
        let font = self
            .fonts
            .entry(key)
            .or_insert_with(|| Font::new(run.font.data.data().to_vec().into(), run.font.index))
            .clone();
        let Some(font) = font else {
            return;
        };
        let Some(first) = run.glyphs.first() else {
            return;
        };
        // The list gives each glyph a place; PDF wants each one's advance to
        // the next, in units of the font's size.
        let size = run.size;
        let end = run.origin.x as f32 + run.advance as f32;
        let glyphs: Vec<KrillaGlyph> = run
            .glyphs
            .iter()
            .enumerate()
            .map(|(index, glyph)| {
                let next = run.glyphs.get(index + 1).map_or(end, |next| next.x);
                // The characters of the run are tied to its first glyph, so
                // that the text can be found and copied as a whole.
                let range = if index == 0 {
                    0..run.text.len()
                } else {
                    run.text.len()..run.text.len()
                };
                KrillaGlyph::new(
                    GlyphId::new(glyph.id),
                    (next - glyph.x) / size,
                    0.0,
                    (first.y - glyph.y) / size,
                    0.0,
                    range,
                    None,
                )
            })
            .collect();
        surface.push_transform(&matrix(&(self.view * run.transform)));
        surface.set_stroke(None);
        surface.set_fill(Some(Fill {
            paint: rgb::Color::new(run.color[0], run.color[1], run.color[2]).into(),
            opacity: unit(f64::from(run.color[3]) / 255.0),
            rule: FillRule::NonZero,
        }));
        surface.draw_glyphs(
            Point::from_xy(first.x, first.y),
            &glyphs,
            font,
            &run.text,
            size,
            false,
        );
        surface.pop();
    }
}

fn unit(value: f64) -> NormalizedF32 {
    NormalizedF32::new(value.clamp(0.0, 1.0) as f32).unwrap_or(NormalizedF32::ONE)
}

fn matrix(transform: &Affine) -> Transform {
    let [a, b, c, d, e, f] = transform.as_coeffs();
    Transform::from_row(a as f32, b as f32, c as f32, d as f32, e as f32, f as f32)
}

fn convert(path: &BezPath) -> Option<Path> {
    if !path.is_finite() {
        return None;
    }
    let mut builder = PathBuilder::new();
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(p) => builder.move_to(p.x as f32, p.y as f32),
            PathEl::LineTo(p) => builder.line_to(p.x as f32, p.y as f32),
            PathEl::QuadTo(c, p) => builder.quad_to(c.x as f32, c.y as f32, p.x as f32, p.y as f32),
            PathEl::CurveTo(a, b, p) => builder.cubic_to(
                a.x as f32, a.y as f32, b.x as f32, b.y as f32, p.x as f32, p.y as f32,
            ),
            PathEl::ClosePath => builder.close(),
        }
    }
    builder.finish()
}

fn solid(color: Rgba) -> (Paint, NormalizedF32) {
    (
        rgb::Color::new(color[0], color[1], color[2]).into(),
        unit(f64::from(color[3]) / 255.0),
    )
}

/// The paint for a brush whose coordinates are carried by `place`.
fn paint_of(brush: &Brush, place: &Affine) -> (Paint, NormalizedF32) {
    let stops = |stops: &[crate::display::Stop]| -> Vec<Stop> {
        stops
            .iter()
            .map(|stop| Stop {
                offset: unit(f64::from(stop.offset)),
                color: rgb::Color::new(stop.color[0], stop.color[1], stop.color[2]).into(),
                opacity: unit(f64::from(stop.color[3]) / 255.0),
            })
            .collect()
    };
    match brush {
        Brush::Solid(color) => solid(*color),
        Brush::Linear { from, to, stops: s } => (
            LinearGradient {
                x1: from.x as f32,
                y1: from.y as f32,
                x2: to.x as f32,
                y2: to.y as f32,
                transform: matrix(place),
                spread_method: SpreadMethod::Pad,
                stops: stops(s),
                anti_alias: false,
            }
            .into(),
            NormalizedF32::ONE,
        ),
        Brush::Radial {
            center,
            radius,
            stops: s,
        } => (
            RadialGradient {
                fx: center.x as f32,
                fy: center.y as f32,
                fr: 0.0,
                cx: center.x as f32,
                cy: center.y as f32,
                cr: *radius as f32,
                transform: matrix(place),
                spread_method: SpreadMethod::Pad,
                stops: stops(s),
                anti_alias: false,
            }
            .into(),
            NormalizedF32::ONE,
        ),
    }
}
