# Pitfalls

Traps met once and worth not meeting again: in tools, in the shell, in fonts, in cargo. Worth a look before a scripted change to many files, and whenever something fails for no reason that can be seen.

These notes were a section of `CLAUDE.md` until 4 December 2026, when that file was cut down to what every session needs. They are kept as they were written. Add to them the day a thing is learned.

- **A backslash, `u` and four hex digits typed into a file through a tool call is decoded into one character on the way.** RTF is full of these. Build them indirectly (in Python, `chr(92) + "u" + digits`; in Rust, the brace form or `concat!`), then grep the file to check they survived.
- RTF writes non-Latin text as bytes in the character set of the current font (`fcharset` 128 is Shift-JIS, and its second byte can be a backslash). The reader decodes runs of byte escapes as a whole with `encoding_rs`. The corpus test over OmniGraffle's Japanese, Korean, Chinese and Russian samples is what caught this.
- XML plists cannot hold control characters (Python's `plistlib` refuses) or UIDs; the hostile fixture is a binary plist for that reason.
- In zsh, an unquoted variable is not split into words. Drive loops over commands from Python.
- **RTF says a font's size in half points** (`\fs73` is 36.5 points), so a size that is not a whole or half point (36.4, from making sizes 1.3 times larger) is written into a shape's words as the nearest half point, while the shape's own `FontInfo` keeps what was given; a brand made from such a document then has a style that no longer matches what it was made from (`a_brand_is_made_from_a_document_for_a_person_to_prune` failed so, 4 December 2026). Give sizes in half points.
- **`serde_json` is in the build** (since 4 December 2026, by RaTeX), and it lets an integer be compared with a JSON value, so `assert_eq!(list_of_ids, [])` no longer knows what kind of empty list it means and does not compile ("type annotations needed", `i64: PartialEq<_>`). Write `Vec::<i64>::new()`.
- Dependencies are optimised in dev builds (`[profile.dev.package."*"]`) because the tests parse the whole corpus.
- **A test that reads the machine's fonts must hold on both machines.** `a_family_is_listed_once_whatever_its_weights` was written on Linux and failed on the Mac (4 December 2026), which has Arial Black, a family of one face that calls itself so, beside Arial. The test now lets a family with a weight in its name stand beside the other only where its own faces name it as their family.
- **OmniGraffle's own documents hold color components a hair over 1** (`\c100001` in an RTF color table, in its German Mind Map). The RTF reader holds a component to 0 to 1 (`end_expanded_color`), so that a text read, written and read again is the same.
- `rustfmt` rewraps code, so text copied from an earlier edit may no longer match the file. Before a scripted replacement, look at the lines as they are now; and make a script check every pattern before it writes anything, or a failure half way leaves some files changed and others not.
- `sips --cropOffset 0 0` crops from the centre, not the corner; use `1 1`. `sips -s format png file.pdf` rasterises a PDF, which is how PDF output was looked at.
- To see OmniGraffle's picture of a flat document: the `!Preview` dictionary's `data` is a JPEG. For a zipped one it is the entry `preview.jpeg`. Write such pictures to the scratch folder, never into the repository.
- Clippy's `large_unopt_stack_frames` fired on the CLI's `Subcommand` derive each time a command was added, however many variants were boxed. It is now allowed for that crate alone, in its `Cargo.toml`, with the reason beside it.
- A word too long for its line is broken (Parley's `OverflowWrap::BreakWord`), as OmniGraffle breaks it, except where text follows an outline (`layout_in`), where the word is tried lower down first.
- After the project's folder is moved or renamed, tests that open `corpus/` fail with missing files: the path is baked into the test crates and cargo does not notice. `cargo clean -p` each `diagrand-*` crate and build again.
- In clap, `allow_hyphen_values` on a positional that takes several values swallows the options after it (`--dry-run` became an object's name). Use it only on options.
- `env!("CARGO_TARGET_TMPDIR")` exists only in integration tests (`tests/*.rs`), not in unit tests inside a binary crate.
- **Masonry: `request_paint_only` does not run `post_paint`.** A widget that draws over its children asks `request_post_paint` (4 December 2026, `DragList`).
- **`Canvas::find` walks the canvas: never call it inside a loop over the canvas** (4 December 2026). It once also went on walking after it found what it sought. `settle` called it for each end of every line, through `touched`, and moving one shape on a canvas of 6,000 graphics took 196 ms. Gather what is wanted in one walk first (`within` in `arrange.rs`), or keep an index.
