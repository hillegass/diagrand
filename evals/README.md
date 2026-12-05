# The evaluation tasks

Ten things for Claude to do with the `diagrand` command-line tool and nothing
else, and the means to say whether each was done. They exist to find out what
the tool is like to use for someone who cannot see: a task that fails is as
often the tool's fault as the model's, and is how the tool gets better.

**Nothing here runs Claude.** A run spends usage, so one is made when the
owner says, and not by CI. What CI does hold, with no model at all, is that
every task can be done (each has a solution, which nobody is shown) and that
none is done before it is begun (`crates/diagrand-evals/tests/tasks.rs`).

## The tasks

| Task | Kind | What it asks |
|---|---|---|
| `01-flow` | making | a flowchart of four steps with a branch and a loop back |
| `02-org-chart` | making | six boxes on three levels, the same size, each level in a row |
| `03-two-canvases` | making | a document of two canvases, each with its own small diagram |
| `04-notes-layer` | changing | a remark on a layer of its own, hidden, with nothing else disturbed |
| `05-insert-step` | changing | a step put between two others, like them and between them |
| `06-restyle` | changing | every shape of one kind restyled, and nothing else changed |
| `07-rename-reconnect` | changing | one step renamed and one line added |
| `08-move-group` | changing | a group moved as one thing, its lines still reaching it |
| `09-fix-mistakes` | mending | a diagram with overlaps to put right without changing what it says |
| `10-odd-one-out` | mending | two shapes styled slightly unlike the rest, to be found and matched |

Each is a folder in `tasks/`:

- `task.md` is what Claude is given, after `preamble.md`, which says what it has to work with and how it will be judged.
- `start.txt`, where there is one, is the commands that make the document the task begins from. No document is kept here: each is made when wanted, and is the same every time.
- `expect.txt` is what must be true afterwards, a thing to a line. Everything in it is asked of the tool itself (`check`, `graph`, `describe` with a selector, `diff`), so a task can ask only for what the tool can tell. `Task::score` in `crates/diagrand-evals/src/lib.rs` says what a line may be.
- `solution.txt` is commands that do the task. It is there to prove the task can be done and the expectations met, and is not shown to whoever attempts it. **The solutions are not in the repository** (since 5 December 2026, when it was made public; git passes them over, and they were taken out of its history): they are kept beside the tasks on the owner's machines. Without them `diagrand-evals solve` says so, and the tests skip what needs them.

## Making a run

For one task, by hand or by a script:

```
cargo build -p diagrand-cli -p diagrand-evals
target/debug/diagrand-evals prepare 05-insert-step /some/empty/folder
target/debug/diagrand-evals prompt 05-insert-step        # what to give Claude
#   ... Claude works in /some/empty/folder, with `diagrand` on its PATH and
#       the skill (skills/diagrand/SKILL.md), and nothing else ...
target/debug/diagrand-evals score 05-insert-step /some/empty/folder
```

`score` prints each expectation with `pass` or `FAIL`, and for a failure what
the tool said; it exits 0 if all hold and 1 if not.

What a fair run needs:

- **The folder holds nothing but the document.** Not a clone of this repository that has the solutions beside its tasks.
- **Claude has the tool and the skill, and no other way to read or write the document.** No pictures unless it renders them itself.
- **One attempt per task, from a fresh start**, with what Claude typed and what the tool answered kept, since the transcript of a failure is the useful part.

What to record of a run: the date, the model, the commit, how many of the ten
passed, and for each that did not, the expectation that failed and what in
the transcript led to it. `Plan/17-roadmap.md`, "Keeping score", is where the
number goes.

No script that drives Claude through all ten has been written yet. It is to
be written with the first run, so that it can be tried as it is written.

## Adding a task

Make a folder with the four files (three if it begins from nothing), then run
`cargo test -p diagrand-evals`. The tests hold that the solution scores full
marks, that the starting document does not, that the solution less its last
command does not either, and that every line of the expectations is one the
scorer can read. Sizes and places in a starting document and a solution are
given outright, so that they are the same on every machine whatever its
fonts.
