# 09 — The canvas widget and the tools

The canvas is one custom Masonry widget. It is the largest single piece of GUI
code, and the part where the feel of the application is decided.

## Responsibilities

| The widget owns | The widget does not own |
|---|---|
| The camera: pan and zoom | The document. It holds a read-only snapshot. |
| Painting the canvas and the editing overlay | Undo. It submits commands. |
| Hit testing | Inspector state |
| The active tool's gesture state | Persistent selection. It reads it and proposes changes. |
| In-place text editing | |
| Cursor choice | |

Anything that changes while the pointer moves (a rubber band, a shape being
dragged, a hover highlight) is widget state and causes a repaint only. The
Xilem view tree is rebuilt once, when the gesture ends and a command is
submitted. This keeps a drag at display rate however large the document is.

## Layers of the picture

Painted back to front:

1. Canvas background: fill, background image, page breaks.
2. Grid, when it is set to draw behind objects.
3. The document's display list for the visible region ([05-rendering.md](05-rendering.md)).
4. Grid, when it is set to draw in front.
5. Ruler guides and magnets, when shown.
6. Editing overlay: selection boxes and handles, line end markers, vector points, smart guides, the rubber band, the text caret and selection, tool previews, the software cursor.

Layers 1 to 3 come from the same renderer as export. Layer 6 is drawn in
screen space so that handles stay the same size at every zoom level.

The display list for a canvas is cached per layer and per object, keyed by
snapshot identity. Moving one shape rebuilds one entry.

## Camera and coordinates

- The camera is an affine transform between canvas points and widget pixels.
- Three canvas size modes change the scrollable area: fixed, flexible (grows to fit content on enabled sides) and infinite.
- Scroll wheel and two-finger scroll pan. Control plus scroll, and pinch, zoom about the pointer.
- "Fit in window" and zoom presets are view state, saved per window.
- Rulers run along the top and the left of the canvas, and are painted by the canvas widget itself, since it owns the camera. *Built:* marks fall at round numbers of the canvas's unit (1, 2 or 5 times a power of ten), far enough apart to read at any magnification, with shorter marks between; the unit and scale come from the canvas (`1 in = 1 ft` numbers the ruler in feet, `RulerScale` in the model); the corner names the unit. A marker for the pointer and dragging guides out of a ruler are to do.

## Hit testing

Hit testing runs in canvas coordinates against real geometry, not bounding
boxes.

1. A spatial index returns candidates near the point, front to back.
2. Each candidate is tested against its outline: filled shapes by containment, lines and unfilled shapes by distance to the stroke, with a tolerance that is constant in screen pixels.
3. The "click through objects with no fill" preference decides whether an unfilled shape's interior counts.
4. Locked and hidden layers are skipped.

Handles, line end points, magnets and vector points are tested first, in screen
space, when their overlay is visible.

## Tools as state machines

Each tool is a small state machine fed with pointer and key events. It returns
overlay drawing, a cursor, and at the end of a gesture zero or more commands.
Tools are plain Rust with no toolkit types, so they are unit-tested by feeding
events and asserting on the commands produced.

Tool activation follows OmniGraffle's rules:

| Action | Result |
|---|---|
| Click a tool | Active for one use, then back to Selection |
| Double-click a tool | Active until another tool is chosen |
| Hold a tool's hot key | Active while held |
| Double-tap a hot key | Active until another tool is chosen |
| Hold Space | Hand tool while held |

A preference offers the two alternative policies (always sticky, always
one-shot).

### The tools

| Tool | Key | Behaviour to implement |
|---|---|---|
| Selection | `v` | Click, toggle-click and rubber-band selection; drill into groups by repeated clicks; move with constrain and copy modifiers; resize from eight handles with aspect and from-centre modifiers; rotate by holding the primary modifier over a handle; drag line ends, midpoints and orthogonal segments; double-click to edit text or add a line point. |
| Shape | `s` | Drag to create the current default shape; Shift for equal sides. |
| Line | `c` | Click source, optional midpoints, click destination; attaches to shapes and magnets with hover feedback; modifiers to constrain the angle or to prevent attaching. |
| Text | `t` | Click a shape to edit its label; click empty canvas for auto-width text; drag for fixed-width text; click a line to add a label. |
| Pen | `e` | Click for corner points, drag for curve points; Return or double-click to finish; Delete removes the last point. |
| Point Editor | `f` | Show and edit vector points and control handles; add and remove points; convert corners to curves. |
| Diagram | `d` | Click to add a child of the selected shape; modifiers add a sibling, a parent or an unconnected shape. |
| Style Brush | `w` | Click to absorb a style, click to apply it; a menu selects which style facets are carried. |
| Rubber Stamp | `r` | Click to load an object, click to place copies. |
| Magnet | `m` | Click to add a magnet, drag to move one, modifier-click to delete. |
| Zoom | `z` | Click to zoom in, modifier-click to zoom out, drag to zoom to a box. |
| Hand | Space | Drag to pan. |
| Action Browse | `b` | Click an object to run its action (later; see [01-scope-and-features.md](01-scope-and-features.md)). |
| Artboard | `a` | Draw an artboard on an artboard layer (later). |

Exact modifier keys, and the many small rules of each tool, are recorded in
section 8 of [research/manual-1-basics-tools.md](research/manual-1-basics-tools.md).
Where the manual is silent or contradicts itself, the real application decides,
and the answer is written into a test.

### Shared interaction services

Several tools need the same help, so it lives outside them:

- **Snapping**: to the grid, to ruler guides, and smart guides for alignment and equal spacing against nearby objects. One function takes a proposed rectangle and returns the snapped one plus the guide lines to draw.
- **Connection targeting**: given a point, the shape or magnet a line end would attach to, used for hover feedback and on drop.
- **Help tags**: the small readout of position, size or angle during a drag.
- **Auto-scroll**: when a drag nears the edge of the view.

## In-place text editing

Editing happens inside the canvas widget, at the text's true position, rotation
and zoom, using the editing engine in `diagrand-text` ([06-text.md](06-text.md)).

- The widget takes keyboard focus and declares that it accepts text input, which enables input methods.
- It reports the caret rectangle so that the input-method window appears in the right place.
- Typing, selection, composition and paste go to the editing engine. The shape re-lays-out live, including when its size depends on the text.
- Leaving the edit (Escape, clicking elsewhere, or Return or Tab according to preferences) submits one `SetText` command, so a whole edit is one undo step.
- While editing, undo and redo apply to the text; after the edit they apply to the document.

A first version can host Masonry's plain `TextArea` as a child widget, to get
editing with a single style early. It is replaced by the rich editor when that
is ready.

## Accessibility

The canvas reports itself as a canvas and adds one accessibility node per
visible object: its role, its text or name, its bounds, and for lines what they
connect. Keyboard navigation moves the selection through objects in reading
order and along connections. The same reading-order and relation functions
serve `diagrand describe` ([14-cli-for-claude.md](14-cli-for-claude.md)).

## Testing

- Tools: event sequences in, commands out, with no widget.
- Widget: Masonry's headless test harness drives pointer and key events and compares screenshots.
- Performance: a 10,000-object document must pan, zoom and drag one object at display rate; this is measured in CI as time per frame of display-list rebuild and replay.
