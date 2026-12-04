//! A trial of RaTeX for Diagrand's equations (Plan/20, section 6).
//!
//! `equations-spike FILE OUT_DIR` sets each equation in FILE (blocks
//! parted by a blank line, a `%` line naming each) with RaTeX, turns
//! what RaTeX places into Diagrand's own display list, glyphs as
//! outlines, and paints it with Diagrand's renderer: a PNG for each, and
//! one of them all. It says how long each took and what failed.
//!
//! `equations-spike --limits` tries what a hostile document might hold.

use std::time::{Duration, Instant};

use diagrand_render::{Brush, DisplayList, Item, Omissions};
use kurbo::{Affine, BezPath, Rect, Shape as _, Stroke};
use ratex_font::FontId;
use ratex_types::{DisplayItem, PathCommand};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

/// Points to the em: an equation set at 24 points.
const EM: f64 = 24.0;
/// Room round each picture, in points.
const PAD: f64 = 8.0;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--limits") {
        return limits();
    }
    let (Some(file), Some(out)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: equations-spike FILE OUT_DIR | --limits");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(file).expect("the file of equations");
    std::fs::create_dir_all(out).expect("the folder for pictures");
    let mut sheet: Vec<(DisplayList, f64)> = Vec::new();
    for (number, block) in text.split("\n\n").enumerate() {
        let name: String = block
            .lines()
            .filter_map(|line| line.strip_prefix('%'))
            .map(str::trim)
            .collect();
        let latex: String = block
            .lines()
            .filter(|line| !line.starts_with('%'))
            .collect::<Vec<_>>()
            .join("\n");
        if latex.trim().is_empty() {
            continue;
        }
        let began = Instant::now();
        match set(&latex) {
            Ok((list, missing)) => {
                let took = began.elapsed();
                let size = list.area.size();
                let png = diagrand_render::to_png(&list, 2.0).expect("painted");
                let path = format!("{out}/{:02}.png", number + 1);
                std::fs::write(&path, png).expect("written");
                println!(
                    "{:2} ok   {:>7.2} ms  {:>5.0} x {:<4.0} pt  {} items{}  {name}",
                    number + 1,
                    took.as_secs_f64() * 1000.0,
                    size.width,
                    size.height,
                    list.items.len(),
                    if missing > 0 {
                        format!(", {missing} glyphs MISSING")
                    } else {
                        String::new()
                    },
                );
                let height = size.height;
                sheet.push((list, height));
            }
            Err(error) => println!("{:2} FAIL {name}: {error}", number + 1),
        }
    }
    // All of them, one under another.
    let mut all = DisplayList {
        area: Rect::ZERO,
        items: Vec::new(),
        omissions: Omissions::default(),
    };
    let (mut y, mut width) = (0.0, 0.0f64);
    for (list, height) in &sheet {
        let move_down = Affine::translate((0.0, y));
        for item in &list.items {
            if let Item::Fill {
                path,
                brush,
                transform,
            } = item
            {
                all.items.push(Item::Fill {
                    path: path.clone(),
                    brush: brush.clone(),
                    transform: move_down * *transform,
                });
            }
        }
        width = width.max(list.area.width());
        y += height;
    }
    all.area = Rect::new(0.0, 0.0, width, y);
    all.items.insert(
        0,
        Item::Fill {
            path: all.area.to_path(0.1),
            brush: Brush::Solid([255, 255, 255, 255]),
            transform: Affine::IDENTITY,
        },
    );
    let png = diagrand_render::to_png(&all, 2.0).expect("painted");
    std::fs::write(format!("{out}/all.png"), png).expect("written");
}

/// One equation, set by RaTeX and turned into a display list of
/// Diagrand's, on white; and how many glyphs no font had.
fn set(latex: &str) -> Result<(DisplayList, usize), String> {
    let nodes = ratex_parser::parse(latex).map_err(|error| error.to_string())?;
    let layout = ratex_layout::layout(&nodes, &ratex_layout::LayoutOptions::default());
    ratex_layout::validate_layout(&layout)?;
    let placed = ratex_layout::to_display_list(&layout);
    let width = placed.width * EM + 2.0 * PAD;
    let height = (placed.height + placed.depth) * EM + 2.0 * PAD;
    let area = Rect::new(0.0, 0.0, width, height);
    let mut items = vec![Item::Fill {
        path: area.to_path(0.1),
        brush: Brush::Solid([255, 255, 255, 255]),
        transform: Affine::IDENTITY,
    }];
    // From RaTeX's ems, y down from the top, to points.
    let place = Affine::translate((PAD, PAD)) * Affine::scale(EM);
    let mut missing = 0;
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
                Some(outline) => items.push(Item::Fill {
                    path: outline,
                    brush: brush(color),
                    // The outline is in ems, y up; set at its baseline.
                    transform: place
                        * Affine::translate((*x, *y))
                        * Affine::scale_non_uniform(*scale, -*scale),
                }),
                None => missing += 1,
            },
            DisplayItem::Line {
                x,
                y,
                width,
                thickness,
                color,
                ..
            } => items.push(Item::Fill {
                path: Rect::new(*x, y - thickness / 2.0, x + width, y + thickness / 2.0)
                    .to_path(0.001),
                brush: brush(color),
                transform: place,
            }),
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => items.push(Item::Fill {
                path: Rect::new(*x, *y, x + width, y + height).to_path(0.001),
                brush: brush(color),
                transform: place,
            }),
            DisplayItem::Path {
                x,
                y,
                commands,
                fill,
                color,
            } => {
                let path = path_of(commands);
                let transform = place * Affine::translate((*x, *y));
                items.push(if *fill {
                    Item::Fill {
                        path,
                        brush: brush(color),
                        transform,
                    }
                } else {
                    Item::Stroke {
                        path,
                        stroke: Stroke::new(0.04),
                        brush: brush(color),
                        transform,
                    }
                });
            }
        }
    }
    Ok((
        DisplayList {
            area,
            items,
            omissions: Omissions::default(),
        },
        missing,
    ))
}

fn brush(color: &ratex_types::Color) -> Brush {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Brush::Solid([byte(color.r), byte(color.g), byte(color.b), byte(color.a)])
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

/// A glyph of KaTeX's fonts as an outline in ems, y up.
fn glyph(font: &str, char_code: u32) -> Option<BezPath> {
    let id = FontId::parse(font).unwrap_or(FontId::MainRegular);
    let bytes = ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{}.ttf", id.as_str()))?;
    let font = FontRef::new(&bytes).ok()?;
    let ch = ratex_font::katex_ttf_glyph_char(id, char_code);
    let glyph_id = font.charmap().map(ch)?;
    let outline = font.outline_glyphs().get(glyph_id)?;
    let mut pen = Pen(BezPath::new());
    outline
        .draw(DrawSettings::unhinted(Size::new(1.0), LocationRef::default()), &mut pen)
        .ok()?;
    Some(pen.0)
}

struct Pen(BezPath);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((f64::from(x), f64::from(y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((f64::from(x), f64::from(y)));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0
            .quad_to((f64::from(cx0), f64::from(cy0)), (f64::from(x), f64::from(y)));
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

/// What a hostile document might hold, each set in a thread of its own
/// and given ten seconds.
fn limits() {
    let deep_braces = format!("{}x{}", "{".repeat(10_000), "}".repeat(10_000));
    let deep_fractions = "\\frac{1}{".repeat(500) + "x" + &"}".repeat(500);
    let long = "x+".repeat(200_000) + "x";
    let many_sub = "x_".repeat(5_000) + "x";
    let cases: Vec<(&str, String)> = vec![
        ("a macro that calls itself", r"\def\a{\a}\a".to_owned()),
        ("a macro that doubles", r"\def\a{\a\a}\a".to_owned()),
        (
            "macros nested to double ten times",
            r"\def\a{xx}\def\b{\a\a}\def\c{\b\b}\def\d{\c\c}\def\e{\d\d}\def\f{\e\e}\def\g{\f\f}\def\h{\g\g}\def\i{\h\h}\def\j{\i\i}\j".to_owned(),
        ),
        ("newcommand that calls itself", r"\newcommand{\a}{\a}\a".to_owned()),
        ("ten thousand braces deep", deep_braces),
        ("five hundred fractions deep", deep_fractions),
        ("four hundred thousand characters", long),
        ("five thousand subscripts", many_sub),
        ("a rule a million ems wide", r"\rule{1000000em}{1000000em}".to_owned()),
        ("a space a million ems wide", r"x\hspace{1000000em}x".to_owned()),
        ("a huge dashed array", r"\begin{array}{:c:}x\\[100000em]x\end{array}".to_owned()),
        ("a stretched delimiter", r"\left(\rule{1pt}{100000em}\right)".to_owned()),
        ("an unknown command", r"\nosuchcommand{x}".to_owned()),
        ("braces that do not close", r"\frac{1}{".to_owned()),
        ("a file, asked for", r"\input{/etc/passwd}".to_owned()),
        ("a link", r"\href{javascript:alert(1)}{x}".to_owned()),
        ("a color by name", r"\color{red}{x}".to_owned()),
    ];
    for (name, latex) in cases {
        let (send, hear) = std::sync::mpsc::channel();
        let began = Instant::now();
        std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn(move || {
                let answer = set(&latex).map(|(list, missing)| (list.items.len(), missing, list.area));
                let _ = send.send(answer);
            })
            .expect("a thread");
        match hear.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok((items, missing, area))) => println!(
                "{:>9.2} ms  set: {items} items, {missing} missing, {:.0} x {:.0} pt  {name}",
                began.elapsed().as_secs_f64() * 1000.0,
                area.width(),
                area.height(),
            ),
            Ok(Err(error)) => println!(
                "{:>9.2} ms  refused: {}  {name}",
                began.elapsed().as_secs_f64() * 1000.0,
                error.chars().take(90).collect::<String>()
            ),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                println!("  > 10 s    STILL RUNNING  {name}");
            }
            Err(_) => println!(
                "{:>9.2} ms  PANICKED  {name}",
                began.elapsed().as_secs_f64() * 1000.0
            ),
        }
    }
}
