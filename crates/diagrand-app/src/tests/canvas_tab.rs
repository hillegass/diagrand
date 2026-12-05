//! The inspector's Canvas tab.

use super::*;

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
    let name = WindowSetting::CanvasBackground.name();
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
