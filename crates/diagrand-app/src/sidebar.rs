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

/// The canvases and the layers down the side: which is showing and which
/// layer new graphics go on, and the means to add them, name them, take
/// them away, and say how a layer is treated.
pub(crate) fn sidebar(win: &Win, open: &Open) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let button = move |title: String, command: Command| {
        text_button(title, move |app: &mut App| app.run(id, command))
    };
    let canvases: Vec<_> = open
        .loaded
        .document
        .canvases
        .iter()
        .enumerate()
        .map(|(index, canvas)| {
            let command = Command::Canvas(index);
            list_row(
                canvas_title(index, &canvas.name),
                index == open.canvas,
                move |app: &mut App| app.run(id, command),
            )
        })
        .collect();
    let canvas = &open.loaded.document.canvases[open.canvas];
    let thumbnails = open.drawn[open.canvas]
        .as_ref()
        .map(|(_, drawn)| drawn.thumbnails.as_slice())
        .unwrap_or_default();
    let active = canvas
        .active_layer
        .min(canvas.layers.len().saturating_sub(1));
    let something_selected = !win.chosen().is_empty();
    let layers: Vec<_> = canvas
        .layers
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let picture = thumbnails.get(index).cloned().flatten().map(|picture| {
                sized_box(image(picture))
                    .fixed_width(Length::const_px(THUMBNAIL.0 / 2.0))
                    .fixed_height(Length::const_px(THUMBNAIL.1 / 2.0))
            });
            // Its name takes it in hand: new graphics go on it.
            let mut name = layer.name.clone();
            if !layer.prints {
                name.push_str(" (not printed)");
            }
            let show = if layer.visible { "Hide" } else { "Show" };
            let lock = if layer.locked { "Unlock" } else { "Lock" };
            let mut treat = vec![
                button(
                    show.to_owned(),
                    Command::Layer(index, LayerDo::Show(!layer.visible)),
                ),
                button(
                    lock.to_owned(),
                    Command::Layer(index, LayerDo::Lock(!layer.locked)),
                ),
            ];
            // What is selected can be moved to any layer but a locked one.
            if something_selected && !layer.locked {
                treat.push(button("Move here".to_owned(), Command::MoveHere(index)));
            }
            group((
                row((
                    picture,
                    list_row(name, index == active, move |app: &mut App| {
                        app.run(id, Command::Layer(index, LayerDo::Activate))
                    }),
                )),
                sharing(treat),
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
            group((
                row((
                    heading("Canvases"),
                    icon_button(&icons::ADD, "Add a Canvas", false, move |app: &mut App| {
                        app.run(id, Command::AddCanvas)
                    }),
                )),
                canvases,
                // The canvas showing: its name, and the means to be rid of it.
                row((
                    typed_field(win, "canvas.name", canvas.name.clone(), 130.0),
                    several_canvases.then(|| button("Delete".to_owned(), Command::DeleteCanvas)),
                )),
            )),
            group((
                row((
                    heading("Layers"),
                    icon_button(&icons::ADD, "Add a Layer", false, move |app: &mut App| {
                        app.run(id, Command::AddLayer)
                    }),
                )),
                layers,
                // The layer in hand: its name, its place among the others,
                // and the means to be rid of it.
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
