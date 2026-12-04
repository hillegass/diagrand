//! What differs between two documents, said as a person would say it: what
//! was added, taken away, moved, restyled, joined to something else.
//!
//! Canvases are paired by their IDs, layers by their names and graphics by
//! their IDs, so this is for two versions of one document. Two documents
//! that only look alike will be reported as everything gone and everything
//! new.
//!
//! What is compared of a graphic is its kind, its place and size, every
//! property in the table ([`crate::properties`]), the ends and middle
//! points of a line, which layer and group it is in, and its order among
//! the others. A graphic that differs in some other way (a route that
//! followed a shape, a note, data the model keeps but does not name) is
//! reported as differing, without saying how: [`Change::Other`].

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;

use diagrand_model::{Canvas, CanvasSizing, Connection, Document, Graphic, GraphicKind, Point};

use crate::arrange::{number, point_text};
use crate::properties::PROPERTIES;

/// What differs between two documents.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Diff {
    /// Every canvas of either document, in the order of the second, with
    /// those only the first has after them.
    pub canvases: Vec<CanvasDiff>,
}

impl Diff {
    /// Whether nothing was found to differ.
    pub fn is_empty(&self) -> bool {
        self.canvases
            .iter()
            .all(|canvas| canvas.was.is_some() && canvas.now.is_some() && canvas.changes.is_empty())
    }
}

/// What differs about one canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasDiff {
    /// Where it is in the first document, from 0, if it is there.
    pub was: Option<usize>,
    /// Where it is in the second.
    pub now: Option<usize>,
    /// What differs, for a canvas both have: the canvas itself, then its
    /// layers, then what was taken away, what was added and what changed.
    pub changes: Vec<Change>,
}

/// One difference.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Something about the canvas itself: its `name` or its `size`.
    Canvas {
        what: &'static str,
        before: String,
        after: String,
    },
    /// A layer only the second has, by name.
    LayerAdded(String),
    /// A layer only the first has.
    LayerRemoved(String),
    /// Something about a layer both have: `name`, `visible`, `locked`,
    /// `prints`. `layer` is its place in the second, from 0 at the front.
    Layer {
        layer: usize,
        what: &'static str,
        before: String,
        after: String,
    },
    /// The layers both have are in another order.
    LayersReordered,
    /// A graphic only the second has. One inside a group that is itself
    /// new is not listed apart from its group.
    Added(i64),
    /// A graphic only the first has.
    Removed(i64),
    /// Something about a graphic both have. `what` is the name of a
    /// property, or `position`, `size`, `tail at` and `head at` (what an
    /// end of a line is on, or where it is: `tail` and `head` are the
    /// arrowheads), `via` (a line's middle points), `layer` (by name) or
    /// `group`. A side is `None` where there is nothing: no group, no
    /// middle points.
    Set {
        graphic: i64,
        what: &'static str,
        before: Option<String>,
        after: Option<String>,
    },
    /// A graphic is somewhere else in the order of its layer or its group:
    /// now just in front of another, or at the back.
    Reordered {
        graphic: i64,
        in_front_of: Option<i64>,
    },
    /// A graphic differs in a way none of the above names.
    Other(i64),
}

/// Pairs the things of two lists that have the same key. Where a key is
/// in a list twice, nothing can be told apart by it, and the lists are
/// paired by place.
fn paired<K: Eq + Hash>(a: &[K], b: &[K]) -> Vec<(usize, usize)> {
    let unique = |keys: &[K]| keys.iter().collect::<HashSet<_>>().len() == keys.len();
    if !unique(a) || !unique(b) {
        return (0..a.len().min(b.len())).map(|at| (at, at)).collect();
    }
    let places: HashMap<&K, usize> = b.iter().enumerate().map(|(at, key)| (key, at)).collect();
    a.iter()
        .enumerate()
        .filter_map(|(at, key)| Some((at, *places.get(key)?)))
        .collect()
}

/// What differs between two documents: what the second has that the first
/// had not, and so on.
pub fn diff(a: &Document, b: &Document) -> Diff {
    let ids = |document: &Document| -> Vec<i64> {
        document.canvases.iter().map(|canvas| canvas.id).collect()
    };
    let pairs = paired(&ids(a), &ids(b));
    let mut canvases = Vec::new();
    for (now, canvas) in b.canvases.iter().enumerate() {
        let was = pairs.iter().find(|pair| pair.1 == now).map(|pair| pair.0);
        canvases.push(CanvasDiff {
            was,
            now: Some(now),
            changes: was.map_or_else(Vec::new, |was| canvas_diff(&a.canvases[was], canvas)),
        });
    }
    for was in 0..a.canvases.len() {
        if pairs.iter().all(|pair| pair.0 != was) {
            canvases.push(CanvasDiff {
                was: Some(was),
                now: None,
                changes: Vec::new(),
            });
        }
    }
    Diff { canvases }
}

/// A canvas's size as a listing gives it.
fn size_of(canvas: &Canvas) -> String {
    let sizing = match canvas.sizing() {
        CanvasSizing::Fixed => "fixed".to_owned(),
        CanvasSizing::Flexible => "flexible".to_owned(),
        CanvasSizing::Infinite => "infinite".to_owned(),
        CanvasSizing::Other(code) => format!("sizing {code}"),
    };
    match canvas.size {
        Some(size) => format!("{}×{} {sizing}", number(size.width), number(size.height)),
        None => sizing,
    }
}

fn yes_no(value: bool) -> String {
    if value { "yes" } else { "no" }.to_owned()
}

/// Where a graphic is on its canvas.
struct Placed<'a> {
    graphic: &'a Graphic,
    /// The group or table it is in, if it is in one.
    parent: Option<i64>,
    /// The layer it is on, from 0 at the front.
    layer: usize,
}

/// Every graphic of a canvas by its ID, and the IDs back to front. Where
/// two have one ID, the one further back is kept.
fn placed(canvas: &Canvas) -> (HashMap<i64, Placed<'_>>, Vec<i64>) {
    fn visit<'a>(
        graphic: &'a Graphic,
        parent: Option<i64>,
        layer: usize,
        found: &mut HashMap<i64, Placed<'a>>,
        order: &mut Vec<i64>,
    ) {
        if found.contains_key(&graphic.id) {
            return;
        }
        found.insert(
            graphic.id,
            Placed {
                graphic,
                parent,
                layer,
            },
        );
        order.push(graphic.id);
        for member in graphic.members() {
            visit(member, Some(graphic.id), layer, found, order);
        }
    }
    let (mut found, mut order) = (HashMap::new(), Vec::new());
    for (index, layer) in canvas.layers.iter().enumerate().rev() {
        for graphic in &layer.graphics {
            visit(graphic, None, index, &mut found, &mut order);
        }
    }
    (found, order)
}

/// Whether two graphics are the same kind of thing, so that it makes sense
/// to say what changed about one. A shape that became a line did not
/// change: one thing went and another came.
fn same_kind(a: &Graphic, b: &Graphic) -> bool {
    match (&a.kind, &b.kind) {
        (GraphicKind::Shape(a), GraphicKind::Shape(b)) => {
            a.label_of.is_some() == b.label_of.is_some() && a.image.is_some() == b.image.is_some()
        }
        (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// One end of a line: what it is on, or where it is.
fn end(connection: Option<&Connection>, point: Option<&Point>) -> Option<String> {
    match (connection, point) {
        (Some(connection), _) => Some(match connection.magnet {
            Some(magnet) => format!("#{} magnet {magnet}", connection.target),
            None => format!("#{}", connection.target),
        }),
        (None, Some(point)) => Some(point_text(*point)),
        (None, None) => None,
    }
}

/// What differs about one graphic that both canvases have, apart from
/// where it is among the others.
fn graphic_diff(a: &Graphic, b: &Graphic, changes: &mut Vec<Change>) {
    let id = b.id;
    let mut set = |what: &'static str, before: Option<String>, after: Option<String>| {
        if before != after {
            changes.push(Change::Set {
                graphic: id,
                what,
                before,
                after,
            });
        }
    };
    let read = |graphic: &Graphic, name: &str| {
        crate::properties::find(name).and_then(|property| property.read(graphic))
    };
    // A line is where its ends are, and those are told below.
    if a.as_line().is_none() {
        let both = |graphic: &Graphic, first: &str, second: &str, between: &str| {
            let (first, second) = (read(graphic, first)?, read(graphic, second)?);
            Some(format!("{first}{between}{second}"))
        };
        let position = |graphic: &Graphic| both(graphic, "x", "y", ",").map(|at| format!("({at})"));
        set("position", position(a), position(b));
        let size = |graphic: &Graphic| both(graphic, "width", "height", "×");
        set("size", size(a), size(b));
    }
    for property in PROPERTIES {
        if !matches!(property.name, "x" | "y" | "width" | "height") {
            set(property.name, property.read(a), property.read(b));
        }
    }
    if let (Some(a), Some(b)) = (a.as_line(), b.as_line()) {
        set(
            "tail at",
            end(a.tail.as_ref(), a.points.first()),
            end(b.tail.as_ref(), b.points.first()),
        );
        set(
            "head at",
            end(a.head.as_ref(), a.points.last()),
            end(b.head.as_ref(), b.points.last()),
        );
        let via = |points: &[Point]| {
            let middle = points.get(1..points.len().saturating_sub(1))?;
            (!middle.is_empty()).then(|| {
                let points: Vec<String> = middle.iter().map(|point| point_text(*point)).collect();
                points.join(" ")
            })
        };
        set("via", via(&a.points), via(&b.points));
    }
}

/// The places in a list of numbers, no two the same, of a longest run that
/// only rises: what can be said to have stayed where it was when the rest
/// was moved about.
fn rising(numbers: &[usize]) -> HashSet<usize> {
    // The place of the last of the best run of each length, and for each
    // place the one before it in its run.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; numbers.len()];
    for (at, number) in numbers.iter().enumerate() {
        let length = ends.partition_point(|end| numbers[*end] < *number);
        before[at] = length.checked_sub(1).map(|shorter| ends[shorter]);
        if length == ends.len() {
            ends.push(at);
        } else {
            ends[length] = at;
        }
    }
    let mut kept = HashSet::new();
    let mut at = ends.last().copied();
    while let Some(place) = at {
        kept.insert(place);
        at = before[place];
    }
    kept
}

fn canvas_diff(a: &Canvas, b: &Canvas) -> Vec<Change> {
    let mut changes = Vec::new();
    if a.name != b.name {
        changes.push(Change::Canvas {
            what: "name",
            before: a.name.clone(),
            after: b.name.clone(),
        });
    }
    if size_of(a) != size_of(b) {
        changes.push(Change::Canvas {
            what: "size",
            before: size_of(a),
            after: size_of(b),
        });
    }

    // Layers are paired by name. A layer left over on each side that has
    // graphics of the other's on it is taken to be that layer renamed;
    // and so are those still left over, if there are as many on each side.
    let names =
        |canvas: &Canvas| -> Vec<String> { canvas.layers.iter().map(|l| l.name.clone()).collect() };
    let mut layers = paired(&names(a), &names(b));
    let left = |side: usize, count: usize, layers: &[(usize, usize)]| -> Vec<usize> {
        (0..count)
            .filter(|at| layers.iter().all(|pair| [pair.0, pair.1][side] != *at))
            .collect()
    };
    let on = |canvas: &Canvas, layer: usize| -> HashSet<i64> {
        let graphics = &canvas.layers[layer].graphics;
        graphics.iter().map(|graphic| graphic.id).collect()
    };
    // The likeliest pair first: the two with the most graphics in common.
    let mut alike: Vec<(usize, usize, usize)> = Vec::new();
    for was in left(0, a.layers.len(), &layers) {
        for now in left(1, b.layers.len(), &layers) {
            let shared = on(a, was).intersection(&on(b, now)).count();
            if shared > 0 {
                alike.push((shared, was, now));
            }
        }
    }
    alike.sort_unstable_by_key(|(shared, was, now)| (std::cmp::Reverse(*shared), *was, *now));
    for (_, was, now) in alike {
        if layers.iter().all(|pair| pair.0 != was && pair.1 != now) {
            layers.push((was, now));
        }
    }
    let (only_a, only_b) = (
        left(0, a.layers.len(), &layers),
        left(1, b.layers.len(), &layers),
    );
    if only_a.len() == only_b.len() {
        layers.extend(only_a.iter().copied().zip(only_b.iter().copied()));
    } else {
        for at in &only_a {
            changes.push(Change::LayerRemoved(a.layers[*at].name.clone()));
        }
        for at in &only_b {
            changes.push(Change::LayerAdded(b.layers[*at].name.clone()));
        }
    }
    layers.sort_unstable_by_key(|pair| pair.1);
    if layers.windows(2).any(|pair| pair[0].0 > pair[1].0) {
        changes.push(Change::LayersReordered);
    }
    for (was, now) in &layers {
        let (before, after) = (&a.layers[*was], &b.layers[*now]);
        let mut say = |what: &'static str, before: String, after: String| {
            if before != after {
                changes.push(Change::Layer {
                    layer: *now,
                    what,
                    before,
                    after,
                });
            }
        };
        say("name", before.name.clone(), after.name.clone());
        say("visible", yes_no(before.visible), yes_no(after.visible));
        say("locked", yes_no(before.locked), yes_no(after.locked));
        say("prints", yes_no(before.prints), yes_no(after.prints));
    }
    let layer_now: HashMap<usize, usize> = layers.iter().copied().collect();

    let (in_a, order_a) = placed(a);
    let (in_b, order_b) = placed(b);
    // Both have it, and it is the same kind of thing in both.
    let kept = |id: &i64| match (in_a.get(id), in_b.get(id)) {
        (Some(a), Some(b)) => same_kind(a.graphic, b.graphic),
        _ => false,
    };
    // What went and what came, less what went or came with its group.
    for id in order_a.iter().filter(|id| !kept(id)) {
        if !in_a[id].parent.is_some_and(|parent| !kept(&parent)) {
            changes.push(Change::Removed(*id));
        }
    }
    for id in order_b.iter().filter(|id| !kept(id)) {
        if !in_b[id].parent.is_some_and(|parent| !kept(&parent)) {
            changes.push(Change::Added(*id));
        }
    }

    // What stayed, in the order of the second. Its place among the others
    // is compared only with those that are still in the same layer or
    // group as it: `Some(group)`, or the layer.
    let mut together: BTreeMap<(Option<i64>, usize), Vec<i64>> = BTreeMap::new();
    for id in order_b.iter().filter(|id| kept(id)) {
        let (was, now) = (&in_a[id], &in_b[id]);
        let before = changes.len();
        graphic_diff(was.graphic, now.graphic, &mut changes);
        let same_layer = layer_now.get(&was.layer) == Some(&now.layer);
        if was.parent.is_none() && now.parent.is_none() && !same_layer {
            changes.push(Change::Set {
                graphic: *id,
                what: "layer",
                before: Some(a.layers[was.layer].name.clone()),
                after: Some(b.layers[now.layer].name.clone()),
            });
        }
        if was.parent != now.parent {
            let group = |parent: Option<i64>| parent.map(|parent| format!("#{parent}"));
            changes.push(Change::Set {
                graphic: *id,
                what: "group",
                before: group(was.parent),
                after: group(now.parent),
            });
        } else if now.parent.is_some() || same_layer {
            // In a group the layer says nothing more.
            let layer = if now.parent.is_some() { 0 } else { now.layer };
            together.entry((now.parent, layer)).or_default().push(*id);
        }
        // Something else about it, which has no name here. What holds
        // other graphics differs whenever one of them does, which says
        // nothing about it.
        if changes.len() == before
            && now.graphic.members().is_empty()
            && !was.graphic.written_alike(now.graphic)
        {
            changes.push(Change::Other(*id));
        }
    }

    // Order: within each layer or group, whatever is not part of the
    // longest run that kept its order has been moved.
    let place_a: HashMap<i64, usize> = order_a
        .iter()
        .enumerate()
        .map(|(at, id)| (*id, at))
        .collect();
    for ids in together.values() {
        let places: Vec<usize> = ids.iter().map(|id| place_a[id]).collect();
        let stayed = rising(&places);
        for (at, id) in ids.iter().enumerate() {
            if !stayed.contains(&at) {
                changes.push(Change::Reordered {
                    graphic: *id,
                    in_front_of: at.checked_sub(1).map(|behind| ids[behind]),
                });
            }
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_kept_its_order_is_the_longest_run_that_rises() {
        let kept = |numbers: &[usize]| {
            let mut kept: Vec<usize> = rising(numbers).into_iter().collect();
            kept.sort_unstable();
            kept
        };
        assert_eq!(kept(&[]), [] as [usize; 0]);
        assert_eq!(kept(&[0, 1, 2]), [0, 1, 2]);
        // The last was brought to the front of three: one thing moved.
        assert_eq!(kept(&[1, 2, 0]), [0, 1]);
        // The first was sent to the back.
        assert_eq!(kept(&[2, 0, 1]), [1, 2]);
        assert_eq!(kept(&[3, 0, 4, 1, 2]).len(), 3);
    }

    #[test]
    fn things_are_paired_by_key_or_failing_that_by_place() {
        assert_eq!(paired(&[1, 2, 3], &[3, 1]), [(0, 1), (2, 0)]);
        assert_eq!(paired(&[1, 1, 3], &[3, 1]), [(0, 0), (1, 1)]);
        assert_eq!(paired::<i64>(&[], &[3]), []);
    }
}
