//! The display list: a canvas reduced to the few things a renderer must be
//! able to draw.
//!
//! Everything a document can ask for is lowered to these items before it
//! reaches a back end, so the back ends stay small and agree with each other.

use std::sync::Arc;

use diagrand_text::layout::FontData;
use kurbo::{Affine, BezPath, Point, Rect, Stroke, Vec2};

use crate::image::Bitmap;

/// A colour as four bytes: red, green, blue and alpha, not premultiplied.
pub type Rgba = [u8; 4];

/// A picture of a region of a canvas, as a list of items painted in order.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayList {
    /// The region of the canvas the picture shows, in points.
    pub area: Rect,
    pub items: Vec<Item>,
    /// What the picture leaves out or only approximates.
    pub omissions: Omissions,
}

/// What a picture does not show as the document asks, by the `id` of each
/// graphic concerned. A picture that is silently wrong is worse than one
/// that says where it falls short.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Omissions {
    /// Shapes whose outline is not known, drawn as rectangles, with the name
    /// of the outline each asked for.
    pub unknown_shapes: Vec<(i64, String)>,
    /// Shapes whose image is not drawn: the document does not hold it, or
    /// it is of a kind Diagrand cannot read.
    pub images: Vec<i64>,
    /// Fills made of marks (stipple, marker and the like), drawn as a flat
    /// colour.
    pub fills: Vec<i64>,
    /// Strokes drawn as a plain line where the document asks for a
    /// hand-drawn one.
    pub strokes: Vec<i64>,
    /// Shapes whose text is not drawn.
    pub texts: Vec<i64>,
}

impl Omissions {
    pub fn is_empty(&self) -> bool {
        self.unknown_shapes.is_empty()
            && self.images.is_empty()
            && self.fills.is_empty()
            && self.strokes.is_empty()
            && self.texts.is_empty()
    }

    /// How many things were not drawn as the document asks.
    pub fn count(&self) -> usize {
        self.unknown_shapes.len()
            + self.images.len()
            + self.fills.len()
            + self.strokes.len()
            + self.texts.len()
    }
}

/// One step in painting a picture.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// Paints the inside of a path.
    Fill {
        path: BezPath,
        brush: Brush,
        /// Carries the path, and the brush with it, onto the canvas.
        transform: Affine,
    },
    /// Paints along a path.
    Stroke {
        path: BezPath,
        stroke: Stroke,
        brush: Brush,
        transform: Affine,
    },
    /// Draws an image, stretched to a rectangle.
    Image {
        image: Arc<Bitmap>,
        rect: Rect,
        /// From 0, invisible, to 1.
        opacity: f32,
        transform: Affine,
    },
    /// Draws a run of glyphs from one font.
    Glyphs(Box<GlyphRun>),
    /// Confines what follows, up to the matching [`Item::Pop`], to the inside
    /// of a path.
    PushClip { path: BezPath, transform: Affine },
    /// Paints what follows, up to the matching [`Item::Pop`], as a shadow:
    /// its silhouette, blurred, moved and tinted, and not the thing itself.
    PushShadow {
        color: Rgba,
        offset: Vec2,
        /// The standard deviation of the blur, in points.
        blur: f64,
    },
    /// Ends the most recent clip or shadow.
    Pop,
}

/// A run of text in one font, size and colour, already set: each glyph has
/// its place.
///
/// A back end that paints uses the glyphs. One that writes text as text, so
/// that it can be selected and searched, uses the characters and the name of
/// the font instead, and accepts that the reader's own font may set them a
/// little differently.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphRun {
    /// The font file and which face of it.
    pub font: FontData,
    /// The size in points.
    pub size: f32,
    /// Each glyph and where its origin goes, which is on the baseline.
    pub glyphs: Vec<Glyph>,
    pub color: Rgba,
    /// Carries the glyphs onto the canvas.
    pub transform: Affine,
    /// Slant the outlines by this many degrees, for a font with no italic.
    pub skew: Option<f32>,
    /// Where a variable font is set, if it is one.
    pub normalized_coords: Vec<i16>,
    /// The characters the run draws, in reading order.
    pub text: String,
    /// The family of the font, as a reader of an SVG would name it.
    pub family: String,
    pub weight: f32,
    pub italic: bool,
    /// Where the run starts, on its baseline, and how far it advances.
    pub origin: Point,
    pub advance: f64,
}

/// One glyph of a run: its number in the font and where it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

impl Item {
    /// A rectangle on the canvas that holds everything the item paints, or
    /// `None` for a push or a pop, which paints nothing itself. The
    /// rectangle may be generous; it is for deciding what can be skipped.
    pub fn bounds(&self) -> Option<Rect> {
        use kurbo::Shape as _;
        let bounds = match self {
            Item::Fill {
                path, transform, ..
            } => transform.transform_rect_bbox(path.bounding_box()),
            Item::Stroke {
                path,
                stroke,
                transform,
                ..
            } => {
                // A mitred corner can reach several widths past its path.
                let reach = match stroke.join {
                    kurbo::Join::Miter => stroke.width * stroke.miter_limit.max(1.0) / 2.0,
                    _ => stroke.width,
                };
                transform
                    .transform_rect_bbox(path.bounding_box())
                    .inflate(reach, reach)
            }
            Item::Image {
                rect, transform, ..
            } => transform.transform_rect_bbox(*rect),
            Item::Glyphs(run) => {
                let size = f64::from(run.size);
                run.transform.transform_rect_bbox(Rect::new(
                    run.origin.x - size,
                    run.origin.y - size,
                    run.origin.x + run.advance + size,
                    run.origin.y + size,
                ))
            }
            Item::PushClip { .. } | Item::PushShadow { .. } | Item::Pop => return None,
        };
        (bounds.width().is_finite() && bounds.height().is_finite()).then_some(bounds)
    }
}

/// What a fill or stroke paints with.
#[derive(Debug, Clone, PartialEq)]
pub enum Brush {
    Solid(Rgba),
    /// A gradient along the line between two points, in the coordinates of
    /// the path it paints.
    Linear {
        from: Point,
        to: Point,
        stops: Vec<Stop>,
    },
    /// A gradient outward from a centre.
    Radial {
        center: Point,
        radius: f64,
        stops: Vec<Stop>,
    },
}

/// A colour at a place along a gradient, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    pub offset: f32,
    pub color: Rgba,
}

impl DisplayList {
    /// Whether every push has its pop, and no pop comes without a push. The
    /// back ends rely on this.
    pub fn is_balanced(&self) -> bool {
        let mut depth = 0_usize;
        for item in &self.items {
            match item {
                Item::PushClip { .. } | Item::PushShadow { .. } => depth += 1,
                Item::Pop => match depth.checked_sub(1) {
                    Some(less) => depth = less,
                    None => return false,
                },
                Item::Fill { .. } | Item::Stroke { .. } | Item::Glyphs(_) | Item::Image { .. } => {}
            }
        }
        depth == 0
    }
}
