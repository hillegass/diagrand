//! Commands that change a document: `move`, `resize`, `set`, `add`,
//! `connect` and `delete`.
//!
//! Each one opens the document, works out which objects are meant, applies
//! commands to a session, says exactly what changed, and writes the
//! document back: in place unless `-o` names another file, and not at all
//! with `--dry-run`. Nothing is written if nothing changed or anything
//! failed.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_engine::properties;
use diagrand_engine::save::file_for;
use diagrand_engine::session::{Along, Axis, ChangeReport, Command, Depth, LayerSetting, Session};
use diagrand_format::graffle::{GraffleFile, write_graffle_file};
use diagrand_model::{Canvas, Graphic, Point, Rect, Vec2};
use diagrand_text::attributed::AttributedText;
use diagrand_text::layout::{Fonts, LayoutOptions};
use diagrand_text::rtf;
use diagrand_text::shape::setting;

use crate::describe::{one_line, reference};
use crate::text::{count, handle, number, quote};
use crate::{
    CanvasAction, Failure, LayerAction, canvas_heading, choose_canvas, display_name, open_document,
};

/// What every editing command is told: which document and canvas, and
/// where the result goes.
pub(crate) struct Target<'a> {
    pub file: &'a Path,
    pub canvas: Option<&'a str>,
    pub output: Option<&'a Path>,
    pub dry_run: bool,
    /// Whether `file` is only a blank made to build on, and no document
    /// of anyone's: nothing is then said of its being left unchanged.
    pub scratch: bool,
}

/// A document open for editing.
pub(crate) struct Edit<'a> {
    target: &'a Target<'a>,
    original: GraffleFile,
    session: Session,
    /// The document as it was opened, to describe what is taken away.
    before: std::sync::Arc<diagrand_model::Document>,
    /// The canvas being edited, counting from 0.
    canvas: usize,
    report: ChangeReport,
    /// What to suggest when the engine refuses a value, which depends on
    /// what the command was doing.
    on_bad_value: &'static str,
    /// What anything made is made like (`--like`), for as long as one
    /// command takes.
    like: Option<std::sync::Arc<Graphic>>,
    /// The brand's style what is made is given (`--style`), for as long as
    /// one command takes.
    style: Option<diagrand_engine::brand::BrandStyle>,
    /// Where the canvas being edited was in the document as it was opened,
    /// which need not be where it is now, since a canvas before it may
    /// have been deleted. None once that canvas itself is deleted: what is
    /// edited from then on is another, with nothing to compare it to.
    was: Option<usize>,
}

impl<'a> Edit<'a> {
    pub(crate) fn open(target: &'a Target<'a>) -> Result<Self, Failure> {
        let (original, loaded) = open_document(target.file)?;
        let canvas = choose_canvas(&loaded.document, target.canvas)?;
        let session = Session::new(loaded.document);
        Ok(Self {
            target,
            original,
            before: session.document().clone(),
            session,
            canvas,
            report: ChangeReport::default(),
            on_bad_value: "give plain numbers, in points",
            like: None,
            style: None,
            was: Some(canvas),
        })
    }

    fn canvas(&self) -> &Canvas {
        &self.session.document().canvases[self.canvas]
    }

    /// Where the account of what has been done now stands: a mark to ask
    /// [`Edit::made_since`] from.
    pub(crate) fn mark(&self) -> usize {
        self.report.changes.len()
    }

    /// The graphics made since a mark, in the order they were made.
    pub(crate) fn made_since(&self, mark: usize) -> Vec<i64> {
        created(&self.report, mark)
    }

    /// Leaves in the account only that things were made: for a command
    /// that makes a great many and then moves them all, of which the
    /// making is the news.
    pub(crate) fn keep_only_what_was_made(&mut self) {
        self.report
            .changes
            .retain(|change| change.property == "created");
    }

    fn apply(&mut self, command: &Command) -> Result<(), Failure> {
        // What makes graphics makes them like another, if one was named.
        let wrapped;
        let command = match (&self.like, command) {
            (
                Some(like),
                Command::AddShape { .. }
                | Command::AddText { .. }
                | Command::AddLine { .. }
                | Command::DrawLine { .. }
                | Command::Connect { .. },
            ) => {
                wrapped = Command::Like {
                    made: Box::new(command.clone()),
                    like: like.clone(),
                };
                &wrapped
            }
            _ => command,
        };
        let report = self.session.apply(command).map_err(|error| {
            let hint = match &error {
                diagrand_engine::session::CommandError::BadValue(_) => self.on_bad_value.to_owned(),
                other => advice(other),
            };
            Failure::new(error.to_string()).hint(hint)
        })?;
        let made: Vec<i64> = report
            .changes
            .iter()
            .filter(|change| change.property == "created")
            .filter_map(|change| change.graphic)
            .collect();
        self.report.changes.extend(report.changes);
        // What was made is given the brand's style, where the style is for
        // it: a style for lines is not given the label `connect` makes
        // (`BrandStyle::given_to`).
        if let Some(style) = self.style.clone()
            && !made.is_empty()
        {
            let canvas = self.canvas();
            for command in style.given_to(self.canvas, canvas, &made) {
                let report = self
                    .session
                    .apply(&command)
                    .map_err(|error| Failure::new(error.to_string()).hint(advice(&error)))?;
                self.report.changes.extend(report.changes);
            }
        }
        Ok(())
    }

    /// Says what changed and writes the document, unless there is nothing
    /// to write or the command asked for a dry run.
    pub(crate) fn finish(self, summary: &str, out: &mut String) -> Result<(), Failure> {
        let canvas = self.canvas();
        let was = self.was.map(|at| &*self.before.canvases[at]);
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
            // What was made is described as a listing would describe it,
            // and what was taken away as it was.
            // A layer or a canvas that was made or taken away, by name.
            if let (None, "layer" | "canvas") = (change.graphic, change.property) {
                match (&change.before, &change.after) {
                    (None, Some(name)) => {
                        writeln!(out, "  + {} {}", change.property, quote(name))?;
                    }
                    (Some(name), None) => {
                        writeln!(out, "  - {} {}", change.property, quote(name))?;
                    }
                    _ => {}
                }
                continue;
            }
            // A graphic moved to another layer.
            if let (Some(id), "layer") = (change.graphic, change.property) {
                let name = canvas.find(id).map_or_else(|| format!("#{id}"), reference);
                writeln!(
                    out,
                    "  ~ {name}  now on layer {}",
                    change.after.as_deref().unwrap_or("?")
                )?;
                continue;
            }
            if let (Some(id), "created" | "removed") = (change.graphic, change.property) {
                let (mark, from) = match (change.property, was) {
                    ("removed", Some(was)) => ("-", was),
                    ("removed", None) => ("-", canvas),
                    _ => ("+", canvas),
                };
                let line = from.find(id).map_or_else(|| format!("#{id}"), one_line);
                writeln!(out, "  {mark} {line}")?;
                continue;
            }
            if change.property == "order" {
                let name = change
                    .graphic
                    .and_then(|id| canvas.find(id))
                    .map_or_else(String::new, reference);
                writeln!(
                    out,
                    "  ~ {name}  now {} from the back  (was {})",
                    change.after.as_deref().unwrap_or("?"),
                    change.before.as_deref().unwrap_or("?")
                )?;
                continue;
            }
            if change.property == "attachment" {
                let name = change
                    .graphic
                    .and_then(|id| canvas.find(id))
                    .map_or_else(String::new, one_line);
                writeln!(out, "  ~ {name}  (let go of what was deleted)")?;
                continue;
            }
            let name = change.graphic.and_then(|id| canvas.find(id)).map_or_else(
                // With no graphic, a name is a canvas's title, and
                // that canvas need not be the one worked on.
                || match change.property {
                    "name" => format!("canvas {}", change.canvas + 1),
                    _ => "the canvas".to_owned(),
                },
                reference,
            );
            let what = match change.property {
                "route" => "line now runs",
                "label" => "label at",
                other => other,
            };
            // What a property holds may be text from the document, or text
            // just given: either way it is shown as data, in quotes.
            let show = |value: Option<&str>| match value {
                None => "nothing".to_owned(),
                Some(value) => {
                    crate::describe::shown(change.property, value, crate::text::DEFAULT_TEXT_LIMIT)
                }
            };
            let before = show(change.before.as_deref());
            let after = show(change.after.as_deref());
            if change.property == "route" {
                writeln!(out, "  ~ {name}  {what} {after}  (was {before})")?;
            } else {
                writeln!(out, "  ~ {name}  {what} {before} → {after}")?;
            }
        }

        // What the change did to how the diagram looks, as far as can be
        // told without looking: whoever made it cannot see it.
        // (Not when the canvas that was being edited has been deleted.)
        let to = self.target.output.unwrap_or(self.target.file);
        if let Some(was) = was {
            crate::check::report_change(to, self.canvas, was, canvas, out)?;
        }

        if self.target.dry_run {
            writeln!(out, "dry run: nothing written")?;
            return Ok(());
        }
        // A package is written as a package, under another name as well.
        let file = file_for(&self.original, self.session.document());
        write_graffle_file(&file, to)
            .map_err(|error| Failure::new(format!("cannot write {}: {error}", to.display())))?;
        match self.target.output {
            Some(_) if self.target.scratch => writeln!(out, "wrote {}", display_name(to))?,
            Some(_) => writeln!(
                out,
                "wrote {}; {} is unchanged",
                display_name(to),
                display_name(self.target.file)
            )?,
            None => writeln!(out, "wrote {}", display_name(to))?,
        }
        Ok(())
    }
}

/// What to do about a command the engine refused.
fn advice(error: &diagrand_engine::session::CommandError) -> String {
    use diagrand_engine::session::CommandError as E;
    match error {
        E::NoSuchCanvas { .. } => "diagrand info FILE lists the canvases".into(),
        E::NoSuchGraphic { .. } => {
            "diagrand describe FILE lists the objects with their #IDs".into()
        }
        E::Locked { layer: true, .. } => {
            "objects on a locked layer cannot be changed; diagrand layer FILE unlock LAYER \
             unlocks it"
                .into()
        }
        E::Locked { .. } => "a locked object cannot be changed; leave it out".into(),
        E::IsLabel { line, .. } => {
            format!("move line #{line}, or the shapes it joins, and the label follows")
        }
        E::NotSizable { .. } => {
            "a line runs between its ends; move or resize the shapes it joins".into()
        }
        E::UnknownKind { .. } => "leave it out; Diagrand keeps it as it is".into(),
        E::LayerLocked { .. } => {
            "diagrand layer FILE unlock LAYER unlocks it. New objects go on the canvas's active \
             layer, which diagrand layer FILE activate LAYER chooses"
                .into()
        }
        E::DoesNotApply { property, .. } => {
            format!("diagrand properties {property} says what it applies to")
        }
        E::NoSuchProperty { near, .. } => {
            let shown: Vec<&str> = near.iter().take(12).copied().collect();
            let more = near.len().saturating_sub(shown.len());
            let tail = if more > 0 {
                format!(" and {more} more; diagrand properties lists them all")
            } else {
                String::new()
            };
            format!("did you mean one of: {}{tail}", shown.join(", "))
        }
        E::BadValue(_) => "give plain numbers, in points".into(),
    }
}

/// Finds the objects named on a command line. Each argument is `#ID`,
/// `@name` or a selector ([`crate::select`]), or several of those
/// separated by commas. Returns their IDs in the order given, each once.
/// Has what the next command makes be made like an object (`--like`), or
/// like nothing in particular.
/// Has what the next command makes be given a style of a brand
/// (`--style`, `--brand`), or none. The brand is the one named, or else
/// the one the document says it was made in, or else Light. Where the
/// command names an outline (`keep_outline`), the style's is not given.
pub(crate) fn make_styled(
    edit: &mut Edit<'_>,
    style: Option<&str>,
    brand: Option<&str>,
    keep_outline: bool,
) -> Result<(), Failure> {
    edit.style = None;
    let Some(style) = style else {
        return Ok(());
    };
    let named = brand
        .map(str::to_owned)
        .or_else(|| edit.session.document().brand().map(str::to_owned))
        .unwrap_or_else(|| "Light".to_owned());
    let brand = crate::discover::load_brand(&named)?;
    let Some(found) = brand
        .styles
        .iter()
        .find(|known| known.name.eq_ignore_ascii_case(style))
    else {
        let names: Vec<String> = brand
            .styles
            .iter()
            .map(|known| crate::text::quote(&known.name))
            .collect();
        return Err(Failure::new(format!(
            "{} has no style called {}",
            crate::text::quote(&brand.name),
            crate::text::quote(style)
        ))
        .hint(if names.is_empty() {
            "it has no styles; diagrand brands NAME lists what a brand has".to_owned()
        } else {
            format!("its styles are {}", names.join(", "))
        }));
    };
    // Words are set in the brand's font where the style names none: the
    // first of its families this machine has.
    let mut fonts = diagrand_text::layout::Fonts::system();
    let mut found = brand.with_words_font(found, &mut |family| fonts.has_family(family));
    if keep_outline {
        found.settings.retain(|(name, _)| name != "shape");
    }
    edit.style = Some(found);
    Ok(())
}

pub(crate) fn make_like(edit: &mut Edit<'_>, like: Option<&str>) -> Result<(), Failure> {
    edit.like = None;
    let Some(like) = like else {
        return Ok(());
    };
    let canvas = edit.canvas();
    let found = match resolve(canvas, &[like.to_owned()])?.as_slice() {
        [id] => canvas.find(*id).cloned(),
        _ => {
            return Err(Failure::new(format!(
                "{} names more than one object",
                crate::text::quote(like)
            ))
            .hint("--like takes one object to copy the style of: --like '#3'"));
        }
    };
    edit.like = found.map(std::sync::Arc::new);
    Ok(())
}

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
        for token in crate::select::split(argument) {
            // One object, and then something that must be true of it:
            // `@disk[x=500]`, `#3:layer(Notes)`. A name may have such
            // marks in it, so a name that is all of the token comes first.
            let whole_name = token
                .strip_prefix('@')
                .is_some_and(|name| named.iter().any(|(_, candidate)| *candidate == name));
            let narrowed = token
                .char_indices()
                .skip(1)
                .find(|(_, c)| matches!(c, '[' | ':'))
                .map(|(at, _)| token.split_at(at))
                .filter(|_| token.starts_with(['#', '@']) && !whole_name);
            if let Some((which, narrowing)) = narrowed {
                let [id] = resolve(canvas, &[which.to_owned()])?[..] else {
                    continue;
                };
                // A label is matched only when labels are asked for.
                let mut held = crate::select::select(canvas, narrowing)?;
                held.extend(crate::select::select(canvas, &format!("label{narrowing}"))?);
                if !held.contains(&id) {
                    return Err(Failure::new(format!(
                        "{} matches nothing on this canvas",
                        crate::text::quote(token)
                    ))
                    .hint(format!(
                        "{which} is there, and {} is not so of it; diagrand show FILE '{which}' \
                         says what is",
                        crate::text::quote(narrowing)
                    )));
                }
                add(id);
                continue;
            }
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
                            .hint("diagrand describe FILE lists the objects with their #IDs"),
                    );
                }
                add(id);
            } else if let Some(name) = token.strip_prefix('@') {
                add(by_name(name)?);
            } else {
                // By what it is, not by which it is. To match nothing is
                // a fault: a command would otherwise do nothing and seem
                // to have worked.
                let matched = crate::select::select(canvas, token)?;
                if matched.is_empty() {
                    return Err(Failure::new(format!(
                        "{} matches nothing on this canvas",
                        crate::text::quote(token)
                    ))
                    .hint(
                        "diagrand describe FILE lists what is there, and diagrand selectors \
                         says how objects are selected",
                    ));
                }
                matched.into_iter().for_each(&mut add);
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
pub(crate) fn step_move(
    edit: &mut Edit<'_>,
    objects: &[String],
    by: Option<&str>,
    to: Option<&str>,
) -> Result<String, Failure> {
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
    Ok(summary)
}

/// `resize`: to a width, a height or both, keeping the top left corner
/// where it is, or the middle.
pub(crate) fn step_resize(
    edit: &mut Edit<'_>,
    objects: &[String],
    width: Option<f64>,
    height: Option<f64>,
    centered: bool,
) -> Result<String, Failure> {
    if width.is_none() && height.is_none() {
        return Err(Failure::new("give --width, --height or both")
            .hint("diagrand resize FILE '#3' --width 200 --height 80"));
    }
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
    Ok(summary)
}

/// `set`: one or more properties, each as `name=value`, on some objects.
/// The arguments are taken apart here: one that reads `name=value` and does
/// not begin with `#` or `@` is a property, and the rest name objects.
pub(crate) fn step_set(edit: &mut Edit<'_>, arguments: &[String]) -> Result<String, Failure> {
    let example = "diagrand set FILE '#3' fill.color=#DAE8FC stroke.width=2";
    let mut objects = Vec::new();
    let mut assignments = Vec::new();
    for argument in arguments {
        // A setting is a property's name, an = and a value. A selector
        // may have an = in it too, but not after a plain name:
        // `shape[fill=none]`.
        let plain = |name: &str| {
            let name = name.trim();
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
        };
        match argument.split_once('=') {
            Some((name, value)) if plain(name) => assignments.push((name.trim(), value)),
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

    let ids = resolve(edit.canvas(), &objects)?;
    let mut names = Vec::new();
    // Words replaced are in one style: a text that had several loses the
    // rest, and is said to.
    let mut flattened = Vec::new();
    for (name, text) in assignments {
        let Some(property) = properties::find(name) else {
            let error = diagrand_engine::session::CommandError::NoSuchProperty {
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
            Failure::new(why).hint(format!("diagrand properties {name} says more"))
        })?;
        edit.on_bad_value = "diagrand properties lists what each property takes";
        if property.name == "text" {
            for id in &ids {
                let several = edit
                    .canvas()
                    .find(*id)
                    .is_some_and(properties::has_several_styles);
                if several && !flattened.contains(id) {
                    flattened.push(*id);
                }
            }
        }
        edit.apply(&Command::Set {
            canvas: edit.canvas,
            graphics: ids.clone(),
            property: property.name.to_owned(),
            value,
        })?;
        if !names.contains(&property.name) {
            names.push(property.name);
        }
    }
    let mut summary = format!(
        "set {} on {}",
        names.join(", "),
        count(ids.len(), "object", "objects")
    );
    if !flattened.is_empty() {
        let which: Vec<String> = flattened.iter().map(|id| format!("#{id}")).collect();
        let _ = write!(
            summary,
            "; the text of {} had several styles, and now has one",
            which.join(", ")
        );
    }
    Ok(summary)
}

/// Where a new shape goes: at a place, or beside another object.
pub(crate) struct Placement<'a> {
    pub at: Option<&'a str>,
    pub right_of: Option<&'a str>,
    pub left_of: Option<&'a str>,
    pub below: Option<&'a str>,
    pub above: Option<&'a str>,
    pub gap: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

/// The size a new shape has when nothing says otherwise.
const DEFAULT_SIZE: (f64, f64) = (120.0, 60.0);

impl Placement<'_> {
    /// The bounds of the new shape. Beside another object it is centred on
    /// that object's middle and, unless a size is given, as large.
    fn bounds(&self, canvas: &Canvas) -> Result<Rect, Failure> {
        let example = "--at 100,200, or --right-of @start, --left-of, --below, --above '#3'";
        let beside = [
            (self.right_of, (1.0, 0.0)),
            (self.left_of, (-1.0, 0.0)),
            (self.below, (0.0, 1.0)),
            (self.above, (0.0, -1.0)),
        ];
        let mut given = beside
            .iter()
            .filter_map(|(object, way)| object.map(|o| (o, *way)));
        let relative = given.next();
        if given.next().is_some() || (relative.is_some() && self.at.is_some()) {
            return Err(Failure::new("say where the shape goes in one way only").hint(example));
        }
        if !(self.gap.is_finite() && self.gap >= 0.0) {
            return Err(Failure::new("--gap must be a distance of nought or more"));
        }
        match (relative, self.at) {
            (Some((object, (across, down))), _) => {
                let ids = resolve(canvas, &[object.to_owned()])?;
                let near = extent(canvas, &ids)
                    .ok_or_else(|| Failure::new("that object has no place to be beside"))?;
                let width = self.width.unwrap_or(near.width);
                let height = self.height.unwrap_or(near.height);
                let center = near.center();
                // Half of each, and the gap, along the way; centred across it.
                let x = center.x + across * (near.width / 2.0 + self.gap + width / 2.0);
                let y = center.y + down * (near.height / 2.0 + self.gap + height / 2.0);
                Ok(Rect::new(x - width / 2.0, y - height / 2.0, width, height))
            }
            (None, Some(at)) => {
                let (x, y) = pair(at, "a place")?;
                Ok(Rect::new(
                    x,
                    y,
                    self.width.unwrap_or(DEFAULT_SIZE.0),
                    self.height.unwrap_or(DEFAULT_SIZE.1),
                ))
            }
            (None, None) => Err(Failure::new("say where the shape goes").hint(example)),
        }
    }
}

/// Applies `name=value` settings to graphics just made.
fn apply_settings(edit: &mut Edit<'_>, ids: &[i64], settings: &[String]) -> Result<(), Failure> {
    for setting in settings {
        let Some((name, text)) = setting.split_once('=') else {
            return Err(
                Failure::new(format!("{} is not a setting", crate::text::quote(setting)))
                    .hint("give properties as name=value, such as fill.color=#DAE8FC"),
            );
        };
        let name = name.trim();
        let Some(property) = properties::find(name) else {
            let near = properties::suggestions(name);
            let shown: Vec<&str> = near.iter().take(12).copied().collect();
            return Err(Failure::new(format!(
                "there is no property called {}",
                crate::text::quote(name)
            ))
            .hint(format!("did you mean one of: {}", shown.join(", "))));
        };
        let value = property.parse(text).map_err(|why| {
            Failure::new(why).hint(format!("diagrand properties {name} says more"))
        })?;
        edit.on_bad_value = "diagrand properties lists what each property takes";
        edit.apply(&Command::Set {
            canvas: edit.canvas,
            graphics: ids.to_vec(),
            property: property.name.to_owned(),
            value,
        })?;
    }
    Ok(())
}

/// The IDs a report says were created, in order, from a place in it on:
/// what one step made, and not what earlier steps of a script did.
fn created(report: &ChangeReport, from: usize) -> Vec<i64> {
    report.changes[from..]
        .iter()
        .filter(|change| change.property == "created")
        .filter_map(|change| change.graphic)
        .collect()
}

/// What `finish` should say of things just made: only that they were made.
/// How each came to look as it does is not news.
fn only_what_was_made(report: &mut ChangeReport, made: &[i64]) {
    report.changes.retain(|change| {
        change.property == "created" || !change.graphic.is_some_and(|id| made.contains(&id))
    });
}

/// Refuses a name that an object on the canvas already has.
fn name_is_free(edit: &Edit<'_>, name: Option<&str>) -> Result<(), Failure> {
    let Some(name) = name else {
        return Ok(());
    };
    let mut taken = false;
    edit.canvas().walk(|graphic, _| {
        taken |= graphic.name.as_deref() == Some(name);
    });
    if taken {
        return Err(
            Failure::new(format!("an object is already named {}", handle(name)))
                .hint("names are how objects are found again; choose another"),
        );
    }
    Ok(())
}

/// How big text that stands alone is, with the room it keeps round it: as
/// this machine's fonts set it, or for an equation as it is drawn.
fn text_box(edit: &Edit<'_>, id: i64, fonts: &mut Fonts) -> Option<(f64, f64)> {
    let graphic = edit.canvas().find(id)?;
    let shape = graphic.as_shape()?;
    // Words that are an equation are as big as it is drawn.
    if let Some(equation) = diagrand_engine::equation_of(graphic, shape) {
        return Some((
            (equation.width + 2.0 * shape.text.side_padding.max(0.0)).ceil(),
            (equation.height() + 2.0 * shape.text.vertical_padding.max(0.0)).ceil(),
        ));
    }
    let rich = rtf::read_attributed(shape.text.rtf.as_deref()?);
    let options = setting(graphic, shape, &shape.bounds).options;
    let set = fonts.layout(&rich.attributed, &options);
    Some((
        (set.width + 2.0 * shape.text.side_padding.max(0.0)).ceil(),
        (set.height + 2.0 * shape.text.vertical_padding.max(0.0)).ceil(),
    ))
}

/// `add text`: words with no box round them, as big as the words are.
pub(crate) fn step_add_text(
    edit: &mut Edit<'_>,
    text: Option<&str>,
    name: Option<&str>,
    placement: &Placement<'_>,
    settings: &[String],
) -> Result<String, Failure> {
    let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
        return Err(Failure::new("say what the text is, with --text")
            .hint("diagrand add FILE text --text \"Reviewed in May\" --at 400,40"));
    };
    edit.on_bad_value = "give a place as X,Y and a size as numbers greater than nought";
    name_is_free(edit, name)?;
    // As big as its words in the style new text has, unless a size is
    // given. It is measured here and not guessed, so that it is right on
    // the machine that draws it.
    let mut fonts = Fonts::system();
    let set = fonts.layout(&AttributedText::plain(text), &LayoutOptions::default());
    let padding = 2.0 * diagrand_model::Shape::default().text.side_padding.max(0.0);
    let measured = Placement {
        width: placement.width.or(Some((set.width + padding).ceil())),
        height: placement.height.or(Some((set.height + padding).ceil())),
        ..*placement
    };
    let bounds = measured.bounds(edit.canvas())?;
    let before = edit.report.changes.len();
    edit.apply(&Command::AddText {
        canvas: edit.canvas,
        at: Point::new(bounds.x, bounds.y),
        size: Some((bounds.width, bounds.height)),
        text: text.to_owned(),
        name: name.map(str::to_owned),
    })?;
    let made = created(&edit.report, before);
    apply_settings(edit, &made, settings)?;
    // A setting may have changed how big the words are: a font, a size.
    // The box is fitted again, and placed again as it was asked to be.
    if let Some(&id) = made.first()
        && !settings.is_empty()
        && (placement.width.is_none() || placement.height.is_none())
        && let Some((width, height)) = text_box(edit, id, &mut fonts)
    {
        let fitted = Placement {
            width: placement.width.or(Some(width)),
            height: placement.height.or(Some(height)),
            ..*placement
        };
        let bounds = fitted.bounds(edit.canvas())?;
        edit.apply(&Command::SetBounds {
            canvas: edit.canvas,
            graphic: id,
            bounds,
        })?;
    }
    only_what_was_made(&mut edit.report, &made);
    Ok("added 1 text".to_owned())
}

/// `add label`: words on a line that is there, a share of the way along
/// it, as big as they are.
pub(crate) fn step_add_label(
    edit: &mut Edit<'_>,
    on: Option<&str>,
    along: Option<f64>,
    text: Option<&str>,
    name: Option<&str>,
    settings: &[String],
) -> Result<String, Failure> {
    use diagrand_text::attributed::{Alignment, CharacterAttributes, ParagraphAttributes};
    let example = "diagrand add FILE label --on '#9' --text yes --along 0.3";
    let Some(on) = on else {
        return Err(Failure::new("say which line the label goes on, with --on").hint(example));
    };
    let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
        return Err(Failure::new("say what the label says, with --text").hint(example));
    };
    let along = along.unwrap_or(0.5);
    if !(0.0..=1.0).contains(&along) {
        return Err(
            Failure::new(format!("{} is not a share of a line", number(along)))
                .hint("--along is from 0 at the tail to 1 at the head: --along 0.3"),
        );
    }
    let line = match resolve(edit.canvas(), &[on.to_owned()])?.as_slice() {
        [line] => *line,
        _ => {
            return Err(
                Failure::new(format!("{} names more than one object", quote(on))).hint(example),
            );
        }
    };
    name_is_free(edit, name)?;
    edit.on_bad_value = "a label goes on a line: diagrand describe FILE lists the lines";
    // As connect makes a label: twelve points, in the middle, as big as
    // its words and the room round them, measured here.
    let words = AttributedText::uniform(
        text,
        CharacterAttributes {
            size: Some(12.0),
            ..CharacterAttributes::default()
        },
        ParagraphAttributes {
            alignment: Alignment::Center,
            ..ParagraphAttributes::default()
        },
    );
    let set = Fonts::system().layout(&words, &LayoutOptions::default());
    let padding = 2.0 * diagrand_model::Shape::default().text.side_padding.max(0.0);
    let before = edit.report.changes.len();
    edit.apply(&Command::AddLabel {
        canvas: edit.canvas,
        line,
        position: along,
        size: Some(((set.width + padding).ceil(), (set.height + padding).ceil())),
        text: words,
    })?;
    let made = created(&edit.report, before);
    if let Some(name) = name {
        apply_settings(edit, &made, &[format!("name={name}")])?;
    }
    apply_settings(edit, &made, settings)?;
    only_what_was_made(&mut edit.report, &made);
    Ok(format!("added 1 label to #{line}"))
}

/// `add magnet`: a magnet given to an object at a place on the canvas.
pub(crate) fn step_add_magnet(
    edit: &mut Edit<'_>,
    on: Option<&str>,
    at: Option<&str>,
    name: Option<&str>,
) -> Result<String, Failure> {
    let example = "diagrand add FILE magnet --on @check --at 200,220";
    let Some(on) = on else {
        return Err(
            Failure::new("say which object the magnet is given to, with --on").hint(example),
        );
    };
    let Some(at) = at else {
        return Err(Failure::new("say where the magnet goes, with --at").hint(example));
    };
    let (x, y) = pair(at, "a place")?;
    let graphic = match resolve(edit.canvas(), &[on.to_owned()])?.as_slice() {
        [id] => *id,
        _ => {
            return Err(
                Failure::new(format!("{} names more than one object", quote(on))).hint(example),
            );
        }
    };
    if name.is_some() {
        return Err(Failure::new("a magnet has no name of its own")
            .hint("it is known by its number among its object's magnets, which show lists"));
    }
    edit.on_bad_value = "a magnet is given to a shape, a group or a table";
    edit.apply(&Command::AddMagnet {
        canvas: edit.canvas,
        graphic,
        at: Point::new(x, y),
    })?;
    Ok(format!("gave #{graphic} a magnet"))
}

/// `add line`: a line through points, attached to nothing.
pub(crate) fn step_add_line(
    edit: &mut Edit<'_>,
    from: Option<&str>,
    via: &[String],
    to: Option<&str>,
    name: Option<&str>,
    settings: &[String],
) -> Result<String, Failure> {
    let (Some(from), Some(to)) = (from, to) else {
        return Err(
            Failure::new("say where the line runs, with --from and --to").hint(
                "diagrand add FILE line --from 40,300 --to 400,300; to join two objects, use \
                 diagrand connect",
            ),
        );
    };
    edit.on_bad_value = "give each point as X,Y";
    name_is_free(edit, name)?;
    let mut points = Vec::new();
    for text in std::iter::once(from)
        .chain(via.iter().map(String::as_str))
        .chain(std::iter::once(to))
    {
        let (x, y) = pair(text, "a place")?;
        points.push(Point::new(x, y));
    }
    let before = edit.report.changes.len();
    edit.apply(&Command::AddLine {
        canvas: edit.canvas,
        points,
        name: name.map(str::to_owned),
    })?;
    let made = created(&edit.report, before);
    apply_settings(edit, &made, settings)?;
    only_what_was_made(&mut edit.report, &made);
    Ok("added 1 line".to_owned())
}

/// How many graphics a report says changed in some way.
fn changed(report: &ChangeReport, from: usize, property: &str) -> usize {
    report.changes[from..]
        .iter()
        .filter(|change| change.property == property)
        .count()
}

/// `align`: the first object stays, and the others line up with it.
pub(crate) fn step_align(
    edit: &mut Edit<'_>,
    objects: &[String],
    along: Along,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "name two or more objects: diagrand align FILE @start @check --center";
    let anchor = ids
        .first()
        .and_then(|&id| edit.canvas().find(id))
        .map_or_else(String::new, reference);
    let before = edit.report.changes.len();
    edit.apply(&Command::Align {
        canvas: edit.canvas,
        graphics: ids.clone(),
        along,
    })?;
    let what = match along {
        Along::Left => "left edges",
        Along::Center => "middles, one above another",
        Along::Right => "right edges",
        Along::Top => "top edges",
        Along::Middle => "middles, side by side",
        Along::Bottom => "bottom edges",
    };
    Ok(format!(
        "lined up {} with {anchor} by their {what}; {} moved",
        count(ids.len() - 1, "object", "objects"),
        changed(&edit.report, before, "position")
    ))
}

/// `align --with-canvas`: each object lined up with the canvas.
pub(crate) fn step_align_to_canvas(
    edit: &mut Edit<'_>,
    objects: &[String],
    along: Along,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "give the canvas a size first: diagrand canvas FILE size 1 800 600";
    let before = edit.report.changes.len();
    edit.apply(&Command::AlignToCanvas {
        canvas: edit.canvas,
        graphics: ids.clone(),
        along,
    })?;
    let what = match along {
        Along::Left => "left edge",
        Along::Center => "middle, across",
        Along::Right => "right edge",
        Along::Top => "top edge",
        Along::Middle => "middle, up and down",
        Along::Bottom => "bottom edge",
    };
    Ok(format!(
        "lined up {} with the canvas's {what}; {} moved",
        count(ids.len(), "object", "objects"),
        changed(&edit.report, before, "position")
    ))
}

/// `align --grid`: each object's top left corner onto the grid.
pub(crate) fn step_to_grid(edit: &mut Edit<'_>, objects: &[String]) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "give the canvas a grid first: diagrand canvas FILE grid 1 10";
    let before = edit.report.changes.len();
    edit.apply(&Command::AlignToGrid {
        canvas: edit.canvas,
        graphics: ids.clone(),
    })?;
    Ok(format!(
        "put {} on the grid; {} moved",
        count(ids.len(), "object", "objects"),
        changed(&edit.report, before, "position")
    ))
}

/// `distribute`: the same gap between each object and the next.
pub(crate) fn step_distribute(
    edit: &mut Edit<'_>,
    objects: &[String],
    axis: Axis,
    gap: Option<f64>,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "name three or more objects, or two or more with --gap: diagrand distribute FILE \
                         '#1,#2,#3' --across";
    let before = edit.report.changes.len();
    edit.apply(&Command::Distribute {
        canvas: edit.canvas,
        graphics: ids.clone(),
        axis,
        gap,
    })?;
    let way = match axis {
        Axis::Across => "in a row",
        Axis::Down => "in a column",
    };
    let how = match gap {
        Some(gap) => format!("{} apart", number(gap)),
        None => "evenly between the two at the ends".to_owned(),
    };
    Ok(format!(
        "spaced {} {way}, {how}; {} moved",
        count(ids.len(), "object", "objects"),
        changed(&edit.report, before, "position")
    ))
}

/// `same-size`: as wide, as tall, or both, as the largest.
pub(crate) fn step_same_size(
    edit: &mut Edit<'_>,
    objects: &[String],
    width: bool,
    height: bool,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "name two or more objects that are not lines: diagrand same-size FILE \
                         '#1,#2' --width";
    let before = edit.report.changes.len();
    let mut ways = Vec::new();
    if width {
        ways.push((Axis::Across, "wide"));
    }
    if height {
        ways.push((Axis::Down, "tall"));
    }
    for (axis, _) in &ways {
        edit.apply(&Command::MatchSize {
            canvas: edit.canvas,
            graphics: ids.clone(),
            axis: *axis,
        })?;
    }
    let how = ways
        .iter()
        .map(|(_, way)| *way)
        .collect::<Vec<_>>()
        .join(" and as ");
    // Each once, though both its width and its height changed.
    let resized: std::collections::BTreeSet<_> = edit.report.changes[before..]
        .iter()
        .filter(|change| change.property == "size")
        .filter_map(|change| change.graphic)
        .collect();
    Ok(format!(
        "made {} as {how} as the largest; {} resized",
        count(ids.len(), "object", "objects"),
        resized.len()
    ))
}

/// `order`: to the front or the back, or a step either way.
pub(crate) fn step_order(
    edit: &mut Edit<'_>,
    objects: &[String],
    to: Depth,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.apply(&Command::Order {
        canvas: edit.canvas,
        graphics: ids.clone(),
        to,
    })?;
    let place = match to {
        Depth::Front => "to the front",
        Depth::Back => "to the back",
        Depth::Forward => "one step forward",
        Depth::Backward => "one step back",
    };
    Ok(format!(
        "sent {} {place}",
        count(ids.len(), "object", "objects")
    ))
}

/// `group`: one group of the objects named.
pub(crate) fn step_group(
    edit: &mut Edit<'_>,
    objects: &[String],
    name: Option<&str>,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "name two or more objects that are on one layer and in no group";
    name_is_free(edit, name)?;
    edit.apply(&Command::Group {
        canvas: edit.canvas,
        graphics: ids.clone(),
        name: name.map(str::to_owned),
    })?;
    Ok(format!("grouped {}", count(ids.len(), "object", "objects")))
}

/// `group --into`: objects put into a group that is there, in front of
/// what is in it.
pub(crate) fn step_into_group(
    edit: &mut Edit<'_>,
    objects: &[String],
    group: &str,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    let groups = resolve(edit.canvas(), std::slice::from_ref(&group.to_owned()))?;
    let [group] = groups.as_slice() else {
        return Err(
            Failure::new("--into names one group").hint("diagrand group FILE @note --into @legend")
        );
    };
    edit.on_bad_value = "name objects on a layer that is not locked, and a group on the same canvas that holds none of them";
    edit.apply(&Command::IntoGroup {
        canvas: edit.canvas,
        graphics: ids.clone(),
        group: *group,
    })?;
    Ok(format!(
        "put {} into #{group}",
        count(ids.len(), "object", "objects")
    ))
}

/// `ungroup`: groups taken apart.
pub(crate) fn step_ungroup(edit: &mut Edit<'_>, objects: &[String]) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "diagrand describe shows which objects are groups";
    let mut freed = 0;
    for &id in &ids {
        freed += edit
            .canvas()
            .find(id)
            .map_or(0, |group| group.members().len());
    }
    edit.apply(&Command::Ungroup {
        canvas: edit.canvas,
        graphics: ids.clone(),
    })?;
    Ok(format!(
        "took {} apart; {} left where {} were",
        count(ids.len(), "group", "groups"),
        count(freed, "object is", "objects are"),
        if freed == 1 { "it" } else { "they" }
    ))
}

/// `duplicate`: copies, each a little way from its original.
pub(crate) fn step_duplicate(
    edit: &mut Edit<'_>,
    objects: &[String],
    by: &str,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    let (x, y) = pair(by, "a distance")?;
    edit.apply(&Command::Duplicate {
        canvas: edit.canvas,
        graphics: ids.clone(),
        by: Vec2::new(x, y),
    })?;
    Ok(format!(
        "copied {}, each copy ({},{}) from its original",
        count(ids.len(), "object", "objects"),
        number(x),
        number(y)
    ))
}

/// A piece of a stencil by its name, or what to say when it has none so
/// called.
fn piece_named(
    stencil: &diagrand_engine::stencil::Stencil,
    piece: &str,
) -> Result<diagrand_engine::stencil::Piece, Failure> {
    stencil.piece(piece).ok_or_else(|| {
        let names: Vec<String> = stencil
            .pieces()
            .iter()
            .take(12)
            .map(|piece| crate::text::quote(&piece.name))
            .collect();
        Failure::new(format!(
            "the stencil {} has no piece called {}",
            crate::text::quote(&stencil.name),
            crate::text::quote(piece)
        ))
        .hint(format!(
            "its pieces begin: {}; diagrand stencils {} lists them all",
            names.join(", "),
            crate::text::quote(&stencil.name)
        ))
    })
}

/// `replace`: a piece of a stencil in the place of each of some objects.
pub(crate) fn step_replace(
    edit: &mut Edit<'_>,
    objects: &[String],
    stencil: &diagrand_engine::stencil::Stencil,
    piece: &str,
    own_size: bool,
) -> Result<String, Failure> {
    edit.on_bad_value =
        "only a shape, a group or a table has its place taken, and by one shape or one group";
    let ids = resolve(edit.canvas(), objects)?;
    let found = piece_named(stencil, piece)?;
    let clip = stencil
        .clip(&found)
        .map_err(|error| Failure::new(error.to_string()))?;
    // As large as the one it takes the place of, a shape may still hold
    // fewer words than that did: it is then made larger about its middle,
    // in its own proportions, by this machine's fonts.
    let mut fonts = (!own_size).then(Fonts::system);
    for &id in &ids {
        edit.apply(&Command::Replace {
            canvas: edit.canvas,
            graphic: id,
            clip: clip.clone(),
            own_size,
        })?;
        if let Some(fonts) = &mut fonts
            && let Some(bounds) = diagrand_engine::check::fitting_words(edit.canvas(), id, fonts)
        {
            edit.apply(&Command::SetBounds {
                canvas: edit.canvas,
                graphic: id,
                bounds,
            })?;
        }
    }
    Ok(format!(
        "replaced {} with {} of the stencil {}",
        count(ids.len(), "object", "objects"),
        crate::text::quote(&found.name),
        crate::text::quote(&stencil.name)
    ))
}

/// `swap`: two objects exchange places.
pub(crate) fn step_swap(edit: &mut Edit<'_>, first: &str, second: &str) -> Result<String, Failure> {
    edit.on_bad_value = "two different objects exchange places, neither a line nor a label";
    let one = |words: &str| -> Result<i64, Failure> {
        match resolve(edit.canvas(), &[words.to_owned()])?[..] {
            [id] => Ok(id),
            _ => Err(Failure::new(format!(
                "{} is more than one object",
                crate::text::quote(words)
            ))
            .hint("swap takes two objects, each named by its #ID or its @name")),
        }
    };
    let (first, second) = (one(first)?, one(second)?);
    let command = diagrand_engine::swap(edit.canvas(), edit.canvas, first, second)
        .map_err(|error| Failure::new(error.to_string()).hint(edit.on_bad_value))?;
    edit.apply(&command)?;
    Ok("swapped 2 objects".to_owned())
}

/// `insert`: a piece of a stencil into a line.
pub(crate) fn step_insert(
    edit: &mut Edit<'_>,
    line: &str,
    stencil: &diagrand_engine::stencil::Stencil,
    piece: &str,
    at: Option<&str>,
    name: Option<&str>,
) -> Result<String, Failure> {
    edit.on_bad_value = "a piece goes into a line, and is one shape or one group";
    let id = match resolve(edit.canvas(), &[line.to_owned()])?[..] {
        [id] => id,
        _ => {
            return Err(Failure::new(format!(
                "{} is more than one object",
                crate::text::quote(line)
            ))
            .hint("insert takes one line, named by its #ID or its @name"));
        }
    };
    let at = match at {
        Some(at) => {
            let (x, y) = pair(at, "a place")?;
            Some(diagrand_model::Point::new(x, y))
        }
        None => None,
    };
    let found = piece_named(stencil, piece)?;
    name_is_free(edit, name)?;
    let clip = stencil
        .clip(&found)
        .map_err(|error| Failure::new(error.to_string()))?;
    let before = edit.report.changes.len();
    edit.apply(&Command::Insert {
        canvas: edit.canvas,
        line: id,
        clip,
        at,
    })?;
    // The piece is the first thing made, and the line that runs on from
    // it the last.
    let made = created(&edit.report, before);
    let (Some(&put), Some(&onward)) = (made.first(), made.last()) else {
        return Err(Failure::new("nothing was put into the line"));
    };
    if let Some(name) = name {
        edit.apply(&Command::SetName {
            canvas: edit.canvas,
            graphic: put,
            name: Some(name.to_owned()),
        })?;
    }
    Ok(format!(
        "put {} of the stencil {} into line #{id} as #{put}: the line ends on it, and line #{onward} runs on from it",
        crate::text::quote(&found.name),
        crate::text::quote(&stencil.name)
    ))
}

/// `place`: a copy of a piece of a stencil, at a place.
pub(crate) fn step_place(
    edit: &mut Edit<'_>,
    stencil: &diagrand_engine::stencil::Stencil,
    piece: &str,
    at: &str,
    centered: bool,
    name: Option<&str>,
) -> Result<String, Failure> {
    let (x, y) = pair(at, "a place")?;
    let found = piece_named(stencil, piece)?;
    name_is_free(edit, name)?;
    let place = diagrand_model::Point::new(x, y);
    let command = if centered {
        stencil.place_centered(&found, edit.canvas, place)
    } else {
        stencil.place(&found, edit.canvas, place)
    }
    .map_err(|error| Failure::new(error.to_string()))?;
    let before = edit.report.changes.len();
    edit.apply(&command)?;
    // The piece itself, not the label of a line that came with it.
    let made = created(&edit.report, before);
    let piece_made = made.iter().copied().find(|&id| {
        edit.canvas().find(id).is_some_and(|graphic| {
            !graphic
                .as_shape()
                .is_some_and(|shape| shape.label_of.is_some())
        })
    });
    if let (Some(id), Some(name)) = (piece_made, name) {
        edit.apply(&Command::SetName {
            canvas: edit.canvas,
            graphic: id,
            name: Some(name.to_owned()),
        })?;
    }
    only_what_was_made(&mut edit.report, &made);
    Ok(format!(
        "placed {} of the stencil {}, its {} at ({},{})",
        crate::text::quote(&found.name),
        crate::text::quote(&stencil.name),
        if centered {
            "middle"
        } else {
            "top left corner"
        },
        number(x),
        number(y)
    ))
}

/// `add shape`: one shape, at a place or beside another object.
pub(crate) fn step_add_shape(
    edit: &mut Edit<'_>,
    shape: &str,
    name: Option<&str>,
    text: Option<&str>,
    placement: &Placement<'_>,
    settings: &[String],
) -> Result<String, Failure> {
    edit.on_bad_value = "diagrand shapes lists the shapes; a size is a number greater than nought";
    let bounds = placement.bounds(edit.canvas())?;
    name_is_free(edit, name)?;
    let before = edit.report.changes.len();
    edit.apply(&Command::AddShape {
        canvas: edit.canvas,
        shape: shape.to_owned(),
        bounds,
        name: name.map(str::to_owned),
        text: text.map(str::to_owned),
    })?;
    let made = created(&edit.report, before);
    apply_settings(edit, &made, settings)?;
    // A shape given no size of its own is made big enough for its text.
    let mut summary = "added 1 shape".to_owned();
    if let Some(&id) = made.first()
        && text.is_some_and(|text| !text.trim().is_empty())
        && (placement.width.is_none() || placement.height.is_none())
        && let Some(size) = grown_for_text(edit, id, placement)?
    {
        write!(
            summary,
            ", made {}×{} to hold its text",
            number(size.0),
            number(size.1)
        )?;
    }
    only_what_was_made(&mut edit.report, &made);
    Ok(summary)
}

/// How many times a new shape is made bigger for its text. Each time it
/// grows in its own proportions, which is not enough at once when one of
/// its sides was given and stays as it is.
const GROWTHS: usize = 4;

/// Sizes are rounded up to this many points, so that a shape made to fit
/// its text still has a size someone might have chosen.
const ROUND_TO: f64 = 10.0;

/// Makes a new shape big enough for its text, as this machine's fonts set
/// it, keeping any side the command gave and placing the shape as the
/// command asked. Returns the size it came to, if it grew.
fn grown_for_text(
    edit: &mut Edit<'_>,
    id: i64,
    placement: &Placement<'_>,
) -> Result<Option<(f64, f64)>, Failure> {
    let mut fonts = Fonts::system();
    let mut grown = None;
    for _ in 0..GROWTHS {
        let found = diagrand_engine::check::check(edit.canvas(), Some(&mut fonts));
        let Some(fix) = found
            .iter()
            .find(|finding| finding.check == "text-overflow" && finding.graphics == [id])
            .and_then(|finding| finding.fix.as_ref())
        else {
            break;
        };
        let side = |name: &str| {
            fix.iter()
                .filter_map(|word| word.strip_prefix(name)?.strip_prefix('='))
                .find_map(|value| value.parse::<f64>().ok())
                .map(|value| (value / ROUND_TO).ceil() * ROUND_TO)
        };
        let Some(now) = edit.canvas().find(id).and_then(Graphic::bounds) else {
            break;
        };
        let width = placement.width.or(side("width")).unwrap_or(now.width);
        let height = placement.height.or(side("height")).unwrap_or(now.height);
        if (width, height) == (now.width, now.height) {
            // Both sides were given, or nothing would change.
            break;
        }
        let bounds = Placement {
            width: Some(width),
            height: Some(height),
            ..*placement
        }
        .bounds(edit.canvas())?;
        edit.apply(&Command::SetBounds {
            canvas: edit.canvas,
            graphic: id,
            bounds,
        })?;
        grown = Some((width, height));
    }
    Ok(grown)
}

/// `connect`: a line from one object to another, attached at both ends.
pub(crate) fn step_connect(
    edit: &mut Edit<'_>,
    from: &str,
    to: &str,
    label: Option<&str>,
    via: &[String],
    settings: &[String],
    (tail_magnet, head_magnet): (Option<i64>, Option<i64>),
) -> Result<String, Failure> {
    let via = places(via)?;
    let one = |object: &str, edit: &Edit<'_>| -> Result<i64, Failure> {
        match resolve(edit.canvas(), &[object.to_owned()])?.as_slice() {
            [id] => Ok(*id),
            _ => Err(Failure::new(format!(
                "{} names more than one object",
                crate::text::quote(object)
            ))
            .hint("a line joins one object to one other: diagrand connect FILE @start '#3'")),
        }
    };
    let (tail, head) = (one(from, edit)?, one(to, edit)?);
    edit.on_bad_value = "a line joins two different shapes, groups or tables";
    let before = edit.report.changes.len();
    if tail_magnet.is_some() || head_magnet.is_some() {
        edit.on_bad_value = "give a magnet the object has, counting from 1; diagrand show OBJECT \
                             lists its magnets";
    }
    edit.apply(&Command::Connect {
        canvas: edit.canvas,
        tail,
        head,
        tail_magnet,
        head_magnet,
        label: label.map(str::to_owned),
    })?;
    let made = created(&edit.report, before);
    // Settings are for the line; its label keeps its own look.
    apply_settings(edit, &made[..1.min(made.len())], settings)?;
    // By way of what it was told to pass through: its label goes with it.
    if let (Some(line), false) = (made.first(), via.is_empty()) {
        edit.apply(&Command::SetLineVia {
            canvas: edit.canvas,
            line: *line,
            via,
        })?;
    }
    only_what_was_made(&mut edit.report, &made);
    let summary = if made.len() > 1 {
        "added 1 line and its label"
    } else {
        "added 1 line"
    };
    Ok(summary.to_owned())
}

/// Reads the points a line is to pass through, each written `X,Y`.
fn places(via: &[String]) -> Result<Vec<Point>, Failure> {
    via.iter()
        .map(|place| {
            pair(place, "a point for the line to pass through").map(|(x, y)| Point::new(x, y))
        })
        .collect()
}

/// `layout`: objects placed by the lines between them.
pub(crate) fn step_layout(
    edit: &mut Edit<'_>,
    objects: &[String],
    direction: crate::Way,
    rank_gap: f64,
    gap: f64,
) -> Result<String, Failure> {
    use diagrand_engine::layout::{Direction, Settings};

    let graphics = if objects.is_empty() {
        Vec::new()
    } else {
        resolve(edit.canvas(), objects)?
    };
    let (direction, way) = match direction {
        crate::Way::Down => (Direction::Down, "down"),
        crate::Way::Up => (Direction::Up, "up"),
        crate::Way::Right => (Direction::Right, "to the right"),
        crate::Way::Left => (Direction::Left, "to the left"),
    };
    edit.on_bad_value = "layout goes by lines that join objects: diagrand graph FILE lists them, \
                         and diagrand connect FILE FROM TO draws one";
    let before = edit.report.changes.len();
    edit.apply(&Command::Layout {
        canvas: edit.canvas,
        graphics,
        settings: Settings {
            direction,
            rank_gap,
            gap,
        },
    })?;
    let moved = edit.report.changes[before..]
        .iter()
        .filter(|change| change.property == "position")
        .count();
    Ok(format!(
        "laid out to run {way}: {} moved",
        count(moved, "object", "objects")
    ))
}

/// `bend`: the points a line passes through.
/// `style`: some of an object's words, or all of them, given a style, the
/// rest of their styles kept.
pub(crate) fn step_style(
    edit: &mut Edit<'_>,
    object: &str,
    words: Option<&str>,
    styles: &[String],
) -> Result<String, Failure> {
    use diagrand_text::attributed::{
        CharacterAttributes, Color as TextColor, ColorSpace, without_trait,
    };
    let example = "diagrand style FILE '#3' --words Save bold color=#C00000";
    let id = match resolve(edit.canvas(), &[object.to_owned()])?.as_slice() {
        [id] => *id,
        _ => {
            return Err(Failure::new(format!(
                "{} names more than one object",
                crate::text::quote(object)
            ))
            .hint(example));
        }
    };
    let graphic = edit
        .canvas()
        .find(id)
        .cloned()
        .ok_or_else(|| Failure::new("no such object"))?;
    let Some(rtf) = graphic.as_shape().and_then(|shape| shape.text.rtf.clone()) else {
        return Err(Failure::new(format!("#{id} has no words")).hint(example));
    };
    let mut rich = rtf::read_attributed(&rtf).attributed;
    // Each style said, as a change to a run's attributes.
    type Change = Box<dyn Fn(&mut CharacterAttributes)>;
    let mut changes: Vec<Change> = Vec::new();
    // The alignment of the paragraphs the words are in, if one is said.
    let mut aligned = None;
    for style in styles {
        let (name, value) = style.split_once('=').unwrap_or((style.as_str(), ""));
        if name == "align" {
            use diagrand_text::attributed::Alignment;
            aligned = Some(match value {
                "left" => Alignment::Left,
                "center" => Alignment::Center,
                "right" => Alignment::Right,
                "justify" => Alignment::Justified,
                _ => {
                    return Err(Failure::new(format!(
                        "{} is not an alignment",
                        crate::text::quote(value)
                    ))
                    .hint("left, center, right or justify: align=right"));
                }
            });
            continue;
        }
        let change: Change = match (name, value) {
            ("bold", "") => Box::new(|a| a.bold = true),
            ("italic", "") => Box::new(|a| a.italic = true),
            ("underline", "") => Box::new(|a| a.underline = true),
            ("no-bold", "") => Box::new(|a| {
                a.bold = false;
                a.font = a.font.as_deref().map(|font| without_trait(font, "Bold"));
            }),
            ("no-italic", "") => Box::new(|a| {
                a.italic = false;
                a.font = a
                    .font
                    .as_deref()
                    .map(|font| without_trait(&without_trait(font, "Italic"), "Oblique"));
            }),
            ("no-underline", "") => Box::new(|a| a.underline = false),
            ("font", font) if !font.trim().is_empty() => {
                let font = font.trim().to_owned();
                Box::new(move |a| a.font = Some(font.clone()))
            }
            ("size", size) => {
                let size: f64 = size
                    .parse()
                    .ok()
                    .filter(|size: &f64| size.is_finite() && *size >= 1.0 && *size <= 2000.0)
                    .ok_or_else(|| {
                        Failure::new(format!("{} is not a size", crate::text::quote(size)))
                            .hint("a size is in points, from 1 to 2000: size=18")
                    })?;
                Box::new(move |a| a.size = Some(size))
            }
            ("color", color) => {
                let property = properties::find("text.color").expect("in the table");
                let Ok(properties::Value::Color([red, green, blue, alpha])) = property.parse(color)
                else {
                    return Err(Failure::new(format!(
                        "{} is not a color",
                        crate::text::quote(color)
                    ))
                    .hint("a color is #RRGGBB or #RRGGBBAA: color=#C00000"));
                };
                Box::new(move |a| {
                    a.color = Some(TextColor {
                        red,
                        green,
                        blue,
                        alpha,
                        space: ColorSpace::Srgb,
                    })
                })
            }
            _ => {
                return Err(
                    Failure::new(format!("{} is not a style", crate::text::quote(style))).hint(
                        "bold, italic, underline, no-bold, no-italic, no-underline, font=NAME, \
                     size=POINTS, color=#RRGGBB, align=left|center|right|justify",
                    ),
                );
            }
        };
        changes.push(change);
    }
    // Where: every place the words are, or all of it.
    let ranges: Vec<std::ops::Range<usize>> = match words {
        Some(words) if !words.is_empty() => rich
            .text
            .match_indices(words)
            .map(|(at, found)| at..at + found.len())
            .collect(),
        Some(_) => Vec::new(),
        None => {
            let all = 0..rich.text.len();
            vec![all]
        }
    };
    if ranges.is_empty() {
        return Err(Failure::new(format!(
            "the words of #{id} do not have {}",
            crate::text::quote(words.unwrap_or(""))
        ))
        .hint(format!("diagrand show FILE '#{id}' gives its words")));
    }
    for range in &ranges {
        rich.restyle(range.clone(), |attributes| {
            for change in &changes {
                change(attributes);
            }
        });
        if let Some(alignment) = aligned {
            rich.restyle_paragraphs(range.clone(), |paragraph| paragraph.alignment = alignment);
        }
    }
    edit.apply(&Command::SetRichText {
        canvas: edit.canvas,
        graphic: id,
        text: rich,
    })?;
    Ok(format!(
        "styled {} of #{id}",
        match words {
            Some(_) => count(ranges.len(), "place", "places"),
            None => "all the words".to_owned(),
        }
    ))
}

pub(crate) fn step_bend(
    edit: &mut Edit<'_>,
    line: &str,
    via: &[String],
    straight: bool,
) -> Result<String, Failure> {
    let example = "diagrand bend FILE '#9' --via 300,190, or --straight to take its points away";
    let via = places(via)?;
    if straight != via.is_empty() {
        return Err(Failure::new(if straight {
            "--straight takes a line's points away, and --via gives it some: choose one"
        } else {
            "say where the line is to pass, or that it is to run straight"
        })
        .hint(example));
    }
    let ids = resolve(edit.canvas(), &[line.to_owned()])?;
    let [id] = ids[..] else {
        return Err(Failure::new(format!(
            "{} names more than one object",
            crate::text::quote(line)
        ))
        .hint("one line is bent at a time"));
    };
    edit.on_bad_value =
        "diagrand describe FILE line lists the lines; a line's label is not bent, its line is";
    edit.apply(&Command::SetLineVia {
        canvas: edit.canvas,
        line: id,
        via: via.clone(),
    })?;
    Ok(match via.len() {
        0 => "made 1 line straight".to_owned(),
        points => format!("bent 1 line by way of {}", count(points, "point", "points")),
    })
}

/// `reverse`: lines made to run the other way.
pub(crate) fn step_reverse(edit: &mut Edit<'_>, lines: &[String]) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), lines)?;
    edit.on_bad_value = "diagrand describe FILE line lists the lines";
    edit.apply(&Command::ReverseLines {
        canvas: edit.canvas,
        lines: ids.clone(),
    })?;
    Ok(format!("reversed {}", count(ids.len(), "line", "lines")))
}

/// `image --natural-size`: shapes made the size of their pictures.
pub(crate) fn step_natural_size(
    edit: &mut Edit<'_>,
    objects: &[String],
) -> Result<String, Failure> {
    use diagrand_render::Images as _;
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "diagrand describe FILE lists the shapes";
    let mut sized = Vec::new();
    {
        let document = edit.session.document();
        let mut images = diagrand_render::DocumentImages::with_added(
            &edit.original.resources,
            &document.added_images,
        );
        for id in &ids {
            let Some(shape) = edit.canvas().find(*id).and_then(Graphic::as_shape) else {
                continue;
            };
            let Some(size) = shape
                .image
                .and_then(|image| images.image(image))
                .map(|bitmap| bitmap.natural_size())
                .filter(|size| size.width > 0.0 && size.height > 0.0)
            else {
                continue;
            };
            // About its middle, as `same-size` does.
            let middle = shape.bounds.center();
            sized.push((
                *id,
                diagrand_model::Rect::new(
                    middle.x - size.width / 2.0,
                    middle.y - size.height / 2.0,
                    size.width,
                    size.height,
                ),
            ));
        }
    }
    if sized.is_empty() {
        return Err(Failure::new("none of them has a picture that can be read")
            .hint("diagrand image FILE @logo --picture logo.png gives one"));
    }
    for (id, bounds) in &sized {
        edit.apply(&Command::SetBounds {
            canvas: edit.canvas,
            graphic: *id,
            bounds: *bounds,
        })?;
    }
    Ok(format!(
        "made {} the size of {}",
        count(sized.len(), "shape", "shapes"),
        if sized.len() == 1 {
            "its picture"
        } else {
            "their pictures"
        }
    ))
}

/// `flip`: objects turned over, a group as a whole.
pub(crate) fn step_flip(
    edit: &mut Edit<'_>,
    objects: &[String],
    across: bool,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "diagrand flip FILE '#12' --vertically";
    edit.apply(&Command::Flip {
        canvas: edit.canvas,
        graphics: ids.clone(),
        across,
    })?;
    Ok(format!(
        "turned {} over {}",
        count(ids.len(), "object", "objects"),
        if across {
            "left to right"
        } else {
            "top to bottom"
        }
    ))
}

/// `image`: shapes filled with a picture read from a file, or their
/// pictures taken away.
pub(crate) fn step_image(
    edit: &mut Edit<'_>,
    objects: &[String],
    picture: Option<&std::path::Path>,
    remove: bool,
) -> Result<String, Failure> {
    let example = "diagrand image FILE @logo --picture logo.png, or --remove";
    if remove == picture.is_some() {
        return Err(Failure::new(if remove {
            "--remove takes pictures away, and --picture gives one: choose one"
        } else {
            "say what picture, with --picture, or --remove"
        })
        .hint(example));
    }
    let image = picture.map(read_picture).transpose()?;
    let ids = resolve(edit.canvas(), objects)?;
    edit.on_bad_value = "diagrand describe FILE lists the shapes";
    edit.apply(&Command::SetImage {
        canvas: edit.canvas,
        graphics: ids.clone(),
        image,
    })?;
    let shapes = count(ids.len(), "shape", "shapes");
    Ok(if remove {
        format!("took the pictures from {shapes}")
    } else {
        format!("filled {shapes} with a picture")
    })
}

/// A picture read from a file and checked: no larger than a photograph of
/// a good many megapixels, a kind a document holds, and one that draws.
fn read_picture(path: &std::path::Path) -> Result<diagrand_engine::session::NewImage, Failure> {
    /// The largest picture read.
    const MOST: u64 = 64 << 20;
    let shown = crate::text::quote(&path.display().to_string());
    let size = std::fs::metadata(path)
        .map_err(|error| Failure::new(format!("cannot read {shown}: {error}")))?
        .len();
    if size > MOST {
        return Err(Failure::new(format!(
            "{shown} is larger than a picture is let be ({} MB)",
            MOST >> 20
        )));
    }
    let bytes = std::fs::read(path)
        .map_err(|error| Failure::new(format!("cannot read {shown}: {error}")))?;
    let kind = diagrand_render::picture_kind(&bytes).ok_or_else(|| {
        Failure::new(format!("{shown} is not a picture"))
            .hint("a picture is a PNG, JPEG, TIFF or PDF file")
    })?;
    diagrand_render::Bitmap::decode(&bytes)
        .map_err(|error| Failure::new(format!("{shown} cannot be drawn: {error}")))?;
    Ok(diagrand_engine::session::NewImage {
        extension: kind.to_owned(),
        bytes: std::sync::Arc::new(bytes),
    })
}

/// `delete`: objects, with the lines attached to them unless those are to
/// be kept, and the labels of every line that goes.
pub(crate) fn step_delete(
    edit: &mut Edit<'_>,
    objects: &[String],
    keep_lines: bool,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    edit.apply(&Command::Delete {
        canvas: edit.canvas,
        graphics: ids,
        keep_lines,
    })?;
    let removed = edit
        .report
        .changes
        .iter()
        .filter(|change| change.property == "removed")
        .count();
    let summary = format!("deleted {}", count(removed, "object", "objects"));
    Ok(summary)
}

/// Opens a document, carries out one step on it, says what changed and
/// writes it.
pub(crate) fn run(
    target: &Target<'_>,
    out: &mut String,
    step: impl FnOnce(&mut Edit<'_>) -> Result<String, Failure>,
) -> Result<(), Failure> {
    let mut edit = Edit::open(target)?;
    let summary = step(&mut edit)?;
    edit.finish(&summary, out)
}

/// Splits a line of a script into words, as a shell would: at spaces, but
/// not inside quotes. Inside double quotes a backslash makes the next
/// character plain, and `\n` and `\t` are a new line and a tab, so that
/// text of several lines can be written on one.
pub(crate) fn words(line: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        match character {
            '\'' => {
                started = true;
                loop {
                    match characters.next() {
                        Some('\'') => break,
                        Some(inside) => word.push(inside),
                        None => return Err("a ' is not closed".to_owned()),
                    }
                }
            }
            '"' => {
                started = true;
                loop {
                    match characters.next() {
                        Some('"') => break,
                        Some('\\') => match characters.next() {
                            Some('n') => word.push('\n'),
                            Some('t') => word.push('\t'),
                            Some(escaped) => word.push(escaped),
                            None => return Err("a \" is not closed".to_owned()),
                        },
                        Some(inside) => word.push(inside),
                        None => return Err("a \" is not closed".to_owned()),
                    }
                }
            }
            '\\' => {
                started = true;
                match characters.next() {
                    Some(escaped) => word.push(escaped),
                    None => return Err("a \\ at the end of the line escapes nothing".to_owned()),
                }
            }
            space if space.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut word));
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
        words.push(word);
    }
    Ok(words)
}

/// Where `layer move` is told to put a layer.
pub(crate) struct LayerPlace<'a> {
    pub to: Option<usize>,
    pub front: bool,
    pub back: bool,
    /// Another canvas to move the layer to, or with `copy` to copy it to.
    pub to_canvas: Option<&'a str>,
    pub copy: bool,
}

/// The layer of a canvas that a word names: by its number, 1 being the one
/// in front, or by its name. Returns its place, counting from 0.
pub(crate) fn layer_named(canvas: &Canvas, word: &str) -> Result<usize, Failure> {
    let listing = || {
        let names: Vec<String> = canvas
            .layers
            .iter()
            .enumerate()
            .map(|(index, layer)| format!("{} {}", index + 1, quote(&layer.name)))
            .collect();
        format!("the layers, from the front, are: {}", names.join(", "))
    };
    let named: Vec<usize> = canvas
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.name == word)
        .map(|(index, _)| index)
        .collect();
    match named.as_slice() {
        [one] => return Ok(*one),
        [] => {}
        _ => {
            return Err(
                Failure::new(format!("{} layers are called {}", named.len(), quote(word)))
                    .hint(format!("name it by its number; {}", listing())),
            );
        }
    }
    match word.parse::<usize>() {
        Ok(number) if (1..=canvas.layers.len()).contains(&number) => Ok(number - 1),
        _ => Err(Failure::new(format!("there is no layer {}", quote(word))).hint(listing())),
    }
}

/// A layer as a report names it: its number and its name.
fn layer_called(canvas: &Canvas, layer: usize) -> String {
    let name = canvas
        .layers
        .get(layer)
        .map_or_else(String::new, |layer| quote(&layer.name));
    format!("layer {} {name}", layer + 1)
}

/// `layer`: add, delete, rename, show, hide, lock, unlock, activate, move.
pub(crate) fn step_layer(
    edit: &mut Edit<'_>,
    action: LayerAction,
    words: &[String],
    place: &LayerPlace<'_>,
) -> Result<String, Failure> {
    let canvas = edit.canvas;
    edit.on_bad_value = "diagrand describe FILE lists the layers of each canvas";
    let usage = |what: &str, example: &str| {
        Failure::new(what.to_owned()).hint(format!("diagrand layer FILE {example}"))
    };
    if action != LayerAction::Move
        && (place.to.is_some() || place.front || place.back || place.to_canvas.is_some())
    {
        return Err(usage(
            "--to, --front, --back and --to-canvas say where to move a layer",
            "move Notes --back",
        ));
    }
    if action == LayerAction::Add {
        let name = match words {
            [] => None,
            [name] => Some(name.clone()),
            _ => {
                return Err(usage(
                    "a new layer is given one name",
                    "add \"Field notes\"",
                ));
            }
        };
        edit.apply(&Command::AddLayer { canvas, name })?;
        return Ok(format!("added {} in front", layer_called(edit.canvas(), 0)));
    }
    let Some(first) = words.first() else {
        return Err(usage("say which layer", "hide 2"));
    };
    // How many words there are is looked at before what they name: of
    // `hide Field notes`, the fault is the missing quotes, not that no
    // layer is called Field.
    let rest = &words[1..];
    if action != LayerAction::Rename && !rest.is_empty() {
        return Err(usage(
            "one layer at a time; a name of several words goes in quotes",
            "hide \"Field notes\"",
        ));
    }
    let layer = layer_named(edit.canvas(), first)?;
    let called = layer_called(edit.canvas(), layer);
    if action == LayerAction::Rename {
        let [name] = rest else {
            return Err(usage(
                "say which layer, and what it is to be called",
                "rename 2 Background",
            ));
        };
        edit.apply(&Command::SetLayer {
            canvas,
            layer,
            to: LayerSetting::Name(name.clone()),
        })?;
        return Ok(format!("renamed {called}"));
    }
    let set = |to: LayerSetting| Command::SetLayer { canvas, layer, to };
    let (command, did) = match action {
        LayerAction::Delete => {
            let mut on_it = 0;
            for graphic in &edit.canvas().layers[layer].graphics {
                graphic.walk(0, &mut |_, _| on_it += 1);
            }
            (
                Command::DeleteLayer { canvas, layer },
                format!(
                    "deleted {called} and {} on it",
                    count(on_it, "object", "objects")
                ),
            )
        }
        LayerAction::Show => (set(LayerSetting::Visible(true)), format!("showed {called}")),
        LayerAction::Hide => (set(LayerSetting::Visible(false)), format!("hid {called}")),
        LayerAction::Lock => (set(LayerSetting::Locked(true)), format!("locked {called}")),
        LayerAction::Print => (
            set(LayerSetting::Prints(true)),
            format!("marked {called} to be printed"),
        ),
        LayerAction::NoPrint => (
            set(LayerSetting::Prints(false)),
            format!("marked {called} not to be printed"),
        ),
        LayerAction::Unlock => (
            set(LayerSetting::Locked(false)),
            format!("unlocked {called}"),
        ),
        LayerAction::Activate => (
            set(LayerSetting::Active),
            format!("new objects now go on {called}"),
        ),
        LayerAction::Move if place.to_canvas.is_some() => {
            if place.to.is_some() || place.front || place.back {
                return Err(usage(
                    "a layer goes to the front of another canvas's layers; --to, --front and \
                     --back are for a place on its own",
                    "move Notes --to-canvas 2",
                ));
            }
            let to = choose_canvas(edit.session.document(), place.to_canvas)?;
            let verb = if place.copy { "copied" } else { "moved" };
            (
                Command::LayerToCanvas {
                    canvas,
                    layer,
                    to,
                    keep: place.copy,
                },
                format!("{verb} {called} to canvas {}, in front", to + 1),
            )
        }
        LayerAction::Move => {
            let last = edit.canvas().layers.len() - 1;
            let to = match (place.to, place.front, place.back) {
                (Some(to), false, false) if to >= 1 => (to - 1).min(last),
                (None, true, false) => 0,
                (None, false, true) => last,
                _ => {
                    return Err(usage(
                        "say where to move it: one of --to, --front and --back",
                        "move Notes --to 2",
                    ));
                }
            };
            (
                Command::MoveLayer { canvas, layer, to },
                format!("moved {called} to place {} from the front", to + 1),
            )
        }
        LayerAction::Add | LayerAction::Rename => unreachable!("dealt with above"),
    };
    edit.apply(&command)?;
    Ok(did)
}

/// `relayer`: objects to another layer of their canvas.
pub(crate) fn step_relayer(
    edit: &mut Edit<'_>,
    objects: &[String],
    to: &str,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    let layer = layer_named(edit.canvas(), to)?;
    edit.on_bad_value = "name objects that stand on a layer themselves, not ones inside a group";
    edit.apply(&Command::Relayer {
        canvas: edit.canvas,
        graphics: ids.clone(),
        layer,
    })?;
    Ok(format!(
        "moved {} to {}",
        count(ids.len(), "object", "objects"),
        layer_called(edit.canvas(), layer)
    ))
}

/// `relayer --in-front-of` or `--back`: objects to another place among
/// what is on a layer.
pub(crate) fn step_restack(
    edit: &mut Edit<'_>,
    objects: &[String],
    to: &str,
    in_front_of: Option<&str>,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    let layer = layer_named(edit.canvas(), to)?;
    let anchor = match in_front_of {
        Some(object) => {
            let found = resolve(edit.canvas(), &[object.to_owned()])?;
            match found.as_slice() {
                [one] => Some(*one),
                _ => {
                    return Err(Failure::new("--in-front-of names one object")
                        .hint("diagrand relayer FILE @start --to Flow --in-front-of @check"));
                }
            }
        }
        None => None,
    };
    edit.on_bad_value =
        "name objects that stand on a layer themselves, and one on that layer to go in front of";
    edit.apply(&Command::Restack {
        canvas: edit.canvas,
        graphics: ids.clone(),
        layer,
        in_front_of: anchor,
    })?;
    let place = match anchor {
        Some(anchor) => format!("just in front of #{anchor}"),
        None => "behind everything".to_owned(),
    };
    Ok(format!(
        "put {} {place} on {}",
        count(ids.len(), "object", "objects"),
        layer_called(edit.canvas(), layer)
    ))
}

/// `relayer --to-canvas`: objects to another canvas.
pub(crate) fn step_to_canvas(
    edit: &mut Edit<'_>,
    objects: &[String],
    canvas: &str,
) -> Result<String, Failure> {
    let ids = resolve(edit.canvas(), objects)?;
    let to = choose_canvas(edit.session.document(), Some(canvas))?;
    edit.on_bad_value = "name objects on the canvas worked on, and another canvas whose layer in hand is not locked";
    edit.apply(&Command::MoveToCanvas {
        canvas: edit.canvas,
        graphics: ids.clone(),
        to,
    })?;
    Ok(format!(
        "moved {} to canvas {}",
        count(ids.len(), "object", "objects"),
        to + 1
    ))
}

/// What `canvas` is told besides its words: for background, besides its
/// color; for guides, where they are.
pub(crate) struct Background<'a> {
    pub picture: Option<&'a std::path::Path>,
    pub no_picture: bool,
    pub fit: Option<crate::Fit>,
    pub upright: Option<&'a str>,
    pub level: Option<&'a str>,
}

impl Background<'_> {
    fn says_anything(&self) -> bool {
        self.picture.is_some() || self.no_picture || self.fit.is_some()
    }
}

/// Where `end` puts an end of a line.
pub(crate) enum EndAt<'a> {
    /// On an object, and on a magnet of it if one is given.
    On(&'a str, Option<i64>),
    /// At a place, as X,Y.
    At(&'a str),
}

/// `end`: an end of a line put on an object, attached, or at a place.
pub(crate) fn step_end(
    edit: &mut Edit<'_>,
    line: &str,
    head: bool,
    at: EndAt<'_>,
) -> Result<String, Failure> {
    use diagrand_engine::session::EndPlace;
    let ids = resolve(edit.canvas(), &[line.to_owned()])?;
    let [id] = ids[..] else {
        return Err(Failure::new(format!(
            "{} names more than one object",
            crate::text::quote(line)
        ))
        .hint("one line's end at a time"));
    };
    let (to, said) = match at {
        EndAt::On(object, magnet) => {
            let on = resolve(edit.canvas(), &[object.to_owned()])?;
            let [on] = on[..] else {
                return Err(Failure::new(format!(
                    "{} names more than one object",
                    crate::text::quote(object)
                ))
                .hint("an end goes on one object"));
            };
            match magnet {
                Some(magnet) => (
                    EndPlace::Magnet(on, magnet),
                    format!("on #{on}, its magnet {magnet}"),
                ),
                None => (EndPlace::On(on), format!("on #{on}")),
            }
        }
        EndAt::At(place) => {
            let points = places(&[place.to_owned()])?;
            let [point] = points[..] else {
                return Err(Failure::new("an end goes at one place, X,Y")
                    .hint("diagrand end FILE '#7' --tail --at 40,60"));
            };
            let said = format!("at ({}, {}), attached to nothing", point.x, point.y);
            (EndPlace::Free(point), said)
        }
    };
    edit.on_bad_value = "diagrand describe FILE line lists the lines and what their ends are on";
    edit.apply(&Command::SetLineEnd {
        canvas: edit.canvas,
        line: id,
        head,
        to,
    })?;
    let end = if head { "head" } else { "tail" };
    Ok(format!("put the {end} of #{id} {said}"))
}

/// `document`: the brand a document was made in, or its Document Data.
pub(crate) fn step_document(
    edit: &mut Edit<'_>,
    action: crate::DocumentAction,
    words: &[String],
) -> Result<String, Failure> {
    match (action, words) {
        (crate::DocumentAction::Brand, [name]) => {
            let brand = if name == "none" {
                None
            } else {
                Some(crate::discover::load_brand(name)?.name)
            };
            let said = match &brand {
                Some(brand) => format!("the document was made in {}", quote(brand)),
                None => "the document names no brand".to_owned(),
            };
            edit.apply(&Command::SetBrand { brand })?;
            Ok(said)
        }
        (crate::DocumentAction::Brand, _) => {
            Err(Failure::new("say which brand, or none").hint("diagrand document FILE brand Dark"))
        }
        (crate::DocumentAction::Data, [field, said]) => {
            let fields: Vec<String> = diagrand_model::DOCUMENT_DATA
                .iter()
                .map(|(name, _, _)| name.to_lowercase())
                .collect();
            let Some((name, key, _)) = diagrand_model::DOCUMENT_DATA
                .iter()
                .find(|(name, _, _)| name.eq_ignore_ascii_case(field))
            else {
                return Err(
                    Failure::new(format!("{} is not said of a document", quote(field)))
                        .hint(format!("say one of: {}", fields.join(", "))),
                );
            };
            edit.apply(&Command::SetDocumentData {
                key: (*key).to_owned(),
                words: said.clone(),
            })?;
            Ok(if said.trim().is_empty() {
                format!("took the document's {} away", name.to_lowercase())
            } else {
                format!("said the document's {}", name.to_lowercase())
            })
        }
        (crate::DocumentAction::Data, _) => Err(Failure::new(
            "say the field, and what it says in one argument",
        )
        .hint("diagrand document FILE data subject \"The order flow\"")),
    }
}

/// `canvas`: add, delete, rename, size, grid, move, scale, note, background.
pub(crate) fn step_canvas(
    edit: &mut Edit<'_>,
    action: CanvasAction,
    words: &[String],
    like: Option<&str>,
    background: &Background<'_>,
) -> Result<String, Failure> {
    edit.on_bad_value = "diagrand info FILE lists the canvases";
    let usage = |what: &str, example: &str| {
        Failure::new(what.to_owned()).hint(format!("diagrand canvas FILE {example}"))
    };
    let titled = |edit: &Edit<'_>, canvas: usize| {
        let title = edit
            .session
            .document()
            .canvases
            .get(canvas)
            .map_or_else(String::new, |canvas| quote(&canvas.name));
        format!("canvas {} {title}", canvas + 1)
    };
    if action != CanvasAction::Add && like.is_some() {
        return Err(usage(
            "--like says what a new canvas is to be like",
            "add Appendix --like 1",
        ));
    }
    if action != CanvasAction::Guides
        && (background.upright.is_some() || background.level.is_some())
    {
        return Err(usage(
            "--upright and --level say where a canvas's guides are",
            "guides 1 --upright 100,400 --level 50",
        ));
    }
    if action != CanvasAction::Background && background.says_anything() {
        return Err(usage(
            "--picture, --no-picture and --fit are for a canvas's background",
            "background 1 --picture map.png --fit natural",
        ));
    }
    match (action, words) {
        (CanvasAction::Guides, [which])
            if background.upright.is_some() || background.level.is_some() =>
        {
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let called = titled(edit, canvas);
            let list = |words: Option<&str>, now: &[f64]| -> Result<Vec<f64>, Failure> {
                let Some(words) = words else {
                    return Ok(now.to_vec());
                };
                words
                    .split(',')
                    .map(str::trim)
                    .filter(|word| !word.is_empty())
                    .map(|word| {
                        word.parse::<f64>()
                            .ok()
                            .filter(|at| at.is_finite() && at.abs() < 1e7)
                            .ok_or_else(|| {
                                usage(
                                    &format!("{} is not a place on the canvas", quote(word)),
                                    "guides 1 --upright 100,400 --level 50",
                                )
                            })
                    })
                    .collect()
            };
            let on = &edit.session.document().canvases[canvas];
            let vertical = list(background.upright, &on.vertical_guides)?;
            let horizontal = list(background.level, &on.horizontal_guides)?;
            let said = format!(
                "{called} has {} upright and {} level",
                count(vertical.len(), "guide", "guides"),
                horizontal.len()
            );
            edit.apply(&Command::SetGuides {
                canvas,
                vertical,
                horizontal,
            })?;
            Ok(said)
        }
        (CanvasAction::Guides, _) => Err(usage(
            "say which canvas, and where its guides are with --upright and --level",
            "guides 1 --upright 100,400 --level 50",
        )),
        (CanvasAction::Background, [which, rest @ ..])
            if rest.len() <= 1 && (!rest.is_empty() || background.says_anything()) =>
        {
            use diagrand_engine::session::CanvasSetting;
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let called = titled(edit, canvas);
            let mut did = Vec::new();
            if let [color] = rest {
                let rgb = if color == "brand" {
                    let named = edit
                        .session
                        .document()
                        .brand()
                        .unwrap_or("Light")
                        .to_owned();
                    let brand = crate::discover::load_brand(&named)?;
                    brand.background.unwrap_or([255, 255, 255])
                } else {
                    let property =
                        diagrand_engine::properties::find("fill.color").expect("a property");
                    match property.parse(color) {
                        Ok(diagrand_engine::properties::Value::Color(parts)) => {
                            let [red, green, blue, _] =
                                parts.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
                            [red, green, blue]
                        }
                        _ => {
                            return Err(usage(
                                &format!("{} is no color: #RRGGBB, or brand", quote(color)),
                                "background 1 #1E1E1E",
                            ));
                        }
                    }
                };
                edit.apply(&Command::SetCanvas {
                    canvas,
                    to: CanvasSetting::Background(rgb),
                })?;
                let [red, green, blue] = rgb;
                did.push(format!("colored {called} #{red:02X}{green:02X}{blue:02X}"));
            }
            if let Some(path) = background.picture {
                let image = read_picture(path)?;
                edit.apply(&Command::SetCanvasImage {
                    canvas,
                    image: Some(image),
                })?;
                did.push(format!("gave {called} a picture behind everything"));
            }
            if background.no_picture {
                edit.apply(&Command::SetCanvasImage {
                    canvas,
                    image: None,
                })?;
                did.push(format!("took the picture from {called}"));
            }
            if let Some(fit) = background.fit {
                let sizing = match fit {
                    crate::Fit::Stretch => diagrand_model::ImageSizing::Stretched,
                    crate::Fit::Tile => diagrand_model::ImageSizing::Tiled,
                    crate::Fit::Natural => diagrand_model::ImageSizing::Manual,
                };
                edit.apply(&Command::SetCanvas {
                    canvas,
                    to: CanvasSetting::BackgroundSizing(sizing),
                })?;
                let how = match fit {
                    crate::Fit::Stretch => "stretched over it",
                    crate::Fit::Tile => "tiled",
                    crate::Fit::Natural => "at its own size",
                };
                did.push(format!("the picture of {called} is {how}"));
            }
            Ok(did.join("; "))
        }
        (CanvasAction::Background, _) => Err(usage(
            "say which canvas, and its color, or --picture, --no-picture or --fit",
            "background 1 #1E1E1E",
        )),
        (CanvasAction::Add, [] | [_]) => {
            // A new canvas is like the one being worked on, unless told
            // to be like another: one like nothing has no size or grid.
            let like = match like {
                Some(like) => choose_canvas(edit.session.document(), Some(like))?,
                None => edit.canvas,
            };
            edit.apply(&Command::AddCanvas {
                name: words.first().cloned(),
                like: Some(like),
            })?;
            let made = edit.session.document().canvases.len() - 1;
            Ok(format!("added {}", titled(edit, made)))
        }
        (CanvasAction::Add, _) => Err(usage("a new canvas is given one title", "add \"Page two\"")),
        (CanvasAction::Delete, [which]) => {
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let called = titled(edit, canvas);
            let mut on_it = 0;
            edit.session.document().canvases[canvas].walk(|_, _| on_it += 1);
            edit.apply(&Command::DeleteCanvas { canvas })?;
            // The canvas the rest of a script works on is the one it was,
            // if that is still there.
            match canvas.cmp(&edit.canvas) {
                std::cmp::Ordering::Less => edit.canvas -= 1,
                std::cmp::Ordering::Equal => edit.was = None,
                std::cmp::Ordering::Greater => {}
            }
            edit.canvas = edit.canvas.min(edit.session.document().canvases.len() - 1);
            Ok(format!(
                "deleted {called} and {} on it",
                count(on_it, "object", "objects")
            ))
        }
        (CanvasAction::Delete, _) => Err(usage("say which canvas", "delete 2")),
        (CanvasAction::Rename, [which, name]) => {
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let called = titled(edit, canvas);
            edit.apply(&Command::RenameCanvas {
                canvas,
                name: name.clone(),
            })?;
            Ok(format!("renamed {called}"))
        }
        (CanvasAction::Rename, _) => Err(usage(
            "say which canvas, and what it is to be called",
            "rename 1 Overview",
        )),
        (CanvasAction::Size, [which, rest @ ..]) => {
            use diagrand_engine::session::CanvasSetting;
            use diagrand_model::CanvasSizing;
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let called = titled(edit, canvas);
            let settings = match rest {
                [word] if word == "fit" => vec![CanvasSetting::Sizing(CanvasSizing::Flexible)],
                [word] if word == "infinite" => {
                    vec![CanvasSetting::Sizing(CanvasSizing::Infinite)]
                }
                [width, height] => {
                    let side = |text: &str| {
                        text.parse::<f64>()
                            .ok()
                            .filter(|side| side.is_finite() && *side > 0.0)
                            .ok_or_else(|| {
                                usage(&format!("{} is not a size", quote(text)), "size 1 1000 760")
                            })
                    };
                    vec![
                        CanvasSetting::Sizing(CanvasSizing::Fixed),
                        CanvasSetting::Width(side(width)?),
                        CanvasSetting::Height(side(height)?),
                    ]
                }
                _ => {
                    return Err(usage(
                        "say the width and height in points, or fit, or infinite",
                        "size 1 1000 760",
                    ));
                }
            };
            for to in settings {
                edit.apply(&Command::SetCanvas { canvas, to })?;
            }
            Ok(format!("sized {called}"))
        }
        (CanvasAction::Move, [which, place]) => {
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let count = edit.session.document().canvases.len();
            let to = place
                .parse::<usize>()
                .ok()
                .filter(|to| (1..=count).contains(to))
                .ok_or_else(|| {
                    usage(
                        &format!("a canvas goes to a position from 1 to {count}"),
                        "move 3 1",
                    )
                })?
                - 1;
            let called = titled(edit, canvas);
            edit.apply(&Command::MoveCanvas { from: canvas, to })?;
            // The canvas the rest of a script works on is the one it was.
            if edit.canvas == canvas {
                edit.canvas = to;
            } else if canvas < edit.canvas && to >= edit.canvas {
                edit.canvas -= 1;
            } else if canvas > edit.canvas && to <= edit.canvas {
                edit.canvas += 1;
            }
            Ok(format!("moved {called} to position {}", to + 1))
        }
        (CanvasAction::Scale, [which, words @ ..]) if !words.is_empty() => {
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let called = titled(edit, canvas);
            let words = words.join(" ");
            let scale = diagrand_model::Scale::parse(&words).ok_or_else(|| {
                usage(
                    &format!(
                        "{} is no scale: so much of one unit is so much of another",
                        quote(&words)
                    ),
                    "scale 1 \"1 in = 1 ft\"",
                )
            })?;
            edit.apply(&Command::SetCanvas {
                canvas,
                to: diagrand_engine::session::CanvasSetting::Scale(scale),
            })?;
            Ok(format!("{called} is measured as {}", scale.words()))
        }
        (CanvasAction::Note, [which, words]) => {
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let called = titled(edit, canvas);
            edit.apply(&Command::SetCanvasNote {
                canvas,
                note: Some(words.clone()),
            })?;
            Ok(if words.trim().is_empty() {
                format!("took the note from {called}")
            } else {
                format!("gave {called} a note")
            })
        }
        (CanvasAction::Note, _) => Err(usage(
            "say which canvas, and its note in one argument",
            "note 1 \"Drawn for the review\"",
        )),
        (CanvasAction::Scale, _) => Err(usage(
            "say which canvas, and its scale",
            "scale 1 \"1 in = 1 ft\"",
        )),
        (CanvasAction::Move, _) => Err(usage(
            "say which canvas, and the position it is to have",
            "move 3 1",
        )),
        (CanvasAction::Grid, [which, rest @ ..]) if !rest.is_empty() => {
            use diagrand_engine::session::CanvasSetting;
            let canvas = choose_canvas(edit.session.document(), Some(which))?;
            let called = titled(edit, canvas);
            let mut settings = Vec::new();
            for word in rest {
                settings.push(match word.as_str() {
                    "snap" => CanvasSetting::GridSnaps(true),
                    "no-snap" => CanvasSetting::GridSnaps(false),
                    "show" => CanvasSetting::GridShows(true),
                    "hide" => CanvasSetting::GridShows(false),
                    spacing => match spacing.parse::<f64>() {
                        Ok(points) if points.is_finite() && points > 0.0 => {
                            CanvasSetting::GridSpacing(points)
                        }
                        _ => {
                            return Err(usage(
                                &format!(
                                    "{} is not a spacing, snap, no-snap, show or hide",
                                    quote(word)
                                ),
                                "grid 1 10 snap show",
                            ));
                        }
                    },
                });
            }
            for to in settings {
                edit.apply(&Command::SetCanvas { canvas, to })?;
            }
            Ok(format!("set the grid of {called}"))
        }
        (CanvasAction::Size | CanvasAction::Grid, _) => Err(usage(
            "say which canvas, and what it is to be",
            "grid 1 10 snap show",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn a_line_is_split_as_a_shell_would_split_it() {
        let split = |line: &str| words(line).unwrap();
        assert_eq!(split("move @a --by 10,0"), ["move", "@a", "--by", "10,0"]);
        assert_eq!(
            split("  set   '#3'  text=\"Two words\"  "),
            ["set", "#3", "text=Two words"]
        );
        assert_eq!(
            split(r#"add shape --text "Line one\nLine \"two\"" --name 'it''s'"#),
            [
                "add",
                "shape",
                "--text",
                "Line one\nLine \"two\"",
                "--name",
                "its"
            ]
        );
        assert_eq!(split(r"set @a name=a\ b"), ["set", "@a", "name=a b"]);
        assert_eq!(split("set @a text=''"), ["set", "@a", "text="]);
        assert_eq!(split(""), Vec::<String>::new());
        assert_eq!(split("   "), Vec::<String>::new());
        assert!(words("set @a text='open").is_err());
        assert!(words("set @a text=\"open").is_err());
        assert!(words("set @a text=\\").is_err());
    }
}
