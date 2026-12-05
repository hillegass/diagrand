//! Equations in the window.

use super::*;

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
            press_field(WindowSetting::Equation.name()),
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
