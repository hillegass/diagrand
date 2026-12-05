//! What the window's fields and wells set that is not a property of
//! graphics: the canvas's name, size, scale, note and background, the
//! layer's name, the grid, a layout's gaps, how far apart things are spaced,
//! a ruler guide, the points of a
//! line, what the sidebar is narrowed to, the export's resolution, the
//! color panel's hex, the equation being typed, the brand being edited and
//! a new brand's name, and what is said of the document.
//!
//! A field is known by a name, which its focus, its draft and the tests
//! all go by; a name that is a property's is set on what is selected. Every
//! other name is one of these, listed here once, so that what the window
//! does with each is an exhaustive `match` (`Win::set_as_typed`,
//! `Win::typed_number`) and a new one cannot be forgotten in one of the
//! places that must know it (4 December 2026: the canvas's background was
//! special-cased in four places by its name alone).

use crate::editing::GUIDE_FIELDS;

/// A thing the window sets that is not a property of graphics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowSetting {
    /// The name of the canvas showing.
    CanvasName,
    /// The name of the layer in hand.
    LayerName,
    /// The note kept with the canvas showing.
    CanvasNote,
    /// What the canvas showing is measured in, and to what scale.
    CanvasScale,
    CanvasWidth,
    CanvasHeight,
    /// The color of the canvas's background, from the color panel.
    CanvasBackground,
    GridSpacing,
    /// The gaps a layout leaves, which are the window's to remember.
    LayoutRank,
    LayoutGap,
    /// How far apart the Alignment part sets what is selected, across and
    /// down, which are the window's to remember.
    SpacingAcross,
    SpacingDown,
    /// A ruler guide, by which way it runs and its place among those.
    Guide {
        upright: bool,
        index: usize,
    },
    /// Where the points chosen of a line are, across and down.
    PointX,
    PointY,
    /// The hex of the color panel.
    ColorHex,
    /// How many pixels to the inch a bitmap is exported at.
    ExportPpi,
    /// What the sidebar's list is narrowed to.
    Search,
    /// What the stencil library's pieces are narrowed to.
    StencilSearch,
    /// What a new stencil is to be called, on the sheet that adds what is
    /// selected to one.
    StencilName,
    /// The LaTeX of the equation being edited, in its panel.
    Equation,
    /// The text of the brand being edited, on its sheet, and the name a
    /// new brand is to have.
    BrandText,
    BrandName,
    /// Something said of the document, by its key
    /// (`diagrand_model::DOCUMENT_DATA`).
    DocumentData(&'static str),
}

/// The names of all but the guides and what is said of the document, which
/// have tables of their own.
const NAMED: [(&str, WindowSetting); 22] = [
    ("canvas.name", WindowSetting::CanvasName),
    ("layer.name", WindowSetting::LayerName),
    ("canvas.note", WindowSetting::CanvasNote),
    ("canvas.scale", WindowSetting::CanvasScale),
    ("canvas.width", WindowSetting::CanvasWidth),
    ("canvas.height", WindowSetting::CanvasHeight),
    ("canvas.background", WindowSetting::CanvasBackground),
    ("grid.spacing", WindowSetting::GridSpacing),
    ("layout.rank", WindowSetting::LayoutRank),
    ("layout.gap", WindowSetting::LayoutGap),
    ("spacing.across", WindowSetting::SpacingAcross),
    ("spacing.down", WindowSetting::SpacingDown),
    ("point.x", WindowSetting::PointX),
    ("point.y", WindowSetting::PointY),
    ("color.hex", WindowSetting::ColorHex),
    ("export.ppi", WindowSetting::ExportPpi),
    ("sidebar.search", WindowSetting::Search),
    ("stencils.search", WindowSetting::StencilSearch),
    ("stencil.name", WindowSetting::StencilName),
    ("equation.latex", WindowSetting::Equation),
    ("brand.toml", WindowSetting::BrandText),
    ("brand.name", WindowSetting::BrandName),
];

impl WindowSetting {
    /// The setting a field's name is, or `None` for a property's.
    pub(crate) fn of(name: &str) -> Option<Self> {
        if let Some((_, setting)) = NAMED.iter().find(|(known, _)| *known == name) {
            return Some(*setting);
        }
        if let Some(setting) = GUIDE_FIELDS.iter().enumerate().find_map(|(way, names)| {
            names
                .iter()
                .position(|field| *field == name)
                .map(|index| Self::Guide {
                    upright: way == 0,
                    index,
                })
        }) {
            return Some(setting);
        }
        diagrand_model::DOCUMENT_DATA
            .iter()
            .find(|(_, key, _)| *key == name)
            .map(|(_, key, _)| Self::DocumentData(key))
    }

    /// The name its field goes by.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Guide { upright, index } => GUIDE_FIELDS[usize::from(!upright)][index],
            Self::DocumentData(key) => key,
            setting => {
                NAMED
                    .iter()
                    .find(|(_, known)| *known == setting)
                    .expect("every other setting is named")
                    .0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each name is one setting's, said once, and none is a property's,
    /// which would then never be set on what is selected.
    #[test]
    fn every_setting_has_a_name_of_its_own_that_is_no_property() {
        let mut all: Vec<WindowSetting> = NAMED.iter().map(|(_, setting)| *setting).collect();
        for upright in [true, false] {
            for index in 0..GUIDE_FIELDS[0].len() {
                all.push(WindowSetting::Guide { upright, index });
            }
        }
        all.extend(
            diagrand_model::DOCUMENT_DATA
                .iter()
                .map(|(_, key, _)| WindowSetting::DocumentData(key)),
        );
        let mut names = Vec::new();
        for setting in all {
            let name = setting.name();
            assert_eq!(WindowSetting::of(name), Some(setting), "{name}");
            assert!(
                diagrand_engine::properties::find(name).is_none(),
                "{name} is a property's name"
            );
            assert!(!names.contains(&name), "{name} twice");
            names.push(name);
        }
        assert_eq!(WindowSetting::of("fill.color"), None);
    }
}
