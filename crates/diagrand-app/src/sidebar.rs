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
/// locked. A canvas's or a layer's name has a menu, which deletes it, and
/// rows are dragged to reorder them.
pub(crate) fn sidebar(win: &Win, open: &Open) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let canvas = &open.loaded.document.canvases[open.canvas];
    let thumbnails = open.drawn[open.canvas]
        .as_ref()
        .map(|(_, drawn)| drawn.thumbnails.as_slice())
        .unwrap_or_default();
    let active = canvas
        .active_layer
        .min(canvas.layers.len().saturating_sub(1));
    let chosen = win.selected().to_vec();
    let query = search_now(win);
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
                    ContextOf::Layer(index),
                ))
            };
            // A mark to show or hide its objects under it.
            // While searching, a layer that has what is looked for is
            // unfolded to show it.
            let unfolded = win.unfolded_layers.contains(&index)
                || query.as_deref().is_some_and(|query| {
                    layer.graphics.iter().any(|graphic| found(graphic, query))
                });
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
                    if query.as_deref().is_none_or(|query| found(graphic, query)) {
                        object_rows(win, graphic, 0, choosable, query.as_deref(), &mut rows);
                    }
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
            let row = drag_row(row, SideRow::Layer(index).key(), win.row_places.clone());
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
                drag_row(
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
                                ContextOf::Canvas(index),
                            ))
                        }
                        .flex(1.0),
                        small_icon_button(&icons::ADD, "New Layer", move |app: &mut App| {
                            app.run(id, Command::AddLayer(index))
                        }),
                    ))
                    .gap(Length::const_px(3.0)),
                    SideRow::Canvas(index).key(),
                    win.row_places.clone(),
                ),
                showing.then(|| layers.take()).flatten().map(list),
            ))
        })
        .collect();
    // Half the margin at the left that other panels have, and the "+"
    // a few pixels in from the scroll bar (the owner's wish, 4 December
    // 2026).
    panel_within(
        (
            // What the list is narrowed to: objects whose name, kind,
            // words or note hold what is typed (Plan/10's Search).
            typed_field_stretched(
                win,
                WindowSetting::Search.name(),
                win.search.clone(),
                "Search",
            ),
            // Rows dragged to another place in it (4 December 2026).
            drag_list(
                list(canvases),
                win.row_places.clone(),
                row_keys(win, open),
                accepts(open),
                colors::STRONG,
                move |app: &mut App, dropped| app.run(id, Command::DropRow(dropped)),
            ),
            // A layer is deleted from the menu of its name, and moved by
            // dragging its row: the buttons that were here are gone (the
            // owner's wish, 4 December 2026).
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
    menu: ContextOf,
) -> impl WidgetView<App> + use<V>
where
    V: WidgetView<App>,
{
    press_watch(row, move |app: &mut App, pressed: Pressed| {
        // A canvas's or a layer's row pressed with the second button, or
        // with Control, shows its menu (the owner's wishes, 4 December
        // 2026).
        if pressed.asks_for_menu() {
            app.run(
                id,
                Command::SidebarMenu {
                    about: menu,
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
    typed_field_stretched(win, what.field(), now, "")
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

/// What an object is called where its canvas is at hand: as
/// [`object_title`], but a line with no name of its own by what it joins,
/// "Line: Start → Valid?", each end by its object's name, or else its
/// first words, or else its kind, and a free end by nothing (the owner's
/// wish, 4 December 2026: lines in Check Diagram were all "Line").
pub(crate) fn object_title_on(
    graphic: &diagrand_model::Graphic,
    canvas: &diagrand_model::Canvas,
) -> String {
    /// How much of an end's words is shown, at most.
    const END: usize = 16;
    let Some(line) = graphic.as_line().filter(|_| graphic.name.is_none()) else {
        return object_title(graphic);
    };
    let end = |connection: &Option<diagrand_model::Connection>| -> String {
        let Some(target) = connection
            .as_ref()
            .and_then(|connection| canvas.find(connection.target))
        else {
            return String::new();
        };
        if let Some(name) = &target.name {
            return shortened(name, END);
        }
        let words = target
            .as_shape()
            .and_then(|shape| shape.text.rtf.as_deref())
            .map(diagrand_text::rtf::plain_text)
            .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|text| !text.is_empty());
        match words {
            Some(words) => shortened(&words, END),
            None => object_title(target),
        }
    };
    let (tail, head) = (end(&line.tail), end(&line.head));
    if tail.is_empty() && head.is_empty() {
        return "Line".to_owned();
    }
    format!("Line: {tail} → {head}").replace("  ", " ")
}

/// Words cut to so many characters, with "…" where they were cut.
fn shortened(words: &str, most: usize) -> String {
    if words.chars().count() > most {
        let short: String = words.chars().take(most).collect();
        format!("{}…", short.trim_end())
    } else {
        words.to_owned()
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
    query: Option<&str>,
    rows: &mut Vec<Box<xilem::AnyWidgetView<App, ()>>>,
) {
    // What is in a group is not dragged: it goes where its group goes.
    if depth == 0 {
        rows.push(Box::new(drag_row(
            object_row(win, graphic, depth, choosable),
            SideRow::Object(graphic.id).key(),
            win.row_places.clone(),
        )));
    } else {
        rows.push(Box::new(object_row(win, graphic, depth, choosable)));
    }
    // A group is unfolded, or holds what is looked for.
    let members = graphic.members();
    let shown = win.unfolded_groups.contains(&graphic.id)
        || query.is_some_and(|query| members.iter().any(|member| found(member, query)));
    if !members.is_empty() && shown {
        for member in members.iter().rev() {
            if query.is_none_or(|query| found(member, query)) {
                object_rows(win, member, depth + 1, choosable, query, rows);
            }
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
    let chosen = win.selected().contains(&graphic_id);
    let renaming = win.renaming == Some(Renaming::Object(graphic_id));
    let name = if renaming {
        Either::A(name_field(
            win,
            Renaming::Object(graphic_id),
            graphic.name.clone().unwrap_or_default(),
        ))
    } else {
        let title = match &win.open {
            Some(open) => object_title_on(graphic, &open.loaded.document.canvases[open.canvas]),
            None => object_title(graphic),
        };
        let row = tree_row(None, title, chosen, false, |_: &mut App| {});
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

/// What a row of the sidebar's list stands for, as the list that drags
/// them knows it: a key with its kind in its top bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SideRow {
    /// A canvas, by its place.
    Canvas(usize),
    /// A layer of the canvas showing, by its place.
    Layer(usize),
    /// An object on a layer of the canvas showing.
    Object(i64),
}

impl SideRow {
    const KIND: u64 = 1 << 62;
    const MASK: u64 = (1 << 62) - 1;

    pub(crate) fn key(self) -> RowKey {
        match self {
            Self::Canvas(at) => at as u64,
            Self::Layer(at) => Self::KIND | at as u64,
            Self::Object(id) => (2 * Self::KIND) | (id as u64 & Self::MASK),
        }
    }

    pub(crate) fn of(key: RowKey) -> Self {
        let value = key & Self::MASK;
        match key >> 62 {
            0 => Self::Canvas(value as usize),
            1 => Self::Layer(value as usize),
            _ => Self::Object(value as i64),
        }
    }
}

/// The keys of the rows that can be dragged, from the top.
fn row_keys(win: &Win, open: &Open) -> Vec<RowKey> {
    let document = &open.loaded.document;
    let mut keys = Vec::new();
    for (index, _) in document.canvases.iter().enumerate() {
        keys.push(SideRow::Canvas(index).key());
        if index != open.canvas {
            continue;
        }
        for (at, layer) in document.canvases[index].layers.iter().enumerate() {
            keys.push(SideRow::Layer(at).key());
            let query = search_now(win);
            let searched = query
                .as_deref()
                .is_some_and(|query| layer.graphics.iter().any(|graphic| found(graphic, query)));
            if win.unfolded_layers.contains(&at) || searched {
                keys.extend(
                    layer
                        .graphics
                        .iter()
                        .rev()
                        .filter(|graphic| {
                            query.as_deref().is_none_or(|query| found(graphic, query))
                        })
                        .map(|graphic| SideRow::Object(graphic.id).key()),
                );
            }
        }
    }
    keys
}

/// Where a row may be let go: a canvas among the canvases, a layer among
/// the layers, an object among the objects of a layer that is not locked,
/// onto such a layer's row, into a group, or onto another canvas's row; and
/// a layer onto another canvas's row (4 December 2026).
fn accepts(open: &Open) -> Accepts {
    let showing = open.canvas;
    let canvas = &open.loaded.document.canvases[showing];
    let locked: Vec<bool> = canvas.layers.iter().map(|layer| layer.locked).collect();
    // The groups standing on a layer, which objects may be dropped into.
    let groups: std::collections::BTreeSet<i64> = canvas
        .layers
        .iter()
        .flat_map(|layer| layer.graphics.iter())
        .filter(|graphic| matches!(graphic.kind, diagrand_model::GraphicKind::Group(_)))
        .map(|graphic| graphic.id)
        .collect();
    let layer_of: std::collections::BTreeMap<i64, usize> = canvas
        .layers
        .iter()
        .enumerate()
        .flat_map(|(at, layer)| layer.graphics.iter().map(move |graphic| (graphic.id, at)))
        .collect();
    Arc::new(move |from, onto, place| {
        use DropPlace::{After, Before, Into};
        let open_layer = |at: usize| !locked.get(at).copied().unwrap_or(true);
        match (SideRow::of(from), SideRow::of(onto), place) {
            (SideRow::Canvas(_), SideRow::Canvas(_), Before | After) => true,
            (SideRow::Layer(_), SideRow::Layer(_), Before | After) => true,
            (SideRow::Object(_), SideRow::Object(id), Before | After) => {
                layer_of.get(&id).is_some_and(|at| open_layer(*at))
            }
            (SideRow::Object(_), SideRow::Layer(at), Into) => open_layer(at),
            // Into a group (the owner's design, 4 December 2026).
            (SideRow::Object(from), SideRow::Object(group), Into) => {
                from != group
                    && groups.contains(&group)
                    && layer_of.get(&group).is_some_and(|at| open_layer(*at))
            }
            (SideRow::Object(_), SideRow::Canvas(at), Into) => at != showing,
            // A layer onto another canvas (4 December 2026).
            (SideRow::Layer(_), SideRow::Canvas(at), Into) => at != showing,
            _ => false,
        }
    })
}

/// What the sidebar's list is narrowed to, small: the field's words while
/// they are typed, else as last given; `None` when it is not narrowed.
fn search_now(win: &Win) -> Option<String> {
    let words = match &win.keys {
        Keys::Field(Field {
            name,
            draft: Some(draft),
        }) if *name == WindowSetting::Search.name() => draft.as_str(),
        _ => win.search.as_str(),
    };
    let words = words.trim().to_lowercase();
    (!words.is_empty()).then_some(words)
}

/// Whether an object, or anything in it, is what is looked for: its name,
/// its kind as its row says it, its words, or its note, holding `query`
/// (small already), whatever their case.
///
/// All of its words, whatever their styles, and not only as many as its
/// row has room for: a row shows the first 24 characters, and for an
/// object with a name none, so that "bold" was not found in "Ordinary
/// words in a shape: some bold, …" (the owner, 5 December 2026, who took
/// it for the styles).
pub(crate) fn found(graphic: &diagrand_model::Graphic, query: &str) -> bool {
    let holds = |text: &str| text.to_lowercase().contains(query);
    holds(&object_title(graphic))
        || graphic.name.as_deref().is_some_and(holds)
        || graphic
            .as_shape()
            .and_then(|shape| shape.text.rtf.as_deref())
            .is_some_and(|rtf| {
                // Parted by one space each, as a row's are, so that words
                // on two lines are found as they would be typed.
                let words = diagrand_text::rtf::plain_text(rtf);
                holds(&words.split_whitespace().collect::<Vec<_>>().join(" "))
            })
        || graphic
            .notes
            .as_deref()
            .is_some_and(|notes| holds(&diagrand_text::rtf::plain_text(notes)))
        || graphic.members().iter().any(|member| found(member, query))
}
