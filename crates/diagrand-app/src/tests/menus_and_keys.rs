//! The menus, their keys, the clipboard and the Arrange menu.

use super::*;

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
fn the_view_menu_ticks_smart_guides_and_snap_to_grid_apart() {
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
    let snap = |on: bool| Command::SetCanvas(CanvasSetting::GridSnaps(on));
    // The guides are the window's, on to begin with, and need no
    // document; snapping is a canvas's, and needs one.
    assert_eq!(
        entry(bench.front(), Command::SmartGuides),
        Some((true, Some(true)))
    );
    assert_eq!(entry(bench.front(), snap(true)), Some((false, Some(false))));

    // The flow's first canvas snaps to its grid: the row is ticked, and
    // choosing it turns that off, which is a change to the document.
    bench.open_copy("features/flow.graffle", "view-snap");
    assert_eq!(entry(bench.front(), snap(false)), Some((true, Some(true))));
    assert_eq!(entry(bench.front(), snap(true)), None);
    bench.run(snap(false));
    let snaps = |bench: &Bench| {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[open.canvas].grid.snaps
    };
    assert!(!snaps(&bench));
    assert_eq!(entry(bench.front(), snap(true)), Some((true, Some(false))));
    bench.run(Command::Undo);
    assert!(snaps(&bench));

    // The guides are turned off and on without touching the document or
    // the snapping.
    bench.run(Command::SmartGuides);
    assert_eq!(
        entry(bench.front(), Command::SmartGuides),
        Some((true, Some(false)))
    );
    assert!(!bench.front().smart_guides && snaps(&bench));
    bench.run(Command::SmartGuides);
    assert!(bench.front().smart_guides);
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
