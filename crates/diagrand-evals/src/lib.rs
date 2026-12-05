//! Tasks for Claude to attempt with the command-line tool alone, and the
//! means to score what comes of each.
//!
//! A task is a folder under `evals/tasks/`:
//!
//! - `task.md`: the words Claude is given. The document it is to make or
//!   change is always `diagram.graffle`, in the folder it works in.
//! - `start.txt`, if the task begins from a document: the commands that
//!   make it, one to a line, each as it would be typed after `diagrand`,
//!   with `FILE` for the document.
//! - `expect.txt`: what must be true of the result, one thing to a line
//!   ([`Task::score`] says what a line may be).
//! - `solution.txt`: commands that do the task, in the form of
//!   `start.txt`. Nobody is shown it. A test holds that it scores full
//!   marks, and that the starting document does not, so that every task is
//!   known to be possible and every expectation to be worth something.
//!
//! Everything is asked of the tool itself: the scorer runs `check`,
//! `graph`, `describe` and `diff` and reads what they print. So a task
//! can ask only for what the tool can tell, which is the point: what
//! cannot be told cannot be done by Claude either.
//!
//! Nothing here runs Claude. `evals/README.md` says how a run is made.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The name of the document a task is done in.
pub const DOCUMENT: &str = "diagram.graffle";

/// One task.
#[derive(Debug, Clone)]
pub struct Task {
    /// The name of its folder.
    pub name: String,
    /// What Claude is told.
    pub prompt: String,
    start: Option<String>,
    expect: String,
    /// Commands that do the task, where they are at hand: the solutions
    /// are not in the repository, which is public (5 December 2026), so
    /// that nobody attempting a task has been shown one. They are kept
    /// beside the tasks on the owner's machines, in files git passes over.
    solution: Option<String>,
}

/// One thing that was to be true, and whether it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub passed: bool,
    /// The line of `expect.txt`.
    pub expected: String,
    /// What the tool said that settled it, in a few words.
    pub found: String,
}

/// What came of scoring a document against a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
}

impl Report {
    /// Whether everything that was to be true is.
    pub fn passed(&self) -> bool {
        self.findings.iter().all(|finding| finding.passed)
    }

    /// The report as a person reads it.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for finding in &self.findings {
            let mark = if finding.passed { "pass" } else { "FAIL" };
            let _ = writeln!(out, "{mark}  {}", finding.expected);
            if !finding.passed {
                let _ = writeln!(out, "      {}", finding.found);
            }
        }
        let passed = self.findings.iter().filter(|f| f.passed).count();
        let _ = writeln!(out, "{passed} of {} hold", self.findings.len());
        out
    }
}

/// Whether what depends on the machine's fonts is looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fonts {
    /// Yes: the document was made on this machine, as in a run.
    Here,
    /// No: the document must score the same on any machine, as the
    /// solutions must in the tests.
    Any,
}

/// Where the tasks are kept: `evals/tasks`, at the root of the repository.
pub fn tasks_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evals/tasks")
}

/// What Claude is told before any task: what it has to work with, and how
/// what it does will be judged. `evals/preamble.md`.
pub fn preamble() -> Result<String, String> {
    let file = tasks_folder().join("../preamble.md");
    std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))
}

/// Every task, by name.
pub fn tasks() -> Result<Vec<Task>, String> {
    let folder = tasks_folder();
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .map_err(|error| format!("{}: {error}", folder.display()))?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry
                .path()
                .join("task.md")
                .is_file()
                .then(|| entry.file_name().to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    names.iter().map(|name| Task::named(name)).collect()
}

/// Runs the tool, and returns its exit status, what it printed and what
/// it complained of.
fn tool(words: &[&str]) -> (u8, String, String) {
    let arguments = std::iter::once("diagrand")
        .chain(words.iter().copied())
        .map(OsString::from);
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    let status = diagrand_cli::run(arguments, &mut output, &mut errors);
    (
        status,
        String::from_utf8_lossy(&output).into_owned(),
        String::from_utf8_lossy(&errors).into_owned(),
    )
}

/// Splits a line into words as a shell would: at spaces, but not inside
/// double or single quotes; inside double quotes a backslash keeps the
/// next character, and `\n` is a new line.
fn words(line: &str) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut characters = line.chars();
    while let Some(c) = characters.next() {
        match c {
            '"' => {
                started = true;
                loop {
                    match characters.next() {
                        Some('"') => break,
                        Some('\\') => match characters.next() {
                            Some('n') => word.push('\n'),
                            Some(other) => word.push(other),
                            None => return Err("a \\ ends the line".into()),
                        },
                        Some(other) => word.push(other),
                        None => return Err("a \" is not closed".into()),
                    }
                }
            }
            '\'' => {
                started = true;
                loop {
                    match characters.next() {
                        Some('\'') => break,
                        Some(other) => word.push(other),
                        None => return Err("a ' is not closed".into()),
                    }
                }
            }
            c if c.is_whitespace() => {
                if started {
                    found.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            other => {
                started = true;
                word.push(other);
            }
        }
    }
    if started {
        found.push(word);
    }
    Ok(found)
}

/// The quoted pieces of a line the tool printed, in order, each as the
/// text it stands for.
fn quoted(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut characters = line.chars();
    while let Some(c) = characters.next() {
        if c != '"' {
            continue;
        }
        let mut text = String::new();
        loop {
            match characters.next() {
                None | Some('"') => break,
                Some('\\') => match characters.next() {
                    Some('n') => text.push('\n'),
                    Some('t') => text.push('\t'),
                    // An escape for a character by its number says only
                    // that something is there.
                    Some('u') => {
                        for skipped in characters.by_ref() {
                            if skipped == '}' {
                                break;
                            }
                        }
                        text.push('\u{fffd}');
                    }
                    Some(other) => text.push(other),
                    None => break,
                },
                Some(other) => text.push(other),
            }
        }
        found.push(text);
    }
    found
}

/// Text as it is compared: without regard to capitals or to how its
/// words are spaced and broken.
fn plain(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// One line the tool's `graph` gives of a line of the diagram: the texts
/// of what it runs from and to, and its label.
struct Edge {
    from: String,
    to: String,
    label: Option<String>,
}

fn edges(file: &str, canvas: &str) -> Result<Vec<Edge>, String> {
    let (status, out, err) = tool(&["graph", file, "--canvas", canvas]);
    if status != 0 {
        return Err(err.trim().to_owned());
    }
    Ok(out
        .lines()
        .filter_map(|line| {
            let (before, after) = line.split_once(" → ")?;
            let (after, label) = match after.split_once("  label ") {
                Some((after, label)) => (after, quoted(label).into_iter().next()),
                None => (after, None),
            };
            Some(Edge {
                from: plain(&quoted(before).into_iter().next().unwrap_or_default()),
                to: plain(&quoted(after).into_iter().next().unwrap_or_default()),
                label: label.map(|label| plain(&label)),
            })
        })
        .collect())
}

/// How many objects of a canvas a selector matches, and their IDs.
fn matched(file: &str, canvas: &str, selector: &str) -> Result<Vec<i64>, String> {
    let (status, out, err) = tool(&["describe", file, selector, "--canvas", canvas, "--all"]);
    if status != 0 {
        // Nothing of the kind, or nothing by that name yet: none match.
        let none = [
            "matches nothing",
            "there is no layer",
            "no object is named",
            "there is no object #",
        ];
        return if none.iter().any(|said| err.contains(said)) {
            Ok(Vec::new())
        } else {
            Err(err.lines().next().unwrap_or_default().to_owned())
        };
    }
    Ok(out
        .lines()
        .filter_map(|line| line.strip_prefix("  #"))
        .filter_map(|line| line.split_whitespace().next()?.parse().ok())
        .collect())
}

impl Task {
    /// The task in a folder of `evals/tasks`.
    pub fn named(name: &str) -> Result<Self, String> {
        let folder = tasks_folder().join(name);
        let read = |file: &str| {
            std::fs::read_to_string(folder.join(file))
                .map_err(|error| format!("{name}/{file}: {error}"))
        };
        Ok(Self {
            name: name.to_owned(),
            prompt: read("task.md")?,
            start: read("start.txt").ok(),
            expect: read("expect.txt")?,
            solution: read("solution.txt").ok(),
        })
    }

    /// Runs commands, each a line as it would be typed after `diagrand`,
    /// with `FILE` standing for the document.
    fn carry_out(&self, commands: &str, file: &Path) -> Result<(), String> {
        let path = file.to_string_lossy();
        for (number, line) in commands.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = || format!("{}, line {}", self.name, number + 1);
            let given = words(line).map_err(|why| format!("{}: {why}", at()))?;
            let given: Vec<&str> = given
                .iter()
                .map(|word| {
                    if word == "FILE" {
                        &*path
                    } else {
                        word.as_str()
                    }
                })
                .collect();
            let (status, _, err) = tool(&given);
            if status != 0 {
                return Err(format!("{}: {line}\n{}", at(), err.trim()));
            }
        }
        Ok(())
    }

    /// Runs commands of the same form on a document, for a test that
    /// wants to do part of a task.
    #[doc(hidden)]
    pub fn carry_out_for_test(&self, commands: &str, file: &Path) -> Result<(), String> {
        self.carry_out(commands, file)
    }

    /// Makes the folder a task is done in: empty, but for the document the
    /// task starts from if it starts from one. Returns where the document
    /// is, or is to be.
    pub fn prepare(&self, folder: &Path) -> Result<PathBuf, String> {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        let file = folder.join(DOCUMENT);
        let _ = std::fs::remove_file(&file);
        if let Some(start) = &self.start {
            self.carry_out(start, &file)?;
        }
        Ok(file)
    }

    /// Does the task as `solution.txt` does it, to the document in a
    /// folder that [`Task::prepare`] made.
    pub fn solve(&self, file: &Path) -> Result<(), String> {
        match &self.solution {
            Some(solution) => self.carry_out(solution, file),
            None => Err(format!(
                "{} has no solution here: the solutions are not kept in the repository",
                self.name
            )),
        }
    }

    /// Whether its solution is at hand.
    pub fn has_solution(&self) -> bool {
        self.solution.is_some()
    }

    /// Says of each line of `expect.txt` whether it holds of a document.
    ///
    /// A line is one of:
    ///
    /// - `canvases N`: the document has so many canvases.
    /// - `canvas WHICH`: the lines after it are about this canvas, by its
    ///   place or its title. The first, until one is named.
    /// - `check`: `diagrand check` finds no warnings in the document.
    /// - `edge "A" -> "B"`, with `label "L"` after it if the line is to
    ///   have that label: a line runs from the shape whose text is A to
    ///   the one whose text is B. `no edge "A" -> "B"`: none does.
    /// - `edges N`: so many lines join shapes.
    /// - `count SELECTOR N`: the selector matches so many objects.
    /// - `layer "NAME"`, with any of `hidden`, `visible`, `locked`,
    ///   `unlocked`, `active` after it: there is such a layer, so.
    /// - `untouched SELECTOR`: the objects the selector matches in the
    ///   starting document are still there and nothing about them that
    ///   `diff` has a name for has changed.
    ///
    /// Texts are compared without regard to capitals or line breaks.
    pub fn score(&self, file: &Path, fonts: Fonts) -> Report {
        let mut findings = Vec::new();
        let path = file.to_string_lossy().into_owned();
        if !file.is_file() {
            return Report {
                findings: vec![Finding {
                    passed: false,
                    expected: format!("there is a {DOCUMENT}"),
                    found: "there is none".into(),
                }],
            };
        }
        // The document the task began from, made again, to compare with,
        // in a folder of its own each time: two scorings of one task at
        // once, as two tests make, once wrote over each other's, and a
        // failure that came of that hid a task that could not tell whether
        // it was done.
        static SCORINGS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let scratch = std::env::temp_dir().join(format!(
            "diagrand-evals-start-{}-{}-{}",
            self.name,
            std::process::id(),
            SCORINGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let began = self
            .start
            .as_ref()
            .and_then(|_| self.prepare(&scratch).ok())
            .map(|file| file.to_string_lossy().into_owned());

        let mut canvas = "1".to_owned();
        for line in self.expect.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let said = match words(line) {
                Ok(said) => said,
                Err(why) => {
                    findings.push(Finding {
                        passed: false,
                        expected: line.to_owned(),
                        found: format!("the line cannot be read: {why}"),
                    });
                    continue;
                }
            };
            let said: Vec<&str> = said.iter().map(String::as_str).collect();
            if let ["canvas", which] = said[..] {
                canvas = which.to_owned();
                continue;
            }
            let (passed, found) = match self.holds(&said, &path, &canvas, began.as_deref(), fonts) {
                Ok(found) => (true, found),
                Err(found) => (false, found),
            };
            findings.push(Finding {
                passed,
                expected: line.to_owned(),
                found,
            });
        }
        let _ = std::fs::remove_dir_all(&scratch);
        Report { findings }
    }

    /// Whether one line holds: what was found either way.
    fn holds(
        &self,
        said: &[&str],
        file: &str,
        canvas: &str,
        began: Option<&str>,
        fonts: Fonts,
    ) -> Result<String, String> {
        let number = |text: &str| {
            text.parse::<usize>()
                .map_err(|_| format!("{text:?} is not a number"))
        };
        match said {
            ["canvases", wanted] => {
                let (_, out, err) = tool(&["info", file]);
                let found = out
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("canvases"))
                    .and_then(|rest| rest.trim().parse::<usize>().ok())
                    .ok_or(err)?;
                if found == number(wanted)? {
                    Ok(format!("{found} canvases"))
                } else {
                    Err(format!("the document has {found}"))
                }
            }
            ["check"] => {
                let mut asked = vec!["check", file];
                if fonts == Fonts::Any {
                    asked.extend(["--disable", "text-overflow", "--disable", "font-missing"]);
                }
                let (_, out, err) = tool(&asked);
                if out.lines().any(|line| line.starts_with("0 warnings")) {
                    Ok("no warnings".into())
                } else {
                    let warnings: Vec<&str> = out
                        .lines()
                        .filter(|line| line.trim_start().starts_with("warning "))
                        .map(str::trim)
                        .collect();
                    Err(format!("check says: {}{}", warnings.join("; "), err.trim()))
                }
            }
            ["edges", wanted] => {
                let found = edges(file, canvas)?.len();
                if found == number(wanted)? {
                    Ok(format!("{found} lines join shapes"))
                } else {
                    Err(format!("{found} lines join shapes"))
                }
            }
            ["edge", from, "->", to, rest @ ..] | ["no", "edge", from, "->", to, rest @ ..] => {
                let label = match rest {
                    [] => None,
                    ["label", label] => Some(plain(label)),
                    _ => return Err("after the two shapes comes nothing, or label \"…\"".into()),
                };
                let wanted = said[0] == "edge";
                let there = edges(file, canvas)?.iter().any(|edge| {
                    edge.from == plain(from)
                        && edge.to == plain(to)
                        && (label.is_none() || edge.label == label)
                });
                match (wanted, there) {
                    (true, true) => Ok("there is such a line".into()),
                    (false, false) => Ok("there is no such line".into()),
                    (true, false) => Err("there is no such line".into()),
                    (false, true) => Err("there is such a line".into()),
                }
            }
            ["count", selector, wanted] => {
                let found = matched(file, canvas, selector)?.len();
                if found == number(wanted)? {
                    Ok(format!("{found} match"))
                } else {
                    Err(format!("{found} match"))
                }
            }
            ["layer", name, wanted @ ..] => {
                let (_, out, err) = tool(&["describe", file, "--canvas", canvas]);
                let line = out
                    .lines()
                    .filter(|line| line.trim_start().starts_with("layer "))
                    .find(|line| {
                        quoted(line).first().map(|found| plain(found)) == Some(plain(name))
                    })
                    .ok_or_else(|| format!("there is no such layer{}", err.trim()))?;
                let states: Vec<&str> = line.split(['·', ' ']).map(str::trim).collect();
                match wanted.iter().find(|state| !states.contains(state)) {
                    None => Ok("there is, and so".into()),
                    Some(state) => Err(format!("it is not {state}")),
                }
            }
            ["untouched", selector] => {
                let began = began.ok_or("the task has no starting document to compare with")?;
                let ids = matched(began, canvas, selector)?;
                if ids.is_empty() {
                    return Err("the selector matches nothing in the starting document".into());
                }
                let (status, out, err) = tool(&["diff", began, file, "--all"]);
                if status != 0 {
                    return Err(err.trim().to_owned());
                }
                // Lines of the canvas in question that say one of these
                // objects changed or went.
                let mut here = canvas == "1";
                let mut touched = Vec::new();
                for line in out.lines() {
                    if let Some(rest) = line.strip_prefix("canvas ") {
                        let place = rest.split_whitespace().next().unwrap_or_default();
                        let title = quoted(rest).into_iter().next().unwrap_or_default();
                        here = place == canvas || title == canvas;
                        continue;
                    }
                    let Some(rest) = line
                        .strip_prefix("  ~ #")
                        .or_else(|| line.strip_prefix("  - #"))
                    else {
                        continue;
                    };
                    let id = rest
                        .split(|c: char| !c.is_ascii_digit())
                        .next()
                        .and_then(|digits| digits.parse::<i64>().ok());
                    if here && id.is_some_and(|id| ids.contains(&id)) {
                        touched.push(line.trim().to_owned());
                    }
                }
                if touched.is_empty() {
                    Ok(format!("{} objects are as they were", ids.len()))
                } else {
                    Err(touched.join("; "))
                }
            }
            _ => Err("this is not something that can be asked: see Task::score".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_split_as_a_shell_splits_them() {
        assert_eq!(
            words("edge \"Start here\" -> 'Valid?' label \"a \\\"b\\\"\"").unwrap(),
            ["edge", "Start here", "->", "Valid?", "label", "a \"b\""]
        );
        assert_eq!(
            words("count 'shape[text=\"Save it\"]' 2").unwrap(),
            ["count", "shape[text=\"Save it\"]", "2"]
        );
        assert_eq!(words("add FILE shape --text \"\"").unwrap().len(), 5);
        assert!(words("edge \"open").is_err());
    }

    #[test]
    fn what_the_tool_quotes_is_read_back() {
        assert_eq!(
            quoted("  #7  #2 \"Valid?\" → #4 \"Show \\\"it\\\"\\nnow\"  label \"no\""),
            ["Valid?", "Show \"it\"\nnow", "no"]
        );
        assert_eq!(plain("Save\n  the Record"), "save the record");
        assert_eq!(quoted("a \"b\\u{1b}c\"")[0], "b\u{fffd}c");
    }
}
