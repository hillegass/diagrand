//! Magnets: the points of a shape or a group where lines attach, kept in a
//! square from -1 to 1 across its bounds (as the file keeps them, `Magnets`),
//! and stand-alone magnets, points on the canvas for lines to attach to.
//!
//! A stand-alone magnet is made as the owner describes OmniGraffle's (3
//! December 2026): something that acts like a transparent rectangle a pixel
//! across. Here it is a 1×1 shape with no fill, stroke or shadow, and one
//! magnet at its middle. How OmniGraffle itself saves one is not yet known
//! (`Plan/17-roadmap.md`, saved up for OmniGraffle).

use std::collections::BTreeSet;

use diagrand_geom::Frame;
use diagrand_model::{Canvas, Graphic, GraphicKind, Point, Rect, Shape};

use crate::arrange::{self, Effect};
use crate::create::{active_layer, next_id, put};
use crate::session::CommandError;

/// A place on the canvas as a magnet of a graphic: where it lies in the
/// square from -1 to 1 across the graphic's bounds, turned and mirrored
/// with it.
fn as_magnet(graphic: &Graphic, at: Point) -> Option<Point> {
    let frame = Frame::of(graphic)?;
    let bounds = frame.bounds;
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return None;
    }
    let upright = frame.to_canvas().inverse() * at;
    let center = bounds.center();
    // Kept to thousandths of the half-width, so that a file says 0.25 and
    // not 0.2500000000000001.
    let part = |value: f64| (value * 1000.0).round() / 1000.0;
    Some(Point::new(
        part((upright.x - center.x) / (bounds.width / 2.0)),
        part((upright.y - center.y) / (bounds.height / 2.0)),
    ))
}

/// Whether a graphic may have magnets: a shape that is not a label, a group
/// or a table.
fn may_have_magnets(graphic: &Graphic) -> bool {
    match &graphic.kind {
        GraphicKind::Shape(shape) => shape.label_of.is_none(),
        GraphicKind::Group(_) | GraphicKind::Table(_) => true,
        _ => false,
    }
}

fn count(magnets: &[Point]) -> String {
    match magnets.len() {
        0 => "none".to_owned(),
        1 => "1 magnet".to_owned(),
        many => format!("{many} magnets"),
    }
}

/// The magnet of a graphic, counting from 1, as a place in its list.
fn place_of(graphic: &Graphic, magnet: i64) -> Result<usize, CommandError> {
    let count = graphic.magnets.len();
    match usize::try_from(magnet)
        .ok()
        .filter(|n| (1..=count).contains(n))
    {
        Some(n) => Ok(n - 1),
        None => Err(CommandError::BadValue(if count == 0 {
            format!("graphic #{} has no magnets", graphic.id)
        } else {
            format!(
                "graphic #{} has magnets 1 to {count}; there is no magnet {magnet}",
                graphic.id
            )
        })),
    }
}

/// Gives a graphic a magnet at a place on the canvas. Returns what changed
/// and what followed.
pub(crate) fn add(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    at: Point,
) -> Result<(Vec<Effect>, Vec<Effect>), CommandError> {
    if !(at.x.is_finite() && at.y.is_finite()) {
        return Err(CommandError::BadValue("a place must be two numbers".into()));
    }
    let graphic = arrange::editable(canvas, index, id)?;
    if !may_have_magnets(graphic) {
        return Err(CommandError::BadValue(format!(
            "graphic #{id} cannot have magnets: only shapes, groups and tables have them"
        )));
    }
    let magnet = as_magnet(graphic, at).ok_or_else(|| {
        CommandError::BadValue(format!("graphic #{id} has no size to put a magnet in"))
    })?;
    let before = count(&graphic.magnets);
    if graphic.magnets.contains(&magnet) {
        return Ok((Vec::new(), Vec::new()));
    }
    canvas.modify(id, |graphic| graphic.magnets.push(magnet));
    let after = count(
        &canvas
            .find(id)
            .map(|g| g.magnets.clone())
            .unwrap_or_default(),
    );
    let followed = arrange::settle(canvas, &BTreeSet::from([id]));
    Ok((
        vec![Effect {
            graphic: id,
            property: "magnets",
            before,
            after,
        }],
        followed,
    ))
}

/// Moves a magnet of a graphic, counting from 1, to a place on the canvas;
/// the lines on it follow.
pub(crate) fn move_to(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    magnet: i64,
    to: Point,
) -> Result<(Vec<Effect>, Vec<Effect>), CommandError> {
    if !(to.x.is_finite() && to.y.is_finite()) {
        return Err(CommandError::BadValue("a place must be two numbers".into()));
    }
    let graphic = arrange::editable(canvas, index, id)?;
    let at = place_of(graphic, magnet)?;
    let Some(moved) = as_magnet(graphic, to) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let was = graphic.magnets[at];
    if was == moved {
        return Ok((Vec::new(), Vec::new()));
    }
    canvas.modify(id, |graphic| graphic.magnets[at] = moved);
    let followed = arrange::settle(canvas, &BTreeSet::from([id]));
    let said = |point: Point| format!("magnet {magnet} at {{{}, {}}}", point.x, point.y);
    Ok((
        vec![Effect {
            graphic: id,
            property: "magnets",
            before: said(was),
            after: said(moved),
        }],
        followed,
    ))
}

/// Takes a magnet of a graphic away, counting from 1. A line that was on it
/// is on the graphic as a whole from then on, and the lines on the magnets
/// after it are kept on theirs, which are counted one less.
pub(crate) fn delete(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    magnet: i64,
) -> Result<(Vec<Effect>, Vec<Effect>), CommandError> {
    let graphic = arrange::editable(canvas, index, id)?;
    let at = place_of(graphic, magnet)?;
    let before = count(&graphic.magnets);
    canvas.modify(id, |graphic| {
        graphic.magnets.remove(at);
    });
    let after = count(
        &canvas
            .find(id)
            .map(|g| g.magnets.clone())
            .unwrap_or_default(),
    );
    // The lines on its magnets.
    let mut lines = Vec::new();
    canvas.walk(|graphic, _| {
        if let Some(line) = graphic.as_line() {
            let on = |end: &Option<diagrand_model::Connection>| {
                end.as_ref()
                    .is_some_and(|end| end.target == id && end.magnet.is_some_and(|n| n >= magnet))
            };
            if on(&line.tail) || on(&line.head) {
                lines.push(graphic.id);
            }
        }
    });
    for line in &lines {
        canvas.modify(*line, |graphic| {
            if let GraphicKind::Line(line) = &mut graphic.kind {
                for end in [&mut line.tail, &mut line.head].into_iter().flatten() {
                    if end.target == id
                        && let Some(n) = end.magnet
                    {
                        end.magnet = match n.cmp(&magnet) {
                            std::cmp::Ordering::Less => Some(n),
                            std::cmp::Ordering::Equal => None,
                            std::cmp::Ordering::Greater => Some(n - 1),
                        };
                    }
                }
                line.forget_route();
            }
        });
    }
    let followed = arrange::settle(canvas, &BTreeSet::from([id]));
    Ok((
        vec![Effect {
            graphic: id,
            property: "magnets",
            before,
            after,
        }],
        followed,
    ))
}

/// Makes a stand-alone magnet with its middle at a place: a 1×1 shape with
/// no fill, stroke or shadow, and one magnet at its middle. Returns its ID.
pub(crate) fn stand_alone(
    canvas: &mut Canvas,
    index: usize,
    at: Point,
) -> Result<i64, CommandError> {
    if !(at.x.is_finite() && at.y.is_finite()) {
        return Err(CommandError::BadValue("a place must be two numbers".into()));
    }
    let layer = active_layer(canvas, index)?;
    let id = next_id(canvas);
    let mut graphic = Graphic::new(
        id,
        GraphicKind::Shape(Shape {
            bounds: Rect::new(at.x - 0.5, at.y - 0.5, 1.0, 1.0),
            shape: "Rectangle".to_owned(),
            ..Shape::default()
        }),
    );
    graphic.style.fill.draws = false;
    graphic.style.stroke.draws = false;
    graphic.style.shadow.draws = false;
    graphic.magnets = vec![Point::new(0.0, 0.0)];
    put(canvas, layer, graphic);
    Ok(id)
}

/// Whether a graphic is a stand-alone magnet, as Diagrand makes one: a
/// shape a point or so across with nothing drawn and magnets.
pub fn is_stand_alone(graphic: &Graphic) -> bool {
    graphic.as_shape().is_some_and(|shape| {
        shape.label_of.is_none()
            && shape.bounds.width <= 1.0
            && shape.bounds.height <= 1.0
            && shape.text.rtf.is_none()
    }) && !graphic.style.fill.draws
        && !graphic.style.stroke.draws
        && !graphic.magnets.is_empty()
}

/// The sets of magnets a shape may be given at once, after OmniGraffle's
/// (the file-format notes list its "Magnet Positions"), by name: none; the
/// middles of the top and bottom (`top-bottom`), of the sides (`sides`),
/// or of all four (`compass`); the corners; those eight together
/// (`eight`); and so many to a side, from one to ten, spaced evenly along
/// each side.
pub const PRESETS: &[&str] = &[
    "none",
    "top-bottom",
    "sides",
    "compass",
    "corners",
    "eight",
    "1-per-side",
    "2-per-side",
    "3-per-side",
    "4-per-side",
    "5-per-side",
    "6-per-side",
    "7-per-side",
    "8-per-side",
    "9-per-side",
    "10-per-side",
];

/// The magnets of a preset ([`PRESETS`]), in the order OmniGraffle gives
/// them where that is known: the middles bottom, top, right, left, as most
/// of its documents have them; so many to a side as it writes them, a third
/// again as far out as the frame, round from the top left (measured from a
/// diagram of the owner's: `diagrand_geom` holds its numbers), which lines
/// meet at the outline.
pub fn preset(name: &str) -> Option<Vec<Point>> {
    let point = Point::new;
    let middles = || {
        vec![
            point(0.0, 1.0),
            point(0.0, -1.0),
            point(1.0, 0.0),
            point(-1.0, 0.0),
        ]
    };
    let corners = || {
        vec![
            point(1.0, -1.0),
            point(-1.0, -1.0),
            point(1.0, 1.0),
            point(-1.0, 1.0),
        ]
    };
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "none" => Vec::new(),
        "top-bottom" => vec![point(0.0, 1.0), point(0.0, -1.0)],
        "sides" => vec![point(1.0, 0.0), point(-1.0, 0.0)],
        "compass" => middles(),
        "corners" => corners(),
        "eight" => middles().into_iter().chain(corners()).collect(),
        other => {
            let count: usize = other.strip_suffix("-per-side")?.parse().ok()?;
            if !(1..=10).contains(&count) {
                return None;
            }
            per_side(count)
        }
    })
}

/// So many magnets to a side, as OmniGraffle writes them: along each side
/// at even steps, a step from either corner, each put a third again as far
/// from the middle as the frame is, in the direction of its place on the
/// frame; round clockwise from the top left.
fn per_side(count: usize) -> Vec<Point> {
    let step = 2.0 / (count as f64 + 1.0);
    let along: Vec<f64> = (1..=count).map(|at| -1.0 + step * at as f64).collect();
    let mut on_frame = Vec::new();
    on_frame.extend(along.iter().map(|&x| Point::new(x, -1.0)));
    on_frame.extend(along.iter().map(|&y| Point::new(1.0, y)));
    on_frame.extend(along.iter().rev().map(|&x| Point::new(x, 1.0)));
    on_frame.extend(along.iter().rev().map(|&y| Point::new(-1.0, y)));
    on_frame
        .into_iter()
        .map(|place| {
            let length = place.to_vec2().hypot();
            let out = 4.0 / 3.0 / length;
            let tidy = |value: f64| {
                if value.abs() < 1e-12 {
                    0.0
                } else {
                    value * out
                }
            };
            Point::new(tidy(place.x), tidy(place.y))
        })
        .collect()
}

/// A graphic's magnets as the `magnets` property says them: the name of
/// the preset they are, or else each as `x,y`, separated by `;`, in the
/// square from -1 to 1 across its bounds.
pub fn describe(magnets: &[Point]) -> String {
    if let Some(name) = PRESETS
        .iter()
        .find(|name| preset(name).is_some_and(|points| same(&points, magnets)))
    {
        return (*name).to_owned();
    }
    let number = |value: f64| {
        let rounded = (value * 10_000.0).round() / 10_000.0;
        let rounded = if rounded == 0.0 { 0.0 } else { rounded };
        format!("{rounded}")
    };
    magnets
        .iter()
        .map(|point| format!("{},{}", number(point.x), number(point.y)))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Two lists of magnets alike to a ten-thousandth.
fn same(a: &[Point], b: &[Point]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4)
}

/// Magnets from what the `magnets` property is given: a preset's name, or
/// points as `x,y`, separated by `;`, each from -2 to 2. At most 64.
pub fn parse(text: &str) -> Option<Vec<Point>> {
    if let Some(points) = preset(text) {
        return Some(points);
    }
    let mut points = Vec::new();
    for part in text
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let (x, y) = part.split_once(',')?;
        let (x, y): (f64, f64) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
        if !(x.is_finite() && y.is_finite() && x.abs() <= 2.0 && y.abs() <= 2.0) {
            return None;
        }
        points.push(Point::new(x, y));
    }
    (!points.is_empty() && points.len() <= 64).then_some(points)
}

/// Whether a graphic may be given magnets by the property.
pub(crate) fn has_magnets(graphic: &Graphic) -> bool {
    may_have_magnets(graphic)
}

/// Lets the lines on graphics go of magnets those graphics no longer have:
/// such an end is on the graphic as a whole from then on.
pub(crate) fn let_go_of_missing(canvas: &mut Canvas, graphics: &BTreeSet<i64>) {
    let counts: Vec<(i64, i64)> = graphics
        .iter()
        .filter_map(|id| Some((*id, canvas.find(*id)?.magnets.len() as i64)))
        .collect();
    let mut lines = Vec::new();
    canvas.walk(|graphic, _| {
        if let Some(line) = graphic.as_line() {
            let stale = |end: &Option<diagrand_model::Connection>| {
                end.as_ref().is_some_and(|end| {
                    counts.iter().any(|(id, count)| {
                        end.target == *id && end.magnet.is_some_and(|n| n > *count)
                    })
                })
            };
            if stale(&line.tail) || stale(&line.head) {
                lines.push(graphic.id);
            }
        }
    });
    for line in lines {
        canvas.modify(line, |graphic| {
            if let GraphicKind::Line(line) = &mut graphic.kind {
                for end in [&mut line.tail, &mut line.head].into_iter().flatten() {
                    if let Some((_, count)) = counts.iter().find(|(id, _)| *id == end.target)
                        && end.magnet.is_some_and(|n| n > *count)
                    {
                        end.magnet = None;
                    }
                }
                line.forget_route();
            }
        });
    }
}
