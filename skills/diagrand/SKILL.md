---
name: diagrand
description: Read, check, build and edit OmniGraffle diagrams (.graffle files) from the command line with the diagrand tool. Use when asked to draw or change a flowchart, architecture diagram, org chart or any other diagram that should open in OmniGraffle or Diagrand, or to say what an existing .graffle file shows.
---

# Working on diagrams with `diagrand`

`diagrand` reads and changes OmniGraffle documents without a screen. You
cannot see the diagram, so work in this loop:

1. **Read**: `diagrand describe FILE` lists every object with its place, size, style and text.
2. **Change**: one command at a time, or many in one `diagrand apply` script.
3. **Read the report**: every change says what it did, and ends with `check:` lines if it made something look wrong (or put something right).
4. **Look**, when it matters: `diagrand sketch FILE` is a drawing in characters, cheap; `diagrand render FILE -o out.png` is the real picture.

Coordinates are in points. X grows to the right and **Y grows downward**. A
position is the top left corner of an object.

## Naming objects

- `'#3'` is the object with ID 3. **Quote `#`**, or the shell reads it as a comment.
- `@save` is the object named `save`. Give every shape you add a `--name`, and use names from then on.
- Several objects: `'#3,#4'`, or `@a @b @c`.
- IDs and names are in `describe`'s listing and in every report.

Objects can also be chosen by what they are, wherever a command takes objects.
**Quote a selector**: the shell reads brackets and parentheses otherwise.

| Selector | Chooses |
|---|---|
| `shape`, `line`, `group`, `table`, `image`, `all` | every object of that kind |
| `label` | the labels of lines (nothing else matches them: they go with their lines) |
| `'shape:Diamond'` | shapes with that outline |
| `'[fill.color=#F8CECC]'`, `'[font.size<10]'`, `'[text~=error]'` | by a property: `=`, `!=`; for numbers `<` `<=` `>` `>=`; for text `~=` (has it in it) |
| `':layer(Notes)'`, `':in(@group)'`, `':within(X,Y,W,H)'` | on a layer, inside a group, wholly inside a box |
| `'@save[fill.color=#DAE8FC]'`, `'#3:layer(Notes)'` | one object, if that is so of it: a way to ask |
| `':connected(@a)'`, `':from(@a)'`, `':to(@a)'` | the lines on an object and what they join it to; leaving it; arriving |

Put one after another and each narrows the last: `'line:from(@check)[stroke.width>1]'`.
`diagrand describe FILE SELECTOR` lists what a selector matches and changes
nothing: look before you `set` or `delete` by selector. `diagrand selectors`
prints all of this.

## A session

```sh session
diagrand new flow.graffle --title "Sign-up"
diagrand add flow.graffle shape Circle --text "Start" --at 100,40 --width 80 --height 80 --name start
diagrand add flow.graffle shape Diamond --text "Valid?" --below @start --width 140 --height 80 --name check fill.color=#FFF2CC
diagrand add flow.graffle shape --text "Save the record" --below @check --name save
diagrand add flow.graffle shape --text "Show an error" --right-of @check --gap 80 --name fail fill.color=#F8CECC
diagrand connect flow.graffle @start @check
diagrand connect flow.graffle @check @save --label yes
diagrand connect flow.graffle @check @fail --label no
diagrand add flow.graffle label --on 'line:from(@start)' --text "begin" --along 0.4 label.offset=10
diagrand same-size flow.graffle @check @save --width
diagrand describe flow.graffle
diagrand check flow.graffle
diagrand show flow.graffle @check
diagrand describe flow.graffle 'shape[fill.color=#FFF2CC]' 'line:from(@check)'
diagrand styles flow.graffle
diagrand sketch flow.graffle
diagrand render flow.graffle -o flow.png --scale 2
```

Things to notice:

- `--below @start` (also `--above`, `--left-of`, `--right-of`, with `--gap`, 40 by default) places a shape beside another, centred on it. You rarely need to work out coordinates.
- A shape given no `--width` and `--height` is 120 by 60, or the size of the object it is beside, **and grows to hold its text**. Give both to fix the size.
- A label is turned by `label.turn` (`horizontal`, `vertical`, `along`, `across`, `angle`, `angle-to-line`) and `label.angle` (from -180 to 180) for the last two: `set FILE '#9' label.turn=angle-to-line label.angle=45` keeps it 45° from its line as the line moves.
- `connect FROM TO` draws a line that stays attached when either end moves. The arrowhead is at TO. A shape may have magnets, points where lines attach, which `show` lists numbered from 1 with where they are; `--from-magnet N` and `--to-magnet N` put an end on one. Without them an end goes to the magnet nearest the other end, or to the outline. `set FILE OBJECT magnets=compass` gives an object one of OmniGraffle's sets of magnets (`none`, `top-bottom`, `sides`, `compass`, `corners`, `eight`, `1-per-side` to `10-per-side`), or points of its own (`magnets='0,-0.5; 0,0.5'`, counted from its middle with its width and height as 1, so 0.5 is its edge); `add FILE magnet --on OBJECT --at X,Y` gives an object one more magnet there. `connections=no` makes an object take no new lines, `line.connects=no` keeps a line's own ends from being attached to anything, and `line.labels=no` keeps shapes dropped on a line from becoming its labels, as OmniGraffle's Connections inspector does; what is attached already stays, and `connect` refuses the rest, saying which setting to change.
- `name=value` words set properties as the object is made.
- `diagrand style FILE OBJECT --words "go on" bold color=#C00000` styles some of an object's words, wherever its text has them (all of them without `--words`), and keeps every other style: `bold`, `italic`, `underline`, `no-bold` and so on, `font=NAME`, `size=POINTS`, `color=#RRGGBB`, and `align=left` (`center`, `right`, `justify`) for the paragraphs the words are in. `set font=` or `set font.size=` changes all the words at once and keeps the rest of their styles too (words that were bold or italic stay so, whatever face is set); only `set text=` makes the words one style.
- `font.kerning` adds space after each letter, in points (negative draws them together), and `text.leading` adds space between lines; both keep every other style of the words.
- `text.fit` says what happens when words need more room than their shape has: `overflow` (they run past its edge), `clip` (cut at its edge, drawn ending in "…"; the words themselves are kept whole), `grow` (it grows taller when they change), `fit` (it takes their size) or `follow` (they are set in its outline).
- `stroke=double` draws an outline or a line as two lines with a gap between them, a half of `stroke.width`, so give it a width of 3 or more; `stroke=single` makes it one again.
- `diagrand flip FILE '#12' --vertically` (or `--horizontally`) turns objects over. A shape is turned over where it is, its words reading as before; a group is turned over as a whole, each thing in it turned over and put where its mirror image is, so that what was at the bottom is at the top. Lines attached follow.
- `diagrand reverse FILE '#9'` makes a line run the other way: what its ends are on is swapped, so its arrowhead points back. `head.scale` and `tail.scale` size an arrowhead (1 is its usual size).
- `note` is a note kept with an object and drawn nowhere, as OmniGraffle's Object Data keeps one: plain words, `\n` between lines in a shell's `$'…'` (`set FILE @start $'note=Checked\nby Ann'`); empty takes it away. `locked=yes` protects an object from change.
- `diagrand image FILE @logo --picture logo.png` fills a shape with a picture (PNG, JPEG, TIFF or PDF), and `--remove` takes it away; `--natural-size` makes each shape the size its picture has of itself, about its middle; `image.sizing` (`stretched`, `tiled`, `natural`), `image.scale`, `image.offset.x` and `image.offset.y` (0 in the middle, 1 just out of the shape to the right or upward, -1 to the left or downward) and `image.opacity` say how it fills the shape. `shadow.behind` is `layer` (the shadow falls behind everything on the layer) or `object` (behind the object alone). A flat document that gains a picture is written zipped.
- **An equation** is words in LaTeX, marked: `add FILE text --text '$x = \frac{-b \pm \sqrt{b^2-4ac}}{2a}$' --at 40,40 equation=yes`, or `set FILE OBJECT equation=yes` for words already there. Diagrand draws them as mathematics, as TeX would, in the words' size and color, centred unless the words say left or right; words that stand alone take the size of the equation. The words stay as they are, dollar signs and all, so other programs show the LaTeX. `describe` says `equation` before them, and `check` measures what is drawn. LaTeX that cannot be read is drawn as its words; `render` draws it either way.
- `--like OBJECT`, on `add` and `connect`, draws the new object as another of its kind is drawn: fill, stroke, shadow, how its words are set, and for a line its arrowheads and kind. It is the quick way to keep a diagram consistent: `add FILE shape --text "Try again" --right-of @fail --like @fail`. `name=value` words given with it are set after, and win.
- A line runs straight between its two shapes. To send it another way, give it a point to pass through: `connect FILE @check @enter --label no --via 300,190`, or for a line already there `diagrand bend FILE '#9' --via 300,190` (`--straight` undoes it). **Two lines between the same two shapes lie on one another** unless one of them is bent this way; `check` says so (`doubled-line`) and gives the command.

## From a description to a diagram

When you know what joins what, do not work out where things go. Say it as a
graph in DOT and let the tool lay it out:

```
digraph orders {
    node [shape=box, style="rounded,filled", fillcolor="#DAE8FC"];
    receive [label="Receive order"];
    paid    [label="Paid?", shape=diamond, fillcolor="#FFF2CC"];
    receive -> paid;
    paid -> pack   [label="yes"];
    paid -> remind [label="no"];
    remind -> paid;
}
```

`diagrand build orders.dot -o orders.graffle` makes a shape for each node and
a line for each edge, joined, and lays the whole out in ranks. Each node's
name becomes its shape's `@name`, so you can go on with `set`, `move` and the
rest. It reports anything in the graph it did not use.

- DOT draws an ellipse unless told: say `node [shape=box]` for boxes. `diamond`, `circle`, `hexagon`, `cylinder`, `note` and others are understood.
- `rankdir=LR` in the graph, or `--direction right` on the command, runs it across instead of down.
- For a diagram that is already there, `diagrand layout FILE` does the same placing by its lines (`--direction`, `--gap`, `--rank-gap`); name objects to lay out only those. After adding to a diagram, `layout` again puts everything in order.

```sh session
diagrand layout flow.graffle --dry-run
```

## Ready-made pieces

A stencil is a set of pieces to copy onto a canvas: the boxes of a flowchart,
the parts of a UML diagram, the machines of a network.

```sh session
diagrand stencils Flowchart
diagrand place flow.graffle Flowchart Database --at 400,300 --name store --dry-run
diagrand insert flow.graffle 'line:to(@save)' --with Flowchart Process --name review --dry-run
```

`insert` puts a piece into a line: the line then ends on the piece, and a line
like it runs on from the piece to where the first one went. Nothing else moves,
so make room first if the line is short (`move FILE 'all[y>=300]' --by 0,100`).

## Many changes at once

A script is the same commands without `diagrand` and without the file, one to
a line. All of it is applied as one change and written once; if any line
fails, nothing is written and the error names the line.

```sh session
diagrand apply flow.graffle steps.txt
```

where `steps.txt` holds, for example:

```
# lines beginning with # are skipped
add shape --text "Send email" --below @save --name mail
connect @save @mail
set @mail fill.color=#DAE8FC
align @start @check @save @mail --center
distribute @start @check @save @mail --down --gap 40
```

`diagrand apply FILE -` reads the script from standard input. Add `--dry-run`
to any changing command to see the report without writing.

## Layers and canvases

A canvas is one drawing; a document may hold several. A canvas has layers,
which can be hidden or locked together. `describe` lists both.

```sh session
diagrand layer flow.graffle add Notes
diagrand add flow.graffle text --text "Draft" --at 300,40 --name draft
diagrand layer flow.graffle hide Notes
diagrand layer flow.graffle activate 2
diagrand canvas flow.graffle add Details
diagrand canvas flow.graffle size Details 600 400
diagrand canvas flow.graffle grid Details 10 snap show
diagrand add flow.graffle shape --text "More about saving" --at 40,40 --canvas Details
```

- A layer is named by its **number from the front (1 is the front one)**, as `describe` numbers it, or by its name. A new layer goes in front and becomes the active one: **new objects go on the active layer**, which `describe` marks `active`, so `activate` another when you are done with it.
- A hidden layer is not drawn or exported, but its objects are still there and still listed. A layer marked `no-print` is drawn unless `render` is given `--printing-only`, which leaves it out as an export from the window does. A locked layer's objects cannot be changed until it is unlocked.
- A new canvas has the size and grid of the one being worked on (`--like CANVAS` for another's). `canvas FILE size CANVAS W H` gives it a page of that size, `fit` makes it as large as what is on it, `infinite` gives it no edges; `canvas FILE grid CANVAS` takes any of a spacing, `snap` or `no-snap`, `show` or `hide`. Every command works on the first canvas unless given `--canvas`; a script works on one canvas throughout.
- Deleting a layer or a canvas deletes what is on it. The report lists what went.

## The commands

Reading, which changes nothing:

| Command | Gives |
|---|---|
| `describe FILE` | every canvas, layer and object |
| `graph FILE` | the diagram as a graph: nodes, edges, roots, leaves (`--dot` for Graphviz) |
| `show FILE @name` | everything about one object: every property as `set` takes it, text in full, where its magnets are |
| `styles FILE` | which objects are drawn alike and which stand out; a style used once among many alike is often a slip |
| `diff BEFORE AFTER` | what differs between two versions of a document: added, removed, moved, restyled, rejoined |
| `relations FILE @name` | what is above, below, left and right of an object, the gaps, whether they line up, its lines |
| `at FILE X,Y` | what is at a point, the frontmost first |
| `check FILE` | what would look like a mistake, with the command that fixes each (`check --list` explains the checks) |
| `sketch FILE` | a rough drawing in characters, with canvas coordinates round the edge |
| `render FILE -o OUT.png` | the picture; also `.svg` and `.pdf` |
| `info FILE` | one screen about the file |

Changing:

| Command | Does |
|---|---|
| `new FILE` | an empty document |
| `add FILE shape [OUTLINE]` | a shape; `diagrand shapes` lists the outlines |
| `add FILE text --text WORDS` | words with no box |
| `add FILE line --from X,Y --to X,Y` | a line attached to nothing |
| `add FILE label --on LINE --text WORDS [--along SHARE]` | a label on a line that is there, a share of the way along it (0.5 if not given); `label.offset=POINTS` moves it to one side |
| `connect FILE FROM TO [--label WORDS] [--via X,Y]` | a line attached at both ends, by way of a point if one is given |
| `bend FILE LINE --via X,Y` (or `--straight`) | the points a line passes through |
| `set FILE OBJECTS name=value …` | properties; `diagrand properties` lists them |
| `move FILE OBJECTS --by DX,DY` or `--to X,Y` | moves; attached lines and their labels follow |
| `resize FILE OBJECTS --width W --height H` | a new size |
| `align FILE FIRST OTHERS --left` (or `--center --right --top --middle --bottom`) | lines the others up with FIRST, **which stays where it is** |
| `align FILE OBJECTS --left --with-canvas` (or any of the six) | lines each up with the canvas, which must have a set size |
| `align FILE OBJECTS --grid` | puts the top left corner of each on the canvas's grid, at the nearest grid point; the canvas needs a grid spacing (`canvas FILE grid 1 10`) |
| `distribute FILE OBJECTS --across` or `--down`, `[--gap N]` | equal gaps; lines are not counted |
| `same-size FILE OBJECTS --width` and/or `--height` | each as wide or as tall as the largest, its middle staying put; lines are passed over |
| `order FILE OBJECTS --front` (or `--back --forward --backward`) | which is drawn on top |
| `group FILE OBJECTS [--name N]`, `ungroup FILE GROUP` | groups |
| `group FILE OBJECTS --into GROUP` | objects put into a group that is there already, in front of what is in it |
| `duplicate FILE OBJECTS [--by DX,DY]` | copies |
| `place FILE STENCIL PIECE --at X,Y [--centered] [--name N]` | a copy of a piece of a stencil, its top left corner (or with `--centered` its middle) at X,Y; `diagrand stencils` lists the stencils and `diagrand stencils STENCIL` its pieces |
| `replace FILE OBJECTS --with STENCIL PIECE` | a piece of a stencil in the place of each object (a shape, a group or a table): the piece's outline, style and proportions, taking up as much room as the object did (the same width times height) about the same middle, and made larger only if its words would not fit; the object's ID, name, lines and, shape for shape, its words, its picture and its rotation are kept. `--own-size` keeps the piece's size instead |
| `swap FILE FIRST SECOND` | two objects exchange places, middle for middle, and each takes over the lines that were joined to the other: every line runs where it ran, so two steps of a flow change places in the order |
| `insert FILE LINE --with STENCIL PIECE [--at X,Y] [--name NAME]` | a piece of a stencil into a line, its middle at the middle of the line or at X,Y, on the line's layer: the line ends on the piece and a copy of the line, with a new ID, runs on from it to what the line ended on, both with the line's stroke and arrowheads. The old ends keep their magnets; a point the line passed through that is under the piece goes; a label stays with the half it is on, as far along that half as it was along the line |
| `layer FILE add [NAME]`, `layer FILE delete LAYER`, `rename LAYER NAME`, `show`, `hide`, `lock`, `unlock`, `print`, `no-print`, `activate LAYER` | a canvas's layers |
| `layer FILE move LAYER --front` (or `--back`, `--to N`) | which layer is in front of which |
| `layer FILE move LAYER --to-canvas CANVAS [--copy]` | a layer, with what is on it, to another canvas, in front of its layers; with `--copy` it stays here too. What goes is pasted there with new IDs, and lines attached to what stays go |
| `relayer FILE OBJECTS --to LAYER` | objects to another layer, in front of what is on it; with `--in-front-of OBJECT` just in front of that object there, with `--back` behind everything there |
| `relayer FILE OBJECTS --to-canvas CANVAS` | objects to another canvas, onto its layer in hand, as cutting and pasting would: lines attached to what stays go, and what is made there has new IDs |
| `canvas FILE add [NAME] [--like CANVAS]`, `canvas FILE delete CANVAS`, `canvas FILE rename CANVAS NAME`, `canvas FILE move CANVAS POSITION` | a document's canvases |
| `canvas FILE size CANVAS W H` (or `fit`, `infinite`), `canvas FILE grid CANVAS [SPACING] [snap\|no-snap] [show\|hide]` | a canvas's page and grid |
| `canvas FILE note CANVAS "WORDS"` | a note kept with a canvas, drawn nowhere; `""` takes it away |
| `canvas FILE scale CANVAS "1 in = 1 ft"` | what a canvas is measured in and to what scale: what its rulers say; it changes no geometry |
| `canvas FILE guides CANVAS --upright X,X --level Y` | a canvas's ruler guides, upright ones by where they are across and level ones by where they are down; `""` for none; one not given stays as it is |
| `end FILE LINE --head --on OBJECT [--magnet N]`, `end FILE LINE --tail --at X,Y` | an end of a line put on an object, attached (on a magnet of it, if given), or at a place, attached to nothing |
| `document FILE brand NAME` (or `none`) | the brand a document says it was made in |
| `document FILE data FIELD "WORDS"` | its Document Data: subject, copyright, version, description, comments, or the lists authors, organizations, languages, keywords, projects (items parted at commas); `""` takes it away; `info` shows it |
| `canvas FILE background CANVAS '#RRGGBB'` (or `brand`, the background of the brand the document was made in) | the color of a canvas's background |
| `canvas FILE background CANVAS --picture FILE [--fit stretch\|tile\|natural]`, `--no-picture` | a picture behind everything on a canvas, over its color; `--fit` alone changes how it is fitted |
| `layout FILE [OBJECTS]` | shapes placed in ranks by the lines between them |
| `build GRAPH.dot -o FILE` | a new document from a graph in DOT, laid out |
| `delete FILE OBJECTS` | removes them, and the lines attached to them (`--keep-lines` leaves those, let go) |

Every changing command takes `--canvas NAME` for documents with several
canvases, `-o OUT` to write a copy, and `--dry-run`.

## Reading a report

```
$ diagrand move flow.graffle @fail --by -100,0
flow.graffle — canvas 1 "Sign-up"
moved 1 object by (-100,0); 1 line followed
  ~ #4 @fail  position (290,160) → (190,160)
  ~ #8  line now runs (140,200) to (260,200)  (was (140,200) to (360,200))
check: 2 new warnings
  warning overlap  #2 @check, #4 @fail
      #2 and #4 overlap by 20×80
  warning hidden-line  #8
      nothing of line #8 shows: the shapes it joins overlap or touch
wrote flow.graffle
```

`+` is something made, `-` something removed, `~` something changed. A `check:`
block means your change made the diagram look wrong: read it and fix it, with
the `fix:` command if one is given. `check: 1 gone` means you put something
right.

## Habits that work

- Describe before you edit a document you did not make.
- Before a risky change, write to a copy (`-o next.graffle`) and `diff` the two: it says what really changed, which is the check that you changed only what you meant to.
- When the diagram should look uniform, run `styles`: every object ought to fall into a few styles.
- For more than a few shapes, describe the graph in DOT and `build` it, or `connect` everything and run `layout`: it is quicker and neater than placing by hand. Place by hand (`--below`, `--right-of`, then `align` and `distribute`) when the arrangement itself means something.
- After building, run `check`. Warnings are worth fixing. Notes (`near-miss`, `uneven-gaps`, `odd-size`, `small-text`, `crossing`) are worth a look: most say that something is nearly, but not quite, like its neighbours, and give the command that makes it so.
- Lines are listed with what they join (`#1 → #2`); a line shown with coordinates instead is attached to nothing.
- To restyle many objects, one `set` with several objects and several `name=value` words.
- Colors are `#RRGGBB`. Sizes and places are plain numbers, in points.
- Keep to one brand, so the diagram looks of a piece: `diagrand brands` lists the two that come with the tool (`Light`: white canvases, pale colors, dark gray borders and lines, black words; `Dark`: black canvases, strong colors, dark gray shapes with thin white borders and bold white words, light yellow lines), and `diagrand brands NAME` names each color. If the user has a brand of their own, it is a TOML file (`diagrand brands FILE.toml`), with its colors, its fonts (each may list families to use in turn, the first installed being used; `diagrand brands NAME` marks one that is not installed), and named styles whose settings are given to `set` as they stand (a style's `for` says whether it is for shapes, lines or text); a GIMP palette (`.gpl`) is read as a brand of colors alone.
- A brand's styles are given to what is made with `--style NAME` on `add` and `connect` (`diagrand add FILE shape --style "Standard Shape" --at 100,100`; Light and Dark name theirs Standard Shape, Standard Line and Standard Text), from the brand named by `--brand` (Light, Dark, one of the user's by name, or a file), or else the brand the document was made in (`diagrand info` says which), or else Light. An outline given and settings given as name=value win over the style. `diagrand brands --from DOCUMENT` prints a brand made from a document, everything in it on the brand, as TOML to save, prune and rename; saved in `~/.config/diagrand/brands`, the window offers it and `--brand` finds it by name.
- Stencils are ready-made pieces, some of several shapes grouped: `diagrand stencils` lists them (Shapes, Flowchart, UML and Network come with the tool; the user's own are `.gstencil` files in the folder it names, and a `.gstencil` file anywhere can be named by its path), `diagrand stencils UML` lists a stencil's pieces with their sizes (what is on a layer marked `no-print` is not a piece: a stencil's headings are kept on one), and `diagrand stencils --search WORDS` finds pieces in them all. `diagrand place FILE Network Server --at 400,200 --name host` puts a copy on the canvas: it has the piece's size and style, and its pictures if it has any, no name unless `--name` gives one, and nothing ties it to the stencil afterwards. A stencil is itself a document: `diagrand stencils UML --copy-to mine.gstencil` writes a copy to edit with the same commands.
- When an error has a `hint:`, it says what to type instead.
- Text is measured with the fonts on this machine. On another machine a box may be a few points off; `check` there will say if it matters.
