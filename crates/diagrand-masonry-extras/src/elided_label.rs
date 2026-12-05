//! A line of words that ends in an ellipsis where it is cut.
//!
//! Masonry's label lets words too long for their room run on or be cut
//! off. A name in a list is better shown as far as it fits and then "…",
//! so that it is plain that there is more. This widget sets one line of
//! words, as wide as it needs or as it is given, whichever is less; given
//! less than its words need, it shows as many of them as leave room for
//! the ellipsis after them.

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, BrushIndex, ChildrenIds, LayoutCtx, MeasureCtx, PaintCtx, PropertiesRef,
    RegisterCtx, StyleProperty, StyleSet, Widget, WidgetMut, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Size};
use masonry::layout::{LenReq, Length};
use masonry::parley::{FontContext, FontWeight, Layout, LayoutContext};
use masonry::peniko::Color;

/// The mark of words cut short.
const ELLIPSIS: &str = "\u{2026}";

/// One line of words, cut short with an ellipsis where it has too little
/// room.
pub struct ElidedLabel {
    text: String,
    size: f32,
    bold: bool,
    color: Color,
    /// Whether the words are broken into lines to fit their room, rather
    /// than cut short.
    wraps: bool,
    /// Whether the words are drawn in the middle of their room, not at its
    /// left.
    centered: bool,
    /// The words as drawn, and the room they were set for.
    layout: Layout<BrushIndex>,
    set_for: Option<f64>,
    /// Whether they were cut short.
    elided: bool,
}

impl ElidedLabel {
    pub fn new(text: impl Into<String>, size: f32, color: Color) -> Self {
        Self {
            text: text.into(),
            size,
            bold: false,
            color,
            wraps: false,
            centered: false,
            layout: Layout::new(),
            set_for: None,
            elided: false,
        }
    }

    /// In bold.
    pub fn with_bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    /// Drawn in the middle of its room.
    pub fn with_centering(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    pub fn set_centering(this: &mut WidgetMut<'_, Self>, centered: bool) {
        this.widget.centered = centered;
        this.ctx.request_paint_only();
    }

    /// Broken into lines to fit its room, as a paragraph is, rather than
    /// cut short.
    pub fn with_wrapping(mut self, wraps: bool) -> Self {
        self.wraps = wraps;
        self
    }

    /// The words, all of them.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the words are cut short as they are shown now.
    pub fn is_elided(&self) -> bool {
        self.elided
    }

    pub fn set_text(this: &mut WidgetMut<'_, Self>, text: impl Into<String>) {
        this.widget.text = text.into();
        this.widget.set_for = None;
        this.ctx.request_layout();
        this.ctx.request_accessibility_update();
    }

    pub fn set_wrapping(this: &mut WidgetMut<'_, Self>, wraps: bool) {
        this.widget.wraps = wraps;
        this.widget.set_for = None;
        this.ctx.request_layout();
    }

    pub fn set_bold(this: &mut WidgetMut<'_, Self>, bold: bool) {
        this.widget.bold = bold;
        this.widget.set_for = None;
        this.ctx.request_layout();
    }

    pub fn set_size(this: &mut WidgetMut<'_, Self>, size: f32) {
        this.widget.size = size;
        this.widget.set_for = None;
        this.ctx.request_layout();
    }

    pub fn set_color(this: &mut WidgetMut<'_, Self>, color: Color) {
        this.widget.color = color;
        this.ctx.request_paint_only();
    }

    /// Sets `text` into `layout`: in one line, or broken to `width`.
    fn set(
        &self,
        font: &mut FontContext,
        lay: &mut LayoutContext<BrushIndex>,
        text: &str,
        layout: &mut Layout<BrushIndex>,
    ) {
        self.set_within(font, lay, text, layout, None);
    }

    fn set_within(
        &self,
        font: &mut FontContext,
        lay: &mut LayoutContext<BrushIndex>,
        text: &str,
        layout: &mut Layout<BrushIndex>,
        width: Option<f32>,
    ) {
        let mut styles = StyleSet::new(self.size);
        masonry::theme::default_text_styles(&mut styles);
        if self.bold {
            styles.insert(StyleProperty::FontWeight(FontWeight::BOLD));
        }
        let mut builder = lay.ranged_builder(font, text, 1.0, true);
        for style in styles.inner().values() {
            builder.push_default(style.to_owned());
        }
        builder.build_into(layout, text);
        layout.break_all_lines(width);
    }

    /// The words set whole, for how much room they would like.
    fn whole(
        &self,
        font: &mut FontContext,
        lay: &mut LayoutContext<BrushIndex>,
    ) -> Layout<BrushIndex> {
        let mut layout = Layout::new();
        self.set(font, lay, &self.text, &mut layout);
        layout
    }
}

impl Widget for ElidedLabel {
    type Action = ();

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let (font, lay) = ctx.text_contexts();
        // A paragraph as tall as its lines are at the width it is given.
        if self.wraps && axis == Axis::Vertical {
            let mut layout = Layout::new();
            let width = cross_length.map(|width| width.get() as f32);
            self.set_within(font, lay, &self.text, &mut layout, width);
            return Length::px(f64::from(layout.height()));
        }
        let whole = self.whole(font, lay);
        match axis {
            // As wide as its words, unless it is given less; at the least,
            // room for the ellipsis alone.
            Axis::Horizontal => {
                let wanted = f64::from(whole.width());
                match len_req {
                    LenReq::MinContent => Length::px(0.0),
                    LenReq::MaxContent => Length::px(wanted),
                    LenReq::FitContent(space) => Length::px(wanted.min(space.get())),
                }
            }
            Axis::Vertical => Length::px(f64::from(whole.height())),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let room = size.width;
        if self.wraps && self.set_for != Some(room) {
            let (font, lay) = ctx.text_contexts();
            let mut layout = Layout::new();
            self.set_within(font, lay, &self.text, &mut layout, Some(room as f32));
            self.layout = layout;
            self.elided = false;
            self.set_for = Some(room);
        }
        if self.set_for != Some(room) {
            let (font, lay) = ctx.text_contexts();
            let whole = self.whole(font, lay);
            // A little over, for rounding, is not cut.
            if f64::from(whole.width()) <= room + 0.5 {
                self.layout = whole;
                self.elided = false;
            } else {
                // The furthest place to cut at that leaves room for the
                // ellipsis, found by halving.
                let places: Vec<usize> = self.text.char_indices().map(|(at, _)| at).collect();
                let (mut low, mut high) = (0, places.len());
                let mut best = None;
                let mut trial = Layout::new();
                while low < high {
                    let middle = (low + high) / 2;
                    let words = format!("{}{ELLIPSIS}", self.text[..places[middle]].trim_end());
                    self.set(font, lay, &words, &mut trial);
                    if f64::from(trial.width()) <= room + 0.5 {
                        best = Some(words);
                        low = middle + 1;
                    } else {
                        high = middle;
                    }
                }
                let words = best.unwrap_or_else(|| ELLIPSIS.to_owned());
                let mut layout = Layout::new();
                self.set(font, lay, &words, &mut layout);
                self.layout = layout;
                self.elided = true;
            }
            self.set_for = Some(room);
        }
        // Nothing drawn outside its room, even the ellipsis alone.
        ctx.set_clip_path(size.to_rect());
        if let Some(line) = self.layout.get(0) {
            let baseline = f64::from(line.metrics().baseline);
            ctx.set_baselines(baseline, baseline);
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let across = match self.set_for.filter(|_| self.centered) {
            Some(room) => ((room - f64::from(self.layout.width())) / 2.0).max(0.0),
            None => 0.0,
        };
        render_text(
            painter,
            Affine::translate((across, 0.0)),
            &self.layout,
            &[self.color.into()],
            true,
        );
    }

    fn accessibility_role(&self) -> Role {
        Role::Label
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        // All the words, whatever is shown.
        node.set_value(self.text.clone());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

#[cfg(test)]
mod tests {
    use masonry::core::{DefaultProperties, NewWidget, PropertySet};
    use masonry::widgets::SizedBox;
    use masonry_testing::{TestHarness, TestHarnessParams};

    use super::*;

    fn shown(width: f64, text: &str) -> (bool, f64) {
        let label = ElidedLabel::new(text, 13.0, Color::BLACK);
        let boxed = SizedBox::new(NewWidget::new(label)).width(Length::px(width));
        // In a row, where the box keeps the width it is given.
        let row = masonry::widgets::Flex::row().with_fixed(NewWidget::new(boxed));
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            NewWidget::new(row).with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((400, 40)),
        );
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(label) = widget.downcast::<ElidedLabel>() {
                found = Some((
                    label.inner().is_elided(),
                    label.inner().layout.width() as f64,
                ));
            }
        });
        found.unwrap()
    }

    #[test]
    fn words_too_long_for_their_room_end_in_an_ellipsis() {
        let (cut, wide) = shown(300.0, "Background");
        if wide == 0.0 {
            eprintln!("this machine has no font to set words in");
            return;
        }
        assert!(!cut, "the words fit");
        let (cut, set) = shown(40.0, "A layer with a long name indeed");
        assert!(cut);
        assert!(set <= 40.5, "{set}");
        assert!(set > 15.0, "as many words as fit: {set}");
    }

    #[test]
    fn words_that_wrap_are_broken_into_lines_and_not_cut() {
        let label = ElidedLabel::new(
            "one two three four five six seven eight",
            13.0,
            Color::BLACK,
        )
        .with_wrapping(true);
        let boxed = SizedBox::new(NewWidget::new(label)).width(Length::px(60.0));
        let row = masonry::widgets::Flex::row().with_fixed(NewWidget::new(boxed));
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            NewWidget::new(row).with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((400, 200)),
        );
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(label) = widget.downcast::<ElidedLabel>() {
                found = Some((label.inner().is_elided(), label.inner().layout.len()));
            }
        });
        let (cut, lines) = found.unwrap();
        if lines == 0 {
            eprintln!("this machine has no font to set words in");
            return;
        }
        assert!(!cut);
        assert!(lines > 2, "{lines} lines");
    }
}
