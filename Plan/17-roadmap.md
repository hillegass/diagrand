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

### M1 — Understand (L)

*Open any OmniGraffle document and say what is in it.*

- Convert the repository to a workspace; move the existing code into `diagrat-format`.
- Read package directories and gzip-compressed plists.
- The typed model with unknown-key preservation; the upgrade step for old schema versions.
- Geometry strings, colours, the boolean and number quirks.
- RTF reader, far enough to extract text and basic styles.
- The connection graph and outline tree.
- CLI: `info`, `describe`, `raw`, `graph`, `outline`, `text`.
- The corpus, the round-trip tests, and the first oracle harness.

**Done when** every corpus file loads, round-trips with nothing lost, and has a
reviewed `describe` snapshot.

### M2 — Draw (XL)

*Produce a picture that matches OmniGraffle's.*

- Built-in, adjustable, Bezier and custom shape outlines.
- Solid and gradient fills; single, double, inner and outer strokes; dashes; shadows.
- Line routing, end resolution, trimming and arrowheads; label placement.
- Text layout with Parley, all fit modes except text on a path; font substitution.
- Images.
- The display list and three back ends: PNG, SVG, PDF.
- CLI: `render`, `sketch`, `export`.
- The fidelity scorecard.

**Done when** routed line paths match the paths saved in the corpus within a
tolerance, and at least 80% of corpus canvases pass the picture comparison,
with every failure explained.

### M3 — Change (XL)

*Edit documents safely, without a GUI.*

- `Command`, `Session`, snapshot undo, change reports, and `settle` (re-route, re-label, resize canvas).
- The writer: sparse defaults, regenerated caches, previews; the RTF writer.
- The property table.
- CLI: `new`, `add`, `connect`, `set`, `move`, `resize`, `align`, `distribute`, `order`, `group`, `delete`, `duplicate`, `apply`, with relative placement and selectors.
- CLI: `check`, `relations`, `diff`, `styles`, `show`, `properties`.
- The Claude Code skill and the first agent evaluation tasks.

**Done when** documents written by diagrat open correctly in OmniGraffle, every
command undoes exactly, and Claude can complete the basic evaluation tasks
using only the CLI.

### M4 — Arrange (L)

*Go from a description to a finished diagram.*

- Automatic layout: the four built-in engines and the optional Graphviz adapter.
- DOT import and export; `diagrat build`; the Mermaid subset.
- The stencil and template library; `stencil` commands; diagram styles.
- Data variables.
- A first set of original stencils and templates.

**Done when** `diagrat build` turns a DOT file into a styled diagram that
passes `check` with no warnings.

## GUI track

### M5 — See (L)

*A viewer.*

- Pin Xilem; set up `diagrat-ui-kit` with menus, shortcuts, tabs and a tree.
- The window: toolbar, sidebars, canvas area, rulers, zoom controls.
- The canvas widget: display, pan, zoom, selection highlight, hit testing.
- Layers tab with thumbnails; canvas switching.
- Open, export and print through native dialogs.
- Builds for Linux (Wayland and X11) and macOS.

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
- `diagrat --live`.
- Flatpak and AppImage packaging.

**Done when** the tutorial in the OmniGraffle manual's "Diagramming Basics"
chapter can be followed step by step in diagrat.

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

The next three steps, concretely:

1. **Workspace and containers.** Restructure into a Cargo workspace with `diagrat-format` and `diagrat-cli`. Add gzip and package reading. Add `diagrat info` and `diagrat raw`.
2. **Corpus and the reverse-oracle spike.** Set up the corpus (our own documents in the repository, Omni's read from the installed application) and its loading test. Write the smallest document by hand, open it in OmniGraffle, save it, and compare what came back.
3. **The model, top down.** Root, canvases and layers first, then graphics, each with `extras`, each landing with a round-trip test and a growing `diagrat describe`.

## Keeping score

Three numbers are reported at every milestone:

| Measure | Source |
|---|---|
| **Fidelity**: share of corpus canvases that load, round-trip, match geometry and match the picture | The scorecard ([16-testing-and-oracle.md](16-testing-and-oracle.md)) |
| **Coverage**: share of the roughly 250 commands and of the property table that is implemented | The command and property tables |
| **Agent success**: share of evaluation tasks Claude completes through the CLI | The evaluation suite ([14-cli-for-claude.md](14-cli-for-claude.md)) |
