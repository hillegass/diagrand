# The corpus

Test documents that belong to this repository.

| Directory | Contents |
|---|---|
| `features/` | Well-formed documents. `test.graffle` and `Concentric Circles.graffle` were drawn in OmniGraffle 7. `flow.graffle` is written by `make_fixtures.py`, and `flow2.graffle` is that document as OmniGraffle saved it after opening it. If `flow.graffle` changes, `flow2.graffle` must be made again by hand; a test says so. |
| `hostile/` | Documents a careful reader must cope with: text that would act on a terminal or pose as instructions, broken references, classes from the future. |
| `legacy/` | Documents in the layout of OmniGraffle 5 and earlier, which keeps one canvas in the root of the document. |
| `probes/` | Documents written to be opened in OmniGraffle and saved under another name, so that what it changes answers a question. `defaults.graffle` states one candidate default per shape, and `defaults2.graffle` is the copy OmniGraffle saved: the values missing from it are OmniGraffle's defaults. A test holds the model to them. `shapes.graffle`, `arrows.graffle` and `strokes.graffle` ask what things look like, and `shapes2`, `arrows2` and `strokes2` are OmniGraffle's copies: `arrows2` has the routes and label bounds that tests hold the router to, and `strokes2` a picture of its canvas that our own is scored against. The pictures that came with `shapes2` and `arrows2` show OmniGraffle's own shapes and arrowheads, so they have been taken out of the copies here; the copies with them are in `corpus/local/`, which git ignores, on the machine where they were made. `images.graffle` asks how an image that is tiled, or shown at a size of its own, is spelled and placed: it tries sixteen spellings, and `images2` is OmniGraffle's copy, with a picture that our drawing of all sixteen now matches. `image-offsets.graffle` asks what that left open, which way an offset moves such an image, and `image-offsets2` is the copy that answered it; `image-offsets3` is OmniGraffle's copy of that copy, which showed that it does not read back a manual size it wrote at scale one. `moved.graffle` is `features/flow.graffle` after four edits made with `diagrand move` and `resize`, as Diagrand wrote it on the day; `moved2.graffle` is OmniGraffle's copy, which kept every shape, line and straight-line label where Diagrand had put it, and a test holds Diagrand's edits to it. `moved-routed.graffle` asked about the one thing OmniGraffle did differently, the label of an orthogonal line, and `moved-routed2` answered: given the line's route, OmniGraffle leaves the label on the line. `arranged.graffle` is `features/flow.graffle` after the script beside it, `arranged.script.txt`, which makes a group, a copy, a text box and a free line and changes the order; `arranged2.graffle` is OmniGraffle's copy, which kept all of it, the text box at the size Diagrand measured included, and a test holds the pair. `scratch.graffle` is a document made from nothing by `diagrand new` and the script beside it, `scratch.script.txt`; `scratch2.graffle` is OmniGraffle's copy, which kept every graphic as it was made, and `scratch3.graffle` the same saved again with another choice in the save panel; a test holds all three. `Plan/research/reverse-oracle.md` says what the others showed. As with `flow.graffle`, changing how a probe is written means its copy must be made again by hand. |

`make_fixtures.py` writes every document here that OmniGraffle did not. Change
the script, not its output, and run it again:

    python3 corpus/make_fixtures.py

The documents shipped inside OmniGraffle are also used by the tests, but they
are its publisher's and are never copied here. Tests read them in place where
the application is installed and skip where it is not. See
`Plan/16-testing-and-oracle.md` for what may be committed.
