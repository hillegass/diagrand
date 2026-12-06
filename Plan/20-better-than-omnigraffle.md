# Where Diagrand could be better than OmniGraffle

Diagrand began as a clone, and a clone copies faults along with features. This
file collects the places where Diagrand could do better than the program it
imitates: things it already does better, things it could do better without
breaking anything, and code that exists only to imitate a quirk and could be
deleted if the quirk were given up.

It is a running list. Add to it whenever work turns up something OmniGraffle
does oddly, or whenever a piece of code is written only so that OmniGraffle
will accept or reproduce something. An entry needs no plan behind it; saying
what was seen and what it costs is enough.

The owner's rule still holds: Diagrand may differ from OmniGraffle wherever
documents still pass between the two unchanged in appearance. Each entry says
which side of that rule it is on.

| Mark | Meaning |
|---|---|
| **Done** | Diagrand already does this better. |
| **Free** | Could be done without affecting what OmniGraffle sees. |
| **Format** | Needs something OmniGraffle would not understand: an extra key, or a format of Diagrand's own. Needs the owner's decision. |
| **Break** | Would change how a document looks in one program or the other. Needs the owner's decision. |

## 1. Already better

| What | How | Mark |
|---|---|---|
| Runs on Linux, and without a screen | The core has no window system; the command-line tool does everything the window does to a document. | Done |
| A diagram can be read and built as text | `describe`, `graph`, `add`, `connect`, `set`, `apply`. OmniGraffle's automation needs the application running on a Mac. | Done |
| It looks for mistakes | `diagrand check` finds text too long for its shape, overlaps, hidden shapes, lines through shapes, loose ends, labels over shapes, near misses, and gives the command that fixes each where one command would. OmniGraffle has nothing of the kind, as far as we have seen. In the window too, since 4 December 2026: Arrange ▸ Check Diagram, a panel with Show, Fix and Dismiss. | Done |
| A document is only data | Nothing in a document is ever run, sizes are capped, and everything printed from a document is quoted ([19-security.md](19-security.md)). OmniGraffle documents can carry actions and scripts. | Done |
| A long word in a shape that follows its outline | Where text follows a circle or a triangle, Diagrand moves a word that does not fit down to where the shape is wide enough. In a plain text area it breaks the word, as OmniGraffle does. | Done |
| An edit changes only its own keys | A document Diagrand edits differs from the original only where it was edited, so a diff of two versions shows the edit. OmniGraffle rewrites the whole file. | Done |
| Deleting a shape takes its lines | OmniGraffle leaves a line that was attached to a deleted shape where it was, joined to nothing. Diagrand deletes it with the shape (the owner's rule, 1 December 2026), in the window and in `diagrand delete`; `--keep-lines` gives the other behaviour. One undo brings everything back. | Done |
| Palettes to keep to | A named set of colors, picked from in the inspector: now brands (3 December 2026): two that come with the program (`Light`, `Dark`) and any number of the user's, each a TOML file of colors, fonts, named styles and a background, a GIMP palette file being read as a brand of colors alone that other programs read and write, so a company's colors are loaded once and offered in every document. OmniGraffle leans on the Mac's color panel and its lists, which are the machine's and no use on Linux. | Done |
| Turning a shape | OmniGraffle's Geometry has a small knob to drag round, which the owner does not like (5 December 2026). Diagrand has a field to type the angle in and a slider beside it, tried on the drawing as it is dragged. | Done |
| A shape put down on a line goes into it | A piece of a stencil put down on a line becomes a step in it: the line ends on the piece and a line like it runs on (5 December 2026). OmniGraffle makes a shape dropped on a line the line's label. The files of the two do not differ for it. | Done |
| Open source | MIT. | Done |

## 2. Better without breaking anything

These change nothing that OmniGraffle reads.

| What | The fault in OmniGraffle | What Diagrand could do | Mark |
|---|---|---|---|
| A picture of the document in the file | The preview goes stale only if another program edits the file; Diagrand, being that other program, currently drops the preview. | Write a fresh preview on saving, so that Quick Look and file browsers show the edited document. | Free |
| Lines that avoid shapes | An orthogonal line puts its bar half way between its ends and goes through whatever is there. `check` already reports each case as `line-through-shape`. | Route round obstacles. OmniGraffle believes a route it is given (`moved-routed2.graffle`), so a better route survives being opened there, until OmniGraffle next moves an end. | Free |
| Labels that keep clear | A label sits at a share of the way along its line whether or not a shape or another label is there. `check` reports `label-overlap`. | Choose the position and the side so that the label is clear. Position and offset are ordinary keys. | Free |
| Shapes sized to their text when made by command | A new shape has whatever size it is given. | `add --text` makes a shape given no size big enough for its text. | Done |
| Lining up | Near misses are left as they are. | `check` reports them with the fix; an `align` command and snapping in the window follow from the same code. | Free |
| Names | Two objects may share a name, and most have none. | Suggest or require names that are unique on a canvas, so that every object can be addressed by name. | Free |
| Deterministic layout | OmniGraffle's automatic layout runs in the application. | Layout by command, the same on every machine, so that a script can lay out a graph and get the same picture every time ([12-automatic-layout.md](12-automatic-layout.md)). | Free |
| A semantic diff | There is none. | `diagrand diff A B`: what was added, removed, moved, restyled, reconnected ([14-cli-for-claude.md](14-cli-for-claude.md)). | Free |
| Lines that cross | Crossings are drawn as they fall, with a hop if the line asks for one. | `check` reports them; layout could reduce them. | Free |
| The gap of a double stroke | The gap is painted white unless the graphic gives a `GapColor`, so on a dark canvas, or over a shape, a double line is a white band with two edges. | Draw nothing in the gap, so the canvas's background or whatever is behind shows (the owner's word, 4 December 2026); paint a `GapColor` only where a document gives one. Opened in OmniGraffle, the gap is white again. Setting `GapColor` to the canvas's background when a line is made double would make OmniGraffle agree, until the background changed; not done. | Done |
| Words cut off by clipping | Words that are set to clip are cut at the shape's edge, with nothing to say that more is hidden (as far as we know; not yet looked at in OmniGraffle). | Words that do not all fit end with "…" after the last whole character that leaves room for it, on the last line that fits (the owner's wish, 4 December 2026). Only the drawing changes: the document's words are untouched. `ellipsized` in `crates/diagrand-render/src/text.rs`. | Done |

## 3. Code that exists only to imitate

Each of these is something Diagrand does because OmniGraffle's format or
behaviour requires it. The cost is real code, listed so that the choice to keep
paying it is a conscious one. Line counts are as of 1 December 2026.

### 3.1 Keeping every document whole (`raw.rs` and every `source` field)

Every struct read from a document keeps the dictionary it came from, writes
back the original entry wherever the value is unchanged, and must be able to
tell any two values of a field apart so that changing one removes the right
keys. There are three kinds of source, rules about children, and enumerations
that carry unknown values whole. This is the heart of the model: about 600
lines in `raw.rs`, and a share of every one of the 5,000 lines of the model
that reads or writes a node.

It buys two things: documents that pass through unchanged, including keys
Diagrand does not understand, and edits that touch only their own keys.

*What would shed it:* a format of Diagrand's own, in which every key is
understood and written canonically. The model would be plain structs with
derived reading and writing. OmniGraffle documents would then be imported and
exported, and anything Diagrand did not understand would be lost on the way.
**Format**, and a large decision. Not recommended while OmniGraffle
compatibility is the point of the project; recorded because it is the largest
single cost of it.

### 3.2 Things the file stores that could be worked out

OmniGraffle saves several things that follow from the rest of the document,
and then believes what it saved:

- **A line's route** (`LogicalPath`). Diagrand keeps a three-way state for it (`RouteState`: as read, forgotten, computed), trusts a stored route only if nothing has changed, and writes a fresh one for every line it aims again. The last is needed because OmniGraffle, given a line with no route, makes a rough one, places the labels along it and leaves them there, off the line.
- **A label's bounds.** Trusted only when the label's line has a stored route; otherwise worked out. `check` has a rule (`stray-label`) solely to notice when the stored bounds are wrong, which they are in documents OmniGraffle itself saved.
- **The stored end of an attached line**: the middle of the shape or the magnet, which the attachment already says (`arrange::aim_of`).
- **Text as drawn** (`RTFD`), **a color as an archived object** (`archive`), **the preview**. Each is dropped when what it was made from changes.

In a format of our own none of these would be stored, and `RouteState`, the
trust rules, `settle`'s forget-then-set and the stale-cache rules would go.
Within OmniGraffle's format the only saving available is to stop trusting
stored routes and labels on reading and always work them out. That would
shorten the code and make a document look the same however it was saved, but
lines routed by older builds of OmniGraffle would move a little. **Break**
(small).

### 3.3 RTF as the form of text (`rtf.rs`, 1,530 lines; `rtf_write.rs`, 240)

Text is stored as Cocoa RTF. Reading it means font tables, color tables,
character sets (non-Latin text is written as bytes in the character set of the
current font, decoded through `encoding_rs`), and escapes that a careless tool
turns into other characters. Writing it is so far done only for text in one
style: setting any text property rewrites the whole text in that style
(`retext`), so a shape with mixed styles loses the mix when its color is set
by command.

*What would be better:* keep attributed text as the model's own type (it
already exists: `AttributedText`), read RTF into it once, and write RTF from
it in full. Then an edit to one property keeps the other styles, and the
window's text editor has a model to edit. **Free** — it is the writer that is
missing, not a decision. A format of our own would store the attributed text
directly and need RTF only for exchange.

### 3.4 Images in shapes

OmniGraffle has three keys for how an image fills a shape, and they interact
oddly: a manual size counts only if a scale or an offset is beside it; the
offset is a fraction in which 1 means "just outside the shape", measured
rightward and upward, and counts for no more than 1; and OmniGraffle drops a
scale of 1 on saving and then reads its own file as a stretched image.
`build.rs` (`placed`, `manual_place`, `tiled`) reproduces all of it, and the
writer always states the scale to get round the last.

*What would be better:* the choices people expect (stretch, fit, fill, tile,
own size) with an offset in points. Fit and fill can be had now by computing a
scale and an offset when the image is set. **Free** for that; **Format** to
store the choice itself.

### 3.5 Color

A color may name a color space, embed an ICC profile, or name nothing; it may
also carry an archived Cocoa object that says the same thing again. Diagrand
converts through `moxcms` as it draws, takes a color that names no space for Generic RGB
(confirmed on 4 December 2026, `corpus/probes/looks2.png`), and recognises a default only in one spelling
because OmniGraffle does. About 700 lines across the model and the renderer.

*What would be better:* sRGB and Display P3 by name, and nothing else, for
colors Diagrand makes. That is already what it writes. The reading side has
to stay as long as OmniGraffle's documents are read.

### 3.6 Text that follows an outline (`render/text.rs`, `layout_in`)

Text in a shape set to follow its outline is broken line by line to whatever
room the outline leaves at each height, set again up to four times because
centring it moves it to where the room is different, and each line may be set
again when its real height differs from the guess. It is the most intricate
code in text layout, it had a fault that only another font revealed, and it
serves a feature few diagrams use.

*What would shed it:* setting such text in the shape's ordinary text area.
**Break** for the documents that use it. Worth asking how many do before
spending more on it.

### 3.7 Several containers

A document may be a zip, a package (a folder) or a flat file, and the plist
inside XML, binary or gzipped. `graffle.rs` is about 900 lines; it reads all of
them and writes them all. Reading must stay. *Writing* could be one
form (zipped, XML) for anything Diagrand creates, which it already is; the
saving would be in not preserving the form of a document that is edited, and
it is small.

### 3.8 Small imitations

- Arrowheads grow with the line by (4 + width) / 5, sit back from the end, and are stroked as wide as the line. A curved line's handles are 0.283305 of the span. These are OmniGraffle's numbers, measured, and cost only a constant each.
- `Star` is read as `AdjustableStar`.
- OmniGraffle's names for outlines are kept as it spells them, `Trapazoid` among them, and the inspector's list of outlines shows other words for a few (`outline_words` in `crates/diagrand-app/src/choices.rs`: "Box" for `Rectangle`, "Trapezoid", "Star" for `AdjustableStar`). A table of names to show, kept only because the names in the file are OmniGraffle's.
- A shadow is lowered to an image before it reaches the screen. What a shadow should look like was confirmed on 4 December 2026: ours is OmniGraffle's to within a few levels (`corpus/probes/looks2.png`).
- **What is on a layer that does not print is no piece of a stencil** (5 December 2026; `Stencil::sections`). OmniGraffle's stencils keep their headings and the words under their pieces on a layer marked not to print, and its browser leaves such layers out unless told to show them: nothing in a stencil's file says which objects are pieces and which are only words about them, so a setting meant for printing is made to say it. A person who makes a stencil and marks a layer not to print, for any other reason, loses its objects from the browser without being told. A stencil could instead say so of itself (a layer named for it, or a mark in a `UserInfo`), if it need not pass through OmniGraffle; it must, so the rule is OmniGraffle's.
- **Many pieces of OmniGraffle's own stencils have no name**, twelve in one stencil being groups called nothing: its browser shows pictures, and a name is not needed there. `diagrand place` finds a piece by its name, so such a piece is called by its kind and only the first of a kind can be asked for. Diagrand's own stencils name every piece, and a test holds that no two in one share a name.
- A value equal to the default is never written, and numbers in geometry are written as C's `%.17g`, so that Diagrand's files match OmniGraffle's byte for byte where they say the same thing. Useful for tests; not needed for compatibility.

## 4. Where OmniGraffle's behaviour is not understood, and matching it is not worth much

- **Where a label sits on a curved line.** Of 347 labels on curved lines in the documents installed with OmniGraffle, Diagrand puts 209 exactly where OmniGraffle did and 70 between 6 and 20 points away (`cargo test -p diagrand-geom --test routes -- --nocapture`). OmniGraffle works the place out again when it opens a document, so nothing is lost by the difference.
- **How much room a circle gives its text.** OmniGraffle fits four 13-point characters on one line in a circle 60 points across, where Diagrand's text area for a circle has room for three. Diagrand's outlines and text areas are its own, on purpose; this one could be widened if it matters.
- **A label at an angle to its line did not survive OmniGraffle.** Diagrand keeps that angle in a key of its own among the label's `Line` keys, `DiagrandAngleToLine`, and OmniGraffle drops a key it does not know there (`corpus/probes/turned2.graffle`, 4 December 2026). The label is drawn the same after, at an angle from the page, and no longer turns with its line. OmniGraffle does keep what is in a graphic's `UserInfo` (`dark2.graffle`), so since that day the angle is kept there (`OwnData` in the model), and shows among the object's data in OmniGraffle. That node exists only because OmniGraffle has no such turn of its own.
- **Most magnets are written out in the open.** A magnet's coordinates put the shape's frame at a half, yet OmniGraffle's documents have the middles of the sides at 1 and "so many to a side" at 4/3, well beyond the shape, and a line meets them where the way from the middle crosses the outline. Diagrand writes its sets the same way, so that they read as OmniGraffle's; `magnet_place` exists for that.
- **A canvas without edges that does not say which ways it grows is taken for a speck.** Given `CanvasSizingMode` 2 and no `AutoAdjust`, OmniGraffle makes the canvas fixed and a point across, whatever size it stated (`corpus/probes/canvases2.graffle`, `edgeless2.graffle`). `Canvas::grows` and `Canvas::set_sizing` exist so that Diagrand always says it.
- **Comments is `kMDItemComments`.** OmniGraffle keeps a document's comments under a key with an s, where Spotlight's own is `kMDItemComment`. Diagrand writes OmniGraffle's (`corpus/probes/byhand.graffle`).
- **A color component over 1.** OmniGraffle's German Mind Map has `\c100001` in a text's color table, a hair over the most a component can be, from Cocoa's arithmetic. Diagrand reads it as 1 and would write 100000 (`end_expanded_color` in `rtf.rs`); a text nobody touches is written back as it was.
- **Line breaking in Japanese.** OmniGraffle will start a line with a small kana; Diagrand's rules will not.

## 5. Ideas not yet looked at

- Hyphenating a long word, or shrinking the text, where OmniGraffle breaks the word in the middle.
- Magnets placed by rule (every side, every corner) and not one by one.
- Styles that are named and shared, so that changing one changes every shape that uses it.
- A text form of a document that can be kept in version control and merged.
- Copy and Paste through the system's clipboard in OmniGraffle's own form, so that shapes pass between the two programs, with a picture and plain text beside it for every other program. Diagrand's clipboard is its own for now (`App::clipboard`), and nothing leaves the program.

## 6. Equations (thought over with the owner; most of it built)

The owner draws diagrams with a good deal of mathematics in them, and asked
on 4 December 2026 for this. OmniGraffle has nothing of the kind: an equation
there is a picture pasted in, or LaTeX left as it was typed. What follows is
the design as the two of us left it that day. The trial of the engine was
made the same day, at the owner's word, and RaTeX passed it (below, "The
trial"); and the owner said to build it.

**Built on 4 December 2026**: the mark (`Shape::equation`, `DiagrandEquation`
in the `UserInfo`), the property `equation`, the drawing (`diagrand-math`, a
crate of its own that sets LaTeX with RaTeX and turns it into outlines; the
renderer's `equation.rs`), boxes that fit their words sized by the equation
(the engine's `fit_words`, the command line's `text_box`, the window after
typing), `check` measuring it, `describe` saying `equation`, the skill, and a
tick in the inspector's Font part; and the same day, at the owner's word, the
panel it is edited in, opened by a double click, as designed below, but for
one thing: its picture is drawn in the window and not by the worker, setting
an equation being so quick (`Plan/notes/window.md`). Words in scripts KaTeX's
fonts lack were left blank at first, and were **built the same day** too,
at the owner's word, by setting such an equation twice, the second time with the measurements of the machine's
fonts that have those characters, and drawing them from those fonts (a
serif where there is one: Noto Serif, Times New Roman, Georgia, DejaVu
Serif, Liberation Serif). So those characters, and only those, look as the
machine's fonts make them. What RaTeX might do better is in
`22-suggestions-for-ratex.md`. Whether OmniGraffle keeps the mark is asked at the
next sitting at the Mac (`17-roadmap.md`).

### What it is

- **Any shape or text may be marked "Equation"**, by a checkbox in the inspector. Its words are then taken as LaTeX mathematics and drawn as an equation in the shape, where they would have been drawn as words.
- **The LaTeX stays the shape's ordinary text**, dollar signs and all, so OmniGraffle shows `$x_1 + y^2 = z$` and loses nothing. Untick the box and Diagrand shows the same.
- **The mark is kept in the shape's `UserInfo`**, as the word `YES` under a key of Diagrand's own, beside a label's angle to its line (`OwnData` in the model). That is the one place OmniGraffle is known to keep what it does not understand (`corpus/probes/dark2.graffle`), and a word is what has been seen to survive there; a true boolean has not been tried. It shows in OmniGraffle among the object's data. **Format**, and settled.

### How it is edited

A double click on an equation does not open the editor of words. It opens a
panel with the LaTeX to type in above and the equation as it will look below,
drawn again as it is typed.

1. **A panel beside the shape, not a window of its own**, placed as the color panel is. The toolkit can make a second window, but the keys of each window are our own plumbing (`host.rs`) and have been fragile.
2. **Tab keeps what was typed and Escape puts it back**, as typing in a shape already ends. Return makes a new line, for an equation of several.
3. **LaTeX that cannot be read never draws nothing.** The panel says what is wrong, and the shape shows the source until it reads again.
4. **The whole text is one equation, to begin with.** Words with `$…$` among them is a good deal harder: a box of mathematics has to sit in a line of words that is being broken. Keeping the dollar signs in what is stored leaves that open for later.
5. **The font of the mathematics comes with the program**, about a megabyte, under the SIL Open Font License. An equation then looks the same on a Mac and on Linux, and a test may compare its pixels, which no test of ordinary words can.

The equation takes the color, size and alignment of the shape's text. The
font family is not used: mathematics wants a font made for it.

**Examples to try an engine on are in `Plan/equations.txt`** (4 December
2026, for the owner to edit and add to): twenty well-known equations, each
in dollar signs with its name in a comment above it, a blank line between
them. They have fractions, roots, integrals, sums, Greek letters, bold
letters, subscripts and superscripts, brackets that grow, hats, and arrows
over one letter and over two.

### What draws it

MathML is not the way. There are crates that turn LaTeX into MathML
(`pulldown-latex`, `latex2mathml`, `math-core`), but MathML says what an
equation is and not where its parts go; something must still set it, and
nothing we build on does. No MathML renderer in Rust was found outside the
browsers' engines.

What is wanted goes from LaTeX straight to glyphs and rules with their
places, which are turned into outlines and put in the display list. PNG, SVG,
PDF and the window then draw equations with no more work, and no font need be
embedded in a PDF.

What crates.io had on 4 December 2026. None of these has been built or run
here; their names and what they say of themselves is all that was read.

| Candidate | What it is | What is against it |
|---|---|---|
| **RaTeX** (`ratex-parser`, `ratex-layout`, `ratex-katex-fonts`) | An engine after KaTeX, in Rust, MIT. It makes a display list, and KaTeX's fonts can be built in. | Young: 0.1.16. The one to try first. |
| `katex-native` | KaTeX's layout done natively, to a display list. MIT, with fonts under the OFL. | Younger still: 0.1.1. |
| Typst with `mitex` | Typst's own mathematics, with the LaTeX turned into Typst first. The best to look at. | A great deal to depend on; and Typst is a programming language, so running it over a document's words sits badly with the rule that nothing in a document is executed ([19-security.md](19-security.md)). |
| `katex`, `mathjax_svg` | The JavaScript libraries, run in a JavaScript engine built into the program. | Carries a JavaScript engine. Ruled out. |

**The trial**, a day: a dozen of the owner's own equations through RaTeX, to
see how much of LaTeX it reads, how the result looks, and whether it can be
held to a limit, so that an equation from a hostile document cannot hang the
program or exhaust it (macros that expand without end are the usual way).

### The trial (4 December 2026)

`spikes/equations/`, a crate of its own outside the workspace, so that
nothing of it reaches Diagrand's crates: `cargo run --release --
../../Plan/equations.txt OUT` sets each equation with RaTeX 0.1.16, turns
what RaTeX places into Diagrand's own display list, each glyph an outline
from KaTeX's fonts read with `skrifa`, and paints it with Diagrand's
renderer; `-- --limits` tries what a hostile document might hold. This is
the path the plan wanted (LaTeX to placed glyphs and rules, to outlines, to
the display list), and it is about 150 lines.

- **Every one of the twenty examples was set, and correctly**, each in under half a millisecond: they look as TeX sets them. So did a dozen more of what a diagram uses: `aligned`, `cases`, `pmatrix` and `vmatrix`, `\mathbb`, `\mathcal`, `\mathfrak`, `\operatorname`, `\text`, `\lim`, braces over and under with words on them, arrows with labels (`\xrightarrow`), relations and negated ones, `\color`, `\textcolor`, `\boxed`, accents wide and narrow, and even chemistry (`\ce{2H2 + O2 -> 2H2O}`).
- **Words in other scripts are left blank**: KaTeX's fonts have the Latin letters and no others, so `\text{сила}` and `\text{距離}` drew nothing. RaTeX takes other fonts' measurements for such characters (`layout_with_fallback_metrics`), and Diagrand would draw them from the machine's fonts as it does ordinary words.
- **It holds itself to limits**, and every hostile case was refused or set, none hung and none crashed: macros that call themselves or double (1,000 expansions at most), braces 10,000 deep and fractions 500 deep (32 levels), 400,000 characters (65,536 pieces of layout work, refused in 150 ms), `\input` (an unknown command: nothing is read), braces left open. `\href` draws its words and does nothing else.
- **What it does not limit is size**: `\rule{1000000em}{1000000em}` and `\hspace{1000000em}` are set, in half a millisecond, as pictures millions of points across. Diagrand must fit an equation into its shape's room for words, and refuse one past a size, as it does pictures.
- **It sets in display style**, large fractions and limits above and below, though the examples are in single dollar signs. That suits a diagram. `LayoutOptions::style` says otherwise if wanted; so does `\textstyle` in the LaTeX.
- **What it adds**: nine RaTeX crates and six others (`regex`, `regex-lite`, `fancy-regex`, `serde_json`, `unicode-normalization` and two small ones), MIT and the like; KaTeX's fonts, 552 KB, under the OFL, built in. It does not touch a window system, so it may go below the front ends.
- **How it is kept**: 24 versions since March 2026, the last on 16 November, by one author (`github.com/erweixin/RaTeX`). Young and busy; to be pinned, and its limits held by tests of ours.

### How much work

Three to five days of sittings like those of early December, if the engine
holds up.

- **The mark.** Small: a key in `UserInfo`, a property `equation`, a checkbox.
- **Drawing.** Most of it: set the equation, turn it into outlines, and place it in the shape's room for words.
- **Size.** A shape that fits its text, a shape that grows as it is typed in, and `check`'s "text too long" must each measure the equation and not its LaTeX.
- **The panel.** About two days; the picture below is drawn by the worker, as the export sheet's is.
- **The command line and the skill.** Small: `set FILE OBJECT equation=yes`, and `describe` showing the LaTeX.

### What is not known

- Whether RaTeX reads enough, and whether it is kept up. If not, the choice is between something heavier and a typesetter of our own, which is weeks and not days.
- What OmniGraffle does to the size of a shape that fits its text, when the text is LaTeX twice as long as the equation it stands for. It did not resize such text on opening when last looked at (`arranged2.graffle`); a shape someone then edits there will be sized for the LaTeX.
