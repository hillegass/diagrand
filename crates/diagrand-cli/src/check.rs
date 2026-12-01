//! `check`: what a person would see as mistakes, found without looking.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_engine::check::{CHECKS, Finding, Severity, check};
use diagrand_model::Canvas;
use diagrand_text::layout::Fonts;

use crate::describe::reference;
use crate::text::{DEFAULT_TEXT_LIMIT, count, is_plain, quote, quote_limited};
use crate::{Failure, canvas_heading, choose_canvas, display_name, open_document};

/// A word as a shell would need it written: in single quotes if it has
/// anything in it that a shell would act on.
fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ',' | '/' | '=' | '@' | ':')
        });
    if plain {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// The names of the checks, for an error that must list them.
fn names() -> String {
    CHECKS
        .iter()
        .map(|check| check.name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Lists the checks: what each is called and what it finds.
pub(crate) fn list(out: &mut String) -> Result<(), Failure> {
    writeln!(out, "checks ({} in all)", CHECKS.len())?;
    let widest = CHECKS
        .iter()
        .map(|check| check.name.len())
        .max()
        .unwrap_or(0);
    for check in CHECKS {
        let severity = match check.severity {
            Severity::Warning => "warning",
            Severity::Note => "note   ",
        };
        writeln!(out, "  {severity}  {:widest$}  {}", check.name, check.about)?;
    }
    writeln!(
        out,
        "text is measured with the fonts of this machine, so {} can differ from one machine to \
         the next",
        CHECKS
            .iter()
            .filter(|check| check.needs_fonts)
            .map(|check| check.name)
            .collect::<Vec<_>>()
            .join(" and ")
    )?;
    writeln!(out, "switch one off with --disable NAME")?;
    Ok(())
}

/// Writes one finding: what it is and what it is about, what is wrong, and
/// the command that would put it right if there is one.
fn write_finding(
    file: &Path,
    index: usize,
    canvas: &Canvas,
    finding: &Finding,
    out: &mut String,
) -> Result<(), Failure> {
    let severity = match finding.severity {
        Severity::Warning => "warning",
        Severity::Note => "note",
    };
    // Each graphic as a listing names it, so that the next command can be
    // written from this line.
    let about: Vec<String> = finding
        .graphics
        .iter()
        .map(|id| canvas.find(*id).map_or_else(|| format!("#{id}"), reference))
        .collect();
    writeln!(out, "  {severity} {}  {}", finding.check, about.join(", "))?;
    match &finding.subject {
        Some(subject) => writeln!(
            out,
            "      {}: {}",
            quote_limited(subject, DEFAULT_TEXT_LIMIT).0,
            finding.message
        )?,
        None => writeln!(out, "      {}", finding.message)?,
    }
    // A fix is given only if it can be printed as it must be typed.
    if let Some(fix) = &finding.fix
        && let Some((verb, rest)) = fix.split_first()
        && fix.iter().all(|word| is_plain(word))
        && is_plain(&file.to_string_lossy())
    {
        let mut words = vec![
            "diagrand".to_owned(),
            verb.clone(),
            shell_word(&file.to_string_lossy()),
        ];
        words.extend(rest.iter().map(|word| shell_word(word)));
        if index > 0 {
            words.push("--canvas".to_owned());
            words.push((index + 1).to_string());
        }
        writeln!(out, "      fix: {}", words.join(" "))?;
    }
    Ok(())
}

/// Writes the findings for one canvas. Returns how many warnings and notes
/// there were.
fn canvas_findings(
    file: &Path,
    index: usize,
    canvas: &Canvas,
    fonts: Option<&mut Fonts>,
    disabled: &[String],
    out: &mut String,
) -> Result<(usize, usize), Failure> {
    let findings: Vec<Finding> = check(canvas, fonts)
        .into_iter()
        .filter(|finding| !disabled.iter().any(|name| name == finding.check))
        .collect();
    writeln!(out, "{}", canvas_heading(index, canvas))?;
    if findings.is_empty() {
        writeln!(out, "  nothing found")?;
    }
    let (mut warnings, mut notes) = (0, 0);
    for finding in &findings {
        match finding.severity {
            Severity::Warning => warnings += 1,
            Severity::Note => notes += 1,
        }
        write_finding(file, index, canvas, finding, out)?;
    }
    Ok((warnings, notes))
}

/// The most new findings an edit's report shows in full.
const NEWS: usize = 6;

/// Says what an edit did to what `check` finds on its canvas: each finding
/// that was not there before, and how many that were are gone. Says nothing
/// if neither. `file` is where the edited document is, for the fixes.
///
/// Two checks are left out. Which fonts the machine has is not something an
/// edit changes. And a shape with no lines is what every shape is when it
/// has just been added, on the way to being joined: said after each step,
/// it would be noise. `check` itself still says both.
pub(crate) fn report_change(
    file: &Path,
    index: usize,
    before: &Canvas,
    after: &Canvas,
    out: &mut String,
) -> Result<(), Failure> {
    let mut fonts = Fonts::system();
    let mut findings = |canvas: &Canvas| -> Vec<Finding> {
        check(canvas, Some(&mut fonts))
            .into_iter()
            .filter(|finding| !matches!(finding.check, "font-missing" | "isolated"))
            .filter(|finding| !finding.graphics.is_empty())
            .collect()
    };
    let (was, is) = (findings(before), findings(after));
    // A finding is the same one if it is the same check about the same
    // graphics, whatever the numbers in its message have become.
    // Nor does it matter which of two graphics is named first: that
    // follows the order they are painted in, which an edit may change.
    let about = |finding: &Finding| {
        let mut graphics = finding.graphics.clone();
        graphics.sort_unstable();
        graphics
    };
    let same = |a: &Finding, b: &Finding| a.check == b.check && about(a) == about(b);
    let new: Vec<&Finding> = is
        .iter()
        .filter(|finding| !was.iter().any(|old| same(old, finding)))
        .collect();
    let gone = was
        .iter()
        .filter(|old| !is.iter().any(|finding| same(old, finding)))
        .count();
    if new.is_empty() && gone == 0 {
        return Ok(());
    }
    let of = |severity: Severity| {
        new.iter()
            .filter(|finding| finding.severity == severity)
            .count()
    };
    let mut parts = Vec::new();
    let (warnings, notes) = (of(Severity::Warning), of(Severity::Note));
    if warnings > 0 {
        parts.push(count(warnings, "new warning", "new warnings"));
    }
    if notes > 0 {
        parts.push(count(notes, "new note", "new notes"));
    }
    if gone > 0 {
        parts.push(format!("{gone} gone"));
    }
    writeln!(out, "check: {}", parts.join(", "))?;
    for finding in new.iter().take(NEWS) {
        write_finding(file, index, after, finding, out)?;
    }
    if new.len() > NEWS {
        writeln!(
            out,
            "  and {} more: diagrand check {}",
            new.len() - NEWS,
            shell_word(&file.to_string_lossy())
        )?;
    }
    Ok(())
}

/// `check`: every canvas, or one. Sets `failed` when `strict` is asked for
/// and there is a warning.
pub(crate) fn run(
    file: &Path,
    canvas: Option<&str>,
    disabled: &[String],
    strict: bool,
    failed: &mut bool,
    out: &mut String,
) -> Result<(), Failure> {
    for name in disabled {
        if !CHECKS.iter().any(|check| check.name == name) {
            return Err(
                Failure::new(format!("there is no check called {}", quote(name)))
                    .hint(format!("the checks are: {}", names())),
            );
        }
    }
    let (_, loaded) = open_document(file)?;
    let document = &loaded.document;
    let chosen = match canvas {
        Some(choice) => Some(choose_canvas(document, Some(choice))?),
        None => None,
    };
    writeln!(
        out,
        "{} — checked for what would look like a mistake",
        display_name(file)
    )?;
    // Fonts are found only if some check that is wanted needs them.
    let mut fonts = CHECKS
        .iter()
        .any(|check| check.needs_fonts && !disabled.iter().any(|name| name == check.name))
        .then(Fonts::system);
    let (mut warnings, mut notes) = (0, 0);
    for (index, canvas) in document.canvases.iter().enumerate() {
        if chosen.is_some_and(|chosen| chosen != index) {
            continue;
        }
        let (more_warnings, more_notes) =
            canvas_findings(file, index, canvas, fonts.as_mut(), disabled, out)?;
        warnings += more_warnings;
        notes += more_notes;
    }
    writeln!(
        out,
        "{}, {}",
        count(warnings, "warning", "warnings"),
        count(notes, "note", "notes")
    )?;
    if warnings + notes > 0 {
        writeln!(out, "diagrand check --list says what each check looks for")?;
    }
    *failed = strict && warnings > 0;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::shell_word;

    #[test]
    fn words_are_quoted_only_when_a_shell_would_act_on_them() {
        assert_eq!(shell_word("x=40"), "x=40");
        assert_eq!(shell_word("#3"), "'#3'");
        assert_eq!(shell_word("name=two words"), "'name=two words'");
        assert_eq!(shell_word("it's"), "'it'\\''s'");
        assert_eq!(shell_word(""), "''");
        assert_eq!(shell_word("/tmp/flow.graffle"), "/tmp/flow.graffle");
        assert_eq!(shell_word("$(rm -rf)"), "'$(rm -rf)'");
    }
}
