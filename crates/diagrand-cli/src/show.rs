//! `show`: everything about one object, and `styles`: the objects of a
//! canvas sorted by how they are drawn.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_engine::properties::PROPERTIES;
use diagrand_engine::styles::{Sort, styles};
use diagrand_geom::{Frame, magnet_point};
use diagrand_model::{Canvas, Graphic};
use diagrand_text::rtf;

use crate::describe::{one_line, reference, shown};
use crate::edit::resolve;
use crate::text::{count, number, quote};
use crate::{Failure, canvas_heading, choose_canvas, display_name, open_document};

/// The most graphics of one style that are named.
const NAMED: usize = 10;

/// Where a graphic is: the layer it is on and, if it is in groups, those,
/// the innermost first.
fn whereabouts(canvas: &Canvas, id: i64) -> Option<(usize, Vec<&Graphic>)> {
    fn within<'a>(graphic: &'a Graphic, id: i64, groups: &mut Vec<&'a Graphic>) -> bool {
        if graphic.id == id {
            return true;
        }
        if graphic
            .members()
            .iter()
            .any(|member| within(member, id, groups))
        {
            groups.push(graphic);
            return true;
        }
        false
    }
    canvas.layers.iter().enumerate().find_map(|(index, layer)| {
        let mut groups = Vec::new();
        layer
            .graphics
            .iter()
            .any(|graphic| within(graphic, id, &mut groups))
            .then_some((index, groups))
    })
}

fn point(x: f64, y: f64) -> String {
    format!("({},{})", number(x), number(y))
}

fn write_object(canvas: &Canvas, graphic: &Graphic, out: &mut String) -> Result<(), Failure> {
    writeln!(out, "{}", one_line(graphic))?;
    if let Some((index, groups)) = whereabouts(canvas, graphic.id) {
        let layer = &canvas.layers[index];
        let mut place = String::new();
        for group in groups {
            write!(place, "in {}, ", reference(group))?;
        }
        writeln!(
            out,
            "  where           {place}on layer {} {} ({}, {})",
            index + 1,
            quote(&layer.name),
            if layer.visible { "visible" } else { "hidden" },
            if layer.locked { "locked" } else { "unlocked" },
        )?;
    }
    // Every property it has, each as `set` would take it back, and text
    // in full.
    for property in PROPERTIES {
        if let Some(value) = property.read(graphic) {
            writeln!(
                out,
                "  {:<15} {}",
                property.name,
                shown(property.name, &value, 0)
            )?;
        }
    }
    if let Some(line) = graphic.as_line() {
        let points: Vec<String> = line.points.iter().map(|at| point(at.x, at.y)).collect();
        writeln!(out, "  points          {}", points.join(" "))?;
    } else if !graphic.magnets.is_empty() {
        // Where a line that names a magnet meets it.
        let places: Vec<String> = match Frame::of(graphic) {
            Some(frame) => graphic
                .magnets
                .iter()
                .enumerate()
                .map(|(index, magnet)| {
                    let at = magnet_point(&frame, *magnet);
                    format!("{} {}", index + 1, point(at.x, at.y))
                })
                .collect(),
            None => Vec::new(),
        };
        writeln!(out, "  magnets         {}", places.join(" · "))?;
    }
    if !graphic.members().is_empty() {
        writeln!(out, "  members         back to front")?;
        for member in graphic.members() {
            writeln!(out, "    {}", one_line(member))?;
        }
    }
    if let Some(notes) = &graphic.notes {
        let plain = rtf::plain_text(notes);
        if !plain.is_empty() {
            writeln!(out, "  note            {}", quote(&plain))?;
        }
    }
    Ok(())
}

pub(crate) fn run(
    file: &Path,
    objects: &[String],
    canvas: Option<&str>,
    out: &mut String,
) -> Result<(), Failure> {
    let (_, loaded) = open_document(file)?;
    let index = choose_canvas(&loaded.document, canvas)?;
    let canvas = &loaded.document.canvases[index];
    let ids = resolve(canvas, objects)?;
    writeln!(
        out,
        "{} — {}",
        display_name(file),
        canvas_heading(index, canvas)
    )?;
    writeln!(
        out,
        "each property as diagrand set takes it: name=value; places and sizes in points"
    )?;
    for id in ids {
        if let Some(graphic) = canvas.find(id) {
            write_object(canvas, graphic, out)?;
        }
    }
    Ok(())
}

/// `name value` for each, joined.
fn values(values: &[(&'static str, String)]) -> String {
    let parts: Vec<String> = values
        .iter()
        .map(|(name, value)| format!("{name} {}", shown(name, value, 40)))
        .collect();
    parts.join("  ")
}

fn write_sort(canvas: &Canvas, sort: &Sort, all: bool, out: &mut String) -> Result<(), Failure> {
    let shared = sort.shared();
    writeln!(
        out,
        "{}: {} in {}",
        sort.what,
        sort.count(),
        count(sort.styles.len(), "style", "styles")
    )?;
    if sort.styles.len() > 1 && !shared.is_empty() {
        writeln!(out, "  all            {}", values(&shared))?;
    }
    for style in &sort.styles {
        // Among several styles, each is told by what the others lack.
        let own: Vec<(&'static str, String)> = if sort.styles.len() > 1 {
            style
                .values
                .iter()
                .filter(|value| !shared.contains(value))
                .cloned()
                .collect()
        } else {
            style.values.clone()
        };
        let named = if all { style.graphics.len() } else { NAMED };
        let mut ids: Vec<String> = style
            .graphics
            .iter()
            .take(named)
            .map(|id| canvas.find(*id).map_or_else(|| format!("#{id}"), reference))
            .collect();
        if style.graphics.len() > named {
            ids.push(format!(
                "and {} more (--all names them)",
                style.graphics.len() - named
            ));
        }
        writeln!(
            out,
            "  {:<14} {}",
            format!("{} ×", style.graphics.len()),
            if own.is_empty() {
                "(nothing but what all have)".to_owned()
            } else {
                values(&own)
            }
        )?;
        writeln!(out, "                 {}", ids.join(" "))?;
    }
    Ok(())
}

pub(crate) fn run_styles(
    file: &Path,
    canvas: Option<&str>,
    all: bool,
    out: &mut String,
) -> Result<(), Failure> {
    let (_, loaded) = open_document(file)?;
    let index = choose_canvas(&loaded.document, canvas)?;
    let canvas = &loaded.document.canvases[index];
    writeln!(
        out,
        "{} — {}",
        display_name(file),
        canvas_heading(index, canvas)
    )?;
    let sorts = styles(canvas);
    if sorts.is_empty() {
        writeln!(out, "nothing on it has a style")?;
        return Ok(());
    }
    writeln!(
        out,
        "what is drawn alike, the most used style first; a colour counts only where it is drawn with"
    )?;
    for sort in &sorts {
        write_sort(canvas, sort, all, out)?;
    }
    // One of a kind beside several alike is worth a second look.
    let odd = sorts.iter().any(|sort| {
        let used =
            |times: fn(usize) -> bool| sort.styles.iter().any(|style| times(style.graphics.len()));
        used(|times| times >= 3) && used(|times| times == 1)
    });
    if odd {
        writeln!(
            out,
            "a style used once may be a slip: diagrand set FILE OBJECT name=value makes it like the others"
        )?;
    }
    Ok(())
}
