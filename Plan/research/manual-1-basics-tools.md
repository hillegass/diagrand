# OmniGraffle 7 feature inventory, part 1: basics, sidebar, artboards, tools

Source: `manual.txt` lines 356-2826 (OmniGraffle 7 Reference Manual for macOS, updated for v7.18.2).
Chapters covered: Introduction, Basic Concepts, Basic Setup and Configuration, Drawing Basics,
Diagramming Basics, Managing Canvases/Layers/Objects in the Sidebar, Using Artboards, Using the Tools.

Conventions used here:

- **[PRO]** = the manual labels the item Pro-only. Unmarked = available in Standard and Pro.
- **(L123)** = line number in `manual.txt` where the statement is made.
- **AMBIGUOUS / CONFLICT / NOT STATED** = the manual is unclear, self-contradictory, or silent in
  this line range. Nothing in this file is invented; inferences are labelled "Inferred".
- Key names are macOS names as printed (Command, Option, Control, Shift). The Linux mapping is a
  design decision for the clone and is not addressed by the manual.

---

## 1. Editions and the Pro feature list

The manual states that it describes features common to Standard and Pro and flags Pro-only ones (L472).
Complete Pro-only list as given (L478-500):

1. Omni Automation (scripting with JavaScript)
2. Artboard Layers and Objects
3. The Artboard tool
4. Convert text and lines to shapes
5. Text offsets and rotation
6. Assign Actions to objects (interactive prototypes)
7. AppleScript support
8. Display object ID numbers in the Sidebar
9. Object fill blending
10. Distortion effects
11. Geometry left-center-right
12. Vertex Point Geometry
13. Define how objects appear on the canvas when at 100% zoom
14. Share layers between canvases
15. Add and remove shape, line, and text styles to the Favorite Style section of the Style Well
16. Combine shapes to create custom shapes and clipping paths
17. Add Notes to and assign key-value pairs to objects
18. Display Notes when mousing over objects on the canvas
19. Create tables and subgraphs
20. Work with multiple editing windows open
21. Visio support
22. Presentation Mode
23. Export layered files as layered Photoshop (.psd)

Additional Pro-only items flagged elsewhere in this range:

- Converting vector points to Bezier curves with the Point Editor (L398, L2675).
- Point Editor on shapes made with the Shape tool (Standard is limited to Line-tool lines and Pen-tool shapes) (L2636, L2654, L2673).
- Exporting/importing keyboard shortcut sets ("Sharing Keyboard Sets (PRO)") (L1138).
- Presentation preference pane (L1060).
- Help-tag option for showing notes/metadata on mouse-over (L972).
- Object ID Numbers preference (L975).
- Action inspector (creating actions). Standard users can still *use* the Action Browse tool on files made in Pro (L2825).

---

## 2. Concepts and vocabulary (glossary)

Definitions are the manual's, tightened. (L530-615 unless noted.)

| Term | Definition |
|---|---|
| Document / Project | The file. The manual calls documents "OmniGraffle Projects". A project always contains at least one canvas and one layer (L535, L620). |
| Canvas | The drawing area. A project has one or many canvases; each canvas has its own properties (size, units, grid, fill, etc.) set in the Canvas inspectors, independent of other canvases (L560, L851). At least one canvas must exist; the last one cannot be deleted (L633). |
| Layer | Container for objects on a canvas. A canvas must have at least one layer (L1996). Four kinds listed: Standard, Shared [PRO], Artboard [PRO], Shared Artboard [PRO] (L568-574). Canvases can contain multiple layers of any type (L576). |
| Standard Layer | Basic layer type, both editions. Unique to its canvas; contents cannot be shared with other canvases (L1914). |
| Shared Layer [PRO] | A layer whose objects appear on multiple canvases; a change to any copy applies to all copies (L570, L2104, L2124). |
| Artboard Layer [PRO] | A layer that holds artboard objects (L572). |
| Shared Artboard Layer [PRO] | An artboard layer shared with other canvases in the document (L574). No further behaviour is described in this range. |
| Artboard [PRO] | Glossary wording: "a special type of layer whose objects define an export area, or act as a container, for objects on standard or shared layers higher up in the layer stack" (L531). Elsewhere the *objects* on an artboard layer are called Artboard Objects (L2139). |
| Layer Stack | The order layers appear in the sidebar; higher layers draw in front of lower ones (L579, L1725). |
| Object Stack | Per-layer ordering of objects; objects stack in the order drawn, regardless of position on the canvas (L809-812). |
| Canvas Stack | Ordering of canvases in the sidebar (L801, L848). |
| Object / Shape | Anything drawn on the canvas: a shape (Shape or Pen tool), a line (Line tool), a text block or line label (Text tool); in Pro also artboards (L585-586). Images dragged in become "a new shape containing the image" (L1733). |
| Line | Standalone object or a connector between two or more shapes. Styled with the Stroke inspector; type, ends and hops set in the Line inspector (L581). |
| Stroke | The line bordering an object; also the styling of a Line-tool line (L605). |
| Bounding Box | Rectangle defining the space an object (or a multi-object selection) occupies; has eight handles (four corners, four edge midpoints) used for resizing (L533, L771). |
| Movement Handle | Optional round handle at the centre of the bounding box, enabled by View > Movement Handles; drag it to move the object (L583, L1199). |
| Group | Two or more objects bound together; selected, moved and styled as a unit. Styles applied to a group are assigned to each member (L539). No limit on member count; groups can nest ("subgroups") (L1263). |
| Subgraph [PRO] | A special group that can be expanded to show the hierarchy inside it or collapsed into a single compact object (L607). |
| Table [PRO] | A special group that organises rows and columns of objects (L609). |
| Magnet | A special spot on a shape that attracts connection lines (L2762). See section 11. |
| Guides | Ruler Guides (dragged from rulers, pink by default) and Smart Guides (light blue by default, appear while aligning). Smart Guides are subdivided into Smart Alignment Guides and Smart Distance Guides (L543-545, L1258, L2019). |
| Ruler | Along the top and left of the canvas; reflect the Units inspector settings, initially from the template (L588). |
| Ruler Origin Point | Where the rulers meet (upper-left); the 0,0 from which ruler measurements originate (L689). |
| Inspector | Panel for styling objects, defining the canvas and units, and setting document properties (L550). |
| Inspector Bar / Inspector sidebar | Right-hand sidebar with tabs of inspectors (L552). |
| Sidebar | Left-hand sidebar for managing canvases, layers, objects, guides, outline, selection (L590). |
| Stencil | A reusable shape (simple or complex/multilayered) dragged onto the canvas from the Stencil Browser (L601). File extension `.gstencil` (L943). |
| Stencil Browser | UI for accessing stencils. Default location: right sidebar; can be moved (L603). |
| Template | A file type holding base settings (e.g. canvas size, units) used when creating new documents (File > New). A template's styles can also be applied to an existing diagram via Format > Choose Diagram Style (L611-612). File extension `.gtemplate` (L943). |
| Toolbar | Region along the top of the window; holds sidebar/inspector toggle buttons and other buttons (L614). |
| Tool Palette | The set of tools in the middle of the toolbar (L615). |
| Style Well | Control immediately left of the Tool Palette; pop-up menu plus preview of the shape/line/text the active drawing tool will create (L2486). |
| Style Tray | Row of Style Swatches at the bottom of the Inspector sidebar (L1681). |
| Style Swatch ("chit") | A draggable token representing all style properties of the selection, or one inspector's worth of them (L1684). |
| Keyboard Shortcut | A key combination invoking a menu command, or a single character/number key selecting a tool (L564). |
| Help Tag | Small tag shown while moving/resizing an object giving exact new location or size (L970). |
| Diagram Style | Styles that can be applied to objects on a canvas from a template (L669, L612). Details are outside this range. |
| Auto layout | Canvas setting that keeps diagram objects evenly spaced and reflows them when the style changes or items are added (L1400). |
| Data variable | A snippet entered in a label/text object that inserts other text (L459; chapter is outside this range). |
| Parent / child | When a line connects two objects, the object at the line's source is the parent of the object at the destination. Used by the Outline view and automatic layout (L2609). |

---

## 3. Window anatomy

Four main areas: Toolbar (top), Sidebar (left), Inspectors (right), Canvas (centre) (L516-523).

### 3.1 Toolbar

- Contains buttons to open/close the left Sidebar and the Inspector sidebar, plus the Tool Palette at its centre (L614, L756). The Style Well sits immediately left of the Tool Palette (L2486).
- Buttons named in this range: Hide/Show Sidebar, New Layer, New Canvas, Bring to Front, Send to Back, Stencils (when the Stencil Browser is a popover), New Artboard Layer [PRO] (optional), Start Presentation [PRO] (optional) (L826, L831, L414, L1158, L1721, L2044).
- Title area: document icon, then filename; if the file has more than one canvas the filename is followed by a colon and the current canvas name (L762). Command-click on the document icon shows a menu with the file's location path (L765).
- Customisation: View > Customize Toolbar, or Control-click on the toolbar > Customize Toolbar. A sheet shows available buttons to drag up into the toolbar; buttons can be reordered; dragging a button off the toolbar removes it; dragging the bottom row (the default set) up resets the toolbar; Done closes the sheet (L1158-1163, L2242).
- A preference controls whether the toolbar is shown in full-screen mode (L979).

### 3.2 Canvas area

- Rulers along the left and top; View > Rulers (Command-R) toggles them (L687).
- Zoom controls "just beneath the canvas": zoom-out button, zoom-in button, a zoom magnification pop-up showing the current level with preset levels, double-click the pop-up to type a custom value, and a Fit in Window toggle button (turns grey when on; canvas then always fits the window; click again to turn off) (L2795-2802). Preset values are NOT STATED.
- Context menu on a ruler: hide/show Rulers and Guides, change Ruler Units (shows current unit next to the item) (L731, L737).
- Context menu on the canvas: add or duplicate Canvases and Layers (Layers > New Layer, Duplicate Layer, Delete Layer, New Shared Layer [PRO]), control Grid and Guides, Ruler Units (L734, L1960, L1973, L1992, L2110).

### 3.3 Left Sidebar

General (L1861-1902):

- Four tabs, switched by buttons at the top or shortcuts:
  - Layers: Option-Command-2
  - Guides: Option-Command-3
  - Outline: Option-Command-4
  - Selection: Option-Command-5
- Hide/show sidebar: toolbar button, View > Hide/Show Sidebar, or Option-Command-1. Also View > Show Contents > Layers (L1718).
- Default tab for a new project: Layers (L1876).
- Sidebar width is adjustable by dragging the gap between the sidebar and the vertical ruler; long names are truncated for display only (L2012).
- Context menu (Control-/Right-click in the sidebar):
  - "Use small icons" (compact rows) (L1893).
  - "Show Canvas Page Count": toggles display of the number of printed pages each canvas requires. Computed from Page Setup page dimensions, Canvas Size and Units (Canvas inspector), and Margins (Document inspector) (L1897).
  - New Layer, New Shared Layer [PRO], New Artboard Layer [PRO], Duplicate Layer, Delete Layer, Delete Canvas, Layer Settings > Shared Layer [PRO], "Delete (layer name) from All Canvases" [PRO] (L630, L1959, L1972, L1991, L2109, L2116, L2133, L2700).
- Bottom of sidebar: Search field plus an Action menu.
  - Search: filters objects by a text string, narrowing as you type. The magnifying-glass menu restricts the match to any of Name, Notes, Data, Text (individually toggled), and lists recent searches (L1899-1901).
  - Action menu items named: Delete Canvas, New Layer, Duplicate Layer, Delete Layer, New Horizontal Guide, New Vertical Guide, New Topic, "Delete (layer name) from All Canvases" [PRO] (L631, L1961, L1974, L1993, L2026, L2068, L2133). The menu appears to be tab-sensitive (Inferred).
- Preference: show object ID numbers as an extra column [PRO] (L976).
- Preference: newly created canvases and layers have their default names highlighted for immediate editing (L991).

#### Layers tab (L1904-2015)

Lists everything in the project as a tree: canvases > layers > objects (groups, subgraphs and tables expandable via disclosure triangle to show members and subgroups) (L1275-1278, L1906).

Row contents:

- Canvas row: square Canvas Preview (shows everything on all *visible* layers of that canvas) and name. Selected canvas preview has a light blue highlight (L624, L1931).
- Layer row: square Layer Preview (shows objects on that layer, even if the layer is hidden), name, and three state icons to the right of the name (L1931-1943):
  1. Visible / Hidden (eye / slashed eye)
  2. Printable / Not printable (printer / slashed printer)
  3. Unlocked / Locked (open / closed padlock)
- Left of the layer's disclosure triangle: the active-layer indicator (L1946-1949):
  - pencil = this is the layer being worked on (the active layer)
  - slashed pencil = the selected layer is locked; nothing can be added or changed
  - pencil inside a box = an object is selected on this editable layer
  - Clicking just to the left of a layer preview makes that layer the active one (L1729).
- Layer type colouring: empty Shared layers have an orangish-brown row background and their objects use the same colour as highlight; empty Artboard layers have a red background and their objects a red highlight. The previews get an orange / red tint (L1917, L1920, L2119, L2305).
- Object rows: default names come from the shape type (e.g. "Rectangle") (L2009, L2302).

Operations:

- Select a canvas by clicking its name or preview; that canvas becomes the working canvas (L624).
- Rename canvas, layer or object: double-click the name, type, confirm (L2003-2009).
- Default names: "Canvas 1", "Canvas 2", ...; "Layer 1", "Layer 2", ...; "Artboard Layer 1" (L2000, L2157).
- Reorder canvases: drag up/down (L848).
- Reorder layers: drag up/down. There are no keyboard shortcuts or toolbar buttons for layer ordering (L839).
- Reorder objects within a layer: drag; an insertion bar shows the drop position (L821).
- Drag layers and objects from one canvas to another (move). Option-drag duplicates into the target canvas or layer (L853, L1967).
- Drag an object into a group in the sidebar to add it to that group (L1288-1291). With a Subgraph or Table expanded, objects can be dragged into or out of it [PRO] (L1278).
- Delete a canvas: Delete key with the canvas selected; Edit > Canvases > Delete Canvas; context menu Delete Canvas; Action menu Delete Canvas (L626-631).
- Layer operations: see section 6.

#### Guides tab (L2017-2059)

- Lists only Ruler Guides (Smart Guides cannot be managed here) (L2019). Inferred from the screenshots and the cross-canvas drag: guides are listed per canvas.
- Each guide row has a colour pop-up at the right that opens the system Colors window to recolour that guide (L2029).
- Action menu: New Horizontal Guide, New Vertical Guide (L2026).
- Select a guide and press Delete to remove it (L2057).
- Drag a guide from one canvas onto another canvas in the sidebar to put it on that canvas at the same position (L2051). AMBIGUOUS: the heading says "Copying" but the text does not say whether the original stays.
- "Add, position, and change the colors" is the stated purpose (L595, L1867); how a position is edited numerically in this tab is NOT STATED.

#### Outline tab (L2061-2085, L1432-1475)

- Shows the shapes on the canvas arranged hierarchically according to the lines connecting them. Editing the outline creates and connects shapes on the canvas with matching text labels (L2063-2065).
- Empty state: a "Click to add a topic" placeholder; clicking it creates an item labelled "Topic" and simultaneously a shape labelled "Topic" on the canvas, with its text selected for typing (L1440-1444). Action menu > New Topic starts a new outline (L2068).
- Keys:
  - Return: finish the current item and create a peer (same indentation level; beyond the top level, peers are connected from the same parent) (L2073, L1444).
  - Tab: indent the selected item, making it a child of the item above; a connection line is drawn from parent to child (L2074).
  - Shift-Tab: outdent, making it a peer of its former parent (L2075).
  - Escape: accept the text / switch between selecting an item and editing its text (L2076, L1454).
  - Command-Return: turn editing on and off for the selected item (L1454).
  - More commands live in Edit > Outlining (outside this range) (L2078).
- Drag to rearrange; children travel with a dragged parent; a blue line shows the drop location and indentation level (L2080).
- A group, table or subgraph is a single outline item; its contents are not shown unless ungrouped (L2083).
- Limits acknowledged by the manual: objects with more than one parent, lines connected to other lines, and circular ancestry cannot be represented faithfully; the tab "tries its best" (L2085). The fallback rules are NOT STATED.
- The manual recommends turning on Auto layout while outlining (L2065).

#### Selection tab (L2087-2100, L1698-1701, L1784)

- Lists all the different kinds of objects on the canvas (lines, labels, shapes, ...) grouped by their styles; each entry is a preview representing all objects sharing that style combination. Clicking an entry selects all matching objects at once (L1698-1701).
- Top row: small Style Selection toggle buttons, one per style category that can be set on shapes; all on by default. Turning categories off coarsens the grouping (fewer, more compact entries). Example given: only "Stroke" on shows the distinct stroke styles (L2092-2097). The exact list of buttons is NOT STATED in this range (image alt also calls the tab a "Selection Matrix" and "Contents inspector").
- Pop-up below the buttons: choose an individual canvas or "All Canvases" as the scope (L2098).

### 3.4 Inspector sidebar (right)

- Tabs: Object, Properties, Canvas, Document; the Stencil Browser sits at the far right of the tab bar by default (L552-562, L884). (The text says "four tabs"; the Stencil Browser is described as an additional item on the tab bar.)
- Shortcuts stated: Command-1 Object inspectors (L1178); Command-2 reaches the Action inspector, i.e. the Properties tab (L2818); Command-3 Canvas inspectors (L1392). The Document tab shortcut is NOT STATED in this range. Shift-Command-I hides/shows the Inspector bar (L1891). Menu: Inspectors > Object / Canvas (L637, L1753).
- Selecting an object on the canvas automatically switches the sidebar to the Object tab (L1307, L2536).
- Option-click an inspector's disclosure triangle or title: opens that inspector and collapses the others in the tab (L1180).
- With two or more objects selected, Object and Properties inspectors apply changes to all selected objects (L558).
- Inspectors can be rearranged and "torn off" into custom Workspaces (L905-906; detail outside this range).
- Preference: hide inspectors that do not apply to the current selection (L981).

Inspectors named in this range and what the text says about them:

| Tab | Inspector | Stated contents |
|---|---|---|
| Object | Fill | Fill Type pop-up (types named: Linear Gradient, No Fill; others outside range); colour swatches; Fill Color menu; for gradient, Beginning and Ending colour menus (L1314, L1648-1654, L1788) |
| Object | Stroke | Stroke width (pt), colour (L1319, L1660, L1762) |
| Object | Shadow | Named only (L747, L2488) |
| Object | Shape | Shape Selection button opening a popover of shapes (rectangle top-left; includes an "iOS App Icon" shape); Corner radius (pt). Single click changes the selected object's shape; double-click with a drawing tool active sets the tool's shape (L1183, L1666, L2253-2259, L2307) |
| Object | Line | Line type (Straight, Curved, Orthogonal, Bezier); Line Tail and Line Head pop-ups; a scale (%) field under each; Line Hops pop-up (L1360-1366, L1626, L2600) |
| Object | Image | Size, scaling, opacity of an image in a shape (L1737) |
| Object | Font | Font, colour well (L1675) |
| Object | Text Position | Named only (L1833, L2488) |
| Object | Geometry | Top row: x and y position relative to the canvas origin; middle row: width and height; bottom row: rotation, flip horizontal, flip vertical. For line labels: a position slider along the line and an orientation setting (L1195, L1797-1810) |
| Object | Alignment | Align buttons (e.g. Align Vertical Centers, Align Horizontal Centers) and spacing between objects vertically/horizontally (L1208, L2333) |
| Properties | (connections) | How and where lines connect to objects ("Connections inspector", L2774) |
| Properties | Notes / Object Data [PRO] | Notes and key-value metadata (L556, L973) |
| Properties | Action [PRO] | Assign actions to objects (L556, L2818) |
| Canvas | Canvas Size | Canvas Mode (Fixed/Flexible/Infinite) and printing options for the canvas (L640) |
| Canvas | Canvas Fill | Fill colour or pattern for the canvas (L648) |
| Canvas | Background Image | An image used as canvas background (L652) |
| Canvas | Units | Ruler Units, Scale, Origin (L661, L692, L729) |
| Canvas | Grid | Major and minor grid spacing ("Major Grid Steps" is named), grid colour, snap to grid (L665, L682) |
| Canvas | Diagram Layout and Style | Auto layout on/off, how connected objects flow, apply diagram styles; "Hierarchical" is the default style named (L669, L1397) |
| Canvas | Canvas Data | Canvas name, descriptive note, key-value metadata (L675) |
| Document | (save settings) | How the file is saved (L562) |
| Document | Margins | Printer margins (L562, L746, L1897) |
| Document | Document Data | Document-wide metadata, exposed to Spotlight (L878) |

The manual says "There are 10 Object inspectors" (L1635). The ten rows above under "Object" are the ones named in this range; that they are exactly the ten is Inferred. The Style Well passage lists eight of them (Fill, Stroke, Shadow, Shape, Line, Font, Text Position, Geometry) (L2488). A "Type" inspector is also mentioned in passing ("Object, Type, and Properties inspectors", L2592, L2632) with no further detail; "Size" appears in the units list (L743) and may be a synonym for Canvas Size (AMBIGUOUS).

### 3.5 Style Tray (bottom of the Inspector sidebar)

- Left: one "All Styles" swatch combining every style property of the selected object. Right: a group of swatches, one per inspector (L1684).
- Hovering a swatch shows a pop-up listing the style properties it carries (L1689).
- Drag a swatch onto an object on the canvas to apply those styles (L1687-1692).
- Swatches can be dragged from one canvas to another; this works for canvas-level styling too (example: applying one canvas's Canvas Fill to other canvases) (L859).

### 3.6 Style Well (left of the Tool Palette)

- Applies when the Shape, Line, Text, Pen or Artboard tool is selected; shows a preview of what the tool will draw (L2486).
- Clicking opens a menu/popover in three sections (L2493-2520):
  1. **Current Style**: the last style set with the selected tool, or the style as currently configured in the Object inspectors.
  2. **Favorite Styles**: default styles shipped with the app, filtered by the selected tool (e.g. line styles for the Line tool).
     - [PRO] Add: Control-click an entry in Canvas Styles > "Add to Favorites", or drag it from Canvas Styles into Favorite Styles.
     - [PRO] Remove: Control-click a favourite > "Remove from Favorites".
  3. **Canvas Styles**: styles of shapes, lines and text already drawn on the canvas, for reuse.
- Choosing an entry makes it the default style for that drawing tool (L2520).

### 3.7 Stencil Browser placement

Preference (General > Stencil Browser): Left Sidebar, Right Sidebar (default), Popover (opened from a Stencils toolbar button), Floating Window (L404-420, L984-989). Double-clicking a stencil set opens it in its own floating window, so several sets can be open at once (L421).

### 3.8 Resource Browser

File > Resource Browser (Shift-Command-N): browse templates (folders under "Templates") and stencils; Action menu has "Set as Default" (for a template) and "Add Resources to Library" (file picker for `.gstencil` / `.gtemplate`, multi-select with Command-click) (L923-946).

---

## 4. Canvas model

### 4.1 Canvas modes (Canvas Size inspector) (L388-392, L640-646)

| Mode | Stated behaviour |
|---|---|
| Fixed | Width and height set to a specific size, e.g. 1024 x 768 px. |
| Flexible | Expands in a specified direction (up, down, left, or right) "to suit your needs". Whether several directions can be enabled at once, and what triggers expansion or shrinking, is NOT STATED in this range. |
| Infinite | Extends infinitely in all directions. Rulers extend into negative coordinates (L698). There are no canvas bounds (L2057). |

The Canvas Size inspector also holds the printing options for the canvas (L640). The Canvas inspectors summary adds "choose whether the canvas automatically expands when working on the canvas" (L560).

### 4.2 Origin (L689-706)

- Ruler Origin Point is the upper-left corner where the rulers meet; coordinates 0,0.
- "Canvas Origin" is described as "the point from which the canvas expands when autosizing", historically the top-left corner (L696).
- Change the origin by dragging from the corner square where the rulers meet (drags out "Origin Guides" and repositions the rulers), or by typing Origin values in the Units inspector (L692, L700-703).
- Click the origin corner to reset to 0,0; click again to return to the previous position (toggle) (L692, L706).
- On an Infinite canvas the origin can be any value including negative (e.g. 0,-100) (L698).
- The manual describes dragging as moving the origin "temporarily" (L700). AMBIGUOUS whether a dragged origin is persisted identically to the inspector value.

### 4.3 Units and scale (Units inspector) (L708-749)

Ruler Units options:

- Pixels (px)
- Points (pt) *
- Picas (p)
- Millimeters (mm)
- Centimeters (cm) *
- Meters (m)
- Kilometers (km)
- Inches, fractional (" or in *)
- Inches, decimal (in)
- Feet (ft or ')
- Yards (yd)
- Miles (mi)

`*` = "will print true to size when selected" (L727). AMBIGUOUS: the asterisk on the fractional-inches line is placed mid-parenthesis.

- Custom Scale: e.g. 1 inch on canvas = 10 feet, or 100 pixels = 93 million miles (L729). So a scale is a pair (canvas quantity + unit, represented quantity + unit).
- Ruler units also changeable from the ruler context menu and the canvas context menu (L731-734).
- Inspectors that display values in the canvas's ruler units: Geometry, Alignment, Size, Grid, Diagram Layout and Style, Margins (L741-746).
- Inspectors that always use points regardless of ruler units: Stroke, Shadow, Shape, Line, Font (L747). A General preference allows stroke widths to be defined in the template's ruler units instead of points (L981).
- Initial units come from the template (L588, L710).
- The Units inspector also defines "how objects scale on the canvas" (L661).

### 4.4 Rulers

- View > Rulers (Command-R) (L687).
- During text editing the top ruler becomes a text ruler (L2618).
- Clicking a ruler toggles visibility of Ruler Guides (L2040).

### 4.5 Guides

Ruler Guides (L543, L2019-2059):

- Created by dragging from the top or left ruler onto the canvas, or via the Guides tab Action menu (New Horizontal Guide / New Vertical Guide).
- No limit on count.
- Default colour bright pink; colour is per guide (Guides tab) and the default colour is set in Appearance preferences.
- Per canvas. A newly added canvas copies the Ruler Guides of the previously selected canvas (L2044). Guides can afterwards differ per canvas (L2047).
- Hide/show all: click one of the rulers (toggle) (L2040); ruler context menu also has a show/hide Guides item (L731).
- Delete: drag the guide back to the ruler (on an Infinite canvas it must go all the way to the ruler), or select it in the Guides tab and press Delete (L2057).

Smart Guides (L545, L1205, L1258, L2552, L2565):

- Smart Alignment Guides: light blue lines that appear while dragging to align objects with one another.
- Smart Distance Guides: appear "beneath the objects" to help space them evenly.
- Also appear while resizing to help size objects equally, and while dragging magnets with the Magnet tool (when the object has more than one magnet) (L2565, L2767).
- Toggled in Arrange > Guides > Smart Alignment Guides / Smart Distance Guides (L2552).
- Holding Command after starting a drag (move or resize) temporarily inverts the enabled/disabled state (L2552, L2565).
- Default colour light blue; changeable in Appearance preferences (L547).
- Snap tolerances are NOT STATED.

Origin Guides: the pair of guides dragged out from the origin corner (section 4.2).

### 4.6 Grid (Grid inspector) (L665, L682)

- Major (thicker) grid lines and minor (thinner) grid lines, each with a spacing; grid colour; snap-to-grid toggle for shapes being moved.
- Example: Major Grid Steps set to 1 px gives a 1 px x 1 px grid for pixel art.
- Canvas context menu has grid controls (L734). Defaults and limits are NOT STATED in this range.

### 4.7 Canvas fill and background image (L648-658)

- Canvas Fill: colour or pattern.
- Background Image: an image covering the whole canvas (as opposed to an image dropped on a layer) (L1733).
- Draw order: Background Image is above Canvas Fill (L656).
- Both are included in image export only when "Transparent background" is unchecked in the Export panel (L658).

### 4.8 Page breaks and printing

- This range says nothing about how page breaks are displayed on the canvas. The only related statements: the Canvas Size inspector "define[s] the printing options for this canvas" (L640); the sidebar's Show Canvas Page Count is computed from Page Setup dimensions, Canvas Size, Units and Margins (L1897); starred units print true to size (L727); layers have a printable flag and hidden layers do not print (L1937-1940).

### 4.9 Canvas-level diagram settings (L669, L1397-1400, L1501)

- Auto layout on/off (per canvas). When on, objects are evenly spaced and reflow automatically when the diagram style changes or items are added. The manual advises turning it off before making manual connections (L1501).
- Flow of connected objects; "Hierarchical" is the default style named.
- Diagram style application.

### 4.10 Canvas data

Name, note, key-value pairs (Canvas Data inspector) (L675).

### 4.11 Zoom and view state

See Zoom tool (section 8.12) and zoom controls (section 3.2). "Define how objects appear on the canvas when at 100% zoom" is [PRO] (L490).

---

## 5. Objects: selection, moving, resizing, rotating, ordering, grouping

### 5.1 Bounding box and handles (L767-789, L1199-1204, L2558-2563)

- Shown when an object is selected with the Selection tool. Eight handles: four corners and four edge midpoints.
- With two or more objects selected, a single bounding box with eight handles encloses the whole selection and resizes them together.
- If the selected objects are part of a group, the bounding box has a light blue highlight (L777).
- Objects on a Shared layer get an orange highlight when selected; objects on an Artboard layer a red one (L2119, L1920).
- Optional Movement Handle (round, at the centre) when View > Movement Handles is on (menu item is in the "Extras" section of the View menu) (L1199, L2171). It can be used to drag objects around the canvas "or to another layer" (L2561).
- Esc deselects everything (L789).
- The Point Editor tool hides the bounding box handles and shows vector points instead (L2641).

### 5.2 Selecting (Selection tool) (L1199-1243, L2532-2542)

| Gesture | Result |
|---|---|
| Click an object | Select it (replaces selection). Inspector sidebar switches to the Object tab. |
| Command-click or Shift-click an object | Add it to or remove it from the selection (toggle). |
| Drag from an empty area | Rubber-band selection box selecting the objects it covers. Default hit rule is implied to be "touches the box" (Inferred from the Option variant). |
| Option + drag selection box | Only objects entirely inside the rectangle are selected. |
| Click a group, then click again | First click selects the group; second click selects a member; further clicks descend into nested groups. Same for tables and subgraphs. |
| Group editing mode | After drilling in, the rest of the canvas dims. Click anywhere outside the group to leave the mode (L2540). |
| Command-A | Select All (L2328). |
| Esc | Deselect all. |
| Click on empty canvas | Deselect (L1565). |

Related preferences (Canvas pane, section 12.3): "Click through objects with no fill"; "Change active layer upon selection".

Selection through the sidebar: clicking object rows in the Layers tab; clicking style entries in the Selection tab (L1275, L1701).

### 5.3 Moving (L1205, L1258, L2546-2554)

- Drag an object with the Selection tool.
- Shift while dragging: constrain movement to horizontal or vertical.
- Option while dragging: drag a copy instead of the original. The copy stays on the original's layer (unlike Paste, which places content on the currently active layer), and the pasteboard is not modified (L1252-1256).
- Arrow keys: nudge the selection "very precisely". Hold Option or Shift for larger steps (L2550). Step sizes are NOT STATED.
- Smart Guides assist; Command after starting the drag toggles them temporarily.
- A Help Tag shows the exact new location while moving (L970).
- Moving a line may require detaching its end points from the objects they are attached to (L2546).
- Drag by the Movement Handle (if enabled).

### 5.4 Resizing (L780-786, L2563-2582)

- Drag any of the eight handles. The opposite handle is the anchor.
- Modifiers:
  - Shift: maintain the aspect ratio.
  - Option: resize about the centre point.
  - Shift-Option: maintain the aspect ratio and resize about the centre.
  - Command: the handle becomes a rotate control (see 5.5).
- Smart Guides appear to help match sizes; Command after starting toggles them. CONFLICT: Command is also stated to switch a handle to rotation; the manual distinguishes "hold Command while mousing over a handle" (rotate, L1245) from "hold Command after you start dragging" (toggle guides, L2565).
- A Help Tag shows the exact new size.
- Arrange > Size submenu, applied with a reference object selected first and others added with Command-click (L1217-1228):
  - Make Same Width
  - Make Same Height
  - Make Same Size
  - Make Natural Size
  - Size to Fit Image (only when fitting an image within a shape)
- Exact size entry via the Geometry inspector (L1192).
- Tables [PRO]: the middle handle on each side is drawn as a miniature table. Body text: dragging the top or bottom middle handle adds a row; dragging a side middle handle adds a column; corner handles resize the table normally (L2576-2582). CONFLICT: the screenshot's alt text says the corner handles add or remove rows and columns; the body text is the more specific statement.

### 5.5 Rotating (L1245-1249, L2546, L2572)

- Hold Command while over one of the eight handles; the cursor changes from a resize cursor to a curved one; Command-drag rotates. An angle control appears inside the object and a helper tag shows the angle in degrees.
- Shift while rotating: restrict to 15-degree increments.
- Two-finger rotate trackpad gesture rotates the selection if Multi-Touch is enabled.
- Geometry inspector: rotation control and flip horizontal / flip vertical (L1195).

### 5.6 Duplicating

- Option-drag (5.3). Rubber Stamp tool (8.10). Copy and Paste (Edit menu; paste goes to the active layer) (L1252).
- Option-drag in the sidebar duplicates layers or objects into another canvas or layer (L853).

### 5.7 Object stacking order (L809-831)

- New objects go on top of their layer's object stack.
- Bring to Front (toolbar button; Arrange > Bring to Front, Shift-Command-F): top of the object stack.
- Bring Forward (Arrange > Bring Forward, Option-Command-F): up one place.
- Send to Back (toolbar button; Arrange menu): bottom of the stack. Send Backward: down one place. Shortcuts for these two are NOT STATED in this range.
- Or drag the object row in the Layers tab.

### 5.8 Grouping (L1261-1295)

- Arrange > Group (Shift-Command-G) on two or more selected objects. Groups may contain groups.
- A group behaves like a single object: select, move, resize, style via inspectors, and connect lines to it.
- Styles applied to a selected group are applied to each member (L539).
- Add an object to an existing group: drag its row into the group in the sidebar.
- Arrange > Ungroup (Shift-Command-U).
- Subgraphs and Tables [PRO] are special groups; members reachable through the sidebar or by click-through.

### 5.9 Text in objects (from this range only)

- Any shape can hold a text label; lines can carry labels (L2615).
- Text editing uses standard platform text-editing commands (L2618).
- Return and Tab behaviour while editing is preference-controlled, with Option inverting it (section 12.3).
- Text in objects is indexed for system search (L2624).
- Convert text to shapes, text offsets and rotation are [PRO] (L481-482).

### 5.10 Images

Dragging an image file onto the canvas creates a new shape containing the image on the active layer; the Image inspector controls size/scaling and opacity (L1733-1737). Dragging an SVG file in imports it as editable graphics (L424).

### 5.11 Object metadata

Name (shown in sidebar, editable), notes and key-value data [PRO], object ID number (display [PRO]), action [PRO] (L494, L976, L2818).

---

## 6. Layers

### 6.1 Per-layer properties

| Property | Values | Stated behaviour |
|---|---|---|
| Name | text | Default "Layer N"; "Artboard Layer N" for artboard layers. Editable by double-click (L2000, L2157). |
| Visible | on/off | Hidden layers do not show in the Canvas Preview (they do show in their own Layer Preview) and are not exported or printed (L1937). |
| Prints | on/off | Non-printing layers are omitted from print; the Export panel has an option to include non-printing layers (L1940). |
| Locked | on/off | Objects on a locked layer cannot be moved and nothing can be added to the layer until unlocked (L1943). Whether they can be selected or restyled is NOT STATED (the slashed-pencil text says you cannot "add to or change anything", L1946). |
| Type | Standard / Artboard [PRO] | Artboard layers hold artboard objects and affect layers above them (L1920). |
| Shared [PRO] | on/off | Edit > Layers > Layer Settings > Shared Layer, or sidebar context menu Layer Settings > Shared Layer (L2115-2116). Combined with Artboard gives a Shared Artboard Layer (L574). |
| Position in stack | index | Higher layers draw in front (L1725). |
| Object stack | ordered list | Per layer (L809). |

Per-canvas state: which layer is the active (pencil) layer (L1729, L1946). Pasted content goes to the active layer (L1252); that newly drawn objects do too is Inferred from "the layer you're working with" (L1729). Whether the active-layer choice is saved in the file is NOT STATED.

### 6.2 Operations

- **New Layer**: toolbar New Layer button; Edit > Layers > New Layer; sidebar context menu on the canvas > New Layer; canvas context menu > Layers > New Layer; sidebar Action menu > New Layer (L1957-1961). In the example the new layer appears above the existing one (L2154). Whether it is inserted above the selected layer or at the top is NOT STATED.
- **Rename**: double-click the name (L2006).
- **Reorder**: drag in the sidebar only (L839).
- **Move to another canvas**: drag the layer onto the other canvas (L1967).
- **Duplicate**: Edit > Layers > Duplicate Layer; layer context menu > Duplicate Layer; canvas context menu > Layers > Duplicate Layer; Action menu > Duplicate Layer; Option-drag to another canvas (L853, L1971-1974).
- **Merge Layer Down**: Edit > Layers > Merge Layer Down. Merges the selected layer's objects into the layer immediately below. Layers must be adjacent in the stack; non-contiguous layers cannot be merged. The manual says to select "the layers" and gives two screenshot examples whose exact selections are not described in text: in one, Layer 3's objects merge down into Layer 2; in the other, Layer 5 merges into Layer 4 while Layers 3 and 2 remain unchanged (L1978-1983). AMBIGUOUS: whether one or several layers must be selected and how a multi-layer selection is resolved.
- **Delete**: Delete key with the layer selected; Edit > Layers > Delete Layer; layer context menu > Delete Layer; canvas context menu > Layers > Delete Layer; Action menu > Delete Layer. Undoable. The last layer of a canvas cannot be deleted (L1987-1996).
- **Toggle visible / prints / locked**: the three icons on the layer row (L1934-1943).
- **Make active**: click just left of the layer preview (L1729).
- **Preference**: "Change active layer upon selection" (section 12.3).

### 6.3 Shared layers [PRO] (L2102-2133)

- Create: Edit > Layers > New Shared Layer; sidebar context menu on a canvas > New Shared Layer; canvas context menu > Layers > New Shared Layer. This creates the shared layer on the current canvas only. To add it to other canvases, drag it in the Layers sidebar onto each canvas where it should appear.
- Convert an existing layer: Edit > Layers > Layer Settings > Shared Layer, or the same in the layer's sidebar context menu. Converting applies the layer to **all canvases in the project immediately**.
- Editing: objects are added and edited normally; any change to any copy applies to all copies.
- Delete one instance: Delete key, Edit > Delete, context menu Delete Layer, or Action menu Delete Layer. This removes only the selected canvas's instance.
- Delete everywhere: context menu or Action menu > "Delete (layer name) from All Canvases".
- Appearance: orange tint on the layer preview; orange selection highlight for its objects; empty shared layer rows are orangish-brown.
- No project is required to have a shared layer (L2162).
- NOT STATED: whether the stack position of a shared layer may differ per canvas (the drag-to-apply model implies each canvas holds its own reference at its own position); whether visible/locked/prints flags are shared or per canvas; how to un-share.

### 6.4 Artboard layers and artboard objects [PRO] (L2135-2422, L2693-2705)

Creation:

- Artboard tool: drawing with it creates the artboard object and, if needed, an artboard layer to contain it (L2387, L2697).
- New artboard layer: Edit > Layers > New Artboard Layer; sidebar context menu > New Artboard Layer (Control-click the specific canvas when there are several); optional toolbar button "New Artboard Layer" (L2157, L2231-2242, L2700-2703). (L2157 also words it as "File > New Artboard Layer in the toolbar"; treat as a manual error.)
- Insertion position: a new artboard layer is inserted **underneath the currently selected layer** (L2160). Examples: with a single Layer 1, "Artboard Layer 1" appears beneath it; with Layer 2 active, the artboard layer lands between Layer 1 and Layer 2 (L2157, L2185).
- Arrange > Make Artboard (Shift-Command-A): wraps the selected objects in a new artboard (sized to enclose them, Inferred) and places that artboard layer at the **bottom** of the stack (L2218-2221).
- Any number of artboard layers; none required (L2162).
- Artboard layers can be reordered like other layers; they may sit beneath or between other layers (L2139, L2188).

Artboard objects:

- Default shape is a rectangle; default name is the shape name ("Rectangle"), renameable in the sidebar. The artboard's name becomes the exported file name (L2246, L2302, L2368).
- The shape can be changed with the Shape inspector before drawing (tool default) or after (selected object). Corner radius applies (example 8 pt) (L2246-2259, L2298).
- Shift while drawing constrains to equal width and height (L2292).
- Geometry is editable through the Geometry inspector; alignment through the Alignment inspector; Option-drag duplicates (L2313-2334).
- Artboard objects have no fill (they are the example given for "Click through objects with no fill") (L1037).

Container behaviour:

- Moving an artboard also moves every object on **higher** layers that lies within the artboard's bounds, **partially or fully**. Objects on layers below the artboard layer, and objects that do not overlap it, stay put (L2166, L2191).
- Decoupled move: press and hold the mouse on the artboard's Movement Handle (centre), then press Control and drag; the artboard moves alone. Release the mouse button first, then Control (L2196-2210, L2409-2418). This requires View > Movement Handles to be on.
- Deleting an artboard (Delete with only the artboard selected, or context menu Delete Layer on the artboard layer) does not delete objects on other layers (L2263-2270).
- NOT STATED: whether resizing an artboard affects contained objects; whether containment is evaluated live at drag time (the examples imply it is computed from overlap at the moment of the move, with no stored membership).

Export behaviour (in-range portion; the Export chapter is covered elsewhere):

- File > Export (Option-Command-E) opens the Export panel (L2344).
- "Export from artboards only" checkbox in the Export Area section: one image per artboard object; otherwise the Export Area pop-up decides what is exported (L2347).
- Export Sizes: a list of sizes; adding a size defaults to 200% with suffix "@2x". Scales from 100% (@1x) to 500% (@5x) and up to 1000% (@10x) are mentioned (L380, L2357).
- The name typed in Export As becomes a folder; files are named `<artboard name><suffix>.<ext>` (example: `app-icon.png` 256 x 256, `app-icon@2x.png` 512 x 512, `web-banner.png` 1080 x 256, `web-banner@2x.png` 2160 x 512) (L2363-2371).
- Overlapping artboards are allowed (example centres one on another) (L2328-2337).
- The Units inspector's scale can be changed to get a different output size from the same artboard (L2286).

---

## 7. Tool Palette: general rules

### 7.1 Layout (L2430-2438, L1007-1017)

- Sits in the centre of the toolbar. Divided into two sections by an Expand/Collapse arrow ("Divider"). Collapsed: only the tools left of the divider show. Arrow pointing right = click to expand; pointing left = click to collapse.
- Tool order and the divider position are user-configurable in Preferences > Drawing Tools (drag tools, move the dividing bar).
- Default order as implied by the hot-number table: Selection, Shape, Line, Text, Pen, Point Editor, Artboard [PRO], Divider, Diagram, Style Brush, Rubber Stamp, Magnet, Zoom, Hand, Action Browse.

### 7.2 Activation and persistence (L999-1000, L2440-2451)

- Default: a single click activates a tool for **one use**; after that use the Selection tool becomes active again. The button has a light grey background.
- Double-click: the tool is persistent until another tool is chosen. The button has a dark grey background.
- The Point Editor tool is always persistent when selected.
- Preference "Keep tool active" has three behaviours: default (one click temporary, two clicks sticky); sticky after one click; every selection temporary.

### 7.3 Hot keys and hot numbers (L2453-2482, L1096-1100)

- With the pointer over the canvas, pressing a tool's Hot Key or Hot Number activates it.
- Press and hold: the tool is active while the key is held; releasing returns to the Selection tool.
- Double-tap: the tool becomes persistent.
- A single press is also described as activating the tool (single-use, per the tutorial "press v to switch back to the Selection tool", L1497).
- Hot numbers run 1 to 0 left to right across the palette.

| Tool | Letter | Number (Standard) | Number (Pro) |
|---|---|---|---|
| Selection | v | 1 | 1 |
| Shape | s | 2 | 2 |
| Line | c | 3 | 3 |
| Text | t | 4 | 4 |
| Pen | e | 5 | 5 |
| Point Editor | f | 6 | 6 |
| Artboard [PRO] | a | -- | 7 |
| Divider (expand/collapse) | -- | 7 | 8 |
| Diagram | d | 8 | 9 |
| Style Brush | w | 9 | 0 |
| Rubber Stamp | r | 0 | -- |
| Magnet | m | -- | -- |
| Zoom | z | -- | -- |
| Hand | Space | -- | -- |
| Action Browse | b | -- | -- |

- Tool shortcuts must be a single letter or number with no modifier keys (L1096). They are editable in the Keyboard Shortcuts window, where the Divider is also listed as an item (L1112).
- AMBIGUOUS: whether hot numbers follow the tool's position after the palette is reordered (the "ranging in order from left to right" wording suggests positional numbering).

### 7.4 Tool default styles (L1523-1525, L2486-2520)

- With nothing selected, choosing the Shape, Line, Text, Pen or Artboard tool and then changing a style in any Object inspector sets the new default style for that tool.
- This default is **application-wide**: it applies to the current document, to new documents, and to other open windows or tabs.
- The Style Well previews and selects the default (section 3.6).
- Double-clicking a shape in the Shape inspector's popover while a drawing tool is active sets the tool's shape (L1183, L2253).

---

## 8. Tools, one by one

### 8.1 Selection tool (v, 1)

Looks like the standard arrow pointer (L2530). Full behaviour in section 5. Additional line-related behaviours with this tool:

- Drag a line's end point to disconnect it from an object or reconnect it elsewhere, including onto a specific magnet (L1345, L1608).
- Double-click a line: add a point at that spot, or add a label, depending on the Line Editing preference; Option-double-click does the opposite (L1004, L1349).
- Drag a line's midpoints to reroute it (L1349).
- Drag an orthogonal line's handle (drawn as a block of four squares on the path) to reposition the segment (L1565-1571).
- Drag a text object onto a line until the line highlights, then drop, to attach it as a line label (L2611).
- A selected Pen-drawn shape can have its points and handles edited with the Selection tool as well (L2632). AMBIGUOUS versus the Point Editor's role.

### 8.2 Shape tool (s, 2) (L1171-1195, L2584-2592)

- Creates a shape of the type currently chosen in the Shape inspector, with the tool's current default style.
- Drag on the canvas to set the size; the pointer is a crosshair while drawing.
- Shift while dragging: equal width and height (square, circle, ...).
- No other modifiers are stated (no draw-from-centre is mentioned).
- The new object goes on the active layer (Inferred from L1252, L1729).

### 8.3 Line tool (c, 3) (L1324-1353, L2594-2611)

Line types (Line inspector): **Straight, Curved, Orthogonal, Bezier** (L2600). The default type appears to be Curved (only evidenced by a screenshot caption, L1521).

Drawing:

1. Click the source: an object (the line attaches to it) or an empty spot (the tail is unattached).
2. Click any number of empty spots to add midpoints.
3. End on an object by clicking it (the line attaches and ends), or end on empty canvas by double-clicking.
- Click-and-drag from one object to another is also described (L1530-1533).
- Hover feedback: a blue pulsing border appears around the object under the pointer, both for the source and for the candidate destination (L1333-1337).
- Preference "Line Creation": a single click on empty canvas either ends the line there or adds a point and continues (L1002). The Line tool section points to "Drawing Tools > Line Editing" for this (L2604); the preference actually described for it is "Line Creation" (CONFLICT in the manual).
- Clicking an object always connects and ends the line (L1002).
- Shift: constrain to perfectly horizontal or vertical; after the first click, holding Shift and moving slightly up or down snaps to a 45-degree angle (L2605).
- Option: prevent the line from connecting to objects (L2607).

Semantics:

- A connected line stays attached however the objects are moved or changed (L1341, L2596).
- The source object is the parent of the destination object; this drives the Outline tab and automatic layout (L2609).
- Lines can connect to groups (L1263). Lines connected to other lines exist (L2085).
- End markers when a line is selected: red diamond at the source, green diamond at the destination (L1584-1587, L2638).
- By default connecting lines route to the object's centre point (L1584); see magnets (section 11).
- Delete a line: select and press Delete (L1345).

### 8.4 Text tool (t, 4) (L1479-1497, L2613-2624)

| Gesture | Result |
|---|---|
| Click a shape | Start editing that shape's text label. |
| Click empty canvas | Create a new text shape that expands horizontally to fit the text typed. |
| Drag on empty canvas | Create a new text shape of that specific width. |
| Click a connection line | Create a new label attached to the line (the line glows on hover). |

- Text shapes are ordinary shapes with particular Text inspector settings; they are not a distinct object kind (L2620).
- While editing, the top ruler becomes a text ruler (L2618).
- Ending the edit: Escape; Return/Tab per preferences (section 12.3).

### 8.5 Pen tool (e, 5) (L2626-2632)

- Click to start a shape; each further click adds a point.
- Click-and-drag instead of click: creates a point with Bezier handles.
- Finish: double-click (makes the final point) or press Return.
- Delete while drawing: removes the last point added.
- Whether the path is closed automatically on finish, or how to produce an open path, is NOT STATED.

### 8.6 Point Editor tool (f, 6) (L394-398, L2634-2691)

- Always persistent once selected (L2449).
- Standard: works on lines drawn with the Line tool and shapes drawn with the Pen tool. [PRO]: works on any shape, including Shape-tool shapes (L2636, L2673).
- Display: vector points appear as small blue diamonds along the path; bounding-box handles are hidden. Selected points are solid blue. Bezier control handles are red (colour and point size configurable in Appearance preferences) (L2641-2651, L1055).

| Gesture | Result |
|---|---|
| Click a vector point | Select it. |
| Drag a vector point | Move it. |
| Drag a Bezier control handle | Reshape the curve. |
| Double-click on the path | Add a vector point there. |
| Select a point, press Delete | Remove the point. |
| Command-drag on a vector point | Pull out Bezier control handles in both directions. Standard: only for Pen-drawn shapes. [PRO]: converts any standard vector point to a curve point. |
| Option-Command-drag on a vector point | Pull out only one control handle (sharper curve). Same edition rule. |
| Option while dragging a control handle | Move just that side of the curve (breaks handle symmetry). |
| Shift while dragging a control handle | Constrain the handle angle to 45-degree increments. |

- "Vertex Point Geometry" (numeric editing of points) is [PRO] (L489; detail outside range).

### 8.7 Artboard tool (a, Pro number 7) [PRO] (L2151-2160, L2292, L2387, L2693-2705)

- Drag to draw an artboard object (rectangle by default; shape follows the tool's Shape inspector setting).
- If no suitable artboard layer exists, one is created automatically beneath the selected layer (see 6.4). Which existing artboard layer is reused when several exist is NOT STATED.
- Shift: equal width and height.
- Participates in tool default styles and the Style Well (L1523, L2486).

### 8.8 Diagram tool (d, Standard 8 / Pro 9) (L2707-2720)

| State / gesture | Result |
|---|---|
| Nothing selected, click empty canvas | Create a new generic shape there and select it. |
| Shape selected, click empty canvas | Create a new shape connected to the selected one (a child). |
| Shape selected, Option-click | Create a sibling (connected to the same parent as the selected shape). |
| Shape selected, Shift-click | Create an "aunt" (the connection line of the new object is reversed, i.e. the new shape becomes the parent). |
| Shape selected, Command-click | Create a completely disconnected shape. |

- Intended to be used with Auto layout on.
- Typical flow: select a starting object with the Selection tool, then hold `d` and click.
- Whether the newly created shape becomes the selection each time is stated only for the first case.

### 8.9 Style Brush tool (w, Standard 9 / Pro 0) (L2722-2742, L859)

- Three cursor states: empty (see-through bristles with arrows, ready to absorb); hovering over a styled object (the object's style shows through the bristles); filled (arrows gone, bristles show the absorbed style).
- Click an object while empty: absorb its styles.
- Click an object while filled: apply the absorbed styles to it. Repeat on any number of objects.
- Option held while filled: the absorb arrows return; clicking absorbs a different object's style.
- The tool button has a pop-up menu listing the style categories; only the checked categories are absorbed and applied (example: only Fill). The category list is NOT STATED in this range.
- Works across canvases (L859).

### 8.10 Rubber Stamp tool (r, Standard 0) (L2744-2756)

- Empty state (base shows a hollow upward triangle): click an object to load it.
- Loaded state (filled black downward triangle): the pointer carries a ghost of the object; each click on the canvas creates a copy there.
- Shift: align the copy about to be placed along the horizontal or vertical centre line of the original or of the previously placed copy.
- Tool pop-up menu > Clear Contents empties the stamp.
- Option-click a different object: replace the stamp's contents.

### 8.11 Magnet tool (m) (L2758-2774)

- Click anywhere on an object: add a magnet at that spot.
- Drag an existing magnet: move it. If the object has more than one magnet, Smart Guides appear to align magnets with each other.
- Option-click a magnet, then click the "x" that appears beneath the pointer: delete the magnet (two-step).
- View > Magnets shows magnets on the canvas (as pink circles) (L1602-1605).
- Presets and other controls are in the Connections inspector and Edit > Magnets > Positions (section 11).

### 8.12 Zoom tool (z) (L2776-2805)

| Gesture | Result |
|---|---|
| Click | Centre on that point and double the zoom percentage. |
| Option-click | Zoom back out (factor not stated; presumably half). |
| Drag a box | Zoom so that the boxed area fills the window. |
| Option-drag | The box is centred on the drag start point. |
| Shift held during a drag | Move the zoom box instead of resizing it. |
| Shift-click the Zoom tool button in the palette | Return to 100% (actual size). |
| Command + two-finger swipe up/down, or Command + scroll wheel (Zoom tool selected) | Zoom in/out. |
| Pinch (Multi-Touch enabled) | Zoom in (pinch open) / out (pinch close), any tool. |

Zoom limits are NOT STATED.

### 8.13 Hand tool (Space) (L2807-2814)

- Drag to pan the view. Cursor is an open hand, a closed fist while dragging.
- Space bar held while hovering over the canvas temporarily switches to the Hand tool.

### 8.14 Action Browse tool (b) (L2816-2825)

- Click an object that has an action assigned to invoke the action.
- Hover feedback with this tool: objects with an action show a slowly pulsing highlight and an icon over their upper-right corner indicating the action type; objects without an action do nothing.
- Assigning actions requires the Action inspector [PRO] (Command-2). The tool itself is usable in Standard on Pro-authored files.

---

## 9. Lines in detail (from this range)

- Types: Straight, Curved, Orthogonal, Bezier. Type is changeable after creation in the Line inspector; changing Straight to Orthogonal between two objects may not alter the appearance until the handle is dragged (L1561).
- Midpoints: added during creation (clicks) or afterwards (double-click on the line, subject to the Line Editing preference); draggable (L1349).
- Orthogonal lines: when selected, show a handle drawn as a block of four squares on the path; dragging it shifts the segment so the line can route around objects (L1565-1578, L1613). The routing algorithm is NOT STATED.
- End points: draggable; dropping on an object or magnet connects, dropping elsewhere disconnects (L1345, L1608).
- Stroke: width (pt) and colour via the Stroke inspector (L1357, L1762).
- Line ends: Line Tail and Line Head pop-ups (circles, squares, various arrows, ...). Line ends scale with stroke width. A scale field (percentage) under each pop-up resizes that end independently; the manual says the fields accept positive and negative numbers (L1360-1366).
- Line hops: per-line setting in the Line inspector's Line Hops pop-up; options make the line hop **over** or pass **under** crossing lines ("tiny bridges or tunnels"). The option names are NOT STATED in this range (L1619-1631).
- Line labels: created with the Text tool (click the line), by double-click (preference), or by dropping a text object on the line. A label is an ordinary text shape attached to the line (L2611, L2622).
  - Default label has a white fill; set Fill to No Fill to let the line show through (L1781-1788).
  - Geometry inspector for a selected label: a slider for position along the line, and an orientation relative to the line with values Horizontal and Parallel named (others may exist outside this range) (L1797-1810).
  - Labels can be nudged off the line with the arrow keys or dragged (offset from the line) (L1801-1814).
- Convert lines to shapes is [PRO] (L400, L481).

---

## 10. Diagramming workflow (outline-driven)

Sequence from the tutorial (L1381-1835), reduced to behaviours the app must support:

1. Canvas inspectors > Diagram Layout and Style: style "Hierarchical", Auto layout on.
2. Set the base shape through the Shape tool default (Shape inspector popover, double-click Rectangle). The default shown is a rectangle with white fill and a plain black stroke (L1428).
3. Outline tab: type topics. Each new peer appears to the right of the previous one on the canvas (hierarchical layout) (L1448). Tab makes a child; a connecting line from parent to child is created automatically.
4. Text tool on the connecting lines to add labels.
5. Turn Auto layout off before adding manual, non-tree connections with the Line tool.
6. Change some lines to Orthogonal; drag their handles.
7. Add magnets (Edit > Magnets > Positions > 8 Magnets) and re-route line ends onto specific magnets.
8. Add line hops.
9. Style with Fill / Stroke / Shape / Font inspectors; spread styles with Style Tray swatches.
10. Select similar objects with the Selection tab and restyle them together (including changing all their shapes, e.g. Rectangle to Ellipse).
11. Add layers (Background, Title); drop an image on a layer; add a title with the Text tool.

Child objects: created by Tab in the Outline, or by the Diagram tool (click with a shape selected). "Child" is purely the destination end of a connecting line; no separate containment structure is described.

---

## 11. Magnets (L1582-1617, L2758-2774)

- Definition: special spots on a shape that attract connection lines.
- Rules as stated in the Magnet tool section:
  - No magnets on a shape: all lines connect to (route toward) the shape's centre.
  - One or more magnets: each connected line is attracted to the nearest magnet.
  - A line can be connected directly to a particular magnet, in which case it stays on that magnet wherever the shape moves.
- CONFLICT: the tutorial says objects without added magnets "only have one magnet located at their centerpoint" (L1605), while the tool section treats centre routing as the no-magnet default (L2762).
- Presets: Edit > Magnets > Positions > "8 Magnets" places magnets at each corner and each edge midpoint of the object's path (L1599-1605). Other presets are in the Connections inspector (outside this range).
- Display: View > Magnets toggles visibility; magnets render as pink circles (L1602-1617).
- Editing: Magnet tool (section 8.11). Re-routing: drag a line end onto a magnet with the Selection tool (L1608).
- Presets can be applied to a multi-object selection (L1593-1599).

---

## 12. Preferences (OmniGraffle > Preferences, Command-,)

Every pane has a Reset button (restore the pane's defaults) and a Help button (L954).

### 12.1 General (L958-991)

| Preference | Options |
|---|---|
| Startup | Checkbox: "Create new document if nothing else is open". |
| New Documents | "Open Resource Browser" or "Use Template" with a Choose button (sheet listing templates, button "Set as Default"). Reset returns to the Blank template (L913-934). |
| Help Tags | Show a tag with exact location/size while moving or resizing. [PRO] second option: show an object's notes and metadata on mouse-over. |
| Object ID Numbers [PRO] | "Show object identification numbers": adds an ID column to the sidebar list. |
| Full Screen | Whether to display the toolbar in full-screen mode. |
| Inspectors | (a) Hide inspectors that do not apply to the currently selected object. (b) Define stroke widths in the template's Ruler Units instead of points. |
| Stencil Browser | Location pop-up: Left Sidebar, Right Sidebar (default), Popover, Floating Window. |
| Sidebar | Whether names of newly created canvases and layers are put into edit mode in the sidebar. |

The General pane is also said to be where Multi-Touch can be turned on (L960), though a separate Multi-Touch pane is described.

### 12.2 Drawing Tools (L993-1017)

| Preference | Options |
|---|---|
| Keep tool active | Default: one click temporary, double-click sticky. Alternatives: sticky after one click; always temporary. |
| Line Creation | Clicking empty canvas while creating a line: end the line there, or add a point and continue. (Clicking an object always connects and ends.) |
| Line Editing | Double-clicking a line: add a new point, or add a label. Option-double-click does the other. |
| Customize Keyboard Shortcuts (button) | Opens the Keyboard Shortcuts window. |
| Tool Palette layout | Drag tools to reorder; move the dividing bar to choose which tools remain visible when the palette is collapsed. |

### 12.3 Canvas (L1019-1044)

| Preference | Options |
|---|---|
| Text Editing: Return | Starts a new line of text, or ends editing (like Escape). Option-Return does the opposite. |
| Text Editing: Tab | Inserts a tab character, or moves to the next object to edit its text. Option-Tab does the opposite. |
| Selection: Click through objects with no fill | Unfilled objects (e.g. artboard objects) can be clicked through regardless of their place in the layer stack. |
| Selection: Change active layer upon selection | Clicking an object selects it whichever layer it is on (and makes that layer active). Implies that with the option off, clicks only select objects on the active layer (Inferred; not stated outright). |
| Alignment anchor | "Align to selection" (the object nearest the desired alignment position is the anchor) or "Align to first-selected object". |

Defaults for these are NOT STATED.

### 12.4 Multi-Touch (L1046-1051)

- Enable Multi-Touch trackpad gestures: two-finger pinch to zoom the canvas, two-finger rotate to rotate the selected object.
- Haptic feedback (on supported hardware) for guides, object rotation, and inspector stepper controls.

### 12.5 Appearance (L1053-1058)

- Default colour of Ruler Guides.
- Colour of Smart Guides.
- Colour of Bezier control handles.
- Size of Bezier control points (visual only).

### 12.6 Presentation [PRO] (L1060-1071)

- Highlight Behavior: highlight an object on hover, on click, or never. Option to show a badge on objects that have actions.
- Highlight Appearance: highlight colour (colour well) and thickness (slider).

### 12.7 Update (L1074-1083)

Check for updates on a schedule (Monthly is one of the intervals), Check for Updates Now, include anonymous system information. Absent in the Mac App Store build. Not relevant to a clone beyond noting its existence.

---

## 13. Keyboard shortcut sets (OmniGraffle > Keyboard Shortcuts) (L1085-1149)

- Window with two collapsible sections: **Tools** (every Tool Palette tool, plus the Divider) and **Menus** (every menu, submenu and sub-submenu item, with disclosure triangles).
- Search field filters tools and menu items.
- Editing: click the field right of an item and press the new shortcut; takes effect immediately without restart. Delete in the field removes the shortcut.
- Tool shortcuts: a single letter or number, no modifiers.
- Conflicts: a warning symbol appears in both conflicting fields and a warning button at the top of the window becomes enabled. Pressing it focuses the conflicting items and shows a revert arrow beside the item causing the conflict; clicking the arrow restores that item's default shortcut (or none).
- Sets:
  - Built in: Default, a set modelled on Adobe Illustrator, a set modelled on Sketch.
  - Modifying the Default set creates a custom set whose name becomes editable (pre-filled with the user's account name). Rename later via the Action menu > Rename.
  - Choose a set from the drop-down at the top; choose Default to revert.
- [PRO] Sharing: Action menu > Export Shortcuts (writes `<set name>.graffle-shortcuts`), Action menu > Import Shortcuts, or open a `.graffle-shortcuts` file from the file manager (opens the window with that set selected).

Shortcuts stated in this range (Default set):

| Shortcut | Command |
|---|---|
| Command-N | File > New (default template) |
| Shift-Command-N | File > Resource Browser |
| Option-Command-E | File > Export |
| Command-, | Preferences |
| Command-Z | Undo |
| Command-A | Select All |
| Command-R | View > Rulers |
| Command-1 | Object inspectors |
| Command-2 | Properties inspectors (Action inspector) |
| Command-3 | Canvas inspectors |
| Shift-Command-I | Hide/show Inspector sidebar |
| Option-Command-1 | Hide/show left Sidebar |
| Option-Command-2 / 3 / 4 / 5 | Sidebar tab: Layers / Guides / Outline / Selection |
| Shift-Command-G | Arrange > Group |
| Shift-Command-U | Arrange > Ungroup |
| Shift-Command-F | Arrange > Bring to Front |
| Option-Command-F | Arrange > Bring Forward |
| Shift-Command-A | Arrange > Make Artboard [PRO] |
| Command-Return | Toggle text editing for the selected outline item |
| Delete | Delete selection (object, line, layer, canvas, guide, vector point) |
| Esc | Deselect / end text editing |
| Arrow keys (+ Option or Shift) | Nudge selection (larger steps) |

Menu commands named in this range without a shortcut: Edit > Canvases > Delete Canvas; Edit > Layers > New Layer, Duplicate Layer, Delete Layer, Merge Layer Down, New Shared Layer [PRO], New Artboard Layer [PRO], Layer Settings > Shared Layer [PRO]; Edit > Delete; Edit > Magnets > Positions > 8 Magnets; Edit > Outlining; View > Movement Handles; View > Magnets; View > Hide/Show Sidebar; View > Show Contents > Layers; View > Customize Toolbar; View > Start Presentation [PRO]; Arrange > Send to Back, Send Backward; Arrange > Size > (five items); Arrange > Guides > Smart Alignment Guides, Smart Distance Guides; Format > Choose Diagram Style; Inspectors > Object, Canvas; Help > Welcome to OmniGraffle 7.

---

## 14. Miscellaneous behaviours stated in this range

- Undo (Command-Z) covers layer deletion, artboard moves and object deletion (L1994, L2194, L2272).
- Paste places content on the active layer (L1252).
- Multiple editing windows per document are [PRO] (L497); documents can also open in tabs (L1523).
- SVG import by dragging a file in; SVG is an export format (L424).
- Export resolution multipliers from 100% to 1000% (L380).
- File types named: `.gstencil`, `.gtemplate`, `.graffle-shortcuts` (L943, L1140).
- Document metadata and object text are exposed to system search (L878, L2624).

---

## 15. Ambiguities and contradictions to resolve by testing the real app

1. Table handles: body text (edge handles add rows/columns, corners resize) versus screenshot caption (corners add/remove rows and columns) (L2576-2582).
2. Magnets: "no magnets means centre" versus "one magnet at the centrepoint by default" (L1605, L2762).
3. Line tool end-on-canvas behaviour is attributed to "Line Editing" in one place and "Line Creation" in another (L1002, L2604).
4. Command during a handle drag: rotate versus toggle Smart Guides (L1245, L2565).
5. Hot-key single press: one-shot activation versus hold-to-use (L1098-1100, L2457-2459).
6. Hot numbers after palette reordering: positional or fixed per tool.
7. Flexible canvas: single or multiple expansion directions; shrink behaviour.
8. Dragged origin: "temporary" versus the persistent Origin fields.
9. Guide dragged between canvases in the sidebar: copy or move.
10. Shared layer: per-canvas stack position and flags; conversion applies to all canvases but creation applies to one. Merge Layer Down: required selection and multi-selection handling.
11. Locked layers: whether objects remain selectable or stylable.
12. With "Change active layer upon selection" off, whether clicks reach objects on non-active layers.
13. Artboard containment on resize, and which artboard layer the Artboard tool reuses.
14. Pen tool: closed versus open paths.
15. Line end scale field accepting negative numbers: meaning not explained.
16. Arrow-key nudge distances; zoom limits and presets; snap tolerances.
17. Exact count and names of Object inspectors and of Selection-tab / Style Brush style categories.
18. The glossary defines "Artboard" as a layer type while the Artboards chapter uses it for the objects on that layer.

---

## 16. Implied data model

Everything below is inferred from the behaviours above; the manual does not describe the file format.

### 16.1 Application-level state (not in the document)

- Preferences from section 12 (startup, new-document behaviour and default template, help tags, object ID display, full-screen toolbar, inspector hiding, stroke-width units, stencil browser location, sidebar name-editing, keep-tool-active mode, line creation mode, line editing mode, Return/Tab behaviour, click-through, change-active-layer, alignment anchor, multi-touch, haptics, guide colours, Bezier handle colour and point size, presentation highlight behaviour/colour/thickness/action badge).
- Tool Palette order and divider position; palette expanded/collapsed state.
- Toolbar button configuration.
- Keyboard shortcut sets: named sets, each mapping tools to a single key and menu commands to key combinations; the active set.
- **Per-tool default style** for Shape, Line, Text, Pen and Artboard tools (full object style including shape type and line type). Stated to persist across documents and windows.
- Favorite Styles list per tool (user-editable in Pro).
- Style Brush state: absorbed style and the set of enabled style categories. Rubber Stamp contents.
- Sidebar options: small icons, show canvas page count, search scope (Name/Notes/Data/Text) and recent searches, Selection-tab category toggles and canvas scope.
- Resource library: installed stencils and templates.

### 16.2 Document

- Ordered list of canvases (at least one).
- Pool of shared layers referenced by several canvases (Pro), so that one layer's objects and edits appear on every canvas that references it.
- Document inspectors: save-format settings, print margins, document metadata (searchable key-value or fields).
- Page setup (paper size), needed for page counts.
- Probably the current canvas (the window title shows it).

### 16.3 Canvas

- Name; note; key-value data.
- Size mode: Fixed (width, height) / Flexible (expansion direction or directions, current extent) / Infinite.
- Printing options attached to the Canvas Size inspector.
- Origin (x, y), possibly negative; previous origin for the click-to-toggle behaviour (may be view state).
- Ruler units (one of twelve); scale (canvas amount and unit equals represented amount and unit).
- Grid: major spacing, minor steps, colour, snap flag, visibility.
- Canvas fill (colour/pattern/gradient style); background image (with its own settings).
- Diagram layout: auto-layout flag, layout type (e.g. Hierarchical), flow direction, applied diagram style.
- Ruler guides: list of (orientation, position, colour); guides-visible flag.
- Ordered layer stack: entries are either owned layers or references to shared layers.
- Active layer; view state (zoom level, fit-in-window flag, scroll position); rulers-visible, magnets-visible, movement-handles-visible flags (possibly window state rather than document state).

### 16.4 Layer

- Name; kind (standard or artboard); shared flag / shared identity.
- Flags: visible, prints, locked.
- Ordered object stack (front-to-back order independent of geometry).

### 16.5 Graphic objects (common)

- Stable numeric ID (displayed for scripting in Pro).
- Name (defaults to the shape type name).
- Geometry: x, y (relative to canvas origin), width, height, rotation, flip horizontal, flip vertical.
- Style, separable into per-inspector bundles so that swatches, the Style Brush and the Selection tab can compare, copy and apply them independently: fill (type, colours, gradient stops), stroke (width, colour, pattern), shadow, shape (type, corner radius), line (type, ends, end scales, hops), image (scaling, opacity), font (family, size, colour), text position, geometry-related style.
- Text content (rich text) and text-fitting settings (auto-expand horizontally versus fixed width).
- Notes and key-value data (Pro); action (Pro).
- Magnets: list of positions relative to the shape.
- Being an artboard is implied by residing on an artboard layer.

### 16.6 Shape-specific

- Shape type (named built-in shape) or a custom path: ordered vector points, each with optional Bezier control handles (possibly asymmetric, possibly one-sided).
- Optional contained image.
- Flag or provenance distinguishing Pen-drawn/custom paths from built-in shapes (Standard restricts point editing to the former).

### 16.7 Line-specific

- Line type: Straight, Curved, Orthogonal, Bezier.
- Ordered points: source end, midpoints, destination end (with Bezier handles where relevant); orthogonal segment offsets set by the user's handle drags.
- Tail connection and head connection, each: none (free point), or target object ID (shape, group or another line) plus optional specific magnet index. Direction matters: source is parent, destination is child.
- Tail and head end styles, each with a scale percentage.
- Hop style.
- Labels: list of attached text shapes, each with position along the line (0 to 1), offset from the line, and orientation (Horizontal, Parallel, ...).

### 16.8 Groups

- Group: ordered children (nestable). Lines may connect to the group itself.
- Subgraph (Pro): group plus an expanded/collapsed flag.
- Table (Pro): group plus row/column structure.

### 16.9 Derived, not stored

- Outline hierarchy (derived from connecting lines; cycles and multi-parent objects must be tolerated).
- Selection-tab style buckets (derived by hashing the enabled style categories).
- Canvas Styles in the Style Well (derived from objects on the canvas).
- Artboard containment (derived from geometric overlap with objects on higher layers at the time of the move).
- Canvas page count (derived from page setup, canvas size, units and margins).
- Canvas and layer previews.
