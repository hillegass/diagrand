//! Queries and edits on a document: the API both front ends call.
//!
//! - [`graph`] reads a canvas as a graph of connected shapes.
//! - [`session`] holds an open document, applies [`session::Command`]s to it
//!   and undoes them.
//! - `arrange` moves and resizes graphics, and has the lines and labels that
//!   depend on them follow.
//! - `create` makes shapes and connections, and takes graphics away.
//! - [`properties`] is the table of what can be set by name, and how.
//! - [`save`] turns an edited document back into a file.
//!
//! Like everything below the front ends, this crate has no window system
//! behind it.

mod arrange;
mod create;
pub mod graph;
pub mod properties;
pub mod save;
pub mod session;
