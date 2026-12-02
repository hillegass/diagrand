# 12 — Automatic layout

Automatic layout positions the shapes of a diagram from its connections. It
serves three users: the Diagram Layout inspector, the outline-driven workflow
(type an outline, get a diagram), and `diagrand build` and `diagrand layout`,
which let Claude describe a graph and receive a tidy picture
([14-cli-for-claude.md](14-cli-for-claude.md)).

## What OmniGraffle offers

| Layout type | Stored engine name | Parameters stored per canvas |
|---|---|---|
| Hierarchical | `dot` | Direction (four), rank separation, object separation |
| Force-directed | `neato` | Line length, separation, allow overlap |
| Circular | `circo` | Minimum distance, separation |
| Radial | `twopi` | Rank separation, separation |

Other settings:

- **Include**: all objects on the canvas, or only connected ones.
- **Auto layout**: re-run whenever connections change.
- **Rank** per object, for hierarchical layout: default, minimum (with the top level), maximum (with the bottom level), or "same rank" across a set of objects.
- **Animate**: move objects to their new places gradually.

The engine names and parameter names are Graphviz's. OmniGraffle ships its own
layout framework alongside Graphviz's graph library, so whether its results
equal Graphviz's is not known. The oracle can answer that, but matching
OmniGraffle's layouts is not a goal. A layout only ever moves shapes to
positions that are then saved, so any good layout is fully compatible. The
engines are judged on their own quality: crossings, area, edge length and
stability.

## Design

```rust
pub trait LayoutEngine {
    fn layout(&self, graph: &LayoutGraph, settings: &LayoutSettings) -> Placement;
}

pub struct LayoutGraph {
    pub nodes: Vec<LayoutNode>,      // id, size, rank constraint, current position
    pub edges: Vec<LayoutEdge>,      // tail, head, has label, label size
    pub clusters: Vec<Cluster>,      // subgraphs and groups, later
}

pub struct Placement { pub positions: Vec<(NodeId, Point)> }
```

- Layout decides **where shapes go, and nothing else**. Lines are then routed by the ordinary line router ([07-lines-and-connections.md](07-lines-and-connections.md)), so a laid-out diagram behaves like a hand-made one.
- The input graph comes from the canvas's connection graph. Groups and tables are single nodes.
- `Placement` becomes one `MoveGraphics` command: one undo step, and the same code path as a drag.
- Layout is pure and deterministic. Force-directed layout uses a fixed seed and starts from current positions, so repeated runs do not shuffle the diagram.
- It runs on a worker. Large graphs report progress and can be cancelled.

## Engines

Two implementations sit behind the trait.

### Built-in engines (pure Rust)

| Type | Method |
|---|---|
| Hierarchical | The layered (Sugiyama) method: break cycles, assign ranks honouring rank constraints, order nodes within ranks to reduce crossings, assign coordinates, then orient for the chosen direction |
| Force-directed | Stress minimisation from the current positions, with node sizes respected so that shapes do not overlap unless allowed |
| Radial | Root at the centre; each depth on its own ring; angular space divided by subtree size |
| Circular | Each connected component's nodes on a circle, ordered to reduce crossings; children around their parent for tree-like graphs |

The hierarchical engine can start from an existing crate (`rust-sugiyama`
returns node coordinates from a `petgraph` graph) and be replaced or extended
as rank constraints, node sizes and direction require. The other three are
small enough to write directly.

### Graphviz adapter (left out for now)

**Not to be built yet**: the owner's decision, 2 December 2026. The built-in
hierarchical engine comes first and has to exist anyway. Once it can be
judged on the diagrams people and Claude really make, this is looked at
again: if ours is good enough the adapter is not worth a second code path,
results that differ from machine to machine, and being the one place Diagrand
runs another program; if ours is plainly poor, it is a cheap way to do
better. What follows is the design as first planned, kept for that day.

If the Graphviz programs are installed, an adapter writes the graph as DOT with
fixed node sizes, runs the matching program (`dot`, `neato`, `circo`, `twopi`)
with JSON output, and reads back the node positions.

- It gives mature results immediately, and may match OmniGraffle closely.
- It is an external dependency, so it is never required. The built-in engines are the default; Graphviz is used when present and selected.
- The CLI exposes the choice: `diagrand layout --engine hierarchical --backend graphviz`.

Having both also gives a quality yardstick: the built-in hierarchical layout is
compared with Graphviz's on the same graphs for crossings, area and edge
length.

## Behaviour details

| Topic | Rule |
|---|---|
| Scope | All objects, or connected ones only. A selection can be laid out alone, keeping its bounding box's top-left corner in place. |
| Position of the result | The laid-out block keeps its previous top-left corner, so a diagram does not jump across the canvas. |
| Unconnected shapes | Placed in a tidy row beside the result when included. |
| Line labels | Reserve space along their edge in hierarchical layout. |
| Lines with manual midpoints | Midpoints are removed for lines between moved shapes, since they no longer make sense. Reported in the change report. |
| Locked objects | Fixed obstacles. |
| Flexible canvas | Resized afterwards as for any move. |
| Auto layout | The engine re-runs layout after any command that adds, removes or reconnects lines or shapes, as part of that command, so undo restores both. |
| Animation | The GUI interpolates positions between the two snapshots. It is presentation only. |

## Units

OmniGraffle stores hierarchical separations in inches and other parameters in
its own units. The model holds them as stored; conversion to points happens
inside the engine adapter, with the mapping fixed by the oracle.

## For Claude

Layout is what makes it practical to build a diagram without computing
coordinates:

```
diagrand build flow.dot -o flow.graffle --layout hierarchical --direction down
diagrand apply flow.graffle - <<'EOF'
add shape Rectangle --name audit --text "Audit log"
connect @save @audit
layout
EOF
```

The change report after `layout` lists how many shapes moved, the resulting
bounds, and any remaining line crossings, which `diagrand check` also counts.

## Tests

- Fixed graphs with known good layouts: no overlaps, ranks respected, direction honoured.
- Determinism: the same input gives the same output on every platform.
- Stability: adding one node to a laid-out diagram moves few existing nodes.
- Comparison against Graphviz, and against the oracle, on a set of reference graphs.
