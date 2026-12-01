//! Where a graphic is, relative to what is around it.
//!
//! A listing gives every graphic its place in numbers. This answers the
//! questions a look at the picture would: what is above it, how far, is it
//! lined up with it, what is it joined to, what is it inside.

use diagrand_model::{Canvas, Graphic, GraphicKind, Rect};

use crate::graph::Graph;

/// Which way one graphic lies from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
    AboveLeft,
    AboveRight,
    BelowLeft,
    BelowRight,
}

impl Side {
    /// Whether it is straight up, down or across: the two overlap when
    /// looked at from that side.
    pub fn is_square(self) -> bool {
        matches!(self, Self::Above | Self::Below | Self::Left | Self::Right)
    }
}

/// What of two graphics is lined up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Their left edges, or their tops.
    Low,
    Middle,
    /// Their right edges, or their bottoms.
    High,
}

/// How two graphics are lined up, or nearly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lined {
    pub edge: Edge,
    /// Where the subject's edge is: an x for something above or below, a y
    /// for something to the side.
    pub at: f64,
    /// How far from it the other's is. Nought when they are lined up.
    pub apart: f64,
}

/// Something beside the subject.
#[derive(Debug, Clone, PartialEq)]
pub struct Neighbour {
    pub id: i64,
    pub side: Side,
    /// The clear distance between the two.
    pub gap: f64,
    pub lined: Option<Lined>,
}

/// A line that joins the subject to something.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub line: i64,
    /// What is at the other end, if that end is attached.
    pub other: Option<i64>,
    /// Whether the line leaves the subject: the subject is at its tail.
    pub leaving: bool,
    /// The text of the labels on the line.
    pub labels: Vec<String>,
}

/// Where one graphic is among the others on its canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct Relations {
    pub id: i64,
    pub bounds: Rect,
    /// The groups it is a member of, the nearest first.
    pub groups: Vec<i64>,
    /// Graphics that are not its groups and whose bounds hold all of it.
    pub inside: Vec<i64>,
    /// Graphics that are not its members and that it holds all of.
    pub holds: Vec<i64>,
    /// Graphics it partly covers or is partly covered by, with the part
    /// they share.
    pub overlaps: Vec<(i64, Rect)>,
    /// What is beside it, side by side and the nearest first. Empty for a
    /// line.
    pub neighbours: Vec<Neighbour>,
    /// The lines that join it to other things. For a line, its own two
    /// ends.
    pub links: Vec<Link>,
}

/// How close to lined up counts as nearly, in points.
const NEAR: f64 = 3.0;

fn is_label(graphic: &Graphic) -> bool {
    graphic
        .as_shape()
        .is_some_and(|shape| shape.label_of.is_some())
}

fn holds(outer: &Rect, inner: &Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.max_x() <= outer.max_x()
        && inner.max_y() <= outer.max_y()
}

fn shared(a: &Rect, b: &Rect) -> Option<Rect> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let width = a.max_x().min(b.max_x()) - x;
    let height = a.max_y().min(b.max_y()) - y;
    (width > 0.0 && height > 0.0).then(|| Rect::new(x, y, width, height))
}

/// How two spans are lined up: by their low ends, their middles or their
/// high ends, whichever is exact, or failing that whichever is nearest
/// within reach.
fn lined(subject: (f64, f64), other: (f64, f64)) -> Option<Lined> {
    let candidates = [
        (
            Edge::Middle,
            (subject.0 + subject.1) / 2.0,
            (other.0 + other.1) / 2.0,
        ),
        (Edge::Low, subject.0, other.0),
        (Edge::High, subject.1, other.1),
    ];
    let exact = candidates
        .iter()
        .find(|(_, mine, theirs)| (mine - theirs).abs() <= 0.01);
    let nearest = candidates
        .iter()
        .min_by(|a, b| (a.1 - a.2).abs().total_cmp(&(b.1 - b.2).abs()));
    let (edge, mine, theirs) = *exact.or(nearest)?;
    let apart = (theirs - mine).abs();
    (apart <= NEAR).then_some(Lined {
        edge,
        at: mine,
        apart: if apart <= 0.01 { 0.0 } else { apart },
    })
}

/// The relations of the graphic `id` on a canvas. `None` if it is not
/// there, or has no place (an empty group).
pub fn relations(canvas: &Canvas, id: i64) -> Option<Relations> {
    let subject = canvas.find(id)?;
    let bounds = subject.bounds()?;

    // The groups it is in, and what it has in it.
    let mut groups = Vec::new();
    let mut members = Vec::new();
    for top in canvas.graphics() {
        let mut path: Vec<i64> = Vec::new();
        top.walk(0, &mut |graphic: &Graphic, depth| {
            path.truncate(depth);
            if graphic.id == id && groups.is_empty() {
                groups = path.iter().rev().copied().collect();
            }
            if path.contains(&id) {
                members.push(graphic.id);
            }
            path.push(graphic.id);
        });
    }

    let graph = Graph::of(canvas);
    let mut links = Vec::new();
    if let Some(line) = subject.as_line() {
        let labels = graph
            .edges
            .iter()
            .find(|edge| edge.line == id)
            .map(|edge| edge.labels.clone())
            .unwrap_or_default();
        for (connection, leaving) in [(&line.tail, false), (&line.head, true)] {
            links.push(Link {
                line: id,
                other: connection.as_ref().map(|connection| connection.target),
                leaving,
                labels: labels.clone(),
            });
        }
        return Some(Relations {
            id,
            bounds,
            groups,
            inside: Vec::new(),
            holds: Vec::new(),
            overlaps: Vec::new(),
            neighbours: Vec::new(),
            links,
        });
    }

    // Lines to and from it, or anything in it.
    let mine = |end: Option<i64>| end.is_some_and(|end| end == id || members.contains(&end));
    for edge in &graph.edges {
        for (here, there, leaving) in [(edge.tail, edge.head, true), (edge.head, edge.tail, false)]
        {
            if mine(here) && !mine(there) {
                links.push(Link {
                    line: edge.line,
                    other: there,
                    leaving,
                    labels: edge.labels.clone(),
                });
            }
        }
    }

    // What it is compared with: everything at the top of a layer that
    // shows, and, for a member of a group, the other members.
    let mut others: Vec<&Graphic> = Vec::new();
    for layer in canvas.layers.iter().rev().filter(|layer| layer.visible) {
        for top in &layer.graphics {
            if top.id != id && !groups.contains(&top.id) {
                others.push(top);
            }
        }
    }
    if let Some(parent) = groups.first().and_then(|parent| canvas.find(*parent))
        && let GraphicKind::Group(group) | GraphicKind::Table(group) = &parent.kind
    {
        for member in &group.members {
            if member.id != id {
                others.push(member);
            }
        }
    }

    let mut inside = Vec::new();
    let mut held = Vec::new();
    let mut overlaps = Vec::new();
    let mut neighbours = Vec::new();
    for other in others {
        if other.as_line().is_some() || is_label(other) {
            continue;
        }
        let Some(theirs) = other.bounds() else {
            continue;
        };
        if holds(&theirs, &bounds) && theirs != bounds {
            inside.push(other.id);
        } else if holds(&bounds, &theirs) {
            held.push(other.id);
        } else if let Some(part) = shared(&bounds, &theirs) {
            overlaps.push((other.id, part));
        } else {
            let right = theirs.x - bounds.max_x();
            let left = bounds.x - theirs.max_x();
            let below = theirs.y - bounds.max_y();
            let above = bounds.y - theirs.max_y();
            let across = right.max(left).max(0.0);
            let down = below.max(above).max(0.0);
            let side = match (across > 0.0, down > 0.0) {
                (false, _) if above >= 0.0 => Side::Above,
                (false, _) => Side::Below,
                (true, false) if left >= 0.0 => Side::Left,
                (true, false) => Side::Right,
                (true, true) => match (above > 0.0, left > 0.0) {
                    (true, true) => Side::AboveLeft,
                    (true, false) => Side::AboveRight,
                    (false, true) => Side::BelowLeft,
                    (false, false) => Side::BelowRight,
                },
            };
            let lined = match side {
                Side::Above | Side::Below => {
                    lined((bounds.x, bounds.max_x()), (theirs.x, theirs.max_x()))
                }
                Side::Left | Side::Right => {
                    lined((bounds.y, bounds.max_y()), (theirs.y, theirs.max_y()))
                }
                _ => None,
            };
            neighbours.push(Neighbour {
                id: other.id,
                side,
                gap: across.hypot(down),
                lined,
            });
        }
    }
    neighbours.sort_by(|a, b| a.side.cmp(&b.side).then(a.gap.total_cmp(&b.gap)));

    Some(Relations {
        id,
        bounds,
        groups,
        inside,
        holds: held,
        overlaps,
        neighbours,
        links,
    })
}
