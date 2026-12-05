# Where things stand

What is built, what has been seen by a person and what only by tests, and what is left undone on purpose. Read it before telling the owner that a thing works, and bring it up to date when work is finished.

These notes were a section of `CLAUDE.md` until 4 December 2026, when that file was cut down to what every session needs. They are kept as they were written. Add to them the day a thing is learned.

Tier 0 and tier 1 are built, and tier 2 is well under way: `diagrand add`
(shapes, text, lines), `connect`, `delete`, `move`, `resize`, `set`, `align`,
`distribute`, `order`, `group`, `ungroup`, `duplicate`, `layer`, `relayer`,
`canvas` and `apply`, on commands that settle lines and labels, with a table of 41 properties; and
`check` (22 checks, with fixes), `relations`, `sketch`, `show`, `styles` and
`diff`, which stand in for looking. As of 2 December 2026, on the Mac: 608 tests pass, clippy and
rustfmt are clean, and the workspace type-checks for Linux; that was the
last state on the Mac before the work moved. The same day on Linux,
after the first fixes there and kept tools: 611 tests pass and rustfmt is clean; at the end of that day, after the editor of styled words, pop-up lists and writing packages, 658. At the end of 3 December 2026, after brands, magnets, the Properties and Document tabs, labels turned, a line's points chosen and the tabs moved to the toolbar, 736, with clippy and rustfmt clean and the Mac type-checked from Linux; everything committed and pushed (`2f7b44a` and the notes after it). **On 4 December 2026 the owner was at the Mac again and every test was run there, those over OmniGraffle's own documents included**: two failed and were mended ("Pitfalls": a test of font families that did not allow for Arial Black, and a color component over 1 that the RTF writer did not give back), and 737 pass, clippy clean; the 80 documents pass through unchanged, the 3,537 texts of the corpus (261 of several styles) are written with all their styles, and the route and picture scores hold. OmniGraffle opened the flowchart drawn in the window and kept it ("What OmniGraffle has confirmed"). Three probes were written that day for OmniGraffle to answer, `corpus/probes/looks.graffle` and `turned.graffle` (both answered the same day, `looks2` and `turned2`), `canvases.graffle`, `dark.graffle` and `edgeless.graffle` (all answered), and the owner made `sizing.graffle` and `byhand.graffle` by hand; the tracked documents were cleaned of the owner's name ("Git"). At the end of 4 December 2026: 746 tests pass, clippy and rustfmt clean. That day `CLAUDE.md` was cut from 146 KB to 21 and the rest of it moved here, to `Plan/notes/`, word for word; a canvas's sizing was made private to the model (`Canvas::sizing()`, `set_sizing`); and the three places in `lines.rs` that found where a way out from a shape's middle crosses its outline became one (`leaves_at`) (`Plan/17-roadmap.md`, "Saved up for OmniGraffle"). **CI runs clippy with `-D warnings`, so a warning
fails it**: the `collapsible_match` in `color_picker.rs` that the newer
toolchain found on Linux failed every run from the first push there until
it was mended on 3 December 2026, and nobody saw, since the runs were not
looked at. **CI is put off until the application settles** (the owner's decision, 4 December 2026: "I'm not that interested in CI right now"): do not look at `gh run list` after pushing, do not report on its runs, and do not spend time mending it; GitHub starts none of its jobs meanwhile, the account's payments having failed, and that is not ours to chase. **On 4 December 2026 the owner had the workflow disabled on GitHub** ("I'm tired of getting emails from github"): `gh workflow disable CI`, so no run starts and no mail comes; `.github/workflows/ci.yml` is left as it is, and `gh workflow enable CI` turns it back on when the owner says. What stands in for it is run by hand before a push: every test, clippy with no warnings and rustfmt on the machine in use, and the type-check for the other machine ("Where the work is done"). What is left is the CLI's
allowance for `large_unopt_stack_frames`, a lint this toolchain no longer
knows, which says so and does not fail (`-D warnings` does not cover
`unknown_lints`). **From the afternoon of 3 December 2026 GitHub started no
CI jobs at all, the account's payments having failed**: until the owner
mends that, nothing pushed is checked on macOS. `new` makes a
document from nothing, and `skills/diagrand/SKILL.md` teaches the tool.
Editing in the window has begun: select by pointing or by a box, drag to
move, nudge by the arrow keys, resize by handles, draw shapes and lines,
type words in place, Delete, Undo, Redo and Save, and a question before changes are lost (`Plan/09-canvas-and-tools.md`, "What is built").

**At the end of 4 December 2026, on Linux** (32 commits that day, the last `49e4e7e`): 817 tests pass and 2 are ignored, clippy is clean but for the old unknown lint, rustfmt is clean, and the Mac type-checks from Linux. Everything is committed and pushed. Built that day on Linux, at the owner's word and mostly after what the owner found using the window: the sidebar as an outline of canvases, layers, groups and objects, with renaming in the rows, a context menu, search, and rows dragged to restack, move, copy, go into a group or take a layer to another canvas; the Object tab's Alignment; the Canvas tab's Units, Guides, Canvas Data (a note) and Background (a color, the brand's, or a picture); XML on the Export sheet and Save As writing zipped; the Arrange menu's flips, Lock, Align to Grid, Natural Size and Make Same Size; errors in a band of their own. **The owner used the window with a mouse all that day**, and each thing they found is a rule in `window.md` with its date; what was mended after their last look, and what was built after it, has been seen only in the pictures the tests paint. Of the last things built, the owner tried the error band and the dimmed Alignment buttons; not yet tried: search in the sidebar, dropping into a group, a layer dropped on another canvas, Escape during a drag, Units, Guides, Canvas Data, the canvas's background color and picture, and the XML export.

What nobody has yet seen or done, and so is not verified:

- The owner has used the menus and opened documents, and said the menus work well. Several documents at once, each in its own window: the owner opened a second on 1 December 2026 and it stayed empty until resized, which `host.rs` now mends (shown by the toolkit's log, not yet by eye). The owner then found that the menus did not follow the window in front (Undo did nothing after switching away and back); that is mended too and held by a test, and not yet seen by eye.
- **Editing in the window.** The owner tried the first version with a mouse on 1 December 2026 and asked for changes (Shift constraints, live redraw, lines highlighted with draggable points, deleting attached lines), which are built and tested without a screen. The owner tried those and said "Much better". Built since and tried by nobody with a mouse: sliding a label, the box that selects, the space bar and middle button moving the picture, the arrow keys nudging, the ends of lines dragged on and off shapes, snapping to the grid, the shape and line tools, Cut, Copy and Paste, the Arrange menu, the inspector with its fields and its color picker, and the question on quitting with changes unsaved. Ending the program from the Dock or by logging out does not ask. On Linux, the owner has closed windows with the ✕ and Ctrl+W and been asked about saving (2 December 2026); the answers were not each tried. The same day, on Linux, the owner used the text tool, typing words in place, and keeping a tool by a double click and by Shift, and said both work. A line is bent by double-clicking it to add a point and dragging the point.
  - **A point of a line between its ends is chosen by pressing it** (the owner's design, 3 December 2026; `Gesture::ChoosePoints`, `Open::points`, drawn filled, `Overlay::chosen`): Shift adds or takes out another, a point dragged is chosen, its ends are not chosen; the inspector then heads with "Line #5, point 2 of 4" and has a Point part first, X and Y with steppers (`point.x`, `point.y`, `Win::move_points`; Mixed over several) and Delete Point, the line's own parts below and its Geometry not offered; **Delete or Backspace takes the points chosen out and leaves the line** (`Win::delete_points`, the engine's `SetLineVia`, one step; the Edit menu and the menu of the second button say Delete Point); Escape, or choosing anything, lets go of them. A curved line's points are what shape its curve, and are chosen the same way; Bezier handles are not shown yet.
  - **A turned shape has its handles where its corners and sides now are, and is resized in its own frame** (the owner's request, 3 December 2026; `resizable` gives a `Frame`, `Overlay::handles_turn` draws by it): a drag is read as the shape sees it, and the shape is put where the handle across from the one dragged stays on the page. A turned group or table has none yet. Several things, some turned, have handles on the upright box round them all; stretched, a turned shape's middle follows the box and its own width and height scale by how much of each lies across and up (`Map::turned_rect`: each of its own sides as long as it is once stretched, so a turned shape moved, which is stretched by nothing, keeps its size; until 3 December 2026 the shares were added, and a turned shape grew at every move).
  - **A shape is not turned by hand** (the owner's decision, 3 December 2026: such handles confuse people): it is turned from the menu of the second button, the Arrange menu, and the inspector's Turn. Also tried by the owner that day on Linux, and changed after what they said: the panel of a tool's styles, the Format menu, Mixed, and the font family's pop-up list. Built on 3 December 2026 after what the owner found drawing a flowchart, and tried by nobody: Ctrl+V pasting, Make Same Width and Height, lines drawn a point at a time, the blue selection, labels typed on a line with the text tool, the inspector's Label part; and later that day, also untried: the color panel and the opacity sliders, the steppers, the narrower inspector with its names against their controls, the checkbox for the shadow, the + beside each canvas in the sidebar, and Escape on the export sheet and the question. Built after and tried by nobody: the outline's pop-up list and the inspector's other choices, the Canvas tab and the export sheet as pop-ups; and a package saved.
- **Everything built on 3 December 2026 after the color panel**, tried by nobody with a mouse except where said: brands (Light and Dark, the color panel's Brand pop-up, the tools in the brand's styles, Brand Style… in the inspector and the menus, Make Brand from Document, the new document's brand in the empty window and on File ▸ New's sheet, a window following its document's brand, fonts with fallbacks); magnets (View ▸ Magnets, line ends onto magnets, the Magnet tool, the Properties tab's Magnets); the Document tab; labels turned; a line's points chosen, moved and deleted; the line tool ending on a shape and going on elsewhere; the inspector's tabs in the toolbar; the Along slider. The owner did use and report on: kept tools selecting nothing, a turned shape growing when dragged, Dark's words going black, a drag grown slow (and said performance was good again); each was mended and the mending not yet seen by them.
- Exporting from the window.
- The window on a Linux desktop beyond opening, drawing and closing: the list in `Plan/15-platforms.md`, "Moving to Linux". It was opened on COSMIC only; GNOME and KDE are untried.
- What is still saved up for OmniGraffle (`Plan/17-roadmap.md`, "What to do next"): the keys of four of Document Data's lists (the owner could not find where OmniGraffle sets them), what its present build writes for the middles of the sides, packages. Magnets were settled that day ("What OmniGraffle has confirmed"). Shadows and a color with no named space were confirmed on 4 December 2026.

Small things left undone on purpose: submenus and context menus in the kit;
a marker on the rulers for the pointer; print; `cargo deny` in CI; PDF export
keeping wide-gamut colors; vector images other than PDF.

What comes next is in `Plan/17-roadmap.md`, "What to do next", settled with
the owner on 2 December 2026: open the window on Linux (Wayland); keep text
of several styles through an edit; the flowchart test (a person draws a
flowchart in the window, saves it, and OmniGraffle opens it looking the
same); a run of the evaluation tasks, which are built and wait for the
owner's word, since a run spends usage; then the window, as use directs; and
writing packages. *Later (4 December 2026): the first two are done, the window is the standing work, and the rest is in `CLAUDE.md`, "What comes next", and `Plan/23-what-diagrand-could-become.md`.* Layout, `build` from DOT, the four checks on that list and
writing packages are done. **A package is saved as a package** (`write_package`,
2 December 2026), by the window and the command line alike, with every file it
held; whether OmniGraffle opens one Diagrand wrote is not yet known.

**A text of several styles keeps them when its font, size, color or
alignment is set** (`properties::restyle`, `rtf_write::write_attributed`;
2 December 2026), **and when it is typed in**, since the window's editor
holds its styles (`rich.rs`). **Only `set text=` makes it one style**, and
says so. `diagrand style` styles some of an object's words. A text of one style is still written
by `write_plain`; the new writer, which puts each run in a group of its
own, OmniGraffle has read and kept (`corpus/probes/styled-set2.graffle`).
Run the corpus tests on the Mac before trusting it with OmniGraffle's own
documents: on Linux only `corpus/features/styled.graffle` has several
styles. Anything new that rewrites a text should go through `restyle`.

Xilem's `main` was still on winit 0.30.13 when looked at on 3 December 2026 (its `Cargo.toml`, read from GitHub). The system's clipboard waits for Xilem to move to winit 0.31
(`Plan/15-platforms.md`, "Clipboard"): do not build a Wayland clipboard layer
by hand.
