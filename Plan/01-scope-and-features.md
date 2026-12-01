# 01 — Scope and features

## What is being built

Diagrand is a diagramming application that reads and writes OmniGraffle 7
documents, runs on Linux (and macOS), and can be driven from a command line by
a person or by Claude.

"Clone" here means three things, in order of importance:

1. **File compatibility.** A `.graffle`, `.gstencil` or `.gtemplate` file opens in Diagrand, looks the same, can be edited, and opens again in OmniGraffle with nothing lost.
2. **Behavioural compatibility.** The model works the way OmniGraffle's does: canvases, layers, shapes, lines with magnets, groups, the outline derived from connections, automatic layout, stencils, templates.
3. **Familiar interaction.** The same tools, inspectors and sidebar, with the same names and, where practical, the same keys.

Compatibility is the floor, not the ceiling. Where Diagrand can do something
better than OmniGraffle it may, provided documents still pass between the two
programs unchanged in appearance; the rules are in
[18-risks-and-open-questions.md](18-risks-and-open-questions.md).

It does **not** mean copying OmniGraffle's artwork, icons, stencil content,
name or branding ([18-risks-and-open-questions.md](18-risks-and-open-questions.md)).

## Sources

| Source | Used for | Notes |
|---|---|---|
| The OmniGraffle 7 reference manual | Features and behaviour | Summarised in three inventories under [research/](research/). |
| About 60 distinct documents shipped inside the application | The file format | Schema reference in [research/file-format.md](research/file-format.md). |
| The application's scripting dictionary and Omni's published automation API | Names of properties and enumerations | |
| The running application | Anything the manual leaves unsaid | Used as a test oracle ([16-testing-and-oracle.md](16-testing-and-oracle.md)). |

The research notes were produced by reading those sources in bulk. They are
inputs to the plan, with their own lists of gaps and ambiguities, and have not
been checked line by line.

## No editions

OmniGraffle splits its features into Standard and Pro. Diagrand has one edition.
The split is still useful as a rough guide to order: Standard features are the
core of the product and come first.

## Feature tiers

| Tier | Meaning |
|---|---|
| **0** | Headless foundation: needed before anything else |
| **1** | Viewer: open, display, navigate, export |
| **2** | Editor: what most diagrams need |
| **3** | Diagramming: what makes it OmniGraffle and not a drawing program |
| **4** | Advanced: OmniGraffle's Pro features and the long tail |
| **—** | Not planned |

### Documents and files

| Feature | Tier | Detail in |
|---|---|---|
| Read all container forms (zip, package, flat; XML, binary and gzip plists) | 0 | [03](03-file-format.md) |
| Write zipped and flat documents; preserve unknown data | 0 | [03](03-file-format.md) |
| Read documents written by older versions (schema 4 to 15) | 1 | [03](03-file-format.md) |
| Stencil and template files | 1 read, 3 write | [11](11-stencils-templates-styles.md) |
| Multiple canvases; canvas size modes (fixed, flexible, infinite) | 1 | [04](04-document-model.md) |
| Layers: visible, prints, locked, ordering | 1 view, 2 edit | [04](04-document-model.md) |
| Shared layers; artboard layers and artboards | 4 | [04](04-document-model.md) |
| Document, canvas and object metadata; notes; key-value data | 1 read, 4 edit | [10](10-inspectors-and-sidebar.md) |
| Undo and redo | 0 | [02](02-architecture.md) |
| Autosave, versions, revert | 4 | |

### Drawing

| Feature | Tier | Detail in |
|---|---|---|
| The 47 built-in shapes, and custom Bezier shapes | 1 | [05](05-rendering.md) |
| Fill: none, solid, linear and radial gradients (two and three colours) | 1 | [05](05-rendering.md) |
| Fill: stipple, marker, squiggle, plastic | 4 | [05](05-rendering.md) |
| Stroke: width, colour, 25 dash patterns, cap, join, corner radius | 1 | [05](05-rendering.md) |
| Stroke: double, inner, outer | 2 | [05](05-rendering.md) |
| Stroke: freehand, plastic | 4 | [05](05-rendering.md) |
| Shadows (behind object, behind layer) | 1 | [05](05-rendering.md) |
| Images in shapes: stretch, tile, natural size, opacity | 1 view, 2 edit | [05](05-rendering.md) |
| Image masking | 4 | |
| Rotation and flipping | 1 | [05](05-rendering.md) |
| Groups | 1 view, 2 edit | [04](04-document-model.md) |
| Tables and subgraphs | 1 view, 4 edit | [04](04-document-model.md) |
| Adjustable shapes (arrow, double arrow, star, arc, wedge) | 1 view, 3 edit | [05](05-rendering.md) |
| Pen tool and point editing | 3 | [09](09-canvas-and-tools.md) |
| Combine shapes (union, intersect, subtract) and uncombine | 4 | [05](05-rendering.md) |
| Fill blend modes; blur, pixelate and magnify effects | 4 | [05](05-rendering.md) |

### Text

| Feature | Tier | Detail in |
|---|---|---|
| Rich text in shapes: fonts, sizes, colours, alignment, spacing | 1 view | [06](06-text.md) |
| Text fitting: overflow, clip, resize shape, fill shape; wrap; padding | 1 | [06](06-text.md) |
| Editing with a single style | 2 | [06](06-text.md) |
| Editing rich text; input methods | 2 | [06](06-text.md) |
| Data variables such as `<%Canvas%>` and `<%Length%>` | 3 | [06](06-text.md) |
| Text along a path; text offsets and rotation | 4 | [06](06-text.md) |
| Convert text to shapes | 4 | [06](06-text.md) |
| Find and replace, with regular expressions | 3 | |

### Lines and diagrams

| Feature | Tier | Detail in |
|---|---|---|
| Lines: straight, curved, orthogonal, Bezier; midpoints | 1 view, 2 edit | [07](07-lines-and-connections.md) |
| The 30 arrowheads, with scaling | 1 | [07](07-lines-and-connections.md) |
| Connections that follow shapes; magnets | 1 view, 2 edit | [07](07-lines-and-connections.md) |
| Line labels | 1 view, 2 edit | [07](07-lines-and-connections.md) |
| Line hops | 3 | [07](07-lines-and-connections.md) |
| Outline view derived from connections; outline editing | 3 | [10](10-inspectors-and-sidebar.md) |
| Automatic layout: hierarchical, force-directed, circular, radial | 3 | [12](12-automatic-layout.md) |
| Diagram styles | 3 | [11](11-stencils-templates-styles.md) |
| Stencil browser | 3 | [11](11-stencils-templates-styles.md) |
| Convert lines to shapes | 4 | |

### Interface

| Feature | Tier | Detail in |
|---|---|---|
| Window with toolbar, sidebar, canvas, inspectors | 1 | [08](08-gui-shell-xilem.md) |
| Pan, zoom, rulers, grid display | 1 | [09](09-canvas-and-tools.md) |
| Selection, move, resize, rotate; shape, line and text tools | 2 | [09](09-canvas-and-tools.md) |
| Grid snapping, ruler guides, smart guides | 2 | [09](09-canvas-and-tools.md) |
| Object inspectors | 2 | [10](10-inspectors-and-sidebar.md) |
| Canvas and document inspectors | 2–3 | [10](10-inspectors-and-sidebar.md) |
| Clipboard, including diagram data and images | 2 | [15](15-platforms.md) |
| Alignment, distribution, sizing, ordering commands | 2 | [10](10-inspectors-and-sidebar.md) |
| Style tray, style brush, rubber stamp, selection-by-style tab | 3 | [10](10-inspectors-and-sidebar.md) |
| Diagram tool, magnet tool | 3 | [09](09-canvas-and-tools.md) |
| Preferences; remappable keyboard shortcut sets | 3 | [08](08-gui-shell-xilem.md) |
| Printing and page setup | 3 | [15](15-platforms.md) |
| Actions on objects; presentation mode | 4 | |
| Multiple windows on one document; workspaces; toolbar customisation | 4 | [08](08-gui-shell-xilem.md) |
| Accessibility | 2 onward | [09](09-canvas-and-tools.md) |

### Import and export

| Feature | Tier | Detail in |
|---|---|---|
| Export PNG, PDF, SVG | 1 | [13](13-import-export.md) |
| Export JPEG, TIFF, GIF, BMP; export sizes; export areas | 2 | [13](13-import-export.md) |
| Import Graphviz DOT | 2 | [13](13-import-export.md) |
| Place and paste images | 2 | [13](13-import-export.md) |
| Import SVG as editable objects | 4 | [13](13-import-export.md) |
| Import and export outlines (OPML in place of OmniOutliner) | 4 | [13](13-import-export.md) |
| HTML image map | 4 | [13](13-import-export.md) |
| Import PDF as editable objects; Visio import and export; Photoshop export | — for now | [13](13-import-export.md) |

### The command-line tool

| Feature | Tier | Detail in |
|---|---|---|
| `info`, `describe`, `graph`, `raw` | 0 | [14](14-cli-for-claude.md) |
| `render` | 1 | [14](14-cli-for-claude.md) |
| `add`, `connect`, `set`, `apply`, `check`, `relations`, `sketch` | 2 | [14](14-cli-for-claude.md) |
| `build` from DOT, `layout` | 3 | [14](14-cli-for-claude.md) |
| `--live`, MCP server | 4 | [14](14-cli-for-claude.md) |

The CLI runs one tier ahead of the GUI on purpose: each capability is built and
tested headlessly first, then given an interface.

## Not planned

| Feature | Reason |
|---|---|
| AppleScript, LinkBack, Services, Dictation, Touch Bar | macOS technologies with no Linux equivalent |
| Omni Automation (JavaScript) | Replaced by the CLI and, later, MCP. A scripting API can be reconsidered once the command layer is stable. |
| OmniPresence sync, Stenciltown, licensing, in-app purchase | Omni's services |
| Imports of Xcode projects, frameworks, nib files and EOModel files | Developer tooling specific to macOS |
| OmniOutliner's own file format | Use OPML instead |

## Command inventory

The manual's ten menus contain about 250 distinct commands. They are listed,
grouped and named in section 7.2 of
[research/manual-3-export-menus.md](research/manual-3-export-menus.md), and
that list is the starting point for the `Command` type in
[02-architecture.md](02-architecture.md). Each command will carry its tier, so
menus can show unimplemented commands as disabled instead of hiding them.

## Where the manual is not enough

The manual names many option lists without giving them, and contradicts itself
in places. The research notes record 50-odd such gaps. They are resolved in
this order:

1. From the files: the schema research recovered the 47 shapes, 30 arrowheads, 25 dash patterns, fill and line types, and text options.
2. From the scripting dictionary and automation API: enumeration names and orders.
3. From the running application: default values, modifier-key behaviour, and anything visual. Each answer becomes a test.
