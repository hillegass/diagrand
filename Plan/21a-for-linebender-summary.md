# Notes from building a desktop app on Xilem and Masonry

We are building Diagrand, a diagram editor for macOS and Linux (Wayland), on
Xilem. It has several windows, a canvas, an inspector, menus, sheets and a
rich text editor; the window alone is about 50,000 lines of Rust. These are the things we think
you would want to hear. Everything below was read against 0.5.0 (`0762143`);
we build at `0703de2`, nine commits earlier. The repository is private for
now; we can share any file or a small reproduction on request.

## What worked well

- **`masonry_testing::TestHarness`** is the best thing in the toolkit for us. Nearly everything our window does is tested with pointer and key events and rendered to pixels, with no screen.
- **A whole Xilem window can be tested the same way**, by building the view into its widget with a hand-made `ViewCtx`. A public helper for this would be welcome.
- **It ran on Linux the first time.** A month of work on a Mac opened on Wayland at the first try.
- Kurbo, `vello_cpu` without a GPU, and font fallback in Parley and Fontique have never been the problem.

## Faults we work around

1. **A window whose frame is skipped as occluded is not painted again** (macOS). A newly made window is often blank until resized.
2. **Windows created after startup get no focus fallback**, so unhandled keys never reach their root. It is set only in `on_start`.
3. **`exit` takes effect only after the next window event.** Quitting from a task message leaves an idle app running until the pointer moves.
4. **Ctrl/Cmd+V is consumed in `masonry_winit`** and replaced by `ClipboardPaste`. An app whose Paste is not text never sees the key; if the clipboard cannot be read, nothing is sent.
5. **`ClipboardStore` unwraps**, so a clipboard that refuses ends the program.
6. **`log` records are dropped.** `try_init_tracing` does not bridge them, so `rfd` and `wgpu` fail silently.
7. **A `TextArea` in a `Portal` does not scroll to its caret.**
8. Closing a window logs two warnings every time; an action from a widget removed earlier in the same event logs an error. Neither is a fault.

## Small gaps in the API

- `Checkbox` has no getter. `Slider` reports nothing on release. `ButtonPress` has no click count or modifiers.
- No ellipsis in `LineBreaking`.
- From a Xilem view there is no way to focus a `text_input` when it appears, select its text, or scroll a `portal` to a place.
- Xilem's `canvas` draws nothing until its first rebuild.
- A window's size cannot be changed after it is created.
- `TestHarness::inspect_widgets` visits only the first subwindow.

## Documentation

- Say that only `MessageResult::Action` reruns the app logic; `RequestRebuild` cost us a day.
- Say that deep static view trees overflow the stack in debug builds, and that `boxed()` is the remedy.

## Already tracked, where we could add detail

Layers, menus, tooltips and modal dialogs (#1343); the Wayland clipboard
(#1419); views for `Selector` and `StepInput` (#1710); a light theme and
program-wide text size (#1765, #1768).

## What we built and could contribute

A menu bar with drop-down menus, window-wide shortcuts, a pop-up list with
pictures, a stepper, a slider that reports release, a color picker, tooltips,
an eliding label, an icon drawn from path data, a popover placed beside a
control, and a drag-to-reorder list. They depend on Masonry alone and are
tested with its harness. Our code is MIT; we would offer these under
Masonry's licence.

We have left out anything we have not re-measured or re-read at current
versions: allocation counts, the drop-shadow filter, and notes on Parley,
Fontique and Kurbo.
