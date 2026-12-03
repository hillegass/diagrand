//! Commands that say what the tool knows: `properties`, `shapes`, `arrows`,
//! `brands`.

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
