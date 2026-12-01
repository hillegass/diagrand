# 04 — The document model

`diagrand-model` is the typed, in-memory form of a document. It is what
commands change, what the renderer draws, and what the CLI describes. It mirrors
OmniGraffle's concepts, not the plist's layout: the plist's quirks are absorbed
at the boundary ([03-file-format.md](03-file-format.md)).

## What is built

The first version of the model exists in `crates/diagrand-model`. It reads the
parts of a document needed to describe it and to follow its connections:
canvases, layers, the four kinds of graphic, fill, stroke and shadow, text (as
RTF, not yet as attributed text), connections, labels, magnets and the grid.
Whatever it does not read is carried through
([03-file-format.md](03-file-format.md)).

The sketches below are the target. The code differs from them in these ways,
on purpose:

| Sketch | Code | Why |
|---|---|---|
| `extras: Extras` | `source: Source`, the whole dictionary as read | Lets an unchanged value be written back exactly as it was. |
| Layers back to front | Layers front to back, as the file and OmniGraffle's sidebar list them | The file's `ActiveLayerIndex` and each graphic's `Layer` stay plain indexes. Graphics within a layer are back to front, as sketched. |
| A line's routing and arrowheads on `Line` | On `Stroke` | That is where the file keeps them. Accessors on `Line` can hide this later. |
| Every style value concrete | Concrete, except colours and the default font, which are `Option` with an accessor that supplies the default | A colour is recognised as the default only in one spelling, so "not stated" and "stated as the default" are worth telling apart. The defaults were confirmed with OmniGraffle ([research/reverse-oracle.md](research/reverse-oracle.md)). |
| Kurbo's `Rect` | Our own `Rect`: an origin and a size | Kurbo keeps two corners, so a width cannot survive a move without its last digit changing. |
| `Document` holds images, colour profiles, print settings | Not yet modelled | Not needed for tier 0. |

Schema versions before 13, which keep their one canvas in the root, are
declined with a clear message; the upgrade step belongs to tier 1.

## Structure

```rust
pub struct Document {
    pub canvases: Vec<Arc<Canvas>>,
    pub shared_layers: Vec<Arc<Layer>>,     // layers that appear on several canvases
    pub images: ImageStore,                 // ImageID → bytes, shared
    pub color_profiles: ColorProfiles,
    pub metadata: DocumentMetadata,         // subject, authors, keywords, dates, …
    pub print: PrintSettings,
    pub view: SavedViewState,               // what OmniGraffle keeps in WindowInfo
    extras: Extras,
}

pub struct Canvas {
    pub id: CanvasId,                       // UniqueID
    pub name: String,
    pub size: CanvasSize,                   // Fixed | Flexible { sides } | Infinite
    pub origin: Point,
    pub units: Units,                       // ruler unit and scale
    pub grid: Grid,
    pub guides: Guides,
    pub background: Background,             // fill and optional image
    pub layers: Vec<LayerRef>,              // back to front
    pub layout: LayoutSettings,             // automatic layout and diagram style
    pub custom_shapes: Vec<Arc<CustomShape>>,
    pub metadata: Metadata,
    extras: Extras,
}

pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub prints: bool,
    pub locked: bool,
    pub kind: LayerKind,                    // Standard | Artboard
    pub graphics: Vec<Arc<Graphic>>,        // back to front
}

pub struct Graphic {
    pub id: GraphicId,                      // unique within its canvas
    pub name: Option<String>,
    pub kind: GraphicKind,
    pub rotation: f64,
    pub flip: Flip,
    pub locked: bool,
    pub connections: ConnectionRules,       // may lines attach, magnets, group behaviour
    pub metadata: Metadata,                 // note, key-value data, action
    extras: Extras,
}

pub enum GraphicKind {
    Shape(Shape),
    Line(Line),
    Group(Group),       // includes subgraphs
    Table(Table),
}
```

Layers hold their graphics. The plist's single front-to-back list with layer
indexes is converted on read and rebuilt on write. Storing graphics back to
front matches painting order and makes "bring to front" an append.

## Shapes

```rust
pub struct Shape {
    pub bounds: Rect,                       // unrotated frame, in points
    pub geometry: ShapeGeometry,
    pub style: ShapeStyle,                  // fill, stroke, shadow
    pub image: Option<ImageFill>,
    pub text: TextBlock,                    // content and placement
    pub label_of: Option<LabelAttachment>,  // set when this shape labels a line
}

pub enum ShapeGeometry {
    BuiltIn(BuiltInShape),                  // Rectangle, Circle, Diamond, … (47)
    Adjustable(AdjustableShape),            // arrow, double arrow, star, arc, wedge
    Bezier(BezierPath),                     // drawn with the pen tool
    Custom(Arc<CustomShape>),               // imported or made by combining shapes
}
```

A text box is a shape with no fill and no stroke. An image is a shape with an
image fill. A line label is a shape with `label_of` set. A table cell is a
shape inside a table. This follows the file format and keeps every style and
text feature available to all of them.

## Lines

```rust
pub struct Line {
    pub points: Vec<Point>,                 // tail first, head last
    pub controls: Option<Vec<Vec2>>,        // Bezier handles, as offsets
    pub routing: Routing,                   // Straight | Curved | Orthogonal { bar } | Bezier
    pub tail: Option<Connection>,           // source; the parent in the outline
    pub head: Option<Connection>,           // destination; the child
    pub stroke: Stroke,
    pub tail_arrow: Arrow,
    pub head_arrow: Arrow,
    pub hops: HopStyle,
    pub shadow: Shadow,
    pub label_font: FontDefaults,
}

pub struct Connection {
    pub target: GraphicId,
    pub at: Attach,                         // Center | Magnet(index) | AlongLine(fraction)
}
```

The routed path of a line is not stored in the model. It is computed from the
points, the routing kind and the current position of the connected shapes
([07-lines-and-connections.md](07-lines-and-connections.md)).

## Style

Style is split into the facets OmniGraffle lets the user copy independently:
fill, stroke, shadow, shape, image, font and text position. The style tray, the
style brush, selection-by-style and `diagrand styles` all compare and apply
whole facets, so each facet is one value type with equality and hashing.

```rust
pub struct Fill   { pub draws: bool, pub kind: FillKind, pub blend: BlendMode, pub effect: BackdropEffect }
pub enum FillKind { Solid(Color), Linear(Gradient), Radial(Gradient), Stipple(..), Marker(..), Squiggle(..), Plastic(..) }

pub struct Stroke { pub draws: bool, pub kind: StrokeKind, pub color: Color, pub width: f64,
                    pub dash: DashPattern, pub cap: Cap, pub join: Join, pub corner_radius: f64 }
pub enum StrokeKind { Single, Double { gap_ratio: f64, gap_color: Option<Color> }, Inner, Outer, Freehand, Plastic(..) }

pub struct Shadow { pub draws: bool, pub color: Color, pub offset: Vec2, pub blur: f64, pub placement: ShadowPlacement }
```

Values in the model are always concrete. Sparseness (omitting defaults) exists
only in the file, and is handled by the reader and writer.

## Colour

A `Color` keeps what the file said: the components, the colour model (RGB,
grey, CMYK) and the colour space (sRGB, generic grey, an ICC profile, or
unspecified). Converting to display colour happens at render time. Editing a
colour in Diagrand produces an sRGB colour. This avoids silently changing
Display P3 or CMYK colours in documents that merely pass through.

## Identity and references

| Reference | Form | Notes |
|---|---|---|
| Canvas | `CanvasId` | Stable; unique in the document. |
| Graphic | `(CanvasId, GraphicId)` | IDs are unique per canvas, across all nesting levels. |
| Image | `ImageId` | Document-wide. |
| Layer | Index within the canvas, or a shared-layer id | The file has no layer ids. |

- New graphics get the next unused ID on their canvas.
- A canvas keeps an index from ID to location, rebuilt incrementally, so lookups and connection updates are fast.
- Deleting a shape disconnects lines attached to it; it does not delete them. Deleting a line detaches its labels according to OmniGraffle's behaviour, which the oracle must confirm.

## Derived data

These are computed on demand and cached per snapshot. They are never stored in
the model and never trusted from the file.

| Derived | From |
|---|---|
| Group and table bounds | Children |
| Routed line paths and trimmed ends | Points, routing, connected shapes, arrowheads |
| Label positions | The labelled line's path, plus position, offset and orientation |
| The outline tree | Connections: tail is parent, head is child |
| Text layout | Text, fonts, the shape's text area and fit mode |
| Flexible canvas size | Content bounds and the enabled sides |
| Display colour | The colour and its profile |
| Data-variable values | Document, canvas, layer and object context |

Caches are keyed by the identity of the `Arc` they derive from, so they are
valid exactly as long as that part of the document is unchanged.

## Invariants

The engine guarantees these after every command, and a debug check asserts
them:

- every canvas has at least one layer, and every document at least one canvas;
- IDs are unique within a canvas;
- every connection, label attachment and image reference resolves;
- no group is empty, and no graphic appears twice;
- a shape whose size depends on its text has the size its text requires.

Documents that violate them on load (a dangling connection, say) are repaired
and the repair is reported, by the GUI and by `diagrand check`.

## What is not in the document

Following OmniGraffle, these are application state: tool default styles,
preferences, keyboard shortcut sets, the stencil library, favourite styles and
colour swatches. The current tool, zoom, scroll position and selection belong
to a window's session ([02-architecture.md](02-architecture.md)).
