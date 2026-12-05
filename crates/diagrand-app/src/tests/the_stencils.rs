//! The stencil library: the fifth panel at the right of the window.

use super::*;

/// The graphics at the top of the canvas showing.
fn on_canvas(bench: &Bench) -> Vec<i64> {
    let open = bench.front().open.as_ref().unwrap();
    open.loaded.document.canvases[open.canvas]
        .graphics()
        .map(|graphic| graphic.id)
        .collect()
}

fn selection(bench: &Bench) -> Vec<i64> {
    bench.front().open.as_ref().unwrap().selection.clone()
}

/// The names of the pieces showing, group by group.
fn showing(bench: &Bench) -> Vec<(String, Vec<String>)> {
    bench
        .front()
        .stencil_pieces()
        .into_iter()
        .map(|shown| {
            (
                shown.title,
                shown
                    .pieces
                    .into_iter()
                    .map(|(_, piece)| piece.name)
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn the_fifth_button_opens_the_stencil_library_with_a_picture_of_every_piece() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-open");
    assert_eq!(bench.front().tab, Tab::Object);
    bench.run(Command::InspectorTab(Tab::Stencils));
    assert!(bench.front().inspector);
    assert_eq!(bench.front().tab, Tab::Stencils);
    // The worker reads the library and draws the pieces showing: those of
    // the first stencil, and no others.
    assert!(bench.work() >= 2);
    let panel = &bench.front().stencils;
    let names: Vec<&str> = panel.library.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Shapes", "Flowchart", "UML", "Network"]);
    assert_eq!(panel.categories(), ["Diagrand"]);
    let shapes = panel.library[0].pieces().len();
    assert_eq!(panel.pictures.len(), shapes);
    assert!(panel.pictures.values().all(Option::is_some));
    let groups = showing(&bench);
    assert_eq!(groups[0].0, "Shapes");
    assert_eq!(groups[1].0, "Lines");
    assert_eq!(groups[0].1[0], "Rectangle");

    // It is painted: the panel has the pieces' pictures in it, which the
    // inspector's Object tab has not there.
    let stencils = painted(&mut bench, "stencils");
    bench.run(Command::InspectorTab(Tab::Object));
    let object = painted(&mut bench, "stencils-object-tab");
    let differing = (0..600)
        .filter(|&y| (700..900).any(|x| stencils.at(x, y) != object.at(x, y)))
        .count();
    assert!(differing > 200, "{differing}");
    // Pressed again, the button hides the panel, as the others do.
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.run(Command::InspectorTab(Tab::Stencils));
    assert!(!bench.front().inspector);
}

#[test]
fn a_piece_taken_in_hand_is_put_where_the_pointer_lets_it_go() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-place");
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    let before = on_canvas(&bench);
    let (uml, class) = {
        let panel = &bench.front().stencils;
        let uml = panel
            .library
            .iter()
            .position(|one| one.name == "UML")
            .unwrap();
        (uml, panel.library[uml].piece("Class").unwrap())
    };
    let take = Command::Stencils(StencilDo::Take(PieceKey {
        stencil: uml,
        canvas: class.canvas,
        id: class.id,
    }));

    // Taken in hand, it is the tool: the canvas is told how large it is,
    // and the panel stays, a piece having no style for an inspector.
    assert_eq!(bench.front().placing_size(), None);
    bench.run(take);
    assert_eq!(bench.front().tool, Mode::Place);
    assert_eq!(
        bench.front().placing_size(),
        Some((class.size.width, class.size.height))
    );
    assert_eq!(bench.front().tab, Tab::Stencils);
    assert_eq!(on_canvas(&bench), before, "nothing is placed yet");
    painted(&mut bench, "stencils-in-hand");

    // As the pointer goes over the canvas the piece is shown where it
    // would be put, and the document is not touched.
    let at = diagrand_model::Point::new(400.0, 300.0);
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::Place { at })));
    bench.work();
    let open = bench.front().open.as_ref().unwrap();
    let tried = open.tried.as_ref().expect("the piece is shown");
    assert_eq!(tried.canvases[0].graphics().count(), before.len() + 1);
    assert_eq!(on_canvas(&bench), before);
    // Gone from over the canvas, it is shown no longer.
    bench.front_mut().pressed(Report::Trying(None));
    assert!(bench.front().open.as_ref().unwrap().tried.is_none());

    // Let go there, it is put there: at its own size, with no name,
    // selected, and the selection tool is back in hand.
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::Place { at })));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Place { at }));
    bench.work();
    let after = on_canvas(&bench);
    let made: Vec<i64> = after
        .iter()
        .copied()
        .filter(|id| !before.contains(id))
        .collect();
    assert_eq!(made.len(), 1);
    assert_eq!(selection(&bench), made);
    let placed = where_is(&bench, made[0]);
    assert_eq!((placed.x, placed.y), (400.0, 300.0));
    assert_eq!(
        (placed.width, placed.height),
        (class.size.width, class.size.height)
    );
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(
        open.loaded.document.canvases[0].find(made[0]).unwrap().name,
        None
    );
    assert!(open.tried.is_none());
    assert_eq!(bench.front().tool, Mode::Select);
    assert_eq!(bench.front().placing_size(), None);
    // One step to undo.
    bench.run(Command::Undo);
    assert_eq!(on_canvas(&bench), before);

    // With nothing in hand, such news from the canvas places nothing.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Place { at }));
    assert_eq!(on_canvas(&bench), before);

    // A piece in hand is let go of by taking it again, by another tool,
    // and by Escape, which is the selection tool's key while one is held.
    let escape = |bench: &Bench| {
        bench
            .front()
            .keys(MenuStyle::InWindow, &bench.front().menus())
            .into_iter()
            .find(|binding| binding.shortcut == Shortcut::plain(KeyName::Escape))
            .map(|binding| binding.command)
    };
    assert_eq!(escape(&bench), None);
    bench.run(take);
    assert_eq!(escape(&bench), Some(Command::Select));
    bench.run(take);
    assert_eq!(bench.front().tool, Mode::Select);
    bench.run(take);
    bench.run(Command::DrawLine);
    assert_eq!(bench.front().tool, Mode::Line);
    assert!(bench.front().stencils.in_hand.is_none());
    bench.run(take);
    bench.run(Command::Select);
    assert_eq!(bench.front().placing_size(), None);

    // A piece that is not there is not taken.
    for (stencil, id) in [(uml, 9999), (99, 1)] {
        bench.run(Command::Stencils(StencilDo::Take(PieceKey {
            stencil,
            canvas: 0,
            id,
        })));
    }
    assert_eq!(bench.front().tool, Mode::Select);
}

/// The two halves of a piece dragged from the panel to the canvas, each
/// with the pointer on the window as it is built: a press on a tile, as
/// it goes down, takes the piece in hand; and the canvas, with a piece in
/// hand, puts it where the pointer is let go though it was never pressed
/// there. (What joins them, the window built again while the button is
/// held, no test of ours can do.)
#[test]
fn a_press_on_a_tile_takes_its_piece_and_a_release_on_the_canvas_puts_it_down() {
    use xilem::masonry::core::PointerButton;
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-drag");
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    let before = on_canvas(&bench);
    let front = bench.app.front;
    // The first tile is the first picture in the window: the sidebar,
    // which has pictures of layers, is closed.
    driven(
        &mut bench,
        front,
        vec![Box::new(|harness| {
            let mut tile = None;
            harness.inspect_widgets(|widget| {
                if tile.is_none()
                    && widget
                        .downcast::<xilem::masonry::widgets::Image>()
                        .is_some()
                {
                    tile = Some(widget.ctx().bounding_box().center());
                }
            });
            harness.mouse_move(tile.expect("a tile with its picture"));
            // The piece is in hand as the press goes down.
            harness.mouse_button_press(Some(PointerButton::Primary));
        })],
    );
    assert_eq!(bench.front().tool, Mode::Place);
    let InHand { key, size, .. } = bench
        .front()
        .stencils
        .in_hand
        .clone()
        .expect("a piece in hand");
    assert_eq!(key.stencil, 0, "of the stencil unfolded, Shapes");
    assert_eq!(size, (110.0, 70.0), "its first piece, the rectangle");
    painted(&mut bench, "stencils-tile-held");
    assert_eq!(on_canvas(&bench), before);

    // The pointer comes over the canvas with the button still held, and
    // is let go there.
    driven(
        &mut bench,
        front,
        vec![Box::new(|harness| {
            let mut canvas = None;
            harness.inspect_widgets(|widget| {
                if widget.downcast::<crate::canvas::DiagramWidget>().is_some() {
                    canvas = Some(widget.ctx().bounding_box().center());
                }
            });
            let middle = canvas.expect("the canvas");
            harness.mouse_move(middle);
            harness.mouse_button_release(Some(PointerButton::Primary));
        })],
    );
    bench.work();
    let after = on_canvas(&bench);
    assert_eq!(after.len(), before.len() + 1);
    let made = selection(&bench);
    assert_eq!(made.len(), 1);
    let placed = where_is(&bench, made[0]);
    assert_eq!((placed.width, placed.height), (110.0, 70.0));
    assert_eq!(bench.front().tool, Mode::Select);
    painted(&mut bench, "stencils-placed");
}

#[test]
fn one_stencil_at_most_is_open_and_it_is_folded_and_searched() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-choose");
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    // The first is open to begin with. Opening another closes it; the
    // one open, pressed, is closed, and then none is and no pieces show.
    assert_eq!(bench.front().stencils.unfolded, Some(0));
    bench.run(Command::Stencils(StencilDo::Unfold(3)));
    assert_eq!(bench.front().stencils.unfolded, Some(3));
    assert_eq!(showing(&bench)[0].0, "Network");
    bench.run(Command::Stencils(StencilDo::Unfold(3)));
    assert_eq!(bench.front().stencils.unfolded, None);
    assert!(showing(&bench).is_empty());
    bench.run(Command::Stencils(StencilDo::Unfold(99)));
    assert_eq!(bench.front().stencils.unfolded, None);
    // With none open there is none to edit, nor to copy.
    bench.run(Command::Stencils(StencilDo::EditCopy));
    bench.run(Command::Stencils(StencilDo::Edit));
    bench.app.settle();
    assert_eq!(bench.app.windows.len(), 1);
    painted(&mut bench, "stencils-none-open");
    bench.work();
    bench.run(Command::Stencils(StencilDo::Unfold(2)));
    assert_eq!(bench.work(), 1, "the pictures of the stencil now showing");
    let groups = showing(&bench);
    let titles: Vec<&str> = groups.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(titles, ["Classes", "Use cases", "States", "Relations"]);
    assert!(groups[1].1.contains(&"Actor".to_owned()));
    // Chosen again, nothing more is asked for.
    bench.run(Command::Stencils(StencilDo::Unfold(0)));
    bench.work();
    bench.run(Command::Stencils(StencilDo::Unfold(2)));
    assert_eq!(bench.work(), 0);

    // A canvas of it is folded away, and shown again.
    bench.run(Command::Stencils(StencilDo::FoldSection(1)));
    assert!(showing(&bench)[1].1.is_empty());
    bench.run(Command::Stencils(StencilDo::FoldSection(1)));
    assert!(!showing(&bench)[1].1.is_empty());
    // A category's stencils are folded away: the list has only its name.
    bench.run(Command::Stencils(StencilDo::FoldCategory(0)));
    assert!(bench.front().stencils.folded_categories.contains(&0));
    bench.run(Command::Stencils(StencilDo::FoldCategory(0)));
    assert!(bench.front().stencils.folded_categories.is_empty());

    // Searching narrows to pieces of every stencil, as it is typed.
    let field = WindowSetting::StencilSearch.name();
    bench.front_mut().field_focus(field, true);
    bench.front_mut().field_typed(field, "decis".to_owned());
    let found = showing(&bench);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "1 piece found");
    assert_eq!(found[0].1, ["Decision"]);
    // Its picture is asked for as it is typed, not only at Return.
    assert_eq!(bench.work(), 1);
    let (key, _) = bench.front().stencil_pieces()[0].pieces[0].clone();
    assert!(bench.front().stencils.pictures[&key].is_some());
    bench.front_mut().field_entered(field, "database");
    assert_eq!(bench.front().stencils.search, "database");
    let found = showing(&bench);
    assert_eq!(
        found[0].1,
        ["Database", "Database"],
        "one in Flowchart, one in Network"
    );
    bench.work();
    painted(&mut bench, "stencils-searched");
    // What was found is taken in hand and placed as any piece is.
    let before = on_canvas(&bench).len();
    let (key, _) = bench.front().stencil_pieces()[0].pieces[0].clone();
    bench.run(Command::Stencils(StencilDo::Take(key)));
    bench.front_mut().pressed(Report::Done(Gesture::Place {
        at: diagrand_model::Point::new(300.0, 300.0),
    }));
    assert_eq!(on_canvas(&bench).len(), before + 1);
    // With nothing typed, the stencil open shows again.
    bench.front_mut().field_entered(field, "");
    assert_eq!(showing(&bench).len(), 4);
}

#[test]
fn a_persons_own_stencils_are_read_from_their_folder_and_edited_as_documents() {
    let folder = std::env::temp_dir().join(format!("diagrand-app-stencils-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("Mine")).unwrap();
    let flowchart = diagrand_engine::stencil::standard().remove(1);
    let file = folder.join("Mine/Boxes.gstencil");
    diagrand_format::graffle::write_graffle_file(&flowchart.file, &file).unwrap();
    std::fs::write(folder.join("Broken.gstencil"), b"no stencil").unwrap();

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-own");
    bench.front_mut().stencils.folder = Some(folder.clone());
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    let panel = &bench.front().stencils;
    assert_eq!(panel.categories(), ["Diagrand", "Mine"]);
    assert_eq!(panel.unread, 1);
    let own = panel.library.len() - 1;
    assert_eq!(panel.library[own].name, "Boxes");
    bench.run(Command::Stencils(StencilDo::Unfold(own)));
    bench.work();
    assert_eq!(showing(&bench)[0].1[1], "Process");
    painted(&mut bench, "stencils-own");

    // Opened again, the same library is the same: what was drawn is kept.
    let drawn = bench.front().stencils.pictures.len();
    bench.run(Command::InspectorTab(Tab::Object));
    bench.run(Command::InspectorTab(Tab::Stencils));
    assert_eq!(bench.work(), 1, "only the reading");
    assert_eq!(bench.front().stencils.pictures.len(), drawn);
    assert_eq!(bench.front().stencils.unfolded, Some(own));

    // The mark beside its name opens a menu; Edit Stencil opens its file
    // in a window of its own, as any document.
    bench.run(Command::SidebarMenu {
        about: ContextOf::Stencil,
        at: kurbo::Point::new(800.0, 200.0),
    });
    assert!(bench.front().context_menu.is_some());
    painted(&mut bench, "stencils-menu");
    bench.run(Command::Stencils(StencilDo::Edit));
    bench.work();
    bench.app.settle();
    bench.work();
    assert_eq!(bench.app.windows.len(), 2);
    let edited = bench.app.windows[1].open.as_ref().unwrap();
    assert_eq!(edited.loaded.path.as_deref(), Some(file.as_path()));
    assert_eq!(edited.loaded.document.canvases[0].name, "Flowchart");

    // Edit a Copy opens one with no file, named as a stencil; of one that
    // comes with the program too, which has no file to edit.
    let first = bench.app.windows[0].id;
    bench
        .app
        .run(first, Command::Stencils(StencilDo::Unfold(0)));
    bench.app.run(first, Command::Stencils(StencilDo::Edit));
    bench.work();
    bench.app.settle();
    assert_eq!(bench.app.windows.len(), 2, "Shapes has no file");
    bench.app.run(first, Command::Stencils(StencilDo::EditCopy));
    bench.app.settle();
    bench.work();
    assert_eq!(bench.app.windows.len(), 3);
    let copy = bench.app.windows[2].open.as_ref().unwrap();
    assert_eq!(copy.loaded.path, None);
    assert_eq!(copy.loaded.name, "Shapes copy.gstencil");
    assert_eq!(copy.loaded.document.canvases[1].name, "Lines");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_stencil_from_a_file_is_added_to_a_persons_own_and_shown() {
    let scratch =
        std::env::temp_dir().join(format!("diagrand-app-add-stencil-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    // A stencil as a friend might send it, and a folder not yet made.
    let network = diagrand_engine::stencil::standard().remove(3);
    let sent = scratch.join("Machines.gstencil");
    diagrand_format::graffle::write_graffle_file(&network.file, &sent).unwrap();
    let folder = scratch.join("stencils");

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-add");
    bench.front_mut().stencils.folder = Some(folder.clone());
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    assert_eq!(bench.front().stencils.library.len(), 4);
    // Searching and with its category folded, so that it would not show.
    bench.run(Command::Stencils(StencilDo::FoldCategory(0)));
    let field = WindowSetting::StencilSearch.name();
    bench.front_mut().field_focus(field, true);
    bench.front_mut().field_entered(field, "arrow");
    bench.front_mut().field_focus(field, false);

    // The dialog's answer: the file is copied into the folder, the
    // library read again, and the new stencil is the one showing.
    bench.heard(Reply::Chosen(Purpose::InstallStencil, Some(sent.clone())));
    bench.work();
    let added = folder.join("Machines.gstencil");
    assert_eq!(
        std::fs::read(&added).unwrap(),
        std::fs::read(&sent).unwrap()
    );
    let panel = &bench.front().stencils;
    assert_eq!(panel.library.len(), 5);
    assert_eq!(panel.categories(), ["Diagrand", "Miscellaneous"]);
    assert_eq!(panel.library[panel.unfolded.unwrap()].name, "Machines");
    assert_eq!(
        panel.library[panel.unfolded.unwrap()].path.as_deref(),
        Some(added.as_path())
    );
    assert_eq!(panel.search, "");
    assert!(!panel.folded_categories.contains(&1));
    assert_eq!(
        bench.front().news.as_deref(),
        Some("Added Machines to your stencils")
    );
    assert_eq!(showing(&bench)[0].1[0], "Server");
    // Its pieces have their pictures.
    let (key, _) = bench.front().stencil_pieces()[0].pieces[0].clone();
    assert!(bench.front().stencils.pictures[&key].is_some());
    painted(&mut bench, "stencils-added");

    // Added again, it is there already and nothing more is written.
    bench.run(Command::Stencils(StencilDo::Unfold(0)));
    bench.heard(Reply::Chosen(Purpose::InstallStencil, Some(sent.clone())));
    bench.work();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    let panel = &bench.front().stencils;
    assert_eq!(panel.library[panel.unfolded.unwrap()].name, "Machines");
    assert_eq!(
        bench.front().news.as_deref(),
        Some("Machines is among your stencils already")
    );

    // What is no stencil says so, and nothing is added. A dialog put
    // away does nothing.
    let letter = scratch.join("Letter.gstencil");
    std::fs::write(&letter, b"Dear friend").unwrap();
    bench.heard(Reply::Chosen(Purpose::InstallStencil, Some(letter)));
    bench.work();
    let message = bench.front().message.clone().unwrap();
    assert!(
        message.starts_with("cannot add Letter.gstencil to your stencils: "),
        "{message}"
    );
    bench.heard(Reply::Chosen(Purpose::InstallStencil, None));
    assert_eq!(bench.work(), 0);
    assert_eq!(bench.front().stencils.library.len(), 5);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    std::fs::remove_dir_all(&scratch).unwrap();
}

/// OmniGraffle's own stencils in the panel, read where it is installed
/// (and nothing held where it is not): every one is listed under its
/// folder's name, every piece shown has its picture, and a stencil with
/// more pieces than are shown at once says how many are left out.
#[test]
fn omnigraffles_own_stencils_show_in_the_panel() {
    let installed = diagrand_corpus::installed_documents();
    let Some(folder) = installed
        .iter()
        .filter(|path| path.extension().is_some_and(|kind| kind == "gstencil"))
        .filter_map(|path| path.parent()?.parent())
        .find(|folder| {
            folder
                .file_name()
                .is_some_and(|name| name == "InternalStencils")
        })
    else {
        return;
    };
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-omnigraffle");
    bench.front_mut().stencils.folder = Some(folder.to_owned());
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    let count = bench.front().stencils.library.len();
    assert!(count > 4 + 10, "{count}");
    assert_eq!(bench.front().stencils.unread, 0);
    assert!(bench.front().stencils.categories().len() > 3);
    for index in 4..count {
        bench.run(Command::Stencils(StencilDo::Unfold(index)));
        bench.work();
        let panel = &bench.front().stencils;
        let name = panel.library[index].name.clone();
        let all = panel.library[index].pieces().len();
        let shown = bench.front().stencil_pieces();
        let showing: usize = shown.iter().map(|group| group.pieces.len()).sum();
        let more: usize = shown.iter().map(|group| group.more).sum();
        assert!(showing > 0, "{name}");
        assert_eq!(showing, all.min(crate::stencils::MOST_SHOWN), "{name}");
        assert_eq!(showing + more, all, "{name}");
        for group in &shown {
            for (key, piece) in &group.pieces {
                assert!(
                    panel.pictures.get(key).is_some_and(Option::is_some),
                    "{name}: no picture of #{} ({})",
                    piece.id,
                    piece.name
                );
            }
        }
        // Never into the repository: only where pictures are asked for.
        // With the categories folded, so that the pieces are in sight.
        if std::env::var_os("DIAGRAND_APP_DUMP").is_some() && index % 5 == 0 {
            let categories = bench.front().stencils.categories().len();
            for place in 0..categories {
                bench.run(Command::Stencils(StencilDo::FoldCategory(place)));
            }
            painted(&mut bench, &format!("stencils-omnigraffle-{index}"));
            for place in 0..categories {
                bench.run(Command::Stencils(StencilDo::FoldCategory(place)));
            }
        }
    }
}

#[test]
fn what_is_selected_is_added_to_a_new_stencil_and_then_to_that_one() {
    let folder = std::env::temp_dir().join(format!("diagrand-app-add-to-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-add-to");
    let add = Command::Stencils(StencilDo::AddSelection);
    // With nothing selected, or nowhere to keep a person's stencils, the
    // menu's row is greyed and the command does nothing.
    assert!(!enabled(&bench, add));
    bench.front_mut().stencils.folder = Some(folder.clone());
    assert!(!enabled(&bench, add));
    bench.run(add);
    assert_eq!(bench.front().sheet(), None);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    assert!(enabled(&bench, add));

    // The sheet: two pieces, for a new stencil, nobody having any yet.
    bench.run(add);
    bench.work();
    assert_eq!(bench.front().sheet(), Some(Sheet::AddToStencil));
    let adding = bench.front().stencils.adding.clone().unwrap();
    assert_eq!((adding.to, adding.pieces), (None, 2));
    painted(&mut bench, "stencils-add-to-sheet");
    // While it is up nothing else is done in the window.
    let before = on_canvas(&bench);
    bench.run(Command::Delete);
    assert_eq!(on_canvas(&bench), before);
    // A new stencil wants a name: said on the sheet, which stays.
    bench.run(Command::Stencils(StencilDo::Adding(AddingDo::Add)));
    let adding = bench.front().stencils.adding.clone().unwrap();
    assert_eq!(adding.problem.as_deref(), Some("a stencil needs a name"));
    assert_eq!(bench.work(), 0);
    let field = WindowSetting::StencilName.name();
    bench.front_mut().field_focus(field, true);
    bench
        .front_mut()
        .field_typed(field, " Flow parts".to_owned());
    assert_eq!(bench.front().stencil_name_now(), "Flow parts");
    // Return adds: the sheet goes, the worker writes the stencil, and it
    // is in the library, open, with the two pieces by their names.
    assert_eq!(
        Sheet::AddToStencil.enter(),
        Some(Command::Stencils(StencilDo::Adding(AddingDo::Add)))
    );
    bench.run(Command::Stencils(StencilDo::Adding(AddingDo::Add)));
    assert_eq!(bench.front().sheet(), None);
    assert!(!bench.front().is_typing());
    bench.work();
    let file = folder.join("Flow parts.gstencil");
    assert!(file.exists());
    assert_eq!(
        bench.front().news.as_deref(),
        Some("Added 2 pieces to the stencil Flow parts")
    );
    let panel = &bench.front().stencils;
    let made = panel.unfolded.expect("the new stencil is open");
    assert_eq!(panel.library[made].path.as_deref(), Some(file.as_path()));
    let names: Vec<String> = panel.library[made]
        .pieces()
        .into_iter()
        .map(|piece| piece.name)
        .collect();
    assert_eq!(names, ["start", "check"]);
    // The document itself is as it was: nothing was taken from it.
    assert!(!bench.front().open.as_ref().unwrap().edited());

    // Asked again with another thing selected, the stencil open, being
    // one of the person's own, is the one offered; and takes it.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    bench.run(add);
    bench.work();
    let adding = bench.front().stencils.adding.clone().unwrap();
    let made = bench.front().stencils.unfolded.unwrap();
    assert_eq!((adding.to, adding.pieces), (Some(made), 1));
    // One that comes with the program cannot be chosen: it has no file.
    bench.run(Command::Stencils(StencilDo::Adding(AddingDo::Target(
        Some(0),
    ))));
    assert_eq!(
        bench.front().stencils.adding.as_ref().unwrap().to,
        Some(made)
    );
    bench.run(Command::Stencils(StencilDo::Adding(AddingDo::Target(None))));
    assert_eq!(bench.front().stencils.adding.as_ref().unwrap().to, None);
    // A new one of a name there is already is refused, on the sheet.
    bench.front_mut().field_focus(field, true);
    bench.front_mut().field_entered(field, "Flow parts");
    bench.run(Command::Stencils(StencilDo::Adding(AddingDo::Add)));
    assert!(
        bench
            .front()
            .stencils
            .adding
            .as_ref()
            .unwrap()
            .problem
            .as_ref()
            .is_some_and(|problem| problem.contains("already")),
    );
    bench.run(Command::Stencils(StencilDo::Adding(AddingDo::Target(
        Some(made),
    ))));
    bench.run(Command::Stencils(StencilDo::Adding(AddingDo::Add)));
    bench.work();
    let panel = &bench.front().stencils;
    let made = panel.unfolded.unwrap();
    assert_eq!(panel.library[made].pieces().len(), 3);
    assert_eq!(
        bench.front().news.as_deref(),
        Some("Added 1 piece to the stencil Flow parts")
    );

    // Escape puts the sheet away and adds nothing.
    bench.run(add);
    assert_eq!(
        Sheet::AddToStencil.escape(),
        Command::Stencils(StencilDo::Adding(AddingDo::Cancel))
    );
    bench.run(Command::Stencils(StencilDo::Adding(AddingDo::Cancel)));
    assert_eq!(bench.front().sheet(), None);
    assert_eq!(bench.work(), 1, "only the library read when it went up");
    std::fs::remove_dir_all(&folder).unwrap();
}
