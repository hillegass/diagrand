//! A shape's words drawn as an equation (`Shape::equation`; Plan/20,
//! section 6).
//!
//! The equation goes where the words would: in the shape's room for words,
//! less its padding, aligned across as its first paragraph is and placed
//! up or down as its words are, turned with the shape but never mirrored,
//! in the size and color of its first character. It needs no font of the
//! machine's, so it is drawn whatever paints the words, and looks the same
//! everywhere.

use diagrand_geom::Frame;
use diagrand_model::{Alignment, Graphic, Rect, Shape, TextFit, VerticalPlacement};
use diagrand_text::attributed;
use diagrand_text::rtf;
use diagrand_text::shape::{Setting, setting};
use kurbo::{Affine, Shape as _, Stroke};

use crate::display::{Brush, Item};

/// What came of drawing a shape's words as an equation.
pub(crate) enum Drawn {
    /// It was drawn; with how many characters no font had.
    Equation { missing: usize },
    /// It could not be set, and its words are to be drawn instead, as
    /// LaTeX that cannot be read never draws nothing.
    Words,
}

/// Draws the words of a shape marked as an equation, as one.
pub(crate) fn draw(
    graphic: &Graphic,
    shape: &Shape,
    text_area: &Rect,
    frame: &Frame,
    items: &mut Vec<Item>,
) -> Drawn {
    let Some(source) = shape.text.rtf.as_deref() else {
        return Drawn::Equation { missing: 0 };
    };
    let rich = rtf::read_shared(source);
    let words = &rich.attributed;
    if words.text.trim().is_empty() {
        return Drawn::Equation { missing: 0 };
    }
    // The room for words is the outline's, and is mirrored with it.
    let bounds = &frame.bounds;
    let mut area = *text_area;
    if frame.flipped_horizontally {
        area.x = bounds.x + bounds.max_x() - area.max_x();
    }
    if frame.flipped_vertically {
        area.y = bounds.y + bounds.max_y() - area.max_y();
    }
    let Setting { inner, options } = setting(graphic, shape, &area);
    let first = words.runs.first().map(|run| &run.attributes);
    let size = first
        .and_then(|first| first.size)
        .unwrap_or(options.default_size);
    let color = first
        .and_then(|first| first.color.as_ref())
        .map(|color| color.to_srgb())
        .unwrap_or(options.default_color)
        .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
    let Ok(equation) = diagrand_math::set(&words.text, size, color) else {
        return Drawn::Words;
    };

    // Across as the first paragraph says; one that says nothing, as the
    // shape does, and in the middle unless the shape says left or right:
    // an equation is centred, as TeX sets one on a line of its own.
    let across = match words.paragraphs.first().map(|p| p.attributes.alignment) {
        Some(attributed::Alignment::Left) => Alignment::Left,
        Some(attributed::Alignment::Right) => Alignment::Right,
        Some(attributed::Alignment::Center | attributed::Alignment::Justified) => Alignment::Center,
        Some(attributed::Alignment::Natural) | None => shape.text.alignment,
    };
    let x = match across {
        Alignment::Left => inner.x,
        Alignment::Right => inner.max_x() - equation.width,
        _ => inner.x + (inner.width - equation.width) / 2.0,
    };
    let y = match shape.text_placement {
        VerticalPlacement::Top => inner.y,
        VerticalPlacement::Bottom => inner.max_y() - equation.height(),
        VerticalPlacement::Middle | VerticalPlacement::Other(_) => {
            inner.y + (inner.height - equation.height()) / 2.0
        }
    };
    let turned = Frame {
        flipped_horizontally: false,
        flipped_vertically: false,
        ..*frame
    }
    .to_canvas();
    let transform = turned * Affine::translate((x, y));

    let clipped = shape.text_fit == TextFit::Clip;
    if clipped {
        items.push(Item::PushClip {
            path: kurbo::Rect::from(*bounds).to_path(0.1),
            transform: turned,
        });
    }
    for part in &equation.parts {
        let brush = Brush::Solid(part.color);
        items.push(match part.stroke {
            None => Item::Fill {
                path: part.path.clone(),
                brush,
                transform,
            },
            Some(width) => Item::Stroke {
                path: part.path.clone(),
                stroke: Stroke::new(width),
                brush,
                transform,
            },
        });
    }
    if clipped {
        items.push(Item::Pop);
    }
    Drawn::Equation {
        missing: equation.missing,
    }
}
