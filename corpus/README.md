# The corpus

Test documents that belong to this repository.

| Directory | Contents |
|---|---|
| `features/` | Well-formed documents. `test.graffle` and `Concentric Circles.graffle` were drawn in OmniGraffle 7. `flow.graffle` is written by `make_fixtures.py`, and `flow2.graffle` is that document as OmniGraffle saved it after opening it. If `flow.graffle` changes, `flow2.graffle` must be made again by hand; a test says so. |
| `hostile/` | Documents a careful reader must cope with: text that would act on a terminal or pose as instructions, broken references, classes from the future. |
| `legacy/` | Documents in layouts diagrat does not read yet. |
| `probes/` | Documents written to be opened in OmniGraffle and saved under another name, so that what it changes answers a question. `defaults.graffle` states one candidate default per shape, and `defaults2.graffle` is the copy OmniGraffle saved: the values missing from it are OmniGraffle's defaults. A test holds the model to them. |

`make_fixtures.py` writes every document here that OmniGraffle did not. Change
the script, not its output, and run it again:

    python3 corpus/make_fixtures.py

The documents shipped inside OmniGraffle are also used by the tests, but they
are its publisher's and are never copied here. Tests read them in place where
the application is installed and skip where it is not. See
`Plan/16-testing-and-oracle.md` for what may be committed.
