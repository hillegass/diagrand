//! `build`: a document from a graph written in DOT, laid out.
//!
//! The graph is read by the engine (`diagrand_engine::dot`). Here its
//! nodes become shapes and its edges lines, by the very steps `add` and
//! `connect` take, and the whole is then laid out by `layout`. So what
//! `build` makes is what those commands would have made, typed one by one.
//!
//! What DOT says and Diagrand has no use for is counted and said, not
//! passed over in silence.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use diagrand_engine::dot::{self, Graph};

use crate::edit::{self, Edit, Placement, Target};
use crate::text::{count, quote};
use crate::{Failure, Way, display_name};

/// What `build` is told.
pub(crate) struct Request<'a> {
    pub input: &'a Path,
    pub output: &'a Path,
    pub title: Option<&'a str>,
    pub direction: Option<Way>,
    pub force: bool,
    pub dry_run: bool,
}

/// DOT's names for shapes, and the outline each becomes. What is not here
/// becomes a rectangle, and is said.
const SHAPES: &[(&str, &str)] = &[
    ("box", "Rectangle"),
    ("rect", "Rectangle"),
    ("rectangle", "Rectangle"),
    ("square", "Rectangle"),
    ("plaintext", "Rectangle"),
    ("plain", "Rectangle"),
    ("none", "Rectangle"),
    ("ellipse", "Circle"),
    ("oval", "Circle"),
    ("circle", "Circle"),
    ("doublecircle", "Circle"),
    ("point", "Circle"),
    ("diamond", "Diamond"),
    ("mdiamond", "Diamond"),
    ("pentagon", "Pentagon"),
    ("hexagon", "Hexagon"),
    ("octagon", "Octagon"),
    ("doubleoctagon", "Octagon"),
    ("house", "House"),
    ("triangle", "VerticalTriangle"),
    ("parallelogram", "Parallelogram"),
    ("trapezium", "Trapazoid"),
    ("cylinder", "Cylinder"),
    ("note", "NoteShape"),
    ("star", "Star"),
];

/// DOT's names for arrowheads, and ours.
const ARROWS: &[(&str, &str)] = &[
    ("normal", "FilledArrow"),
    ("none", "none"),
    ("empty", "Arrow"),
    ("onormal", "Arrow"),
    ("vee", "StickArrow"),
    ("open", "StickArrow"),
    ("dot", "FilledBall"),
    ("odot", "Ball"),
    ("diamond", "FilledDiamond"),
    ("odiamond", "Diamond"),
    ("box", "FilledBox"),
    ("obox", "Box"),
    ("crow", "CrowsFeet"),
    ("tee", "Bar"),
];

/// The colors DOT has names for that a diagram is likely to use, as
/// Graphviz draws them.
const COLORS: &[(&str, &str)] = &[
    ("black", "#000000"),
    ("white", "#FFFFFF"),
    ("red", "#FF0000"),
    ("green", "#00FF00"),
    ("blue", "#0000FF"),
    ("yellow", "#FFFF00"),
    ("orange", "#FFA500"),
    ("purple", "#A020F0"),
    ("pink", "#FFC0CB"),
    ("brown", "#A52A2A"),
    ("cyan", "#00FFFF"),
    ("magenta", "#FF00FF"),
    ("gray", "#C0C0C0"),
    ("grey", "#C0C0C0"),
    ("lightgray", "#D3D3D3"),
    ("lightgrey", "#D3D3D3"),
    ("darkgray", "#A9A9A9"),
    ("darkgrey", "#A9A9A9"),
    ("dimgray", "#696969"),
    ("dimgrey", "#696969"),
    ("lightblue", "#ADD8E6"),
    ("skyblue", "#87CEEB"),
    ("steelblue", "#4682B4"),
    ("navy", "#000080"),
    ("darkblue", "#00008B"),
    ("lightgreen", "#90EE90"),
    ("darkgreen", "#006400"),
    ("forestgreen", "#228B22"),
    ("lightyellow", "#FFFFE0"),
    ("gold", "#FFD700"),
    ("khaki", "#F0E68C"),
    ("beige", "#F5F5DC"),
    ("tan", "#D2B48C"),
    ("salmon", "#FA8072"),
    ("coral", "#FF7F50"),
    ("tomato", "#FF6347"),
    ("crimson", "#DC143C"),
    ("firebrick", "#B22222"),
    ("darkred", "#8B0000"),
    ("maroon", "#B03060"),
    ("lightpink", "#FFB6C1"),
    ("lavender", "#E6E6FA"),
    ("violet", "#EE82EE"),
    ("plum", "#DDA0DD"),
    ("orchid", "#DA70D6"),
    ("indigo", "#4B0082"),
    ("turquoise", "#40E0D0"),
    ("teal", "#008080"),
    ("aquamarine", "#7FFFD4"),
    ("lightcyan", "#E0FFFF"),
    ("wheat", "#F5DEB3"),
    ("ivory", "#FFFFF0"),
    ("linen", "#FAF0E6"),
    ("whitesmoke", "#F5F5F5"),
    ("gainsboro", "#DCDCDC"),
    ("silver", "#C0C0C0"),
    ("slategray", "#708090"),
    ("slategrey", "#708090"),
    ("transparent", "#FFFFFF00"),
];

/// A color as DOT writes one, as `set` takes one: a name Graphviz has,
/// or `#RRGGBB`, or `#RRGGBBAA`.
fn color(written: &str) -> Option<String> {
    let written = written.trim();
    if let Some(digits) = written.strip_prefix('#') {
        let plain = matches!(digits.len(), 6 | 8) && digits.chars().all(|c| c.is_ascii_hexdigit());
        return plain.then(|| format!("#{}", digits.to_uppercase()));
    }
    let name = written.to_lowercase();
    COLORS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, hex)| (*hex).to_owned())
}

/// A number DOT gives, within bounds that keep it sensible.
fn amount(written: &str, least: f64, most: f64) -> Option<f64> {
    let value: f64 = written.trim().parse().ok()?;
    (value.is_finite() && value >= least && value <= most).then_some(value)
}

/// What DOT said that was not used, to be said at the end.
#[derive(Default)]
struct Unused {
    /// `name=value` of attributes, with how many times each was met.
    attributes: BTreeMap<String, usize>,
    /// Lines from a node to itself, which are not drawn.
    loops: usize,
}

impl Unused {
    fn attribute(&mut self, name: &str, value: &str) {
        // The value is the file's own text, and is quoted when printed.
        let shown: String = value.chars().take(24).collect();
        *self
            .attributes
            .entry(format!("{name}={}", quote(&shown)))
            .or_default() += 1;
    }
}

/// The settings a node's or an edge's attributes come to, as `name=value`
/// for `set`, and what of them had no use.
fn style(attributes: &BTreeMap<String, String>, is_node: bool, unused: &mut Unused) -> Vec<String> {
    let mut settings: Vec<String> = Vec::new();
    let mut set = |name: &str, value: String| settings.push(format!("{name}={value}"));
    let styles: Vec<&str> = attributes
        .get("style")
        .map(|style| style.split(',').map(str::trim).collect())
        .unwrap_or_default();
    for (name, value) in attributes {
        let used = match name.as_str() {
            // Dealt with by whoever makes the shape or the line.
            "label" | "shape" | "width" | "height" | "arrowhead" | "arrowtail" | "dir" => true,
            "color" => color(value).map(|hex| set("stroke.color", hex)).is_some(),
            "fillcolor" if is_node => color(value).map(|hex| set("fill.color", hex)).is_some(),
            "fontcolor" if is_node => color(value).map(|hex| set("text.color", hex)).is_some(),
            "fontsize" if is_node => amount(value, 1.0, 2000.0)
                .map(|size| set("font.size", size.to_string()))
                .is_some(),
            "penwidth" => amount(value, 0.0, 1000.0)
                .map(|width| set("stroke.width", width.to_string()))
                .is_some(),
            "style" => {
                for style in &styles {
                    match *style {
                        "dashed" => set("stroke.dash", "1".into()),
                        "dotted" => set("stroke.dash", "2".into()),
                        "bold" => set("stroke.width", "2".into()),
                        "invis" if is_node => {
                            set("fill", "none".into());
                            set("stroke", "none".into());
                        }
                        // The shape's own doing, or nothing to do.
                        "filled" | "rounded" | "solid" | "" => {}
                        other => unused.attribute("style", other),
                    }
                }
                true
            }
            _ => false,
        };
        if !used {
            unused.attribute(name, value);
        }
    }
    // A node said to be filled, with no fill color of its own, is filled
    // with its stroke's color, or with Graphviz's light grey.
    if is_node && styles.contains(&"filled") && !attributes.contains_key("fillcolor") {
        let fill = attributes
            .get("color")
            .and_then(|written| color(written))
            .unwrap_or_else(|| "#D3D3D3".into());
        settings.push(format!("fill.color={fill}"));
    }
    settings
}

/// Makes the graph's shapes and lines on the document that is open, and
/// lays them out. Returns a few words on what was made.
fn make(
    edit: &mut Edit<'_>,
    graph: &Graph,
    direction: Option<Way>,
    unused: &mut Unused,
) -> Result<String, Failure> {
    // Each node's shape, by the node's name in the graph.
    let mut made: BTreeMap<&str, String> = BTreeMap::new();
    let mut last: Option<String> = None;
    for node in &graph.nodes {
        let attributes = &node.attributes;
        let written = attributes.get("shape").map_or("ellipse", String::as_str);
        let kind = written.to_lowercase();
        let outline = match SHAPES.iter().find(|(known, _)| *known == kind) {
            Some((_, outline)) => *outline,
            None => {
                unused.attribute("shape", written);
                "Rectangle"
            }
        };
        let rounded = attributes
            .get("style")
            .is_some_and(|style| style.split(',').any(|part| part.trim() == "rounded"));
        let outline = match (outline, rounded) {
            ("Rectangle", true) => "RoundRect",
            (outline, _) => outline,
        };
        let mut settings = style(attributes, true, unused);
        if matches!(kind.as_str(), "plaintext" | "plain" | "none") {
            settings.push("fill=none".into());
            settings.push("stroke=none".into());
        }
        let text = dot::label(
            attributes.get("label").map_or("\\N", String::as_str),
            &node.id,
        );
        // A size, where both sides are given: DOT's are in inches.
        let side = |name: &str| {
            attributes
                .get(name)
                .and_then(|written| amount(written, 0.05, 200.0))
                .map(|inches| inches * 72.0)
        };
        let (width, height) = match (side("width"), side("height")) {
            (Some(width), Some(height)) => (Some(width), Some(height)),
            _ => (None, None),
        };
        // In a row to begin with; the layout puts each where it goes.
        let placement = Placement {
            at: last.is_none().then_some("40,40"),
            right_of: last.as_deref(),
            left_of: None,
            below: None,
            above: None,
            gap: 40.0,
            width,
            height,
        };
        // A node's name is kept as the shape's, where it is a plain word:
        // the shape can then be found by it afterwards.
        let plain = !node.id.is_empty()
            && node
                .id
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
        let before = edit.mark();
        edit::step_add_shape(
            edit,
            outline,
            plain.then_some(node.id.as_str()),
            Some(&text)
                .filter(|text| !text.trim().is_empty())
                .map(String::as_str),
            &placement,
            &settings,
        )?;
        let Some(id) = edit.made_since(before).first().copied() else {
            continue;
        };
        last = Some(format!("#{id}"));
        made.insert(&node.id, format!("#{id}"));
    }

    let mut lines = 0;
    for edge in &graph.edges {
        let (Some(tail), Some(head)) = (made.get(edge.tail.as_str()), made.get(edge.head.as_str()))
        else {
            continue;
        };
        if tail == head {
            unused.loops += 1;
            continue;
        }
        let attributes = &edge.attributes;
        let mut settings = style(attributes, false, unused);
        // Which ends have arrowheads: in a graph that is not directed,
        // neither, unless it says so.
        let arrow = |name: &str, unused: &mut Unused| -> Option<&'static str> {
            let written = attributes.get(name)?;
            let found = ARROWS
                .iter()
                .find(|(known, _)| *known == written.to_lowercase())
                .map(|(_, ours)| *ours);
            if found.is_none() {
                unused.attribute(name, written);
            }
            found
        };
        let which = attributes.get("dir").map_or(
            if graph.directed { "forward" } else { "none" },
            String::as_str,
        );
        let (at_tail, at_head) = match which {
            "back" => (true, false),
            "both" => (true, true),
            "none" => (false, false),
            _ => (false, true),
        };
        let head_arrow = arrow("arrowhead", unused).unwrap_or("FilledArrow");
        let tail_arrow = arrow("arrowtail", unused).unwrap_or("FilledArrow");
        settings.push(format!(
            "head={}",
            if at_head { head_arrow } else { "none" }
        ));
        settings.push(format!(
            "tail={}",
            if at_tail { tail_arrow } else { "none" }
        ));
        let label = attributes
            .get("label")
            .map(|written| dot::label(written, ""))
            .filter(|label| !label.trim().is_empty());
        edit::step_connect(
            edit,
            tail,
            head,
            label.as_deref(),
            &[],
            &settings,
            (None, None),
        )?;
        lines += 1;
    }

    // Laid out, if there is anything to go by: otherwise they stay in
    // their row.
    let inches = |name: &str, otherwise: f64| {
        graph
            .attributes
            .get(name)
            .and_then(|written| amount(written, 0.02, 100.0))
            .map_or(otherwise, |inches| (inches * 72.0).round())
    };
    let way = direction.unwrap_or_else(|| {
        match graph
            .attributes
            .get("rankdir")
            .map(|way| way.to_uppercase())
        {
            Some(way) if way == "LR" => Way::Right,
            Some(way) if way == "RL" => Way::Left,
            Some(way) if way == "BT" => Way::Up,
            _ => Way::Down,
        }
    });
    for (name, value) in &graph.attributes {
        if !matches!(name.as_str(), "rankdir" | "ranksep" | "nodesep" | "label") {
            unused.attribute(name, value);
        }
    }
    let mut summary = format!(
        "built {} and {}",
        count(made.len(), "shape", "shapes"),
        count(lines, "line", "lines")
    );
    if lines > 0 {
        let laid = edit::step_layout(
            edit,
            &[],
            way,
            inches("ranksep", 60.0),
            inches("nodesep", 40.0),
        )?;
        // "laid out to run down: 5 objects moved": the first part.
        let how = laid.split(':').next().unwrap_or_default();
        write!(summary, ", {how}")?;
    }
    // What is said of each thing is that it was made, and where it ended.
    edit.keep_only_what_was_made();
    Ok(summary)
}

pub(crate) fn run(request: &Request<'_>, out: &mut String) -> Result<(), Failure> {
    let how = "a graph is written in DOT: digraph { a -> b; b -> c [label=\"then\"]; }";
    let from = display_name(request.input);
    let text = if request.input == Path::new("-") {
        let mut text = String::new();
        std::io::Read::read_to_string(
            &mut std::io::Read::take(std::io::stdin(), dot::LARGEST as u64 + 1),
            &mut text,
        )
        .map_err(|error| Failure::new(format!("cannot read the graph: {error}")))?;
        text
    } else {
        let size = std::fs::metadata(request.input)
            .map_err(|error| Failure::new(format!("cannot read {from}: {error}")).hint(how))?
            .len();
        if size > dot::LARGEST as u64 {
            return Err(Failure::new(format!(
                "{from} is too large to be read as a graph"
            )));
        }
        std::fs::read_to_string(request.input)
            .map_err(|error| Failure::new(format!("cannot read {from}: {error}")).hint(how))?
    };
    let graph = dot::parse(&text)
        .map_err(|why| Failure::new(format!("{from} is not a graph: {why}")).hint(how))?;
    if graph.nodes.is_empty() {
        return Err(Failure::new(format!("{from} is a graph with nothing in it")).hint(how));
    }
    if request.output.exists() && !request.force && !request.dry_run {
        return Err(
            Failure::new(format!("{} is already there", request.output.display()))
                .hint("choose another name, or give --force to write over it"),
        );
    }

    // The canvas is called what the graph is called, unless told.
    let stem = request
        .input
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| stem != "-");
    let title = request
        .title
        .map(str::to_owned)
        .or_else(|| {
            graph
                .attributes
                .get("label")
                .map(|label| dot::label(label, ""))
        })
        .or_else(|| graph.name.clone())
        .or(stem)
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| "Canvas 1".to_owned());

    // An empty document, made aside, is what the graph is built on; what
    // comes of it is written where it was asked for, or nowhere if
    // anything goes wrong.
    let aside = std::env::temp_dir().join(format!("diagrand-build-{}", std::process::id()));
    std::fs::create_dir_all(&aside)
        .map_err(|error| Failure::new(format!("cannot make a place to work in: {error}")))?;
    let blank = aside.join(
        request
            .output
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("diagram.graffle")),
    );
    let mut unused = Unused::default();
    let came =
        crate::new::run(&blank, &title, None, false, true, &mut String::new()).and_then(|()| {
            let target = Target {
                file: &blank,
                canvas: None,
                output: Some(request.output),
                dry_run: request.dry_run,
                scratch: true,
            };
            edit::run(&target, out, |edit| {
                make(edit, &graph, request.direction, &mut unused)
            })
        });
    let _ = std::fs::remove_dir_all(&aside);
    came?;

    if unused.loops > 0 {
        writeln!(
            out,
            "left out: {} from a node to itself",
            count(unused.loops, "line", "lines")
        )?;
    }
    if !unused.attributes.is_empty() {
        const SHOWN: usize = 12;
        let mut said: Vec<String> = unused
            .attributes
            .iter()
            .take(SHOWN)
            .map(|(what, times)| match times {
                1 => what.clone(),
                times => format!("{what} ×{times}"),
            })
            .collect();
        if unused.attributes.len() > SHOWN {
            said.push(format!("and {} more", unused.attributes.len() - SHOWN));
        }
        writeln!(out, "not used, of what the graph said: {}", said.join(", "))?;
    }
    Ok(())
}
