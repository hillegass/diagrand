//! The graphics of a canvas sorted by how they are drawn, so that the one
//! box that is not quite like the others can be seen.
//!
//! A style is what a person would see of it: a fill's colour counts only
//! where there is a fill, a stroke's only where there is a stroke, and the
//! font only where there are words. So two shapes with no fill are drawn
//! alike whatever colour each would have been filled with.

use diagrand_model::{Canvas, Graphic, GraphicKind};

use crate::properties;
use crate::session::CommandError;

/// The properties that are how a graphic is drawn, as distinct from where
/// it is, how big, what it says and what it is called: what a graphic made
/// in the style of another takes from it. In the order they are set, a
/// switch before what it switches on.
pub const DRAWN: &[&str] = &[
    "fill",
    "fill.color",
    "fill.color2",
    "fill.angle",
    "stroke",
    "stroke.color",
    "stroke.width",
    "stroke.dash",
    "stroke.corner",
    "stroke.cap",
    "stroke.join",
    "line.type",
    "head",
    "tail",
    "shadow",
    "shadow.color",
    "shadow.blur",
    "shadow.x",
    "shadow.y",
    "font",
    "font.size",
    "text.color",
    "text.align",
    "text.placement",
    "text.padding.x",
    "text.padding.y",
];

/// Gives a graphic on a canvas the style of another, which need be on no
/// canvas: each property of [`DRAWN`] that both have and that differs is
/// set as `set` would set it, and what follows is settled (a line aimed
/// again for a wider stroke, a box of words fitted to a larger font). What
/// one has and the other has not is left alone; so are the font, the size
/// and the colour of words where there are no words to carry them. A graphic
/// of another kind (a label, where the style is a line's) is left as it is.
pub(crate) fn copy(
    from: &Graphic,
    canvas: &mut Canvas,
    index: usize,
    id: i64,
) -> Result<(), CommandError> {
    // Only like is made like like: a line's stroke is no style for the
    // label it carries, nor a shape's for a line.
    let kind = |graphic: &Graphic| match &graphic.kind {
        GraphicKind::Shape(shape) => Some(if shape.label_of.is_some() { 1 } else { 0 }),
        GraphicKind::Line(_) => Some(2),
        _ => None,
    };
    if canvas
        .find(id)
        .and_then(kind)
        .is_none_or(|to| Some(to) != kind(from))
    {
        return Ok(());
    }
    for &name in DRAWN {
        let Some(property) = properties::find(name) else {
            continue;
        };
        let Some(wanted) = property.read(from) else {
            continue;
        };
        let Some(to) = canvas.find(id) else {
            return Ok(());
        };
        let carried = !matches!(name, "font" | "font.size" | "text.color")
            || properties::find("text")
                .and_then(|text| text.read(to))
                .is_some_and(|text| !text.is_empty());
        if !carried || property.read(to).is_none_or(|now| now == wanted) {
            continue;
        }
        let Ok(value) = property.parse(&wanted) else {
            continue;
        };
        properties::apply(canvas, index, &[id], property, &value)?;
    }
    Ok(())
}

/// One way of being drawn, and what is drawn that way.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// Properties by name, with their values as `set` would take them, in
    /// the order of the property table.
    pub values: Vec<(&'static str, String)>,
    /// The graphics drawn this way, back to front.
    pub graphics: Vec<i64>,
}

/// The styles of one sort of graphic.
#[derive(Debug, Clone, PartialEq)]
pub struct Sort {
    /// `shapes`, `lines` or `labels`.
    pub what: &'static str,
    /// The styles, the most used first.
    pub styles: Vec<Style>,
}

impl Sort {
    /// How many graphics there are of this sort.
    pub fn count(&self) -> usize {
        self.styles.iter().map(|style| style.graphics.len()).sum()
    }

    /// The values every style of this sort has.
    pub fn shared(&self) -> Vec<(&'static str, String)> {
        let Some((first, rest)) = self.styles.split_first() else {
            return Vec::new();
        };
        first
            .values
            .iter()
            .filter(|value| rest.iter().all(|style| style.values.contains(value)))
            .cloned()
            .collect()
    }
}

/// Whether a property of a graphic shows in how it is drawn: not the
/// colour of a fill there is none of, nor the width of a stroke there is
/// none of, nor the blur of a shadow that is not cast, nor the font of no
/// words. A property the graphic does not have at all shows nothing.
pub fn shows(graphic: &Graphic, name: &str) -> bool {
    let read = |name: &str| properties::find(name).and_then(|property| property.read(graphic));
    if read(name).is_none() {
        return false;
    }
    let off = |switch: &str, off: &str| read(switch).as_deref() == Some(off);
    match name.split_once('.') {
        Some(("fill", _)) => !off("fill", "none"),
        Some(("stroke", _)) => !off("stroke", "none"),
        Some(("shadow", _)) => !off("shadow", "no"),
        _ if matches!(name, "font" | "font.size" | "text.color") => !off("text", ""),
        _ => true,
    }
}

/// How one graphic is drawn, and which sort it is. `None` for what has no
/// style of its own: a group, a table, something unknown.
fn style_of(graphic: &Graphic) -> Option<(usize, Vec<(&'static str, String)>)> {
    let read = |name: &str| properties::find(name).and_then(|property| property.read(graphic));
    let is = |name: &str, value: &str| read(name).as_deref() == Some(value);
    let fill: &[&str] = match read("fill").as_deref() {
        None | Some("none") => &["fill"],
        Some("solid") => &["fill", "fill.color"],
        Some(_) => &["fill", "fill.color", "fill.color2"],
    };
    let stroke: &[&str] = if is("stroke", "none") {
        &["stroke"]
    } else {
        &[
            "stroke",
            "stroke.color",
            "stroke.width",
            "stroke.dash",
            "stroke.corner",
        ]
    };
    let shadow: &[&str] = &["shadow"];
    let words: &[&str] = match read("text").as_deref() {
        None | Some("") => &[],
        Some(_) => &["font", "font.size", "text.color"],
    };
    let (sort, names): (usize, Vec<&[&str]>) = match &graphic.kind {
        GraphicKind::Shape(shape) if shape.label_of.is_some() => (2, vec![fill, stroke, words]),
        GraphicKind::Shape(_) => (0, vec![fill, stroke, shadow, words]),
        GraphicKind::Line(_) => (1, vec![stroke, &["line.type", "head", "tail"], shadow]),
        _ => return None,
    };
    let values = names
        .concat()
        .into_iter()
        .filter_map(|name| {
            let property = properties::find(name)?;
            Some((property.name, property.read(graphic)?))
        })
        .collect();
    Some((sort, values))
}

/// The styles of everything on a canvas, hidden layers and the insides of
/// groups and tables included: shapes, then lines, then the labels of
/// lines, leaving out any sort there is none of.
pub fn styles(canvas: &Canvas) -> Vec<Sort> {
    let mut sorts: Vec<Sort> = ["shapes", "lines", "labels"]
        .into_iter()
        .map(|what| Sort {
            what,
            styles: Vec::new(),
        })
        .collect();
    canvas.walk(|graphic, _| {
        let Some((sort, values)) = style_of(graphic) else {
            return;
        };
        let styles = &mut sorts[sort].styles;
        match styles.iter_mut().find(|style| style.values == values) {
            Some(style) => style.graphics.push(graphic.id),
            None => styles.push(Style {
                values,
                graphics: vec![graphic.id],
            }),
        }
    });
    for sort in &mut sorts {
        // A stable sort: styles used as often stay in the order met.
        sort.styles
            .sort_by_key(|style| std::cmp::Reverse(style.graphics.len()));
    }
    sorts.retain(|sort| !sort.styles.is_empty());
    sorts
}
