# OmniGraffle 7 document format: empirical schema reference

Reverse-engineered from sample files on this machine. Everything stated as fact was observed in the samples or in the app bundle; anything else is marked **(inference)** or **(unobserved)**.

Conventions used below:

- `n/N` means "present in n of N objects"; `f` means number of files. Unless stated otherwise the counts come from the 60-file statistics corpus (Appendix A): 53 files with `GraphDocumentVersion` 16, one each of 15 and 13, three of 6 and two of 4.
- "Strings" means a name found with `strings` in a binary of the installed app (OmniGraffle 7.26.1, build 205.58.4), mostly `GraffleShapes.framework`. A key known only from strings has never been seen in a file, so its position and value type are guesses.
- Canvas coordinates are in points, origin top-left, y grows downward (evidence: in the UML stencil's class tables the short name cell has a smaller y than the attributes cell below it).

Sources:

| Source | What it gave |
|---|---|
| 88 sample files (Appendix A) | All key, type and value statistics |
| `OmniGraffle.scriptSuite` / `.scriptTerminology` | AppleScript object model, enumerations with ordinal codes |
| `GraffleShapes.framework/Resources/shapes.graffleshapes` (and the Legacy twin) | 47 built-in shape outlines, 30 arrowhead definitions |
| `GraffleShapes.framework/Resources/GraffleShapes-Interfaces.strings` | OmniJS (JavaScript) API docs: enumeration case names |
| `strings` on `GraffleShapes`, `LegacyGraffleShapes`, `OmniAppKit`, `Helpers/graffle-file` | Complete-looking list of plist key names, including ones not in any sample |
| `Helpers/graffle-file` usage text | Container conversions the app supports |

Analysis scripts and intermediate output are in `/private/tmp/claude-501/-Users-aaron-Code-diagrand/bde3a6f5-d01e-4171-a05f-f7d84b021578/scratchpad/schema/scripts/` and `/private/tmp/claude-501/-Users-aaron-Code-diagrand/bde3a6f5-d01e-4171-a05f-f7d84b021578/scratchpad/schema/out/`.

---

## 1. Containers

### 1.1 Forms observed

| Form | Count (of 88) | Details |
|---|---|---|
| Zip archive | 31 | 30 localized copies (10 languages) of the three sample documents plus `test.graffle`. Entries: exactly `data.plist` and `preview.jpeg`, both deflated, no directory entries, no extra fields, no archive comment. `data.plist` is XML in the app's samples (written by build 204.9.0) and **binary** (`bplist00`) in `test.graffle` (written by build 205.58.4). Root `FileType` = `zipped`. |
| Package directory | 49 | All `.gstencil`/`.gtemplate` under `Resources/en.lproj`, plus one 2009 stencil. Contains `data.plist`, image files, and optional extras (below). In the 48 app-bundle packages `data.plist` is **gzip-compressed XML**; in the 2009 package it is plain XML. |
| Flat file, plain XML plist | 4 | `Concentric Circles.graffle` (build 205.58.4, `FileType` = `flat`) and three 2004-2009 stencils. |
| Flat file, gzip-compressed XML plist | 4 | `ToolPresets_MaciOS.graffle`, `Outliner Import Template.gtemplate`, one 2010 stencil, one synthetic file. |

Not observed but supported according to the app: `graffle-file` accepts `--compression=(no|gzip|bzip2)`, `--package`, `--flat`, `--store`, and strings contain `CompressionType`, `none`, `gzip`, `bzip2`. So a **bzip2**-compressed plist is possible **(unobserved)**. A flat *binary* plist was not observed outside a zip, but a reader should accept it **(inference)**.

Reader algorithm that covers every sample: if the path is a directory, read `data.plist` inside it; otherwise sniff the first bytes: `PK` means zip (read the `data.plist` entry); then, on the plist bytes, `1f 8b` means gunzip first; then `bplist00` or `<?xml` selects the plist parser.

The root key `FileType` (`auto` 47, `zipped` 4, `flat` 3, `package` 1, absent in 5 old files) records the user's format choice, not necessarily the on-disk form: the app-bundle packages say `auto`, and the flat gzip files say `auto` or `flat`. `auto` presumably means "flat unless there are attachments, then package" **(inference)**. Strings list exactly `auto`, `flat`, `package`, `zipped`.

### 1.2 Entries besides `data.plist`

| Entry | Where seen | Meaning |
|---|---|---|
| `preview.jpeg` | All 31 zips; 1 package (Kanban stencil) | Preview image. JPEG/JFIF. 1024 px on the long side in the app's samples; 2048x1360 in `test.graffle` (inference: Retina 2x). Not referenced from the plist. |
| `imageN.<ext>` | 8 packages (`.tiff` 17, `.pdf` 112, `.png` 7, `.icns` 3, `.ai` 1) | Image attachments. `N` is the `ImageID` used by graphics; the file name is listed in root `ImageList` (section 2.11). No zip sample has images; strings contain the format `image%ld.%@`, so zips presumably store them the same way at the archive root (inference). |
| `<lang>.strings` | 44 app packages x 10 languages | Localization tables for stencil/template names. Plain `"key" = "value";` text with three comment-delimited sections `/*  Canvases  */`, `/*  Layers  */`, `/*  Graphics  */`. Keys are the `SheetTitle`, layer `Name` and graphic `Name` values stored in `data.plist`. |
| `QuickLook/Preview.pdf`, `QuickLook/Thumbnail.tiff` | 1 package from 2009 (version 6) | Old-style previews. In a flat version-6 file the same data sits in root keys `QuickLookPreview` (PDF data) and `QuickLookThumbnail` (TIFF data). `graffle-file` strings mention removing a `QuickLook` subdirectory. |

Images in a flat (single-file) document were not observed. Strings near `ImageList` include `Images`, and near the image loader `Data`, `Extension`, `FileReference`, `LinkBack`, `RawData`, `TIFFData`, which suggests a root `Images` array of dictionaries embedding the bytes **(unobserved, open question)**.

### 1.3 Differences between file types

The plist schema is the same for all extensions. Differences found:

| Type | Samples | Differences |
|---|---|---|
| `.graffle` | 6 distinct documents | Only type carrying `graffleDocumentFormatKey` (5 of 6). |
| `.gstencil` | 18 current, 5 legacy | Each sheet is one stencil page; the *top-level* graphics of a sheet are the draggable stencil items, their `Name` is the item title. Root `UserInfo` with `kMDItemDescription`/`kMDItemSubject` (8 files) and the same pair in `Sheets[].UserInfo` (6 files). Often lacks the export-settings keys (9 of 18 have them). Version-4 stencils carry root `IsPalette` = `"YES"`. |
| `.gtemplate` | 31 | No distinguishing keys. Diagram templates use `LayoutInfo` (`AutoLayout`, `AutoStyle`) and consist of a few sample shapes joined by lines, which the app uses as style exemplars for each outline level (inference from `OutlineStyle*` keys and strings `BackgroundStyle`, `GraphicStyle`, `LineStyle`, `SubgraphStyle`). |
| `.gdiagramstyle` | 0 | None on this machine. Strings: `OmniGraffle Diagram Style`, UTIs `com.omnigroup.omnigraffle.diagramstyle` and `...diagramstyle-package`. `en.lproj/DiagramStyleTemplate.gtemplate` is an ordinary template (4 shapes, 3 lines). |

---

## 2. Schema, level by level

Frequency tables for every key are in Appendix B; this section gives the reading of each key. "Default" is the value implied when the key is absent.

### 2.1 Document root

Core structure:

| Key | Type | Seen | Meaning |
|---|---|---|---|
| `GraphDocumentVersion` | int | 60/60: 16 x53, 15, 13, 6 x3, 4 x2 | Schema version (section 5). Strings: the app rejects a plist without it ("does not appear to be a Graffle file") and warns on "Document from Newer OmniGraffle". |
| `ApplicationVersion` | array [bundle id, build] | 58 | e.g. `["com.omnigroup.OmniGraffle7", "205.58.4"]`. |
| `Sheets` | array of sheet dicts | 55 (1..15 entries) | Canvases, in tab order. Absent in versions 4 and 6, where the single canvas's keys sit directly in the root (section 5.2). |
| `MasterSheets` | array | 58, always empty | Legacy master canvases (replaced by shared layers). Strings: `MasterSheet`, `MasterSheetTitles`. |
| `ImageCounter` | int | 60 (1..231) | Next free image number: one greater than the highest `ImageID` ever allocated. 1 when no image was ever added. |
| `ImageList` | array of string | 8 | Attachment file names, e.g. `["image121.pdf", "image11.png", "image10.tiff"]`. Order is not significant for lookup (section 2.11). |
| `ImageLinkBack` | array of dict | 8 | Parallel to `ImageList`; every entry observed is an empty dict (LinkBack data of an image pasted from another app, inference). |
| `ColorProfiles` | array of `{space, data}` | 41 | ICC profile table (section 3.2). |
| `UserInfo` | dict | 8 stencils | Document metadata, Spotlight-style keys `kMDItemDescription`, `kMDItemSubject`. Other keys unobserved. Diagrand writes `Brand` here, the name of the brand a document was made in (3 December 2026); whether OmniGraffle keeps it is not yet known. |
| `CreationDate`, `ModificationDate` | string | 40, 58 | `yyyy-MM-dd HH:mm:ss Z` (strings contain exactly this format), e.g. `2026-11-30 18:50:18 +0000`. Never a plist `<date>`. Old files use local offsets (`-0700`). |
| `Creator`, `Modifier` | string | 40, 57 | User names. |
| `ReadOnly` | "YES"/"NO" | 60 | Document locked. |
| `FileType` | string | 55 | See 1.1. |

View toggles (all `"YES"`/`"NO"` strings unless noted; majority value first):

| Key | Values | Meaning |
|---|---|---|
| `GuidesVisible` | YES 51 / NO 9 | Manual guides shown. |
| `GuidesLocked` | NO 58 / YES 2 | |
| `PageBreaks` | NO 48 / YES 12 | Page-break display. |
| `MagnetsVisible` | NO 50 / YES 10 | |
| `LinksVisible` | NO 58 / YES 2 | Link badges. |
| `NotesVisible` | NO 57 / YES 1 (58 files) | |
| `OriginVisible` | NO 58 | |
| `MovementHandleVisible` | NO 53 / YES 2 (55 files) | |
| `SmartAlignmentGuidesActive` | YES 54 / NO 6 | |
| `SmartDistanceGuidesActive` | YES 43 / NO 17 | |
| `UseEntirePage` | real bool, false 59 / true 1 | Print area ignores printer margins (inference). |

Export-panel state (46 files, every key present together; these are saved UI settings, safe to copy verbatim or omit, since 14 files omit them):

| Key | Type | Observed | Reading |
|---|---|---|---|
| `exportAreaKey` | int | 4 x35, 0 x5, 1, 2, 3 x2 each | AppleScript `ExportAreaType`: 0 selected graphics, 1 all graphics, 2 deprecated, 3 current canvas, 4 entire document. |
| `fileFormatKey` | int | 2 x25, 0 x17, 1 x4 | Unknown enumeration. |
| `lastExportTypeKey` | int | 7 x17, 8 x16, 0 x13 | Unknown enumeration. |
| `graffleDocumentFormatKey` | int | 0 x2, 3 x3 (`.graffle` only) | Unknown. |
| `saveAsFlatFileOptionKey` | int | 0 x30, 1 x6, 3 x5 (41 files) | Unknown. |
| `exportSizesKey` | array | `[1.0, ""]` | Scale list. |
| `exportQualityKey` | real | 100 | |
| `resolutionForPNGKey`, `...JPGKey`, `...GIFKey`, `...BMPKey`, `...TIFFKey`, `...HTMLKey` | real | 1.0 (PNG/TIFF 4.1667 in 2-3 files) | Pixels per point. |
| `resolutionUnitsKey`, `htmlImageTypeKey` | int | 0 | |
| `marginWidthKey` | real | 0, 9, 60 | |
| `useMarginKey`, `useNotesKey`, `useArtboardsKey`, `includeBackgroundGraphicKey`, `includeNonPrintingLayersKey`, `readOnlyKey`, `compressOnDiskKey`, `copyLinkedImagesKey` | real bool | | `compressOnDiskKey` is false even in gzip-compressed files. |
| `createSinglePDFKey` | bool x26 / int x20 | true/false/1 | Type varies by writer build. |
| `previewTypeKey` | int | 0 (1 file) | |

Other root keys: `PrintInfo` (2.14), `WindowInfo` (2.15); legacy-only `PageSetup`, `QuickLookPreview`, `QuickLookThumbnail`, `saveQuickLookFiles`, `IsPalette`, `CanvasColor`, `CurrentSheet` (section 5.2).

Root keys known only from strings: `InterfaceInfo`, `VersionControlFileNames`, `CanvasScale`, `AppleScriptTrust`, `ModelCount`, `Images`, `FlatFileLocalizationsKey` (presumably the single-file equivalent of the `.strings` files).

### 2.2 Sheet (canvas): `Sheets[]`

145 sheets in 55 files. Keys present on every sheet unless a count is given.

| Key | Type | Observed | Meaning / default |
|---|---|---|---|
| `SheetTitle` | string | "Canvas 1" x29, ... | Canvas name. |
| `UniqueID` | int | 1..118 | Canvas id, unique within the document (verified in all 60 files). |
| `GraphicsList` | array of graphic dicts | 0..213 top-level entries | All graphics on all layers, **front-to-back** (section 6.4). |
| `Layers` | array of layer dicts | 1..3 | Section 2.3. |
| `ActiveLayerIndex` | int | 0 x120, 1, 2 | Index into `Layers`. |
| `BackgroundGraphic` | graphic dict | | Canvas background (section 2.5). |
| `CanvasSize` | size string | 134/145 | Canvas size in points, e.g. `{787, 505}`. Absent in 11 sheets (old or flat-saved), where `HPages x VPages x` printable page size applies (inference). |
| `CanvasOrigin` | point string | `{0, 0}` x134 | Ruler origin (inference). |
| `CanvasDimensionsOrigin` | point string | 140; `{0, 0}` x110 | Top-left of the canvas rectangle in drawing coordinates; non-zero when the canvas has been auto-sized toward negative coordinates. Version 15+. |
| `CanvasSizingMode` | int | 140; 0 x107, 2 x22, 1 x11 | 0 Fixed, 1 Fit ("Flexible"), 2 Infinite. Mapping confirmed by the templates named Fixed / Flexible / Infinite and matches the OmniJS case order. Version 15+. |
| `AutoAdjust` | int | 0 x108, 15 x23, 6 x12, 1, 4 | Bit mask of auto-sizing directions (OmniJS has `autosizesUp/Down/Left/Right`); 15 = all four. Bit assignment unknown. A real bool in version 6. |
| `AutosizingMargin` | int | 140; 0 x69, 20 x25, 1 x15, 100 x12, ... | Margin kept around content when auto-sizing. |
| `HPages`, `VPages` | int | 1..8 | Canvas size in printer pages. |
| `PrintOnePage` | bool | false x144 | Scale to one page when printing. |
| `Orientation` | int | 2 x144, 1 x1 | Page orientation setting; code meaning unknown (the single 1 is on a sheet with `PrintOnePage` true). |
| `KeepToScale` | bool | false x143 | |
| `DisplayScale` | string | "1.0 pt = 1.0 px" x104, "1.0 pt = 1.0 pt" x18, "3.0 pt = 1 in" x9, "1 in = 1 in" x6, "1.0000 cm = 1.0000 cm" x3, `1 in = 1"` x3, ... | Ruler scale: `<number> <unit> = <number> <unit>`. Units seen: `pt`, `px`, `in`, `"`, `cm`. Legacy: `1 0/72 in = 1.0000 in`. |
| `BaseZoom` | int | 0 x145 | Unknown. |
| `VisibleVoidKey` | real | 1.0 x145 | Unknown. |
| `ColumnAlign`, `RowAlign` | int | 1 x113-116, 0 x29-32 | Saved alignment-inspector state. AppleScript `HorizontalAlignment` left 0 / center 1 / right 2; `VerticalAlignment` top 0 / center 1 / bottom 2. |
| `ColumnSpacing`, `RowSpacing` | real | 36 x137 | Saved spacing-inspector state. |
| `GridInfo` | dict | | Section 2.12. |
| `LayoutInfo` | dict | 134 | Section 2.13. |
| `VerticalGuides`, `HorizontalGuides` | array of real | 34, 17 sheets | Section 2.12. |
| `ExportShapes` | array | 47 sheets in 14 files | Custom shape definitions used by this sheet (section 2.9). |
| `OutlineStyle` | string | 18 | Name of the diagram style applied, e.g. `"Basic"`, `"Brainstorming/Circles"`, `"Blank.gtemplate"`. |
| `OutlineStyleURL` | data | 2 | macOS bookmark (`book` magic) pointing at the style template file. |
| `UserInfo` | dict | 6 (stencils) | `kMDItemDescription`, `kMDItemSubject`. |

Sheet keys known only from strings: `AllLayers`, `ExportLineEnds`, `HGuideColors`, `VGuideColors`, `CanvasColor`, `IsPalette`, `MasterSheet`.

### 2.3 Layer: `Sheets[].Layers[]`

201 layers in 55 files.

| Key | Type | Observed | Meaning |
|---|---|---|---|
| `Name` | string | "Layer 1" x93, ... | |
| `View` | bool | true x201 | Visible. |
| `Print` | bool | true x180 / false x21 | Prints. |
| `Lock` | bool | false x169 / true x32 | Locked. |
| `Artboards` | bool | false x201 | Artboard layer. |

In versions 4 and 6 the three flags are `"YES"`/`"NO"` strings and `Artboards` is absent. Layers have no id; graphics refer to them by index (section 6.3). Shared layers were not observed (section 7).

### 2.4 Graphic: common keys

`Class` values in the statistics corpus:

| `Class` | Objects | Files | Role |
|---|---|---|---|
| `ShapedGraphic` | 5171 (5166 in `GraphicsList` trees, 5 as version-13 `BackgroundGraphic`) | 57 | Any solid: shape, text box, image, line label, table cell. |
| `LineGraphic` | 982 | 38 | Lines and connectors. |
| `Group` | 771 | 23 | Group; also subgraph when flagged (unobserved). |
| `GraffleShapes.CanvasBackgroundGraphic` | 140 | 54 | `BackgroundGraphic` in versions 15-16. |
| `TableGroup` | 14 | 3 | Table. |
| `SolidGraphic` | 3 | 3 | `BackgroundGraphic` in version 6 only. |

Class names in strings but in no sample: `ConnectedGraphic`, `Subgraph`, `PolygonGraphic`, `MultiTextGraphic`. In the adjacent strings `isConnectedShape` precedes `ConnectedGraphic` and `isSubgraph` precedes `Subgraph`, and `isConnectedShape` is observed as a flag on `ShapedGraphic`; so these are runtime classes selected by a flag key, not `Class` values **(inference)**.

Keys shared by all graphic classes (counts are for ShapedGraphic / LineGraphic / Group):

| Key | Type | Seen | Meaning / default |
|---|---|---|---|
| `Class` | string | all | |
| `ID` | int | all | Unique within the sheet, across all nesting levels. 1..116209. |
| `Bounds` | rect string | every ShapedGraphic and background; never on LineGraphic, Group, TableGroup | Unrotated, unflipped frame in canvas points. |
| `Style` | dict | 5167 / 982 / 704 | Section 2.6. Absent on 67 groups, 4 table groups, 4 shapes. |
| `Layer` | int | 415 / 65 / 243 | Layer index. Written only on top-level graphics and only when the sheet has more than one layer (0 violations in 6,933 graphics). Default 0. |
| `Name` | string | 1601 / 41 / 385 | User-visible object name. |
| `Notes` | RTF string | 14 / 0 / 13 | Notes field (section 3.3). |
| `Rotation` | real | 122 / 50 / 16 | Degrees, 0..360. Clockwise on screen, about the centre of `Bounds` (one sample verifies this: a magnet at the left edge of a shape rotated 90 lies at the top). Default 0. |
| `HFlip`, `VFlip` | "YES" | 10, 12 (shapes only) | Mirrored. Default NO. |
| `IsLocked` | "YES" | 2 | |
| `AllowConnections` | "NO" | 41 / 273 / 0 | Lines may not connect to it. Default YES. |
| `Scaling` | int | 694 / 83 / 103 | Values 1, 3 and -1 (groups only). Meaning unknown; relates to canvas-scale behaviour (strings nearby: `Scale-lock-grey`). |
| `UserInfo` | dict of string | 24 (one file) | User data key/value pairs (AppleScript "user data"). e.g. `{"Hex": "#b58900"}`. |
| `Link` | dict | 3 | Action. Only `{"url": "https://..."}` observed (section 2.10). |
| `FontInfo` | dict | 2844 / 709 / 2 | Default text attributes (section 3.4). |
| `Magnets` | array of point string | 517 / 0 / 11 | Section 6.2. |

Common keys known only from strings: `GridCenter`, `PreferredLength`, `LayerIndex`, `isSubgraph`.

### 2.5 `ShapedGraphic`

| Key | Type | Seen (of 5171) | Meaning / default |
|---|---|---|---|
| `Shape` | string | 3258 | Shape name (section 4.1). Absent in 1913 objects, which are text boxes, images, labels and plain rectangles: default `Rectangle` **(inference)**. |
| `ShapeData` | dict | 1305 | Parameters for `Bezier` and `Adjustable*` shapes (section 2.8). |
| `Text` | dict | 3270 | Section 2.7. |
| `TextRelativeArea` | rect string | 620 | Text area as a unit rectangle within `Bounds`: `{{x, y}, {w, h}}` in fractions, origin top-left. e.g. `{{0.1, 0.15}, {0.8, 0.7}}` for circles. Default: the shape's own `TextBounds` (section 4.1). |
| `TextPlacement` | int | 510: 0 x453, 2 x57 | Vertical placement: 0 top, 2 bottom; default 1 middle (matches AppleScript `VerticalAlignment` ordinals). |
| `TextRotation` | real | 14 | Degrees. |
| `AbsoluteRotation` | bool true | 38 | Text rotation is absolute rather than relative to the shape (AppleScript "relative text rotation", inverted). |
| `FitText` | string | 865: "Vertical" x470, "YES" x392, "Clip" x3 | Autosizing. With `Flow` and `Wrap` forms the combinations in the next table. |
| `Flow` | string | 947: "Resize" x862, "Fills Shape" x82, "Clip" x3 | Text flow. Strings list `Overflow`, `Resize`, `Clip`, `Follows Path`, `Fills Shape`, `Crop`. |
| `Wrap` | "NO" | 422 | Text does not wrap to the shape width. Default YES. |
| `ImageID` | int | 164 | Image fill (section 2.11). |
| `Opacity` | real | 8 | Image opacity 0..1 (7 in a 2009 file that also has `Style.image fill`, 1 on an `ImageID` graphic). |
| `Line` | dict | 72 | Marks this shape as a label of a line (section 6.5). |
| `isConnectedShape` | bool true | 8 (one file) | "Connectable shape": a shape that behaves like a connector with a source and destination (only in the Connections stencil, e.g. on `AdjustableArrow` shapes). How its two ends are stored is unobserved. |

Autosizing combinations observed (5,166 shapes):

| `FitText` | `Flow` | `Wrap` | Count | AppleScript `autosizing` (inference) |
|---|---|---|---|---|
| absent | absent | absent | 4192 | `overflow` (text may spill outside the shape) |
| "Vertical" | "Resize" | absent | 470 | `vertically only` |
| "YES" | "Resize" | "NO" | 392 | `full` (shape resizes in both directions) |
| absent | "Fills Shape" | absent | 82 | text follows the shape outline |
| absent | absent | "NO" | 27 | overflow, no wrapping |
| "Clip" | "Clip" | "NO" | 3 | `clip` |

`Flow` = `Follows Path` (text on a path) is in strings and the OmniJS docs but in no sample.

`GraffleShapes.CanvasBackgroundGraphic` (140): only `Class`, `ID` (always 0), `Bounds`, `Style`, optional `Text` (just `TextAlongPathGlyphAnchor`) and `TextRelativeArea`. `Style.stroke.Draws` and `Style.shadow.Draws` are always `"NO"`; `Style.fill` appears in 16 (a `Color` in 14, an unexplained `MiddleFraction` in 9). No fill dict means the default white canvas **(inference)**. Its `Bounds` equals `{{0, 0}, CanvasSize}` for fixed canvases and a much larger rectangle for infinite ones (e.g. `{{-1001, -679}, {3161, 2555}}` with `CanvasSize` `{787, 505}`).

### 2.6 `Style` and its sub-dictionaries

`Style` has `fill`, `stroke`, `shadow` (lower case) and, in one 2009 file, `image fill` (`{"Opacity": 0.9}`, superseded by graphic-level `Opacity`).

Sub-dictionary presence (current files write `shadow` almost always; a missing sub-dictionary means "all defaults"):

| Class | `fill`+`shadow`+`stroke` | `shadow`+`stroke` | `shadow` only | Other |
|---|---|---|---|---|
| ShapedGraphic | 4124 | 898 | 109 | 35 |
| LineGraphic | 975 | 0 | 0 | 7 (`stroke` only) |
| Group / TableGroup | 714 (all three `Draws` = "NO") | | | 71 (no `Style`) |

**Defaults.** In every sub-dictionary, `Draws` is written only as `"NO"` (never `"YES"`), so drawing is **on by default for fill, stroke and shadow**. This is why nearly every graphic carries `shadow: {Draws: "NO"}`.

#### `Style.fill` (ShapedGraphic: 4155)

| Key | Type | Seen | Meaning / default |
|---|---|---|---|
| `Draws` | "NO" | 1076 | No fill. A `Color` may still be present alongside (remembered color). |
| `Color` | color | 3536 | Fill color, or gradient start color. Default white **(inference)**. |
| `FillType` | int | 190: 2 x91, 3 x49, 7 x48, 4 x2 | Absent = solid. Section 4.4. |
| `GradientColor` | color | 189 | Gradient end color (also the second color of stipple/marker fills). |
| `GradientAngle` | real | 139 | Degrees, linear gradients and marker fills. |
| `GradientCenter` | point string | 11 (one 2009 file) | Radial centre, e.g. `{-0.294118, -0.264706}`; AppleScript says the range is -1..1 with `{0, 0}` the centre. |
| `MiddleColor` | color | 48 | Middle color (all 48 are marker fills here). |
| `MiddleFraction` | real | 19 | Position 0..1 of the middle color ("blend fraction"). Appears on 17 gradient fills without `MiddleColor`. |
| `MarkerWidth`, `MarkerOverlap` | real | 45, 38 | Marker fill parameters. |
| `StippleDensity`, `StippleWidth` | real | 2 | Stipple fill parameters. |
| `Filter`, `Blur` | int | 2 (1 and 75) | Filter effect on what lies beneath (strings: `Blur`, `Magnify`, `Pixelate`). Both objects have no `Color`. |

Fill keys known only from strings: `TripleBlend` (also spelled `TrippleBlend`), `SquiggleWidth`, `SquiggleSpacing`, `CrossHatch`, `Blend` (blend mode; strings list Normal, Burn, Dodge, Darken, Difference, Exclusion, Hard Light, Lighten, Luminosity, Multiply, Plus Darker, Plus Lighter, Overlay, Saturation, Screen, Soft Light), `PlasticCurve`, `PlasticHighlight`, `PlasticAngle`.

#### `Style.stroke` (ShapedGraphic: 5034, LineGraphic: 982)

| Key | Type | Seen (shape / line) | Meaning / default |
|---|---|---|---|
| `Draws` | "NO" | 3133 / 0 | No stroke. |
| `Color` | color | 2650 / 915 | Default black **(inference)**. |
| `Width` | real | 1891 / 785 | 0.125..30. The value 1.0 never appears among the 2,235 explicit widths of drawn strokes (856 drawn strokes omit the key), so the default is 1. |
| `CornerRadius` | real | 1352 / 12 | Corner rounding in points. Default 0. On lines it rounds the bends. |
| `Cap` | int | 340 / 454: 0 and 2 only | Line cap. 1 never written, so default 1. AppleScript lists butt, round, square: 0 butt, 1 round, 2 square **(inference: CoreGraphics order)**. |
| `Join` | int | 164 / 442: 0 and 2 only (shapes: 0 only) | Line join; default 1. 0 miter, 1 round, 2 bevel **(inference: CoreGraphics order)**. |
| `Pattern` | int | 4 / 83: 1, 2, 24 | Dash pattern index (section 4.3). Default 0 = solid. |
| `Inner` | bool true | 526 / 0 | Stroke drawn inside the outline. |
| `Outer` | bool true | 1 / 0 | Stroke drawn outside the outline. |
| `FreeHand` | bool true | 55 / 34 | Hand-drawn stroke style. |
| `GapRatio` | real | 62 (always 0.5) | Double stroke: fraction of the width that is gap. Presence marks a double stroke. |
| `GapColor` | color | 13 | Color of the gap of a double stroke. |
| `Legacy` | bool | 0 / 975: false x649, true x326 | Line-only flag written by versions 13+. Meaning unknown (adjacent string: `UseOldBezierPathLayout`). |
| `LineType` | int | 0 / 360: 1 x240, 2 x120 | Section 4.2. Default 0 = straight. |
| `Bezier` | bool true | 0 / 2 | Bezier line (with `LineType` 1 and `ControlPoints`). |
| `HeadArrow`, `TailArrow` | string | 185, 76 | Arrowhead name (section 4.2); `"0"` = none; absent = none. |
| `HeadScale`, `TailScale` | real | 91, 99: 0.5..1.5 | Arrowhead scale. Default 1. |

Stroke keys known only from strings: `HopLines`, `HopType` (line hops, section 4.2), `PointAtLeast`, `Plastic`.

#### `Style.shadow` (5167 shapes, 975 lines)

| Key | Type | Seen (shape / line) | Meaning / default |
|---|---|---|---|
| `Draws` | "NO" | 4951 / 971 | No shadow. |
| `Color` | color | 508 / 52 | Usually black with alpha 0.25..0.5. |
| `ShadowVector` | point string | 175 / 47 | Offset in points, e.g. `{0, 6}`, `{3, 3}`. |
| `Fuzziness` | real | 521 / 52: 0..8 | Blur radius. |
| `Beneath` | "YES" | 182 / 0 | Shadow drawn immediately beneath this object rather than beneath all objects of the layer (strings: `Below Object`, `Below Layer`). |

Defaults for `Color`, `ShadowVector` and `Fuzziness` when a shadow draws without them are unknown (116 drawn shadows omit `ShadowVector`, 29 omit `Color`).

### 2.7 `Text` dictionary (ShapedGraphic only)

3270 of 5171 shapes have a `Text` dict; 1656 of those contain an RTF `Text` (6 more have only `RTFD`). Lines and groups never have one: a line's text is a separate label shape.

| Key | Type | Seen | Meaning / default |
|---|---|---|---|
| `Text` | RTF string | 1656 | The content (section 3.3). |
| `RTFD` | data | 1098 | Redundant typedstream archive of the same attributed string (section 3.3). Written by builds 138-198, not by 204/205. |
| `Align` | int | 577: 0 x504, 2 x64, 3 x9 | Horizontal alignment: 0 left, 2 right, 3 justified; default 1 centre. Verified against the `\ql`/`\qr`/`\qj`/`\qc` in the RTF of the same object (1,188 centred texts have no `Align`). |
| `Pad` | real (int in old files) | 1525: 0 x691, 6 x359, 10 x165, 8 x125, ... | Side padding in points. 5 never appears explicitly, so the default is probably 5 **(inference)**. |
| `VerticalPad` | real/int | 2070: 0 x875, 20 x477, 10 x232, 3 x203, ... | Top/bottom padding. Default unknown (possibly 2, which is written explicitly only 8 times). |
| `TextAlongPathGlyphAnchor` | string | 2875: "center" x1823, "left" x1052 | Glyph anchor for text on a path. Written by current builds on every shape, even without text. OmniJS doc: centre anchoring is the 7.10+ behaviour, left is the older one. |
| `alpha` | array of `[location, length, alpha]` | 24 | Per-range text opacity, e.g. `[[0, 5, 0.54]]`; carries the alpha that the RTF color table of older writers could not. |

Text keys known only from strings: `FallbackText`, `FontStyle`, `TextPosition`, `TextOnCurveLocation`, `UseFontLeading`, `Hyphenation`, `TextScale`, `TextOffset`.

### 2.8 `ShapeData`

| Shape | Keys | Seen | Meaning |
|---|---|---|---|
| `Bezier` | `UnitPoints` (array of point string, 5..278) | 1293 | Path in unit coordinates: origin at the centre of `Bounds`, 1 unit = full width/height, so the frame spans -0.5..0.5 (97% of coordinates are inside; control points may lie outside). |
| | `open` (bool true) | 432 | Open path. |
| | `AdditionalUnitPoints` (array of arrays of point string) | 14 | Further closed subpaths (holes), same encoding. |
| `AdjustableArrow`, `AdjustableDoubleArrow` | `width` (real, points), `ratio` (real 0..1) | 7 | Arrowhead width and shaft height ratio (AppleScript `arrow width`, `shaft height`). |
| `AdjustableWedge` (and `AdjustableArc`) | `startAngle`, `endAngle` (real degrees) | 2 | |
| `AdjustableStar` | (empty dict) | 3 | Strings/AppleScript: `starPoints`, `innerRadius` (0.05..1). |

`UnitPoints` layout, verified on rectangles built from straight segments: the list is a sequence of triples, one per segment: `[vertex_i, control1_i, control2_i]`, where the segment runs from `vertex_i` to `vertex_(i+1)` and for a straight segment `control1_i == vertex_i` and `control2_i == vertex_(i+1)`.

- Closed path: length is a multiple of 3 (861 of 861); the last segment returns to the first vertex.
- Open path: length is 3k+2 (432 of 432): k full triples followed by the final vertex and one trailing point (equal to the final vertex in the sample inspected). Example of a 2-vertex open path: `[A, A, B, B, B]`.

### 2.9 `ExportShapes`: custom shape definitions

A sheet-level array (735 entries in 14 files). Each entry defines a named outline that graphics on that sheet reference through `Shape`. All 767 graphics with non-built-in shape names resolve to an entry on their own sheet, and no entry is unused. Names are either UUID-like (`85655885-42D9-417D-AAC8-EC32823EF49E-59886-00001C76D343FE35`, 66) or `pdfImport-<n>[.<m>]` (669).

| Key | Type | Meaning |
|---|---|---|
| `ShapeName` | string | Name referenced by `Shape`. |
| `StrokePath` | `{elements: [...]}` | Outline in unit coordinates (-0.5..0.5). Each element: `element` = `MOVETO`, `LINETO`, `CURVETO` or `CLOSE`; `point`; for `CURVETO` also `control1`, `control2` (absolute unit coordinates). |
| `TextBounds` | rect string | Default text area (unit rect, 0..1). `{{0, 0}, {0, 0}}` for pdfImport shapes. |
| `ShapeImageRect` | rect string | Icon rectangle for the shape picker (`{{2, 2}, {22, 22}}`). |
| `InspectorGroup` | real | Position in the shape picker; -1 = hidden, 255 for user shapes. |
| `ShouldExport` | "YES" | Marks the entry as document-local. |
| `CenterPoint` | point string | 218; rotation/connection centre in unit coordinates. |
| `combined` | dict | 65; construction history of a shape made with Union/Intersect/Subtract. `type`: 1 x42, 3 x22, 2 x1 (strings order `Union`, `Intersection`, `Subtraction`, so 1/2/3 by inference); `Bounds`; `shapes`: array of operands, each with `ShapeName`, `graphic` (`Bounds`, `Rotation`, `HFlip` as a real bool), optional `data` (= `ShapeData`), `CornerRadius`, `Text`, and recursively the definition keys above when the operand is itself custom. |

The built-in shape file `shapes.graffleshapes` uses the same dictionary layout, plus `FillPath` (a separate outline for the filled region) and `IsOpenShape`.

### 2.10 Actions, notes, user data

- `Notes` (27 graphics): an RTF string, same dialect as text. Strings also mention an archived attributed-string form for notes.
- `UserInfo` (24 graphics): flat string dictionary. AppleScript says the `tag` property is stored inside user data.
- `Link` (3 graphics): `{"url": string}`. Strings near the action code list `compiledScript`, `scriptSource`, `documentJump`, `layersActionLink`, `fileReference`, `javascriptInvoke`, `plugin`, `action`, which look like the other keys of `Link` for script, jump-to-canvas, layer-toggle, open-file and automation actions **(unobserved)**. Also `ActionItems`.

### 2.11 Images

A graphic with an image is an ordinary `ShapedGraphic` with `ImageID` (164 objects; typically fill, stroke and shadow all `Draws` = "NO", and no `Shape`).

- `ImageID` = N refers to the attachment named `imageN.<ext>`. The number in the file name is the id: `ImageList` is not indexed by id (a list of 3 names serves ids 10, 11 and 121). Every used id has a matching name in `ImageList` (8 of 8 files), and the file exists in the package.
- Several graphics may share one `ImageID`.
- `Opacity` (real) is the image opacity.
- Sizing keys were never written in the samples, so the default (image stretched to `Bounds`, inference) is all that was observed. Strings: `ImageSizing`, `ManualSizeImage`, `TiledImage`, `StretchImage`, `Scale`, `ScaleY`, `Page` (PDF page), `Crop`, `DisableImageTiling`; AppleScript `ImageSizingType`: manual 0, stretched 1, tiled 2, plus `image offset`, `image scale`.
- Attachment formats seen: TIFF, PDF, PNG, ICNS, AI.
- RTF text can itself embed an attachment (6 objects, only inside `RTFD` archives, section 3.3).

### 2.12 Grid and guides

`Sheets[].GridInfo` (always present, empty in 23 sheets):

| Key | Type | Seen (of 145) | Meaning / default |
|---|---|---|---|
| `GridSpacing` | real | 103: 1 x64, 5 x30, ... | Minor grid spacing in points. |
| `MajorGridSpacing` | int | 103: 4, 1, 10, 20, ... | Minor squares per major line. |
| `ShowsGrid` | "YES" | 59 | Grid visible. Default NO. |
| `SnapsToGrid` | "YES" | 80 | Default NO. |
| `GridInFront` | "YES" | 31 | Default NO. |
| `DrawMajorGrid` | "NO" | 20 | Default YES. |
| `MajorGridColor`, `MinorGridColor` | color | 76, 42 | String-component colors (section 3.2). |

Strings only: `PrintsGrid`, `GridColor`.

Guides: `VerticalGuides` (34 sheets, 1..48 values) and `HorizontalGuides` (17 sheets, 1..4 values) are arrays of reals: x positions and y positions in canvas coordinates (may be negative). Visibility and locking are the root keys `GuidesVisible`, `GuidesLocked`. Strings: `HGuideColors`, `VGuideColors`.

### 2.13 `LayoutInfo` (automatic layout)

Per sheet (134 of 145). Graphviz engine names are used.

| Key | Type | Seen | Meaning |
|---|---|---|---|
| `layoutEngine` | string | dot x122, neato x4, twopi x4, circo x4 | dot = hierarchical, neato = force-directed, twopi = radial, circo = circular (confirmed by the template names). |
| `Animate` | "NO" | 134 | |
| `AutoLayout` | int | 16, always 2 | Automatic re-layout on change; code meaning unknown. |
| `AutoStyle` | "YES" | 14 | Apply the diagram style automatically. |
| `LayoutTarget` | int | 78, always 1 | Unknown. |
| `LayoutType` | int | 9, always 0 | Unknown (not the engine: it is 0 with neato, circo and twopi too). |
| `HierarchicalOrientation` | int | 1 (0) | Direction of hierarchical layout. AppleScript `LayoutDirection` ordinals: top-to-bottom 1, left-to-right 2, bottom-to-top 3, right-to-left 4; the stored coding is unverified. |
| `dotRankSep`, `dotNodeSep` | real | 6, 5 | Hierarchical rank/object separation (inches per AppleScript). |
| `neatoLineLength`, `neatoSeparation`, `neatoOverlap` | real, real, bool | 134, 129, 3 | Force-directed parameters. |
| `twopiRankSep`, `twopiSeparation` | real | 9, 129 | Radial parameters. |
| `circoMinDist`, `circoSeparation` | real | 134, 129 | Circular parameters. |
| `LineLength` | real | 15 | |

Strings only: `IsDirected`, `PreserveSizes`, `RankInfo`, `Same`, `circoOverlap`, `twopiOverlap`. Version 4 has `ChildOrdering`. Per-graphic rank (AppleScript "rank group") was not observed.

### 2.14 `PrintInfo`

Root dict (58 files). Each value is a tagged array `[type, string]`, an `NSPrintInfo` dictionary flattened to strings:

| Key | Tag | Observed |
|---|---|---|
| `NSPaperSize` | `size` | `{611.99999904632568, 792}` x47, `{612, 792}`, `{842, 1191}`, `{595.27557277679443, 841.8897705078125}`, `{1944, 1080}` |
| `NSLeftMargin`, `NSRightMargin`, `NSTopMargin`, `NSBottomMargin` | `float` | `18` (bottom `40`/`41`), `36`, `12`, `11.9906` |
| `NSHorizonalPagination` (spelled so), `NSPrintReverseOrientation` | `coded` | Base64 of a 66-byte NSArchiver typedstream holding one `NSNumber` (value 0). Identical bytes in all 55 files. |
| `NSOrientation`, `NSPagesPerSheet`, `NSPrintAllPages`, `NSReversePageOrder` | `int` | old files only |
| `NSPaperName` | `string` | `iso-a4` or a UUID |
| `NSJobFeatures` | `coded` | typedstream `NSMutableDictionary` (old files) |
| | `none` | `["none"]` (1 file, a one-element array) |

Tags seen: `float` 232, `coded` 112, `size` 58, `int` 7, `string` 3, `none` 1. Strings add `NSScalingFactor`. Version 4 instead has a root `PageSetup` data blob (typedstream `NSPrintInfo`, 9-11 KB).

### 2.15 `WindowInfo` (view state)

Root dict (60 files); pure UI state.

| Key | Type | Observed |
|---|---|---|
| `Frame` | rect string | Window frame in screen coordinates. |
| `CurrentSheet` | int (string `"0"` in version 4) | Index of the visible canvas. |
| `VisibleRegion` | rect string | 37; visible canvas region. |
| `ZoomValues` | array of `[sheetTitle, zoom, secondValue]` | 58; one entry per sheet keyed by title, e.g. `["Canvas 1", 1.0, 1.0]`. The third number is 1.0 in the large majority of entries (also 0.5, 2.0); meaning unknown. |
| `Sidebar`, `SidebarWidth`, `Sidebar_Tab` | bool, int, int | Left sidebar. |
| `ShowInfo`, `ShowRuler` | bool | Inspector and ruler visibility. |
| `WindowInfo_InspectorTab` | array of string | e.g. `["com.omnigroup.OmniGraffle.inspectorGroup.object"]` (also `.document`, `.canvas`, `.properties`). |
| `Zoom`, `ShowStatusBar`, `ExpandedCanvases`, `ListView`, `OutlineWidth`, `RightSidebar` | | Versions 4 and 6 only. |

Strings: `WindowInfo_GalleryMode`.

---

## 3. Value encodings

### 3.1 Geometry strings

| Kind | Syntax | Examples |
|---|---|---|
| Point / size / vector | `{a, b}` | `{0, 0}`, `{611.99999904632568, 792}`, `{-0.294118, -0.264706}` |
| Rect | `{{x, y}, {w, h}}` | `{{175, 175}, {150, 150}}` |

- Separator is comma plus one space (all 5,166 `Bounds` match `\{\{n, n\}, \{n, n\}\}`).
- Numbers are shortest-round-trip-ish decimal with up to 17 significant digits (`%.17g` style: `0.10000000000000001`, `60.902299999999997`). Integers have no decimal point. Exponent notation occurs: `-1.4210854715202004e-14`. Old files use about 6 significant digits.
- No negative widths or heights were seen.
- These are the `NSStringFromPoint`/`NSStringFromRect` formats.
- Unit-space variants: `TextRelativeArea`/`TextBounds` are rects in 0..1; `UnitPoints`, shape paths and `CenterPoint` are points in -0.5..0.5; `Magnets` are points in -1..1 (section 6.2).
- Not everything geometric is a string: guides are arrays of reals; `DisplayScale` is the free-form string `"1 in = 1 in"`.

### 3.2 Colors

A color is a dictionary. 11,580 color dictionaries in the corpus, with these shapes:

| Keys | Count | Meaning |
|---|---|---|
| `r`, `g`, `b`, `space` | 6695 | RGB in a named space |
| `r`, `g`, `b`, `a`, `space` | 1392 | with alpha |
| `r`, `g`, `b` | 1581 | RGB, no space: legacy calibrated RGB (inference) |
| `r`, `g`, `b`, `a` | 8 | |
| `w`, `space` | 1245 | Gray (white level) in a named space |
| `w`, `a`, `space` | 92 | |
| `w` / `w`, `a` | 6 / 28 | Legacy gray |
| `archive`, `r`, `g`, `b` [, `a`] | 518 | NSKeyedArchiver `NSColor`, with RGB fallback |
| `c`, `m`, `y`, `k` | 15 | CMYK, no space |
| `tiff` only | 1 (not counted in the 11,580) | Pattern color: TIFF image data |

Components are 0..1 but are **not clamped**: values such as -0.18 and 1.0115 occur (extended-range conversions between spaces). `a` defaults to 1.

`space` values:

| Value | Count | Meaning |
|---|---|---|
| `srgb` | 7056 | sRGB |
| `gg22` | 1337 | Generic gray gamma 2.2 (used with `w`) |
| 40-hex-digit string | 1029 | SHA-1 of an ICC profile; look up in root `ColorProfiles` |
| `drgb` | 2 | Device RGB (inference) |
| absent | 2156 | Legacy |

`OmniAppKit` strings list the full set of space names: `gg22`, `srgb`, `drgb`, `argb`, `dcmyk`, `gcmyk`, `grgb`, and the alternative representations `archive`, `catalog` + `name` (catalog/named colors, **unobserved**), `tiff`.

**`ColorProfiles`** (root, 41 files, 1..9 entries each): `{space: <sha1 hex>, data: <ICC profile bytes>}`. `space` is exactly the SHA-1 of `data` (verified for all three distinct profiles):

| `space` | Profile | Size |
|---|---|---|
| `9eaea0911d89d63e39e95f2e2116eaec7e0bb91e` | sRGB IEC61966-2.1 | 3144 bytes |
| `031375ea2e6fd7f8c2ca30fdc720c8d7c8a37a18` | Display P3 | 548 bytes |
| `0c23c45ae9b201f35db0195c7ae905477d83da5b` | Display P3 (different bytes) | 548 bytes |

Every hash used by a color in a document has an entry in that document's table (0 misses in 60 files). The table may contain entries no color uses (34 files) and repeats (up to 9 entries per file, although only 3 distinct profiles exist in the whole corpus).

**Component number type depends on which color it is**, because two writer paths exist:

| Color key | Component type | Space carrier |
|---|---|---|
| `fill.Color`, `stroke.Color`, `shadow.Color` (versions 13+) | real | `space` (99.7%) |
| `FontInfo.Color`, `fill.GradientColor`, `fill.MiddleColor`, `stroke.GapColor`, `GridInfo.MajorGridColor`, `GridInfo.MinorGridColor` | **string** (about 6 significant digits, e.g. `"0.617347"`, `"0"`) | `space` (only `srgb`/`gg22`) or `archive`, or nothing |
| every color in versions 4 and 6 | string | none |

A reader must accept both a real and a numeric string for every component.

**`archive`** (518, all in string-component colors): an NSKeyedArchiver binary plist (1.0-3.7 KB) whose root is an `NSColor` with `NSColorSpace` = 1, `NSRGB` and `NSComponents` (ASCII component strings such as `0 0 0 0.1`), and `NSCustomColorSpace` (an `NSColorSpace` with the ICC profile embedded in `NSICC`; `NSSpaceID` 14 for sRGB x321, 12 for Display P3 x197). One instance has an extra `NSLinearExposure`. The sibling `r`/`g`/`b`/`a` strings are a lossy fallback (the P3 example has fallback 0.949754 and archived components 0.9497538301). A writer can avoid archives entirely by emitting `space`.

### 3.3 Text

Every `Text.Text` (3,545 values across all language copies) and every `Notes` (63) is a **Cocoa RTF document stored as a plist string**. No plain-string or HTML form was seen. The string is 7-bit ASCII in every case (0 strings with a raw non-ASCII character).

Example (complete value):

```
{\rtf1\ansi\ansicpg1252\cocoartf2578
\cocoatextscaling0\cocoaplatform0{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;}
{\colortbl;\red255\green255\blue255;\red83\green83\blue83;}
{\*\expandedcolortbl;;\cssrgb\c40000\c40000\c40000;}
\deftab720
\pard\pardeftab720\qr\partightenfactor0

\f0\fs86 \cf2 Garage}
```

Structure and features observed (control word: occurrences / files, over 65 files):

| Part | Details |
|---|---|
| Header | `\rtf1\ansi\ansicpg1252\cocoartfN[\cocoasubrtfM]`. `N` seen: 102, 949, 1038, 1504, 1561, 1671, 2507, 2509, 2511, 2578. One 2004 file uses `\mac\ansicpg10000`. Newer AppKit adds `\cocoatextscaling0\cocoaplatform0`. |
| Font table | `{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;...}`: family `\fnil` (3583) or `\fswiss` (180); `\fcharset` 0, 77 (Mac Roman), 128 (Shift-JIS), 129 (Hangul), 134 (GB2312), 204 (Cyrillic). The name is the **PostScript font name**. |
| Color table | `{\colortbl;\red255\green255\blue255;...}`; index 0 is the default color, so `\cf0` = default (black), `\cf1` = first listed. |
| Expanded colors | `{\*\expandedcolortbl;;\csgenericrgb\c20856\c20855\c20856;...}` in 62 files: per-entry `\csgray`, `\cssrgb`, `\csgenericrgb`, `\cspthree`, with components `\cN` in 1/100000 units and an optional 4th `\cN` alpha (`\csgray\c0\c54000`); `\cname` once (named color). An empty entry means "use the `\colortbl` value". |
| Paragraph | `\pard`, 12 default tab stops `\tx560...\tx6720`, `\pardeftab720` + document `\deftab720`, `\pardirnatural`, `\partightenfactor0`; alignment `\qc` 3218, `\qr` 48, `\ql` 44, `\qj` 18, `\qnatural` 44. |
| Line spacing | `\slleading` 562, `\sl` + `\slmult` 54/4, `\sa` 4, `\ri` 4. |
| Runs | `\fN`, `\fsN` (half-points) and `\fsmilliN`, `\cfN`, `\b` 765, `\i` 1, `\up` 1, `\expnd0\expndtw0\kerning0` 252. |
| Text shadow | `\shad\shadx0\shady37\shadr0\shado132 \shadc0` (one 2009 file). |
| Characters | `\'hh` for cp1252 bytes (`f\'fcr`); `\uc0\uN ` for other Unicode (`\uc0\u12488 ` is U+30C8); backslash + newline for a line break inside a paragraph (769 occurrences). Escaped braces and backslashes are standard RTF but do not occur in the samples. |

Not seen in any sample: lists (`\listtext`, `\ls`), hyperlink fields, underline, strikethrough or superscript in the RTF string, tables, inline `NeXTGraphic` attachments. (Underline/strikethrough *colors* and attachments do occur inside `RTFD` archives, so the RTF dialect presumably carries them too.)

Font and color of a text run therefore live in the RTF, in whatever color space the RTF color table expresses; the graphic's `FontInfo` (3.4) duplicates the first run's attributes and is the only font carrier when the text is empty.

**`Text.RTFD`** (1,098 objects): binary data starting `04 0b "streamtyped" 81 e8 03`, i.e. a classic **NSArchiver typedstream** (not NSKeyedArchiver) of an `NSAttributedString`. Classes inside: `NSAttributedString`, `NSString`, `NSDictionary`, `NSFont`, `NSColor`, `NSParagraphStyle`/`NSMutableParagraphStyle`, `NSTextTab`, `NSArray`, sometimes `NSNumber` (`NSKern`), `NSUnderlineColor`/`NSStrikethroughColor`, and in 6 objects `NSTextAttachment` + `NSFileWrapper` wrapping serialized RTFD with an embedded PDF. Sizes 300 bytes to 5 KB.

- It accompanies `Text` in 1,092 of 1,098 cases and stands alone in 6 (all with attachments, all from build 196.14).
- By writer build: present for most texts from builds 177-198 and **absent in all 210 texts written by build 204.9.0** (the two build-205.58.4 samples contain no text). Recent OmniGraffle evidently writes RTF only.
- Whether the current app prefers `RTFD` over `Text` when both are present is unknown; the string `FallbackText` suggests the RTF was once the fallback. When rewriting a file whose text changed, drop `RTFD` **(inference)**.

**`Text.alpha`**: see 2.7.

### 3.4 Fonts: `FontInfo`

Graphic-level dict (2844 shapes, 709 lines, 2 groups):

| Key | Type | Seen (shapes) | Meaning |
|---|---|---|---|
| `Font` | string | 2411 | PostScript name: `Helvetica`, `Avenir-Heavy`, `Avenir-Medium`, `Avenir-Roman`, `HelveticaNeue-Bold`, ... (29 distinct). When absent: default font (Helvetica, inference). |
| `Size` | real | 2689 | Points, 5..80. When absent: default 12 (inference; 12 is also written explicitly). |
| `Color` | color | 2829 | Text color, string-component form. `{space: "gg22", w: "0"}` (black) is the most common. |
| `NSKern` | real, or string `"0"` | 311 | Kerning. |

On a `LineGraphic` it is the font for labels subsequently attached (inference). Bold/italic are expressed only through the PostScript name (and `\b`/`\i` in RTF).

### 3.5 Booleans

Three representations coexist, fixed per key. The binary-plist sample uses exactly the same choices as XML.

| Representation | Keys |
|---|---|
| String `"YES"`/`"NO"` | Root: `GuidesLocked`, `GuidesVisible`, `LinksVisible`, `MagnetsVisible`, `NotesVisible`, `OriginVisible`, `MovementHandleVisible`, `PageBreaks`, `ReadOnly`, `SmartAlignmentGuidesActive`, `SmartDistanceGuidesActive`, `IsPalette`, `saveQuickLookFiles`. Grid: `ShowsGrid`, `SnapsToGrid`, `GridInFront`, `DrawMajorGrid`. Layout: `Animate`, `AutoStyle`. Graphic: `HFlip`, `VFlip`, `IsLocked`, `AllowConnections`, `GroupConnect`, `Wrap`. Style: `Draws`, `Beneath`. `ShouldExport`. Layers in versions 4/6. |
| Real plist boolean | Root: `UseEntirePage` and all `...Key` export flags. Sheet: `KeepToScale`, `PrintOnePage`. Layers (13+): `View`, `Print`, `Lock`, `Artboards`. Graphic: `AbsoluteRotation`, `isConnectedShape`, `AllowLabelDrop`, `AllowToConnect`, `OrthogonalBarAutomatic`. Stroke: `Legacy`, `Bezier`, `Inner`, `Outer`, `FreeHand`. `ShapeData.open`. `LayoutInfo.neatoOverlap`. `WindowInfo` flags. `HFlip` inside `ExportShapes...graphic`. |
| Mixed | `createSinglePDFKey` (bool or int 1), `AutoAdjust` (bool in version 6, int mask later). |

Most `"YES"`/`"NO"` keys are written only in their non-default state (`HFlip` only ever "YES", `Draws` only ever "NO", `Wrap` only "NO").

`FitText` is a tri-state string (`"YES"`, `"Vertical"`, `"Clip"`), not a boolean.

### 3.6 Numbers

Types are not stable across writers; accept int, real or numeric string wherever a number is expected. Observed mixtures: `Pad`/`VerticalPad` (real, int), `NSKern` (real, string), `WindowInfo.CurrentSheet` and `Zoom` (number, string), color components (real, string), `exportSizesKey[0]` (real, int), `PrintInfo` values (always strings).

### 3.7 Dates

`CreationDate` and `ModificationDate` are strings `yyyy-MM-dd HH:mm:ss Z`. No plist `<date>` value occurs anywhere in the corpus.

### 3.8 Data blobs and coded payloads

| Location | Encoding | Count | Needed to render? |
|---|---|---|---|
| `Text.RTFD` | NSArchiver typedstream, `NSAttributedString` | 1098 | No (RTF duplicate), except 6 attachment-only cases |
| color `archive` | NSKeyedArchiver bplist, `NSColor` | 518 | No (RGB fallback) |
| `ColorProfiles[].data` | Raw ICC profile | 123 | Only for exact color |
| `PrintInfo` `coded` values | Base64 **string** of an NSArchiver typedstream (`NSNumber`, `NSDictionary`) | 112 | No |
| `OutlineStyleURL` | macOS bookmark data (`book...`) | 2 | No |
| color `tiff` | TIFF image | 1 | Pattern color |
| `PageSetup` (version 4) | NSArchiver typedstream `NSPrintInfo` | 2 | No |
| `QuickLookPreview`, `QuickLookThumbnail` (version 6 flat) | PDF, TIFF | 1 each | No |

Strings indicate further coded payloads never seen: compiled AppleScript (`compiledScript`), archived notes.

---

## 4. Enumerations

### 4.1 Shapes

**Names seen in files** (31 names plus 767 references to custom names):

`Bezier` 1293, `Circle` 823, `Rectangle` 265, `SingleLine` 12, `Diamond` 11, `HorizontalTriangle` 10, `Pentagon` 10, `RoundRect` 9, `RightTriangle` 7, `VerticalTriangle` 7, `AdjustableArrow` 6, `Octagon` 4, `Hexagon` 4, `iOSAppIcon` 3, `AdjustableStar` 3, `Cloud` 3, `ParallelLines` 3, `AndGate` 2, `AdjustableWedge` 2, `Speech Bubble` 2, `Cube` 2, `Bolt` 1, `AdjustableDoubleArrow` 1, `Trapazoid` 1, `Parallelogram` 1, `NoteShape` 1, `DisplayShape` 1, `SemiCircle` 1, `Star` 1, `Cross` 1, `RoundedRectangle` 1.

Note the spellings `Trapazoid`, `Speech Bubble`, `Think Bubble`, `Lightning Bolt`, `Puzzle Piece` (with spaces). `RoundedRectangle` is not in the shape file but is a string in both frameworks (special-cased name).

**Built-in shapes defined in `shapes.graffleshapes`** (47), with picker group and default text rectangle:

| ShapeName | Group | TextBounds | Notes |
|---|---|---|---|
| Rectangle | 1 | `{{0, 0}, {1, 1}}` | |
| Circle | 2 | `{{0.1, 0.15}, {0.8, 0.7}}` | |
| RoundRect | 4 | `{{0.1, 0}, {0.8, 1}}` | |
| Diamond | 5 | `{{0.135, 0.115}, {0.75, 0.75}}` | |
| Pentagon | 5.5 | `{{0.1, 0.2}, {0.8, 0.7}}` | |
| Hexagon | 6 | `{{0.25, 0}, {0.5, 1}}` | |
| Octagon | 7 | `{{0, 0.1}, {1, 0.8}}` | |
| HorizontalTriangle | 8 | `{{0, 0.25}, {0.875, 0.5}}` | |
| VerticalTriangle | 9 | `{{0.25, 0}, {0.5, 0.6}}` | |
| RightTriangle | 10 | `{{0, 0.5}, {0.6, 0.5}}` | CenterPoint `{-0.25, 0.25}` |
| House | 13 | `{{0, 0.333}, {1, 0.666}}` | |
| Subprocess | 14 | `{{0.1, 0}, {0.8, 1}}` | FillPath |
| ParallelLines | 15 | `{{0, 0}, {1, 1}}` | open, FillPath |
| VerticalParallelLines | 15 | (none) | open, FillPath |
| Parallelogram | 16 | `{{0.2, 0}, {0.6, 1}}` | |
| Trapazoid | 17 | `{{0.07, 0.03}, {0.9, 0.9}}` | |
| SlopedRect | 18 | `{{0, 0.1}, {1, 0.9}}` | |
| Cylinder | 19 | `{{0, 0.2}, {1, 0.7}}` | FillPath |
| DisplayShape | 20 | `{{0.1, 0}, {0.8, 1}}` | |
| DocumentShape | 21 | `{{0, 0}, {1, 0.9}}` | |
| NoteShape | 22 | `{{0, 0}, {1, 1}}` | FillPath |
| iOSAppIcon | 22 | `{{0, 0}, {1, 1}}` | |
| Cloud | 23 | `{{0.15, 0.15}, {0.7, 0.7}}` | |
| Cross | 24 | `{{0, 0.333}, {1, 0.333}}` | |
| SemiCircle | 26 | `{{0.1, 0.3}, {0.8, 0.7}}` | |
| Cube | 27 | `{{0.0, 0.1}, {0.9, 0.9}}` | FillPath |
| HorizontalBrackets | 30 | `{{0, 0}, {1, 1}}` | open, FillPath |
| VerticalBrackets | 31 | `{{0, 0}, {1, 1}}` | open, FillPath |
| RoundedStack | 32 | `{{0.02, 0.02}, {0.855, 0.855}}` | FillPath |
| AndGate | 33 | `{{0, 0}, {1, 1}}` | |
| OrGate | 34 | `{{0, 0}, {1, 1}}` | |
| Heart | 35 | `{{0, 0}, {1, 1}}` | |
| Patch | 36 | `{{0.09, 0.09}, {0.82, 0.82}}` | |
| Speech Bubble | 37 | `{{0, 0}, {1, 0.8}}` | |
| Think Bubble | 37 | `{{0.15, 0.16}, {0.74, 0.32}}` | Legacy alias string: `Thought Bubble` |
| Bolt | 38 | `{{0, 0}, {1, 1}}` | |
| Sticky | 39 | `{{0.14, 0.11}, {0.72, 0.78}}` | |
| Puzzle Piece | 41 | `{{0.28, 0.28}, {0.44, 0.44}}` | |
| Delete | 42 | `{{0, 0}, {1, 1}}` | |
| SingleLine | 44 | `{{0, 0}, {1, 1}}` | FillPath |
| QuarterCircle | -1 | (none) | hidden |
| QuarterArc | -1 | `{{0.1, 0.3}, {0.8, 0.7}}` | hidden, FillPath |
| Star | -1 | `{{0.318, 0.345}, {0.363, 0.345}}` | hidden |
| VerticalArrow | -1 | `{{0.25, 0}, {0.5, 0.875}}` | hidden |
| HorizontalArrow | -1 | `{{0, 0.25}, {0.875, 0.5}}` | hidden |
| DoubleHorizontalArrow | -1 | `{{0.125, 0.25}, {0.75, 0.5}}` | hidden |
| Lightning Bolt | -1 | `{{0, 0}, {1, 1}}` | hidden |

**Procedural shapes** (code, not in the shape file): `Bezier`, `AdjustableArrow`, `AdjustableDoubleArrow`, `AdjustableStar`, `AdjustableWedge`, `AdjustableArc`, `RoundedRectangle`, `Custom`.

The exact outlines (unit-space `MOVETO`/`LINETO`/`CURVETO`/`CLOSE` elements) of all 47 are in `/Applications/OmniGraffle.app/Contents/Frameworks/GraffleShapes.framework/Versions/A/Resources/shapes.graffleshapes`, an OpenStep-style ASCII plist (`plutil -convert xml1 -o - <file>` reads it; Python's `plistlib` does not). The Legacy framework's copy differs only in lacking `IsOpenShape` on 4 shapes and one control-point value.

### 4.2 Lines

**Line type** (`Style.stroke.LineType` plus `Bezier`):

| Stored | Count (982 lines) | Meaning | Evidence |
|---|---|---|---|
| absent | 622 | Straight | `LogicalPath` only MOVETO/LINETO |
| `LineType` 1 | 238 | Curved (smooth curve through `Points`) | `LogicalPath` has CURVETO when there are 3+ points |
| `LineType` 2 | 120 | Orthogonal | always accompanied by the three `OrthogonalBar*` keys |
| `LineType` 1 + `Bezier` true | 2 | Bezier | has `ControlPoints` |

AppleScript `LineDrawingType`: straight 1, curved 2, orthogonal 3, bezier 4 (one more than the file values for the first three). Whether a file value 3 exists for Bezier is unknown; both samples use 1 + `Bezier`.

**Arrowheads** (`HeadArrow`/`TailArrow`). Seen in files: `FilledArrow` 125, `UMLInheritance` 35, `StickArrow` 30, `FilledBall` 24, `"0"` 22, `Ball` 6, `Box` 4, `FilledDoubleArrow` 4, `Arrow` 2, `FilledDiamond` 2, `FilledBox` 2, `DimensionArrow` 2, `Diamond` 2, `HalfStickArrow` 1. Values are always strings.

All 30 definitions from `shapes.graffleshapes` (`Width` = length along the line in points at scale 1 and line width 1; `OldIndex` = integer code used by old file versions, inference):

| Name | OldIndex | Filled | Width | Gap | LineGap |
|---|---|---|---|---|---|
| FilledArrow | 1 | YES | 8 | 0.5 | 1.4 |
| Arrow | 2 | | 8 | 0.5 | 1.4 |
| FilledBall | 3 | YES | 6 | 0 | 0.5 |
| Ball | 4 | | 6 | 0 | 0.5 |
| FilledDoubleArrow | 5 | YES | 16 | 0.5 | 1.4 |
| DoubleArrow | 6 | | 16 | 0.5 | 1.4 |
| FilledBox | 7 | YES | 6 | 0 | 0.5 |
| Box | 8 | | 6 | 0 | 0.5 |
| FilledDiamond | 9 | YES | 8 | 0.5 | 0.75 |
| Diamond | 10 | | 8 | 0.5 | 0.75 |
| CrowsFeet | 11 | | 0 | 0 | 0.5 |
| Fork | 12 | | 10 | 0 | 0.5 |
| StickArrow | 13 | | 8 | 0.5 | 1.4 |
| HalfStickArrow | 14 | | 8 | 0.5 | 1.4 |
| DoubleStickArrow | 15 | | 16 | 0.5 | 1.4 |
| Bar | 16 | | 10 | 0 | 0.5 |
| UMLInheritance | | | 12 | 0.5 | 1.0 |
| SharpArrow | | YES | 5 | 0.5 | 1.4 |
| SharpBackArrow | | YES | 17 | 0 | 0 |
| SharpBackCross | | YES | 20 | 0 | 0 |
| CrowBar | | | 14 | 0 | 0.5 |
| CrowBall | | | 18 | 0 | 0.5 |
| BarBall | | | 18 | 0 | 0.5 |
| DoubleBar | | | 14 | 0 | 0.5 |
| NegativeControls | | | 1 | 1 | 0.5 |
| DimensionArrow | | | 8 | 0 | 0 |
| EmptyCenterBall | | NO | 3 | | |
| FilledCenterBall | | YES | 3 | | |
| UML2Socket | | | 7 | 0.5 | 1.0 |
| NonNavigable | | | 14 | 0.5 | 1.0 |

Each has a `Path` (same element format as shapes, in points, tip at the origin, extending along +x), e.g. FilledArrow: `MOVETO {0, 0}`, `LINETO {8, 3}`, `LINETO {8, -3}`, `CLOSE`. Custom arrowheads would be stored in sheet-level `ExportLineEnds` **(strings only)**.

**Line hops**: no sample has one. Strings: stroke keys `HopLines`, `HopType`. AppleScript `LineHopType` ordinals (same order as OmniJS): 0 none, 1 round, 2 square, 3 two-side, 4 three-side, 5 ignore, 6 gap, 7 bridge, 8 round-under, 9 square-under, 10 two-side-under, 11 three-side-under. The stored coding is unverified.

**Label orientation** (`Line.RotationType`, 0 x71, 2 x1): AppleScript `LabelOrientation`: 0 horizontal, 1 vertical, 2 parallel, 3 perpendicular, 4 custom.

### 4.3 Stroke

**Dash pattern** (`Pattern`): observed 1 (30 lines + 2 shapes), 2 (6 lines + 2 shapes), 24 (47 lines). The OmniJS `StrokeDash` cases, in the order they are declared in the binary:

| Index (inference) | Case |
|---|---|
| 0 | Solid |
| 1 | Dash4on4off |
| 2 | Dash1on4off |
| 3 | Dash8on4off1on4off |
| 4 | Dash8on5off |
| 5 | Dash1on5off |
| 6 | Dash4on9off1on5off |
| 7 | Dash4on9off1on5off1on5off |
| 8 | Dash8on5off8on5off1on5off |
| 9 | Dash20on5off4on5off |
| 10 | Dash20on5off4on5off4on5off |
| 11 | Dash1on3off |
| 12 | Dash4on3off1on3off |
| 13 | Dash4on3off1on3off1on3off |
| 14 | Dash4on3off4on3off1on3off |
| 15 | Dash10on3off2on3off |
| 16 | Dash10on3off2on3off2on3off |
| 17 | Dash16on9off |
| 18 | Dash1on9off |
| 19 | Dash16on9off1on9off |
| 20 | Dash16on9off1on9off1on9off |
| 21 | Dash16on9off16on9off1on9off |
| 22 | Dash40on9off8on9off |
| 23 | Dash40on9off8on9off8on9off |
| 24 | Dash2on2off |

There are exactly 25 cases and the largest stored value is 24, which fits a 0-based index in declaration order; pattern 1 is used by the UML stencil's "Extends", "Uses" and "Lifeline" lines (dashed in UML), consistent with `Dash4on4off`. The mapping is still an inference.

**Stroke type** (OmniJS `StrokeType`: Single, Double, Freehand, Plastic, Inner, Outer) is not stored as one value but as flags: none = Single; `GapRatio` = Double; `FreeHand`; `Inner`; `Outer`; Plastic unobserved.

**Cap** 0 butt / 1 round (default) / 2 square, **Join** 0 miter / 1 round (default) / 2 bevel: inference, see 2.6.

### 4.4 Fill

| `FillType` | Count | Meaning | Evidence |
|---|---|---|---|
| absent | 2874 fill dicts that draw (plus 1011 shapes with no fill dict) | Solid | |
| 2 | 91 | Linear gradient | has `GradientAngle`, `GradientColor`; AppleScript `linear` = 2 |
| 3 | 49 | Radial gradient | has `GradientColor`, no angle; AppleScript `radial` = 3 |
| 4 | 2 | Stipple | has `StippleDensity`, `StippleWidth` |
| 7 | 48 | Marker | has `MarkerWidth`, `MarkerOverlap`, `MiddleColor` |
| 5, 6 | 0 | Unknown; candidates are Squiggle and Plastic (OmniJS `FillType`: Solid, Linear, Radial, Stipple, Marker, Squiggle, Plastic) | |

AppleScript `FillType`: none 0, solid 1, linear 2, radial 3. "No fill" is stored as `Draws` = "NO", not as a `FillType`.

### 4.5 Text

| Property | Stored | Values |
|---|---|---|
| Horizontal alignment | `Text.Align` | 0 left, (1 centre = absent), 2 right, 3 justify |
| Vertical placement | `TextPlacement` | 0 top, (1 middle = absent), 2 bottom |
| Flow | `Flow` | absent = Overflow; `Resize`; `Fills Shape`; `Clip`; `Follows Path` (unobserved) |
| Autosizing | `FitText` | absent; `YES`; `Vertical`; `Clip` |
| Wrap | `Wrap` | absent = wraps; `NO` |
| Glyph anchor | `Text.TextAlongPathGlyphAnchor` | `center`, `left` |

### 4.6 Canvas and layout

| Enumeration | Stored in | Values |
|---|---|---|
| Canvas sizing | `CanvasSizingMode` | 0 Fixed, 1 Fit, 2 Infinite |
| Layout engine | `LayoutInfo.layoutEngine` | `dot` (hierarchical), `neato` (force-directed), `twopi` (radial), `circo` (circular) |
| Hierarchical direction | `LayoutInfo.HierarchicalOrientation` | Only 0 seen. OmniJS cases: Left, Top, Right, Bottom (position of the root) |
| Shape combination | `ExportShapes[].combined.type` | 1 union, 2 intersection, 3 subtraction (inference) |
| Image sizing | `ImageSizing` (unobserved) | AppleScript: 0 manual, 1 stretched, 2 tiled |
| Magnet presets | (UI only) | "2: N, S", "2: E, W", "4: N, S, E, W", "4: NE, NW, SE, SW", "8 Magnets", "on each vertex", "1..5 magnets per side" |
| File type | root `FileType` | `auto`, `flat`, `package`, `zipped` |
| Compression | (container) | `none`, `gzip`, `bzip2` |

---

## 5. Versions

### 5.1 Markers observed

| `GraphDocumentVersion` | `ApplicationVersion` | Year | Files |
|---|---|---|---|
| 4 | absent | 2004 | 2 stencils |
| 6 | `com.omnigroup.OmniGrafflePro` 137.11 / 138.9 / 138.14 | 2009-2010 | 3 stencils |
| 8 | absent | 2026 | 1 synthetic hand-written file (not OmniGraffle output) |
| 13 | `com.omnigroup.OmniGraffle7` 177.3.0.283059 | 2017 | `ToolPresets_MaciOS.graffle` |
| 15 | `com.omnigroup.OmniGraffle7` 188.0.308840 | 2018 | `Outliner Import Template.gtemplate` |
| 16 | `com.omnigroup.OmniGraffle7[.MacAppStore]` 192.21 ... 205.58.4 | 2018-2026 | 53 statistics files, 80 including language copies |

`ApplicationVersion[1]` is the build number (205.58.4 is the installed 7.26.1), not the marketing version. The current app writes 16.

The synthetic version-8 file (`Sheets` with only `SheetTitle`, `UniqueID`, `GraphicsList`; graphics with only `Class`, `ID`, `Shape`, `Bounds`, `Style`) has the same name and drawing as the OmniGraffle-written `Concentric Circles.graffle` in the project directory, which suggests the current app opens such a minimal plist and fills in everything else on save. The two files are not byte-comparable (the saved one has two layers), so treat this as a hint that almost every key is optional on read, not as proof.

### 5.2 Schema differences by version

| Aspect | 4 | 6 | 13 | 15 | 16 |
|---|---|---|---|---|---|
| Canvas container | Canvas keys directly in the root: `GraphicsList`, `Layers`, `GridInfo`, `LayoutInfo`, `SheetTitle`, `HPages`, `VPages`, `Orientation`, `RowAlign`, ... | same as 4, plus `UniqueID`, `BackgroundGraphic`, `ActiveLayerIndex`, `CanvasOrigin`, `DisplayScale`, `AutoAdjust`, `KeepToScale`, `PrintOnePage`, `CanvasSize` | `Sheets[]` | `Sheets[]` | `Sheets[]` |
| Background | root `CanvasColor` color | `BackgroundGraphic` with `Class` `SolidGraphic`, `ID` 2 or 3 | `Class` `ShapedGraphic`, `ID` 2 | `Class` `GraffleShapes.CanvasBackgroundGraphic`, `ID` 0 | same as 15 |
| Layer flags | "YES"/"NO" | "YES"/"NO" | real bool + `Artboards` | same | same |
| Colors | string components, no space | same | reals + `space`, `ColorProfiles` | same | same |
| Line `LogicalPath` | no | no | no | no | yes (all 966 lines) |
| Line `fill`/`shadow` sub-dicts, `stroke.Legacy` | no | no | yes | yes | yes |
| `CanvasSizingMode`, `CanvasDimensionsOrigin`, `AutosizingMargin` | no | no | no | yes | yes |
| Print settings | `PageSetup` blob | `PrintInfo` | `PrintInfo` | `PrintInfo` | `PrintInfo` |
| Preview | none | `QuickLookPreview`/`QuickLookThumbnail` or `QuickLook/` dir | | | `preview.jpeg` |
| Window keys | `Zoom`, `ShowStatusBar`, `ShowRuler` | `Zoom`, `ListView`, `OutlineWidth`, `RightSidebar`, `ExpandedCanvases` | modern set | | |
| Stencil marker | `IsPalette` = "YES" | none | | | |
| `Text.RTFD` | no | 1 object | yes | yes | builds 192-198 yes, 204+ no |

The single-canvas-in-root layout of versions 4 and 6 was only seen in stencils; whether multi-canvas documents of that era used `Sheets` is not determinable from these samples (the `Sheets` key name is old: `graffle-file` handles `Sheets` and `MasterSheets`).

Graphic-level keys are remarkably stable: every graphic key in the version-4 and version-6 files also occurs in version-16 files, except `Style.image fill` and `fill.GradientCenter` (the latter is still in the current binary's key list and scripting dictionary).

**Legacy vs newer class names.** The only Swift-namespaced `Class` value is `GraffleShapes.CanvasBackgroundGraphic` (version 15+), replacing `ShapedGraphic` (13) and `SolidGraphic` (6) in the background role. All other class names are unprefixed in every version. The app ships both `GraffleShapes.framework` and `LegacyGraffleShapes.framework`; the legacy one contains the same key strings minus `GraffleShapes.CanvasBackgroundGraphic`, `TextAlongPathGlyphAnchor`, `MiddleFraction`, `CanvasSizingMode` and `GraphDocumentVersion`, i.e. it appears to be the pre-15 object model kept for converting old documents (inference). Old line labels may have used a `Labels` array on the line (`Labels`, `Label`, `LabelVisible`, `Orientation`, `FixedWidth` are in strings and `graffle-file` indexes `Labels`/`Label` for search) instead of the current separate-shape form **(unobserved)**.

---

## 6. Relationships

### 6.1 Object identity

- `ID`: integer, unique **per sheet**, including graphics nested in groups and tables (0 duplicates in 150 canvases). Not unique across sheets (11 of 60 documents reuse ids on different sheets). The OmniJS docs say graphic ids are not persistent across close/reopen, so the app may renumber on load.
- `BackgroundGraphic.ID` is 0 in versions 15+ and never collides with a graphic.
- Sheets: `UniqueID`, unique per document.
- Images: `ImageID`, document-wide.
- Layers: no id, positional.

### 6.2 Line connections and magnets

A `LineGraphic` has (982 lines):

| Key | Type | Seen | Meaning |
|---|---|---|---|
| `Points` | array of point string | all; 2..5 | Vertices in absolute canvas coordinates, tail first, head last. Stored even for connected ends. |
| `Tail`, `Head` | dict | 530, 526 | Connection of the first / last point. 526 lines have both, 4 only `Tail`, 452 neither. |
| `ControlPoints` | array of point string | 2 | Bezier handles as **offsets**: for segment i, control1 = `Points[i]` + `ControlPoints[2i]`, control2 = `Points[i+1]` + `ControlPoints[2i+1]` (verified numerically against `LogicalPath`). Length 2 x (points - 1). |
| `LogicalPath` | `{elements: [...]}` | 966 | The routed path as actually drawn (MOVETO/LINETO/CURVETO in canvas coordinates). A derived cache: orthogonal lines with 2 `Points` have up to 7 elements here. Version 16 only. |
| `OrthogonalBarAutomatic` | bool true | 120 | Orthogonal lines: middle bar positioned automatically. |
| `OrthogonalBarPosition` | real | 120: -1 x109, 12.5, 22, 23 | Manual bar position; -1 = automatic. |
| `OrthogonalBarPoint` | point string | 120 | Location of the bar. |
| `AllowLabelDrop` | bool false | 519 | Shapes dropped on the line do not become labels. |
| `AllowToConnect` | bool false | 253 | The line's own ends do not connect to things (inference). |
| `AllowConnections` | "NO" | 273 | Other lines cannot connect to this line. |

`Head`/`Tail` dictionary:

| Key | Type | Seen | Meaning |
|---|---|---|---|
| `ID` | int | all | `ID` of the target graphic on the same sheet. 0 dangling references in 1,056 connections. Targets: ShapedGraphic 981, Group 70, LineGraphic 3, TableGroup 2. A top-level line may target a graphic nested inside a group (6 cases). |
| `Info` | int | 41: 1..4 | 1-based index into the target's `Magnets` array (<= the magnet count in 40 of 41 cases; the exception targets a line, which has no magnets). Absent (or 0, per AppleScript) = no particular magnet: the line aims at the target's centre and is clipped at its outline. |
| `Position` | real | 2 (0.5) | For a connection to another **line**: fraction along that line. |

**Magnets** (`Magnets` on shapes and groups): array of point strings; 1..16 entries; most common `["{0, 1}", "{0, -1}", "{1, 0}", "{-1, 0}"]` (292). A magnet `{mx, my}` is at

    x = centreX + mx * width / 2,   y = centreY + my * height / 2

in the unrotated frame, y downward: `{0, 1}` is the bottom centre, `{1, 0}` the right centre. Verified on 37 magnet connections of unrotated shapes (endpoint offset from centre was exactly magnet/2 of the size). Values beyond +/-1 occur (up to 1.32), i.e. magnets outside the frame. Rotation applies to magnets (one rotated sample). The AppleScript dictionary describes magnets in a -0.5..0.5 square; the file uses -1..1.

**Direction convention**: `Tail` is the source, `Head` the destination (AppleScript: `source` = graphic the tail is connected to, `destination` = head).

### 6.3 Layer assignment and shared layers

- A top-level graphic's `Layer` is an index into the sheet's `Layers`; absent means 0. Written exactly when the sheet has 2+ layers.
- Children of groups carry no `Layer`; they inherit the group's.
- In all 34 multi-layer sheets `GraphicsList` is sorted by `Layer` ascending. Combined with front-to-back ordering (6.4), `Layers[0]` is the frontmost layer **(inference)**.
- Shared layers (the OmniGraffle 7 replacement for master canvases) do not occur in any sample. Strings: `AllLayers`, `Shared`, `Unique`, `Shared %d`, `layerClones`, `OGLayerClone` ("shared layer" in AppleScript), `identifierForSharedLayer:`, `Combined-Layer`. Encoding unknown.

### 6.4 Z-order

`GraphicsList` and `Group.Graphics` are ordered **front to back**: the first element is frontmost. Test: among sibling pairs where an opaque filled shape strictly contains a smaller sibling, the small one comes first in 1,837 of 1,888 pairs.

### 6.5 Line labels

A label is a normal `ShapedGraphic` (usually no `Shape`, `FitText` "YES", `Flow` "Resize", `Wrap` "NO") carrying a `Line` dict:

| Key | Type | Seen (72) | Meaning |
|---|---|---|---|
| `ID` | int | 72 | `ID` of the `LineGraphic` it labels; always resolves. |
| `Position` | real | 68: 0.0002..0.99 | Fraction along the line from the tail. Default when absent is unknown (0.5 plausible). |
| `Offset` | real | 19: -20..30.5 | Perpendicular offset in points. Default 0. |
| `RotationType` | int | 72: 0 x71, 2 x1 | Label orientation (4.2). |

The label is a sibling of its line (same parent list in all 72 cases) and appears before the line (in front of it) in 71. The line itself stores nothing about its labels. The label's `Bounds` holds its computed position.

### 6.6 Groups and subgraphs

`Group` (771):

| Key | Type | Seen | Meaning |
|---|---|---|---|
| `Graphics` | array of graphic dicts | all; 1..204 | Children, front to back. Children are full graphic dicts of any class (ShapedGraphic 3181, LineGraphic 389, Group 308, TableGroup 9). Maximum nesting depth seen: 4. |
| `ID` | int | all | |
| `Style` | dict | 704 | All three `Draws` = "NO" (placeholder). |
| `GroupConnect` | "YES" | 40 | Lines connect to the group as a whole ("connect to group only"). |
| `Magnets` | array | 11 | Group-level magnets. |
| `Rotation`, `Name`, `Notes`, `Layer`, `Scaling`, `FontInfo` | | | As for any graphic. |

A group has **no `Bounds`**; its frame is the union of its children. Membership is purely by containment; children hold no parent reference. Lines inside a group may connect to siblings, and lines outside may connect to group members.

**Subgraphs**: none in the samples. From strings and the scripting model: a subgraph is a `Group` flagged `isSubgraph`, with a background shape (AppleScript `background`), `Collapsed`, `CollapsedSize`, `Margins` (AppleScript: left/right/top/bottom margin). Encoding unknown. Strings also show `DrawMerged` on groups.

### 6.7 Tables

`TableGroup` (14 objects, 3 files, every one a single column):

| Key | Type | Seen | Meaning |
|---|---|---|---|
| `Graphics` | array | all; 1..3 | Cells (ShapedGraphics with their own absolute `Bounds`), in z-order, not grid order. |
| `GridH` | array | 8 | Row structure, top to bottom. Observed only as a list of cell ids followed by an empty array: `[63, 64, []]` for two stacked cells with ids 63 (top) and 64. |
| `GroupConnect`, `Name`, `Layer`, `Style`, `ID` | | | As for groups. |

Three single-cell tables have no `GridH` at all. With only single-column samples the general form is unknown: plausibly each entry is one row, written as a bare id when the row has one cell and as an array of ids otherwise, with a terminating empty array; or `GridH` enumerates horizontal grid lines. Strings: `GridV`, `HPositions`, `VPositions`, `RowCount`, `ColumnCount`, `TableStyle`, `TextList`, `ListOrientation`, `ConvertedFrom`.

### 6.8 Outline (parent/child) structure

There is no stored tree. The outline used by the outline sidebar and automatic layout is derived from connections: a line's `Tail` shape is the parent and its `Head` shape is the child (the diagram templates consist of exactly such a parent shape with lines to child shapes; OmniJS: "Each node represents a single shape, with the lines between shapes determining parent-child relationships"). Per-sheet `OutlineStyle`/`OutlineStyleURL` name the diagram style applied to the levels.

---

## 7. Open questions

Not determinable from these samples:

1. **Subgraphs**: how `isSubgraph`, the background shape, `Collapsed`, `CollapsedSize` and `Margins` are stored.
2. **Shared layers**: representation in `Layers` (`AllLayers`?), how one layer is shared across sheets, where its graphics live.
3. **Tables with more than one column**: full form of `GridH`, and of `GridV`, `HPositions`, `VPositions`.
4. **Images in flat and zipped files**: the root `Images` array (flat) and whether zips use `imageN.ext` entries exactly like packages. Image sizing keys (`ImageSizing`, `ManualSizeImage`, `TiledImage`, `Scale`, `ScaleY`, `Page`, `Crop`) and their defaults. Linked (non-embedded) images (`FileReference`).
5. **Actions**: every `Link` form other than `url` (script, JavaScript, jump to canvas, show/hide layers, open file, automation plug-in).
6. **Line hops**: `HopType`/`HopLines` placement and coding.
7. **`FillType` 5 and 6**, squiggle and plastic parameters, `Blend` modes, `Filter` codes, the meaning of `MiddleFraction` without `MiddleColor`, and whether `TripleBlend` is still written.
8. **Plastic stroke**: key names and values.
9. **Dash patterns**: the index-to-pattern mapping in 4.3 is inferred from declaration order; only 1, 2 and 24 are observed. Custom dash patterns, if any.
10. **Cap/Join codes** 0 and 2, and the default 1: inferred from CoreGraphics ordering, not verified visually.
11. **Shadow defaults** (`Color`, `ShadowVector`, `Fuzziness` when absent) and default `VerticalPad`, default fill and stroke colors.
12. **`stroke.Legacy`** on lines (true in a third of them) and `UseOldBezierPathLayout`.
13. **`Scaling`** (1, 3, -1) on graphics.
14. **`AutoAdjust` bit assignment**; `Orientation` codes; `BaseZoom`; `VisibleVoidKey`; third element of `ZoomValues`; `LayoutTarget`, `AutoLayout` = 2, `LayoutType`; `fileFormatKey`, `lastExportTypeKey`, `graffleDocumentFormatKey`, `saveAsFlatFileOptionKey`.
15. **Text on a path** (`Flow` = "Follows Path", `TextOnCurveLocation`), RTF lists, hyperlinks and underline/strike in RTF, and which of `Text`/`RTFD` the app prefers when both exist.
16. **Catalog/named colors** (`catalog` + `name`), `argb`, `grgb`, `dcmyk`, `gcmyk` spaces, HSB or other models.
17. **Connectable shapes** (`isConnectedShape`): where source and destination are stored.
18. **Rotation/flip composition order**, and how `Rotation` on a group combines with children's own `Rotation`.
19. **Bezier lines**: whether a `LineType` value 3 exists; whether `LogicalPath` is required or recomputed on load; whether `Points` of connected ends are recomputed on load.
20. **Open Bezier shapes**: the meaning of the trailing point in `UnitPoints` (one sample checked).
21. **Artboards** (`Layers[].Artboards` true), custom arrowheads (`ExportLineEnds`), per-guide colors, rank groups for layout, `GridCenter`, `PreferredLength`.
22. **`.gdiagramstyle`**: no sample; and bzip2-compressed or flat-binary files.
23. **Multi-canvas legacy documents** (versions before 13): whether they used `Sheets`.
24. **What the app requires on read**: minimum key set, and tolerance for unknown keys. The synthetic sample hints that very little is required, but this was not tested by opening files in OmniGraffle.

---

## Appendix A. Sample inventory

88 files were found; 60 were used for the statistics (the three sample documents counted once, from `de.lproj`; one hand-written synthetic file excluded). 80 of them are inside OmniGraffle's application bundle and 8 elsewhere.

The table that listed each file, with its path, is not kept in this repository, nor in its history: it was a listing of OmniGraffle's bundled documents, and nothing derived from them is kept here (taken out on 5 December 2026, before the repository was made public). In sum:

| | |
|---|---|
| Container | 49 packages, 31 zipped, 8 flat |
| Form of `data.plist` | 52 gzip-compressed XML, 35 XML, 1 binary |
| `GraphDocumentVersion` | 16 in 80 files; 15, 13 and 8 in one each; 6 in three; 4 in two |


## Appendix B. Key frequency tables

Computed over the 60 statistics files. A context is a dictionary position; any dictionary with a `Class` key starts a `Graphic<Class>` context regardless of nesting depth (so graphics inside groups, and `BackgroundGraphic`, are pooled by class). `objects` = number of dictionaries at that context, `n` = how many of them have the key, `files` = number of files in which the key occurs at that context. Values are listed with their counts when there are at most 10 distinct values; otherwise the number of distinct values, the numeric range and the most common values are given. Nested `combined.shapes[]` recursion inside `ExportShapes` is collapsed into one context.

### `Root` — 60 objects in 60 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `GraphDocumentVersion` | int | 60 | 60 | 16 ×53, 6 ×3, 4 ×2, 15 ×1, 13 ×1 |
| `GuidesLocked` | string | 60 | 60 | "NO" ×58, "YES" ×2 |
| `GuidesVisible` | string | 60 | 60 | "YES" ×51, "NO" ×9 |
| `ImageCounter` | int | 60 | 60 | 1 ×24, 3 ×11, 4 ×10, 2 ×7, 5 ×2, 122 ×2, 9 ×1, 62 ×1, 80 ×1, 231 ×1 |
| `LinksVisible` | string | 60 | 60 | "NO" ×58, "YES" ×2 |
| `MagnetsVisible` | string | 60 | 60 | "NO" ×50, "YES" ×10 |
| `PageBreaks` | string | 60 | 60 | "NO" ×48, "YES" ×12 |
| `ReadOnly` | string | 60 | 60 | "NO" ×59, "YES" ×1 |
| `SmartAlignmentGuidesActive` | string | 60 | 60 | "YES" ×54, "NO" ×6 |
| `SmartDistanceGuidesActive` | string | 60 | 60 | "YES" ×43, "NO" ×17 |
| `UseEntirePage` | bool | 60 | 60 | False ×59, True ×1 |
| `WindowInfo` | dict | 60 | 60 |  |
| `ApplicationVersion` | array | 58 | 58 | 16 distinct; length 2..2; e.g. ['com.omnigroup.OmniGraffle7', '195.2.0.323672'] ×16, ['com.omnigroup.OmniGraffle7.MacAppStore', '192.21'] ×13, ['com.omnigroup.OmniGraffle7', '196.0.328260'] ×7 |
| `MasterSheets` | array | 58 | 58 | [] ×58 |
| `ModificationDate` | string | 58 | 58 | 58 distinct; e.g. "2018-05-09 23:29:59 +0000" ×1, "2017-06-26 17:14:32 +0000" ×1, "2021-03-01 22:17:31 +0000" ×1 |
| `NotesVisible` | string | 58 | 58 | "NO" ×57, "YES" ×1 |
| `OriginVisible` | string | 58 | 58 | "NO" ×58 |
| `PrintInfo` | dict | 58 | 58 |  |
| `Modifier` | string | 57 | 57 | "Dan Walker" ×43, "Derek Motonaga" ×4, the owner's name ×3, "Liz Marley" ×2, "reidc" ×1, "Ryan Patrick" ×1, "Grayson West" ×1, "Joel Page" ×1, "Patrick Crowley" ×1 |
| `FileType` | string | 55 | 55 | "auto" ×47, "zipped" ×4, "flat" ×3, "package" ×1 |
| `MovementHandleVisible` | string | 55 | 55 | "NO" ×53, "YES" ×2 |
| `Sheets` | array | 55 | 55 | length 1..15 |
| `compressOnDiskKey` | bool | 46 | 46 | False ×46 |
| `copyLinkedImagesKey` | bool | 46 | 46 | False ×46 |
| `createSinglePDFKey` | bool×26/int×20 | 46 | 46 | 1 ×20, False ×13, True ×13 |
| `exportAreaKey` | int | 46 | 46 | 4 ×35, 0 ×5, 2 ×2, 1 ×2, 3 ×2 |
| `exportQualityKey` | real | 46 | 46 | 100 ×46 |
| `exportSizesKey` | array | 46 | 46 | [1.0, ''] ×27, [1, ''] ×19 |
| `fileFormatKey` | int | 46 | 46 | 2 ×25, 0 ×17, 1 ×4 |
| `htmlImageTypeKey` | int | 46 | 46 | 0 ×46 |
| `includeBackgroundGraphicKey` | bool | 46 | 46 | True ×45, False ×1 |
| `includeNonPrintingLayersKey` | bool | 46 | 46 | False ×44, True ×2 |
| `lastExportTypeKey` | int | 46 | 46 | 7 ×17, 8 ×16, 0 ×13 |
| `marginWidthKey` | real | 46 | 46 | 0 ×36, 9 ×8, 60 ×2 |
| `readOnlyKey` | bool | 46 | 46 | False ×46 |
| `resolutionForBMPKey` | real | 46 | 46 | 1 ×46 |
| `resolutionForGIFKey` | real | 46 | 46 | 1 ×46 |
| `resolutionForHTMLKey` | real | 46 | 46 | 1 ×46 |
| `resolutionForJPGKey` | real | 46 | 46 | 1 ×46 |
| `resolutionForPNGKey` | real | 46 | 46 | 1 ×44, 4.16667 ×2 |
| `resolutionForTIFFKey` | real | 46 | 46 | 1 ×43, 4.16667 ×3 |
| `resolutionUnitsKey` | int | 46 | 46 | 0 ×46 |
| `useArtboardsKey` | bool | 46 | 46 | False ×43, True ×3 |
| `useMarginKey` | bool | 46 | 46 | False ×44, True ×2 |
| `useNotesKey` | bool | 46 | 46 | False ×38, True ×8 |
| `ColorProfiles` | array | 41 | 41 | length 1..9 |
| `saveAsFlatFileOptionKey` | int | 41 | 41 | 0 ×30, 1 ×6, 3 ×5 |
| `CreationDate` | string | 40 | 40 | 24 distinct; e.g. "2016-08-08 21:11:13 +0000" ×7, "2016-08-08 21:18:22 +0000" ×5, "2017-06-05 16:11:18 +0000" ×3 |
| `Creator` | string | 40 | 40 | 11 distinct; e.g. "Grayson West" ×20, "Joel Page" ×8, "Kevin Steele" ×2 |
| `ImageLinkBack` | array | 8 | 8 | length 1..129 |
| `ImageList` | array | 8 | 8 | ['image1.icns'] ×3, ['image121.pdf', 'image11.png', 'image10.tiff'] ×1, ['image3.ai', 'image1.png'] ×1, ['image1.tiff'] ×1, ['image2.tiff', 'image1.tiff'] ×1, <array> ×1 |
| `UserInfo` | dict | 8 | 8 |  |
| `ColumnAlign` | int | 5 | 5 | 0 ×4, 1 ×1 |
| `ColumnSpacing` | real | 5 | 5 | 36 ×5 |
| `GraphicsList` | array | 5 | 5 | length 4..50 |
| `GridInfo` | dict | 5 | 5 |  |
| `HPages` | int | 5 | 5 | 1 ×5 |
| `Layers` | array | 5 | 5 | length 1..1 |
| `LayoutInfo` | dict | 5 | 5 |  |
| `Orientation` | int | 5 | 5 | 2 ×5 |
| `RowAlign` | int | 5 | 5 | 0 ×5 |
| `RowSpacing` | real | 5 | 5 | 36 ×5 |
| `SheetTitle` | string | 5 | 5 | "Canvas 1" ×4, "Page 1" ×1 |
| `VPages` | int | 5 | 5 | 1 ×5 |
| `graffleDocumentFormatKey` | int | 5 | 5 | 3 ×3, 0 ×2 |
| `ActiveLayerIndex` | int | 3 | 3 | 0 ×3 |
| `AutoAdjust` | bool | 3 | 3 | False ×3 |
| `BackgroundGraphic` | dict | 3 | 3 |  |
| `CanvasOrigin` | string | 3 | 3 | "{0, 0}" ×3 |
| `DisplayScale` | string | 3 | 3 | "1 0/72 in = 1.0000 in" ×2, "1 pt = 1 px" ×1 |
| `KeepToScale` | bool | 3 | 3 | False ×3 |
| `PrintOnePage` | bool | 3 | 3 | False ×3 |
| `UniqueID` | int | 3 | 3 | 1 ×3 |
| `saveQuickLookFiles` | string | 3 | 3 | "YES" ×2, "NO" ×1 |
| `CanvasColor` | dict | 2 | 2 |  |
| `IsPalette` | string | 2 | 2 | "YES" ×2 |
| `PageSetup` | data | 2 | 2 | <data 040b747970656473...> ×2 |
| `CanvasSize` | string | 1 | 1 | "{540, 720}" ×1 |
| `CurrentSheet` | int | 1 | 1 | 0 ×1 |
| `QuickLookPreview` | data | 1 | 1 | <data 255044462d312e33...> ×1 |
| `QuickLookThumbnail` | data | 1 | 1 | <data 4d4d002a000012e6...> ×1 |
| `previewTypeKey` | int | 1 | 1 | 0 ×1 |

### `Root.Sheets[]` — 145 objects in 55 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `ActiveLayerIndex` | int | 145 | 55 | 0 ×120, 1 ×17, 2 ×8 |
| `AutoAdjust` | int | 145 | 55 | 0 ×108, 15 ×23, 6 ×12, 1 ×1, 4 ×1 |
| `BackgroundGraphic` | dict | 145 | 55 |  |
| `BaseZoom` | int | 145 | 55 | 0 ×145 |
| `CanvasOrigin` | string | 145 | 55 | "{0, 0}" ×134, "{164, 165}" ×2, "{163, 164}" ×2, "{-5, -5}" ×1, "{-2, -2}" ×1, "{0, -2}" ×1, "{40, 115}" ×1, "{115, 40}" ×1, "{40, 134}" ×1, "{134, 40}" ×1 |
| `ColumnAlign` | int | 145 | 55 | 1 ×113, 0 ×32 |
| `ColumnSpacing` | real | 145 | 55 | 36 ×137, 15 ×3, 30 ×2, 25 ×1, 20 ×1, 10 ×1 |
| `DisplayScale` | string | 145 | 55 | "1.0 pt = 1.0 px" ×104, "1.0 pt = 1.0 pt" ×18, "3.0 pt = 1 in" ×9, "1 in = 1 in" ×6, "1.0000 cm = 1.0000 cm" ×3, "1 in = 1"" ×3, "2.0 pt = 1.0 pt" ×1, "1 in = 1.00000 in" ×1 |
| `GraphicsList` | array | 145 | 55 | <array> ×114, [] ×31 |
| `GridInfo` | dict | 145 | 55 |  |
| `HPages` | int | 145 | 55 | 1 ×69, 2 ×50, 3 ×17, 4 ×3, 6 ×3, 5 ×2, 8 ×1 |
| `KeepToScale` | bool | 145 | 55 | False ×143, True ×2 |
| `Layers` | array | 145 | 55 | length 1..3 |
| `Orientation` | int | 145 | 55 | 2 ×144, 1 ×1 |
| `PrintOnePage` | bool | 145 | 55 | False ×144, True ×1 |
| `RowAlign` | int | 145 | 55 | 1 ×116, 0 ×29 |
| `RowSpacing` | real | 145 | 55 | 36 ×138, 5 ×3, 24 ×3, 0 ×1 |
| `SheetTitle` | string | 145 | 55 | 106 distinct; e.g. "Canvas 1" ×29, "Arbeitsfläche 1" ×2, "icon_512x512" ×2 |
| `UniqueID` | int | 145 | 55 | 26 distinct; range 1..118; e.g. 1 ×47, 2 ×16, 4 ×11 |
| `VPages` | int | 145 | 55 | 1 ×99, 2 ×35, 3 ×5, 5 ×2, 4 ×2, 8 ×1, 6 ×1 |
| `VisibleVoidKey` | real | 145 | 55 | 1 ×145 |
| `AutosizingMargin` | int | 140 | 54 | 0 ×69, 20 ×25, 1 ×15, 100 ×12, 13 ×5, 72 ×4, 30 ×4, 50 ×3, 10 ×2, 5 ×1 |
| `CanvasDimensionsOrigin` | string | 140 | 54 | 22 distinct; e.g. "{0, 0}" ×110, "{0, 13}" ×4, "{-1, -1}" ×4 |
| `CanvasSizingMode` | int | 140 | 54 | 0 ×107, 2 ×22, 1 ×11 |
| `CanvasSize` | string | 134 | 49 | 100 distinct; e.g. "{262, 262.5}" ×10, "{512, 512}" ×5, "{32, 32}" ×5 |
| `LayoutInfo` | dict | 134 | 52 |  |
| `ExportShapes` | array | 47 | 14 | length 1..148 |
| `VerticalGuides` | array | 34 | 12 | 17 distinct; length 1..48; e.g. <array> ×15, [40.0, 360.0] ×2, [164.0, 932.0] ×2 |
| `OutlineStyle` | string | 18 | 18 | "Brainstorming/Circles" ×7, "Basic" ×5, "Mind Map.gtemplate" ×1, "Brainstorming/Clouds" ×1, "Brainstorming/Lines" ×1, "A3.gtemplate" ×1, "A4.gtemplate" ×1, "Blank.gtemplate" ×1 |
| `HorizontalGuides` | array | 17 | 7 | 14 distinct; length 1..4; e.g. [40.0, 360.0] ×2, [165.0, 1189.0] ×2, [164.0, 932.0] ×2 |
| `UserInfo` | dict | 6 | 6 |  |
| `OutlineStyleURL` | data | 2 | 2 | <data 626f6f6be4020000...> ×1, <data 626f6f6b9c040000...> ×1 |

### `Root.CanvasColor` — 2 objects in 2 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `w` | string | 2 | 2 | "1" ×2 |

### `Root.ColorProfiles[]` — 123 objects in 41 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `data` | data | 123 | 41 | <data 000002246170706c...> ×63, <data 00000c484c696e6f...> ×60 |
| `space` | string | 123 | 41 | "9eaea0911d89d63e39e95f2e2116eaec7e0bb91e" ×60, "031375ea2e6fd7f8c2ca30fdc720c8d7c8a37a18" ×57, "0c23c45ae9b201f35db0195c7ae905477d83da5b" ×6 |

### `Root.GridInfo` — 5 objects in 5 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `MinorGridColor` | dict | 4 | 4 |  |
| `SnapsToGrid` | string | 3 | 3 | "YES" ×3 |

### `Root.GridInfo.MinorGridColor` — 4 objects in 4 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `a` | string | 4 | 4 | "0.3" ×4 |
| `w` | string | 4 | 4 | "0.666667" ×4 |

### `Root.Layers[]` — 5 objects in 5 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Lock` | string | 5 | 5 | "NO" ×5 |
| `Name` | string | 5 | 5 | "Layer 1" ×5 |
| `Print` | string | 5 | 5 | "YES" ×5 |
| `View` | string | 5 | 5 | "YES" ×5 |

### `Root.LayoutInfo` — 5 objects in 5 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Animate` | string | 3 | 3 | "NO" ×3 |
| `circoMinDist` | real | 3 | 3 | 18 ×3 |
| `circoSeparation` | real | 3 | 3 | 0 ×3 |
| `layoutEngine` | string | 3 | 3 | "dot" ×2, "neato" ×1 |
| `neatoSeparation` | real | 3 | 3 | 0 ×3 |
| `twopiSeparation` | real | 3 | 3 | 0 ×3 |
| `ChildOrdering` | int | 2 | 2 | 0 ×2 |
| `LayoutType` | int | 1 | 1 | 0 ×1 |

### `Root.PrintInfo` — 58 objects in 58 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `NSBottomMargin` | array | 58 | 58 | ['float', '40'] ×32, ['float', '41'] ×21, ['float', '36'] ×3, ['float', '11.9906'] ×1, ['float', '12'] ×1 |
| `NSLeftMargin` | array | 58 | 58 | ['float', '18'] ×53, ['float', '36'] ×3, ['float', '11.9906'] ×1, ['float', '12'] ×1 |
| `NSPaperSize` | array | 58 | 58 | ['size', '{611.99999904632568, 792}'] ×47, ['size', '{612, 792}'] ×4, ['size', '{611.99997711181641, 792}'] ×3, ['size', '{611.99997901916504, 792}'] ×1, ['size', '{842, 1191}'] ×1, ['size', '{595.27557277679443, 841.8897705078125}'] ×1, ['size', '{1944, 1080}'] ×1 |
| `NSRightMargin` | array | 58 | 58 | ['float', '18'] ×53, ['float', '36'] ×3, ['float', '11.9906'] ×1, ['float', '12'] ×1 |
| `NSTopMargin` | array | 58 | 58 | ['float', '18'] ×53, ['float', '36'] ×3, ['float', '11.9906'] ×1, ['float', '12'] ×1 |
| `NSPrintReverseOrientation` | array | 56 | 56 | ['coded', 'BAtzdHJlYW10eXBlZIHoA4QBQISEhAhOU051bWJlcgCEhAdOU ×55, ['none'] ×1 |
| `NSHorizonalPagination` | array | 55 | 55 | ['coded', 'BAtzdHJlYW10eXBlZIHoA4QBQISEhAhOU051bWJlcgCEhAdOU ×55 |
| `NSPaperName` | array | 3 | 3 | ['string', '10FBB803-4F57-4EFC-A9F4-1D32EDDD62B4'] ×1, ['string', 'iso-a4'] ×1, ['string', '4BABC5E3-CFB2-4F19-BF2A-BAD68DEA7A5A'] ×1 |
| `NSJobFeatures` | array | 2 | 2 | ['coded', 'BAtzdHJlYW10eXBlZIHoA4QBQISEhBNOU011dGFibGVEaWN0a ×2 |
| `NSPagesPerSheet` | array | 2 | 2 | ['int', '1'] ×2 |
| `NSPrintAllPages` | array | 2 | 2 | ['int', '0'] ×2 |
| `NSReversePageOrder` | array | 2 | 2 | ['int', '0'] ×2 |
| `NSOrientation` | array | 1 | 1 | ['int', '1'] ×1 |

### `Root.UserInfo` — 8 objects in 8 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `kMDItemDescription` | string | 8 | 8 | "A collection of Accent Colors and Monoton..." ×1, "Flowers for gardening or landscape design." ×1, "Furniture, plants, and architectural elem..." ×1, "Units for planning a square foot garden.\n..." ×1, "A stencil of watchOS buttons, text styles..." ×1, "Hundreds of open source icons made for Go..." ×1, "Generic phone, tablet, watch, and desktop..." ×1, "macOS windows, toolbars, text fields, pop..." ×1 |
| `kMDItemSubject` | string | 8 | 8 | "Solarized Color Palette" ×1, "Flowers" ×1, "Modern Landscape" ×1, "Square Foot Gardening" ×1, "Apple watchOS Suite" ×1, "Google Material Design Icons" ×1, "Hardware" ×1, "macOS UI Elements" ×1 |

### `Root.WindowInfo` — 60 objects in 60 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Frame` | string | 60 | 60 | 37 distinct; e.g. "{{65, 0}, {1615, 1027}}" ×12, "{{69, 0}, {1611, 1027}}" ×8, "{{73, 47}, {1607, 980}}" ×4 |
| `CurrentSheet` | int×57/string×2 | 59 | 59 | 0 ×55, "0" ×2, 9 ×1, 1 ×1 |
| `Sidebar` | bool | 58 | 58 | True ×55, False ×3 |
| `SidebarWidth` | int | 58 | 58 | 14 distinct; range 138..411; e.g. 244 ×36, 359 ×4, 138 ×3 |
| `ZoomValues` | array | 58 | 58 | length 1..15 |
| `ShowInfo` | bool | 55 | 55 | True ×51, False ×4 |
| `Sidebar_Tab` | int | 55 | 55 | 0 ×40, 2 ×14, 3 ×1 |
| `WindowInfo_InspectorTab` | array | 53 | 53 | ['com.omnigroup.OmniGraffle.inspectorGroup.object'] ×46, ['com.omnigroup.OmniGraffle.inspectorGroup.document'] ×3, ['com.omnigroup.OmniGraffle.inspectorGroup.canvas'] ×2, ['com.omnigroup.OmniGraffle.inspectorGroup.properties'] ×2 |
| `ShowRuler` | bool | 44 | 44 | True ×42, False ×2 |
| `VisibleRegion` | string | 37 | 37 | 36 distinct; e.g. "{{-68, -94}, {1061, 870}}" ×2, "{{0, 0}, {906, 658}}" ×1, "{{0, 0}, {973.33333333333337, 925.3333333..." ×1 |
| `Zoom` | real×3/string×2 | 5 | 5 | 1 ×3, "1" ×2 |
| `ExpandedCanvases` | array | 3 | 3 | [] ×3 |
| `ListView` | bool | 3 | 3 | False ×3 |
| `OutlineWidth` | int | 3 | 3 | 142 ×3 |
| `RightSidebar` | bool | 3 | 3 | False ×3 |
| `ShowStatusBar` | bool | 2 | 2 | True ×2 |

### `Root.Sheets[].GridInfo` — 145 objects in 55 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `GridSpacing` | real | 103 | 31 | 1 ×64, 5 ×30, 3 ×3, 10 ×2, 0.5 ×2, 2.83465 ×2 |
| `MajorGridSpacing` | int | 103 | 31 | 4 ×31, 1 ×29, 10 ×26, 20 ×13, 7 ×2, 88 ×1, 5 ×1 |
| `SnapsToGrid` | string | 80 | 19 | "YES" ×80 |
| `MajorGridColor` | dict | 76 | 20 |  |
| `ShowsGrid` | string | 59 | 12 | "YES" ×59 |
| `MinorGridColor` | dict | 42 | 14 |  |
| `GridInFront` | string | 31 | 8 | "YES" ×31 |
| `DrawMajorGrid` | string | 20 | 7 | "NO" ×20 |

### `Root.Sheets[].GridInfo.MajorGridColor` — 76 objects in 20 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `a` | string | 76 | 20 | "0.1" ×31, "0" ×28, "0.3" ×12, "0.15" ×4, "0.284741" ×1 |
| `b` | string | 46 | 16 | "0" ×34, "0.97825" ×12 |
| `g` | string | 46 | 16 | "0" ×34, "0.978262" ×12 |
| `r` | string | 46 | 16 | "0" ×34, "0.978239" ×12 |
| `space` | string | 45 | 10 | "gg22" ×30, "srgb" ×15 |
| `archive` | data | 31 | 11 | <data 62706c6973743030...> ×31 |
| `w` | string | 30 | 5 | "1" ×29, "0.572307" ×1 |

### `Root.Sheets[].GridInfo.MinorGridColor` — 42 objects in 14 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `a` | string | 42 | 14 | "0.3" ×41, "0.18" ×1 |
| `space` | string | 40 | 13 | "gg22" ×40 |
| `w` | string | 40 | 13 | "0.723367" ×39, "1" ×1 |
| `archive` | data | 2 | 1 | <data 62706c6973743030...> ×2 |
| `b` | string | 2 | 1 | "0.723372" ×2 |
| `g` | string | 2 | 1 | "0.723381" ×2 |
| `r` | string | 2 | 1 | "0.723364" ×2 |

### `Root.Sheets[].Layers[]` — 201 objects in 55 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Artboards` | bool | 201 | 55 | False ×201 |
| `Lock` | bool | 201 | 55 | False ×169, True ×32 |
| `Name` | string | 201 | 55 | 58 distinct; e.g. "Layer 1" ×93, "Labels" ×13, "Corners" ×10 |
| `Print` | bool | 201 | 55 | True ×180, False ×21 |
| `View` | bool | 201 | 55 | True ×201 |

### `Root.Sheets[].LayoutInfo` — 134 objects in 52 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Animate` | string | 134 | 52 | "NO" ×134 |
| `circoMinDist` | real | 134 | 52 | 18 ×124, 1 ×5, 0 ×2, 85.2883 ×1, 27.2129 ×1, 9.86133 ×1 |
| `layoutEngine` | string | 134 | 52 | "dot" ×122, "neato" ×4, "twopi" ×4, "circo" ×4 |
| `neatoLineLength` | real | 134 | 52 | 0.2 ×127, 0 ×2, 2.75372 ×1, 1 ×1, 1.58774 ×1, 0.531769 ×1, 0.721366 ×1 |
| `circoSeparation` | real | 129 | 50 | 0 ×129 |
| `neatoSeparation` | real | 129 | 50 | 0 ×126, 0.584397 ×1, 0.12841 ×1, 0.313526 ×1 |
| `twopiSeparation` | real | 129 | 50 | 0 ×129 |
| `LayoutTarget` | int | 78 | 32 | 1 ×78 |
| `AutoLayout` | int | 16 | 16 | 2 ×16 |
| `LineLength` | real | 15 | 15 | 0.1 ×9, 0.464384 ×5, 1.17214 ×1 |
| `AutoStyle` | string | 14 | 14 | "YES" ×14 |
| `LayoutType` | int | 9 | 9 | 0 ×9 |
| `twopiRankSep` | real | 9 | 9 | 143.443 ×5, 200 ×2, 127.785 ×1, 166.306 ×1 |
| `dotRankSep` | real | 6 | 6 | 1.38889 ×2, 0.694444 ×1, 0.666667 ×1, 2.08333 ×1, 0.555556 ×1 |
| `dotNodeSep` | real | 5 | 5 | 0.555556 ×2, 0.694444 ×1, 0.833333 ×1, 1.38889 ×1 |
| `neatoOverlap` | bool | 3 | 3 | False ×3 |
| `HierarchicalOrientation` | int | 1 | 1 | 0 ×1 |

### `Root.Sheets[].UserInfo` — 6 objects in 6 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `kMDItemDescription` | string | 6 | 6 | "Flowers for gardening or landscape design." ×1, "Furniture, plants, and architectural elem..." ×1, "Units for planning a square foot garden.\n..." ×1, "A stencil of watchOS buttons, text styles..." ×1, "Hundreds of open source icons made for Go..." ×1, "Generic phone, tablet, watch, and desktop..." ×1 |
| `kMDItemSubject` | string | 6 | 6 | "Flowers" ×1, "Modern Landscape" ×1, "Square Foot Gardening" ×1, "Apple watchOS Suite" ×1, "Google Material Design Icons" ×1, "UX Kits Hardware" ×1 |

### `Graphic<GraffleShapes.CanvasBackgroundGraphic>` — 140 objects in 54 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Bounds` | string | 140 | 54 | 104 distinct; e.g. "{{0, 0}, {262, 262.5}}" ×10, "{{0, 0}, {512, 512}}" ×5, "{{0, 0}, {32, 32}}" ×5 |
| `Class` | string | 140 | 54 | "GraffleShapes.CanvasBackgroundGraphic" ×140 |
| `ID` | int | 140 | 54 | 0 ×140 |
| `Style` | dict | 140 | 54 |  |
| `Text` | dict | 111 | 40 |  |
| `TextRelativeArea` | string | 14 | 14 | "{{0, 0}, {1, 1}}" ×14 |

### `Graphic<GraffleShapes.CanvasBackgroundGraphic>.Style` — 140 objects in 54 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `shadow` | dict | 140 | 54 |  |
| `stroke` | dict | 140 | 54 |  |
| `fill` | dict | 16 | 14 |  |

### `Graphic<GraffleShapes.CanvasBackgroundGraphic>.Style.fill` — 16 objects in 14 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Color` | dict | 14 | 13 |  |
| `MiddleFraction` | real | 9 | 9 | 0.0651042 ×8, 0.457446 ×1 |

### `Graphic<GraffleShapes.CanvasBackgroundGraphic>.Style.fill.Color` — 14 objects in 13 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `space` | string | 14 | 13 | "031375ea2e6fd7f8c2ca30fdc720c8d7c8a37a18" ×8, "srgb" ×5, "gg22" ×1 |
| `b` | real | 13 | 12 | 11 distinct; range 0..1.00001; e.g. 1 ×3, 1.00001 ×1, 0.890196 ×1 |
| `g` | real | 13 | 12 | 12 distinct; range 0..1.00002; e.g. 1 ×2, 1.00002 ×1, 0.964706 ×1 |
| `r` | real | 13 | 12 | 11 distinct; range 0..1; e.g. 0 ×2, 1 ×2, 0.999996 ×1 |
| `w` | real | 1 | 1 | 1 ×1 |

### `Graphic<GraffleShapes.CanvasBackgroundGraphic>.Style.shadow` — 140 objects in 54 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 140 | 54 | "NO" ×140 |

### `Graphic<GraffleShapes.CanvasBackgroundGraphic>.Style.stroke` — 140 objects in 54 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 140 | 54 | "NO" ×140 |

### `Graphic<GraffleShapes.CanvasBackgroundGraphic>.Text` — 111 objects in 40 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `TextAlongPathGlyphAnchor` | string | 111 | 40 | "center" ×111 |

### `Graphic<Group>` — 771 objects in 23 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Class` | string | 771 | 23 | "Group" ×771 |
| `Graphics` | array | 771 | 23 | length 1..204 |
| `ID` | int | 771 | 23 | 570 distinct; range 1..115468; e.g. 32 ×8, 31 ×5, 42 ×5 |
| `Style` | dict | 704 | 20 |  |
| `Name` | string | 385 | 15 | 292 distinct; e.g. "card 4" ×6, "smoke co detector" ×5, "card 1" ×5 |
| `Layer` | int | 243 | 9 | 1 ×177, 0 ×63, 2 ×3 |
| `Scaling` | int | 103 | 8 | -1 ×72, 3 ×16, 1 ×15 |
| `GroupConnect` | string | 40 | 3 | "YES" ×40 |
| `Rotation` | real | 16 | 3 | 270 ×6, 90 ×4, 180 ×4, 45 ×1, 135 ×1 |
| `Notes` | string | 13 | 1 | "{\rtf1\ansi\ansicpg1252\cocoartf2507\n\coc..." ×13 |
| `Magnets` | array | 11 | 3 | ['{0, 1}', '{0, -1}', '{1, 0}', '{-1, 0}'] ×6, ['{0, 1}', '{0, -1}'] ×5 |
| `FontInfo` | dict | 2 | 1 |  |

### `Graphic<Group>.FontInfo` — 2 objects in 1 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Color` | dict | 2 | 1 |  |
| `Size` | real | 2 | 1 | 24 ×2 |

### `Graphic<Group>.FontInfo.Color` — 2 objects in 1 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `space` | string | 2 | 1 | "gg22" ×2 |
| `w` | string | 2 | 1 | "0" ×2 |

### `Graphic<Group>.Style` — 704 objects in 20 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `fill` | dict | 704 | 20 |  |
| `shadow` | dict | 704 | 20 |  |
| `stroke` | dict | 704 | 20 |  |

### `Graphic<Group>.Style.fill` — 704 objects in 20 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 704 | 20 | "NO" ×704 |

### `Graphic<Group>.Style.shadow` — 704 objects in 20 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 704 | 20 | "NO" ×704 |

### `Graphic<Group>.Style.stroke` — 704 objects in 20 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 704 | 20 | "NO" ×704 |

### `Graphic<LineGraphic>` — 982 objects in 38 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Class` | string | 982 | 38 | "LineGraphic" ×982 |
| `ID` | int | 982 | 38 | 463 distinct; range 3..116209; e.g. 38 ×16, 37 ×15, 39 ×14 |
| `Points` | array | 982 | 38 | 938 distinct; length 2..5; e.g. <array> ×9, ['{149.69999955594497, 423.21335446089483}', '{144.699999555 ×2, ['{118.19999955594503, 423.71335446089483}', '{123.199999555 ×2 |
| `Style` | dict | 982 | 38 |  |
| `LogicalPath` | dict | 966 | 34 |  |
| `FontInfo` | dict | 709 | 25 |  |
| `Tail` | dict | 530 | 24 |  |
| `Head` | dict | 526 | 24 |  |
| `AllowLabelDrop` | bool | 519 | 17 | False ×519 |
| `AllowConnections` | string | 273 | 8 | "NO" ×273 |
| `AllowToConnect` | bool | 253 | 8 | False ×253 |
| `OrthogonalBarAutomatic` | bool | 120 | 8 | True ×120 |
| `OrthogonalBarPoint` | string | 120 | 8 | 78 distinct; e.g. "{2740, 564.04999999999995}" ×4, "{1780, 564.04999999999995}" ×4, "{820, 280}" ×4 |
| `OrthogonalBarPosition` | real | 120 | 8 | -1 ×109, 12.5 ×4, 22 ×4, 23 ×3 |
| `Scaling` | int | 83 | 2 | 1 ×80, 3 ×3 |
| `Layer` | int | 65 | 5 | 0 ×38, 1 ×26, 2 ×1 |
| `Rotation` | real | 50 | 2 | 270 ×22, 180 ×19, 90 ×5, 45 ×3, 135 ×1 |
| `Name` | string | 41 | 5 | 27 distinct; e.g. "Transition" ×5, "divider" ×4, "wall 5'" ×3 |
| `ControlPoints` | array | 2 | 2 | ['{0, 0}', '{13, 77.3203125}', '{-13.000000000001194, -77.32 ×1, <array> ×1 |

### `Graphic<LineGraphic>.FontInfo` — 709 objects in 25 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Size` | real | 709 | 25 | 12 ×582, 14 ×106, 13 ×21 |
| `Color` | dict | 701 | 24 |  |
| `Font` | string | 689 | 25 | "Helvetica" ×582, "AGaramondPro-Italic" ×106, "Avenir-Roman" ×1 |

### `Graphic<LineGraphic>.FontInfo.Color` — 701 objects in 24 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `space` | string | 700 | 24 | "gg22" ×700 |
| `w` | string | 700 | 24 | "0" ×700 |
| `b` | string | 1 | 1 | "0.266667" ×1 |
| `g` | string | 1 | 1 | "0.262745" ×1 |
| `r` | string | 1 | 1 | "0.25098" ×1 |

### `Graphic<LineGraphic>.Head` — 526 objects in 24 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `ID` | int | 526 | 24 | 335 distinct; range 3..116203; e.g. 194 ×22, 45 ×10, 218 ×7 |
| `Info` | int | 17 | 5 | 2 ×11, 3 ×4, 4 ×2 |
| `Position` | real | 1 | 1 | 0.5 ×1 |

### `Graphic<LineGraphic>.LogicalPath` — 966 objects in 34 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `elements` | array | 966 | 34 | length 2..11 |

### `Graphic<LineGraphic>.LogicalPath.elements[]` — 2271 objects in 34 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `element` | string | 2271 | 34 | "LINETO" ×1168, "MOVETO" ×966, "CURVETO" ×137 |
| `point` | string | 2271 | 34 | 1691 distinct; e.g. "{1257.3615000000009, 372}" ×21, "{674.20472678847193, 868.37795689669179}" ×15, "{1314.5, 2521.5}" ×13 |
| `control1` | string | 137 | 5 | 122 distinct; e.g. "{674.20472678847193, 868.37795689669179}" ×3, "{579.69360084077482, 256.11404453232967}" ×3, "{905.98794361770058, 535.36220937314931}" ×3 |
| `control2` | string | 137 | 5 | 118 distinct; e.g. "{674.20472678847193, 868.37795689669179}" ×10, "{1522.4884567364516, 797.49607108080465}" ×2, "{1165.3580247111622, 167.56274006746327}" ×2 |

### `Graphic<LineGraphic>.Style` — 982 objects in 38 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `stroke` | dict | 982 | 38 |  |
| `fill` | dict | 975 | 36 |  |
| `shadow` | dict | 975 | 36 |  |

### `Graphic<LineGraphic>.Style.fill` — 975 objects in 36 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 975 | 36 | "NO" ×975 |

### `Graphic<LineGraphic>.Style.shadow` — 975 objects in 36 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 971 | 36 | "NO" ×971 |
| `Color` | dict | 52 | 4 |  |
| `Fuzziness` | real | 52 | 4 | 0 ×48, 1 ×4 |
| `ShadowVector` | string | 47 | 2 | "{3, 3}" ×47 |

### `Graphic<LineGraphic>.Style.shadow.Color` — 52 objects in 4 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `b` | real | 52 | 4 | 0 ×47, 0.788996 ×4, 0.569819 ×1 |
| `g` | real | 52 | 4 | 0 ×47, 0.539996 ×4, 0.569827 ×1 |
| `r` | real | 52 | 4 | 0 ×47, 0.373571 ×4, 0.569813 ×1 |
| `space` | string | 52 | 4 | "srgb" ×52 |
| `a` | real | 48 | 3 | 0.150557 ×47, 0.25 ×1 |

### `Graphic<LineGraphic>.Style.stroke` — 982 objects in 38 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Legacy` | bool | 975 | 36 | False ×649, True ×326 |
| `Color` | dict | 915 | 34 |  |
| `Width` | real | 785 | 30 | 2 ×450, 3 ×107, 0.25 ×56, 10 ×54, 6 ×42, 4 ×29, 5 ×21, 0.125 ×16, 0.28125 ×9, 8 ×1 |
| `Cap` | int | 454 | 20 | 2 ×313, 0 ×141 |
| `Join` | int | 442 | 20 | 0 ×306, 2 ×136 |
| `LineType` | int | 360 | 27 | 1 ×240, 2 ×120 |
| `HeadArrow` | string | 185 | 17 | 13 distinct; e.g. "FilledArrow" ×119, "UMLInheritance" ×22, "StickArrow" ×21 |
| `TailScale` | real | 99 | 10 | 0.6 ×45, 1.25 ×30, 1.2 ×14, 1.5 ×7, 0.5 ×2, 0.8 ×1 |
| `HeadScale` | real | 91 | 10 | 0.6 ×45, 1.25 ×30, 1.5 ×7, 1.2 ×6, 0.5 ×2, 0.8 ×1 |
| `Pattern` | int | 83 | 8 | 24 ×47, 1 ×30, 2 ×6 |
| `TailArrow` | string | 76 | 11 | 14 distinct; e.g. "FilledBall" ×21, "0" ×14, "UMLInheritance" ×13 |
| `FreeHand` | bool | 34 | 2 | True ×34 |
| `CornerRadius` | real | 12 | 1 | 42 ×8, 50 ×4 |
| `Bezier` | bool | 2 | 2 | True ×2 |

### `Graphic<LineGraphic>.Style.stroke.Color` — 915 objects in 34 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `space` | string | 915 | 34 | "srgb" ×715, "031375ea2e6fd7f8c2ca30fdc720c8d7c8a37a18" ×193, "0c23c45ae9b201f35db0195c7ae905477d83da5b" ×3, "9eaea0911d89d63e39e95f2e2116eaec7e0bb91e" ×2, "gg22" ×2 |
| `b` | real | 913 | 34 | 53 distinct; range 0..1.00123; e.g. 0 ×148, 0.437393 ×106, 0.152941 ×73 |
| `g` | real | 913 | 34 | 63 distinct; range 0..1.00002; e.g. 0 ×148, 0.437393 ×106, 0.109804 ×73 |
| `r` | real | 913 | 34 | 59 distinct; range -0.0734185..1.01044; e.g. 0 ×161, 0.437393 ×106, 0.101961 ×73 |
| `a` | real | 124 | 3 | 0.2 ×94, 0.748918 ×30 |
| `w` | real | 2 | 1 | 1 ×2 |

### `Graphic<LineGraphic>.Tail` — 530 objects in 24 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `ID` | int | 530 | 24 | 177 distinct; range 2..116204; e.g. 127 ×38, 6 ×16, 162 ×15 |
| `Info` | int | 24 | 7 | 1 ×12, 4 ×6, 2 ×3, 3 ×3 |
| `Position` | real | 1 | 1 | 0.5 ×1 |

### `Graphic<ShapedGraphic>` — 5171 objects in 57 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Bounds` | string | 5171 | 57 | 4794 distinct; e.g. "{{20, 20}, {50, 50}}" ×10, "{{106, 20}, {50, 50}}" ×10, "{{192, 20}, {50, 50}}" ×10 |
| `Class` | string | 5171 | 57 | "ShapedGraphic" ×5171 |
| `ID` | int | 5171 | 57 | 1536 distinct; range 1..116205; e.g. 4 ×33, 5 ×32, 6 ×32 |
| `Style` | dict | 5167 | 56 |  |
| `Text` | dict | 3270 | 51 |  |
| `Shape` | string | 3258 | 42 | 732 distinct; e.g. "Bezier" ×1293, "Circle" ×823, "Rectangle" ×265 |
| `FontInfo` | dict | 2844 | 45 |  |
| `Name` | string | 1601 | 19 | 961 distinct; e.g. "Class" ×170, "shape" ×96, "table 60x30"" ×55 |
| `ShapeData` | dict | 1305 | 23 |  |
| `Flow` | string | 947 | 24 | "Resize" ×862, "Fills Shape" ×82, "Clip" ×3 |
| `FitText` | string | 865 | 24 | "Vertical" ×470, "YES" ×392, "Clip" ×3 |
| `Scaling` | int | 694 | 13 | 1 ×594, 3 ×100 |
| `TextRelativeArea` | string | 620 | 27 | 11 distinct; e.g. "{{0.10000000000000001, 0.1499999999999999..." ×320, "{{0, 0}, {1, 1}}" ×239, "{{0.14999999999999999, 0.1499999999999999..." ×25 |
| `Magnets` | array | 517 | 21 | 12 distinct; length 1..16; e.g. ['{0, 1}', '{0, -1}', '{1, 0}', '{-1, 0}'] ×286, ['{0, 1}', '{0, -1}'] ×130, <array> ×54 |
| `TextPlacement` | int | 510 | 10 | 0 ×453, 2 ×57 |
| `Wrap` | string | 422 | 16 | "NO" ×422 |
| `Layer` | int | 415 | 11 | 0 ×283, 1 ×129, 2 ×3 |
| `ImageID` | int | 164 | 8 | 134 distinct; range 1..230; e.g. 66 ×8, 1 ×7, 10 ×3 |
| `Rotation` | real | 122 | 18 | 23 distinct; range 0.150604..359.925; e.g. 90 ×31, 270 ×15, 180 ×13 |
| `Line` | dict | 72 | 7 |  |
| `AllowConnections` | string | 41 | 6 | "NO" ×41 |
| `AbsoluteRotation` | bool | 38 | 4 | True ×38 |
| `UserInfo` | dict | 24 | 1 |  |
| `Notes` | string | 14 | 2 | "{\rtf1\ansi\ansicpg1252\cocoartf1671\coco..." ×10, "{\rtf1\ansi\ansicpg1252\cocoartf2578\n\coc..." ×4 |
| `TextRotation` | real | 14 | 3 | 90 ×6, 91 ×5, 270 ×3 |
| `VFlip` | string | 12 | 7 | "YES" ×12 |
| `HFlip` | string | 10 | 5 | "YES" ×10 |
| `Opacity` | real | 8 | 2 | 0.9 ×6, 0.667164 ×1, 0.5 ×1 |
| `isConnectedShape` | bool | 8 | 1 | True ×8 |
| `Link` | dict | 3 | 2 |  |
| `IsLocked` | string | 2 | 2 | "YES" ×2 |

### `Graphic<ShapedGraphic>.FontInfo` — 2844 objects in 45 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Color` | dict | 2829 | 45 |  |
| `Size` | real | 2689 | 43 | 31 distinct; range 5..80; e.g. 12 ×790, 11 ×589, 13 ×472 |
| `Font` | string | 2411 | 42 | 27 distinct; e.g. "Helvetica" ×1045, "Avenir-Heavy" ×380, "Avenir-Medium" ×361 |
| `NSKern` | real×283/string×28 | 311 | 14 | 0.25 ×231, 0 ×36, "0" ×28, 1 ×7, 0.48 ×4, 0.4 ×3, 0.05 ×2 |

### `Graphic<ShapedGraphic>.FontInfo.Color` — 2829 objects in 45 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `b` | string | 2245 | 37 | 74 distinct; e.g. "0.617347" ×794, "0.368212" ×234, "0.99988" ×170 |
| `g` | string | 2245 | 37 | 77 distinct; e.g. "0.617347" ×509, "0.514991" ×285, "0.368212" ×234 |
| `r` | string | 2245 | 37 | 78 distinct; e.g. "0.617347" ×509, "0.452716" ×285, "0.368212" ×234 |
| `space` | string | 841 | 25 | "gg22" ×556, "srgb" ×285 |
| `w` | string×560/real×24 | 584 | 18 | "0" ×556, 0 ×24, "1" ×3, "0.19116" ×1 |
| `archive` | data | 398 | 17 | <data 62706c6973743030...> ×398 |
| `a` | string×24/real×24 | 48 | 3 | 1 ×24, "0.54" ×23, "0.5" ×1 |

### `Graphic<ShapedGraphic>.Line` — 72 objects in 7 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `ID` | int | 72 | 7 | 57 distinct; range 5..645; e.g. 27 ×2, 33 ×2, 12 ×2 |
| `RotationType` | int | 72 | 7 | 0 ×71, 2 ×1 |
| `Position` | real | 68 | 7 | 51 distinct; range 0.000244139..0.989756; e.g. 0.5 ×6, 0.989756 ×4, 0.980409 ×4 |
| `Offset` | real | 19 | 3 | 12 distinct; range -20..30.5149; e.g. 13.8229 ×4, 9.69074 ×2, 22.6538 ×2 |

### `Graphic<ShapedGraphic>.Link` — 3 objects in 2 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `url` | string | 3 | 2 | "http://mokolabs.com" ×2, "https://uxkits.com" ×1 |

### `Graphic<ShapedGraphic>.ShapeData` — 1305 objects in 23 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `UnitPoints` | array | 1293 | 21 | length 5..278 |
| `open` | bool | 432 | 2 | True ×432 |
| `AdditionalUnitPoints` | array | 14 | 5 | length 1..7 |
| `ratio` | real | 7 | 1 | 0.5 ×4, 0.321892 ×1, 0.344727 ×1, 0.4967 ×1 |
| `width` | real | 7 | 1 | 20 ×4, 14.9738 ×1, 14.987 ×1, 25.0263 ×1 |
| `endAngle` | real | 2 | 1 | 225 ×2 |
| `startAngle` | real | 2 | 1 | 315 ×2 |

### `Graphic<ShapedGraphic>.Style` — 5167 objects in 56 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `shadow` | dict | 5167 | 56 |  |
| `stroke` | dict | 5034 | 53 |  |
| `fill` | dict | 4155 | 52 |  |
| `image fill` | dict | 7 | 1 |  |

### `Graphic<ShapedGraphic>.Style.fill` — 4155 objects in 52 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Color` | dict | 3536 | 44 |  |
| `Draws` | string | 1076 | 36 | "NO" ×1076 |
| `FillType` | int | 190 | 13 | 2 ×91, 3 ×49, 7 ×48, 4 ×2 |
| `GradientColor` | dict | 189 | 12 |  |
| `GradientAngle` | real | 139 | 12 | 11 distinct; range 24.5115..356.614; e.g. 90 ×72, 38 ×23, 180 ×11 |
| `MiddleColor` | dict | 48 | 4 |  |
| `MarkerWidth` | real | 45 | 3 | 5 ×15, 3 ×11, 2 ×8, 6 ×8, 4 ×2, 7 ×1 |
| `MarkerOverlap` | real | 38 | 3 | 0.7 ×18, 1.16765 ×11, 0.760339 ×5, 1.11031 ×3, 0.974458 ×1 |
| `MiddleFraction` | real | 19 | 3 | 0.504972 ×7, 0.452381 ×6, 0.706349 ×2, 0.52165 ×1, 0.572034 ×1, 0.250463 ×1, 0.591367 ×1 |
| `GradientCenter` | string | 11 | 1 | "{-0.294118, -0.264706}" ×11 |
| `Blur` | int | 2 | 1 | 75 ×2 |
| `Filter` | int | 2 | 1 | 1 ×2 |
| `StippleDensity` | real | 2 | 1 | 0.505868 ×1, 0.866294 ×1 |
| `StippleWidth` | real | 2 | 1 | 1 ×2 |

### `Graphic<ShapedGraphic>.Style.fill.Color` — 3536 objects in 44 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `b` | real×3515/string×10 | 3525 | 44 | 434 distinct; range -0.0413155..1.00141; e.g. 0 ×824, 1 ×227, 0.709658 ×208 |
| `g` | real×3515/string×10 | 3525 | 44 | 445 distinct; range 0..1.00002; e.g. 0 ×819, 0.702448 ×208, 1 ×207 |
| `r` | real×3515/string×10 | 3525 | 44 | 446 distinct; range -0.177645..1.01158; e.g. 0 ×824, 0.999996 ×239, 0.677659 ×208 |
| `space` | string | 3515 | 42 | "srgb" ×3038, "031375ea2e6fd7f8c2ca30fdc720c8d7c8a37a18" ×328, "9eaea0911d89d63e39e95f2e2116eaec7e0bb91e" ×147, "drgb" ×2 |
| `a` | real×499/string×5 | 504 | 20 | 22 distinct; range 0..0.90049; e.g. 0.9 ×265, 0.1 ×53, 0.5 ×50 |
| `c` | real | 10 | 1 | 0 ×10 |
| `k` | real | 10 | 1 | 0 ×9, 1 ×1 |
| `m` | real | 10 | 1 | 0 ×10 |
| `y` | real | 10 | 1 | 0 ×10 |
| `tiff` | data | 1 | 1 | <data 4d4d002a00000108...> ×1 |

### `Graphic<ShapedGraphic>.Style.fill.GradientColor` — 189 objects in 12 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `b` | string | 184 | 12 | 61 distinct; e.g. "0.260521" ×23, "0.929391" ×23, "0.0733838" ×20 |
| `g` | string | 184 | 12 | 67 distinct; e.g. "0.260524" ×23, "0.929402" ×23, "0.518517" ×20 |
| `r` | string | 184 | 12 | 65 distinct; e.g. "0.260517" ×23, "0.92938" ×23, "0.0664639" ×20 |
| `space` | string | 117 | 4 | "srgb" ×112, "gg22" ×5 |
| `archive` | data | 72 | 8 | <data 62706c6973743030...> ×72 |
| `w` | string | 5 | 1 | "0.39" ×5 |

### `Graphic<ShapedGraphic>.Style.fill.MiddleColor` — 48 objects in 4 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `b` | string | 48 | 4 | 13 distinct; e.g. "0.196387" ×13, "0.356437" ×10, "0" ×8 |
| `g` | string | 48 | 4 | 13 distinct; e.g. "0.724648" ×13, "0.50465" ×10, "0" ×8 |
| `r` | string | 48 | 4 | 13 distinct; e.g. "0.925314" ×13, "0.760605" ×10, "0" ×8 |
| `space` | string | 33 | 1 | "srgb" ×33 |
| `archive` | data | 15 | 3 | <data 62706c6973743030...> ×15 |
| `a` | string | 11 | 3 | "0.25" ×8, "0.75" ×1, "0.501859" ×1, "0.412836" ×1 |

### `Graphic<ShapedGraphic>.Style.image fill` — 7 objects in 1 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Opacity` | real | 7 | 1 | 0.9 ×6, 0.5 ×1 |

### `Graphic<ShapedGraphic>.Style.shadow` — 5167 objects in 56 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 4951 | 53 | "NO" ×4951 |
| `Fuzziness` | real | 521 | 16 | 0 ×426, 8 ×56, 2 ×18, 2.98876 ×16, 0.329358 ×3, 1 ×2 |
| `Color` | dict | 508 | 16 |  |
| `Beneath` | string | 182 | 8 | "YES" ×182 |
| `ShadowVector` | string | 175 | 5 | "{0, 6}" ×56, "{3, 3}" ×49, "{0, 1}" ×28, "{2.8346456950105079, 2.8346456950105079}" ×23, "{0, 0}" ×14, "{0, -4}" ×2, "{1, 1}" ×1, "{0, 2}" ×1, "{0, -3}" ×1 |

### `Graphic<ShapedGraphic>.Style.shadow.Color` — 508 objects in 16 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `b` | real×503/string×5 | 508 | 16 | 17 distinct; range 0..0.803029; e.g. 0.569819 ×174, 0.333822 ×123, 0 ×104 |
| `g` | real×503/string×5 | 508 | 16 | 15 distinct; range 0..0.80304; e.g. 0.569827 ×175, 0.333827 ×123, 0 ×104 |
| `r` | real×503/string×5 | 508 | 16 | 15 distinct; range 0..0.803021; e.g. 0.569813 ×175, 0.333818 ×123, 0 ×104 |
| `space` | string | 503 | 15 | "srgb" ×463, "031375ea2e6fd7f8c2ca30fdc720c8d7c8a37a18" ×24, "9eaea0911d89d63e39e95f2e2116eaec7e0bb91e" ×16 |
| `a` | real×501/string×1 | 502 | 16 | 0.25 ×306, 0.5 ×100, 0.150557 ×49, 0.193887 ×23, 0.2 ×16, 0.4 ×7, "0.26" ×1 |

### `Graphic<ShapedGraphic>.Style.stroke` — 5034 objects in 53 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 3133 | 39 | "NO" ×3133 |
| `Color` | dict | 2650 | 42 |  |
| `Width` | real | 1891 | 32 | 15 distinct; range 0.125..30; e.g. 2 ×1214, 0.5 ×175, 22 ×108 |
| `CornerRadius` | real | 1352 | 24 | 25 distinct; range 1..120; e.g. 4 ×338, 3 ×221, 24 ×178 |
| `Inner` | bool | 526 | 4 | True ×526 |
| `Cap` | int | 340 | 10 | 0 ×241, 2 ×99 |
| `Join` | int | 164 | 11 | 0 ×164 |
| `GapRatio` | real | 62 | 3 | 0.5 ×62 |
| `FreeHand` | bool | 55 | 5 | True ×55 |
| `GapColor` | dict | 13 | 1 |  |
| `Pattern` | int | 4 | 4 | 1 ×2, 2 ×2 |
| `Outer` | bool | 1 | 1 | True ×1 |

### `Graphic<ShapedGraphic>.Style.stroke.Color` — 2650 objects in 42 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `b` | real×2633/string×11 | 2644 | 42 | 162 distinct; range -0.024237..1.00141; e.g. 0.502395 ×426, 0.756863 ×218, 0.848332 ×205 |
| `g` | real×2633/string×11 | 2644 | 42 | 169 distinct; range 0..1; e.g. 0.494065 ×426, 0.74902 ×218, 0.848343 ×205 |
| `r` | real×2633/string×11 | 2644 | 42 | 169 distinct; range -0.0674921..1.01044; e.g. 0.477924 ×426, 0.729412 ×215, 0.848323 ×205 |
| `space` | string | 2634 | 41 | "srgb" ×2325, "031375ea2e6fd7f8c2ca30fdc720c8d7c8a37a18" ×242, "9eaea0911d89d63e39e95f2e2116eaec7e0bb91e" ×63, "0c23c45ae9b201f35db0195c7ae905477d83da5b" ×3, "gg22" ×1 |
| `a` | real | 205 | 7 | 0.225136 ×107, 0.748918 ×37, 0.2 ×36, 0.25 ×8, 0.501859 ×6, 0.251472 ×5, 0.440283 ×5, 0.75 ×1 |
| `c` | real | 5 | 1 | 0 ×5 |
| `k` | real | 5 | 1 | 0 ×5 |
| `m` | real | 5 | 1 | 0 ×5 |
| `y` | real | 5 | 1 | 0 ×5 |
| `w` | real | 1 | 1 | 1 ×1 |

### `Graphic<ShapedGraphic>.Style.stroke.GapColor` — 13 objects in 1 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `b` | string | 13 | 1 | "0.370559" ×13 |
| `g` | string | 13 | 1 | "0.370564" ×13 |
| `r` | string | 13 | 1 | "0.370555" ×13 |
| `space` | string | 13 | 1 | "srgb" ×13 |

### `Graphic<ShapedGraphic>.Text` — 3270 objects in 51 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `TextAlongPathGlyphAnchor` | string | 2875 | 35 | "center" ×1823, "left" ×1052 |
| `VerticalPad` | real×1971/int×99 | 2070 | 31 | 23 distinct; range 0..40; e.g. 0 ×875, 20 ×477, 10 ×232 |
| `Text` | string | 1656 | 38 | "{\rtf1\ansi\ansicpg1252\cocoartf1671\coco..." ×589, "{\rtf1\ansi\ansicpg1252\cocoartf2511\n\coc..." ×314, "{\rtf1\ansi\ansicpg1252\cocoartf2578\n\coc..." ×210, "{\rtf1\ansi\ansicpg1252\cocoartf2507\n\coc..." ×208, "{\rtf1\ansi\ansicpg1252\cocoartf2509\n\coc..." ×174, "{\rtf1\ansi\ansicpg1252\cocoartf1038\coco..." ×67, "{\rtf1\ansi\ansicpg1252\cocoartf1561\coco..." ×44, "{\rtf1\ansi\ansicpg1252\cocoartf949\cocoa..." ×33, "{\rtf1\mac\ansicpg10000\cocoartf102\n{\fon..." ×12, "{\rtf1\ansi\ansicpg1252\cocoartf1504\coco..." ×5 |
| `Pad` | real×1512/int×13 | 1525 | 24 | 24 distinct; range 0..20; e.g. 0 ×691, 6 ×359, 10 ×165 |
| `RTFD` | data | 1098 | 29 | <data 040b73747265616d...> ×1098 |
| `Align` | int | 577 | 20 | 0 ×504, 2 ×64, 3 ×9 |
| `alpha` | array | 24 | 2 | length 1..1 |

### `Graphic<ShapedGraphic>.UserInfo` — 24 objects in 1 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Hex` | string | 24 | 1 | 16 distinct; e.g. "#002b36" ×2, "#073642" ×2, "#586e75" ×2 |

### `Graphic<SolidGraphic>` — 3 objects in 3 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Bounds` | string | 3 | 3 | "{{0, 0}, {540, 720}}" ×2, "{{0, 0}, {1872, 1008}}" ×1 |
| `Class` | string | 3 | 3 | "SolidGraphic" ×3 |
| `ID` | int | 3 | 3 | 2 ×2, 3 ×1 |
| `Style` | dict | 3 | 3 |  |
| `FontInfo` | dict | 1 | 1 |  |

### `Graphic<SolidGraphic>.FontInfo` — 1 objects in 1 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Font` | string | 1 | 1 | "Helvetica" ×1 |
| `Size` | real | 1 | 1 | 14 ×1 |

### `Graphic<SolidGraphic>.Style` — 3 objects in 3 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `shadow` | dict | 3 | 3 |  |
| `stroke` | dict | 3 | 3 |  |

### `Graphic<SolidGraphic>.Style.shadow` — 3 objects in 3 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 3 | 3 | "NO" ×3 |

### `Graphic<SolidGraphic>.Style.stroke` — 3 objects in 3 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 3 | 3 | "NO" ×3 |

### `Graphic<TableGroup>` — 14 objects in 3 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Class` | string | 14 | 3 | "TableGroup" ×14 |
| `Graphics` | array | 14 | 3 | length 1..3 |
| `ID` | int | 14 | 3 | 14 distinct; range 28..347; e.g. 65 ×1, 118 ×1, 107 ×1 |
| `Style` | dict | 10 | 2 |  |
| `GridH` | array | 8 | 2 | length 3..4 |
| `Name` | string | 7 | 2 | "segmented menu item (middle)" ×6, "Class with Attributes" ×1 |
| `GroupConnect` | string | 4 | 1 | "YES" ×4 |
| `Layer` | int | 2 | 1 | 1 ×2 |

### `Graphic<TableGroup>.Style` — 10 objects in 2 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `fill` | dict | 10 | 2 |  |
| `shadow` | dict | 10 | 2 |  |
| `stroke` | dict | 10 | 2 |  |

### `Graphic<TableGroup>.Style.fill` — 10 objects in 2 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 10 | 2 | "NO" ×10 |

### `Graphic<TableGroup>.Style.shadow` — 10 objects in 2 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 10 | 2 | "NO" ×10 |

### `Graphic<TableGroup>.Style.stroke` — 10 objects in 2 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Draws` | string | 10 | 2 | "NO" ×10 |

### `Root.Sheets[].ExportShapes[]` — 735 objects in 14 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `InspectorGroup` | real | 735 | 14 | -1 ×669, 255 ×66 |
| `ShapeImageRect` | string | 735 | 14 | "{{0, 0}, {0, 0}}" ×669, "{{2, 2}, {22, 22}}" ×66 |
| `ShapeName` | string | 735 | 14 | 701 distinct; e.g. "1ABC0425-C6B3-4745-BECA-92A94FF3213E-5685..." ×10, "pdfImport-227.1" ×3, "pdfImport-88" ×3 |
| `ShouldExport` | string | 735 | 14 | "YES" ×735 |
| `StrokePath` | dict | 735 | 14 |  |
| `TextBounds` | string | 735 | 14 | "{{0, 0}, {0, 0}}" ×669, "{{0, 0}, {1, 1}}" ×66 |
| `CenterPoint` | string | 218 | 6 | 65 distinct; e.g. "{4.4408920985006262e-16, 0}" ×51, "{-2.2204460492503131e-16, 0}" ×20, "{0, 5.5511151231257827e-17}" ×18 |
| `combined` | dict | 65 | 13 |  |

### `Root.Sheets[].ExportShapes[].StrokePath` — 735 objects in 14 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `elements` | array | 735 | 14 | length 8..145 |

### `Root.Sheets[].ExportShapes[].StrokePath.elements[]` — 23182 objects in 14 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `element` | string | 23182 | 14 | "LINETO" ×10654, "CURVETO" ×6682, "MOVETO" ×3331, "CLOSE" ×2515 |
| `point` | string | 20667 | 14 | 11539 distinct; e.g. "{0, -0.5}" ×238, "{-0.5, 0.5}" ×136, "{0, 0.5}" ×117 |
| `control1` | string | 6682 | 13 | 5271 distinct; e.g. "{0.45000000000000107, 0.5}" ×36, "{0.5, -0.45500000000000185}" ×23, "{0.2759999999999998, 0.5}" ×22 |
| `control2` | string | 6682 | 13 | 5288 distinct; e.g. "{-0.44999999999999929, 0.5}" ×30, "{0.2759999999999998, -0.5}" ×28, "{0.45000000000000107, -0.5}" ×21 |

### `Root.Sheets[].ExportShapes[].combined` — 65 objects in 13 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Bounds` | string | 65 | 13 | 44 distinct; e.g. "{{323, 523}, {120, 120}}" ×10, "{{845.14499999999998, 45.144600000000082}..." ×2, "{{45, 45.000099999999968}, {50, 50.000000..." ×2 |
| `shapes` | array | 65 | 13 | length 2..32 |
| `type` | int | 65 | 13 | 1 ×42, 3 ×22, 2 ×1 |

### `Root.Sheets[].ExportShapes[].combined.shapes[]` — 245 objects in 13 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `ShapeName` | string | 245 | 13 | 35 distinct; e.g. "Rectangle" ×84, "Bezier" ×84, "Circle" ×29 |
| `graphic` | dict | 245 | 13 |  |
| `data` | dict | 84 | 11 |  |
| `InspectorGroup` | real | 42 | 8 | 255 ×25, -1 ×17 |
| `ShapeImageRect` | string | 42 | 8 | "{{2, 2}, {22, 22}}" ×25, "{{0, 0}, {0, 0}}" ×17 |
| `ShouldExport` | string | 42 | 8 | "YES" ×42 |
| `StrokePath` | dict | 42 | 8 |  |
| `Text` | dict | 42 | 5 |  |
| `TextBounds` | string | 42 | 8 | "{{0, 0}, {1, 1}}" ×25, "{{0, 0}, {0, 0}}" ×17 |
| `CornerRadius` | real | 31 | 6 | 11 distinct; range 1..50; e.g. 2 ×5, 50 ×4, 44 ×4 |
| `combined` | dict | 25 | 4 |  |
| `CenterPoint` | string | 3 | 1 | "{5.5511151231257827e-17, 0}" ×1, "{2.2204460492503131e-16, 0}" ×1, "{1.7763568394002505e-15, -1.2212453270876..." ×1 |

### `Root.Sheets[].ExportShapes[].combined.shapes[].StrokePath` — 42 objects in 8 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `elements` | array | 42 | 8 | length 10..42 |

### `Root.Sheets[].ExportShapes[].combined.shapes[].StrokePath.elements[]` — 795 objects in 8 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `element` | string | 795 | 8 | "CURVETO" ×347, "LINETO" ×259, "MOVETO" ×126, "CLOSE" ×63 |
| `point` | string | 732 | 8 | 415 distinct; e.g. "{0, -0.5}" ×13, "{-0.078125, -0.5}" ×12, "{-0.5, 0}" ×9 |
| `control1` | string | 347 | 8 | 227 distinct; e.g. "{-0.5, 0.27569999999999939}" ×4, "{0.013603132812499918, 0.44133739723043641}" ×4, "{-0.047163874999999855, 0.46318032057051983}" ×4 |
| `control2` | string | 347 | 8 | 227 distinct; e.g. "{0.5, 0.27569999999999939}" ×4, "{0.091932118745769564, -0.5}" ×4, "{-0.013603132812500141, 0.44133739723043641}" ×4 |

### `Root.Sheets[].ExportShapes[].combined.shapes[].Text` — 42 objects in 5 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `VerticalPad` | real×31/int×5 | 36 | 3 | 20 ×27, 40 ×5, 19 ×2, 15 ×2 |
| `Align` | int | 6 | 2 | 0 ×6 |
| `Pad` | real | 4 | 1 | 14 ×2, 7 ×2 |
| `Text` | string | 4 | 1 | "{\rtf1\ansi\ansicpg1252\cocoartf1386\coco..." ×4 |
| `TextAlongPathGlyphAnchor` | string | 2 | 1 | "center" ×2 |

### `Root.Sheets[].ExportShapes[].combined.shapes[].combined` — 25 objects in 4 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Bounds` | string | 25 | 4 | 14 distinct; e.g. "{{2460.9999939999998, 746.99999400000002}..." ×4, "{{1022.0000000000002, 681.99999549999995}..." ×4, "{{374.99999999999994, 1958.9999924999997}..." ×2 |
| `shapes` | array | 25 | 4 | length 2..7 |
| `type` | int | 25 | 4 | 1 ×18, 3 ×7 |

### `Root.Sheets[].ExportShapes[].combined.shapes[].data` — 84 objects in 11 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `UnitPoints` | array | 84 | 11 | length 9..60 |

### `Root.Sheets[].ExportShapes[].combined.shapes[].graphic` — 245 objects in 13 files

| Key | Type | n | files | Observed values |
|---|---|---|---|---|
| `Bounds` | string | 245 | 13 | 169 distinct; e.g. "{{323, 523}, {120, 120.00000000000003}}" ×20, "{{2460.9999939999998, 746.99999400000002}..." ×4, "{{1022.0000000000002, 748.00000000000045}..." ×4 |
| `Rotation` | real | 53 | 5 | 38 distinct; range 13..346; e.g. 90 ×10, 315 ×4, 180 ×3 |
| `HFlip` | bool | 10 | 3 | True ×10 |

