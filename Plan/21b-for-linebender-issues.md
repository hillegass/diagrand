# Issues for linebender/xilem, ready to enter

Each entry below is one GitHub issue: a title, and a body to paste. All are
for **linebender/xilem**, which holds Xilem, Masonry, `masonry_winit` and
`masonry_testing`. Line numbers are at `0762143` (the 0.5.0 release); each
was read in the source there and searched for in the tracker on 5 December
2026 without finding a duplicate. Search once more before entering one.

Three groups follow the new issues: comments to add to issues that exist
already, things to hold back until they are checked again, and what was
left out.

`[OS]` in a body stands for the line to fill in: "macOS 26.x, Apple
silicon" or "Pop!_OS 26.04, COSMIC, Wayland".

---

## New issues

### 1. masonry_winit: a window whose frame is skipped as occluded is never repainted

````markdown
**Version:** 0.5.0 (`0762143`). **Platform:** macOS, wgpu Metal backend.

A window that has just been created is reported as occluded for a moment.
`acquire_surface_texture` skips the frame
(`masonry_winit/src/event_loop_runner.rs` L709, "Skipping frame, swap chain
texture not available: 'Occluded'") and nothing asks for another. If no
later change happens to request a redraw, the window stays blank until it is
resized. The first window of a program is usually lucky; a second window
opened later often is not.

`masonry_winit` does not handle `WindowEvent::Occluded`.

**Suggestion:** request a redraw on `WindowEvent::Occluded(false)`, or
remember that a frame is owed when one is skipped.

**Workaround:** we run our own event loop and request a redraw on
`Occluded(false)`.

Possibly related: #1463.
````

### 2. xilem: windows created after startup get no focus fallback

````markdown
**Version:** 0.5.0 (`0762143`).

`MasonryDriver::on_start` sets the focus fallback of every root to the
`Passthrough`'s child (`xilem/src/driver.rs` L354–L366). Windows created
later (`create_window`, L160) never get one. In those windows a text event
that no widget handles is not delivered to the root, so a root widget that
implements shortcuts hears nothing, and it is not told when its window gains
focus.

**Suggestion:** set the fallback wherever a window's root is created, not
only in `on_start`.

**Workaround:** our event loop calls `set_focus_fallback` for each window as
it is made.
````

### 3. masonry_winit: `exit` only takes effect after the next window event

````markdown
**Version:** 0.5.0 (`0762143`).

`MasonryState::exit` is read in one place, at the end of
`handle_window_event` (`masonry_winit/src/event_loop_runner.rs` L904);
`handle_user_event` (L922) does not look at it. When the request
to exit comes from somewhere else, the program keeps running until a window
next receives an event.

How we hit it: Quit arrives as a message from a task. Xilem's driver sees
`keep_running() == false` after the resulting `MessageResult::Action` and
calls `ctx.exit()` (`xilem/src/driver.rs` L275), but that runs from a user
event, where the flag is not looked at. An idle app stays up until the
pointer moves over one of its windows.

**Suggestion:** check the flag after user events (actions and proxy
messages) too.
````

### 4. masonry_winit: Ctrl/Cmd+V is consumed before widgets see the key

````markdown
**Version:** 0.5.0 (`0762143`). **Platform:** seen on Linux (Wayland); the
code does the same for Cmd+V on macOS.

In the handling of `WindowEventTranslation::Keyboard`
(`masonry_winit/src/event_loop_runner.rs` L815–L836, under "TODO - Detect in
Masonry code instead"), Ctrl+V (Cmd+V on macOS) is never passed on as a key.
The loop reads the clipboard and sends `TextEvent::ClipboardPaste(text)`
instead; if the clipboard cannot be read it logs a warning and sends
nothing.

An application whose Paste is not a paste of text never sees the shortcut.
Ours pastes shapes from its own clipboard: Edit ▸ Paste worked from the
menu, and the key did nothing.

**Suggestion:** deliver the key event, and let a text widget that wants the
clipboard ask for it; or at least deliver the key when the paste is not
handled or the clipboard cannot be read.
````

### 5. masonry_winit: a failed clipboard store panics

````markdown
**Version:** 0.5.0 (`0762143`).

`RenderRootSignal::ClipboardStore` is handled with
`self.clipboard_cx.set_contents(text).unwrap()`
(`masonry_winit/src/event_loop_runner.rs` L1046). A clipboard that refuses
the store ends the program.

**Suggestion:** log the error instead, as the read path does.
````

### 6. masonry: `try_init_tracing` drops records from the `log` crate

````markdown
**Version:** 0.5.0 (`0762143`). **Platform:** found on Linux.

`try_init_tracing` (`masonry_core/src/app/tracing_backend.rs` L200) installs
a `tracing` subscriber, and nothing forwards records written through `log`.
Dependencies that log that way are silent. Two that cost us time: `rfd`
reports through `log` that it could not start the helper program it shows a
message dialog with, and `wgpu` reports through `log` which adapter it
chose. Neither reached the terminal or the log file.

**Suggestion:** install `tracing_log::LogTracer` alongside the subscriber,
at least for warnings and above.
````

### 7. masonry_winit: closing a window always logs two warnings

````markdown
**Version:** 0.5.0 (`0762143`). **Platform:** macOS and Linux (Wayland).

Every ordinary close of a window logs, at WARN:

```
WARN window_event{window_id=1}: Got a signal for an unknown window id=WindowId(1) signal=RequestRedraw
WARN Got window event for unknown window WindowId(…) event=Destroyed
```

(`masonry_winit/src/event_loop_runner.rs` L1014 and L782.) Both are the
tail of the window that was just removed. Nothing is wrong, but they read
as faults: we were asked about them the first day.

**Suggestion:** drop signals and the `Destroyed` event for a window that was
closed on purpose without a warning, or log them at debug level.
````

### 8. xilem: an action from a widget removed earlier in the same event is logged as an error

````markdown
**Version:** 0.5.0 (`0762143`).

One pointer event can produce two actions: a button's, and one from a
wrapper widget around it. If handling the first makes the app remove that
part of the view, the second is still delivered and Xilem logs, at ERROR:

```
Got action … for unknown widget. Did you forget to use `with_action_widget`?
```

(`xilem/src/driver.rs` L319.) Nothing is wrong, and the hint points the
wrong way.

**Suggestion:** treat an action from a widget that was removed while the
same event was being handled as expected, and log it at debug level; or
mention this cause in the message.
````

### 9. masonry: a `TextArea` inside a `Portal` does not scroll its caret into view

````markdown
**Version:** 0.5.0 (`0762143`).

A multi-line `TextInput` inside a `Portal` scrolls with the wheel, but
typing past the bottom of the viewport, or moving the caret there with the
arrow keys, leaves the caret out of sight. `text_area.rs` never calls
`request_scroll_to`. It does know where the caret is: it reports it with
`set_ime_area`.

**Suggestion:** call `request_scroll_to` with the caret's rectangle whenever
the selection changes.

**Workaround:** a wrapper widget that handles `TextAction::Changed` in
`on_action`, finds the first line that differs, and requests a scroll to an
estimate of that line. It cannot follow a caret that moves without an edit.
````

### 10. xilem: no way to focus a `text_input`, select its text, or scroll a `portal` from a view

````markdown
**Version:** 0.5.0 (`0762143`).

Three things an application wants to do when its state changes, none of
which a view can express:

- **Focus a field when it appears.** A label becomes a `text_input` on
  double-click and should take focus with its text selected. `request_focus`
  exists only on `EventCtx` and `ActionCtx`, so neither the new widget
  (`WidgetAdded` gets an `UpdateCtx`) nor the view can ask.
- **Select a range in a `text_input`.** `TextArea::select_byte_range` exists
  but needs a `WidgetMut`.
- **Scroll a `portal` to show something.** `Portal::pan_viewport_to` exists
  but needs a `WidgetMut`, and `request_scroll_to` is only on `EventCtx` and
  `ActionCtx`, so it cannot be called during a rebuild.

**Suggestion:** an `autofocus`-style option on `text_input`; a way to state
a selection; and a "scroll to" on `portal`, each applied on rebuild when its
value changes.

**Workaround:** our event loop finds the field in the `RenderRoot` after
each rebuild and calls `focus_on`; we wrote a second `portal` view that
calls `pan_viewport_to`.
````

### 11. masonry: `Checkbox` has no getter for its state

````markdown
**Version:** 0.5.0 (`0762143`).

`Checkbox` has `set_checked` but nothing to read the state back
(`masonry/src/widgets/checkbox.rs`), so a test that finds a checkbox with
`inspect_widgets` cannot assert what it shows.

**Suggestion:** `pub fn checked(&self) -> bool`.
````

### 12. masonry: `Slider` gives no action when the drag ends

````markdown
**Version:** 0.5.0 (`0762143`).

`Slider` submits `SliderMoved { value }` while it moves and nothing when the
pointer is released (`masonry/src/widgets/slider.rs` L131). An application
that previews a value during the drag and commits it once, as a single undo
step, cannot tell when to commit.

**Suggestion:** a field on `SliderMoved` saying whether the drag has ended,
or a separate action on release.
````

### 13. masonry: `ButtonPress` carries no click count or modifiers

````markdown
**Version:** 0.5.0 (`0762143`).

`ButtonPress` has only `button` (`masonry/src/widgets/button.rs` L111). A
double-click and a Shift-click cannot be told from a click. Both are common
in a tool palette: double-click keeps a tool selected, Shift-click adds to a
selection.

**Suggestion:** add `count` and `modifiers` from the pointer event.
````

### 14. masonry: ellipsis as a `LineBreaking` option

````markdown
**Version:** 0.5.0 (`0762143`).

`LineBreaking` offers `WordWrap`, `Clip` and `Overflow`
(`masonry/src/properties/line_breaking.rs` L10). A name in a narrow list
that does not fit should end in "…"; `Clip` cuts through a letter and gives
no sign that there is more.

**Suggestion:** an ellipsis variant for single-line labels, and for wrapped
text a maximum number of lines whose last ends in one.

We have a working label that does the single-line case with Parley and can
contribute it.
````

### 15. xilem: `canvas` draws nothing until its first rebuild

````markdown
**Version:** 0.5.0 (`0762143`).

`xilem::view::canvas` calls its draw closure in `rebuild` but not in `build`
(`xilem_masonry/src/view/canvas.rs` L75 and L88). The first picture appears
only after `CanvasSizeChanged` is answered with `RequestRebuild`. In a
running program that follows at once. In a test that builds a view and
renders it, the canvas is empty.

**Suggestion:** draw in `build` too, or say in the view's documentation that
the first picture comes with the first rebuild.
````

### 16. masonry_testing: `inspect_widgets` visits only the first subwindow

````markdown
**Version:** 0.5.0 (`0762143`).

`TestHarness::inspect_widgets` starts from `get_subwindow_root(0)`
(`masonry_testing/src/harness.rs` L1039), so widgets in a menu, a tooltip or
any other subwindow are never visited. A test of a pop-up list cannot find
its rows this way.

**Suggestion:** visit every subwindow's root.
````

### 17. xilem: allow changing a window's size after it is created

````markdown
**Version:** 0.5.0 (`0762143`).

A rebuild with a different `inner_size` logs "attempted to change inner_size
attribute after window creation, this is not supported"
(`xilem/src/window_options.rs` L245) and does nothing. We want a document
window to take the size that suits its document once the document has
loaded.

**Suggestion:** apply the change with `Window::request_inner_size`.

**Workaround:** we wrap the driver and ask winit ourselves after each
action.
````

### 18. docs: say which `MessageResult` reruns the app logic

````markdown
**Version:** 0.5.0 (`0762143`).

A custom view of ours that changed app state in a callback returned
`MessageResult::RequestRebuild`. That rebuilds the view tree from the state
it already had; only `MessageResult::Action` reruns the app logic. The
comment in `xilem/src/driver.rs` (L268–L271) says so, but the documentation
of `MessageResult` (`xilem_core/src/message.rs`) does not. Nearly everything
appeared to work, because some later action soon caused a real rebuild. It
took us a day to find the one case where nothing did.

**Suggestion:** state on each variant whether the app logic is rerun, and
say that a view which has mutated state through a callback must return
`Action`.
````

### 19. docs: deep static view trees overflow the stack in debug builds

````markdown
**Version:** seen at `0703de2`, in a debug build, on a test thread (2 MiB
stack).

A view that is a tuple of `Option`s of tuples of views, an inspector with
several tabs in our case, overflowed the stack in `View::build` once it grew
past a certain size. Boxing each tab's contents with `boxed()` fixed it.
Nothing warns as a view's type grows toward that.

**Suggestion:** a note in the Xilem documentation that large static view
types cost stack in debug builds, and that `boxed()` is the remedy.
````

### 20. masonry_testing: a helper for testing a whole Xilem view

````markdown
`TestHarness` is the best thing in the toolkit for us. We also test our
whole Xilem window with it: we build the view into its widget with a
`ViewCtx` made by hand, wrap it in a `Passthrough`, hand that to the
harness, and pass the actions it pops back to `View::message`. It works
well, but we had to work out how from the driver's source.

**Suggestion:** a public helper that does this (build a `WidgetView` into a
harness, route actions to `message`, rebuild), so that Xilem applications
can be tested the way Masonry widgets are.
````

---

## Comments to add to existing issues

**#1343, "Tracking issue for layers and menus".** We built a menu bar, drop-down menus, pop-up lists, tooltips and popovers on the current subwindow layer. What we needed and did not have:

- A menu or pop-up that takes key events without taking focus from its owner. Opening a menu ended text editing on our canvas, because the editor saw the loss of focus. We made menus borrow focus and return it. A reason given with the loss of focus would also have served.
- A dialog layer that blocks keys as well as the pointer. A `zstack` with a veil keeps the pointer off the rest of the window, but shortcuts still reach it.
- A way for a container to let presses through its empty space. A `Flex` laid over the window to position a panel swallows every press.
- The window's size, available to a widget, so that a popover can stay inside the window.

**#1419, "Clipboard integration doesn't work for Wayland servers without XWayland support".** Two details: `copypasta` has a Wayland clipboard that needs the display handle, which the event loop already has; and when no clipboard can be had the loop falls back to `NopClipboardContext` without logging, so copy and paste do nothing and nothing says why. Also, a widget cannot ask for the clipboard's contents: they arrive only with the paste key, so a Paste menu item cannot paste text copied in another program.

**#1710, "Tracking issue for Masonry widgets and Xilem views".** We wanted views for `Selector` and `StepInput`. We also wanted a bare stepper, a small control beside a field of our own, which `StepInput` does not offer.

**#1768, "Missing core features" (global font settings).** Text size is not a property: `TEXT_SIZE_NORMAL` is the default inside `Label` and `TextArea` (`masonry/src/theme.rs` L43). To make a program's text smaller we wrap every label and button.

**#1765 (light and dark theming).** We built a light theme by copying `default_property_set()` and replacing each dark color, per widget and per state. The colors are constants used directly in that function, so there is no way to say "the same, with these seven colors". A small struct of colors and sizes from which the default table is built would have made it a dozen lines.

---

## Hold back until checked again

- **Kurbo: offsetting a path.** We wrote that Kurbo offsets one cubic and not a whole path. Kurbo 0.13.1 has `expand_path` and `expand_path_signed` (`kurbo/src/expand.rs`), which expand a filled path with joins. We have not tried them for the two sides of a double line. Try that before saying anything.
- **Parley: a different width for each line.** We break a line at a time with `BreakLines` already. Parley has #99 (floated boxes, closed) and #325 (custom line positioning, open), and 0.14.0 is out; we are on 0.13.0. Read 0.14 first, then say what is still awkward, if anything.
- **Fontique: `family_by_name` loads every font in the family.** Seen at 0.13.0 on Linux. Check at 0.14.0.
- **Allocations per frame** (the painter copying every path, `tree_arena`'s `get_id_path`). Counted in a debug build, in the test harness, against an `imaging` that has since been bumped (#1893). Count again in a release build.
- **`vello_cpu`'s drop-shadow filter.** "Ten to forty times slower than a box blur done by hand" does not say which build. Measure again. Vello tracks blurs and filters in #476.
- **Fonts registered at startup.** `on_start` also registers the application's fonts for each root that exists then (`xilem/src/driver.rs` L368–L372). Whether a window created later has them was read, not tried.

## Left out

- A subwindow replaced by another of the same widget type did not appear. We have no cause and no small reproduction.
- With two GPUs the integrated one is chosen. Not a fault.
- Two versions of Parley in our build. That is our choice; Masonry re-exports its own.
- A pointer event in a child also reaches the parent. Bubbling is documented (`masonry_core/src/doc/pass_system.md`).
