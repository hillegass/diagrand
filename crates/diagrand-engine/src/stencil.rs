//! Stencils: documents whose objects are pieces to be put on a canvas.
//!
//! A stencil is an ordinary document used in a particular way
//! (`Plan/11-stencils-templates-styles.md`). Each canvas of it is a
//! section, titled with the canvas's name; every object at the top of a
//! canvas is one piece, a group counting as one; a piece is called by its
//! object's name and described by its note. Putting a piece on a canvas
//! copies it, and the copy remembers nothing of where it came from: it is
//! a paste ([`Command::Paste`]) of a [`Clip`] taken from the stencil.
//!
//! The stencils that come with the program are made here by the engine's
//! own commands ([`standard`]), so that every outline in them is ours. A
//! person's own are `.gstencil` files in a folder ([`user_folder`]), a
//! folder inside it being a category; OmniGraffle's stencils put there
//! work as they are.
//!
//! A stencil from a file is data, as any document is: its names and notes
//! are whatever the file says, and whoever shows them makes them fit to
//! show.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use diagrand_format::graffle::{Form, GraffleFile, read_graffle_file};
use diagrand_model::{CanvasSizing, Document, Graphic, GraphicKind, Point, Size, Vec2};

use crate::example::Maker;
use crate::session::{Command, CommandError};
use crate::structure::{self, Clip};

/// What a stencil's file name ends in.
pub const KIND: &str = "gstencil";

/// The category of the stencils that come with the program.
pub const STANDARD: &str = "Diagrand";

/// The category of a person's stencils that are in no folder of their
/// own, as OmniGraffle calls it.
pub const LOOSE: &str = "Miscellaneous";

/// The most stencil files read from a folder: a folder with more has the
/// rest passed over, in the order of their names.
pub const MOST_FILES: usize = 500;

/// A document used as a stencil.
#[derive(Debug, Clone)]
pub struct Stencil {
    /// What it is called: its file's name without the ending.
    pub name: String,
    /// The folder it is in among a person's stencils, [`LOOSE`] for one in
    /// none, or [`STANDARD`].
    pub category: String,
    /// Where its file is. `None` for one that comes with the program.
    pub path: Option<PathBuf>,
    pub document: Arc<Document>,
    /// The file it was read from, which holds its pictures.
    pub file: Arc<GraffleFile>,
}

/// One thing a stencil offers: an object at the top of one of its canvases.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Which canvas of the stencil it is on, from 0.
    pub canvas: usize,
    /// Its ID on that canvas.
    pub id: i64,
    /// What it is called: the object's name, or else the first of its
    /// words, or else what kind of thing it is.
    pub name: String,
    /// The object's note, as plain words. Empty if it has none.
    pub note: String,
    pub size: Size,
}

/// A canvas of a stencil: its title and its pieces, in the order they
/// were drawn, the one at the back first.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub title: String,
    pub pieces: Vec<Piece>,
}

/// A piece found by searching.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Which of the stencils searched it is in.
    pub stencil: usize,
    pub piece: Piece,
}

/// A file among a person's stencils that could not be read, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Unread {
    pub path: PathBuf,
    pub why: String,
}

/// What a nameless object is called: the first of its words, or its kind.
fn called(graphic: &Graphic) -> String {
    if let Some(name) = graphic.name.as_deref().map(str::trim)
        && !name.is_empty()
    {
        return name.to_owned();
    }
    match &graphic.kind {
        GraphicKind::Shape(shape) => {
            let words = shape
                .text
                .rtf
                .as_deref()
                .map(diagrand_text::rtf::plain_text)
                .unwrap_or_default();
            let first: String = words
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or_default()
                .chars()
                .take(40)
                .collect();
            if first.is_empty() {
                shape.shape.clone()
            } else {
                first
            }
        }
        GraphicKind::Line(_) => "Line".to_owned(),
        GraphicKind::Group(_) => "Group".to_owned(),
        GraphicKind::Table(_) => "Table".to_owned(),
        GraphicKind::Other(_) => "Object".to_owned(),
    }
}

impl Stencil {
    /// A document as a stencil.
    pub fn of(
        name: &str,
        category: &str,
        path: Option<PathBuf>,
        file: GraffleFile,
    ) -> Option<Self> {
        let document = Document::from_plist(&file.data).ok()?.document;
        Some(Self {
            name: name.to_owned(),
            category: category.to_owned(),
            path,
            document: Arc::new(document),
            file: Arc::new(file),
        })
    }

    /// Its canvases, each with its pieces. The label of a line is no
    /// piece, going with its line; nor is anything with no place.
    ///
    /// **Nor is anything on a layer that does not print.** OmniGraffle's
    /// own stencils keep their headings and the words under their pieces
    /// on such a layer ("Annotations", "Labels"), and its manual has a
    /// setting of the stencil browser to show what is on non-printing
    /// layers, so that left alone it shows only what prints. Found on
    /// 5 December 2026, when its stencils were first read here and their
    /// headings were offered as pieces.
    pub fn sections(&self) -> Vec<Section> {
        (0..self.document.canvases.len())
            .filter_map(|canvas| self.section(canvas))
            .collect()
    }

    /// One canvas of it, with its pieces; `None` if it has no such canvas.
    pub fn section(&self, index: usize) -> Option<Section> {
        let canvas = self.document.canvases.get(index)?;
        Some(Section {
            title: canvas.name.clone(),
            pieces: canvas
                .layers
                .iter()
                .rev()
                .filter(|layer| layer.prints)
                .flat_map(|layer| &layer.graphics)
                .filter(|graphic| {
                    !graphic
                        .as_shape()
                        .is_some_and(|shape| shape.label_of.is_some())
                })
                .filter_map(|graphic| {
                    let bounds = graphic.bounds()?;
                    Some(Piece {
                        canvas: index,
                        id: graphic.id,
                        name: called(graphic),
                        note: graphic
                            .notes
                            .as_deref()
                            .map(diagrand_text::rtf::plain_text)
                            .unwrap_or_default()
                            .trim()
                            .to_owned(),
                        size: Size::new(bounds.width, bounds.height),
                    })
                })
                .collect(),
        })
    }

    /// Every piece, canvas after canvas.
    pub fn pieces(&self) -> Vec<Piece> {
        self.sections()
            .into_iter()
            .flat_map(|section| section.pieces)
            .collect()
    }

    /// A piece by its name, in any capitals: the first so called.
    pub fn piece(&self, name: &str) -> Option<Piece> {
        let name = name.trim();
        self.pieces()
            .into_iter()
            .find(|piece| piece.name.eq_ignore_ascii_case(name))
    }

    /// The object a piece is.
    pub fn graphic(&self, piece: &Piece) -> Option<&Arc<Graphic>> {
        self.document
            .canvases
            .get(piece.canvas)?
            .graphics()
            .find(|graphic| graphic.id == piece.id)
    }

    /// A piece taken off the stencil, to be put on a canvas, with the
    /// pictures its shapes are filled with: they are among the stencil's
    /// files, and are added to the document the piece is put in.
    pub fn clip(&self, piece: &Piece) -> Result<Arc<Clip>, CommandError> {
        let canvas =
            self.document
                .canvases
                .get(piece.canvas)
                .ok_or(CommandError::NoSuchCanvas {
                    canvas: piece.canvas,
                    count: self.document.canvases.len(),
                })?;
        let clip = structure::copy(canvas, piece.canvas, &[piece.id], &self.document.images)?;
        Ok(Arc::new(clip.with_image_files(
            &self.file.resources,
            &self.document.added_images,
        )))
    }

    /// The command that puts a piece on a canvas of another document with
    /// its top left corner at a place.
    pub fn place(&self, piece: &Piece, canvas: usize, at: Point) -> Result<Command, CommandError> {
        let clip = self.clip(piece)?;
        Ok(place_clip(clip, canvas, at))
    }

    /// The command that puts a piece with its middle at a place.
    pub fn place_centered(
        &self,
        piece: &Piece,
        canvas: usize,
        middle: Point,
    ) -> Result<Command, CommandError> {
        let at = Point::new(
            middle.x - piece.size.width / 2.0,
            middle.y - piece.size.height / 2.0,
        );
        self.place(piece, canvas, at)
    }
}

/// The command that puts a piece, as a clip, in a graphic's place
/// ([`Command::Replace`]): the piece's outline, style and proportions,
/// as large as the graphic was, with the graphic's words, name and lines.
pub fn replace_with(clip: Arc<Clip>, canvas: usize, graphic: i64) -> Command {
    Command::Replace {
        canvas,
        graphic,
        clip,
        own_size: false,
    }
}

/// The command that pastes a clip with the top left corner of its box at
/// a place: for whoever keeps a piece's clip in hand ([`Stencil::clip`])
/// to put it down, perhaps many times, without taking it again.
pub fn place_clip(clip: Arc<Clip>, canvas: usize, at: Point) -> Command {
    let from = clip
        .bounds()
        .map(|bounds| Point::new(bounds.x, bounds.y))
        .unwrap_or(Point::new(0.0, 0.0));
    Command::Paste {
        canvas,
        clip,
        by: Vec2::new(at.x - from.x, at.y - from.y),
    }
}

/// The folder a person's stencils are kept in, on this kind of machine:
/// `~/.local/share/diagrand/stencils` on Linux, or under `XDG_DATA_HOME`;
/// `~/Library/Application Support/Diagrand/stencils` on a Mac.
pub fn user_folder() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let folder = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support/Diagrand")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .or_else(|| Some(home()?.join(".local/share")))?
            .join("diagrand")
    };
    Some(folder.join("stencils"))
}

/// Whether a path is a stencil's by its name. A stencil may be a folder (a
/// package), so this is asked before a folder is taken for a category.
fn is_stencil(path: &Path) -> bool {
    path.extension()
        .is_some_and(|kind| kind.eq_ignore_ascii_case(KIND))
}

/// Reads a stencil's file. Its name is the file's without the ending.
pub fn read(path: &Path, category: &str) -> Result<Stencil, String> {
    let file = read_graffle_file(path).map_err(|error| error.to_string())?;
    let name = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Stencil::of(&name, category, Some(path.to_owned()), file)
        .ok_or_else(|| "it is not a document".to_owned())
}

/// A stencil added to a person's own.
#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    /// Where it now is, in their folder.
    pub path: PathBuf,
    /// Whether it was there already, the same in every byte, so that
    /// nothing was written.
    pub already: bool,
}

/// Adds a stencil's file to a person's own: a copy of it at the top of
/// their folder, which is made if it is not there. The file must read as
/// a document, and its name is made to end in `.gstencil`, whatever it
/// ended in. Nothing there is written over: where a file of that name is
/// there already and is not the same, the copy is called "NAME 2", or 3
/// and so on. A stencil that is a folder (a package) is written anew
/// from what was read of it, as a zip archive anywhere but on a Mac,
/// where alone a folder is taken for one document.
pub fn install(from: &Path, folder: &Path) -> Result<Installed, String> {
    let file = read_graffle_file(from).map_err(|error| error.to_string())?;
    if Document::from_plist(&file.data).is_err() {
        return Err("it is not a document".to_owned());
    }
    let name = from
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| "it has no name".to_owned())?;
    // Already among them: the file itself, or one the same as it.
    let whole = |path: &Path| std::fs::canonicalize(path).ok();
    let package = from.is_dir();
    let same = |there: &Path| {
        if whole(there).is_some() && whole(there) == whole(from) {
            return true;
        }
        if package || there.is_dir() {
            return read_graffle_file(there).is_ok_and(|other| other == file);
        }
        match (std::fs::read(there), std::fs::read(from)) {
            (Ok(one), Ok(other)) => one == other,
            _ => false,
        }
    };
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let mut to = folder.join(format!("{name}.{KIND}"));
    let mut count = 1;
    while to.exists() {
        if same(&to) {
            return Ok(Installed {
                path: to,
                already: true,
            });
        }
        count += 1;
        if count > 1000 {
            return Err("there are too many stencils of that name".to_owned());
        }
        to = folder.join(format!("{name} {count}.{KIND}"));
    }
    if package {
        let mut file = file;
        if !cfg!(target_os = "macos") {
            crate::save::in_form(&mut file, Form::ZIPPED);
        }
        diagrand_format::graffle::write_graffle_file(&file, &to)
            .map_err(|error| error.to_string())?;
    } else {
        // Whole under another name, then moved into place, so that half
        // a stencil is never found there.
        let partial = folder.join(format!(".{name}.{}.partial", std::process::id()));
        let copied = std::fs::copy(from, &partial)
            .and_then(|_| std::fs::rename(&partial, &to))
            .map_err(|error| error.to_string());
        if copied.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        copied?;
    }
    Ok(Installed {
        path: to,
        already: false,
    })
}

/// Whether a path is inside a folder, both as they really are once every
/// link is followed. A path that is not there is inside nothing.
fn inside(path: &Path, folder: &Path) -> bool {
    match (std::fs::canonicalize(path), std::fs::canonicalize(folder)) {
        (Ok(path), Ok(folder)) => path != folder && path.starts_with(&folder),
        _ => false,
    }
}

/// Makes a copy of a stencil among a person's own, to be edited: beside
/// the stencil if it is one of theirs, in its folder, or else at the top
/// of their folder, which is made if it is not there. The copy is called
/// "NAME copy", or "NAME copy 2" and so on where that is taken. Returns
/// where it is.
pub fn duplicate(stencil: &Stencil, folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let beside = stencil
        .path
        .as_deref()
        .filter(|path| inside(path, folder))
        .and_then(Path::parent);
    let into = beside.unwrap_or(folder);
    let name: String = stencil
        .name
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':'))
        .collect();
    let name = name.trim().trim_start_matches('.');
    let name = if name.is_empty() { "Stencil" } else { name };
    let mut to = into.join(format!("{name} copy.{KIND}"));
    let mut count = 1;
    while to.exists() {
        count += 1;
        if count > 1000 {
            return Err("there are too many copies of that stencil".to_owned());
        }
        to = into.join(format!("{name} copy {count}.{KIND}"));
    }
    // A stencil that is a folder (a package) is written as a zip archive
    // anywhere but on a Mac, as one installed is.
    let mut file = GraffleFile::clone(&stencil.file);
    if file.form.container == diagrand_format::graffle::Container::Package
        && !cfg!(target_os = "macos")
    {
        crate::save::in_form(&mut file, Form::ZIPPED);
    }
    diagrand_format::graffle::write_graffle_file(&file, &to).map_err(|error| error.to_string())?;
    Ok(to)
}

/// Deletes a stencil of a person's own, for good: its file, or its folder
/// if it is a package. Only what is a stencil by its name and is inside
/// their folder is deleted, whatever is asked.
pub fn delete(path: &Path, folder: &Path) -> Result<(), String> {
    if !is_stencil(path) {
        return Err("it is not a stencil".to_owned());
    }
    if !inside(path, folder) {
        return Err("it is not among your own stencils".to_owned());
    }
    let is_folder = std::fs::symlink_metadata(path)
        .map_err(|error| error.to_string())?
        .is_dir();
    if is_folder {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
    .map_err(|error| error.to_string())
}

/// Where a new stencil of a person's own, of a name, would be kept: at
/// the top of their folder. The name is what a person typed: it may not
/// be empty, begin with a dot or hold a slash, and no stencil of that
/// name may be there already.
pub fn new_path(folder: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a stencil needs a name".to_owned());
    }
    if name.starts_with('.') || name.contains(['/', '\\', ':']) || name.chars().count() > 100 {
        return Err("a stencil's name is a few plain words, with no slash or colon".to_owned());
    }
    if name.chars().any(char::is_control) {
        return Err("a stencil's name is a few plain words".to_owned());
    }
    let path = folder.join(format!("{name}.{KIND}"));
    if path.exists() {
        return Err("there is a stencil of that name already: choose it, to add to it".to_owned());
    }
    Ok(path)
}

/// A stencil with nothing in it yet, as a file: zipped, as OmniGraffle
/// writes a document, so that it can carry pictures; its one canvas grows
/// to hold what is put on it.
fn empty_file() -> GraffleFile {
    let mut document = Document::new();
    document.creator = Some("Diagrand".to_owned());
    document.modifier = Some("Diagrand".to_owned());
    Arc::make_mut(&mut document.canvases[0]).set_sizing(CanvasSizing::Flexible);
    let mut data = document.to_plist();
    if let Some(root) = data.as_dictionary_mut() {
        root.insert("FileType".into(), "zipped".into());
    }
    GraffleFile {
        data,
        resources: Default::default(),
        form: Form::ZIPPED,
    }
}

/// Makes a stencil with nothing in it among a person's own, at the top of
/// their folder, which is made if it is not there: called "New Stencil",
/// or "New Stencil 2" and so on where that is taken. Returns where it is.
pub fn create_empty(folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let mut to = folder.join(format!("New Stencil.{KIND}"));
    let mut count = 1;
    while to.exists() {
        count += 1;
        if count > 1000 {
            return Err("there are too many new stencils".to_owned());
        }
        to = folder.join(format!("New Stencil {count}.{KIND}"));
    }
    diagrand_format::graffle::write_graffle_file(&empty_file(), &to)
        .map_err(|error| error.to_string())?;
    Ok(to)
}

/// How far below what a stencil holds new pieces are put, and how far
/// from the corner of a new one.
const BELOW: f64 = 30.0;

/// Adds pieces to a stencil's file, or makes the stencil if no file is
/// there: what a clip holds (taken with [`Clip::with_image_files`] and
/// [`Clip::keeping_names`], so that pictures and names come with it),
/// each object at its top a piece. They go on the stencil's first canvas,
/// below what is on it, on a layer that prints, since nothing on one that
/// does not is a piece. Returns how many pieces were added.
pub fn add_pieces(path: &Path, clip: Arc<Clip>) -> Result<usize, String> {
    if clip.is_empty() {
        return Err("nothing is selected to add".to_owned());
    }
    let file = if path.exists() {
        read_graffle_file(path).map_err(|error| error.to_string())?
    } else {
        empty_file()
    };
    let document = Document::from_plist(&file.data)
        .map_err(|_| "it is not a document".to_owned())?
        .document;
    let (document, added) = with_pieces(&document, clip).map_err(|error| error.to_string())?;
    let written = crate::save::file_for(&file, &document);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    diagrand_format::graffle::write_graffle_file(&written, path)
        .map_err(|error| error.to_string())?;
    Ok(added)
}

/// A stencil's document with what a clip holds added to its first canvas:
/// below what is there, or near the corner of an empty one, on the
/// frontmost layer that prints and may be changed; a page of a set size
/// is made taller and wider to hold it.
fn with_pieces(document: &Document, clip: Arc<Clip>) -> Result<(Document, usize), CommandError> {
    let canvas = document
        .canvases
        .first()
        .ok_or(CommandError::NoSuchCanvas {
            canvas: 0,
            count: 0,
        })?;
    let layer = canvas
        .layers
        .iter()
        .position(|layer| layer.prints && !layer.locked)
        .ok_or_else(|| {
            CommandError::BadValue(
                "the stencil has no layer that prints and is not locked, to put pieces on"
                    .to_owned(),
            )
        })?;
    let there = canvas
        .graphics()
        .filter_map(|graphic| graphic.bounds())
        .reduce(|all, bounds| all.union(&bounds));
    let at = match there {
        Some(all) => Point::new(all.x, all.y + all.height + BELOW),
        None => Point::new(BELOW, BELOW),
    };
    let added = clip.len();
    let mut session = crate::session::Session::new(document.clone());
    if canvas.active_layer != layer {
        session.apply(&Command::SetLayer {
            canvas: 0,
            layer,
            to: crate::session::LayerSetting::Active,
        })?;
    }
    session.apply(&place_clip(clip, 0, at))?;
    let mut document = Document::clone(session.document());
    let canvas = Arc::make_mut(&mut document.canvases[0]);
    let all = canvas
        .graphics()
        .filter_map(|graphic| graphic.bounds())
        .reduce(|all, bounds| all.union(&bounds));
    if let (CanvasSizing::Fixed, Some(size), Some(all)) = (canvas.sizing(), canvas.size, all) {
        canvas.size = Some(Size::new(
            size.width.max(all.x + all.width + BELOW),
            size.height.max(all.y + all.height + BELOW),
        ));
    }
    Ok((document, added))
}

/// The paths in a folder, in the order of their names. A folder that is
/// not there, or cannot be read, has none.
fn listed(folder: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(|entry| Some(entry.ok()?.path()))
                .collect()
        })
        .unwrap_or_default();
    paths.sort();
    paths
}

/// The stencils in a folder: those at its top, which are [`LOOSE`], and
/// those in each folder inside it, which is their category. Folders
/// deeper than that are not looked in. Those in folders come first, by
/// the folders' names, then the loose ones.
pub fn in_folder(folder: &Path) -> (Vec<Stencil>, Vec<Unread>) {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let mut loose = Vec::new();
    for path in listed(folder) {
        if is_stencil(&path) {
            loose.push((LOOSE.to_owned(), path));
        } else if path.is_dir() {
            let category = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            if category.starts_with('.') {
                continue;
            }
            for inner in listed(&path) {
                if is_stencil(&inner) {
                    files.push((category.clone(), inner));
                }
            }
        }
    }
    files.extend(loose);
    let mut stencils = Vec::new();
    let mut unread = Vec::new();
    for (category, path) in files.into_iter().take(MOST_FILES) {
        match read(&path, &category) {
            Ok(stencil) => stencils.push(stencil),
            Err(why) => unread.push(Unread { path, why }),
        }
    }
    (stencils, unread)
}

/// Every stencil there is: those that come with the program, then a
/// person's own from a folder, if one is given.
pub fn library(folder: Option<&Path>) -> (Vec<Stencil>, Vec<Unread>) {
    let mut stencils = standard();
    let mut unread = Vec::new();
    if let Some(folder) = folder {
        let (theirs, failed) = in_folder(folder);
        stencils.extend(theirs);
        unread = failed;
    }
    (stencils, unread)
}

/// A stencil as a person names one: by its name among those there are, in
/// any capitals, or with its category before it (`Diagrand/Shapes`); or a
/// `.gstencil` file anywhere.
///
/// One that comes with the program is found without the folder being
/// read at all, and wins over one of a person's own of the same name,
/// which its category before it still finds.
pub fn find(which: &str, folder: Option<&Path>) -> Result<Stencil, String> {
    let wanted = which.trim();
    let named = |stencil: &Stencil| {
        stencil.name.eq_ignore_ascii_case(wanted)
            || format!("{}/{}", stencil.category, stencil.name).eq_ignore_ascii_case(wanted)
    };
    if let Some(found) = standard().into_iter().find(|stencil| named(stencil)) {
        return Ok(found);
    }
    let theirs = folder.map(|folder| in_folder(folder).0).unwrap_or_default();
    if let Some(found) = theirs.into_iter().find(|stencil| named(stencil)) {
        return Ok(found);
    }
    let path = Path::new(which);
    if !path.exists() {
        return Err("it is not a stencil there is, nor a file".to_owned());
    }
    read(path, LOOSE)
}

/// Every word there is in a piece, beside its own name and note: the
/// names and the words of everything in it, a group's members and theirs.
fn words_in(graphic: &Graphic) -> String {
    let mut words = String::new();
    graphic.walk(0, &mut |inner: &Graphic, _| {
        if let Some(name) = &inner.name {
            words.push_str(name);
            words.push('\n');
        }
        if let Some(rtf) = inner.as_shape().and_then(|shape| shape.text.rtf.as_deref()) {
            words.push_str(&diagrand_text::rtf::plain_text(rtf));
            words.push('\n');
        }
    });
    words
}

/// The pieces that hold every one of some words, whatever their case: in
/// their name, their note, the words written in them (a group's members'
/// too: the owner asked whether a search read all a stencil's words, 5
/// December 2026, as the sidebar's reads all of an object's), or the
/// name of their canvas or their stencil. No words find nothing.
///
/// What is on a layer that does not print is not read, being no part of
/// any piece: the words OmniGraffle's stencils have under their pieces
/// are there.
pub fn search(stencils: &[Stencil], words: &str) -> Vec<Found> {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (index, stencil) in stencils.iter().enumerate() {
        let of_stencil = stencil.name.to_lowercase();
        for section in stencil.sections() {
            let of_section = section.title.to_lowercase();
            for piece in section.pieces {
                let inside = stencil
                    .graphic(&piece)
                    .map(|graphic| words_in(graphic))
                    .unwrap_or_default();
                let own = format!("{}\n{}\n{inside}", piece.name, piece.note).to_lowercase();
                if words.iter().all(|word| {
                    own.contains(word) || of_section.contains(word) || of_stencil.contains(word)
                }) {
                    found.push(Found {
                        stencil: index,
                        piece,
                    });
                }
            }
        }
    }
    found
}

/// The stencils that come with the program: Shapes, Flowchart, UML and
/// Network, drawn for it by the engine's commands. Made once.
pub fn standard() -> Vec<Stencil> {
    static MADE: OnceLock<Vec<Stencil>> = OnceLock::new();
    MADE.get_or_init(|| {
        vec![
            made("Shapes", &["Shapes", "Lines"], shapes),
            made("Flowchart", &["Flowchart"], flowchart),
            made("UML", &["Classes", "Use cases", "States", "Relations"], uml),
            made("Network", &["Network"], network),
        ]
    })
    .clone()
}

/// A stencil made by commands: a document with these canvases, drawn on
/// by `draw`, each canvas then made the size of what is on it.
fn made(name: &str, canvases: &[&str], draw: fn(&mut Sheets)) -> Stencil {
    let mut document = Document::new();
    document.creator = Some("Diagrand".to_owned());
    document.modifier = Some("Diagrand".to_owned());
    let mut make = Maker {
        session: crate::session::Session::new(document),
    };
    make.run(Command::RenameCanvas {
        canvas: 0,
        name: canvases[0].to_owned(),
    });
    for title in &canvases[1..] {
        make.run(Command::AddCanvas {
            name: Some((*title).to_owned()),
            like: None,
        });
    }
    let mut sheets = Sheets {
        make,
        placed: vec![0; canvases.len()],
    };
    draw(&mut sheets);
    let mut document = Document::clone(sheets.make.session.document());
    for (index, canvas) in document.canvases.iter_mut().enumerate() {
        let rows = sheets.placed[index].div_ceil(ACROSS).max(1);
        let canvas = Arc::make_mut(canvas);
        canvas.size = Some(Size::new(
            2.0 * MARGIN + ACROSS as f64 * CELL.0,
            2.0 * MARGIN + rows as f64 * CELL.1,
        ));
        canvas.set_sizing(CanvasSizing::Fixed);
    }
    // It says which form it is in, as a document made by `diagrand new`
    // does, and is read back so that it carries the key with it.
    let mut data = document.to_plist();
    if let Some(root) = data.as_dictionary_mut() {
        root.insert("FileType".into(), "flat".into());
    }
    let file = GraffleFile {
        data,
        resources: Default::default(),
        form: Form::FLAT_XML,
    };
    Stencil::of(name, STANDARD, None, file).expect("what was just written is a document")
}

/// How much room each piece of a standard stencil has on its canvas, how
/// many go across, and the room round them all.
const CELL: (f64, f64) = (160.0, 130.0);
const ACROSS: usize = 4;
const MARGIN: f64 = 20.0;

/// The canvases of a stencil being made, and how many pieces each has:
/// each piece is given the next cell of its canvas, across and then down.
struct Sheets {
    make: Maker,
    placed: Vec<usize>,
}

impl Sheets {
    /// The top left corner of a piece of a size, set in the middle of the
    /// next cell of a canvas, on whole points.
    fn next(&mut self, canvas: usize, size: (f64, f64)) -> (f64, f64) {
        let at = self.placed[canvas];
        self.placed[canvas] += 1;
        let (column, row) = (at % ACROSS, at / ACROSS);
        (
            (MARGIN + column as f64 * CELL.0 + (CELL.0 - size.0) / 2.0).round(),
            (MARGIN + row as f64 * CELL.1 + (CELL.1 - size.1) / 2.0).round(),
        )
    }

    /// A piece that is one shape.
    fn shape(
        &mut self,
        canvas: usize,
        name: &str,
        kind: &str,
        size: (f64, f64),
        words: &str,
        settings: &[(&str, &str)],
    ) -> i64 {
        let (x, y) = self.next(canvas, size);
        let id = self.part(canvas, kind, (x, y, size.0, size.1), words, settings);
        self.make.run(Command::SetName {
            canvas,
            graphic: id,
            name: Some(name.to_owned()),
        });
        id
    }

    /// A shape that is part of a piece, at a place of its own.
    fn part(
        &mut self,
        canvas: usize,
        kind: &str,
        at: (f64, f64, f64, f64),
        words: &str,
        settings: &[(&str, &str)],
    ) -> i64 {
        let id = self.make.shape(canvas, kind, at, words);
        self.make.set(canvas, &[id], settings);
        id
    }

    /// A line through points, which is a piece if it is given a name and
    /// a part of one if not.
    fn line(
        &mut self,
        canvas: usize,
        name: Option<&str>,
        points: &[(f64, f64)],
        settings: &[(&str, &str)],
    ) -> i64 {
        let id = self.make.run(Command::AddLine {
            canvas,
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            name: name.map(str::to_owned),
        })[0];
        self.make.set(canvas, &[id], settings);
        id
    }

    /// A piece that is a line across the middle of the next cell.
    fn line_piece(&mut self, canvas: usize, name: &str, settings: &[(&str, &str)]) -> i64 {
        let (x, y) = self.next(canvas, (110.0, 0.0));
        self.line(canvas, Some(name), &[(x, y), (x + 110.0, y)], settings)
    }

    /// Makes one piece of several parts.
    fn group(&mut self, canvas: usize, name: &str, parts: Vec<i64>) -> i64 {
        self.make.run(Command::Group {
            canvas,
            graphics: parts,
            name: Some(name.to_owned()),
        })[0]
    }
}

/// Shapes: the plain outlines, and a few lines.
fn shapes(sheets: &mut Sheets) {
    for (name, kind, size) in [
        ("Rectangle", "Rectangle", (110.0, 70.0)),
        ("Pill", "RoundRect", (110.0, 50.0)),
        ("Circle", "Circle", (80.0, 80.0)),
        ("Ellipse", "Circle", (120.0, 70.0)),
        ("Diamond", "Diamond", (110.0, 80.0)),
        ("Pentagon", "Pentagon", (88.0, 84.0)),
        ("Hexagon", "Hexagon", (110.0, 80.0)),
        ("Octagon", "Octagon", (84.0, 84.0)),
        ("Star", "Star", (90.0, 86.0)),
        ("Cross", "Cross", (80.0, 80.0)),
        ("Heart", "Heart", (86.0, 80.0)),
        ("Cloud", "Cloud", (120.0, 80.0)),
        ("Cylinder", "Cylinder", (80.0, 90.0)),
        ("Cube", "Cube", (86.0, 86.0)),
        ("Note", "NoteShape", (100.0, 76.0)),
        ("Arrow", "HorizontalArrow", (110.0, 56.0)),
        ("Two-Way Arrow", "DoubleHorizontalArrow", (120.0, 56.0)),
        ("Down Arrow", "VerticalArrow", (56.0, 100.0)),
        ("Speech Bubble", "Speech Bubble", (120.0, 80.0)),
        ("Thought Bubble", "Think Bubble", (120.0, 80.0)),
        ("Brackets", "HorizontalBrackets", (110.0, 70.0)),
    ] {
        sheets.shape(0, name, kind, size, "", &[]);
    }
    // A rectangle's corners are rounded by its stroke; `RoundRect` is the
    // pill. And the triangle that stands on its base is the outline turned
    // over.
    sheets.shape(
        0,
        "Rounded Rectangle",
        "Rectangle",
        (110.0, 70.0),
        "",
        &[("stroke.corner", "12")],
    );
    sheets.shape(
        0,
        "Triangle",
        "VerticalTriangle",
        (90.0, 80.0),
        "",
        &[("flip.vertical", "yes")],
    );
    sheets.line_piece(1, "Line", &[]);
    sheets.line_piece(1, "Arrow Line", &[("head", "FilledArrow")]);
    sheets.line_piece(
        1,
        "Two-Way Arrow Line",
        &[("head", "FilledArrow"), ("tail", "FilledArrow")],
    );
    sheets.line_piece(
        1,
        "Dashed Arrow Line",
        &[("head", "StickArrow"), ("stroke.dash", "1")],
    );
    sheets.line_piece(1, "Thick Line", &[("stroke.width", "4")]);
}

/// Flowchart: the boxes of a flowchart, by what each stands for.
fn flowchart(sheets: &mut Sheets) {
    sheets.shape(0, "Start or End", "RoundRect", (110.0, 44.0), "", &[]);
    for (name, kind, size) in [
        ("Process", "Rectangle", (110.0, 64.0)),
        ("Decision", "Diamond", (120.0, 80.0)),
        ("Data", "Parallelogram", (120.0, 64.0)),
        ("Document", "DocumentShape", (110.0, 70.0)),
        ("Predefined Process", "Subprocess", (110.0, 64.0)),
        ("Preparation", "Hexagon", (120.0, 64.0)),
        ("Manual Operation", "Trapazoid", (110.0, 60.0)),
        ("Display", "DisplayShape", (110.0, 64.0)),
        ("Database", "Cylinder", (80.0, 90.0)),
        ("Connector", "Circle", (40.0, 40.0)),
        ("Note", "NoteShape", (100.0, 70.0)),
    ] {
        sheets.shape(0, name, kind, size, "", &[]);
    }
    sheets.shape(
        0,
        "Off-Page Connector",
        "House",
        (50.0, 50.0),
        "",
        &[("flip.vertical", "yes")],
    );
    sheets.line_piece(0, "Flow", &[("head", "FilledArrow")]);
}

/// Words at the left of a box, at its top.
const LISTED: [(&str, &str); 2] = [("text.align", "left"), ("text.placement", "top")];

/// UML: classes, use cases, states and the lines between them.
fn uml(sheets: &mut Sheets) {
    // A class is three boxes one on another: its name, what it holds and
    // what it does.
    for (name, title) in [("Class", "Class"), ("Interface", "«interface»\nName")] {
        let height = if title.contains('\n') { 40.0 } else { 26.0 };
        let (x, y) = sheets.next(0, (140.0, height + 72.0));
        let parts = vec![
            sheets.part(0, "Rectangle", (x, y, 140.0, height), title, &[]),
            sheets.part(
                0,
                "Rectangle",
                (x, y + height, 140.0, 36.0),
                "attribute: Type",
                &LISTED,
            ),
            sheets.part(
                0,
                "Rectangle",
                (x, y + height + 36.0, 140.0, 36.0),
                "operation(): Type",
                &LISTED,
            ),
        ];
        sheets.group(0, name, parts);
    }
    // A package: a box with a tab at its top left.
    let (x, y) = sheets.next(0, (140.0, 96.0));
    let parts = vec![
        sheets.part(0, "Rectangle", (x, y, 56.0, 18.0), "", &[]),
        sheets.part(0, "Rectangle", (x, y + 18.0, 140.0, 78.0), "Package", &[]),
    ];
    sheets.group(0, "Package", parts);
    sheets.shape(0, "Note", "NoteShape", (110.0, 64.0), "Note", &[]);

    // An actor: a head, a body, arms and legs.
    let (x, y) = sheets.next(1, (40.0, 80.0));
    let middle = x + 20.0;
    let parts = vec![
        sheets.part(1, "Circle", (middle - 10.0, y, 20.0, 20.0), "", &[]),
        sheets.line(1, None, &[(middle, y + 20.0), (middle, y + 52.0)], &[]),
        sheets.line(1, None, &[(x, y + 32.0), (x + 40.0, y + 32.0)], &[]),
        sheets.line(1, None, &[(middle, y + 52.0), (x + 4.0, y + 80.0)], &[]),
        sheets.line(1, None, &[(middle, y + 52.0), (x + 36.0, y + 80.0)], &[]),
    ];
    sheets.group(1, "Actor", parts);
    sheets.shape(1, "Use Case", "Circle", (130.0, 64.0), "Use case", &[]);
    sheets.shape(
        1,
        "System",
        "Rectangle",
        (140.0, 110.0),
        "System",
        &[("text.placement", "top")],
    );

    sheets.shape(
        2,
        "Initial State",
        "Circle",
        (22.0, 22.0),
        "",
        &[("fill.color", "#000000")],
    );
    let (x, y) = sheets.next(2, (28.0, 28.0));
    let parts = vec![
        sheets.part(2, "Circle", (x, y, 28.0, 28.0), "", &[]),
        sheets.part(
            2,
            "Circle",
            (x + 6.0, y + 6.0, 16.0, 16.0),
            "",
            &[("fill.color", "#000000")],
        ),
    ];
    sheets.group(2, "Final State", parts);
    sheets.shape(
        2,
        "State",
        "Rectangle",
        (110.0, 56.0),
        "State",
        &[("stroke.corner", "12")],
    );
    sheets.shape(2, "Choice", "Diamond", (36.0, 36.0), "", &[]);

    sheets.line_piece(3, "Association", &[]);
    sheets.line_piece(3, "Directed Association", &[("head", "StickArrow")]);
    sheets.line_piece(3, "Inheritance", &[("head", "UMLInheritance")]);
    sheets.line_piece(
        3,
        "Realization",
        &[("head", "UMLInheritance"), ("stroke.dash", "1")],
    );
    sheets.line_piece(
        3,
        "Dependency",
        &[("head", "StickArrow"), ("stroke.dash", "1")],
    );
    sheets.line_piece(3, "Aggregation", &[("tail", "Diamond")]);
    sheets.line_piece(3, "Composition", &[("tail", "FilledDiamond")]);
}

/// A pale gray and a darker one, for the parts of a machine.
const PALE: (&str, &str) = ("fill.color", "#E6E6E6");
const DARK: (&str, &str) = ("fill.color", "#4D4D4D");

/// Network: the machines of a network, each a few plain shapes.
fn network(sheets: &mut Sheets) {
    // A server: a tall box with two bays and a light.
    let (x, y) = sheets.next(0, (64.0, 96.0));
    let parts = vec![
        sheets.part(
            0,
            "Rectangle",
            (x, y, 64.0, 96.0),
            "",
            &[("stroke.corner", "5")],
        ),
        sheets.part(0, "Rectangle", (x + 10.0, y + 12.0, 44.0, 8.0), "", &[PALE]),
        sheets.part(0, "Rectangle", (x + 10.0, y + 26.0, 44.0, 8.0), "", &[PALE]),
        sheets.part(0, "Circle", (x + 10.0, y + 76.0, 8.0, 8.0), "", &[DARK]),
    ];
    sheets.group(0, "Server", parts);
    sheets.shape(0, "Database", "Cylinder", (80.0, 90.0), "", &[]);
    sheets.shape(0, "Cloud", "Cloud", (130.0, 84.0), "", &[]);

    // A desktop computer: a screen on a stand.
    let (x, y) = sheets.next(0, (110.0, 92.0));
    let parts = vec![
        sheets.part(
            0,
            "Rectangle",
            (x + 49.0, y + 70.0, 12.0, 16.0),
            "",
            &[PALE],
        ),
        sheets.part(
            0,
            "Rectangle",
            (x, y, 110.0, 72.0),
            "",
            &[("stroke.corner", "5")],
        ),
        sheets.part(0, "Rectangle", (x + 8.0, y + 8.0, 94.0, 56.0), "", &[PALE]),
        sheets.part(
            0,
            "Rectangle",
            (x + 28.0, y + 86.0, 54.0, 6.0),
            "",
            &[("stroke.corner", "3")],
        ),
    ];
    sheets.group(0, "Desktop", parts);

    // A laptop: a screen over a wider, flat base.
    let (x, y) = sheets.next(0, (120.0, 76.0));
    let parts = vec![
        sheets.part(
            0,
            "Rectangle",
            (x + 12.0, y, 96.0, 66.0),
            "",
            &[("stroke.corner", "5")],
        ),
        sheets.part(0, "Rectangle", (x + 19.0, y + 7.0, 82.0, 52.0), "", &[PALE]),
        sheets.part(
            0,
            "Rectangle",
            (x, y + 66.0, 120.0, 10.0),
            "",
            &[("stroke.corner", "4")],
        ),
    ];
    sheets.group(0, "Laptop", parts);

    // A phone: a rounded slab, its screen and its button.
    let (x, y) = sheets.next(0, (48.0, 92.0));
    let parts = vec![
        sheets.part(
            0,
            "Rectangle",
            (x, y, 48.0, 92.0),
            "",
            &[("stroke.corner", "8")],
        ),
        sheets.part(0, "Rectangle", (x + 5.0, y + 10.0, 38.0, 64.0), "", &[PALE]),
        sheets.part(0, "Circle", (x + 20.0, y + 79.0, 8.0, 8.0), "", &[]),
    ];
    sheets.group(0, "Phone", parts);

    // A person: a head over shoulders.
    let (x, y) = sheets.next(0, (64.0, 80.0));
    let parts = vec![
        sheets.part(
            0,
            "Rectangle",
            (x, y + 38.0, 64.0, 42.0),
            "",
            &[("stroke.corner", "20")],
        ),
        sheets.part(0, "Circle", (x + 16.0, y, 32.0, 32.0), "", &[]),
    ];
    sheets.group(0, "User", parts);

    // A switch: a low box with a row of sockets.
    let (x, y) = sheets.next(0, (120.0, 36.0));
    let mut parts = vec![sheets.part(
        0,
        "Rectangle",
        (x, y, 120.0, 36.0),
        "",
        &[("stroke.corner", "5")],
    )];
    for socket in 0..6 {
        parts.push(sheets.part(
            0,
            "Rectangle",
            (x + 11.0 + 17.0 * f64::from(socket), y + 13.0, 12.0, 10.0),
            "",
            &[PALE],
        ));
    }
    sheets.group(0, "Switch", parts);
    sheets.line_piece(0, "Connection", &[]);
    sheets.line_piece(0, "Wireless Connection", &[("stroke.dash", "1")]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    #[test]
    fn the_standard_stencils_are_made_and_every_piece_has_a_name_of_its_own() {
        let stencils = standard();
        let names: Vec<&str> = stencils
            .iter()
            .map(|stencil| stencil.name.as_str())
            .collect();
        assert_eq!(names, ["Shapes", "Flowchart", "UML", "Network"]);
        for stencil in &stencils {
            assert_eq!(stencil.category, STANDARD);
            assert!(stencil.path.is_none());
            let sections = stencil.sections();
            assert_eq!(sections.len(), stencil.document.canvases.len());
            let pieces = stencil.pieces();
            assert!(pieces.len() >= 9, "{}: {}", stencil.name, pieces.len());
            for piece in &pieces {
                // A name finds its piece, so no two in a stencil share one.
                assert_eq!(
                    stencil.piece(&piece.name.to_uppercase()).as_ref(),
                    Some(piece),
                    "{} in {}",
                    piece.name,
                    stencil.name
                );
                assert!(piece.size.width > 0.0, "{}", piece.name);
            }
            // Nothing is left over a canvas's edge, or on another piece.
            for canvas in &stencil.document.canvases {
                let size = canvas.size.expect("a page");
                let boxes: Vec<_> = canvas.graphics().filter_map(|g| g.bounds()).collect();
                for (at, one) in boxes.iter().enumerate() {
                    assert!(one.x >= 0.0 && one.y >= 0.0, "{}", stencil.name);
                    assert!(one.x + one.width <= size.width, "{}", stencil.name);
                    assert!(one.y + one.height <= size.height, "{}", stencil.name);
                    for other in &boxes[at + 1..] {
                        let apart = one.x + one.width <= other.x
                            || other.x + other.width <= one.x
                            || one.y + one.height <= other.y
                            || other.y + other.height <= one.y;
                        assert!(apart, "{}: {one:?} and {other:?}", stencil.name);
                    }
                }
            }
        }
        assert_eq!(stencils[2].sections()[1].title, "Use cases");
    }

    #[test]
    fn a_piece_is_put_where_it_is_asked_for_with_new_ids_and_no_name() {
        let stencils = standard();
        let uml = &stencils[2];
        let class = uml.piece("class").expect("UML has a class");
        let mut session = Session::new(Document::new());
        let report = session
            .apply(&uml.place(&class, 0, Point::new(300.0, 200.0)).unwrap())
            .unwrap();
        let made: Vec<i64> = report
            .changes
            .iter()
            .filter(|change| change.property == "created")
            .filter_map(|change| change.graphic)
            .collect();
        assert_eq!(made.len(), 1, "a group is one thing");
        let canvas = &session.document().canvases[0];
        let group = canvas.find(made[0]).unwrap();
        assert_eq!(group.name, None);
        let bounds = group.bounds().unwrap();
        assert_eq!((bounds.x, bounds.y), (300.0, 200.0));
        assert_eq!((bounds.width, bounds.height), (140.0, 98.0));
        // By its middle, and a second time: the IDs do not collide.
        let report = session
            .apply(
                &uml.place_centered(&class, 0, Point::new(100.0, 100.0))
                    .unwrap(),
            )
            .unwrap();
        let second = report.changes[0].graphic.unwrap();
        assert_ne!(second, made[0]);
        let bounds = session.document().canvases[0]
            .find(second)
            .unwrap()
            .bounds()
            .unwrap();
        assert_eq!((bounds.x, bounds.y), (30.0, 51.0));
        // One undo takes a piece away whole.
        assert_eq!(session.document().canvases[0].graphics().count(), 2);
        session.undo();
        assert_eq!(session.document().canvases[0].graphics().count(), 1);
    }

    #[test]
    fn what_is_on_a_layer_that_does_not_print_is_no_piece() {
        use crate::session::{LayerSetting, Session};
        // A stencil as OmniGraffle's are made: its pieces on one layer,
        // and a heading on a layer in front that does not print.
        let mut session = Session::new(Document::clone(&standard()[1].document));
        let pieces = standard()[1].pieces();
        session
            .apply(&Command::AddLayer {
                canvas: 0,
                name: Some("Annotations".to_owned()),
            })
            .unwrap();
        session
            .apply(&Command::AddShape {
                canvas: 0,
                shape: "Rectangle".to_owned(),
                bounds: diagrand_model::Rect::new(0.0, 0.0, 200.0, 20.0),
                name: Some("Heading".to_owned()),
                text: Some("Flowchart".to_owned()),
            })
            .unwrap();
        let as_stencil = |session: &Session| Stencil {
            document: session.document().clone(),
            ..standard().remove(1)
        };
        // While its layer prints, the heading is a piece like any other.
        assert!(as_stencil(&session).piece("Heading").is_some());
        session
            .apply(&Command::SetLayer {
                canvas: 0,
                layer: 0,
                to: LayerSetting::Prints(false),
            })
            .unwrap();
        let read = as_stencil(&session);
        assert_eq!(read.piece("Heading"), None);
        assert_eq!(read.pieces(), pieces);
        assert!(search(&[read], "heading").is_empty());
    }

    /// OmniGraffle's own stencils, read where it is installed: every one
    /// is read, has pieces, and offers nothing from a layer that does not
    /// print. Nothing of them is kept here; where OmniGraffle is not
    /// installed this holds nothing.
    #[test]
    fn omnigraffles_own_stencils_are_read_and_their_annotations_are_no_pieces() {
        let stencils: Vec<PathBuf> = diagrand_corpus::installed_documents()
            .into_iter()
            .filter(|path| is_stencil(path))
            .collect();
        for path in &stencils {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let read = read(path, LOOSE).unwrap_or_else(|why| panic!("{name}: {why}"));
            let pieces = read.pieces();
            for piece in &pieces {
                let canvas = &read.document.canvases[piece.canvas];
                let layer = canvas
                    .layers
                    .iter()
                    .find(|layer| layer.graphics.iter().any(|top| top.id == piece.id))
                    .unwrap_or_else(|| panic!("{name}: #{} is on no layer", piece.id));
                assert!(layer.prints, "{name}: #{} is on {:?}", piece.id, layer.name);
                assert!(read.clip(piece).is_ok(), "{name}: #{}", piece.id);
            }
            // Fewer pieces than objects, wherever something does not print.
            let on_top: usize = read
                .document
                .canvases
                .iter()
                .map(|canvas| {
                    canvas
                        .graphics()
                        .filter(|graphic| {
                            graphic.bounds().is_some()
                                && !graphic
                                    .as_shape()
                                    .is_some_and(|shape| shape.label_of.is_some())
                        })
                        .count()
                })
                .sum();
            let annotated = read
                .document
                .canvases
                .iter()
                .flat_map(|canvas| &canvas.layers)
                .any(|layer| !layer.prints && !layer.graphics.is_empty());
            assert_eq!(annotated, pieces.len() < on_top, "{name}");
        }
    }

    #[test]
    fn a_piece_with_a_picture_brings_the_picture_with_it() {
        // The example document has a photograph in a heart: read as a
        // stencil, the heart is a piece.
        let example = crate::example::showcase();
        let photograph = example.resources["image1.jpg"].clone();
        let stencil = Stencil::of("Example", LOOSE, None, example).unwrap();
        let heart = stencil
            .pieces()
            .into_iter()
            .find(|piece| {
                stencil
                    .graphic(piece)
                    .and_then(|graphic| graphic.as_shape())
                    .is_some_and(|shape| shape.image.is_some())
            })
            .expect("a shape with a picture");
        let pictured = |session: &Session| -> Vec<Option<i64>> {
            session.document().canvases[0]
                .graphics()
                .map(|graphic| graphic.as_shape().and_then(|shape| shape.image))
                .collect()
        };

        // Into a document with no pictures: it gains the one, as its
        // first, and the shape names it.
        let mut session = Session::new(Document::new());
        let place = |at: f64| stencil.place(&heart, 0, Point::new(at, 20.0)).unwrap();
        session.apply(&place(20.0)).unwrap();
        assert_eq!(session.document().images, ["image1.jpg"]);
        assert_eq!(*session.document().added_images["image1.jpg"], photograph);
        assert_eq!(pictured(&session), [Some(1)]);
        // Placed again, the picture is there already and is not doubled.
        session.apply(&place(300.0)).unwrap();
        assert_eq!(session.document().images, ["image1.jpg"]);
        assert_eq!(pictured(&session), [Some(1), Some(1)]);
        // Undone, the picture goes with the piece.
        session.undo();
        session.undo();
        assert!(session.document().images.is_empty());
        assert!(session.document().added_images.is_empty());

        // Into a document that has a picture of that number already, of
        // its own: the piece's is another, and nothing is mixed up.
        let mut other = Document::new();
        other.add_image("png", Arc::new(vec![1, 2, 3]));
        let mut session = Session::new(other);
        session.apply(&place(20.0)).unwrap();
        assert_eq!(session.document().images, ["image1.png", "image2.jpg"]);
        assert_eq!(pictured(&session), [Some(2)]);
        // Written, the picture is among the document's files.
        let flat = GraffleFile {
            data: Document::new().to_plist(),
            resources: Default::default(),
            form: Form::FLAT_XML,
        };
        let written = crate::save::file_for(&flat, session.document());
        assert_eq!(written.resources["image2.jpg"], photograph);
        assert_eq!(
            written.form.container,
            diagrand_format::graffle::Container::Zip
        );
    }

    #[test]
    fn pieces_are_added_to_a_new_stencil_and_to_one_that_is_there() {
        let scratch = std::env::temp_dir().join(format!("diagrand-pieces-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let folder = scratch.join("stencils");
        // What is selected in a document: the heart with its photograph,
        // given a name, and one more shape of the example's first canvas.
        let example = crate::example::showcase();
        let files = example.resources.clone();
        let mut session = Session::new(Document::from_plist(&example.data).unwrap().document);
        let heart = session.document().canvases[0]
            .graphics()
            .find(|graphic| {
                graphic
                    .as_shape()
                    .is_some_and(|shape| shape.image.is_some())
            })
            .unwrap()
            .id;
        session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: heart,
                name: Some("Earth".to_owned()),
            })
            .unwrap();
        let other = session.document().canvases[0]
            .graphics()
            .find(|graphic| graphic.id != heart && graphic.as_shape().is_some())
            .unwrap()
            .id;
        let taken = |ids: &[i64]| {
            let clip = Clip::clone(&session.copy(0, ids).unwrap());
            Arc::new(
                clip.with_image_files(&files, &session.document().added_images)
                    .keeping_names(),
            )
        };

        // A new stencil: its folder is made, and the piece is in it with
        // its name and its picture.
        let path = new_path(&folder, "  Planets ").unwrap();
        assert_eq!(path, folder.join("Planets.gstencil"));
        assert_eq!(add_pieces(&path, taken(&[heart])), Ok(1));
        let made = read(&path, LOOSE).unwrap();
        let pieces = made.pieces();
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].name, "Earth");
        assert_eq!(made.file.resources["image1.jpg"], files["image1.jpg"]);
        // And comes out of it again, picture and all.
        let mut target = Session::new(Document::new());
        target
            .apply(&made.place(&pieces[0], 0, Point::new(0.0, 0.0)).unwrap())
            .unwrap();
        assert_eq!(target.document().images, ["image1.jpg"]);

        // Added to again: the new pieces go below what is there.
        assert_eq!(add_pieces(&path, taken(&[heart, other])), Ok(2));
        let again = read(&path, LOOSE).unwrap();
        let pieces = again.pieces();
        assert_eq!(pieces.len(), 3);
        let first = again.graphic(&pieces[0]).unwrap().bounds().unwrap();
        for piece in &pieces[1..] {
            let bounds = again.graphic(piece).unwrap().bounds().unwrap();
            assert!(bounds.y >= first.y + first.height + BELOW, "{bounds:?}");
        }
        assert!(new_path(&folder, "Planets").is_err(), "it is there already");

        // Added to a stencil as OmniGraffle's are, whose layer in hand
        // does not print and whose page has a set size: the pieces go on
        // the layer that prints, and the page is made to hold them.
        let mut like_theirs = Session::new(Document::clone(&standard()[1].document));
        like_theirs
            .apply(&Command::AddLayer {
                canvas: 0,
                name: Some("Annotations".to_owned()),
            })
            .unwrap();
        like_theirs
            .apply(&Command::SetLayer {
                canvas: 0,
                layer: 0,
                to: crate::session::LayerSetting::Prints(false),
            })
            .unwrap();
        let before = like_theirs.document().canvases[0].size.unwrap();
        let (with, added) = with_pieces(like_theirs.document(), taken(&[heart])).unwrap();
        assert_eq!(added, 1);
        assert!(with.canvases[0].layers[0].graphics.is_empty());
        assert_eq!(
            with.canvases[0].layers[1].graphics.len(),
            standard()[1].pieces().len() + 1
        );
        assert!(with.canvases[0].size.unwrap().height > before.height);

        // Names that are no names, and nothing to add.
        for bad in ["", "  ", ".hidden", "a/b", "a:b"] {
            assert!(new_path(&folder, bad).is_err(), "{bad:?}");
        }
        assert!(add_pieces(&folder.join("Empty.gstencil"), taken(&[])).is_err());
        assert!(!folder.join("Empty.gstencil").exists());
        std::fs::remove_dir_all(&scratch).unwrap();
    }

    #[test]
    fn a_stencil_is_duplicated_among_a_persons_own_and_deleted_only_from_there() {
        let scratch = std::env::temp_dir().join(format!("diagrand-dup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let folder = scratch.join("stencils");
        // One that comes with the program: its copy is at the top of the
        // folder, which is made; a second copy has another name.
        let uml = standard().remove(2);
        let copy = duplicate(&uml, &folder).unwrap();
        assert_eq!(copy, folder.join("UML copy.gstencil"));
        assert_eq!(
            duplicate(&uml, &folder).unwrap(),
            folder.join("UML copy 2.gstencil")
        );
        let read_back = read(&copy, LOOSE).unwrap();
        assert_eq!(read_back.pieces(), uml.pieces());
        // One of a person's own, in a category: its copy is beside it.
        std::fs::create_dir_all(folder.join("Mine")).unwrap();
        let own = folder.join("Mine/Boxes.gstencil");
        diagrand_format::graffle::write_graffle_file(&uml.file, &own).unwrap();
        let own = read(&own, "Mine").unwrap();
        assert_eq!(
            duplicate(&own, &folder).unwrap(),
            folder.join("Mine/Boxes copy.gstencil")
        );
        assert_eq!(in_folder(&folder).0.len(), 4);

        // An empty one is made there, and another beside it; each is a
        // stencil with no pieces yet, which pieces can be added to.
        let empty = create_empty(&folder).unwrap();
        assert_eq!(empty, folder.join("New Stencil.gstencil"));
        assert_eq!(
            create_empty(&folder).unwrap(),
            folder.join("New Stencil 2.gstencil")
        );
        let read_empty = read(&empty, LOOSE).unwrap();
        assert!(read_empty.pieces().is_empty());
        assert_eq!(read_empty.sections().len(), 1);
        assert_eq!(delete(&empty, &folder), Ok(()));
        assert_eq!(
            delete(&folder.join("New Stencil 2.gstencil"), &folder),
            Ok(())
        );

        // Deleted: only a stencil, and only from inside the folder.
        let outside = scratch.join("Elsewhere.gstencil");
        diagrand_format::graffle::write_graffle_file(&uml.file, &outside).unwrap();
        assert!(delete(&outside, &folder).is_err());
        assert!(outside.exists());
        let not = folder.join("notes.txt");
        std::fs::write(&not, b"mine").unwrap();
        assert!(delete(&not, &folder).is_err());
        assert!(delete(&folder, &folder).is_err());
        assert!(delete(&folder.join("../stencils/Mine"), &folder).is_err());
        assert!(delete(&folder.join("Nowhere.gstencil"), &folder).is_err());
        assert_eq!(delete(&copy, &folder), Ok(()));
        assert!(!copy.exists());
        assert_eq!(
            delete(&folder.join("Mine/Boxes copy.gstencil"), &folder),
            Ok(())
        );
        assert_eq!(in_folder(&folder).0.len(), 2);
        assert!(not.exists());
        std::fs::remove_dir_all(&scratch).unwrap();
    }

    /// The IDs a command made.
    fn made(session: &mut Session, command: Command) -> Vec<i64> {
        session
            .apply(&command)
            .unwrap()
            .changes
            .iter()
            .filter(|change| change.property == "created")
            .filter_map(|change| change.graphic)
            .collect()
    }

    fn boxed(session: &mut Session, at: (f64, f64), words: Option<&str>, name: &str) -> i64 {
        made(
            session,
            Command::AddShape {
                canvas: 0,
                shape: "Rectangle".to_owned(),
                bounds: diagrand_model::Rect::new(at.0, at.1, 100.0, 60.0),
                name: Some(name.to_owned()),
                text: words.map(str::to_owned),
            },
        )[0]
    }

    fn joined(session: &mut Session, tail: i64, head: i64, head_magnet: Option<i64>) -> i64 {
        made(
            session,
            Command::Connect {
                canvas: 0,
                tail,
                head,
                label: None,
                tail_magnet: None,
                head_magnet,
            },
        )[0]
    }

    #[test]
    fn a_piece_takes_a_shapes_place_and_keeps_its_words_its_name_and_its_lines() {
        let stencils = standard();
        let mut session = Session::new(Document::new());
        let from = boxed(&mut session, (100.0, 300.0), None, "from");
        let check = boxed(&mut session, (100.0, 100.0), Some("Valid?"), "check");
        // The line arrives on a magnet of the old shape, its third.
        session
            .apply(&Command::Set {
                canvas: 0,
                graphics: vec![check],
                property: "magnets".to_owned(),
                value: crate::properties::find("magnets")
                    .unwrap()
                    .parse("compass")
                    .unwrap(),
            })
            .unwrap();
        let line = joined(&mut session, from, check, Some(3));
        let order: Vec<i64> = session.document().canvases[0]
            .graphics()
            .map(|g| g.id)
            .collect();

        // A decision of the flowchart in its place: the diamond, as large
        // as the box was (100 by 60, so 6000 square points) and in its
        // own proportions (3 to 2), about the box's middle; the same
        // thing still.
        let decision = stencils[1].piece("Decision").unwrap();
        let clip = stencils[1].clip(&decision).unwrap();
        let report = session.apply(&replace_with(clip, 0, check)).unwrap();
        let said: Vec<(&str, Option<i64>)> = report
            .changes
            .iter()
            .take(2)
            .map(|change| (change.property, change.graphic))
            .collect();
        assert_eq!(said, [("removed", Some(check)), ("created", Some(check))]);
        let canvas = &session.document().canvases[0];
        let now = canvas.find(check).unwrap();
        let shape = now.as_shape().unwrap();
        assert_eq!(shape.shape, "Diamond");
        assert_eq!(now.name.as_deref(), Some("check"));
        let bounds = now.bounds().unwrap();
        assert_eq!((bounds.width, bounds.height), (95.0, 63.0));
        assert_eq!(bounds.center(), Point::new(150.0, 130.0));
        assert!((bounds.width * bounds.height - 6000.0).abs() < 0.01 * 6000.0);
        assert_eq!(
            diagrand_text::rtf::plain_text(shape.text.rtf.as_deref().unwrap()).trim(),
            "Valid?"
        );
        // In the same place among the others, and the line still on it:
        // as a whole now, the diamond having no third magnet.
        let after: Vec<i64> = canvas.graphics().map(|g| g.id).collect();
        assert_eq!(after, order);
        let head = canvas
            .find(line)
            .unwrap()
            .as_line()
            .unwrap()
            .head
            .clone()
            .unwrap();
        assert_eq!((head.target, head.magnet), (check, None));
        // One step to undo.
        session.undo();
        let back = session.document().canvases[0].find(check).unwrap();
        assert_eq!(back.as_shape().unwrap().shape, "Rectangle");

        // Turned, the old one gives its turn to the new: words set
        // sideways stay sideways.
        session
            .apply(&Command::Set {
                canvas: 0,
                graphics: vec![check],
                property: "rotation".to_owned(),
                value: crate::properties::find("rotation")
                    .unwrap()
                    .parse("90")
                    .unwrap(),
            })
            .unwrap();
        session
            .apply(&replace_with(
                stencils[1].clip(&decision).unwrap(),
                0,
                check,
            ))
            .unwrap();
        let turned = session.document().canvases[0].find(check).unwrap();
        assert_eq!(turned.rotation, 90.0);
        assert_eq!(turned.as_shape().unwrap().shape, "Diamond");
        session.undo();
        session.undo();

        // At the size it has in its stencil, where that is asked for:
        // its middle where the box's was.
        session
            .apply(&Command::Replace {
                canvas: 0,
                graphic: check,
                clip: stencils[1].clip(&decision).unwrap(),
                own_size: true,
            })
            .unwrap();
        let bounds = session.document().canvases[0]
            .find(check)
            .unwrap()
            .bounds()
            .unwrap();
        assert_eq!(
            (bounds.x, bounds.y, bounds.width, bounds.height),
            (90.0, 90.0, 120.0, 80.0)
        );
        session.undo();

        // A piece that is a group takes its place too, as large as the
        // box was and in its own proportions (140 to 98); the words have
        // nowhere to go, and the line is on the group.
        let class = stencils[2].piece("Class").unwrap();
        session
            .apply(&replace_with(stencils[2].clip(&class).unwrap(), 0, check))
            .unwrap();
        let canvas = &session.document().canvases[0];
        let group = canvas.find(check).unwrap();
        assert_eq!(group.members().len(), 3);
        assert_eq!(group.name.as_deref(), Some("check"));
        let fitted = group.bounds().unwrap();
        assert!(
            (fitted.center().x - 150.0).abs() < 1e-9 && (fitted.center().y - 130.0).abs() < 1e-9
        );
        assert!(
            (fitted.width * fitted.height - 6000.0).abs() < 0.02 * 6000.0,
            "{fitted:?}"
        );
        assert!(
            (fitted.width / fitted.height - 140.0 / 98.0).abs() < 0.02,
            "{fitted:?}"
        );
        let mut ids = Vec::new();
        canvas.walk(|graphic, _| ids.push(graphic.id));
        let walked = ids.len();
        ids.sort_unstable();
        ids.dedup();
        // One shape, a group of three and a line, and no ID twice.
        assert_eq!((walked, ids.len()), (6, 6));
        assert_eq!(
            canvas
                .find(line)
                .unwrap()
                .as_line()
                .unwrap()
                .head
                .as_ref()
                .unwrap()
                .target,
            check
        );

        // And a group's place is taken: a line that was on something in
        // it is on what took its place.
        let inner = group.members()[0].id;
        let to_inner = joined(&mut session, from, inner, None);
        session
            .apply(&replace_with(
                stencils[1].clip(&decision).unwrap(),
                0,
                check,
            ))
            .unwrap();
        let canvas = &session.document().canvases[0];
        assert!(canvas.find(inner).is_none());
        assert_eq!(
            canvas
                .find(to_inner)
                .unwrap()
                .as_line()
                .unwrap()
                .head
                .as_ref()
                .unwrap()
                .target,
            check
        );
        // The decision has no words of its own, and the group had none to
        // give it.
        assert!(canvas.find(check).unwrap().as_shape().is_some());

        // What cannot be: a line's place taken, or a line taking one.
        let flow = stencils[1].piece("Flow").unwrap();
        assert!(
            session
                .apply(&replace_with(stencils[1].clip(&flow).unwrap(), 0, check))
                .is_err()
        );
        assert!(
            session
                .apply(&replace_with(stencils[1].clip(&decision).unwrap(), 0, line))
                .is_err()
        );
        assert!(
            session
                .apply(&replace_with(stencils[1].clip(&decision).unwrap(), 0, 9999))
                .is_err()
        );
    }

    #[test]
    fn a_piece_that_takes_a_pictured_shapes_place_holds_its_picture() {
        // The example document's heart with a photograph in it, put down
        // and its picture tiled and faded.
        let example = crate::example::showcase();
        let stencil = Stencil::of("Example", LOOSE, None, example).unwrap();
        let heart = stencil
            .pieces()
            .into_iter()
            .find(|piece| {
                stencil
                    .graphic(piece)
                    .and_then(|graphic| graphic.as_shape())
                    .is_some_and(|shape| shape.image.is_some())
            })
            .expect("a shape with a picture");
        let mut session = Session::new(Document::new());
        let placed = made(
            &mut session,
            stencil.place(&heart, 0, Point::new(20.0, 20.0)).unwrap(),
        )[0];
        for (property, value) in [("image.sizing", "tiled"), ("image.opacity", "0.5")] {
            session
                .apply(&Command::Set {
                    canvas: 0,
                    graphics: vec![placed],
                    property: property.to_owned(),
                    value: crate::properties::find(property)
                        .unwrap()
                        .parse(value)
                        .unwrap(),
                })
                .unwrap();
        }
        let plain = boxed(&mut session, (300.0, 20.0), None, "plain");

        // A diamond in its place has the photograph, tiled and faded as
        // it was, and the document has the one picture still.
        let stencils = standard();
        let decision = stencils[1].piece("Decision").unwrap();
        session
            .apply(&replace_with(
                stencils[1].clip(&decision).unwrap(),
                0,
                placed,
            ))
            .unwrap();
        let shape = |session: &Session, id: i64| {
            session.document().canvases[0]
                .find(id)
                .unwrap()
                .as_shape()
                .unwrap()
                .clone()
        };
        let now = shape(&session, placed);
        assert_eq!(now.shape, "Diamond");
        assert_eq!(now.image, Some(1));
        assert_eq!(now.image_sizing, diagrand_model::ImageSizing::Tiled);
        assert_eq!(now.image_opacity, 0.5);
        assert_eq!(session.document().images, ["image1.jpg"]);

        // A shape with no picture gains none from a piece that has none,
        // and takes the piece's where the piece has one.
        session
            .apply(&replace_with(
                stencils[1].clip(&decision).unwrap(),
                0,
                plain,
            ))
            .unwrap();
        assert_eq!(shape(&session, plain).image, None);
        session
            .apply(&replace_with(stencil.clip(&heart).unwrap(), 0, plain))
            .unwrap();
        let now = shape(&session, plain);
        assert_eq!(now.image, Some(1));
        assert_eq!(now.image_sizing, diagrand_model::ImageSizing::Stretched);
        assert_eq!(session.document().images, ["image1.jpg"]);
    }

    #[test]
    fn a_piece_goes_into_a_line_which_becomes_two_alike() {
        let stencils = standard();
        let mut session = Session::new(Document::new());
        let from = boxed(&mut session, (100.0, 100.0), Some("A"), "a");
        let to = boxed(&mut session, (700.0, 100.0), Some("B"), "b");
        session
            .apply(&Command::Set {
                canvas: 0,
                graphics: vec![to],
                property: "magnets".to_owned(),
                value: crate::properties::find("magnets")
                    .unwrap()
                    .parse("compass")
                    .unwrap(),
            })
            .unwrap();
        // A line from A to a magnet of B, level, through three points, with
        // a label a quarter of the way along and one near its head.
        let line = joined(&mut session, from, to, Some(4));
        let through = [(300.0, 130.0), (450.0, 130.0), (600.0, 130.0)];
        session
            .apply(&Command::SetLineVia {
                canvas: 0,
                line,
                via: through.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            })
            .unwrap();
        let mut label = |position: f64, words: &str| {
            made(
                &mut session,
                Command::AddLabel {
                    canvas: 0,
                    line,
                    position,
                    size: None,
                    text: diagrand_text::attributed::AttributedText::plain(words),
                },
            )[0]
        };
        let (near, far) = (label(0.25, "leaves"), label(0.9, "arrives"));
        let center = |session: &Session, id: i64| {
            session.document().canvases[0]
                .find(id)
                .unwrap()
                .bounds()
                .unwrap()
                .center()
        };
        let (near_was, far_was) = (center(&session, near), center(&session, far));
        let before = session.document().canvases[0].find(line).unwrap().clone();

        // A decision put down on its middle point: 120 by 80 about
        // (450,130), so over that point and neither of the others.
        let decision = stencils[1].piece("Decision").unwrap();
        let insert = |at: Option<Point>, line: i64| Command::Insert {
            canvas: 0,
            line,
            clip: stencils[1].clip(&decision).unwrap(),
            at,
        };
        let report = session
            .apply(&insert(Some(Point::new(450.0, 130.0)), line))
            .unwrap();
        let created: Vec<i64> = report
            .changes
            .iter()
            .filter(|change| change.property == "created")
            .filter_map(|change| change.graphic)
            .collect();
        let [piece, onward] = created[..] else {
            panic!("a piece and a line: {created:?}");
        };
        let canvas = &session.document().canvases[0];
        let put = canvas.find(piece).unwrap();
        assert_eq!(put.as_shape().unwrap().shape, "Diamond");
        let room = put.bounds().unwrap();
        assert_eq!(
            (room.x, room.y, room.width, room.height),
            (390.0, 90.0, 120.0, 80.0)
        );

        // The line ends on the piece; the copy runs on from it to B, on
        // the magnet the line was on; and they look alike.
        let (first, second) = (canvas.find(line).unwrap(), canvas.find(onward).unwrap());
        let ends = |graphic: &Graphic| {
            let line = graphic.as_line().unwrap();
            let end = |end: &Option<diagrand_model::Connection>| {
                end.as_ref().map(|end| (end.target, end.magnet))
            };
            (end(&line.tail), end(&line.head))
        };
        assert_eq!(
            ends(first),
            (Some((from, None)), Some((piece, None))),
            "the line"
        );
        assert_eq!(
            ends(second),
            (Some((piece, None)), Some((to, Some(4)))),
            "the copy"
        );
        assert_eq!(first.style, before.style);
        assert_eq!(second.style, before.style);
        assert_eq!(first.name, before.name);
        assert_eq!(second.name, None);
        // The point before the piece stays with the line, the point after
        // goes to the copy, and the one under the piece is gone.
        let passes = |graphic: &Graphic| -> Vec<(f64, f64)> {
            let points = &graphic.as_line().unwrap().points;
            points[1..points.len() - 1]
                .iter()
                .map(|point| (point.x, point.y))
                .collect()
        };
        assert_eq!(passes(first), [(300.0, 130.0)]);
        assert_eq!(passes(second), [(600.0, 130.0)]);
        // The copy is next in front of the line, where the line is.
        let order: Vec<i64> = canvas.graphics().map(|graphic| graphic.id).collect();
        let place = order.iter().position(|&id| id == line).unwrap();
        assert_eq!(order[place + 1], onward);
        // Each label is with the half it was on, as far along that half
        // as it was along the line: a quarter of the way, and nine tenths.
        let on = |id: i64| {
            let shape = canvas.find(id).unwrap().as_shape().unwrap();
            let attached = shape.label_of.as_ref().unwrap();
            (attached.line, attached.position)
        };
        assert_eq!((on(near), on(far)), ((line, 0.25), (onward, 0.9)));
        // So neither is under the piece: each has moved along with its
        // half, the first toward A and the second toward B.
        let (near_now, far_now) = (center(&session, near), center(&session, far));
        assert!(near_now.x < near_was.x && far_now.x > far_was.x);
        for now in [near_now, far_now] {
            assert!(now.x < room.x || now.x > room.x + room.width, "{now:?}");
        }
        // One step: undone, the line is as it was and the rest is gone.
        session.undo();
        let canvas = &session.document().canvases[0];
        assert_eq!(*canvas.find(line).unwrap(), before);
        assert!(canvas.find(piece).is_none() && canvas.find(onward).is_none());

        // With no place given it goes at the middle of the line, and a
        // label there goes to the first half, at the middle of that.
        session
            .apply(&Command::SetLineVia {
                canvas: 0,
                line,
                via: Vec::new(),
            })
            .unwrap();
        let middle = label_at_the_middle(&mut session, line);
        let report = session.apply(&insert(None, line)).unwrap();
        let piece = report
            .changes
            .iter()
            .find(|change| change.property == "created")
            .and_then(|change| change.graphic)
            .unwrap();
        let canvas = &session.document().canvases[0];
        let at = canvas.find(piece).unwrap().bounds().unwrap().center();
        assert!(
            (at.x - 450.0).abs() < 1.0 && (at.y - 130.0).abs() < 1.0,
            "{at:?}"
        );
        let attached = canvas.find(middle).unwrap().as_shape().unwrap();
        let attached = attached.label_of.as_ref().unwrap();
        assert_eq!((attached.line, attached.position), (line, 0.5));
        session.undo();

        // What cannot be says so, and changes nothing.
        let flow = stencils[1].piece("Flow").unwrap();
        for (command, says) in [
            (insert(None, from), "is not a line"),
            (
                Command::Insert {
                    canvas: 0,
                    line,
                    clip: stencils[1].clip(&flow).unwrap(),
                    at: None,
                },
                "a line does not go into a line",
            ),
            (insert(None, 9999), "9999"),
        ] {
            let error = session.apply(&command).unwrap_err().to_string();
            assert!(error.contains(says), "{error}");
        }
    }

    fn label_at_the_middle(session: &mut Session, line: i64) -> i64 {
        made(
            session,
            Command::AddLabel {
                canvas: 0,
                line,
                position: 0.5,
                size: None,
                text: diagrand_text::attributed::AttributedText::plain("midway"),
            },
        )[0]
    }

    /// With the machine's fonts, so only what holds for any font is held:
    /// words that do not fit make the shape larger about its middle, and
    /// words that fit leave it alone.
    #[test]
    fn a_shape_is_grown_about_its_middle_for_words_that_do_not_fit() {
        let stencils = standard();
        let mut session = Session::new(Document::new());
        let long =
            "A sentence far too long to be held by a diamond of this size, whatever the font";
        let wordy = boxed(&mut session, (100.0, 100.0), Some(long), "wordy");
        let brief = boxed(&mut session, (400.0, 100.0), Some("Ok"), "brief");
        let decision = stencils[1].piece("Decision").unwrap();
        for id in [wordy, brief] {
            session
                .apply(&replace_with(stencils[1].clip(&decision).unwrap(), 0, id))
                .unwrap();
        }
        let mut fonts = diagrand_text::layout::Fonts::system();
        let canvas = &session.document().canvases[0];
        // Both are as large as the boxes were, in the diamond's shape.
        let frame = canvas.find(wordy).unwrap().bounds().unwrap();
        assert_eq!((frame.width, frame.height), (95.0, 63.0));
        let grown = crate::check::fitting_words(canvas, wordy, &mut fonts)
            .expect("the sentence does not fit in a diamond 100 by 60");
        assert_eq!(grown.center(), frame.center());
        assert!(grown.width > frame.width && grown.height > frame.height);
        assert_eq!(grown.width.fract(), 0.0);
        // Grown in its own proportions, to the whole point.
        assert!(
            (grown.width / grown.height - frame.width / frame.height).abs() < 0.03,
            "{grown:?}"
        );
        assert_eq!(crate::check::fitting_words(canvas, brief, &mut fonts), None);
        // Given those bounds, it wants no more; and that is folded into
        // the step before it, so that one undo takes both back.
        let steps = |session: &mut Session| {
            let mut count = 0;
            while session.undo() {
                count += 1;
            }
            for _ in 0..count {
                session.redo();
            }
            count
        };
        let before = steps(&mut session);
        session
            .amend(&Command::SetBounds {
                canvas: 0,
                graphic: wordy,
                bounds: grown,
            })
            .unwrap();
        assert_eq!(steps(&mut session), before);
        let canvas = &session.document().canvases[0];
        assert_eq!(canvas.find(wordy).unwrap().bounds(), Some(grown));
        assert_eq!(crate::check::fitting_words(canvas, wordy, &mut fonts), None);
        // No shape, or none there: nothing to say.
        assert_eq!(crate::check::fitting_words(canvas, 9999, &mut fonts), None);
    }

    #[test]
    fn two_things_exchange_places_and_each_takes_the_others_lines() {
        // A flow of four, level: start, one, two, end, each joined to the
        // next; the line into `two` arrives on a magnet of its own.
        let mut session = Session::new(Document::new());
        let start = boxed(&mut session, (0.0, 100.0), Some("Start"), "start");
        let one = boxed(&mut session, (200.0, 100.0), Some("One"), "one");
        let two = boxed(&mut session, (400.0, 100.0), Some("Two"), "two");
        let end = boxed(&mut session, (600.0, 100.0), Some("End"), "end");
        session
            .apply(&Command::Set {
                canvas: 0,
                graphics: vec![two],
                property: "magnets".to_owned(),
                value: crate::properties::find("magnets")
                    .unwrap()
                    .parse("compass")
                    .unwrap(),
            })
            .unwrap();
        let into_one = joined(&mut session, start, one, None);
        let between = joined(&mut session, one, two, Some(4));
        let out_of_two = joined(&mut session, two, end, None);
        let ends = |session: &Session, id: i64| {
            let canvas = &session.document().canvases[0];
            let line = canvas.find(id).unwrap().as_line().unwrap();
            let end = |end: &Option<diagrand_model::Connection>| {
                end.as_ref().map(|end| (end.target, end.magnet))
            };
            (end(&line.tail), end(&line.head))
        };
        let runs = |session: &Session, id: i64| {
            let canvas = &session.document().canvases[0];
            let routed = diagrand_geom::route(canvas.find(id).unwrap(), canvas).unwrap();
            let run = kurbo::Shape::bounding_box(&routed.between);
            (run.x0.round(), run.x1.round())
        };
        let ran: Vec<(f64, f64)> = [into_one, between, out_of_two]
            .iter()
            .map(|line| runs(&session, *line))
            .collect();

        // One and two exchange places.
        let command = crate::swap(&session.document().canvases[0], 0, one, two).unwrap();
        let report = session.apply(&command).unwrap();
        let place = |session: &Session, id: i64| {
            let canvas = &session.document().canvases[0];
            let bounds = canvas.find(id).unwrap().bounds().unwrap();
            (bounds.x, bounds.y)
        };
        assert_eq!(place(&session, one), (400.0, 100.0));
        assert_eq!(place(&session, two), (200.0, 100.0));
        // **Each has the other's lines** (the owner found the lines still
        // on the things they had been on, 6 December 2026): the flow now
        // reads start, two, one, end. The line between the two still runs
        // from the left one to the right one; the magnet `one` has not got
        // is given up, and the end on `two` is on `two` as a whole where
        // it was on `one` so.
        assert_eq!(
            ends(&session, into_one),
            (Some((start, None)), Some((two, None)))
        );
        assert_eq!(
            ends(&session, between),
            (Some((two, None)), Some((one, None)))
        );
        assert_eq!(
            ends(&session, out_of_two),
            (Some((one, None)), Some((end, None)))
        );
        // So every line runs where it ran, the boxes being of a size.
        let now: Vec<(f64, f64)> = [into_one, between, out_of_two]
            .iter()
            .map(|line| runs(&session, *line))
            .collect();
        assert_eq!(now, ran);
        // What was done is said: two moves and four ends.
        let said = |property: &str| {
            report
                .changes
                .iter()
                .filter(|change| change.property == property)
                .count()
        };
        assert_eq!((said("position"), said("head"), said("tail")), (2, 2, 2));
        // One step to undo.
        session.undo();
        assert_eq!(place(&session, one), (200.0, 100.0));
        assert_eq!(
            ends(&session, between),
            (Some((one, None)), Some((two, Some(4))))
        );

        // A line has no place to exchange, and a thing is not swapped
        // with itself, nor with what it is inside.
        let canvas = &session.document().canvases[0];
        assert!(crate::swap(canvas, 0, one, between).is_err());
        assert!(crate::swap(canvas, 0, one, one).is_err());
        assert!(crate::swap(canvas, 0, one, 9999).is_err());
        let group = made(
            &mut session,
            Command::Group {
                canvas: 0,
                graphics: vec![start, one],
                name: None,
            },
        )[0];
        let canvas = &session.document().canvases[0];
        assert!(crate::swap(canvas, 0, group, one).is_err());

        // A group for a thing: the line that was on something inside the
        // group is on the other thing as a whole, and the one that was on
        // the other thing is on the group.
        let command = crate::swap(canvas, 0, group, two).unwrap();
        session.apply(&command).unwrap();
        assert_eq!(
            ends(&session, between),
            (Some((two, None)), Some((group, None)))
        );
        // The line inside the group, from one of its members to the
        // other, is a part of it and is as it was.
        assert_eq!(
            ends(&session, into_one),
            (Some((start, None)), Some((one, None)))
        );
    }

    #[test]
    fn a_line_is_a_piece_and_keeps_its_arrowhead() {
        let stencils = standard();
        let flow = stencils[1].piece("Flow").unwrap();
        let mut session = Session::new(Document::new());
        session
            .apply(&stencils[1].place(&flow, 0, Point::new(40.0, 60.0)).unwrap())
            .unwrap();
        let canvas = &session.document().canvases[0];
        let line = canvas.graphics().next().unwrap();
        let drawn = line.as_line().expect("a line");
        assert_eq!(drawn.points[0], Point::new(40.0, 60.0));
        assert_eq!(drawn.points[1], Point::new(150.0, 60.0));
    }

    #[test]
    fn stencils_are_found_in_a_folder_by_category_and_what_is_no_stencil_says_why() {
        let folder = std::env::temp_dir().join(format!("diagrand-stencils-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("Circuits")).unwrap();
        std::fs::create_dir_all(folder.join(".hidden")).unwrap();
        let shapes = &standard()[0];
        let write = |path: PathBuf| {
            diagrand_format::graffle::write_graffle_file(&shapes.file, path).unwrap();
        };
        write(folder.join("Circuits/Gates.gstencil"));
        write(folder.join("Mine.GSTENCIL"));
        write(folder.join(".hidden/Secret.gstencil"));
        write(folder.join("not a stencil.graffle"));
        std::fs::write(folder.join("Broken.gstencil"), b"nothing of the kind").unwrap();

        let (found, unread) = in_folder(&folder);
        let said: Vec<(&str, &str)> = found
            .iter()
            .map(|stencil| (stencil.category.as_str(), stencil.name.as_str()))
            .collect();
        assert_eq!(said, [("Circuits", "Gates"), (LOOSE, "Mine")]);
        assert_eq!(found[0].pieces().len(), shapes.pieces().len());
        assert_eq!(unread.len(), 1);
        assert!(unread[0].path.ends_with("Broken.gstencil"));

        let (all, _) = library(Some(&folder));
        assert_eq!(all.len(), standard().len() + 2);
        assert_eq!(find("circuits/gates", Some(&folder)).unwrap().name, "Gates");
        assert_eq!(find("flowchart", None).unwrap().name, "Flowchart");
        let by_path = folder.join("Circuits/Gates.gstencil");
        assert_eq!(
            find(&by_path.to_string_lossy(), None).unwrap().name,
            "Gates"
        );
        assert!(find("no such stencil", Some(&folder)).is_err());
        // A folder that is not there has nothing in it.
        assert!(in_folder(&folder.join("nowhere")).0.is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_search_reads_names_and_notes_whatever_their_case() {
        let stencils = standard();
        let found = search(&stencils, "DECISION");
        assert_eq!(found.len(), 1);
        assert_eq!(stencils[found[0].stencil].name, "Flowchart");
        // Every word must be there; a stencil's own name counts.
        let arrows = search(&stencils, "arrow line");
        assert!(arrows.len() >= 3, "{arrows:?}");
        assert!(arrows.iter().all(|found| found.stencil == 0));
        assert_eq!(
            search(&stencils, "network").len(),
            stencils[3].pieces().len()
        );
        assert!(search(&stencils, "   ").is_empty());
        assert!(search(&stencils, "zebra").is_empty());
        // The words written in a piece are read, a group's members' too,
        // and the name of its canvas: the class's "operation(): Type",
        // which no name has, and everything on "Use cases".
        let found = search(&stencils, "operation()");
        let names: Vec<&str> = found.iter().map(|one| one.piece.name.as_str()).collect();
        assert_eq!(names, ["Class", "Interface"]);
        let on_canvas = search(&stencils, "use cases");
        assert_eq!(
            on_canvas.len(),
            stencils[2].section(1).unwrap().pieces.len()
        );
        assert_eq!(stencils[2].section(9), None);
    }

    #[test]
    fn a_stencil_is_added_to_a_persons_own_and_nothing_is_written_over() {
        let scratch = std::env::temp_dir().join(format!("diagrand-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).unwrap();
        // The folder is made when the first is added.
        let folder = scratch.join("library/stencils");
        let stencils = standard();
        let write = |stencil: &Stencil, name: &str| {
            let path = scratch.join(name);
            diagrand_format::graffle::write_graffle_file(&stencil.file, &path).unwrap();
            path
        };
        // Whatever its name ends in, it is a stencil there.
        let sent = write(&stencils[1], "Circuits.graffle");
        let added = install(&sent, &folder).unwrap();
        assert_eq!(added.path, folder.join("Circuits.gstencil"));
        assert!(!added.already);
        assert_eq!(
            std::fs::read(&added.path).unwrap(),
            std::fs::read(&sent).unwrap()
        );
        let (found, unread) = in_folder(&folder);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].category.as_str(), found[0].name.as_str()),
            (LOOSE, "Circuits")
        );
        assert!(unread.is_empty());

        // The same again is there already; another of that name is put
        // beside it; and one added from the folder itself is itself.
        assert_eq!(
            install(&sent, &folder).unwrap(),
            Installed {
                path: folder.join("Circuits.gstencil"),
                already: true
            }
        );
        std::fs::remove_file(&sent).unwrap();
        let other = write(&stencils[3], "Circuits.gstencil");
        let second = install(&other, &folder).unwrap();
        assert_eq!(second.path, folder.join("Circuits 2.gstencil"));
        assert!(!second.already);
        assert!(install(&other, &folder).unwrap().already);
        assert!(install(&second.path, &folder).unwrap().already);
        assert_eq!(in_folder(&folder).0.len(), 2);

        // What is no document is not added, and leaves nothing behind.
        let not = scratch.join("Letter.gstencil");
        std::fs::write(&not, b"Dear friend").unwrap();
        assert!(install(&not, &folder).is_err());
        assert!(install(&scratch.join("nowhere.gstencil"), &folder).is_err());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        std::fs::remove_dir_all(&scratch).unwrap();
    }
}
