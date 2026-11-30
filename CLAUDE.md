# Diagrat: working notes

Diagrat is a clone of OmniGraffle 7 in Rust, built on the Linebender libraries
(Xilem), for Linux and macOS, with a command-line tool designed so that Claude
can read and build diagrams. The plan is in `Plan/` (start at
`Plan/README.md`); what OmniGraffle itself has taught us is in
`Plan/research/reverse-oracle.md`. This file is the short version of how to
work here.

## Decisions that are settled

These are the owner's decisions. Do not reopen them.

- Build the GUI on Xilem's `main` branch, at a pinned commit.
- OmniGraffle's shape and arrowhead outlines are **not** reused, and its bundled documents (stencils, templates, samples) are **never** copied into the repository, nor is anything derived from them (listings, pictures). Tests read them in place from `/Applications/OmniGraffle.app` and skip where it is not installed.
- MIT licence. The repository is private.
- Diagrat may be better than OmniGraffle where the two could differ, provided documents still pass between them unchanged in appearance.
- Text layout need not match OmniGraffle's exactly.
- A document is data. Nothing in one is ever executed (`Plan/19-security.md`).

## Layout

| Path | What it is |
|---|---|
| `crates/diagrat-format` | Plists and containers: zip, package, flat; XML, binary, gzip. Writes all but packages. Atomic saves. Size caps. |
| `crates/diagrat-model` | The typed document. `raw.rs` is the heart: read it before touching the model. |
| `crates/diagrat-text` | RTF to plain text and font names. |
| `crates/diagrat-engine` | `graph` (connections as a graph) and `session` (commands, snapshot undo and redo). |
| `crates/diagrat-cli` | The `diagrat` binary: `info`, `describe`, `graph` (`--dot`), `raw` (`--json`). `run()` in `lib.rs` is the whole program and returns the exit status. |
| `crates/diagrat-corpus` | Test-only: finds the test documents. |
| `corpus/` | Our own test documents. See `corpus/README.md`. |
| `Plan/` | The plan, kept in step with the code. Update it when the code departs from it. |

Dependencies point downward only: format, model, text, engine, cli. Nothing
below a front end may depend on a window system, a GPU, or Xilem.

## Commands

```
cargo test --workspace                 # everything; about 15 s
cargo clippy --workspace --all-targets # kept at zero warnings
cargo fmt --all
DIAGRAT_BLESS=1 cargo test -p diagrat-cli   # rewrite the CLI snapshots, then review the diff
python3 corpus/make_fixtures.py             # rewrite the documents OmniGraffle did not write
cargo test -p diagrat-model --test corpus -- --ignored --nocapture
                                            # report: canonical form against what OmniGraffle wrote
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
- **Three kinds of source:** `New` (made by diagrat; written canonically in full), `Absent` (the file had no such dictionary; written only if it changes), `Read`.
- **Caches are dropped when stale, not regenerated yet:** a changed line loses `LogicalPath`; changed text loses `RTFD`; a changed colour loses `archive`.
- Dictionary equality in the `plist` crate ignores key order. `Source` sorts its list of taken keys for the same reason.
- Our own `Rect` is origin and size, not Kurbo's two corners, so a width survives a move.

## What OmniGraffle has confirmed

Full account in `Plan/research/reverse-oracle.md`. The essentials:

- It opens a document with very few keys and supplies the rest. `LogicalPath`, label bounds and the stored end points of attached lines are all recomputed on opening.
- **The stored end of an attached line is where it is aimed:** the centre of the shape, or the magnet. Only orthogonal lines store a point on the outline. So moving a shape can keep straight and curved lines right without a router.
- `LogicalPath` is the path *before* trimming at outlines and arrowheads.
- It never writes a value equal to the default. The defaults, all confirmed: fill white; stroke black, width 1, cap 1, join 1; shadow draws, black at alpha 0.5, offset {0, 2}, blur 3; text padding 5 each way, centred, middle; font Helvetica Neue at 16; a label with no `Position` sits at the tail (0).
- A default is recognised only in one spelling (black as sRGB, not as a grey).
- A flat document keeps its preview in the plist under the root key `!Preview`.
- Numbers in geometry strings are written as C's `%.17g` (`geometry::format_number`).
- `Star` is an old shape name; write `AdjustableStar`.

## Learning more from OmniGraffle

The owner runs OmniGraffle by hand: I write a document, they open it and save
it under another name beside the original, and I compare the two. Do not
script their running copy of OmniGraffle without asking.

The method that worked: because defaults are never written, a *probe*
document states candidate values, one per named shape, and whatever is missing
from the saved copy was a default. Probes go in `corpus/probes/` with their
saved copies, written by `corpus/make_fixtures.py`. Keep each pair and make it
a test (`crates/diagrat-engine/tests/reverse_oracle.rs`).

`flow2.graffle` is OmniGraffle's save of `flow.graffle`. If the function that
writes `flow.graffle` changes, the pair must be made again by hand; a test
fails until it is.

## The command-line tool

- Everything that comes from a document is quoted and escaped before it is printed: text, names, canvas titles, shape names, plist keys, file names. Use `text::quote`, `quote_limited` and `handle`. A test runs every command over `corpus/hostile/` and fails on any control or text-reordering character.
- Listings are back to front, deterministic, and say what was left out and how to see it (`--all`, `--text-limit 0`).
- Errors name the bad value and list the valid ones (`Failure::hint`).

## Pitfalls

- **A backslash, `u` and four hex digits typed into a file through a tool call is decoded into one character on the way.** RTF is full of these. Build them indirectly (in Python, `chr(92) + "u" + digits`; in Rust, the brace form or `concat!`), then grep the file to check they survived.
- RTF writes non-Latin text as bytes in the character set of the current font (`fcharset` 128 is Shift-JIS, and its second byte can be a backslash). The reader decodes runs of byte escapes as a whole with `encoding_rs`. The corpus test over OmniGraffle's Japanese, Korean, Chinese and Russian samples is what caught this.
- XML plists cannot hold control characters (Python's `plistlib` refuses) or UIDs; the hostile fixture is a binary plist for that reason.
- In zsh, an unquoted variable is not split into words. Drive loops over commands from Python.
- Dependencies are optimised in dev builds (`[profile.dev.package."*"]`) because the tests parse the whole corpus.

## Git

Commit and push only when asked, and then directly on `master`; there are no
feature branches or pull requests here. Commit messages end with the
co-author line the session gives.

## What comes next

`Plan/17-roadmap.md`, "What to do next". In short: commands that move and
resize shapes (now possible without a router), then the rest of M1 (the old
single-canvas layout, `outline`, `text`, styled text from RTF, the remaining
model keys), then shape outlines and line routing.
