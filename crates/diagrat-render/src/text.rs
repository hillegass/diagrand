//! Where text enters a picture.
//!
//! Laying text out needs fonts, and finding fonts needs the machine the
//! program runs on. The builder of display lists does not: it asks a
//! [`TextPainter`] to add the text of each shape, and is given one that knows
//! how. Tests of everything but text pass [`NoText`].

use std::collections::BTreeMap;

use diagrat_geom::Frame;
use diagrat_model::{Alignment, Graphic, Rect, Shape, TextFit, VerticalPlacement};
use diagrat_text::layout::{Fonts, LayoutOptions};
use diagrat_text::rtf;
use kurbo::{Affine, Point, Shape as _};

use crate::display::{Brush, Glyph, GlyphRun, Item};

/// Adds the text of a shape to a display list.
pub trait TextPainter {
    /// Adds the items that draw a shape's text, and says whether it could.
    /// `text_area` is where the shape wants its text, before the shape is
    /// turned; `frame` says how it is turned. A shape with no text is drawn
    /// by adding nothing.
    fn paint(
        &mut self,
        graphic: &Graphic,
        shape: &Shape,
        text_area: &Rect,
        frame: &Frame,
        items: &mut Vec<Item>,
    ) -> bool;
}

/// Draws no text.
pub struct NoText;

impl TextPainter for NoText {
    fn paint(
        &mut self,
        _: &Graphic,
        shape: &Shape,
        _: &Rect,
        _: &Frame,
        _: &mut Vec<Item>,
    ) -> bool {
        shape.text.rtf.is_none()
    }
}

/// Sets the text of shapes with the fonts of the machine it runs on.
pub struct ShapeText {
    fonts: Fonts,
    substitutions: BTreeMap<String, String>,
}

impl ShapeText {
    /// A painter that uses the fonts installed on this machine.
    pub fn with_system_fonts() -> Self {
        Self::new(Fonts::system())
    }

    pub fn new(fonts: Fonts) -> Self {
        Self {
            fonts,
            substitutions: BTreeMap::new(),
        }
    }

    /// The fonts that text asked for and this machine does not have, each
    /// with the family that was used in its place.
    pub fn substitutions(&self) -> impl Iterator<Item = (&str, &str)> {
        self.substitutions
            .iter()
            .map(|(requested, family)| (requested.as_str(), family.as_str()))
    }
}

impl TextPainter for ShapeText {
    fn paint(
        &mut self,
        graphic: &Graphic,
        shape: &Shape,
        text_area: &Rect,
        frame: &Frame,
        items: &mut Vec<Item>,
    ) -> bool {
        let Some(source) = shape.text.rtf.as_deref() else {
            return true;
        };
        let rich = rtf::read_attributed(source);
        if rich.attributed.text.is_empty() {
            return true;
        }

        // The text area belongs to the outline, so it is mirrored with it.
        // The text itself is only turned: mirrored writing cannot be read.
        let bounds = &frame.bounds;
        let mut area = *text_area;
        if frame.flipped_horizontally {
            area.x = bounds.x + bounds.max_x() - area.max_x();
        }
        if frame.flipped_vertically {
            area.y = bounds.y + bounds.max_y() - area.max_y();
        }
        let side = shape.text.side_padding.max(0.0);
        let vertical = shape.text.vertical_padding.max(0.0);
        let inner = Rect::new(
            area.x + side,
            area.y + vertical,
            (area.width - 2.0 * side).max(0.0),
            (area.height - 2.0 * vertical).max(0.0),
        );

        let alignment = match shape.text.alignment {
            Alignment::Left => diagrat_text::attributed::Alignment::Left,
            Alignment::Right => diagrat_text::attributed::Alignment::Right,
            Alignment::Justified => diagrat_text::attributed::Alignment::Justified,
            Alignment::Center | Alignment::Other(_) => diagrat_text::attributed::Alignment::Center,
        };
        let options = LayoutOptions {
            max_width: shape.wraps.then_some(inner.width),
            default_font: graphic.font.effective_font().to_owned(),
            default_size: graphic.font.effective_size(),
            default_color: [0.0, 0.0, 0.0, 1.0],
            default_alignment: alignment,
        };
        let layout = self.fonts.layout(&rich.attributed, &options);
        for substitution in &layout.substitutions {
            self.substitutions
                .entry(substitution.requested.clone())
                .or_insert_with(|| substitution.family.clone());
        }

        // Text that wraps is set in a box as wide as the area. Text that
        // does not is as wide as it is, and the whole of it is placed.
        let x = match options.max_width {
            Some(_) => inner.x,
            None => match alignment {
                diagrat_text::attributed::Alignment::Left
                | diagrat_text::attributed::Alignment::Justified => inner.x,
                diagrat_text::attributed::Alignment::Right => inner.max_x() - layout.width,
                _ => inner.x + (inner.width - layout.width) / 2.0,
            },
        };
        let y = match shape.text_placement {
            VerticalPlacement::Top => inner.y,
            VerticalPlacement::Bottom => inner.max_y() - layout.height,
            VerticalPlacement::Middle | VerticalPlacement::Other(_) => {
                inner.y + (inner.height - layout.height) / 2.0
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
        for run in layout.runs {
            let color = run
                .color
                .map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
            for decoration in [run.underline, run.strikethrough].into_iter().flatten() {
                let line = kurbo::Rect::new(
                    run.x,
                    decoration.y,
                    run.x + run.advance,
                    decoration.y + decoration.thickness,
                );
                items.push(Item::Fill {
                    path: line.to_path(0.1),
                    brush: Brush::Solid(color),
                    transform,
                });
            }
            if run.glyphs.is_empty() {
                continue;
            }
            items.push(Item::Glyphs(Box::new(GlyphRun {
                font: run.font,
                size: run.size,
                glyphs: run
                    .glyphs
                    .iter()
                    .map(|glyph| Glyph {
                        id: glyph.id,
                        x: glyph.x as f32,
                        y: glyph.y as f32,
                    })
                    .collect(),
                color,
                transform,
                skew: run.synthesis.skew,
                normalized_coords: run.normalized_coords,
                text: run.text,
                family: run.family,
                weight: run.weight,
                italic: run.italic,
                origin: Point::new(run.x, run.baseline),
                advance: run.advance,
            })));
        }
        if clipped {
            items.push(Item::Pop);
        }
        true
    }
}
