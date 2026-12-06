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

A second part was added on 5 December 2026, "From Lucidchart and draw.io":
what the two large diagramming tools of the day do that Diagrand might take,
proposals 12 to 35, each marked with what it would mean for OmniGraffle;
and 36, the matrix, which the owner designed the same day.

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

## From Lucidchart and draw.io

Added on 5 December 2026, at the owner's asking: "The two big diagramming
tools right now are lucidchart and draw.io. What should we copy from them …
Indicate which would make it impossible for OmniGraffle to read
Diagrand-created files." As above, **none of it is agreed**, and nothing
here is built until the owner says which. The numbers go on from 11.

**How it was done.** Each tool's own documentation was read page by page
(about 55 pages of Lucidchart's help center and 95 of draw.io's manual), and
what was found, about 150 things, each with the page it was read on, is kept
in [research/lucidchart-and-drawio.md](research/lucidchart-and-drawio.md).
That was then gone through against what Diagrand has, what the plan already
holds, and what an OmniGraffle file can carry. Nothing was tried in either
program, and the pages were read through a tool that gives a digest of a
page: a key or a menu's exact words may be a little off. A source is given
after each proposal as **L** and a number (Lucidchart's items, 1 to 80) or
**D** and a number (draw.io's, 1.1 to 11.5), as that file numbers them.

### What the two are, seen from here

- **Most of what is worth taking is a gesture, not a feature.** Both are
  built for making boxes and lines quickly: the next shape made from the
  last by one click, room opened in the middle of a diagram by one drag.
  Diagrand has the shapes and the lines and few of the shortcuts.
- **Both tie a diagram to what it was made from**, a few lines of text or a
  sheet of rows, so that it can be made again when that changes without
  losing what was done by hand. Diagrand's `build` makes a diagram once.
- **Neither has what Diagrand is strongest in.** The inventories found
  nothing in either like `check`, nothing like a brand kept as a file, and
  no command line that does to a document what the window does (draw.io's
  pages name one flag of its desktop program, for a layout, and the
  inventory found no more). Their answer to "let a model draw" is a chat in the program;
  Diagrand's is the tool and its skill.
- **Much of each is the cloud**: working at once, comments, sheets that
  refresh every half minute, a viewer served from their site. None of that
  is for a program that keeps a file on a disk.

### What each proposal means for OmniGraffle

| Mark | Meaning |
|---|---|
| **Same** | The file is what it would have been anyway: OmniGraffle sees ordinary shapes and lines, and the same picture. |
| **Kept** | Something of Diagrand's own goes in a `UserInfo`, which OmniGraffle keeps, shows among the object's data and does nothing with. The picture is the same there; the feature does not work there. |
| **Differs** | OmniGraffle opens the file, and the picture is not the same as Diagrand's. This breaks the owner's rule and needs the owner's decision. |
| **Cannot read** | OmniGraffle could not open what Diagrand made. |

**None of the proposals below, as written, is "Cannot read", and none is
"Differs".** Each was shaped to stay inside the rule. Several have another,
more obvious way of being built that would not; each says so where it
arises, and they are gathered at the end, under "What would make a file
OmniGraffle cannot read".

### Drawing faster

12. **Arrows on a shape that make the next one.** Point at a shape and an
    arrow shows at each of its four sides. A click on one makes a copy of
    the shape that way, a gap off, joined by a line; if a shape is there
    already, it joins the two. A drag from one draws a line; let go on
    nothing, it offers a few shapes to end on (or, by a setting, a copy of
    the one it came from). A flowchart is then made by clicking, with no
    tool taken up. Both tools have it and both lead with it. The engine has
    the parts (`add --right-of`, `connect`, `Together`); the work is in the
    canvas. *Medium. For OmniGraffle: Same.* (D 1.3 to 1.5; L 1 to 3.)

13. **The same from the keys, and the selection moved by keys.** Tab and
    Shift+Tab go from object to object; a key with an arrow selects the
    nearest object that way (`relations` already knows which that is);
    another with an arrow makes the joined copy of proposal 12. A diagram
    is then drawn without the mouse, which Diagrand cannot do now. *Small,
    after 12. Same.* (D 1.3, 7.5; L 80.)

14. **Make room.** *Struck out, 5 December 2026.* A drag, with a key
    held, across or down the canvas, that moves everything beyond where it
    began by as far as it goes. The owner asked why this is better than
    selecting what is too close and dragging it away, which is what a
    person does now; it is not, by enough to be worth a gesture of its own.
    And what was said here of the command line was wrong: one command
    makes room already, `diagrand move FILE 'all[y>=300]' --by 0,80`, a
    selector taking a number to compare. Nothing to build; a line in the
    skill would tell Claude so. (L "Make room"; D 7.6, 7.7.)

15. **A shape dropped on a line goes into it.** The line becomes two, each
    joined to the shape, the first keeping the label. With stencil pieces
    now tools in hand, a piece let go on a line would do it. OmniGraffle's
    own rule is that a shape dropped on a line becomes its label
    (`AllowLabelDrop`, which Diagrand keeps and does nothing with yet): the
    two programs would then behave differently at that gesture, though
    their files would not differ. *Small to medium. Same.* (D 1.4, 1.17;
    L 15, which its page does not confirm.)

    *Designed with the owner on 5 December 2026 ("I love the idea of 15"),
    and built the same night at the owner's word ("Build it."):
    `Command::Insert`, `diagrand insert`, and a piece put down on a line
    in the window (`Plan/notes/window.md`, "The stencil library").* A line from A to B with
    C put down on it becomes a line from A to C and "an identical line"
    from C to B: the first is the old line, with its ID, name and note,
    and the second a copy of it, so both have the old line's stroke, kind
    of route and both its ends' arrowheads. The ends at A and B keep their
    magnets; the new ends are joined to C as a whole. The points the line
    passed through before C stay with the first and those after it go to
    the second, and **a point inside C's enclosing rectangle is taken
    out** (the owner: "C will drag the line there"). **The label stays
    with the half it is on** (the owner: "Keep the label with the
    appropriate half"), not always the first as written above. **Only a
    piece of a stencil put down does it**, never a shape already on the
    canvas moved over a line (the owner: "It would be annoying if I were
    just moving a shape around and all the lines kept jumping to it"). C
    stays where it was put and nothing moves to make room; one step to
    undo; and a form on the command line, as every command of the
    engine's has. As built, three things more: the piece is put on the
    layer the line is on, not the active one; a label is as far along its
    half as it was along the whole line (the owner: "the 'Along' should
    stay the same", since kept where they were "labels will tend to get
    buried on C"), and goes to the first half if it was at the very place
    the piece is; and the line is not marked while the piece is over
    it, as was first meant, the piece being shown in the line with both
    lines joined to it, which says as much.

16. **Replace and swap.** A piece of a stencil dropped on a shape takes its
    place: the words, the lines joined to it and its middle stay, and the
    outline and the style are the piece's. (`set shape=` changes an outline
    already; this changes the whole thing.) And Arrange ▸ Swap, for two
    things selected, exchanges where they are, their lines following.
    *Small. Same.* (D 2.8, 2.9; L 19.) **The owner, 5 December 2026:
    "Replace and swap seems like a good idea"**; and a piece put down on a
    shape always replaces it, with no key to say otherwise, since whoever
    wants one shape on another can do without: "I can just drop the second
    one next to the first and then drag it on top." **Built the same day,
    at the owner's word** ("Implement it now"): the engine's `Replace` and
    `swap`, `diagrand replace` and `diagrand swap`, a piece put down on a
    shape in the window, and Arrange ▸ Swap (`Plan/notes/window.md`, "The
    stencil library"). **And the new thing takes up as much room as the old one did, in the
    piece's own proportions, and keeps the old one's turn**, growing only
    where its words would not fit: the owner's rule, after a piece put
    down at its own size wanted resizing at once, and one given the old
    box outright was out of shape.
    **Swap also hands each thing the other's lines** (6 December 2026,
    the owner: "The lines are not properly disconnected from A and
    reconnected with B"): every line runs where it ran, and the two
    change places in the order of a flow, which is what swapping is for.

17. **Guides for even spacing, and distances shown.** Diagrand's smart
    guides line a moved shape up with its neighbors. Both tools also show
    when the gap to one neighbor equals the gap to the next, and Lucidchart
    writes the distances beside the shape as it moves. `check` finds uneven
    gaps afterwards; this would keep them from being made. *Small to
    medium. Same.* (D 8.6; L "Feedback while moving".)

    *Built on 5 December 2026, late, at the owner's word, as the owner
    shaped it* (`Plan/notes/window.md`, under "Smart guides"): even gaps
    when a shape is moved and even sizes when one is resized, beside the
    edges and middles there were; "just faint blue lines with ends", and
    no distances; "Gentle pull -- just a few pixels"; a guide wins over
    the grid; View ▸ Smart Guides and View ▸ Snap to Grid, each with its
    tick; and a piece of a stencil in hand lined up as a moved shape is.
    Not remembered from one run to the next, the program keeping no
    preferences yet.

18. **Tidy.** One command that carries out every fix `check` has for near
    misses and uneven gaps among what is selected, as one step: what is
    nearly lined up is lined up, what is nearly evenly spaced is. Lucidchart
    has a "Tidy up" that snaps a selection to a grid near where it was;
    ours would be better, knowing what was meant. *Small: the fixes are
    written. Same.* (L 71.)

19. **Copy Style and Paste Style.** Two commands in the Edit menu, with
    keys: the style of what is selected is taken, and given to whatever is
    selected next. The engine has it (`styles::copy`, `Like`). The style
    tray is set aside and a style brush is on the roadmap; this is the part
    of both that costs an evening. *Small. Same.* (D 2.12; L 32, 33.)

20. **Select Similar.** Edit ▸ Select Similar selects everything on the
    canvas drawn as what is selected is drawn (`styles` already sorts a
    canvas so), to be restyled at once. And a field that takes a selector
    as the command line does (`line[stroke.color=#FF0000]`), so that what
    Claude can say, a person can. OmniGraffle's Selection tab, on the
    roadmap, is the fuller form. *Small. Same.* (L 79; D 4.2.)

### Structure

21. **Tags.** An object may have any number of short names beside its one
    layer: "database", "phase 2". A selector finds them (`tag(database)`),
    so the command line and Select Similar work by them; and the window can
    show only what has a tag, or hide it, as a way of looking and not as a
    change to the document. *Medium. For OmniGraffle: Kept* (the tags are
    in each object's `UserInfo`, where it shows them among the object's
    data). **Were what is hidden by a tag saved as hidden, it would be
    Differs**, OmniGraffle knowing nothing of tags; so it is not saved.
    (D 4.2; L 46.)

22. **Containers, by where things are.** A shape marked as a container
    carries with it whatever lies wholly inside it when it is moved, and a
    row of such shapes side by side is a set of swimlanes. Nothing says
    which things are in which container but where they are, so there is
    nothing to go stale. Both tools have containers, and both build
    swimlanes of them. *Medium. Kept* (the mark is one word in the shape's
    `UserInfo`; in OmniGraffle the container moves alone). **A container
    made a new kind of object in the file would be Cannot read, or would
    lose its contents there: see the end.** Made an OmniGraffle group, it
    would be read, and behave as a group there and here, which is not what
    a container is. (D 4.3; L 23 to 25.)

23. **Lists: boxes of rows that lines join to.** A class with its
    attributes, a table with its columns: a titled stack of rows, a key to
    add a row, rows dragged to another place, and a line joined to one row
    that stays with it. Both tools have it, and both make such boxes from a
    database's own description (SQL in draw.io, the result of a query in
    Lucidchart), which is most of an entity-relationship diagram drawn for
    nothing. OmniGraffle's tables are the form to keep them in. *Medium to
    large: editing tables is tier 4 now. Same, if OmniGraffle's tables do
    what is needed, which is to be asked of it.* (D 4.7, 6.7; L 14, 28, 67.)

### Data and looks

24. **Rules.** "What matches this selector is given these settings": every
    shape whose data says `status=late` is filled red, every line that
    joins nothing is dashed. A rule is kept with the document and carried
    out again whenever the document changes, as the brand's styles are
    given now; a button puts a key to the rules on the canvas. Diagrand has
    the selectors and the properties; what is new is keeping the rule.
    *Medium. Kept* (the rules are in the document's `UserInfo`; the shapes
    are saved as the rules left them, so OmniGraffle shows the same
    picture, and there a change to the data changes nothing). **draw.io
    leaves the shape's own style as it was and applies the rule only when
    drawing; done so here it would be Differs.** (D 5.5; L 35, 36.)

25. **Changing the brand restyles the document.** Today a document's brand
    says what the tools draw in; what is drawn already stays as it was.
    Lucidchart's themes restyle everything that was not styled by hand.
    Here: whatever has, exactly, a named style of the old brand is given
    the style of that name in the new one; the rest is left. And the same
    as a way of drawing without changing the file: `diagrand render --brand
    Dark`, for a page that has a dark form as well as a light one, which
    draw.io does by keeping two values to every color. *Small to medium.
    Same.* (L 31; D 8.2, 8.4.)

26. **A key.** `diagrand legend`, and a row in a menu: a small box on the
    canvas that shows each of the brand's styles in use with its name, and
    each rule of proposal 24 with what it means. Lucidchart's is built by
    hand; draw.io makes one from its rules. *Small. Same.* (L 62; D 5.5.)

27. **Every property in one list.** At the foot of the Object tab, a list
    of every property that what is selected has, by the name `set` takes,
    with a field to search it and to change each. The inspector's parts are
    laid out for the common things; this reaches the rest, and teaches the
    command line's names. It follows from the table of properties.
    *Small to medium. Same.* (D 2.10, 2.11.)

### From text and from data

28. **`build` that brings a diagram up to date.** Both tools can make a
    diagram again from what it was made from and keep what was done to it
    by hand: draw.io's CSV import updates the shapes it made before, found
    by a column that names them; its text diagrams keep their styles when
    the text changes; Lucidchart's charts ask whether to keep hand edits
    when their data is replaced. Here: `diagrand build graph.dot --update
    FILE` finds each node by its name, leaves it where it is and as it is
    styled, adds what is new beside what it is joined to, and takes away,
    or marks, what is gone. A diagram then follows a system as it changes.
    And rows as a second thing to build from (a row to a shape; columns for
    its words, its style by name in the brand, what it is inside, what it
    is joined to), which is how most people have what they want drawn.
    This is proposal 10 made larger. *Medium. Same* (a name is an ordinary
    name). (D 5.6, 6.3, 6.4, 6.6, 11.5; L 53 to 57, 64, 65.)

29. **The text kept with what it made.** What `build` read is kept with
    the canvas, and a row in a menu opens it to be changed and built again
    by proposal 28. draw.io and Lucidchart both do this for Mermaid and for
    their own small languages. *Small, after 28. Kept* (the text is in the
    canvas's `UserInfo`). (D 6.3, 6.4; L 68, 69.)

30. **Sequence diagrams from a few lines.** Who speaks to whom, in order:
    `Alice -> Bob: asks`, with notes and the usual blocks. Of all the
    diagrams people draw, this is the one whose every place follows from
    its text, and the one most tedious by hand; Lucidchart builds it from
    such lines and reopens them. It is a layout of its own beside the one
    Diagrand has. *Medium to large. Same.* (L 68; D 6.4.)

### What goes out

31. **A picture that is also the document.** A PNG or an SVG that carries
    the document inside it, in a place such files have for a note: it is a
    picture to every other program, and Diagrand opens it to be edited.
    The picture in a README is then its own source and cannot fall behind
    it, and `diagrand render` could bring one up to date in place. draw.io
    is much used this way. *Small to medium. For OmniGraffle: Same while
    the `.graffle` is what is kept; **Cannot read** for a person who keeps
    only the picture*, which OmniGraffle would take for a picture.
    `diagrand` would give the `.graffle` back from it. (D 9.3, 10.4.)

32. **Layers as steps.** A PDF with a page to each step of a diagram being
    built up: the back layer, then with the next, and so on, or only the
    layers a list names. A diagram is drawn once and shown in a talk a
    piece at a time. Lucidchart can put a layer to a page with the base
    repeated. *Small: the layers and a PDF of many pages are there. Same.*
    (L 45.)

33. **Words that survive being exported.** An equation in a PDF is drawn
    as outlines and cannot be found or copied; draw.io lays its source over
    it as words that do not show. An object's name and note could go into
    an SVG as its title and description, which is what a screen reader
    reads, and Lucidchart's PDF can be given a reading order. *Small.
    Same.* (D 3.5, 9.4; L "Accessible PDF".)

34. **Anonymize.** `diagrand anonymize FILE -o OUT`: every word, name,
    note and datum replaced by letters of the same kind and number, every
    picture by a gray one of its size, the drawing otherwise as it was. A
    document that shows a fault can then be sent to this project, or kept
    in its corpus, without what it says. draw.io has it for its own
    support. *Small. Same.* (D 10.7.)

35. **What changed, in the window.** A panel like Check's that lists what
    differs between the document as it is and as it was last saved, or
    another file, each with Show: `diagrand diff`, where a person will see
    it. Lucidchart compares two versions side by side with such a list.
    This goes with proposal 8. *Medium. Same.* (L "Revision history".)

### The matrix

36. **A matrix: a box with a grid of like shapes in it.** Not taken from
    either tool, though both have tables: thought over with the owner on
    5 December 2026, who turned proposal 12 down ("I don't think it is hard
    to diagram a flow. I'm more interested in grids of things") and
    designed this in its place. **Designed, and not built: it waits for the
    owner's word.**

    - **What it is.** A box of its own, with shapes laid out in rows and
      columns inside it. It has an x-gap and a y-gap between the shapes and
      an x-margin and a y-margin round them all, and "the fill is what you
      would see in that gap". Every shape in it is the same size.
    - **How one is made and grown.** Option-drag a corner of a shape: going
      across makes a row, down a column, diagonally a matrix, shown as it is
      dragged. On a matrix, Option-drag a corner adds or takes away rows and
      columns; a plain drag of a handle stretches the matrix, the shapes
      stretching to fit while the gaps and margins stay as set. The copies
      are not joined by lines (the owner: "No, don't chain them").
    - **The exemplar.** "The upper left member of the matrix is the
      'exemplar'. All new rows and columns are copies of it", its words
      included, which the owner accepted.
    - **A shape in a matrix has no geometry of its own**: "we disable
      editing the geometry on the individual shapes. You change those by
      moving or stretching the matrix as a whole." It cannot be moved,
      resized, turned or deleted by itself. Its fill, stroke, shadow, image
      and words can be changed singly, and one that is not wanted is made
      to show nothing ("A single shape be made transparent (both stroke and
      fill). So the user can get what they want from that").
    - **In the inspector.** With the matrix selected: Fill, Stroke, Shadow
      and Image are its ground's; Geometry and Alignment are the matrix's;
      Font and Text Position set every shape inside, so that new ones,
      being copies of the exemplar, follow (the owner: "I don't want
      writing on the matrix, but I might use those to set the default text
      attributes of the shapes inside"); and a part of its own has columns,
      rows, the two gaps and the two margins. A second click on a shape
      inside selects that shape, as in any group.
    - **In the file.** An ordinary OmniGraffle group: its backmost member a
      plain shape, the ground, then the shapes of the grid in order, the
      first the exemplar. That it is a matrix, its columns and rows, and the
      gaps and margins are words in the group's `UserInfo` ("For now", the
      owner). On reading, they are checked against the shapes that are
      there; where they do not agree it is a plain group, and nothing is
      lost. It is not OmniGraffle's table, which has no ground and no
      margins (in every table of its own documents nothing of the table
      itself is drawn).
    - **What follows from that elsewhere.** `check`'s `invisible` must pass
      over a shape in a matrix that shows nothing, which is there on
      purpose, and its fix, to delete it, cannot be offered. The command
      line makes one and sets its six numbers as properties. Tables, which
      OmniGraffle has and Diagrand reads, stay as they are.

    *Medium to large: a kind of thing the engine does not have, a gesture
    on the canvas, a part of the inspector, the command line. For
    OmniGraffle: **Kept**. It opens as a group and looks the same; it moves
    as one thing there; rows cannot be added there, and the gaps mean
    nothing to it.*

### What they confirm that the plan already has

Nothing new to decide; each is worth a line because two large tools came to
the same thing.

- **Lines that go round shapes** (`20`, section 2): draw.io has it as a
  setting of each line, worked out again whenever a shape moves, and turned
  off for a line the moment a person bends it by hand. That last rule is
  the one to take. (D 1.8.)
- **Labels that keep clear of their lines** (`20`, section 2): draw.io puts
  a label just above a level stretch of line and in a gap on an upright
  one, away from bends and arrowheads. (D 1.14.)
- **Find a command** (proposal 5): draw.io has one field that finds shapes
  in its libraries, words in the diagram, pages and commands, and runs the
  command on what is selected; `/` takes the keys to it. Ours should find
  stencil pieces too, now that there are stencils. (D 7.1.)
- **Equations among words** (proposal 9): draw.io sets mathematics between
  marks in any label; Lucidchart has an equation as a shape of its own with
  a panel and a preview, as Diagrand has. (D 3.5; L 40.)
- **Line hops** (the roadmap): both let the document say which of two
  crossing lines hops, and in what shape (an arc, a gap, a square). (D 1.10;
  L 9.)
- **Data variables** (the roadmap): draw.io's `%name%` in a label is looked
  for on the shape, then on what holds it, then on the page, then on the
  file. That order is worth having when OmniGraffle's variables are built.
  (D 3.6 to 3.8.)
- **Mermaid** (the roadmap): both read it. Both also keep it as a thing
  apart that is changed only through its text, which proposal 28 would
  better.

### Looked at and not worth copying

- **A chat with a model inside the program** (both). The command line and
  its skill are Diagrand's form of it, and serve any model. draw.io also
  publishes rules for a model writing its files and a server that takes a
  diagram as text; Diagrand's skill is the first of those, and the second
  could be offered if anyone asks.
- **Things a document does when it is pressed**: draw.io's chains of
  actions and its plugins, Lucidchart's actions. A document is data. Going
  to another canvas or showing a layer runs nothing, and OmniGraffle's own
  files have such jumps; showing a document as a talk, obeying only those,
  could be looked at one day. It is not proposed here.
- **Words kept as HTML** (draw.io). See the end.
- **Styles as a line of text to edit** (draw.io's `key=value;` string).
  Proposal 27 gives what is good in it.
- **A drawing in the address of a web page, a viewer served from a site,
  dashes that run along a line, five looks for the editor, shapes that
  wobble as if drawn by hand** (OmniGraffle has its own freehand stroke,
  which is in the plan), **timelines, cards, boards of sticky notes,
  gauges.** Either the web's, or another kind of program's.
- **Sheets that refresh themselves and formulas in shapes** (Lucidchart).
  Proposals 24 and 28 are the part of it that a file on a disk can have.

### What would make a file OmniGraffle cannot read

The owner asked for this to be said outright. **Nothing proposed above does
it as written**, but each of these is a way one of them, or something else
either tool does, could be built, and would:

1. **A form of file of Diagrand's own** to keep a document in: draw.io's is
   XML made to be read, and `20`, section 5, has "a text form … that can be
   kept in version control and merged". As a thing exported beside the
   `.graffle` it is harmless. As what Diagrand saves, OmniGraffle cannot
   read it at all.
2. **The picture as the only copy** (proposal 31): OmniGraffle sees a
   picture.
3. **A new kind of object in the file**: a container that holds its
   contents (22), a lane, a list (23) not made of OmniGraffle's tables, a
   tie that bundles lines. What OmniGraffle does with a graphic whose class
   it does not know has never been tried; at best it drops it, with
   whatever is in it. **This is a question saved up for it** (the roadmap,
   "Saved up for OmniGraffle"), and until it is answered such a thing is to
   be counted as Cannot read.
4. **Words kept as HTML or as Markdown** and not as OmniGraffle's own rich
   text (draw.io's labels are HTML): OmniGraffle would show the marks, or
   nothing. Lucidchart's `*bold*` is only a way of typing, and would be
   harmless as that.
5. **A key of Diagrand's own anywhere but in a `UserInfo`.** This one does
   not stop OmniGraffle reading the file: it drops the key when it saves,
   and what it stood for is lost without a word. Every "Kept" above depends
   on going in a `UserInfo`.

And three that OmniGraffle would read and show wrongly (**Differs**), which
the owner's rule forbids as much:

6. **Looks worked out when drawing and not saved in the shape**: rules that
   leave the shape's own style alone (24, as draw.io does it), a style kept
   only as its name, two values to a color for light and dark (25, as
   draw.io does it).
7. **What is hidden by a tag saved as hidden** (21).
8. **Mathematics drawn inside a line of words** (proposal 9) is in this
   class already: OmniGraffle shows the words as typed, dollar signs and
   all, as it shows an equation shape's now.

### If only a few of these

As first written this named 12, 14, 28, 16 and 31. The owner has since
turned down 12 (drawing a flow is not hard; grids of things are what is
wanted, which became 36, the matrix) and shown 14 to be worth nothing. What
is left, in the order I would take them:

- **36, the matrix**, which is the owner's own and is designed.
- **28, a `build` that updates**, where Diagrand's own strengths (a layout
  that is the same every time, names, a command line) meet what both tools
  are reaching for: a diagram that follows the thing it shows.
- **16, replace and swap**, which is small, and makes the stencils built
  this week worth more.
- **31, the picture that is the document**, for the place Diagrand will be
  met first, a repository with a README.
- **24 (rules) with 21 (tags)**, which together are most of what
  Lucidchart sells as "data", and can be had without leaving the file
  OmniGraffle reads.

