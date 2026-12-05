# The two machines

What a session needs to know on arriving at the Linux machine or coming back to it from the Mac: what git does not carry, what to do first, how to work on the window where nobody but the owner can see it.

These notes were a section of `CLAUDE.md` until 4 December 2026, when that file was cut down to what every session needs. They are kept as they were written. Add to them the day a thing is learned.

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
- The scratch folder, with the stand-in for `pkg-config`: the Mac's, and not needed where Linux builds for itself. **It is not kept from one session to the next either, and is two lines to make again** (5 December 2026): a file that begins `#!/bin/sh` and says `echo -lfontconfig`, made executable; then `PKG_CONFIG=/path/to/it PKG_CONFIG_ALLOW_CROSS=1 cargo check --workspace --target x86_64-unknown-linux-gnu` type-checks Linux from the Mac.
- **A person's own stencils**, which are in a folder of that machine's (`~/Library/Application Support/Diagrand/stencils` on the Mac, `~/.local/share/diagrand/stencils` on Linux) and in no repository; and the owner's two screenshots of OmniGraffle's stencil browser (`examples/Stencils.png`, `examples/StencilContextMenu.png`), on the Mac.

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

### After 5 December 2026: clone again on Linux

History was rewritten on the Mac that day (`CLAUDE.md`, "Git"): every commit has a new ID. The clone on the Linux machine has the old ones. **Do not pull into it and never push from it**: move what is not in git out of it (`examples/`, `corpus/local/`, the owner's two untracked documents, and **the ten `evals/tasks/*/solution.txt`, which are no longer in the repository**), clone the repository afresh from `git@github.com:hillegass/diagrand.git`, put those back, and in the new clone `git config user.email 188895+hillegass@users.noreply.github.com` before anything is committed.

### Coming back to Linux after a day at the Mac

Written on 4 December 2026, at the end of a sitting on the Mac with
OmniGraffle beside. The session there did a good deal that the Linux
machine has not seen. In order, when the work is picked up on Linux:

1. **`git pull`.** The repository was renamed `Diagrand`; the Linux clone's remote still says `diagrat`, which GitHub forwards, and `git remote set-url origin` with `Diagrand.git` in place of `diagrat.git` mends it ("The name").
2. **`cargo test --workspace`, before anything else.** Everything pushed that day was tested on the Mac alone (746 tests at the day's end, clippy and rustfmt clean); the type-check for Linux was not run from there, and CI is put off. Nothing touched was particular to a platform, so no fault is expected; but a test that reads the machine's fonts was mended that day for the Mac, and should be seen to hold on Linux still (`a_family_is_listed_once_whatever_its_weights`).
3. **Make the example again** if the owner uses it: `cargo run -p diagrand-cli --example showcase -- examples/showcase.graffle`. What it holds is written differently since that day (below).

What changed that day, which a document made on Linux before it does not have:

- **A magnet's coordinates count the shape's whole width and height as 1**, the frame at a half. A magnet placed with the Magnet tool or `add magnet` on 3 December was written with the frame at 1, and is now read twice as far from the middle of its shape; a line on it is met at the outline where it now lies beyond. The sets (`compass`, so many to a side) are unchanged, being beyond the frame either way; `corners` and `eight` are OmniGraffle's own now.
- **A canvas made flexible or without edges says which ways it grows.** One made so before that day does not, and OmniGraffle takes a canvas without edges that does not for a speck: set its sizing again (the Canvas tab, or `diagrand canvas FILE size N infinite`) to mend it. `corpus/features/flowchart.graffle` is such a document, and is left as it is, being half of a pair.
- **A label's angle to its line is in the label's `UserInfo`**, and is not read from where it was for a day: such a label made on 3 December is now an angle from the page, until it is set again.
- **Stand-alone magnets are gone.** A document that has one keeps it as what it always was in the file, a shape a point across that draws nothing, which `check` now calls invisible and which is no longer chosen by pressing where it is.
- **Document Data**: Comments is now `kMDItemComments`; comments written on 3 December under the key without its s are not shown.

What that day's work left untried with a mouse, on either machine: the Magnet tool since the unit changed (a click on a shape, and dragging a magnet); the Canvas tab's "infinite"; the Document tab in its new order. And two gaps found and not mended, neither needing the Mac: **a fixed canvas that OmniGraffle sizes in printer's pages states no size, and Diagrand reads it as having none** (`corpus/probes/sizing.graffle`, the fourth canvas: its size is the count of pages, `HPages` and `VPages`, times the paper less its margins, from `PrintInfo`); and `check` says nothing of a canvas without edges that does not say which ways it grows, which it could, with the fix.

Two more of the owner's screenshots are on the Mac alone since 5 December 2026: `examples/alignment1.png` and `examples/alignandtextpo.png`, OmniGraffle's Text Position, Geometry and Alignment over three shapes selected, the second with the canvas chosen to line up with. What they showed is built or listed in `Plan/notes/window.md`, "The inspector".

What is on the Mac and does not travel, beside what the list above says: the owner's two new screenshots of OmniGraffle in `examples/` (`documentpanel.png`, its Document inspector, and `CanvasInspectorWholeWindow.png`, the whole window with the Canvas inspector on a canvas without edges). What they showed is written where it mattered ("The window", the Document tab; and here: its Canvas inspector has four arrows on a flexible canvas, to say which ways it grows, where ours has no such thing).
