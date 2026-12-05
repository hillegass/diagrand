# What OmniGraffle has confirmed

What OmniGraffle has been seen to do with documents, in short, and how more is learned from it. The full account, run by run, is `Plan/research/reverse-oracle.md`. Read this before changing how the model reads or writes, how lines and labels are placed, or anything that is there only so that OmniGraffle will keep a document.

These notes were a section of `CLAUDE.md` until 4 December 2026, when that file was cut down to what every session needs. They are kept as they were written. Add to them the day a thing is learned.

## What OmniGraffle has confirmed

Full account in `Plan/research/reverse-oracle.md`. The essentials:

- It opens a document with very few keys and supplies the rest. `LogicalPath`, label bounds and the stored end points of attached lines are all recomputed on opening.
- **The stored end of an attached line is where it is aimed:** the centre of the shape, or the magnet, whatever the kind of line. (An orthogonal line's *route* begins on the outline; its stored end does not. These notes once said otherwise, without evidence, and `moved2.graffle` showed it wrong.)
- **OmniGraffle keeps what `diagrand move` and `resize` write:** every shape, line and straight-line label of `corpus/probes/moved2.graffle` is where Diagrand put it. But given a line with no `LogicalPath`, OmniGraffle makes a rough route on opening, places the line's labels along it, and routes the line properly only when it draws it, so an orthogonal line's label ends up off the line. Given the route, it believes it and the label stays (`moved-routed2.graffle`). So **every line Diagrand aims again is written with its route**.
- **OmniGraffle keeps what the arranging commands write** (`corpus/probes/arranged2.graffle`): a group, a copy, a free line, a new order front to back, and text with no box at the size Diagrand measured for it, which it does not resize. It takes the `Layer` key off the members of a group, and so does Diagrand's writer now (`Graphic::write`).
- **OmniGraffle opens a document Diagrand made from nothing** (`diagrand new`, four keys at the root; `corpus/probes/scratch2.graffle`) and keeps every graphic. It saved that one as a zip archive, where flat documents that say `FileType` `flat` had come back flat, so `new` writes the key.
- **A label must be as big as its words and its padding**: ten points more than the words each way. OmniGraffle sets the text inside the padding, and drew the words of a label made only as tall as its words five points low. (`create::text_size`. `check` judges a bare label by its words alone.)
- **A line is bent by giving it a point and moving the point**, in OmniGraffle as here: the bends the router gives an orthogonal line cannot be dragged there. An orthogonal line with points of its own runs level then upright between each two, from the middle of each shape (not from its side, as one with no points does), and is cut at the outlines (`corpus/probes/bar1.graffle`, `bar2.graffle`).
- OmniGraffle may write the name of the person using it as a document's `Modifier`. Look for it before committing a copy it saved, as the "Git" section says; `bar1` and `bar2` had it.
- **A magnet beyond its shape's outline is met at the outline**, where the way from the middle of the shape to the magnet crosses it (`diagrand_geom::magnet_place`). **A magnet's coordinates are counted from the middle of its shape with the shape's whole width and height as 1, so the frame is at a half** (settled on 4 December 2026 by `corpus/probes/byhand3.graffle`: the owner put a magnet inside a rectangle in OmniGraffle and drew a line to it, and its end is stored exactly there; until then Diagrand took the frame to be at 1, which nothing had shown wrong, every magnet seen being on the frame or beyond). OmniGraffle gives a shape "so many magnets to a side" as points well beyond its frame (at 4/3, where the frame is at a half), so such magnets are common in real documents, though none of our probes had one. The owner found it on 2 December 2026: a line re-aimed after a move ran to the magnet itself, out in the open, and stopped short of the shape. And a line's end that names no magnet takes the one nearest the line **from where the other end is held**, its magnet if it names one, not from the middle of the other shape. Both are from a diagram of the owner's that OmniGraffle saved, whose stored ends ours now match to a hundredth of a point; its numbers are in the test `a_magnet_beyond_the_outline_is_met_at_the_outline`. Use `magnet_place` wherever a line or a listing wants a magnet's place; `magnet_point` is only what the file states.
- **OmniGraffle opens a flowchart drawn in Diagrand's window and keeps all of it** (the flowchart test, 4 December 2026: `corpus/features/flowchart.graffle`, drawn on Linux, and `flowchart2.graffle` and `flowchart2.png`, OmniGraffle's): every shape, line, route and label where it was drawn, and its picture ours but for the font. Bold written as `\b` over a plain font it reads as bold, and writes back as the bold font.
  - **But a canvas written as without edges (`CanvasSizingMode` 2) with a size and nothing more came back fixed and a point across**; its own such canvases all state `CanvasDimensionsOrigin` and a background with its bounds. `corpus/probes/canvases.graffle` asked which is needed, and `canvases2.graffle` answered that neither is enough: all five canvases of mode 2 came back fixed, a point across wherever a size was stated, with an origin and a background or without, while the fixed and flexible ones were kept at 800 by 600. So **Diagrand does not yet know how OmniGraffle writes a canvas without edges**, though its Canvas inspector offers Fixed, Flexible and Infinite; **The owner then made one of each kind by hand** (`corpus/probes/sizing.graffle`): mode 2 is Infinite, and a canvas that grows, flexible or without edges, states `AutoAdjust` 15 and, as its `CanvasSize` and `CanvasDimensionsOrigin`, the extent of what is on it; a fixed canvas sized in printer's pages states no size, only `HPages`, and Diagrand reads none for it. `corpus/probes/edgeless.graffle` asked which of those a canvas of mode 2 needs, and `edgeless2` answered: **`AutoAdjust` 15, and nothing else**. So **a canvas says which ways it may grow** (`Canvas::grows`, OmniGraffle's `AutoAdjust`, a bit for each way), and **its sizing is set by `Canvas::set_sizing`, never by assigning `sizing`**, which gives a flexible canvas or one without edges every way and a fixed one none; a document Diagrand made without edges before 4 December 2026 lacks the key until its sizing is set again.
  - **All three of that day's changes were then sent through OmniGraffle as Diagrand writes them, and kept** (`corpus/probes/written.graffle` and `written2`): a magnet inside a shape with a line on it, a label's angle to its line, and a canvas without edges. A document made by hand in OmniGraffle has the owner's name as `Creator` and `Modifier` and a bookmark under the owner's home folder as each canvas's `OutlineStyleURL`: take them out before it is kept, as was done for `sizing.graffle`.
- `LogicalPath` is the path *before* trimming at outlines and arrowheads.
- It never writes a value equal to the default. The defaults, all confirmed: fill white; stroke black, width 1, cap 1, join 1; shadow draws, black at alpha 0.5, offset {0, 2}, blur 3; text padding 5 each way, centred, middle; font Helvetica Neue at 16; a label with no `Position` sits at the tail (0).
- A default is recognised only in one spelling (black as sRGB, not as a grey).
- A flat document keeps its preview in the plist under the root key `!Preview`.
- Numbers in geometry strings are written as C's `%.17g` (`geometry::format_number`).
- `Star` is an old shape name; write `AdjustableStar`.
- **A paragraph that states no alignment is set at the left**, though the shape's `Align` is at its default, centre; and OmniGraffle writes a paragraph set left as stating nothing (`corpus/features/styled2.graffle`, 2 December 2026). It keeps every style of a text of several styles. **It reads a text as `write_attributed` writes it**, each run in a group of its own, and keeps every style (`corpus/probes/styled-set2.graffle`).

## Learning more from OmniGraffle

The owner runs OmniGraffle by hand: I write a document, they open it and save
it under another name beside the original, and I compare the two. It cannot
be done for them: their copy is the Standard edition, and AppleScript is
refused ("Scripting OmniGraffle is a Pro feature", tried 1 December 2026 at
the owner's invitation). Do not drive its menus and dialogs with keystrokes
without asking.

The method that worked: because defaults are never written, a *probe*
document states candidate values, one per named shape, and whatever is missing
from the saved copy was a default. Probes go in `corpus/probes/` with their
saved copies, written by `corpus/make_fixtures.py`. Keep each pair and make it
a test (`crates/diagrand-engine/tests/reverse_oracle.rs`).

`flow2.graffle` is OmniGraffle's save of `flow.graffle`. If the function that
writes `flow.graffle` changes, the pair must be made again by hand; a test
fails until it is.

**Its own stencils, read in place on 5 December 2026** (`…/Resources/en.lproj/InternalStencils`, seventeen in six folders, the folders being its categories): every one is a package; a stencil's canvases are its sections; **headings and the words beside pieces are on a layer marked not to print**, named "Annotations" or "Labels", and are no stencils (`Plan/notes/window.md`, "The stencil library"); most pieces are groups, and many have no name; the package holds a `.strings` file to a language, by which it says its names in that language; and one of them, `Recents.gstencil`, is the stencil its browser's Recents begins as. Nothing of them is copied or kept: the tests that read them say only what must hold of any stencil.
