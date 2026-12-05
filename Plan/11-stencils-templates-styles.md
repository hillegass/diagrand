# 11 — Stencils, templates and diagram styles

All three are ordinary documents used in a particular way. They share the file
schema, so reading them needs no new format work
([03-file-format.md](03-file-format.md)).

**What is built** (5 December 2026; tried by the owner that evening, changed, and merged into `master`): the library (`diagrand_engine::stencil`: the stencils that come with the program and a person's own from a folder, read whole each time, with no index, cache, watcher or thumbnails kept on disk); four stencils drawn for the project (Shapes, Flowchart, UML, Network), made by the engine's commands and so kept in no file; placing a piece, which is a paste, by dragging it from the panel to the canvas or by pressing it and then the canvas (a piece in hand is a tool, `Mode::Place`); the command line's `stencils` and `place`; and the stencil browser as the fifth panel at the right of the window, in two parts with a bar between that slides (the owner's design, having tried it): the outline of categories, stencils and their canvases above, and the pieces of the canvas selected below, with search over every word in the pieces, and on the bar a gear whose menu has Edit, Edit Duplicate, Delete, Create Empty Stencil, and Load Stencil…, which copies a stencil's file into a person's own; Edit ▸ Add Selection to Stencil…, which keeps what is selected as pieces of a stencil of a person's own, new or there already; a piece's pictures brought along with it (`Plan/notes/window.md`, "The stencil library", says what it has and has not). **Not built**: Recents, the list and canvas views, a piece's custom shapes brought along, scaling to the canvas's scale, key-value data as columns, File ▸ New Stencil, dragging objects into a stencil, entity-relationship and wireframe pieces, and everything under Templates and Diagram styles below.

| Kind | Extension | What it is | How it is used |
|---|---|---|---|
| Stencil | `.gstencil` | A document whose top-level objects are reusable pieces | Dragged from the stencil browser onto a canvas |
| Template | `.gtemplate` | A document with settings and possibly content | The starting point for a new document |
| Diagram style | `.gtemplate` | A template containing a few styled, connected shapes | Applied to an existing diagram to restyle it by level |

## The library

`Library` is application state: an index of the stencils and templates
available on this machine.

- It scans a folder tree under the XDG data directory, such as `~/.local/share/diagrand/Stencils/` and `…/Templates/`, plus read-only system directories for content installed with the application. *As built: `~/.local/share/diagrand/stencils` on Linux (or under `XDG_DATA_HOME`), `~/Library/Application Support/Diagrand/stencils` on a Mac, one level of folders; what comes with the program is made in code and is in no directory.*
- Each subfolder is a category. Files loose at the top level appear under "Miscellaneous", as in OmniGraffle.
- Users organise the library with their file manager. A file watcher keeps the index current.
- The index holds names, searchable text and thumbnails, cached on disk and keyed by file modification time. Stencil files are opened in full only when used.

Users who have OmniGraffle stencils can copy them into the folder; they work
unchanged.

## Stencils

### Rules, from OmniGraffle

- Every top-level object or group on a canvas of a stencil file is one stencil. A drawing made of several objects must be grouped to be one stencil. *Not what is on a layer that does not print: OmniGraffle's own stencils keep their headings there (found and built 5 December 2026).*
- Each canvas of the file is a section in the browser, titled with the canvas name.
- A stencil's name is the object's name; its description is the object's note; its key-value data is shown as extra columns.
- Stencils are listed in the object order of the file. *As built: from the back to the front, which is the order they were drawn in; whether that is OmniGraffle's order is among the questions saved up for it (`Plan/17-roadmap.md`).*
- Placing a stencil copies it. The copy has no link back to the stencil.

### The stencil browser (tier 3)

| Part | Behaviour |
|---|---|
| Location | A tab in the right sidebar. Later: popover and floating window. |
| Stencil list | Categories and stencil files |
| Stencil view | Grid, list (with name, size, note and data columns) or canvas view |
| Search | Across the library, on names, notes and data |
| Filter | Within the selected stencil files |
| Drag to canvas | Starts a drag session carrying the objects; the canvas shows a live preview and snaps as for any move |
| Recents | The stencils placed most recently, kept as a stencil file of their own |
| Actions | Edit stencil, edit a copy, show in file manager, open in a new window |

Placing a stencil is a `PlaceGraphics` command: copy the objects, give them new
IDs, remap connections among them, bring along any images and custom shapes
they use, and scale them if the canvas scale requires it. The same command
implements paste and duplicate.

### From the command line

```
diagrand stencils
diagrand stencils Network
diagrand stencils --search "router"
diagrand place net.graffle Network Server --at 200,120 --name core
diagrand stencils UML --copy-to mine.gstencil
```

These are the forms as built (5 December 2026). They were first planned as
`stencil list`, `stencil search` and `stencil place`; they were made to fit
the commands there already were, a plural noun for what the tool knows and an
editing command with its file first, which so works in a script.

This lets Claude build diagrams from the same vocabulary of pieces a person
would use ([14-cli-for-claude.md](14-cli-for-claude.md)).

### Creating and editing stencils (tier 3)

- A stencil file opens in a normal document window; saving it updates the browser.
- New stencil: File ▸ New Stencil, saved into the library folder.
- Dragging objects from a canvas into a stencil file in the browser adds them to that file.

### Content

OmniGraffle's bundled stencils are its publisher's work and are not
redistributed with Diagrand
([18-risks-and-open-questions.md](18-risks-and-open-questions.md)). Diagrand
ships its own starter set, drawn for the project: basic shapes, connections,
flowchart, UML, entity-relationship, network and wireframe pieces. Because a
stencil is only a document, the set is made with Diagrand itself.

## Templates

- File ▸ New shows the template chooser: categories on the left, thumbnails on the right.
- A new document is a copy of the template with fresh creation metadata.
- One template is the default, used for "new document" without the chooser.
- A template carries everything a document does: canvas size and units, grid, layers, content, and print settings.
- Diagrand ships a small set drawn for the project: blank, the three canvas modes, and one per automatic layout type.
- Editing a template opens it as a document. "Save as template" writes the current document into the library.

## Diagram styles

A diagram style restyles a whole diagram to match a template, level by level.

### What the template contains

A handful of sample shapes joined by lines: a root, a child, a grandchild. Each
level's shape and its incoming line are the exemplars for that depth. The
template's canvas also carries the automatic layout settings.

### Applying one (tier 3)

1. Build the outline tree of the target canvas ([07-lines-and-connections.md](07-lines-and-connections.md)).
2. Build the outline tree of the style template and read off one shape style and one line style per level.
3. For every shape in the target, apply the style of its depth. Deeper levels reuse the deepest level the template defines.
4. Apply line styles the same way, by the depth of each line's child.
5. Apply the template's text styles, and its layout settings if auto layout is on.

Per canvas there are three controls, matching OmniGraffle:

| Control | Effect |
|---|---|
| Choose | Pick the style and apply it |
| Enforce style | New objects take the style of their level automatically |
| Restyle now | Re-apply, discarding manual changes; optionally only to the selection |

Whether the canvas background is part of a style is unclear in the manual and
is settled with the oracle.

"Apply style" is one command, so it is one undo step and is available as
`diagrand style apply`. Importing an outline or a DOT file uses it too: the
structure is created, then styled and laid out
([13-import-export.md](13-import-export.md)).

## Tool defaults and favourite styles

Not files, but related: each drawing tool has a default style, held as
application state and shown in the style well beside the tool palette.
OmniGraffle also keeps favourite styles there. Both are stored in the
application's configuration directory as small documents in the same schema, so
no second format is needed.
