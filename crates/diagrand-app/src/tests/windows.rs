//! Windows, documents, saving and closing, and the worker.

use super::*;

#[test]
fn a_chosen_document_is_read_and_drawn_away_from_the_window() {
    let mut bench = Bench::new();
    assert_eq!(bench.titles(), ["Diagrand"]);
    let path = repository_document("features/flow.graffle");
    bench.heard(Reply::Chosen(Purpose::Open, Some(path)));
    // Nothing has happened yet but the asking.
    assert!(bench.front().open.is_none());
    assert_eq!(bench.front().status(), "opening");
    // Reading leads to drawing the first canvas.
    assert_eq!(bench.work(), 2);
    // The window that had nothing in it took the document.
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    assert!(picture(bench.front()).is_some());
    assert!(
        bench
            .front()
            .status()
            .starts_with("flow.graffle — 800 × 600 pt")
    );
    let open = bench.front().open.as_ref().unwrap();
    let (_, drawn) = open.drawn[0].as_ref().unwrap();
    assert_eq!(
        drawn.thumbnails.len(),
        open.loaded.document.canvases[0].layers.len()
    );
    // A dialog closed without choosing asks for nothing.
    bench.heard(Reply::Chosen(Purpose::Open, None));
    bench.heard(Reply::Chosen(Purpose::Export, None));
    assert_eq!(bench.work(), 0);
}

#[test]
fn another_document_opens_in_another_window() {
    let mut bench = Bench::new();
    bench.open("features/flow.graffle");
    let first = bench.app.front;
    let first_picture = picture(bench.front()).unwrap().clone();
    bench.run(Command::NextCanvas);
    bench.run(Command::Rulers);
    bench.work();

    // Opening a second document leaves the first where it was.
    bench.open("probes/strokes.graffle");
    assert_eq!(
        bench.titles(),
        ["flow.graffle — Diagrand", "strokes.graffle — Diagrand"]
    );
    let second = bench.app.front;
    assert_ne!(first, second, "the new window is in front");
    assert!(picture(bench.front()).is_some(), "and it is drawn");
    // It is looked at the way the window it came from is, and is put
    // where it does not hide that one.
    assert!(!bench.front().rulers);
    assert!(bench.app.windows[0].position().is_none());
    assert!(bench.front().position().is_some());
    // The first window still shows what it showed.
    let old = &bench.app.windows[0];
    assert_eq!(old.open.as_ref().unwrap().canvas, 1);
    assert!(old.busy.is_none());
    assert!(!Arc::ptr_eq(&first_picture, picture(old).unwrap()));

    // Each window is asked its own things.
    bench.app.run(first, Command::PreviousCanvas);
    assert_eq!(bench.app.windows[0].open.as_ref().unwrap().canvas, 0);
    assert_eq!(bench.app.windows[1].open.as_ref().unwrap().canvas, 0);
    bench.app.run(second, Command::ZoomIn);
    assert_eq!(
        bench.app.windows[0].command.0 + 1,
        bench.app.windows[1].command.0
    );

    // The same document can be opened twice, for two views of it.
    bench.open("features/flow.graffle");
    assert_eq!(bench.app.windows.len(), 3);
    assert_ne!(
        bench.app.windows[1].position(),
        bench.app.windows[2].position()
    );
}

#[test]
fn the_front_window_is_the_one_last_brought_forward() {
    let mut bench = Bench::new();
    bench.open("features/flow.graffle");
    bench.open("probes/strokes.graffle");
    let (first, second) = (bench.app.windows[0].id, bench.app.windows[1].id);
    assert_eq!(bench.app.front, second);

    // Leaving the front changes nothing until another window comes to it.
    bench.app.focused(second, false);
    assert_eq!(bench.app.front, second);
    bench.app.focused(first, true);
    assert_eq!(bench.front().title(), "flow.graffle — Diagrand");
    // The system's menus are the front window's.
    bench.run(Command::NextCanvas);
    assert_eq!(bench.app.windows[0].open.as_ref().unwrap().canvas, 1);
    assert_eq!(bench.app.windows[1].open.as_ref().unwrap().canvas, 0);
    // A window that is not there cannot come to the front.
    bench.app.focused(WindowId::next(), true);
    assert_eq!(bench.app.front, first);
}

#[test]
fn closing_windows_leaves_the_rest_and_the_last_ends_the_program() {
    let mut bench = Bench::new();
    bench.open("features/flow.graffle");
    bench.open("probes/strokes.graffle");
    let (first, second) = (bench.app.windows[0].id, bench.app.windows[1].id);

    bench.app.close(second);
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    assert_eq!(bench.app.front, first);
    assert!(bench.app.running);
    // What a closed window's worker still has to say is let go.
    bench.app.heard(second, Reply::Chosen(Purpose::Open, None));
    bench.app.run(second, Command::ZoomIn);
    bench
        .app
        .heard(second, Reply::Opened(Err("too late".into())));
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    assert!(bench.front().message.is_none());

    bench.app.close(first);
    assert!(bench.app.windows.is_empty());
    assert!(!bench.app.running);
}

#[test]
fn each_canvas_is_drawn_once_when_first_shown() {
    let mut bench = Bench::new();
    bench.open("features/flow.graffle");
    let first = picture(bench.front()).unwrap().clone();

    bench.run(Command::NextCanvas);
    assert!(
        picture(bench.front()).is_none(),
        "not drawn until the work is done"
    );
    assert_eq!(bench.work(), 1);
    let second = picture(bench.front()).unwrap().clone();
    assert!(!Arc::ptr_eq(&first, &second));
    // There is no third canvas.
    bench.run(Command::NextCanvas);
    assert_eq!(bench.front().open.as_ref().unwrap().canvas, 1);

    // Going back asks for nothing: the picture was kept.
    bench.run(Command::PreviousCanvas);
    bench.run(Command::PreviousCanvas);
    assert_eq!(bench.work(), 0);
    assert!(Arc::ptr_eq(&first, picture(bench.front()).unwrap()));
    bench.run(Command::Canvas(1));
    bench.run(Command::Canvas(7));
    assert_eq!(bench.work(), 0);
    assert!(Arc::ptr_eq(&second, picture(bench.front()).unwrap()));
}

#[test]
fn switching_the_grid_draws_again_and_keeps_the_small_pictures() {
    let mut bench = Bench::new();
    bench.open("features/flow.graffle");
    let before = picture(bench.front()).unwrap().clone();
    let thumbnails = |win: &Win| {
        let open = win.open.as_ref().unwrap();
        open.drawn[open.canvas].as_ref().unwrap().1.thumbnails.len()
    };
    let layers = thumbnails(bench.front());
    assert!(layers > 0);

    bench.run(Command::Grid);
    // The old picture stays up until the new one comes.
    assert!(Arc::ptr_eq(&before, picture(bench.front()).unwrap()));
    assert_eq!(bench.work(), 1);
    assert!(!Arc::ptr_eq(&before, picture(bench.front()).unwrap()));
    assert_eq!(thumbnails(bench.front()), layers);

    // A drawing that comes back for a setting since changed is dropped.
    let stale = bench.front().drawing;
    bench.run(Command::Grid);
    let shown = picture(bench.front()).unwrap().clone();
    bench.heard(Reply::Drawn {
        serial: stale,
        canvas: 0,
        drawn: Some(Drawn {
            picture: before.clone(),
            of: bench
                .front()
                .open
                .as_ref()
                .unwrap()
                .loaded
                .document
                .canvases[0]
                .clone(),
            thumbnails: Vec::new(),
        }),
    });
    assert!(Arc::ptr_eq(&shown, picture(bench.front()).unwrap()));
}

#[test]
fn what_goes_wrong_is_said_and_nothing_is_lost() {
    let mut bench = Bench::new();
    bench.open("features/flow.graffle");
    bench.heard(Reply::Chosen(
        Purpose::Open,
        Some("/no/such/document.graffle".into()),
    ));
    bench.work();
    // The document that was open still is, and no window was made for
    // the one that could not be read.
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    assert!(bench.front().status().contains("cannot open"));

    bench.heard(Reply::Chosen(
        Purpose::Export,
        Some("/no/such/folder/flow.png".into()),
    ));
    assert!(bench.front().status().contains("exporting"));
    bench.work();
    assert!(bench.front().status().contains("not exported"));

    let to = std::env::temp_dir().join(format!("diagrand-app-{}.svg", std::process::id()));
    bench.heard(Reply::Chosen(Purpose::Export, Some(to.clone())));
    bench.work();
    assert!(bench.front().status().contains("exported to"));
    assert!(std::fs::read(&to).unwrap().starts_with(b"<svg"));
    let _ = std::fs::remove_file(&to);
}

#[test]
fn requests_made_before_the_worker_comes_are_kept_for_it() {
    let mut win = Win::new(0);
    win.show(work::read(&repository_document("features/flow.graffle")).unwrap());
    assert_eq!(win.waiting.len(), 1);
    let (sender, mut requests) = unbounded_channel();
    win.employ(sender);
    assert!(win.waiting.is_empty());
    assert!(matches!(
        requests.try_recv(),
        Ok(Request::Draw {
            canvas: 0,
            grid: true,
            thumbnails: true,
            ..
        })
    ));
}

#[test]
fn a_document_is_changed_undone_and_saved() {
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "edit");
    let before = picture(bench.front()).unwrap().clone();
    assert_eq!(where_is(&bench, 3).x, 60.0);
    for command in [Command::Save, Command::Undo, Command::Redo, Command::Delete] {
        assert!(!enabled(&bench, command), "{command:?}");
    }

    // A change is made with the engine's own command, and the canvas is
    // drawn again, small pictures and all.
    let moved = Change::Move {
        canvas: 0,
        graphics: vec![3],
        by: Vec2::new(40.0, 0.0),
    };
    assert!(bench.front_mut().change(&moved));
    assert_eq!(where_is(&bench, 3).x, 100.0);
    assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
    assert_eq!(bench.work(), 1);
    let after = picture(bench.front()).unwrap().clone();
    assert!(!Arc::ptr_eq(&before, &after));
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(open.drawn[0].as_ref().unwrap().1.thumbnails.len(), 2);
    assert!(enabled(&bench, Command::Save) && enabled(&bench, Command::Undo));
    assert!(!enabled(&bench, Command::Redo));

    // Undone, the document is as its file has it again.
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 3).x, 60.0);
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    assert!(enabled(&bench, Command::Redo) && !enabled(&bench, Command::Save));
    bench.run(Command::Redo);
    assert_eq!(where_is(&bench, 3).x, 100.0);
    bench.work();

    // What cannot be done is said, and changes nothing.
    let label = Change::Move {
        canvas: 0,
        graphics: vec![9],
        by: Vec2::new(5.0, 5.0),
    };
    assert!(!bench.front_mut().change(&label));
    assert!(
        bench.front().status().contains("label of line #6"),
        "{}",
        bench.front().status()
    );

    // What is selected is deleted; a line it was joined to is let go.
    bench.front_mut().open.as_mut().unwrap().selection = vec![1];
    assert!(enabled(&bench, Command::Delete));
    bench.run(Command::Delete);
    let open = bench.front().open.as_ref().unwrap();
    assert!(open.loaded.document.canvases[0].find(1).is_none());
    assert!(open.selection.is_empty());
    assert!(!enabled(&bench, Command::Delete));
    bench.work();

    // Saved, the file holds the document and the window says so.
    let read_before = std::fs::read(&copy).unwrap();
    bench.run(Command::Save);
    assert_eq!(bench.front().status().rsplit(" — ").next(), Some("saving"));
    assert_eq!(bench.work(), 1);
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    assert!(bench.front().status().ends_with("saved"));
    assert_ne!(std::fs::read(&copy).unwrap(), read_before);
    let again = crate::work::read(&copy).unwrap();
    assert!(again.document.canvases[0].find(1).is_none());
    assert_eq!(
        again.document.canvases[0]
            .find(3)
            .unwrap()
            .bounds()
            .unwrap()
            .x,
        100.0
    );
    // Nothing more to save; and undoing past the save makes it edited
    // again.
    bench.run(Command::Save);
    assert_eq!(bench.work(), 0);
    bench.run(Command::Undo);
    assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);

    // A window with changes unsaved does not close when it is asked
    // to: it asks whether to save them, once however often it is told.
    let front = bench.app.front;
    bench.work();
    bench.app.close(front);
    bench.app.close(front);
    assert_eq!(bench.app.windows.len(), 1);
    assert!(bench.front().asking());
    // While it asks, it does nothing else.
    bench.run(Command::SelectAll);
    assert!(bench.front().open.as_ref().unwrap().selection.is_empty());
    // Cancelled, it stays as it was, and can be asked again.
    bench.run(Command::Answer(Answer::Cancel));
    assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
    assert!(bench.app.running);
    // An answer nobody is waiting for does nothing.
    bench.run(Command::Answer(Answer::Discard));
    assert_eq!(bench.app.windows.len(), 1);
    // Told to save, it writes the file, and closes when that is done.
    bench.app.close(front);
    assert!(bench.front().asking());
    let before = std::fs::read(&copy).unwrap();
    bench.app.run(front, Command::Answer(Answer::Save));
    assert_eq!(bench.app.windows.len(), 1, "not before it is written");
    bench.work();
    assert!(bench.app.windows.is_empty() && !bench.app.running);
    assert_ne!(std::fs::read(&copy).unwrap(), before);
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn the_question_before_closing_is_answered_in_the_window() {
    // Pressing one of the sheet's buttons by its words, as a person would.
    fn press(bench: &mut Bench, id: WindowId, words: &'static str) -> usize {
        driven(
            bench,
            id,
            vec![Box::new(move |harness| {
                let mut found = None;
                harness.inspect_widgets(|widget| {
                    let label = widget.downcast::<xilem::masonry::widgets::Label>();
                    if label.is_some_and(|label| label.inner().text().as_ref() == words) {
                        found = Some(widget.ctx().bounding_box().center());
                    }
                });
                let at = found.unwrap_or_else(|| panic!("no button says {words:?}"));
                harness.mouse_move(at);
                harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
                harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
            })],
        )
    }
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "question-sheet");
    let front = bench.app.front;
    let moved = Change::Move {
        canvas: 0,
        graphics: vec![3],
        by: Vec2::new(40.0, 0.0),
    };
    assert!(bench.front_mut().change(&moved));
    bench.work();
    bench.app.close(front);
    assert!(bench.front().asking());
    painted(&mut bench, "question");
    // Cancel: the window stays as it was, and asks nothing.
    assert_eq!(press(&mut bench, front, "Cancel"), 1);
    assert!(!bench.front().asking());
    assert_eq!(bench.app.windows.len(), 1);
    // Asked again and told to save: it writes, and goes.
    let before = std::fs::read(&copy).unwrap();
    bench.app.close(front);
    assert_eq!(press(&mut bench, front, "Save"), 1);
    bench.work();
    assert!(bench.app.windows.is_empty() && !bench.app.running);
    assert_ne!(std::fs::read(&copy).unwrap(), before);
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn the_primary_key_and_w_close_the_window() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, Modifiers};
    let close = || {
        TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Character("w".into()),
            modifiers: if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            },
            ..KeyboardEvent::default()
        })
    };
    // Where the menu bar is the window's own, as on Linux, Close is in
    // it, with its key. (On a Mac the system's Window menu has it.)
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "close-key");
    let front = bench.app.front;
    // With changes, it asks first.
    let moved = Change::Move {
        canvas: 0,
        graphics: vec![3],
        by: Vec2::new(40.0, 0.0),
    };
    assert!(bench.front_mut().change(&moved));
    bench.work();
    assert_eq!(told(&mut bench, front, close()), 1);
    assert!(bench.front().asking());
    bench.run(Command::Answer(Answer::Discard));
    assert!(bench.app.windows.is_empty() && !bench.app.running);
    // With none, it goes at once.
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "close-key");
    let front = bench.app.front;
    assert_eq!(told(&mut bench, front, close()), 1);
    assert!(bench.app.windows.is_empty() && !bench.app.running);
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

/// A flat document saved as something else is written zipped, as
/// OmniGraffle writes one, and stays so; the flat one is left as it was
/// (the owner's decision, 4 December 2026).
#[test]
fn saved_as_something_else_a_document_is_zipped() {
    let mut bench = Bench::new();
    let directory =
        std::env::temp_dir().join(format!("diagrand-app-zipped-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let flat = directory.join("flat.graffle");
    std::fs::copy(
        diagrand_corpus::repository_document("features/flow.graffle"),
        &flat,
    )
    .unwrap();
    bench.heard(Reply::Chosen(Purpose::Open, Some(flat.clone())));
    bench.work();
    let zipped = directory.join("zipped.graffle");
    bench.run(Command::SaveAs);
    bench.work();
    bench.heard(Reply::Chosen(Purpose::SaveAs, Some(zipped.clone())));
    bench.work();
    let form = |path: &Path| {
        diagrand_format::graffle::read_graffle_file(path)
            .unwrap()
            .form
    };
    assert_eq!(
        form(&zipped).container,
        diagrand_format::graffle::Container::Zip
    );
    assert_eq!(form(&flat), diagrand_format::graffle::Form::FLAT_XML);
    bench.run(Command::SelectAll);
    bench.run(Command::Duplicate);
    bench.run(Command::Save);
    bench.work();
    assert_eq!(
        form(&zipped).container,
        diagrand_format::graffle::Container::Zip
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn quitting_asks_about_each_document_with_changes() {
    // With nothing to lose the program ends at once.
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "quit-clean");
    bench.run(Command::Quit);
    assert!(!bench.app.running);
    // The event loop is told when the toolkit asks whether to go on,
    // and not before.
    assert!(!bench.app.ended.is_set());
    assert!(!bench.app.keep_running() && bench.app.ended.is_set());

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "quit-first");
    let first = bench.app.front;
    let copy = bench.open_copy("features/flow.graffle", "quit-second");
    let second = bench.app.front;
    let moved = Change::Move {
        canvas: 0,
        graphics: vec![3],
        by: Vec2::new(40.0, 0.0),
    };
    for id in [first, second] {
        assert!(bench.app.win(id).unwrap().change(&moved));
    }
    bench.work();
    let leaving = |bench: &mut Bench, id| bench.app.win(id).unwrap().leaving;

    // The first document with changes is asked about, and its window
    // is the one the menus now speak for.
    bench.app.run(second, Command::Quit);
    assert!(bench.app.running && bench.app.quitting);
    assert_eq!(bench.app.front, first);
    assert_eq!(leaving(&mut bench, first), Some(Leaving::Asked));
    assert_eq!(leaving(&mut bench, second), None, "one at a time");
    // Not saved: that window goes, and the next is asked about.
    bench.app.run(first, Command::Answer(Answer::Discard));
    assert_eq!(bench.app.windows.len(), 1);
    assert_eq!(leaving(&mut bench, second), Some(Leaving::Asked));
    // Cancelled: the program goes on, with that window as it was.
    bench.app.run(second, Command::Answer(Answer::Cancel));
    assert!(bench.app.running && !bench.app.quitting);
    assert_eq!(leaving(&mut bench, second), None);
    assert_eq!(bench.app.windows.len(), 1);
    // Closing a window later does not end the program by itself
    // because it was once asked to: here it is the last, so it does.
    let before = std::fs::read(&copy).unwrap();
    bench.app.run(second, Command::Quit);
    bench.app.run(second, Command::Answer(Answer::Discard));
    assert!(!bench.app.running);
    assert_eq!(std::fs::read(&copy).unwrap(), before, "nothing was written");
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn the_whole_window_is_laid_out() {
    const PAGE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    let mut bench = Bench::new();
    let empty = painted(&mut bench, "window-empty");
    // The menu bar runs along the top, with its titles in it.
    assert!(empty.colors(0..200, 13) > 2, "no menu titles");

    bench.open("features/flow.graffle");
    // The list of canvases and layers begins closed (the owner's wish,
    // 3 December 2026); here it is opened.
    assert!(!bench.front().sidebar);
    bench.run(Command::Sidebar);
    // With a shape and a line selected the inspector has every part.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 5])));
    painted(&mut bench, "window-inspector");
    bench.run(open_panel("fill.color"));
    painted(&mut bench, "window-picker");
    bench.run(Command::ColorPanel(PanelDo::Cancel));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(Vec::new())));
    // (The layers that selecting unfolded are folded again: this is about
    // the page.)
    bench.front_mut().unfolded_layers.clear();
    let open = painted(&mut bench, "window-open");
    assert!(open.colors(0..200, 13) > 2, "no menu titles");
    // The page is showing, to the right of the list of canvases.
    // (Along a row that passes under the small pictures of the layers,
    // which are pages too.)
    let page = open.along(440, PAGE);
    assert!(page.len() > 300, "the page is {} pixels wide", page.len());
    assert!(
        f64::from(page[0]) > SIDEBAR_WIDTH,
        "the page starts at {}",
        page[0]
    );

    // Without the list, the page has the width to itself.
    bench.run(Command::Sidebar);
    let wide = painted(&mut bench, "window-no-sidebar");
    let wider = wide.along(440, PAGE).len();
    assert!(wider > page.len(), "{wider} against {}", page.len());

    // With the system's menu bar there is none in the window, and
    // everything sits higher.
    let top = |picture: &Painted| (0..600).find(|&y| picture.at(300, y) == PAGE);
    bench.app.menus = MenuStyle::System;
    let system = painted(&mut bench, "window-system-menus");
    assert!(
        top(&system) < top(&wide),
        "{:?}",
        (top(&system), top(&wide))
    );
}

#[test]
fn a_new_document_is_made_and_saved_where_it_is_told() {
    let directory = std::env::temp_dir().join(format!("diagrand-app-new-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut bench = Bench::new();
    // An empty window takes the new document: one canvas, with a page.
    bench.run(Command::New);
    bench.work();
    assert_eq!(bench.titles(), ["Untitled — Diagrand"]);
    assert!(picture(bench.front()).is_some(), "and it is drawn");
    let open = bench.front().open.as_ref().unwrap();
    assert!(open.loaded.path.is_none() && !open.edited());
    assert!(open.loaded.document.canvases[0].size.is_some());
    // It can be saved at once, though nothing is changed, since it is
    // nowhere yet; and saving it asks where.
    assert!(enabled(&bench, Command::Save) && enabled(&bench, Command::SaveAs));
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(100.0, 100.0, 120.0, 60.0),
    }));
    bench.work();
    assert_eq!(bench.titles(), ["Untitled — edited — Diagrand"]);
    bench.run(Command::Save);
    assert_eq!(bench.work(), 1, "the question of where");
    assert!(bench.front().open.as_ref().unwrap().edited(), "not yet");
    // Dismissed, nothing is written and it is still nowhere.
    bench.heard(Reply::Chosen(Purpose::SaveAs, None));
    assert!(bench.front().open.as_ref().unwrap().loaded.path.is_none());
    // Told where, it is written there, and that is its name.
    let first = directory.join("first.graffle");
    bench.run(Command::Save);
    bench.work();
    bench.heard(Reply::Chosen(Purpose::SaveAs, Some(first.clone())));
    bench.work();
    assert_eq!(bench.titles(), ["first.graffle — Diagrand"]);
    let read = crate::work::read(&first).unwrap();
    assert_eq!(read.document.canvases[0].graphics().count(), 1);
    // Saved again after a change, it goes to the same place unasked.
    bench.run(Command::SelectAll);
    bench.run(Command::Duplicate);
    bench.run(Command::Save);
    bench.work();
    assert_eq!(
        crate::work::read(&first).unwrap().document.canvases[0]
            .graphics()
            .count(),
        2
    );

    // Saved as something else, the first file is left as it was, and
    // the window is of the second from then on.
    let second = directory.join("second.graffle");
    bench.run(Command::Duplicate);
    bench.run(Command::SaveAs);
    bench.work();
    bench.heard(Reply::Chosen(Purpose::SaveAs, Some(second.clone())));
    bench.work();
    assert_eq!(bench.titles(), ["second.graffle — Diagrand"]);
    let count = |path: &Path| {
        crate::work::read(path).unwrap().document.canvases[0]
            .graphics()
            .count()
    };
    assert_eq!((count(&first), count(&second)), (2, 3));

    // With a document open, a new one gets a window of its own, once its
    // brand is chosen on the sheet File ▸ New puts up.
    bench.run(Command::New);
    bench.run(Command::NewDoc(NewDo::Create));
    bench.work();
    assert_eq!(
        bench.titles(),
        ["second.graffle — Diagrand", "Untitled — Diagrand"]
    );
    // Changed and closed, it asks whether to save; told to, it asks
    // where; and only when it has been written does the window go.
    let untitled = bench.app.front;
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(10.0, 10.0, 50.0, 50.0),
    }));
    bench.work();
    bench.app.close(untitled);
    bench.work();
    bench.app.run(untitled, Command::Answer(Answer::Save));
    bench.work();
    assert_eq!(bench.app.windows.len(), 2, "it waits to be told where");
    let third = directory.join("third.graffle");
    bench.app.heard(
        untitled,
        Reply::Chosen(Purpose::SaveAs, Some(third.clone())),
    );
    bench.work();
    assert_eq!(bench.app.windows.len(), 1);
    assert_eq!(count(&third), 1);
    // Had the question of where been dismissed, it would have stayed.
    bench.run(Command::New);
    bench.run(Command::NewDoc(NewDo::Create));
    bench.work();
    let another = bench.app.front;
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(10.0, 10.0, 50.0, 50.0),
    }));
    bench.app.close(another);
    bench.app.run(another, Command::Answer(Answer::Save));
    bench
        .app
        .heard(another, Reply::Chosen(Purpose::SaveAs, None));
    assert_eq!(bench.app.windows.len(), 2);
    assert!(bench.app.win(another).unwrap().leaving.is_none());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn what_is_only_being_tried_is_never_saved() {
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "tried-not-saved");
    let text_in = |path: &Path| {
        let read = crate::work::read(path).unwrap();
        let graphic = read.document.canvases[0].find(1).unwrap().clone();
        properties::find("text").unwrap().read(&graphic)
    };
    // A change is made, so that there is something to save; then
    // words begin to be typed over the circle, which is shown without
    // its words meanwhile.
    bench.front_mut().pressed(Report::Done(Gesture::Move {
        graphics: vec![3],
        by: Vec2::new(10.0, 0.0),
    }));
    bench.front_mut().pressed(Report::Typing(true));
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::SetText {
            graphic: 1,
            text: String::new(),
            grown: None,
        })));
    let open = bench.front().open.as_ref().unwrap();
    assert!(open.tried.is_some());
    assert!(!Arc::ptr_eq(open.shown(), &open.loaded.document));
    assert!(Arc::ptr_eq(&open.loaded.document, open.session.document()));
    // Saved in the middle of that, the file has the circle's words:
    // what was written is the document, not what is being tried.
    bench.run(Command::Save);
    bench.work();
    assert_eq!(text_in(&copy).as_deref(), Some("Start"));
    // And what is tried is still what is shown.
    assert!(bench.front().open.as_ref().unwrap().tried.is_some());
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn a_window_is_the_size_that_suits_its_document() {
    let mut bench = Bench::new();
    // With no document there is no size to suit.
    assert_eq!(bench.front().fitting_size(false), None);
    // The toolkit makes the empty window, at whatever size the system
    // gives: nothing is asked for.
    drop(windows(&mut bench.app));
    assert!(bench.app.resizes.take().is_empty());

    // A document is opened in it: its first canvas is a page of 800 by
    // 600. The window is asked to be about twice the area the system
    // gives, and of such a shape that the picture's part of it is the
    // shape of the page.
    bench.open("features/flow.graffle");
    let front = bench.app.front;
    drop(windows(&mut bench.app));
    let asked = bench.app.resizes.take();
    let [(window, (width, height))] = asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(window, front);
    let area = width * height;
    assert!(
        (area / WINDOW_AREA - 1.0).abs() < 0.02,
        "{width} by {height}"
    );
    // (Here the menu bar is in the window, and takes its height too.)
    let bar = match bench.app.menus {
        MenuStyle::InWindow => diagrand_ui_kit::BAR_HEIGHT,
        MenuStyle::System => 0.0,
    };
    // (The sidebar begins closed.)
    let across = width - INSPECTOR_WIDTH - canvas::RULER;
    let down = height - TOOLBAR_HEIGHT - canvas::RULER - bar;
    assert!(
        (across / down - 800.0 / 600.0).abs() < 0.02,
        "{across} by {down}"
    );
    // The picture goes on being fitted for a moment, while the window
    // comes to that size; and it is asked once, not at every turn.
    assert!(bench.front().settling.is_some());
    drop(windows(&mut bench.app));
    assert!(bench.app.resizes.take().is_empty());

    // With the menu bar in the window, and with a panel hidden, the
    // picture's part is still the shape of the page.
    let with_bar = bench.front().fitting_size(true).unwrap();
    let without = bench.front().fitting_size(false).unwrap();
    assert_ne!(with_bar, without);
    bench.run(Command::Inspector);
    let (width, height) = bench.front().fitting_size(false).unwrap();
    let across = width - canvas::RULER;
    let down = height - TOOLBAR_HEIGHT - canvas::RULER;
    assert!((across / down - 800.0 / 600.0).abs() < 0.02);

    // A second document gets a window of its own, which is made the size
    // that suits it: nothing is asked of a window that is not there yet.
    bench.open("probes/strokes.graffle");
    assert!(!bench.front().made);
    drop(windows(&mut bench.app));
    assert!(bench.front().made);
    assert!(bench.app.resizes.take().is_empty());

    // A window is never larger than a small screen has room for, nor
    // smaller than its panels need, whatever the shape of the page.
    for (page_width, page_height) in [(200.0, 4000.0), (6000.0, 300.0), (20.0, 20.0)] {
        let win = bench.front_mut();
        let open = win.open.as_mut().unwrap();
        let mut document = Document::clone(&open.loaded.document);
        Arc::make_mut(&mut document.canvases[0]).size =
            Some(diagrand_model::Size::new(page_width, page_height));
        open.loaded = Arc::new(Loaded {
            document: Arc::new(document),
            ..Loaded::clone(&open.loaded)
        });
        let (width, height) = win.fitting_size(false).unwrap();
        assert!(width <= WINDOW_MOST.0 && height <= WINDOW_MOST.1);
        assert!(width >= WINDOW_LEAST.0 && height >= WINDOW_LEAST.1);
    }
}

#[test]
fn an_empty_window_offers_the_example_document() {
    let mut bench = Bench::new();
    let front = bench.app.front;
    assert!(bench.front().open.is_none());
    painted(&mut bench, "window-empty-offers");
    // Its button pressed, by its words, as a person would.
    driven(
        &mut bench,
        front,
        vec![Box::new(|harness| {
            let mut found = None;
            harness.inspect_widgets(|widget| {
                let label = widget.downcast::<xilem::masonry::widgets::Label>();
                if label
                    .is_some_and(|label| label.inner().text().as_ref() == "New Example Document")
                {
                    found = Some(widget.ctx().bounding_box().center());
                }
            });
            let at = found.expect("the window offers the example");
            harness.mouse_move(at);
            harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
            harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
        })],
    );
    bench.work();
    // The example, in this window, untitled, and no change yet.
    let open = bench.front().open.as_ref().expect("a document is open");
    assert_eq!(open.loaded.path, None);
    assert_eq!(open.loaded.document.canvases.len(), 5);
    assert_eq!(
        open.loaded.document.canvases[0].name,
        "Equations and a group"
    );
    assert!(!open.edited());
    assert_eq!(bench.app.windows.len(), 1);
}

/// A folder of copies for a test, empty, and the program given it.
fn autosaving(bench: &mut Bench, test: &str) -> (PathBuf, Arc<crate::autosave::Autosaves>) {
    let folder =
        std::env::temp_dir().join(format!("diagrand-copies-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let autosaves = Arc::new(crate::autosave::Autosaves::at(folder.clone()).unwrap());
    bench.app.autosaves = Some(autosaves.clone());
    bench.app.settle();
    (folder, autosaves)
}

/// The copies in a folder of copies, by name, not their notes or locks.
fn copies_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".graffle"))
        .collect();
    names.sort();
    names
}

/// A copy of a document with changes is kept a while after a change, one
/// at a time, and goes when it is saved, when undoing leaves nothing to
/// save, and when the window is closed without saving (the owner's design,
/// 4 December 2026).
#[test]
fn a_copy_of_changes_is_kept_and_goes_when_it_is_not_wanted() {
    let mut bench = Bench::new();
    let (folder, _) = autosaving(&mut bench, "kept");
    bench.open_copy("features/flow.graffle", "autosave-kept");
    assert!(copies_in(&folder).is_empty());
    bench.run(Command::AddCanvas);
    bench.work();
    assert!(bench.front().autosave_due, "waiting to keep a copy");
    assert!(copies_in(&folder).is_empty(), "not at once");
    // Another change while waiting asks for no second wait.
    bench.run(Command::AddCanvas);
    bench.heard(Reply::Waited);
    bench.work();
    let copies = copies_in(&folder);
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert!(copies[0].starts_with("flow "), "{copies:?}");
    let copy = folder.join(&copies[0]);
    let read = crate::work::read(&copy).unwrap();
    assert_eq!(read.document.canvases.len(), 4, "the changes are in it");
    // Written again, it is the same one copy.
    bench.run(Command::AddCanvas);
    bench.heard(Reply::Waited);
    bench.work();
    assert_eq!(copies_in(&folder), copies);
    // Saved: it goes.
    bench.run(Command::Save);
    bench.work();
    assert!(copies_in(&folder).is_empty());
    // Changed and kept again, then undone back to what is saved: it goes.
    bench.run(Command::AddCanvas);
    bench.heard(Reply::Waited);
    bench.work();
    assert_eq!(copies_in(&folder).len(), 1);
    bench.run(Command::Undo);
    assert!(copies_in(&folder).is_empty());
    // Closed without saving: it goes.
    bench.run(Command::AddCanvas);
    bench.heard(Reply::Waited);
    bench.work();
    assert_eq!(copies_in(&folder).len(), 1);
    bench.run(Command::Close);
    bench.run(Command::Answer(Answer::Discard));
    assert!(copies_in(&folder).is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

/// What a Diagrand that did not end as it should left is offered at
/// launch; opened, it is the document it was a copy of, with changes not
/// saved, which Save writes to that document's file; discarded, it goes.
#[test]
fn copies_left_by_a_crash_are_offered_and_opened_as_their_documents() {
    use crate::autosave::{self, Note};
    let mut bench = Bench::new();
    let (folder, autosaves) = autosaving(&mut bench, "crash");
    // The document's own file, and a crash's copy of it with a canvas
    // more, and one of a document never saved.
    let original = folder.with_extension("flow.graffle");
    std::fs::copy(repository_document("features/flow.graffle"), &original).unwrap();
    let mut changed = crate::work::read(&original).unwrap();
    let mut session = diagrand_engine::session::Session::new(Document::clone(&changed.document));
    session
        .apply(&Change::AddCanvas {
            name: Some("Kept".to_owned()),
            like: None,
        })
        .unwrap();
    changed.document = session.document().clone();
    std::fs::write(folder.join("running-9-9"), "").unwrap();
    let crashed = |name: &str, original: Option<&Path>| Note {
        original: original.map(Path::to_owned),
        name: name.to_owned(),
        written: autosave::now() - 300,
        writer: "running-9-9".to_owned(),
    };
    let file = diagrand_engine::save::file_for(&changed.file, &changed.document);
    let kept = folder.join("flow 000001.graffle");
    autosave::write(&kept, &crashed("flow.graffle", Some(&original)), &file).unwrap();
    let never = folder.join("Untitled 1 000002.graffle");
    autosave::write(&never, &crashed("Untitled", None), &file).unwrap();
    let left = autosaves.left_over();
    assert_eq!(left.len(), 2, "{left:?}");
    bench.app.windows[0].recovering = left;
    assert_eq!(bench.front().sheet(), Some(Sheet::Recover));
    painted(&mut bench, "recover-sheet");
    // Escape leaves them for next time.
    bench.run(Command::Recover(RecoverDo::Later));
    assert!(bench.front().recovering.is_empty());
    assert_eq!(copies_in(&folder).len(), 2);
    bench.app.windows[0].recovering = autosaves.left_over();

    let at = bench
        .front()
        .recovering
        .iter()
        .position(|left| left.copy == kept)
        .unwrap();
    bench.run(Command::Recover(RecoverDo::Open(at)));
    bench.work();
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(open.loaded.path.as_deref(), Some(original.as_path()));
    assert!(open.edited(), "its changes are not saved");
    assert_eq!(open.loaded.document.canvases.len(), 3);
    assert!(bench.front().title().contains("edited"));
    assert!(!kept.exists(), "the copy it was opened from is gone");
    assert!(
        bench.front().autosave_due,
        "a copy of it is kept again soon"
    );
    // The other is discarded.
    bench.run(Command::Recover(RecoverDo::DiscardAll));
    assert!(!never.exists());
    assert_eq!(bench.front().sheet(), None);
    // Saved, it is written to the document's own file.
    bench.run(Command::Save);
    bench.work();
    assert_eq!(
        crate::work::read(&original)
            .unwrap()
            .document
            .canvases
            .len(),
        3
    );
    assert!(copies_in(&folder).is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

/// The program ends at once though a worker is waiting to keep a copy of
/// a document (the owner quit within a minute of a change, answered Don't
/// Save, and the program hung with its window gone, 5 December 2026: the
/// wait was a thread put to sleep, which the runtime waits for before it
/// goes).
#[test]
fn a_wait_for_autosave_does_not_keep_the_program_from_ending() {
    let runtime = xilem::tokio::runtime::Runtime::new().unwrap();
    let (requests, taken) = xilem::tokio::sync::mpsc::unbounded_channel();
    let proxy = xilem::core::MessageProxy::new(Arc::new(Nowhere), Arc::from([]));
    runtime.spawn(work::run(proxy, taken));
    requests
        .send(Request::Wait(std::time::Duration::from_secs(60)))
        .unwrap();
    // Long enough for the worker to have taken the request up.
    std::thread::sleep(std::time::Duration::from_millis(200));
    let began = std::time::Instant::now();
    drop(runtime);
    assert!(
        began.elapsed() < std::time::Duration::from_secs(5),
        "the runtime waited {:?} to end",
        began.elapsed()
    );
}
