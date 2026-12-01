//! Commands that say what the tool knows: `properties`, `shapes`, `arrows`.

use std::fmt::Write as _;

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
