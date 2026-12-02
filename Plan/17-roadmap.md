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

## Spikes: what they found

Each was a question the plan depended on. All have been asked; one answer is
still owed, and it is Linux's.

| Spike | Question | What was found |
|---|---|---|
| **Reverse oracle** | Does OmniGraffle open a minimal document we write? Which keys does it require? Does it recompute line paths or trust ours? | It opens a document of four keys and supplies the rest. It recomputes routes, the ends of attached lines and the places of labels on opening, but believes a route it is given. It keeps what Diagrand's commands write. Run eight times, by hand: it cannot be scripted ([research/reverse-oracle.md](research/reverse-oracle.md)). |
| **Canvas on Xilem** | On a pinned `main` commit: a custom Masonry widget drawing 10,000 shapes with smooth pan and zoom, on Wayland and X11, on integrated graphics. | On the Mac, yes: the widget draws only what is in view, and 10,000 objects take 19 ms in all and 5 ms for a window's worth, on the CPU. **On Wayland and X11 it has never been run.** That is the first thing to do on Linux. |
| **Shell pieces** | An in-window menu bar with submenus and shortcuts; copy and paste of custom data on Wayland and X11. | The menu bar and the shortcuts are built, without submenus. The clipboard is the program's own; the system's has not been tried on any platform. |
| **RTF round trip** | Do all 3,500 RTF strings in the corpus read and write back unchanged in meaning? | Every one is read, in whatever character set. The writer writes text in one style, so the round trip of text in several styles is still to do; until then such text is written back as it was read, untouched. |
| **Orthogonal routing** | Can the saved line paths in the corpus be reproduced by a simple rule set? | Yes, for the current build of OmniGraffle: all 69 orthogonal lines it has routed for us. Older builds put the bar elsewhere, and are not chased. |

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

The reverse oracle has been run eight times, by hand: documents Diagrand
wrote, from nothing and by its commands, opened in OmniGraffle and came back
whole ([research/reverse-oracle.md](research/reverse-oracle.md)).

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
- The connection graph (*done*) and outline tree (*to do, with the Outline tab in M7*).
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
- CLI: `render` and `sketch` (*done*); `export` (*to do*: `render` does its work for one canvas at a time).
- The fidelity scorecard. *Started*: routes are scored against the routes OmniGraffle saved, and pictures of the three probes against the pictures it saved (`crates/diagrand-render/tests/fidelity.rs`). The owner's rule is that pictures be close, not identical, so the scores are floors against regressions and not targets.

**Done when** routed line paths match the paths saved in the corpus within a
tolerance, and at least 80% of corpus canvases pass the picture comparison,
with every failure explained.

### M3 — Change (XL)

*Edit documents safely, without a GUI.*

- `Command`, `Session`, snapshot undo, change reports, and `settle` (re-route, re-label, resize canvas). *Done* for moving and resizing: `Command::Move` and `Command::SetBounds`, after which every line attached to what changed is aimed again, the route OmniGraffle saved with it is dropped, and its labels follow (`crates/diagrand-engine/src/arrange.rs`). The route of each such line is written with it. Growing a flexible canvas to fit is to do.
- The writer: sparse defaults, regenerated caches, previews; the RTF writer. *The RTF writer is done for text in one style* (`diagrand-text/src/rtf_write.rs`); text of several styles, regenerated caches and previews are to do.
- The property table. *Done*, with 38 properties (`crates/diagrand-engine/src/properties.rs`): each has a name, the kind of value it takes, what it applies to, and how it is read and set. `set`, `properties` and, later, the inspectors are driven by it. A test holds that every property takes back what it gives, on every graphic of four documents.
- CLI: `new`, `add`, `connect`, `set`, `move`, `resize`, `align`, `distribute`, `order`, `group`, `delete`, `duplicate`, `apply`, with relative placement and selectors. *Done*, and `layer`, `relayer` and `canvas` besides, with `-o` and `--dry-run`.
- CLI: `check`, `relations`, `diff`, `styles`, `show`, `properties`. *Done.* `check` has twenty-two checks ([14-cli-for-claude.md](14-cli-for-claude.md)).
- The Claude Code skill (*done*) and the first agent evaluation tasks (*to do, and next*: "What to do next").

**Done when** documents written by Diagrand open correctly in OmniGraffle, every
command undoes exactly, and Claude can complete the basic evaluation tasks
using only the CLI.

### M4 — Arrange (L) (done, as it now stands)

*Go from a description to a finished diagram.*

Brought forward, by the owner's decision of 2 December 2026, because it is
the most that can still be done for Claude: a description in, a finished
diagram out.

- One layout engine, hierarchical, as a command of the engine and `diagrand layout` ([12-automatic-layout.md](12-automatic-layout.md)). It is our own: Graphviz is left out for now ([18-risks-and-open-questions.md](18-risks-and-open-questions.md)). *Done.*
- DOT import, and `diagrand build`, which makes a document from a DOT file and lays it out. *Done.*

**Done when** `diagrand build` turns a DOT file into a styled diagram that
passes `check` with no warnings. *It does*, for a flowchart with a loop back
and a line across several ranks; a test holds it.

Later, each by demand: the other three engines; rank constraints; layout in
the window; DOT export; the Mermaid subset; data variables. The stencil and
template library has moved to M7: OmniGraffle's cannot be reused, so it means
drawing a library of our own, which is work with no end and nothing waiting
on it.

## GUI track

### M5 — See (L)

*A viewer.*

- Pin Xilem (*done*); set up `diagrand-ui-kit` with menus and shortcuts (*done*), tabs and a tree (*to do, when the Outline tab needs them*).
- The window: toolbar, sidebar, canvas area, rulers, zoom controls. *Done*, with one sidebar.
- The canvas widget: display, pan, zoom, selection highlight, hit testing. *Done.*
- Layers list with thumbnails; canvas switching. *Done.*
- Open and export through native dialogs (*done*); print (*to do*).
- Builds for Linux (Wayland and X11) and macOS. *macOS done. On Linux CI builds it and passes every test; nobody has opened the window there.*

**Done when** any corpus document can be opened, navigated and exported, and a
10,000-object document pans and zooms smoothly.

### M6 — Edit (XL)

*A usable diagram editor.*

- Selection, move, resize; shape, line and text tools. *Done*, with several things stretched together. Rotating by hand, and hand and zoom tools: *to do* (the space bar and scrolling do the hand's and the zoom's work).
- Grid: *done*, shown and snapped to. Ruler guides and smart guides: *to do*.
- Text editing with a single style: *done* for a shape's words and for words that stand alone; a label typed onto a line, and a shape that grows as it is typed in, are *to do*. Input methods: *not tried*.
- Inspectors: *one panel so far*, with place and size, fill, stroke, line, text and shadow on or off. Dashes, corner radius, gradients, the shadow's own settings, text position, canvas size, canvas fill and grid are *to do*; each is a row that sets a property the table already has.
- Colour picker, number fields, dialogs. *Done.*
- Undo and redo, save, New and Save As, the question before changes are lost: *done*. Cut, Copy and Paste: *done within the program*; the system's clipboard is *to do*. Autosave and drag and drop: *to do*.
- Layer and canvas editing in the sidebar; arrange commands. *Done.*

Nearly all of it has been tried only by tests: see "What to do next".

**Done when** a person can draw a flowchart from scratch, save it, and open it
in OmniGraffle looking the same.

### M7 — Diagram (XL)

*The features that make it OmniGraffle.*

- Rich text editing.
- Magnets, the Connections inspector, line hops, the Diagram tool.
- The Outline tab and outlining commands; automatic layout and diagram styles in the interface.
- The stencil and template library, with a first set of original stencils and templates; the `stencil` commands; diagram styles; the stencil browser; the template chooser.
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

Settled with the owner on 2 December 2026.

**Development moves to Linux.** Enough is now known of OmniGraffle that the
work no longer needs to sit beside it. The Mac stays what it has been for
this: the only place OmniGraffle runs. Questions for it are saved up
(below) and asked a batch at a time. [15-platforms.md](15-platforms.md),
"Moving to Linux", lists what has never run there.

In this order:

1. **Open the window on Linux.** It is the one spike never run: Wayland and X11, the menu bar in the window, the file dialogs through the portal, the question before changes are lost, fonts through fontconfig, Control where the Mac has Command. Everything short of a real window passes in CI; expect faults of the kind the first Linux test run found, which the Mac had hidden.
2. **The flowchart test**, which is M6's exit: a person draws a flowchart from nothing in the window, saves it, and OmniGraffle opens it looking the same. Nobody has tried. Most of what the window does has been tried only by tests (the list is in `CLAUDE.md`, "Where things stand"), and this one sitting will say more about what the window lacks than any plan. The drawing and saving can be done on Linux; the opening is one of the saved-up questions.
3. **A small evaluation suite** ([14-cli-for-claude.md](14-cli-for-claude.md), "The evaluation suite"): ten tasks Claude attempts with the command line alone, scored by the tool's own commands. *The tasks and the scoring are built* (`evals/`, `crates/diagrand-evals`), and tests hold that each task can be done. Running them spends usage, so they are run when the owner says; no run has been made. Writing them found three gaps in the tool, listed there and since mended.
4. **Layout and `build`**: M4 as it now stands, above. *Done.*
5. **Four more checks**: uneven gaps in a row or column, one odd size among like shapes, text too small to read, text too like its background. *Done*: `uneven-gaps`, `odd-size`, `small-text`, `low-contrast`.
6. **The window**, as the flowchart test and use direct. Known to be missing: the system's clipboard; a label typed onto a line; a shape that grows as it is typed in; more of the inspector; rotating by hand; guides; submenus and context menus; print; a question when the program is ended from outside.

Saved up for OmniGraffle, for the next sitting at the Mac:

- A picture of a canvas with shadows, exported, to compare with ours: the previews it saves leave shadows out. *The owner's screenshots of 2 December 2026 show OmniGraffle drawing the showcase document's shadows (a default one, a soft blue one, a sharp one): kept out of the repository in `examples/`, and not yet compared with ours.*
- The same for a colour that names no space.
- The flowchart drawn in Diagrand's window (2, above).
- Whether a key it does not know survives being opened and saved.

What has been confirmed there already is in
[research/reverse-oracle.md](research/reverse-oracle.md) and, in short, in
`CLAUDE.md`.

## Keeping score

Two things are measured, and a third was dropped.

| Measure | Source |
|---|---|
| **Fidelity**: our routes against the routes OmniGraffle saved, and our pictures of the probes against its own | `crates/diagrand-geom/tests/routes.rs` and `crates/diagrand-render/tests/fidelity.rs`. The owner's rule is that pictures be close, not identical, so these are floors against going backward and not targets. |
| **Agent success**: share of evaluation tasks Claude completes through the CLI | The evaluation suite (`evals/README.md`). No run yet. |

The plan once promised a third number, the share of OmniGraffle's roughly 250
commands that is built. It was never worked out and would say little: what
matters of a command is whether anyone misses it, which the flowchart test
and the evaluation tasks find out directly.
