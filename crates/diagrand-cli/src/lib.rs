//! The `diagrand` command-line tool.
//!
//! The tool is a thin front end over the headless core. Its output is written
//! for a reader who cannot see the diagram, whether a person at a terminal or
//! a language model:
//!
//! - text first, compact, and the same every time for the same document;
//! - every object shown with the `#ID` and `@name` the next command needs;
//! - text taken from a document always inside quotes, as data.
//!
//! [`run`] is the whole program, so tests can call it without a process.

mod build;
mod check;
mod describe;
mod diff;
mod discover;
mod edit;
mod graph;
mod info;
mod new;
#[cfg(test)]
mod parity;
mod raw;
mod relations;
mod render;
mod select;
mod show;
mod sketch;
pub mod text;

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use diagrand_format::graffle::{GraffleFile, read_graffle_file};
use diagrand_model::{Canvas, Document, Loaded};

/// Read, inspect, draw and change OmniGraffle documents.
#[derive(Parser)]
#[command(name = "diagrand", version, about, max_term_width = 100)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Make a new, empty document with one canvas.
    ///
    /// The canvas grows to hold what is put on it unless --size gives it one. The document
    /// is a plain XML property list, which can be read and compared as text, unless --zipped
    /// asks for the packed form OmniGraffle itself writes. A file that exists is left alone.
    ///
    /// Example: diagrand new flow.graffle --title "Sign-up flow"
    New(Box<NewArgs>),
    /// Build a document from a graph written in DOT, and lay it out.
    ///
    /// Each node becomes a shape and each edge a line that stays attached, as add and
    /// connect would make them; then the whole is laid out as layout would. A node's name
    /// is its shape's @name. DOT is a short way to say what joins what:
    ///
    ///   digraph { node [shape=box]; start -> check; check -> done [label="yes"]; }
    ///
    /// Understood: label, shape, color, fillcolor, fontcolor, fontsize, penwidth, width and
    /// height, style (filled, rounded, dashed, dotted, bold), arrowhead, arrowtail and
    /// dir, and of the graph rankdir, ranksep, nodesep and label. Whatever else the graph
    /// says is listed as not used.
    ///
    /// Example: diagrand build flow.dot -o flow.graffle
    Build(Box<BuildArgs>),
    /// Summarise a document on one screen: format, canvases, object counts, fonts, problems.
    Info {
        /// A .graffle, .gstencil or .gtemplate file or package.
        file: PathBuf,
    },
    /// List the canvases, layers and objects of a document, with geometry, style and text.
    ///
    /// Objects are listed back to front, so a later line is drawn on top of an earlier one.
    /// Each line starts with the object's #ID and, if it has one, its @name.
    ///
    /// Given objects or selectors, it lists those of one canvas and nothing else: the way
    /// to see what a selector matches before using it. diagrand selectors says how.
    ///
    /// Example: diagrand describe FILE 'shape:Diamond' 'line[stroke.width>1]'
    Describe {
        file: PathBuf,
        /// List only these: #ID, @name or a selector; several can be joined with commas.
        #[arg(value_name = "OBJECT")]
        objects: Vec<String>,
        /// Describe one canvas, chosen by position (1 is the first) or by title.
        #[arg(long, value_name = "CANVAS")]
        canvas: Option<String>,
        /// List every object, however many there are.
        #[arg(long)]
        all: bool,
        /// Show at most this many characters of each text. 0 shows all of it.
        #[arg(long, value_name = "CHARS", default_value_t = text::DEFAULT_TEXT_LIMIT)]
        text_limit: usize,
    },
    /// Show a canvas as a graph: the shapes that lines connect, and the lines.
    ///
    /// A line runs from its tail (the source) to its head (the destination).
    Graph {
        file: PathBuf,
        /// The canvas, by position (1 is the first) or by title. The first if not given.
        #[arg(long, value_name = "CANVAS")]
        canvas: Option<String>,
        /// Write Graphviz DOT instead of text.
        #[arg(long)]
        dot: bool,
    },
    /// Show the property list underneath a document, or part of it.
    ///
    /// KEYPATH is keys and list positions joined by dots, such as
    /// Sheets.0.GraphicsList.2.Bounds. List positions count from 0.
    Raw {
        file: PathBuf,
        /// Where to start. The root if not given.
        keypath: Option<String>,
        /// How many levels to show below the starting point.
        #[arg(long, value_name = "LEVELS", default_value_t = 2)]
        depth: usize,
        /// Write the whole subtree as JSON.
        #[arg(long, conflicts_with = "depth")]
        json: bool,
    },
    /// Draw a canvas as a picture: PNG, SVG or PDF.
    ///
    /// A canvas of fixed size is drawn whole. Any other is drawn as far as its objects reach.
    /// The command says what it could not draw as the document asks.
    Render(Box<RenderArgs>),
    /// Move objects. Lines attached to them follow, and so do the labels on those lines.
    ///
    /// OBJECTS are named as #ID or @name, such as '#3' or @start; several can be given, or
    /// joined with commas ('#3,#4'). A group moves with everything in it. The document is
    /// written back in place unless -o names another file.
    Move {
        file: PathBuf,
        /// The objects to move: '#ID' or @name. Quote # in a shell.
        #[arg(required = true, value_name = "OBJECTS")]
        objects: Vec<String>,
        /// How far to move, as DX,DY in points. X grows to the right and Y downward.
        #[arg(
            long,
            value_name = "DX,DY",
            allow_hyphen_values = true,
            conflicts_with = "to"
        )]
        by: Option<String>,
        /// Where to move to, as X,Y: the top left corner of the box around the objects goes there.
        #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
        to: Option<String>,
        #[command(flatten)]
        write: WriteOptions,
    },
    /// Give shapes, groups or tables a new width, height or both.
    ///
    /// The top left corner stays where it is unless --centered is given. What is inside a
    /// group is scaled with it. Lines attached to what is resized follow.
    Resize {
        file: PathBuf,
        /// The objects to resize: '#ID' or @name. Quote # in a shell.
        #[arg(required = true, value_name = "OBJECTS")]
        objects: Vec<String>,
        /// The new width, in points.
        #[arg(long, value_name = "POINTS")]
        width: Option<f64>,
        /// The new height, in points.
        #[arg(long, value_name = "POINTS")]
        height: Option<f64>,
        /// Keep the middle where it is, instead of the top left corner.
        #[arg(long)]
        centered: bool,
        #[command(flatten)]
        write: WriteOptions,
    },
    /// Set properties of objects: fill, stroke, text and the rest, each as name=value.
    ///
    /// diagrand properties lists the properties. A matter of style set on a group is set on
    /// everything in it. Text is replaced whole, in the style of its first character.
    Set {
        file: PathBuf,
        /// The objects ('#ID' or @name) and the properties (name=value), in any order.
        #[arg(required = true, value_name = "OBJECTS and NAME=VALUE")]
        arguments: Vec<String>,
        #[command(flatten)]
        write: WriteOptions,
    },
    /// Add a shape, at a place or beside another object.
    ///
    /// The shape goes on the canvas's active layer, in front. Beside another object it is
    /// centred on that object and, unless --width or --height says otherwise, the same size.
    ///
    /// Example: diagrand add FILE shape Diamond --text "Valid?" --below @start --name check
    Add(Box<AddArgs>),
    /// Draw a line from one object to another, attached at both ends.
    ///
    /// The line has an arrowhead at TO. It follows the objects when they move. Properties
    /// of the line can be set in the same breath, as name=value: line.type=orthogonal.
    ///
    /// With --via, the line passes through a point on its way, or several in turn: the way
    /// to draw a line back to a shape that already has one coming from it, so that the two
    /// do not lie on one another.
    ///
    /// Example: diagrand connect FILE @check @enter --label no --via 300,190
    Connect {
        file: PathBuf,
        /// The object the line starts from: '#ID' or @name.
        from: String,
        /// The object it points to.
        to: String,
        /// Properties to set on the line, as name=value.
        #[arg(value_name = "NAME=VALUE")]
        settings: Vec<String>,
        /// Text for a label at the middle of the line.
        #[arg(long)]
        label: Option<String>,
        /// A point for the line to pass through, as X,Y; more than once for several.
        #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
        via: Vec<String>,
        /// Start at this magnet of FROM, counting from 1 (diagrand show lists an
        /// object's magnets). Without it the line starts at the magnet nearest, or at
        /// the outline.
        #[arg(long, value_name = "N")]
        from_magnet: Option<i64>,
        /// End at this magnet of TO, counting from 1.
        #[arg(long, value_name = "N")]
        to_magnet: Option<i64>,
        /// Draw the line as another is drawn: its stroke, arrowheads, kind of line and
        /// shadow. Settings given as name=value are made after, and win.
        #[arg(long, value_name = "OBJECT")]
        like: Option<String>,
        /// Draw the line in a style of a brand, by its name (diagrand brands NAME lists
        /// them). Settings given as name=value are made after, and win.
        #[arg(long, value_name = "STYLE")]
        style: Option<String>,
        /// The brand --style is of: one that comes with diagrand, one of yours, or a
        /// file. If not given, the brand the document was made in, or else Light.
        #[arg(long, value_name = "BRAND", requires = "style")]
        brand: Option<String>,
        #[command(flatten)]
        write: WriteOptions,
    },
    /// Style some of an object's words, keeping the styles of the rest.
    ///
    /// With --words, every place the object's text has those words; without, all of it.
    /// What to do is said in words: bold, italic, underline, and no-bold, no-italic,
    /// no-underline to take them off; font=NAME, size=POINTS, color=#RRGGBB; and
    /// align=left, center, right or justify for the paragraphs the words are in.
    ///
    /// Example: diagrand style FILE '#3' --words Save bold color=#C00000
    Style(Box<StyleArgs>),
    /// Bend a line: give it points to pass through, or take them away.
    ///
    /// The points are passed through in the order given, from the line's tail, and take
    /// the place of any it had. Its ends stay on what they are attached to, and its labels
    /// follow. --straight takes every point away, so that it runs from end to end.
    ///
    /// Example: diagrand bend FILE '#9' --via 300,190
    Bend(Box<BendArgs>),
    /// Fill shapes with a picture, or take theirs away.
    ///
    /// The picture is a PNG, JPEG, TIFF or PDF file (a PDF's first page), added to the
    /// document; a flat document that gains one is written zipped. How it fills each shape
    /// is the shape's own: image.sizing (stretched, tiled, natural), image.scale and
    /// image.opacity, set with set.
    ///
    /// Example: diagrand image FILE @logo --picture logo.png
    Image(Box<ImageArgs>),
    /// Reverse lines: each runs the other way, so that its arrowheads point back.
    ///
    /// What its ends are on is swapped, and its points run the other way; its arrowheads
    /// stay with its head and tail. Its labels stay near where they are.
    ///
    /// Example: diagrand reverse FILE '#9'
    Reverse(Box<ReverseArgs>),
    /// Turn objects over, left to right or top to bottom.
    ///
    /// A shape is turned over where it is, its words reading as before. A group is turned
    /// over as a whole: each thing in it is turned over and put where its mirror image is,
    /// so that what was at the top is at the bottom. Lines attached follow.
    ///
    /// Example: diagrand flip FILE '#12' --vertically
    Flip(Box<FlipArgs>),
    /// Lay a diagram out by its lines: what each line runs from above what it runs to.
    ///
    /// Shapes are put in ranks, in the order that crosses fewest lines, the whole keeping
    /// its top left corner. Lines stay attached and follow. A line between two shapes that
    /// are laid out is made straight, or bent where it would otherwise run through a shape
    /// or lie on another line. Name objects to lay out only those; a group is one thing.
    ///
    /// Example: diagrand layout FILE --direction right
    Layout(Box<LayoutArgs>),
    /// Delete objects, the lines attached to them, and the labels of deleted lines.
    ///
    /// With --keep-lines, a line that was attached to a deleted object stays, let go at that
    /// end.
    Delete {
        file: PathBuf,
        /// The objects to delete: '#ID' or @name. Quote # in a shell.
        #[arg(required = true, value_name = "OBJECTS")]
        objects: Vec<String>,
        /// Leave the lines that were attached to them, let go at that end.
        #[arg(long)]
        keep_lines: bool,
        #[command(flatten)]
        write: WriteOptions,
    },
    /// Run a script of editing commands on a document, as one change and one write.
    ///
    /// Each line of SCRIPT is a command without its file: add, connect, delete, move, resize
    /// or set, as on the command line. Blank lines and lines beginning with # are skipped.
    /// Words are split as a shell splits them; inside double quotes \n is a new line.
    /// If any line cannot be carried out, nothing is written.
    Apply {
        file: PathBuf,
        /// The script: a file, or - to read it from standard input.
        script: PathBuf,
        #[command(flatten)]
        write: WriteOptions,
    },
    /// Line objects up with the first one named, which stays where it is; with --with-canvas,
    /// each with the canvas; or with --grid, put each on the canvas's grid.
    ///
    /// Example: diagrand align FILE @start @check @save --center
    Align(Box<AlignArgs>),
    /// Space objects evenly in a row or a column.
    ///
    /// With no --gap, the two at the ends stay and the others are spaced between them. With
    /// one, the first (leftmost or topmost) stays and each of the others goes that far beyond
    /// the one before.
    Distribute(Box<DistributeArgs>),
    /// Make objects as wide, or as tall, or both, as the largest of them.
    ///
    /// Each keeps its middle where it was. Lines are passed over: they follow what they
    /// are attached to.
    ///
    /// Example: diagrand same-size FILE @start @check @save --width
    SameSize(Box<SameSizeArgs>),
    /// Send objects to the front or the back, or one step either way.
    ///
    /// Among the others on their layer, or in their group. The labels of a line go with it.
    Order(Box<OrderArgs>),
    /// Put objects in a group, which then moves and is copied as one.
    Group(Box<GroupArgs>),
    /// Take groups apart, leaving what was in them where it was.
    Ungroup(Box<UngroupArgs>),
    /// Copy objects. Each copy goes in front, a little down and to the right.
    ///
    /// The labels of a copied line are copied with it. A copied line stays attached to what
    /// the original is attached to, unless that is copied too. Copies have no names.
    Duplicate(Box<DuplicateArgs>),
    /// Add, delete, rename, show, hide, lock or reorder the layers of a canvas.
    ///
    /// A layer is named by its number, 1 being the one in front, or by its name, as
    /// diagrand describe lists them. A new layer goes in front and is the one new objects
    /// are put on; activate makes another layer that. Deleting a layer deletes what is on it.
    ///
    /// Example: diagrand layer FILE add Notes
    Layer(Box<LayerArgs>),
    /// Move objects to another layer of their canvas, in front of what is on it; or to
    /// another place among what is on a layer; or to another canvas.
    ///
    /// The labels of a line go with it. What is inside a group goes where its group goes.
    /// --in-front-of puts them just in front of an object on the layer, and --back behind
    /// everything on it. --to-canvas moves them to another canvas, onto its layer in hand,
    /// as cutting and pasting would: lines attached to what stays are taken away, and what is
    /// made there has new IDs.
    ///
    /// Example: diagrand relayer FILE @note --to Notes
    Relayer(Box<RelayerArgs>),
    /// Add, delete, rename or size the canvases of a document, and set their grids.
    ///
    /// A canvas is named by its position, 1 being the first, or by its title. A new canvas
    /// goes after the others, with one layer and nothing on it; --like gives it the size and
    /// grid of another. Deleting a canvas deletes everything on it. A canvas is given a page
    /// of a set size, or made as large as what is on it (fit), or given no edges (infinite).
    /// Its grid has a spacing, and things may snap to it, and it may show.
    ///
    /// Example: diagrand canvas FILE add Appendix --like 1
    ///
    /// Example: diagrand canvas FILE size 1 1000 760
    ///
    /// Example: diagrand canvas FILE grid 1 10 snap show
    ///
    /// Example: diagrand canvas FILE guides 1 --upright 100,400 --level 50
    Canvas(Box<CanvasArgs>),
    /// Put an end of a line on an object, attached to it, or at a place, attached to nothing.
    ///
    /// The end goes on the object's magnet if --magnet says which (1 is the first), and
    /// otherwise is aimed at its middle. Its labels follow the line.
    ///
    /// Example: diagrand end FILE '#7' --head --on @check
    ///
    /// Example: diagrand end FILE '#7' --tail --at 40,60
    End(Box<EndArgs>),
    /// Say what brand a document was made in, or something of the document: its Document
    /// Data, which `info` shows.
    ///
    /// A brand is one that comes with diagrand (Light, Dark), one of yours, or none. Document
    /// Data is subject, copyright, version, description, comments, and the lists authors,
    /// organizations, languages, keywords and projects, whose items are parted at commas;
    /// "" takes it away.
    ///
    /// Example: diagrand document FILE brand Dark
    ///
    /// Example: diagrand document FILE data authors "Ada Lovelace, Charles Babbage"
    Document(Box<DocumentArgs>),
    /// Look a document over for what a person would see as a mistake.
    ///
    /// Shapes that overlap, a line through a shape it is not attached to, a line that stops
    /// short of a shape, things nearly but not quite lined up, things off the canvas. Where
    /// one command would put a finding right, the command is given.
    Check(Box<CheckArgs>),
    /// Say where objects are among the others: what is beside each, how far, whether they
    /// are lined up, what each is joined to and what it is inside.
    ///
    /// Example: diagrand relations FILE @check
    Relations {
        file: PathBuf,
        /// The objects, as #ID or @name; several can be joined with commas.
        #[arg(required = true, value_name = "OBJECT")]
        objects: Vec<String>,
        /// The canvas, by position (1 is the first) or by title. The first if not given.
        #[arg(long, value_name = "CANVAS")]
        canvas: Option<String>,
        /// Show every object on each side, not only the nearest.
        #[arg(long)]
        all: bool,
    },
    /// Say everything about objects: where each is, and every property it has.
    ///
    /// Each property is given as diagrand set would take it, and text is given whole. A
    /// shape's magnets are listed with where they are, a line's points, a group's members.
    ///
    /// Example: diagrand show FILE @check
    Show {
        file: PathBuf,
        /// The objects, as #ID or @name; several can be joined with commas.
        #[arg(required = true, value_name = "OBJECT")]
        objects: Vec<String>,
        /// The canvas, by position (1 is the first) or by title. The first if not given.
        #[arg(long, value_name = "CANVAS")]
        canvas: Option<String>,
    },
    /// Sort the objects of a canvas by how they are drawn: which are alike, which stand out.
    ///
    /// Shapes, lines and the labels of lines are sorted apart. A style is what shows: a
    /// fill's color where there is a fill, a font where there are words. A style used by
    /// one object among many alike is often a slip.
    ///
    /// Example: diagrand styles FILE
    Styles {
        file: PathBuf,
        /// The canvas, by position (1 is the first) or by title. The first if not given.
        #[arg(long, value_name = "CANVAS")]
        canvas: Option<String>,
        /// Name every object of each style, however many.
        #[arg(long)]
        all: bool,
    },
    /// Say what differs between two versions of a document: what was added, removed,
    /// moved, restyled, joined to something else.
    ///
    /// Objects are matched by their IDs, so this is for a document and a copy of it that
    /// was changed, not for two documents that only look alike.
    ///
    /// Example: diagrand diff before.graffle after.graffle
    Diff {
        /// The document as it was.
        first: PathBuf,
        /// The document as it is now.
        second: PathBuf,
        /// List every difference, however many.
        #[arg(long)]
        all: bool,
    },
    /// Say what is at a point of a canvas, the frontmost first.
    ///
    /// A shape is found by its outline, not its box, and a line by its route. Read a point
    /// off a sketch or a picture and ask what is there.
    ///
    /// Example: diagrand at FILE 140,220
    At {
        file: PathBuf,
        /// The point, as X,Y in points.
        #[arg(value_name = "X,Y", allow_hyphen_values = true)]
        point: String,
        /// The canvas, by position (1 is the first) or by title. The first if not given.
        #[arg(long, value_name = "CANVAS")]
        canvas: Option<String>,
        /// How near a miss still counts, in points.
        #[arg(long, value_name = "POINTS", default_value_t = 3.0)]
        reach: f64,
    },
    /// Draw a canvas roughly, in characters: enough to see the arrangement without a picture.
    ///
    /// Each shape is a box with its #ID in its top edge and its text inside, each line a run
    /// of strokes with its arrowhead. The numbers round the edge are canvas coordinates.
    Sketch {
        file: PathBuf,
        /// The canvas, by position (1 is the first) or by title. The first if not given.
        #[arg(long, value_name = "CANVAS")]
        canvas: Option<String>,
        /// How many columns wide to draw it.
        #[arg(long, value_name = "COLUMNS", default_value_t = 100)]
        cols: usize,
    },
    /// List the properties that set takes, or say more about one.
    Properties {
        /// One property, such as fill.color.
        name: Option<String>,
    },
    /// List the names of the built-in shapes.
    Shapes,
    /// Say how objects are named and selected, wherever a command takes OBJECTS.
    Selectors,
    /// List the brands that come with diagrand, or what is in one, or in a brand in a file.
    ///
    /// A brand is how an organization's diagrams look: a few colors chosen to go together,
    /// its fonts, and named styles, each a set of properties as `set` takes them. Keeping to
    /// one makes a diagram look of a piece. Light is white canvases, pale colors, dark gray
    /// borders and lines and black words; Dark is black canvases, strong colors, dark gray
    /// shapes with thin white borders and bold white words, and light yellow lines. A file is TOML (.toml),
    /// which is what the window keeps a brand in; a GIMP palette (.gpl) is read as a brand
    /// of colors alone.
    ///
    /// Example: diagrand brands Light
    Brands {
        /// One of the brands that come with diagrand, one of yours by its name, or a .toml
        /// or .gpl file.
        #[arg(value_name = "NAME or FILE")]
        which: Option<String>,
        /// Make a brand from a document instead, and print it as TOML: its background,
        /// the colors and fonts it uses, and a style for each way its shapes, words and
        /// lines are drawn, named "Shape 1", "Line 1" and so on, to prune and rename. Save
        /// it in ~/.config/diagrand/brands to have the window offer it.
        #[arg(long, value_name = "DOCUMENT", conflicts_with = "which")]
        from: Option<PathBuf>,
        /// With --from, the canvas whose background and styles are taken (the first if
        /// not given).
        #[arg(long, value_name = "CANVAS", requires = "from")]
        canvas: Option<String>,
    },
    /// List the names of the arrowheads.
    Arrows,
    /// List the stencils there are, or the pieces of one, or search them all.
    ///
    /// A stencil is a document whose objects are pieces to put on a canvas: each canvas of
    /// it is a section, and each object at the top of a canvas, a group counting as one, is
    /// a piece, called by its name. Shapes, Flowchart, UML and Network come with diagrand.
    /// Your own are .gstencil files in the stencils folder this command names, a folder
    /// inside it being a category; a stencil is edited as any document is.
    ///
    /// Example: diagrand stencils Flowchart
    Stencils {
        /// A stencil by its name, or with its category before it (Diagrand/Shapes), or a
        /// .gstencil file.
        #[arg(value_name = "NAME or FILE")]
        which: Option<String>,
        /// List the pieces, in every stencil, whose name or note holds all of these words.
        #[arg(long, value_name = "WORDS", conflicts_with = "which")]
        search: Option<String>,
        /// Write a copy of the stencil named to this file, to be edited as a document.
        #[arg(long, value_name = "FILE", requires = "which")]
        copy_to: Option<PathBuf>,
        /// Look for your own stencils in this folder, not the usual one.
        #[arg(long, value_name = "FOLDER")]
        folder: Option<PathBuf>,
    },
    /// Put a piece of a stencil on a canvas: a copy, which keeps nothing of the stencil.
    ///
    /// The copy has the piece's size and style, new IDs and no name unless --name gives
    /// one. diagrand stencils lists the stencils, and diagrand stencils NAME its pieces.
    ///
    /// Example: diagrand place FILE Flowchart Decision --at 200,120 --name check
    Place(Box<PlaceArgs>),
    /// Put a piece of a stencil in the place of an object: a shape, a group or a table.
    ///
    /// The new object has the piece's outline, style and proportions, and takes up as much
    /// room as the old one did (the same width times height), about the old one's middle; a
    /// shape is made larger, in proportion, only if its words would not fit. It keeps the old
    /// one's ID and name, so the lines joined to it stay joined and it is found as before; its
    /// place among the others; and, where both are shapes, its words and its picture. Several
    /// objects each have a copy of the piece put in their place.
    ///
    /// Example: diagrand replace FILE @check --with Flowchart Decision
    Replace(Box<ReplaceArgs>),
    /// Have two objects exchange places, the middle of each going where the other's was.
    ///
    /// Each takes over the lines that were joined to the other, so every line runs where it
    /// ran: in a flow, the two steps change places in the order. An end keeps its magnet
    /// where the object it now joins has one of that number. Neither may be a line or a
    /// line's label, nor one inside the other.
    ///
    /// Example: diagrand swap FILE @first @second
    Swap(Box<SwapArgs>),
    /// Put a piece of a stencil into a line, which becomes two lines joined to the piece.
    ///
    /// The line then ends on the piece, and a copy of it, with a new ID and no name, runs on
    /// from the piece to what the line ended on: both have the line's stroke and arrowheads.
    /// The piece's middle goes at the middle of the line, or where --at says. The ends that
    /// were there keep their magnets; a point the line passed through that is now under the
    /// piece is taken out; a label stays with the half it is on, as far along that half as
    /// it was along the line.
    ///
    /// Example: diagrand insert FILE '#12' --with Flowchart Decision --name check
    Insert(Box<InsertArgs>),
}

/// What `insert` is told.
#[derive(clap::Args)]
struct InsertArgs {
    file: PathBuf,
    /// The line, by its #ID or its @name.
    #[arg(value_name = "LINE")]
    line: String,
    /// The stencil, by its name or as a .gstencil file, and the piece, by its name in it.
    #[arg(long, num_args = 2, required = true, value_names = ["STENCIL", "PIECE"])]
    with: Vec<String>,
    /// Where the piece's middle goes, as X,Y in points: without it, the middle of the line.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    at: Option<String>,
    /// A name for the piece, to find it by afterwards.
    #[arg(long, value_name = "NAME")]
    name: Option<String>,
    /// Look for your own stencils in this folder, not the usual one.
    #[arg(long, value_name = "FOLDER")]
    folder: Option<PathBuf>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `replace` is told.
#[derive(clap::Args)]
struct ReplaceArgs {
    file: PathBuf,
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    /// The stencil, by its name or as a .gstencil file, and the piece, by its name in it.
    #[arg(long, num_args = 2, required = true, value_names = ["STENCIL", "PIECE"])]
    with: Vec<String>,
    /// Keep the size the piece has in its stencil, its middle where the old object's was.
    #[arg(long)]
    own_size: bool,
    /// Look for your own stencils in this folder, not the usual one.
    #[arg(long, value_name = "FOLDER")]
    folder: Option<PathBuf>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `swap` is told.
#[derive(clap::Args)]
struct SwapArgs {
    file: PathBuf,
    /// One object.
    #[arg(value_name = "FIRST")]
    first: String,
    /// The other.
    #[arg(value_name = "SECOND")]
    second: String,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `place` is told.
#[derive(clap::Args)]
struct PlaceArgs {
    file: PathBuf,
    /// The stencil: its name, or a .gstencil file.
    #[arg(value_name = "STENCIL")]
    stencil: String,
    /// The piece, by its name in the stencil.
    #[arg(value_name = "PIECE")]
    piece: String,
    /// Where its top left corner goes, as X,Y in points.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    at: String,
    /// Put its middle at X,Y instead of its top left corner.
    #[arg(long)]
    centered: bool,
    /// A name for the copy, to find it by afterwards.
    #[arg(long, value_name = "NAME")]
    name: Option<String>,
    /// Look for your own stencils in this folder, not the usual one.
    #[arg(long, value_name = "FOLDER")]
    folder: Option<PathBuf>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `new` is told.
#[derive(clap::Args)]
struct NewArgs {
    /// Where to write the document. Its name should end in .graffle.
    file: PathBuf,
    /// The title of its canvas.
    #[arg(long, value_name = "TITLE", default_value = "Canvas 1")]
    title: String,
    /// A fixed size for the canvas, as WIDTHxHEIGHT in points, such as 800x600.
    #[arg(long, value_name = "WxH")]
    size: Option<String>,
    /// Write a zip archive around a binary property list, as OmniGraffle does.
    #[arg(long)]
    zipped: bool,
    /// Write over a file that is already there.
    #[arg(long)]
    force: bool,
}

/// What `render` is told.
#[derive(clap::Args)]
struct RenderArgs {
    file: PathBuf,
    /// Where to write the picture. A name ending in .png, .svg or .pdf also chooses the format.
    #[arg(short, long, value_name = "OUT")]
    output: PathBuf,
    /// The canvas, by position (1 is the first) or by title. The first if not given.
    #[arg(long, value_name = "CANVAS")]
    canvas: Option<String>,
    /// The kind of picture, when the name of OUT does not say.
    #[arg(long, value_enum)]
    format: Option<render::Format>,
    /// Pixels to the point, for PNG. 2 is twice as sharp.
    #[arg(long, value_name = "FACTOR", default_value_t = 1.0)]
    scale: f64,
    /// Leave the canvas's background out, so the picture is see-through where nothing is drawn.
    #[arg(long)]
    transparent: bool,
    /// Draw layers that are switched off as well.
    #[arg(long)]
    hidden_layers: bool,
    /// Leave out layers marked as not to be printed.
    #[arg(long)]
    printing_only: bool,
}

/// What `check` is told.
#[derive(clap::Args)]
struct CheckArgs {
    /// The document. Not needed with --list.
    #[arg(required_unless_present = "list")]
    file: Option<PathBuf>,
    /// Check one canvas, by position (1 is the first) or by title. All of them if not given.
    #[arg(long, value_name = "CANVAS")]
    canvas: Option<String>,
    /// Leave a check out, by name. May be given more than once.
    #[arg(long, value_name = "NAME")]
    disable: Vec<String>,
    /// Exit with status 1 if there is any warning.
    #[arg(long)]
    strict: bool,
    /// List the checks and what each looks for.
    #[arg(long)]
    list: bool,
}

/// What `align` is told.
#[derive(clap::Args)]
struct AlignArgs {
    file: PathBuf,
    /// The objects: the first stays, and the others line up with it.
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    #[command(flatten)]
    along: AlongArgs,
    /// Line each up with the canvas instead, which must have a set size: its left edge
    /// with the canvas's left, its middle with the canvas's middle.
    #[arg(long, conflicts_with = "grid")]
    with_canvas: bool,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `distribute` is told.
#[derive(clap::Args)]
struct DistributeArgs {
    file: PathBuf,
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    #[command(flatten)]
    axis: AxisArgs,
    /// The clear space to leave between each and the next, in points.
    #[arg(long, value_name = "POINTS", allow_hyphen_values = true)]
    gap: Option<f64>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `same-size` is told.
#[derive(clap::Args)]
struct SameSizeArgs {
    file: PathBuf,
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    #[command(flatten)]
    ways: SizeWays,
    #[command(flatten)]
    write: WriteOptions,
}

/// Which way `same-size` makes objects alike: one or both.
#[derive(clap::Args)]
#[group(required = true, multiple = true)]
struct SizeWays {
    /// Make them as wide as the widest.
    #[arg(long)]
    width: bool,
    /// Make them as tall as the tallest.
    #[arg(long)]
    height: bool,
}

/// What `order` is told.
#[derive(clap::Args)]
struct OrderArgs {
    file: PathBuf,
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    #[command(flatten)]
    depth: DepthArgs,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `group` is told.
#[derive(clap::Args)]
struct GroupArgs {
    file: PathBuf,
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    /// A name to find the group by afterwards, as @NAME.
    #[arg(long, conflicts_with = "into")]
    name: Option<String>,
    /// Put them into this group, which is there already, in front of what is in it:
    /// '#ID' or @name.
    #[arg(long, value_name = "GROUP")]
    into: Option<String>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `ungroup` is told.
#[derive(clap::Args)]
struct UngroupArgs {
    file: PathBuf,
    #[arg(required = true, value_name = "GROUPS")]
    objects: Vec<String>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What can be done to a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum LayerAction {
    Add,
    Delete,
    Rename,
    Show,
    Hide,
    Lock,
    Unlock,
    /// Have the layer left in when the canvas is printed or exported.
    Print,
    /// Have it left out then, though it shows on the screen.
    NoPrint,
    Activate,
    Move,
}

/// What `layer` is told.
#[derive(clap::Args)]
struct LayerArgs {
    file: PathBuf,
    /// What to do: add, delete, rename, show, hide, lock, unlock, print, no-print,
    /// activate or move.
    action: LayerAction,
    /// The layer, by number (1 is in front) or by name; for rename, the new name after
    /// it; for add, the new layer's name, if it is to have one.
    #[arg(value_name = "LAYER")]
    words: Vec<String>,
    /// For move: the place to put the layer, 1 being in front.
    #[arg(long, value_name = "PLACE")]
    to: Option<usize>,
    /// For move: in front of every other layer.
    #[arg(long)]
    front: bool,
    /// For move: behind every other layer.
    #[arg(long)]
    back: bool,
    /// For move: to another canvas, by position (1 is the first) or by title, in front
    /// of its layers, with what is on it.
    #[arg(long, value_name = "CANVAS")]
    to_canvas: Option<String>,
    /// With --to-canvas: copy it there, and leave it here as well.
    #[arg(long, requires = "to_canvas")]
    copy: bool,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `build` is told.
#[derive(clap::Args)]
struct BuildArgs {
    /// The graph, in DOT; or - to read it from standard input.
    #[arg(value_name = "GRAPH")]
    input: PathBuf,
    /// The document to make.
    #[arg(short, long, value_name = "FILE")]
    output: PathBuf,
    /// The title of its canvas. The graph's own name, if not given.
    #[arg(long)]
    title: Option<String>,
    /// Which way lines are to run. The graph's rankdir, or down, if not given.
    #[arg(long, value_enum)]
    direction: Option<Way>,
    /// Write over the document if it is there already.
    #[arg(long)]
    force: bool,
    /// Say what would be made, and write nothing.
    #[arg(long)]
    dry_run: bool,
}

/// Which way a layout runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Way {
    Down,
    Up,
    Right,
    Left,
}

/// What `layout` is told.
#[derive(clap::Args)]
struct LayoutArgs {
    file: PathBuf,
    /// Lay out only these: '#ID', @name or a selector. Everything, if none are given.
    #[arg(value_name = "OBJECTS")]
    objects: Vec<String>,
    /// Which way lines are to run, from what they leave to what they reach.
    #[arg(long, value_enum, default_value_t = Way::Down)]
    direction: Way,
    /// The clear space between one rank and the next, in points.
    #[arg(
        long,
        value_name = "POINTS",
        default_value_t = 60.0,
        allow_negative_numbers = true
    )]
    rank_gap: f64,
    /// The clear space between neighbours in a rank, in points.
    #[arg(
        long,
        value_name = "POINTS",
        default_value_t = 40.0,
        allow_negative_numbers = true
    )]
    gap: f64,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `style` is told.
#[derive(clap::Args)]
struct StyleArgs {
    file: PathBuf,
    /// The object whose words are styled: '#ID' or @name. Quote # in a shell.
    #[arg(value_name = "OBJECT")]
    object: String,
    /// What to do to them: bold, italic, underline, no-bold, no-italic, no-underline,
    /// font=NAME, size=POINTS, color=#RRGGBB, align=left|center|right|justify.
    #[arg(value_name = "STYLE", required = true)]
    styles: Vec<String>,
    /// The words to style, wherever the text has them; all of it if not given.
    #[arg(long)]
    words: Option<String>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `bend` is told.
#[derive(clap::Args)]
struct BendArgs {
    file: PathBuf,
    /// The line: '#ID' or @name. Quote # in a shell.
    #[arg(value_name = "LINE")]
    line: String,
    /// A point for the line to pass through, as X,Y; more than once for several.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    via: Vec<String>,
    /// Take away every point the line passes through.
    #[arg(long)]
    straight: bool,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `reverse` is told.
#[derive(clap::Args)]
struct ReverseArgs {
    file: PathBuf,
    /// The lines: '#ID', @name or a selector. Quote # in a shell.
    #[arg(required = true, value_name = "LINES")]
    lines: Vec<String>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `flip` is told.
#[derive(clap::Args)]
struct FlipArgs {
    file: PathBuf,
    /// The objects: '#ID', @name or a selector. Quote # in a shell.
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    #[command(flatten)]
    way: FlipWay,
    #[command(flatten)]
    write: WriteOptions,
}

/// Which way `flip` turns things over: one of these.
#[derive(clap::Args)]
#[group(required = true, multiple = false)]
struct FlipWay {
    /// Left to right, about an upright line through the middle.
    #[arg(long)]
    horizontally: bool,
    /// Top to bottom, about a level line through the middle.
    #[arg(long)]
    vertically: bool,
}

/// What `image` is told.
#[derive(clap::Args)]
struct ImageArgs {
    file: PathBuf,
    /// The shapes: '#ID', @name or a selector. Quote # in a shell.
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    /// The picture to fill them with: a PNG, JPEG, TIFF or PDF file.
    #[arg(long, value_name = "PICTURE")]
    picture: Option<PathBuf>,
    /// Take their pictures away.
    #[arg(long)]
    remove: bool,
    /// Make each the size its picture has of itself, about its middle, as same-size does.
    #[arg(long, conflicts_with_all = ["picture", "remove"])]
    natural_size: bool,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `relayer` is told.
#[derive(clap::Args)]
struct RelayerArgs {
    file: PathBuf,
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    /// The layer to move them to, by number (1 is in front) or by name.
    #[arg(long, value_name = "LAYER", required_unless_present = "to_canvas")]
    to: Option<String>,
    /// Just in front of this object on that layer.
    #[arg(long, value_name = "OBJECT", requires = "to", conflicts_with = "back")]
    in_front_of: Option<String>,
    /// Behind everything on that layer.
    #[arg(long, requires = "to")]
    back: bool,
    /// The canvas to move them to, by position (1 is the first) or by title.
    #[arg(long, value_name = "CANVAS", conflicts_with = "to")]
    to_canvas: Option<String>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `end` is told.
#[derive(clap::Args)]
struct EndArgs {
    file: PathBuf,
    /// The line: '#ID' or @name. Quote # in a shell.
    #[arg(value_name = "LINE")]
    line: String,
    #[command(flatten)]
    which: EndWhich,
    /// The object to attach the end to: '#ID' or @name.
    #[arg(long, value_name = "OBJECT", conflicts_with = "at")]
    on: Option<String>,
    /// With --on: the object's magnet it goes on, 1 being the first.
    #[arg(long, value_name = "N", requires = "on")]
    magnet: Option<i64>,
    /// The place to put the end, as X,Y, attached to nothing.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    at: Option<String>,
    #[command(flatten)]
    write: WriteOptions,
}

/// Which end of a line `end` puts somewhere: one of these.
#[derive(clap::Args)]
#[group(required = true, multiple = false)]
struct EndWhich {
    /// The end its arrowhead is at.
    #[arg(long)]
    head: bool,
    /// The end it starts from.
    #[arg(long)]
    tail: bool,
}

/// What can be said of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum DocumentAction {
    Brand,
    Data,
}

/// What `document` is told.
#[derive(clap::Args)]
struct DocumentArgs {
    file: PathBuf,
    /// What to say: brand or data.
    action: DocumentAction,
    /// For brand, its name, or none. For data, the field (subject, copyright, version,
    /// description, comments, authors, organizations, languages, keywords, projects) and
    /// then what it says, in one argument.
    #[arg(value_name = "WORDS")]
    words: Vec<String>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What can be done to a canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum CanvasAction {
    Add,
    Delete,
    Rename,
    Size,
    Grid,
    Move,
    Scale,
    Note,
    Background,
    Guides,
}

/// How a canvas's background picture is fitted to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Fit {
    /// Stretched over the whole canvas.
    Stretch,
    /// At its own size, repeated to cover the canvas.
    Tile,
    /// At its own size, once, in the middle.
    Natural,
}

/// What `canvas` is told.
#[derive(clap::Args)]
struct CanvasArgs {
    file: PathBuf,
    /// What to do: add, delete, rename, size, grid, move, scale, note, background or guides.
    action: CanvasAction,
    /// The canvas, by position (1 is the first) or by title; for rename, the new title
    /// after it; for add, the new canvas's title, if it is to have one. For size, after it
    /// the width and height in points, or fit (as large as what is on it) or infinite (no
    /// edges). For grid, after it any of: the spacing in points, snap or no-snap, show or
    /// hide. For move, after it the position it is to have. For scale, after it what its
    /// rulers are to say, as "1 in = 1 ft" or "1 cm = 1 cm" (its units and scale). For
    /// note, after it the note kept with it, words drawn nowhere; "" takes it away. For
    /// background, after it a color as #RRGGBB, or brand for the background of the brand
    /// the document was made in; or nothing, with --picture, --no-picture or --fit.
    #[arg(value_name = "CANVAS")]
    words: Vec<String>,
    /// For add: a canvas whose size and grid the new one is to have.
    #[arg(long, value_name = "CANVAS")]
    like: Option<String>,
    /// For background: a picture behind everything on the canvas, a PNG, JPEG, TIFF or PDF
    /// file.
    #[arg(long, value_name = "PICTURE")]
    picture: Option<PathBuf>,
    /// For background: take the canvas's picture away.
    #[arg(long, conflicts_with = "picture")]
    no_picture: bool,
    /// For background: how its picture is fitted to the canvas.
    #[arg(long, value_enum)]
    fit: Option<Fit>,
    /// For guides: where the upright ruler guides are, across, as X,X,...; "" for none.
    /// Those not given stay as they are.
    #[arg(long, value_name = "X,...", allow_hyphen_values = true)]
    upright: Option<String>,
    /// For guides: where the level ones are, down, as Y,Y,...; "" for none.
    #[arg(long, value_name = "Y,...", allow_hyphen_values = true)]
    level: Option<String>,
    #[command(flatten)]
    write: WriteOptions,
}

/// What `duplicate` is told.
#[derive(clap::Args)]
struct DuplicateArgs {
    file: PathBuf,
    #[arg(required = true, value_name = "OBJECTS")]
    objects: Vec<String>,
    /// How far from the original to put each copy, as DX,DY in points.
    #[arg(
        long,
        value_name = "DX,DY",
        allow_hyphen_values = true,
        default_value = "20,20"
    )]
    by: String,
    #[command(flatten)]
    write: WriteOptions,
}

/// What of objects `align` lines up: one of these.
#[derive(clap::Args)]
#[group(required = true, multiple = false)]
struct AlongArgs {
    /// Line up their left edges.
    #[arg(long)]
    left: bool,
    /// Line up their middles, one above another.
    #[arg(long)]
    center: bool,
    /// Line up their right edges.
    #[arg(long)]
    right: bool,
    /// Line up their top edges.
    #[arg(long)]
    top: bool,
    /// Line up their middles, side by side.
    #[arg(long)]
    middle: bool,
    /// Line up their bottom edges.
    #[arg(long)]
    bottom: bool,
    /// Put each on the canvas's grid: the top left corner of each at the
    /// grid point nearest it. One object is enough; none stays.
    #[arg(long)]
    grid: bool,
}

/// Which way `distribute` spaces objects: one of these.
#[derive(clap::Args)]
#[group(required = true, multiple = false)]
struct AxisArgs {
    /// In a row, from left to right.
    #[arg(long)]
    across: bool,
    /// In a column, from top to bottom.
    #[arg(long)]
    down: bool,
}

/// Where `order` sends objects: one of these.
#[derive(clap::Args)]
#[group(required = true, multiple = false)]
struct DepthArgs {
    /// In front of everything else.
    #[arg(long)]
    front: bool,
    /// Behind everything else.
    #[arg(long)]
    back: bool,
    /// One step toward the front.
    #[arg(long)]
    forward: bool,
    /// One step toward the back.
    #[arg(long)]
    backward: bool,
}

/// What `add` is told.
#[derive(clap::Args)]
struct AddArgs {
    file: PathBuf,
    /// What to add: a shape, text that stands alone, a line attached to nothing, a label
    /// on a line that is there (--on), or a magnet, given to an object (--on) at a place
    /// (--at).
    #[arg(value_enum)]
    kind: AddKind,
    /// For a shape, its outline, such as Rectangle or Diamond (Rectangle if not given).
    /// For anything, properties to set on it, as name=value.
    #[arg(value_name = "SHAPE and NAME=VALUE")]
    rest: Vec<String>,
    /// A name to find it by afterwards, as @NAME.
    #[arg(long)]
    name: Option<String>,
    /// The text in the shape, or the text that stands alone.
    #[arg(long)]
    text: Option<String>,
    /// Draw it as another object of its kind is drawn: its fill, stroke, shadow, how its
    /// words are set, and for a line its arrowheads and kind. Settings given as
    /// name=value are made after, and win.
    #[arg(long, value_name = "OBJECT")]
    like: Option<String>,
    /// Draw it in a style of a brand, by its name (diagrand brands NAME lists them). An
    /// outline given wins over the style's; settings given as name=value are made after,
    /// and win.
    #[arg(long, value_name = "STYLE")]
    style: Option<String>,
    /// The brand --style is of: one that comes with diagrand, one of yours, or a file. If
    /// not given, the brand the document was made in, or else Light.
    #[arg(long, value_name = "BRAND", requires = "style")]
    brand: Option<String>,
    /// Where its top left corner goes, as X,Y.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    at: Option<String>,
    /// Where a line starts, as X,Y.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    from: Option<String>,
    /// Where a line ends, as X,Y.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    to: Option<String>,
    /// The line a label goes on: '#ID' or @name.
    #[arg(long, value_name = "LINE")]
    on: Option<String>,
    /// How far along its line a label goes: 0 at the tail, 1 at the head (0.5 if not
    /// given). label.offset=POINTS moves it to one side.
    #[arg(long, value_name = "SHARE")]
    along: Option<f64>,
    /// A point a line passes through on the way, as X,Y. May be given more than once.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    via: Vec<String>,
    /// Put it to the right of this object.
    #[arg(long, value_name = "OBJECT")]
    right_of: Option<String>,
    /// Put it to the left of this object.
    #[arg(long, value_name = "OBJECT")]
    left_of: Option<String>,
    /// Put it below this object.
    #[arg(long, value_name = "OBJECT")]
    below: Option<String>,
    /// Put it above this object.
    #[arg(long, value_name = "OBJECT")]
    above: Option<String>,
    /// How far from that object, in points.
    #[arg(long, value_name = "POINTS", default_value_t = 40.0)]
    gap: f64,
    /// Its width, in points. 120, or that of the object it is beside.
    #[arg(long, value_name = "POINTS")]
    width: Option<f64>,
    /// Its height, in points. 60, or that of the object it is beside.
    #[arg(long, value_name = "POINTS")]
    height: Option<f64>,
    #[command(flatten)]
    write: WriteOptions,
}

/// The kinds of thing `add` makes.
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum AddKind {
    Shape,
    Text,
    Line,
    Label,
    Magnet,
}

/// What every command that changes a document accepts.
#[derive(clap::Args)]
struct WriteOptions {
    /// The canvas, by position (1 is the first) or by title. The first if not given.
    #[arg(long, value_name = "CANVAS")]
    canvas: Option<String>,
    /// Write the changed document here, and leave FILE as it is.
    #[arg(short, long, value_name = "OUT")]
    output: Option<PathBuf>,
    /// Say what would change, and write nothing.
    #[arg(long)]
    dry_run: bool,
}

impl WriteOptions {
    fn target<'a>(&'a self, file: &'a Path) -> edit::Target<'a> {
        edit::Target {
            file,
            canvas: self.canvas.as_deref(),
            output: self.output.as_deref(),
            dry_run: self.dry_run,
            scratch: false,
        }
    }
}

/// The document an editing command works on, and where its result goes.
fn destination(command: &Command) -> Option<(&Path, &WriteOptions)> {
    match command {
        Command::Move { file, write, .. }
        | Command::Resize { file, write, .. }
        | Command::Set { file, write, .. }
        | Command::Connect { file, write, .. }
        | Command::Delete { file, write, .. } => Some((file, write)),
        Command::Align(told) => Some((&told.file, &told.write)),
        Command::Distribute(told) => Some((&told.file, &told.write)),
        Command::SameSize(told) => Some((&told.file, &told.write)),
        Command::Order(told) => Some((&told.file, &told.write)),
        Command::Group(told) => Some((&told.file, &told.write)),
        Command::Ungroup(told) => Some((&told.file, &told.write)),
        Command::Duplicate(told) => Some((&told.file, &told.write)),
        Command::Layer(told) => Some((&told.file, &told.write)),
        Command::Relayer(told) => Some((&told.file, &told.write)),
        Command::Bend(told) => Some((&told.file, &told.write)),
        Command::Image(told) => Some((&told.file, &told.write)),
        Command::Reverse(told) => Some((&told.file, &told.write)),
        Command::Flip(told) => Some((&told.file, &told.write)),
        Command::Style(told) => Some((&told.file, &told.write)),
        Command::Layout(told) => Some((&told.file, &told.write)),
        Command::Canvas(told) => Some((&told.file, &told.write)),
        Command::End(told) => Some((&told.file, &told.write)),
        Command::Document(told) => Some((&told.file, &told.write)),
        Command::Place(told) => Some((&told.file, &told.write)),
        Command::Replace(told) => Some((&told.file, &told.write)),
        Command::Swap(told) => Some((&told.file, &told.write)),
        Command::Insert(told) => Some((&told.file, &told.write)),
        Command::Add(add) => Some((&add.file, &add.write)),
        _ => None,
    }
}

/// Carries out one editing command on a document that is already open, and
/// returns a few words on what it did. The command's own file and write
/// options are not looked at: the caller has dealt with those.
fn step(command: &Command, edit: &mut edit::Edit<'_>) -> Result<String, Failure> {
    match command {
        Command::Move {
            objects, by, to, ..
        } => edit::step_move(edit, objects, by.as_deref(), to.as_deref()),
        Command::Resize {
            objects,
            width,
            height,
            centered,
            ..
        } => edit::step_resize(edit, objects, *width, *height, *centered),
        Command::Set { arguments, .. } => edit::step_set(edit, arguments),
        Command::Add(add) => {
            // The first word that is not a setting is a shape's outline.
            let (settings, names): (Vec<String>, Vec<String>) = add
                .rest
                .iter()
                .cloned()
                .partition(|word| word.contains('='));
            let placement = edit::Placement {
                at: add.at.as_deref(),
                right_of: add.right_of.as_deref(),
                left_of: add.left_of.as_deref(),
                below: add.below.as_deref(),
                above: add.above.as_deref(),
                gap: add.gap,
                width: add.width,
                height: add.height,
            };
            let one_too_many = |extra: &str, what: &str, example: &str| {
                Failure::new(format!(
                    "{} is one word too many: {what}",
                    text::quote(extra)
                ))
                .hint(example.to_owned())
            };
            edit::make_like(edit, add.like.as_deref())?;
            edit::make_styled(
                edit,
                add.style.as_deref(),
                add.brand.as_deref(),
                !names.is_empty(),
            )?;
            let done = match (add.kind, names.as_slice()) {
                (AddKind::Shape, [] | [_]) => edit::step_add_shape(
                    edit,
                    names.first().map_or("Rectangle", String::as_str),
                    add.name.as_deref(),
                    add.text.as_deref(),
                    &placement,
                    &settings,
                ),
                (AddKind::Shape, [_, extra, ..]) => Err(one_too_many(
                    extra,
                    "a shape has one outline",
                    "diagrand add FILE shape Diamond --at 100,200 fill.color=#FFF2CC",
                )),
                (AddKind::Text, []) => edit::step_add_text(
                    edit,
                    add.text.as_deref(),
                    add.name.as_deref(),
                    &placement,
                    &settings,
                ),
                (AddKind::Text, [extra, ..]) => Err(one_too_many(
                    extra,
                    "the words go in --text",
                    "diagrand add FILE text --text \"Reviewed in May\" --at 400,40",
                )),
                (AddKind::Line, []) => edit::step_add_line(
                    edit,
                    add.from.as_deref(),
                    &add.via,
                    add.to.as_deref(),
                    add.name.as_deref(),
                    &settings,
                ),
                (AddKind::Line, [extra, ..]) => Err(one_too_many(
                    extra,
                    "a line is given by its points",
                    "diagrand add FILE line --from 40,300 --to 400,300 stroke.dash=1",
                )),
                (AddKind::Label, []) => edit::step_add_label(
                    edit,
                    add.on.as_deref(),
                    add.along,
                    add.text.as_deref(),
                    add.name.as_deref(),
                    &settings,
                ),
                (AddKind::Magnet, []) => edit::step_add_magnet(
                    edit,
                    add.on.as_deref(),
                    add.at.as_deref(),
                    add.name.as_deref(),
                ),
                (AddKind::Magnet, [extra, ..]) => Err(one_too_many(
                    extra,
                    "a magnet is given by its place",
                    "diagrand add FILE magnet --at 600,100 --name dock",
                )),
                (AddKind::Label, [extra, ..]) => Err(one_too_many(
                    extra,
                    "the words go in --text",
                    "diagrand add FILE label --on '#9' --text yes --along 0.3",
                )),
            };
            edit::make_like(edit, None)?;
            edit::make_styled(edit, None, None, false)?;
            done
        }
        Command::Connect {
            from,
            to,
            settings,
            label,
            via,
            like,
            style,
            brand,
            from_magnet,
            to_magnet,
            ..
        } => {
            edit::make_like(edit, like.as_deref())?;
            edit::make_styled(edit, style.as_deref(), brand.as_deref(), false)?;
            let done = edit::step_connect(
                edit,
                from,
                to,
                label.as_deref(),
                via,
                settings,
                (*from_magnet, *to_magnet),
            );
            edit::make_like(edit, None)?;
            edit::make_styled(edit, None, None, false)?;
            done
        }
        Command::Bend(told) => edit::step_bend(edit, &told.line, &told.via, told.straight),
        Command::Reverse(told) => edit::step_reverse(edit, &told.lines),
        Command::Flip(told) => edit::step_flip(edit, &told.objects, told.way.horizontally),
        Command::Image(told) if told.natural_size => edit::step_natural_size(edit, &told.objects),
        Command::Image(told) => {
            edit::step_image(edit, &told.objects, told.picture.as_deref(), told.remove)
        }
        Command::Style(told) => {
            edit::step_style(edit, &told.object, told.words.as_deref(), &told.styles)
        }
        Command::Layout(told) => {
            edit::step_layout(edit, &told.objects, told.direction, told.rank_gap, told.gap)
        }
        Command::Delete {
            objects,
            keep_lines,
            ..
        } => edit::step_delete(edit, objects, *keep_lines),
        Command::Align(told) if told.along.grid => edit::step_to_grid(edit, &told.objects),
        Command::Align(told) => {
            use diagrand_engine::session::Along;
            let along = &told.along;
            let along = if along.left {
                Along::Left
            } else if along.center {
                Along::Center
            } else if along.right {
                Along::Right
            } else if along.top {
                Along::Top
            } else if along.middle {
                Along::Middle
            } else {
                Along::Bottom
            };
            if told.with_canvas {
                edit::step_align_to_canvas(edit, &told.objects, along)
            } else {
                edit::step_align(edit, &told.objects, along)
            }
        }
        Command::Distribute(told) => {
            use diagrand_engine::session::Axis;
            let axis = if told.axis.across {
                Axis::Across
            } else {
                Axis::Down
            };
            edit::step_distribute(edit, &told.objects, axis, told.gap)
        }
        Command::SameSize(told) => {
            edit::step_same_size(edit, &told.objects, told.ways.width, told.ways.height)
        }
        Command::Order(told) => {
            use diagrand_engine::session::Depth;
            let depth = &told.depth;
            let to = if depth.front {
                Depth::Front
            } else if depth.back {
                Depth::Back
            } else if depth.forward {
                Depth::Forward
            } else {
                Depth::Backward
            };
            edit::step_order(edit, &told.objects, to)
        }
        Command::Group(told) => match &told.into {
            Some(group) => edit::step_into_group(edit, &told.objects, group),
            None => edit::step_group(edit, &told.objects, told.name.as_deref()),
        },
        Command::Ungroup(told) => edit::step_ungroup(edit, &told.objects),
        Command::Duplicate(told) => edit::step_duplicate(edit, &told.objects, &told.by),
        Command::Replace(told) => {
            let stencil = discover::load_stencil(&told.with[0], told.folder.as_deref())?;
            edit::step_replace(edit, &told.objects, &stencil, &told.with[1], told.own_size)
        }
        Command::Swap(told) => edit::step_swap(edit, &told.first, &told.second),
        Command::Insert(told) => {
            let stencil = discover::load_stencil(&told.with[0], told.folder.as_deref())?;
            edit::step_insert(
                edit,
                &told.line,
                &stencil,
                &told.with[1],
                told.at.as_deref(),
                told.name.as_deref(),
            )
        }
        Command::Place(told) => {
            let stencil = discover::load_stencil(&told.stencil, told.folder.as_deref())?;
            edit::step_place(
                edit,
                &stencil,
                &told.piece,
                &told.at,
                told.centered,
                told.name.as_deref(),
            )
        }
        Command::Layer(told) => {
            let place = edit::LayerPlace {
                to: told.to,
                front: told.front,
                back: told.back,
                to_canvas: told.to_canvas.as_deref(),
                copy: told.copy,
            };
            edit::step_layer(edit, told.action, &told.words, &place)
        }
        Command::Relayer(told) => match (&told.to, &told.to_canvas) {
            (_, Some(canvas)) => edit::step_to_canvas(edit, &told.objects, canvas),
            (Some(to), None) if told.back || told.in_front_of.is_some() => {
                edit::step_restack(edit, &told.objects, to, told.in_front_of.as_deref())
            }
            (Some(to), None) => edit::step_relayer(edit, &told.objects, to),
            (None, None) => unreachable!("clap asks for --to or --to-canvas"),
        },
        Command::Canvas(told) => {
            let background = edit::Background {
                picture: told.picture.as_deref(),
                no_picture: told.no_picture,
                fit: told.fit,
                upright: told.upright.as_deref(),
                level: told.level.as_deref(),
            };
            edit::step_canvas(
                edit,
                told.action,
                &told.words,
                told.like.as_deref(),
                &background,
            )
        }
        Command::End(told) => {
            let place = match (&told.on, &told.at) {
                (Some(on), None) => edit::EndAt::On(on, told.magnet),
                (None, Some(at)) => edit::EndAt::At(at),
                _ => {
                    return Err(
                        Failure::new("say where the end goes: --on OBJECT or --at X,Y")
                            .hint("diagrand end FILE '#7' --head --on @check"),
                    );
                }
            };
            edit::step_end(edit, &told.line, told.which.head, place)
        }
        Command::Document(told) => edit::step_document(edit, told.action, &told.words),
        _ => Err(
            Failure::new("that command does not change a document").hint(
                "a script may use: add, align, bend, canvas, connect, delete, distribute, \
             document, duplicate, end, group, layer, layout, move, order, relayer, resize, \
             same-size, set, style, ungroup",
            ),
        ),
    }
}

/// `apply`: the commands of a script, one to a line, on one document, as
/// one change and one write. If any line fails, nothing is written.
fn apply(
    file: &Path,
    script: &Path,
    write: &WriteOptions,
    out: &mut String,
) -> Result<(), Failure> {
    let source = if script == Path::new("-") {
        io::read_to_string(io::stdin())
            .map_err(|error| Failure::new(format!("cannot read the script: {error}")))?
    } else {
        std::fs::read_to_string(script).map_err(|error| {
            Failure::new(format!("cannot read {}: {error}", script.display()))
                .hint("give the script as a file, or as - to read it from standard input")
        })?
    };
    let target = write.target(file);
    let mut edit = edit::Edit::open(&target)?;
    let mut done = 0;
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at_line = |failure: Failure| Failure {
            message: format!("line {}: {}", index + 1, failure.message),
            hint: failure.hint,
        };
        let words = edit::words(line).map_err(|why| at_line(Failure::new(why)))?;
        let Some((verb, rest)) = words.split_first() else {
            continue;
        };
        // A line is a command without its file: `move @a --by 10,0`.
        let arguments = [OsString::from("diagrand"), OsString::from(verb)]
            .into_iter()
            .chain(std::iter::once(file.as_os_str().to_owned()))
            .chain(rest.iter().map(OsString::from));
        let parsed = Cli::try_parse_from(arguments).map_err(|error| {
            let rendered = error.render().to_string();
            let first = rendered.lines().next().unwrap_or_default();
            at_line(
                Failure::new(first.trim_start_matches("error: ").to_owned())
                    .hint("a line is a command without its file: add, connect, delete, move, resize or set, as on the command line"),
            )
        })?;
        match destination(&parsed.command) {
            Some((_, own)) if own.canvas.is_none() && own.output.is_none() && !own.dry_run => {}
            Some(_) => {
                return Err(at_line(
                    Failure::new("--canvas, -o and --dry-run belong to apply, not to a line")
                        .hint("diagrand apply FILE SCRIPT --canvas 2 --dry-run"),
                ));
            }
            None => {}
        }
        step(&parsed.command, &mut edit).map_err(at_line)?;
        done += 1;
    }
    let summary = format!("applied {}", text::count(done, "command", "commands"));
    edit.finish(&summary, out)
}

/// Why a command stopped, with advice on what to do instead.
#[derive(Debug)]
pub(crate) struct Failure {
    message: String,
    hint: Option<String>,
}

impl Failure {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            hint: None,
        }
    }

    pub(crate) fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::new(format!("could not write the output: {error}"))
    }
}

impl From<fmt::Error> for Failure {
    fn from(error: fmt::Error) -> Self {
        Self::new(format!("could not format the output: {error}"))
    }
}

/// Runs the tool. `arguments` starts with the program's own name.
///
/// Returns the exit status: 0 on success, 1 when the command could not be
/// carried out, and 2 when the command line itself was wrong.
pub fn run(
    arguments: impl IntoIterator<Item = OsString>,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> u8 {
    let cli = match Cli::try_parse_from(arguments) {
        Ok(cli) => cli,
        Err(error) => {
            // Help and version requests arrive as errors that are not errors.
            let rendered = error.render().to_string();
            return if error.use_stderr() {
                let _ = write!(errors, "{rendered}");
                2
            } else {
                let _ = write!(output, "{rendered}");
                0
            };
        }
    };

    let mut listing = String::new();
    // Set by a command that did its work and still has bad news.
    let mut failed = false;
    let result = match &cli.command {
        Command::New(told) => new::run(
            &told.file,
            &told.title,
            told.size.as_deref(),
            told.zipped,
            told.force,
            &mut listing,
        ),
        Command::Build(told) => build::run(
            &build::Request {
                input: &told.input,
                output: &told.output,
                title: told.title.as_deref(),
                direction: told.direction,
                force: told.force,
                dry_run: told.dry_run,
            },
            &mut listing,
        ),
        Command::Info { file } => info::run(file, &mut listing),
        Command::Describe {
            file,
            objects,
            canvas,
            all,
            text_limit,
        } if !objects.is_empty() => describe::run_only(
            file,
            objects,
            canvas.as_deref(),
            *all,
            *text_limit,
            &mut listing,
        ),
        Command::Describe {
            file,
            canvas,
            all,
            text_limit,
            ..
        } => describe::run(file, canvas.as_deref(), *all, *text_limit, &mut listing),
        Command::Graph { file, canvas, dot } => {
            graph::run(file, canvas.as_deref(), *dot, &mut listing)
        }
        Command::Raw {
            file,
            keypath,
            depth,
            json,
        } => raw::run(file, keypath.as_deref(), *depth, *json, &mut listing),
        Command::Render(told) => render::run(
            &render::Request {
                file: &told.file,
                output: &told.output,
                canvas: told.canvas.as_deref(),
                format: told.format,
                scale: told.scale,
                transparent: told.transparent,
                hidden_layers: told.hidden_layers,
                printing_only: told.printing_only,
            },
            &mut listing,
        ),
        Command::Apply {
            file,
            script,
            write,
        } => apply(file, script, write, &mut listing),
        editing @ (Command::Move { .. }
        | Command::Resize { .. }
        | Command::Set { .. }
        | Command::Add(_)
        | Command::Connect { .. }
        | Command::Delete { .. }
        | Command::Align(_)
        | Command::Distribute(_)
        | Command::SameSize(_)
        | Command::Order(_)
        | Command::Group(_)
        | Command::Ungroup(_)
        | Command::Duplicate(_)
        | Command::Place(_)
        | Command::Replace(_)
        | Command::Swap(_)
        | Command::Insert(_)
        | Command::Layer(_)
        | Command::Relayer(_)
        | Command::Bend(_)
        | Command::Image(_)
        | Command::Reverse(_)
        | Command::Flip(_)
        | Command::Style(_)
        | Command::Layout(_)
        | Command::Canvas(_)
        | Command::End(_)
        | Command::Document(_)) => match destination(editing) {
            Some((file, write)) => edit::run(&write.target(file), &mut listing, |edit| {
                step(editing, edit)
            }),
            None => Ok(()),
        },
        Command::Check(told) => match (told.list, &told.file) {
            (true, _) => check::list(&mut listing),
            (false, Some(file)) => check::run(
                file,
                told.canvas.as_deref(),
                &told.disable,
                told.strict,
                &mut failed,
                &mut listing,
            ),
            (false, None) => Err(Failure::new("give a document to check")),
        },
        Command::Relations {
            file,
            objects,
            canvas,
            all,
        } => relations::run(file, objects, canvas.as_deref(), *all, &mut listing),
        Command::Show {
            file,
            objects,
            canvas,
        } => show::run(file, objects, canvas.as_deref(), &mut listing),
        Command::Styles { file, canvas, all } => {
            show::run_styles(file, canvas.as_deref(), *all, &mut listing)
        }
        Command::Diff { first, second, all } => diff::run(first, second, *all, &mut listing),
        Command::At {
            file,
            point,
            canvas,
            reach,
        } => relations::run_at(file, point, canvas.as_deref(), *reach, &mut listing),
        Command::Sketch { file, canvas, cols } => {
            sketch::run(file, canvas.as_deref(), *cols, &mut listing)
        }
        Command::Properties { name } => discover::run_properties(name.as_deref(), &mut listing),
        Command::Shapes => discover::run_shapes(&mut listing),
        Command::Selectors => select::list(&mut listing),
        Command::Brands {
            which,
            from: Some(document),
            canvas,
        } => {
            let _ = which;
            discover::run_brand_from(document, canvas.as_deref(), &mut listing)
        }
        Command::Brands { which, .. } => discover::run_brands(which.as_deref(), &mut listing),
        Command::Arrows => discover::run_arrows(&mut listing),
        Command::Stencils {
            which,
            search,
            copy_to,
            folder,
        } => discover::run_stencils(
            which.as_deref(),
            search.as_deref(),
            copy_to.as_deref(),
            folder.as_deref(),
            &mut listing,
        ),
    };

    let result = result.and_then(|()| Ok(output.write_all(listing.as_bytes())?));
    match result {
        Ok(()) if failed => 1,
        Ok(()) => 0,
        Err(failure) => {
            let _ = writeln!(errors, "error: {}", failure.message);
            if let Some(hint) = failure.hint {
                let _ = writeln!(errors, "hint: {hint}");
            }
            1
        }
    }
}

/// The name a listing gives a file: its last component.
pub(crate) fn display_name(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    // A file name is document text too, as far as a reader of the output goes.
    let quoted = text::quote(&name);
    if quoted.len() == name.len() + 2 {
        name
    } else {
        quoted
    }
}

/// Reads a file as a container, without interpreting the document in it.
pub(crate) fn open_file(path: &Path) -> Result<GraffleFile, Failure> {
    read_graffle_file(path).map_err(|error| {
        let failure = Failure::new(format!("cannot open {}: {error}", path.display()));
        if path.exists() {
            failure.hint("Diagrand reads .graffle, .gstencil and .gtemplate documents")
        } else {
            failure.hint("check the path; a name with spaces needs quotes")
        }
    })
}

/// Reads a file as a document.
pub(crate) fn open_document(path: &Path) -> Result<(GraffleFile, Loaded), Failure> {
    let file = open_file(path)?;
    let loaded = Document::from_plist(&file.data)
        .map_err(|error| Failure::new(format!("cannot read {}: {error}", path.display())))?;
    Ok((file, loaded))
}

/// Finds the canvas a `--canvas` option names: a position counting from 1,
/// or a title. Returns its position counting from 0.
pub(crate) fn choose_canvas(document: &Document, choice: Option<&str>) -> Result<usize, Failure> {
    let listing = || {
        let titles: Vec<String> = document
            .canvases
            .iter()
            .enumerate()
            .map(|(index, canvas)| format!("{} {}", index + 1, text::quote(&canvas.name)))
            .collect();
        format!("the canvases are: {}", titles.join(", "))
    };
    if document.canvases.is_empty() {
        return Err(Failure::new("the document has no canvases"));
    }
    let Some(choice) = choice else {
        return Ok(0);
    };

    let by_title: Vec<usize> = document
        .canvases
        .iter()
        .enumerate()
        .filter(|(_, canvas)| canvas.name == choice)
        .map(|(index, _)| index)
        .collect();
    match by_title.as_slice() {
        [index] => return Ok(*index),
        [] => {}
        _ => {
            return Err(Failure::new(format!(
                "{} canvases are titled {}",
                by_title.len(),
                text::quote(choice)
            ))
            .hint(format!("choose by position instead; {}", listing())));
        }
    }
    match choice.parse::<usize>() {
        Ok(position) if (1..=document.canvases.len()).contains(&position) => Ok(position - 1),
        Ok(position) => Err(Failure::new(format!(
            "there is no canvas {position}; the document has {}",
            document.canvases.len()
        ))
        .hint(listing())),
        Err(_) => Err(
            Failure::new(format!("no canvas is titled {}", text::quote(choice))).hint(listing()),
        ),
    }
}

/// How a canvas is introduced in a listing: `canvas 2 "Network"`.
pub(crate) fn canvas_heading(index: usize, canvas: &Canvas) -> String {
    format!("canvas {} {}", index + 1, text::quote(&canvas.name))
}
