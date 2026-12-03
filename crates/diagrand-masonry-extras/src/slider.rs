//! A value from 0 to 1, chosen by dragging along a track.
//!
//! Masonry has a slider, which says each time its value moves but not when
//! the pointer is let go. Something tried as it is dragged and kept once
//! at the end (a color shown on the drawing as the slider moves, and one
//! step to undo) needs to know that, and this one says it.

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerButtonEvent,
    PointerEvent, PointerUpdate, PropertiesMut, PropertiesRef, RegisterCtx, Widget, WidgetMut,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Circle, Point, Rect, Size, Stroke};
use masonry::layout::{LenReq, Length};
use masonry::peniko::Color;

/// How tall the slider is, and how wide when nothing says.
const HEIGHT: f64 = 16.0;
const WIDTH: f64 = 120.0;
/// The thumb's radius, and how thick the track is, in pixels.
const THUMB: f64 = 6.0;
const TRACK: f64 = 3.0;

/// Reported while the slider is dragged, and when it is let go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slid {
    /// From 0 at the left to 1 at the right.
    pub value: f64,
    /// Whether the pointer has been let go: until then the value is only
    /// being tried.
    pub done: bool,
}

/// The colors a slider is painted in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderColors {
    /// The track to the right of the thumb.
    pub track: Color,
    /// The track to the left of it.
    pub filled: Color,
    /// The thumb, and its edge.
    pub thumb: Color,
    pub edge: Color,
}

impl Default for SliderColors {
    fn default() -> Self {
        Self {
            track: Color::from_rgb8(0xC8, 0xC8, 0xC8),
            filled: Color::from_rgb8(0x3D, 0x86, 0xF7),
            thumb: Color::WHITE,
            edge: Color::from_rgb8(0x80, 0x80, 0x80),
        }
    }
}

/// A slider for a value from 0 to 1. With no value (`None`) it shows no
/// thumb, for something whose value is not one (Mixed), until it is moved.
pub struct Slider {
    value: Option<f64>,
    colors: SliderColors,
    size: Size,
    held: bool,
}

impl Slider {
    pub fn new(value: Option<f64>) -> Self {
        Self {
            value: value.map(|value| value.clamp(0.0, 1.0)),
            colors: SliderColors::default(),
            size: Size::ZERO,
            held: false,
        }
    }

    pub fn with_colors(mut self, colors: SliderColors) -> Self {
        self.colors = colors;
        self
    }

    /// The value it shows.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Shows another value. While it is being dragged it keeps its own.
    pub fn set_value(this: &mut WidgetMut<'_, Self>, value: Option<f64>) {
        let value = value.map(|value| value.clamp(0.0, 1.0));
        if this.widget.held || this.widget.value == value {
            return;
        }
        this.widget.value = value;
        this.ctx.request_paint_only();
    }

    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: SliderColors) {
        this.widget.colors = colors;
        this.ctx.request_paint_only();
    }

    /// The part of its width the thumb's middle can be in.
    fn run(&self) -> (f64, f64) {
        (
            THUMB + 1.0,
            (self.size.width - THUMB - 1.0).max(THUMB + 1.0),
        )
    }

    fn take(&mut self, at: Point) {
        let (from, to) = self.run();
        let share = if to > from {
            (at.x - from) / (to - from)
        } else {
            0.0
        };
        self.value = Some(share.clamp(0.0, 1.0));
    }
}

impl Widget for Slider {
    type Action = Slid;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                self.held = true;
                self.take(ctx.local_position(state.position));
                ctx.capture_pointer();
                if let Some(value) = self.value {
                    ctx.submit_action::<Slid>(Slid { value, done: false });
                }
                ctx.request_paint_only();
                ctx.set_handled();
            }
            PointerEvent::Move(PointerUpdate { current, .. }) if self.held => {
                let before = self.value;
                self.take(ctx.local_position(current.position));
                if let Some(value) = self.value
                    && self.value != before
                {
                    ctx.submit_action::<Slid>(Slid { value, done: false });
                }
                ctx.request_paint_only();
            }
            PointerEvent::Up(..) | PointerEvent::Cancel(..) => {
                if std::mem::take(&mut self.held)
                    && let Some(value) = self.value
                {
                    ctx.submit_action::<Slid>(Slid { value, done: true });
                    ctx.request_paint_only();
                }
            }
            _ => {}
        }
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        match (axis, len_req) {
            (Axis::Vertical, _) => Length::const_px(HEIGHT),
            (Axis::Horizontal, LenReq::FitContent(space)) => space,
            (Axis::Horizontal, _) => Length::const_px(WIDTH),
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.size = size;
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let middle = self.size.height / 2.0;
        let (from, to) = self.run();
        let track = Rect::new(from, middle - TRACK / 2.0, to, middle + TRACK / 2.0)
            .to_rounded_rect(TRACK / 2.0);
        painter.fill(track, self.colors.track).draw();
        let Some(value) = self.value else {
            return;
        };
        let x = from + (to - from) * value;
        let filled = Rect::new(from, middle - TRACK / 2.0, x, middle + TRACK / 2.0)
            .to_rounded_rect(TRACK / 2.0);
        painter.fill(filled, self.colors.filled).draw();
        let thumb = Circle::new(Point::new(x, middle), THUMB);
        painter.fill(thumb, self.colors.thumb).draw();
        painter
            .stroke(thumb, &Stroke::new(1.0), self.colors.edge)
            .draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::Slider
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(1.0);
        if let Some(value) = self.value {
            node.set_numeric_value(value);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

#[cfg(test)]
mod tests {
    use masonry::core::{DefaultProperties, PropertySet};
    use masonry_testing::{TestHarness, TestHarnessParams};

    use super::*;

    #[test]
    fn a_value_is_tried_as_it_is_dragged_and_given_when_let_go() {
        let widget = Slider::new(None);
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((114, 16)),
        );
        let slid = |harness: &mut TestHarness<Slider>| {
            let mut all = Vec::new();
            while let Some((action, _)) = harness.pop_action::<Slid>() {
                all.push(action);
            }
            all
        };
        // The thumb's middle runs from 7 to 107: the middle is a half.
        harness.mouse_move(Point::new(57.0, 8.0));
        harness.mouse_button_press(None);
        assert_eq!(
            slid(&mut harness),
            [Slid {
                value: 0.5,
                done: false
            }]
        );
        // Dragged past the end and let go outside it: all, and given.
        harness.mouse_move(Point::new(400.0, 50.0));
        harness.mouse_button_release(None);
        assert_eq!(
            slid(&mut harness),
            [
                Slid {
                    value: 1.0,
                    done: false
                },
                Slid {
                    value: 1.0,
                    done: true
                }
            ]
        );
        // Without a button held, moving the pointer changes nothing.
        harness.mouse_move(Point::new(10.0, 8.0));
        assert_eq!(slid(&mut harness), []);
        // Told another value, it shows it.
        harness.edit_root_widget(|mut widget| {
            Slider::set_value(&mut widget, Some(0.25));
            assert_eq!(widget.widget.value(), Some(0.25));
        });
    }
}
