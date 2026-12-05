//! Sheets and messages: export, the question before closing, errors.

use super::*;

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

#[test]
fn what_went_wrong_is_said_after_error_in_the_band() {
    assert_eq!(
        crate::view::as_error("spacing evenly takes three or more"),
        "Error: spacing evenly takes three or more"
    );
}
