//! Commands that say what the tool knows: `properties`, `shapes`, `arrows`,
//! `brands`, `stencils`.

use std::fmt::Write as _;

use diagrand_engine::brand::Brand;
use diagrand_engine::properties::{self, PROPERTIES};
use diagrand_geom::{arrowhead_names, builtin_names};

use crate::Failure;

/// `properties`: every property `set` takes, or one of them at length.
pub(crate) fn run_properties(name: Option<&str>, out: &mut String) -> Result<(), Failure> {
    if let Some(name) = name {
        let Some(property) = properties::find(name) else {
            let near = properties::suggestions(name);
            let shown: Vec<&str> = near.iter().take(12).copied().collect();
            return Err(Failure::new(format!(
                "there is no property called {}",
                crate::text::quote(name)
            ))
            .hint(format!(
                "did you mean one of: {}; diagrand properties lists them all",
                shown.join(", ")
            )));
        };
        writeln!(out, "{}", property.name)?;
        writeln!(out, "  takes       {}", property.kind.describe())?;
        writeln!(out, "  applies to  {}", property.applies)?;
        writeln!(out, "  {}", property.help)?;
        writeln!(
            out,
            "  example     diagrand set FILE '#3' {}=VALUE",
            property.name
        )?;
        return Ok(());
    }
    writeln!(
        out,
        "properties that diagrand set takes, as name=value ({} in all)",
        PROPERTIES.len()
    )?;
    let widest = PROPERTIES
        .iter()
        .map(|property| property.name.len())
        .max()
        .unwrap_or(0);
    for property in PROPERTIES {
        writeln!(
            out,
            "  {:widest$}  {} · {}",
            property.name,
            property.kind.describe(),
            property.applies
        )?;
    }
    writeln!(out, "diagrand properties NAME says more about one")?;
    Ok(())
}

/// `shapes`: the names of the built-in outlines.
pub(crate) fn run_shapes(out: &mut String) -> Result<(), Failure> {
    let names = builtin_names();
    writeln!(
        out,
        "shapes ({} in all), for diagrand set FILE OBJECT shape=NAME",
        names.len()
    )?;
    writeln!(out, "  {}", names.join(" "))?;
    Ok(())
}

/// `arrows`: the names of the arrowheads.
pub(crate) fn run_arrows(out: &mut String) -> Result<(), Failure> {
    let names = arrowhead_names();
    writeln!(
        out,
        "arrowheads ({} in all), for diagrand set FILE LINE head=NAME tail=NAME",
        names.len()
    )?;
    writeln!(out, "  none {}", names.join(" "))?;
    Ok(())
}

/// A brand named, as the tool finds it: one that comes with it, by name in
/// any capitals; one of the user's, by the name of its file in the folder
/// the window keeps them in; or a file anywhere.
pub(crate) fn load_brand(which: &str) -> Result<Brand, Failure> {
    use crate::text::quote;
    use diagrand_engine::brand::ReadError;
    let hint = "the brands that come with diagrand are Light and Dark; any other is one of \
                yours, by its name, or a file, such as acme.toml (or a GIMP palette, acme.gpl, \
                read as colors alone)";
    Brand::find(which).map_err(|error| {
        let which = quote(which);
        Failure::new(match error {
            ReadError::Missing => {
                format!("{which} is not a brand that comes with diagrand, nor a file")
            }
            ReadError::TooLarge => format!("{which} is too large to be a brand"),
            ReadError::Unreadable(error) => format!("{which} could not be read: {error}"),
            ReadError::NotABrand(why) => format!("{which} is not a brand: {why}"),
        })
        .hint(hint)
    })
}

/// `brands --from`: a brand made from a document, everything in it taken
/// to be on the brand, as TOML for a person to prune and name.
pub(crate) fn run_brand_from(
    file: &std::path::Path,
    canvas: Option<&str>,
    out: &mut String,
) -> Result<(), Failure> {
    let (_, loaded) = crate::open_document(file)?;
    let index = crate::choose_canvas(&loaded.document, canvas)?;
    let name = file
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Brand".to_owned());
    let brand = Brand::from_document(&loaded.document, index, &name);
    out.push_str(&brand.write());
    Ok(())
}

/// `brands`: the brands that come with the tool, or what is in one of
/// them, or in one in a file: its colors, its fonts and its named styles.
pub(crate) fn run_brands(which: Option<&str>, out: &mut String) -> Result<(), Failure> {
    use crate::text::{count, quote};

    let standard = Brand::standard();
    let Some(which) = which else {
        writeln!(
            out,
            "brands that come with diagrand: colors chosen to go together"
        )?;
        for brand in &standard {
            let colors: Vec<String> = brand.colors.iter().map(|c| c.hex()).collect();
            writeln!(out, "  {:<7} {}", brand.name, colors.join(" "))?;
        }
        writeln!(
            out,
            "diagrand brands NAME names each color; diagrand brands FILE.toml reads a brand \
             from a file, with its fonts and styles"
        )?;
        writeln!(
            out,
            "a color is used as a value: diagrand set FILE OBJECTS fill.color=#F8CECC"
        )?;
        return Ok(());
    };
    let brand = load_brand(which)?;
    let mut parts = vec![count(brand.colors.len(), "color", "colors")];
    if !brand.fonts.is_empty() {
        parts.push(count(brand.fonts.len(), "font", "fonts"));
    }
    if !brand.styles.is_empty() {
        parts.push(count(brand.styles.len(), "style", "styles"));
    }
    writeln!(out, "brand {} — {}", quote(&brand.name), parts.join(", "))?;
    if let Some([red, green, blue]) = brand.background {
        writeln!(out, "  background #{red:02X}{green:02X}{blue:02X}")?;
    }
    for swatch in &brand.colors {
        if swatch.name.is_empty() {
            writeln!(out, "  {}", swatch.hex())?;
        } else {
            writeln!(out, "  {}  {}", swatch.hex(), quote(&swatch.name))?;
        }
    }
    // A word from the file is printed bare only if it could not mislead.
    let word = |text: &str| {
        if !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "#._-".contains(c))
        {
            text.to_owned()
        } else {
            quote(text)
        }
    };
    // Each family a font may be set in, in turn, and which this machine
    // lacks, whose words it would draw in another (3 December 2026).
    let mut fonts = (!brand.fonts.is_empty()).then(diagrand_text::layout::Fonts::system);
    for font in &brand.fonts {
        let size = font.size.map(|size| format!(" {size}")).unwrap_or_default();
        let families: Vec<String> = font
            .families()
            .map(|family| {
                let lacks = fonts
                    .as_mut()
                    .is_some_and(|fonts| !fonts.has_family(family));
                let mark = if lacks { " (not installed)" } else { "" };
                format!("{}{mark}", quote(family))
            })
            .collect();
        writeln!(
            out,
            "  font {}: {}{size}",
            quote(&font.name),
            families.join(", ")
        )?;
    }
    for style in &brand.styles {
        let settings: Vec<String> = style
            .settings
            .iter()
            .map(|(name, value)| format!("{}={}", word(name), word(value)))
            .collect();
        let kinds: Vec<&str> = style.for_.iter().map(|kind| kind.word()).collect();
        let for_ = if kinds.is_empty() {
            String::new()
        } else {
            format!(" for {}", kinds.join(" and "))
        };
        writeln!(
            out,
            "  style {}{for_}: {}",
            quote(&style.name),
            settings.join(" ")
        )?;
    }
    Ok(())
}

/// Where a person's stencils are looked for: the folder named, or the
/// usual one.
fn stencils_folder(folder: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    folder
        .map(std::path::Path::to_owned)
        .or_else(diagrand_engine::stencil::user_folder)
}

/// A stencil named, as the tool finds it: one that comes with it or one
/// of a person's own by name, or a file.
pub(crate) fn load_stencil(
    which: &str,
    folder: Option<&std::path::Path>,
) -> Result<diagrand_engine::stencil::Stencil, Failure> {
    diagrand_engine::stencil::find(which, stencils_folder(folder).as_deref()).map_err(|why| {
        // Why is our own words, unless the file's reader quotes the file.
        let why = if crate::text::is_plain(&why) {
            why
        } else {
            crate::text::quote_limited(&why, 200).0
        };
        Failure::new(format!(
            "cannot use {} as a stencil: {why}",
            crate::text::quote(which)
        ))
        .hint("diagrand stencils lists the stencils there are; any other is a .gstencil file")
    })
}

/// A piece's line in a listing: its name, its size, and its note if it
/// has one.
fn piece_line(piece: &diagrand_engine::stencil::Piece) -> String {
    use crate::text::{number, quote, quote_limited};
    let mut line = format!(
        "{}  {}×{}",
        quote(&piece.name),
        number(piece.size.width),
        number(piece.size.height)
    );
    if !piece.note.is_empty() {
        let (note, _) = quote_limited(&piece.note, 60);
        let _ = write!(line, "  note {note}");
    }
    line
}

/// `stencils`: the stencils there are, the pieces of one, the pieces a
/// search finds, or a copy of one written to a file.
pub(crate) fn run_stencils(
    which: Option<&str>,
    search: Option<&str>,
    copy_to: Option<&std::path::Path>,
    folder: Option<&std::path::Path>,
    out: &mut String,
) -> Result<(), Failure> {
    use crate::text::{count, quote};
    use diagrand_engine::stencil;

    let folder = stencils_folder(folder);
    if let Some(which) = which {
        let found = load_stencil(which, folder.as_deref())?;
        if let Some(to) = copy_to {
            if to.exists() {
                return Err(
                    Failure::new(format!("{} is there already", crate::display_name(to)))
                        .hint("name a file that is not there; nothing was written"),
                );
            }
            diagrand_format::graffle::write_graffle_file(&found.file, to).map_err(|error| {
                Failure::new(format!("cannot write {}: {error}", crate::display_name(to)))
            })?;
            writeln!(
                out,
                "wrote {} — a copy of the stencil {}, to edit as any document",
                crate::display_name(to),
                quote(&found.name)
            )?;
            return Ok(());
        }
        let sections = found.sections();
        let pieces: usize = sections.iter().map(|section| section.pieces.len()).sum();
        writeln!(
            out,
            "stencil {} in {} — {} on {}",
            quote(&found.name),
            quote(&found.category),
            count(pieces, "piece", "pieces"),
            count(sections.len(), "canvas", "canvases")
        )?;
        for (index, section) in sections.iter().enumerate() {
            writeln!(out, "canvas {} {}", index + 1, quote(&section.title))?;
            for piece in &section.pieces {
                writeln!(out, "  {}", piece_line(piece))?;
            }
        }
        writeln!(
            out,
            "diagrand place FILE {} PIECE --at X,Y puts a copy of a piece on a canvas",
            quote(&found.name)
        )?;
        return Ok(());
    }

    let (stencils, unread) = stencil::library(folder.as_deref());
    if let Some(words) = search {
        let found = stencil::search(&stencils, words);
        writeln!(
            out,
            "{} found for {} in {}",
            count(found.len(), "piece", "pieces"),
            quote(words),
            count(stencils.len(), "stencil", "stencils")
        )?;
        for one in &found {
            writeln!(
                out,
                "  {}  {}",
                quote(&stencils[one.stencil].name),
                piece_line(&one.piece)
            )?;
        }
        if !found.is_empty() {
            writeln!(
                out,
                "each line is a stencil and a piece of it: diagrand place FILE STENCIL PIECE --at X,Y"
            )?;
        }
        return Ok(());
    }

    let theirs = stencils
        .iter()
        .filter(|stencil| stencil.path.is_some())
        .count();
    writeln!(
        out,
        "stencils: {} that come with diagrand, {} of your own",
        stencils.len() - theirs,
        theirs
    )?;
    for one in &stencils {
        let sections = one.sections();
        let pieces: usize = sections.iter().map(|section| section.pieces.len()).sum();
        writeln!(
            out,
            "  {}/{}  {}",
            quote(&one.category),
            quote(&one.name),
            count(pieces, "piece", "pieces")
        )?;
    }
    for failed in &unread {
        let why = if crate::text::is_plain(&failed.why) {
            failed.why.clone()
        } else {
            crate::text::quote_limited(&failed.why, 200).0
        };
        writeln!(
            out,
            "  not read: {}: {why}",
            quote(&failed.path.display().to_string())
        )?;
    }
    match &folder {
        Some(folder) => writeln!(
            out,
            "your own stencils are .gstencil files in {}, a folder there being a category",
            quote(&folder.display().to_string())
        )?,
        None => writeln!(out, "there is no folder for stencils of your own here")?,
    }
    writeln!(
        out,
        "diagrand stencils NAME lists a stencil's pieces; diagrand stencils --search WORDS \
         finds pieces in them all"
    )?;
    Ok(())
}
