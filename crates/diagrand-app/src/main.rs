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

mod app;
mod autosave;
mod brand_sheet;
mod brands;
mod canvas;
mod choices;
mod editing;
mod host;
mod icons;
mod inspector;
mod menus;
mod placing;
mod replay;
mod rich;
mod rows;
mod ruler;
mod settings;
mod sidebar;
mod stencils;
mod templates;
mod tool;
mod view;
mod window;
mod work;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use diagrand_engine::layout::{self, Direction};
use diagrand_engine::properties;
use diagrand_engine::session::EndPlace;
use diagrand_engine::session::{
    Along, Axis, CanvasSetting, ChangeReport, Clip, Command as Change, Depth, LayerSetting, Session,
};
use diagrand_model::{Document, Graphic, GraphicKind, RulerScale};
use diagrand_ui_kit::theme::{self, colors};
use diagrand_ui_kit::{
    Accepts, Binding, DropPlace, Entry, Glyph, Item, KeyName, Menu, MenuColors, Platform, Pressed,
    RowKey, Shortcut, TooltipColors, beside, bindings, color_picker, drag_list, drag_row,
    focus_watch, icon, menu_bar, popup_list, press_watch, shortcuts, slider, stepper, tooltip,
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
    FlexExt as _, flex_col, flex_row, image, portal, sized_box, task, text_input, worker,
};
use xilem::winit::error::EventLoopError;
use xilem::{AppState, EventLoop, WidgetView, WindowId, WindowView, Xilem, window};

use crate::brand_sheet::brands_sheet;
use crate::canvas::{LINE, Report, ViewCommand, ZOOM_STEP, diagram};
use crate::inspector::rgba;
use crate::inspector::used_besides;
use crate::inspector::{colors_of, inspector};
use crate::rich::Clip as WordsClip;
use crate::rich::Format as TextFormat;
use crate::rows::SQUARES_ACROSS;
use crate::rows::{Picture, command_icon_if, icon_choice, pictured_row, segments};
use crate::rows::{
    choice, command_button, group, lines_field, named, named_in, panel, panel_within, pick, row,
    small_icon_button, squares, stepped_field, table_row, typed_field,
};
use crate::rows::{
    edge_across, edge_down, folding, folding_with, heading, icon_button, icon_button_if,
    icon_toggle, label, text_button, tree_row,
};
use crate::rows::{typed_field_saying, typed_field_stretched};
use crate::settings::WindowSetting;
use crate::sidebar::{canvas_title, sidebar};
use crate::stencils::stencils_panel;
use crate::templates::Templates;
use crate::tool::{Gesture, Mode};
use crate::view::on_veil;
#[cfg(test)]
use crate::view::view;
use crate::view::windows;
use crate::work::{Drawn, Exporting, Format, Loaded, Preview, Purpose, Reply, Request, THUMBNAIL};
use diagrand_engine::brand::Brand;

/// The name of the program, as its menus and windows give it.
const NAME: &str = "Diagrand";

/// The kinds of document Diagrand opens.
const DOCUMENT_KINDS: [&str; 3] = ["graffle", "gstencil", "gtemplate"];

/// How wide the list of canvases and layers is, in pixels.
const SIDEBAR_WIDTH: f64 = 220.0;

/// How wide the inspector is, and each of its squares of color.
const INSPECTOR_WIDTH: f64 = 204.0;
const SWATCH: f64 = 20.0;

/// The fewest and the most pixels to the inch a picture is exported at:
/// a quarter of a pixel to the point, and eight.
const PPI: (f64, f64) = (18.0, 576.0);

/// How wide the export sheet is, and the box its picture is shown in.
const SHEET_WIDTH: f64 = 700.0;
const SHEET_PREVIEW: (f64, f64) = (280.0, 210.0);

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

/// The area a window is given for a document, in the system's points: about
/// twice that of the window the system gives when it is asked for nothing.
const WINDOW_AREA: f64 = 2.0 * 800.0 * 600.0;

/// The most a window is given, and the least, across and down: a small
/// screen has room for the one, and the panels need the other.
const WINDOW_MOST: (f64, f64) = (1500.0, 850.0);
const WINDOW_LEAST: (f64, f64) = (760.0, 520.0);

/// How far the last button of the bar along the foot is kept from the
/// window's corner, where the window is resized from.
const CORNER_ROOM: f64 = 14.0;

/// The smallest a window can be made by its edge: wide enough that every
/// button of the toolbar is inside it, and tall enough for the bars and a
/// little of the picture (the owner's wish, 5 December 2026, having made
/// one so narrow that the buttons at the right went off its edge). A test
/// holds that the buttons fit at this size; if a button is added to the
/// toolbar, it says so.
const WINDOW_SMALLEST: (f64, f64) = (680.0, 360.0);

/// How tall the row of buttons along the top of a window is, near enough:
/// its buttons and 3.5 points above and below them.
const TOOLBAR_HEIGHT: f64 = 39.0;

/// How long after a window is asked to change size the picture goes on
/// being fitted to it.
const SETTLING: std::time::Duration = std::time::Duration::from_millis(1500);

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
    /// Start the example document, untitled, as `New` starts an empty one
    /// (the owner's wish, 3 December 2026).
    NewExample,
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
    /// Shows or hides every magnet on the canvas.
    Magnets,
    /// Turns the smart guides on or off.
    SmartGuides,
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
    /// Take the tool that adds, moves and takes away magnets.
    PlaceMagnets,
    /// Says the document was made in a brand, by its place among the
    /// brands: its windows draw in it from then on.
    DocumentBrand(usize),
    /// Let go of the points chosen of a line, keeping the line selected.
    LetGoOfPoints,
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
    /// Have the two things selected exchange places, their lines
    /// following (the owner's choice of what to take from other tools, 5
    /// December 2026).
    Swap,
    /// Line up what is selected with the first of it.
    Align(Along),
    /// Space what is selected evenly, in a row or a column.
    Distribute(Axis),
    /// Set what is selected so far apart, in a row or a column: by the gap
    /// the Alignment part has for that way, the first staying where it is.
    SpaceBy(Axis),
    /// Make what is selected as wide (across) or as tall (down) as the
    /// largest of it.
    SameSize(Axis),
    /// Make what is selected as wide and as tall as the largest of it.
    SameSizeBoth,
    /// Make each shape selected that has a picture the size its picture
    /// has of itself, about its middle.
    NaturalSize,
    /// Turn each shape selected so many degrees clockwise about its
    /// middle, from where it is: -90 to the left, 90 to the right.
    Turn(f64),
    /// Turn each shape selected over, left to right (across) or top to
    /// bottom (down), from how it is now.
    Flip(Axis),
    /// Lock what is selected against change, or unlock it.
    Lock(bool),
    /// Put the top left corner of each thing selected on the grid.
    AlignToGrid,
    /// A number of a field that is not a property, by its name as
    /// `Win::set_as_typed` knows it (the canvas's size, its grid's
    /// spacing, the gaps of a layout), made so much more or less.
    StepTyped(&'static str, f64),
    /// Add a layer to a canvas, by its place in the document, which is
    /// then the one showing; or a canvas to the document; or take away a
    /// layer of the canvas showing, by its place, or the canvas showing.
    AddLayer(usize),
    DeleteLayer(usize),
    AddCanvas,
    DeleteCanvas,
    /// Do something to a layer of the canvas showing, counting from 0 at
    /// the front.
    Layer(usize, LayerDo),
    /// Begin renaming the canvas showing, or the layer in hand, in its row
    /// of the sidebar (a double click on its name).
    Rename(Renaming),
    /// Stop renaming in the sidebar, leaving the name as it was: Escape.
    CancelRename,
    /// Do something with the copies a Diagrand that did not end as it
    /// should left, from the sheet that offers them at launch.
    Recover(RecoverDo),
    /// Do something with the panel of what is found wrong on the canvas.
    Checks(CheckDo),
    /// Show the menu of what can be done to a canvas or a layer, pressed
    /// on by its name in the sidebar with the second button: at a point of
    /// the window.
    SidebarMenu {
        about: ContextOf,
        at: kurbo::Point,
    },
    /// Delete a canvas by its place, which need not be the one showing:
    /// from the menu of its name.
    DeleteCanvasAt(usize),
    /// Show the menu of what can be done to what is selected, an object's
    /// row in the sidebar pressed with the second button: the object is
    /// chosen as a press on the canvas chooses it, at a point of the window.
    ObjectMenu {
        graphic: i64,
        at: kurbo::Point,
    },
    /// Move what is selected to a layer of the canvas showing, by its
    /// place: from the menu of the second button.
    MoveToLayer(usize),
    /// Add a ruler guide to the canvas showing, upright (at an x) or
    /// level (at a y), in the middle of it.
    AddGuide {
        upright: bool,
    },
    /// Take a ruler guide away from the canvas showing, by its place
    /// among those that run the same way.
    DeleteGuide {
        upright: bool,
        index: usize,
    },
    /// Put away what went wrong, from its band's Close.
    DismissMessage,
    /// Show or hide the members of a group or table under it in the
    /// sidebar.
    FoldGroup(i64),
    /// Line up with the canvas (true) or with the first selected, from the
    /// Alignment part.
    AlignTo(bool),
    /// Line up what is selected as the Alignment part says: with the
    /// first of it, or with the canvas.
    AlignAs(Along),
    /// A row of the sidebar dragged and let go by another.
    DropRow(diagrand_ui_kit::Dropped),
    /// Show or hide the objects of a layer of the canvas showing under it
    /// in the sidebar.
    FoldLayer(usize),
    /// Select an object from its row in the sidebar: in place of what is
    /// selected, or with `adding` added to it, or taken from it if it is
    /// there.
    Pick {
        graphic: i64,
        adding: bool,
    },
    /// Show or hide the panel that says how what is selected is drawn.
    Inspector,
    /// Do something with the panel a color is chosen in.
    ColorPanel(PanelDo),
    /// Do something with the panel an equation is edited in.
    EquationPanel(EquationDo),
    /// Make the lines selected run the other way, so that their arrowheads
    /// point back (OmniGraffle's Reverse).
    Reverse,
    /// Fill the shapes selected with a picture, chosen in the system's
    /// file dialog; or take theirs away.
    Picture(PictureDo),
    /// A press on the menu of the second button (`inside`) or anywhere
    /// else, which closes it; or close it.
    ContextMenu {
        inside: Option<bool>,
    },
    /// Give a property of what is selected a value, by the name the
    /// engine's table of properties has for it.
    Set(&'static str, Setting),
    /// Do something with the brands colors are picked from.
    Brand(BrandDo),
    /// Something done on the sheet brands are edited on.
    Brands(BrandsDo),
    /// Do something on the sheet that a picture is exported from.
    Exporting(ExportDo),
    /// A tab's button in the toolbar pressed: shows the inspector at that
    /// tab, or hides it if it is showing that tab (the owner's design, 3
    /// December 2026).
    InspectorTab(Tab),
    /// Fold a part of the inspector away, by its title, or open it again.
    Fold(&'static str),
    /// Change something about the canvas showing: its size, its grid.
    SetCanvas(CanvasSetting),
    /// Which way a layout is to run, the next time one is made.
    LayoutWay(Direction),
    /// Lay the canvas out by its lines: what is selected, if two or more
    /// things are, and otherwise everything.
    LayOut,
    /// Close the window, asking first if its document has changes not
    /// saved.
    Close,
    /// Keep the tool in hand for use after use, until another is chosen.
    KeepTool,
    /// Change how words are set: those selected while typing, or all the
    /// words of what is selected.
    Format(TextFormat),
    /// Open the panel of styles for the tool in hand, or close it.
    Styles,
    /// Have the tool in hand draw as a graphic of the canvas showing is
    /// drawn, by its ID.
    TakeStyle(i64),
    /// Has the drawing tool in hand draw in a style of the brand in use,
    /// by its place among the brand's styles.
    TakeBrandStyle(usize),
    /// Gives what is selected a style of the brand in use, by its place
    /// among the brand's styles.
    ApplyBrandStyle(usize),
    /// A press was let go while the panel of styles is open: on the panel
    /// itself, or anywhere else in the window, which puts it away.
    StylesPress {
        inside: bool,
    },
    /// Answer the question put before a window with changes not saved is
    /// closed.
    Answer(Answer),
    /// Does something on the sheet a new document is made from, or with
    /// the empty window's choice of brand.
    NewDoc(NewDo),
    /// Makes a brand of the document in the window, everything in it on
    /// the brand, and takes it into use.
    MakeBrand,
    /// Does something in the stencil library.
    Stencils(StencilDo),
}

/// What the menu of the second button is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContextOf {
    /// What is on the canvas, or the canvas where nothing is.
    Drawing,
    /// A canvas, by its place, pressed on by its name in the sidebar.
    Canvas(usize),
    /// A layer of the canvas showing, by its place, pressed on likewise.
    Layer(usize),
    /// The stencil showing in the stencil library, from the mark beside
    /// its name.
    Stencil,
}

/// What is being renamed in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Renaming {
    /// The canvas showing.
    Canvas,
    /// The layer in hand.
    Layer,
    /// An object, which is what is selected, in its row.
    Object(i64),
}

impl Renaming {
    /// The field the name is typed in, as `Win::set_as_typed` knows it.
    pub(crate) fn field(self) -> &'static str {
        match self {
            Self::Canvas => WindowSetting::CanvasName.name(),
            Self::Layer => WindowSetting::LayerName.name(),
            Self::Object(_) => "name",
        }
    }
}

/// Words being typed on the canvas, as the editor last said them.
struct Words {
    /// Whose they are, if anyone's yet.
    on: Option<i64>,
    text: diagrand_text::attributed::AttributedText,
    selection: std::ops::Range<usize>,
    /// The style chosen for what is typed next, if one was.
    typing: Option<diagrand_text::attributed::CharacterAttributes>,
}

/// The panel of styles a drawing tool can draw in.
struct StylesPanel {
    /// How the tool draws now, in a few words.
    current: String,
    /// The brand's styles the tool may draw in, each by its place among
    /// the brand's styles and in a few words.
    brand: Vec<(usize, String)>,
    /// The styles on the canvas, each as a graphic drawn so (by its ID on
    /// the canvas showing) and in a few words.
    choices: Vec<(i64, String)>,
    /// How many more there were than are offered.
    more: usize,
    /// A small picture of the tool's style, of each of the brand's and of
    /// each choice, in that order, once they have been drawn.
    pictures: Vec<Option<xilem::masonry::peniko::ImageBrush>>,
    /// Which asking the pictures answer.
    serial: u64,
    /// Whether the press being heard began on the panel itself, so that
    /// the layer round it, which hears every press after the panel, leaves
    /// it open.
    pressed_inside: bool,
}

/// The most styles the panel offers.
const MOST_STYLES: usize = 16;

/// What can be done with the panel of what is found wrong on the canvas
/// (Arrange ▸ Check Diagram), each finding by its place in the list shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckDo {
    /// Open it, or close it if it is open.
    Toggle,
    /// Select what a finding is about, and bring it into sight.
    Show(usize),
    /// Carry out what a finding says would put it right, as one step.
    Fix(usize),
    /// Leave a finding out from now on, for as long as the program runs.
    Dismiss(usize),
}

/// The panel of what is found wrong on the canvas showing, while it is
/// open.
struct Checking {
    /// What was found, less what was dismissed, as last worked out.
    findings: Vec<diagrand_engine::check::Finding>,
    /// The number of the last check asked for, and of the one shown.
    asked: u64,
    shown: u64,
}

/// What can be done with the copies left over, on the sheet that offers
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecoverDo {
    /// Open one, by its place in the list, as the document it was a copy
    /// of, with its changes not yet saved.
    Open(usize),
    /// Throw one away.
    Discard(usize),
    OpenAll,
    DiscardAll,
    /// Put the sheet away and leave them, to be offered again next time.
    Later,
}

/// A sheet over a window, while it is up all there is to do there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sheet {
    /// The export sheet.
    Export,
    /// The question before a window with changes not saved closes.
    Question,
    /// The choice of a new document's brand.
    NewDocument,
    /// The copies of documents with changes not saved that a Diagrand
    /// which did not end as it should left, offered back.
    Recover,
    /// The brands, each edited as text beside a specimen of itself.
    Brands,
    /// Which stencil what is selected is to be added to.
    AddToStencil,
    /// Whether a stencil is to be deleted for good.
    DeleteStencil,
}

impl Sheet {
    /// Whether a command is the sheet's own, and so may be done while it is
    /// up.
    fn takes(self, command: &Command) -> bool {
        match self {
            Self::Export => matches!(command, Command::Exporting(_)),
            Self::Question => matches!(command, Command::Answer(_)),
            Self::NewDocument => matches!(command, Command::NewDoc(_)),
            Self::Recover => matches!(command, Command::Recover(_)),
            Self::Brands => matches!(command, Command::Brands(_)),
            Self::AddToStencil => matches!(command, Command::Stencils(StencilDo::Adding(_))),
            Self::DeleteStencil => {
                matches!(command, Command::Stencils(StencilDo::Deleting(_)))
            }
        }
    }

    /// What Escape does: puts it away, doing nothing.
    fn escape(self) -> Command {
        match self {
            Self::Export => Command::Exporting(ExportDo::Cancel),
            Self::Question => Command::Answer(Answer::Cancel),
            Self::NewDocument => Command::NewDoc(NewDo::Cancel),
            Self::Recover => Command::Recover(RecoverDo::Later),
            Self::Brands => Command::Brands(BrandsDo::Close),
            Self::AddToStencil => Command::Stencils(StencilDo::Adding(AddingDo::Cancel)),
            Self::DeleteStencil => Command::Stencils(StencilDo::Deleting(DeletingDo::Cancel)),
        }
    }

    /// What Return does, where its button says so.
    fn enter(self) -> Option<Command> {
        match self {
            Self::NewDocument => Some(Command::NewDoc(NewDo::Create)),
            Self::AddToStencil => Some(Command::Stencils(StencilDo::Adding(AddingDo::Add))),
            // Return deletes nothing: the button must be pressed.
            Self::Export | Self::Question | Self::Recover | Self::Brands | Self::DeleteStencil => {
                None
            }
        }
    }
}

/// What is done on the sheet brands are edited on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrandsDo {
    /// Put the sheet up, on the brand the window draws in.
    Open,
    /// Take up another brand, by its place among them.
    Pick(usize),
    /// Put the text back as it was when the brand was taken up or last
    /// kept.
    Discard,
    /// Keep what was typed in place of the brand.
    Overwrite,
    /// Ask what a new brand is to be called.
    Name,
    /// Keep what was typed as a new brand, under the name asked for.
    SaveNew,
    /// Put the text the brand came with the program in back in the field,
    /// to be kept or not like anything typed.
    Original,
    /// Ask what the brand is to be called from now on, and call it that.
    Rename,
    RenameTo,
    /// Ask whether the brand is to be taken away for good, and take it.
    Delete,
    DeleteGo,
    /// Select the lines of the text that something on the sheet is about,
    /// and bring them into sight.
    Show(BrandPlace),
    /// Give up what was being asked, a name, whether to delete, or what to
    /// do with changes before leaving, and go on editing.
    Stay,
    /// Put the sheet away, or with changes ask first what to do with them.
    Close,
}

/// Something on the brand sheet that is about some lines of the text: a
/// press on it selects them (the owner's wish, 5 December 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrandPlace {
    /// What is wrong with text that cannot be read.
    Fault,
    /// A remark, by its place among them.
    Remark(usize),
    /// In the specimen: the background, and a color, a font or a style by
    /// its place in the brand.
    Background,
    Color(usize),
    Font(usize),
    Style(usize),
}

/// Lines of the brand's text to be selected and brought into sight: from
/// one byte to another, which are lines from `first` to `last` of `lines`
/// counting from 0, and a number that makes each asking unlike the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BrandGo {
    serial: u64,
    start: usize,
    end: usize,
    first: usize,
    last: usize,
    lines: usize,
}

/// Where the brand sheet was going when it asked what to do with changes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum BrandLeave {
    /// To another brand, by its name.
    To(String),
    /// Away.
    Close,
}

/// The sheet brands are edited on (the owner's design, 5 December 2026):
/// which brand is taken up, its text as typed, what that reads as, and
/// what is being asked.
#[derive(Clone)]
struct BrandSheet {
    /// The name of the brand taken up.
    name: String,
    /// Its text when it was taken up or last kept, and as typed since.
    was: String,
    text: String,
    /// What is wrong with the text, where it cannot be read as a brand.
    wrong: Option<String>,
    /// What it reads as, or last did: what the specimen shows.
    shown: Arc<Brand>,
    /// A small picture of each of that brand's styles, in their order.
    pictures: Arc<Vec<Option<Arc<Glyph>>>>,
    /// What is worth saying of the text though it can be read: a font the
    /// machine has not, a color that is none.
    remarks: Vec<diagrand_engine::brand::Remark>,
    /// Where in the text each thing the brand shown has is, as last read.
    places: diagrand_engine::brand::Places,
    /// The lines of the text last asked to be selected.
    go: Option<BrandGo>,
    /// A small diagram drawn in the brand shown, when the worker has
    /// drawn it, and the number of the one last asked for.
    sample: Option<xilem::masonry::peniko::ImageBrush>,
    asked: u64,
    /// The name a new brand is to have, or with `renaming` this one,
    /// while it is asked for.
    naming: Option<String>,
    renaming: bool,
    /// Whether it is asking if the brand is to be taken away for good.
    deleting: bool,
    /// Where it was going when it asked what to do with the changes.
    leaving: Option<BrandLeave>,
    /// What went wrong when the text was last to be kept.
    failed: Option<String>,
}

impl BrandSheet {
    /// Whether the text is other than it was.
    fn changed(&self) -> bool {
        self.text != self.was
    }
}

/// What can be done in choosing the brand of a new document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewDo {
    /// Choose a brand, by its place among them.
    Brand(usize),
    /// Make the document, in the brand chosen.
    Create,
    /// Put the sheet away and make nothing.
    Cancel,
}

/// What is answered when a window with changes not saved is to close:
/// whether to save them first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// Save the changes, and then let the document go.
    Save,
    /// Let it go, changes and all.
    Discard,
    /// Keep it open after all.
    Cancel,
}

/// What is done on the export sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ExportDo {
    /// Export as another kind of picture.
    As(Format),
    /// So many pixels to the point, for a bitmap.
    Scale(f64),
    /// Leave the canvas's background out, or put it in.
    Transparent(bool),
    /// Draw the layers marked as not to be printed too, or leave them out.
    NonPrinting(bool),
    /// Export every canvas of the document, or only the one showing.
    Whole(bool),
    /// Export only what is selected on the canvas showing.
    Selection,
    /// Of a whole document as PDF: one file of many pages, or a file to
    /// each canvas.
    Paged(bool),
    /// Show the canvas so many after the one the sheet shows, or before.
    Turn(isize),
    /// Put the sheet away and export nothing.
    Cancel,
    /// Ask where the picture is to go, and write it there.
    Go,
}

/// The sheet pictures of the document are exported from, while it is up:
/// what is to be exported, and a small picture of what that will be.
struct ExportSheet {
    how: Exporting,
    /// The canvas the small picture is of: the one showing in the window,
    /// or when the whole document is exported whichever has been turned
    /// to.
    page: usize,
    /// What the worker last drew for it, if it has yet.
    preview: Option<Preview>,
    /// The number of the preview last asked for: an older one that comes
    /// back late is dropped.
    asked: u64,
}

/// A tab of the inspector: what its sections are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    /// What is selected: how it is drawn, where it is.
    Object,
    /// The canvas showing: its size, its grid, how it is laid out.
    Canvas,
    /// More of what is selected: how lines connect to it (its magnets).
    Properties,
    /// The document itself: its brand, and what is said of it.
    Document,
    /// The stencil library, in place of an inspector: pieces to put on
    /// the canvas (the owner's word, 5 December 2026: five buttons for
    /// the right sidebar, the fifth the stencil library).
    Stencils,
}

/// What is done in the stencil library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StencilDo {
    /// Select a stencil in the outline, by its place in the library: its
    /// first canvas shows below, and if it has several they are listed
    /// under it. The one selected, pressed again, has its canvases folded
    /// away or listed again. Nothing else in the outline moves.
    Select(usize),
    /// Select a canvas of a stencil, by their places: its pieces show
    /// below.
    SelectCanvas(usize, usize),
    /// Fold a category's stencils away, by its place among the
    /// categories, or show them again.
    FoldCategory(usize),
    /// Take a piece in hand, to be put on the canvas where the pointer is
    /// next let go or pressed there.
    Take(PieceKey),
    /// Open the file of the stencil selected in a window, to be edited
    /// as any document is (the owner's word, 5 December 2026).
    Edit,
    /// Make a copy of the stencil selected among a person's own, and
    /// open that in a window.
    EditDuplicate,
    /// Ask whether the stencil selected, one of a person's own, is to be
    /// deleted for good.
    Delete,
    /// Answer that question.
    Deleting(DeletingDo),
    /// Ask for a stencil's file, to install among a person's own: a copy
    /// of it is put in their folder, and is there from then on (the
    /// owner's wish, 5 December 2026, for a stencil a friend sends). The
    /// menu calls it Load Stencil….
    Install,
    /// Make a stencil with nothing in it among a person's own, and open
    /// it in a window: the menu's Create Empty Stencil.
    CreateEmpty,
    /// Put up the sheet that asks which stencil what is selected is to be
    /// added to, as pieces: one of a person's own, or a new one.
    AddSelection,
    /// Does something on that sheet.
    Adding(AddingDo),
}

/// What is done on the sheet that adds what is selected to a stencil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AddingDo {
    /// Choose the stencil, by its place in the library, or with `None` a
    /// new one, which is then named.
    Target(Option<usize>),
    /// Add what is selected to the stencil chosen, and put the sheet away.
    Add,
    /// Put the sheet away, adding nothing.
    Cancel,
}

/// The answers to whether a stencil is to be deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeletingDo {
    /// Delete its file, for good.
    Delete,
    /// Leave it.
    Cancel,
}

/// What a piece is known by in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PieceKey {
    /// Its stencil's place in the library.
    stencil: usize,
    /// Its canvas in the stencil.
    canvas: usize,
    /// Its ID on that canvas.
    id: i64,
}

/// What the worker was asked, or has said, of a piece in a thing's place.
#[derive(Debug, Clone)]
struct Fitted {
    /// The document, the thing whose place is taken and the piece: an
    /// answer is about these and no others.
    base: Arc<Document>,
    graphic: i64,
    key: PieceKey,
    /// The document that was sent to be measured, with the piece in the
    /// thing's place: an answer names it.
    asked_of: Arc<Document>,
    /// Where the piece was last shown, to show it again when the answer
    /// comes.
    at: diagrand_model::Point,
    /// The answer, once it has come: the bounds that hold the words, or
    /// `None` if they fit as it is.
    answer: Option<Option<diagrand_model::Rect>>,
}

/// A piece in hand, which the canvas puts down where the pointer is let
/// go.
#[derive(Debug, Clone, PartialEq)]
struct InHand {
    key: PieceKey,
    /// How wide and how tall it is.
    size: (f64, f64),
    /// Itself as taken off its stencil, with its pictures, once for
    /// however often it is tried and placed.
    clip: Arc<Clip>,
}

/// The sheet that asks which stencil what is selected is to be added to.
#[derive(Debug, Clone, PartialEq)]
struct AddingToStencil {
    /// The stencil chosen, by its place in the library; `None` for a new
    /// one.
    to: Option<usize>,
    /// What a new one is to be called, as last given (while it is typed,
    /// the field's words: `Win::stencil_name_now`).
    name: String,
    /// How many pieces what is selected will be.
    pieces: usize,
    /// What was wrong with what was asked, to be put right on the sheet.
    problem: Option<String>,
}

/// The stencil library as a window shows it. The library is read again
/// whenever the tab is opened; until the worker has read a person's own
/// stencils it is those that come with the program.
struct StencilsPanel {
    /// Where a person's own stencils are. `None` in a test, so that none
    /// reads the user's own files; `App::settle` gives each window the
    /// program's.
    folder: Option<PathBuf>,
    library: Arc<Vec<diagrand_engine::stencil::Stencil>>,
    /// How many files in the folder could not be read as stencils.
    unread: usize,
    /// Which stencil is selected in the outline, by its place in the
    /// library, and which of its canvases shows in the part below.
    selected: Option<usize>,
    canvas: usize,
    /// The stencils whose canvases are listed under them in the outline,
    /// by their places.
    unfolded: std::collections::BTreeSet<usize>,
    /// The categories whose stencils are folded away, by their places.
    folded_categories: std::collections::BTreeSet<usize>,
    /// What the search last found, and for which words: found again only
    /// when the words or the library change.
    found: Option<(String, Arc<Vec<diagrand_engine::stencil::Found>>)>,
    /// The stencil asked about, while the question whether to delete it
    /// is up: its file.
    deleting: Option<PathBuf>,
    /// What the pieces are narrowed to, as last given; while it is typed,
    /// the field's words (`Win::stencil_search_now`).
    search: String,
    /// The small pictures of pieces drawn so far, and those asked for.
    pictures: std::collections::HashMap<PieceKey, Option<xilem::masonry::peniko::ImageBrush>>,
    asked: std::collections::HashSet<PieceKey>,
    /// How many times the library has been read: a picture or a library
    /// that answers an earlier reading is dropped.
    serial: u64,
    /// The piece in hand, while the tool is `Mode::Place`.
    in_hand: Option<InHand>,
    /// Whether the piece in hand, put in the place of the thing the
    /// pointer is over, would hold that thing's words: asked of the worker
    /// while it is shown there, so that what is shown before it is put
    /// down is what is there after.
    fitted: Option<Fitted>,
    /// A stencil just added, by its file, to be the one showing once the
    /// library has been read again.
    to_show: Option<PathBuf>,
    /// The sheet that asks which stencil what is selected is to be added
    /// to, while it is up.
    adding: Option<AddingToStencil>,
}

/// What can be done with the brands, which are the program's and not a
/// window's: every window picks from the same one.
// Load, SaveAs and Restore are tested and wait for a window in which
// brands are edited (the owner's decision, 3 December 2026): nothing in
// the window offers them meanwhile.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrandDo {
    /// Take one into use, by its place among them.
    Choose(usize),
    /// Add the color being chosen in the color panel (or that a property
    /// of what is selected has) to the brand in use, or take it out if
    /// it is there. The panel offers it only to add.
    Keep(&'static str),
    /// Load one from a file, which is asked for.
    Load,
    /// Save the one in use under another name, which is asked for.
    SaveAs,
    /// Put the one in use back as it came with the program.
    Restore,
}

/// What can be done with the panel a color is chosen in (the owner's
/// design, 3 December 2026). What is chosen in it shows on the drawing at
/// once, and is one step to undo when the panel closes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PanelDo {
    /// Open it for a property, beside its swatch, which is at this place
    /// in the window. One open already is closed first, keeping its color.
    Open(&'static str, xilem::masonry::kurbo::Rect),
    /// A square of a brand: this color, at the opacity there is now.
    Square([u8; 4]),
    /// This color, opacity and all: from the picker or the hex field.
    Try([u8; 4]),
    /// Close it, keeping the color chosen in it: Done, Return, Tab.
    Done,
    /// Close it, putting the color back as it was: Cancel, Escape.
    Cancel,
    /// A press on the panel (`inside`) or anywhere else, which keeps the
    /// color and closes it.
    Press { inside: bool },
}

/// What can be done about the pictures of the shapes selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PictureDo {
    /// Choose one, in the system's file dialog, to fill them.
    Choose,
    /// Take theirs away.
    Remove,
    /// Choose one for the canvas showing, behind everything on it.
    ChooseBackground,
    /// Take the canvas's away.
    RemoveBackground,
}

/// What can be done with the panel an equation is edited in (Plan/20,
/// section 6): its LaTeX typed above and the equation as it will look
/// below. What is typed shows on the drawing at once, and is one step to
/// undo when the panel closes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum EquationDo {
    /// Open it for a shape whose words are an equation, beside the shape,
    /// which is at this place in the window.
    Open(i64, xilem::masonry::kurbo::Rect),
    /// Close it, keeping what was typed: Done, Tab.
    Done,
    /// Close it, putting the words back as they were: Cancel, Escape.
    Cancel,
    /// A press on the panel (`inside`) or anywhere else, which keeps what
    /// was typed and closes it.
    Press { inside: bool },
}

/// The panel an equation is edited in, while it is open.
#[derive(Debug, Clone, PartialEq)]
struct EquationPanel {
    /// The shape whose words it edits.
    graphic: i64,
    /// Where the shape is, in the window.
    place: xilem::masonry::kurbo::Rect,
    /// The words as they were when it opened.
    was: String,
    /// The words as they are typed.
    latex: String,
    /// As for the color panel: whether the press being heard began on the
    /// panel itself.
    pressed_inside: bool,
}

/// The panel a color is chosen in, while it is open.
#[derive(Debug, Clone, PartialEq)]
struct ColorPanel {
    /// The property it chooses for.
    name: &'static str,
    /// Where the swatch it was opened from is, in the window.
    place: xilem::masonry::kurbo::Rect,
    /// The color chosen in it, if one has been.
    color: Option<[u8; 4]>,
    /// Whether the press being heard began on the panel itself, so that
    /// the layer round it, which hears every press after the panel, leaves
    /// it open.
    pressed_inside: bool,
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
    /// Have what is on it printed and exported, or left out.
    Print(bool),
}

/// A value for a property, as the inspector gives one.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Setting {
    /// The value written out, as `diagrand set` takes it.
    To(&'static str),
    /// So much more than it is now, or with a negative number less.
    Step(f64),
    /// A color: red, green, blue and how much of it shows.
    // The color panel gives its colors by `Win::picked`; tests give one
    // in a step this way.
    #[cfg_attr(not(test), allow(dead_code))]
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
    /// The document as it is in its file: as read, or as last saved; or
    /// that and a layer chosen since, which asks for no saving. Only told
    /// from the document now to say whether there are changes.
    saved: Arc<Document>,
    /// The graphics that are selected, on the canvas that is showing.
    selection: Vec<i64>,
    /// The points chosen of the one line selected, between its ends, by
    /// their places among its points (its tail is 0): moved in the
    /// inspector, and deleted by Delete (the owner's design, 3 December
    /// 2026). Empty with anything else selected.
    points: Vec<usize>,
    /// The colors the document uses, for the inspector to offer: worked
    /// out when the document changes, not each time the window is built.
    colors: Vec<[u8; 4]>,
    /// Whether the small pictures of the layers are of the document as it
    /// was before a change.
    stale_thumbnails: bool,
    /// The document as something being tried would leave it: a shape
    /// while it is dragged, a color under the pointer in the picker,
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
    /// Documents read from copies left over, to be opened in windows of
    /// their own, with their changes not saved.
    recovered: Vec<Loaded>,
    /// Where copies of documents with changes are kept, if anywhere: the
    /// program's (`App::autosaves`), given to each window by `App::settle`.
    autosaves: Option<Arc<autosave::Autosaves>>,
    /// Whether a copy is to be kept when the time asked for has passed.
    autosave_due: bool,
    /// The copy kept of this window's document, if one is.
    autosaved: Option<PathBuf>,
    /// The number of this window's document among those with no file, for
    /// its copy's name; 0 until it is needed.
    untitled: usize,
    /// The copies left over that are offered on the sheet, while it is up.
    recovering: Vec<autosave::LeftOver>,
    /// The panel of what is found wrong, while it is open.
    checking: Option<Checking>,
    /// What was dismissed from it, by the check, the canvas and the
    /// graphics it was about: for as long as the program runs (the
    /// owner's decision, 4 December 2026), and not written anywhere.
    dismissed: Vec<(&'static str, usize, Vec<i64>)>,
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
    /// News of what was done, said in the bar along the bottom: that a
    /// document was saved or exported. What went wrong is `message`,
    /// shown in a band of its own (the owner's wish, 4 December 2026).
    news: Option<String>,
    grid: bool,
    rulers: bool,
    /// Whether every magnet on the canvas is shown (View ▸ Magnets). They
    /// show while a line's end is dragged near them whether or not.
    magnets: bool,
    /// Whether what is moved, resized or put down is lined up with what
    /// is round it (View ▸ Smart Guides). The window's, and a new window
    /// takes it from the one it was opened from; no document keeps it.
    smart_guides: bool,
    sidebar: bool,
    /// Whether the panel that says how what is selected is drawn shows.
    inspector: bool,
    /// Whether the program has something cut or copied to paste.
    can_paste: bool,
    /// What the keys are for now: commands, or letters being typed.
    keys: Keys,
    /// The panel a color is being chosen in, if it is open.
    color_panel: Option<ColorPanel>,
    /// The canvas showing, or the layer in hand, being renamed in the
    /// sidebar, its name a field in its row.
    renaming: Option<Renaming>,
    /// The layers of the canvas showing whose objects are listed under
    /// them in the sidebar, by their places; the others are folded.
    unfolded_layers: std::collections::BTreeSet<usize>,
    /// The groups and tables whose members are listed under them in the
    /// sidebar.
    unfolded_groups: std::collections::BTreeSet<i64>,
    /// Where each row of the sidebar's list is, for dragging them.
    row_places: diagrand_ui_kit::RowPlaces,
    /// What the sidebar's list is narrowed to, as last given; while it
    /// is typed, the field's words (`Win::search_now`).
    search: String,
    /// Whether the Alignment part lines things up with the canvas, and
    /// not with the first of them selected.
    align_to_canvas: bool,
    /// How far apart the Alignment part sets what is selected, across
    /// and down.
    space_by: (f64, f64),
    /// The panel an equation is edited in, if it is open.
    equation_panel: Option<EquationPanel>,
    /// The menu of what can be done to what was pressed on with the
    /// second button, if it is open: where, in the window, whether the
    /// press being heard began on it, and what it is about.
    context_menu: Option<(kurbo::Point, bool, ContextOf)>,
    /// The brands, as the program has them now (`App::brands`).
    brand: Arc<brands::Shown>,
    /// The export sheet, while it is up. Nothing else in the window is
    /// done until it is put away.
    exporting: Option<ExportSheet>,
    /// The brand a new document is to be made in, by its place among the
    /// brands: chosen in the empty window, or on the sheet File ▸ New puts
    /// up. Light to begin with, each time (the owner's wish, 3 December
    /// 2026).
    new_brand: usize,
    /// Whether the sheet a new document is made from is up. Nothing else
    /// in the window is done until it is put away.
    new_sheet: bool,
    /// The sheet brands are edited on, while it is up.
    brand_sheet: Option<BrandSheet>,
    /// How many samples of brands have been asked for: each is known by
    /// its number, so that a late one is dropped.
    samples: u64,
    /// How many previews the sheet has asked for.
    previews: u64,
    /// The tab of the inspector that shows.
    tab: Tab,
    /// The parts of the inspector that are folded away, by their titles.
    folded: std::collections::BTreeSet<&'static str>,
    /// How the canvas is laid out when it is asked to be.
    layout: layout::Settings,
    /// The tool in hand, and the outline of the shapes the shape tool
    /// draws.
    tool: Mode,
    shape: &'static str,
    /// Whether the tool in hand is kept for use after use, until another
    /// is chosen (by a double click on it, or a click with Shift), or
    /// put down after one use and the selection tool taken up again.
    tool_kept: bool,
    /// What the tool has made since it was kept, and on which canvas: it
    /// is selected when the selection tool is taken up again, so that it
    /// can all be changed at once.
    kept_made: (usize, Vec<i64>),
    /// The style each drawing tool draws in (`templates.rs`).
    templates: Templates,
    /// The words being typed on the canvas and what is selected in them,
    /// while they are: what the inspector and the Format menu are about.
    words: Option<Words>,
    /// The panel that hangs from the well showing the tool in hand, if it
    /// is open: the tool's style and the styles on the canvas to choose.
    styles: Option<StylesPanel>,
    /// How many times small pictures of styles have been asked for, so
    /// that a late answer is known.
    swatches_asked: u64,
    /// The stencil library (`stencils.rs`).
    stencils: StencilsPanel,
    /// Whether the toolkit has made the window yet. Before, its size can
    /// be said outright; after, it has to be asked for.
    made: bool,
    /// Whether the window is to be given the size that suits its
    /// document: set when a document is shown in it.
    to_size: bool,
    /// Until when the picture is fitted again whenever the canvas changes
    /// size: for a moment after the window has been asked to change size,
    /// which it does not do at once.
    settling: Option<std::time::Instant>,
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
    /// The sizes windows are to be given, for the event loop to carry out.
    resizes: host::Resizes,
    /// Fields to be given the keys once windows are built again.
    focuses: host::Focuses,
    /// The command last run by a key or from the system's menu bar: which
    /// it was, whether it came from the menu bar, and when (`keyed`).
    last_keyed: Option<(Command, bool, std::time::Instant)>,
    /// What was last cut or copied, in whichever window: every window
    /// pastes from it. It is the program's own, and not the system's:
    /// nothing is shared with other programs.
    clipboard: Option<Arc<Clip>>,
    /// The brands colors are picked from, and which is in use: the
    /// same for every window, and kept from one run to the next.
    brands: brands::Brands,
    /// Where copies of documents with changes not saved are kept. Only
    /// `main` gives the program one, so that no test writes among the
    /// user's own files.
    autosaves: Option<Arc<autosave::Autosaves>>,
    /// Where a person's own stencils are kept. Only `main` gives the
    /// program one, so that no test reads the user's own files.
    stencils_folder: Option<PathBuf>,
    /// How many times it has been pasted, which is how many steps aside
    /// the next pasting is put so as not to lie on the last. What was cut
    /// is first put back where it was; what was copied, one step aside.
    pastes: usize,
    #[cfg(target_os = "macos")]
    system_menus: Option<diagrand_ui_kit::NativeMenus>,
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
    // The user's own brands, which only the program as a person runs it
    // reads or writes: `App::new` has none, so that no test does.
    if let Some(folder) = brands::user_folder() {
        app.brands = brands::Brands::at(folder);
    }
    // And their own stencils, likewise.
    app.stencils_folder = diagrand_engine::stencil::user_folder();
    // Copies of documents with changes not saved are kept there, and what
    // a Diagrand that did not end as it should left is offered back.
    match autosave::folder().map(autosave::Autosaves::at) {
        Some(Ok(autosaves)) => {
            app.windows[0].recovering = autosaves.left_over();
            app.autosaves = Some(Arc::new(autosaves));
        }
        Some(Err(error)) => eprintln!("warning: no copies of changes will be kept: {error}"),
        None => {}
    }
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
    let resizes = app.resizes.clone();
    let focuses = app.focuses.clone();
    let (driver, first) = Xilem::new(app, windows)
        .into_driver_and_windows(move |event| proxy.send_event(event).map_err(|error| error.0));
    // The loop is ours, for what the toolkit's own gets wrong (`host`).
    host::run(event_loop, first, driver, ended, resizes, focuses)
}

#[cfg(test)]
mod tests;
