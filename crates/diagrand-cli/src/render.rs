//! `diagrand render`: a picture of a canvas, as PNG, SVG or PDF.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_render::{
    Colors, DisplayList, DocumentImages, Omissions, Options, ShapeText, build_with, to_pdf, to_png,
    to_svg,
};

use crate::{Failure, canvas_heading, choose_canvas, display_name, open_document, text};

/// The kinds of picture the tool writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Format {
    Png,
    Svg,
    Pdf,
}

impl Format {
    const NAMES: &str = "png, svg, pdf";

    fn of_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "png" => Some(Self::Png),
            "svg" => Some(Self::Svg),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }
}

/// What `render` was asked for.
pub(crate) struct Request<'a> {
    pub file: &'a Path,
    pub output: &'a Path,
    pub canvas: Option<&'a str>,
    pub format: Option<Format>,
    pub scale: f64,
    pub transparent: bool,
    pub hidden_layers: bool,
    pub printing_only: bool,
}

pub(crate) fn run(request: &Request<'_>, out: &mut String) -> Result<(), Failure> {
    let format = match request.format.or_else(|| Format::of_path(request.output)) {
        Some(format) => format,
        None => {
            return Err(Failure::new(format!(
                "cannot tell what kind of picture {} should be",
                request.output.display()
            ))
            .hint(format!(
                "end the name in .png, .svg or .pdf, or say --format (one of: {})",
                Format::NAMES
            )));
        }
    };
    if !request.scale.is_finite() || request.scale <= 0.0 {
        return Err(
            Failure::new(format!("{} is not a usable scale", request.scale))
                .hint("the scale is pixels to the point: 1 is actual size, 2 is twice as sharp"),
        );
    }
    if same_file(request.file, request.output) {
        return Err(
            Failure::new("the picture would be written over the document itself")
                .hint("give -o a different name"),
        );
    }

    let (file, loaded) = open_document(request.file)?;
    let document = &loaded.document;
    let index = choose_canvas(document, request.canvas)?;
    let canvas = &document.canvases[index];

    let options = Options {
        background: !request.transparent,
        hidden_layers: request.hidden_layers,
        non_printing: !request.printing_only,
        text: true,
        grid: false,
        colors: Colors::of(document),
        area: None,
    };
    let mut painter = ShapeText::with_system_fonts();
    let mut images = DocumentImages::with_added(&file.resources, &document.added_images);
    let list = build_with(canvas, &options, &mut painter, &mut images);

    let bytes = match format {
        Format::Svg => to_svg(&list).into_bytes(),
        Format::Pdf => to_pdf(&list)
            .map_err(|error| Failure::new(format!("cannot write the picture: {error}")))?,
        Format::Png => to_png(&list, request.scale).map_err(|error| {
            Failure::new(format!("cannot paint the picture: {error}"))
                .hint("a smaller --scale makes a smaller picture")
        })?,
    };
    std::fs::write(request.output, &bytes).map_err(|error| {
        Failure::new(format!(
            "cannot write {}: {error}",
            request.output.display()
        ))
    })?;

    write!(
        out,
        "{} — {} → {}",
        display_name(request.file),
        canvas_heading(index, canvas),
        display_name(request.output),
    )?;
    let area = list.area;
    match format {
        Format::Png => writeln!(
            out,
            "  PNG {}×{} px ({}×{} pt at {}×)",
            (area.width() * request.scale).ceil(),
            (area.height() * request.scale).ceil(),
            text::number(area.width()),
            text::number(area.height()),
            text::number(request.scale),
        )?,
        Format::Svg | Format::Pdf => writeln!(
            out,
            "  {} {}×{} pt",
            if format == Format::Svg { "SVG" } else { "PDF" },
            text::number(area.width()),
            text::number(area.height()),
        )?,
    }
    if area.x0 != 0.0 || area.y0 != 0.0 {
        writeln!(
            out,
            "the picture's top left corner is the canvas point ({},{})",
            text::number(area.x0),
            text::number(area.y0)
        )?;
    }
    report_omissions(&list, out)?;
    let substitutions: Vec<String> = painter
        .substitutions()
        .map(|(requested, family)| format!("{} → {}", text::quote(requested), text::quote(family)))
        .collect();
    if !substitutions.is_empty() {
        writeln!(
            out,
            "fonts not on this machine, and what was used instead: {}",
            substitutions.join(", ")
        )?;
    }
    let last_resorts: Vec<String> = painter.last_resorts().map(text::quote).collect();
    if !last_resorts.is_empty() {
        writeln!(
            out,
            "symbols the document's fonts do not have, drawn in: {}",
            last_resorts.join(", ")
        )?;
    }
    if painter.missing_characters() > 0 {
        writeln!(
            out,
            "{} that no font on this machine has, drawn as its font draws what it lacks",
            text::count(painter.missing_characters(), "character", "characters"),
        )?;
    }
    Ok(())
}

/// Whether two paths name the same existing file.
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Says what the picture leaves out, so that nobody takes it for more than
/// it is.
fn report_omissions(list: &DisplayList, out: &mut String) -> Result<(), Failure> {
    let Omissions {
        unknown_shapes,
        images,
        fills,
        strokes,
        texts,
    } = &list.omissions;
    if list.omissions.is_empty() {
        return Ok(());
    }
    writeln!(out, "not drawn as the document asks:")?;
    if !unknown_shapes.is_empty() {
        let mut names: Vec<&str> = unknown_shapes
            .iter()
            .map(|(_, name)| name.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        let names: Vec<String> = names
            .iter()
            .take(ID_LIMIT)
            .map(|name| text::quote(name))
            .collect();
        writeln!(
            out,
            "  {} with an outline Diagrand does not know, drawn as a rectangle: {} (outlines: {}{})",
            text::count(unknown_shapes.len(), "shape", "shapes"),
            ids(&unknown_shapes.iter().map(|(id, _)| *id).collect::<Vec<_>>()),
            names.join(", "),
            if names.len() == ID_LIMIT { ", …" } else { "" },
        )?;
    }
    let mut line = |ids_: &[i64], what: &str| -> Result<(), Failure> {
        if !ids_.is_empty() {
            writeln!(out, "  {}: {}", what, ids(ids_))?;
        }
        Ok(())
    };
    line(
        images,
        "images the document does not hold, or of a kind Diagrand cannot read, left out",
    )?;
    line(
        fills,
        "stipple, marker and similar fills, drawn as a flat color",
    )?;
    line(strokes, "hand-drawn strokes, drawn as a plain line")?;
    line(texts, "text, left out")?;
    Ok(())
}

/// How many ids a line of the report lists before it says how many more
/// there are.
const ID_LIMIT: usize = 12;

fn ids(ids: &[i64]) -> String {
    let mut listed: Vec<String> = ids
        .iter()
        .take(ID_LIMIT)
        .map(|id| format!("#{id}"))
        .collect();
    if ids.len() > ID_LIMIT {
        listed.push(format!("and {} more", ids.len() - ID_LIMIT));
    }
    listed.join(" ")
}
