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
    /// The panel down the right: the same, the other way about.
    INSPECTOR,
    Glyph::new(24.0)
        .stroke(&frame(3.0, 4.0, 21.0, 20.0))
        .stroke("M15 4v16")
        .stroke("M17 8h1.5")
        .stroke("M17 11h1.5")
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
    /// The layer new things go on: a pencil.
    PENCIL,
    Glyph::new(24.0)
        .stroke("M4 20l1-4.5L16.3 4.2a1.8 1.8 0 0 1 2.5 0l1 1a1.8 1.8 0 0 1 0 2.5L8.5 19z")
        .stroke("M14.3 6.2l3.5 3.5")
);

glyph!(
    /// Move what is selected onto a layer: an arrow into a tray.
    MOVE_IN,
    Glyph::new(24.0)
        .stroke("M12 3v10")
        .stroke("M8 9.5l4 4l4-4")
        .stroke("M4 15v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4")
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
        ("front", FRONT.clone()),
        ("back", BACK.clone()),
        ("group", GROUP.clone()),
        ("inspector", INSPECTOR.clone()),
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
        ("pencil", PENCIL.clone()),
        ("move in", MOVE_IN.clone()),
    ]
}
