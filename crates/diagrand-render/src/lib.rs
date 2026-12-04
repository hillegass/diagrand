//! Pictures of canvases.
//!
//! A canvas is walked once to make a [`DisplayList`]: a short list of fills,
//! strokes, clips and shadows in the order they are painted. Back ends turn
//! that list into SVG or into pixels. Because every back end starts from the
//! same list, the screen, an export and a test all show the same picture.
//!
//! Nothing here needs a window or a GPU.

mod build;
mod color;
mod display;
mod equation;
mod image;
mod lower;
mod pdf;
mod raster;
mod svg;
mod text;

pub use build::{Options, build, build_with, canvas_area, dash_pattern};
pub use color::Colors;
pub use display::{Brush, DisplayList, Glyph, GlyphRun, Item, Omissions, Rgba, Stop};
pub use image::{
    Bitmap, DocumentImages, ImageError, Images, MAX_IMAGE_PIXELS, NoImages, picture_kind,
};
pub use pdf::{PdfError, to_pdf, to_pdf_pages};
pub use raster::{MAX_PIXELS, MAX_SIDE, Picture, RasterError, paint, to_png};
pub use svg::to_svg;
pub use text::{NoText, ShapeText, TextPainter, layout_items};
