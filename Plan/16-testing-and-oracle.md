# 16 — Testing, and using OmniGraffle as the oracle

A clone is correct when it agrees with the original. OmniGraffle is installed
on the development Mac and is scriptable, so most of that agreement can be
measured by a machine instead of judged by eye.

## The oracle

OmniGraffle itself, on the owner's Mac, **run by hand**. The first plan was
for a harness that drove it by AppleScript and its JavaScript interface, and
exported pictures and geometry of every canvas. That cannot be had: the
owner's copy is the Standard edition, and it refuses scripting ("Scripting
OmniGraffle is a Pro feature", tried 1 December 2026). No `tools/oracle/`
exists, and none is planned.

What is done instead has turned out to be enough:

- **A probe.** Diagrand writes a document that asks a question: candidate values, one to a named shape; or a document its own commands have changed. The owner opens it in OmniGraffle and saves it under another name beside the original. Because OmniGraffle never writes a value equal to its default, and recomputes what it does not believe, the difference between the two is the answer. Each pair is kept in `corpus/probes/` and made a test (`crates/diagrand-engine/tests/reverse_oracle.rs`).
- **The pictures it saves.** A flat document it saved holds a JPEG of its first canvas, which is what our pictures of the probes are scored against (`crates/diagrand-render/tests/fidelity.rs`). It leaves shadows out.
- **The routes it saved**, in its own bundled documents and in the probes, which our router is scored against (`crates/diagrand-geom/tests/routes.rs`).
- **Its bundled documents**, read in place where it is installed and never copied: all 80 pass through the model unchanged.

It runs in two directions, as planned: what OmniGraffle wrote, we read; and
what we wrote, OmniGraffle reads, which is the only real proof that our files
are valid.

From 2 December 2026 the work is done on Linux, where there is no
OmniGraffle. The committed pairs are tests everywhere. New questions are
saved up ([17-roadmap.md](17-roadmap.md), "What to do next") and asked a
batch at a time; the tests over the bundled documents run only on the Mac.

The oracle is a development aid. Nothing in the shipped product depends on
OmniGraffle or macOS.

## The corpus

The corpus is three groups of test documents. Two are committed under
`corpus/`; the third is read in place from the installed application.

| Group | Contents | Purpose |
|---|---|---|
| *installed* (not in the repository) | The stencils, templates and samples shipped inside OmniGraffle (80 files) | Realistic, varied documents. They are Omni's content and are never committed. Tests read them from an installed copy of the application and are skipped where there is none. |
| `features/` | Small hand-made documents, one feature each: every shape, every arrowhead, each line type, each fill, text alignment cases, groups, tables, rotations | Pinpoint failures. Each is named for the feature it exercises. |
| `hostile/` | Documents a careful reader must cope with: text that would act on a terminal or pose as instructions, broken references, unknown classes | The security tests ([19-security.md](19-security.md)). |
| `legacy/` | Documents in layouts Diagrand does not read yet | Check that they are declined cleanly; later, that they are read. |
| `probes/` | Documents written to be opened and re-saved in OmniGraffle, each beside the copy it saved, to learn something from what it changes | Answer questions the manual does not. The pair on defaults is a test of the model's defaults. |
| `regressions/` | Documents that once exposed a bug | Keep fixed bugs fixed. None yet. |

So far `features/` holds two documents drawn in OmniGraffle, one flowchart
written by `corpus/make_fixtures.py` (`flow.graffle`), and that flowchart as
OmniGraffle saved it after opening it (`flow2.graffle`). The script also
writes the hostile, legacy and probe documents. The crate `diagrand-corpus`
finds all of these for the tests.

The reverse oracle has so far been run by hand: a person opens a document in
OmniGraffle and saves it under another name, and the two files are compared
([research/reverse-oracle.md](research/reverse-oracle.md)). The comparison of
`flow.graffle` with `flow2.graffle` is a test, so it also guards against the
first being changed without the second being made again.

Feature documents are generated where possible: a script creates "one of every
shape" through OmniGraffle's automation, so the corpus grows without hand work.

### What may be committed

| Material | Committed? |
|---|---|
| Documents we author, including ones saved through OmniGraffle | Yes. A document refers to built-in shapes by name and does not contain their outlines. |
| Reference pictures and geometry of our own documents that show only our own drawing (Bezier shapes, lines, text, fills) | Yes |
| Reference pictures of OmniGraffle's built-in shapes and arrowheads | No. They are pictures of Omni's outlines. Kept in a local cache on the Mac: `corpus/local/`, which git ignores. The probes `shapes2` and `arrows2` are committed with their pictures taken out. |
| Omni's bundled documents, and pictures or text listings made from them | No. Local cache only. |

The consequence is two sets of tests. Tests on committed material run
everywhere, including Linux CI. Tests that need the installed application or
the local cache run on the Mac, before each milestone.

Built-in shapes are compared with OmniGraffle's loosely: the same bounding box,
the same default text area, and recognisably the same form. They are drawn
independently, so they are not expected to match point for point, and the
comparison threshold for them is set accordingly.

## Kinds of test

| Kind | What it asserts | Runs on |
|---|---|---|
| Unit | Pure functions: geometry parsing, colour conversion, RTF conversion, shape outlines, routing | everywhere |
| Round trip | read → write → read gives an equal document, for every corpus file | everywhere; installed documents where the application is present |
| Preservation | read → write keeps every key we do not model, compared plist to plist | everywhere |
| Geometry | our computed bounds and line routes match the oracle's JSON within a tolerance; text size only loosely, since text layout need not match exactly | everywhere |
| Render | our PNG matches the oracle's PNG within a perceptual threshold | everywhere (CPU renderer) |
| CLI snapshot | `describe`, `check`, `graph` output for corpus files matches a stored snapshot. Run the tests with `DIAGRAND_BLESS=1` to rewrite the snapshots, and review the diff. | everywhere for committed documents; installed ones are only checked to list without error |
| Canonical form | A report, not a check: how the form Diagrand would write from nothing differs from what OmniGraffle wrote ([03-file-format.md](03-file-format.md)) | where the application is installed |
| Command | apply a command, then undo it, and get the original document back | everywhere |
| Property | random command sequences never panic, never corrupt IDs, always undo cleanly | everywhere |
| Fuzz | malformed plists and zips are rejected without panics or runaway memory | scheduled |
| GUI | widget behaviour through Masonry's test harness; a few end-to-end scripted sessions | Linux CI |
| Reverse oracle | files we write open in OmniGraffle and render as expected | macOS, on demand |
| Agent evaluation | Claude completes diagram tasks using only the CLI ([14-cli-for-claude.md](14-cli-for-claude.md)) | on demand |

## Comparing pictures

Pixel-exact agreement with OmniGraffle is not achievable: it draws with Core
Graphics and Core Text, and we draw with Vello and Parley. The render tests
therefore work in tiers.

1. **Geometry first.** Where a comparison can be made on numbers (outline bounds, text box size, line route points), it is made on numbers. These tests are exact and explain their own failures.
2. **Perceptual image difference** for everything else, with a per-document threshold. Text regions are masked out: text layout is not required to match OmniGraffle's, so text is checked separately, by content, font, size, colour and alignment, and by whether it still fits its shape.
3. **A visual report.** Failures produce an HTML page with the reference, our output and a difference image side by side. The same report is how a person reviews intentional changes.

Fonts are the main source of noise. Tests use a small set of freely licensed
fonts bundled in the repository, and the feature documents use only those
fonts, so the Mac and Linux lay out the same glyphs.

## Intended differences

Diagrand is allowed to be better than OmniGraffle
([18-risks-and-open-questions.md](18-risks-and-open-questions.md)), so not
every disagreement with the oracle is a bug. `tests/intended-differences.md`
lists each deliberate one: what differs, why, and which tests it affects. A
comparison that fails for a listed reason is reported separately from a real
failure, and a difference that is not on the list is treated as a bug.

Two comparisons are never relaxed: a document written by OmniGraffle must
display as OmniGraffle displays it, and a document written by Diagrand must
display in OmniGraffle as it does in Diagrand.

## Fidelity scorecard

Two scores, printed by tests and held as floors: our routes against the routes
OmniGraffle saved, kind by kind, and our pictures of the probes against its
own ([17-roadmap.md](17-roadmap.md), "Keeping score"). The owner's rule is
that a picture be close, not identical, so a score is there to show a change
for the worse, not to be driven to the top. The table once planned here, of
every corpus document rendered by both programs, needed the harness that
cannot be had.

## Continuous integration

*Begun:* `.github/workflows/ci.yml` runs `cargo fmt --check`, `cargo clippy`
with warnings as errors and `cargo test` on Ubuntu and macOS at every push to
`master`, and checks that the command-line tool has not come to depend on the
window toolkit. `cargo deny` and the headless compositor are to do.

- Linux runners build and test everything but what reads OmniGraffle's own bundled documents, which skips where it is not installed.
- Rendering in CI uses the CPU renderer, so no GPU is needed.
- The GUI tests run under a headless Wayland compositor.
- `cargo fmt`, `cargo clippy` and `cargo deny` (licences and advisories) gate every merge.
- The probes' saved copies are made only by the owner, by hand, on the Mac.
