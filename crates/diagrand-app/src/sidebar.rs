//! The panel down the left of a window: its canvases and its layers.

use super::*;

/// What a canvas is called in lists: its name, or its place if it has none.
pub(crate) fn canvas_title(index: usize, name: &str) -> String {
    if name.is_empty() {
        format!("Canvas {}", index + 1)
    } else {
        name.to_owned()
    }
}

/// The canvases and the layers down the side, as one list: each canvas a
/// row, and under the one showing its layers, each with a small picture,
/// its name, and marks to press for whether it shows, is printed and is
/// locked. Under the list, the names of the canvas showing and of the
/// layer in hand, and the means to be rid of them and to reorder layers.
pub(crate) fn sidebar(win: &Win, open: &Open) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let button = move |title: String, command: Command| {
        text_button(title, move |app: &mut App| app.run(id, command))
    };
    let canvas = &open.loaded.document.canvases[open.canvas];
    let thumbnails = open.drawn[open.canvas]
        .as_ref()
        .map(|(_, drawn)| drawn.thumbnails.as_slice())
        .unwrap_or_default();
    let active = canvas
        .active_layer
        .min(canvas.layers.len().saturating_sub(1));
    let something_selected = !win.chosen().is_empty();
    // A mark that is pressed to do something to a layer.
    let toggle = move |glyph: &Arc<Glyph>, says: &str, on: bool, command: Command| {
        icon_toggle(glyph, says, on, move |app: &mut App| app.run(id, command))
    };
    let layers: Vec<_> = canvas
        .layers
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let picture = thumbnails.get(index).cloned().flatten().map(|picture| {
                sized_box(image(picture))
                    .fixed_width(Length::const_px(THUMBNAIL.0 / 3.0))
                    .fixed_height(Length::const_px(THUMBNAIL.1 / 3.0))
            });
            // The layer new things go on has a pencil before it.
            let in_hand =
                sized_box(flex_row((index == active).then(|| {
                    icon(icons::PENCIL.clone(), colors::TEXT, "").side(13.0)
                })))
                .fixed_width(Length::const_px(14.0));
            let (shows, shows_says) = if layer.visible {
                (&icons::EYE, "Hide Layer")
            } else {
                (&icons::EYE_OFF, "Show Layer")
            };
            let (prints, prints_says) = if layer.prints {
                (&icons::PRINT, "Do Not Print Layer")
            } else {
                (&icons::PRINT_OFF, "Print Layer")
            };
            let (locks, locks_says) = if layer.locked {
                (&icons::LOCK, "Unlock Layer")
            } else {
                (&icons::UNLOCK, "Lock Layer")
            };
            flex_row((
                in_hand,
                picture,
                // Its name takes it in hand: new graphics go on it.
                tree_row(
                    None,
                    layer.name.clone(),
                    index == active,
                    index == active,
                    move |app: &mut App| app.run(id, Command::Layer(index, LayerDo::Activate)),
                )
                .flex(1.0),
                // What is selected can be moved to any layer but a
                // locked one.
                (something_selected && !layer.locked).then(|| {
                    toggle(
                        &icons::MOVE_IN,
                        "Move Selection Here",
                        true,
                        Command::MoveHere(index),
                    )
                }),
                toggle(
                    shows,
                    shows_says,
                    layer.visible,
                    Command::Layer(index, LayerDo::Show(!layer.visible)),
                ),
                toggle(
                    prints,
                    prints_says,
                    layer.prints,
                    Command::Layer(index, LayerDo::Print(!layer.prints)),
                ),
                toggle(
                    locks,
                    locks_says,
                    layer.locked,
                    Command::Layer(index, LayerDo::Lock(!layer.locked)),
                ),
            ))
            .gap(Length::const_px(3.0))
        })
        .collect();
    // Each canvas, and under the one showing its layers.
    let mut layers = Some(layers);
    let canvases: Vec<_> = open
        .loaded
        .document
        .canvases
        .iter()
        .enumerate()
        .map(|(index, canvas)| {
            let showing = index == open.canvas;
            let mark: &Arc<Glyph> = if showing {
                &icons::UNFOLDED
            } else {
                &icons::FOLDED
            };
            let command = Command::Canvas(index);
            group((
                // Its name, and a + beside it that gives it a new layer
                // (the owner's wish, 3 December 2026).
                flex_row((
                    tree_row(
                        Some(mark),
                        canvas_title(index, &canvas.name),
                        showing,
                        showing,
                        move |app: &mut App| app.run(id, command),
                    )
                    .flex(1.0),
                    icon_button(&icons::ADD, "New Layer", false, move |app: &mut App| {
                        app.run(id, Command::AddLayer(index))
                    }),
                ))
                .gap(Length::const_px(3.0)),
                showing.then(|| layers.take()).flatten().map(group),
            ))
        })
        .collect();
    let several_canvases = open.loaded.document.canvases.len() > 1;
    let several_layers = canvas.layers.len() > 1;
    let layer_name = canvas
        .layers
        .get(active)
        .map(|layer| layer.name.clone())
        .unwrap_or_default();
    panel(
        (
            group(canvases),
            edge_across(),
            // The canvas showing: its name, and the means to be rid of it.
            group((
                label("Canvas").color(colors::DIM),
                row((
                    typed_field(win, "canvas.name", canvas.name.clone(), 130.0),
                    several_canvases.then(|| button("Delete".to_owned(), Command::DeleteCanvas)),
                )),
            )),
            // The layer in hand: its name, its place among the others, and
            // the means to be rid of it.
            group((
                label("Layer").color(colors::DIM),
                row((
                    typed_field(win, "layer.name", layer_name, 130.0),
                    several_layers.then(|| button("Delete".to_owned(), Command::DeleteLayer)),
                )),
                several_layers.then(|| {
                    sharing(vec![
                        button("Top".to_owned(), Command::Layer(active, LayerDo::Place(0))),
                        button(
                            "Up".to_owned(),
                            Command::Layer(active, LayerDo::Place(active.saturating_sub(1))),
                        ),
                        button(
                            "Down".to_owned(),
                            Command::Layer(active, LayerDo::Place(active + 1)),
                        ),
                    ])
                }),
            )),
        ),
        SIDEBAR_WIDTH,
    )
}
