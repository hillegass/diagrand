//! How the window looks: its icons.

use super::*;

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

/// How narrow the window may be made (the owner, 5 December 2026:
/// "Prevent the window from getting so small the buttons get pushed
/// beyond the edge"): at its smallest, every button of the toolbar and of
/// the bar along the foot is still inside it, and none lies on another.
#[test]
fn at_its_smallest_the_window_still_has_all_its_buttons_inside_it() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "smallest");
    let (width, height) = (WINDOW_SMALLEST.0 as u32, WINDOW_SMALLEST.1 as u32);
    let (_, pictures) = painted_at(&mut bench, "smallest", (width, height));
    let place = |says: &str| {
        pictures
            .iter()
            // What a picture says may end with its key: "Underline (⌘u)".
            .find(|(said, _)| said.starts_with(says))
            .unwrap_or_else(|| panic!("no picture that says {says:?}"))
            .1
    };
    // The last of the inspector's tabs, at the right of the toolbar, and
    // the last button before the room between them.
    let last = place("Stencils");
    assert!(last.x1 <= f64::from(width) - 4.0, "{last:?}");
    let before = place("Underline");
    assert!(before.x1 + 8.0 <= place("Object").x0, "{before:?}");
    // And along the foot.
    let foot = place("Actual Size");
    assert!(foot.x1 <= f64::from(width) - 4.0, "{foot:?}");
    assert!(foot.y1 <= f64::from(height), "{foot:?}");
    if std::env::var_os("DIAGRAND_APP_DUMP").is_some() {
        // How much room there is to spare, for whoever changes the bars.
        eprintln!(
            "smallest: {} to spare in the toolbar",
            place("Object").x0 - before.x1
        );
    }
}
