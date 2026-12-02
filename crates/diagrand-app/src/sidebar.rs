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

/// A field to type a name or a value into, for whatever `name` stands
/// for. It shows `now`, or while it is being typed in what has been typed;
/// Return, or leaving the field, makes of that what the window makes of
/// the name ([`Win::set_as_typed`]). It is wrapped so that the window knows
/// when it has the keys, and no key then runs a command by itself.
pub(crate) fn typed_field(
    win: &Win,
    name: &'static str,
    now: String,
    width: f64,
) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let shown = match &win.keys {
        Keys::Field(Field {
            name: typed_in,
            draft: Some(draft),
        }) if *typed_in == name => draft.clone(),
        _ => now,
    };
    let typed = move |app: &mut App, text: String| {
        if let Some(win) = app.win(id) {
            win.field_typed(name, text);
        }
    };
    let entered = move |app: &mut App, text: String| {
        if let Some(win) = app.win(id) {
            win.field_entered(name, &text);
        }
    };
    let focus = move |app: &mut App, inside: bool| {
        if let Some(win) = app.win(id) {
            win.field_focus(name, inside);
        }
    };
    focus_watch(
        sized_box(text_input(shown, typed).on_enter(entered)).fixed_width(Length::const_px(width)),
        focus,
    )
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
            let mark = if index == open.canvas { "▸ " } else { "   " };
            button(
                format!("{mark}{}", canvas_title(index, &canvas.name)),
                Command::Canvas(index),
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
            let mark = if index == active { "▸ " } else { "   " };
            let mut name = format!("{mark}{}", layer.name);
            if !layer.prints {
                name.push_str(" (not printed)");
            }
            let show = if layer.visible { "Hide" } else { "Show" };
            let lock = if layer.locked { "Unlock" } else { "Lock" };
            // What is selected can be moved to any layer but a locked one.
            let here = (something_selected && !layer.locked)
                .then(|| button("Move here".to_owned(), Command::MoveHere(index)));
            flex_col((
                flex_row((
                    picture,
                    button(name, Command::Layer(index, LayerDo::Activate)),
                )),
                flex_row((
                    button(
                        show.to_owned(),
                        Command::Layer(index, LayerDo::Show(!layer.visible)),
                    ),
                    button(
                        lock.to_owned(),
                        Command::Layer(index, LayerDo::Lock(!layer.locked)),
                    ),
                    here,
                ))
                .gap(Length::const_px(4.0)),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::const_px(2.0))
        })
        .collect();
    let several_canvases = open.loaded.document.canvases.len() > 1;
    let several_layers = canvas.layers.len() > 1;
    let layer_name = canvas
        .layers
        .get(active)
        .map(|layer| layer.name.clone())
        .unwrap_or_default();
    sized_box(portal(
        flex_col((
            flex_row((
                label("Canvases"),
                button("+".to_owned(), Command::AddCanvas),
            ))
            .gap(Length::const_px(6.0)),
            canvases,
            // The canvas showing: its name, and the means to be rid of it.
            flex_row((
                typed_field(win, "canvas.name", canvas.name.clone(), 130.0),
                several_canvases.then(|| button("Delete".to_owned(), Command::DeleteCanvas)),
            ))
            .gap(Length::const_px(4.0)),
            flex_row((label("Layers"), button("+".to_owned(), Command::AddLayer)))
                .gap(Length::const_px(6.0)),
            layers,
            // The layer in hand: its name, its place among the others, and
            // the means to be rid of it.
            flex_row((
                typed_field(win, "layer.name", layer_name, 130.0),
                several_layers.then(|| button("Delete".to_owned(), Command::DeleteLayer)),
            ))
            .gap(Length::const_px(4.0)),
            several_layers.then(|| {
                flex_row((
                    button("Top".to_owned(), Command::Layer(active, LayerDo::Place(0))),
                    button(
                        "Up".to_owned(),
                        Command::Layer(active, LayerDo::Place(active.saturating_sub(1))),
                    ),
                    button(
                        "Down".to_owned(),
                        Command::Layer(active, LayerDo::Place(active + 1)),
                    ),
                ))
                .gap(Length::const_px(4.0))
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .padding(Length::const_px(8.0)),
    ))
    .fixed_width(Length::const_px(SIDEBAR_WIDTH))
}
