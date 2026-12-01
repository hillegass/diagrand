//! Commands that change a document: `move`, `resize` and `set`.
//!
//! Each one opens the document, works out which objects are meant, applies
//! commands to a session, says exactly what changed, and writes the
//! document back: in place unless `-o` names another file, and not at all
//! with `--dry-run`. Nothing is written if nothing changed or anything
//! failed.

use std::fmt::Write as _;
use std::path::Path;

use diagrat_engine::properties;
use diagrat_engine::save::file_for;
use diagrat_engine::session::{ChangeReport, Command, Session};
use diagrat_format::graffle::{Container, GraffleFile, write_graffle_file};
use diagrat_model::{Canvas, Graphic, Rect, Vec2};

use crate::describe::reference;
use crate::text::{count, handle, number, quote_limited};
use crate::{Failure, canvas_heading, choose_canvas, display_name, open_document};

/// What every editing command is told: which document and canvas, and
/// where the result goes.
pub(crate) struct Target<'a> {
    pub file: &'a Path,
    pub canvas: Option<&'a str>,
    pub output: Option<&'a Path>,
    pub dry_run: bool,
}

/// A document open for editing.
struct Edit<'a> {
    target: &'a Target<'a>,
    original: GraffleFile,
    session: Session,
    /// The canvas being edited, counting from 0.
    canvas: usize,
    report: ChangeReport,
}

impl<'a> Edit<'a> {
    fn open(target: &'a Target<'a>) -> Result<Self, Failure> {
        let (original, loaded) = open_document(target.file)?;
        let canvas = choose_canvas(&loaded.document, target.canvas)?;
        Ok(Self {
            target,
            original,
            session: Session::new(loaded.document),
            canvas,
            report: ChangeReport::default(),
        })
    }

    fn canvas(&self) -> &Canvas {
        &self.session.document().canvases[self.canvas]
    }

    fn apply(&mut self, command: &Command) -> Result<(), Failure> {
        let report = self
            .session
            .apply(command)
            .map_err(|error| Failure::new(error.to_string()).hint(advice(&error)))?;
        self.report.changes.extend(report.changes);
        Ok(())
    }

    /// Says what changed and writes the document, unless there is nothing
    /// to write or the command asked for a dry run.
    fn finish(self, summary: &str, out: &mut String) -> Result<(), Failure> {
        let canvas = self.canvas();
        writeln!(
            out,
            "{} — {}",
            display_name(self.target.file),
            canvas_heading(self.canvas, canvas)
        )?;
        if self.report.changes.is_empty() {
            writeln!(out, "nothing to change; nothing written")?;
            return Ok(());
        }
        let followed = |property: &str| {
            self.report
                .changes
                .iter()
                .filter(|change| change.property == property)
                .count()
        };
        write!(out, "{summary}")?;
        let (lines, labels) = (followed("route"), followed("label"));
        if lines + labels > 0 {
            let mut parts = Vec::new();
            if lines > 0 {
                parts.push(count(lines, "line", "lines"));
            }
            if labels > 0 {
                parts.push(count(labels, "label", "labels"));
            }
            write!(out, "; {} followed", parts.join(" and "))?;
        }
        writeln!(out)?;
        for change in &self.report.changes {
            let name = change
                .graphic
                .and_then(|id| canvas.find(id))
                .map_or_else(|| "the canvas".to_owned(), reference);
            let what = match change.property {
                "route" => "line now runs",
                "label" => "label at",
                other => other,
            };
            // What a property holds may be text from the document, or text
            // just given: either way it is shown as data, in quotes.
            let is_text = properties::find(change.property).is_some_and(|property| {
                matches!(
                    property.kind,
                    properties::Kind::Text | properties::Kind::ShapeName
                )
            });
            let show = |value: Option<&str>| match value {
                None => "nothing".to_owned(),
                Some(value) if is_text => quote_limited(value, crate::text::DEFAULT_TEXT_LIMIT).0,
                Some(value) => value.to_owned(),
            };
            let before = show(change.before.as_deref());
            let after = show(change.after.as_deref());
            if change.property == "route" {
                writeln!(out, "  ~ {name}  {what} {after}  (was {before})")?;
            } else {
                writeln!(out, "  ~ {name}  {what} {before} → {after}")?;
            }
        }

        if self.target.dry_run {
            writeln!(out, "dry run: nothing written")?;
            return Ok(());
        }
        let mut file = file_for(&self.original, self.session.document());
        let to = self.target.output.unwrap_or(self.target.file);
        let mut note = String::new();
        if file.form.container == Container::Package {
            if self.target.output.is_none() {
                return Err(Failure::new(format!(
                    "{} is a package, and diagrat cannot write packages yet",
                    self.target.file.display()
                ))
                .hint("write a zipped copy instead with -o NAME.graffle, or see the effect with --dry-run"));
            }
            file.form.container = Container::Zip;
            note.push_str(", as a zipped document");
        }
        write_graffle_file(&file, to)
            .map_err(|error| Failure::new(format!("cannot write {}: {error}", to.display())))?;
        match self.target.output {
            Some(_) => writeln!(
                out,
                "wrote {}{note}; {} is unchanged",
                display_name(to),
                display_name(self.target.file)
            )?,
            None => writeln!(out, "wrote {}{note}", display_name(to))?,
        }
        Ok(())
    }
}

/// What to do about a command the engine refused.
fn advice(error: &diagrat_engine::session::CommandError) -> String {
    use diagrat_engine::session::CommandError as E;
    match error {
        E::NoSuchCanvas { .. } => "diagrat info FILE lists the canvases".into(),
        E::NoSuchGraphic { .. } => "diagrat describe FILE lists the objects with their #IDs".into(),
        E::Locked { layer: true, .. } => {
            "objects on a locked layer cannot be changed; choose objects on another layer".into()
        }
        E::Locked { .. } => "a locked object cannot be changed; leave it out".into(),
        E::IsLabel { line, .. } => {
            format!("move line #{line}, or the shapes it joins, and the label follows")
        }
        E::NotSizable { .. } => {
            "a line runs between its ends; move or resize the shapes it joins".into()
        }
        E::UnknownKind { .. } => "leave it out; diagrat keeps it as it is".into(),
        E::DoesNotApply { property, .. } => {
            format!("diagrat properties {property} says what it applies to")
        }
        E::NoSuchProperty { near, .. } => {
            let shown: Vec<&str> = near.iter().take(12).copied().collect();
            let more = near.len().saturating_sub(shown.len());
            let tail = if more > 0 {
                format!(" and {more} more; diagrat properties lists them all")
            } else {
                String::new()
            };
            format!("did you mean one of: {}{tail}", shown.join(", "))
        }
        E::BadValue(_) => "give plain numbers, in points".into(),
    }
}

/// Finds the objects named on a command line. Each argument is `#ID` or
/// `@name`, or several of those separated by commas. Returns their IDs in
/// the order given, each once.
pub(crate) fn resolve(canvas: &Canvas, objects: &[String]) -> Result<Vec<i64>, Failure> {
    let mut named: Vec<(&Graphic, &str)> = Vec::new();
    let mut all: Vec<&Graphic> = Vec::new();
    canvas.walk(|graphic, _| {
        all.push(graphic);
        if let Some(name) = graphic.name.as_deref() {
            named.push((graphic, name));
        }
    });
    let how = "name objects as #ID or @name, such as '#3' or @start; several can be joined \
               with commas ('#3,#4'). In a shell, quote # so that it is not read as a comment";
    let by_name = |name: &str| -> Result<i64, Failure> {
        let matches: Vec<&Graphic> = named
            .iter()
            .filter(|(_, candidate)| *candidate == name)
            .map(|(graphic, _)| *graphic)
            .collect();
        match matches.as_slice() {
            [one] => Ok(one.id),
            [] => {
                let mut names: Vec<String> = named.iter().map(|(_, name)| handle(name)).collect();
                names.sort();
                names.dedup();
                let known = if names.is_empty() {
                    "no object on this canvas has a name; use #IDs".to_owned()
                } else {
                    let shown: Vec<&str> = names.iter().take(12).map(String::as_str).collect();
                    let more = names.len().saturating_sub(shown.len());
                    let tail = if more > 0 {
                        format!(" and {more} more")
                    } else {
                        String::new()
                    };
                    format!("the names on this canvas are: {}{tail}", shown.join(" "))
                };
                Err(Failure::new(format!("no object is named {}", handle(name))).hint(known))
            }
            several => {
                let ids: Vec<String> = several.iter().map(|g| format!("#{}", g.id)).collect();
                Err(Failure::new(format!(
                    "{} objects are named {}",
                    several.len(),
                    handle(name)
                ))
                .hint(format!("choose by ID instead: {}", ids.join(" "))))
            }
        }
    };

    let mut ids = Vec::new();
    let mut add = |id: i64| {
        if !ids.contains(&id) {
            ids.push(id);
        }
    };
    for argument in objects {
        let argument = argument.trim();
        // A name may itself hold commas or spaces: try the whole argument
        // as one name first.
        if let Some(name) = argument.strip_prefix('@')
            && named.iter().any(|(_, candidate)| *candidate == name)
        {
            add(by_name(name)?);
            continue;
        }
        for token in argument.split(',').map(str::trim) {
            if let Some(digits) = token.strip_prefix('#') {
                let id: i64 = digits.parse().map_err(|_| {
                    Failure::new(format!(
                        "{} is not an object's ID",
                        crate::text::quote(token)
                    ))
                    .hint(how)
                })?;
                if !all.iter().any(|graphic| graphic.id == id) {
                    return Err(
                        Failure::new(format!("there is no object #{id} on this canvas"))
                            .hint("diagrat describe FILE lists the objects with their #IDs"),
                    );
                }
                add(id);
            } else if let Some(name) = token.strip_prefix('@') {
                add(by_name(name)?);
            } else {
                return Err(Failure::new(format!(
                    "{} does not name an object",
                    crate::text::quote(token)
                ))
                .hint(how));
            }
        }
    }
    Ok(ids)
}

/// Reads two numbers written `X,Y`.
fn pair(text: &str, what: &str) -> Result<(f64, f64), Failure> {
    let wrong = || {
        Failure::new(format!("{} is not {what}", crate::text::quote(text)))
            .hint("write two numbers with a comma between, such as 40,0 or -12.5,30")
    };
    let (x, y) = text.split_once(',').ok_or_else(wrong)?;
    let x: f64 = x.trim().parse().map_err(|_| wrong())?;
    let y: f64 = y.trim().parse().map_err(|_| wrong())?;
    if x.is_finite() && y.is_finite() {
        Ok((x, y))
    } else {
        Err(wrong())
    }
}

/// The box around some graphics.
fn extent(canvas: &Canvas, ids: &[i64]) -> Option<Rect> {
    ids.iter()
        .filter_map(|&id| canvas.find(id).and_then(Graphic::bounds))
        .reduce(|all, bounds| all.union(&bounds))
}

/// `move`: by a distance, or so that the corner of the box around the
/// objects comes to a place.
pub(crate) fn run_move(
    target: &Target<'_>,
    objects: &[String],
    by: Option<&str>,
    to: Option<&str>,
    out: &mut String,
) -> Result<(), Failure> {
    let mut edit = Edit::open(target)?;
    let ids = resolve(edit.canvas(), objects)?;
    let by = match (by, to) {
        (Some(by), None) => {
            let (x, y) = pair(by, "a distance")?;
            Vec2::new(x, y)
        }
        (None, Some(to)) => {
            let (x, y) = pair(to, "a place")?;
            let from = extent(edit.canvas(), &ids)
                .ok_or_else(|| Failure::new("those objects have no place to move from"))?;
            Vec2::new(x - from.x, y - from.y)
        }
        _ => {
            return Err(Failure::new("give either --by or --to").hint(
                "--by 40,0 moves 40 points right; --to 100,200 puts the top left corner there",
            ));
        }
    };
    edit.apply(&Command::Move {
        canvas: edit.canvas,
        graphics: ids.clone(),
        by,
    })?;
    let summary = format!(
        "moved {} by ({},{})",
        count(ids.len(), "object", "objects"),
        number(by.x),
        number(by.y)
    );
    edit.finish(&summary, out)
}

/// `resize`: to a width, a height or both, keeping the top left corner
/// where it is, or the middle.
pub(crate) fn run_resize(
    target: &Target<'_>,
    objects: &[String],
    width: Option<f64>,
    height: Option<f64>,
    centered: bool,
    out: &mut String,
) -> Result<(), Failure> {
    if width.is_none() && height.is_none() {
        return Err(Failure::new("give --width, --height or both")
            .hint("diagrat resize FILE '#3' --width 200 --height 80"));
    }
    let mut edit = Edit::open(target)?;
    let ids = resolve(edit.canvas(), objects)?;
    for &id in &ids {
        let Some(old) = edit.canvas().find(id).and_then(Graphic::bounds) else {
            return Err(Failure::new(format!("object #{id} has no size to change")));
        };
        let (new_width, new_height) = (width.unwrap_or(old.width), height.unwrap_or(old.height));
        let bounds = if centered {
            let center = old.center();
            Rect::new(
                center.x - new_width / 2.0,
                center.y - new_height / 2.0,
                new_width,
                new_height,
            )
        } else {
            Rect::new(old.x, old.y, new_width, new_height)
        };
        edit.apply(&Command::SetBounds {
            canvas: edit.canvas,
            graphic: id,
            bounds,
        })?;
    }
    let size = match (width, height) {
        (Some(width), Some(height)) => format!("{}×{}", number(width), number(height)),
        (Some(width), None) => format!("{} wide", number(width)),
        (None, Some(height)) => format!("{} high", number(height)),
        (None, None) => String::new(),
    };
    let summary = format!(
        "resized {} to {size}{}",
        count(ids.len(), "object", "objects"),
        if centered { ", about the middle" } else { "" }
    );
    edit.finish(&summary, out)
}

/// `set`: one or more properties, each as `name=value`, on some objects.
/// The arguments are taken apart here: one that reads `name=value` and does
/// not begin with `#` or `@` is a property, and the rest name objects.
pub(crate) fn run_set(
    target: &Target<'_>,
    arguments: &[String],
    out: &mut String,
) -> Result<(), Failure> {
    let example = "diagrat set FILE '#3' fill.color=#DAE8FC stroke.width=2";
    let mut objects = Vec::new();
    let mut assignments = Vec::new();
    for argument in arguments {
        let names_object = argument.starts_with('#') || argument.starts_with('@');
        match argument.split_once('=') {
            Some((name, value)) if !names_object => assignments.push((name.trim(), value)),
            _ => objects.push(argument.clone()),
        }
    }
    if objects.is_empty() {
        return Err(Failure::new("no objects were named").hint(example));
    }
    if assignments.is_empty() {
        return Err(Failure::new("nothing was given to set")
            .hint(format!("give properties as name=value: {example}")));
    }

    let mut edit = Edit::open(target)?;
    let ids = resolve(edit.canvas(), &objects)?;
    let mut names = Vec::new();
    for (name, text) in assignments {
        let Some(property) = properties::find(name) else {
            let error = diagrat_engine::session::CommandError::NoSuchProperty {
                property: name.to_owned(),
                near: properties::suggestions(name),
            };
            return Err(Failure::new(format!(
                "there is no property called {}",
                crate::text::quote(name)
            ))
            .hint(advice(&error)));
        };
        let value = property.parse(text).map_err(|why| {
            Failure::new(why).hint(format!("diagrat properties {name} says more"))
        })?;
        edit.apply(&Command::Set {
            canvas: edit.canvas,
            graphics: ids.clone(),
            property: property.name.to_owned(),
            value,
        })
        .map_err(|failure| {
            // What is wrong with a value is for the property to say.
            if failure.hint.as_deref() == Some("give plain numbers, in points") {
                failure.hint(format!("diagrat properties {name} says more"))
            } else {
                failure
            }
        })?;
        if !names.contains(&property.name) {
            names.push(property.name);
        }
    }
    let summary = format!(
        "set {} on {}",
        names.join(", "),
        count(ids.len(), "object", "objects")
    );
    edit.finish(&summary, out)
}
