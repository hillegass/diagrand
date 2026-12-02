# 09 — The canvas widget and the tools

The canvas is one custom Masonry widget. It is the largest single piece of GUI
code, and the part where the feel of the application is decided.

## What is built

Editing in the window has begun (1 December 2026). Each open document is a
`Session` of the engine's, changed by the commands the command-line tool
issues, so that what a drag does and what `diagrand move` does are one thing.

- **Hit testing** is in the engine (`diagrand_engine::hit`), against what is drawn: a filled shape by its outline, an unfilled one by its edge, a line by its route and arrowheads, a turned shape as it is turned, a group as one. Locked graphics and layers are passed over. `diagrand at FILE X,Y` asks it from the command line.
- **The tools** (`crates/diagrand-app/src/tool/`, one file to a tool; the selection tool is `select.rs` there) are plain logic with no toolkit types, as planned: pointer down, drag and up go in, in canvas coordinates; what a press would come to if it ended now (`trying`) and what it did come to (`up`) come out, as a `Gesture`: a selection, a move, a resize, a point of a line moved. Its tests feed it events.
  - **A drag from a place where there is nothing draws a box, and whatever the box touches is selected** as the box goes (`diagrand_engine::hit::touched`): it need not hold a thing whole (the owner's rule, 1 December 2026). It is tried against what is drawn, as a point is, so the corner of a circle's own box does not count, nor a place beside a slanting line. A group counts as one and a label as itself, and nothing that is locked is chosen. With Shift, what was selected before is kept. The box changes nothing in the document.
  - A click selects; with Shift, or with Command (Control on Linux), it adds; a click on nothing deselects. Shift-click on something already selected takes it out of the selection when the pointer is let go without a drag. A group is chosen whole.
  - **A label is selected as itself, and dragged, slides along its line**: it goes to the place on the line nearest the pointer, to the nearest hundredth of the way along (`label.position`), and stops at the ends. It has a box and no handles. Selected with other things, it stays put while they are dragged, since it goes where its line goes; deleted, it goes alone.
  - A drag on something selected moves everything selected, by whole points, once the pointer has gone a few pixels. **With Shift the move is straight across or straight down**, whichever the pointer has gone farther.
  - **Several things selected have eight handles on the box that holds them all**, which is drawn thinly; dragging one stretches them together, each moved and scaled by where it is in the box (`Command::Stretch`), the lines among them by their free ends and the points they pass through. Labels are not counted. Shift on a corner keeps the box in proportion, and the edges snap to the grid, as for one shape.
  - One upright shape or group selected has eight handles; dragging one moves the edges it is on, and no edge passes the one opposite. **With Shift a corner keeps the shape in proportion**, about the corner opposite.
  - **A selected line is drawn over along its path, with no box.** The points of the one line selected have small squares: the points it passes through, and its two ends, an attached end where the line meets its shape. Dragging a point on the way moves it (`Command::MoveLinePoint`). **Dragging an end over a shape, a group or a table attaches it there, and dragging it to where there is none lets it go** (`Command::SetLineEnd`); the shape it would join is marked while the pointer is over it. It is not attached to a label, to another line, or to what its other end is on; dragging the line anywhere else moves the whole line. **A double click on a line gives it a point there** (`Command::AddLinePoint`), which is how a line is made to bend, in OmniGraffle too: a straight line bends at the point once it is dragged, and an orthogonal line turns there, each stretch running level first and then upright. A point added on the middle part of an orthogonal line and dragged sideways moves that part.
  - **Where the canvas has things snap to its grid, what is dragged lands on it** (`GridInfo`'s `SnapsToGrid` and spacing): a move puts the top left corner of the graphic that was pointed at on the grid, a handle takes the edges it drags to the grid's lines and leaves the others, and a point of a line or an end let go goes to a crossing. A move kept straight by Shift does not shift the other way to find a line, and a shape kept in proportion is not snapped. Where the canvas does not snap, everything lands on whole points, as before.
  - **The shape tool** drags out the box of a new shape (`Command::AddShape`), of the outline chosen in the Tools menu: a rectangle, a rounded rectangle, a circle or a diamond. **The line tool** draws a line from where the pointer goes down to where it is let go (`Command::DrawLine`): an end that is on a shape, a group or a table is attached to it, and one that is not lies where it is. Both show what they are drawing as it is drawn, the same way a drag does. A tool draws once, unless it is kept (below): what it drew is selected and the selection tool is in hand again. The tools are in a Tools menu (`v`, `s` and `c` take them, as in OmniGraffle) and on buttons in the toolbar.
- **Words are typed in place.** A double click on a shape or a label, or one press with the text tool, lays an editor over its words, set in their font, size, colour and alignment as nearly as the toolkit's editor can be, with all of them selected so that typing replaces them. The picture is drawn without the words meanwhile, by the same trying that shows a drag. In the editor the pointer puts the caret, drags across words to select them, and selects a word at a double click, and what is typed next takes the place of what is selected: all of that is the toolkit's editor's own doing, once the canvas leaves alone the presses that are the editor's (the toolkit hands each one on to the canvas afterwards, as the editor's parent, and the canvas once took it for a press outside and ended the typing). Return starts a new line; Escape, a press anywhere else, or the keys going to another part of the window ends the typing, and the words become the shape's by one command (`set text`), one step to undo. With the text tool a press where there is nothing types new words that stand there alone (`Command::AddText`); with none typed, nothing is made. The editor is Masonry's `TextArea`, kept as a child of the canvas widget and put away when not in use; the canvas hears what is typed in it (`Widget::on_action`) and tells the window only when it is done. **While words are typed no key runs a command by itself** (`Win::typing`): the letters that take a tool, the key that deletes and the arrows would otherwise do so in the middle of a word, and on a Mac the system's menu bar takes such keys before the window sees them.
- **The canvas widget** passes pointer events to the tool and draws what it says over the picture, in pixels. The picture is moved by scrolling, by a drag with the space bar held, or by a drag with the middle button; a plain drag is always the tool's. (Until the box was built, a drag from nothing moved the picture.)
- **An arrow key moves what is selected** by a point, or by ten with Shift, each press a step to undo; labels stay on their lines. With nothing selected the arrows move the view, as before.
- **A drag is shown as it goes.** While something is dragged the widget tells the window what the drag would come to (`Report::Trying`). The window tries the command on a copy of the document and has the canvas drawn from that, so the shape itself, its text as it wraps, and the lines attached to it are all redrawn as the pointer moves. One drawing is in hand at a time: if the pointer moves faster than a canvas can be drawn, the next drawing is of wherever the drag has got to. The session is not touched until the pointer is let go, when the command is carried out once, as one step to undo.
- **The window** turns a gesture into a command on the session. A new picture of the same canvas leaves the view where it was. Undo and Redo step the session; Delete removes what is selected, **and the lines attached to it**; Save writes the document back to its file in the form it came in. The title says `edited` while the document differs from its file.
- **A window with changes not saved asks before it closes**: Save, Don't Save or Cancel, on a sheet in the window (`question_sheet`), as the export sheet is; it was the system's dialog through `rfd` until 2 December 2026, which on Linux needs zenity installed and without it could not be answered. Close (Ctrl+W) is in the menu bar in the window; on a Mac the system's Window menu has it. Told to save, it closes once the file is written, and stays open if that fails. **Quit asks about each such document in turn** and ends the program when none is left; a cancelled question calls the quitting off. On a Mac the Quit in the program's menu is Diagrand's own row and not the system's, which would end the program there and then.
- **Cut, Copy and Paste.** What is selected is copied off its canvas whole (`Session::copy`, a `Clip`): lines with their labels, a group with what is in it, and a line that was attached to something not copied with that end let go where it met it. Pasting puts it on the canvas showing, on the active layer, with new IDs and no names (`Command::Paste`), and selects it: what was cut goes back where it was, what was copied a step aside, and each pasting after that a step farther. Cut deletes as Delete does, attached lines and all. The clipboard is the program's, shared by its windows, so a thing can be pasted into another document; a shape's picture goes with it only within one document, since the picture is in the document's file. It is **not the system's clipboard**: nothing passes to or from OmniGraffle or any other program yet. While words are typed, Cut, Copy and Paste and their keys are the editor's, and do to the words what they would do to shapes.
- **New and Save As.** File ▸ New starts a document with one canvas, a page of 800 by 600 points, and nothing on it (`work::fresh`): in the window if it is empty, and otherwise in a window of its own. It has no file (`Loaded::path` is `None`) and is called Untitled until it is saved, when the system's dialog asks where (`Request::AskWhere`); Save As asks the same of any document, writes it there in the form it has, and the window is of that file from then on. A new document that is closed with changes and told to be saved asks where first, and closes only once it is written.
- **Text that did not wrap** (text with no box, as `add text` makes it) wraps to its new width once it is resized by a handle (`Command::ResizeByHand`).

Not built: everything else in this file. In particular:

- More of typing: text in several styles becomes text in one when it is typed over (as `set text` makes it); a shape does not grow as words are typed into it, and a turned shape is typed in upright; the editor breaks lines as the toolkit does, which is near to how they are drawn and not the same; magnifying ends the typing; a line is not given a label by typing on it; Undo and Redo wait until the typing is done, and Save writes the document without words still being typed. Smart guides (snapping to other shapes). Drilling into groups, rotating, choosing the magnet an end is attached at, the pen and the other tools, a tool kept in hand for several uses, a different pointer for each tool.
- The display list cached per object: the whole canvas is drawn again for each step of a drag, which is quick for a small document and will not be for a large one.
- A question when the system ends the program some other way than by its Quit: from the Dock, or at logging out. The toolkit does not pass that on.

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
- "Fit in window" and zoom presets are view state, saved per window. *Built:* fitting happens once, when a canvas is first shown, and after that only when it is asked for. Nothing else moves the view: not the drawing growing or shrinking as it is edited, not the window changing size, not the rulers being shown or hidden.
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
| Shift-click a tool | Active until another tool is chosen (the owner's wish, 2 December 2026) |
| Hold a tool's hot key | Active while held |
| Double-tap a hot key | Active until another tool is chosen |
| Hold Space | Hand tool while held |

The first three rows are built (2 December 2026): a well at the left of the
tools shows the icon of the tool in hand, and a kept tool's button stays
dark (`Win::tool_kept`, `Command::KeepTool`, the toolbar in `view.rs`). The
hot keys take a tool for one use; holding or tapping one twice is not built.

**When a kept tool is put down by choosing Select, everything it made while
it was kept is selected** (OmniGraffle's way, as the owner described it on
2 December 2026), so that all of it can be changed at once: "Darn it, I
meant to make those lines 3 points wide." Built on 2 December 2026
(`Win::kept_made`).

### A tool's current style

What OmniGraffle does, as the owner described it on 2 December 2026, with
a screenshot that is not kept:

- **Each drawing tool has a current style**, and what it makes is drawn in
  it. **It lasts**: a line is drawn in the style the last line was made
  with, whether or not the tool was kept in between. So for every tool.
  **What is remembered is the style a graphic was drawn with, not what it
  was changed to after**: a line drawn 1 point wide and then made 4 points
  wide leaves the tool drawing lines 1 point wide. Only what is set while
  the tool is in hand, or chosen from the panel below, changes the tool's
  style.
- **When a drawing tool is chosen, the inspector shows the line, shape or
  text not yet drawn**, and what is set there (a line's width, colour and
  so on) is the style the tool draws with. While the tool is kept, every
  new graphic it makes has it.
- **The well that shows the tool in hand opens a panel** hanging below it:
  "Current Style", the one the tool will draw with, and "Canvas Styles",
  each different style of the things that tool makes on the canvas, each
  with a small picture and a name (the shape and how it differs, its
  stroke's colour say). Choosing one makes it the current style.

**Built on 2 December 2026**, the panel too (below): each tool holds a template,
a graphic that is on no canvas (`crates/diagrand-app/src/templates.rs`);
the inspector, which sets properties by name on any graphic, is pointed at
it while a drawing tool is in hand, with no new rows; changing it is not an
undo step and does not mark the document edited; what the tool makes is
made by the engine's `Like`, which makes a graphic and gives it another's
style; and the command line has `--like OBJECT` on `add` and `connect`. The
panel hangs from the well as a layer of the window's own, as the export
sheet is, with no veil: its canvas styles are the window's own listing of
what the tool makes (`Templates::on_canvas`), each with a picture the
worker draws; colours are said by an everyday name (`palette::colour_name`). A shape tool's template keeps its words' font only for shapes
made with words, since the style is not given to words that are not there. Not yet known: with a drawing
tool in hand and something selected, which the inspector shows; and
whether a tool's style is kept with the document or only while the
program runs (a question for OmniGraffle, `17-roadmap.md`).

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
