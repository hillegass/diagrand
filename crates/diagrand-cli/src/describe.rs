//! `diagrand describe`: the main listing of a document.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_engine::graph::Graph;
use diagrand_model::{
    Canvas, Connection, Fill, FillKind, Graphic, GraphicKind, Layer, Line, Point, Shape, Stroke,
};
use diagrand_text::rtf;

use crate::info::{Tally, canvas_size, write_issues};
use crate::text::{count, handle, number, quote, quote_limited};
use crate::{Failure, canvas_heading, choose_canvas, display_name, open_document};

/// How many objects of one canvas are listed unless `--all` is given.
const OBJECT_LIMIT: usize = 200;

/// What a listing is being written with.
struct Listing<'a> {
    out: &'a mut String,
    text_limit: usize,
    /// Objects still to be listed on this canvas before the listing is cut.
    budget: usize,
    /// Objects left out of this canvas's listing.
    omitted: usize,
    /// Whether any text was shortened.
    shortened: bool,
}

pub(crate) fn run(
    path: &Path,
    canvas: Option<&str>,
    all: bool,
    text_limit: usize,
    out: &mut String,
) -> Result<(), Failure> {
    let (file, loaded) = open_document(path)?;
    let document = &loaded.document;
    let chosen = match canvas {
        Some(choice) => Some(choose_canvas(document, Some(choice))?),
        None => None,
    };

    let layers: usize = document
        .canvases
        .iter()
        .map(|canvas| canvas.layers.len())
        .sum();
    let objects: usize = document
        .canvases
        .iter()
        .map(|canvas| Tally::of(canvas).total())
        .sum();
    writeln!(
        out,
        "{} — OmniGraffle document v{}, {} — {}, {}, {}",
        display_name(path),
        document.version,
        file.form,
        count(document.canvases.len(), "canvas", "canvases"),
        count(layers, "layer", "layers"),
        count(objects, "object", "objects"),
    )?;
    writeln!(
        out,
        "units: pt · origin top-left · y grows downward · listed back to front (a later line is drawn on top)"
    )?;

    let mut listing = Listing {
        out,
        text_limit,
        budget: 0,
        omitted: 0,
        shortened: false,
    };
    let mut any_omitted = false;
    for (index, canvas) in document.canvases.iter().enumerate() {
        if chosen.is_some_and(|chosen| chosen != index) {
            continue;
        }
        listing.budget = if all { usize::MAX } else { OBJECT_LIMIT };
        listing.omitted = 0;
        listing.canvas(index, canvas)?;
        any_omitted |= listing.omitted > 0;
    }
    let shortened = listing.shortened;

    writeln!(out)?;
    if any_omitted {
        writeln!(
            out,
            "long canvases were cut short: add --all to list every object"
        )?;
    }
    if shortened {
        writeln!(
            out,
            "long text was shortened: add --text-limit 0 to show it all"
        )?;
    }
    let issues: Vec<_> = loaded
        .issues
        .iter()
        .filter(|issue| match (issue.canvas, chosen) {
            (Some(canvas), Some(chosen)) => canvas == chosen + 1,
            _ => true,
        })
        .cloned()
        .collect();
    write!(out, "issues: ")?;
    write_issues(out, &issues, "  ")?;
    Ok(())
}

impl Listing<'_> {
    fn canvas(&mut self, index: usize, canvas: &Canvas) -> std::fmt::Result {
        writeln!(self.out)?;
        write!(
            self.out,
            "{}  {}",
            canvas_heading(index, canvas),
            canvas_size(canvas)
        )?;
        let background = canvas
            .background
            .as_ref()
            .map(|background| &background.style.fill)
            .filter(|fill| fill.draws && fill.color.is_some());
        if let Some(fill) = background {
            write!(self.out, "  background {}", fill.effective_color().hex())?;
        }
        if let Some(spacing) = canvas.grid.spacing
            && (canvas.grid.visible || canvas.grid.snaps)
        {
            write!(self.out, "  grid {}", number(spacing))?;
            if canvas.grid.visible {
                write!(self.out, " shown")?;
            }
            if canvas.grid.snaps {
                write!(self.out, " snap")?;
            }
        }
        writeln!(self.out)?;

        // Back to front: the last layer of the sidebar first. The one new
        // objects go on is said to be active.
        let active = canvas
            .active_layer
            .min(canvas.layers.len().saturating_sub(1));
        for (position, layer) in canvas.layers.iter().enumerate().rev() {
            self.layer(position, layer, position == active)?;
        }

        if self.omitted > 0 {
            writeln!(
                self.out,
                "    … {} not listed",
                count(self.omitted, "more object", "more objects")
            )?;
        }
        self.graph(canvas)
    }

    fn layer(&mut self, position: usize, layer: &Layer, active: bool) -> std::fmt::Result {
        let mut states = vec![
            if layer.visible { "visible" } else { "hidden" },
            if layer.locked { "locked" } else { "unlocked" },
            if layer.prints {
                "prints"
            } else {
                "does not print"
            },
        ];
        if layer.artboard {
            states.push("artboards");
        }
        if active {
            states.push("active");
        }
        writeln!(
            self.out,
            "  layer {} {}  {}",
            position + 1,
            quote(&layer.name),
            states.join(" · ")
        )?;
        if layer.graphics.is_empty() {
            writeln!(self.out, "    (empty)")?;
        }
        for graphic in &layer.graphics {
            self.graphic(graphic, 2)?;
        }
        Ok(())
    }

    fn graphic(&mut self, graphic: &Graphic, depth: usize) -> std::fmt::Result {
        if self.budget == 0 {
            graphic.walk(0, &mut |_, _| self.omitted += 1);
            return Ok(());
        }
        self.budget -= 1;

        let mut parts = vec![reference(graphic)];
        match &graphic.kind {
            GraphicKind::Shape(shape) => self.shape(graphic, shape, &mut parts),
            GraphicKind::Line(line) => self.line(graphic, line, &mut parts),
            GraphicKind::Group(group) | GraphicKind::Table(group) => {
                let kind = if matches!(graphic.kind, GraphicKind::Table(_)) {
                    "table"
                } else {
                    "group"
                };
                parts.push(kind.into());
                if let Some(bounds) = graphic.bounds() {
                    parts.push(frame(bounds.x, bounds.y, bounds.width, bounds.height));
                }
                parts.push(count(group.members.len(), "member", "members"));
                if group.connects_as_one {
                    parts.push("connects as one".into());
                }
                common(graphic, &mut parts);
            }
            GraphicKind::Other(class) => {
                parts.push(format!("unknown {}", quote(class)));
            }
        }
        writeln!(self.out, "{}{}", "  ".repeat(depth), parts.join("  "))?;

        for member in graphic.members() {
            self.graphic(member, depth + 1)?;
        }
        Ok(())
    }

    fn shape(&mut self, graphic: &Graphic, shape: &Shape, parts: &mut Vec<String>) {
        // A stand-alone magnet: a point lines attach to, said by its middle.
        if diagrand_engine::magnets::is_stand_alone(graphic) {
            let middle = shape.bounds.center();
            parts.push(format!(
                "magnet  ({},{})",
                number(middle.x),
                number(middle.y)
            ));
            common(graphic, parts);
            return;
        }
        if let Some(label) = &shape.label_of {
            parts.push(format!("label on #{}", label.line));
        } else if let Some(image) = shape.image {
            parts.push(format!("image {image}"));
        } else {
            parts.push(format!("shape {}", shape_name(&shape.shape)));
        }
        let bounds = &shape.bounds;
        parts.push(frame(bounds.x, bounds.y, bounds.width, bounds.height));
        common(graphic, parts);
        if shape.label_of.is_none() || graphic.style.fill.draws {
            parts.push(fill(&graphic.style.fill));
        }
        if shape.label_of.is_none() || graphic.style.stroke.draws {
            parts.push(stroke(&graphic.style.stroke));
        }
        if graphic.style.shadow.draws {
            parts.push("shadow".into());
        }
        if let Some(source) = &shape.text.rtf {
            let plain = rtf::plain_text(source);
            if !plain.is_empty() {
                parts.push(self.text(&plain));
            }
        }
    }

    fn line(&mut self, graphic: &Graphic, line: &Line, parts: &mut Vec<String>) {
        parts.push(format!("line {}", graphic.style.stroke.routing.name()));
        let end = |connection: &Option<Connection>, point: Option<&Point>| match connection {
            Some(Connection {
                target,
                magnet: Some(magnet),
                ..
            }) => format!("#{target} magnet {magnet}"),
            Some(connection) => format!("#{}", connection.target),
            None => match point {
                Some(point) => format!("({},{})", number(point.x), number(point.y)),
                None => "(nowhere)".into(),
            },
        };
        let mut route = format!(
            "{} → {}",
            end(&line.tail, line.points.first()),
            end(&line.head, line.points.last())
        );
        if line.points.len() > 2 {
            write!(
                route,
                " via {}",
                count(line.points.len() - 2, "point", "points")
            )
            .expect("writing to a string cannot fail");
        }
        parts.push(route);
        common(graphic, parts);
        parts.push(stroke(&graphic.style.stroke));
        let stroke = &graphic.style.stroke;
        if stroke.tail_arrow.is_some() || stroke.head_arrow.is_some() {
            let name = |arrow: &Option<String>| match arrow {
                Some(arrow) => shape_name(arrow),
                None => "none".into(),
            };
            parts.push(format!(
                "arrow {}→{}",
                name(&stroke.tail_arrow),
                name(&stroke.head_arrow)
            ));
        }
        if graphic.style.shadow.draws {
            parts.push("shadow".into());
        }
    }

    /// Writes a piece of document text, shortened to the listing's limit.
    fn text(&mut self, text: &str) -> String {
        let (quoted, shortened) = quote_limited(text, self.text_limit);
        self.shortened |= shortened;
        quoted
    }

    fn graph(&mut self, canvas: &Canvas) -> std::fmt::Result {
        let graph = Graph::of(canvas);
        if graph.edges.is_empty() {
            return Ok(());
        }
        let summary = graph.summary();
        let ids = |ids: &[i64]| {
            const SHOWN: usize = 12;
            let mut text: Vec<String> = ids.iter().take(SHOWN).map(|id| format!("#{id}")).collect();
            if ids.len() > SHOWN {
                text.push(format!("and {} more", ids.len() - SHOWN));
            }
            text.join(" ")
        };
        write!(
            self.out,
            "  graph: {} · {} · {} · {}",
            count(graph.nodes.len(), "node", "nodes"),
            count(graph.edges.len(), "edge", "edges"),
            count(summary.components.len(), "component", "components"),
            if summary.cyclic {
                "has cycles"
            } else {
                "acyclic"
            },
        )?;
        if !summary.roots.is_empty() {
            write!(self.out, " · roots {}", ids(&summary.roots))?;
        }
        if !summary.leaves.is_empty() {
            write!(self.out, " · leaves {}", ids(&summary.leaves))?;
        }
        writeln!(self.out)
    }
}

/// `describe FILE OBJECTS`: the objects named or selected, of one canvas,
/// each on a line, back to front.
pub(crate) fn run_only(
    path: &Path,
    objects: &[String],
    canvas: Option<&str>,
    all: bool,
    text_limit: usize,
    out: &mut String,
) -> Result<(), Failure> {
    let (_, loaded) = open_document(path)?;
    let index = choose_canvas(&loaded.document, canvas)?;
    let canvas = &loaded.document.canvases[index];
    let chosen = crate::edit::resolve(canvas, objects)?;
    writeln!(
        out,
        "{} — {}",
        display_name(path),
        crate::canvas_heading(index, canvas)
    )?;
    writeln!(
        out,
        "{}, back to front",
        count(chosen.len(), "object", "objects")
    )?;
    let mut listing = Listing {
        out,
        text_limit,
        budget: if all { usize::MAX } else { OBJECT_LIMIT },
        omitted: 0,
        shortened: false,
    };
    // In the order they are drawn, whatever order they were named in.
    let mut failed = Ok(());
    canvas.walk(|graphic, _| {
        if !chosen.contains(&graphic.id) || failed.is_err() {
            return;
        }
        if listing.budget == 0 {
            listing.omitted += 1;
            return;
        }
        listing.budget -= 1;
        // Each by itself: what is inside a group is listed only if it was
        // chosen too.
        let mut line = String::new();
        let mut one = Listing {
            out: &mut line,
            text_limit,
            budget: 1,
            omitted: 0,
            shortened: false,
        };
        failed = one.graphic(graphic, 0);
        listing.shortened |= one.shortened;
        let first = line.lines().next().unwrap_or_default();
        failed = failed.and_then(|()| writeln!(listing.out, "  {first}"));
    });
    failed?;
    let (omitted, shortened) = (listing.omitted, listing.shortened);
    if omitted > 0 {
        writeln!(
            out,
            "  … {} not listed: add --all to list every one",
            count(omitted, "more object", "more objects")
        )?;
    }
    if shortened {
        writeln!(
            out,
            "long text was shortened: add --text-limit 0 to show it all"
        )?;
    }
    Ok(())
}

/// The line a listing gives a graphic, without what is inside it: its
/// reference, kind, place, style and text.
pub(crate) fn one_line(graphic: &Graphic) -> String {
    let mut out = String::new();
    let mut listing = Listing {
        out: &mut out,
        text_limit: crate::text::DEFAULT_TEXT_LIMIT,
        budget: 1,
        omitted: 0,
        shortened: false,
    };
    // Writing to a string cannot fail.
    let _ = listing.graphic(graphic, 0);
    out.lines().next().unwrap_or_default().to_owned()
}

/// `#12`, or `#12 @start` for a graphic with a name.
pub(crate) fn reference(graphic: &Graphic) -> String {
    match &graphic.name {
        Some(name) => format!("#{} {}", graphic.id, handle(name)),
        None => format!("#{}", graphic.id),
    }
}

/// The value of a property as a report shows it. Text from the document
/// is in quotes, cut to `limit` characters (0 for all of it); the name of
/// an arrowhead is bare if it is a plain word, as the built-in ones are.
/// A number, a color, a choice from a list are as they are.
pub(crate) fn shown(property: &str, value: &str, limit: usize) -> String {
    use diagrand_engine::properties::{Kind, find};
    match find(property).map(|property| property.kind) {
        Some(Kind::Text | Kind::ShapeName) => quote_limited(value, limit).0,
        Some(Kind::ArrowName) => shape_name(value),
        None if property == "layer.name" => quote_limited(value, limit).0,
        _ => value.to_owned(),
    }
}

/// The name of a shape or an arrowhead. Built-in names are single words and
/// are written bare; anything else is document text and is quoted.
fn shape_name(name: &str) -> String {
    let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric());
    if plain {
        name.to_owned()
    } else {
        quote_limited(name, 40).0
    }
}

/// `(x,y) w×h`
fn frame(x: f64, y: f64, width: f64, height: f64) -> String {
    format!(
        "({},{}) {}×{}",
        number(x),
        number(y),
        number(width),
        number(height)
    )
}

/// The properties any graphic may have, shown only when they are set.
fn common(graphic: &Graphic, parts: &mut Vec<String>) {
    if graphic.rotation != 0.0 {
        parts.push(format!("rotated {}", number(graphic.rotation)));
    }
    match (graphic.flipped_horizontally, graphic.flipped_vertically) {
        (true, true) => parts.push("flipped both ways".into()),
        (true, false) => parts.push("flipped horizontally".into()),
        (false, true) => parts.push("flipped vertically".into()),
        (false, false) => {}
    }
    if graphic.locked {
        parts.push("locked".into());
    }
}

fn fill(fill: &Fill) -> String {
    if !fill.draws {
        return "fill none".into();
    }
    let color = fill.effective_color().hex();
    match fill.kind {
        FillKind::Solid => format!("fill {color}"),
        FillKind::Linear | FillKind::Radial => match &fill.gradient_color {
            Some(end) => format!("fill {} {color}→{}", fill.kind.name(), end.hex()),
            None => format!("fill {} {color}", fill.kind.name()),
        },
        FillKind::Stipple | FillKind::Marker => format!("fill {} {color}", fill.kind.name()),
        FillKind::Other(code) => format!("fill type-{code} {color}"),
    }
}

fn stroke(stroke: &Stroke) -> String {
    if !stroke.draws {
        return "stroke none".into();
    }
    let mut text = format!(
        "stroke {} {}",
        stroke.effective_color().hex(),
        number(stroke.width)
    );
    if stroke.pattern != 0 {
        write!(text, " dash {}", stroke.pattern).expect("writing to a string cannot fail");
    }
    if stroke.gap_ratio.is_some() {
        text.push_str(" double");
    }
    for (set, word) in [
        (stroke.inner, " inner"),
        (stroke.outer, " outer"),
        (stroke.freehand, " freehand"),
    ] {
        if set {
            text.push_str(word);
        }
    }
    if stroke.corner_radius != 0.0 {
        write!(text, " corner {}", number(stroke.corner_radius))
            .expect("writing to a string cannot fail");
    }
    text
}
