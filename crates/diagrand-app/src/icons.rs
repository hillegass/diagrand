//! The window's icons: our own drawings, each a few paths on a grid of 24.
//!
//! None is taken from any other program or from any set of icons. They are
//! the plainest pictures of what each stands for: an arrow for choosing, a
//! box and a circle for shapes, a line with a head for lines, a letter for
//! words. Each is drawn to be painted in one color at about 18 pixels.
//!
//! To add one, write its paths here in SVG's path data, and look at it:
//! `the_icons_are_drawn` writes them all, large, to a picture when
//! `DIAGRAND_APP_DUMP` is set.

use std::sync::{Arc, LazyLock};

use diagrand_ui_kit::Glyph;

/// A glyph drawn once and kept.
macro_rules! glyph {
    ($(#[$about:meta])* $name:ident, $made:expr) => {
        $(#[$about])*
        pub(crate) static $name: LazyLock<Arc<Glyph>> = LazyLock::new(|| Arc::new($made));
    };
}

/// A box with its corners rounded, from one corner to the other.
fn frame(left: f64, top: f64, right: f64, bottom: f64) -> String {
    let (wide, tall) = (right - left - 4.0, bottom - top - 4.0);
    format!(
        "M{} {top}h{wide}a2 2 0 0 1 2 2v{tall}a2 2 0 0 1-2 2h-{wide}a2 2 0 0 1-2-2v-{tall}a2 2 0 0 1 2-2z",
        left + 2.0
    )
}

/// A ring, by its middle and how far out it goes.
fn ring(x: f64, y: f64, radius: f64) -> String {
    format!(
        "M{} {y}a{radius} {radius} 0 1 1 -{twice} 0a{radius} {radius} 0 1 1 {twice} 0z",
        x + radius,
        twice = radius * 2.0
    )
}

glyph!(
    /// The panel down the left: a window with its left part marked off
    /// and filled in.
    SIDEBAR,
    Glyph::new(24.0)
        .stroke(&frame(3.0, 4.0, 21.0, 20.0))
        .stroke("M9 4v16")
        .stroke("M5.5 8h1.5")
        .stroke("M5.5 11h1.5")
);

glyph!(
    /// Choosing: the arrow a pointer is.
    SELECT,
    Glyph::new(24.0).fill("M6 3L6 19.5L10.3 15.6L13.2 21.5L15.6 20.3L12.8 14.6L18.5 14.2Z")
);

glyph!(
    /// Shapes: a box with a circle over its corner.
    SHAPE,
    Glyph::new(24.0)
        .stroke("M11 15H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v4")
        .stroke(&ring(15.5, 15.5, 5.5))
);

glyph!(
    /// Lines: a line from a dot to an arrowhead.
    LINE,
    Glyph::new(24.0)
        .stroke("M6.8 17.2L18.5 5.5")
        .stroke("M12 5h7v7")
        .fill(&ring(5.2, 18.8, 2.4))
);

glyph!(
    /// Words: a capital letter.
    TEXT,
    Glyph::new(24.0)
        .weight(2.0)
        .stroke("M5 20L12 4L19 20")
        .stroke("M8 14h8")
);

glyph!(
    /// More of what is selected: a list, each line with a dot before it.
    PROPERTIES,
    Glyph::new(24.0)
        .fill(&ring(5.5, 7.0, 1.5))
        .fill(&ring(5.5, 12.0, 1.5))
        .fill(&ring(5.5, 17.0, 1.5))
        .stroke("M10 7h10")
        .stroke("M10 12h10")
        .stroke("M10 17h10")
);

glyph!(
    /// The document itself: a page with its corner turned down.
    DOCUMENT,
    Glyph::new(24.0)
        .stroke("M6 3h8l5 5v13H6z")
        .stroke("M14 3v5h5")
        .stroke("M9 13h7")
        .stroke("M9 17h7")
);

glyph!(
    /// Magnets: a horseshoe magnet, its two poles marked.
    MAGNET,
    Glyph::new(24.0)
        .weight(2.0)
        .stroke("M6 4v8a6 6 0 0 0 12 0V4")
        .stroke("M4 4h4")
        .stroke("M16 4h4")
        .stroke("M4 8h4")
        .stroke("M16 8h4")
);

glyph!(
    /// To the front: two boxes, the one in front solid.
    FRONT,
    Glyph::new(24.0)
        .fill(&frame(3.0, 3.0, 15.0, 15.0))
        .stroke("M18 9.5h1a2 2 0 0 1 2 2V19a2 2 0 0 1-2 2h-7.5a2 2 0 0 1-2-2v-1")
);

glyph!(
    /// To the back: two boxes, the one behind solid.
    BACK,
    Glyph::new(24.0)
        .stroke(&frame(3.0, 3.0, 15.0, 15.0))
        .fill("M18 9h1.5a2 2 0 0 1 2 2v8.5a2 2 0 0 1-2 2H11a2 2 0 0 1-2-2V18h6a3 3 0 0 0 3-3z")
);

glyph!(
    /// A group: two boxes held by the corners of a frame.
    GROUP,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M3 7V5a2 2 0 0 1 2-2h2")
        .stroke("M17 3h2a2 2 0 0 1 2 2v2")
        .stroke("M21 17v2a2 2 0 0 1-2 2h-2")
        .stroke("M7 21H5a2 2 0 0 1-2-2v-2")
        .stroke("M7 7h6v6H7z")
        .stroke("M11 11h6v6h-6z")
);

glyph!(
    /// Smaller: a glass with a minus in it.
    ZOOM_OUT,
    Glyph::new(24.0)
        .stroke(&ring(10.5, 10.5, 6.5))
        .stroke("M15.3 15.3L20.5 20.5")
        .stroke("M7.5 10.5h6")
);

glyph!(
    /// Larger: a glass with a plus in it.
    ZOOM_IN,
    Glyph::new(24.0)
        .stroke(&ring(10.5, 10.5, 6.5))
        .stroke("M15.3 15.3L20.5 20.5")
        .stroke("M7.5 10.5h6")
        .stroke("M10.5 7.5v6")
);

glyph!(
    /// At its own size: one to one.
    ACTUAL,
    Glyph::new(24.0)
        .stroke(&frame(3.0, 5.0, 21.0, 19.0))
        .stroke("M7.5 10l1.5-1v6")
        .stroke("M15 10l1.5-1v6")
        .fill(&ring(12.0, 10.5, 0.9))
        .fill(&ring(12.0, 14.0, 0.9))
);

glyph!(
    /// Add one: a plus.
    ADD,
    Glyph::new(24.0)
        .weight(2.0)
        .stroke("M12 5v14")
        .stroke("M5 12h14")
);

glyph!(
    /// What is selected: a thing with a handle at each corner.
    OBJECT,
    Glyph::new(24.0)
        .stroke("M7 7h10v10H7z")
        .fill("M3.5 3.5h5v5h-5zM15.5 3.5h5v5h-5zM3.5 15.5h5v5h-5zM15.5 15.5h5v5h-5z")
);

glyph!(
    /// The stencil library: four pieces set out in a square.
    STENCILS,
    Glyph::new(24.0)
        .stroke(&frame(3.5, 3.5, 10.5, 10.5))
        .stroke(&ring(17.0, 7.0, 3.5))
        .stroke("M7 13.5l3.5 7h-7z")
        .stroke(&frame(13.5, 13.5, 20.5, 20.5))
);

glyph!(
    /// What can be done with the thing beside it: a gear, which opens a
    /// menu. A ring, a hub and eight teeth.
    GEAR,
    Glyph::new(24.0)
        .stroke(&ring(12.0, 12.0, 6.2))
        .stroke(&ring(12.0, 12.0, 2.2))
        .stroke("M18.20 12.00L21.20 12.00M16.38 16.38L18.51 18.51M12.00 18.20L12.00 21.20M7.62 16.38L5.49 18.51M5.80 12.00L2.80 12.00M7.62 7.62L5.49 5.49M12.00 5.80L12.00 2.80M16.38 7.62L18.51 5.49")
);

glyph!(
    /// The canvas: a sheet with a band along its top and down its side.
    CANVAS,
    Glyph::new(24.0)
        .stroke(&frame(3.0, 3.0, 21.0, 21.0))
        .stroke("M3 9h18")
        .stroke("M9 9v12")
);

glyph!(
    /// Back to the one before: a mark pointing the other way.
    PREVIOUS,
    Glyph::new(24.0).weight(2.5).stroke("M15 5l-7 7l7 7")
);

glyph!(
    /// A part of a panel that is folded away, and on to the next of
    /// several: a mark pointing along.
    FOLDED,
    Glyph::new(24.0).weight(2.5).stroke("M9 5l7 7l-7 7")
);

glyph!(
    /// A part of a panel that is open: a mark pointing down.
    UNFOLDED,
    Glyph::new(24.0).weight(2.5).stroke("M5 9l7 7l7-7")
);

glyph!(
    /// What is on a layer shows: an eye.
    EYE,
    Glyph::new(24.0)
        .stroke("M2.5 12c2.2-4.2 5.6-6.5 9.5-6.5s7.3 2.3 9.5 6.5c-2.2 4.2-5.6 6.5-9.5 6.5s-7.3-2.3-9.5-6.5z")
        .stroke(&ring(12.0, 12.0, 3.0))
);

glyph!(
    /// What is on a layer is hidden: an eye struck through.
    EYE_OFF,
    Glyph::new(24.0)
        .stroke("M2.5 12c2.2-4.2 5.6-6.5 9.5-6.5s7.3 2.3 9.5 6.5c-2.2 4.2-5.6 6.5-9.5 6.5s-7.3-2.3-9.5-6.5z")
        .stroke("M4 3.5l16 17")
);

glyph!(
    /// A layer is locked: a padlock, shut.
    LOCK,
    Glyph::new(24.0)
        .fill(&frame(5.0, 11.0, 19.0, 21.0))
        .stroke("M8 11V8a4 4 0 0 1 8 0v3")
);

glyph!(
    /// A layer can be changed: a padlock, open.
    UNLOCK,
    Glyph::new(24.0)
        .stroke(&frame(5.0, 11.0, 19.0, 21.0))
        .stroke("M8 11V8a4 4 0 0 1 7.6-1.7")
);

glyph!(
    /// A layer is printed: a printer.
    PRINT,
    Glyph::new(24.0)
        .stroke("M7 9V4h10v5")
        .stroke("M7 17H5a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2h-2")
        .stroke("M7 14h10v6H7z")
);

glyph!(
    /// A layer is left out of what is printed: a printer struck through.
    PRINT_OFF,
    Glyph::new(24.0)
        .stroke("M7 9V4h10v5")
        .stroke("M7 17H5a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2h-2")
        .stroke("M7 14h10v6H7z")
        .stroke("M4 3.5l16 17")
);

glyph!(
    /// Bold: a heavy capital B.
    BOLD,
    Glyph::new(24.0)
        .weight(3.0)
        .stroke("M7.5 4.5v15")
        .stroke("M7.5 4.5h5a3.75 3.75 0 0 1 0 7.5h-5")
        .stroke("M7.5 12h6a3.75 3.75 0 0 1 0 7.5h-6")
);

glyph!(
    /// Italic: a capital I that leans.
    ITALIC,
    Glyph::new(24.0)
        .weight(2.0)
        .stroke("M10 4.5h8")
        .stroke("M6 19.5h8")
        .stroke("M15 4.5L9 19.5")
);

glyph!(
    /// Underline: a capital U with a line under it.
    UNDERLINE,
    Glyph::new(24.0)
        .weight(2.0)
        .stroke("M7 4v7a5 5 0 0 0 10 0V4")
        .stroke("M5 20.5h14")
);

/// A box with square corners, from one corner to the other.
fn square(left: f64, top: f64, right: f64, bottom: f64) -> String {
    format!("M{left} {top}H{right}V{bottom}H{left}z")
}

glyph!(
    /// Words at the top of their shape: an edge, and lines under it.
    TEXT_TOP,
    Glyph::new(24.0)
        .weight(2.5)
        .stroke("M4 4.5h16")
        .stroke("M7 10h10")
        .stroke("M7 14.5h10")
);

glyph!(
    /// Words in the middle of their shape: a line half way down, and a
    /// line of words over it and under it.
    TEXT_MIDDLE,
    Glyph::new(24.0)
        .weight(2.5)
        .stroke("M7 6.5h10")
        .stroke("M4 12h16")
        .stroke("M7 17.5h10")
);

glyph!(
    /// Words at the bottom of their shape: lines, and an edge under them.
    TEXT_BOTTOM,
    Glyph::new(24.0)
        .weight(2.5)
        .stroke("M7 9.5h10")
        .stroke("M7 14h10")
        .stroke("M4 19.5h16")
);

glyph!(
    /// Words set to the left: lines that begin together.
    TEXT_LEFT,
    Glyph::new(24.0)
        .stroke("M4 6h16")
        .stroke("M4 10h9")
        .stroke("M4 14h16")
        .stroke("M4 18h9")
);

glyph!(
    /// Words set in the middle: lines about one middle.
    TEXT_CENTER,
    Glyph::new(24.0)
        .stroke("M4 6h16")
        .stroke("M7.5 10h9")
        .stroke("M4 14h16")
        .stroke("M7.5 18h9")
);

glyph!(
    /// Words set to the right: lines that end together.
    TEXT_RIGHT,
    Glyph::new(24.0)
        .stroke("M4 6h16")
        .stroke("M11 10h9")
        .stroke("M4 14h16")
        .stroke("M11 18h9")
);

glyph!(
    /// Words set to both sides: lines all of a length.
    TEXT_JUSTIFY,
    Glyph::new(24.0)
        .stroke("M4 6h16")
        .stroke("M4 10h16")
        .stroke("M4 14h16")
        .stroke("M4 18h16")
);

glyph!(
    /// Words that run past their shape: a box, and lines on below it.
    FIT_OVERFLOW,
    Glyph::new(24.0)
        .stroke(&frame(4.0, 3.0, 20.0, 13.0))
        .stroke("M8 8h8")
        .stroke("M8 17h8")
        .stroke("M8 21h8")
);

glyph!(
    /// Words cut off at their shape's edge: a box, and under it what is
    /// not shown, in dots.
    FIT_CLIP,
    Glyph::new(24.0)
        .stroke(&frame(4.0, 3.0, 20.0, 15.0))
        .stroke("M8 7.5h8")
        .stroke("M8 11h8")
        .stroke("M8 19.5h.5")
        .stroke("M11.75 19.5h.5")
        .stroke("M15.5 19.5h.5")
);

glyph!(
    /// A shape that grows taller to hold its words: a box, and an arrow
    /// down from it.
    FIT_GROW,
    Glyph::new(24.0)
        .stroke(&frame(4.0, 3.0, 20.0, 13.0))
        .stroke("M8 8h8")
        .stroke("M12 15.5v5.5")
        .stroke("M9.5 18.5l2.5 2.5l2.5-2.5")
);

glyph!(
    /// A shape made as big as its words: a box, and arrows down and
    /// across from it.
    FIT_FIT,
    Glyph::new(24.0)
        .stroke(&frame(3.0, 3.0, 14.0, 12.0))
        .stroke("M6.5 7.5h4")
        .stroke("M8.5 14.5v6")
        .stroke("M6 18l2.5 2.5L11 18")
        .stroke("M16.5 7.5h5")
        .stroke("M19 5l2.5 2.5L19 10")
);

glyph!(
    /// Words set within their shape's outline: a round shape, its lines
    /// as long as it is wide where they lie.
    FIT_FOLLOW,
    Glyph::new(24.0)
        .stroke(&ring(12.0, 12.0, 9.0))
        .stroke("M9.5 8.5h5")
        .stroke("M7 12h10")
        .stroke("M9.5 15.5h5")
);

glyph!(
    /// The room kept clear at the sides of words: a box, an upright line
    /// inside each side, and words between.
    PAD_SIDES,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke(&frame(2.5, 4.0, 21.5, 20.0))
        .stroke("M7 8v8")
        .stroke("M17 8v8")
        .stroke("M10.5 10h3")
        .stroke("M10.5 14h3")
);

glyph!(
    /// The room kept clear above and below words: a box, a level line
    /// inside its top and its bottom, and words between.
    PAD_ENDS,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke(&frame(2.5, 4.0, 21.5, 20.0))
        .stroke("M7 8h10")
        .stroke("M7 16h10")
        .stroke("M9 12h6")
);

glyph!(
    /// Turned over left to right: a shape and its image in a mirror that
    /// stands upright.
    FLIP_ACROSS,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M12 3v2")
        .stroke("M12 8.5v2")
        .stroke("M12 14v2")
        .stroke("M12 19.5v1.5")
        .stroke("M9 7L3.5 17H9z")
        .fill("M15 7l5.5 10H15z")
        .stroke("M15 7l5.5 10H15z")
);

glyph!(
    /// Turned over top to bottom: a shape and its image in a mirror that
    /// lies flat.
    FLIP_DOWN,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M3 12h2")
        .stroke("M8.5 12h2")
        .stroke("M14 12h2")
        .stroke("M19.5 12h1.5")
        .stroke("M7 9L17 3.5V9z")
        .fill("M7 15l10 5.5V15z")
        .stroke("M7 15l10 5.5V15z")
);

glyph!(
    /// Left edges in line: two boxes against a line at their left.
    ALIGN_LEFT,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M4 3v18")
        .stroke(&square(7.0, 6.0, 19.0, 10.0))
        .stroke(&square(7.0, 14.0, 14.0, 18.0))
);

glyph!(
    /// Middles in line across: two boxes on an upright line.
    ALIGN_CENTER,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M12 3v3")
        .stroke("M12 10v4")
        .stroke("M12 18v3")
        .stroke(&square(5.0, 6.0, 19.0, 10.0))
        .stroke(&square(8.0, 14.0, 16.0, 18.0))
);

glyph!(
    /// Right edges in line: two boxes against a line at their right.
    ALIGN_RIGHT,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M20 3v18")
        .stroke(&square(5.0, 6.0, 17.0, 10.0))
        .stroke(&square(10.0, 14.0, 17.0, 18.0))
);

glyph!(
    /// Top edges in line: two boxes hung from a line.
    ALIGN_TOP,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M3 4h18")
        .stroke(&square(6.0, 7.0, 10.0, 19.0))
        .stroke(&square(14.0, 7.0, 18.0, 14.0))
);

glyph!(
    /// Middles in line down: two boxes on a level line.
    ALIGN_MIDDLE,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M3 12h3")
        .stroke("M10 12h4")
        .stroke("M18 12h3")
        .stroke(&square(6.0, 5.0, 10.0, 19.0))
        .stroke(&square(14.0, 8.0, 18.0, 16.0))
);

glyph!(
    /// Bottom edges in line: two boxes standing on a line.
    ALIGN_BOTTOM,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M3 20h18")
        .stroke(&square(6.0, 5.0, 10.0, 17.0))
        .stroke(&square(14.0, 10.0, 18.0, 17.0))
);

glyph!(
    /// Spaced evenly across: the two at the ends stay, and one is set
    /// half way between.
    SPACE_ACROSS,
    Glyph::new(24.0)
        .weight(1.5)
        .fill(&square(3.0, 5.0, 6.0, 19.0))
        .fill(&square(18.0, 5.0, 21.0, 19.0))
        .stroke(&square(10.0, 7.0, 14.0, 17.0))
);

glyph!(
    /// Spaced evenly down: the two at the ends stay, and one is set half
    /// way between.
    SPACE_DOWN,
    Glyph::new(24.0)
        .weight(1.5)
        .fill(&square(5.0, 3.0, 19.0, 6.0))
        .fill(&square(5.0, 18.0, 19.0, 21.0))
        .stroke(&square(7.0, 10.0, 17.0, 14.0))
);

glyph!(
    /// Set so far apart across: two boxes, and between them the gap,
    /// measured.
    GAP_ACROSS,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke(&square(2.5, 5.0, 6.5, 19.0))
        .stroke(&square(17.5, 5.0, 21.5, 19.0))
        .stroke("M9 12h6")
        .stroke("M10.5 10L8.5 12l2 2")
        .stroke("M13.5 10l2 2l-2 2")
);

glyph!(
    /// Set so far apart down: two boxes, and between them the gap,
    /// measured.
    GAP_DOWN,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke(&square(5.0, 2.5, 19.0, 6.5))
        .stroke(&square(5.0, 17.5, 19.0, 21.5))
        .stroke("M12 9v6")
        .stroke("M10 10.5L12 8.5l2 2")
        .stroke("M10 13.5l2 2l2-2")
);

glyph!(
    /// Lined up with the first selected: a solid box, and another that
    /// has come into line under it.
    TO_FIRST,
    Glyph::new(24.0)
        .weight(1.5)
        .fill(&square(5.0, 3.5, 13.0, 10.5))
        .stroke(&square(5.0, 3.5, 13.0, 10.5))
        .stroke(&square(5.0, 13.5, 19.0, 20.5))
);

glyph!(
    /// Lined up with the canvas: a sheet, and a box inside it.
    TO_CANVAS,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke(&frame(3.0, 3.0, 21.0, 21.0))
        .fill(&square(6.5, 6.5, 13.0, 12.0))
);

glyph!(
    /// On the grid: two lines of it crossing, and a box with its corner
    /// where they cross.
    ALIGN_GRID,
    Glyph::new(24.0)
        .weight(1.5)
        .stroke("M8 3v18")
        .stroke("M3 8h18")
        .fill(&square(8.0, 8.0, 18.0, 18.0))
);

/// Every icon, by name: for the picture that shows them all.
#[cfg(test)]
pub(crate) fn all() -> Vec<(&'static str, Arc<Glyph>)> {
    vec![
        ("sidebar", SIDEBAR.clone()),
        ("select", SELECT.clone()),
        ("shape", SHAPE.clone()),
        ("line", LINE.clone()),
        ("text", TEXT.clone()),
        ("magnet", MAGNET.clone()),
        ("properties", PROPERTIES.clone()),
        ("document", DOCUMENT.clone()),
        ("stencils", STENCILS.clone()),
        ("gear", GEAR.clone()),
        ("front", FRONT.clone()),
        ("back", BACK.clone()),
        ("group", GROUP.clone()),
        ("bold", BOLD.clone()),
        ("italic", ITALIC.clone()),
        ("underline", UNDERLINE.clone()),
        ("zoom out", ZOOM_OUT.clone()),
        ("zoom in", ZOOM_IN.clone()),
        ("actual", ACTUAL.clone()),
        ("add", ADD.clone()),
        ("object", OBJECT.clone()),
        ("canvas", CANVAS.clone()),
        ("previous", PREVIOUS.clone()),
        ("folded", FOLDED.clone()),
        ("unfolded", UNFOLDED.clone()),
        ("eye", EYE.clone()),
        ("eye off", EYE_OFF.clone()),
        ("lock", LOCK.clone()),
        ("unlock", UNLOCK.clone()),
        ("print", PRINT.clone()),
        ("print off", PRINT_OFF.clone()),
        ("text top", TEXT_TOP.clone()),
        ("text middle", TEXT_MIDDLE.clone()),
        ("text bottom", TEXT_BOTTOM.clone()),
        ("text left", TEXT_LEFT.clone()),
        ("text center", TEXT_CENTER.clone()),
        ("text right", TEXT_RIGHT.clone()),
        ("text justify", TEXT_JUSTIFY.clone()),
        ("fit overflow", FIT_OVERFLOW.clone()),
        ("fit clip", FIT_CLIP.clone()),
        ("fit grow", FIT_GROW.clone()),
        ("fit fit", FIT_FIT.clone()),
        ("fit follow", FIT_FOLLOW.clone()),
        ("pad sides", PAD_SIDES.clone()),
        ("pad ends", PAD_ENDS.clone()),
        ("flip across", FLIP_ACROSS.clone()),
        ("flip down", FLIP_DOWN.clone()),
        ("align left", ALIGN_LEFT.clone()),
        ("align center", ALIGN_CENTER.clone()),
        ("align right", ALIGN_RIGHT.clone()),
        ("align top", ALIGN_TOP.clone()),
        ("align middle", ALIGN_MIDDLE.clone()),
        ("align bottom", ALIGN_BOTTOM.clone()),
        ("space across", SPACE_ACROSS.clone()),
        ("space down", SPACE_DOWN.clone()),
        ("gap across", GAP_ACROSS.clone()),
        ("gap down", GAP_DOWN.clone()),
        ("to first", TO_FIRST.clone()),
        ("to canvas", TO_CANVAS.clone()),
        ("align grid", ALIGN_GRID.clone()),
    ]
}
