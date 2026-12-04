//! Scores Diagrand's pictures against OmniGraffle's.
//!
//! Two of the three pictures are of OmniGraffle's own shapes and arrowheads,
//! and are not kept in the repository: the copies that carry them are under
//! `corpus/local/`, on the machine where they were made, and their tests
//! pass without them elsewhere.
//!
//! A flat document saved by OmniGraffle carries a picture of its first
//! canvas. The probes in `corpus/probes/` were written by Diagrand, opened in
//! OmniGraffle and saved, so each copy holds OmniGraffle's own drawing of
//! shapes whose names and places are known. Here Diagrand draws the same
//! canvas at the same size, the two are laid over each other, and every
//! graphic is scored by how much of its ink the two pictures share.
//!
//! The score of a graphic is the area both pictures paint, divided by the
//! area either paints, within the graphic's own patch of the canvas: 1 for
//! the same silhouette, 0 for nothing in common. Diagrand's outlines are its
//! own drawings, so the drawn shapes are not expected to reach 1, and need
//! not: the aim is to be close to OmniGraffle, not identical. Thin lines
//! score low for being a fraction of a pixel out, which nobody would see.
//!
//! So the floors below are not targets. They are a little under what is
//! reached today, and are there to catch a change that makes something
//! look plainly different. Run with `--nocapture` for the whole table.

use std::path::Path;

use diagrand_corpus::{local_document, repository_document};
use diagrand_format::graffle::read_graffle_file;
use diagrand_geom::Frame;
use diagrand_model::{Canvas, Document, GraphicKind};
use diagrand_render::{NoText, Options, build, paint};

/// A picture as a grid of "is there ink here".
struct Ink {
    width: usize,
    height: usize,
    marks: Vec<bool>,
}

impl Ink {
    /// Ink is anything that is not the white of the page. The threshold is
    /// wide enough to ignore the speckle of a JPEG and narrow enough to see
    /// the pale fill of the probes' shapes.
    fn of(width: usize, height: usize, rgb: impl Iterator<Item = [u8; 3]>) -> Self {
        let marks: Vec<bool> = rgb
            .map(|pixel| pixel.iter().any(|&channel| channel < 236))
            .collect();
        assert_eq!(marks.len(), width * height);
        Self {
            width,
            height,
            marks,
        }
    }

    fn at(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.height && self.marks[y * self.width + x]
    }

    /// The smallest rectangle of pixels holding all the ink: left, top,
    /// right and bottom, the last two exclusive.
    fn extent(&self) -> (usize, usize, usize, usize) {
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..self.height {
            for x in 0..self.width {
                if self.marks[y * self.width + x] {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        assert!(x1 > x0 && y1 > y0, "the picture is blank");
        (x0, y0, x1, y1)
    }
}

/// OmniGraffle's picture of a saved document, and the canvas it shows.
fn theirs(path: &Path) -> (Ink, Canvas) {
    let file = read_graffle_file(path).unwrap();
    let preview = file.data.as_dictionary().unwrap()["!Preview"]
        .as_dictionary()
        .expect("the copy carries a picture");
    let jpeg = preview["data"].as_data().unwrap();
    let mut decoder = jpeg_decoder::Decoder::new(jpeg);
    let pixels = decoder.decode().expect("the picture is a JPEG");
    let info = decoder.info().unwrap();
    assert_eq!(info.pixel_format, jpeg_decoder::PixelFormat::RGB24);
    let ink = Ink::of(
        usize::from(info.width),
        usize::from(info.height),
        pixels.as_chunks::<3>().0.iter().copied(),
    );
    let loaded = Document::from_plist(&file.data).unwrap();
    let mut canvas = (*loaded.document.canvases[0]).clone();
    // The pictures OmniGraffle saves leave shadows out, so ours must too,
    // or the two would not even be the same size.
    let mut ids = Vec::new();
    canvas.walk(|graphic, _| ids.push(graphic.id));
    for id in ids {
        canvas.modify(id, |graphic| graphic.style.shadow.draws = false);
    }
    (ink, canvas)
}

/// Diagrand's picture of a region of a canvas, at a number of pixels to the
/// point.
fn ours(canvas: &Canvas, area: kurbo::Rect, scale: f64) -> Ink {
    let options = Options {
        text: false,
        ..Options::default()
    };
    let mut list = build(canvas, &options, &mut NoText);
    list.area = area;
    let picture = paint(&list, scale).unwrap();
    let data = picture.premultiplied_rgba();
    // The background is opaque white, so the colors are as they look.
    Ink::of(
        picture.width() as usize,
        picture.height() as usize,
        data.as_chunks::<4>().0.iter().map(|p| [p[0], p[1], p[2]]),
    )
}

/// One graphic's score.
struct Score {
    name: String,
    shared: f64,
}

/// Lays Diagrand's picture of a probe over OmniGraffle's and scores each
/// named graphic. `margin` is how far around a graphic's frame its ink may
/// reach, in points.
fn compare(path: &Path, margin: impl Fn(&diagrand_model::Graphic) -> f64) -> Vec<Score> {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let name = name.as_str();
    let (theirs, canvas) = theirs(path);

    // OmniGraffle crops its picture to the ink, with a border. Find the ink
    // in a picture of our own, and the scale and place follow from laying
    // one extent over the other.
    let size = canvas.size.expect("a probe has a fixed canvas");
    let whole = kurbo::Rect::new(0.0, 0.0, size.width, size.height);
    let rough_scale = 4.0;
    let rough = ours(&canvas, whole, rough_scale);
    let (rx0, ry0, rx1, ry1) = rough.extent();
    let (tx0, ty0, tx1, ty1) = theirs.extent();
    let ink_width = (rx1 - rx0) as f64 / rough_scale;
    let ink_height = (ry1 - ry0) as f64 / rough_scale;
    let scale = ((tx1 - tx0) as f64 / ink_width + (ty1 - ty0) as f64 / ink_height) / 2.0;
    let origin = kurbo::Point::new(
        rx0 as f64 / rough_scale - tx0 as f64 / scale,
        ry0 as f64 / rough_scale - ty0 as f64 / scale,
    );
    let area = kurbo::Rect::from_origin_size(
        origin,
        (theirs.width as f64 / scale, theirs.height as f64 / scale),
    );
    let mine = ours(&canvas, area, scale);
    // For looking at a disagreement: `FIDELITY_DUMP=/some/dir` writes
    // Diagrand's picture on the same grid of pixels as OmniGraffle's, which
    // is the JPEG under `!Preview` in the saved copy.
    if let Some(directory) = std::env::var_os("FIDELITY_DUMP") {
        let options = Options {
            text: false,
            ..Options::default()
        };
        let mut list = build(&canvas, &options, &mut NoText);
        list.area = area;
        let stem = std::path::Path::new(name).file_stem().unwrap();
        let path = std::path::Path::new(&directory)
            .join(stem)
            .with_extension("png");
        std::fs::write(path, paint(&list, scale).unwrap().into_png().unwrap()).unwrap();
    }
    eprintln!(
        "{name}: {:.2} pixels to the point; ours {}×{}, theirs {}×{}",
        scale, mine.width, mine.height, theirs.width, theirs.height
    );

    let mut scores = Vec::new();
    canvas.walk(|graphic, _| {
        if matches!(graphic.kind, GraphicKind::Group(_) | GraphicKind::Table(_)) {
            return;
        }
        let (Some(frame), Some(name)) = (Frame::of(graphic), graphic.name.clone()) else {
            return;
        };
        let reach = margin(graphic);
        let patch = kurbo::Rect::from(frame.extent()).inflate(reach, reach);
        let pixel = |point: f64, origin: f64| ((point - origin) * scale).round().max(0.0) as usize;
        let (x0, x1) = (pixel(patch.x0, origin.x), pixel(patch.x1, origin.x));
        let (y0, y1) = (pixel(patch.y0, origin.y), pixel(patch.y1, origin.y));
        let (mut both, mut either) = (0_u64, 0_u64);
        for y in y0..y1 {
            for x in x0..x1 {
                let (a, b) = (mine.at(x, y), theirs.at(x, y));
                both += u64::from(a && b);
                either += u64::from(a || b);
            }
        }
        scores.push(Score {
            name,
            shared: if either == 0 {
                1.0
            } else {
                both as f64 / either as f64
            },
        });
    });
    scores.sort_by(|a, b| a.shared.total_cmp(&b.shared));
    for score in &scores {
        eprintln!("  {:5.3}  {}", score.shared, score.name);
    }
    scores
}

fn mean(scores: &[Score]) -> f64 {
    scores.iter().map(|score| score.shared).sum::<f64>() / scores.len() as f64
}

/// Holds a table of scores to a floor for its mean and one for its worst.
fn hold(scores: &[Score], mean_floor: f64, worst_floor: f64) {
    let mean = mean(scores);
    eprintln!("mean {mean:.3}");
    assert!(mean >= mean_floor, "the mean has fallen to {mean:.3}");
    let worst = &scores[0];
    assert!(
        worst.shared >= worst_floor,
        "{} now shares only {:.3} of its ink with OmniGraffle's",
        worst.name,
        worst.shared
    );
}

#[test]
fn shapes_look_like_omnigraffles() {
    let Some(path) = local_document("shapes2.graffle") else {
        return;
    };
    let scores = compare(&path, |_| 3.0);
    assert_eq!(scores.len(), 59);
    hold(&scores, 0.9, 0.35);
}

#[test]
fn arrowheads_look_like_omnigraffles() {
    // Room for the head, which grows by a fifth of each point of width.
    let Some(path) = local_document("arrows2.graffle") else {
        return;
    };
    let scores = compare(&path, |graphic| {
        let stroke = &graphic.style.stroke;
        let width = stroke.width.max(1.0);
        7.0 * (4.0 + width) / 5.0 * stroke.head_scale.max(1.0) + width
    });
    assert_eq!(scores.len(), 70);
    hold(&scores, 0.75, 0.3);
}

#[test]
fn strokes_and_fills_look_like_omnigraffles() {
    let path = repository_document("probes/strokes2.graffle");
    let scores = compare(&path, |graphic| graphic.style.stroke.width.max(1.0) + 2.0);
    hold(&scores, 0.9, 0.5);
}

/// `probes/looks.graffle` has three shadows (every default; soft and blue;
/// sharp and black) and four swatches, a blue and a gray each with sRGB
/// named and with no space named. The pictures OmniGraffle saves in a
/// document leave shadows out, so `looks2.png` is what it exported of the
/// probe, at two pixels to the point (4 December 2026).
///
/// Ours is that picture: no pixel differed by more than 8 levels of 255
/// the day it was made, and the swatches not at all. So a shadow is drawn
/// as OmniGraffle draws it, and a color that names no space is Generic RGB.
#[test]
fn shadows_and_colors_of_no_space_look_like_omnigraffles() {
    let png = std::fs::read(repository_document("probes/looks2.png")).unwrap();
    let theirs = diagrand_render::Bitmap::decode(&png).unwrap();
    let file = read_graffle_file(repository_document("probes/looks.graffle")).unwrap();
    let loaded = Document::from_plist(&file.data).unwrap();
    let list = build(
        &loaded.document.canvases[0],
        &Options::default(),
        &mut NoText,
    );
    let ours = paint(&list, 2.0).unwrap();
    assert_eq!((ours.width(), ours.height()), (theirs.width, theirs.height));

    // The background is opaque white in both, so the colors are as they look.
    let (mut worst, mut sum) = (0_u8, 0_u64);
    for (a, b) in ours
        .premultiplied_rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(theirs.rgba.as_chunks::<4>().0)
    {
        for channel in 0..3 {
            let apart = a[channel].abs_diff(b[channel]);
            worst = worst.max(apart);
            sum += u64::from(apart);
        }
    }
    let mean = sum as f64 / (f64::from(ours.width()) * f64::from(ours.height()) * 3.0);
    eprintln!("shadows and colors: worst {worst} of 255, mean {mean:.3}");
    assert!(worst <= 16, "worst {worst}");
    assert!(mean < 0.5, "mean {mean}");

    // The middle of each swatch, in pixels: the same numbers with sRGB
    // named and with no space named.
    let at = |x: u32| {
        let pixel = ours.pixel(x, 380);
        let their = &theirs.rgba[((380 * theirs.width + x) * 4) as usize..][..3];
        (
            [pixel[0], pixel[1], pixel[2]],
            [their[0], their[1], their[2]],
        )
    };
    for (x, color) in [
        (180, [51, 153, 230]),
        (400, [61, 171, 235]),
        (620, [128, 128, 128]),
        (840, [146, 146, 146]),
    ] {
        let (mine, their) = at(x);
        assert_eq!(their, color, "OmniGraffle's, at {x}");
        for channel in 0..3 {
            assert!(mine[channel].abs_diff(color[channel]) <= 1, "ours, at {x}");
        }
    }
}
