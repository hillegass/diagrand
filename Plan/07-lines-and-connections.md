# 07 — Lines and connections

Connected lines are what make this a diagramming tool. A line that joins two
shapes stays joined when they move, and the set of connections defines the
diagram's structure: the outline, the automatic layout and the graph that the
CLI reports are all derived from it.

All of this is geometry with no user interface, so it lives in `diagrand-geom`
and is tested headlessly.

Built: aiming, routing of all four kinds, cutting at outlines, arrowheads and
label placement (`crates/diagrand-geom/src/lines.rs`). Not built: line hops,
connections to a group's members by the group's setting, and `settle`. The
router is held to the routes OmniGraffle saved; the scores and what was
learned from them are in
[research/reverse-oracle.md](research/reverse-oracle.md), which corrects this
file in three places: a line attached to a shape with magnets takes the
nearest one even when it names none; an arrowhead is stroked as well as
filled and sits back from the end of the line; and a label's position is
measured along the part of the line between its shapes.

## What a line stores

| Stored | Meaning |
|---|---|
| Points | Tail first, head last, with optional midpoints, in canvas coordinates |
| Routing | Straight, curved, orthogonal or Bezier |
| Tail and head connections | Each optionally attached to a graphic: at its centre, at a numbered magnet, or at a fraction along another line |
| Bezier control points | Offsets from the points |
| Orthogonal bar | Automatic, or a manual position for the middle segment |
| Stroke, arrowheads and their scale, hop style | Appearance |
| Connection rules | May other lines attach to it; may its ends attach; may dropped shapes become labels |

The tail is the source and the head is the destination. In the outline, the
shape at the tail is the parent of the shape at the head.

## From stored line to drawn path

```
points + connections
   │ 1. resolve ends      where does each end actually touch its shape?
   │ 2. route             straight / curved / orthogonal / Bezier
   │ 3. trim              cut back for arrowheads
   │ 4. hops              insert bridges where lines cross
   ▼
path + arrowhead outlines + label anchors
```

The result is derived data, cached per snapshot
([04-document-model.md](04-document-model.md)). OmniGraffle also saves a path
in the file as `LogicalPath`; we regenerate that on write.

The first reverse-oracle run
([research/reverse-oracle.md](research/reverse-oracle.md)) corrected two
things this file had assumed:

- **The stored end of an attached line is where it is aimed**, not where it is seen to stop: the centre of the shape, or the magnet. That is so for orthogonal lines too, though their routes begin on the outline. A line that Diagrand has aimed again is written with its route (`LogicalPath`): without one, OmniGraffle places the line's labels along a rough route of its own. OmniGraffle recomputes these on opening.
- **`LogicalPath` is the path before trimming.** For a straight line between two shapes it runs centre to centre. It is recomputed on opening and is not required. As a reference for routing it is exact for orthogonal and curved lines; the cut at the outline and the arrowhead has to be checked against pictures instead.

### 1. Resolving ends

| Connection | Where the end goes |
|---|---|
| To a specific magnet | The magnet's position; or, for a magnet beyond the shape's outline, where the way from the shape's middle to it crosses the outline. OmniGraffle writes "so many magnets to a side" as points a third again as far out as the frame, so this is the common case in real documents. *Confirmed, 2 December 2026, from a diagram of the owner's: `diagrand_geom::magnet_place`.* |
| To a shape with magnets, no magnet chosen | The magnet nearest the line's approach, which comes from where the other end is held: its magnet, if it names one, and otherwise the middle of what it is on. *Confirmed from the same diagram.* |
| To a shape without magnets | The line aims at the shape's centre and stops where it meets the outline |
| To a group | The group's frame, or a member, according to the group's setting |
| To another line | The point at the stored fraction of that line's length |
| Unattached | The stored point |

A line may be set to "route from object centres", which ignores magnets.

**Magnets** are stored relative to the shape: `{mx, my}` in the range −1 to 1,
placed at `centre + (mx · width/2, my · height/2)` in the shape's unrotated
frame, then rotated and flipped with the shape. Presets (compass points, each
vertex, N per side) generate these lists.

Clipping a line at an outline needs the intersection of a segment or curve
with a shape's path. Kurbo provides line-against-segment intersection, which
covers straight approaches; curved approaches are handled by subdividing the
curve.

### 2. Routing

| Routing | Path |
|---|---|
| Straight | Segments through the points |
| Curved | A smooth curve through all the points. The exact spline OmniGraffle uses must be matched; the oracle's route data gives the control points to compare against. |
| Bezier | Cubic segments with the stored control offsets |
| Orthogonal | Horizontal and vertical segments only; see below |

**Orthogonal routing** is the subtle one. A two-point orthogonal line in a file
expands to as many as seven segments when drawn. The route depends on which
side of each shape the line leaves from, on the position of the middle "bar"
(automatic or dragged by the user), and on the corner radius, which rounds the
bends.

The manual does not describe the algorithm. The plan is to recover it
empirically: the oracle exports the routed path for a grid of test cases (shape
positions in all eight relative directions, with and without magnets, with and
without a manual bar), and our router is written to reproduce them. OmniGraffle
does not route around obstacles automatically; the user moves the bar. That
keeps the compatibility problem bounded.

**Routing around obstacles** is an improvement Diagrand may add. It is a
separate, optional step: a command (and a per-line setting in the interface)
that finds a path avoiding other shapes and stores it as explicit midpoints on
the line. Because the result is ordinary stored points, OmniGraffle draws the
same route, and the basic router above stays an exact match for lines that do
not use the option. `diagrand check` already reports lines that pass through
shapes, and this is the fix it can offer.

### 3. Arrowheads and trimming

There are 30 named arrowheads. Each is an outline in points, with its tip at
the origin, plus three numbers: its length, how far the line is cut back so
that it does not show through the tip, and whether it is filled.

- Arrowheads scale with stroke width, and again by a per-end scale factor.
- The line is shortened at each end by the arrowhead's cut-back distance.
- The arrowhead is rotated to the line's tangent at the end.
- Filled heads use the stroke colour.

As with shapes, the arrowhead outlines are drawn for this project and keep
OmniGraffle's names; its outline data is not reused ([05-rendering.md](05-rendering.md)).
Most arrowheads are simple geometry (triangles, circles, squares, bars), so the
result is the same.

### 4. Line hops

Where two lines cross, one can draw a small bridge or leave a gap. There are
eleven styles besides "none": round, square, two-sided and three-sided, each
over or under, plus gap, bridge and ignore.

- Hops depend on stacking order. With an "over" style the upper line hops; with an "under" style the lower one does.
- Computing hops needs every crossing between lines on a canvas: a sweep over segments, restricted by the spatial index.
- A hop is local: only lines whose bounding boxes overlap a changed line are recomputed.

No sample document contains a hop, so its file encoding is still to be
discovered with the oracle.

## Labels

A label is an ordinary shape that refers to a line and carries:

| Property | Meaning |
|---|---|
| Position | Fraction along the line, from the tail |
| Offset | Distance perpendicular to the line, in points |
| Orientation | Horizontal, vertical, parallel, perpendicular, custom angle, or following the path |

The label's bounds are derived from the line's path every time it changes. A
label keeps its own text, fill and stroke; by default it has a white fill so
that the line appears to pass behind it. Any shape dropped on a line can become
its label.

## Keeping connections up to date

When a command moves or resizes shapes, the engine:

1. finds the lines connected to them through the canvas's connection index;
2. re-resolves their ends and re-routes them;
3. repositions their labels;
4. recomputes hops for lines near anything that moved;
5. grows or shrinks a flexible canvas.

This is one function, `settle`, run at the end of every command. It is the
reason commands report "re-routed 3 lines" among their effects
([14-cli-for-claude.md](14-cli-for-claude.md)).

During a drag in the GUI the same function runs on a temporary copy, so
connected lines follow the shape live.

## The diagram as a graph

`diagrand-geom` exposes the connections of a canvas as a graph:

- nodes are shapes, groups and tables that have connections, or optionally all of them;
- edges are lines with both ends attached, with direction from tail to head;
- lines attached at one end only are reported as dangling;
- line-to-line connections are kept as a separate edge kind.

Everything structural is built on this one view:

| Consumer | Uses |
|---|---|
| Outline tab | A spanning tree, chosen by stable rules where the graph is not a tree (several parents, cycles) |
| Automatic layout | Nodes, edges and rank constraints ([12-automatic-layout.md](12-automatic-layout.md)) |
| Select connected, ancestors, descendants | Traversals |
| Diagram tool and outlining commands | Add child, sibling, parent |
| `diagrand graph`, `describe`, `check` | Components, roots, leaves, cycles, unconnected nodes |
| DOT and outline export | Nodes and edges |

OmniGraffle says only that its outline "tries its best" on graphs that are not
trees. Our rules are fixed and documented: the first incoming edge in stacking
order chooses the parent; a back edge that would close a cycle is shown as a
reference, not a child.

## Tests

- Magnet positions and end resolution against the 1,056 connections in the corpus.
- Routed paths against the `LogicalPath` saved in corpus files. Those were computed by OmniGraffle itself, so about 970 reference routes exist before the oracle is even run. Most are in Omni's bundled documents, so this test runs where the application is installed.
- Orthogonal routing against the oracle's grid of cases.
- Property tests: moving a shape and moving it back restores every route exactly.
