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

use diagrand_model::{Canvas, Document, Graphic, Layer};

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
        canvas.sizing = model.sizing;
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
