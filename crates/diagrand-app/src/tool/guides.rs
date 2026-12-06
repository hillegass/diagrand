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

/// One thing a box has met, one way.
#[derive(Debug, Clone, PartialEq)]
enum Meeting {
    /// An edge or the middle of another shape, or with `None` a ruler
    /// guide, at a place across (or down).
    Lined { place: f64, other: Option<Rect> },
    /// Two gaps that are now the same, each from where it begins to where
    /// it ends across (or down).
    Spaced { gaps: [(f64, f64); 2] },
}

/// What the guides made of a box somewhere.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Met {
    /// How much further the box goes to meet them.
    pub by: Vec2,
    /// Whether anything was met across, and down: the way nothing was,
    /// the grid may still have it.
    pub ways: (bool, bool),
    across: Vec<Meeting>,
    down: Vec<Meeting>,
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
            && let Some((off, found)) = self.one_way(moved, true, reach)
        {
            met.by.x = off;
            met.ways.0 = true;
            met.across = found;
        }
        if ways.1
            && let Some((off, found)) = self.one_way(moved, false, reach)
        {
            met.by.y = off;
            met.ways.1 = true;
            met.down = found;
        }
        met
    }

    /// The nearest thing a box meets across (or down), how far off it is,
    /// and everything that is met by going that far: an edge and an even
    /// gap may be at the same place.
    fn one_way(&self, moved: &Rect, across: bool, reach: f64) -> Option<(f64, Vec<Meeting>)> {
        let lined = self.lined(moved, across, reach);
        let spaced = self.spaced(moved, across, reach);
        // The nearer of the two; an edge, where they are as near.
        let off = match (&lined, &spaced) {
            (Some((lined, _)), Some((spaced, _))) if spaced.abs() < lined.abs() => *spaced,
            (Some((lined, _)), _) => *lined,
            (None, Some((spaced, _))) => *spaced,
            (None, None) => return None,
        };
        let found = [lined, spaced]
            .into_iter()
            .flatten()
            .filter(|(its, _)| (its - off).abs() < SAME)
            .map(|(_, meeting)| meeting)
            .collect();
        Some((off, found))
    }

    /// The edge or middle of another shape, or the ruler guide, nearest
    /// one of the box's own three places across (or down).
    fn lined(&self, moved: &Rect, across: bool, reach: f64) -> Option<(f64, Meeting)> {
        let mine = Span::of(moved, across).places();
        let rulers = if across { &self.upright } else { &self.level };
        let places = self
            .others
            .iter()
            .flat_map(|other| {
                Span::of(other, across)
                    .places()
                    .map(|place| (place, Some(other)))
            })
            .chain(rulers.iter().map(|place| (*place, None)));
        let mut best: Option<(f64, f64, Option<&Rect>)> = None;
        for (place, other) in places {
            for at in mine {
                let off = place - at;
                if off.abs() <= reach && best.is_none_or(|(was, ..)| off.abs() < was.abs()) {
                    best = Some((off, place, other));
                }
            }
        }
        best.map(|(off, place, other)| {
            (
                off,
                Meeting::Lined {
                    place,
                    other: other.copied(),
                },
            )
        })
    }

    /// The place nearest where the box is, across (or down), at which two
    /// gaps are the same: between two of the shapes beside it, as far
    /// from each; or past two of them, as far from the nearer as they are
    /// from each other. "Beside it" is what it would run into, moved
    /// straight that way.
    fn spaced(&self, moved: &Rect, across: bool, reach: f64) -> Option<(f64, Meeting)> {
        let moved = Span::of(moved, across);
        let size = moved.to - moved.from;
        let mut row: Vec<Span> = self
            .others
            .iter()
            .map(|other| Span::of(other, across))
            .filter(|other| other.side_from < moved.side_to && other.side_to > moved.side_from)
            .collect();
        row.sort_by(|a, b| a.from.total_cmp(&b.from));
        let mut best: Option<(f64, [(f64, f64); 2])> = None;
        let mut offer = |from: f64, gaps: [(f64, f64); 2]| {
            let off = from - moved.from;
            if off.abs() <= reach && best.is_none_or(|(was, _)| off.abs() < was.abs()) {
                best = Some((off, gaps));
            }
        };
        for (index, pair) in row.windows(2).enumerate() {
            let (first, second) = (pair[0], pair[1]);
            let gap = second.from - first.to;
            if gap <= 0.0 {
                continue;
            }
            // Between the two, as far from each.
            if gap >= size {
                let from = first.to + (gap - size) / 2.0;
                offer(from, [(first.to, from), (from + size, second.from)]);
            }
            // Past the second, as far from it as the two are apart, where
            // nothing is in the way.
            let from = second.to + gap;
            if row
                .get(index + 2)
                .is_none_or(|next| next.from >= from + size)
            {
                offer(from, [(first.to, second.from), (second.to, from)]);
            }
            // And before the first.
            let from = first.from - gap - size;
            if index == 0 || row[index - 1].to <= from {
                offer(from, [(from + size, first.from), (first.to, second.from)]);
            }
        }
        best.map(|(off, gaps)| (off, Meeting::Spaced { gaps }))
    }

    /// The place nearest `at` (across, or down) among the edges and
    /// middles of the shapes round about, within `reach`, and a line
    /// through it from `box_` to that shape: for an edge being dragged.
    pub(super) fn edge(
        &self,
        at: f64,
        across: bool,
        box_: &Rect,
        reach: f64,
    ) -> Option<(f64, kurbo::Line)> {
        let rulers = if across { &self.upright } else { &self.level };
        let (place, other) = self
            .others
            .iter()
            .flat_map(|other| {
                Span::of(other, across)
                    .places()
                    .map(|place| (place, Some(other)))
            })
            .chain(rulers.iter().map(|place| (*place, None)))
            .filter(|(place, _)| (place - at).abs() <= reach)
            .min_by(|a, b| (a.0 - at).abs().total_cmp(&(b.0 - at).abs()))?;
        Some((place, lined(place, other, box_, across)))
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

impl Met {
    /// The lines that show what was met, for the box where it has come to
    /// rest: through each edge or middle that meets, from the box to the
    /// shape it meets; and along each of two gaps that are the same.
    pub(super) fn lines(&self, landed: &Rect) -> Shown {
        let mut lines = Shown::default();
        for (found, across) in [(&self.across, true), (&self.down, false)] {
            // Gaps are shown through the middle of the box, the other way.
            let side = if across {
                landed.y + landed.height / 2.0
            } else {
                landed.x + landed.width / 2.0
            };
            for meeting in found {
                match meeting {
                    Meeting::Lined { place, other } => {
                        lines
                            .lined
                            .push(lined(*place, other.as_ref(), landed, across));
                    }
                    Meeting::Spaced { gaps } => {
                        for (from, to) in gaps {
                            lines.measured.push(if across {
                                kurbo::Line::new((*from, side), (*to, side))
                            } else {
                                kurbo::Line::new((side, *from), (side, *to))
                            });
                        }
                    }
                }
            }
        }
        lines
    }
}

/// The line through a place across (or down) that a box and another shape
/// both have an edge or their middle at: from the one to the other; for a
/// ruler guide, along the box.
fn lined(place: f64, other: Option<&Rect>, box_: &Rect, across: bool) -> kurbo::Line {
    let (mine, theirs) = (Span::of(box_, across), other.map(|o| Span::of(o, across)));
    let (from, to) = match theirs {
        Some(theirs) => (
            mine.side_from.min(theirs.side_from),
            mine.side_to.max(theirs.side_to),
        ),
        None => (mine.side_from, mine.side_to),
    };
    if across {
        kurbo::Line::new((place, from), (place, to))
    } else {
        kurbo::Line::new((from, place), (to, place))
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
