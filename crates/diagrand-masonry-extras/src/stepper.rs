//! A stepper: a small square beside a number, cut from corner to corner,
//! whose upper right half makes it more and whose lower left half makes
//! it less.
//!
//! Masonry has no such control; a pair of buttons does the same work in
//! twice the room. Cut on the diagonal, each half is a triangle with more
//! room round its middle than a half cut across would have, and so is
//! easier to hit. The halves are marked + and −, drawn as lines so that
//! they do not depend on a font.

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerButtonEvent,
    PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Widget, WidgetMut,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, BezPath, Line, Point, Size, Stroke};
use masonry::layout::{LenReq, Length};
use masonry::peniko::Color;

/// How wide and how tall the stepper is when nothing says, in pixels.
const WIDTH: f64 = 24.0;
const HEIGHT: f64 = 24.0;
/// How long each stroke of a mark is.
const MARK: f64 = 6.0;

/// Reported when a half of the stepper is pressed: `true` for the upper
/// right, which makes the number more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stepped {
    pub up: bool,
}

/// The colors a stepper is painted in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepperColors {
    /// Behind each half, and behind the one pressed.
    pub background: Color,
    pub pressed: Color,
    /// Its edge and the line between the halves.
    pub edge: Color,
    /// The + and the −.
    pub mark: Color,
}

impl Default for StepperColors {
    fn default() -> Self {
        Self {
            background: Color::from_rgb8(0xFF, 0xFF, 0xFF),
            pressed: Color::from_rgb8(0xE2, 0xE2, 0xE2),
            edge: Color::from_rgb8(0xC4, 0xC4, 0xC4),
            mark: Color::from_rgb8(0x40, 0x40, 0x40),
        }
    }
}

/// A stepper.
pub struct Stepper {
    colors: StepperColors,
    size: Size,
    /// The half held down, if one is.
    held: Option<bool>,
}

impl Stepper {
    pub fn new() -> Self {
        Self {
            colors: StepperColors::default(),
            size: Size::ZERO,
            held: None,
        }
    }

    pub fn with_colors(mut self, colors: StepperColors) -> Self {
        self.colors = colors;
        self
    }

    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: StepperColors) {
        this.widget.colors = colors;
        this.ctx.request_paint_only();
    }

    /// Whether a point is in the upper right half: above the diagonal from
    /// the top left corner to the bottom right.
    fn is_up(&self, at: Point) -> bool {
        let Size { width, height } = self.size;
        width <= 0.0 || at.y * width < at.x * height
    }

    /// Each half, a triangle.
    fn half(&self, up: bool) -> BezPath {
        let Size { width, height } = self.size;
        let corner = if up {
            Point::new(width, 0.0)
        } else {
            Point::new(0.0, height)
        };
        let mut path = BezPath::new();
        path.move_to((0.0, 0.0));
        path.line_to(corner);
        path.line_to((width, height));
        path.close_path();
        path
    }

    /// Where a half's mark goes: the middle of its triangle.
    fn middle(&self, up: bool) -> Point {
        let Size { width, height } = self.size;
        if up {
            Point::new(width * 2.0 / 3.0, height / 3.0)
        } else {
            Point::new(width / 3.0, height * 2.0 / 3.0)
        }
    }
}

impl Default for Stepper {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Stepper {
    type Action = Stepped;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                let up = self.is_up(ctx.local_position(state.position));
                self.held = Some(up);
                ctx.capture_pointer();
                ctx.submit_action::<Stepped>(Stepped { up });
                ctx.request_paint_only();
                ctx.set_handled();
            }
            PointerEvent::Up(..) | PointerEvent::Cancel(..) if self.held.is_some() => {
                self.held = None;
                ctx.request_paint_only();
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
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        match axis {
            Axis::Horizontal => Length::const_px(WIDTH),
            Axis::Vertical => Length::const_px(HEIGHT),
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
        for up in [true, false] {
            let behind = if self.held == Some(up) {
                self.colors.pressed
            } else {
                self.colors.background
            };
            painter.fill(self.half(up), behind).draw();
        }
        // Square to its corners, so that the halves fill all of it (the
        // owner's wish, 3 December 2026).
        let whole = self.size.to_rect().inset(-0.5);
        painter
            .stroke(whole, &Stroke::new(1.0), self.colors.edge)
            .draw();
        painter
            .stroke(
                Line::new((0.0, 0.0), (self.size.width, self.size.height)),
                &Stroke::new(1.0),
                self.colors.edge,
            )
            .draw();
        // A + in the upper right half and a − in the lower left.
        let stroke = Stroke::new(1.25);
        for up in [true, false] {
            let at = self.middle(up);
            painter
                .stroke(
                    Line::new(
                        Point::new(at.x - MARK / 2.0, at.y),
                        Point::new(at.x + MARK / 2.0, at.y),
                    ),
                    &stroke,
                    self.colors.mark,
                )
                .draw();
            if up {
                painter
                    .stroke(
                        Line::new(
                            Point::new(at.x, at.y - MARK / 2.0),
                            Point::new(at.x, at.y + MARK / 2.0),
                        ),
                        &stroke,
                        self.colors.mark,
                    )
                    .draw();
            }
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::SpinButton
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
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
    fn the_upper_right_half_steps_up_and_the_lower_left_down() {
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            Stepper::new().prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((24, 24)),
        );
        let stepped = |harness: &mut TestHarness<Stepper>| {
            let mut all = Vec::new();
            while let Some((action, _)) = harness.pop_action::<Stepped>() {
                all.push(action);
            }
            all
        };
        // Near each mark, and either side of the diagonal near its middle.
        for (x, y, up) in [
            (16.0, 8.0, true),
            (8.0, 16.0, false),
            (13.0, 11.0, true),
            (11.0, 13.0, false),
        ] {
            harness.mouse_move(Point::new(x, y));
            harness.mouse_button_press(None);
            harness.mouse_button_release(None);
            assert_eq!(stepped(&mut harness), [Stepped { up }], "at {x},{y}");
        }
        // Moving over it does nothing.
        harness.mouse_move(Point::new(16.0, 8.0));
        assert_eq!(stepped(&mut harness), []);
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            harness
                .render()
                .save(std::path::Path::new(&directory).join("stepper.png"))
                .unwrap();
        }
    }
}
