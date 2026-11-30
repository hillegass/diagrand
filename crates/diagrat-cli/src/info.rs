//! `diagrat info`: a document on one screen.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use diagrat_format::graffle::GraffleFile;
use diagrat_model::{Canvas, Document, GraphicKind, Issue, ModelError};
use diagrat_text::rtf;

use crate::text::{count, number, quote};
use crate::{Failure, display_name, open_file};

/// How many of each kind of object there are, at every level of nesting.
#[derive(Default)]
pub(crate) struct Tally {
    pub(crate) shapes: usize,
    pub(crate) lines: usize,
    pub(crate) labels: usize,
    pub(crate) images: usize,
    pub(crate) groups: usize,
    pub(crate) tables: usize,
    pub(crate) others: usize,
}

impl Tally {
    pub(crate) fn of(canvas: &Canvas) -> Self {
        let mut tally = Self::default();
        canvas.walk(|graphic, _| match &graphic.kind {
            GraphicKind::Shape(shape) if shape.label_of.is_some() => tally.labels += 1,
            GraphicKind::Shape(shape) if shape.image.is_some() => tally.images += 1,
            GraphicKind::Shape(_) => tally.shapes += 1,
            GraphicKind::Line(_) => tally.lines += 1,
            GraphicKind::Group(_) => tally.groups += 1,
            GraphicKind::Table(_) => tally.tables += 1,
            GraphicKind::Other(_) => tally.others += 1,
        });
        tally
    }

    pub(crate) fn total(&self) -> usize {
        self.shapes
            + self.lines
            + self.labels
            + self.images
            + self.groups
            + self.tables
            + self.others
    }

    fn add(&mut self, other: &Tally) {
        self.shapes += other.shapes;
        self.lines += other.lines;
        self.labels += other.labels;
        self.images += other.images;
        self.groups += other.groups;
        self.tables += other.tables;
        self.others += other.others;
    }

    /// `12: 7 shapes, 3 lines, 2 line labels`, or `none`.
    fn describe(&self) -> String {
        let parts: Vec<String> = [
            (self.shapes, "shape", "shapes"),
            (self.lines, "line", "lines"),
            (self.labels, "line label", "line labels"),
            (self.images, "image", "images"),
            (self.groups, "group", "groups"),
            (self.tables, "table", "tables"),
            (self.others, "of an unknown kind", "of an unknown kind"),
        ]
        .into_iter()
        .filter(|(n, _, _)| *n > 0)
        .map(|(n, singular, plural)| count(n, singular, plural))
        .collect();
        if parts.is_empty() {
            "none".into()
        } else {
            format!("{}: {}", self.total(), parts.join(", "))
        }
    }
}

/// The size and sizing of a canvas: `800×600 fixed`.
pub(crate) fn canvas_size(canvas: &Canvas) -> String {
    match canvas.size {
        Some(size) => format!(
            "{}×{} {}",
            number(size.width),
            number(size.height),
            canvas.sizing.name()
        ),
        None => format!("{}, size not stated", canvas.sizing.name()),
    }
}

/// Writes the list of issues found in a document, under a heading line that
/// the caller has begun.
pub(crate) fn write_issues(out: &mut String, issues: &[Issue], indent: &str) -> std::fmt::Result {
    if issues.is_empty() {
        return writeln!(out, "none");
    }
    writeln!(out, "{}", issues.len())?;
    for issue in issues {
        write!(out, "{indent}{}", issue.kind.name())?;
        if let Some(canvas) = issue.canvas {
            write!(out, "  canvas {canvas}")?;
        }
        if let Some(graphic) = issue.graphic {
            write!(out, "  #{graphic}")?;
        }
        writeln!(out, "  {}", issue.message)?;
    }
    Ok(())
}

pub(crate) fn run(path: &Path, out: &mut String) -> Result<(), Failure> {
    let file = open_file(path)?;
    writeln!(out, "{}", display_name(path))?;

    let version = file
        .data
        .as_dictionary()
        .and_then(|root| root.get("GraphDocumentVersion"))
        .and_then(|version| version.as_signed_integer());
    match Document::from_plist(&file.data) {
        Ok(loaded) => {
            write_format(out, &file, Some(loaded.document.version))?;
            write_document(out, &loaded.document)?;
            write_resources(out, &file)?;
            write!(out, "  issues      ")?;
            write_issues(out, &loaded.issues, "    ")?;
        }
        Err(error @ ModelError::LegacyLayout { .. }) => {
            // An old document can still be identified, if not read.
            write_format(out, &file, version)?;
            write_resources(out, &file)?;
            writeln!(out, "  not read    {error}")?;
            writeln!(
                out,
                "              `diagrat raw` can still show what is in it"
            )?;
        }
        Err(error) => {
            return Err(Failure::new(format!(
                "cannot read {}: {error}",
                path.display()
            )));
        }
    }
    Ok(())
}

fn write_format(out: &mut String, file: &GraffleFile, version: Option<i64>) -> std::fmt::Result {
    write!(out, "  format      OmniGraffle document")?;
    if let Some(version) = version {
        write!(out, ", schema version {version}")?;
    }
    writeln!(out, " ({})", file.form)
}

fn write_document(out: &mut String, document: &Document) -> std::fmt::Result {
    if !document.application.is_empty() {
        let application: Vec<String> = document
            .application
            .iter()
            .map(|part| quote(part))
            .collect();
        writeln!(out, "  written by  {}", application.join(" "))?;
    }
    for (label, when, who) in [
        ("created ", &document.created, &document.creator),
        ("modified", &document.modified, &document.modifier),
    ] {
        let mut parts = Vec::new();
        if let Some(when) = when {
            parts.push(quote(when));
        }
        if let Some(who) = who {
            parts.push(format!("by {}", quote(who)));
        }
        if !parts.is_empty() {
            writeln!(out, "  {label}    {}", parts.join(" "))?;
        }
    }

    writeln!(out, "  canvases    {}", document.canvases.len())?;
    let mut all = Tally::default();
    let mut fonts: BTreeSet<String> = BTreeSet::new();
    for (index, canvas) in document.canvases.iter().enumerate() {
        let tally = Tally::of(canvas);
        writeln!(
            out,
            "    {} {}  {} · {} · {}",
            index + 1,
            quote(&canvas.name),
            canvas_size(canvas),
            count(canvas.layers.len(), "layer", "layers"),
            count(tally.total(), "object", "objects"),
        )?;
        all.add(&tally);

        canvas.walk(|graphic, _| {
            fonts.extend(graphic.font.font.clone());
            if let Some(source) = graphic
                .as_shape()
                .and_then(|shape| shape.text.rtf.as_deref())
            {
                fonts.extend(rtf::read(source).fonts);
            }
        });
    }
    writeln!(out, "  objects     {}", all.describe())?;

    let fonts: Vec<String> = fonts.iter().map(|font| quote(font)).collect();
    writeln!(
        out,
        "  fonts       {}",
        if fonts.is_empty() {
            "none".into()
        } else {
            fonts.join(", ")
        }
    )?;

    let images: Vec<String> = document.images.iter().map(|image| quote(image)).collect();
    writeln!(
        out,
        "  images      {}",
        if images.is_empty() {
            "none".into()
        } else {
            format!("{}: {}", images.len(), images.join(", "))
        }
    )
}

fn write_resources(out: &mut String, file: &GraffleFile) -> std::fmt::Result {
    if file.resources.is_empty() {
        return Ok(());
    }
    const SHOWN: usize = 8;
    let mut names: Vec<String> = file
        .resources
        .iter()
        .take(SHOWN)
        .map(|(name, contents)| format!("{} ({} bytes)", quote(name), contents.len()))
        .collect();
    if file.resources.len() > SHOWN {
        names.push(format!("and {} more", file.resources.len() - SHOWN));
    }
    writeln!(out, "  files       {}", names.join(", "))
}
