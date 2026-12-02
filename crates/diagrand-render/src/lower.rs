//! Lowering: rewriting a display list so that a back end with fewer powers
//! can still draw it.

use std::sync::Arc;

use kurbo::{Affine, Rect};

use crate::display::{DisplayList, Item};
use crate::image::Bitmap;
use crate::raster;

impl DisplayList {
    /// The same picture with every shadow painted into a bitmap and placed
    /// as an image.
    ///
    /// A shadow is a blur, and not everything that can draw can blur: PDF
    /// cannot, and a renderer on a GPU may not. A shadow is soft, so a
    /// bitmap of it at a few pixels to the point stands in for it at any
    /// size. `scale` is that number of pixels.
    pub fn with_shadows_as_images(&self, scale: f64) -> DisplayList {
        let mut items = Vec::with_capacity(self.items.len());
        let mut index = 0;
        while index < self.items.len() {
            if !matches!(self.items[index], Item::PushShadow { .. }) {
                items.push(self.items[index].clone());
                index += 1;
                continue;
            }
            // Everything up to the matching pop casts the shadow.
            let mut depth = 1;
            let mut end = index + 1;
            while end < self.items.len() && depth > 0 {
                match self.items[end] {
                    Item::PushClip { .. } | Item::PushShadow { .. } => depth += 1,
                    Item::Pop => depth -= 1,
                    _ => {}
                }
                end += 1;
            }
            // A shadow too large to paint is left out; the rest stands.
            if let Some(image) = shadow_image(&self.items[index..end], scale) {
                items.push(image);
            }
            index = end;
        }
        DisplayList {
            area: self.area,
            items,
            omissions: self.omissions.clone(),
        }
    }
}

/// How many pixels the standard deviation of a blur is given. A shadow is
/// soft, and needs no more pixels than show its softness: a wide blur is
/// worked out on few pixels and stretched, a narrow one on more.
const BLUR_PIXELS: f64 = 2.0;

/// The fewest pixels to the point a shadow is ever worked out at, however
/// wide its blur.
const COARSEST: f64 = 0.5;

/// Paints one shadow group, from its push to its pop, and returns the image
/// that takes its place. `scale` is the most pixels to the point it may be
/// given, which a shadow with no blur needs all of.
///
/// The shadow is the silhouette of the group, blurred, moved and tinted.
/// Only how much of each pixel the silhouette covers is kept, since a
/// shadow is of one colour; that is blurred by three passes of a box, which
/// comes near enough to the bell curve a shadow should have and costs the
/// same however wide the blur is; and the colour is put in at the end.
/// (The renderer's own filter gave the same shadow and took fifty times as
/// long, nearly all of it blurring four channels at three pixels to the
/// point.)
fn shadow_image(group: &[Item], scale: f64) -> Option<Item> {
    let Some(Item::PushShadow {
        color,
        offset,
        blur,
    }) = group.first()
    else {
        return None;
    };
    let casting = group.get(1..group.len().checked_sub(1)?)?;
    let mut extent: Option<Rect> = None;
    for item in casting {
        if let Some(bounds) = item.bounds() {
            extent = Some(extent.map_or(bounds, |extent| extent.union(bounds)));
        }
    }
    let blur = blur.max(0.0);
    let spread = blur * 3.0 + 1.0;
    // Where the silhouette is, with room for the blur to spread into. The
    // shadow is this, moved.
    let region = extent?.inflate(spread, spread).expand();
    let resolution = if blur > 0.0 {
        (BLUR_PIXELS / blur).clamp(COARSEST.min(scale), scale)
    } else {
        scale
    };
    let list = DisplayList {
        area: region,
        items: casting.to_vec(),
        omissions: Default::default(),
    };
    let picture = raster::paint(&list, resolution).ok()?;
    let (width, height) = (picture.width(), picture.height());
    let mut cover: Vec<u8> = picture
        .premultiplied_rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| pixel[3])
        .collect();
    blur_cover(
        &mut cover,
        width as usize,
        height as usize,
        blur * resolution,
    );
    // A bitmap's colour is not multiplied by how much of it shows.
    let [red, green, blue, alpha] = *color;
    let rgba = cover
        .into_iter()
        .flat_map(|cover| {
            let shows = (u32::from(cover) * u32::from(alpha) + 127) / 255;
            [red, green, blue, shows as u8]
        })
        .collect();
    Some(Item::Image {
        image: Arc::new(Bitmap::new(width, height, rgba)),
        rect: region + *offset,
        opacity: 1.0,
        transform: Affine::IDENTITY,
    })
}

/// The widths of three boxes which, passed over a picture one after
/// another, blur it as nearly as boxes can to a bell curve of a standard
/// deviation, in pixels. Each is odd, so that it has a middle.
fn boxes(deviation: f64) -> [usize; 3] {
    const PASSES: f64 = 3.0;
    let ideal = (12.0 * deviation * deviation / PASSES + 1.0).sqrt();
    let mut narrow = ideal.floor() as usize;
    if narrow.is_multiple_of(2) {
        narrow = narrow.saturating_sub(1);
    }
    let narrow = narrow.max(1);
    let wide = narrow + 2;
    let width = narrow as f64;
    // How many of the three are the narrower, to come nearest.
    let narrower = (12.0 * deviation * deviation
        - PASSES * width * width
        - 4.0 * PASSES * width
        - 3.0 * PASSES)
        / (-4.0 * width - 4.0);
    let narrower = narrower.round().clamp(0.0, PASSES) as usize;
    std::array::from_fn(|pass| if pass < narrower { narrow } else { wide })
}

/// Blurs how much of each pixel is covered, in place, by a standard
/// deviation in pixels. Beyond the edge of the picture nothing is covered.
fn blur_cover(cover: &mut [u8], width: usize, height: usize, deviation: f64) {
    if deviation < 0.25 || width == 0 || height == 0 || cover.len() != width * height {
        return;
    }
    let mut line = vec![0_u8; width.max(height)];
    for size in boxes(deviation) {
        if size <= 1 {
            continue;
        }
        // Across each row, then down each column: a box is the same both
        // ways, and doing them apart is far less work than together.
        for row in cover.chunks_exact_mut(width) {
            line[..width].copy_from_slice(row);
            box_pass(&line[..width], row.iter_mut(), size);
        }
        for column in 0..width {
            for (row, into) in line[..height].iter_mut().enumerate() {
                *into = cover[row * width + column];
            }
            let down = cover.iter_mut().skip(column).step_by(width);
            box_pass(&line[..height], down, size);
        }
    }
}

/// Sets each of `into` to the mean of the `size` values of `from` about
/// it, counting nothing for those past either end. A running sum: one
/// value comes in and one goes out at each step, whatever the size.
fn box_pass<'a>(from: &[u8], into: impl Iterator<Item = &'a mut u8>, size: usize) {
    let reach = size / 2;
    let mut sum: u32 = from.iter().take(reach).map(|value| u32::from(*value)).sum();
    let half = size as u32 / 2;
    for (at, into) in into.enumerate() {
        if let Some(entering) = from.get(at + reach) {
            sum += u32::from(*entering);
        }
        *into = ((sum + half) / size as u32) as u8;
        if let Some(leaving) = at.checked_sub(reach).and_then(|at| from.get(at)) {
            sum -= u32::from(*leaving);
        }
    }
}

#[cfg(test)]
mod tests {
    use kurbo::{BezPath, Circle, Shape as _, Vec2};

    use super::*;
    use crate::display::Brush;

    /// A picture of one shape casting a shadow, and nothing else: the
    /// shape itself is not in it.
    fn shadow_of(path: BezPath, offset: Vec2, blur: f64) -> DisplayList {
        DisplayList {
            area: Rect::new(0.0, 0.0, 200.0, 140.0),
            items: vec![
                Item::PushShadow {
                    color: [0, 0, 0, 128],
                    offset,
                    blur,
                },
                Item::Fill {
                    path,
                    brush: Brush::Solid([255, 255, 255, 255]),
                    transform: Affine::IDENTITY,
                },
                Item::Pop,
            ],
            omissions: Default::default(),
        }
    }

    /// How much of every pixel of a picture shows, as painted at so many
    /// pixels to the point.
    fn shown(list: &DisplayList, scale: f64) -> Vec<u8> {
        let picture = raster::paint(list, scale).unwrap();
        let pixels = picture.premultiplied_rgba().as_chunks::<4>().0;
        pixels.iter().map(|pixel| pixel[3]).collect()
    }

    #[test]
    fn three_boxes_stand_in_for_a_bell_curve() {
        // The boxes are odd, never narrower than a pixel, and together as
        // wide as the curve they stand for: three boxes of widths w have
        // the variance of the sum of (w² - 1) / 12.
        for deviation in [1.0, 1.5, 2.0, 3.0, 5.0, 12.0] {
            let sizes = boxes(deviation);
            assert!(sizes.iter().all(|size| size % 2 == 1), "{sizes:?}");
            let variance: f64 = sizes
                .iter()
                .map(|size| ((size * size) as f64 - 1.0) / 12.0)
                .sum();
            let off = (variance.sqrt() - deviation).abs();
            assert!(off < 0.35, "{deviation}: {sizes:?} is {}", variance.sqrt());
        }
        // Under a pixel or so there is nothing boxes can do: a blur that
        // narrow is left sharp, which at three pixels to the point is
        // not to be seen.
        assert_eq!(boxes(0.0), [1, 1, 1]);
        assert_eq!(boxes(0.5), [1, 1, 1]);
    }

    #[test]
    fn a_blur_spreads_what_is_covered_and_loses_none_of_it() {
        // One pixel wholly covered in the middle of nothing.
        let (width, height) = (41, 31);
        let mut cover = vec![0_u8; width * height];
        cover[15 * width + 20] = 255;
        blur_cover(&mut cover, width, height, 2.0);
        let at = |x: usize, y: usize| cover[y * width + x];
        // It is highest where it was, falls away the same on every side,
        // and is gone far off.
        assert!(at(20, 15) > at(22, 15) && at(22, 15) > at(25, 15));
        assert_eq!(at(18, 15), at(22, 15));
        assert_eq!(at(20, 13), at(20, 17));
        assert_eq!(at(22, 15), at(20, 17), "as far down as across");
        assert_eq!(at(0, 0), 0);
        // Whole numbers lose a little: nearly all of it is still there.
        let all: u32 = cover.iter().map(|value| u32::from(*value)).sum();
        assert!((200..=255).contains(&all), "{all}");

        // What is covered all over stays so, away from the edges, and
        // fades at them, where there is nothing beyond.
        let mut cover = vec![255_u8; width * height];
        blur_cover(&mut cover, width, height, 2.0);
        assert_eq!(cover[15 * width + 20], 255);
        assert!(cover[0] < 128);
        // No blur at all leaves it alone, and a picture of no size is
        // nothing to blur.
        let mut sharp = vec![0, 255, 0];
        blur_cover(&mut sharp, 3, 1, 0.0);
        assert_eq!(sharp, [0, 255, 0]);
        blur_cover(&mut [], 0, 0, 2.0);
    }

    #[test]
    fn the_quick_shadow_is_the_shadow_the_renderer_makes() {
        // The renderer blurs with its own filter, slowly; the shadow made
        // here must be the same to the eye, whatever casts it and however
        // soft it is.
        let rect = Rect::new(40.0, 30.0, 140.0, 90.0).to_path(0.1);
        let circle = Circle::new((100.0, 70.0), 35.0).to_path(0.1);
        for (path, offset, blur) in [
            (rect.clone(), Vec2::new(0.0, 2.0), 1.5),
            (circle, Vec2::new(4.0, 4.0), 3.0),
            (rect.clone(), Vec2::new(-6.0, 3.0), 8.0),
            (rect, Vec2::new(5.0, 5.0), 0.0),
        ] {
            let list = shadow_of(path, offset, blur);
            let lowered = list.with_shadows_as_images(3.0);
            assert!(
                matches!(lowered.items.as_slice(), [Item::Image { .. }]),
                "the shadow is one image"
            );
            let (slow, quick) = (shown(&list, 2.0), shown(&lowered, 2.0));
            assert_eq!(slow.len(), quick.len());
            let apart: Vec<u32> = slow
                .iter()
                .zip(&quick)
                .map(|(slow, quick)| u32::from(slow.abs_diff(*quick)))
                .collect();
            let mean = apart.iter().sum::<u32>() as f64 / apart.len() as f64;
            let most = apart.iter().copied().max().unwrap();
            // Half of it shows at most (128 of 255): a few parts in 255
            // on average, and nowhere far out.
            assert!(mean < 1.0, "blur {blur}: mean {mean:.2}");
            assert!(most <= 24, "blur {blur}: {most} at the worst pixel");
            // And there is a shadow there at all.
            assert!(quick.iter().any(|shows| *shows > 100), "blur {blur}");
        }
    }

    #[test]
    fn a_wide_blur_is_worked_out_on_few_pixels() {
        let rect = Rect::new(40.0, 30.0, 140.0, 90.0).to_path(0.1);
        let pixels = |blur: f64| {
            let lowered = shadow_of(rect.clone(), Vec2::ZERO, blur).with_shadows_as_images(3.0);
            let [Item::Image { image, rect, .. }] = lowered.items.as_slice() else {
                panic!("no image");
            };
            (image.width, rect.width())
        };
        // With no blur, every pixel that was asked for: three to the
        // point. With the usual one, far fewer; with a wide one, half a
        // pixel to the point and no fewer.
        let (sharp, across) = pixels(0.0);
        assert_eq!(f64::from(sharp), across * 3.0);
        let (usual, across) = pixels(1.5);
        assert!((f64::from(usual) / across - 2.0 / 1.5).abs() < 0.05);
        let (wide, across) = pixels(20.0);
        assert!((f64::from(wide) / across - 0.5).abs() < 0.05);
    }
}
