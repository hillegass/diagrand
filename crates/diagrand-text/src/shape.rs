//! How the text of a shape is set: the room it is given and what it is laid
//! out with.
//!
//! Whoever draws a shape's text and whoever asks whether that text fits must
//! agree on both, so both ask here.

use diagrand_model::{Alignment, Graphic, Rect, Shape};

use crate::attributed;
use crate::layout::LayoutOptions;

/// The room a shape's text has and the options it is laid out with.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    /// The text area less the padding the shape keeps clear.
    pub inner: Rect,
    pub options: LayoutOptions,
}

/// How the text of `shape` is set in `area`, the part of the shape that its
/// outline gives to text.
pub fn setting(graphic: &Graphic, shape: &Shape, area: &Rect) -> Setting {
    let side = shape.text.side_padding.max(0.0);
    let vertical = shape.text.vertical_padding.max(0.0);
    let inner = Rect::new(
        area.x + side,
        area.y + vertical,
        (area.width - 2.0 * side).max(0.0),
        (area.height - 2.0 * vertical).max(0.0),
    );
    let alignment = match shape.text.alignment {
        Alignment::Left => attributed::Alignment::Left,
        Alignment::Right => attributed::Alignment::Right,
        Alignment::Justified => attributed::Alignment::Justified,
        Alignment::Center | Alignment::Other(_) => attributed::Alignment::Center,
    };
    let options = LayoutOptions {
        max_width: shape.wraps.then_some(inner.width),
        default_font: graphic.font.effective_font().to_owned(),
        default_size: graphic.font.effective_size(),
        default_color: [0.0, 0.0, 0.0, 1.0],
        default_alignment: alignment,
    };
    Setting { inner, options }
}
