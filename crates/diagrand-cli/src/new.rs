//! `new`: a document made from nothing.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use diagrand_format::graffle::{Form, GraffleFile, write_graffle_file};
use diagrand_model::{CanvasSizing, Document, Size};

use crate::text::{number, quote};
use crate::{Failure, display_name};

/// The name new documents give as their creator.
const CREATOR: &str = "Diagrand";

/// The largest side a canvas may be given, in points.
const LARGEST: f64 = 1_000_000.0;

/// A size as `WIDTHxHEIGHT`.
fn size_of(text: &str) -> Result<Size, Failure> {
    let wrong = || {
        Failure::new(format!("{} is not a size", quote(text)))
            .hint("write a width and a height in points with an x between, such as 800x600")
    };
    let (width, height) = text.split_once(['x', 'X', '×']).ok_or_else(wrong)?;
    let width: f64 = width.trim().parse().map_err(|_| wrong())?;
    let height: f64 = height.trim().parse().map_err(|_| wrong())?;
    let fine = |side: f64| side.is_finite() && side > 0.0 && side <= LARGEST;
    if fine(width) && fine(height) {
        Ok(Size::new(width, height))
    } else {
        Err(wrong())
    }
}

/// `new`: an empty document with one canvas and one layer.
///
/// No dates are written, so the same command always writes the same bytes;
/// OmniGraffle supplies them when it first saves the document.
pub(crate) fn run(
    file: &Path,
    title: &str,
    size: Option<&str>,
    zipped: bool,
    force: bool,
    out: &mut String,
) -> Result<(), Failure> {
    if title.trim().is_empty() {
        return Err(Failure::new("a canvas needs a title"));
    }
    let size = size.map(size_of).transpose()?;
    if file.exists() && !force {
        return Err(Failure::new(format!("{} is already there", file.display()))
            .hint("choose another name, or give --force to write over it"));
    }

    let mut document = Document::new();
    document.creator = Some(CREATOR.to_owned());
    document.modifier = Some(CREATOR.to_owned());
    let canvas = Arc::make_mut(&mut document.canvases[0]);
    canvas.name = title.to_owned();
    match size {
        Some(size) => {
            canvas.size = Some(size);
            canvas.set_sizing(CanvasSizing::Fixed);
        }
        None => canvas.set_sizing(CanvasSizing::Flexible),
    }

    // The document says which form it is in. OmniGraffle saved a flat
    // document that said so as a flat one, and one that said nothing as a
    // zip archive (`corpus/probes/scratch2.graffle`): so a document made to
    // be read as text says that it is flat, to stay so.
    let mut data = document.to_plist();
    if let Some(root) = data.as_dictionary_mut() {
        root.insert(
            "FileType".into(),
            if zipped { "zipped" } else { "flat" }.into(),
        );
    }
    let written = GraffleFile {
        data,
        resources: Default::default(),
        form: if zipped { Form::ZIPPED } else { Form::FLAT_XML },
    };
    write_graffle_file(&written, file)
        .map_err(|error| Failure::new(format!("cannot write {}: {error}", file.display())))?;

    let canvas = &document.canvases[0];
    let room = match canvas.size {
        Some(size) => format!("{}×{}", number(size.width), number(size.height)),
        None => "which grows to hold what is put on it".to_owned(),
    };
    writeln!(
        out,
        "wrote {} — a new document, {}: one canvas, {}, {room}",
        display_name(file),
        written.form,
        quote(&canvas.name)
    )?;
    writeln!(
        out,
        "next: diagrand add {} shape --text \"…\" --at 100,100 --name first",
        display_name(file)
    )?;
    Ok(())
}
