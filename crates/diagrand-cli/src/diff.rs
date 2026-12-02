//! `diff`: what differs between two versions of a document.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_engine::diff::{Change, diff};
use diagrand_model::Canvas;

use crate::describe::{one_line, reference, shown};
use crate::text::{count, quote};
use crate::{Failure, canvas_heading, display_name, open_document};

/// The most changes of one canvas that are listed unless all are asked
/// for.
const LISTED: usize = 60;

fn objects(canvas: &Canvas) -> usize {
    let mut found = 0;
    canvas.walk(|_, _| found += 1);
    found
}

/// One change, as a line of the listing. `was` and `now` are the canvas
/// in the first document and in the second.
fn line(change: &Change, was: &Canvas, now: &Canvas) -> String {
    let named =
        |canvas: &Canvas, id: i64| canvas.find(id).map_or_else(|| format!("#{id}"), reference);
    let described =
        |canvas: &Canvas, id: i64| canvas.find(id).map_or_else(|| format!("#{id}"), one_line);
    match change {
        Change::Canvas {
            what,
            before,
            after,
        } => {
            let show = |value: &str| match *what {
                "name" => quote(value),
                _ => value.to_owned(),
            };
            format!("~ the canvas  {what} {} → {}", show(before), show(after))
        }
        Change::LayerAdded(name) => format!("+ layer {}", quote(name)),
        Change::LayerRemoved(name) => format!("- layer {}", quote(name)),
        Change::Layer {
            layer,
            what,
            before,
            after,
        } => {
            let called = now
                .layers
                .get(*layer)
                .map_or_else(String::new, |layer| quote(&layer.name));
            let show = |value: &str| match *what {
                "name" => quote(value),
                _ => value.to_owned(),
            };
            format!(
                "~ layer {} {called}  {what} {} → {}",
                layer + 1,
                show(before),
                show(after)
            )
        }
        Change::LayersReordered => {
            let names: Vec<String> = now.layers.iter().map(|layer| quote(&layer.name)).collect();
            format!(
                "~ the layers are in another order: from the front, {}",
                names.join(", ")
            )
        }
        Change::Added(id) => format!("+ {}", described(now, *id)),
        Change::Removed(id) => format!("- {}", described(was, *id)),
        Change::Set {
            graphic,
            what,
            before,
            after,
        } => {
            let show = |value: &Option<String>| match (value, *what) {
                (None, _) => "nothing".to_owned(),
                // A layer is told by its name, which is the document's.
                (Some(value), "layer") => quote(value),
                (Some(value), _) => shown(what, value, crate::text::DEFAULT_TEXT_LIMIT),
            };
            format!(
                "~ {}  {what} {} → {}",
                named(now, *graphic),
                show(before),
                show(after)
            )
        }
        Change::Reordered {
            graphic,
            in_front_of,
        } => match in_front_of {
            Some(behind) => format!(
                "~ {}  order: now just in front of {}",
                named(now, *graphic),
                named(now, *behind)
            ),
            None => format!("~ {}  order: now at the back", named(now, *graphic)),
        },
        Change::Other(_) => String::new(),
    }
}

pub(crate) fn run(first: &Path, second: &Path, all: bool, out: &mut String) -> Result<(), Failure> {
    let (_, a) = open_document(first)?;
    let (_, b) = open_document(second)?;
    let found = diff(&a.document, &b.document);
    writeln!(out, "{} → {}", display_name(first), display_name(second))?;
    if found.is_empty() {
        writeln!(
            out,
            "no differences: the same canvases, layers and objects, each the same"
        )?;
        return Ok(());
    }
    writeln!(
        out,
        "+ only in the second · - only in the first · ~ in both, and not the same"
    )?;
    let (mut added, mut removed, mut changed) = (0, 0, 0);
    for canvas in &found.canvases {
        let (was, now) = match (canvas.was, canvas.now) {
            (Some(was), Some(now)) => (&*a.document.canvases[was], &*b.document.canvases[now]),
            (None, Some(now)) => {
                let now_canvas = &b.document.canvases[now];
                writeln!(
                    out,
                    "+ {}  with {}",
                    canvas_heading(now, now_canvas),
                    count(objects(now_canvas), "object", "objects")
                )?;
                continue;
            }
            (Some(was), None) => {
                let was_canvas = &a.document.canvases[was];
                writeln!(
                    out,
                    "- {}  with {}",
                    canvas_heading(was, was_canvas),
                    count(objects(was_canvas), "object", "objects")
                )?;
                continue;
            }
            (None, None) => continue,
        };
        let heading = canvas_heading(canvas.now.unwrap_or(0), now);
        if canvas.changes.is_empty() {
            writeln!(out, "{heading}: the same")?;
            continue;
        }
        writeln!(out, "{heading}")?;
        let mut listed = 0;
        let mut left_out = 0;
        // What differs with no name for how, gathered into one line.
        let mut others = Vec::new();
        let mut touched = std::collections::BTreeSet::new();
        for change in &canvas.changes {
            match change {
                Change::Added(_) => added += 1,
                Change::Removed(_) => removed += 1,
                Change::Set { graphic, .. } | Change::Reordered { graphic, .. } => {
                    touched.insert(*graphic);
                }
                Change::Other(id) => {
                    others.push(*id);
                    continue;
                }
                Change::Canvas { .. }
                | Change::Layer { .. }
                | Change::LayersReordered
                | Change::LayerAdded(_)
                | Change::LayerRemoved(_) => {}
            }
            if all || listed < LISTED {
                writeln!(out, "  {}", line(change, was, now))?;
                listed += 1;
            } else {
                left_out += 1;
            }
        }
        changed += touched.len();
        if left_out > 0 {
            writeln!(out, "  and {left_out} more (--all lists them)")?;
        }
        if !others.is_empty() {
            const NAMED: usize = 12;
            let mut ids: Vec<String> = others
                .iter()
                .take(if all { others.len() } else { NAMED })
                .map(|id| format!("#{id}"))
                .collect();
            if !all && others.len() > NAMED {
                ids.push(format!("and {} more", others.len() - NAMED));
            }
            writeln!(
                out,
                "  also not the same, in ways with no name here (a route that followed a shape, a note, data): {}",
                ids.join(" ")
            )?;
        }
    }
    writeln!(
        out,
        "objects in all: {added} added, {removed} removed, {changed} changed"
    )?;
    Ok(())
}
