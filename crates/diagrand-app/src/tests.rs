//! Tests of the window: the program driven with no screen.

use diagrand_corpus::repository_document;
use diagrand_ui_kit::command::{Row, number};
use xilem::tokio::sync::mpsc::unbounded_channel;

use super::*;
use crate::work::{Type, carry_out};

/// The program with workers that work when told to.
struct Bench {
    app: App,
    /// Each window's worker: where its requests are sent, and where
    /// they arrive.
    workers: Vec<(
        WindowId,
        UnboundedSender<Request>,
        UnboundedReceiver<Request>,
    )>,
    text: Type,
}

impl Bench {
    fn new() -> Self {
        let mut bench = Self {
            app: App::new(MenuStyle::InWindow),
            workers: Vec::new(),
            text: Type::default(),
        };
        bench.staff();
        bench
    }

    /// Gives every window that has no worker one of the bench's.
    fn staff(&mut self) {
        for win in &mut self.app.windows {
            if !self.workers.iter().any(|(id, ..)| *id == win.id) {
                let (sender, requests) = unbounded_channel();
                win.employ(sender.clone());
                self.workers.push((win.id, sender, requests));
            }
        }
    }

    /// Gives every window back the bench's worker. Building a window's
    /// views in a test starts a worker of the toolkit's, which takes the
    /// bench's place, and what was asked of it then went nowhere.
    fn rehire(&mut self) {
        for (id, sender, _) in &self.workers {
            if let Some(win) = self.app.windows.iter_mut().find(|win| win.id == *id) {
                win.employ(sender.clone());
            }
        }
    }

    /// Carries out everything asked for so far, and whatever that leads
    /// to. Returns how many requests there were.
    fn work(&mut self) -> usize {
        let mut done = 0;
        loop {
            self.staff();
            let mut replies = Vec::new();
            for (id, _, requests) in &mut self.workers {
                while let Ok(request) = requests.try_recv() {
                    done += 1;
                    if let Some(reply) = carry_out(request, &self.text) {
                        replies.push((*id, reply));
                    }
                }
            }
            if replies.is_empty() {
                return done;
            }
            for (id, reply) in replies {
                self.app.heard(id, reply);
            }
        }
    }

    /// The window in front.
    fn front(&self) -> &Win {
        self.app.front().unwrap()
    }

    fn run(&mut self, command: Command) {
        self.app.run(self.app.front, command);
    }

    /// What the window in front hears from its worker.
    fn heard(&mut self, reply: Reply) {
        self.app.heard(self.app.front, reply);
    }

    /// Chooses a document in the front window's Open dialog.
    fn open(&mut self, document: &str) {
        let path = repository_document(document);
        self.heard(Reply::Chosen(Purpose::Open, Some(path)));
        self.work();
    }

    fn titles(&self) -> Vec<String> {
        self.app.windows.iter().map(Win::title).collect()
    }

    /// Opens a copy of a document that a test may change, and returns
    /// where the copy is.
    fn open_copy(&mut self, document: &str, test: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("diagrand-app-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let copy = directory.join(Path::new(document).file_name().unwrap());
        std::fs::copy(repository_document(document), &copy).unwrap();
        self.heard(Reply::Chosen(Purpose::Open, Some(copy.clone())));
        self.work();
        copy
    }

    /// The window in front, to change.
    fn front_mut(&mut self) -> &mut Win {
        let front = self.app.front;
        self.app.win(front).unwrap()
    }
}

fn picture(win: &Win) -> Option<&Arc<diagrand_render::DisplayList>> {
    let open = win.open.as_ref()?;
    open.drawn[open.canvas]
        .as_ref()
        .map(|(_, drawn)| &drawn.picture)
}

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
fn menus_say_what_can_be_done_now() {
    let mut bench = Bench::new();
    let entry = |win: &Win, wanted: Command| {
        let menus = win.menus();
        let (rows, commands) = number(&menus);
        rows.iter()
            .flat_map(|menu| &menu.rows)
            .find_map(|row| match row {
                Row::Entry {
                    index,
                    enabled,
                    checked,
                    ..
                } if commands[*index] == wanted => Some((*enabled, *checked)),
                _ => None,
            })
    };
    // With nothing open there is nothing to export or magnify.
    assert_eq!(entry(bench.front(), Command::Open), Some((true, None)));
    assert_eq!(entry(bench.front(), Command::Export), Some((false, None)));
    assert_eq!(entry(bench.front(), Command::ZoomIn), Some((false, None)));
    assert_eq!(entry(bench.front(), Command::Canvas(0)), None);

    bench.open("features/flow.graffle");
    assert_eq!(entry(bench.front(), Command::Export), Some((true, None)));
    assert_eq!(
        entry(bench.front(), Command::Canvas(0)),
        Some((true, Some(true)))
    );
    assert_eq!(
        entry(bench.front(), Command::Canvas(1)),
        Some((true, Some(false)))
    );
    assert_eq!(
        entry(bench.front(), Command::PreviousCanvas),
        Some((false, None))
    );
    assert_eq!(
        entry(bench.front(), Command::NextCanvas),
        Some((true, None))
    );
    assert_eq!(
        entry(bench.front(), Command::Rulers),
        Some((true, Some(true)))
    );
    bench.run(Command::Rulers);
    bench.run(Command::NextCanvas);
    assert_eq!(
        entry(bench.front(), Command::Rulers),
        Some((true, Some(false)))
    );
    assert_eq!(
        entry(bench.front(), Command::NextCanvas),
        Some((false, None))
    );

    // In the window, every shortcut in the menus is a key. With the
    // system's menu bar, the keys that are in no menu are, and those of
    // the menus that have no Command in them, which the system does not
    // run: Backspace, and the letters that take a tool.
    let menus = bench.front().menus();
    let in_window = bench.front().keys(MenuStyle::InWindow, &menus);
    assert!(in_window.iter().any(|key| key.command == Command::Open));
    let beside_system = bench.front().keys(MenuStyle::System, &menus);
    assert!(beside_system.iter().all(|key| !key.shortcut.primary));
    assert!(
        beside_system.iter().any(|key| {
            key.command == Command::Delete && key.shortcut.key == KeyName::Backspace
        })
    );
    assert!(
        beside_system
            .iter()
            .any(|key| key.command == Command::DrawLine)
    );
    assert!(!beside_system.iter().any(|key| key.command == Command::Open));
    // No key is bound twice.
    for (index, key) in in_window.iter().enumerate() {
        assert!(
            !in_window[..index]
                .iter()
                .any(|other| other.shortcut == key.shortcut),
            "{:?} is bound twice",
            key.shortcut
        );
    }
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
fn a_tool_is_kept_by_a_double_click_or_a_click_with_shift() {
    use xilem::masonry::core::keyboard::Modifiers;
    use xilem::masonry::core::{
        PointerButton, PointerButtonEvent, PointerEvent, PointerInfo, PointerState, PointerType,
    };
    use xilem::masonry::dpi::PhysicalPosition;
    // A click on a tool's button, found by its name, which the toolbar
    // gives as the name and the key ("Shape (s)"); the well's says "tool".
    fn click(bench: &mut Bench, id: WindowId, tool: &'static str, count: u8, modifiers: Modifiers) {
        driven(
            bench,
            id,
            vec![Box::new(move |harness| {
                let mut found = None;
                harness.inspect_widgets(|widget| {
                    let icon = widget.downcast::<diagrand_ui_kit::Icon>();
                    if icon.is_some_and(|icon| {
                        icon.inner().description().starts_with(&format!("{tool} ("))
                    }) {
                        found = Some(widget.ctx().bounding_box().center());
                    }
                });
                let at = found.unwrap_or_else(|| panic!("no button for {tool:?}"));
                harness.mouse_move(at);
                let state = PointerState {
                    position: PhysicalPosition::new(at.x, at.y),
                    count,
                    modifiers,
                    ..PointerState::default()
                };
                let event = |state: PointerState| PointerButtonEvent {
                    button: Some(PointerButton::Primary),
                    pointer: PointerInfo {
                        pointer_id: None,
                        persistent_device_id: None,
                        pointer_type: PointerType::Mouse,
                    },
                    state,
                };
                harness.process_pointer_event(PointerEvent::Down(event(state.clone())));
                harness.process_pointer_event(PointerEvent::Up(event(state)));
            })],
        );
    }
    let draw = |bench: &mut Bench, x: f64| {
        bench.front_mut().pressed(Report::Done(Gesture::AddShape {
            bounds: diagrand_model::Rect::new(x, 400.0, 40.0, 40.0),
        }));
        bench.work();
    };
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "kept-tools");
    let front = bench.app.front;
    let none = Modifiers::empty();

    // A click takes the tool for one use.
    click(&mut bench, front, "Shape", 1, none);
    assert_eq!(bench.front().tool, Mode::Shape);
    assert!(!bench.front().tool_kept);
    painted(&mut bench, "tool-once");
    draw(&mut bench, 500.0);
    assert_eq!(bench.front().tool, Mode::Select, "put down after one use");

    // A double click keeps it, use after use.
    click(&mut bench, front, "Shape", 1, none);
    click(&mut bench, front, "Shape", 2, none);
    assert!(bench.front().tool_kept);
    painted(&mut bench, "tool-kept");
    draw(&mut bench, 500.0);
    draw(&mut bench, 560.0);
    assert_eq!(bench.front().tool, Mode::Shape, "kept after two uses");

    // Another tool chosen, the first is let go, and what it made is
    // selected; that one is for one use.
    click(&mut bench, front, "Line", 1, none);
    assert_eq!(bench.front().tool, Mode::Line);
    assert!(!bench.front().tool_kept);
    assert_eq!(bench.front().open.as_ref().unwrap().selection.len(), 2);

    // A click with Shift keeps it too; Select puts it down.
    click(&mut bench, front, "Text", 1, Modifiers::SHIFT);
    assert_eq!(bench.front().tool, Mode::Text);
    assert!(bench.front().tool_kept);
    click(&mut bench, front, "Select", 1, none);
    assert_eq!(bench.front().tool, Mode::Select);
    assert!(!bench.front().tool_kept);

    // Put down by Select, a kept tool leaves all it made selected, so
    // that it can be changed at once; what was deleted meanwhile is not.
    click(&mut bench, front, "Shape", 2, none);
    let before = bench.front().open.as_ref().unwrap().selection.clone();
    for x in [300.0, 360.0, 420.0] {
        draw(&mut bench, x);
        // While it is kept, nothing it makes is selected, as in
        // OmniGraffle: the inspector stays the tool's.
        assert_eq!(bench.front().open.as_ref().unwrap().selection, before);
    }
    let made = bench.front().kept_made.1.clone();
    assert_eq!(made.len(), 3);
    let last = made[2];
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![last])));
    bench.run(Command::Delete);
    bench.work();
    click(&mut bench, front, "Select", 1, none);
    assert_eq!(
        bench.front().open.as_ref().unwrap().selection,
        made[..2],
        "the two left of the three drawn"
    );
    // Taken up and put down for one use, it selects only what it made.
    click(&mut bench, front, "Shape", 1, none);
    draw(&mut bench, 480.0);
    let one = bench.front().open.as_ref().unwrap().selection.clone();
    assert_eq!(one.len(), 1);
    assert_eq!(bench.front().tool, Mode::Select);
}

#[test]
fn a_drawing_tool_draws_in_the_style_set_while_it_is_in_hand() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "tool-style");
    let width_of = |bench: &Bench, id: i64| -> String {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        properties::find("stroke.width")
            .unwrap()
            .read(canvas.find(id).unwrap())
            .unwrap()
    };
    let draw = |bench: &mut Bench, y: f64| -> i64 {
        bench.front_mut().pressed(Report::Done(Gesture::AddLine {
            tail: EndPlace::Free(diagrand_model::Point::new(500.0, y)),
            via: Vec::new(),
            head: EndPlace::Free(diagrand_model::Point::new(600.0, y)),
        }));
        bench.work();
        bench.front().open.as_ref().unwrap().selection[0]
    };
    // With the line tool in hand, the inspector is about the line not yet
    // drawn, and what is set there is not a change to the document.
    bench.run(Command::DrawLine);
    assert_eq!(bench.front().tab, Tab::Object);
    bench.run(Command::Set("stroke.width", Setting::To("3")));
    bench.run(Command::Set(
        "stroke.color",
        Setting::Color([0xC0, 0, 0, 0xFF]),
    ));
    assert!(!bench.front().open.as_ref().unwrap().edited());
    painted(&mut bench, "tool-style");
    let first = draw(&mut bench, 500.0);
    assert_eq!(width_of(&bench, first), "3");
    // Made wider after it was drawn, it leaves the tool as it was.
    bench.run(Command::Set("stroke.width", Setting::To("5")));
    assert_eq!(width_of(&bench, first), "5");
    bench.run(Command::DrawLine);
    let second = draw(&mut bench, 540.0);
    assert_eq!(width_of(&bench, second), "3");
    let canvas = &bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0];
    assert_eq!(
        properties::find("stroke.color")
            .unwrap()
            .read(canvas.find(second).unwrap())
            .as_deref(),
        Some("#C00000")
    );
    // A drawing is one step to undo, style and all.
    bench.run(Command::Undo);
    assert!(
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .find(second)
            .is_none()
    );
}

#[test]
fn a_style_on_the_canvas_is_taken_from_the_panel_under_the_well() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "styles-panel");
    let read = |bench: &Bench, id: i64, name: &str| -> Option<String> {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        properties::find(name)?.read(canvas.find(id)?)
    };
    // Only a drawing tool has styles to show.
    bench.run(Command::Styles);
    assert!(bench.front().styles.is_none());

    // The text tool's say the font family, first, whatever else they say:
    // the brand's, the first of its families this machine has.
    bench.run(Command::WriteText);
    bench.run(Command::Styles);
    let panel = bench.front().styles.as_ref().expect("open");
    let light = diagrand_engine::brand::Brand::light();
    let family = light.fonts[0]
        .chosen(&mut crate::choices::is_installed)
        .0
        .to_owned();
    assert!(
        panel.current.starts_with(&format!("Text, {family}")),
        "{} in {family}",
        panel.current
    );
    assert!(
        panel
            .choices
            .iter()
            .all(|(_, said)| said.starts_with("Text, ") && said.len() > "Text, ".len()),
        "{:?}",
        panel.choices
    );
    bench.run(Command::Select);
    // Its small pictures, asked for, come and go unseen.
    bench.work();

    // The shape tool's: its own, and the six of the canvas's shapes.
    bench.run(Command::DrawShape("Rectangle"));
    bench.run(Command::Styles);
    let panel = bench.front().styles.as_ref().expect("open");
    // Begun in the brand's style for shapes (the Default brand's).
    assert_eq!(
        panel.current,
        "Rectangle, stroke: Gray, width: 2, corner: 4"
    );
    // The brand's styles for shapes come first: Light has one.
    assert_eq!(
        panel.brand,
        [(
            0,
            "Standard Shape: Rectangle, stroke: Gray, width: 2, corner: 4".to_owned()
        )]
    );
    assert_eq!(panel.choices.len(), 6, "{:?}", panel.choices);
    // The style last drawn in first: by the newest graphic of each.
    let ids: Vec<i64> = panel.choices.iter().map(|(id, _)| *id).collect();
    assert!(ids.windows(2).all(|pair| pair[0] > pair[1]), "{ids:?}");
    // #3, the dashed box, is described by how it differs.
    let (_, said) = panel.choices.iter().find(|(id, _)| *id == 3).unwrap();
    assert!(
        said.contains("dash: 1") && said.contains("fill: Light Blue, to: White"),
        "{said}"
    );
    // Its pictures come from the worker: one for the style in use, one
    // for the brand's and one for each choice.
    assert_eq!(bench.work(), 1);
    let panel = bench.front().styles.as_ref().unwrap();
    assert_eq!(panel.pictures.len(), 8);
    assert!(panel.pictures.iter().all(Option::is_some));
    painted(&mut bench, "styles-panel");

    // Chosen, it is how the tool draws from then on, outline and all, and
    // the panel goes.
    let outline = read(&bench, 3, "shape").unwrap();
    bench.run(Command::TakeStyle(3));
    assert!(bench.front().styles.is_none());
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(500.0, 500.0, 80.0, 40.0),
    }));
    bench.work();
    let made = bench.front().open.as_ref().unwrap().selection[0];
    for name in ["fill.color", "stroke.dash", "stroke.width", "shape"] {
        assert_eq!(read(&bench, made, name), read(&bench, 3, name), "{name}");
    }
    assert_eq!(read(&bench, made, "shape"), Some(outline));
    // That style is now the one last drawn in, and comes first.
    bench.run(Command::DrawShape("Rectangle"));
    bench.run(Command::Styles);
    let panel = bench.front().styles.as_ref().unwrap();
    assert_eq!(panel.choices[0].0, made, "{:?}", panel.choices);
    assert_eq!(panel.choices.len(), 6, "still six styles");

    // The line tool's: #7 is the red orthogonal one.
    bench.run(Command::DrawLine);
    bench.run(Command::Styles);
    let panel = bench.front().styles.as_ref().unwrap();
    assert_eq!(panel.choices.len(), 2, "{:?}", panel.choices);
    // Anything else done puts it away.
    bench.run(Command::Fit);
    assert!(bench.front().styles.is_none());
    bench.run(Command::Styles);
    bench.run(Command::TakeStyle(7));
    bench.front_mut().pressed(Report::Done(Gesture::AddLine {
        tail: EndPlace::Free(diagrand_model::Point::new(500.0, 600.0)),
        via: Vec::new(),
        head: EndPlace::Free(diagrand_model::Point::new(600.0, 640.0)),
    }));
    bench.work();
    let made = bench.front().open.as_ref().unwrap().selection[0];
    for name in ["stroke.color", "line.type", "head"] {
        assert_eq!(read(&bench, made, name), read(&bench, 7, name), "{name}");
    }

    // The brand's style for lines is offered, and taken: the tool draws in
    // it again, as when it began.
    bench.run(Command::DrawLine);
    bench.run(Command::Styles);
    let panel = bench.front().styles.as_ref().unwrap();
    assert_eq!(panel.brand.len(), 1, "{:?}", panel.brand);
    assert_eq!(panel.brand[0].0, 1);
    assert!(
        panel.brand[0].1.starts_with("Standard Line: "),
        "{:?}",
        panel.brand
    );
    bench.run(Command::TakeBrandStyle(1));
    bench.front_mut().pressed(Report::Done(Gesture::AddLine {
        tail: EndPlace::Free(diagrand_model::Point::new(500.0, 700.0)),
        via: Vec::new(),
        head: EndPlace::Free(diagrand_model::Point::new(600.0, 740.0)),
    }));
    bench.work();
    let made = bench.front().open.as_ref().unwrap().selection[0];
    assert_eq!(read(&bench, made, "stroke.width").as_deref(), Some("2"));
    assert_eq!(
        read(&bench, made, "stroke.color").as_deref(),
        Some("#666666")
    );
    assert_eq!(read(&bench, made, "shadow").as_deref(), Some("no"));
    // The text tool's is Light's Text, black words.
    bench.run(Command::WriteText);
    bench.run(Command::Styles);
    let panel = bench.front().styles.as_ref().unwrap();
    assert_eq!(panel.brand.len(), 1, "{:?}", panel.brand);
    assert!(
        panel.brand[0].1.starts_with("Standard Text: "),
        "{:?}",
        panel.brand
    );
}

#[test]
fn a_press_anywhere_but_on_the_styles_panel_puts_it_away() {
    // A press let go where some words are, or at a place.
    fn press_at(
        bench: &mut Bench,
        id: WindowId,
        at: impl Fn(&mut Shown) -> kurbo::Point + 'static,
    ) {
        driven(
            bench,
            id,
            vec![Box::new(move |harness| {
                let at = at(harness);
                harness.mouse_move(at);
                harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
                harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
            })],
        );
    }
    fn words(text: &'static str) -> impl Fn(&mut Shown) -> kurbo::Point {
        move |harness| {
            let mut found = None;
            harness.inspect_widgets(|widget| {
                let label = widget.downcast::<xilem::masonry::widgets::Label>();
                if label.is_some_and(|label| label.inner().text().starts_with(text)) {
                    found = Some(widget.ctx().bounding_box().center());
                }
            });
            found.unwrap_or_else(|| panic!("no words {text:?}"))
        }
    }
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "styles-away");
    let front = bench.app.front;
    let open = |bench: &mut Bench| {
        bench.run(Command::DrawShape("Rectangle"));
        bench.run(Command::Styles);
        bench.work();
        assert!(bench.front().styles.is_some());
    };
    open(&mut bench);
    // On the panel, but on no row: it stays.
    press_at(&mut bench, front, words("Canvas Styles"));
    assert!(bench.front().styles.is_some(), "a press on the panel");
    // On the canvas: it goes, and the canvas hears nothing of the press.
    let selection = bench.front().open.as_ref().unwrap().selection.clone();
    press_at(&mut bench, front, |_| kurbo::Point::new(450.0, 500.0));
    assert!(bench.front().styles.is_none(), "a press on the canvas");
    assert_eq!(bench.front().open.as_ref().unwrap().selection, selection);
    // On the well: it goes, and does not come back.
    open(&mut bench);
    press_at(&mut bench, front, |harness| {
        let mut found = None;
        harness.inspect_widgets(|widget| {
            let icon = widget.downcast::<diagrand_ui_kit::Icon>();
            if icon.is_some_and(|icon| icon.inner().description().contains("its styles")) {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        found.expect("the well")
    });
    assert!(bench.front().styles.is_none(), "a press on the well");
    // On a row: its style is taken, and it goes.
    open(&mut bench);
    press_at(&mut bench, front, words("Diamond"));
    assert!(bench.front().styles.is_none());
    assert_eq!(bench.front().shape, "Diamond");
}

#[test]
fn both_colors_of_a_gradient_are_picked_alike() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "gradient");
    let read = |bench: &Bench, name: &str| -> Option<String> {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        properties::find(name)?.read(canvas.find(3)?)
    };
    // #3 fills from light blue to white.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    assert_eq!(read(&bench, "fill").as_deref(), Some("linear"));
    // The To color has a picker of its own, which the From's is not.
    bench.run(open_panel("fill.color2"));
    assert_eq!(panel_of(&bench), Some("fill.color2"));
    painted(&mut bench, "gradient-to");
    bench
        .front_mut()
        .picked("fill.color2", [0xC0, 0x00, 0x00, 0xFF], true);
    assert_eq!(read(&bench, "fill.color2").as_deref(), Some("#C00000"));
    assert_eq!(read(&bench, "fill.color").as_deref(), Some("#DAE8FC"));
    // And squares of its own, which give it a color as the From's do.
    bench.run(Command::Set(
        "fill.color2",
        Setting::Color([0xFF, 0xF2, 0xCC, 0xFF]),
    ));
    assert_eq!(read(&bench, "fill.color2").as_deref(), Some("#FFF2CC"));
}

#[test]
fn a_color_square_says_what_its_color_is_called() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "square-names");
    let front = bench.app.front;
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    // The squares are in the panel a color is chosen in.
    bench.run(open_panel("fill.color"));
    // What each control with words to show beside it says.
    let said = Arc::new(std::sync::Mutex::new(Vec::new()));
    let into = said.clone();
    driven(
        &mut bench,
        front,
        vec![Box::new(move |harness| {
            harness.inspect_widgets(|widget| {
                if let Some(tipped) = widget.downcast::<diagrand_ui_kit::Tooltipped>() {
                    into.lock().unwrap().push(tipped.inner().text().to_owned());
                }
            });
        })],
    );
    let said = said.lock().unwrap();
    // The brand's white and dark red, by name and exactly.
    for words in [
        "White (#FFFFFF)",
        "Dark Red (#990000)",
        "Light Gray (#E6E6E6)",
    ] {
        assert!(said.iter().any(|said| said == words), "{words} in {said:?}");
    }
    // And the colors the document uses that the brand lacks; and the
    // swatch of the inspector, which says the fill's own: #3 is light
    // blue, twice over, a square of the panel and the swatch.
    let blue = said
        .iter()
        .filter(|said| *said == "Light Blue (#DAE8FC)")
        .count();
    assert!(blue >= 2, "{said:?}");
    // A swatch over things of several colors says so.
    drop(said);
    bench.run(Command::ColorPanel(PanelDo::Cancel));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 3])));
    let said = Arc::new(std::sync::Mutex::new(Vec::new()));
    let into = said.clone();
    driven(
        &mut bench,
        front,
        vec![Box::new(move |harness| {
            harness.inspect_widgets(|widget| {
                if let Some(tipped) = widget.downcast::<diagrand_ui_kit::Tooltipped>() {
                    into.lock().unwrap().push(tipped.inner().text().to_owned());
                }
            });
        })],
    );
    assert!(said.lock().unwrap().iter().any(|said| said == "Mixed"));
}

#[test]
fn words_typed_over_keep_their_styles_and_the_format_menu_sets_them() {
    use diagrand_engine::properties::has_several_styles;
    let mut bench = Bench::new();
    bench.open_copy("features/styled.graffle", "styled-typing");
    let rich = |bench: &Bench| {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        let rtf = canvas
            .find(1)
            .unwrap()
            .as_shape()
            .unwrap()
            .text
            .rtf
            .clone()
            .unwrap();
        diagrand_text::rtf::read_attributed(&rtf).attributed
    };
    // The editor hands back the words with a word changed and the styles
    // kept: they stay bold and red, and nothing is said of losing them.
    let mut text = rich(&bench);
    let at = text.text.find("record").unwrap();
    text.replace(at..at + 6, "file", None);
    bench.front_mut().pressed(Report::Done(Gesture::SetRich {
        graphic: 1,
        text,
        grown: None,
    }));
    bench.work();
    let now = rich(&bench);
    assert!(now.text.starts_with("Save the file"), "{:?}", now.text);
    let canvas = &bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0];
    assert!(has_several_styles(canvas.find(1).unwrap()));
    assert!(!bench.front().said().contains("several styles"));
    // With the shape selected and nothing typed, Format sets all its words,
    // and is one step to undo.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    assert!(enabled(&bench, Command::Format(TextFormat::Underline)));
    bench.run(Command::Format(TextFormat::Underline));
    assert!(rich(&bench).runs.iter().all(|run| run.attributes.underline));
    bench.run(Command::Undo);
    assert!(
        rich(&bench)
            .runs
            .iter()
            .all(|run| !run.attributes.underline)
    );
    // Nothing selected, there is nothing for it to set.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(Vec::new())));
    assert!(!enabled(&bench, Command::Format(TextFormat::Bold)));
}

#[test]
fn the_inspector_reads_mixed_and_sets_the_words_typed_or_all_of_them() {
    use diagrand_engine::properties::Reading;
    let mut bench = Bench::new();
    bench.open_copy("features/styled.graffle", "mixed");
    let reading = |bench: &Bench, name: &str| {
        let win = bench.front();
        let open = win.open.as_ref().unwrap();
        win.reading(name, &open.loaded.document.canvases[open.canvas])
    };
    // The shape selected: three of its properties of words differ in its
    // words, and read Mixed; its size is one.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    for name in ["font", "text.color", "text.align"] {
        assert_eq!(reading(&bench, name), Some(Reading::Mixed), "{name}");
    }
    assert_eq!(
        reading(&bench, "font.size"),
        Some(Reading::One("12".into()))
    );
    painted(&mut bench, "inspector-mixed");
    open_only(&mut bench, &["Font", "Text Position"]);
    painted(&mut bench, "inspector-mixed-words");
    // Left chosen for the shape: every line is left, and it reads so.
    bench.run(Command::Set("text.align", Setting::To("left")));
    assert_eq!(
        reading(&bench, "text.align"),
        Some(Reading::One("left".into()))
    );

    // While words are typed with "Save" selected, the inspector is about
    // them: their font, and a color given goes to them, through the editor.
    let canvas = &bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0];
    let rtf = canvas
        .find(1)
        .unwrap()
        .as_shape()
        .unwrap()
        .text
        .rtf
        .clone()
        .unwrap();
    let text = diagrand_text::rtf::read_attributed(&rtf).attributed;
    bench.front_mut().pressed(Report::Typing(true));
    bench.front_mut().pressed(Report::Words {
        on: Some(1),
        text,
        selection: 0..4,
        typing: None,
    });
    assert_eq!(
        reading(&bench, "font"),
        Some(Reading::One("HelveticaNeue-Bold".into()))
    );
    bench.run(Command::Set(
        "text.color",
        Setting::Color([0, 0x80, 0, 0xFF]),
    ));
    assert!(
        matches!(
            bench.front().command.1,
            ViewCommand::Format(TextFormat::Color([red, _, _, _])) if red == 0.0
        ),
        "{:?}",
        bench.front().command
    );
    // Not of words, the fill is the shape's still.
    assert_eq!(reading(&bench, "fill"), Some(Reading::One("solid".into())));
    bench.front_mut().pressed(Report::Typing(false));

    // Two shapes of different fills: Mixed.
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "mixed-fills");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    assert_eq!(reading(&bench, "fill.color"), Some(Reading::Mixed));
    assert_eq!(reading(&bench, "fill"), Some(Reading::One("solid".into())));
}

#[test]
fn words_are_styled_before_the_shape_they_go_in_is_drawn() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "styled-before");
    let read = |bench: &Bench, id: i64, name: &str| -> Option<String> {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        properties::find(name)?.read(canvas.find(id)?)
    };
    // The shape tool in hand, its words given a size and a color in the
    // inspector, before anything is drawn.
    bench.run(Command::DrawShape("Rectangle"));
    bench.run(Command::Set("font.size", Setting::To("24")));
    bench.run(Command::Set(
        "text.color",
        Setting::Color([0xC0, 0, 0, 0xFF]),
    ));
    {
        let win = bench.front();
        let canvas = &win.open.as_ref().unwrap().loaded.document.canvases[0];
        assert_eq!(
            win.reading("font.size", canvas),
            Some(properties::Reading::One("24".into()))
        );
    }
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(500.0, 500.0, 120.0, 60.0),
    }));
    bench.work();
    // The shape drawn has them as its own, with no words yet: the words
    // typed into it will begin in them.
    let made = bench.front().open.as_ref().unwrap().selection[0];
    assert_eq!(read(&bench, made, "text").as_deref(), Some(""));
    assert_eq!(read(&bench, made, "font.size").as_deref(), Some("24"));
    assert_eq!(read(&bench, made, "text.color").as_deref(), Some("#C00000"));
    let canvas = &bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0];
    assert_eq!(canvas.find(made).unwrap().font.size, Some(24.0));
}

#[test]
fn arrowheads_and_fonts_are_chosen_from_pop_up_lists() {
    // What the pop-up list for `name` shows as chosen; and, with `open`,
    // a picture of it opened, under the name given.
    fn shown(bench: &mut Bench, name: &'static str, open: Option<&'static str>) -> Option<usize> {
        let front = bench.app.front;
        let found = Arc::new(std::sync::Mutex::new(None));
        let into = found.clone();
        let mut steps: Vec<Step> = vec![Box::new(move |harness| {
            *into.lock().unwrap() = Some(pop_up(harness, name));
        })];
        if let Some(picture) = open {
            let found = found.clone();
            steps.push(Box::new(move |harness| {
                let (_, at) = found.lock().unwrap().expect("found above");
                harness.mouse_move(at);
                harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
                harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
                if let Ok(directory) = std::env::var("DIAGRAND_APP_DUMP") {
                    let _ = harness
                        .render()
                        .save(std::path::Path::new(&directory).join(picture));
                }
            }));
        }
        driven(bench, front, steps);
        let (chosen, _) = found.lock().unwrap().expect("found above");
        chosen
    }
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "pop-up-lists");
    // #6 is a line with a filled arrow at its head and none at its tail.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![6])));
    open_only(&mut bench, &["Line"]);
    let (_, names) = crate::choices::arrowheads(false);
    let filled = names.iter().position(|name| *name == "FilledArrow");
    assert_eq!(
        shown(&mut bench, "head", Some("arrowheads-open.png")),
        filled
    );
    assert_eq!(shown(&mut bench, "tail", None), Some(0));

    // #1 is a circle, and the outlines are offered with a picture of each.
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "pop-up-outlines");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    open_only(&mut bench, &["Shape"]);
    let (_, names) = crate::choices::outlines();
    let circle = names.iter().position(|name| *name == "Circle");
    assert_eq!(
        shown(&mut bench, "shape", Some("outlines-open.png")),
        circle
    );

    // The styled words: in two fonts, so Mixed, which no row is.
    let mut bench = Bench::new();
    bench.open_copy("features/styled.graffle", "pop-up-fonts");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    open_only(&mut bench, &["Font"]);
    assert_eq!(shown(&mut bench, "font", Some("fonts-open.png")), None);
    // All of it in one font, it is that one.
    bench.run(Command::Set("font", Setting::To("HelveticaNeue")));
    // The brand's families as the window offers them: the first of each
    // font's that this machine has.
    let brand: Vec<String> = diagrand_engine::brand::Brand::light()
        .fonts
        .iter()
        .map(|font| font.chosen(&mut crate::choices::is_installed).0.to_owned())
        .collect();
    let (_, names, _) = crate::choices::fonts(Some("HelveticaNeue"), &brand, &[]);
    let at = shown(&mut bench, "font", None).expect("a font in force");
    assert!(names[at] == "HelveticaNeue", "{:?}", names);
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

#[test]
fn the_primary_key_and_c_and_v_copy_and_paste() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, Modifiers};
    let with_primary = |letter: &str| {
        TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Character(letter.into()),
            modifiers: if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            },
            ..KeyboardEvent::default()
        })
    };
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "copy-keys");
    let front = bench.app.front;
    bench.front_mut().open.as_mut().unwrap().selection = vec![3];
    let count = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .graphics()
            .count()
    };
    let before = count(&bench);
    told(&mut bench, front, with_primary("c"));
    assert!(bench.app.clipboard.is_some(), "the copy was not made");
    // The toolkit's event loop never passes the primary key and V on as a
    // key: it sends what is on the system's clipboard as a paste.
    told(&mut bench, front, TextEvent::ClipboardPaste(String::new()));
    bench.work();
    assert_eq!(count(&bench), before + 1, "nothing was pasted");
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn while_words_are_typed_the_edit_menu_is_theirs() {
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "copy-words");
    bench.front_mut().open.as_mut().unwrap().selection = vec![3];
    bench.front_mut().words = Some(Words {
        on: Some(3),
        text: diagrand_text::attributed::AttributedText::plain("Save record"),
        selection: 0..4,
        typing: None,
    });
    // The menu's Copy is there for them, without its key, which reaches
    // the editor as a key; Delete, and what would change the document
    // under the typing, wait.
    bench.front_mut().keys = Keys::Canvas;
    let entry = |bench: &Bench, command: Command| {
        bench
            .front()
            .menus()
            .iter()
            .flat_map(|menu| menu.items.iter())
            .find_map(|item| match item {
                Item::Entry(entry) if entry.command == command => {
                    Some((entry.enabled, entry.shortcut.is_some()))
                }
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(entry(&bench, Command::Copy), (true, false));
    assert_eq!(entry(&bench, Command::SelectAll), (true, false));
    assert!(!entry(&bench, Command::Delete).0);
    assert!(!entry(&bench, Command::Lock(true)).0);
    // Copy and Cut go to the words (the editor, which is not here), and
    // the shape is neither copied nor cut.
    let before = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .graphics()
        .count();
    bench.run(Command::Copy);
    bench.run(Command::Cut);
    bench.work();
    assert!(bench.app.clipboard.is_none(), "the shape was copied");
    let after = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .graphics()
        .count();
    assert_eq!(after, before, "the shape was cut");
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
fn what_the_pointer_did_on_the_canvas_changes_the_document() {
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "gesture");
    let bounds = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0]
            .find(id)
            .unwrap()
            .bounds()
            .unwrap()
    };
    // Choosing changes no document.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    assert_eq!(bench.front().open.as_ref().unwrap().selection, [3]);
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    assert_eq!(bench.work(), 0);

    // A drag moves, and the line to what moved follows.
    bench.front_mut().pressed(Report::Done(Gesture::Move {
        graphics: vec![3],
        by: Vec2::new(40.0, 20.0),
    }));
    assert_eq!(bounds(&bench, 3).origin(), kurbo::Point::new(100.0, 350.0));
    assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
    assert_eq!(bench.work(), 1);
    // What was selected still is.
    assert_eq!(bench.front().open.as_ref().unwrap().selection, [3]);

    // A handle resizes; one undo takes back one press.
    bench.front_mut().pressed(Report::Done(Gesture::Resize {
        graphic: 3,
        bounds: diagrand_model::Rect::new(100.0, 350.0, 200.0, 80.0),
    }));
    assert_eq!(bounds(&bench, 3).width, 200.0);
    bench.run(Command::Undo);
    assert_eq!(
        bounds(&bench, 3),
        diagrand_model::Rect::new(100.0, 350.0, 160.0, 60.0)
    );
    bench.run(Command::Undo);
    assert_eq!(bounds(&bench, 3).x, 60.0);

    // Turning to another canvas lets the selection go.
    bench.run(Command::NextCanvas);
    assert!(bench.front().open.as_ref().unwrap().selection.is_empty());
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn a_drag_is_shown_as_it_goes_and_changes_the_document_once() {
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "trying");
    let shown = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        open.shown().canvases[0]
            .find(id)
            .unwrap()
            .bounds()
            .unwrap()
            .x
    };
    let held = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        open.session.document().canvases[0]
            .find(id)
            .unwrap()
            .bounds()
            .unwrap()
            .x
    };
    let moved = |by: f64| Gesture::Move {
        graphics: vec![3],
        by: Vec2::new(by, 0.0),
    };
    let before = picture(bench.front()).unwrap().clone();

    // Part way through a drag: what is shown is the document as the
    // drag would leave it, drawn again; the document itself is as it
    // was, and there is nothing to undo or to save.
    bench.front_mut().pressed(Report::Trying(Some(moved(10.0))));
    assert_eq!((shown(&bench, 3), held(&bench, 3)), (70.0, 60.0));
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    assert!(!bench.front().open.as_ref().unwrap().session.can_undo());
    assert_eq!(bench.work(), 1);
    let part_way = picture(bench.front()).unwrap().clone();
    assert!(!Arc::ptr_eq(&before, &part_way));

    // The pointer moves on faster than the canvas is drawn: one
    // drawing is in hand at a time, and the next is of wherever the
    // drag has got to by then.
    for by in [20.0, 30.0, 40.0, 50.0] {
        bench.front_mut().pressed(Report::Trying(Some(moved(by))));
    }
    assert_eq!(shown(&bench, 3), 110.0);
    assert_eq!(bench.work(), 2);
    assert!(!Arc::ptr_eq(&part_way, picture(bench.front()).unwrap()));

    // Let go: the change is made once, and one undo takes it back.
    bench.front_mut().pressed(Report::Done(moved(50.0)));
    assert_eq!((shown(&bench, 3), held(&bench, 3)), (110.0, 110.0));
    assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
    bench.work();
    bench.run(Command::Undo);
    assert_eq!(held(&bench, 3), 60.0);
    assert!(!bench.front().open.as_ref().unwrap().session.can_undo());
    bench.work();

    // Dragged back to where it began, the document is shown as it is.
    bench.front_mut().pressed(Report::Trying(Some(moved(25.0))));
    bench.front_mut().pressed(Report::Trying(None));
    assert_eq!((shown(&bench, 3), held(&bench, 3)), (60.0, 60.0));
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    bench.work();

    // A point of a line is dragged the same way. #7's ends are both
    // attached, so nothing comes of trying to move one.
    bench.front_mut().pressed(Report::Done(Gesture::MovePoint {
        line: 7,
        point: 0,
        to: kurbo::Point::new(10.0, 10.0),
    }));
    assert!(
        bench.front().status().contains("attached"),
        "{}",
        bench.front().status()
    );
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn a_label_slides_along_its_line_and_can_be_deleted_alone() {
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "label");
    // The label #9 is half way along line #6.
    let label = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        let canvas = &open.shown().canvases[0];
        let graphic = canvas.find(9).unwrap();
        let attached = graphic.as_shape().unwrap().label_of.clone().unwrap();
        let carried = diagrand_geom::route(canvas.find(6).unwrap(), canvas)
            .unwrap()
            .label_center(attached.position, attached.offset)
            .unwrap();
        (
            attached.position,
            graphic.bounds().unwrap().center(),
            carried,
        )
    };
    assert_eq!(label(&bench).0, 0.5);
    let slid = |position: f64| Gesture::SlideLabel { label: 9, position };

    // Shown as it is slid, without the document changing.
    bench.front_mut().pressed(Report::Trying(Some(slid(0.8))));
    let (position, at, carried) = label(&bench);
    assert_eq!(position, 0.8);
    assert!(at.distance(carried) < 0.01, "{at:?} against {carried:?}");
    assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
    bench.work();

    // Let go: it is there, on its line, and one undo puts it back.
    bench.front_mut().pressed(Report::Done(slid(0.25)));
    let (position, at, carried) = label(&bench);
    assert_eq!(position, 0.25);
    assert!(at.distance(carried) < 0.01);
    assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
    bench.work();
    bench.run(Command::Undo);
    assert_eq!(label(&bench).0, 0.5);

    // Selected and deleted, the label goes and its line stays.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![9])));
    bench.run(Command::Delete);
    let open = bench.front().open.as_ref().unwrap();
    let canvas = &open.loaded.document.canvases[0];
    assert!(canvas.find(9).is_none() && canvas.find(6).is_some());
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

/// A place for messages to go when there is no window to take them.
#[derive(Debug)]
struct Nowhere;

impl xilem::core::RawProxy for Nowhere {
    fn send_message(
        &self,
        _path: Arc<[xilem::core::ViewId]>,
        _message: xilem::core::SendMessage,
    ) -> Result<(), xilem::core::ProxyError> {
        Ok(())
    }

    fn dyn_debug(&self) -> &dyn std::fmt::Debug {
        self
    }
}

/// A picture of a window: the color at each place.
struct Painted {
    width: u32,
    pixels: Vec<[u8; 4]>,
}

impl Painted {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.pixels[(y * self.width + x) as usize]
    }

    /// The places along a row that are a color.
    fn along(&self, y: u32, color: [u8; 4]) -> Vec<u32> {
        (0..self.width)
            .filter(|&x| self.at(x, y) == color)
            .collect()
    }

    /// How many colors there are along part of a row.
    fn colors(&self, x: std::ops::Range<u32>, y: u32) -> usize {
        x.map(|x| self.at(x, y))
            .collect::<std::collections::HashSet<_>>()
            .len()
    }
}

/// The front window's contents as first built, painted with no window.
fn painted(bench: &mut Bench, name: &str) -> Painted {
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::core::View as _;
    use xilem::masonry::core::Widget as _;
    use xilem::masonry::properties::Dimensions;
    use xilem::masonry::widgets::Passthrough;

    let runtime = Arc::new(xilem::tokio::runtime::Runtime::new().unwrap());
    let mut ctx = xilem::ViewCtx::new(Arc::new(Nowhere), runtime);
    let contents = view(bench.app.menus, bench.front());
    let (pod, mut state) = contents.build(&mut ctx, &mut bench.app);
    bench.rehire();
    let mut harness = TestHarness::create_with(
        theme::properties(),
        Passthrough::new(pod.new_widget)
            .prepare()
            .with_props(Dimensions::MAX),
        TestHarnessParams::default()
            .with_size((900, 600))
            .with_background(theme::WINDOW),
    );
    // A picture the window draws itself (`xilem::view::canvas`, the
    // equation panel's) is painted only when the view is built again,
    // which the toolkit does once it is laid out: so here.
    if std::iter::from_fn(|| harness.pop_action_erased()).count() > 0 {
        let again = view(bench.app.menus, bench.front());
        harness.edit_root_widget(|mut root| {
            let mut inside = Passthrough::child_mut(&mut root);
            again.rebuild(
                &contents,
                &mut state,
                &mut ctx,
                inside.downcast(),
                &mut bench.app,
            );
        });
        bench.rehire();
    }
    let picture = harness.render();
    if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
        picture
            .save(Path::new(&directory).join(format!("{name}.png")))
            .unwrap();
    }
    // Building the window gave it a worker of its own. The bench's is
    // put back, so that work is still done when told.
    let front = bench.app.front;
    if let Some((_, sender, _)) = bench.workers.iter().find(|(id, ..)| *id == front) {
        let sender = sender.clone();
        bench.app.win(front).unwrap().employ(sender);
    }
    Painted {
        width: picture.width(),
        pixels: picture.pixels().map(|pixel| pixel.0).collect(),
    }
}

/// Builds a window's contents with no screen, sends them an event, and
/// passes what the widgets report to the views, as the toolkit does.
/// Returns how many reports there were.
///
/// Every one must be answered with an action. That is what has the
/// toolkit ask the program again what it shows; any other answer leaves
/// the windows and the menu bar as they were until something else
/// happens, which once left the menus speaking for the wrong window.
fn told(bench: &mut Bench, id: WindowId, event: xilem::masonry::core::TextEvent) -> usize {
    driven(
        bench,
        id,
        vec![Box::new(move |harness| {
            harness.process_text_event(event);
        })],
    )
}

/// The window's contents under test: the toolkit's own wrapper round
/// what the program builds.
type Shown = masonry_testing::TestHarness<xilem::masonry::widgets::Passthrough>;

/// One thing done to a window under test.
type Step = Box<dyn FnOnce(&mut Shown)>;

/// As [`told`], for anything that can be done to a window: each step
/// is carried out, and what the widgets then report is passed to the
/// views. The views are not built again between the steps. Returns how
/// many reports the last step led to.
fn driven(bench: &mut Bench, id: WindowId, steps: Vec<Step>) -> usize {
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::core::{DynMessage, MessageCtx, MessageResult, View as _, ViewPathTracker as _};
    use xilem::masonry::core::Widget as _;
    use xilem::masonry::properties::Dimensions;
    use xilem::masonry::widgets::Passthrough;

    let runtime = Arc::new(xilem::tokio::runtime::Runtime::new().unwrap());
    let mut ctx = xilem::ViewCtx::new(Arc::new(Nowhere), runtime);
    let contents = view(bench.app.menus, bench.app.win(id).unwrap());
    let (pod, mut state) = contents.build(&mut ctx, &mut bench.app);
    bench.rehire();
    let mut harness = TestHarness::create_with(
        theme::properties(),
        Passthrough::new(pod.new_widget)
            .prepare()
            .with_props(Dimensions::MAX),
        TestHarnessParams::default()
            .with_size((900, 600))
            .with_background(theme::WINDOW),
    );
    host::give_keys(harness.render_root());
    // A field asked to have the keys has them, as the host gives them.
    for (_, label) in bench.app.focuses.take() {
        assert!(
            host::focus_field(harness.render_root(), label),
            "no field {label} to give the keys to"
        );
    }
    // What laying the window out reported (the canvas, its
    // magnification) is passed on too, but not counted.
    let mut reports = 0;
    for step in std::iter::once(None).chain(steps.into_iter().map(Some)) {
        if let Some(step) = step {
            step(&mut harness);
            reports = 0;
        }
        while let Some((action, widget)) = harness.pop_action_erased() {
            let said = format!(
                "{action:?} from {}",
                harness.get_widget_with_id(widget).short_type_name()
            );
            let path = ctx.get_id_path(widget).expect("a widget of a view").clone();
            let mut message =
                MessageCtx::new(std::mem::take(ctx.environment()), path, DynMessage(action));
            let answer = harness.edit_root_widget(|mut root| {
                let mut inside = Passthrough::child_mut(&mut root);
                contents.message(&mut state, &mut message, inside.downcast(), &mut bench.app)
            });
            // A picture drawn by the window (`xilem::view::canvas`, the
            // equation panel's) asks to be drawn again when it is laid out
            // at a new size, which is no report of the window's.
            // Nor is a press that a button passes over (one with the second
            // button, which a row's own watcher hears).
            if matches!(answer, MessageResult::RequestRebuild | MessageResult::Nop) {
                continue;
            }
            assert!(
                matches!(answer, MessageResult::Action(())),
                "answered {answer:?} to {said}"
            );
            reports += 1;
        }
    }
    reports
}

/// Where a graphic of the first canvas is, in the window in front.
fn where_is(bench: &Bench, id: i64) -> diagrand_model::Rect {
    let open = bench.front().open.as_ref().unwrap();
    open.loaded.document.canvases[0]
        .find(id)
        .unwrap()
        .bounds()
        .unwrap()
}

/// Whether the menus of the window in front let a command be run.
fn enabled(bench: &Bench, command: Command) -> bool {
    bench
        .front()
        .menus()
        .iter()
        .flat_map(|menu| menu.items.iter())
        .find_map(|item| match item {
            Item::Entry(entry) if entry.command == command => Some(entry.enabled),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_menus_follow_the_window_in_front() {
    use xilem::masonry::core::TextEvent;

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "front");
    let first = bench.app.front;
    bench.open_copy("probes/strokes.graffle", "front");
    let second = bench.app.front;
    assert_ne!(first, second);

    // Something is changed in the first window, the second comes to the
    // front, and then the first again.
    assert!(bench.app.win(first).unwrap().change(&Change::Move {
        canvas: 0,
        graphics: vec![3],
        by: Vec2::new(40.0, 0.0),
    }));
    bench.work();
    assert_eq!(
        told(&mut bench, first, TextEvent::WindowFocusChange(false)),
        1
    );
    assert_eq!(
        told(&mut bench, second, TextEvent::WindowFocusChange(true)),
        1
    );
    assert_eq!(bench.app.front, second);
    assert!(!enabled(&bench, Command::Undo), "nothing to undo there");
    assert_eq!(
        told(&mut bench, second, TextEvent::WindowFocusChange(false)),
        1
    );
    assert_eq!(
        told(&mut bench, first, TextEvent::WindowFocusChange(true)),
        1
    );
    assert_eq!(bench.app.front, first);
    // Undo is the first window's again, and undoes what was done there.
    assert!(enabled(&bench, Command::Undo));
    bench.app.run(bench.app.front, Command::Undo);
    let open = bench.app.win(first).unwrap().open.as_ref().unwrap();
    assert!(!open.edited() && !open.session.can_undo());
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
fn an_end_of_a_line_dragged_to_another_shape_joins_it() {
    use diagrand_engine::session::EndPlace;

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "line-end");
    let head_of = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        let line = open.shown().canvases[0].find(id).unwrap();
        line.as_line()
            .unwrap()
            .head
            .as_ref()
            .map(|head| head.target)
    };
    // #5 runs from the circle #1 to the diamond #2.
    assert_eq!(head_of(&bench, 5), Some(2));
    let onto = |to| Gesture::SetEnd {
        line: 5,
        head: true,
        to,
    };
    // While its head is dragged the window shows it as it would be,
    // and the document is not yet changed.
    bench
        .front_mut()
        .pressed(Report::Trying(Some(onto(EndPlace::On(3)))));
    assert_eq!(head_of(&bench, 5), Some(3));
    assert!(!bench.front().open.as_ref().unwrap().edited());
    // Let go over #3, it is attached to it: one step, which undoes.
    bench
        .front_mut()
        .pressed(Report::Done(onto(EndPlace::On(3))));
    bench.work();
    assert_eq!(head_of(&bench, 5), Some(3));
    assert!(bench.front().open.as_ref().unwrap().edited());
    // Dragged off to nowhere, it is attached to nothing.
    let nowhere = EndPlace::Free(diagrand_model::Point::new(400.0, 450.0));
    bench.front_mut().pressed(Report::Done(onto(nowhere)));
    assert_eq!(head_of(&bench, 5), None);
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    assert_eq!(head_of(&bench, 5), Some(2));
    assert!(!bench.front().open.as_ref().unwrap().edited());
    // What cannot be is said, and changes nothing: joined to itself.
    bench
        .front_mut()
        .pressed(Report::Done(onto(EndPlace::On(1))));
    assert_eq!(head_of(&bench, 5), Some(2));
    assert!(bench.front().status().contains("itself"));
}

#[test]
fn a_tool_draws_once_and_what_it_drew_is_selected() {
    use diagrand_engine::session::EndPlace;

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "tools");
    let ticked = |bench: &Bench| -> Vec<String> {
        let menus = bench.front().menus();
        let tools = menus.iter().find(|menu| menu.title == "Tools").unwrap();
        tools
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Entry(entry) if entry.checked == Some(true) => Some(entry.label.to_string()),
                _ => None,
            })
            .collect()
    };
    assert_eq!(ticked(&bench), ["Select"]);
    // The shape tool, set to draw circles.
    bench.run(Command::DrawShape("Circle"));
    assert_eq!(bench.front().tool, Mode::Shape);
    assert_eq!(ticked(&bench), ["Circle"]);
    // As its box is dragged out the shape shows, and is not yet made.
    let drawn = Gesture::AddShape {
        bounds: diagrand_model::Rect::new(500.0, 400.0, 90.0, 60.0),
    };
    bench
        .front_mut()
        .pressed(Report::Trying(Some(drawn.clone())));
    assert!(!bench.front().open.as_ref().unwrap().edited());
    bench.front_mut().pressed(Report::Done(drawn));
    bench.work();
    // Made, it is selected, and the tool is put down.
    let open = bench.front().open.as_ref().unwrap();
    let [made] = open.selection[..] else {
        panic!("{:?}", open.selection);
    };
    let shape = open.loaded.document.canvases[0].find(made).unwrap();
    assert_eq!(shape.as_shape().unwrap().shape, "Circle");
    assert_eq!(where_is(&bench, made).width, 90.0);
    assert_eq!(bench.front().tool, Mode::Select);
    assert_eq!(ticked(&bench), ["Select"]);

    // The line tool, from the new circle to #3.
    bench.run(Command::DrawLine);
    assert_eq!(ticked(&bench), ["Line"]);
    bench.front_mut().pressed(Report::Done(Gesture::AddLine {
        tail: EndPlace::On(made),
        via: Vec::new(),
        head: EndPlace::On(3),
    }));
    let open = bench.front().open.as_ref().unwrap();
    let [line] = open.selection[..] else {
        panic!("{:?}", open.selection);
    };
    let joins = open.loaded.document.canvases[0].find(line).unwrap();
    let joins = joins.as_line().unwrap();
    assert_eq!(joins.tail.as_ref().map(|tail| tail.target), Some(made));
    assert_eq!(joins.head.as_ref().map(|head| head.target), Some(3));
    assert_eq!(bench.front().tool, Mode::Select);
    // Each was one step: undone, neither is there.
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    assert!(!bench.front().open.as_ref().unwrap().edited());
    // What cannot be drawn is said, and the tool stays in hand.
    bench.run(Command::DrawLine);
    bench.front_mut().pressed(Report::Done(Gesture::AddLine {
        tail: EndPlace::On(1),
        via: Vec::new(),
        head: EndPlace::On(9),
    }));
    assert_eq!(bench.front().tool, Mode::Line);
    assert!(
        bench
            .front()
            .status()
            .contains("not something a line can join")
    );
}

#[test]
fn words_typed_on_the_canvas_become_the_shapes_text() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "typing");
    let text_of = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        let graphic = open.shown().canvases[0].find(id).unwrap();
        diagrand_engine::properties::find("text")
            .unwrap()
            .read(graphic)
    };
    let plain_keys = |bench: &Bench| -> Vec<String> {
        let menus = bench.front().menus();
        let entries = menus.iter().flat_map(|menu| &menu.items);
        entries
            .filter_map(|item| match item {
                Item::Entry(entry) if entry.shortcut.is_some_and(|key| !key.primary) => {
                    Some(entry.label.to_string())
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(text_of(&bench, 1).as_deref(), Some("Start"));
    assert_eq!(
        plain_keys(&bench),
        ["Delete", "Select", "Rectangle", "Line", "Text", "Magnet"]
    );
    let set = |text: &str| Gesture::SetText {
        graphic: 1,
        text: text.to_owned(),
        grown: None,
    };

    // Typing begins: no key runs a command by itself, since every key
    // is a letter, and the picture is drawn without the words.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    bench.front_mut().pressed(Report::Typing(true));
    bench.front_mut().pressed(Report::Trying(Some(set(""))));
    assert_eq!(plain_keys(&bench), [] as [&str; 0]);
    assert!(!enabled(&bench, Command::Delete));
    assert_eq!(
        text_of(&bench, 1).unwrap_or_default(),
        "",
        "as it is shown meanwhile"
    );
    assert!(!bench.front().open.as_ref().unwrap().edited());
    let keys = bench
        .front()
        .keys(MenuStyle::System, &bench.front().menus());
    assert!(keys.is_empty(), "the arrows are the editor's");

    // It ends: the words are the shape's, in one step.
    bench.front_mut().pressed(Report::Done(set("Go")));
    bench.front_mut().pressed(Report::Typing(false));
    bench.work();
    assert_eq!(text_of(&bench, 1).as_deref(), Some("Go"));
    assert_eq!(plain_keys(&bench).len(), 6);
    bench.run(Command::Undo);
    assert_eq!(text_of(&bench, 1).as_deref(), Some("Start"));
    // Ended with nothing changed, the words show again.
    bench.front_mut().pressed(Report::Trying(Some(set(""))));
    bench.front_mut().pressed(Report::Trying(None));
    assert_eq!(text_of(&bench, 1).as_deref(), Some("Start"));
    // With every word taken out, the shape has no text.
    bench.front_mut().pressed(Report::Done(set("")));
    assert_eq!(text_of(&bench, 1).unwrap_or_default(), "");
    bench.run(Command::Undo);

    // The text tool: words typed where there was nothing stand there,
    // are selected, and the tool is put down.
    bench.run(Command::WriteText);
    assert_eq!(bench.front().tool, Mode::Text);
    bench.front_mut().pressed(Report::Done(Gesture::AddText {
        at: diagrand_model::Point::new(500.0, 400.0),
        text: diagrand_text::attributed::AttributedText::plain("A note"),
        size: Some((60.0, 30.0)),
    }));
    let open = bench.front().open.as_ref().unwrap();
    let [made] = open.selection[..] else {
        panic!("{:?}", open.selection);
    };
    assert_eq!(text_of(&bench, made).as_deref(), Some("A note"));
    assert_eq!(where_is(&bench, made).x, 500.0);
    assert_eq!(bench.front().tool, Mode::Select);
    // Typed over a shape with the text tool, it is put down as well.
    bench.run(Command::WriteText);
    bench.front_mut().pressed(Report::Done(set("Begin")));
    assert_eq!(bench.front().tool, Mode::Select);
    assert_eq!(text_of(&bench, 1).as_deref(), Some("Begin"));
}

#[test]
fn what_is_cut_or_copied_is_pasted_in_any_window() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "paste-first");
    let first = bench.app.front;
    let count = |bench: &mut Bench, id: WindowId| {
        let open = bench.app.win(id).unwrap().open.as_ref().unwrap();
        open.loaded.document.canvases[0].graphics().count()
    };
    let all = count(&mut bench, first);
    // With nothing selected there is nothing to cut or copy, and with
    // nothing copied nothing to paste.
    for command in [Command::Cut, Command::Copy, Command::Paste] {
        assert!(!enabled(&bench, command), "{command:?}");
    }
    bench.run(Command::Copy);
    bench.run(Command::Paste);
    assert_eq!(count(&mut bench, first), all);

    // #3 copied and pasted: the copy is a step aside, and selected.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    assert!(enabled(&bench, Command::Copy) && !enabled(&bench, Command::Paste));
    bench.run(Command::Copy);
    assert!(enabled(&bench, Command::Paste));
    assert_eq!(count(&mut bench, first), all, "copying changes nothing");
    bench.run(Command::Paste);
    assert_eq!(count(&mut bench, first), all + 1);
    let [copy] = bench.front().open.as_ref().unwrap().selection[..] else {
        panic!("the copy is not selected");
    };
    let at = where_is(&bench, copy);
    assert_eq!((at.x, at.y), (60.0 + PASTE_STEP, 330.0 + PASTE_STEP));
    // Pasted again, the next is a step farther, not on the last.
    bench.run(Command::Paste);
    let [second] = bench.front().open.as_ref().unwrap().selection[..] else {
        panic!("the copy is not selected");
    };
    assert_eq!(where_is(&bench, second).x, 60.0 + 2.0 * PASTE_STEP);
    // Each pasting is a step to undo.
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    assert_eq!(count(&mut bench, first), all);

    // Cut takes it away, with the line attached to it and that line's
    // label; pasted, it is back where it was.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    bench.run(Command::Cut);
    assert_eq!(count(&mut bench, first), all - 3);
    bench.run(Command::Paste);
    let [back] = bench.front().open.as_ref().unwrap().selection[..] else {
        panic!("what was cut is not selected");
    };
    let at = where_is(&bench, back);
    assert_eq!((at.x, at.y), (60.0, 330.0));

    // A second window pastes what the first cut.
    bench.open_copy("probes/strokes.graffle", "paste-second");
    let second = bench.app.front;
    assert_ne!(first, second);
    assert!(enabled(&bench, Command::Paste));
    let before = count(&mut bench, second);
    bench.run(Command::Paste);
    assert_eq!(count(&mut bench, second), before + 1);
    assert!(bench.front().open.as_ref().unwrap().edited());
    // A label by itself is nothing to copy: what was cut stays.
    bench
        .app
        .win(first)
        .unwrap()
        .pressed(Report::Done(Gesture::Select(vec![10])));
    bench.app.run(first, Command::Copy);
    bench.run(Command::Paste);
    assert_eq!(count(&mut bench, second), before + 2);
    // While words are typed, the keys for these are the editor's.
    bench.front_mut().pressed(Report::Typing(true));
    let menus = bench.front().menus();
    let entries = menus.iter().flat_map(|menu| &menu.items);
    for item in entries {
        if let Item::Entry(entry) = item
            && matches!(entry.command, Command::Cut | Command::Copy | Command::Paste)
        {
            assert!(
                entry.shortcut.is_none() && !entry.enabled,
                "{}",
                entry.label
            );
        }
    }
}

#[test]
fn the_arrange_menu_runs_the_engines_commands_on_what_is_selected() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "arrange");
    let select = |bench: &mut Bench, ids: &[i64]| {
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(ids.to_vec())));
    };
    let selection = |bench: &Bench| bench.front().open.as_ref().unwrap().selection.clone();
    let count = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0].graphics().count()
    };
    // With nothing selected none of it can be done; with one thing,
    // what needs only one.
    assert!(!enabled(&bench, Command::Duplicate));
    assert!(!enabled(&bench, Command::Order(Depth::Front)));
    select(&mut bench, &[1]);
    assert!(enabled(&bench, Command::Order(Depth::Front)));
    assert!(!enabled(&bench, Command::Group));
    assert!(!enabled(&bench, Command::Align(Along::Left)));

    // Select All chooses everything that may be changed, labels too.
    bench.run(Command::SelectAll);
    assert_eq!(selection(&bench).len(), count(&bench));
    // Aligned by their left edges with the first, the circle #1 at
    // x = 100: the diamond and #3 come to it. A label is not moved by
    // itself, so being selected makes no difference to it.
    select(&mut bench, &[1, 2, 3, 9]);
    assert!(enabled(&bench, Command::Distribute(Axis::Down)));
    bench.run(Command::Align(Along::Left));
    assert_eq!(where_is(&bench, 2).x, 100.0);
    assert_eq!(where_is(&bench, 3).x, 100.0);
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 2).x, 80.0);

    // Made the same width, and then height: each as large as the
    // largest, its middle where it was.
    assert!(enabled(&bench, Command::SameSize(Axis::Across)));
    let was = [1, 2, 3].map(|id| where_is(&bench, id));
    let widest = was.iter().map(|b| b.width).fold(0.0, f64::max);
    let tallest = was.iter().map(|b| b.height).fold(0.0, f64::max);
    bench.run(Command::SameSize(Axis::Across));
    bench.run(Command::SameSize(Axis::Down));
    for (id, old) in [1, 2, 3].into_iter().zip(was) {
        let now = where_is(&bench, id);
        assert_eq!((now.width, now.height), (widest, tallest), "#{id}");
        assert_eq!(now.x + now.width / 2.0, old.x + old.width / 2.0, "#{id}");
    }
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 2), was[1]);

    // Duplicated, the copy is a step aside and is what is selected.
    select(&mut bench, &[3]);
    let before = count(&bench);
    bench.run(Command::Duplicate);
    assert_eq!(count(&bench), before + 1);
    let [copy] = selection(&bench)[..] else {
        panic!("the copy is not selected");
    };
    assert_eq!(where_is(&bench, copy).x, 60.0 + PASTE_STEP);

    // Grouped, the two are one, which is selected; ungrouped, they
    // are two again, and both selected.
    select(&mut bench, &[3, copy]);
    bench.run(Command::Group);
    let [group] = selection(&bench)[..] else {
        panic!("the group is not selected");
    };
    assert_eq!(count(&bench), before);
    bench.run(Command::Ungroup);
    let mut freed = selection(&bench);
    freed.sort_unstable();
    assert_eq!(freed, [3, copy]);
    assert!(
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .find(group)
            .is_none()
    );

    // Sent to the back, #3's copy is the first thing on its layer.
    select(&mut bench, &[copy]);
    bench.run(Command::Order(Depth::Back));
    let open = bench.front().open.as_ref().unwrap();
    let flow = open.loaded.document.canvases[0]
        .layers
        .iter()
        .find(|layer| layer.graphics.iter().any(|graphic| graphic.id == copy))
        .unwrap();
    assert_eq!(flow.graphics[0].id, copy);
    // While words are typed none of this has a key, nor can be run.
    bench.front_mut().pressed(Report::Typing(true));
    for command in [Command::SelectAll, Command::Duplicate, Command::Group] {
        assert!(!enabled(&bench, command), "{command:?}");
    }
}

#[test]
fn the_inspector_sets_properties_of_what_is_selected() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "inspector");
    let read = |bench: &Bench, id: i64, name: &str| {
        let open = bench.front().open.as_ref().unwrap();
        let graphic = open.loaded.document.canvases[0].find(id).unwrap();
        properties::find(name).unwrap().read(graphic)
    };
    let select = |bench: &mut Bench, ids: &[i64]| {
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(ids.to_vec())));
    };
    let set = |name, to| Command::Set(name, Setting::To(to));
    // With nothing selected, nothing is set.
    bench.run(set("fill.color", "#F4CCCC"));
    assert!(!bench.front().open.as_ref().unwrap().edited());

    // A color for the circle #1, and a wider stroke by steps.
    select(&mut bench, &[1]);
    bench.run(set("fill.color", "#F4CCCC"));
    assert_eq!(read(&bench, 1, "fill.color").as_deref(), Some("#F4CCCC"));
    assert_eq!(read(&bench, 1, "stroke.width").as_deref(), Some("1"));
    bench.run(Command::Set("stroke.width", Setting::Step(1.0)));
    bench.run(Command::Set("stroke.width", Setting::Step(1.0)));
    assert_eq!(read(&bench, 1, "stroke.width").as_deref(), Some("3"));
    // A number stops at the least it can be.
    for _ in 0..6 {
        bench.run(Command::Set("stroke.width", Setting::Step(-1.0)));
    }
    assert_eq!(read(&bench, 1, "stroke.width").as_deref(), Some("0"));

    // The note #11 has no fill: given a color it is filled as well,
    // and the two are one step to undo.
    select(&mut bench, &[11]);
    assert_eq!(read(&bench, 11, "fill").as_deref(), Some("none"));
    bench.run(set("fill.color", "#FFF2CC"));
    assert_eq!(read(&bench, 11, "fill").as_deref(), Some("solid"));
    assert_eq!(read(&bench, 11, "fill.color").as_deref(), Some("#FFF2CC"));
    bench.run(Command::Undo);
    assert_eq!(read(&bench, 11, "fill").as_deref(), Some("none"));

    // With a shape and a line selected, each property goes to what
    // has it: the kind of line to the line, the fill to the shape.
    select(&mut bench, &[2, 5]);
    bench.run(set("line.type", "curved"));
    assert_eq!(read(&bench, 5, "line.type").as_deref(), Some("curved"));
    bench.run(set("fill", "none"));
    assert_eq!(read(&bench, 2, "fill").as_deref(), Some("none"));
    bench.run(set("head", "none"));
    assert_eq!(read(&bench, 5, "head").as_deref(), Some("none"));
    // Words: bigger, and to the left.
    select(&mut bench, &[3]);
    let size: f64 = read(&bench, 3, "font.size").unwrap().parse().unwrap();
    bench.run(Command::Set("font.size", Setting::Step(1.0)));
    bench.run(set("text.align", "left"));
    assert_eq!(
        read(&bench, 3, "font.size")
            .unwrap()
            .parse::<f64>()
            .unwrap(),
        size + 1.0
    );
    assert_eq!(read(&bench, 3, "text.align").as_deref(), Some("left"));
    assert_eq!(read(&bench, 3, "text").as_deref(), Some("Save record"));

    // The panel is shown and hidden from the View menu.
    assert!(bench.front().inspector);
    bench.run(Command::Inspector);
    assert!(!bench.front().inspector);
}

#[test]
fn a_field_of_the_inspector_is_typed_in() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "fields");
    let read = |bench: &Bench, id: i64, name: &str| {
        let open = bench.front().open.as_ref().unwrap();
        let graphic = open.loaded.document.canvases[0].find(id).unwrap();
        properties::find(name).unwrap().read(graphic)
    };
    let plain_keys = |bench: &Bench| {
        let menus = bench.front().menus();
        let entries = menus.iter().flat_map(|menu| &menu.items);
        entries
            .filter(|item| {
                matches!(item, Item::Entry(entry)
                    if entry.shortcut.is_some_and(|key| !key.primary))
            })
            .count()
    };
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    assert!(plain_keys(&bench) > 0);

    // The keys come to the field for the width of #3, which is 160.
    // From then on no key runs a command by itself: a digit deleted
    // must not delete the shape.
    bench.front_mut().field_focus("width", true);
    assert!(bench.front().is_typing());
    assert_eq!(plain_keys(&bench), 0);
    assert!(!enabled(&bench, Command::Delete));
    // Typing changes nothing yet; Return sets it.
    bench.front_mut().field_typed("width", "20".to_owned());
    bench.front_mut().field_typed("width", "200".to_owned());
    assert_eq!(read(&bench, 3, "width").as_deref(), Some("160"));
    bench.front_mut().field_entered("width", "200");
    assert_eq!(read(&bench, 3, "width").as_deref(), Some("200"));
    assert!(bench.front().is_typing(), "the field keeps the keys");
    // What is no number is said to be none, and changes nothing.
    bench.front_mut().field_entered("width", "wide");
    assert_eq!(read(&bench, 3, "width").as_deref(), Some("200"));
    assert!(!bench.front().status().is_empty());
    // Typed and then left, a field is set as it was left.
    bench.front_mut().field_typed("width", " 180 ".to_owned());
    bench.front_mut().field_focus("width", false);
    assert_eq!(read(&bench, 3, "width").as_deref(), Some("180"));
    assert!(!bench.front().is_typing());
    assert!(plain_keys(&bench) > 0);
    // Left with nothing typed, nothing is set: no step to undo.
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    assert!(!bench.front().open.as_ref().unwrap().edited());
    bench.front_mut().field_focus("width", true);
    bench.front_mut().field_focus("width", false);
    assert!(!bench.front().open.as_ref().unwrap().edited());

    // Any color can be typed, with how much of it shows or without.
    bench.front_mut().field_focus("fill.color", true);
    bench.front_mut().field_entered("fill.color", "#3A7BD5");
    assert_eq!(read(&bench, 3, "fill.color").as_deref(), Some("#3A7BD5"));
    bench.front_mut().field_focus("fill.color", false);
    // And one picked from the squares is set the same way.
    bench.run(Command::Set(
        "stroke.color",
        Setting::Color([0x12, 0x34, 0x56, 0xFF]),
    ));
    assert_eq!(read(&bench, 3, "stroke.color").as_deref(), Some("#123456"));

    // The colors the document uses are offered, the typed one among
    // them now, and none of those that are offered anyway.
    let front = bench.front();
    let colors = used_besides(&front.open.as_ref().unwrap().colors, &front.brand.colors);
    assert!(colors.contains(&[0x3A, 0x7B, 0xD5, 0xFF]), "{colors:?}");
    assert!(colors.contains(&[0x12, 0x34, 0x56, 0xFF]));
    assert!(!colors.contains(&[0xFF, 0xFF, 0xFF, 0xFF]));
    assert!(colors.len() <= crate::rows::SQUARES_ACROSS);
    assert_eq!(rgba("#FFF2CC80"), Some([0xFF, 0xF2, 0xCC, 0x80]));
    assert_eq!(rgba("FFF2CC"), None);
    assert_eq!(rgba("#FFF"), None);
}

#[test]
fn a_press_in_a_field_of_the_inspector_gives_it_the_keys() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "field-keys");
    let front = bench.app.front;
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    assert_eq!(where_is(&bench, 1).x, 100.0);
    // Where a thing is comes last in the inspector, as in OmniGraffle:
    // with the parts before it folded away it is in view.
    open_only(&mut bench, &["Geometry"]);
    painted(&mut bench, "inspector-geometry");
    // The field for X, pressed, has the keys, and the window knows it; a
    // digit typed and Return pressed, the circle has another place.
    let return_key = TextEvent::Keyboard(KeyboardEvent {
        state: KeyState::Down,
        key: Key::Named(NamedKey::Enter),
        ..KeyboardEvent::default()
    });
    driven(
        &mut bench,
        front,
        vec![
            press_field("x"),
            Box::new(|harness| harness.keyboard_type_chars("5")),
            Box::new(move |harness| {
                harness.process_text_event(return_key);
            }),
        ],
    );
    assert_eq!(
        bench.front().keys,
        Keys::Field(Field {
            name: "x",
            draft: None
        }),
        "the field for X has the keys"
    );
    assert!(bench.front().is_typing());
    let x = where_is(&bench, 1).x;
    assert!(x != 100.0 && x.to_string().contains('5'), "{x}");
}

#[test]
fn the_tools_set_words_in_the_brands_first_font() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "brand-font");
    let brand = diagrand_engine::brand::Brand::parse(
        "name = \"Serif\"\n[[font]]\nname = \"Body\"\nfamily = \"Georgia\"\nsize = 14\n",
        "x",
    )
    .unwrap();
    bench.app.brands.install(brand).unwrap();
    bench.app.settle();
    let read = |graphic: &Graphic, name: &str| properties::find(name).unwrap().read(graphic);
    for tool in [Mode::Shape, Mode::Text] {
        let template = bench.front().templates.of(tool).unwrap();
        let font = read(template, "font").unwrap();
        assert_eq!(
            crate::choices::family_of(&font).replace(' ', ""),
            "Georgia",
            "{tool:?}"
        );
        assert_eq!(
            read(template, "font.size").as_deref(),
            Some("14"),
            "{tool:?}"
        );
    }
    // What the shape tool draws is set so, and words typed in it after.
    bench.run(Command::DrawShape("Rectangle"));
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(500.0, 500.0, 80.0, 40.0),
    }));
    bench.work();
    let made = bench.front().open.as_ref().unwrap().selection[0];
    assert_eq!(read_property(&bench, made, "font.size"), "14");
}

#[test]
fn magnets_are_shown_and_a_line_is_put_on_one() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "magnets");
    let pink = |picture: &Painted| {
        picture
            .pixels
            .iter()
            .filter(|[red, green, blue, _]| *red > 200 && *green < 150 && (100..200).contains(blue))
            .count()
    };
    assert!(!bench.front().magnets);
    let hidden = painted(&mut bench, "magnets-hidden");
    assert!(enabled(&bench, Command::Magnets));
    bench.run(Command::Magnets);
    assert!(bench.front().magnets);
    let shown = painted(&mut bench, "magnets-shown");
    assert!(
        pink(&shown) > pink(&hidden) + 20,
        "{} pink pixels, {} before",
        pink(&shown),
        pink(&hidden)
    );
    // A line's end let go on a magnet is put on it, in one step.
    bench.front_mut().pressed(Report::Done(Gesture::SetEnd {
        line: 5,
        head: true,
        to: EndPlace::Magnet(4, 4),
    }));
    let open = bench.front().open.as_ref().unwrap();
    let head = open.loaded.document.canvases[0]
        .find(5)
        .and_then(Graphic::as_line)
        .and_then(|line| line.head.clone())
        .unwrap();
    assert_eq!((head.target, head.magnet), (4, Some(4)));
    bench.run(Command::Undo);
    let open = bench.front().open.as_ref().unwrap();
    let head = open.loaded.document.canvases[0]
        .find(5)
        .and_then(Graphic::as_line)
        .and_then(|line| line.head.clone())
        .unwrap();
    assert_eq!(head.target, 2);
}

#[test]
fn the_magnet_tool_gives_a_shape_a_magnet() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "magnet-tool");
    assert!(enabled(&bench, Command::PlaceMagnets));
    bench.run(Command::PlaceMagnets);
    assert_eq!(bench.front().tool, Mode::Magnet);
    painted(&mut bench, "magnet-tool");
    // A magnet given to #3: nothing new to select, and the tool is put
    // down, as every tool is after one use.
    bench.front_mut().pressed(Report::Done(Gesture::AddMagnet {
        on: 3,
        at: diagrand_model::Point::new(220.0, 360.0),
    }));
    let canvas = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .clone()
    };
    assert_eq!(canvas(&bench).find(3).unwrap().magnets.len(), 1);
    assert_eq!(bench.front().tool, Mode::Select);
    // It was one step.
    bench.run(Command::Undo);
    assert!(canvas(&bench).find(3).unwrap().magnets.is_empty());
}

#[test]
fn magnets_are_set_on_the_properties_tab() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "properties-tab");
    let front = bench.app.front;
    let chosen = |bench: &mut Bench| {
        let found = Arc::new(std::sync::Mutex::new(None));
        let into = found.clone();
        driven(
            bench,
            front,
            vec![Box::new(move |harness| {
                *into.lock().unwrap() = Some(pop_up(harness, "magnets").0);
            })],
        );
        let found = *found.lock().unwrap();
        found.expect("the pop-up is there")
    };
    // The diamond, #2, has no magnets: None, the first of the sets.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2])));
    bench.run(Command::InspectorTab(Tab::Properties));
    assert_eq!(chosen(&mut bench), Some(0));
    bench.run(Command::Set("magnets", Setting::To("compass")));
    assert_eq!(read_property(&bench, 2, "magnets"), "compass");
    assert_eq!(chosen(&mut bench), Some(3), "Compass, the fourth");
    painted(&mut bench, "properties-tab");
    // Choosing something else keeps the tab: it is about what is chosen.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    assert_eq!(bench.front().tab, Tab::Properties);
    assert_eq!(chosen(&mut bench), Some(0), "None");
    // Points of its own are none of the sets: Custom, with none chosen.
    bench.run(Command::Set("magnets", Setting::To("0.5,-1; -0.5,1")));
    assert_eq!(chosen(&mut bench), None);
    bench.run(Command::Undo);
    assert_eq!(read_property(&bench, 3, "magnets"), "none");
}

#[test]
fn a_label_is_turned_from_the_label_part() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "label-turn");
    let front = bench.app.front;
    // The label "yes", #9, on the line going down.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![9])));
    open_only(&mut bench, &["Label"]);
    let look = |bench: &mut Bench| {
        let found = Arc::new(std::sync::Mutex::new((None, false)));
        let into = found.clone();
        driven(
            bench,
            front,
            vec![Box::new(move |harness| {
                let chosen = pop_up(harness, "label.turn").0;
                let mut field = false;
                harness.inspect_widgets(|widget| {
                    if let Some(watch) = widget.downcast::<diagrand_ui_kit::FocusWatch>() {
                        field |= watch.inner().label() == Some("label.angle");
                    }
                });
                *into.lock().unwrap() = (chosen, field);
            })],
        );
        *found.lock().unwrap()
    };
    // Horizontal, the first, and no angle to give.
    assert_eq!(look(&mut bench), (Some(0), false));
    bench.run(Command::Set("label.turn", Setting::To("angle-to-line")));
    assert_eq!(look(&mut bench), (Some(5), true), "the angle shows");
    bench.front_mut().set_label_angle(30.0, true);
    assert_eq!(read_property(&bench, 9, "label.angle"), "30");
    bench.work();
    painted(&mut bench, "label-turned");
    bench.run(Command::Undo);
    assert_eq!(read_property(&bench, 9, "label.angle"), "0");
}

#[test]
fn points_of_a_line_are_chosen_moved_and_deleted() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "line-points");
    // A free line through two points on its way, drawn with the line tool.
    bench.run(Command::DrawLine);
    bench.front_mut().pressed(Report::Done(Gesture::AddLine {
        tail: EndPlace::Free(diagrand_model::Point::new(500.0, 400.0)),
        via: vec![
            diagrand_model::Point::new(560.0, 400.0),
            diagrand_model::Point::new(560.0, 460.0),
        ],
        head: EndPlace::Free(diagrand_model::Point::new(620.0, 460.0)),
    }));
    bench.work();
    let line = bench.front().open.as_ref().unwrap().selection[0];
    let points = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0]
            .find(line)
            .and_then(Graphic::as_line)
            .map(|line| line.points.clone())
            .unwrap()
    };
    // The first point on its way chosen: the inspector says which, and
    // where it is.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::ChoosePoints {
            line,
            points: vec![1],
        }));
    assert_eq!(bench.front().points_at(), Some((Some(560.0), Some(400.0))));
    assert!(enabled(&bench, Command::Delete), "Delete deletes the point");
    painted(&mut bench, "line-point");
    // Typed and stepped, it moves.
    bench.front_mut().set_as_typed("point.x", "540");
    bench.run(Command::StepTyped("point.y", 1.0));
    assert_eq!(points(&bench)[1], diagrand_model::Point::new(540.0, 401.0));
    // Both chosen, Delete takes them out, and the line stays, straight.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::ChoosePoints {
            line,
            points: vec![1, 2],
        }));
    assert_eq!(bench.front().points_at(), Some((None, None)), "Mixed");
    bench.run(Command::Delete);
    assert_eq!(points(&bench).len(), 2, "its ends only");
    assert_eq!(bench.front().open.as_ref().unwrap().selection, [line]);
    assert!(bench.front().open.as_ref().unwrap().points.is_empty());
    // One step to undo.
    bench.run(Command::Undo);
    assert_eq!(points(&bench).len(), 4);
    // Escape lets go of a point chosen; choosing anything else does too.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::ChoosePoints {
            line,
            points: vec![2],
        }));
    let escape = bench
        .front()
        .keys(MenuStyle::InWindow, &bench.front().menus())
        .into_iter()
        .find(|binding| binding.shortcut == Shortcut::plain(KeyName::Escape))
        .map(|binding| binding.command);
    assert_eq!(escape, Some(Command::LetGoOfPoints));
    bench.run(Command::LetGoOfPoints);
    assert!(bench.front().open.as_ref().unwrap().points.is_empty());
    // With no point chosen, Delete deletes the line.
    bench.run(Command::Delete);
    let open = bench.front().open.as_ref().unwrap();
    assert!(open.loaded.document.canvases[0].find(line).is_none());
}

#[test]
fn the_inspectors_tabs_are_in_the_toolbar_and_show_and_hide_it() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "inspector-tabs");
    let state = |bench: &Bench| (bench.front().inspector, bench.front().tab);
    assert_eq!(state(&bench), (true, Tab::Object));
    painted(&mut bench, "inspector-tabs");
    // The tab showing, pressed again, hides the inspector.
    bench.run(Command::InspectorTab(Tab::Object));
    assert!(!bench.front().inspector);
    // Any tab pressed shows it again, at that tab.
    bench.run(Command::InspectorTab(Tab::Canvas));
    assert_eq!(state(&bench), (true, Tab::Canvas));
    // Another tab pressed while it shows turns to that tab.
    bench.run(Command::InspectorTab(Tab::Document));
    assert_eq!(state(&bench), (true, Tab::Document));
    bench.run(Command::InspectorTab(Tab::Document));
    assert_eq!(state(&bench), (false, Tab::Document));
    // View > Inspector still shows and hides it.
    bench.run(Command::Inspector);
    assert_eq!(state(&bench), (true, Tab::Document));
}

#[test]
fn new_lines_are_curved_and_a_label_slides_along_by_a_slider() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "curved-lines");
    // The line tool draws curved lines, to begin with.
    bench.run(Command::DrawLine);
    bench.front_mut().pressed(Report::Done(Gesture::AddLine {
        tail: EndPlace::Free(diagrand_model::Point::new(500.0, 400.0)),
        via: vec![diagrand_model::Point::new(560.0, 440.0)],
        head: EndPlace::Free(diagrand_model::Point::new(620.0, 400.0)),
    }));
    bench.work();
    let made = bench.front().open.as_ref().unwrap().selection[0];
    assert_eq!(read_property(&bench, made, "line.type"), "curved");
    open_only(&mut bench, &["Line"]);
    painted(&mut bench, "line-part");
    // A line alone has no Geometry in the inspector; with a shape, they
    // have one together.
    let geometry_shown = |bench: &mut Bench| {
        let front = bench.app.front;
        let found = Arc::new(std::sync::Mutex::new(false));
        let into = found.clone();
        driven(
            bench,
            front,
            vec![Box::new(move |harness| {
                harness.inspect_widgets(|widget| {
                    if let Some(watch) = widget.downcast::<diagrand_ui_kit::FocusWatch>() {
                        *into.lock().unwrap() |= watch.inner().label() == Some("x");
                    }
                });
            })],
        );
        found.lock().map(|shown| *shown).unwrap_or(false)
    };
    open_only(&mut bench, &["Line", "Geometry"]);
    assert!(!geometry_shown(&mut bench), "a line alone");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![made, 1])));
    assert!(geometry_shown(&mut bench), "a line and a shape");
    // A label is slid along its line by the slider: tried as it moves,
    // one step when let go.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![9])));
    bench.front_mut().set_slid("label.position", 0.25, false);
    assert_eq!(
        read_property(&bench, 9, "label.position"),
        "0.5",
        "only tried"
    );
    bench.front_mut().set_slid("label.position", 0.25, true);
    assert_eq!(read_property(&bench, 9, "label.position"), "0.25");
    open_only(&mut bench, &["Label"]);
    painted(&mut bench, "label-part");
    bench.run(Command::Undo);
    assert_eq!(read_property(&bench, 9, "label.position"), "0.5");
}

#[test]
fn words_typed_in_a_shape_in_a_group_are_its_own() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "group-words");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![12])));
    // As the canvas reports words typed in #4, in the group #12.
    bench.front_mut().pressed(Report::Done(Gesture::SetRich {
        graphic: 4,
        text: diagrand_text::attributed::AttributedText::plain("Oops"),
        grown: None,
    }));
    assert_eq!(read_property(&bench, 4, "text"), "Oops");
    assert_eq!(
        bench.front().open.as_ref().unwrap().selection,
        [12],
        "the group stays chosen"
    );
    bench.run(Command::Undo);
    assert_eq!(read_property(&bench, 4, "text"), "Show error");
}

#[test]
fn the_document_tab_says_what_the_document_is() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "document-tab");
    bench.run(Command::InspectorTab(Tab::Document));
    // What is said of it, typed: kept in its UserInfo, a list as a list,
    // each a step to undo.
    bench
        .front_mut()
        .set_as_typed("kMDItemSubject", "Order flow");
    bench.front_mut().set_as_typed("kMDItemAuthors", "Ann, Bo");
    let document = |bench: &Bench| bench.front().open.as_ref().unwrap().loaded.document.clone();
    assert_eq!(
        document(&bench).data("kMDItemSubject").as_deref(),
        Some("Order flow")
    );
    assert_eq!(
        document(&bench).data("kMDItemAuthors").as_deref(),
        Some("Ann, Bo")
    );
    // It names no brand: a brand chosen there is its own from then on, and
    // its window draws in it.
    assert_eq!(document(&bench).brand(), None);
    bench.run(Command::DocumentBrand(1));
    assert_eq!(document(&bench).brand(), Some("Dark"));
    assert_eq!(bench.front().brand.current, 1);
    bench.work();
    painted(&mut bench, "document-tab");
    bench.run(Command::Undo);
    assert_eq!(document(&bench).brand(), None);
    assert_eq!(bench.front().brand.current, 0);
}

#[test]
fn a_brand_is_made_from_the_document_in_a_window() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "make-brand");
    let stem = {
        let name = &bench.front().open.as_ref().unwrap().loaded.name;
        name.rsplit_once('.')
            .map_or(name.clone(), |(stem, _)| stem.to_owned())
    };
    assert!(enabled(&bench, Command::MakeBrand));
    bench.run(Command::MakeBrand);
    let shown = bench.front().brand.clone();
    assert_eq!(shown.names.len(), 3, "{:?}", shown.names);
    assert_eq!(shown.names[shown.current], stem);
    // Its colors are the document's, its styles the canvas's, and it is in
    // use: the shape tool begins in its first style for shapes.
    assert!(
        shown.colors.contains(&[0xD5, 0xE8, 0xD4, 0xFF]),
        "the start's green"
    );
    assert!(
        shown
            .brand
            .styles
            .iter()
            .any(|style| style.name == "Shape 1")
    );
    assert!(
        bench
            .front()
            .message
            .as_deref()
            .is_some_and(|said| said.starts_with("brand: ")),
        "{:?}",
        bench.front().message
    );
    let first = shown
        .brand
        .styles
        .iter()
        .find(|style| {
            style
                .for_
                .contains(&diagrand_engine::brand::StyleFor::Shapes)
        })
        .unwrap();
    let template = bench.front().templates.of(Mode::Shape).unwrap();
    let mut again = Graphic::clone(template);
    assert!(!first.give(&mut again), "the tool draws in {first:?}");
    // Nothing of the document changed.
    assert!(!bench.front().open.as_ref().unwrap().edited());
}

#[test]
fn the_empty_window_makes_a_new_document_in_the_brand_chosen_there() {
    let mut bench = Bench::new();
    assert_eq!(bench.front().new_brand, 0, "Light to begin with");
    painted(&mut bench, "empty-window");
    bench.run(Command::NewDoc(NewDo::Brand(1)));
    bench.run(Command::New);
    bench.work();
    assert!(!bench.front().new_sheet, "no sheet in the empty window");
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(
        inspector::background_of(&open.loaded.document.canvases[0]),
        Some([0, 0, 0])
    );
    // Its window draws in Dark; for documents that name no brand, Light
    // is still the one in use.
    assert_eq!(bench.front().brand.current, 1, "the window draws in Dark");
    assert_eq!(bench.app.brands.shown().current, 0, "Light is still in use");
    // So the first rectangle drawn there is Dark's, with nothing more done
    // (the owner's case, 3 December 2026).
    bench.run(Command::DrawShape("Rectangle"));
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(100.0, 100.0, 160.0, 80.0),
    }));
    bench.work();
    let made = bench.front().open.as_ref().unwrap().selection[0];
    assert_eq!(read_property(&bench, made, "fill.color"), "#333333");
    assert_eq!(read_property(&bench, made, "stroke.color"), "#FFFFFF");
    assert_eq!(read_property(&bench, made, "shadow"), "no");
    // It says which brand it was made in, in its UserInfo, and so does
    // the file it is saved to.
    let document = &bench.front().open.as_ref().unwrap().loaded.document;
    assert_eq!(document.brand(), Some("Dark"));
    let root = document.to_plist();
    let info = root.as_dictionary().unwrap()["UserInfo"]
        .as_dictionary()
        .unwrap();
    assert_eq!(info["Brand"].as_string(), Some("Dark"));
    bench.run(Command::InspectorTab(Tab::Canvas));
    painted(&mut bench, "made-in-dark");
}

#[test]
fn the_dark_brand_gives_black_canvases_and_light_lines() {
    let mut bench = Bench::new();
    // Light's background is white, which a canvas is with none: a new
    // document under it has no background of its own.
    bench.run(Command::New);
    bench.work();
    let canvas = |bench: &Bench, at: usize| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[at]
            .clone()
    };
    assert!(canvas(&bench, 0).background.is_none());

    // Dark: its drawing tools begin in its styles at once.
    bench.run(Command::Brand(BrandDo::Choose(1)));
    let read = |graphic: &Graphic, name: &str| properties::find(name).unwrap().read(graphic);
    let front = bench.front();
    let shape = front.templates.of(Mode::Shape).unwrap();
    assert_eq!(read(shape, "fill.color").as_deref(), Some("#333333"));
    assert_eq!(read(shape, "stroke.color").as_deref(), Some("#FFFFFF"));
    assert_eq!(read(shape, "stroke.width").as_deref(), Some("1"));
    assert_eq!(read(shape, "text.color").as_deref(), Some("#FFFFFF"));
    assert!(read(shape, "font").is_some_and(|font| font.contains("Bold")));
    let line = front.templates.of(Mode::Line).unwrap();
    assert_eq!(read(line, "stroke.color").as_deref(), Some("#FFF2A8"));
    let text = front.templates.of(Mode::Text).unwrap();
    assert_eq!(read(text, "text.color").as_deref(), Some("#FFFFFF"));
    assert!(read(text, "font").is_some_and(|font| font.contains("Bold")));

    // The canvas already there keeps its white until asked.
    assert!(canvas(&bench, 0).background.is_none());
    open_only(&mut bench, &["Background"]);
    bench.run(Command::InspectorTab(Tab::Canvas));
    painted(&mut bench, "dark-before");
    bench.run(Command::SetCanvas(CanvasSetting::Background([0, 0, 0])));
    assert_eq!(
        inspector::background_of(&canvas(&bench, 0)),
        Some([0, 0, 0])
    );
    bench.run(Command::Undo);
    assert_eq!(
        inspector::background_of(&canvas(&bench, 0)),
        Some([255, 255, 255])
    );

    // A new canvas is black, in the step that makes it.
    bench.run(Command::AddCanvas);
    assert_eq!(
        inspector::background_of(&canvas(&bench, 1)),
        Some([0, 0, 0])
    );
    bench.run(Command::Undo);
    assert_eq!(
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases
            .len(),
        1
    );

    // A new document is made from a sheet, Light chosen on it whatever
    // the brand in use; while it is up nothing else is done, the menus
    // are greyed, and Escape puts it away.
    bench.run(Command::New);
    assert!(bench.front().new_sheet);
    assert_eq!(bench.front().new_brand, 0, "Light");
    assert!(!enabled(&bench, Command::Undo));
    bench.run(Command::DrawShape("Rectangle"));
    assert_eq!(bench.front().tool, Mode::Select, "nothing else is done");
    let escape = bench
        .front()
        .keys(MenuStyle::InWindow, &bench.front().menus())
        .into_iter()
        .find(|binding| binding.shortcut == Shortcut::plain(KeyName::Escape))
        .map(|binding| binding.command);
    assert_eq!(escape, Some(Command::NewDoc(NewDo::Cancel)));
    painted(&mut bench, "new-sheet");
    bench.run(Command::NewDoc(NewDo::Cancel));
    assert!(!bench.front().new_sheet);
    assert_eq!(bench.app.windows.len(), 1);

    // Dark chosen there, the new document is black, with nothing to undo
    // or save.
    bench.run(Command::New);
    bench.run(Command::NewDoc(NewDo::Brand(1)));
    bench.run(Command::NewDoc(NewDo::Create));
    bench.work();
    assert_eq!(bench.app.windows.len(), 2);
    assert_eq!(bench.front().brand.current, 1);
    let open = bench.front().open.as_ref().unwrap();
    assert_eq!(
        inspector::background_of(&open.loaded.document.canvases[0]),
        Some([0, 0, 0])
    );
    assert!(!open.edited());
    // A shape drawn there is Dark's.
    bench.run(Command::DrawShape("Rectangle"));
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(100.0, 100.0, 160.0, 80.0),
    }));
    bench.work();
    let made = bench.front().open.as_ref().unwrap().selection[0];
    assert_eq!(read_property(&bench, made, "fill.color"), "#333333");
    // Words in it, another beside it, and a line between: what Dark looks
    // like.
    bench.run(Command::Set("text", Setting::To("Start")));
    bench.run(Command::DrawShape("Rectangle"));
    bench.front_mut().pressed(Report::Done(Gesture::AddShape {
        bounds: diagrand_model::Rect::new(400.0, 260.0, 160.0, 80.0),
    }));
    bench.work();
    let other = bench.front().open.as_ref().unwrap().selection[0];
    bench.run(Command::Set("text", Setting::To("Finish")));
    bench.run(Command::DrawLine);
    bench.front_mut().pressed(Report::Done(Gesture::AddLine {
        tail: EndPlace::On(made),
        via: Vec::new(),
        head: EndPlace::On(other),
    }));
    bench.work();
    painted(&mut bench, "dark-brand");
}

#[test]
fn colors_are_picked_from_a_brand_that_can_be_changed_loaded_and_saved() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "brands");
    let directory =
        std::env::temp_dir().join(format!("diagrand-app-brands-{}", std::process::id()));
    let colors = |bench: &Bench| bench.front().brand.colors.clone();
    let names = |bench: &Bench| bench.front().brand.names.clone();

    // The window offers the brand in use: Light to begin with, of the
    // two that come with the program. Nothing is kept anywhere in a test.
    assert_eq!(names(&bench), ["Light", "Dark"]);
    assert_eq!(bench.front().brand.current, 0);
    assert!(bench.app.brands.folder().is_none());
    let soft = colors(&bench);
    assert_eq!(soft.len(), 11);
    assert_eq!(soft[5], [0xF8, 0xCE, 0xCC, 0xFF]);

    // Another is chosen: the brand in use, which the window of a document
    // that names none follows, and the brand of the document in front,
    // which names one (made in Light), changed to it, a change to undo.
    bench.run(Command::New);
    bench.run(Command::NewDoc(NewDo::Create));
    bench.work();
    assert_eq!(bench.app.windows.len(), 2);
    bench.run(Command::Brand(BrandDo::Choose(1)));
    for win in &bench.app.windows {
        assert_eq!(win.brand.current, 1);
        assert_eq!(
            win.brand.colors[5],
            [0xE0, 0x31, 0x31, 255],
            "Dark's red, Bold's"
        );
    }
    let new = bench.app.front;
    let made_in = |bench: &Bench| {
        let open = bench
            .app
            .windows
            .iter()
            .find(|win| win.id == new)?
            .open
            .as_ref()?;
        open.loaded.document.brand().map(str::to_owned)
    };
    assert_eq!(made_in(&bench).as_deref(), Some("Dark"));
    bench.run(Command::Undo);
    assert_eq!(made_in(&bench).as_deref(), Some("Light"));
    let window = bench.app.windows.iter().find(|win| win.id == new).unwrap();
    assert_eq!(window.brand.current, 0, "its tools follow it back to Light");
    bench.app.close(new);
    bench.work();
    assert_eq!(bench.app.windows.len(), 1);
    bench.app.front = bench.app.windows[0].id;

    // The color a shape has is added to the brand, and taken out by
    // the same command. With nothing selected there is no color to add.
    bench.run(Command::Brand(BrandDo::Keep("fill.color")));
    assert_eq!(colors(&bench).len(), 13);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2])));
    bench.run(Command::Brand(BrandDo::Keep("fill.color")));
    assert_eq!(colors(&bench).len(), 14);
    assert_eq!(
        colors(&bench)[13],
        [0xFF, 0xF2, 0xCC, 0xFF],
        "the diamond's"
    );
    assert!(bench.front().brand.restorable);
    // What the document uses and the brand now has is not offered twice.
    let front = bench.front();
    let besides = used_besides(&front.open.as_ref().unwrap().colors, &front.brand.colors);
    assert!(!besides.contains(&[0xFF, 0xF2, 0xCC, 0xFF]), "{besides:?}");
    assert!(besides.contains(&[0xD5, 0xE8, 0xD4, 0xFF]), "{besides:?}");
    bench.run(Command::Brand(BrandDo::Keep("fill.color")));
    assert_eq!(colors(&bench).len(), 13);
    assert!(!bench.front().brand.restorable);
    // A brand that came with the program is put back as it came.
    bench.run(Command::Brand(BrandDo::Keep("fill.color")));
    bench.run(Command::Brand(BrandDo::Restore));
    assert_eq!(colors(&bench).len(), 13);
    // None of that touched the document.
    assert!(!bench.front().open.as_ref().unwrap().edited());

    // Loading and saving ask for a file in a dialog, which no test may
    // open (making one shows it): a test answers as the dialog would. One
    // dismissed changes nothing.
    bench.heard(Reply::Chosen(Purpose::LoadBrand, None));
    bench.heard(Reply::Chosen(Purpose::SaveBrand, None));
    assert_eq!(names(&bench), ["Light", "Dark"]);

    // A company's palette, from a GIMP file, is a brand of colors alone.
    std::fs::create_dir_all(&directory).unwrap();
    let brand = directory.join("brand.gpl");
    std::fs::write(
        &brand,
        "GIMP Palette\nName: Acme\n#\n0 82 155 Acme blue\n255 184 28 Acme gold\n",
    )
    .unwrap();
    bench.heard(Reply::Chosen(Purpose::LoadBrand, Some(brand)));
    assert_eq!(names(&bench), ["Light", "Dark", "Acme"]);
    assert_eq!(bench.front().brand.current, 2);
    assert_eq!(colors(&bench), [[0, 82, 155, 255], [255, 184, 28, 255]]);
    assert_eq!(bench.front().message.as_deref(), Some("brand: Acme"));
    // A color from it is given like any other.
    let blue = colors(&bench)[0];
    bench.run(Command::Set("fill.color", Setting::Color(blue)));
    let open = bench.front().open.as_ref().unwrap();
    let diamond = open.shown().canvases[0].find(2).unwrap();
    assert_eq!(
        properties::find("fill.color")
            .unwrap()
            .read(diamond)
            .as_deref(),
        Some("#00529B")
    );

    // Saved under another name, it is a brand of that name, in use.
    let copy = directory.join("Acme two.toml");
    bench.heard(Reply::Chosen(Purpose::SaveBrand, Some(copy.clone())));
    assert_eq!(names(&bench), ["Light", "Dark", "Acme", "Acme two"]);
    assert_eq!(bench.front().brand.current, 3);
    let written = std::fs::read_to_string(&copy).unwrap();
    assert!(written.contains("name = \"Acme two\"\n"), "{written}");
    assert!(
        written.contains("name = \"Acme blue\"\nhex = \"#00529B\"\n"),
        "{written}"
    );

    // What is not a brand is not loaded, and the window says why.
    let other = directory.join("notes.toml");
    std::fs::write(&other, "Dear all,\n").unwrap();
    bench.heard(Reply::Chosen(Purpose::LoadBrand, Some(other)));
    assert_eq!(names(&bench).len(), 4);
    let said = bench.front().message.clone().unwrap();
    assert!(said.contains("notes.toml was not loaded"), "{said}");

    // And all of it is in the window: the brand's colors, its name
    // among the others, the picker with the means to add to it.
    bench.run(open_panel("fill.color"));
    let picture = painted(&mut bench, "window-brand");
    let blues = picture
        .pixels
        .iter()
        .filter(|pixel| **pixel == [0, 82, 155, 255])
        .count();
    assert!(blues > 150, "the brand's blue is on {blues} pixels");
    // With nothing selected the brands can still be chosen from.
    bench.run(Command::ColorPanel(PanelDo::Cancel));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(Vec::new())));
    bench.run(Command::Brand(BrandDo::Choose(1)));
    bench.run(Command::Brand(BrandDo::Keep("fill.color")));
    painted(&mut bench, "window-brands");
}

#[test]
fn a_color_is_tried_as_it_is_picked_and_given_when_let_go() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "picker");
    // What the window shows, which while a color is tried is not
    // what the document holds.
    let shown = |bench: &Bench, id: i64, name: &str| {
        let open = bench.front().open.as_ref().unwrap();
        let graphic = open.shown().canvases[0].find(id).unwrap();
        properties::find(name).unwrap().read(graphic)
    };
    let edited = |bench: &Bench| bench.front().open.as_ref().unwrap().edited();
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    let was = shown(&bench, 1, "fill.color");
    // The panel for one color is opened; opening another's closes it,
    // and Cancel closes that.
    bench.run(open_panel("fill.color"));
    assert_eq!(panel_of(&bench), Some("fill.color"));
    bench.run(open_panel("stroke.color"));
    assert_eq!(panel_of(&bench), Some("stroke.color"));
    bench.run(Command::ColorPanel(PanelDo::Cancel));
    assert_eq!(panel_of(&bench), None);

    // While the pointer is held in the picker the color shows, and
    // the document is not changed.
    bench
        .front_mut()
        .picked("fill.color", [0x3A, 0x7B, 0xD5, 0xFF], false);
    assert_eq!(shown(&bench, 1, "fill.color").as_deref(), Some("#3A7BD5"));
    bench
        .front_mut()
        .picked("fill.color", [0x10, 0x20, 0x30, 0xFF], false);
    assert_eq!(shown(&bench, 1, "fill.color").as_deref(), Some("#102030"));
    assert!(!edited(&bench));
    // Let go, it is given: one step, however far the pointer went.
    bench
        .front_mut()
        .picked("fill.color", [0x10, 0x20, 0x30, 0xFF], true);
    bench.work();
    assert!(edited(&bench));
    bench.run(Command::Undo);
    assert_eq!(shown(&bench, 1, "fill.color"), was);
    assert!(!edited(&bench));

    // Let go on the color it had, nothing is changed, and the
    // colors tried on the way are gone from the window.
    let same = rgba(was.as_deref().unwrap()).unwrap();
    bench
        .front_mut()
        .picked("fill.color", [0xFF, 0x00, 0x00, 0xFF], false);
    bench.front_mut().picked("fill.color", same, true);
    assert_eq!(shown(&bench, 1, "fill.color"), was);
    assert!(!edited(&bench));
    // A color with only some of it showing is kept so.
    bench
        .front_mut()
        .picked("fill.color", [0xFF, 0x00, 0x00, 0x80], true);
    assert_eq!(shown(&bench, 1, "fill.color").as_deref(), Some("#FF000080"));

    // What has no fill is filled by picking a color for it, in the
    // same step, though it was tried on the way.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![11])));
    assert_eq!(shown(&bench, 11, "fill").as_deref(), Some("none"));
    bench
        .front_mut()
        .picked("fill.color", [0xFF, 0xF2, 0xCC, 0xFF], false);
    assert_eq!(shown(&bench, 11, "fill").as_deref(), Some("solid"));
    bench
        .front_mut()
        .picked("fill.color", [0xFF, 0xF2, 0xCC, 0xFF], true);
    assert_eq!(shown(&bench, 11, "fill").as_deref(), Some("solid"));
    bench.run(Command::Undo);
    assert_eq!(shown(&bench, 11, "fill").as_deref(), Some("none"));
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
    // Another is taken in hand, and moved to the front.
    bench.run(Command::Layer(2, LayerDo::Activate));
    assert_eq!(active(&bench), 2);
    bench.run(Command::Layer(2, LayerDo::Place(0)));
    assert_eq!(layers(&bench), ["Flow", "Sketches", "Notes"]);
    assert_eq!(active(&bench), 0);
    // The layer in hand is deleted, with what is on it.
    bench.run(Command::Layer(1, LayerDo::Activate));
    bench.run(Command::DeleteLayer);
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
fn arrow_keys_move_what_is_selected_or_else_the_view() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "arrows");
    let arrow = |across, down, long| Command::Arrow { across, down, long };
    // With nothing selected an arrow moves the view over the picture.
    let before = bench.front().command.0;
    bench.run(arrow(1.0, 0.0, false));
    bench.run(arrow(0.0, -1.0, true));
    assert_eq!(
        bench.front().command,
        (
            before + 2,
            ViewCommand::PanBy(Vec2::new(0.0, -LINE * LONG_STEP))
        )
    );
    assert!(!bench.front().open.as_ref().unwrap().edited());

    // With something selected it moves that: a point, or ten. The
    // label #9 among them stays on its line. #3 is at (60,330).
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3, 9])));
    bench.run(arrow(1.0, 0.0, false));
    bench.run(arrow(0.0, -1.0, true));
    let at = where_is(&bench, 3);
    assert_eq!((at.x, at.y), (61.0, 320.0));
    assert_eq!(bench.front().command.0, before + 2, "the view stayed");
    // Each press is a step to undo.
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 3).y, 330.0);
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 3).x, 60.0);
    // A label alone is not moved by the arrows, and nor is the view.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![9])));
    bench.run(arrow(1.0, 0.0, false));
    assert!(!bench.front().open.as_ref().unwrap().edited());
    assert_eq!(bench.front().command.0, before + 2);
}

#[test]
fn an_arrow_key_pressed_in_the_window_nudges_and_shift_makes_it_far() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, Modifiers, NamedKey};

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "arrow-keys");
    let front = bench.app.front;
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    let press = |key, modifiers| {
        TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(key),
            modifiers,
            ..KeyboardEvent::default()
        })
    };
    // #3 is at (60,330). The keys go through the window's own views.
    let right = press(NamedKey::ArrowRight, Modifiers::default());
    assert_eq!(told(&mut bench, front, right), 1);
    assert_eq!(where_is(&bench, 3).x, 61.0);
    let far_down = press(NamedKey::ArrowDown, Modifiers::SHIFT);
    assert_eq!(told(&mut bench, front, far_down), 1);
    let at = where_is(&bench, 3);
    assert_eq!((at.x, at.y), (61.0, 340.0));
}

#[test]
fn keys_and_buttons_ask_the_view() {
    let mut bench = Bench::new();
    bench.open("features/flow.graffle");
    let before = bench.front().command.0;
    bench.run(Command::ZoomIn);
    assert_eq!(
        bench.front().command,
        (before + 1, ViewCommand::ZoomBy(ZOOM_STEP))
    );
    bench.run(Command::Pan(-1.0, 0.0));
    assert_eq!(
        bench.front().command,
        (before + 2, ViewCommand::PanBy(Vec2::new(-LINE, 0.0)))
    );
    // Asking the same again is asking anew.
    bench.run(Command::Fit);
    bench.run(Command::Fit);
    assert_eq!(bench.front().command, (before + 4, ViewCommand::Fit));
}

#[test]
fn what_is_entered_in_a_field_can_be_untop_at_once() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "field-undo");
    let width = |bench: &Bench| where_is(bench, 3).width;
    // Whether a command can be run, and whether it has its key.
    let entry = |bench: &Bench, wanted: Command| {
        let menus = bench.front().menus();
        let entries = menus.iter().flat_map(|menu| &menu.items);
        entries
            .filter_map(|item| match item {
                Item::Entry(entry) if entry.command == wanted => {
                    Some((entry.enabled, entry.shortcut.is_some()))
                }
                _ => None,
            })
            .next()
            .unwrap()
    };
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    // The width of #3 is typed into its field and entered. The field
    // still has the keys.
    bench.front_mut().field_focus("width", true);
    bench.front_mut().field_entered("width", "200");
    assert_eq!(width(&bench), 200.0);
    assert!(bench.front().is_typing());
    // It can be undone there and then, from the menu or by its key, and
    // done again.
    assert_eq!(entry(&bench, Command::Undo), (true, true));
    bench.run(Command::Undo);
    assert_eq!(width(&bench), 160.0);
    assert_eq!(entry(&bench, Command::Redo), (true, true));
    bench.run(Command::Redo);
    assert_eq!(width(&bench), 200.0);
    // The keys that cut, copy, paste and delete are still the field's.
    for command in [Command::Cut, Command::Copy, Command::Paste, Command::Delete] {
        assert_eq!(entry(&bench, command), (false, false), "{command:?}");
    }
    // Undone with something half typed, that is let go: leaving the field
    // does not set it after all.
    bench.front_mut().field_typed("width", "999".to_owned());
    bench.run(Command::Undo);
    bench.front_mut().field_focus("width", false);
    assert_eq!(width(&bench), 160.0);

    // While words are typed over a shape on the canvas it is otherwise:
    // Undo waits, since the words are not the document's yet.
    bench.run(Command::Redo);
    bench.front_mut().pressed(Report::Typing(true));
    assert_eq!(entry(&bench, Command::Undo), (false, false));
    bench.front_mut().pressed(Report::Typing(false));
    assert_eq!(entry(&bench, Command::Undo), (true, true));
}

#[test]
fn backspace_deletes_what_is_selected_beside_the_systems_menu_bar() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "backspace");
    // As on a Mac: the menus are the system's, which does not run a key
    // that has no Command in it.
    bench.app.menus = MenuStyle::System;
    let front = bench.app.front;
    let there = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0].find(id).is_some()
    };
    let key = |key: Key| {
        TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key,
            ..KeyboardEvent::default()
        })
    };
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    // Backspace, pressed in the window, deletes it.
    assert_eq!(
        told(&mut bench, front, key(Key::Named(NamedKey::Backspace))),
        1
    );
    assert!(!there(&bench, 3));
    // A letter takes a tool the same way.
    assert_eq!(bench.front().tool, Mode::Select);
    told(&mut bench, front, key(Key::Character("c".into())));
    assert_eq!(bench.front().tool, Mode::Line);

    // Should the same press come from the menu bar as well, it is one
    // press: the command is run once. Here that would otherwise delete
    // twice, and the second time something else.
    bench.run(Command::Select);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    bench.app.keyed(false, front, Command::Delete);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2])));
    bench.app.keyed(true, front, Command::Delete);
    assert!(!there(&bench, 1) && there(&bench, 2));
    // The same road twice is two presses.
    bench.app.keyed(true, front, Command::Delete);
    assert!(!there(&bench, 2));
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
fn several_shapes_are_stretched_together_by_one_handle() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "stretch");
    let shown = |bench: &Bench, id: i64| {
        let open = bench.front().open.as_ref().unwrap();
        open.shown().canvases[0].find(id).unwrap().bounds().unwrap()
    };
    // The circle #1 and the diamond #2, in the box (80,40) 120×220, pulled
    // to twice as wide from the same corner.
    let stretch = Gesture::Stretch {
        graphics: vec![1, 2],
        from: diagrand_model::Rect::new(80.0, 40.0, 120.0, 220.0),
        to: diagrand_model::Rect::new(80.0, 40.0, 240.0, 220.0),
    };
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    // While the handle is dragged both show as they would be, and the
    // document is not yet changed.
    bench
        .front_mut()
        .pressed(Report::Trying(Some(stretch.clone())));
    assert_eq!(shown(&bench, 1).width, 160.0);
    assert_eq!(shown(&bench, 2).width, 240.0);
    assert!(!bench.front().open.as_ref().unwrap().edited());
    // Let go, both are stretched, in one step.
    bench.front_mut().pressed(Report::Done(stretch));
    bench.work();
    let (circle, diamond) = (where_is(&bench, 1), where_is(&bench, 2));
    assert_eq!((circle.x, circle.width), (120.0, 160.0));
    assert_eq!((diamond.x, diamond.width), (80.0, 240.0));
    assert_eq!(circle.height, 80.0, "not taller: the box was only widened");
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 1).width, 80.0);
    assert_eq!(where_is(&bench, 2).width, 120.0);
    assert!(!bench.front().open.as_ref().unwrap().edited());
}

#[test]
fn the_icons_are_drawn() {
    use diagrand_ui_kit::Icon;
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::masonry::core::NewWidget;

    // Each by itself, large, dark on white: something is drawn of every
    // one, none fills its square, and no two are the same picture.
    let mut seen: Vec<(&str, Vec<bool>)> = Vec::new();
    for (name, glyph) in icons::all() {
        assert!(!glyph.is_empty(), "{name} has no paths that could be read");
        let mut harness = TestHarness::create_with(
            theme::properties(),
            NewWidget::new(Icon::new(glyph, colors::TEXT).with_side(96.0)),
            TestHarnessParams::default()
                .with_size((96, 96))
                .with_background(xilem::Color::WHITE),
        );
        let picture = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            let file = format!("icon-{}.png", name.replace(' ', "-"));
            picture.save(Path::new(&directory).join(file)).unwrap();
        }
        let inked: Vec<bool> = picture.pixels().map(|pixel| pixel.0[0] < 128).collect();
        let ink = inked.iter().filter(|dark| **dark).count();
        assert!(ink > 200, "{name} is nearly nothing: {ink} pixels");
        assert!(ink < 96 * 96 / 2, "{name} is nearly all ink: {ink} pixels");
        // It keeps within its square, with a little room round it.
        let edge = (0..96_usize)
            .flat_map(|at| [at, 95 * 96 + at, at * 96, at * 96 + 95])
            .filter(|at| inked[*at])
            .count();
        assert_eq!(edge, 0, "{name} runs off the edge of its square");
        for (other, picture) in &seen {
            let unlike = picture.iter().zip(&inked).filter(|(a, b)| a != b).count();
            assert!(unlike > 60, "{name} and {other} are the same picture");
        }
        seen.push((name, inked));
    }
    assert!(seen.len() >= 13);
}

#[test]
fn an_icon_says_what_it_is_for_when_the_pointer_rests_on_it() {
    use diagrand_ui_kit::TOOLTIP_DELAY;
    use std::sync::Mutex;

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "tooltips");
    let front = bench.app.front;
    // How much of the window is the pale grey of the words' box, and
    // where it begins.
    type Corner = Option<(u32, u32)>;
    let boxes: Arc<Mutex<Vec<Corner>>> = Arc::default();
    let look = |name: &'static str| -> Step {
        let boxes = boxes.clone();
        Box::new(move |harness| {
            let picture = harness.render();
            if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
                picture
                    .save(Path::new(&directory).join(format!("{name}.png")))
                    .unwrap();
            }
            // The box is the one place with an unbroken run of its own
            // grey: the first row with twenty such pixels side by side is
            // its top, and the first of them its left. (Unbroken, because
            // the box may lie over the ruler, whose marks have that grey
            // between them.)
            let pale = |x: u32, y: u32| picture.get_pixel(x, y).0 == [0xF4, 0xF4, 0xF4, 0xFF];
            let found = (0..picture.height()).find_map(|y| {
                let mut run = 0;
                (0..picture.width()).find_map(|x| {
                    run = if pale(x, y) { run + 1 } else { 0 };
                    (run == 20).then(|| (x + 1 - 20, y))
                })
            });
            boxes.lock().unwrap().push(found);
        })
    };
    // The tools for shapes and lines are in the toolbar; the glass with a
    // plus is in the bar along the bottom, at the right. Each is found by
    // its words.
    driven(
        &mut bench,
        front,
        vec![
            point_at("Shape"),
            look("tooltip-not-yet"),
            Box::new(|harness| harness.advance_time(TOOLTIP_DELAY * 2)),
            look("tooltip-shape"),
            // Along to the next: its words are up at once.
            point_at("Line"),
            look("tooltip-line"),
            // Away, and they are gone.
            Box::new(|harness| harness.mouse_move(kurbo::Point::new(450.0, 300.0))),
            look("tooltip-gone"),
            // At the foot of the window they go over the control.
            Box::new(|harness| harness.advance_time(std::time::Duration::from_secs(3))),
            point_at("Zoom In"),
            Box::new(|harness| harness.advance_time(TOOLTIP_DELAY * 2)),
            look("tooltip-above"),
        ],
    );
    let boxes = boxes.lock().unwrap().clone();
    assert_eq!(boxes[0], None, "not before the pointer has rested");
    let (shape_x, shape_y) = boxes[1].expect("the words for the shape tool");
    assert!(shape_y > 55, "under the toolbar's button: {shape_y}");
    let (line_x, _) = boxes[2].expect("the words for the line tool, at once");
    assert!(line_x > shape_x, "{line_x} against {shape_x}");
    assert_eq!(boxes[3], None, "gone when the pointer is");
    let (_, above) = boxes[4].expect("the words for zooming in");
    assert!(above < 565, "over the button at the foot: {above}");

    // The words are the command's name, and its key where it has one.
    let menus = bench.front().menus();
    let key = menus
        .iter()
        .flat_map(|menu| menu.items.iter())
        .find_map(|item| match item {
            Item::Entry(entry) if entry.command == Command::Select => entry.shortcut,
            _ => None,
        });
    assert!(key.is_some(), "choosing has a key, which its words give");
}

#[test]
fn the_inspector_has_tabs_and_parts_that_fold() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "inspector-tabs");
    assert_eq!(bench.front().tab, Tab::Object);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    let object = painted(&mut bench, "inspector-object");

    // A part is folded away by its title, and opened by it again; which
    // are folded is the window's, whatever is selected.
    // Only the shadow's details begin folded away.
    assert_eq!(
        bench.front().folded.iter().copied().collect::<Vec<_>>(),
        ["Shadow"]
    );
    bench.run(Command::Fold("Fill"));
    bench.run(Command::Fold("Stroke"));
    assert!(bench.front().folded.contains("Fill"));
    let folded = painted(&mut bench, "inspector-folded");
    // With two parts folded away there is less in the panel: the swatch
    // of the fill, in #1's own green, is gone from it.
    let fill = rgba(&read_property(&bench, 1, "fill.color")).unwrap();
    let green = |picture: &Painted| {
        picture
            .pixels
            .iter()
            .filter(|pixel| **pixel == fill)
            .count()
    };
    assert!(green(&folded) < green(&object), "the swatch is folded away");
    bench.run(Command::Fold("Fill"));
    assert!(!bench.front().folded.contains("Fill"));
    assert!(bench.front().folded.contains("Stroke"));
    bench.run(Command::Fold("Stroke"));

    // The other tab is about the canvas; and choosing something brings
    // the inspector back to what is chosen.
    bench.run(Command::InspectorTab(Tab::Canvas));
    assert_eq!(bench.front().tab, Tab::Canvas);
    painted(&mut bench, "inspector-canvas");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(Vec::new())));
    assert_eq!(
        bench.front().tab,
        Tab::Canvas,
        "choosing nothing changes nothing"
    );
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2])));
    assert_eq!(bench.front().tab, Tab::Object);
}

#[test]
fn the_canvas_tab_sizes_the_canvas_sets_its_grid_and_lays_it_out() {
    use diagrand_model::CanvasSizing;

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "inspector-canvas");
    bench.run(Command::InspectorTab(Tab::Canvas));
    let canvas = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0].clone()
    };
    assert_eq!(canvas(&bench).sizing(), CanvasSizing::Fixed);

    // How it is sized, and how large: each is a step to undo.
    bench.run(Command::SetCanvas(CanvasSetting::Sizing(
        CanvasSizing::Flexible,
    )));
    assert_eq!(canvas(&bench).sizing(), CanvasSizing::Flexible);
    bench.front_mut().set_as_typed("canvas.width", "1000");
    let sized = canvas(&bench);
    assert_eq!(
        sized.sizing(),
        CanvasSizing::Fixed,
        "given a width, it is fixed"
    );
    assert_eq!(sized.size.map(|size| size.width), Some(1000.0));
    bench.front_mut().set_as_typed("canvas.height", "wide");
    assert!(
        bench.front().message.is_some(),
        "what is no number is said to be none"
    );
    assert_eq!(canvas(&bench).size.map(|size| size.height), Some(600.0));
    bench.run(Command::Undo);
    assert_eq!(canvas(&bench).sizing(), CanvasSizing::Flexible);
    bench.run(Command::Undo);
    assert_eq!(canvas(&bench).sizing(), CanvasSizing::Fixed);

    // Each number has a stepper: a step of the canvas's is one to undo,
    // and a layout's gaps are the window's.
    let width = |bench: &Bench| canvas(bench).size.map(|size| size.width);
    let was = width(&bench).unwrap();
    bench.run(Command::StepTyped("canvas.width", 10.0));
    assert_eq!(width(&bench), Some(was + 10.0));
    bench.run(Command::StepTyped("canvas.width", -10.0));
    bench.run(Command::StepTyped("canvas.width", -10.0));
    assert_eq!(width(&bench), Some(was - 10.0));
    bench.run(Command::Undo);
    assert_eq!(width(&bench), Some(was));
    bench.run(Command::Undo);
    let gap = bench.front().layout.gap;
    bench.run(Command::StepTyped("layout.gap", 10.0));
    assert_eq!(bench.front().layout.gap, gap + 10.0);
    bench.run(Command::StepTyped("layout.gap", -10.0));

    // Its grid.
    let snapped = canvas(&bench).grid.snaps;
    bench.run(Command::SetCanvas(CanvasSetting::GridSnaps(!snapped)));
    assert_eq!(canvas(&bench).grid.snaps, !snapped);
    bench.front_mut().set_as_typed("grid.spacing", "25");
    assert_eq!(canvas(&bench).grid.spacing, Some(25.0));
    bench.front_mut().set_as_typed("grid.spacing", "0");
    assert_eq!(
        canvas(&bench).grid.spacing,
        Some(25.0),
        "no grid is that fine"
    );

    // The layout: which way and how far apart are the window's to keep,
    // and Lay Out Now is one step that moves the shapes.
    bench.run(Command::LayoutWay(Direction::Right));
    bench.front_mut().set_as_typed("layout.rank", "90");
    bench.front_mut().set_as_typed("layout.gap", "-3");
    assert_eq!(bench.front().layout.direction, Direction::Right);
    assert_eq!(bench.front().layout.rank_gap, 90.0);
    assert_eq!(bench.front().layout.gap, 40.0, "a gap is nought or more");
    let before = (where_is(&bench, 1), where_is(&bench, 2));
    bench.run(Command::LayOut);
    bench.work();
    let (start, check) = (where_is(&bench, 1), where_is(&bench, 2));
    assert!(
        start.x + start.width + 90.0 <= check.x + 0.01,
        "{start:?} {check:?}"
    );
    assert!((start.y + start.height / 2.0 - (check.y + check.height / 2.0)).abs() < 1.0);
    bench.run(Command::Undo);
    assert_eq!((where_is(&bench, 1), where_is(&bench, 2)), before);
    // With two things selected, only those are laid out.
    let save = where_is(&bench, 3);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    bench.run(Command::LayoutWay(Direction::Down));
    bench.run(Command::LayOut);
    assert_eq!(where_is(&bench, 3), save);
    painted(&mut bench, "inspector-laid-out");
}

#[test]
fn a_picture_is_exported_from_a_sheet_that_shows_what_it_will_be() {
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "export-sheet");
    assert!(bench.front().exporting.is_none());

    // Export puts the sheet up, and a picture of what would be exported
    // is drawn for it away from the window.
    bench.run(Command::Export);
    assert!(bench.front().exporting.is_some());
    assert!(bench.front().exporting.as_ref().unwrap().preview.is_none());
    assert_eq!(bench.work(), 1, "one preview was asked for");
    let sheet = |bench: &Bench| {
        let sheet = bench.front().exporting.as_ref().unwrap();
        (sheet.how.format, sheet.how, sheet.preview.clone())
    };
    let (format, how, preview) = sheet(&bench);
    assert_eq!(format, Format::Png);
    assert_eq!(how, Exporting::default());
    // The first canvas is 800 by 600 points.
    assert_eq!(preview.expect("the preview came").points, (800.0, 600.0));
    let shown = painted(&mut bench, "export-sheet");
    // The sheet is in the middle of the window, white on a veiled window.
    assert_eq!(shown.at(300, 340), [0xFF, 0xFF, 0xFF, 0xFF]);
    let veiled = shown.at(20, 300);
    assert!(
        veiled[0] < 0xD0,
        "the rest of the window is dimmed: {veiled:?}"
    );

    // While it is up nothing else in the window is done.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    let before = where_is(&bench, 1);
    bench.run(Command::Delete);
    bench.run(Command::Arrow {
        across: 1.0,
        down: 0.0,
        long: false,
    });
    bench.run(Command::Inspector);
    assert_eq!(where_is(&bench, 1), before);
    assert!(bench.front().inspector);

    // What is chosen on it is what will be exported, and each change has
    // the picture drawn again.
    bench.run(Command::Exporting(ExportDo::Transparent(true)));
    // How fine it is to be is typed, in pixels to the inch: 216 is three
    // to the point. What is no such number is refused, and says so.
    bench.front_mut().set_as_typed("export.ppi", "9000");
    assert!(
        bench
            .front()
            .message
            .as_deref()
            .unwrap()
            .contains("18 to 576")
    );
    bench.front_mut().set_as_typed("export.ppi", "fine");
    assert_eq!(sheet(&bench).1.scale, 2.0, "as it was");
    bench.front_mut().set_as_typed("export.ppi", " 216 ");
    assert!(bench.front().message.is_none());
    bench.run(Command::Exporting(ExportDo::NonPrinting(true)));
    assert_eq!(bench.work(), 3);
    let (_, how, preview) = sheet(&bench);
    assert_eq!(
        (how.scale, how.transparent, how.non_printing),
        (3.0, true, true)
    );
    assert!(preview.is_some());
    bench.run(Command::Exporting(ExportDo::As(Format::Pdf)));
    bench.work();
    let alone = sheet(&bench).2.unwrap().bytes.expect("a PDF was made");
    painted(&mut bench, "export-sheet-pdf");

    // The whole document as a PDF has a page to each canvas, which the
    // sheet turns through, and is a longer file than one canvas alone.
    let page = |bench: &Bench| bench.front().exporting.as_ref().unwrap().page;
    bench.run(Command::Exporting(ExportDo::Whole(true)));
    bench.work();
    assert_eq!(page(&bench), 0);
    assert!(sheet(&bench).2.unwrap().bytes.unwrap() > alone);
    bench.run(Command::Exporting(ExportDo::Turn(1)));
    bench.run(Command::Exporting(ExportDo::Turn(1)));
    assert_eq!(page(&bench), 1, "there are two canvases and no third");
    bench.work();
    // The second canvas has no page of its own and is not 800 by 600.
    assert_ne!(sheet(&bench).2.unwrap().points, (800.0, 600.0));
    painted(&mut bench, "export-sheet-pages");
    // Or each canvas has a file, and the sheet shows the one turned to.
    bench.run(Command::Exporting(ExportDo::Paged(false)));
    bench.work();
    assert!(sheet(&bench).1.makes_folder(2));
    painted(&mut bench, "export-sheet-files");
    bench.run(Command::Exporting(ExportDo::Turn(-5)));
    assert_eq!(page(&bench), 0);
    bench.run(Command::Exporting(ExportDo::Whole(false)));
    assert_eq!(page(&bench), 0, "one canvas alone is the one showing");
    // As XML: the whole document as text, with none of a picture's
    // settings, under a name that is not the document's own.
    bench.run(Command::Exporting(ExportDo::As(Format::Xml)));
    bench.work();
    painted(&mut bench, "export-sheet-xml");
    bench.run(Command::Exporting(ExportDo::As(Format::Png)));
    bench.work();

    // A place is chosen, and the picture is written as the sheet had it:
    // three pixels to the point. The sheet is then done with.
    let to = copy.with_file_name("flow.png");
    bench.heard(Reply::Chosen(Purpose::Export, Some(to.clone())));
    assert!(bench.front().exporting.is_none());
    bench.work();
    assert!(
        bench.front().status().contains("exported to"),
        "{}",
        bench.front().status()
    );
    let written = std::fs::read(&to).unwrap();
    // A PNG says how wide and tall it is at bytes 16 to 24.
    let side = |at: usize| u32::from_be_bytes(written[at..at + 4].try_into().unwrap());
    assert_eq!((side(16), side(20)), (2400, 1800));

    // Given up, it is put away and nothing is written; and a place
    // chosen with no sheet up exports as it always did.
    bench.run(Command::Export);
    bench.work();
    bench.run(Command::Exporting(ExportDo::Cancel));
    assert!(bench.front().exporting.is_none());
    bench.run(Command::Inspector);
    assert!(!bench.front().inspector, "the window is itself again");
    let plain = copy.with_file_name("plain.png");
    bench.heard(Reply::Chosen(Purpose::Export, Some(plain.clone())));
    bench.work();
    let written = std::fs::read(&plain).unwrap();
    let side = |at: usize| u32::from_be_bytes(written[at..at + 4].try_into().unwrap());
    assert_eq!((side(16), side(20)), (1600, 1200));

    // Every canvas as a picture of its own: what is named is a folder,
    // which is made, with a file in it for each.
    bench.run(Command::Export);
    bench.run(Command::Exporting(ExportDo::Whole(true)));
    bench.work();
    let folder = copy.with_file_name("every canvas");
    bench.heard(Reply::Chosen(Purpose::Export, Some(folder.clone())));
    bench.work();
    assert!(
        bench.front().status().contains("exported 2 files to"),
        "{}",
        bench.front().status()
    );
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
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

#[test]
fn a_label_is_moved_off_its_line_from_the_inspector() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "label-offset");
    // The label #9 of the line #6, which runs down at x = 140.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![9])));
    let middle_x = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        let canvas = &open.loaded.document.canvases[0];
        let label = canvas.find(9).unwrap();
        diagrand_engine::hit::label_place(label, canvas)
            .unwrap()
            .center()
            .x
    };
    let read = |bench: &Bench, name: &str| {
        let open = bench.front().open.as_ref().unwrap();
        let label = open.loaded.document.canvases[0].find(9).unwrap();
        diagrand_engine::properties::find(name)
            .unwrap()
            .read(label)
            .unwrap()
    };
    let was = middle_x(&bench);
    bench.run(Command::Set("label.offset", Setting::To("20")));
    assert_eq!(read(&bench, "label.offset"), "20");
    // Down the page, the left of the line's way is to the right.
    assert!((middle_x(&bench) - was).abs() > 19.0, "it did not move");
    bench.run(Command::Set("label.offset", Setting::Step(1.0)));
    assert_eq!(read(&bench, "label.offset"), "21");
    bench.run(Command::Set("label.position", Setting::To("0.25")));
    assert_eq!(read(&bench, "label.position"), "0.25");
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    assert!((middle_x(&bench) - was).abs() < 0.01);
}

/// Opens the panel a color is chosen in, as a press on its swatch does.
fn open_panel(name: &'static str) -> Command {
    Command::ColorPanel(PanelDo::Open(
        name,
        // Where the fill's swatch is in a window of the tests' size.
        kurbo::Rect::new(618.0, 234.0, 662.0, 256.0),
    ))
}

/// Which color the panel of the window in front is open for.
fn panel_of(bench: &Bench) -> Option<&'static str> {
    bench.front().color_panel.as_ref().map(|panel| panel.name)
}

/// A property of a graphic of the first canvas of the window in front.
fn read_property(bench: &Bench, id: i64, name: &str) -> String {
    let open = bench.front().open.as_ref().unwrap();
    let graphic = open.loaded.document.canvases[0].find(id).unwrap();
    properties::find(name).unwrap().read(graphic).unwrap()
}

#[test]
fn a_color_is_tried_in_its_panel_and_kept_in_one_step_when_it_closes() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "color-panel");
    let front = bench.app.front;
    let shown = |bench: &Bench, id: i64, name: &str| {
        let open = bench.front().open.as_ref().unwrap();
        let graphic = open.shown().canvases[0].find(id).unwrap();
        properties::find(name).unwrap().read(graphic).unwrap()
    };
    let edited = |bench: &Bench| bench.front().open.as_ref().unwrap().edited();
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    let was = shown(&bench, 1, "fill.color");

    // A square shows at once, and changes nothing until the panel closes.
    bench.run(open_panel("fill.color"));
    painted(&mut bench, "color-panel");
    // Of brands it offers which is in use, and adding a color the
    // brand lacks; nothing more (the owner's decision, 3 December 2026).
    let words = |bench: &mut Bench| {
        let found = Arc::new(std::sync::Mutex::new(Vec::new()));
        let into = found.clone();
        driven(
            bench,
            front,
            vec![Box::new(move |harness| {
                harness.inspect_widgets(|widget| {
                    if let Some(label) = widget.downcast::<xilem::masonry::widgets::Label>() {
                        into.lock().unwrap().push(label.inner().text().to_string());
                    }
                    if let Some(label) = widget.downcast::<diagrand_ui_kit::ElidedLabel>() {
                        into.lock().unwrap().push(label.inner().text().to_owned());
                    }
                });
            })],
        );
        found.lock().unwrap().clone()
    };
    let said = words(&mut bench);
    assert!(said.iter().any(|said| said == "Brand"), "{said:?}");
    for gone in ["Load…", "Save As…", "Restore", "Remove from brand"] {
        assert!(!said.iter().any(|said| said == gone), "{gone} in {said:?}");
    }
    assert!(said.iter().any(|said| said == "Add to brand"));
    bench.run(Command::ColorPanel(PanelDo::Cancel));

    // Opened low in the window, the panel is moved up to stay inside it;
    // whatever is chosen, it stays where it is. (It once grew a button for
    // a color the palette lacked, was moved up again, and jumped under the
    // pointer: the owner saw it.) Where its heading is says where it is:
    // held against the foot of the window, its foot stays, and its top,
    // where the squares are, is what moved.
    let top_at = |bench: &mut Bench| {
        let found = Arc::new(std::sync::Mutex::new(None));
        let into = found.clone();
        driven(
            bench,
            front,
            vec![Box::new(move |harness| {
                harness.inspect_widgets(|widget| {
                    if let Some(label) = widget.downcast::<xilem::masonry::widgets::Label>()
                        && label.inner().text().as_ref() == "Fill color"
                    {
                        *into.lock().unwrap() = Some(widget.ctx().bounding_box());
                    }
                });
            })],
        );
        found.lock().unwrap().expect("the heading is shown")
    };
    bench.run(Command::ColorPanel(PanelDo::Open(
        "fill.color",
        kurbo::Rect::new(668.0, 520.0, 712.0, 542.0),
    )));
    let first = top_at(&mut bench);
    assert!(first.y1 <= 600.0, "inside the window: {first:?}");
    // A color the brand lacks, and one it has.
    bench.run(Command::ColorPanel(PanelDo::Try([0x12, 0x34, 0x56, 0xFF])));
    assert_eq!(top_at(&mut bench), first);
    bench.run(Command::ColorPanel(PanelDo::Square([0x99, 0, 0, 0xFF])));
    assert_eq!(top_at(&mut bench), first);
    bench.run(Command::ColorPanel(PanelDo::Cancel));
    bench.run(open_panel("fill.color"));
    bench.run(Command::ColorPanel(PanelDo::Square([0x99, 0, 0, 0xFF])));
    assert_eq!(shown(&bench, 1, "fill.color"), "#990000");
    bench.run(Command::ColorPanel(PanelDo::Square([0, 0x52, 0x9B, 0xFF])));
    assert!(!edited(&bench));
    // Cancel puts it back.
    bench.run(Command::ColorPanel(PanelDo::Cancel));
    assert_eq!(shown(&bench, 1, "fill.color"), was);
    assert!(!edited(&bench) && panel_of(&bench).is_none());

    // Done keeps the last tried, as one step.
    bench.run(open_panel("fill.color"));
    bench.run(Command::ColorPanel(PanelDo::Square([0x99, 0, 0, 0xFF])));
    bench.run(Command::ColorPanel(PanelDo::Square([0, 0x52, 0x9B, 0xFF])));
    bench.run(Command::ColorPanel(PanelDo::Done));
    bench.work();
    assert_eq!(shown(&bench, 1, "fill.color"), "#00529B");
    bench.run(Command::Undo);
    assert_eq!(shown(&bench, 1, "fill.color"), was);

    // A press on the panel leaves it open; one anywhere else keeps the
    // color and closes it.
    bench.run(open_panel("fill.color"));
    bench.run(Command::ColorPanel(PanelDo::Square([0x99, 0, 0, 0xFF])));
    bench.run(Command::ColorPanel(PanelDo::Press { inside: true }));
    bench.run(Command::ColorPanel(PanelDo::Press { inside: false }));
    assert_eq!(panel_of(&bench), Some("fill.color"));
    bench.run(Command::ColorPanel(PanelDo::Press { inside: false }));
    assert_eq!(panel_of(&bench), None);
    assert_eq!(shown(&bench, 1, "fill.color"), "#990000");
    assert!(edited(&bench));
    bench.run(Command::Undo);

    // A square keeps the opacity there is; the hex says it all, and
    // Return in its field keeps it.
    bench.run(open_panel("fill.color"));
    bench.run(Command::ColorPanel(PanelDo::Try([0x10, 0x20, 0x30, 0x80])));
    bench.run(Command::ColorPanel(PanelDo::Square([0x99, 0, 0, 0xFF])));
    assert_eq!(shown(&bench, 1, "fill.color"), "#99000080");
    bench.front_mut().field_entered("color.hex", "#336699");
    assert_eq!(panel_of(&bench), None);
    assert_eq!(shown(&bench, 1, "fill.color"), "#336699");
    bench.run(Command::Undo);

    // Escape, as a key, puts the color back.
    bench.run(open_panel("fill.color"));
    bench.run(Command::ColorPanel(PanelDo::Square([0x99, 0, 0, 0xFF])));
    let escape = TextEvent::Keyboard(KeyboardEvent {
        state: KeyState::Down,
        key: Key::Named(NamedKey::Escape),
        ..KeyboardEvent::default()
    });
    told(&mut bench, front, escape);
    assert_eq!(panel_of(&bench), None);
    assert_eq!(shown(&bench, 1, "fill.color"), was);

    // The slider: tried as it is dragged, one step when let go; over
    // things of several colors each keeps its own.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    let colors = |bench: &Bench| [shown(bench, 1, "fill.color"), shown(bench, 2, "fill.color")];
    let before = colors(&bench);
    assert_ne!(before[0], before[1]);
    bench.front_mut().opacity("fill.color", 0.25, false);
    assert!(!edited(&bench));
    bench.front_mut().opacity("fill.color", 0.5, true);
    bench.work();
    let after = colors(&bench);
    for (was, now) in before.iter().zip(&after) {
        assert_eq!(now, &format!("{}80", &was[..7]));
    }
    bench.run(Command::Undo);
    assert_eq!(colors(&bench), before);
}

#[test]
fn while_a_sheet_is_up_the_menus_are_greyed_and_escape_puts_it_away() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};
    let escape = || {
        TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Escape),
            ..KeyboardEvent::default()
        })
    };
    let all_greyed = |bench: &Bench| {
        bench
            .front()
            .menus()
            .iter()
            .flat_map(|menu| menu.items.iter())
            .all(|item| !matches!(item, Item::Entry(entry) if entry.enabled))
    };
    let mut bench = Bench::new();
    let copy = bench.open_copy("features/flow.graffle", "sheet-escape");
    let front = bench.app.front;
    assert!(!all_greyed(&bench));

    // The export sheet.
    bench.run(Command::Export);
    assert!(bench.front().exporting.is_some());
    assert!(all_greyed(&bench));
    told(&mut bench, front, escape());
    assert!(bench.front().exporting.is_none());
    assert!(!all_greyed(&bench));

    // The question before a window with changes closes: Escape is Cancel,
    // and the window stays.
    let moved = Change::Move {
        canvas: 0,
        graphics: vec![3],
        by: Vec2::new(40.0, 0.0),
    };
    assert!(bench.front_mut().change(&moved));
    bench.work();
    bench.app.close(front);
    assert!(bench.front().asking());
    assert!(all_greyed(&bench));
    told(&mut bench, front, escape());
    assert!(!bench.front().asking());
    assert_eq!(bench.app.windows.len(), 1);
    let _ = std::fs::remove_dir_all(copy.parent().unwrap());
}

/// Folds every part of the inspector but those named, so that a test is
/// about what it names wherever the parts begin folded or open.
fn open_only(bench: &mut Bench, titles: &[&'static str]) {
    bench.front_mut().folded = crate::inspector::PARTS
        .iter()
        .copied()
        .filter(|title| !titles.contains(title))
        .collect();
}

/// What the pop-up list named `name` shows as chosen, and where its
/// middle is: found by its name, not by its place among the others.
fn pop_up(harness: &mut Shown, name: &str) -> (Option<usize>, kurbo::Point) {
    let mut found = None;
    harness.inspect_widgets(|widget| {
        if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>()
            && button.inner().label() == Some(name)
        {
            found = Some((
                button.inner().chosen(),
                widget.ctx().bounding_box().center(),
            ));
        }
    });
    found.unwrap_or_else(|| panic!("no pop-up list for {name}"))
}

/// A step that presses the field for `name` and lets it go: found by its
/// name, not by where it is.
fn press_field(name: &'static str) -> Step {
    Box::new(move |harness| {
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(watch) = widget.downcast::<diagrand_ui_kit::FocusWatch>()
                && watch.inner().label() == Some(name)
            {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        let at = found.unwrap_or_else(|| panic!("no field for {name}"));
        harness.mouse_move(at);
        harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
        harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
    })
}

/// A step that moves the pointer onto the control whose words, shown
/// when the pointer rests on it, begin `words`: found by what it says,
/// not by where it is.
/// A double click on words, a label's, as the system sends one: the
/// second press counted as the second.
fn double_click_words(words: &'static str) -> Step {
    click_words(words, 2, xilem::masonry::core::keyboard::Modifiers::empty())
}

/// Clicks on words, a label's, so many times in a row with keys held.
fn click_words(
    words: &'static str,
    clicks: u8,
    modifiers: xilem::masonry::core::keyboard::Modifiers,
) -> Step {
    press_words(
        words,
        clicks,
        modifiers,
        xilem::masonry::core::PointerButton::Primary,
    )
}

/// Presses on words, a label's, with a button of the pointer, so many
/// times in a row with keys held.
fn press_words(
    words: &'static str,
    clicks: u8,
    modifiers: xilem::masonry::core::keyboard::Modifiers,
    button: xilem::masonry::core::PointerButton,
) -> Step {
    Box::new(move |harness| {
        use xilem::masonry::core::{
            PointerButtonEvent, PointerEvent, PointerInfo, PointerState, PointerType,
        };
        let mut found = None;
        harness.inspect_widgets(|widget| {
            // The first such words, from the top.
            let says = widget
                .downcast::<xilem::masonry::widgets::Label>()
                .is_some_and(|label| label.inner().text().as_ref() == words)
                || widget
                    .downcast::<diagrand_ui_kit::ElidedLabel>()
                    .is_some_and(|label| label.inner().text() == words);
            if says && found.is_none() {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        let at = found.unwrap_or_else(|| panic!("no words {words:?}"));
        harness.mouse_move(at);
        let pointer = PointerInfo {
            pointer_id: None,
            persistent_device_id: None,
            pointer_type: PointerType::Mouse,
        };
        for count in 1..=clicks {
            let state = PointerState {
                position: xilem::dpi::PhysicalPosition::new(at.x, at.y),
                count,
                modifiers,
                ..PointerState::default()
            };
            let event = |state: PointerState| PointerButtonEvent {
                button: Some(button),
                pointer,
                state,
            };
            harness.process_pointer_event(PointerEvent::Down(event(state.clone())));
            harness.process_pointer_event(PointerEvent::Up(event(state)));
        }
    })
}

fn point_at(words: &'static str) -> Step {
    Box::new(move |harness| {
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(tipped) = widget.downcast::<diagrand_ui_kit::Tooltipped>()
                && tipped.inner().text().starts_with(words)
            {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        let at = found.unwrap_or_else(|| panic!("no control says {words:?}"));
        harness.mouse_move(at);
    })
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

/// The Object tab's Alignment lines up what is selected with the first of
/// it or with the canvas, and spaces it out (Plan/10; 4 December 2026).
#[test]
fn the_alignment_part_lines_up_with_the_first_or_the_canvas() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "alignment-part");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    // With the first: #2's left edge goes to #1's.
    let left = where_is(&bench, 1).x;
    bench.run(Command::AlignAs(Along::Left));
    assert_eq!(where_is(&bench, 2).x, left);
    // With the canvas, which has a set size: both in its middle across.
    let width = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .size
        .unwrap()
        .width;
    bench.run(Command::AlignTo(true));
    bench.run(Command::AlignAs(Along::Center));
    assert_eq!(where_is(&bench, 1).center().x, width / 2.0);
    assert_eq!(where_is(&bench, 2).center().x, width / 2.0);
    bench.work();
    open_only(&mut bench, &["Alignment"]);
    painted(&mut bench, "inspector-alignment");
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 2).x, left);
}

/// The Canvas tab's Canvas Data keeps a note with the canvas, in a box of
/// several lines (the owner's wish, 4 December 2026).
#[test]
fn the_canvas_is_given_a_note() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "canvas-note");
    bench.run(Command::InspectorTab(Tab::Canvas));
    bench
        .front_mut()
        .set_as_typed("canvas.note", "Drawn for the review\nsecond line");
    let note = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .note
            .clone()
    };
    assert_eq!(
        note(&bench).as_deref(),
        Some("Drawn for the review\nsecond line")
    );
    open_only(&mut bench, &["Canvas Data"]);
    painted(&mut bench, "inspector-canvas-note");
    bench.run(Command::Undo);
    assert_eq!(note(&bench), None);
}

/// What went wrong is said in a band of its own over the bar along the
/// bottom, its words wrapped, and put away by its Close; news stays in the
/// bar, cut short where it is long (the owner's wishes, 4 December 2026:
/// a long message once made the whole window wider).
#[test]
fn what_went_wrong_is_said_in_a_band_of_its_own() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "message-band");
    bench.front_mut().set_as_typed("canvas.scale", "big");
    assert!(bench.front().message.is_some());
    assert!(!bench.front().said().contains("scale"), "not in the bar");
    painted(&mut bench, "message-band");
    bench.run(Command::DismissMessage);
    assert!(bench.front().message.is_none());
    // News, however long, is the bar's, which it does not widen.
    bench.front_mut().news = Some("exported ".to_owned() + &"to a very long place ".repeat(20));
    assert!(bench.front().said().contains("exported"));
    painted(&mut bench, "message-long-news");
}

/// The Canvas tab's Units says what the canvas is measured in and to what
/// scale, as its rulers then say (OmniGraffle's Units; 4 December 2026).
#[test]
fn the_canvas_is_given_units_and_a_scale() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "units-part");
    let said = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .display_scale
            .clone()
    };
    bench.run(Command::InspectorTab(Tab::Canvas));
    bench.run(Command::SetCanvas(CanvasSetting::Scale(
        diagrand_model::Scale::one_to_one(diagrand_model::Unit::Centimetres),
    )));
    assert_eq!(said(&bench).as_deref(), Some("1 cm = 1 cm"));
    bench
        .front_mut()
        .set_as_typed("canvas.scale", "1 in = 1 ft");
    assert_eq!(said(&bench).as_deref(), Some("1 in = 1 ft"));
    // What cannot be a scale is said to be so, and changes nothing.
    bench.front_mut().set_as_typed("canvas.scale", "big");
    assert_eq!(said(&bench).as_deref(), Some("1 in = 1 ft"));
    assert!(
        bench.front().status().contains("1 in = 1 ft"),
        "{}",
        bench.front().status()
    );
    open_only(&mut bench, &["Units"]);
    painted(&mut bench, "inspector-units");
    // One step each.
    bench.run(Command::Undo);
    assert_eq!(said(&bench).as_deref(), Some("1 cm = 1 cm"));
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
        .field_typed(crate::editing::SEARCH, "SAVE".to_owned());
    let narrowed = rows(&mut bench);
    assert!(narrowed.contains(&"save".to_owned()), "{narrowed:?}");
    assert!(!narrowed.contains(&"check".to_owned()), "{narrowed:?}");
    painted(&mut bench, "sidebar-searched");
    // In a group: the group, and in it what holds the words.
    bench
        .front_mut()
        .field_typed(crate::editing::SEARCH, "show error".to_owned());
    let in_group = rows(&mut bench);
    assert!(in_group.contains(&"fail".to_owned()), "{in_group:?}");
    assert!(
        in_group.contains(&"Rectangle: Show error".to_owned()),
        "{in_group:?}"
    );
    assert!(!in_group.contains(&"Circle: !".to_owned()), "{in_group:?}");
    // Given as the field loses the keys, and then emptied: everything
    // again, folded as it was.
    bench.front_mut().field_focus(crate::editing::SEARCH, false);
    assert_eq!(bench.front().search, "show error");
    bench.front_mut().set_as_typed(crate::editing::SEARCH, "");
    assert_eq!(rows(&mut bench), all);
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

/// The Canvas tab lists the ruler guides, each moved by typing or
/// stepping its place and taken away by its button, and adds one each way
/// (Plan/10, the Guides tab; 4 December 2026). Each is one step.
#[test]
fn the_canvas_tab_lists_adds_moves_and_removes_guides() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "guides-part");
    let guides = |bench: &Bench| {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        (
            canvas.vertical_guides.clone(),
            canvas.horizontal_guides.clone(),
        )
    };
    let (vertical, horizontal) = guides(&bench);
    bench.run(Command::InspectorTab(Tab::Canvas));
    bench.run(Command::AddGuide { upright: true });
    bench.run(Command::AddGuide { upright: true });
    bench.run(Command::AddGuide { upright: false });
    let (now_vertical, now_horizontal) = guides(&bench);
    assert_eq!(now_vertical.len(), vertical.len() + 2);
    assert_eq!(now_horizontal.len(), horizontal.len() + 1);
    // The second added a step past the first, not on it.
    let last = now_vertical[now_vertical.len() - 1];
    let before = now_vertical[now_vertical.len() - 2];
    assert!((last - before).abs() >= 1.0, "{now_vertical:?}");
    open_only(&mut bench, &["Guides"]);
    painted(&mut bench, "inspector-guides");
    // Typed, stepped, taken away, and back by undo.
    let first = vertical.len();
    let name = crate::editing::GUIDE_FIELDS[0][first];
    bench.front_mut().set_as_typed(name, "123");
    assert_eq!(guides(&bench).0[first], 123.0);
    bench.run(Command::StepTyped(name, 1.0));
    assert_eq!(guides(&bench).0[first], 124.0);
    bench.front_mut().set_as_typed(name, "far");
    assert_eq!(guides(&bench).0[first], 124.0);
    bench.run(Command::DeleteGuide {
        upright: true,
        index: first,
    });
    assert_eq!(guides(&bench).0.len(), vertical.len() + 1);
    bench.run(Command::Undo);
    assert_eq!(guides(&bench).0[first], 124.0);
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

#[test]
fn words_and_the_height_they_need_are_one_step_to_undo() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "grows");
    let was = where_is(&bench, 3);
    let words = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        let graphic = open.loaded.document.canvases[0].find(3).unwrap();
        properties::find("text").unwrap().read(graphic).unwrap()
    };
    let before = words(&bench);
    let taller = diagrand_model::Rect {
        height: was.height + 40.0,
        ..was
    };
    // While the words are typed the window shows it taller, without its
    // words, and nothing is changed yet.
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::SetText {
            graphic: 3,
            text: String::new(),
            grown: Some(taller),
        })));
    bench.work();
    let shown = bench.front().open.as_ref().unwrap().shown().canvases[0]
        .find(3)
        .unwrap()
        .bounds()
        .unwrap();
    assert_eq!(shown, taller);
    assert_eq!(where_is(&bench, 3), was);
    painted(&mut bench, "window-growing");
    bench.front_mut().pressed(Report::Done(Gesture::SetRich {
        graphic: 3,
        text: diagrand_text::attributed::AttributedText::plain("Save\nthe\nrecord\nnow"),
        grown: Some(taller),
    }));
    bench.work();
    assert_eq!(where_is(&bench, 3), taller);
    assert!(words(&bench).contains("now"));
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 3), was);
    assert_eq!(words(&bench), before);
}

#[test]
fn a_copy_dragged_away_is_made_there_and_selected() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "copy-drag");
    let was = where_is(&bench, 1);
    let count = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .graphics()
            .count()
    };
    let before = count(&bench);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    // While it is dragged the copy follows the pointer; nothing is made.
    let by = Vec2::new(200.0, 0.0);
    bench
        .front_mut()
        .pressed(Report::Trying(Some(Gesture::Copy {
            graphics: vec![1],
            by,
        })));
    let shown = bench.front().open.as_ref().unwrap().shown().canvases[0]
        .graphics()
        .count();
    assert_eq!((shown, count(&bench)), (before + 1, before));
    // Let go, it is made there; the original stays, and the copy is what
    // is selected.
    bench.front_mut().pressed(Report::Done(Gesture::Copy {
        graphics: vec![1],
        by,
    }));
    bench.work();
    assert_eq!(count(&bench), before + 1);
    assert_eq!(where_is(&bench, 1), was);
    let [copy] = bench.front().open.as_ref().unwrap().selection[..] else {
        panic!("the copy is not what is selected");
    };
    assert_ne!(copy, 1);
    let at = where_is(&bench, copy);
    assert_eq!((at.x, at.y), (was.x + 200.0, was.y));
    bench.run(Command::Undo);
    assert_eq!(count(&bench), before);
}

#[test]
fn the_menu_of_the_second_button_does_what_the_menus_do() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "context-menu");
    let front = bench.app.front;
    // The words of the window's labels, and a step that presses the one
    // that says `words`.
    let words = |bench: &mut Bench| {
        let found = Arc::new(std::sync::Mutex::new(Vec::new()));
        let into = found.clone();
        driven(
            bench,
            front,
            vec![Box::new(move |harness| {
                harness.inspect_widgets(|widget| {
                    if let Some(label) = widget.downcast::<xilem::masonry::widgets::Label>() {
                        into.lock().unwrap().push(label.inner().text().to_string());
                    }
                    if let Some(label) = widget.downcast::<diagrand_ui_kit::ElidedLabel>() {
                        into.lock().unwrap().push(label.inner().text().to_owned());
                    }
                });
            })],
        );
        found.lock().unwrap().clone()
    };
    let at = kurbo::Point::new(300.0, 200.0);
    // On the circle #1, chosen.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    bench.front_mut().pressed(Report::Context(at));
    painted(&mut bench, "context-menu");
    let said = words(&mut bench);
    for row in [
        "Cut",
        "Copy",
        "Duplicate",
        "Delete",
        "Bring to Front",
        "Group",
        "Rotate Left 90°",
        "Rotate Right 90°",
    ] {
        assert!(said.iter().any(|said| said == row), "{row} in {said:?}");
    }
    // Delete, chosen from it, deletes; and the menu is gone.
    let count = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .graphics()
            .count()
    };
    let before = count(&bench);
    driven(
        &mut bench,
        front,
        vec![Box::new(|harness| {
            let mut found = None;
            harness.inspect_widgets(|widget| {
                let label = widget.downcast::<diagrand_ui_kit::ElidedLabel>();
                if label.is_some_and(|label| label.inner().text() == "Delete") {
                    found = Some(widget.ctx().bounding_box().center());
                }
            });
            let at = found.expect("a row says Delete");
            harness.mouse_move(at);
            harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
            harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
        })],
    );
    bench.work();
    assert!(count(&bench) < before, "nothing was deleted");
    assert!(bench.front().context_menu.is_none());
    bench.run(Command::Undo);

    // Escape closes it; so does a press anywhere else.
    bench.front_mut().pressed(Report::Context(at));
    let escape = TextEvent::Keyboard(KeyboardEvent {
        state: KeyState::Down,
        key: Key::Named(NamedKey::Escape),
        ..KeyboardEvent::default()
    });
    told(&mut bench, front, escape);
    assert!(bench.front().context_menu.is_none());
    bench.front_mut().pressed(Report::Context(at));
    bench.run(Command::ContextMenu {
        inside: Some(false),
    });
    assert!(bench.front().context_menu.is_none());

    // Turned, each shape turns from where it is, kept from 0 to 360; one
    // step to undo.
    let turn = |bench: &Bench, id: i64| read_property(bench, id, "rotation");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    bench.run(Command::Set("rotation", Setting::To("45")));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    bench.run(Command::Turn(-90.0));
    assert_eq!(
        (turn(&bench, 1), turn(&bench, 2)),
        ("315".to_owned(), "270".to_owned())
    );
    bench.run(Command::Undo);
    assert_eq!(
        (turn(&bench, 1), turn(&bench, 2)),
        ("45".to_owned(), "0".to_owned())
    );
    // With only a line chosen, there is nothing to turn, and the menu
    // does not offer it.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![5])));
    bench.front_mut().pressed(Report::Context(at));
    let said = words(&mut bench);
    assert!(
        !said.iter().any(|said| said.starts_with("Rotate")),
        "{said:?}"
    );
    bench.run(Command::ContextMenu { inside: None });

    // On nothing, it offers what is done to the canvas.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(Vec::new())));
    bench.front_mut().pressed(Report::Context(at));
    let said = words(&mut bench);
    assert!(said.iter().any(|said| said == "Select All"), "{said:?}");
    assert!(!said.iter().any(|said| said == "Delete"), "{said:?}");
}

#[test]
fn a_style_of_the_brand_is_given_to_what_is_selected() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "brand-style");
    let front = bench.app.front;
    // The diamond and a line: the Default brand's two styles, each for
    // one of them, both offered.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2, 5])));
    assert!(enabled(&bench, Command::ApplyBrandStyle(0)));
    assert!(enabled(&bench, Command::ApplyBrandStyle(1)));
    // In the inspector, a list of them that does something.
    let found = Arc::new(std::sync::Mutex::new(None));
    let into = found.clone();
    driven(
        &mut bench,
        front,
        vec![Box::new(move |harness| {
            harness.inspect_widgets(|widget| {
                if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>()
                    && button.inner().label() == Some("brand.style")
                {
                    let words: Vec<String> = button
                        .inner()
                        .choices()
                        .iter()
                        .filter_map(|choice| choice.label().map(str::to_owned))
                        .collect();
                    *into.lock().unwrap() = Some((words, button.inner().chosen()));
                }
            });
        })],
    );
    assert_eq!(
        found.lock().unwrap().clone(),
        Some((
            vec!["Standard Shape".to_owned(), "Standard Line".to_owned()],
            None
        ))
    );
    painted(&mut bench, "brand-style");

    // The style for shapes is given to the diamond alone, in one step.
    bench.run(Command::ApplyBrandStyle(0));
    let read = |bench: &Bench, id, name| read_property(bench, id, name);
    assert_eq!(read(&bench, 2, "shape"), "Rectangle");
    assert_eq!(read(&bench, 2, "stroke.width"), "2");
    assert_eq!(read(&bench, 2, "stroke.color"), "#666666");
    assert_eq!(read(&bench, 2, "stroke.corner"), "4");
    assert_eq!(read(&bench, 2, "shadow"), "no");
    assert_eq!(read(&bench, 5, "stroke.width"), "1", "the line is left");
    bench.run(Command::ApplyBrandStyle(1));
    assert_eq!(read(&bench, 5, "stroke.width"), "2");
    bench.run(Command::Undo);
    assert_eq!(read(&bench, 5, "stroke.width"), "1");
    assert_eq!(read(&bench, 2, "stroke.width"), "2");
    bench.run(Command::Undo);
    assert_eq!(read(&bench, 2, "shape"), "Diamond");
    assert_eq!(read(&bench, 2, "stroke.width"), "1");

    // With only a line chosen, the style for shapes gives nothing and is
    // not offered; nor is either with nothing chosen.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![5])));
    assert!(!enabled(&bench, Command::ApplyBrandStyle(0)));
    assert!(enabled(&bench, Command::ApplyBrandStyle(1)));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(Vec::new())));
    assert!(!enabled(&bench, Command::ApplyBrandStyle(1)));
}

#[test]
fn what_is_selected_can_be_exported_alone() {
    let mut bench = Bench::new();
    bench.open("features/flow.graffle");
    // The circle "Start" and the diamond "Valid?", and the line between.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2, 5])));
    bench.run(Command::Export);
    bench.work();
    bench.run(Command::Exporting(ExportDo::As(Format::Svg)));
    bench.run(Command::Exporting(ExportDo::Selection));
    bench.work();
    let sheet = bench.front().exporting.as_ref().unwrap();
    assert!(sheet.how.selected && !sheet.how.whole);
    // The picture is as large as what is selected, not the canvas.
    let (width, height) = sheet.preview.as_ref().expect("a preview").points;
    assert!(width < 300.0 && height < 300.0, "{width} by {height}");
    // Written, it has the words of what was selected and none of the rest.
    let to =
        std::env::temp_dir().join(format!("diagrand-app-selection-{}.svg", std::process::id()));
    bench.heard(Reply::Chosen(Purpose::Export, Some(to.clone())));
    bench.work();
    let written = std::fs::read_to_string(&to).unwrap();
    let _ = std::fs::remove_file(&to);
    assert!(written.contains("Start") && written.contains("Valid?"));
    assert!(!written.contains("Save record") && !written.contains("Show error"));
    // The document itself is as it was.
    let open = bench.front().open.as_ref().unwrap();
    assert!(open.loaded.document.canvases[0].find(3).is_some());

    // With nothing selected, the sheet does not offer it.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(Vec::new())));
    bench.run(Command::Export);
    let said = Arc::new(std::sync::Mutex::new(Vec::new()));
    let into = said.clone();
    let front = bench.app.front;
    driven(
        &mut bench,
        front,
        vec![Box::new(move |harness| {
            *into.lock().unwrap() = pop_up_choices(harness, "Current Canvas");
        })],
    );
    assert!(
        !said
            .lock()
            .unwrap()
            .iter()
            .any(|choice| choice == "Selection")
    );
}

/// The words of every choice of the pop-up list whose chosen choice says
/// `showing`.
fn pop_up_choices(harness: &mut Shown, showing: &str) -> Vec<String> {
    let mut found = Vec::new();
    harness.inspect_widgets(|widget| {
        if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>() {
            let words: Vec<String> = button
                .inner()
                .choices()
                .iter()
                .filter_map(|choice| choice.label().map(str::to_owned))
                .collect();
            let chosen = button
                .inner()
                .chosen()
                .and_then(|at| words.get(at).cloned());
            if chosen.as_deref() == Some(showing) {
                found = words;
            }
        }
    });
    found
}

#[test]
fn the_arrange_menu_flips_locks_and_puts_things_on_the_grid() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "arrange-more");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    // Each flip turns it over, and back.
    bench.run(Command::Flip(Axis::Across));
    bench.work();
    assert_eq!(read_property(&bench, 3, "flip.horizontal"), "yes");
    assert_eq!(read_property(&bench, 3, "flip.vertical"), "no");
    bench.run(Command::Flip(Axis::Down));
    bench.run(Command::Flip(Axis::Across));
    bench.work();
    assert_eq!(read_property(&bench, 3, "flip.horizontal"), "no");
    assert_eq!(read_property(&bench, 3, "flip.vertical"), "yes");

    // Locked, and then unlocked; it stays selected, so that it can be.
    // Each is offered only where it would do something.
    assert!(enabled(&bench, Command::Lock(true)));
    assert!(!enabled(&bench, Command::Lock(false)));
    bench.run(Command::Lock(true));
    bench.work();
    assert_eq!(read_property(&bench, 3, "locked"), "yes");
    assert!(enabled(&bench, Command::Lock(false)));
    assert!(!enabled(&bench, Command::Lock(true)));
    bench.run(Command::Lock(false));
    bench.work();
    assert_eq!(read_property(&bench, 3, "locked"), "no");

    // Align to Grid puts its corner on the grid.
    bench.front_mut().set_as_typed("grid.spacing", "25");
    assert!(enabled(&bench, Command::AlignToGrid));
    bench.run(Command::AlignToGrid);
    bench.work();
    let now = where_is(&bench, 3);
    assert_eq!((now.x % 25.0, now.y % 25.0), (0.0, 0.0), "{now:?}");
}

#[test]
fn a_turned_shape_is_resized_in_its_own_frame() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "turned-handles");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    bench.run(Command::Turn(90.0));
    bench.work();
    painted(&mut bench, "turned-handles");
    // Given a new size by a handle, it keeps its turn.
    let was = where_is(&bench, 3);
    let wider = diagrand_model::Rect {
        width: was.width + 20.0,
        x: was.x - 10.0,
        ..was
    };
    bench.front_mut().pressed(Report::Done(Gesture::Resize {
        graphic: 3,
        bounds: wider,
    }));
    bench.work();
    assert_eq!(where_is(&bench, 3), wider);
    assert_eq!(read_property(&bench, 3, "rotation"), "90");
}

#[test]
fn the_turn_is_set_by_its_slider_and_shown_from_0_to_360() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "turn-slider");
    let shown = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        let graphic = open.shown().canvases[0].find(3).unwrap();
        properties::find("rotation").unwrap().read(graphic).unwrap()
    };
    let edited = |bench: &Bench| bench.front().open.as_ref().unwrap().edited();
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    // Dragged to a quarter turn left of the middle: tried, as 270.
    bench.front_mut().set_turn(-90.0, false);
    assert_eq!(shown(&bench), "270");
    assert!(!edited(&bench));
    // Let go: given, in one step.
    bench.front_mut().set_turn(-90.0, true);
    bench.work();
    assert_eq!(read_property(&bench, 3, "rotation"), "270");
    open_only(&mut bench, &["Geometry"]);
    painted(&mut bench, "inspector-turn");
    bench.run(Command::Undo);
    assert_eq!(read_property(&bench, 3, "rotation"), "0");
}

/// What the Brand Style pop-up of the window in front shows: its
/// choices, the one in force, and what it says with none.
fn brand_style_shown(bench: &mut Bench) -> (Vec<String>, Option<usize>, String) {
    let front = bench.app.front;
    let found = Arc::new(std::sync::Mutex::new(None));
    let into = found.clone();
    driven(
        bench,
        front,
        vec![Box::new(move |harness| {
            harness.inspect_widgets(|widget| {
                if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>()
                    && button.inner().label() == Some("brand.style")
                {
                    let words = button
                        .inner()
                        .choices()
                        .iter()
                        .filter_map(|choice| choice.label().map(str::to_owned))
                        .collect();
                    *into.lock().unwrap() = Some((
                        words,
                        button.inner().chosen(),
                        button.inner().none().to_owned(),
                    ));
                }
            });
        })],
    );
    let shown = found.lock().unwrap().clone();
    shown.expect("no Brand Style pop-up")
}

/// The Brand Style pop-up shows the style what is selected has: the
/// first in the brand's order where it has several, Mixed where what is
/// selected differs, Apply Style… where it has none (the owner's design
/// and words, 4 December 2026).
#[test]
fn the_brand_style_pop_up_shows_the_style_of_what_is_selected() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "brand-style-shown");
    let select = |bench: &mut Bench, ids: Vec<i64>| {
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(ids)));
    };
    select(&mut bench, vec![2]);
    let (choices, chosen, none) = brand_style_shown(&mut bench);
    assert_eq!(choices, ["Standard Shape"]);
    assert_eq!((chosen, none.as_str()), (None, "Apply Style…"));

    bench.run(Command::ApplyBrandStyle(0));
    let (_, chosen, _) = brand_style_shown(&mut bench);
    assert_eq!(chosen, Some(0), "it has it now");

    // Another shape, which has none, shows none.
    select(&mut bench, vec![3]);
    let (_, chosen, none) = brand_style_shown(&mut bench);
    assert_eq!((chosen, none.as_str()), (None, "Apply Style…"));
    // The two together differ.
    select(&mut bench, vec![2, 3]);
    let (_, chosen, none) = brand_style_shown(&mut bench);
    assert_eq!((chosen, none.as_str()), (None, "Mixed"));
    // Changed in what the style says, it has it no longer.
    select(&mut bench, vec![2]);
    bench.run(Command::Set("stroke.width", Setting::To("5")));
    let (_, chosen, _) = brand_style_shown(&mut bench);
    assert_eq!(chosen, None);
}

/// A pop-up shows what its view says, not what was last chosen in it:
/// a choice the window did not take is put back when the view is built
/// again, though the view says what it said before.
#[test]
fn a_pop_up_shows_what_the_window_says_not_what_was_chosen_in_it() {
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::core::View as _;
    use xilem::masonry::core::Widget as _;
    use xilem::masonry::properties::Dimensions;
    use xilem::masonry::widgets::Passthrough;

    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "pop-up-put-back");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    let runtime = Arc::new(xilem::tokio::runtime::Runtime::new().unwrap());
    let mut ctx = xilem::ViewCtx::new(Arc::new(Nowhere), runtime);
    let contents = view(bench.app.menus, bench.front());
    let (pod, mut state) = contents.build(&mut ctx, &mut bench.app);
    bench.rehire();
    let mut harness = TestHarness::create_with(
        theme::properties(),
        Passthrough::new(pod.new_widget)
            .prepare()
            .with_props(Dimensions::MAX),
        TestHarnessParams::default().with_size((900, 600)),
    );
    let find = |harness: &mut Shown| {
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>()
                && button.inner().label() == Some("brand.style")
            {
                found = Some((widget.id(), button.inner().chosen()));
            }
        });
        found.expect("no Brand Style pop-up")
    };
    let (id, chosen) = find(&mut harness);
    assert_eq!(chosen, None);
    // Chosen in the widget, as a press on a row chooses, and not taken.
    harness.edit_widget_with_id(id, |mut widget| {
        let mut button = widget.downcast::<diagrand_ui_kit::PopupButton>();
        let choices = button.widget.choices().to_vec();
        diagrand_ui_kit::PopupButton::set(&mut button, choices, Some(0));
    });
    assert_eq!(find(&mut harness).1, Some(0));
    let again = view(bench.app.menus, bench.front());
    harness.edit_root_widget(|mut root| {
        let mut inside = Passthrough::child_mut(&mut root);
        again.rebuild(
            &contents,
            &mut state,
            &mut ctx,
            inside.downcast(),
            &mut bench.app,
        );
    });
    assert_eq!(find(&mut harness).1, None);
}

/// Each brand style in the pop-up has a picture of what its tool draws in
/// it (the owner's wish to try them, 4 December 2026). With
/// `DIAGRAND_APP_DUMP`, the list is painted open, in Light and in Dark.
#[test]
fn the_brand_styles_are_offered_with_pictures() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "brand-style-pictures");
    // A shape and a line: both their styles are offered.
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2, 5])));
    for (brand, picture) in [(0, "brand-styles-light.png"), (1, "brand-styles-dark.png")] {
        bench.run(Command::Brand(BrandDo::Choose(brand)));
        let front = bench.app.front;
        let found = Arc::new(std::sync::Mutex::new(None));
        let into = found.clone();
        driven(
            &mut bench,
            front,
            vec![Box::new(move |harness| {
                let mut at = None;
                harness.inspect_widgets(|widget| {
                    if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>()
                        && button.inner().label() == Some("brand.style")
                    {
                        let pictured = button
                            .inner()
                            .choices()
                            .iter()
                            .map(|choice| {
                                matches!(
                                    choice,
                                    diagrand_ui_kit::Choice::Item {
                                        picture: Some(_),
                                        ..
                                    }
                                )
                            })
                            .collect::<Vec<_>>();
                        *into.lock().unwrap() = Some(pictured);
                        at = Some(widget.ctx().bounding_box().center());
                    }
                });
                let at = at.expect("no Brand Style pop-up");
                harness.mouse_move(at);
                harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
                harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
                if let Ok(directory) = std::env::var("DIAGRAND_APP_DUMP") {
                    let _ = harness
                        .render()
                        .save(std::path::Path::new(&directory).join(picture));
                }
            })],
        );
        let pictured = found.lock().unwrap().clone();
        assert_eq!(pictured, Some(vec![true, true]), "{picture}");
    }
}

/// Words marked as an equation are drawn as one, from the inspector's tick
/// as from the command line; typed over, their box is the size of what is
/// drawn and not of the LaTeX the editor measured (Plan/20, section 6).
#[test]
fn words_marked_as_an_equation_are_drawn_and_sized_as_one() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "equation");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![11])));
    bench.run(Command::Set(
        "text",
        Setting::To(r"$\frac{a+b}{2} \ge \sqrt{ab}$"),
    ));
    bench.run(Command::Set("text.wrap", Setting::To("no")));
    bench.run(Command::Set("equation", Setting::To("yes")));
    bench.work();
    assert_eq!(read_property(&bench, 11, "equation"), "yes");

    // Typed over, with the size the editor measured for the LaTeX: the
    // engine sizes the box by the equation instead, where it fits its
    // words.
    let measured = diagrand_model::Rect::new(560.0, 40.0, 400.0, 30.0);
    bench.front_mut().pressed(Report::Done(Gesture::SetRich {
        graphic: 11,
        text: diagrand_text::attributed::AttributedText::plain(r"$\frac{a}{b}$"),
        grown: Some(measured),
    }));
    bench.work();
    let bounds = where_is(&bench, 11);
    assert_eq!((bounds.x, bounds.y), (560.0, 40.0));
    let fits = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .find(11)
        .and_then(diagrand_model::Graphic::as_shape)
        .map(|shape| shape.text_fit.clone());
    if fits == Some(diagrand_model::TextFit::ResizeBoth) {
        assert!(bounds.width < 100.0 && bounds.height > 30.0, "{bounds:?}");
    } else {
        assert_ne!(bounds, measured, "the editor's measure is not taken");
    }
    painted(&mut bench, "equation");
    open_only(&mut bench, &["Font"]);
    painted(&mut bench, "equation-font");
    // Unmarked, it is words again, and one undo marks it again.
    bench.run(Command::Set("equation", Setting::To("no")));
    assert_eq!(read_property(&bench, 11, "equation"), "no");
    bench.run(Command::Undo);
    assert_eq!(read_property(&bench, 11, "equation"), "yes");
}

/// An equation is edited in a panel beside it: what is typed is tried on
/// the drawing at once, and kept as one step when the panel closes, or
/// put back (Plan/20, section 6).
#[test]
fn an_equation_is_edited_in_its_panel_and_tried_as_it_is_typed() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "equation-panel");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![11])));
    bench.run(Command::Set("text", Setting::To("$E = mc^2$")));
    bench.run(Command::Set("equation", Setting::To("yes")));
    bench.work();
    let front = bench.app.front;
    let held = |bench: &Bench| read_property(bench, 11, "text");
    let shown = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        let shape = open.shown().canvases[0]
            .find(11)
            .unwrap()
            .as_shape()
            .unwrap()
            .clone();
        diagrand_text::rtf::read_attributed(shape.text.rtf.as_deref().unwrap())
            .attributed
            .text
    };
    // Where the shape is in a window of the tests' size.
    let place = xilem::masonry::kurbo::Rect::new(475.0, 130.0, 610.0, 160.0);
    bench.run(Command::EquationPanel(EquationDo::Open(11, place)));
    assert_eq!(
        bench
            .front()
            .equation_panel
            .as_ref()
            .map(|panel| panel.latex.clone()),
        Some("$E = mc^2$".to_owned())
    );
    // Escape and Tab are the panel's while it is open.
    let keys = bench
        .front()
        .keys(MenuStyle::InWindow, &bench.front().menus());
    for what in [EquationDo::Cancel, EquationDo::Done] {
        assert!(
            keys.iter()
                .any(|key| key.command == Command::EquationPanel(what)),
            "{what:?}"
        );
    }

    // Typed into its field: tried on the drawing, not given.
    driven(
        &mut bench,
        front,
        vec![
            press_field(crate::editing::EQUATION_FIELD),
            Box::new(|harness| {
                harness.keyboard_type_chars(" + 1");
            }),
        ],
    );
    bench.work();
    assert_eq!(shown(&bench), "$E = mc^2$ + 1");
    assert_eq!(
        held(&bench),
        "$E = mc^2$",
        "nothing is given until it closes"
    );
    assert!(bench.front().is_typing(), "the field has the keys");

    // LaTeX that cannot be read: the panel says so.
    bench.front_mut().equation_typed(r"\frac{1}{".to_owned());
    bench.work();
    painted(&mut bench, "equation-panel-wrong");
    bench
        .front_mut()
        .equation_typed(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}".to_owned());
    bench.work();
    painted(&mut bench, "equation-panel");

    // Done keeps it, in one step; the panel closes and the keys are the
    // commands' again.
    bench.run(Command::EquationPanel(EquationDo::Done));
    bench.work();
    assert!(bench.front().equation_panel.is_none());
    assert!(!bench.front().is_typing());
    assert_eq!(held(&bench), r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}");
    bench.run(Command::Undo);
    assert_eq!(held(&bench), "$E = mc^2$");

    // Cancel puts it back as it was.
    bench.run(Command::EquationPanel(EquationDo::Open(11, place)));
    bench.front_mut().equation_typed("y".to_owned());
    bench.work();
    assert_eq!(shown(&bench), "y");
    bench.run(Command::EquationPanel(EquationDo::Cancel));
    bench.work();
    assert_eq!(
        (shown(&bench), held(&bench)),
        ("$E = mc^2$".to_owned(), "$E = mc^2$".to_owned())
    );
}

/// Ticking Equation for one shape opens the panel its equation is edited
/// in, beside the tick (the owner's wish, 4 December 2026); unticking does
/// not.
#[test]
fn ticking_equation_opens_its_panel() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "equation-tick");
    let front = bench.app.front;
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    open_only(&mut bench, &["Font"]);
    // The tick of the Equation row, pressed and let go: the lowest, with
    // only the Font part open (the Shadow part's is beside its title).
    let press_tick = || -> Step {
        Box::new(|harness| {
            let mut lowest: Option<kurbo::Point> = None;
            harness.inspect_widgets(|widget| {
                if widget
                    .downcast::<xilem::masonry::widgets::Checkbox>()
                    .is_some()
                {
                    let middle = widget.ctx().bounding_box().center();
                    if lowest.is_none_or(|was| middle.y > was.y) {
                        lowest = Some(kurbo::Point::new(middle.x, middle.y));
                    }
                }
            });
            let at = lowest.expect("the Equation tick");
            harness.mouse_move((at.x, at.y));
            harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
            harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
        })
    };
    driven(&mut bench, front, vec![press_tick()]);
    bench.work();
    assert_eq!(read_property(&bench, 3, "equation"), "yes");
    let panel = bench
        .front()
        .equation_panel
        .clone()
        .expect("the panel is open");
    assert_eq!(panel.graphic, 3);
    assert_eq!(panel.latex, "Save record");
    // Beside the tick, in the inspector.
    assert!(panel.place.x0 > 600.0, "{:?}", panel.place);
    painted(&mut bench, "equation-tick");

    // A press anywhere else closes the panel, as the color panel's does,
    // and what is under it hears nothing of that press; the next unticks,
    // and opens nothing.
    driven(&mut bench, front, vec![press_tick()]);
    bench.work();
    assert!(bench.front().equation_panel.is_none());
    assert_eq!(read_property(&bench, 3, "equation"), "yes");
    driven(&mut bench, front, vec![press_tick()]);
    bench.work();
    assert_eq!(read_property(&bench, 3, "equation"), "no");
    assert!(bench.front().equation_panel.is_none());
}

/// A line selected shows OmniGraffle's three connection ticks in the
/// Properties tab, each saying yes or no as the line does, and a tick
/// pressed sets its property (4 December 2026).
#[test]
fn a_line_shows_what_may_connect_in_the_properties_tab() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "line-connections");
    let front = bench.app.front;
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![5])));
    bench.run(Command::InspectorTab(Tab::Properties));
    bench.run(Command::Set("line.labels", Setting::To("no")));
    // Each tick by its words: where it is, and whether it is ticked.
    let ticks = Arc::new(std::sync::Mutex::new(Vec::new()));
    let into = ticks.clone();
    driven(
        &mut bench,
        front,
        vec![Box::new(move |harness| {
            let mut words = Vec::new();
            harness.inspect_widgets(|widget| {
                if let Some(label) = widget.downcast::<xilem::masonry::widgets::Label>() {
                    let text = label.inner().text().to_string();
                    if text.starts_with("Allow ") {
                        words.push((text, widget.ctx().bounding_box().center().y));
                    }
                }
            });
            // (Masonry's checkbox does not say whether it is ticked: what
            // it stands for is read from the line, below.)
            let mut boxes = Vec::new();
            harness.inspect_widgets(|widget| {
                if widget
                    .downcast::<xilem::masonry::widgets::Checkbox>()
                    .is_some()
                {
                    boxes.push(widget.ctx().bounding_box().center());
                }
            });
            let mut found = Vec::new();
            for (text, y) in words {
                let at = *boxes
                    .iter()
                    .find(|at| (at.y - y).abs() < 8.0)
                    .expect("a tick beside the words");
                found.push((text, at));
            }
            *into.lock().unwrap() = found;
        })],
    );
    let found = ticks.lock().unwrap().clone();
    let said: Vec<&str> = found.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(
        said,
        [
            "Allow connections from lines",
            "Allow connections to other objects",
            "Allow shapes to become labels",
        ]
    );
    let read = |bench: &Bench, name| read_property(bench, 5, name);
    assert_eq!(
        (
            read(&bench, "connections"),
            read(&bench, "line.connects"),
            read(&bench, "line.labels")
        ),
        ("yes".to_owned(), "yes".to_owned(), "no".to_owned())
    );
    painted(&mut bench, "line-connections");

    // Pressed, the second says no.
    let at = found[1].1;
    driven(
        &mut bench,
        front,
        vec![Box::new(move |harness| {
            harness.mouse_move((at.x, at.y));
            harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
            harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
        })],
    );
    assert_eq!(read_property(&bench, 5, "line.connects"), "no");
}

/// The parts of OmniGraffle's inspector that were missing (4 December
/// 2026): a stroke's cap and join, a shape turned over, the room kept round
/// its words, and in the Properties tab its name and whether it is locked.
#[test]
fn the_inspector_sets_cap_join_flips_padding_name_and_lock() {
    use xilem::masonry::core::TextEvent;
    use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "inspector-more");
    let front = bench.app.front;
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    let read = |bench: &Bench, name| read_property(bench, 3, name);

    // The stroke's cap and join, from their pop-ups.
    open_only(&mut bench, &["Stroke", "Text Position", "Geometry"]);
    painted(&mut bench, "inspector-stroke-geometry");
    let shown = |bench: &mut Bench, name: &'static str| {
        let found = Arc::new(std::sync::Mutex::new(None));
        let into = found.clone();
        driven(
            bench,
            front,
            vec![Box::new(move |harness| {
                *into.lock().unwrap() = Some(pop_up(harness, name).0);
            })],
        );
        let chosen = *found.lock().unwrap();
        chosen.expect("found")
    };
    // Round, as OmniGraffle draws a stroke that says nothing.
    assert_eq!(read(&bench, "stroke.cap"), "round");
    assert_eq!(shown(&mut bench, "stroke.cap"), Some(1));
    bench.run(Command::Set("stroke.cap", Setting::To("butt")));
    assert_eq!(shown(&mut bench, "stroke.cap"), Some(0));
    bench.run(Command::Set("stroke.cap", Setting::To("round")));
    bench.run(Command::Set("stroke.join", Setting::To("bevel")));
    assert_eq!(shown(&mut bench, "stroke.cap"), Some(1));
    assert_eq!(shown(&mut bench, "stroke.join"), Some(2));
    assert_eq!(
        (read(&bench, "stroke.cap"), read(&bench, "stroke.join")),
        ("round".to_owned(), "bevel".to_owned())
    );

    open_only(&mut bench, &["Text Position", "Geometry"]);
    painted(&mut bench, "inspector-position-geometry");
    open_only(&mut bench, &["Geometry"]);
    painted(&mut bench, "inspector-geometry-flips");
    // Turned over, and back: one step each.
    bench.run(Command::Set("flip.horizontal", Setting::To("yes")));
    assert_eq!(read(&bench, "flip.horizontal"), "yes");
    bench.run(Command::Undo);
    assert_eq!(read(&bench, "flip.horizontal"), "no");

    // The room round its words.
    bench.run(Command::Set("text.padding.x", Setting::To("12")));
    assert_eq!(read(&bench, "text.padding.x"), "12");

    // Its name, typed into its field in the Properties tab.
    bench.run(Command::InspectorTab(Tab::Properties));
    open_only(&mut bench, &["Connections", "Object Data"]);
    painted(&mut bench, "inspector-object-data");
    let return_key = TextEvent::Keyboard(KeyboardEvent {
        state: KeyState::Down,
        key: Key::Named(NamedKey::Enter),
        ..KeyboardEvent::default()
    });
    driven(
        &mut bench,
        front,
        vec![
            press_field("name"),
            Box::new(|harness| harness.keyboard_type_chars("d")),
            Box::new(move |harness| {
                harness.process_text_event(return_key);
            }),
        ],
    );
    let name = read(&bench, "name");
    assert!(name.starts_with("save") && name.contains('d'), "{name}");

    // A note of two lines: Return begins the second, and it is kept when
    // the keys go to another field, in one step.
    let return_key = TextEvent::Keyboard(KeyboardEvent {
        state: KeyState::Down,
        key: Key::Named(NamedKey::Enter),
        ..KeyboardEvent::default()
    });
    driven(
        &mut bench,
        front,
        vec![
            press_field("note"),
            Box::new(|harness| harness.keyboard_type_chars("first")),
            Box::new(move |harness| {
                harness.process_text_event(return_key);
            }),
            Box::new(|harness| harness.keyboard_type_chars("second")),
            press_field("name"),
        ],
    );
    assert_eq!(read(&bench, "note"), "first\nsecond");
    painted(&mut bench, "inspector-object-note");
    bench.run(Command::Undo);
    assert_eq!(read(&bench, "note"), "");

    // Locked, and unlocked again from the same tick.
    bench.run(Command::Set("locked", Setting::To("yes")));
    assert_eq!(read(&bench, "locked"), "yes");
    bench.run(Command::Set("locked", Setting::To("no")));
    assert_eq!(read(&bench, "locked"), "no");
}

/// A picture chosen for the shape selected fills it, read away from the
/// window; the Image part says how it fits, and Remove takes it away, each
/// one step (4 December 2026). The dialog is answered as it would answer.
#[test]
fn a_picture_chosen_fills_the_shape_selected() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "picture");
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));
    let has_picture = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .find(3)
            .and_then(diagrand_model::Graphic::as_shape)
            .and_then(|shape| shape.image)
            .is_some()
    };
    let earth = Path::new(env!("CARGO_MANIFEST_DIR")).join("../diagrand-engine/assets/earth.jpg");
    bench.heard(Reply::Chosen(Purpose::Picture, Some(earth)));
    bench.work();
    assert!(has_picture(&bench));
    assert_eq!(read_property(&bench, 3, "image.sizing"), "stretched");
    bench.run(Command::Set("image.sizing", Setting::To("natural")));
    bench.run(Command::Set("image.scale", Setting::To("0.3")));
    bench.run(Command::Set("image.offset.x", Setting::To("-0.5")));
    bench.work();
    assert_eq!(read_property(&bench, 3, "image.offset.x"), "-0.5");
    assert_eq!(read_property(&bench, 3, "image.offset.y"), "0");
    open_only(&mut bench, &["Image"]);
    painted(&mut bench, "inspector-image");
    // A shadow falls behind its layer unless it is told to fall behind
    // the object alone.
    assert_eq!(read_property(&bench, 3, "shadow.behind"), "layer");
    bench.run(Command::Set("shadow", Setting::To("yes")));
    bench.run(Command::Set("shadow.behind", Setting::To("object")));
    assert_eq!(read_property(&bench, 3, "shadow.behind"), "object");
    open_only(&mut bench, &["Shadow"]);
    painted(&mut bench, "inspector-shadow");

    // Taken away, and back by undo.
    bench.run(Command::Picture(PictureDo::Remove));
    assert!(!has_picture(&bench));
    bench.run(Command::Undo);
    assert!(has_picture(&bench));

    // Natural Size, offered only where a shape selected has a picture,
    // makes #3 the picture's own size, 330 points square, about its middle,
    // in one step; Make Same Size, with #2, makes both as large as #3.
    assert!(enabled(&bench, Command::NaturalSize));
    let middle = where_is(&bench, 3).center();
    bench.run(Command::NaturalSize);
    bench.work();
    let natural = where_is(&bench, 3);
    assert_eq!((natural.width, natural.height), (330.0, 330.0));
    assert_eq!(natural.center(), middle);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2, 3])));
    bench.run(Command::SameSizeBoth);
    let made = where_is(&bench, 2);
    assert_eq!((made.width, made.height), (330.0, 330.0));
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 3).center(), middle);
    assert!(where_is(&bench, 3).width < 330.0);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![2])));
    assert!(!enabled(&bench, Command::NaturalSize));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![3])));

    // A file that is no picture is said to be so, and changes nothing.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    bench.heard(Reply::Chosen(Purpose::Picture, Some(manifest)));
    bench.work();
    let said = bench.front().status();
    assert!(said.contains("not a PNG"), "{said}");
}

/// The Line part has each arrowhead's size under it and a Reverse button,
/// as OmniGraffle's has (4 December 2026): pressed, the line runs the other
/// way, in one step.
#[test]
fn a_line_is_reversed_and_its_arrowheads_sized_from_the_line_part() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "reverse");
    let front = bench.app.front;
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![6])));
    open_only(&mut bench, &["Line"]);
    painted(&mut bench, "inspector-line");
    let tail = |bench: &Bench| {
        bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0]
            .find(6)
            .and_then(diagrand_model::Graphic::as_line)
            .and_then(|line| line.tail.as_ref().map(|connection| connection.target))
    };
    assert_eq!(tail(&bench), Some(2));
    // The button pressed by its words, as a person would.
    let press_reverse: Step = Box::new(|harness| {
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(label) = widget.downcast::<xilem::masonry::widgets::Label>()
                && label.inner().text().as_ref() == "Reverse"
            {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        let at = found.expect("a button that says Reverse");
        harness.mouse_move(at);
        harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
        harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
    });
    driven(&mut bench, front, vec![press_reverse]);
    assert_eq!(tail(&bench), Some(3), "it runs from Save to Valid? now");
    bench.run(Command::Undo);
    assert_eq!(tail(&bench), Some(2));
    bench.run(Command::Set("head.scale", Setting::To("2")));
    assert_eq!(read_property(&bench, 6, "head.scale"), "2");
}

/// The Font part sets the space between letters and between lines, every
/// other style of the words kept (4 December 2026).
#[test]
fn the_font_part_sets_the_space_between_letters_and_lines() {
    let mut bench = Bench::new();
    bench.open_copy("features/styled.graffle", "spacing");
    let id = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .graphics()
        .find(|graphic| {
            graphic
                .as_shape()
                .and_then(|shape| shape.text.rtf.as_deref())
                .is_some_and(|rtf| {
                    diagrand_text::rtf::read_attributed(rtf)
                        .attributed
                        .runs
                        .len()
                        > 1
                })
        })
        .map(|graphic| graphic.id)
        .expect("words of several styles");
    let styles = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        let shape = open.loaded.document.canvases[0]
            .find(id)
            .unwrap()
            .as_shape()
            .unwrap()
            .clone();
        diagrand_text::rtf::read_attributed(shape.text.rtf.as_deref().unwrap())
            .attributed
            .runs
            .len()
    };
    let before = styles(&bench);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![id])));
    open_only(&mut bench, &["Font"]);
    bench.run(Command::Set("font.kerning", Setting::To("2")));
    bench.run(Command::Set("text.leading", Setting::To("6")));
    bench.work();
    painted(&mut bench, "inspector-font-spacing");
    assert_eq!(read_property(&bench, id, "font.kerning"), "2");
    assert_eq!(read_property(&bench, id, "text.leading"), "6");
    assert_eq!(styles(&bench), before, "its other styles kept");
}

#[test]
fn what_went_wrong_is_said_after_error_in_the_band() {
    assert_eq!(
        crate::view::as_error("spacing evenly takes three or more"),
        "Error: spacing evenly takes three or more"
    );
}

/// The Alignment part's buttons are dimmed where they would not work (the
/// owner's wish, 4 December 2026): lining up with the first selected
/// wants two things, spacing out three, and lining up with the canvas one
/// shape on a canvas with edges.
#[test]
fn alignment_buttons_that_would_not_work_are_dimmed() {
    fn dimmed(bench: &mut Bench, words: &'static str) -> bool {
        bench.work();
        let id = bench.app.front;
        let found = std::sync::Arc::new(std::sync::Mutex::new(None));
        let into = found.clone();
        driven(
            bench,
            id,
            vec![Box::new(move |harness| {
                harness.inspect_widgets(|widget| {
                    let label = widget.downcast::<xilem::masonry::widgets::Label>();
                    if label.is_some_and(|label| label.inner().text().as_ref() == words) {
                        *into.lock().unwrap() = Some(widget.ctx().is_disabled());
                    }
                });
            })],
        );
        let shown = *found.lock().unwrap();
        shown.unwrap_or_else(|| panic!("no button {words:?}"))
    }
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "alignment-dimmed");
    open_only(&mut bench, &["Alignment"]);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    assert!(dimmed(&mut bench, "Left"), "one thing, with the first");
    assert!(dimmed(&mut bench, "Space Across"));
    painted(&mut bench, "alignment-dimmed");
    bench.run(Command::AlignTo(true));
    assert!(!dimmed(&mut bench, "Left"), "one shape, with the canvas");
    bench.run(Command::AlignTo(false));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    assert!(!dimmed(&mut bench, "Left"));
    assert!(dimmed(&mut bench, "Space Down"), "two, to space out");
}

/// The Canvas tab's Background gives the canvas a color from the panel a
/// shape's is chosen in, tried as it is pointed at and given in one step,
/// and a picture behind everything, fitted as it says (the owner's wish,
/// 4 December 2026).
#[test]
fn the_canvas_background_is_a_color_or_a_picture() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "canvas-background");
    bench.run(Command::InspectorTab(Tab::Canvas));
    let background = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        crate::inspector::background_of(&open.loaded.document.canvases[0])
    };
    let shown = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        crate::inspector::background_of(&open.shown().canvases[0])
    };
    let was = background(&bench);
    let name = crate::editing::CANVAS_BACKGROUND;
    bench.run(open_panel(name));
    assert_eq!(panel_of(&bench), Some(name));
    bench.run(Command::ColorPanel(PanelDo::Try([0x20, 0x30, 0x40, 255])));
    assert_eq!(shown(&bench), Some([0x20, 0x30, 0x40]), "tried");
    assert_eq!(background(&bench), was, "not yet given");
    bench.run(Command::ColorPanel(PanelDo::Done));
    assert_eq!(background(&bench), Some([0x20, 0x30, 0x40]));
    bench.run(Command::Undo);
    assert_eq!(background(&bench), was, "one step");
    bench.run(Command::Redo);

    let picture = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0]
            .background
            .as_ref()
            .and_then(|graphic| graphic.as_shape().cloned())
            .filter(|shape| shape.image.is_some())
    };
    let earth = Path::new(env!("CARGO_MANIFEST_DIR")).join("../diagrand-engine/assets/earth.jpg");
    bench.heard(Reply::Chosen(Purpose::Background, Some(earth)));
    bench.work();
    assert!(picture(&bench).is_some());
    assert_eq!(
        background(&bench),
        Some([0x20, 0x30, 0x40]),
        "its color kept"
    );
    bench.run(Command::SetCanvas(CanvasSetting::BackgroundSizing(
        diagrand_model::ImageSizing::Manual,
    )));
    assert_eq!(
        picture(&bench).unwrap().image_sizing,
        diagrand_model::ImageSizing::Manual
    );
    open_only(&mut bench, &["Background"]);
    bench.work();
    painted(&mut bench, "canvas-background");
    bench.run(Command::Picture(PictureDo::RemoveBackground));
    assert!(picture(&bench).is_none());
}
