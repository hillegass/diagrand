# OmniGraffle 7 manual inventory, part 3: templates, export, variables, import, menus

Source: `manual.txt` lines 4342-6053 (all lines read). Chapters covered: Using Templates and Diagram Styles; Exporting Image and Graphics Files; Using Data Variables; Opening and Importing Files; Menus and Keyboard Shortcuts (including Creating Tables, Text to Shapes, Lines to Shapes, Searching with Regular Expressions).

Conventions used here:

- "PRO" marks features the manual labels as OmniGraffle Pro only. Everything else is Standard (or the manual does not say).
- Shortcuts are given exactly as the manual prints them (Mac modifier names). Nothing is remapped for Linux.
- "AMBIGUOUS" / "MANUAL INCONSISTENCY" flags mark places where the text is unclear, contradicts itself, or lost information in the text conversion (for example, check-mark images in tables became empty cells).
- Nothing in this file is inferred beyond what the manual says unless explicitly flagged as an inference.

---

## 1. Templates and diagram styles

### 1.1 Templates

| Aspect | What the manual says |
|---|---|
| What it is | A template "defines the canvas, the units of measurement, and more"; it defines "the base properties of a project". A new document is created by loading a template, which supplies "a single canvas and its base layer" (for the default template). |
| File kind | OmniGraffle Template, extension `.gtemplate`. |
| Default template | "Blank": plain white canvas, units set to pixels. |
| Creating a document from a template | File ▸ New (Command-N) uses the default template. File ▸ Resource Browser (Shift-Command-N) lets you pick another template, then click **New Document**. A template may contain objects; a new document gets a copy of everything in it (for example "Hierarchical Lines" contains a black background and a pre-styled diagram). The new document opens as "Untitled". |
| Setting the default | (a) Resource Browser: select template, click **Set as Default**; (b) Resource Browser: right-click template ▸ **Set as Default**; (c) General preferences, "New Documents" section, **Choose** button. |
| Behaviour of File ▸ New | Chosen beneath the template preview in the Resource Browser when changing the default. Two options: **Open the Resource Browser** (opens the Resource Browser so you can choose a file, template or stencil) or **Use the Default Template** (applies the default template). The File menu chapter adds: "If you don't have a default template, this opens the template chooser." |
| Editing | Resource Browser ▸ Control-/right-click template ▸ **Edit** (opens the template file itself; saving overwrites the original in the Templates folder) or **Edit a Copy** (contents placed in a new Untitled template file; save under a different name). |
| Creating | File ▸ New Resource ▸ New Template, then set properties with the inspectors. On save, the file goes into the app container's Templates folder, or a chosen/new subfolder (via the "Where" pop-up in the save sheet). |
| Things a template can carry (examples the manual gives) | Ruler guides on the canvas; Auto layout on (Diagram Layout and Style inspector); default line type (Line inspector); Infinite Canvas (Canvas Size inspector); canvas background colour or image (Canvas Fill / Background Image inspectors); Document Data inspector information; snap to grid setting; "and more". |
| Organisation | Templates folder with subfolders. Subfolders appear as folders under the "Templates" heading in the Resource Browser sidebar. A template saved directly in the Templates folder (no subfolder) appears under **Miscellaneous**. Named folders mentioned: **Diagrams**, **Miscellaneous**. Named templates mentioned: Blank, 960 Grid, Hierarchical Lines, Solarized Light (the last is the manual's own customised example). |
| Location on disk (macOS) | Omni Store build: `~/Library/Containers/com.omnigroup.OmniGraffle7/Data/Library/Application Support/The Omni Group/OmniGraffle/Templates`. Mac App Store build: `~/Library/Containers/com.omnigroup.OmniGraffle7.MacAppStore/Data/Library/Application Support/The Omni Group/OmniGraffle/Templates`. Users may add subfolders, rename or delete templates directly in the file system. |
| Exporting as a template | File ▸ Export can write `.gtemplate` (see section 2.6), saved to the Templates folder to become a template or diagram style. |

### 1.2 Resource Browser (as described in this chapter)

- "An OmniGraffle-specific Finder" giving access to OmniGraffle files, templates and stencils. Opened by File ▸ Resource Browser (Shift-Command-N).
- Left sidebar: headings (Templates, and by implication documents and stencils) with folders beneath.
- **Info button** (upper-right) toggles an Info pane on the right; it stays open until toggled off. For a selected template the Info pane shows: a preview; whether auto-layout is on or off; canvas dimensions; units of measurement; whether snap to grid is on or off.
- Buttons: **New Document**, **Set as Default**.
- Contextual menu on a template: **Edit**, **Edit a Copy**, **Set as Default** (the manual says the menu provides "various options"; only these three are named).
- Gear menu: **Show in Finder** (other gear items not listed in this range).

### 1.3 Diagram styles

| Aspect | What the manual says |
|---|---|
| What it is | "Nothing more than an OmniGraffle template file (.gtemplate) that contains styled objects." There is no separate file type. Difference is use: a template is the basis for a new document; a diagram style is applied to a document already being worked on. |
| Where they live | The same Templates folder; the examples use templates in the **Diagrams** subfolder. |
| How applied | Canvas inspector pane ▸ **Diagram Layout and Style** inspector ▸ **Choose...** next to "Style". A sheet opens listing available templates (folders in a left sidebar). Select a template, click **Apply**. |
| What it applies | "The items of the diagram are styled to match the template's styles for shapes, connection lines, text objects, and automatic layout settings." OmniGraffle "references the objects in the template and applies matching styles to the current document." |
| Level matching | Styles are matched by hierarchy level. "If your diagram has more levels than in the template you have applied, the deeper items use the styles of the deepest level of the template's style." |
| Canvas background | AMBIGUOUS. The applied-style screenshots suggest the background changes (the manual's customisation example says "you could change the background color"), but the list of what is applied names only shapes, connection lines, text objects and automatic layout settings. |
| Typical workflow | File ▸ New; build the structure in the Outline tab of the Sidebar; then apply a diagram style. |
| Customising | Resource Browser ▸ right-click a template ▸ Edit a Copy; change styles (background colour, fonts/text styles for labels, per-level object styles); save under a new name into Templates (optionally a subfolder such as Diagrams). |
| Other uses | OmniOutliner import requires choosing a diagram style (section 4.2). A diagram style with **grouped objects** is used to show multiple outline columns per item. |

---

## 2. Export

Opened with File ▸ Export (Option-Command-E).

### 2.1 Exportable file types

The manual's table has Standard/Pro columns whose check marks were lost in conversion. Pro-only status below comes from the prose ("if you have OmniGraffle Pro, you can export files to Microsoft Visio and as SVG"; "OmniGraffle Pro users also have the ability to export files in SVG, Microsoft Visio, and HTML Image Map formats"). "Standard" below is explicit in the prose only for PNG, JPEG, TIFF, PDF and EPS; for GIF, BMP and the OmniGraffle types it is an inference from their not being named as Pro.

| File type | Extension(s) | Edition | Notes from the manual |
|---|---|---|---|
| PNG | `.png` | Standard | Supports transparency; resolution option. |
| JPEG | `.jpg`, `.jpeg` | Standard | No transparency; resolution option; Quality slider. |
| GIF | `.gif` | Standard | Resolution option. |
| BMP (Windows Bitmap) | `.bmp` | Standard | No transparency; resolution option. |
| TIFF | `.tiff` | Standard | Resolution option. |
| Adobe Photoshop | `.psd` | not stated in prose (AMBIGUOUS; table marks lost) | No per-format options described. |
| OmniOutliner | `.oo3` | not stated in prose | No transparency. Uses connection lines between shapes to build the outline hierarchy; works best for tree-like diagrams. |
| OmniGraffle Document | `.graffle` | Standard | See 2.6. No transparency option. |
| OmniGraffle Stencil | `.gstencil` | Standard | See 2.6. |
| OmniGraffle Template | `.gtemplate` | Standard | See 2.6. |
| PDF | `.pdf` | Standard | No per-format options described. |
| EPS | `.eps` | Standard | Preview image option: None or DOS TIFF. |
| SVG | `.svg` | PRO | No per-format options described. |
| Microsoft Visio | `.vdx` | PRO | Export is always to `.vdx`. |
| HTML Image Map | folder with HTML + image | PRO | Not in the table, but is a choice in the file-type row. See 2.7. |

### 2.2 Export panel layout

Four areas:

1. **Export File Type row** along the top: clickable icons, one per type. The panel remembers the file type of the previous export and pre-selects it (across documents).
2. **Export Definition area** (top-left): contents change with the selected file type.
3. **Export Sizes area** (bottom-left).
4. **Export Preview area** (right side).

Basic flow: choose type; define what is exported; optionally add export sizes; check preview; click **Export**. A Save sheet then appears over the panel to choose the destination.

### 2.3 Export Definition options

| Option | Applies to | Values / behaviour |
|---|---|---|
| **Format** | all | Shows the file type and its extension. For OmniGraffle export it is a pop-up (see 2.5). |
| **Transparent background** (checkbox) | Types that support transparency. Explicitly NOT offered for JPEG, BMP, OmniOutliner, OmniGraffle types. | On: background is transparent. Turn it OFF to include a Canvas Fill or Background Image in the export. |
| **Export area** (pop-up) | all | **Entire Document**: export everything, one image file per canvas. **Current Canvas**: export the entire canvas. **All Objects (Current Canvas)**: all objects on the current canvas, including any that lie outside the canvas bounds. **Selection (Current Canvas)**: only the currently selected objects. |
| **Include non-printing layers** (checkbox) | "Most image file types, such as PNG and JPEG" | Default off: non-printing layers are excluded from export. On: they are included. (Layer printability is a per-layer toggle in the Sidebar.) |
| **Export from artboards only** (checkbox) | Documents using artboards | On: images are exported based on the artboard shapes. Off: what is exported depends on the Export area pop-up. |
| **Resolution** | PNG, JPEG, GIF, BMP, TIFF | Numeric; default 72. Unit pop-up: **dots per inch** or **dots per cm**. |
| **Quality** (slider) | JPEG only | Controls lossiness. Range/units not stated. |
| **Preview image** | EPS only | **None** or **DOS TIFF** (from the screenshot caption). |

Notes:

- The manual in this range does not describe a "region"/rectangle export option, a bleed/border option, or a scale option separate from Export Sizes. (The task brief mentions "region"; this chapter does not.)
- No per-format options are described for PDF, SVG, PSD, Visio, GIF, BMP, TIFF beyond those above.

### 2.4 Export Sizes and file naming

- Available "for most image formats".
- Each row has a **Size** (percentage) and a **Name Suffix**.
- Default size 100% (actual size of what is exported). Allowed range: 1% to 500%.
- An add button next to the first size row adds a row; each click increments Size by another 100% (200%, 300%, ...). Any size value and suffix can then be typed. Intended use: @2x through @5x assets.
- Naming, single size (100% only): default filename = OmniGraffle project filename + suffix (if any) + extension; can be changed in the Save sheet. Example: `MyAppIcon.png`, `MyAppIcon@2x.png`.
- Naming, multiple sizes: image filenames are based on the **canvas name** (plus each Name Suffix); the "Export As" field in the Save sheet (defaulting to the project filename) names a **folder** that is created at the chosen location, and all exported images are placed in it.
- MANUAL INCONSISTENCY (minor): the overview says the project name is used as the filename for multi-size exports too (`MyAppIcon@2x.png`); the Export Sizes section says the canvas name is used when exporting multiple sizes.
- Entire Document export produces one image file per canvas (naming for that case is not spelled out beyond the above).

### 2.5 Export Preview

- Shows the image that will be produced.
- If the export set has several images (multiple sizes and/or multiple canvases), left and right arrow buttons page through them.
- Above the preview: intended filename, pixel size (width and height), and final exported file size.

### 2.6 Omni file types (OmniOutliner and OmniGraffle)

**OmniOutliner (`.oo3`)**: outline hierarchy is derived from connection lines between shapes. Best for tree-structured diagrams (org charts, process workflows). Options panel exists but its options are not described.

**OmniGraffle**: first **Format** pop-up chooses the kind:

- OmniGraffle Document (`.graffle`)
- OmniGraffle Stencil (`.gstencil`)
- OmniGraffle Template (`.gtemplate`)

Second pop-up (under Format) chooses the on-disk file type:

| Option | Manual's description |
|---|---|
| **Single File (Zipped)** | Default for all files created with OmniGraffle 7.16 and later; best suited for cloud storage. |
| **Package** | Alternative with niche uses for improving document performance. Not recommended for cloud storage. |
| **Legacy (Uncompressed Single File)** | Compatible with previous OmniGraffle versions; replaced by the faster zipped single file. Suited to cloud storage when syncing with older versions. |
| **Legacy (Compressed Single File)** | Compatible with previous versions; suited to local archival storage. Not recommended for cloud storage, version control, or scripting. |
| **Legacy (Uncompressed Package)** | Compatible with previous versions; better document performance in some circumstances. Not recommended for cloud storage. |

Checkboxes:

- **Copy linked images into document**: embeds image files that were added (linked) to a shape or the canvas so they travel with the file.
- **Make documents read-only**: for example, stencils shared with a team that should not be edited.

Related File-menu commands (see section 5.2): **Upgrade File** (convert a pre-7.16 file to the new type; a prompt also appears on first change to an old file; declining keeps the existing type) and **Change File Type** (single file, the default, or package; un-upgraded old files may show an additional legacy option; choosing a modern option equals upgrading; legacy types remain available only via Export).

### 2.7 HTML Image Map export (PRO)

- Selected in the file-type row as **HTML Image Map**.
- Output: a folder containing an HTML file plus an image. The image type is chosen on the left side of the panel ("an HTML file and an HTML Image Type, based on your choice on the left side of the panel"). AMBIGUOUS: the list of selectable image types is not given.
- URL actions (assigned to objects in the Action inspector) are written into the image map as links for the clickable regions.
- Actions on **lines are not included**; actions on **line labels are included**.
- Only URL actions are mentioned; behaviour for other action kinds is not stated.

### 2.8 Other output paths mentioned in this range

- Edit ▸ Copy As ▸ PDF / PNG / TIFF / SVG / AppleScript / JavaScript (clipboard export of the selection; see 5.3).
- File ▸ Print, Print this Canvas / Print Canvases, Page Setup.
- File ▸ Submit to Stenciltown.

---

## 3. Data variables

### 3.1 Basics

- A data variable is a text tag of the form `<%Name%>` typed into (or inserted into) the label of an object or line, or a text object.
- While editing, the raw tag is shown. When editing ends (for example pressing Escape), the tag is displayed as its current value. Double-clicking the object to edit shows the tag again.
- Values update live when the underlying data changes (for example renaming the canvas updates `<%Canvas%>` instantly).
- Edit ▸ Insert Variable ▸ ... inserts a core variable. MANUAL INCONSISTENCY: the Data Variables chapter says this "places a text object on the current layer, containing the data variable"; the menu chapter says "While you are editing a shape object's text, choose one of these commands to insert a special tag". Both behaviours may exist (insert into text being edited; otherwise create a new text object); the manual does not reconcile them.
- Variable text can be styled like any text (Font and Text Position inspectors: font, size, colour, alignment, overflow, margins); the style applies to the tag itself.
- PRO: Edit ▸ Objects ▸ Convert Text to Shapes on a variable text block removes the variable and renders its current value as shapes.

### 3.2 Core variables (available in Standard and Pro; all are in Edit ▸ Insert Variable)

| Menu name | Exact syntax | Expands to |
|---|---|---|
| Canvas Name | `<%Canvas%>` | Name of the canvas the object is on. |
| Canvas Number | `<%CanvasNumber%>` | Number of the canvas by its position in the Sidebar. |
| Total Canvases | `<%TotalCanvases%>` | Total number of canvases in the document. |
| Layer Name | `<%Layer%>` | Name of the layer (the object's layer). |
| Document Name | `<%Document%>` | Filename of the document. |
| Creator | `<%Creator%>` | User name of the person who created the document. |
| Modifier | `<%Modifier%>` | User name of the person who last modified/saved the document. |
| Page Number | `<%#%>` | Current page number, based on the object's position on the canvas relative to how the canvas is paginated for printing (Canvas Size inspector and Page Setup settings). |
| Total Pages | `<%TotalPages%>` | Total number of pages to be printed. MANUAL INCONSISTENCY: one place says "from the project", another "in the whole document"; whether it is per-canvas or document-wide is not made explicit. |
| Current Date | `<%Date%>` | Today's date. |
| Document Creation Date | `<%CreationDate%>` | Date the document was created. |
| Document Modification Date | `<%ModificationDate%>` | Date the document was last saved. |
| X Position | `<%X%>` | Object's horizontal distance from the origin (as in the Geometry inspector). |
| Y Position | `<%Y%>` | Object's vertical distance from the origin. |
| Width | `<%Width%>` | Object's width (as in Geometry inspector). |
| Height | `<%Height%>` | Object's height. |
| Line Length | `<%Length%>` | A line's length (see 3.4). |
| Graphic Name | `<%GraphicName%>` | Name of the object (the Name field of the Object Data inspector; in Standard, names are assigned in the Sidebar). Menu chapter wording: "Places on the canvas a text object with the name of the currently selected shape." |

MANUAL INCONSISTENCY: source of creator/modifier/dates. The Data Variables chapter says creation and modification dates come from "the document XML"; the menu chapter says dates, creator and modifier are "according to macOS's filesystem".

Order of items in the Edit ▸ Insert Variable submenu as listed in the menu chapter: Canvas Name, Layer Name, Document Name, Current Date, Document Creation Date, Document Modification Date, Creator, Modifier, Page Number, Total Pages, Canvas Number, Total Canvases, X Position, Y Position, Width, Height, Line Length, GraphicName. (The Data Variables chapter's table groups them differently: Canvas and Layer; Document-specific; Date; Object-specific. The real menu order/grouping is therefore uncertain.)

### 3.3 Date format customisation

Applies to "one of the date variables". Format tokens (each written with a leading `%` inside the tag):

| Token | Meaning |
|---|---|
| `y` | Two-digit year (16 for 2016). |
| `Y` | Four-digit year (2016). |
| `m` | Month, two digits 01-12. |
| `d` | Day of month, two digits 01-31. |
| `H` | Hour, two digits 00-23. |
| `M` | Minutes, two digits 00-59. |
| `S` | Seconds, two digits 00-59. |
| `z` | Offset from Zulu/UTC, for example `-0700`. |

Example given: `<%date %Y-%m-%d %H:%M:%S %zZ %>` yields `2016-10-05 08:37:30 -0700Z`.

Observations (from the example, not stated as rules):

- The variable name in the example is lowercase `date` (the plain variable is `<%Date%>`); variable names may therefore be case-insensitive, or `date` may be a distinct spelling. AMBIGUOUS.
- Literal characters between tokens (`-`, `:`, space, `Z`) pass through unchanged.
- There is a space before the closing `%>`.
- The manual gives no example of a format applied to `<%CreationDate%>` or `<%ModificationDate%>`; presumably the same form, but not shown.
- The manual says the logic "is based on Cocoa's date formatting tokens" (the tokens shown are strftime-style). No default date format is stated.

### 3.4 Line Length variable

- `<%Length%>`, intended as the label of a line.
- Displayed using the canvas's **Units inspector** settings: Ruler Units and Scale. Example: Ruler Units = feet (ft), Scale = `1 in = 1 ft`, so line labels show real-world dimensions on a floor plan.
- Number formatting/precision is not stated.

### 3.5 Inspector-bound variables

**Canvas Data inspector**: only the Name field is reachable, via `<%Canvas%>`. Canvas Note and canvas key-value data have no variables ("solely referential").

**Document Data inspector** (Standard). Every field has a like-named variable. These are NOT in the Edit ▸ Insert Variable menu; they must be typed.

| Syntax | Field / expansion |
|---|---|
| `<%Subject%>` | Subject field. |
| `<%Copyright%>` | Copyright statement. |
| `<%Version%>` | Version string. |
| `<%Description%>` | Brief description. |
| `<%Comments%>` | Comments (longer free text). |
| `<%Authors%>` | List of authors (people associated with the project). |
| `<%Organizations%>` | List of organizations. |
| `<%Languages%>` | List of languages. |
| `<%Keywords%>` | List of keywords; each keyword displayed on its own line. No limit on count. |
| `<%Projects%>` | List of project names; each displayed on its own line. |

Authors, Organizations, Languages, Keywords and Projects are the choices of a metadata pop-up menu in the inspector; each holds any number of rows. One-per-line output is stated explicitly for Keywords and Projects only; presumably the same for the other lists (not stated).

**Object Data inspector** (PRO inspector):

- Name field: bound to `<%GraphicName%>` (the variable itself works in Standard).
- Note field: shown as a tooltip when hovering over the object; **no variable** accesses it.
- Key-value pairs ("Data Key" / "Data Value"): accessed with the UserData variable (PRO):
  - Syntax: `<%UserData key%>`, for example `<%UserData bucket02%>` displays the value stored under key `bucket02` on that object ("Article Bucket").
  - Multiple pairs per object are allowed; each is referenced separately.
  - Example label: `HEX: <%UserData HEX%>` and `RGB: <%UserData R%>,<%UserData G%>,<%UserData B%>`.
  - The variable resolves against the object whose label contains it (duplicates of the object each show their own values). Behaviour for a missing key, or keys containing spaces, is not stated.

The intro describes `<%UserData%>` as giving Pro users "access to project-level details and metadata entered into the Object Data inspector"; in the detailed section it is strictly per-object key-value lookup.

### 3.6 Chaining and nesting

- **Chaining**: any number of tags with literal text between them, for example `<%Width%> x <%Height%>`, `<%CanvasNumber%> of <%TotalCanvases%>`, `<%Canvas%> (<%CanvasNumber%> of <%TotalCanvases%>)`.
- **Nesting**: "some variables allow you to nest them together within a single set of angle brackets". Inside one tag, the first variable has no `%` prefix, later variables are prefixed with `%`, with literal text between, and a space before the closing `%>`: `<%# of %TotalPages %>` gives for example "2 of 5".
- "Not all variables can be nested": the Data Variables chapter states `<%CanvasNumber of %TotalCanvases %>` **does not work** and must be chained. MANUAL INCONSISTENCY: the menu chapter gives exactly `<%CanvasNumber of %TotalCanvases %>` as a working example for "Canvas 1 of 3". Which variables support nesting is otherwise unspecified (page variables and date tokens do, by example).

### 3.7 Variables on shared layers (PRO)

- Shared layers appear on multiple canvases. Variables placed on a shared layer are evaluated per canvas on which the layer appears.
- Listed as useful there: `<%Canvas%>`, `<%CanvasNumber%>`, `<%TotalCanvases%>`, `<%Layer%>`, `<%#%>`, `<%TotalPages%>`.
- Examples: `<%CanvasNumber%>`; `<%CanvasNumber%> of <%TotalCanvases%>` ("1 of 3"); `<%Canvas%> (<%CanvasNumber%> of <%TotalCanvases%>)` ("Canvas 1 (1 of 3)").

---

## 4. Opening and importing files

### 4.1 Supported file types

Standard/Pro check marks were lost in conversion; edition is given only where the prose states it.

| File type | Extension(s) | How to open/import (per manual) | Edition notes |
|---|---|---|---|
| PNG | `.png` | Drag onto a shape, layer, or canvas, or into the image wells of the Image and Background Image inspectors. (Also File ▸ Place Image.) | |
| JPEG | `.jpg`, `.jpeg` | Same as PNG. | |
| GIF | `.gif` | Same. | |
| BMP | `.bmp` | Same. | |
| TIFF | `.tiff` | Same. | |
| EPS | `.eps` | Same. | |
| SVG | `.svg` | Same (imported as an image, per the table). | AMBIGUOUS whether Pro only. |
| PDF | `.pdf` | As an image by any of the above methods; OR to import its individual elements as OmniGraffle objects, use File ▸ Open or drag onto the Dock icon. | |
| OmniGraffle Document | `.graffle` | File ▸ Open. | |
| OmniGraffle Stencil | `.gstencil` | File ▸ Open. | |
| OmniGraffle Template | `.gtemplate` | File ▸ Open. | |
| macOS folder structures | (folder) | Drag a folder from the Finder onto the app's Dock icon. Result not described (presumably a diagram of the folder hierarchy). | |
| Framework files | `.framework` | Drag onto the Dock icon. Result not described. | |
| Graphviz DOT files | `.dot` | Drag onto the Dock icon. See 4.4. | |
| Adobe Photoshop | `.psd` | Drag the file from the Finder onto the canvas. | |
| Xcode files | `.xcodeproj` | Drag onto the Dock icon. Result not described. | |
| OmniOutliner | `.oo3` | File ▸ Open. See 4.2. | Column mapping is PRO. |
| Microsoft Visio | `.vsd`, `.vsdx`, `.vdx`, `.vst`, `.vtx`, `.vss`, `.vsx`, `.vssx` | File ▸ Open; select the Visio file; click Open. See 4.3. | PRO. |

Not importable: graphics in Microsoft Enhanced Metafile (EMF) format.

Images in a document may be **linked** rather than embedded (implied by the export option "Copy linked images into document").

### 4.2 OmniOutliner import

- The outline is interpreted as a diagram, so a **diagram style must be chosen** on import.
- After choosing the file, an **Import Outline** dialog appears with a pop-up menu of diagram styles; clicking **OK** renders the outline as a diagram.
- PRO additions in the dialog:
  - A table assigning **objects in the diagram style to columns in the outline**.
  - To show multiple columns per item, use a diagram style that has **grouped objects** (one group member per column).
  - A column can be assigned to the objects' **notes**.
  - Choice of destination: a completely **new document**, or a **new canvas in the open document**.
- (Reverse direction: export to `.oo3` uses connection lines to derive hierarchy; section 2.6.)

### 4.3 Microsoft Visio import (PRO)

- Extensions: `.vsd`, `.vsdx`, `.vdx`, `.vst`, `.vtx`, `.vss`, `.vsx`, `.vssx` (drawings, templates and stencils, binary and XML forms).
- The manual says Visio's "XML-based binary file format ... can be read by OmniGraffle Pro".
- On opening "the binary Visio file, you are prompted to save the file as an OmniGraffle Stencil file (.gstencil)"; it can then be edited. AMBIGUOUS: the wording reads as if every Visio import becomes a stencil; most plausibly this applies to Visio stencil files (`.vss`, `.vsx`, `.vssx`), with drawings opening as documents. The manual does not distinguish.
- Round trip back to Visio: open the file, File ▸ Export, choose Visio, Export. Output is always `.vdx`.
- EMF graphics cannot be imported.

### 4.4 Supported Graphviz DOT syntax (reproduced in full)

"OmniGraffle understands a subset of the DOT language used by Graphviz. This isn't a full implementation of DOT."

Table 2 of the manual, "Supported DOT syntax" (Command = attribute name; Entity Types = where it is honoured):

| Attribute | Honoured on |
|---|---|
| `URL` (not on graphs) | edge/line, node/shape |
| `arrowhead` | edge/line |
| `arrowtail` | edge/line |
| `color` | edge/line, node/shape |
| `dir` | edge/line |
| `fillcolor` | node/shape |
| `fixedsize` | node/shape |
| `fontcolor` | edge/line, node/shape |
| `fontname` | edge/line, node/shape |
| `fontsize` | edge/line, node/shape |
| `headlabel` | edge/line |
| `label` | edge/line, node/shape |
| `labelfontcolor` | edge/line |
| `labelfontname` | edge/line |
| `labelfontsize` | edge/line |
| `orientation` | node/shape |
| `rank` | node/shape |
| `rankdir` | graph/page |
| `shape` | node/shape |
| `style` | edge/line, node/shape |
| `taillabel` | edge/line |
| `width` | node/shape |

Additional statements:

- "All Graphviz arrow shapes are supported, but a few do not correspond exactly to OmniGraffle arrow types. The `inv`, `invdot`, `invodot`, and `invempty` arrow types are replaced with the closest available OmniGraffle line ending."
- The only graph-level attribute listed is `rankdir`. `URL` is explicitly not honoured on graphs.

What the manual does NOT say (do not assume):

- It does not enumerate which `shape` values (node shapes) are supported, which `style` values are supported, or the accepted colour syntaxes.
- `height` is not listed (only `width`), nor `penwidth`, `peripheries`, `labelangle`, `labeldistance`, `constraint`, `weight`, clusters/subgraphs, `rank=same` subgraph semantics beyond the `rank` attribute being listed against node/shape, HTML-like labels, record shapes, or ports.
- It does not say how layout is performed after import (presumably OmniGraffle's own automatic layout with `rankdir` mapped to layout direction; not stated).
- DOT **export** is not mentioned.
- Mapping implied by entity names: DOT node = shape, edge = line, graph = page (canvas). `URL` presumably maps to a URL action; `headlabel`/`taillabel`/`label` to line labels (inference from the entity mapping, not stated).

### 4.5 LinkBack (embedding)

- LinkBack embeds content between applications so it can be re-edited in the originating app.
- Copy/paste between LinkBack-aware apps embeds automatically.
- Embedding OmniGraffle content inside a single OmniGraffle object: select objects, Edit ▸ Copy As ▸ PDF, then Paste. Result is a single image object; double-clicking it opens a new OmniGraffle window to edit the original objects; File ▸ Save in that window updates the embedded content.
- Foreign LinkBack content in a diagram: double-click to edit in the source app (also Edit ▸ Edit LinkBack Item); saving there updates the diagram.

---

## 5. Menus and keyboard shortcuts

Menu bar order as presented: OmniGraffle, File, Edit, View, Format, Arrange, Inspectors, Automation (PRO), Window, Help.

Items are listed in manual order. Submenu items are shown as "Parent ▸ Item". Blank shortcut = none given.

### 5.1 OmniGraffle (application) menu

| Item | Shortcut | Notes | Description |
|---|---|---|---|
| About OmniGraffle | | | Shows version information. |
| Check for Updates | | Omni Store builds only | Check for an updated version now; prompts to download if found. |
| Preferences | Command-, | | Open the preferences window. |
| Keyboard Shortcuts | | | Open a window to change or reset keyboard shortcuts; export/share a custom set; import sets from others. |
| In-App Purchase | | Mac App Store builds only | Purchase upgrades to Standard or Pro. |
| Free Trial Mode | | | During the 14-day trial, switch between Standard and Pro feature sets. After the trial the app remains a viewer for OmniGraffle files. |
| Licenses | | Omni Store builds only | Show the Licenses dialog. |
| Unlock OmniGraffle | | | Sign in to an Omni Account to associate this copy. |
| Manage Omni Account and Purchases | | Appears after first sign-in | Open the Omni Account window. |
| Services | | submenu (system) | System-wide services from other apps. |
| Hide OmniGraffle | Command-H | | Hide the app's windows. |
| Hide Others | Option-Command-H | | Hide all other apps' windows. |
| Show All | | Disabled if nothing hidden | Show windows hidden by Hide Others. |
| Quit OmniGraffle | Command-Q | | Quit; prompts to save or discard unsaved documents. |

### 5.2 File menu

| Item | Shortcut | Notes | Description |
|---|---|---|---|
| New | Command-N | | Create a new document from the default template; if no default template, open the template chooser (or Resource Browser, per the default-template setting). |
| New Resource ▸ New Stencil | | submenu | Open a new document that becomes a stencil when saved. |
| New Resource ▸ New Template | | submenu | Open a new document that becomes a template when saved. (The submenu description mentions "stencil, template, or diagram style", but only these two items are listed; a diagram style is a template.) |
| Resource Browser | Shift-Command-N | | Open the Resource Browser to choose a document, stencil or template to edit; also sets the default template. |
| Open | Command-O | | Browse for a document; opens OmniGraffle documents or any importable format. |
| Open Recent | | submenu | Recently opened documents; includes **Clear Menu** to empty the list. |
| Close | Command-W | | Close the frontmost window; prompts to save/discard changes. |
| Close All | Option-Command-W | | Close all open windows. |
| Save | Command-S | | Save the frontmost document; first save prompts for name and location. |
| Save As | Option-Shift-Command-S | | Save under another name and/or location. |
| Duplicate | Shift-Command-S | | Duplicate the document; the copy's name has "copy" appended. |
| Rename | | | Change the document's filename. |
| Move To | | | Move the file to another location. |
| Move to Trash | | | Move the current document's file to the Trash. |
| Revert To | | | Go back to the version on disk / last explicitly saved version (also when an automatic backup had changes). |
| Place Image | | | Browse for an image file; creates a shape containing the image at the last place clicked with the Selection tool. |
| Export | Option-Command-E | | Open the Export panel (section 2). |
| Submit to Stenciltown | | | Submit the current file as a stencil to Stenciltown (online stencil repository). |
| Upgrade File | | Shown for files from versions before 7.16 | Upgrade the file to the new (zipped single file) type. Also prompted on first change. Declining keeps the existing type; can upgrade later. |
| Change File Type | | submenu | Choose **single file** (default, recommended) or **package**; un-upgraded old files may also show a legacy option. Changing to a modern option acts as an upgrade. Legacy types remain available through Export. |
| Page Setup | Shift-Command-P | | Standard Page Setup sheet. |
| Print | Command-P | | Standard Print sheet. |
| Print this Canvas | | Becomes **Print Canvases** when several canvases are Command-selected | Print the selected canvas(es). |

### 5.3 Edit menu

Top level, in order: Undo, Redo, Cut, Copy, Copy As ▸, Paste, Paste in Place, Paste and Match Style, Duplicate and Maintain Layers, Delete, Select All, Select ▸, Outlining ▸, Navigation ▸ (called Mouseless Editing ▸ in PRO), Canvases ▸, Layers ▸, Tables ▸ (PRO), Magnets ▸, Objects ▸ (PRO), Mask Image/End Masking, Insert Variable ▸, Find ▸, Spelling and Grammar ▸, Transformations ▸, Edit LinkBack Item, Start Dictation, Emoji & Symbols.

| Item | Shortcut | PRO | Description |
|---|---|---|---|
| Undo | Command-Z | | Step back one change in the document's change list (multi-level). |
| Redo | Shift-Command-Z | | Re-apply the last undone change. |
| Cut | Command-X | | Remove the selection and put it on the clipboard. |
| Copy | Command-C | | Copy the selection to the clipboard. |
| Copy As ▸ PDF | | | Put a PDF of the selection on the clipboard (LinkBack-capable: pasted content can be re-edited in OmniGraffle). |
| Copy As ▸ PNG | | | Put a PNG image of the selection on the clipboard. |
| Copy As ▸ TIFF | | | Put a TIFF image of the selection on the clipboard. |
| Copy As ▸ SVG | | | Put SVG data for the selection on the clipboard (as text). |
| Copy As ▸ AppleScript | | | Put AppleScript code that would render the selected shape on the clipboard. |
| Copy As ▸ JavaScript | | | Put JavaScript (Omni Automation) code that would render the selected shape on the clipboard. |
| Paste | Command-V | | Place clipboard contents on the canvas at the last place clicked with the Selection tool; when editing text, insert text. An image or text on the clipboard creates a new shape containing it. |
| Paste in Place | Shift-Command-V | | Paste at the same position as the copied original (useful across layers). |
| Paste and Match Style | Option-Shift-Command-V | | When editing text, paste text without its source style, matching surrounding text. |
| Duplicate and Maintain Layers | Command-D | | Copy the selection onto the same layer(s) as the originals. Related: Option-Command-Arrow places a duplicate in that direction (see Mouseless Editing). Duplicates are offset 36 pixels by default; distance set in the Alignment inspector. |
| Delete | | | Delete the selection. |
| Select All | Command-A | | Select everything selectable on the canvas (not objects on locked layers); when editing text, select all the text. |
| Select ▸ Similar Objects | | | Select all objects on the canvas with the same style attributes as the selection. |
| Select ▸ Connected Objects | | | Select all shapes directly or indirectly connected by lines to the selection, plus the lines between. |
| Select ▸ Ancestor | | | Select all ancestors of the selection, per the hierarchy established by connection lines. |
| Select ▸ Descendants | | | Select all descendants of the selection, per the connection-line hierarchy. |
| Outlining ▸ Add Child | Command-} | | Add an item nested inside the selected item. (Outlining commands work in the Sidebar's Outline tab or when focused on the canvas.) |
| Outlining ▸ Add Sibling | Option-Command-' | | Add a peer of the selected item (shared relationship to the parent). |
| Outlining ▸ Add Aunt | Command-{ | | Add an item that is a sibling of the selected item's parent. |
| Outlining ▸ Add Parent | Option-Command-; | | Add an item one level above the selected item and move the item (with its children) inside it. |
| Outlining ▸ Add Spouse | Option-Command-/ | | Add a peer of the selected item, represented by a shared relationship (connection) to the selected item itself. |
| Outlining ▸ Indent | | | Move the selected item one level lower in the outline. |
| Outlining ▸ Outdent | | | Move the selected item one level higher in the outline. |
| Navigation ▸ Select Shape Left | Command-Left Arrow | | Move selection to the shape to the left. (Submenu is named **Navigation** in Standard, **Mouseless Editing** in PRO.) |
| Navigation ▸ Select Shape Right | Command-Right Arrow | | Move selection to the shape to the right. |
| Navigation ▸ Select Shape Above | Command-Up Arrow | | Move selection to the shape above. |
| Navigation ▸ Select Shape Below | Command-Down Arrow | | Move selection to the shape below. |
| Mouseless Editing ▸ Create Shape Left | Option-Command-Left Arrow | PRO | Place a duplicate of the selected object to the left; spacing from the Alignment inspector's horizontal/vertical offsets. |
| Mouseless Editing ▸ Create Shape Right | Option-Command-Right Arrow | PRO | Same, to the right. |
| Mouseless Editing ▸ Create Shape Above | Option-Command-Up Arrow | PRO | Same, above. |
| Mouseless Editing ▸ Create Shape Below | Option-Command-Down Arrow | PRO | Same, below. |
| Canvases ▸ New Canvas | Option-Command-N | | Add a new canvas to the document. |
| Canvases ▸ Duplicate Canvas | | | Add a new canvas identical to the current one. |
| Canvases ▸ Delete Canvas | | | Delete the current canvas. |
| Layers ▸ New Layer | | | Add a new layer to the current canvas. |
| Layers ▸ New Layer From Selection | | | Move the selected object(s) to a new layer on the same canvas. |
| Layers ▸ New Shared Layer | | PRO | Add a new shared layer to the current canvas. |
| Layers ▸ New Artboard Layer | | PRO | Add a new artboard layer to the current canvas. |
| Layers ▸ Duplicate Layer | | | Add a new layer identical to the selected layer. |
| Layers ▸ Merge Layer Down | | | Move everything on the selected layer to the next layer down, then delete the selected layer. |
| Layers ▸ Delete Layer | | | Delete the current layer. The last layer of a canvas cannot be deleted. |
| Layers ▸ Delete from All Canvases | | PRO | Only when a shared layer is selected: delete every instance of that shared layer on all canvases. |
| Layers ▸ Layer Settings ▸ Visible | | | Toggle: show or hide the layer's objects. |
| Layers ▸ Layer Settings ▸ Printable | | | Toggle: include the layer's objects when printing (and, by default, exporting). |
| Layers ▸ Layer Settings ▸ Unlocked | | | Toggle: whether the layer's objects can be selected or edited. |
| Layers ▸ Layer Settings ▸ Shared Layer | | PRO | Convert the current layer to a shared layer (available to other canvases). |
| Layers ▸ Layer Settings ▸ Artboard Layer | | PRO | Convert the current layer to an artboard layer. |
| Layers ▸ Select All in Layer | | | Select all objects on the selected layer. (AMBIGUOUS nesting: may sit under Layer Settings; indentation was lost.) |
| Layers ▸ Move Selection to Layer | | | Move all selected objects to the selected layer. (Same nesting caveat.) |
| Tables ▸ Insert Row | Command-Return | PRO | With one cell selected, add a row immediately before the row containing that cell. |
| Tables ▸ Insert Column | Option-Command-Return | PRO | With one cell selected, add a column. (Manual text says "The new row appears immediately before the row containing the selected cell", an evident copy/paste slip; presumably the new column appears immediately before the selected cell's column.) |
| Tables ▸ Select Row | | PRO | With one cell selected, select its entire row. |
| Tables ▸ Select Column | | PRO | With one cell selected, select its entire column. |
| Magnets ▸ Copy Magnets | | | Put the selected object's magnet arrangement on the clipboard. |
| Magnets ▸ Paste Magnets | | | Apply the magnet arrangement on the clipboard to the selected object, replacing existing magnets. |
| Magnets ▸ Delete Magnets | | | Remove all magnets from the selected objects. |
| Magnets ▸ Positions ▸ No magnets | | | Remove all magnets from the selected shape. (Positions also settable in the Connections inspector, "Other Connections" tab.) |
| Magnets ▸ Positions ▸ Cardinal Points: 4 magnets: N, S, E, W | | | Preset. |
| Magnets ▸ Positions ▸ Cardinal Points: 2 magnets: N, S | | | Preset. |
| Magnets ▸ Positions ▸ Cardinal Points: 2 magnets: E, W | | | Preset. |
| Magnets ▸ Positions ▸ Cardinal Points: 4 magnets: NE, NW, SE, SW | | | Preset. |
| Magnets ▸ Positions ▸ Cardinal Points: 8 magnets | | | Preset. |
| Magnets ▸ Positions ▸ Per Segment: on each vertex | | | Every point on the shape's path becomes a magnet. |
| Magnets ▸ Positions ▸ Per Segment: 1 magnet per side | | | Preset. |
| Magnets ▸ Positions ▸ Per Segment: 2 magnets per side | | | Preset. |
| Magnets ▸ Positions ▸ Per Segment: 3 magnets per side | | | Preset. |
| Magnets ▸ Positions ▸ Per Segment: 4 magnets per side | | | Preset. |
| Magnets ▸ Positions ▸ Per Segment: 5 magnets per side | | | Preset. |
| Objects ▸ Unite Shapes | | PRO | Combine two or more selected shapes into one solid shape, eliminating internal lines. |
| Objects ▸ Intersect Shapes | | PRO | Create a shape from the overlapping areas of the selected shapes. |
| Objects ▸ Subtract Shapes | | PRO | Front shapes punch a hole in the back-most shape (z-order matters). |
| Objects ▸ Uncombine Shapes | | PRO | Separate combined shapes, restoring their original state. |
| Objects ▸ Convert Text to Shapes | | PRO | Convert the selected text or text object to editable shapes (section 6.2). |
| Objects ▸ Convert Line to Shape | | PRO | Convert the selected line or stroke to an editable shape (section 6.3). |
| Objects ▸ Remove Midpoints and Reset Handles | | PRO | Remove midpoints added to the object and reset its control handles. |
| Objects ▸ Flip Horizontally | | PRO | Flip the selected shape left-to-right. |
| Objects ▸ Flip Vertically | | PRO | Flip the selected shape top-to-bottom. |
| Mask Image / End Masking | (Return ends masking) | | Enter image-masking mode: resize or rotate the image within its object. Shift scales the image; Command while hovering an image handle rotates; Shift-Command rotates in 15 degree increments. Press Return or choose Edit ▸ End Masking to accept. Gives a crop effect by showing only part of the image. |
| Insert Variable ▸ Canvas Name | | | Insert `<%Canvas%>`. |
| Insert Variable ▸ Layer Name | | | Insert `<%Layer%>`. |
| Insert Variable ▸ Document Name | | | Insert `<%Document%>`. |
| Insert Variable ▸ Current Date | | | Insert `<%Date%>`. |
| Insert Variable ▸ Document Creation Date | | | Insert `<%CreationDate%>`. |
| Insert Variable ▸ Document Modification Date | | | Insert `<%ModificationDate%>`. |
| Insert Variable ▸ Creator | | | Insert `<%Creator%>`. |
| Insert Variable ▸ Modifier | | | Insert `<%Modifier%>`. |
| Insert Variable ▸ Page Number | | | Insert `<%#%>`. |
| Insert Variable ▸ Total Pages | | | Insert `<%TotalPages%>`. |
| Insert Variable ▸ Canvas Number | | | Insert `<%CanvasNumber%>`. |
| Insert Variable ▸ Total Canvases | | | Insert `<%TotalCanvases%>`. |
| Insert Variable ▸ X Position | | | Insert `<%X%>`. |
| Insert Variable ▸ Y Position | | | Insert `<%Y%>`. |
| Insert Variable ▸ Width | | | Insert `<%Width%>`. |
| Insert Variable ▸ Height | | | Insert `<%Height%>`. |
| Insert Variable ▸ Line Length | | | Insert `<%Length%>`. |
| Insert Variable ▸ GraphicName | | | Insert `<%GraphicName%>` (as a text object showing the selected shape's name). |
| Find ▸ Find | Command-F | | Open the Find panel (section 6.4). |
| Find ▸ Find Next | Command-G | | Find the next occurrence of the last search text (same as the panel's Next button). |
| Find ▸ Find Previous | Shift-Command-D (as printed) | | Find the previous occurrence (same as the panel's Previous button). The printed shortcut is probably a typo for Shift-Command-G (the macOS standard); the manual says Shift-Command-D. |
| Find ▸ Enter Selection | Command-E | | Put the selected text into the Find panel, replacing its contents. |
| Find ▸ Scroll to Selection | Command-J | | Scroll the view so the selected objects are visible. |
| Find ▸ Zoom to Selection | | | Fit the selected object(s) within the canvas view. (Also in View ▸ Zoom with Option-Command-J.) |
| Spelling and Grammar ▸ Show Spelling and Grammar | Command-: (that is, Shift-Command-;) | | Open the Spelling and Grammar dialog. |
| Spelling and Grammar ▸ Check Document Now | Command-; | | Check spelling in the document; stop at the first misspelled word. |
| Spelling and Grammar ▸ Check Spelling While Typing | | | Toggle; on by default. |
| Spelling and Grammar ▸ Check Grammar With Spelling | | | Toggle; also check grammar. |
| Transformations ▸ Make Lower Case | | | Lower-case the selected text. |
| Transformations ▸ Make Upper Case | | | Upper-case the selected text. |
| Transformations ▸ Capitalize | | | Capitalise the first letter of each word in the selected text. |
| Edit LinkBack Item | | | Open selected pasted LinkBack content in its originating app. |
| Start Dictation | fn-fn | | System dictation into the active text field. |
| Emoji & Symbols | Control-Command-Space | | System character palette. |

### 5.4 View menu

| Item | Shortcut | PRO | Description |
|---|---|---|---|
| Show/Hide Tab Bar | | | Toggle the window tab bar (macOS 10.12+), for multiple documents as tabs. |
| Start Presentation | Option-Command-P | PRO | Enter presentation mode with the frontmost document. |
| Zoom ▸ Zoom In | Command-> | | Go to the next closer zoom level. |
| Zoom ▸ Zoom Out | Command-< | | Go to the next farther zoom level. |
| Zoom ▸ Zoom to Actual Size | Option-Command-0 | | 100 percent zoom (actual size per the canvas units). |
| Zoom ▸ Zoom to Selection | Option-Command-J | | Zoom and scroll so the selected objects fill the view. |
| Zoom ▸ Previous Zoom | | | Return to the zoom level in use before the current one. |
| Zoom ▸ Fit in Window | | | Zoom and position so every object on the canvas stays visible "as you work" (suggesting a persistent mode; AMBIGUOUS). |
| Extras ▸ Actions | | | Toggle action tags (near the upper-right corner of objects that have an action). |
| Extras ▸ Grid Lines | Command-\ | | Toggle grid visibility (snapping works whether visible or not). |
| Extras ▸ Guide Lines | | | Toggle visibility of manual guides. |
| Extras ▸ Magnets | | | Toggle: show all objects' magnets all the time. |
| Extras ▸ Notes | | PRO | Toggle note tags (near the upper-right corner of objects that have a note). |
| Extras ▸ Origin | | | Toggle the crosshair marking the canvas origin. |
| Extras ▸ Page Breaks | | | Toggle lines marking page borders. |
| Extras ▸ Rulers | Command-R | | Toggle rulers (which include an inspector bar for common object editing). |
| Extras ▸ Movement Handles | | | Toggle a centre handle on objects for dragging to move (other handles resize). |
| Show/Hide Sidebar | Option-Command-1 | | Toggle the left sidebar (canvases, layers, contents). |
| Show Contents ▸ Layers | Option-Command-2 | | Sidebar default view: canvases, layers and their objects. |
| Show Contents ▸ Guides | Option-Command-3 | | Sidebar view listing guides' positions and colours. |
| Show Contents ▸ Outline | Option-Command-4 | | Sidebar Outline Editor: hierarchical view/entry of objects. |
| Show Contents ▸ Selection | Option-Command-5 | | Sidebar Selection Matrix: groups similarly styled objects (blocks, labels, lines, images) for selecting by style. |
| Display Canvas ▸ Next Canvas | Command-] | | Switch to the next canvas. |
| Display Canvas ▸ Previous Canvas | Command-[ | | Switch to the previous canvas. |
| Customize Toolbar | | | Open the toolbar customisation sheet. |
| Show/Hide Toolbar | | | Toggle the document window toolbar. |
| Enter/Exit Full Screen | Control-Command-F | | Toggle full-screen mode. |

### 5.5 Format menu

| Item | Shortcut | PRO | Description |
|---|---|---|---|
| Show Fonts | Command-T | | Open the standard Font panel. |
| Show Colors | Shift-Command-C | | Open the standard Color panel (see colour picker notes below). |
| Font ▸ Bold | Command-B | | Make selected text bold. |
| Font ▸ Italic | Command-I | | Make selected text italic. |
| Font ▸ Underline | Command-U | | Underline selected text. |
| Font ▸ Outline | | | Outline the selected text. |
| Font ▸ Strikethrough | | | Strike through the selected text. |
| Font ▸ Bigger | Command-+ | | Increase text size. |
| Font ▸ Smaller | Command-– (minus) | | Decrease text size. |
| Font ▸ Kern ▸ Use Default | | | Default character spacing. |
| Font ▸ Kern ▸ Use None | | | No kerning. |
| Font ▸ Kern ▸ Tighten | | | Tighter spacing. |
| Font ▸ Kern ▸ Loosen | | | Looser spacing. |
| Font ▸ Ligature ▸ Use Default | | | Minimal ligatures, if available. |
| Font ▸ Ligature ▸ Use None | | | No ligatures. |
| Font ▸ Ligature ▸ Use All | | | All available ligatures. |
| Font ▸ Baseline ▸ Use Default | | | Default baseline. |
| Font ▸ Baseline ▸ Superscript | | | Superscript. |
| Font ▸ Baseline ▸ Subscript | | | Subscript. |
| Font ▸ Baseline ▸ Raise | | | Raise baseline. |
| Font ▸ Baseline ▸ Lower | | | Lower baseline. |
| Copy Style | Option-Command-C | | "Copies the style attributes of the selected object." (AMBIGUOUS: by position and by macOS convention this is the text/font style copy and may be the last items of the Font submenu; nesting was lost in conversion.) |
| Paste Style | Option-Command-V | | "Pastes the style attributes to the selected object." (Same caveat.) |
| Text ▸ Align Left | Control-Command-{ | | Horizontal text alignment left. |
| Text ▸ Center | Control-Command-\| | | Horizontal text alignment centre. |
| Text ▸ Justify | | | Justified text. |
| Text ▸ Align Right | Control-Command-} | | Horizontal text alignment right. |
| Text ▸ Align Top | Option-Command-{ | | Vertical text placement top. |
| Text ▸ Center Vertically | Option-Command-\| | | Vertical text placement middle. |
| Text ▸ Align Bottom | Option-Command-} | | Vertical text placement bottom. |
| Text ▸ Center Horizontally & Vertically | | | Centre text on both axes. |
| Text ▸ Allow Hyphenation | | | Toggle hyphenation. |
| Copy Object Style | Control-Command-C | | Put the styles of the selected object on the clipboard. |
| Paste Object Style | Control-Command-V | | Apply object styles from the clipboard to the selected objects. |

Colour picker (standard macOS panel) features described: modes Color Wheel, Color Sliders, Color Palettes, Image Palettes, Pencils, Pattern Palettes; opacity slider 0% to 100%; eyedropper that samples any on-screen pixel; user-definable swatch "chits" (drag from the colour well to add; drag to Trash to remove).

### 5.6 Arrange menu

| Item | Shortcut | PRO | Description |
|---|---|---|---|
| Bring to Front | Shift-Command-F | | Move selected objects in front of all others on their layer. |
| Bring Forward (Option alternate of Bring to Front) | Option-Command-F | | Move selected objects forward one step in the ordering. |
| Send to Back | Shift-Command-B | | Move selected objects behind all others on their layer. |
| Send Backward (Option alternate of Send to Back) | Option-Command-B | | Move selected objects backward one step. |
| Lock | Command-L | | Lock selected objects: cannot be moved or edited; selecting shows X marks instead of handles. Exception: label and hierarchical position can still be changed in the outline view. |
| Unlock | Option-Command-L | | Unlock selected objects. |
| Group | Shift-Command-G | | Group two or more selected objects into one. |
| Ungroup | Shift-Command-U | | Separate a group (also dismantles tables and subgraphs). |
| Make Table | Shift-Command-T | PRO | Turn one selected object into a 1 x 1 table; or arrange several selected objects into a table (section 6.1). |
| Make Artboard | Shift-Command-A | PRO | Wrap the selected objects in an artboard. |
| Group as Subgraph | | PRO | Turn the selected objects into a self-contained, collapsible subgraph. |
| Collapse Subgraph | | PRO | Collapse the selected subgraph to a single object, keeping its incoming/outgoing connection lines. Also in the subgraph's contextual menu. |
| Expand Subgraph | | PRO | Expand a collapsed subgraph. |
| Guides ▸ Smart Alignment Guides | | | Toggle smart guides for aligning edges/centres (also help match rotation when Command-dragging a selection handle). |
| Guides ▸ Smart Distance Guides | | | Toggle smart guides for even spacing. |
| Guides ▸ Lock/Unlock Guides | | | Toggle: locked manual guides cannot be moved. |
| Guides ▸ New Horizontal Guide | | | Add a horizontal manual guide across the canvas (printed as "New Horizontal/Vertical Guide"; two items). |
| Guides ▸ New Vertical Guide | | | Add a vertical manual guide. Guides can also be dragged from the rulers; objects' edges/centres snap to guides. |
| Guides ▸ Clear Manual Guides | | | Remove all manual guides from the canvas. |
| Align ▸ Align Left Edges | | | Align selection's left edges. (Align commands mirror the Alignment inspector.) |
| Align ▸ Align Right Edges | | | |
| Align ▸ Align Top Edges | | | |
| Align ▸ Align Bottom Edges | | | |
| Align ▸ Align Vertical Centers | | | |
| Align ▸ Align Horizontal Centers | | | |
| Align ▸ Make Centered Row | | | |
| Align ▸ Make Centered Column | | | |
| Align ▸ Align Edges to Grid | | | |
| Align ▸ Align Centers to Grid | | | |
| Align ▸ Align to Canvas Left Edge | | | |
| Align ▸ Align to Canvas Right Edge | | | |
| Align ▸ Align to Canvas Top Edge | | | |
| Align ▸ Align to Canvas Bottom Edge | | | |
| Align ▸ Align to Canvas Vertical Center | | | |
| Align ▸ Align to Canvas Horizontal Center | | | |
| Align ▸ Make Centered Row to Canvas | | | |
| Align ▸ Make Centered Column to Canvas | | | |
| Align ▸ Offset Vertically by Xpx | | | X = the vertical offset set in the Alignment inspector; default 36 pixels. Menu title shows the current value. |
| Align ▸ Offset Horizontally by Xpx | | | X = the horizontal offset set in the Alignment inspector; default 36 pixels. |
| Grid ▸ Snap to Grid | | | Toggle snap to grid (as in the Grid inspector). |
| Grid ▸ Align Objects to Grid | Option-Command-[ | | Align objects to the grid (as in the Grid inspector). |
| Grid ▸ Size Objects to Grid | | | Mentioned in the prose ("resizes objects to make their edges follow the nearest grid lines") but absent from the listed options. MANUAL INCONSISTENCY. |
| Diagram Layout ▸ Lay Out Entire Canvas | | | Lay out all objects on the canvas per the Diagram Layout and Style inspector settings. |
| Diagram Layout ▸ Lay Out Selection | | | Lay out only the selected objects. |
| Diagram Layout ▸ Object Rank ▸ Default | | | Rank constraint for selected objects (hierarchical layout). |
| Diagram Layout ▸ Object Rank ▸ Minimum | | | |
| Diagram Layout ▸ Object Rank ▸ Maximum | | | |
| Diagram Layout ▸ Object Rank ▸ Same | | | |
| Size ▸ Make Same Width | | | Resize selected objects to the reference object's width. The manual says to "first select the object that has the dimensions you'd like the others to emulate"; how the reference is determined in a multi-selection is not stated. |
| Size ▸ Make Same Height | | | |
| Size ▸ Make Same Size | | | |
| Size ▸ Make Natural Size | | | Make an object's height and width equal. |
| Size ▸ Size to Fit Image | | | For an object with an image: size it just big enough to show the whole image at original size. |

Shortcut collision to note: Option-Command-[ is given for Grid ▸ Align Objects to Grid, while Command-[ is Previous Canvas; these differ, no real conflict.

### 5.7 Inspectors menu

| Item | Shortcut | PRO | Description |
|---|---|---|---|
| Show/Hide Inspectors | Shift-Command-I | | Toggle the Inspectors sidebar (right of the canvas). |
| Reset to Default | | | Restore the inspector sidebar to its default arrangement. |
| Sidebar ▸ Object | Command-1 | | Show Object inspectors: Fill, Stroke, Shadow, Shape, Line, Image, Font, Text Position, Geometry, Alignment. |
| Sidebar ▸ Properties | Command-2 | | Show Properties inspectors: Connections, Action (PRO), Object Data (PRO). |
| Sidebar ▸ Canvas | Command-3 | | Show Canvas inspectors: Canvas Size, Canvas Fill, Background Image, Units, Grid, Diagram Layout and Style, Canvas Data. |
| Sidebar ▸ Document | Command-4 | | Show Document inspectors: Format, Margins, Document Data. |
| Workspaces ▸ Sidebar | F2 | | Inspectors as a sidebar attached to the window (default). |
| Workspaces ▸ Floating | F3 | | Inspectors detached into one floating palette. |
| Workspaces ▸ Palettes | F4 | | Five separate floating palettes: Object, Properties, Canvas, Document, Stencils (initially stacked). |
| Workspaces ▸ (saved custom workspaces) | function key each | | Custom workspaces (made by tearing inspectors off into floating windows and saving) appear at the bottom of this submenu, each with a function key. |
| Workspaces ▸ Edit Workspaces | | | Open the Workspaces window to save inspector arrangements. |

MANUAL INCONSISTENCY: elsewhere in this range the manual cites "Alignment inspector (Command-1)" (consistent) and "Connections properties inspector (Command-3)" (inconsistent with Properties = Command-2 above).

### 5.8 Automation menu (PRO)

| Item | Shortcut | Description |
|---|---|---|
| (installed Omni Automation Plug-Ins) | | Dynamic list at the top of the menu, one item per installed plug-in. |
| Show Console | | Open the Automation Console (JavaScript). |
| Clear Console | Command-K | Clear previous console input/output. |
| Console Text Size ▸ Regular / Medium / Large | | Set console text size. |
| API Reference | | Browse available classes, constructors, functions, properties. |
| Configure | | Open the Automation Configuration window: add/remove/manage plug-ins; security preferences for interaction with external applications. |

### 5.9 Window menu

| Item | Shortcut | PRO | Description |
|---|---|---|---|
| Minimize | Command-M | | Minimise the frontmost window. |
| Zoom | | | Size the window to fit its contents, or return to the previous size. |
| New Window on *filename* | | PRO | Open an additional window on the same document, to view different parts of a canvas or different canvases independently; windows are numbered in the title, for example "(2)"; edits appear live in all windows. |
| Show Previous Tab | Control-Shift-Tab | | Switch to the previous tab (macOS 10.12+). |
| Show Next Tab | Control-Tab | | Switch to the next tab. |
| Move Tab to New Window | | | Move the current tab's document to its own window. |
| Merge All Windows | | | Collect all open windows as tabs in the current window. |
| Stencils | | | Open the Stencil Browser (drag stencils to the canvas; search local stencils and Stenciltown). |
| Bring All to Front | | | Bring all the app's windows to the front. |

### 5.10 Help menu

| Item | Shortcut | Description |
|---|---|---|
| OmniGraffle Help | | Open the on-screen help (this manual). |
| Welcome to OmniGraffle 7 | | Open a Welcome document highlighting new features. |
| Release Notes | | Open a window of release notes for the current build. |
| Sign Up for the Omni Newsletter | | Open the newsletter sign-up web page. |
| Get More Stencils | | Open Stenciltown in the web browser. |
| Open Scripts Folder | | Open the Application Scripts folder (AppleScripts) in the Finder. |
| Contact Omni | | Start a support email; optionally attaches the current document; version and licence info pre-filled. |

### 5.11 Non-menu keys and gestures stated in this range

| Key / gesture | Effect |
|---|---|
| Escape (while editing text) | Accept the text and end editing (variables then display their values). |
| Double-click a text object / shape | Edit its text (shows raw variable tags). |
| Return (while masking an image) | End masking and accept changes. |
| Shift (while masking) | Scale the image. |
| Command + hover image handle (while masking) | Rotate the image; Shift-Command rotates in 15 degree steps. |
| Command-drag a selection handle | Rotate an object (smart alignment guides help match rotation). |
| Option-Command-Arrow | Duplicate the selected object in that direction (listed as PRO "Create Shape ..." in the menu; the Duplicate item's description mentions it without a PRO mark). |
| Left / Right Arrow on a selected object | Nudge (used for manual kerning of text-converted shapes). |
| Shift-click a table cell | Select everything between that cell and the last selected cell. |
| Command-select canvases in the sidebar | Multi-select canvases (changes Print this Canvas to Print Canvases). |
| Click a group/table/subgraph, then click again | First click selects the container; second click selects the member inside. |
| fn + F2/F3/F4 | Workspaces, when function keys are assigned to hardware functions. |
| Control-click / right-click | Contextual menus (templates in Resource Browser; subgraphs: Collapse Subgraph). |

---

## 6. Tables, text to shapes, lines to shapes, find

### 6.1 Tables (PRO)

- A table is "a special kind of group that organizes rows and columns of objects". Cells are ordinary objects (shapes).
- **Create from one shape**: select a single shape, Arrange ▸ Make Table (Shift-Command-T). It becomes a 1 x 1 table. A table is recognisable by grid-like handles on its top, bottom, left and right sides (in addition to ordinary corner handles).
- **Add/remove columns**: drag the right-side table handle outward to add columns, inward to remove (caption: "Drag the left or right handles to create additional columns").
- **Add/remove rows**: drag the bottom table handle down to add rows, inward to remove (caption: "Drag the bottom or top handles to add rows").
- New cells are presumably copies of existing cells (style of new cells is not stated).
- **Create from several objects**: select existing objects, Arrange ▸ Make Table; OmniGraffle "rearranges the objects into rows and columns to the best of its ability" (algorithm not specified).
- **Selection/editing**: cells are selected and edited "just like group members" (click table, then click cell). Shift-click selects the range between the clicked cell and the last selected cell.
- **Resizing a cell**: the rest of the cells in its row and column resize accordingly (row height and column width are shared).
- **Resizing the whole table**: drag the ordinary corner handles.
- **Edit ▸ Tables commands** (require one cell selected): Insert Row (Command-Return; new row immediately before the selected cell's row), Insert Column (Option-Command-Return), Select Row, Select Column.
- **Dismantle**: select the table, Arrange ▸ Ungroup (Shift-Command-U).
- Not stated: merged cells, headers, deleting a specific interior row/column via menu, cell borders, or text flow between cells.

### 6.2 Text to Shapes (PRO)

- Command: Edit ▸ Objects ▸ Convert Text to Shapes, with a text object (or selected text) selected.
- Result: each character becomes a vector shape; the letter shapes are **automatically grouped**.
- A variable-bearing text block is converted using the variable's current value; the variable is lost.
- After conversion each glyph is an ordinary shape:
  - Editable with the Point Editor tool: delete a vector point (select, press Delete), reshape Bezier curves via control handles, drag points.
  - Accepts the full Fill and Stroke inspector options (gradient fills, stroke styles such as a bevelled stroke, Fill Blend Type and Distortion Effect, for example blur/pixelate over an image below).
  - Shape inspector can replace a glyph with any other shape.
  - Individual glyphs can be selected and nudged with arrow keys (manual kerning).
- Contrast stated: on a normal text object, only a single text fill colour, opacity and drop shadow apply to the text; Fill and Stroke inspector changes affect the containing shape, not the glyphs.
- The conversion is one-way (no "convert back" is mentioned; Undo aside).

### 6.3 Lines to Shapes (PRO)

- Command: Edit ▸ Objects ▸ Convert Line to Shape ("Converts the selected line or stroke to an editable shape").
- Drawing note: with the Line tool, click-and-drag when creating a point makes that point a Bezier curve point.
- Result: the line becomes a shape (a path) with an **empty fill**. AMBIGUOUS: whether the resulting path follows the line's centreline (open path) or outlines its stroke width is not stated; the phrase "click and drag vector points to 'open' the path" and the image-mask example suggest a path that can enclose an area. Arrowheads/line labels after conversion are not discussed.
- With the Point Editor tool: vector points appear as blue diamonds; Bezier control handles are red. Drag control handles to edit curves; double-click the path to add a point; select a point and press Delete to remove it; drag points to move them or to "open" the shape; convert points to Beziers.
- With inspectors: add a fill (including gradients), change or remove the stroke, add a shadow (including inner shadow), fill the shape with text or an image.
- Uses given: gradient rule lines; stroke-less lines with inner shadows; custom image masks (open the line shape and place an image in it).

### 6.4 Find panel and regular expressions

- Opened with Edit ▸ Find ▸ Find (Command-F).
- Search text: a literal string, or a regular expression.
- Options for literal search: **Ignore Case**; **Whole Word**.
- Regular expression mode: syntax is that of Apple's NSRegularExpression (ICU regular expressions). When the expression contains groups, a **pop-up menu** chooses whether to select (or replace) the **whole expression** match or **one of the capture groups**.
- **Replace** is supported (the text refers to selecting "or replace" the match), but the Replace controls (Replace, Replace All, replacement string syntax, backreferences) are not described in this range.
- Buttons: **Next** and **Previous** (mirrored by Find Next Command-G and Find Previous).
- Traversal order: "For the purposes of Previous and Next, OmniGraffle considers objects in left-to-right, top-to-bottom order."
- Enter Selection (Command-E) loads selected text into the panel.
- Search scope (current canvas vs whole document; labels vs notes vs data) is not stated in this range.

### 6.5 Subgraphs (PRO), as described in the Arrange menu section

- A subgraph is "a special kind of group that can be expanded to show the hierarchy inside it, or collapsed to make it a single compact object".
- Create: select objects, Arrange ▸ Group as Subgraph; they are enclosed by a subgraph rectangle (itself stylable and labelable).
- Collapse: members are hidden; the subgraph becomes a single object; connection lines that entered or left members are re-attached to the collapsed object. Expand reverses this.
- Members are selected/edited like group members (click, then click again).
- The containing rectangle can be resized, but not smaller than needed to contain its members.
- Disassemble with Arrange ▸ Ungroup.

---

## 7. Implied data model and command list

### 7.1 (a) Properties implied by this material

**Application / user-level state**

- Edition/feature gate: Standard vs Pro (plus trial and viewer-only modes).
- Default template reference; "New document behaviour" setting: open Resource Browser vs use default template.
- Resource library folders: Templates (with subfolders; uncategorised shown as "Miscellaneous"), Stencils, and documents.
- Keyboard shortcut map: user-editable, resettable, exportable/importable as sets.
- Inspector workspaces: built-in Sidebar, Floating, Palettes; user-saved workspaces bound to function keys.
- Last-used export file type (remembered across documents); export size presets (size %, name suffix).
- Find panel state: search string, mode (literal/regex), Ignore Case, Whole Word, regex group selector.
- Spelling settings: check while typing (default on), check grammar with spelling.
- Recent documents list.
- Clipboard flavours: objects, text, images, PDF (with LinkBack data), PNG, TIFF, SVG, script source (AppleScript/JavaScript), magnet arrangement, text style, object style.
- Smart guide toggles (alignment, distance); view "Extras" toggles (possibly per window/document; not stated).
- Automation: installed plug-ins, console, security preferences.

**Document**

- File name (`<%Document%>`); kind: document / stencil / template (`.graffle` / `.gstencil` / `.gtemplate`).
- On-disk file type: zipped single file (default since 7.16), package, legacy uncompressed single file, legacy compressed single file, legacy uncompressed package.
- Read-only flag ("Make documents read-only").
- Image storage mode per image: linked vs embedded ("Copy linked images into document").
- Creator, Modifier (user names); creation date; modification date.
- Document Data: Subject, Copyright, Version, Description, Comments; lists: Authors, Organizations, Languages, Keywords, Projects.
- Ordered list of canvases; total canvas count.
- Shared layers (PRO) owned at document level and referenced by multiple canvases.
- Print settings: page setup, margins (Document ▸ Margins inspector), format (Document ▸ Format inspector), pagination giving page numbers and total pages.
- Undo/redo history.
- Multiple windows/tabs per document (PRO: New Window), each with own canvas selection, scroll, zoom, previous zoom.

**Canvas**

- Name; ordinal number (position in sidebar).
- Size (fixed dimensions, or Infinite Canvas); page breaks derived from page setup.
- Units: ruler units (for example px, ft) and scale (for example 1 in = 1 ft); origin.
- Grid: spacing (Grid inspector), snap to grid on/off, grid visible on/off.
- Manual guides: orientation, position, colour; guides locked flag.
- Canvas Fill (background colour); Background Image.
- Diagram Layout and Style: auto layout on/off, layout settings, applied diagram style.
- Canvas Data: name, note, key-value pairs (no variables read note/key-values).
- Ordered list of layers (ordinary, shared, artboard).
- Selection (objects), and selected layer.

**Layer**

- Name (`<%Layer%>`); visible; printable; locked ("Unlocked" toggle); kind: normal / shared (PRO) / artboard (PRO).
- Ordered (z-order) list of objects. At least one layer per canvas.

**Graphic object (common)**

- Name (`<%GraphicName%>`); note (tooltip; note tag when Extras ▸ Notes on); user data key-value pairs (`<%UserData key%>`).
- Geometry: x, y, width, height (relative to origin, in canvas units); rotation; flipped horizontally/vertically.
- Locked flag; z-order within layer; owning layer.
- Style groups (per the inspector list): Fill (incl. gradients, blend type, distortion effects such as blur/pixelate), Stroke, Shadow (drop/inner), Shape, Line, Image, Font, Text Position (alignment, overflow, margins).
- Text/label: rich text with per-run attributes (font, size, colour, bold, italic, underline, outline, strikethrough, kern, ligature, baseline shift, super/subscript), paragraph alignment (left/centre/right/justify), vertical alignment (top/middle/bottom), hyphenation; embedded variable tags stored in source form and rendered on display.
- Action (PRO; at least URL actions), shown as an action tag when Extras ▸ Actions is on.
- Magnets: list of magnet positions; presets (none; N/S/E/W; N/S; E/W; NE/NW/SE/SW; 8; each vertex; 1-5 per side).
- Diagram rank constraint: Default / Minimum / Maximum / Same.
- Hierarchy role derived from connection lines (parent, children, ancestors, descendants; sibling/aunt/spouse relations).
- LinkBack payload (source app data) for embedded content.

**Shape**

- Shape type (replaceable via Shape inspector); custom path with vector points and Bezier control handles (open or closed); combined-shape provenance (so Uncombine can restore originals); midpoints.
- Image fill: image reference (linked or embedded: PNG, JPEG, GIF, BMP, TIFF, EPS, SVG, PDF, PSD), image mask transform (scale, rotation, offset within the shape).

**Line**

- Points/midpoints (straight or Bezier), line type (document default settable in template), head/tail arrow types (must cover all Graphviz arrow kinds approximately), source and destination connections (object + magnet), labels (line labels are objects that can carry actions and variables), computed length (`<%Length%>` in scaled ruler units).

**Group-like containers**

- Group: ordered members.
- Table (PRO): group with rows x columns grid; shared row heights and column widths; table handles.
- Subgraph (PRO): group with background rectangle, collapsed/expanded state, and line re-routing when collapsed.
- Artboard (PRO): wraps objects; artboard layers; drives "Export from artboards only".

**Export job (parameter object)**

- Format (PNG, JPEG, GIF, BMP, TIFF, PSD, PDF, EPS, SVG, VDX, OO3, graffle/gstencil/gtemplate, HTML image map).
- Area: Entire Document / Current Canvas / All Objects (Current Canvas) / Selection (Current Canvas).
- Flags: transparent background; include non-printing layers; export from artboards only.
- Resolution value + unit (dots per inch / dots per cm; default 72 dpi) for raster formats.
- JPEG quality; EPS preview (None / DOS TIFF).
- Sizes: list of (percent 1-500, name suffix).
- OmniGraffle output: kind, file type (five options), copy linked images, read-only.
- HTML image map: image type.
- Destination: file, or folder when multiple outputs.

**Variable evaluation context**

- Needs: object (geometry, name, user data, line length), layer, canvas (name, number, units/scale), document (name, metadata, creator/modifier, dates, total canvases, pagination), current date/time and time zone; for shared layers, the canvas currently being rendered.

### 7.2 (b) Discrete commands to implement

Identifiers are suggestions; each maps to a menu item or stated action above. "(PRO)" marks Pro-gated commands. Toggles carry boolean state.

**Application**

- `App.About`, `App.CheckForUpdates`, `App.Preferences`, `App.KeyboardShortcuts` (edit/reset/import/export), `App.Quit`
- (Mac/licensing only: In-App Purchase, Free Trial Mode, Licenses, Unlock, Manage Account, Services, Hide, Hide Others, Show All)

**File**

- `File.New`, `File.NewStencil`, `File.NewTemplate`, `File.ResourceBrowser`
- `File.Open`, `File.OpenRecent(n)`, `File.ClearRecent`
- `File.Close`, `File.CloseAll`, `File.Save`, `File.SaveAs`, `File.Duplicate`, `File.Rename`, `File.MoveTo`, `File.MoveToTrash`, `File.RevertTo`
- `File.PlaceImage`
- `File.Export(params)` (see export job above)
- `File.SubmitToStenciltown`
- `File.UpgradeFile`, `File.ChangeFileType(singleFile | package | legacy)`
- `File.PageSetup`, `File.Print`, `File.PrintCanvases(selection)`
- Import paths: `Import.Image`, `Import.PDFAsObjects`, `Import.Outline(style, columnMap, notesColumn, destination)`, `Import.Visio` (PRO), `Import.Dot`, `Import.FolderStructure`, `Import.Framework`, `Import.XcodeProject`, `Import.PSD`

**Resource browser / templates**

- `Template.SetDefault`, `Template.SetNewDocumentBehaviour(openBrowser | useDefault)`, `Template.Edit`, `Template.EditCopy`, `Template.NewDocumentFrom`, `Template.ShowInFileManager`
- `DiagramStyle.Apply(template)`

**Edit: basics**

- `Edit.Undo`, `Edit.Redo`, `Edit.Cut`, `Edit.Copy`
- `Edit.CopyAs(PDF | PNG | TIFF | SVG | AppleScript | JavaScript)`
- `Edit.Paste`, `Edit.PasteInPlace`, `Edit.PasteAndMatchStyle`
- `Edit.DuplicateMaintainLayers`, `Edit.Delete`, `Edit.SelectAll`

**Edit: selection**

- `Select.SimilarObjects`, `Select.ConnectedObjects`, `Select.Ancestors`, `Select.Descendants`
- `Select.ShapeLeft`, `Select.ShapeRight`, `Select.ShapeAbove`, `Select.ShapeBelow`
- `Create.ShapeLeft`, `Create.ShapeRight`, `Create.ShapeAbove`, `Create.ShapeBelow` (PRO)

**Edit: outlining**

- `Outline.AddChild`, `Outline.AddSibling`, `Outline.AddAunt`, `Outline.AddParent`, `Outline.AddSpouse`, `Outline.Indent`, `Outline.Outdent`

**Edit: canvases and layers**

- `Canvas.New`, `Canvas.Duplicate`, `Canvas.Delete`, `Canvas.Next`, `Canvas.Previous`
- `Layer.New`, `Layer.NewFromSelection`, `Layer.NewShared` (PRO), `Layer.NewArtboard` (PRO), `Layer.Duplicate`, `Layer.MergeDown`, `Layer.Delete`, `Layer.DeleteFromAllCanvases` (PRO)
- `Layer.ToggleVisible`, `Layer.TogglePrintable`, `Layer.ToggleUnlocked`, `Layer.ToggleShared` (PRO), `Layer.ToggleArtboard` (PRO)
- `Layer.SelectAllInLayer`, `Layer.MoveSelectionToLayer`

**Edit: tables (PRO)**

- `Table.Make`, `Table.InsertRow`, `Table.InsertColumn`, `Table.SelectRow`, `Table.SelectColumn`
- Interactive: add/remove rows and columns by handle drag; resize cell (propagates to row/column); resize table.

**Edit: magnets**

- `Magnets.Copy`, `Magnets.Paste`, `Magnets.Delete`
- `Magnets.SetPreset(none | nsew | ns | ew | diagonals | eight | eachVertex | perSide(1..5))`

**Edit: objects (PRO)**

- `Shapes.Unite`, `Shapes.Intersect`, `Shapes.Subtract`, `Shapes.Uncombine`
- `Object.ConvertTextToShapes`, `Object.ConvertLineToShape`, `Object.RemoveMidpointsAndResetHandles`
- `Object.FlipHorizontally`, `Object.FlipVertically`
- `Image.BeginMask`, `Image.EndMask` (not marked PRO)

**Edit: variables**

- `InsertVariable(Canvas | Layer | Document | Date | CreationDate | ModificationDate | Creator | Modifier | PageNumber | TotalPages | CanvasNumber | TotalCanvases | X | Y | Width | Height | Length | GraphicName)`

**Edit: find, spelling, text transforms**

- `Find.ShowPanel`, `Find.Next`, `Find.Previous`, `Find.EnterSelection`, `Find.Replace` / `Find.ReplaceAll` (implied, not detailed), `View.ScrollToSelection`, `View.ZoomToSelection`
- `Spelling.ShowPanel`, `Spelling.CheckDocumentNow`, `Spelling.ToggleCheckWhileTyping`, `Spelling.ToggleCheckGrammar`
- `Text.MakeLowerCase`, `Text.MakeUpperCase`, `Text.Capitalize`
- `Edit.EditLinkBackItem` (platform-specific), Start Dictation and Emoji & Symbols (system features)

**View**

- `View.ToggleTabBar`, `View.StartPresentation` (PRO)
- `View.ZoomIn`, `View.ZoomOut`, `View.ZoomActualSize`, `View.ZoomToSelection`, `View.PreviousZoom`, `View.FitInWindow`
- `View.ToggleActions`, `View.ToggleGridLines`, `View.ToggleGuideLines`, `View.ToggleMagnets`, `View.ToggleNotes` (PRO), `View.ToggleOrigin`, `View.TogglePageBreaks`, `View.ToggleRulers`, `View.ToggleMovementHandles`
- `View.ToggleSidebar`, `View.SidebarContents(Layers | Guides | Outline | Selection)`
- `View.CustomizeToolbar`, `View.ToggleToolbar`, `View.ToggleFullScreen`

**Format**

- `Format.ShowFonts`, `Format.ShowColors`
- `Font.Bold`, `Font.Italic`, `Font.Underline`, `Font.Outline`, `Font.Strikethrough`, `Font.Bigger`, `Font.Smaller`
- `Font.Kern(default | none | tighten | loosen)`, `Font.Ligature(default | none | all)`, `Font.Baseline(default | superscript | subscript | raise | lower)`
- `Format.CopyStyle`, `Format.PasteStyle` (text style), `Format.CopyObjectStyle`, `Format.PasteObjectStyle`
- `Text.AlignLeft`, `Text.AlignCenter`, `Text.Justify`, `Text.AlignRight`, `Text.AlignTop`, `Text.CenterVertically`, `Text.AlignBottom`, `Text.CenterBoth`, `Text.ToggleHyphenation`

**Arrange**

- `Arrange.BringToFront`, `Arrange.BringForward`, `Arrange.SendToBack`, `Arrange.SendBackward`
- `Arrange.Lock`, `Arrange.Unlock`, `Arrange.Group`, `Arrange.Ungroup`
- `Arrange.MakeTable` (PRO), `Arrange.MakeArtboard` (PRO), `Arrange.GroupAsSubgraph` (PRO), `Arrange.CollapseSubgraph` (PRO), `Arrange.ExpandSubgraph` (PRO)
- `Guides.ToggleSmartAlignment`, `Guides.ToggleSmartDistance`, `Guides.ToggleLock`, `Guides.NewHorizontal`, `Guides.NewVertical`, `Guides.ClearManual`
- `Align.LeftEdges`, `Align.RightEdges`, `Align.TopEdges`, `Align.BottomEdges`, `Align.VerticalCenters`, `Align.HorizontalCenters`, `Align.CenteredRow`, `Align.CenteredColumn`, `Align.EdgesToGrid`, `Align.CentersToGrid`, `Align.CanvasLeft`, `Align.CanvasRight`, `Align.CanvasTop`, `Align.CanvasBottom`, `Align.CanvasVerticalCenter`, `Align.CanvasHorizontalCenter`, `Align.CenteredRowToCanvas`, `Align.CenteredColumnToCanvas`, `Align.OffsetVertically`, `Align.OffsetHorizontally`
- `Grid.ToggleSnap`, `Grid.AlignObjects`, `Grid.SizeObjects` (mentioned in prose only)
- `Layout.EntireCanvas`, `Layout.Selection`, `Layout.SetRank(default | minimum | maximum | same)`
- `Size.SameWidth`, `Size.SameHeight`, `Size.SameSize`, `Size.NaturalSize`, `Size.FitImage`

**Inspectors / workspaces**

- `Inspectors.Toggle`, `Inspectors.ResetToDefault`, `Inspectors.Show(Object | Properties | Canvas | Document)`
- `Workspace.Select(Sidebar | Floating | Palettes | custom)`, `Workspace.Edit`

**Automation (PRO)**

- `Automation.RunPlugin(id)`, `Automation.ShowConsole`, `Automation.ClearConsole`, `Automation.ConsoleTextSize(regular | medium | large)`, `Automation.APIReference`, `Automation.Configure`

**Window**

- `Window.Minimize`, `Window.Zoom`, `Window.NewOnDocument` (PRO), `Window.PreviousTab`, `Window.NextTab`, `Window.MoveTabToNewWindow`, `Window.MergeAll`, `Window.Stencils`, `Window.BringAllToFront`

**Help**

- `Help.Manual`, `Help.Welcome`, `Help.ReleaseNotes`, `Help.Newsletter`, `Help.GetMoreStencils`, `Help.OpenScriptsFolder`, `Help.ContactSupport`

### 7.3 Summary of flagged ambiguities and inconsistencies

1. Standard/Pro check marks in the export and import tables were lost; edition for PSD, OO3, SVG import, DOT, Xcode, framework and folder import is unknown from this text.
2. `<%CanvasNumber of %TotalCanvases %>`: stated not to work in one chapter, given as a working example in another.
3. Edit ▸ Insert Variable: creates a new text object vs inserts into text being edited.
4. Dates/creator/modifier: from document XML vs from the file system.
5. Date format example uses lowercase `date`; no stated default format; no example for CreationDate/ModificationDate formatting.
6. Find Previous printed as Shift-Command-D.
7. Insert Column description repeats the Insert Row wording.
8. "Connections properties inspector (Command-3)" vs Properties = Command-2.
9. Grid submenu: "Size Objects to Grid" described but not listed.
10. Nesting of Copy Style / Paste Style (Format vs Format ▸ Font) and of Select All in Layer / Move Selection to Layer (Layers vs Layer Settings).
11. Multi-size export filenames: project name vs canvas name.
12. Visio import: "prompted to save as a stencil" for all Visio files or only stencil files.
13. DOT: node `shape` values, `style` values and layout behaviour are not enumerated.
14. HTML image map: selectable image types not listed. Find panel: replace controls and search scope not described.
15. Line to Shape: centreline path vs outlined stroke not specified.
16. Diagram style: whether the template's canvas background is applied is not stated.
17. Total Pages: per canvas or whole document is unclear.
18. New Resource description mentions a "diagram style" item; only New Stencil and New Template are listed.
