# 10 — Inspectors and the sidebar

The inspectors and the left sidebar are the two panels through which most of
the document is edited. Both are Xilem components over the session
([08-gui-shell-xilem.md](08-gui-shell-xilem.md)). Control-by-control detail,
with every option the manual lists, is in
[research/manual-2-inspectors-stencils.md](research/manual-2-inspectors-stencils.md).

## What is built

A first inspector and the Arrange menu (1 December 2026), both on what the
engine already had:

- **The inspector** is a panel down the right of the window (`crates/diagrand-app/src/inspector.rs`; View ▸ Inspector shows and hides it). For what is selected it shows, and changes: whether there is a fill and its color; whether there is a stroke, its color and its width; a line's kind and whether each end has an arrowhead; the size of the words, how they are aligned and their color; and whether there is a shadow. It says what a property is for the first thing selected that has it, and marks that choice.
- Everything in it runs one command, `Command::Set(name, Setting)`, where `name` is a name in the engine's property table: the same thing `diagrand set` does. A property goes to as much of the selection as has it, so with shapes and lines selected a fill goes to the shapes. A color given to what has no fill, or no stroke, turns that on in the same step (`Session::apply_all`: several commands, one undo).
- **Fields to type in**: the place and size of what is selected, the width of its stroke, the size of its words, and each color as `#RRGGBB` (or `#RRGGBBAA`). Return sets the property, and so does leaving the field; what cannot be a value of it is said in the status line and changes nothing. A field shows what the property is, or while it is typed in what has been typed (`Win::field`). **While a field has the keys no key runs a command by itself**, as when words are typed on the canvas: the window is told the moment the keys come to a field, before any is pressed, by a widget wrapped round it (`FocusWatch` in `diagrand-masonry-extras`, `focus_watch` in the kit). Without that, deleting a digit would delete the shape.
- **Colors**: those of the brand in use ("Palettes", next), then a row of those the document already uses and the brand lacks, most used first (`colors_of`, kept with the open document; `used_besides`), the field for any other, and **a picker** (Pick…), which opens in the panel under the color it is for: a square of every tint and shade of one hue, a strip of hues, and a strip for how much of the color shows. While the pointer is held in it the color is only tried, and the canvas shows it as a shape shows while it is dragged; let go, the color is given, in one step however far the pointer went. The picker is `ColorPicker` in `diagrand-masonry-extras`, with nothing of Diagrand in it. It was built in place of the Mac's own color panel so that Linux has the same.
- **Palettes, now brands** (the owner's request, 2 December 2026; on 3 December 2026 brands took their place entirely: a brand is a palette's colors with fonts and named styles beside them, kept as TOML in `~/.config/diagrand/brands`, and a GIMP palette is read as a brand of colors alone; `diagrand_engine::brand`, `brands.rs`, `diagrand brands`. What follows was written of palettes and holds of brands, except that the color panel now offers only which is in use and Add to brand): a palette is a named set of colors to keep to, so that a diagram, or all of a company's, look of a piece. Two come with the program, `Soft` and `Bold`: the same white, light grey, dark grey, black and beige, then the same six hues, pastel in the one and strong in the other. Any other is a file, in GIMP's palette form (`.gpl`), which many programs read and write, so a palette a company already has loads as it is. The inspector ends with the palettes by name, the one in use marked, and Load… and Save As…; under an open picker is **Add to palette**, which keeps the color the selection has in the palette in use, or **Remove from palette** if it is there. A palette that came with the program can be changed too; it is then kept, changed, under its own name, and Restore puts it back. The palettes are the program's, not a document's or a window's: every window offers the same one, and they are kept from one run to the next in a folder of the user's (`~/.config/diagrand/palettes`, or on a Mac `~/Library/Application Support/Diagrand/palettes`), one file to a palette, with a note of which is in use. Nothing of a palette is written into a document. The palette itself and its file form are `diagrand_engine::palette`, so that the command line has them too (`diagrand palettes`); which there are and where they are kept is `palettes.rs` in the application.
- **Tabs and folding parts** (2 December 2026; four tabs since 3 December 2026, Object, Properties, Canvas and Document, their buttons at the right of the toolbar, where they do not scroll away, the tab showing pressed again hiding the inspector; Properties has the magnets, Document the brand and OmniGraffle's Document Data): the inspector's tab is named at its top. Each tab is a stack of parts that fold away by their titles, in OmniGraffle's order. Object: Fill (none, solid, linear, radial; a second color and an angle where it shades), Stroke (with width and dash), Shadow (on or off, blur, offset, color), Shape (four outlines and the corner radius), Line, Font (family, size, color), Text Position (across, up and down, wrapping), Geometry (place, size, turn), and the palettes. Canvas: Canvas Size (fixed, flexible or infinite, and its width and height), Grid (spacing, snapping, whether its lines show), and Diagram Layout (which way, the two gaps, and Lay Out Now, which lays out what is selected or everything). The canvas's settings are the engine's `Command::SetCanvas`, so each is a step to undo. Choosing something on the canvas brings the Object tab back.
- **The Arrange menu**: to the front and the back and a step either way, Group and Ungroup, the six alignments, and spacing evenly across and down; with Duplicate and Select All in the Edit menu. Each is the engine's command of the same name on what is selected, less labels.

- **Layers and canvases, in the sidebar** (`sidebar.rs`, on the engine's `layers.rs`). A canvas is added with `+`, like the one showing in size and grid, and is then the one shown; the canvas showing is named by a field and deleted by a button. A layer is added with `+`, in front, and is then the one in hand, which new graphics go on; pressing a layer's name takes it in hand; each layer has buttons to hide or show it and to lock or unlock it, and (until 4 December 2026, when the owner had it taken away: the rows were too crowded) one to move the selection to it; the layer in hand is named by a field, moved up, down or to the top of the list, and deleted. Deleting a layer deletes what is on it and the lines attached to that, as deleting those graphics would. A canvas keeps at least one layer and a document at least one canvas. What is on a layer that is hidden or locked cannot stay selected.
- The engine's commands for all of it: `AddLayer`, `DeleteLayer`, `SetLayer` (name, visible, locked, prints, active), `MoveLayer`, `Relayer`, `AddCanvas`, `DeleteCanvas`, beside `RenameCanvas`, which was there. **The command-line tool has no commands for these yet.**

Not built: everything else in this file. In particular an eyedropper, named colors and the system's palettes, gradients, dashes, the corner radius, the geometry of the selection, the canvas and document inspectors, the style tray, and the lists of layers and objects as more than a list.

## How an inspector works

Every inspector follows one pattern.

1. **Read** a view model from the selection: for each property, either a single value or "mixed" when the selected objects differ.
2. **Show** it. A mixed value shows as an empty field or a dash.
3. **Emit** a command when the user changes a control: `SetStyle { ids, property, value }` for the whole selection.

Rules that apply to all of them:

- With nothing selected and a drawing tool active, a change sets that tool's default style, application-wide, as in OmniGraffle.
- A continuous control (a slider, a dial, a color being dragged) previews live and commits one undoable command on release.
- Measurement fields accept arithmetic and units, such as `(2in+2cm)*25`, and convert to the canvas's ruler units.
- Geometry, alignment, grid and margins use the canvas's units and scale. Stroke, shadow, corner radius and font size are always in points.
- An inspector that does not apply to the selection is hidden or disabled, by preference.

The view models are plain functions of the selection and live in
`diagrand-engine`, so they are tested without a GUI. The CLI's `show` and
`properties` commands use the same property table.

## The property table

One table drives the inspectors, the CLI and the style comparisons.

| Column | Example |
|---|---|
| Path | `stroke.width` |
| Type and unit | length, points |
| Range and default | 0 and up; 1 |
| Applies to | shapes, lines |
| Style facet | stroke |
| Inspector and label | Stroke, "Thickness" |

Adding a property to the model means adding a row; the inspector field, the
`diagrand set` key, the `properties` listing and validation follow from it.

## Object inspectors

| Inspector | Controls | Tier |
|---|---|---|
| **Fill** | Type (none, solid, linear, radial, double linear, double radial, stipple, marker, squiggle, plastic); colors and swap; gradient midpoint, angle, centre; swatches. Later: blend mode, backdrop effect. | 2; exotic types 4 |
| **Stroke** | Type (none, single, double, freehand, plastic, inner, outer); color; thickness; dash pattern; join; cap (*cap and join built, and double, on shapes and lines, 4 December 2026*) | 2; exotic types 4 |
| **Shadow** | Mode (none, behind object, behind layer (*built, 4 December 2026*), inner); blur; color; offset | 2 |
| **Shape** | Shape picker popover; corner radius. Later: combine, intersect, subtract, uncombine. | 2; combining 4 |
| **Line** | Routing type; tail and head arrowheads with sizes; reverse (*sizes and reverse built, 4 December 2026*); curve radius; line hops | 2; hops 3 |
| **Image** | Set, remove (*built*), link or embed; opacity; natural, stretch or tile; scale (*built, 4 December 2026*); offset (*built, 4 December 2026*); image details. Later: mask. | 2; mask 4 |
| **Font** | Family, typeface, size, color, kerning, leading (*kerning and leading built, 4 December 2026*) | 2 |
| **Text Position** | Vertical and horizontal alignment; fit mode (*built, 4 December 2026*); wrap to shape; padding (*built, 4 December 2026*); *all as pictures to press, as OmniGraffle has them, 5 December 2026*. Later: custom text area, text rotation. | 2; extras 4 |
| **Geometry** | Position, size, rotation (*a field and a slider: the owner does not want OmniGraffle's knob, 5 December 2026*), flip (*built, 4 December 2026; two buttons since 5 December*); scaling behaviour (*not built*); for labels, position along the line, offset and orientation | 2 |
| **Alignment** | Align six ways to the first-selected object, the selection or the canvas; spread; set spacing; align to grid (*built, 4 December 2026, but for the selection as a whole; laid out as OmniGraffle's, with a set spacing each way and Align to Grid, 5 December 2026; not built: the middle put on the grid, and spreading over the canvas*) | 2 |

## Properties inspectors

| Inspector | Controls | Tier |
|---|---|---|
| **Connections** | For lines: may lines attach to it, may it attach to objects, may shapes become labels (*built, 4 December 2026*), route from centres (*what it writes is not known*). For shapes: allow connections (*built*), magnet presets (*built*), group behaviour, layout rank. | 3 |
| **Object Data** | Name (*built, with Locked, 4 December 2026*), rich-text note (*built as plain words, in a box of several lines, 4 December 2026*), key-value table | 3 |
| **Action** | Open a URL or file, jump to a canvas or object, show or hide layers | 4 |

## Canvas inspectors

| Inspector | Controls | Tier |
|---|---|---|
| **Canvas Size** | Fixed, flexible (four sides) or infinite; width and height; page options | 2 |
| **Canvas Fill** | The fill controls, applied to the background (*a solid color built, from the panel a shape's is chosen in, with the brand's by a button, 4 December 2026*) | 2 |
| **Background Image** | Image, sizing, offset, scale, opacity (*the image and its fit built, 4 December 2026, in the Background part; how OmniGraffle keeps one is a question for the Mac*) | 3 |
| **Units** | Ruler units; scale, such as `1 cm = 1 m` (*both built, 4 December 2026*); origin | 3 |
| **Grid** | Spacing, major steps, colors, snap, show, in front, print | 2 |
| **Diagram Layout and Style** | Layout type and its parameters; auto layout; diagram style, enforce, restyle | 3 |
| **Canvas Data** | Name, note (*the note built, 4 December 2026, kept in the canvas's `UserInfo` until OmniGraffle's own key is known*), key-value table | 4 |

## Document inspectors

| Inspector | Controls | Tier |
|---|---|---|
| **Margins** | Printer margins or custom (*waits with printing, 4 December 2026*) | 3 |
| **Document Data** | Subject, copyright, version, description, comments; lists of authors, organisations, languages, keywords, projects | 3 |
| **File format** | Zipped, package or flat; embed linked images | 3 |

## The style tray

*Set aside, 4 December 2026, the owner's decision: a brand's named styles may make it unnecessary.*

A row of swatches under the inspectors summarises the selection's style: one
for everything, and one each for fill, stroke, image, shadow, shape, font and
text position. Dragging a swatch onto an object applies that facet.

This is why style is modelled as seven facets
([04-document-model.md](04-document-model.md)). The same facets serve the style
brush's "which styles to carry" menu, the Selection tab's grouping, and
`diagrand styles`.

## The left sidebar

### Layers tab (tier 1 to view, 2 to edit)

A tree: canvases, their layers, and each layer's objects, with groups
expandable.

| Element | Behaviour |
|---|---|
| Canvas row | Thumbnail and name. Click to show the canvas. Drag to reorder (*built, 4 December 2026*). |
| Layer row | Thumbnail, name, and toggles for visible, prints and locked. A marker shows the active layer, which receives new and pasted objects. Drag to reorder or to another canvas. |
| Object row | Name (the shape type by default). Click to select (*built, 4 December 2026, with the layer folding over its objects; Shift adds*). Drag to restack, to another layer (*built, 4 December 2026, with dragging onto another canvas*), or into a group. |
| Editing | Double-click to rename (*built for canvases, layers and objects, 4 December 2026*). Delete key removes. Context menu for new, duplicate, delete and merge. |
| Search | Filters by name, note, data or text (*built for the canvas showing, by name, kind, words and note, 4 December 2026*). |

Thumbnails are rendered off the main thread and cached per layer snapshot.

### Guides tab (tier 2)

Ruler guides per canvas: add, select, delete, recolor. (*Add, move by typing and delete are built, 4 December 2026, as a Guides part of the inspector's Canvas tab.*)

### Outline tab (tier 3)

The diagram as an indented outline, derived from connections
([07-lines-and-connections.md](07-lines-and-connections.md)). Editing the
outline edits the diagram:

| Key | Effect |
|---|---|
| Return | New sibling: a new shape connected to the same parent |
| Tab | Indent: reconnect under the item above |
| Shift-Tab | Outdent |
| Typing | Edits the shape's text |
| Drag | Reconnects, taking children along |

Each of these is a command in the engine (`AddChild`, `AddSibling`,
`Reparent`), shared with the Diagram tool, the Edit ▸ Outlining menu and the
CLI. With auto layout on, the canvas re-flows after each one.

### Selection tab (tier 3)

Lists the distinct styles in use on the canvas, each with a preview and a
count. Clicking one selects every object with that style. Toggle buttons choose
which facets count as "the same style". It is a grouping of objects by facet
values, shared with `diagrand styles`.

## Arrange commands

These menu commands belong with the Alignment and Geometry inspectors and share
their engine functions:

| Group | Commands |
|---|---|
| Order | Bring to front, send to back, forward, backward |
| Group | Group, ungroup; later table and subgraph operations |
| Align and distribute | As the Alignment inspector |
| Size | Same width, same height, same size, natural size (*built, 4 December 2026*), size to fit image |
| Lock | Lock, unlock (*built, 4 December 2026*) |
| Grid | Align to grid (*built, 4 December 2026*; `align --grid`) |
| Flip and rotate | As the Geometry inspector (*built: rotate left and right 90°, flip either way*) |

Alignment anchors on the first object selected, which is why the selection is
an ordered list ([02-architecture.md](02-architecture.md)).

## Build order

1. Geometry, Fill, Stroke: enough to prove the pattern and the property table.
2. Font, Text Position, Line, Shadow, Shape, Alignment.
3. Layers tab with thumbnails.
4. Canvas Size, Canvas Fill, Grid.
5. Image, Connections, Units, Object Data, Outline tab, Selection tab, style tray.
6. The remainder.
