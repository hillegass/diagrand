//! Making graphics and taking them away.
//!
//! A new graphic goes on the canvas's active layer, in front of what is
//! there, with the next ID after the largest on the canvas. Shapes and lines
//! are made as OmniGraffle's own tools make them, but for one thing: a new
//! shape casts no shadow, since a diagram built by command is better
//! without one on every box.

use std::collections::BTreeSet;
use std::sync::Arc;

use diagrand_geom::{is_known_shape, route};
use diagrand_model::{
    Canvas, Connection, Graphic, GraphicKind, LabelAttachment, Line, Point, Rect, Shape, TextFit,
};
use diagrand_text::attributed::Alignment;
use diagrand_text::rtf_write::{PlainStyle, write_plain};

use crate::arrange::{self, Effect, EndPlace};
use crate::session::CommandError;

/// The size of the text of a label.
const LABEL_TEXT_SIZE: f64 = 12.0;

/// The arrowhead a new connection has at its head.
const DEFAULT_HEAD: &str = "FilledArrow";

/// The next ID to give out: one more than the largest on the canvas, the
/// background included.
pub(crate) fn next_id(canvas: &Canvas) -> i64 {
    let mut largest = canvas.background.as_ref().map_or(0, |graphic| graphic.id);
    canvas.walk(|graphic, _| largest = largest.max(graphic.id));
    largest.max(0).saturating_add(1)
}

/// The layer new graphics go on, if it may be drawn on.
pub(crate) fn active_layer(canvas: &Canvas, index: usize) -> Result<usize, CommandError> {
    let layer = canvas
        .active_layer
        .min(canvas.layers.len().saturating_sub(1));
    match canvas.layers.get(layer) {
        Some(found) if found.locked => Err(CommandError::LayerLocked {
            canvas: index,
            layer: found.name.clone(),
        }),
        Some(_) => Ok(layer),
        None => Err(CommandError::BadValue("the canvas has no layers".into())),
    }
}

pub(crate) fn put(canvas: &mut Canvas, layer: usize, graphic: Graphic) {
    Arc::make_mut(&mut canvas.layers[layer])
        .graphics
        .push(Arc::new(graphic));
}

fn rtf(text: &str, size: f64) -> String {
    write_plain(
        text,
        &PlainStyle {
            size,
            alignment: Alignment::Center,
            ..PlainStyle::default()
        },
    )
}

/// Makes a shape. Returns its ID.
pub(crate) fn add_shape(
    canvas: &mut Canvas,
    index: usize,
    shape: &str,
    bounds: Rect,
    name: Option<&str>,
    text: Option<&str>,
) -> Result<i64, CommandError> {
    if !(is_known_shape(shape) || canvas.custom_shape(shape).is_some()) {
        return Err(CommandError::BadValue(format!(
            "{shape:?} is not a shape; the shapes are: {}",
            diagrand_geom::builtin_names().join(", ")
        )));
    }
    let finite = [bounds.x, bounds.y, bounds.width, bounds.height]
        .iter()
        .all(|value| value.is_finite());
    if !finite || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return Err(CommandError::BadValue(
            "a shape needs a place and a size greater than nought".into(),
        ));
    }
    let layer = active_layer(canvas, index)?;
    let id = next_id(canvas);
    let mut made = Shape {
        bounds,
        shape: shape.to_owned(),
        ..Shape::default()
    };
    if let Some(text) = text.filter(|text| !text.is_empty()) {
        made.text.rtf = Some(rtf(text, PlainStyle::default().size));
    }
    let mut graphic = Graphic::new(id, GraphicKind::Shape(made));
    graphic.name = name.filter(|name| !name.is_empty()).map(str::to_owned);
    graphic.style.shadow.draws = false;
    put(canvas, layer, graphic);
    Ok(id)
}

/// How wide and tall a label is taken to be for its text. Fonts are not
/// consulted: the size must be the same on every machine, and whatever
/// draws the label fits it to its text again.
fn label_size(text: &str) -> (f64, f64) {
    text_size(text, LABEL_TEXT_SIZE)
}

/// How wide and tall text of a size is taken to be when nobody has
/// measured it, with the room a shape keeps clear round its text.
///
/// The room matters: OmniGraffle sets the text of a label inside its
/// padding, and a label only as tall as its words had them drawn five
/// points low (`corpus/probes/scratch2.graffle`).
pub(crate) fn text_size(text: &str, size: f64) -> (f64, f64) {
    let longest = text
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
        .max(1);
    let lines = text.lines().count().max(1);
    let padding = Shape::default().text;
    (
        (longest as f64 * size * 0.55).ceil() + 2.0 * padding.side_padding,
        (lines as f64 * size * 1.2).ceil() + 2.0 * padding.vertical_padding,
    )
}

/// How large a box must be to hold an equation, padding and all, if it can
/// be set: `None` for LaTeX that cannot, which is drawn as its words.
pub fn equation_size(latex: &str, size: f64) -> Option<(f64, f64)> {
    let equation = diagrand_math::set(latex, size, [0, 0, 0, 255]).ok()?;
    let padding = Shape::default().text;
    Some((
        (equation.width + 2.0 * padding.side_padding).ceil(),
        (equation.height() + 2.0 * padding.vertical_padding).ceil(),
    ))
}

/// A shape's words set as the equation they are marked to be, as they are
/// drawn: at the size of the first character, or the shape's. `None` where
/// they are not marked, or cannot be set (and are drawn as words).
pub fn equation_of(
    graphic: &diagrand_model::Graphic,
    shape: &Shape,
) -> Option<std::sync::Arc<diagrand_math::Equation>> {
    if !shape.equation {
        return None;
    }
    let rich = diagrand_text::rtf::read_shared(shape.text.rtf.as_deref()?);
    let words = &rich.attributed;
    if words.text.trim().is_empty() {
        return None;
    }
    let size = words
        .runs
        .first()
        .and_then(|run| run.attributes.size)
        .unwrap_or(graphic.font.effective_size());
    diagrand_math::set(&words.text, size, [0, 0, 0, 255]).ok()
}

/// Makes text that stands alone: a shape with no fill and no stroke, as
/// big as its text and no bigger, which does not wrap. `size` is how big
/// the text is, if whoever asks has measured it. Returns its ID.
pub(crate) fn add_text(
    canvas: &mut Canvas,
    index: usize,
    at: Point,
    size: Option<(f64, f64)>,
    text: &str,
    name: Option<&str>,
) -> Result<i64, CommandError> {
    if text.trim().is_empty() {
        return Err(CommandError::BadValue("text needs some words".into()));
    }
    let style = PlainStyle::default();
    let (width, height) = size.unwrap_or_else(|| text_size(text, style.size));
    let finite = [at.x, at.y, width, height]
        .iter()
        .all(|value| value.is_finite());
    if !finite || width <= 0.0 || height <= 0.0 {
        return Err(CommandError::BadValue(
            "text needs a place and a size greater than nought".into(),
        ));
    }
    let layer = active_layer(canvas, index)?;
    let id = next_id(canvas);
    let mut shape = Shape {
        bounds: Rect::new(at.x, at.y, width, height),
        text_fit: TextFit::ResizeBoth,
        wraps: false,
        ..Shape::default()
    };
    shape.text.rtf = Some(rtf(text, style.size));
    let mut graphic = Graphic::new(id, GraphicKind::Shape(shape));
    graphic.name = name.filter(|name| !name.is_empty()).map(str::to_owned);
    graphic.style.fill.draws = false;
    graphic.style.stroke.draws = false;
    graphic.style.shadow.draws = false;
    put(canvas, layer, graphic);
    Ok(id)
}

/// Draws a line through points, attached to nothing, with no arrowheads.
/// Returns its ID.
pub(crate) fn add_line(
    canvas: &mut Canvas,
    index: usize,
    points: &[Point],
    name: Option<&str>,
) -> Result<i64, CommandError> {
    let finite = points
        .iter()
        .all(|point| point.x.is_finite() && point.y.is_finite());
    if points.len() < 2 || !finite {
        return Err(CommandError::BadValue(
            "a line needs at least two points".into(),
        ));
    }
    if points.windows(2).all(|pair| pair[0] == pair[1]) {
        return Err(CommandError::BadValue(
            "a line needs two points that are not the same".into(),
        ));
    }
    let layer = active_layer(canvas, index)?;
    let id = next_id(canvas);
    let mut graphic = Graphic::new(
        id,
        GraphicKind::Line(Line {
            points: points.to_vec(),
            ..Line::default()
        }),
    );
    graphic.name = name.filter(|name| !name.is_empty()).map(str::to_owned);
    graphic.style.fill.draws = false;
    graphic.style.shadow.draws = false;
    put(canvas, layer, graphic);
    arrange::settle(canvas, &BTreeSet::from([id]));
    Ok(id)
}

/// Draws a line from one place to another, each a graphic for that end to
/// be attached to or a point for it to lie at, with an arrowhead at its
/// head: a line as it is drawn by hand. Returns its ID.
pub(crate) fn draw_line(
    canvas: &mut Canvas,
    index: usize,
    tail: EndPlace,
    head: EndPlace,
) -> Result<i64, CommandError> {
    let mut points = Vec::new();
    let mut joins = Vec::new();
    for end in [tail, head] {
        let (join, point, _) = arrange::end_at(canvas, index, end)?;
        points.push(point);
        joins.push(join);
    }
    if let (Some(from), Some(to)) = (tail.target(), head.target())
        && from == to
    {
        return Err(CommandError::BadValue(format!(
            "a line cannot join graphic #{from} to itself"
        )));
    }
    if joins.iter().all(Option::is_none) && points[0] == points[1] {
        return Err(CommandError::BadValue(
            "a line needs two points that are not the same".into(),
        ));
    }
    let layer = active_layer(canvas, index)?;
    let id = next_id(canvas);
    let head = joins.pop().flatten();
    let tail = joins.pop().flatten();
    let mut graphic = Graphic::new(
        id,
        GraphicKind::Line(Line {
            points,
            tail,
            head,
            ..Line::default()
        }),
    );
    graphic.style.fill.draws = false;
    graphic.style.shadow.draws = false;
    graphic.style.stroke.head_arrow = Some(DEFAULT_HEAD.to_owned());
    put(canvas, layer, graphic);
    arrange::settle(canvas, &BTreeSet::from([id]));
    Ok(id)
}

/// Draws a line from one graphic to another, attached at both ends, with an
/// arrowhead at its head and, if asked, a label at its middle. Returns the
/// IDs made, the line first, and what followed (nothing, as yet).
pub(crate) fn connect(
    canvas: &mut Canvas,
    index: usize,
    (tail, tail_magnet): (i64, Option<i64>),
    (head, head_magnet): (i64, Option<i64>),
    label: Option<&str>,
) -> Result<(Vec<i64>, Vec<Effect>), CommandError> {
    let end = |target: i64, magnet: Option<i64>| {
        arrange::end_at(
            canvas,
            index,
            match magnet {
                Some(magnet) => EndPlace::Magnet(target, magnet),
                None => EndPlace::On(target),
            },
        )
    };
    let (tail_join, tail_at, _) = end(tail, tail_magnet)?;
    let (head_join, head_at, _) = end(head, head_magnet)?;
    let centers = vec![tail_at, head_at];
    if tail == head {
        return Err(CommandError::BadValue(format!(
            "a line cannot join graphic #{tail} to itself"
        )));
    }
    let layer = active_layer(canvas, index)?;

    let id = next_id(canvas);
    let mut graphic = Graphic::new(
        id,
        GraphicKind::Line(Line {
            points: centers.clone(),
            tail: tail_join,
            head: head_join,
            ..Line::default()
        }),
    );
    graphic.style.fill.draws = false;
    graphic.style.shadow.draws = false;
    graphic.style.stroke.head_arrow = Some(DEFAULT_HEAD.to_owned());
    put(canvas, layer, graphic);
    let mut made = vec![id];

    if let Some(text) = label.filter(|text| !text.is_empty()) {
        let label_id = id.saturating_add(1);
        let (width, height) = label_size(text);
        let mut shape = Shape {
            bounds: Rect::new(0.0, 0.0, width, height),
            text_fit: TextFit::ResizeBoth,
            wraps: false,
            label_of: Some(LabelAttachment::on(id)),
            ..Shape::default()
        };
        shape.text.rtf = Some(rtf(text, LABEL_TEXT_SIZE));
        let mut graphic = Graphic::new(label_id, GraphicKind::Shape(shape));
        graphic.style.fill.draws = false;
        graphic.style.stroke.draws = false;
        graphic.style.shadow.draws = false;
        put(canvas, layer, graphic);
        made.push(label_id);
    }

    // Aim the ends as the line's kind asks, and put the label on the line.
    let changed = BTreeSet::from([id]);
    arrange::settle(canvas, &changed);
    if let Some(&label) = made.get(1) {
        arrange::place_label(canvas, label);
    }
    Ok((made, Vec::new()))
}

/// Puts a label on a line that has none there yet: words with no box round
/// them, a share of the way along the line from its tail, on the line's
/// own layer and in front of what is there, `width` by `height` if a size
/// is given and otherwise as big as `text` reckons. Returns its ID.
pub(crate) fn add_label(
    canvas: &mut Canvas,
    index: usize,
    line: i64,
    position: f64,
    size: Option<(f64, f64)>,
    text: &str,
) -> Result<i64, CommandError> {
    if !position.is_finite() {
        return Err(CommandError::BadValue(
            "a place along a line must be a number".into(),
        ));
    }
    let found = arrange::editable(canvas, index, line)?;
    if found.as_line().is_none() {
        return Err(CommandError::BadValue(format!(
            "graphic #{line} is not a line, and cannot have a label"
        )));
    }
    let layer = canvas
        .layers
        .iter()
        .position(|layer| layer.graphics.iter().any(|graphic| graphic.id == line));
    let layer = match layer {
        Some(layer) => layer,
        None => active_layer(canvas, index)?,
    };
    let (width, height) = size
        .filter(|(width, height)| width.is_finite() && height.is_finite())
        .filter(|(width, height)| *width > 0.0 && *height > 0.0)
        .unwrap_or_else(|| label_size(text));
    let id = next_id(canvas);
    let mut attached = LabelAttachment::on(line);
    attached.position = position.clamp(0.0, 1.0);
    let mut shape = Shape {
        bounds: Rect::new(0.0, 0.0, width, height),
        text_fit: TextFit::ResizeBoth,
        wraps: false,
        label_of: Some(attached),
        ..Shape::default()
    };
    shape.text.rtf = Some(rtf(text, LABEL_TEXT_SIZE));
    let mut graphic = Graphic::new(id, GraphicKind::Shape(shape));
    graphic.style.fill.draws = false;
    graphic.style.stroke.draws = false;
    graphic.style.shadow.draws = false;
    put(canvas, layer, graphic);
    arrange::place_label(canvas, id);
    Ok(id)
}

/// Takes graphics away. A line attached to something taken away goes too,
/// and so on along lines attached to lines; the labels of every line that
/// goes go with it. With `keep_lines`, an attached line stays instead, let
/// go at that end, which is left where it was seen to be; so does one
/// that is locked. Returns the IDs removed, in the order found, and the
/// lines that were let go.
pub(crate) fn delete(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    keep_lines: bool,
) -> Result<(Vec<i64>, Vec<Effect>), CommandError> {
    let mut doomed: BTreeSet<i64> = BTreeSet::new();
    for &id in ids {
        let graphic = arrange::editable(canvas, index, id)?;
        graphic.walk(0, &mut |inner: &Graphic, _| {
            doomed.insert(inner.id);
        });
    }
    // The lines attached to what is going, and the lines attached to
    // those.
    loop {
        if keep_lines {
            break;
        }
        let mut more = Vec::new();
        canvas.walk(|graphic, _| {
            let Some(line) = graphic.as_line() else {
                return;
            };
            let attached = [&line.tail, &line.head]
                .into_iter()
                .flatten()
                .any(|end| doomed.contains(&end.target));
            if attached && !doomed.contains(&graphic.id) {
                more.push(graphic.id);
            }
        });
        more.retain(|&id| arrange::editable(canvas, index, id).is_ok());
        if more.is_empty() {
            break;
        }
        doomed.extend(more);
    }
    // The labels of lines that are going go too, wherever they are.
    let mut labels = Vec::new();
    canvas.walk(|graphic, _| {
        if let Some(label) = graphic.as_shape().and_then(|shape| shape.label_of.as_ref())
            && doomed.contains(&label.line)
        {
            labels.push(graphic.id);
        }
    });
    doomed.extend(labels);

    // Lines that stay but were attached to something that is going: where
    // each such end is seen now is where it is left.
    let mut let_go: Vec<(i64, Option<Point>, Option<Point>)> = Vec::new();
    canvas.walk(|graphic, _| {
        let Some(line) = graphic.as_line() else {
            return;
        };
        if doomed.contains(&graphic.id) {
            return;
        }
        let going = |connection: &Option<Connection>| {
            connection
                .as_ref()
                .is_some_and(|connection| doomed.contains(&connection.target))
        };
        let (tail, head) = (going(&line.tail), going(&line.head));
        if !(tail || head) {
            return;
        }
        let seen = route(graphic, canvas).map(|routed| routed.between);
        let ends = seen.as_ref().and_then(|path| {
            use kurbo::ParamCurve as _;
            let first = path.segments().next()?.start();
            let last = path.segments().last()?.end();
            Some((first, last))
        });
        let_go.push((
            graphic.id,
            tail.then(|| ends.map_or(line.points[0], |ends| ends.0)),
            head.then(|| ends.map_or(*line.points.last().unwrap_or(&Point::ZERO), |ends| ends.1)),
        ));
    });

    let mut removed = Vec::new();
    canvas.walk(|graphic, _| {
        if doomed.contains(&graphic.id) {
            removed.push(graphic.id);
        }
    });
    for layer in &mut canvas.layers {
        if layer.graphics.iter().any(|top| holds_any(top, &doomed)) {
            let layer = Arc::make_mut(layer);
            layer.graphics.retain(|top| !doomed.contains(&top.id));
            for top in &mut layer.graphics {
                if holds_any(top, &doomed) {
                    prune(Arc::make_mut(top), &doomed);
                }
            }
        }
    }

    let mut effects = Vec::new();
    let mut changed = BTreeSet::new();
    for (id, tail, head) in let_go {
        canvas.modify(id, |graphic| {
            if let GraphicKind::Line(line) = &mut graphic.kind {
                let last = line.points.len().saturating_sub(1);
                if let Some(point) = tail {
                    line.tail = None;
                    line.points[0] = point;
                }
                if let Some(point) = head {
                    line.head = None;
                    line.points[last] = point;
                }
                line.forget_route();
            }
        });
        changed.insert(id);
        effects.push(Effect {
            graphic: id,
            property: "attachment",
            before: "attached".to_owned(),
            after: "let go".to_owned(),
        });
    }
    // What settling says of the lines just let go is already said; what it
    // says of their labels is news.
    let followed = arrange::settle(canvas, &changed);
    effects.extend(
        followed
            .into_iter()
            .filter(|effect| !changed.contains(&effect.graphic)),
    );
    Ok((removed, effects))
}

/// Whether a graphic is, or has in it, one of some IDs.
fn holds_any(graphic: &Graphic, ids: &BTreeSet<i64>) -> bool {
    ids.iter().any(|&id| graphic.contains(id))
}

/// Takes out of a group, at any depth, the members with some IDs.
fn prune(graphic: &mut Graphic, ids: &BTreeSet<i64>) {
    if let GraphicKind::Group(group) | GraphicKind::Table(group) = &mut graphic.kind {
        group.members.retain(|member| !ids.contains(&member.id));
        for member in &mut group.members {
            if holds_any(member, ids) {
                prune(Arc::make_mut(member), ids);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_sized_for_its_text_the_same_everywhere() {
        // Twenty points of words and five of room each side; one line of
        // fifteen and five above and below.
        assert_eq!(label_size("yes"), (30.0, 25.0));
        assert_eq!(label_size(""), (17.0, 25.0));
        assert_eq!(label_size("one\nlonger line"), (83.0, 39.0));
    }
}
