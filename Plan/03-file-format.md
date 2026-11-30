# 03 — The file format

The full schema reference, with every key, its observed values and frequency,
is [research/file-format.md](research/file-format.md). It was derived from 60
distinct documents written by OmniGraffle between 2004 and 2026. This file
states what the plan does with it.

## Where the code stands

`src/plist_io.rs` and `src/graffle.rs` read and write plists and the zipped
form, and read the flat form. That covers two of the container forms below.
The typed model above the plist does not exist yet.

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
| Zip: `data.plist`, `preview.jpeg`, `imageN.ext` | Done | Done | OmniGraffle's default since 7.16. Diagrat's default too. |
| Flat plist, XML or binary | Done | To add | |
| Flat plist, gzip-compressed | To add | Later | Needs a gzip reader. |
| Package directory | To add | Later | All the bundled stencils and templates use it. |
| bzip2-compressed plist | Later | No | Offered by OmniGraffle's own tools; never seen in a sample. |

Rules for writing:

- Save in the form the document was opened in, unless the user chooses another.
- `data.plist` inside a zip is a binary plist, as the current OmniGraffle writes.
- Always write `preview.jpeg`. It is rendered by our own renderer.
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
| Colours | A dictionary: RGB, grey or CMYK; components as reals or strings; a named space, an ICC profile hash, or an archived `NSColor` with an RGB fallback | One `Color` type that keeps the original space and components. Write the plain `space` form, which every reader accepts. |
| Dates | Strings, `yyyy-MM-dd HH:mm:ss Z` | Parse and print that format. |
| Archived Cocoa objects | In `PrintInfo`, old `RTFD` text, colour `archive` | Never needed to render, and never unarchived ([19-security.md](19-security.md)). Carried through untouched; see below. |

## Round-tripping without loss

The rule: **a file that passes through diagrat loses nothing, including things
diagrat does not understand.**

Each struct that maps a plist dictionary keeps an `extras` map of the keys it
did not consume.

```rust
pub struct Fill {
    pub draws: bool,
    pub kind: FillKind,
    pub color: Color,
    // …
    extras: Extras,   // unmodelled keys, written back verbatim
}
```

- **Read**: take the known keys out of the dictionary; whatever is left becomes `extras`.
- **Write**: emit the known keys in OmniGraffle's form, then the extras.
- **Derived data** (`LogicalPath`, label `Bounds`, `preview.jpeg`) is regenerated, never preserved, because a stale cache is worse than none.
- **Redundant data** is dropped when its source changes. If a text is edited, its old `RTFD` archive is removed; otherwise it is kept.
- **Saved interface state** (`WindowInfo`, export-panel keys, alignment-inspector state) is preserved as extras and updated only where diagrat has the same setting.

The writer emits the keys of each dictionary in sorted order, as Apple's XML
plist writer does. Output is then deterministic, and a diff between an original
XML document and its re-saved copy shows only real changes.

## Sparse writing

OmniGraffle omits default values, and other tools may depend on that. The
writer therefore needs a table of defaults per key. The research recovered most
of them; those still unknown (shadow colour, offset and blur when absent,
vertical text padding, default fill and stroke colours) are settled with the
oracle before the writer is trusted.

## Versions

| `GraphDocumentVersion` | Era | Plan |
|---|---|---|
| 16 | 2018 to today | Read and write. The only version written. |
| 13, 15 | 2017–2018 | Read. Differences are small: the background graphic's class, and a few canvas keys. |
| 4, 6 | 2004–2010 | Read, later. The canvas sits in the root, colours and booleans are all strings, and print settings are an archive. |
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
| Every corpus file loads | Every commit |
| read → write → read gives an equal model | Every commit |
| read → write keeps every original key and value, apart from the regenerated ones | Every commit |
| Files written by diagrat open in OmniGraffle and re-save to an equivalent document | On the Mac, before each milestone |
| Malformed input is rejected cleanly | Fuzzing, scheduled ([19-security.md](19-security.md)) |

The last-but-one check is the important one. It is the only way to find out
which keys OmniGraffle requires, and whether it recomputes or trusts the caches
we write.
