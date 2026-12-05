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
//! ([`MenuBarWidget`], [`MenuPopup`]), a color picker ([`ColorPicker`]), a
//! widget that says when the focus comes inside it ([`FocusWatch`]), and an
//! icon painted from a few paths ([`Icon`], [`Glyph`]), a few words shown
//! beside a control while the pointer rests on it ([`Tooltipped`]), and a
//! widget that says how a press inside it ended, how many clicks and with
//! which keys held ([`PressWatch`]), and a slider that says when it is let
//! go as well as when it moves ([`Slider`]), and a panel hung beside a
//! control and kept inside the window ([`Beside`]), and a stepper beside a
//! number ([`Stepper`]).

mod beside;
mod color_picker;
pub mod command;
mod drag_list;
mod elided_label;
mod focus_watch;
mod icon;
mod menu_bar;
mod popup_list;
mod press_watch;
mod shortcuts;
mod slider;
mod stepper;
mod tooltip;

pub use beside::Beside;
pub use color_picker::{ColorPicker, Picked};
pub use command::{Binding, Entry, Held, Item, KeyName, Menu, Platform, Shortcut, bindings};
pub use drag_list::{Accepts, DragList, DragRow, DropPlace, Dropped, RowKey, RowPlaces};
pub use elided_label::ElidedLabel;
pub use focus_watch::{FocusWatch, FocusWithin};
pub use icon::{Glyph, Icon};
pub use menu_bar::{BAR_HEIGHT, MenuBarWidget, MenuColors, MenuPopup, a_menu_is_open};
pub use popup_list::{Choice, PopupButton, PopupChosen, PopupList};
pub use press_watch::{PressWatch, Pressed};
pub use shortcuts::{Chosen, RootEvent, ShortcutsWidget};
pub use slider::{Slid, Slider, SliderColors};
pub use stepper::{Stepped, Stepper, StepperColors};
pub use tooltip::{TOOLTIP_DELAY, TooltipBox, TooltipColors, Tooltipped};
