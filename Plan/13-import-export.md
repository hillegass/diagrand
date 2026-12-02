# 13 — Import and export

Export shares the renderer ([05-rendering.md](05-rendering.md)). Import
produces ordinary model objects through ordinary commands. Both are headless,
live in `diagrand-io` and `diagrand-render`, and are reachable from the CLI
before the GUI has a panel for them.

## Export

### One parameter object

Every export, from the panel, the menu's "Copy As" or the command line, is
described by one value:

```rust
pub struct ExportJob {
    pub format: ExportFormat,
    pub area: ExportArea,          // EntireDocument | Canvas | AllObjects | Selection | Artboards
    pub sizes: Vec<ExportSize>,    // scale 1%–500% and a filename suffix, such as "@2x"
    pub resolution: Resolution,    // dots per inch or per centimetre; default 72
    pub transparent_background: bool,
    pub include_non_printing_layers: bool,
    pub format_options: FormatOptions,   // JPEG quality, PDF and SVG text handling, …
}
```

The areas differ only in the rectangle and the set of objects they hand to the
renderer:

| Area | Rectangle | Objects |
|---|---|---|
| Entire document | Each canvas in turn | All; one file per canvas |
| Current canvas | The canvas | All |
| All objects | Their bounding box, even beyond the canvas | All |
| Selection | Its bounding box | Selected only |
| Artboards | Each artboard | Those on layers above it; one file per artboard, named after it |

Naming follows OmniGraffle: one size gives one file; several sizes or several
canvases give a folder of files named from the canvas or artboard plus the
suffix.

### Formats

| Format | Back end | Tier | Notes |
|---|---|---|---|
| PNG | `vello_cpu` | 1 | Transparency; resolution |
| PDF | `krilla` | 1 | Vector; real text with subset fonts; one page per canvas for a whole document |
| SVG | Our writer | 1 | Vector; text as text, or as outlines by option |
| JPEG, TIFF, GIF, BMP | `vello_cpu`, then the `image` crate | 2 | JPEG quality; no transparency for JPEG and BMP |
| OmniGraffle document, stencil, template | The format writer | 2 | Choice of zipped, package or flat; option to embed linked images |
| Graphviz DOT | Graph view | 2 | Not in OmniGraffle; cheap, and useful to Claude |
| Outline (OPML, indented text) | Outline tree | 4 | In place of OmniOutliner's format |
| HTML image map | PNG plus an HTML file | 4 | Objects with URL actions become links |
| EPS | PDF route or not at all | — | Low value today |
| Photoshop, Visio | — | — | Not planned |

### Clipboard and "Copy As"

Copy puts several representations on the clipboard at once: diagram data, SVG,
PNG and plain text ([15-platforms.md](15-platforms.md)). "Copy As" puts just
one. All are produced by the same export code with the selection as the area.

### Printing

Printing is PDF export with pagination: the canvas is divided into pages from
the paper size, margins and orientation, or scaled to one page. The PDF goes
to the system's print dialog. Page breaks shown on the canvas, the page-number
variables and "pages per canvas" in the sidebar all use the same pagination
function.

### From the command line

```
diagrand render flow.graffle -o flow.png --scale 2
diagrand export flow.graffle --format pdf --area document -o flow.pdf
diagrand export icons.graffle --format png --area artboards --sizes 1x,2x,3x -o out/
```

## Import

### Images

| Action | Result |
|---|---|
| Drop or place a PNG, JPEG, GIF, BMP, TIFF or SVG | A new shape with an image fill, on the active layer |
| Drop onto a shape | That shape's image fill |
| Paste an image | As drop |

Images are embedded by default. A linked image stores a path; OmniGraffle
supports both, and a missing link is reported on open. PDF and SVG images are
rasterised for display at the needed resolution and kept as vectors in the
file.

### Graphviz DOT (tier 2)

**Import is built** (2 December 2026): `crates/diagrand-engine/src/dot.rs`
reads the language whole (nodes, edges, defaults that hold from where they
are said and only inside their subgraph, subgraphs as the ends of edges,
strings quoted and joined, labels written as HTML taken as their text,
comments, ports passed over), with caps on how much is read and errors that
name the line. `diagrand build` ([12-automatic-layout.md](12-automatic-layout.md))
makes the document. Understood of a node or an edge: `label` (with `\n`,
`\l`, `\r` and `\N`), `shape` (25 of Graphviz's names, to the nearest
outline of ours; an ellipse where none is said, as in Graphviz), `color`,
`fillcolor`, `fontcolor`, `fontsize`, `penwidth`, `width` and `height`
(inches there, points here, and only where both are given), `style`
(`filled`, `rounded`, `dashed`, `dotted`, `bold`, `invis`), `arrowhead`,
`arrowtail` and `dir`; of the graph, `rankdir`, `ranksep`, `nodesep` and
`label`, which titles the canvas. Colours are `#RRGGBB` or one of some sixty
of Graphviz's names. **Whatever else the graph says is listed as not used**,
with how often, and a line from a node to itself is left out and said to be.
Not built: `rank`, clusters as groups, `URL`, records, `fontname`, export to
DOT, and comparing with what OmniGraffle makes of the same file.

OmniGraffle imports a subset of DOT, and so does Diagrand. It matters doubly
here because DOT is the first input format of `diagrand build`, the quickest way
for Claude to create a diagram ([14-cli-for-claude.md](14-cli-for-claude.md)).

| DOT | Becomes |
|---|---|
| Node | Shape |
| Edge | Line, connected tail to head |
| Graph | Canvas |
| `label`, `headlabel`, `taillabel` | Shape text; line labels |
| `shape` | The nearest built-in shape |
| `color`, `fillcolor`, `fontcolor`, `fontname`, `fontsize`, `style` | Stroke, fill and text style |
| `arrowhead`, `arrowtail`, `dir` | Arrowheads; the four inverted kinds map to the nearest match |
| `width`, `fixedsize`, `orientation` | Size and rotation |
| `rank`, `rankdir` | Rank constraint; hierarchical direction |
| `URL` | A URL action |

The manual lists these 22 attributes without saying which shape and style
values are honoured. Diagrand defines its own mapping table from Graphviz's
shape names to built-in shapes and documents it. After the structure is
created, automatic layout places it ([12-automatic-layout.md](12-automatic-layout.md))
and a diagram style may be applied
([11-stencils-templates-styles.md](11-stencils-templates-styles.md)).

Beyond OmniGraffle's subset, `height`, `penwidth` and clusters (as groups) are
natural additions.

### Mermaid (tier 3, for `build` only)

A flowchart subset of Mermaid, as a second input for `diagrand build`. It maps
to the same intermediate graph as DOT: nodes with a shape and label, edges with
a label and arrow.

### Outlines (tier 4)

OPML or indented text becomes a diagram: each item a shape, each parent-child
pair a line, styled by a chosen diagram style and laid out. A diagram style
with grouped shapes shows several columns per item.

### SVG as editable objects (tier 4)

SVG is parsed with `usvg`, which resolves styles and transforms, and each
element becomes a Bezier shape, a text shape or an image, grouped as the SVG
groups them. Gradients and strokes map to our fills and strokes; unsupported
effects are rasterised.

### Not planned at first

| Format | Reason |
|---|---|
| PDF as editable objects | Needs a PDF content-stream interpreter; large for the value |
| Visio (`.vsdx` and others) | A large format of its own. Worth revisiting later, since reading Visio files on Linux is useful in itself. |
| Photoshop, OmniOutliner native, Xcode projects, frameworks, folders | Low value or macOS-specific |

## Structure

```
diagrand-io
├── dot/        parser, graph → model, model → DOT
├── mermaid/    flowchart subset → the same graph
├── outline/    OPML and indented text, both directions
├── svg/        usvg tree → model
├── image/      decode, probe, thumbnails
└── graph.rs    the shared intermediate graph: nodes, edges, labels, style hints
```

Every importer returns model objects plus a list of warnings ("shape `record`
is not supported; used Rectangle"). The warnings are shown by the GUI and
printed by the CLI. Nothing is dropped silently.

## Tests

- Export: each format for each corpus file, compared with the oracle's export of the same file ([16-testing-and-oracle.md](16-testing-and-oracle.md)).
- SVG and PDF output is also re-read and rasterised (`resvg`, a PDF renderer) and compared with our PNG, which catches differences between back ends.
- DOT: Graphviz's own example graphs must import without error; a set of small graphs is compared with OmniGraffle's import of the same files.
- Round trip: model → DOT → model preserves nodes, edges and labels.
