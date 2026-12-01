//! `relations`: where an object is among the others.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_engine::graph::text_of;
use diagrand_engine::relations::{Edge, Lined, Relations, Side, relations};
use diagrand_model::{Canvas, Graphic};

use crate::describe::{one_line, reference};
use crate::edit::resolve;
use crate::text::{count, number, quote_limited};
use crate::{Failure, canvas_heading, choose_canvas, display_name, open_document};

/// The most of a neighbour's text that is shown.
const TEXT: usize = 24;

/// The most neighbours shown on one side unless all are asked for.
const NEAREST: usize = 3;

/// A graphic in a few words: its number and name, and its text if it has
/// any.
fn brief(canvas: &Canvas, id: i64) -> String {
    let Some(graphic) = canvas.find(id) else {
        return format!("#{id}");
    };
    let text = text_of(graphic);
    if text.is_empty() {
        reference(graphic)
    } else {
        format!("{} {}", reference(graphic), quote_limited(&text, TEXT).0)
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Above => "above",
        Side::Below => "below",
        Side::Left => "left",
        Side::Right => "right",
        Side::AboveLeft => "above left",
        Side::AboveRight => "above right",
        Side::BelowLeft => "below left",
        Side::BelowRight => "below right",
    }
}

/// How two things are lined up, in words.
fn lined_up(side: Side, lined: &Lined) -> String {
    let upright = matches!(side, Side::Above | Side::Below);
    let what = match (lined.edge, upright) {
        (Edge::Middle, _) => "middles",
        (Edge::Low, true) => "left edges",
        (Edge::High, true) => "right edges",
        (Edge::Low, false) => "tops",
        (Edge::High, false) => "bottoms",
    };
    let axis = if upright { "x" } else { "y" };
    if lined.apart == 0.0 {
        format!("{what} lined up at {axis}={}", number(lined.at))
    } else {
        format!("{what} {} apart: nearly lined up", number(lined.apart))
    }
}

fn row(out: &mut String, label: &str, rest: &str) -> Result<(), Failure> {
    writeln!(out, "  {label:<12} {rest}")?;
    Ok(())
}

fn write_relations(
    canvas: &Canvas,
    graphic: &Graphic,
    found: &Relations,
    all: bool,
    out: &mut String,
) -> Result<(), Failure> {
    writeln!(out, "{}", one_line(graphic))?;
    let bounds = &found.bounds;
    if graphic.as_line().is_some() {
        for link in &found.links {
            let end = if link.leaving { "to" } else { "from" };
            match link.other {
                Some(other) => row(out, end, &brief(canvas, other))?,
                None => row(out, end, "nothing: that end is free")?,
            }
        }
        return Ok(());
    }
    row(
        out,
        "middle",
        &format!(
            "({},{})",
            number(bounds.x + bounds.width / 2.0),
            number(bounds.y + bounds.height / 2.0)
        ),
    )?;
    let list = |ids: &[i64]| -> String {
        ids.iter()
            .map(|id| brief(canvas, *id))
            .collect::<Vec<_>>()
            .join(" · ")
    };
    if !found.groups.is_empty() {
        row(out, "member of", &list(&found.groups))?;
    }
    if !found.inside.is_empty() {
        row(out, "inside", &list(&found.inside))?;
    }
    if !found.holds.is_empty() {
        row(out, "holds", &list(&found.holds))?;
    }
    for (other, part) in &found.overlaps {
        row(
            out,
            "overlaps",
            &format!(
                "{} by {}×{}",
                brief(canvas, *other),
                number(part.width),
                number(part.height)
            ),
        )?;
    }

    // Side by side, the nearest first.
    let mut side = None;
    let mut shown = 0;
    let mut hidden = 0;
    for neighbour in &found.neighbours {
        if side != Some(neighbour.side) {
            side = Some(neighbour.side);
            shown = 0;
        }
        if !all && shown == NEAREST {
            hidden += 1;
            continue;
        }
        shown += 1;
        let mut rest = format!(
            "{}  gap {}",
            brief(canvas, neighbour.id),
            number(neighbour.gap)
        );
        if let Some(lined) = &neighbour.lined {
            write!(rest, "  {}", lined_up(neighbour.side, lined))?;
        }
        row(out, side_name(neighbour.side), &rest)?;
    }
    if hidden > 0 {
        writeln!(
            out,
            "  ({} further off not shown; --all shows them)",
            count(hidden, "object", "objects")
        )?;
    }

    for link in &found.links {
        let (label, arrow) = if link.leaving {
            ("line to", "→")
        } else {
            ("line from", "←")
        };
        let other = match link.other {
            Some(other) => brief(canvas, other),
            None => "nothing: that end is free".to_owned(),
        };
        let mut rest = format!("{arrow} {other}  by #{}", link.line);
        for text in &link.labels {
            write!(rest, " {}", quote_limited(text, TEXT).0)?;
        }
        row(out, label, &rest)?;
    }
    if found.links.is_empty() {
        row(out, "lines", "none")?;
    }
    Ok(())
}

/// `relations`: each object named, among the others on its canvas.
pub(crate) fn run(
    file: &Path,
    objects: &[String],
    canvas: Option<&str>,
    all: bool,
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
        "distances in points; a gap is the clear space between two objects"
    )?;
    for id in ids {
        let Some(graphic) = canvas.find(id) else {
            continue;
        };
        match relations(canvas, id) {
            Some(found) => write_relations(canvas, graphic, &found, all, out)?,
            None => {
                writeln!(out, "{}", one_line(graphic))?;
                row(out, "place", "none: it has nothing in it")?;
            }
        }
    }
    Ok(())
}

/// `at`: what is at a point of a canvas, the frontmost first.
pub(crate) fn run_at(
    file: &Path,
    point: &str,
    canvas: Option<&str>,
    reach: f64,
    out: &mut String,
) -> Result<(), Failure> {
    let wrong = || {
        Failure::new(format!("{} is not a point", crate::text::quote(point)))
            .hint("write two numbers with a comma between, such as 140,220")
    };
    let (x, y) = point.split_once(',').ok_or_else(wrong)?;
    let x: f64 = x.trim().parse().map_err(|_| wrong())?;
    let y: f64 = y.trim().parse().map_err(|_| wrong())?;
    if !(x.is_finite() && y.is_finite()) {
        return Err(wrong());
    }
    if !(reach.is_finite() && reach >= 0.0) {
        return Err(Failure::new("--reach must be a distance of nought or more"));
    }
    let (_, loaded) = open_document(file)?;
    let index = choose_canvas(&loaded.document, canvas)?;
    let canvas = &loaded.document.canvases[index];
    writeln!(
        out,
        "{} — {}",
        display_name(file),
        canvas_heading(index, canvas)
    )?;
    let found = diagrand_engine::hit::hits(canvas, diagrand_model::Point::new(x, y), reach, true);
    if found.is_empty() {
        writeln!(out, "nothing is at ({},{})", number(x), number(y))?;
        return Ok(());
    }
    writeln!(
        out,
        "at ({},{}), the frontmost first: {}",
        number(x),
        number(y),
        count(found.len(), "object", "objects")
    )?;
    for id in found {
        if let Some(graphic) = canvas.find(id) {
            writeln!(out, "  {}", one_line(graphic))?;
        }
    }
    Ok(())
}
