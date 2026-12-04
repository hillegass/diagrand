//! Equations: LaTeX mathematics set as TeX sets it, as outlines to draw.
//!
//! A shape marked as an equation has its words taken as LaTeX
//! (`Shape::equation`; Plan/20, section 6). They are set by RaTeX, an
//! engine after KaTeX, with KaTeX's fonts, which come with the program, so
//! an equation looks the same on every machine. What RaTeX places, glyphs,
//! rules and paths, is turned here into outlines, so that whatever draws a
//! picture (the window, PNG, SVG, PDF) draws an equation with no more work
//! and no font to embed.
//!
//! A document is data, and an equation in one may be hostile. RaTeX holds
//! itself to limits (a thousand expansions of macros, groups 32 deep, so
//! much work of layout), refuses what reads a file, and draws a link as
//! its words; [`set`] adds what it lacks: a limit on the length of the
//! source and on the size of what is set, and a guard against a fault of
//! its own.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use kurbo::{Affine, BezPath, Rect, Shape as _};
use ratex_font::FontId;
use ratex_types::{DisplayItem, PathCommand};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

/// The longest source that is set, in bytes. Longer is refused at once:
/// RaTeX's own limits hold, but 400,000 characters took a seventh of a
/// second to be refused by them, every time the shape was drawn.
pub const MAX_SOURCE: usize = 20_000;

/// The widest or tallest equation that is set, in ems. RaTeX limits how
/// much it does but not how large it is: `\rule{1000000em}{1em}` is set at
/// once, a million ems wide. A page of mathematics is some 50 ems wide.
pub const MAX_EMS: f64 = 1_000.0;

/// An equation as it is drawn: its parts placed from the top left of its
/// box, in points, y down.
#[derive(Debug, Clone, PartialEq)]
pub struct Equation {
    pub width: f64,
    /// How far it reaches above its baseline.
    pub ascent: f64,
    /// How far it reaches below its baseline.
    pub descent: f64,
    pub parts: Vec<Part>,
    /// How many characters no font of the program's had (words in a script
    /// KaTeX's fonts lack, such as Cyrillic): they take their room and are
    /// not drawn.
    pub missing: usize,
}

impl Equation {
    /// How tall its box is.
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

/// One part of an equation: an outline, filled or stroked.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub path: BezPath,
    /// Its color, as sRGB with alpha.
    pub color: [u8; 4],
    /// `None` fills the outline; `Some(width)` strokes it so wide, in
    /// points.
    pub stroke: Option<f64>,
}

/// Why an equation was not set.
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    /// The LaTeX could not be read, or asked for more than RaTeX allows:
    /// what it said.
    Unreadable(String),
    /// The source is longer than [`MAX_SOURCE`].
    TooLong,
    /// What it sets is larger than [`MAX_EMS`] each way.
    TooLarge,
    /// The engine failed in a way of its own.
    Failed,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(said) => write!(f, "{said}"),
            Self::TooLong => write!(f, "longer than {MAX_SOURCE} characters"),
            Self::TooLarge => write!(f, "larger than {MAX_EMS} ems"),
            Self::Failed => write!(f, "the engine could not set it"),
        }
    }
}

/// How many equations are kept on each thread before all are forgotten.
const REMEMBERED: usize = 256;

type Key = (String, u64, [u8; 4]);

/// Sets `latex` at `size` points to the em, in `color` where it does not
/// say another. Dollar signs round the whole are taken off. The same
/// equation set again on the same thread is shared: every drawing of a
/// canvas sets each of its equations.
pub fn set(latex: &str, size: f64, color: [u8; 4]) -> Result<Arc<Equation>, Refusal> {
    thread_local! {
        static SET: RefCell<HashMap<Key, Result<Arc<Equation>, Refusal>>> =
            RefCell::new(HashMap::new());
    }
    if latex.len() > MAX_SOURCE {
        return Err(Refusal::TooLong);
    }
    let size = if size.is_finite() && size > 0.0 {
        size
    } else {
        12.0
    };
    let key = (latex.to_owned(), size.to_bits(), color);
    if let Some(done) = SET.with(|set| set.borrow().get(&key).cloned()) {
        return done;
    }
    let done = set_anew(latex, size, color).map(Arc::new);
    SET.with(|set| {
        let mut set = set.borrow_mut();
        if set.len() >= REMEMBERED {
            set.clear();
        }
        set.insert(key, done.clone());
    });
    done
}

fn set_anew(latex: &str, size: f64, color: [u8; 4]) -> Result<Equation, Refusal> {
    let [red, green, blue, alpha] = color.map(|byte| f32::from(byte) / 255.0);
    let options = ratex_layout::LayoutOptions {
        color: ratex_types::Color {
            r: red,
            g: green,
            b: blue,
            a: alpha,
        },
        ..ratex_layout::LayoutOptions::default()
    };
    // RaTeX is young, and a document may be hostile: a fault of its own is
    // a refusal, not the end of the program.
    let placed = std::panic::catch_unwind(|| {
        let nodes =
            ratex_parser::parse(latex).map_err(|error| Refusal::Unreadable(error.to_string()))?;
        let layout = ratex_layout::layout(&nodes, &options);
        ratex_layout::validate_layout(&layout).map_err(Refusal::Unreadable)?;
        Ok(ratex_layout::to_display_list(&layout))
    })
    .map_err(|_| Refusal::Failed)??;

    let reasonable = |ems: f64| ems.is_finite() && ems.abs() <= MAX_EMS;
    if !reasonable(placed.width) || !reasonable(placed.height) || !reasonable(placed.depth) {
        return Err(Refusal::TooLarge);
    }
    let mut parts = Vec::with_capacity(placed.items.len());
    let mut missing = 0;
    // RaTeX places in ems from the top left, y down.
    let to_points = Affine::scale(size);
    let paint = |color: &ratex_types::Color| {
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        [byte(color.r), byte(color.g), byte(color.b), byte(color.a)]
    };
    for item in &placed.items {
        match item {
            DisplayItem::GlyphPath {
                x,
                y,
                scale,
                font,
                char_code,
                color,
            } => match glyph(font, *char_code) {
                // A glyph's outline is in ems, y up, from its baseline.
                Some(outline) => parts.push(Part {
                    path: to_points
                        * Affine::translate((*x, *y))
                        * Affine::scale_non_uniform(*scale, -*scale)
                        * outline,
                    color: paint(color),
                    stroke: None,
                }),
                None => missing += 1,
            },
            // A rule, given by the middle of its thickness.
            DisplayItem::Line {
                x,
                y,
                width,
                thickness,
                color,
                ..
            } => parts.push(Part {
                path: to_points
                    * Rect::new(*x, y - thickness / 2.0, x + width, y + thickness / 2.0)
                        .to_path(0.0001),
                color: paint(color),
                stroke: None,
            }),
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => parts.push(Part {
                path: to_points * Rect::new(*x, *y, x + width, y + height).to_path(0.0001),
                color: paint(color),
                stroke: None,
            }),
            DisplayItem::Path {
                x,
                y,
                commands,
                fill,
                color,
            } => parts.push(Part {
                path: to_points * Affine::translate((*x, *y)) * path_of(commands),
                color: paint(color),
                // RaTeX strokes such a path a twenty-fifth of an em wide.
                stroke: (!fill).then_some(0.04 * size),
            }),
        }
    }
    Ok(Equation {
        width: placed.width * size,
        ascent: placed.height * size,
        descent: placed.depth * size,
        parts,
        missing,
    })
}

fn path_of(commands: &[PathCommand]) -> BezPath {
    let mut path = BezPath::new();
    for command in commands {
        match *command {
            PathCommand::MoveTo { x, y } => path.move_to((x, y)),
            PathCommand::LineTo { x, y } => path.line_to((x, y)),
            PathCommand::QuadTo { x1, y1, x, y } => path.quad_to((x1, y1), (x, y)),
            PathCommand::CubicTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => path.curve_to((x1, y1), (x2, y2), (x, y)),
            PathCommand::Close => path.close_path(),
        }
    }
    path
}

/// KaTeX's fonts, each read once.
fn fonts() -> &'static HashMap<FontId, FontRef<'static>> {
    static FONTS: OnceLock<HashMap<FontId, FontRef<'static>>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut fonts = HashMap::new();
        for id in [
            FontId::AmsRegular,
            FontId::CaligraphicRegular,
            FontId::FrakturRegular,
            FontId::FrakturBold,
            FontId::MainBold,
            FontId::MainBoldItalic,
            FontId::MainItalic,
            FontId::MainRegular,
            FontId::MathBoldItalic,
            FontId::MathItalic,
            FontId::SansSerifBold,
            FontId::SansSerifItalic,
            FontId::SansSerifRegular,
            FontId::ScriptRegular,
            FontId::Size1Regular,
            FontId::Size2Regular,
            FontId::Size3Regular,
            FontId::Size4Regular,
            FontId::TypewriterRegular,
        ] {
            let name = format!("KaTeX_{}.ttf", id.as_str());
            if let Some(std::borrow::Cow::Borrowed(bytes)) = ratex_katex_fonts::ttf_bytes(&name)
                && let Ok(font) = FontRef::new(bytes)
            {
                fonts.insert(id, font);
            }
        }
        fonts
    })
}

/// A glyph of KaTeX's fonts as an outline in ems, y up from its baseline.
fn glyph(font: &str, char_code: u32) -> Option<BezPath> {
    let id = FontId::parse(font).unwrap_or(FontId::MainRegular);
    let font = fonts().get(&id)?;
    let ch = ratex_font::katex_ttf_glyph_char(id, char_code);
    let glyph_id = font.charmap().map(ch)?;
    let outline = font.outline_glyphs().get(glyph_id)?;
    let mut pen = Pen(BezPath::new());
    outline
        .draw(
            DrawSettings::unhinted(Size::new(1.0), LocationRef::default()),
            &mut pen,
        )
        .ok()?;
    Some(pen.0)
}

/// Collects an outline as a path.
struct Pen(BezPath);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((f64::from(x), f64::from(y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((f64::from(x), f64::from(y)));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to(
            (f64::from(cx0), f64::from(cy0)),
            (f64::from(x), f64::from(y)),
        );
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.curve_to(
            (f64::from(cx0), f64::from(cy0)),
            (f64::from(cx1), f64::from(cy1)),
            (f64::from(x), f64::from(y)),
        );
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: [u8; 4] = [0, 0, 0, 255];

    /// Every example in `Plan/equations.txt` is set, with every glyph.
    #[test]
    fn the_examples_are_set() {
        let examples = include_str!("../../../Plan/equations.txt");
        let mut count = 0;
        for block in examples.split("\n\n") {
            let latex: String = block
                .lines()
                .filter(|line| !line.starts_with('%'))
                .collect();
            if latex.trim().is_empty() {
                continue;
            }
            let equation = set(&latex, 24.0, BLACK).unwrap_or_else(|why| panic!("{latex}: {why}"));
            assert_eq!(equation.missing, 0, "{latex}");
            assert!(!equation.parts.is_empty(), "{latex}");
            assert!(equation.width > 0.0 && equation.height() > 0.0, "{latex}");
            count += 1;
        }
        assert!(count >= 20, "{count}");
    }

    /// Set at a size, an equation is that much larger; the dollar signs
    /// are taken off; the color is given where the LaTeX gives none.
    #[test]
    fn an_equation_is_set_at_its_size_and_in_its_color() {
        let small = set("E = mc^2", 12.0, BLACK).unwrap();
        let large = set("$E = mc^2$", 24.0, BLACK).unwrap();
        assert!((large.width - 2.0 * small.width).abs() < 1e-6);
        assert!((large.ascent - 2.0 * small.ascent).abs() < 1e-6);
        let red = set("x", 12.0, [200, 0, 0, 255]).unwrap();
        assert!(red.parts.iter().all(|part| part.color == [200, 0, 0, 255]));
        let blue = set(r"\color{blue}x", 12.0, [200, 0, 0, 255]).unwrap();
        assert!(blue.parts.iter().all(|part| part.color[2] > part.color[0]));
        // Its parts lie within its box, near enough.
        let bounds = large
            .parts
            .iter()
            .map(|part| part.path.bounding_box())
            .reduce(|a, b| a.union(b))
            .unwrap();
        assert!(
            bounds.x0 >= -1.0 && bounds.x1 <= large.width + 1.0,
            "{bounds:?}"
        );
        assert!(
            bounds.y0 >= -1.0 && bounds.y1 <= large.height() + 1.0,
            "{bounds:?}"
        );
    }

    /// What a hostile document might hold is refused or contained, and
    /// quickly: nothing hangs and nothing is read.
    #[test]
    fn what_a_hostile_document_might_hold_is_refused_quickly() {
        let began = std::time::Instant::now();
        let refused = |latex: &str| set(latex, 12.0, BLACK).is_err();
        assert!(refused(r"\def\a{\a}\a"), "a macro that calls itself");
        assert!(refused(r"\def\a{\a\a}\a"), "a macro that doubles");
        assert!(refused(r"\newcommand{\a}{\a}\a"));
        assert!(refused(&format!(
            "{}x{}",
            "{".repeat(10_000),
            "}".repeat(10_000)
        )));
        assert!(refused(
            &("\\frac{1}{".repeat(500) + "x" + &"}".repeat(500))
        ));
        assert_eq!(
            set(&"x+".repeat(200_000), 12.0, BLACK),
            Err(Refusal::TooLong)
        );
        assert_eq!(
            set(r"\rule{1000000em}{1em}", 12.0, BLACK),
            Err(Refusal::TooLarge)
        );
        assert_eq!(
            set(r"x\hspace{1000000em}x", 12.0, BLACK),
            Err(Refusal::TooLarge)
        );
        assert!(refused(r"\input{/etc/passwd}"), "nothing is read");
        assert!(refused(r"\frac{1}{"));
        assert!(refused(r"\nosuchcommand"));
        // A link is its words, underlined, and nothing else: no address
        // is kept or followed.
        let link = set(r"\href{https://example.com}{x}", 12.0, BLACK).unwrap();
        assert_eq!(link.parts.len(), 2);
        assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
    }

    /// Words in a script KaTeX's fonts lack take their room and are said to
    /// be missing.
    #[test]
    fn characters_no_font_has_are_counted() {
        let equation = set(r"\text{сила}", 12.0, BLACK).unwrap();
        assert_eq!(equation.missing, 4);
    }
}
