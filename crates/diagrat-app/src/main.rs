//! The diagrat application.
//!
//! So far a viewer: it opens a document, shows a canvas that can be dragged
//! about and magnified, and exports a picture of it. Everything it shows
//! comes from the same display list the command-line tool draws from.

mod canvas;
mod replay;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use diagrat_format::graffle::read_graffle_file;
use diagrat_model::Document;
use diagrat_render::{
    DisplayList, DocumentImages, Options, ShapeText, build_with, to_pdf, to_png, to_svg,
};
use xilem::core::one_of::Either;
use xilem::view::{FlexExt as _, flex_col, flex_row, label, text_button};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

use crate::canvas::{ViewCommand, ZOOM_STEP, diagram};

/// How finely shadows are painted for the screen, in pixels to the point.
const SHADOW_SCALE: f64 = 3.0;

/// How finely a PNG is exported, in pixels to the point.
const EXPORT_SCALE: f64 = 2.0;

/// The kinds of document diagrat opens.
const DOCUMENT_KINDS: [&str; 3] = ["graffle", "gstencil", "gtemplate"];

/// One open document, as the window sees it.
struct Open {
    name: String,
    path: PathBuf,
    document: Document,
    /// The files the document carries: its images.
    resources: BTreeMap<String, Vec<u8>>,
    /// Which canvas is showing.
    canvas: usize,
    /// The picture of each canvas, once it has been asked for.
    pictures: Vec<Option<Arc<DisplayList>>>,
}

impl Open {
    fn read(path: &Path) -> Result<Self, String> {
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
        Ok(Self {
            name,
            path: path.to_owned(),
            pictures: vec![None; loaded.document.canvases.len()],
            document: loaded.document,
            resources: file.resources,
            canvas: 0,
        })
    }

    /// The picture of the canvas that is showing, as the document has it:
    /// shadows and all.
    fn draw(&self, options: &Options, text: &mut ShapeText) -> DisplayList {
        let mut images = DocumentImages::new(&self.resources);
        build_with(
            &self.document.canvases[self.canvas],
            options,
            text,
            &mut images,
        )
    }

    /// The picture of the canvas that is showing, for the screen.
    fn picture(&mut self, text: &mut ShapeText) -> Arc<DisplayList> {
        if let Some(picture) = &self.pictures[self.canvas] {
            return picture.clone();
        }
        // The screen's renderer is not asked to blur.
        // The screen shows the grid; an exported picture does not.
        let options = Options {
            grid: true,
            ..Options::default()
        };
        let picture = Arc::new(
            self.draw(&options, text)
                .with_shadows_as_images(SHADOW_SCALE),
        );
        self.pictures[self.canvas] = Some(picture.clone());
        picture
    }

    /// Writes a picture of the canvas that is showing. The kind of picture
    /// is told from the end of the name.
    fn export(&self, to: &Path, text: &mut ShapeText) -> Result<(), String> {
        let extension = to
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase);
        if to.canonicalize().ok() == self.path.canonicalize().ok() {
            return Err("the picture would be written over the document itself".into());
        }
        let list = self.draw(&Options::default(), text);
        let bytes = match extension.as_deref() {
            Some("png") => to_png(&list, EXPORT_SCALE).map_err(|error| error.to_string())?,
            Some("svg") => to_svg(&list).into_bytes(),
            Some("pdf") => to_pdf(&list).map_err(|error| error.to_string())?,
            _ => return Err("the name must end in .png, .svg or .pdf".into()),
        };
        std::fs::write(to, bytes).map_err(|error| format!("cannot write {}: {error}", to.display()))
    }
}

/// The window's state.
struct App {
    open: Option<Open>,
    text: ShapeText,
    /// The magnification the canvas reports.
    zoom: f64,
    /// The last thing asked of the view, numbered so that asking again
    /// counts as new.
    command: (u64, ViewCommand),
    /// What the last thing done came to, if it is worth saying.
    message: Option<String>,
}

impl App {
    fn new() -> Self {
        Self {
            open: None,
            text: ShapeText::with_system_fonts(),
            zoom: 1.0,
            command: (0, ViewCommand::Fit),
            message: None,
        }
    }

    fn load(&mut self, path: &Path) {
        match Open::read(path) {
            Ok(open) => {
                self.open = Some(open);
                self.message = None;
            }
            Err(message) => self.message = Some(message),
        }
    }

    fn ask(&mut self, command: ViewCommand) {
        self.command = (self.command.0 + 1, command);
    }

    /// Asks which document to open, and opens it.
    fn choose_document(&mut self) {
        let chosen = rfd::FileDialog::new()
            .set_title("Open a document")
            .add_filter("OmniGraffle documents", &DOCUMENT_KINDS)
            .pick_file();
        if let Some(path) = chosen {
            self.load(&path);
        }
    }

    /// Asks where to write a picture of the canvas, and writes it.
    fn choose_export(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        let stem = Path::new(&open.name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "diagram".into());
        let chosen = rfd::FileDialog::new()
            .set_title("Export the canvas")
            .set_file_name(format!("{stem}.png"))
            .add_filter("PNG picture", &["png"])
            .add_filter("SVG picture", &["svg"])
            .add_filter("PDF document", &["pdf"])
            .save_file();
        if let Some(path) = chosen {
            self.message = Some(match open.export(&path, &mut self.text) {
                Ok(()) => format!("exported to {}", path.display()),
                Err(message) => format!("not exported: {message}"),
            });
        }
    }
}

fn view(app: &mut App) -> impl WidgetView<App> + use<> {
    let message = app.message.clone();
    let Some(open) = &mut app.open else {
        // Nothing is open: say so, and offer to open something.
        return Either::A(flex_col((
            label(message.unwrap_or_else(|| "No document is open.".into())),
            text_button("Open…", App::choose_document),
        )));
    };
    let picture = open.picture(&mut app.text);
    let canvas = &open.document.canvases[open.canvas];

    let canvases: Vec<_> = open
        .document
        .canvases
        .iter()
        .enumerate()
        .map(|(index, canvas)| {
            let mark = if index == open.canvas { "▸ " } else { "   " };
            let title = if canvas.name.is_empty() {
                format!("{mark}Canvas {}", index + 1)
            } else {
                format!("{mark}{}", canvas.name)
            };
            text_button(title, move |app: &mut App| {
                if let Some(open) = &mut app.open {
                    open.canvas = index;
                }
            })
        })
        .collect();
    let layers: Vec<_> = canvas
        .layers
        .iter()
        .map(|layer| {
            let mark = if layer.visible { "●" } else { "○" };
            label(format!("{mark} {}", layer.name))
        })
        .collect();
    let sidebar = flex_col((label("Canvases"), canvases, label("Layers"), layers));

    let size = picture.area;
    let left_out = {
        let omissions = &picture.omissions;
        omissions.unknown_shapes.len()
            + omissions.images.len()
            + omissions.fills.len()
            + omissions.strokes.len()
            + omissions.texts.len()
    };
    let mut status = format!(
        "{} — {:.0} × {:.0} pt — {:.0}%",
        open.name,
        size.width(),
        size.height(),
        app.zoom * 100.0
    );
    if left_out > 0 {
        status.push_str(&format!(
            " — {left_out} objects not drawn as the document asks"
        ));
    }
    if let Some(message) = message {
        status.push_str(" — ");
        status.push_str(&message);
    }

    let toolbar = flex_row((
        text_button("Open…", App::choose_document),
        text_button("Export…", App::choose_export),
        text_button("−", |app: &mut App| {
            app.ask(ViewCommand::ZoomBy(1.0 / ZOOM_STEP));
        }),
        text_button("+", |app: &mut App| app.ask(ViewCommand::ZoomBy(ZOOM_STEP))),
        text_button("Actual size", |app: &mut App| {
            app.ask(ViewCommand::ActualSize);
        }),
        text_button("Fit", |app: &mut App| app.ask(ViewCommand::Fit)),
        label(status),
    ));

    Either::B(flex_row((
        sidebar,
        flex_col((
            toolbar,
            diagram(picture, app.command, |app: &mut App, zoom| app.zoom = zoom).flex(1.0),
        ))
        .flex(1.0),
    )))
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let path = arguments.next().map(PathBuf::from);
    if arguments.next().is_some() || path.as_deref().is_some_and(|path| path.starts_with("-")) {
        eprintln!("usage: diagrat-app [FILE]");
        eprintln!("FILE is a .graffle, .gstencil or .gtemplate document");
        return ExitCode::from(2);
    }
    let mut app = App::new();
    let mut title = "diagrat".to_owned();
    if let Some(path) = path {
        app.load(&path);
        match &app.open {
            Some(open) => title = format!("{} — diagrat", open.name),
            None => {
                // A document named on the command line that cannot be
                // opened is an error there, not a window saying so.
                eprintln!("error: {}", app.message.unwrap_or_default());
                return ExitCode::from(1);
            }
        }
    }
    match run(app, title) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: the window could not be opened: {error}");
            ExitCode::from(1)
        }
    }
}

fn run(app: App, title: String) -> Result<(), EventLoopError> {
    Xilem::new_simple(app, view, WindowOptions::new(title)).run_in(EventLoop::with_user_event())
}

#[cfg(test)]
mod tests {
    use diagrat_corpus::repository_document;

    use super::*;

    #[test]
    fn a_document_is_opened_and_its_canvases_exported() {
        let mut open = Open::read(&repository_document("features/flow.graffle")).unwrap();
        assert_eq!(open.name, "flow.graffle");
        assert_eq!(open.document.canvases.len(), 2);
        let mut text = ShapeText::with_system_fonts();

        // A picture is made once for each canvas and kept.
        let first = open.picture(&mut text);
        assert!(Arc::ptr_eq(&first, &open.picture(&mut text)));
        open.canvas = 1;
        assert!(!Arc::ptr_eq(&first, &open.picture(&mut text)));

        let directory =
            std::env::temp_dir().join(format!("diagrat-app-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        for (name, start) in [
            ("legend.png", &b"\x89PNG"[..]),
            ("legend.svg", b"<svg"),
            ("legend.PDF", b"%PDF"),
        ] {
            let to = directory.join(name);
            open.export(&to, &mut text).unwrap();
            assert!(std::fs::read(&to).unwrap().starts_with(start), "{name}");
        }
        // A name that says no kind of picture is refused, and so is the
        // document's own.
        assert!(open.export(&directory.join("legend"), &mut text).is_err());
        assert!(
            open.export(&directory.join("legend.txt"), &mut text)
                .is_err()
        );
        let copy = directory.join("copy.graffle");
        std::fs::copy(repository_document("features/flow.graffle"), &copy).unwrap();
        let copied = Open::read(&copy).unwrap();
        let before = std::fs::read(&copy).unwrap();
        assert!(copied.export(&copy, &mut text).is_err());
        assert_eq!(std::fs::read(&copy).unwrap(), before);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn what_cannot_be_opened_says_why() {
        let missing = Open::read(Path::new("/no/such/document.graffle"));
        assert!(missing.err().unwrap().contains("cannot open"));
        let mut app = App::new();
        app.load(Path::new("/no/such/document.graffle"));
        assert!(app.open.is_none() && app.message.is_some());
    }
}
