//! What Diagrand needs of the toolkit that Xilem lacks.
//!
//! Nothing here knows about diagrams. The widgets themselves are in
//! `diagrand-masonry-extras`, which depends on Masonry alone; this crate
//! wraps them as Xilem views ([`menu_bar`], [`shortcuts`]) and, on macOS,
//! gives the same menus to the system's menu bar ([`NativeMenus`]). What the
//! other crate exports is exported from here too, so that the application
//! has one place to look.

mod menu_bar;
#[cfg(target_os = "macos")]
mod native;
mod shortcuts;

pub use diagrand_masonry_extras::command;
pub use diagrand_masonry_extras::{
    BAR_HEIGHT, Binding, Chosen, Entry, Held, Item, KeyName, Menu, MenuBarWidget, MenuPopup,
    Platform, RootEvent, Shortcut, ShortcutsWidget, bindings,
};
pub use menu_bar::{MenuBar, menu_bar};
#[cfg(target_os = "macos")]
pub use native::NativeMenus;
pub use shortcuts::{Shortcuts, shortcuts};
