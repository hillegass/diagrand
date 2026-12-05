# What Diagrand could become

A proposal, written on the evening of 4 December 2026 at the owner's
invitation ("give you a chance to dream about this application"), after a
day spent building the window on Linux. **None of it is agreed.** Each item
is numbered so that it can be taken or struck out on its own; nothing here is
built until the owner says which. What is agreed moves into the plan's own
files, and this file says so beside the item.

What it does not repeat: `20-better-than-omnigraffle.md` (where Diagrand
already differs and what it could change), the offered list in `CLAUDE.md`,
and the roadmap's open questions for OmniGraffle.

## What the day showed

Three things stood out from a day of building what the owner asked for.

- **The engine is the strength.** Every change is a `Command` on a session,
  so undo, trying a change before giving it, the window, and the command line
  all came for nothing. The window's newest parts (dragging rows,
  alignment, a canvas's picture) were each an engine command first and a few
  lines of view after.
- **The command line falls behind without anyone noticing.** Today the
  engine gained `IntoGroup`, `LayerToCanvas`, `SetCanvasImage` and
  `BackgroundSizing`, and `diagrand` has none of them. Nothing failed to say
  so. Since the command line is how Claude works on a diagram, it is the
  half that matters most to keep whole.
- **Most of the window has been seen only in pictures the tests paint.** The
  owner's sentences found what tests could not (no feedback while dragging,
  a menu 26 points low, an error that widened the window). Anything that lets
  the owner try more in less time is worth more than any one feature.

## Proposals

Each says what it is, why, roughly how much work (small: an evening; medium:
a day; large: several days), and whether it touches what OmniGraffle sees.

### Keeping the two halves whole

1. **A test that every engine command can be reached from the command
   line.** An exhaustive `match` over the engine's `Command`, in the CLI's
   tests, naming the `diagrand` form for each, or saying why it belongs to
   the window alone (`ChooseLayer`, a drag being tried). A new command then
   fails to compile until someone decides. *Small. Nothing for OmniGraffle.*
   Then catch up the four commands above.

2. **The window says each change as a command.** Every step on the undo
   list already is an engine command; `diagrand` prints the same commands as
   words (`moved 1 object by (40,0)`). The window could show the last change
   as the line that would do it from the command line (`diagrand move FILE
   '#2' --by 40,0`), in the footer or an Edit ▸ Copy as Command. A person
   learns the tool by using the window, and a session in the window becomes a
   script Claude can read or replay. *Medium: the CLI reads each form, but
   writing a command back out as its line is new, and belongs in the engine
   so that both halves share it. Nothing for OmniGraffle.*

### Claude's half, in the window

3. **`check` in the window.** *Taken up on 4 December 2026, the owner's design: run from a menu item, a panel listing the findings with Show, Fix and Dismiss, dismissals kept for the session only. Built the same day: Arrange ▸ Check Diagram (`Plan/notes/window.md`).* The engine finds text too long for its shape,
   lines through shapes, labels over shapes, near misses, loose ends, low
   contrast and more, each with the command that mends it. Shown in the
   window as small marks on the canvas, with the mending command one click
   away and one step to undo, this is the thing OmniGraffle most plainly
   lacks, and the code is written. Off by default, under View. *Medium.
   Nothing for OmniGraffle.*

4. **A check against the brand.** Not strict, as brands are meant to be: a
   check that lists colors and fonts on the canvas that the document's brand
   does not have, with the nearest brand color as the fix. *Small, given 3.
   Nothing for OmniGraffle.*

### Working faster in the window

5. **Find a command.** Everything that can be done is a `Command` with a name
   in the menus, and `Win::offered` already says which can be done now. A
   field opened by a key (Ctrl+K), that finds commands by any word of their
   names, the brand's styles, canvases and objects by name, and runs the one
   chosen. It reaches the inspector's twenty-three parts without hunting for
   them. *Medium. Nothing for OmniGraffle.*

6. **Autosave and recovery**, moved up from tier 4. *Taken up and built, 4 December 2026, the owner's design: one copy to a document, in the program's own folder, offered back at launch (`Plan/notes/window.md`).* A copy of each document
   with changes, written beside the user's state every minute or so
   (`~/.local/state/diagrand/`), and offered back when the program next
   starts after it did not end cleanly. Nothing is written over the user's
   own file. Today a crash loses everything since the last save, and the
   window is new enough that crashes should be expected. *Medium. Nothing
   for OmniGraffle.*

### Feeling at home on Linux

7. **Pictures of documents in the file manager.** Plan/15 already lists a
   thumbnailer that calls `diagrand render`, with a `.desktop` file and the
   types for `.graffle`. On COSMIC and GNOME that makes a folder of diagrams
   show what is in each. Plan/19 says what to take care over (a thumbnailer
   reads files nobody chose to open: the size caps hold, and nothing is run).
   *Small to medium. Nothing for OmniGraffle.*

8. **`git diff` that says what changed in a diagram.** `diagrand diff` exists.
   Given as git's `textconv` or as a diff driver (two lines in
   `.gitattributes` and `.git/config`, which a `diagrand git-setup` could
   write when asked), a diagram kept in git shows its changes as words: added,
   moved, restyled. *Small. Nothing for OmniGraffle.* (Plan/20, section 5,
   asks for a text form to merge; this is the part of that worth having
   first.)

### The owner's own diagrams

9. **Equations where words are, not only as whole shapes.** Today a shape is
   all LaTeX or none. Mathematics in a diagram is often a few symbols in a
   sentence ("rate λ per second") or a line's label. Words between `$…$` in
   any text, set as an equation in the line of words, and labels on lines that
   are equations. *Large: the text layout must make room for a picture in a
   line. For OmniGraffle the words stay as typed, dollar signs and all, as an
   equation shape's words do now.*

10. **Diagrams from a little text.** The owner draws from mathematics and
    from structure. `build` already reads DOT. A small form of our own, a line
    to a shape or a connection (`A -> B: label`), with the brand's styles by
    name, that the window can paste in and the command line can read, would
    let a diagram be sketched in a minute and laid out by our engine. *Medium.
    Nothing for OmniGraffle; the result is an ordinary document.*

### Things to stop doing

11. **Fewer forms of file.** Flat files are now made only by export and by
    `new` (Save keeps one flat that came so). Packages are never written on Linux. If the owner is content that a
    document is a zipped file and nothing else when made by Diagrand, `new`
    could make zipped files too, and the writer for packages could be kept for
    reading only, written only to keep a package a package on the Mac.
    *Small. OmniGraffle reads zipped files, so nothing changes for it.* The
    question is whether flat files made by `new` are still wanted for reading
    as text; the XML export does that now.

## If only three

1, 3 and 6, in that order. The first keeps the command line whole, which is
what the project is for, and costs an evening. The third makes the engine's
best work visible in the window. The sixth is what a person who loses an
afternoon's diagram will wish had been done first.
