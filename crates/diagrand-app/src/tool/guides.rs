//! Smart guides: what a box being moved, resized or put down is lined up
//! with, and the lines that show it.
//!
//! Three things are met, each within the pointer's reach, a few pixels at
//! any magnification (the owner's word, 5 December 2026: "Gentle pull --
//! just a few pixels. If the person doesn't like it, they can nudge it
//! with the arrow keys"):
//!
//! - an edge or the middle of another shape, or a ruler guide: the left,
//!   middle or right of the box onto another's, and its top, middle or
//!   bottom (3 December 2026);
//! - an even gap: between two shapes beside it, as far from each; or past
//!   two, as far from the nearer as they are from each other;
//! - an even size, for an edge dragged by a handle: as wide, or as tall,
//!   as another shape.
//!
//! Only shapes on layers that show count, each by the box it is drawn in,
//! a group as one box; not lines or labels.

use super::*;

/// What is being moved, and the shapes round it it may be lined up with,
/// each by the box it is drawn in.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Guides {
    moving: Option<Rect>,
    others: Vec<Rect>,
    /// The canvas's ruler guides: the x of each that runs up and down,
    /// and the y of each that runs across.
    upright: Vec<f64>,
    level: Vec<f64>,
}

/// The lines that show what a box has been lined up with, of two kinds
/// drawn apart (the owner, 5 December 2026: "It is hard to tell alignment
/// lines from gap lines"): dashed for an edge or a middle that meets
/// another's, and solid, a little short of the shapes and with a stroke
/// across each end, for a gap or a size that is the same as another.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Shown {
    /// Through the edges or the middles that meet, from the one shape to
    /// the other.
    pub lined: Vec<kurbo::Line>,
    /// Along each gap, or each size, that is the same as another.
    pub measured: Vec<kurbo::Line>,
}

/// What the guides made of a box somewhere: how much further it goes to
/// meet them. What is then shown is asked of where it comes to rest
/// ([`Guides::shown`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Met {
    /// How much further the box goes to meet them.
    pub by: Vec2,
    /// Whether anything was met across, and down: the way nothing was,
    /// the grid may still have it.
    pub ways: (bool, bool),
}

/// A box one way: where it begins and ends that way, and the other.
#[derive(Debug, Clone, Copy)]
struct Span {
    from: f64,
    to: f64,
    side_from: f64,
    side_to: f64,
}

impl Span {
    fn of(rect: &Rect, across: bool) -> Self {
        if across {
            Self {
                from: rect.x,
                to: rect.max_x(),
                side_from: rect.y,
                side_to: rect.max_y(),
            }
        } else {
            Self {
                from: rect.y,
                to: rect.max_y(),
                side_from: rect.x,
                side_to: rect.max_x(),
            }
        }
    }

    /// The left, middle and right (or top, middle and bottom).
    fn places(&self) -> [f64; 3] {
        [self.from, (self.from + self.to) / 2.0, self.to]
    }
}

/// How near two distances must be to count as the same.
const SAME: f64 = 1e-6;

impl Guides {
    /// For moving these graphics on a canvas: the box round them, and the
    /// box of everything else that shows and is not a line or a label.
    /// With nothing moving, for something that is not on the canvas yet.
    pub(super) fn of(canvas: &Canvas, moving: &[i64]) -> Self {
        let extent = |graphic: &Graphic| Frame::of(graphic).map(|frame| frame.extent());
        let is_label = |graphic: &Graphic| {
            graphic
                .as_shape()
                .is_some_and(|shape| shape.label_of.is_some())
        };
        let moving_box = moving
            .iter()
            .filter_map(|id| canvas.find(*id))
            .filter(|graphic| graphic.as_line().is_none())
            .filter_map(extent)
            .reduce(|so_far, next| so_far.union(&next));
        let others = canvas
            .layers
            .iter()
            .filter(|layer| layer.visible)
            .flat_map(|layer| &layer.graphics)
            .filter(|graphic| !moving.contains(&graphic.id))
            .filter(|graphic| graphic.as_line().is_none() && !is_label(graphic))
            .filter_map(|graphic| extent(graphic))
            .collect();
        Self {
            moving: moving_box,
            others,
            upright: canvas.vertical_guides.clone(),
            level: canvas.horizontal_guides.clone(),
        }
    }

    /// Where what is being moved is, moved by a distance.
    pub(super) fn moved(&self, by: Vec2) -> Option<Rect> {
        self.moving.map(|moving| Rect {
            x: moving.x + by.x,
            y: moving.y + by.y,
            ..moving
        })
    }

    /// What is being moved, moved by a distance: what it meets there.
    pub(super) fn snap(&self, by: Vec2, reach: f64, ways: (bool, bool)) -> Met {
        match self.moved(by) {
            Some(moved) => self.meet(&moved, reach, ways),
            None => Met::default(),
        }
    }

    /// What a box meets where it is, each way that is asked: the nearest
    /// thing within `reach` across, and the nearest down.
    pub(super) fn meet(&self, moved: &Rect, reach: f64, ways: (bool, bool)) -> Met {
        let mut met = Met::default();
        if ways.0
            && let Some(off) = self.one_way(moved, true, reach)
        {
            met.by.x = off;
            met.ways.0 = true;
        }
        if ways.1
            && let Some(off) = self.one_way(moved, false, reach)
        {
            met.by.y = off;
            met.ways.1 = true;
        }
        met
    }

    /// How far off the nearest thing a box meets across (or down) is: an
    /// edge or a middle, or an even gap; an edge, where they are as near.
    fn one_way(&self, moved: &Rect, across: bool, reach: f64) -> Option<f64> {
        let lined = self.lined(moved, across, reach);
        let spaced = self.spaced(moved, across, reach).map(|(off, _)| off);
        match (lined, spaced) {
            (Some(lined), Some(spaced)) if spaced.abs() < lined.abs() => Some(spaced),
            (Some(lined), _) => Some(lined),
            (None, spaced) => spaced,
        }
    }

    /// How far it is to the edge or middle of another shape, or the ruler
    /// guide, nearest one of the box's own three places across (or down).
    fn lined(&self, moved: &Rect, across: bool, reach: f64) -> Option<f64> {
        let mine = Span::of(moved, across).places();
        let rulers = if across { &self.upright } else { &self.level };
        let places = self
            .others
            .iter()
            .flat_map(|other| Span::of(other, across).places())
            .chain(rulers.iter().copied());
        let mut best: Option<f64> = None;
        for place in places {
            for at in mine {
                let off = place - at;
                if off.abs() <= reach && best.is_none_or(|was| off.abs() < was.abs()) {
                    best = Some(off);
                }
            }
        }
        best
    }

    /// The place nearest where the box is, across (or down), at which two
    /// gaps are the same, and the two gaps: between the shape before it
    /// and the shape after it, as far from each; or past one of them, as
    /// far from it as that one is from the next beyond it.
    ///
    /// The shapes beside it are those it would run into, moved straight
    /// that way. **The one before it is the nearest that ends before it
    /// begins, and what it lies over is neither before it nor after**: a
    /// box behind the whole row, or a shape of the next row that reaches
    /// a little into this one, does not come between it and its neighbors
    /// (the owner found the even gaps turning up "more rarely than I
    /// expect", 5 December 2026: the shapes were taken in order of where
    /// they begin, and anything among them broke the pair).
    fn spaced(&self, moved: &Rect, across: bool, reach: f64) -> Option<(f64, [(f64, f64); 2])> {
        let moved = Span::of(moved, across);
        let size = moved.to - moved.from;
        let row: Vec<Span> = self
            .others
            .iter()
            .map(|other| Span::of(other, across))
            .filter(|other| other.side_from < moved.side_to && other.side_to > moved.side_from)
            .collect();
        // The nearest that ends at or before a place, and the nearest
        // that begins at or after one.
        let before = |edge: f64| {
            row.iter()
                .filter(|other| other.to <= edge)
                .max_by(|a, b| a.to.total_cmp(&b.to))
        };
        let after = |edge: f64| {
            row.iter()
                .filter(|other| other.from >= edge)
                .min_by(|a, b| a.from.total_cmp(&b.from))
        };
        // Something it overlaps by no more than the reach is still beside
        // it: it may be about to be moved clear.
        let (first, second) = (before(moved.from + reach), after(moved.to - reach));
        let mut best: Option<(f64, [(f64, f64); 2])> = None;
        let mut offer = |from: f64, gaps: [(f64, f64); 2]| {
            let off = from - moved.from;
            if off.abs() <= reach && best.is_none_or(|(was, _)| off.abs() < was.abs()) {
                best = Some((off, gaps));
            }
        };
        // Between the two, as far from each.
        if let (Some(first), Some(second)) = (first, second) {
            let gap = second.from - first.to;
            if gap >= size {
                let from = first.to + (gap - size) / 2.0;
                offer(from, [(first.to, from), (from + size, second.from)]);
            }
        }
        // Past the one before it, as far from it as that is from the one
        // before that, where it does not run into the one after.
        if let Some(first) = first
            && let Some(further) = before(first.from)
        {
            let gap = first.from - further.to;
            let from = first.to + gap;
            if gap > 0.0 && second.is_none_or(|second| second.from >= from + size) {
                offer(from, [(further.to, first.from), (first.to, from)]);
            }
        }
        // And short of the one after it, likewise.
        if let Some(second) = second
            && let Some(further) = after(second.to)
        {
            let gap = further.from - second.to;
            let from = second.from - gap - size;
            if gap > 0.0 && first.is_none_or(|first| first.to <= from) {
                offer(
                    from,
                    [(from + size, second.from), (second.to, further.from)],
                );
            }
        }
        best
    }

    /// Whether another shape has an edge or its middle at a place across
    /// (or down), or a ruler guide is there.
    fn meets(&self, place: f64, across: bool) -> bool {
        let rulers = if across { &self.upright } else { &self.level };
        let there = |at: &f64| (at - place).abs() < SAME;
        rulers.iter().any(there)
            || self
                .others
                .iter()
                .any(|other| Span::of(other, across).places().iter().any(there))
    }

    /// The line through a place across (or down) that a box has an edge or
    /// its middle at: from the box to **every** shape that has an edge or
    /// its middle there too, the farthest each way; along the box alone
    /// for a ruler guide, which is drawn already.
    fn through(&self, place: f64, box_: &Rect, across: bool) -> kurbo::Line {
        let mine = Span::of(box_, across);
        let (mut from, mut to) = (mine.side_from, mine.side_to);
        for other in &self.others {
            let other = Span::of(other, across);
            if other.places().iter().any(|at| (at - place).abs() < SAME) {
                from = from.min(other.side_from);
                to = to.max(other.side_to);
            }
        }
        if across {
            kurbo::Line::new((place, from), (place, to))
        } else {
            kurbo::Line::new((from, place), (to, place))
        }
    }

    /// The lines that show what a box is lined up with where it has come
    /// to rest: **everything that is so there, whichever of them it was
    /// brought to** (5 December 2026: until then only the one thing that
    /// pulled it, each way, and a line to only one of the shapes that
    /// shared an edge with it).
    ///
    /// Dashed, a line through each of its edges, or its middle, that
    /// another shape's edge or middle is at, or a ruler guide: its middle
    /// only where its two edges are not both met, which says as much.
    /// Solid, a line along each of two gaps that are the same, through
    /// the middle of the box; a third of the way across it instead where
    /// a dashed line runs through that middle, so that neither hides the
    /// other.
    pub(super) fn shown(&self, landed: &Rect) -> Shown {
        let mut shown = Shown::default();
        // Whether a dashed line runs through the middle, across and down.
        let mut through_middle = [false, false];
        for (way, across) in [true, false].into_iter().enumerate() {
            let places = Span::of(landed, across).places();
            let met = places.map(|place| self.meets(place, across));
            let both_edges = met[0] && met[2];
            for (index, place) in places.into_iter().enumerate() {
                if met[index] && !(index == 1 && both_edges) {
                    shown.lined.push(self.through(place, landed, across));
                    through_middle[way] |= index == 1;
                }
            }
        }
        for (way, across) in [true, false].into_iter().enumerate() {
            let Some((_, gaps)) = self.spaced(landed, across, SAME) else {
                continue;
            };
            // Gaps across are shown by level lines, which a dashed line
            // through the middle the other way would lie along.
            let mine = Span::of(landed, across);
            let share = if through_middle[1 - way] { 3.0 } else { 2.0 };
            let side = mine.side_from + (mine.side_to - mine.side_from) / share;
            for (from, to) in gaps {
                shown.measured.push(if across {
                    kurbo::Line::new((from, side), (to, side))
                } else {
                    kurbo::Line::new((side, from), (side, to))
                });
            }
        }
        shown
    }

    /// The place nearest `at` (across, or down) among the edges and
    /// middles of the shapes round about, within `reach`, and a line
    /// through it from `box_` to every shape that has it: for an edge
    /// being dragged.
    pub(super) fn edge(
        &self,
        at: f64,
        across: bool,
        box_: &Rect,
        reach: f64,
    ) -> Option<(f64, kurbo::Line)> {
        let rulers = if across { &self.upright } else { &self.level };
        let place = self
            .others
            .iter()
            .flat_map(|other| Span::of(other, across).places())
            .chain(rulers.iter().copied())
            .filter(|place| (place - at).abs() <= reach)
            .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()))?;
        Some((place, self.through(place, box_, across)))
    }

    /// The width (or the height) of another shape that is nearest a
    /// size, within `reach`, and whose it is: the nearest of those to a
    /// place, where several are as wide. For an edge being dragged.
    pub(super) fn size(
        &self,
        size: f64,
        across: bool,
        reach: f64,
        near: Point,
    ) -> Option<(f64, Rect)> {
        let of = |other: &Rect| if across { other.width } else { other.height };
        let far = |other: &Rect| {
            let middle = other.center();
            (middle.x - near.x).hypot(middle.y - near.y)
        };
        self.others
            .iter()
            .filter(|other| (of(other) - size).abs() <= reach)
            .min_by(|a, b| {
                (of(a) - size)
                    .abs()
                    .total_cmp(&(of(b) - size).abs())
                    .then(far(a).total_cmp(&far(b)))
            })
            .map(|other| (of(other), *other))
    }
}

/// The line that shows how wide (or how tall) a box is: along its bottom
/// (or its right side), a little way off.
pub(super) fn measure(rect: &Rect, across: bool, off: f64) -> kurbo::Line {
    if across {
        let y = rect.max_y() + off;
        kurbo::Line::new((rect.x, y), (rect.max_x(), y))
    } else {
        let x = rect.max_x() + off;
        kurbo::Line::new((x, rect.y), (x, rect.max_y()))
    }
}
