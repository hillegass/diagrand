//! A window's contents as views, and all the program's windows.

use super::*;

/// Everything in a window below the menus.
pub(crate) fn body(win: &Win) -> impl WidgetView<App> + use<> {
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
        return Either::A(flex_col((
            label(news),
            button("New", Command::New),
            button("Open…", Command::Open),
        )));
    };

    // Along the top: the panels' switches at the two ends, and between
    // them the tools, the one in hand dark, and the commonest of the
    // arranging commands. What opens and saves is in the menus.
    // Each says what it does, and the key that does the same if there is
    // one, as the menus have it now.
    let menus = win.menus();
    let pictured = move |glyph: &Arc<Glyph>, says: &str, chosen: bool, command: Command| {
        let key = menus
            .iter()
            .flat_map(|menu| menu.items.iter())
            .find_map(|item| match item {
                Item::Entry(entry) if entry.command == command => entry.shortcut,
                _ => None,
            });
        let says = match key {
            Some(key) => format!("{says} ({})", key.label(Platform::here())),
            None => says.to_owned(),
        };
        icon_button(glyph, &says, chosen, move |app: &mut App| {
            app.run(id, command)
        })
    };
    let toolbar = flex_row((
        pictured(&icons::SIDEBAR, "Sidebar", false, Command::Sidebar),
        xilem::view::FlexSpacer::Fixed(Length::const_px(18.0)),
        flex_row((
            pictured(
                &icons::SELECT,
                "Select",
                win.tool == Mode::Select,
                Command::Select,
            ),
            pictured(
                &icons::SHAPE,
                "Shape",
                win.tool == Mode::Shape,
                Command::DrawShape(win.shape),
            ),
            pictured(
                &icons::LINE,
                "Line",
                win.tool == Mode::Line,
                Command::DrawLine,
            ),
            pictured(
                &icons::TEXT,
                "Text",
                win.tool == Mode::Text,
                Command::WriteText,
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
        xilem::view::FlexSpacer::Flex(1.0),
        pictured(&icons::INSPECTOR, "Inspector", false, Command::Inspector),
    ))
    .padding(Length::const_px(7.0))
    .background_color(colors::BAR);

    // Along the bottom: what is selected, and how large the picture is
    // shown, with the means to change that.
    let footer = flex_row((
        xilem::view::FlexSpacer::Flex(1.0),
        label(win.said()).color(colors::DIM),
        xilem::view::FlexSpacer::Flex(1.0),
        pictured(&icons::ZOOM_OUT, "Zoom Out", false, Command::ZoomOut),
        label(format!("{:.0}%", win.zoom * 100.0)),
        pictured(&icons::ZOOM_IN, "Zoom In", false, Command::ZoomIn),
        pictured(&icons::ACTUAL, "Actual Size", false, Command::ActualSize),
        button("Fit in Window", Command::Fit),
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
            .page(open.canvas)
            .refit_until(win.settling)
            .mode(win.tool)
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
    let inspect = win.inspector.then(|| (edge_down(), inspector(win, open)));
    Either::B(
        flex_col((
            toolbar,
            edge_across(),
            flex_row((side, picture.flex(1.0), inspect))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::const_px(0.0))
                .flex(1.0),
            edge_across(),
            footer,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(0.0)),
    )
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
        // Where the system has a menu bar, ending the program is in the
        // program's own menu there.
        menus[0].items.extend([
            Item::Separator,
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
                body(win).flex(1.0),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(0.0)),
        ),
        MenuStyle::System => Either::B(body(win)),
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
                    let options = options.on_close(move |app: &mut App| app.close(id));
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
