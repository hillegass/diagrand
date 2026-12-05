# 14 — The command-line tool, designed for Claude

Claude cannot look at a window. To build or repair a diagram it needs to read
the document as text, change it with precise commands, and confirm that the
result looks right. This file specifies the `diagrand` command-line tool that
makes that loop possible.

The tool is not a side project bolted onto the GUI. Both are thin front ends
over the same headless core ([02-architecture.md](02-architecture.md)): every
edit the GUI makes is a `Command` value, and the CLI issues the same values.
Anything the GUI can do, the CLI can do, by construction.

## What exists

`diagrand info`, `describe`, `graph` (text and `--dot`), `raw` (text and
`--json`) and `render` (PNG, SVG and PDF) are built, in `crates/diagrand-cli`. They
cover steps 1 and 4 of the loop below. Their real output for this repository's
own documents is kept under `crates/diagrand-cli/tests/snapshots/`, which is
the best place to see what the tool prints today. `--json` for the other
commands is still to come.

`check`, `relations` and `sketch` are built: step 3 of the loop, and two
cheaper ways than a picture of seeing where things are. See
[What is built of checking](#what-is-built-of-checking) below.

Editing is built for `move`, `resize`, `set`, `add` (shapes, text, lines, and labels on lines that are there), `connect`, `delete`, `align`, `distribute`, `same-size`, `order`, `group`, `ungroup`, `duplicate` and `apply`:

```
$ diagrand move flow.graffle '#2' --by 40,0
flow.graffle — canvas 1 "Flow"
moved 1 object by (40,0); 3 lines and 2 labels followed
  ~ #2 @check  position (80,180) → (120,180)
  ~ #7  line now runs (240,220) to (300,220)  (was (200,220) to (300,220))
  ~ #6  line now runs (180,220) to (140,360)  (was (140,260) to (140,330))
  ~ #5  line now runs (140,80) to (180,220)  (was (140,120) to (140,180))
  ~ #10  label at (228,212) → (255,221)
  ~ #9  label at (129,280) → (148.62,284.32)
wrote flow.graffle
```

- Objects are named `#ID` or `@name`, or chosen by a selector ("Addressing objects", below), several at once or joined with commas.
- `move` takes `--by DX,DY` or `--to X,Y` (the top left corner of the box around the objects); `resize` takes `--width`, `--height` and `--centered`.
- Every editing command takes `--canvas`, `-o OUT` and `--dry-run`. The document is written in place, atomically, unless `-o` names another file; nothing is written if nothing changed or anything was refused. A package cannot be written yet: with `-o` it is written as a zipped document.
- `set` takes any number of `name=value` pairs, on any number of objects, in any order: `diagrand set FILE '#3' fill.color=#DAE8FC stroke.width=2 text="Done"`. The properties come from one table in the engine (`properties.rs`): 38 so far, covering name, lock, position and size, rotation, shape, fill, stroke, line type and arrowheads, shadow, text and its font, size, color, alignment and padding, and a label's place on its line. A matter of style set on a group is set on everything in it. Text is replaced whole, in the style of its first character; rich text is to come.
- `new FILE` makes an empty document: one canvas, which grows to hold what is put on it unless `--size WxH` fixes it, and one layer. It is a plain XML property list unless `--zipped` asks for the form OmniGraffle writes, has no dates in it (so the same command always writes the same bytes), and will not write over a file without `--force`. OmniGraffle opens a document made this way and keeps everything in it (`corpus/probes/scratch2.graffle`). The document says that it is flat (`FileType`), so that OmniGraffle saves it flat too.
- `add FILE shape [OUTLINE]` makes a shape `--at X,Y` or beside another object (`--right-of`, `--left-of`, `--below`, `--above`, with `--gap`, 40 by default): centred on that object and, unless `--width` or `--height` says otherwise, the same size. `--name` and `--text` name and fill it, and any `name=value` settings are applied to it as it is made. It goes on the canvas's active layer, in front, and casts no shadow. A shape given no width or no height is made big enough for its text, in tens of points, with the fonts of the machine: the report says `made 180×90 to hold its text`. A side that is given is kept.
- `connect FILE FROM TO` draws a line attached at both ends, with an arrowhead at TO, `--label TEXT` at its middle, and any settings for the line (`line.type=orthogonal`). Relative placement means no coordinates need be worked out: `add … --right-of @fail` then `connect @fail @retry`.
- `add FILE text --text WORDS` makes text with no box round it, as big as its words. It is measured with the fonts of the machine, so the same command may make a box a point or two different elsewhere. OmniGraffle keeps the size it is given (`corpus/probes/arranged2.graffle`). `add FILE line --from X,Y --to X,Y` (and `--via`, as often as needed) draws a line attached to nothing, with no arrowheads unless a setting gives it one.
- `align FILE OBJECTS --left|--center|--right|--top|--middle|--bottom` lines objects up with **the first one named, which stays where it is**. `distribute FILE OBJECTS --across|--down` spaces them evenly between the two at the ends, or with `--gap N` that far apart from the first; lines among them are not counted. `same-size FILE OBJECTS --width --height` makes them as wide or as tall as the largest, each keeping its middle. `canvas FILE size CANVAS W H|fit|infinite` and `canvas FILE grid CANVAS [SPACING] [snap|no-snap] [show|hide]` set a canvas's page and grid, and `style` takes `align=` for the paragraphs the words are in.
- `order FILE OBJECTS --front|--back|--forward|--backward` sends objects forward or back on their layer or in their group; the labels of a line go with it. The report gives each object's place counted from the back.
- `group FILE OBJECTS [--name NAME]` makes a group of objects that are on one layer and in no group, where the frontmost of them was; `ungroup` takes groups apart. A group to which a line is itself attached is not taken apart.
- `duplicate FILE OBJECTS [--by DX,DY]` copies objects, each copy in front and 20,20 from its original unless told otherwise. Labels are copied with their lines. A copied line joins the copies of what it joined where those were copied too, and otherwise stays attached where the original is. Copies have no names: a name finds one object.
- `layer FILE ACTION` changes the layers of a canvas: `add [NAME]` (in front, and made the active one, where new objects go), `delete`, `rename LAYER NAME`, `show`, `hide`, `lock`, `unlock`, `print`, `no-print`, `activate` and `move LAYER --front|--back|--to N`. A layer is named by its number from the front, 1 being the front one, as `describe` numbers it, or by its name where only one has it. Deleting a layer deletes what is on it and the lines elsewhere attached to that, and the report lists each. `relayer FILE OBJECTS --to LAYER` moves objects to another layer, in front of what is on it. A locked layer takes nothing, gives nothing up and is not deleted; the refusal says how to unlock it.
- `canvas FILE ACTION` changes the canvases of a document: `add [NAME] [--like CANVAS]`, `delete CANVAS`, `rename CANVAS NAME`. A new canvas has the size, the sizing and the grid of the one the command works on, or of the one `--like` names. A script works on one canvas throughout: after `canvas delete` of an earlier one it is still the same canvas, and a second `apply --canvas` is how another is drawn on. (The plan had these as `add layer` and `add canvas`; a command each holds the whole of what can be done to them.)
- `show FILE OBJECTS` says everything about each object: the line `describe` gives it, the layer and groups it is in, every property it has as `set` would take it back (a test sets them all back and holds that nothing changed), its text whole, a line's points, a shape's magnets with where each is on the canvas, a group's members, and its note. Not yet: its text as laid out line by line, and its outline.
- `styles FILE` sorts shapes, lines and labels by how they are drawn (`crates/diagrand-engine/src/styles.rs`). A style is what shows: a fill's color only where there is a fill, a stroke's only where there is a stroke, a font only where there are words. What every style of a sort has is said once, and each style by what is its own, with how many objects have it and which. A style used once beside one used three times or more is pointed out as a likely slip.
- `diff FIRST SECOND` says what differs between two versions of a document (`crates/diagrand-engine/src/diff.rs`). Canvases are paired by their IDs, layers by name (one renamed is known by the objects still on it), objects by ID. It tells what was added and removed, as `describe` would list each; for what stayed, its place, its size, every property, a line's ends and middle points, its layer and its group; and what was moved in the order, which is only what is not part of the longest run that kept its order, so bringing one thing to the front is one line and not a line for everything it passed. An object that differs in no way that has a name (a line that followed a shape, a note, data the model keeps without understanding) is listed at the end as differing, by comparing what would be written to the file, so that "the same" is never said of two things that are not. More than 60 differences on a canvas are cut short (`--all`).
- `bend FILE LINE --via X,Y` gives a line the points it passes through between its ends, in order from its tail and in place of any it had; `--straight` takes them all away. `connect` takes the same `--via` for a line as it is drawn. The line's ends stay on what they are attached to, and its labels follow. This is how a second line between two shapes is kept from lying on the first.
- `layout FILE [OBJECTS]` places shapes in ranks by the lines between them, and `build GRAPH.dot -o FILE` makes a laid-out document from a graph written in DOT ([12-automatic-layout.md](12-automatic-layout.md), "What is built"). With these a diagram can be made from what joins what, with no coordinates worked out at all.
- `delete FILE OBJECTS` takes objects away, and with them the lines attached to them and the labels of every line that goes. With `--keep-lines`, a line that was attached to something deleted stays, let go at that end, where it was seen to end, as OmniGraffle leaves it.
- `apply FILE SCRIPT` runs a script of any of those commands, one to a line and each without its file, on one document as one change and one write; `-` reads the script from standard input. Blank lines and lines beginning with `#` are skipped. Words are split as a shell splits them, and inside double quotes `\n` is a new line, so text of several lines fits on one. A line that fails stops everything, is named by its number, and nothing is written. A test holds that a script and the same commands run one by one write the same bytes.
- What is made is reported as `+` and the line `describe` would give it; what is deleted as `-` and the line it had.
- `properties` lists them, and `properties NAME` says what one takes and applies to. `shapes` and `arrows` list the names those two properties take. An unknown property suggests its neighbours, and a bad value says what would be right.
- The report lists what was asked for first and then what followed: each line that was aimed again, and each label that moved with its line.
- A label, a locked object and an object on a locked layer are refused, with the reason and what to do instead.
- Every line that was aimed again is written with its new route, which OmniGraffle needs in order to leave the line's labels where Diagrand put them ([research/reverse-oracle.md](research/reverse-oracle.md), sixth run).
- A picture of the document that came with the file (OmniGraffle's preview) is left out once the document has changed, since it would show something else. Writing a fresh one is to do. The modification date in the file is not touched, so the same edit always writes the same bytes.

Three things were settled in building them:

- Listings go back to front: a later line is drawn on top of an earlier one. Every listing says so in its second line.
- A canvas with more than 200 objects is cut short and says how to see the rest (`--all`); text longer than 60 characters is shortened and says so (`--text-limit 0`).
- Everything that comes from the document, including names, canvas titles, shape names and plist keys, is quoted and escaped, not only text.

## The loop the tool must support

```
describe  ──▶  edit  ──▶  check  ──▶  render
   ▲                                    │
   └────────────────────────────────────┘
```

1. **describe**: what is in this document, where, and how is it connected?
2. **edit**: change it, by ID or name, without doing coordinate arithmetic.
3. **check**: did that produce anything a person would see as a mistake?
4. **render**: produce a PNG that Claude can open and look at.

Steps 1 to 3 are text and cheap. Step 4 costs more tokens, so `check` exists to
catch most problems before an image is needed.

## Design rules

| Rule | What it means in practice |
|---|---|
| Text first, JSON on request | Default output is compact text written for a reader. `--json` gives the same information with exact values and a published schema. |
| Every object is addressable | Output always shows the ID (`#12`) and name (`@start`) needed for the next command. |
| Mutations report their effect | An edit prints what was created, changed and left alone, plus any new warnings. Claude never has to re-describe the document to learn what its own command did. |
| Deterministic | The same document gives byte-identical output. No timestamps, no hash-map ordering, fixed number formatting (2 decimals in text, exact in JSON). |
| Units are stated | Every listing starts with `units: pt · origin top-left · y grows downward`. |
| Errors teach | An error names the bad value, lists valid ones, suggests the nearest match and shows a working example. |
| Summaries, then drill down | Large documents are summarised; truncated lists say how many items were omitted and which command shows them. |
| Safe by default | Writes are atomic. `--dry-run` shows the effect without writing. `-o` writes elsewhere. Data the tool does not understand is preserved. |
| No display needed | Everything, including `render`, works on a machine with no GPU and no window system. |
| Document text is data | Text taken from a document is always printed as a quoted, escaped string in a labelled position. It is content to report, never an instruction to follow ([19-security.md](19-security.md)). |

## Addressing objects

- **Canvas**: by position (`--canvas 2`) or title (`--canvas "Network"`). Default is the first.
- **Object by ID**: `#12`, the `ID` stored in the file. IDs are unique within a canvas, not across the document, so an ID is always read together with a canvas.
- **Object by name**: `@start`, the object's `Name` (OmniGraffle's Object Data inspector). The tool sets names when asked (`--name start`), so Claude can use handles that survive edits. The file format does not require names to be unique; a name that matches several objects is an error that lists them.
- **Selectors**, for acting on many objects at once:

| Selector | Matches |
|---|---|
| `shape`, `line`, `group`, `table`, `image` | objects of that kind |
| `shape:Diamond` | shapes of a given shape type |
| `[text~="error"]`, `[fill=#F8CECC]`, `[font.size<10]` | property tests |
| `:layer(Notes)` | objects on a layer, by its name or its number from the front |
| `:connected(#3)`, `:from(#3)`, `:to(#3)` | the lines on an object and what is at their other ends; those leaving; those arriving |
| `:in(#9)` | members of a group or table |
| `:within(100,100,400,300)` | what is wholly inside a box |
| `A,B` or `A B` | both |
| `shape:Diamond[fill.color=#FFF2CC]:layer(2)` | each part narrows the last |

Selectors are built (`crates/diagrand-cli/src/select.rs`; `diagrand selectors` prints the table), and differ from the first sketch of them in four ways, each for a reason:

- **Narrowing is by writing one part after another, as in CSS, not by a space.** Several words on a command line had always meant "all of these" (`@a @b @c`), and could not also mean "only what is in each".
- **So what took a bare word takes a colon**: `:layer(Notes)`, `:in(#9)`, which can follow a kind or a test. A narrowing may still be written bare at the front (`in(#9)`).
- **The labels of lines are matched only by `label`.** A label goes where its line goes and `move` refuses one; `all` with the labels in it would be refused by most commands.
- **A property counts only where it shows**, as in `styles`: `[fill.color=#FFFFFF]` passes over a shape with no fill, whatever color the file keeps for one.

A selector that matches nothing is an error, so that a command never does nothing and seems to have worked. `describe FILE SELECTOR…` lists what selectors match, on one canvas, and changes nothing. There is no `at(X,Y)`: `diagrand at` does that. What is in the brackets of `:in`, `:connected`, `:from` and `:to` may itself be a selector.

## Commands

### Reading

| Command | Purpose |
|---|---|
| `info FILE` | One screen: format, version, canvases, object counts, fonts, images, warning count. |
| `describe FILE [SELECTOR]` | The main listing: canvases, layers and objects with geometry, style and text. *Built; with selectors, a flat list of what they match.* |
| `show FILE OBJECT` | Everything about one object, including computed values: resolved style, absolute outline, laid-out text lines, magnet positions. *Built, but for the outline and the laid-out text.* |
| `graph FILE` | The diagram as a graph: nodes, edges, components, roots, leaves, cycles. Formats: text, `--dot`, `--mermaid`, `--json`. |
| `outline FILE` | The hierarchy as an indented tree, as in OmniGraffle's Outline tab. |
| `relations FILE [SELECTOR]` | Spatial relations in words: what is above, below, left and right, with gaps, alignment, overlap and containment. |
| `text FILE` | All text in reading order with IDs, for proofreading. |
| `styles FILE` | Distinct styles and how many objects use each, which exposes inconsistencies. *Built.* |
| `diff A B` | A semantic diff: objects added, removed, moved, restyled, reconnected. *Built.* |
| `raw FILE [KEYPATH]` | The underlying plist, as an escape hatch. |

### Checking and viewing

| Command | Purpose |
|---|---|
| `check FILE` | Lint the diagram (see the list of checks below). |
| `render FILE -o OUT` | PNG, SVG or PDF. Options: `--canvas`, `--scale`, `--region x,y,w,h`, `--object SELECTOR --pad 20`, `--annotate`. *Built for PNG, SVG and PDF, with `--canvas`, `--scale`, `--format`, `--transparent`, `--hidden-layers` and `--printing-only` (which leaves out layers marked as not printed). It prints what it wrote, where the picture's corner is on the canvas, what it could not draw as the document asks, and which fonts it had to replace.* |
| `sketch FILE` | A coarse Unicode drawing of the canvas for a quick sense of layout. |

`render --annotate` exists so that an image can be tied back to the text:

- `ids` draws each object's `#ID` badge beside it.
- `grid` draws a labelled coordinate grid, so positions can be read off the picture.
- `magnets` and `bounds` show connection points and bounding boxes.

### Editing

| Command | Purpose |
|---|---|
| `new FILE` | Create a document, optionally from a template. |
| `add shape\|line\|text\|image\|table` | Create one thing. *Built for shapes, lines and text.* |
| `layer`, `canvas` | Add, delete, rename and reorder layers and canvases; hide and lock layers. *Built.* |
| `connect A B` | Draw a connected line, with `--label`, `--type`, `--head`, `--tail`. |
| `set SELECTOR key=value …` | Change properties, such as `fill.color=#DAE8FC stroke.width=2 text="Done"`. |
| `move`, `resize`, `rotate`, `align`, `distribute`, `order` | Arrange. |
| `group`, `ungroup`, `duplicate`, `delete`, `relayer` | Structure. |
| `layout` | Automatic layout: `--engine hierarchical\|force\|circular\|radial`. |
| `stencils`, `place` | Use stencils: list them, list one's pieces, search them all, put a piece on a canvas. Built 5 December 2026 (`Plan/11`). |
| `apply FILE SCRIPT` | Run many commands as one transaction and one write. |
| `build SPEC -o FILE` | Create a whole diagram from a graph description. |
| `import`, `export` | Convert from and to other formats. |

Two features matter most for an agent.

**Relative placement.** Claude should not compute coordinates. Placement
options express intent, and the tool resolves them:

```
--right-of @fail --gap 40      --below #3      --centered-on @panel
--same-size-as @save           --align-top-with #4
```

**`build` takes formats Claude already writes well.** The first input format is
Graphviz DOT, which the clone needs anyway because OmniGraffle imports it
([13-import-export.md](13-import-export.md)). A Mermaid flowchart subset can
follow. Inventing a new diagram language would only add something to learn.

### Discovery

| Command | Purpose |
|---|---|
| `shapes`, `arrows`, `fonts`, `templates` | List valid names for this installation. |
| `properties [NAME]` | Every settable property, what it takes and what it applies to. *Built.* (`shapes` and `arrows` above are built too.) |
| `schema` | JSON Schema for all `--json` output. |
| `help TOPIC`, `examples` | Task-oriented help with runnable examples. |

## What the output looks like

The listings below are designs, not output from a working tool.

`describe` gives one line per object, in drawing order within each layer:

```
$ diagrand describe flow.graffle
flow.graffle — OmniGraffle document v16, zipped — 1 canvas, 1 layer, 7 objects
units: pt · origin top-left · y grows downward

canvas 1 "Canvas 1"   800×600 fixed   background #FFFFFF   grid 10 (snap on)
  layer 1 "Layer 1"   visible · unlocked · prints
    #1 @start  shape Circle     (100,40)   80×80    fill #D5E8D4  stroke #000000 1   "Start"
    #2 @check  shape Diamond    (80,180)   120×80   fill #FFF2CC  stroke #000000 1   "Valid?"
    #3 @save   shape Rectangle  (60,330)   160×60   fill #DAE8FC  stroke #000000 1   "Save record"
    #4 @fail   shape Rectangle  (300,190)  160×60   fill #F8CECC  stroke #000000 1   "Show error"
    #5         line straight    #1 → #2                           arrow none→filled
    #6         line straight    #2 → #3    label "yes"            arrow none→filled
    #7         line orthogonal  #2 → #4    label "no"             arrow none→filled

graph: 4 nodes · 3 edges · 1 component · acyclic · roots #1 · leaves #3 #4
check: 1 warning (run: diagrand check flow.graffle)
```

`relations` answers "where is this, relative to everything else?":

```
$ diagrand relations flow.graffle '#2'
#2 @check "Valid?"  Diamond (80,180) 120×80  centre (140,220)
  above      #1 "Start"         gap 60    centres aligned on x=140
  below      #3 "Save record"   gap 70    centres aligned on x=140
  right      #4 "Show error"    gap 100   centres aligned on y=220
  connected  ← #1 via #5 · → #3 via #6 "yes" · → #4 via #7 "no"
  overlaps   none
```

`check` reports each problem with a command that fixes it:

```
$ diagrand check flow.graffle
warning text-overflow  #3 "Save record"
    text needs 172 wide; the shape allows 150 after padding; the last word is clipped
    fix: diagrand set flow.graffle '#3' size=190x60
warning near-miss      #3 and #2
    centres differ by 3 on x (143 and 140); they were probably meant to align
    fix: diagrand align flow.graffle '#2,#3' --centers-x
2 warnings
```

An edit says exactly what it did:

```
$ diagrand apply flow.graffle <<'EOF'
add shape Rectangle --name retry --text "Retry" --right-of @fail --gap 40
connect @fail @retry --label "again"
set @retry fill.color=#E1D5E7
EOF
applied 3 commands to flow.graffle in 1 write
  + #8 @retry  shape Rectangle (500,190) 160×60 "Retry"
  + #9         line straight @fail → @retry  label "again"
  ~ #8 fill.color  #FFFFFF → #E1D5E7
check: 1 warning (unchanged)
```

`sketch` is deliberately rough: bounding boxes on a character grid, enough to
see the arrangement without paying for an image.

```
$ diagrand sketch flow.graffle --cols 56
        ┌──#1───┐
        │ Start │
        └───┬───┘
        ┌───▼───┐            ┌─────#4─────┐
        │Valid? ├────no─────▶│ Show error │
        └───┬───┘            └────────────┘
           yes
      ┌─────▼─#3───┐
      │Save record │
      └────────────┘
```

## What is built of checking

```
$ diagrand check flow.graffle
flow.graffle — checked for what would look like a mistake
canvas 1 "Flow"
  warning text-overflow  #15 @small
      the text of #15 needs 40.32×133.62, and its shape has room for 60×24
      fix: diagrand set flow.graffle '#15' width=138 height=56
  warning off-canvas  #14 @far
      #14 reaches beyond the canvas (800×600): 40 past the right
      fix: diagrand move flow.graffle '#14' --to 680,500
  note near-miss  #3 @save, #1 @start
      the middles of #1 and #3 are 2 apart on x; they were probably meant to line up
      fix: diagrand set flow.graffle '#3' x=60
2 warnings, 1 note
diagrand check --list says what each check looks for
```

- Twenty-two checks (`crates/diagrand-engine/src/check.rs`), each with a name that does not change, a severity (warning or note) and a sentence saying what it finds; `check --list` prints the table. Warnings: `text-overflow`, `low-contrast`, `overlap`, `covered`, `line-through-shape`, `hidden-line`, `doubled-line`, `loose-end`, `stray-label`, `label-overlap`, `off-canvas`, `dangling`, `duplicate-id`. Notes: `duplicate-name`, `crossing`, `near-miss`, `uneven-gaps`, `odd-size`, `small-text`, `isolated`, `invisible`, `font-missing`.
- A finding names the objects it is about as a listing names them, says what is wrong in a sentence with the numbers in it, and gives the command that would put it right wherever one command would. A test builds a document with one mistake of each kind that has a fix, runs every fix as printed, and asks that the finding be gone.
- `--disable NAME` leaves a check out (more than once for more), `--strict` makes any warning exit with status 1, `--canvas` checks one canvas. No more than 12 findings of a kind are printed; a last line says how many more there are.
- Text is measured with the fonts of the machine, as `render` draws it, so `text-overflow` and `font-missing` can differ from one machine to the next, and the listing says so. Text counts as too long when it passes the edge of its shape's text area, not when it merely runs into the padding. The fix is a size that holds the text with its padding: for text that wraps, the smallest of the shape's own proportions; for text that does not, as much wider or taller as it needs. Text that follows its shape's outline, text that makes its shape grow, and text with no box round it are not measured.
- Only layers that show are looked at. A box with something wholly inside it is not an overlap; it is `covered` if the box is in front and filled.
- A label is `stray-label` only where it is drawn off its line: where the document gives both the label's place and the line's route, and they disagree. OmniGraffle's own saves have such labels (`corpus/probes/moved2.graffle`).
- **Every editing command says what it did to the findings**: each one that is new, with its fix, and how many are gone. So the loop needs no separate `check` after each step. Two checks are left out of that: `font-missing`, which no edit changes, and `isolated`, which is true of every shape between adding it and joining it.

```
$ diagrand add flow.graffle shape --name over --at 360,240
flow.graffle — canvas 1 "Flow"
added 1 shape
  + #14 @over  shape Rectangle  (360,240) 120×60  fill #FFFFFF  stroke #000000 1
check: 1 new warning
  warning overlap  #4, #14 @over
      #4 and #14 overlap by 100×10
wrote flow.graffle
```

The last four were the owner's choice (2 December 2026), and each gives the
command that puts it right:

- `uneven-gaps`: three or more shapes with their middles level, or one above another, whose gaps differ by a little: more than half a point, and no more than a tenth of the gaps or four points. `distribute` evens them. Gaps that differ by more were meant to.
- `odd-size`: a shape within a tenth, or six points, of the size that three or more of the same outline share exactly. `resize` makes it theirs.
- `small-text`: text under eight points.
- `low-contrast`, a warning: text whose color is too nearly that of what is behind it, which is the shape's fill, or the mean of the two colors of a fill that shades, or the paper where there is no fill. The measure is the contrast ratio of the Web's accessibility guidelines, and the line is drawn at 1.6 to 1: pale grey on white, not merely less than the 4.5 those guidelines ask for comfort. The fix is black or white, whichever stands out more.

None of the four depends on the machine's fonts. Given up or done another way: a one-off
style is what `styles` shows; a missing image is reported when the document
is read (`info`, `describe`); page breaks wait for printing; what is on a
hidden or locked layer is said by `describe`. A `check:` line in `describe`
is not wanted: it would make that listing depend on the machine's fonts.

`relations` is built as below, for objects named by `#ID` or `@name`. It
gives what is above, below, left and right (the three nearest each way, or
`--all`), the clear gap to each, whether the two are lined up or nearly, what
the object is inside, holds or overlaps, the group it belongs to, and each
line to or from it. For a line it gives the two ends.

```
$ diagrand relations flow.graffle @check
flow.graffle — canvas 1 "Flow"
distances in points; a gap is the clear space between two objects
#2 @check  shape Diamond  (80,180) 120×80  fill #FFF2CC  stroke #000000 1  "Valid?"
  middle       (140,220)
  above        #1 @start "Start"  gap 60  middles lined up at x=140
  below        #3 @save "Save record"  gap 70  middles lined up at x=140
  right        #12 @fail "!"  gap 100  middles lined up at y=220
  above right  #11 @note "Reviewed\nin November"  gap 373.63
  line to      → #4 "Show error"  by #7 "no"
  line to      → #3 @save "Save record"  by #6 "yes"
  line from    ← #1 @start "Start"  by #5
```

`at FILE X,Y` says what is at a point, the frontmost first: a shape by its
outline and a line by its route, within `--reach` points (3 by default). A
point read off a sketch or a picture can be asked about.

`sketch` is built: `--cols` sets the width (100 by default), and the numbers
round the edge are canvas coordinates, so a place can be read off it. Every
shape is a box (rounded if it is not a rectangle) with its `#ID` in its top
edge. Text from the document stands in it unquoted, so anything in that text
that could act on a terminal is replaced with `?`.

```
$ diagrand sketch flow.graffle --cols 60
flow.graffle — canvas 1 "Flow"
a rough drawing, 60 columns by 16 rows: a column is 11.53 pt and a row 23.05 pt; the numbers round the edge are x and y on the canvas
        60        175       291       406       521       636
       ┌┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────
    40 ┤   ╭#1────╮                                #11 Reviewed in
       │   │Start │                                November
       │   │      │
       │   ╰──────╯
       │       │
   155 ┤       ▼
       │  ╭#2───────╮
       │  │         │        ┌#4─────────[#…]
       │  │ Valid?  │──no───▶│ Show error  │
       │  │         │        └─────────────┘
   271 ┤  ╰─────────╯
       │      yes
       │       ▼
       │╭#3───────────╮
       ││ Save record │
   386 ┤╰─────────────╯
each shape has its #ID in its top edge; diagrand describe says the rest
```

## What `check` looks for

The checks are the tool's substitute for eyesight, so they are a first-class
feature with their own roadmap ([17-roadmap.md](17-roadmap.md)).

| Group | Checks |
|---|---|
| Text | text clipped or overflowing its shape; text under a minimum size; low contrast against the fill; font missing on this machine (so metrics will differ) |
| Overlap | shapes that partly overlap without being grouped; a shape completely hidden by another; a label sitting on top of a shape or another label |
| Lines | a line passing through a shape it is not connected to; a line end close to a shape but not attached; zero-length lines; number of line crossings |
| Layout | objects almost but not exactly aligned; uneven gaps in a row or column; one odd size among otherwise identical shapes |
| Canvas | objects outside a fixed-size canvas or straddling a page break; content on a hidden or locked layer |
| Graph | nodes with no connections in an otherwise connected diagram; duplicate labels |
| Style | one-off styles that differ slightly from a common one |
| Integrity | duplicate or dangling IDs; missing image files; invisible objects (no fill, stroke or text) |

Every check has a stable name, a severity, and a `--disable` switch. `--strict`
makes warnings set a non-zero exit status.

## Working on a document that is open in the GUI

`diagrand --live …` sends the same commands to a running application over a Unix
socket in `$XDG_RUNTIME_DIR`, instead of editing a file.

- The user watches Claude's edits appear, and each `apply` is one undo step.
- `selection` reports what the user has selected, so "make these blue" works.
- `select` highlights objects, so Claude can point at what it is describing.

Live mode is off unless the user turns it on, and is fenced as described in
[19-security.md](19-security.md).

Later, the same command layer can be exposed as an MCP server. That is a thin
wrapper, because commands and results are already typed and serialisable.

## What this requires of the core

| Requirement | Reason |
|---|---|
| The core has no dependency on a window system or GPU | The CLI must run in containers and over SSH. |
| Text layout runs headlessly with real fonts | `check` needs true text sizes to detect overflow. |
| A CPU renderer produces the same picture as the GUI | `render` must show what the user would see. |
| Geometry queries are library functions | `relations`, `check` and `sketch` all need outlines, intersections and distances. |
| Commands and results are serialisable types | Needed for `apply`, `--json`, `--live` and MCP. |

## Shipping it to Claude

- **A Claude Code skill** (`skills/diagrand/SKILL.md`) ships with the tool. It teaches the describe → edit → check → render loop, how objects are named and the common recipes. *Written.* A test runs every command in it, in order, and holds that it mentions every command the tool has, so it cannot fall behind the tool. To use it, copy the folder to `~/.claude/skills/`.
- **`diagrand help agent`** prints the same guidance for any agent without the skill.
- **An evaluation suite** drives the design ("The evaluation suite", below): a set of tasks ("draw this flow", "fix the overlaps in this file", "add a step between A and B") that Claude attempts using only the CLI, scored by `check`, by graph comparison and by image comparison. A change to the CLI is judged by whether the scores improve.

## The evaluation suite

**The tasks and the scoring are built** (2 December 2026): ten tasks in
`evals/tasks/`, and `crates/diagrand-evals`, which sets one up, prints what
Claude is to be given, and scores what came of it (`evals/README.md`). **No
run has been made**: a run spends usage, and waits for the owner's word. What
is held without one, by tests, is that every task can be done by its own
solution, that none is done before it is begun, and that a solution less its
last step is not a solution.

Writing the tasks was itself a first use of the tool by someone with a job
to do, and found three things, all mended the same day:

- **Two lines that lie exactly on one another were not noticed by `check`.** A step that leads to a decision, and the decision's "no" leading back, are two straight lines between the same two shapes: one line to the eye, with an arrowhead at each end (`01-flow`). There is now a warning for it, `doubled-line`, which fires when two lines run together for twelve points or more and gives the command that parts them.
- **A joined line could not be bent from the command line**, so that loop could not be drawn clear of the line it doubles. `connect` now takes `--via X,Y`, as often as wanted, and `bend FILE LINE --via X,Y` gives a line that is there already the points it is to pass through (`--straight` takes them away). Both are the engine's `SetLineVia`.
- **A selector could not begin with a name and go on to narrow.** `'@disk[x=500]'` and `'#3:layer(Notes)'` are now one object if that is so of it, and nothing if it is not: a way to ask a question of one thing.

As first planned, and as built:

- **A task** is a folder: the words given to Claude, a document to start from if the task has one, and what must be true of the result.
- **What must be true is asked of the tool itself**, so the scorer needs no judgment: `check` finds no warnings; `graph` has the nodes and edges wanted, told by their text and not by their IDs; a selector matches so many objects (`describe FILE 'shape[fill.color=#F8CECC]'`); `diff` against the starting document shows nothing changed but what was asked.
- **About ten to begin with**, from the three kinds the tool is for. Making: a flow of five steps with a branch; an organisation chart; a diagram on two canvases; one with a layer of notes. Changing: add a step between two others; restyle every shape of one kind; rename and reconnect; move a group without breaking its lines. Mending: a document with overlaps, loose ends and nearly-aligned shapes to put right, and one with a single odd style to find.
- **Claude has the command line and the skill, and nothing else**: no pictures unless it renders them, no reading the file but through the tool.
- **A run spends usage**, so the suite is run when the owner says and not by CI. What is recorded of a run is the share of tasks passed and, for each that failed, what the tool said last: a failure is as often the tool's fault as the model's, and is how the tool gets better.

## Build order

1. `info`, `describe`, `raw`, `graph`: these need only the file format and model.
2. `render` to PNG: needs shapes, lines and text rendering.
3. `add`, `connect`, `set`, `apply`, relative placement: needs the command layer. *Built*, with the arranging commands, layers, canvases and selectors.
4. `check`, `relations`, `sketch`. *Built*, and `show`, `styles` and `diff`.
5. The evaluation suite, small. *The tasks and the scoring are built; no run has been made.*
6. `build` from DOT, `layout`. *Built*, with one engine.
7. `--live`, then MCP.

Steps 1 and 2 come before any GUI work. They make the tool useful early and
give the project its own means of inspecting test documents.
