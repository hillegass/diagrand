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
Say which version it was seen at and where our code shows it. It was checked against
Xilem 0.5.0 and the projects' issue trackers on 5 December 2026 (its section
"Checked on 5 December 2026"), when the owner meant to share it:
`Plan/21a-for-linebender-summary.md` is the page to send and
`Plan/21b-for-linebender-issues.md` the same as issues to enter. Nothing is
sent to them without the owner saying so.

`Plan/22-suggestions-for-ratex.md` is a third, begun on 4 December 2026 at the
owner's request: the same for RaTeX, which sets Diagrand's equations, kept
the same way and sent only on the owner's word.

## The notes

This file is what every session needs. The rest of what has been learned is
in `Plan/notes/`, one file to an area, and **the file for an area is read
before that area is changed**: the rules in it were each learned the hard
way, and many are the owner's own, with their dates.

| Before changing | Read |
|---|---|
| The window: `diagrand-app`, `diagrand-ui-kit`, `diagrand-masonry-extras` | `Plan/notes/window.md` (long: read the heading concerned) |
| How the model reads or writes a document | `Plan/notes/model.md`, `Plan/notes/omnigraffle.md` |
| Outlines, routes, colors, images, pictures | `Plan/notes/drawing.md` |
| A command of the engine's, a property, layout | `Plan/notes/changing-documents.md` |
| The `diagrand` command | `Plan/notes/command-line.md` |
| Anything, when it fails for no reason to be seen | `Plan/notes/pitfalls.md` |
| On arriving at a machine | `Plan/notes/machines.md` |
| Before saying that a thing works, and when work is finished | `Plan/notes/standing.md` |
| To find where a thing is, module by module | `Plan/notes/layout.md` |

What OmniGraffle has taught, run by run, is `Plan/research/reverse-oracle.md`;
`Plan/notes/omnigraffle.md` is the short of it.

**Whatever is learned that the next session needs is written down the day it
is learned**, in the notes file for its area; in this file only if every
session needs it. The conversations and the notes Claude keeps for itself on
one machine do not travel to the other: these files, through git, are all a
new session has.

An older note, a comment in the code or a commit that cites a section of
`CLAUDE.md` by name ("The window", "Drawing", "Where things stand",
"Pitfalls") means the notes file of that name.

## Where the work is done

The project began on the owner's Mac, beside OmniGraffle. **From 2 December
2026 most of the work is done on Linux** (the owner's decision: enough is now
known of OmniGraffle). What follows from that, wherever this is being read:

- **On Linux the window has been opened, and little more.** On 2 December 2026 it came up on the owner's Linux machine (Pop!_OS 26.04, the COSMIC desktop, Wayland), drew its document, and "looks great", in the owner's words; several windows opened; closing by the title bar's ✕ and by Ctrl+W works, and so does the question about saving. Two faults were found that first day and mended: a window with changes could not be closed (the question needed a program, zenity, that was not installed), and Ctrl+W did nothing (there was no Close command). Everything else in `Plan/15-platforms.md`, "Moving to Linux", is still to be gone through by hand. Where these notes say a thing works in the window, they mean on the Mac unless they say otherwise. The three toolkit faults mended in `host.rs` were the Mac's.
- **OmniGraffle is on the Mac only.** Tests that read its bundled documents skip on Linux (the 80 documents passing through unchanged, its samples in other scripts, the route scores over its documents): before trusting a change to how the model reads or writes, or to the RTF reader, have them run on the Mac. A question for OmniGraffle is added to the list in `Plan/17-roadmap.md`, "What to do next", and asked when the owner is next at the Mac; a probe can be written on either machine.
- **Each machine can only type-check for the other.** On Linux, `cargo check -p diagrand-app --target aarch64-apple-darwin` type-checks the window for the Mac, its code for the system's menu bar included (the target is installed: `rustup target add aarch64-apple-darwin`; done 3 December 2026, when it passed and CI could not run); it cannot link or run it. On the Mac, `Plan/notes/window.md`, "The other machine", says how to check Linux.
- The scratch folder's stand-in for `pkg-config`, and the paths under `/Applications`, are the Mac's.

## On arriving at a machine

`git pull`, then `cargo test --workspace` before anything else: what was
pushed from the other machine was tested there alone. `Plan/notes/machines.md`
says what git does not carry and what else to do; `Plan/notes/standing.md`
and "What comes next", below, say where the work is.

## Working with the owner

What the sessions on the Mac learned of how the owner works, beyond the
decisions below:

- **The owner watches how much is spent.** Work economically: read the part of a file that is needed, do not send out helpers for what a search does, and never run the evaluation tasks or anything else that spends on a model without being told to.
- **"Commit and push" is said when it is wanted**, and nothing is committed before. When work is finished, say that it is not committed.
- **Asked to think a thing over before writing code, answer and stop.** The owner then says which way to go, usually in a few words ("Short form. Go ahead and implement it.").
- **The owner tries things in the window and says what was wrong in a sentence.** Each such sentence has been a rule since, and is written into `Plan/notes/window.md` with its date. Keep doing that.
- **Say plainly what has not been seen.** Nearly everything in the window is verified by tests that need no screen; the owner wants to know which things nobody has yet tried with a mouse.
- **The notes, the plan, comments and commit messages are in plain words**, in the manner of the rest of this file. Keep to it.
- **Spelling is American: color and colors** (the owner's rule, 2 December 2026), in code, in what the program says, in the notes and the plan. The British spelling is left only where it is a name that must not exist (tests that `fill.colour` and `colour` are refused and suggestions offered) and in the corpus, where a shape is named "linear no end colour" in documents that must stay as OmniGraffle saved them.
- The owner's name, address and home folder are private: they go to no outside service, and the address and home folder in no document that is committed. **Of the name in the repository the owner said, on 4 December 2026, "I don't care about my name showing up"**, when asked whether to rewrite the history that has it (`test.graffle` and `moved-routed2.graffle` before that day): the history is left as it is, and a copy OmniGraffle saved need not be held back for the name alone. The home folder's path is still taken out (a canvas's `OutlineStyleURL`).

**Equations** were thought over with the owner on 4 December 2026: a shape marked "Equation" has its words taken as LaTeX and drawn as an equation, edited in a panel with a preview. The design, the owner's five decisions and the engines looked at are in `Plan/20-better-than-omnigraffle.md`, section 6. **The trial of the engine was made the same day, at the owner's word, and RaTeX passed it** (`spikes/equations/`, outside the workspace; what it found is in that section, "The trial"; the examples are `Plan/equations.txt`), **and most of it was built** (`diagrand-math`; `equation=yes`; a tick in the inspector's Font part). What is built and what is not is at the head of that section; the panel to edit one in was built the same day, at the owner's word, and nobody has yet tried it with a mouse.

Offered to the owner and not yet asked for (do not build them unasked):
the Document tab's Comments as a box of several lines, and its lists as one
list under a pop-up that chooses which, as OmniGraffle has them; arrows in
the Canvas tab to say which ways a flexible canvas grows; writing a key small
only where it is pressed by itself, and with a capital wherever a modifier is
held; Geometry higher up in the inspector than OmniGraffle has it; curved
lines from the command line's `connect` and `add line` too (only the
window's line tool draws them curved); `diagrand canvas FILE background
COLOR`; the handles of OmniGraffle's Bezier lines, shown and dragged at a
point chosen; what OmniGraffle's Geometry and Alignment have that ours have not (5 December 2026: what a resize scales, the middle put on the grid, spreading over the canvas; `Plan/notes/window.md`, "The inspector"); and, offered on 3 December 2026 and put aside for magnets, the
rest of the window's list in `Plan/17-roadmap.md` (submenus, export at
several sizes, handles for turned groups; print the owner set aside on
4 December 2026). And of the stencil library, offered on 5 December 2026
(`Plan/notes/window.md`, "The stencil library", has the list): names beside
the pieces, something following the pointer over the panel, keeping a piece
in hand, Recents, managing stencils from their rows, and `diagrand` adding a
selection to a stencil. **A placed piece is not given the document's brand**
(the owner's decision that day): do not offer it again.

## Rules that hold everywhere

Each is said in full, with its reason, in the notes file for its area.

- **A document nobody touched is written back as it was, and an edit changes only its own keys.** The model's ways of keeping that (`raw.rs`, every `source`) are not to be worked round.
- **A document is data.** Nothing in one is executed; everything printed from one is quoted (`text::quote`, `quote_limited`, `handle`); a name from a file shown in the window goes through `shown`.
- **Every outline is ours.** Nothing of OmniGraffle's bundled documents is copied into the repository, nor anything derived from them; tests read them in place and skip where it is not installed.
- **What must survive OmniGraffle is kept in a `UserInfo`**, the document's or a graphic's. It drops a key it does not know anywhere else.
- **A document changes only by the engine's commands**, on a `Session`: what a drag does and what `diagrand move` does are the same thing. A command that changes geometry settles the canvas (`arrange::settle`).
- **A new settable property is one entry in `PROPERTIES`; a new check is one in `CHECKS`; a new thing to do in the window is a `Command`.** Objects are found by `edit::resolve` and nothing else.
- **A canvas's sizing is set by `Canvas::set_sizing`**, which says which ways it grows; OmniGraffle takes a canvas without edges that does not say for a speck.
- **Only `diagrand-app`, `diagrand-ui-kit` and `diagrand-masonry-extras` may depend on Xilem, Masonry, winit or wgpu.** `cargo tree -p diagrand-cli | grep -E 'xilem|masonry|winit|wgpu'` must print nothing.
- **Claude cannot see the screen and does not capture it**, and does not script the window's menus or dialogs. The program is started only briefly, to see that it comes up. Look at the pictures the tests paint before asking the owner to look at the window.
- **A test never runs a command that makes a file dialog, and never saves over the corpus** (`open_copy` opens a copy).
- **No test compares the pixels of words**: they depend on the machine's fonts. A test that reads the machine's fonts must hold on a Mac and on Linux.
- **When a command of the tool's is added or changed, the skill is changed** (`skills/diagrand/SKILL.md`; a test holds it).
- **Each sentence the owner says of the window is a rule from then on**, and is written into `Plan/notes/window.md` with its date.
- **Say plainly what nobody has seen.** Nearly everything in the window is verified by tests that need no screen.

## The name

The project was called diagrat until 1 December 2026, when the owner renamed
it. Write **Diagrand** where it is a name people read (prose, menus, window
titles) and **`diagrand`** where it is typed or is an identifier (the command,
crates, paths, the stem of environment variables).

One thing still carries the old name, on purpose, and one did until lately:

- The test documents in `corpus/` say `Creator: diagrat`, and so does `corpus/make_fixtures.py`, so that the documents stay byte for byte as they are and the copies OmniGraffle saved of them still match. Leave them.
- The GitHub repository was `diagrat`, then `Diagrand`, and **since 5 December 2026 it is `hillegass/diagrand`, and public**: the owner deleted the old one and made a new one that day, written small because a repository's name is typed. A clone's remote is `git@github.com:hillegass/diagrand.git`; GitHub does not mind the case of the old URL, but a clone made before that day has the old history and is to be made again ("Git").

## Decisions that are settled

These are the owner's decisions. Do not reopen them.

- Build the GUI on Xilem's `main` branch, at a pinned commit.
- OmniGraffle's shape and arrowhead outlines are **not** reused, and its bundled documents (stencils, templates, samples) are **never** copied into the repository, nor is anything derived from them (listings, pictures). Tests read them in place from `/Applications/OmniGraffle.app` and skip where it is not installed.
- MIT licence. The repository is public (since 5 December 2026).
- Diagrand may be better than OmniGraffle where the two could differ, provided documents still pass between them unchanged in appearance.
- Text layout need not match OmniGraffle's exactly.
- Pictures need to be close to OmniGraffle's, not identical. Get the kind of thing, its place and its size right; do not chase the last pixel or the exact curve.
- A document is data. Nothing in one is ever executed (`Plan/19-security.md`).
- OmniGraffle the application is not inspected: no class dumps, no strings from its binaries (2 December 2026). What is known of it comes from the files it writes, its manual, and what it does with a document a person opens and saves.
- **On Linux, Diagrand is for Wayland. X11 is not supported** (2 December 2026). Nothing is built, tested or worked round for X11, and a fault that shows only there is not a fault to mend. The toolkit's windowing library can still speak X11, since we build it as it comes; whether to build it without is to be looked at on Linux (`Plan/15-platforms.md`, "Display servers").
- Graphviz is left out for now (2 December 2026): automatic layout is our own, and Diagrand starts no other program. Reading and writing DOT files is not Graphviz and stays in the plan. To be looked at again once our own engine can be judged on real diagrams.

## Layout

The short of it; `Plan/notes/layout.md` says what is in each, module by module.

| Path | What it is |
|---|---|
| `crates/diagrand-format` | Plists and containers (zip, package, flat), read and written. Atomic saves, size caps. |
| `crates/diagrand-model` | The typed document. `raw.rs` is the heart. |
| `crates/diagrand-text` | RTF read and written, text with its styles, layout with Parley. |
| `crates/diagrand-geom` | Outlines of shapes and arrowheads, lines (aim, route, cut), frames, magnets. |
| `crates/diagrand-math` | Equations: LaTeX set by RaTeX, with KaTeX's fonts built in, turned into outlines. |
| `crates/diagrand-render` | A canvas to a display list; SVG, PNG, PDF; images; colors. |
| `crates/diagrand-engine` | Commands on a session, with undo: arranging, making, layout, brands, stencils, properties, `check`, `diff`, what is at a point, saving. |
| `crates/diagrand-cli` | The `diagrand` binary. `run()` in `lib.rs` is the whole program. |
| `crates/diagrand-masonry-extras` | Widgets Masonry lacks, kept fit to give to Masonry: depends on Masonry and nothing else. |
| `crates/diagrand-ui-kit` | Those widgets as Xilem views, the theme, the system's menu bar on macOS. |
| `crates/diagrand-app` | The window. |
| `crates/diagrand-corpus`, `corpus/` | The test documents, and the crate that finds them (`corpus/README.md`). |
| `crates/diagrand-evals`, `evals/` | The evaluation tasks. A run is made only when the owner says. |
| `skills/diagrand/SKILL.md` | The Claude Code skill that teaches the tool. |
| `packaging/macos/make_app.py`, `packaging/macos/Icon/` | Makes `Diagrand.app` on a Mac. |
| `Plan/` | The plan, kept in step with the code, and the notes (`Plan/notes/`). |

Dependencies point downward only: format, model, then text and geom, then math, then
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
target/debug/diagrand render examples/showcase.graffle --canvas 1 -o docs/showcase.png
                                            # the showcase's first canvas as a picture; the README shows instead a screenshot
                                            # of the window, docs/screenshot.png (5 December 2026), taken again by hand
python3 corpus/make_fixtures.py             # rewrite the documents OmniGraffle did not write
python3 corpus/clean_copy.py FILE...        # take the home folder's path out of a copy OmniGraffle saved
python3 packaging/macos/make_app.py         # on a Mac: target/app/Diagrand.app, built, with its icon, signed for that Mac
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

## Git

Commit and push only when asked, and then directly on `master`; there are no
feature branches or pull requests here, unless the owner asks for one: on
5 December 2026 the owner asked for a branch for stencils and the stencil
library's panel, which was `stencils`; it was merged into `master` that
evening at the owner's word, by a fast-forward, and work goes on on
`master` as before. Commit messages end with the
co-author line the session gives.

**History was rewritten on 5 December 2026**, at the owner's word, before the repository was made public: every commit's author and committer address is now the owner's GitHub no-reply address (`188895+hillegass@users.noreply.github.com`), where it had been a real one. Nothing else changed, but every commit has a new ID, so an ID written down before that day names nothing; the three the notes cited were changed to the new ones. **Commits are made with the no-reply address from now on**: this clone's own `user.email` says so (`git config user.email`, set in the repository, the machine's own setting left alone), and a clone anywhere else must be given the same before anything is committed there. **The clone on the Linux machine has the old history**: clone it again, do not pull into it and never push from it. **It was rewritten a second time the same day**, before the first push to the new, public repository: the ten solutions of the evaluation tasks were taken out of every commit, and so were the rows of a table in `Plan/research/file-format.md` that listed OmniGraffle's bundled documents by path (and with them the home folder's path, which three of the rows had). The solutions are on the owner's machines, beside their tasks, in files git passes over (`evals/README.md`). **The repository is public: nothing private, and nothing derived from OmniGraffle's documents, goes into a commit, since a commit can no longer be taken back.** Two backups of the history as it was are beside the repository on the Mac (`diagrand-before-address-rewrite.bundle`, `diagrand-before-second-rewrite.bundle`), for the owner to delete.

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

**A copy OmniGraffle saved was committed with the owner's name in it**: `corpus/probes/moved-routed2.graffle` had it as `Modifier` from commit `11038bb` until it was found and changed on 4 December 2026. It is still in that file's history, and in `test.graffle`'s, which the owner chose to leave ("Working with the owner"). The check that found it: `git ls-files | while read f; do grep -a -l -i NAME "$f"; done`, with the owner's surname for NAME; run it before every commit that adds a document.

Before committing a document OmniGraffle saved, run `corpus/clean_copy.py`
over it, which takes out the home folder's path, and check it for the owner's name
and home path, and for a picture of OmniGraffle's own shapes (see `Plan/notes/drawing.md`).

## What comes next

See `Plan/notes/standing.md` and `Plan/17-roadmap.md`, "What to do next".
As things stood late on 4 December 2026, on Linux:

- **Everything of 4 December is committed and pushed.** What was built that day, and that the owner has tried with a mouse almost none of what came after the error band, is in `Plan/notes/standing.md`, its two paragraphs for that evening.
- **On 5 December 2026, on the Mac, the inspector's Text Position, Geometry and Alignment were laid out as OmniGraffle's are** (`Plan/notes/window.md`, "The inspector"), **and the sidebar's search made to read all of an object's words**; 842 tests then. Committed and pushed that day, and tried by nobody with a mouse.
- **The line tool marks what it is over** (the owner's design, 5 December 2026; `Plan/notes/window.md`, under Magnets): what a line could be drawn from, and then what it could end on, outlined in the magnets' color with its magnets shown. 844 tests then. Committed and pushed that day, and tried by nobody with a mouse.
- **Brands are edited as text on a sheet, beside a specimen of the brand** (File ▸ Edit Brands…; the owner's design, 5 December 2026; `Plan/notes/window.md`, "Colors and brands"; `brand_sheet.rs`). The owner tried it ("It looks great"); renaming and deleting a brand there, and a press on a remark or on the specimen selecting its lines, were added after, and the owner tried the sheet again ("It worked great"). Committed and pushed that day. **Add to brand in the color panel keeps the comments in a brand's file** (the same day, after): 857 tests pass; committed and pushed that day, and not tried with a mouse.
- **Quit hung for up to a minute after a change, and is mended** (5 December 2026; `Plan/notes/pitfalls.md`: never put a thread to sleep on the toolkit's runtime). The owner quit again afterwards and reported only the toolkit's two warnings about the closed window, which are harmless.
- **Stencils and the stencil library are built, and merged into `master`** (5 December 2026, on the Mac, at the owner's word, from the branch `stencils`, which is left where it was; 880 tests). `Plan/notes/window.md`, "The stencil library", is the whole of it: four stencils that come with the program and a person's own from a folder; `diagrand stencils` and `diagrand place`; the fifth button at the right of the window, whose panel is the outline of stencils above and the pieces of the canvas selected below; a piece dragged onto the canvas, or pressed and then the canvas pressed, as a tool in hand (`Mode::Place`); Load Stencil…, Create Empty Stencil, Edit Duplicate, Delete, and Edit ▸ Add Selection to Stencil…; a piece's pictures brought with it. **The owner tried it that evening** and had it changed: the panel is now two parts with a bar between that slides and has a gear, and the drag was found "not bad"; what was built after that trial has been seen by nobody, and that part of the notes ends with it. The same night, at the owner's word: the check `isolated` is gone, the Check panel is pale yellow, a window has a least size, and Fit in Window is clear of the corner. The README has a row for stencils and the two commands.
- **A piece put down on a shape takes its place, and Arrange ▸ Swap exchanges two things** (5 December 2026, at the owner's word, after a look at Lucidchart and draw.io: `Plan/23`, 16, and `Plan/research/lucidchart-and-drawio.md`; `diagrand replace` and `diagrand swap`; 886 tests). The owner tried replacing and had it changed, sentence by sentence; the rule as it stands is in `Plan/notes/window.md`, "The stencil library", and the owner tried its last forms with a mouse that night, and Swap ("Swap works beautifully!"). Committed and pushed that night. **The matrix** (`Plan/23`, 36) is designed with the owner and waits for the word to build it.
- **A piece put down on a line goes into it** (5 December 2026, late; `Plan/23`, 15, the owner's design; `Command::Insert`, `diagrand insert`; 889 tests): the line becomes two alike, joined to the piece. `Plan/notes/window.md`, "The stencil library", has the rule. Committed and pushed that night, and tried by the owner ("It is lovely").
- **The smart guides also find even gaps and even sizes, win over the grid, and line up a piece in hand** (5 December 2026, later still; `Plan/23`, 17, as the owner shaped it; `tool/guides.rs`; View ▸ Smart Guides and View ▸ Snap to Grid; 893 tests). `Plan/notes/window.md`, under "Smart guides", has the rules. Tried by the owner ("I love it"), committed and pushed that night; the switch is not remembered between runs, the program keeping no preferences yet.
- **`Plan/24-preferences.md`** is a list, begun 5 December 2026 at the owner's word, of what preferences might hold when the program has them ("Let's not do it now"). Add to it whatever turns out to be forgotten between runs; build none of it unasked.
- **The window, as use directs**, is the standing work (the roadmap's 7): the owner tries things and says what is wrong in a sentence. A session at the mouse is owed: Check Diagram, the style buttons while typing, the layer's menu, autosave after a crash (change something, wait a minute, `pkill diagrand-app`, start it again).
- **`Plan/23-what-diagrand-could-become.md`** is the owner's list of where Diagrand might go; 1 (the command line kept whole), 3 (Check Diagram) and 6 (autosave) are built, and nothing else in it is agreed. Do not build from it unasked.
- **The command line has every engine command**, held by `parity.rs`: a new engine command does not compile until it is given its form there or said to be the window's alone.
- **Waiting for the owner's word, and not to be started unasked**: a run of the evaluation tasks; CI, which is disabled on GitHub at the owner's word (`gh workflow enable CI` turns it on again).
- **Set aside by the owner** (4 December 2026): the style tray, and printing (a PDF is exported and printed).
- **The tests over OmniGraffle's own documents were run on the Mac on 5 December 2026 and passed**, after writing was made faster on Linux the day before (`Plan/notes/model.md`, its last rules). **At the next sitting at the Mac with OmniGraffle open**, what is saved up in `Plan/17-roadmap.md`, "Saved up for OmniGraffle": what key a canvas's note is kept under, and how a background picture is kept; line hops and inner shadows; a double line drawn with an arrowhead; whether Natural Size and Make Same Size keep the middle; whether a group turned over turns its magnets; pictures and reversed lines as Diagrand now writes them; what "Route from object centers" writes; whether OmniGraffle opens a package Diagrand wrote. None is pressing.
