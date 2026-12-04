//! Setting properties by name.
//!
//! The document is `corpus/features/flow.graffle`; `tests/arrange.rs` says
//! what is on its first canvas.

use diagrand_corpus::repository_document;
use diagrand_engine::properties::{PROPERTIES, Value, find};
use diagrand_engine::save::file_for;
use diagrand_engine::session::{ChangeReport, Command, CommandError, Session};
use diagrand_format::graffle::{GraffleFile, read_graffle_file};
use diagrand_model::{Document, Graphic, Point, Rect};
use diagrand_text::rtf::read_attributed;

fn open(name: &str) -> (Document, GraffleFile) {
    let file = read_graffle_file(repository_document(name)).unwrap();
    let loaded = Document::from_plist(&file.data).unwrap();
    (loaded.document, file)
}

fn session() -> Session {
    Session::new(open("features/flow.graffle").0)
}

/// Sets a property from text, as the command line does.
fn set(session: &mut Session, graphics: &[i64], name: &str, text: &str) -> ChangeReport {
    try_set(session, graphics, name, text).unwrap()
}

fn try_set(
    session: &mut Session,
    graphics: &[i64],
    name: &str,
    text: &str,
) -> Result<ChangeReport, CommandError> {
    let value = find(name).unwrap().parse(text).unwrap();
    session.apply(&Command::Set {
        canvas: 0,
        graphics: graphics.to_vec(),
        property: name.to_owned(),
        value,
    })
}

fn graphic(session: &Session, id: i64) -> &Graphic {
    session.document().canvases[0].find(id).unwrap()
}

fn read(session: &Session, id: i64, name: &str) -> Option<String> {
    find(name).unwrap().read(graphic(session, id))
}

/// What a report says: each graphic, the property, and the change.
fn said(report: &ChangeReport) -> Vec<(i64, &'static str, String, String)> {
    report
        .changes
        .iter()
        .map(|change| {
            (
                change.graphic.unwrap(),
                change.property,
                change.before.clone().unwrap(),
                change.after.clone().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_property_is_set_reported_and_undone() {
    let (document, file) = open("features/flow.graffle");
    let original = document.clone();
    let mut session = Session::new(document);
    let report = set(&mut session, &[1], "fill.color", "#E1D5E7");
    assert_eq!(
        said(&report),
        [(1, "fill.color", "#D5E8D4".into(), "#E1D5E7".into())]
    );
    assert_eq!(read(&session, 1, "fill.color").as_deref(), Some("#E1D5E7"));
    // Set to what it already is, nothing changes and there is no new step
    // to undo.
    assert!(
        set(&mut session, &[1], "fill.color", "#e1d5e7")
            .changes
            .is_empty()
    );

    // In the file, the color is what changed and nothing else in the
    // shape did.
    let written = file_for(&file, session.document());
    let shape_in = |file: &GraffleFile| {
        let sheets = file.data.as_dictionary().unwrap()["Sheets"]
            .as_array()
            .unwrap();
        let graphics = sheets[0].as_dictionary().unwrap()["GraphicsList"]
            .as_array()
            .unwrap();
        graphics
            .iter()
            .filter_map(|graphic| graphic.as_dictionary())
            .find(|graphic| graphic["ID"].as_signed_integer() == Some(1))
            .unwrap()
            .clone()
    };
    let (mut before, mut after) = (shape_in(&file), shape_in(&written));
    assert_ne!(before["Style"], after["Style"]);
    before.remove("Style");
    after.remove("Style");
    assert_eq!(before, after);

    assert!(session.undo());
    assert!(!session.undo());
    assert_eq!(**session.document(), original);
    assert_eq!(file_for(&file, session.document()), file);
}

#[test]
fn style_set_on_a_group_reaches_what_is_in_it_and_a_name_stays_on_the_group() {
    let mut session = session();
    let report = set(&mut session, &[12], "stroke.width", "3");
    assert_eq!(
        said(&report)
            .iter()
            .map(|(id, property, ..)| (*id, *property))
            .collect::<Vec<_>>(),
        // The two shapes in the group; then the line that stops at the
        // edge of a stroke now wider, aimed afresh, and its label.
        [
            (4, "stroke.width"),
            (13, "stroke.width"),
            (7, "route"),
            (10, "label")
        ]
    );
    assert_eq!(read(&session, 12, "stroke.width"), None);

    let report = set(&mut session, &[12], "name", "failure");
    assert_eq!(
        said(&report),
        [(12, "name", "fail".into(), "failure".into())]
    );
    assert_eq!(graphic(&session, 4).name, None);
    // An empty name is no name.
    set(&mut session, &[12], "name", "");
    assert_eq!(graphic(&session, 12).name, None);
}

#[test]
fn text_is_replaced_in_the_style_it_had() {
    let mut session = session();
    let styled = |session: &Session, id: i64| {
        let rtf = graphic(session, id)
            .as_shape()
            .unwrap()
            .text
            .rtf
            .clone()
            .unwrap();
        let rich = read_attributed(&rtf).attributed;
        let attributes = rich.runs[0].attributes.clone();
        (rich.text, attributes.font, attributes.size)
    };
    let (text, font, size) = styled(&session, 3);
    assert_eq!(text, "Save record");

    let report = set(&mut session, &[3], "text", "Store it \u{2713}\nthen go on");
    assert_eq!(report.changes.len(), 1);
    assert_eq!(report.changes[0].before.as_deref(), Some("Save record"));
    let (new_text, new_font, new_size) = styled(&session, 3);
    assert_eq!(new_text, "Store it \u{2713}\nthen go on");
    assert_eq!((new_font, new_size), (font, size));

    set(&mut session, &[3], "font.size", "20");
    set(&mut session, &[3], "font", "Georgia");
    set(&mut session, &[3], "text.color", "#336699");
    set(&mut session, &[3], "text.align", "right");
    let (text, font, size) = styled(&session, 3);
    assert_eq!(text, "Store it \u{2713}\nthen go on");
    assert_eq!((font.as_deref(), size), (Some("Georgia"), Some(20.0)));
    assert_eq!(read(&session, 3, "text.color").as_deref(), Some("#336699"));
    assert_eq!(read(&session, 3, "text.align").as_deref(), Some("right"));

    // No text is no text at all, and the shape keeps the style its words
    // had as its own: text given to it again begins in that style (as a
    // brand's white bold does in a shape a tool drew).
    set(&mut session, &[3], "text", "");
    assert_eq!(graphic(&session, 3).as_shape().unwrap().text.rtf, None);
    assert_eq!(read(&session, 3, "text").as_deref(), Some(""));
    set(&mut session, &[3], "text", "Again");
    assert_eq!(read(&session, 3, "font").as_deref(), Some("Georgia"));
    assert_eq!(read(&session, 3, "font.size").as_deref(), Some("20"));
    assert_eq!(read(&session, 3, "text.color").as_deref(), Some("#336699"));
    // A shape that never had words begins them in OmniGraffle's defaults.
    set(&mut session, &[2], "text", "");
    set(&mut session, &[2], "text", "Fresh");
    assert_eq!(read(&session, 2, "font").as_deref(), Some("HelveticaNeue"));
}

#[test]
fn what_changes_a_shape_or_a_line_takes_lines_and_labels_with_it() {
    let mut session = session();
    let bounds = |session: &Session, id: i64| graphic(session, id).bounds().unwrap();
    let ends = |session: &Session, id: i64| {
        let line = graphic(session, id).as_line().unwrap();
        (line.points[0], *line.points.last().unwrap())
    };

    // The edges of a shape are properties, and lines follow as for a move.
    let report = set(&mut session, &[2], "x", "20");
    assert_eq!(bounds(&session, 2), Rect::new(20.0, 180.0, 120.0, 80.0));
    assert_eq!(said(&report)[0].1, "position");
    assert_eq!(ends(&session, 5).1, Point::new(80.0, 220.0));
    set(&mut session, &[2], "width", "100");
    assert_eq!(bounds(&session, 2), Rect::new(20.0, 180.0, 100.0, 80.0));
    assert_eq!(ends(&session, 5).1, Point::new(70.0, 220.0));
    // A line joined at both ends is where its shapes put it: setting its
    // place changes nothing. And a line has no size to set.
    let before = bounds(&session, 5);
    assert!(set(&mut session, &[5], "y", "100").changes.is_empty());
    assert_eq!(bounds(&session, 5), before);
    assert_eq!(
        try_set(&mut session, &[5], "width", "50"),
        Err(CommandError::NotSizable {
            canvas: 0,
            graphic: 5
        })
    );

    // A line that turns straight keeps the ends it stored, the magnet and
    // the middle of the diamond, since those are what any line stores. Its
    // route changes, and its label goes with it. (The
    // diamond is first moved down, so that the orthogonal line has a bend
    // to lose.)
    set(&mut session, &[2], "y", "300");
    let label = bounds(&session, 10);
    let report = set(&mut session, &[7], "line.type", "straight");
    let properties: Vec<&str> = said(&report).iter().map(|change| change.1).collect();
    assert_eq!(properties, ["line.type", "label"]);
    assert_eq!(ends(&session, 7).0, bounds(&session, 2).center());
    assert_ne!(bounds(&session, 10), label);

    // A label moved along its line says where it went.
    let report = set(&mut session, &[10], "label.position", "0.9");
    let properties: Vec<&str> = said(&report).iter().map(|change| change.1).collect();
    assert_eq!(properties, ["label.position", "label"]);
    let report = set(&mut session, &[10], "label.offset", "12");
    assert_eq!(said(&report).len(), 2);
}

#[test]
fn what_cannot_be_set_is_refused_and_says_why() {
    let (document, _) = open("features/flow.graffle");
    let original = document.clone();
    let mut session = Session::new(document);

    // A line has no fill, and a shape no arrowhead.
    assert_eq!(
        try_set(&mut session, &[5], "fill.color", "#FF0000"),
        Err(CommandError::DoesNotApply {
            canvas: 0,
            graphic: 5,
            property: "fill.color",
            applies: "shapes"
        })
    );
    assert!(matches!(
        try_set(&mut session, &[1], "head", "Arrow"),
        Err(CommandError::DoesNotApply { .. })
    ));
    // One that does not apply stops the whole command: the shape named
    // with it is not changed either.
    assert!(try_set(&mut session, &[1, 5], "fill.color", "#FF0000").is_err());
    assert!(matches!(
        try_set(&mut session, &[1], "label.position", "0.5"),
        Err(CommandError::DoesNotApply { .. })
    ));
    assert!(matches!(
        try_set(&mut session, &[99], "fill.color", "#FF0000"),
        Err(CommandError::NoSuchGraphic { .. })
    ));

    let command = |property: &str, value: Value| Command::Set {
        canvas: 0,
        graphics: vec![1],
        property: property.to_owned(),
        value,
    };
    let error = session
        .apply(&command("fill.colour", Value::Flag(true)))
        .unwrap_err();
    assert_eq!(
        error,
        CommandError::NoSuchProperty {
            property: "fill.colour".into(),
            near: vec!["fill", "fill.color", "fill.color2", "fill.angle"],
        }
    );
    // A value of the wrong kind, or out of range, or naming nothing.
    for (property, value) in [
        ("fill.color", Value::Number(3.0)),
        ("stroke.width", Value::Number(-1.0)),
        ("stroke.width", Value::Number(f64::NAN)),
        ("fill", Value::Choice("plaid".into())),
        ("shape", Value::Choice("Blob".into())),
        ("head", Value::Choice("Pointy".into())),
        ("fill.color", Value::Color([0.0, f64::NAN, 0.0, 1.0])),
    ] {
        let error = session
            .apply(&command(property, value.clone()))
            .unwrap_err();
        assert!(
            matches!(error, CommandError::BadValue(_)),
            "{property} {value:?}"
        );
    }
    assert!(!session.can_undo());
    assert_eq!(**session.document(), original);
}

#[test]
fn a_locked_object_can_only_be_unlocked() {
    let mut session = session();
    set(&mut session, &[1], "locked", "yes");
    assert_eq!(
        try_set(&mut session, &[1], "fill.color", "#FF0000"),
        Err(CommandError::Locked {
            canvas: 0,
            graphic: 1,
            layer: false
        })
    );
    assert!(try_set(&mut session, &[1], "x", "5").is_err());
    set(&mut session, &[1], "locked", "no");
    set(&mut session, &[1], "fill.color", "#FF0000");
    assert_eq!(read(&session, 1, "fill.color").as_deref(), Some("#FF0000"));
}

#[test]
fn every_property_takes_back_what_it_gives() {
    // What a property reads from a graphic, set on that graphic, changes
    // nothing: reading and setting agree on how each value is written.
    for name in [
        "features/flow.graffle",
        "features/flow2.graffle",
        "probes/strokes2.graffle",
        "probes/arrows2.graffle",
    ] {
        let (document, _) = open(name);
        for (index, canvas) in document.canvases.iter().enumerate() {
            let mut graphics = Vec::new();
            canvas.walk(|graphic, _| graphics.push(graphic.clone()));
            let locked_layer = canvas.layers.iter().any(|layer| layer.locked);
            for graphic in graphics.iter().filter(|graphic| !graphic.locked) {
                for property in PROPERTIES {
                    let Some(text) = property.read(graphic) else {
                        continue;
                    };
                    // A value the table has no name for cannot be given
                    // back, and need not be.
                    if text == "other" || text == "stipple" || text == "marker" {
                        continue;
                    }
                    let value = property.parse(&text).unwrap_or_else(|error| {
                        panic!("{name} #{} {}: {error}", graphic.id, property.name)
                    });
                    let mut session = Session::new(document.clone());
                    let result = session.apply(&Command::Set {
                        canvas: index,
                        graphics: vec![graphic.id],
                        property: property.name.to_owned(),
                        value,
                    });
                    match result {
                        Ok(report) => assert!(
                            report.changes.is_empty(),
                            "{name} #{} {} = {text:?} changed something: {:?}",
                            graphic.id,
                            property.name,
                            report.changes
                        ),
                        Err(CommandError::Locked { .. }) if locked_layer => {}
                        // A group has edges but its members may not take a
                        // style; a custom shape is known only to its canvas.
                        Err(error) => panic!(
                            "{name} #{} {} = {text:?}: {error}",
                            graphic.id, property.name
                        ),
                    }
                }
            }
        }
    }
}

#[test]
fn a_text_of_several_styles_keeps_them_when_one_is_changed() {
    use diagrand_engine::properties::has_several_styles;
    // #3 says "Save record", "Save" in bold and "record" in red.
    let (mut document, _) = open("features/flow.graffle");
    let rtf = concat!(
        r"{\rtf1\ansi{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;}",
        r"{\colortbl;\red255\green255\blue255;\red200\green0\blue0;}",
        r"{\*\expandedcolortbl;;\cssrgb\c80000\c0\c0;}",
        r"\pard\qc\f0\fs24 \b Save\b0  \cf2 record}",
    );
    std::sync::Arc::make_mut(&mut document.canvases[0]).modify(3, |graphic| {
        if let diagrand_model::GraphicKind::Shape(shape) = &mut graphic.kind {
            shape.text.rtf = Some(rtf.to_owned());
        }
    });
    let mut session = Session::new(document);
    let rich = |session: &Session| {
        let rtf = graphic(session, 3)
            .as_shape()
            .unwrap()
            .text
            .rtf
            .clone()
            .unwrap();
        read_attributed(&rtf).attributed
    };
    assert!(has_several_styles(graphic(&session, 3)));
    let runs = rich(&session).runs.len();

    // Each property set changes that one thing throughout, and the bold
    // word stays bold and the red word red, where the color was not set.
    set(&mut session, &[3], "font.size", "20");
    set(&mut session, &[3], "font", "Georgia");
    set(&mut session, &[3], "text.align", "right");
    let now = rich(&session);
    assert_eq!(now.text, "Save record");
    assert_eq!(now.runs.len(), runs, "{:?}", now.runs);
    assert!(now.runs.iter().all(|run| run.attributes.size == Some(20.0)));
    assert!(
        now.runs
            .iter()
            .all(|run| run.attributes.font.as_deref() == Some("Georgia"))
    );
    assert!(now.runs[0].attributes.bold);
    assert!(now.runs.iter().any(|run| run.attributes.color.is_some()));
    assert_eq!(read(&session, 3, "text.align").as_deref(), Some("right"));
    // A color set on all of it makes the red word like the rest; the bold
    // word stays bold.
    set(&mut session, &[3], "text.color", "#336699");
    let now = rich(&session);
    assert!(now.runs[0].attributes.bold);
    assert!(has_several_styles(graphic(&session, 3)));

    // Its words replaced, it is one style: what typing still does.
    set(&mut session, &[3], "text", "Keep it");
    assert!(!has_several_styles(graphic(&session, 3)));
}

#[test]
fn a_styled_text_handed_back_keeps_its_styles() {
    use diagrand_engine::properties::has_several_styles;
    let (document, _) = open("features/styled.graffle");
    let mut session = Session::new(document);
    let rich = |session: &Session| {
        let rtf = graphic(session, 1)
            .as_shape()
            .unwrap()
            .text
            .rtf
            .clone()
            .unwrap();
        read_attributed(&rtf).attributed
    };
    let set_rich = |session: &mut Session, text| {
        session.apply(&Command::SetRichText {
            canvas: 0,
            graphic: 1,
            text,
        })
    };
    // Words typed after "Save" are bold, as "Save" is; the red word stays red.
    let mut text = rich(&session);
    text.replace(4..4, "d", None);
    set_rich(&mut session, text).unwrap();
    let now = rich(&session);
    assert!(now.text.starts_with("Saved the record"));
    assert!(now.attributes_at(4).unwrap().font.as_deref() == Some("HelveticaNeue-Bold"));
    assert!(has_several_styles(graphic(&session, 1)));
    // A style changed and nothing else is a change, and one step to undo.
    let mut text = rich(&session);
    text.restyle(10..16, |attributes| attributes.italic = true);
    let report = set_rich(&mut session, text).unwrap();
    assert_eq!(report.changes.len(), 1);
    assert!(rich(&session).attributes_at(10).unwrap().italic);
    session.undo();
    assert!(!rich(&session).attributes_at(10).unwrap().italic);
    // The same text handed back changes nothing.
    let same = rich(&session);
    let report = set_rich(&mut session, same).unwrap();
    assert!(report.changes.is_empty());
}

#[test]
fn a_property_of_words_reads_mixed_until_they_agree() {
    use diagrand_engine::properties::{Reading, read_over};
    let (document, _) = open("features/styled.graffle");
    let mut session = Session::new(document);
    let over = |session: &Session, name: &str| read_over(name, graphic(session, 1));
    // "Save" bold in another font, "record" red, centred then left.
    for name in ["font", "text.color", "text.align"] {
        assert_eq!(over(&session, name), Some(Reading::Mixed), "{name}");
    }
    assert_eq!(over(&session, "font.size"), Some(Reading::One("12".into())));
    // Something that is not of words reads as it always did.
    assert_eq!(over(&session, "fill"), Some(Reading::One("solid".into())));
    // All of it given one color, one alignment, one font: one each, and
    // the shape's own font is that font, as OmniGraffle keeps it.
    set(&mut session, &[1], "text.color", "#00AA00");
    set(&mut session, &[1], "text.align", "right");
    set(&mut session, &[1], "font", "Georgia");
    assert_eq!(
        over(&session, "text.color"),
        Some(Reading::One("#00AA00".into()))
    );
    assert_eq!(
        over(&session, "text.align"),
        Some(Reading::One("right".into()))
    );
    assert_eq!(over(&session, "font"), Some(Reading::One("Georgia".into())));
    assert_eq!(graphic(&session, 1).font.font.as_deref(), Some("Georgia"));
    // And the color: its words all made green, its text is green.
    let color = graphic(&session, 1)
        .font
        .color
        .as_ref()
        .map(diagrand_model::Color::hex);
    assert_eq!(color.as_deref(), Some("#00AA00"));
    let shape = graphic(&session, 1).as_shape().unwrap();
    assert_eq!(shape.text.alignment, diagrand_model::Alignment::Right);
}

#[test]
fn a_property_of_words_set_to_what_the_first_already_has_reaches_the_rest() {
    use diagrand_engine::properties::{Reading, read_over};
    // Centred, then left: "center" is what the first paragraph has already,
    // and the second must take it (the owner found it did not).
    let (document, _) = open("features/styled.graffle");
    let mut session = Session::new(document);
    let report = set(&mut session, &[1], "text.align", "center");
    assert_eq!(report.changes.len(), 1, "a change, and one to undo");
    assert_eq!(
        read_over("text.align", graphic(&session, 1)),
        Some(Reading::One("center".into()))
    );
    // So with a color the first word has and the red word has not.
    set(&mut session, &[1], "text.color", "#000000");
    assert_eq!(
        read_over("text.color", graphic(&session, 1)),
        Some(Reading::One("#000000".into()))
    );
    // And undone, it is as it was: Mixed.
    session.undo();
    assert_eq!(
        read_over("text.color", graphic(&session, 1)),
        Some(Reading::Mixed)
    );
}

#[test]
fn a_shape_whose_words_are_all_taken_away_keeps_their_style() {
    use diagrand_text::attributed::AttributedText;
    let mut session = session();
    // White bold words, as a Dark shape's are.
    set(&mut session, &[3], "text.color", "#FFFFFF");
    set(&mut session, &[3], "font", "HelveticaNeue-Bold");
    // Typed away to nothing in the window, and the typing ended.
    session
        .apply(&Command::SetRichText {
            canvas: 0,
            graphic: 3,
            text: AttributedText::plain(""),
        })
        .unwrap();
    assert_eq!(read(&session, 3, "text").as_deref(), Some(""));
    // The shape keeps their style as its own, which words begin in again.
    assert_eq!(read(&session, 3, "text.color").as_deref(), Some("#FFFFFF"));
    assert_eq!(
        read(&session, 3, "font").as_deref(),
        Some("HelveticaNeue-Bold")
    );
}

#[test]
fn a_label_is_turned_as_its_orientation_says() {
    let mut session = session();
    // #9 is the label of #6, which runs straight down from the diamond
    // (140,260) to #3 (140,330): its direction is a quarter turn.
    let turn = |session: &Session| graphic(session, 9).rotation;
    assert_eq!(
        read(&session, 9, "label.turn").as_deref(),
        Some("horizontal")
    );
    assert_eq!(read(&session, 9, "label.angle"), None, "only at an angle");
    set(&mut session, &[9], "label.turn", "along");
    assert_eq!(turn(&session), 90.0);
    set(&mut session, &[9], "label.turn", "across");
    assert_eq!(
        turn(&session),
        0.0,
        "across a line going down, the right way up"
    );
    set(&mut session, &[9], "label.turn", "vertical");
    assert_eq!(turn(&session), 270.0, "reading upward");
    // An angle of its own, which the line moving does not change.
    set(&mut session, &[9], "label.turn", "angle");
    set(&mut session, &[9], "label.angle", "30");
    assert_eq!(turn(&session), 30.0);
    set(&mut session, &[3], "x", "300");
    assert_eq!(turn(&session), 30.0);
    // An angle to the line, which it keeps as the line turns.
    set(&mut session, &[9], "label.turn", "angle-to-line");
    set(&mut session, &[9], "label.angle", "45");
    assert_eq!(read(&session, 9, "label.angle").as_deref(), Some("45"));
    let canvas = &session.document().canvases[0];
    let line = graphic(&session, 6);
    let direction = diagrand_geom::route(line, canvas)
        .unwrap()
        .label_direction(0.5)
        .unwrap();
    let expected = ((direction + 45.0).rem_euclid(360.0) * 100.0).round() / 100.0;
    assert_eq!(turn(&session), expected);
    set(&mut session, &[3], "x", "60");
    assert_eq!(turn(&session), 135.0, "the line down again, 45 from it");
    // Written for OmniGraffle as a custom angle, the one it has now, with
    // Diagrand's own key in the label's UserInfo, as words, where
    // OmniGraffle keeps what it does not know; and not among the label's
    // Line keys, where it drops it.
    let root = session.document().to_plist();
    let sheet = root.as_dictionary().unwrap()["Sheets"].as_array().unwrap()[0]
        .as_dictionary()
        .unwrap()
        .clone();
    let written = sheet["GraphicsList"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|graphic| graphic.as_dictionary())
        .find(|graphic| graphic["ID"].as_signed_integer() == Some(9))
        .unwrap()
        .clone();
    assert_eq!(
        written["UserInfo"].as_dictionary().unwrap()["DiagrandAngleToLine"].as_string(),
        Some("45")
    );
    let on = written["Line"].as_dictionary().unwrap();
    assert!(!on.contains_key("DiagrandAngleToLine"));
    assert_eq!(on["RotationType"].as_signed_integer(), Some(4));
    let label = graphic(&session, 9)
        .as_shape()
        .unwrap()
        .label_of
        .clone()
        .unwrap();
    assert_eq!((label.orientation, label.relative), (4, Some(45.0)));
    // Read again, it is the same; and made a plain angle, the key is gone.
    let again = diagrand_model::Document::from_plist(&root)
        .unwrap()
        .document;
    let read = again.canvases[0].find(9).unwrap().as_shape().unwrap();
    assert_eq!(read.label_of.as_ref().unwrap().relative, Some(45.0));
    assert_eq!(again.to_plist(), root, "and written the same again");
    set(&mut session, &[9], "label.turn", "angle");
    let text = format!("{:?}", session.document().to_plist());
    assert!(!text.contains("DiagrandAngleToLine"), "{text}");
}

#[test]
fn what_is_said_of_a_document_is_kept_in_its_user_info() {
    let mut session = session();
    let say = |session: &mut Session, key: &str, words: &str| {
        session.apply(&Command::SetDocumentData {
            key: key.to_owned(),
            words: words.to_owned(),
        })
    };
    let report = say(&mut session, "kMDItemSubject", "Order flow").unwrap();
    assert_eq!(report.changes[0].property, "Subject");
    say(
        &mut session,
        "kMDItemKeywords",
        "orders, returns ,, billing",
    )
    .unwrap();
    let document = session.document();
    assert_eq!(
        document.data("kMDItemSubject").as_deref(),
        Some("Order flow")
    );
    assert_eq!(
        document.data("kMDItemKeywords").as_deref(),
        Some("orders, returns, billing")
    );
    // Written as OmniGraffle keeps them: a list as a list.
    let root = document.to_plist();
    let info = root.as_dictionary().unwrap()["UserInfo"]
        .as_dictionary()
        .unwrap();
    assert_eq!(info["kMDItemKeywords"].as_array().unwrap().len(), 3);
    // Nothing takes it away; one step to undo; an unknown key is refused.
    say(&mut session, "kMDItemSubject", "  ").unwrap();
    assert_eq!(session.document().data("kMDItemSubject"), None);
    session.undo();
    assert_eq!(
        session.document().data("kMDItemSubject").as_deref(),
        Some("Order flow")
    );
    assert!(say(&mut session, "kMDItemNonsense", "x").is_err());
}
