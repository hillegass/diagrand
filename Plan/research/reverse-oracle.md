# Reverse oracle: what OmniGraffle made of documents Diagrand wrote

Two documents have been through OmniGraffle so far. The first run asked
whether it would open what Diagrand writes; the second asked what its defaults
are.

## First run: a flowchart

On 2026-11-30 `corpus/features/flow.graffle` was opened in OmniGraffle 7.26.1
(build 205.58.4) and saved, unedited, as `corpus/features/flow2.graffle`. The
first file is written by `corpus/make_fixtures.py` with only the keys a
diagram needs: two canvases, three layers, shapes with text, a group, a table,
four lines (straight, orthogonal, curved), two line labels.

Everything below was read off the difference between the two files. Where a
finding was also checked against the documents shipped with OmniGraffle, that
is said. The comparison is kept as a test:
`crates/diagrand-engine/tests/reverse_oracle.rs`.

### It opened, and kept everything

- The document opened without complaint and came back with the same canvases, layers, graphics, IDs, names, stacking order, layer assignments, geometry, styles, text, magnets and connections.
- IDs were not renumbered.
- Read through Diagrand, the two files give the same graph and the same listing, apart from the differences described below.

### Very little is required

None of these were in the document, and OmniGraffle supplied all of them on
saving: `ApplicationVersion`, `PrintInfo`, `WindowInfo`, `MasterSheets`, every
view toggle (`PageBreaks`, `MagnetsVisible`, …), every export-panel key, and on
each canvas `LayoutInfo`, `HPages`, `VPages`, `AutoAdjust`,
`AutosizingMargin`, `BaseZoom`, `CanvasDimensionsOrigin`, `Orientation`,
`KeepToScale`, `PrintOnePage`, `VisibleVoidKey`, and the alignment-inspector
state.

What the document did have, and so what is known to be enough: at the root
`GraphDocumentVersion`, `Sheets` and a few optional keys; on a canvas
`SheetTitle`, `UniqueID`, `CanvasSize`, `Layers`, `GraphicsList` and
`BackgroundGraphic`; on a graphic `Class`, `ID`, and `Bounds` or `Points`.
Whether fewer still would do was not tested.

### A line's stored points are where it is aimed

We wrote each attached end where the line visibly stops, at the outline of the
shape. OmniGraffle replaced them:

| End | What OmniGraffle stores in `Points` |
|---|---|
| Attached to a shape, no magnet, whatever the kind of line | The **centre** of the shape |
| Attached to a magnet | The position of the magnet |
| Not attached | The point as given |

(An earlier version of this table said that an orthogonal line stores a point
on the outline. That was never checked, and is wrong: the sixth run, below,
shows the centre, and all 140 orthogonal ends without a magnet in the
documents OmniGraffle has saved for us are at the centre of their shapes.)

The documents shipped with OmniGraffle agree: of 779 straight or curved ends
attached without a magnet, 752 are exactly at the centre of their target, and
all 38 magnet ends are exactly at their magnet.

Consequences:

- OmniGraffle recomputes these points when it opens a document. A file with stale end points is repaired, not rejected.
- When a shape moves, the stored end of a straight or curved line attached to it moves with the shape's centre or magnet. No routing is needed to keep the file right, so commands that move shapes need not wait for the router.

### `LogicalPath` is recomputed, and is not what is drawn

- We wrote no `LogicalPath`. OmniGraffle wrote one for all four lines. It is not required on reading.
- For a straight line between two shapes the path runs centre to centre, straight through both shapes. It is the *logical* path, before the line is cut back to the outlines and arrowheads. The research notes had taken it for the path as drawn.
- For the orthogonal line it starts on the outline of the tail shape and has five points for a route that is visibly one straight segment: both ends, a point 11.9 from each end, and the bar in the middle.
- For the curved line through three free points, the two segments are cubic curves whose controls give a tangent at the middle point parallel to the line from the first point to the last. Reference values: points (40,140), (120,180), (240,140); controls (40,140) and (63.339,180), then (176.661,180) and (240,140).

### Labels are placed by OmniGraffle

Label bounds were recomputed from the line, so the values we wrote were only
ever a hint.

| Label | Stated | Centre after saving |
|---|---|---|
| On a vertical line, visible from y=260 to y=330 | `Position` 0.5 | (140, 294.5) |
| On a horizontal line, visible from x=200 to x=300, running left to right | `Position` 0.4, `Offset` -8 | (240, 228) |

- The position appears to be measured along the visible part of the line, not along `LogicalPath`: the first row fits the visible part (midpoint 295) and not the logical path (midpoint 290). One case is thin evidence.
- A negative `Offset` moved the label down for a line running to the right: positive is to the left of the direction of travel.
- `Position` came back as 0.4000000059604645. OmniGraffle keeps it in single precision.
- The 0.5 point of difference in the first row (294.5, not 295) is unexplained. The shape at the head has a stroke two points wide.

### Defaults confirmed, because OmniGraffle dropped them

OmniGraffle does not write a value equal to the default. These were stated in
the document and gone from the copy:

| Stated | So the default is |
|---|---|
| Fill `Color` white, on a shape and on the canvas background | White fill |
| `Shape` = `Rectangle` | A shape that names no outline is a rectangle |
| `HeadArrow` and `TailArrow` = `"0"` | No arrowhead |
| `FontInfo.Font` = `HelveticaNeue` | Helvetica Neue is the default font, not Helvetica |

`FontInfo.Size` 12 was kept, and a `FontInfo.Color` of black (`w` 0 in `gg22`)
was added to every shape with text.

This suggests a way to learn the remaining defaults without scripting the
application: state candidate values explicitly and see which are dropped.
`corpus/probes/defaults.graffle` does that for shadows, text padding, stroke
and fonts.

### Other changes

| Change | Reading |
|---|---|
| `Shape` `Star` became `AdjustableStar`, with an empty `ShapeData` | `Star` is an old name. New documents should say `AdjustableStar`. |
| The table, which had no `Style`, gained one in which nothing draws | As groups have. |
| A gradient color written as plain strings gained an `archive` | OmniGraffle archives colors of that kind itself. |
| Each text was rewritten with `cocoartf2908` in place of `cocoartf2578` | The RTF is regenerated from the text, not kept. Its content was otherwise the same. |
| A root key `!Preview` appeared: `{type: "public.jpeg", data: …}` | **A flat document keeps its preview inside the plist.** This key was not in any sample studied before. |
| `OrthogonalBarPoint` `{0, 0}` became `{250, 220}` | Computed. |
| `CreationDate`, `ModificationDate`, `Creator`, `Modifier` | Unchanged, though the file was saved. |

## Second run: the defaults

The same day, `corpus/probes/defaults.graffle` was opened and saved as
`defaults2.graffle`. It holds about a hundred small shapes, each named for
the one candidate value it states: a shadow blur of 0, 1, 2, 3 and so on. A
value OmniGraffle dropped on saving is its default.

| Property | Key | Default | Candidates that were kept |
|---|---|---|---|
| Shadow blur | `shadow.Fuzziness` | **3** | 0, 1, 2, 4, 5, 6, 8, 10, 12, 15 |
| Shadow offset | `shadow.ShadowVector` | **{0, 2}** | sixteen others, from {0, 0} to {5, 5} and upward offsets |
| Shadow color | `shadow.Color` | **black at alpha 0.5**, in sRGB | alphas 0.2 to 0.8 |
| Side padding of text | `Text.Pad` | **5** | 0, 1, 2, 3, 4, 6, 7, 8, 10, 12 |
| Vertical padding of text | `Text.VerticalPad` | **5** | the same |
| Font | `FontInfo.Font` | **HelveticaNeue** | Helvetica |
| Font size | `FontInfo.Size` | **16** | 10, 12, 13, 14 |
| Fill color | `fill.Color` | white | |
| Stroke color | `stroke.Color` | black | |
| Stroke | `Width`, `Cap`, `Join`, `Pattern`, `CornerRadius` | 1, 1, 1, 0, 0 | |
| Line | `LineType`, `HeadScale`, `TailScale` | 0, 1, 1 | |
| Line | `AllowLabelDrop`, `AllowToConnect` | true, true | |
| Drawing | `Draws` in fill and stroke | YES | |
| Shape | `Rotation`, `HFlip`, `VFlip`, `IsLocked`, `AllowConnections`, `Wrap` | 0, NO, NO, NO, YES, YES | |
| Text | `Text.Align`, `TextPlacement` | 1 (centre), 1 (middle) | |
| Label | `Line.Offset` | 0 | |
| Label | `Line.Position` | 0: a label that states none sits at the tail | |
| Group | `GroupConnect` | NO | |
| Connection | `Tail.Info` | 0 means no magnet | |

Other things the copy shows:

- **A shadow that states nothing is written as nothing.** The shape whose `shadow` was an empty dictionary came back with no `shadow` at all. Shadows draw unless told not to.
- **A default is recognised only in its own spelling.** Black at alpha 0.5 was dropped as an sRGB color and kept as a grey; white and black written as greys were kept as fill and stroke colors too.
- **An alpha of 1 is dropped** from a color that is otherwise kept.
- **`stroke.Legacy` and `Line.RotationType` are always written.** The line that stated neither gained `Legacy` = false, and the label gained `RotationType` = 0.
- **A line gains a fill that does not draw, and a group a whole style that does not.**
- **`FontInfo` is not worked out from the text.** A shape whose text was set in 12-point type but had no `FontInfo` did not gain one.
- A label's bounds were again recomputed, centred on its line.

The model now uses these defaults, and the two files are a test of them
(`the_models_defaults_are_omnigraffles` in
`crates/diagrand-engine/tests/reverse_oracle.rs`): a shape must read the same
whether a default is stated or left out. Each default was changed in turn to
check that the test fails when one is wrong.

## Third look: the picture and the routes

Tier 1 needed to know what things look like, and both earlier copies already
held the answer. A flat document saved by OmniGraffle carries a picture of its
first canvas under the root key `!Preview`: a JPEG about 2,000 pixels wide,
cropped to the objects with a small margin. For `flow2.graffle` that is
OmniGraffle's own drawing of a document Diagrand wrote, at 2.8 pixels to the
point. Beside it, every line saved by OmniGraffle carries its route
(`LogicalPath`), and the documents installed with the application hold about
3,000 of those.

From the picture of `flow2.graffle`, measured against Diagrand's first render:

- **An arrowhead is stroked as well as filled.** `FilledArrow` on a one-point line measured 9.9 by 7.4 points: a triangle 8 long and 6 wide, outlined by a one-point stroke with mitred corners. The arrowhead of a thicker line is outlined by a thicker stroke.
- **The tip sits back from the end of the line**, so that the mitred point just reaches the stroke of the shape it arrives at. For `FilledArrow` on a one-point line the tip of the triangle is 1.9 points from the outline.
- **Dashes grow with the line.** Pattern 1 on a two-point stroke repeats every 16 points, not every 8. A pattern's lengths are for a line one point wide.
- **Pattern 1 is four on, four off**, as the name in the scripting interface says, which supports reading the pattern numbers as positions in that list.
- **A linear gradient at 90 degrees runs from `Color` at the top to `GradientColor` at the bottom.**
- `RoundRect` at 160 by 60 has ends that are close to half ellipses about 22 points deep. One proportion cannot say whether the outline stretches with the shape; Diagrand's does for now.
- Text in Helvetica Neue 12 sits where Diagrand puts it: centred in the shape's text area.

From the saved routes (`crates/diagrand-geom/tests/routes.rs` holds the router
to these):

- **A curved line is a chain of cubic curves through its points.** At each interior point the two handles are 0.283305 of the vector from the point before to the point after; the first and last points have handles of no length. Two points make a straight line. All 98 free curved routes in the installed documents follow this exactly.
- **A line attached to a shape that has magnets takes one, even if it names none**: the magnet nearest to where a line aimed at the middle of the shape would have crossed its outline. This rule took curved routes between shapes from 86% agreement to 99.8%.
- **An orthogonal line names no magnet but leaves from the middle of a side**: the side its nearest magnet is on, or the side that faces the other end. Between two shapes it runs out, across a bar and in.
- **In these documents the bar is not half way between the ends.** An arrowhead pushes it away: by 2.45 points for `FilledArrow` on a one-point line, 6.95 on a four-point line. The fourth run below shows that this is how older builds routed, and that the current build puts the bar half way.
- **A saved route already has its bends rounded** where the line has a corner radius, and the radius is cut down to fit the stubs at each end.
- OmniGraffle's orthogonal routes begin and end with a stub of about 10 points, and a route between two shapes almost in line has a slightly slanted middle segment. Diagrand does neither.

Agreement with the saved routes, counting a route as the same if it stays
within half a point of the other all along (the orthogonal ones are mostly
from older builds; see the fourth run):

| Kind of line | The same | Of |
|---|---|---|
| Straight, free | 344 | 344 |
| Straight, attached | 1,216 | 1,221 |
| Curved, free | 98 | 98 |
| Curved, attached | 860 | 862 |
| Orthogonal, attached | 68 | 118 |

**Labels.** In `flow2.graffle` a label at position 0.4 with offset -8 on a
line heading right came back 8 points below the line, 0.4 of the way along the
part between the two shapes. So the position is measured along what shows of
the line, and a positive offset is to the left of the direction of travel.
Whether the stroke of the shape at each end, or the arrowhead, shortens what
is measured is not settled: one label came back half a point from where the
simple rule puts it.

## Fourth run: the three probes

`shapes.graffle`, `arrows.graffle` and `strokes.graffle` were opened in
OmniGraffle 7.26.1 and saved as `shapes2`, `arrows2` and `strokes2`. Each copy
carries a picture of its first canvas, and `arrows2` carries the routes and
label bounds of its other two.

### Shapes

Most of Diagrand's first drawings were the right kind of thing. Nine were not,
and were redrawn (still as our own drawings, from what the picture shows the
shape to be):

| Shape | What it is |
|---|---|
| `Patch` | A seal with a jagged edge, not a plaque. |
| `Delete` | The "not allowed" sign: a ring with a bar across it. |
| `Speech Bubble` | An oval balloon with a tail at the lower left. |
| `Bolt` | A broad flash from left to right. `Lightning Bolt` is a thin one falling from the top left. |
| `Sticky` | A note that flares toward the bottom, with curved sides. |
| `Trapazoid` | Wide at the top. |
| `Pentagon` | Its base is at 0.9 of the height, not the bottom of the frame. |
| `RoundRect` | A box whose sides bow outward. It stretches with the shape, like every built-in outline. |
| `SingleLine` | A rule across the middle, with no fill at all. |

Also: `RoundedStack` is a tight stack, a fortieth of the width between cards;
the arrow shapes have shorter heads than first drawn; and **the angles of an
adjustable wedge or arc are bearings**, 0 straight up and growing clockwise.

### Arrowheads

Twenty-seven of the thirty were the right kind of thing. `HalfStickArrow` has
its one barb on the right of the line; `SharpBackArrow` points back along the
line, away from its end, and `SharpBackCross` is that with a bar;
`DimensionArrow` is a stick arrow against a bar.

**An arrowhead grows more slowly than its line.** Measured from the picture
at widths 0.5, 1, 2, 4 and 6, with the stroke taken off: the head is its
drawn size times (4 + width) / 5 for a line of one point or more, and times
the width below that. `HeadScale` and `TailScale` multiply that. The stroke
around the head is as wide as the line whatever the scale, and so is the
reach of its mitred tip, which is why the tip sits back by half a point plus
a distance that grows with the width.

### Orthogonal lines

The second canvas has 69 orthogonal lines between two boxes, with every
arrowhead at two widths. **The middle bar is exactly half way between the
ends, whatever the arrowhead.** The documents installed with OmniGraffle show
it off centre because older builds saved them; Diagrand follows the current
build, and all 69 routes agree.

The routes also show a stub at each end before the first bend, the same at
both ends: 6 points plus the width of the line, and longer with an arrowhead
(for `FilledArrow`, 1.9 + 3 × width longer at scale 1). In these routes the
stubs lie along the line and change nothing. They would matter where the
ends are too close for both; Diagrand does not model them.

### Labels

Eight labels half way along lines between boxes with thin and thick strokes
came back exactly where this rule puts them: **a line gives up half the
stroke width of the shape at each end, if that stroke is wider than one
point, and a label's position is measured along what is left.** Arrowheads
make no difference. The same rule accounts for the half point left over in
`flow2.graffle`. All ten labels OmniGraffle has placed for us are now
reproduced to a hundredth of a point
(`labels_sit_where_omnigraffle_put_them`). Widths between one and two points
have not been tried.

### Strokes and fills

- **Caps are 0 butt, 1 round, 2 square; joins are 0 mitre, 1 round, 2 bevel**, as guessed.
- **The 25 dash patterns are the ones the scripting names describe, in that order**, and each grows with the width of the line.
- **A linear gradient runs from `Color` to `GradientColor` along its angle**, 0 pointing right and 90 down. One that states no angle runs downward, and one that states no end color ends in black; OmniGraffle writes both in on saving. A radial gradient has `Color` at its centre, and `GradientCenter` moves the centre by half the shape for each unit.
- `MiddleFraction` moves the half-way point of a two-color gradient. `MiddleColor` on such a gradient is ignored and dropped on saving.
- **An inner stroke lies wholly inside the outline and an outer one wholly outside.** A double stroke is two lines with a white band between them, the band centred on the outline and `GapRatio` of the width.
- **The picture shows no shadows**, though the copy still says the four test shapes cast them. Either the picture is drawn without shadows or something else is going on; shadows are unconfirmed.

### The pictures, measured

`crates/diagrand-render/tests/fidelity.rs` lays Diagrand's picture of each probe
over OmniGraffle's and scores every named graphic by the ink the two share
(the area both paint over the area either paints). The pictures line up to
the pixel once shadows are left out of ours.

| Probe | Graphics | Mean | Lowest |
|---|---|---|---|
| Shapes | 59 | 0.93 | `Lightning Bolt` 0.43, `Bolt` 0.56, the stars 0.70 |
| Strokes and fills | 82 | 0.94 | thin dotted lines, a fraction of a pixel out |
| Arrowheads | 70 | 0.80 | the heads made of thin strokes: `BarBall` 0.39 |

The geometric shapes, the gradients, caps, joins and filled arrowheads score
0.9 and above. The low scores are the drawn shapes, which are ours, and thin
strokes, where a quarter of a point is a third of the ink. Pictures are meant
to be close and not identical, so these are kept as floors and not chased.

## Fifth run: images

Two probes. `corpus/probes/images.graffle` gave sixteen shapes the same 40 by
20 image and said in sixteen ways how it should be fitted;
`image-offsets.graffle` then gave eight shapes a scale and most an offset.
`images2` and `image-offsets2` are OmniGraffle 7.26's copies, each with its
picture, and `image-offsets3` is its copy of `image-offsets2`.

**How the three ways are spelled.** OmniGraffle wrote back:

| Fitted | Keys it writes |
|---|---|
| Stretched | `ManualSizeImage` "NO", `StretchImage` true |
| Tiled | `TiledImage` "YES", `StretchImage` false |
| At a manual size | `ManualSizeImage` "YES", `StretchImage` true; `Scale` unless it is one, `ScaleY` where it differs, `Offset` if there is one |

- A shape that says nothing has its image stretched.
- `TiledImage` is taken as a boolean or as "YES", and written as "YES".
- A scale of one is left out, like every other default.
- **`ManualSizeImage` "YES" holds only with a `Scale` or an `Offset` beside it.** Alone, as the first probe wrote it, it was taken back: the shape was drawn stretched and saved as "NO".
- **So OmniGraffle does not read back its own manual size at scale one with no offset.** It wrote that shape as `ManualSizeImage` "YES" with `StretchImage` true and no scale; opened again (`image-offsets3`), the shape was drawn stretched and saved as "NO". `StretchImage` true decides nothing. Diagrand reads such a shape as stretched, since that is what OmniGraffle shows for it; and when Diagrand comes to write a manual size it should always write the scale, so that the image survives.
- `ImageSizing`, `DisableImageTiling` and `Crop` are not keys: each was dropped and its shape drawn as if it were not there.
- `Opacity` is kept and drawn.

**How each is drawn**, measured from the pictures:

- At a manual size the image is drawn once, at its own size (a pixel to a point) times `Scale` across and `ScaleY` down, **in the middle of the shape**. Scale 2 made the 40 by 20 image 80 by 40, 25 points in from each side of a 130 by 90 shape.
- **An offset is a fraction of the way to being just outside the shape.** Across, 1 puts the image's left edge on the shape's right edge, so the unit is half the shape's width plus half the image's; positive is to the right. Down the page it is the same with heights, and positive is **upward**. An offset of {0.25, 0.25} moved the image 21.2 points right and 13.9 up, where a quarter of 85 and of 55 are 21.25 and 13.75.
- **No offset counts for more than one.** {10, 5} left nothing of a manually sized image in view, and moved tiles exactly as {1, 1} would.
- Tiled, copies at the image's own size times the scale cover the shape, and **one copy is where the single image would be**: in the middle with no offset (in a shape 130 wide the copies begin 5 points in, not at the edge), and moved with an offset.

All twenty-four shapes are drawn by Diagrand as OmniGraffle drew them, to
within what can be measured from its pictures (a tenth of a point). None of
the documents installed with OmniGraffle uses a scale, an offset or a manual
size, so these probes are all that is known of them.

The picture OmniGraffle saved with `image-offsets2` shows only the part of
the canvas that was in its window (432 of 640 points), so the two shapes on
the right of each row were not seen. They use the same rules as the six that
were.

## Sixth run: a document Diagrand had edited

`corpus/probes/moved.graffle` was `features/flow.graffle` after four edits
with `diagrand move` and `resize`: the diamond moved, the group moved, the
rounded rectangle resized about its middle, the circle moved to a place.
`moved2.graffle` is OmniGraffle's copy.

**OmniGraffle kept all of it.** Every shape is where Diagrand put it. The two
straight lines have the points Diagrand stored and the routes Diagrand works
out, and the label on one of them is where Diagrand placed it, to the last
digit of both coordinates. The route OmniGraffle saved for the orthogonal
line is the one Diagrand draws: out of the diamond's right corner, down, and
into the magnet on the rectangle's left. Its picture of the canvas and
Diagrand's agree in every shape and line.

**One thing Diagrand had wrong.** It stored the orthogonal line's free end on
the outline of the diamond, at (260, 200). OmniGraffle wrote the middle of
the diamond, (200, 200), as it does for every kind of line. Diagrand now
stores the middle (or the magnet) for an orthogonal line too.

**One thing OmniGraffle did that Diagrand does not.** It drew the label of the
orthogonal line at (214, 318), away from the line and on the edge of another
shape. That is exactly where the label would be if the line left the bottom
of the diamond and ran down and then across: two fifths of the way along that
route, eight points to its right. But the route OmniGraffle saved, and drew,
leaves the diamond's right corner. So on opening a document whose line has no
saved route, OmniGraffle seems to place labels along a first, rougher route
and then to route the line properly without moving them. Diagrand keeps the
label on the line.

`corpus/probes/moved-routed.graffle` asked whether Diagrand can prevent that.
Its first canvas gives the orthogonal line its route, and both canvases
store the end at the middle of the diamond. `moved-routed2.graffle` is the
answer:

| Canvas | The line in the file | Where OmniGraffle left the label |
|---|---|---|
| With route | Has `LogicalPath` | On the line, exactly where Diagrand put it |
| Middle only | No `LogicalPath` | Off the line, at (214, 318), as before |

OmniGraffle kept the route it was given as given, corner for corner. On the
second canvas, which it never drew (only the first was showing), the route it
saved is the rough one: from the middle of the diamond straight down and then
across. That is the route the label was placed along both times. So: **given
no route, OmniGraffle makes a rough one on opening, places labels along it,
and routes the line properly only when it draws it, leaving the labels
behind. Given a route, it believes it.**

Diagrand therefore writes the route of every line it aims again
(`Line::set_route`), where it used only to drop the stale one. This also
means OmniGraffle shows the route Diagrand worked out until something makes
it route the line again, which is one more reason for the router to agree
with OmniGraffle's.

## Seventh run: what Diagrand arranged

`corpus/probes/arranged.graffle` is `flow.graffle` after the script beside it
(`arranged.script.txt`): three objects put in a group, a shape copied, text
and a free curved line added, a group sent to the back, and three new shapes
lined up and spaced. `arranged2.graffle` is OmniGraffle's copy.

It kept all of it:

| What Diagrand did | What OmniGraffle saved |
|---|---|
| A group of two shapes and the line between them, named | The same group, the same members in the same order, the name |
| A copy of a shape | The copy, where it was put |
| Text with no box, sized by Diagrand's measure of the words (132 by 30) | The same bounds, still text that fits itself (`FitText` YES, `Flow` Resize, `Wrap` NO). It did not resize it |
| A free curved line with an arrowhead | The same points, and the route Diagrand wrote, to six decimal places |
| A group sent to the back; shapes lined up and spaced | The same order front to back, all nineteen graphics; the same places |

Its picture of the canvas and Diagrand's agree.

It changed two kinds of thing. As in every run, it worked out again the stored
ends, routes and labels of the lines Diagrand had not touched, which in
`flow.graffle` are written by hand. And it took the `Layer` key off the three
members of the new group. No member of a group has that key in any document
OmniGraffle wrote (none of 5,687 in the documents installed with it): what is
in a group is on its group's layer. Diagrand now leaves the key off members
when it writes.

So text need not be measured exactly as OmniGraffle measures it: a text box
keeps the size it is given until someone edits it there.

## Eighth run: a document made from nothing

`corpus/probes/scratch.graffle` was made by `diagrand new` and the script
beside it (`scratch.script.txt`): four shapes, three lines, two labels and a
piece of text. Its root has four keys (`Creator`, `GraphDocumentVersion`,
`Modifier`, `Sheets`) and its canvas six. It has no dates, no background
graphic, no canvas size and no grid. `scratch2.graffle` is OmniGraffle's copy.

**OmniGraffle opened it and kept every graphic exactly**: the same ten, in the
same order, with the same bounds, points and routes. It added what it adds to
any document: about forty keys of settings at the root, a background graphic
and grid for the canvas, `TextAlongPathGlyphAnchor` on each text, `Legacy` on
each stroke, and the three `OrthogonalBar…` keys on the orthogonal line. It
wrote a modification date and no creation date.

Three things were learned.

- **A label needs room for its padding.** The file was unchanged, but in OmniGraffle's picture the words of both labels sat about five points low. Diagrand had made each label only as tall as its words (15 points for one line at 12), and OmniGraffle sets a label's text inside the five points of padding a shape keeps at top and bottom. Labels OmniGraffle makes itself are the words and ten points more each way. Diagrand's now are too (`create::text_size`).
- **It saved the document as a zip archive**, though it had been given a flat file. The flat documents it had saved flat before (`flow`, `moved`, `arranged`) all say `FileType` `flat`; this one said nothing. So `diagrand new` now writes `FileType`, to keep a document that was made to be read as text that way. That OmniGraffle goes by the key is an inference from those four cases, not something tried on its own.
- **`scratch3.graffle`**, the same document saved again with another choice in the save panel, is the same kind of file: a zip archive round a binary property list and a preview. It differs from `scratch2` only in three keys that record the choice. Diagrand reads both, and writes each back in the form it came in.

## Ninth run: bending an orthogonal line

`corpus/probes/bar.graffle` has two orthogonal lines that each bend twice. The
question was how OmniGraffle stores the middle part of one once it has been
dragged. The answer is that it does not: **the bends of an orthogonal line
cannot be dragged in OmniGraffle.** A line is given a point by a double click,
and the point is dragged. The owner did that twice to the upper line, saving
after each (`bar1.graffle` has one point added, `bar2.graffle` two; the first
was saved over the probe, which has been made again from its script). The
lower line was left alone, and is unchanged in both.

| | The upper line |
|---|---|
| Its points, as made | the middles of its two shapes: (160, 130), (460, 290) |
| In `bar1` | (160, 130), **(520, 205)**, (460, 290) |
| In `bar2` | (160, 130), **(294.59, 129.11)**, (520, 205), (460, 290) |
| The route saved in `bar1` | (160, 130) → (520, 130) → (520, 205) → (460, 205) → (460, 290) |

- An added point is one more entry in `Points`, between the ends. Nothing else about the line changes: `OrthogonalBarAutomatic` is still true and `OrthogonalBarPosition` still -1.
- Each stretch between two points runs level first and then upright. That is what Diagrand's router already did.
- **With points of its own, the route runs from the middle of each shape**, as a straight line's does, and is cut at the outlines when it is drawn. With none, it runs from the sides of the shapes. Diagrand ran both from the sides; it now does as OmniGraffle does, and a test holds its routes to the two saved.
- OmniGraffle wrote the name of the person using it as the document's `Modifier`. That is the one thing changed in the copies kept here.

So Diagrand bends a line the same way: a double click adds a point
(`Command::AddLinePoint`) and the point is dragged (`Command::MoveLinePoint`).
A point added on the middle part of an orthogonal line and dragged sideways
moves that part, which is what was wanted in the first place.

What `OrthogonalBarPosition` and `OrthogonalBarPoint` are for is still not
known.

## Tenth run: a text of several styles

`corpus/features/styled.graffle` (written by `make_fixtures.py`) has one
shape whose words are of several styles: "Save" bold, "record" red, the
first paragraph centred and the second left. The owner opened it and saved
it as `styled2.graffle`, and exported its canvas as `styled2.png`, on
2 December 2026.

- **Every style was kept**: the bold font, the red, the two paragraphs.
  OmniGraffle wrote the text again in its own form: bold as the bold font
  and `\b` both, and the classic color table's entry for the red changed
  (200 to 190) where the expanded table's sRGB stayed exact.
- **A paragraph set left is written as setting nothing** (`\pard` with no
  `\q`), and **such a paragraph is drawn at the left**, though the shape's
  `Align` is at its default, centre. So the shape's alignment does not
  centre a paragraph that states none: Diagrand had assumed it did, and
  drew it centred. Mended the same day (`diagrand_text::shape::setting`).
  What an `Align` of left, right or justified does to such a paragraph is
  not yet seen.

What that did not answer, since the text was written in Cocoa's own form,
was whether OmniGraffle reads a text as Diagrand's `write_attributed`
writes it, each run in a group of its own. `probes/styled-set.graffle`
asked: `styled.graffle` with its font size set to 14 by `diagrand set`.
`styled-set2.graffle` is OmniGraffle's save and `styled-set2.png` its
picture, the same day. **It read it all**: every run at 14 points, the bold
word bold, the red word red, the paragraphs centred and left, and its
picture matches Diagrand's but for the font. It wrote the text back in its
own form, as before.

## Eleventh run: the flowchart test

`corpus/features/flowchart.graffle` is the flowchart the owner drew from
nothing in Diagrand's window on Linux on 3 December 2026. On 4 December, on
the Mac, OmniGraffle opened it; the owner saved it as `flowchart2.graffle`
and exported it as `flowchart2.png`.

- **Everything drawn was kept**: all fourteen graphics with their places,
  sizes, outlines, fills and words, every line's points, route and ends, and
  both labels. OmniGraffle's picture is ours shape for shape; only the font
  differs, ours having been drawn on a machine without Helvetica Neue. A
  test holds the pair (`omnigraffle_keeps_a_flowchart_drawn_in_the_window`).
- **Bold stated as `\b` over a plain font is read as bold.** Diagrand wrote
  the diamond's words in `HelveticaNeue` with `\b`; OmniGraffle drew them
  bold and wrote them back in `HelveticaNeue-Bold` with `\b`, as it writes
  its own. It took `Font` out of the shape's `FontInfo`, keeping `Size` and
  `Color`.
- **The canvas did not come through.** Diagrand wrote it as without edges
  (`CanvasSizingMode` 2, `CanvasSize` 800 by 600, no `BackgroundGraphic`,
  no `CanvasDimensionsOrigin`). OmniGraffle saved it as fixed
  (`CanvasSizingMode` 0), a point each way, with a background of that size,
  and the owner had to export "All Objects" to have the whole picture. The
  48 canvases of mode 2 among its installed documents all state
  `CanvasSize`, `CanvasDimensionsOrigin` and a `BackgroundGraphic` with its
  `Bounds`. A flexible canvas with none of those was kept (the eighth run's
  `scratch`). Which of them a canvas without edges needs is asked by
  `probes/canvases.graffle`: eight canvases, each named for what it states.

## Twelfth run: labels turned

`corpus/probes/turned.graffle` (made by `diagrand new` and the script beside
it) has one slanting line and six labels on it, one for each way Diagrand
turns a label: `RotationType` 0 to 4, and a custom angle with Diagrand's own
key `DiagrandAngleToLine` beside it. Each label states the `Rotation`
Diagrand worked out. `turned2.graffle` is OmniGraffle's copy and
`turned2.png` its picture, 4 December 2026.

- **It kept every label** where it was, with its `RotationType` and its
  `Rotation`, and **its picture is ours**: horizontal level; vertical
  reading upward (270); parallel along the line and the right way up;
  perpendicular across it; a custom angle of 30 turned 30 from the page.
- **It kept the `Rotation` it was given, to the same two decimals**, so it
  believed what was stated and did not work the turn out again on opening.
  What it works out for itself when the line is then moved is not seen:
  `turned3.graffle` is to be `turned2` with the line's head dragged
  elsewhere in OmniGraffle.
- **It did not keep `DiagrandAngleToLine`.** A key it does not know among a
  label's `Line` keys is dropped. So a label at an angle to its line comes
  back from OmniGraffle as one at an angle from the page, drawn the same,
  and no longer turns with its line. (Whether a key it does not know in
  `UserInfo` is kept is a separate question, not yet asked.)
- It writes `Position` in single precision (0.93 comes back as
  0.9300000071525574).

**Then the line was moved.** In OmniGraffle the owner dragged the line's
head to (565.125, 326), so that it rose under four degrees where it had
risen twenty-seven, and saved `turned3.graffle` with its picture
`turned3.png`. (OmniGraffle wrote the change into `turned2.graffle` as
well before the copy was made, so the two files are now the same and the
first copy is gone; what it showed is above, and `turned2.png` is its
picture.)

- **OmniGraffle worked each turn out again as Diagrand does**: parallel to
  356.149, the line's own direction; perpendicular to 86.149, a quarter
  turn on; vertical still 270; the custom angle still 30, so it is from
  the page and not from the line. Each label went along with the line at
  its `Position`.
- **Diagrand, given the same drag, puts every label within a hundredth of
  a point of where OmniGraffle did, and turns each the same.** The one
  that differs is Diagrand's own: the label at an angle to its line, whose
  key OmniGraffle had dropped, it left at 3.43, where Diagrand turns it to
  30 from the line as it now runs.

A test holds this (`omnigraffle_turns_labels_as_diagrand_does_when_their_line_moves`).

## Thirteenth run: shadows, and colors that name no space

`corpus/probes/looks.graffle` (written by `make_fixtures.py`) has three
rectangles with shadows (one stating nothing, so every default; one soft
and blue, `Fuzziness` 12, offset 6 and 6, alpha 0.8; one sharp and black,
`Fuzziness` 0, offset 8 and 8) and four swatches: 0.2, 0.6, 0.9 and
0.5, 0.5, 0.5, each once with `space` `srgb` and once with no `space`.
The owner exported it from OmniGraffle as `looks2.png`, at two pixels to
the point, and saved it as `looks2.graffle`, on 4 December 2026.

- **A shadow is drawn as Diagrand draws it.** Laid over ours, no pixel of
  OmniGraffle's export differs by more than 10 levels of 255, and the mean
  difference is 0.19: the default shadow, the soft one out to its edge, and
  the sharp one to the pixel. OmniGraffle's soft shadow ends a little
  sooner than ours, which trails off; nothing a person would see.
- **A color that names no space is Generic RGB**, as Diagrand had assumed:
  0.2, 0.6, 0.9 is drawn as #3DABEB where the same numbers in sRGB are
  #3399E6, and 0.5 gray as 146 where sRGB's is 128. Ours are the same to
  the level.
- **Saving, OmniGraffle rewrites such a color**: as 0.2403, 0.6697, 0.9208
  (and the gray as 0.5723) in a space named by a hash, whose profile it
  keeps in the document's `ColorProfiles`. Diagrand reads that copy to the
  same colors. (These notes once said it kept such a color unchanged.)
- The export carries no color profile, and says 144 pixels to the inch.
- The shadow that stated nothing came back stating nothing; the black one
  lost its alpha of 1 and kept the rest.

A test holds our picture to the export
(`shadows_and_colors_of_no_space_look_like_omnigraffles`, in the render
crate's `fidelity.rs`).

## Fourteenth run: canvases without edges

`corpus/probes/canvases.graffle` (written by `make_fixtures.py`) has eight
canvases, each with the same two shapes and named for what it states: five
of `CanvasSizingMode` 2 (with a size; with none; with a size and
`CanvasDimensionsOrigin`; with a size and a background; with all three),
two fixed (with and without a background) and one flexible. The owner saved
it from OmniGraffle as `canvases2.graffle` and exported each canvas as a
PDF, on 4 December 2026.

- **No canvas of mode 2 was kept as one.** All five came back as mode 0,
  fixed. Those that stated a size came back a point each way, and their
  PDFs are a point each way; the one that stated none came back with no
  `CanvasSize` and a background of 576 by 733, a printer's page. A
  background of 800 by 600 was kept as a background and did not make the
  canvas that size.
- **The fixed and the flexible canvases were kept** at 800 by 600, and
  given a background of that size where they had none.
- So an origin and a background are not what a canvas of mode 2 wants.
  OmniGraffle's Canvas inspector does offer Fixed, Flexible and Infinite
  (the owner's screenshot), and beside them "Size uses printer pages". Its
  48 installed canvases of mode 2 all state `AutoAdjust` 15 and `HPages`
  and `VPages` (a count of pages each way) as well. Whether mode 2 is
  "Infinite" at all, or a size counted in pages, is not known from this.
  The owner is to make a canvas of each kind by hand
  (`probes/sizing.graffle`).

A test holds the pair (`omnigraffle_does_not_keep_a_canvas_of_mode_two`).

## Fifteenth run: keys it does not know, in UserInfo

`corpus/probes/dark.graffle` (written by `make_fixtures.py`) states `Brand`
`Dark` in the document's `UserInfo`, as Diagrand's window writes the brand a
document was made in, and gives its one shape a `UserInfo` of its own with
the key `DiagrandProbe`. `dark2.graffle` is OmniGraffle's copy, 4 December
2026.

- **Both were kept**, each where it was and as it was. `diagrand info` says
  the copy was made in Dark.
- So a `UserInfo` is where Diagrand can keep what must survive OmniGraffle,
  the document's or a graphic's. A key of Diagrand's own elsewhere does not
  survive: the twelfth run's `DiagrandAngleToLine`, among a label's `Line`
  keys, was dropped. Since this run Diagrand keeps that angle in the
  label's `UserInfo`, as words. (A graphic's `UserInfo` is what OmniGraffle shows a
  person as the object's data, so a key kept there is seen.)

A test holds the pair
(`omnigraffle_keeps_what_it_does_not_know_in_user_info`).

## Sixteenth run: each kind of canvas, made by hand

`corpus/probes/sizing.graffle` the owner made in OmniGraffle on 4 December
2026: four canvases, one of each kind its Canvas inspector offers, each
with one shape. (It wrote the owner's name as `Creator` and `Modifier`, and
a bookmark to a template under the owner's home folder as each canvas's
`OutlineStyleURL`; those were changed and taken out before it was kept.)

| Canvas | `CanvasSizingMode` | `AutoAdjust` | `CanvasSize` | `CanvasDimensionsOrigin` | Background's `Bounds` |
|---|---|---|---|---|---|
| Fixed | 0 | 0 | 653 by 655 | 0, 0 | the canvas |
| Flexible | 1 | 15 | 269 by 185 | 130, 226 | that same rectangle |
| Infinite | 2 | 15 | 299 by 265 | 224, 270 | -1059, -868, 3161 by 2555 |
| Fixed, "Size uses printer pages" | 0 | 0 | none | 0, 0 | 1152 by 734 |

- **Mode 2 is Infinite**, as Diagrand had it.
- **A canvas that grows states `AutoAdjust` 15**, flexible or without
  edges, and **its `CanvasSize` and `CanvasDimensionsOrigin` are the
  extent of what is on it**, strokes counted: the one shape on Infinite is
  at 224.5, 271 and 298 by 263. They are not a page of the person's
  choosing, as Diagrand's 800 by 600 was.
- The background of a canvas without edges is far larger than what is on
  it, and is not the canvas's size.
- **A fixed canvas sized in printer's pages states no `CanvasSize`**, only
  `HPages` (2 here; `VPages` is 1 on all four) with the paper in
  `PrintInfo`: 1152 by 734 is two pages of 576 by 734, the paper less its
  margins. Diagrand reads such a canvas as having no stated size.
- What the fourteenth run's canvases lacked, then, was most likely
  `AutoAdjust`: without it OmniGraffle took a canvas of mode 2 for fixed.
  `probes/edgeless.graffle` asks: six canvases of mode 2, named for which
  of `AutoAdjust`, the pages, the extent as size, `VisibleVoidKey` and a
  large background each states.

A test holds what the model reads of it
(`the_model_reads_each_kind_of_canvas_omnigraffle_makes`).

## Seventeenth run: Document Data and corner magnets, made by hand

`corpus/probes/byhand.graffle` the owner made in OmniGraffle on 4 December
2026: one rectangle given the corner magnets from the Connections
inspector, and the Document Data inspector filled in. (The owner's name,
which OmniGraffle wrote as `Creator` and `Modifier` and the owner typed as
an author and in the copyright, was changed before it was kept, and each
canvas's `OutlineStyleURL` taken out.)

- **Document Data is in the document's `UserInfo`** under
  `kMDItemSubject`, `kMDItemCopyright`, `kMDItemVersion`,
  `kMDItemDescription`, **`kMDItemComments`** (with an s; Spotlight's own
  key has none, and Diagrand had written that), and `kMDItemAuthors`, an
  array of strings. The lists left empty have no key, so Organizations,
  Languages, Keywords and Projects are still unseen.
- Its inspector has the fields in the order Subject, Copyright, Version,
  Description, then Comments as a box of several lines, then one list
  under a pop-up that chooses which list it is.
- **The corner magnets are written as (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5),
  (-0.5, -0.5)**: top right, bottom right, bottom left, top left. The
  documents installed with OmniGraffle have corners at (1, 1), (1, -1),
  (-1, -1), (-1, 1) and middles at (0, 1), (0, -1), (1, 0), (-1, 0).
- **So the scale of a magnet is in doubt.** Diagrand reads 1 as the frame.
  But every magnet seen in a document with lines on it was on the frame or
  beyond (the owner's own diagram has them at 4/3), and such a magnet is
  met at the outline along the way from the middle, which comes to the
  same place whether the frame is at 1 or at a half. Either the preset
  puts its magnets half way to the corners, or the frame is at a half and
  the older documents' magnets are all beyond it. A line drawn to one of
  these magnets will say.

A test holds what the model reads of it
(`the_model_reads_document_data_as_omnigraffle_writes_it`).

## Eighteenth run: what a canvas without edges needs

`corpus/probes/edgeless.graffle` (written by `make_fixtures.py`) has six
canvases of `CanvasSizingMode` 2, each named for which of the things
OmniGraffle states for its own it states: `AutoAdjust` 15; `HPages` and
`VPages` of 1; the extent of its contents as `CanvasSize` and
`CanvasDimensionsOrigin`; `VisibleVoidKey`; a large background.
`edgeless2.graffle` is OmniGraffle's copy, 4 December 2026.

- **`AutoAdjust` 15 is what is needed, and all that is.** The five
  canvases that state it came back of mode 2; the one that states only the
  pages came back fixed and a point across, as in the fourteenth run.
- The canvas that was showing when it was saved had its size and origin
  worked out again as the extent of its contents (622 by 402 from 99, 99)
  and a large background made for it. The others kept the size stated, 800
  by 600 among them, and were given a background a point across, which
  OmniGraffle makes again when a canvas is shown. So the size a canvas
  without edges states does not matter to it.
- `AutoAdjust` has a bit for each way a canvas may grow: its Canvas
  inspector shows four arrows on such a canvas (the owner's screenshot). A
  flexible canvas that states none was kept flexible with none (the
  fourteenth run), which in OmniGraffle is one that grows no way.

**Diagrand now says it**: `Canvas::grows` is `AutoAdjust`, and
`Canvas::set_sizing` gives a canvas made flexible or without edges every
way, and a fixed one none. A test holds the pair and what Diagrand writes
(`a_canvas_without_edges_says_which_ways_it_grows`).

## Nineteenth run: where the frame is, for a magnet

Two more saves of the hand-made document, 4 December 2026.

- `byhand2.graffle`: the owner drew a line to the rectangle's first
  magnet, (0.5, -0.5). **Its end is stored at (498, 195.5), the top right
  corner** of a rectangle at 133.5, 195.5 and 364.5 by 255. That fits a
  frame at a half, and also a frame at 1 with every magnet carried out to
  the outline.
- `byhand3.graffle`: with the Magnet tool the owner then put a fifth magnet
  well inside the rectangle, written as (-0.3214, -0.0127), and drew a
  line to it. **Its end is stored at (198.598, 319.773), inside the
  rectangle**: the middle plus the coordinates times the whole width and
  height. With the frame at 1 it would have been at (257.17, 321.39).

So **a magnet's coordinates count the shape's whole width and height as
1, from its middle, and the frame is at a half**; a magnet inside is a
place of its own, and one beyond is met at the outline, as before. The
middles at 1 and corners at 1 of OmniGraffle's installed documents, and
the 4/3 of the owner's diagram, are all beyond the frame, which is why
nothing had shown Diagrand's reading wrong. `diagrand_geom::magnet_point`
and the engine's `as_magnet` were changed, and the presets' corners.
Tests hold the numbers (`a_magnet_beyond_the_outline_is_met_at_the_outline`
in the geometry, `omnigraffle_stores_a_line_on_a_magnet_where_diagrand_puts_it`).

## Twentieth run: what Diagrand writes now

`corpus/probes/written.graffle` was made from nothing by Diagrand, with
`written.script.txt`, once the day's three changes were in: a magnet put
inside a rectangle by `add magnet` (written as -0.25, -0.25) with a line on
it; a label at 30 degrees to its line, the angle as the word `30` under
`DiagrandAngleToLine` in the label's `UserInfo`; and the canvas made without
edges by `diagrand canvas`, which wrote `AutoAdjust` 15 beside
`CanvasSizingMode` 2. `written2.graffle` is OmniGraffle's copy, 4 December
2026.

- **The canvas is still without edges.**
- **The magnet and the line's end on it are where Diagrand put them**, the
  end at (130, 110), which OmniGraffle works out again on opening.
- **The label's `UserInfo` came back with the key and its word**, so a
  label's is kept as a shape's is; its `RotationType` and `Rotation` are
  unchanged.

A test holds the pair
(`omnigraffle_keeps_a_magnet_an_angle_to_the_line_and_a_canvas_without_edges`).

## Twenty-first run: a line that comes back through its shape

`corpus/probes/squarerotated.graffle` the owner drew in Diagrand's window on
4 December 2026: three turned shapes, and an orthogonal line from one turned
box to another, its bar running down through the corner of the box it left.
`squarerotated.png` is Diagrand's picture of it. `squarerotated2.graffle` is
OmniGraffle's copy, saved with nothing moved, and `squarerotated2.png` its
picture.

- **OmniGraffle kept the route it was given**, as it does: the same four
  points. So how it would route a line between turned shapes by itself is
  not learned from this.
- **It drew the line only from where it last leaves the box.** The route
  begins on the box's outline, goes level for twenty points, and turns down
  through the box's corner; OmniGraffle's picture has nothing of the level
  leg, and begins the line on the bar where it comes out of the box's lower
  edge, 285 points down. Diagrand drew all of it, from the outline.
- So a line is cut at the crossing of its shape's outline that is farthest
  from that end, and an orthogonal line is cut too. Diagrand had cut at the
  nearest crossing, and orthogonal lines not at all. Changed that day;
  ours now begins the line at the same pixel. No document of OmniGraffle's
  has a line that crosses its own shape twice, so nothing else moved: the
  route and label scores are as they were.
- Seen only for the tail of an orthogonal line. The head, and curved and
  straight lines, are taken to be alike.
- **A label OmniGraffle placed two days before bears it out.** In
  `moved-routed2.graffle`, second canvas, the orthogonal line's saved route
  runs from the middle of a diamond down and across, and its label, at 0.4
  along, is at 214 across: 0.4 of the 210 points left once the route is
  cut at the diamond's lowest point, and not of the 250 from its middle.
  With orthogonal lines cut, Diagrand reckons that label where OmniGraffle
  put it, and `check` no longer calls it out of place.

Tests in the geometry hold it by its numbers
(`a_line_that_comes_back_through_its_shape_is_cut_where_it_last_leaves`).

## Not yet learned

- How OmniGraffle routes an orthogonal line between turned shapes: a box
  must be moved in it before the copy is saved.
- What the present build writes for the middles of the sides (its
  installed documents, from older builds, have them at 1).
- The keys of four of Document Data's lists: Organizations, Languages,
  Keywords, Projects.


- The size of a fixed canvas that is sized in printer's pages: Diagrand
  reads none.



- The smallest document OmniGraffle will open.
- Label and line cuts for strokes between one and two points wide; the stubs of orthogonal lines where the ends are close.
