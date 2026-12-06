//! A window's menus, and the keys that run commands from the window
//! itself.

use super::*;
use diagrand_text::attributed::Alignment;

impl Win {
    /// The menus, as they stand now.
    /// The commands the menus offer now, for the buttons elsewhere that
    /// run the same ones and are to be dimmed where they would not work.
    pub(crate) fn offered(&self) -> Vec<Command> {
        self.menus()
            .iter()
            .flat_map(|menu| menu.items.iter())
            .filter_map(|item| match item {
                Item::Entry(entry) if entry.enabled => Some(entry.command),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn menus(&self) -> Vec<Menu<Command>> {
        let open = self.open.as_ref();
        let has_document = open.is_some();
        let chosen_points = open.map_or(0, |open| open.points.len());
        let canvas_at = open.map_or(0, |open| open.canvas);
        let canvas_count = open.map_or(0, |open| open.drawn.len());
        // Whether the canvas showing has things snap to its grid.
        let snaps = open.is_some_and(|open| {
            open.loaded
                .document
                .canvases
                .get(open.canvas)
                .is_some_and(|canvas| canvas.grid.snaps)
        });
        let view = |command, label: &'static str, key: char| -> Item<Command> {
            Entry::new(command, label)
                .shortcut(Shortcut::primary(key))
                .enabled(has_document)
                .into()
        };
        let edited = open.is_some_and(Open::edited);
        let untitled = open.is_some_and(|open| open.loaded.path.is_none());
        let can_undo = open.is_some_and(|open| open.session.can_undo());
        let can_redo = open.is_some_and(|open| open.session.can_redo());
        let selected = open.is_some_and(|open| !open.selection.is_empty());
        // While words are typed, Cut and Copy are for what is selected in
        // them.
        let words_chosen = self.words.as_ref().map(|words| !words.selection.is_empty());
        let mut canvases: Vec<Item<Command>> = vec![
            Entry::new(Command::PreviousCanvas, "Previous Canvas")
                .shortcut(Shortcut {
                    primary: true,
                    shift: false,
                    key: KeyName::ArrowUp,
                })
                .enabled(canvas_at > 0)
                .into(),
            Entry::new(Command::NextCanvas, "Next Canvas")
                .shortcut(Shortcut {
                    primary: true,
                    shift: false,
                    key: KeyName::ArrowDown,
                })
                .enabled(canvas_at + 1 < canvas_count)
                .into(),
        ];
        // Making canvases and doing away with them (the owner's wish, 4
        // December 2026: here, and not in the File menu or the sidebar).
        canvases.extend([
            Item::Separator,
            Entry::new(Command::AddCanvas, "Add New Canvas")
                .enabled(open.is_some())
                .into(),
            Entry::new(Command::DeleteCanvas, "Delete Current Canvas")
                .enabled(canvas_count > 1)
                .into(),
        ]);
        if let Some(open) = open {
            canvases.push(Item::Separator);
            for (index, canvas) in open.loaded.document.canvases.iter().enumerate() {
                canvases.push(
                    Entry::new(Command::Canvas(index), canvas_title(index, &canvas.name))
                        .checked(index == open.canvas)
                        .into(),
                );
            }
        }
        // Arranging: what needs one thing selected, or two, or three.
        let chosen = self.chosen().len();
        let arranging = |command, label: &'static str, needs: usize| -> Entry<Command> {
            Entry::new(command, label).enabled(chosen >= needs)
        };
        // Spacing out counts what is selected that is not a line.
        let not_lines = self.open.as_ref().map_or(0, |open| {
            let canvas = &open.loaded.document.canvases[open.canvas];
            self.chosen()
                .iter()
                .filter(|id| {
                    canvas
                        .find(**id)
                        .is_some_and(|graphic| graphic.as_line().is_none())
                })
                .count()
        });
        let spacing = |command, label: &'static str| -> Entry<Command> {
            Entry::new(command, label).enabled(not_lines >= 3)
        };
        // Whether anything selected is locked, and whether anything is not:
        // Unlock is for the one and Lock for the other (the owner found
        // Unlock offered for what was not locked, 4 December 2026).
        let locks = self.open.as_ref().map_or((false, false), |open| {
            let canvas = &open.loaded.document.canvases[open.canvas];
            self.chosen()
                .iter()
                .filter_map(|id| canvas.find(*id))
                .fold((false, false), |(some, not), graphic| {
                    (some || graphic.locked, not || !graphic.locked)
                })
        });
        // Lining up with the grid wants a grid to line up with.
        let has_grid = self.open.as_ref().is_some_and(|open| {
            open.loaded.document.canvases[open.canvas]
                .grid
                .spacing
                .is_some_and(|spacing| spacing.is_finite() && spacing > 0.0)
        });
        // Turning is for shapes; a line has no turn of its own.
        let turnable = not_lines >= 1;
        let arrange: Vec<Item<Command>> = vec![
            arranging(Command::Order(Depth::Front), "Bring to Front", 1)
                .shortcut(Shortcut::primary('f').with_shift())
                .into(),
            arranging(Command::Order(Depth::Forward), "Bring Forward", 1).into(),
            arranging(Command::Order(Depth::Backward), "Send Backward", 1).into(),
            arranging(Command::Order(Depth::Back), "Send to Back", 1)
                .shortcut(Shortcut::primary('b').with_shift())
                .into(),
            Item::Separator,
            arranging(Command::Group, "Group", 2)
                .shortcut(Shortcut::primary('g').with_shift())
                .into(),
            arranging(Command::Ungroup, "Ungroup", 1)
                .shortcut(Shortcut::primary('u').with_shift())
                .into(),
            // Two things exchange places: exactly two that are neither
            // lines nor labels, however many of those are selected too.
            Entry::new(Command::Swap, "Swap")
                .enabled(self.to_swap().is_some())
                .into(),
            Item::Separator,
            // (The owner's wish, 3 December 2026, for the menu of the
            // second button, which takes its rows from these.)
            Entry::new(Command::Turn(-90.0), "Rotate Left 90°")
                .enabled(turnable)
                .into(),
            Entry::new(Command::Turn(90.0), "Rotate Right 90°")
                .enabled(turnable)
                .into(),
            Entry::new(Command::Flip(Axis::Across), "Flip Horizontally")
                .enabled(turnable)
                .into(),
            Entry::new(Command::Flip(Axis::Down), "Flip Vertically")
                .enabled(turnable)
                .into(),
            Item::Separator,
            arranging(Command::Align(Along::Left), "Align Left Edges", 2).into(),
            arranging(Command::Align(Along::Center), "Align Centers", 2).into(),
            arranging(Command::Align(Along::Right), "Align Right Edges", 2).into(),
            arranging(Command::Align(Along::Top), "Align Top Edges", 2).into(),
            arranging(Command::Align(Along::Middle), "Align Middles", 2).into(),
            arranging(Command::Align(Along::Bottom), "Align Bottom Edges", 2).into(),
            Item::Separator,
            spacing(Command::Distribute(Axis::Across), "Space Evenly Across").into(),
            spacing(Command::Distribute(Axis::Down), "Space Evenly Down").into(),
            Item::Separator,
            arranging(Command::SameSize(Axis::Across), "Make Same Width", 2).into(),
            arranging(Command::SameSize(Axis::Down), "Make Same Height", 2).into(),
            arranging(Command::SameSizeBoth, "Make Same Size", 2).into(),
            Entry::new(Command::NaturalSize, "Natural Size")
                .enabled(!self.with_pictures().is_empty())
                .into(),
            Item::Separator,
            Entry::new(Command::AlignToGrid, "Align to Grid")
                .enabled(not_lines >= 1 && has_grid)
                .into(),
            Item::Separator,
            Entry::new(Command::Lock(true), "Lock")
                .shortcut(Shortcut::primary('l'))
                .enabled(locks.1)
                .into(),
            Entry::new(Command::Lock(false), "Unlock")
                .shortcut(Shortcut::primary('l').with_shift())
                .enabled(locks.0)
                .into(),
            Item::Separator,
            // What is found wrong on the canvas, in a panel of its own,
            // only when asked for (the owner's design, 4 December 2026).
            Entry::new(Command::Checks(CheckDo::Toggle), "Check Diagram")
                .shortcut(Shortcut::primary('k').with_shift())
                .checked(self.checking.is_some())
                .enabled(has_document)
                .into(),
        ];
        // The tools, the one in hand ticked. A letter alone takes one.
        let mut tools: Vec<Item<Command>> = vec![
            Entry::new(Command::Select, "Select")
                .shortcut(Shortcut::plain(KeyName::Character('v')))
                .checked(self.tool == Mode::Select)
                .enabled(has_document)
                .into(),
            Item::Separator,
        ];
        for (index, (title, shape)) in SHAPES.into_iter().enumerate() {
            let entry = Entry::new(Command::DrawShape(shape), title)
                .checked(self.tool == Mode::Shape && self.shape == shape)
                .enabled(has_document);
            tools.push(match index {
                0 => entry
                    .shortcut(Shortcut::plain(KeyName::Character('s')))
                    .into(),
                _ => entry.into(),
            });
        }
        tools.extend([
            Item::Separator,
            Entry::new(Command::DrawLine, "Line")
                .shortcut(Shortcut::plain(KeyName::Character('c')))
                .checked(self.tool == Mode::Line)
                .enabled(has_document)
                .into(),
            Entry::new(Command::WriteText, "Text")
                .shortcut(Shortcut::plain(KeyName::Character('t')))
                .checked(self.tool == Mode::Text)
                .enabled(has_document)
                .into(),
            Entry::new(Command::PlaceMagnets, "Magnet")
                .shortcut(Shortcut::plain(KeyName::Character('m')))
                .checked(self.tool == Mode::Magnet)
                .enabled(has_document)
                .into(),
        ]);
        let mut menus = vec![
            Menu::new(
                "File",
                vec![
                    Entry::new(Command::New, "New")
                        .shortcut(Shortcut::primary('n'))
                        .into(),
                    Entry::new(Command::Open, "Open…")
                        .shortcut(Shortcut::primary('o'))
                        .into(),
                    Entry::new(Command::Save, "Save")
                        .shortcut(Shortcut::primary('s'))
                        .enabled(edited || untitled)
                        .into(),
                    Entry::new(Command::SaveAs, "Save As…")
                        .shortcut(Shortcut::primary('s').with_shift())
                        .enabled(has_document)
                        .into(),
                    Item::Separator,
                    Entry::new(Command::MakeBrand, "Make Brand from Document")
                        .enabled(has_document)
                        .into(),
                    Entry::new(Command::Brands(BrandsDo::Open), "Edit Brands…").into(),
                    Item::Separator,
                    Entry::new(Command::Export, "Export…")
                        .shortcut(Shortcut::primary('e'))
                        .enabled(has_document)
                        .into(),
                ],
            ),
            Menu::new(
                "Edit",
                vec![
                    Entry::new(Command::Undo, "Undo")
                        .shortcut(Shortcut::primary('z'))
                        .enabled(can_undo)
                        .into(),
                    Entry::new(Command::Redo, "Redo")
                        .shortcut(Shortcut::primary('z').with_shift())
                        .enabled(can_redo)
                        .into(),
                    Item::Separator,
                    Entry::new(Command::Cut, "Cut")
                        .shortcut(Shortcut::primary('x'))
                        .enabled(words_chosen.unwrap_or(selected))
                        .into(),
                    Entry::new(Command::Copy, "Copy")
                        .shortcut(Shortcut::primary('c'))
                        .enabled(words_chosen.unwrap_or(selected))
                        .into(),
                    Entry::new(Command::Paste, "Paste")
                        .shortcut(Shortcut::primary('v'))
                        .enabled(
                            has_document
                                && if self.words.is_some() {
                                    crate::rich::copied().is_some()
                                } else {
                                    self.can_paste
                                },
                        )
                        .into(),
                    // With points of a line chosen, it deletes them.
                    Entry::new(
                        Command::Delete,
                        match chosen_points {
                            0 => "Delete",
                            1 => "Delete Point",
                            _ => "Delete Points",
                        },
                    )
                    .shortcut(Shortcut::plain(KeyName::Backspace))
                    .enabled(selected)
                    .into(),
                    Entry::new(Command::Duplicate, "Duplicate")
                        .shortcut(Shortcut::primary('d'))
                        .enabled(selected)
                        .into(),
                    // What is selected kept as pieces of a stencil of a
                    // person's own (5 December 2026); where there is no
                    // folder for those, there is nowhere to keep them.
                    Entry::new(
                        Command::Stencils(StencilDo::AddSelection),
                        "Add Selection to Stencil…",
                    )
                    .enabled(selected && self.stencils.folder.is_some())
                    .into(),
                    Item::Separator,
                    Entry::new(Command::SelectAll, "Select All")
                        .shortcut(Shortcut::primary('a'))
                        .enabled(has_document)
                        .into(),
                ],
            ),
            Menu::new("Tools", tools),
            Menu::new("Arrange", arrange),
            Menu::new(
                "View",
                vec![
                    view(Command::ZoomIn, "Zoom In", '='),
                    view(Command::ZoomOut, "Zoom Out", '-'),
                    view(Command::ActualSize, "Actual Size", '0'),
                    view(Command::Fit, "Fit in Window", '9'),
                    Item::Separator,
                    Entry::new(Command::Grid, "Grid")
                        .shortcut(Shortcut::primary('\''))
                        .checked(self.grid)
                        .into(),
                    Entry::new(Command::Rulers, "Rulers")
                        .shortcut(Shortcut::primary('r'))
                        .checked(self.rulers)
                        .into(),
                    Entry::new(Command::Magnets, "Magnets")
                        .checked(self.magnets)
                        .enabled(has_document)
                        .into(),
                    Item::Separator,
                    // Two ways a thing moved comes to rest, each with its
                    // own tick (the owner's design, 5 December 2026): the
                    // guides are the window's, and snapping is the
                    // canvas's own, kept in its document. With both, a
                    // guide within reach wins.
                    Entry::new(Command::SmartGuides, "Smart Guides")
                        .checked(self.smart_guides)
                        .into(),
                    Entry::new(
                        Command::SetCanvas(CanvasSetting::GridSnaps(!snaps)),
                        "Snap to Grid",
                    )
                    .checked(snaps)
                    .enabled(has_document)
                    .into(),
                    Item::Separator,
                    Entry::new(Command::Sidebar, "Sidebar")
                        .shortcut(Shortcut::primary('1'))
                        .checked(self.sidebar)
                        .into(),
                    Entry::new(Command::Inspector, "Inspector")
                        .shortcut(Shortcut::primary('i').with_shift())
                        .checked(self.inspector)
                        .into(),
                ],
            ),
            Menu::new("Format", {
                // While words are typed on the canvas, for those selected;
                // otherwise for all the words of what is selected.
                let can = self.words.is_some() || self.has_words_chosen();
                let format =
                    |format, label: &'static str, key: Option<Shortcut>| -> Item<Command> {
                        let entry = Entry::new(Command::Format(format), label).enabled(can);
                        match key {
                            Some(key) => entry.shortcut(key),
                            None => entry,
                        }
                        .into()
                    };
                vec![
                    format(TextFormat::Bold, "Bold", Some(Shortcut::primary('b'))),
                    format(TextFormat::Italic, "Italic", Some(Shortcut::primary('i'))),
                    format(
                        TextFormat::Underline,
                        "Underline",
                        Some(Shortcut::primary('u')),
                    ),
                    Item::Separator,
                    format(
                        TextFormat::Bigger,
                        "Bigger",
                        Some(Shortcut::primary('=').with_shift()),
                    ),
                    format(
                        TextFormat::Smaller,
                        "Smaller",
                        Some(Shortcut::primary('-').with_shift()),
                    ),
                    Item::Separator,
                    format(TextFormat::Align(Alignment::Left), "Align Left", None),
                    format(TextFormat::Align(Alignment::Center), "Center", None),
                    format(TextFormat::Align(Alignment::Right), "Align Right", None),
                    format(TextFormat::Align(Alignment::Justified), "Justify", None),
                ]
                .into_iter()
                .chain(self.brand_style_entries())
                .collect()
            }),
            Menu::new("Canvas", canvases),
        ];
        if self.is_typing() {
            // While letters are typed no key runs a command by itself, and
            // the keys that cut, copy, paste, select everything and delete
            // are the editor's, for the words: the menus must not take
            // them.
            //
            // Over a shape on the canvas, what would change the document
            // under the typing waits as well, Undo and Redo with it: the
            // words are not the document's until the typing is done. In a
            // field of a panel it does not wait: what was typed there and
            // entered is done, and must be as easy to undo as anything.
            let on_canvas = self.keys == Keys::Canvas;
            for entry in menus.iter_mut().flat_map(|menu| &mut menu.items) {
                let Item::Entry(entry) = entry else {
                    continue;
                };
                let of_the_words = matches!(
                    entry.command,
                    Command::Delete
                        | Command::Cut
                        | Command::Copy
                        | Command::Paste
                        | Command::SelectAll
                );
                // Over a shape, the menu's cut, copy, paste and select all
                // are the words' (`ViewCommand::Clip`), and stay, without
                // their keys, which reach the editor as keys.
                let for_the_editor = on_canvas
                    && self.words.is_some()
                    && matches!(
                        entry.command,
                        Command::Cut | Command::Copy | Command::Paste | Command::SelectAll
                    );
                if for_the_editor {
                    entry.shortcut = None;
                    continue;
                }
                let of_the_document = matches!(
                    entry.command,
                    Command::Undo
                        | Command::Redo
                        | Command::Duplicate
                        | Command::Stencils(StencilDo::AddSelection)
                        | Command::Order(_)
                        | Command::Group
                        | Command::Ungroup
                        | Command::Swap
                        | Command::Align(_)
                        | Command::Distribute(_)
                        | Command::SameSize(_)
                        | Command::SameSizeBoth
                        | Command::NaturalSize
                        | Command::AlignToGrid
                        | Command::Flip(_)
                        | Command::Lock(_)
                        | Command::Turn(_)
                );
                let waits = of_the_words || (on_canvas && of_the_document);
                if waits {
                    entry.enabled = false;
                }
                if waits || entry.shortcut.is_some_and(|shortcut| !shortcut.primary) {
                    entry.shortcut = None;
                }
            }
        }
        // While a sheet is up nothing else in the window is done, and the
        // menus say so: every entry is greyed.
        if self.sheet().is_some() {
            for entry in menus.iter_mut().flat_map(|menu| &mut menu.items) {
                if let Item::Entry(entry) = entry {
                    entry.enabled = false;
                }
            }
        }
        menus
    }

    /// The keys that run commands from the window itself. Where the menus
    /// are the system's, it runs their shortcuts; here are the rest.
    pub(crate) fn keys(&self, style: MenuStyle, menus: &[Menu<Command>]) -> Vec<Binding<Command>> {
        let has_document = self.open.is_some();
        let mut keys = Vec::new();
        // The keys of the menus that the window must run itself. Where the
        // menu bar is in the window, all of them. Where it is the
        // system's, those with no Command in them: the system runs a
        // menu's key only when Command is held with it, and a key by
        // itself (Backspace to delete, a letter to take a tool) goes to
        // the window and nowhere else.
        let of_the_menus = bindings(menus)
            .into_iter()
            .filter(|binding| style == MenuStyle::InWindow || !binding.shortcut.primary);
        // Escape lets go of the points chosen of a line.
        if self
            .open
            .as_ref()
            .is_some_and(|open| !open.points.is_empty())
            && !self.is_typing()
            && self.sheet().is_none()
            && self.context_menu.is_none()
        {
            keys.push(Binding {
                shortcut: Shortcut::plain(KeyName::Escape),
                command: Command::LetGoOfPoints,
                enabled: true,
            });
        }
        // Escape lets go of a piece of a stencil in hand.
        if self.tool == Mode::Place
            && !self.is_typing()
            && self.sheet().is_none()
            && self.context_menu.is_none()
        {
            keys.push(Binding {
                shortcut: Shortcut::plain(KeyName::Escape),
                command: Command::Select,
                enabled: true,
            });
        }
        // Escape closes the menu of the second button.
        if self.context_menu.is_some() {
            keys.push(Binding {
                shortcut: Shortcut::plain(KeyName::Escape),
                command: Command::ContextMenu { inside: None },
                enabled: true,
            });
        }
        // Escape puts a sheet away, and Return does what it is for where it
        // says so.
        if let Some(sheet) = self.sheet() {
            for (key, command) in [
                (KeyName::Escape, Some(sheet.escape())),
                (KeyName::Enter, sheet.enter()),
            ] {
                if let Some(command) = command {
                    keys.push(Binding {
                        shortcut: Shortcut::plain(key),
                        command,
                        enabled: true,
                    });
                }
            }
        }
        // While a color is chosen in its panel, Escape puts the color back
        // and closes it, and Return and Tab keep the color and close it.
        if self.color_panel.is_some() {
            for (key, what) in [
                (KeyName::Escape, PanelDo::Cancel),
                (KeyName::Enter, PanelDo::Done),
                (KeyName::Tab, PanelDo::Done),
            ] {
                keys.push(Binding {
                    shortcut: Shortcut::plain(key),
                    command: Command::ColorPanel(what),
                    enabled: true,
                });
            }
        }
        // While an equation is edited in its panel, Escape puts the words
        // back and closes it, and Tab keeps them and closes it. Return is
        // the field's: a new line, for an equation of several.
        if self.equation_panel.is_some() {
            for (key, what) in [
                (KeyName::Escape, EquationDo::Cancel),
                (KeyName::Tab, EquationDo::Done),
            ] {
                keys.push(Binding {
                    shortcut: Shortcut::plain(key),
                    command: Command::EquationPanel(what),
                    enabled: true,
                });
            }
        }
        if self.is_typing() {
            // The arrows and the keys that delete are the editor's.
            keys.extend(of_the_menus);
            return keys;
        }
        for (key, across, down) in [
            (KeyName::ArrowLeft, -1.0, 0.0),
            (KeyName::ArrowRight, 1.0, 0.0),
            (KeyName::ArrowUp, 0.0, -1.0),
            (KeyName::ArrowDown, 0.0, 1.0),
        ] {
            for long in [false, true] {
                let shortcut = Shortcut::plain(key);
                keys.push(Binding {
                    shortcut: if long {
                        shortcut.with_shift()
                    } else {
                        shortcut
                    },
                    command: Command::Arrow { across, down, long },
                    enabled: has_document,
                });
            }
        }
        // The other key that deletes.
        keys.push(Binding {
            shortcut: Shortcut::plain(KeyName::Delete),
            command: Command::Delete,
            enabled: self
                .open
                .as_ref()
                .is_some_and(|open| !open.selection.is_empty()),
        });
        keys.extend(of_the_menus);
        keys
    }

    /// An entry for each style of the brand in use, in the Format menu and
    /// the menu of the second button, which gives it to what is selected:
    /// offered where it would give something to something.
    pub(crate) fn brand_style_entries(&self) -> Vec<Item<Command>> {
        let styles = &self.brand.brand.styles;
        if styles.is_empty() {
            return Vec::new();
        }
        let typing = self.words.is_some();
        std::iter::once(Item::Separator)
            .chain(styles.iter().enumerate().map(|(index, style)| {
                Entry::new(
                    Command::ApplyBrandStyle(index),
                    format!("Style: {}", style.name),
                )
                .enabled(!typing && self.brand_style_applies(index))
                .into()
            }))
            .collect()
    }
}
