# 17 — Roadmap

The work is ordered so that every milestone ends with something usable and
measurable, and so that the riskiest unknowns are tested early. Sizes are
relative (S, M, L, XL). No dates are given: too much depends on how many people
work on it and on the spikes below.

## Two tracks

```
Headless track    M1 Understand ─▶ M2 Draw ─▶ M3 Change ─▶ M4 Arrange
                                      │            │            │
GUI track                             └─▶ M5 See ─▶ M6 Edit ─▶ M7 Diagram ─▶ M8 Advanced
```

The headless track builds each capability in the core and exposes it through
the CLI. The GUI track gives it an interface. The GUI can start once there is
something to draw (after M2), and from then on the two run side by side, with
the headless track staying one step ahead.

## Spikes: do these first

Each is a few days of throwaway work that answers a question the plan depends
on. They can run alongside M1.

| Spike | Question | If the answer is bad |
|---|---|---|
| **Reverse oracle** | Does OmniGraffle open a minimal document we write? Which keys does it require? Does it recompute line paths or trust ours? | The writer's scope grows; better to know before designing it. |
| **Canvas on Xilem** | On a pinned `main` commit: a custom Masonry widget drawing 10,000 shapes with smooth pan and zoom, on Wayland and X11, on integrated graphics. | Change renderer back end, or reconsider the shell toolkit while little depends on it. |
| **Shell pieces** | An in-window menu bar with submenus and shortcuts; copy and paste of custom data on Wayland and X11. | These are the two largest pieces of missing toolkit; their cost sets the GUI schedule. |
| **RTF round trip** | Do all 3,500 RTF strings in the corpus read and write back unchanged in meaning? | Widen the RTF dialect coverage. |
| **Orthogonal routing** | Can the saved line paths in the corpus be reproduced by a simple rule set? | Budget for a longer reverse-engineering effort with the oracle. |

## Headless track

### M0 — Plists and containers (done)

Read and write plists in files and memory; read and write zipped documents;
read flat documents.

### Tier 0 — the headless foundation (done, bar one check)

Tier 0 of [01-scope-and-features.md](01-scope-and-features.md) cuts across M1
and M3. It is built:

| Tier 0 item | State |
|---|---|
| Read all container forms | Done |
| Write zipped and flat documents; preserve unknown data | Done. Every installed document passes through unchanged. |
| Undo and redo | Done: snapshots. Every command undoes exactly, those that move things included. |
| `info`, `describe`, `graph`, `raw` | Done |

The reverse-oracle spike has been run once, by hand: a document written from
nothing opened in OmniGraffle and came back whole
([research/reverse-oracle.md](research/reverse-oracle.md)).

### Tier 1 — the viewer (built; three things await a person)

Tier 1 of [01-scope-and-features.md](01-scope-and-features.md) is opening,
displaying, navigating and exporting. Every item is built and tested on the
Mac. Three things cannot be finished from here and are listed under "What to
do next": someone using the window, a first run on Linux, and two questions
only OmniGraffle can answer.

| Tier 1 item | State |
|---|---|
| Read documents written by older versions | Done. The single-canvas layout of schema versions 4 and 6 is read, and written back in the same layout. A version-4 canvas colour paints the page. |
| The built-in shapes, Bezier and custom shapes, adjustable shapes | Drawn, all of them, for this project, and checked by eye against OmniGraffle's picture of each: every one is the same kind of thing in the same place ([research/reverse-oracle.md](research/reverse-oracle.md)). |
| Fill: solid, linear, radial | Done, with colours converted to sRGB from whatever space the document names. Stipple, marker and the like are drawn flat, and `render` says so. |
| Stroke: width, colour, dashes, cap, join, corner radius | Done, with inner, outer and double strokes. Freehand strokes are drawn plain, and `render` says so. |
| Shadows, beneath the object and beneath the layer | Done. |
| Rotation and flipping; groups; tables | Done. A table is drawn as its cells. |
| Lines: straight, curved, orthogonal, Bezier; connections; magnets | Done. Routes OmniGraffle saved are used as they stand; others are worked out, and agree with OmniGraffle's on 99.7% of straight and curved lines and on all 69 orthogonal lines the current build has routed for us. |
| The 30 arrowheads, with scaling | Drawn for this project, checked by eye against OmniGraffle's picture, and sized by the rule measured from it. |
| Line labels | Done: placed along the line where the document has no saved route, to within a hundredth of a point of the ten OmniGraffle has placed for us. |
| Rich text in shapes; wrap, padding, placement, clipping | Done with Parley and the machine's fonts. Text that fills a shape follows its outline. Symbols the named font lacks are drawn in another that has them, and `render` says which. |
| Images in shapes | Done for PNG, JPEG and TIFF, and for the first page of a PDF; stretched to the shape, cut to its outline, converted to sRGB from the colour profile in the file, and at the opacity the shape gives. Tiled images and images at a manual size, with their scale and offset, are drawn as OmniGraffle draws them. Other vector kinds are left out and listed. |
| Export PNG, SVG, PDF | Done: `diagrand render`. In a PDF text is real text, and each shadow is a small bitmap, since PDF has no blur. |
| Window, pan, zoom, rulers, grid display, canvas switching | Done: `diagrand-app [FILE]` shows a canvas with its grid and rulers, each document in a window of its own, which can be dragged, scrolled and magnified by pointer or keys, beside a list of canvases and of layers with a small picture of each. Menus (the system's on a Mac, in the window elsewhere) and window-wide shortcuts open a document, export the canvas and move about; all of them run one table of commands, the start of `diagrand-ui-kit`. Opening, drawing and exporting happen away from the window. It draws only what is in view: 10,000 objects take 19 ms in all and 5 ms for a window's worth, on the CPU. Widgets and the whole window are tested with no screen. |

### M1 — Understand (L)

*Open any OmniGraffle document and say what is in it.*

- Convert the repository to a workspace; move the existing code into `diagrand-format`. *Done.*
- Read package directories and gzip-compressed plists. *Done.*
- The typed model with unknown-key preservation. *Done.* Reading old schema versions. *Done*; converting them to the current layout on saving is *to do*.
- Geometry strings, colours, the boolean and number quirks. *Done.*
- RTF reader, far enough to extract text and basic styles. *Done.*
- The connection graph (*done*) and outline tree (*to do*).
- CLI: `info`, `describe`, `raw`, `graph` (*done*); `outline`, `text` (*to do*).
- The corpus and the round-trip tests (*done*); the first oracle harness (*to do*).

**Done when** every corpus file loads, round-trips with nothing lost, and has a
reviewed `describe` snapshot.

### M2 — Draw (XL)

*Produce a picture that matches OmniGraffle's.*

- Built-in, adjustable, Bezier and custom shape outlines. *Done.*
- Solid and gradient fills, single, inner, outer and double strokes, dashes, shadows. *Done.*
- Line routing, end resolution, trimming and arrowheads; label placement. *Done*, with orthogonal routing still short of OmniGraffle's.
- Text layout with Parley and font substitution; text that fills a shape's outline. *Done.*
- Images. *Done* for bitmaps and PDF.
- The display list and three back ends: PNG, SVG and PDF. *Done.*
- CLI: `render` (*done*); `sketch`, `export` (*to do*).
- The fidelity scorecard. *Started*: routes are scored against the routes OmniGraffle saved, and pictures of the three probes against the pictures it saved (`crates/diagrand-render/tests/fidelity.rs`). The owner's rule is that pictures be close, not identical, so the scores are floors against regressions and not targets.

**Done when** routed line paths match the paths saved in the corpus within a
tolerance, and at least 80% of corpus canvases pass the picture comparison,
with every failure explained.

### M3 — Change (XL)

*Edit documents safely, without a GUI.*

- `Command`, `Session`, snapshot undo, change reports, and `settle` (re-route, re-label, resize canvas). *Done* for moving and resizing: `Command::Move` and `Command::SetBounds`, after which every line attached to what changed is aimed again, the route OmniGraffle saved with it is dropped, and its labels follow (`crates/diagrand-engine/src/arrange.rs`). The route of each such line is written with it. Growing a flexible canvas to fit is to do.
- The writer: sparse defaults, regenerated caches, previews; the RTF writer. *The RTF writer is done for text in one style* (`diagrand-text/src/rtf_write.rs`); text of several styles, regenerated caches and previews are to do.
- The property table. *Done*, with 38 properties (`crates/diagrand-engine/src/properties.rs`): each has a name, the kind of value it takes, what it applies to, and how it is read and set. `set`, `properties` and, later, the inspectors are driven by it. A test holds that every property takes back what it gives, on every graphic of four documents.
- CLI: `new`, `add`, `connect`, `set`, `move`, `resize`, `align`, `distribute`, `order`, `group`, `delete`, `duplicate`, `apply`, with relative placement and selectors. *`move`, `resize`, `set`, `add` (shapes), `connect`, `delete` and `apply` are done*, with `#ID` and `@name` addressing, relative placement, `-o` and `--dry-run`; the rest is to do.
- CLI: `check`, `relations`, `diff`, `styles`, `show`, `properties`.
- The Claude Code skill and the first agent evaluation tasks.

**Done when** documents written by Diagrand open correctly in OmniGraffle, every
command undoes exactly, and Claude can complete the basic evaluation tasks
using only the CLI.

### M4 — Arrange (L)

*Go from a description to a finished diagram.*

- Automatic layout: the four built-in engines and the optional Graphviz adapter.
- DOT import and export; `diagrand build`; the Mermaid subset.
- The stencil and template library; `stencil` commands; diagram styles.
- Data variables.
- A first set of original stencils and templates.

**Done when** `diagrand build` turns a DOT file into a styled diagram that
passes `check` with no warnings.

## GUI track

### M5 — See (L)

*A viewer.*

- Pin Xilem (*done*); set up `diagrand-ui-kit` with menus and shortcuts (*done*), tabs and a tree (*to do, with editing*).
- The window: toolbar, sidebar, canvas area, rulers, zoom controls. *Done*, with one sidebar.
- The canvas widget: display, pan, zoom (*done*); selection highlight, hit testing (*to do, with editing*).
- Layers list with thumbnails; canvas switching. *Done.*
- Open and export through native dialogs (*done*); print (*to do*).
- Builds for Linux (Wayland and X11) and macOS. *macOS done; Linux type-checks and awaits its first CI run.*

**Done when** any corpus document can be opened, navigated and exported, and a
10,000-object document pans and zooms smoothly.

### M6 — Edit (XL)

*A usable diagram editor.*

- Selection, move, resize, rotate; shape, line and text tools; hand and zoom tools.
- Grid, ruler guides, smart guides.
- Text editing with a single style; input methods.
- Inspectors: Geometry, Fill, Stroke, Shadow, Shape, Line, Font, Text Position, Alignment, Canvas Size, Canvas Fill, Grid.
- Colour picker, number fields, dialogs.
- Undo and redo, save, autosave, clipboard, in-app drag and drop.
- Layer editing in the sidebar; arrange commands.

**Done when** a person can draw a flowchart from scratch, save it, and open it
in OmniGraffle looking the same.

### M7 — Diagram (XL)

*The features that make it OmniGraffle.*

- Rich text editing.
- Magnets, the Connections inspector, line hops, the Diagram tool.
- The Outline tab and outlining commands; automatic layout and diagram styles in the interface.
- The stencil browser; the template chooser.
- Style tray, style brush, rubber stamp, Selection tab.
- Pen tool and point editor; adjustable shapes.
- Remaining standard inspectors; data variables; find and replace.
- Preferences, shortcut sets, light and dark themes.
- `diagrand --live`.
- Flatpak and AppImage packaging.

**Done when** the tutorial in the OmniGraffle manual's "Diagramming Basics"
chapter can be followed step by step in Diagrand.

### M8 — Advanced (open-ended)

Each item is independent and can be scheduled by demand:

- tables, subgraphs;
- shared layers, artboards and artboard export;
- combining shapes;
- text along a path, text rotation, text to shapes, lines to shapes;
- the exotic fills and strokes, blend modes and backdrop effects;
- image masking;
- actions and presentation mode;
- SVG and outline import; HTML image map;
- workspaces, toolbar customisation, several windows per document;
- an MCP server;
- accessibility beyond the basics; localisation.

## What to do next

Tier 1 is built, and tier 2 has begun with the commands that move things.

Three things about tier 1 still need a person:

1. **Look at the window.** The owner has used the menus and opened documents. Still unseen: several documents open at once, each in its own window, with the system's menu bar following the one in front; and exporting. They are tested as far as can be without a screen ([08-gui-shell-xilem.md](08-gui-shell-xilem.md)). `DIAGRAND_MENUS=window diagrand-app FILE` shows the menu bar Linux will have.
2. **Run on Linux.** The CI workflow builds and tests there at every push ([15-platforms.md](15-platforms.md)). After its first run passes, someone should open the window on a Linux desktop.
3. **Questions for OmniGraffle.** Export a picture of a canvas with shadows (the saved previews leave them out), to compare with ours; a colour with no named space could be checked the same way.

Tier 2, in the order planned ([14-cli-for-claude.md](14-cli-for-claude.md), "Build order"):

1. **OmniGraffle has checked an edited document**, and kept what Diagrand wrote ([research/reverse-oracle.md](research/reverse-oracle.md), sixth run). A second probe showed that a line must be written with its route, or OmniGraffle moves its label off it; Diagrand now writes the route of every line it aims again.
2. **`set`** is done: fill, stroke, text and the other properties, from one property table that the inspectors will also use.
3. **`add`, `connect` and `delete`** are done, with relative placement (`--right-of`, `--below`). To do: free lines, text boxes, layers and canvases through `add`; `duplicate`, `group`, `order`.
4. **`apply`** is done: many commands, one write.
5. **`check`, `relations` and `sketch`** are done: the tool's substitute for eyesight. `check` has seventeen checks, measures text with the machine's fonts, and gives the command that fixes a finding where one would; every editing command now says which findings it caused and which it cured. To do: the checks listed as not built in [14-cli-for-claude.md](14-cli-for-claude.md).
6. **The arranging commands** are done: `align`, `distribute`, `order`, `group`, `ungroup`, `duplicate`, and free lines and text through `add`. OmniGraffle has opened a document with a group, a copy, a text box and a free line that Diagrand made, and kept all of them ([research/reverse-oracle.md](research/reverse-oracle.md), seventh run). `new` makes a document from nothing, and a shape given no size grows to hold its text. The Claude Code skill is written (`skills/diagrand/SKILL.md`), and a test runs every command in it. OmniGraffle has opened a document made wholly by Diagrand and kept everything in it ([research/reverse-oracle.md](research/reverse-oracle.md), eighth run). Layers and canvases have commands of their own (`layer`, `relayer`, `canvas`), on the engine's commands the sidebar uses. `show`, `styles` and `diff` are built too. To do: selectors, the checks not yet built, and the evaluation tasks.
7. **Selection, moving and resizing in the window** have begun, on the same commands ([09-canvas-and-tools.md](09-canvas-and-tools.md), "What is built"): click to select, drag a box to select, drag to move, drag a handle to resize, arrow keys to nudge, Delete, Undo, Redo and Save, and a question before a document with changes is closed. All of it is tested without a screen. The owner has tried selecting, dragging, resizing and bending lines with a mouse; the box, the arrow keys and the question on closing have not yet been tried by a person. Dragging the ends of lines on and off shapes is built too, and likewise untried. Snapping to the grid and the shape and line tools are built as well, and untried. Typing words in place, with a text tool, is begun ([09-canvas-and-tools.md](09-canvas-and-tools.md)) and untried. A first inspector and the Arrange menu are built too ([10-inspectors-and-sidebar.md](10-inspectors-and-sidebar.md), "What is built"), and Cut, Copy and Paste. Fields to type in, a colour picker, New and Save As, and layers and canvases in the sidebar followed. The command-line tool's commands for layers and canvases followed. To do next there: the system's clipboard; and what typing still lacks. The command line has no command yet for what a dragged end does (`Command::SetLineEnd`).

## Keeping score

Three numbers are reported at every milestone:

| Measure | Source |
|---|---|
| **Fidelity**: share of corpus canvases that load, round-trip, match geometry and match the picture | The scorecard ([16-testing-and-oracle.md](16-testing-and-oracle.md)) |
| **Coverage**: share of the roughly 250 commands and of the property table that is implemented | The command and property tables |
| **Agent success**: share of evaluation tasks Claude completes through the CLI | The evaluation suite ([14-cli-for-claude.md](14-cli-for-claude.md)) |
