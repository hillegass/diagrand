# 03 — The file format

The full schema reference, with every key, its observed values and frequency,
is [research/file-format.md](research/file-format.md). It was derived from 60
distinct documents written by OmniGraffle between 2004 and 2026. This file
states what the plan does with it.

## Where the code stands

`crates/diagrand-format` reads every container form below and writes all but
the package. `crates/diagrand-model` is the typed model above the plist, for
schema versions 13 to 16. All 80 documents shipped inside OmniGraffle, 12,216
graphics, pass through both and come out unchanged.

## Containers

One reader handles every form found in the samples:

```
path is a directory?  ── yes ──▶  read data.plist inside it (package)
        │ no
first bytes "PK"?     ── yes ──▶  read the data.plist entry (zip)
        │ no
        ▼
plist bytes ──▶ starts 1f 8b?  ── yes ──▶ gunzip
            ──▶ starts "bplist00" or "<?xml" ──▶ parse
```

| Form | Read | Write | Notes |
|---|---|---|---|
| Zip: `data.plist`, `preview.jpeg`, `imageN.ext` | Done | Done | OmniGraffle's default since 7.16. Diagrand's default too. |
| Flat plist, XML or binary | Done | Done | |
| Flat plist, gzip-compressed | Done | Done | |
| Package directory | Done | Done | All the bundled stencils and templates use it. Symbolic links inside one are not followed. Written (2 December 2026) as a whole new directory beside the old, then moved into its place; every file it held is written back, understood or not, an image once under its one name however many shapes show it; a resource's name that is empty, absolute, or has a part empty, `.` or `..`, is refused before anything is written ([19-security.md](19-security.md)). Not yet seen: whether OmniGraffle opens a package Diagrand wrote. |
| bzip2-compressed plist | Later | No | Offered by OmniGraffle's own tools; never seen in a sample. |

The form a document was read in (container, plist encoding, gzip) is kept with
it, and it is saved in that form. Saving writes a temporary file beside the
destination and renames it into place.

Rules for writing:

- Save in the form the document was opened in, unless the user chooses another.
- `data.plist` inside a zip is a binary plist, as the current OmniGraffle writes.
- Always write `preview.jpeg`. It is rendered by our own renderer. (Until there is a renderer, the preview that was read is written back.)
- A flat document has nowhere to put a file, so OmniGraffle keeps its preview inside the plist, under the root key `!Preview` (`type` and `data`). Diagrand carries that key through; once it edits documents it must replace or remove it, as for `preview.jpeg`.
- Images are entries named `imageN.ext`, where `N` is the `ImageID` that graphics refer to.

## The schema in one page

```
root
├── GraphDocumentVersion (16), ApplicationVersion, dates, creator
├── ColorProfiles[]          ICC profiles, keyed by SHA-1
├── ImageList[], ImageCounter
├── PrintInfo, WindowInfo, view toggles, export-panel state
└── Sheets[]                 canvases
    ├── SheetTitle, UniqueID, CanvasSize, CanvasSizingMode, DisplayScale, …
    ├── Layers[]             Name, View, Print, Lock, Artboards
    ├── GridInfo, LayoutInfo, guides
    ├── BackgroundGraphic
    ├── ExportShapes[]       outlines of custom shapes used on this canvas
    └── GraphicsList[]       every graphic, front to back
        ├── ShapedGraphic    shapes, text boxes, images, line labels, table cells
        ├── LineGraphic      lines and connectors
        ├── Group            children in Graphics[]
        └── TableGroup       cells in Graphics[], structure in GridH
```

Facts that shape the model:

| Fact | Consequence |
|---|---|
| Only six `Class` values exist. Text boxes, images, labels and table cells are all `ShapedGraphic`. | The model has few graphic kinds; roles are properties. |
| IDs are unique per canvas, not per document. | An object reference is a canvas plus an ID. |
| `GraphicsList` is front to back, and sorted by layer. `Layer` is an index, written only when there are two or more layers. | Convert to per-layer back-to-front lists on read; convert back on write. |
| Groups have no `Bounds`; their frame is the union of their children. | Group bounds are always computed. |
| Style is sparse: a key is written only when it differs from the default, and `Draws` only ever appears as `"NO"`. | Fill, stroke and shadow all draw by default. The defaults table must be exactly right. |
| A line's label is a separate shape with a `Line` reference. A line's parent and child are whatever its `Tail` and `Head` connect to. | The outline and the label list are derived, not stored. |
| Lines carry `LogicalPath`, the routed path as drawn. | It is a cache. We ignore it on read and regenerate it on write. |
| Text is Cocoa RTF inside a plist string. | An RTF reader and writer are required ([06-text.md](06-text.md)). |

## Awkward encodings

| Value | Encoding | Handling |
|---|---|---|
| Points, sizes, rectangles | Strings: `{x, y}` and `{{x, y}, {w, h}}`, up to 17 significant digits | A small parser and a printer that reproduces OmniGraffle's number formatting. |
| Booleans | `"YES"`/`"NO"` strings for some keys, real booleans for others, fixed per key | A per-key table. Accept either form on read; write the form OmniGraffle uses. |
| Numbers | Integer, real or numeric string, varying by writer | Accept all three everywhere. |
| Colors | A dictionary: RGB, grey or CMYK; components as reals or strings; a named space, an ICC profile hash, or an archived `NSColor` with an RGB fallback | One `Color` type that keeps the original space and components. Write the plain `space` form, which every reader accepts. |
| Dates | Strings, `yyyy-MM-dd HH:mm:ss Z` | Parse and print that format. |
| Archived Cocoa objects | In `PrintInfo`, old `RTFD` text, color `archive` | Never needed to render, and never unarchived ([19-security.md](19-security.md)). Carried through untouched; see below. |

## Round-tripping without loss

The rule: **a file that passes through Diagrand loses nothing, including things
Diagrand does not understand.**

Each struct that maps a plist dictionary keeps the dictionary it was read
from, less the parts that became child structs. This is stronger than keeping
only the keys the struct does not understand, and it is how the code works
(`crates/diagrand-model/src/raw.rs`).

```rust
pub struct Fill {
    pub draws: bool,
    pub kind: FillKind,
    pub color: Option<Color>,
    // …
    source: Source,   // the dictionary as read
}
```

- **Read**: every key is optional. A missing or malformed one leaves its field at the default, and is kept as it was.
- **Write**: compute the *canonical form* of the fields as they are now, and of the fields as they were read. Where the two agree, the original entry is written back, whatever its spelling. Where they differ, the new canonical entry replaces it.
- **Consequence**: a document that is opened and saved is unchanged, down to a number written as a string or a default stated explicitly. An edit changes the keys it means to change and no others. This holds by construction, not by a table of defaults being exactly right.
- **New objects** have no original and are written in canonical form.
- **Derived data** (`LogicalPath`, label `Bounds`, `preview.jpeg`) is to be regenerated, because a stale cache is worse than none. Until lines can be routed, a line that has changed is written without its `LogicalPath`, and one that has not keeps it.
- **Redundant data** is dropped when its source changes. If a text is edited, its old `RTFD` archive is removed; if a color is edited, its archived `NSColor`. Otherwise they are kept.
- **Saved interface state** (`WindowInfo`, export-panel keys, alignment-inspector state) is not modelled, and so is carried through untouched.

One rule keeps this sound: the canonical form must tell any two different
field values apart. An enumeration that meets a value it does not know
therefore keeps that value whole, instead of collapsing it to "other".

The writer emits the keys of each dictionary in sorted order, as Apple's XML
plist writer does. Output is then deterministic, and a diff between an original
XML document and its re-saved copy shows only real changes.

## Sparse writing

OmniGraffle omits default values, and other tools may depend on that. The
canonical form does the same, so it needs the default for each key. It matters
only for objects Diagrand creates and for fields it edits: everything else is
written back as read.

A report in the tests (`canonical_form_report` in `diagrand-model`) writes every
corpus document canonically and compares the result with what OmniGraffle
wrote. On 2026-11-30 they agreed in all but 592 of 200,319 places. The
differences are of two kinds:

| Difference | Count | Matters? |
|---|---|---|
| Gradient colors: OmniGraffle writes their components as strings, Diagrand as reals | 587 | No. OmniGraffle itself writes both forms, by key. |
| `CanvasSizingMode` written for canvases of versions 13 and earlier, which lack it | 5 | No. |

The agreement also confirms two inferences from the research: numbers in
geometry strings are written as C's `%.17g` writes them, and a shape that
names no outline is a rectangle.

The defaults themselves come from OmniGraffle. Because it does not write a
value equal to the default, a document stating candidate values was opened and
saved in it, and the values it dropped are the defaults
([research/reverse-oracle.md](research/reverse-oracle.md)). Among them: fill
white, stroke black, shadow black at half strength, offset {0, 2} and blur 3,
text padding 5 each way, and Helvetica Neue at 16 points. The pair of files is
kept under `corpus/probes/` and is a test of the model's defaults.

## Versions

| `GraphDocumentVersion` | Era | Plan |
|---|---|---|
| 16 | 2018 to today | Read and write. The only version written. |
| 13, 15 | 2017–2018 | Read. Differences are small: the background graphic's class, and a few canvas keys. |
| 4, 6 | 2004–2010 | Read, later. The canvas sits in the root, colors and booleans are all strings, and print settings are an archive. |
| Newer than 16 | Future | Open with a warning, relying on `extras` to preserve what is new. |

An upgrade step converts older layouts to the version-16 shape before the typed
model sees them, so the model has one schema to understand.

## Still unknown

No sample contains these, so their encoding is not yet known:

- subgraphs, shared layers and artboards;
- tables with more than one column;
- line hops;
- images in flat and zipped files, and image sizing keys;
- actions other than "open a URL";
- text along a path;
- the plastic and squiggle fills and the plastic stroke.

The way to learn each one is the same: make a small document in OmniGraffle
that uses the feature, save it, and read what was written
([16-testing-and-oracle.md](16-testing-and-oracle.md)). Until then, files using
them still round-trip, because their keys are carried as extras.

## Validation

| Check | When |
|---|---|
| Every corpus file loads | Every commit. In place. |
| read → write → read gives an equal model | Every commit. In place. |
| read → write gives a plist equal to the original | Every commit. In place. |
| read → save → open gives an equal file | Every commit. In place, for zipped and flat documents. |
| Files written by Diagrand open in OmniGraffle and re-save to an equivalent document | On the Mac, before each milestone. Done once by hand; the result is kept as `corpus/features/flow2.graffle` and compared in a test. |
| Malformed input is rejected cleanly | Unit tests today; fuzzing, scheduled ([19-security.md](19-security.md)) |

The last-but-one check is the important one. It is the only way to find out
which keys OmniGraffle requires, and whether it recomputes or trusts the caches
we write.
