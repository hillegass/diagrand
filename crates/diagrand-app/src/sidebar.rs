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
    let chosen = win.chosen();
    let something_selected = !chosen.is_empty();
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
            // The layer marked as chosen is the one of what is selected,
            // or with nothing selected the one new things go on, which is
            // also in bold; there is no other mark for it (the owner's
            // words, 4 December 2026).
            let marked = if chosen.is_empty() {
                index == active
            } else {
                layer
                    .graphics
                    .iter()
                    .any(|top| chosen.iter().any(|id| top.id == *id || top.contains(*id)))
            };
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
            // Its name takes it in hand: new graphics go on it. A double
            // click renames it there, Return or Tab ending the renaming
            // (the owner's design, 4 December 2026).
            let name = if index == active && win.renaming == Some(Renaming::Layer) {
                Either::A(name_field(win, Renaming::Layer, layer.name.clone()))
            } else {
                Either::B(renamed_by_double_click(
                    id,
                    tree_row(
                        None,
                        layer.name.clone(),
                        marked,
                        index == active,
                        move |app: &mut App| {
                            app.run(id, Command::Layer(index, LayerDo::Activate));
                        },
                    ),
                    Renaming::Layer,
                    None,
                ))
            };
            // A mark to show or hide its objects under it.
            let unfolded = win.unfolded_layers.contains(&index);
            let fold = icon_toggle(
                if unfolded {
                    &icons::UNFOLDED
                } else {
                    &icons::FOLDED
                },
                if unfolded {
                    "Hide Objects"
                } else {
                    "Show Objects"
                },
                true,
                move |app: &mut App| app.run(id, Command::FoldLayer(index)),
            );
            let objects = unfolded.then(|| {
                let choosable = layer.visible && !layer.locked;
                let rows: Vec<_> = layer
                    .graphics
                    .iter()
                    .rev()
                    .map(|graphic| object_row(win, graphic, choosable))
                    .collect();
                group(rows)
            });
            let row = flex_row((
                // Its fold mark just inside the canvas's.
                xilem::view::FlexSpacer::Fixed(Length::const_px(LAYER_INDENT)),
                fold,
                picture,
                name.flex(1.0),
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
            .gap(Length::const_px(3.0));
            group((row, objects))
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
                    if showing && win.renaming == Some(Renaming::Canvas) {
                        Either::A(flex_row((
                            icon(mark.clone(), colors::DIM, "").side(11.0),
                            name_field(win, Renaming::Canvas, canvas.name.clone()).flex(1.0),
                        )))
                    } else {
                        Either::B(renamed_by_double_click(
                            id,
                            tree_row(
                                Some(mark),
                                canvas_title(index, &canvas.name),
                                showing,
                                showing,
                                move |app: &mut App| app.run(id, command),
                            ),
                            Renaming::Canvas,
                            Some(index),
                        ))
                    }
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
    let several_layers = canvas.layers.len() > 1;
    panel(
        (
            group(canvases),
            edge_across(),
            // The layer in hand: its place among the others, and the means
            // to be rid of it.
            several_layers.then(|| {
                group((
                    label("Layer").color(colors::DIM),
                    row((button("Delete Layer".to_owned(), Command::DeleteLayer),)),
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
                ))
            }),
        ),
        SIDEBAR_WIDTH,
    )
}

/// A row of the list that a double click renames.
fn renamed_by_double_click<V>(
    id: WindowId,
    row: V,
    what: Renaming,
    canvas: Option<usize>,
) -> impl WidgetView<App> + use<V>
where
    V: WidgetView<App>,
{
    press_watch(row, move |app: &mut App, pressed: Pressed| {
        // A canvas's row pressed with the second button, or with Control,
        // shows the canvas and its menu (the owner's wish, 4 December 2026).
        if let Some(canvas) = canvas
            && pressed.asks_for_menu()
        {
            app.run(
                id,
                Command::CanvasMenu {
                    canvas,
                    at: pressed.at,
                },
            );
        } else if pressed.is_primary() && pressed.count >= 2 {
            app.run(id, Command::Rename(what));
        }
    })
}

/// The name of the canvas showing, or of the layer in hand, being typed in
/// its row: Return gives it, and so do Tab and a press elsewhere.
fn name_field(win: &Win, what: Renaming, now: String) -> impl WidgetView<App> + use<> {
    typed_field_stretched(win, what.field(), now)
}

/// What an object is called in the sidebar: its name, or else what kind of
/// thing it is, with the first of its words after.
pub(crate) fn object_title(graphic: &diagrand_model::Graphic) -> String {
    use diagrand_model::GraphicKind;
    /// How many of its words are shown, at most.
    const WORDS: usize = 24;
    let words = graphic
        .as_shape()
        .and_then(|shape| shape.text.rtf.as_deref())
        .map(diagrand_text::rtf::plain_text)
        .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|text| !text.is_empty());
    let kind = match &graphic.kind {
        GraphicKind::Shape(shape) if shape.label_of.is_some() => "Label".to_owned(),
        GraphicKind::Shape(shape) if shape.text_fit == diagrand_model::TextFit::ResizeBoth => {
            "Text".to_owned()
        }
        GraphicKind::Shape(shape) if shape.image.is_some() => "Picture".to_owned(),
        GraphicKind::Shape(shape) => shape.shape.clone(),
        GraphicKind::Line(_) => "Line".to_owned(),
        GraphicKind::Group(_) => "Group".to_owned(),
        GraphicKind::Table(_) => "Table".to_owned(),
        GraphicKind::Other(_) => "Object".to_owned(),
    };
    let title = graphic.name.clone().unwrap_or(kind);
    match words {
        Some(words) if graphic.name.is_none() => {
            let short: String = words.chars().take(WORDS).collect();
            let more = if words.chars().count() > WORDS {
                "…"
            } else {
                ""
            };
            format!("{title}: {short}{more}")
        }
        _ => title,
    }
}

/// An object's row under its layer: pressed, it is selected, and with
/// Shift (or the primary key) added to what is selected or taken from it.
/// On a layer hidden or locked it is listed and cannot be chosen.
fn object_row(
    win: &Win,
    graphic: &diagrand_model::Graphic,
    choosable: bool,
) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let graphic_id = graphic.id;
    let chosen = win.chosen().contains(&graphic_id);
    let row = tree_row(None, object_title(graphic), chosen, false, |_: &mut App| {});
    let row = press_watch(row, move |app: &mut App, pressed: Pressed| {
        if choosable && pressed.is_primary() {
            let held = pressed.modifiers;
            let adding = held.shift() || held.ctrl() || held.meta();
            app.run(
                id,
                Command::Pick {
                    graphic: graphic_id,
                    adding,
                },
            );
        }
    });
    // Set in under its layer, past the layer's marks.
    flex_row((
        xilem::view::FlexSpacer::Fixed(Length::const_px(OBJECT_INDENT)),
        row.flex(1.0),
    ))
}

/// How far a layer's row is set in under its canvas's: its fold mark just
/// to the right of the canvas's.
const LAYER_INDENT: f64 = 10.0;

/// How far an object's row is set in under its layer's: its words under
/// the layer's picture.
const OBJECT_INDENT: f64 = 30.0;
