//! An open document, the edits made to it, and undoing them.
//!
//! A document is an immutable snapshot: an edit makes a new document that
//! shares every unchanged canvas, layer and graphic with the old one. Undo is
//! therefore a stack of snapshots, and no command needs a hand-written
//! inverse.
//!
//! Every edit is a [`Command`]: plain data that a menu item, a gesture or a
//! command line can each produce. Only a few exist so far. A command that
//! moves or reshapes graphics also settles the canvas: the lines attached to
//! what moved are aimed again and their labels follow (`arrange`).

use std::fmt;
use std::sync::Arc;

use diagrand_model::{Canvas, Document, Point, Rect, Vec2};

use crate::arrange::{self, Effect};
pub use crate::arrange::{Along, Axis, EndPlace};
use crate::create;
use crate::layers::{self, Did};
pub use crate::layers::{CanvasSetting, LayerSetting};
use crate::pieces;
use crate::properties::{self, Value};
use crate::structure;
pub use crate::structure::{Clip, Depth};

/// One edit to a document.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Gives a canvas a new title.
    RenameCanvas {
        /// The position of the canvas, counting from 0.
        canvas: usize,
        name: String,
    },
    /// Sets or clears the name of a graphic.
    SetName {
        canvas: usize,
        /// The ID of the graphic.
        graphic: i64,
        name: Option<String>,
    },
    /// Sets or clears the note attached to a graphic. The note is RTF.
    SetNotes {
        canvas: usize,
        graphic: i64,
        notes: Option<String>,
    },
    /// Moves graphics by a distance. Lines attached to them follow, and so
    /// do the labels on those lines. A graphic inside a group that is also
    /// named moves with its group, once.
    Move {
        canvas: usize,
        /// The IDs of the graphics.
        graphics: Vec<i64>,
        by: Vec2,
    },
    /// Moves one point of a line, counting from 0 at its tail: a free end,
    /// or a point it passes through. Its labels follow.
    MoveLinePoint {
        canvas: usize,
        line: i64,
        point: usize,
        to: Point,
    },
    /// Gives a line one more point to pass through, at a place. A straight
    /// line then bends there if the point is moved; an orthogonal line
    /// turns there.
    AddLinePoint { canvas: usize, line: i64, at: Point },
    /// Lays graphics out by the lines between them, in ranks
    /// ([`crate::layout`]): those named, or with none named everything
    /// that can be moved. Lines and labels follow as for
    /// [`Command::Move`]; a line between two things laid out is bent anew
    /// where the layout needs it bent, and is otherwise made straight.
    Layout {
        canvas: usize,
        graphics: Vec<i64>,
        settings: crate::layout::Settings,
    },
    /// Changes something about a canvas itself: how it is sized, how
    /// large it is, its grid.
    SetCanvas { canvas: usize, to: CanvasSetting },
    /// Says which brand the document was made in, in its `UserInfo`, or
    /// says nothing of one. Its tools in the window follow it.
    SetBrand { brand: Option<String> },
    /// Says something of the document in its `UserInfo`, under one of the
    /// keys of [`diagrand_model::DOCUMENT_DATA`]: words, or for a list its
    /// items parted at commas; nothing takes the key away.
    SetDocumentData { key: String, words: String },
    /// Gives a graphic a magnet at a place on the canvas
    /// ([`crate::magnets`]).
    AddMagnet {
        canvas: usize,
        graphic: i64,
        at: Point,
    },
    /// Moves a magnet of a graphic, counting from 1, to a place on the
    /// canvas; the lines on it follow.
    MoveMagnet {
        canvas: usize,
        graphic: i64,
        magnet: i64,
        to: Point,
    },
    /// Takes a magnet of a graphic away, counting from 1: a line on it is
    /// on the graphic as a whole from then on.
    DeleteMagnet {
        canvas: usize,
        graphic: i64,
        magnet: i64,
    },
    /// Gives a canvas its ruler guides in place of those it had: the x of
    /// each that runs up and down, and the y of each that runs across.
    SetGuides {
        canvas: usize,
        vertical: Vec<f64>,
        horizontal: Vec<f64>,
    },
    /// Gives shapes a picture to fill them, or with `None` takes theirs
    /// away. A picture new to the document is added to it, numbered after
    /// those it has; how it is fitted is the shapes' own (`image.sizing`).
    SetImage {
        canvas: usize,
        graphics: Vec<i64>,
        image: Option<NewImage>,
    },
    /// Gives a line the points it passes through between its ends, in
    /// order from its tail, in place of any it had. None makes it run
    /// straight from end to end. Its ends stay where they are held, and
    /// its labels follow.
    SetLineVia {
        canvas: usize,
        line: i64,
        via: Vec<Point>,
    },
    /// Reverses lines: each runs the other way, from where its head was to
    /// where its tail was, so that its arrowheads point back; its labels
    /// stay where they are.
    ReverseLines { canvas: usize, lines: Vec<i64> },
    /// Puts one end of a line somewhere: its head, or else its tail. On a
    /// graphic it is attached to it, and goes where that goes from then
    /// on; at a place it is attached to nothing. Its labels follow.
    SetLineEnd {
        canvas: usize,
        line: i64,
        head: bool,
        to: EndPlace,
    },
    /// Stretches several graphics together, as if the box `from` that
    /// holds them were pulled to the shape of `to`: each is moved and
    /// scaled by where it is in the box. Lines among them are stretched
    /// too, by their free ends and the points they pass through. Lines and
    /// labels follow as for [`Command::Move`].
    Stretch {
        canvas: usize,
        graphics: Vec<i64>,
        from: Rect,
        to: Rect,
    },
    /// Gives a shape, a group or a table new bounds: a new place, a new
    /// size, or both. What is inside a group is moved and scaled with it.
    /// Lines and labels follow as for [`Command::Move`].
    SetBounds {
        canvas: usize,
        graphic: i64,
        bounds: Rect,
    },
    /// As [`Command::SetBounds`], for a shape resized by hand, with one
    /// thing more: if it is words whose box follows them (text with no box,
    /// as `add text` makes it, which does not wrap and is sized to its
    /// words) and it has been given another width, its words now wrap to
    /// that width, as they would otherwise stick out of a box made narrower
    /// than they are. A shape that was told not to wrap is left so (the
    /// owner's word, 4 December 2026).
    ResizeByHand {
        canvas: usize,
        graphic: i64,
        bounds: Rect,
    },
    /// Makes a shape on the canvas's active layer, in front of what is
    /// there. It casts no shadow. The report names it as created.
    AddShape {
        canvas: usize,
        /// The name of its outline, such as `Rectangle`.
        shape: String,
        bounds: Rect,
        name: Option<String>,
        /// Its text, in OmniGraffle's default style.
        text: Option<String>,
    },
    /// Makes text that stands alone, with no box round it, its top left
    /// corner at a point. `size` is how big the text is, if it has been
    /// measured; otherwise it is estimated.
    AddText {
        canvas: usize,
        at: Point,
        size: Option<(f64, f64)>,
        text: String,
        name: Option<String>,
    },
    /// Makes words that stand alone, with all their styles, their box's top
    /// left corner at a point and as big as `size` if they were measured:
    /// what a window's editor hands back for words typed where there was
    /// nothing.
    AddRichText {
        canvas: usize,
        at: Point,
        size: Option<(f64, f64)>,
        text: diagrand_text::attributed::AttributedText,
    },
    /// Puts a new label on a line, a share of the way along it from its
    /// tail, with a text and all its styles: what a window's editor hands
    /// back for words typed on a line with the text tool. `size`, if
    /// given, is the label's, its padding included.
    AddLabel {
        canvas: usize,
        line: i64,
        position: f64,
        size: Option<(f64, f64)>,
        text: diagrand_text::attributed::AttributedText,
    },
    /// Gives a shape a text with all its styles: what a window's editor
    /// hands back when the typing is done, so that typing over words of
    /// several styles keeps them. A text the one-style form holds whole is
    /// written in that form.
    SetRichText {
        canvas: usize,
        graphic: i64,
        text: diagrand_text::attributed::AttributedText,
    },
    /// Carries out a command that makes graphics (`AddShape`, `AddText`,
    /// `DrawLine`, `AddLine`), and gives what it made the style of
    /// another graphic, which need be on no canvas: its fill, stroke,
    /// shadow, the kind of line and its arrowheads, and how its words are
    /// set ([`styles::DRAWN`](crate::styles::DRAWN)). One undo step.
    Like {
        made: Box<Command>,
        like: Arc<diagrand_model::Graphic>,
    },
    /// Several commands carried out in turn as one: all of them or none,
    /// one undo step, and what each did in one report. The window gives a
    /// shape its typed words and the height they need so.
    Together(Vec<Command>),
    /// Draws a line through points, attached to nothing, with no
    /// arrowheads.
    AddLine {
        canvas: usize,
        points: Vec<Point>,
        name: Option<String>,
    },
    /// Adds a layer to a canvas, in front of the others, and makes it the
    /// one new graphics are put on. With no name it is given one.
    AddLayer { canvas: usize, name: Option<String> },
    /// Takes a layer away, counting from 0 at the front, with everything
    /// on it and the lines attached to what was on it. A canvas keeps at
    /// least one layer.
    DeleteLayer { canvas: usize, layer: usize },
    /// Changes one thing about a layer: its name, whether it shows, is
    /// locked or prints, or that it is the one new graphics are put on.
    SetLayer {
        canvas: usize,
        layer: usize,
        to: LayerSetting,
    },
    /// Moves a layer to another place among the layers, 0 being the front.
    MoveLayer {
        canvas: usize,
        layer: usize,
        to: usize,
    },
    /// Puts graphics on a layer of their canvas just in front of a graphic
    /// on it, or with `None` behind everything on it: what is in the
    /// sidebar's list just above that graphic, or at the foot of the
    /// layer. Their order among themselves is kept, and the labels of a
    /// line go with it.
    Restack {
        canvas: usize,
        graphics: Vec<i64>,
        layer: usize,
        in_front_of: Option<i64>,
    },
    /// Copies graphics onto a layer of their canvas, just in front of a
    /// graphic on it or with `None` behind everything on it, as
    /// [`Command::Restack`] would put them: what a drag with Option held
    /// in the sidebar does. The copies are new, where the graphics are.
    CopyTo {
        canvas: usize,
        graphics: Vec<i64>,
        layer: usize,
        in_front_of: Option<i64>,
    },
    /// Puts graphics into a group already there, in front of what is in
    /// it: what dropping them on its row in the sidebar does. The labels
    /// of a line go with it.
    IntoGroup {
        canvas: usize,
        graphics: Vec<i64>,
        group: i64,
    },
    /// Moves a layer, with what is on it, to another canvas, in front of
    /// its layers: or with `keep` copies it there. What goes is pasted
    /// there, new, with IDs of that canvas, as cutting and pasting would,
    /// lines attached to what stays being taken away.
    LayerToCanvas {
        canvas: usize,
        layer: usize,
        to: usize,
        keep: bool,
    },
    /// Moves a canvas to another place among the canvases.
    MoveCanvas { from: usize, to: usize },
    /// Sets the note kept with a canvas (its Canvas Data), or with `None`
    /// takes it away. Plain words, of several lines if need be.
    SetCanvasNote { canvas: usize, note: Option<String> },
    /// Gives a canvas a picture behind everything on it, or with `None`
    /// takes its picture away. It is kept as a shape's is, by the graphic
    /// OmniGraffle keeps a canvas's background in, which is made if the
    /// canvas has none; how it is fitted is `CanvasSetting::BackgroundSizing`.
    SetCanvasImage {
        canvas: usize,
        image: Option<NewImage>,
    },
    /// Moves graphics to another canvas, onto its layer in hand, where they
    /// were on theirs: as cutting them and pasting them there would, lines
    /// attached to what stays being taken away. What is made there is new,
    /// with IDs of that canvas.
    MoveToCanvas {
        canvas: usize,
        graphics: Vec<i64>,
        to: usize,
    },
    /// Moves graphics to another layer of their canvas, in front of what
    /// is on it. The labels of a line go with it.
    Relayer {
        canvas: usize,
        graphics: Vec<i64>,
        layer: usize,
    },
    /// Adds a canvas after the others, with one layer and nothing on it.
    /// With `like`, it has the size and the grid of that canvas.
    AddCanvas {
        name: Option<String>,
        like: Option<usize>,
    },
    /// Takes a canvas away, with everything on it. A document keeps at
    /// least one.
    DeleteCanvas { canvas: usize },
    /// Puts on a canvas what was copied from one ([`Session::copy`]): on
    /// its active layer, in front, with new IDs, moved by a distance from
    /// where it was copied.
    Paste {
        canvas: usize,
        clip: Arc<Clip>,
        by: Vec2,
    },
    /// Puts what was copied in a graphic's place: a piece of a stencil in
    /// the place of a shape, a group or a table. The new thing has the
    /// piece's outline, style and size, its middle where the old one's
    /// was; it keeps the old one's ID, so that its lines stay joined, its
    /// name, its note, its place among the others, and, shape for shape,
    /// its words. The report names the graphic as removed and as created.
    ///
    /// **The new thing takes up as much room as the old one, in its own
    /// proportions** (the owner's rule, 5 December 2026: "keep the area
    /// of the rect from the shape being dropped on (just the widthxheight
    /// of its enclosing rect) and the aspect ratio of the thing being
    /// dropped"). At its own size a piece wanted resizing at once; given
    /// the old box outright, a piece that is a picture of something was
    /// out of shape. It is about the old one's middle, to whole points.
    /// With `own_size` it keeps the size it has in its stencil. Whether
    /// the words then fit is not this command's to know, the engine's
    /// commands having no fonts: whoever has them asks
    /// [`check::fitting_words`](crate::check::fitting_words) afterwards.
    Replace {
        canvas: usize,
        graphic: i64,
        clip: Arc<Clip>,
        own_size: bool,
    },
    /// Has two things exchange places, the middle of each going where the
    /// other's was, and each taking over the lines that were joined to
    /// the other, so that every line runs where it ran. Neither may be a
    /// line or a line's label, nor one inside the other.
    Swap {
        canvas: usize,
        first: i64,
        second: i64,
    },
    /// Puts what was copied into a line: a piece of a stencil, with its
    /// middle at a place, or at the middle of the line. The line then
    /// ends on the piece and a copy of it runs on from the piece to where
    /// the line ended: two lines alike, each with the old one's stroke
    /// and arrowheads (the owner's design, 5 December 2026: "a line with
    /// an arrow from A to C and an identical line with an arrow from C to
    /// B"). The points the line passed through are shared between the
    /// two, and one within the piece's box is taken out ("C will drag the
    /// line there"); a label stays with the half it is on, as far along
    /// that half as it was along the line.
    Insert {
        canvas: usize,
        line: i64,
        clip: Arc<Clip>,
        at: Option<Point>,
    },
    /// Draws a line as it is drawn by hand, from one place to another:
    /// each a graphic, which that end is attached to, or a point, passing
    /// through the points `via` between them, as
    /// [`Command::SetLineVia`] gives them. It has an arrowhead at its head.
    DrawLine {
        canvas: usize,
        tail: EndPlace,
        via: Vec<Point>,
        head: EndPlace,
    },
    /// Lines graphics up with the first of them, which stays where it is.
    /// Lines and labels follow as for [`Command::Move`].
    Align {
        canvas: usize,
        graphics: Vec<i64>,
        along: Along,
    },
    /// Turns graphics over, left to right (`across`) or top to bottom. A
    /// shape is turned over where it is. A group is turned over as a
    /// whole, as OmniGraffle does it: each thing in it is turned over and
    /// put where its mirror image is, across the middle of the group, so
    /// that what was at the top is at the bottom. A line alone is mirrored
    /// across its own middle. Lines attached follow.
    Flip {
        canvas: usize,
        graphics: Vec<i64>,
        across: bool,
    },
    /// Moves each graphic so that the top left corner of what it covers
    /// is on the canvas's grid, at the grid point nearest. Lines among
    /// them are left, and follow what they are attached to.
    AlignToGrid { canvas: usize, graphics: Vec<i64> },
    /// Lines each graphic up with the canvas: its left edge with the
    /// canvas's left, its middle with the canvas's middle, and so on.
    /// The canvas must have edges (a set size). Lines among them are left,
    /// and follow what they are attached to.
    AlignToCanvas {
        canvas: usize,
        graphics: Vec<i64>,
        along: Along,
    },
    /// Spreads graphics out in a row or a column, with the same gap between
    /// each and the next. Lines are not counted, and stay where they are
    /// unless what they are attached to moves. With no gap given, the two at the ends stay and
    /// the others are spaced between them; with one, the first stays.
    Distribute {
        canvas: usize,
        graphics: Vec<i64>,
        axis: Axis,
        gap: Option<f64>,
    },
    /// Makes graphics as wide (across) or as tall (down) as the widest or
    /// tallest of them, each keeping its middle where it was. Lines are
    /// passed over. Lines and labels follow as for [`Command::Move`].
    MatchSize {
        canvas: usize,
        graphics: Vec<i64>,
        axis: Axis,
    },
    /// Sends graphics forward or back among the others on their layer or
    /// in their group. The labels of a line go with it.
    Order {
        canvas: usize,
        graphics: Vec<i64>,
        to: Depth,
    },
    /// Makes one group of graphics that are on one layer. The report names
    /// the group as created.
    Group {
        canvas: usize,
        graphics: Vec<i64>,
        name: Option<String>,
    },
    /// Takes groups apart, leaving what was in them where it was.
    Ungroup { canvas: usize, graphics: Vec<i64> },
    /// Copies graphics, each copy in front and moved by a distance. The
    /// report names the copies as created.
    Duplicate {
        canvas: usize,
        graphics: Vec<i64>,
        by: Vec2,
    },
    /// Draws a line from one graphic to another, attached at both ends,
    /// with an arrowhead at its head and, if asked, a label at its middle.
    Connect {
        canvas: usize,
        /// The ID of the graphic the line starts from.
        tail: i64,
        /// The ID of the graphic it points to.
        head: i64,
        label: Option<String>,
        /// The magnets of those graphics it is on, counting from 1, if any:
        /// otherwise each end goes to the magnet nearest, or the outline.
        tail_magnet: Option<i64>,
        head_magnet: Option<i64>,
    },
    /// Takes graphics away, and with them the lines attached to them and
    /// the labels of every line that goes: a line joined to nothing it was
    /// drawn to join is seldom wanted. With `keep_lines`, such a line
    /// stays, let go at that end, as OmniGraffle leaves it.
    Delete {
        canvas: usize,
        graphics: Vec<i64>,
        keep_lines: bool,
    },
    /// Sets a property, by its name in the table of properties
    /// ([`crate::properties`]), on graphics. A matter of style set on a
    /// group is set on everything in it that it applies to. Whatever
    /// depends on the change follows: lines, labels.
    Set {
        canvas: usize,
        graphics: Vec<i64>,
        property: String,
        value: Value,
    },
}

/// Why a command could not be applied. The document is left as it was.
/// A picture to be given to shapes: what kind of file it is, by the ending
/// a file of its kind has (`png`, `jpg`, `tiff`, `pdf`), and its bytes.
/// Whoever reads it from a file sees first that it can be drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct NewImage {
    pub extension: String,
    pub bytes: Arc<Vec<u8>>,
}

/// The kinds of picture a shape can be filled with.
pub const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "tif", "tiff", "pdf"];

#[derive(Debug, Clone, PartialEq)]
pub enum CommandError {
    NoSuchCanvas {
        canvas: usize,
        count: usize,
    },
    NoSuchGraphic {
        canvas: usize,
        graphic: i64,
    },
    /// The graphic is locked, or (`layer`) is on a locked layer.
    Locked {
        canvas: usize,
        graphic: i64,
        layer: bool,
    },
    /// The graphic is the label of a line, and goes where its line goes.
    IsLabel {
        canvas: usize,
        graphic: i64,
        line: i64,
    },
    /// The graphic is a line, which has no size of its own to set.
    NotSizable {
        canvas: usize,
        graphic: i64,
    },
    /// The graphic is of a kind Diagrand does not know.
    UnknownKind {
        canvas: usize,
        graphic: i64,
        class: String,
    },
    /// A layer that would have to change is locked: the active one, which
    /// new graphics go on, or one that was to be deleted or added to.
    LayerLocked {
        canvas: usize,
        layer: String,
    },
    /// The property is not one this graphic has, nor anything in it.
    DoesNotApply {
        canvas: usize,
        graphic: i64,
        property: &'static str,
        /// What the property does apply to, in words.
        applies: &'static str,
    },
    /// There is no property of this name. `near` holds the names nearest
    /// to it.
    NoSuchProperty {
        property: String,
        near: Vec<&'static str>,
    },
    /// A value the command was given cannot be used. The text says why.
    BadValue(String),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchCanvas { canvas, count } => write!(
                f,
                "there is no canvas {}; the document has {count}",
                canvas + 1
            ),
            Self::NoSuchGraphic { canvas, graphic } => {
                write!(f, "there is no graphic #{graphic} on canvas {}", canvas + 1)
            }
            Self::Locked {
                graphic,
                layer: false,
                ..
            } => write!(f, "graphic #{graphic} is locked"),
            Self::Locked {
                graphic,
                layer: true,
                ..
            } => write!(f, "graphic #{graphic} is on a locked layer"),
            Self::IsLabel { graphic, line, .. } => write!(
                f,
                "graphic #{graphic} is the label of line #{line} and goes where the line goes"
            ),
            Self::NotSizable { graphic, .. } => write!(
                f,
                "graphic #{graphic} is a line, which has no size of its own"
            ),
            Self::UnknownKind { graphic, class, .. } => write!(
                f,
                "graphic #{graphic} is of a kind Diagrand does not know ({class:?})"
            ),
            Self::LayerLocked { layer, .. } => {
                write!(f, "the layer {layer:?} is locked")
            }
            Self::DoesNotApply {
                graphic,
                property,
                applies,
                ..
            } => write!(
                f,
                "graphic #{graphic} has no {property}: that is a property of {applies}"
            ),
            Self::NoSuchProperty { property, .. } => {
                write!(f, "there is no property called {property:?}")
            }
            Self::BadValue(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for CommandError {}

/// One thing a command changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub canvas: usize,
    /// The graphic changed, or `None` when it is the canvas itself.
    pub graphic: Option<i64>,
    /// The property changed, such as `name`. Two are not properties:
    /// `created` and `removed` say that the graphic was made or taken away,
    /// and have no before or after.
    pub property: &'static str,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// What a command did. Empty when the document already was as asked.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChangeReport {
    pub changes: Vec<Change>,
}

/// One open document, as a front end sees it.
#[derive(Debug, Clone)]
pub struct Session {
    document: Arc<Document>,
    undo: Vec<Arc<Document>>,
    redo: Vec<Arc<Document>>,
}

impl Session {
    pub fn new(document: Document) -> Self {
        Self {
            document: Arc::new(document),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// The document as it now stands. Cheap to keep: it is a shared snapshot.
    pub fn document(&self) -> &Arc<Document> {
        &self.document
    }

    /// Takes a copy of graphics of a canvas, to be put somewhere by
    /// [`Command::Paste`]: here or in another document. Nothing changes.
    pub fn copy(&self, canvas: usize, graphics: &[i64]) -> Result<Arc<Clip>, CommandError> {
        let on = self
            .document
            .canvases
            .get(canvas)
            .ok_or(CommandError::NoSuchCanvas {
                canvas,
                count: self.document.canvases.len(),
            })?;
        structure::copy(on, canvas, graphics, &self.document.images).map(Arc::new)
    }

    /// Applies a command. If it changes anything, that becomes one undo step
    /// and whatever had been undone can no longer be redone.
    pub fn apply(&mut self, command: &Command) -> Result<ChangeReport, CommandError> {
        let mut edited = Document::clone(&self.document);
        let report = run(&mut edited, command)?;
        if !report.changes.is_empty() {
            let before = std::mem::replace(&mut self.document, Arc::new(edited));
            self.undo.push(before);
            self.redo.clear();
        }
        Ok(report)
    }

    /// Applies several commands as one: all of them or, if any cannot be
    /// done, none; and one undo step for the lot.
    pub fn apply_all(&mut self, commands: &[Command]) -> Result<ChangeReport, CommandError> {
        let mut edited = Document::clone(&self.document);
        let mut report = ChangeReport::default();
        for command in commands {
            report.changes.extend(run(&mut edited, command)?.changes);
        }
        if !report.changes.is_empty() {
            let before = std::mem::replace(&mut self.document, Arc::new(edited));
            self.undo.push(before);
            self.redo.clear();
        }
        Ok(report)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Steps back to before the last command. Returns whether there was one.
    /// Makes a layer of a canvas the one new graphics go on, as choosing it
    /// in a list does. It is no step to undo (the owner's word, 4 December
    /// 2026): undo and redo keep the choice, carrying it to the document
    /// they bring back. Returns whether anything changed.
    pub fn choose_layer(&mut self, canvas: usize, layer: usize) -> Result<bool, CommandError> {
        let count = self.document.canvases.len();
        let on = self
            .document
            .canvases
            .get(canvas)
            .ok_or(CommandError::NoSuchCanvas { canvas, count })?;
        if layer >= on.layers.len() {
            return Err(CommandError::BadValue(format!(
                "canvas {} has {} layers, and no layer {}",
                canvas + 1,
                on.layers.len(),
                layer + 1
            )));
        }
        if on.active_layer == layer {
            return Ok(false);
        }
        let mut chosen = Document::clone(&self.document);
        Arc::make_mut(&mut chosen.canvases[canvas]).active_layer = layer;
        self.document = Arc::new(chosen);
        Ok(true)
    }

    /// Gives the document now the layers chosen in `from`, where it has
    /// the same canvases, so that undo and redo do not undo a choice.
    fn keep_choices(&mut self, from: &Document) {
        if from.canvases.len() != self.document.canvases.len() {
            return;
        }
        for (index, was) in from.canvases.iter().enumerate() {
            let now = &self.document.canvases[index];
            let layer = was.active_layer.min(now.layers.len().saturating_sub(1));
            if now.active_layer != layer {
                let document = Arc::make_mut(&mut self.document);
                Arc::make_mut(&mut document.canvases[index]).active_layer = layer;
            }
        }
    }

    /// Applies a command as a part of the step before it: the document
    /// changes, and one undo still takes back that step and this together.
    /// For what can only be worked out once a step is made, and belongs to
    /// it: a shape grown for its words after it took another's place.
    /// Whoever calls it sees that nothing has been done between.
    pub fn amend(&mut self, command: &Command) -> Result<ChangeReport, CommandError> {
        let mut edited = Document::clone(&self.document);
        let report = run(&mut edited, command)?;
        if !report.changes.is_empty() {
            self.document = Arc::new(edited);
        }
        Ok(report)
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut self.document, previous);
        self.keep_choices(&now);
        self.redo.push(now);
        true
    }

    /// Steps forward again after an undo. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut self.document, next);
        self.keep_choices(&now);
        self.undo.push(now);
        true
    }
}

/// Carries out a command on a document that is the caller's to change.
fn run(document: &mut Document, command: &Command) -> Result<ChangeReport, CommandError> {
    let mut report = ChangeReport::default();
    match command {
        Command::RenameCanvas { canvas, name } => {
            let index = *canvas;
            let current = &canvas_at(document, index)?.name;
            if current != name {
                report.changes.push(Change {
                    canvas: index,
                    graphic: None,
                    property: "name",
                    before: Some(current.clone()),
                    after: Some(name.clone()),
                });
                Arc::make_mut(&mut document.canvases[index]).name = name.clone();
            }
        }
        Command::SetName {
            canvas,
            graphic,
            name,
        } => set_text(
            document,
            *canvas,
            *graphic,
            "name",
            name,
            &mut report,
            |graphic| &mut graphic.name,
        )?,
        Command::SetNotes {
            canvas,
            graphic,
            notes,
        } => set_text(
            document,
            *canvas,
            *graphic,
            "notes",
            notes,
            &mut report,
            |graphic| &mut graphic.notes,
        )?,
        Command::Move {
            canvas,
            graphics,
            by,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (moved, changed) = arrange::move_graphics(on, *canvas, graphics, *by)?;
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, moved, followed);
        }
        Command::MoveLinePoint {
            canvas,
            line,
            point,
            to,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (moved, changed) = arrange::move_line_point(on, *canvas, *line, *point, *to)?;
            let followed = arrange::settle(on, &changed);
            // The line is said once, as having had a point moved.
            let followed = followed
                .into_iter()
                .filter(|effect| effect.graphic != *line)
                .collect();
            record(&mut report, *canvas, moved, followed);
        }
        Command::SetLineEnd {
            canvas,
            line,
            head,
            to,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (moved, changed) = arrange::set_line_end(on, *canvas, *line, *head, *to)?;
            // The line is said once, as having had an end put somewhere.
            let followed = arrange::settle(on, &changed)
                .into_iter()
                .filter(|effect| effect.graphic != *line)
                .collect();
            record(&mut report, *canvas, moved, followed);
        }
        Command::Layout {
            canvas,
            graphics,
            settings,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (moved, changed) = arrange::lay_out(on, *canvas, graphics, settings)?;
            // A line that was bent is said once, as bent.
            let bent: std::collections::BTreeSet<i64> = moved
                .iter()
                .filter(|effect| effect.property == "via")
                .map(|effect| effect.graphic)
                .collect();
            let followed = arrange::settle(on, &changed)
                .into_iter()
                .filter(|effect| !bent.contains(&effect.graphic))
                .collect();
            record(&mut report, *canvas, moved, followed);
        }
        Command::SetImage {
            canvas,
            graphics,
            image,
        } => {
            canvas_at(document, *canvas)?;
            // Each must be a shape that is not a label, and may be changed,
            // before anything is.
            for id in graphics {
                let graphic = arrange::editable(&document.canvases[*canvas], *canvas, *id)?;
                if graphic
                    .as_shape()
                    .filter(|shape| shape.label_of.is_none())
                    .is_none()
                {
                    return Err(CommandError::BadValue(format!(
                        "graphic #{id} takes no picture: a picture fills a shape, and not a \
                         line, a label or a group"
                    )));
                }
            }
            if let Some(new) = image {
                let extension = new.extension.to_ascii_lowercase();
                if !IMAGE_EXTENSIONS.contains(&extension.as_str()) {
                    return Err(CommandError::BadValue(format!(
                        "a picture is one of: {}",
                        IMAGE_EXTENSIONS.join(", ")
                    )));
                }
            }
            let number = image.as_ref().map(|new| {
                document.add_image(&new.extension.to_ascii_lowercase(), new.bytes.clone())
            });
            let said = |number: Option<i64>| match number {
                Some(number) => format!("image {number}"),
                None => "none".to_owned(),
            };
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let mut done = Vec::new();
            for id in graphics {
                let mut before = None;
                on.modify(*id, |graphic| {
                    if let diagrand_model::GraphicKind::Shape(shape) = &mut graphic.kind {
                        before = shape.image;
                        shape.image = number;
                    }
                });
                if before != number {
                    done.push(arrange::Effect {
                        graphic: *id,
                        property: "image",
                        before: said(before),
                        after: said(number),
                    });
                }
            }
            record(&mut report, *canvas, done, Vec::new());
        }
        Command::ReverseLines { canvas, lines } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (reversed, changed) = arrange::reverse_lines(on, *canvas, lines)?;
            let followed = arrange::settle(on, &changed)
                .into_iter()
                .filter(|effect| !lines.contains(&effect.graphic))
                .collect();
            record(&mut report, *canvas, reversed, followed);
        }
        Command::SetLineVia { canvas, line, via } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (bent, changed) = arrange::set_line_via(on, *canvas, *line, via)?;
            // The line is said once, as passing through other points.
            let followed = arrange::settle(on, &changed)
                .into_iter()
                .filter(|effect| effect.graphic != *line)
                .collect();
            record(&mut report, *canvas, bent, followed);
        }
        Command::AddLinePoint { canvas, line, at } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (added, changed) = arrange::add_line_point(on, *canvas, *line, *at)?;
            let followed = arrange::settle(on, &changed)
                .into_iter()
                .filter(|effect| effect.graphic != *line)
                .collect();
            record(&mut report, *canvas, added, followed);
        }
        Command::Stretch {
            canvas,
            graphics,
            from,
            to,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (stretched, changed) = arrange::stretch(on, *canvas, graphics, from, to)?;
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, stretched, followed);
        }
        Command::SetBounds {
            canvas,
            graphic,
            bounds,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (resized, changed) = arrange::set_bounds(on, *canvas, *graphic, *bounds)?;
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, resized, followed);
        }
        Command::ResizeByHand {
            canvas,
            graphic,
            bounds,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let narrower_or_wider = on
                .find(*graphic)
                .and_then(|found| found.bounds())
                .is_some_and(|was| was.width != bounds.width);
            let (resized, changed) = arrange::set_bounds(on, *canvas, *graphic, *bounds)?;
            if narrower_or_wider {
                on.modify(*graphic, |found| {
                    if let diagrand_model::GraphicKind::Shape(shape) = &mut found.kind
                        && !shape.wraps
                        && shape.text_fit == diagrand_model::TextFit::ResizeBoth
                    {
                        shape.wraps = true;
                        // It no longer takes its width from its words; its
                        // height still follows them.
                        shape.text_fit = diagrand_model::TextFit::ResizeVertically;
                    }
                });
            }
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, resized, followed);
        }
        Command::AddShape {
            canvas,
            shape,
            bounds,
            name,
            text,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let id = create::add_shape(
                on,
                *canvas,
                shape,
                *bounds,
                name.as_deref(),
                text.as_deref(),
            )?;
            note(&mut report, *canvas, &[id], "created");
        }
        Command::AddText {
            canvas,
            at,
            size,
            text,
            name,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let id = create::add_text(on, *canvas, *at, *size, text, name.as_deref())?;
            note(&mut report, *canvas, &[id], "created");
        }
        Command::DrawLine {
            canvas,
            tail,
            via,
            head,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let id = create::draw_line(on, *canvas, *tail, *head)?;
            if !via.is_empty() {
                let (_, changed) = arrange::set_line_via(on, *canvas, id, via)?;
                arrange::settle(on, &changed);
            }
            note(&mut report, *canvas, &[id], "created");
        }
        Command::AddLine {
            canvas,
            points,
            name,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let id = create::add_line(on, *canvas, points, name.as_deref())?;
            note(&mut report, *canvas, &[id], "created");
        }
        Command::Flip {
            canvas,
            graphics,
            across,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (flipped, changed) = arrange::flip(on, *canvas, graphics, *across)?;
            let followed = arrange::settle(on, &changed)
                .into_iter()
                .filter(|effect| !graphics.contains(&effect.graphic))
                .collect();
            record(&mut report, *canvas, flipped, followed);
        }
        Command::AlignToCanvas {
            canvas,
            graphics,
            along,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (moved, changed) = arrange::align_to_canvas(on, *canvas, graphics, *along)?;
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, moved, followed);
        }
        Command::AlignToGrid { canvas, graphics } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (moved, changed) = arrange::align_to_grid(on, *canvas, graphics)?;
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, moved, followed);
        }
        Command::Align {
            canvas,
            graphics,
            along,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (moved, changed) = arrange::align(on, *canvas, graphics, *along)?;
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, moved, followed);
        }
        Command::Distribute {
            canvas,
            graphics,
            axis,
            gap,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (moved, changed) = arrange::distribute(on, *canvas, graphics, *axis, *gap)?;
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, moved, followed);
        }
        Command::MatchSize {
            canvas,
            graphics,
            axis,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (resized, changed) = arrange::match_size(on, *canvas, graphics, *axis)?;
            let followed = arrange::settle(on, &changed);
            record(&mut report, *canvas, resized, followed);
        }
        Command::Order {
            canvas,
            graphics,
            to,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let moved = structure::order(on, *canvas, graphics, *to)?;
            record(&mut report, *canvas, moved, Vec::new());
        }
        Command::Group {
            canvas,
            graphics,
            name,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let id = structure::group(on, *canvas, graphics, name.as_deref())?;
            note(&mut report, *canvas, &[id], "created");
        }
        Command::Ungroup { canvas, graphics } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let gone = structure::ungroup(on, *canvas, graphics)?;
            note(&mut report, *canvas, &gone, "removed");
        }
        Command::Duplicate {
            canvas,
            graphics,
            by,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (made, followed) = structure::duplicate(on, *canvas, graphics, *by)?;
            note(&mut report, *canvas, &made, "created");
            record(&mut report, *canvas, Vec::new(), followed);
        }
        Command::Replace {
            canvas,
            graphic,
            clip,
            own_size,
        } => {
            canvas_at(document, *canvas)?;
            // Checked before any picture is added to the document.
            arrange::editable(&document.canvases[*canvas], *canvas, *graphic)?;
            let (images, image_numbers) = with_images_of(document, clip);
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let followed = pieces::replace(
                on,
                *canvas,
                *graphic,
                clip,
                *own_size,
                &images,
                &image_numbers,
            )?;
            note(&mut report, *canvas, &[*graphic], "removed");
            note(&mut report, *canvas, &[*graphic], "created");
            record(&mut report, *canvas, Vec::new(), followed);
        }
        Command::Insert {
            canvas,
            line,
            clip,
            at,
        } => {
            canvas_at(document, *canvas)?;
            // Checked before any picture is added to the document.
            arrange::editable(&document.canvases[*canvas], *canvas, *line)?;
            let (images, image_numbers) = with_images_of(document, clip);
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let did = pieces::insert(on, *canvas, *line, clip, *at, &images, &image_numbers)?;
            note(&mut report, *canvas, &did.made, "created");
            record(&mut report, *canvas, did.done, did.followed);
        }
        Command::Swap {
            canvas,
            first,
            second,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (done, followed) = pieces::swap(on, *canvas, *first, *second)?;
            record(&mut report, *canvas, done, followed);
        }
        Command::Paste { canvas, clip, by } => {
            canvas_at(document, *canvas)?;
            let (images, image_numbers) = with_images_of(document, clip);
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (made, followed) =
                structure::paste(on, *canvas, clip, *by, &images, &image_numbers)?;
            note(&mut report, *canvas, &made, "created");
            record(&mut report, *canvas, Vec::new(), followed);
        }
        Command::Connect {
            canvas,
            tail,
            head,
            label,
            tail_magnet,
            head_magnet,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (made, followed) = create::connect(
                on,
                *canvas,
                (*tail, *tail_magnet),
                (*head, *head_magnet),
                label.as_deref(),
            )?;
            note(&mut report, *canvas, &made, "created");
            record(&mut report, *canvas, Vec::new(), followed);
        }
        Command::AddLayer { canvas, name } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            said(&mut report, *canvas, layers::add_layer(on, name.as_deref()));
        }
        Command::DeleteLayer { canvas, layer } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (did, removed) = layers::delete_layer(on, *canvas, *layer)?;
            note(&mut report, *canvas, &removed, "removed");
            said(&mut report, *canvas, did);
        }
        Command::SetCanvas { canvas, to } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            said(&mut report, *canvas, layers::set_canvas(on, to)?);
        }
        Command::SetBrand { brand } => {
            let before = document.brand().map(str::to_owned);
            if before != *brand {
                document.set_brand(brand.as_deref());
                said(&mut report, 0, vec![("brand", before, brand.clone())]);
            }
        }
        Command::SetDocumentData { key, words } => {
            let Some((name, _, list)) = diagrand_model::DOCUMENT_DATA
                .iter()
                .find(|(_, known, _)| known == key)
            else {
                return Err(CommandError::BadValue(format!(
                    "{key:?} is not something said of a document"
                )));
            };
            let before = document.data(key);
            document.set_data(key, words, *list);
            let after = document.data(key);
            if before != after {
                said(&mut report, 0, vec![(name, before, after)]);
            }
        }
        Command::AddMagnet {
            canvas,
            graphic,
            at,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (done, followed) = crate::magnets::add(on, *canvas, *graphic, *at)?;
            record(&mut report, *canvas, done, followed);
        }
        Command::MoveMagnet {
            canvas,
            graphic,
            magnet,
            to,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (done, followed) = crate::magnets::move_to(on, *canvas, *graphic, *magnet, *to)?;
            record(&mut report, *canvas, done, followed);
        }
        Command::DeleteMagnet {
            canvas,
            graphic,
            magnet,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (done, followed) = crate::magnets::delete(on, *canvas, *graphic, *magnet)?;
            record(&mut report, *canvas, done, followed);
        }
        Command::SetGuides {
            canvas,
            vertical,
            horizontal,
        } => {
            canvas_at(document, *canvas)?;
            let finite = |values: &[f64]| values.iter().all(|value| value.is_finite());
            if !finite(vertical) || !finite(horizontal) {
                return Err(CommandError::BadValue("a guide is at a number".into()));
            }
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let list = |values: &[f64]| {
                values
                    .iter()
                    .map(|value| format!("{value}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let mut did = Vec::new();
            if on.vertical_guides != *vertical {
                did.push((
                    "vertical guides",
                    Some(list(&on.vertical_guides)),
                    Some(list(vertical)),
                ));
                on.vertical_guides = vertical.clone();
            }
            if on.horizontal_guides != *horizontal {
                did.push((
                    "horizontal guides",
                    Some(list(&on.horizontal_guides)),
                    Some(list(horizontal)),
                ));
                on.horizontal_guides = horizontal.clone();
            }
            said(&mut report, *canvas, did);
        }
        Command::SetLayer { canvas, layer, to } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            said(
                &mut report,
                *canvas,
                layers::set_layer(on, *canvas, *layer, to)?,
            );
        }
        Command::MoveLayer { canvas, layer, to } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            said(
                &mut report,
                *canvas,
                layers::move_layer(on, *canvas, *layer, *to)?,
            );
        }
        Command::Restack {
            canvas,
            graphics,
            layer,
            in_front_of,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let moved = layers::restack(on, *canvas, graphics, *layer, *in_front_of)?;
            for id in moved {
                report.changes.push(Change {
                    canvas: *canvas,
                    graphic: Some(id),
                    property: "stacking",
                    before: None,
                    after: Some(format!("on layer {}", layer + 1)),
                });
            }
        }
        Command::CopyTo {
            canvas,
            graphics,
            layer,
            in_front_of,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (made, followed) = structure::duplicate(on, *canvas, graphics, Vec2::ZERO)?;
            // Only what stands on a layer by itself is put somewhere: what
            // is in a copied group goes with it.
            let on_top: Vec<i64> = made
                .iter()
                .copied()
                .filter(|id| {
                    on.layers
                        .iter()
                        .any(|layer| layer.graphics.iter().any(|top| top.id == *id))
                })
                .collect();
            layers::restack(on, *canvas, &on_top, *layer, *in_front_of)?;
            note(&mut report, *canvas, &made, "created");
            record(&mut report, *canvas, Vec::new(), followed);
        }
        Command::SetCanvasImage { canvas, image } => {
            canvas_at(document, *canvas)?;
            if let Some(new) = image {
                let extension = new.extension.to_ascii_lowercase();
                if !IMAGE_EXTENSIONS.contains(&extension.as_str()) {
                    return Err(CommandError::BadValue(format!(
                        "a picture is one of: {}",
                        IMAGE_EXTENSIONS.join(", ")
                    )));
                }
            }
            let before = document.canvases[*canvas]
                .background
                .as_ref()
                .and_then(|graphic| graphic.as_shape())
                .and_then(|shape| shape.image);
            // Taking away what is not there changes nothing.
            if image.is_none() && before.is_none() {
                return Ok(report);
            }
            let number = image.as_ref().map(|new| {
                document.add_image(&new.extension.to_ascii_lowercase(), new.bytes.clone())
            });
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let background = layers::background_mut(on);
            if let diagrand_model::GraphicKind::Shape(shape) = &mut background.kind {
                shape.image = number;
            }
            if before != number {
                let said = |number: Option<i64>| number.map(|number| format!("image {number}"));
                report.changes.push(Change {
                    canvas: *canvas,
                    graphic: None,
                    property: "background.image",
                    before: said(before).or(Some("none".to_owned())),
                    after: said(number).or(Some("none".to_owned())),
                });
            }
        }
        Command::SetCanvasNote { canvas, note } => {
            canvas_at(document, *canvas)?;
            let note = note
                .as_deref()
                .map(str::trim_end)
                .filter(|note| !note.is_empty())
                .map(str::to_owned);
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            if on.note != note {
                let quoted =
                    |note: &Option<String>| note.as_deref().map(|note| format!("{note:?}"));
                report.changes.push(Change {
                    canvas: *canvas,
                    graphic: None,
                    property: "canvas.note",
                    before: quoted(&on.note),
                    after: quoted(&note),
                });
                on.note = note;
            }
        }
        Command::IntoGroup {
            canvas,
            graphics,
            group,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            for id in structure::into_group(on, *canvas, graphics, *group)? {
                report.changes.push(Change {
                    canvas: *canvas,
                    graphic: Some(id),
                    property: "group",
                    before: None,
                    after: Some(format!("in #{group}")),
                });
            }
        }
        Command::LayerToCanvas {
            canvas,
            layer,
            to,
            keep,
        } => {
            canvas_at(document, *canvas)?;
            canvas_at(document, *to)?;
            if canvas == to {
                return Err(CommandError::BadValue(
                    "the layer is on that canvas already".into(),
                ));
            }
            let source = &document.canvases[*canvas];
            let Some(found) = source.layers.get(*layer) else {
                return Err(CommandError::BadValue(format!(
                    "canvas {} has {} layers, and no layer {}",
                    canvas + 1,
                    source.layers.len(),
                    layer + 1
                )));
            };
            let (name, visible, prints, locked) = (
                found.name.clone(),
                found.visible,
                found.prints,
                found.locked,
            );
            let ids: Vec<i64> = found.graphics.iter().map(|graphic| graphic.id).collect();
            let clip = if ids.is_empty() {
                None
            } else {
                Some(structure::copy(source, *canvas, &ids, &document.images)?)
            };
            let images = document.images.clone();
            // A new layer in front, in hand while what goes is pasted on it.
            let target = Arc::make_mut(&mut document.canvases[*to]);
            let was = target.active_layer;
            target
                .layers
                .insert(0, Arc::new(diagrand_model::Layer::new(name.clone())));
            target.active_layer = 0;
            let mut made = Vec::new();
            if let Some(clip) = &clip {
                made = structure::paste(
                    target,
                    *to,
                    clip,
                    Vec2::ZERO,
                    &images,
                    &std::collections::BTreeMap::new(),
                )?
                .0;
            }
            let new = Arc::make_mut(&mut target.layers[0]);
            new.visible = visible;
            new.prints = prints;
            new.locked = locked;
            target.active_layer = was + 1;
            report.changes.push(Change {
                canvas: *to,
                graphic: None,
                property: "layer",
                before: None,
                after: Some(name),
            });
            note(&mut report, *to, &made, "created");
            if !keep {
                let removed = run(
                    document,
                    &Command::DeleteLayer {
                        canvas: *canvas,
                        layer: *layer,
                    },
                )?;
                report.changes.extend(removed.changes);
            }
        }
        Command::MoveCanvas { from, to } => {
            canvas_at(document, *from)?;
            let last = document.canvases.len() - 1;
            let to = (*to).min(last);
            if to != *from {
                let moved = document.canvases.remove(*from);
                document.canvases.insert(to, moved);
                report.changes.push(Change {
                    canvas: to,
                    graphic: None,
                    property: "canvas.place",
                    before: Some((from + 1).to_string()),
                    after: Some((to + 1).to_string()),
                });
            }
        }
        Command::MoveToCanvas {
            canvas,
            graphics,
            to,
        } => {
            canvas_at(document, *canvas)?;
            canvas_at(document, *to)?;
            if canvas == to {
                return Err(CommandError::BadValue(
                    "they are on that canvas already".into(),
                ));
            }
            let clip = Arc::new(structure::copy(
                &document.canvases[*canvas],
                *canvas,
                graphics,
                &document.images,
            )?);
            let mut made = run(
                document,
                &Command::Paste {
                    canvas: *to,
                    clip,
                    by: Vec2::ZERO,
                },
            )?;
            let removed = run(
                document,
                &Command::Delete {
                    canvas: *canvas,
                    graphics: graphics.clone(),
                    keep_lines: false,
                },
            )?;
            report.changes.append(&mut made.changes);
            report.changes.extend(removed.changes);
        }
        Command::Relayer {
            canvas,
            graphics,
            layer,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let moved = layers::relayer(on, *canvas, graphics, *layer)?;
            for id in moved {
                report.changes.push(Change {
                    canvas: *canvas,
                    graphic: Some(id),
                    property: "layer",
                    before: None,
                    after: Some((layer + 1).to_string()),
                });
            }
        }
        Command::AddCanvas { name, like } => {
            let (made, did) = layers::add_canvas(document, name.as_deref(), *like);
            said(&mut report, made, did);
        }
        Command::DeleteCanvas { canvas } => {
            let did = layers::delete_canvas(document, *canvas)?;
            said(&mut report, *canvas, did);
        }
        Command::Delete {
            canvas,
            graphics,
            keep_lines,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (removed, followed) = create::delete(on, *canvas, graphics, *keep_lines)?;
            note(&mut report, *canvas, &removed, "removed");
            record(&mut report, *canvas, Vec::new(), followed);
        }
        Command::AddRichText {
            canvas,
            at,
            size,
            text,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let id = create::add_text(on, *canvas, *at, *size, &text.text, None)?;
            properties::set_rich(on, *canvas, id, text)?;
            // As big as it was measured, whatever its styles would have it
            // reckoned at.
            if let Some((width, height)) = *size {
                on.modify(id, |graphic| {
                    if let diagrand_model::GraphicKind::Shape(shape) = &mut graphic.kind {
                        shape.bounds.width = width;
                        shape.bounds.height = height;
                    }
                });
            }
            note(&mut report, *canvas, &[id], "created");
        }
        Command::AddLabel {
            canvas,
            line,
            position,
            size,
            text,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let id = create::add_label(on, *canvas, *line, *position, *size, &text.text)?;
            properties::set_rich(on, *canvas, id, text)?;
            // As big as it was measured, whatever its styles would have it
            // reckoned at, and on the line where that puts it.
            if let Some((width, height)) = *size {
                on.modify(id, |graphic| {
                    if let diagrand_model::GraphicKind::Shape(shape) = &mut graphic.kind {
                        shape.bounds.width = width;
                        shape.bounds.height = height;
                    }
                });
            }
            arrange::place_label(on, id);
            note(&mut report, *canvas, &[id], "created");
        }
        Command::SetRichText {
            canvas,
            graphic,
            text,
        } => {
            canvas_at(document, *canvas)?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            let (set, followed) = properties::set_rich(on, *canvas, *graphic, text)?;
            record(&mut report, *canvas, set, followed);
        }
        Command::Together(commands) => {
            for command in commands {
                report.changes.extend(run(document, command)?.changes);
            }
        }
        Command::Like { made, like } => {
            report = run(document, made)?;
            let created: Vec<(usize, i64)> = report
                .changes
                .iter()
                .filter(|change| change.property == "created")
                .filter_map(|change| Some((change.canvas, change.graphic?)))
                .collect();
            for (canvas, id) in created {
                let on = Arc::make_mut(&mut document.canvases[canvas]);
                crate::styles::copy(like, on, canvas, id)?;
            }
        }
        Command::Set {
            canvas,
            graphics,
            property,
            value,
        } => {
            canvas_at(document, *canvas)?;
            let found = properties::find(property).ok_or_else(|| CommandError::NoSuchProperty {
                property: property.clone(),
                near: properties::suggestions(property),
            })?;
            let on = Arc::make_mut(&mut document.canvases[*canvas]);
            found.check(value, on).map_err(CommandError::BadValue)?;
            let (set, followed) = properties::apply(on, *canvas, graphics, found, value)?;
            record(&mut report, *canvas, set, followed);
        }
    }
    Ok(report)
}

/// Has the image files that come with a clip, a piece of a stencil's,
/// join a document's own, each under a number of its own there. Returns
/// the document's list of images as it then is, and what number each of
/// the clip's has in it: what [`structure::paste`] and its like are told.
fn with_images_of(
    document: &mut Document,
    clip: &Clip,
) -> (Vec<String>, std::collections::BTreeMap<i64, i64>) {
    let numbers = clip
        .image_files()
        .iter()
        .map(|(was, (extension, bytes))| (*was, document.add_image(extension, bytes.clone())))
        .collect();
    (document.images.clone(), numbers)
}

/// Adds to a report that graphics were created or removed.
fn note(report: &mut ChangeReport, canvas: usize, ids: &[i64], what: &'static str) {
    for &id in ids {
        report.changes.push(Change {
            canvas,
            graphic: Some(id),
            property: what,
            before: None,
            after: None,
        });
    }
}

/// Adds to a report what a command did to a layer or a canvas.
fn said(report: &mut ChangeReport, canvas: usize, did: Vec<Did>) {
    for (property, before, after) in did {
        report.changes.push(Change {
            canvas,
            graphic: None,
            property,
            before,
            after,
        });
    }
}

/// Adds to a report what a command did, and what followed from it. A line
/// that was itself moved is reported once, as moved.
fn record(report: &mut ChangeReport, canvas: usize, done: Vec<Effect>, followed: Vec<Effect>) {
    let direct: Vec<i64> = done
        .iter()
        .filter(|effect| effect.property == "position")
        .map(|effect| effect.graphic)
        .collect();
    let followed = followed
        .into_iter()
        .filter(|effect| !direct.contains(&effect.graphic));
    for effect in done.into_iter().chain(followed) {
        report.changes.push(Change {
            canvas,
            graphic: Some(effect.graphic),
            property: effect.property,
            before: Some(effect.before),
            after: Some(effect.after),
        });
    }
}

fn canvas_at(document: &Document, canvas: usize) -> Result<&Canvas, CommandError> {
    document
        .canvases
        .get(canvas)
        .map(|canvas| &**canvas)
        .ok_or(CommandError::NoSuchCanvas {
            canvas,
            count: document.canvases.len(),
        })
}

/// Sets one optional piece of text on a graphic, and records the change.
fn set_text(
    document: &mut Document,
    canvas: usize,
    id: i64,
    property: &'static str,
    value: &Option<String>,
    report: &mut ChangeReport,
    field: impl Fn(&mut diagrand_model::Graphic) -> &mut Option<String>,
) -> Result<(), CommandError> {
    let missing = CommandError::NoSuchGraphic {
        canvas,
        graphic: id,
    };
    // Look before touching anything, so that a command that changes nothing
    // copies nothing.
    let mut current = canvas_at(document, canvas)?
        .find(id)
        .ok_or(missing)?
        .clone();
    let before = field(&mut current).clone();
    if before != *value {
        Arc::make_mut(&mut document.canvases[canvas])
            .modify(id, |graphic| *field(graphic) = value.clone());
        report.changes.push(Change {
            canvas,
            graphic: Some(id),
            property,
            before,
            after: value.clone(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use diagrand_format::graffle::read_graffle_file;

    fn open(name: &str) -> (Document, diagrand_format::plist_io::Value) {
        let file = read_graffle_file(diagrand_corpus::repository_document(name)).unwrap();
        let loaded = Document::from_plist(&file.data).unwrap();
        (loaded.document, file.data)
    }

    fn first_graphic(document: &Document) -> i64 {
        document.canvases[0].graphics().next().unwrap().id
    }

    #[test]
    fn a_command_changes_the_document_and_reports_it() {
        let (document, _) = open("features/test.graffle");
        let id = first_graphic(&document);
        let mut session = Session::new(document);

        let report = session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: id,
                name: Some("outer".into()),
            })
            .unwrap();
        assert_eq!(
            report.changes,
            [Change {
                canvas: 0,
                graphic: Some(id),
                property: "name",
                before: None,
                after: Some("outer".into()),
            }]
        );
        let graphic = session.document().canvases[0].find(id).unwrap();
        assert_eq!(graphic.name.as_deref(), Some("outer"));
    }

    #[test]
    fn undo_restores_the_document_exactly() {
        let (document, original_plist) = open("features/test.graffle");
        let id = first_graphic(&document);
        let original = document.clone();
        let mut session = Session::new(document);

        let commands = [
            Command::RenameCanvas {
                canvas: 0,
                name: "Overview".into(),
            },
            Command::SetName {
                canvas: 0,
                graphic: id,
                name: Some("outer".into()),
            },
            Command::SetNotes {
                canvas: 0,
                graphic: id,
                notes: Some("{\\rtf1 remember}".into()),
            },
        ];
        let mut snapshots = vec![session.document().clone()];
        for command in &commands {
            assert_eq!(session.apply(command).unwrap().changes.len(), 1);
            snapshots.push(session.document().clone());
        }
        assert_ne!(**session.document(), original);

        // Back through every step, then forward again.
        for snapshot in snapshots.iter().rev().skip(1) {
            assert!(session.undo());
            assert_eq!(session.document(), snapshot);
        }
        assert!(!session.undo(), "nothing is left to undo");
        assert_eq!(**session.document(), original);
        assert_eq!(session.document().to_plist(), original_plist);

        for snapshot in snapshots.iter().skip(1) {
            assert!(session.redo());
            assert_eq!(session.document(), snapshot);
        }
        assert!(!session.redo());
    }

    #[test]
    fn an_edit_is_written_and_nothing_else_is() {
        let (document, original_plist) = open("features/test.graffle");
        let id = first_graphic(&document);
        let mut session = Session::new(document);
        session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: id,
                name: Some("outer".into()),
            })
            .unwrap();

        // Put the name into the original by hand; the two must then agree.
        let mut expected = original_plist;
        let sheet = expected.as_dictionary_mut().unwrap()["Sheets"]
            .as_array_mut()
            .unwrap()[0]
            .as_dictionary_mut()
            .unwrap();
        let graphic = sheet["GraphicsList"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .map(|graphic| graphic.as_dictionary_mut().unwrap())
            .find(|graphic| graphic["ID"].as_signed_integer() == Some(id))
            .unwrap();
        graphic.insert("Name".into(), "outer".into());
        assert_eq!(session.document().to_plist(), expected);
    }

    #[test]
    fn snapshots_share_what_did_not_change() {
        let (document, _) = open("features/test.graffle");
        let ids: Vec<i64> = document.canvases[0]
            .graphics()
            .map(|graphic| graphic.id)
            .collect();
        assert!(ids.len() >= 2);
        let mut session = Session::new(document);
        let before = session.document().clone();
        session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: ids[0],
                name: Some("outer".into()),
            })
            .unwrap();

        let after = session.document();
        let untouched = |document: &Document| {
            document.canvases[0]
                .graphics()
                .find(|graphic| graphic.id == ids[1])
                .unwrap()
                .clone()
        };
        assert!(Arc::ptr_eq(&untouched(&before), &untouched(after)));
    }

    #[test]
    fn a_command_that_changes_nothing_is_not_an_undo_step() {
        let (document, _) = open("features/test.graffle");
        let title = document.canvases[0].name.clone();
        let id = first_graphic(&document);
        let mut session = Session::new(document);

        let report = session
            .apply(&Command::RenameCanvas {
                canvas: 0,
                name: title,
            })
            .unwrap();
        assert!(report.changes.is_empty());
        let report = session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: id,
                name: None,
            })
            .unwrap();
        assert!(report.changes.is_empty());
        assert!(!session.can_undo());
    }

    #[test]
    fn a_new_command_discards_what_was_undone() {
        let (document, _) = open("features/test.graffle");
        let mut session = Session::new(document);
        let rename = |name: &str| Command::RenameCanvas {
            canvas: 0,
            name: name.into(),
        };
        session.apply(&rename("one")).unwrap();
        session.apply(&rename("two")).unwrap();
        assert!(session.undo());
        assert!(session.can_redo());

        session.apply(&rename("three")).unwrap();
        assert!(!session.can_redo());
        assert!(session.undo());
        assert_eq!(session.document().canvases[0].name, "one");
    }

    #[test]
    fn a_command_that_cannot_apply_leaves_the_document_alone() {
        let (document, _) = open("features/test.graffle");
        let mut session = Session::new(document);
        let before = session.document().clone();

        let error = session
            .apply(&Command::RenameCanvas {
                canvas: 4,
                name: "x".into(),
            })
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "there is no canvas 5; the document has 1"
        );

        let error = session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: 9999,
                name: None,
            })
            .unwrap_err();
        assert_eq!(error.to_string(), "there is no graphic #9999 on canvas 1");

        assert!(Arc::ptr_eq(&before, session.document()));
        assert!(!session.can_undo());
    }
}
