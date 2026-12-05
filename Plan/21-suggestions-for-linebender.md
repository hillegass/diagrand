# 21 — Suggestions for the Linebender projects

A running list of what building Diagrand has taught us about Xilem, Masonry,
Vello, Parley and their neighbours that their authors might want to hear:
faults, things that are missing, parts of the interface that led us astray,
and things that worked well enough to say so.

**Add to it as work goes on**, the day a thing is met, while what happened is
still exact. A suggestion is not ready to send just because it is here.

## How to read an entry

- **Seen at** says which version: for Xilem, Masonry, `masonry_winit` and `masonry_testing`, the commit pinned in the workspace `Cargo.toml` (`0703de27`, pinned 30 November 2026); for the others, the released version named.
- **Until 5 December 2026 none of these had been checked against the projects' `main` branches or their issue trackers.** What a first check found is under "Checked on 5 December 2026", below; an entry's own state still says **to check** unless that section speaks of it. Check again before sending one: against `main`, and against the open issues.
- Everything here was seen **on macOS**, unless it says otherwise. Linux adds its own from 2 December 2026, when the work moved there; those say **on Linux**.
- **Where** points at our code or our test, which is the evidence and usually the smallest thing that shows it.
- We are one application, built in a hurry by people new to the toolkit. Some of these are surely our misunderstanding; they are still worth sending, as a report that the documentation let us misunderstand.

Each has a state: **to check** (not yet looked for upstream), **ready** (checked,
still stands, written up), **sent** (with where), **settled** (mended or
answered, with how).

## Checked on 5 December 2026

The owner means to share this list, and asked what in it was doubtful. It
was read against Xilem's `main` (`0762143`, 2 December 2026, which is nine
commits after our pin and is the commit that made **Xilem and Masonry
0.5.0**), by reading the source, and against the issue trackers of Xilem,
Parley, Kurbo and Vello, by searching them. Nothing was run. Parley and
Fontique have since released 0.14.0; what is said here of 0.13.0 was not
read again there.

**Wrong or doubtful as written** (mended below where a sentence was simply
wrong):

- *A stepper*: Masonry has `StepInput`, a number's field with buttons to step it and dragging, which was there at the pin; it has no Xilem view (Xilem's #1710). What it lacks for us is a stepper by itself, beside a field of our own.
- *Two versions at once*: Masonry does re-export the Parley it uses (`masonry::parley`, which our own code uses). That we build 0.13 beside its 0.12 is our choice. Not worth sending.
- *A pointer event in a child reaches the parent afterwards*: this is written down (`masonry_core/src/doc/pass_system.md`, "event bubbling", and the documentation of `on_pointer_event`). What we did not find is how a parent tells an event meant for a child (`ctx.target()`).
- *Lines of different widths*: we already break a line at a time with Parley's own `BreakLines`, so a width for each line can be had; Parley's #99 (floated boxes, closed) and #325 (custom line positioning, open) are about this. To be read again at 0.14 before it is sent, and said as what is still awkward (a line's height is not known until it is broken).
- *An attached subwindow replaced by another of the same type*: no cause found and nothing small that shows it. Not ready until there is.
- *With two GPUs*: not a fault, and `main` has since changed how devices are chosen (#1886). Not worth sending.
- *The drop-shadow filter*: "ten to forty times" does not say which build it was measured in. Vello tracks blurs and filters in #476.
- *Kurbo: no path offset*: Kurbo 0.13.1 has `expand_path` and `expand_path_signed` (`expand.rs`), which expand a filled path with joins; we did not know of them and have not tried them for the two sides of a double line. Not to be sent until that is tried.
- *What a drag allocates*: counted in a debug build, in the test harness, at an `imaging` that `main` has since moved on from (#1893). To be counted again before it is sent.

**Changed on `main` since our pin:**

- *Tooltips*: `main` has tooltip events now (#1889: `Widget::accepts_tooltips`, `Update::TooltipRequested`, `Button::with_tooltip`). Our entry describes what was there two days before.
- *Keys nothing wanted*: `main` has a hook for them in the driver (#1895: `RenderRootSignal::UnhandledTextEvent`, `AppDriver::on_root_text_event`). Xilem does not use it yet, and the focus fallback is still set only in `on_start`, for the windows there are then, so the fault stands at 0.5.0. Fonts an application registers are given to windows in the same place, and so, it would seem, not to a window made later: read, not met.

**Reported or tracked upstream already** (ours would be a comment there, not a new report):

- The clipboard under Wayland: Xilem's #1419, open.
- Menus, tooltips, dialogs that keep the rest of the window off, popovers: #1343, "Tracking issue for layers and menus", open, whose plan (a menu layer, a tooltip layer, a dialog layer) covers most of what we built by hand.
- Masonry widgets with no Xilem view (`Selector`, `StepInput`): #1710, open. Missing widgets: #1109.
- A light theme, and the size and font of text set once for the whole program: #1765 and #1768, open (#1535 and #1819 closed).
- A window not painted until it is resized: #1463 (closed, January 2026) was this on a Wayland compositor. On `main` a frame skipped as occluded still asks for no other, as far as the source reads.

**Stands at 0.5.0, by the source, and not found in the tracker:** a window made later gets no focus fallback; the program ends only after a window's event; `log` is not bridged; the paste key is taken before Masonry sees it; a store to the clipboard is unwrapped; a checkbox has no getter; a slider says nothing when let go; `ButtonPress` has no count or modifiers; no ellipsis in `LineBreaking`; `canvas` draws only on rebuild; the harness's `inspect_widgets` visits only the first subwindow; text size is not a property; `tree_arena` defaults to `safe_tree`; a text area in a portal does not ask for its caret to be shown; no way from a view to give a field the focus, to select in it, or to scroll a portal.

**Not in the list, and perhaps worth a line:** closing a window logs two
warnings every time, on macOS and on Linux ("Got a signal for an unknown
window … RequestRedraw", "Got window event for unknown window …
Destroyed"), which look like faults and are not. And the test harness sets
all text in one font of its own (`use_system_fonts: false`), which is
right for tests and is not said where a person painting a window to look
at it would find it.

**Two versions made to be sent** (the owner's word, 5 December 2026): `21a-for-linebender-summary.md`, one page, and `21b-for-linebender-issues.md`, each fault and gap as an issue for Xilem's tracker with its lines in the source at 0.5.0, the comments to add to issues that exist, and what is held back. They are written in the projects' own words (focus, Ctrl+V, subwindow) and not in ours. This file stays the working record. Nothing has been sent.

**What a reader outside will find hard:** the list is in the order we met
things, not the order that matters to them. (Every **Where** points into
our repository, which was private when this was written and is public
since that afternoon: `github.com/hillegass/diagrand`.)

## Faults

### A window that cannot be seen for a moment is never painted

| | |
|---|---|
| **Seen at** | `masonry_winit` at the pin, with wgpu's Metal backend |
| **What happens** | A frame for a window the system says is occluded is dropped (the log says `Skipping frame, swap chain texture not available: 'Occluded'`). A window just made is occluded for a moment. Nothing paints it again until something changes, so if the last change fell in that moment the window stays empty until it is resized. The first window of a program is usually lucky; a second one opened later often is not. |
| **What we do** | Our event loop repaints a window on `WindowEvent::Occluded(false)`. |
| **Suggestion** | Request a redraw when a window stops being occluded, or keep the frame owed when one is skipped. |
| **Where** | `crates/diagrand-app/src/host.rs` |
| **State** | to check |

### A window made after the program starts gets no keys that nothing wanted

| | |
|---|---|
| **Seen at** | `masonry_winit` at the pin |
| **What happens** | A key no widget handles is sent to the window's focus fallback. Only the windows a program starts with are given one. A window made later has none, so a root widget there that listens for shortcuts hears nothing, and nothing tells it that its window has come to the front. |
| **What we do** | Our event loop sets the fallback to the root widget for every window as it is made. |
| **Suggestion** | Give every window a focus fallback, the same way, whenever it is made. |
| **Where** | `Host::give_keys` in `crates/diagrand-app/src/host.rs` |
| **State** | to check |

### The program ends only after the next event from a window

| | |
|---|---|
| **Seen at** | `masonry_winit` at the pin |
| **What happens** | That the application no longer wants to run is looked at when a window's event has been handled, and nowhere else. If the wish to end comes from somewhere that is not a window (for us, a message from a task, carrying Quit from the system's menu bar), an idle program stays up until the pointer next moves over one of its windows. |
| **What we do** | The application sets a flag of our own, which our event loop looks at after every event of any kind. |
| **Suggestion** | Look after user events and after messages from tasks too. |
| **Where** | `host::Ended` in `crates/diagrand-app/src/host.rs` |
| **State** | to check |

### An attached subwindow replaced by another of the same type is forgotten

| | |
|---|---|
| **Seen at** | Masonry at the pin |
| **What happens** | When a widget replaces one attached subwindow (a layer over the window) with another of the same widget type, the new one does not appear. |
| **What we do** | Remove the old one first, then add the new. |
| **Suggestion** | Unknown: we did not find the cause. Worth a small reproduction. |
| **Where** | `MenuBarWidget::show` in `crates/diagrand-masonry-extras/src/menu_bar.rs` |
| **State** | to check |

### The drop-shadow filter draws the thing as well as its shadow, and is slow on the CPU

| | |
|---|---|
| **Seen at** | `vello_cpu` 0.4.0, and the painter Masonry uses at the pin |
| **What happens** | Two things. The filter gives the shadow with the thing itself drawn over it, where we wanted the shadow alone (a shadow under a see-through shape shows through it). And on the CPU it took ten to forty times as long as doing it by hand: painting the silhouette small, keeping only how much of each pixel is covered, and blurring that with three passes of a box, which gives the same picture to within a level or so. We also could not tell, short of trying it and perhaps crashing, whether the GPU renderer supported the filter at all. |
| **What we do** | Shadows are lowered to small bitmaps before the list reaches the painter. |
| **Suggestion** | A way to ask for the shadow alone. A blur worked out at a resolution suited to its softness, since a soft shadow has no detail to lose. And a way to ask a renderer what it supports before using it. |
| **Where** | `crates/diagrand-render/src/lower.rs`, where the test `the_quick_shadow_is_the_shadow_the_renderer_makes` holds the two pictures alike |
| **State** | to check |

### On Linux: what other crates log is lost

| | |
|---|---|
| **Seen at** | Masonry at the pin, on Linux (COSMIC, Wayland), 2 December 2026 |
| **What happens** | `try_init_tracing` sets up a `tracing` subscriber, and nothing passes on what crates write through the `log` crate. `rfd` reported through `log` that it could not start the program it shows its message dialog with, and `wgpu` says through `log` which GPU it chose; neither reached the terminal or the full log file. We found the first by reading `rfd`'s source, after a window would not close. |
| **What we do** | Nothing yet. |
| **Suggestion** | Bridge `log` into the subscriber (`tracing-log`'s `LogTracer`), at least at warnings and above. A dependency failing quietly is exactly what the log is for. |
| **Where** | `host.rs`, which calls `try_init_tracing` |
| **State** | to check |

### On Linux: with two GPUs, the window is drawn on the lesser

| | |
|---|---|
| **Seen at** | `masonry_winit` at the pin, on Linux, 2 December 2026, a laptop with an Intel and an NVIDIA GPU |
| **What happens** | The renderer asks wgpu for an adapter with `initialize_adapter_from_env_or_default`, giving no preference, and wgpu took the Intel one: no process of ours was on the NVIDIA card. For drawing diagrams that is no loss, and it saves the battery. |
| **What we do** | Nothing. `WGPU_POWER_PREF=high` asks for the other, because the environment is honoured. |
| **Suggestion** | Say in the documentation which GPU is chosen and how to change it, and perhaps let the application state a preference. |
| **Where** | `masonry_winit/src/vello_util.rs` at the pin |
| **State** | to check |

### The primary key and V never reach the application as a key

| | |
|---|---|
| **Seen at** | `masonry_winit` at the pin, on Linux (COSMIC, Wayland), 3 December 2026 |
| **What happens** | The event loop looks at every key before Masonry does, and Control+V (Command+V on a Mac) is never passed on: it reads the system's clipboard and sends `TextEvent::ClipboardPaste` with what it found instead, or, if the clipboard cannot be read, logs a warning and sends nothing. An application whose Paste is not a paste of text (ours pastes shapes, from a clipboard of its own) never hears the key. The owner found that Ctrl+V did nothing while Edit ▸ Paste worked; the full log showed a `ClipboardPaste` where the key should have been. The code says itself that it is a stopgap ("TODO - Detect in Masonry code instead"). |
| **What we do** | The widget at the root that turns keys into commands takes a `ClipboardPaste` that nothing wanted as the primary key and V (`shortcuts.rs`). If the clipboard cannot be read, the key is still lost. |
| **Suggestion** | Pass the key on as a key, and let a text field that wants the clipboard ask for it; or at least send the key when the paste is not handled. |
| **Where** | `masonry_winit/src/event_loop_runner.rs` at the pin, in the handling of `WindowEventTranslation::Keyboard` |
| **State** | to check |

### On Linux the clipboard is X11's, and only the key can read it

| | |
|---|---|
| **Seen at** | `masonry_winit` at the pin, with `copypasta` 0.10, read on Linux (COSMIC, Wayland), 4 December 2026 |
| **What happens** | The event loop's clipboard is `copypasta`'s `ClipboardContext`, which on Linux is its X11 clipboard: under Wayland it works only through XWayland, and where that cannot be reached it is silently a clipboard that holds nothing (`NopClipboardContext`), so copy and paste do nothing and nothing says why. `copypasta` has a Wayland clipboard, but it wants the display's handle, which the loop has and does not give it. Storing (`RenderRootSignal::ClipboardStore`) unwraps the result, so a clipboard that refuses would end the program. And there is no way for a widget to ask for what the clipboard holds: it comes only with the paste key, so Edit ▸ Paste, chosen with the pointer, cannot paste words copied in another program. |
| **What we do** | Words copied while typing are put on the system's clipboard (`set_clipboard`) and also kept, with their styles, by the program (`COPIED` in `crates/diagrand-app/src/rich.rs`); the menu's Paste pastes those. The key pastes what the system's clipboard holds. Whether words pass to and from other programs on the owner's machine has not been seen. |
| **Suggestion** | Use the Wayland clipboard under Wayland (the display handle is to hand); log when no clipboard could be had; do not unwrap a store; and let a widget ask for the clipboard's contents, to be delivered as a `ClipboardPaste`. |
| **Where** | `masonry_winit/src/event_loop_runner.rs` at the pin, where `clipboard_cx` is made and where `ClipboardStore` is handled |
| **State** | to check |

## Things that are missing

Listed in the order they cost us. Each is something we built, and would
rather have used. Those marked *ours to offer* are written to be given
(`crates/diagrand-masonry-extras`, whose `README.md` says on what terms).

| Missing | What we did | State |
|---|---|---|
| **A menu bar in the window, and menus that drop from it** | `MenuBarWidget` and `MenuPopup`, on the subwindow layer, with check marks, separators, disabled rows and the keyboard. No submenus yet. *Ours to offer.* | to check |
| **Keyboard shortcuts for the whole window** | `ShortcutsWidget`, at the root, which turns the keys nothing inside wanted into commands. It relies on a key going to the focused widget and then outward. *Ours to offer.* | to check |
| **Commands as data** | One description of a menu (label, shortcut, enabled, checked) that feeds the in-window bar, the system's menu bar on a Mac and the shortcut table. No toolkit types in it. *Ours to offer.* | to check |
| **Knowing when the focus comes into part of the window, from Xilem** | `FocusWatch`, a wrapper that reports focus coming inside it or leaving. We need it to know a text field is being typed in, so that single-key shortcuts stand down. A Xilem view has no way to hear this of the widgets inside it. *Ours to offer.* | to check |
| **An icon from paths** | `Icon` and `Glyph`: a few paths written as SVG path data, scaled to any size and painted in one color, with a description for accessibility. Masonry shows bitmaps (`Image`) and, in Xilem, SVG through another crate; for the dozen monochrome icons a toolbar needs, paths in one color that follow the button's state are lighter and sharper. *Ours to offer.* | to check |
| **Tooltips that stay while the pointer is on the control** | `Tooltipped`: a wrapper that waits half a second, shows a few words under the control (or over it at the foot of the window), keeps them inside the window, and shows the next control's at once while the pointer moves along a row. Masonry's own `Tooltip` subwindow is only the box, and takes itself down on any movement of the pointer, which suits a tooltip at the pointer but not the words of a button. Two things made ours harder than it need be: a widget cannot ask how big the window is, so the box learns it from the context size it is measured with and then moves itself (`reposition_subwindow` from a deferred change in `layout`); and what is shared between tooltips (that one has just shown) had to go in a thread-local, there being nowhere in the window to keep it. *Ours to offer.* | to check |
| **A color picker** | `ColorPicker`: saturation and brightness, hue, opacity, reporting as the pointer moves. *Ours to offer.* | to check |
| **Changing a window's size after it is made, from Xilem** | Xilem states a window's size once. We wrap its driver and ask winit ourselves after each thing the driver does. On Linux Xilem also warns, each time a window is asked to change size: "attempted to change inner_size attribute after window creation, this is not supported". | to check |
| **The system's clipboard for anything but plain text** | Not attempted yet: our clipboard is within the program. | to check |
| **Modal dialogs and sheets** | For files, the system's, through `rfd`, shown from a worker thread. For our own export sheet, a `zstack` of the window, a veil and the sheet: the veil keeps the pointer off what is under it, but nothing keeps the keys off, so the application has to drop every command itself while the sheet is up. A modal layer that takes the keys as well as the pointer would be the thing. On Linux the question about saving is now a sheet of ours as well: `rfd` asks such a question there by starting zenity, which is often not installed, and then answers Cancel without showing anything. Two smaller points met on the way: a child of a `zstack` is given the whole of the stack to fill, so a sheet meant to be as tall as its contents has to be wrapped in spacers; and `sized_box` can fix a size but cannot say "as large as there is room for", so a veil is a column of a row of a spacer. | to check |
| **A button that says which click in a row it was, and which keys were held** | `PressWatch`, a wrapper round the button that hears the release after it and reports the count and the modifiers; the button goes on reporting its own press. Masonry's `ButtonPress` has only the pointer button, so a double click and a click with Shift, which keep a tool in a drawing program, could not be told from a click. Adding `count` and `modifiers` to `ButtonPress` would serve as well. *Ours to offer.* | to check |
| **A label that wraps inside a button** | A button measures what it holds at its natural size, so a label in it runs past the edge of a column of fixed width even when the column is narrower; and a label's lines overflow unless it is told `LineBreaking::WordWrap`. The panel of styles gives each row's words a fixed width and sets them to wrap (`styles_panel` in `crates/diagrand-app/src/view.rs`). Seen on Linux, 2 December 2026. | to check |
| **A layer that lets presses through where it has nothing** | Every widget accepts the pointer unless it says otherwise, and a `Flex` does not say so, so the empty space of a column laid over the window (to place a panel at a spot, in a `zstack`) takes every press and swallows it: while our panel of styles was open, nothing else in the window could be pressed. We made the layer hear presses and put the panel away (`styles_panel` in `crates/diagrand-app/src/view.rs`), which suits a pop-up; a pop-up that let presses through, or a way to say that a container's empty space is not there for the pointer, would have been the thing. Seen on Linux, 2 December 2026. | to check |
| **An editor for text of several styles** | Masonry's `TextArea` is built on Parley's `PlainEditor`, which holds one style for all its text, so a word cannot be bold in the middle of a line, and typing over styled words loses them. We built our own (`RichEditor` in `crates/diagrand-app/src/rich.rs`), laying the text out with our own code and finding where a caret stands from the clusters of Parley's runs; Parley's `Selection` and `Cursor` work on any layout, but a layout aligns all its lines alike, so paragraphs aligned differently need a layout each, which those types do not span. A rich editor in Masonry, or a `PlainEditor` that could hold ranged styles, would have spared this. Seen on Linux, 2 December 2026. | to check |
| **A text area that keeps its caret in sight** | A `TextArea` of several lines inside a `Portal` scrolls with the wheel, but does not ask for its caret to be scrolled to (`request_scroll_to`): typing at the foot of what can be seen goes on out of sight, and so does moving the caret down with the arrow keys. It tells the system where the caret is for the input method (`set_ime_area`), so it knows the place. We wrapped the field in a widget that hears its `TextAction::Changed` in `on_action`, finds the line the text first differs on, and asks for that line to be scrolled to, reckoning a line's height from the field's own (`FocusWatch::with_following` in `crates/diagrand-masonry-extras/src/focus_watch.rs`); which cannot follow a caret moved without an edit, and wants text that does not wrap. Seen on a Mac, 5 December 2026, at the pinned commit, by reading `text_area.rs`: nobody has yet typed in it. | to check |
| **Showing a place in what scrolls, and selecting in a field, from a view** | Masonry's `Portal` can be asked to show a rectangle (`pan_viewport_to`) and its `TextArea` to select a range (`select_byte_range`), but only by whoever holds the widget; Xilem's `portal` and `text_input` views offer neither, and a widget can ask to be scrolled to only while it handles an event or an action (`request_scroll_to` is not on `MutateCtx`), so a view cannot have it done on a rebuild. To select the lines of a long text that an error is about and bring them into sight we wrote `portal` again with the asking added (`scrolling` in `crates/diagrand-ui-kit/src/scrolling.rs`) and reached the text area through the widget wrapped round the field (`FocusWatch::select`). Seen on a Mac, 5 December 2026, at the pinned commit. | to check |
| **A pop-up list for an inspector** | Masonry has `Selector`, a combo box of words that drops a list below itself. An inspector wants more: a picture beside each choice (arrowheads, kinds of line), separators and rows that cannot be chosen, the list opened with the choice in force over the button (Cocoa's way, so the eye does not move), a press dragged to a row to choose it, the keys and type-ahead, scrolling for a long list, and a way to show that no one choice is in force ("Mixed"). We built `PopupButton` and `PopupList` on the pattern of our menu bar's pop-up (`crates/diagrand-masonry-extras/src/popup_list.rs`). `inspect_widgets` in the test harness does not reach subwindows, which a test of such a list wants. Seen on Linux, 2 December 2026. *Ours to offer.* | to check |
| **A slider that says when it is let go** | Masonry's `Slider` reports `SliderMoved` as it moves and nothing when the pointer is let go, so a value tried on the drawing as it is dragged cannot be kept as one step at the end. We wrote `Slider` (`crates/diagrand-masonry-extras/src/slider.rs`), which reports each value with whether it is done, as our color picker does. A `done` in `SliderMoved`, or an action on release, would serve. Seen at the pin, on Linux, 3 December 2026. *Ours to offer.* | to check |
| **A stepper** | Masonry has `StepInput`, a whole field for a number with buttons to step it and dragging (and no Xilem view for it), but no stepper by itself, the narrow control beside a field of one's own whose upper half makes the number more and lower half less; a pair of buttons does the work in twice the room, which a narrow inspector cannot spare. We wrote `Stepper` (`crates/diagrand-masonry-extras/src/stepper.rs`): a square cut from corner to corner, + in the upper right and − in the lower left (the owner's design, since each triangle has more room round its middle than a half cut across), its marks drawn as lines so as not to depend on a font. It does not yet repeat while held. Seen at the pin, on Linux, 3 December 2026. *Ours to offer.* | to check |
| **Putting a popover beside a control, inside the window** | A widget cannot ask how big its window is, so a panel opened from a control in the inspector could not tell whether it would run off the bottom. We wrote `Beside` (`crates/diagrand-masonry-extras/src/beside.rs`), a layer over the whole window that lays its child out at the size it wants and puts it beside a rectangle, moved to stay inside; `PressWatch` now says where its widget is in the window so that the rectangle can be had. A popover in Masonry anchored to a widget, or the window's size in the contexts, would have done. Seen at the pin, on Linux, 3 December 2026. *Ours to offer.* | to check |
| **Tabs, a tree view, context menus, submenus, popovers, drag and drop, cursors of our own** | Not built yet; done without. **Drag and drop from one widget to another was wanted on 5 December 2026** (Xilem at the pinned commit): a piece of a stencil dragged from a panel at the side onto the canvas, as OmniGraffle has it. Nothing carries a drag from the widget pressed to the one it is let go over. What served in the end, the same day, was that a widget which does not hold the pointer leaves the moves and the release to whatever is under them: the piece's tile is made no button (a button holds the pointer), its press is heard as it goes down, and the canvas, told that something is in hand, follows moves and takes a release it had no press for (`stencils.rs`, `show_placing` in `canvas.rs`). It works, but it rests on reading the event pass, which nothing in the interface promises; and a tile that is no button has none of a button's looks or its keys. Rows dragged within one list we built ourselves (`DragList`). **Xilem's `split` served as it comes** (5 December 2026, the stencil library's two parts): up and down, a share to begin with, least lengths, a bar that slides and stays where it is left when the view is built again. What we would ask of it: the bar's colors are constants of the toolkit's dark look (`ZYNC_500` and its neighbours in `masonry/src/widgets/split.rs`) and no property or theme reaches them, so on a light panel the bar is darker than anything round it; and the bar cannot hold a view of ours, so a title and a button meant to be on the bar are in a row under it. **And a row cannot be brought into sight from a view** (the same day, the stencil library's outline): closing what was open above a row takes its height from above, the panel that scrolls keeps its place, and the row pressed goes out of sight. A widget may ask to be scrolled to (`request_scroll_to_this`), but only while it handles an event, which is before the window is built and laid out again; there is nothing a view can say to have its widget shown once that is done. | to check |
| **Xilem views for Masonry widgets that have none** (number field with stepper, dropdown, tooltip, when we looked on 30 November 2026) | Done without. | to check |

### Kurbo: no path offset, and a stroke's outline is not one to cut with

| | |
|---|---|
| **Seen at** | `kurbo` 0.13.1, 4 December 2026 |
| **What happens** | A double line (two strokes with an empty gap between) wants the line's path moved sideways. Kurbo offsets one cubic (`offset_cubic`) but not a path with its corners. The outline `stroke` gives cannot be used to cut the gap out instead: on the inside of each corner it goes to the point of the path itself and back, which fills a nonzero winding correctly but leaves overlaps that, used as a hole, would mark the gap. |
| **What we do** | Flatten the path and move each point along the mitre of its two segments (`offset` in `crates/diagrand-render/src/build.rs`), then stroke each side thinly. |
| **Suggestion** | A path offset with joins, as `stroke` has; or a note in `stroke`'s documentation that its outline is meant only to be filled with the nonzero rule. |
| **State** | to check |

### An action from a widget removed by the action before it is an error

| | |
|---|---|
| **Seen at** | Xilem at the pin, on Linux, 4 December 2026 |
| **What happens** | One pointer event can give two actions: a button's, and then that of a widget round it that watches presses. If the first makes the application take the panel away, the second is still delivered, and Xilem logs `Got action … for unknown widget. Did you forget to use with_action_widget?`, at the level of an error. Nothing is wrong, and the hint points the wrong way. |
| **What we do** | Our watching widget reports on the press going down, before the button acts (`PressWatch::on_down` in `crates/diagrand-masonry-extras/src/press_watch.rs`). |
| **Suggestion** | Drop, at the level of a debug message, an action from a widget that was removed while the event that made it was being handled; or say in the message that this is one way it comes about. |
| **State** | to check |

### A field that appears cannot be given the keys from the view

| | |
|---|---|
| **Seen at** | Xilem and Masonry at the pin, 4 December 2026 |
| **What happens** | A name in a list becomes a field when it is double-clicked, and the field should have the keys at once, its words selected. Only an event or an action context can ask for the focus (`request_focus`, `set_focus`); a widget just added gets `Update::WidgetAdded` with an update context, which cannot, nor can a timer; and a Xilem view, which makes the field, has no way to ask at all. |
| **What we do** | The application notes the field's label, and our own event loop, after the driver has handled the action and the view is built again, finds the field in the render root and calls `RenderRoot::focus_on`, selecting its words with `TextArea::select_byte_range` (`Focuses` and `focus_field` in `crates/diagrand-app/src/host.rs`). |
| **Suggestion** | Let a widget ask for the focus when it is added (on `WidgetAdded`), and give Xilem's `text_input` a way to say it should take the focus, and select its words, when it is built: what HTML calls `autofocus`. |
| **State** | to check |

### A label cannot end in an ellipsis

| | |
|---|---|
| **Seen at** | Masonry at the pin, 4 December 2026 |
| **What happens** | `LineBreaking` offers wrapping, clipping and overflowing. A name in a narrow list, cut short, should end in "…" so that it is plain that there is more; clipping cuts through a letter and says nothing. |
| **What we do** | A label of our own that sets its words with Parley and, given too little room, finds by halving the furthest character after which "…" still fits (`ElidedLabel` in `crates/diagrand-masonry-extras/src/elided_label.rs`). It could be given to Masonry. |
| **Suggestion** | An ellipsis as a fourth `LineBreaking`, or as an option of `Clip`; and for wrapped text, a most number of lines after which the last ends in one. |
| **State** | to check |

### A widget cannot see where the widgets inside it are

| | |
|---|---|
| **Seen at** | Masonry at the pin, 4 December 2026 |
| **What happens** | A list whose rows are dragged must know where every row is, to tell where one is let go; but its rows lie at several depths inside it (Xilem's flex columns within flex columns), and a widget can reach only its own children, and those only as raw pods. Nor can a widget paint over a child except in its own `post_paint`, which was enough here. |
| **What we do** | Each row is wrapped in a widget that notes its own place in the window (`bounding_box` in `compose` and `paint`) under a key, in a table shared with the list round them all (`DragRow`, `DragList`, `RowPlaces` in `crates/diagrand-masonry-extras/src/drag_list.rs`). The list hears the presses and moves as they bubble up from the row's button, which holds the pointer. |
| **Suggestion** | A way for a widget to look up its descendants' places from an event (a `QueryCtx` over the subtree), or a list widget that takes drags as a matter of course. |
| **State** | to check |

## Parts of the interface that led us astray

### `MessageResult::RequestRebuild` looks like the right answer and is not

A view of our own that calls back into the application answered
`RequestRebuild`. That rebuilds what the window showed before; it does not
ask the application what it shows now. Only `Action` does. Nearly everything
still seemed to work, because something else soon caused a proper rebuild. It
failed only where nothing followed: a window coming to the front left the
menus as they were. It took a day to find.

**Suggestion:** say in the documentation of `MessageResult` which of them has
the application's state read again, with the case of a view that has changed
the state through a callback. Perhaps a name that says more than
`RequestRebuild`. **Where:** `told` in `crates/diagrand-app/src/tests/mod.rs`
holds every view of ours to it. **State:** to check.

### A checkbox does not say whether it is ticked

| | |
|---|---|
| **Seen at** | Masonry at the pin, on Linux, 4 December 2026 |
| **What happens** | `widgets::Checkbox` can be set ticked or not (`set_checked`) but has no way to be asked which it is, so a test that finds a checkbox cannot say what it shows. |
| **What we do** | Our test reads the property the tick stands for instead (`a_line_shows_what_may_connect_in_the_properties_tab` in `crates/diagrand-app/src/tests/inspecting.rs`). |
| **Suggestion** | A `checked()` getter, as the slider and the text input have their values. |
| **State** | to check |

### `canvas` paints only when the view is built again

| | |
|---|---|
| **Seen at** | Xilem at the pin, on Linux, 4 December 2026 |
| **What happens** | `xilem::view::canvas` calls its drawing closure in `rebuild` and not in `build`, so what it shows the first time it is built is nothing; it asks to be built again when it learns its size (`CanvasSizeChanged`, answered `MessageResult::RequestRebuild`), and in the running program that comes at once. A test that builds a view and renders it sees an empty canvas, and a test that passes the widgets' actions to the views gets an answer that is not an action. |
| **What we do** | The tests' `painted` builds the window once more after laying it out, and `driven` lets that answer pass (`crates/diagrand-app/src/tests/mod.rs`). |
| **Suggestion** | Draw in `build` too, with whatever size is known, or say in the view's documentation that the first picture comes with the first rebuild. |
| **Where** | The equation panel's picture, `equation_panel` in `crates/diagrand-app/src/view.rs` |
| **State** | to check |

### A pointer event in a child reaches the parent afterwards

A press inside a `TextArea` that is the child of our canvas widget also
arrived at the canvas, which took it for a press on the canvas and ended the
typing. The parent has to compare `ctx.target()` with its own id. This is
reasonable once known. That events bubble is written down
(`masonry_core/src/doc/pass_system.md`); how a parent tells an event meant
for a child is what we did not find.

**Suggestion:** document the order in which a pointer event visits widgets
and how a parent tells an event meant for a child, in the `Widget` trait's
documentation, with an example of a widget that has an editable child.
**Where:** `on_pointer_event` in `crates/diagrand-app/src/canvas.rs`.
**State:** to check.

### A menu that opens takes the focus from what was being typed in

Opening a menu of our menu bar, or one of our pop-up lists, gave the focus
to the menu's subwindow. The canvas took the focus leaving it as the end of
the typing, so a command from the Format menu found no words selected to act
on. We made a menu borrow the focus and give it back when it closes
(`lent_from` in `MenuBarWidget`, `MenuPopup` and `PopupButton`), and the
canvas asks whether a menu is open before it ends the typing
(`a_menu_is_open`). Two smaller things made this harder: `set_focus` can be
called only from an event or an action, not where a subwindow is made; and
nothing tells a widget why it lost the focus.

**Suggestion:** a way for a pop-up subwindow to take the keys without taking
the focus from its owner, as menus do on every desktop; or failing that, a
reason given with the loss of focus. **Seen at:** the pinned commit.
**Where:** `crates/diagrand-masonry-extras/src/menu_bar.rs`,
`popup_list.rs`, and `on_pointer_event` and the focus handling in
`crates/diagrand-app/src/canvas.rs`. **State:** to check.

### A column left to find its own width takes its widest row's

A panel laid out as a column of rows grew as wide as its widest row would
like to be and stretched every other row to that, off the side of the panel
and under whatever was beside it. It happened three times before we wrapped
every panel in a box of a stated width, with the scrolling held to one
direction. We may simply not have found the intended way.

**Suggestion:** an example in the layout documentation of a sidebar of fixed
width with rows that must fit it, since every application has one.
**Where:** `panel` in `crates/diagrand-app/src/rows.rs`. **State:** to check.

### The loop can be run by the application, but only by copying it

That `masonry_winit` lets a program run the event loop itself is what made
the three faults above survivable, and we are glad of it. But doing so meant
copying its `MainState` and keeping the copy in step by hand at every change
of the pin.

**Suggestion:** hooks on the loop it has (before and after an event; when a
window is made) would have served for all three, and would outlast the
faults. **Where:** `crates/diagrand-app/src/host.rs`. **State:** to check.

### A theme is a table to be copied and altered, widget by widget

To give the window a light look we took `theme::default_property_set()` and
set again, for each kind of widget, each property that named a dark color,
with its layers for hovered, focused, pressed and disabled. It works, and
`DefaultProperties` passed to the window (and to the test harness, which is
what made it possible to look at) is the right mechanism. But the colors
are constants used directly in that function (`ZYNC_800`, `TEXT_COLOR`), so
there is no saying "the same, with these seven colors"; and the size of
text is not in the table at all (`TEXT_SIZE_NORMAL` is the default of each
label and field), so making words smaller meant a wrapper of our own round
every label and button.

**Suggestion:** build the default table from a small struct of colors and
sizes that can be given, with a light one beside the dark; and let the size
of text be a property like the rest. **Seen at:** Masonry at the pin.
**Where:** `crates/diagrand-ui-kit/src/theme.rs`; `label` and `text_button`
in `crates/diagrand-app/src/rows.rs`. **State:** to check.

## Text

### Lines of different widths

Text in a shape that is not a rectangle (a diamond, a circle) has a
different width for each line. We lay such text out a line at a time,
asking again for each line with the room the outline leaves at that height,
and moving a line down when its height turns out greater than was guessed.
It works, and a fault in it was hidden by one machine's default font and
found by another's.

**Suggestion:** layout in Parley that takes a width for each line (a
function of the line's top and height), which is what text in a shape, round
a picture or in columns of unequal width all need. **Seen at:** Parley
0.13.0. **Where:** `layout_in` in `crates/diagrand-text/src/layout.rs`.
**State:** to check.

### Two versions at once

Xilem at the pin uses Parley 0.12 and we use 0.13. Both are built. Glyph
runs pass between them only because the font data type they share happens
to be the same. The toolkit does re-export the version it uses (`masonry::parley`), so
this is ours to mend and nothing to send. **State:** settled, 5 December
2026: not theirs.

### Fontique: finding a family by name loads every font in it

| | |
|---|---|
| **Seen at** | Fontique 0.13.0, on Linux (fontconfig), 4 December 2026 |
| **What happens** | `Collection::family_by_name` reads every font file of the family the first time it is asked for, so going through `family_names()` and asking for each, to find a face by its PostScript name, took 0.15 to 0.2 s on a machine of 306 families: most of what any command that set text cost, for a document whose fonts the machine lacks. `family_names()` itself is cheap, which is not plain from the two names. |
| **What we do** | Look through every face only when some family's name could be in the PostScript name asked for (`Fonts::might_have` in `crates/diagrand-text/src/layout.rs`); otherwise fall back at once. |
| **Suggestion** | Say in the documentation of `family_by_name` that it loads the family's fonts; and a way to find a face by its PostScript name without loading every family, as fontconfig itself can (`FC_POSTSCRIPT_NAME`). |
| **State** | to check |

## What worked well

Worth saying, since it is why we are still here.

- **`masonry_testing::TestHarness`.** A widget is laid out, sent pointer and key events, typed into, and rendered to pixels on the CPU with no window, subwindows included. Nearly everything our window does is tested this way, and none of it needs a screen. This is the best thing in the toolkit for us.
- **The whole Xilem window can be tested the same way**, by building the view into its widget with a `ViewCtx` made by hand. It works, but we had to find out how. **Suggestion:** a public helper that does this, as `masonry_testing` does for widgets.
- **`vello_cpu` renders to a bitmap with no GPU and no display.** Our command-line tool draws anywhere because of it.
- **Kurbo.** Every outline, route and hit test we have is built on it, and it has never been the problem.
- **Fallback to a font that has the glyph**, in Parley and Fontique, with enough said about what was chosen that we can report it to the user.
- **One painter interface under the screen and under the tests**, so that what the tests render is what the window shows.
- **On Linux it came up the first time.** Built on a Mac for a month and never run on Linux, the window opened on Wayland (COSMIC) on the first try on 2 December 2026, drew correctly, and ran several windows; every test passed at once. Neither fault found that day was the toolkit's.

## Building a view overflowed the stack (3 December 2026)

Seen at Xilem `0703de2`, in a debug build, in `masonry_testing`'s harness
on a test thread (Rust's 2 MiB stack). The window's inspector is one view
of a tuple of `Option`s of tuples of views, and adding one more tab's parts
to it took `View::build` past the stack: "has overflowed its stack" in
`tests::arrowheads_and_fonts_are_chosen_from_pop_up_lists`. Boxing each
tab's parts (`WidgetView::boxed`) mended it (`crates/diagrand-app/src/
inspector.rs`, `parts_of`). Nothing warns as a view's type grows toward
that; a note in the docs that deep static views cost stack in debug builds,
and that `boxed()` is the remedy, would have saved the search.

## What a drag allocates (4 December 2026)

Seen at Xilem `0703de2` and `imaging` `f3f932a`, on Linux, in a debug
build, counted with valgrind's DHAT and with a counting allocator in a test
that drove the whole window through `masonry_testing` (a press on a shape,
thirty moves; each move: the event, the messages, the views built again,
`redraw`, and again when the worker's drawing came back). Once our own
waste was taken out (from about 7,250 allocations a move to 2,890), about
1,100 of what was left happened with none of our code on the stack. State:
to check, all three.

- **The painter copies every path it is lent.** `Painter::stroke` and
  `fill` take a borrowed shape, and the recording makes it owned
  (`GeometryRef::to_owned`, `StrokeRef::to_owned`, `FillRef::to_owned` in
  `imaging/src/paint.rs`); a glyph run is collected into a new `Vec` the
  same way (`record.rs`, `glyph_run`). A widget that paints a whole drawing
  copies every path of it at every paint: about 470 of the 670 allocations
  of a paint of our canvas, which draws a dozen shapes, their lines and
  rulers. `replay` of a scene recorded once does not help, since replaying
  copies the same way. **Suggestion:** paths shared by reference count in
  the recording, or a way to append a retained scene by reference, so that
  a picture that has not changed costs nothing to paint again. **Where:**
  `paint` in `crates/diagrand-app/src/canvas.rs` and `replay` in
  `crates/diagrand-app/src/replay.rs`.
- **Finding a widget allocates.** `tree_arena` is built with its
  `safe_tree` feature, whose `get_id_path` makes a `Vec` each time a widget
  is found by id; Masonry's passes find widgets often (`parent_of` in
  `merge_state_up` and the mutate pass, `is_child_stashed` in the
  accessibility pass): about 280 allocations a move, in a window of a few
  hundred widgets. **Suggestion:** a path kept or walked without
  collecting, or the faster tree as the default.
- **The accessibility tree is cloned whole** in the harness
  (`TreeUpdate::clone`, `accesskit::Node::clone`): about 60 a move. This
  may be the harness only.

What worked well: Xilem's diffing itself was cheap (`rebuild` of the whole
window was 40 to 60 allocations); everything that was dear in building the
views was what our own code did to make them.

## Sent, and what came of it

Nothing has been sent yet.
