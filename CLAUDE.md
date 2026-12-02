# Diagrand: working notes

Diagrand is a clone of OmniGraffle 7 in Rust, built on the Linebender libraries
(Xilem), for Linux and macOS, with a command-line tool designed so that Claude
can read and build diagrams. The plan is in `Plan/` (start at
`Plan/README.md`); what OmniGraffle itself has taught us is in
`Plan/research/reverse-oracle.md`. This file is the short version of how to
work here.

`Plan/20-better-than-omnigraffle.md` is a running list the owner asked for:
where Diagrand could do better than OmniGraffle, and code that exists only to
imitate one of its quirks and could be deleted if the quirk were given up.
**Add to it as work goes on**: whenever OmniGraffle turns out to do something
oddly, or code is written only so that OmniGraffle will accept or reproduce
something, even if the note is no more than "this is messy and exists only
for that".

`Plan/21-suggestions-for-linebender.md` is a second running list the owner
asked for, on 2 December 2026: what Xilem, Masonry, Vello, Parley and their
neighbours have taught us that their authors might want to hear. **Add to it
the day a thing is met**: a fault worked round, something missing that had to
be built, a part of the interface that misled, and also what worked well.
Say which version it was seen at and where our code shows it. Nothing in it
has been checked against the projects' `main` or their issue trackers, and
nothing is sent to them without the owner saying so.

## Where the work is done

The project began on the owner's Mac, beside OmniGraffle. **From 2 December
2026 most of the work is done on Linux** (the owner's decision: enough is now
known of OmniGraffle). What follows from that, wherever this is being read:

- **On Linux the window has been opened, and little more.** On 2 December 2026 it came up on the owner's Linux machine (Pop!_OS 26.04, the COSMIC desktop, Wayland), drew its document, and "looks great", in the owner's words; several windows opened; closing by the title bar's ✕ and by Ctrl+W works, and so does the question about saving. Two faults were found that first day and mended: a window with changes could not be closed (the question needed a program, zenity, that was not installed), and Ctrl+W did nothing (there was no Close command). Everything else in `Plan/15-platforms.md`, "Moving to Linux", is still to be gone through by hand. Where these notes say a thing works in the window, they mean on the Mac unless they say otherwise. The three toolkit faults mended in `host.rs` were the Mac's.
- **OmniGraffle is on the Mac only.** Tests that read its bundled documents skip on Linux (the 80 documents passing through unchanged, its samples in other scripts, the route scores over its documents): before trusting a change to how the model reads or writes, or to the RTF reader, have them run on the Mac. A question for OmniGraffle is added to the list in `Plan/17-roadmap.md`, "What to do next", and asked when the owner is next at the Mac; a probe can be written on either machine.
- **Each machine can only type-check for the other**, if that. On Linux, leave macOS to CI. On the Mac, the note at the end of "The window" says how to check Linux.
- The scratch folder's stand-in for `pkg-config`, and the paths under `/Applications`, are the Mac's.

## Picking the work up on the Linux machine

Written on 2 December 2026, the day the owner moved the work. **This file and
`Plan/` are all a new session has**: the conversations on the Mac and the
notes Claude kept there for itself do not travel. Whatever is learned from
now on that the next session needs goes in here, the day it is learned.

What git does not carry, and so is not on the Linux machine unless the owner
copies it there by hand:

- `examples/` (ignored): the owner's screenshots of OmniGraffle (`Omnigraffle1.png` and `Omnigraffle2.png`, the main window with the Object and the Canvas inspectors; `OmnigraffleExport.png` and `PDFExport.png`, the export sheet's two panes; two pictures of the showcase document). What they showed is built or listed in `Plan/08-gui-shell-xilem.md`, "Looking like OmniGraffle"; ask the owner for them only if a question turns on one. `examples/showcase.graffle` is made again by the example ("Commands").
- `corpus/local/` (ignored): OmniGraffle's saved copies of `shapes2` and `arrows2` with its own pictures in them. The tests that want them pass without.
- `corpus/agent.graffle` and `corpus/features/imagetest.graffle` (untracked, the owner's own). The tests pass without them, and the "Git" section's care over `git add -A` matters only where they are.
- The scratch folder, with the stand-in for `pkg-config`: the Mac's, and not needed where Linux builds for itself.

The first things to do there, in order:

1. **Have what the build needs.** CI installs, on Ubuntu: `pkg-config libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev fonts-dejavu-core fonts-liberation` (`.github/workflows/ci.yml`). The same names served on Pop!_OS 26.04, where the fonts and `pkg-config` were there already and the four `-dev` packages had to be installed (the owner does that: `sudo` asks for a password).
2. **`cargo test --workspace` before anything else.** Done on 2 December 2026: every test passed at the first try on the owner's machine.
3. **`cargo run -p diagrand-app -- corpus/features/flow.graffle`**, and the owner looks. Done the same day (above). Give the window a copy of a document from the scratch folder, not the corpus's own, so that Save cannot write over it. `Plan/15-platforms.md`, "Moving to Linux", lists what is still to go through by hand.

How to work on the window there:

- **Claude cannot see the screen, and does not capture it.** The owner says what they see, or saves a screenshot where Claude can read it. The pictures the tests paint (`DIAGRAND_APP_DUMP`) are painted with no window system, so they look right even when the real window does not: they show what the program means to draw, not what a compositor does with it.
- **The toolkit writes a log** (`try_init_tracing`, called in `host.rs`). It was what showed the Mac's faults. A short one goes to the terminal, and a full one, at the level of every event, to a file in the system's temporary folder (`masonry-…-dense.log`; the first lines in the terminal name it). Start the program in the background with its output sent to a file, and both can be read without the owner pasting anything. **What other crates say through the `log` crate is not in it** (`rfd`, `wgpu`): which is why the failure to start zenity left no trace. A window on Linux has so far said two things worth knowing: "attempted to change inner_size attribute after window creation, this is not supported", from asking a window to take the size that suits its document (whether COSMIC then resized it is not known), and, after a window closes, a redraw and a `Destroyed` for a window that is gone, which are harmless.
- **The GPU.** The window draws with Vello on the GPU through wgpu (the toolkit's log says `backend="imaging_vello"`). The owner's machine has an Intel GPU and an NVIDIA one, and wgpu, left to itself, seemed to take the Intel (no process of ours was on the NVIDIA card); `WGPU_POWER_PREF=high` asks for the other. Nothing of ours chooses, and nothing need.
- **Before working round a fault, see whether the toolkit has mended it.** The pin is weeks old and its `main` moves. Two things to look up first: whether Xilem has moved to winit 0.31 (the system's clipboard waits on it, and it is said to bring pop-up windows of the system's own, which the pop-up menus the inspector wants would be better built on); and whether winit can be built without its `x11` feature through Xilem's own features (`Plan/15-platforms.md`, "Display servers").
- **A fault found and worked round goes in `Plan/21-suggestions-for-linebender.md` that day.**
- In this file, `sips`, `/Applications/OmniGraffle.app`, the stand-in `pkg-config` and `DIAGRAND_MENUS=window` are the Mac's. On Linux the menu bar in the window is the only one there is. A shell command copied from the Mac's habits may need changing (`sed -i` takes no empty argument on Linux).

## Working with the owner

What the sessions on the Mac learned of how the owner works, beyond the
decisions below:

- **The owner watches how much is spent.** Work economically: read the part of a file that is needed, do not send out helpers for what a search does, and never run the evaluation tasks or anything else that spends on a model without being told to.
- **"Commit and push" is said when it is wanted**, and nothing is committed before. When work is finished, say that it is not committed.
- **Asked to think a thing over before writing code, answer and stop.** The owner then says which way to go, usually in a few words ("Short form. Go ahead and implement it.").
- **The owner tries things in the window and says what was wrong in a sentence.** Each such sentence has been a rule since, and is written into "The window" with its date. Keep doing that.
- **Say plainly what has not been seen.** Nearly everything in the window is verified by tests that need no screen; the owner wants to know which things nobody has yet tried with a mouse.
- **The notes, the plan, comments and commit messages are in plain words**, in the manner of the rest of this file. Keep to it.
- The owner's name, address and home folder are private: they go in no document that is committed and to no outside service.

Offered to the owner and not yet asked for (do not build them unasked):
words on hovering over the inspector's colour squares; writing a key small
only where it is pressed by itself, and with a capital wherever a modifier is
held; Geometry higher up in the inspector than OmniGraffle has it.

## The name

The project was called diagrat until 1 December 2026, when the owner renamed
it. Write **Diagrand** where it is a name people read (prose, menus, window
titles) and **`diagrand`** where it is typed or is an identifier (the command,
crates, paths, the stem of environment variables).

Two things still carry the old name, on purpose:

- The test documents in `corpus/` say `Creator: diagrat`, and so does `corpus/make_fixtures.py`, so that the documents stay byte for byte as they are and the copies OmniGraffle saved of them still match. Leave them.
- The GitHub repository is still `diagrat` until the owner renames it. The remote's URL changes then; nothing else does.

## Decisions that are settled

These are the owner's decisions. Do not reopen them.

- Build the GUI on Xilem's `main` branch, at a pinned commit.
- OmniGraffle's shape and arrowhead outlines are **not** reused, and its bundled documents (stencils, templates, samples) are **never** copied into the repository, nor is anything derived from them (listings, pictures). Tests read them in place from `/Applications/OmniGraffle.app` and skip where it is not installed.
- MIT licence. The repository is private.
- Diagrand may be better than OmniGraffle where the two could differ, provided documents still pass between them unchanged in appearance.
- Text layout need not match OmniGraffle's exactly.
- Pictures need to be close to OmniGraffle's, not identical. Get the kind of thing, its place and its size right; do not chase the last pixel or the exact curve.
- A document is data. Nothing in one is ever executed (`Plan/19-security.md`).
- OmniGraffle the application is not inspected: no class dumps, no strings from its binaries (2 December 2026). What is known of it comes from the files it writes, its manual, and what it does with a document a person opens and saves.
- **On Linux, Diagrand is for Wayland. X11 is not supported** (2 December 2026). Nothing is built, tested or worked round for X11, and a fault that shows only there is not a fault to mend. The toolkit's windowing library can still speak X11, since we build it as it comes; whether to build it without is to be looked at on Linux (`Plan/15-platforms.md`, "Display servers").
- Graphviz is left out for now (2 December 2026): automatic layout is our own, and Diagrand starts no other program. Reading and writing DOT files is not Graphviz and stays in the plan. To be looked at again once our own engine can be judged on real diagrams.

## Layout

| Path | What it is |
|---|---|
| `crates/diagrand-format` | Plists and containers: zip, package, flat; XML, binary, gzip. Writes all but packages. Atomic saves. Size caps. |
| `crates/diagrand-model` | The typed document. `raw.rs` is the heart: read it before touching the model. |
| `crates/diagrand-text` | RTF to plain text or to attributed text (`rtf`, `attributed`), text in one style back to RTF (`rtf_write`), and layout with Parley into positioned glyphs (`layout`): in a rectangle, or line by line in whatever room a shape's outline leaves (`layout_in`). Symbols the named font lacks get a font that has them. `shape` says what room a shape's text has and what it is laid out with, for whoever draws it and whoever asks whether it fits. |
| `crates/diagrand-geom` | Geometry: `shapes` (every built-in outline, drawn by us), `arrows`, `lines` (aim, route, cut, arrowheads, labels), `frame` (rotation, flips, magnets), `path`. |
| `crates/diagrand-render` | `build` (canvas to display list), `svg`, `raster` (PNG through `vello_cpu`), `pdf` (through `krilla`), `text` (the `TextPainter` hook and `ShapeText`), `image` (decoding PNG, JPEG and TIFF from a document and painting the first page of a PDF through `hayro`, with size caps, and converting from the file's colour profile to sRGB), `color` (fill, stroke and shadow colours from whatever space they name to sRGB). |
| `crates/diagrand-engine` | `layout` (where shapes go, worked out from the lines between them: one engine, hierarchical, pure), `dot` (a graph written in Graphviz's DOT, read), `graph` (connections as a graph), `hit` (what is at a point of a canvas, or touched by a box), `session` (commands, snapshot undo and redo), `arrange` (moving, resizing, lining up and spacing, and settling the lines and labels that depend on what moved), `create` (making shapes, text, lines and connections, deleting), `structure` (order front to back, groups, copies), `palette` (a named set of colours to draw with, the two that come with the program, and the GIMP palette file one is kept in), `layers` (the layers of a canvas and the canvases of a document: adding, taking away, naming, hiding, locking, reordering, moving graphics between layers, and a canvas's own size and grid), `properties` (the table of what can be set by name), `check` (looking a canvas over for what a person would see as a mistake), `relations` (where a graphic is among the others), `diff` (what differs between two versions of a document), `styles` (what is on a canvas sorted by how it is drawn), `save` (an edited document back into its file). |
| `crates/diagrand-cli` | The `diagrand` binary: `new`, `info`, `describe`, `at`, `graph` (`--dot`), `raw` (`--json`), `render` (PNG, SVG, PDF), in `edit.rs` the commands that change a document (`move`, `resize`, `set`, `add`, `connect`, `bend`, `delete`, `align`, `distribute`, `order`, `group`, `ungroup`, `duplicate`, `layout`, `layer` (whose verbs include `print` and `no-print`), `relayer`, `canvas`, and `apply`, which runs a script of them), in `build.rs` `build` (a document from a graph in DOT, laid out), in `discover.rs` those that say what the tool knows (`properties`, `shapes`, `arrows`, `palettes`), in `select.rs` selectors (objects chosen by what they are, and `selectors`, which says how), and those that stand in for looking: `check`, `relations`, `sketch` (a canvas drawn in characters), `show` (everything about one object), `styles` and `diff`. `run()` in `lib.rs` is the whole program and returns the exit status. |
| `crates/diagrand-masonry-extras` | Widgets Masonry lacks, **kept fit to be given to the Masonry project**: it depends on Masonry and nothing else, and knows nothing of diagrams or of Xilem. `command` (menus and shortcuts as data, no toolkit types), `shortcuts` (the root widget that turns unwanted keys into commands), `menu_bar` (a menu bar in the window, for Linux, and its menus), `focus_watch` (says when the focus comes inside what it holds, or leaves), `press_watch` (says how a press inside it ended: how many clicks, and which keys were held), `color_picker` (choosing a colour by pointing), `icon` (a small picture of a few paths, written as SVG path data, painted in one colour at any size), `tooltip` (a few words shown beside a control while the pointer rests on it). Its `README.md` says what belongs there. |
| `crates/diagrand-ui-kit` | Those widgets as Xilem views (`menu_bar`, `shortcuts`, `focus_watch`, `press_watch`, `color_picker`, `icon`, `tooltip`), `theme` (the light look: the toolkit's table of defaults with the colours turned round and the padding taken in, and the few colours the application paints its own parts with), and `native` (the same menus in the system's menu bar on macOS, through `muda`). It exports what the other crate does, so the application imports from here. |
| `crates/diagrand-app` | The window, on Xilem `main` at a pinned commit: `replay` (display list to the toolkit's painter), `canvas` (the Masonry widget that owns pan and zoom and paints the rulers and the selection, and its Xilem view), `tool` (the tools, as plain logic, one file to a tool), `ruler` (where a ruler's marks fall), `work` (reading, drawing, exporting, saving and waiting on file dialogs, away from the window), `host` (the event loop, run by us), and the window itself in several files: `main` (what there is: the commands, a window's state `Win`, an open document `Open`, the program `App`, and nothing that does anything), `icons` (the window's icons, our own drawings), `app` (the program: its windows, the clipboard, ending), `window` (one window: showing and drawing a document, running commands, taking in work that comes back), `editing` (what the menus, the inspector and the sidebar do to the document), `palettes` (the palettes the program has, which is in use, and the folder the user's are kept in), `menus`, `sidebar`, `inspector`, `rows` (the rows both panels are built of), `view` (a window's contents as views), and `tests`. With `diagrand-ui-kit` and `diagrand-masonry-extras`, the only crates that may depend on Xilem, Masonry, winit or wgpu. |
| `crates/diagrand-corpus` | Test-only: finds the test documents. |
| `crates/diagrand-evals`, `evals/` | The evaluation tasks: ten things for Claude to do with the command line alone (`evals/tasks/`, each a prompt, the commands that make its starting document, what must be true afterwards, and a solution nobody is shown), and the crate that sets a task up and scores what came of it by running the tool's own commands. `evals/README.md` says how a run is made. **It runs no model, and a run is made only when the owner says**, since it spends usage. |
| `skills/diagrand/SKILL.md` | The Claude Code skill that teaches the tool. A test runs every command in its `sh session` blocks and holds that it mentions every command the tool has: when a command is added or changed, change the skill. |
| `corpus/` | Our own test documents. See `corpus/README.md`. |
| `Plan/` | The plan, kept in step with the code. Update it when the code departs from it. |

Dependencies point downward only: format, model, then text and geom, then
render and engine, then cli; masonry-extras, then ui-kit, then app. Nothing below a front end may depend on a window
system, a GPU, or Xilem.

## Commands

```
cargo test --workspace                 # everything; about 15 s once built
cargo run -p diagrand-app -- FILE       # the window
cargo clippy --workspace --all-targets # kept at zero warnings
cargo fmt --all
DIAGRAND_BLESS=1 cargo test -p diagrand-cli   # rewrite the CLI snapshots, then review the diff
target/debug/diagrand-evals list            # the evaluation tasks; prepare, prompt, score (evals/README.md)
cargo run -p diagrand-cli --example showcase -- examples/showcase.graffle
                                            # a document with a bit of everything, for the owner to play with
python3 corpus/make_fixtures.py             # rewrite the documents OmniGraffle did not write
cargo test -p diagrand-model --test corpus -- --ignored --nocapture
                                            # report: canonical form against what OmniGraffle wrote
cargo test -p diagrand-geom --test routes -- --nocapture
                                            # scores: our routes against the routes OmniGraffle saved
cargo test -p diagrand-render --test fidelity -- --nocapture
                                            # scores: our pictures of the probes against OmniGraffle's
FIDELITY_DUMP=/some/dir cargo test -p diagrand-render --test fidelity
                                            # also writes our pictures on OmniGraffle's pixel grid, to look at
ROUTE_DEBUG=orthogonal cargo test -p diagrand-geom --test routes -- --nocapture
                                            # the first few routes of a kind that disagree
target/debug/diagrand render FILE -o /path/out.png --scale 2   # then look at the PNG
DIAGRAND_APP_DUMP=/some/dir cargo test -p diagrand-app -p diagrand-masonry-extras
                                            # writes pictures of the whole window, the rulers and an open menu
DIAGRAND_MENUS=window cargo run -p diagrand-app -- FILE
                                            # on a Mac, the menu bar Linux will have
```

## How the model keeps documents whole

Every struct read from a plist dictionary (a *node*) keeps that dictionary as
its `source`, less the keys that became child nodes. Writing computes the
canonical form of the fields as they are now and as they were read; where the
two agree, the original entry is written back exactly, and where they differ
the new one replaces it. So an untouched document is written back identical,
and an edit changes only its own keys. All 80 documents shipped with
OmniGraffle pass through unchanged, and a test holds that.

Rules that follow, each learned the hard way or nearly:

- **The canonical form must tell any two field values apart.** An enumeration that meets an unknown value keeps it whole (`Routing::Other { line_type, bezier }`), never a bare `Other`. Otherwise changing away from the unknown value cannot remove its keys.
- **Reading a node's own fields must not depend on its children.** The old canonical form is computed from the source with the children stripped. (This is why layers are stored front to back, in file order: `ActiveLayerIndex` stays a plain index.)
- **Reading never fails.** A missing or malformed key leaves the field at its default and stays in the source. Only "not a document at all" and the old single-canvas layout are errors.
- **A child key is taken from the source only if its value has the expected type.** A `Style` that is a string stays where it is.
- **Three kinds of source:** `New` (made by Diagrand; written canonically in full), `Absent` (the file had no such dictionary; written only if it changes), `Read`.
- **Caches are dropped when stale, and a line's route is regenerated:** changed text loses `RTFD`; a changed colour loses `archive`. A line's `LogicalPath` follows `Line::route`: `AsRead` writes the file's own back unless the line changed, when it is left out; `Forgotten` (`Line::forget_route`) leaves it out; `Computed` (`Line::set_route`) writes the route the line now holds. `arrange::settle` forgets and then sets, so anything that goes through it is right. A picture of the document in the file (`!Preview`, `preview.jpeg`) is left out once the document differs (`engine::save::file_for`).
- Dictionary equality in the `plist` crate ignores key order. `Source` sorts its list of taken keys for the same reason.
- Our own `Rect` is origin and size, not Kurbo's two corners, so a width survives a move.
- **A graphic's `Layer` key that names no layer is written back as it was read only while its canvas has as many layers as the file gave it** (`Canvas::layers_read`, `assign_layer`). The key is kept so that a broken document is not mended behind anyone's back; but once a layer was deleted, a key that had been right named none, was taken for one that never did, and was written back wrong. The command line found it the day `layer delete` was written; the window had been doing it since layers were built.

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
- **A magnet beyond its shape's outline is met at the outline**, where the way from the middle of the shape to the magnet crosses it (`diagrand_geom::magnet_place`). OmniGraffle gives a shape "so many magnets to a side" as points a third again as far out as its frame, so such magnets are common in real documents, though none of our probes had one. The owner found it on 2 December 2026: a line re-aimed after a move ran to the magnet itself, out in the open, and stopped short of the shape. And a line's end that names no magnet takes the one nearest the line **from where the other end is held**, its magnet if it names one, not from the middle of the other shape. Both are from a diagram of the owner's that OmniGraffle saved, whose stored ends ours now match to a hundredth of a point; its numbers are in the test `a_magnet_beyond_the_outline_is_met_at_the_outline`. Use `magnet_place` wherever a line or a listing wants a magnet's place; `magnet_point` is only what the file states.
- `LogicalPath` is the path *before* trimming at outlines and arrowheads.
- It never writes a value equal to the default. The defaults, all confirmed: fill white; stroke black, width 1, cap 1, join 1; shadow draws, black at alpha 0.5, offset {0, 2}, blur 3; text padding 5 each way, centred, middle; font Helvetica Neue at 16; a label with no `Position` sits at the tail (0).
- A default is recognised only in one spelling (black as sRGB, not as a grey).
- A flat document keeps its preview in the plist under the root key `!Preview`.
- Numbers in geometry strings are written as C's `%.17g` (`geometry::format_number`).
- `Star` is an old shape name; write `AdjustableStar`.

## Drawing

- **Every outline is ours.** `shapes.rs` and `arrows.rs` are drawn from what each name means. Do not open OmniGraffle's shape data to copy or tune them; compare pictures instead (below).
- A line's route comes from `Line::stored_path` when the document has one (OmniGraffle saved it, bends already rounded) and from our router otherwise. Anything that changes a line, or moves what it is attached to, must clear `stored_path`. Labels follow the same rule: their stored bounds are trusted only when their line has a stored path.
- What OmniGraffle's saved routes and pictures have taught: curved lines use handles of 0.283305 of the span between neighbours; a line attached to a shape with magnets takes the nearest magnet even if it names none (an orthogonal line takes that magnet's side instead); the bar of an orthogonal line is half way between its ends; arrowheads are filled and stroked with a mitred stroke as wide as the line, sit back from its end, and grow by (4 + width) / 5; dashes scale with stroke width; a line stops at the outer edge of a stroke wider than one point; a label's position is measured along what is left, positive offset to the left of travel; wedge and arc angles are bearings.
- The routes in the documents installed with OmniGraffle were saved by several builds. Orthogonal ones from older builds put the bar off centre; do not tune the router to them. `corpus/probes/arrows2.graffle` is the current build's answer.
- The pictures OmniGraffle saves leave shadows out, so shadows are unconfirmed.
- A picture of OmniGraffle's own shapes or arrowheads is not committed. When the owner saves a probe that shows them, move the copy to `corpus/local/` (ignored by git) and commit it with `!Preview` removed, as was done for `shapes2` and `arrows2`. Tests that need the picture use `diagrand_corpus::local_document` and pass without it.
- Colours are converted to sRGB as the list is built. A colour that names no space is taken as Generic RGB (gamma 1.8): unconfirmed, though OmniGraffle does keep such a colour unchanged when it saves.
- An image is stretched, or tiled (`TiledImage`), or at a manual size (`ManualSizeImage` with a `Scale` or an `Offset` beside it; without either OmniGraffle stretches it, even where it wrote the key itself, so always write the scale): at its own size times `Scale` (one if absent), in the middle of the shape unless an `Offset` moves it. An offset of 1 puts the image just outside the shape, to the right or upward, and counts for no more than 1. Tiles are laid from where the single image would be. These are OmniGraffle's rules, measured from `corpus/probes/images2.graffle` and `image-offsets2` and `3`.
- **A layer marked as not to be printed is drawn on the screen and left out of what is exported** (`Options::non_printing`, true unless an export says otherwise; `Options::draws` is the one place that decides whether a layer is in a picture). The window's export leaves such layers out unless the sheet says to include them; `diagrand render` draws them, as it always did, unless given `--printing-only`. `diagrand layer FILE print|no-print LAYER` sets the mark. Until 2 December 2026 the mark was kept and shown and nothing acted on it.
- **A PDF may have many pages** (`to_pdf_pages`, a page to each display list, each the size of its own picture; `to_pdf` is that for one).
- **A PNG we write says how many pixels it has to the inch** (`raster::with_resolution`, a `pHYs` part put in after the header): seventy-two times the scale, from the window's export and from `diagrand render` alike, so that a program that opens it knows how large it is meant to be.
- A PDF image is painted by `hayro` inside caps on its size, but not on its time.
- The display list says what it could not draw (`Omissions`), and `render` prints it. Keep that honest when adding a feature half way.
- `render`'s text depends on the machine's fonts, so no test compares text pixels or SVG text positions. A test of text layout should also hold for whatever font the machine has: try several fonts and sizes, as `a_line_that_does_not_fit_moves_down_to_where_it_does` does. A fault there was hidden on the Mac by the default font and found by Linux. Everything else about a picture is tested with `NoText`.
- A flat document saved by OmniGraffle holds a JPEG of its first canvas under `!Preview`, cropped to the objects, about 2.8 pixels to the point. That is the picture oracle: extract it to the scratch folder and compare with `diagrand render`. A zipped document's `preview.jpeg` may instead show only what was in OmniGraffle's window, magnified more: find the scale and the place from a shape's own outline in the picture, not from the canvas, and measure with a script (Pillow is installed) and not by eye. Few of OmniGraffle's bundled documents carry one.

## The window

- Xilem is pinned by commit in the workspace `Cargo.toml` (`xilem` and `masonry_testing`, same `rev`). Its API has no stable release to go by: read the source of the pinned commit under `~/.cargo/git/checkouts/xilem-*/` before guessing, and its `imaging` painter under `~/.cargo/git/checkouts/imaging-*/`.
- **The window's types are all in `main.rs`, with private fields, and what is done with them is in the files beside it**, each of which begins `use super::*;`. This works because a module sees the private things of the module it is inside: a new file added the same way can use every field, and what it defines must be `pub(crate)` to be used from another. A function that is not a method is also named in a `use` in `main.rs`, so that the other files see it.
- **`Open::loaded` is always the document as the session has it; what is being tried is `Open::tried`, and `Open::shown()` is whichever the window is to show.** Work out commands, save and copy from `loaded`; draw and display from `shown()`. Once, what was being tried was kept in `loaded` itself, and saving while words were being typed wrote the shape without its words. **Who the keys are for is `Win::keys`** (commands, the canvas, or a field): `is_typing()` is anything but commands. The two kinds of typing are not treated alike (`Win::menus`): over a shape on the canvas, Undo, Redo and the arranging commands wait until the typing is done; in a field of a panel they do not, since what was entered there is done and must be as easy to undo as anything. The owner changed a shape's place in the inspector and could not undo it, because the field keeps the keys after Return and Undo was switched off with the rest.
- **Each document has its own window** (`Win` in `main.rs`; `App` holds them). A view's callbacks take `&mut App` and carry the window's id (`app.run(id, command)`, `app.win(id)`), because a window may be gone by the time a message for it arrives; such a message is dropped. The system's menu bar on macOS speaks for `App::front`.
- **The event loop is ours** (`host.rs`), passing every event to the toolkit as the toolkit's own loop does and adding three things it gets wrong. On a Mac the painter throws away a frame for a window the system says cannot be seen, which a new window cannot be for a moment, and the toolkit does not paint again until something changes: so a window that comes into view (`WindowEvent::Occluded(false)`) is painted then. And the toolkit gives only the windows it starts with a place to send keys nothing wanted (the focus fallback), so a window made later heard no keys and never heard that it had come to the front: `Host::give_keys` gives every window one. And the toolkit acts on the application's wish to end only after the next event from a window, so Quit from the system's menu bar, which comes from no window, left an idle program running until the pointer next moved over it (the owner saw this with no document open): `App::keep_running` sets `host::Ended`, which the loop looks at after every event. If Xilem is moved to a later commit, see whether it has mended either, and keep `host.rs` in step with `masonry_winit`'s `MainState`, which it copies.
- **A view of ours that calls back into the application answers `MessageResult::Action`**, never `RequestRebuild`. Only an action has the toolkit ask the program again what it shows; the other rebuilds what was shown before, so the windows and the system's menu bar stay as they were until something else happens. That was hidden, because a drawing nearly always came back a moment later; it showed when a window came to the front and the menus went on being the other window's (Undo was greyed). `told` in `tests.rs` builds a window, sends it an event and holds that every report is answered with an action: use it for a new view.
- **What the tool is given is the canvas the picture shows** (`Drawn::of`), not the document's newest, which during a drag is a moment ahead of the picture.
- **Everything that can be done is a `Command`** (`main.rs`; carried out in `Win::run`, in `window.rs`, or for what is the program's affair in `App::run`). Menus, shortcuts and buttons run commands through `App::run`; a new thing to do is a new command, an entry in `Win::menus`, and nothing else. The menus are data (`diagrand_ui_kit::Menu`) and feed the system's menu bar on macOS and the in-window bar elsewhere.
- **A document open in a window is a `Session` of the engine's** (`Open::session`), and the window changes it only by the engine's commands (`Win::change`): what a drag does and what `diagrand move` does are the same thing. After a change, `Win::changed` takes the new document, bumps the drawing number and asks for the canvas to be drawn again. `Open::edited` compares the document with what the file holds by pointer, so undoing back to the saved state makes it clean again.
- **A tool is plain logic with no toolkit types** (`tool/`, one file to a tool: `select`, `shape`, `line`, `text`; `Tool` in `tool/mod.rs` is the one in hand and passes each thing on, and `Pointer` is the pointer as every tool sees it). A new tool is a file there, a `Mode`, and an arm in each of `Tool`'s few methods. the widget feeds it pointer events in canvas coordinates and draws what it says; what a press came to is a `Gesture`, which the window turns into a command.
- **A drag is shown as it goes, without touching the session.** The widget reports what the drag would come to (`Report::Trying`); `Win::pressed` tries the command on a copy of the document, puts that in `Open::loaded` and has it drawn; `Report::Done` carries the command out once. What the tool draws over the picture (`overlay`) is worked out from the canvas it is given and nothing else, and the window gives it the canvas as tried, so boxes and picture agree. Drawings of a drag are coalesced (`Win::in_flight`, `again`) and accepted though older than the newest asked for (`accept_from`); anything else that changes what is drawn calls `Win::redraw`.
- The owner's rules for the window, given on 1 December 2026: Shift-drag moves straight across or down; Shift on a corner handle keeps proportion; a selected line is highlighted along its path, not boxed, and its draggable points have small squares; a double click on a line adds a point there; a label is selected as itself and slides along its line when dragged; deleting a shape deletes the lines attached to it; a shape is redrawn live as it is dragged or resized. And on 2 December: Command-click adds to the selection, as Shift-click does; and several things selected have eight handles on the box that holds them all, which stretch them together (`Command::Stretch`). Test a tool by feeding it events, the widget with the harness, and the window with `Bench` (`open_copy` opens a copy in the temporary folder: a test must never save over the corpus).
- **A plain drag on the canvas is always the tool's**: on a graphic it moves it, on nothing it draws a box that selects whatever it touches, wholly inside or not (`hit::touched`; the owner's rule, 1 December 2026), tried against what is drawn and not against boxes. The picture is moved by scrolling, by a drag with the space bar held, or by the middle button. An arrow key moves what is selected by a point (ten with Shift), and the view only when nothing is selected (`Command::Arrow`). These were not the owner's to begin with: they are what OmniGraffle's users expect, built on 1 December 2026 and open to the owner's correction.
- **The tool in hand is the window's** (`Win::tool`, a `tool::Mode`: select, shape, line, text), set by commands and passed down to the widget's tool (`Diagram::mode`). A drawing tool reports what it drew as a gesture like any other (`Gesture::AddShape`, `AddLine`), so it is shown as it is drawn and made by one engine command; then what was made is selected and the selection tool is back in hand (`Win::pressed`, `Win::put_down_tool`), **unless the tool is kept** (the owner's rule, 2 December 2026, after OmniGraffle): a click on a tool's button takes it for one use, and a double click or a click with Shift keeps it for use after use until another tool is chosen (`Win::tool_kept`, `Command::KeepTool`, `Win::take_tool`). A well at the left of the tools shows the icon of the tool in hand, and a kept tool's button stays dark (the selection tool's whenever it is in hand). The count of clicks and the Shift key come from `press_watch` round the button, since the toolkit's button reports neither. The keys that take a tool take it for one use. Where the canvas snaps to its grid the tool lands things on it (`Pointer::grid`, read when the pointer goes down). The tool's own tests turn snapping off (`flow()`), except those about it (`snapping()`).
- **Words are typed in an editor that is a child of the canvas widget** (Masonry's `TextArea`, `DiagramWidget::editor`), put away (stashed) except while typing. It begins on `Down::Edit` or `Down::Write` from the tool, ends on Escape, a press elsewhere, the keys leaving the canvas or a change of magnification (`put_away!`), and is reported like any press: `Trying(SetText "")` to have the picture drawn without the words, then `Done(SetText)` or `Done(AddText)`. **New words typed where there is nothing are set where their box will put them**: the editor's left edge inside the box's padding from the point pressed, given no more width than the words take, and `AddText` carries the size the editor measured them at, so the box is made round them and nothing moves when the typing ends (the owner found new words leaping to the right on 2 December 2026: the editor had been centred on the point, and the box made from it at a guessed size). The canvas hears the editor through `Widget::on_action` and marks what it hears handled, so nothing of the editor's reaches Xilem. **A pointer event in a child is handed on to its parent afterwards** (the editor does not mark it handled): the canvas returns at once from any whose `ctx.target()` is not itself, or a press in the editor would count as a press on the canvas and end the typing, as it did at first. **While `Win::typing` is set, no entry of the menus has a key without Command or Control, and the arrows and the deleting keys are not bound**: on a Mac the system's menu bar would otherwise take a letter typed into a word as the shortcut for a tool. A new command with such a key needs nothing more, since `Win::menus` strips them all. The harness types into the editor (`keyboard_type_chars`), so its tests need no screen.
- **The inspector has tabs, and each tab parts that fold** (`inspector.rs`; 2 December 2026, after the owner's screenshots). `Win::tab` is the tab showing (Object: what is selected; Canvas: the canvas showing), `Command::Inspect` changes it, and choosing something on the canvas brings it back to Object. A part is `folding(win, title, rows)` in `rows.rs`: its title with a mark, and its rows unless `Win::folded` has the title (`Command::Fold`). The parts are in OmniGraffle's order, so where a thing is (Geometry) comes last. **The Canvas tab changes the canvas by `Command::SetCanvas`**, which is the engine's `SetCanvas` (how it is sized, its width and height, its grid's spacing, snapping and showing), and lays it out by `Command::LayOut`, which is the engine's `Layout` on what is selected if that is two things or more and otherwise on everything; which way a layout runs and the gaps it leaves are the window's to remember (`Win::layout`). Its fields are `typed_field`s under names that are not properties (`canvas.width`, `grid.spacing`, `layout.rank`), which `Win::set_as_typed` knows. The command line has no command for a canvas's size or grid yet.
- **The sidebar is one list** (`sidebar.rs`): each canvas a row (`tree_row`), and under the one showing its layers, each with a pencil if it is the layer in hand, its small picture, its name, and marks to press (`icon_toggle`) for whether it shows, is printed and is locked, with one more to move what is selected onto it when something is. Each mark is the same `Command::Layer` the buttons were. Under the list are the names of the canvas showing and the layer in hand, as before.
- **A picture is exported from a sheet** (`export_sheet` in `view.rs`, `Win::exporting`): Export puts it up over a veil; on it are the kind of picture (PNG, SVG, PDF), whether the background is left out, how much is exported (the canvas showing or the whole document), whether layers marked not to print are drawn, for a PDF of the whole document whether it is one file of many pages or a file to each canvas, and for a bitmap how many pixels to the inch, typed (the owner's wish, 2 December 2026, in place of buttons for 1×, 2× and so on; 72 is a pixel to the point, and the field is `export.ppi`, which `Win::set_as_typed` knows), beside a small picture of what will be exported with the name of its file, its size and the size of the file (`Request::Preview`, drawn by the worker and drawn again at each change; the worker makes the file itself to know how long it is), and when the whole document is exported two marks to turn through its canvases (`ExportSheet::page`). Only its Export button asks where, through the system's dialog, and what is then written is as the sheet had it (`work::Exporting`, which says the kind of picture too: the name's ending is made to agree by `work::ending_in` and no longer decides anything, except when a place arrives with no sheet up). **A whole document that is not one PDF goes into a folder**: what the dialog names is the folder, made if it is not there, and each canvas is a file in it named for the canvas (`work::file_names`); so the dialog's question about replacing covers what is written, and nothing is written beside a file the person named. Everything is made before anything is written. This sheet was shaped after the owner's screenshots of OmniGraffle's PNG and PDF panes (2 December 2026); what those have and this has not is export of the selection, several sizes at once, and artboards. **While the sheet is up the window does nothing else**: `App::run` and `Win::run` drop every command but the sheet's own, which is all the modality there is, there being no modal layer in the toolkit; the menus are not greyed. `Command::Export` no longer makes a dialog, so a test may run it; `Exporting(ExportDo::Go)` does, and a test must not.
- **The inspector sets properties by name** (`Command::Set(name, Setting)`, `Win::set`, the panel in `inspector`): a new thing in it is a button that runs that command with a name from the engine's property table, and nothing else. It applies a property to as much of the selection as has it (`Property::read` gives `None` where it does not belong) and does everything as one undo step (`Session::apply_all`). The Arrange menu is the same idea for the engine's arranging commands (`Win::arrange`). A field to type in is `text_input` wrapped in `focus_watch`, which tells the window the moment the keys come to it (`Win::field_focus`); `Win::is_typing` is then true, as while words are typed on the canvas, and the menus give up every key that would run a command by itself. Any new field anywhere in the window must be wrapped the same way, or on a Mac a Backspace typed in it deletes what is selected. A widget that reports focus is `FocusWatch` in `diagrand-masonry-extras`. **What is only being tried is shown by `Win::show_tried`**, for a colour under the pointer in the picker (`Win::picked`) as for a drag: the commands are run on a copy and the copy drawn, and whoever works out those commands reads the session's document and not `Open::loaded`, which holds what is being tried.
- **Colours are picked from a palette, which is the program's and not a document's** (the owner's request, 2 December 2026; `App::palettes`, `palettes.rs`, and `diagrand_engine::palette` for the palette and its file). Every window is handed what to show of them (`Win::palette`, an `Arc` that `App::settle` renews when they change), and what is done with them is `Command::Palette`, carried out in `App::run`. `Soft` and `Bold` come with the program; the user's are GIMP palette files in a folder of theirs. **`App::new` has no such folder, and only `main` gives it one**, so that no test reads or writes among a person's own files: a test that needs a folder makes `Palettes::at` a temporary one. A palette is never written into a document.
- **Making a file dialog shows it** (`rfd`'s `pick_file()` and `save_file()` do not wait to be awaited). So a test never runs a command that makes one (`Command::Open`, `Export`, `Palette(Load)`, `Palette(SaveAs)`): it answers as the dialog would, with `Reply::Chosen`. Run in a test, such a command panics, or on a desktop opens a dialog.
- **A canvas in the window shows the same region whichever of its layers are hidden, and every layer is pictured on that region in the sidebar** (the owner's rule, 2 December 2026): the region all its layers take up together, hidden ones counted (`diagrand_render::canvas_area`, given to the canvas's picture and to each layer's as `Options::area`, in `work::draw`). Exported pictures are not so: they show what shows. The owner hid the one layer with anything on it and the canvas shrank to the 100 by 100 of an empty one. A canvas with no page of its own is as large as what is on it, so a layer pictured alone was shown at its own extent, a different size and place for each, and nothing could be compared; and a layer with nothing on it had no picture at all, where it now has the region, blank.
- **The window is to look like OmniGraffle's** (the owner's wish, 2 December 2026), in its arrangement and its manner, with none of Omni's artwork: icons, when there are some, are our own drawings. The owner gave screenshots to go by, of the main window with the Object and the Canvas inspectors and of the export sheet. They are in `examples/`, which git ignores, **and are never committed, nor is anything traced from them**. What is done so far is the first of four steps (`Plan/08-gui-shell-xilem.md`, "Looking like OmniGraffle"): the light theme and closer-set controls (`diagrand_ui_kit::theme`, given to every window in `host.rs` and to the test harness, with `colors` for what we paint ourselves), the toolbar regrouped with the tool in hand dark, a bar along the bottom that says what is selected and holds the zoom, and the inspector in titled sections with lines between. **The icons are our own drawings** (`icons.rs`): each a few paths on a grid of 24, in SVG's path data, painted by `Icon` in `diagrand-masonry-extras` in whatever colour the button wants. None is taken from OmniGraffle or from any set of icons, and none is to be. A new one is a `glyph!` there and a line in `all()`; `the_icons_are_drawn` holds that each draws something, keeps inside its square and is unlike the others, and with `DIAGRAND_APP_DUMP` set writes each one large to look at. A button with an icon is `icon_button`, which is given a few words on what it does (the short form, the owner's choice: "Bring to Front", not a sentence). **Those words are shown beside the button when the pointer has rested on it for half a second** (`Tooltipped` in `diagrand-masonry-extras`, `tooltip` in the kit), and are told to whoever cannot see the picture; in the toolbar they are followed by the command's key where the menus give it one (`Shape (s)`). **A key's letter is written small unless Shift is part of the shortcut** (the owner's rule, 2 December 2026: a capital reads as "hold Shift"), here and in the menu bar we draw ourselves, both by `Shortcut::label`; the system's menu bar on a Mac draws its own and is not ours to change. The box of words is a subwindow that goes under the control, or over it at the foot of the window, kept inside the window; it goes when the pointer leaves or a button is pressed, and once one has shown the next shows at once. Any control with no words on it should be wrapped the same way. **Every label and every button with words goes through `label` and `text_button` in `rows.rs`**, which set the size of the words; the one of several that is in force is `chosen_button`, and a row of a list `list_row`. Do not call the toolkit's own `label` or `text_button`: they come at the toolkit's size.
- **A panel is built of the rows in `rows.rs`**: `panel` (a column given its width outright, scrolling up and down only), `group`, `row`, `sharing` (things that share a row's width, so however many there are they do not run off the side), `named`, `choice`, `squares`, `typed_field`. Do not lay a panel out with bare `flex_col` and `flex_row`: a column left to find its own width is as wide as its widest row would like to be, and stretches every other row to that, off the side of the panel, which happened three times before these were written.
- **A layer is known by its place among its canvas's layers, from 0 at the front** (the command line says 1 for that), and a canvas by its place in the document; the sidebar runs the engine's commands for them (`Win::layers`). When the number of canvases changes, whether by a command, an undo or a redo, `Win::changed` throws away every drawing it had kept, since each was kept by the place of its canvas. The two name fields in the sidebar are `typed_field`s like the inspector's, under the names `canvas.name` and `layer.name`, which `Win::set_as_typed` knows are not properties.
- **A document may have no file yet** (`Loaded::path` is `None`, after File ▸ New): Save then asks where, as Save As always does, through the worker (`Request::AskWhere`, answered by `Reply::Chosen(Purpose::SaveAs, ..)`), and the window takes the new place only when the file has been written (`Win::saving_as`). Anything that uses a document's path must allow for there being none.
- **A window with changes not saved asks before it closes** (Save, Don't Save, Cancel), **on a sheet in the window itself** (`question_sheet` in `view.rs`, over a veil as the export sheet is, while `Win::asking()`), answered by `Command::Answer`, and nothing else is done in the window until it is. It was the system's dialog through `rfd` until 2 December 2026; on Linux `rfd` asks such a question by starting zenity, and where zenity is not installed it answers Cancel without showing anything, so the window could not be closed. Do not go back to a dialog of the system's for a question. **Close (Ctrl+W) is in the menu bar we draw ourselves**, beside Quit, and is `Command::Close`, the same as the title bar's ✕; on a Mac the system's Window menu has it and it is not added, or ⌘W would be bound twice. A window's way out is `Win::leaving` (asked, saving, gone); `App::leave` closes those that are gone and carries on a Quit, which asks about one document at a time. On a Mac, Quit is our own row in the program's menu (`NativeMenus::QUIT`); the system's would end the program without asking.
- **The view changes only when asked** (the owner's rule, 1 December 2026). A picture is fitted to the window once, when it first has room (`DiagramWidget::to_fit`), and after that only by Fit in Window or when the picture is of another canvas or document (`set_picture(.., refit)`, `Diagram::page`). The drawing growing or shrinking as it is edited, the window changing size and the rulers being shown or hidden all leave the view exactly where it was.
- **A window is made the size that suits its document** (the owner's rule, 2 December 2026: to start work at once, without enlarging the window and fitting again). `Win::fitting_size` gives about twice the area the system would, in such proportions that the page is the shape of the picture's part of the window, the panels and rulers allowed for, within bounds. A window not yet made is made that size (`windows` in `view.rs`). One that is there already, the empty window a document is opened in, is asked to change (`host::Resizes`, carried out by the driver's wrapper in `host.rs`, which also keeps it within the screen): the toolkit takes a size only when a window is made. That takes a moment, so for a second and a half the picture is fitted to every size the canvas comes to (`Win::settling`, `DiagramWidget::refit_until`); after that the view is the owner's again.
- **Nothing slow runs in the window.** `Win::send` a `Request`, and take the `Reply` in `Win::heard`; each window has a worker, and all share one set of fonts. A drawing carries the number `Win::drawing`, which goes up whenever what is drawn changes, so a late reply is dropped. Tests drive this with no threads: `Bench` in `main.rs` carries out the requests by hand.
- **Building a window's views in a test starts a worker of the toolkit's, which takes the place of `Bench`'s**, so what the window asked for afterwards went nowhere and `Bench::work` found nothing to do. `painted` and `driven` call `Bench::rehire` after building, which gives every window back the bench's worker. A new helper that builds `view` must do the same.
- Test widgets with `masonry_testing::TestHarness` (the tests in `canvas.rs` and `menu_bar.rs`): it lays the widget out, sends pointer and key events and renders to pixels with no window, subwindows included. A widget at the root is given the whole window whatever it measures.
- The whole window can be painted with no screen: `painted` in `tests.rs` builds the Xilem view into its widget with a `ViewCtx` made by hand. Look at the pictures it writes before asking the owner to look at the window.
- Do not capture the owner's screen to see the window, and do not script its menus or dialogs. Start `diagrand-app` only briefly, to check that it comes up.
- **On macOS the system runs a menu's key only when Command is held with it.** A key by itself in a menu (Backspace for Delete, the letters that take a tool) is shown there and never run: the owner found on 2 December 2026 that Backspace did not delete. So the `shortcuts` widget is given the keys that are in no menu *and* the menus' keys that have no Command in them (`Win::keys`), and the system the rest. A key must not be given to both, or its command runs twice; and in case the system should run a bare key after all, a command that arrives from the menu bar just after arriving from a key, or the other way, is taken as one press (`App::keyed`).
- When the toolkit replaces one attached subwindow with another of the same type, it forgets the new one. Remove the old one first (`MenuBarWidget::show`).
- `cargo tree -p diagrand-cli | grep -E 'xilem|masonry|winit|wgpu'` must print nothing.
- **A new widget goes in `diagrand-masonry-extras` if another Masonry application could use it as it is**, and its Xilem view in `diagrand-ui-kit`. The first must never depend on Xilem or on another crate of Diagrand's: `cargo tree -p diagrand-masonry-extras -e normal --depth 1` must show `masonry` and nothing else. In it, import from `masonry::`, not `xilem::masonry::`.
- The screen never gets a `PushShadow`: lists are lowered with `with_shadows_as_images` first (`lower.rs`). **A shadow there is worked out by us and not by the renderer's filter**: the silhouette is painted at no more pixels than its softness needs (two to the standard deviation of the blur, half a pixel to the point at the fewest, all three only for a shadow with no blur), only how much of each pixel is covered is kept, and that is blurred by three passes of a box. The renderer's own drop-shadow filter gives the same picture (a test holds the two within a level or so of each other) and took ten to forty times as long. `diagrand render` to PNG still uses the filter.
- **`diagrand-render` is optimised in debug builds** (`[profile.dev.package.diagrand-render]` in the workspace `Cargo.toml`), alone of our crates. Code that goes pixel by pixel is a hundred times slower unoptimised, and a debug build is what the owner runs. Before deciding that something in the window is slow, time it (a test marked `#[ignore]` that prints, run with `--nocapture`, then thrown away): twice the slow part was not where it was thought to be.
- **From the Mac**, Linux cannot be built (no container or virtual machine there), only type-checked: `cargo check --workspace --target x86_64-unknown-linux-gnu`, with `PKG_CONFIG` pointing at a stand-in script that prints `-lfontconfig` and `PKG_CONFIG_ALLOW_CROSS=1`, and without `--all-targets` (the test harness needs a C compiler for Linux). The real build and test run is CI's (`.github/workflows/ci.yml`).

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

## Changing documents

- An edit is a `Command` applied to a `Session` (`crates/diagrand-engine/src/session.rs`). It returns a `ChangeReport`, and is one undo step if it changed anything. Undo is a snapshot, so no command needs an inverse.
- **A command that changes geometry must settle the canvas afterwards** (`arrange::settle`, given the IDs of every graphic whose geometry changed): lines attached to them are aimed again, their saved routes dropped, and their labels moved to where the line now carries them. `Command::Move` and `Command::SetBounds` show the pattern; a new geometric command follows it.
- What a line stores for an attached end is the middle of the shape or the magnet it names (`arrange::aim_of` for an orthogonal line; for the others the start or end of `diagrand_geom::logical_path`, which is the same thing or the nearest magnet).
- **A new settable property is one entry in `PROPERTIES`** (`properties.rs`): its name, kind, what it applies to, a getter and a setter. The setter returns whether lines must be settled. `set`, `properties` and the error messages follow from the entry; `every_property_takes_back_what_it_gives` checks it against real documents. Text properties rewrite the whole text in one style (`retext`).
- A new graphic goes on the canvas's active layer with the next ID after the largest on the canvas (`create.rs`). A report says `created` or `removed` for a graphic, and the CLI describes it with `describe::one_line`: what was removed, from the document as it was opened.
- A line's attached ends stay with their shapes when the line is moved; only free ends and middle points move. An end is put on a shape or let go by `Command::SetLineEnd`, which the window issues when an end is dragged; the command line has no command for it yet. **A line is bent by `Command::SetLineVia`**, which gives it the points it passes through between its ends in place of any it had (`diagrand bend`, and `connect --via`); the window still adds and moves one point at a time (`AddLinePoint`, `MoveLinePoint`).
- **Deleting a graphic deletes the lines attached to it** (`Command::Delete`, `keep_lines: false`), and so on along lines attached to lines, with their labels. This is the owner's rule and differs from OmniGraffle, which lets such a line go; `keep_lines` (the tool's `--keep-lines`) does that.
- The labels of a line go wherever the line goes: to the front or back with it, into a group with it, and into a copy with it (`structure.rs`, `labels_of`). A label is never named in such a command itself.
- **Copy and Paste are `Session::copy`, which gives a `Clip`, and `Command::Paste`, which takes one** (`structure.rs`). A clip stands by itself: its lines' ends that were on something not copied are let go, and it remembers its document's list of images so that a shape's picture is dropped when it is pasted where the list is another. The window keeps one clip for the whole program (`App::clipboard`); it is not the system's clipboard.
- A copy has new IDs throughout and no names. Its lines and labels are pointed at the copies of what they belonged to, where those were copied in the same command.
- **In a script, a step must look only at what it did itself.** `Edit::report` holds every step's changes; a step that needs what it just made takes the changes from where the report stood before it (`created(report, before)`). Once, the settings given to one `add` were applied to everything added earlier in the script.
- **The box of words that stand alone follows the words** (`properties::retext`): when the text, its font or its size is set on a shape that fits its text and does not wrap, the box is made the size `create::text_size` reckons, from its top left corner. Before, larger words ran out of the old box on both sides. A label is left alone.
- `examples/showcase.graffle` is written by `crates/diagrand-cli/examples/showcase.rs` from the engine's own commands: shapes, fills, strokes, shadows, words, lines, arrowheads, a group, layers hidden and locked, and three canvases, one with no page. It is the owner's to scribble on, and is not kept in the repository (`/examples/` is ignored by git; the program that writes it is kept); run the example again to have it back. Add to it when a feature is added.
- `add text` measures its words with the machine's fonts, so the size it writes is not the same on every machine. Tests of it assert ranges, not sizes. The same goes for `add shape --text` when no size is given: the shape grows to hold its text (`grown_for_text`, which takes the size from `check`'s own fix), so a test that needs a known size gives both sides.
- `crates/diagrand-engine/tests/arrange.rs` holds the invariant worth keeping: moving everything on a canvas moves every route and label by the same distance.
- **Layout is `Command::Layout`** (`arrange::lay_out`, on the pure engine in `layout.rs`): it moves each shape as a drag would, so lines and labels follow, and gives the lines between what it placed the points the layout wants them to pass through, in place of any they had. `diagrand build` makes its shapes and lines by `step_add_shape` and `step_connect` and then calls `step_layout`, so what it makes is what those commands would. Three things the engine does beyond placing shapes are there because the result otherwise fails `check`: a long line bent past the ranks it crosses, a second line between two shapes bent aside, and room between ranks for a label. If layout is changed, `build_makes_a_laid_out_document_from_a_graph` is the test that the whole still passes `check`.
- **When a test asks whether `check` found nothing, it must read the count** (`no_warnings` in the CLI's tests): "10 warnings" has "0 warnings" in it, and a test that looked for those words passed on a heap of ten mistakes.
- **In the CLI a layer is numbered from 1 at the front**, as `describe` numbers it, and may be named instead (`layer_named`). `Edit::canvas` is the canvas a command or a script works on, and `Edit::was` is where that canvas was in the document as opened, which is what a report compares it with: the two part when a script deletes an earlier canvas, and `was` is `None` once the canvas itself is deleted.
- In the CLI, an editing command is a `step_*` function on an open `Edit` (`edit.rs`): it resolves objects with `resolve`, applies commands and returns a few words on what it did. `edit::run` opens the document, runs one step and calls `finish`, which prints the report and writes the file; `apply` runs many steps between one open and one finish, parsing each script line with the same clap definitions as the command line. A new editing command is a clap variant, an arm in `step` and `destination` (`lib.rs`), and a `step_*` function. Nothing is written on an error, on `--dry-run`, or when nothing changed.

## The command-line tool

- Everything that comes from a document is quoted and escaped before it is printed: text, names, canvas titles, shape names, plist keys, file names. Use `text::quote`, `quote_limited` and `handle`. A test runs every command over `corpus/hostile/` and fails on any control or text-reordering character.
- Listings are back to front, deterministic, and say what was left out and how to see it (`--all`, `--text-limit 0`).
- Errors name the bad value and list the valid ones (`Failure::hint`).
- **A new check is an entry in `CHECKS` and a function** (`crates/diagrand-engine/src/check.rs`). A finding's `message` holds nothing taken from the document: numbers and `#ID`s only. Document text it is about (a name, a font) goes in `subject`, which the CLI quotes; a fix whose words cannot be printed safely is not printed. Checks that measure text are marked `needs_fonts`, and their answers differ from machine to machine, so tests either leave them out or assert only what holds for any font. `flow.graffle` has nothing wrong with it, and a test holds that nothing is found in it: a new check that fires there is too eager.
- Every editing command ends by saying what it did to the findings (`check::report_change`, called from `Edit::finish`): what is new, with its fix, and how many are gone. `isolated` and `font-missing` are left out of that on purpose.
- **Objects are found by `edit::resolve`, and by nothing else**: `#ID`, `@name` or a selector (`select.rs`), so a command that takes objects takes all three without knowing it. A selector's parts narrow one after another (`shape:Diamond[fill.color=#FFF2CC]:layer(2)`); several words or commas mean all of them, as they always did. The labels of lines are matched only by `label`, and a property counts only where it shows (`styles::shows`). One that matches nothing is an error. **A word with an `=` in it is a setting only if what is before the `=` is a plain name** (`step_set`): `shape[fill=none]` is a selector.
- **A property's value is printed through `describe::shown`**, which knows from the property table what is document text (quoted) and what is not. A report that prints a value any other way will one day print a font's or an arrowhead's name bare.
- **In `diff`, the ends of a line are `tail at` and `head at`**, because `tail` and `head` are properties: the arrowheads. `diff` compares what has a name (place, size, every property, ends, layer, group, order) and then, for what seemed the same, what would be written to the file (`Graphic::written_alike`), and lists what differs only there without saying how. Comparing two graphics as values will not do for that: each remembers the `Layer` key it was read with, which changes when a layer is added in front.
- **A new evaluation task is a folder in `evals/tasks/`**, and `cargo test -p diagrand-evals` holds that its solution does it, that its starting document does not, and that its solution less the last command does not either. Give every size and place outright in a starting document and a solution, so that they score the same whatever the machine's fonts. When a command's output changes, the scorer may need to change with it: it reads what `graph`, `describe`, `check`, `info` and `diff` print (`crates/diagrand-evals/src/lib.rs`).
- `sketch` prints document text unquoted inside its drawing, so it replaces anything unsafe with `?` (`tame`) and every row begins with the rule down the side, never with text.

## Pitfalls

- **A backslash, `u` and four hex digits typed into a file through a tool call is decoded into one character on the way.** RTF is full of these. Build them indirectly (in Python, `chr(92) + "u" + digits`; in Rust, the brace form or `concat!`), then grep the file to check they survived.
- RTF writes non-Latin text as bytes in the character set of the current font (`fcharset` 128 is Shift-JIS, and its second byte can be a backslash). The reader decodes runs of byte escapes as a whole with `encoding_rs`. The corpus test over OmniGraffle's Japanese, Korean, Chinese and Russian samples is what caught this.
- XML plists cannot hold control characters (Python's `plistlib` refuses) or UIDs; the hostile fixture is a binary plist for that reason.
- In zsh, an unquoted variable is not split into words. Drive loops over commands from Python.
- Dependencies are optimised in dev builds (`[profile.dev.package."*"]`) because the tests parse the whole corpus.
- `rustfmt` rewraps code, so text copied from an earlier edit may no longer match the file. Before a scripted replacement, look at the lines as they are now; and make a script check every pattern before it writes anything, or a failure half way leaves some files changed and others not.
- `sips --cropOffset 0 0` crops from the centre, not the corner; use `1 1`. `sips -s format png file.pdf` rasterises a PDF, which is how PDF output was looked at.
- To see OmniGraffle's picture of a flat document: the `!Preview` dictionary's `data` is a JPEG. For a zipped one it is the entry `preview.jpeg`. Write such pictures to the scratch folder, never into the repository.
- Clippy's `large_unopt_stack_frames` fired on the CLI's `Subcommand` derive each time a command was added, however many variants were boxed. It is now allowed for that crate alone, in its `Cargo.toml`, with the reason beside it.
- A word too long for its line is broken (Parley's `OverflowWrap::BreakWord`), as OmniGraffle breaks it, except where text follows an outline (`layout_in`), where the word is tried lower down first.
- After the project's folder is moved or renamed, tests that open `corpus/` fail with missing files: the path is baked into the test crates and cargo does not notice. `cargo clean -p` each `diagrand-*` crate and build again.
- In clap, `allow_hyphen_values` on a positional that takes several values swallows the options after it (`--dry-run` became an object's name). Use it only on options.
- `env!("CARGO_TARGET_TMPDIR")` exists only in integration tests (`tests/*.rs`), not in unit tests inside a binary crate.

## Git

Commit and push only when asked, and then directly on `master`; there are no
feature branches or pull requests here. Commit messages end with the
co-author line the session gives.

`corpus/features/imagetest.graffle` is the owner's own test document, with a
personal photograph in it. It is left untracked on purpose: do not add it to
a commit unless the owner says to. (`git add -A` picks it up; take it back
out with `git reset -q corpus/features/imagetest.graffle`.) The tests pass
with or without it.

`corpus/agent.graffle` is another of the owner's own documents, left
untracked for the same reason ("Leave it out", 2 December 2026): it has the
owner's name in it and a picture OmniGraffle drew. It is the diagram that
showed how magnets beyond a shape's outline are met; the test that holds
that has its numbers and does not need the file. Take it back out of a
`git add -A` the same way.

Before committing a document OmniGraffle saved, check it for the owner's name
and home path, and for a picture of OmniGraffle's own shapes (see "Drawing").

## Where things stand

Tier 0 and tier 1 are built, and tier 2 is well under way: `diagrand add`
(shapes, text, lines), `connect`, `delete`, `move`, `resize`, `set`, `align`,
`distribute`, `order`, `group`, `ungroup`, `duplicate`, `layer`, `relayer`,
`canvas` and `apply`, on commands that settle lines and labels, with a table of 38 properties; and
`check` (22 checks, with fixes), `relations`, `sketch`, `show`, `styles` and
`diff`, which stand in for looking. As of 2 December 2026, on the Mac: 608 tests pass, clippy and
rustfmt are clean, and the workspace type-checks for Linux; that was the
last state on the Mac before the work moved. The same day on Linux,
after the first fixes there and kept tools: 611 tests pass and rustfmt is clean. Clippy on Linux gives two
warnings the Mac did not (a `collapsible_match` in `color_picker.rs`, and
the CLI's allowance for `large_unopt_stack_frames`, a lint this newer
toolchain no longer knows); they come from the toolchain, not from a change,
and are left until it is settled which toolchain CI and both machines use. `new` makes a
document from nothing, and `skills/diagrand/SKILL.md` teaches the tool.
Editing in the window has begun: select by pointing or by a box, drag to
move, nudge by the arrow keys, resize by handles, draw shapes and lines,
type words in place, Delete, Undo, Redo and Save, and a question before changes are lost (`Plan/09-canvas-and-tools.md`, "What is built").

What nobody has yet seen or done, and so is not verified:

- The owner has used the menus and opened documents, and said the menus work well. Several documents at once, each in its own window: the owner opened a second on 1 December 2026 and it stayed empty until resized, which `host.rs` now mends (shown by the toolkit's log, not yet by eye). The owner then found that the menus did not follow the window in front (Undo did nothing after switching away and back); that is mended too and held by a test, and not yet seen by eye.
- **Editing in the window.** The owner tried the first version with a mouse on 1 December 2026 and asked for changes (Shift constraints, live redraw, lines highlighted with draggable points, deleting attached lines), which are built and tested without a screen. The owner tried those and said "Much better". Built since and tried by nobody with a mouse: sliding a label, the box that selects, the space bar and middle button moving the picture, the arrow keys nudging, the ends of lines dragged on and off shapes, snapping to the grid, the shape and line tools, Cut, Copy and Paste, the Arrange menu, the inspector with its fields and its colour picker, and the question on quitting with changes unsaved. Ending the program from the Dock or by logging out does not ask. On Linux, the owner has closed windows with the ✕ and Ctrl+W and been asked about saving (2 December 2026); the answers were not each tried. The same day, on Linux, the owner used the text tool, typing words in place, and keeping a tool by a double click and by Shift, and said both work. A line is bent by double-clicking it to add a point and dragging the point.
- Exporting from the window.
- The window on a Linux desktop beyond opening, drawing and closing: the list in `Plan/15-platforms.md`, "Moving to Linux". It was opened on COSMIC only; GNOME and KDE are untried.
- What a shadow should look like; a colour with no named space. Each needs the owner and OmniGraffle (`Plan/17-roadmap.md`, "What to do next").

Small things left undone on purpose: submenus and context menus in the kit;
a marker on the rulers for the pointer; print; `cargo deny` in CI; PDF export
keeping wide-gamut colours; vector images other than PDF.

What comes next is in `Plan/17-roadmap.md`, "What to do next", settled with
the owner on 2 December 2026: open the window on Linux (Wayland); keep text
of several styles through an edit; the flowchart test (a person draws a
flowchart in the window, saves it, and OmniGraffle opens it looking the
same); a run of the evaluation tasks, which are built and wait for the
owner's word, since a run spends usage; then the window, as use directs; and
writing packages. Layout, `build` from DOT and the four checks on that list
are done.

**Any edit to a text of several styles writes it back in one**, by typing in
the window or by setting its words, font, size or colour (`retext`): the RTF
writer knows one style. Nothing warns of it yet. It is second on that list;
until it is mended, do not add anything else that rewrites a text without
weighing this.

The system's clipboard waits for Xilem to move to winit 0.31
(`Plan/15-platforms.md`, "Clipboard"): do not build a Wayland clipboard layer
by hand.

## What comes next

See "Where things stand" above and `Plan/17-roadmap.md`, "What to do next".
