//! Queries and edits on a document: the API both front ends call.
//!
//! - [`dot`] reads a graph written in Graphviz's DOT language.
//! - [`graph`] reads a canvas as a graph of connected shapes.
//! - [`session`] holds an open document, applies [`session::Command`]s to it
//!   and undoes them.
//! - `arrange` moves and resizes graphics, and has the lines and labels that
//!   depend on them follow.
//! - [`brand`] is how an organization's diagrams look: colors, fonts and
//!   named styles, kept as TOML.
//! - [`check`] looks a canvas over for what a person would see as mistakes.
//! - `create` makes shapes and connections, and takes graphics away.
//! - [`diff`] says what differs between two documents.
//! - [`example`] makes the example document, which shows off what Diagrand
//!   can do.
//! - [`hit`] finds what is at a point of a canvas.
//! - [`layout`] works out where shapes go from the lines between them.
//! - [`colors`] gives any color an everyday name.
//! - [`shown`] makes words from a file fit to show.
//! - [`properties`] is the table of what can be set by name, and how.
//! - [`relations`] says where a graphic is among the others.
//! - [`save`] turns an edited document back into a file.
//! - [`stencil`] is the stencils: documents whose objects are pieces to put
//!   on a canvas, those that come with the program and a person's own.
//! - [`styles`] sorts what is on a canvas by how it is drawn.
//!
//! Like everything below the front ends, this crate has no window system
//! behind it.

mod arrange;
pub mod brand;
pub mod check;
pub mod colors;
mod create;
pub mod diff;
pub mod dot;
pub mod example;
pub mod graph;
pub mod hit;
mod layers;
pub mod layout;
pub mod magnets;
mod pieces;
pub mod properties;
pub mod relations;
pub mod save;
pub mod session;
pub mod shown;
pub mod stencil;
mod structure;
pub mod styles;

/// A shape's words set as the equation they are marked to be.
pub use arrange::may_change;
pub use arrange::swap;
pub use create::equation_of;
