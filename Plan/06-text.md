# 06 — Text

Text is the largest subsystem the Linebender stack does not hand us ready-made.
Parley lays text out very well. It does not read RTF, does not edit rich text,
and does not set text along a path. Those are ours.

## What is built

`crates/diagrand-text` has three parts, each usable alone:

- `rtf` reads Cocoa's RTF, for its plain text and font names or for its styles as well. It has no recursion, bounds nesting and output, and skips destinations it does not know.
- `attributed` is the styled text: runs of character attributes and one entry for each paragraph.
- `layout` sets an attributed text with Parley and returns positioned glyphs with their font data, which a renderer draws without knowing Parley.

All 3,516 texts in the corpus read with their styles and are set, wrapped and
unwrapped. `diagrand-render` places the result in a shape: text area, padding,
vertical placement, wrapping and clipping.

What building it taught:

- **Fontique does not look fonts up by PostScript name**, which is what documents use. The crate tries the name as a family, then reads the PostScript names of that family's faces, then falls back on an index of every installed face, then on traits read from the name. On the Mac it was built on, 27 of the corpus's 29 font names come out in exactly the named face.
- **Two faces of one family can share every trait.** Avenir-Book and Avenir-Roman are both weight 400. Such a face is registered under a family of its own so that it can be asked for.
- **The classic RTF color table is in Generic RGB**, not sRGB; the expanded table says which space each color is in. Colors keep their space and are converted for drawing.
- Parley's line breaking for Chinese, Japanese and Thai needs its `complex-scripts` feature, which is on.

Done since: a stretch of symbols the named font lacks (arrows, mathematics,
technical signs, boxes, shapes, dingbats) is offered a fixed list of families
after the named font, of which those installed are used; the list covers
macOS, Linux and Windows, and `render` says which were used and how many
characters no font had. Ordinary writing is left to the system's own choice
of fallback. And text that fills a shape follows its outline (below).

Text is written back as RTF (`rtf_write.rs`): in one style (`write_plain`:
one font, size, color and alignment), or with every style the model holds
(`write_attributed`: each run in a group of its own, each paragraph stating
its own formatting), everything outside ASCII as UTF-16 escapes, and nothing
in a font's name able to break the document. Every text in the corpus,
written with all its styles and read again, comes back the same (a test).
Setting `font`, `font.size`, `text.color` or `text.align` changes that one
thing throughout and keeps every other style (`properties::restyle`); a text
still of one style afterwards is written as one style always was, so that
only text of several styles meets the new form. Typing in the window keeps
the styles too: since 2 December 2026 the window types into an editor of
its own that holds them (`crates/diagrand-app/src/rich.rs`), with a Format
menu for bold, italic, underline, size and alignment, and `diagrand style`
does the same from the command line. Setting `text` still makes the words
one style, and says so when they had several. OmniGraffle reads a text written run by run in groups and keeps every
style (`corpus/probes/styled-set2.graffle`, 2 December 2026).

Not done: tab stops; a table of substitutes for missing fonts, which all
become a sans-serif; in the editor, the composing of an input method (what it commits is taken), the clipboard within the words, and choosing a font or a color for some words in the window, which the inspector still does for all of them. Nothing has been checked on Linux, where Fontique needs
fontconfig, and line heights, superscripts and paragraph spacing follow
guesses at Cocoa's rules that no picture has yet confirmed.

One thing the corpus taught that the research had missed: text outside Latin-1
is not always written as Unicode escapes. Under a font whose `fcharset` names
another character set, Cocoa writes the bytes of that set as hexadecimal
escapes: Shift-JIS for 128, and likewise for Korean, Chinese and Cyrillic. A
character may take two bytes, and the second can be 0x5C, a backslash. The
reader therefore gathers each run of such escapes and decodes it as a whole,
in the character set of the current font, using `encoding_rs`. The RTF writer
will need the same care, or should write Unicode escapes throughout.

### What was not built, and cost something (mended 2 December 2026)

Text of several styles was read, kept and drawn, and could not be written
anew. So whatever changed a text wrote it in one style: typing in a shape in
the window, and setting its words, font, size or color by name
(`properties::retext`). A shape from OmniGraffle with one bold word lost it
when touched, without a word said. Now only replacing its words does, and
that is said (above). The editor itself stays where it was.

## What the format requires

Every piece of text in a document (shape labels, line labels, notes) is a
**Cocoa RTF document stored as a string**. A typical value:

```
{\rtf1\ansi\ansicpg1252\cocoartf2578
{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;}
{\colortbl;\red255\green255\blue255;\red83\green83\blue83;}
{\*\expandedcolortbl;;\cssrgb\c40000\c40000\c40000;}
\pard\qc\partightenfactor0
\f0\fs86 \cf2 Garage}
```

Around the RTF, the shape stores how the text sits in it: alignment, vertical
placement, padding, the text area as a fraction of the shape, the fit mode,
wrapping, and rotation.

## Layers of the text crate

```
RTF string  ⇄  AttributedText  ──▶  Parley layout  ──▶  glyph runs for the renderer
                     ▲
                     │
               TextEditor  (caret, selection, composition, undo)
```

### 1. `AttributedText`

Our own model: a string plus runs of character attributes and a list of
paragraph attributes.

| Level | Attributes |
|---|---|
| Character | Font (by PostScript name, as the file stores it), size, color with alpha, bold and italic traits, underline, strikethrough, kerning, baseline shift, superscript and subscript, ligatures |
| Paragraph | Alignment (left, centre, right, justified, natural), line height and leading, spacing before and after, indents, tab stops, writing direction |

It supports the operations editing needs: insert, delete, replace a range, set
an attribute over a range, and query attributes at a position.

#### Why the model is ours, and how Parley is given it

Parley has no attributed string. (Checked against Parley 0.13, the version
Diagrand builds with.) An application keeps its text and styles in whatever
form it likes and hands them to Parley each time a layout is built. Parley
offers three ways to hand them over, and each suggests a way of keeping them:

| Parley's builder | What it is given | The form it suggests |
|---|---|---|
| `RangedBuilder` | A string, default properties, then one property over a range of bytes at a time | A string and a flat list of (property, range); ranges may overlap and later ones win |
| `StyleRunBuilder` | A table of whole styles, then runs that each name one of them | A string and runs that do not overlap, each with a complete style: closest to Cocoa's `NSAttributedString` |
| `TreeBuilder` | Spans opened and closed around pieces of text, nested | A tree of spans, as in HTML |

A property is a variant of Parley's `StyleProperty` (font family, size,
weight, underline, brush, letter spacing and the rest). Ranges are byte
offsets into UTF-8.

What applications built on Parley do with this:

- A simple text widget keeps a string and one set of styles for all of it. Masonry's label does, and so does Parley's own `PlainEditor`, which is why editing with it is editing in a single style.
- An application with rich text defines its own type, text and ranges, and replays it into a builder at every layout. There is no type that everyone shares. (Parley's repository is believed to hold newer, experimental crates for a reusable attributed text; they are not in the releases Diagrand uses, and their state has not been checked.)

Diagrand is of the second kind, for two reasons beyond there being nothing to
borrow. Its text comes from RTF and must go back to RTF, so the model has to
hold what RTF says (fonts by PostScript name, colors in their own color
spaces, Cocoa's paragraph settings) and not only what Parley can draw. And
the headless core must be able to read, change and write text with no layout
engine in sight.

`AttributedText` is runs that do not overlap, each with complete attributes,
and one entry for each paragraph. It is given to Parley through
`StyleRunBuilder`, one style for each run, a paragraph at a time
(`layout.rs`).

Two things follow for editing:

- **Parley keeps nothing between layouts.** A layout is built afresh from the text and its styles after every change. Nothing in Parley moves a range when text is put in or taken out: keeping runs and paragraphs in step with the text is the job of `AttributedText`'s editing operations, and must be exact, since a range that ends inside a character is an error waiting for the next layout.
- **`PlainEditor` cannot be stretched to rich text.** It can be reused for stage 1 of editing below, and its cursor and selection types work on any layout; but stage 2 needs our own editor over `AttributedText`.

### 2. RTF reader and writer

Scoped to the dialect Cocoa writes, which the corpus shows is small:

| Part | Coverage |
|---|---|
| Header and code page | `\ansi`, `\ansicpg1252`, the old `\mac` variant |
| Font table | Names are PostScript font names; character sets for Western, Cyrillic, Japanese, Korean and Chinese |
| Color table | The classic table, plus Cocoa's expanded table with color spaces and alpha |
| Characters | `\'hh` bytes, `\uN` Unicode, escaped braces and backslashes, line breaks within a paragraph |
| Paragraphs | Alignment, tabs, spacing, direction |
| Runs | Font, size, color, bold, italic, underline, strikethrough, kerning, baseline |

- Unknown control words and groups are skipped on read, as RTF intends.
- The writer produces the same dialect, so OmniGraffle reads it back. No maintained Rust RTF writer was found; this one is a few hundred lines because the dialect is narrow.
- Features outside the model (lists, links, attachments) are detected and reported; a text containing them is kept as its original RTF unless the user edits it.
- Tests: every RTF string in the corpus (about 3,500) must read, and must write back to a string that reads to the same `AttributedText`.

Documents from some OmniGraffle builds also carry a second, archived copy of
each text. It is redundant; it is preserved while the text is unchanged and
dropped when the text is edited ([03-file-format.md](03-file-format.md)).

### 3. Layout

`AttributedText` is handed to Parley as runs of whole styles (above). Parley
provides shaping, bidirectional text, line breaking, alignment and font
fallback through Fontique.

The work on our side is fitting text to shapes:

| Fit mode (file keys) | Behaviour |
|---|---|
| Overflow (default) | Wrap at the text area's width; text may extend past the shape vertically |
| Clip | As overflow, clipped to the shape |
| Resize vertically (`FitText` "Vertical") | Width is fixed; the shape's height follows the text |
| Resize fully (`FitText` "YES", `Wrap` "NO") | The shape's width and height follow the text; this is a free-standing text box |
| Fills shape (`Flow` "Fills Shape") | Lines are broken against the shape's outline, so text fills a circle or a diamond |
| No wrap (`Wrap` "NO") | Lines break only at explicit line breaks |
| Follows path | See below |

- The text area is the shape's default text rectangle (each built-in shape has one), or an explicit relative rectangle, inset by horizontal and vertical padding.
- "Fills shape" needs a different width for every line. *Built:* Parley's `break_lines()` breaks one line at a time, and each line is given the widest stretch inside the outline across its height (`Fonts::layout_in`). Narrow tips are skipped, a line that does not fit moves down while there is room below, and the text is set again, up to four times, to sit at the middle or the bottom.
- Shapes that resize to their text make layout part of editing, not only of drawing: the engine re-lays-out and updates the shape's bounds as part of the command.

### 4. Fonts

- Fonts are found through Fontique, which uses Fontconfig on Linux and Core Text on macOS. It knows families and traits, not PostScript names, so the lookup by PostScript name is ours (see "What is built").
- Missing fonts go through the substitution table ([15-platforms.md](15-platforms.md)). The document keeps the original name.
- A font list for the GUI and for `diagrand fonts` comes from the same source.
- A small set of bundled free fonts makes tests and new documents identical on every machine.

### 5. The editing engine

`TextEditor` is a headless object: it holds an `AttributedText`, a selection and
a pending input-method composition, and accepts editing operations. The canvas
widget feeds it events and draws its state
([09-canvas-and-tools.md](09-canvas-and-tools.md)).

| Area | Operations |
|---|---|
| Caret movement | By character, word, line, paragraph and document; visual movement in bidirectional text; with and without extending the selection |
| Mouse | Click, double-click word, triple-click paragraph, drag, shift-click |
| Editing | Insert, delete by character and word, replace selection, paste plain and rich text |
| Styling | Apply or toggle an attribute over the selection; typing attributes at an empty selection |
| Input methods | Start, update and commit a composition; report the caret rectangle |
| Undo | Its own history during an edit; the whole edit becomes one document command when it ends |
| Variables | Shows the raw `<%Name%>` tag while editing, the value otherwise |

It is built on Parley's cursor and selection types, which work on any layout,
and modelled on Parley's own plain-text editor.

Editing arrives in two stages:

1. **Single style.** One font, size and color for the whole text. Enough for most diagram labels, and available early by reusing the existing plain editor.
2. **Rich text.** The full engine above.

Until stage 2, a text with several styles that the user edits keeps its styles
where the edit does not touch them. That is the aim; it is not yet so on the
command line, where `diagrand set text=…` (and `font`, `font.size`,
`text.color`, `text.align`) rewrites the whole text in the style of its first
character, because only text in one style can be written back as RTF so far.
Writing `AttributedText` back as RTF with all its runs is what lifts that.

## Data variables

A variable is a tag in the text, such as `<%Canvas%>`, `<%Date%>` or
`<%UserData key%>`. The manual documents 18 core variables, 10 document
metadata variables, date format tokens and a nesting syntax
([research/manual-3-export-menus.md](research/manual-3-export-menus.md)).

- Tags are stored in the text as typed. Substitution happens at layout time, so the stored text never changes.
- An evaluation context supplies the object, its layer, canvas and document, the page it falls on, and the current time. The clock is injected, which keeps rendering deterministic in tests.
- On a shared layer the same text is evaluated once per canvas.
- The manual contradicts itself on some nesting rules; the oracle decides.

## Text along a path

No sample document uses it and nothing in the stack supports it, so it is late
(tier 4) and built by us: lay out one line with Parley, then place each glyph
along the outline by arc length, rotated to the tangent, using Kurbo's
arc-length and derivative functions. Shapes carry a glyph-anchor setting
(centre or left) that records which of two placement rules OmniGraffle used.

## Other text features

| Feature | Approach | Tier |
|---|---|---|
| Text rotation, relative or absolute | A transform applied to the laid-out text | 4 |
| Custom text area (offsets and size) | The relative text rectangle already in the model | 4 |
| Convert text to shapes | Glyph outlines from the font, one Bezier shape per glyph, grouped | 4 |
| Find and replace with regular expressions | Over `AttributedText`, preserving the styles of replaced text | 3 |
| Spell checking | Not planned initially | — |
| Accessibility of text being edited | AccessKit text properties, as Masonry's own editor provides | 2 |

## Risks

- A word too long for a line is broken where the line ends, as OmniGraffle breaks it (seen in the pictures saved with its sample documents: a long name in a circle goes onto several lines inside it). Where text follows an outline, a word is first tried lower down, where the shape may be wider, and so is kept whole.
- Line breaks will not match OmniGraffle exactly: the shaping and breaking engines differ, and sometimes the fonts do. This is accepted ([18-risks-and-open-questions.md](18-risks-and-open-questions.md)). Shapes sized to their text keep their stored size on open and are re-fitted only when edited, so the difference never rearranges a document. Font substitution is reported, and `diagrand check` flags text that no longer fits.
- Parley's API changes in most releases. Only `diagrand-text` depends on it.
