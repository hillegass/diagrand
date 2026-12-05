# Lucidchart and draw.io: what they do

Two inventories of what the two large diagramming tools of the day do, made
on 5 December 2026 at the owner's asking ("What should we copy from them"),
from the tools' own documentation: Lucidchart's help center
(`help.lucid.co`) and draw.io's manual (`drawio.com/docs`). What Diagrand
might take from them is in
[../23-what-diagrand-could-become.md](../23-what-diagrand-could-become.md),
"From Lucidchart and draw.io"; this file is the evidence for it.

How far to trust it: each was gathered by a helper that read the pages
through a tool which gives a digest of a page and not its text, so a menu's
exact words or a key may be a little off, and anything marked UNCONFIRMED
was not found on a page. Nothing here was taken from memory, and nothing
was tried in either program. Only what bears on drawing and editing was
read: not accounts, prices, working together at once, or the tools'
ties to other products.

Neither inventory says anything of OmniGraffle but one line: Lucidchart
imports an OmniGraffle document only when it is saved flat, not as a
package.

---

# Lucidchart editing features: inventory from its help center

Read on 5 December 2026. 80 items. Every page was read through the fetch tool, which returns an extraction of the page, not its raw text, so menu labels are as the tool reported them. The help center fetched without trouble. "Classic" means Lucidchart's older editor, which the pages document beside the new one. Each item ends with a key in brackets; the keys are resolved to URLs in the list at the end.

## 1. Lines

1. **Draw from a shape.** Hover a shape and drag from a node on its side. Releasing on another shape connects; releasing on blank canvas opens a shape picker; clicking the canvas cancels. [LINES]
2. **Shape auto-prompt.** The picker shown when a line is released on blank canvas creates and connects the chosen shape in one step. It is turned off in account settings ("After Drawing Lines: Do nothing"). [LINES, FLOW]
3. **Quick-add from a node.** Hovering a node previews a line and a new shape; one click makes them in that direction. If a shape is already there, a new branch forms. [LINES, SHAPES]
4. **Smart line.** Drag onto a target shape and hold over its border until it highlights, then release before the highlight fades. The line is then attached to the shape as a whole and picks its own connection points. [LINES, BLOG]
5. **Modifiers while drawing.** Shift constrains to 45 degrees. Ctrl/Cmd overrides snapping for exact placement of an endpoint. Alt/Option lets a line attach to shapes on different layers. [LINES, LAYERS]
6. **Line connections setting.** A document toggle turns auto-attachment off, so new lines float free; lines already attached stay attached. [LINES, SETTINGS]
7. **Line shapes.** Straight, Curved, Elbow (the default, with 90-degree bends on the grid) and "Two way connections", chosen in the right panel or the floating shape editing bar. Classic has a corner-rounding value for elbows. [LINES]
8. **Editing a path.** A selected elbow line shows a node mid-segment and another at the quarter mark on hover. Dragging one reroutes and leaves a fixed, filled anchor. Right-click gives "Remove joint", and "Reset line" clears all anchors. Straight and curved lines gain a joint by dragging the center node. [LINES]
9. **Line jumps.** Per line, a "Jump" stroke option. Per document: Show line jumps, which line gets the jump (vertical or horizontal, top or bottom in stacking), and the jump style (round, gap, square). [LINES, SETTINGS]
10. **Text on lines.** Double-click the line and type. The label drags along the line or off to either side. A "Text pill" option draws a pill behind it; a "Marker" option adds a circle at the midpoint with optional text. [LINES]
11. **Endpoints.** A dropdown per end (default: one solid arrow); "More" adds further styles to the dropdown by checkbox. There is a swap-ends button and an endpoint-size value. [LINES]
12. **Stroke options.** Width 0.5 to 10 px, dash styles with hover preview, and a "Double" option that draws the line as two parallel lines. Classic accepts a custom dash pattern typed as "5, 5". [LINES]
13. **Default line style.** With nothing selected, changing Stroke in the right panel sets the style for new lines. [LINES]
14. **Lines to rows.** On an entity (ERD) shape a line can be dropped on a particular field; it stays with that field when fields are added or removed. [ERD]
15. **Inserting a shape into an existing line by dropping it on the line.** UNCONFIRMED: the flowchart page implies it but does not describe the gesture. [FLOW]

## 2. Shapes

16. **Shape libraries.** "Browse all shapes" (key M) ticks libraries into the left panel. A "Shapes in use" library is pinned at the top and lists what is on the canvas. Libraries reorder, collapse, and can be removed. [LIBS]
17. **Search.** One search box in the left toolbar finds shapes, tools, toolkits, imports and templates; hovering a result and clicking + pins it to the document's tools. [WELCOME, SHAPES]
18. **Toolkits.** Named bundles of shapes and tools for a purpose (Brainstorming, Process, Flowchart, Software & systems, Team & org), pinned to the toolbar as a unit. [TOOLKIT]
19. **Change shape.** Select, click the Change shape icon, pick another from the same library; text, style and connections stay. Classic allows only basic and flowchart shapes. [SHAPES, FLOW]
20. **Custom shape libraries.** Made under "My libraries". A canvas shape or group is dragged in, or added by right-click > Add to custom shape library. SVG files and Visio stencils (.vss, .vssx, .vsx) import into one; a library exports to a file. A data-linked shape can be saved to one. [LIBS, DATA]
21. **Flex polygon.** A stock shape whose edge nodes are dragged to make a custom outline. [SHAPES]
22. **Shape bank.** Any library can be dragged onto the canvas as an object that dispenses its shapes without running out. A custom bank holds up to 25 objects. [BANK]
23. **Containers.** Dragging an object in makes it a child; moving the container moves the children ("magnetized"); dragging out releases it. An eye icon hides the contents. Read on the Lucidspark page; the Lucidchart pages confirm the Magnetize toggle only. [CONT, SWIM, BLOG]
24. **Swimlanes.** Lanes are added or removed by a count in the right panel; a right-click on a header moves or removes a lane; Orientation flips rows and columns. "Remove Lane" deletes the contents, "Delete" keeps them. Double-click selects one lane, single click the whole pool. Lane and header colors are separate. [SWIM]
25. **Grid layout in a container, frame or lane.** A toggle snaps children into a grid. Dropping on a dark line makes a new row or column; dropping on another object swaps the two, and their lines re-attach. Sizing is "Fit" (grows and shrinks with contents) or "Manual". Children can span cells, and grids nest with inherited spacing. [GRID]
26. **Collapse and expand.** A Collapse icon on the shape editing bar shrinks a frame, container or selected objects to a compact shape. What happens to attached lines is UNCONFIRMED. [COLLAPSE]
27. **Tables.** A plain table with row and column counts (maximum 100 each), merge, striping and border presets. Tab moves to the next cell. Pasting tab-separated data over a selected table fills cells and grows the table to fit. [TABLES]
28. **Entity shapes.** Field count is set in the right panel; Tab and Shift+Tab move between rows; an arrow collapses the entity to its header; alternate rows can be shaded. [ERD]
29. **Smart Containers.** Generated from a dataset: one container per distinct value of a chosen field, one tile per row. A "Group by" dropdown regroups by another field; "Wrap" counts set the layout; all containers match the largest. [SMARTC]
30. **Floor-plan shapes.** Walls resize by end dots and show a length computed from the document's scale; the label can be moved or hidden. Doors and windows snap to a wall, and a center handle flips their side. Lengths cannot be typed. [FLOOR]

## 3. Text and formatting

31. **Themes.** A theme has six named styles: Primary, Secondary and Accent are assigned by shape type (process, decision, terminator and so on); Highlight, Success and Error are for manual use. Choosing a theme restyles all existing and future shapes except those styled by hand. Styles are editable per document, and any shape can be put back on a style from the color menus. [THEME]
32. **Paint Format.** Select the source, click the icon, click a target. Double-clicking the icon keeps it on until Esc. [SHAPES, FLOW]
33. **Copy and paste style.** Right-click > Copy Style / Paste Style, without the text; Option+Cmd+C / Option+Cmd+V for text style. [BLOG, C-KEYS]
34. **Default style.** Right-click a styled shape > "Set Default Style", or change the style with nothing selected. [FLOW, SHAPES, TEXT]
35. **Conditional formatting rules.** IF / THEN / optional ELSE. Conditions: shape type, number of connections, text contains or is empty, a shape-data comparison, location inside a named container or lane, or a formula, joined by AND/OR. Outcomes: a theme style, custom fill/line/text, an icon, a text badge, or a progress fill. [COND]
36. **Rule management.** Each rule shows a count such as "30/30"; hovering highlights the shapes it affects. Rules can be hidden one by one or all at once, applied to all or to a selection, and copied to another document. Precedence between rules is UNCONFIRMED. [COND]
37. **Icon sets.** An icon with a chosen color and position is attached to a shape from the Attributes panel, without a rule. [COND]
38. **Rich text.** Font, size, bold, italic, underline, strikethrough, subscript, superscript, case, lists (bulleted, numbered, checkbox), line spacing, padding, indents, and rotating text 90 degrees. Markdown-like typing works: `*bold*`, `_italic_`, `~strike~`, backticks. Typing `:keyword` picks an emoji. [TEXT]
39. **Text objects.** Double-clicking the canvas makes a text box (the document can be set to make a sticky note instead). A "Block" is text with a border and fill. Pasting code makes a code block. A "textpad" holds long notes as lines that drag to reorder. [TEXT, SETTINGS, TEXTPAD]
40. **Equations.** A shape from an "Equations" library. Double-click opens an editor that takes LaTeX, with a live preview below and a Save button. Rendered by MathJax; a separate shape, not inline in other text. [EQN]
41. **Links on shapes.** A link goes to a URL, to a page of the document (or a new page made on the spot), or to a page of another document. A link icon shows on the shape; View > Show/Hide sets it to always, never or on hover. One link or one action per shape. Cmd+K links selected text. [ACTION, C-KEYS]
42. **Document fields.** Insert menu offers creator, dates and page number as text. [WELCOME]
43. **Fonts and spelling.** Fonts are switched on in a manager, and TTF, OTF and TTC files upload. Spell check has modes Always On, While Editing and Off. [TEXT, SETTINGS]

## 4. Structure

44. **Layers.** Per page, opened from the footer. Clicking a layer's tile, or double-clicking one of its objects, enters that layer for editing; the rest dim. A single click on such an object from the base layer selects the whole layer. Layers have eye and lock icons and reorder by dragging; deleting one deletes its objects. Objects move by right-click > "Copy or move content" > Layer. [LAYERS]
45. **Saved layer view.** "Save layer view" fixes which layers are visible when the document opens and in exports. A PDF option puts each layer on its own page with the base layer repeated. [LAYERS, EXPORT]
46. **Shape sets.** Named tags; a shape may be in several. A panel (View > Shape Sets) ticks selected shapes in or out, and each set has hide, lock and exclude-from-print toggles. Membership is manual. [SETS]
47. **Pages.** Tabs in the footer, with rename, duplicate, delete, move, tab color, convert to master, and make a document from the page. PageUp/PageDown change page. A page of another document imports by Insert > Import page. [WELCOME, C-KEYS, XLUCID]
48. **Master pages.** Right-click a page tab > "Convert to Master"; on another page, "Apply Master". Edits to the master appear on every page using it. Whether master contents can be selected on such a page, and how many masters a page takes, are UNCONFIRMED. [MASTER]
49. **Frames.** A titled region; objects dragged in move with it. "Wrap content" puts a frame round a selection, double-clicking a corner fits it to its contents, and an aspect ratio can be set. Frames become presentation slides. Read on the Lucidspark page. [FRAMES, PRES]
50. **Groups.** Cmd+G / Shift+Cmd+G. A group resizes as one object, scaling shapes, lines and spacing together. The flowchart page says members cannot be edited while grouped. [FLOW, C-KEYS]
51. **Locking.** Four kinds: everything, size and position, style, content. Locked objects show a red outline when selected. A locked child still moves with an unlocked parent. [ARRANGE, SHAPES]
52. **Tags.** Colored named tags on shapes from the Attributes panel; gathering and sorting by tag is in Lucidspark only. [TAG]

## 5. Data

53. **Datasets.** CSV and XLSX upload (3 MB limit); Google Sheets and Microsoft 365 Excel link live. The user picks the header row and optionally a "reference key" column so rows are tracked through insertions and reordering. A document holds several datasets. [DATA]
54. **Linking rows to shapes.** Rows or cells are selected in the data panel and dragged onto a shape, or onto several selected shapes at once. The values then appear in the shape's Data tab. In classic, dropping a row on blank canvas makes a new linked shape. No matching by text is described. [DATA]
55. **Showing data on a shape.** Hovering a field in the Data tab and clicking "Add Text" inserts the value into the shape's text, where it is styled like any text and stays live. A sheet cell's fill color can be applied to the shape. [DATA]
56. **Custom data fields.** Name and value pairs added to a shape, or to the page, with no dataset. [DATA]
57. **Refresh.** Google Sheets: automatic (about every 30 seconds), manual, or never. Excel 365: two-way sync, pull only, or manual, plus a "Push changes" button. Uploaded files change only by "Replace dataset", which keeps the mappings. A refresh keeps edits made in Lucid unless two-way sync is on. [DATA]
58. **Data edited in the panel.** Cells edit by double-click; rows and columns insert by right-click; the panel pops out into its own window. [DATA]
59. **Formulas.** Typed in shape text or a data field, starting `=` or wrapped `{{= }}`. `@"Field"` or `THIS."Field"` reads the shape's own data; `LOOKUP("Set","Key")."Field"` reads a row; `"Set"!E2` reads a cell. Functions reach over the diagram's structure: CHILDREN, PARENT, DESCENDANTS, CONNECTED, UPSTREAM, DOWNSTREAM and their DEEP forms, and PAGE. When results recalculate is UNCONFIRMED. [FORMULA]
60. **Page Insights.** A footer panel counts shapes, lines and objects on the page and in the selection; "Visualize formula" drops a shape holding that formula. [FORMULA, WELCOME]
61. **Dynamic shapes.** Seven gauges (bars, pill, donut, half donut, pie, half pie), each with min, max and a value that is typed, read from shape data, or a formula. [DYN]
62. **Diagram key.** A legend shape built by hand: items have a color or a shape, a label, and drag to reorder; canvas shapes drag onto it. It is not generated from the rules or the diagram. [KEY]
63. **Export of data.** Shape data exports as CSV; a Smart Container exports all rows or only rows changed since import. [EXPORT, SMARTC]

## 6. Automation

64. **Org charts.** Built from a CSV, Excel file, Google Sheet or BambooHR, or by hand. The chart is one object with a dotted outline; clicking the outline changes all people at once. A layout-style menu and spacing sliders set the arrangement. A plus sign on a person adds another; dragging moves a person with their reports; deleting passes reports up to the supervisor. A list view edits the tree as an outline (Enter adds, Tab demotes). [ORG, ORGLAYOUT, ORGMOVE]
65. **Org chart views and data.** A "group view" makes a new page of containers, one per value of a field. Filters and a choice of displayed fields are available. Replacing data asks whether to keep or revert manual edits; "Overlay" merges a second dataset by a shared identifier. [ORGGROUP, ORG, ORGREFRESH]
66. **Offer to convert.** When five or more hand-drawn shapes form a hierarchy with names and titles, Lucid offers to convert them to an org chart; the same for a tree of shapes and a mind map. [ORG, MIND]
67. **ERD from a database.** The user picks a DBMS, copies a query Lucid supplies, runs it, and pastes or uploads the result. Tables then appear in the shape panel grouped by database and schema; dragging them onto the canvas draws relationship lines where keys are declared. Re-importing can update shapes already on the canvas. An ERD exports as SQL for a chosen system (tables only, no connections). [ERD]
68. **Sequence diagram from markup.** Text is typed in a panel and "Build" draws it: `participant A as Alice`, `Alice -> Bob: text`, `-->` dotted, `activate`/`deactivate`, `note over A, B:`, and `alt/else/opt/par/loop/critical ... end`. Clicking the diagram reopens the markup; ungrouping or adjusting it by hand ends that. [SEQ]
69. **Mermaid ("Diagram as code").** A code editor with examples; the diagram updates as the code changes, with errors given by line and column. Eleven types, including flowchart, sequence, class, ER, state, Gantt and C4. The diagram is changed only through its code. Whether it can be converted to ordinary shapes is UNCONFIRMED. [MERMAID]
70. **Process diagram from CSV.** Columns: Id, Name (a shape name, "Line" or "Page"), Shape Library, Page ID, Contained By (a container, or `id:row` for a lane), Line Source, Line Destination, arrow types, Text Area n. Imports once, with automatic layout and no styling; marked experimental. [CSV]
71. **Auto layout.** Arrange > Auto Layout offers "Grid" or "Hierarchy" for a whole diagram. "Tidy up" snaps a selection to a grid near where it was. Grid layout can keep lines routed automatically or clean them once ("Quick cleanup lines"). [FLOW, ARRANGE, GRID]
72. **AI generation and editing.** A prompt (Cmd+J) makes flowcharts, ERDs, mind maps and org charts from text, an image or a data file. With a diagram selected, a prompt edits it in place. Other uses: writing a conditional formatting rule, making linked shapes for the remaining rows of a dataset, turning a diagram into an outline, expanding a mind-map node. "Plan mode" proposes a plan before editing. [AI, MIND, C-KEYS]
73. **Process Agent.** A chat that asks clarifying questions, then draws a process with a context frame, key and outline. It revises by further prompts and offers suggestions the user accepts, ignores or discusses, each with a jump to its place. One diagram per document. [AGENT]

## 7. Interactivity

74. **Actions.** A shape can toggle, show or hide chosen layers, switch chosen conditional formatting rules on and off, or start an email. While editing it is triggered by Shift+Cmd+Click (hovering shows the hint); viewers simply click, and a toggle changes only their own view. Links work in an exported PDF; actions do not. [ACTION, LAYERS, COND]
75. **Hotspots.** A shape in the Standard library that carries an action or link, is visible while editing, and is invisible when presenting, publishing or printing. It is the way to make a line clickable. Described only on a community page; the help center mentions it without saying how one is made. [C-HOT, ACTION, PUBLISH]
76. **Presentations.** Slides are rectangles on the canvas ("Add Slide") or existing frames. They are ordered in a panel, each with an aspect ratio and a transition time; a document can hold several presentations. Arrow keys move between slides. Export to Google Slides, PowerPoint or PDF. Whether transitions pan and zoom is UNCONFIRMED. [PRES]
77. **Embedded media and link cards.** A pasted URL becomes a thumbnail card or an embed; the "Video" library plays YouTube/Vimeo in presentation mode. Images can be attached to a shape and open from an icon on its corner (not exported). [EMBED, LIBS, ATTACH]

## 8. Finding and navigating

78. **Find and replace.** Cmd+F; F3 / Shift+F3 step through results. Scope is the document, the current page or the selection. Options: case, whole word, and a single-character `*` wildcard. Matches highlight on the canvas. A "Semantic" AI mode is named on the text page only. [FIND, TEXT, C-KEYS]
79. **Finding features and selecting by kind.** F1 lists every shortcut. The classic editor has a "Find and Use Features" search over commands and help; in the new editor the left-toolbar search and the AI prompt ("where is X") do this. The Select menu selects all lines, or all lines of one color, for bulk styling. [WELCOME, AI]
80. **Keyboard and view navigation.** A mode switched by Cmd+Option+K: Tab and Shift+Tab step through objects in reading order, Cmd+Arrow selects the nearest object in a direction, Enter goes into a group or container and Shift+Enter comes out. Single-letter tools include T text, F frame and X expand. Space-drag or right-drag pans; a mini map jumps on click. No outline panel of a page's objects was found; the nearest is a table of contents of frames, on the Lucidspark page. [KBNAV, C-KEYS, VIEW]

## 9. Canvas aids

Covered under items above where a gesture belongs to a feature; the rest:

- **Grid and snapping.** Grid shown as graph lines, simple lines or dots, with a size. Separate toggles for snap to grid, snap to objects and snap to guides. [SETTINGS]
- **Guides and rulers.** Guides are made by right-clicking the canvas (Create Horizontal/Vertical Guide), with show, snap and clear-all controls. Rulers and a margin outline toggle. Dragging guides out of rulers is UNCONFIRMED. [SETTINGS]
- **Feedback while moving.** A solid line means centers align and a dotted line edges; the X/Y position shows under the moving object, and distances to neighbors show in the document's units. [ARRANGE]
- **Align, distribute, match size.** Alignment is to the object that was right-clicked. Distribute needs three or more. Match Size offers width, height or both. Cmd+Arrow aligns in a direction. [ARRANGE, FLOW, C-KEYS]
- **Make room.** Press X and drag horizontally or vertically; everything beyond the cursor shifts to open a gap. [FLOW, FRAMES]
- **Nudging.** A document setting: when a container, table or other object grows or is moved, neighbors are pushed aside instead of overlapped. [NUDGE]
- **Page and canvas.** Infinite canvas, or pages with size and orientation. "Auto tiling" adds page tiles as content overflows. A content scale is set against the page, units are chosen, and a drawing scale (such as 3/16" = 1') can be set. [SETTINGS, FLOOR]
- **Resize and move modifiers.** Shift keeps proportions, Option resizes from the center, Option-drag copies, Shift+Arrow moves in smaller steps. [SHAPES, C-KEYS, BLOG]

## 10. Import and output

- **Imports.** Visio .vsdx, .vsd, .vdx and stencils; draw.io .drawio/.xml; OmniGraffle, only when saved as a flat file, not a package; BPMN 2.0; Gliffy (named, with no detail: format UNCONFIRMED). A JPEG or PNG is rebuilt as shapes by AI. Each import makes a new document. [IMPORT]
- **Exports.** PDF, PNG, JPEG, SVG, Visio VSDX and VDX, BPMN, CSV of shape data, JSON. Options: crop to content, custom crop, three quality presets, a page per layer, split by page tiles. A transparent background and selection-only export were not found. [EXPORT]
- **Accessible PDF.** The PDF export has a mode in which each object is given alt text and the reading order is set by dragging a numbered list. [A11Y]
- **Revision history.** Versions are made automatically and can be named and filtered to named ones. A version previews, restores, or becomes a new document. Two versions, or two documents, compare side by side with a filterable list of added, deleted and changed objects (style, attributes, data). Retention is UNCONFIRMED. [REV, COMPARE]

## 11. Other distinctive ideas

- **Shape editing bar.** A floating bar of the commonest controls appears at a selection only while the right panel is closed, and can be dragged elsewhere. [WELCOME]
- **Timeline.** A dated strip whose unit is days, weeks, sprints, months or quarters; a card dropped on it takes that date, and one dropped quickly is placed by its own date. [TIMELINE]
- **Dynamic Table.** A grid whose rows and columns are values of a field (tag, fill color, custom); items sit in the cell that matches and move when the field changes. [DYNTABLE]
- **Set thumbnail.** Right-click an object or frame > "Set thumbnail" chooses what represents the document. [EMBED]

## URLs read

All help-center URLs begin `https://help.lucid.co/hc/en-us/`.

Index pages:
- categories/14652087316628-Lucidchart
- categories/360004216112-Lucid-basics
- sections/14660069795860-Get-started
- sections/14660753054484-Work-with-Lucidchart
- sections/14660832038932-Data-visualization
- sections/360010541611-Lucid-basics
- sections/360010486211-Document-management
- sections/20500236158996-Collaborate-and-share
- the help center's home page and four of its search result pages

Articles, by key:
- LINES: articles/16157138194836-Add-and-style-lines-in-Lucidchart
- SHAPES: articles/16390096079764-Add-and-customize-shapes-in-Lucidchart
- TEXT: articles/16361791013524-Add-and-style-text-in-Lucidchart
- FLOW: articles/16300314888724-Create-a-flowchart-in-Lucidchart
- SWIM: articles/16266057248660-Add-and-format-swim-lanes-in-Lucidchart
- THEME: articles/31943184130452-Apply-preset-themes-to-style-shapes-in-Lucidchart
- IMPORT: articles/16389149809428-Import-files-into-Lucidchart
- WELCOME: articles/11970952773652-Welcome-to-Lucidchart
- TOOLKIT: articles/55593988353044-Use-toolkits-in-Lucid
- DATA: articles/16493391394068-Link-data-to-a-Lucidchart-document
- LAYERS: articles/16296419779476-Add-layers-to-a-Lucidchart-document
- TABLES: articles/16363858040852-Add-and-style-tables-in-Lucidchart
- COND: articles/16293796201108-Add-conditional-formatting-in-Lucidchart
- FLOOR: articles/15990705664788-Create-floor-plans-to-scale-in-Lucidchart
- SETS: articles/48299426115476-Use-shape-sets-to-manage-visibility-in-Lucidchart
- FORMULA: articles/15179329448596-Use-formulas-in-Lucidchart
- EQN: articles/15047405389716-Create-mathematical-equations-in-Lucidchart
- ACTION: articles/15059514038420-Add-an-Action-or-link-to-a-shape-in-Lucidchart
- ATTACH: articles/14635928052372-Attach-images-to-objects-in-Lucidchart
- COMPARE: articles/14564198976532-Compare-two-Lucidchart-documents
- KEY: articles/15056691992980-Add-a-diagram-key-in-Lucidchart
- LIBS: articles/14931750819476-Shape-libraries-in-Lucidchart
- MASTER: articles/14400170727700-Create-a-master-page-in-Lucidchart
- ORG: articles/16463330693268-Create-an-org-chart
- ORGLAYOUT: articles/44819450386964-Change-the-layout-of-an-org-chart
- ORGMOVE: articles/44819294208788-Manually-move-delete-or-edit-employee-shapes-on-an-org-chart
- ORGREFRESH: articles/44818996736916-Refresh-or-replace-data-for-an-org-chart
- ORGGROUP: articles/44819393745556-Add-a-group-view-to-an-org-chart
- ERD: articles/16471565238292-Create-an-Entity-Relationship-Diagram-in-Lucidchart
- SEQ: articles/16262874090900-Create-a-sequence-diagram-with-UML-markup-in-Lucidchart
- SMARTC: articles/14690463943572-Visualize-data-with-Smart-Containers
- DYN: articles/14698910896532-Visualize-data-with-dynamic-shapes
- MERMAID: articles/29549366940948-Diagram-as-code-with-Mermaid-in-Lucidchart
- CSV: articles/15927090927508-Create-a-process-diagram-from-CSV-import
- SETTINGS: articles/15578781626772-Adjust-document-and-board-settings
- ARRANGE: articles/14589107304468-Organize-and-arrange-objects
- EXPORT: articles/16324571257492-Export-or-print-a-Lucid-document
- MIND: articles/20151185350036-Create-a-mind-map-in-Lucid
- EMBED: articles/13646913076244-Embed-links-and-media-in-Lucid
- DYNTABLE: articles/14789147895316-Add-a-Dynamic-Table-to-a-Lucid-document
- TIMELINE: articles/14595226846996-Add-a-Timeline-to-a-Lucid-document
- COLLAPSE: articles/47610955892756-Collapse-and-expand-content-in-Lucid
- NUDGE: articles/50840181093140-Enable-or-disable-content-nudging
- FIND: articles/25346550290068-Find-and-replace-text-in-Lucid
- XLUCID: articles/9189474296084-Import-and-export-within-Lucid
- TAG: articles/14970913626516-Add-a-tag-to-an-object-in-Lucid
- GRID: articles/34727996594324-Use-grid-layout-to-organize-content-in-Lucid
- TEXTPAD: articles/56210803573268-Use-a-textpad-in-Lucid
- BANK: articles/55514719896468-Use-shape-banks-in-Lucid
- REV: articles/16079471374996-Revision-history-in-Lucid
- PRES: articles/15994195704596-Create-a-presentation-in-Lucid
- PUBLISH: articles/16181914460692-Publish-or-embed-a-Lucid-document (read for hotspots only)
- AI: articles/30324063850516-Boost-productivity-with-Lucid-AI
- AGENT: articles/46461638983316-Use-the-Process-Agent-to-build-complex-diagrams-faster-with-Lucid-AI
- A11Y: articles/18956546325140-Make-Lucid-documents-more-accessible
- KBNAV: articles/30939569926164-Navigate-objects-in-Lucid-with-a-keyboard
- VIEW: articles/15154609056916-Navigate-the-Board-and-Canvas-View-Controls (Lucidspark)
- CONT: articles/14974422704916-Use-Containers-to-organize-and-hide-content-in-Lucidspark (Lucidspark)
- FRAMES: articles/14877877180564-Organize-content-with-Frames-in-Lucidspark (Lucidspark)

Fallback pages outside the help center:
- C-HOT: https://community.lucid.co/inspiration-5/difference-between-a-hotspot-action-and-link-preview-1010
- C-KEYS: https://community.lucid.co/product-questions-3/list-of-available-keyboard-shortcuts-in-lucid-11502
- BLOG: https://lucid.co/blog/lucidchart-shortcuts

## Tried and could not read

None failed to fetch. Not found as pages at all:
- A Lucidchart article on containers or on frames; the Lucidspark ones stand in.
- A help-center article on hotspots; a community page stands in.
- A help-center list of shortcuts; the product shows it on F1, and a community post stands in.
- Any page describing an outline or navigation panel of a page's objects.

Deliberately not read: the mobile app, AWS cost modeling and cloud pages, Lucid Cards, the Data Hub, the remaining org chart styling pages (colors, photos, shape style, filter, fields, import formatting), Process Capture, and everything on sharing, accounts and integrations.

---

# draw.io editing features: an inventory from its documentation

**How this was read.** The documentation has moved: `https://www.drawio.com/doc/` now returns 404 and everything lives under `https://www.drawio.com/docs/` (manual, reference, tutorials) and `/blog/`. I read about 95 pages through the web fetch tool, which returns a model's digest of each page, not the raw page. So every item below is what a page was reported to say; exact key names and menu paths should be checked against the page before being relied on. Where a page did not say something, the item is marked UNCONFIRMED. Nothing here is from memory.

Two places where the docs disagree with themselves are noted in the items (1.2 and 7.6).

---

## 1. Connectors

1.1 **Floating and fixed ends.** A floating end slides round the shape's perimeter to the shortest route as shapes move; a fixed end stays on one connection point. Each end is one or the other independently. Floating ends show a blue circle, fixed ends a green cross. https://www.drawio.com/docs/manual/connectors/connector-fixed-vs-floating/

1.2 **Drawing each kind.** Floating: hover a shape, drag from one of four direction arrows, drop when the target's outline turns blue. Fixed: hover to show connection points (small crosses), drag from one, drop on a point that highlights green; or hover the outline until it turns green to fix at that exact spot. A modifier fixes a point inside the shape: this page's text says Shift and its caption says Alt; the connection-points page says Shift forces floating and Alt forces fixed-inside; the shortcuts page says Shift shows only fixed points. https://www.drawio.com/docs/manual/connectors/connector-fixed-vs-floating/ and https://www.drawio.com/docs/manual/shapes/shape-connection-points-customise/

1.3 **Hover arrows: clone and connect.** Clicking a direction arrow clones the shape (label included) on that side and connects it; if a shape is already there, it connects the two instead. Hovering the arrow offers a small picker of common shapes. Ctrl+drag from an arrow places the clone where released. Alt+Shift+arrow key does the same from the keyboard. https://www.drawio.com/docs/manual/connectors/connect-shapes/

1.4 **Connect by dropping a library shape.** Drop a library shape on a direction arrow of an existing shape to add and connect it; drop it on the loose end of a connector (blue circle) to attach it. Alt+click a library shape with something selected adds and connects it. https://www.drawio.com/docs/manual/connectors/connect-shapes/

1.5 **Copy on Connect.** A setting: dropping a new connector on empty canvas adds a copy of the source shape at that point, connected. On by default in the Sketch theme; Ctrl held drops only the line. https://www.drawio.com/docs/manual/shapes/copy-on-connect/

1.6 **Waypoints.** Dragging a segment adds or removes waypoints automatically; right-click has Add Waypoint, Remove Waypoint, Clear Waypoints. Exact Left/Top of each waypoint can be typed in the Arrange tab. Alt while dragging an end stops it attaching; Alt+Ctrl puts it on the grid unattached. With the Straight style a waypoint snaps to 45 degrees with a blue guide. https://www.drawio.com/docs/manual/connectors/waypoints-connectors/

1.7 **Waypoint (routing) styles.** Chosen in the Style tab: straight, orthogonal, horizontal and vertical (for trees), two isometric variants, curved, entity relation, and "Auto-route around shapes". Line style separately: sharp, rounded, curved. What Simple and the isometric variants do in detail: UNCONFIRMED (isometric is said to attach at 30 degrees through the center). https://www.drawio.com/docs/manual/styles/connector-styles/

1.8 **Auto-route around shapes.** A per-connector style: right-angled path that avoids other shapes, recomputed whenever a shape is moved, resized, aligned, dropped on or off the path, or a layout is run; previewed live during a drag. Dragging the line by hand turns it off for that connector. A one-time version is Arrange > Layout > Orthogonal Routing. No effect inside layout containers. https://www.drawio.com/docs/manual/connectors/connectors-auto-route/

1.9 **Follow Terminals and Orthogonal Ends.** Two tick boxes under Effects. Follow Terminals moves manual waypoints with the connected shapes. Orthogonal Ends makes a straight or curved floating end meet the shape at a right angle. https://www.drawio.com/blog/connector-updates/

1.10 **Line jumps.** Per connector, where lines cross: none, arc, gap or sharp. Sizes: UNCONFIRMED. https://www.drawio.com/docs/manual/styles/connector-styles/

1.11 **Connector kinds and patterns.** "Connection" menu: line, link (double line), arrow, simple arrow, tapered arrow (width dragged by two yellow handles), filled line, pipe, wire. Pattern: solid, dashed, dotted, or Custom as a space-separated list of dash and gap lengths (`1 4 3 10 1 1`). https://www.drawio.com/docs/manual/styles/connector-styles/ and https://www.drawio.com/blog/new-connector-styles/

1.12 **Arrowheads.** Start and End drop-downs in the Style tab; clicking (not dragging) the round handle at an end opens the arrowhead menu for that end; a floating toolbar on the selected connector has a short picker. Size and Offset per end (negative offset ends inside the outline); Start Fill / End Fill toggles. Crow's-foot ends come as ready-made connectors in the Entity Relation library. https://www.drawio.com/docs/manual/connectors/change-connector-arrows/

1.13 **Several labels on a line.** Double-click the line where the label should go, or drop a Text shape on it; any number. Each is moved by its diamond handle; copy and paste puts a label under the cursor on another line. Labels take the connector's text style until one is changed; "Use Connector Style" resets. Background can be transparent (the line stops at the label), solid, or the page background. https://www.drawio.com/docs/manual/connectors/connector-labels/

1.14 **Auto Label Placement.** A tick box: on horizontal segments the label sits just above the line (below if blocked); on vertical or diagonal ones it sits on the line and cuts a gap; it avoids bends and arrowheads and is re-placed when the route changes. https://www.drawio.com/docs/manual/connectors/connector-labels/

1.15 **Snap to Point.** A property on a shape or a connector: floating ends then jump to the nearest connection point as things move, never between points. https://www.drawio.com/docs/manual/connectors/snap-to-point/

1.16 **Connector ties (bundles).** Select lines and choose Bundle, or Alt+Shift+drag across them: a "tie" appears and the lines run side by side through it. Dragging the tie moves the bundle; Ctrl+drag adds a second tie; Unbundle or Delete releases. Bundled lines are not auto-routed. https://www.drawio.com/docs/manual/connectors/connector-ties/

1.17 **Waypoint shape.** A tiny circle shape that connectors attach to, for joining and branching lines; dropping it on a line splits the line in two. https://www.drawio.com/docs/manual/shapes/waypoint-shape/

1.18 **Default connector, globally or per source shape.** "Set as Default Style" for all new lines; "Use for New Connections from Source" makes lines drawn from that one shape take a style. https://www.drawio.com/docs/manual/styles/connector-styles/

1.19 **Reverse, flip, flow animation.** Arrange tab reverses ends (labels swap too) or flips the route. "Flow Animation" makes dashes run source to target, with duration, timing and direction properties; kept in SVG and animated GIF export. https://www.drawio.com/docs/manual/connectors/ and https://www.drawio.com/docs/manual/connectors/connector-animate/

## 2. Shapes

2.1 **Four ways to add.** Double-click empty canvas for a small picker of common shapes; click a library shape (stacks down the left of the diagram); drag from the library; or the hover arrows. New shapes take the current default style; Shift+click/drag uses the original plain style. https://www.drawio.com/docs/manual/shapes/quick-add-shapes/

2.2 **Libraries.** Left panel of collapsible libraries; "More Shapes" at the bottom turns libraries on and off. https://www.drawio.com/docs/manual/shapes/

2.3 **Shape search.** Field at the top of the panel; searches open and closed libraries by name and tags; results paged with "More results". Whether custom libraries are searched: UNCONFIRMED. https://www.drawio.com/docs/manual/shapes/shape-search/

2.4 **Scratchpad.** A personal library at the top of the panel: drag a selection onto it or press its +; click an item to insert. Pencil opens an editor to rename, reorder, delete, and Export as a library `.xml`. Where it is kept between sessions: UNCONFIRMED. https://www.drawio.com/docs/manual/editor/panels/scratchpad/

2.5 **Custom libraries.** File > New Library; holds shapes, groups, containers and images dragged in from the canvas or the disk; one `.xml` file that can be shared or loaded by URL parameter (`clibs`). https://www.drawio.com/docs/manual/advanced/custom-shape-libraries/

2.6 **Custom shapes as stencil XML.** Arrange > Insert > Shape opens Edit Shape: paste XML, Preview. `<shape w h aspect strokewidth>` with `<connections>` (constraints at 0..1 coordinates, optional perimeter projection), one `<background>` outline, and a `<foreground>` of paths (`move line quad curve arc close`), `rect roundrect ellipse`, `text`, `image`, `include-shape`, with `save`/`restore` and `fillstroke`. Colors may be literal or refer to the cell's fill, stroke, font. Built-in shapes use the same format. https://www.drawio.com/docs/manual/shapes/shape-complex-create-edit/

2.7 **Edit Connection Points.** Right-click or Alt+Shift+K: a visual editor; double-click to add, drag to move (snaps to grid), Delete, typed Dx/Dy. Or in the style string: `points=[[0,0.5],[1,0.5]];` with optional perimeter flag and pixel offsets. https://www.drawio.com/docs/manual/shapes/shape-connection-points-customise/

2.8 **Replace by dropping.** Drag a library shape over a shape on the canvas until a replace icon shows, drop on the icon; with several selected, all are replaced. Shift+click a library shape replaces the selection. What is kept (label, size, connections): UNCONFIRMED on the pages read. https://www.drawio.com/docs/manual/shapes/replace-shapes/

2.9 **Swap.** Select two shapes and press Swap in the Arrange tab, or Shift+drag one over the other; connectors stay attached and reroute. https://www.drawio.com/blog/swap-shapes/

2.10 **Edit Style.** Ctrl/Cmd+E shows the shape's whole style as text, `key=value;` pairs, e.g. `rounded=1;whiteSpace=wrap;html=1;sketch=1;fillColor=#dae8fc;strokeColor=#6c8ebf;arcSize=24;`. https://www.drawio.com/docs/manual/styles/shape-styles/

2.11 **Property list.** At the foot of the Style tab, a searchable table of every further style key that applies to the selection (text field, tick box or drop-down per key); with several selected, only the shared ones. https://www.drawio.com/docs/manual/shapes/shape-properties/

2.12 **Copy and paste style.** Alt+C / Alt+V for the whole style; Ctrl+Alt+C / Ctrl+Alt+V for text style alone. https://www.drawio.com/docs/reference/shortcuts/shortcut-styles/

2.13 **Default styles.** Style a shape, "Set as Default Style" (Ctrl+Shift+D): new shapes take it; library thumbnails preview it. Shape and connector defaults are separate; Clear Default Style resets both. A shape made from a hover arrow copies its neighbor instead. Whether defaults persist per file or session: UNCONFIRMED. https://www.drawio.com/docs/manual/styles/default-styles/

2.14 **Shape styling extras.** A swatch palette that sets fill and outline together; gradient with direction; Glass; "Multiple" (stacked copies behind); perimeter spacing; custom shadow color, blur and offset. https://www.drawio.com/docs/manual/styles/shape-styles/

2.15 **Freehand.** A panel with Brush (width slider), Polygon and Tie modes; each stroke becomes an image-like shape that can be styled, labelled and connected to. https://www.drawio.com/docs/manual/shapes/freehand-drawing/

2.16 **Enumerate.** A property that shows a yellow number on each chosen shape, in z-order; "Enumerate Value" overrides. https://www.drawio.com/docs/manual/shapes/number-shapes/

2.17 **Lock.** Ctrl+L: a locked shape cannot be moved, edited or connected to and shows a dashed selection outline. https://www.drawio.com/docs/manual/editor/lock-elements/

## 3. Text

3.1 **Labels.** Select and type, or double-click; Enter ends, Shift+Enter breaks the line. Double-clicking empty canvas offers a text-only shape that sizes to its words. https://www.drawio.com/docs/manual/text/labels-add/

3.2 **HTML labels.** A label is HTML when the style has `html=1`: part of a label can be bold, colored, a list, a link, super/subscript. An HTML button shows the tags for direct editing; Clear Formatting; Ctrl+Shift+V pastes plain. https://www.drawio.com/docs/manual/styles/text-styles/

3.3 **Word wrap.** Stored as `whiteSpace=wrap` in the style; the Word Wrap and Formatted Text toggles are under Text tab > Advanced. Their exact behavior when off: UNCONFIRMED. https://www.drawio.com/docs/manual/export/export-to-svg/ and https://www.drawio.com/docs/manual/styles/shape-styles/

3.4 **Convert labels to SVG.** Per shape tick box: an HTML label is written as real SVG text, for viewers without `foreignObject`. Only simple tags qualify; the box is disabled otherwise, and a warning shows if a later edit breaks it. Deliberately per shape because wrapping may differ. https://www.drawio.com/docs/manual/text/svg-labels/

3.5 **Math.** Extras > Mathematical Typesetting, for the whole diagram. AsciiMath between backticks, LaTeX between `$$...$$` or `\(...\)`, set by MathJax, always drawn as SVG. PDF export lays the source over each equation as invisible text so it can be searched and copied. Turning it off shows the source. https://www.drawio.com/docs/manual/text/math-typesetting/

3.6 **Placeholders.** With "Placeholders" ticked in a shape's Edit Data, `%name%` in its label or tooltip is replaced by the property of that name on the shape, else its nearest container, else the page, else the file. Unknown names print as typed. https://www.drawio.com/docs/manual/advanced/placeholders/

3.7 **A label bound to a property.** A property named `placeholder` makes the whole label show another property; typing in the label then writes to the nearest scope that holds it. https://www.drawio.com/docs/manual/advanced/placeholder-scope/

3.8 **Predefined placeholders.** `%id%`, `%width%`, `%height%`, `%length%` (with units, honoring drawing scale), `%date%`, `%time%`, `%date{format}%`, `%pagenumber%`, `%pagecount%`, `%page%`, `%filename%`. https://www.drawio.com/docs/reference/predefined-placeholders/

3.9 **Tooltips and links.** Alt+Shift+T sets a tooltip; Alt+Shift+L a link to a URL, another page, or an action. Without a tooltip, hovering shows the shape's custom properties. https://www.drawio.com/docs/manual/shapes/shape-data/

3.10 **Label position, spacing, autosize.** Text tab: alignment, position outside the shape, spacing per side, vertical text, line height, label padding. Autosize (Ctrl+Shift+Y) sets the shape's height to its label. https://www.drawio.com/docs/manual/styles/text-styles/ and https://www.drawio.com/docs/manual/shapes/autosize/

## 4. Structure

4.1 **Layers.** Ctrl+Shift+L window: add, duplicate, rename, delete, reorder, hide, lock, move selection to layer, select all on a layer. A shape is on one layer; lines may cross layers; z-order is within a layer. https://www.drawio.com/docs/manual/layers/

4.2 **Tags.** View > Tags: any number per shape, case-sensitive, no spaces. Eye hides or shows by tag; clicking the name shows only that tag plus untagged; tick box selects all with the tag. Works in the viewer too. https://www.drawio.com/docs/manual/links-tooltips-tags/tags-in-diagrams/

4.3 **Containers.** Drop a shape on a container while its outline is purple to put it in; drag out to remove; Alt+drop to lay it on top without joining. Any shape can be made one ("Container" property). https://www.drawio.com/docs/manual/shapes/container-shapes/

4.4 **Collapse and expand.** A −/+ at top left of containers and swimlanes (other shapes with `collapsible=1`); Shift-click shifts siblings to make room; Ctrl+Home / Ctrl+End by keyboard; a separate collapsed size is kept. How connectors to hidden children are drawn: UNCONFIRMED. https://www.drawio.com/docs/manual/editor/group-shapes-connectors/

4.5 **Groups.** Ctrl+G / Ctrl+Shift+U. First click selects the group, each further click goes one level in; Alt-click picks the innermost. Resizing scales children (Ctrl: frame only). `transparentBounds=1` groups have no size of their own, only padding, and vanish with their last child. https://www.drawio.com/docs/manual/editor/group-shapes-connectors/

4.6 **Tables.** Toolbar tool, drag out rows by columns. Click selects table, then cell, then row. Rows and columns added from the Arrange tab; Ctrl+Enter duplicates a row; rows drag to reorder or into another table; cells merge. Orange handles pull out a title band for table, rows or cells. As "container" tables the cells hold shapes, which is how cross-functional swimlanes are made. https://www.drawio.com/docs/manual/shapes/tables/

4.7 **List shapes.** A titled stack of rows (used for classes and entities): Ctrl+Enter adds a row, arrows reorder, shapes can be dropped in as rows, lines attach to a row's sides, lists nest and collapse. https://www.drawio.com/docs/manual/shapes/list-shapes/

4.8 **Layout shapes and layout containers.** Containers that lay out their own contents (flow, tree, org chart, balloon, mindmap) and re-run when a shape is added or removed; the container grows to fit. Arrange > Insert > Layout gives one with no frame. Whole-diagram layouts treat each as one shape. https://www.drawio.com/docs/manual/shapes/automated-layout-shapes/ and https://www.drawio.com/blog/layout-shapes/

4.9 **Pages.** Tabs under the canvas: insert, duplicate, rename (links follow), drag to reorder, sort, and "page groups" that collapse a run of tabs. https://www.drawio.com/docs/manual/pages/

4.10 **Backgrounds.** Per page: color (with gradient), image, or another page of the same file shown behind and not selectable. https://www.drawio.com/docs/manual/editor/panels/background/

4.11 **Page view.** On: grid stops at the paper and dashed lines show page breaks. Off: grid fills the canvas. https://www.drawio.com/docs/manual/editor/panels/editor-page-view/

## 5. Data

5.1 **Edit Data.** Ctrl/Cmd+M: a table of name/value properties on a shape or line, plus its ID (Ctrl-double-click to change; checked for uniqueness). `label`, `id`, `placeholders` reserved. https://www.drawio.com/docs/manual/shapes/shape-metadata/

5.2 **Where data shows.** As the hover tooltip (unless a tooltip is set), in the viewer and presentation mode, and through placeholders. Copy Data / Paste Data moves it between shapes. https://www.drawio.com/docs/manual/shapes/shape-data/

5.3 **Page and file properties.** Edit Data with nothing selected sets page properties; File > Properties sets file ones; shape beats page beats file. https://www.drawio.com/docs/manual/advanced/global-custom-properties/

5.4 **Searching data.** Find and the panel's search field match labels, tags, tooltips and custom properties. https://www.drawio.com/docs/manual/editor/panels/search-omnibox/

5.5 **Style rules.** Per page (File > Page Setup > Advanced): "where property X compares to V, set these styles". Comparisons =, ≠, <, >, contains, empty, and a numeric color scale; optional tag filter; first rule wins; up to 100. The stored style is untouched; the inspector shows a funnel where a rule governs and refuses edits there. A button inserts a legend. https://www.drawio.com/docs/manual/pages/style-rules/

5.6 **Data sources.** Per page: a Google Sheet or CSV URL with a key column, either filling the data of matching shapes or generating one shape per row from a template; refreshed by hand, as one undo step; rows gone can delete, fade or keep their shapes. Not in the desktop app. https://www.drawio.com/docs/manual/pages/data-sources/

## 6. Automation

6.1 **Layouts.** Arrange > Layout: Flow and Tree (vertical/horizontal), Radial Tree, Balloon Tree, Mindmap, Organic, Org Chart, Circle, Parallel, Orthogonal Routing. Driven by connections; applies to the page, or to one selected container's contents. Dialog options: edge style (or keep existing), corners, resize nodes, preserve origin, use selection as root; last values remembered. Several run on ELK. https://www.drawio.com/docs/manual/layouts/

6.2 **Custom layout as JSON.** A list of `{"layout":name,"config":{...}}` steps run in order (e.g. a layered layout, then spreading parallel edges); the same list is accepted by CSV import, the desktop `--layout` flag and URLs. https://www.drawio.com/docs/reference/json-layout-specification/

6.3 **Insert from Text.** Arrange > Insert > Advanced > From Text. Flow kinds: one `a->b` or `a->label->b` per line. Trees and mindmaps: an indented outline. Lists: a heading, items beneath, blank line between entities. With "Editable" the result sits in a layout container with a pencil; text and diagram stay in step (edit a line: label changes, style and size kept; add a line: a shape styled like its siblings). https://www.drawio.com/docs/manual/insert/insert-from-text/

6.4 **Mermaid.** Arrange > Insert > Mermaid, as native shapes in a group (default) or one SVG. Enter on the group reopens the code; on regenerating, style and label edits survive, positions and added shapes do not. Ungroup discards the source. https://www.drawio.com/docs/manual/mermaid/

6.5 **PlantUML.** Advanced > PlantUML with Preview; Diagram or Image; a partial client-side implementation; hand-added shapes are not written back. Desktop availability: UNCONFIRMED. https://www.drawio.com/docs/manual/insert/insert_plantuml/

6.6 **CSV import.** Lines starting `#` configure, the rest is CSV, one shape per row, `%column%` substituted. Directives: `# label`, `# style`, `# stylename` + `# styles`, `# parentstyle`, `# connect` (JSON: from, to, label, style, invert), `# identity`, `# namespace`, `# link`, `# ignore`, `# width`, `# height`, `# padding`, `# layout`, `# container`, `# nodespacing`, `# levelspacing`, `# edgespacing`, `# parent`, `# list`; `##` is a comment. Unignored columns become shape data. With `# identity`, importing again updates matching shapes in place. https://www.drawio.com/docs/manual/insert/insert-from-csv/

6.7 **SQL.** Advanced > SQL: one entity (table) shape per table with a row per column. Relationships are drawn by hand; which statements are parsed: UNCONFIRMED. https://www.drawio.com/docs/manual/insert/insert-sql/

6.8 **Generate (AI).** A chat panel: describe a diagram, preview versions, insert; attach the file, page or selection and "Apply" changes to the canvas. The model returns the native XML. https://www.drawio.com/docs/manual/generate/ and https://www.drawio.com/docs/manual/generate/ai-models/

6.9 **"Smart templates".** Named only as a link to examples; how they work: UNCONFIRMED. https://www.drawio.com/docs/manual/generate/

6.10 **Guidance for models writing the format.** A published rule list (uncompressed XML, the two structural cells, unique IDs, no XML comments, match `perimeter=` to the shape), an XSD, a style reference with a checklist, and an MCP server whose tools take XML, Mermaid, PlantUML or CSV. https://www.drawio.com/docs/reference/diagram-generation/

## 7. Finding and navigating

7.1 **One search field for everything.** The shapes panel's field finds library shapes, text in the diagram, page names, some menu commands (typing `bold` or `clear` runs them on the selection), and offers Generate; it remembers the last five actions. `/` jumps to it from the canvas. This is the nearest thing to "quick actions"; no feature of that name was found. https://www.drawio.com/docs/manual/editor/panels/search-omnibox/

7.2 **Find.** Edit > Find: steps through matches with a 2/5 counter, Shift+Enter back; regular expressions; All Pages. Replace is named on the panels page but its working is UNCONFIRMED. https://www.drawio.com/docs/manual/shapes/find-shapes/

7.3 **Outline.** Ctrl+Shift+O: a small overview window; click to move the canvas there. https://www.drawio.com/docs/manual/editor/panels/

7.4 **Text Outline.** Alt+Shift+U: the page as a tree of shapes and connectors, navigable by arrows, selecting as it goes; made for screen readers. https://www.drawio.com/docs/reference/shortcuts/keyboard-navigation/

7.5 **Keyboard on the canvas.** Tab walks shapes in z-order and steps into containers and tables; Alt+arrows select the nearest shape in a direction; Shift+arrows move by a grid step; Ctrl+Enter opens the shape picker or duplicates. https://www.drawio.com/docs/reference/shortcuts/keyboard-navigation/

7.6 **Mouse modifiers.** Ctrl+drag clones; Alt+drag forces a rubber band from anywhere; Alt on release includes partly covered shapes; Alt+click selects the next shape down the stack; Alt while moving ignores grid and guides; Shift on a resize keeps proportions; Space or right-drag pans. Inserting blank space by dragging is given as Alt+Ctrl+Shift in the text and Ctrl+Shift in a caption. https://www.drawio.com/docs/reference/shortcuts/modifier-shortcuts-in-diagrams/

7.7 **Move an area.** Ctrl+Shift+drag from empty canvas moves everything wholly inside the swept area by the drag, with guide lines showing the displacement. https://www.drawio.com/docs/manual/editor/move-area/

7.8 **Explore.** From a selected shape: a separate animated view of that shape and its neighbors only; click a neighbor to recenter, zoom out to add levels (to six), back with Backspace. https://www.drawio.com/docs/manual/editor/explore/

## 8. Looks

8.1 **Editor themes.** Classic, Atlas, Simple, Minimal, Sketch: the same editor with panels fixed, floating or hidden. https://www.drawio.com/docs/manual/editor/appearance/

8.2 **Dark mode with adaptive colors.** Each color has a light value and a dark value, the dark one computed by inversion unless set by hand (the swatch then shows two triangles). Per page: Automatic, Simple (only black and white adapt) or None. Exported SVG carries both via CSS `light-dark()`. https://www.drawio.com/docs/manual/editor/appearance/adaptive-colours/

8.3 **Sketch (rough) style.** A tick box per shape or, with nothing selected, for the whole diagram; a "Comic" variant; properties for jiggle, hachure gap and angle, fill weight. https://www.drawio.com/docs/manual/styles/rough-style/

8.4 **Global style schemes.** With nothing selected the Style tab shows color schemes that restyle shapes, lines, text, background and grid at once, previewed on hover; plus whole-diagram Rounded, Curved, Sketch, Shadow and Reset. https://www.drawio.com/docs/manual/styles/global-style/ and https://www.drawio.com/docs/manual/editor/panels/diagram-options/

8.5 **Grid and rulers.** Default 10 pt, size and color settable; not exported unless asked; View > Rulers. https://www.drawio.com/docs/manual/editor/panels/editor-grid-change/

8.6 **Guides and snapping.** Blue lines for edge and center alignment while dragging, extra ones for even spacing, an orange one at the page center; shapes snap to the grid; Alt suspends all of it. Distances shown during a drag: UNCONFIRMED. https://www.drawio.com/docs/manual/editor/alignment-tools/ and https://www.drawio.com/docs/manual/editor/panels/guides-hide-display/

8.7 **Toggles for the hover aids.** Connection Arrows, Connection Points and Guides can each be switched off in the Diagram tab. https://www.drawio.com/docs/manual/editor/panels/diagram-options/

## 9. Output

9.1 **Formats.** PNG, JPEG, WebP, animated GIF, SVG, PDF, HTML, URL, XML, JSON. Export settings can be saved as named presets per format. https://www.drawio.com/docs/manual/export/export-diagram/

9.2 **PNG.** Zoom, selection only, transparent, border, width/height/DPI, shadow, grid, forced dark appearance, and "Include a copy of my diagram" (all pages or this page). https://www.drawio.com/docs/manual/export/export-to-png/

9.3 **A picture that is also the document.** A PNG, SVG or PDF with the copy included reopens for editing when dropped on the editor; Save As offers "Editable Bitmap Image (.png)". Image hosts that re-encode strip it. https://www.drawio.com/docs/manual/export/xml-in-png/

9.4 **SVG.** As PNG plus embed images, embed fonts, link behavior, all pages in one file (`file.svg#PageName` shows a page); tooltips and page alt text become SVG titles. https://www.drawio.com/docs/manual/export/export-to-svg/

9.5 **PDF.** All pages, a range, or selection; Page View (one canvas page per PDF page), Crop, or Fit to N sheets across and down; made on draw.io's server online, by the print dialog elsewhere. https://www.drawio.com/docs/manual/export/export-to-pdf/

9.6 **Print.** Paper, orientation, page range, zoom, Fit to sheets across/down (tiled, poster-style), crop, grid, preview. https://www.drawio.com/docs/manual/export/print-diagram/

9.7 **URL.** The whole diagram encoded after `#` in a link that opens the viewer or editor; no file anywhere; fails when too long for the browser. https://www.drawio.com/docs/manual/export/export-to-url/

9.8 **HTML and embedding.** A page or snippet that draws the diagram with draw.io's hosted viewer script (needs the internet), with page stepping, layer and tag toggles, link and tooltip icons. Embed variants: self-contained image, SVG, HTML. https://www.drawio.com/docs/manual/export/export-to-html/ and https://www.drawio.com/docs/manual/export/embed-diagram/

9.9 **JSON.** "Less overhead" than XML for programs and models; can carry the XML for the way back. Its structure: UNCONFIRMED. https://www.drawio.com/docs/manual/export/export-to-json/

9.10 **Presentation mode.** File > Publish: a bare viewer with page selector, zoom, a laser-pointer cursor and Explore; tooltips and data on hover; page animations play. https://www.drawio.com/docs/manual/export/publish-presentation-mode/

## 10. The file format

10.1 **Structure.** `.drawio` is XML: `mxfile` > one `diagram` per page > `mxGraphModel` > `root`, a flat list of `mxCell`s. Cell 0 is the root, cell 1 the default layer; further layers are children of 0. Shapes have `vertex="1"`, connectors `edge="1"` with `source` and `target`; nesting is by `parent`; later cells draw on top. Geometry is an `mxGeometry` child. https://www.drawio.com/docs/reference/file-format/

10.2 **Style string and data.** `style` is `key=value;` pairs, a bare leading name being a named style; unknown keys are ignored. The label is `value`, escaped HTML when `html=1`. A cell with properties, link, tooltip or tags is wrapped in `object`/`UserObject`, the label moving to a `label` attribute. Links may be `data:page/id,...` or `data:action/json,...`. https://www.drawio.com/docs/reference/file-format/

10.3 **Compression.** A page may be stored plain or as URL-encoded, raw-deflated, Base64 text (`compressed="true"`); both open. https://www.drawio.com/docs/reference/file-format/

10.4 **Inside images.** `.drawio.svg` holds the file in a `content` attribute on the root `svg`; `.drawio.png` in a `tEXt` or `zTXt` chunk before the first `IDAT`. https://www.drawio.com/docs/reference/file-format/

10.5 **Schema.** A published XSD checks hierarchy and attribute types, not style strings or references; it rejects compressed pages. https://www.drawio.com/docs/reference/file-format/

10.6 **Repeated images stored once.** An experimental, off-by-default setting keeps each duplicated embedded image or stencil once in a `<defs>` block (`image=def(0)`); older readers show such shapes blank and lose them on save. https://www.drawio.com/docs/reference/style-compression/

10.7 **Edit Diagram.** Extras > Edit Diagram shows the page's XML for editing in place, with Extract Text (all words as plain text) and Anonymize (every label and data value replaced by random characters of the same kind, structure kept, for sending a file to support). https://www.drawio.com/docs/manual/advanced/diagram-source-edit/

10.8 **Version control and diffing.** The format pages say nothing of it: UNCONFIRMED as a designed-for use. The only mention found is a blog post on a third-party VS Code extension in github.dev that shows the old and new diagram side by side. https://www.drawio.com/blog/edit-diagrams-with-github-dev

## 11. Other distinctive ideas

11.1 **Custom links (actions).** A link on a shape may be a sequence of actions run on click, built in a visual editor with per-step timing and preview. Targets: cell IDs, layers, tags, `*`, with exclusions. Changes are transient and reset on reload. https://www.drawio.com/docs/manual/links-tooltips-tags/custom-links/

11.2 **The action set.** Show, Hide, Toggle, Set Opacity; Fade, Wipe and Pop in and out; Set Style, Toggle Style, Highlight, Flow; Select, Scroll To, View (a rectangle), Open (URL or page), Explore; tag Show/Hide/Toggle; Wait. https://www.drawio.com/docs/manual/links-tooltips-tags/animations-custom-actions/

11.3 **Page animations.** The same sequences attached to a page, played (looping by default) when it opens in the viewer or presentation mode. https://www.drawio.com/docs/manual/links-tooltips-tags/page-animations/

11.4 **Plugins.** Small scripts loaded by URL parameter or a dialog, web editor only and unsupported; notable ones: record and replay of all changes, data-driven updates, metadata in SVG export. https://www.drawio.com/docs/reference/plugins/

11.5 **Rows with stable IDs for outside programs.** List rows and CSV-made shapes keep their IDs so an outside program or a re-import can update them in place. https://www.drawio.com/docs/manual/shapes/list-shapes/ and https://www.drawio.com/docs/manual/insert/insert-from-csv/

---

## URLs read

All under `https://www.drawio.com`:

- `/docs/`, `/docs/features/`, `/docs/manual/`, `/docs/manual/advanced/`, `/docs/reference/`
- Connectors: `/docs/manual/connectors/`, `.../connector-fixed-vs-floating/`, `.../connect-shapes/`, `.../waypoints-connectors/`, `.../connectors-auto-route/`, `.../change-connector-arrows/`, `.../connector-labels/`, `.../snap-to-point/`, `.../connector-ties/`, `.../connector-animate/`
- Shapes: `/docs/manual/shapes/`, `.../quick-add-shapes/`, `.../replace-shapes/`, `.../shapes-swap/`, `.../shape-search/`, `.../shape-complex-create-edit/`, `.../shape-connection-points-customise/`, `.../shape-properties/`, `.../shape-metadata/`, `.../shape-data/`, `.../container-shapes/`, `.../tables/`, `.../list-shapes/`, `.../automated-layout-shapes/`, `.../waypoint-shape/`, `.../find-shapes/`, `.../freehand-drawing/`, `.../number-shapes/`, `.../copy-on-connect/`, `.../autosize/`
- Text: `/docs/manual/text/`, `.../labels-add/`, `.../math-typesetting/`, `.../svg-labels/`
- Styles: `/docs/manual/styles/`, `.../shape-styles/`, `.../connector-styles/`, `.../text-styles/`, `.../rough-style/`, `.../global-style/`, `.../default-styles/`, `.../styles-copy-paste/`
- Editor: `/docs/manual/editor/`, `.../appearance/`, `.../appearance/adaptive-colours/`, `.../panels/`, `.../panels/scratchpad/`, `.../panels/search-omnibox/`, `.../panels/diagram-options/`, `.../panels/editor-grid-change/`, `.../panels/guides-hide-display/`, `.../panels/editor-page-view/`, `.../panels/background/`, `.../menus/arrange-insert-menu/`, `.../alignment-tools/`, `.../explore/`, `.../group-shapes-connectors/`, `.../lock-elements/`, `.../move-area/`
- Structure and data: `/docs/manual/layers/`, `/docs/manual/pages/`, `/docs/manual/pages/style-rules/`, `/docs/manual/pages/data-sources/`, `/docs/manual/links-tooltips-tags/`, `.../tags-in-diagrams/`, `.../custom-links/`, `.../page-animations/`, `.../animations-custom-actions/`, `/docs/manual/advanced/placeholders/`, `.../placeholder-scope/`, `.../global-custom-properties/`, `.../custom-shape-libraries/`, `.../diagram-source-edit/`
- Automation: `/docs/manual/layouts/`, `/docs/manual/insert/insert-shapes/`, `.../insert-from-text/`, `.../insert-from-csv/`, `.../insert-sql/`, `.../insert_plantuml/`, `/docs/manual/import/insert-from-csv/`, `/docs/manual/import/import-formats/`, `/docs/manual/mermaid/`, `/docs/manual/generate/`, `/docs/manual/generate/ai-models/`, `/docs/manual/templates/`
- Output: `/docs/manual/export/`, `.../export-diagram/`, `.../export-to-png/`, `.../xml-in-png/`, `.../export-to-svg/`, `.../export-to-pdf/`, `.../export-to-url/`, `.../export-to-html/`, `.../export-to-json/`, `.../embed-diagram/`, `.../print-diagram/`, `.../publish-presentation-mode/`
- Reference: `/docs/reference/file-format/`, `.../style-compression/`, `.../json-layout-specification/`, `.../predefined-placeholders/`, `.../plugins/`, `.../diagram-generation/`, `.../shortcuts/`, `.../shortcuts/modifier-shortcuts-in-diagrams/`, `.../shortcuts/shortcut-styles/`, `.../shortcuts/keyboard-navigation/`
- Blog: `/blog/`, `/blog/connector-updates/`, `/blog/new-connector-styles/`, `/blog/swap-shapes/`, `/blog/layout-shapes/`, `/blog/edit-diagrams-with-github-dev`

One web search restricted to drawio.com was made, for version control and diffing.

## Tried and could not read

- `https://www.drawio.com/doc/` : HTTP 404. The task's `/doc/` paths no longer exist; the pages are under `/docs/`.

## Listed in the docs but not read

These may fill the UNCONFIRMED gaps: `/docs/manual/shapes/shape-perimeter-change/`, `/docs/manual/shapes/shapes-overlap/`, `/docs/manual/layers/` child pages, the per-layout pages under `/docs/manual/layouts/`, `/docs/manual/mermaid/mermaid-supported-diagram-types/`, `/docs/manual/export/embed-svg/`, `/docs/manual/export/embed-html/`, `/docs/manual/export/export-to-animated-gif/`, `/docs/manual/pages/page-setup/`, `/docs/manual/pages/background-pages-diagrams/`, `/docs/reference/animation-actions-json/`, `/docs/reference/diagram-generation/style-reference/`, `/docs/reference/shortcuts/table-shortcuts/`, `/docs/tutorials/` (not opened at all), and the blog posts `/blog/editable-text-diagrams/`, `/blog/mermaid-updates/`, `/blog/export-formats/`, `/blog/auto-layouts/`, `/blog/edit-connection-points/`.
