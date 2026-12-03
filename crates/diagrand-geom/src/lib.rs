//! The geometry of a diagram: where things are once the document's numbers
//! have been worked out.
//!
//! A document says that a shape is a `Diamond` in a frame, rotated; that a
//! line runs from one shape to another and ends in a `FilledArrow`. This crate
//! turns that into paths: the outline of the shape on the canvas, the route of
//! the line cut back to the outlines it meets, the arrowhead turned to face
//! along it. Nothing here draws, and nothing needs a window or a font.
//!
//! All outlines are drawn for Diagrand. OmniGraffle's own outline data is not
//! used; shapes and arrowheads keep its names because documents refer to them
//! by name.

mod arrows;
mod frame;
mod lines;
mod path;
mod shapes;

pub use arrows::{Arrowhead, arrowhead, arrowhead_names};
pub use frame::{Frame, magnet_point};
pub use lines::{RoutedLine, label_turn, logical_path, magnet_place, route};
pub use path::{round_corners, rounded_rect};
pub use shapes::{Outline, builtin_names, is_known_shape, outline};
