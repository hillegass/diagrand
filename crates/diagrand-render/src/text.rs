//! Where text enters a picture.
//!
//! Laying text out needs fonts, and finding fonts needs the machine the
//! program runs on. The builder of display lists does not: it asks a
//! [`TextPainter`] to add the text of each shape, and is given one that knows
//! how. Tests of everything but text pass [`NoText`].

use std::collections::{BTreeMap, BTreeSet};

use diagrand_geom::Frame;
use diagrand_model::BezPath;
use diagrand_model::{Graphic, Rect, Shape, TextFit, VerticalPlacement};
use diagrand_text::attributed::AttributedText;
use diagrand_text::layout::{Fonts, LayoutOptions};
use diagrand_text::layout::{Layout, Place};
use diagrand_text::rtf;
use diagrand_text::shape::{Setting, setting};
use kurbo::{Affine, Point, Shape as _, Vec2};

use crate::display::{Brush, Glyph, GlyphRun, Item};

/// Adds the text of a shape to a display list.
pub trait TextPainter {
    /// Adds the items that draw a shape's text, and says whether it could.
    /// `text_area` is where the shape wants its text, and `outline` is the
    /// shape's own outline, for text that is to follow it; both are as they
    /// are before the shape is turned, and `frame` says how it is turned. A
    /// shape with no text is drawn by adding nothing.
    fn paint(
        &mut self,
        graphic: &Graphic,
        shape: &Shape,
        text_area: &Rect,
        outline: &BezPath,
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
        _: &BezPath,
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
    last_resorts: BTreeSet<String>,
    missing: usize,
}

impl ShapeText {
    /// A painter that uses the fonts installed on this machine.
    pub fn with_system_fonts() -> Self {
        Self::new(Fonts::system())
    }

    /// The fonts it sets words in, for whatever else measures words with
    /// them: checking a canvas, in a window's worker.
    pub fn fonts(&mut self) -> &mut Fonts {
        &mut self.fonts
    }

    pub fn new(fonts: Fonts) -> Self {
        Self {
            fonts,
            substitutions: BTreeMap::new(),
            last_resorts: BTreeSet::new(),
            missing: 0,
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

impl ShapeText {
    /// The families that drew symbols the fonts asked for do not have:
    /// arrows, ticks and the like.
    pub fn last_resorts(&self) -> impl Iterator<Item = &str> {
        self.last_resorts.iter().map(String::as_str)
    }

    /// How many characters were drawn that no font on this machine has.
    /// Each shows as its font shows what it lacks: most often an empty box.
    pub fn missing_characters(&self) -> usize {
        self.missing
    }
}

/// How many times text that follows an outline is set to find where it
/// sits: each setting moves it toward the middle or the bottom of the shape,
/// which changes the room its lines have.
const FLOW_PASSES: usize = 4;

impl ShapeText {
    /// Words set to clip that do not fit in `room`, cut after the last
    /// character that leaves room for an ellipsis on the last line that
    /// fits, and ended with one. `Err` gives back the layout as it was:
    /// the words fit, or nothing can be cut to make them.
    fn ellipsized(
        &mut self,
        words: &AttributedText,
        options: &LayoutOptions,
        layout: Layout,
        room: &Rect,
    ) -> Result<Layout, Layout> {
        // A little over, for rounding, is not cut.
        const SLACK: f64 = 0.5;
        let wraps = options.max_width.is_some();
        let fits = |set: &Layout, lines: usize| {
            set.lines.len() <= lines
                && set.height <= room.height + SLACK
                && (wraps || set.width <= room.width + SLACK)
        };
        if layout.lines.is_empty() || fits(&layout, usize::MAX) {
            return Err(layout);
        }
        let top = layout.lines[0].top;
        let kept = layout
            .lines
            .iter()
            .take_while(|line| line.bottom - top <= room.height + SLACK)
            .count()
            .max(1);
        let cut = |at: usize| {
            let mut short = words.clone();
            let at = words.text[..at].trim_end().len();
            short.replace(at..words.text.len(), "\u{2026}", None);
            short
        };
        // Within the last line kept, the furthest place to cut that fits.
        let line = &layout.lines[kept - 1];
        let end = line.range.end.min(words.text.len());
        let start = line.range.start.min(end);
        let places: Vec<usize> = words.text[start..end]
            .char_indices()
            .map(|(at, _)| start + at)
            .chain(std::iter::once(end))
            .collect();
        let (mut low, mut high) = (0, places.len());
        let mut best = None;
        while low < high {
            let middle = (low + high) / 2;
            let set = self.fonts.layout(&cut(places[middle]), options);
            if fits(&set, kept) {
                best = Some(set);
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if let Some(set) = best {
            return Ok(set);
        }
        // Not even the ellipsis fits on that line: end the one before.
        if kept > 1 {
            let set = self
                .fonts
                .layout(&cut(layout.lines[kept - 2].range.end), options);
            if fits(&set, kept - 1) {
                return Ok(set);
            }
        }
        Err(layout)
    }
}

impl ShapeText {
    /// Sets text to follow an outline. Returns the text and the point of
    /// the canvas its top left corner goes at.
    ///
    /// `padding` is the room kept clear inside the outline at the sides and
    /// at the top and bottom, and `fallback` is where lines go when the
    /// outline has no more room for them.
    fn flow(
        &mut self,
        text: &AttributedText,
        options: &LayoutOptions,
        shape: &Shape,
        inside: &Inside,
        fallback: &Rect,
        padding: Vec2,
    ) -> (Layout, Point) {
        let (top, bottom) = (inside.top + padding.y, inside.bottom - padding.y);
        let x = fallback.x;
        // Where the text starts. It starts at the top; if it is to sit in
        // the middle or at the bottom, it is set again from where that puts
        // it, a few times, since moving it changes how its lines break.
        let mut start = top;
        let mut set = None;
        for _ in 0..FLOW_PASSES {
            let layout = self
                .fonts
                .layout_in(text, options, &mut |line_top, height| {
                    inside.place(
                        start + line_top,
                        height,
                        bottom,
                        padding.x,
                        fallback,
                        x,
                        start,
                    )
                });
            let first = layout.lines.first().map_or(0.0, |line| line.top);
            // The lines themselves, apart from any room skipped above them.
            let (block_top, block_bottom) = (start + first, start + layout.height);
            let shift = match shape.text_placement {
                VerticalPlacement::Top => 0.0,
                VerticalPlacement::Bottom => bottom - block_bottom,
                VerticalPlacement::Middle | VerticalPlacement::Other(_) => {
                    (top + bottom) / 2.0 - (block_top + block_bottom) / 2.0
                }
            };
            set = Some((layout, Point::new(x, start)));
            if !shift.is_finite() || shift.abs() < 0.5 {
                break;
            }
            // Never above the top: text too long for its shape runs out of
            // the bottom of it, as it does in a rectangle.
            start = (block_top + shift).max(top);
        }
        set.unwrap_or_else(|| (self.fonts.layout(text, options), Point::new(x, top)))
    }
}

/// The inside of an outline, for finding how much room a line of text has
/// at a height.
struct Inside {
    /// The outline as straight edges.
    edges: Vec<kurbo::Line>,
    top: f64,
    bottom: f64,
}

/// The most edges an outline is followed along. One with more is too
/// intricate to set text in, and its text goes in the text area.
const MAX_EDGES: usize = 20_000;

/// How many heights across a line of text the outline is measured at.
const SAMPLES: usize = 5;

impl Inside {
    /// The inside of an outline, mirrored as its shape is. `None` if it has
    /// no inside to speak of.
    fn of(outline: &BezPath, frame: &Frame) -> Option<Self> {
        let center = kurbo::Rect::from(frame.bounds).center();
        let mirror = Affine::translate(center.to_vec2())
            * Affine::scale_non_uniform(
                if frame.flipped_horizontally {
                    -1.0
                } else {
                    1.0
                },
                if frame.flipped_vertically { -1.0 } else { 1.0 },
            )
            * Affine::translate(-center.to_vec2());
        let mut edges = Vec::new();
        let mut start = None;
        let mut last = Point::ZERO;
        let close = |edges: &mut Vec<kurbo::Line>, start: &mut Option<Point>, last: Point| {
            if let Some(start) = start.take()
                && start != last
            {
                edges.push(kurbo::Line::new(last, start));
            }
        };
        kurbo::flatten(mirror * outline, 0.25, |element| match element {
            kurbo::PathEl::MoveTo(point) => {
                close(&mut edges, &mut start, last);
                start = Some(point);
                last = point;
            }
            kurbo::PathEl::LineTo(point) => {
                if edges.len() <= MAX_EDGES {
                    edges.push(kurbo::Line::new(last, point));
                }
                last = point;
            }
            kurbo::PathEl::ClosePath => {
                close(&mut edges, &mut start, last);
            }
            _ => {}
        });
        close(&mut edges, &mut start, last);
        let finite = |edge: &kurbo::Line| edge.p0.is_finite() && edge.p1.is_finite();
        if edges.len() > MAX_EDGES || edges.len() < 3 || !edges.iter().all(finite) {
            return None;
        }
        let ys = || edges.iter().flat_map(|edge| [edge.p0.y, edge.p1.y]);
        let top = ys().fold(f64::INFINITY, f64::min);
        let bottom = ys().fold(f64::NEG_INFINITY, f64::max);
        (bottom > top).then_some(Self { edges, top, bottom })
    }

    /// The stretches of a horizontal line that are inside the outline, from
    /// left to right.
    fn spans(&self, y: f64) -> Vec<(f64, f64)> {
        // Where the line crosses each edge, and which way the edge goes.
        let mut crossings: Vec<(f64, i32)> = self
            .edges
            .iter()
            .filter_map(|edge| {
                let (from, to) = (edge.p0, edge.p1);
                let upward = from.y <= y && y < to.y;
                let downward = to.y <= y && y < from.y;
                (upward || downward).then(|| {
                    let along = (y - from.y) / (to.y - from.y);
                    (
                        from.x + (to.x - from.x) * along,
                        if upward { 1 } else { -1 },
                    )
                })
            })
            .collect();
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut spans = Vec::new();
        let mut winding = 0;
        let mut entered = 0.0;
        for (x, direction) in crossings {
            let before = winding;
            winding += direction;
            if before == 0 {
                entered = x;
            } else if winding == 0 && x > entered {
                spans.push((entered, x));
            }
        }
        spans
    }

    /// The widest stretch that is inside the outline all the way from one
    /// height to another.
    fn widest(&self, top: f64, bottom: f64) -> Option<(f64, f64)> {
        let mut common: Option<Vec<(f64, f64)>> = None;
        for sample in 0..SAMPLES {
            let y = top + (bottom - top) * sample as f64 / (SAMPLES - 1) as f64;
            let spans = self.spans(y);
            common = Some(match common {
                None => spans,
                Some(common) => common
                    .iter()
                    .flat_map(|&(a0, a1)| {
                        spans
                            .iter()
                            .map(move |&(b0, b1)| (a0.max(b0), a1.min(b1)))
                            .filter(|(from, to)| to > from)
                    })
                    .collect(),
            });
        }
        common?
            .into_iter()
            .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
    }

    /// Where a line of text goes: at `top`, on the canvas, or as far below
    /// it as the outline first has room for a line of this height. Below
    /// `bottom` there is no more room in the outline, and lines go in
    /// `fallback`. The place is given from the origin of the text.
    #[allow(clippy::too_many_arguments)]
    fn place(
        &self,
        top: f64,
        height: f64,
        bottom: f64,
        side: f64,
        fallback: &Rect,
        origin_x: f64,
        origin_y: f64,
    ) -> Place {
        // A line needs room for a word or so. Less than that, at the tip of
        // a triangle or the top of a circle, is passed over.
        let least = height * 1.5;
        let extent = (bottom - top).max(0.0);
        let step = (height / 4.0).max(1.0).max(extent / 4096.0);
        let mut at = top;
        while at + height <= bottom + 0.01 {
            if let Some((left, right)) = self.widest(at, at + height) {
                let (left, right) = (left + side, right - side);
                if right - left >= least {
                    return Place {
                        top: at - origin_y,
                        x: left - origin_x,
                        width: right - left,
                    };
                }
            }
            at += step;
        }
        Place {
            top: top - origin_y,
            x: fallback.x - origin_x,
            width: fallback.width,
        }
    }
}

impl TextPainter for ShapeText {
    fn paint(
        &mut self,
        graphic: &Graphic,
        shape: &Shape,
        text_area: &Rect,
        outline: &BezPath,
        frame: &Frame,
        items: &mut Vec<Item>,
    ) -> bool {
        let Some(source) = shape.text.rtf.as_deref() else {
            return true;
        };
        let rich = rtf::read_shared(source);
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
        let Setting { inner, options } = setting(graphic, shape, &area);
        let alignment = options.default_alignment;
        let side = shape.text.side_padding.max(0.0);
        let vertical = shape.text.vertical_padding.max(0.0);
        // Text that is to follow the outline is broken line by line to the
        // room the outline leaves. An outline with no inside has no such
        // room, and its text is set in the text area like any other.
        let flowed = (shape.text_fit == TextFit::FillsShape && shape.wraps)
            .then(|| Inside::of(outline, frame))
            .flatten()
            .map(|inside| {
                let padding = Vec2::new(side, vertical);
                self.flow(&rich.attributed, &options, shape, &inside, &inner, padding)
            });
        let (layout, flowed_at) = match flowed {
            Some((layout, at)) => (layout, Some(at)),
            None => (self.fonts.layout(&rich.attributed, &options), None),
        };
        // Words that are cut off at the shape's edge and do not all fit end
        // with an ellipsis where they are cut, so that it shows there is
        // more (the owner's wish, 4 December 2026). The document's words
        // are untouched.
        let layout = if shape.text_fit == TextFit::Clip {
            self.ellipsized(&rich.attributed, &options, layout, &inner)
                .unwrap_or_else(|layout| layout)
        } else {
            layout
        };
        self.last_resorts
            .extend(layout.last_resorts.iter().cloned());
        self.missing += layout.missing;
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
                diagrand_text::attributed::Alignment::Left
                | diagrand_text::attributed::Alignment::Justified => inner.x,
                diagrand_text::attributed::Alignment::Right => inner.max_x() - layout.width,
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
        // Text that followed the outline was placed as it was set.
        let (x, y) = match flowed_at {
            Some(at) => (at.x, at.y),
            None => (x, y),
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
        layout_items(layout, transform, items);
        if clipped {
            items.push(Item::Pop);
        }
        true
    }
}

/// Draws laid-out text: each glyph run, with its underline and its line
/// through, placed by `transform`. What a shape's text is drawn with, and
/// an editor's.
pub fn layout_items(layout: Layout, transform: Affine, items: &mut Vec<Item>) {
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
}

#[cfg(test)]
mod tests {
    use diagrand_model::GraphicKind;

    use super::*;

    fn upright(bounds: Rect) -> Frame {
        Frame {
            bounds,
            rotation: 0.0,
            flipped_horizontally: false,
            flipped_vertically: false,
        }
    }

    fn circle(bounds: Rect) -> BezPath {
        kurbo::Ellipse::from_rect(bounds.into()).to_path(0.01)
    }

    #[test]
    fn the_inside_of_an_outline_is_found_line_by_line() {
        let bounds = Rect::new(100.0, 50.0, 200.0, 200.0);
        let inside = Inside::of(&circle(bounds), &upright(bounds)).unwrap();
        assert!((inside.top - 50.0).abs() < 0.3 && (inside.bottom - 250.0).abs() < 0.3);
        // Across the middle, the whole width; nearer the top, a chord.
        let across = inside.spans(150.0);
        assert_eq!(across.len(), 1);
        assert!((across[0].0 - 100.0).abs() < 0.1 && (across[0].1 - 300.0).abs() < 0.1);
        let chord = inside.spans(70.0)[0];
        assert!(
            (chord.0 - 140.0).abs() < 0.5 && (chord.1 - 260.0).abs() < 0.5,
            "{chord:?}"
        );
        assert!(inside.spans(40.0).is_empty() && inside.spans(260.0).is_empty());
        // A band has the room of its narrowest height.
        let band = inside.widest(70.0, 150.0).unwrap();
        assert!((band.0 - chord.0).abs() < 0.01 && (band.1 - chord.1).abs() < 0.01);
        assert!(inside.widest(30.0, 70.0).is_none());

        // An outline shaped like a U: two prongs with a gap between, the
        // right one wider. A line goes in the wider.
        let mut u = BezPath::new();
        for (index, point) in [
            (0.0, 0.0),
            (30.0, 0.0),
            (30.0, 60.0),
            (50.0, 60.0),
            (50.0, 0.0),
            (100.0, 0.0),
            (100.0, 100.0),
            (0.0, 100.0),
        ]
        .into_iter()
        .enumerate()
        {
            if index == 0 {
                u.move_to(point);
            } else {
                u.line_to(point);
            }
        }
        u.close_path();
        let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
        let inside = Inside::of(&u, &upright(bounds)).unwrap();
        assert_eq!(inside.spans(30.0), [(0.0, 30.0), (50.0, 100.0)]);
        assert_eq!(inside.widest(10.0, 40.0), Some((50.0, 100.0)));
        assert_eq!(inside.widest(70.0, 90.0), Some((0.0, 100.0)));
        // Across the end of the gap, only what is inside all the way down.
        assert_eq!(inside.widest(50.0, 70.0), Some((50.0, 100.0)));
        // Mirrored, the wider prong is on the left.
        let mirrored = Frame {
            flipped_horizontally: true,
            ..upright(bounds)
        };
        let inside = Inside::of(&u, &mirrored).unwrap();
        assert_eq!(inside.widest(10.0, 40.0), Some((0.0, 50.0)));

        // What has no inside gives none.
        let mut line = BezPath::new();
        line.move_to((0.0, 0.0));
        line.line_to((10.0, 0.0));
        assert!(Inside::of(&line, &upright(bounds)).is_none());
        assert!(Inside::of(&BezPath::new(), &upright(bounds)).is_none());
        let mut wild = BezPath::new();
        wild.move_to((0.0, 0.0));
        wild.line_to((f64::NAN, 5.0));
        wild.line_to((5.0, f64::INFINITY));
        wild.close_path();
        assert!(Inside::of(&wild, &upright(bounds)).is_none());
    }

    #[test]
    fn a_line_is_placed_where_the_outline_first_has_room() {
        let bounds = Rect::new(0.0, 0.0, 200.0, 200.0);
        let inside = Inside::of(&circle(bounds), &upright(bounds)).unwrap();
        let fallback = Rect::new(30.0, 30.0, 140.0, 140.0);
        // At the very top of a circle there is no room for a line twenty
        // points tall: it goes down to where there is.
        let place = inside.place(0.0, 20.0, 200.0, 5.0, &fallback, 30.0, 0.0);
        assert!(place.top > 0.0 && place.top < 30.0, "{place:?}");
        assert!(place.width >= 30.0);
        let (left, right) = inside.widest(place.top, place.top + 20.0).unwrap();
        assert!((place.x + 30.0 - (left + 5.0)).abs() < 1e-9);
        assert!((place.width - (right - left - 10.0)).abs() < 1e-9);
        // In the middle it stays where it was asked for, and is given from
        // where the text starts.
        let place = inside.place(90.0, 20.0, 200.0, 5.0, &fallback, 30.0, 40.0);
        assert_eq!(place.top, 50.0);
        assert!((place.x - (5.0 - 30.0)).abs() < 1.0 && (place.width - 190.0).abs() < 2.0);
        // Past the bottom there is only the text area.
        let place = inside.place(190.0, 20.0, 200.0, 5.0, &fallback, 30.0, 0.0);
        assert_eq!(
            place,
            Place {
                top: 190.0,
                x: 0.0,
                width: 140.0
            }
        );
        // A line taller than the whole outline, likewise, and promptly.
        let place = inside.place(0.0, 1e9, 200.0, 5.0, &fallback, 30.0, 0.0);
        assert_eq!(place.top, 0.0);
    }

    /// The ends of every run of glyphs a shape's text is drawn with, on the
    /// canvas: left end, right end and baseline.
    fn runs_of(shape: &Shape, outline: &BezPath, area: &Rect) -> Vec<(f64, f64, f64)> {
        let graphic = Graphic::new(1, GraphicKind::Shape(shape.clone()));
        let mut items = Vec::new();
        let mut painter = ShapeText::with_system_fonts();
        assert!(painter.paint(
            &graphic,
            shape,
            area,
            outline,
            &upright(shape.bounds),
            &mut items
        ));
        items
            .iter()
            .filter_map(|item| match item {
                Item::Glyphs(run) => {
                    let from = run.transform * run.origin;
                    Some((from.x, from.x + run.advance, from.y))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn clipped_words_that_do_not_fit_end_with_an_ellipsis() {
        let bounds = Rect::new(0.0, 0.0, 120.0, 40.0);
        let mut shape = Shape {
            bounds,
            text_fit: TextFit::Clip,
            ..Shape::default()
        };
        let words = "the quick brown fox jumps over the lazy dog ".repeat(4);
        shape.text.rtf = Some(format!("{{\\rtf1\\fs24 {words}}}"));
        let graphic = Graphic::new(1, GraphicKind::Shape(shape.clone()));
        let Setting { inner, options } = setting(&graphic, &shape, &bounds);
        let mut painter = ShapeText::with_system_fonts();
        let rich = rtf::read_shared(shape.text.rtf.as_deref().unwrap());
        let whole = painter.fonts.layout(&rich.attributed, &options);
        if whole.runs.is_empty() {
            eprintln!("this machine has no font to set text in");
            return;
        }
        let cut = painter
            .ellipsized(&rich.attributed, &options, whole.clone(), &inner)
            .expect("the words are cut");
        assert!(cut.lines.len() < whole.lines.len());
        assert!(
            cut.height <= inner.height + 0.5,
            "{} > {}",
            cut.height,
            inner.height
        );
        // The last line is all but full: it was cut as late as it could be.
        let last = cut.lines.last().unwrap();
        assert!(last.width > inner.width * 0.6, "{last:?}");

        // Words that fit are left alone.
        let mut short = rich.attributed.clone();
        short.replace(3..short.text.len(), "", None);
        let fits = painter.fonts.layout(&short, &options);
        assert!(painter.ellipsized(&short, &options, fits, &inner).is_err());
    }

    #[test]
    fn text_that_fills_a_shape_follows_its_outline() {
        let bounds = Rect::new(100.0, 100.0, 240.0, 240.0);
        let words = "the quick brown fox jumps over the lazy dog ".repeat(6);
        let mut shape = Shape {
            bounds,
            shape: "Circle".into(),
            ..Shape::default()
        };
        shape.text.rtf = Some(format!("{{\\rtf1\\fs24 {words}}}"));
        let outline = circle(bounds);
        // The text area of a circle is the square that fits inside it.
        let area = Rect::new(135.0, 135.0, 170.0, 170.0);

        let boxed = runs_of(&shape, &outline, &area);
        if boxed.is_empty() {
            eprintln!("this machine has no font to set text in");
            return;
        }
        shape.text_fit = TextFit::FillsShape;
        let flowed = runs_of(&shape, &outline, &area);

        // Lines, by their baselines: how far each reaches left and right.
        let lines = |runs: &[(f64, f64, f64)]| -> Vec<(f64, f64, f64)> {
            let mut lines: Vec<(f64, f64, f64)> = Vec::new();
            for &(left, right, baseline) in runs {
                match lines.last_mut() {
                    Some(line) if (line.2 - baseline).abs() < 0.01 => {
                        line.0 = line.0.min(left);
                        line.1 = line.1.max(right);
                    }
                    _ => lines.push((left, right, baseline)),
                }
            }
            lines
        };
        let (boxed, flowed) = (lines(&boxed), lines(&flowed));
        assert!(flowed.len() >= 4, "{flowed:?}");

        // In a box, no line is longer than the box. Following the circle,
        // the lines across the middle are longer than that, and the text
        // takes fewer lines.
        let longest = |lines: &[(f64, f64, f64)]| {
            lines.iter().map(|line| line.1 - line.0).fold(0.0, f64::max)
        };
        assert!(longest(&boxed) <= 160.0 + 12.0, "{boxed:?}");
        assert!(longest(&flowed) > 185.0, "{flowed:?}");
        assert!(flowed.len() < boxed.len());
        // The first line is shorter than the longest: the circle is narrow
        // at the top.
        let first = flowed[0].1 - flowed[0].0;
        assert!(first < longest(&flowed) - 20.0, "{flowed:?}");
        // And every line is inside the circle at its baseline, give or take
        // a space at its end.
        let center = Point::new(220.0, 220.0);
        for &(left, right, baseline) in &flowed {
            let half = (120.0_f64.powi(2) - (baseline - center.y).powi(2))
                .max(0.0)
                .sqrt();
            assert!(
                left >= center.x - half - 1.0 && right <= center.x + half + 12.0,
                "a line from {left} to {right} at {baseline} leaves the circle"
            );
        }
        // The text sits in the middle of the shape, top to bottom.
        let middle = (flowed[0].2 + flowed[flowed.len() - 1].2) / 2.0;
        assert!((middle - center.y).abs() < 20.0, "{middle}");

        // At the top, it starts near the top and ends above the middle of
        // where it ended before.
        shape.text_placement = VerticalPlacement::Top;
        let top = lines(&runs_of(&shape, &outline, &area));
        assert!(top[0].2 < flowed[0].2 - 5.0, "{top:?}");

        // Text that does not wrap has no lines to break, and an outline
        // with no inside has no room to offer: both are set as before.
        shape.wraps = false;
        assert!(!runs_of(&shape, &outline, &area).is_empty());
        shape.wraps = true;
        assert!(!runs_of(&shape, &BezPath::new(), &area).is_empty());
    }
}
