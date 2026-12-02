//! Commands that say what the tool knows: `properties`, `shapes`, `arrows`,
//! `palettes`.

use std::fmt::Write as _;

use diagrand_engine::palette::{LARGEST_FILE, Palette};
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

/// `palettes`: the palettes that come with the tool, or the colours of
/// one of them, or of one in a file.
pub(crate) fn run_palettes(which: Option<&str>, out: &mut String) -> Result<(), Failure> {
    use crate::text::{count, quote};

    let standard = Palette::standard();
    let Some(which) = which else {
        writeln!(
            out,
            "palettes that come with diagrand: colours chosen to go together"
        )?;
        for palette in &standard {
            let colours: Vec<String> = palette.colours.iter().map(|c| c.hex()).collect();
            writeln!(out, "  {:<6} {}", palette.name, colours.join(" "))?;
        }
        writeln!(
            out,
            "diagrand palettes NAME names each colour; diagrand palettes FILE.gpl reads a palette \
             from a file"
        )?;
        writeln!(
            out,
            "a colour is used as a value: diagrand set FILE OBJECTS fill.color=#F8CECC"
        )?;
        return Ok(());
    };
    let palette = match standard
        .into_iter()
        .find(|palette| palette.name.eq_ignore_ascii_case(which))
    {
        Some(palette) => palette,
        None => {
            // Not one of ours: a file, then.
            let path = std::path::Path::new(which);
            let hint = "the palettes that come with diagrand are Soft and Bold; any other is a \
                        GIMP palette file, such as brand.gpl";
            let size = std::fs::metadata(path)
                .map_err(|_| {
                    Failure::new(format!(
                        "{} is not a palette that comes with diagrand, nor a file",
                        quote(which)
                    ))
                    .hint(hint)
                })?
                .len();
            if size > LARGEST_FILE {
                return Err(
                    Failure::new(format!("{} is too large to be a palette", quote(which)))
                        .hint(hint),
                );
            }
            let text = std::fs::read_to_string(path).map_err(|error| {
                Failure::new(format!("{} could not be read: {error}", quote(which))).hint(hint)
            })?;
            let called = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            Palette::parse(&text, &called).map_err(|why| {
                Failure::new(format!("{} is not a palette: {why}", quote(which))).hint(hint)
            })?
        }
    };
    writeln!(
        out,
        "palette {} — {}",
        quote(&palette.name),
        count(palette.colours.len(), "colour", "colours")
    )?;
    for swatch in &palette.colours {
        if swatch.name.is_empty() {
            writeln!(out, "  {}", swatch.hex())?;
        } else {
            writeln!(out, "  {}  {}", swatch.hex(), quote(&swatch.name))?;
        }
    }
    Ok(())
}
