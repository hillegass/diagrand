//! Widgets for Masonry that Masonry does not have yet.
//!
//! These are written to be given to the Masonry project, should it want
//! them. So this crate depends on Masonry and on nothing else: not on
//! Xilem, not on anything of Diagrand's, and nothing in it knows what a
//! diagram is. `README.md` says what belongs here and what is asked of it.
//!
//! So far: commands and menus as data ([`command`]), a widget that turns
//! the keys nothing else wanted into commands ([`ShortcutsWidget`]), and a
//! menu bar drawn in the window with the menus that drop from it
//! ([`MenuBarWidget`], [`MenuPopup`]).

mod color_picker;
pub mod command;
mod focus_watch;
mod menu_bar;
mod shortcuts;

pub use color_picker::{ColorPicker, Picked};
pub use command::{Binding, Entry, Held, Item, KeyName, Menu, Platform, Shortcut, bindings};
pub use focus_watch::{FocusWatch, FocusWithin};
pub use menu_bar::{BAR_HEIGHT, MenuBarWidget, MenuPopup};
pub use shortcuts::{Chosen, RootEvent, ShortcutsWidget};
