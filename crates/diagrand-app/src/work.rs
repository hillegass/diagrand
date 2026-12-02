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
use diagrand_format::graffle::{
    Container, Form, GraffleFile, read_graffle_file, write_graffle_file,
};
use diagrand_model::{Canvas, CanvasSizing, Document, Size};
use diagrand_render::{
    Colors, DisplayList, DocumentImages, Options, Picture, ShapeText, build_with, paint, to_pdf,
    to_png, to_svg,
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
/// with the document's own colour spaces.
fn options(loaded: &Loaded) -> Options {
    Options {
        colors: Colors::of(&loaded.document),
        ..Options::default()
    }
}

fn list(loaded: &Loaded, canvas: &Canvas, options: &Options, text: &mut ShapeText) -> DisplayList {
    let mut images = DocumentImages::new(&loaded.file.resources);
    build_with(canvas, options, text, &mut images)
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

/// A small picture of one layer of a canvas, on the canvas's own page.
fn thumbnail(
    loaded: &Loaded,
    canvas: &Canvas,
    layer: usize,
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
    let list = list(loaded, &alone, &options(loaded), text);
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
    let options = Options {
        grid,
        ..options(loaded)
    };
    let picture =
        Arc::new(list(loaded, canvas, &options, text).with_shadows_as_images(SHADOW_SCALE));
    let thumbnails = if thumbnails {
        (0..canvas.layers.len())
            .map(|layer| {
                (layer < MOST_THUMBNAILS)
                    .then(|| thumbnail(loaded, canvas, layer, text))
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

/// Writes a picture of one canvas. The kind of picture is told from the end
/// of the name.
pub fn export(
    loaded: &Loaded,
    canvas: usize,
    to: &Path,
    text: &mut ShapeText,
) -> Result<(), String> {
    let extension = to
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    let own = loaded
        .path
        .as_ref()
        .and_then(|path| path.canonicalize().ok());
    if own.is_some() && to.canonicalize().ok() == own {
        return Err("the picture would be written over the document itself".into());
    }
    let canvas = loaded
        .document
        .canvases
        .get(canvas)
        .ok_or("there is no such canvas")?;
    let list = list(loaded, canvas, &options(loaded), text);
    let bytes = match extension.as_deref() {
        Some("png") => to_png(&list, EXPORT_SCALE).map_err(|error| error.to_string())?,
        Some("svg") => to_svg(&list).into_bytes(),
        Some("pdf") => to_pdf(&list).map_err(|error| error.to_string())?,
        _ => return Err("the name must end in .png, .svg or .pdf".into()),
    };
    std::fs::write(to, bytes).map_err(|error| format!("cannot write {}: {error}", to.display()))
}

/// Writes a document back to the file it came from, in the form it came
/// in. A picture of the document that came with the file is left out, since
/// it would now show something else.
pub fn save(loaded: &Loaded) -> Result<(), String> {
    let file = file_for(&loaded.file, &loaded.document);
    if file.form.container == Container::Package {
        return Err(format!(
            "{} is a package, and Diagrand cannot write packages yet",
            loaded.name
        ));
    }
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
    let mut document = Document::new();
    document.creator = Some(CREATOR.to_owned());
    document.modifier = Some(CREATOR.to_owned());
    let canvas = Arc::make_mut(&mut document.canvases[0]);
    canvas.name = "Canvas 1".to_owned();
    canvas.size = Some(Size::new(NEW_CANVAS.0, NEW_CANVAS.1));
    canvas.sizing = CanvasSizing::Fixed;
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

/// The name new documents give as their creator.
const CREATOR: &str = "Diagrand";

/// Asks where a document is to be saved, by the system's dialog, and waits
/// for the answer: `None` if it was dismissed. A name with no ending is
/// given a document's.
async fn ask_where(suggested: String) -> Option<PathBuf> {
    let chosen = rfd::AsyncFileDialog::new()
        .set_title("Save the document")
        .add_filter("OmniGraffle document", &["graffle"])
        .set_file_name(suggested)
        .save_file()
        .await?;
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
}

/// What is asked before a document with changes that are not saved is let
/// go: whether to save them first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The document's name, to ask about it by.
    pub name: String,
}

/// What was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Save the changes, and then let the document go.
    Save,
    /// Let it go, changes and all.
    Discard,
    /// Keep it open after all.
    Cancel,
}

/// Puts the question to whoever is at the screen, and waits for the answer.
/// The system's own dialog asks it, wherever this is called from.
async fn ask(question: Question) -> Answer {
    const SAVE: &str = "Save";
    const DISCARD: &str = "Don’t Save";
    const CANCEL: &str = "Cancel";
    let answer = rfd::AsyncMessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(format!(
            "Do you want to save the changes made to {}?",
            question.name
        ))
        .set_description("Your changes will be lost if you don’t save them.")
        .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
            SAVE.to_owned(),
            DISCARD.to_owned(),
            CANCEL.to_owned(),
        ))
        .show()
        .await;
    // Some systems answer with the words on the button, some with which
    // of the three it was. A dialog that is dismissed cancels.
    match answer {
        rfd::MessageDialogResult::Yes => Answer::Save,
        rfd::MessageDialogResult::No => Answer::Discard,
        rfd::MessageDialogResult::Custom(words) if words == SAVE => Answer::Save,
        rfd::MessageDialogResult::Custom(words) if words == DISCARD => Answer::Discard,
        _ => Answer::Cancel,
    }
}

/// A file dialog that is open: it ends with the file chosen, or with none.
pub type Dialog = Pin<Box<dyn Future<Output = Option<PathBuf>> + Send>>;

/// Something the window asks for.
pub enum Request {
    /// Wait for a file dialog to be answered.
    Choose(Purpose, Dialog),
    /// Ask whether a document's changes are to be saved, and wait for the
    /// answer.
    Ask(Question),
    /// Ask where a document is to be saved, suggesting a name, and wait
    /// for the answer, which comes back as [`Reply::Chosen`] for
    /// [`Purpose::SaveAs`].
    AskWhere(String),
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
    },
    /// Write a document back to its file.
    Save { document: Arc<Loaded> },
}

/// What came of a request.
pub enum Reply {
    Chosen(Purpose, Option<PathBuf>),
    Answered(Answer),
    Opened(Result<Box<Loaded>, String>),
    Drawn {
        serial: u64,
        canvas: usize,
        drawn: Option<Drawn>,
    },
    Exported(Result<PathBuf, String>),
    /// The document that was written, as it stood when it was.
    Saved(Result<Arc<Document>, String>),
}

impl fmt::Debug for Reply {
    /// Says which reply it is and no more: a reply can hold a whole
    /// document.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Chosen(purpose, path) => write!(formatter, "Chosen({purpose:?}, {path:?})"),
            Self::Answered(answer) => write!(formatter, "Answered({answer:?})"),
            Self::Opened(Ok(loaded)) => write!(formatter, "Opened({:?})", loaded.path),
            Self::Opened(Err(message)) => write!(formatter, "Opened(Err({message:?}))"),
            Self::Drawn { serial, canvas, .. } => write!(formatter, "Drawn({serial}, {canvas})"),
            Self::Exported(result) => write!(formatter, "Exported({result:?})"),
            Self::Saved(Ok(_)) => write!(formatter, "Saved"),
            Self::Saved(Err(message)) => write!(formatter, "Saved(Err({message:?}))"),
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
        Request::Choose(..) | Request::Ask(..) | Request::AskWhere(..) => return None,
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
        } => Reply::Exported(
            text.with(|text| export(&document, canvas, &to, text))
                .map(|()| to),
        ),
        Request::Save { document } => {
            Reply::Saved(save(&document).map(|()| document.document.clone()))
        }
    })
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
            Request::AskWhere(suggested) => {
                let proxy = proxy.clone();
                xilem::tokio::spawn(async move {
                    let chosen = ask_where(suggested).await;
                    let _ = proxy.message(Reply::Chosen(Purpose::SaveAs, chosen));
                });
                continue;
            }
            Request::Ask(question) => {
                let proxy = proxy.clone();
                xilem::tokio::spawn(async move {
                    let _ = proxy.message(Reply::Answered(ask(question).await));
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
    fn a_document_is_read_and_its_canvases_exported() {
        let loaded = flow();
        assert_eq!(loaded.name, "flow.graffle");
        assert_eq!(loaded.document.canvases.len(), 2);
        let mut text = ShapeText::with_system_fonts();

        let directory =
            std::env::temp_dir().join(format!("diagrand-app-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        for (name, start) in [
            ("legend.png", &b"\x89PNG"[..]),
            ("legend.svg", b"<svg"),
            ("legend.PDF", b"%PDF"),
        ] {
            let to = directory.join(name);
            export(&loaded, 1, &to, &mut text).unwrap();
            assert!(std::fs::read(&to).unwrap().starts_with(start), "{name}");
        }
        // A name that says no kind of picture is refused, and so are a
        // canvas that is not there and the document's own name.
        assert!(export(&loaded, 0, &directory.join("legend"), &mut text).is_err());
        assert!(export(&loaded, 0, &directory.join("legend.txt"), &mut text).is_err());
        assert!(export(&loaded, 9, &directory.join("ninth.png"), &mut text).is_err());
        assert!(!directory.join("ninth.png").exists());
        let copy = directory.join("copy.graffle");
        std::fs::copy(repository_document("features/flow.graffle"), &copy).unwrap();
        let copied = read(&copy).unwrap();
        let before = std::fs::read(&copy).unwrap();
        assert!(export(&copied, 0, &copy, &mut text).is_err());
        assert_eq!(std::fs::read(&copy).unwrap(), before);
        let _ = std::fs::remove_dir_all(&directory);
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
            },
            &text,
        );
        assert!(matches!(reply, Some(Reply::Exported(Err(_)))));
        // Waiting on a dialog is not work.
        let dialog: Dialog = Box::pin(async { None });
        assert!(carry_out(Request::Choose(Purpose::Open, dialog), &text).is_none());
    }
}
