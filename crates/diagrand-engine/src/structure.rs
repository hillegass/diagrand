//! Changing how graphics are stacked and held together: their order front
//! to back, groups, and copies.
//!
//! None of this moves anything but a copy, so lines and labels need
//! settling only there.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use diagrand_geom::route;
use diagrand_model::{Canvas, Graphic, GraphicKind, Group, Point, Rect, Vec2};

use crate::arrange::{self, Effect};
use crate::session::CommandError;

/// Where in the order front to back graphics are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// In front of everything else on their layer, or in their group.
    Front,
    /// Behind everything else.
    Back,
    /// One step toward the front.
    Forward,
    /// One step toward the back.
    Backward,
}

/// The labels of some lines, wherever on the canvas they are.
fn labels_of(canvas: &Canvas, lines: &BTreeSet<i64>) -> Vec<i64> {
    let mut labels = Vec::new();
    canvas.walk(|graphic, _| {
        if let Some(label) = graphic.as_shape().and_then(|shape| shape.label_of.as_ref())
            && lines.contains(&label.line)
        {
            labels.push(graphic.id);
        }
    });
    labels
}

/// Runs `edit` on the list that directly holds a graphic, a layer's or a
/// group's, with the graphic's place in it.
fn with_holder<R>(
    canvas: &mut Canvas,
    id: i64,
    edit: impl FnOnce(&mut Vec<Arc<Graphic>>, usize) -> R,
) -> Option<R> {
    fn within<R>(
        list: &mut Vec<Arc<Graphic>>,
        id: i64,
        edit: impl FnOnce(&mut Vec<Arc<Graphic>>, usize) -> R,
    ) -> Option<R> {
        if let Some(place) = list.iter().position(|graphic| graphic.id == id) {
            return Some(edit(list, place));
        }
        let holder = list.iter_mut().find(|graphic| graphic.contains(id))?;
        match &mut Arc::make_mut(holder).kind {
            GraphicKind::Group(group) | GraphicKind::Table(group) => {
                within(&mut group.members, id, edit)
            }
            _ => None,
        }
    }
    let layer = canvas
        .layers
        .iter_mut()
        .find(|layer| layer.graphics.iter().any(|top| top.contains(id)))?;
    within(&mut Arc::make_mut(layer).graphics, id, edit)
}

/// Sends graphics forward or back among the others on their layer, or in
/// their group. The labels of a line go with it. Returns what changed
/// place, with each place counted from the back.
pub(crate) fn order(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    to: Depth,
) -> Result<Vec<Effect>, CommandError> {
    let mut chosen: Vec<i64> = Vec::new();
    for &id in ids {
        arrange::movable(canvas, index, id)?;
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    let mut selected: BTreeSet<i64> = chosen.iter().copied().collect();
    selected.extend(labels_of(canvas, &selected));

    fn reorder(list: &mut Vec<Arc<Graphic>>, selected: &BTreeSet<i64>, to: Depth) {
        let picked = |graphic: &Arc<Graphic>| selected.contains(&graphic.id);
        if list.iter().any(picked) {
            match to {
                Depth::Front | Depth::Back => {
                    let (mut chosen, mut others): (Vec<_>, Vec<_>) =
                        std::mem::take(list).into_iter().partition(picked);
                    if to == Depth::Front {
                        others.append(&mut chosen);
                        *list = others;
                    } else {
                        chosen.append(&mut others);
                        *list = chosen;
                    }
                }
                Depth::Forward => {
                    for place in (0..list.len().saturating_sub(1)).rev() {
                        if picked(&list[place]) && !picked(&list[place + 1]) {
                            list.swap(place, place + 1);
                        }
                    }
                }
                Depth::Backward => {
                    for place in 1..list.len() {
                        if picked(&list[place]) && !picked(&list[place - 1]) {
                            list.swap(place - 1, place);
                        }
                    }
                }
            }
        }
        for graphic in list.iter_mut() {
            let inside = selected
                .iter()
                .any(|&id| id != graphic.id && graphic.contains(id));
            if inside
                && let GraphicKind::Group(group) | GraphicKind::Table(group) =
                    &mut Arc::make_mut(graphic).kind
            {
                reorder(&mut group.members, selected, to);
            }
        }
    }

    let place = |canvas: &mut Canvas, id: i64| {
        with_holder(canvas, id, |list, place| {
            format!("{} of {}", place + 1, list.len())
        })
        .unwrap_or_default()
    };
    let before: Vec<String> = chosen.iter().map(|&id| place(canvas, id)).collect();
    for layer in &mut canvas.layers {
        let touched = layer
            .graphics
            .iter()
            .any(|top| selected.iter().any(|&id| top.contains(id)));
        if touched {
            reorder(&mut Arc::make_mut(layer).graphics, &selected, to);
        }
    }
    let mut effects = Vec::new();
    for (&id, before) in chosen.iter().zip(before) {
        let after = place(canvas, id);
        if after != before {
            effects.push(Effect {
                graphic: id,
                property: "order",
                before,
                after,
            });
        }
    }
    Ok(effects)
}

/// Makes one group of graphics that are on one layer and in no group. The
/// labels of lines among them go in with their lines. The group takes the
/// place, front to back, of the frontmost of them. Returns its ID.
/// Puts graphics into a group already there, in front of what is in it,
/// keeping their order among themselves; the labels of a line go with it.
/// What goes in must stand on a layer of its own, not be the group, and
/// the group stand on a layer too. Returns what went in.
pub(crate) fn into_group(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    group: i64,
) -> Result<Vec<i64>, CommandError> {
    let target = arrange::movable(canvas, index, group)?;
    if !matches!(target.kind, GraphicKind::Group(_)) {
        return Err(CommandError::BadValue(format!(
            "graphic #{group} is no group"
        )));
    }
    let on_top = |canvas: &Canvas, id: i64| {
        canvas
            .layers
            .iter()
            .any(|layer| layer.graphics.iter().any(|top| top.id == id))
    };
    if !on_top(canvas, group) {
        return Err(CommandError::BadValue(format!(
            "the group #{group} is inside another: put them in that"
        )));
    }
    let mut chosen: BTreeSet<i64> = BTreeSet::new();
    for &id in ids {
        arrange::movable(canvas, index, id)?;
        if id == group {
            return Err(CommandError::BadValue(format!(
                "the group #{group} cannot go into itself"
            )));
        }
        if !on_top(canvas, id) {
            return Err(CommandError::BadValue(format!(
                "graphic #{id} is inside a group already"
            )));
        }
        chosen.insert(id);
    }
    chosen.extend(labels_of(canvas, &chosen));
    // Taken off their layers, the layers furthest back first, each from
    // the back: so they keep their order among themselves.
    let mut taken: Vec<Arc<Graphic>> = Vec::new();
    for layer in canvas.layers.iter_mut().rev() {
        if !layer.graphics.iter().any(|top| chosen.contains(&top.id)) {
            continue;
        }
        let layer = Arc::make_mut(layer);
        let (going, staying): (Vec<_>, Vec<_>) = std::mem::take(&mut layer.graphics)
            .into_iter()
            .partition(|top| chosen.contains(&top.id));
        layer.graphics = staying;
        taken.extend(going);
    }
    let went: Vec<i64> = taken.iter().map(|graphic| graphic.id).collect();
    canvas.modify(group, |graphic| {
        if let GraphicKind::Group(group) = &mut graphic.kind {
            group.members.extend(taken);
        }
    });
    Ok(went)
}

pub(crate) fn group(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    name: Option<&str>,
) -> Result<i64, CommandError> {
    let mut chosen: BTreeSet<i64> = BTreeSet::new();
    for &id in ids {
        arrange::movable(canvas, index, id)?;
        chosen.insert(id);
    }
    if chosen.len() < 2 {
        return Err(CommandError::BadValue(
            "a group takes at least two objects".into(),
        ));
    }
    let mut layers = BTreeSet::new();
    for &id in &chosen {
        let layer = canvas
            .layers
            .iter()
            .position(|layer| layer.graphics.iter().any(|top| top.id == id));
        match layer {
            Some(layer) => {
                layers.insert(layer);
            }
            None => {
                let holder = canvas
                    .graphics()
                    .find(|top| top.contains(id))
                    .map_or(0, |top| top.id);
                return Err(CommandError::BadValue(format!(
                    "graphic #{id} is inside the group #{holder}: group that, or ungroup it \
                     first"
                )));
            }
        }
    }
    let Some(&layer) = layers.first().filter(|_| layers.len() == 1) else {
        return Err(CommandError::BadValue(
            "objects on different layers cannot be put in one group".into(),
        ));
    };
    chosen.extend(labels_of(canvas, &chosen));

    let id = crate::create::next_id(canvas);
    let list = &mut Arc::make_mut(&mut canvas.layers[layer]).graphics;
    let (members, mut others): (Vec<_>, Vec<_>) = std::mem::take(list)
        .into_iter()
        .enumerate()
        .partition(|(_, graphic)| chosen.contains(&graphic.id));
    // Where the frontmost member was, less the members that were behind it.
    let front = members.last().map_or(0, |(place, _)| *place);
    let at = (front + 1).saturating_sub(members.len());
    let members: Vec<Arc<Graphic>> = members.into_iter().map(|(_, graphic)| graphic).collect();
    let mut made = Graphic::new(
        id,
        GraphicKind::Group(Group {
            members,
            connects_as_one: false,
        }),
    );
    made.name = name.filter(|name| !name.is_empty()).map(str::to_owned);
    let mut rebuilt: Vec<Arc<Graphic>> = others.drain(..).map(|(_, graphic)| graphic).collect();
    rebuilt.insert(at.min(rebuilt.len()), Arc::new(made));
    *list = rebuilt;
    Ok(id)
}

/// Takes groups apart: each is replaced, where it was, by what was in it.
/// Returns the IDs of the groups that are gone.
pub(crate) fn ungroup(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
) -> Result<Vec<i64>, CommandError> {
    let mut chosen: Vec<i64> = Vec::new();
    for &id in ids {
        let graphic = arrange::editable(canvas, index, id)?;
        match &graphic.kind {
            GraphicKind::Group(_) => {}
            GraphicKind::Table(_) => {
                return Err(CommandError::BadValue(format!(
                    "graphic #{id} is a table, and its cells stay together"
                )));
            }
            _ => {
                return Err(CommandError::BadValue(format!(
                    "graphic #{id} is not a group"
                )));
            }
        }
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    // A line attached to the group itself would be left attached to
    // nothing.
    let mut attached = None;
    canvas.walk(|graphic, _| {
        if let Some(line) = graphic.as_line() {
            for end in [&line.tail, &line.head].into_iter().flatten() {
                if chosen.contains(&end.target) && attached.is_none() {
                    attached = Some((graphic.id, end.target));
                }
            }
        }
    });
    if let Some((line, group)) = attached {
        return Err(CommandError::BadValue(format!(
            "line #{line} is attached to the group #{group} itself; delete the line or attach \
             it to something in the group first"
        )));
    }
    // The innermost first, so that a group inside a group being taken
    // apart is still where it is looked for.
    let mut order = chosen.clone();
    order.sort_by_key(|&id| {
        std::cmp::Reverse(
            chosen
                .iter()
                .filter(|&&other| {
                    other != id && canvas.find(other).is_some_and(|other| other.contains(id))
                })
                .count(),
        )
    });
    for id in order {
        with_holder(canvas, id, |list, place| {
            let members = list[place].members().to_vec();
            list.splice(place..=place, members);
        });
    }
    Ok(chosen)
}

/// Gives a graphic and everything in it new IDs, noting each change. Its
/// names go unless `keep_names` says otherwise: a name finds one object,
/// and a copy is found by its number.
fn renumber(
    graphic: &mut Graphic,
    next: &mut i64,
    renamed: &mut BTreeMap<i64, i64>,
    keep_names: bool,
) {
    renamed.insert(graphic.id, *next);
    graphic.id = *next;
    *next = next.saturating_add(1);
    if !keep_names {
        graphic.name = None;
    }
    if let GraphicKind::Group(group) | GraphicKind::Table(group) = &mut graphic.kind {
        for member in &mut group.members {
            renumber(Arc::make_mut(member), next, renamed, keep_names);
        }
    }
}

/// Points a copy's lines and labels at the copies of what they were
/// attached to, where those were copied too.
fn repoint(graphic: &mut Graphic, renamed: &BTreeMap<i64, i64>) {
    match &mut graphic.kind {
        GraphicKind::Line(line) => {
            for end in [&mut line.tail, &mut line.head].into_iter().flatten() {
                if let Some(&copy) = renamed.get(&end.target) {
                    end.target = copy;
                }
            }
        }
        GraphicKind::Shape(shape) => {
            if let Some(label) = &mut shape.label_of
                && let Some(&copy) = renamed.get(&label.line)
            {
                label.line = copy;
            }
        }
        GraphicKind::Group(group) | GraphicKind::Table(group) => {
            for member in &mut group.members {
                repoint(Arc::make_mut(member), renamed);
            }
        }
        GraphicKind::Other(_) => {}
    }
}

/// Copies graphics, and puts each copy in front of the others where its
/// original is, moved by a distance. The labels of a copied line are
/// copied with it. A copied line stays attached to what its original is
/// attached to, unless that was copied as well: then it joins the copies.
/// Copies have no names. Returns the IDs of the copies, and what followed.
pub(crate) fn duplicate(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    by: Vec2,
) -> Result<(Vec<i64>, Vec<Effect>), CommandError> {
    if !(by.x.is_finite() && by.y.is_finite()) {
        return Err(CommandError::BadValue("a distance must be a number".into()));
    }
    let mut chosen: Vec<i64> = Vec::new();
    for &id in ids {
        arrange::movable(canvas, index, id)?;
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    // Not what is inside another of them: it is copied with that.
    let top: Vec<i64> = chosen
        .iter()
        .copied()
        .filter(|&id| {
            !chosen
                .iter()
                .any(|&other| other != id && canvas.find(other).is_some_and(|o| o.contains(id)))
        })
        .collect();
    // The lines among them, at any depth, and so their labels.
    let mut lines = BTreeSet::new();
    for &id in &top {
        if let Some(graphic) = canvas.find(id) {
            graphic.walk(0, &mut |inner: &Graphic, _| {
                if inner.as_line().is_some() {
                    lines.insert(inner.id);
                }
            });
        }
    }
    let labels: Vec<i64> = labels_of(canvas, &lines)
        .into_iter()
        .filter(|label| {
            !top.iter()
                .any(|&id| canvas.find(id).is_some_and(|g| g.contains(*label)))
        })
        .collect();

    let mut next = crate::create::next_id(canvas);
    let mut renamed = BTreeMap::new();
    let mut copies: Vec<(i64, Graphic)> = Vec::new();
    for &id in top.iter().chain(&labels) {
        let Some(original) = canvas.find(id) else {
            continue;
        };
        let mut copy = original.clone();
        renumber(&mut copy, &mut next, &mut renamed, false);
        copies.push((id, copy));
    }
    let mut made = Vec::new();
    let mut moves = Vec::new();
    let mut copied_lines = BTreeSet::new();
    for (original, mut copy) in copies {
        repoint(&mut copy, &renamed);
        copy.walk(0, &mut |inner: &Graphic, _| {
            if inner.as_line().is_some() {
                copied_lines.insert(inner.id);
            }
        });
        let id = copy.id;
        let is_label = copy
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some());
        with_holder(canvas, original, |list, _| list.push(Arc::new(copy)));
        made.push(id);
        if !is_label {
            moves.push((id, by));
        }
    }
    let (_, mut changed) = arrange::move_each(canvas, &moves);
    if by != Vec2::ZERO {
        changed.extend(copied_lines);
    }
    let all: BTreeSet<i64> = renamed.values().copied().collect();
    let followed = arrange::settle(canvas, &changed)
        .into_iter()
        .filter(|effect| !all.contains(&effect.graphic))
        .collect();
    Ok((made, followed))
}

/// Graphics taken from a canvas to be put somewhere else: what Copy holds
/// until Paste. It stands by itself, needing nothing of the canvas it came
/// from: a line that was attached to something not taken with it has that
/// end let go, where it met what it was attached to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Clip {
    /// Back to front, with the IDs they had where they came from.
    graphics: Vec<Graphic>,
    /// The names of the image files of the document they came from, which
    /// the shapes among them refer to by number.
    image_names: Vec<String>,
    /// The image files its shapes are filled with, if they come with it:
    /// each by the number its shapes name it by, with what its file's
    /// name ends in and its bytes. Where there are any, they are added to
    /// whatever document the clip is pasted in.
    image_files: BTreeMap<i64, (String, Arc<Vec<u8>>)>,
    /// Whether what it holds keeps its names when it is pasted: for
    /// pieces put into a stencil, which are called by them.
    keeps_names: bool,
}

impl Clip {
    /// Whether there is nothing in it.
    pub fn is_empty(&self) -> bool {
        self.graphics.is_empty()
    }

    /// How many graphics it holds, a group counting as one and a label
    /// with its line.
    pub fn len(&self) -> usize {
        self.graphics
            .iter()
            .filter(|graphic| {
                !graphic
                    .as_shape()
                    .is_some_and(|shape| shape.label_of.is_some())
            })
            .count()
    }

    /// The box round everything in it, where it was copied from: what
    /// whoever puts it at a place of their choosing reckons from. The
    /// labels of its lines are left out, going where their lines go.
    pub fn bounds(&self) -> Option<Rect> {
        self.graphics
            .iter()
            .filter(|graphic| {
                !graphic
                    .as_shape()
                    .is_some_and(|shape| shape.label_of.is_some())
            })
            .filter_map(|graphic| graphic.bounds())
            .reduce(|all, bounds| all.union(&bounds))
    }

    /// The same carrying the image files its shapes are filled with, so
    /// that they go with it into another document: found among the files
    /// of the document it came from (`files`, by their names, `image7.png`
    /// being picture 7) and among the pictures added to that document
    /// since it was read (`added`). A shape whose picture is found in
    /// neither loses it when pasted elsewhere.
    pub fn with_image_files(
        mut self,
        files: &BTreeMap<String, Vec<u8>>,
        added: &BTreeMap<String, Arc<Vec<u8>>>,
    ) -> Self {
        let mut wanted = BTreeSet::new();
        for graphic in &self.graphics {
            graphic.walk(0, &mut |inner: &Graphic, _| {
                if let Some(number) = inner.as_shape().and_then(|shape| shape.image) {
                    wanted.insert(number);
                }
            });
        }
        // A file's name may be given with the folders it sits in.
        let parts = |name: &str| -> Option<(i64, String)> {
            let file = name.rsplit('/').next()?;
            let (stem, extension) = file.split_once('.')?;
            Some((
                stem.strip_prefix("image")?.parse().ok()?,
                extension.to_owned(),
            ))
        };
        for (name, bytes) in added {
            if let Some((number, extension)) = parts(name)
                && wanted.contains(&number)
            {
                self.image_files.insert(number, (extension, bytes.clone()));
            }
        }
        for (name, bytes) in files {
            if let Some((number, extension)) = parts(name)
                && wanted.contains(&number)
                && !self.image_files.contains_key(&number)
            {
                self.image_files
                    .insert(number, (extension, Arc::new(bytes.clone())));
            }
        }
        self
    }

    /// The same keeping its names when it is pasted.
    pub fn keeping_names(mut self) -> Self {
        self.keeps_names = true;
        self
    }

    /// The image files it carries: for whoever pastes it to add to the
    /// document it is pasted in.
    pub(crate) fn image_files(&self) -> &BTreeMap<i64, (String, Arc<Vec<u8>>)> {
        &self.image_files
    }
}

/// Takes a copy of graphics off a canvas, changing nothing. The labels of
/// a line go with it; a label asked for by itself is left behind, since it
/// is nothing without its line. `images` is the document's list of images.
pub fn copy(
    canvas: &Canvas,
    index: usize,
    ids: &[i64],
    images: &[String],
) -> Result<Clip, CommandError> {
    let mut chosen: Vec<i64> = Vec::new();
    for &id in ids {
        let graphic = canvas.find(id).ok_or(CommandError::NoSuchGraphic {
            canvas: index,
            graphic: id,
        })?;
        let label = graphic
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some());
        if !label && !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    // Not what is inside another of them: it is copied with that.
    let top: Vec<i64> = chosen
        .iter()
        .copied()
        .filter(|&id| {
            !chosen
                .iter()
                .any(|&other| other != id && canvas.find(other).is_some_and(|o| o.contains(id)))
        })
        .collect();
    let mut lines = BTreeSet::new();
    let mut inside = BTreeSet::new();
    for &id in &top {
        if let Some(graphic) = canvas.find(id) {
            graphic.walk(0, &mut |inner: &Graphic, _| {
                inside.insert(inner.id);
                if inner.as_line().is_some() {
                    lines.insert(inner.id);
                }
            });
        }
    }
    let labels = labels_of(canvas, &lines)
        .into_iter()
        .filter(|label| !inside.contains(label));
    // In the order they are drawn, whatever order they were asked for in.
    let wanted: BTreeSet<i64> = top.iter().copied().chain(labels).collect();
    let mut graphics = Vec::new();
    for layer in canvas.layers.iter().rev() {
        for graphic in &layer.graphics {
            if wanted.contains(&graphic.id) {
                graphics.push(Graphic::clone(graphic));
            }
        }
    }
    // An end attached to what is not coming is let go where it shows.
    for graphic in &mut graphics {
        let ends = route(graphic, canvas).map(|routed| routed.between);
        let ends = ends.as_ref().map(|path| {
            let mut points = Vec::new();
            kurbo::flatten(path, 0.25, |element| {
                if let kurbo::PathEl::MoveTo(point) | kurbo::PathEl::LineTo(point) = element {
                    points.push(point);
                }
            });
            points
        });
        let GraphicKind::Line(line) = &mut graphic.kind else {
            continue;
        };
        let last = line.points.len().saturating_sub(1);
        let mut let_go = false;
        if line
            .tail
            .as_ref()
            .is_some_and(|tail| !inside.contains(&tail.target))
        {
            line.tail = None;
            if let Some(&shown) = ends.as_ref().and_then(|ends| ends.first()) {
                line.points[0] = shown;
            }
            let_go = true;
        }
        if line
            .head
            .as_ref()
            .is_some_and(|head| !inside.contains(&head.target))
        {
            line.head = None;
            if let Some(&shown) = ends.as_ref().and_then(|ends| ends.last()) {
                line.points[last] = shown;
            }
            let_go = true;
        }
        if let_go {
            line.forget_route();
        }
    }
    Ok(Clip {
        graphics,
        image_names: images.to_vec(),
        image_files: BTreeMap::new(),
        keeps_names: false,
    })
}

/// Puts what a clip holds on a canvas: on its active layer, in front, with
/// new IDs and no names, moved by a distance from where it was copied.
/// `images` is the list of images of the document it is put in: a shape's
/// picture is kept only where that is the list it was copied under, since
/// a picture is in a document's file and not in the shape; unless the clip
/// carries its image files, which whoever pastes it has then added to the
/// document, and `image_numbers` says what number each has there. Returns
/// the IDs made, and what followed.
pub(crate) fn paste(
    canvas: &mut Canvas,
    index: usize,
    clip: &Clip,
    by: Vec2,
    images: &[String],
    image_numbers: &BTreeMap<i64, i64>,
) -> Result<(Vec<i64>, Vec<Effect>), CommandError> {
    let layer = crate::create::active_layer(canvas, index)?;
    paste_on(canvas, layer, clip, by, images, image_numbers)
}

/// [`paste`], on a layer that is named.
fn paste_on(
    canvas: &mut Canvas,
    layer: usize,
    clip: &Clip,
    by: Vec2,
    images: &[String],
    image_numbers: &BTreeMap<i64, i64>,
) -> Result<(Vec<i64>, Vec<Effect>), CommandError> {
    if !(by.x.is_finite() && by.y.is_finite()) {
        return Err(CommandError::BadValue("a distance must be a number".into()));
    }
    let same_images = clip.image_names == images;
    let mut next = crate::create::next_id(canvas);
    let mut renamed = BTreeMap::new();
    let mut copies = clip.graphics.clone();
    for copy in &mut copies {
        renumber(copy, &mut next, &mut renamed, clip.keeps_names);
    }
    let mut made = Vec::new();
    let mut moves = Vec::new();
    let mut lines = BTreeSet::new();
    for mut copy in copies {
        repoint(&mut copy, &renamed);
        if !clip.image_files.is_empty() {
            renumber_images(&mut copy, image_numbers);
        } else if !same_images {
            without_images(&mut copy);
        }
        copy.walk(0, &mut |inner: &Graphic, _| {
            if inner.as_line().is_some() {
                lines.insert(inner.id);
            }
        });
        let is_label = copy
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some());
        made.push(copy.id);
        if !is_label {
            moves.push((copy.id, by));
        }
        crate::create::put(canvas, layer, copy);
    }
    let (_, mut changed) = arrange::move_each(canvas, &moves);
    // Every line is routed afresh: what it was routed round is not here.
    changed.extend(lines);
    let all: BTreeSet<i64> = renamed.values().copied().collect();
    let followed = arrange::settle(canvas, &changed)
        .into_iter()
        .filter(|effect| !all.contains(&effect.graphic))
        .collect();
    Ok((made, followed))
}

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

/// Gives every shape of a graphic its picture's number in the document it
/// now is in; a shape whose picture did not come loses it.
fn renumber_images(graphic: &mut Graphic, image_numbers: &BTreeMap<i64, i64>) {
    match &mut graphic.kind {
        GraphicKind::Shape(shape) => {
            shape.image = shape.image.and_then(|was| image_numbers.get(&was).copied());
        }
        GraphicKind::Group(group) | GraphicKind::Table(group) => {
            for member in &mut group.members {
                renumber_images(Arc::make_mut(member), image_numbers);
            }
        }
        _ => {}
    }
}

/// Takes the picture out of every shape of a graphic.
fn without_images(graphic: &mut Graphic) {
    match &mut graphic.kind {
        GraphicKind::Shape(shape) => shape.image = None,
        GraphicKind::Group(group) | GraphicKind::Table(group) => {
            for member in &mut group.members {
                without_images(Arc::make_mut(member));
            }
        }
        _ => {}
    }
}
