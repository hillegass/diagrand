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
| **Canvas on Xilem** | On a pinned `main` commit: a custom Masonry widget drawing 10,000 shapes with smooth pan and zoom, on Wayland (and, as first planned, X11, since given up), on integrated graphics. | On the Mac, yes: the widget draws only what is in view, and 10,000 objects take 19 ms in all and 5 ms for a window's worth, on the CPU. **On Wayland and X11 it has never been run.** That is the first thing to do on Linux. |
| **Shell pieces** | An in-window menu bar with submenus and shortcuts; copy and paste of custom data on Wayland (and, as first planned, X11, since given up). | The menu bar and the shortcuts are built, without submenus. The clipboard is the program's own; the system's has not been tried on any platform. |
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
| Read documents written by older versions | Done. The single-canvas layout of schema versions 4 and 6 is read, and written back in the same layout. A version-4 canvas color paints the page. |
| The built-in shapes, Bezier and custom shapes, adjustable shapes | Drawn, all of them, for this project, and checked by eye against OmniGraffle's picture of each: every one is the same kind of thing in the same place ([research/reverse-oracle.md](research/reverse-oracle.md)). |
| Fill: solid, linear, radial | Done, with colors converted to sRGB from whatever space the document names. Stipple, marker and the like are drawn flat, and `render` says so. |
| Stroke: width, color, dashes, cap, join, corner radius | Done, with inner, outer and double strokes. Freehand strokes are drawn plain, and `render` says so. |
| Shadows, beneath the object and beneath the layer | Done. |
| Rotation and flipping; groups; tables | Done. A table is drawn as its cells. |
| Lines: straight, curved, orthogonal, Bezier; connections; magnets | Done. Routes OmniGraffle saved are used as they stand; others are worked out, and agree with OmniGraffle's on 99.7% of straight and curved lines and on all 69 orthogonal lines the current build has routed for us. |
| The 30 arrowheads, with scaling | Drawn for this project, checked by eye against OmniGraffle's picture, and sized by the rule measured from it. |
| Line labels | Done: placed along the line where the document has no saved route, to within a hundredth of a point of the ten OmniGraffle has placed for us. |
| Rich text in shapes; wrap, padding, placement, clipping | Done with Parley and the machine's fonts. Text that fills a shape follows its outline. Symbols the named font lacks are drawn in another that has them, and `render` says which. |
| Images in shapes | Done for PNG, JPEG and TIFF, and for the first page of a PDF; stretched to the shape, cut to its outline, converted to sRGB from the color profile in the file, and at the opacity the shape gives. Tiled images and images at a manual size, with their scale and offset, are drawn as OmniGraffle draws them. Other vector kinds are left out and listed. |
| Export PNG, SVG, PDF | Done: `diagrand render`. In a PDF text is real text, and each shadow is a small bitmap, since PDF has no blur. |
| Window, pan, zoom, rulers, grid display, canvas switching | Done: `diagrand-app [FILE]` shows a canvas with its grid and rulers, each document in a window of its own, which can be dragged, scrolled and magnified by pointer or keys, beside a list of canvases and of layers with a small picture of each. Menus (the system's on a Mac, in the window elsewhere) and window-wide shortcuts open a document, export the canvas and move about; all of them run one table of commands, the start of `diagrand-ui-kit`. Opening, drawing and exporting happen away from the window. It draws only what is in view: 10,000 objects take 19 ms in all and 5 ms for a window's worth, on the CPU. Widgets and the whole window are tested with no screen. |

### M1 — Understand (L)

*Open any OmniGraffle document and say what is in it.*

- Convert the repository to a workspace; move the existing code into `diagrand-format`. *Done.*
- Read package directories and gzip-compressed plists. *Done.*
- The typed model with unknown-key preservation. *Done.* Reading old schema versions. *Done*; converting them to the current layout on saving is *to do*.
- Geometry strings, colors, the boolean and number quirks. *Done.*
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
- The writer: sparse defaults, regenerated caches, previews; the RTF writer. *The RTF writer is done for text in one style* (`diagrand-text/src/rtf_write.rs`); text of several styles is next but one ("What to do next", 2); regenerated caches and previews are to do, and so is writing a package (the same list, 8).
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
- Builds for Linux (Wayland; X11 is not supported, as decided on 2 December 2026) and macOS. *macOS done. On Linux CI builds it and passes every test; nobody has opened the window there.*

**Done when** any corpus document can be opened, navigated and exported, and a
10,000-object document pans and zooms smoothly.

### M6 — Edit (XL)

*A usable diagram editor.*

- Selection, move, resize; shape, line and text tools. *Done*, with several things stretched together. Hand and zoom tools: *to do* (the space bar and scrolling do the hand's and the zoom's work). Rotating by hand is *not to be done*: the owner's decision, 3 December 2026, since such handles confuse people; a shape is turned from the menu of the second button, the Arrange menu and the inspector's Turn.
- Grid: *done*, shown and snapped to. Smart guides and ruler guides: *done* (3 December 2026).
- Text editing with a single style: *done* for a shape's words, for words that stand alone, for a label typed onto a line, and for a shape that grows as it is typed in (all 3 December 2026). Input methods: *not tried*.
- Inspectors: *one panel so far*, with place and size, fill, stroke, line, text and shadow on or off. Dashes, corner radius, gradients, the shadow's own settings, text position, canvas size, canvas fill and grid are *to do*; each is a row that sets a property the table already has.
- Color picker, number fields, dialogs. *Done.*
- Undo and redo, save, New and Save As, the question before changes are lost: *done*. Cut, Copy and Paste: *done within the program*; the system's clipboard is *to do*. Autosave: *done*, 4 December 2026, with recovery at launch (`Plan/notes/window.md`). Drag and drop: *to do*.
- Layer and canvas editing in the sidebar; arrange commands. *Done.*

Nearly all of it has been tried only by tests: see "What to do next".

**Done when** a person can draw a flowchart from scratch, save it, and open it
in OmniGraffle looking the same.

### M7 — Diagram (XL)

*The features that make it OmniGraffle.*

- Rich text editing: the editor. Writing text of several styles, so that a change to a text keeps them, was moved up on 2 December 2026 ("What to do next", 2), and so, the same day, was a first editor of our own with a Format menu (`rich.rs`): typing keeps styles, and selected words can be made bold, italic, underlined, bigger or smaller and aligned. Still to come in it: the composing of an input method, the clipboard within the words, a font and a color for some words from the inspector.
- Magnets, the Connections inspector, line hops, the Diagram tool.
- The Outline tab and outlining commands; automatic layout and diagram styles in the interface.
- The stencil and template library, with a first set of original stencils and templates; the `stencil` commands; diagram styles; the stencil browser; the template chooser. *Begun on 5 December 2026, on the branch `stencils`: the library, four stencils, `stencils` and `place`, and the browser as the fifth panel at the right; `Plan/11` says what is built and what is not.*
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

Settled with the owner on 2 December 2026, and added to later the same day (2, 7 and 8 below, and X11 given up).

**Development moves to Linux.** Enough is now known of OmniGraffle that the
work no longer needs to sit beside it. The Mac stays what it has been for
this: the only place OmniGraffle runs. Questions for it are saved up
(below) and asked a batch at a time. [15-platforms.md](15-platforms.md),
"Moving to Linux", lists what has never run there.

In this order:

1. **Open the window on Linux.** Begun on 2 December 2026: the window came up on Wayland (COSMIC), drew its document, and closes by its ✕ and by Ctrl+W, asking first about changes; two faults were found and mended (see `15-platforms.md`, "Moving to Linux"). Still to be gone through by hand: the menu bar in the window, the file dialogs through the portal, typing, fonts through fontconfig, Control where the Mac has Command, the window taking the size that suits its document, and GNOME and KDE as well as COSMIC.
2. **Text of several styles, kept through an edit.** Added on 2 December 2026; *done the same day*, typing over styled words included, by an editor of our own (M7's, begun). OmniGraffle reads a text of several styles as `write_attributed` writes it and keeps every style (`corpus/probes/styled-set2.graffle`), and showed that a paragraph stating no alignment is set at the left (`research/reverse-oracle.md`, tenth run). Still to do on the Mac: run the corpus tests, so that the round trip covers OmniGraffle's own texts. Today the words of a shape are edited as plain text and written back in one style, and so is a text whose font, size or color is set (`properties::retext`): a document from OmniGraffle with one bold word loses it the moment the shape is touched, and nothing says so. The plan had this with the rich-text editor, late (M7); the loss cannot wait that long. Two parts, the first small:
   - *Say so.* The window and `diagrand set` say when what they are about to do will make a text of several styles into one, and `check` notes the shapes that have several, so that a person knows before and not after.
   - *Write several styles.* The RTF writer writes whatever `AttributedText` holds, held by the test the plan always meant for it: every text in the corpus read, written and read again to the same thing ([06-text.md](06-text.md)). Then setting one property of a text changes that property in every run and keeps the rest, and only typing over styled words in the window still flattens them, which waits for the editor in M7.
3. **The flowchart test**, which is M6's exit: a person draws a flowchart from nothing in the window, saves it, and OmniGraffle opens it looking the same. Nobody has tried. Most of what the window does has been tried only by tests (the list is in `CLAUDE.md`, "Where things stand"), and this one sitting will say more about what the window lacks than any plan. The drawing and saving can be done on Linux; the opening is one of the saved-up questions. *Drawn and saved on Linux on 3 December 2026* (`corpus/features/flowchart.graffle`, with its export `flowchart.png`); the sitting turned up a dozen things, each mended the same day (`CLAUDE.md`, "The window"). *OmniGraffle opened it on 4 December 2026 looking the same* (`flowchart2.graffle`, `flowchart2.png`, and a test of the pair): **the flowchart test is passed**, but for its canvas, which OmniGraffle took for one a point across (below, saved up for OmniGraffle).
4. **A small evaluation suite** ([14-cli-for-claude.md](14-cli-for-claude.md), "The evaluation suite"): ten tasks Claude attempts with the command line alone, scored by the tool's own commands. *The tasks and the scoring are built* (`evals/`, `crates/diagrand-evals`), and tests hold that each task can be done. Running them spends usage, so they are run when the owner says; no run has been made. Writing them found three gaps in the tool, listed there and since mended.
5. **Layout and `build`**: M4 as it now stands, above. *Done.*
6. **Four more checks**: uneven gaps in a row or column, one odd size among like shapes, text too small to read, text too like its background. *Done*: `uneven-gaps`, `odd-size`, `small-text`, `low-contrast`.
7. **The window**, as the flowchart test and use direct. Known to be missing: (a tool's style and the panel of the canvas's styles are built: [09-canvas-and-tools.md](09-canvas-and-tools.md), "A tool's current style"; to ask OmniGraffle: whether the style is kept with the document, and which the inspector shows with a drawing tool in hand and something selected); submenus (context menus on the canvas are *done*, 3 December 2026; pop-up lists are built and every choice of one among several in the inspector, the Canvas tab and the export sheet is one; color wells are not there; the Properties tab, with magnets, and the Document tab, with the brand and OmniGraffle's Document Data, are done, 3 December 2026; magnets are done the same day: View ▸ Magnets, line ends onto magnets, `connect --from-magnet`/`--to-magnet`, the Magnet tool, `add FILE magnet` and the `magnets` property with OmniGraffle's sets; stand-alone magnets, built the same day, were taken out on 4 December 2026, the owner's decision: OmniGraffle has them no longer, a line being attached to a line outright); on the export sheet (Escape to put it away, the menus greyed while it is up, and export of what is selected are *done*, 3 December 2026), export at several sizes at once; print; a question when the program is ended from outside. **The system's clipboard is not on this list any more**: with X11 given up it would be a Wayland data-device layer of our own, which winit 0.31 replaces, so it waits for Xilem to move to that ([15-platforms.md](15-platforms.md), "Clipboard"). Copy and paste between Diagrand's own windows work now.
8. **Writing packages.** *Done* on 2 December 2026 (`write_package` in `diagrand-format`): Save and the command line write a package as a package, as a whole new directory moved into place; to ask OmniGraffle: whether it opens one Diagrand wrote. A document that came as a package (a folder, with its images beside the plist) is read and cannot be saved: Save says so and writes nothing. It was noted as a state of things and was on no list of work until 2 December 2026. The writer must be atomic as the others are, keep the files it does not understand, and write an image once however many shapes show it ([03-file-format.md](03-file-format.md)).
9. **Brands** (the owner's design, 3 December 2026): how an organization's diagrams look, kept in a file a person can edit by hand (TOML): its colors, its fonts, and named styles, each a set of properties as `diagrand set` takes them. One brand at a time, the program's; not strict at all (what is on the brand is first and nearest to hand, and nothing off it is refused or marked); and brands take the place of palettes entirely. In three parts:
   - *The brand file, in place of palettes.* **Done** on 3 December 2026: `diagrand_engine::brand` reads and writes it (and reads a GIMP palette as a brand of colors alone), the window picks colors from the brand in use and keeps the user's in `~/.config/diagrand/brands`, and `diagrand brands` lists them, fonts and styles included. Two brands come with the program, `Light` (in use to begin with) and `Dark` (`crates/diagrand-engine/src/brands/`), each with a `background` that new documents and canvases are given and the Canvas tab can give the canvas showing; Soft and Bold are gone (the owner's decision, 3 December 2026). A new document is made in a brand chosen for it from a pop-up, Light chosen to begin with (in the empty window, and on a sheet that File ▸ New puts up). No warning is given when a dark canvas is exported without its background: whoever does that means to lay it over something dark (the owner, 3 December 2026).
   - *Named styles in use.* **Done** on 3 December 2026: a style says what it is `for` (shapes, lines, text); the drawing tools begin in the brand's first style for what they make, the panel of a tool's styles offers the brand's first, the Format menu, the context menu and the inspector's Brand Style… give one to what is selected in one step, and the brand's fonts come first in the font list. The brand's first font is what new words are set in, unless a style names one (done the same day).
   - *A brand made from a document.* **Done** on 3 December 2026: File ▸ Make Brand from Document in the window, and `diagrand brands --from DOCUMENT` on the command line, make a brand of a document's background, colors, fonts and each way its canvas's shapes, words and lines are drawn ("Shape 1", "Line 1"), for a person to prune and name in its file; `diagrand add` and `connect` take `--style NAME` and `--brand`. Not done: pruning and naming in the window, which waits for the window in which brands are edited.

**Which of these want the most able model.** The first two: the window on Linux is a matter of finding the toolkit's faults from logs, with nobody able to see the screen but the owner; and the second touches the RTF writer and the rule that an untouched document is written back as it was. The flowchart test is the owner's sitting and needs no model. The rest follows patterns that are set, and `CLAUDE.md` says how each is done.

Saved up for OmniGraffle, for the next sitting at the Mac:

- **What OmniGraffle keeps a canvas's note under** (4 December 2026): Diagrand keeps a canvas's note in its `UserInfo` (`DiagrandNote`), no document in the corpus having one. Give a canvas a note in OmniGraffle's Canvas Data, save, and see the key; if it has one, the note is to move there.

- **Line hops and inner shadows: what OmniGraffle writes** (4 December 2026). No document in the corpus has either, and the manual names only two kinds of hop (Round hops over, Round hops under). Give a line each Line Hops choice in turn, and a shape an inner shadow, save, and see the keys; export a picture of two crossing lines with hops. Until then Diagrand cannot read, write or draw them.
- **Stencils** (5 December 2026): in what order OmniGraffle's stencil browser lists a canvas's objects (Diagrand lists them from the back to the front); whether an object placed from a stencil keeps the name it had there (Diagrand's copy has none); what a stencil's file holds that a document's does not, if anything (make a stencil of two shapes in OmniGraffle, save it, and read it with `diagrand raw`); and whether OmniGraffle shows a stencil Diagrand wrote (`diagrand stencils Shapes --copy-to Shapes.gstencil`, put in its stencils folder).
- **A graphic of a kind OmniGraffle does not know** (5 December 2026; `Plan/23`, "What would make a file OmniGraffle cannot read"): give one shape of a flat document a `Class` that is no class of OmniGraffle's, open it there and save it: does it refuse the document, drop the one graphic, or keep it? Several things Diagrand might take from other tools (containers, lanes) could be new kinds of object if it keeps them, and must not be if it does not.
- **Tables as lists** (the same day; `Plan/23`, 23): whether a line can be joined to one cell of an OmniGraffle table and stays with it when rows are added or moved.
- **Natural Size and Make Same Size** (4 December 2026): whether OmniGraffle keeps a shape's middle or its top left corner when Arrange ▸ Size makes it another size; Diagrand keeps its middle, as it did for Make Same Width and Height.
- **A group turned over** (4 December 2026): the owner saw that OmniGraffle turns each shape of a group over and mirrors where each is, which Diagrand now does (`Command::Flip`). Still to see: whether OmniGraffle turns the shapes' magnets over with them (Diagrand does, so a line on the left magnet of a shape turned over left to right ends on its right), what it does with a turned shape in a group, and with lines in the group; and whether it writes anything on the group itself.

- **How OmniGraffle draws a double line** (4 December 2026): give a line a Double Stroke 4 points wide with an arrowhead at its head, and export a picture of it; Diagrand draws the gap down the line and the arrowhead as on a single line, which is a guess.
- **Pictures and reversed lines as Diagrand now writes them** (4 December 2026): make a copy of `corpus/features/flow.graffle`, then `diagrand image COPY @save --picture crates/diagrand-engine/assets/earth.jpg`, `diagrand set COPY @save image.sizing=natural image.scale=0.3`, `diagrand reverse COPY '#6'` and `diagrand set COPY '#6' head.scale=2`; open it in OmniGraffle (it was flat and is now zipped), see that the picture is where Diagrand draws it, at its size, and that the line points from Save record to Valid? with its arrowhead twice the size; then save it as a copy. And: whether OmniGraffle's own Reverse leaves the arrowheads with the head and tail, as Diagrand's does, or moves them. **Before that, run the corpus tests on the Mac** (`installed_documents_round_trip`): the model now writes a picture's sizing, which every one of OmniGraffle's documents with a picture must still pass through unchanged.

- **What "Route from object centers" writes** (4 December 2026): the fourth tick of the Connections inspector for a line, which Diagrand does not have, no document in the corpus showing it. Tick it on a line, save the document, and see what key it writes; untick it on another. And, for the three Diagrand now has (`connections`, `line.connects`, `line.labels`): that a line whose ends may not connect cannot be dragged onto a shape, and whether a line already attached to a shape that then refuses lines stays on it, as Diagrand keeps it.

- **Whether OmniGraffle keeps the mark of an equation** (4 December 2026): a shape whose words are LaTeX, marked by the word `YES` under `DiagrandEquation` in its `UserInfo`, as a label's angle to its line is kept and was kept. Make one with `diagrand add FILE text --text '$E = mc^2$' --at 40,40 equation=yes`, open it in OmniGraffle, move it, save it as a copy, and see that `diagrand describe` still says `equation`. Also: what OmniGraffle does to the size of such words, which it measures as the LaTeX (Plan/20, section 6, "What is not known").

- How it routes an orthogonal line between shapes that are turned: open `corpus/probes/squarerotated.graffle`, move a box a little so that it routes the line again, and save it as `squarerotated2.graffle` with a picture. Diagrand begins such a line where the level or upright way out from the middle of the shape crosses its outline (4 December 2026), which is a guess. *The owner saved `squarerotated2.graffle` that day without moving anything, so OmniGraffle kept the route it was given and its own routing is still unseen; what its picture did show is that a line is cut where it last leaves its shape, which Diagrand now does (`research/reverse-oracle.md`, twenty-first run). To see its routing, a box must be moved in OmniGraffle before saving.*

- **`corpus/probes/written.graffle`** (4 December 2026), to be saved as `written2.graffle`: the three things Diagrand writes differently since that day's sitting, none of which has yet been through OmniGraffle as Diagrand writes it. A magnet put inside a shape by `add magnet`, and the line on it; a label at an angle to its line, the angle in the label's `UserInfo`; a canvas made without edges by `diagrand canvas`, which now says `AutoAdjust` 15. *Saved the same day, and all three kept as written (`research/reverse-oracle.md`, twentieth run).*

- A picture of a canvas with shadows, exported, to compare with ours: the previews it saves leave shadows out. *The probe is written (4 December 2026): `corpus/probes/looks.graffle` (`looks_probe` in `make_fixtures.py`) has three shadows (every default; soft and blue; sharp) and four swatches, a blue and a gray each with sRGB named and with no space named. OmniGraffle is to export it as a PNG at 200%, `looks2.png`, and save it as `looks2.graffle`.* **Answered the same day** (`research/reverse-oracle.md`, thirteenth run): OmniGraffle's shadows are ours to within 10 levels of 255 at the worst pixel, and a color that names no space is Generic RGB, as assumed. A test holds our picture to its export. Nothing to change. *The owner's screenshots of 2 December 2026 show OmniGraffle drawing the showcase document's shadows (a default one, a soft blue one, a sharp one): kept out of the repository in `examples/`, and not yet compared with ours.*
- The same for a color that names no space: in the same probe, and answered with it.
- The flowchart drawn in Diagrand's window (3, above). *Done on 4 December 2026: OmniGraffle opened it and kept everything drawn, and its picture is ours but for the font (`corpus/features/flowchart2.graffle`, `flowchart2.png`; `research/reverse-oracle.md`, eleventh run). The canvas alone did not come through, which the next asks about.*
- **What a canvas without edges must state.** Diagrand wrote the flowchart's as `CanvasSizingMode` 2 with a size and nothing else, and OmniGraffle made it a fixed canvas a point across. `corpus/probes/canvases.graffle` (4 December 2026) has eight canvases, each named for what it states: *Answered the same day, and not settled* (`canvases2.graffle`; `research/reverse-oracle.md`, fourteenth run): every canvas of mode 2 came back fixed, whatever else it stated, so an origin and a background are not what is wanting. **Next: the owner makes a document in OmniGraffle with a canvas of each kind its Canvas inspector offers (Fixed, Flexible, Infinite, and one with "Size uses printer pages"), each named for what it is, and saves it as `corpus/probes/sizing.graffle`.** *Made the same day* (`research/reverse-oracle.md`, sixteenth run): mode 2 is Infinite, and a canvas that grows, flexible or without edges, states `AutoAdjust` 15 and the extent of what is on it as its size and `CanvasDimensionsOrigin`. **Next: `corpus/probes/edgeless.graffle`**, six canvases of mode 2 named for which of those each states, to be saved as `edgeless2.graffle`; then the model's writer is to write a canvas without edges as OmniGraffle does. Also found: a fixed canvas sized in printer's pages states no size, only a count of pages, and Diagrand reads it as having none. **Settled the same day** (`edgeless2.graffle`; eighteenth run): `AutoAdjust` 15 is what is needed and all that is, and Diagrand now writes it for every canvas it makes flexible or without edges (`Canvas::grows`, `Canvas::set_sizing`). A document Diagrand made without edges before then, the flowchart among them, still lacks it until its sizing is set again.
- **Run the tests that read OmniGraffle's bundled documents**, which skip on Linux. *Done on 4 December 2026: two failed and were mended (a test of font families that a Mac's Arial Black broke, and an RTF color component of `\c100001` in OmniGraffle's German Mind Map, which the reader now holds to 1), and all 737 pass.* What they were to check (`Plan/15-platforms.md`): since 3 December 2026 a label OmniGraffle set along its line is drawn turned with it, the brands' fonts fall back, and `palette.rs` is gone; the corpus passing through unchanged and the fidelity scores are the check.
- The order of OmniGraffle's corner magnets: give a shape "on each vertex" or "4: NE, NW, SE, SW" in its Connections inspector and save; Diagrand's `corners` set is a guess (NE, NW, SE, SW). *Made by hand on 4 December 2026 (`corpus/probes/byhand.graffle`; `research/reverse-oracle.md`, seventeenth run): the preset wrote (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5), (-0.5, -0.5), round from the top right, and at a half where Diagrand's are at 1. Whether a half is the corner or half way to it is not known: every magnet seen before was on the frame or beyond it. The owner drew a line to the top right magnet (`byhand2.graffle`: its end is at the corner) and then put a magnet inside the rectangle and drew a line to that (`byhand3.graffle`: its end is inside, where the coordinates say with the whole width as 1). **Settled: the frame is at a half.** `magnet_point`, the Magnet tool's `as_magnet` and the presets were changed that day (`corners` is OmniGraffle's own; `eight` is its installed documents' set). Not seen: what its present build writes for the middles of the sides.*
- How it turns a label (`RotationType`, 3 December 2026). *The probe is written by Diagrand (4 December 2026): `corpus/probes/turned.graffle`, from `turned.script.txt`, one slanting line with a label turned each of the six ways. OmniGraffle is to open it, export what it shows as `turned2.png`, and save it as `turned2.graffle`: the picture and the `Rotation` it saves answer the questions below, and the copy says whether `DiagrandAngleToLine` is kept.* *Answered the same day (`turned2.graffle`, `turned2.png`; `research/reverse-oracle.md`, twelfth run): OmniGraffle kept every label and drew each as Diagrand does, vertical reading upward, parallel the right way up, a custom angle from the page; and it dropped `DiagrandAngleToLine`, so a label at an angle to its line is one at an angle from the page after OmniGraffle has saved it. It believed the `Rotation` stated, so the owner then dragged the line's head elsewhere in OmniGraffle (`turned3.graffle`): it worked every turn out as Diagrand does, and Diagrand, given the same drag, puts each label within a hundredth of a point of OmniGraffle's. Settled. The angle to the line was moved to the label's `UserInfo` the same day, which OmniGraffle keeps.* The questions were: a document with one line slanting, and four labels on it, one each set in OmniGraffle to vertical, parallel, perpendicular and a custom angle of 30°, saved: which way vertical reads (Diagrand reads upward, 270°), whether parallel keeps the words the right way up as Diagrand does, and whether a custom angle is from the page (Diagrand's assumption) or from the line. And whether it keeps Diagrand's `DiagrandAngleToLine` key on a label.
- Which keys it writes for Document Data: set every field of its Document Data inspector, and the lists, in a new document, save it, and copy it here. *Done on 4 December 2026 for the five fields and Authors (`byhand.graffle`): Subject, Copyright, Version and Description as Diagrand had them, Authors as a list, and Comments as `kMDItemComments`, which Diagrand had without its s and now writes right. The other four lists were left empty, and the owner could not find where OmniGraffle sets them; their keys stay Spotlight's names, unseen.*
- Whether a key it does not know survives being opened and saved. In particular, whether it keeps `Brand` in a document's `UserInfo`, where Diagrand writes the brand a document was made in (3 December 2026): `corpus/probes/dark.graffle` (4 December 2026, `dark_probe` in `make_fixtures.py`) states `Brand` there as the window writes it, and gives its one shape a `UserInfo` with a key of ours, to see whether a graphic's is kept too. **Answered the same day: OmniGraffle kept both** (`dark2.graffle`; `research/reverse-oracle.md`, fifteenth run). So the brand's name survives; and a label's angle to its line is now kept in the label's `UserInfo` (the owner's word, the same day), where it should survive too. A label Diagrand wrote so came back from OmniGraffle with it (`written2.graffle`).
- Whether it opens a package Diagrand wrote, and what it writes into one of its own (whether its pictures of the document are under `QuickLook/`).
- **How it keeps a canvas's background picture** (4 December 2026). Diagrand keeps one as a shape keeps its picture, by `ImageID` and the fit keys on the canvas's `BackgroundGraphic`, a guess from that graphic being a shape in its files; no document seen has one. Give a canvas a background picture in its Canvas inspector, save, and copy the file here; then open in OmniGraffle a canvas Diagrand gave one (the window's Canvas tab, Background, Choose Picture…) and see that it shows.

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

**Printing waits** (the owner's decision, 4 December 2026): it wants different code on each system (the Mac's print operation and dialog; on Linux GTK's print dialog or the desktop's print portal, and CUPS), and each would be handed a PDF anyway. Until then a person exports a PDF and prints that. Margins wait with it.
