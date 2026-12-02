//! Automatic layout: where the shapes of a diagram go, worked out from
//! the lines between them.
//!
//! One engine so far, hierarchical: what a line runs from is put above
//! what it runs to (or beside it, or below, as asked), in ranks. It is the
//! layered method of Sugiyama and others, in its plainest form:
//!
//! 1. lines that would make a ring are turned round for the working out;
//! 2. each node is given a rank, one beyond the furthest of what leads to
//!    it;
//! 3. a line that crosses several ranks is given a place in each, so that
//!    it has room kept for it;
//! 4. the nodes of each rank are put in the order that crosses fewest
//!    lines, by sweeping up and down and sorting each rank by the average
//!    place of its neighbours;
//! 5. each node is moved along its rank toward its neighbours, as far as
//!    the others leave room.
//!
//! It is pure: the same graph gives the same places on every machine, and
//! nothing here knows what a document is. [`crate::session::Command::Layout`]
//! is what applies it to a canvas.
//!
//! It is our own, and plain. Graphviz does this better and is left out on
//! purpose (`Plan/18-risks-and-open-questions.md`).

use std::collections::{BTreeMap, BTreeSet};

use diagrand_model::Point;

/// Which way lines run, from what they leave to what they reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Down,
    Up,
    Right,
    Left,
}

/// How a layout is to be made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub direction: Direction,
    /// The clear space between one rank and the next.
    pub rank_gap: f64,
    /// The clear space between neighbours in a rank.
    pub gap: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            direction: Direction::Down,
            rank_gap: 60.0,
            gap: 40.0,
        }
    }
}

/// Something to be placed: its ID and how big it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    pub id: i64,
    pub width: f64,
    pub height: f64,
}

/// A line from one node to another, by their IDs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub tail: i64,
    pub head: i64,
    /// How much room its label wants along the way the ranks run: the
    /// label's height where lines run down or up, its width where they run
    /// across. Nought for a line with no label. Two ranks joined by such a
    /// line are set far enough apart for it.
    pub room: f64,
}

/// Where everything goes. The whole is placed with its top left corner at
/// the origin.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Placement {
    /// The middle of each node, by its ID, in the order the nodes came.
    pub centres: Vec<(i64, Point)>,
    /// For each edge, in the order the edges came, the points its line is
    /// to pass through between its ends: none for most. A line across
    /// several ranks is given points where a straight one would run
    /// through a node, and one of two lines between the same two nodes is
    /// bent aside so that they do not lie on one another.
    pub bends: Vec<Vec<Point>>,
    /// How many ranks the largest connected part has.
    pub ranks: usize,
}

/// A node as the layout works on it: one of those given, or a place kept
/// in a rank for a line that passes through it.
#[derive(Debug, Clone, Copy)]
struct Item {
    /// Its size across its rank, and along the way the ranks run.
    breadth: f64,
    depth: f64,
    rank: usize,
    /// Its middle across the rank.
    across: f64,
}

/// One connected part of the graph, laid out by itself.
struct Part {
    /// The nodes given, by their place in what was given.
    nodes: Vec<usize>,
    /// For each: its middle across and along, from the part's corner.
    places: Vec<(f64, f64)>,
    /// For each edge of the part, by its place in what was given: the
    /// points it passes through, in the same coordinates.
    bends: Vec<(usize, Vec<(f64, f64)>)>,
    breadth: f64,
    depth: f64,
    ranks: usize,
}

/// How many times the lines between two neighbouring ranks cross, given
/// where each end stands in its rank.
fn crossings(pairs: &[(usize, usize)]) -> usize {
    let mut found = 0;
    for (index, a) in pairs.iter().enumerate() {
        for b in &pairs[index + 1..] {
            if (a.0 < b.0 && a.1 > b.1) || (a.0 > b.0 && a.1 < b.1) {
                found += 1;
            }
        }
    }
    found
}

/// Lays out one connected part. `nodes` are places in `sizes`; `edges` are
/// (place in what was given, tail, head) with tail and head as places in
/// `nodes`.
fn part(
    nodes: &[usize],
    sizes: &[(f64, f64)],
    edges: &[(usize, usize, usize)],
    rooms: &[f64],
    settings: &Settings,
) -> Part {
    let count = nodes.len();
    // 1. Turn round what would make a ring: any line that leads back to a
    // node the walk is still inside.
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (index, (_, tail, head)) in edges.iter().enumerate() {
        if tail != head {
            out[*tail].push(index);
        }
    }
    let mut turned = vec![false; edges.len()];
    // 0 not met, 1 inside, 2 done.
    let mut state = vec![0_u8; count];
    for start in 0..count {
        if state[start] != 0 {
            continue;
        }
        let mut stack = vec![(start, 0_usize)];
        state[start] = 1;
        while let Some((node, next)) = stack.last_mut() {
            if let Some(&edge) = out[*node].get(*next) {
                *next += 1;
                let to = edges[edge].2;
                match state[to] {
                    0 => {
                        state[to] = 1;
                        stack.push((to, 0));
                    }
                    1 => turned[edge] = true,
                    _ => {}
                }
            } else {
                state[*node] = 2;
                stack.pop();
            }
        }
    }
    // The lines as the layout runs them: from, to, and which line it was.
    let runs: Vec<(usize, usize, usize)> = edges
        .iter()
        .enumerate()
        .filter(|(_, (_, tail, head))| tail != head)
        .map(|(index, (_, tail, head))| {
            if turned[index] {
                (*head, *tail, index)
            } else {
                (*tail, *head, index)
            }
        })
        .collect();

    // 2. Ranks: one beyond the furthest of what leads here. There are no
    // rings left, so going round until nothing changes ends.
    let mut rank = vec![0_usize; count];
    for _ in 0..count {
        let mut changed = false;
        for (from, to, _) in &runs {
            if rank[*to] < rank[*from] + 1 {
                rank[*to] = rank[*from] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // What nothing leads to sits just above the nearest thing it leads to,
    // and not at the top with a long line down.
    for node in 0..count {
        let leads_here = runs.iter().any(|(_, to, _)| *to == node);
        let nearest = runs
            .iter()
            .filter(|(from, ..)| *from == node)
            .map(|(_, to, _)| rank[*to])
            .min();
        if let (false, Some(nearest)) = (leads_here, nearest) {
            rank[node] = nearest - 1;
        }
    }
    let ranks = rank.iter().copied().max().map_or(0, |last| last + 1);

    // 3. Items: the nodes, and a place in every rank a long line crosses.
    let (breadth_of, depth_of) = match settings.direction {
        Direction::Down | Direction::Up => (0, 1),
        Direction::Right | Direction::Left => (1, 0),
    };
    let side = |size: (f64, f64), which: usize| if which == 0 { size.0 } else { size.1 };
    let mut items: Vec<Item> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| Item {
            breadth: side(sizes[*node], breadth_of),
            depth: side(sizes[*node], depth_of),
            rank: rank[index],
            across: 0.0,
        })
        .collect();
    // Each run as a chain of items from rank to rank, and the steps of all
    // the chains: pairs of items in neighbouring ranks.
    let mut chains: Vec<Vec<usize>> = Vec::new();
    let mut steps: Vec<(usize, usize)> = Vec::new();
    for (from, to, _) in &runs {
        let mut chain = vec![*from];
        for between in rank[*from] + 1..rank[*to] {
            items.push(Item {
                breadth: 0.0,
                depth: 0.0,
                rank: between,
                across: 0.0,
            });
            chain.push(items.len() - 1);
        }
        chain.push(*to);
        steps.extend(chain.windows(2).map(|pair| (pair[0], pair[1])));
        chains.push(chain);
    }

    // 4. Order within each rank.
    let mut order: Vec<Vec<usize>> = vec![Vec::new(); ranks];
    for (index, item) in items.iter().enumerate() {
        order[item.rank].push(index);
    }
    let place_in = |order: &[Vec<usize>]| {
        let mut place = vec![0_usize; items.len()];
        for rank in order {
            for (at, item) in rank.iter().enumerate() {
                place[*item] = at;
            }
        }
        place
    };
    let crossed = |order: &[Vec<usize>]| {
        let place = place_in(order);
        (1..ranks)
            .map(|rank| {
                let pairs: Vec<(usize, usize)> = steps
                    .iter()
                    .filter(|(_, lower)| items[*lower].rank == rank)
                    .map(|(upper, lower)| (place[*upper], place[*lower]))
                    .collect();
                crossings(&pairs)
            })
            .sum::<usize>()
    };
    let mut best = (crossed(&order), order.clone());
    for sweep in 0..24 {
        if best.0 == 0 {
            break;
        }
        let down = sweep % 2 == 0;
        let turn: Vec<usize> = if down {
            (1..ranks).collect()
        } else {
            (0..ranks.saturating_sub(1)).rev().collect()
        };
        for at in turn {
            let place = place_in(&order);
            // The average place of what each item is joined to in the rank
            // just passed; an item joined to nothing there stays put.
            let mut keyed: Vec<(f64, usize, usize)> = order[at]
                .iter()
                .enumerate()
                .map(|(here, item)| {
                    let joined: Vec<usize> = steps
                        .iter()
                        .filter_map(|(upper, lower)| match down {
                            true if lower == item => Some(place[*upper]),
                            false if upper == item => Some(place[*lower]),
                            _ => None,
                        })
                        .collect();
                    let key = if joined.is_empty() {
                        here as f64
                    } else {
                        joined.iter().sum::<usize>() as f64 / joined.len() as f64
                    };
                    (key, here, *item)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            order[at] = keyed.into_iter().map(|(.., item)| item).collect();
        }
        let now = crossed(&order);
        if now < best.0 {
            best = (now, order.clone());
        }
    }
    let order = best.1;

    // 5. Places across each rank. To begin with, each rank packed from the
    // left; then each item drawn toward the average of its neighbours, as
    // far as the order and the gaps allow.
    let apart = |left: usize, right: usize| {
        let (left, right) = (&items[left], &items[right]);
        // A line passing through wants half the room a node does.
        let gap = if left.breadth == 0.0 || right.breadth == 0.0 {
            settings.gap / 2.0
        } else {
            settings.gap
        };
        left.breadth / 2.0 + right.breadth / 2.0 + gap
    };
    let mut across = vec![0.0_f64; items.len()];
    for rank in &order {
        for pair in rank.windows(2) {
            across[pair[1]] = across[pair[0]] + apart(pair[0], pair[1]);
        }
    }
    let settle = |rank: &[usize], wanted: &[f64], across: &mut [f64]| {
        // As near as each can be to where it wants, pushed from the left,
        // and the same pushed from the right: half way between the two
        // keeps every gap.
        let mut from_left = vec![0.0; rank.len()];
        for (at, item) in rank.iter().enumerate() {
            from_left[at] = match at {
                0 => wanted[at],
                _ => wanted[at].max(from_left[at - 1] + apart(rank[at - 1], *item)),
            };
        }
        let mut from_right = vec![0.0; rank.len()];
        for (at, item) in rank.iter().enumerate().rev() {
            from_right[at] = match rank.get(at + 1) {
                None => wanted[at],
                Some(next) => wanted[at].min(from_right[at + 1] - apart(*item, *next)),
            };
        }
        for (at, item) in rank.iter().enumerate() {
            across[*item] = (from_left[at] + from_right[at]) / 2.0;
        }
    };
    for pass in 0..12 {
        // Down, looking at the rank above; then up, looking at the rank
        // below. The last is upward, which leaves each node over the
        // middle of what it leads to.
        let which = pass % 2;
        let turn: Vec<usize> = if which == 1 {
            (0..ranks).rev().collect()
        } else {
            (0..ranks).collect()
        };
        for at in turn {
            let wanted: Vec<f64> = order[at]
                .iter()
                .map(|item| {
                    let joined: Vec<f64> = steps
                        .iter()
                        .filter_map(|(upper, lower)| {
                            if lower == item && which == 0 {
                                Some(across[*upper])
                            } else if upper == item && which == 1 {
                                Some(across[*lower])
                            } else {
                                None
                            }
                        })
                        .collect();
                    if joined.is_empty() {
                        across[*item]
                    } else {
                        joined.iter().sum::<f64>() / joined.len() as f64
                    }
                })
                .collect();
            settle(&order[at], &wanted, &mut across);
        }
    }
    for (index, item) in items.iter_mut().enumerate() {
        item.across = across[index];
    }
    let left = items
        .iter()
        .map(|item| item.across - item.breadth / 2.0)
        .fold(f64::INFINITY, f64::min);
    let right = items
        .iter()
        .map(|item| item.across + item.breadth / 2.0)
        .fold(f64::NEG_INFINITY, f64::max);

    // Along the way the ranks run: each rank as deep as its deepest node.
    // Between two ranks there is the gap asked for, or more where a line
    // from one to the next has a label that needs it: the label and a
    // margin either side of it.
    const MARGIN: f64 = 12.0;
    let mut along = vec![0.0; ranks];
    let mut deepest_in = vec![0.0; ranks];
    let mut from = 0.0;
    let mut last_gap = 0.0;
    for (at, middle) in along.iter_mut().enumerate() {
        let deepest = items
            .iter()
            .filter(|item| item.rank == at)
            .map(|item| item.depth)
            .fold(0.0, f64::max);
        deepest_in[at] = deepest;
        *middle = from + deepest / 2.0;
        last_gap = runs
            .iter()
            .filter(|(from, to, _)| rank[*from] == at && rank[*to] == at + 1)
            .map(|(.., index)| rooms[edges[*index].0])
            .filter(|room| *room > 0.0)
            .map(|room| room + 2.0 * MARGIN)
            .fold(settings.rank_gap, f64::max);
        from += deepest + last_gap;
    }
    let depth = (from - last_gap).max(0.0);
    let place = |item: usize| (items[item].across - left, along[items[item].rank]);

    // The points a long line passes through: the places kept for it, where
    // a straight line would run through a node that is not its own.
    let boxes: Vec<(f64, f64, f64, f64)> = (0..count)
        .map(|node| {
            let (across, along) = place(node);
            (
                across - items[node].breadth / 2.0,
                along - items[node].depth / 2.0,
                across + items[node].breadth / 2.0,
                along + items[node].depth / 2.0,
            )
        })
        .collect();
    let runs_through = |from: (f64, f64), to: (f64, f64), but: (usize, usize)| {
        boxes.iter().enumerate().any(|(node, area)| {
            if node == but.0 || node == but.1 {
                return false;
            }
            // Sampled along the way: sizes here are tens of points.
            (1..40).any(|step| {
                let t = f64::from(step) / 40.0;
                let (x, y) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                x > area.0 - 4.0 && x < area.2 + 4.0 && y > area.1 - 4.0 && y < area.3 + 4.0
            })
        })
    };
    let mut bends: Vec<(usize, Vec<(f64, f64)>)> = Vec::new();
    for (chain, (from, to, index)) in chains.iter().zip(&runs) {
        let mut via: Vec<(f64, f64)> = Vec::new();
        if chain.len() > 2 && runs_through(place(*from), place(*to), (*from, *to)) {
            // Straight through each rank it crosses, from the rank's one
            // edge to its other, so that it turns only in the gaps between
            // ranks and never beside a node.
            for item in &chain[1..chain.len() - 1] {
                let (across, along) = place(*item);
                let half = deepest_in[items[*item].rank] / 2.0;
                via.push((across, along - half));
                if half > 0.0 {
                    via.push((across, along + half));
                }
            }
            // A line turned round for the working out runs the other way.
            if turned[*index] {
                via.reverse();
            }
        }
        bends.push((*index, via));
    }
    // Of lines between the same two nodes that would lie on one another,
    // all but the first are bent out to one side, each further than the
    // last.
    let mut seen: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (at, (from, to, _)) in runs.iter().enumerate() {
        if !bends[at].1.is_empty() {
            continue;
        }
        let pair = (*from.min(to), *from.max(to));
        let before = seen.entry(pair).or_insert(0);
        *before += 1;
        if *before > 1 {
            let (a, b) = (place(*from), place(*to));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = dx.hypot(dy).max(1e-6);
            let aside = 40.0 * (*before as f64 - 1.0);
            bends[at].1 = vec![(
                (a.0 + b.0) / 2.0 - dy / length * aside,
                (a.1 + b.1) / 2.0 + dx / length * aside,
            )];
        }
    }
    // A bend may reach beyond the nodes: the part is as wide as all of it.
    let reach = bends
        .iter()
        .flat_map(|(_, via)| via.iter().map(|point| point.0))
        .fold((0.0_f64, right - left), |(low, high), across| {
            (low.min(across), high.max(across))
        });
    let shift = -reach.0;
    Part {
        nodes: nodes.to_vec(),
        places: (0..count)
            .map(|node| {
                let (across, along) = place(node);
                (across + shift, along)
            })
            .collect(),
        bends: bends
            .into_iter()
            .map(|(index, via)| {
                (
                    edges[index].0,
                    via.into_iter()
                        .map(|(across, along)| (across + shift, along))
                        .collect(),
                )
            })
            .collect(),
        breadth: reach.1 - reach.0,
        depth,
        ranks,
    }
}

/// Places nodes in ranks, so that each line runs from one rank to a later
/// one, as far as the lines allow. Parts joined by no line are laid out
/// each by itself and stood side by side, those with most in them first;
/// nodes joined to nothing come last, in a row.
///
/// An edge that names a node not given, or that joins a node to itself, is
/// passed over. A node given twice is placed once.
pub fn hierarchical(nodes: &[Node], edges: &[Edge], settings: &Settings) -> Placement {
    let mut place_of: BTreeMap<i64, usize> = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        place_of.entry(node.id).or_insert(index);
    }
    let sizes: Vec<(f64, f64)> = nodes
        .iter()
        .map(|node| (node.width.max(0.0), node.height.max(0.0)))
        .collect();
    let rooms: Vec<f64> = edges
        .iter()
        .map(|edge| {
            if edge.room.is_finite() {
                edge.room.max(0.0)
            } else {
                0.0
            }
        })
        .collect();
    // The edges that can be used, as places among the nodes.
    let joins: Vec<(usize, usize, usize)> = edges
        .iter()
        .enumerate()
        .filter_map(|(index, edge)| {
            let (tail, head) = (*place_of.get(&edge.tail)?, *place_of.get(&edge.head)?);
            (tail != head).then_some((index, tail, head))
        })
        .collect();

    // The connected parts: each node's part is the least node it is joined
    // to, by any way.
    let mut leader: Vec<usize> = (0..nodes.len()).collect();
    fn find(leader: &mut [usize], mut node: usize) -> usize {
        while leader[node] != node {
            leader[node] = leader[leader[node]];
            node = leader[node];
        }
        node
    }
    for (_, tail, head) in &joins {
        let (a, b) = (find(&mut leader, *tail), find(&mut leader, *head));
        leader[a.max(b)] = a.min(b);
    }
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..nodes.len() {
        if place_of[&nodes[index].id] == index {
            members
                .entry(find(&mut leader, index))
                .or_default()
                .push(index);
        }
    }
    let mut parts: Vec<Part> = members
        .values()
        .map(|inside| {
            let local: BTreeMap<usize, usize> = inside
                .iter()
                .enumerate()
                .map(|(at, node)| (*node, at))
                .collect();
            let within: Vec<(usize, usize, usize)> = joins
                .iter()
                .filter(|(_, tail, _)| local.contains_key(tail))
                .map(|(index, tail, head)| (*index, local[tail], local[head]))
                .collect();
            part(inside, &sizes, &within, &rooms, settings)
        })
        .collect();
    // The largest first; those of one node last. A stable sort, so that
    // the same graph always comes out the same.
    parts.sort_by_key(|part| (part.nodes.len() == 1, std::cmp::Reverse(part.nodes.len())));

    // Side by side across the ranks' way, with twice the gap between.
    let down = matches!(settings.direction, Direction::Down | Direction::Up);
    let depth = parts.iter().map(|part| part.depth).fold(0.0, f64::max);
    let turned = |across: f64, along: f64| {
        let along = match settings.direction {
            Direction::Down | Direction::Right => along,
            Direction::Up | Direction::Left => depth - along,
        };
        if down {
            Point::new(across, along)
        } else {
            Point::new(along, across)
        }
    };
    let mut centres: Vec<Option<Point>> = vec![None; nodes.len()];
    let mut bends: Vec<Vec<Point>> = vec![Vec::new(); edges.len()];
    let mut from = 0.0;
    let mut placed: BTreeSet<usize> = BTreeSet::new();
    for part in &parts {
        for (node, (across, along)) in part.nodes.iter().zip(&part.places) {
            centres[*node] = Some(turned(from + across, *along));
            placed.insert(*node);
        }
        for (edge, via) in &part.bends {
            bends[*edge] = via
                .iter()
                .map(|(across, along)| turned(from + across, *along))
                .collect();
        }
        from += part.breadth + settings.gap * 2.0;
    }
    Placement {
        centres: nodes
            .iter()
            .enumerate()
            .filter(|(index, _)| placed.contains(index))
            .filter_map(|(index, node)| Some((node.id, centres[index]?)))
            .collect(),
        bends,
        ranks: parts.iter().map(|part| part.ranks).max().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes(ids: &[i64]) -> Vec<Node> {
        ids.iter()
            .map(|id| Node {
                id: *id,
                width: 100.0,
                height: 40.0,
            })
            .collect()
    }

    fn edges(pairs: &[(i64, i64)]) -> Vec<Edge> {
        pairs
            .iter()
            .map(|(tail, head)| Edge {
                tail: *tail,
                head: *head,
                room: 0.0,
            })
            .collect()
    }

    fn at(placement: &Placement, id: i64) -> Point {
        placement
            .centres
            .iter()
            .find(|(node, _)| *node == id)
            .unwrap()
            .1
    }

    /// Whether no two boxes overlap, with the gap between them kept.
    fn clear(nodes: &[Node], placement: &Placement) -> bool {
        nodes.iter().enumerate().all(|(index, a)| {
            nodes[index + 1..].iter().all(|b| {
                let (pa, pb) = (at(placement, a.id), at(placement, b.id));
                (pa.x - pb.x).abs() >= (a.width + b.width) / 2.0 + 19.9
                    || (pa.y - pb.y).abs() >= (a.height + b.height) / 2.0 + 19.9
            })
        })
    }

    #[test]
    fn a_chain_runs_straight_down_and_a_tree_spreads_under_its_root() {
        let settings = Settings::default();
        let chain = hierarchical(&nodes(&[1, 2, 3]), &edges(&[(1, 2), (2, 3)]), &settings);
        assert_eq!(chain.ranks, 3);
        // One under another, a rank and a gap apart, the corner at nought.
        assert_eq!(at(&chain, 1), Point::new(50.0, 20.0));
        assert_eq!(at(&chain, 2), Point::new(50.0, 120.0));
        assert_eq!(at(&chain, 3), Point::new(50.0, 220.0));
        assert!(chain.bends.iter().all(Vec::is_empty));

        // A root over three, one of which is over two.
        let all = nodes(&[1, 2, 3, 4, 5, 6]);
        let tree = hierarchical(
            &all,
            &edges(&[(1, 2), (1, 3), (1, 4), (2, 5), (2, 6)]),
            &settings,
        );
        assert_eq!(tree.ranks, 3);
        assert!(clear(&all, &tree));
        let row = |ids: &[i64]| ids.iter().map(|id| at(&tree, *id).y).collect::<Vec<_>>();
        assert_eq!(row(&[2, 3, 4]), [120.0; 3]);
        assert_eq!(row(&[5, 6]), [220.0; 2]);
        // In the order given, and each parent over the middle of its own.
        assert!(at(&tree, 2).x < at(&tree, 3).x && at(&tree, 3).x < at(&tree, 4).x);
        let middle = (at(&tree, 5).x + at(&tree, 6).x) / 2.0;
        assert!((at(&tree, 2).x - middle).abs() < 1.0, "{tree:?}");
        assert!((at(&tree, 1).x - at(&tree, 3).x).abs() < 30.0, "{tree:?}");
    }

    #[test]
    fn the_same_graph_can_run_any_of_four_ways() {
        let all = nodes(&[1, 2, 3]);
        let joined = edges(&[(1, 2), (1, 3)]);
        let run = |direction| {
            let settings = Settings {
                direction,
                ..Settings::default()
            };
            hierarchical(&all, &joined, &settings)
        };
        let down = run(Direction::Down);
        assert!(at(&down, 1).y < at(&down, 2).y);
        let up = run(Direction::Up);
        assert!(at(&up, 1).y > at(&up, 2).y);
        assert_eq!(at(&up, 2).y, at(&up, 3).y);
        let right = run(Direction::Right);
        assert!(at(&right, 1).x < at(&right, 2).x);
        assert_eq!(at(&right, 2).x, at(&right, 3).x);
        // Sideways, a rank is as deep as its nodes are wide.
        assert_eq!(at(&right, 2).x - at(&right, 1).x, 160.0);
        let left = run(Direction::Left);
        assert!(at(&left, 1).x > at(&left, 2).x);
        for placement in [&down, &up, &right, &left] {
            assert!(clear(&all, placement));
            let least = |pick: fn(&Point) -> f64| {
                placement
                    .centres
                    .iter()
                    .map(|(_, point)| pick(point))
                    .fold(f64::INFINITY, f64::min)
            };
            // The corner of the whole is at nought, whichever way.
            assert!(least(|point| point.x) <= 50.0 && least(|point| point.y) <= 50.0);
        }
    }

    #[test]
    fn a_ring_is_laid_out_all_the_same_and_a_loop_back_is_bent_aside() {
        let settings = Settings::default();
        // Round in a ring: one line is turned for the working out.
        let all = nodes(&[1, 2, 3]);
        let ring = hierarchical(&all, &edges(&[(1, 2), (2, 3), (3, 1)]), &settings);
        assert_eq!(ring.ranks, 3);
        assert!(clear(&all, &ring));
        assert!(at(&ring, 1).y < at(&ring, 2).y && at(&ring, 2).y < at(&ring, 3).y);
        // The line back from the last to the first would run through the
        // one between, so it goes by the place kept for it, from the
        // bottom up.
        let back = &ring.bends[2];
        assert_eq!(back.len(), 2, "{ring:?}");
        // Straight past the one between, from below it to above it, and
        // clear of it.
        assert_eq!(back[0].y, at(&ring, 2).y + 20.0);
        assert_eq!(back[1].y, at(&ring, 2).y - 20.0);
        assert_eq!(back[0].x, back[1].x);
        assert!((back[0].x - at(&ring, 2).x).abs() >= 50.0 + 19.9);

        // There and back between two: the second is bent out to one side.
        let pair = hierarchical(&nodes(&[1, 2]), &edges(&[(1, 2), (2, 1)]), &settings);
        assert!(pair.bends[0].is_empty());
        assert_eq!(pair.bends[1].len(), 1);
        assert!(
            (pair.bends[1][0].x - at(&pair, 1).x).abs() >= 39.9,
            "{pair:?}"
        );
        // And nothing is put at a place less than nought for it.
        assert!(pair.bends[1][0].x >= 0.0 && at(&pair, 1).x >= 50.0);
    }

    #[test]
    fn lines_are_uncrossed_where_they_can_be() {
        // Two above, two below, joined crosswise as given: 1 to 4, 2 to 3.
        let all = nodes(&[1, 2, 3, 4]);
        let placement = hierarchical(&all, &edges(&[(1, 4), (2, 3)]), &Settings::default());
        // These are two parts, and stand side by side, each straight.
        assert_eq!(at(&placement, 1).x, at(&placement, 4).x);
        assert_eq!(at(&placement, 2).x, at(&placement, 3).x);

        // One part, where the order given would cross every line.
        let all = nodes(&[1, 2, 3, 4, 5]);
        let joined = edges(&[(1, 2), (1, 3), (2, 5), (3, 4), (2, 4), (3, 5)]);
        let placement = hierarchical(&all, &joined, &Settings::default());
        assert!(clear(&all, &placement));
        // A line from far left to far right over another the other way is
        // the one crossing this graph must have; no more than that.
        let crossed = joined
            .iter()
            .enumerate()
            .flat_map(|(index, a)| joined[index + 1..].iter().map(move |b| (a, b)))
            .filter(|(a, b)| {
                let (a0, a1) = (at(&placement, a.tail), at(&placement, a.head));
                let (b0, b1) = (at(&placement, b.tail), at(&placement, b.head));
                a0.y == b0.y && a1.y == b1.y && (a0.x - b0.x) * (a1.x - b1.x) < 0.0
            })
            .count();
        assert!(crossed <= 1, "{crossed} crossings: {placement:?}");
    }

    #[test]
    fn ranks_joined_by_a_line_with_a_label_are_set_apart_for_it() {
        let all = nodes(&[1, 2, 3]);
        let mut joined = edges(&[(1, 2), (2, 3)]);
        joined[1].room = 90.0;
        let placement = hierarchical(&all, &joined, &Settings::default());
        // The first two a gap apart, as asked; the next two the label and
        // its margins apart.
        assert_eq!(at(&placement, 2).y - at(&placement, 1).y, 40.0 + 60.0);
        assert_eq!(
            at(&placement, 3).y - at(&placement, 2).y,
            40.0 + 90.0 + 24.0
        );
    }

    #[test]
    fn what_is_joined_to_nothing_stands_beside_and_odd_input_is_passed_over() {
        let all = nodes(&[1, 2, 3, 4]);
        let placement = hierarchical(
            &all,
            // A line to itself, and one to a node that is not there.
            &edges(&[(1, 2), (3, 3), (2, 99)]),
            &Settings::default(),
        );
        assert_eq!(placement.centres.len(), 4);
        assert_eq!(placement.bends.len(), 3);
        assert!(clear(&all, &placement));
        // The joined pair first, then the others in a row at the top.
        assert!(at(&placement, 3).x > at(&placement, 1).x);
        assert!(at(&placement, 4).x > at(&placement, 3).x);
        assert_eq!(at(&placement, 3).y, at(&placement, 4).y);
        // Nothing at all is nothing placed.
        assert_eq!(
            hierarchical(&[], &[], &Settings::default()),
            Placement::default()
        );
        // The same graph is always laid out the same.
        let again = hierarchical(
            &all,
            &edges(&[(1, 2), (3, 3), (2, 99)]),
            &Settings::default(),
        );
        assert_eq!(placement, again);
    }
}
