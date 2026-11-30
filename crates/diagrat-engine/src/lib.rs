//! Queries and edits on a document: the API both front ends call.
//!
//! - [`graph`] reads a canvas as a graph of connected shapes.
//! - [`session`] holds an open document, applies [`session::Command`]s to it
//!   and undoes them.
//!
//! Like everything below the front ends, this crate has no window system
//! behind it.

pub mod graph;
pub mod session;
