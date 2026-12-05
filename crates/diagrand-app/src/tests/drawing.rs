//! The canvas and its tools: drawing, dragging, lines, labels, magnets.

use super::*;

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
