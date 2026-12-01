//! Widgets Diagrand needs that the toolkit lacks.
//!
//! Nothing here knows about diagrams. So far: commands as data
//! ([`command`]), keyboard shortcuts for a whole window ([`shortcuts`]), a
//! menu bar drawn in the window ([`menu_bar`]), and on macOS the same menus
//! given to the system's menu bar ([`NativeMenus`]).

pub mod command;
mod menu_bar;
#[cfg(target_os = "macos")]
mod native;
mod shortcuts;

pub use command::{Binding, Entry, Held, Item, KeyName, Menu, Platform, Shortcut, bindings};
pub use menu_bar::{BAR_HEIGHT, MenuBar, MenuBarWidget, MenuPopup, menu_bar};
#[cfg(target_os = "macos")]
pub use native::NativeMenus;
pub use shortcuts::{Chosen, RootEvent, Shortcuts, ShortcutsWidget, shortcuts};
