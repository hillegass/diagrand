//! Brands and their styles in the window.

use super::*;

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

/// Brands are edited as text on a sheet, beside a specimen of the brand
/// as the text reads (the owner's design, 5 December 2026): what is typed
/// is read at once, what is wrong or worth remarking on is said, and what
/// was typed is discarded, kept in place of the brand, or kept as a new
/// brand; with changes, leaving the brand asks first.
#[test]
fn brands_are_edited_as_text_on_a_sheet_beside_a_specimen() {
    use crate::brands::Brands;
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "brand-sheet");
    let folder =
        std::env::temp_dir().join(format!("diagrand-app-brand-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    bench.app.brands = Brands::at(folder.clone());
    bench.app.settle();
    let sheet = |bench: &Bench| bench.front().brand_sheet.clone().unwrap();
    let light = Brand::standard_text("Light").unwrap();

    // Put up on the brand the window draws in, as the file it came in.
    bench.run(Command::Brands(BrandsDo::Open));
    assert_eq!(bench.front().sheet(), Some(Sheet::Brands));
    assert_eq!(sheet(&bench).name, "Light");
    assert_eq!(sheet(&bench).text, light);
    assert!(!sheet(&bench).changed());
    assert_eq!(sheet(&bench).wrong, None);
    // The worker draws a small diagram in it.
    assert!(sheet(&bench).sample.is_none());
    bench.work();
    assert!(sheet(&bench).sample.is_some());
    painted(&mut bench, "brand-sheet");

    // A font the machine has not is remarked on, and the specimen is of
    // the brand as typed.
    let typed = light.replace("\"Helvetica Neue\"", "\"Foodlle\"");
    assert_ne!(typed, light);
    bench.front_mut().brand_typed(typed.clone());
    let now = sheet(&bench);
    assert!(now.changed());
    assert_eq!(now.wrong, None);
    assert!(
        now.remarks
            .iter()
            .any(|remark| remark.words.contains("\"Foodlle\"") && remark.words.contains("font")),
        "{:?}",
        now.remarks
    );
    assert_eq!(now.shown.fonts[0].family, "Foodlle");
    bench.work();
    painted(&mut bench, "brand-sheet-remarks");
    // Text that cannot be read says where, and the specimen stays.
    bench
        .front_mut()
        .brand_typed(format!("{typed}\n[[color\nhex = 4\n"));
    let broken = sheet(&bench);
    let lines = typed.lines().count();
    assert!(
        broken
            .wrong
            .as_deref()
            .is_some_and(|why| why.starts_with(&format!("Line {}, ", lines + 2))),
        "{:?}",
        broken.wrong
    );
    assert!(Arc::ptr_eq(&broken.shown, &now.shown));
    // Nothing that cannot be read is kept.
    bench.run(Command::Brands(BrandsDo::Overwrite));
    assert!(sheet(&bench).failed.is_some());
    assert_eq!(bench.app.brands.get(0), Some(&Brand::light()));
    painted(&mut bench, "brand-sheet-wrong");
    // Discarded: as it was.
    bench.run(Command::Brands(BrandsDo::Discard));
    assert_eq!(sheet(&bench).text, light);
    assert_eq!(sheet(&bench).failed, None);
    assert_eq!(sheet(&bench).shown.fonts[0].family, "Helvetica Neue");

    // Kept in place of the brand: the program's brand is as typed, every
    // window draws in it, and its file is the text.
    let paler = light.replace("#FFFFFF", "#FFFEFD");
    bench.front_mut().brand_typed(paler.clone());
    bench.run(Command::Brands(BrandsDo::Overwrite));
    assert!(!sheet(&bench).changed());
    assert_eq!(
        bench.app.brands.get(0).unwrap().colors[0].rgb,
        [0xFF, 0xFE, 0xFD]
    );
    assert_eq!(bench.front().brand.colors[0], [0xFF, 0xFE, 0xFD, 0xFF]);
    assert_eq!(
        std::fs::read_to_string(folder.join("Light.toml")).unwrap(),
        paler
    );
    // One that came with the program is had back as it came, by putting
    // its text back and keeping that.
    bench.run(Command::Brands(BrandsDo::Original));
    assert_eq!(sheet(&bench).text, light);
    assert!(sheet(&bench).changed());
    bench.run(Command::Brands(BrandsDo::Overwrite));
    assert_eq!(bench.app.brands.get(0), Some(&Brand::light()));
    assert!(!folder.join("Light.toml").exists());

    // Kept as a new brand, under a name asked for: the sheet takes it up,
    // and the brand in use stays the one it was.
    bench.front_mut().brand_typed(format!("# Ours.\n{paler}"));
    bench.run(Command::Brands(BrandsDo::Name));
    assert_eq!(sheet(&bench).naming.as_deref(), Some(""));
    bench.run(Command::Brands(BrandsDo::SaveNew));
    assert!(sheet(&bench).failed.is_some(), "a brand wants a name");
    bench.front_mut().set_as_typed("brand.name", " Ours ");
    painted(&mut bench, "brand-sheet-naming");
    bench.run(Command::Brands(BrandsDo::SaveNew));
    assert_eq!(bench.front().brand.names, ["Light", "Dark", "Ours"]);
    assert_eq!(bench.app.brands.current().name, "Light");
    let ours = sheet(&bench);
    assert_eq!(ours.name, "Ours");
    assert!(!ours.changed());
    assert!(ours.text.starts_with("# Ours.\n"));
    assert!(ours.text.contains("name = \"Ours\""));
    assert_eq!(
        std::fs::read_to_string(folder.join("Ours.toml")).unwrap(),
        ours.text
    );
    // A name that is taken is refused, and said.
    bench.run(Command::Brands(BrandsDo::Name));
    bench.front_mut().set_as_typed("brand.name", "dark");
    bench.run(Command::Brands(BrandsDo::SaveNew));
    assert!(
        sheet(&bench)
            .failed
            .as_deref()
            .is_some_and(|why| why.contains("already"))
    );
    assert_eq!(bench.front().brand.names.len(), 3);
    bench.run(Command::Brands(BrandsDo::Stay));
    assert_eq!(sheet(&bench).naming, None);

    // With changes, taking up another brand asks first; the answer is
    // carried out and the sheet goes on to it.
    bench.run(Command::Brands(BrandsDo::Pick(1)));
    assert_eq!(sheet(&bench).name, "Dark", "nothing to ask about");
    let dark = sheet(&bench).text;
    bench
        .front_mut()
        .brand_typed(dark.replace("#000000", "#010101"));
    bench.run(Command::Brands(BrandsDo::Pick(2)));
    assert_eq!(sheet(&bench).name, "Dark");
    assert_eq!(
        sheet(&bench).leaving,
        Some(BrandLeave::To("Ours".to_owned()))
    );
    bench.work();
    painted(&mut bench, "brand-sheet-leaving");
    bench.run(Command::Brands(BrandsDo::Stay));
    assert_eq!(sheet(&bench).leaving, None);
    assert!(sheet(&bench).changed());
    bench.run(Command::Brands(BrandsDo::Pick(2)));
    bench.run(Command::Brands(BrandsDo::Discard));
    assert_eq!(sheet(&bench).name, "Ours");
    assert_eq!(bench.app.brands.get(1), Some(&Brand::dark()));
    // And so does putting the sheet away: Escape first gives up the
    // question, then asks again, and kept, the sheet goes.
    let mine = sheet(&bench).text.replace("#FFFEFD", "#FFFDFC");
    bench.front_mut().brand_typed(mine.clone());
    bench.run(Command::Brands(BrandsDo::Close));
    assert_eq!(sheet(&bench).leaving, Some(BrandLeave::Close));
    bench.run(Command::Brands(BrandsDo::Close));
    assert_eq!(sheet(&bench).leaving, None);
    bench.run(Command::Brands(BrandsDo::Close));
    bench.run(Command::Brands(BrandsDo::Overwrite));
    assert!(bench.front().brand_sheet.is_none());
    assert_eq!(bench.front().sheet(), None);
    assert_eq!(
        std::fs::read_to_string(folder.join("Ours.toml")).unwrap(),
        mine
    );
    // With nothing changed it goes at once.
    bench.run(Command::Brands(BrandsDo::Open));
    bench.run(Command::Brands(BrandsDo::Close));
    assert!(bench.front().brand_sheet.is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

/// A brand made from a document comes up on the sheet brands are edited
/// on; there one of the user's is given another name, or taken away for
/// good after being asked, and one that comes with the program is neither
/// (the owner's wishes, 5 December 2026).
#[test]
fn a_brand_is_renamed_and_deleted_on_the_sheet() {
    use crate::brands::Brands;
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "brand-rename");
    let folder =
        std::env::temp_dir().join(format!("diagrand-app-brand-rename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    bench.app.brands = Brands::at(folder.clone());
    bench.app.settle();
    let sheet = |bench: &Bench| bench.front().brand_sheet.clone().unwrap();
    let do_it = |bench: &mut Bench, what: BrandsDo| bench.run(Command::Brands(what));

    // Made from the document: the sheet is up, with the new brand.
    bench.run(Command::MakeBrand);
    let made = bench.app.brands.current().name.clone();
    assert_eq!(bench.front().sheet(), Some(Sheet::Brands));
    assert_eq!(sheet(&bench).name, made);
    assert!(sheet(&bench).text.contains("Shape 1"));

    // Renamed: asked for with the name it has, a name that is taken
    // refused, and then it is the same brand under the new name, still
    // the one in use, in a file of that name.
    do_it(&mut bench, BrandsDo::Rename);
    assert_eq!(sheet(&bench).naming, Some(made.clone()));
    assert!(sheet(&bench).renaming);
    bench.front_mut().set_as_typed("brand.name", "dark");
    do_it(&mut bench, BrandsDo::RenameTo);
    assert!(
        sheet(&bench)
            .failed
            .as_deref()
            .is_some_and(|why| why.contains("already"))
    );
    assert_eq!(sheet(&bench).name, made);
    bench.front_mut().set_as_typed("brand.name", "House");
    painted(&mut bench, "brand-sheet-renaming");
    do_it(&mut bench, BrandsDo::RenameTo);
    let house = sheet(&bench);
    assert_eq!(house.name, "House");
    assert_eq!(house.naming, None);
    assert!(!house.changed());
    assert!(house.text.contains("name = \"House\""));
    assert_eq!(bench.front().brand.names, ["Light", "Dark", "House"]);
    assert_eq!(bench.app.brands.current().name, "House");
    assert_eq!(
        std::fs::read_to_string(folder.join("House.toml")).unwrap(),
        house.text
    );
    assert_eq!(
        std::fs::read_dir(&folder)
            .unwrap()
            .filter(|entry| entry
                .as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|kind| kind == "toml"))
            .count(),
        1,
        "the file of the old name is gone"
    );
    // What was typed and not kept is still typed and still not kept.
    bench
        .front_mut()
        .brand_typed(format!("{}# More.\n", house.text));
    do_it(&mut bench, BrandsDo::Rename);
    bench.front_mut().set_as_typed("brand.name", "Home");
    do_it(&mut bench, BrandsDo::RenameTo);
    let home = sheet(&bench);
    assert_eq!(home.name, "Home");
    assert!(home.changed());
    assert!(home.text.contains("name = \"Home\"") && home.text.ends_with("# More.\n"));
    assert!(
        !std::fs::read_to_string(folder.join("Home.toml"))
            .unwrap()
            .contains("# More.")
    );
    do_it(&mut bench, BrandsDo::Discard);

    // Deleted: asked first, and given up; then for good, its file with
    // it. The one after it is taken up, or the last, and it was in use,
    // so Light is.
    do_it(&mut bench, BrandsDo::DeleteGo);
    assert_eq!(bench.front().brand.names.len(), 3, "not without asking");
    do_it(&mut bench, BrandsDo::Delete);
    assert!(sheet(&bench).deleting);
    painted(&mut bench, "brand-sheet-deleting");
    do_it(&mut bench, BrandsDo::Stay);
    assert!(!sheet(&bench).deleting);
    do_it(&mut bench, BrandsDo::Delete);
    do_it(&mut bench, BrandsDo::DeleteGo);
    assert_eq!(bench.front().brand.names, ["Light", "Dark"]);
    assert_eq!(sheet(&bench).name, "Dark");
    assert!(!folder.join("Home.toml").exists());
    assert_eq!(bench.app.brands.current().name, "Light");
    // One that comes with the program stays, and keeps its name.
    do_it(&mut bench, BrandsDo::Delete);
    do_it(&mut bench, BrandsDo::DeleteGo);
    assert!(
        sheet(&bench)
            .failed
            .as_deref()
            .is_some_and(|why| why.contains("comes with"))
    );
    do_it(&mut bench, BrandsDo::Rename);
    bench.front_mut().set_as_typed("brand.name", "Darker");
    do_it(&mut bench, BrandsDo::RenameTo);
    assert!(sheet(&bench).failed.is_some());
    assert_eq!(bench.front().brand.names, ["Light", "Dark"]);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A press on a remark, on what is wrong, or on a color, a font or a
/// style of the specimen selects the lines of the text it is about and
/// brings them into sight (the owner's wishes, 5 December 2026).
#[test]
fn a_press_on_a_remark_or_on_the_specimen_selects_its_lines() {
    let mut bench = Bench::new();
    bench.open_copy("features/flow.graffle", "brand-lines");
    bench.run(Command::Brands(BrandsDo::Open));
    let light = Brand::standard_text("Light").unwrap();
    let typed = light.replace("\"Helvetica Neue\"", "\"Foodlle\"");
    bench.front_mut().brand_typed(typed.clone());
    bench.work();
    let show = |bench: &mut Bench, place: BrandPlace| -> Option<String> {
        let before = bench.front().brand_sheet.as_ref().unwrap().go;
        bench.run(Command::Brands(BrandsDo::Show(place)));
        let sheet = bench.front().brand_sheet.as_ref().unwrap();
        let go = sheet.go.filter(|go| Some(*go) != before)?;
        Some(sheet.text[go.start..go.end].to_owned())
    };
    // The remark on the font is about the line that names its families.
    let line = show(&mut bench, BrandPlace::Remark(0)).unwrap();
    assert!(line.starts_with("family = [\"Foodlle\", ") && !line.contains('\n'));
    // The field is asked to have the keys, so that what is selected shows.
    assert!(
        bench
            .app
            .focuses
            .take()
            .iter()
            .any(|(_, field, whole)| *field == "brand.toml" && !whole)
    );
    // In the specimen: each thing is the lines of its table.
    assert_eq!(
        show(&mut bench, BrandPlace::Color(1)).as_deref(),
        Some("[[color]]\nname = \"Light gray\"\nhex = \"#E6E6E6\"")
    );
    assert_eq!(
        show(&mut bench, BrandPlace::Background).as_deref(),
        Some("background = \"#FFFFFF\"")
    );
    let font = show(&mut bench, BrandPlace::Font(1)).unwrap();
    assert!(font.starts_with("[[font]]\nname = \"Headings\"\nfamily = [\"Georgia\""));
    let style = show(&mut bench, BrandPlace::Style(1)).unwrap();
    assert!(style.starts_with("[[style]]\nname = \"Standard Line\"\nfor = \"lines\""));
    assert_eq!(show(&mut bench, BrandPlace::Color(99)), None);
    // Text that cannot be read: what is wrong is on a line; nothing else
    // is found, the places known being the last readable text's.
    bench
        .front_mut()
        .brand_typed(format!("{typed}\n[[color\nhex = 4\n"));
    assert_eq!(
        show(&mut bench, BrandPlace::Fault).as_deref(),
        Some("[[color")
    );
    assert_eq!(show(&mut bench, BrandPlace::Color(1)), None);
    bench.front_mut().brand_typed(typed.clone());
    bench.app.focuses.take();

    // In the window itself: a press on a color's name in the specimen
    // asks for its lines.
    let front = bench.app.front;
    let before = bench.front().brand_sheet.as_ref().unwrap().go;
    driven(
        &mut bench,
        front,
        vec![click_words(
            "Lavender",
            1,
            xilem::masonry::core::keyboard::Modifiers::empty(),
        )],
    );
    let go = bench.front().brand_sheet.as_ref().unwrap().go.unwrap();
    assert_ne!(Some(go), before);
    assert!(typed[go.start..go.end].starts_with("[[color]]\nname = \"Lavender\""));
    // And a press on a remark for the line it is about.
    driven(
        &mut bench,
        front,
        vec![Box::new(|harness| {
            let mut at = None;
            harness.inspect_widgets(|widget| {
                if widget
                    .downcast::<diagrand_ui_kit::ElidedLabel>()
                    .is_some_and(|label| label.inner().text().contains("Foodlle"))
                {
                    at = Some(widget.ctx().bounding_box().center());
                }
            });
            harness.mouse_move(at.expect("the remark is shown"));
            harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
            harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
        })],
    );
    let go = bench.front().brand_sheet.as_ref().unwrap().go.unwrap();
    assert!(typed[go.start..go.end].starts_with("family = [\"Foodlle\""));

    // The views carry it out: built, then built again once the lines of
    // the last style are asked for, the field has them selected and has
    // scrolled to them, far down the text; what is typed replaces them.
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::core::View as _;
    use xilem::masonry::core::Widget as _;
    use xilem::masonry::properties::Dimensions;
    use xilem::masonry::widgets::Passthrough;
    bench.app.focuses.take();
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
    let field_top = |harness: &mut Shown| {
        let mut top = None;
        harness.inspect_widgets(|widget| {
            if widget
                .downcast::<diagrand_ui_kit::FocusWatch>()
                .is_some_and(|watch| watch.inner().label() == Some("brand.toml"))
            {
                top = Some(widget.ctx().to_window(kurbo::Point::ZERO).y);
            }
        });
        top.expect("the brand's text is a field")
    };
    let was_at = field_top(&mut harness);
    let last = show(&mut bench, BrandPlace::Style(2)).unwrap();
    assert!(last.starts_with("[[style]]\nname = \"Standard Text\""));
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
    for (_, label, whole) in bench.app.focuses.take() {
        assert!(host::focus_field(harness.render_root(), label, whole));
    }
    harness.render();
    assert!(
        field_top(&mut harness) < was_at - 300.0,
        "scrolled far down: from {was_at} to {}",
        field_top(&mut harness)
    );
    harness.keyboard_type_chars("X");
    let mut changed = None;
    while let Some((action, _)) = harness.pop_action_erased() {
        if let Some(xilem::masonry::widgets::TextAction::Changed(text)) =
            action.downcast_ref::<xilem::masonry::widgets::TextAction>()
        {
            changed = Some(text.clone());
        }
    }
    assert_eq!(changed, Some(typed.replace(&last, "X")));
}
