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

`crates/diagrand-app` is the window, on Xilem's `main` at commit `0703de27`
(30 November 2026), pinned in the workspace `Cargo.toml`. It began as a viewer,
and editing has begun in it ([09-canvas-and-tools.md](09-canvas-and-tools.md),
"What is built"):

- `replay.rs` passes a display list to the toolkit's painter. Fills, strokes, gradients, clips, images and glyph runs each map to one call, as hoped.
- `canvas.rs` is the canvas: one Masonry widget that owns the magnification and the place, and a Xilem view around it. Dragging and the wheel move the picture, the wheel with Control or Command (or a pinch) magnifies about the pointer, and none of that goes through Xilem; only a change of magnification is reported, for the window to show. It also paints the rulers ([09-canvas-and-tools.md](09-canvas-and-tools.md)).
- `main.rs` and the files beside it (`app`, `window`, `editing`, `menus`, `sidebar`, `inspector`, `view`) are the program and its windows: the types in `main.rs`, and what is done with them in the others. Each document has a window of its own (`Win`): opening another makes another window, placed a little along and down from the last, and a window with nothing in it takes the first document it is given. Closing the last window ends the program. Whatever can be done is a `Command`; the menus, the keyboard shortcuts and the buttons all run commands. Down the side are the canvases and the layers, each layer with a small picture of itself. The window's title is the document's name.
- `host.rs` is the event loop, run by Diagrand and not by the toolkit, for two faults in the toolkit's own that show once there is a second window (below, "Nine things were learned").
- `tool/` holds the tools, one file to each: plain logic, fed the pointer and saying what to draw and what a press came to.
- `work.rs` is everything slow: reading a document, drawing a canvas, writing a picture, saving a document, and waiting on a file dialog. The window sends a request and hears back with a reply; meanwhile it stays free to move and repaint. Fonts are found there too, the first time text is set. A drawing carries a number, so that one that comes back for a document since closed or a setting since changed is dropped.
- Only the items in view are passed to the painter. Each item's extent is worked out once for a picture.

`crates/diagrand-ui-kit` has begun, with what the viewer needed:

- **Commands as data** (`command.rs`, no toolkit types): a `Menu` of `Entry`s, each with a label, a `Shortcut`, whether it can be run now and whether it is checked. One description feeds the menu bar in the window, the system's menu bar and the table of shortcuts. A shortcut names a "primary" modifier, which is Command on a Mac and Control elsewhere.
- **`shortcuts`**: a widget at the root of the window. The toolkit sends a key to the focused widget and then outward to the root, and to the root alone when nothing has the focus; so the root sees exactly the keys nothing inside wanted. A shortcut whose command is switched off is still swallowed.
- **`menu_bar`**: a menu bar drawn in the window, for Linux. A title opens its menu in the toolkit's subwindow layer; a click or a press dragged to a row runs it; moving along the bar changes menu; arrows, Return and Escape work while a menu is open. Check marks, separators and dimmed rows are drawn. Submenus are to do.
- **`NativeMenus`** (macOS): the same menus built as the system's through `muda`, between an application menu and a Window menu. The system's menu bar belongs to no window, so it shows the menus of the window in front and what is chosen there is run in that window; the root widget of each window reports when its window comes to the front (`Shortcuts::on_focus`). Every window listens for the menu bar's choices, one at a time, so that closing a window leaves the menus heard. The system runs their shortcuts, so on a Mac the root widget is given only the keys that are in no menu (the arrows). `DIAGRAND_MENUS=window` shows the in-window bar on a Mac instead, to look at it there.

Nine things were learned:

- **The toolkit's filter for shadows draws the thing as well as its shadow**, and whether its GPU renderer blurs at all was not something to find out by crashing. So shadows are painted into small bitmaps before the list reaches the screen (`DisplayList::with_shadows_as_images`), the same step PDF export uses.
- **Widgets can be tested with no window.** Masonry's test harness lays a widget out, sends it pointer and key events and renders it to pixels on the CPU, subwindows included; the tests drag the picture, open menus and choose from them.
- **So can the whole window.** A Xilem view can be built into its widget with a `ViewCtx` made by hand and given to the same harness. `the_whole_window_is_laid_out` does this, and with `DIAGRAND_APP_DUMP` set it writes the pictures: the way to see the window without looking at anyone's screen.
- **When the toolkit replaces one attached subwindow with another of the same type it forgets the new one.** A menu that gives way to another is removed first, by hand.
- **On a Mac a new window could stay empty until it was resized.** The painter (wgpu's Metal backend) gives no frame for a window the system says cannot be seen, and a window just made cannot be seen for a moment. The toolkit lets the frame go and paints again only when something changes, so if the last change came in that moment nothing was ever shown. The first window was usually lucky; the owner's second was not. The toolkit's log says `Skipping frame, swap chain texture not available: 'Occluded'` each time. `host.rs` paints a window when the system says it has come into view.
- **A window made after the program starts was given no keys.** The toolkit sends a key nothing wanted to a widget named as the window's fallback, and names one only for the windows it starts with. A later window's root widget therefore heard no shortcuts and never heard that its window had come to the front, so the system's menus went on speaking for another window. `host.rs` names the fallback for every window. Both faults are worth reporting upstream; `masonry_winit` is written so that a program can run the loop itself, which is what `host.rs` does.
- **A view that calls back into the application must answer with an action.** Diagrand's own views (the canvas, the shortcuts, the menu bar in the window) answered `RequestRebuild`, which rebuilds what the window showed before and does not ask the program what it shows now. Nearly everything still appeared to work, because a drawing came back from the worker a moment later and that did ask. It failed where nothing followed: a window coming to the front left the system's menu bar with the other window's menus. The callbacks now return the action, as the toolkit's own views' do.
- **The toolkit ends the program only after an event from a window.** It notes that the application no longer wants to run, and looks at the note at the end of handling a window's event and nowhere else. Quit chosen in the system's menu bar arrives as a message from a task, not from a window, so an idle program stayed up until the pointer next moved over one of its windows; with a document open something usually repainted and hid the fault. The application now tells the event loop itself (`host::Ended`). A third thing to report upstream.
- **A window's size can be said only when it is made.** Xilem gives no way to resize one afterwards. The program's own event loop wraps Xilem's driver (`Sizing` in `host.rs`) and, after each thing the driver does, asks the system for the sizes the application has asked for; that is how the empty window grows to suit a document opened in it.
- Xilem uses Parley 0.12 and Diagrand's text crate 0.13. Both are built, and the font data type they share is the same, so glyph runs pass straight through.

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
| **Menu bar, context menus, pop-up menus** | No | Built in `diagrand-ui-kit` on Masonry's subwindow layer: the menu bar. Context and pop-up menus to do. |
| **Keyboard accelerators** | No | Built: a root widget that matches key events against the command table. |
| **Modal dialogs and sheets** | No | In-window overlay with a scrim. Native file dialogs through `rfd`. |
| **Tabs** | No | Build: tab bar plus `IndexedStack`. |
| **Tree view** | No | Build, for the Layers and Outline tabs. |
| **Color well and color picker** | No | Build. |
| **Popover** | No | Build on subwindows, for the shape picker and stencil browser. |
| **Clipboard beyond plain text** | No, and no clipboard at all on Wayland without XWayland | Own clipboard layer, built when Xilem has moved to winit 0.31 and not before ([15-platforms.md](15-platforms.md)). Until then the program's own clip, between its windows. |
| **Drag and drop between widgets and from other apps** | No | In-app drag sessions are ours. External drops need a `masonry_winit` patch or winit 0.31. |
| **Custom cursor images** | Named system cursors only | Draw tool cursors in the canvas and hide the system cursor. |
| **Light and dark themes** | One default theme | Two property sets of our own, chosen from the desktop's color-scheme setting. |

## `diagrand-masonry-extras` and `diagrand-ui-kit`

The missing widgets go in a crate of their own, `diagrand-masonry-extras`,
which is kept fit to be given to the Masonry project: it depends on Masonry
and nothing else, knows nothing of diagrams or of Xilem, and tests each widget
with Masonry's headless harness. Its `README.md` says what belongs in it and
what would have to be settled before anything is offered (the licence, the
pinned commit, Masonry's own plans). CI checks that it depends on neither
Xilem nor any other crate of Diagrand's.

`diagrand-ui-kit` wraps those widgets as Xilem views, and holds what is not a
Masonry widget at all: the system's menu bar on macOS, through `muda`. It
exports everything the other crate does, so the application looks in one
place.

A widget that is about diagrams (the canvas, with its rulers) stays in
`diagrand-app`. If part of one turns out to be general, such as a ruler, that
part moves down.

| Widget | Used for | Notes |
|---|---|---|
| `Menu`, `MenuBar`, `ContextMenu` | All menus | Items come from the command table, so labels, shortcuts and enabled state have one source. Check marks, separators and keyboard navigation are *built*; submenus and context menus are to do. |
| `Shortcuts` (root widget) | Accelerators | *Built.* Keys with and without the primary modifier. Text fields take keys first when focused. Remappable shortcut sets are to do. |
| `Tabs` | Sidebar and inspector tabs | |
| `Tree` | Layers and Outline tabs | Disclosure, inline rename, multi-select, drag to reorder and re-parent, per-row accessory buttons. |
| `ColorWell`, `ColorPicker` | Every color control | Swatches, sliders, hex entry, opacity. Accepts dropped colors. |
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
- File dialogs, saving, export and layout run away from the window, in a Xilem `worker` (`work.rs`): *built* for opening, drawing and export.

## Looking like OmniGraffle

The owner asked on 2 December 2026 that the window look more like
OmniGraffle's, and gave three screenshots to go by: the main window with the
Object inspector, the same with the Canvas inspector, and the export sheet.
(They are kept out of the repository, in `examples/`.) The standing decision
holds: its arrangement and manner, none of its artwork. Icons are to be our
own drawings of the same ideas.

What the screenshots show, and where we stand:

| Part | OmniGraffle | Diagrand |
|---|---|---|
| Colors | White toolbar, panels of pale grey (`#F6F6F6`), a mid-grey desk (`#BFBFBF`), dark text, one blue | *Done*: `diagrand_ui_kit::theme`, sampled from the screenshot |
| Density | Text of 13 points, small controls set close | *Done*: every label and button goes through `rows.rs` |
| Toolbar | Sidebar switch at the left; a palette of tools as icons, the one in hand dark; front, back, lock, group; stencils and inspector switches at the right | *Done* for what we have: icons of our own drawing (`crates/diagrand-app/src/icons.rs`) for the two switches, the four tools, front, back and group, and along the bottom for zooming, each with a few words that show when the pointer rests on it. No style well |
| Bottom bar | A search field; "1 of 41 objects selected"; zoom out, a percentage, zoom in, Fit in Window; the style tray under the inspector | *Done* but for the search field and the style tray |
| Selection | Small white squares with a dark edge | *Done* |
| Left sidebar | Tabs as icons (layers, guides, outline, selection); canvases as rows with a thumbnail and a disclosure triangle; layers under them with a pencil for the one in hand and eye, printer and lock toggles | *Done* as one list: canvases as rows, and under the one showing its layers, each with a pencil if it is in hand, a small picture, and eye, printer and lock marks to press. No tabs (there is only the one list), no picture of each canvas, no objects under a layer, no search |
| Inspector | Tabs as icons (Object, Properties, Canvas, Document); titled sections that fold, each with a drag handle; pop-up menus, color wells, steppers, segmented controls | *Done* in its arrangement: two tabs as icons (Object, Canvas), and sections that fold, in OmniGraffle's order: Fill, Stroke, Shadow, Shape, Line, Font, Text Position, Geometry. Every choice of one among several is a pop-up list (2 December 2026), the outline and the arrowheads with pictures; colors are still squares, a field and a picker where OmniGraffle has color wells; no Properties or Document tab, no Image section, no style tray |
| Canvas inspector | Canvas Size (fixed, flexible, infinite), Canvas Fill, Background Image, Units, Grid, Diagram Layout and Style with **Lay Out Now** | *Done*: Canvas Size with its width and height, Grid (spacing, snapping, lines), and Diagram Layout with its direction, its two gaps and Lay Out Now. Not built: Canvas Fill, Background Image, Units, the other layouts, auto layout |
| Export | A sheet: formats as tabs across the top, options at the left (transparent background, area, resolution, sizes), a preview with its size at the right | *Done*: a sheet over a veil, with PNG, SVG and PDF across the top; at the left transparent background, the area (the canvas showing or the whole document), whether layers marked not to print are drawn, for a PDF of the whole document its paging (one file of many pages, or a file to each canvas), and for a bitmap the resolution in pixels per inch; at the right a preview with the file's name, the picture's size and the file's, and when the whole document is exported the means to turn through its canvases. A canvas to a file goes into a folder that is named in the dialog. Not there: export of what is selected, several sizes at once with a suffix to each name, artboards |

The steps, in order: (1) theme and density, *done*; (2) the toolbar's
icons, *done*: `Icon` in `diagrand-masonry-extras` paints a `Glyph` of a few
paths in one color, and the drawings are ours, thirteen so far;
(3) the inspector's folding sections, its tabs and the Canvas tab, *done*;
(4) the sidebar as a list with toggles, *done*; and the export sheet, *done*.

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
2. Confine toolkit types to `diagrand-ui-kit` and `diagrand-app`.
3. Rebase at upstream milestones, starting with the winit 0.31 switch. At each, see whether the two faults `host.rs` works around are mended, and keep it in step with `masonry_winit`'s own loop, which it copies.
4. Offer general-purpose widgets upstream. Menus and dialogs already have open tracking issues there. What we have to tell the toolkit's authors, faults and suggestions alike, is kept in [21-suggestions-for-linebender.md](21-suggestions-for-linebender.md).
5. If the toolkit stalls, the fallback is to keep Masonry and drop the reactive layer, or to move the shell to another toolkit that renders with Vello. Because the core is headless and the canvas draws from a display list, either move replaces the shell and not the product.
