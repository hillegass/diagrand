//! What Diagrand needs of the toolkit that Xilem lacks.
//!
//! Nothing here knows about diagrams. The widgets themselves are in
//! `diagrand-masonry-extras`, which depends on Masonry alone; this crate
//! wraps them as Xilem views ([`menu_bar`], [`shortcuts`], [`focus_watch`],
//! [`color_picker`]) and, on macOS,
//! gives the same menus to the system's menu bar ([`NativeMenus`]). What the
//! other crate exports is exported from here too, so that the application
//! has one place to look.

mod color_picker;
mod focus_watch;
mod menu_bar;
#[cfg(target_os = "macos")]
mod native;
mod shortcuts;

pub use color_picker::{Picker, color_picker};
pub use diagrand_masonry_extras::command;
pub use diagrand_masonry_extras::{
    BAR_HEIGHT, Binding, Chosen, ColorPicker, Entry, FocusWatch, FocusWithin, Held, Item, KeyName,
    Menu, MenuBarWidget, MenuPopup, Picked, Platform, RootEvent, Shortcut, ShortcutsWidget,
    bindings,
};
pub use focus_watch::{Watched, focus_watch};
pub use menu_bar::{MenuBar, menu_bar};
#[cfg(target_os = "macos")]
pub use native::NativeMenus;
pub use shortcuts::{Shortcuts, shortcuts};
