# 02 — Architecture

## The shape of the system

One headless core holds everything that makes the program a diagram editor.
Two thin front ends sit on top of it: the Xilem application and the `diagrand`
command-line tool.

```
        diagrand-app (Xilem GUI)            diagrand-cli (for people and for Claude)
                 │                                      │
      diagrand-ui-kit (Xilem views)                      │
                 │                                      │
      diagrand-masonry-extras (widgets)                  │
                 │                                      │
                 └───────────────┬──────────────────────┘
                                 ▼
                          diagrand-engine      commands, undo, selection, queries, checks
                                 │
      ┌───────────┬──────────────┼──────────────┬─────────────┐
      ▼           ▼              ▼              ▼             ▼
 diagrand-layout  diagrand-render  diagrand-io   diagrand-text   diagrand-geom
 (auto layout)   (display list,  (DOT, SVG,   (rich text,    (shapes, lines,
                  PNG/SVG/PDF)    outline)     RTF, editing)  magnets, hits)
      └───────────┴──────────────┼──────────────┴─────────────┘
                                 ▼
                          diagrand-model       typed document, styles, variables
                                 │
                          diagrand-format      plist and .graffle containers (exists today)
```

Everything below the two front ends builds and runs with no window system, no
GPU and no Xilem. That rule is the most important one in the plan, for three
reasons:

- The command-line tool must run in a container or over SSH ([14-cli-for-claude.md](14-cli-for-claude.md)).
- Almost all behaviour can then be tested without a display ([16-testing-and-oracle.md](16-testing-and-oracle.md)).
- Xilem and Masonry are changing quickly ([08-gui-shell-xilem.md](08-gui-shell-xilem.md)). The less code touches them, the cheaper each upstream change is.

## Crates

| Crate | Responsibility | Main dependencies |
|---|---|---|
| `diagrand-format` | Read and write plists and the `.graffle` container forms. The current `plist_io` and `graffle` modules move here. | `plist`, `zip` |
| `diagrand-model` | The typed document: canvases, layers, graphics, styles, text, metadata. Conversion to and from plist values that keeps unknown keys. Data-variable evaluation. | `kurbo`, `peniko`, `color` |
| `diagrand-geom` | Outlines of built-in shapes, magnets, line routing, arrowheads, line hops, hit testing, boolean operations, a spatial index. | `kurbo`, `linesweeper` |
| `diagrand-text` | Attributed text, RTF reading and writing, layout with Parley, and an editing engine (caret, selection, composition) that is not tied to any widget. | `parley`, `fontique` |
| `diagrand-layout` | Automatic layout: hierarchical, force-directed, circular, radial. | `petgraph` |
| `diagrand-render` | Turns a canvas into a display list, and turns a display list into PNG, SVG and PDF. | `vello_cpu`, `krilla`, `hayro` (PDF images), `moxcms` (colour profiles) |
| `diagrand-io` | Import and export of other formats: DOT, SVG, outlines, images. | `usvg` |
| `diagrand-engine` | The `Command` type, undo history, selection, selectors, spatial relations, the diagram checks. The API both front ends call. | the crates above |
| `diagrand-cli` | The `diagrand` binary. | `diagrand-engine` |
| `diagrand-masonry-extras` | Widgets Masonry lacks: menus, tabs, tree, colour picker and so on. Kept fit to be given to the Masonry project: nothing of Diagrand's, nothing of Xilem's. | `masonry` and nothing else |
| `diagrand-ui-kit` | Those widgets as Xilem views, and what is not a widget at all: the system's menu bar on macOS. | `xilem`, `diagrand-masonry-extras`; `muda` on macOS |
| `diagrand-app` | The `diagrand-app` binary: windows, canvas widget, tools, inspectors. | `xilem`, `diagrand-ui-kit` |

The dependency arrows only point downward. `cargo deny` and a workspace test
enforce that no crate below the front ends depends on `xilem`, `masonry`,
`winit` or `wgpu`.

Built so far: `diagrand-format`; `diagrand-model`; `diagrand-text` (reading RTF
with its styles, and layout with Parley); `diagrand-geom` (outlines, magnets,
line routes, arrowheads, labels); `diagrand-render` (the display list, SVG and
PNG and PDF); `diagrand-engine` (the graph and the session); `diagrand-cli` (five
commands); `diagrand-masonry-extras` (commands as data, a menu bar, keyboard
shortcuts, as Masonry widgets); `diagrand-ui-kit` (the same as Xilem views, and
the system's menus on macOS); and `diagrand-app` (the viewer: a window that shows
a canvas, with slow work done away from it). A further crate, `diagrand-corpus`, exists only for tests: it finds
the test documents ([16-testing-and-oracle.md](16-testing-and-oracle.md)).

One departure from the table above: `diagrand-render` asks for text through a
trait, `TextPainter`, and is handed something that knows how to set it. The
builder of display lists therefore does not need fonts, and everything about
a picture except its text is tested without any.

## Decisions

### 1. Documents are immutable snapshots

A document is an `Arc`-shared tree. An edit produces a new document that shares
every unchanged canvas, layer and graphic with the old one.

| Consequence | Why it matters |
|---|---|
| Undo is a stack of snapshots | No hand-written inverse for each of about 250 commands, which is where undo bugs come from. |
| The canvas widget holds a snapshot | It can paint and hit-test without locking, and a rebuild is a pointer comparison. |
| Background work is safe | Layout, export and saving run on a worker with their own snapshot. |
| `diff` is cheap | Unchanged subtrees are pointer-equal and skipped. |

### 2. Every edit is a `Command` value

Commands are plain, serialisable data: `MoveGraphics { ids, delta }`,
`SetStyle { ids, facet, value }`, `Connect { tail, head, … }`.

- The GUI builds them from gestures and menu items.
- The CLI builds them from arguments and scripts.
- The engine applies them and returns a `ChangeReport`: what was created, changed and removed, and any side effects such as re-routed lines.

The manual's menus give the first inventory of roughly 250 commands
([01-scope-and-features.md](01-scope-and-features.md)). A drag in the GUI is
previewed locally and becomes one command when the mouse is released.

### 3. Typed model, with unknown data preserved

The model is typed Rust, not a bag of plist values. Every dictionary in the
file format maps to a struct that also keeps the dictionary it was read from.
Writing starts from that dictionary and changes only the keys whose meaning
has changed. A file can therefore pass through Diagrand without losing features
that are not implemented yet, and an untouched document is written back
exactly as it was read ([03-file-format.md](03-file-format.md)).

### 4. One display list, several backends

`diagrand-render` walks a canvas once and produces a display list of our own
simple types: filled and stroked Kurbo paths, Peniko brushes, glyph runs,
images, clips and groups. Back ends consume that list.

| Back end | Used for |
|---|---|
| `vello_cpu` | PNG export, `diagrand render`, render tests. Needs no GPU. |
| SVG writer (ours) | SVG export and clipboard. |
| `krilla` | PDF export and printing. |
| `imaging::Painter` adapter (in `diagrand-app`) | The canvas on screen. |

Screen, export and tests show the same picture because they share the
traversal. The display list is also what insulates the project from Masonry's
paint API, which changed once already in 2026.

### 5. Xilem for the shell, one Masonry widget for the canvas

Xilem builds the window chrome: toolbar, sidebars, inspectors. The canvas is a
single custom Masonry widget that owns pan, zoom, hit testing, tools and
in-place text editing. Thousands of shapes are never expressed as Xilem views.
Details are in [08-gui-shell-xilem.md](08-gui-shell-xilem.md) and
[09-canvas-and-tools.md](09-canvas-and-tools.md).

### 6. Platform services sit behind traits

Clipboard, file dialogs, printing, font discovery and "open this URL" are
traits defined in `diagrand-engine`, with Linux implementations in
`diagrand-app` and inert or file-based ones in the CLI and in tests
([15-platforms.md](15-platforms.md)).

### 7. Internal units are points, as `f64`

Geometry is stored in points with the origin at the top left and y growing
downward, exactly as the file format stores it. Ruler units and canvas scale
are presentation: they are applied when values are shown or typed, never
stored into geometry.

## How an edit flows

**In the GUI**

1. The canvas widget receives pointer events and updates its own transient state (a drag in progress). It repaints itself without involving Xilem.
2. On release, the widget submits a `Command` as a Masonry action.
3. The Xilem view routes it to `Session::apply`, which returns a new snapshot and a `ChangeReport`, and pushes the old snapshot onto the undo stack.
4. Xilem rebuilds. The canvas view hands the new snapshot to the widget; inspectors and the sidebar re-read the selection.

**In the CLI**

1. Arguments or script lines are parsed into `Command` values.
2. `Session::apply` runs them as one transaction.
3. The `ChangeReport` is printed, the checks run, and the file is written atomically.

**Live mode** is the two joined together: the CLI sends `Command` values over a
socket to a running application, which applies them in step 3 of the GUI flow.

## The session

A `Session` is one open document as a front end sees it:

- the current document snapshot;
- the undo and redo stacks;
- the selection, as an ordered list, because alignment anchors on the first object selected;
- the current canvas and the active layer;
- where the file came from and which container form it used.

Application-wide state, such as tool default styles, preferences, keyboard
shortcut sets and the stencil library, lives outside any session, as it does in
OmniGraffle.

## Concurrency

The core is synchronous and has no global state. The application runs slow
work (opening, saving, layout, export, thumbnail rendering) on Xilem `task` and
`worker` views, each with its own snapshot, and receives the result as a
message.
