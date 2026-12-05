//! The example document: as much of Diagrand as one document can show,
//! something to open in the window and play with. The window's New
//! Example Document opens it, untitled, and
//! `cargo run -p diagrand-cli --example showcase -- FILE` writes it.
//!
//! Everything in it is made by the engine's own commands, the ones the
//! window and the command-line tool issue, so it is also a worked example
//! of them. A command here that cannot be carried out is a mistake in
//! this file, and stops the program: a test makes it, so that the mistake
//! is seen before anyone else does.

use std::sync::Arc;

use diagrand_format::graffle::{Form, GraffleFile};
use diagrand_model::{CanvasSizing, Document, Point, Rect, Size};
use diagrand_text::attributed::{
    Alignment, AttributedText, CharacterAttributes, Color, ColorSpace, ParagraphAttributes,
};
use diagrand_text::rtf::read_attributed;

use crate::properties;
use crate::save::file_for;
use crate::session::{Axis, Command, EndPlace, LayerSetting, Session};

/// The example document, as the file it would be written as: zipped, as
/// OmniGraffle writes one, so that it can carry a photograph (the owner's
/// wish, 4 December 2026); five canvases.
pub fn showcase() -> GraffleFile {
    // One canvas to begin with: a page with a grid that shows and that
    // things snap to.
    let mut document = Document::new();
    document.creator = Some("Diagrand".to_owned());
    document.modifier = Some("Diagrand".to_owned());
    {
        let canvas = Arc::make_mut(&mut document.canvases[0]);
        canvas.name = "Shapes and styles".to_owned();
        canvas.size = Some(Size::new(1000.0, 760.0));
        canvas.set_sizing(CanvasSizing::Fixed);
        canvas.grid.spacing = Some(10.0);
        canvas.grid.snaps = true;
        canvas.grid.visible = true;
    }
    let mut data = document.to_plist();
    if let Some(root) = data.as_dictionary_mut() {
        root.insert("FileType".into(), "zipped".into());
    }
    // The one image, carried beside the document as OmniGraffle carries
    // one: a shape names it by number, and image 1 is `image1.jpg`.
    let original = GraffleFile {
        data,
        resources: [(PHOTOGRAPH_FILE.to_owned(), PHOTOGRAPH.to_vec())].into(),
        form: Form::ZIPPED,
    };
    let mut make = Maker {
        session: Session::new(document),
    };

    shapes_and_styles(&mut make);
    lines_and_connections(&mut make);
    layers(&mut make);
    words_and_arranging(&mut make);
    let earth = equations_and_a_group(&mut make);

    // The third canvas has no page of its own: it is as large as what is
    // on it. No command says so yet, so it is said here.
    let mut document = Document::clone(make.session.document());
    {
        let canvas = Arc::make_mut(&mut document.canvases[2]);
        canvas.set_sizing(CanvasSizing::Flexible);
        canvas.grid.visible = false;
    }
    // The canvas of equations and a group is made last, from the commands
    // the others are made of, and shown first (the owner's wish, 4 December
    // 2026). No command moves a canvas yet, so it is moved here.
    let made_last = document.canvases.remove(4);
    document.canvases.insert(0, made_last);
    // And a photograph in a heart: no command gives a shape an image
    // yet, so it is given here.
    document.images = vec![PHOTOGRAPH_FILE.to_owned()];
    Arc::make_mut(&mut document.canvases[0]).modify(earth, |graphic| {
        if let diagrand_model::GraphicKind::Shape(shape) = &mut graphic.kind {
            shape.image = Some(1);
        }
    });
    file_for(&original, &document)
}

/// The photograph on the first canvas, in a heart: the Earth from Apollo 17, a work of
/// NASA in the public domain (`assets/README.md`).
const PHOTOGRAPH: &[u8] = include_bytes!("../assets/earth.jpg");
const PHOTOGRAPH_FILE: &str = "image1.jpg";

/// A session, and short ways of saying the commands the document is made
/// of. A command that cannot be carried out stops the program: this is a
/// script, and a mistake in it should be seen.
pub(crate) struct Maker {
    pub(crate) session: Session,
}

impl Maker {
    /// Carries out a command and returns the IDs of what it made.
    pub(crate) fn run(&mut self, command: Command) -> Vec<i64> {
        let report = self
            .session
            .apply(&command)
            .unwrap_or_else(|error| panic!("{error}: {command:?}"));
        report
            .changes
            .iter()
            .filter(|change| change.property == "created")
            .filter_map(|change| change.graphic)
            .collect()
    }

    pub(crate) fn shape(
        &mut self,
        canvas: usize,
        kind: &str,
        at: (f64, f64, f64, f64),
        words: &str,
    ) -> i64 {
        self.run(Command::AddShape {
            canvas,
            shape: kind.to_owned(),
            bounds: Rect::new(at.0, at.1, at.2, at.3),
            name: None,
            text: (!words.is_empty()).then(|| words.to_owned()),
        })[0]
    }

    /// Gives graphics properties by name, as `diagrand set` does.
    pub(crate) fn set(&mut self, canvas: usize, graphics: &[i64], settings: &[(&str, &str)]) {
        for (name, value) in settings {
            let property = properties::find(name).unwrap_or_else(|| panic!("no property {name}"));
            let value = property
                .parse(value)
                .unwrap_or_else(|why| panic!("{name}={value}: {why}"));
            self.run(Command::Set {
                canvas,
                graphics: graphics.to_vec(),
                property: (*name).to_owned(),
                value,
            });
        }
    }

    fn words(&mut self, canvas: usize, at: (f64, f64), words: &str) -> i64 {
        self.run(Command::AddText {
            canvas,
            at: Point::new(at.0, at.1),
            size: None,
            text: words.to_owned(),
            name: None,
        })[0]
    }

    /// Joins two shapes with a line, which may have a label, and returns
    /// the line.
    fn join(&mut self, canvas: usize, tail: i64, head: i64, label: Option<&str>) -> i64 {
        self.run(Command::Connect {
            canvas,
            tail,
            head,
            label: label.map(str::to_owned),
            tail_magnet: None,
            head_magnet: None,
        })[0]
    }

    /// The label a line was made with.
    fn label_of(&self, canvas: usize, line: i64) -> i64 {
        self.session.document().canvases[canvas]
            .graphics()
            .find(|graphic| {
                graphic
                    .as_shape()
                    .and_then(|shape| shape.label_of.as_ref())
                    .is_some_and(|label| label.line == line)
            })
            .map(|label| label.id)
            .unwrap_or_else(|| panic!("#{line} has no label"))
    }

    fn layer(&mut self, canvas: usize, name: &str) {
        self.run(Command::AddLayer {
            canvas,
            name: Some(name.to_owned()),
        });
    }

    fn treat_layer(&mut self, canvas: usize, layer: usize, to: LayerSetting) {
        self.run(Command::SetLayer { canvas, layer, to });
    }

    /// Gives some of a shape's words a style of their own, as
    /// `diagrand style` does: every place `words` are, keeping the rest.
    fn style(
        &mut self,
        canvas: usize,
        graphic: i64,
        words: &str,
        change: impl Fn(&mut CharacterAttributes),
    ) {
        let mut rich = self.words_of(canvas, graphic);
        let places: Vec<_> = rich
            .text
            .match_indices(words)
            .map(|(at, found)| at..at + found.len())
            .collect();
        assert!(!places.is_empty(), "#{graphic} has no {words:?}");
        for place in places {
            rich.restyle(place, &change);
        }
        self.run(Command::SetRichText {
            canvas,
            graphic,
            text: rich,
        });
    }

    /// Sets the paragraph that holds `words` as `change` says.
    fn paragraph(
        &mut self,
        canvas: usize,
        graphic: i64,
        words: &str,
        change: impl Fn(&mut ParagraphAttributes),
    ) {
        let mut rich = self.words_of(canvas, graphic);
        let at = rich
            .text
            .find(words)
            .unwrap_or_else(|| panic!("#{graphic} has no {words:?}"));
        rich.restyle_paragraphs(at..at + words.len(), change);
        self.run(Command::SetRichText {
            canvas,
            graphic,
            text: rich,
        });
    }

    /// A shape's words with all their styles.
    fn words_of(&self, canvas: usize, graphic: i64) -> AttributedText {
        let rtf = self.session.document().canvases[canvas]
            .find(graphic)
            .and_then(|found| found.as_shape())
            .and_then(|shape| shape.text.rtf.clone())
            .unwrap_or_else(|| panic!("#{graphic} has no words"));
        read_attributed(&rtf).attributed
    }
}

/// The first canvas: outlines, fills, strokes, shadows and words.
fn shapes_and_styles(make: &mut Maker) {
    const C: usize = 0;
    // A layer behind everything for the headings, and one for the shapes.
    make.treat_layer(C, 0, LayerSetting::Name("Headings".to_owned()));
    let title = make.words(C, (40.0, 14.0), "Shapes and styles");
    make.set(C, &[title], &[("font.size", "28")]);
    for (y, heading) in [
        (80.0, "Outlines"),
        (220.0, "Fills"),
        (360.0, "Strokes"),
        (500.0, "Shadows"),
        (640.0, "Words"),
    ] {
        let heading = make.words(C, (40.0, y - 24.0), heading);
        make.set(
            C,
            &[heading],
            &[("font.size", "13"), ("text.color", "#666666")],
        );
    }
    make.layer(C, "Shapes");
    let across = |column: usize| 40.0 + column as f64 * 135.0;

    // Outlines, each filled with a color of its own.
    for (column, (kind, color)) in [
        ("Rectangle", "#F4CCCC"),
        ("RoundRect", "#FCE5CD"),
        ("Circle", "#FFF2CC"),
        ("Diamond", "#D9EAD3"),
        ("Hexagon", "#CFE2F3"),
        ("Cloud", "#D9D2E9"),
        ("Cylinder", "#EAD1DC"),
    ]
    .into_iter()
    .enumerate()
    {
        // A hexagon leaves its words less room than its name needs.
        let words = if kind == "Hexagon" { "Hex" } else { kind };
        let shape = make.shape(C, kind, (across(column), 80.0, 110.0, 80.0), words);
        make.set(C, &[shape], &[("fill.color", color), ("font.size", "12")]);
    }

    // Fills: none, one color, two colors along a line or from a middle,
    // and colors that let what is behind them show.
    let none = make.shape(C, "Rectangle", (across(0), 220.0, 110.0, 80.0), "No fill");
    make.set(C, &[none], &[("fill", "none")]);
    let solid = make.shape(C, "Rectangle", (across(1), 220.0, 110.0, 80.0), "Solid");
    make.set(C, &[solid], &[("fill.color", "#6FA8DC")]);
    let linear = make.shape(C, "Rectangle", (across(2), 220.0, 110.0, 80.0), "Linear");
    make.set(
        C,
        &[linear],
        &[
            ("fill", "linear"),
            ("fill.color", "#FFD966"),
            ("fill.color2", "#E06666"),
            ("fill.angle", "90"),
        ],
    );
    let radial = make.shape(C, "Circle", (across(3), 220.0, 110.0, 80.0), "Radial");
    make.set(
        C,
        &[radial],
        &[
            ("fill", "radial"),
            ("fill.color", "#FFFFFF"),
            ("fill.color2", "#93C47D"),
        ],
    );
    // Three circles that overlap, each half showing through.
    for (place, color) in [
        ((across(4) + 10.0, 215.0), "#FF000080"),
        ((across(4) + 60.0, 215.0), "#00AA0080"),
        ((across(4) + 35.0, 250.0), "#0000FF80"),
    ] {
        let circle = make.shape(C, "Circle", (place.0, place.1, 70.0, 70.0), "");
        make.set(C, &[circle], &[("fill.color", color), ("stroke", "none")]);
    }
    let see = make.words(C, (across(5) + 30.0, 250.0), "50% alpha");
    make.set(C, &[see], &[("font.size", "12")]);

    // Strokes: how wide, what color, dashed, none, and rounded corners.
    for (column, (words, settings)) in [
        ("1 point", vec![("stroke.width", "1")]),
        (
            "3 points",
            vec![("stroke.width", "3"), ("stroke.color", "#CC0000")],
        ),
        (
            "6 points",
            vec![("stroke.width", "6"), ("stroke.color", "#3D85C6")],
        ),
        ("Dashed", vec![("stroke.width", "2"), ("stroke.dash", "1")]),
        ("Dotted", vec![("stroke.width", "2"), ("stroke.dash", "5")]),
        (
            "No stroke",
            vec![("stroke", "none"), ("fill.color", "#D9D9D9")],
        ),
        (
            "Rounded",
            vec![("stroke.corner", "20"), ("stroke.width", "2")],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let shape = make.shape(C, "Rectangle", (across(column), 360.0, 110.0, 80.0), words);
        make.set(C, &[shape], &settings);
        make.set(C, &[shape], &[("font.size", "12")]);
    }

    // Shadows: the usual one, a soft colored one, a sharp one, none, and
    // one under a shape that is turned.
    for (column, (words, settings)) in [
        ("Shadow", vec![("shadow", "yes")]),
        (
            "Soft blue",
            vec![
                ("shadow", "yes"),
                ("shadow.color", "#3366FFB0"),
                ("shadow.blur", "14"),
                ("shadow.x", "6"),
                ("shadow.y", "8"),
            ],
        ),
        (
            "Sharp",
            vec![
                ("shadow", "yes"),
                ("shadow.blur", "0"),
                ("shadow.x", "6"),
                ("shadow.y", "6"),
            ],
        ),
        ("No shadow", vec![("shadow", "no")]),
        (
            "Turned",
            vec![
                ("shadow", "yes"),
                ("rotation", "-12"),
                ("fill.color", "#FFE599"),
            ],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let shape = make.shape(C, "RoundRect", (across(column), 500.0, 110.0, 80.0), words);
        make.set(
            C,
            &[shape],
            &[("fill.color", "#FFFFFF"), ("font.size", "12")],
        );
        make.set(C, &[shape], &settings);
    }
    let star = make.shape(C, "Heart", (across(5) + 10.0, 495.0, 90.0, 90.0), "");
    make.set(
        C,
        &[star],
        &[
            ("fill.color", "#E06666"),
            ("stroke", "none"),
            ("shadow", "yes"),
            ("shadow.blur", "8"),
        ],
    );

    // Words: where they sit in their shape, how large, what color.
    for (column, (words, settings)) in [
        ("Left", vec![("text.align", "left")]),
        ("Center", vec![("text.align", "center")]),
        ("Right", vec![("text.align", "right")]),
        ("Top", vec![("text.placement", "top")]),
        ("Bottom", vec![("text.placement", "bottom")]),
        ("Big", vec![("font.size", "30")]),
        ("Red", vec![("text.color", "#CC0000"), ("font.size", "20")]),
    ]
    .into_iter()
    .enumerate()
    {
        let shape = make.shape(C, "Rectangle", (across(column), 640.0, 110.0, 80.0), words);
        make.set(C, &[shape], &[("font.size", "14")]);
        make.set(C, &[shape], &settings);
    }
}

/// The second canvas: lines of each kind, arrowheads, labels, a group,
/// and layers that are hidden and locked.
fn lines_and_connections(make: &mut Maker) {
    const C: usize = 1;
    make.run(Command::AddCanvas {
        name: Some("Lines and connections".to_owned()),
        like: Some(0),
    });
    make.treat_layer(C, 0, LayerSetting::Name("Flow".to_owned()));
    let title = make.words(C, (40.0, 14.0), "Lines and connections");
    make.set(C, &[title], &[("font.size", "28")]);

    // A small flow chart, joined by a line of each kind.
    let start = make.shape(C, "Circle", (90.0, 90.0, 100.0, 70.0), "Start");
    let check = make.shape(C, "Diamond", (70.0, 230.0, 140.0, 90.0), "Valid?");
    let save = make.shape(C, "RoundRect", (60.0, 400.0, 160.0, 60.0), "Save");
    let fail = make.shape(C, "Rectangle", (320.0, 245.0, 150.0, 60.0), "Show error");
    let retry = make.shape(C, "Hexagon", (320.0, 95.0, 150.0, 60.0), "Try again");
    make.set(C, &[start], &[("fill.color", "#D9EAD3")]);
    make.set(C, &[check], &[("fill.color", "#FFF2CC")]);
    make.set(C, &[save], &[("fill.color", "#CFE2F3"), ("shadow", "yes")]);
    make.set(C, &[fail], &[("fill.color", "#F4CCCC")]);
    make.set(C, &[retry], &[("fill.color", "#FCE5CD")]);
    make.join(C, start, check, None);
    make.join(C, check, save, Some("yes"));
    let no = make.join(C, check, fail, Some("no"));
    make.set(
        C,
        &[no],
        &[("stroke.color", "#990000"), ("stroke.width", "2")],
    );
    let up = make.join(C, fail, retry, Some("curved"));
    make.set(C, &[up], &[("line.type", "curved")]);
    let back = make.join(C, retry, start, Some("square"));
    make.set(
        C,
        &[back],
        &[("line.type", "orthogonal"), ("stroke.dash", "1")],
    );

    // Lines that join nothing: straight, bent through a point, and wide.
    let bent = make.run(Command::AddLine {
        canvas: C,
        points: vec![
            Point::new(60.0, 540.0),
            Point::new(160.0, 500.0),
            Point::new(260.0, 560.0),
            Point::new(360.0, 510.0),
        ],
        name: None,
    })[0];
    make.set(
        C,
        &[bent],
        &[
            ("stroke.width", "4"),
            ("stroke.color", "#6AA84F"),
            ("head", "FilledArrow"),
            ("tail", "FilledBall"),
        ],
    );
    let wave = make.run(Command::AddLine {
        canvas: C,
        points: vec![
            Point::new(60.0, 640.0),
            Point::new(160.0, 600.0),
            Point::new(260.0, 680.0),
            Point::new(360.0, 620.0),
        ],
        name: None,
    })[0];
    make.set(
        C,
        &[wave],
        &[
            ("line.type", "curved"),
            ("stroke.width", "3"),
            ("stroke.color", "#674EA7"),
            ("stroke.dash", "2"),
        ],
    );

    // Two shapes made one group, and three that overlap, to put in order.
    let one = make.shape(C, "Rectangle", (60.0, 700.0, 70.0, 40.0), "A");
    let two = make.shape(C, "Circle", (140.0, 700.0, 40.0, 40.0), "B");
    make.set(
        C,
        &[one, two],
        &[("fill.color", "#B6D7A8"), ("font.size", "12")],
    );
    make.run(Command::Group {
        canvas: C,
        graphics: vec![one, two],
        name: Some("pair".to_owned()),
    });
    for (step, color) in ["#EA9999", "#F9CB9C", "#FFE599"].into_iter().enumerate() {
        let square = make.shape(
            C,
            "Rectangle",
            (
                240.0 + step as f64 * 30.0,
                690.0 + step as f64 * 10.0,
                70.0,
                40.0,
            ),
            "",
        );
        make.set(C, &[square], &[("fill.color", color), ("shadow", "yes")]);
    }

    // A layer of arrowheads: a line for each of a dozen, named.
    make.layer(C, "Arrowheads");
    for (row, head) in [
        "FilledArrow",
        "Arrow",
        "StickArrow",
        "SharpArrow",
        "FilledBall",
        "Ball",
        "FilledDiamond",
        "Diamond",
        "FilledBox",
        "Bar",
        "CrowsFeet",
        "UMLInheritance",
    ]
    .into_iter()
    .enumerate()
    {
        let y = 100.0 + row as f64 * 52.0;
        let line = make.run(Command::AddLine {
            canvas: C,
            points: vec![Point::new(560.0, y), Point::new(760.0, y)],
            name: None,
        })[0];
        make.set(C, &[line], &[("head", head), ("stroke.width", "2")]);
        let name = make.words(C, (780.0, y - 12.0), head);
        make.set(C, &[name], &[("font.size", "12")]);
    }

    // A layer that is locked, with a frame round the arrowheads that
    // cannot be moved by mistake; and one that is hidden.
    make.layer(C, "Frame");
    let frame = make.shape(C, "Rectangle", (530.0, 70.0, 430.0, 660.0), "");
    make.set(
        C,
        &[frame],
        &[
            ("fill", "none"),
            ("stroke.color", "#999999"),
            ("stroke.dash", "1"),
            ("stroke.corner", "12"),
        ],
    );
    make.treat_layer(C, 0, LayerSetting::Locked(true));
    make.layer(C, "Notes");
    let note = make.shape(
        C,
        "Sticky",
        (380.0, 380.0, 130.0, 110.0),
        "You found the hidden layer",
    );
    make.set(
        C,
        &[note],
        &[
            ("fill.color", "#FFF2A8"),
            ("font.size", "12"),
            ("shadow", "yes"),
        ],
    );
    make.treat_layer(C, 0, LayerSetting::Visible(false));
    // What is drawn next goes on the layer of the flow chart.
    make.treat_layer(C, 3, LayerSetting::Active);
}

/// The third canvas: three layers that overlap, one that is empty, and no
/// page, so that the canvas is as large as what is on it.
fn layers(make: &mut Maker) {
    const C: usize = 2;
    make.run(Command::AddCanvas {
        name: Some("Layers".to_owned()),
        like: Some(0),
    });
    make.treat_layer(C, 0, LayerSetting::Name("Red".to_owned()));
    for (layer, (name, color, place)) in [
        ("Red", "#E0666699", (100.0, 80.0)),
        ("Green", "#6AA84F99", (220.0, 80.0)),
        ("Blue", "#3D85C699", (160.0, 180.0)),
    ]
    .into_iter()
    .enumerate()
    {
        if layer > 0 {
            make.layer(C, name);
        }
        let circle = make.shape(C, "Circle", (place.0, place.1, 200.0, 200.0), name);
        make.set(
            C,
            &[circle],
            &[
                ("fill.color", color),
                ("stroke", "none"),
                ("font.size", "18"),
                ("text.color", "#FFFFFF"),
            ],
        );
    }
    let hint = make.words(
        C,
        (100.0, 400.0),
        "Hide, lock and reorder these layers in the sidebar",
    );
    make.set(
        C,
        &[hint],
        &[("font.size", "13"), ("text.color", "#666666")],
    );
    make.layer(C, "Empty");
}

/// The fourth canvas: words of several styles, a line drawn a point at a
/// time with labels placed along it and beside it, and shapes made the
/// same width and spaced evenly.
fn words_and_arranging(make: &mut Maker) {
    const C: usize = 3;
    make.run(Command::AddCanvas {
        name: Some("Words and arranging".to_owned()),
        like: Some(0),
    });
    make.treat_layer(C, 0, LayerSetting::Name("Everything".to_owned()));
    let title = make.words(C, (40.0, 14.0), "Words and arranging");
    make.set(C, &[title], &[("font.size", "28")]);

    // Words of several styles in one shape: a heading, words bold,
    // italic, red, big and underlined, and a paragraph set at the right.
    // Setting the shape's font or size in the inspector keeps them.
    let styled = make.shape(
        C,
        "RoundRect",
        (40.0, 80.0, 440.0, 190.0),
        "Words of several styles\n\
         A bold word, an italic one, a red one, a big one and an underlined one, \
         all in one shape.\n\
         This paragraph is set at the right.",
    );
    make.set(
        C,
        &[styled],
        &[
            ("fill.color", "#FFF2CC"),
            ("font.size", "15"),
            ("text.align", "left"),
        ],
    );
    make.style(C, styled, "Words of several styles", |a| {
        a.bold = true;
        a.size = Some(20.0);
    });
    make.style(C, styled, "bold", |a| a.bold = true);
    make.style(C, styled, "italic", |a| a.italic = true);
    make.style(C, styled, "red", |a| {
        a.color = Some(Color {
            red: 0.8,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
            space: ColorSpace::Srgb,
        })
    });
    make.style(C, styled, "big", |a| a.size = Some(24.0));
    make.style(C, styled, "underlined", |a| a.underline = true);
    make.paragraph(C, styled, "This paragraph", |p| {
        p.alignment = Alignment::Right
    });

    // A line drawn as the line tool draws it a click at a time: from one
    // shape, round through two points, to another. Its labels were typed
    // on it with the text tool: one half way along it, one a quarter of
    // the way and moved off to the side (the inspector's Label part).
    let from = make.shape(C, "Rectangle", (40.0, 330.0, 120.0, 60.0), "From");
    let to = make.shape(C, "Rectangle", (360.0, 330.0, 120.0, 60.0), "To");
    make.set(C, &[from, to], &[("fill.color", "#D9EAD3")]);
    let around = make.run(Command::DrawLine {
        canvas: C,
        tail: EndPlace::On(from),
        via: vec![Point::new(100.0, 470.0), Point::new(420.0, 470.0)],
        head: EndPlace::On(to),
    })[0];
    make.set(C, &[around], &[("stroke.width", "2")]);
    let label = |words: &str| {
        AttributedText::uniform(
            words,
            CharacterAttributes {
                size: Some(12.0),
                ..CharacterAttributes::default()
            },
            ParagraphAttributes {
                alignment: Alignment::Center,
                ..ParagraphAttributes::default()
            },
        )
    };
    let middle = make.run(Command::AddLabel {
        canvas: C,
        line: around,
        position: 0.5,
        size: None,
        text: label("drawn a point at a time"),
    })[0];
    // On the line, a label wants a fill, or the line runs through its words.
    make.set(
        C,
        &[middle],
        &[("fill", "solid"), ("fill.color", "#FFFFFF")],
    );
    let aside = make.run(Command::AddLabel {
        canvas: C,
        line: around,
        position: 0.2,
        size: None,
        text: label("beside the line"),
    })[0];
    make.set(C, &[aside], &[("label.offset", "-14")]);

    // Three shapes of different widths, with lines between them, made the
    // same width as the widest and spaced evenly down: the top one's top
    // and the bottom one's bottom stay, and the lines are not counted.
    let column = [
        make.shape(C, "Rectangle", (620.0, 80.0, 100.0, 50.0), "Narrow"),
        make.shape(C, "Rectangle", (590.0, 170.0, 160.0, 50.0), "The widest"),
        make.shape(C, "Rectangle", (640.0, 360.0, 60.0, 50.0), "Thin"),
    ];
    make.set(C, &column, &[("fill.color", "#CFE2F3")]);
    let mut chosen = column.to_vec();
    chosen.push(make.join(C, column[0], column[1], None));
    chosen.push(make.join(C, column[1], column[2], None));
    make.run(Command::MatchSize {
        canvas: C,
        graphics: chosen.clone(),
        axis: Axis::Across,
    });
    make.run(Command::Distribute {
        canvas: C,
        graphics: chosen,
        axis: Axis::Down,
        gap: None,
    });
    let note = make.words(
        C,
        (560.0, 430.0),
        "Made the same width, and spaced evenly down",
    );
    make.set(
        C,
        &[note],
        &[("font.size", "13"), ("text.color", "#666666")],
    );
}

/// The fifth canvas, a small diagram (the owner's wishes, 4 December 2026):
/// shapes whose words are equations, an integral among them and one shape
/// turned 45°, beside one with ordinary words, joined by a line of each
/// kind, straight, curved and square; and a group of squares with words in
/// them; and a heart that a photograph is to fill, whose ID it returns.
fn equations_and_a_group(make: &mut Maker) -> i64 {
    const C: usize = 4;
    make.run(Command::AddCanvas {
        name: Some("Equations and a group".to_owned()),
        like: Some(0),
    });
    make.treat_layer(C, 0, LayerSetting::Name("Diagram".to_owned()));
    let title = make.words(C, (40.0, 14.0), "Equations and a group");
    // Every size on this canvas is 1.3 times what it was first (the
    // owner's wish, 4 December 2026), to the nearest half point, which is
    // as finely as RTF says a size.
    make.set(C, &[title], &[("font.size", "36.5")]);

    // Three shapes whose words are LaTeX, drawn as mathematics.
    let equation = |make: &mut Maker, kind: &str, at, latex: &str, fill: &str| {
        let shape = make.shape(C, kind, at, latex);
        make.set(
            C,
            &[shape],
            &[
                ("font.size", "23.5"),
                ("fill.color", fill),
                ("equation", "yes"),
            ],
        );
        shape
    };
    let sides = equation(
        make,
        "RoundRect",
        (60.0, 110.0, 250.0, 90.0),
        r"$a^2 + b^2 = c^2$",
        "#D9EAD3",
    );
    let hypotenuse = equation(
        make,
        "RoundRect",
        (480.0, 110.0, 250.0, 90.0),
        r"$c = \sqrt{a^2 + b^2}$",
        "#CFE2F3",
    );
    // Ordinary words, beside the equations, some of them bold, italic and
    // underlined (the owner's wish, 4 December 2026).
    let angle = make.shape(
        C,
        "Rectangle",
        (480.0, 320.0, 300.0, 130.0),
        "Ordinary words in a shape: some bold, some italic, and some underlined",
    );
    make.set(
        C,
        &[angle],
        &[("font.size", "21"), ("fill.color", "#FFF2CC")],
    );
    make.style(C, angle, "some bold", |a| a.bold = true);
    make.style(C, angle, "some italic", |a| a.italic = true);
    make.style(C, angle, "some underlined", |a| a.underline = true);
    // An integral, in a shape turned 45°: the equation turns with it.
    let area = equation(
        make,
        "Circle",
        (180.0, 330.0, 250.0, 110.0),
        r"$\int_0^a x\,dx = \frac{a^2}{2}$",
        "#FCE5CD",
    );
    make.set(C, &[area], &[("rotation", "45")]);

    // A line of each kind between them.
    let straight = make.join(C, sides, hypotenuse, Some("straight"));
    let curved = make.join(C, hypotenuse, angle, Some("curved"));
    make.set(C, &[curved], &[("line.type", "curved")]);
    make.run(Command::SetLineVia {
        canvas: C,
        line: curved,
        via: vec![Point::new(800.0, 270.0)],
    });
    let square = make.join(C, sides, area, Some("square"));
    make.set(C, &[square], &[("line.type", "orthogonal")]);
    make.set(
        C,
        &[straight, curved, square],
        &[("stroke.width", "2"), ("stroke.color", "#434343")],
    );
    // So that the lines do not run through their words (the owner's wish,
    // 4 December 2026): one label on a white ground, which hides the line
    // under it; the others moved off their lines, to the left of the way
    // each runs (the square line's bar runs to the right, so above it; the
    // curved one runs down, so to the right of it, outside its bend).
    let labels = [straight, square, curved].map(|line| make.label_of(C, line));
    make.set(C, &labels, &[("font.size", "15.5")]);
    let on_white = make.label_of(C, straight);
    make.set(
        C,
        &[on_white],
        &[("fill", "solid"), ("fill.color", "#FFFFFF")],
    );
    let above = make.label_of(C, square);
    make.set(C, &[above], &[("label.offset", "14")]);
    let beside = make.label_of(C, curved);
    make.set(C, &[beside], &[("label.offset", "36")]);

    // Four squares with words in them, an alignment chart (the owner's
    // words, 4 December 2026), made one group, and the diagram joined to it.
    let mut squares = Vec::new();
    for (index, (words, fill)) in [
        ("Lawful-Good", "#B6D7A8"),
        ("Chaotic-Good", "#F9CB9C"),
        ("Lawful-Evil", "#A4C2F4"),
        ("Chaotic-Evil", "#EA9999"),
    ]
    .into_iter()
    .enumerate()
    {
        let (column, row) = ((index % 2) as f64, (index / 2) as f64);
        let square = make.shape(
            C,
            "Rectangle",
            // Touching, with no gap between them (the owner's wish).
            (195.0 + column * 110.0, 515.0 + row * 110.0, 110.0, 110.0),
            words,
        );
        make.set(C, &[square], &[("fill.color", fill), ("font.size", "18")]);
        squares.push(square);
    }
    let group = make.run(Command::Group {
        canvas: C,
        graphics: squares,
        name: Some("compass".to_owned()),
    })[0];
    let joined = make.join(C, area, group, None);
    make.set(
        C,
        &[joined],
        &[("stroke.dash", "1"), ("stroke.color", "#666666")],
    );

    // A small photograph in a heart (the owner's wishes, 4 December 2026),
    // given in `showcase`, with what it is under it, and a red line with a
    // head at each end from the ordinary words to it.
    let earth = make.shape(C, "Heart", (760.0, 500.0, 170.0, 170.0), "");
    make.set(
        C,
        &[earth],
        &[("stroke.width", "2"), ("stroke.color", "#434343")],
    );
    let both_ways = make.join(C, angle, earth, None);
    make.set(
        C,
        &[both_ways],
        &[
            ("stroke.color", "#CC0000"),
            ("stroke.width", "2"),
            ("head", "FilledArrow"),
            ("tail", "FilledArrow"),
        ],
    );
    let caption = make.words(C, (745.0, 680.0), "The Earth, from Apollo 17");
    make.set(
        C,
        &[caption],
        &[("font.size", "15.5"), ("text.color", "#666666")],
    );
    earth
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_is_made_and_reads_back_whole() {
        let file = showcase();
        let read = Document::from_plist(&file.data).expect("a document");
        let names: Vec<&str> = read
            .document
            .canvases
            .iter()
            .map(|canvas| canvas.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "Equations and a group",
                "Shapes and styles",
                "Lines and connections",
                "Layers",
                "Words and arranging",
            ]
        );
        // The first, made last: equations in shapes, a line of each kind, and a group
        // of four squares with words in them.
        let fifth = &read.document.canvases[0];
        let equations = fifth
            .graphics()
            .filter(|graphic| graphic.as_shape().is_some_and(|shape| shape.equation))
            .count();
        assert_eq!(equations, 3);
        assert!(
            fifth
                .graphics()
                .any(|graphic| (graphic.rotation - 45.0).abs() < 1e-9),
            "a shape turned 45°"
        );
        let kinds: std::collections::BTreeSet<String> = fifth
            .graphics()
            .filter(|graphic| graphic.as_line().is_some())
            .filter_map(|graphic| properties::find("line.type")?.read(graphic))
            .collect();
        assert_eq!(
            kinds.into_iter().collect::<Vec<_>>(),
            ["curved", "orthogonal", "straight"]
        );
        let group = fifth
            .graphics()
            .find(|graphic| graphic.name.as_deref() == Some("compass"))
            .expect("the group");
        assert!(
            matches!(&group.kind, diagrand_model::GraphicKind::Group(group) if group.members.len() == 4)
        );
        assert!(
            read.document
                .canvases
                .iter()
                .all(|canvas| canvas.graphics().count() > 0)
        );
        // And it is made the same each time.
        assert_eq!(showcase().data, file.data);
    }
}
