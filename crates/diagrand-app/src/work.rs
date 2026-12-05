//! Work done away from the window: reading documents, drawing canvases,
//! writing pictures, and waiting on the system's file dialogs.
//!
//! The window asks by sending a [`Request`] and hears back with a [`Reply`].
//! Reading, drawing and writing are done one at a time, in the order asked,
//! on a thread that may block; the window stays free to move and repaint
//! meanwhile. A dialog is waited on separately, since it may stay open as
//! long as the person likes.
//!
//! The functions that do the work ([`read`], [`draw`], [`export`]) are plain
//! and are tested as such; [`run`] only passes messages to and from them.

use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use diagrand_engine::save::file_for;
use diagrand_format::graffle::{Form, GraffleFile, read_graffle_file, write_graffle_file};
use diagrand_model::{Canvas, CanvasSizing, Document, Size};
use diagrand_render::{
    Colors, DisplayList, DocumentImages, Options, Picture, ShapeText, build_with, canvas_area,
    paint, to_pdf_pages, to_png, to_svg,
};
use xilem::core::MessageProxy;
use xilem::peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use xilem::tokio::sync::mpsc::UnboundedReceiver;
use xilem::tokio::task::spawn_blocking;

/// How finely shadows are painted for the screen, in pixels to the point.
const SHADOW_SCALE: f64 = 3.0;

/// How finely a PNG is exported, in pixels to the point.
const EXPORT_SCALE: f64 = 2.0;

/// The box a layer's small picture is made to fit, in pixels. It is shown
/// at half this size, so that it is sharp on a fine screen.
pub const THUMBNAIL: (f64, f64) = (96.0, 72.0);

/// Layers past this many get no small picture.
const MOST_THUMBNAILS: usize = 64;

/// A document as it now stands, and the file it was read from. Cheap to
/// copy: an edit makes a new one that shares everything but the document.
#[derive(Clone)]
pub struct Loaded {
    pub name: String,
    /// Where the document's file is. `None` for a new document that has
    /// never been saved, which has to be given a place first.
    pub path: Option<PathBuf>,
    pub document: Arc<Document>,
    /// The file as it was read: its form, and the other files it carries,
    /// which are the document's images.
    pub file: Arc<GraffleFile>,
}

/// Reads a document. It must have at least one canvas to be worth a window.
pub fn read(path: &Path) -> Result<Loaded, String> {
    let file = read_graffle_file(path)
        .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let loaded = Document::from_plist(&file.data)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if loaded.document.canvases.is_empty() {
        return Err(format!("{} has no canvases", path.display()));
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Loaded {
        name,
        path: Some(path.to_owned()),
        document: Arc::new(loaded.document),
        file: Arc::new(file),
    })
}

/// A canvas, drawn for the screen.
#[derive(Clone)]
pub struct Drawn {
    /// The whole canvas, with shadows already painted into small bitmaps,
    /// since the screen's renderer is not asked to blur.
    pub picture: Arc<DisplayList>,
    /// The canvas the picture is of, as it was when it was drawn: what is
    /// chosen and dragged in the window is what the picture shows, which
    /// during a drag is a moment behind the document.
    pub of: Arc<Canvas>,
    /// A small picture of each layer alone, in the order of the layers.
    /// `None` where none could be made, and for a drawing that was asked
    /// for without them.
    pub thumbnails: Vec<Option<ImageBrush>>,
}

/// How a canvas of a document is drawn unless something says otherwise:
/// with the document's own color spaces.
fn options(loaded: &Loaded) -> Options {
    Options {
        colors: Colors::of(&loaded.document),
        ..Options::default()
    }
}

fn list(loaded: &Loaded, canvas: &Canvas, options: &Options, text: &mut ShapeText) -> DisplayList {
    let mut images =
        DocumentImages::with_added(&loaded.file.resources, &loaded.document.added_images);
    build_with(canvas, options, text, &mut images)
}

/// The size each shape's picture has of itself, in points; shapes with no
/// picture, or one that cannot be read, are left out.
fn picture_sizes(loaded: &Loaded, canvas: usize, graphics: &[i64]) -> Vec<(i64, (f64, f64))> {
    use diagrand_render::Images as _;
    let Some(canvas) = loaded.document.canvases.get(canvas) else {
        return Vec::new();
    };
    let mut images =
        DocumentImages::with_added(&loaded.file.resources, &loaded.document.added_images);
    graphics
        .iter()
        .filter_map(|id| {
            let image = canvas.find(*id)?.as_shape()?.image?;
            let size = images.image(image)?.natural_size();
            (size.width > 0.0 && size.height > 0.0).then_some((*id, (size.width, size.height)))
        })
        .collect()
}

/// A picture in the form the toolkit shows.
fn brush(picture: &Picture) -> ImageBrush {
    ImageBrush::new(ImageData {
        data: Blob::new(Arc::new(picture.premultiplied_rgba().to_vec())),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
        width: picture.width(),
        height: picture.height(),
    })
}

/// A small picture of one layer of a canvas. `whole` is the region every
/// layer's picture shows: the same for all the layers of a canvas, so
/// that where a thing is in one picture can be compared with where things
/// are in the others. A layer with nothing on it is that region, empty.
fn thumbnail(
    loaded: &Loaded,
    canvas: &Canvas,
    layer: usize,
    whole: kurbo::Rect,
    text: &mut ShapeText,
) -> Option<ImageBrush> {
    // The same canvas with every other layer switched off. The others stay
    // in it, so that a line still finds the shape it is attached to.
    let mut alone = canvas.clone();
    for (index, other) in alone.layers.iter_mut().enumerate() {
        let shown = index == layer;
        if other.visible != shown {
            Arc::make_mut(other).visible = shown;
        }
    }
    let options = Options {
        area: Some(whole),
        ..options(loaded)
    };
    let list = list(loaded, &alone, &options, text);
    let area = list.area;
    if area.is_zero_area() {
        return None;
    }
    let scale = (THUMBNAIL.0 / area.width()).min(THUMBNAIL.1 / area.height());
    paint(&list, scale).ok().map(|picture| brush(&picture))
}

/// Draws one canvas of a document for the screen: the picture, with the
/// grid if `grid` says so, and a small picture of each layer if
/// `thumbnails` does.
pub fn draw(
    loaded: &Loaded,
    canvas: usize,
    grid: bool,
    thumbnails: bool,
    text: &mut ShapeText,
) -> Option<Drawn> {
    let canvas = loaded.document.canvases.get(canvas)?;
    // The region all the layers together take up, those that are hidden
    // counted too. A canvas with no page of its own is as large as what
    // is on it; were that reckoned from the layers that show, hiding one
    // would shrink the canvas and move what is left, and a layer pictured
    // alone would be shown smaller, and somewhere else, than it is among
    // the others. So the canvas in the window, and the small picture of
    // every layer, all show this one region.
    let whole = canvas_area(
        canvas,
        &Options {
            hidden_layers: true,
            ..self::options(loaded)
        },
    );
    let options = Options {
        grid,
        area: Some(whole),
        ..options(loaded)
    };
    let picture =
        Arc::new(list(loaded, canvas, &options, text).with_shadows_as_images(SHADOW_SCALE));
    let thumbnails = if thumbnails {
        (0..canvas.layers.len())
            .map(|layer| {
                (layer < MOST_THUMBNAILS)
                    .then(|| thumbnail(loaded, canvas, layer, whole, text))
                    .flatten()
            })
            .collect()
    } else {
        Vec::new()
    };
    Some(Drawn {
        picture,
        of: canvas.clone(),
        thumbnails,
    })
}

/// The kinds of picture a canvas is exported as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Svg,
    Pdf,
    /// The whole document as one flat XML file, an OmniGraffle document
    /// that can be read and compared as text (the owner's wish, 4 December
    /// 2026).
    Xml,
}

impl Format {
    /// The kind a file's name says it is, by what it ends in.
    pub fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        [Self::Png, Self::Svg, Self::Pdf, Self::Xml]
            .into_iter()
            .find(|format| format.extension() == extension)
    }

    /// What a file of this kind ends in.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Pdf => "pdf",
            Self::Xml => "graffle",
        }
    }

    /// What it is called in a list of them.
    pub fn title(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Svg => "SVG",
            Self::Pdf => "PDF",
            Self::Xml => "XML",
        }
    }
}

/// How pictures of a document are to be exported.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exporting {
    /// The kind of picture.
    pub format: Format,
    /// For a bitmap, how many pixels there are to a point.
    pub scale: f64,
    /// Leave the canvas's background out, so that the picture is clear
    /// wherever nothing is drawn.
    pub transparent: bool,
    /// Draw the layers marked as not to be printed as well.
    pub non_printing: bool,
    /// Export every canvas of the document, not the one alone.
    pub whole: bool,
    /// Export only what is selected on the canvas showing: the window
    /// gives the worker a document with nothing else in it.
    pub selected: bool,
    /// Of a whole document as PDF: one file with a page to each canvas,
    /// where otherwise each canvas has a file of its own.
    pub paged: bool,
}

impl Default for Exporting {
    fn default() -> Self {
        Self {
            format: Format::Png,
            scale: EXPORT_SCALE,
            transparent: false,
            non_printing: false,
            whole: false,
            selected: false,
            paged: true,
        }
    }
}

impl Exporting {
    fn options(&self, loaded: &Loaded) -> Options {
        Options {
            background: !self.transparent,
            non_printing: self.non_printing,
            ..options(loaded)
        }
    }

    /// Whether exporting a document of so many canvases makes a folder
    /// with a file in it for each, and not one file.
    pub fn makes_folder(&self, canvases: usize) -> bool {
        self.whole
            && canvases > 1
            && !(self.format == Format::Pdf && self.paged)
            && self.format != Format::Xml
    }

    /// The canvases that go into the file a given canvas is exported in:
    /// itself, or as the pages of one PDF all of them.
    fn together(&self, canvas: usize, canvases: usize) -> Vec<usize> {
        if self.whole && !self.makes_folder(canvases) {
            (0..canvases).collect()
        } else {
            vec![canvas]
        }
    }

    /// The file that pictures of these canvases make.
    fn file(
        &self,
        loaded: &Loaded,
        canvases: &[usize],
        text: &mut ShapeText,
    ) -> Result<Vec<u8>, String> {
        let options = self.options(loaded);
        let mut lists = Vec::new();
        for canvas in canvases {
            let canvas = loaded
                .document
                .canvases
                .get(*canvas)
                .ok_or("there is no such canvas")?;
            lists.push(list(loaded, canvas, &options, text));
        }
        let scale = if self.scale.is_finite() {
            self.scale.clamp(0.25, 8.0)
        } else {
            EXPORT_SCALE
        };
        match (self.format, lists.as_slice()) {
            (Format::Pdf, lists) => to_pdf_pages(lists).map_err(|error| error.to_string()),
            (Format::Png, [list]) => to_png(list, scale).map_err(|error| error.to_string()),
            (Format::Svg, [list]) => Ok(to_svg(list).into_bytes()),
            (Format::Xml, _) => Err("a document as XML is written whole".into()),
            _ => Err("only a PDF holds more than one canvas".into()),
        }
    }
}

/// The names the files of a document's canvases have in the folder they
/// are exported into: each its canvas's title, with whatever a file's name
/// cannot hold taken out, and a number where that leaves nothing or what
/// another already has.
pub fn file_names(document: &Document, extension: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (index, canvas) in document.canvases.iter().enumerate() {
        let cleaned: String = canvas
            .name
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
                c if c.is_control() => ' ',
                c => c,
            })
            .take(100)
            .collect();
        let cleaned = cleaned.trim().trim_start_matches('.').trim();
        let mut stem = if cleaned.is_empty() {
            format!("Canvas {}", index + 1)
        } else {
            cleaned.to_owned()
        };
        let taken = |stem: &str, names: &[String]| {
            let name = format!("{stem}.{extension}");
            names
                .iter()
                .any(|other| other.to_lowercase() == name.to_lowercase())
        };
        if taken(&stem, &names) {
            stem = format!("{stem} {}", index + 1);
        }
        while taken(&stem, &names) {
            stem.push('_');
        }
        names.push(format!("{stem}.{extension}"));
    }
    names
}

/// A file's name, made to end as files of its kind do: what it ends in
/// already is kept and the ending put after it, so that a name with a full
/// stop in it loses nothing.
pub fn ending_in(path: PathBuf, extension: &str) -> PathBuf {
    let ends_so = path
        .extension()
        .is_some_and(|has| has.eq_ignore_ascii_case(extension));
    if ends_so {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(extension);
    name.into()
}

/// How large a file is, as a person says it.
pub fn size_text(bytes: u64) -> String {
    let bytes = bytes as f64;
    if bytes < 1000.0 {
        format!("{bytes:.0} bytes")
    } else if bytes < 1e6 {
        format!("{:.1} kB", bytes / 1e3)
    } else {
        format!("{:.1} MB", bytes / 1e6)
    }
}

/// What an export would give, shown before it is made.
#[derive(Clone)]
pub struct Preview {
    /// The picture, small.
    pub picture: ImageBrush,
    /// How large the picture is, in points: a bitmap has this many pixels
    /// times its scale.
    pub points: (f64, f64),
    /// How large the file it would be in is, in bytes, if that could be
    /// made.
    pub bytes: Option<u64>,
}

/// A small diagram drawn in a brand (`Brand::specimen`), as a picture at
/// twice its size in points, so that it is sharp where it is shown.
pub fn brand_sample(
    brand: &diagrand_engine::brand::Brand,
    text: &mut ShapeText,
) -> Option<ImageBrush> {
    let document = brand.specimen(&mut |family| text.fonts().has_family(family));
    let canvas = document.canvases.first()?;
    let list = diagrand_render::build(canvas, &Options::default(), text);
    if list.area.is_zero_area() {
        return None;
    }
    let picture = paint(&list, 2.0).ok()?;
    Some(brush(&picture))
}

/// The box a preview is made to fit, in pixels.
pub const PREVIEW: (f64, f64) = (560.0, 420.0);

/// A small picture of what exporting a canvas so would give, and the size
/// of the file it would be in.
pub fn preview(
    loaded: &Loaded,
    canvas: usize,
    how: &Exporting,
    text: &mut ShapeText,
) -> Option<Preview> {
    let canvases = loaded.document.canvases.len();
    let shown = loaded.document.canvases.get(canvas)?;
    let list = list(loaded, shown, &how.options(loaded), text);
    let area = list.area;
    if area.is_zero_area() {
        return None;
    }
    let scale = (PREVIEW.0 / area.width())
        .min(PREVIEW.1 / area.height())
        .min(2.0);
    let picture = paint(&list, scale).ok()?;
    let bytes = how
        .file(loaded, &how.together(canvas, canvases), text)
        .ok()
        .map(|file| file.len() as u64);
    Some(Preview {
        picture: brush(&picture),
        points: (area.width(), area.height()),
        bytes,
    })
}

/// Writes pictures of a document, and says which files it wrote: the
/// canvas given alone in the file named; or every canvas, as the pages of
/// one PDF there, or each in a file of its own, named for it, in a folder
/// of that name, which is made if it is not there. The kind of picture is
/// as `how` says, whatever the name ends in.
pub fn export(
    loaded: &Loaded,
    canvas: usize,
    to: &Path,
    how: &Exporting,
    text: &mut ShapeText,
) -> Result<Vec<PathBuf>, String> {
    let own = loaded
        .path
        .as_ref()
        .and_then(|path| path.canonicalize().ok());
    if own.is_some() && to.canonicalize().ok() == own {
        return Err("the picture would be written over the document itself".into());
    }
    // The document itself, whole, flat: its canvases are all in it.
    if how.format == Format::Xml {
        let file = diagrand_engine::save::flat_file_for(&loaded.file, &loaded.document)?;
        write_graffle_file(&file, to)
            .map_err(|error| format!("cannot write {}: {error}", to.display()))?;
        return Ok(vec![to.to_owned()]);
    }
    let canvases = loaded.document.canvases.len();
    // Everything is made before anything is written.
    let mut files = Vec::new();
    if how.makes_folder(canvases) {
        let names = file_names(&loaded.document, how.format.extension());
        for (canvas, name) in names.into_iter().enumerate() {
            files.push((to.join(name), how.file(loaded, &[canvas], text)?));
        }
        std::fs::create_dir_all(to)
            .map_err(|error| format!("cannot make the folder {}: {error}", to.display()))?;
    } else {
        let together = how.together(canvas, canvases);
        files.push((to.to_owned(), how.file(loaded, &together, text)?));
    }
    let mut written = Vec::new();
    for (to, bytes) in files {
        std::fs::write(&to, bytes)
            .map_err(|error| format!("cannot write {}: {error}", to.display()))?;
        written.push(to);
    }
    Ok(written)
}

/// Writes a document back to the file it came from, in the form it came
/// in. A picture of the document that came with the file is left out, since
/// it would now show something else.
pub fn save(loaded: &Loaded) -> Result<(), String> {
    let file = file_for(&loaded.file, &loaded.document);
    let Some(path) = &loaded.path else {
        return Err(format!(
            "{} has not been given a place to be saved",
            loaded.name
        ));
    };
    write_graffle_file(&file, path)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// The name a document has until it is saved somewhere.
pub const UNTITLED: &str = "Untitled";

/// The size of the canvas of a new document, in points: a sheet of paper
/// on its side, near enough.
const NEW_CANVAS: (f64, f64) = (800.0, 600.0);

/// A new document, with one canvas and one layer and nothing on them, that
/// has no file yet.
pub fn fresh() -> Loaded {
    fresh_in(None)
}

/// The same, made in a brand: its canvas given the brand's background, and
/// the brand's name kept in its `UserInfo`, so that whoever opens it later
/// knows which brand it was made in.
pub fn fresh_in(brand: Option<&diagrand_engine::brand::Brand>) -> Loaded {
    let background = brand.and_then(|brand| brand.background);
    let mut document = Document::new();
    if let Some(brand) = brand {
        document.set_brand(Some(&brand.name));
    }
    document.creator = Some(CREATOR.to_owned());
    document.modifier = Some(CREATOR.to_owned());
    let canvas = Arc::make_mut(&mut document.canvases[0]);
    canvas.name = "Canvas 1".to_owned();
    canvas.size = Some(Size::new(NEW_CANVAS.0, NEW_CANVAS.1));
    canvas.set_sizing(CanvasSizing::Fixed);
    if let Some(rgb) = background {
        let mut session = diagrand_engine::session::Session::new(document);
        let _ = session.apply(&diagrand_engine::session::Command::SetCanvas {
            canvas: 0,
            to: diagrand_engine::session::CanvasSetting::Background(rgb),
        });
        document = Document::clone(session.document());
    }
    // The document says which form it is in, as one made by `diagrand new`
    // does: OmniGraffle keeps a flat document flat only if it says so. It
    // is read back, so that the document carries the key with it.
    let mut data = document.to_plist();
    if let Some(root) = data.as_dictionary_mut() {
        root.insert("FileType".into(), "flat".into());
    }
    let document = match Document::from_plist(&data) {
        Ok(read) => read.document,
        Err(_) => document,
    };
    Loaded {
        name: UNTITLED.to_owned(),
        path: None,
        document: Arc::new(document),
        file: Arc::new(GraffleFile {
            data,
            resources: Default::default(),
            form: Form::FLAT_XML,
        }),
    }
}

/// The example document, untitled, as the engine makes it: a document of
/// four canvases that shows off what Diagrand can do. Like a new empty
/// one it has no file, and nothing in it is a change until something is
/// changed.
pub fn example() -> Loaded {
    let file = diagrand_engine::example::showcase();
    let document = match Document::from_plist(&file.data) {
        Ok(read) => read.document,
        Err(_) => return fresh(),
    };
    Loaded {
        name: UNTITLED.to_owned(),
        path: None,
        document: Arc::new(document),
        file: Arc::new(file),
    }
}

/// The largest picture read: a photograph of a good many megapixels.
const MOST_PICTURE: u64 = 64 << 20;

/// Reads a picture from a file, and sees that it is one that can be drawn:
/// a PNG, JPEG, TIFF or PDF, named by its kind and not its file's ending.
pub fn read_picture(path: &Path) -> Result<diagrand_engine::session::NewImage, String> {
    let shown = diagrand_engine::shown::fit_to_show(
        &path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        60,
    );
    let size = std::fs::metadata(path)
        .map_err(|error| format!("{shown} cannot be read: {error}"))?
        .len();
    if size > MOST_PICTURE {
        return Err(format!("{shown} is larger than a picture is let be"));
    }
    let bytes = std::fs::read(path).map_err(|error| format!("{shown} cannot be read: {error}"))?;
    let kind = diagrand_render::picture_kind(&bytes)
        .ok_or_else(|| format!("{shown} is not a PNG, JPEG, TIFF or PDF file"))?;
    diagrand_render::Bitmap::decode(&bytes)
        .map_err(|error| format!("{shown} cannot be drawn: {error}"))?;
    Ok(diagrand_engine::session::NewImage {
        extension: kind.to_owned(),
        bytes: Arc::new(bytes),
    })
}

/// The name new documents give as their creator.
const CREATOR: &str = "Diagrand";

/// Asks where a document is to be saved, by the system's dialog, and waits
/// for the answer: `None` if it was dismissed. A name with no ending is
/// given a document's.
async fn ask_where(suggested: String, folder: Option<PathBuf>) -> Option<PathBuf> {
    let mut dialog = rfd::AsyncFileDialog::new()
        .set_title("Save the document")
        .add_filter("OmniGraffle document", &["graffle"])
        .add_filter("OmniGraffle stencil", &["gstencil"])
        .set_file_name(suggested);
    // The dialog begins in the folder offered, if it is there or can be
    // made; where it cannot, the dialog begins where it would have.
    if let Some(folder) = folder
        && std::fs::create_dir_all(&folder).is_ok()
    {
        dialog = dialog.set_directory(folder);
    }
    let chosen = dialog.save_file().await?;
    let mut path = chosen.path().to_owned();
    if path.extension().is_none() {
        path.set_extension("graffle");
    }
    Some(path)
}

/// What a file dialog was opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Open,
    Export,
    /// Where to save the document.
    SaveAs,
    /// A brand to load.
    LoadBrand,
    /// Where to save the brand in use, under what name.
    SaveBrand,
    /// A picture to fill the shapes selected.
    Picture,
    /// A picture for the canvas showing, behind everything on it.
    Background,
    /// A stencil's file to install among a person's own.
    InstallStencil,
}

/// A file dialog that is open: it ends with the file chosen, or with none.
pub type Dialog = Pin<Box<dyn Future<Output = Option<PathBuf>> + Send>>;

/// Something the window asks for.
pub enum Request {
    /// Wait for a file dialog to be answered.
    Choose(Purpose, Dialog),
    /// Ask where a document is to be saved, suggesting a name, and wait
    /// for the answer, which comes back as [`Reply::Chosen`] for
    /// [`Purpose::SaveAs`].
    /// A stencil with no file yet is offered a place among a person's own
    /// stencils: the folder given, which is made if it is not there.
    AskWhere(String, Option<PathBuf>),
    /// Read a document.
    Open(PathBuf),
    /// Draw a canvas for the screen. `serial` comes back with the drawing,
    /// so that the window can tell what it was for.
    Draw {
        document: Arc<Loaded>,
        serial: u64,
        canvas: usize,
        grid: bool,
        thumbnails: bool,
    },
    /// Write a picture of a canvas.
    Export {
        document: Arc<Loaded>,
        canvas: usize,
        to: PathBuf,
        how: Exporting,
    },
    /// Make a small picture of what exporting a canvas so would give.
    /// `serial` comes back with it.
    Preview {
        document: Arc<Loaded>,
        canvas: usize,
        how: Exporting,
        serial: u64,
    },
    /// Draw a small diagram in a brand, to show what it looks like.
    /// `serial` comes back with it.
    BrandSample {
        brand: Arc<diagrand_engine::brand::Brand>,
        serial: u64,
    },
    /// Write a document back to its file.
    Save { document: Arc<Loaded> },
    /// Make a small picture of each of some graphics, drawn alone, as a
    /// document's colors and images are drawn. `serial` comes back with
    /// them.
    Swatches {
        document: Arc<Loaded>,
        graphics: Vec<Arc<diagrand_model::Graphic>>,
        serial: u64,
    },
    /// Read a picture from a file, and see that it can be drawn.
    ReadPicture(Purpose, PathBuf),
    /// Read the stencils there are: those that come with the program and
    /// a person's own, from a folder if one is given. `serial` comes back
    /// with them.
    Stencils {
        folder: Option<PathBuf>,
        serial: u64,
    },
    /// Add a stencil's file to a person's own, in their folder.
    InstallStencil { from: PathBuf, folder: PathBuf },
    /// See whether a shape's words fit in it, and if not, what bounds
    /// would hold them: asked of a shape that has just taken another's
    /// place and its frame. The document comes back with the answer, so
    /// that it is known what the answer was about.
    FitWords {
        document: Arc<Loaded>,
        canvas: usize,
        graphic: i64,
    },
    /// Make a stencil with nothing in it among a person's own, in their
    /// folder.
    CreateStencil { folder: PathBuf },
    /// Make a copy of a stencil among a person's own, in their folder.
    DuplicateStencil {
        stencil: Box<diagrand_engine::stencil::Stencil>,
        folder: PathBuf,
    },
    /// Delete a stencil of a person's own, for good.
    DeleteStencil { path: PathBuf, folder: PathBuf },
    /// Add pieces to a stencil's file, or make the stencil if no file is
    /// there: what was selected, taken off its canvas with its pictures
    /// and its names.
    AddToStencil {
        clip: Arc<diagrand_engine::session::Clip>,
        to: PathBuf,
    },
    /// Make a small picture of each of some pieces of stencils, each
    /// drawn alone as its own stencil's colors and images are drawn.
    /// `serial` and each piece's key come back with them.
    StencilPictures {
        pieces: Vec<(crate::PieceKey, Arc<Loaded>, Arc<diagrand_model::Graphic>)>,
        serial: u64,
    },
    /// Find the size each of some shapes' pictures has of itself, in
    /// points, for Natural Size.
    PictureSizes {
        document: Arc<Loaded>,
        canvas: usize,
        graphics: Vec<i64>,
    },
    /// Say when this long has passed: the time before a copy of a document
    /// with changes is kept (`autosave`).
    Wait(std::time::Duration),
    /// Keep a copy of a document with changes not saved, with its note.
    Autosave {
        document: Arc<Loaded>,
        copy: PathBuf,
        note: crate::autosave::Note,
    },
    /// Read a copy that a Diagrand which did not end as it should left,
    /// as the document it was a copy of.
    Recover(crate::autosave::LeftOver),
    /// Look for what is wrong on a canvas, as `diagrand check` does.
    /// `serial` comes back with what was found.
    Check {
        document: Arc<Loaded>,
        canvas: usize,
        serial: u64,
    },
}

/// What came of a request.
pub enum Reply {
    Chosen(Purpose, Option<PathBuf>),
    Opened(Result<Box<Loaded>, String>),
    Drawn {
        serial: u64,
        canvas: usize,
        drawn: Option<Drawn>,
    },
    /// The files that were written.
    Exported(Result<Vec<PathBuf>, String>),
    /// The small diagram drawn in a brand, if it could be drawn.
    BrandSampled {
        serial: u64,
        picture: Option<ImageBrush>,
    },
    Previewed {
        serial: u64,
        preview: Option<Preview>,
    },
    /// The document that was written, as it stood when it was.
    Saved(Result<Arc<Document>, String>),
    /// A small picture of each graphic asked about, in the same order.
    Swatches {
        serial: u64,
        pictures: Vec<Option<ImageBrush>>,
    },
    /// A picture read from a file, to fill the shapes selected; or what is
    /// wrong with the file.
    Picture(Purpose, Result<diagrand_engine::session::NewImage, String>),
    /// The size of each picture asked about that could be read, by the
    /// shape it fills, in points.
    PictureSizes(Vec<(i64, (f64, f64))>),
    /// The stencils there are, and how many files among a person's own
    /// could not be read as one.
    Stencils {
        serial: u64,
        stencils: Vec<diagrand_engine::stencil::Stencil>,
        unread: usize,
    },
    /// A stencil was added to a person's own, or could not be.
    StencilInstalled(Result<diagrand_engine::stencil::Installed, String>),
    /// The bounds a shape must have for its words to fit, if it has not
    /// room for them as it is; and the document it was asked of.
    WordsFit {
        of: Arc<Document>,
        canvas: usize,
        graphic: i64,
        bounds: Option<diagrand_model::Rect>,
    },
    /// A stencil was made among a person's own, at this place, a copy of
    /// another or an empty one; or could not be.
    StencilMade(Result<PathBuf, String>),
    /// A stencil was deleted, which was at this place, or could not be.
    StencilDeleted(Result<PathBuf, String>),
    /// Pieces were added to a stencil, at this place, so many of them; or
    /// could not be.
    AddedToStencil(Result<(PathBuf, usize), String>),
    /// A small picture of each piece asked about, by its key.
    StencilPictures {
        serial: u64,
        pictures: Vec<(crate::PieceKey, Option<ImageBrush>)>,
    },
    /// The time waited for has passed.
    Waited,
    /// A copy was kept, at this place, or could not be.
    Autosaved(PathBuf, Result<(), String>),
    /// A copy left over, read as its document, which then has no file of
    /// its own until it is saved to the one it was a copy of.
    Recovered(Result<Box<Loaded>, String>, crate::autosave::LeftOver),
    /// What was found wrong on a canvas.
    Checked {
        serial: u64,
        findings: Vec<diagrand_engine::check::Finding>,
    },
}

impl fmt::Debug for Reply {
    /// Says which reply it is and no more: a reply can hold a whole
    /// document.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Chosen(purpose, path) => write!(formatter, "Chosen({purpose:?}, {path:?})"),
            Self::Opened(Ok(loaded)) => write!(formatter, "Opened({:?})", loaded.path),
            Self::Opened(Err(message)) => write!(formatter, "Opened(Err({message:?}))"),
            Self::Drawn { serial, canvas, .. } => write!(formatter, "Drawn({serial}, {canvas})"),
            Self::Exported(result) => write!(formatter, "Exported({result:?})"),
            Self::BrandSampled { serial, picture } => {
                write!(formatter, "BrandSampled({serial}, {})", picture.is_some())
            }
            Self::Previewed { serial, preview } => {
                write!(formatter, "Previewed({serial}, {})", preview.is_some())
            }
            Self::Saved(Ok(_)) => write!(formatter, "Saved"),
            Self::Saved(Err(message)) => write!(formatter, "Saved(Err({message:?}))"),
            Self::Swatches { serial, pictures } => {
                write!(formatter, "Swatches({serial}, {})", pictures.len())
            }
            Self::Picture(_, Ok(image)) => write!(formatter, "Picture({})", image.extension),
            Self::Picture(_, Err(message)) => write!(formatter, "Picture(Err({message:?}))"),
            Self::PictureSizes(sizes) => write!(formatter, "PictureSizes({sizes:?})"),
            Self::Waited => write!(formatter, "Waited"),
            Self::Autosaved(copy, result) => write!(formatter, "Autosaved({copy:?}, {result:?})"),
            Self::Checked { serial, findings } => {
                write!(formatter, "Checked({serial}, {})", findings.len())
            }
            Self::Stencils {
                serial, stencils, ..
            } => write!(formatter, "Stencils({serial}, {})", stencils.len()),
            Self::StencilPictures { serial, pictures } => {
                write!(formatter, "StencilPictures({serial}, {})", pictures.len())
            }
            Self::StencilInstalled(result) => write!(formatter, "StencilInstalled({result:?})"),
            Self::AddedToStencil(result) => write!(formatter, "AddedToStencil({result:?})"),
            Self::StencilMade(result) => write!(formatter, "StencilMade({result:?})"),
            Self::WordsFit {
                graphic, bounds, ..
            } => write!(formatter, "WordsFit({graphic}, {bounds:?})"),
            Self::StencilDeleted(result) => write!(formatter, "StencilDeleted({result:?})"),
            Self::Recovered(result, left) => {
                write!(formatter, "Recovered({}, {:?})", result.is_ok(), left.copy)
            }
        }
    }
}

/// The fonts of the machine, found the first time text is set and kept.
/// Finding them takes a moment, which is another thing not to do while the
/// window waits.
#[derive(Default)]
pub struct Type(Mutex<Option<ShapeText>>);

/// The fonts every window's worker uses. They are found once however many
/// windows there are, and work that sets text takes its turn at them.
static FONTS: Type = Type(Mutex::new(None));

impl Type {
    /// Does something with the means of setting text.
    pub fn with<R>(&self, work: impl FnOnce(&mut ShapeText) -> R) -> R {
        // A panic while drawing leaves nothing half done here that matters.
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        work(held.get_or_insert_with(ShapeText::with_system_fonts))
    }
}

/// Carries out one request that is work and not waiting.
pub fn carry_out(request: Request, text: &Type) -> Option<Reply> {
    Some(match request {
        Request::Choose(..) | Request::AskWhere(..) | Request::Wait(_) => return None,
        Request::Autosave {
            document,
            copy,
            note,
        } => {
            let file = file_for(&document.file, &document.document);
            let written = crate::autosave::write(&copy, &note, &file);
            Reply::Autosaved(copy, written)
        }
        Request::Check {
            document,
            canvas,
            serial,
        } => Reply::Checked {
            serial,
            findings: document
                .document
                .canvases
                .get(canvas)
                .map(|on| text.with(|text| diagrand_engine::check::check(on, Some(text.fonts()))))
                .unwrap_or_default(),
        },
        Request::Recover(left) => {
            let read = read(&left.copy).map(|mut loaded| {
                loaded.path = left.note.original.clone();
                loaded.name = left.note.name.clone();
                Box::new(loaded)
            });
            Reply::Recovered(read, left)
        }
        Request::Open(path) => Reply::Opened(read(&path).map(Box::new)),
        Request::Draw {
            document,
            serial,
            canvas,
            grid,
            thumbnails,
        } => Reply::Drawn {
            serial,
            canvas,
            drawn: text.with(|text| draw(&document, canvas, grid, thumbnails, text)),
        },
        Request::Export {
            document,
            canvas,
            to,
            how,
        } => Reply::Exported(text.with(|text| export(&document, canvas, &to, &how, text))),
        Request::Preview {
            document,
            canvas,
            how,
            serial,
        } => Reply::Previewed {
            serial,
            preview: text.with(|text| preview(&document, canvas, &how, text)),
        },
        Request::BrandSample { brand, serial } => Reply::BrandSampled {
            serial,
            picture: text.with(|text| brand_sample(&brand, text)),
        },
        Request::Save { document } => {
            Reply::Saved(save(&document).map(|()| document.document.clone()))
        }
        Request::ReadPicture(purpose, path) => Reply::Picture(purpose, read_picture(&path)),
        Request::PictureSizes {
            document,
            canvas,
            graphics,
        } => Reply::PictureSizes(picture_sizes(&document, canvas, &graphics)),
        Request::Stencils { folder, serial } => {
            let (stencils, unread) = diagrand_engine::stencil::library(folder.as_deref());
            Reply::Stencils {
                serial,
                stencils,
                unread: unread.len(),
            }
        }
        Request::InstallStencil { from, folder } => Reply::StencilInstalled(
            diagrand_engine::stencil::install(&from, &folder).map_err(|why| {
                let name = from
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                format!(
                    "cannot add {} to your stencils: {}",
                    diagrand_engine::shown::fit_to_show(&name, 60),
                    diagrand_engine::shown::fit_to_show(&why, 200)
                )
            }),
        ),
        Request::FitWords {
            document,
            canvas,
            graphic,
        } => Reply::WordsFit {
            bounds: document.document.canvases.get(canvas).and_then(|on| {
                text.with(|text| diagrand_engine::check::fitting_words(on, graphic, text.fonts()))
            }),
            of: document.document.clone(),
            canvas,
            graphic,
        },
        Request::CreateStencil { folder } => Reply::StencilMade(
            diagrand_engine::stencil::create_empty(&folder).map_err(|why| {
                format!(
                    "cannot make a new stencil: {}",
                    diagrand_engine::shown::fit_to_show(&why, 200)
                )
            }),
        ),
        Request::DuplicateStencil { stencil, folder } => Reply::StencilMade(
            diagrand_engine::stencil::duplicate(&stencil, &folder).map_err(|why| {
                format!(
                    "cannot duplicate the stencil {}: {}",
                    diagrand_engine::shown::fit_to_show(&stencil.name, 60),
                    diagrand_engine::shown::fit_to_show(&why, 200)
                )
            }),
        ),
        Request::DeleteStencil { path, folder } => Reply::StencilDeleted(
            diagrand_engine::stencil::delete(&path, &folder)
                .map(|()| path.clone())
                .map_err(|why| {
                    let name = path
                        .file_stem()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    format!(
                        "cannot delete the stencil {}: {}",
                        diagrand_engine::shown::fit_to_show(&name, 60),
                        diagrand_engine::shown::fit_to_show(&why, 200)
                    )
                }),
        ),
        Request::AddToStencil { clip, to } => Reply::AddedToStencil(
            diagrand_engine::stencil::add_pieces(&to, clip)
                .map(|added| (to.clone(), added))
                .map_err(|why| {
                    let name = to
                        .file_stem()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    format!(
                        "cannot add to the stencil {}: {}",
                        diagrand_engine::shown::fit_to_show(&name, 60),
                        diagrand_engine::shown::fit_to_show(&why, 200)
                    )
                }),
        ),
        Request::StencilPictures { pieces, serial } => Reply::StencilPictures {
            serial,
            pictures: text.with(|text| {
                pieces
                    .iter()
                    .map(|(key, document, graphic)| (*key, swatch(document, graphic, text)))
                    .collect()
            }),
        },
        Request::Swatches {
            document,
            graphics,
            serial,
        } => Reply::Swatches {
            serial,
            pictures: text.with(|text| {
                graphics
                    .iter()
                    .map(|graphic| swatch(&document, graphic, text))
                    .collect()
            }),
        },
    })
}

/// A small picture of one graphic, drawn alone on a canvas of its own, as
/// large as fits the size of a layer's picture with a little room round
/// it for a stroke, an arrowhead or a shadow. `None` for one that draws
/// nothing.
fn swatch(
    loaded: &Loaded,
    graphic: &diagrand_model::Graphic,
    text: &mut ShapeText,
) -> Option<ImageBrush> {
    let mut canvas = Canvas::clone(&fresh().document.canvases[0]);
    canvas.size = None;
    Arc::make_mut(canvas.layers.first_mut()?)
        .graphics
        .push(Arc::new(graphic.clone()));
    let bounds = graphic.bounds()?;
    let room = 8.0;
    let area = kurbo::Rect::new(
        bounds.x - room,
        bounds.y - room,
        bounds.x + bounds.width + room,
        bounds.y + bounds.height + room,
    );
    let options = Options {
        area: Some(area),
        ..options(loaded)
    };
    let list = list(loaded, &canvas, &options, text);
    let area = list.area;
    if area.is_zero_area() {
        return None;
    }
    let scale = (THUMBNAIL.0 / area.width()).min(THUMBNAIL.1 / area.height());
    paint(&list, scale).ok().map(|picture| brush(&picture))
}

/// Takes requests until the window is gone, and sends back what came of
/// each. Every window has a worker of its own, so that one window's work
/// does not wait behind another's reading.
pub async fn run(proxy: MessageProxy<Reply>, mut requests: UnboundedReceiver<Request>) {
    while let Some(request) = requests.recv().await {
        let reply = match request {
            Request::Choose(purpose, dialog) => {
                // The dialog is waited on beside the rest, not ahead of it.
                let proxy = proxy.clone();
                xilem::tokio::spawn(async move {
                    let _ = proxy.message(Reply::Chosen(purpose, dialog.await));
                });
                continue;
            }
            Request::Wait(after) => {
                // By a timer of the runtime's, which is given up when the
                // program ends. A thread put to sleep is not: the runtime
                // waits for every such thread before it goes, so that
                // quitting within a minute of a change left the program
                // hung, its window gone, until the minute was up (the
                // owner, 5 December 2026).
                let proxy = proxy.clone();
                xilem::tokio::spawn(async move {
                    xilem::tokio::time::sleep(after).await;
                    let _ = proxy.message(Reply::Waited);
                });
                continue;
            }
            Request::AskWhere(suggested, folder) => {
                let proxy = proxy.clone();
                xilem::tokio::spawn(async move {
                    let chosen = ask_where(suggested, folder).await;
                    let _ = proxy.message(Reply::Chosen(Purpose::SaveAs, chosen));
                });
                continue;
            }
            work => {
                match spawn_blocking(move || carry_out(work, &FONTS)).await {
                    Ok(Some(reply)) => reply,
                    Ok(None) => continue,
                    // The work panicked. Say so in place of the answer.
                    Err(error) => Reply::Exported(Err(format!("the work failed: {error}"))),
                }
            }
        };
        if proxy.message(reply).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use diagrand_corpus::repository_document;

    use super::*;

    fn flow() -> Loaded {
        read(&repository_document("features/flow.graffle")).unwrap()
    }

    #[test]
    fn every_layer_of_a_canvas_is_pictured_on_the_same_region() {
        // The first canvas of the flow document, made to have no page of
        // its own: it is then as large as what is on it. Its layer "Notes"
        // holds one small thing far to the right, and "Flow" all the rest;
        // and a third layer is added with nothing on it at all.
        let mut loaded = flow();
        let mut document = Document::clone(&loaded.document);
        {
            let canvas = Arc::make_mut(&mut document.canvases[0]);
            canvas.set_sizing(CanvasSizing::Flexible);
            canvas
                .layers
                .insert(0, Arc::new(diagrand_model::Layer::new("Empty")));
        }
        loaded.document = Arc::new(document);
        let mut text = ShapeText::with_system_fonts();
        let drawn = draw(&loaded, 0, false, true, &mut text).unwrap();
        let sizes: Vec<(u32, u32)> = drawn
            .thumbnails
            .iter()
            .map(|thumbnail| {
                let image = &thumbnail.as_ref().expect("a picture of every layer").image;
                (image.width, image.height)
            })
            .collect();
        // Three layers, three pictures, all of one size: each shows the
        // whole of what the canvas holds, with its own layer's part drawn.
        assert_eq!(sizes.len(), 3);
        assert!(sizes.iter().all(|size| *size == sizes[0]), "{sizes:?}");
        // The layer with nothing on it is that region, blank: nothing in it
        // but the page's white. (Along the edge a pixel may be part page.)
        let blank = &drawn.thumbnails[0].as_ref().unwrap().image;
        let (width, height) = (blank.width as usize, blank.height as usize);
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let at = (y * width + x) * 4;
                assert_eq!(blank.data.data()[at..at + 4], [255, 255, 255, 255]);
            }
        }
        // The canvas in the window shows that same region, whichever of
        // its layers are hidden: hiding the one with nearly everything on
        // it does not shrink the canvas to what is left.
        let all_showing = drawn.picture.area;
        let mut document = Document::clone(&loaded.document);
        Arc::make_mut(&mut Arc::make_mut(&mut document.canvases[0]).layers[2]).visible = false;
        let hidden = Loaded {
            document: Arc::new(document),
            ..loaded.clone()
        };
        let with_one_hidden = draw(&hidden, 0, false, true, &mut text).unwrap();
        assert_eq!(with_one_hidden.picture.area, all_showing);
        assert!(with_one_hidden.picture.items.len() < drawn.picture.items.len());
        assert!(all_showing.width() > 500.0, "{all_showing:?}");
        // The note is on the right of the region in its layer's picture,
        // as it is on the canvas: and not in the middle, as it was when
        // the picture was of that layer's own extent.
        let notes = &drawn.thumbnails[1].as_ref().unwrap().image;
        let (width, height) = (notes.width as usize, notes.height as usize);
        let marked: Vec<usize> = (0..width * height)
            .filter(|at| notes.data.data()[at * 4..at * 4 + 3] != [255, 255, 255])
            // Not the edge, where a pixel may be part page.
            .filter(|at| (1..height - 1).contains(&(at / width)))
            .map(|at| at % width)
            .filter(|x| (1..width - 1).contains(x))
            .collect();
        assert!(!marked.is_empty(), "the note is drawn");
        assert!(marked.iter().all(|x| *x > width / 2), "{marked:?}");
    }

    #[test]
    fn a_document_is_read_and_its_canvases_exported() {
        let loaded = flow();
        assert_eq!(loaded.name, "flow.graffle");
        assert_eq!(loaded.document.canvases.len(), 2);
        let mut text = ShapeText::with_system_fonts();

        let directory =
            std::env::temp_dir().join(format!("diagrand-app-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let kind = |format: Format| Exporting {
            format,
            ..Exporting::default()
        };
        for (name, format, start) in [
            ("legend.png", Format::Png, &b"\x89PNG"[..]),
            ("legend.svg", Format::Svg, b"<svg"),
            ("legend.PDF", Format::Pdf, b"%PDF"),
        ] {
            let to = directory.join(name);
            let written = export(&loaded, 1, &to, &kind(format), &mut text).unwrap();
            assert_eq!(written, std::slice::from_ref(&to));
            assert!(std::fs::read(&to).unwrap().starts_with(start), "{name}");
        }
        // A canvas that is not there is refused, and so is the document's
        // own name.
        assert!(
            export(
                &loaded,
                9,
                &directory.join("ninth.png"),
                &Exporting::default(),
                &mut text
            )
            .is_err()
        );
        assert!(!directory.join("ninth.png").exists());
        let copy = directory.join("copy.graffle");
        std::fs::copy(repository_document("features/flow.graffle"), &copy).unwrap();
        let copied = read(&copy).unwrap();
        let before = std::fs::read(&copy).unwrap();
        assert!(export(&copied, 0, &copy, &Exporting::default(), &mut text).is_err());
        assert_eq!(std::fs::read(&copy).unwrap(), before);

        // As XML: the whole document, one flat file, read back the same
        // (the owner's wish, 4 December 2026).
        let xml = directory.join("as-xml.graffle");
        let written = export(&loaded, 0, &xml, &kind(Format::Xml), &mut text).unwrap();
        assert_eq!(written, std::slice::from_ref(&xml));
        let file = diagrand_format::graffle::read_graffle_file(&xml).unwrap();
        assert_eq!(file.form, diagrand_format::graffle::Form::FLAT_XML);
        assert!(std::fs::read(&xml).unwrap().starts_with(b"<?xml"));
        let again = read(&xml).unwrap();
        assert_eq!(
            again.document.canvases.len(),
            loaded.document.canvases.len()
        );
        // A document with a picture in it cannot be: a flat file has no
        // room for one.
        let mut session = diagrand_engine::session::Session::new(Document::clone(&loaded.document));
        let earth = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../diagrand-engine/assets/earth.jpg"),
        )
        .unwrap();
        session
            .apply(&diagrand_engine::session::Command::SetImage {
                canvas: 0,
                graphics: vec![1],
                image: Some(diagrand_engine::session::NewImage {
                    extension: "jpg".to_owned(),
                    bytes: Arc::new(earth),
                }),
            })
            .unwrap();
        let pictured = Loaded {
            document: session.document().clone(),
            ..Loaded::clone(&loaded)
        };
        let refused = directory.join("pictured.graffle");
        assert!(export(&pictured, 0, &refused, &kind(Format::Xml), &mut text).is_err());
        assert!(!refused.exists());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_whole_document_is_exported_as_pages_or_as_files_in_a_folder() {
        let loaded = flow();
        let mut text = ShapeText::with_system_fonts();
        let directory =
            std::env::temp_dir().join(format!("diagrand-app-export-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let whole = |format: Format, paged: bool| Exporting {
            format,
            whole: true,
            paged,
            ..Exporting::default()
        };

        // As PDF, one file with a page to each canvas: longer than either
        // canvas alone, and the same whichever canvas is showing.
        let alone = directory.join("alone.pdf");
        let one = Exporting {
            format: Format::Pdf,
            ..Exporting::default()
        };
        export(&loaded, 0, &alone, &one, &mut text).unwrap();
        let paged = directory.join("paged.pdf");
        let written = export(&loaded, 1, &paged, &whole(Format::Pdf, true), &mut text).unwrap();
        assert_eq!(written, std::slice::from_ref(&paged));
        let pages = std::fs::read(&paged).unwrap();
        assert!(pages.starts_with(b"%PDF"));
        assert!(pages.len() > std::fs::read(&alone).unwrap().len());
        assert!(!whole(Format::Pdf, true).makes_folder(2));

        // Otherwise a folder, made for them, with a file to each canvas
        // named for it.
        let names = file_names(&loaded.document, "png");
        assert_eq!(names.len(), 2);
        assert_ne!(names[0], names[1]);
        for (format, paged, start) in [
            (Format::Png, true, &b"\x89PNG"[..]),
            (Format::Pdf, false, b"%PDF"),
        ] {
            let how = whole(format, paged);
            assert!(how.makes_folder(2));
            assert!(!how.makes_folder(1), "one canvas needs no folder");
            let folder = directory.join(format!("all-{}", format.extension()));
            let written = export(&loaded, 0, &folder, &how, &mut text).unwrap();
            let expected: Vec<_> = file_names(&loaded.document, format.extension())
                .into_iter()
                .map(|name| folder.join(name))
                .collect();
            assert_eq!(written, expected);
            for file in &written {
                assert!(std::fs::read(file).unwrap().starts_with(start), "{file:?}");
            }
        }
        // Where a file has the folder's name, nothing is written and the
        // file is as it was.
        let before = std::fs::read(&alone).unwrap();
        assert!(export(&loaded, 0, &alone, &whole(Format::Png, true), &mut text).is_err());
        assert_eq!(std::fs::read(&alone).unwrap(), before);

        // The size the sheet shows is the size of the file there would be.
        let shown = preview(&loaded, 0, &whole(Format::Pdf, true), &mut text).unwrap();
        assert_eq!(shown.bytes, Some(pages.len() as u64));
        let shown = preview(&loaded, 0, &one, &mut text).unwrap();
        assert_eq!(shown.bytes, Some(before.len() as u64));
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn the_files_of_canvases_have_names_a_folder_can_hold() {
        let mut document = Document::new();
        document.canvases.clear();
        let first = flow().document.canvases[0].clone();
        for name in ["a/b: c", "", "A-b- c", "..hidden", "a/b: c"] {
            let mut canvas = Canvas::clone(&first);
            canvas.name = name.to_owned();
            document.canvases.push(Arc::new(canvas));
        }
        let names = file_names(&document, "svg");
        assert_eq!(names[0], "a-b- c.svg");
        assert_eq!(names[1], "Canvas 2.svg");
        // Told apart whether or not the file system minds capitals.
        assert_eq!(names[2], "A-b- c 3.svg");
        assert_eq!(names[3], "hidden.svg");
        assert_eq!(names[4], "a-b- c 5.svg");

        assert_eq!(
            ending_in("/tmp/my.diagram".into(), "png"),
            Path::new("/tmp/my.diagram.png")
        );
        assert_eq!(
            ending_in("/tmp/a.PNG".into(), "png"),
            Path::new("/tmp/a.PNG")
        );
        assert_eq!(ending_in("/tmp/a".into(), "pdf"), Path::new("/tmp/a.pdf"));
        assert_eq!(Format::of(Path::new("a.SVG")), Some(Format::Svg));
        assert_eq!(Format::of(Path::new("a.txt")), None);
        assert_eq!(size_text(812), "812 bytes");
        assert_eq!(size_text(40_640), "40.6 kB");
        assert_eq!(size_text(3_250_000), "3.2 MB");
    }

    #[test]
    fn what_cannot_be_read_says_why() {
        let missing = read(Path::new("/no/such/document.graffle"));
        assert!(missing.err().unwrap().contains("cannot open"));
    }

    #[test]
    fn a_canvas_is_drawn_with_a_small_picture_of_each_layer() {
        let loaded = flow();
        let mut text = ShapeText::with_system_fonts();
        let canvas = &loaded.document.canvases[0];
        let drawn = draw(&loaded, 0, true, true, &mut text).unwrap();
        // Nothing is left for the screen to blur.
        assert!(
            !drawn
                .picture
                .items
                .iter()
                .any(|item| matches!(item, diagrand_render::Item::PushShadow { .. }))
        );
        assert_eq!(drawn.thumbnails.len(), canvas.layers.len());
        for thumbnail in &drawn.thumbnails {
            let image = &thumbnail.as_ref().unwrap().image;
            // An 800 by 600 page fits the box exactly.
            assert_eq!((image.width, image.height), (96, 72));
            assert_eq!(image.data.data().len(), 96 * 72 * 4);
        }
        // Two layers with different things on them make different pictures.
        if let [Some(first), Some(second), ..] = drawn.thumbnails.as_slice() {
            assert_ne!(first.image.data.data(), second.image.data.data());
        }

        // Asked for without, there are none; and a canvas that is not there
        // is not drawn.
        let plain = draw(&loaded, 0, false, false, &mut text).unwrap();
        assert!(plain.thumbnails.is_empty());
        assert!(draw(&loaded, 7, false, false, &mut text).is_none());
    }

    #[test]
    fn requests_are_carried_out_and_answered() {
        let text = Type::default();
        let document = Arc::new(flow());
        let reply = carry_out(
            Request::Draw {
                document: document.clone(),
                serial: 5,
                canvas: 1,
                grid: false,
                thumbnails: false,
            },
            &text,
        );
        assert!(matches!(
            reply,
            Some(Reply::Drawn {
                serial: 5,
                canvas: 1,
                drawn: Some(_)
            })
        ));
        let reply = carry_out(Request::Open("/no/such/document.graffle".into()), &text);
        assert!(matches!(reply, Some(Reply::Opened(Err(_)))));
        assert_eq!(format!("{:?}", reply.unwrap()).lines().count(), 1);
        let reply = carry_out(
            Request::Export {
                document,
                canvas: 0,
                to: "/no/such/folder/picture.png".into(),
                how: Exporting::default(),
            },
            &text,
        );
        assert!(matches!(reply, Some(Reply::Exported(Err(_)))));
        // Waiting on a dialog is not work.
        let dialog: Dialog = Box::pin(async { None });
        assert!(carry_out(Request::Choose(Purpose::Open, dialog), &text).is_none());
    }
}
