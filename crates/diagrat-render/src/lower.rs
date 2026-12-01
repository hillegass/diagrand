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

/// Paints one shadow group, from its push to its pop, and returns the image
/// that takes its place.
fn shadow_image(group: &[Item], scale: f64) -> Option<Item> {
    let Some(Item::PushShadow { offset, blur, .. }) = group.first() else {
        return None;
    };
    let mut extent: Option<Rect> = None;
    for item in group {
        if let Some(bounds) = item.bounds() {
            extent = Some(extent.map_or(bounds, |extent| extent.union(bounds)));
        }
    }
    let spread = blur * 3.0 + 1.0;
    let region = (extent?.inflate(spread, spread) + *offset).expand();
    let list = DisplayList {
        area: region,
        items: group.to_vec(),
        omissions: Default::default(),
    };
    let picture = raster::paint(&list, scale).ok()?;
    let (width, height) = (picture.width(), picture.height());
    // The renderer's pixels have colour multiplied by alpha; a bitmap's do
    // not.
    let mut rgba = picture.premultiplied_rgba().to_vec();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = (u32::from(*channel) * 255 / alpha).min(255) as u8;
            }
        }
    }
    Some(Item::Image {
        image: Arc::new(Bitmap {
            width,
            height,
            rgba,
        }),
        rect: region,
        opacity: 1.0,
        transform: Affine::IDENTITY,
    })
}
