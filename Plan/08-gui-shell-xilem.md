# 08 — The GUI shell on Xilem and Masonry

This file covers the application outside the canvas: how it is built on Xilem,
what Xilem and Masonry provide today, and what the project must build itself.
The canvas widget is in [09-canvas-and-tools.md](09-canvas-and-tools.md).

## State of the toolkit (checked 2026-11-30)

| Fact | Consequence for this project |
|---|---|
| The last crates.io release of Xilem and Masonry is 0.4.0, from October 2025. The `main` branch has since changed its layout protocol, its paint API and much else. | Build against a pinned commit of `main`, not 0.4.0. |
| Masonry widgets on `main` paint through `imaging::Painter` (an experimental 0.0.x crate), no longer into a `vello::Scene`. | Keep our drawing in our own display list ([02-architecture.md](02-architecture.md)) with one small adapter to the paint API. |
| There is no changelog, and breaking changes land often. | Rebase on a schedule, not continuously. Keep a short log of what each rebase broke. |
| Development slowed sharply from June to October 2026 and resumed in late November. | Assume missing pieces will not arrive on their own. Budget to build them. |
| A move to winit 0.31 is in progress upstream. It brings real clipboard data transfer, Wayland drag and drop, and native pop-up windows. | Several of our workarounds can be retired after that lands. Time the first big rebase to follow it. |

The closest existing application, the Runebender font editor, runs on a pinned
personal fork of Xilem. That is the realistic model: **pin, and fork when
needed**.

## What is built

`crates/diagrat-app` is the window, on Xilem's `main` at commit `0703de27`
(30 November 2026), pinned in the workspace `Cargo.toml`. It is a viewer so
far:

- `replay.rs` passes a display list to the toolkit's painter. Fills, strokes, gradients, clips, images and glyph runs each map to one call, as hoped.
- `canvas.rs` is the canvas: one Masonry widget that owns the magnification and the place, and a Xilem view around it. Dragging and the wheel move the picture, the wheel with Control or Command (or a pinch) magnifies about the pointer, and none of that goes through Xilem; only a change of magnification is reported, for the window to show.
- `main.rs` is the window: canvases and layers down the side; buttons to open a document, export the canvas and change the magnification; the canvas. With no document it offers to open one. Files are chosen through the system's dialogs (`rfd`), for now on the main thread.
- The canvas takes keys once it has been clicked: arrows move the picture, and with Control or Command `=`, `-`, `0` and `9` magnify, reduce, give the actual size and fit. These belong to the canvas; shortcuts for the whole window wait for the menu bar.
- Only the items in view are passed to the painter. Each item's extent is worked out once for a picture.

Three things were learned:

- **The toolkit's filter for shadows draws the thing as well as its shadow**, and whether its GPU renderer blurs at all was not something to find out by crashing. So shadows are painted into small bitmaps before the list reaches the screen (`DisplayList::with_shadows_as_images`), the same step PDF export uses.
- **The canvas can be tested with no window.** Masonry's test harness lays the widget out, sends it pointer events and renders it to pixels on the CPU; the tests drag the picture and check where it went.
- Xilem uses Parley 0.12 and diagrat's text crate 0.13. Both are built, and the font data type they share is the same, so glyph runs pass straight through.

## What exists and what does not

| Need | In Xilem/Masonry `main` | Plan |
|---|---|---|
| Buttons, checkboxes, radio buttons, switches, sliders | Yes | Use. |
| Single-line and multi-line text input | Yes (single style) | Use for fields. Rich text editing is ours ([06-text.md](06-text.md)). |
| Flex and grid layout, split panes, scroll areas | Yes | Use. |
| Virtual list | Yes, one-dimensional | Use under our tree and list widgets. |
| Collapsible panel | Yes | Use for inspector sections. |
| Image and SVG display | Yes | Use for icons and previews. |
| Multiple windows | Yes | Use for documents and floating stencil windows. |
| Text input methods (IME), HiDPI | Yes | Use. Test with fcitx5 and ibus. |
| Accessibility tree (AccessKit, AT-SPI on Linux) | Yes for built-in widgets | Our widgets and the canvas must add their own nodes. |
| Number field with stepper, dropdown, tooltip | Masonry widget only, no Xilem view | Write the Xilem views. |
| **Menu bar, context menus, pop-up menus** | No | Build in `diagrat-ui-kit` on Masonry's subwindow layer. |
| **Keyboard accelerators** | No | A root widget that matches key events against the command table. |
| **Modal dialogs and sheets** | No | In-window overlay with a scrim. Native file dialogs through `rfd`. |
| **Tabs** | No | Build: tab bar plus `IndexedStack`. |
| **Tree view** | No | Build, for the Layers and Outline tabs. |
| **Colour well and colour picker** | No | Build. |
| **Popover** | No | Build on subwindows, for the shape picker and stencil browser. |
| **Clipboard beyond plain text** | No, and no clipboard at all on Wayland without XWayland | Own clipboard layer ([15-platforms.md](15-platforms.md)). |
| **Drag and drop between widgets and from other apps** | No | In-app drag sessions are ours. External drops need a `masonry_winit` patch or winit 0.31. |
| **Custom cursor images** | Named system cursors only | Draw tool cursors in the canvas and hide the system cursor. |
| **Light and dark themes** | One default theme | Two property sets of our own, chosen from the desktop's colour-scheme setting. |

## `diagrat-ui-kit`

The missing widgets go in their own crate, with no knowledge of diagrams. That
keeps them testable alone with Masonry's headless harness, and makes it
possible to offer them upstream or swap them for upstream versions later.

| Widget | Used for | Notes |
|---|---|---|
| `Menu`, `MenuBar`, `ContextMenu` | All menus | Items come from the command table, so labels, shortcuts and enabled state have one source. Submenus, check marks, separators, keyboard navigation. |
| `Shortcuts` (root widget) | Accelerators | Supports remappable shortcut sets and single-key tool hot keys. Text fields take keys first when focused. |
| `Tabs` | Sidebar and inspector tabs | |
| `Tree` | Layers and Outline tabs | Disclosure, inline rename, multi-select, drag to reorder and re-parent, per-row accessory buttons. |
| `ColorWell`, `ColorPicker` | Every colour control | Swatches, sliders, hex entry, opacity. Accepts dropped colours. |
| `NumberField` | Every measurement | Stepper, arrow-key nudge, and expression input with units, such as `(2in+2cm)*25`. |
| `PopupButton`, `SegmentedControl` | Inspector controls | |
| `Popover` | Shape picker, stencil browser | Anchored placement and dismissal. |
| `Dialog`, `Sheet` | Alerts, export panel, preferences | |
| `AngleDial`, `PointPad` | Rotation, shadow offset, gradient centre | |
| `DragSession` | Stencils to canvas, style swatches to objects, tree reordering | A top-level overlay that carries a typed payload between widgets. |
| `Toolbar`, `IconButton`, `Tooltip` view | Window chrome | |

## Application structure

```
AppState
├── documents: Vec<DocumentWindow>     one per open window
│     ├── session: Session             document, undo, selection (headless core)
│     ├── view: ViewState              zoom, scroll, sidebar tab, inspector tab
│     └── tool: ToolState              active tool and its options
├── library: Library                   stencils, templates, diagram styles
├── defaults: ToolDefaults             per-tool default styles (application-wide)
├── prefs: Preferences
└── shortcuts: ShortcutSet
```

- Each window's view is a function of its `DocumentWindow` plus the shared state.
- Panels are components over sub-state, adapted with `lens` and `map_state`.
- Panels whose inputs have not changed are wrapped in `memoize`, so a drag on the canvas does not rebuild the inspectors.
- Every control emits a `Command` (or a view-state change); nothing edits the document directly.
- File dialogs, saving, export and layout run as Xilem `task`s.

## Window layout

The window follows OmniGraffle's four regions.

| Region | Contents |
|---|---|
| Toolbar | Sidebar toggles, style well, tool palette, canvas and layer buttons, arrange buttons. Customisable later. |
| Left sidebar | Tabs: Layers, Guides, Outline, Selection. Search field at the bottom. |
| Canvas area | Rulers, the canvas widget, zoom controls. |
| Right sidebar | Tabs: Object, Properties, Canvas, Document, Stencils. Style tray at the bottom. |

On Linux the menu bar is drawn inside the window by our own widget. On macOS
the same command table feeds a native menu bar through `muda`
([15-platforms.md](15-platforms.md)).

Tearing inspectors off into floating windows and saving arrangements as
workspaces is deferred. The layout code keeps each inspector a self-contained
component so that it can be done later.

## Rendering on screen

- The canvas adapter replays our display list into Masonry's painter.
- The GPU back end is the sparse-strips renderer (`vello_gpu`), which does not need compute shaders and so works on older and integrated GPUs.
- Machines with no usable GPU fall back to a software Vulkan driver. If that proves too slow, a CPU presentation path (`vello_cpu` into a `softbuffer` surface) is the fallback plan; Masonry does not provide one today.

## Working with upstream

1. Pin one commit of `xilem` in the workspace `Cargo.toml`.
2. Confine toolkit types to `diagrat-ui-kit` and `diagrat-app`.
3. Rebase at upstream milestones, starting with the winit 0.31 switch.
4. Offer general-purpose widgets upstream. Menus and dialogs already have open tracking issues there.
5. If the toolkit stalls, the fallback is to keep Masonry and drop the reactive layer, or to move the shell to another toolkit that renders with Vello. Because the core is headless and the canvas draws from a display list, either move replaces the shell and not the product.
