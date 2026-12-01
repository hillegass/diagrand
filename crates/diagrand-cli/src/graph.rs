//! `diagrand graph`: a canvas as a graph.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_engine::graph::{Edge, Graph, Node, NodeKind};

use crate::text::{count, handle, quote, quote_limited};
use crate::{Failure, canvas_heading, choose_canvas, display_name, open_document};

/// How much of a node's text is repeated beside each edge that touches it.
const EDGE_TEXT_LIMIT: usize = 24;

pub(crate) fn run(
    path: &Path,
    canvas: Option<&str>,
    dot: bool,
    out: &mut String,
) -> Result<(), Failure> {
    let (_, loaded) = open_document(path)?;
    let index = choose_canvas(&loaded.document, canvas)?;
    let canvas = &loaded.document.canvases[index];
    let graph = Graph::of(canvas);

    if dot {
        write_dot(out, &canvas.name, &graph)?;
        return Ok(());
    }

    let summary = graph.summary();
    write!(
        out,
        "{} — {} — {} · {}",
        display_name(path),
        canvas_heading(index, canvas),
        count(graph.nodes.len(), "node", "nodes"),
        count(graph.edges.len(), "edge", "edges"),
    )?;
    if !graph.edges.is_empty() {
        write!(
            out,
            " · {} · {}",
            count(summary.components.len(), "component", "components"),
            if summary.cyclic {
                "has cycles"
            } else {
                "acyclic"
            },
        )?;
    }
    writeln!(out)?;
    writeln!(
        out,
        "a line runs from its tail (the source) to its head (the destination)"
    )?;

    writeln!(out)?;
    writeln!(out, "nodes")?;
    if graph.nodes.is_empty() {
        writeln!(out, "  (none)")?;
    }
    for node in &graph.nodes {
        write!(out, "  {}", node_reference(node))?;
        match node.kind {
            NodeKind::Shape => {}
            NodeKind::Group => write!(out, "  group")?,
            NodeKind::Table => write!(out, "  table")?,
            NodeKind::Line => write!(out, "  line")?,
        }
        if !node.text.is_empty() {
            write!(
                out,
                "  {}",
                quote_limited(&node.text, crate::text::DEFAULT_TEXT_LIMIT).0
            )?;
        }
        writeln!(out)?;
    }

    writeln!(out)?;
    writeln!(out, "edges")?;
    if graph.edges.is_empty() {
        writeln!(out, "  (none)")?;
    }
    for edge in &graph.edges {
        write!(out, "  #{}", edge.line)?;
        if let Some(name) = &edge.name {
            write!(out, " {}", handle(name))?;
        }
        write!(
            out,
            "  {} → {}",
            end(&graph, edge.tail),
            end(&graph, edge.head)
        )?;
        for label in &edge.labels {
            write!(
                out,
                "  label {}",
                quote_limited(label, crate::text::DEFAULT_TEXT_LIMIT).0
            )?;
        }
        if let Some(arrows) = arrows(edge) {
            write!(out, "  {arrows}")?;
        }
        writeln!(out)?;
    }

    writeln!(out)?;
    let ids = |ids: &[i64]| {
        if ids.is_empty() {
            "none".to_owned()
        } else {
            let ids: Vec<String> = ids.iter().map(|id| format!("#{id}")).collect();
            ids.join(" ")
        }
    };
    writeln!(out, "roots: {}", ids(&summary.roots))?;
    writeln!(out, "leaves: {}", ids(&summary.leaves))?;
    writeln!(out, "unconnected: {}", ids(&summary.isolated))?;
    if summary.components.len() > 1 {
        writeln!(out, "components:")?;
        for component in &summary.components {
            writeln!(out, "  {}", ids(component))?;
        }
    }
    if summary.dangling_edges > 0 {
        writeln!(
            out,
            "{} attached at one end only",
            count(summary.dangling_edges, "edge is", "edges are")
        )?;
    }
    if graph.free_lines > 0 {
        writeln!(
            out,
            "{} attached to nothing, and so {}",
            count(graph.free_lines, "line is", "lines are"),
            if graph.free_lines == 1 {
                "is not an edge"
            } else {
                "are not edges"
            }
        )?;
    }
    Ok(())
}

fn node_reference(node: &Node) -> String {
    match &node.name {
        Some(name) => format!("#{} {}", node.id, handle(name)),
        None => format!("#{}", node.id),
    }
}

/// One end of an edge: the node's ID and a little of its text.
fn end(graph: &Graph, id: Option<i64>) -> String {
    let Some(id) = id else {
        return "(unattached)".into();
    };
    match graph.node(id) {
        Some(node) if !node.text.is_empty() => {
            format!("#{id} {}", quote_limited(&node.text, EDGE_TEXT_LIMIT).0)
        }
        _ => format!("#{id}"),
    }
}

/// How an edge's arrowheads read when they are not the usual one at the head.
fn arrows(edge: &Edge) -> Option<&'static str> {
    match (&edge.tail_arrow, &edge.head_arrow) {
        (None, Some(_)) => None,
        (None, None) => Some("no arrowheads"),
        (Some(_), None) => Some("arrowhead at the tail only"),
        (Some(_), Some(_)) => Some("arrowheads at both ends"),
    }
}

/// Writes the graph in Graphviz DOT. Only edges attached at both ends can be
/// written; DOT has no edge with a loose end.
fn write_dot(out: &mut String, title: &str, graph: &Graph) -> std::fmt::Result {
    writeln!(out, "digraph {} {{", dot_string(title))?;
    for node in &graph.nodes {
        let label = if node.text.is_empty() {
            node.name.clone().unwrap_or_else(|| format!("#{}", node.id))
        } else {
            node.text.clone()
        };
        writeln!(out, "  n{} [label={}];", node.id, dot_string(&label))?;
    }
    for edge in &graph.edges {
        let (Some(tail), Some(head)) = (edge.tail, edge.head) else {
            continue;
        };
        let mut attributes = Vec::new();
        if !edge.labels.is_empty() {
            attributes.push(format!("label={}", dot_string(&edge.labels.join("\n"))));
        }
        match (&edge.tail_arrow, &edge.head_arrow) {
            (None, Some(_)) => {}
            (None, None) => attributes.push("dir=none".into()),
            (Some(_), None) => attributes.push("dir=back".into()),
            (Some(_), Some(_)) => attributes.push("dir=both".into()),
        }
        write!(out, "  n{tail} -> n{head}")?;
        if !attributes.is_empty() {
            write!(out, " [{}]", attributes.join(", "))?;
        }
        writeln!(out, ";")?;
    }
    writeln!(out, "}}")
}

/// Writes text as a DOT string. The quoting is the same as for listings,
/// which is also valid DOT, except that DOT has its own way to end a line.
fn dot_string(text: &str) -> String {
    quote(text)
}
