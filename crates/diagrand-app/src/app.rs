//! The program: its windows, which of them is in front, what is cut or
//! copied, and ending.

use super::*;

impl AppState for App {
    fn keep_running(&self) -> bool {
        // The toolkit asks this after everything that changes the program,
        // but acts on the answer only when a window next has something to
        // say. The event loop is told as well, and acts at once (`host`).
        if !self.running {
            self.ended.set();
        }
        self.running
    }
}

impl App {
    /// The program with one window and nothing in it.
    pub(crate) fn new(menus: MenuStyle) -> Self {
        let first = Win::new(0);
        let mut app = Self {
            running: true,
            front: first.id,
            windows: vec![first],
            opened: 1,
            menus,
            menu_events: None,
            started: false,
            system_commands: Vec::new(),
            quitting: false,
            ended: host::Ended::default(),
            resizes: host::Resizes::default(),
            focuses: host::Focuses::default(),
            last_keyed: None,
            clipboard: None,
            brands: brands::Brands::standard(),
            autosaves: None,
            stencils_folder: None,
            pastes: 0,
            #[cfg(target_os = "macos")]
            system_menus: None,
        };
        if menus == MenuStyle::System {
            app.connect_system_menus();
        }
        app
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn connect_system_menus(&mut self) {
        let (sender, receiver) = xilem::tokio::sync::mpsc::unbounded_channel();
        self.menu_events = Some(Arc::new(Mutex::new(receiver)));
        self.system_menus = Some(diagrand_ui_kit::NativeMenus::new(NAME, move |index| {
            let _ = sender.send(index);
        }));
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn connect_system_menus(&mut self) {
        self.menus = MenuStyle::InWindow;
    }

    /// Puts the menus in the system's menu bar, if that is where they go
    /// and the program has started.
    pub(crate) fn show_system_menus(&mut self, menus: &[Menu<Command>]) {
        #[cfg(target_os = "macos")]
        if self.started
            && let Some(system) = &mut self.system_menus
        {
            self.system_commands = system.show(menus);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = menus;
    }

    pub(crate) fn win(&mut self, id: WindowId) -> Option<&mut Win> {
        self.windows.iter_mut().find(|win| win.id == id)
    }

    /// The window in front.
    pub(crate) fn front(&self) -> Option<&Win> {
        self.windows
            .iter()
            .find(|win| win.id == self.front)
            .or(self.windows.last())
    }

    /// Does in a window what a menu, a key or a button asked. A window that
    /// has gone is asked nothing.
    pub(crate) fn run(&mut self, id: WindowId, command: Command) {
        // A window with a sheet up does nothing else until the sheet is
        // put away; ending the program is still the program's.
        if let Some(sheet) = self.win(id).and_then(|win| win.sheet())
            && !sheet.takes(&command)
            && command != Command::Quit
        {
            return;
        }
        match command {
            Command::Quit => self.quit(),
            Command::Close => self.close(id),
            Command::Answer(answer) => {
                if let Some(win) = self.win(id) {
                    win.answered(answer);
                }
                self.leave();
                self.settle();
            }
            // A new document is made in a brand chosen for it (the owner's
            // wish, 3 December 2026): in the empty window, from the choice
            // there; in a window with a document, from a sheet put up
            // first, Light chosen on it to begin with.
            Command::New => {
                let Some(win) = self.win(id) else {
                    return;
                };
                if win.open.is_none() {
                    let brand = win.new_brand;
                    self.make_new(id, brand);
                } else {
                    win.new_brand = win.light();
                    win.new_sheet = true;
                }
            }
            Command::NewDoc(what) => {
                let Some(win) = self.win(id) else {
                    return;
                };
                match what {
                    NewDo::Brand(index) => win.new_brand = index,
                    NewDo::Cancel => win.new_sheet = false,
                    NewDo::Create => {
                        win.new_sheet = false;
                        let brand = win.new_brand;
                        self.make_new(id, brand);
                    }
                }
            }
            Command::NewExample => {
                let made = work::example();
                // An empty window takes the new document; one with a
                // document keeps it, and the new one gets its own.
                if let Some(win) = self.win(id) {
                    if win.open.is_none() {
                        win.show(made);
                    } else {
                        win.arrivals.push(made);
                    }
                }
                self.settle();
            }
            // A name in the sidebar becomes a field, which is to have the
            // keys as soon as it is there.
            Command::Rename(what) => {
                if let Some(win) = self.win(id) {
                    win.run(command);
                    self.focuses.ask(id, what.field());
                }
            }
            // What is cut or copied is the program's, for any window to
            // paste.
            // While words are typed, the Edit menu's commands are theirs
            // (on a Mac the keys come only as the menu's commands).
            Command::Cut | Command::Copy | Command::Paste
                if self.win(id).is_some_and(|win| win.words.is_some()) =>
            {
                let clip = match command {
                    Command::Cut => WordsClip::Cut,
                    Command::Copy => WordsClip::Copy,
                    _ => WordsClip::Paste,
                };
                if let Some(win) = self.win(id) {
                    win.ask(ViewCommand::Clip(clip));
                }
            }
            Command::Cut | Command::Copy => {
                let Some(clip) = self.win(id).and_then(|win| win.copied()) else {
                    return;
                };
                self.clipboard = Some(clip);
                self.pastes = usize::from(command == Command::Copy);
                for win in &mut self.windows {
                    win.can_paste = true;
                }
                if command == Command::Cut {
                    self.run(id, Command::Delete);
                }
            }
            Command::Paste => {
                let (Some(clip), steps) = (self.clipboard.clone(), self.pastes) else {
                    return;
                };
                if self.win(id).is_some_and(|win| win.paste(clip, steps)) {
                    self.pastes += 1;
                }
            }
            Command::Brand(what) => self.brand(id, what),
            Command::Brands(what) => self.brands_do(id, what),
            // The sheet that adds what is selected to a stencil: where a
            // new one is to be named, its field is given the keys.
            Command::Stencils(
                StencilDo::AddSelection | StencilDo::Adding(AddingDo::Target(None)),
            ) => {
                if let Some(win) = self.win(id) {
                    win.run(command);
                    if win
                        .stencils
                        .adding
                        .as_ref()
                        .is_some_and(|adding| adding.to.is_none())
                    {
                        self.focuses.ask(id, WindowSetting::StencilName.name());
                    }
                }
            }
            Command::MakeBrand => self.make_brand(id),
            Command::DocumentBrand(index) => {
                let name = self.brands.get(index).map(|brand| brand.name.clone());
                if let (Some(win), Some(name)) = (self.win(id), name) {
                    win.change(&Change::SetBrand { brand: Some(name) });
                }
                self.settle();
            }
            _ => {
                if let Some(win) = self.win(id) {
                    win.run(command);
                }
                // An undone change of brand, say, changes the window's
                // tools.
                self.settle();
            }
        }
    }

    /// Makes a new document in a brand, by its place among the brands:
    /// its canvas is given the brand's background, and nothing else
    /// changes; the brand in use stays as it was (the owner's rule,
    /// 3 December 2026).
    fn make_new(&mut self, id: WindowId, brand: usize) {
        let made = work::fresh_in(self.brands.get(brand));
        if let Some(win) = self.win(id) {
            if win.open.is_none() {
                win.show(made);
            } else {
                win.arrivals.push(made);
            }
        }
        self.settle();
    }

    /// Does something with the brands, for a window, and says in that
    /// window what came of it if it is worth saying.
    fn brand(&mut self, id: WindowId, what: BrandDo) {
        let came = match what {
            // The brand chosen is the one in use for documents that name
            // none, and the document's own where it names one: either way
            // the window draws in it.
            BrandDo::Choose(index) => {
                let chose = self.brands.choose(index);
                let name = self.brands.get(index).map(|brand| brand.name.clone());
                if let (Some(win), Some(name)) = (self.win(id), name)
                    && win
                        .open
                        .as_ref()
                        .is_some_and(|open| open.loaded.document.brand().is_some())
                {
                    win.change(&Change::SetBrand { brand: Some(name) });
                }
                chose.map(|()| None)
            }
            BrandDo::Restore => self.brands.restore().map(|()| None),
            BrandDo::Keep(name) => {
                // The color being chosen in the panel, if it is open.
                let Some([red, green, blue, _]) = self
                    .win(id)
                    .and_then(|win| win.panel_color().or_else(|| win.color_now(name)))
                else {
                    return;
                };
                // To the brand the window draws in.
                let index = self.win(id).map_or(0, |win| win.brand.current);
                self.brands
                    .toggle_in(index, [red, green, blue])
                    .map(|_| None)
            }
            // The file is asked for away from the window, and the answer
            // comes back to `heard`.
            BrandDo::Load => {
                let mut dialog = rfd::AsyncFileDialog::new()
                    .set_title("Load a brand")
                    .add_filter("Brand", &["toml", "gpl"]);
                if let Some(folder) = self.brands.folder().filter(|folder| folder.is_dir()) {
                    dialog = dialog.set_directory(folder);
                }
                let dialog = dialog.pick_file();
                if let Some(win) = self.win(id) {
                    win.send(Request::Choose(
                        Purpose::LoadBrand,
                        Box::pin(async move { dialog.await.map(|file| file.path().to_owned()) }),
                    ));
                }
                return;
            }
            BrandDo::SaveAs => {
                let mut dialog = rfd::AsyncFileDialog::new()
                    .set_title("Save the brand as")
                    .add_filter("Brand", &["toml", "gpl"])
                    .set_file_name(format!("{}.toml", self.brands.current().name));
                if let Some(folder) = self.brands.folder().filter(|folder| folder.is_dir()) {
                    dialog = dialog.set_directory(folder);
                }
                let dialog = dialog.save_file();
                if let Some(win) = self.win(id) {
                    win.send(Request::Choose(
                        Purpose::SaveBrand,
                        Box::pin(async move {
                            let mut path = dialog.await?.path().to_owned();
                            if path.extension().is_none() {
                                path.set_extension("gpl");
                            }
                            Some(path)
                        }),
                    ));
                }
                return;
            }
        };
        self.said(id, came);
    }

    /// Tells a window what came of something done with the brands:
    /// what went wrong, or a few words on what was done, or nothing.
    /// Makes a brand of the document in a window (the owner's design,
    /// 3 December 2026): its background is the canvas showing's, its colors
    /// and fonts what the document uses, and its styles each way the
    /// canvas's shapes, words and lines are drawn. It is named for the
    /// document, kept in the user's folder, and taken into use; its file is
    /// there to prune and name its styles in.
    fn make_brand(&mut self, id: WindowId) {
        let Some(win) = self.win(id) else {
            return;
        };
        let Some(open) = &win.open else {
            return;
        };
        let stem = open
            .loaded
            .name
            .rsplit_once('.')
            .map_or(open.loaded.name.as_str(), |(stem, _)| stem)
            .to_owned();
        // Not in place of one that comes with the program.
        let name = if Brand::standard()
            .iter()
            .any(|standard| standard.name.eq_ignore_ascii_case(&stem))
        {
            format!("{stem} (from document)")
        } else {
            stem
        };
        let brand = Brand::from_document(open.session.document(), open.canvas, &name);
        let came = self.brands.install(brand).map(|()| {
            let kept = match self.brands.folder() {
                Some(folder) => format!(", kept in {}", folder.display()),
                None => String::new(),
            };
            Some(format!("brand: {name}, made from this document{kept}"))
        });
        let made = came.is_ok();
        self.said(id, came);
        // The sheet brands are edited on comes up with the new brand
        // taken up (the owner's wish, 5 December 2026): its styles are
        // there to prune and name.
        if made {
            let index = self.brands.shown().current;
            self.take_up_brand(id, index);
        }
    }

    fn said(&mut self, id: WindowId, came: Result<Option<String>, String>) {
        let message = match came {
            Ok(said) => said,
            Err(wrong) => Some(wrong),
        };
        if let Some(win) = self.win(id) {
            win.message = message;
        }
        self.settle();
    }

    /// Runs a command that came from a key the window caught, or from the
    /// system's menu bar. A key with no Command in it is the window's to
    /// run, since the system does not run such a key from its menus; but
    /// the menus show the key, and should the system one day run it as
    /// well, the same press would arrive here by both roads. So a command
    /// that comes by one road just after coming by the other is the same
    /// press, and is run once.
    pub(crate) fn keyed(&mut self, from_menu_bar: bool, id: WindowId, command: Command) {
        const SAME_PRESS: std::time::Duration = std::time::Duration::from_millis(100);
        let now = std::time::Instant::now();
        let again = self.last_keyed.is_some_and(|(was, by_menu_bar, at)| {
            was == command && by_menu_bar != from_menu_bar && now.duration_since(at) < SAME_PRESS
        });
        self.last_keyed = Some((command, from_menu_bar, now));
        if !again {
            self.run(id, command);
        }
    }

    /// Takes in what came of some work a window asked for.
    pub(crate) fn heard(&mut self, id: WindowId, reply: Reply) {
        // A file chosen for a brand is the program's affair, whichever
        // window asked.
        if let Reply::Chosen(purpose @ (Purpose::LoadBrand | Purpose::SaveBrand), path) = &reply {
            if let Some(path) = path {
                let came = match purpose {
                    Purpose::LoadBrand => self.brands.load(path),
                    _ => self.brands.save_as(path),
                };
                self.said(id, came.map(|name| Some(format!("brand: {name}"))));
            }
            return;
        }
        if let Some(win) = self.win(id) {
            win.heard(reply);
        }
        self.leave();
        self.settle();
    }

    /// Closes the windows that have nothing more in the way of closing,
    /// and goes on with ending the program if that was asked: unless a
    /// window said it is staying, which calls the ending off.
    pub(crate) fn leave(&mut self) {
        let mut stayed = false;
        for win in &mut self.windows {
            stayed |= std::mem::take(&mut win.stays);
        }
        let gone: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|win| win.leaving == Some(Leaving::Gone))
            .map(|win| win.id)
            .collect();
        for id in gone {
            self.remove(id);
        }
        if stayed {
            self.quitting = false;
        }
        if self.quitting && self.running {
            self.quit();
        }
    }

    /// Ends the program. A document with changes that are not saved is
    /// asked about first, one at a time; the program ends when none is
    /// left, and not at all if any question is cancelled.
    pub(crate) fn quit(&mut self) {
        self.quitting = true;
        if self.windows.iter().any(|win| win.leaving.is_some()) {
            // A question is being asked: what is answered comes back here.
            return;
        }
        let edited = |win: &&mut Win| win.open.as_ref().is_some_and(Open::edited);
        match self.windows.iter_mut().find(edited) {
            Some(win) => {
                // Its window comes to the menus' attention, since the
                // question is about it.
                self.front = win.id;
                win.ask_before_leaving();
            }
            None => self.running = false,
        }
    }

    /// Hears that a window has come to the front, or left it.
    pub(crate) fn focused(&mut self, id: WindowId, focused: bool) {
        if focused && self.windows.iter().any(|win| win.id == id) {
            self.front = id;
        }
    }

    /// Gives each document that was read for a window which already had one
    /// a window of its own, looked at the way the window it came from is.
    pub(crate) fn settle(&mut self) {
        // Every window offers the brands as they now are, and draws in the
        // brand its document was made in, or else in the one in use (the
        // owner's rule, 3 December 2026: the tools follow the document).
        for win in &mut self.windows {
            let made_in = win
                .open
                .as_ref()
                .and_then(|open| open.loaded.document.brand().map(str::to_owned));
            let brand = self.brands.shown_for(made_in.as_deref());
            if !Arc::ptr_eq(&win.brand, &brand) {
                // Another brand, or other styles in it, and the drawing tools
                // begin again in its styles; a color added changes nothing
                // of them.
                let restyle = win.brand.brand.name != brand.brand.name
                    || win.brand.brand.styles != brand.brand.styles;
                win.brand = brand.clone();
                if restyle {
                    (win.templates, win.shape) = Templates::of_brand(&brand.brand);
                }
            }
        }
        for win in &mut self.windows {
            if win.autosaves.is_none() {
                win.autosaves.clone_from(&self.autosaves);
            }
            if win.stencils.folder.is_none() {
                win.stencils.folder.clone_from(&self.stencils_folder);
            }
        }
        for index in 0..self.windows.len() {
            let from = &mut self.windows[index];
            let arrivals = std::mem::take(&mut from.arrivals);
            let recovered = std::mem::take(&mut from.recovered);
            // A new window takes the grid, the rulers and the smart guides
            // of the one it was opened from; its sidebar begins closed, as
            // every window's does.
            let (grid, rulers, guides) = (from.grid, from.rulers, from.smart_guides);
            for loaded in arrivals {
                let mut win = Win::new(self.opened);
                self.opened += 1;
                (win.grid, win.rulers, win.smart_guides) = (grid, rulers, guides);
                win.can_paste = self.clipboard.is_some();
                win.show(loaded);
                // A new window comes up in front.
                self.front = win.id;
                self.windows.push(win);
            }
            for loaded in recovered {
                let mut win = Win::new(self.opened);
                self.opened += 1;
                (win.grid, win.rulers, win.smart_guides) = (grid, rulers, guides);
                win.can_paste = self.clipboard.is_some();
                win.autosaves.clone_from(&self.autosaves);
                win.show_recovered(loaded);
                self.front = win.id;
                self.windows.push(win);
            }
        }
    }

    /// A window was asked to close. One whose document has changes that
    /// are not in its file asks first whether to save them, and closes when
    /// that is answered, if it is not cancelled.
    pub(crate) fn close(&mut self, id: WindowId) {
        if let Some(win) = self.win(id)
            && win.open.as_ref().is_some_and(Open::edited)
        {
            win.ask_before_leaving();
            return;
        }
        self.remove(id);
    }

    /// Closes a window. With the last one the program ends.
    pub(crate) fn remove(&mut self, id: WindowId) {
        // Its copy goes with it: it was closed as asked.
        if let Some(win) = self.win(id) {
            win.forget_autosave();
        }
        self.windows.retain(|win| win.id != id);
        match self.windows.last() {
            None => self.running = false,
            Some(last) if self.front == id => self.front = last.id,
            Some(_) => {}
        }
    }
}
