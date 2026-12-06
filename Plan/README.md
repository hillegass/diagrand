# Diagrand: the plan

Diagrand is a diagramming application, written in Rust on the Linebender
libraries, that reads and writes OmniGraffle 7 documents. It targets Linux,
also runs on macOS, and comes with a command-line tool designed so that Claude
can build and inspect diagrams without seeing a screen.

This directory is the plan for building it. It began on a Mac, beside
OmniGraffle, and from 2 December 2026 most of the work moves to Linux. The
table under [Status](#status) says what exists; [17](17-roadmap.md), "What to
do next", says what comes next.

## The plan in six points

1. **A headless core, two front ends.** Everything that makes the program a diagram editor (file format, model, geometry, text, layout, rendering, commands, undo) is a set of libraries with no window system and no GPU. The Xilem application and the `diagrand` command-line tool are both thin layers over it.
2. **Files first.** Compatibility is measured, not assumed: every document must load, round-trip without losing anything (including data Diagrand does not understand), and open again in OmniGraffle.
3. **OmniGraffle is the test oracle.** The installed application opens the files we write, and what it saves answers the question each was written to ask. Where the manual is silent, the application answers, and the answer becomes a test. (The first plan was to script it. That needs OmniGraffle Pro, which the owner's copy is not, so the owner opens and saves each document by hand: [research/reverse-oracle.md](research/reverse-oracle.md).)
4. **One renderer, many outputs.** A canvas becomes one display list, which is drawn to the screen, PNG, SVG and PDF. What Claude renders is what the user sees.
5. **The command line leads.** Each capability is built and tested headlessly, exposed through the CLI, and only then given an interface. The product is useful, to Claude especially, long before the GUI is finished.
6. **Xilem is used with care.** It is promising and unfinished. The plan pins a commit, keeps toolkit code in two crates, and budgets for building the menus, dialogs, trees and clipboard support it lacks.

## Files

| File | Subject |
|---|---|
| [01-scope-and-features.md](01-scope-and-features.md) | What "clone" means, the feature list in tiers, what is left out |
| [02-architecture.md](02-architecture.md) | Crates, key decisions, how an edit flows |
| [03-file-format.md](03-file-format.md) | Containers, schema, lossless round-tripping, versions |
| [04-document-model.md](04-document-model.md) | The typed document: canvases, layers, graphics, style, identity |
| [05-rendering.md](05-rendering.md) | Display list, shapes, fills, strokes, shadows, back ends |
| [06-text.md](06-text.md) | RTF, attributed text, layout, the editing engine, variables |
| [07-lines-and-connections.md](07-lines-and-connections.md) | Magnets, routing, arrowheads, hops, labels, the diagram as a graph |
| [08-gui-shell-xilem.md](08-gui-shell-xilem.md) | State of Xilem and Masonry, missing widgets, application structure |
| [09-canvas-and-tools.md](09-canvas-and-tools.md) | The canvas widget, hit testing, tools, in-place text editing |
| [10-inspectors-and-sidebar.md](10-inspectors-and-sidebar.md) | Inspectors, the property table, the sidebar tabs |
| [11-stencils-templates-styles.md](11-stencils-templates-styles.md) | The library, stencil browser, templates, diagram styles |
| [12-automatic-layout.md](12-automatic-layout.md) | Hierarchical, force-directed, circular and radial layout |
| [13-import-export.md](13-import-export.md) | Export formats and areas, DOT and other imports, printing |
| [14-cli-for-claude.md](14-cli-for-claude.md) | The command-line tool: commands, output design, checks, live mode |
| [15-platforms.md](15-platforms.md) | Linux specifics, macOS support, clipboard, fonts, packaging |
| [16-testing-and-oracle.md](16-testing-and-oracle.md) | The oracle, the corpus, kinds of test, the fidelity scorecard |
| [17-roadmap.md](17-roadmap.md) | Spikes, milestones with exit criteria, next steps |
| [18-risks-and-open-questions.md](18-risks-and-open-questions.md) | Decisions needed, risks, open technical questions |
| [19-security.md](19-security.md) | Untrusted documents: no execution, parsing limits, links, the CLI and Claude |
| [20-better-than-omnigraffle.md](20-better-than-omnigraffle.md) | Where Diagrand could do better than OmniGraffle, and the code that exists only to imitate it. A running list |
| [21-suggestions-for-linebender.md](21-suggestions-for-linebender.md) | What building on Xilem, Masonry, Vello and Parley has taught us that their authors might want to hear: faults, gaps, traps, and what worked. A running list |
| [22-suggestions-for-ratex.md](22-suggestions-for-ratex.md) | The same for RaTeX, which sets Diagrand's equations. A running list |
| [23-what-diagrand-could-become.md](23-what-diagrand-could-become.md) | A proposal of where Diagrand might go next, written 4 December 2026 at the owner's invitation. Nothing in it is agreed until the owner says |
| [24-preferences.md](24-preferences.md) | What preferences might hold, when the program has them: a list to add to. Not to be built until the owner says |

### Working notes

[notes/](notes/) holds what has been learned in the building that a session
needs before it changes an area: the rules of the window, each with its date;
what OmniGraffle has confirmed; how the model keeps a document whole; traps.
`CLAUDE.md`, at the top of the repository, says which to read before what.
They were sections of that file until 4 December 2026.

| File | Contents |
|---|---|
| [notes/window.md](notes/window.md) | The window: the owner's rules for it, the toolkit's traps, how it is tested |
| [notes/omnigraffle.md](notes/omnigraffle.md) | What OmniGraffle has confirmed, in short, and how more is learned |
| [notes/model.md](notes/model.md) | How a document nobody touched is written back as it was |
| [notes/drawing.md](notes/drawing.md) | Outlines, routes, colors, images, pictures |
| [notes/changing-documents.md](notes/changing-documents.md) | Commands, settling, properties, layout |
| [notes/command-line.md](notes/command-line.md) | The rules of the `diagrand` command |
| [notes/pitfalls.md](notes/pitfalls.md) | Traps met once |
| [notes/machines.md](notes/machines.md) | Arriving at the Linux machine, or back from the Mac |
| [notes/standing.md](notes/standing.md) | What is built, what has been seen and by whom |
| [notes/layout.md](notes/layout.md) | Every crate, module by module |

### Research notes

The plan rests on the research documents in [research/](research/). They are
long, detailed and not polished; the plan files summarise what matters and link
to them for the rest.

| File | Contents |
|---|---|
| [research/manual-1-basics-tools.md](research/manual-1-basics-tools.md) | Concepts, window, canvas, layers, every tool, preferences |
| [research/manual-2-inspectors-stencils.md](research/manual-2-inspectors-stencils.md) | Every inspector control, stencils, workspaces, presentation mode |
| [research/manual-3-export-menus.md](research/manual-3-export-menus.md) | Templates, export, variables, import, every menu item, a command list |
| [research/file-format.md](research/file-format.md) | The document schema, key by key, from 60 sample documents |
| [research/linebender.md](research/linebender.md) | Xilem, Masonry, Vello, Kurbo, Parley and related crates as of 2026-11-30 |
| [research/reverse-oracle.md](research/reverse-oracle.md) | What OmniGraffle did with a document Diagrand wrote: the first reverse-oracle run |

## Where to start reading

| If you want to know… | Read |
|---|---|
| whether the approach is sound | [02](02-architecture.md), then [18](18-risks-and-open-questions.md) |
| what gets built, and in what order | [01](01-scope-and-features.md), then [17](17-roadmap.md) |
| how Claude will use it | [14](14-cli-for-claude.md) |
| how hard the Xilem part is | [08](08-gui-shell-xilem.md) and [09](09-canvas-and-tools.md) |
| how compatibility is guaranteed | [03](03-file-format.md) and [16](16-testing-and-oracle.md) |
| whether it is safe to open a file from a stranger | [19](19-security.md) |

## Findings that shaped the plan

| Finding | Effect |
|---|---|
| A `.graffle` file is a zip, a package directory or a bare plist; the plist may be XML, binary or gzip-compressed | One reader that sniffs the form ([03](03-file-format.md)) |
| Only six kinds of graphic exist in the file; text boxes, images, labels and table cells are all shapes | A small model with roles as properties ([04](04-document-model.md)) |
| All text is Cocoa RTF inside a string | An RTF reader and writer are required ([06](06-text.md)) |
| The outline and automatic layout are derived from line connections; nothing stores a tree | One graph view serves the outline, layout and the CLI ([07](07-lines-and-connections.md)) |
| Files store each line's routed path as a cache | About 970 reference routes are available for testing our router ([07](07-lines-and-connections.md)) |
| Automatic layout uses Graphviz's engine names and parameters | Built-in engines, of our own; an adapter for Graphviz itself is left out for now ([12](12-automatic-layout.md)) |
| Xilem's last release is 13 months old, and `main` has replaced its layout and paint APIs | Pin a commit; isolate the toolkit ([08](08-gui-shell-xilem.md)) |
| Masonry has no menus, dialogs, tabs, trees, color picker, rich clipboard or drag and drop | A `diagrand-ui-kit` crate, budgeted explicitly ([08](08-gui-shell-xilem.md)) |
| `vello_cpu` renders to PNG with no GPU or display | The CLI can render anywhere ([05](05-rendering.md), [14](14-cli-for-claude.md)) |
| Nothing in the stack edits rich text, sets text on a path, or does boolean path operations | Built here, or taken from a third-party crate, late in the roadmap ([06](06-text.md), [05](05-rendering.md)) |

## Status

As of 2 December 2026. [17-roadmap.md](17-roadmap.md) has it milestone by
milestone, and `CLAUDE.md` at the root says what has been verified by a
person and what only by tests.

| Item | State |
|---|---|
| Plists, and every container form: zip, package, flat; XML, binary, gzip | Done (`crates/diagrand-format`). Packages are written too, since 2 December 2026. |
| The typed model, with nothing lost on the way through | Done, for schema versions 4 to 16 (`crates/diagrand-model`). Every document shipped with OmniGraffle passes through unchanged. |
| Text: RTF read, text in one style written, layout with the machine's fonts | Done (`crates/diagrand-text`). Text in several styles is read and kept, not yet written anew, so an edit to one flattens it: second on the list of what to do next ([17](17-roadmap.md)). |
| Geometry: every built-in outline and arrowhead, routing, labels | Done, drawn for this project (`crates/diagrand-geom`) |
| Pictures: PNG, SVG, PDF, and the screen, from one display list | Done (`crates/diagrand-render`) |
| Changing documents: commands, undo, the property table, checks | Done for what a flowchart needs (`crates/diagrand-engine`) |
| The command-line tool, and the skill that teaches it to Claude | Done as far as tier 2 goes but for layout, four checks and the evaluation tasks (`crates/diagrand-cli`, `skills/diagrand`) |
| The window: viewing | Done on the Mac (`crates/diagrand-app`). Never opened on Linux. |
| The window: editing | Well begun: select, move, resize, draw, type, arrange, inspect, layers and canvases, save. Mostly tried by tests alone. |
| Opening in OmniGraffle what Diagrand wrote | Done eight times, by hand ([research/reverse-oracle.md](research/reverse-oracle.md)). It keeps what Diagrand's commands write. |
| Layout and building from DOT | Done with one engine, hierarchical, of our own: `diagrand layout` and `diagrand build` |
| Stencils, templates, rich text, the Outline tab, live mode | Not started |
| Decisions made | Xilem `main`; no reuse of OmniGraffle's outlines or bundled documents; MIT licence; private repository; improvements on OmniGraffle allowed; pictures close, not identical; the application itself not inspected; Graphviz left out for now; development on Linux from here ([18](18-risks-and-open-questions.md)) |
| Decisions still open | None. One loose end, in [18](18-risks-and-open-questions.md) |
