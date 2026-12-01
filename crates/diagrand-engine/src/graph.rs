//! A canvas read as a graph.
//!
//! OmniGraffle stores no graph. A diagram is one because lines are attached
//! to shapes: a line's tail is its source and its head is its destination.
//! This module derives the graph from those attachments.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use diagrand_model::{Canvas, Graphic, GraphicKind};
use diagrand_text::rtf;

/// What kind of graphic a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Shape,
    Group,
    Table,
    /// A line that other lines are attached to.
    Line,
}

/// Something lines can attach to.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: i64,
    pub name: Option<String>,
    pub kind: NodeKind,
    /// The text of the shape, or of the first member of a group that has any.
    pub text: String,
}

/// A line with at least one end attached.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// The ID of the line.
    pub line: i64,
    pub name: Option<String>,
    /// The node the tail is attached to: the source.
    pub tail: Option<i64>,
    /// The node the head is attached to: the destination.
    pub head: Option<i64>,
    /// The text of the labels on the line, in order along it.
    pub labels: Vec<String>,
    pub tail_arrow: Option<String>,
    pub head_arrow: Option<String>,
}

/// The graph of one canvas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Graph {
    /// In painting order.
    pub nodes: Vec<Node>,
    /// In painting order.
    pub edges: Vec<Edge>,
    /// How many lines have neither end attached, and so are not edges.
    pub free_lines: usize,
}

/// The shape of a graph, taken as a whole.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Summary {
    /// The connected groups of nodes with at least one edge among them, each
    /// in ID order, the largest first.
    pub components: Vec<Vec<i64>>,
    /// Nodes that lines leave and none enter.
    pub roots: Vec<i64>,
    /// Nodes that lines enter and none leave.
    pub leaves: Vec<i64>,
    /// Nodes with no lines at all.
    pub isolated: Vec<i64>,
    /// Whether following lines from tail to head can lead back to the start.
    pub cyclic: bool,
    /// How many edges have only one end attached.
    pub dangling_edges: usize,
}

impl Graph {
    /// Reads the graph of a canvas.
    ///
    /// The nodes are the graphics that lines attach to, together with every
    /// other top-level shape, group and table, since a shape that nothing is
    /// attached to is still part of the diagram. A group is not a node when
    /// lines attach to its members instead. Line labels are not nodes.
    pub fn of(canvas: &Canvas) -> Self {
        let mut all: HashMap<i64, &Graphic> = HashMap::new();
        let mut labels: HashMap<i64, Vec<(f64, String)>> = HashMap::new();
        let mut targets: BTreeSet<i64> = BTreeSet::new();
        canvas.walk(|graphic, _| {
            all.entry(graphic.id).or_insert(graphic);
            match &graphic.kind {
                GraphicKind::Line(line) => {
                    targets.extend(line.tail.iter().chain(&line.head).map(|end| end.target));
                }
                GraphicKind::Shape(shape) => {
                    if let Some(label) = &shape.label_of {
                        let text = text_of(graphic);
                        if !text.is_empty() {
                            let on_line = labels.entry(label.line).or_default();
                            on_line.push((label.position, text));
                        }
                    }
                }
                _ => {}
            }
        });

        let mut graph = Graph::default();
        canvas.walk(|graphic, depth| {
            let kind = match &graphic.kind {
                GraphicKind::Shape(shape) if shape.label_of.is_some() => None,
                GraphicKind::Shape(_) => Some(NodeKind::Shape),
                GraphicKind::Group(_) => Some(NodeKind::Group),
                GraphicKind::Table(_) => Some(NodeKind::Table),
                GraphicKind::Line(_) => Some(NodeKind::Line),
                GraphicKind::Other(_) => None,
            };
            let attached_to = targets.contains(&graphic.id);
            // A group whose members are attached to is a container for those
            // nodes, not a node of its own.
            let holds_nodes = graphic
                .members()
                .iter()
                .any(|member| targets.iter().any(|&target| member.contains(target)));
            let stands_alone = depth == 0 && kind != Some(NodeKind::Line) && !holds_nodes;
            if let Some(kind) = kind
                && (attached_to || stands_alone)
                // Two graphics may wrongly share an ID; the first one wins.
                && std::ptr::eq(all[&graphic.id], graphic)
            {
                graph.nodes.push(Node {
                    id: graphic.id,
                    name: graphic.name.clone(),
                    kind,
                    text: text_of(graphic),
                });
            }

            if let GraphicKind::Line(line) = &graphic.kind {
                // An end attached to something that is not there is not attached.
                let end = |end: &Option<diagrand_model::Connection>| {
                    end.as_ref()
                        .map(|end| end.target)
                        .filter(|target| all.contains_key(target))
                };
                let (tail, head) = (end(&line.tail), end(&line.head));
                if tail.is_none() && head.is_none() {
                    graph.free_lines += 1;
                } else {
                    let mut on_line = labels.remove(&graphic.id).unwrap_or_default();
                    on_line.sort_by(|a, b| a.0.total_cmp(&b.0));
                    graph.edges.push(Edge {
                        line: graphic.id,
                        name: graphic.name.clone(),
                        tail,
                        head,
                        labels: on_line.into_iter().map(|(_, text)| text).collect(),
                        tail_arrow: graphic.style.stroke.tail_arrow.clone(),
                        head_arrow: graphic.style.stroke.head_arrow.clone(),
                    });
                }
            }
        });
        graph
    }

    pub fn node(&self, id: i64) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Describes the graph as a whole.
    pub fn summary(&self) -> Summary {
        let mut out: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        let mut incoming: BTreeMap<i64, usize> = BTreeMap::new();
        let mut neighbours: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        let mut touched: BTreeSet<i64> = BTreeSet::new();
        let mut dangling_edges = 0;
        for edge in &self.edges {
            touched.extend(edge.tail.iter().chain(&edge.head));
            match (edge.tail, edge.head) {
                (Some(tail), Some(head)) => {
                    out.entry(tail).or_default().push(head);
                    *incoming.entry(head).or_default() += 1;
                    neighbours.entry(tail).or_default().push(head);
                    neighbours.entry(head).or_default().push(tail);
                }
                _ => dangling_edges += 1,
            }
        }

        let ids: Vec<i64> = self.nodes.iter().map(|node| node.id).collect();
        let has_out = |id: &i64| out.contains_key(id);
        let has_in = |id: &i64| incoming.contains_key(id);
        let mut summary = Summary {
            roots: ids
                .iter()
                .copied()
                .filter(|id| has_out(id) && !has_in(id))
                .collect(),
            leaves: ids
                .iter()
                .copied()
                .filter(|id| has_in(id) && !has_out(id))
                .collect(),
            isolated: ids
                .iter()
                .copied()
                .filter(|id| !touched.contains(id))
                .collect(),
            dangling_edges,
            ..Summary::default()
        };

        // Components, by flooding outward from each node not yet reached.
        let mut reached: BTreeSet<i64> = BTreeSet::new();
        for &start in neighbours.keys() {
            if !reached.insert(start) {
                continue;
            }
            let mut component = vec![start];
            let mut pending = vec![start];
            while let Some(id) = pending.pop() {
                for &next in &neighbours[&id] {
                    if reached.insert(next) {
                        component.push(next);
                        pending.push(next);
                    }
                }
            }
            component.sort_unstable();
            summary.components.push(component);
        }
        summary
            .components
            .sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));

        // A cycle exists if nodes remain after repeatedly removing those that
        // nothing enters.
        let mut ready: Vec<i64> = out.keys().copied().filter(|id| !has_in(id)).collect();
        let mut removed = 0;
        while let Some(id) = ready.pop() {
            removed += 1;
            for next in out.get(&id).into_iter().flatten() {
                let count = incoming.get_mut(next).expect("every head was counted");
                *count -= 1;
                if *count == 0 {
                    ready.push(*next);
                }
            }
        }
        let with_edges: BTreeSet<i64> = out.keys().chain(incoming.keys()).copied().collect();
        summary.cyclic = removed < with_edges.len();
        summary
    }
}

/// The text a graphic shows: its own, or for a group the first that any of
/// its members has, from the front.
pub fn text_of(graphic: &Graphic) -> String {
    match &graphic.kind {
        GraphicKind::Shape(shape) => shape
            .text
            .rtf
            .as_deref()
            .map(rtf::plain_text)
            .unwrap_or_default(),
        GraphicKind::Group(group) | GraphicKind::Table(group) => group
            .members
            .iter()
            .rev()
            .map(|member| text_of(member))
            .find(|text| !text.is_empty())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diagrand_model::{
        Connection, Graphic, Group, LabelAttachment, Layer, Line, Shape, TextBlock,
    };
    use std::sync::Arc;

    fn shape(id: i64, text: &str) -> Graphic {
        let mut block = TextBlock::default();
        if !text.is_empty() {
            block.rtf = Some(format!("{{\\rtf1 {text}}}"));
        }
        Graphic::new(
            id,
            GraphicKind::Shape(Shape {
                text: block,
                ..Shape::default()
            }),
        )
    }

    fn line(id: i64, tail: Option<i64>, head: Option<i64>) -> Graphic {
        let mut graphic = Graphic::new(
            id,
            GraphicKind::Line(Line {
                tail: tail.map(Connection::to),
                head: head.map(Connection::to),
                ..Line::default()
            }),
        );
        graphic.style.stroke.head_arrow = Some("FilledArrow".into());
        graphic
    }

    fn label(id: i64, line: i64, position: f64, text: &str) -> Graphic {
        let mut graphic = shape(id, text);
        let GraphicKind::Shape(shape) = &mut graphic.kind else {
            unreachable!()
        };
        let mut attachment = LabelAttachment::on(line);
        attachment.position = position;
        shape.label_of = Some(attachment);
        graphic
    }

    fn canvas(graphics: Vec<Graphic>) -> Canvas {
        let mut canvas = Canvas::new(1, "Canvas 1");
        let mut layer = Layer::new("Layer 1");
        layer.graphics = graphics.into_iter().map(Arc::new).collect();
        canvas.layers = vec![Arc::new(layer)];
        canvas
    }

    /// Start → Valid? → Save, with Valid? → Error labelled "no".
    fn flow() -> Canvas {
        canvas(vec![
            shape(1, "Start"),
            shape(2, "Valid?"),
            shape(3, "Save"),
            shape(4, "Error"),
            line(5, Some(1), Some(2)),
            line(6, Some(2), Some(3)),
            line(7, Some(2), Some(4)),
            label(8, 7, 0.5, "no"),
            label(9, 6, 0.7, "then"),
            label(10, 6, 0.2, "yes"),
        ])
    }

    #[test]
    fn reads_nodes_and_edges() {
        let graph = Graph::of(&flow());
        let ids: Vec<i64> = graph.nodes.iter().map(|node| node.id).collect();
        assert_eq!(ids, [1, 2, 3, 4], "labels are not nodes");
        assert_eq!(graph.node(2).unwrap().text, "Valid?");

        let ends: Vec<_> = graph
            .edges
            .iter()
            .map(|edge| (edge.line, edge.tail, edge.head))
            .collect();
        assert_eq!(
            ends,
            [
                (5, Some(1), Some(2)),
                (6, Some(2), Some(3)),
                (7, Some(2), Some(4))
            ]
        );
        assert_eq!(
            graph.edges[1].labels,
            ["yes", "then"],
            "in order along the line"
        );
        assert_eq!(graph.edges[2].labels, ["no"]);
        assert_eq!(graph.edges[0].head_arrow.as_deref(), Some("FilledArrow"));
        assert_eq!(graph.free_lines, 0);
    }

    #[test]
    fn summarises_a_tree() {
        let summary = Graph::of(&flow()).summary();
        assert_eq!(summary.components, [[1, 2, 3, 4]]);
        assert_eq!(summary.roots, [1]);
        assert_eq!(summary.leaves, [3, 4]);
        assert!(summary.isolated.is_empty());
        assert!(!summary.cyclic);
        assert_eq!(summary.dangling_edges, 0);
    }

    #[test]
    fn finds_cycles_components_and_loose_ends() {
        let graph = Graph::of(&canvas(vec![
            shape(1, "a"),
            shape(2, "b"),
            shape(3, "c"),
            shape(4, "alone"),
            shape(5, "d"),
            shape(6, "e"),
            line(10, Some(1), Some(2)),
            line(11, Some(2), Some(3)),
            line(12, Some(3), Some(1)),
            line(13, Some(5), Some(6)),
            line(14, Some(6), None),
            line(15, None, None),
            line(16, Some(6), Some(99)),
        ]));
        assert_eq!(graph.edges.len(), 6);
        assert_eq!(graph.free_lines, 1);
        assert_eq!(graph.edges[5].head, None, "#99 does not exist");

        let summary = graph.summary();
        assert_eq!(summary.components, [vec![1, 2, 3], vec![5, 6]]);
        assert!(summary.cyclic);
        assert_eq!(summary.roots, [5]);
        assert_eq!(summary.leaves, [6]);
        assert_eq!(summary.isolated, [4]);
        assert_eq!(summary.dangling_edges, 2);
    }

    #[test]
    fn a_self_loop_is_a_cycle() {
        let summary = Graph::of(&canvas(vec![shape(1, "a"), line(2, Some(1), Some(1))])).summary();
        assert!(summary.cyclic);
        assert_eq!(summary.components, [[1]]);
    }

    #[test]
    fn group_members_are_nodes_only_when_attached() {
        let mut group = Graphic::new(
            20,
            GraphicKind::Group(Group {
                members: vec![Arc::new(shape(21, "")), Arc::new(shape(22, "inside"))],
                connects_as_one: false,
            }),
        );
        group.name = Some("box".into());
        let graph = Graph::of(&canvas(vec![
            group,
            shape(1, "outside"),
            line(30, Some(1), Some(22)),
            line(31, Some(1), Some(30)),
        ]));

        let nodes: Vec<(i64, NodeKind)> = graph
            .nodes
            .iter()
            .map(|node| (node.id, node.kind))
            .collect();
        assert_eq!(
            nodes,
            [
                (22, NodeKind::Shape),
                (1, NodeKind::Shape),
                (30, NodeKind::Line)
            ],
            "the group only holds a node"
        );
    }

    #[test]
    fn a_group_is_a_node_when_lines_attach_to_it_or_to_nothing_in_it() {
        let group = |id: i64, member: i64| {
            let mut group = Graphic::new(
                id,
                GraphicKind::Group(Group {
                    members: vec![
                        Arc::new(shape(member, "")),
                        Arc::new(shape(member + 1, "inside")),
                    ],
                    connects_as_one: true,
                }),
            );
            group.name = Some("box".into());
            group
        };
        let graph = Graph::of(&canvas(vec![
            group(20, 21),
            group(40, 41),
            shape(1, "outside"),
            line(30, Some(1), Some(20)),
        ]));
        let nodes: Vec<(i64, NodeKind)> = graph
            .nodes
            .iter()
            .map(|node| (node.id, node.kind))
            .collect();
        assert_eq!(
            nodes,
            [
                (20, NodeKind::Group),
                (40, NodeKind::Group),
                (1, NodeKind::Shape)
            ]
        );
        assert_eq!(graph.node(20).unwrap().text, "inside");
        assert_eq!(graph.node(20).unwrap().name.as_deref(), Some("box"));
        assert_eq!(graph.summary().isolated, [40]);
    }

    #[test]
    fn an_empty_canvas_has_an_empty_graph() {
        let graph = Graph::of(&Canvas::new(1, "Canvas 1"));
        assert_eq!(graph, Graph::default());
        assert_eq!(graph.summary(), Summary::default());
    }
}
