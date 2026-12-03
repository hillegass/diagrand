# diagrand-masonry-extras

Widgets for [Masonry](https://github.com/linebender/xilem/tree/main/masonry)
that Masonry does not have yet. Diagrand needs them, and they are written so
that they could be given to the Masonry project if it wants them.

## What is here

| Module | What it is |
|---|---|
| `command` | Commands, menus and keyboard shortcuts as plain data. No toolkit types. |
| `shortcuts` | `ShortcutsWidget`: wraps the contents of a window and turns the keys nothing else wanted into commands. |
| `color_picker` | `ColorPicker`: a square of saturation and brightness with a strip of hues and a strip of opacity. It reports each color passed over while the pointer is held, and the one it is let go at, and keeps its hue through black and grey. |
| `icon` | `Icon` and `Glyph`: a small picture of a few paths, written as SVG path data on a square grid, painted in one color at any size, and saying in words what it is. |
| `tooltip` | `Tooltipped`: wraps a widget and shows a few words beside it when the pointer has rested there, in a subwindow kept inside the window; the next control's words show at once while the pointer moves from one to another. |
| `focus_watch` | `FocusWatch`: wraps a widget and reports when the focus comes inside it or leaves, so that an application can know a field is about to be typed in. |
| `popup_list` | `PopupButton` and `PopupList`: a button showing the choice in force, which opens a list of the choices to choose another, each with a picture if it has one (a `Glyph`), with separators and rows that cannot be chosen. The list opens with the choice in force over the button and inside the window, scrolls when taller than it, chooses by a click or by one press dragged to a row, and has the arrows, Return, Escape and the first letters of a row. With none in force the button says "Mixed". Masonry's `Selector` is the same idea with words alone. |
| `press_watch` | `PressWatch`: wraps a widget, a button say, and reports each press let go inside it with the count of clicks in a row and the modifiers held, which `ButtonPress` does not carry: so that a double click, or a click with Shift, can mean more than a click. It says too where the widget is in the window, for whoever wants to put something beside it. |
| `slider` | `Slider`: a value from 0 to 1 along a track, reported as it is dragged and again, marked done, when the pointer is let go, which Masonry's `Slider` does not say: so that a value can be tried as it moves and kept once. With no value it shows no thumb (Mixed). |
| `stepper` | `Stepper`: a small square beside a number, cut from corner to corner, its upper right half marked + and its lower left −, which reports which was pressed. Each triangle has more room round its middle than a half cut across, and is easier to hit. The marks are lines, not words, so it does not depend on a font. |
| `beside` | `Beside`: a layer that puts its one child beside a rectangle, its top level with it, and moves it as it must to stay inside the layer: a popover opened from a control, kept inside a window whose size a widget cannot ask. |
| `menu_bar` | `MenuBarWidget` and `MenuPopup`: a menu bar drawn in the window, and the menus that drop from it, with check marks, separators, disabled rows and keyboard navigation. |

## What belongs here

A widget belongs here if another Masonry application could use it as it is.

- **It depends on Masonry and on nothing else.** Not Xilem, not `muda`, not any other crate of Diagrand's. CI checks this.
- **It knows nothing of diagrams.** A widget that draws a canvas, a shape or a ruler in Diagrand's units stays in `diagrand-app`.
- **It is tested with Masonry's own harness** (`masonry_testing::TestHarness`): laid out, sent events, and rendered, with no window.
- **It follows Masonry's conventions**, so that moving it costs a rename and not a rewrite: one widget to a file, its actions as plain types, its setters as functions on `WidgetMut`, its accessibility node filled in.

What wraps one of these widgets for Xilem is a Xilem view, and goes in
`diagrand-ui-kit`, which is where a view for Xilem would be offered from.

## Before anything is offered

- **The licence.** Diagrand is under the MIT licence; Masonry is under Apache 2.0. Whoever holds the copyright here would offer the code under Masonry's licence.
- **The commit.** This is written against one pinned commit of Masonry (see the workspace's `Cargo.toml`). Masonry has no stable release and changes often, so a widget would first be brought up to Masonry's `main`.
- **Their plans.** Masonry may already be building the same thing another way. Ask before polishing.
