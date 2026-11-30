# Diagrat

Diagrat is a diagramming application in Rust that reads and writes
OmniGraffle 7 documents. It is being built for Linux, also runs on macOS, and
comes with a command-line tool designed so that a person or an AI agent can
understand a diagram without seeing it.

It is early. The headless foundation exists: every kind of OmniGraffle
document can be read, inspected from the command line, and written back with
nothing lost. There is no window, no drawing and no editing from the command
line yet.

## What works today

| | |
|---|---|
| Reading `.graffle`, `.gstencil` and `.gtemplate` | Zipped, package and flat documents, with XML, binary or gzip-compressed plists |
| Writing | Zipped and flat documents, in the form they were read in. Packages are not written yet. |
| The document model | Canvases, layers, shapes, lines, groups, tables, fill, stroke, shadow, text, connections and labels, for schema versions 13 to 16 |
| Losing nothing | A document that is opened and saved comes back identical, including everything diagrat does not yet understand |
| The `diagrat` tool | `info`, `describe`, `graph` and `raw` |
| Undo and redo | The mechanism, with three commands so far |

Documents from OmniGraffle 5 and earlier (schema versions 4 and 6) are
recognised and declined; `diagrat raw` can still show what is in them.

## Building

Diagrat needs a recent Rust toolchain (edition 2024), installed with
[rustup](https://rustup.rs).

```
cargo build --release
```

The tool is then at `target/release/diagrat`.

## Using the tool

```
diagrat info FILE                       one screen: format, canvases, counts, fonts, problems
diagrat describe FILE [--canvas NAME]   every canvas, layer and object
diagrat graph FILE [--canvas N] [--dot] the shapes that lines connect, and the lines
diagrat raw FILE [KEYPATH] [--json]     the property list underneath
```

`describe` lists objects back to front, each with the `#ID` and `@name` used
to refer to it:

```
$ diagrat describe corpus/features/flow.graffle --canvas Flow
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
$ diagrat graph corpus/features/flow.graffle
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

Text taken from a document is always printed inside quotes, with control
characters escaped. A document is treated as data from an unknown source:
nothing in one is ever executed, and its text cannot act on a terminal or pass
for instructions.

## How it is organised

```
crates/
  diagrat-format   plists, and the ways a document is packed on disk
  diagrat-model    the typed document, and reading and writing it without loss
  diagrat-text     text: reading RTF
  diagrat-engine   the connection graph; commands, undo and redo
  diagrat-cli      the diagrat tool
  diagrat-corpus   finds the test documents (tests only)
corpus/            test documents that belong to this repository
Plan/              the plan, and what has been learned along the way
```

Everything except the eventual application is headless: no window system, no
GPU. That lets the command-line tool run anywhere and lets nearly all of the
program be tested without a display.

## Testing

```
cargo test --workspace
cargo clippy --workspace --all-targets
```

The tests use two sets of documents. Those under `corpus/` are diagrat's own
and are tested everywhere. Where OmniGraffle is installed, the documents
shipped inside it are also read in place: every one must pass through diagrat
and come out unchanged. Those documents are never copied into this repository.

OmniGraffle is also the reference for behaviour. Documents written by diagrat
have been opened and re-saved in it, and the results are kept as tests; see
`Plan/research/reverse-oracle.md`.

## The plan

`Plan/README.md` is the way in. It covers the scope, the architecture, the
file format, the command-line tool, the Xilem application still to be built,
security, and the roadmap.

## Licence and names

Diagrat is released under the MIT licence; see `LICENSE`.

OmniGraffle is a trademark of The Omni Group. Diagrat is an independent
project and is not affiliated with or endorsed by The Omni Group. It reads and
writes OmniGraffle's file format; it contains none of OmniGraffle's code,
artwork, shapes or documents.
