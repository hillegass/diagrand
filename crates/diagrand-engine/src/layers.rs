//! The layers of a canvas, and the canvases of a document: adding them,
//! taking them away, naming them, and saying how a layer is treated.
//!
//! A layer is known by where it is among the layers of its canvas, counted
//! from 0 at the front, and a canvas by where it is in the document. Each
//! function returns what it changed, as the name of what changed with what
//! it was before and what it is now; where one of the two is missing the
//! thing was made or taken away.

use std::collections::BTreeSet;
use std::sync::Arc;

use diagrand_model::{Canvas, CanvasSizing, Document, Graphic, Layer, Size};

use crate::arrange;
use crate::session::CommandError;

/// One thing a command did to a layer or a canvas.
pub(crate) type Did = (&'static str, Option<String>, Option<String>);

/// Something to change about a layer.
#[derive(Debug, Clone, PartialEq)]
pub enum LayerSetting {
    Name(String),
    /// Whether what is on it shows.
    Visible(bool),
    /// Whether what is on it is kept from being changed.
    Locked(bool),
    /// Whether what is on it is printed and exported.
    Prints(bool),
    /// Make it the layer new graphics are put on.
    Active,
}

/// Something to change about a canvas itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CanvasSetting {
    /// Whether it has a set size, grows to hold what is on it, or has no
    /// edges. One that is to have a set size and has none is given the
    /// size of what is on it, or 800 by 600 if that is nothing.
    Sizing(CanvasSizing),
    /// How wide it is, in points. It has a set size from then on.
    Width(f64),
    /// How tall it is.
    Height(f64),
    /// How far apart the lines of its grid are, in points.
    GridSpacing(f64),
    /// Whether things snap to its grid as they are drawn and moved.
    GridSnaps(bool),
    /// Whether its grid is drawn.
    GridShows(bool),
    /// The color of its background, as red, green and blue: a brand's
    /// (3 December 2026). A canvas with no background of its own is given
    /// one, the graphic OmniGraffle keeps a canvas's background in.
    Background([u8; 3]),
    /// How its background's picture is fitted to it: stretched over it,
    /// tiled, or at its own size in the middle. It has no picture to fit
    /// unless `SetCanvasImage` gave it one.
    BackgroundSizing(diagrand_model::ImageSizing),
    /// What it is measured in, and to what scale: what its rulers say
    /// (OmniGraffle's Units inspector). It changes no geometry.
    Scale(diagrand_model::Scale),
}

/// The graphic a canvas keeps its background in, made if it has none:
/// filled white, as a canvas without one is drawn, and as large as the
/// canvas.
pub(crate) fn background_mut(canvas: &mut Canvas) -> &mut Graphic {
    let id = crate::create::next_id(canvas);
    let size = canvas.size.unwrap_or(Size::new(800.0, 600.0));
    let made = canvas.background.is_none();
    let background = canvas.background.get_or_insert_with(|| {
        Arc::new(Graphic::new(
            id,
            diagrand_model::GraphicKind::Shape(diagrand_model::Shape {
                class: diagrand_model::ShapeClass::CanvasBackground,
                bounds: diagrand_model::Rect::new(0.0, 0.0, size.width, size.height),
                ..Default::default()
            }),
        ))
    });
    let graphic = Arc::make_mut(background);
    if made {
        let fill = crate::properties::find("fill.color").expect("a property");
        graphic.style.fill.draws = true;
        let white = fill.parse("#FFFFFF").expect("a color");
        crate::properties::set_on(graphic, fill, &white);
    }
    graphic
}

/// A number as a report gives it: at most two decimals.
fn number(value: f64) -> String {
    let text = format!("{:.2}", (value * 100.0).round() / 100.0);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Changes one thing about a canvas.
pub(crate) fn set_canvas(
    canvas: &mut Canvas,
    to: &CanvasSetting,
) -> Result<Vec<Did>, CommandError> {
    let sizing_name = |sizing: CanvasSizing| match sizing {
        CanvasSizing::Fixed => "fixed".to_owned(),
        CanvasSizing::Flexible => "flexible".to_owned(),
        CanvasSizing::Infinite => "infinite".to_owned(),
        CanvasSizing::Other(code) => format!("sizing {code}"),
    };
    // The size a canvas has when it is first given one: what holds
    // everything on it, with a margin, in whole tens.
    let size_now = |canvas: &Canvas| {
        canvas.size.unwrap_or_else(|| {
            let (mut right, mut bottom) = (0.0_f64, 0.0_f64);
            canvas.walk(|graphic, depth| {
                if let (0, Some(bounds)) = (depth, graphic.bounds()) {
                    right = right.max(bounds.x + bounds.width);
                    bottom = bottom.max(bounds.y + bounds.height);
                }
            });
            if right <= 0.0 || bottom <= 0.0 {
                Size::new(800.0, 600.0)
            } else {
                let round = |edge: f64| ((edge + 40.0) / 10.0).ceil() * 10.0;
                Size::new(round(right), round(bottom))
            }
        })
    };
    let side = |length: f64| {
        if length.is_finite() && (1.0..=1_000_000.0).contains(&length) {
            Ok(length)
        } else {
            Err(CommandError::BadValue(
                "a canvas is at least a point each way, and no more than a million".into(),
            ))
        }
    };
    let did = match *to {
        CanvasSetting::Sizing(sizing) => {
            let before = sizing_name(canvas.sizing());
            if sizing == CanvasSizing::Fixed && canvas.size.is_none() {
                canvas.size = Some(size_now(canvas));
            }
            canvas.set_sizing(sizing);
            ("canvas.sizing", before, sizing_name(sizing))
        }
        CanvasSetting::Width(width) => {
            let width = side(width)?;
            let size = size_now(canvas);
            canvas.size = Some(Size::new(width, size.height));
            canvas.set_sizing(CanvasSizing::Fixed);
            ("canvas.width", number(size.width), number(width))
        }
        CanvasSetting::Height(height) => {
            let height = side(height)?;
            let size = size_now(canvas);
            canvas.size = Some(Size::new(size.width, height));
            canvas.set_sizing(CanvasSizing::Fixed);
            ("canvas.height", number(size.height), number(height))
        }
        CanvasSetting::GridSpacing(spacing) => {
            if !(spacing.is_finite() && (1.0..=10_000.0).contains(&spacing)) {
                return Err(CommandError::BadValue(
                    "the lines of a grid are from 1 to 10000 points apart".into(),
                ));
            }
            let before = canvas
                .grid
                .spacing
                .map_or_else(|| "unset".to_owned(), number);
            canvas.grid.spacing = Some(spacing);
            ("grid.spacing", before, number(spacing))
        }
        CanvasSetting::GridSnaps(snaps) => {
            let before = yes_no(canvas.grid.snaps);
            canvas.grid.snaps = snaps;
            ("grid.snaps", before, yes_no(snaps))
        }
        CanvasSetting::GridShows(shows) => {
            let before = yes_no(canvas.grid.visible);
            canvas.grid.visible = shows;
            ("grid.shows", before, yes_no(shows))
        }
        CanvasSetting::Scale(scale) => {
            let words = scale.words();
            let before = canvas
                .display_scale
                .clone()
                .unwrap_or_else(|| "1 pt = 1 pt".to_owned());
            // The same scale in other words is no change.
            if diagrand_model::Scale::parse(&before) == Some(scale) {
                ("canvas.scale", before.clone(), before)
            } else {
                canvas.display_scale = Some(words.clone());
                ("canvas.scale", before, words)
            }
        }
        CanvasSetting::Background([red, green, blue]) => {
            let fill = crate::properties::find("fill.color").expect("a property");
            let hex = format!("#{red:02X}{green:02X}{blue:02X}");
            // What it shows now: its background's fill, white where it has
            // none, and nothing where its fill is not drawn.
            let before = match &canvas.background {
                Some(graphic) if !graphic.style.fill.draws => "none".to_owned(),
                Some(graphic) => fill.read(graphic).unwrap_or_else(|| "#FFFFFF".to_owned()),
                None => "#FFFFFF".to_owned(),
            };
            if before != hex {
                let graphic = background_mut(canvas);
                graphic.style.fill.draws = true;
                let value = fill.parse(&hex).expect("a color");
                crate::properties::set_on(graphic, fill, &value);
            }
            ("background", before, hex)
        }
        CanvasSetting::BackgroundSizing(sizing) => {
            let property = crate::properties::find("image.sizing").expect("a property");
            let read = |canvas: &Canvas| {
                canvas
                    .background
                    .as_ref()
                    .and_then(|graphic| property.read(graphic))
                    .unwrap_or_else(|| "stretched".to_owned())
            };
            let before = read(canvas);
            let word = match sizing {
                diagrand_model::ImageSizing::Stretched => "stretched",
                diagrand_model::ImageSizing::Tiled => "tiled",
                diagrand_model::ImageSizing::Manual => "natural",
            };
            if before != word {
                let value = property.parse(word).expect("a sizing");
                crate::properties::set_on(background_mut(canvas), property, &value);
            }
            ("background.sizing", before, read(canvas))
        }
    };
    Ok(if did.1 == did.2 {
        Vec::new()
    } else {
        vec![(did.0, Some(did.1), Some(did.2))]
    })
}

fn layer_at(canvas: &Canvas, index: usize, layer: usize) -> Result<&Layer, CommandError> {
    canvas
        .layers
        .get(layer)
        .map(|layer| &**layer)
        .ok_or_else(|| {
            CommandError::BadValue(format!(
                "canvas {} has {} layers, and no layer {}",
                index + 1,
                canvas.layers.len(),
                layer + 1
            ))
        })
}

fn yes_no(value: bool) -> String {
    if value { "yes" } else { "no" }.to_owned()
}

/// A name that no layer of a canvas has yet: `Layer 2`, `Layer 3`, …
fn layer_name(canvas: &Canvas) -> String {
    (canvas.layers.len() + 1..)
        .map(|number| format!("Layer {number}"))
        .find(|name| canvas.layers.iter().all(|layer| layer.name != *name))
        .unwrap_or_default()
}

/// Adds a layer in front of the others and makes it the active one.
pub(crate) fn add_layer(canvas: &mut Canvas, name: Option<&str>) -> Vec<Did> {
    let name = match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned(),
        None => layer_name(canvas),
    };
    canvas.layers.insert(0, Arc::new(Layer::new(name.clone())));
    canvas.active_layer = 0;
    vec![("layer", None, Some(name))]
}

/// Takes a layer away, with everything on it, and the lines elsewhere that
/// were attached to what was on it. A canvas keeps at least one layer.
pub(crate) fn delete_layer(
    canvas: &mut Canvas,
    index: usize,
    layer: usize,
) -> Result<(Vec<Did>, Vec<i64>), CommandError> {
    let found = layer_at(canvas, index, layer)?;
    if canvas.layers.len() == 1 {
        return Err(CommandError::BadValue(
            "a canvas must have a layer: this is its last".into(),
        ));
    }
    if found.locked {
        return Err(CommandError::LayerLocked {
            canvas: index,
            layer: found.name.clone(),
        });
    }
    let name = found.name.clone();
    let on_it: Vec<i64> = found.graphics.iter().map(|graphic| graphic.id).collect();
    // As when they are deleted one by one: what was attached goes too.
    let removed = if on_it.is_empty() {
        Vec::new()
    } else {
        crate::create::delete(canvas, index, &on_it, false)?.0
    };
    canvas.layers.remove(layer);
    // The active layer is the same layer as before, if it is still there.
    if canvas.active_layer > layer {
        canvas.active_layer -= 1;
    }
    canvas.active_layer = canvas.active_layer.min(canvas.layers.len() - 1);
    Ok((vec![("layer", Some(name), None)], removed))
}

/// Changes one thing about a layer.
pub(crate) fn set_layer(
    canvas: &mut Canvas,
    index: usize,
    layer: usize,
    to: &LayerSetting,
) -> Result<Vec<Did>, CommandError> {
    let found = layer_at(canvas, index, layer)?;
    let did = match to {
        LayerSetting::Name(name) => {
            let name = name.trim();
            if name.is_empty() {
                return Err(CommandError::BadValue("a layer needs a name".into()));
            }
            ("layer.name", found.name.clone(), name.to_owned())
        }
        LayerSetting::Visible(visible) => {
            ("layer.visible", yes_no(found.visible), yes_no(*visible))
        }
        LayerSetting::Locked(locked) => ("layer.locked", yes_no(found.locked), yes_no(*locked)),
        LayerSetting::Prints(prints) => ("layer.prints", yes_no(found.prints), yes_no(*prints)),
        LayerSetting::Active => (
            "layer.active",
            (canvas.active_layer + 1).to_string(),
            (layer + 1).to_string(),
        ),
    };
    if did.1 == did.2 {
        return Ok(Vec::new());
    }
    match to {
        LayerSetting::Active => canvas.active_layer = layer,
        _ => {
            let layer = Arc::make_mut(&mut canvas.layers[layer]);
            match to {
                LayerSetting::Name(name) => layer.name = name.trim().to_owned(),
                LayerSetting::Visible(visible) => layer.visible = *visible,
                LayerSetting::Locked(locked) => layer.locked = *locked,
                LayerSetting::Prints(prints) => layer.prints = *prints,
                LayerSetting::Active => {}
            }
        }
    }
    Ok(vec![(did.0, Some(did.1), Some(did.2))])
}

/// Moves a layer to another place among the layers, 0 being the front. The
/// active layer stays the layer it was.
pub(crate) fn move_layer(
    canvas: &mut Canvas,
    index: usize,
    layer: usize,
    to: usize,
) -> Result<Vec<Did>, CommandError> {
    layer_at(canvas, index, layer)?;
    let to = to.min(canvas.layers.len() - 1);
    if to == layer {
        return Ok(Vec::new());
    }
    let active = Arc::as_ptr(&canvas.layers[canvas.active_layer.min(canvas.layers.len() - 1)]);
    let moved = canvas.layers.remove(layer);
    canvas.layers.insert(to, moved);
    canvas.active_layer = canvas
        .layers
        .iter()
        .position(|layer| Arc::as_ptr(layer) == active)
        .unwrap_or(0);
    Ok(vec![(
        "layer.place",
        Some((layer + 1).to_string()),
        Some((to + 1).to_string()),
    )])
}

/// Puts graphics on a layer just in front of `in_front_of`, a graphic on
/// it, or with `None` behind everything on it, keeping the order they are
/// in among themselves: those from layers further back further back. The
/// labels of a line go with it. Returns the IDs moved.
pub(crate) fn restack(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    layer: usize,
    in_front_of: Option<i64>,
) -> Result<Vec<i64>, CommandError> {
    let target = layer_at(canvas, index, layer)?;
    if target.locked {
        return Err(CommandError::LayerLocked {
            canvas: index,
            layer: target.name.clone(),
        });
    }
    let mut wanted = BTreeSet::new();
    for &id in ids {
        arrange::movable(canvas, index, id)?;
        let top = canvas
            .layers
            .iter()
            .any(|layer| layer.graphics.iter().any(|graphic| graphic.id == id));
        if !top {
            return Err(CommandError::BadValue(format!(
                "graphic #{id} is inside a group, and goes where its group goes"
            )));
        }
        wanted.insert(id);
    }
    if let Some(anchor) = in_front_of {
        if wanted.contains(&anchor) {
            return Err(CommandError::BadValue(format!(
                "graphic #{anchor} cannot go in front of itself"
            )));
        }
        if !target.graphics.iter().any(|graphic| graphic.id == anchor) {
            return Err(CommandError::BadValue(format!(
                "graphic #{anchor} is not on layer {}",
                layer + 1
            )));
        }
    }
    // The labels of the lines among them.
    let mut labels = Vec::new();
    canvas.walk(|graphic: &Graphic, _| {
        if let Some(label) = graphic.as_shape().and_then(|shape| shape.label_of.as_ref())
            && wanted.contains(&label.line)
            && in_front_of != Some(graphic.id)
        {
            labels.push(graphic.id);
        }
    });
    wanted.extend(labels);
    // Taken out where they are, the layers furthest back first, each
    // layer's from the back: so they keep their order among themselves.
    let mut taken: Vec<Arc<Graphic>> = Vec::new();
    for from in canvas.layers.iter_mut().rev() {
        if !from
            .graphics
            .iter()
            .any(|graphic| wanted.contains(&graphic.id))
        {
            continue;
        }
        let from = Arc::make_mut(from);
        let (going, staying) = std::mem::take(&mut from.graphics)
            .into_iter()
            .partition(|graphic| wanted.contains(&graphic.id));
        from.graphics = staying;
        taken.extend::<Vec<_>>(going);
    }
    let moved: Vec<i64> = taken.iter().map(|graphic| graphic.id).collect();
    let on = Arc::make_mut(&mut canvas.layers[layer]);
    // Kept back to front: just in front of the one named is just after it.
    let at = in_front_of
        .and_then(|anchor| on.graphics.iter().position(|graphic| graphic.id == anchor))
        .map_or(0, |at| at + 1);
    on.graphics.splice(at..at, taken);
    Ok(moved)
}

/// Moves graphics to a layer, in front of what is on it, keeping the order
/// they are in among themselves. The labels of a line go with it. Returns
/// the IDs moved; none for those already there.
pub(crate) fn relayer(
    canvas: &mut Canvas,
    index: usize,
    ids: &[i64],
    layer: usize,
) -> Result<Vec<i64>, CommandError> {
    let target = layer_at(canvas, index, layer)?;
    if target.locked {
        return Err(CommandError::LayerLocked {
            canvas: index,
            layer: target.name.clone(),
        });
    }
    let mut wanted = BTreeSet::new();
    for &id in ids {
        arrange::movable(canvas, index, id)?;
        // Only what stands on a layer by itself: what is in a group goes
        // where its group goes.
        let top = canvas
            .layers
            .iter()
            .any(|layer| layer.graphics.iter().any(|graphic| graphic.id == id));
        if !top {
            return Err(CommandError::BadValue(format!(
                "graphic #{id} is inside a group, and is on its group's layer"
            )));
        }
        wanted.insert(id);
    }
    // The labels of the lines among them.
    let mut labels = Vec::new();
    canvas.walk(|graphic: &Graphic, _| {
        if let Some(label) = graphic.as_shape().and_then(|shape| shape.label_of.as_ref())
            && wanted.contains(&label.line)
        {
            labels.push(graphic.id);
        }
    });
    wanted.extend(labels);
    let mut taken: Vec<Arc<Graphic>> = Vec::new();
    for (at, from) in canvas.layers.iter_mut().enumerate().rev() {
        if at == layer
            || !from
                .graphics
                .iter()
                .any(|graphic| wanted.contains(&graphic.id))
        {
            continue;
        }
        let from = Arc::make_mut(from);
        let (going, staying) = std::mem::take(&mut from.graphics)
            .into_iter()
            .partition(|graphic| wanted.contains(&graphic.id));
        from.graphics = staying;
        taken.extend::<Vec<_>>(going);
    }
    let moved: Vec<i64> = taken.iter().map(|graphic| graphic.id).collect();
    if !taken.is_empty() {
        Arc::make_mut(&mut canvas.layers[layer])
            .graphics
            .extend(taken);
    }
    Ok(moved)
}

/// A name that no canvas of a document has yet: `Canvas 2`, `Canvas 3`, …
fn canvas_name(document: &Document) -> String {
    (document.canvases.len() + 1..)
        .map(|number| format!("Canvas {number}"))
        .find(|name| document.canvases.iter().all(|canvas| canvas.name != *name))
        .unwrap_or_default()
}

/// Adds a canvas after the others, with one layer and nothing on it. With
/// `like`, it is given the size and the grid of that canvas. Returns where
/// it is in the document.
pub(crate) fn add_canvas(
    document: &mut Document,
    name: Option<&str>,
    like: Option<usize>,
) -> (usize, Vec<Did>) {
    let name = match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned(),
        None => canvas_name(document),
    };
    let id = document
        .canvases
        .iter()
        .map(|canvas| canvas.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut canvas = Canvas::new(id, name.clone());
    if let Some(model) = like.and_then(|like| document.canvases.get(like)) {
        canvas.size = model.size;
        canvas.set_sizing_as(model);
        canvas.grid = model.grid.clone();
        canvas.display_scale.clone_from(&model.display_scale);
    }
    document.canvases.push(Arc::new(canvas));
    (
        document.canvases.len() - 1,
        vec![("canvas", None, Some(name))],
    )
}

/// Takes a canvas away, with everything on it. A document keeps at least
/// one.
pub(crate) fn delete_canvas(
    document: &mut Document,
    canvas: usize,
) -> Result<Vec<Did>, CommandError> {
    let count = document.canvases.len();
    let Some(found) = document.canvases.get(canvas) else {
        return Err(CommandError::NoSuchCanvas { canvas, count });
    };
    if count == 1 {
        return Err(CommandError::BadValue(
            "a document must have a canvas: this is its last".into(),
        ));
    }
    let name = found.name.clone();
    document.canvases.remove(canvas);
    Ok(vec![("canvas", Some(name), None)])
}
