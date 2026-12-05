//! The sidebar: canvases, layers and objects.

use super::*;

#[test]
fn the_sidebar_manages_layers_and_canvases() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "layers");
    let layers = |bench: &Bench| -> Vec<String> {
        let open = bench.front().open.as_ref().unwrap();
        let canvas = &open.loaded.document.canvases[open.canvas];
        canvas
            .layers
            .iter()
            .map(|layer| layer.name.clone())
            .collect()
    };
    let active = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[open.canvas].active_layer
    };
    let selection = |bench: &Bench| bench.front().open.as_ref().unwrap().selection.clone();
    assert_eq!(layers(&bench), ["Notes", "Flow"]);

    // A layer is added in front and is the one in hand; named by the
    // field for it; and what is drawn next goes on it.
    bench.run(Command::AddLayer(0));
    assert_eq!(layers(&bench), ["Layer 3", "Notes", "Flow"]);
    assert_eq!(active(&bench), 0);
    bench.front_mut().field_focus("layer.name", true);
    bench.front_mut().field_entered("layer.name", "Sketches");
    bench.front_mut().field_focus("layer.name", false);
    assert_eq!(layers(&bench)[0], "Sketches");
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(500.0, 400.0, 90.0, 60.0),
    }));
    let [made] = selection(&bench)[..] else {
        panic!("the new shape is not selected");
    };
    let on = |bench: &Bench, layer: usize| -> Vec<i64> {
        let open = bench.front().open.as_ref().unwrap();
        let layer = &open.loaded.document.canvases[open.canvas].layers[layer];
        layer.graphics.iter().map(|graphic| graphic.id).collect()
    };
    assert_eq!(on(&bench, 0), [made]);

    // What is selected is moved to another layer, by the engine's command
    // (the sidebar's button for it was taken away, 4 December 2026).
    bench.front_mut().change(&Change::Relayer {
        canvas: 0,
        graphics: vec![made],
        layer: 1,
    });
    assert!(on(&bench, 0).is_empty() && on(&bench, 1).contains(&made));
    // Hidden, a layer's graphics cannot stay selected; locked, the
    // same; and each is one step to undo.
    assert_eq!(selection(&bench), [made]);
    bench.run(Command::Layer(1, LayerDo::Show(false)));
    assert!(selection(&bench).is_empty());
    bench.run(Command::Layer(1, LayerDo::Show(true)));
    bench.run(Command::Layer(1, LayerDo::Lock(true)));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![made])));
    bench.run(Command::Layer(1, LayerDo::Lock(false)));
    // Another is taken in hand, and moved to the front, as dragging its
    // row does.
    bench.run(Command::Layer(2, LayerDo::Activate));
    assert_eq!(active(&bench), 2);
    bench.front_mut().change(&Change::MoveLayer {
        canvas: 0,
        layer: 2,
        to: 0,
    });
    assert_eq!(layers(&bench), ["Flow", "Sketches", "Notes"]);
    assert_eq!(active(&bench), 0);
    // A layer is deleted, with what is on it, from the menu of its name.
    bench.run(Command::DeleteLayer(1));
    assert_eq!(layers(&bench), ["Flow", "Notes"]);
    bench.work();

    // A canvas is added, like the one showing, and is the one shown;
    // it is named by its field; something is drawn on it. Adding one and
    // deleting the one showing are in the Canvas menu, and not in the File
    // menu (the owner's wish, 4 December 2026); deleting, only where there
    // are several.
    assert_eq!(bench.front().open.as_ref().unwrap().canvas, 0);
    let menus = bench.front().menus();
    let in_menu = |title: &str, command: Command| {
        menus
            .iter()
            .find(|menu| menu.title == title)
            .unwrap()
            .items
            .iter()
            .find_map(|item| match item {
                Item::Entry(entry) if entry.command == command => Some(entry.enabled),
                _ => None,
            })
    };
    assert_eq!(in_menu("Canvas", Command::AddCanvas), Some(true));
    assert_eq!(in_menu("File", Command::AddCanvas), None);
    assert_eq!(in_menu("Canvas", Command::DeleteCanvas), Some(true));
    bench.run(Command::AddCanvas);
    bench.work();
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(open.canvas, 2);
    assert_eq!(open.loaded.document.canvases.len(), 3);
    assert_eq!(open.drawn.len(), 3);
    assert!(picture(bench.front()).is_some(), "the new canvas is drawn");
    assert_eq!(
        open.loaded.document.canvases[2].size,
        open.loaded.document.canvases[0].size
    );
    bench.front_mut().field_entered("canvas.name", "Appendix");
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(open.loaded.document.canvases[2].name, "Appendix");
    // A layer added to a canvas that is not showing, by the + beside its
    // name, goes on that canvas, which is shown then: only the canvas
    // showing lists its layers.
    let had = |bench: &Bench, canvas: usize| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[canvas]
            .layers
            .len()
    };
    let (first, here) = (had(&bench, 0), had(&bench, 2));
    bench.run(Command::AddLayer(0));
    bench.work();
    assert_eq!((had(&bench, 0), had(&bench, 2)), (first + 1, here));
    assert_eq!(bench.front().open.as_ref().unwrap().canvas, 0);
    bench.run(Command::Undo);
    bench.run(Command::Canvas(2));
    bench.work();
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(10.0, 10.0, 50.0, 50.0),
    }));
    bench.work();
    // Deleted, the window shows a canvas that is still there; undone,
    // it is back with what was on it.
    bench.run(Command::DeleteCanvas);
    bench.work();
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!((open.canvas, open.loaded.document.canvases.len()), (1, 2));
    assert!(picture(bench.front()).is_some());
    bench.run(Command::Undo);
    bench.work();
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(open.loaded.document.canvases.len(), 3);
    assert_eq!(open.loaded.document.canvases[2].graphics().count(), 1);
}

#[test]
fn a_layer_is_shown_printed_and_locked_by_the_marks_beside_its_name() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "layer-marks");
    let layer = |bench: &Bench, index: usize| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0].layers[index].clone()
    };
    assert!(layer(&bench, 1).visible && layer(&bench, 1).prints && !layer(&bench, 1).locked);
    // Each mark is one command, and one step to undo.
    bench.run(Command::Layer(1, LayerDo::Print(false)));
    assert!(!layer(&bench, 1).prints);
    bench.run(Command::Layer(1, LayerDo::Show(false)));
    bench.run(Command::Layer(1, LayerDo::Lock(true)));
    let now = layer(&bench, 1);
    assert!(!now.visible && now.locked);
    bench.work();
    // The marks are drawn for what the layer now is, and the row has no
    // buttons with words on them.
    painted(&mut bench, "sidebar-marks");
    for _ in 0..3 {
        bench.run(Command::Undo);
    }
    let back = layer(&bench, 1);
    assert!(back.visible && back.prints && !back.locked);
}

/// A layer unfolded in the sidebar lists its objects, the frontmost
/// first, each by its name or its kind and words; a click on one selects
/// it, and with Shift adds it (4 December 2026).
#[test]
fn a_layers_objects_are_listed_under_it_and_chosen_there() {
    use xilem::masonry::core::keyboard::Modifiers;
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "object-rows");
    let front = bench.app.front;
    bench.run(Command::Sidebar);
    let canvas = &bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0];
    let flow = canvas
        .layers
        .iter()
        .position(|layer| layer.graphics.iter().any(|graphic| graphic.id == 1))
        .unwrap();
    let titles: Vec<String> = canvas.layers[flow]
        .graphics
        .iter()
        .rev()
        .map(|graphic| crate::sidebar::object_title(graphic))
        .collect();
    assert!(titles.contains(&"start".to_owned()), "{titles:?}");
    assert!(titles.contains(&"check".to_owned()), "{titles:?}");
    assert!(titles.contains(&"Label: no".to_owned()), "{titles:?}");
    bench.run(Command::FoldLayer(flow));
    painted(&mut bench, "sidebar-objects");
    // A name too long for its row ends in "…" (the owner's wish, 4
    // December 2026); the whole of it is still the layer's.
    bench.run(Command::Layer(0, LayerDo::Activate));
    bench
        .front_mut()
        .set_as_typed("layer.name", "Notes on the flow, and on what is left to do");
    painted(&mut bench, "sidebar-long-name");
    driven(
        &mut bench,
        front,
        vec![Box::new(|harness| {
            let mut cut = None;
            harness.inspect_widgets(|widget| {
                if let Some(label) = widget.downcast::<diagrand_ui_kit::ElidedLabel>()
                    && label.inner().text().starts_with("Notes on the flow")
                {
                    cut = Some(label.inner().is_elided());
                }
            });
            assert_eq!(cut, Some(true), "the long name is not cut short");
        })],
    );
    driven(
        &mut bench,
        front,
        vec![
            click_words("start", 1, Modifiers::empty()),
            click_words("check", 1, Modifiers::SHIFT),
        ],
    );
    assert_eq!(bench.front().chosen(), [1, 2]);
    // Each chosen from its row is scrolled into sight: the view is asked
    // to show the last one's extent (the diamond, #2, at (80,180) 120×80).
    assert_eq!(
        bench.front().command.1,
        ViewCommand::Reveal(kurbo::Rect::new(80.0, 180.0, 200.0, 260.0))
    );
    driven(
        &mut bench,
        front,
        vec![click_words("start", 1, Modifiers::SHIFT)],
    );
    assert_eq!(bench.front().chosen(), [2]);
    // The second button on a row opens the canvas's own menu for what is
    // selected, the object chosen first as the canvas would choose it
    // (the owner's wish, 4 December 2026).
    driven(
        &mut bench,
        front,
        vec![press_words(
            "start",
            1,
            Modifiers::empty(),
            xilem::masonry::core::PointerButton::Secondary,
        )],
    );
    assert_eq!(bench.front().chosen(), [1]);
    let (at, _, about) = bench.front().context_menu.unwrap();
    assert_eq!(about, ContextOf::Drawing);
    assert!(at.x < SIDEBAR_WIDTH, "{at:?}");
    painted(&mut bench, "sidebar-object-menu");
    // The menu moves it to another layer, in one step (the owner's wish,
    // 4 December 2026).
    let layer_of = |bench: &Bench, id: i64| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .layers
            .iter()
            .position(|layer| layer.graphics.iter().any(|graphic| graphic.id == id))
            .unwrap()
    };
    let other = (flow + 1) % 2;
    bench.run(Command::MoveToLayer(other));
    assert_eq!(layer_of(&bench, 1), other);
    bench.run(Command::Undo);
    assert_eq!(layer_of(&bench, 1), flow);
    // What was chosen already stays so.
    bench.run(Command::ContextMenu { inside: None });
    bench.run(Command::Pick {
        graphic: 2,
        adding: true,
    });
    bench.run(Command::ObjectMenu {
        graphic: 2,
        at: kurbo::Point::new(50.0, 300.0),
    });
    assert_eq!(bench.front().chosen(), [1, 2]);
    assert!(bench.front().context_menu.is_some());

    // Folded again, they are not listed.
    bench.run(Command::FoldLayer(flow));
    assert!(bench.front().unfolded_layers.is_empty());
}

/// Rows of the sidebar dragged and let go: an object restacked or moved
/// to another layer or canvas, a layer or a canvas put in another place,
/// each in one step (the owner's design, 4 December 2026).
#[test]
fn rows_of_the_sidebar_are_dragged_to_other_places() {
    use crate::sidebar::SideRow;
    use diagrand_ui_kit::{DropPlace, Dropped};
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "drag-rows");
    let front = bench.app.front;
    bench.run(Command::Sidebar);
    let drop = |from: SideRow, onto: SideRow, place: DropPlace| {
        Command::DropRow(Dropped {
            from: from.key(),
            onto: onto.key(),
            place,
            copy: false,
        })
    };
    let copied = |from: SideRow, onto: SideRow, place: DropPlace| {
        Command::DropRow(Dropped {
            from: from.key(),
            onto: onto.key(),
            place,
            copy: true,
        })
    };
    let document = |bench: &Bench| bench.front().open.as_ref().unwrap().loaded.document.clone();
    let on = |bench: &Bench, layer: usize| -> Vec<i64> {
        document(bench).canvases[bench.front().open.as_ref().unwrap().canvas].layers[layer]
            .graphics
            .iter()
            .map(|graphic| graphic.id)
            .collect()
    };
    // "Notes" is layer 0, with #11; "Flow" layer 1, with #1 at its back.
    assert_eq!(on(&bench, 0), [11]);
    assert_eq!(on(&bench, 1)[0], 1);
    // #1 let go above #2 in the list: just in front of it.
    bench.run(drop(
        SideRow::Object(1),
        SideRow::Object(2),
        DropPlace::Before,
    ));
    let flow = on(&bench, 1);
    let at = |id: i64| flow.iter().position(|graphic| *graphic == id).unwrap();
    assert_eq!(at(1), at(2) + 1, "{flow:?}");
    // Below #2: just behind it.
    bench.run(drop(
        SideRow::Object(1),
        SideRow::Object(2),
        DropPlace::After,
    ));
    let flow = on(&bench, 1);
    let at = |id: i64| flow.iter().position(|graphic| *graphic == id).unwrap();
    assert_eq!(at(1) + 1, at(2), "{flow:?}");
    // Onto the layer "Notes": at its front.
    bench.run(drop(SideRow::Object(1), SideRow::Layer(0), DropPlace::Into));
    assert_eq!(on(&bench, 0), [11, 1]);
    bench.run(Command::Undo);
    assert_eq!(on(&bench, 0), [11]);
    // With Option held, a copy goes there and the original stays (the
    // owner's word, 4 December 2026): onto "Notes", and onto the other
    // canvas.
    bench.run(copied(
        SideRow::Object(1),
        SideRow::Layer(0),
        DropPlace::Into,
    ));
    let notes = on(&bench, 0);
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert_eq!(notes[0], 11);
    assert!(on(&bench, 1).contains(&1), "the original went");
    bench.run(Command::Undo);
    let there = document(&bench).canvases[1].graphics().count();
    bench.run(Command::Canvas(1));
    bench.run(Command::Layer(0, LayerDo::Lock(false)));
    bench.run(Command::Canvas(0));
    bench.run(copied(
        SideRow::Object(11),
        SideRow::Canvas(1),
        DropPlace::Into,
    ));
    assert_eq!(document(&bench).canvases[1].graphics().count(), there + 1);
    assert_eq!(on(&bench, 0), [11]);
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    // Into a group: the note #11 into the group @fail, #12.
    bench.run(drop(
        SideRow::Object(11),
        SideRow::Object(12),
        DropPlace::Into,
    ));
    assert!(on(&bench, 0).is_empty());
    assert!(
        document(&bench).canvases[0]
            .find(12)
            .unwrap()
            .members()
            .iter()
            .any(|member| member.id == 11)
    );
    bench.run(Command::Undo);
    // A layer onto the other canvas: moved there, in front of its layers.
    let layers_there = document(&bench).canvases[1].layers.len();
    bench.run(drop(SideRow::Layer(0), SideRow::Canvas(1), DropPlace::Into));
    assert_eq!(document(&bench).canvases[1].layers.len(), layers_there + 1);
    assert_eq!(document(&bench).canvases[0].layers.len(), 1);
    bench.run(Command::Undo);
    assert_eq!(on(&bench, 0), [11]);
    // A layer below another.
    bench.run(drop(SideRow::Layer(0), SideRow::Layer(1), DropPlace::After));
    assert_eq!(on(&bench, 1), [11]);
    bench.run(Command::Undo);
    // A canvas above the first: the canvas showing stays showing.
    let names = |bench: &Bench| -> Vec<String> {
        document(bench)
            .canvases
            .iter()
            .map(|canvas| canvas.name.clone())
            .collect()
    };
    let before = names(&bench);
    bench.run(drop(
        SideRow::Canvas(1),
        SideRow::Canvas(0),
        DropPlace::Before,
    ));
    let after = names(&bench);
    assert_eq!((&after[0], &after[1]), (&before[1], &before[0]));
    assert_eq!(bench.front().open.as_ref().unwrap().canvas, 1);
    bench.run(Command::Undo);
    bench.front_mut().turn_to(0);
    // An object onto another canvas's row, its one layer unlocked first:
    // moved there.
    bench.run(Command::Canvas(1));
    bench.run(Command::Layer(0, LayerDo::Lock(false)));
    bench.run(Command::Canvas(0));
    bench.run(drop(
        SideRow::Object(11),
        SideRow::Canvas(1),
        DropPlace::Into,
    ));
    assert!(on(&bench, 0).is_empty());
    assert!(
        document(&bench).canvases[1]
            .graphics()
            .any(|graphic| graphic.as_shape().is_some())
    );
    bench.run(Command::Undo);
    assert_eq!(on(&bench, 0), [11]);

    // And a whole drag with the pointer: the layer "Flow" unfolded, the
    // row of #1 ("start") pressed and let go on the top of #2's ("check"):
    // in front of it.
    bench.run(Command::FoldLayer(1));
    painted(&mut bench, "sidebar-before-drag");
    driven(
        &mut bench,
        front,
        vec![Box::new(|harness| {
            use xilem::masonry::core::PointerButton;
            let mut rows = std::collections::BTreeMap::new();
            harness.inspect_widgets(|widget| {
                if let Some(label) = widget.downcast::<diagrand_ui_kit::ElidedLabel>() {
                    rows.entry(label.inner().text().to_owned())
                        .or_insert(widget.ctx().bounding_box());
                }
            });
            let from = rows["start"].center();
            let onto = rows["check"].center() + kurbo::Vec2::new(0.0, -4.0);
            harness.mouse_move(from);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_move(from + kurbo::Vec2::new(0.0, 10.0));
            harness.mouse_move(onto);
            // Mid-drag: the row pale, its ghost at the pointer, and a line
            // where it would go (the owner saw nothing, 4 December 2026).
            let mid = harness.render();
            if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
                mid.save(Path::new(&directory).join("sidebar-mid-drag.png"))
                    .unwrap();
            }
            harness.mouse_button_release(Some(PointerButton::Primary));
        })],
    );
    let flow = on(&bench, 1);
    let at = |id: i64| flow.iter().position(|graphic| *graphic == id).unwrap();
    assert_eq!(at(1), at(2) + 1, "{flow:?}");
}

/// The sidebar's Search narrows its list, as it is typed, to the objects
/// whose name, kind, words or note hold the words, their layers and
/// groups unfolded to show them (Plan/10; 4 December 2026).
#[test]
fn the_sidebar_is_searched() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "search-rows");
    let front = bench.app.front;
    bench.run(Command::Sidebar);
    let rows = |bench: &mut Bench| -> Vec<String> {
        let found = Arc::new(std::sync::Mutex::new(Vec::new()));
        let into = found.clone();
        driven(
            bench,
            front,
            vec![Box::new(move |harness| {
                harness.inspect_widgets(|widget| {
                    if let Some(label) = widget.downcast::<diagrand_ui_kit::ElidedLabel>()
                        && widget.ctx().bounding_box().x0 < SIDEBAR_WIDTH
                    {
                        into.lock().unwrap().push(label.inner().text().to_owned());
                    }
                });
            })],
        );
        found.lock().unwrap().clone()
    };
    let all = rows(&mut bench);
    assert!(!all.contains(&"save".to_owned()), "folded: {all:?}");
    // Typed, before Return: the layer with "save" in it unfolded to it,
    // and nothing else of it listed.
    bench
        .front_mut()
        .field_typed(WindowSetting::Search.name(), "SAVE".to_owned());
    let narrowed = rows(&mut bench);
    assert!(narrowed.contains(&"save".to_owned()), "{narrowed:?}");
    assert!(!narrowed.contains(&"check".to_owned()), "{narrowed:?}");
    painted(&mut bench, "sidebar-searched");
    // In a group: the group, and in it what holds the words.
    bench
        .front_mut()
        .field_typed(WindowSetting::Search.name(), "show error".to_owned());
    let in_group = rows(&mut bench);
    assert!(in_group.contains(&"fail".to_owned()), "{in_group:?}");
    assert!(
        in_group.contains(&"Rectangle: Show error".to_owned()),
        "{in_group:?}"
    );
    assert!(!in_group.contains(&"Circle: !".to_owned()), "{in_group:?}");
    // Given as the field loses the keys, and then emptied: everything
    // again, folded as it was.
    bench
        .front_mut()
        .field_focus(WindowSetting::Search.name(), false);
    assert_eq!(bench.front().search, "show error");
    bench
        .front_mut()
        .set_as_typed(WindowSetting::Search.name(), "");
    assert_eq!(rows(&mut bench), all);
}

/// The search finds a word anywhere in an object's words, whatever its
/// style, and not only in as many of them as the object's row shows (the
/// owner could not find "bold" in the showcase's "Ordinary words in a
/// shape: some bold, …", 5 December 2026): a row has the first 24
/// characters, and the row of an object with a name none of them.
#[test]
fn the_search_finds_words_its_rows_do_not_show() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "search-words");
    bench.run(Command::Sidebar);
    // A shape with a name, whose row is its name, and one without.
    for (id, words) in [
        (1, "Ordinary words in a shape: some bold, some italic"),
        (
            3,
            "A long line of words that ends, a good way on, with underlined",
        ),
    ] {
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![id])));
        bench.run(Command::Set("text", Setting::To(words)));
        bench.run(Command::Format(TextFormat::Bold));
    }
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(Vec::new())));
    let listed = |bench: &mut Bench, query: &str| -> Vec<i64> {
        bench
            .front_mut()
            .field_typed(WindowSetting::Search.name(), query.to_owned());
        let win = bench.front();
        let open = win.open.as_ref().unwrap();
        let query = query.to_lowercase();
        open.loaded.document.canvases[open.canvas]
            .graphics()
            .filter(|graphic| crate::sidebar::found(graphic, &query))
            .map(|graphic| graphic.id)
            .collect()
    };
    assert!(listed(&mut bench, "italic").contains(&1));
    assert!(listed(&mut bench, "some BOLD").contains(&1));
    assert!(listed(&mut bench, "underlined").contains(&3));
    assert!(!listed(&mut bench, "underlined").contains(&1));
    painted(&mut bench, "sidebar-searched-words");
    // The showcase's own shape, where the owner looked: words of several
    // styles, each found.
    let file = diagrand_engine::example::showcase();
    let document = diagrand_model::Document::from_plist(&file.data)
        .unwrap()
        .document;
    for word in ["ordinary", "bold", "italic", "underlined"] {
        let holding = document
            .canvases
            .iter()
            .flat_map(|canvas| canvas.graphics())
            .filter(|graphic| crate::sidebar::found(graphic, word))
            .count();
        assert!(holding >= 1, "{word} is in the showcase");
    }
}

#[test]
fn a_label_is_chosen_from_its_row() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "label-row");
    bench.run(Command::Sidebar);
    let flow = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .layers
        .iter()
        .position(|layer| layer.graphics.iter().any(|graphic| graphic.id == 9))
        .unwrap();
    bench.run(Command::FoldLayer(flow));
    bench.run(Command::Pick {
        graphic: 9,
        adding: false,
    });
    // Selected, and marked so in its row (the owner found a label's row
    // could not be chosen, 4 December 2026: it was, and was not marked).
    assert_eq!(bench.front().selected(), [9]);
    painted(&mut bench, "sidebar-label-chosen");
}

/// The menu of the second button offers to move what is selected to each
/// other layer of the canvas, a locked one greyed (the owner's word, 4
/// December 2026).
#[test]
fn the_menu_moves_to_every_other_layer() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "move-to-layers");
    let front = bench.app.front;
    // Five layers: the two there were and three more, one hidden and one
    // locked.
    for _ in 0..3 {
        bench.run(Command::AddLayer(0));
    }
    bench.run(Command::Layer(0, LayerDo::Show(false)));
    bench.run(Command::Layer(1, LayerDo::Lock(true)));
    let layers = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .layers
        .len();
    assert_eq!(layers, 5);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    bench
        .front_mut()
        .pressed(Report::Context(kurbo::Point::new(300.0, 200.0)));
    painted(&mut bench, "context-menu-layers");
    let rows = Arc::new(std::sync::Mutex::new(Vec::new()));
    let into = rows.clone();
    driven(
        &mut bench,
        front,
        vec![Box::new(move |harness| {
            harness.inspect_widgets(|widget| {
                if let Some(label) = widget.downcast::<diagrand_ui_kit::ElidedLabel>()
                    && label.inner().text().starts_with("Move to Layer")
                {
                    into.lock().unwrap().push(label.inner().text().to_owned());
                }
            });
        })],
    );
    let rows = rows.lock().unwrap().clone();
    // Every layer but the one it is on.
    assert_eq!(rows.len(), layers - 1, "{rows:?}");
}

/// A group's row unfolds to list what is in it, each chosen from its own
/// row; and an object is renamed in its row by a double click, as a
/// canvas or a layer is (4 December 2026).
#[test]
fn groups_unfold_and_objects_are_renamed_in_their_rows() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, Modifiers, NamedKey};
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "group-rows");
    let front = bench.app.front;
    bench.run(Command::Sidebar);
    let flow = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .layers
        .iter()
        .position(|layer| layer.graphics.iter().any(|graphic| graphic.id == 12))
        .unwrap();
    bench.run(Command::FoldLayer(flow));
    bench.run(Command::FoldGroup(12));
    painted(&mut bench, "sidebar-group-unfolded");
    // #13, the circle in the group @fail, chosen from its row.
    driven(
        &mut bench,
        front,
        vec![click_words("Circle: !", 1, Modifiers::empty())],
    );
    assert_eq!(bench.front().chosen(), [13]);
    // Renamed there: a double click, a name typed, Return.
    driven(&mut bench, front, vec![double_click_words("Circle: !")]);
    assert_eq!(bench.front().renaming, Some(Renaming::Object(13)));
    driven(
        &mut bench,
        front,
        vec![
            Box::new(|harness| harness.keyboard_type_chars("alert")),
            Box::new(|harness| {
                harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
                    state: KeyState::Down,
                    key: Key::Named(NamedKey::Enter),
                    ..KeyboardEvent::default()
                }));
            }),
        ],
    );
    assert_eq!(read_property(&bench, 13, "name"), "alert");
    assert_eq!(bench.front().renaming, None);
    // Folded again, its members are not listed.
    bench.run(Command::FoldGroup(12));
    assert!(bench.front().unfolded_groups.is_empty());
}

/// Something selected on the canvas has its layer marked in the sidebar,
/// that layer unfolded and its own row marked (the owner's wish, 4
/// December 2026). The layer new things go on is unchanged.
#[test]
fn what_is_selected_is_marked_in_the_sidebar() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "marked-rows");
    bench.run(Command::Sidebar);
    let canvas = || {
        let open = bench.front().open.as_ref().unwrap();
        (
            open.loaded.document.canvases[0].active_layer,
            open.loaded.document.canvases[0]
                .layers
                .iter()
                .position(|layer| layer.graphics.iter().any(|g| g.id == 2))
                .unwrap(),
        )
    };
    let (active, flow) = canvas();
    assert_ne!(
        active, flow,
        "the shape is on another layer than the one in hand"
    );
    assert!(bench.front().unfolded_layers.is_empty());
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2])));
    assert!(bench.front().unfolded_layers.contains(&flow));
    painted(&mut bench, "sidebar-selection-marked");
    let edited = bench.front().open.as_ref().unwrap().edited();
    assert!(!edited, "choosing changed the document");
    // Taking another layer in hand is no step to undo, and no change to
    // save for (the owner's word, 4 December 2026).
    bench.run(Command::Layer(flow, LayerDo::Activate));
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(open.loaded.document.canvases[0].active_layer, flow);
    assert!(!open.session.can_undo());
    assert!(!open.edited());
    bench.run(Command::Layer(active, LayerDo::Activate));
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(open.loaded.document.canvases[0].active_layer, active);
}

/// A canvas's name pressed with the second button shows that canvas and a
/// menu that deletes it; the sidebar has no button for that now, nor marks
/// the layer in hand but by its band (the owner's wishes, 4 December 2026).
#[test]
fn a_canvas_is_deleted_from_the_menu_of_its_name() {
    use xilem::masonry::core::PointerButton;
    use xilem::masonry::core::keyboard::Modifiers;
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "canvas-menu");
    let front = bench.app.front;
    bench.run(Command::Sidebar);
    let count = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases
            .len()
    };
    let before = count(&bench);
    assert!(before > 1);
    painted(&mut bench, "sidebar-plain");
    driven(
        &mut bench,
        front,
        vec![press_words(
            "Legend",
            1,
            Modifiers::empty(),
            PointerButton::Secondary,
        )],
    );
    // The canvas showing stays, and the menu is about the one pressed on.
    assert_eq!(bench.front().open.as_ref().unwrap().canvas, 0);
    let (at, _, about) = bench.front().context_menu.unwrap();
    assert_eq!(about, ContextOf::Canvas(1));
    assert!(at.x < SIDEBAR_WIDTH, "{at:?}");
    painted(&mut bench, "sidebar-canvas-menu");
    let name = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[open.canvas].name.clone()
    };
    bench.run(Command::DeleteCanvasAt(1));
    bench.work();
    assert_eq!(count(&bench), before - 1);
    assert!(bench.front().context_menu.is_none());
    assert_eq!(name(&bench), "Flow");

    // One before the canvas showing taken away, that canvas is still shown.
    bench.run(Command::Undo);
    bench.run(Command::Canvas(1));
    assert_eq!(name(&bench), "Legend");
    bench.run(Command::DeleteCanvasAt(0));
    bench.work();
    assert_eq!(name(&bench), "Legend");
}

/// A double click on a canvas's or a layer's name in the sidebar makes
/// it a field there, with the keys; Return gives the name, and the field
/// goes (the owner's design, 4 December 2026).
#[test]
fn canvases_and_layers_are_renamed_in_their_rows() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "rename-rows");
    let front = bench.app.front;
    bench.run(Command::Sidebar);
    let canvas_name = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .name
            .clone()
    };
    let return_key = || {
        TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Enter),
            ..KeyboardEvent::default()
        })
    };
    assert_eq!(canvas_name(&bench), "Flow");
    driven(&mut bench, front, vec![double_click_words("Flow")]);
    assert_eq!(bench.front().renaming, Some(Renaming::Canvas));
    painted(&mut bench, "sidebar-renaming");
    // The field has the keys at once, its words all selected: what is
    // typed takes their place.
    driven(
        &mut bench,
        front,
        vec![
            Box::new(|harness| harness.keyboard_type_chars("Flowchart")),
            Box::new(move |harness| {
                harness.process_text_event(return_key());
            }),
        ],
    );
    assert_eq!(canvas_name(&bench), "Flowchart");
    assert_eq!(bench.front().renaming, None);
    assert_eq!(bench.front().keys, Keys::Commands);

    // The layer in hand the same way; one undo takes its name back.
    let layer = |bench: &Bench| {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        canvas.layers[canvas.active_layer].name.clone()
    };
    let was = layer(&bench);
    let shown: &'static str = Box::leak(was.clone().into_boxed_str());
    driven(&mut bench, front, vec![double_click_words(shown)]);
    assert_eq!(bench.front().renaming, Some(Renaming::Layer));
    driven(
        &mut bench,
        front,
        vec![
            Box::new(|harness| harness.keyboard_type_chars("Steps")),
            Box::new(move |harness| {
                harness.process_text_event(return_key());
            }),
        ],
    );
    assert_eq!(layer(&bench), "Steps");
    bench.run(Command::Undo);
    assert_eq!(layer(&bench), was);

    // Escape leaves the name as it was, whatever was typed.
    let escape = || {
        TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        })
    };
    driven(&mut bench, front, vec![double_click_words(shown)]);
    driven(
        &mut bench,
        front,
        vec![
            Box::new(|harness| harness.keyboard_type_chars("Never")),
            Box::new(move |harness| {
                harness.process_text_event(escape());
            }),
        ],
    );
    assert_eq!(bench.front().renaming, None);
    assert_eq!(bench.front().keys, Keys::Commands);
    assert_eq!(layer(&bench), was);
    // Nor does the field's going, which loses it the keys, give it.
    bench.front_mut().field_focus("layer.name", false);
    assert_eq!(layer(&bench), was);
    // There are no fields for names below the list any more.
    painted(&mut bench, "sidebar-after-renaming");
}

/// A layer is deleted from the menu of its name, which need not be the
/// layer in hand; there are no buttons under the list (the owner's wish, 4
/// December 2026: "this ugly layer editing space at the bottom").
#[test]
fn a_layer_is_deleted_from_the_menu_of_its_name() {
    use xilem::masonry::core::PointerButton;
    use xilem::masonry::core::keyboard::Modifiers;
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "layer-menu");
    let front = bench.app.front;
    bench.run(Command::Sidebar);
    let layers = |bench: &Bench| -> Vec<String> {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[open.canvas]
            .layers
            .iter()
            .map(|layer| layer.name.clone())
            .collect()
    };
    assert_eq!(layers(&bench), ["Notes", "Flow"]);
    let in_hand = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .active_layer;
    driven(
        &mut bench,
        front,
        vec![press_words(
            "Notes",
            1,
            Modifiers::empty(),
            PointerButton::Secondary,
        )],
    );
    let (_, _, about) = bench.front().context_menu.unwrap();
    assert_eq!(about, ContextOf::Layer(0));
    assert_eq!(
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .active_layer,
        in_hand,
        "the layer in hand stays"
    );
    painted(&mut bench, "sidebar-layer-menu");
    bench.run(Command::DeleteLayer(0));
    assert_eq!(layers(&bench), ["Flow"]);
    assert!(bench.front().context_menu.is_none());
    // With one layer left, the menu offers it greyed.
    bench.run(Command::SidebarMenu {
        about: ContextOf::Layer(0),
        at: kurbo::Point::new(40.0, 120.0),
    });
    painted(&mut bench, "sidebar-layer-menu-last");
    bench.run(Command::DeleteLayer(0));
    assert_eq!(layers(&bench), ["Flow"], "a canvas keeps a layer");
}

/// A line with no name of its own is called by what it joins, in the
/// sidebar and in Check Diagram (the owner's wish, 4 December 2026).
#[test]
fn a_line_is_called_by_what_it_joins() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "line-titles");
    let title = |bench: &Bench, id: i64| {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        crate::sidebar::object_title_on(canvas.find(id).unwrap(), canvas)
    };
    assert_eq!(title(&bench, 5), "Line: start → check");
    // A free end is said by nothing; a line free at both, by its kind.
    bench.front_mut().change(&Change::SetLineEnd {
        canvas: 0,
        line: 5,
        head: false,
        to: diagrand_engine::session::EndPlace::Free(kurbo::Point::new(10.0, 10.0)),
    });
    assert_eq!(title(&bench, 5), "Line: → check");
    bench.front_mut().change(&Change::SetLineEnd {
        canvas: 0,
        line: 5,
        head: true,
        to: diagrand_engine::session::EndPlace::Free(kurbo::Point::new(90.0, 10.0)),
    });
    assert_eq!(title(&bench, 5), "Line");
    // A shape is called as before.
    assert_eq!(title(&bench, 1), "start");
}
