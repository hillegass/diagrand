# Diagrand

Diagrand is a diagramming application in Rust that reads and writes
OmniGraffle 7 documents. It is being built for Linux, also runs on macOS, and
comes with a command-line tool designed so that a person or an AI agent can
understand a diagram without seeing it.

It is early. The headless part exists: every kind of OmniGraffle document
can be read, inspected and drawn from the command line, and written back with
nothing lost. Diagrams are built and changed from the command line. In the
window, editing has just begun: shapes can be selected, dragged, resized,
deleted and saved, with undo.

## What works today

| | |
|---|---|
| Reading `.graffle`, `.gstencil` and `.gtemplate` | Zipped, package and flat documents, with XML, binary or gzip-compressed plists |
| Writing | Zipped and flat documents, in the form they were read in. Packages are not written yet. |
| The document model | Canvases, layers, shapes, lines, groups, tables, fill, stroke, shadow, text, connections and labels, for schema versions 4 to 16 |
| Drawing | Every built-in shape and arrowhead, Bezier and custom shapes, gradients, dashes, shadows, routed lines, labels, styled text and bitmap and PDF images, as PNG, SVG or PDF |
| Losing nothing | A document that is opened and saved comes back identical, including everything Diagrand does not yet understand |
| The `diagrand` tool | `info`, `describe`, `graph`, `raw` and `render` |
| The window | `diagrand-app [FILE]` shows a canvas with its grid and rulers, beside a list of its canvases and layers, each document in its own window; drag or scroll to move it, hold Control or Command and scroll to magnify. Menus and keyboard shortcuts open another document, export the canvas as PNG, SVG or PDF, change the magnification and switch canvases. On a Mac the menus are in the system's menu bar; elsewhere they are in the window. |
| Changing documents | `diagrand add`, `connect`, `delete`, `move`, `resize` and `set`: new shapes placed beside others, lines that stay attached, positions, sizes, fills, strokes, arrowheads, text and more. Attached lines and their labels follow, and the document is written back with everything else as it was. Every change can be undone exactly. |

Not drawn yet: the fancier fills and strokes (stipple and marker fills,
hand-drawn strokes), and vector images other than PDF. `render` lists
whatever it could not draw as the document asks. The shapes and arrowheads
are Diagrand's own drawings of what OmniGraffle names, so the drawn ones
(cloud, heart, puzzle piece) differ a little in their curves.

## Building

Diagrand needs a recent Rust toolchain (edition 2024), installed with
[rustup](https://rustup.rs).

```
cargo build --release
```

The tool is then at `target/release/diagrand`, and the window at
`target/release/diagrand-app`. The window is built on a pinned commit of
[Xilem](https://github.com/linebender/xilem), which Cargo fetches.

On Linux the build also needs `pkg-config` and the fontconfig development
package (`libfontconfig1-dev` on Debian and Ubuntu). CI builds and tests on Linux
and macOS at every push; the window has not yet been used by a person on
Linux.

## Using the tool

```
diagrand new FILE [--title NAME]         a new, empty document
diagrand info FILE                       one screen: format, canvases, counts, fonts, problems
diagrand describe FILE [--canvas NAME]   every canvas, layer and object
diagrand describe FILE 'shape:Diamond' 'line[stroke.width>1]'   only what selectors match
diagrand selectors                         how objects are named and selected
diagrand palettes [NAME|FILE.gpl]          the palettes that come with it, or the colours of one
diagrand graph FILE [--canvas N] [--dot] the shapes that lines connect, and the lines
diagrand raw FILE [KEYPATH] [--json]     the property list underneath
diagrand render FILE -o OUT.png|.svg|.pdf  a picture of a canvas
diagrand move FILE '#3' @start --by 40,0   move objects; lines and labels follow
diagrand resize FILE '#3' --width 200      give shapes or groups a new size
diagrand set FILE '#3' fill.color=#DAE8FC text="Done"   set properties
diagrand add FILE shape Diamond --text "Sure?" --below @save --name sure
diagrand connect FILE @save @sure --label yes   a line that stays attached
diagrand bend FILE '#9' --via 300,190      send a line by way of a point; --straight undoes it
diagrand delete FILE '#7'                  delete objects
diagrand align FILE @start @save --center  line objects up with the first one named
diagrand distribute FILE '#1,#2,#3' --down space objects evenly, or --gap 30 apart
diagrand order FILE @frame --back          send objects to the back or the front
diagrand group FILE @a @b --name pair      make a group; ungroup takes one apart
diagrand duplicate FILE @save --by 200,0   copy objects
diagrand layer FILE add Notes              a layer; also delete, rename, show, hide, lock, unlock, activate, move
diagrand relayer FILE @note --to Notes     objects to another layer
diagrand canvas FILE add Appendix          a canvas; also delete and rename
diagrand add FILE text --text "Draft" --at 400,40      text with no box round it
diagrand add FILE line --from 40,300 --to 400,300      a line attached to nothing
diagrand layout FILE [--direction right]   place shapes in ranks by the lines between them
diagrand build GRAPH.dot -o FILE           a new document from a graph written in DOT, laid out
diagrand apply FILE SCRIPT                 many of those at once: one change, one write
diagrand show FILE @save                   everything about an object: every property, its text, its magnets
diagrand styles FILE                       which objects are drawn alike, and which stand out
diagrand diff BEFORE AFTER                 what differs between two versions of a document
diagrand check FILE [--strict]             what would look like a mistake, and the fix for each
diagrand relations FILE @save              what is beside an object, how far, and what it is joined to
diagrand sketch FILE [--cols 80]           the canvas drawn roughly, in characters
diagrand at FILE 140,220                   what is at a point of the canvas
diagrand properties                        what set takes; also: shapes, arrows
```

Every command from `move` to `apply` changes FILE in place; `-o OUT` writes elsewhere and `--dry-run`
only says what would change. Each says what it did, and what that did to what `check` finds:
a shape put over another, or text too long for its box, is reported as it happens.

`skills/diagrand/SKILL.md` teaches Claude Code to use the tool: copy the
`skills/diagrand` folder into `~/.claude/skills/`.

`describe` lists objects back to front, each with the `#ID` and `@name` used
to refer to it:

```
$ diagrand describe corpus/features/flow.graffle --canvas Flow
flow.graffle — OmniGraffle document v16, flat, XML plist — 2 canvases, 3 layers, 17 objects
units: pt · origin top-left · y grows downward · listed back to front (a later line is drawn on top)

canvas 1 "Flow"  800×600 fixed  background #FFFFFF  grid 10 snap
  layer 2 "Flow"  visible · unlocked · prints
    #1 @start  shape Circle  (100,40) 80×80  fill #D5E8D4  stroke #000000 1  "Start"
    #2 @check  shape Diamond  (80,180) 120×80  fill #FFF2CC  stroke #000000 1  "Valid?"
    ...
    #7  line orthogonal  #2 → #4 magnet 4  stroke #990000 1  arrow none→FilledArrow
    #10  label on #7  (228,212) 18×14  "no"
```

`graph` reads the same canvas as a graph. OmniGraffle stores none; a diagram
is one because its lines are attached to its shapes.

```
$ diagrand graph corpus/features/flow.graffle
flow.graffle — canvas 1 "Flow" — 5 nodes · 3 edges · 1 component · acyclic
a line runs from its tail (the source) to its head (the destination)

nodes
  #1 @start  "Start"
  #2 @check  "Valid?"
  #3 @save  "Save record"
  #4  "Show error"
  #11 @note  "Reviewed\nin November"

edges
  #7  #2 "Valid?" → #4 "Show error"  label "no"
  #6  #2 "Valid?" → #3 "Save record"  label "yes"
  #5  #1 "Start" → #2 "Valid?"

roots: #1
leaves: #3 #4
unconnected: #11
```

`render` draws a canvas and says what it wrote and what it left out:

```
$ diagrand render corpus/features/flow.graffle -o flow.png --scale 2
flow.graffle — canvas 1 "Flow" → flow.png  PNG 1600×1200 px (800×600 pt at 2×)
```

Text taken from a document is always printed inside quotes, with control
characters escaped. A document is treated as data from an unknown source:
nothing in one is ever executed, and its text cannot act on a terminal or pass
for instructions.

## How it is organised

```
crates/
  diagrand-format   plists, and the ways a document is packed on disk
  diagrand-model    the typed document, and reading and writing it without loss
  diagrand-text     text: reading RTF, and setting it in lines
  diagrand-geom     shape outlines, line routes, arrowheads
  diagrand-render   a canvas as a display list, and as SVG, PNG and PDF
  diagrand-engine   the connection graph; commands, undo and redo
  diagrand-cli      the diagrand tool
  diagrand-masonry-extras  widgets Masonry lacks, kept fit to be given to it: a menu bar, shortcuts
  diagrand-ui-kit   those widgets as Xilem views, and the system menu bar on macOS
  diagrand-app      the window, on Xilem
  diagrand-corpus   finds the test documents (tests only)
corpus/            test documents that belong to this repository
Plan/              the plan, and what has been learned along the way
```

Everything except `diagrand-app`, `diagrand-ui-kit` and `diagrand-masonry-extras` is headless: no window
system, no GPU. That lets the command-line tool run anywhere and lets nearly all of the
program be tested without a display.

## Testing

```
cargo test --workspace
cargo clippy --workspace --all-targets
```

The tests use two sets of documents. Those under `corpus/` are Diagrand's own
and are tested everywhere. Where OmniGraffle is installed, the documents
shipped inside it are also read in place: every one must pass through Diagrand
and come out unchanged. Those documents are never copied into this repository.

OmniGraffle is also the reference for behaviour. Documents written by Diagrand
have been opened and re-saved in it, and the results are kept as tests; the
routes Diagrand works out for lines are held to the routes OmniGraffle saved in
its own documents. See `Plan/research/reverse-oracle.md`.

## The plan

`Plan/README.md` is the way in. It covers the scope, the architecture, the
file format, the command-line tool, the Xilem application as it grows,
security, and the roadmap.

## Licence and names

Diagrand is released under the MIT licence; see `LICENSE`.

OmniGraffle is a trademark of The Omni Group. Diagrand is an independent
project and is not affiliated with or endorsed by The Omni Group. It reads and
writes OmniGraffle's file format; it contains none of OmniGraffle's code,
artwork, shapes or documents.
