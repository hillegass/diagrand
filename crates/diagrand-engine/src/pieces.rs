//! Putting what was copied where something is already: in a graphic's
//! place ([`replace`]), or into a line ([`insert`]). A piece of a stencil
//! is what is put, most often. And two things put in each other's place
//! ([`swap`]).
//!
//! Both begin as a paste does (`structure.rs`), and then change what was
//! there, so everything joined to it is settled after.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use diagrand_geom::route;
use diagrand_model::{Canvas, Graphic, GraphicKind, Point, Rect, Vec2};

use crate::arrange::{self, Effect};
use crate::session::CommandError;
use crate::structure::{
    Clip, labels_of, paste_on, renumber, renumber_images, repoint, with_holder, without_images,
};

/// Puts what a clip holds in a graphic's place: a piece of a stencil in
/// the place of a shape, a group or a table. The new thing is the clip's,
/// its outline, its style and its proportions, made to take up as much
/// room as the old one did (the same width times height), about the old
/// one's middle; or, with `own_size`, at the size it has in the clip.
/// What it keeps of the old one is what made that the thing it
/// was: its ID, so that the lines joined to it are joined still, its name
/// and its note, its place among the others on its layer or in its group,
/// and, where both are shapes, the old one's words and its picture if it
/// had them. A line
/// that was joined to something inside the old one is joined to the new
/// one as a whole, and so is one that was on a magnet the new one has
/// not. `image_numbers` is as for [`paste`]. Returns what followed.
pub(crate) fn replace(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    clip: &Clip,
    own_size: bool,
    images: &[String],
    image_numbers: &BTreeMap<i64, i64>,
) -> Result<Vec<Effect>, CommandError> {
    let old = arrange::editable(canvas, index, id)?.clone();
    let is_label = |graphic: &Graphic| {
        graphic
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some())
    };
    let refused = |what: &str| CommandError::BadValue(what.to_owned());
    if old.as_line().is_some() || is_label(&old) {
        return Err(refused(
            "only a shape, a group or a table has its place taken: not a line, nor a line's label",
        ));
    }
    let mut pieces = clip.graphics.iter().filter(|graphic| !is_label(graphic));
    let (Some(piece), None) = (pieces.next(), pieces.next()) else {
        return Err(refused(
            "what takes a shape's place is one thing: one shape, or one group",
        ));
    };
    if piece.as_line().is_some() {
        return Err(refused("a line cannot take a shape's place"));
    }
    let (Some(was), Some(now)) = (old.bounds(), piece.bounds()) else {
        return Err(refused("it has no place to take"));
    };

    // New IDs for whatever is inside it; its own is the old one's.
    let mut new = piece.clone();
    let mut next = crate::create::next_id(canvas);
    let mut renamed = BTreeMap::new();
    renumber(&mut new, &mut next, &mut renamed, false);
    repoint(&mut new, &renamed);
    new.id = id;
    if !clip.image_files.is_empty() {
        renumber_images(&mut new, image_numbers);
    } else if clip.image_names != images {
        without_images(&mut new);
    }
    new.name.clone_from(&old.name);
    new.notes.clone_from(&old.notes);
    // How the old one was turned is where it was put, as its place is,
    // and not how it looked: words set sideways in the old one are wanted
    // sideways in the new (the owner, 5 December 2026). Any turn the piece
    // has in its stencil is its own and is kept as well. Shape for shape
    // only: a group is not turned. How a piece is turned over is part of
    // its outline (a triangle stood on its base), and stays the piece's.
    if old.as_shape().is_some() && new.as_shape().is_some() {
        new.rotation = (old.rotation + new.rotation).rem_euclid(360.0);
    }
    if let (GraphicKind::Shape(before), GraphicKind::Shape(after)) = (&old.kind, &mut new.kind)
        && before
            .text
            .rtf
            .as_deref()
            .is_some_and(|rtf| !diagrand_text::rtf::plain_text(rtf).trim().is_empty())
    {
        after.text.rtf.clone_from(&before.text.rtf);
        after.equation = before.equation;
    }
    // A picture in the old shape is what it held, as its words are, and
    // is in the new one too (the owner's rule, 5 December 2026), fitted,
    // faded and moved as it was. It is one of this document's own already,
    // so its number stands. A piece's own picture stays where the old
    // shape had none.
    if let (GraphicKind::Shape(before), GraphicKind::Shape(after)) = (&old.kind, &mut new.kind)
        && before.image.is_some()
    {
        after.image = before.image;
        after.image_opacity = before.image_opacity;
        after.image_sizing = before.image_sizing;
        after.image_scale = before.image_scale;
        after.image_offset = before.image_offset;
    }

    // What was inside the old one, which lines may have been joined to.
    let mut inside = BTreeSet::new();
    old.walk(0, &mut |inner: &Graphic, depth| {
        if depth > 0 {
            inside.insert(inner.id);
        }
    });
    let magnets = new.magnets.len() as i64;
    with_holder(canvas, id, |list, place| list[place] = Arc::new(new)).ok_or(
        CommandError::NoSuchGraphic {
            canvas: index,
            graphic: id,
        },
    )?;
    let mut lines = Vec::new();
    canvas.walk(|graphic, _| {
        if let Some(line) = graphic.as_line()
            && [&line.tail, &line.head].into_iter().flatten().any(|end| {
                inside.contains(&end.target)
                    || end.target == id && end.magnet.is_some_and(|magnet| magnet > magnets)
            })
        {
            lines.push(graphic.id);
        }
    });
    for line in lines {
        canvas.modify(line, |graphic| {
            if let GraphicKind::Line(line) = &mut graphic.kind {
                for end in [&mut line.tail, &mut line.head].into_iter().flatten() {
                    if inside.contains(&end.target) {
                        *end = diagrand_model::Connection::to(id);
                    } else if end.target == id && end.magnet.is_some_and(|magnet| magnet > magnets)
                    {
                        end.magnet = None;
                    }
                }
            }
        });
    }

    // How large it is: as much room as the old one had, the width times
    // the height of its box, in the proportions the piece has in its
    // stencil, to whole points (the owner's rule, 5 December 2026: a
    // piece is often a picture of something, a circle, a heart, a state,
    // and given the old box outright "the aspect ratio makes it
    // ridiculous"); or, with `own_size`, as large as it is in its stencil.
    // Always about the old middle. Then every line on it is aimed again.
    let room = was.width * was.height;
    let (width, height) = if own_size || now.width <= 0.0 || now.height <= 0.0 || room <= 0.0 {
        (now.width, now.height)
    } else {
        let proportion = now.width / now.height;
        (
            (room * proportion).sqrt().round().max(1.0),
            (room / proportion).sqrt().round().max(1.0),
        )
    };
    let middle = was.center();
    let frame = Rect::new(
        middle.x - width / 2.0,
        middle.y - height / 2.0,
        width,
        height,
    );
    let (_, mut changed) = if (width, height) == (now.width, now.height) {
        let by = Vec2::new(middle.x - now.center().x, middle.y - now.center().y);
        arrange::move_each(canvas, &[(id, by)])
    } else {
        arrange::set_bounds(canvas, index, id, frame)?
    };
    changed.insert(id);
    let mut all: BTreeSet<i64> = renamed.values().copied().collect();
    all.insert(id);
    // Not what did not move after all: a line aimed again at a shape in
    // the same frame runs as it did.
    Ok(arrange::settle(canvas, &changed)
        .into_iter()
        .filter(|effect| !all.contains(&effect.graphic) && effect.before != effect.after)
        .collect())
}

/// What putting a piece into a line did ([`insert`]).
pub(crate) struct Inserted {
    /// The IDs made: the piece's first, and the new line's last.
    pub made: Vec<i64>,
    /// What was done to the line.
    pub done: Vec<Effect>,
    /// What followed.
    pub followed: Vec<Effect>,
}

/// Puts what a clip holds into a line: a piece of a stencil, its middle at
/// `at`, or where the middle of the line is. The line then ends on the
/// piece, and a copy of it, with a new ID and no name, runs on from the
/// piece to what the line ended on: two lines alike, stroke, kind of route
/// and both arrowheads (the owner's design, 5 December 2026). The ends
/// that were there keep their magnets; the two new ends are joined to the
/// piece as a whole. Of the points the line passed through, those before
/// the piece stay with the line and those after it go to the copy, and a
/// point within the piece's box is taken out, the piece being what brings
/// the line there now. A label goes with the half it is on, as far along
/// that half as it was along the line. The piece is put on the layer the line is on, in front, and
/// not on the active one: it is a part of what the line is a part of.
/// `images` and `image_numbers` are as for [`paste`].
pub(crate) fn insert(
    canvas: &mut Canvas,
    index: usize,
    id: i64,
    clip: &Clip,
    at: Option<Point>,
    images: &[String],
    image_numbers: &BTreeMap<i64, i64>,
) -> Result<Inserted, CommandError> {
    let refused = |what: &str| CommandError::BadValue(what.to_owned());
    let old = arrange::movable(canvas, index, id)?.clone();
    let Some(line) = old.as_line() else {
        return Err(refused(&format!(
            "graphic #{id} is not a line: a piece goes into a line"
        )));
    };
    let (Some(&first), Some(&last)) = (line.points.first(), line.points.last()) else {
        return Err(refused(&format!("line #{id} has no ends")));
    };
    if line.points.len() < 2 {
        return Err(refused(&format!("line #{id} has no ends")));
    }
    let is_label = |graphic: &Graphic| {
        graphic
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some())
    };
    let mut pieces = clip
        .graphics
        .iter()
        .enumerate()
        .filter(|(_, graphic)| !is_label(graphic));
    let (Some((which, piece)), None) = (pieces.next(), pieces.next()) else {
        return Err(refused(
            "what goes into a line is one thing: one shape, or one group",
        ));
    };
    if piece.as_line().is_some() {
        return Err(refused("a line does not go into a line"));
    }
    let Some(now) = piece.bounds() else {
        return Err(refused("it has no place to be put"));
    };

    // Where the line runs now, before anything is changed.
    let routed = route(&old, canvas);
    let middle = match at {
        Some(at) if at.x.is_finite() && at.y.is_finite() => at,
        Some(_) => return Err(refused("a place must be two numbers")),
        None => routed
            .as_ref()
            .and_then(|routed| routed.label_center(0.5, 0.0))
            .unwrap_or_else(|| first.midpoint(last)),
    };
    // How far along the line the piece is, and each point it passes
    // through: by the route it takes, or, where it has none to be seen,
    // by the straight runs between its points.
    let straight = || {
        let mut path = kurbo::BezPath::new();
        path.move_to(first);
        for point in &line.points[1..] {
            path.line_to(*point);
        }
        path
    };
    let logical = match &routed {
        Some(routed) if routed.logical.elements().len() > 1 => routed.logical.clone(),
        _ => straight(),
    };
    let here = share_along(&logical, middle).unwrap_or(0.5);
    // Where each label is, on the line itself.
    let labels: Vec<(i64, Option<Point>, f64)> = labels_of(canvas, &BTreeSet::from([id]))
        .into_iter()
        .filter_map(|label| {
            let position = canvas.find(label)?.as_shape()?.label_of.as_ref()?.position;
            let on_line = routed
                .as_ref()
                .and_then(|routed| routed.label_center(position, 0.0));
            Some((label, on_line, position))
        })
        .collect();

    // The piece, put down.
    let by = Vec2::new(middle.x - now.center().x, middle.y - now.center().y);
    let layer = canvas
        .layers
        .iter()
        .position(|layer| layer.graphics.iter().any(|top| top.contains(id)))
        .ok_or(CommandError::NoSuchGraphic {
            canvas: index,
            graphic: id,
        })?;
    let (mut made, _) = paste_on(canvas, layer, clip, by, images, image_numbers)?;
    let piece = made[which];
    made.swap(0, which);
    let room = canvas.find(piece).and_then(|graphic| graphic.bounds());
    let within = |point: &Point| {
        room.is_some_and(|room| {
            point.x >= room.x
                && point.x <= room.x + room.width
                && point.y >= room.y
                && point.y <= room.y + room.height
        })
    };

    // The points before the piece and after it. A segment's handles, where
    // the line is a curve shaped by hand, stay with their segment; the two
    // new ends have none. Where a point is taken out they are all given
    // up, and the curve runs through its points as a new one would.
    let through = &line.points[1..line.points.len() - 1];
    let before = through
        .iter()
        .take_while(|point| share_along(&logical, **point).unwrap_or(0.0) < here)
        .count();
    let kept = |points: &[Point]| -> Vec<Point> {
        points
            .iter()
            .filter(|point| !within(point))
            .copied()
            .collect()
    };
    let (start, end) = (kept(&through[..before]), kept(&through[before..]));
    let whole = start.len() + end.len() == through.len();
    let handles = &line.control_points;
    let (start_handles, end_handles) =
        if whole && !handles.is_empty() && handles.len() == 2 * (line.points.len() - 1) {
            let none = Point::new(0.0, 0.0);
            let mut start_handles = handles[..2 * before].to_vec();
            start_handles.extend([handles[2 * before], none]);
            let mut end_handles = vec![none, handles[2 * before + 1]];
            end_handles.extend(&handles[2 * before + 2..]);
            (start_handles, end_handles)
        } else {
            (Vec::new(), Vec::new())
        };

    let mut next = old.clone();
    next.id = crate::create::next_id(canvas);
    next.name = None;
    let end_said = |end: &Option<diagrand_model::Connection>, at: Point| match end {
        Some(end) => format!("#{}", end.target),
        None => arrange::point_text(at),
    };
    let done = vec![Effect {
        graphic: id,
        property: "head",
        before: end_said(&line.head, last),
        after: format!("#{piece}"),
    }];
    if let GraphicKind::Line(copy) = &mut next.kind {
        copy.tail = Some(diagrand_model::Connection::to(piece));
        copy.points = std::iter::once(middle).chain(end).collect();
        copy.points.push(last);
        copy.control_points = end_handles;
        copy.forget_route();
    }
    let copy = next.id;
    canvas.modify(id, |graphic| {
        if let GraphicKind::Line(line) = &mut graphic.kind {
            line.head = Some(diagrand_model::Connection::to(piece));
            line.points = std::iter::once(first).chain(start).collect();
            line.points.push(middle);
            line.control_points = start_handles;
            line.forget_route();
        }
    });
    with_holder(canvas, id, |list, place| {
        list.insert(place + 1, Arc::new(next));
    })
    .ok_or(CommandError::NoSuchGraphic {
        canvas: index,
        graphic: id,
    })?;
    made.push(copy);

    // Each label to the half it is on, **as far along that half as it
    // was along the whole line** (the owner's rule, 5 December 2026: a
    // label just past the middle of the line, with the piece put down at
    // the middle, is just past the middle of the second half; kept where
    // it was, "labels will tend to get buried on C"). One at the very
    // place the piece is goes to the first half: what is said of a line
    // is most often said of its leaving.
    let mut changed = BTreeSet::from([piece, id, copy]);
    for (label, on_line, position) in labels {
        let after = match on_line {
            Some(on_line) => share_along(&logical, on_line).unwrap_or(position) > here + 1e-6,
            None => position > 0.5,
        };
        if after {
            canvas.modify(label, |graphic| {
                if let GraphicKind::Shape(shape) = &mut graphic.kind
                    && let Some(attached) = &mut shape.label_of
                {
                    attached.line = copy;
                }
            });
        }
        changed.insert(label);
    }
    let all: BTreeSet<i64> = made.iter().copied().collect();
    let followed = arrange::settle(canvas, &changed)
        .into_iter()
        .filter(|effect| !all.contains(&effect.graphic) && effect.before != effect.after)
        .collect();
    Ok(Inserted {
        made,
        done,
        followed,
    })
}

/// The middles of two things that may exchange places: neither a line nor
/// a line's label, which have no place of their own; not the same thing;
/// and neither inside the other.
pub(crate) fn swappable(
    canvas: &Canvas,
    index: usize,
    first: i64,
    second: i64,
) -> Result<(Point, Point), CommandError> {
    let refused = |what: String| CommandError::BadValue(what);
    if first == second {
        return Err(refused("two different things exchange places".to_owned()));
    }
    let middle = |id: i64| -> Result<Point, CommandError> {
        let graphic = arrange::editable(canvas, index, id)?;
        let label = graphic
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some());
        match graphic.bounds() {
            Some(bounds) if graphic.as_line().is_none() && !label => Ok(bounds.center()),
            _ => Err(refused(format!(
                "graphic #{id} has no place to exchange: a line goes where its ends are, and a \
                 label where its line is"
            ))),
        }
    };
    let middles = (middle(first)?, middle(second)?);
    let inside = |outer: i64, inner: i64| canvas.find(outer).is_some_and(|g| g.contains(inner));
    if inside(first, second) || inside(second, first) {
        return Err(refused(format!(
            "graphics #{first} and #{second} cannot exchange places: one is inside the other"
        )));
    }
    Ok(middles)
}

/// Has two things exchange places: the middle of each goes where the
/// other's was, **and each takes over the lines that were joined to the
/// other**, so that every line runs where it ran and the two things have
/// changed places in whatever the lines say (the owner's rule, 6 December
/// 2026: "The lines are not properly disconnected from A and reconnected
/// with B"; at first each kept its own lines, which followed it across
/// the canvas and crossed). A line's end keeps the magnet it was on where
/// the thing it now joins has one of that number; an end that was on
/// something inside a group joins the other thing as a whole. A line that
/// is itself inside one of the two, or runs from one part of it to
/// another, is a part of it, and goes with it as it is. Returns what was
/// done, and what followed.
pub(crate) fn swap(
    canvas: &mut Canvas,
    index: usize,
    first: i64,
    second: i64,
) -> Result<(Vec<Effect>, Vec<Effect>), CommandError> {
    let (a, b) = swappable(canvas, index, first, second)?;
    // What is inside each, and how many magnets each has.
    let within = |id: i64| {
        let mut inside = BTreeSet::new();
        if let Some(graphic) = canvas.find(id) {
            graphic.walk(0, &mut |inner: &Graphic, depth| {
                if depth > 0 {
                    inside.insert(inner.id);
                }
            });
        }
        inside
    };
    let (in_first, in_second) = (within(first), within(second));
    let magnets = |id: i64| {
        canvas
            .find(id)
            .map_or(0, |graphic| graphic.magnets.len() as i64)
    };
    let (first_magnets, second_magnets) = (magnets(first), magnets(second));
    // Every end of a line that is on one of the two, or on something
    // inside it: found before anything is changed, so that none is
    // changed twice.
    enum Onto {
        /// The other thing, on the magnet of the same number if it has
        /// one.
        Itself(i64, i64),
        /// The other thing as a whole.
        Whole(i64),
    }
    let mut ends: Vec<(i64, bool, Onto)> = Vec::new();
    canvas.walk(|graphic, _| {
        let Some(line) = graphic.as_line() else {
            return;
        };
        if in_first.contains(&graphic.id) || in_second.contains(&graphic.id) {
            return;
        }
        // Nor is a line from one part of a thing to another part of it
        // the other's to take: it goes with what it joins.
        let of = |end: &Option<diagrand_model::Connection>| {
            let target = end.as_ref()?.target;
            if target == first || in_first.contains(&target) {
                Some(first)
            } else if target == second || in_second.contains(&target) {
                Some(second)
            } else {
                None
            }
        };
        if of(&line.tail).is_some() && of(&line.tail) == of(&line.head) {
            return;
        }
        for (is_head, end) in [(false, &line.tail), (true, &line.head)] {
            let Some(end) = end else { continue };
            let onto = if end.target == first {
                Onto::Itself(second, second_magnets)
            } else if end.target == second {
                Onto::Itself(first, first_magnets)
            } else if in_first.contains(&end.target) {
                Onto::Whole(second)
            } else if in_second.contains(&end.target) {
                Onto::Whole(first)
            } else {
                continue;
            };
            ends.push((graphic.id, is_head, onto));
        }
    });

    let by = Vec2::new(b.x - a.x, b.y - a.y);
    let (mut done, mut changed) =
        arrange::move_each(canvas, &[(first, by), (second, Vec2::new(-by.x, -by.y))]);
    for (line, is_head, onto) in ends {
        let mut said = None;
        canvas.modify(line, |graphic| {
            let GraphicKind::Line(line) = &mut graphic.kind else {
                return;
            };
            let end = if is_head {
                &mut line.head
            } else {
                &mut line.tail
            };
            let Some(joined) = end else { return };
            let before = joined.target;
            match onto {
                Onto::Itself(other, magnets) => {
                    joined.target = other;
                    if joined.magnet.is_some_and(|magnet| magnet > magnets) {
                        joined.magnet = None;
                    }
                }
                Onto::Whole(other) => *joined = diagrand_model::Connection::to(other),
            }
            said = Some((before, joined.target));
            line.forget_route();
        });
        if let Some((before, after)) = said {
            done.push(Effect {
                graphic: line,
                property: if is_head { "head" } else { "tail" },
                before: format!("#{before}"),
                after: format!("#{after}"),
            });
            changed.insert(line);
        }
    }
    let moved = BTreeSet::from([first, second]);
    let followed = arrange::settle(canvas, &changed)
        .into_iter()
        .filter(|effect| !moved.contains(&effect.graphic) && effect.before != effect.after)
        .collect();
    Ok((done, followed))
}

/// How far along a path the place on it nearest a point is, by length,
/// from 0 at its start to 1 at its end. `None` for a path of no length.
fn share_along(path: &kurbo::BezPath, point: Point) -> Option<f64> {
    use kurbo::{ParamCurve as _, ParamCurveArclen as _, ParamCurveNearest as _};
    const ACCURACY: f64 = 0.01;
    let (mut total, mut best) = (0.0, None::<(f64, f64)>);
    for segment in path.segments() {
        let nearest = segment.nearest(point, ACCURACY);
        if best.is_none_or(|(distance, _)| nearest.distance_sq < distance) {
            let so_far = segment.subsegment(0.0..nearest.t).arclen(ACCURACY);
            best = Some((nearest.distance_sq, total + so_far));
        }
        total += segment.arclen(ACCURACY);
    }
    let (_, along) = best?;
    (total > 0.0).then(|| (along / total).clamp(0.0, 1.0))
}
