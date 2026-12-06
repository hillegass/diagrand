//! The stencil library: the fifth panel of the right side of the window,
//! in place of an inspector. A stencil is a document whose objects are
//! pieces; a press on a piece puts a copy of it on the canvas showing.
//!
//! It is in two parts with a bar between (the owner's design, 5 December
//! 2026, having tried it as one outline with the pieces inside it, where
//! opening a stencil below an open one made the outline jump): above,
//! under a Search field, the outline of the categories, their stencils and
//! the stencils' canvases; below, the pieces of the canvas selected, three
//! across as small pictures. The bar between says which stencil and
//! canvas that is and has a gear that opens a menu about that stencil
//! (Edit, Edit Duplicate, Delete); it can be slid up and down, and begins
//! with a third of the height above it. While something is searched for,
//! what was found is below in the pieces' place.
//!
//! What a stencil's file says (its name, its canvases' and its pieces'
//! names) is made fit to show before it is shown (`fit_to_show`).

use super::*;
use diagrand_engine::shown::fit_to_show;
use diagrand_engine::stencil::{self, Piece, Stencil};

/// The room at the panel's left, and at its right, where the scroll bar
/// is.
const LEFT: f64 = 8.0;
const RIGHT: f64 = 14.0;

/// How many pieces across the panel, and the size each is shown at: three
/// fill the panel's width, each a white tile with its picture in it, in
/// the picture's own proportions. A picture is painted nearly twice that
/// size, for a screen of two pixels to the point.
const ACROSS: usize = 3;
const TILE_EDGE: f64 = 2.0;
/// The edge of a tile, which shows only on the one in hand.
const TILE_BORDER: f64 = 2.0;
const PICTURE: (f64, f64) = {
    let across = ACROSS as f64;
    let wide = (INSPECTOR_WIDTH - LEFT - RIGHT - (across - 1.0) * crate::rows::GAP) / across
        - 2.0 * (TILE_EDGE + TILE_BORDER);
    (wide, wide * THUMBNAIL.1 / THUMBNAIL.0)
};

/// The most pieces shown at once, with their pictures: a stencil with
/// more says how many are left out.
pub(crate) const MOST_SHOWN: usize = 300;

/// How far in a stencil's row is set under its category's.
const SET_IN: f64 = 14.0;

/// How much of the height the outline has to begin with: the top third,
/// the pieces having the rest (the owner's wish, 5 December 2026).
const OUTLINE_SHARE: f64 = 1.0 / 3.0;

impl StencilsPanel {
    /// The stencils that come with the program, the first showing, and
    /// nowhere to look for any other.
    pub(crate) fn new() -> Self {
        Self {
            folder: None,
            library: Arc::new(stencil::standard()),
            unread: 0,
            selected: Some(0),
            canvas: 0,
            unfolded: [0].into(),
            folded_categories: std::collections::BTreeSet::new(),
            found: None,
            deleting: None,
            search: String::new(),
            pictures: std::collections::HashMap::new(),
            asked: std::collections::HashSet::new(),
            serial: 0,
            in_hand: None,
            fitted: None,
            to_show: None,
            adding: None,
        }
    }

    /// The categories, in the order their first stencils come.
    pub(crate) fn categories(&self) -> Vec<&str> {
        let mut categories: Vec<&str> = Vec::new();
        for stencil in self.library.iter() {
            if !categories.contains(&stencil.category.as_str()) {
                categories.push(&stencil.category);
            }
        }
        categories
    }
}

/// The pieces that show below the bar, under one title: those of the
/// canvas selected, or what a search found.
pub(crate) struct PieceGroup {
    pub(crate) title: String,
    /// Whether they are what a search found, from any stencil.
    pub(crate) found: bool,
    pub(crate) pieces: Vec<(PieceKey, Piece)>,
    /// How many more there are than are shown.
    pub(crate) more: usize,
}

impl Win {
    /// What the pieces are narrowed to: the field's words while they are
    /// typed, else as last given; `None` when they are not narrowed.
    pub(crate) fn stencil_search_now(&self) -> Option<String> {
        let words = match &self.keys {
            Keys::Field(Field {
                name,
                draft: Some(draft),
            }) if *name == WindowSetting::StencilSearch.name() => draft.as_str(),
            _ => self.stencils.search.as_str(),
        };
        let words = words.trim();
        (!words.is_empty()).then(|| words.to_owned())
    }

    /// What a search for some words finds: as kept, if it was these words
    /// that were last searched for, and else found now.
    fn found_for(&self, words: &str) -> Arc<Vec<stencil::Found>> {
        match &self.stencils.found {
            Some((searched, found)) if searched == words => found.clone(),
            _ => Arc::new(stencil::search(&self.stencils.library, words)),
        }
    }

    /// Keeps what the search finds for the words now in its field, so that
    /// the library is not searched again each time the window is built.
    fn keep_found(&mut self) {
        match self.stencil_search_now() {
            Some(words) => {
                let found = self.found_for(&words);
                self.stencils.found = Some((words, found));
            }
            None => self.stencils.found = None,
        }
    }

    /// The pieces that show below the bar: what a search finds in every
    /// stencil, or those of the canvas selected, if one is.
    pub(crate) fn stencil_pieces(&self) -> Option<PieceGroup> {
        let panel = &self.stencils;
        if let Some(words) = self.stencil_search_now() {
            let found = self.found_for(&words);
            let title = match found.len() {
                0 => "Nothing found".to_owned(),
                1 => "1 piece found".to_owned(),
                count => format!("{count} pieces found"),
            };
            return Some(PieceGroup {
                title,
                found: true,
                pieces: found
                    .iter()
                    .take(MOST_SHOWN)
                    .map(|found| {
                        let key = PieceKey {
                            stencil: found.stencil,
                            canvas: found.piece.canvas,
                            id: found.piece.id,
                        };
                        (key, found.piece.clone())
                    })
                    .collect(),
                more: found.len().saturating_sub(MOST_SHOWN),
            });
        }
        let stencil = panel.selected?;
        let selected = panel.library.get(stencil)?;
        let section = selected.section(panel.canvas)?;
        // A stencil of one canvas is called by its own name alone.
        let title = if selected.document.canvases.len() > 1 {
            format!(
                "{}: {}",
                fit_to_show(&selected.name, 30),
                fit_to_show(&section.title, 30)
            )
        } else {
            fit_to_show(&selected.name, 40)
        };
        let more = section.pieces.len().saturating_sub(MOST_SHOWN);
        Some(PieceGroup {
            title,
            found: false,
            pieces: section
                .pieces
                .into_iter()
                .take(MOST_SHOWN)
                .map(|piece| {
                    let key = PieceKey {
                        stencil,
                        canvas: piece.canvas,
                        id: piece.id,
                    };
                    (key, piece)
                })
                .collect(),
            more,
        })
    }

    /// Asks for the library to be read again: the worker reads a person's
    /// own stencils, which may be many.
    pub(crate) fn ask_for_library(&mut self) {
        self.stencils.serial += 1;
        let request = Request::Stencils {
            folder: self.stencils.folder.clone(),
            serial: self.stencils.serial,
        };
        self.send(request);
        // What shows meanwhile is still to have its pictures.
        self.want_stencil_pictures();
    }

    /// Takes in the library as the worker read it. The stencil that was
    /// selected is selected still, wherever it now is in the library, and
    /// those whose canvases were listed have them listed still; the
    /// pictures, kept by the stencils' places, are drawn again.
    pub(crate) fn library_arrived(&mut self, serial: u64, stencils: Vec<Stencil>, unread: usize) {
        let panel = &mut self.stencils;
        if serial != panel.serial {
            return;
        }
        let same = panel.library.len() == stencils.len()
            && panel.library.iter().zip(&stencils).all(|(old, new)| {
                Arc::ptr_eq(&old.document, &new.document)
                    || old.path == new.path && old.file == new.file
            });
        panel.unread = unread;
        if !same {
            // Each is known again by its category and its name.
            let now = |old: &Stencil| {
                stencils
                    .iter()
                    .position(|new| new.category == old.category && new.name == old.name)
            };
            let selected = panel
                .selected
                .and_then(|index| panel.library.get(index))
                .and_then(now);
            if selected.is_none() {
                panel.canvas = 0;
            }
            // Something is always selected, so that the part below is
            // never empty: the first, if what was selected is gone.
            panel.selected = selected.or(Some(0));
            panel.unfolded = panel
                .unfolded
                .iter()
                .filter_map(|index| panel.library.get(*index))
                .filter_map(now)
                .collect();
            panel.library = Arc::new(stencils);
            panel.pictures.clear();
            panel.asked.clear();
            panel.found = None;
            // A piece in hand was known by its place in the library as it
            // was.
            if panel.in_hand.take().is_some() && self.tool == Mode::Place {
                self.tool = Mode::Select;
            }
        }
        let panel = &mut self.stencils;
        // One just added is the one selected, its category unfolded and
        // nothing searched for, so that it is seen to be there.
        if let Some(added) = panel.to_show.take()
            && let Some(index) = panel
                .library
                .iter()
                .position(|stencil| stencil.path.as_deref() == Some(added.as_path()))
        {
            panel.selected = Some(index);
            panel.canvas = 0;
            if panel.library[index].document.canvases.len() > 1 {
                panel.unfolded.insert(index);
            }
            panel.search.clear();
            let category = panel.library[index].category.clone();
            if let Some(place) = panel.categories().iter().position(|one| *one == category) {
                panel.folded_categories.remove(&place);
            }
        }
        self.want_stencil_pictures();
    }

    /// A stencil was added to a person's own, or could not be: the
    /// library is read again and the new one shown, or what was wrong is
    /// said.
    pub(crate) fn stencil_installed(&mut self, added: Result<stencil::Installed, String>) {
        match added {
            Ok(added) => {
                let name = added
                    .path
                    .file_stem()
                    .map(|name| fit_to_show(&name.to_string_lossy(), 60))
                    .unwrap_or_default();
                self.news = Some(if added.already {
                    format!("{name} is among your stencils already")
                } else {
                    format!("Loaded {name} into your stencils")
                });
                self.stencils.to_show = Some(added.path);
                self.ask_for_library();
            }
            Err(message) => self.message = Some(message),
        }
    }

    /// Takes in pictures of pieces.
    pub(crate) fn stencil_pictures_drawn(
        &mut self,
        serial: u64,
        pictures: Vec<(PieceKey, Option<xilem::masonry::peniko::ImageBrush>)>,
    ) {
        if serial == self.stencils.serial {
            self.stencils.pictures.extend(pictures);
        }
    }

    /// Asks for a picture of every piece showing that has not been asked
    /// for yet.
    pub(crate) fn want_stencil_pictures(&mut self) {
        self.keep_found();
        if !(self.inspector && self.tab == Tab::Stencils) {
            return;
        }
        let mut pieces = Vec::new();
        let mut documents: std::collections::HashMap<usize, Arc<Loaded>> =
            std::collections::HashMap::new();
        if let Some(shown) = self.stencil_pieces() {
            for (key, piece) in shown.pieces {
                if self.stencils.asked.contains(&key) {
                    continue;
                }
                let Some(from) = self.stencils.library.get(key.stencil) else {
                    continue;
                };
                let Some(graphic) = from.graphic(&piece) else {
                    continue;
                };
                let document = documents
                    .entry(key.stencil)
                    .or_insert_with(|| Arc::new(loaded_of(from)))
                    .clone();
                pieces.push((key, document, graphic.clone()));
            }
        }
        if pieces.is_empty() {
            return;
        }
        self.stencils
            .asked
            .extend(pieces.iter().map(|(key, ..)| *key));
        let serial = self.stencils.serial;
        self.send(Request::StencilPictures { pieces, serial });
    }

    /// Does something in the stencil library.
    pub(crate) fn stencils(&mut self, what: StencilDo) {
        match what {
            // A stencil pressed is selected, its first canvas showing
            // below, and if it has several canvases they are listed under
            // it; the one selected, pressed again, has them folded away or
            // listed again. No other row of the outline moves but those
            // below the one pressed, so nothing jumps (the owner found the
            // outline jumping when one stencil's opening closed another,
            // 5 December 2026).
            StencilDo::Select(index) => {
                let Some(canvases) = self
                    .stencils
                    .library
                    .get(index)
                    .map(|stencil| stencil.document.canvases.len())
                else {
                    return;
                };
                let panel = &mut self.stencils;
                if panel.selected == Some(index) {
                    if canvases > 1 && !panel.unfolded.remove(&index) {
                        panel.unfolded.insert(index);
                    }
                } else {
                    panel.selected = Some(index);
                    panel.canvas = 0;
                    if canvases > 1 {
                        panel.unfolded.insert(index);
                    }
                }
            }
            StencilDo::SelectCanvas(index, canvas) => {
                if self
                    .stencils
                    .library
                    .get(index)
                    .is_some_and(|stencil| canvas < stencil.document.canvases.len())
                {
                    self.stencils.selected = Some(index);
                    self.stencils.canvas = canvas;
                }
            }
            StencilDo::FoldCategory(index) => {
                if !self.stencils.folded_categories.remove(&index) {
                    self.stencils.folded_categories.insert(index);
                }
            }
            StencilDo::Take(key) => self.take_piece(key),
            StencilDo::AddSelection => self.ask_which_stencil(),
            StencilDo::Adding(AddingDo::Target(to)) => {
                let own = to.is_none_or(|index| {
                    self.stencils
                        .library
                        .get(index)
                        .is_some_and(|stencil| stencil.path.is_some())
                });
                if let Some(adding) = &mut self.stencils.adding
                    && own
                {
                    adding.to = to;
                    adding.problem = None;
                }
            }
            StencilDo::Adding(AddingDo::Add) => self.add_selection_to_stencil(),
            StencilDo::Adding(AddingDo::Cancel) => self.put_stencil_sheet_away(),
            StencilDo::Edit => {
                if let Some(path) = self.selected_stencil().and_then(|one| one.path.clone()) {
                    self.busy = Some("opening");
                    self.send(Request::Open(path));
                }
            }
            // A new one with nothing in it, made by the worker among the
            // person's own and then opened (`stencil_made`).
            StencilDo::CreateEmpty => {
                if let Some(folder) = self.stencils.folder.clone() {
                    self.send(Request::CreateStencil { folder });
                }
            }
            // A copy among the person's own, made by the worker and then
            // opened (`stencil_made`).
            StencilDo::EditDuplicate => {
                if let (Some(selected), Some(folder)) =
                    (self.selected_stencil(), self.stencils.folder.clone())
                {
                    let stencil = Box::new(selected.clone());
                    self.send(Request::DuplicateStencil { stencil, folder });
                }
            }
            // Deleting is for good, so it is asked first, on a sheet.
            StencilDo::Delete => {
                if self.stencils.folder.is_some() {
                    self.stencils.deleting =
                        self.selected_stencil().and_then(|one| one.path.clone());
                }
            }
            StencilDo::Deleting(DeletingDo::Cancel) => self.stencils.deleting = None,
            StencilDo::Deleting(DeletingDo::Delete) => {
                if let (Some(path), Some(folder)) =
                    (self.stencils.deleting.take(), self.stencils.folder.clone())
                {
                    self.send(Request::DeleteStencil { path, folder });
                }
            }
            // The system's dialog asks, and the answer comes back as a
            // file chosen (`heard`). A stencil OmniGraffle wrote may be
            // called a document, so both endings are offered.
            StencilDo::Install => {
                if self.stencils.folder.is_some() {
                    let dialog = rfd::AsyncFileDialog::new()
                        .set_title("Load a stencil")
                        .add_filter("OmniGraffle stencil", &[stencil::KIND, "graffle"])
                        .pick_file();
                    self.send(Request::Choose(
                        Purpose::InstallStencil,
                        Box::pin(async move { dialog.await.map(|file| file.path().to_owned()) }),
                    ));
                }
            }
        }
        self.want_stencil_pictures();
    }

    /// The stencil selected in the outline, if one is.
    pub(crate) fn selected_stencil(&self) -> Option<&Stencil> {
        self.stencils
            .selected
            .and_then(|index| self.stencils.library.get(index))
    }

    /// A stencil was made among a person's own, a copy of another or an
    /// empty one, or could not be: it is opened in a window, to be
    /// edited, and the library read again with it selected.
    pub(crate) fn stencil_made(&mut self, made: Result<PathBuf, String>) {
        match made {
            Ok(path) => {
                self.stencils.to_show = Some(path.clone());
                self.ask_for_library();
                self.busy = Some("opening");
                self.send(Request::Open(path));
            }
            Err(message) => self.message = Some(message),
        }
    }

    /// A stencil was deleted, or could not be: the library is read again.
    pub(crate) fn stencil_deleted(&mut self, gone: Result<PathBuf, String>) {
        match gone {
            Ok(path) => {
                let name = path
                    .file_stem()
                    .map(|name| fit_to_show(&name.to_string_lossy(), 60))
                    .unwrap_or_default();
                self.news = Some(format!("Deleted the stencil {name}"));
                self.ask_for_library();
            }
            Err(message) => self.message = Some(message),
        }
    }

    /// Puts up the sheet that asks which stencil what is selected is to be
    /// added to: the one open in the outline, if it is one of a person's
    /// own, or else a new one. The library is read again meanwhile, the
    /// panel perhaps never having been opened.
    fn ask_which_stencil(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        if self.stencils.folder.is_none() {
            return;
        }
        let pieces = open
            .session
            .copy(open.canvas, &open.selection)
            .map_or(0, |clip| clip.len());
        if pieces == 0 {
            return;
        }
        let to = self.stencils.selected.filter(|index| {
            self.stencils
                .library
                .get(*index)
                .is_some_and(|stencil| stencil.path.is_some())
        });
        self.stencils.adding = Some(AddingToStencil {
            to,
            name: String::new(),
            pieces,
            problem: None,
        });
        self.ask_for_library();
    }

    /// What a new stencil is to be called, as it stands in its field: what
    /// is being typed there, or else what was last given.
    pub(crate) fn stencil_name_now(&self) -> String {
        match &self.keys {
            Keys::Field(Field {
                name,
                draft: Some(draft),
            }) if *name == WindowSetting::StencilName.name() => draft.trim().to_owned(),
            _ => self
                .stencils
                .adding
                .as_ref()
                .map(|adding| adding.name.clone())
                .unwrap_or_default(),
        }
    }

    /// Puts that sheet away. The keys are the commands' again, if its
    /// field had them.
    fn put_stencil_sheet_away(&mut self) {
        self.stencils.adding = None;
        if matches!(
            &self.keys,
            Keys::Field(field) if WindowSetting::of(field.name) == Some(WindowSetting::StencilName)
        ) {
            self.keys = Keys::Commands;
        }
    }

    /// Adds what is selected to the stencil the sheet has chosen, as
    /// pieces with their names and their pictures: the worker writes the
    /// stencil's file. What is wrong with a new one's name is said on the
    /// sheet, which stays.
    fn add_selection_to_stencil(&mut self) {
        let (Some(adding), Some(folder), Some(open)) = (
            self.stencils.adding.clone(),
            self.stencils.folder.clone(),
            &self.open,
        ) else {
            return;
        };
        let to = match adding.to {
            Some(index) => self
                .stencils
                .library
                .get(index)
                .and_then(|stencil| stencil.path.clone())
                .ok_or_else(|| "that stencil is no longer there".to_owned()),
            None => stencil::new_path(&folder, &self.stencil_name_now()),
        };
        let to = match to {
            Ok(to) => to,
            Err(problem) => {
                if let Some(adding) = &mut self.stencils.adding {
                    adding.problem = Some(problem);
                }
                return;
            }
        };
        let Ok(clip) = open.session.copy(open.canvas, &open.selection) else {
            return;
        };
        let clip = Clip::clone(&clip)
            .with_image_files(
                &open.loaded.file.resources,
                &open.loaded.document.added_images,
            )
            .keeping_names();
        self.put_stencil_sheet_away();
        self.send(Request::AddToStencil {
            clip: Arc::new(clip),
            to,
        });
    }

    /// Pieces were added to a stencil, or could not be: the library is
    /// read again and that stencil opened, or what was wrong is said.
    pub(crate) fn added_to_stencil(&mut self, added: Result<(PathBuf, usize), String>) {
        match added {
            Ok((path, pieces)) => {
                let name = path
                    .file_stem()
                    .map(|name| fit_to_show(&name.to_string_lossy(), 60))
                    .unwrap_or_default();
                self.news = Some(match pieces {
                    1 => format!("Added 1 piece to the stencil {name}"),
                    count => format!("Added {count} pieces to the stencil {name}"),
                });
                self.stencils.to_show = Some(path);
                self.ask_for_library();
            }
            Err(message) => self.message = Some(message),
        }
    }

    /// Takes a piece in hand: the canvas then shows it under the pointer
    /// and puts it down where the pointer is let go or pressed (the
    /// owner's choice, 5 December 2026: a piece in hand is a tool, as the
    /// shape tool is, so that the panel and the canvas know nothing of
    /// each other). Taken again, the piece in hand is put back.
    fn take_piece(&mut self, key: PieceKey) {
        if self.open.is_none() {
            return;
        }
        if self.tool == Mode::Place
            && self
                .stencils
                .in_hand
                .as_ref()
                .is_some_and(|held| held.key == key)
        {
            self.take_tool(Mode::Select);
            return;
        }
        let Some((size, clip)) = self.stencils.library.get(key.stencil).and_then(|from| {
            let piece = from
                .pieces()
                .into_iter()
                .find(|piece| piece.canvas == key.canvas && piece.id == key.id)?;
            let clip = from.clip(&piece).ok()?;
            Some(((piece.size.width, piece.size.height), clip))
        }) else {
            return;
        };
        self.take_tool(Mode::Place);
        self.stencils.in_hand = Some(InHand { key, size, clip });
    }

    /// How large the piece in hand is, for the canvas, if one is.
    pub(crate) fn placing_size(&self) -> Option<(f64, f64)> {
        self.stencils
            .in_hand
            .as_ref()
            .filter(|_| self.tool == Mode::Place)
            .map(|held| held.size)
    }

    /// The command that puts the piece in hand on the canvas showing with
    /// its top left corner at a place.
    fn placing_change(&self, at: diagrand_model::Point) -> Option<Change> {
        let open = self.open.as_ref()?;
        let held = self
            .stencils
            .in_hand
            .as_ref()
            .filter(|_| self.tool == Mode::Place)?;
        // Put down on a shape, a group or a table, it takes that
        // thing's place (the owner's choice, 5 December 2026: always, with
        // no key to say otherwise, since "I can just drop the second one
        // next to the first and then drag it on top"). "On" is where the
        // pointer is, which is the piece's middle.
        let middle = diagrand_model::Point::new(at.x + held.size.0 / 2.0, at.y + held.size.1 / 2.0);
        let canvas = &open.session.document().canvases[open.canvas];
        let under = diagrand_engine::hit::hit(canvas, middle, 0.0)
            .and_then(|id| canvas.find(id))
            .filter(|under| {
                under.as_line().is_none()
                    && !under
                        .as_shape()
                        .is_some_and(|shape| shape.label_of.is_some())
            });
        // A line as a piece takes nothing's place.
        let takes_places = self
            .stencils
            .library
            .get(held.key.stencil)
            .and_then(|from| from.document.canvases.get(held.key.canvas))
            .and_then(|canvas| canvas.find(held.key.id))
            .is_some_and(|piece| piece.as_line().is_none());
        if let (Some(under), true) = (under, takes_places) {
            return Some(stencil::replace_with(
                held.clip.clone(),
                open.canvas,
                under.id,
            ));
        }
        // Put down on a line, it goes into the line, which becomes two
        // joined to it (the owner's design, 5 December 2026). A line is
        // thin, so as near as a press on one counts; the nearest the
        // front is taken. Only a piece put down does this, never a shape
        // moved over a line: "It would be annoying if I were just moving
        // a shape around and all the lines kept jumping to it."
        let reach = crate::canvas::REACH / self.zoom.max(f64::MIN_POSITIVE);
        let line = diagrand_engine::hit::hits(canvas, middle, reach, false)
            .into_iter()
            .find(|id| canvas.find(*id).is_some_and(|on| on.as_line().is_some()));
        Some(match line {
            Some(line) if takes_places => Change::Insert {
                canvas: open.canvas,
                line,
                clip: held.clip.clone(),
                at: Some(middle),
            },
            _ => stencil::place_clip(held.clip.clone(), open.canvas, at),
        })
    }

    /// What the worker has said of the piece in hand in a thing's place,
    /// if it has been asked of this document, this thing and this piece
    /// and has answered: the bounds that hold the words, or `None` in it
    /// if they fit.
    fn fitted_for(&self, graphic: i64) -> Option<Option<diagrand_model::Rect>> {
        let open = self.open.as_ref()?;
        let held = self.stencils.in_hand.as_ref()?;
        self.stencils
            .fitted
            .as_ref()
            .filter(|fitted| {
                Arc::ptr_eq(&fitted.base, open.session.document())
                    && fitted.graphic == graphic
                    && fitted.key == held.key
            })
            .and_then(|fitted| fitted.answer)
    }

    /// The piece in hand in a thing's place, and made larger for its
    /// words where the worker has said it must be: one command, so that
    /// what is tried and what is done are the same.
    fn with_room(&self, change: Change) -> Change {
        let Change::Replace {
            canvas, graphic, ..
        } = &change
        else {
            return change;
        };
        match self.fitted_for(*graphic) {
            Some(Some(bounds)) => Change::Together(vec![
                change.clone(),
                Change::SetBounds {
                    canvas: *canvas,
                    graphic: *graphic,
                    bounds,
                },
            ]),
            _ => change,
        }
    }

    /// Shows the piece in hand where it would be put, without putting it
    /// there: the paste is tried on a copy of the document, as a drag is.
    ///
    /// **What is shown is what will be there** (the owner, 5 December
    /// 2026: "The preview that the user sees before they drop the shape?
    /// It is a different size than they see after they drop it"). A piece
    /// shown in a thing's place may have to grow for that thing's words,
    /// which only the worker, having the fonts, can say: so it is asked
    /// the first time the piece is shown over a thing, and when it
    /// answers the piece is shown again at the size it will have. Until
    /// then, a moment, it is shown as it would be were the words to fit.
    pub(crate) fn try_in_hand(&mut self, at: diagrand_model::Point) {
        let Some(change) = self.placing_change(at) else {
            self.show_tried(None);
            return;
        };
        let target = match &change {
            Change::Replace { graphic, .. } => Some(*graphic),
            _ => None,
        };
        let known = target.is_some_and(|graphic| self.fitted_for(graphic).is_some());
        let tried = self.open.as_ref().and_then(|open| {
            let mut scratch = Session::new(Document::clone(open.session.document()));
            scratch.apply(&self.with_room(change.clone())).ok()?;
            Some(scratch.document().clone())
        });
        // Asked once for this document, this thing and this piece.
        if let (Some(graphic), false, Some(tried), Some(open), Some(held)) =
            (target, known, &tried, &self.open, &self.stencils.in_hand)
        {
            let asked = self.stencils.fitted.as_ref().is_some_and(|fitted| {
                Arc::ptr_eq(&fitted.base, open.session.document())
                    && fitted.graphic == graphic
                    && fitted.key == held.key
            });
            if asked {
                if let Some(fitted) = &mut self.stencils.fitted {
                    fitted.at = at;
                }
            } else {
                self.stencils.fitted = Some(Fitted {
                    base: open.session.document().clone(),
                    graphic,
                    key: held.key,
                    asked_of: tried.clone(),
                    at,
                    answer: None,
                });
                let request = Request::FitWords {
                    document: Arc::new(Loaded {
                        document: tried.clone(),
                        ..Loaded::clone(&open.loaded)
                    }),
                    canvas: open.canvas,
                    graphic,
                };
                self.send(request);
            }
        }
        self.show_tried(tried);
    }

    /// Puts the piece in hand on the canvas showing, its top left corner
    /// at a place: one step to undo. It is selected, and the selection
    /// tool is back in hand.
    pub(crate) fn place_in_hand(&mut self, at: diagrand_model::Point) {
        let was_trying = self
            .open
            .as_mut()
            .is_some_and(|open| open.tried.take().is_some());
        let Some(change) = self.placing_change(at) else {
            if was_trying {
                self.changed();
            }
            return;
        };
        // In a thing's place, with the room its words want if the worker
        // has said: then it is done as it was shown, at once. If it was
        // put down before the worker answered, it is asked again of the
        // document as it then is, and grown when the answer comes
        // (`words_fit`).
        let replaced = match &change {
            Change::Replace { graphic, .. } => Some(*graphic),
            _ => None,
        };
        let measured = replaced.is_some_and(|graphic| self.fitted_for(graphic).is_some());
        let change = self.with_room(change);
        let into_a_line = matches!(change, Change::Insert { .. });
        match self.carry_out(&change) {
            Some(report) => {
                self.select_made(&report);
                // Of a piece put into a line, the piece: not the line
                // that was made to run on from it.
                if let (true, Some(open)) = (into_a_line, &mut self.open) {
                    let canvas = &open.loaded.document.canvases[open.canvas];
                    open.selection.retain(|id| {
                        canvas
                            .find(*id)
                            .is_some_and(|made| made.as_line().is_none())
                    });
                }
                self.take_tool(Mode::Select);
                self.stencils.fitted = None;
                if let (Some(graphic), false, Some(open)) = (replaced, measured, &self.open) {
                    let request = Request::FitWords {
                        document: open.loaded.clone(),
                        canvas: open.canvas,
                        graphic,
                    };
                    self.send(request);
                }
            }
            // It could not be put there (the layer in hand is locked,
            // say): what was shown of it goes, and it stays in hand.
            None if was_trying => self.changed(),
            None => {}
        }
    }
}

impl Win {
    /// A shape that took another's place has not room for its words: it
    /// is made larger about its middle, as a part of the step that put it
    /// there, so that one undo takes both back. Not if anything has been
    /// done to the document since.
    pub(crate) fn words_fit(
        &mut self,
        of: &Arc<Document>,
        canvas: usize,
        graphic: i64,
        bounds: Option<diagrand_model::Rect>,
    ) {
        // An answer about a piece being shown in a thing's place: kept,
        // and the piece shown again as it will be.
        if let Some(fitted) = &mut self.stencils.fitted
            && Arc::ptr_eq(&fitted.asked_of, of)
            && fitted.graphic == graphic
        {
            fitted.answer = Some(bounds);
            let at = fitted.at;
            let showing = self.tool == Mode::Place
                && self.open.as_ref().is_some_and(|open| open.tried.is_some());
            if showing {
                self.try_in_hand(at);
            }
            return;
        }
        // An answer about a piece that was put down before it was known.
        let (Some(bounds), Some(open)) = (bounds, &mut self.open) else {
            return;
        };
        if !Arc::ptr_eq(open.session.document(), of) {
            return;
        }
        let grown = open.session.amend(&Change::SetBounds {
            canvas,
            graphic,
            bounds,
        });
        if grown.is_ok_and(|report| !report.changes.is_empty()) {
            self.changed();
        }
    }
}

/// A stencil as a document the worker can draw from.
fn loaded_of(from: &Stencil) -> Loaded {
    Loaded {
        name: from.name.clone(),
        path: from.path.clone(),
        document: from.document.clone(),
        file: from.file.clone(),
    }
}

/// Rows one under another, close together, as the sidebar's are.
fn close_rows<Seq>(rows: Seq) -> impl WidgetView<App> + use<Seq>
where
    Seq: xilem::view::FlexSequence<App, ()>,
{
    flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(1.0))
}

/// A part of the panel that scrolls by itself: rows one under another, as
/// wide as the panel.
fn scrolling<Seq>(rows: Seq) -> impl WidgetView<App> + use<Seq>
where
    Seq: xilem::view::FlexSequence<App, ()>,
{
    let column = sized_box(close_rows(rows))
        .fixed_width(Length::const_px(INSPECTOR_WIDTH))
        .padding(xilem::masonry::properties::Padding {
            top: Length::const_px(4.0),
            bottom: Length::const_px(8.0),
            left: Length::const_px(LEFT),
            right: Length::const_px(RIGHT),
        });
    portal(column).constrain_horizontal(true)
}

/// The stencil library, as the panel at the right of the window: the
/// outline above, the pieces of the canvas selected below, and between
/// them a bar that slides.
pub(crate) fn stencils_panel(win: &Win) -> Box<xilem::AnyWidgetView<App, ()>> {
    let id = win.id;
    let panel = &win.stencils;
    let run = move |what: StencilDo| move |app: &mut App| app.run(id, Command::Stencils(what));
    let searching = win.stencil_search_now().is_some();
    let fold_mark = |folded: bool| {
        if folded {
            &icons::FOLDED
        } else {
            &icons::UNFOLDED
        }
    };
    // A row of the outline, set in so many steps.
    let set_in = |steps: f64, row: Box<xilem::AnyWidgetView<App, ()>>| {
        flex_row((
            xilem::view::FlexSpacer::Fixed(Length::const_px(steps * SET_IN)),
            row.flex(1.0),
        ))
        .boxed()
    };

    // The outline: the categories, their stencils, and under a stencil of
    // several canvases, those. The row that is marked is the one whose
    // pieces show below: a canvas's, or its stencil's where the canvases
    // are not listed.
    let mut outline: Vec<Box<xilem::AnyWidgetView<App, ()>>> = Vec::new();
    for (place, category) in panel.categories().into_iter().enumerate() {
        let folded = panel.folded_categories.contains(&place);
        outline.push(
            tree_row(
                Some(fold_mark(folded)),
                fit_to_show(category, 40),
                false,
                true,
                run(StencilDo::FoldCategory(place)),
            )
            .boxed(),
        );
        if folded {
            continue;
        }
        for (index, one) in panel.library.iter().enumerate() {
            if one.category != category {
                continue;
            }
            let selected = panel.selected == Some(index) && !searching;
            let canvases = &one.document.canvases;
            let listed = canvases.len() > 1 && panel.unfolded.contains(&index);
            outline.push(set_in(
                1.0,
                tree_row(
                    Some(if canvases.len() > 1 {
                        fold_mark(!listed)
                    } else {
                        &icons::STENCILS
                    }),
                    fit_to_show(&one.name, 40),
                    selected && !listed,
                    false,
                    run(StencilDo::Select(index)),
                )
                .boxed(),
            ));
            if !listed {
                continue;
            }
            for (at, canvas) in canvases.iter().enumerate() {
                outline.push(set_in(
                    2.0,
                    tree_row(
                        None,
                        fit_to_show(&canvas.name, 40),
                        selected && panel.canvas == at,
                        false,
                        run(StencilDo::SelectCanvas(index, at)),
                    )
                    .boxed(),
                ));
            }
        }
    }

    // The pieces, three across: each a white tile with its picture, its
    // name said when the pointer rests on it.
    let shown = win.stencil_pieces();
    let mut tiles: Vec<Box<xilem::AnyWidgetView<App, ()>>> = Vec::new();
    if let Some(shown) = &shown {
        for across in shown.pieces.chunks(ACROSS) {
            let cells: Vec<_> = across
                .iter()
                .map(|(key, piece)| {
                    let picture = panel.pictures.get(key).cloned().flatten().map(|drawn| {
                        sized_box(image(drawn))
                            .fixed_width(Length::const_px(PICTURE.0))
                            .fixed_height(Length::const_px(PICTURE.1))
                    });
                    // What a search found says which stencil it is from
                    // as well.
                    let mut says = fit_to_show(&piece.name, 40);
                    if shown.found
                        && let Some(from) = panel.library.get(key.stencil)
                    {
                        says = format!("{says} ({})", fit_to_show(&from.name, 30));
                    }
                    // The tile is no button: a button holds the pointer
                    // from the press to its release, and the canvas would
                    // then hear nothing of a piece dragged onto it. The
                    // press is heard as it goes down, and the piece is in
                    // hand from then; the one in hand has an edge in the
                    // color of what is selected (the owner's wish, 5
                    // December 2026, in place of a dark one).
                    let held = win.tool == Mode::Place
                        && panel.in_hand.as_ref().is_some_and(|held| held.key == *key);
                    let key = *key;
                    // A box's size is said with its padding and its edge
                    // in it.
                    let around = 2.0 * (TILE_EDGE + TILE_BORDER);
                    let tile = sized_box(flex_row(picture))
                        .fixed_width(Length::const_px(PICTURE.0 + around))
                        .fixed_height(Length::const_px(PICTURE.1 + around))
                        .padding(Length::const_px(TILE_EDGE))
                        .background_color(xilem::Color::WHITE)
                        .border(
                            if held {
                                colors::ACCENT
                            } else {
                                xilem::Color::TRANSPARENT
                            },
                            Length::const_px(TILE_BORDER),
                        );
                    tooltip(
                        press_watch(tile, move |app: &mut App, pressed: Pressed| {
                            if pressed.is_primary() && !pressed.asks_for_menu() {
                                app.run(id, Command::Stencils(StencilDo::Take(key)));
                            }
                        })
                        .on_down(),
                        says,
                    )
                    .colors(TooltipColors::LIGHT)
                })
                .collect();
            tiles.push(
                flex_row(cells)
                    .gap(Length::const_px(crate::rows::GAP))
                    .boxed(),
            );
        }
        if shown.more > 0 {
            tiles.push(
                label(format!("and {} more: search to find one", shown.more))
                    .color(colors::DIM)
                    .boxed(),
            );
        }
    }

    // The bar between the two: which stencil and canvas the pieces are
    // of, and a gear that opens the menu of what can be done with that
    // stencil (the owner's design, 5 December 2026: at the head of the
    // panel it was not clear which stencil the menu was about). While
    // something is searched for it says how much was found, and has no
    // gear, what shows being of no one stencil.
    let title = shown
        .as_ref()
        .map_or_else(String::new, |shown| shown.title.clone());
    let gear = (!searching && panel.selected.is_some()).then(|| {
        press_watch(
            tooltip(
                icon(icons::GEAR.clone(), colors::TEXT, "Stencil Actions").side(15.0),
                "Stencil Actions",
            )
            .colors(TooltipColors::LIGHT),
            move |app: &mut App, pressed: Pressed| {
                app.run(
                    id,
                    Command::SidebarMenu {
                        about: ContextOf::Stencil,
                        at: pressed.at,
                    },
                );
            },
        )
    });
    let bar = flex_row((
        diagrand_ui_kit::elided_label(title, crate::rows::TEXT, colors::TEXT)
            .bold(true)
            .flex(1.0),
        gear,
    ))
    .padding(xilem::masonry::properties::Padding {
        top: Length::const_px(3.0),
        bottom: Length::const_px(3.0),
        left: Length::const_px(LEFT),
        right: Length::const_px(RIGHT),
    });

    // How many files in a person's folder could not be read.
    let unread = (panel.unread > 0).then(|| {
        diagrand_ui_kit::elided_label(
            match panel.unread {
                1 => "1 file in your stencils folder is not a stencil".to_owned(),
                count => format!("{count} files in your stencils folder are not stencils"),
            },
            crate::rows::TEXT,
            colors::DIM,
        )
        .wraps(true)
        .boxed()
    });
    tiles.extend(unread);

    // The two parts, with a bar between that slides: a third of the
    // height above it to begin with (the owner's wish, 5 December 2026).
    // The bar that slides is the toolkit's, a thin one; what says which
    // stencil, with the gear, is just under it and moves with it.
    let below = flex_col((bar, scrolling(tiles).flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(0.0));
    let parts = xilem::view::split(scrolling(outline), below)
        .split_axis(xilem::masonry::kurbo::Axis::Vertical)
        .split_point(OUTLINE_SHARE)
        .min_lengths(Length::const_px(40.0), Length::const_px(90.0))
        .bar_thickness(Length::const_px(5.0))
        .solid_bar(false);
    let head = flex_col((
        heading("Stencils"),
        typed_field_stretched(
            win,
            WindowSetting::StencilSearch.name(),
            panel.search.clone(),
            "Search",
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::const_px(crate::rows::BETWEEN))
    .padding(xilem::masonry::properties::Padding {
        top: Length::const_px(8.0),
        bottom: Length::const_px(6.0),
        left: Length::const_px(LEFT),
        right: Length::const_px(RIGHT),
    });
    sized_box(
        flex_col((head, parts.flex(1.0)))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(0.0)),
    )
    .fixed_width(Length::const_px(INSPECTOR_WIDTH))
    .background_color(colors::PANEL)
    .boxed()
}

/// The question whether a stencil is to be deleted, over a veil as the
/// other sheets are: it cannot be undone, so it is asked, and Return does
/// not answer it.
pub(crate) fn delete_stencil_sheet(win: &Win) -> Option<impl WidgetView<App> + use<>> {
    let path = win.stencils.deleting.as_ref()?;
    let id = win.id;
    let doing = move |what: DeletingDo| {
        move |app: &mut App| app.run(id, Command::Stencils(StencilDo::Deleting(what)))
    };
    let name = path
        .file_stem()
        .map(|name| fit_to_show(&name.to_string_lossy(), 40))
        .unwrap_or_default();
    let delete = xilem::view::button(
        label("Delete").color(colors::ON_STRONG),
        doing(DeletingDo::Delete),
    )
    .background_color(colors::ACCENT);
    let whole = sized_box(
        flex_col((
            heading(&format!("Delete the stencil “{name}”?")),
            diagrand_ui_kit::elided_label(
                "Its file is deleted from your stencils for good. This cannot be undone."
                    .to_owned(),
                crate::rows::TEXT,
                colors::TEXT,
            )
            .wraps(true),
            flex_row((
                xilem::view::FlexSpacer::Flex(1.0),
                text_button("Cancel (Esc)", doing(DeletingDo::Cancel)),
                delete,
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(12.0)),
    )
    .fixed_width(Length::const_px(360.0))
    .padding(Length::const_px(16.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(10.0));
    Some(on_veil(whole))
}

/// The sheet that asks which stencil what is selected is to be added to,
/// over a veil as the others are: one of a person's own, or a new one,
/// which is named there; Cancel and Add, each saying its key.
pub(crate) fn add_to_stencil_sheet(win: &Win) -> Option<impl WidgetView<App> + use<>> {
    let adding = win.stencils.adding.as_ref()?;
    let id = win.id;
    let doing = move |what: StencilDo| move |app: &mut App| app.run(id, Command::Stencils(what));
    // A person's own, each by its category and its name; and a new one.
    let mut places = Vec::new();
    let mut choices: Vec<(String, Command)> = Vec::new();
    for (index, one) in win.stencils.library.iter().enumerate() {
        if one.path.is_some() {
            places.push(Some(index));
            choices.push((
                format!(
                    "{}: {}",
                    fit_to_show(&one.category, 24),
                    fit_to_show(&one.name, 30)
                ),
                Command::Stencils(StencilDo::Adding(AddingDo::Target(Some(index)))),
            ));
        }
    }
    places.push(None);
    choices.push((
        "New Stencil".to_owned(),
        Command::Stencils(StencilDo::Adding(AddingDo::Target(None))),
    ));
    let chosen = places.iter().position(|place| *place == adding.to);
    let which = sized_box(pick(id, choices, chosen).label("stencil.to"))
        .fixed_width(Length::const_px(240.0));
    let name = adding.to.is_none().then(|| {
        named(
            "Name",
            typed_field_saying(
                win,
                WindowSetting::StencilName.name(),
                adding.name.clone(),
                240.0,
                "What to call it",
            ),
        )
    });
    let says = match adding.pieces {
        1 => "What is selected will be one piece of the stencil.".to_owned(),
        count => format!(
            "The {count} objects selected will be {count} pieces. To make one piece of them, \
             group them first."
        ),
    };
    let problem = adding.problem.as_ref().map(|problem| {
        diagrand_ui_kit::elided_label(
            crate::view::as_error(problem),
            crate::rows::TEXT,
            colors::TEXT,
        )
        .wraps(true)
    });
    let add = xilem::view::button(
        label("Add (Return)").color(colors::ON_STRONG),
        doing(StencilDo::Adding(AddingDo::Add)),
    )
    .background_color(colors::ACCENT);
    let whole = sized_box(
        flex_col((
            heading("Add Selection to Stencil"),
            diagrand_ui_kit::elided_label(says, crate::rows::TEXT, colors::DIM).wraps(true),
            named("Stencil", which),
            name,
            problem,
            flex_row((
                xilem::view::FlexSpacer::Flex(1.0),
                text_button("Cancel (Esc)", doing(StencilDo::Adding(AddingDo::Cancel))),
                add,
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(12.0)),
    )
    .fixed_width(Length::const_px(360.0))
    .padding(Length::const_px(16.0))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(10.0));
    Some(on_veil(whole))
}
