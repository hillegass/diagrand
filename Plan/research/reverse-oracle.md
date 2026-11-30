# Reverse oracle: what OmniGraffle made of documents diagrat wrote

Two documents have been through OmniGraffle so far. The first run asked
whether it would open what diagrat writes; the second asked what its defaults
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
`crates/diagrat-engine/tests/reverse_oracle.rs`.

### It opened, and kept everything

- The document opened without complaint and came back with the same canvases, layers, graphics, IDs, names, stacking order, layer assignments, geometry, styles, text, magnets and connections.
- IDs were not renumbered.
- Read through diagrat, the two files give the same graph and the same listing, apart from the differences described below.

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
| Attached to a shape, no magnet, straight or curved line | The **centre** of the shape |
| Attached to a magnet | The position of the magnet |
| Attached, orthogonal line | A point on the outline of the shape |
| Not attached | The point as given |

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
| A gradient colour written as plain strings gained an `archive` | OmniGraffle archives colours of that kind itself. |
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
| Shadow colour | `shadow.Color` | **black at alpha 0.5**, in sRGB | alphas 0.2 to 0.8 |
| Side padding of text | `Text.Pad` | **5** | 0, 1, 2, 3, 4, 6, 7, 8, 10, 12 |
| Vertical padding of text | `Text.VerticalPad` | **5** | the same |
| Font | `FontInfo.Font` | **HelveticaNeue** | Helvetica |
| Font size | `FontInfo.Size` | **16** | 10, 12, 13, 14 |
| Fill colour | `fill.Color` | white | |
| Stroke colour | `stroke.Color` | black | |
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
- **A default is recognised only in its own spelling.** Black at alpha 0.5 was dropped as an sRGB colour and kept as a grey; white and black written as greys were kept as fill and stroke colours too.
- **An alpha of 1 is dropped** from a colour that is otherwise kept.
- **`stroke.Legacy` and `Line.RotationType` are always written.** The line that stated neither gained `Legacy` = false, and the label gained `RotationType` = 0.
- **A line gains a fill that does not draw, and a group a whole style that does not.**
- **`FontInfo` is not worked out from the text.** A shape whose text was set in 12-point type but had no `FontInfo` did not gain one.
- A label's bounds were again recomputed, centred on its line.

The model now uses these defaults, and the two files are a test of them
(`the_models_defaults_are_omnigraffles` in
`crates/diagrat-engine/tests/reverse_oracle.rs`): a shape must read the same
whether a default is stated or left out. Each default was changed in turn to
check that the test fails when one is wrong.

## Not yet learned

- Whether unknown keys survive a pass through OmniGraffle. (None were in either document.)
- The smallest document OmniGraffle will open.
- What the cap, join and dash codes look like, and anything else about pictures: both runs compared files only.
