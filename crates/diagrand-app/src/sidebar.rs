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
                let mut rows = Vec::new();
                for graphic in layer.graphics.iter().rev() {
                    object_rows(win, graphic, 0, choosable, &mut rows);
                }
                list(rows)
            });
            let row = flex_row((
                // Its fold mark just inside the canvas's.
                xilem::view::FlexSpacer::Fixed(Length::const_px(LAYER_INDENT)),
                fold,
                picture,
                name.flex(1.0),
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
            list((row, objects))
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
            list((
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
                    small_icon_button(&icons::ADD, "New Layer", move |app: &mut App| {
                        app.run(id, Command::AddLayer(index))
                    }),
                ))
                .gap(Length::const_px(3.0)),
                showing.then(|| layers.take()).flatten().map(list),
            ))
        })
        .collect();
    let several_layers = canvas.layers.len() > 1;
    // Half the margin at the left that other panels have, and the "+"
    // a few pixels in from the scroll bar (the owner's wish, 4 December
    // 2026).
    panel_within(
        (
            list(canvases),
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
        SIDEBAR_LEFT,
        SIDEBAR_RIGHT,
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

/// The rows of an object and, if it is a group or a table that is
/// unfolded, of what is in it, each a step further in: in one list, as a
/// view cannot be made of itself.
fn object_rows(
    win: &Win,
    graphic: &diagrand_model::Graphic,
    depth: usize,
    choosable: bool,
    rows: &mut Vec<Box<xilem::AnyWidgetView<App, ()>>>,
) {
    rows.push(Box::new(object_row(win, graphic, depth, choosable)));
    let members = graphic.members();
    if !members.is_empty() && win.unfolded_groups.contains(&graphic.id) {
        for member in members.iter().rev() {
            object_rows(win, member, depth + 1, choosable, rows);
        }
    }
}

/// An object's row under its layer: pressed, it is selected, and with
/// Shift (or the primary key) added to what is selected or taken from it;
/// pressed twice, it is renamed there. A group's or a table's has a mark
/// that shows or hides what is in it. On a layer hidden or locked it is
/// listed and cannot be chosen.
fn object_row(
    win: &Win,
    graphic: &diagrand_model::Graphic,
    depth: usize,
    choosable: bool,
) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let graphic_id = graphic.id;
    let chosen = win.chosen().contains(&graphic_id);
    let renaming = win.renaming == Some(Renaming::Object(graphic_id));
    let name = if renaming {
        Either::A(name_field(
            win,
            Renaming::Object(graphic_id),
            graphic.name.clone().unwrap_or_default(),
        ))
    } else {
        let row = tree_row(None, object_title(graphic), chosen, false, |_: &mut App| {});
        Either::B(press_watch(row, move |app: &mut App, pressed: Pressed| {
            // The same menu as on the canvas (the owner's wish, 4 December
            // 2026).
            if !choosable {
            } else if pressed.asks_for_menu() {
                app.run(
                    id,
                    Command::ObjectMenu {
                        graphic: graphic_id,
                        at: pressed.at,
                    },
                );
            } else if pressed.is_primary() && pressed.count >= 2 {
                // Renamed in its row, as a canvas or a layer is.
                app.run(
                    id,
                    Command::Pick {
                        graphic: graphic_id,
                        adding: false,
                    },
                );
                app.run(id, Command::Rename(Renaming::Object(graphic_id)));
            } else if pressed.is_primary() {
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
        }))
    };
    // Set in under its layer, past the layer's marks, and a step further
    // for each group it is in; a group's mark in the step before its name.
    let indent = OBJECT_INDENT + MEMBER_INDENT * depth as f64;
    let fold = (!graphic.members().is_empty()).then(|| {
        let unfolded = win.unfolded_groups.contains(&graphic_id);
        sized_box(icon_toggle(
            if unfolded {
                &icons::UNFOLDED
            } else {
                &icons::FOLDED
            },
            if unfolded {
                "Hide What Is in It"
            } else {
                "Show What Is in It"
            },
            true,
            move |app: &mut App| app.run(id, Command::FoldGroup(graphic_id)),
        ))
        .fixed_width(Length::const_px(MEMBER_INDENT))
    });
    // (No less than nothing: at the top of a layer the mark may be wider
    // than the room before the names.)
    let before = if fold.is_some() {
        (indent - MEMBER_INDENT).max(0.0)
    } else {
        indent
    };
    flex_row((
        xilem::view::FlexSpacer::Fixed(Length::const_px(before)),
        fold,
        name.flex(1.0),
    ))
    .gap(Length::const_px(0.0))
}

/// How much further in what is in a group is than the group, and how wide
/// a group's mark is.
const MEMBER_INDENT: f64 = 16.0;

/// How far a layer's row is set in under its canvas's: its fold mark just
/// to the right of the canvas's.
const LAYER_INDENT: f64 = 5.0;

/// How far an object's row is set in under its layer's: its words under
/// the layer's picture.
const OBJECT_INDENT: f64 = 15.0;

/// The rows of the list of canvases, layers and objects, close together
/// (the owner's wish, 4 December 2026).
fn list<Seq>(rows: Seq) -> impl WidgetView<App> + use<Seq>
where
    Seq: xilem::view::FlexSequence<App, ()>,
{
    flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(1.0))
}

/// The room at the left of the sidebar's list, half another panel's.
const SIDEBAR_LEFT: f64 = 4.0;

/// The room at the right of the sidebar's list: the scroll bar's, and a
/// few pixels more.
const SIDEBAR_RIGHT: f64 = 16.0;
