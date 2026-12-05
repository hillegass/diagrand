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
fn a_piece_pressed_is_put_on_the_canvas_selected_and_is_one_step_to_undo() {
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
    bench.run(Command::Stencils(StencilDo::Place(
        uml,
        class.canvas,
        class.id,
    )));
    bench.work();
    let after = on_canvas(&bench);
    assert_eq!(after.len(), before.len() + 1);
    let made: Vec<i64> = after
        .iter()
        .copied()
        .filter(|id| !before.contains(id))
        .collect();
    assert_eq!(selection(&bench), made);
    assert_eq!(bench.front().tool, Mode::Select);
    // In the middle of the page, at its own size, with no name.
    let placed = where_is(&bench, made[0]);
    assert_eq!(
        (placed.width, placed.height),
        (class.size.width, class.size.height)
    );
    let open = bench.front().open.as_ref().unwrap();
    let canvas = &open.loaded.document.canvases[open.canvas];
    if let Some(size) = canvas.size {
        assert_eq!(placed.center().x, size.width / 2.0);
        assert_eq!(placed.center().y, size.height / 2.0);
    }
    assert_eq!(canvas.find(made[0]).unwrap().name, None);
    // The canvas is asked to bring it into sight.
    assert!(matches!(bench.front().command.1, ViewCommand::Reveal(_)));

    // A second is a step aside, so that it does not hide the first.
    bench.run(Command::Stencils(StencilDo::Place(
        uml,
        class.canvas,
        class.id,
    )));
    let second = selection(&bench)[0];
    let aside = where_is(&bench, second);
    assert_eq!((aside.x - placed.x, aside.y - placed.y), (20.0, 20.0));

    // Each is one step to undo.
    bench.run(Command::Undo);
    assert_eq!(on_canvas(&bench), after);
    bench.run(Command::Undo);
    assert_eq!(on_canvas(&bench), before);

    // A piece that is not there does nothing.
    bench.run(Command::Stencils(StencilDo::Place(uml, 0, 9999)));
    bench.run(Command::Stencils(StencilDo::Place(99, 0, 1)));
    assert_eq!(on_canvas(&bench), before);
}

#[test]
fn a_stencil_is_chosen_folded_and_searched() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-choose");
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    bench.run(Command::Stencils(StencilDo::Choose(2)));
    assert_eq!(bench.work(), 1, "the pictures of the stencil now showing");
    let groups = showing(&bench);
    let titles: Vec<&str> = groups.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(titles, ["Classes", "Use cases", "States", "Relations"]);
    assert!(groups[1].1.contains(&"Actor".to_owned()));
    // Chosen again, nothing more is asked for.
    bench.run(Command::Stencils(StencilDo::Choose(0)));
    bench.work();
    bench.run(Command::Stencils(StencilDo::Choose(2)));
    assert_eq!(bench.work(), 0);

    // A canvas of it is folded away, and shown again.
    bench.run(Command::Stencils(StencilDo::FoldSection(1)));
    assert!(showing(&bench)[1].1.is_empty());
    bench.run(Command::Stencils(StencilDo::FoldSection(1)));
    assert!(!showing(&bench)[1].1.is_empty());
    // A category's stencils are folded away: the list has only its name.
    bench.run(Command::Stencils(StencilDo::FoldCategory(0)));
    assert!(bench.front().stencils.folded.contains(&0));
    bench.run(Command::Stencils(StencilDo::FoldCategory(0)));
    assert!(bench.front().stencils.folded.is_empty());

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
    // What was found is placed as any piece is.
    let before = on_canvas(&bench).len();
    let (key, _) = bench.front().stencil_pieces()[0].pieces[0].clone();
    bench.run(Command::Stencils(StencilDo::Place(key.0, key.1, key.2)));
    assert_eq!(on_canvas(&bench).len(), before + 1);
    // With nothing typed, the stencil chosen shows again.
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
    bench.run(Command::Stencils(StencilDo::Choose(own)));
    bench.work();
    assert_eq!(showing(&bench)[0].1[1], "Process");
    painted(&mut bench, "stencils-own");

    // Opened again, the same library is the same: what was drawn is kept.
    let drawn = bench.front().stencils.pictures.len();
    bench.run(Command::InspectorTab(Tab::Object));
    bench.run(Command::InspectorTab(Tab::Stencils));
    assert_eq!(bench.work(), 1, "only the reading");
    assert_eq!(bench.front().stencils.pictures.len(), drawn);
    assert_eq!(bench.front().stencils.chosen, own);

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
        .run(first, Command::Stencils(StencilDo::Choose(0)));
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
    bench.heard(Reply::Chosen(Purpose::AddStencil, Some(sent.clone())));
    bench.work();
    let added = folder.join("Machines.gstencil");
    assert_eq!(
        std::fs::read(&added).unwrap(),
        std::fs::read(&sent).unwrap()
    );
    let panel = &bench.front().stencils;
    assert_eq!(panel.library.len(), 5);
    assert_eq!(panel.categories(), ["Diagrand", "Miscellaneous"]);
    assert_eq!(panel.library[panel.chosen].name, "Machines");
    assert_eq!(
        panel.library[panel.chosen].path.as_deref(),
        Some(added.as_path())
    );
    assert_eq!(panel.search, "");
    assert!(!panel.folded.contains(&1));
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
    bench.run(Command::Stencils(StencilDo::Choose(0)));
    bench.heard(Reply::Chosen(Purpose::AddStencil, Some(sent.clone())));
    bench.work();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    let panel = &bench.front().stencils;
    assert_eq!(panel.library[panel.chosen].name, "Machines");
    assert_eq!(
        bench.front().news.as_deref(),
        Some("Machines is among your stencils already")
    );

    // What is no stencil says so, and nothing is added. A dialog put
    // away does nothing.
    let letter = scratch.join("Letter.gstencil");
    std::fs::write(&letter, b"Dear friend").unwrap();
    bench.heard(Reply::Chosen(Purpose::AddStencil, Some(letter)));
    bench.work();
    let message = bench.front().message.clone().unwrap();
    assert!(
        message.starts_with("cannot add Letter.gstencil to your stencils: "),
        "{message}"
    );
    bench.heard(Reply::Chosen(Purpose::AddStencil, None));
    assert_eq!(bench.work(), 0);
    assert_eq!(bench.front().stencils.library.len(), 5);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    std::fs::remove_dir_all(&scratch).unwrap();
}
