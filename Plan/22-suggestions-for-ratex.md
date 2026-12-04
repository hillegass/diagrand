# 22 — Suggestions for RaTeX

A running list of what building Diagrand's equations on RaTeX has taught us
that its author might want to hear: faults, things that are missing, parts
of the interface that led us astray, and what worked well enough to say so.
Begun on 4 December 2026, at the owner's request, the day RaTeX was tried and
built in (Plan/20, section 6).

**Add to it as work goes on**, the day a thing is met, while what happened is
still exact. A suggestion is not ready to send just because it is here.

## How to read an entry

- **Seen at** says which version: `ratex-parser`, `ratex-layout`, `ratex-types`, `ratex-font` and `ratex-katex-fonts` 0.1.16, pinned exactly in the workspace `Cargo.toml`, on Linux, unless it says otherwise.
- **None of these has been checked against the project's `main` branch or its issue tracker** (`github.com/erweixin/RaTeX`). Each may be mended, planned or reported already. Check before sending one.
- **Where** points at our code or our test, which is the evidence.
- We are one application, using a small part of RaTeX: parsing, layout and the display list, with glyphs turned into outlines by us. Some of these are surely our misunderstanding.
- Nothing is sent without the owner's word.

Each has a state: **to check**, **ready**, **sent** (with where), **settled**.

## Faults and gaps

### Nothing limits how large what is set may be

| | |
|---|---|
| **What happens** | `validate_layout` limits how much is drawn, and the parser how deep and how long expansion goes, and every hostile input we tried was refused or set quickly. But `\rule{1000000em}{1000000em}` and `x\hspace{1000000em}x` are set, in half a millisecond, as boxes a million ems across. A program that makes a picture of that, or a window that fits it, is then asked for something absurd. |
| **What we do** | Refuse anything wider, taller or deeper than 1,000 ems after layout (`MAX_EMS` in `crates/diagrand-math/src/lib.rs`). |
| **Suggestion** | A limit on dimensions in `validate_layout`, or on what `\rule`, `\hspace`, `\kern` and their kin accept, as KaTeX's `maxSize` option does. |
| **Where** | `what_a_hostile_document_might_hold_is_refused_quickly` in `crates/diagrand-math/src/lib.rs` |
| **State** | to check |

### Characters the fonts lack take two layouts to set

| | |
|---|---|
| **What happens** | `layout_with_fallback_metrics` sets words in scripts KaTeX's fonts lack, given the measurements of the font that will draw them. But which characters those are is learned only by laying out once and looking for glyphs that cannot be found; then the measurements are had and the whole is laid out again. |
| **What we do** | Exactly that: set once, gather what is missing (`lacking`), measure it with the machine's fonts (`fallback`), set again (`set_anew` in `crates/diagrand-math/src/lib.rs`). |
| **Suggestion** | A function that says, from the parse, which characters will need fallback measurements; or a callback the layout calls for a character it lacks, so that one pass does. |
| **Where** | `characters_katex_lacks_are_drawn_from_the_machines_fonts` |
| **State** | to check |

### `serde_json` comes with the display list, and changes type inference elsewhere

| | |
|---|---|
| **What happens** | `ratex-types` derives `Serialize` and `Deserialize` and brings in `serde_json`, which a program that only lays out and draws does not use. `serde_json` implements `PartialEq<Value>` for the integers, so in any crate of the same build `assert_eq!(list_of_i64, [])` stops compiling ("type annotations needed"): four of our tests broke the day RaTeX was added, in a crate that does not use it. |
| **What we do** | Wrote the four tests out (`Vec::<i64>::new()`), and noted the trap (`Plan/notes/pitfalls.md`). |
| **Suggestion** | Put the serde derives and `serde_json` behind a feature. The two regular expression engines that chemistry (`\ce`) brings are behind one already (`mhchem`), which is the pattern. |
| **Where** | `crates/diagrand-engine/tests/hit.rs` |
| **State** | to check |

### Turning a glyph into an outline wants three steps that are not together

| | |
|---|---|
| **What happens** | A `DisplayItem::GlyphPath` names its font as a string and its character as a code. To draw it as an outline, a host parses the name back (`FontId::parse`), finds the font's file (`ratex_katex_fonts::ttf_bytes` with `KaTeX_{}.ttf` round `FontId::as_str`), and maps the code to the font's own character (`katex_ttf_glyph_char`, for the mathematical alphanumerics). The last is easy to miss: without it, bold and script letters come out wrong. `ratex-svg` does all three, but inside a crate that writes SVG. |
| **What we do** | All three, in `glyph` in `crates/diagrand-math/src/lib.rs`. |
| **Suggestion** | Carry the `FontId` in the display item rather than its name, and offer, apart from any output format, a function from a glyph item to the font's bytes and the glyph's character, or to its outline. |
| **State** | to check |

### An unfilled path does not say how wide it is stroked

| | |
|---|---|
| **What happens** | `DisplayItem::Path` with `fill: false` is to be stroked, but the item does not say how wide; `ratex-svg`'s options say a twenty-fifth of an em by default. |
| **What we do** | Stroke such a path 0.04 em wide (`set_anew`). |
| **Suggestion** | Put the width in the item. |
| **State** | to check |

### Display style for an equation in single dollar signs

| | |
|---|---|
| **What happens** | `parse` takes off the dollar signs round the whole, and the default `LayoutOptions` set in display style, so `$\sum_i x_i$` is set as `$$\sum_i x_i$$` would be in TeX. That suits a diagram, and is what we want; but it is not said, and it was found by looking at a picture. |
| **Suggestion** | Say in `parse`'s and `LayoutOptions`'s documentation that the delimiters are taken off and do not choose the style; or let `$…$` choose text style and `$$…$$` display style, as TeX does, for whoever wants that. |
| **State** | to check |

## What worked well

- **The display list is the right thing to hand over**: glyphs, rules and paths, placed, in ems. Turning it into Diagrand's own display list, glyphs as outlines, was about 150 lines, and every way Diagrand draws (the window, PNG, SVG, PDF) drew equations with no more work.
- **How much it reads.** All twenty of our examples (`Plan/equations.txt`) and a dozen more kinds of LaTeX a diagram uses were set correctly, and look as TeX sets them: matrices, cases, `aligned`, braces over and under with words, arrows with labels, accents wide and narrow, colors, boxes, and chemistry.
- **Its limits.** A thousand expansions of macros, groups 32 deep and 65,536 pieces of layout work: every hostile input we tried (macros that call themselves or double, ten thousand braces, 400,000 characters, `\input`, braces left open) was refused, none hung and none crashed. `\href` draws its words and keeps nothing.
- **Speed.** Each of our examples sets in under half a millisecond, which let us draw an equation's picture in the window as it is typed, with no worker.
- **The fonts built in**, 552 KB, so an equation looks the same on every machine.
- **Error messages that say where**: "ParseError at position 9: Unexpected end of input in a macro argument" is shown as it stands in the panel an equation is edited in.

## Sent, and what came of it

Nothing has been sent yet.
