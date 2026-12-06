# Diagrand

Diagrand is a diagramming application written in Rust that reads and writes
OmniGraffle 7 documents. It runs on Linux (Wayland) and macOS, and it comes
with a command-line tool that does everything the window does to a document,
designed so that a person or an AI agent can read, build and check a diagram
without seeing it.

![The Diagrand window: a canvas holding shapes with equations, joined by straight, curved and square lines, a group of four squares and a photograph in a heart, with the selected shape's fill, stroke and shape settings in the inspector on the right](docs/screenshot.png)

*The Diagrand window, showing the example document the program makes.*

## Where it stands

Diagrand is young and changes every day. Read this before relying on it.

- **The command-line tool and the libraries under it are the solid part.** Every kind of OmniGraffle document is read, drawn and written back with nothing lost. They have no window system and no GPU under them. The workspace has about 850 tests.
- **The window is usable and unfinished.** Its author uses it on macOS and on one Linux desktop (COSMIC, on Wayland). Most of what it does is held by tests that need no screen; less of it has had long use by hand.
- **X11 is not supported.** On Linux, Diagrand is for Wayland.
- **There are no packages yet.** You build it from source.

## What it does

| | |
|---|---|
| **Reads and writes OmniGraffle documents** | `.graffle`, `.gstencil` and `.gtemplate`; zipped, package and flat; XML, binary and gzip-compressed property lists; schema versions 4 to 16. A document that is opened and saved comes back identical, including everything Diagrand does not yet understand, and an edit changes only what was edited. |
| **Draws them** | Every built-in shape and arrowhead, Bezier and custom shapes, gradients, dashes, double strokes, shadows, routed lines with labels, text of several styles, and bitmap and PDF images. Exports PNG, SVG and PDF. |
| **Edits them in a window** | A canvas with a grid, rulers and guides; smart guides that line up what is moved with its neighbors' edges, even gaps and sizes; tools for selecting, shapes, lines, text and magnets; an inspector for fill, stroke, shadow, shape, image, line, font, text position, geometry, alignment, connections, the canvas and the document; a sidebar of canvases, layers and objects, with search; undo; a window for each document. |
| **Equations** | A shape's text can be LaTeX, drawn as mathematics. |
| **Stencils** | Ready-made pieces to drag onto a canvas: shapes, flowchart, UML and network pieces come with it, and OmniGraffle's `.gstencil` files work as they are. A piece put down on a shape takes its place, and put down on a line goes into it. A stencil is edited as any document is, and what is selected can be kept as pieces of one. |
| **Brands** | A brand is a set of colors, fonts and named styles kept as a TOML file. The tools draw in the brand a document was made in, and brands are edited beside a live preview. |
| **Looks for mistakes** | `diagrand check`, and Check Diagram in the window, find text too long for its shape, overlaps, lines through shapes, loose ends and near misses, and offer the fix for each. |
| **Lays diagrams out** | Automatic layout by the lines between shapes, and `diagrand build` to make a laid-out document from a graph written in DOT. |
| **Keeps your work** | Atomic saves, and a copy of each unsaved document kept and offered back after a crash. |

Not done yet: printing (export a PDF and print that), submenus, the system
clipboard for anything but plain text, stipple and marker fills, hand-drawn
strokes, and vector images other than PDF. The shapes and arrowheads are
Diagrand's own drawings of what OmniGraffle names, so the more elaborate ones
(cloud, heart, puzzle piece) differ a little in their curves.

## Building

Diagrand is developed with the nightly Rust toolchain, installed with
[rustup](https://rustup.rs):

```
rustup toolchain install nightly
cargo +nightly build --release
```

The tool is then at `target/release/diagrand` and the window at
`target/release/diagrand-app`. The window is built on a pinned commit of
[Xilem](https://github.com/linebender/xilem), which Cargo fetches.

On Linux the build also needs these (the names are Debian's and Ubuntu's):

```
sudo apt-get install pkg-config libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev
```

On a Mac, `python3 packaging/macos/make_app.py` builds
`target/app/Diagrand.app`, with its icon, signed for that Mac.

## Using the window

```
target/release/diagrand-app [FILE]
```

With no file it offers a new empty document, a new example document, and
Open. The example document has a little of everything and is a good place to
start. Open a copy of anything you care about: Diagrand is early, and
although it is built to lose nothing, it has not earned your only copy.

## Using the tool

```
diagrand new FILE [--title NAME]         a new, empty document
diagrand build GRAPH.dot -o FILE         a new document from a graph written in DOT, laid out
diagrand info FILE                       one screen: format, canvases, counts, fonts, problems
diagrand describe FILE [--canvas NAME]   every canvas, layer and object
diagrand describe FILE 'shape:Diamond' 'line[stroke.width>1]'   only what selectors match
diagrand graph FILE [--canvas N] [--dot] the shapes that lines connect, and the lines
diagrand show FILE @save                 everything about an object: every property, its text, its magnets
diagrand at FILE 140,220                 what is at a point of the canvas
diagrand relations FILE @save            what is beside an object, how far, and what it is joined to
diagrand styles FILE                     which objects are drawn alike, and which stand out
diagrand sketch FILE [--cols 80]         the canvas drawn roughly, in characters
diagrand render FILE -o OUT.png|.svg|.pdf  a picture of a canvas
diagrand raw FILE [KEYPATH] [--json]     the property list underneath
diagrand check FILE [--strict]           what would look like a mistake, and the fix for each
diagrand diff BEFORE AFTER               what differs between two versions of a document

diagrand add FILE shape Diamond --text "Sure?" --below @save --name sure
diagrand add FILE text --text "Draft" --at 400,40      text with no box round it
diagrand add FILE line --from 40,300 --to 400,300      a line attached to nothing
diagrand connect FILE @save @sure --label yes   a line that stays attached
diagrand set FILE '#3' fill.color=#DAE8FC text="Done"   set properties
diagrand style FILE '#3' --words Save bold color=#C00000   style some of an object's words
diagrand image FILE '#3' --picture photo.jpg   fill shapes with a picture; --remove takes it away
diagrand move FILE '#3' @start --by 40,0   move objects; lines and labels follow
diagrand resize FILE '#3' --width 200      give shapes or groups a new size
diagrand flip --horizontally FILE '#3'     turn objects over; or --vertically
diagrand bend FILE '#9' --via 300,190      send a line by way of a point; --straight undoes it
diagrand end --head FILE '#9' --on @save   put an end of a line on an object, or --at a place
diagrand reverse FILE '#9'                 make lines run the other way
diagrand delete FILE '#7'                  delete objects
diagrand align FILE @start @save --center  line objects up with the first one named
diagrand distribute FILE '#1,#2,#3' --down space objects evenly, or --gap 30 apart
diagrand same-size --width FILE @a @b      make objects as wide, or as tall, as the largest
diagrand order FILE @frame --back          send objects to the back or the front
diagrand group FILE @a @b --name pair      make a group; ungroup takes one apart
diagrand duplicate FILE @save --by 200,0   copy objects
diagrand place FILE UML Class --at 40,40   a copy of a piece of a stencil
diagrand replace FILE @step --with Flowchart Decision   a piece in an object's place, its words and lines kept
diagrand insert FILE '#12' --with Flowchart Process     a piece into a line, which becomes two
diagrand swap FILE @first @second          two objects exchange places, each taking the other's lines
diagrand layer FILE add Notes              a layer; also delete, rename, show, hide, lock, unlock, activate, move
diagrand relayer FILE @note --to Notes     objects to another layer
diagrand canvas FILE add Appendix          a canvas; also delete, rename, size and grid
diagrand document FILE brand Dark          the document's brand; or data, what is said of the document
diagrand layout FILE [--direction right]   place shapes in ranks by the lines between them
diagrand apply FILE SCRIPT                 many of those at once: one change, one write

diagrand properties                        what set takes (59 properties); also: shapes, arrows
diagrand selectors                         how objects are named and selected
diagrand brands [NAME|FILE]                the brands that come with it, or what is in one
diagrand stencils [NAME|FILE]              the stencils there are, or the pieces of one; --search WORDS
```

`diagrand help COMMAND` says what each takes. Every command that changes a
document changes FILE in place; `-o OUT` writes elsewhere and `--dry-run` only
says what would change. Each says what it did, and what that did to what
`check` finds: a shape put over another, or text too long for its box, is
reported as it happens.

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
    #3 @save  shape RoundRect  (60,330) 160×60  fill linear #DAE8FC→#FFFFFF  stroke #000000 2 dash 1 corner 9  "Save record"
    ...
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
  ...
```

`render` draws a canvas and says what it wrote and what it left out:

```
$ diagrand render corpus/features/flow.graffle -o flow.png --scale 2
flow.graffle — canvas 1 "Flow" → flow.png  PNG 1600×1200 px (800×600 pt at 2×)
```

Text taken from a document is always printed inside quotes, with control
characters escaped. A document is treated as data from an unknown source:
nothing in one is ever executed, and its text cannot act on a terminal or
pass for instructions. `Plan/19-security.md` says more.

## For Claude Code and other agents

`skills/diagrand/SKILL.md` teaches Claude Code to use the tool: copy the
`skills/diagrand` folder into `~/.claude/skills/`. A test runs every command
in it, so it does not fall out of step with the tool.

## How it is organized

```
crates/
  diagrand-format   property lists, and the ways a document is packed on disk
  diagrand-model    the typed document, and reading and writing it without loss
  diagrand-text     text: reading and writing RTF, and setting it in lines
  diagrand-geom     shape outlines, line routes, arrowheads, magnets
  diagrand-math     equations: LaTeX set by RaTeX and turned into outlines
  diagrand-render   a canvas as a display list, and as SVG, PNG and PDF
  diagrand-engine   commands with undo, layout, brands, properties, check, diff
  diagrand-cli      the diagrand tool
  diagrand-masonry-extras  widgets Masonry lacks, kept fit to be given to it
  diagrand-ui-kit   those widgets as Xilem views, the theme, the macOS menu bar
  diagrand-app      the window, on Xilem
  diagrand-corpus   finds the test documents (tests only)
  diagrand-evals    tasks that measure how well an agent uses the tool
corpus/            test documents that belong to this repository
skills/            the skill that teaches the tool to Claude Code
Plan/              the plan, and what has been learned along the way
```

Everything except `diagrand-app`, `diagrand-ui-kit` and
`diagrand-masonry-extras` is headless. That lets the command-line tool run
anywhere and lets nearly all of the program be tested without a display.

## Testing

```
cargo test --workspace
cargo clippy --workspace --all-targets
```

The tests use two sets of documents. Those under `corpus/` are Diagrand's own
and are tested everywhere. Where OmniGraffle is installed, the documents
shipped inside it are also read in place: every one must pass through
Diagrand and come out unchanged. Those documents are never copied into this
repository.

OmniGraffle is also the reference for behavior. Documents written by Diagrand
have been opened and saved again in it, and the results are kept as tests;
the routes Diagrand works out for lines are held to the routes OmniGraffle
saved in its own documents. See `Plan/research/reverse-oracle.md`.

## How it is being built

Diagrand is written with [Claude Code](https://claude.com/claude-code); the
commits say so. `CLAUDE.md` and `Plan/notes/` are the working notes each
session starts from, and `Plan/README.md` is the way into the plan: the
scope, the architecture, the file format, the command-line tool, the window,
security and the roadmap. They are kept in step with the code and are candid
about what has not been tried.

Issues are welcome. The project is moving fast, so please open an issue
before sending a large change.

## Thanks

**To The Omni Group, for OmniGraffle.** OmniGraffle is one of the great
pieces of software, and Diagrand exists because it does. Everything Diagrand
knows of OmniGraffle it learned from the files OmniGraffle writes: we read
many of them closely, documents of our own made and saved in OmniGraffle to
see what it would write, and the stencils, templates and samples that come
with it, which the tests read where OmniGraffle is installed and which are
never copied here. We also read its manual, and watched what it does with a
document opened and saved again. We never inspected OmniGraffle itself: no
disassembly, no class dumps, no strings taken from its binaries.

**To [Linebender](https://linebender.org), for their amazing libraries.**
Diagrand's window and much of its drawing stand on them:

- [Xilem](https://github.com/linebender/xilem), the reactive UI framework
  the window is written in, and Masonry beneath it, the widgets Xilem
  builds on
- [Vello](https://github.com/linebender/vello), which draws the window on
  the GPU, and Vello CPU, which draws Diagrand's PNG pictures
- [Parley](https://github.com/linebender/parley), which lays out text, and
  Fontique, which finds the fonts for it
- [Kurbo](https://github.com/linebender/kurbo), the curves and shapes
  under every outline and route
- [Peniko](https://github.com/linebender/peniko) and
  [Color](https://github.com/linebender/color), for brushes and colors
- [resvg](https://github.com/linebender/resvg), which Masonry uses to
  draw SVG

## License and names

Diagrand is released under the MIT license; see `LICENSE`.

Equations are set by RaTeX (the `ratex-*` crates) with KaTeX's
fonts, which are built into the program under their own licenses. The
photograph of the Earth in the example document is NASA's, in the public
domain (`crates/diagrand-engine/assets/README.md`).

OmniGraffle is a trademark of The Omni Group. Diagrand is an independent
project and is not affiliated with or endorsed by The Omni Group. It reads
and writes OmniGraffle's file format; it contains none of OmniGraffle's code,
artwork, shapes or documents.
