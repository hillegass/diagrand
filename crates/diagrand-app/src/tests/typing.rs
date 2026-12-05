//! Words typed on the canvas and their styles.

use super::*;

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

/// Bold, Italic and Underline are buttons in the toolbar too, which do what
/// the Format menu does (the owner's wish, 4 December 2026).
#[test]
fn bold_italic_and_underline_are_buttons_in_the_toolbar() {
    use xilem::masonry::core::PointerButton;
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "format-buttons");
    let front = bench.app.front;
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    let runs = |bench: &Bench| {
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
            .and_then(|graphic| graphic.as_shape())
            .and_then(|shape| shape.text.rtf.clone())
            .unwrap();
        diagrand_text::rtf::read_attributed(&rtf).attributed.runs
    };
    let press = |words: &'static str| -> Vec<Step> {
        vec![
            point_at(words),
            Box::new(|harness: &mut Shown| {
                harness.mouse_button_press(Some(PointerButton::Primary));
                harness.mouse_button_release(Some(PointerButton::Primary));
            }),
        ]
    };
    driven(&mut bench, front, press("Bold"));
    assert!(runs(&bench).iter().all(|run| run.attributes.bold));
    driven(&mut bench, front, press("Italic"));
    assert!(runs(&bench).iter().all(|run| run.attributes.italic));
    driven(&mut bench, front, press("Underline"));
    assert!(runs(&bench).iter().all(|run| run.attributes.underline));
    // Pressed again, bold is taken off.
    driven(&mut bench, front, press("Bold"));
    assert!(runs(&bench).iter().all(|run| !run.attributes.bold));
}

/// A style's button is dark where all the words it would act on have the
/// style, light where none or only some do, and dimmed where there are no
/// words to act on (the owner's design, 4 December 2026).
#[test]
fn a_style_button_shows_whether_the_words_have_it() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "format-state");
    let state = |bench: &Bench| bench.front().format_state(TextFormat::Bold);
    assert_eq!(state(&bench), None, "nothing selected");
    let select = |bench: &mut Bench, ids: Vec<i64>| {
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(ids)));
    };
    select(&mut bench, vec![5]);
    assert_eq!(state(&bench), None, "a line has no words");
    select(&mut bench, vec![1]);
    assert_eq!(state(&bench), Some(false));
    painted(&mut bench, "format-buttons-off");
    bench.run(Command::Format(TextFormat::Bold));
    assert_eq!(state(&bench), Some(true));
    painted(&mut bench, "format-buttons-bold");
    // Two shapes, one bold and one not: mixed, and so not dark.
    select(&mut bench, vec![1, 2]);
    assert_eq!(state(&bench), Some(false));
    // While words are typed: the words selected, or the style of what is
    // typed next.
    let rtf = bench
        .front()
        .open
        .as_ref()
        .unwrap()
        .loaded
        .document
        .canvases[0]
        .find(1)
        .and_then(|graphic| graphic.as_shape())
        .and_then(|shape| shape.text.rtf.clone())
        .unwrap();
    let text = diagrand_text::rtf::read_attributed(&rtf).attributed;
    bench.front_mut().pressed(Report::Typing(true));
    bench.front_mut().pressed(Report::Words {
        on: Some(1),
        text: text.clone(),
        selection: 0..2,
        typing: None,
    });
    assert_eq!(state(&bench), Some(true));
    bench.front_mut().pressed(Report::Words {
        on: Some(1),
        text,
        selection: 2..2,
        typing: Some(Box::default()),
    });
    assert_eq!(state(&bench), Some(false), "what is typed next is not bold");
}

/// A locked shape's words are not restyled: alone, the style buttons and
/// the Format menu's entries are dimmed; beside one that is not locked,
/// that one's words are styled and the locked one's left as they are, with
/// nothing said of it (the owner's question, 4 December 2026).
#[test]
fn a_locked_shapes_words_are_not_styled() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "format-locked");
    let select = |bench: &mut Bench, ids: Vec<i64>| {
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(ids)));
    };
    let bold = |bench: &Bench, id: i64| {
        let canvas = &bench
            .front()
            .open
            .as_ref()
            .unwrap()
            .loaded
            .document
            .canvases[0];
        let rtf = canvas
            .find(id)
            .and_then(|graphic| graphic.as_shape())
            .and_then(|shape| shape.text.rtf.clone())
            .unwrap();
        diagrand_text::rtf::read_attributed(&rtf)
            .attributed
            .runs
            .iter()
            .all(|run| run.attributes.bold)
    };
    select(&mut bench, vec![2]);
    bench.run(Command::Lock(true));
    select(&mut bench, vec![2]);
    assert_eq!(bench.front().format_state(TextFormat::Bold), None);
    assert!(!enabled(&bench, Command::Format(TextFormat::Bold)));
    painted(&mut bench, "format-buttons-locked");
    select(&mut bench, vec![1, 2]);
    assert_eq!(bench.front().format_state(TextFormat::Bold), Some(false));
    bench.run(Command::Format(TextFormat::Bold));
    assert!(bold(&bench, 1));
    assert!(!bold(&bench, 2), "the locked one is left as it was");
    assert!(
        bench.front().message.is_none(),
        "{:?}",
        bench.front().message
    );
    // All the words that can be styled are bold now: the button is dark.
    assert_eq!(bench.front().format_state(TextFormat::Bold), Some(true));
}
