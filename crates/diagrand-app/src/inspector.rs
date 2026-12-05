//! The panel down the right of a window: how what is selected is drawn,
//! and the means to change it.

use super::*;

/// The titles of the inspector's parts, every one that folds: those of
/// the Object tab in their order, then those of the Canvas tab.
pub(crate) const PARTS: [&str; 23] = [
    "Brand",
    "Document Data",
    "Point",
    "Fill",
    "Stroke",
    "Shadow",
    "Shape",
    "Image",
    "Line",
    "Label",
    "Font",
    "Text Position",
    "Geometry",
    "Alignment",
    "Connections",
    "Object Data",
    "Canvas Size",
    "Units",
    "Background",
    "Grid",
    "Guides",
    "Diagram Layout",
    "Canvas Data",
];

/// The panel that says how what is selected is drawn, and changes it: its
/// fill, its stroke, its line, its words. Each thing in it runs
/// [`Command::Set`], which is the engine's `set` by another road.
pub(crate) fn inspector(win: &Win, open: &Open) -> Box<xilem::AnyWidgetView<App, ()>> {
    let id = win.id;
    // What it says is what the window shows: a color being tried in the
    // picker is the color its field and its picker show.
    let canvas = &open.shown().canvases[open.canvas];
    // While a drawing tool is in hand, what it will draw.
    let selected: Vec<&Graphic> = win.inspected(canvas);
    let template = win.template().is_some();
    // What a property is now over what the inspector is about: its value
    // where everything has the same, and where not, Mixed, which shows no
    // value at all (no choice chosen, an empty field that says so).
    let read = |name: &str| -> Option<String> {
        win.reading(name, canvas)
            .and_then(|reading| reading.one().map(str::to_owned))
    };
    let has = |name: &str| win.reading(name, canvas).is_some();
    let one_of = |name: &'static str, options: &[(&'static str, &'static str)]| {
        choice(id, name, read(name).as_deref(), options)
    };
    // The kind of something, chosen from a pop-up beside its part's title,
    // there with the part folded too (the owner's wish, 3 December 2026).
    let kind = |name: &'static str, options: &[(&'static str, &'static str)], width: f64| {
        sized_box(one_of(name, options)).fixed_width(Length::const_px(width))
    };
    // A field for a number of what is selected, as wide as its room,
    // with a stepper beside it (the owner's design, 3 December 2026).
    let stepped = |name: &'static str, step: f64| {
        let mixed = matches!(win.reading(name, canvas), Some(properties::Reading::Mixed));
        stepped_field(
            win,
            name,
            read(name).unwrap_or_default(),
            if mixed { "Mixed" } else { "" },
            step,
            |name, by| Command::Set(name, Setting::Step(by)),
        )
    };
    // A color: a swatch, which opens the panel a color is chosen in
    // beside it, and a slider for how much of it shows, with the share in
    // words (the owner's design, 3 December 2026). Where what is selected
    // has several colors the swatch says Mixed and the slider shows none.
    let colors = |name: &'static str| {
        let now = match win.reading(name, canvas) {
            Some(properties::Reading::One(color)) => rgba(&color),
            _ => None,
        };
        color_row(id, name, now)
    };
    // A number with its name: a field and its stepper.
    let number = |title: &str, name: &'static str, step: f64| {
        has(name).then(|| {
            named(
                title,
                row(sized_box(stepped(name, step)).fixed_width(Length::const_px(NUMBER))),
            )
        })
    };
    // A tick for a property that is yes or no, with its words beside it,
    // wrapped: ticked only where everything selected says yes, and
    // ticking it says yes for all.
    let tick = |words: &'static str, name: &'static str| {
        has(name).then(|| {
            let on = read(name).as_deref() == Some("yes");
            row((
                xilem::view::checkbox("", on, move |app: &mut App, on: bool| {
                    let to = if on { "yes" } else { "no" };
                    app.run(id, Command::Set(name, Setting::To(to)));
                }),
                // Wrapped within the room beside the tick: OmniGraffle's
                // words are longer than the inspector is wide.
                sized_box(
                    label(words)
                        .line_break_mode(xilem::masonry::properties::LineBreaking::WordWrap),
                )
                .fixed_width(Length::const_px(ROOM - 34.0)),
            ))
        })
    };
    // Two numbers side by side, as a row of a table of four columns: each
    // name a letter set at the right of its column, each field filling
    // its own (the owner's design, 3 December 2026).
    let pair = |first: (&'static str, &'static str), second: (&'static str, &'static str)| {
        table_row(
            (first.0, stepped(first.1, 1.0)),
            (second.0, stepped(second.1, 1.0)),
        )
    };
    let what = match selected.as_slice() {
        [one] if template => match &one.kind {
            GraphicKind::Line(_) => "New lines".to_owned(),
            GraphicKind::Shape(shape) if shape.text_fit == diagrand_model::TextFit::ResizeBoth => {
                "New text".to_owned()
            }
            _ => "New shapes".to_owned(),
        },
        [] => "Nothing is selected".to_owned(),
        [one] => {
            let kind = match &one.kind {
                GraphicKind::Line(_) => "Line",
                GraphicKind::Group(_) => "Group",
                GraphicKind::Table(_) => "Table",
                GraphicKind::Shape(shape) if shape.label_of.is_some() => "Label",
                _ => "Shape",
            };
            format!("{kind} #{}", one.id)
        }
        several => format!("{} objects", several.len()),
    };
    // With points of a line chosen, which: "Line #5, point 2 of 4".
    let what = match (selected.as_slice(), open.points.as_slice()) {
        ([line], [point]) if !template => {
            let between = line
                .as_line()
                .map_or(0, |path| path.points.len().saturating_sub(2));
            format!("Line #{}, point {point} of {between}", line.id)
        }
        ([line], points) if !template && !points.is_empty() => {
            format!("Line #{}, {} points", line.id, points.len())
        }
        _ => what,
    };
    // What is selected, part by part, each part folding. A part is there
    // only if what is selected has what it is about.
    let fill = has("fill").then(|| {
        let shades = matches!(read("fill").as_deref(), Some("linear" | "radial"));
        let kind = kind(
            "fill",
            &[
                ("None", "none"),
                ("Solid", "solid"),
                ("Linear", "linear"),
                ("Radial", "radial"),
            ],
            SHORT_CHOICE,
        );
        folding_with(
            win,
            "Fill",
            Some(kind),
            (
                // A fill that shades goes from one color to a second, and
                // each is chosen the same way: from the squares, by its
                // hex, or with the picker.
                shades.then(|| label("From")),
                colors("fill.color"),
                shades.then(|| label("To")),
                shades.then(|| colors("fill.color2")),
                shades.then(|| number("Angle", "fill.angle", 15.0)),
            ),
        )
    });
    let stroke = has("stroke").then(|| {
        // A pop-up and not a checkbox: there will be more kinds of stroke
        // than a line and none (the owner, 3 December 2026).
        let kind = kind(
            "stroke",
            &[("None", "none"), ("Line", "single"), ("Double", "double")],
            SHORT_CHOICE,
        );
        folding_with(
            win,
            "Stroke",
            Some(kind),
            (
                colors("stroke.color"),
                number("Width", "stroke.width", 1.0),
                number("Dash", "stroke.dash", 1.0),
                // How its ends and its corners are drawn (4 December 2026).
                has("stroke.cap").then(|| {
                    named(
                        "Cap",
                        narrow(one_of(
                            "stroke.cap",
                            &[("Butt", "butt"), ("Round", "round"), ("Square", "square")],
                        )),
                    )
                }),
                has("stroke.join").then(|| {
                    named(
                        "Join",
                        narrow(one_of(
                            "stroke.join",
                            &[("Miter", "miter"), ("Round", "round"), ("Bevel", "bevel")],
                        )),
                    )
                }),
            ),
        )
    });
    // Whether there is a shadow is a checkbox beside the part's title, so
    // that it can be had or not with the part folded away, as it is to
    // begin with: the details seldom matter (the owner's wish, 3 December
    // 2026). Over things with and without, it is not ticked, and ticking
    // it gives them all one.
    let shadow = has("shadow").then(|| {
        let on = read("shadow").as_deref() == Some("yes");
        let tick = xilem::view::checkbox("", on, move |app: &mut App, on: bool| {
            let to = if on { "yes" } else { "no" };
            app.run(id, Command::Set("shadow", Setting::To(to)));
        });
        folding_with(
            win,
            "Shadow",
            Some(tick),
            (
                // Behind the whole layer, or only behind the object, as
                // OmniGraffle offers it.
                named(
                    "Behind",
                    narrow(one_of(
                        "shadow.behind",
                        &[("Layer", "layer"), ("Object", "object")],
                    )),
                ),
                number("Blur", "shadow.blur", 1.0),
                pair(("X", "shadow.x"), ("Y", "shadow.y")),
                colors("shadow.color"),
            ),
        )
    });
    let shape = has("shape").then(|| {
        folding(
            win,
            "Shape",
            (
                // With no name beside it, the part says what it is
                // (the owner's wish, 3 December 2026).
                row(sized_box({
                    // Every outline drawn by us, each with a picture; one
                    // that is not among them (a canvas's own, a Bezier) is
                    // shown first by its name and changes nothing.
                    let (outlines, names) = crate::choices::outlines();
                    let now = read("shape");
                    let mut choices = outlines.clone();
                    let mut names = names.clone();
                    let known = now.as_deref().and_then(|now| {
                        let now = if now == "Star" { "AdjustableStar" } else { now };
                        names.iter().position(|name| *name == now)
                    });
                    let chosen = match (&now, known) {
                        (Some(now), None) => {
                            choices.insert(0, diagrand_ui_kit::Choice::item(now.clone()));
                            names.insert(0, "");
                            Some(0)
                        }
                        _ => known,
                    };
                    popup_list(choices, chosen, move |app: &mut App, index| {
                        if let Some(name) = names.get(index).filter(|name| !name.is_empty()) {
                            app.run(id, Command::Set("shape", Setting::To(name)));
                        }
                    })
                    .label("shape")
                })
                .fixed_width(Length::const_px(OUTLINE_CHOICE))),
                number("Corner", "stroke.corner", 2.0),
            ),
        )
    });
    // An arrowhead, chosen from a list of them all with a picture of each.
    let arrow = |name: &'static str, at_tail: bool| {
        let (choices, names) = crate::choices::arrowheads(at_tail);
        let chosen = read(name).and_then(|now| {
            names
                .iter()
                .position(|known| known.eq_ignore_ascii_case(&now))
        });
        popup_list(choices.clone(), chosen, move |app: &mut App, index| {
            app.run(id, Command::Set(name, Setting::To(names[index])));
        })
        .label(name)
    };
    let line = has("line.type").then(|| {
        let kind = kind(
            "line.type",
            &[
                ("Straight", "straight"),
                ("Curved", "curved"),
                ("Square", "orthogonal"),
            ],
            LINE_CHOICE,
        );
        folding_with(
            win,
            "Line",
            Some(kind),
            (
                // A fifth wider than a choice beside a name (the owner's
                // wish, 3 December 2026), their short names given less.
                named_in(
                    "Head",
                    ARROW_NAME,
                    sized_box(arrow("head", false)).fixed_width(Length::const_px(ARROW_CHOICE)),
                ),
                // Each arrowhead's size under it, and a button to make the
                // line run the other way, as OmniGraffle's Line inspector
                // has them (4 December 2026).
                number("Size", "head.scale", 0.1),
                named_in(
                    "Tail",
                    ARROW_NAME,
                    sized_box(arrow("tail", true)).fixed_width(Length::const_px(ARROW_CHOICE)),
                ),
                number("Size", "tail.scale", 0.1),
                row(command_button(id, "Reverse", Command::Reverse)),
            ),
        )
    });
    let font = has("font.size").then(|| {
        folding(
            win,
            "Font",
            (
                // The family, with no name beside it, at the left
                // (the owner's wish, 3 December 2026).
                row(sized_box({
                    // The fonts used on the canvas, then every family this
                    // machine has; Mixed with several in force.
                    let used = crate::choices::used_on(canvas);
                    let brand: Vec<String> = win
                        .brand
                        .brand
                        .fonts
                        .iter()
                        .map(|font| font.chosen(&mut crate::choices::is_installed).0.to_owned())
                        .collect();
                    let (choices, names, chosen) =
                        crate::choices::fonts(read("font").as_deref(), &brand, &used);
                    popup_list(choices, chosen, move |app: &mut App, index| {
                        if let Some(name) = names.get(index).filter(|name| !name.is_empty()) {
                            app.run(id, Command::Set("font", Setting::To(name)));
                        }
                    })
                    .label("font")
                })
                .fixed_width(Length::const_px(FONT_CHOICE))),
                number("Size", "font.size", 1.0),
                // The space between letters and between lines (4 December
                // 2026).
                number("Kerning", "font.kerning", 0.5),
                number("Leading", "text.leading", 1.0),
                colors("text.color"),
                // Whether the words are an equation, LaTeX drawn as
                // mathematics (Plan/20, section 6). Over things with and
                // without, it is not ticked, and ticking it marks them all.
                has("equation").then(|| {
                    let on = read("equation").as_deref() == Some("yes");
                    // Ticked for one shape, it opens the panel the equation
                    // is edited in, beside the tick: what is wanted next
                    // nearly every time (the owner's wish, 4 December 2026).
                    // The press is heard after the tick has marked it.
                    let one = match selected.as_slice() {
                        [graphic] if !template && graphic.as_shape().is_some() => Some(graphic.id),
                        _ => None,
                    };
                    let tick = xilem::view::checkbox("", on, move |app: &mut App, on: bool| {
                        let to = if on { "yes" } else { "no" };
                        app.run(id, Command::Set("equation", Setting::To(to)));
                    });
                    // Heard over the whole row, so that the panel hangs
                    // beside the inspector, over the drawing.
                    press_watch(named("Equation", tick), move |app: &mut App, pressed| {
                        if !on && let Some(graphic) = one {
                            app.run(
                                id,
                                Command::EquationPanel(EquationDo::Open(graphic, pressed.place)),
                            );
                        }
                    })
                }),
            ),
        )
    });
    // As OmniGraffle's Text Position has it: pictures to press, where
    // ours had pop-up lists (the owner's wish, 5 December 2026). Where
    // the words lie down the shape and across it, in one row; then what
    // happens when they need more room than the shape has; whether they
    // wrap; and the room kept clear round them.
    let text_position = has("text.align").then(|| {
        folding(
            win,
            "Text Position",
            (
                flex_row((
                    icon_choice(
                        id,
                        "text.placement",
                        read("text.placement").as_deref(),
                        &[
                            (&icons::TEXT_TOP, "Text at Top", "top"),
                            (&icons::TEXT_MIDDLE, "Text in Middle", "middle"),
                            (&icons::TEXT_BOTTOM, "Text at Bottom", "bottom"),
                        ],
                    ),
                    icon_choice(
                        id,
                        "text.align",
                        read("text.align").as_deref(),
                        &[
                            (&icons::TEXT_LEFT, "Align Text Left", "left"),
                            (&icons::TEXT_CENTER, "Center Text", "center"),
                            (&icons::TEXT_RIGHT, "Align Text Right", "right"),
                            (&icons::TEXT_JUSTIFY, "Justify Text", "justify"),
                        ],
                    ),
                ))
                .gap(Length::const_px(BETWEEN_CHOICES)),
                has("text.fit").then(|| {
                    row(icon_choice(
                        id,
                        "text.fit",
                        read("text.fit").as_deref(),
                        &[
                            (&icons::FIT_OVERFLOW, "Overflow", "overflow"),
                            (&icons::FIT_CLIP, "Clip", "clip"),
                            (&icons::FIT_GROW, "Grow Taller to Fit", "grow"),
                            (&icons::FIT_FIT, "Resize to Fit", "fit"),
                            (&icons::FIT_FOLLOW, "Follow Shape's Outline", "follow"),
                        ],
                    ))
                }),
                tick("Wrap to Shape", "text.wrap"),
                has("text.padding.x").then(|| {
                    pictured_row(
                        (
                            &icons::PAD_SIDES,
                            "Side Margins",
                            stepped("text.padding.x", 1.0),
                        ),
                        (
                            &icons::PAD_ENDS,
                            "Top and Bottom Margins",
                            stepped("text.padding.y", 1.0),
                        ),
                    )
                }),
            ),
        )
    });
    // Where a label sits on its line: how far along it, and how far to
    // one side (the owner's request, 3 December 2026).
    // And how it is turned (the owner's design, 3 December 2026): one of
    // OmniGraffle's orientations, or an angle to the line that it keeps;
    // the two angles have a field and a slider for the angle.
    let label_place = has("label.offset").then(|| {
        let angled = matches!(
            read("label.turn").as_deref(),
            Some("angle" | "angle-to-line")
        );
        folding(
            win,
            "Label",
            (
                number("Offset", "label.offset", 1.0),
                // How far along, a slider from the tail to the head (the
                // owner's wish, 3 December 2026), tried as it is dragged.
                named("Along", {
                    let now = match win.reading("label.position", canvas) {
                        Some(properties::Reading::One(share)) => share.parse::<f64>().ok(),
                        _ => None,
                    };
                    sized_box(slider(now, move |app: &mut App, share, done| {
                        if let Some(win) = app.win(id) {
                            win.set_slid("label.position", share, done);
                        }
                    }))
                    .fixed_width(Length::const_px(BESIDE_NAME))
                }),
                // The whole of the row: its longest choice is long, and
                // each says what it is.
                row(sized_box(one_of(
                    "label.turn",
                    &[
                        ("Horizontal", "horizontal"),
                        ("Vertical", "vertical"),
                        ("Along the Line", "along"),
                        ("Across the Line", "across"),
                        ("At an Angle", "angle"),
                        ("At an Angle to the Line", "angle-to-line"),
                    ],
                ))
                .fixed_width(Length::const_px(ROOM))),
                angled.then(|| named("Angle", label_angle_row(win, canvas))),
            ),
        )
    });
    // A tool's style has no place or size.
    // Nor have lines alone (the owner's decision, 3 December 2026): their
    // X and Y are the corner of the box round their points, which is no
    // place on them, and moving a line attached at its ends moves only its
    // bends. With shapes beside them, all move together.
    let only_lines =
        !selected.is_empty() && selected.iter().all(|graphic| graphic.as_line().is_some());
    let geometry = (has("x") && !template && !only_lines).then(|| {
        folding(
            win,
            "Geometry",
            (
                pair(("X", "x"), ("Y", "y")),
                has("width").then(|| pair(("W", "width"), ("H", "height"))),
                has("rotation").then(|| named("Turn", turn_row(win, canvas))),
                // Turned over, as OmniGraffle's Geometry has it: a button
                // each way, dark where everything selected is turned over
                // that way, which pressing then undoes (5 December 2026;
                // ticks before). Its knob for the turn is not wanted (the
                // owner, the same day): the field and the slider stay.
                has("flip.horizontal").then(|| {
                    let flip = |glyph: Picture, says: &'static str, name: &'static str| {
                        let on = read(name).as_deref() == Some("yes");
                        icon_button(glyph, says, on, move |app: &mut App| {
                            let to = if on { "no" } else { "yes" };
                            app.run(id, Command::Set(name, Setting::To(to)));
                        })
                    };
                    named(
                        "Flip",
                        row((
                            flip(&icons::FLIP_ACROSS, "Flip Horizontally", "flip.horizontal"),
                            flip(&icons::FLIP_DOWN, "Flip Vertically", "flip.vertical"),
                        )),
                    )
                }),
            ),
        )
    });
    // The points chosen of a line: where they are, and the means to take
    // them out (the owner's design, 3 December 2026). First, since they
    // are what was chosen last; the line's own parts follow, and its
    // Geometry, which moves the whole line, is not offered meanwhile.
    let points_at = win.points_at().filter(|_| !template);
    let point_part = points_at.map(|(x, y)| {
        let count = open.points.len();
        let field = |name: &'static str, now: Option<f64>| {
            stepped_field(
                win,
                name,
                now.map_or_else(String::new, |value| {
                    format!("{}", (value * 100.0).round() / 100.0)
                }),
                if now.is_none() { "Mixed" } else { "" },
                1.0,
                Command::StepTyped,
            )
        };
        folding(
            win,
            "Point",
            (
                table_row(
                    ("X", field(WindowSetting::PointX.name(), x)),
                    ("Y", field(WindowSetting::PointY.name(), y)),
                ),
                row(command_button(
                    id,
                    if count == 1 {
                        "Delete Point"
                    } else {
                        "Delete Points"
                    },
                    Command::Delete,
                )),
            ),
        )
    });
    let geometry = geometry.filter(|_| points_at.is_none());
    // A shape's picture: choosing one, or taking it away, and how it
    // fills the shape (OmniGraffle's Image inspector; 4 December 2026).
    let image = (has("shape") && !template).then(|| {
        let pictured = has("image.sizing");
        let tiled_or_natural = matches!(read("image.sizing").as_deref(), Some("tiled" | "natural"));
        folding(
            win,
            "Image",
            (
                row((
                    xilem::view::button(label("Choose…"), move |app: &mut App| {
                        app.run(id, Command::Picture(PictureDo::Choose));
                    }),
                    xilem::view::button(label("Remove"), move |app: &mut App| {
                        app.run(id, Command::Picture(PictureDo::Remove));
                    })
                    .disabled(!pictured),
                )),
                pictured.then(|| {
                    named(
                        "Fit",
                        narrow(one_of(
                            "image.sizing",
                            &[
                                ("Stretch", "stretched"),
                                ("Tile", "tiled"),
                                ("Natural", "natural"),
                            ],
                        )),
                    )
                }),
                tiled_or_natural.then(|| number("Scale", "image.scale", 0.1)),
                // Where in the shape: 1 just out of it, as OmniGraffle has it.
                tiled_or_natural.then(|| {
                    table_row(
                        ("X", stepped("image.offset.x", 0.1)),
                        ("Y", stepped("image.offset.y", 0.1)),
                    )
                }),
                number("Opacity", "image.opacity", 0.1),
            ),
        )
    });
    // Lining up and spacing out what is selected, with the first of it or
    // with the canvas (Plan/10's Alignment; 4 December 2026), laid out as
    // OmniGraffle's Alignment is (the owner's wish, 5 December 2026):
    // which of the two, as two pictures; the edges and middles that move
    // things up and down in a row, with spacing evenly down beside them;
    // those that move things across in the next, with spacing evenly
    // across; and under them spacing by a gap that is typed, each way.
    let alignment = (!template && !selected.is_empty()).then(|| {
        let to = segments(
            id,
            vec![
                (
                    &icons::TO_FIRST,
                    "Align with First Selected",
                    Command::AlignTo(false),
                ),
                (
                    &icons::TO_CANVAS,
                    "Align with Canvas",
                    Command::AlignTo(true),
                ),
            ],
            Some(usize::from(win.align_to_canvas)),
        );
        // A button that would not work is dimmed (the owner's wish, 4
        // December 2026). With the first selected, as the Arrange menu
        // offers it; with the canvas, wherever the canvas has edges and
        // something not a line is selected.
        let offered = win.offered();
        let to_canvas = canvas.size.is_some()
            && canvas.sizing() == diagrand_model::CanvasSizing::Fixed
            && selected
                .iter()
                .any(|graphic| graphic.as_line().is_none() && !graphic.locked);
        let can_align = if win.align_to_canvas {
            to_canvas
        } else {
            offered.contains(&Command::Align(Along::Left))
        };
        let way = |glyph: Picture, says: &str, along: Along| {
            command_icon_if(id, glyph, says, Command::AlignAs(along), can_align)
        };
        let space = |glyph: Picture, says: &str, axis: Axis| {
            let command = Command::Distribute(axis);
            command_icon_if(id, glyph, says, command, offered.contains(&command))
        };
        // By a gap, two that are not lines are enough: the first stays.
        let not_lines = selected
            .iter()
            .filter(|graphic| graphic.as_line().is_none())
            .count();
        let by = |glyph: Picture, says: &str, axis: Axis| {
            command_icon_if(id, glyph, says, Command::SpaceBy(axis), not_lines >= 2)
        };
        let gap = |setting: WindowSetting, now: f64| {
            stepped_field(
                win,
                setting.name(),
                format!("{}", (now * 100.0).round() / 100.0),
                "",
                1.0,
                Command::StepTyped,
            )
        };
        // The gap's field beside its button, a row to each way: both in
        // one row, as OmniGraffle has them, leave no room for a number of
        // three figures in a panel as narrow as ours.
        let apart = || xilem::view::FlexSpacer::Fixed(Length::const_px(2.0));
        let spaced = |glyph: Picture, says: &str, axis: Axis, setting, now| {
            row((
                by(glyph, says, axis),
                sized_box(gap(setting, now)).fixed_width(Length::const_px(GAP_FIELD)),
            ))
        };
        folding(
            win,
            "Alignment",
            (
                row(to),
                row((
                    way(&icons::ALIGN_TOP, "Align Top Edges", Along::Top),
                    way(&icons::ALIGN_MIDDLE, "Align Middles", Along::Middle),
                    way(&icons::ALIGN_BOTTOM, "Align Bottom Edges", Along::Bottom),
                    apart(),
                    space(&icons::SPACE_DOWN, "Space Evenly Down", Axis::Down),
                    apart(),
                    command_icon_if(
                        id,
                        &icons::ALIGN_GRID,
                        "Align to Grid",
                        Command::AlignToGrid,
                        offered.contains(&Command::AlignToGrid),
                    ),
                )),
                row((
                    way(&icons::ALIGN_LEFT, "Align Left Edges", Along::Left),
                    way(&icons::ALIGN_CENTER, "Align Centers", Along::Center),
                    way(&icons::ALIGN_RIGHT, "Align Right Edges", Along::Right),
                    apart(),
                    space(&icons::SPACE_ACROSS, "Space Evenly Across", Axis::Across),
                )),
                spaced(
                    &icons::GAP_ACROSS,
                    "Space Across by This Gap",
                    Axis::Across,
                    WindowSetting::SpacingAcross,
                    win.space_by.0,
                ),
                spaced(
                    &icons::GAP_DOWN,
                    "Space Down by This Gap",
                    Axis::Down,
                    WindowSetting::SpacingDown,
                    win.space_by.1,
                ),
            ),
        )
    });
    let object = (win.tab == Tab::Object).then_some((
        point_part,
        fill,
        stroke,
        shadow,
        shape,
        image,
        line,
        label_place,
        font,
        text_position,
        geometry,
        alignment,
    ));

    // How lines connect to what is selected: its magnets, as one of
    // OmniGraffle's sets or points of its own (the owner's wish, 3
    // December 2026: a page of the inspector of their own).
    // And what may be attached to what, in OmniGraffle's words (the owner's
    // request, 4 December 2026): for anything, whether lines may be
    // attached to it; for a line, whether its own ends may be attached,
    // and whether a shape dropped on it becomes its label. Over things
    // that differ a tick is not ticked, and ticking it says yes for all.
    let takes_lines = (win.tab == Tab::Properties && !template && has("connections"))
        .then(|| tick("Allow connections from lines", "connections"));
    let line_ticks = (win.tab == Tab::Properties && !template && has("line.connects")).then(|| {
        (
            tick("Allow connections to other objects", "line.connects"),
            tick("Allow shapes to become labels", "line.labels"),
        )
    });
    let magnets = (win.tab == Tab::Properties && !template && has("magnets")).then(|| {
        let now = win.reading("magnets", canvas);
        let presets = diagrand_engine::magnets::PRESETS;
        let titles = [
            "None",
            "Top and Bottom",
            "Sides",
            "Compass",
            "Corners",
            "Compass and Corners",
            "1 per Side",
            "2 per Side",
            "3 per Side",
            "4 per Side",
            "5 per Side",
            "6 per Side",
            "7 per Side",
            "8 per Side",
            "9 per Side",
            "10 per Side",
        ];
        let one = match &now {
            Some(properties::Reading::One(value)) => Some(value.clone()),
            _ => None,
        };
        let chosen = one
            .as_deref()
            .and_then(|value| presets.iter().position(|preset| *preset == value));
        let none = match (&now, chosen) {
            (Some(properties::Reading::Mixed), _) => "Mixed",
            _ => "Custom",
        };
        let options = presets
            .iter()
            .zip(titles)
            .map(|(preset, title)| {
                (
                    title.to_owned(),
                    Command::Set("magnets", Setting::To(preset)),
                )
            })
            .collect();
        let count = canvas
            .find(selected.first().map_or(0, |graphic| graphic.id))
            .filter(|_| selected.len() == 1)
            .map(|graphic| match graphic.magnets.len() {
                0 => "No magnets; lines meet the outline.".to_owned(),
                1 => "1 magnet.".to_owned(),
                many => format!("{many} magnets."),
            });
        (
            named(
                "Magnets",
                sized_box(pick(id, options, chosen).none(none).label("magnets"))
                    .fixed_width(Length::const_px(SHORT_CHOICE + 30.0)),
            ),
            count.map(|said| {
                row(sized_box(
                    label(said)
                        .color(colors::DIM)
                        .line_break_mode(xilem::masonry::properties::LineBreaking::WordWrap),
                )
                .fixed_width(Length::const_px(ROOM)))
            }),
            row(sized_box(
                label(
                    "Lines go to the magnet nearest. The Magnet tool (m) adds and \
                         moves them one at a time.",
                )
                .color(colors::DIM)
                .line_break_mode(xilem::masonry::properties::LineBreaking::WordWrap),
            )
            .fixed_width(Length::const_px(ROOM))),
        )
    });
    let connections = (magnets.is_some() || takes_lines.is_some() || line_ticks.is_some())
        .then(|| folding(win, "Connections", (magnets, takes_lines, line_ticks)));
    // An object's name, by which it is found as @name, and whether it is
    // protected from change: OmniGraffle's Object Data (4 December 2026).
    let object_data = (win.tab == Tab::Properties && !template && has("name")).then(|| {
        let one = selected.len() == 1;
        folding(
            win,
            "Object Data",
            (
                one.then(|| {
                    named(
                        "Name",
                        typed_field(win, "name", read("name").unwrap_or_default(), NAME_FIELD),
                    )
                }),
                tick("Locked", "locked"),
                // A note kept with it, of several lines: Return begins a
                // line, and what is typed is kept when the keys go
                // elsewhere.
                one.then(|| {
                    flex_col((
                        label("Note"),
                        lines_field(win, "note", read("note").unwrap_or_default()),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(Length::const_px(2.0))
                }),
            ),
        )
    });
    let nothing = (win.tab == Tab::Properties && connections.is_none() && object_data.is_none())
        .then(|| row(label("Nothing selected has properties shown here.").color(colors::DIM)));

    // The canvas showing: its size, its grid, and how it is laid out.
    let about_canvas = (win.tab == Tab::Canvas).then(|| {
        let canvas = &open.shown().canvases[open.canvas];
        // One of several settings of the canvas, each with its words, and
        // which of them is in force.
        let set = move |options: &[(&str, CanvasSetting)], chosen: usize| {
            let options = options
                .iter()
                .map(|(title, to)| ((*title).to_owned(), Command::SetCanvas(*to)))
                .collect();
            pick(id, options, Some(chosen))
        };
        let sized = |sizing: diagrand_model::CanvasSizing| CanvasSetting::Sizing(sizing);
        let (fixed, flexible, infinite) = (
            diagrand_model::CanvasSizing::Fixed,
            diagrand_model::CanvasSizing::Flexible,
            diagrand_model::CanvasSizing::Infinite,
        );
        let whole = |value: f64| format!("{}", (value * 100.0).round() / 100.0);
        // A number of the canvas's, or of a layout's, with a stepper, as
        // every number of the inspector has (the owner's design,
        // 3 December 2026).
        let stepped = |name: &'static str, now: String, step: f64| {
            stepped_field(win, name, now, "", step, Command::StepTyped)
        };
        let number = |name: &'static str, now: String, step: f64| {
            row(sized_box(stepped(name, now, step)).fixed_width(Length::const_px(NUMBER)))
        };
        // Its size as a row of a table, as Geometry's is.
        let size = canvas
            .size
            .filter(|_| canvas.sizing() == fixed)
            .map(|size| {
                table_row(
                    (
                        "W",
                        stepped(WindowSetting::CanvasWidth.name(), whole(size.width), 10.0),
                    ),
                    (
                        "H",
                        stepped(WindowSetting::CanvasHeight.name(), whole(size.height), 10.0),
                    ),
                )
            });
        let canvas_size = folding(
            win,
            "Canvas Size",
            (
                named(
                    "Size",
                    set(
                        &[
                            ("Fixed", sized(fixed)),
                            ("Flexible", sized(flexible)),
                            ("Infinite", sized(infinite)),
                        ],
                        [fixed, flexible, infinite]
                            .iter()
                            .position(|sizing| *sizing == canvas.sizing())
                            .unwrap_or(0),
                    ),
                ),
                size,
            ),
        );
        // Its background: a color chosen as a shape's is, or the brand's
        // by a button (the owner's design, 3 December 2026: a brand never
        // repaints a canvas by itself), and a picture over it (the owner's
        // wish, 4 December 2026).
        let now = background_of(canvas);
        let brand = win.brand.brand.background;
        let [red, green, blue] = now.unwrap_or([255, 255, 255]);
        let pictured = canvas
            .background
            .as_ref()
            .and_then(|graphic| graphic.as_shape())
            .filter(|shape| shape.image.is_some());
        let sizings = [
            ("Stretch", diagrand_model::ImageSizing::Stretched),
            ("Tile", diagrand_model::ImageSizing::Tiled),
            ("Natural", diagrand_model::ImageSizing::Manual),
        ];
        let sizing = pictured.map(|shape| {
            let chosen = sizings
                .iter()
                .position(|(_, sizing)| *sizing == shape.image_sizing);
            named(
                "Fit",
                pick(
                    id,
                    sizings
                        .iter()
                        .map(|(title, sizing)| {
                            (
                                title.to_string(),
                                Command::SetCanvas(CanvasSetting::BackgroundSizing(*sizing)),
                            )
                        })
                        .collect(),
                    chosen,
                ),
            )
        });
        let background = folding(
            win,
            "Background",
            (
                named(
                    "Color",
                    row((
                        color_well(
                            id,
                            WindowSetting::CanvasBackground.name(),
                            Some([red, green, blue, 255]),
                        ),
                        label(match now {
                            Some(rgb) => diagrand_engine::colors::color_name(rgb).to_string(),
                            None => "None".to_owned(),
                        }),
                    )),
                ),
                brand.map(|rgb| {
                    row(xilem::view::button(
                        label(format!("Use {}'s Background", win.brand.brand.name)),
                        move |app: &mut App| {
                            app.run(id, Command::SetCanvas(CanvasSetting::Background(rgb)));
                        },
                    )
                    .disabled(now == Some(rgb)))
                }),
                row((
                    xilem::view::button(label("Choose Picture…"), move |app: &mut App| {
                        app.run(id, Command::Picture(PictureDo::ChooseBackground));
                    }),
                    xilem::view::button(label("Remove"), move |app: &mut App| {
                        app.run(id, Command::Picture(PictureDo::RemoveBackground));
                    })
                    .disabled(pictured.is_none()),
                )),
                sizing,
            ),
        );
        let grid = &canvas.grid;
        let grid = folding(
            win,
            "Grid",
            (
                named(
                    "Spacing",
                    number(
                        WindowSetting::GridSpacing.name(),
                        grid.spacing.map(whole).unwrap_or_default(),
                        1.0,
                    ),
                ),
                named(
                    "Snap",
                    set(
                        &[
                            ("On", CanvasSetting::GridSnaps(true)),
                            ("Off", CanvasSetting::GridSnaps(false)),
                        ],
                        usize::from(!grid.snaps),
                    ),
                ),
                named(
                    "Lines",
                    set(
                        &[
                            ("Shown", CanvasSetting::GridShows(true)),
                            ("Hidden", CanvasSetting::GridShows(false)),
                        ],
                        usize::from(!grid.visible),
                    ),
                ),
            ),
        );
        let ways = [
            ("Down", Direction::Down),
            ("Up", Direction::Up),
            ("Right", Direction::Right),
            ("Left", Direction::Left),
        ];
        let way = pick(
            id,
            ways.iter()
                .map(|(title, direction)| ((*title).to_owned(), Command::LayoutWay(*direction)))
                .collect(),
            ways.iter()
                .position(|(_, direction)| *direction == win.layout.direction),
        );
        let laid_out = folding(
            win,
            "Diagram Layout",
            (
                named("Direction", way),
                named(
                    "Ranks",
                    number(
                        WindowSetting::LayoutRank.name(),
                        whole(win.layout.rank_gap),
                        10.0,
                    ),
                ),
                named(
                    "Between",
                    number(WindowSetting::LayoutGap.name(), whole(win.layout.gap), 10.0),
                ),
                row(command_button(id, "Lay Out Now", Command::LayOut)),
            ),
        );
        // Its ruler guides: each where it is, to type or step, and to take
        // away; and buttons to add one each way (Plan/10, the Guides tab).
        let guide_rows = |upright: bool| {
            let guides = if upright {
                &canvas.vertical_guides
            } else {
                &canvas.horizontal_guides
            };
            let names = &crate::editing::GUIDE_FIELDS[usize::from(!upright)];
            guides
                .iter()
                .zip(names.iter())
                .enumerate()
                .map(|(index, (at, name))| {
                    flex_row((
                        sized_box(
                            label(if upright { "x" } else { "y" })
                                .text_alignment(xilem::TextAlign::End),
                        )
                        .fixed_width(Length::const_px(12.0)),
                        stepped(name, whole(*at), 1.0).flex(1.0),
                        text_button("Remove", move |app: &mut App| {
                            app.run(id, Command::DeleteGuide { upright, index });
                        }),
                    ))
                    .gap(Length::const_px(crate::rows::GAP))
                })
                .collect::<Vec<_>>()
        };
        let unlisted = (canvas.vertical_guides.len() + canvas.horizontal_guides.len())
            .saturating_sub(
                canvas.vertical_guides.len().min(12) + canvas.horizontal_guides.len().min(12),
            );
        let guides = folding(
            win,
            "Guides",
            (
                (!canvas.vertical_guides.is_empty()).then(|| label("Upright").color(colors::DIM)),
                group(guide_rows(true)),
                (!canvas.horizontal_guides.is_empty()).then(|| label("Level").color(colors::DIM)),
                group(guide_rows(false)),
                (unlisted > 0).then(|| label(format!("and {unlisted} more")).color(colors::DIM)),
                (canvas.vertical_guides.is_empty() && canvas.horizontal_guides.is_empty()).then(
                    || label("None. Drag one out of a ruler, or add one here.").color(colors::DIM),
                ),
                row((
                    text_button("Add Upright", move |app: &mut App| {
                        app.run(id, Command::AddGuide { upright: true });
                    }),
                    text_button("Add Level", move |app: &mut App| {
                        app.run(id, Command::AddGuide { upright: false });
                    }),
                )),
            ),
        );
        // What it is measured in, and to what scale: what its rulers say
        // (OmniGraffle's Units inspector; 4 December 2026).
        let scale = canvas
            .display_scale
            .as_deref()
            .and_then(diagrand_model::Scale::parse)
            .unwrap_or(diagrand_model::Scale::one_to_one(
                diagrand_model::Unit::Points,
            ));
        let units: Vec<(&str, CanvasSetting)> = UNITS
            .iter()
            .map(|(title, unit)| {
                (
                    *title,
                    CanvasSetting::Scale(diagrand_model::Scale::one_to_one(*unit)),
                )
            })
            .collect();
        let unit_now = UNITS
            .iter()
            .position(|(_, unit)| *unit == scale.meant_unit)
            .unwrap_or(0);
        let units = folding(
            win,
            "Units",
            (
                named("Unit", set(&units, unit_now)),
                named(
                    "Scale",
                    typed_field_saying(
                        win,
                        WindowSetting::CanvasScale.name(),
                        scale.words(),
                        120.0,
                        "",
                    ),
                ),
            ),
        );
        // A note kept with the canvas, of several lines, as an object's is
        // (OmniGraffle's Canvas Data; the owner's wish, 4 December 2026).
        let canvas_data = folding(
            win,
            "Canvas Data",
            (
                label("Note"),
                lines_field(
                    win,
                    WindowSetting::CanvasNote.name(),
                    canvas.note.clone().unwrap_or_default(),
                ),
            ),
        );
        (
            canvas_size,
            units,
            background,
            grid,
            guides,
            laid_out,
            canvas_data,
        )
    });

    // The document itself: the brand it was made in, and what is said of
    // it, as OmniGraffle's Document Data inspector has it (kept in its
    // UserInfo, which Spotlight reads on a Mac).
    let about_document = (win.tab == Tab::Document).then(|| {
        let document = &open.loaded.document;
        let made_in = document
            .brand()
            .and_then(|brand| win.brand.names.iter().position(|name| name == brand));
        let brands = win
            .brand
            .names
            .iter()
            .enumerate()
            .map(|(index, name)| (name.clone(), Command::DocumentBrand(index)))
            .collect();
        let brand = folding(
            win,
            "Brand",
            (
                row(sized_box(
                    pick(id, brands, made_in)
                        .none("None")
                        .label("document.brand"),
                )
                .fixed_width(Length::const_px(ROOM))),
                row(sized_box(
                    label(
                        "What it is drawn in: its tools, its colors and its styles. \
                         The Canvas tab gives a canvas the brand's background.",
                    )
                    .color(colors::DIM)
                    .line_break_mode(xilem::masonry::properties::LineBreaking::WordWrap),
                )
                .fixed_width(Length::const_px(ROOM))),
            ),
        );
        // Each name over its field, the field as wide as the room: some
        // names are long, and some of what is said too.
        let fields: Vec<_> = diagrand_model::DOCUMENT_DATA
            .iter()
            .map(|(title, key, list)| {
                flex_col((
                    row(label(*title).color(colors::DIM)),
                    row(typed_field_saying(
                        win,
                        key,
                        document.data(key).unwrap_or_default(),
                        ROOM,
                        if *list { "with commas between" } else { "" },
                    )),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::const_px(2.0))
            })
            .collect();
        (brand, folding(win, "Document Data", fields))
    });

    // The tab's name, and on the Object tab what is selected, on one
    // line (the owner's wish, 3 December 2026).
    let title = match win.tab {
        Tab::Object => row((heading("Object"), Some(label(what).color(colors::DIM)))),
        Tab::Properties => row((
            heading("Properties"),
            Some(label(what.clone()).color(colors::DIM)),
        )),
        // The brand the document was made in, as it says (the owner's
        // decision, 3 December 2026).
        Tab::Document => row((
            heading("Document"),
            Some(
                label(diagrand_engine::shown::fit_to_show(&open.loaded.name, 30))
                    .color(colors::DIM),
            ),
        )),
        Tab::Canvas => row((
            heading("Canvas"),
            open.loaded.document.brand().map(|brand| {
                let shown = diagrand_engine::shown::fit_to_show(brand, 40);
                label(format!("made in {shown}")).color(colors::DIM)
            }),
        )),
        // The stencil library has a panel of its own (`stencils.rs`).
        Tab::Stencils => row((heading("Stencils"), None)),
    };
    // The brand's styles that would give something to what is selected,
    // to give it one (the owner's design, 3 December 2026), showing the
    // one it has, or Mixed, or Apply Style… (4 December 2026), each with a
    // picture of what its tool draws in it (the owner's wish to try them,
    // the same day).
    let mut in_force = None;
    let mut none = "";
    let mut indices = Vec::new();
    let styles: Vec<diagrand_ui_kit::Choice> = if win.tab == Tab::Object && !template {
        let (has, says) = win.brand_style_in_force();
        none = says;
        let pictures = crate::choices::style_pictures(&win.brand.brand);
        win.brand
            .brand
            .styles
            .iter()
            .enumerate()
            .filter(|(index, _)| win.brand_style_applies(*index))
            .map(|(index, style)| {
                if has == Some(index) {
                    in_force = Some(indices.len());
                }
                indices.push(index);
                let choice = diagrand_ui_kit::Choice::item(style.name.clone());
                match pictures.get(index).cloned().flatten() {
                    Some(picture) => choice.with_picture(picture),
                    None => choice,
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let brand_style = (!styles.is_empty()).then(|| {
        row(sized_box(
            popup_list(styles, in_force, move |app: &mut App, at| {
                if let Some(index) = indices.get(at) {
                    app.run(id, Command::ApplyBrandStyle(*index));
                }
            })
            .none(none)
            .label("brand.style"),
        )
        .fixed_width(Length::const_px(ROOM)))
    });
    // Each tab's parts are boxed: the view's type is otherwise so deep
    // that building it overflowed a test's stack in a debug build (the
    // Document tab, 3 December 2026).
    let object = object.map(|parts| parts_of(parts).boxed());
    let about_canvas = about_canvas.map(|parts| parts_of(parts).boxed());
    let about_document = about_document.map(|parts| parts_of(parts).boxed());
    panel(
        (
            title,
            brand_style,
            object,
            connections,
            object_data,
            nothing,
            about_canvas,
            about_document,
        ),
        INSPECTOR_WIDTH,
    )
    .boxed()
}

/// A tab's parts, spaced as the panel spaces its rows.
fn parts_of<Seq>(parts: Seq) -> impl WidgetView<App> + use<Seq>
where
    Seq: xilem::view::FlexSequence<App, ()>,
{
    flex_col(parts)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(rows::BETWEEN))
}

/// The colors a document uses that the palette in use lacks: at most a
/// row of them, the most used first.
pub(crate) fn used_besides(used: &[[u8; 4]], palette: &[[u8; 4]]) -> Vec<[u8; 4]> {
    used.iter()
        .filter(|color| !palette.contains(color))
        .take(SQUARES_ACROSS)
        .copied()
        .collect()
}

/// A color written as `#RRGGBB` or `#RRGGBBAA`, in its parts.
pub(crate) fn rgba(hex: &str) -> Option<[u8; 4]> {
    let digits = hex.strip_prefix('#')?;
    let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    match digits.len() {
        6 => Some([part(0)?, part(2)?, part(4)?, 255]),
        8 => Some([part(0)?, part(2)?, part(4)?, part(6)?]),
        _ => None,
    }
}

/// The colors a document uses for filling, stroking and words, the most
/// used first: no more than a few rows of them.
pub(crate) fn colors_of(document: &Document) -> Vec<[u8; 4]> {
    let mut counted: Vec<([u8; 4], usize)> = Vec::new();
    let switched = [
        ("fill.color", Some(("fill", "none"))),
        ("stroke.color", Some(("stroke", "none"))),
        ("text.color", None),
    ];
    for canvas in &document.canvases {
        canvas.walk(|graphic, _| {
            for (name, switch) in switched {
                let read = |name: &str| properties::find(name)?.read(graphic);
                // A color that is not drawn with is not one in use.
                if switch.is_some_and(|(switch, off)| read(switch).as_deref() == Some(off)) {
                    continue;
                }
                let Some(color) = read(name).as_deref().and_then(rgba) else {
                    continue;
                };
                match counted.iter_mut().find(|(seen, _)| *seen == color) {
                    Some((_, times)) => *times += 1,
                    None => counted.push((color, 1)),
                }
            }
        });
    }
    counted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    counted
        .into_iter()
        .take(4 * SQUARES_ACROSS)
        .map(|(color, _)| color)
        .collect()
}

/// A swatch that opens the panel a color is chosen in, and says when the
/// pointer rests on it what the color is called. `now` is `None` where
/// what is selected has several colors.
pub(crate) fn color_well(
    id: WindowId,
    name: &'static str,
    now: Option<[u8; 4]>,
) -> impl WidgetView<App> + use<> {
    let (fill, says, inside) = match now {
        Some([red, green, blue, alpha]) => (
            xilem::Color::from_rgba8(red, green, blue, alpha),
            format!(
                "{} (#{red:02X}{green:02X}{blue:02X})",
                diagrand_engine::colors::color_name([red, green, blue])
            ),
            None,
        ),
        None => (
            colors::CONTROL,
            "Mixed".to_owned(),
            Some(label("Mixed").color(colors::DIM)),
        ),
    };
    let swatch = sized_box(
        flex_row(inside)
            .main_axis_alignment(xilem::masonry::properties::types::MainAxisAlignment::Center),
    )
    .fixed_width(Length::const_px(WELL.0))
    .fixed_height(Length::const_px(WELL.1))
    .background_color(fill)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(3.0));
    let swatch = press_watch(swatch, move |app: &mut App, pressed| {
        app.run(id, Command::ColorPanel(PanelDo::Open(name, pressed.place)));
    });
    tooltip(swatch, says).colors(TooltipColors::LIGHT)
}

/// The row a color is set with in the inspector: its well, a slider for
/// how much of it shows, and that share in words. `now` is `None` where
/// what is selected has several colors.
pub(crate) fn color_row(
    id: WindowId,
    name: &'static str,
    now: Option<[u8; 4]>,
) -> impl WidgetView<App> + use<> {
    let swatch = color_well(id, name, now);
    let share = now.map(|[.., alpha]| f64::from(alpha) / 255.0);
    let slider = sized_box(slider(share, move |app: &mut App, share, done| {
        if let Some(win) = app.win(id) {
            win.opacity(name, share, done);
        }
    }))
    .fixed_width(Length::const_px(OPACITY_WIDTH));
    let percent = share.map_or_else(String::new, |share| format!("{:.0}%", share * 100.0));
    row((
        swatch,
        slider,
        sized_box(label(percent)).fixed_width(Length::const_px(PERCENT)),
    ))
}

/// A pop-up list of one short word, beside its name: a third of the room
/// there is, at the left.
fn narrow<V>(choice: V) -> impl WidgetView<App> + use<V>
where
    V: WidgetView<App>,
{
    row(sized_box(choice).fixed_width(Length::const_px(NARROW_CHOICE)))
}

// The widths of what is in the inspector, all worked out from the room
// its rows have, so that the panel is made wider or narrower by
// `INSPECTOR_WIDTH` alone. Each is said by what it is a share of.

/// The room a row of the inspector has.
const ROOM: f64 = rows::room(INSPECTOR_WIDTH);

/// The room beside a name.
const BESIDE_NAME: f64 = ROOM - rows::NAMED - rows::GAP;
/// The arrowheads' pop-ups, a fifth wider than a choice beside a name, and
/// the room left for their names.
const ARROW_CHOICE: f64 = BESIDE_NAME * 1.2;
const ARROW_NAME: f64 = ROOM - ARROW_CHOICE - rows::GAP;

/// How big a color's swatch is; how wide the share beside it; and the
/// slider for its opacity, what is left of the row between them.
const WELL: (f64, f64) = (44.0, 22.0);
const PERCENT: f64 = 40.0;
const OPACITY_WIDTH: f64 = ROOM - WELL.0 - PERCENT - 2.0 * rows::GAP;

/// The pop-up list of font families: all the room there is, since the
/// names of fonts run long.
const FONT_CHOICE: f64 = ROOM;

/// The pop-up list of outlines.
const OUTLINE_CHOICE: f64 = ROOM * 0.93;

/// A pop-up list beside a part's title, of the kinds of fill and stroke;
/// and that of the kinds of line, fifteen hundredths narrower (the
/// owner's wish, 3 December 2026).
const SHORT_CHOICE: f64 = ROOM * 0.58;
const LINE_CHOICE: f64 = SHORT_CHOICE * 0.85;

/// A pop-up list of one short word beside its name, as the Image part's
/// Fit.
const NARROW_CHOICE: f64 = BESIDE_NAME * 0.7;

/// The room between one set of pictures to press and the next in a row.
const BETWEEN_CHOICES: f64 = 8.0;

/// A gap's field and stepper together, beside the button that spaces by it.
const GAP_FIELD: f64 = 76.0;

/// A number's field and stepper together, beside its name.
const NUMBER: f64 = BESIDE_NAME * 0.9;
/// An object's name, in the Properties tab: all the room beside its name.
const NAME_FIELD: f64 = BESIDE_NAME;

/// How a shape is turned: a field that says the turn from 0 to 360
/// degrees, and a slider from -180 at the left to 180 at the right, 0 in
/// the middle (the owner's design, 3 December 2026). The slider is tried
/// as it is dragged and given when let go; over things turned unlike, the
/// field says Mixed and the slider shows nothing until it is moved.
fn turn_row(win: &Win, canvas: &diagrand_model::Canvas) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let now = match win.reading("rotation", canvas) {
        Some(properties::Reading::One(turn)) => turn.parse::<f64>().ok(),
        _ => None,
    };
    let shown = now.map_or_else(String::new, |turn| {
        let turn = turn.rem_euclid(360.0);
        format!("{}", (turn * 100.0).round() / 100.0)
    });
    let placeholder = if now.is_none() { "Mixed" } else { "" };
    // From -180 to 180: a turn past half way is the other way round.
    let share = now.map(|turn| {
        let signed = (turn + 180.0).rem_euclid(360.0) - 180.0;
        (signed + 180.0) / 360.0
    });
    row((
        typed_field_saying(win, "rotation", shown, TURN_FIELD, placeholder),
        sized_box(slider(share, move |app: &mut App, share, done| {
            if let Some(win) = app.win(id) {
                win.set_turn(share * 360.0 - 180.0, done);
            }
        }))
        .fixed_width(Length::const_px(TURN_SLIDER)),
    ))
}

/// A label's angle, at an angle or at an angle to its line: a field that
/// says it from -180 to 180 and a slider over the same, tried as it is
/// dragged and given when let go, as Turn is.
fn label_angle_row(win: &Win, canvas: &diagrand_model::Canvas) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let now = match win.reading("label.angle", canvas) {
        Some(properties::Reading::One(angle)) => angle.parse::<f64>().ok(),
        _ => None,
    };
    let shown = now.map_or_else(String::new, |angle| {
        format!("{}", (angle * 100.0).round() / 100.0)
    });
    let placeholder = if now.is_none() { "Mixed" } else { "" };
    let share = now.map(|angle| (angle.clamp(-180.0, 180.0) + 180.0) / 360.0);
    row((
        typed_field_saying(win, "label.angle", shown, TURN_FIELD, placeholder),
        sized_box(slider(share, move |app: &mut App, share, done| {
            if let Some(win) = app.win(id) {
                win.set_label_angle(share * 360.0 - 180.0, done);
            }
        }))
        .fixed_width(Length::const_px(TURN_SLIDER)),
    ))
}

/// How wide the turn's field is: forty-five hundredths narrower than a
/// number's field with its stepper beside it; and its slider, the rest of
/// the room beside its name.
const TURN_FIELD: f64 = (NUMBER - 26.0) * 0.55;
const TURN_SLIDER: f64 = BESIDE_NAME - TURN_FIELD - rows::GAP;

/// The color a canvas's background shows (the engine's `background_of`).
pub(crate) fn background_of(canvas: &diagrand_model::Canvas) -> Option<[u8; 3]> {
    diagrand_engine::brand::background_of(canvas)
}

/// The units a canvas can be measured in, as the Units part offers them.
const UNITS: [(&str, diagrand_model::Unit); 11] = {
    use diagrand_model::Unit;
    [
        ("Points", Unit::Points),
        ("Pixels", Unit::Pixels),
        ("Picas", Unit::Picas),
        ("Inches", Unit::Inches),
        ("Feet", Unit::Feet),
        ("Yards", Unit::Yards),
        ("Miles", Unit::Miles),
        ("Millimeters", Unit::Millimetres),
        ("Centimeters", Unit::Centimetres),
        ("Meters", Unit::Metres),
        ("Kilometers", Unit::Kilometres),
    ]
};
