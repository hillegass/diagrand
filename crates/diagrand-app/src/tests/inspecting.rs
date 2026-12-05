//! The inspector: its tabs, parts, fields, pop-ups and colors.

use super::*;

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

/// Whether the button with a picture that says `says` is dimmed: found
/// by what it says, not by where it is.
fn dimmed(bench: &mut Bench, says: &'static str) -> bool {
    bench.work();
    let id = bench.app.front;
    let found = std::sync::Arc::new(std::sync::Mutex::new(None));
    let into = found.clone();
    driven(
        bench,
        id,
        vec![Box::new(move |harness| {
            harness.inspect_widgets(|widget| {
                let icon = widget.downcast::<diagrand_ui_kit::Icon>();
                if icon.is_some_and(|icon| icon.inner().description() == says) {
                    *into.lock().unwrap() = Some(widget.ctx().is_disabled());
                }
            });
        })],
    );
    let shown = *found.lock().unwrap();
    shown.unwrap_or_else(|| panic!("no button that says {says:?}"))
}

/// Presses the button with a picture that says `says`, the inspector
/// first scrolled, with the wheel over it, until the button is in sight:
/// a part far down the panel is under the foot of a test's window.
fn press_picture(says: &'static str) -> Step {
    Box::new(move |harness| {
        let find = |harness: &mut Shown| {
            let mut found = None;
            harness.inspect_widgets(|widget| {
                let icon = widget.downcast::<diagrand_ui_kit::Icon>();
                if icon.is_some_and(|icon| icon.inner().description() == says) && found.is_none() {
                    found = Some(widget.ctx().bounding_box().center());
                }
            });
            found.unwrap_or_else(|| panic!("no button that says {says:?}"))
        };
        let mut at = find(harness);
        // The window is 600 tall, and its foot a bar of its own; the
        // panel scrolls no further than its last row.
        let below = at.y - 500.0;
        if below > 0.0 {
            harness.mouse_move((at.x, 300.0));
            harness.mouse_wheel(kurbo::Vec2::new(0.0, -below));
            at = find(harness);
            assert!(at.y <= 545.0, "{says:?} was not scrolled into sight");
        }
        harness.mouse_move(at);
        harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
        harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
    })
}

/// The Alignment part's buttons are dimmed where they would not work (the
/// owner's wish, 4 December 2026): lining up with the first selected
/// wants two things, spacing out evenly three, spacing by a gap two, and
/// lining up with the canvas one shape on a canvas with edges.
#[test]
fn alignment_buttons_that_would_not_work_are_dimmed() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "alignment-dimmed");
    open_only(&mut bench, &["Alignment"]);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    assert!(
        dimmed(&mut bench, "Align Left Edges"),
        "one thing, with the first"
    );
    assert!(dimmed(&mut bench, "Space Evenly Across"));
    assert!(dimmed(&mut bench, "Space Across by This Gap"));
    painted(&mut bench, "alignment-dimmed");
    bench.run(Command::AlignTo(true));
    assert!(
        !dimmed(&mut bench, "Align Left Edges"),
        "one shape, with the canvas"
    );
    bench.run(Command::AlignTo(false));
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    assert!(!dimmed(&mut bench, "Align Left Edges"));
    assert!(
        dimmed(&mut bench, "Space Evenly Down"),
        "two, to space out evenly"
    );
    assert!(
        !dimmed(&mut bench, "Space Down by This Gap"),
        "two, to set so far apart"
    );
}

/// The Alignment part sets what is selected so far apart, by the gap typed
/// beside the button, the first staying where it is (as OmniGraffle's
/// has it; 5 December 2026). The buttons are pressed with the pointer.
#[test]
fn the_alignment_part_spaces_by_a_gap_that_is_typed() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "alignment-gap");
    open_only(&mut bench, &["Alignment"]);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1, 2])));
    bench.work();
    let id = bench.app.front;
    let (first, second) = (where_is(&bench, 1), where_is(&bench, 2));
    let (upper, lower) = if first.y <= second.y { (1, 2) } else { (2, 1) };
    let top = where_is(&bench, upper);
    // 36 until another is typed, and stepped by its stepper's command.
    driven(
        &mut bench,
        id,
        vec![press_picture("Space Down by This Gap")],
    );
    assert_eq!(where_is(&bench, upper), top, "the first stays");
    assert_eq!(where_is(&bench, lower).y, top.y + top.height + 36.0);
    bench.front_mut().set_as_typed("spacing.down", "10");
    bench.run(Command::StepTyped("spacing.down", 2.0));
    driven(
        &mut bench,
        id,
        vec![press_picture("Space Down by This Gap")],
    );
    assert_eq!(where_is(&bench, lower).y, top.y + top.height + 12.0);
    // Across has a gap of its own.
    bench.front_mut().set_as_typed("spacing.across", "20");
    driven(
        &mut bench,
        id,
        vec![press_picture("Space Across by This Gap")],
    );
    let (one, other) = (where_is(&bench, 1), where_is(&bench, 2));
    let (left, right) = if one.x <= other.x {
        (one, other)
    } else {
        (other, one)
    };
    assert_eq!(right.x, left.x + left.width + 20.0);
    painted(&mut bench, "inspector-alignment-gap");
    // Each press was one step.
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    bench.run(Command::Undo);
    assert_eq!(where_is(&bench, 1), first);
    assert_eq!(where_is(&bench, 2), second);
    // A gap that is no gap is refused, and the one before kept.
    bench.front_mut().set_as_typed("spacing.across", "-4");
    assert_eq!(bench.front().typed_number("spacing.across"), Some(20.0));
}

/// Text Position is pictures to press, as OmniGraffle's is (the owner's
/// wish, 5 December 2026): where the words lie down the shape and across
/// it, and what happens when they need more room; and Geometry turns a
/// shape over by a button each way, which pressed again turns it back.
#[test]
fn text_position_and_flipping_are_pictures_to_press() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "text-position-pictures");
    open_only(&mut bench, &["Text Position", "Geometry"]);
    bench
        .front_mut()
        .pressed(Report::Done(Gesture::Select(vec![1])));
    bench.work();
    let id = bench.app.front;
    let press = |bench: &mut Bench, says: &'static str| {
        driven(bench, id, vec![press_picture(says)]);
        bench.work();
    };
    for (says, name, value) in [
        ("Text at Bottom", "text.placement", "bottom"),
        ("Align Text Right", "text.align", "right"),
        ("Justify Text", "text.align", "justify"),
        ("Clip", "text.fit", "clip"),
        ("Flip Horizontally", "flip.horizontal", "yes"),
        ("Flip Vertically", "flip.vertical", "yes"),
        ("Flip Horizontally", "flip.horizontal", "no"),
    ] {
        press(&mut bench, says);
        assert_eq!(read_property(&bench, 1, name), value, "{says}");
    }
    painted(&mut bench, "inspector-text-position");
}
