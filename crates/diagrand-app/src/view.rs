//! A window's contents as views, and all the program's windows.

use super::*;

/// Everything in a window below the menus, which are what `menus` says
/// (`Win::menus`, made once for each drawing: they are not cheap).
/// Everything of a window but a menu bar in it. `top` is how far down the
/// window it begins, below such a bar: what is placed by where something is
/// in the window (a panel beside a swatch, a menu where the pointer was) is
/// moved up by that much, as the layer it is placed on begins there.
pub(crate) fn body(win: &Win, menus: &[Menu<Command>], top: f64) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let button = move |title: &str, command: Command| {
        text_button(title.to_owned(), move |app: &mut App| app.run(id, command))
    };
    let status = win.status();
    let Some(open) = &win.open else {
        // Nothing is open: say so, and offer to open something.
        let news = if status.is_empty() {
            "No document is open.".to_owned()
        } else {
            status
        };
        // The three buttons are as wide as one another (the owner's wish,
        // 3 December 2026).
        let wide = |title: &str, command: Command| {
            sized_box(button(title, command)).fixed_width(Length::const_px(START_BUTTON))
        };
        // A new empty document and the brand it is made in, Light to begin
        // with, in a box of their own so that they are seen to go
        // together, the button first, to say what the box is for.
        let new = sized_box(
            flex_col((
                wide("New Empty Document", Command::New),
                flex_row((label("Brand"), brand_choice(win))).gap(Length::const_px(8.0)),
            ))
            .gap(Length::const_px(8.0)),
        )
        .fixed_width(Length::const_px(START_BUTTON + 22.0))
        .padding(Length::const_px(10.0))
        .border(colors::CONTROL_EDGE, Length::const_px(1.0))
        .corner_radius(Length::const_px(6.0));
        let recover = (!win.recovering.is_empty()).then(|| recover_sheet(win));
        return Either::A(xilem::view::zstack((
            flex_col((
                label(news),
                new,
                wide("New Example Document", Command::NewExample),
                wide("Open…", Command::Open),
            ))
            .gap(Length::const_px(10.0)),
            brands_sheet(win),
            recover,
        )));
    };

    // Along the top: the panels' switches at the two ends, and between
    // them the tools, with a well that shows the one in hand, and the
    // commonest of the arranging commands. What opens and saves is in the menus.
    // Each says what it does, and the key that does the same if there is
    // one, as the menus have it now.
    let key_of = |command: Command| {
        menus
            .iter()
            .flat_map(|menu| menu.items.iter())
            .find_map(|item| match item {
                Item::Entry(entry) if entry.command == command => entry.shortcut,
                _ => None,
            })
    };
    let pictured = |glyph: &Arc<Glyph>, says: &str, chosen: bool, command: Command| {
        let says = match key_of(command) {
            Some(key) => format!("{says} ({})", key.label(Platform::here())),
            None => says.to_owned(),
        };
        icon_button(glyph, &says, chosen, move |app: &mut App| {
            app.run(id, command)
        })
    };
    // Bold, italic and underline: dark where all the words they would act
    // on have the style, dimmed where there are no words to act on.
    let styling = |glyph: &Arc<Glyph>, says: &str, format: TextFormat| {
        let command = Command::Format(format);
        let says = match key_of(command) {
            Some(key) => format!("{says} ({})", key.label(Platform::here())),
            None => says.to_owned(),
        };
        let state = win.format_state(format);
        icon_button_if(
            glyph,
            &says,
            state == Some(true),
            state.is_some(),
            move |app: &mut App| app.run(id, command),
        )
    };
    // A tool is taken for one use by a click, and kept by a double click
    // or a click with Shift; a kept tool's button stays dark. The
    // selection tool is never put down, so it is dark whenever in hand.
    let tool = |glyph: &Arc<Glyph>, says: &str, mode: Mode, command: Command| {
        let kept = win.tool == mode && (mode == Mode::Select || win.tool_kept);
        press_watch(
            pictured(glyph, says, kept, command),
            move |app: &mut App, pressed: Pressed| {
                if pressed.is_primary() && (pressed.count >= 2 || pressed.modifiers.shift()) {
                    app.run(id, Command::KeepTool);
                }
            },
        )
    };
    let (glyph, name) = match win.tool {
        Mode::Select => (&icons::SELECT, "Select"),
        Mode::Shape => (&icons::SHAPE, "Shape"),
        Mode::Line => (&icons::LINE, "Line"),
        Mode::Text => (&icons::TEXT, "Text"),
        Mode::Magnet => (&icons::MAGNET, "Magnet"),
        // A piece of a stencil in hand, to be put down.
        Mode::Place => (&icons::STENCILS, "Stencil"),
    };
    let says = match (win.tool, win.tool_kept) {
        (Mode::Select, _) => format!("{name} tool"),
        (_, true) => format!("{name} tool, kept: its styles"),
        (_, false) => format!("{name} tool: its styles"),
    };
    // Pressed, the well opens the panel of the drawing tool's styles.
    let well = tooltip(
        xilem::view::button(
            icon(Arc::clone(glyph), colors::TEXT, says.clone()),
            move |app: &mut App| app.run(id, Command::Styles),
        )
        .padding(Length::const_px(4.0))
        .background_color(if win.styles.is_some() {
            colors::PRESSED
        } else {
            colors::PANEL
        })
        .border(colors::CONTROL_EDGE, Length::const_px(1.0))
        .corner_radius(Length::const_px(4.0)),
        says,
    )
    .colors(TooltipColors::LIGHT);
    let inspector_tab = |glyph: &Arc<Glyph>, says: &str, tab: Tab| {
        pictured(
            glyph,
            says,
            win.inspector && win.tab == tab,
            Command::InspectorTab(tab),
        )
    };
    let toolbar = flex_row((
        pictured(&icons::SIDEBAR, "Sidebar", false, Command::Sidebar),
        xilem::view::FlexSpacer::Fixed(Length::const_px(18.0)),
        well,
        xilem::view::FlexSpacer::Fixed(Length::const_px(6.0)),
        flex_row((
            tool(&icons::SELECT, "Select", Mode::Select, Command::Select),
            tool(
                &icons::SHAPE,
                "Shape",
                Mode::Shape,
                Command::DrawShape(win.shape),
            ),
            tool(&icons::LINE, "Line", Mode::Line, Command::DrawLine),
            tool(&icons::TEXT, "Text", Mode::Text, Command::WriteText),
            tool(
                &icons::MAGNET,
                "Magnet",
                Mode::Magnet,
                Command::PlaceMagnets,
            ),
        ))
        .gap(Length::const_px(2.0)),
        xilem::view::FlexSpacer::Fixed(Length::const_px(18.0)),
        pictured(
            &icons::FRONT,
            "Bring to Front",
            false,
            Command::Order(Depth::Front),
        ),
        pictured(
            &icons::BACK,
            "Send to Back",
            false,
            Command::Order(Depth::Back),
        ),
        pictured(&icons::GROUP, "Group", false, Command::Group),
        // The words' style, as the Format menu sets it: of the words being
        // typed, or of all the words of what is selected (the owner's wish,
        // 4 December 2026).
        xilem::view::FlexSpacer::Fixed(Length::const_px(18.0)),
        flex_row((
            styling(&icons::BOLD, "Bold", TextFormat::Bold),
            styling(&icons::ITALIC, "Italic", TextFormat::Italic),
            styling(&icons::UNDERLINE, "Underline", TextFormat::Underline),
        ))
        .gap(Length::const_px(2.0)),
        xilem::view::FlexSpacer::Flex(1.0),
        // The inspector's tabs, here and not over the inspector, where
        // they scrolled away with it; the one showing is dark, and pressed
        // again hides the inspector (the owner's design, 3 December 2026).
        flex_row((
            inspector_tab(&icons::OBJECT, "Object", Tab::Object),
            inspector_tab(&icons::PROPERTIES, "Properties", Tab::Properties),
            inspector_tab(&icons::CANVAS, "Canvas", Tab::Canvas),
            inspector_tab(&icons::DOCUMENT, "Document", Tab::Document),
            // The fifth is the stencil library (the owner's word, 5
            // December 2026).
            inspector_tab(&icons::STENCILS, "Stencils", Tab::Stencils),
        ))
        .gap(Length::const_px(2.0)),
    ))
    // Half as much above and below the buttons as at the sides (the
    // owner's wish, 4 December 2026).
    .padding(xilem::masonry::properties::Padding::from_vh(
        Length::const_px(3.5),
        Length::const_px(7.0),
    ))
    .background_color(colors::BAR);

    // Along the bottom: what is selected, and how large the picture is
    // shown, with the means to change that.
    // What it says takes the room there is and no more, cut short with "…"
    // where it is too long: a long message once made the whole window
    // wider (the owner's find, 4 December 2026).
    let footer = flex_row((
        diagrand_ui_kit::elided_label(win.said(), crate::rows::TEXT, colors::DIM)
            .centered(true)
            .flex(1.0),
        pictured(&icons::ZOOM_OUT, "Zoom Out", false, Command::ZoomOut),
        label(format!("{:.0}%", win.zoom * 100.0)),
        pictured(&icons::ZOOM_IN, "Zoom In", false, Command::ZoomIn),
        pictured(&icons::ACTUAL, "Actual Size", false, Command::ActualSize),
        button("Fit in Window", Command::Fit),
        // Room between the last button and the window's corner, which
        // is where a window is taken hold of to be resized: on a window
        // with rounded corners the button was near enough that a person
        // would fear pressing it (the owner's find, 5 December 2026).
        xilem::view::FlexSpacer::Fixed(Length::const_px(CORNER_ROOM)),
    ))
    .padding(Length::const_px(5.0))
    .background_color(colors::PANEL);

    let canvas = &open.loaded.document.canvases[open.canvas];
    let rulers = win.rulers.then(|| {
        canvas
            .display_scale
            .as_deref()
            .and_then(RulerScale::parse)
            .unwrap_or_default()
    });
    let picture = match &open.drawn[open.canvas] {
        Some((_, drawn)) => Either::A(
            diagram(
                drawn.picture.clone(),
                win.command,
                move |app: &mut App, zoom| {
                    if let Some(win) = app.win(id) {
                        win.zoom = zoom;
                    }
                },
            )
            .rulers(rulers)
            .magnets(win.magnets)
            .points(open.points.clone())
            .page(open.canvas)
            .refit_until(win.settling)
            .mode(win.tool)
            .placing_size(win.placing_size())
            .smart_guides(win.smart_guides)
            .new_words(win.templates.of(Mode::Text).cloned())
            // The canvas as the picture shows it, so that what is drawn
            // over the picture agrees with it.
            .editing(
                drawn.of.clone(),
                open.selection.clone(),
                move |app: &mut App, report| {
                    if let Some(win) = app.win(id) {
                        win.pressed(report);
                    }
                },
            ),
        ),
        // Asked for and not yet come.
        None => Either::B(flex_col(label("Drawing…"))),
    };
    // A panel at each side, with a line between it and the picture.
    let side = win.sidebar.then(|| (sidebar(win, open), edge_down()));
    let inspect = win.inspector.then(|| {
        (
            edge_down(),
            if win.tab == Tab::Stencils {
                stencils_panel(win)
            } else {
                inspector(win, open)
            },
        )
    });
    let checks = win
        .checking
        .as_ref()
        .map(|checking| (edge_down(), checks_panel(win, open, checking)));
    let sheet = win
        .exporting
        .as_ref()
        .map(|sheet| export_sheet(win, open, sheet));
    let question = win
        .asking()
        .then(|| question_sheet(win.id, &open.loaded.name));
    let new_sheet = win.new_sheet.then(|| new_sheet(win));
    Either::B(xilem::view::zstack((
        flex_col((
            toolbar,
            edge_across(),
            flex_row((side, picture.flex(1.0), checks, inspect))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::const_px(0.0))
                .flex(1.0),
            // What went wrong, in a band of its own over the bar along the
            // bottom, its words wrapped, until it is put away or something
            // else is done (the owner's wish, 4 December 2026). It is in the
            // window's column, not over the drawing, so that it takes no
            // press meant for what is under it.
            win.message.as_ref().map(|message| {
                flex_row((
                    diagrand_ui_kit::elided_label(
                        as_error(message),
                        crate::rows::TEXT,
                        colors::TEXT,
                    )
                    .wraps(true)
                    .flex(1.0),
                    text_button("Close", move |app: &mut App| {
                        app.run(id, Command::DismissMessage);
                    }),
                ))
                .gap(Length::const_px(12.0))
                .padding(Length::const_px(8.0))
                .background_color(colors::MESSAGE)
            }),
            edge_across(),
            footer,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(0.0)),
        styles_panel(win),
        color_panel(win, open, top),
        equation_panel(win, top),
        context_menu(win, open, menus, top),
        sheet,
        question,
        new_sheet,
        brands_sheet(win),
        crate::stencils::add_to_stencil_sheet(win),
        crate::stencils::delete_stencil_sheet(win),
        (!win.recovering.is_empty()).then(|| recover_sheet(win)),
    )))
}

/// The panel that hangs from the well showing the tool in hand: the style
/// the tool draws in, and the styles of what it makes on the canvas, each
/// with a small picture, to choose from.
fn styles_panel(win: &Win) -> Option<impl WidgetView<App> + use<>> {
    let panel = win.styles.as_ref()?;
    let id = win.id;
    let picture = |index: usize| {
        let shown = panel.pictures.get(index).cloned().flatten().map(|picture| {
            sized_box(image(picture))
                .fixed_width(Length::const_px(THUMBNAIL.0 / 3.0))
                .fixed_height(Length::const_px(THUMBNAIL.1 / 3.0))
        });
        sized_box(flex_row(shown))
            .fixed_width(Length::const_px(THUMBNAIL.0 / 3.0 + 4.0))
            .fixed_height(Length::const_px(THUMBNAIL.1 / 3.0 + 4.0))
            .padding(Length::const_px(1.0))
            .background_color(colors::BAR)
            .border(colors::CONTROL_EDGE, Length::const_px(1.0))
            .corner_radius(Length::const_px(3.0))
    };
    let row = |index: usize, words: String, chosen: bool, command: Command| {
        xilem::view::button(
            // The words are given the room the picture leaves, and wrap in
            // it: a button left to measure them takes them at their length.
            flex_row((
                picture(index),
                sized_box(
                    label(words)
                        .line_break_mode(xilem::masonry::properties::LineBreaking::WordWrap),
                )
                .fixed_width(Length::const_px(STYLES_WORDS)),
            ))
            .gap(Length::const_px(8.0)),
            move |app: &mut App| app.run(id, command),
        )
        .background_color(if chosen { colors::CHOSEN } else { colors::BAR })
        .border_color(xilem::Color::TRANSPARENT)
        .padding(Length::const_px(3.0))
    };
    let brand: Vec<_> = panel
        .brand
        .iter()
        .enumerate()
        .map(|(at, (index, words))| {
            row(
                at + 1,
                words.clone(),
                false,
                Command::TakeBrandStyle(*index),
            )
        })
        .collect();
    let after = panel.brand.len() + 1;
    let brand = (!brand.is_empty()).then(|| (heading("Brand Styles"), brand, edge_across()));
    let choices: Vec<_> = panel
        .choices
        .iter()
        .enumerate()
        .map(|(at, (graphic, words))| {
            row(
                at + after,
                words.clone(),
                false,
                Command::TakeStyle(*graphic),
            )
        })
        .collect();
    let none = panel
        .choices
        .is_empty()
        .then(|| label("Nothing on this canvas is made by this tool").color(colors::DIM));
    let more =
        (panel.more > 0).then(|| label(format!("and {} more", panel.more)).color(colors::DIM));
    let whole = sized_box(
        flex_col((
            heading("Current Style"),
            row(0, panel.current.clone(), true, Command::Styles),
            edge_across(),
            brand,
            heading("Canvas Styles"),
            none,
            choices,
            more,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(4.0)),
    )
    .fixed_width(Length::const_px(STYLES_WIDTH))
    .padding(Length::const_px(10.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(8.0));
    let whole = press_watch(whole, move |app: &mut App, _| {
        app.run(id, Command::StylesPress { inside: true });
    })
    .on_down();
    // Below the well, which is at the left of the toolbar after the
    // sidebar's switch. The layer that places it covers the whole window,
    // and a press anywhere on it but the panel, the well included, puts
    // the panel away: what is under it hears nothing of that press.
    Some(
        press_watch(
            flex_col((
                xilem::view::FlexSpacer::Fixed(Length::const_px(STYLES_AT.1)),
                flex_row((
                    xilem::view::FlexSpacer::Fixed(Length::const_px(STYLES_AT.0)),
                    whole,
                    xilem::view::FlexSpacer::Flex(1.0),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start),
                xilem::view::FlexSpacer::Flex(1.0),
            )),
            move |app: &mut App, _| app.run(id, Command::StylesPress { inside: false }),
        )
        .on_down(),
    )
}

/// The panel a color is chosen in, beside the swatch it was opened from
/// (the owner's design, 3 December 2026): the brand's squares and the
/// document's own colors, the picker, the color's hex, which brand is
/// in use and a button to add the color to it, and Cancel and Done. What is chosen shows on the drawing at once;
/// it is kept, in one step, by Done, Return, Tab or a press anywhere else,
/// and put back by Cancel or Escape.
fn color_panel(win: &Win, open: &Open, top: f64) -> Option<impl WidgetView<App> + use<>> {
    let panel = win.color_panel.as_ref()?;
    let id = win.id;
    let name = panel.name;
    let now = win.panel_color().unwrap_or([0, 0, 0, 255]);
    let brand = &win.brand;
    let [red, green, blue, alpha] = now;
    let hex = if alpha == 255 {
        format!("#{red:02X}{green:02X}{blue:02X}")
    } else {
        format!("#{red:02X}{green:02X}{blue:02X}{alpha:02X}")
    };
    let used = used_besides(&open.colors, &brand.colors);
    let used = (!used.is_empty()).then(|| {
        (
            label("In this document").color(colors::DIM),
            squares(id, &used, |rgba| Command::ColorPanel(PanelDo::Square(rgba))),
        )
    });
    // A color the brand lacks can be added to it. Taking colors out,
    // loading, saving and restoring brands wait for a window of their
    // own (the owner's decision, 3 December 2026). The button is always
    // there, and greyed for a color the brand has, so that the panel
    // stays the same height whatever is chosen: one that grew or shrank
    // was moved to stay in the window, and jumped under the pointer.
    let in_brand = brand.colors.contains(&[red, green, blue, 255]);
    let add = row(
        xilem::view::button(label("Add to brand"), move |app: &mut App| {
            app.run(id, Command::Brand(BrandDo::Keep(name)));
        })
        .disabled(in_brand),
    );
    let choices = brand
        .names
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), Command::Brand(BrandDo::Choose(index))))
        .collect();
    let brands = named("Brand", pick(id, choices, Some(brand.current)));
    let whole = sized_box(
        flex_col((
            heading(color_title(name)),
            squares(id, &brand.colors, |rgba| {
                Command::ColorPanel(PanelDo::Square(rgba))
            }),
            used,
            color_picker(now, move |app: &mut App, rgba, _done| {
                app.run(id, Command::ColorPanel(PanelDo::Try(rgba)));
            }),
            named(
                "Hex",
                typed_field(win, WindowSetting::ColorHex.name(), hex, 110.0),
            ),
            edge_across(),
            brands,
            add,
            edge_across(),
            row((
                xilem::view::FlexSpacer::Flex(1.0),
                // Each says its key (the owner's wish, 3 December 2026).
                command_button(id, "Cancel (Esc)", Command::ColorPanel(PanelDo::Cancel)),
                command_button(id, "Done (Return)", Command::ColorPanel(PanelDo::Done)),
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(6.0)),
    )
    .fixed_width(Length::const_px(COLOR_PANEL_WIDTH))
    .padding(Length::const_px(10.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(8.0));
    let whole = press_watch(whole, move |app: &mut App, _| {
        app.run(id, Command::ColorPanel(PanelDo::Press { inside: true }));
    })
    .on_down();
    // To the left of the swatch, its top level with the swatch's, so that
    // it hangs beside the inspector over the drawing, moved up if it must
    // be to stay in the window. The layer that places it covers the
    // window, and a press anywhere on it but the panel keeps the color and
    // closes the panel: what is under it hears nothing of that press.
    Some(
        press_watch(
            beside(whole, below(panel.place, top)),
            move |app: &mut App, _| {
                app.run(id, Command::ColorPanel(PanelDo::Press { inside: false }));
            },
        )
        .on_down(),
    )
}

/// The menu of what can be done to what was pressed on with the second
/// button, where it was pressed: each row a command of the window's menus,
/// with its name, its key, and whether it can be done now, as the menus
/// have them (3 December 2026).
fn context_menu(
    win: &Win,
    open: &Open,
    menus: &[Menu<Command>],
    top: f64,
) -> Option<impl WidgetView<App> + use<>> {
    let (at, _, about) = win.context_menu?;
    let id = win.id;
    let entry = |command: Command| {
        menus
            .iter()
            .flat_map(|menu| menu.items.iter())
            .find_map(|item| match item {
                Item::Entry(entry) if entry.command == command => Some(entry.clone()),
                _ => None,
            })
    };
    // On something: what is done to what is selected; on nothing, what
    // is done to the canvas.
    // Turning, only where a shape is chosen (the owner's wish, 3 December
    // 2026).
    let turnable = entry(Command::Turn(90.0)).is_some_and(|entry| entry.enabled);
    let commands: Vec<Option<Command>> = if about != ContextOf::Drawing {
        Vec::new()
    } else if open.selection.is_empty() {
        vec![Some(Command::Paste), None, Some(Command::SelectAll)]
    } else {
        let turns = if turnable {
            vec![Some(Command::Turn(-90.0)), Some(Command::Turn(90.0)), None]
        } else {
            Vec::new()
        };
        [
            vec![
                Some(Command::Cut),
                Some(Command::Copy),
                Some(Command::Paste),
                Some(Command::Duplicate),
                Some(Command::Delete),
                None,
                Some(Command::Order(Depth::Front)),
                Some(Command::Order(Depth::Back)),
                None,
            ],
            turns,
            vec![
                Some(Command::Group),
                Some(Command::Ungroup),
                None,
                Some(Command::Stencils(StencilDo::AddSelection)),
            ],
            // The brand's styles that would give something to what is
            // selected (the owner's design, 3 December 2026).
            win.brand
                .brand
                .styles
                .iter()
                .enumerate()
                .filter(|(index, _)| win.brand_style_applies(*index))
                .map(|(index, _)| Some(Command::ApplyBrandStyle(index)))
                .fold(Vec::new(), |mut rows, row| {
                    if rows.is_empty() {
                        rows.push(None);
                    }
                    rows.push(row);
                    rows
                }),
        ]
        .concat()
    };
    let mut entries: Vec<Option<Entry<Command>>> = commands
        .into_iter()
        .map(|command| command.and_then(entry))
        .collect();
    // What is selected can be moved to any other layer of the canvas (the
    // owner's wishes, 4 December 2026: in place of a button on each
    // layer's row, and every other layer listed). One that is locked is
    // listed greyed, as nothing can be put on it; one that is hidden can be
    // moved to, and what is moved then goes out of sight.
    if about == ContextOf::Drawing && !open.selection.is_empty() {
        let on = &open.loaded.document.canvases[open.canvas];
        let mut moves = on
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| {
                // Not one that holds all of it already.
                !open
                    .selection
                    .iter()
                    .all(|id| layer.graphics.iter().any(|top| top.id == *id))
            })
            .map(|(index, layer)| {
                Some(
                    Entry::new(
                        Command::MoveToLayer(index),
                        format!("Move to Layer “{}”", menu_words(&layer.name)),
                    )
                    .enabled(!layer.locked),
                )
            })
            .peekable();
        if moves.peek().is_some() {
            entries.push(None);
            entries.extend(moves);
        }
    }
    // On a canvas's name in the sidebar: that canvas, which need not be the
    // one showing (the owner's wish, 4 December 2026).
    if let ContextOf::Canvas(canvas) = about {
        let several = open.loaded.document.canvases.len() > 1;
        entries = vec![Some(
            Entry::new(Command::DeleteCanvasAt(canvas), "Delete Canvas").enabled(several),
        )];
    }
    // On a layer's name: that layer, which need not be the one in hand (the
    // owner's wish, 4 December 2026, in place of the buttons under the
    // list). A canvas keeps one layer at least.
    // On the gear of the bar between the outline and the pieces: the
    // stencil selected, whose name is on that bar (the owner's design, 5
    // December 2026: "Edit", "Edit Duplicate" and "Delete"). One that
    // comes with the program has no file, to edit or to delete; a copy of
    // it can be made and edited. Under a rule, what is about no stencil
    // that is there (the owner's words for them, the same day): Create
    // Empty Stencil, and Load Stencil…, which takes a stencil's file into
    // a person's own.
    if about == ContextOf::Stencil {
        let selected = win
            .stencils
            .selected
            .and_then(|index| win.stencils.library.get(index));
        let own = selected.is_some_and(|stencil| stencil.path.is_some());
        let folder = win.stencils.folder.is_some();
        entries = vec![
            Some(Entry::new(Command::Stencils(StencilDo::Edit), "Edit").enabled(own)),
            Some(
                Entry::new(
                    Command::Stencils(StencilDo::EditDuplicate),
                    "Edit Duplicate",
                )
                .enabled(selected.is_some() && folder),
            ),
            Some(Entry::new(Command::Stencils(StencilDo::Delete), "Delete").enabled(own && folder)),
            None,
            Some(
                Entry::new(
                    Command::Stencils(StencilDo::CreateEmpty),
                    "Create Empty Stencil",
                )
                .enabled(folder),
            ),
            Some(
                Entry::new(Command::Stencils(StencilDo::Install), "Load Stencil…").enabled(folder),
            ),
        ];
    }
    if let ContextOf::Layer(layer) = about {
        let several = open.loaded.document.canvases[open.canvas].layers.len() > 1;
        entries = vec![Some(
            Entry::new(Command::DeleteLayer(layer), "Delete Layer").enabled(several),
        )];
    }
    let rows: Vec<_> = entries
        .into_iter()
        .map(|entry| {
            let row = entry.map(|entry| {
                let key = entry
                    .shortcut
                    .map(|key| key.label(Platform::here()))
                    .unwrap_or_default();
                let words = if entry.enabled {
                    colors::TEXT
                } else {
                    colors::DIM
                };
                let command = entry.command;
                xilem::view::button(
                    flex_row((
                        // Words too long for the menu, a layer's name in
                        // them, end in "…" at its edge.
                        diagrand_ui_kit::elided_label(
                            entry.label.to_string(),
                            crate::rows::TEXT,
                            words,
                        )
                        .flex(1.0),
                        label(key).color(colors::DIM),
                    ))
                    .gap(Length::const_px(16.0)),
                    move |app: &mut App| {
                        // The menu goes first: some commands are the
                        // program's, and never reach the window.
                        app.run(id, Command::ContextMenu { inside: None });
                        app.run(id, command);
                    },
                )
                .disabled(!entry.enabled)
                .background_color(colors::BAR)
                .border_color(xilem::Color::TRANSPARENT)
                .padding(Length::const_px(3.0))
            });
            match row {
                Some(row) => Either::A(row),
                None => Either::B(edge_across()),
            }
        })
        .collect();
    let whole = sized_box(
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(0.0)),
    )
    .fixed_width(Length::const_px(CONTEXT_WIDTH))
    .padding(Length::const_px(4.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(6.0));
    let whole = press_watch(whole, move |app: &mut App, _| {
        app.run(id, Command::ContextMenu { inside: Some(true) });
    })
    .on_down();
    // At the pointer, to its right where there is room, kept inside the
    // window. The layer that places it covers the window: a press anywhere
    // else closes it, and is heard by nothing under it.
    let anchor = below(kurbo::Rect::from_origin_size(at, (0.0, 0.0)), top);
    Some(
        press_watch(
            beside(whole, anchor).to_the_right(),
            move |app: &mut App, _| {
                app.run(
                    id,
                    Command::ContextMenu {
                        inside: Some(false),
                    },
                );
            },
        )
        .on_down(),
    )
}

/// How wide the menu of the second button is.
const CONTEXT_WIDTH: f64 = 220.0;

/// What a color property is called at the head of its panel.
fn color_title(name: &str) -> &'static str {
    match name {
        "fill.color" => "Fill color",
        "fill.color2" => "Second fill color",
        "stroke.color" => "Stroke color",
        "shadow.color" => "Shadow color",
        "text.color" => "Text color",
        _ if WindowSetting::of(name) == Some(WindowSetting::CanvasBackground) => "Background color",
        _ => "Color",
    }
}

/// How wide the panel a color is chosen in is, inside its padding.
const COLOR_PANEL_WIDTH: f64 = 290.0;

/// How wide the panel an equation is edited in is, and how tall its field
/// and its picture: always the same, so that a panel held against the edge
/// of the window does not jump as it is typed in.
const EQUATION_PANEL_WIDTH: f64 = 340.0;
const EQUATION_FIELD_HEIGHT: f64 = 86.0;
const EQUATION_PICTURE_HEIGHT: f64 = 110.0;
const EQUATION_MESSAGE_HEIGHT: f64 = 34.0;
/// The size an equation is set at in the panel's picture, before it is
/// made smaller to fit.
const EQUATION_PICTURE_SIZE: f64 = 22.0;

/// The panel an equation is edited in, beside its shape (Plan/20, section
/// 6): the LaTeX to type in above, a new line at Return, and below, the
/// equation as it will look, drawn again as it is typed; or, where the
/// LaTeX cannot be read, what is wrong with it, the shape meanwhile showing
/// its words. Tab or Done keeps what was typed, Escape or Cancel puts it
/// back, and a press anywhere else keeps it, as with the color panel.
fn equation_panel(win: &Win, top: f64) -> Option<impl WidgetView<App> + use<>> {
    use xilem::masonry::widgets::InsertNewline;
    let panel = win.equation_panel.as_ref()?;
    let id = win.id;
    let set = diagrand_math::set(&panel.latex, EQUATION_PICTURE_SIZE, [0, 0, 0, 255]);
    // What RaTeX says of LaTeX it cannot read may quote it: it is shown as
    // anything from a file is.
    let wrong = match &set {
        Ok(_) if panel.latex.trim().is_empty() => "Type LaTeX, such as E = mc^2".to_owned(),
        Ok(_) => String::new(),
        Err(why) => diagrand_engine::shown::fit_to_show(&format!("Cannot be read: {why}"), 90),
    };
    let equation = set.ok().filter(|_| !panel.latex.trim().is_empty());
    let readable = equation.is_some();
    let picture = xilem::view::canvas(move |_: &mut App, _, scene, size| {
        let mut painter = xilem::masonry::imaging::Painter::new(scene);
        let whole = xilem::masonry::kurbo::Rect::from_origin_size((0.0, 0.0), size);
        painter.fill_rect(whole, colors::BAR);
        let Some(equation) = &equation else {
            return;
        };
        // In the middle, made smaller to fit, never larger.
        let room = (size.width - 16.0, size.height - 16.0);
        let scale = (room.0 / equation.width)
            .min(room.1 / equation.height())
            .min(1.0);
        if !(scale.is_finite() && scale > 0.0) {
            return;
        }
        let place = xilem::masonry::kurbo::Affine::translate((
            (size.width - equation.width * scale) / 2.0,
            (size.height - equation.height() * scale) / 2.0,
        )) * xilem::masonry::kurbo::Affine::scale(scale);
        for part in &equation.parts {
            let [red, green, blue, alpha] = part.color;
            let color = xilem::Color::from_rgba8(red, green, blue, alpha);
            let path = place * part.path.clone();
            match part.stroke {
                None => painter.fill(&path, color).draw(),
                Some(width) => painter
                    .stroke(
                        &path,
                        &xilem::masonry::kurbo::Stroke::new(width * scale),
                        color,
                    )
                    .draw(),
            }
        }
    })
    .alt_text("The equation as it will look");
    let typed = move |app: &mut App, latex: String| {
        if let Some(win) = app.win(id) {
            win.equation_typed(latex);
        }
    };
    let focus = move |app: &mut App, inside: bool| {
        if let Some(win) = app.win(id) {
            win.field_focus(WindowSetting::Equation.name(), inside);
        }
    };
    let field = focus_watch(
        text_input(panel.latex.clone(), typed)
            .text_size(crate::rows::TEXT)
            .insert_newline(InsertNewline::OnEnter)
            .placeholder("LaTeX"),
        focus,
    )
    .label(WindowSetting::Equation.name());
    let whole = sized_box(
        flex_col((
            heading("Equation"),
            sized_box(field).fixed_height(Length::const_px(EQUATION_FIELD_HEIGHT)),
            sized_box(picture)
                .fixed_height(Length::const_px(EQUATION_PICTURE_HEIGHT))
                .border(colors::CONTROL_EDGE, Length::const_px(1.0)),
            // Always there, and two lines high, so that the panel keeps
            // its height.
            sized_box(
                label(wrong)
                    .color(if readable {
                        colors::DIM
                    } else {
                        xilem::Color::from_rgb8(0xB0, 0x24, 0x24)
                    })
                    .line_break_mode(xilem::masonry::properties::LineBreaking::WordWrap),
            )
            .fixed_height(Length::const_px(EQUATION_MESSAGE_HEIGHT)),
            row((
                xilem::view::FlexSpacer::Flex(1.0),
                command_button(
                    id,
                    "Cancel (Esc)",
                    Command::EquationPanel(EquationDo::Cancel),
                ),
                command_button(id, "Done (Tab)", Command::EquationPanel(EquationDo::Done)),
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(6.0)),
    )
    .fixed_width(Length::const_px(EQUATION_PANEL_WIDTH))
    .padding(Length::const_px(10.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(8.0));
    let whole = press_watch(whole, move |app: &mut App, _| {
        app.run(
            id,
            Command::EquationPanel(EquationDo::Press { inside: true }),
        );
    })
    .on_down();
    // Beside the shape, to its right where there is room. A press
    // anywhere on the layer but the panel keeps what was typed and closes
    // it.
    Some(
        press_watch(
            beside(whole, below(panel.place, top)).to_the_right(),
            move |app: &mut App, _| {
                app.run(
                    id,
                    Command::EquationPanel(EquationDo::Press { inside: false }),
                );
            },
        )
        .on_down(),
    )
}

/// How wide the panel of styles is.
const STYLES_WIDTH: f64 = 340.0;

/// How wide the words of one of its rows are: what is left of the panel
/// once its padding, a row's padding, the picture and the gap are taken.
const STYLES_WORDS: f64 = STYLES_WIDTH - 2.0 * 10.0 - 2.0 * 4.0 - (THUMBNAIL.0 / 3.0 + 8.0) - 8.0;

/// Where its top left corner is in the window's contents, under the well.
const STYLES_AT: (f64, f64) = (48.0, 44.0);

/// The question put before a window with changes not saved is closed,
/// over a veil, as the export sheet is: whether to save them first. It is
/// asked here and not in a dialog of the system's, which on Linux needed
/// another program to be installed.
pub(crate) fn question_sheet(id: WindowId, name: &str) -> impl WidgetView<App> + use<> {
    let answer = move |answer: Answer| move |app: &mut App| app.run(id, Command::Answer(answer));
    let save = xilem::view::button(label("Save").color(colors::ON_STRONG), answer(Answer::Save))
        .background_color(colors::ACCENT);
    let whole = sized_box(
        flex_col((
            heading(&format!("Do you want to save the changes made to {name}?")),
            label("Your changes will be lost if you don’t save them."),
            flex_row((
                text_button("Don’t Save", answer(Answer::Discard)),
                xilem::view::FlexSpacer::Flex(1.0),
                text_button("Cancel", answer(Answer::Cancel)),
                save,
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(12.0)),
    )
    .fixed_width(Length::const_px(QUESTION_WIDTH))
    .padding(Length::const_px(16.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(10.0));
    on_veil(whole)
}

/// The sheet that offers back what a Diagrand which did not end as it
/// should left: each document whose changes were not saved, where its file
/// is and how long ago the copy was kept, with Open and Discard; and Open
/// All, Discard All and Later, which leaves them to be offered next time
/// (the owner's design, 4 December 2026).
fn recover_sheet(win: &Win) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let doing = move |what: RecoverDo| move |app: &mut App| app.run(id, Command::Recover(what));
    let rows: Vec<_> = win
        .recovering
        .iter()
        .enumerate()
        .map(|(at, left)| {
            let place = match left.note.original.as_deref().and_then(Path::parent) {
                Some(folder) => format!("in {}", menu_words(&folder.display().to_string())),
                None => "never saved".to_owned(),
            };
            let mut about = format!("{place}, changed {}", autosave::ago(left.note.written));
            if left.changed_since {
                about.push_str("; its file has been changed since");
            }
            flex_row((
                flex_col((
                    diagrand_ui_kit::elided_label(
                        menu_words(&left.note.name),
                        crate::rows::TEXT,
                        colors::TEXT,
                    )
                    .bold(true),
                    diagrand_ui_kit::elided_label(about, crate::rows::TEXT, colors::DIM)
                        .wraps(true),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::const_px(2.0))
                .flex(1.0),
                text_button("Discard", doing(RecoverDo::Discard(at))),
                text_button("Open", doing(RecoverDo::Open(at))),
            ))
            .gap(Length::const_px(8.0))
        })
        .collect();
    let open_all = xilem::view::button(
        label("Open All").color(colors::ON_STRONG),
        doing(RecoverDo::OpenAll),
    )
    .background_color(colors::ACCENT);
    let whole = sized_box(
        flex_col((
            heading("Changes that were not saved"),
            label("Diagrand did not end as it should, and kept these copies of documents with changes that were not saved.")
                .line_break_mode(xilem::masonry::properties::LineBreaking::WordWrap),
            flex_col(rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::const_px(10.0)),
            flex_row((
                text_button("Discard All", doing(RecoverDo::DiscardAll)),
                xilem::view::FlexSpacer::Flex(1.0),
                text_button("Later (Esc)", doing(RecoverDo::Later)),
                open_all,
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(12.0)),
    )
    .fixed_width(Length::const_px(RECOVER_WIDTH))
    .padding(Length::const_px(16.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(10.0));
    on_veil(whole)
}

/// The panel of what is found wrong on the canvas showing (Arrange ▸
/// Check Diagram; the owner's design, 4 December 2026): each finding in
/// words, the things it is about by their names, with Show, Fix where
/// there is a fix, and Dismiss. It is worked out by the worker, again
/// after each change.
fn checks_panel(win: &Win, open: &Open, checking: &Checking) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let doing = move |what: CheckDo| move |app: &mut App| app.run(id, Command::Checks(what));
    let canvas = &open.loaded.document.canvases[open.canvas];
    let rows: Vec<_> = checking
        .findings
        .iter()
        .enumerate()
        .map(|(at, finding)| {
            let fixable = finding.fix.as_deref().is_some_and(|fix| {
                diagrand_engine::check::fix_commands(fix, canvas, open.canvas).is_some()
            });
            let (kind, color) = match finding.severity {
                diagrand_engine::check::Severity::Warning => ("Warning", colors::TEXT),
                diagrand_engine::check::Severity::Note => ("Note", colors::DIM),
            };
            flex_col((
                diagrand_ui_kit::elided_label(kind, crate::rows::TEXT, color).bold(true),
                diagrand_ui_kit::elided_label(
                    finding_words(finding, canvas),
                    crate::rows::TEXT,
                    colors::TEXT,
                )
                .wraps(true),
                flex_row((
                    text_button("Show", doing(CheckDo::Show(at))),
                    fixable.then(|| text_button("Fix", doing(CheckDo::Fix(at)))),
                    xilem::view::FlexSpacer::Flex(1.0),
                    text_button("Dismiss", doing(CheckDo::Dismiss(at))),
                ))
                .gap(Length::const_px(6.0)),
                edge_across(),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(4.0))
        })
        .collect();
    let looking = checking.shown < checking.asked;
    let said = match (checking.findings.len(), looking) {
        (0, true) => "Looking…".to_owned(),
        (0, false) => "Nothing to look at on this canvas.".to_owned(),
        (1, _) => "1 thing to look at".to_owned(),
        (count, _) => format!("{count} things to look at"),
    };
    // On the pale yellow of the band for errors (the owner's wish, 5
    // December 2026): what is found wrong is news of the same kind.
    crate::rows::panel_on(
        (
            flex_row((
                heading("Check"),
                xilem::view::FlexSpacer::Flex(1.0),
                text_button("Close", doing(CheckDo::Toggle)),
            )),
            label(said).color(colors::DIM),
            rows,
        ),
        CHECKS_WIDTH,
        colors::MESSAGE,
    )
}

/// How wide the panel of what is found wrong is.
const CHECKS_WIDTH: f64 = 250.0;

/// A finding in words, each thing it names by number named by its name or
/// kind (as the sidebar names it), and the words from the document it is
/// about, if any, after it in quotes.
pub(crate) fn finding_words(
    finding: &diagrand_engine::check::Finding,
    canvas: &diagrand_model::Canvas,
) -> String {
    let mut words = String::new();
    let mut rest = finding.message.as_str();
    while let Some(at) = rest.find('#') {
        words.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        let named = after[..digits]
            .parse::<i64>()
            .ok()
            .and_then(|id| canvas.find(id))
            .map(|graphic| {
                format!(
                    "“{}”",
                    menu_words(&crate::sidebar::object_title_on(graphic, canvas))
                )
            });
        match named {
            Some(named) => words.push_str(&named),
            None => words.push_str(&rest[at..at + 1 + digits]),
        }
        rest = &after[digits..];
    }
    words.push_str(rest);
    if let Some(subject) = &finding.subject {
        words.push_str(&format!(" “{}”", menu_words(subject)));
    }
    words
}

/// How wide the sheet that offers back copies left over is.
const RECOVER_WIDTH: f64 = 520.0;

/// How wide each of the buttons of the empty window is.
const START_BUTTON: f64 = 210.0;

/// The pop-up a new document's brand is chosen from.
fn brand_choice(win: &Win) -> impl WidgetView<App> + use<> {
    let choices = win
        .brand
        .names
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), Command::NewDoc(NewDo::Brand(index))))
        .collect();
    sized_box(pick(win.id, choices, Some(win.new_brand)).label("new.brand"))
        .fixed_width(Length::const_px(160.0))
}

/// The sheet File ▸ New puts up in a window with a document, over a veil
/// as the others are: the brand the new document is to be made in, Light
/// chosen to begin with (the owner's wish, 3 December 2026), and Cancel
/// and Create, each saying its key.
fn new_sheet(win: &Win) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let doing = move |what: NewDo| move |app: &mut App| app.run(id, Command::NewDoc(what));
    let create = xilem::view::button(
        label("Create (Return)").color(colors::ON_STRONG),
        doing(NewDo::Create),
    )
    .background_color(colors::ACCENT);
    let whole = sized_box(
        flex_col((
            heading("New Document"),
            named("Brand", brand_choice(win)),
            flex_row((
                xilem::view::FlexSpacer::Flex(1.0),
                text_button("Cancel (Esc)", doing(NewDo::Cancel)),
                create,
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(12.0)),
    )
    .fixed_width(Length::const_px(320.0))
    .padding(Length::const_px(16.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(10.0));
    on_veil(whole)
}

/// How wide the question before closing is.
const QUESTION_WIDTH: f64 = 420.0;

/// A sheet in the middle of the window, over a veil that keeps the pointer
/// off everything else in it.
pub(crate) fn on_veil<V: WidgetView<App>>(sheet: V) -> impl WidgetView<App> + use<V> {
    let veil = flex_col(flex_row(xilem::view::FlexSpacer::Flex(1.0)).flex(1.0))
        .background_color(xilem::Color::from_rgba8(0, 0, 0, 0x40));
    // Room round the sheet takes up what the sheet does not need, so
    // that it is as tall as what is in it and no taller.
    let room = || xilem::view::FlexSpacer::Flex(1.0);
    let middle = flex_col((room(), flex_row((room(), sheet, room())), room()));
    xilem::view::zstack((veil, middle))
}

/// The sheet pictures of the document are exported from, over a veil that
/// keeps the pointer off everything else in the window: the kinds of
/// picture across its top, what can be said of the one chosen at its
/// left, a small picture of what will be exported at its right, and the
/// means to go on or to give up along its foot.
pub(crate) fn export_sheet(
    win: &Win,
    open: &Open,
    sheet: &ExportSheet,
) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let how = sheet.how;
    let document = &open.loaded.document;
    let canvases = document.canvases.len();
    let doing = move |what: ExportDo| move |app: &mut App| app.run(id, Command::Exporting(what));
    let formats = [Format::Png, Format::Svg, Format::Pdf, Format::Xml];
    let kind = pick(
        id,
        formats
            .iter()
            .map(|format| {
                let title = format.title().to_owned();
                (title, Command::Exporting(ExportDo::As(*format)))
            })
            .collect(),
        formats.iter().position(|format| *format == how.format),
    );
    let about = match how.format {
        Format::Png => "PNG bitmap image (.png)",
        Format::Svg => "SVG vector drawing (.svg)",
        Format::Pdf => "PDF vector image (.pdf)",
        Format::Xml => "The document as text (.graffle)",
    };
    // As XML the whole document goes, as it is: there is nothing to choose
    // about how it is drawn (the owner found the picture's settings there
    // a little cheesy, 4 December 2026).
    let xml = how.format == Format::Xml;
    let check = |title: &str, on: bool, turn: fn(bool) -> ExportDo| {
        xilem::view::checkbox(title.to_owned(), on, move |app: &mut App, on: bool| {
            app.run(id, Command::Exporting(turn(on)));
        })
        .text_size(crate::rows::TEXT)
    };
    // One of two, from a list.
    let either = |one: &str, other: &str, first: bool, turn: fn(bool) -> ExportDo| {
        let options = vec![
            (one.to_owned(), Command::Exporting(turn(true))),
            (other.to_owned(), Command::Exporting(turn(false))),
        ];
        pick(id, options, Some(usize::from(!first)))
    };
    // How much is exported: the canvas showing, all there are, or what is
    // selected, where something is.
    let mut areas = vec![
        (
            "Current Canvas".to_owned(),
            Command::Exporting(ExportDo::Whole(false)),
        ),
        (
            "Entire Document".to_owned(),
            Command::Exporting(ExportDo::Whole(true)),
        ),
    ];
    if !win.chosen().is_empty() {
        areas.push((
            "Selection".to_owned(),
            Command::Exporting(ExportDo::Selection),
        ));
    }
    let now = if how.selected {
        2
    } else {
        usize::from(how.whole)
    };
    let area = (!xml).then(|| row((heading("Export area:"), pick(id, areas, Some(now)))));
    // Only a PDF has pages, and only several canvases need them.
    let paging = (how.format == Format::Pdf && how.whole && canvases > 1).then(|| {
        row((
            heading("Paging:"),
            either("Multi-Page", "Individual Files", how.paged, ExportDo::Paged),
        ))
    });
    let folder = how.makes_folder(canvases);
    let into = folder.then(|| {
        label("Each canvas has a file of its own, in a folder you name.").color(colors::DIM)
    });
    // How fine a bitmap is: so many pixels to the inch, typed. A point
    // is a seventy-second of an inch, so 72 is a pixel to the point.
    let bitmap = how.format == Format::Png;
    let fineness = bitmap.then(|| {
        row((
            heading("Resolution:"),
            typed_field(
                win,
                WindowSetting::ExportPpi.name(),
                format!("{:.0}", how.scale * 72.0),
                64.0,
            ),
            label("pixels per inch"),
        ))
    });
    // What XML is, in place of the settings of a picture.
    // Words that wrap, in no more room than is left of the preview (the
    // owner found them running under it, 4 December 2026).
    let as_text = xml.then(|| {
        sized_box(
            flex_col((
                diagrand_ui_kit::elided_label(
                    "Every canvas, layer and object, as text.",
                    crate::rows::TEXT,
                    colors::TEXT,
                )
                .wraps(true),
                diagrand_ui_kit::elided_label(
                    "Diagrand and OmniGraffle open it as they open any document. It can be \
                     read, and compared with another, line by line. Pictures cannot go in \
                     it: a document with one is not exported.",
                    crate::rows::TEXT,
                    colors::DIM,
                )
                .wraps(true),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(4.0)),
        )
        .fixed_width(Length::const_px(SHEET_OPTIONS))
    });
    let options = flex_col((
        row((heading("Format:"), kind, label(about).color(colors::DIM))),
        (!xml).then(|| {
            check(
                "Transparent background",
                how.transparent,
                ExportDo::Transparent,
            )
        }),
        area,
        (!xml).then(|| {
            check(
                "Include non-printing layers",
                how.non_printing,
                ExportDo::NonPrinting,
            )
        }),
        paging,
        into,
        fineness,
        as_text,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::const_px(10.0));

    // What will be exported: the name of the file the canvas shown goes
    // into, how large the picture and the file are, and the picture.
    let extension = how.format.extension();
    let name = if folder {
        crate::work::file_names(document, extension)
            .into_iter()
            .nth(sheet.page)
            .unwrap_or_default()
    } else {
        let stem = Path::new(&open.loaded.name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "diagram".into());
        // Not the document's own name, which it would be written over.
        if xml {
            format!("{stem} (XML).{extension}")
        } else {
            format!("{stem}.{extension}")
        }
    };
    let size = if xml {
        Some(if canvases == 1 {
            "1 canvas".to_owned()
        } else {
            format!("{canvases} canvases")
        })
    } else {
        sheet.preview.as_ref().map(|preview| {
            let (width, height) = preview.points;
            let mut size = if bitmap {
                format!(
                    "{:.0} × {:.0} px",
                    (width * how.scale).ceil(),
                    (height * how.scale).ceil()
                )
            } else {
                format!("{width:.0} × {height:.0} pt")
            };
            if let Some(bytes) = preview.bytes {
                size.push_str("  ·  ");
                size.push_str(&crate::work::size_text(bytes));
            }
            size
        })
    };
    let picture = match &sheet.preview {
        Some(preview) => Either::A(image(preview.picture.clone())),
        None => Either::B(label("Drawing…").color(colors::DIM)),
    };
    // With every canvas exported, each can be turned to and looked at.
    let turning = (how.whole && canvases > 1).then(|| {
        let which = if folder { "File" } else { "Page" };
        row((
            icon_button(
                &icons::PREVIOUS,
                "Previous Canvas",
                false,
                doing(ExportDo::Turn(-1)),
            ),
            icon_button(
                &icons::FOLDED,
                "Next Canvas",
                false,
                doing(ExportDo::Turn(1)),
            ),
            label(format!("{which} {} of {canvases}", sheet.page + 1)).color(colors::DIM),
        ))
    });
    let shown = flex_col((
        heading(&name),
        label(size.unwrap_or_default()).color(colors::DIM),
        sized_box(picture)
            .fixed_width(Length::const_px(SHEET_PREVIEW.0))
            .fixed_height(Length::const_px(SHEET_PREVIEW.1)),
        turning,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::const_px(4.0))
    .padding(Length::const_px(12.0))
    .background_color(colors::PANEL)
    .corner_radius(Length::const_px(8.0));

    let go = xilem::view::button(
        label("Export…").color(colors::ON_STRONG),
        doing(ExportDo::Go),
    )
    .background_color(colors::ACCENT);
    let whole = sized_box(
        flex_col((
            flex_row((options.flex(1.0), shown))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(Length::const_px(16.0)),
            flex_row((
                xilem::view::FlexSpacer::Flex(1.0),
                text_button("Cancel", doing(ExportDo::Cancel)),
                go,
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(12.0)),
    )
    .fixed_width(Length::const_px(SHEET_WIDTH))
    .padding(Length::const_px(16.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(10.0));
    on_veil(whole)
}

/// Waits on the system's menu bar and passes on what is chosen there. Each
/// window runs one of these; whichever has the turn hears the next choice,
/// and when its window closes the turn passes to another.
pub(crate) async fn menu_events(proxy: MessageProxy<MenuMessage>, events: Option<MenuEvents>) {
    if proxy.message(MenuMessage::Started).is_err() {
        return;
    }
    let Some(events) = events else {
        return;
    };
    loop {
        let chosen = events.lock().await.recv().await;
        let Some(index) = chosen else {
            break;
        };
        if proxy.message(MenuMessage::Chosen(index)).is_err() {
            break;
        }
    }
}

/// The contents of one window.
pub(crate) fn view(style: MenuStyle, win: &Win) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let mut menus = win.menus();
    if style == MenuStyle::InWindow {
        // Where the system has a menu bar, closing a window is in its
        // Window menu and ending the program in the program's own.
        menus[0].items.extend([
            Item::Separator,
            Entry::new(Command::Close, "Close")
                .shortcut(Shortcut::primary('w'))
                .into(),
            Entry::new(Command::Quit, "Quit")
                .shortcut(Shortcut::primary('q'))
                .into(),
        ]);
    }
    let keys = win.keys(style, &menus);
    let run = move |app: &mut App, command: Command| app.run(id, command);
    let contents = match style {
        MenuStyle::InWindow => Either::A(
            flex_col((
                menu_bar(&menus, run).colors(MenuColors::LIGHT),
                body(win, &menus, diagrand_ui_kit::BAR_HEIGHT).flex(1.0),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(0.0)),
        ),
        MenuStyle::System => Either::B(body(win, &menus, 0.0)),
    };
    let background = (
        worker(
            work::run,
            move |app: &mut App, sender| {
                if let Some(win) = app.win(id) {
                    win.employ(sender);
                }
            },
            move |app: &mut App, reply: Reply| app.heard(id, reply),
        ),
        task(
            |proxy, app: &mut App| menu_events(proxy, app.menu_events.clone()),
            |app: &mut App, message: MenuMessage| match message {
                MenuMessage::Started => app.started = true,
                MenuMessage::Chosen(index) => {
                    // The menu bar belongs to no window; what is chosen
                    // there is meant for the one in front.
                    #[cfg(target_os = "macos")]
                    if index == diagrand_ui_kit::NativeMenus::QUIT {
                        return app.quit();
                    }
                    if let Some(command) = app.system_commands.get(index).copied() {
                        app.keyed(true, app.front, command);
                    }
                }
            },
        ),
    );
    // A key the window runs itself: see `App::keyed`.
    let key = move |app: &mut App, command: Command| app.keyed(false, id, command);
    shortcuts(fork(contents, background), keys, key)
        .on_focus(move |app: &mut App, focused| app.focused(id, focused))
}

/// Every window the program has.
pub(crate) fn windows(app: &mut App) -> std::vec::IntoIter<WindowView<App>> {
    app.settle();
    if let Some(menus) = app.front().map(Win::menus) {
        app.show_system_menus(&menus);
    }
    let style = app.menus;
    // A window is the size that suits its document. One the toolkit has
    // not made yet is made that size. One that is there already (the
    // empty window a document is opened in) is asked to change, which it
    // does a moment later; until it has, the picture goes on being fitted
    // to whatever size the canvas comes to.
    let bar = style == MenuStyle::InWindow;
    let mut sizes = Vec::new();
    for win in &mut app.windows {
        let wanted = std::mem::take(&mut win.to_size)
            .then(|| win.fitting_size(bar))
            .flatten();
        if let (true, Some(size)) = (win.made, wanted) {
            app.resizes.ask(win.id, size);
            win.settling = Some(std::time::Instant::now() + SETTLING);
        }
        sizes.push(wanted.filter(|_| !win.made));
        win.made = true;
    }
    let all: Vec<_> = app
        .windows
        .iter()
        .zip(sizes)
        .map(|(win, size)| {
            let id = win.id;
            let position = win.position();
            window(id, win.title(), view(style, win))
                .with_base_color(theme::WINDOW)
                .with_options(move |options| {
                    let options = options
                        .on_close(move |app: &mut App| app.close(id))
                        .with_min_inner_size(xilem::dpi::LogicalSize::new(
                            WINDOW_SMALLEST.0,
                            WINDOW_SMALLEST.1,
                        ));
                    let options = match size {
                        Some((width, height)) => options
                            .with_initial_inner_size(xilem::dpi::LogicalSize::new(width, height)),
                        None => options,
                    };
                    match position {
                        Some(position) => options.with_initial_position(position),
                        None => options,
                    }
                })
        })
        .collect();
    all.into_iter()
}

/// A rectangle in the window's coordinates, in those of the layer below a
/// menu bar `top` high.
fn below(rect: kurbo::Rect, top: f64) -> kurbo::Rect {
    rect - kurbo::Vec2::new(0.0, top)
}

/// A name from a document, fit to be a menu's words: what cannot be shown
/// made a space, and no longer than a menu has room for.
fn menu_words(name: &str) -> String {
    /// The most characters shown.
    const MOST: usize = 40;
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.chars().count() > MOST {
        let short: String = cleaned.chars().take(MOST).collect();
        format!("{}…", short.trim_end())
    } else {
        cleaned.to_owned()
    }
}

/// How wide the export sheet's settings are, left of its preview: the
/// sheet, less its padding, the preview with its own, and the gap between.
const SHEET_OPTIONS: f64 = SHEET_WIDTH - 2.0 * 16.0 - (SHEET_PREVIEW.0 + 2.0 * 12.0) - 16.0;

/// An error as the band shows it. The engine's messages begin small, as
/// the command line prints them after "error: ", and the band says the
/// same.
pub(crate) fn as_error(words: &str) -> String {
    format!("Error: {words}")
}
