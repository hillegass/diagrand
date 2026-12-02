//! A few words shown beside a control while the pointer rests on it:
//! what the control is for.
//!
//! [`Tooltipped`] wraps a widget and gives it such words. When the pointer
//! has rested on the widget for a moment the words appear in a small box
//! under it, or over it where there is no room under, kept inside the
//! window. They go when the pointer leaves, when a button is pressed
//! anywhere, or when the wheel is turned. Once one has shown, the next
//! control the pointer comes to shows its words at once, for as long as
//! the pointer keeps moving from one to another: so a row of buttons can
//! be read off by sweeping along it.
//!
//! The box is one of the toolkit's subwindows, of its tooltip kind, so
//! that a platform which draws tooltips itself may do so. (Masonry has a
//! `Tooltip` subwindow of its own, which goes away as soon as the pointer
//! moves at all; this one stays while the pointer is on its control,
//! which is what the words of a button want.)

use std::cell::Cell;

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
    PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Subwindow, SubwindowType,
    TimerKey, Update, UpdateCtx, Widget, WidgetMut, WidgetPod, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, Rect, RoundedRect, Size, Stroke};
use masonry::layout::{AsUnit, LenReq, Length};
use masonry::parley::{
    FontContext, GenericFamily, Layout, LayoutContext, LineHeight, StyleProperty,
};
use masonry::peniko::Color;
use masonry::util::{Duration, Instant};

/// How long the pointer rests on a control before its words appear.
pub const TOOLTIP_DELAY: Duration = Duration::from_millis(500);

/// How long after one has gone the next appears without that wait.
const WARM: Duration = Duration::from_millis(700);

/// The one timer a [`Tooltipped`] has.
const RESTED: TimerKey = TimerKey::new(0);

const TEXT_SIZE: f32 = 12.0;
/// The room round the words, across and up and down.
const PAD: (f64, f64) = (7.0, 4.0);
/// How far the box stands from its control, and at the least from the
/// edge of the window.
const GAP: f64 = 6.0;
const MARGIN: f64 = 4.0;

thread_local! {
    /// Until when a control the pointer comes to shows its words at once.
    /// It is the thread's, which is the window system's: every window
    /// shares it, and nothing else does.
    static WARM_UNTIL: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The colours a tooltip is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TooltipColors {
    pub background: Color,
    pub edge: Color,
    pub text: Color,
}

impl TooltipColors {
    /// Pale on dark, to go with Masonry's own theme.
    pub const DARK: Self = Self {
        background: Color::from_rgb8(0x3F, 0x3F, 0x46),
        edge: Color::from_rgb8(0x71, 0x71, 0x7A),
        text: Color::from_rgb8(0xF2, 0xF2, 0xF2),
    };

    /// Dark on pale, as tooltips are on most desktops by day.
    pub const LIGHT: Self = Self {
        background: Color::from_rgb8(0xF4, 0xF4, 0xF4),
        edge: Color::from_rgb8(0xB4, 0xB4, 0xB4),
        text: Color::from_rgb8(0x26, 0x26, 0x26),
    };
}

impl Default for TooltipColors {
    fn default() -> Self {
        Self::DARK
    }
}

/// A widget with a few words to show while the pointer rests on it.
pub struct Tooltipped {
    child: WidgetPod<dyn Widget>,
    text: String,
    colors: TooltipColors,
}

impl Tooltipped {
    /// The widget, and the words that say what it is for. With no words
    /// it is the widget and nothing more.
    pub fn new(child: NewWidget<impl Widget + ?Sized>, text: impl Into<String>) -> Self {
        Self {
            child: child.erased().to_pod(),
            text: text.into(),
            colors: TooltipColors::default(),
        }
    }

    /// The same with the words in other colours than Masonry's dark ones.
    pub fn with_colors(mut self, colors: TooltipColors) -> Self {
        self.colors = colors;
        self
    }

    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }

    /// Gives it other words. Words that are showing are taken down; the
    /// new ones show when the pointer next rests there.
    pub fn set_text(this: &mut WidgetMut<'_, Self>, text: String) {
        if let Some(showing) = this.ctx.get_attached_subwindow::<TooltipBox>() {
            this.ctx.remove_subwindow(showing);
        }
        this.widget.text = text;
    }

    /// The words it has.
    pub fn text(&self) -> &str {
        &self.text
    }

    fn show(&mut self, ctx: &mut UpdateCtx<'_>) {
        if self.text.trim().is_empty() {
            return;
        }
        // The control, as the window sees it.
        let around = ctx.border_box();
        let control = Rect::from_points(
            ctx.to_window(Point::new(around.x0, around.y0)),
            ctx.to_window(Point::new(around.x1, around.y1)),
        );
        // One already showing gives way. It is removed here and not left
        // to the toolkit, which loses track of the new one when it
        // replaces the old one itself.
        if let Some(old) = ctx.get_attached_subwindow::<TooltipBox>() {
            ctx.remove_subwindow(old);
        }
        let shown = NewWidget::new(TooltipBox::new(self.text.clone(), control, self.colors));
        // Under the control's left corner to begin with; the box puts
        // itself right once it knows how big it and the window are.
        ctx.create_attached_subwindow(
            SubwindowType::Tooltip(self.text.clone()),
            shown,
            Point::new(control.x0, control.y1 + GAP),
        );
    }

    fn hide(&mut self, ctx: &mut UpdateCtx<'_>) {
        ctx.cancel_timer(RESTED);
        if let Some(showing) = ctx.get_attached_subwindow::<TooltipBox>() {
            ctx.remove_subwindow(showing);
            // The next one need not wait.
            let until = ctx.now() + WARM;
            WARM_UNTIL.with(|warm| warm.set(Some(until)));
        }
    }
}

impl Widget for Tooltipped {
    type Action = NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            // The pointer has come onto the widget or something in it.
            Update::ChildHoveredChanged(true) => {
                let warm = WARM_UNTIL
                    .with(Cell::get)
                    .is_some_and(|until| ctx.now() < until);
                if warm {
                    self.show(ctx);
                } else {
                    ctx.set_timer(RESTED, TOOLTIP_DELAY);
                }
            }
            Update::ChildHoveredChanged(false) => self.hide(ctx),
            Update::TimerFired(key) if *key == RESTED && ctx.has_hovered() => self.show(ctx),
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.child, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.child, size);
        ctx.place_child(&mut self.child, Point::ORIGIN);
        ctx.derive_baselines(&self.child);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        // For whoever cannot see the words: they describe the control.
        if !self.text.is_empty() {
            node.set_description(self.text.clone());
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

/// The box the words are shown in: a subwindow over the rest.
pub struct TooltipBox {
    text: String,
    words: Option<Layout<BrushIndex>>,
    /// The control the words are for, in the window's coordinates.
    control: Rect,
    /// How big the window is, once that is known.
    window: Size,
    /// Where the box was last asked to be put.
    put: Option<Point>,
    colors: TooltipColors,
    size: Size,
}

impl TooltipBox {
    fn new(text: String, control: Rect, colors: TooltipColors) -> Self {
        Self {
            text,
            words: None,
            control,
            window: Size::ZERO,
            put: None,
            colors,
            size: Size::ZERO,
        }
    }

    fn set_words(&mut self, contexts: (&mut FontContext, &mut LayoutContext<BrushIndex>)) {
        if self.words.is_some() {
            return;
        }
        let (font_ctx, layout_ctx) = contexts;
        let mut builder = layout_ctx.ranged_builder(font_ctx, &self.text, 1.0, true);
        builder.push_default(StyleProperty::FontSize(TEXT_SIZE));
        builder.push_default(GenericFamily::SystemUi);
        builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.2)));
        let mut layout = Layout::new();
        builder.build_into(&mut layout, &self.text);
        layout.break_all_lines(None);
        self.words = Some(layout);
    }

    /// Where a box of a size goes for a control in a window: centred
    /// under the control, or over it where it would not fit under, and
    /// moved along to stay inside the window.
    pub fn place(control: Rect, size: Size, window: Size) -> Point {
        let furthest = (window.width - size.width - MARGIN).max(MARGIN);
        let x = (control.center().x - size.width / 2.0).clamp(MARGIN, furthest);
        let under = control.y1 + GAP;
        let fits_under = under + size.height + MARGIN <= window.height;
        let over = control.y0 - GAP - size.height;
        let y = if fits_under || over < MARGIN {
            under
        } else {
            over
        };
        Point::new(x.round(), y.round())
    }
}

impl Widget for TooltipBox {
    type Action = NoAction;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        self.set_words(ctx.text_contexts());
        // A subwindow is measured in the window, so this is the window's
        // size, which is what says where the box may go.
        if let Some(length) = ctx.context_size().length(axis) {
            match axis {
                Axis::Horizontal => self.window.width = length.get(),
                Axis::Vertical => self.window.height = length.get(),
            }
        }
        let words = self.words.as_ref();
        match axis {
            Axis::Horizontal => {
                (words.map_or(0.0, |words| f64::from(words.width())) + 2.0 * PAD.0).px()
            }
            Axis::Vertical => {
                (words.map_or(0.0, |words| f64::from(words.height())) + 2.0 * PAD.1).px()
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.set_words(ctx.text_contexts());
        self.size = size;
        // Now that its size and the window's are known, where it goes.
        if self.window.width > 0.0 && self.window.height > 0.0 {
            let wanted = Self::place(self.control, size, self.window);
            if self.put != Some(wanted) {
                self.put = Some(wanted);
                ctx.mutate_self_later(move |mut this| {
                    if let Some(id) = this.ctx.subwindow_id() {
                        this.ctx.reposition_subwindow(id, wanted);
                    }
                });
            }
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let whole = RoundedRect::from_rect(self.size.to_rect().inset(-0.5), 4.0);
        painter.fill(whole, self.colors.background).draw();
        painter
            .stroke(whole, &Stroke::new(1.0), self.colors.edge)
            .draw();
        if let Some(words) = &self.words {
            render_text(
                painter,
                Affine::translate(PAD),
                words,
                &[self.colors.text.into()],
                true,
            );
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Tooltip
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_label(self.text.clone());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn as_subwindow(&mut self) -> Option<&mut dyn Subwindow> {
        Some(self)
    }

    // The words are to be read, not pointed at: what is under them is
    // still what the pointer is on.
    fn accepts_pointer_interaction(&self) -> bool {
        false
    }
}

impl Subwindow for TooltipBox {
    fn capture_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        // A press anywhere, or the wheel, and the words have done their
        // work. The pointer leaving the control is the control's to see.
        let done = matches!(
            event,
            PointerEvent::Down(..) | PointerEvent::Scroll(..) | PointerEvent::Cancel(..)
        );
        if let (true, Some(this)) = (done, ctx.subwindow_id()) {
            ctx.remove_subwindow(this);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use masonry::core::{PointerButton, WidgetTag};
    use masonry::theme::default_property_set;
    use masonry::widgets::{Button, Flex, Label};
    use masonry_testing::{TestHarness, TestHarnessParams};

    /// A row of two buttons with words to show, and one without, in a
    /// window 300 by 120.
    fn harness() -> TestHarness<Flex> {
        let tipped = |title: &str, tip: &str, tag: &'static str| {
            NewWidget::new(
                Tooltipped::new(
                    NewWidget::new(Button::new(Label::new(title).prepare())),
                    tip,
                )
                .with_colors(TooltipColors::LIGHT),
            )
            .with_tag(WidgetTag::<Tooltipped>::named(tag))
        };
        let row = Flex::row()
            .with_fixed(tipped("One", "The first of them", "one"))
            .with_fixed(tipped("Two", "The second", "two"))
            .with_fixed(tipped("Three", "", "three"));
        TestHarness::create_with(
            default_property_set(),
            NewWidget::new(row),
            TestHarnessParams::default().with_size((300, 120)),
        )
    }

    fn middle(harness: &TestHarness<Flex>, tag: &'static str) -> Point {
        let widget = harness.get_widget(WidgetTag::<Tooltipped>::named(tag));
        let ctx = widget.ctx();
        let around = ctx.border_box();
        ctx.to_window(around.center())
    }

    /// Whether a box of words is up, by its colours: the pale box is the
    /// only pale thing in a dark window.
    fn showing(harness: &mut TestHarness<Flex>) -> Option<(u32, u32)> {
        let picture = harness.render();
        let pale: Vec<(u32, u32)> = picture
            .enumerate_pixels()
            .filter(|(.., pixel)| pixel.0 == [0xF4, 0xF4, 0xF4, 0xFF])
            .map(|(x, y, _)| (x, y))
            .collect();
        (pale.len() > 100).then(|| pale[0])
    }

    #[test]
    fn the_words_appear_when_the_pointer_has_rested_and_go_when_it_leaves() {
        let mut harness = harness();
        let one = middle(&harness, "one");
        assert_eq!(showing(&mut harness), None);
        harness.mouse_move(one);
        assert_eq!(showing(&mut harness), None, "not at once");
        harness.advance_time(TOOLTIP_DELAY / 2);
        assert_eq!(showing(&mut harness), None, "nor half way");
        harness.advance_time(TOOLTIP_DELAY);
        let (_, top) = showing(&mut harness).expect("the words are up");
        // Under the button, clear of it.
        assert!(f64::from(top) > one.y + 10.0, "{top}");
        // Moving about on the button leaves them up.
        harness.mouse_move(one + (3.0, 2.0));
        assert!(showing(&mut harness).is_some());
        // Off it, to where there is nothing, they go.
        harness.mouse_move(Point::new(280.0, 100.0));
        assert_eq!(showing(&mut harness), None);
        // Having gone, they do not come back by themselves.
        harness.advance_time(TOOLTIP_DELAY * 3);
        assert_eq!(showing(&mut harness), None);
    }

    #[test]
    fn once_one_has_shown_the_next_shows_at_once_for_a_while() {
        let mut harness = harness();
        let (one, two) = (middle(&harness, "one"), middle(&harness, "two"));
        harness.mouse_move(one);
        harness.advance_time(TOOLTIP_DELAY * 2);
        let first = showing(&mut harness).expect("the first is up");
        // Straight on to the next: its words are up with no wait, and are
        // other words, so in another place.
        harness.mouse_move(two);
        let second = showing(&mut harness).expect("the second is up at once");
        assert_ne!(first.0, second.0);
        // Away for a good while, and the wait is back.
        harness.mouse_move(Point::new(280.0, 100.0));
        harness.advance_time(Duration::from_secs(3));
        harness.mouse_move(one);
        assert_eq!(showing(&mut harness), None);
        harness.advance_time(TOOLTIP_DELAY * 2);
        assert!(showing(&mut harness).is_some());
    }

    #[test]
    fn a_press_takes_the_words_down_and_a_control_with_none_shows_none() {
        let mut harness = harness();
        let one = middle(&harness, "one");
        harness.mouse_move(one);
        harness.advance_time(TOOLTIP_DELAY * 2);
        assert!(showing(&mut harness).is_some());
        harness.mouse_button_press(Some(PointerButton::Primary));
        assert_eq!(showing(&mut harness), None, "pressed, they are in the way");
        harness.mouse_button_release(Some(PointerButton::Primary));
        // The pointer is still there, and they stay down.
        harness.advance_time(TOOLTIP_DELAY * 2);
        assert_eq!(showing(&mut harness), None);

        // Nothing to say, nothing shown, however long the pointer rests.
        let three = middle(&harness, "three");
        harness.mouse_move(Point::new(280.0, 100.0));
        harness.advance_time(Duration::from_secs(3));
        harness.mouse_move(three);
        harness.advance_time(TOOLTIP_DELAY * 4);
        assert_eq!(showing(&mut harness), None);
    }

    #[test]
    fn the_box_is_kept_inside_the_window_and_goes_over_where_it_cannot_go_under() {
        let window = Size::new(300.0, 120.0);
        let size = Size::new(100.0, 22.0);
        // In the middle, centred under.
        let control = Rect::new(140.0, 10.0, 160.0, 30.0);
        assert_eq!(
            TooltipBox::place(control, size, window),
            Point::new(100.0, 36.0)
        );
        // By the left and right edges, moved along to fit.
        let left = Rect::new(2.0, 10.0, 22.0, 30.0);
        assert_eq!(TooltipBox::place(left, size, window).x, 4.0);
        let right = Rect::new(278.0, 10.0, 298.0, 30.0);
        assert_eq!(TooltipBox::place(right, size, window).x, 196.0);
        // At the bottom, over the control and not under it.
        let low = Rect::new(140.0, 95.0, 160.0, 115.0);
        assert_eq!(TooltipBox::place(low, size, window).y, 95.0 - 6.0 - 22.0);
        // In a window too small for either, under: somewhere it must go.
        let tiny = Size::new(300.0, 30.0);
        let control = Rect::new(140.0, 5.0, 160.0, 25.0);
        assert_eq!(TooltipBox::place(control, size, tiny).y, 31.0);
    }
}
