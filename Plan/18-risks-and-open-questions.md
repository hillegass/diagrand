# 18 — Risks and open questions

## Decisions made

Decided on 2026-11-30, but for the last five rows, which are later and dated.

| Decision | Consequences in the plan |
|---|---|
| **Build on Xilem's `main` branch**, at a pinned commit | The project depends on a git revision, not a crates.io release, and rebases deliberately ([08-gui-shell-xilem.md](08-gui-shell-xilem.md)). |
| **OmniGraffle's shape and arrowhead outlines are not reused** | Every outline is drawn for this project. Shapes keep OmniGraffle's names, because the file format refers to shapes by name, and are made recognisably the same shape; they are not traced point for point ([05-rendering.md](05-rendering.md)). |
| **OmniGraffle's bundled documents are not reused** | They are not committed, and nothing derived from them (pictures, text listings) is committed either. Tests that use them read them from an installed copy of the application, on a machine that has one. Diagrand ships its own stencils and templates ([11-stencils-templates-styles.md](11-stencils-templates-styles.md), [16-testing-and-oracle.md](16-testing-and-oracle.md)). |
| **The licence is MIT** | See "Licence" below. |
| **Diagrand may be better than OmniGraffle** where the two could differ | See "Where Diagrand may differ" below. |
| **Text layout need not match OmniGraffle's exactly** | Line breaks and glyph positions may differ; see risk 2. Tests compare text by content and style, not by position. |
| **The repository stays private** | Research notes that describe OmniGraffle's files and behaviour can live in the repository. Widgets intended for upstream would be published separately, by a deliberate step. If the repository is ever opened, the notes under `research/` are reviewed first. |
| **The name is Diagrand** (1 December 2026) | It was diagrat. The interface uses none of Omni's names, icons or artwork; feature names such as "stencil" and "magnet" are ordinary words. |
| **Pictures need to be close to OmniGraffle's, not identical** (1 December 2026) | The kind of thing, its place and its size are got right; the last pixel is not chased. Fidelity scores are floors, not targets. |
| **Development moves to Linux** (2 December 2026) | Enough is known of OmniGraffle that the work need not sit beside it. The Mac is kept for the oracle, and questions for it are asked in batches ([17-roadmap.md](17-roadmap.md), "What to do next"; [15-platforms.md](15-platforms.md), "Moving to Linux"). |
| **The application itself is not inspected** (2 December 2026) | No class dumps, no strings from its binaries. What is known of OmniGraffle comes from the files it writes, its manual, and what it does with a document when a person opens and saves it. |
| **On Linux, Wayland only: X11 is not supported** (2 December 2026) | Nothing is built, tested or worked round for X11. The clipboard layer needs one implementation on Linux, not two; drops from other programs wait for winit 0.31 and need no patch of ours; the first sitting on Linux tries Wayland compositors and nothing else ([15-platforms.md](15-platforms.md)). |
| **Graphviz is left out for now** (2 December 2026) | Diagrand's own layout engine is built first, and has to exist anyway, since Graphviz could never be required. Whether to run Graphviz's programs where they are installed is looked at again once ours can be judged on real diagrams ([12-automatic-layout.md](12-automatic-layout.md)). So for now Diagrand starts no other program at all. Reading and writing DOT files is another matter and stays: it is a text format and needs nothing of Graphviz's. |

### Licence

Diagrand is MIT-licensed. What follows from that:

- Dependencies must be under permissive licences. Xilem and Masonry are Apache-2.0 only, which an MIT project may depend on; binaries must then carry the Apache notices. Most other crates in the plan are dual MIT and Apache-2.0.
- The dependencies in use today are MIT or Apache-2.0, with a few under other permissive licences that the allow-list must name: Unicode-3.0 (the ICU4X crates, which Parley needs), Zlib, ISC, BSL-1.0, BSD-2-Clause and BSD-3-Clause.
- Copyleft crates are excluded. `cargo deny` enforces an allow-list in CI. One force-directed layout crate found during research is AGPL and is not used.
- Graphviz is under the Eclipse licence. Diagrand only runs it as a separate program when the user has it installed, and never links or bundles it.
- Bundled fonts must be under licences that allow redistribution, such as the Open Font License.
- Widgets offered upstream to Xilem are contributed under that project's Apache-2.0 terms, which the author of the code is free to do.

### Where Diagrand may differ

Agreement with OmniGraffle is no longer the goal in itself. File compatibility
still is, and that sets the limits on an improvement.

| Rule | Example |
|---|---|
| A document OmniGraffle wrote must still open in Diagrand looking as it did in OmniGraffle. | Opening a file never re-routes its lines or re-flows its layout. Improvements apply to what the user does next. |
| A document Diagrand writes must still open in OmniGraffle, and look the same there. | A line routed around an obstacle is saved with explicit midpoints, which OmniGraffle draws as given. |
| An improvement that the file format cannot express is not saved as geometry OmniGraffle would redraw differently. | It is offered as a command that produces ordinary, saveable results, or it is not built. |
| Each deliberate difference is written down. | A list of intended differences sits beside the tests, so the oracle comparison reports only unintended ones ([16-testing-and-oracle.md](16-testing-and-oracle.md)). |

Improvements the plan already contains or now allows:

- lines that route around shapes, as an option ([07-lines-and-connections.md](07-lines-and-connections.md));
- automatic layout judged by its own quality, not by matching OmniGraffle's results ([12-automatic-layout.md](12-automatic-layout.md));
- stable, documented rules for showing a non-tree diagram as an outline;
- the diagram checks, the command-line tool and live control by Claude ([14-cli-for-claude.md](14-cli-for-claude.md));
- one edition, with no Standard and Pro split.

## Decisions still open

None. The two that were open were settled by the owner on 2 December 2026,
and are in the table above.

One loose end remains: the research note on the file format
([research/file-format.md](research/file-format.md)) records some figures read
from OmniGraffle's shape data file. These are the default text rectangle of
each built-in shape, the dimensions of each arrowhead, and one arrowhead's
three-point outline. No other outline was copied. They stay for now, since the
repository is private, and are the first thing to review if that changes. I
am not a lawyer, and that deserves a real opinion before then.

## Risks

Ordered by how much they could change the plan.

### 1. The toolkit is unfinished and moving

| | |
|---|---|
| **What** | Xilem and Masonry have had no release for 13 months. Their `main` branch changes often, has no changelog, and depends on an experimental paint crate by git revision. Menus, dialogs, tabs, trees, a colour picker, a real clipboard, drag and drop and custom cursors are all missing. Toolkit development slowed sharply in mid-2026. |
| **Effect** | A large share of the GUI effort is building general-purpose widgets, and each rebase can break them. |
| **Response** | Keep everything except the shell headless. Draw from our own display list. Put the widgets in `diagrand-ui-kit`. Pin and rebase deliberately. Run the canvas and shell spikes first ([17-roadmap.md](17-roadmap.md)). |
| **Fallback** | Drop the reactive layer and use Masonry directly, or move the shell to another Vello-based toolkit. The headless core, the display list and the tools survive either move. |
| **What has happened** | The widgets it lacked were built as budgeted, in a crate fit to be offered upstream. Beyond that, three faults of the toolkit's own had to be worked round, and the event loop is now ours, copied from `masonry_winit` with the three mended ([08-gui-shell-xilem.md](08-gui-shell-xilem.md)). So moving the pin has a cost the plan did not foresee: `host.rs` must be brought into step by hand, and each workaround looked at again. All three were found on the Mac; Linux will have its own. |

### 2. Text layout differs from OmniGraffle's (accepted)

| | |
|---|---|
| **What** | OmniGraffle lays text out with Core Text. Diagrand uses Parley, often with substituted fonts on Linux. Lines will sometimes break differently. |
| **Decision** | Text does not need to match exactly. This is an accepted difference, not a defect to chase. |
| **What is still required** | The same words, fonts (or their stated substitutes), sizes, colours, alignment and fit mode. Text that fitted its shape in OmniGraffle should not be clipped or spill badly in Diagrand. |
| **Rule** | A shape sized to its text keeps its stored size when a document is opened, and is re-fitted only when its text is edited. Opening a file therefore never moves or resizes anything. |
| **Residue** | Font substitutions are reported. `diagrand check` flags text that no longer fits. Bundled free fonts keep new documents identical across machines. |

### 3. Rich-text editing is a project of its own

| | |
|---|---|
| **What** | Nothing in the stack edits styled text. It has to be built: attributed text, caret movement in bidirectional text, input methods, undo, accessibility. |
| **Response** | Ship single-style editing first, using the existing plain editor. Build the rich editor headlessly with thorough tests before it gets a widget. |
| **What has happened** | Single-style editing was shipped, and with it a loss the response did not weigh: any edit to a text of several styles, by typing or by setting a property, writes it back in one. Writing several styles is therefore brought forward, ahead of the editor, with a warning in the meantime ([17-roadmap.md](17-roadmap.md), "What to do next", 2). |

### 4. Behaviour that is not written down

| | |
|---|---|
| **What** | The manual does not specify orthogonal line routing, the curve through a curved line's points, hop geometry, snapping distances, or many defaults. The file-format research could not observe subgraphs, shared layers, multi-column tables, hops, most actions, or text on a path. |
| **Response** | The oracle. Each unknown becomes a small experiment in the real application and then a test. The corpus already holds about 970 routed line paths computed by OmniGraffle. Unknown keys round-trip as extras in the meantime. |

### 5. OmniGraffle may reject or alter what we write

| | |
|---|---|
| **What** | OmniGraffle might refuse a document Diagrand writes, or change it. |
| **State** | Tried once, on 2026-11-30, with a document of two canvases written from nothing: it opened, kept everything, and recomputed the caches we had left out ([research/reverse-oracle.md](research/reverse-oracle.md)). That is one document and one version of OmniGraffle, compared by file and not by picture. |
| **Response** | The check is repeated before every milestone, with pictures once there is a renderer. |

### 6. The renderers are young

| | |
|---|---|
| **What** | The CPU and GPU renderers are at 0.4 and state that some unsupported features panic. Bitmaps are limited to 65,535 pixels a side. There is no colour-managed output, and no CPU-only window path in Masonry. |
| **Response** | Lower effects to basic operations in the display list. Test each feature through each back end. Tile large exports. Fall back to a CPU-rendered bitmap for effects the GPU path lacks. |

### 7. The scope is very large

| | |
|---|---|
| **What** | About 250 commands, more than 20 inspectors, 14 tools, four layout engines, three export back ends and a rich-text editor. |
| **Response** | Tiers ([01-scope-and-features.md](01-scope-and-features.md)), with each milestone useful by itself. The CLI makes the product valuable before the GUI exists. Tier 4 is explicitly open-ended. |

### 8. Smaller risks

| Risk | Response |
|---|---|
| The boolean-operations crate (`linesweeper`) is an early beta with one maintainer | Only tier 4 depends on it. A polygon-based crate is the fallback, at some loss of curve quality. |
| Wayland compositors differ (decorations, clipboard, scaling) | Test on GNOME, KDE and a wlroots compositor. |
| Performance on very large documents | Snapshot caching, a spatial index, a level-of-detail rule, and a performance test in CI. |
| The Rust toolchain required is newer than distributions ship | Build with rustup; distribute binaries. |
| Accessibility of a custom canvas is entirely our work | Design the accessibility tree with the canvas, sharing code with `describe`. |
| The agent-facing output format drifts | Snapshot tests and a published schema for `--json`. |
| A document from an untrusted source carries scripts, hostile data or text aimed at Claude | Nothing in a document is executed; parsers have limits and are fuzzed; document text is quoted in CLI output ([19-security.md](19-security.md)). |

## Open technical questions

Collected from the research notes; each names how it will be answered.

| Question | How |
|---|---|
| Which keys does OmniGraffle require in a document? | **Answered in part.** Very few: see [research/reverse-oracle.md](research/reverse-oracle.md). The smallest document it will open is still unknown. |
| Does it recompute `LogicalPath` and connected end points on load? | **Answered: yes, both.** |
| Does an unknown key survive a pass through OmniGraffle? | Put one in a document and re-save it |
| The orthogonal routing rules | **Answered for the current build**: a probe it routed, all 69 lines of which ours match ([07-lines-and-connections.md](07-lines-and-connections.md)). Older builds differ and are not chased. |
| The spline used for curved lines | **Answered**: handles of 0.283305 of the span between neighbours, from the corpus paths. |
| Defaults for shadows, text padding, fill and stroke colour | **Answered**, by re-saving a document that states candidates and seeing which OmniGraffle drops ([research/reverse-oracle.md](research/reverse-oracle.md)) |
| Dash pattern numbering, cap and join codes | One document with every option, compared by picture |
| Encoding of subgraphs, shared layers, artboards, tables, hops, actions, text on a path | One small document each |
| Whether OmniGraffle's layouts equal Graphviz's | Lay out the same graphs in both |
| Rotation, flip and group-rotation composition order | Geometry export from the oracle |
| Which variables may be nested | Try each in OmniGraffle |
| How images are stored in zipped and flat files | Save one of each |
| Whether diagram styles change the canvas background | Apply one and compare |

The research notes list further gaps in their own closing sections:
[manual, part 1](research/manual-1-basics-tools.md),
[part 2](research/manual-2-inspectors-stencils.md),
[part 3](research/manual-3-export-menus.md),
[file format](research/file-format.md) and
[toolkit](research/linebender.md).

## Assumptions worth re-checking

- The toolkit facts were gathered on 2026-11-30 from the projects' repositories and crates.io. They will go stale quickly; re-check before the GUI track starts.
- The file-format reference comes from 60 documents, almost all written by Omni. Documents made by ordinary users over many years will contain things these do not. The corpus should grow with real files as soon as some are available.
- The feature inventories were extracted from the manual in bulk and have not been verified line by line against it.
