//! The typed OmniGraffle document.
//!
//! [`Document::from_plist`] turns the property list of a document into
//! canvases, layers and graphics, and [`Document::to_plist`] turns them back.
//! Nothing is lost on the way: keys this crate does not understand, and the
//! exact spelling of those it does, are written back as they were read. The
//! comment at the top of `src/raw.rs` explains how.
//!
//! The types mirror OmniGraffle's concepts, not the layout of the file.
//! Everything here is plain data with no window system behind it.

mod canvas;
mod color;
mod document;
pub mod geometry;
mod graphic;
mod issue;
mod raw;
mod style;
mod units;

pub use canvas::{Canvas, CanvasSizing, CustomShape, Grid, Layer};
pub use color::{Color, Components};
pub use document::{BRAND_KEY, CURRENT_VERSION, DOCUMENT_DATA, Document, Loaded, ModelError};
pub use geometry::{BezPath, Point, Rect, Size, Vec2};
pub use graphic::{
    Alignment, Connection, EQUATION_KEY, FontInfo, Graphic, GraphicKind, Group, ImageSizing,
    LabelAttachment, Line, MAX_NESTING, RouteState, Shape, ShapeClass, ShapeData, TextBlock,
    TextFit, VerticalPlacement,
};
pub use issue::{Issue, IssueKind};
pub use style::{Cap, Fill, FillKind, Join, Routing, Shadow, Stroke, Style};
pub use units::{RulerScale, Scale, Unit};
