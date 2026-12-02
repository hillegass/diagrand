//! The Diagrand application.
//!
//! It opens documents, each in a window of its own, shows a canvas that can
//! be dragged about and magnified, and exports a picture of it. Everything
//! it shows comes from the same display list the command-line tool draws
//! from. Editing has begun: each open document is a session of the engine's
//! (`diagrand_engine::session`), changed by the same commands the tool
//! issues, with undo, redo and saving.
//!
//! Whatever can be done is a [`Command`]. The menus, the keyboard shortcuts
//! and the buttons all run commands, so each thing is done in one place.
//! Reading, drawing and writing happen away from the window (`work`), which
//! hears of the result when it is ready.

mod canvas;
mod host;
mod replay;
mod ruler;
mod select;
mod work;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use diagrand_engine::properties;
use diagrand_engine::session::{
    Along, Axis, ChangeReport, Clip, Command as Change, Depth, LayerSetting, Session,
};
use diagrand_model::{Document, Graphic, GraphicKind, RulerScale};
use diagrand_ui_kit::{
    Binding, Entry, Item, KeyName, Menu, Shortcut, bindings, color_picker, focus_watch, menu_bar,
    shortcuts,
};
use kurbo::Vec2;
use xilem::core::one_of::Either;
use xilem::core::{MessageProxy, fork};
use xilem::dpi::LogicalPosition;
use xilem::masonry::layout::Length;
use xilem::masonry::properties::types::CrossAxisAlignment;
use xilem::style::Style as _;
use xilem::tokio::sync::Mutex;
use xilem::tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use xilem::view::{
    FlexExt as _, flex_col, flex_row, image, label, portal, sized_box, task, text_button,
    text_input, worker,
};
use xilem::winit::error::EventLoopError;
use xilem::{AppState, EventLoop, WidgetView, WindowId, WindowView, Xilem, window};

use crate::canvas::{LINE, Report, ViewCommand, ZOOM_STEP, diagram};
use crate::select::{Gesture, Mode};
use crate::work::{Answer, Drawn, Loaded, Purpose, Question, Reply, Request, THUMBNAIL};

/// The name of the program, as its menus and windows give it.
const NAME: &str = "Diagrand";

/// The kinds of document Diagrand opens.
const DOCUMENT_KINDS: [&str; 3] = ["graffle", "gstencil", "gtemplate"];

/// How wide the list of canvases and layers is, in pixels.
const SIDEBAR_WIDTH: f64 = 220.0;

/// How wide the inspector is, and each of its squares of colour.
const INSPECTOR_WIDTH: f64 = 290.0;
const SWATCH: f64 = 20.0;

/// The colours the inspector offers: white, greys and black, and a few of
/// the colours diagrams are drawn in.
const SWATCHES: [&str; 9] = [
    "#FFFFFF", "#D9D9D9", "#000000", "#F4CCCC", "#FCE5CD", "#FFF2CC", "#D9EAD3", "#CFE2F3",
    "#D9D2E9",
];

/// How many steps Shift makes of one, when moving the picture with the keys.
const LONG_STEP: f64 = 4.0;

/// The shapes the shape tool can be set to draw: what each is called in
/// the menu, and the name of its outline.
const SHAPES: [(&str, &str); 4] = [
    ("Rectangle", "Rectangle"),
    ("Rounded Rectangle", "RoundRect"),
    ("Circle", "Circle"),
    ("Diamond", "Diamond"),
];

/// How far aside each pasting is put from the last, in points.
const PASTE_STEP: f64 = 20.0;

/// How far an arrow key moves what is selected, in points, and how far
/// with the key that makes the step a long one.
const NUDGE: (f64, f64) = (1.0, 10.0);

/// Where the second window is put, and how far each one after it is moved
/// along and down, so that a new window does not hide the one before.
const CASCADE: (f64, f64) = (90.0, 30.0);

/// After this many windows the places begin again.
const CASCADE_LENGTH: usize = 10;

/// Something the program can be asked to do.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Command {
    /// Start a new document, in a window of its own unless this one is
    /// empty.
    New,
    Open,
    /// Save the document somewhere else, under another name.
    SaveAs,
    Export,
    ZoomIn,
    ZoomOut,
    ActualSize,
    Fit,
    /// Show or hide the grids of canvases that have one.
    Grid,
    Rulers,
    Sidebar,
    /// Move the view over the picture by so many steps across and down.
    Pan(f64, f64),
    /// An arrow key, with or without the key that makes its step a long
    /// one: what is selected is moved a little, or with nothing selected
    /// the view is moved over the picture.
    Arrow {
        across: f64,
        down: f64,
        long: bool,
    },
    PreviousCanvas,
    NextCanvas,
    Canvas(usize),
    Save,
    Undo,
    Redo,
    /// Delete what is selected.
    Delete,
    /// End the program, once every document with changes has been asked
    /// about.
    Quit,
    /// Take the tool that chooses and moves.
    Select,
    /// Take the tool that draws a shape of this outline.
    DrawShape(&'static str),
    /// Take the tool that draws a line.
    DrawLine,
    /// Take the tool that types words.
    WriteText,
    /// Take what is selected off the canvas, to be pasted.
    Cut,
    /// Take a copy of what is selected, to be pasted.
    Copy,
    /// Put on the canvas what was last cut or copied, in any window.
    Paste,
    /// Select everything on the canvas that may be changed.
    SelectAll,
    /// Make a copy of what is selected, a step aside.
    Duplicate,
    /// Move what is selected toward the front or the back.
    Order(Depth),
    /// Make one group of what is selected, or take groups apart.
    Group,
    Ungroup,
    /// Line up what is selected with the first of it.
    Align(Along),
    /// Space what is selected evenly, in a row or a column.
    Distribute(Axis),
    /// Add a layer to the canvas showing, or a canvas to the document; or
    /// take away the layer in hand, or the canvas showing.
    AddLayer,
    DeleteLayer,
    AddCanvas,
    DeleteCanvas,
    /// Do something to a layer of the canvas showing, counting from 0 at
    /// the front.
    Layer(usize, LayerDo),
    /// Move what is selected to a layer.
    MoveHere(usize),
    /// Show or hide the panel that says how what is selected is drawn.
    Inspector,
    /// Open the colour picker for a property in the inspector, or close
    /// it if it is the one open.
    Pick(&'static str),
    /// Give a property of what is selected a value, by the name the
    /// engine's table of properties has for it.
    Set(&'static str, Setting),
}

/// What can be done to a layer from the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayerDo {
    /// Take it in hand: new graphics go on it.
    Activate,
    /// Show what is on it, or hide it.
    Show(bool),
    /// Keep what is on it from being changed, or let it be.
    Lock(bool),
    /// Put it at a place among the layers, 0 being the front.
    Place(usize),
}

/// A value for a property, as the inspector gives one.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Setting {
    /// The value written out, as `diagrand set` takes it.
    To(&'static str),
    /// So much more than it is now, or with a negative number less.
    Step(f64),
    /// A colour: red, green, blue and how much of it shows.
    Color([u8; 4]),
}

/// What the keys are for. While letters are being typed anywhere, no key
/// runs a command by itself, and what would change the document under the
/// typing waits: on a Mac the system's menu bar takes a key before the
/// window sees it, so the menus must know.
#[derive(Debug, Clone, PartialEq)]
enum Keys {
    /// Nothing is being typed: keys run commands.
    Commands,
    /// Words are being typed over a shape on the canvas.
    Canvas,
    /// A field of the inspector or the sidebar is being typed in.
    Field(Field),
}

/// A field of the inspector that has the keys: which property it is for,
/// and what has been typed into it and not yet made of it, if anything.
#[derive(Debug, Clone, PartialEq)]
struct Field {
    name: &'static str,
    draft: Option<String>,
}

/// Where the menus are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuStyle {
    /// Along the top of each window, drawn by Diagrand.
    InWindow,
    /// In the system's menu bar.
    System,
}

impl MenuStyle {
    /// The system's menu bar where there is one. `DIAGRAND_MENUS=window`
    /// asks for the menus in the window regardless, to see them there.
    fn here() -> Self {
        let in_window = std::env::var_os("DIAGRAND_MENUS").is_some_and(|value| value == "window");
        if cfg!(target_os = "macos") && !in_window {
            Self::System
        } else {
            Self::InWindow
        }
    }
}

/// One open document, as its window sees it.
struct Open {
    loaded: Arc<Loaded>,
    /// Which canvas is showing.
    canvas: usize,
    /// Each canvas as last drawn, with the number of the drawing.
    drawn: Vec<Option<(u64, Drawn)>>,
    /// The number of the drawing each canvas was last asked for.
    asked: Vec<u64>,
    /// The document, open for changing. `loaded` holds it as it stands.
    session: Session,
    /// The document as it is in its file: as read, or as last saved.
    saved: Arc<Document>,
    /// The graphics that are selected, on the canvas that is showing.
    selection: Vec<i64>,
    /// The colours the document uses, for the inspector to offer: worked
    /// out when the document changes, not each time the window is built.
    colours: Vec<[u8; 4]>,
    /// Whether the small pictures of the layers are of the document as it
    /// was before a change.
    stale_thumbnails: bool,
    /// The document as something being tried would leave it: a shape
    /// while it is dragged, a colour under the pointer in the picker,
    /// words while they are typed over. `None` when nothing is being
    /// tried. It is only ever shown: `loaded` is always the document as
    /// the session has it, and is what is saved and what commands are
    /// worked out from.
    tried: Option<Arc<Document>>,
}

impl Open {
    /// The document as the window shows it: as what is being tried would
    /// leave it, if anything is, and otherwise as it is.
    fn shown(&self) -> &Arc<Document> {
        self.tried.as_ref().unwrap_or(&self.loaded.document)
    }

    /// Whether the document differs from what is in its file.
    fn edited(&self) -> bool {
        !Arc::ptr_eq(self.session.document(), &self.saved)
    }
}

/// What the system's menu bar tells the program.
#[derive(Debug)]
enum MenuMessage {
    /// The program is running, so the menus can be set up.
    Started,
    /// A command was chosen: its number.
    Chosen(usize),
}

/// One window: a document, or the offer to open one, and how it is being
/// looked at.
struct Win {
    id: WindowId,
    /// How many windows were opened before this one, which decides where on
    /// the screen it is put.
    place: usize,
    open: Option<Open>,
    /// Documents this window's worker has read that belong in windows of
    /// their own, because this one already has a document. The program
    /// collects them ([`App::settle`]).
    arrivals: Vec<Loaded>,
    /// Counts the things that change how a canvas is drawn: another
    /// document, the grid switched on or off. A drawing that comes back
    /// with an older number is for something no longer wanted.
    drawing: u64,
    /// The oldest drawing still worth showing. Usually the newest: what
    /// came before is of another document or another setting. While
    /// something is dragged it stays where the drag began, so that each
    /// drawing of the drag is shown as it comes, though the pointer has
    /// since moved on.
    accept_from: u64,
    /// How many drawings have been asked for and not yet come.
    in_flight: usize,
    /// Whether another drawing is wanted as soon as one comes back: asked
    /// for while a drag had one in hand already.
    again: bool,
    /// Where requests for work go, once the worker is there to take them.
    work: Option<UnboundedSender<Request>>,
    /// Requests made before it was.
    waiting: Vec<Request>,
    /// What is being worked on, to say so.
    busy: Option<&'static str>,
    /// The magnification the canvas reports.
    zoom: f64,
    /// The last thing asked of the view, numbered so that asking again
    /// counts as new.
    command: (u64, ViewCommand),
    /// What the last thing done came to, if it is worth saying.
    message: Option<String>,
    grid: bool,
    rulers: bool,
    sidebar: bool,
    /// Whether the panel that says how what is selected is drawn shows.
    inspector: bool,
    /// Whether the program has something cut or copied to paste.
    can_paste: bool,
    /// What the keys are for now: commands, or letters being typed.
    keys: Keys,
    /// The property whose colour picker is open in the inspector.
    picking: Option<&'static str>,
    /// The tool in hand, and the outline of the shapes the shape tool
    /// draws.
    tool: Mode,
    shape: &'static str,
    /// Where the document is being saved, while it is being saved
    /// somewhere it was not before: its place once that is done.
    saving_as: Option<PathBuf>,
    /// How far the window has got with closing, if it has been asked to
    /// close while its document has changes that are not saved.
    leaving: Option<Leaving>,
    /// Set when the window was asked to close and is staying open after
    /// all: the question was cancelled, or the document could not be
    /// saved. The program takes note and clears it.
    stays: bool,
}

/// The steps by which a window with changes not saved comes to close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Leaving {
    /// Whether to save has been asked, and not yet answered.
    Asked,
    /// The answer was to save, and the document is being written.
    Saving,
    /// Nothing more is in the way: the window is to be closed.
    Gone,
}

/// The commands chosen in the system's menu bar, as they arrive. Every
/// window listens, one at a time, so that closing a window does not leave
/// the menus unheard.
type MenuEvents = Arc<Mutex<UnboundedReceiver<usize>>>;

/// The program's state: its windows, and what is not any one window's.
struct App {
    running: bool,
    /// The windows, in the order they were opened. There is always one
    /// while the program runs.
    windows: Vec<Win>,
    /// How many windows have been opened in all.
    opened: usize,
    /// The window in front: the one the system's menus speak for.
    front: WindowId,
    menus: MenuStyle,
    menu_events: Option<MenuEvents>,
    /// Whether the program has got as far as running.
    started: bool,
    /// The commands in the system's menus, by number.
    system_commands: Vec<Command>,
    /// Whether the program has been asked to end and is asking about each
    /// document with changes in turn.
    quitting: bool,
    /// Set when the program is to end, for the event loop to see.
    ended: host::Ended,
    /// What was last cut or copied, in whichever window: every window
    /// pastes from it. It is the program's own, and not the system's:
    /// nothing is shared with other programs.
    clipboard: Option<Arc<Clip>>,
    /// How many times it has been pasted, which is how many steps aside
    /// the next pasting is put so as not to lie on the last. What was cut
    /// is first put back where it was; what was copied, one step aside.
    pastes: usize,
    #[cfg(target_os = "macos")]
    system_menus: Option<diagrand_ui_kit::NativeMenus>,
}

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
    fn new(menus: MenuStyle) -> Self {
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
            clipboard: None,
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
    fn connect_system_menus(&mut self) {
        let (sender, receiver) = xilem::tokio::sync::mpsc::unbounded_channel();
        self.menu_events = Some(Arc::new(Mutex::new(receiver)));
        self.system_menus = Some(diagrand_ui_kit::NativeMenus::new(NAME, move |index| {
            let _ = sender.send(index);
        }));
    }

    #[cfg(not(target_os = "macos"))]
    fn connect_system_menus(&mut self) {
        self.menus = MenuStyle::InWindow;
    }

    /// Puts the menus in the system's menu bar, if that is where they go
    /// and the program has started.
    fn show_system_menus(&mut self, menus: &[Menu<Command>]) {
        #[cfg(target_os = "macos")]
        if self.started
            && let Some(system) = &mut self.system_menus
        {
            self.system_commands = system.show(menus);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = menus;
    }

    fn win(&mut self, id: WindowId) -> Option<&mut Win> {
        self.windows.iter_mut().find(|win| win.id == id)
    }

    /// The window in front.
    fn front(&self) -> Option<&Win> {
        self.windows
            .iter()
            .find(|win| win.id == self.front)
            .or(self.windows.last())
    }

    /// Does in a window what a menu, a key or a button asked. A window that
    /// has gone is asked nothing.
    fn run(&mut self, id: WindowId, command: Command) {
        match command {
            Command::Quit => self.quit(),
            Command::New => {
                // An empty window takes the new document; one with a
                // document keeps it, and the new one gets its own.
                if let Some(win) = self.win(id) {
                    if win.open.is_none() {
                        win.show(work::fresh());
                    } else {
                        win.arrivals.push(work::fresh());
                    }
                }
                self.settle();
            }
            // What is cut or copied is the program's, for any window to
            // paste.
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
            _ => {
                if let Some(win) = self.win(id) {
                    win.run(command);
                }
            }
        }
    }

    /// Takes in what came of some work a window asked for.
    fn heard(&mut self, id: WindowId, reply: Reply) {
        if let Some(win) = self.win(id) {
            win.heard(reply);
        }
        self.leave();
        self.settle();
    }

    /// Closes the windows that have nothing more in the way of closing,
    /// and goes on with ending the program if that was asked: unless a
    /// window said it is staying, which calls the ending off.
    fn leave(&mut self) {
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
    fn quit(&mut self) {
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
    fn focused(&mut self, id: WindowId, focused: bool) {
        if focused && self.windows.iter().any(|win| win.id == id) {
            self.front = id;
        }
    }

    /// Gives each document that was read for a window which already had one
    /// a window of its own, looked at the way the window it came from is.
    fn settle(&mut self) {
        for index in 0..self.windows.len() {
            let from = &mut self.windows[index];
            let arrivals = std::mem::take(&mut from.arrivals);
            let (grid, rulers, sidebar) = (from.grid, from.rulers, from.sidebar);
            for loaded in arrivals {
                let mut win = Win::new(self.opened);
                self.opened += 1;
                (win.grid, win.rulers, win.sidebar) = (grid, rulers, sidebar);
                win.can_paste = self.clipboard.is_some();
                win.show(loaded);
                // A new window comes up in front.
                self.front = win.id;
                self.windows.push(win);
            }
        }
    }

    /// A window was asked to close. One whose document has changes that
    /// are not in its file asks first whether to save them, and closes when
    /// that is answered, if it is not cancelled.
    fn close(&mut self, id: WindowId) {
        if let Some(win) = self.win(id)
            && win.open.as_ref().is_some_and(Open::edited)
        {
            win.ask_before_leaving();
            return;
        }
        self.remove(id);
    }

    /// Closes a window. With the last one the program ends.
    fn remove(&mut self, id: WindowId) {
        self.windows.retain(|win| win.id != id);
        match self.windows.last() {
            None => self.running = false,
            Some(last) if self.front == id => self.front = last.id,
            Some(_) => {}
        }
    }
}

impl Win {
    /// A window with nothing in it.
    fn new(place: usize) -> Self {
        Self {
            id: WindowId::next(),
            place,
            open: None,
            arrivals: Vec::new(),
            drawing: 0,
            accept_from: 0,
            in_flight: 0,
            again: false,
            work: None,
            waiting: Vec::new(),
            busy: None,
            zoom: 1.0,
            command: (0, ViewCommand::Fit),
            message: None,
            grid: true,
            rulers: true,
            sidebar: true,
            inspector: true,
            can_paste: false,
            keys: Keys::Commands,
            picking: None,
            tool: Mode::Select,
            shape: SHAPES[0].1,
            saving_as: None,
            leaving: None,
            stays: false,
        }
    }

    /// Where on the screen the window is first put. `None` leaves the first
    /// window to the system.
    fn position(&self) -> Option<LogicalPosition<f64>> {
        (self.place > 0).then(|| {
            let step = ((self.place - 1) % CASCADE_LENGTH) as f64 * CASCADE.1;
            LogicalPosition::new(CASCADE.0 + step, CASCADE.0 + step)
        })
    }

    /// Asks for some work.
    fn send(&mut self, request: Request) {
        match &self.work {
            Some(work) => {
                // The worker lasts as long as the window; if it is gone the
                // program is closing.
                let _ = work.send(request);
            }
            None => self.waiting.push(request),
        }
    }

    /// Takes on the worker, and gives it what was asked before it came.
    fn employ(&mut self, work: UnboundedSender<Request>) {
        for request in self.waiting.drain(..) {
            let _ = work.send(request);
        }
        self.work = Some(work);
    }

    /// Shows a document that has been read.
    fn show(&mut self, mut loaded: Loaded) {
        let canvases = loaded.document.canvases.len();
        self.redraw();
        let session = Session::new(Document::clone(&loaded.document));
        loaded.document = session.document().clone();
        self.open = Some(Open {
            saved: session.document().clone(),
            session,
            selection: Vec::new(),
            colours: colours_of(&loaded.document),
            stale_thumbnails: false,
            tried: None,
            loaded: Arc::new(loaded),
            canvas: 0,
            drawn: vec![None; canvases],
            asked: vec![0; canvases],
        });
        self.message = None;
        self.want_drawing();
    }

    /// Asks for the canvas that is showing to be drawn, unless it has been
    /// or has been asked for.
    fn want_drawing(&mut self) {
        let drawing = self.drawing;
        let grid = self.grid;
        let Some(open) = &mut self.open else {
            return;
        };
        let canvas = open.canvas;
        let current = matches!(&open.drawn[canvas], Some((number, _)) if *number == drawing);
        if current || open.asked[canvas] == drawing {
            return;
        }
        // During a drag the pointer may move faster than a canvas can be
        // drawn. One drawing is in hand at a time: the next is asked for
        // when it comes back, and is then of wherever the drag has got to.
        if open.tried.is_some() && self.in_flight > 0 {
            self.again = true;
            return;
        }
        self.in_flight += 1;
        open.asked[canvas] = drawing;
        // What is drawn is what is shown: what is being tried, if anything.
        let document = match &open.tried {
            Some(tried) => Arc::new(Loaded {
                document: tried.clone(),
                ..Loaded::clone(&open.loaded)
            }),
            None => open.loaded.clone(),
        };
        let request = Request::Draw {
            document,
            serial: drawing,
            canvas,
            grid,
            // The small pictures of the layers do not change with the
            // grid, only with the document.
            thumbnails: open.drawn[canvas].is_none() || open.stale_thumbnails,
        };
        open.stale_thumbnails = false;
        self.send(request);
    }

    /// Changes the document. Says why if it cannot be done. Returns whether
    /// anything changed.
    fn change(&mut self, change: &Change) -> bool {
        self.carry_out(change).is_some()
    }

    /// Changes the document, and returns what was changed if anything was.
    fn carry_out(&mut self, change: &Change) -> Option<ChangeReport> {
        let open = self.open.as_mut()?;
        match open.session.apply(change) {
            Ok(report) if report.changes.is_empty() => None,
            Ok(report) => {
                self.message = None;
                self.changed();
                Some(report)
            }
            Err(error) => {
                self.message = Some(error.to_string());
                None
            }
        }
    }

    /// What is to be drawn has changed for good: the canvas showing is
    /// drawn again, and no drawing asked for before is of any use.
    fn redraw(&mut self) {
        self.drawing += 1;
        self.accept_from = self.drawing;
    }

    /// The command that does to the document what a gesture asks. `None`
    /// for one that only selects.
    fn command_for(canvas: usize, shape: &str, gesture: Gesture) -> Option<Change> {
        Some(match gesture {
            Gesture::Select(_) => return None,
            Gesture::AddShape { bounds } => Change::AddShape {
                canvas,
                shape: shape.to_owned(),
                bounds,
                name: None,
                text: None,
            },
            Gesture::AddLine { tail, head } => Change::DrawLine { canvas, tail, head },
            Gesture::SetText { graphic, text } => Change::Set {
                canvas,
                graphics: vec![graphic],
                property: "text".to_owned(),
                value: diagrand_engine::properties::Value::Text(text),
            },
            Gesture::AddText { at, text } => Change::AddText {
                canvas,
                at,
                size: None,
                text,
                name: None,
            },
            Gesture::Move { graphics, by } => Change::Move {
                canvas,
                graphics,
                by,
            },
            Gesture::Resize { graphic, bounds } => Change::ResizeByHand {
                canvas,
                graphic,
                bounds,
            },
            Gesture::MovePoint { line, point, to } => Change::MoveLinePoint {
                canvas,
                line,
                point,
                to,
            },
            Gesture::AddPoint { line, at } => Change::AddLinePoint { canvas, line, at },
            Gesture::SetEnd { line, head, to } => Change::SetLineEnd {
                canvas,
                line,
                head,
                to,
            },
            Gesture::SlideLabel { label, position } => Change::Set {
                canvas,
                graphics: vec![label],
                property: "label.position".to_owned(),
                value: diagrand_engine::properties::Value::Number(position),
            },
        })
    }

    /// Takes in news of a press of the pointer on the canvas.
    ///
    /// While something is dragged, the document is shown as the drag would
    /// leave it: the command is tried on a copy, and the canvas drawn from
    /// that. The session is not touched until the pointer is let go, when
    /// the command is carried out once, as one step to undo.
    fn pressed(&mut self, report: Report) {
        let shape = self.shape;
        let Some(open) = &mut self.open else {
            return;
        };
        let canvas = open.canvas;
        match report {
            Report::Done(Gesture::Select(graphics)) => open.selection = graphics,
            Report::Done(gesture) => {
                let was_trying = open.tried.take().is_some();
                let drew = matches!(
                    gesture,
                    Gesture::AddShape { .. } | Gesture::AddLine { .. } | Gesture::AddText { .. }
                );
                // Words typed with the text tool: it is put down after.
                let wrote = matches!(gesture, Gesture::SetText { .. });
                let report = Self::command_for(canvas, shape, gesture)
                    .and_then(|change| self.carry_out(&change));
                match report {
                    // What was drawn is selected, and the tool that drew it
                    // is put down: the next press chooses and moves.
                    Some(report) if drew => {
                        let made = report
                            .changes
                            .iter()
                            .filter(|change| change.property == "created")
                            .filter_map(|change| change.graphic)
                            .collect();
                        if let Some(open) = &mut self.open {
                            open.selection = made;
                        }
                        self.tool = Mode::Select;
                    }
                    Some(_) => {}
                    // Nothing came of it: show the document as it is.
                    None if was_trying => self.changed(),
                    None => {}
                }
                if wrote && self.tool == Mode::Text {
                    self.tool = Mode::Select;
                }
            }
            // Words are being typed on the canvas, or no longer are. (If
            // the keys have gone on to a field meanwhile, they stay its.)
            Report::Typing(true) => self.keys = Keys::Canvas,
            Report::Typing(false) => {
                if self.keys == Keys::Canvas {
                    self.keys = Keys::Commands;
                }
            }
            Report::Trying(gesture) => {
                let base = open.session.document().clone();
                let tried = gesture
                    .and_then(|gesture| Self::command_for(canvas, shape, gesture))
                    .and_then(|change| {
                        let mut scratch = Session::new(Document::clone(&base));
                        scratch.apply(&change).ok()?;
                        Some(scratch.document().clone())
                    });
                self.show_tried(tried);
            }
        }
    }

    /// Takes in the document as the session now has it: after a change, an
    /// undo or a redo. What is showing is drawn again.
    fn changed(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        let document = open.session.document().clone();
        open.loaded = Arc::new(Loaded {
            document,
            ..Loaded::clone(&open.loaded)
        });
        // A canvas may have been added or taken away: then no drawing
        // that was kept is of the canvas it was kept for.
        let canvases = open.loaded.document.canvases.len();
        if open.drawn.len() != canvases {
            open.drawn = vec![None; canvases];
            open.asked = vec![0; canvases];
            open.canvas = open.canvas.min(canvases - 1);
            open.selection.clear();
        }
        // What is selected may be gone, or on a layer that has been
        // hidden or locked, where nothing can be selected.
        let canvas = &open.loaded.document.canvases[open.canvas];
        let within_reach: Vec<i64> = canvas
            .layers
            .iter()
            .filter(|layer| layer.visible && !layer.locked)
            .flat_map(|layer| &layer.graphics)
            .map(|graphic| graphic.id)
            .collect();
        open.selection.retain(|id| within_reach.contains(id));
        open.colours = colours_of(&open.loaded.document);
        open.stale_thumbnails = true;
        open.tried = None;
        self.redraw();
        self.want_drawing();
    }

    fn ask(&mut self, command: ViewCommand) {
        self.command = (self.command.0 + 1, command);
    }

    fn turn_to(&mut self, canvas: usize) {
        if let Some(open) = &mut self.open
            && canvas < open.drawn.len()
            && canvas != open.canvas
        {
            open.canvas = canvas;
            // A selection is of one canvas.
            open.selection.clear();
            self.want_drawing();
        }
    }

    /// What is selected, all but labels: a label goes where its line
    /// goes, and is not moved, copied or arranged by itself.
    fn chosen(&self) -> Vec<i64> {
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let is_label = |id: &i64| {
            canvas
                .find(*id)
                .and_then(|graphic| graphic.as_shape())
                .is_some_and(|shape| shape.label_of.is_some())
        };
        open.selection
            .iter()
            .copied()
            .filter(|id| !is_label(id))
            .collect()
    }

    /// Whether keys are being typed as letters: into words on the canvas,
    /// or into a field of the inspector.
    fn is_typing(&self) -> bool {
        self.keys != Keys::Commands
    }

    /// The keys have come to a field of the inspector, or left it. What
    /// was typed into a field that is left is made of it.
    fn field_focus(&mut self, name: &'static str, inside: bool) {
        if inside {
            self.keys = Keys::Field(Field { name, draft: None });
        } else if matches!(&self.keys, Keys::Field(field) if field.name == name) {
            let left = std::mem::replace(&mut self.keys, Keys::Commands);
            if let Keys::Field(Field {
                draft: Some(draft), ..
            }) = left
            {
                self.set_as_typed(name, &draft);
            }
        }
    }

    /// Something was typed into a field of the inspector.
    fn field_typed(&mut self, name: &'static str, text: String) {
        self.keys = Keys::Field(Field {
            name,
            draft: Some(text),
        });
    }

    /// Return was pressed in a field of the inspector: what is in it is
    /// made of it. The field keeps the keys.
    fn field_entered(&mut self, name: &'static str, text: &str) {
        self.keys = Keys::Field(Field { name, draft: None });
        self.set_as_typed(name, text);
    }

    /// Gives a property of what is selected the value that was typed for
    /// it, if that is a value it can have, and says why not if it is not.
    fn set_as_typed(&mut self, name: &'static str, text: &str) {
        // Two fields are not of what is selected: the name of the canvas
        // showing, and that of the layer in hand.
        if let (Some(open), "canvas.name" | "layer.name") = (&self.open, name) {
            let canvas = open.canvas;
            let on = &open.loaded.document.canvases[canvas];
            let change = if name == "canvas.name" {
                Change::RenameCanvas {
                    canvas,
                    name: text.trim().to_owned(),
                }
            } else {
                Change::SetLayer {
                    canvas,
                    layer: on.active_layer.min(on.layers.len().saturating_sub(1)),
                    to: LayerSetting::Name(text.to_owned()),
                }
            };
            if !text.trim().is_empty() {
                self.change(&change);
            }
            return;
        }
        let Some(property) = properties::find(name) else {
            return;
        };
        match property.parse(text.trim()) {
            Ok(value) => self.set_value(name, value),
            Err(message) => self.message = Some(message),
        }
    }

    /// Gives a property of what is selected a value: of as much of it as
    /// the property belongs to, so that with shapes and lines selected a
    /// colour for filling goes to the shapes. It is one step to undo.
    fn set(&mut self, name: &'static str, setting: Setting) {
        let Some(open) = &self.open else {
            return;
        };
        let Some(property) = properties::find(name) else {
            return;
        };
        let canvas = open.canvas;
        let on = &open.loaded.document.canvases[canvas];
        let having = |property: &properties::Property| -> Vec<(i64, String)> {
            open.selection
                .iter()
                .filter_map(|id| Some((*id, property.read(on.find(*id)?)?)))
                .collect()
        };
        let now = having(property);
        let Some((_, first)) = now.first() else {
            return;
        };
        let value = match setting {
            Setting::To(text) => property.parse(text),
            Setting::Color(parts) => Ok(properties::Value::Color(
                parts.map(|part| f64::from(part) / 255.0),
            )),
            Setting::Step(by) => {
                let stepped = first.parse::<f64>().unwrap_or(0.0) + by;
                Ok(properties::Value::Number(match property.kind {
                    properties::Kind::Number { least, most } => stepped.clamp(least, most),
                    _ => stepped,
                }))
            }
        };
        match value {
            Ok(value) => self.set_value(name, value),
            Err(message) => self.message = Some(message),
        }
    }

    /// The engine's commands that give a property of what is selected a
    /// value: none if nothing selected has the property.
    fn changes_to_set(&self, name: &'static str, value: properties::Value) -> Vec<Change> {
        let mut changes = Vec::new();
        let (Some(open), Some(property)) = (&self.open, properties::find(name)) else {
            return changes;
        };
        let canvas = open.canvas;
        // The document as it is, whatever is being tried on it meanwhile.
        let on = &open.session.document().canvases[canvas];
        let having = |property: &properties::Property| -> Vec<(i64, String)> {
            open.selection
                .iter()
                .filter_map(|id| Some((*id, property.read(on.find(*id)?)?)))
                .collect()
        };
        let now = having(property);
        if now.is_empty() {
            return changes;
        }
        // A colour given to what is not filled, or has no stroke, is no
        // use unless that is turned on as well.
        let turn_on = match name {
            "fill.color" => Some(("fill", "none", "solid")),
            "stroke.color" | "stroke.width" => Some(("stroke", "none", "single")),
            _ => None,
        };
        if let Some((switch, off, on_value)) = turn_on
            && let Some(switch_property) = properties::find(switch)
        {
            let dark: Vec<i64> = having(switch_property)
                .into_iter()
                .filter(|(id, is)| is == off && now.iter().any(|(other, _)| other == id))
                .map(|(id, _)| id)
                .collect();
            if !dark.is_empty() {
                changes.push(Change::Set {
                    canvas,
                    graphics: dark,
                    property: switch.to_owned(),
                    value: properties::Value::Choice(on_value.to_owned()),
                });
            }
        }
        changes.push(Change::Set {
            canvas,
            graphics: now.iter().map(|(id, _)| *id).collect(),
            property: name.to_owned(),
            value,
        });
        changes
    }

    /// Gives a property of what is selected a value, as [`set`](Self::set)
    /// says.
    fn set_value(&mut self, name: &'static str, value: properties::Value) {
        let changes = self.changes_to_set(name, value);
        let Some(open) = &mut self.open else {
            return;
        };
        if changes.is_empty() {
            return;
        }
        match open.session.apply_all(&changes) {
            Ok(report) if report.changes.is_empty() => {}
            Ok(_) => {
                self.message = None;
                self.changed();
            }
            Err(error) => self.message = Some(error.to_string()),
        }
    }

    /// A colour was pointed at in the picker for a property. While the
    /// pointer is held the colour is only tried: the document is shown as
    /// it would be, as a shape is while it is dragged. Let go, the colour
    /// is given, in one step.
    fn picked(&mut self, name: &'static str, rgba: [u8; 4], done: bool) {
        let value = properties::Value::Color(rgba.map(|part| f64::from(part) / 255.0));
        if done {
            self.set_value(name, value);
            // If that changed nothing, what was tried is still showing.
            if self.open.as_ref().is_some_and(|open| open.tried.is_some()) {
                self.changed();
            }
            return;
        }
        let changes = self.changes_to_set(name, value);
        let Some(open) = &self.open else {
            return;
        };
        let mut scratch = Session::new(Document::clone(open.session.document()));
        let tried = (!changes.is_empty() && scratch.apply_all(&changes).is_ok())
            .then(|| scratch.document().clone());
        self.show_tried(tried);
    }

    /// Shows the document as something being tried would leave it, without
    /// changing it; or with `None`, as it is.
    fn show_tried(&mut self, tried: Option<Arc<Document>>) {
        let Some(open) = &mut self.open else {
            return;
        };
        open.tried = tried;
        if open.tried.is_some() {
            // Another drawing of the same thing being tried: those on the
            // way are still worth showing.
            self.drawing += 1;
        } else {
            self.redraw();
        }
        self.want_drawing();
    }

    /// Carries out one of the commands for layers and canvases, by the
    /// engine's command for it.
    fn layers(&mut self, command: Command) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = open.canvas;
        let on = &open.loaded.document.canvases[canvas];
        let active = on.active_layer.min(on.layers.len().saturating_sub(1));
        let change = match command {
            Command::AddLayer => Change::AddLayer { canvas, name: None },
            Command::DeleteLayer => Change::DeleteLayer {
                canvas,
                layer: active,
            },
            Command::Layer(layer, what) => match what {
                LayerDo::Place(to) => Change::MoveLayer { canvas, layer, to },
                LayerDo::Activate => Change::SetLayer {
                    canvas,
                    layer,
                    to: LayerSetting::Active,
                },
                LayerDo::Show(visible) => Change::SetLayer {
                    canvas,
                    layer,
                    to: LayerSetting::Visible(visible),
                },
                LayerDo::Lock(locked) => Change::SetLayer {
                    canvas,
                    layer,
                    to: LayerSetting::Locked(locked),
                },
            },
            Command::MoveHere(layer) => Change::Relayer {
                canvas,
                graphics: self.chosen(),
                layer,
            },
            // The new canvas is like the one showing: its size, its grid.
            Command::AddCanvas => Change::AddCanvas {
                name: None,
                like: Some(canvas),
            },
            Command::DeleteCanvas => Change::DeleteCanvas { canvas },
            _ => return,
        };
        let Some(report) = self.carry_out(&change) else {
            return;
        };
        // A canvas that has just been made is the one to look at.
        if command == Command::AddCanvas
            && let Some(made) = report.changes.first()
        {
            self.turn_to(made.canvas);
        }
    }

    /// Carries out one of the commands that arrange what is selected, by
    /// the engine's command of the same name.
    fn arrange(&mut self, command: Command) {
        let Some(open) = &self.open else {
            return;
        };
        let (canvas, graphics) = (open.canvas, self.chosen());
        if graphics.is_empty() {
            return;
        }
        match command {
            Command::Duplicate => {
                let copy = Change::Duplicate {
                    canvas,
                    graphics,
                    by: Vec2::new(PASTE_STEP, PASTE_STEP),
                };
                if let Some(report) = self.carry_out(&copy) {
                    self.select_made(&report);
                }
            }
            Command::Order(to) => {
                self.change(&Change::Order {
                    canvas,
                    graphics,
                    to,
                });
            }
            Command::Group => {
                let group = Change::Group {
                    canvas,
                    graphics,
                    name: None,
                };
                if let Some(report) = self.carry_out(&group) {
                    self.select_made(&report);
                }
            }
            Command::Ungroup => {
                // What was in the groups is what is selected afterwards.
                let on = &open.loaded.document.canvases[canvas];
                let freed: Vec<i64> = graphics
                    .iter()
                    .filter_map(|id| on.find(*id))
                    .flat_map(|group| group.members().iter().map(|member| member.id))
                    .collect();
                if self.change(&Change::Ungroup { canvas, graphics })
                    && let Some(open) = &mut self.open
                {
                    let on = &open.loaded.document.canvases[canvas];
                    open.selection = freed
                        .into_iter()
                        .filter(|id| on.find(*id).is_some())
                        .collect();
                }
            }
            Command::Align(along) => {
                self.change(&Change::Align {
                    canvas,
                    graphics,
                    along,
                });
            }
            Command::Distribute(axis) => {
                self.change(&Change::Distribute {
                    canvas,
                    graphics,
                    axis,
                    gap: None,
                });
            }
            _ => {}
        }
    }

    /// A copy of what is selected, to be pasted: `None` if there is
    /// nothing in it. A label alone is nothing: it goes with its line.
    fn copied(&self) -> Option<Arc<Clip>> {
        let open = self.open.as_ref()?;
        let clip = open.session.copy(open.canvas, &open.selection).ok()?;
        (!clip.is_empty()).then_some(clip)
    }

    /// Puts what was cut or copied on the canvas showing, so many steps
    /// aside from where it was, and selects it. Returns whether it did.
    fn paste(&mut self, clip: Arc<Clip>, steps: usize) -> bool {
        let Some(open) = &self.open else {
            return false;
        };
        let aside = PASTE_STEP * steps as f64;
        let change = Change::Paste {
            canvas: open.canvas,
            clip,
            by: Vec2::new(aside, aside),
        };
        let Some(report) = self.carry_out(&change) else {
            return false;
        };
        self.select_made(&report);
        self.tool = Mode::Select;
        true
    }

    /// Selects what a change made, all but labels, which are their lines'.
    fn select_made(&mut self, report: &ChangeReport) {
        let Some(open) = &mut self.open else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let is_label = |id: i64| {
            canvas
                .find(id)
                .and_then(|graphic| graphic.as_shape())
                .is_some_and(|shape| shape.label_of.is_some())
        };
        open.selection = report
            .changes
            .iter()
            .filter(|change| change.property == "created")
            .filter_map(|change| change.graphic)
            .filter(|id| !is_label(*id))
            .collect();
    }

    /// Asks whether the document's changes are to be saved before the
    /// window closes, unless that is being asked already.
    fn ask_before_leaving(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        if self.leaving.is_none() {
            let name = open.loaded.name.clone();
            self.leaving = Some(Leaving::Asked);
            self.send(Request::Ask(Question { name }));
        }
    }

    /// Does what a menu, a key or a button asked.
    fn run(&mut self, command: Command) {
        match command {
            // The program's affair, not a window's (`App::run`).
            Command::Quit | Command::Cut | Command::Copy | Command::Paste => {}
            Command::Select => self.tool = Mode::Select,
            Command::DrawShape(shape) => {
                self.tool = Mode::Shape;
                self.shape = shape;
            }
            Command::DrawLine => self.tool = Mode::Line,
            Command::WriteText => self.tool = Mode::Text,
            Command::Open => {
                let dialog = rfd::AsyncFileDialog::new()
                    .set_title("Open a document")
                    .add_filter("OmniGraffle documents", &DOCUMENT_KINDS)
                    .pick_file();
                self.send(Request::Choose(
                    Purpose::Open,
                    Box::pin(async move { dialog.await.map(|file| file.path().to_owned()) }),
                ));
            }
            Command::Export => {
                let Some(open) = &self.open else {
                    return;
                };
                let stem = Path::new(&open.loaded.name)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "diagram".into());
                let dialog = rfd::AsyncFileDialog::new()
                    .set_title("Export the canvas")
                    .set_file_name(format!("{stem}.png"))
                    .add_filter("PNG picture", &["png"])
                    .add_filter("SVG picture", &["svg"])
                    .add_filter("PDF document", &["pdf"])
                    .save_file();
                self.send(Request::Choose(
                    Purpose::Export,
                    Box::pin(async move { dialog.await.map(|file| file.path().to_owned()) }),
                ));
            }
            Command::ZoomIn => self.ask(ViewCommand::ZoomBy(ZOOM_STEP)),
            Command::ZoomOut => self.ask(ViewCommand::ZoomBy(1.0 / ZOOM_STEP)),
            Command::ActualSize => self.ask(ViewCommand::ActualSize),
            Command::Fit => self.ask(ViewCommand::Fit),
            Command::Pan(across, down) => {
                self.ask(ViewCommand::PanBy(Vec2::new(across, down) * LINE));
            }
            Command::Arrow { across, down, long } => {
                let Some(open) = &self.open else {
                    return;
                };
                if open.selection.is_empty() {
                    let steps = if long { LONG_STEP } else { 1.0 };
                    return self.run(Command::Pan(across * steps, down * steps));
                }
                let (canvas, graphics) = (open.canvas, self.chosen());
                if !graphics.is_empty() {
                    let far = if long { NUDGE.1 } else { NUDGE.0 };
                    self.change(&Change::Move {
                        canvas,
                        graphics,
                        by: Vec2::new(across, down) * far,
                    });
                }
            }
            Command::SelectAll => {
                if let Some(open) = &mut self.open {
                    // Front to back by layer, back to front within one:
                    // all that shows and is not locked.
                    let canvas = &open.loaded.document.canvases[open.canvas];
                    open.selection = canvas
                        .layers
                        .iter()
                        .rev()
                        .filter(|layer| layer.visible && !layer.locked)
                        .flat_map(|layer| &layer.graphics)
                        .filter(|graphic| !graphic.locked)
                        .map(|graphic| graphic.id)
                        .collect();
                    self.tool = Mode::Select;
                }
            }
            Command::Duplicate
            | Command::Order(_)
            | Command::Group
            | Command::Ungroup
            | Command::Align(_)
            | Command::Distribute(_) => self.arrange(command),
            Command::Grid => {
                self.grid = !self.grid;
                // Every canvas is now drawn wrongly; each is drawn again
                // when it is next shown.
                self.redraw();
                self.want_drawing();
            }
            Command::Rulers => self.rulers = !self.rulers,
            Command::Sidebar => self.sidebar = !self.sidebar,
            Command::Inspector => self.inspector = !self.inspector,
            Command::AddLayer
            | Command::DeleteLayer
            | Command::AddCanvas
            | Command::DeleteCanvas
            | Command::Layer(..)
            | Command::MoveHere(_) => self.layers(command),
            Command::Pick(name) => {
                self.picking = (self.picking != Some(name)).then_some(name);
            }
            Command::Set(name, setting) => self.set(name, setting),
            Command::Canvas(canvas) => self.turn_to(canvas),
            Command::PreviousCanvas => {
                if let Some(open) = &self.open {
                    self.turn_to(open.canvas.saturating_sub(1));
                }
            }
            Command::NextCanvas => {
                if let Some(open) = &self.open {
                    self.turn_to(open.canvas + 1);
                }
            }
            Command::Save => {
                let Some(open) = &self.open else {
                    return;
                };
                if open.loaded.path.is_none() {
                    // It has never been saved: where is it to go?
                    return self.run(Command::SaveAs);
                }
                if open.edited() {
                    let request = Request::Save {
                        document: open.loaded.clone(),
                    };
                    self.busy = Some("saving");
                    self.send(request);
                }
            }
            Command::SaveAs => {
                if let Some(open) = &self.open {
                    // The system's dialog asks, and the answer comes back
                    // as a place chosen (`heard`).
                    let suggested = match &open.loaded.path {
                        Some(_) => open.loaded.name.clone(),
                        None => format!("{}.graffle", open.loaded.name),
                    };
                    self.send(Request::AskWhere(suggested));
                }
            }
            // The program's affair: it may need another window.
            Command::New => {}
            Command::Undo => {
                if self.open.as_mut().is_some_and(|open| open.session.undo()) {
                    self.message = None;
                    self.changed();
                }
            }
            Command::Redo => {
                if self.open.as_mut().is_some_and(|open| open.session.redo()) {
                    self.message = None;
                    self.changed();
                }
            }
            Command::Delete => {
                if let Some(open) = &self.open
                    && !open.selection.is_empty()
                {
                    // The lines attached to what goes go with it.
                    let change = Change::Delete {
                        canvas: open.canvas,
                        graphics: open.selection.clone(),
                        keep_lines: false,
                    };
                    self.change(&change);
                }
            }
        }
    }

    /// Takes in what came of some work.
    fn heard(&mut self, reply: Reply) {
        match reply {
            // An answer nobody is waiting for is let go.
            Reply::Answered(_) if self.leaving != Some(Leaving::Asked) => {}
            Reply::Answered(Answer::Save) => {
                self.leaving = Some(Leaving::Saving);
                self.run(Command::Save);
                let untitled = self
                    .open
                    .as_ref()
                    .is_some_and(|open| open.loaded.path.is_none());
                if self.busy != Some("saving") && !untitled {
                    // There was nothing to write after all. (A document
                    // with no place yet is being asked for one, and the
                    // window waits on that.)
                    self.leaving = Some(Leaving::Gone);
                }
            }
            Reply::Answered(Answer::Discard) => self.leaving = Some(Leaving::Gone),
            Reply::Answered(Answer::Cancel) => {
                self.leaving = None;
                self.stays = true;
            }
            // The dialog asking where to save was dismissed. If the
            // document was being saved in order to be closed, it stays.
            Reply::Chosen(Purpose::SaveAs, None) => {
                if self.leaving.take().is_some() {
                    self.stays = true;
                }
            }
            Reply::Chosen(Purpose::SaveAs, Some(path)) => {
                if let Some(open) = &self.open {
                    // Written there as it stands; it is the window's
                    // document's place only once that has been done.
                    let request = Request::Save {
                        document: Arc::new(Loaded {
                            path: Some(path.clone()),
                            ..Loaded::clone(&open.loaded)
                        }),
                    };
                    self.saving_as = Some(path);
                    self.busy = Some("saving");
                    self.send(request);
                }
            }
            // A dialog for opening or exporting that was dismissed.
            Reply::Chosen(_, None) => {}
            Reply::Chosen(Purpose::Open, Some(path)) => {
                self.busy = Some("opening");
                self.send(Request::Open(path));
            }
            Reply::Chosen(Purpose::Export, Some(to)) => {
                if let Some(open) = &self.open {
                    let request = Request::Export {
                        document: open.loaded.clone(),
                        canvas: open.canvas,
                        to,
                    };
                    self.busy = Some("exporting");
                    self.send(request);
                }
            }
            Reply::Opened(result) => {
                self.busy = None;
                match result {
                    // A window with nothing in it takes the document. One
                    // that has a document keeps it, and the new one is set
                    // aside for a window of its own.
                    Ok(loaded) if self.open.is_none() => self.show(*loaded),
                    Ok(loaded) => self.arrivals.push(*loaded),
                    Err(message) => self.message = Some(message),
                }
            }
            Reply::Drawn {
                serial,
                canvas,
                drawn,
            } => {
                self.in_flight = self.in_flight.saturating_sub(1);
                let Some(open) = &mut self.open else {
                    return;
                };
                // Not for a document since closed, or a setting since
                // changed; and not older than what is showing.
                let wanted = serial >= self.accept_from
                    && canvas < open.drawn.len()
                    && !matches!(&open.drawn[canvas], Some((shown, _)) if *shown >= serial);
                if wanted && let Some(mut drawn) = drawn {
                    if drawn.thumbnails.is_empty()
                        && let Some((_, before)) = open.drawn[canvas].take()
                    {
                        drawn.thumbnails = before.thumbnails;
                    }
                    open.drawn[canvas] = Some((serial, drawn));
                }
                if std::mem::take(&mut self.again) {
                    self.want_drawing();
                }
            }
            Reply::Exported(result) => {
                self.busy = None;
                self.message = Some(match result {
                    Ok(to) => format!("exported to {}", to.display()),
                    Err(message) => format!("not exported: {message}"),
                });
            }
            Reply::Saved(result) => {
                self.busy = None;
                match result {
                    Ok(written) => {
                        if let Some(open) = &mut self.open {
                            // What was written is what the file now holds,
                            // whatever has been changed since.
                            open.saved = written;
                            // Saved somewhere new, that is where it is.
                            if let Some(path) = self.saving_as.take() {
                                let name = path
                                    .file_name()
                                    .map(|name| name.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| open.loaded.name.clone());
                                open.loaded = Arc::new(Loaded {
                                    name,
                                    path: Some(path),
                                    ..Loaded::clone(&open.loaded)
                                });
                            }
                        }
                        self.message = Some("saved".to_owned());
                        // Saved in order to be closed.
                        if self.leaving == Some(Leaving::Saving) {
                            self.leaving = Some(Leaving::Gone);
                        }
                    }
                    Err(message) => {
                        self.saving_as = None;
                        self.message = Some(format!("not saved: {message}"));
                        // It cannot be closed without losing what it was
                        // asked to save.
                        if self.leaving.take().is_some() {
                            self.stays = true;
                        }
                    }
                }
            }
        }
    }

    /// The menus, as they stand now.
    fn menus(&self) -> Vec<Menu<Command>> {
        let open = self.open.as_ref();
        let has_document = open.is_some();
        let canvas_at = open.map_or(0, |open| open.canvas);
        let canvas_count = open.map_or(0, |open| open.drawn.len());
        let view = |command, label: &str, key: char| -> Item<Command> {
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
        let arranging = |command, label: &str, needs: usize| -> Entry<Command> {
            Entry::new(command, label).enabled(chosen >= needs)
        };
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
            Item::Separator,
            arranging(Command::Align(Along::Left), "Align Left Edges", 2).into(),
            arranging(Command::Align(Along::Center), "Align Centers", 2).into(),
            arranging(Command::Align(Along::Right), "Align Right Edges", 2).into(),
            arranging(Command::Align(Along::Top), "Align Top Edges", 2).into(),
            arranging(Command::Align(Along::Middle), "Align Middles", 2).into(),
            arranging(Command::Align(Along::Bottom), "Align Bottom Edges", 2).into(),
            Item::Separator,
            arranging(Command::Distribute(Axis::Across), "Space Evenly Across", 3).into(),
            arranging(Command::Distribute(Axis::Down), "Space Evenly Down", 3).into(),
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
                        .enabled(selected)
                        .into(),
                    Entry::new(Command::Copy, "Copy")
                        .shortcut(Shortcut::primary('c'))
                        .enabled(selected)
                        .into(),
                    Entry::new(Command::Paste, "Paste")
                        .shortcut(Shortcut::primary('v'))
                        .enabled(has_document && self.can_paste)
                        .into(),
                    Entry::new(Command::Delete, "Delete")
                        .shortcut(Shortcut::plain(KeyName::Backspace))
                        .enabled(selected)
                        .into(),
                    Entry::new(Command::Duplicate, "Duplicate")
                        .shortcut(Shortcut::primary('d'))
                        .enabled(selected)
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
            Menu::new("Canvas", canvases),
        ];
        if self.is_typing() {
            // While words are typed every key is a letter: no key runs a
            // command by itself, and what would undo a change to the
            // document, or delete what is selected, waits until the
            // typing is done.
            for entry in menus.iter_mut().flat_map(|menu| &mut menu.items) {
                let Item::Entry(entry) = entry else {
                    continue;
                };
                // Cut, Copy and Paste are the editor's too, of the words
                // and by the same keys: the menus must not take them.
                let of_the_document = matches!(
                    entry.command,
                    Command::Undo
                        | Command::Redo
                        | Command::Delete
                        | Command::Cut
                        | Command::Copy
                        | Command::Paste
                        | Command::SelectAll
                        | Command::Duplicate
                        | Command::Order(_)
                        | Command::Group
                        | Command::Ungroup
                        | Command::Align(_)
                        | Command::Distribute(_)
                );
                if of_the_document {
                    entry.enabled = false;
                }
                if of_the_document || entry.shortcut.is_some_and(|shortcut| !shortcut.primary) {
                    entry.shortcut = None;
                }
            }
        }
        menus
    }

    /// The keys that run commands from the window itself. Where the menus
    /// are the system's, it runs their shortcuts; here are the rest.
    fn keys(&self, style: MenuStyle, menus: &[Menu<Command>]) -> Vec<Binding<Command>> {
        let has_document = self.open.is_some();
        let mut keys = Vec::new();
        if self.is_typing() {
            // The arrows and the keys that delete are the editor's.
            if style == MenuStyle::InWindow {
                keys.extend(bindings(menus));
            }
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
        if style == MenuStyle::InWindow {
            keys.extend(bindings(menus));
        }
        keys
    }

    /// What the window is called: the document, then the program.
    fn title(&self) -> String {
        match &self.open {
            Some(open) if open.edited() => format!("{} — edited — {NAME}", open.loaded.name),
            Some(open) => format!("{} — {NAME}", open.loaded.name),
            None => NAME.to_owned(),
        }
    }

    /// The line of news beside the buttons.
    fn status(&self) -> String {
        let mut status = String::new();
        if let Some(open) = &self.open {
            status.push_str(&open.loaded.name);
            if let Some((_, drawn)) = &open.drawn[open.canvas] {
                let size = drawn.picture.area;
                status.push_str(&format!(
                    " — {:.0} × {:.0} pt — {:.0}%",
                    size.width(),
                    size.height(),
                    self.zoom * 100.0
                ));
                let left_out = drawn.picture.omissions.count();
                if left_out > 0 {
                    status.push_str(&format!(
                        " — {left_out} objects not drawn as the document asks"
                    ));
                }
            }
        }
        for news in [self.busy, self.message.as_deref()].into_iter().flatten() {
            if !status.is_empty() {
                status.push_str(" — ");
            }
            status.push_str(news);
        }
        status
    }
}

/// What a canvas is called in lists: its name, or its place if it has none.
fn canvas_title(index: usize, name: &str) -> String {
    if name.is_empty() {
        format!("Canvas {}", index + 1)
    } else {
        name.to_owned()
    }
}

/// A field to type a name or a value into, for whatever `name` stands
/// for. It shows `now`, or while it is being typed in what has been typed;
/// Return, or leaving the field, makes of that what the window makes of
/// the name ([`Win::set_as_typed`]). It is wrapped so that the window knows
/// when it has the keys, and no key then runs a command by itself.
fn typed_field(
    win: &Win,
    name: &'static str,
    now: String,
    width: f64,
) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let shown = match &win.keys {
        Keys::Field(Field {
            name: typed_in,
            draft: Some(draft),
        }) if *typed_in == name => draft.clone(),
        _ => now,
    };
    let typed = move |app: &mut App, text: String| {
        if let Some(win) = app.win(id) {
            win.field_typed(name, text);
        }
    };
    let entered = move |app: &mut App, text: String| {
        if let Some(win) = app.win(id) {
            win.field_entered(name, &text);
        }
    };
    let focus = move |app: &mut App, inside: bool| {
        if let Some(win) = app.win(id) {
            win.field_focus(name, inside);
        }
    };
    focus_watch(
        sized_box(text_input(shown, typed).on_enter(entered)).fixed_width(Length::const_px(width)),
        focus,
    )
}

/// The canvases and the layers down the side: which is showing and which
/// layer new graphics go on, and the means to add them, name them, take
/// them away, and say how a layer is treated.
fn sidebar(win: &Win, open: &Open) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let button = move |title: String, command: Command| {
        text_button(title, move |app: &mut App| app.run(id, command))
    };
    let canvases: Vec<_> = open
        .loaded
        .document
        .canvases
        .iter()
        .enumerate()
        .map(|(index, canvas)| {
            let mark = if index == open.canvas { "▸ " } else { "   " };
            button(
                format!("{mark}{}", canvas_title(index, &canvas.name)),
                Command::Canvas(index),
            )
        })
        .collect();
    let canvas = &open.loaded.document.canvases[open.canvas];
    let thumbnails = open.drawn[open.canvas]
        .as_ref()
        .map(|(_, drawn)| drawn.thumbnails.as_slice())
        .unwrap_or_default();
    let active = canvas
        .active_layer
        .min(canvas.layers.len().saturating_sub(1));
    let something_selected = !win.chosen().is_empty();
    let layers: Vec<_> = canvas
        .layers
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let picture = thumbnails.get(index).cloned().flatten().map(|picture| {
                sized_box(image(picture))
                    .fixed_width(Length::const_px(THUMBNAIL.0 / 2.0))
                    .fixed_height(Length::const_px(THUMBNAIL.1 / 2.0))
            });
            // Its name takes it in hand: new graphics go on it.
            let mark = if index == active { "▸ " } else { "   " };
            let mut name = format!("{mark}{}", layer.name);
            if !layer.prints {
                name.push_str(" (not printed)");
            }
            let show = if layer.visible { "Hide" } else { "Show" };
            let lock = if layer.locked { "Unlock" } else { "Lock" };
            // What is selected can be moved to any layer but a locked one.
            let here = (something_selected && !layer.locked)
                .then(|| button("Move here".to_owned(), Command::MoveHere(index)));
            flex_col((
                flex_row((
                    picture,
                    button(name, Command::Layer(index, LayerDo::Activate)),
                )),
                flex_row((
                    button(
                        show.to_owned(),
                        Command::Layer(index, LayerDo::Show(!layer.visible)),
                    ),
                    button(
                        lock.to_owned(),
                        Command::Layer(index, LayerDo::Lock(!layer.locked)),
                    ),
                    here,
                ))
                .gap(Length::const_px(4.0)),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::const_px(2.0))
        })
        .collect();
    let several_canvases = open.loaded.document.canvases.len() > 1;
    let several_layers = canvas.layers.len() > 1;
    let layer_name = canvas
        .layers
        .get(active)
        .map(|layer| layer.name.clone())
        .unwrap_or_default();
    sized_box(portal(
        flex_col((
            flex_row((
                label("Canvases"),
                button("+".to_owned(), Command::AddCanvas),
            ))
            .gap(Length::const_px(6.0)),
            canvases,
            // The canvas showing: its name, and the means to be rid of it.
            flex_row((
                typed_field(win, "canvas.name", canvas.name.clone(), 130.0),
                several_canvases.then(|| button("Delete".to_owned(), Command::DeleteCanvas)),
            ))
            .gap(Length::const_px(4.0)),
            flex_row((label("Layers"), button("+".to_owned(), Command::AddLayer)))
                .gap(Length::const_px(6.0)),
            layers,
            // The layer in hand: its name, its place among the others, and
            // the means to be rid of it.
            flex_row((
                typed_field(win, "layer.name", layer_name, 130.0),
                several_layers.then(|| button("Delete".to_owned(), Command::DeleteLayer)),
            ))
            .gap(Length::const_px(4.0)),
            several_layers.then(|| {
                flex_row((
                    button("Top".to_owned(), Command::Layer(active, LayerDo::Place(0))),
                    button(
                        "Up".to_owned(),
                        Command::Layer(active, LayerDo::Place(active.saturating_sub(1))),
                    ),
                    button(
                        "Down".to_owned(),
                        Command::Layer(active, LayerDo::Place(active + 1)),
                    ),
                ))
                .gap(Length::const_px(4.0))
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .padding(Length::const_px(8.0)),
    ))
    .fixed_width(Length::const_px(SIDEBAR_WIDTH))
}

/// The panel that says how what is selected is drawn, and changes it: its
/// fill, its stroke, its line, its words. Each thing in it runs
/// [`Command::Set`], which is the engine's `set` by another road.
fn inspector(win: &Win, open: &Open) -> impl WidgetView<App> + use<> {
    let id = win.id;
    // What it says is what the window shows: a colour being tried in the
    // picker is the colour its field and its picker show.
    let canvas = &open.shown().canvases[open.canvas];
    let selected: Vec<&Graphic> = open
        .selection
        .iter()
        .filter_map(|id| canvas.find(*id))
        .collect();
    // What a property is now: for the first of what is selected that has
    // it.
    let read = |name: &str| -> Option<String> {
        let property = properties::find(name)?;
        selected.iter().find_map(|graphic| property.read(graphic))
    };
    let set = move |title: String, name: &'static str, to: Setting| {
        text_button(title, move |app: &mut App| {
            app.run(id, Command::Set(name, to));
        })
    };
    // One of several, the one it is now marked.
    let choice = |name: &'static str, options: &[(&str, &'static str)]| {
        let now = read(name);
        let buttons: Vec<_> = options
            .iter()
            .map(|(title, value)| {
                let mark = if now.as_deref() == Some(*value) {
                    "▸ "
                } else {
                    ""
                };
                set(format!("{mark}{title}"), name, Setting::To(value))
            })
            .collect();
        flex_row(buttons).gap(Length::const_px(4.0))
    };
    // A field to type a value into, for a property of what is selected.
    let field = |name: &'static str, width: f64| {
        typed_field(win, name, read(name).unwrap_or_default(), width)
    };
    // Colours to pick from: the same few always, then those the document
    // uses already, and a field for any other, as #RRGGBB.
    let square = move |name: &'static str, [red, green, blue, alpha]: [u8; 4]| {
        sized_box(
            text_button(String::new(), move |app: &mut App| {
                let colour = Setting::Color([red, green, blue, alpha]);
                app.run(id, Command::Set(name, colour));
            })
            .background_color(xilem::Color::from_rgba8(red, green, blue, alpha)),
        )
        .fixed_width(Length::const_px(SWATCH))
        .fixed_height(Length::const_px(SWATCH))
    };
    let colours = |name: &'static str| {
        let always: Vec<_> = SWATCHES
            .into_iter()
            .filter_map(rgba)
            .map(|colour| square(name, colour))
            .collect();
        let used: Vec<_> = open
            .colours
            .iter()
            .map(|colour| square(name, *colour))
            .collect();
        let used = (!used.is_empty()).then(|| flex_row(used).gap(Length::const_px(3.0)));
        // The picker for this colour, when it is the one open.
        let open_here = win.picking == Some(name);
        let now = read(name)
            .as_deref()
            .and_then(rgba)
            .unwrap_or([0, 0, 0, 255]);
        let picker = open_here.then(|| {
            color_picker(now, move |app: &mut App, rgba, done| {
                if let Some(win) = app.win(id) {
                    win.picked(name, rgba, done);
                }
            })
        });
        let mark = if open_here { "▸ " } else { "" };
        flex_col((
            flex_row(always).gap(Length::const_px(3.0)),
            used,
            flex_row((
                field(name, 110.0),
                text_button(format!("{mark}Pick…"), move |app: &mut App| {
                    app.run(id, Command::Pick(name));
                }),
            ))
            .gap(Length::const_px(4.0)),
            picker,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::const_px(4.0))
    };
    // A number: a field to type it into, a button to make it less and one
    // to make it more.
    let number = |title: &str, name: &'static str, step: f64| {
        read(name).map(|_| {
            flex_row((
                label(title.to_owned()),
                field(name, 64.0),
                set("−".to_owned(), name, Setting::Step(-step)),
                set("+".to_owned(), name, Setting::Step(step)),
            ))
            .gap(Length::const_px(4.0))
        })
    };
    // Two numbers side by side, each with its name.
    let pair = |first: (&str, &'static str), second: (&str, &'static str)| {
        flex_row((
            label(first.0.to_owned()),
            field(first.1, 72.0),
            label(second.0.to_owned()),
            field(second.1, 72.0),
        ))
        .gap(Length::const_px(4.0))
    };
    let what = match selected.as_slice() {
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
    let has = |name: &str| read(name).is_some();
    let place = has("width").then(|| {
        flex_col((
            pair(("X", "x"), ("Y", "y")),
            pair(("W", "width"), ("H", "height")),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let fill = has("fill").then(|| {
        flex_col((
            flex_row((
                label("Fill"),
                choice("fill", &[("None", "none"), ("Solid", "solid")]),
            )),
            colours("fill.color"),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let stroke = has("stroke").then(|| {
        flex_col((
            flex_row((
                label("Stroke"),
                choice("stroke", &[("None", "none"), ("Line", "single")]),
            )),
            colours("stroke.color"),
            number("Width", "stroke.width", 1.0),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let line = has("line.type").then(|| {
        let arrows = [("None", "none"), ("Arrow", "FilledArrow")];
        flex_col((
            label("Line"),
            choice(
                "line.type",
                &[
                    ("Straight", "straight"),
                    ("Curved", "curved"),
                    ("Square", "orthogonal"),
                ],
            ),
            flex_row((label("Head"), choice("head", &arrows))),
            flex_row((label("Tail"), choice("tail", &arrows))),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let text = has("font.size").then(|| {
        flex_col((
            label("Text"),
            number("Size", "font.size", 1.0),
            choice(
                "text.align",
                &[("Left", "left"), ("Centre", "center"), ("Right", "right")],
            ),
            colours("text.color"),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let shadow = has("shadow").then(|| {
        flex_row((
            label("Shadow"),
            choice("shadow", &[("On", "yes"), ("Off", "no")]),
        ))
    });
    sized_box(portal(
        flex_col((label(what), place, fill, stroke, line, text, shadow))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::const_px(12.0))
            .padding(Length::const_px(8.0)),
    ))
    .fixed_width(Length::const_px(INSPECTOR_WIDTH))
}

/// A colour written as `#RRGGBB` or `#RRGGBBAA`, in its parts.
fn rgba(hex: &str) -> Option<[u8; 4]> {
    let digits = hex.strip_prefix('#')?;
    let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    match digits.len() {
        6 => Some([part(0)?, part(2)?, part(4)?, 255]),
        8 => Some([part(0)?, part(2)?, part(4)?, part(6)?]),
        _ => None,
    }
}

/// The colours a document uses for filling, stroking and words, the most
/// used first, less those the inspector offers anyway: at most a row of
/// them.
fn colours_of(document: &Document) -> Vec<[u8; 4]> {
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
                // A colour that is not drawn with is not one in use.
                if switch.is_some_and(|(switch, off)| read(switch).as_deref() == Some(off)) {
                    continue;
                }
                let Some(colour) = read(name).as_deref().and_then(rgba) else {
                    continue;
                };
                match counted.iter_mut().find(|(seen, _)| *seen == colour) {
                    Some((_, times)) => *times += 1,
                    None => counted.push((colour, 1)),
                }
            }
        });
    }
    let offered: Vec<[u8; 4]> = SWATCHES.into_iter().filter_map(rgba).collect();
    counted.retain(|(colour, _)| !offered.contains(colour));
    counted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    counted
        .into_iter()
        .take(SWATCHES.len())
        .map(|(colour, _)| colour)
        .collect()
}

/// Everything in a window below the menus.
fn body(win: &Win) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let button = move |title: &str, command: Command| {
        text_button(title.to_owned(), move |app: &mut App| app.run(id, command))
    };
    let tool_button = move |title: &str, in_hand: bool, command: Command| {
        let title = if in_hand {
            format!("▸ {title}")
        } else {
            title.to_owned()
        };
        text_button(title, move |app: &mut App| app.run(id, command))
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

    let toolbar = flex_row((
        button("Open…", Command::Open),
        button("Export…", Command::Export),
        button("−", Command::ZoomOut),
        button("+", Command::ZoomIn),
        button("Actual size", Command::ActualSize),
        button("Fit", Command::Fit),
        // The tools, the one in hand marked.
        tool_button("Select", win.tool == Mode::Select, Command::Select),
        tool_button(
            "Shape",
            win.tool == Mode::Shape,
            Command::DrawShape(win.shape),
        ),
        tool_button("Line", win.tool == Mode::Line, Command::DrawLine),
        tool_button("Text", win.tool == Mode::Text, Command::WriteText),
        label(status),
    ))
    .padding(Length::const_px(6.0));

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
    let side = win.sidebar.then(|| sidebar(win, open));
    let inspect = win.inspector.then(|| inspector(win, open));
    Either::B(
        flex_col((
            toolbar,
            flex_row((side, picture.flex(1.0), inspect))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .flex(1.0),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(0.0)),
    )
}

/// Waits on the system's menu bar and passes on what is chosen there. Each
/// window runs one of these; whichever has the turn hears the next choice,
/// and when its window closes the turn passes to another.
async fn menu_events(proxy: MessageProxy<MenuMessage>, events: Option<MenuEvents>) {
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
fn view(style: MenuStyle, win: &Win) -> impl WidgetView<App> + use<> {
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
            flex_col((menu_bar(&menus, run), body(win).flex(1.0)))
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
                        app.run(app.front, command);
                    }
                }
            },
        ),
    );
    shortcuts(fork(contents, background), keys, run)
        .on_focus(move |app: &mut App, focused| app.focused(id, focused))
}

/// Every window the program has.
fn windows(app: &mut App) -> std::vec::IntoIter<WindowView<App>> {
    app.settle();
    if let Some(menus) = app.front().map(Win::menus) {
        app.show_system_menus(&menus);
    }
    let style = app.menus;
    let all: Vec<_> = app
        .windows
        .iter()
        .map(|win| {
            let id = win.id;
            let position = win.position();
            window(id, win.title(), view(style, win)).with_options(move |options| {
                let options = options.on_close(move |app: &mut App| app.close(id));
                match position {
                    Some(position) => options.with_initial_position(position),
                    None => options,
                }
            })
        })
        .collect();
    all.into_iter()
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let path = arguments.next().map(PathBuf::from);
    if arguments.next().is_some() || path.as_deref().is_some_and(|path| path.starts_with("-")) {
        eprintln!("usage: diagrand-app [FILE]");
        eprintln!("FILE is a .graffle, .gstencil or .gtemplate document");
        return ExitCode::from(2);
    }
    let mut app = App::new(MenuStyle::here());
    if let Some(path) = path {
        // A document named on the command line that cannot be opened is an
        // error there, not a window saying so. There is no window yet to
        // keep waiting, so it is read here.
        match work::read(&path) {
            Ok(loaded) => app.windows[0].show(loaded),
            Err(message) => {
                eprintln!("error: {message}");
                return ExitCode::from(1);
            }
        }
    }
    match run(app) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: the window could not be opened: {error}");
            ExitCode::from(1)
        }
    }
}

fn run(app: App) -> Result<(), EventLoopError> {
    let mut event_loop = EventLoop::with_user_event();
    #[cfg(target_os = "macos")]
    if app.menus == MenuStyle::System {
        use xilem::winit::platform::macos::EventLoopBuilderExtMacOS as _;
        // The menu bar is ours to fill.
        event_loop.with_default_menu(false);
    }
    let event_loop = event_loop.build()?;
    let proxy = event_loop.create_proxy();
    let ended = app.ended.clone();
    let (driver, first) = Xilem::new(app, windows)
        .into_driver_and_windows(move |event| proxy.send_event(event).map_err(|error| error.0));
    // The loop is ours, for what the toolkit's own gets wrong (`host`).
    host::run(event_loop, first, driver, ended)
}

#[cfg(test)]
mod tests {
    use diagrand_corpus::repository_document;
    use diagrand_ui_kit::command::{Row, number};
    use xilem::tokio::sync::mpsc::unbounded_channel;

    use super::*;
    use crate::work::{Type, carry_out};

    /// The program with workers that work when told to.
    struct Bench {
        app: App,
        /// Each window's worker: where its requests are sent, and where
        /// they arrive.
        workers: Vec<(
            WindowId,
            UnboundedSender<Request>,
            UnboundedReceiver<Request>,
        )>,
        text: Type,
    }

    impl Bench {
        fn new() -> Self {
            let mut bench = Self {
                app: App::new(MenuStyle::InWindow),
                workers: Vec::new(),
                text: Type::default(),
            };
            bench.staff();
            bench
        }

        /// Gives every window that has no worker one of the bench's.
        fn staff(&mut self) {
            for win in &mut self.app.windows {
                if !self.workers.iter().any(|(id, ..)| *id == win.id) {
                    let (sender, requests) = unbounded_channel();
                    win.employ(sender.clone());
                    self.workers.push((win.id, sender, requests));
                }
            }
        }

        /// Carries out everything asked for so far, and whatever that leads
        /// to. Returns how many requests there were.
        fn work(&mut self) -> usize {
            let mut done = 0;
            loop {
                self.staff();
                let mut replies = Vec::new();
                for (id, _, requests) in &mut self.workers {
                    while let Ok(request) = requests.try_recv() {
                        done += 1;
                        if let Some(reply) = carry_out(request, &self.text) {
                            replies.push((*id, reply));
                        }
                    }
                }
                if replies.is_empty() {
                    return done;
                }
                for (id, reply) in replies {
                    self.app.heard(id, reply);
                }
            }
        }

        /// The window in front.
        fn front(&self) -> &Win {
            self.app.front().unwrap()
        }

        fn run(&mut self, command: Command) {
            self.app.run(self.app.front, command);
        }

        /// What the window in front hears from its worker.
        fn heard(&mut self, reply: Reply) {
            self.app.heard(self.app.front, reply);
        }

        /// Chooses a document in the front window's Open dialog.
        fn open(&mut self, document: &str) {
            let path = repository_document(document);
            self.heard(Reply::Chosen(Purpose::Open, Some(path)));
            self.work();
        }

        fn titles(&self) -> Vec<String> {
            self.app.windows.iter().map(Win::title).collect()
        }

        /// Opens a copy of a document that a test may change, and returns
        /// where the copy is.
        fn open_copy(&mut self, document: &str, test: &str) -> PathBuf {
            let directory =
                std::env::temp_dir().join(format!("diagrand-app-{test}-{}", std::process::id()));
            std::fs::create_dir_all(&directory).unwrap();
            let copy = directory.join(Path::new(document).file_name().unwrap());
            std::fs::copy(repository_document(document), &copy).unwrap();
            self.heard(Reply::Chosen(Purpose::Open, Some(copy.clone())));
            self.work();
            copy
        }

        /// The window in front, to change.
        fn front_mut(&mut self) -> &mut Win {
            let front = self.app.front;
            self.app.win(front).unwrap()
        }
    }

    fn picture(win: &Win) -> Option<&Arc<diagrand_render::DisplayList>> {
        let open = win.open.as_ref()?;
        open.drawn[open.canvas]
            .as_ref()
            .map(|(_, drawn)| &drawn.picture)
    }

    #[test]
    fn a_chosen_document_is_read_and_drawn_away_from_the_window() {
        let mut bench = Bench::new();
        assert_eq!(bench.titles(), ["Diagrand"]);
        let path = repository_document("features/flow.graffle");
        bench.heard(Reply::Chosen(Purpose::Open, Some(path)));
        // Nothing has happened yet but the asking.
        assert!(bench.front().open.is_none());
        assert_eq!(bench.front().status(), "opening");
        // Reading leads to drawing the first canvas.
        assert_eq!(bench.work(), 2);
        // The window that had nothing in it took the document.
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        assert!(picture(bench.front()).is_some());
        assert!(
            bench
                .front()
                .status()
                .starts_with("flow.graffle — 800 × 600 pt")
        );
        let open = bench.front().open.as_ref().unwrap();
        let (_, drawn) = open.drawn[0].as_ref().unwrap();
        assert_eq!(
            drawn.thumbnails.len(),
            open.loaded.document.canvases[0].layers.len()
        );
        // A dialog closed without choosing asks for nothing.
        bench.heard(Reply::Chosen(Purpose::Open, None));
        bench.heard(Reply::Chosen(Purpose::Export, None));
        assert_eq!(bench.work(), 0);
    }

    #[test]
    fn another_document_opens_in_another_window() {
        let mut bench = Bench::new();
        bench.open("features/flow.graffle");
        let first = bench.app.front;
        let first_picture = picture(bench.front()).unwrap().clone();
        bench.run(Command::NextCanvas);
        bench.run(Command::Rulers);
        bench.work();

        // Opening a second document leaves the first where it was.
        bench.open("probes/strokes.graffle");
        assert_eq!(
            bench.titles(),
            ["flow.graffle — Diagrand", "strokes.graffle — Diagrand"]
        );
        let second = bench.app.front;
        assert_ne!(first, second, "the new window is in front");
        assert!(picture(bench.front()).is_some(), "and it is drawn");
        // It is looked at the way the window it came from is, and is put
        // where it does not hide that one.
        assert!(!bench.front().rulers);
        assert!(bench.app.windows[0].position().is_none());
        assert!(bench.front().position().is_some());
        // The first window still shows what it showed.
        let old = &bench.app.windows[0];
        assert_eq!(old.open.as_ref().unwrap().canvas, 1);
        assert!(old.busy.is_none());
        assert!(!Arc::ptr_eq(&first_picture, picture(old).unwrap()));

        // Each window is asked its own things.
        bench.app.run(first, Command::PreviousCanvas);
        assert_eq!(bench.app.windows[0].open.as_ref().unwrap().canvas, 0);
        assert_eq!(bench.app.windows[1].open.as_ref().unwrap().canvas, 0);
        bench.app.run(second, Command::ZoomIn);
        assert_eq!(
            bench.app.windows[0].command.0 + 1,
            bench.app.windows[1].command.0
        );

        // The same document can be opened twice, for two views of it.
        bench.open("features/flow.graffle");
        assert_eq!(bench.app.windows.len(), 3);
        assert_ne!(
            bench.app.windows[1].position(),
            bench.app.windows[2].position()
        );
    }

    #[test]
    fn the_front_window_is_the_one_last_brought_forward() {
        let mut bench = Bench::new();
        bench.open("features/flow.graffle");
        bench.open("probes/strokes.graffle");
        let (first, second) = (bench.app.windows[0].id, bench.app.windows[1].id);
        assert_eq!(bench.app.front, second);

        // Leaving the front changes nothing until another window comes to it.
        bench.app.focused(second, false);
        assert_eq!(bench.app.front, second);
        bench.app.focused(first, true);
        assert_eq!(bench.front().title(), "flow.graffle — Diagrand");
        // The system's menus are the front window's.
        bench.run(Command::NextCanvas);
        assert_eq!(bench.app.windows[0].open.as_ref().unwrap().canvas, 1);
        assert_eq!(bench.app.windows[1].open.as_ref().unwrap().canvas, 0);
        // A window that is not there cannot come to the front.
        bench.app.focused(WindowId::next(), true);
        assert_eq!(bench.app.front, first);
    }

    #[test]
    fn closing_windows_leaves_the_rest_and_the_last_ends_the_program() {
        let mut bench = Bench::new();
        bench.open("features/flow.graffle");
        bench.open("probes/strokes.graffle");
        let (first, second) = (bench.app.windows[0].id, bench.app.windows[1].id);

        bench.app.close(second);
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        assert_eq!(bench.app.front, first);
        assert!(bench.app.running);
        // What a closed window's worker still has to say is let go.
        bench.app.heard(second, Reply::Chosen(Purpose::Open, None));
        bench.app.run(second, Command::ZoomIn);
        bench
            .app
            .heard(second, Reply::Opened(Err("too late".into())));
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        assert!(bench.front().message.is_none());

        bench.app.close(first);
        assert!(bench.app.windows.is_empty());
        assert!(!bench.app.running);
    }

    #[test]
    fn each_canvas_is_drawn_once_when_first_shown() {
        let mut bench = Bench::new();
        bench.open("features/flow.graffle");
        let first = picture(bench.front()).unwrap().clone();

        bench.run(Command::NextCanvas);
        assert!(
            picture(bench.front()).is_none(),
            "not drawn until the work is done"
        );
        assert_eq!(bench.work(), 1);
        let second = picture(bench.front()).unwrap().clone();
        assert!(!Arc::ptr_eq(&first, &second));
        // There is no third canvas.
        bench.run(Command::NextCanvas);
        assert_eq!(bench.front().open.as_ref().unwrap().canvas, 1);

        // Going back asks for nothing: the picture was kept.
        bench.run(Command::PreviousCanvas);
        bench.run(Command::PreviousCanvas);
        assert_eq!(bench.work(), 0);
        assert!(Arc::ptr_eq(&first, picture(bench.front()).unwrap()));
        bench.run(Command::Canvas(1));
        bench.run(Command::Canvas(7));
        assert_eq!(bench.work(), 0);
        assert!(Arc::ptr_eq(&second, picture(bench.front()).unwrap()));
    }

    #[test]
    fn switching_the_grid_draws_again_and_keeps_the_small_pictures() {
        let mut bench = Bench::new();
        bench.open("features/flow.graffle");
        let before = picture(bench.front()).unwrap().clone();
        let thumbnails = |win: &Win| {
            let open = win.open.as_ref().unwrap();
            open.drawn[open.canvas].as_ref().unwrap().1.thumbnails.len()
        };
        let layers = thumbnails(bench.front());
        assert!(layers > 0);

        bench.run(Command::Grid);
        // The old picture stays up until the new one comes.
        assert!(Arc::ptr_eq(&before, picture(bench.front()).unwrap()));
        assert_eq!(bench.work(), 1);
        assert!(!Arc::ptr_eq(&before, picture(bench.front()).unwrap()));
        assert_eq!(thumbnails(bench.front()), layers);

        // A drawing that comes back for a setting since changed is dropped.
        let stale = bench.front().drawing;
        bench.run(Command::Grid);
        let shown = picture(bench.front()).unwrap().clone();
        bench.heard(Reply::Drawn {
            serial: stale,
            canvas: 0,
            drawn: Some(Drawn {
                picture: before.clone(),
                of: bench
                    .front()
                    .open
                    .as_ref()
                    .unwrap()
                    .loaded
                    .document
                    .canvases[0]
                    .clone(),
                thumbnails: Vec::new(),
            }),
        });
        assert!(Arc::ptr_eq(&shown, picture(bench.front()).unwrap()));
    }

    #[test]
    fn what_goes_wrong_is_said_and_nothing_is_lost() {
        let mut bench = Bench::new();
        bench.open("features/flow.graffle");
        bench.heard(Reply::Chosen(
            Purpose::Open,
            Some("/no/such/document.graffle".into()),
        ));
        bench.work();
        // The document that was open still is, and no window was made for
        // the one that could not be read.
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        assert!(bench.front().status().contains("cannot open"));

        bench.heard(Reply::Chosen(
            Purpose::Export,
            Some("/no/such/folder/flow.png".into()),
        ));
        assert!(bench.front().status().contains("exporting"));
        bench.work();
        assert!(bench.front().status().contains("not exported"));

        let to = std::env::temp_dir().join(format!("diagrand-app-{}.svg", std::process::id()));
        bench.heard(Reply::Chosen(Purpose::Export, Some(to.clone())));
        bench.work();
        assert!(bench.front().status().contains("exported to"));
        assert!(std::fs::read(&to).unwrap().starts_with(b"<svg"));
        let _ = std::fs::remove_file(&to);
    }

    #[test]
    fn requests_made_before_the_worker_comes_are_kept_for_it() {
        let mut win = Win::new(0);
        win.show(work::read(&repository_document("features/flow.graffle")).unwrap());
        assert_eq!(win.waiting.len(), 1);
        let (sender, mut requests) = unbounded_channel();
        win.employ(sender);
        assert!(win.waiting.is_empty());
        assert!(matches!(
            requests.try_recv(),
            Ok(Request::Draw {
                canvas: 0,
                grid: true,
                thumbnails: true,
                ..
            })
        ));
    }

    #[test]
    fn menus_say_what_can_be_done_now() {
        let mut bench = Bench::new();
        let entry = |win: &Win, wanted: Command| {
            let menus = win.menus();
            let (rows, commands) = number(&menus);
            rows.iter()
                .flat_map(|menu| &menu.rows)
                .find_map(|row| match row {
                    Row::Entry {
                        index,
                        enabled,
                        checked,
                        ..
                    } if commands[*index] == wanted => Some((*enabled, *checked)),
                    _ => None,
                })
        };
        // With nothing open there is nothing to export or magnify.
        assert_eq!(entry(bench.front(), Command::Open), Some((true, None)));
        assert_eq!(entry(bench.front(), Command::Export), Some((false, None)));
        assert_eq!(entry(bench.front(), Command::ZoomIn), Some((false, None)));
        assert_eq!(entry(bench.front(), Command::Canvas(0)), None);

        bench.open("features/flow.graffle");
        assert_eq!(entry(bench.front(), Command::Export), Some((true, None)));
        assert_eq!(
            entry(bench.front(), Command::Canvas(0)),
            Some((true, Some(true)))
        );
        assert_eq!(
            entry(bench.front(), Command::Canvas(1)),
            Some((true, Some(false)))
        );
        assert_eq!(
            entry(bench.front(), Command::PreviousCanvas),
            Some((false, None))
        );
        assert_eq!(
            entry(bench.front(), Command::NextCanvas),
            Some((true, None))
        );
        assert_eq!(
            entry(bench.front(), Command::Rulers),
            Some((true, Some(true)))
        );
        bench.run(Command::Rulers);
        bench.run(Command::NextCanvas);
        assert_eq!(
            entry(bench.front(), Command::Rulers),
            Some((true, Some(false)))
        );
        assert_eq!(
            entry(bench.front(), Command::NextCanvas),
            Some((false, None))
        );

        // In the window, every shortcut in the menus is a key; with the
        // system's menu bar only the keys that are in no menu are.
        let menus = bench.front().menus();
        let in_window = bench.front().keys(MenuStyle::InWindow, &menus);
        assert!(in_window.iter().any(|key| key.command == Command::Open));
        let beside_system = bench.front().keys(MenuStyle::System, &menus);
        assert_eq!(beside_system.len(), 9);
        assert!(
            beside_system
                .iter()
                .all(|key| matches!(key.command, Command::Arrow { .. } | Command::Delete))
        );
        // No key is bound twice.
        for (index, key) in in_window.iter().enumerate() {
            assert!(
                !in_window[..index]
                    .iter()
                    .any(|other| other.shortcut == key.shortcut),
                "{:?} is bound twice",
                key.shortcut
            );
        }
    }

    #[test]
    fn a_document_is_changed_undone_and_saved() {
        let mut bench = Bench::new();
        let copy = bench.open_copy("features/flow.graffle", "edit");
        let before = picture(bench.front()).unwrap().clone();
        assert_eq!(where_is(&bench, 3).x, 60.0);
        for command in [Command::Save, Command::Undo, Command::Redo, Command::Delete] {
            assert!(!enabled(&bench, command), "{command:?}");
        }

        // A change is made with the engine's own command, and the canvas is
        // drawn again, small pictures and all.
        let moved = Change::Move {
            canvas: 0,
            graphics: vec![3],
            by: Vec2::new(40.0, 0.0),
        };
        assert!(bench.front_mut().change(&moved));
        assert_eq!(where_is(&bench, 3).x, 100.0);
        assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
        assert_eq!(bench.work(), 1);
        let after = picture(bench.front()).unwrap().clone();
        assert!(!Arc::ptr_eq(&before, &after));
        let open = bench.front().open.as_ref().unwrap();
        assert_eq!(open.drawn[0].as_ref().unwrap().1.thumbnails.len(), 2);
        assert!(enabled(&bench, Command::Save) && enabled(&bench, Command::Undo));
        assert!(!enabled(&bench, Command::Redo));

        // Undone, the document is as its file has it again.
        bench.run(Command::Undo);
        assert_eq!(where_is(&bench, 3).x, 60.0);
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        assert!(enabled(&bench, Command::Redo) && !enabled(&bench, Command::Save));
        bench.run(Command::Redo);
        assert_eq!(where_is(&bench, 3).x, 100.0);
        bench.work();

        // What cannot be done is said, and changes nothing.
        let label = Change::Move {
            canvas: 0,
            graphics: vec![9],
            by: Vec2::new(5.0, 5.0),
        };
        assert!(!bench.front_mut().change(&label));
        assert!(
            bench.front().status().contains("label of line #6"),
            "{}",
            bench.front().status()
        );

        // What is selected is deleted; a line it was joined to is let go.
        bench.front_mut().open.as_mut().unwrap().selection = vec![1];
        assert!(enabled(&bench, Command::Delete));
        bench.run(Command::Delete);
        let open = bench.front().open.as_ref().unwrap();
        assert!(open.loaded.document.canvases[0].find(1).is_none());
        assert!(open.selection.is_empty());
        assert!(!enabled(&bench, Command::Delete));
        bench.work();

        // Saved, the file holds the document and the window says so.
        let read_before = std::fs::read(&copy).unwrap();
        bench.run(Command::Save);
        assert_eq!(bench.front().status().rsplit(" — ").next(), Some("saving"));
        assert_eq!(bench.work(), 1);
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        assert!(bench.front().status().ends_with("saved"));
        assert_ne!(std::fs::read(&copy).unwrap(), read_before);
        let again = crate::work::read(&copy).unwrap();
        assert!(again.document.canvases[0].find(1).is_none());
        assert_eq!(
            again.document.canvases[0]
                .find(3)
                .unwrap()
                .bounds()
                .unwrap()
                .x,
            100.0
        );
        // Nothing more to save; and undoing past the save makes it edited
        // again.
        bench.run(Command::Save);
        assert_eq!(bench.work(), 0);
        bench.run(Command::Undo);
        assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);

        // A window with changes unsaved does not close when it is asked
        // to: it asks whether to save them, once however often it is told.
        let front = bench.app.front;
        bench.work();
        bench.app.close(front);
        bench.app.close(front);
        assert_eq!(bench.app.windows.len(), 1);
        assert_eq!(bench.work(), 1, "one question");
        // Cancelled, it stays as it was, and can be asked again.
        bench.heard(Reply::Answered(Answer::Cancel));
        assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
        assert!(bench.app.running);
        // An answer nobody is waiting for does nothing.
        bench.heard(Reply::Answered(Answer::Discard));
        assert_eq!(bench.app.windows.len(), 1);
        // Told to save, it writes the file, and closes when that is done.
        bench.app.close(front);
        assert_eq!(bench.work(), 1);
        let before = std::fs::read(&copy).unwrap();
        bench.app.heard(front, Reply::Answered(Answer::Save));
        assert_eq!(bench.app.windows.len(), 1, "not before it is written");
        bench.work();
        assert!(bench.app.windows.is_empty() && !bench.app.running);
        assert_ne!(std::fs::read(&copy).unwrap(), before);
        let _ = std::fs::remove_dir_all(copy.parent().unwrap());
    }

    #[test]
    fn quitting_asks_about_each_document_with_changes() {
        // With nothing to lose the program ends at once.
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "quit-clean");
        bench.run(Command::Quit);
        assert!(!bench.app.running);
        // The event loop is told when the toolkit asks whether to go on,
        // and not before.
        assert!(!bench.app.ended.is_set());
        assert!(!bench.app.keep_running() && bench.app.ended.is_set());

        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "quit-first");
        let first = bench.app.front;
        let copy = bench.open_copy("features/flow.graffle", "quit-second");
        let second = bench.app.front;
        let moved = Change::Move {
            canvas: 0,
            graphics: vec![3],
            by: Vec2::new(40.0, 0.0),
        };
        for id in [first, second] {
            assert!(bench.app.win(id).unwrap().change(&moved));
        }
        bench.work();
        let leaving = |bench: &mut Bench, id| bench.app.win(id).unwrap().leaving;

        // The first document with changes is asked about, and its window
        // is the one the menus now speak for.
        bench.app.run(second, Command::Quit);
        assert!(bench.app.running && bench.app.quitting);
        assert_eq!(bench.app.front, first);
        assert_eq!(leaving(&mut bench, first), Some(Leaving::Asked));
        assert_eq!(leaving(&mut bench, second), None, "one at a time");
        // Not saved: that window goes, and the next is asked about.
        bench.app.heard(first, Reply::Answered(Answer::Discard));
        assert_eq!(bench.app.windows.len(), 1);
        assert_eq!(leaving(&mut bench, second), Some(Leaving::Asked));
        // Cancelled: the program goes on, with that window as it was.
        bench.app.heard(second, Reply::Answered(Answer::Cancel));
        assert!(bench.app.running && !bench.app.quitting);
        assert_eq!(leaving(&mut bench, second), None);
        assert_eq!(bench.app.windows.len(), 1);
        // Closing a window later does not end the program by itself
        // because it was once asked to: here it is the last, so it does.
        let before = std::fs::read(&copy).unwrap();
        bench.app.run(second, Command::Quit);
        bench.app.heard(second, Reply::Answered(Answer::Discard));
        assert!(!bench.app.running);
        assert_eq!(std::fs::read(&copy).unwrap(), before, "nothing was written");
        let _ = std::fs::remove_dir_all(copy.parent().unwrap());
    }

    #[test]
    fn what_the_pointer_did_on_the_canvas_changes_the_document() {
        let mut bench = Bench::new();
        let copy = bench.open_copy("features/flow.graffle", "gesture");
        let bounds = |bench: &Bench, id: i64| {
            let open = bench.front().open.as_ref().unwrap();
            open.loaded.document.canvases[0]
                .find(id)
                .unwrap()
                .bounds()
                .unwrap()
        };
        // Choosing changes no document.
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![3])));
        assert_eq!(bench.front().open.as_ref().unwrap().selection, [3]);
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        assert_eq!(bench.work(), 0);

        // A drag moves, and the line to what moved follows.
        bench.front_mut().pressed(Report::Done(Gesture::Move {
            graphics: vec![3],
            by: Vec2::new(40.0, 20.0),
        }));
        assert_eq!(bounds(&bench, 3).origin(), kurbo::Point::new(100.0, 350.0));
        assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
        assert_eq!(bench.work(), 1);
        // What was selected still is.
        assert_eq!(bench.front().open.as_ref().unwrap().selection, [3]);

        // A handle resizes; one undo takes back one press.
        bench.front_mut().pressed(Report::Done(Gesture::Resize {
            graphic: 3,
            bounds: diagrand_model::Rect::new(100.0, 350.0, 200.0, 80.0),
        }));
        assert_eq!(bounds(&bench, 3).width, 200.0);
        bench.run(Command::Undo);
        assert_eq!(
            bounds(&bench, 3),
            diagrand_model::Rect::new(100.0, 350.0, 160.0, 60.0)
        );
        bench.run(Command::Undo);
        assert_eq!(bounds(&bench, 3).x, 60.0);

        // Turning to another canvas lets the selection go.
        bench.run(Command::NextCanvas);
        assert!(bench.front().open.as_ref().unwrap().selection.is_empty());
        let _ = std::fs::remove_dir_all(copy.parent().unwrap());
    }

    #[test]
    fn a_drag_is_shown_as_it_goes_and_changes_the_document_once() {
        let mut bench = Bench::new();
        let copy = bench.open_copy("features/flow.graffle", "trying");
        let shown = |bench: &Bench, id: i64| {
            let open = bench.front().open.as_ref().unwrap();
            open.shown().canvases[0]
                .find(id)
                .unwrap()
                .bounds()
                .unwrap()
                .x
        };
        let held = |bench: &Bench, id: i64| {
            let open = bench.front().open.as_ref().unwrap();
            open.session.document().canvases[0]
                .find(id)
                .unwrap()
                .bounds()
                .unwrap()
                .x
        };
        let moved = |by: f64| Gesture::Move {
            graphics: vec![3],
            by: Vec2::new(by, 0.0),
        };
        let before = picture(bench.front()).unwrap().clone();

        // Part way through a drag: what is shown is the document as the
        // drag would leave it, drawn again; the document itself is as it
        // was, and there is nothing to undo or to save.
        bench.front_mut().pressed(Report::Trying(Some(moved(10.0))));
        assert_eq!((shown(&bench, 3), held(&bench, 3)), (70.0, 60.0));
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        assert!(!bench.front().open.as_ref().unwrap().session.can_undo());
        assert_eq!(bench.work(), 1);
        let part_way = picture(bench.front()).unwrap().clone();
        assert!(!Arc::ptr_eq(&before, &part_way));

        // The pointer moves on faster than the canvas is drawn: one
        // drawing is in hand at a time, and the next is of wherever the
        // drag has got to by then.
        for by in [20.0, 30.0, 40.0, 50.0] {
            bench.front_mut().pressed(Report::Trying(Some(moved(by))));
        }
        assert_eq!(shown(&bench, 3), 110.0);
        assert_eq!(bench.work(), 2);
        assert!(!Arc::ptr_eq(&part_way, picture(bench.front()).unwrap()));

        // Let go: the change is made once, and one undo takes it back.
        bench.front_mut().pressed(Report::Done(moved(50.0)));
        assert_eq!((shown(&bench, 3), held(&bench, 3)), (110.0, 110.0));
        assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
        bench.work();
        bench.run(Command::Undo);
        assert_eq!(held(&bench, 3), 60.0);
        assert!(!bench.front().open.as_ref().unwrap().session.can_undo());
        bench.work();

        // Dragged back to where it began, the document is shown as it is.
        bench.front_mut().pressed(Report::Trying(Some(moved(25.0))));
        bench.front_mut().pressed(Report::Trying(None));
        assert_eq!((shown(&bench, 3), held(&bench, 3)), (60.0, 60.0));
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        bench.work();

        // A point of a line is dragged the same way. #7's ends are both
        // attached, so nothing comes of trying to move one.
        bench.front_mut().pressed(Report::Done(Gesture::MovePoint {
            line: 7,
            point: 0,
            to: kurbo::Point::new(10.0, 10.0),
        }));
        assert!(
            bench.front().status().contains("attached"),
            "{}",
            bench.front().status()
        );
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        let _ = std::fs::remove_dir_all(copy.parent().unwrap());
    }

    #[test]
    fn a_label_slides_along_its_line_and_can_be_deleted_alone() {
        let mut bench = Bench::new();
        let copy = bench.open_copy("features/flow.graffle", "label");
        // The label #9 is half way along line #6.
        let label = |bench: &Bench| {
            let open = bench.front().open.as_ref().unwrap();
            let canvas = &open.shown().canvases[0];
            let graphic = canvas.find(9).unwrap();
            let attached = graphic.as_shape().unwrap().label_of.clone().unwrap();
            let carried = diagrand_geom::route(canvas.find(6).unwrap(), canvas)
                .unwrap()
                .label_center(attached.position, attached.offset)
                .unwrap();
            (
                attached.position,
                graphic.bounds().unwrap().center(),
                carried,
            )
        };
        assert_eq!(label(&bench).0, 0.5);
        let slid = |position: f64| Gesture::SlideLabel { label: 9, position };

        // Shown as it is slid, without the document changing.
        bench.front_mut().pressed(Report::Trying(Some(slid(0.8))));
        let (position, at, carried) = label(&bench);
        assert_eq!(position, 0.8);
        assert!(at.distance(carried) < 0.01, "{at:?} against {carried:?}");
        assert_eq!(bench.titles(), ["flow.graffle — Diagrand"]);
        bench.work();

        // Let go: it is there, on its line, and one undo puts it back.
        bench.front_mut().pressed(Report::Done(slid(0.25)));
        let (position, at, carried) = label(&bench);
        assert_eq!(position, 0.25);
        assert!(at.distance(carried) < 0.01);
        assert_eq!(bench.titles(), ["flow.graffle — edited — Diagrand"]);
        bench.work();
        bench.run(Command::Undo);
        assert_eq!(label(&bench).0, 0.5);

        // Selected and deleted, the label goes and its line stays.
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![9])));
        bench.run(Command::Delete);
        let open = bench.front().open.as_ref().unwrap();
        let canvas = &open.loaded.document.canvases[0];
        assert!(canvas.find(9).is_none() && canvas.find(6).is_some());
        let _ = std::fs::remove_dir_all(copy.parent().unwrap());
    }

    /// A place for messages to go when there is no window to take them.
    #[derive(Debug)]
    struct Nowhere;

    impl xilem::core::RawProxy for Nowhere {
        fn send_message(
            &self,
            _path: Arc<[xilem::core::ViewId]>,
            _message: xilem::core::SendMessage,
        ) -> Result<(), xilem::core::ProxyError> {
            Ok(())
        }

        fn dyn_debug(&self) -> &dyn std::fmt::Debug {
            self
        }
    }

    /// A picture of a window: the colour at each place.
    struct Painted {
        width: u32,
        pixels: Vec<[u8; 4]>,
    }

    impl Painted {
        fn at(&self, x: u32, y: u32) -> [u8; 4] {
            self.pixels[(y * self.width + x) as usize]
        }

        /// The places along a row that are a colour.
        fn along(&self, y: u32, colour: [u8; 4]) -> Vec<u32> {
            (0..self.width)
                .filter(|&x| self.at(x, y) == colour)
                .collect()
        }

        /// How many colours there are along part of a row.
        fn colours(&self, x: std::ops::Range<u32>, y: u32) -> usize {
            x.map(|x| self.at(x, y))
                .collect::<std::collections::HashSet<_>>()
                .len()
        }
    }

    /// The front window's contents as first built, painted with no window.
    fn painted(bench: &mut Bench, name: &str) -> Painted {
        use masonry_testing::{TestHarness, TestHarnessParams};
        use xilem::core::View as _;
        use xilem::masonry::core::Widget as _;
        use xilem::masonry::properties::Dimensions;
        use xilem::masonry::widgets::Passthrough;

        let runtime = Arc::new(xilem::tokio::runtime::Runtime::new().unwrap());
        let mut ctx = xilem::ViewCtx::new(Arc::new(Nowhere), runtime);
        let contents = view(bench.app.menus, bench.front());
        let (pod, _state) = contents.build(&mut ctx, &mut bench.app);
        let mut harness = TestHarness::create_with(
            xilem::masonry::theme::default_property_set(),
            Passthrough::new(pod.new_widget)
                .prepare()
                .with_props(Dimensions::MAX),
            TestHarnessParams::default().with_size((900, 600)),
        );
        let picture = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            picture
                .save(Path::new(&directory).join(format!("{name}.png")))
                .unwrap();
        }
        // Building the window gave it a worker of its own. The bench's is
        // put back, so that work is still done when told.
        let front = bench.app.front;
        if let Some((_, sender, _)) = bench.workers.iter().find(|(id, ..)| *id == front) {
            let sender = sender.clone();
            bench.app.win(front).unwrap().employ(sender);
        }
        Painted {
            width: picture.width(),
            pixels: picture.pixels().map(|pixel| pixel.0).collect(),
        }
    }

    /// Builds a window's contents with no screen, sends them an event, and
    /// passes what the widgets report to the views, as the toolkit does.
    /// Returns how many reports there were.
    ///
    /// Every one must be answered with an action. That is what has the
    /// toolkit ask the program again what it shows; any other answer leaves
    /// the windows and the menu bar as they were until something else
    /// happens, which once left the menus speaking for the wrong window.
    fn told(bench: &mut Bench, id: WindowId, event: xilem::masonry::core::TextEvent) -> usize {
        driven(
            bench,
            id,
            vec![Box::new(move |harness| {
                harness.process_text_event(event);
            })],
        )
    }

    /// The window's contents under test: the toolkit's own wrapper round
    /// what the program builds.
    type Shown = masonry_testing::TestHarness<xilem::masonry::widgets::Passthrough>;

    /// One thing done to a window under test.
    type Step = Box<dyn FnOnce(&mut Shown)>;

    /// As [`told`], for anything that can be done to a window: each step
    /// is carried out, and what the widgets then report is passed to the
    /// views. The views are not built again between the steps. Returns how
    /// many reports the last step led to.
    fn driven(bench: &mut Bench, id: WindowId, steps: Vec<Step>) -> usize {
        use masonry_testing::{TestHarness, TestHarnessParams};
        use xilem::core::{DynMessage, MessageCtx, MessageResult, View as _, ViewPathTracker as _};
        use xilem::masonry::core::Widget as _;
        use xilem::masonry::properties::Dimensions;
        use xilem::masonry::widgets::Passthrough;

        let runtime = Arc::new(xilem::tokio::runtime::Runtime::new().unwrap());
        let mut ctx = xilem::ViewCtx::new(Arc::new(Nowhere), runtime);
        let contents = view(bench.app.menus, bench.app.win(id).unwrap());
        let (pod, mut state) = contents.build(&mut ctx, &mut bench.app);
        let mut harness = TestHarness::create_with(
            xilem::masonry::theme::default_property_set(),
            Passthrough::new(pod.new_widget)
                .prepare()
                .with_props(Dimensions::MAX),
            TestHarnessParams::default().with_size((900, 600)),
        );
        host::give_keys(harness.render_root());
        // What laying the window out reported (the canvas, its
        // magnification) is passed on too, but not counted.
        let mut reports = 0;
        for step in std::iter::once(None).chain(steps.into_iter().map(Some)) {
            if let Some(step) = step {
                step(&mut harness);
                reports = 0;
            }
            while let Some((action, widget)) = harness.pop_action_erased() {
                let path = ctx.get_id_path(widget).expect("a widget of a view").clone();
                let mut message =
                    MessageCtx::new(std::mem::take(ctx.environment()), path, DynMessage(action));
                let answer = harness.edit_root_widget(|mut root| {
                    let mut inside = Passthrough::child_mut(&mut root);
                    contents.message(&mut state, &mut message, inside.downcast(), &mut bench.app)
                });
                assert!(
                    matches!(answer, MessageResult::Action(())),
                    "answered {answer:?}"
                );
                reports += 1;
            }
        }
        reports
    }

    /// Where a graphic of the first canvas is, in the window in front.
    fn where_is(bench: &Bench, id: i64) -> diagrand_model::Rect {
        let open = bench.front().open.as_ref().unwrap();
        open.loaded.document.canvases[0]
            .find(id)
            .unwrap()
            .bounds()
            .unwrap()
    }

    /// Whether the menus of the window in front let a command be run.
    fn enabled(bench: &Bench, command: Command) -> bool {
        bench
            .front()
            .menus()
            .iter()
            .flat_map(|menu| menu.items.iter())
            .find_map(|item| match item {
                Item::Entry(entry) if entry.command == command => Some(entry.enabled),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn the_menus_follow_the_window_in_front() {
        use xilem::masonry::core::TextEvent;

        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "front");
        let first = bench.app.front;
        bench.open_copy("probes/strokes.graffle", "front");
        let second = bench.app.front;
        assert_ne!(first, second);

        // Something is changed in the first window, the second comes to the
        // front, and then the first again.
        assert!(bench.app.win(first).unwrap().change(&Change::Move {
            canvas: 0,
            graphics: vec![3],
            by: Vec2::new(40.0, 0.0),
        }));
        bench.work();
        assert_eq!(
            told(&mut bench, first, TextEvent::WindowFocusChange(false)),
            1
        );
        assert_eq!(
            told(&mut bench, second, TextEvent::WindowFocusChange(true)),
            1
        );
        assert_eq!(bench.app.front, second);
        assert!(!enabled(&bench, Command::Undo), "nothing to undo there");
        assert_eq!(
            told(&mut bench, second, TextEvent::WindowFocusChange(false)),
            1
        );
        assert_eq!(
            told(&mut bench, first, TextEvent::WindowFocusChange(true)),
            1
        );
        assert_eq!(bench.app.front, first);
        // Undo is the first window's again, and undoes what was done there.
        assert!(enabled(&bench, Command::Undo));
        bench.app.run(bench.app.front, Command::Undo);
        let open = bench.app.win(first).unwrap().open.as_ref().unwrap();
        assert!(!open.edited() && !open.session.can_undo());
    }

    #[test]
    fn the_whole_window_is_laid_out() {
        const PAGE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
        let mut bench = Bench::new();
        let empty = painted(&mut bench, "window-empty");
        // The menu bar runs along the top, with its titles in it.
        assert!(empty.colours(0..200, 13) > 2, "no menu titles");

        bench.open("features/flow.graffle");
        // With a shape and a line selected the inspector has every part.
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![1, 5])));
        painted(&mut bench, "window-inspector");
        bench.run(Command::Pick("fill.color"));
        painted(&mut bench, "window-picker");
        bench.run(Command::Pick("fill.color"));
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(Vec::new())));
        let open = painted(&mut bench, "window-open");
        assert!(open.colours(0..200, 13) > 2, "no menu titles");
        // The page is showing, to the right of the list of canvases.
        // (Along a row that passes under the small pictures of the layers,
        // which are pages too.)
        let page = open.along(440, PAGE);
        assert!(page.len() > 300, "the page is {} pixels wide", page.len());
        assert!(
            f64::from(page[0]) > SIDEBAR_WIDTH,
            "the page starts at {}",
            page[0]
        );

        // Without the list, the page has the width to itself.
        bench.run(Command::Sidebar);
        let wide = painted(&mut bench, "window-no-sidebar");
        let wider = wide.along(440, PAGE).len();
        assert!(wider > page.len(), "{wider} against {}", page.len());

        // With the system's menu bar there is none in the window, and
        // everything sits higher.
        let top = |picture: &Painted| (0..600).find(|&y| picture.at(300, y) == PAGE);
        bench.app.menus = MenuStyle::System;
        let system = painted(&mut bench, "window-system-menus");
        assert!(
            top(&system) < top(&wide),
            "{:?}",
            (top(&system), top(&wide))
        );
    }

    #[test]
    fn an_end_of_a_line_dragged_to_another_shape_joins_it() {
        use diagrand_engine::session::EndPlace;

        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "line-end");
        let head_of = |bench: &Bench, id: i64| {
            let open = bench.front().open.as_ref().unwrap();
            let line = open.shown().canvases[0].find(id).unwrap();
            line.as_line()
                .unwrap()
                .head
                .as_ref()
                .map(|head| head.target)
        };
        // #5 runs from the circle #1 to the diamond #2.
        assert_eq!(head_of(&bench, 5), Some(2));
        let onto = |to| Gesture::SetEnd {
            line: 5,
            head: true,
            to,
        };
        // While its head is dragged the window shows it as it would be,
        // and the document is not yet changed.
        bench
            .front_mut()
            .pressed(Report::Trying(Some(onto(EndPlace::On(3)))));
        assert_eq!(head_of(&bench, 5), Some(3));
        assert!(!bench.front().open.as_ref().unwrap().edited());
        // Let go over #3, it is attached to it: one step, which undoes.
        bench
            .front_mut()
            .pressed(Report::Done(onto(EndPlace::On(3))));
        bench.work();
        assert_eq!(head_of(&bench, 5), Some(3));
        assert!(bench.front().open.as_ref().unwrap().edited());
        // Dragged off to nowhere, it is attached to nothing.
        let nowhere = EndPlace::Free(diagrand_model::Point::new(400.0, 450.0));
        bench.front_mut().pressed(Report::Done(onto(nowhere)));
        assert_eq!(head_of(&bench, 5), None);
        bench.run(Command::Undo);
        bench.run(Command::Undo);
        assert_eq!(head_of(&bench, 5), Some(2));
        assert!(!bench.front().open.as_ref().unwrap().edited());
        // What cannot be is said, and changes nothing: joined to itself.
        bench
            .front_mut()
            .pressed(Report::Done(onto(EndPlace::On(1))));
        assert_eq!(head_of(&bench, 5), Some(2));
        assert!(bench.front().status().contains("itself"));
    }

    #[test]
    fn a_tool_draws_once_and_what_it_drew_is_selected() {
        use diagrand_engine::session::EndPlace;

        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "tools");
        let ticked = |bench: &Bench| -> Vec<String> {
            let menus = bench.front().menus();
            let tools = menus.iter().find(|menu| menu.title == "Tools").unwrap();
            tools
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::Entry(entry) if entry.checked == Some(true) => Some(entry.label.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(ticked(&bench), ["Select"]);
        // The shape tool, set to draw circles.
        bench.run(Command::DrawShape("Circle"));
        assert_eq!(bench.front().tool, Mode::Shape);
        assert_eq!(ticked(&bench), ["Circle"]);
        // As its box is dragged out the shape shows, and is not yet made.
        let drawn = Gesture::AddShape {
            bounds: diagrand_model::Rect::new(500.0, 400.0, 90.0, 60.0),
        };
        bench
            .front_mut()
            .pressed(Report::Trying(Some(drawn.clone())));
        assert!(!bench.front().open.as_ref().unwrap().edited());
        bench.front_mut().pressed(Report::Done(drawn));
        bench.work();
        // Made, it is selected, and the tool is put down.
        let open = bench.front().open.as_ref().unwrap();
        let [made] = open.selection[..] else {
            panic!("{:?}", open.selection);
        };
        let shape = open.loaded.document.canvases[0].find(made).unwrap();
        assert_eq!(shape.as_shape().unwrap().shape, "Circle");
        assert_eq!(where_is(&bench, made).width, 90.0);
        assert_eq!(bench.front().tool, Mode::Select);
        assert_eq!(ticked(&bench), ["Select"]);

        // The line tool, from the new circle to #3.
        bench.run(Command::DrawLine);
        assert_eq!(ticked(&bench), ["Line"]);
        bench.front_mut().pressed(Report::Done(Gesture::AddLine {
            tail: EndPlace::On(made),
            head: EndPlace::On(3),
        }));
        let open = bench.front().open.as_ref().unwrap();
        let [line] = open.selection[..] else {
            panic!("{:?}", open.selection);
        };
        let joins = open.loaded.document.canvases[0].find(line).unwrap();
        let joins = joins.as_line().unwrap();
        assert_eq!(joins.tail.as_ref().map(|tail| tail.target), Some(made));
        assert_eq!(joins.head.as_ref().map(|head| head.target), Some(3));
        assert_eq!(bench.front().tool, Mode::Select);
        // Each was one step: undone, neither is there.
        bench.run(Command::Undo);
        bench.run(Command::Undo);
        assert!(!bench.front().open.as_ref().unwrap().edited());
        // What cannot be drawn is said, and the tool stays in hand.
        bench.run(Command::DrawLine);
        bench.front_mut().pressed(Report::Done(Gesture::AddLine {
            tail: EndPlace::On(1),
            head: EndPlace::On(9),
        }));
        assert_eq!(bench.front().tool, Mode::Line);
        assert!(
            bench
                .front()
                .status()
                .contains("not something a line can join")
        );
    }

    #[test]
    fn words_typed_on_the_canvas_become_the_shapes_text() {
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "typing");
        let text_of = |bench: &Bench, id: i64| {
            let open = bench.front().open.as_ref().unwrap();
            let graphic = open.shown().canvases[0].find(id).unwrap();
            diagrand_engine::properties::find("text")
                .unwrap()
                .read(graphic)
        };
        let plain_keys = |bench: &Bench| -> Vec<String> {
            let menus = bench.front().menus();
            let entries = menus.iter().flat_map(|menu| &menu.items);
            entries
                .filter_map(|item| match item {
                    Item::Entry(entry) if entry.shortcut.is_some_and(|key| !key.primary) => {
                        Some(entry.label.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        assert_eq!(text_of(&bench, 1).as_deref(), Some("Start"));
        assert_eq!(
            plain_keys(&bench),
            ["Delete", "Select", "Rectangle", "Line", "Text"]
        );
        let set = |text: &str| Gesture::SetText {
            graphic: 1,
            text: text.to_owned(),
        };

        // Typing begins: no key runs a command by itself, since every key
        // is a letter, and the picture is drawn without the words.
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![1])));
        bench.front_mut().pressed(Report::Typing(true));
        bench.front_mut().pressed(Report::Trying(Some(set(""))));
        assert_eq!(plain_keys(&bench), [] as [&str; 0]);
        assert!(!enabled(&bench, Command::Delete));
        assert_eq!(
            text_of(&bench, 1).unwrap_or_default(),
            "",
            "as it is shown meanwhile"
        );
        assert!(!bench.front().open.as_ref().unwrap().edited());
        let keys = bench
            .front()
            .keys(MenuStyle::System, &bench.front().menus());
        assert!(keys.is_empty(), "the arrows are the editor's");

        // It ends: the words are the shape's, in one step.
        bench.front_mut().pressed(Report::Done(set("Go")));
        bench.front_mut().pressed(Report::Typing(false));
        bench.work();
        assert_eq!(text_of(&bench, 1).as_deref(), Some("Go"));
        assert_eq!(plain_keys(&bench).len(), 5);
        bench.run(Command::Undo);
        assert_eq!(text_of(&bench, 1).as_deref(), Some("Start"));
        // Ended with nothing changed, the words show again.
        bench.front_mut().pressed(Report::Trying(Some(set(""))));
        bench.front_mut().pressed(Report::Trying(None));
        assert_eq!(text_of(&bench, 1).as_deref(), Some("Start"));
        // With every word taken out, the shape has no text.
        bench.front_mut().pressed(Report::Done(set("")));
        assert_eq!(text_of(&bench, 1).unwrap_or_default(), "");
        bench.run(Command::Undo);

        // The text tool: words typed where there was nothing stand there,
        // are selected, and the tool is put down.
        bench.run(Command::WriteText);
        assert_eq!(bench.front().tool, Mode::Text);
        bench.front_mut().pressed(Report::Done(Gesture::AddText {
            at: diagrand_model::Point::new(500.0, 400.0),
            text: "A note".to_owned(),
        }));
        let open = bench.front().open.as_ref().unwrap();
        let [made] = open.selection[..] else {
            panic!("{:?}", open.selection);
        };
        assert_eq!(text_of(&bench, made).as_deref(), Some("A note"));
        assert_eq!(where_is(&bench, made).x, 500.0);
        assert_eq!(bench.front().tool, Mode::Select);
        // Typed over a shape with the text tool, it is put down as well.
        bench.run(Command::WriteText);
        bench.front_mut().pressed(Report::Done(set("Begin")));
        assert_eq!(bench.front().tool, Mode::Select);
        assert_eq!(text_of(&bench, 1).as_deref(), Some("Begin"));
    }

    #[test]
    fn what_is_cut_or_copied_is_pasted_in_any_window() {
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "paste-first");
        let first = bench.app.front;
        let count = |bench: &mut Bench, id: WindowId| {
            let open = bench.app.win(id).unwrap().open.as_ref().unwrap();
            open.loaded.document.canvases[0].graphics().count()
        };
        let all = count(&mut bench, first);
        // With nothing selected there is nothing to cut or copy, and with
        // nothing copied nothing to paste.
        for command in [Command::Cut, Command::Copy, Command::Paste] {
            assert!(!enabled(&bench, command), "{command:?}");
        }
        bench.run(Command::Copy);
        bench.run(Command::Paste);
        assert_eq!(count(&mut bench, first), all);

        // #3 copied and pasted: the copy is a step aside, and selected.
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![3])));
        assert!(enabled(&bench, Command::Copy) && !enabled(&bench, Command::Paste));
        bench.run(Command::Copy);
        assert!(enabled(&bench, Command::Paste));
        assert_eq!(count(&mut bench, first), all, "copying changes nothing");
        bench.run(Command::Paste);
        assert_eq!(count(&mut bench, first), all + 1);
        let [copy] = bench.front().open.as_ref().unwrap().selection[..] else {
            panic!("the copy is not selected");
        };
        let at = where_is(&bench, copy);
        assert_eq!((at.x, at.y), (60.0 + PASTE_STEP, 330.0 + PASTE_STEP));
        // Pasted again, the next is a step farther, not on the last.
        bench.run(Command::Paste);
        let [second] = bench.front().open.as_ref().unwrap().selection[..] else {
            panic!("the copy is not selected");
        };
        assert_eq!(where_is(&bench, second).x, 60.0 + 2.0 * PASTE_STEP);
        // Each pasting is a step to undo.
        bench.run(Command::Undo);
        bench.run(Command::Undo);
        assert_eq!(count(&mut bench, first), all);

        // Cut takes it away, with the line attached to it and that line's
        // label; pasted, it is back where it was.
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![3])));
        bench.run(Command::Cut);
        assert_eq!(count(&mut bench, first), all - 3);
        bench.run(Command::Paste);
        let [back] = bench.front().open.as_ref().unwrap().selection[..] else {
            panic!("what was cut is not selected");
        };
        let at = where_is(&bench, back);
        assert_eq!((at.x, at.y), (60.0, 330.0));

        // A second window pastes what the first cut.
        bench.open_copy("probes/strokes.graffle", "paste-second");
        let second = bench.app.front;
        assert_ne!(first, second);
        assert!(enabled(&bench, Command::Paste));
        let before = count(&mut bench, second);
        bench.run(Command::Paste);
        assert_eq!(count(&mut bench, second), before + 1);
        assert!(bench.front().open.as_ref().unwrap().edited());
        // A label by itself is nothing to copy: what was cut stays.
        bench
            .app
            .win(first)
            .unwrap()
            .pressed(Report::Done(Gesture::Select(vec![10])));
        bench.app.run(first, Command::Copy);
        bench.run(Command::Paste);
        assert_eq!(count(&mut bench, second), before + 2);
        // While words are typed, the keys for these are the editor's.
        bench.front_mut().pressed(Report::Typing(true));
        let menus = bench.front().menus();
        let entries = menus.iter().flat_map(|menu| &menu.items);
        for item in entries {
            if let Item::Entry(entry) = item
                && matches!(entry.command, Command::Cut | Command::Copy | Command::Paste)
            {
                assert!(
                    entry.shortcut.is_none() && !entry.enabled,
                    "{}",
                    entry.label
                );
            }
        }
    }

    #[test]
    fn the_arrange_menu_runs_the_engines_commands_on_what_is_selected() {
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "arrange");
        let select = |bench: &mut Bench, ids: &[i64]| {
            bench
                .front_mut()
                .pressed(Report::Done(Gesture::Select(ids.to_vec())));
        };
        let selection = |bench: &Bench| bench.front().open.as_ref().unwrap().selection.clone();
        let count = |bench: &Bench| {
            let open = bench.front().open.as_ref().unwrap();
            open.loaded.document.canvases[0].graphics().count()
        };
        // With nothing selected none of it can be done; with one thing,
        // what needs only one.
        assert!(!enabled(&bench, Command::Duplicate));
        assert!(!enabled(&bench, Command::Order(Depth::Front)));
        select(&mut bench, &[1]);
        assert!(enabled(&bench, Command::Order(Depth::Front)));
        assert!(!enabled(&bench, Command::Group));
        assert!(!enabled(&bench, Command::Align(Along::Left)));

        // Select All chooses everything that may be changed, labels too.
        bench.run(Command::SelectAll);
        assert_eq!(selection(&bench).len(), count(&bench));
        // Aligned by their left edges with the first, the circle #1 at
        // x = 100: the diamond and #3 come to it. A label is not moved by
        // itself, so being selected makes no difference to it.
        select(&mut bench, &[1, 2, 3, 9]);
        assert!(enabled(&bench, Command::Distribute(Axis::Down)));
        bench.run(Command::Align(Along::Left));
        assert_eq!(where_is(&bench, 2).x, 100.0);
        assert_eq!(where_is(&bench, 3).x, 100.0);
        bench.run(Command::Undo);
        assert_eq!(where_is(&bench, 2).x, 80.0);

        // Duplicated, the copy is a step aside and is what is selected.
        select(&mut bench, &[3]);
        let before = count(&bench);
        bench.run(Command::Duplicate);
        assert_eq!(count(&bench), before + 1);
        let [copy] = selection(&bench)[..] else {
            panic!("the copy is not selected");
        };
        assert_eq!(where_is(&bench, copy).x, 60.0 + PASTE_STEP);

        // Grouped, the two are one, which is selected; ungrouped, they
        // are two again, and both selected.
        select(&mut bench, &[3, copy]);
        bench.run(Command::Group);
        let [group] = selection(&bench)[..] else {
            panic!("the group is not selected");
        };
        assert_eq!(count(&bench), before);
        bench.run(Command::Ungroup);
        let mut freed = selection(&bench);
        freed.sort_unstable();
        assert_eq!(freed, [3, copy]);
        assert!(
            bench
                .front()
                .open
                .as_ref()
                .unwrap()
                .loaded
                .document
                .canvases[0]
                .find(group)
                .is_none()
        );

        // Sent to the back, #3's copy is the first thing on its layer.
        select(&mut bench, &[copy]);
        bench.run(Command::Order(Depth::Back));
        let open = bench.front().open.as_ref().unwrap();
        let flow = open.loaded.document.canvases[0]
            .layers
            .iter()
            .find(|layer| layer.graphics.iter().any(|graphic| graphic.id == copy))
            .unwrap();
        assert_eq!(flow.graphics[0].id, copy);
        // While words are typed none of this has a key, nor can be run.
        bench.front_mut().pressed(Report::Typing(true));
        for command in [Command::SelectAll, Command::Duplicate, Command::Group] {
            assert!(!enabled(&bench, command), "{command:?}");
        }
    }

    #[test]
    fn the_inspector_sets_properties_of_what_is_selected() {
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "inspector");
        let read = |bench: &Bench, id: i64, name: &str| {
            let open = bench.front().open.as_ref().unwrap();
            let graphic = open.loaded.document.canvases[0].find(id).unwrap();
            properties::find(name).unwrap().read(graphic)
        };
        let select = |bench: &mut Bench, ids: &[i64]| {
            bench
                .front_mut()
                .pressed(Report::Done(Gesture::Select(ids.to_vec())));
        };
        let set = |name, to| Command::Set(name, Setting::To(to));
        // With nothing selected, nothing is set.
        bench.run(set("fill.color", "#F4CCCC"));
        assert!(!bench.front().open.as_ref().unwrap().edited());

        // A colour for the circle #1, and a wider stroke by steps.
        select(&mut bench, &[1]);
        bench.run(set("fill.color", "#F4CCCC"));
        assert_eq!(read(&bench, 1, "fill.color").as_deref(), Some("#F4CCCC"));
        assert_eq!(read(&bench, 1, "stroke.width").as_deref(), Some("1"));
        bench.run(Command::Set("stroke.width", Setting::Step(1.0)));
        bench.run(Command::Set("stroke.width", Setting::Step(1.0)));
        assert_eq!(read(&bench, 1, "stroke.width").as_deref(), Some("3"));
        // A number stops at the least it can be.
        for _ in 0..6 {
            bench.run(Command::Set("stroke.width", Setting::Step(-1.0)));
        }
        assert_eq!(read(&bench, 1, "stroke.width").as_deref(), Some("0"));

        // The note #11 has no fill: given a colour it is filled as well,
        // and the two are one step to undo.
        select(&mut bench, &[11]);
        assert_eq!(read(&bench, 11, "fill").as_deref(), Some("none"));
        bench.run(set("fill.color", "#FFF2CC"));
        assert_eq!(read(&bench, 11, "fill").as_deref(), Some("solid"));
        assert_eq!(read(&bench, 11, "fill.color").as_deref(), Some("#FFF2CC"));
        bench.run(Command::Undo);
        assert_eq!(read(&bench, 11, "fill").as_deref(), Some("none"));

        // With a shape and a line selected, each property goes to what
        // has it: the kind of line to the line, the fill to the shape.
        select(&mut bench, &[2, 5]);
        bench.run(set("line.type", "curved"));
        assert_eq!(read(&bench, 5, "line.type").as_deref(), Some("curved"));
        bench.run(set("fill", "none"));
        assert_eq!(read(&bench, 2, "fill").as_deref(), Some("none"));
        bench.run(set("head", "none"));
        assert_eq!(read(&bench, 5, "head").as_deref(), Some("none"));
        // Words: bigger, and to the left.
        select(&mut bench, &[3]);
        let size: f64 = read(&bench, 3, "font.size").unwrap().parse().unwrap();
        bench.run(Command::Set("font.size", Setting::Step(1.0)));
        bench.run(set("text.align", "left"));
        assert_eq!(
            read(&bench, 3, "font.size")
                .unwrap()
                .parse::<f64>()
                .unwrap(),
            size + 1.0
        );
        assert_eq!(read(&bench, 3, "text.align").as_deref(), Some("left"));
        assert_eq!(read(&bench, 3, "text").as_deref(), Some("Save record"));

        // The panel is shown and hidden from the View menu.
        assert!(bench.front().inspector);
        bench.run(Command::Inspector);
        assert!(!bench.front().inspector);
    }

    #[test]
    fn a_field_of_the_inspector_is_typed_in() {
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "fields");
        let read = |bench: &Bench, id: i64, name: &str| {
            let open = bench.front().open.as_ref().unwrap();
            let graphic = open.loaded.document.canvases[0].find(id).unwrap();
            properties::find(name).unwrap().read(graphic)
        };
        let plain_keys = |bench: &Bench| {
            let menus = bench.front().menus();
            let entries = menus.iter().flat_map(|menu| &menu.items);
            entries
                .filter(|item| {
                    matches!(item, Item::Entry(entry)
                        if entry.shortcut.is_some_and(|key| !key.primary))
                })
                .count()
        };
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![3])));
        assert!(plain_keys(&bench) > 0);

        // The keys come to the field for the width of #3, which is 160.
        // From then on no key runs a command by itself: a digit deleted
        // must not delete the shape.
        bench.front_mut().field_focus("width", true);
        assert!(bench.front().is_typing());
        assert_eq!(plain_keys(&bench), 0);
        assert!(!enabled(&bench, Command::Delete));
        // Typing changes nothing yet; Return sets it.
        bench.front_mut().field_typed("width", "20".to_owned());
        bench.front_mut().field_typed("width", "200".to_owned());
        assert_eq!(read(&bench, 3, "width").as_deref(), Some("160"));
        bench.front_mut().field_entered("width", "200");
        assert_eq!(read(&bench, 3, "width").as_deref(), Some("200"));
        assert!(bench.front().is_typing(), "the field keeps the keys");
        // What is no number is said to be none, and changes nothing.
        bench.front_mut().field_entered("width", "wide");
        assert_eq!(read(&bench, 3, "width").as_deref(), Some("200"));
        assert!(!bench.front().status().is_empty());
        // Typed and then left, a field is set as it was left.
        bench.front_mut().field_typed("width", " 180 ".to_owned());
        bench.front_mut().field_focus("width", false);
        assert_eq!(read(&bench, 3, "width").as_deref(), Some("180"));
        assert!(!bench.front().is_typing());
        assert!(plain_keys(&bench) > 0);
        // Left with nothing typed, nothing is set: no step to undo.
        bench.run(Command::Undo);
        bench.run(Command::Undo);
        assert!(!bench.front().open.as_ref().unwrap().edited());
        bench.front_mut().field_focus("width", true);
        bench.front_mut().field_focus("width", false);
        assert!(!bench.front().open.as_ref().unwrap().edited());

        // Any colour can be typed, with how much of it shows or without.
        bench.front_mut().field_focus("fill.color", true);
        bench.front_mut().field_entered("fill.color", "#3A7BD5");
        assert_eq!(read(&bench, 3, "fill.color").as_deref(), Some("#3A7BD5"));
        bench.front_mut().field_focus("fill.color", false);
        // And one picked from the squares is set the same way.
        bench.run(Command::Set(
            "stroke.color",
            Setting::Color([0x12, 0x34, 0x56, 0xFF]),
        ));
        assert_eq!(read(&bench, 3, "stroke.color").as_deref(), Some("#123456"));

        // The colours the document uses are offered, the typed one among
        // them now, and none of those that are offered anyway.
        let colours = &bench.front().open.as_ref().unwrap().colours;
        assert!(colours.contains(&[0x3A, 0x7B, 0xD5, 0xFF]), "{colours:?}");
        assert!(colours.contains(&[0x12, 0x34, 0x56, 0xFF]));
        assert!(!colours.contains(&[0xFF, 0xFF, 0xFF, 0xFF]));
        assert!(colours.len() <= SWATCHES.len());
        assert_eq!(rgba("#FFF2CC80"), Some([0xFF, 0xF2, 0xCC, 0x80]));
        assert_eq!(rgba("FFF2CC"), None);
        assert_eq!(rgba("#FFF"), None);
    }

    #[test]
    fn a_press_in_a_field_of_the_inspector_gives_it_the_keys() {
        use xilem::masonry::core::TextEvent;
        use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};

        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "field-keys");
        let front = bench.app.front;
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![1])));
        assert_eq!(where_is(&bench, 1).x, 100.0);
        // The field for X is at the top of the inspector, on the right of
        // a window 900 pixels wide. Pressed, it has the keys, and the
        // window knows it; a digit typed and Return pressed, the circle
        // has another place.
        let in_x = kurbo::Point::new(665.0, 124.0);
        let return_key = TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(NamedKey::Enter),
            ..KeyboardEvent::default()
        });
        driven(
            &mut bench,
            front,
            vec![
                Box::new(move |harness| {
                    harness.mouse_move(in_x);
                    harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
                    harness
                        .mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
                }),
                Box::new(|harness| harness.keyboard_type_chars("5")),
                Box::new(move |harness| {
                    harness.process_text_event(return_key);
                }),
            ],
        );
        assert_eq!(
            bench.front().keys,
            Keys::Field(Field {
                name: "x",
                draft: None
            }),
            "the field for X has the keys"
        );
        assert!(bench.front().is_typing());
        let x = where_is(&bench, 1).x;
        assert!(x != 100.0 && x.to_string().contains('5'), "{x}");
    }

    #[test]
    fn a_colour_is_tried_as_it_is_picked_and_given_when_let_go() {
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "picker");
        // What the window shows, which while a colour is tried is not
        // what the document holds.
        let shown = |bench: &Bench, id: i64, name: &str| {
            let open = bench.front().open.as_ref().unwrap();
            let graphic = open.shown().canvases[0].find(id).unwrap();
            properties::find(name).unwrap().read(graphic)
        };
        let edited = |bench: &Bench| bench.front().open.as_ref().unwrap().edited();
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![1])));
        let was = shown(&bench, 1, "fill.color");
        // The picker for one colour is opened, and closed by the same
        // command; opening another's closes it.
        bench.run(Command::Pick("fill.color"));
        assert_eq!(bench.front().picking, Some("fill.color"));
        bench.run(Command::Pick("stroke.color"));
        assert_eq!(bench.front().picking, Some("stroke.color"));
        bench.run(Command::Pick("stroke.color"));
        assert_eq!(bench.front().picking, None);

        // While the pointer is held in the picker the colour shows, and
        // the document is not changed.
        bench
            .front_mut()
            .picked("fill.color", [0x3A, 0x7B, 0xD5, 0xFF], false);
        assert_eq!(shown(&bench, 1, "fill.color").as_deref(), Some("#3A7BD5"));
        bench
            .front_mut()
            .picked("fill.color", [0x10, 0x20, 0x30, 0xFF], false);
        assert_eq!(shown(&bench, 1, "fill.color").as_deref(), Some("#102030"));
        assert!(!edited(&bench));
        // Let go, it is given: one step, however far the pointer went.
        bench
            .front_mut()
            .picked("fill.color", [0x10, 0x20, 0x30, 0xFF], true);
        bench.work();
        assert!(edited(&bench));
        bench.run(Command::Undo);
        assert_eq!(shown(&bench, 1, "fill.color"), was);
        assert!(!edited(&bench));

        // Let go on the colour it had, nothing is changed, and the
        // colours tried on the way are gone from the window.
        let same = rgba(was.as_deref().unwrap()).unwrap();
        bench
            .front_mut()
            .picked("fill.color", [0xFF, 0x00, 0x00, 0xFF], false);
        bench.front_mut().picked("fill.color", same, true);
        assert_eq!(shown(&bench, 1, "fill.color"), was);
        assert!(!edited(&bench));
        // A colour with only some of it showing is kept so.
        bench
            .front_mut()
            .picked("fill.color", [0xFF, 0x00, 0x00, 0x80], true);
        assert_eq!(shown(&bench, 1, "fill.color").as_deref(), Some("#FF000080"));

        // What has no fill is filled by picking a colour for it, in the
        // same step, though it was tried on the way.
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![11])));
        assert_eq!(shown(&bench, 11, "fill").as_deref(), Some("none"));
        bench
            .front_mut()
            .picked("fill.color", [0xFF, 0xF2, 0xCC, 0xFF], false);
        assert_eq!(shown(&bench, 11, "fill").as_deref(), Some("solid"));
        bench
            .front_mut()
            .picked("fill.color", [0xFF, 0xF2, 0xCC, 0xFF], true);
        assert_eq!(shown(&bench, 11, "fill").as_deref(), Some("solid"));
        bench.run(Command::Undo);
        assert_eq!(shown(&bench, 11, "fill").as_deref(), Some("none"));
    }

    #[test]
    fn a_new_document_is_made_and_saved_where_it_is_told() {
        let directory =
            std::env::temp_dir().join(format!("diagrand-app-new-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let mut bench = Bench::new();
        // An empty window takes the new document: one canvas, with a page.
        bench.run(Command::New);
        bench.work();
        assert_eq!(bench.titles(), ["Untitled — Diagrand"]);
        assert!(picture(bench.front()).is_some(), "and it is drawn");
        let open = bench.front().open.as_ref().unwrap();
        assert!(open.loaded.path.is_none() && !open.edited());
        assert!(open.loaded.document.canvases[0].size.is_some());
        // It can be saved at once, though nothing is changed, since it is
        // nowhere yet; and saving it asks where.
        assert!(enabled(&bench, Command::Save) && enabled(&bench, Command::SaveAs));
        bench.front_mut().pressed(Report::Done(Gesture::AddShape {
            bounds: diagrand_model::Rect::new(100.0, 100.0, 120.0, 60.0),
        }));
        bench.work();
        assert_eq!(bench.titles(), ["Untitled — edited — Diagrand"]);
        bench.run(Command::Save);
        assert_eq!(bench.work(), 1, "the question of where");
        assert!(bench.front().open.as_ref().unwrap().edited(), "not yet");
        // Dismissed, nothing is written and it is still nowhere.
        bench.heard(Reply::Chosen(Purpose::SaveAs, None));
        assert!(bench.front().open.as_ref().unwrap().loaded.path.is_none());
        // Told where, it is written there, and that is its name.
        let first = directory.join("first.graffle");
        bench.run(Command::Save);
        bench.work();
        bench.heard(Reply::Chosen(Purpose::SaveAs, Some(first.clone())));
        bench.work();
        assert_eq!(bench.titles(), ["first.graffle — Diagrand"]);
        let read = crate::work::read(&first).unwrap();
        assert_eq!(read.document.canvases[0].graphics().count(), 1);
        // Saved again after a change, it goes to the same place unasked.
        bench.run(Command::SelectAll);
        bench.run(Command::Duplicate);
        bench.run(Command::Save);
        bench.work();
        assert_eq!(
            crate::work::read(&first).unwrap().document.canvases[0]
                .graphics()
                .count(),
            2
        );

        // Saved as something else, the first file is left as it was, and
        // the window is of the second from then on.
        let second = directory.join("second.graffle");
        bench.run(Command::Duplicate);
        bench.run(Command::SaveAs);
        bench.work();
        bench.heard(Reply::Chosen(Purpose::SaveAs, Some(second.clone())));
        bench.work();
        assert_eq!(bench.titles(), ["second.graffle — Diagrand"]);
        let count = |path: &Path| {
            crate::work::read(path).unwrap().document.canvases[0]
                .graphics()
                .count()
        };
        assert_eq!((count(&first), count(&second)), (2, 3));

        // With a document open, a new one gets a window of its own.
        bench.run(Command::New);
        bench.work();
        assert_eq!(
            bench.titles(),
            ["second.graffle — Diagrand", "Untitled — Diagrand"]
        );
        // Changed and closed, it asks whether to save; told to, it asks
        // where; and only when it has been written does the window go.
        let untitled = bench.app.front;
        bench.front_mut().pressed(Report::Done(Gesture::AddShape {
            bounds: diagrand_model::Rect::new(10.0, 10.0, 50.0, 50.0),
        }));
        bench.work();
        bench.app.close(untitled);
        bench.work();
        bench.app.heard(untitled, Reply::Answered(Answer::Save));
        bench.work();
        assert_eq!(bench.app.windows.len(), 2, "it waits to be told where");
        let third = directory.join("third.graffle");
        bench.app.heard(
            untitled,
            Reply::Chosen(Purpose::SaveAs, Some(third.clone())),
        );
        bench.work();
        assert_eq!(bench.app.windows.len(), 1);
        assert_eq!(count(&third), 1);
        // Had the question of where been dismissed, it would have stayed.
        bench.run(Command::New);
        bench.work();
        let another = bench.app.front;
        bench.front_mut().pressed(Report::Done(Gesture::AddShape {
            bounds: diagrand_model::Rect::new(10.0, 10.0, 50.0, 50.0),
        }));
        bench.app.close(another);
        bench.app.heard(another, Reply::Answered(Answer::Save));
        bench
            .app
            .heard(another, Reply::Chosen(Purpose::SaveAs, None));
        assert_eq!(bench.app.windows.len(), 2);
        assert!(bench.app.win(another).unwrap().leaving.is_none());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn the_sidebar_manages_layers_and_canvases() {
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "layers");
        let layers = |bench: &Bench| -> Vec<String> {
            let open = bench.front().open.as_ref().unwrap();
            let canvas = &open.loaded.document.canvases[open.canvas];
            canvas
                .layers
                .iter()
                .map(|layer| layer.name.clone())
                .collect()
        };
        let active = |bench: &Bench| {
            let open = bench.front().open.as_ref().unwrap();
            open.loaded.document.canvases[open.canvas].active_layer
        };
        let selection = |bench: &Bench| bench.front().open.as_ref().unwrap().selection.clone();
        assert_eq!(layers(&bench), ["Notes", "Flow"]);

        // A layer is added in front and is the one in hand; named by the
        // field for it; and what is drawn next goes on it.
        bench.run(Command::AddLayer);
        assert_eq!(layers(&bench), ["Layer 3", "Notes", "Flow"]);
        assert_eq!(active(&bench), 0);
        bench.front_mut().field_focus("layer.name", true);
        bench.front_mut().field_entered("layer.name", "Sketches");
        bench.front_mut().field_focus("layer.name", false);
        assert_eq!(layers(&bench)[0], "Sketches");
        bench.front_mut().pressed(Report::Done(Gesture::AddShape {
            bounds: diagrand_model::Rect::new(500.0, 400.0, 90.0, 60.0),
        }));
        let [made] = selection(&bench)[..] else {
            panic!("the new shape is not selected");
        };
        let on = |bench: &Bench, layer: usize| -> Vec<i64> {
            let open = bench.front().open.as_ref().unwrap();
            let layer = &open.loaded.document.canvases[open.canvas].layers[layer];
            layer.graphics.iter().map(|graphic| graphic.id).collect()
        };
        assert_eq!(on(&bench, 0), [made]);

        // What is selected is moved to another layer.
        bench.run(Command::MoveHere(1));
        assert!(on(&bench, 0).is_empty() && on(&bench, 1).contains(&made));
        // Hidden, a layer's graphics cannot stay selected; locked, the
        // same; and each is one step to undo.
        assert_eq!(selection(&bench), [made]);
        bench.run(Command::Layer(1, LayerDo::Show(false)));
        assert!(selection(&bench).is_empty());
        bench.run(Command::Layer(1, LayerDo::Show(true)));
        bench.run(Command::Layer(1, LayerDo::Lock(true)));
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![made])));
        bench.run(Command::Layer(1, LayerDo::Lock(false)));
        // Another is taken in hand, and moved to the front.
        bench.run(Command::Layer(2, LayerDo::Activate));
        assert_eq!(active(&bench), 2);
        bench.run(Command::Layer(2, LayerDo::Place(0)));
        assert_eq!(layers(&bench), ["Flow", "Sketches", "Notes"]);
        assert_eq!(active(&bench), 0);
        // The layer in hand is deleted, with what is on it.
        bench.run(Command::Layer(1, LayerDo::Activate));
        bench.run(Command::DeleteLayer);
        assert_eq!(layers(&bench), ["Flow", "Notes"]);
        bench.work();

        // A canvas is added, like the one showing, and is the one shown;
        // it is named by its field; something is drawn on it.
        assert_eq!(bench.front().open.as_ref().unwrap().canvas, 0);
        bench.run(Command::AddCanvas);
        bench.work();
        let open = bench.front().open.as_ref().unwrap();
        assert_eq!(open.canvas, 2);
        assert_eq!(open.loaded.document.canvases.len(), 3);
        assert_eq!(open.drawn.len(), 3);
        assert!(picture(bench.front()).is_some(), "the new canvas is drawn");
        assert_eq!(
            open.loaded.document.canvases[2].size,
            open.loaded.document.canvases[0].size
        );
        bench.front_mut().field_entered("canvas.name", "Appendix");
        let open = bench.front().open.as_ref().unwrap();
        assert_eq!(open.loaded.document.canvases[2].name, "Appendix");
        bench.front_mut().pressed(Report::Done(Gesture::AddShape {
            bounds: diagrand_model::Rect::new(10.0, 10.0, 50.0, 50.0),
        }));
        bench.work();
        // Deleted, the window shows a canvas that is still there; undone,
        // it is back with what was on it.
        bench.run(Command::DeleteCanvas);
        bench.work();
        let open = bench.front().open.as_ref().unwrap();
        assert_eq!((open.canvas, open.loaded.document.canvases.len()), (1, 2));
        assert!(picture(bench.front()).is_some());
        bench.run(Command::Undo);
        bench.work();
        let open = bench.front().open.as_ref().unwrap();
        assert_eq!(open.loaded.document.canvases.len(), 3);
        assert_eq!(open.loaded.document.canvases[2].graphics().count(), 1);
    }

    #[test]
    fn what_is_only_being_tried_is_never_saved() {
        let mut bench = Bench::new();
        let copy = bench.open_copy("features/flow.graffle", "tried-not-saved");
        let text_in = |path: &Path| {
            let read = crate::work::read(path).unwrap();
            let graphic = read.document.canvases[0].find(1).unwrap().clone();
            properties::find("text").unwrap().read(&graphic)
        };
        // A change is made, so that there is something to save; then
        // words begin to be typed over the circle, which is shown without
        // its words meanwhile.
        bench.front_mut().pressed(Report::Done(Gesture::Move {
            graphics: vec![3],
            by: Vec2::new(10.0, 0.0),
        }));
        bench.front_mut().pressed(Report::Typing(true));
        bench
            .front_mut()
            .pressed(Report::Trying(Some(Gesture::SetText {
                graphic: 1,
                text: String::new(),
            })));
        let open = bench.front().open.as_ref().unwrap();
        assert!(open.tried.is_some());
        assert!(!Arc::ptr_eq(open.shown(), &open.loaded.document));
        assert!(Arc::ptr_eq(&open.loaded.document, open.session.document()));
        // Saved in the middle of that, the file has the circle's words:
        // what was written is the document, not what is being tried.
        bench.run(Command::Save);
        bench.work();
        assert_eq!(text_in(&copy).as_deref(), Some("Start"));
        // And what is tried is still what is shown.
        assert!(bench.front().open.as_ref().unwrap().tried.is_some());
        let _ = std::fs::remove_dir_all(copy.parent().unwrap());
    }

    #[test]
    fn arrow_keys_move_what_is_selected_or_else_the_view() {
        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "arrows");
        let arrow = |across, down, long| Command::Arrow { across, down, long };
        // With nothing selected an arrow moves the view over the picture.
        let before = bench.front().command.0;
        bench.run(arrow(1.0, 0.0, false));
        bench.run(arrow(0.0, -1.0, true));
        assert_eq!(
            bench.front().command,
            (
                before + 2,
                ViewCommand::PanBy(Vec2::new(0.0, -LINE * LONG_STEP))
            )
        );
        assert!(!bench.front().open.as_ref().unwrap().edited());

        // With something selected it moves that: a point, or ten. The
        // label #9 among them stays on its line. #3 is at (60,330).
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![3, 9])));
        bench.run(arrow(1.0, 0.0, false));
        bench.run(arrow(0.0, -1.0, true));
        let at = where_is(&bench, 3);
        assert_eq!((at.x, at.y), (61.0, 320.0));
        assert_eq!(bench.front().command.0, before + 2, "the view stayed");
        // Each press is a step to undo.
        bench.run(Command::Undo);
        assert_eq!(where_is(&bench, 3).y, 330.0);
        bench.run(Command::Undo);
        assert_eq!(where_is(&bench, 3).x, 60.0);
        // A label alone is not moved by the arrows, and nor is the view.
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![9])));
        bench.run(arrow(1.0, 0.0, false));
        assert!(!bench.front().open.as_ref().unwrap().edited());
        assert_eq!(bench.front().command.0, before + 2);
    }

    #[test]
    fn an_arrow_key_pressed_in_the_window_nudges_and_shift_makes_it_far() {
        use xilem::masonry::core::TextEvent;
        use xilem::masonry::core::keyboard::{Key, KeyState, KeyboardEvent, Modifiers, NamedKey};

        let mut bench = Bench::new();
        bench.open_copy("features/flow.graffle", "arrow-keys");
        let front = bench.app.front;
        bench
            .front_mut()
            .pressed(Report::Done(Gesture::Select(vec![3])));
        let press = |key, modifiers| {
            TextEvent::Keyboard(KeyboardEvent {
                state: KeyState::Down,
                key: Key::Named(key),
                modifiers,
                ..KeyboardEvent::default()
            })
        };
        // #3 is at (60,330). The keys go through the window's own views.
        let right = press(NamedKey::ArrowRight, Modifiers::default());
        assert_eq!(told(&mut bench, front, right), 1);
        assert_eq!(where_is(&bench, 3).x, 61.0);
        let far_down = press(NamedKey::ArrowDown, Modifiers::SHIFT);
        assert_eq!(told(&mut bench, front, far_down), 1);
        let at = where_is(&bench, 3);
        assert_eq!((at.x, at.y), (61.0, 340.0));
    }

    #[test]
    fn keys_and_buttons_ask_the_view() {
        let mut bench = Bench::new();
        bench.open("features/flow.graffle");
        let before = bench.front().command.0;
        bench.run(Command::ZoomIn);
        assert_eq!(
            bench.front().command,
            (before + 1, ViewCommand::ZoomBy(ZOOM_STEP))
        );
        bench.run(Command::Pan(-1.0, 0.0));
        assert_eq!(
            bench.front().command,
            (before + 2, ViewCommand::PanBy(Vec2::new(-LINE, 0.0)))
        );
        // Asking the same again is asking anew.
        bench.run(Command::Fit);
        bench.run(Command::Fit);
        assert_eq!(bench.front().command, (before + 4, ViewCommand::Fit));
    }
}
