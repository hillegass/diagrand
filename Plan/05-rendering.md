# 05 — Rendering

Rendering turns a canvas into a picture: on screen, in a PNG, an SVG or a PDF.
All four come from one traversal that produces one display list
([02-architecture.md](02-architecture.md)).

## What is built

`crates/diagrand-render` builds the display list and writes SVG, PNG and PDF;
`diagrand render` is its front end. Images in shapes are drawn: PNG, JPEG and
TIFF decoded, and the first page of a PDF painted through `hayro` at 144
pixels to the inch. An image's opacity is honoured. An image is stretched to the shape,
or drawn once at its own size times a scale, in the middle of the shape or
moved from it by an offset, or tiled at that size with one copy where the
single image would be. The spellings and the placement are OmniGraffle's,
measured from its copies of two probes
([research/reverse-oracle.md](research/reverse-oracle.md)).
The screen adapter is in `diagrand-app`. The caches and the fills of tier 4
are not built. Two
things differ from the design below:

- A shadow is its own kind of group, `PushShadow`: what is inside is painted as its shadow and not as itself, so each graphic that casts one is listed twice. The back ends map it to a drop-shadow filter that keeps only the shadow.
- The list records its own shortfalls. Whatever is left out or approximated (an unknown outline drawn as a rectangle, an image, a marker fill drawn flat) is listed by object, and `render` prints the list. A picture that is silently wrong is worse than one that says where it falls short.

## Pipeline

```
Canvas snapshot
   │  resolve    geometry: outlines, routed lines, text layout, colours
   ▼
Display list     ours: paths, brushes, glyph runs, images, clips, groups
   │
   ├─▶ vello_cpu  ─▶ PNG and other bitmaps (no GPU)
   ├─▶ SVG writer ─▶ SVG
   ├─▶ krilla     ─▶ PDF
   └─▶ Masonry painter ─▶ the screen
```

The display list is deliberately small:

| Item | Contents |
|---|---|
| `Fill` | Kurbo path, fill rule, brush (solid, gradient or image), transform |
| `Stroke` | Kurbo path, stroke style (width, dash, cap, join), brush, transform |
| `Glyphs` | Font, size, positioned glyphs, brush, transform |
| `Image` | Image id, destination rectangle, opacity, sampling |
| `PushClip` / `Pop` | Clip path |
| `PushGroup` / `Pop` | Opacity, blend mode, optional filter (blur, drop shadow) |

Anything exotic is lowered to these before it reaches a back end. A marker fill
becomes many stroked paths; a freehand stroke becomes a perturbed path. Back
ends therefore stay simple and agree with each other.

## Drawing order

1. Canvas background fill and image.
2. Layers, back to front, skipping hidden layers (and non-printing ones when printing or exporting without the option).
3. Within a layer, graphics back to front; groups recurse.
4. For each graphic: shadow, fill, image, stroke, text.

Two details come from OmniGraffle's shadow modes: a shadow "behind the layer"
is drawn before any object of that layer, so all such shadows are collected in
a first pass over the layer; a shadow "behind the object" is drawn in sequence.

## Shapes

Every shape resolves to a unit outline that is scaled to its bounds, then
flipped, then rotated about its centre.

| Kind | Source of the outline |
|---|---|
| The 47 built-in shapes | A table of outlines in unit coordinates, with each shape's default text area |
| Adjustable shapes | Generated from parameters: arrow width and shaft ratio, star points and inner radius, arc and wedge angles |
| Bezier shapes | The stored points and control points |
| Custom shapes | The canvas's custom-shape table |
| Rounded corners | Applied to the scaled outline, since the radius is in points |

Some built-in shapes fill one outline and stroke another (the cylinder and
cube, for example), and some are open paths. The table records both.

**The outlines are drawn for this project.** OmniGraffle ships its outlines as
a data file inside the application, and that file is not reused
([18-risks-and-open-questions.md](18-risks-and-open-questions.md)).

- Each shape keeps OmniGraffle's name, because documents refer to shapes by name.
- Geometric shapes (rectangle, circle, diamond, the polygons, the triangles) are defined by their geometry and come out the same whoever draws them.
- Drawn shapes (cloud, heart, speech bubble, puzzle piece and the like) are drawn afresh: recognisably the same thing, with the same proportions and a similar text area, and not traced.

A document made in OmniGraffle therefore shows the right kind of shape in the
right place in Diagrand, with small differences in the curves of the drawn
shapes.

## Fills

| Fill | Method | Tier |
|---|---|---|
| Solid | Brush | 1 |
| Linear, radial, with two or three colours and a movable midpoint | Gradient brush; angle and centre mapped into the shape's frame | 1 |
| Image: stretch, tile, natural size with offset and scale | Image brush clipped to the outline | 1 |
| Stipple, marker, squiggle | Generated geometry clipped to the outline, seeded so that output is stable | 4 |
| Plastic | Gradients and highlights approximating the effect | 4 |
| Blend modes | Group with a blend mode | 4 |
| Blur, pixelate, magnify of what lies behind | Filter group over the backdrop. The hardest item here; it needs backdrop access that not every back end has | 4 |

## Strokes

| Stroke | Method | Tier |
|---|---|---|
| Single: width, colour, 25 dash patterns, three caps, three joins | Kurbo stroke | 1 |
| Inner, outer | Stroke at double width, clipped to the inside or the outside of the outline | 2 |
| Double | Two strokes, or one stroke with the gap drawn over it in the gap colour | 2 |
| Freehand | Outline perturbed by seeded noise before stroking | 4 |
| Plastic | Layered strokes with a highlight | 4 |

The 25 dash patterns are named by their lengths in OmniGraffle's own API
(`Dash4on4off`, `Dash8on4off1on4off`, …), which gives the dash arrays directly.
Whether the lengths scale with stroke width is checked against the oracle.

## Shadows

A shadow is the object's silhouette (fill, stroke and text), offset, blurred
and tinted.

- For rectangles and rounded rectangles the renderers offer a cheap, exact blurred shadow.
- For other outlines it is a filter group with a drop-shadow effect.
- SVG and PDF have their own means (a filter in SVG; a pre-rendered bitmap in PDF, which has no blur).

What is built (1 December 2026) is the bitmap, for the screen as for PDF,
made in `lower.rs` by an algorithm of our own:

1. The silhouette is painted with nothing done to it, at a resolution chosen by the blur: two pixels to its standard deviation, never fewer than half a pixel to the point, and for a shadow with no blur as many as were asked for (three to the point on the screen). A shadow is soft, and needs no more pixels than show its softness.
2. Only how much of each pixel is covered is kept: one number where the renderer keeps four.
3. That is blurred by three passes of a box, across and then down, each a running sum that costs the same however wide the box. Three boxes of the right widths come within a level or two in 255 of the bell curve a shadow should have.
4. The shadow's colour is put in, and the bitmap is placed where the silhouette was, moved by the shadow's offset.

Before this the silhouette went through the CPU renderer's drop-shadow filter at three pixels to the point, which was right and slow: nearly all of the time to draw a canvas with shadows was that filter. Measured in the build the owner runs, on the worst canvases of the documents installed with OmniGraffle, the shadows of one canvas took 472, 258 and 130 milliseconds; they now take 14, 4 and 5. About a third of that gain is from compiling the drawing crate optimised in debug builds, and the rest is the algorithm. `diagrand render` to PNG still uses the filter, and a test holds the two kinds of shadow together.

Still to do, if it is ever needed: the exact shadow of a rectangle or a rounded rectangle, which needs no bitmap; keeping a shadow's bitmap from one drawing to the next, since a shape that has only moved casts the same one; and drawing a shadow with no blur as the silhouette itself, in the shadow's colour, which needs a group that is painted as one before it is made translucent.

## Lines

Lines are routed, trimmed at the shapes they connect to, given arrowheads and
hops, and then stroked like any path. All of that is geometry, described in
[07-lines-and-connections.md](07-lines-and-connections.md). The renderer
receives the finished path and the arrowhead outlines.

## Text

`diagrand-text` lays out a shape's text into positioned glyph runs
([06-text.md](06-text.md)). The renderer places them in the shape's text area,
applies vertical alignment, the shape's rotation and any separate text
rotation, and clips when the fit mode says so.

In SVG and PDF, text is written as real text with embedded or referenced fonts
where possible, so that it stays selectable and searchable, with an option to
convert it to outlines for exact appearance.

## Colour

Built: an image inside a document is converted to sRGB from the colour
profile embedded in its file (`moxcms`), when it is decoded. Without that, a
photograph from a phone, which is in a wide or HDR colour space, looks grey
and washed out.

The colours of fills, gradients, strokes, shadows and the canvas are
converted to sRGB as the display list is built (`color.rs`), from the space
each names: a profile in the document's `ColorProfiles` through `moxcms`; the
named spaces (`srgb`, `drgb`, `gg22`, `grgb`, `argb`) by rule; CMYK without a
profile by the plain rule. Text colours come from the RTF and were converted
already. **Unconfirmed:** a colour that names no space is taken as Generic
RGB or generic grey (gamma 1.8), which is what such colours meant in old
documents. OmniGraffle keeps such a colour as it is when it saves, which fits,
but no picture of one has been compared. None of the documents installed
with OmniGraffle has such a fill or stroke.


Colours are converted to sRGB for display, using the document's ICC profiles
where a colour refers to one (`moxcms`). Vello renders in sRGB, and no
colour-managed output path exists in the stack, so:

- wide-gamut colours are clipped on screen and in PNG;
- PDF export could keep the original colour values and attach the profile; it does not yet, and writes the converted ones;
- the model keeps the original values either way, so nothing is lost on save.

## Back ends

| Back end | Notes and limits |
|---|---|
| `vello_cpu` | The reference renderer. Bitmaps are limited to 65,535 pixels a side, so very large exports are rendered in tiles. Filters must run single-threaded. |
| SVG | Written by us. Kurbo already prints path data. Gradients, clips, groups and filters map directly. |
| PDF (`krilla`) | Has its own path and paint types; conversion from the display list is mechanical. Supports gradients, clips, masks, blend modes and text with font subsetting. |
| Screen | An adapter replays the display list into Masonry's painter, through the GPU sparse-strips renderer ([08-gui-shell-xilem.md](08-gui-shell-xilem.md)). Some group and filter features are not yet supported there; affected effects fall back to a bitmap rendered by `vello_cpu`. |

Because the renderers are young, every display-list feature has a small test
that renders it through each back end and compares the results. A feature a
back end cannot draw is caught there, not by a user.

## Performance

- The display list is cached per graphic and per layer, keyed by snapshot identity. Editing one object rebuilds one entry.
- The screen adapter draws only what intersects the visible region, using the spatial index.
- At small zoom levels, tiny objects are drawn as simplified marks and text as bars.
- Layout of text, the most expensive step, is cached by text content, fonts and available width.
- Sidebar thumbnails are rendered on a worker with `vello_cpu` and cached.

## Fidelity targets

Agreement with OmniGraffle is measured by the oracle
([16-testing-and-oracle.md](16-testing-and-oracle.md)): outline geometry and
line routes numerically, everything else by perceptual image comparison. Each
roadmap milestone names the share of the corpus that must match.
