//! Draws every canvas of every corpus document.
//!
//! This is not a test of what the pictures look like. It holds the floor
//! under that: any document, ours or OmniGraffle's or a hostile one, becomes
//! a well-formed display list, a well-formed SVG and a PNG, without a panic.

use std::path::Path;

use diagrand_corpus::{hostile_documents, installed_documents, repository_documents};
use diagrand_format::graffle::read_graffle_file;
use diagrand_model::Document;
use diagrand_render::{
    Colors, DocumentImages, Item, Options, ShapeText, build_with, paint, to_svg,
};

/// Draws each canvas of one document. Returns how many canvases, and how
/// many items their display lists held.
fn draw(path: &Path, text: &mut ShapeText) -> (usize, usize) {
    let file =
        read_graffle_file(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let Ok(loaded) = Document::from_plist(&file.data) else {
        // Not a document the model reads; nothing to draw.
        return (0, 0);
    };
    let mut items = 0;
    let mut drawn_images = 0;
    let options = Options {
        colors: Colors::of(&loaded.document),
        ..Options::default()
    };
    for canvas in &loaded.document.canvases {
        let name = format!("{} / {}", path.display(), canvas.name);
        let mut images = DocumentImages::new(&file.resources);
        let list = build_with(canvas, &options, text, &mut images);
        assert!(list.is_balanced(), "{name}: pushes and pops do not match");
        assert!(
            list.area.width() > 0.0 && list.area.height() > 0.0,
            "{name}: the picture has no area: {:?}",
            list.area
        );
        for item in &list.items {
            let (path, transform) = match item {
                Item::Fill {
                    path, transform, ..
                }
                | Item::Stroke {
                    path, transform, ..
                }
                | Item::PushClip { path, transform } => (path, transform),
                Item::PushShadow { blur, offset, .. } => {
                    assert!(blur.is_finite() && offset.x.is_finite() && offset.y.is_finite());
                    continue;
                }
                Item::Pop => continue,
                Item::Image {
                    rect, transform, ..
                } => {
                    assert!(rect.is_finite() && transform.is_finite(), "{name}");
                    drawn_images += 1;
                    continue;
                }
                Item::Glyphs(run) => {
                    assert!(
                        run.transform.is_finite(),
                        "{name}: a transform is not finite"
                    );
                    continue;
                }
            };
            assert!(transform.is_finite(), "{name}: a transform is not finite");
            assert!(path.is_finite(), "{name}: a path is not finite");
        }
        items += list.items.len();

        let svg = to_svg(&list);
        assert!(
            svg.starts_with("<svg ") && svg.ends_with("</svg>\n"),
            "{name}"
        );
        assert_eq!(
            svg.matches("<g ").count(),
            svg.matches("</g>").count(),
            "{name}: groups in the SVG do not close"
        );
        // Text from a document is written into the SVG, so the SVG must
        // hold nothing that could end an element early or act on a terminal.
        assert!(
            !svg.chars().any(|c| c.is_control() && c != '\n'),
            "{name}: a control character reached the SVG"
        );

        // Small, so that the whole corpus is painted in a few seconds; the
        // large canvases are scaled down to fit.
        let longest = list.area.width().max(list.area.height());
        let scale = (300.0 / longest).min(1.0);
        let picture = paint(&list, scale).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(
            picture.premultiplied_rgba().len(),
            picture.width() as usize * picture.height() as usize * 4,
            "{name}"
        );
    }
    if drawn_images > 0 {
        eprintln!("{}: {drawn_images} images drawn", path.display());
    }
    (loaded.document.canvases.len(), items)
}

#[test]
fn draws_the_repository_documents() {
    let mut text = ShapeText::with_system_fonts();
    for path in repository_documents() {
        let (canvases, items) = draw(&path, &mut text);
        assert!(canvases > 0 && items > 0, "{}", path.display());
    }
}

#[test]
fn draws_hostile_documents_without_harm() {
    let mut text = ShapeText::with_system_fonts();
    for path in hostile_documents() {
        draw(&path, &mut text);
    }
}

#[test]
fn draws_the_documents_shipped_with_omnigraffle() {
    let mut canvases = 0;
    let mut items = 0;
    let mut text = ShapeText::with_system_fonts();
    for path in installed_documents() {
        let (more_canvases, more_items) = draw(&path, &mut text);
        canvases += more_canvases;
        items += more_items;
    }
    eprintln!("drew {canvases} canvases, {items} items");
    for (requested, family) in text.substitutions() {
        eprintln!("font {requested} was not found; {family} was used");
    }
}
