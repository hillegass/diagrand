//! The window's icons: our own drawings, each a few paths on a grid of 24.
//!
//! None is taken from any other program or from any set of icons. They are
//! the plainest pictures of what each stands for: an arrow for choosing, a
//! box and a circle for shapes, a line with a head for lines, a letter for
//! words. Each is drawn to be painted in one colour at about 18 pixels.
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

/// Every icon, by name: for the picture that shows them all.
#[cfg(test)]
pub(crate) fn all() -> Vec<(&'static str, Arc<Glyph>)> {
    vec![
        ("sidebar", SIDEBAR.clone()),
        ("select", SELECT.clone()),
        ("shape", SHAPE.clone()),
        ("line", LINE.clone()),
        ("text", TEXT.clone()),
        ("front", FRONT.clone()),
        ("back", BACK.clone()),
        ("group", GROUP.clone()),
        ("inspector", INSPECTOR.clone()),
        ("zoom out", ZOOM_OUT.clone()),
        ("zoom in", ZOOM_IN.clone()),
        ("actual", ACTUAL.clone()),
        ("add", ADD.clone()),
    ]
}
