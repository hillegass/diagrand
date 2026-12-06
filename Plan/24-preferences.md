# What preferences might hold

Begun on 5 December 2026 at the owner's word: "Make a document in the plan
directory of stuff we might put in the preferences when we create them.
Let's not do it now." **Nothing here is built, and nothing is to be built
until the owner says.** It is a list to add to: whenever something turns out
to be forgotten between one run of the program and the next and somebody
minds, or a number is fixed in the code that a person might want otherwise,
it goes here.

What brought it up: View ▸ Smart Guides. It is a switch of the window's, on
when the program starts, and a person who turns it off must do so again
every time, because the program remembers nothing of the kind.

## What is remembered today

Nothing that is a preference. What the program keeps on a disk of its own
is: copies of documents with changes not yet saved, to offer back after a
crash; a person's stencils, in a folder; a person's brands, in a folder.
Everything else is in a document, or is a field of a window and gone when
the window is.

A new window takes three switches from the window it was opened from (the
grid showing, the rulers, the smart guides), which is why they seem to be
kept while the program runs. The first window always starts the same way.

## What might go in

Each says where it is today. "The window's" means a field of `Win` in
`diagrand-app`, lost when the window closes.

### How the window looks

| What | Today |
|---|---|
| Smart Guides on or off | The window's (`smart_guides`), on to begin with |
| The grid shown or hidden | The window's (`grid`) |
| The rulers shown or hidden | The window's (`rulers`) |
| Every magnet shown (View ▸ Magnets) | The window's (`magnets`), off to begin with |
| The sidebar open or closed | The window's (`sidebar`); every window begins with it closed |
| The inspector open or closed, and which of its five tabs shows | The window's (`inspector`, `tab`) |
| Which parts of the inspector are folded away | The window's (`folded`) |
| How large a new window is, and where on the screen | Fixed in the code; only a least size is set |
| How the stencil library's panel is divided between the outline and the pieces | A third and two thirds, fixed (`OUTLINE_SHARE`); the bar can be slid, and where it was slid to is lost |
| Which stencils and categories are unfolded in the outline, and which stencil is selected | The window's (`StencilsPanel`) |

### How things are drawn and moved

| What | Today |
|---|---|
| How near a smart guide must be to pull | Five pixels, the same as a press (`canvas::REACH`). The owner chose a gentle pull, and said a person who dislikes where it comes to rest can nudge with the arrow keys; somebody with a less steady hand might want it stronger |
| The style each tool draws in: a new shape's fill and stroke, a new line's arrowheads, new words' font | The window's (`templates`), set from the panel of a tool's styles |
| Which shape the shape tool draws | The window's (`shape`) |
| Whether a tool is put down after one use or kept until another is chosen | Put down, unless it was taken by a double click or with Shift (`tool_kept`); a preference would say which is usual |
| Whether a canvas made new snaps to its grid, and how far apart the grid's lines are | A new canvas does not snap; what it is afterwards is the canvas's own, in its document |

### What new things begin as

| What | Today |
|---|---|
| The brand a new document is made in | Asked on a sheet each time, which offers Light first, each time: that was the owner's wish (3 December 2026), so a preference here would be which brand is offered first, and is wanted only if the owner comes to want another |
| The gaps a layout leaves, and which way it runs | The window's (`layout`) |
| How far apart Alignment spaces things, across and down | The window's (`space_by`) |
| Whether Alignment lines things up with each other or with the canvas | The window's (`align_to_canvas`) |
| What an export is: its format, how many pixels to the inch, which canvases | Chosen on the sheet each time (`ExportSheet`) |
| The form a document is saved in when it is new: zipped, a package, flat | Zipped, fixed |

### Where things are

| What | Today |
|---|---|
| The documents opened lately, for a File ▸ Open Recent | Not kept at all |
| The folder the last document was opened from or saved to | Not kept; the dialog begins where the system puts it |
| The folder a person's stencils are in | Fixed by the kind of machine (`stencil::user_folder`) |
| The folder a person's brands are in | Fixed by the kind of machine (`brands::user_folder`) |
| What was looked for last in the stencil library | The window's |

### Safety

| What | Today |
|---|---|
| How long after a change a copy is kept against a crash | A minute, fixed (`autosave::AFTER`) |
| Whether such copies are kept at all | Always |

## Likely candidates, from what the other three keep

Added on 5 December 2026 at the owner's asking: "Given what we know about
Omnigraffle, Lucidcharts, and draw.io, can you fill in some likely
candidates for the persistent preferences?"

**Where this comes from, and how far to trust it.** Lucidchart's and
draw.io's rows are from the reading recorded in
`Plan/research/lucidchart-and-drawio.md` (its items are cited as L and D),
and a few from memory of the two programs. OmniGraffle's are from memory of
its manual's chapter on its Preferences window, **not read again on the
day**: check them against the manual before any is built to match. The
application itself is not inspected, as always. "Today" is what Diagrand
does now.

The mark in the last column is my own guess at whether it is wanted here:
**Likely**, **Perhaps**, or **No**, with the reason where it is No.

### Starting up and new documents

| What they keep | Who | Here it would be | Today | |
|---|---|---|---|---|
| What the program shows when it starts: a chooser of templates, an empty document, or the documents that were open last time | OmniGraffle (its chooser of templates and stencils, or straight to a new document); draw.io (a start screen that can be turned off) | Begin with the documents open when it was last quit, or with the empty window | Always the empty window, or the document named on the command line | Likely |
| Which template a new document is made from | OmniGraffle | Which brand is offered first, and, when there are templates, which template | Light, each time, by the owner's wish | Perhaps |
| The units a new canvas is measured in | Lucidchart, draw.io (points, millimeters, inches) | The same, for a canvas made new | Points | Likely |
| The size of a new canvas's page, or that it has no edges | draw.io, Lucidchart | The same | One fixed beginning | Perhaps |

### Tools and drawing

| What they keep | Who | Here it would be | Today | |
|---|---|---|---|---|
| Whether a tool goes back to the selection tool after one use | OmniGraffle | The same | It goes back, unless taken by a double click or with Shift | Likely |
| The single keys that take up each tool | OmniGraffle (each tool's key can be changed) | A table of keys a person may change | Fixed: v, s, c, t, m and the rest | Perhaps |
| A default style for new shapes and another for new lines: "Set as Default Style" on something styled | draw.io (D 2.13, 1.18); Lucidchart (L 34) | What each tool draws in, kept from one run to the next; and a row in the canvas's menu, "Use This Style for New Shapes" | Each tool has its style (`templates`), from its panel, and loses it when the window closes | Likely |
| Whether a new line's ends attach to what they are let go on | Lucidchart (L 6, by document) | The same, for the line tool | They attach; a line's own `AllowToConnect` is kept in its document | Perhaps |
| What a double click on the bare canvas makes | Lucidchart (a text box, or a sticky note; L 39); draw.io (a small picker of shapes; D 2.1) | The same choice | To be looked at before it is offered | Perhaps |
| How far the arrow keys move what is selected, and how far with Shift | draw.io (a step, or the grid) | The same: the owner has said a person nudges with the arrow keys where a guide left a thing a little off | A point, and a longer step with Shift (`Command::Arrow`) | Likely |
| How far a duplicate is put from its original | OmniGraffle remembers the last offset and repeats it | The same | Fixed | Perhaps |

### Snapping and guides

| What they keep | Who | Here it would be | Today | |
|---|---|---|---|---|
| Separate switches for what a moved thing snaps to: the grid, other objects, guides | Lucidchart (three toggles, by document); draw.io | Smart Guides as now, and perhaps a tick for each kind inside it: edges and middles, even gaps, even sizes, ruler guides | One switch for all the smart guides; Snap to Grid is the canvas's | Perhaps |
| How the grid is drawn: lines or dots, its color, how many lines to a heavier one | Lucidchart (lines, simple lines or dots); draw.io (size and color); OmniGraffle keeps a grid's color and major spacing with the canvas | How the grid of a canvas that does not say is drawn | The canvas's own, from its document | Perhaps: mostly the document's |
| Whether the rulers, the grid and the guides show | All three | As in the first table above | The window's | Likely |

### Looks of the program

| What they keep | Who | Here it would be | Today | |
|---|---|---|---|---|
| A dark or a light window, or whatever the system has | draw.io (D 8.2); Lucidchart; OmniGraffle follows the Mac | The same for the window's own panels, apart from the brand of any document | One light look (`diagrand-ui-kit`'s theme) | Perhaps: a second look is a good deal of work |
| How the panels are arranged: fixed, floating, hidden | draw.io (five editor themes; D 8.1); OmniGraffle (inspectors in the window or loose) | Which side panels are open, their widths, the tab showing | The window's; widths fixed | Likely, as in the first table |
| The colors used lately, and a person's own palette | draw.io (recent colors, and schemes of its own by a file of settings); Lucidchart | The colors chosen lately, in the color panel | Not kept; a brand is where a set of colors is kept | Perhaps |
| The fonts offered first in the list | draw.io (a list in its settings); Lucidchart (a manager that turns fonts on; L 43) | Fonts used lately at the head of the family's list | Every family the machine has | Perhaps |
| The language of the menus | draw.io | | English only | No: there is one language |

### Libraries

| What they keep | Who | Here it would be | Today | |
|---|---|---|---|---|
| Which libraries of shapes are open in the panel | draw.io; Lucidchart | Which stencils are unfolded and which is selected | The window's | Likely |
| The pieces used lately | Lucidchart; OmniGraffle's stencil browser | "Recents" in the stencil library, offered to the owner on 5 December 2026 and not asked for | Not kept | Perhaps |
| Where a person's stencils and templates are kept, and other folders to look in | OmniGraffle (folders can be added) | The stencils folder and the brands folder, and others beside them | Fixed by the kind of machine | Perhaps |

### Saving and sending out

| What they keep | Who | Here it would be | Today | |
|---|---|---|---|---|
| Whether changes are saved by themselves, and how often | draw.io (autosave on or off) | Whether copies are kept against a crash, and after how long | Always, after a minute | Likely |
| What an export was last time, and named sets of export settings for each format | draw.io (presets by name, per format; D 9.1) | The export sheet opening as it was left: format, resolution, which canvases, a clear background | Chosen each time | Likely |
| What form what is copied takes for other programs | OmniGraffle (Copy As: a PDF, a PNG, and so on) | Whether a copy is put on the system's clipboard as a picture too, and of what kind | Words only go to the system's clipboard | Perhaps |
| Whether a picture that is exported carries the document inside it | draw.io ("Include a copy of my diagram"; D 9.2) | The same, once proposal 31 of `Plan/23` is built | Not built | Perhaps |

### Checking

| What they keep | Who | Here it would be | Today | |
|---|---|---|---|---|
| Whether spelling is checked: always, while typing, or never | Lucidchart (L 43) | | No spelling is checked | No, unless spelling is |
| | None of the three has a check of the diagram | Which of the checks a person never wants to be told of: the owner took `isolated` out altogether, and another person might want it back, or want another gone | All 21, and a finding dismissed is forgotten when the window closes | Likely |

### Not wanted here

- **Looking for a newer version over the network** (OmniGraffle): Diagrand
  starts no other program and calls nowhere. It would need the owner's
  decision, not a preference.
- **How a presentation behaves** (OmniGraffle): there is none.
- **What happens after a line is let go on nothing** (Lucidchart's picker,
  L 2; draw.io's "Copy on Connect", D 1.5): the owner turned down the
  arrows that make the next shape, and this is the same idea.
- **Plugins, and a file of settings that turns parts of the program on**
  (draw.io): a document is data and the program is the program.
- **A sketched, hand-drawn look for the whole editor** (draw.io).

### If only a few

The ones I would expect to be asked for first, having watched what the
owner minds: the switches of the View menu and the panels as they were
left; the style each tool draws in; the export sheet as it was left; which
stencils are open; and the documents open at the last quit.

## What should not go in

- **What belongs to a document stays in the document.** Snap to Grid, the
  grid's spacing, a canvas's units and scale, its guides, its background,
  the document's brand: each is saved with the canvas or the document, and
  OmniGraffle reads most of them. A preference may say what a *new* canvas
  begins with, and no more.
- **Nothing the `diagrand` command reads to decide what it does.** The
  command must do the same thing on every machine, for whoever runs it and
  for a script: its answer cannot depend on a file in somebody's home
  folder. It already takes its folders as flags (`--folder`). If the
  preferences ever name the stencils folder, the command may look there for
  the default, as it looks in the usual folder now, and nowhere else.
- **Nothing that changes what a document looks like when drawn.** Two people
  who open the same document see the same picture.

## To settle when it is built

1. **Remembered, or set in a window of its own?** Most of the first table
   wants only remembering: the program comes back as it was left. A few
   things (the guides' pull, the autosave's wait, the folders) have nowhere
   to be changed today and would want a Settings window, or a file to
   edit. Brands set the example of a file a person edits, with the program
   beside it.
2. **One file, in the program's own folder**, beside the stencils and the
   brands: `~/Library/Application Support/Diagrand` on a Mac, and on Linux
   wherever `XDG_CONFIG_HOME` says, a preference being a setting and not
   data. TOML, as a brand is.
3. **The program's, or each window's?** With several windows open and one
   file, the last change wins. Simplest: a switch changed in any window is
   written at once, and a new window reads the file.
4. **The window's place on the screen** is the hard one on Linux: under
   Wayland a program is not told where its window is and cannot say where
   it should go. Size can be kept; place perhaps only on a Mac.
5. **A file that cannot be read, or says something that makes no sense**,
   must never stop the program from starting: what cannot be read is
   passed over and said once, and each value is held to its limits as a
   property's is.
6. **No test reads a person's own preferences.** Only `main` gives the
   program the folder, as it does for stencils and for autosaved copies;
   every test runs with none.
7. **Written as a document is**: to a new file that then takes the old
   one's place, so that a crash while writing leaves the old one whole.
