//! What Diagrand needs of the toolkit that Xilem lacks.
//!
//! Nothing here knows about diagrams. The widgets themselves are in
//! `diagrand-masonry-extras`, which depends on Masonry alone; this crate
//! wraps them as Xilem views ([`menu_bar`], [`shortcuts`], [`focus_watch`],
//! [`press_watch`], [`color_picker`]), gives them a light look ([`theme`]) and, on macOS,
//! gives the same menus to the system's menu bar ([`NativeMenus`]). What the
//! other crate exports is exported from here too, so that the application
//! has one place to look.

mod beside;
mod color_picker;
mod drag_list;
mod elided_label;
mod focus_watch;
mod icon;
mod menu_bar;
#[cfg(target_os = "macos")]
mod native;
mod popup_list;
mod press_watch;
mod scrolling;
mod shortcuts;
mod slider;
mod stepper;
pub mod theme;
mod tooltip;

pub use beside::{BesideView, beside};
pub use color_picker::{Picker, color_picker};
pub use diagrand_masonry_extras::ElidedLabel;
pub use diagrand_masonry_extras::command;
pub use diagrand_masonry_extras::{
    Accepts, DragList, DragRow, DropPlace, Dropped, RowKey, RowPlaces,
};
pub use diagrand_masonry_extras::{
    BAR_HEIGHT, Binding, Chosen, ColorPicker, Entry, FocusWatch, FocusWithin, Glyph, Held, Icon,
    Item, KeyName, Menu, MenuBarWidget, MenuColors, MenuPopup, Picked, Platform, PressWatch,
    Pressed, RootEvent, Shortcut, ShortcutsWidget, a_menu_is_open, bindings,
};
pub use diagrand_masonry_extras::{Choice, PopupButton, PopupChosen, PopupList};
pub use diagrand_masonry_extras::{Slid, Slider, SliderColors};
pub use diagrand_masonry_extras::{Stepped, Stepper, StepperColors};
pub use diagrand_masonry_extras::{TOOLTIP_DELAY, TooltipBox, TooltipColors, Tooltipped};
pub use drag_list::{DragListView, DragRowView, drag_list, drag_row};
pub use elided_label::{ElidedLabelView, elided_label};
pub use focus_watch::{Watched, focus_watch};
pub use icon::{IconView, icon};
pub use menu_bar::{MenuBar, menu_bar};
#[cfg(target_os = "macos")]
pub use native::NativeMenus;
pub use popup_list::{PopupView, popup_list};
pub use press_watch::{PressWatched, press_watch};
pub use scrolling::{Scrolling, scrolling};
pub use shortcuts::{Shortcuts, shortcuts};
pub use slider::{SliderView, slider};
pub use stepper::{StepperView, stepper};
pub use tooltip::{Tipped, tooltip};
