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

/// What shows below the bar: its title, and the names of the pieces.
fn showing(bench: &Bench) -> (String, Vec<String>) {
    let shown = bench.front().stencil_pieces().expect("pieces showing");
    (
        shown.title,
        shown
            .pieces
            .into_iter()
            .map(|(_, piece)| piece.name)
            .collect(),
    )
}

/// The key of the first piece showing.
fn first_showing(bench: &Bench) -> PieceKey {
    bench
        .front()
        .stencil_pieces()
        .expect("pieces showing")
        .pieces[0]
        .0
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
    // the first canvas of the first stencil, and no others.
    assert!(bench.work() >= 2);
    let panel = &bench.front().stencils;
    let names: Vec<&str> = panel.library.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Shapes", "Flowchart", "UML", "Network"]);
    assert_eq!(panel.categories(), ["Diagrand"]);
    // The first stencil is selected, and its first canvas shows.
    assert_eq!((panel.selected, panel.canvas), (Some(0), 0));
    let shapes = panel.library[0].section(0).unwrap().pieces.len();
    assert_eq!(panel.pictures.len(), shapes);
    assert!(panel.pictures.values().all(Option::is_some));
    let (title, names) = showing(&bench);
    assert_eq!(title, "Shapes: Shapes");
    assert_eq!(names.len(), shapes);
    assert_eq!(names[0], "Rectangle");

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
fn a_stencil_and_a_canvas_are_selected_in_the_outline_and_nothing_else_moves() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-choose");
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    let listed =
        |bench: &Bench| -> Vec<usize> { bench.front().stencils.unfolded.iter().copied().collect() };
    // The first is selected to begin with, its two canvases listed.
    assert_eq!(bench.front().stencils.selected, Some(0));
    assert_eq!(listed(&bench), [0]);

    // A stencil of one canvas, selected: its pieces show, under its own
    // name, and it has nothing to list. What was listed above stays
    // listed: nothing in the outline moves but below the row pressed.
    bench.run(Command::Stencils(StencilDo::Select(3)));
    assert_eq!(bench.work(), 1, "the pictures of what now shows");
    assert_eq!(bench.front().stencils.selected, Some(3));
    assert_eq!(showing(&bench).0, "Network");
    assert_eq!(listed(&bench), [0]);
    bench.run(Command::Stencils(StencilDo::Select(3)));
    assert_eq!(listed(&bench), [0]);

    // One of several canvases: its first shows and they are listed; a
    // canvas of it is selected; pressed again, the stencil has them
    // folded away, and listed again, and is selected all the while.
    bench.run(Command::Stencils(StencilDo::Select(2)));
    bench.work();
    assert_eq!(listed(&bench), [0, 2]);
    assert_eq!(showing(&bench).0, "UML: Classes");
    bench.run(Command::Stencils(StencilDo::SelectCanvas(2, 1)));
    assert_eq!(bench.work(), 1);
    let (title, names) = showing(&bench);
    assert_eq!(title, "UML: Use cases");
    assert_eq!(names, ["Actor", "Use Case", "System"]);
    bench.run(Command::Stencils(StencilDo::Select(2)));
    assert_eq!(listed(&bench), [0]);
    assert_eq!(showing(&bench).0, "UML: Use cases");
    bench.run(Command::Stencils(StencilDo::Select(2)));
    assert_eq!(listed(&bench), [0, 2]);
    // Selected again, nothing more is asked for: its pictures are kept.
    bench.run(Command::Stencils(StencilDo::SelectCanvas(2, 0)));
    bench.work();
    bench.run(Command::Stencils(StencilDo::SelectCanvas(2, 1)));
    assert_eq!(bench.work(), 0);
    // A canvas of another stencil selects that stencil.
    bench.run(Command::Stencils(StencilDo::SelectCanvas(0, 1)));
    assert_eq!(bench.front().stencils.selected, Some(0));
    assert_eq!(showing(&bench).0, "Shapes: Lines");
    // What is not there is not selected.
    bench.run(Command::Stencils(StencilDo::Select(99)));
    bench.run(Command::Stencils(StencilDo::SelectCanvas(0, 9)));
    assert_eq!(showing(&bench).0, "Shapes: Lines");
    bench.work();
    painted(&mut bench, "stencils-outline");

    // A category's stencils are folded away: the list has only its name.
    bench.run(Command::Stencils(StencilDo::FoldCategory(0)));
    assert!(bench.front().stencils.folded_categories.contains(&0));
    bench.run(Command::Stencils(StencilDo::FoldCategory(0)));
    assert!(bench.front().stencils.folded_categories.is_empty());

    // Searching shows pieces of every stencil below, as it is typed.
    let field = WindowSetting::StencilSearch.name();
    bench.front_mut().field_focus(field, true);
    bench.front_mut().field_typed(field, "decis".to_owned());
    assert_eq!(
        showing(&bench),
        ("1 piece found".to_owned(), vec!["Decision".to_owned()])
    );
    // Its picture is asked for as it is typed, not only at Return.
    assert_eq!(bench.work(), 1);
    let key = first_showing(&bench);
    assert!(bench.front().stencils.pictures[&key].is_some());
    bench.front_mut().field_entered(field, "database");
    assert_eq!(bench.front().stencils.search, "database");
    assert_eq!(
        showing(&bench).1,
        ["Database", "Database"],
        "one in Flowchart, one in Network"
    );
    // The words written in a piece are searched, not only its name.
    bench
        .front_mut()
        .field_typed(field, "operation()".to_owned());
    assert_eq!(showing(&bench).1, ["Class", "Interface"]);
    bench.front_mut().field_entered(field, "database");
    bench.work();
    painted(&mut bench, "stencils-searched");
    // What was found is taken in hand and placed as any piece is.
    let before = on_canvas(&bench).len();
    let key = first_showing(&bench);
    bench.run(Command::Stencils(StencilDo::Take(key)));
    bench.front_mut().pressed(Report::Done(Gesture::Place {
        at: diagrand_model::Point::new(300.0, 300.0),
    }));
    assert_eq!(on_canvas(&bench).len(), before + 1);
    // With nothing typed, the canvas selected shows again.
    bench.front_mut().field_entered(field, "");
    assert_eq!(showing(&bench).0, "Shapes: Lines");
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
    bench.run(Command::Stencils(StencilDo::Select(own)));
    bench.work();
    assert_eq!(showing(&bench).0, "Boxes");
    assert_eq!(showing(&bench).1[1], "Process");
    painted(&mut bench, "stencils-own");

    // Opened again, the same library is the same: what was drawn is kept.
    let drawn = bench.front().stencils.pictures.len();
    bench.run(Command::InspectorTab(Tab::Object));
    bench.run(Command::InspectorTab(Tab::Stencils));
    assert_eq!(bench.work(), 1, "only the reading");
    assert_eq!(bench.front().stencils.pictures.len(), drawn);
    assert_eq!(bench.front().stencils.selected, Some(own));

    // The gear on the bar opens a menu about the stencil selected; Edit
    // opens its file in a window of its own, as any document.
    bench.run(Command::SidebarMenu {
        about: ContextOf::Stencil,
        at: kurbo::Point::new(880.0, 300.0),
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

    // One that comes with the program has no file to edit or to delete.
    let first = bench.app.windows[0].id;
    bench
        .app
        .run(first, Command::Stencils(StencilDo::Select(0)));
    bench.app.run(first, Command::Stencils(StencilDo::Edit));
    bench.app.run(first, Command::Stencils(StencilDo::Delete));
    bench.work();
    bench.app.settle();
    assert_eq!(bench.app.windows.len(), 2, "Shapes has no file");
    assert_eq!(bench.app.windows[0].sheet(), None);

    // Edit Duplicate makes a copy of it among the person's own, selects
    // that in the outline, and opens it in a window.
    bench
        .app
        .run(first, Command::Stencils(StencilDo::EditDuplicate));
    bench.work();
    bench.app.settle();
    bench.work();
    let copy = folder.join("Shapes copy.gstencil");
    assert!(copy.exists());
    assert_eq!(bench.app.windows.len(), 3);
    let opened = bench.app.windows[2].open.as_ref().unwrap();
    assert_eq!(opened.loaded.path.as_deref(), Some(copy.as_path()));
    assert_eq!(opened.loaded.document.canvases[1].name, "Lines");
    let panel = &bench.app.windows[0].stencils;
    let selected = &panel.library[panel.selected.unwrap()];
    assert_eq!(selected.path.as_deref(), Some(copy.as_path()));
    assert_eq!(selected.category, "Miscellaneous");

    // Create Empty Stencil makes one with nothing in it among the
    // person's own, selects it, and opens it in a window.
    bench
        .app
        .run(first, Command::Stencils(StencilDo::CreateEmpty));
    bench.work();
    bench.app.settle();
    bench.work();
    let empty = folder.join("New Stencil.gstencil");
    assert!(empty.exists());
    assert_eq!(bench.app.windows.len(), 4);
    let opened = bench.app.windows[3].open.as_ref().unwrap();
    assert_eq!(opened.loaded.path.as_deref(), Some(empty.as_path()));
    let panel = &bench.app.windows[0].stencils;
    let selected = &panel.library[panel.selected.unwrap()];
    assert_eq!(selected.name, "New Stencil");
    assert!(selected.pieces().is_empty());
    // Back to the copy, for what follows.
    let at = panel
        .library
        .iter()
        .position(|one| one.path.as_deref() == Some(copy.as_path()))
        .unwrap();
    bench
        .app
        .run(first, Command::Stencils(StencilDo::Select(at)));
    bench.work();

    // Delete asks first, on a sheet, which Return does not answer. Cancel
    // leaves the stencil; Delete takes its file away, and the first
    // stencil is selected in its place.
    bench.app.run(first, Command::Stencils(StencilDo::Delete));
    assert_eq!(bench.app.windows[0].sheet(), Some(Sheet::DeleteStencil));
    assert_eq!(Sheet::DeleteStencil.enter(), None);
    bench.app.front = first;
    painted(&mut bench, "stencils-delete-sheet");
    bench.app.run(
        first,
        Command::Stencils(StencilDo::Deleting(DeletingDo::Cancel)),
    );
    assert_eq!(bench.app.windows[0].sheet(), None);
    assert_eq!(bench.work(), 0);
    assert!(copy.exists());
    bench.app.run(first, Command::Stencils(StencilDo::Delete));
    bench.app.run(
        first,
        Command::Stencils(StencilDo::Deleting(DeletingDo::Delete)),
    );
    bench.work();
    assert!(!copy.exists());
    assert!(file.exists());
    let panel = &bench.app.windows[0].stencils;
    assert_eq!(panel.selected, Some(0));
    assert!(panel.library.iter().all(|one| one.name != "Shapes copy"));
    assert_eq!(
        bench.app.windows[0].news.as_deref(),
        Some("Deleted the stencil Shapes copy")
    );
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
    assert_eq!(panel.library[panel.selected.unwrap()].name, "Machines");
    assert_eq!(
        panel.library[panel.selected.unwrap()].path.as_deref(),
        Some(added.as_path())
    );
    assert_eq!(panel.search, "");
    assert!(!panel.folded_categories.contains(&1));
    assert_eq!(
        bench.front().news.as_deref(),
        Some("Loaded Machines into your stencils")
    );
    assert_eq!(showing(&bench).1[0], "Server");
    // Its pieces have their pictures.
    let key = first_showing(&bench);
    assert!(bench.front().stencils.pictures[&key].is_some());
    painted(&mut bench, "stencils-added");

    // Added again, it is there already and nothing more is written.
    bench.run(Command::Stencils(StencilDo::Select(0)));
    bench.heard(Reply::Chosen(Purpose::InstallStencil, Some(sent.clone())));
    bench.work();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    let panel = &bench.front().stencils;
    assert_eq!(panel.library[panel.selected.unwrap()].name, "Machines");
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
        let canvases = bench.front().stencils.library[index]
            .document
            .canvases
            .len();
        let name = bench.front().stencils.library[index].name.clone();
        // Every canvas of it in turn: its pieces show, each with its
        // picture, and those left out are counted.
        let mut pieces = 0;
        for canvas in 0..canvases {
            bench.run(Command::Stencils(StencilDo::SelectCanvas(index, canvas)));
            bench.work();
            let panel = &bench.front().stencils;
            let all = panel.library[index].section(canvas).unwrap().pieces.len();
            let shown = bench.front().stencil_pieces().unwrap();
            assert_eq!(
                shown.pieces.len(),
                all.min(crate::stencils::MOST_SHOWN),
                "{name}"
            );
            assert_eq!(shown.pieces.len() + shown.more, all, "{name}");
            for (key, piece) in &shown.pieces {
                assert!(
                    panel.pictures.get(key).is_some_and(Option::is_some),
                    "{name}: no picture of #{} ({})",
                    piece.id,
                    piece.name
                );
            }
            pieces += all;
        }
        assert!(pieces > 0, "{name}");
        // Never into the repository: only where pictures are asked for.
        if std::env::var_os("DIAGRAND_APP_DUMP").is_some() && index % 5 == 0 {
            bench.run(Command::Stencils(StencilDo::SelectCanvas(index, 0)));
            bench.work();
            painted(&mut bench, &format!("stencils-omnigraffle-{index}"));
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
    let made = panel.selected.expect("the new stencil is selected");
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
    let made = bench.front().stencils.selected.unwrap();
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
    let made = panel.selected.unwrap();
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

#[test]
fn a_piece_put_down_on_a_line_goes_into_it() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-into-a-line");
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    let before = on_canvas(&bench);
    let piece = |bench: &Bench, name: &str| {
        let panel = &bench.front().stencils;
        let at = panel
            .library
            .iter()
            .position(|one| one.name == "Flowchart")
            .unwrap();
        let found = panel.library[at].piece(name).unwrap();
        PieceKey {
            stencil: at,
            canvas: found.canvas,
            id: found.id,
        }
    };
    let ends = |document: &Document, id: i64| {
        let line = document.canvases[0].find(id).unwrap().as_line().unwrap();
        let end = |end: &Option<diagrand_model::Connection>| {
            end.as_ref().map(|end| (end.target, end.magnet))
        };
        (end(&line.tail), end(&line.head))
    };
    // Line #7 runs level, at y 220, from the diamond #2, whose right
    // point is at x 200, to the box #4 in the group, whose left side is
    // at x 300, on its magnet 4. A process box, 110×64, is held with the
    // pointer at (250,223): three points off the line, which is near
    // enough, and on nothing else.
    let process = piece(&bench, "Process");
    bench.run(Command::Stencils(StencilDo::Take(process)));
    let at = diagrand_model::Point::new(250.0 - 55.0, 223.0 - 32.0);
    // Over the line it is shown in it, and nothing is changed.
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::Place { at })));
    bench.work();
    let open = bench.front().open.as_ref().unwrap();
    let tried = open.tried.as_ref().expect("shown in the line");
    assert_eq!(tried.canvases[0].graphics().count(), before.len() + 2);
    assert_eq!(on_canvas(&bench), before);
    painted(&mut bench, "stencils-into-a-line");

    // Let go, it is in the line: the line ends on it, a line made like
    // it runs on to the box, on the magnet the line was on, and the piece
    // alone is selected.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Place { at }));
    bench.work();
    let made: Vec<i64> = on_canvas(&bench)
        .into_iter()
        .filter(|id| !before.contains(id))
        .collect();
    let open = bench.front().open.as_ref().unwrap();
    let document = &open.loaded.document;
    let is_line = |id: &i64| document.canvases[0].find(*id).unwrap().as_line().is_some();
    let (lines, shapes): (Vec<i64>, Vec<i64>) = made.iter().partition(|id| is_line(id));
    let ([onward], [put]) = (&lines[..], &shapes[..]) else {
        panic!("a piece and a line: {made:?}");
    };
    assert_eq!(
        ends(document, 7),
        (Some((2, None)), Some((*put, None))),
        "the line"
    );
    assert_eq!(
        ends(document, *onward),
        (Some((*put, None)), Some((4, Some(4)))),
        "the line that runs on"
    );
    let (first, second) = (
        document.canvases[0].find(7).unwrap(),
        document.canvases[0].find(*onward).unwrap(),
    );
    assert_eq!(first.style, second.style);
    let middle = where_is(&bench, *put).center();
    assert_eq!((middle.x, middle.y), (250.0, 223.0));
    assert_eq!(selection(&bench), [*put]);
    assert_eq!(bench.front().tool, Mode::Select);
    // One step to undo.
    bench.run(Command::Undo);
    assert_eq!(on_canvas(&bench), before);
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(
        ends(&open.loaded.document, 7),
        (Some((2, None)), Some((4, Some(4))))
    );

    // A piece that is itself a line goes into nothing: it is put down,
    // and the line is as it was.
    let flow = piece(&bench, "Flow");
    bench.run(Command::Stencils(StencilDo::Take(flow)));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Place { at }));
    bench.work();
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(
        ends(&open.loaded.document, 7),
        (Some((2, None)), Some((4, Some(4))))
    );
    bench.run(Command::Undo);

    // And put down clear of every line, a piece is only put down.
    bench.run(Command::Stencils(StencilDo::Take(process)));
    let clear = diagrand_model::Point::new(500.0, 400.0);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Place { at: clear }));
    bench.work();
    assert_eq!(on_canvas(&bench).len(), before.len() + 1);
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(
        ends(&open.loaded.document, 7),
        (Some((2, None)), Some((4, Some(4))))
    );
}

#[test]
fn a_piece_put_down_on_a_shape_takes_its_place_and_two_things_are_swapped() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stencils-replace");
    bench.run(Command::InspectorTab(Tab::Stencils));
    bench.work();
    let before = on_canvas(&bench);
    let piece = |bench: &Bench, stencil: &str, name: &str| {
        let panel = &bench.front().stencils;
        let at = panel
            .library
            .iter()
            .position(|one| one.name == stencil)
            .unwrap();
        let found = panel.library[at].piece(name).unwrap();
        PieceKey {
            stencil: at,
            canvas: found.canvas,
            id: found.id,
        }
    };
    let shape_of = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0]
            .find(id)
            .unwrap()
            .as_shape()
            .map(|shape| shape.shape.clone())
    };
    // #2 is the diamond "Valid?", named check, at (80,180) 120×80: its
    // middle is (140,220). A process box, 110×64 in its stencil, is put
    // down with the pointer there, so its corner is at (85,188).
    assert_eq!(shape_of(&bench, 2).as_deref(), Some("Diamond"));
    let process = piece(&bench, "Flowchart", "Process");
    bench.run(Command::Stencils(StencilDo::Take(process)));
    let at = diagrand_model::Point::new(85.0, 188.0);
    // Over it, the piece is shown in its place, and nothing is changed.
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::Place { at })));
    bench.work();
    let open = bench.front().open.as_ref().unwrap();
    let tried = open.tried.as_ref().expect("shown in its place");
    assert_eq!(tried.canvases[0].graphics().count(), before.len());
    assert_eq!(
        tried.canvases[0].find(2).unwrap().as_shape().unwrap().shape,
        "Rectangle"
    );
    assert_eq!(shape_of(&bench, 2).as_deref(), Some("Diamond"));
    painted(&mut bench, "stencils-replacing");
    // Escape, which is the selection tool's key while a piece is in hand,
    // gives it up: the canvas is drawn again as it is, at once, the piece
    // no longer in the diamond's place (the owner found it left showing
    // there, 5 December 2026).
    let drawn_shape = |bench: &Bench| {
        let win = bench.front();
        let open = win.open.as_ref().unwrap();
        let (number, drawn) = open.drawn[open.canvas].as_ref().unwrap();
        (
            *number == win.drawing,
            drawn.of.find(2).unwrap().as_shape().unwrap().shape.clone(),
        )
    };
    assert_eq!(drawn_shape(&bench), (true, "Rectangle".to_owned()));
    bench.run(Command::Select);
    assert!(bench.front().open.as_ref().unwrap().tried.is_none());
    assert!(
        bench.work() >= 1,
        "a drawing is asked for without anything more being done"
    );
    assert_eq!(drawn_shape(&bench), (true, "Diamond".to_owned()));
    assert_eq!(bench.front().tool, Mode::Select);
    // Taken up and shown again, for what follows.
    bench.run(Command::Stencils(StencilDo::Take(process)));
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::Place { at })));
    bench.work();

    // Let go, it has taken the diamond's place: the same thing, with its
    // name and its words, nothing added, and selected.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Place { at }));
    bench.work();
    assert_eq!(on_canvas(&bench), before);
    assert_eq!(shape_of(&bench, 2).as_deref(), Some("Rectangle"));
    assert_eq!(selection(&bench), [2]);
    assert_eq!(bench.front().tool, Mode::Select);
    let open = bench.front().open.as_ref().unwrap();
    let now = open.loaded.document.canvases[0].find(2).unwrap();
    assert_eq!(now.name.as_deref(), Some("check"));
    assert_eq!(read_property(&bench, 2, "text"), "Valid?");
    let placed = where_is(&bench, 2);
    // As large as the diamond was, 120 by 80, in the box's own
    // proportions, 110 to 64, about the same middle: its words fit that.
    assert_eq!(
        (placed.x, placed.y, placed.width, placed.height),
        (76.0, 182.5, 128.0, 75.0)
    );
    // One step to undo.
    bench.run(Command::Undo);
    assert_eq!(shape_of(&bench, 2).as_deref(), Some("Diamond"));

    // Where the words would not fit in the new outline, the shape is made
    // larger about its middle, and that is part of the same step. #3 is
    // "Save record", 160×60; given a sentence no font fits in a diamond
    // of that size, and a decision put down on it.
    bench.front_mut().change(&Change::Set {
        canvas: 0,
        graphics: vec![3],
        property: "text".to_owned(),
        value: properties::Value::Text(
            "A sentence far too long to be held by a diamond of this size, whatever the font \
             it is set in, and then some more of it to be sure"
                .to_owned(),
        ),
    });
    let was = where_is(&bench, 3);
    // As large as 160 by 60 in the diamond's proportions, 3 to 2.
    let frame =
        diagrand_model::Rect::new(was.center().x - 60.0, was.center().y - 40.0, 120.0, 80.0);
    let decision = piece(&bench, "Flowchart", "Decision");
    let middle = frame.center();
    let over = diagrand_model::Point::new(middle.x - 60.0, middle.y - 40.0);
    let tried_at = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        let tried = open.tried.as_ref().expect("shown in its place");
        tried.canvases[0].find(3).unwrap().bounds().unwrap()
    };

    // **What is shown before it is put down is what is there after** (the
    // owner found the two of different sizes, 5 December 2026). Shown
    // over the shape, the piece is first as large as the old one was;
    // the worker says the words want more, and it is shown again, grown.
    bench.run(Command::Stencils(StencilDo::Take(decision)));
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::Place { at: over })));
    assert_eq!(tried_at(&bench), frame);
    bench.work();
    let shown = tried_at(&bench);
    assert_eq!(shown.center(), frame.center());
    assert!(
        shown.width > frame.width && shown.height > frame.height,
        "{shown:?}"
    );
    // Moved a little over the same shape, it is shown so at once, the
    // worker not asked again.
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::Place {
            at: diagrand_model::Point::new(over.x + 2.0, over.y),
        })));
    assert_eq!(tried_at(&bench), shown);
    // Put down, it is at once what was shown, with nothing more to come.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Place { at: over }));
    assert_eq!(where_is(&bench, 3), shown);
    bench.work();
    assert_eq!(where_is(&bench, 3), shown);
    // And one undo takes all of it back.
    bench.run(Command::Undo);
    assert_eq!(shape_of(&bench, 3).as_deref(), Some("RoundRect"));
    assert_eq!(where_is(&bench, 3), was);

    // Put down before the worker has said, it is at once as large as the
    // old one was; the worker then says the words do not fit, and it
    // grows, in its own proportions.
    bench.run(Command::Stencils(StencilDo::Take(decision)));
    bench.front_mut().pressed(Report::Done(Gesture::Place {
        at: diagrand_model::Point::new(middle.x - 60.0, middle.y - 40.0),
    }));
    assert_eq!(shape_of(&bench, 3).as_deref(), Some("Diamond"));
    assert_eq!(where_is(&bench, 3), frame);
    bench.work();
    let grown = where_is(&bench, 3);
    assert_eq!(grown.center(), frame.center());
    assert!(
        grown.width > frame.width && grown.height > frame.height,
        "{grown:?}"
    );
    assert!((grown.width / grown.height - 1.5).abs() < 0.03, "{grown:?}");
    // One undo takes back the growing and the replacing together.
    bench.run(Command::Undo);
    assert_eq!(shape_of(&bench, 3).as_deref(), Some("RoundRect"));
    assert_eq!(where_is(&bench, 3), was);
    // An answer that comes after something else was done is let be.
    bench.run(Command::Stencils(StencilDo::Take(decision)));
    bench.front_mut().pressed(Report::Done(Gesture::Place {
        at: diagrand_model::Point::new(middle.x - 60.0, middle.y - 40.0),
    }));
    bench.front_mut().change(&Change::Move {
        canvas: 0,
        graphics: vec![1],
        by: Vec2::new(1.0, 0.0),
    });
    bench.work();
    assert_eq!(where_is(&bench, 3), frame);
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    bench.run(Command::Undo);

    // A line as a piece takes nothing's place: put down there, it is one
    // thing more.
    let flow = piece(&bench, "Flowchart", "Flow");
    bench.run(Command::Stencils(StencilDo::Take(flow)));
    bench.front_mut().pressed(Report::Done(Gesture::Place {
        at: diagrand_model::Point::new(85.0, 220.0),
    }));
    assert_eq!(on_canvas(&bench).len(), before.len() + 1);
    assert_eq!(shape_of(&bench, 2).as_deref(), Some("Diamond"));
    bench.run(Command::Undo);

    // Arrange ▸ Swap, with exactly two things that are not lines: they
    // exchange places, each takes the other's lines, and they stay
    // selected.
    assert!(!enabled(&bench, Command::Swap));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2, 3])));
    assert!(!enabled(&bench, Command::Swap));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 5])));
    assert!(!enabled(&bench, Command::Swap), "#5 is a line");
    // **Lines and labels selected with two things do not count** (the
    // owner's rule, 6 December 2026): the circle #1 and the box #3, with
    // the lines #5 and #6 and the label #9 between them, are two things
    // to exchange. With the diamond too they are three.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 5, 6, 9, 2, 3])));
    assert!(!enabled(&bench, Command::Swap), "three things");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 5, 6, 9, 3])));
    assert!(enabled(&bench, Command::Swap));
    let (start, save) = (where_is(&bench, 1), where_is(&bench, 3));
    bench.run(Command::Swap);
    assert_eq!(where_is(&bench, 1).center(), save.center());
    assert_eq!(where_is(&bench, 3).center(), start.center());
    assert_eq!(selection(&bench), [1, 5, 6, 9, 3]);
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 1), start);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 3])));
    assert!(enabled(&bench, Command::Swap));
    let (start, save) = (where_is(&bench, 1), where_is(&bench, 3));
    // Line #5 runs from the circle #1 to the diamond #2, and #6 from the
    // diamond to the box #3.
    let joins = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        let line = open.loaded.document.canvases[0].find(id).unwrap();
        let line = line.as_line().unwrap();
        let on = |end: &Option<diagrand_model::Connection>| end.as_ref().map(|end| end.target);
        (on(&line.tail), on(&line.head))
    };
    assert_eq!(joins(&bench, 5), (Some(1), Some(2)));
    assert_eq!(joins(&bench, 6), (Some(2), Some(3)));
    bench.run(Command::Swap);
    assert_eq!(where_is(&bench, 1).center(), save.center());
    assert_eq!(where_is(&bench, 3).center(), start.center());
    // The lines are where they were, and join what is there now (the
    // owner found them still on what had gone, 6 December 2026).
    assert_eq!(joins(&bench, 5), (Some(3), Some(2)));
    assert_eq!(joins(&bench, 6), (Some(2), Some(1)));
    assert_eq!(selection(&bench), [1, 3]);
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 1), start);
    assert_eq!(joins(&bench, 5), (Some(1), Some(2)));
}
