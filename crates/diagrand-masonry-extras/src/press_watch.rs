//! Telling how a press on something ended: how many clicks in a row it
//! was, and which modifier keys were held.
//!
//! A button says that it was pressed, and with which pointer button, but
//! not whether that was the second click of a double click, nor whether
//! Shift was held. Some controls mean more by those: a tool in a drawing
//! program is taken for one use by a click, and kept by a double click or
//! a click with Shift. This widget is wrapped round the button, or round
//! anything else, and reports each press that is let go inside it, with
//! the count and the modifiers. What it holds goes on working as before:
//! the button still reports its own press.

use masonry::accesskit::{Node, Role};
use masonry::core::PointerButton;
use masonry::core::keyboard::Modifiers;
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent,
    PropertiesMut, PropertiesRef, RegisterCtx, Widget, WidgetMut, WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, Size};
use masonry::layout::{LenReq, Length};

/// Reported when a press inside the widget is let go inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pressed {
    /// Which click in a row this was: 1 for a single click, 2 for the
    /// second of a double click, and so on, as the system counts them.
    pub count: u8,
    /// The modifier keys held when it was let go.
    pub modifiers: Modifiers,
    /// Where the widget is in the window, in the window's coordinates:
    /// for whoever wants to put something beside it.
    pub place: Rect,
    /// Which button of the pointer it was, if the system said.
    pub button: Option<PointerButton>,
    /// Where the pointer was, in the window's coordinates: for a menu put
    /// where it was pressed.
    pub at: Point,
}

impl Pressed {
    /// Whether this is a press for a menu of what can be done: with the
    /// second button, or with Control held, as on a Mac.
    pub fn asks_for_menu(&self) -> bool {
        self.button == Some(PointerButton::Secondary) || self.modifiers.ctrl()
    }

    /// Whether it was the first button, or one the system did not name.
    pub fn is_primary(&self) -> bool {
        matches!(self.button, None | Some(PointerButton::Primary))
    }
}

/// A widget that holds one other and reports each press let go inside it,
/// or, made [`on_down`](Self::on_down), each press as it begins. It draws
/// nothing and takes exactly the room of what it holds.
pub struct PressWatch {
    child: WidgetPod<dyn Widget>,
    /// Whether a press began inside, and has not yet been let go.
    down: bool,
    /// Whether a press is reported as it begins rather than when let go.
    on_down: bool,
}

impl PressWatch {
    pub fn new(child: NewWidget<impl Widget + ?Sized>) -> Self {
        Self {
            child: child.erased().to_pod(),
            down: false,
            on_down: false,
        }
    }

    /// Reports each press as it begins, before anything held has acted on
    /// it. A press that ends in a button inside closing what holds this
    /// widget would otherwise be reported by a widget that is gone, which
    /// Xilem logs as an error; whoever only wants to know where presses
    /// begin wants this.
    pub fn on_down(mut self) -> Self {
        self.on_down = true;
        self
    }

    pub fn set_on_down(this: &mut WidgetMut<'_, Self>, on_down: bool) {
        this.widget.on_down = on_down;
    }

    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for PressWatch {
    type Action = Pressed;

    // What the child does with a press is not changed: the event comes
    // here after it, and is not marked as handled.
    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(down) if self.on_down => {
                let place = ctx
                    .window_transform()
                    .transform_rect_bbox(ctx.content_box());
                let at = ctx.window_transform() * ctx.local_position(down.state.position);
                ctx.submit_action::<Pressed>(Pressed {
                    count: down.state.count,
                    modifiers: down.state.modifiers,
                    place,
                    button: down.button,
                    at,
                });
            }
            PointerEvent::Down(_) => self.down = true,
            PointerEvent::Up(up) => {
                let was_down = std::mem::take(&mut self.down);
                let at = ctx.local_position(up.state.position);
                if was_down && ctx.content_box().contains(at) {
                    let place = ctx
                        .window_transform()
                        .transform_rect_bbox(ctx.content_box());
                    ctx.submit_action::<Pressed>(Pressed {
                        count: up.state.count,
                        modifiers: up.state.modifiers,
                        place,
                        button: up.button,
                        at: ctx.window_transform() * at,
                    });
                }
            }
            PointerEvent::Cancel(_) => self.down = false,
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
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

#[cfg(test)]
mod tests {
    use masonry::core::{
        DefaultProperties, PointerButton, PointerButtonEvent, PointerInfo, PointerState,
        PointerType, PropertySet,
    };
    use masonry::dpi::PhysicalPosition;
    use masonry::widgets::{Button, ButtonPress};
    use masonry_testing::{TestHarness, TestHarnessParams};

    use super::*;

    /// A press and a release at a place, as the system would send them.
    fn click(
        harness: &mut TestHarness<PressWatch>,
        at: (f64, f64),
        count: u8,
        modifiers: Modifiers,
    ) {
        let state = PointerState {
            position: PhysicalPosition::new(at.0, at.1),
            count,
            modifiers,
            ..PointerState::default()
        };
        let pointer = PointerInfo {
            pointer_id: None,
            persistent_device_id: None,
            pointer_type: PointerType::Mouse,
        };
        harness.mouse_move((at.0, at.1));
        let event = |state: PointerState| PointerButtonEvent {
            button: Some(PointerButton::Primary),
            pointer,
            state,
        };
        harness.process_pointer_event(PointerEvent::Down(event(state.clone())));
        harness.process_pointer_event(PointerEvent::Up(event(state)));
    }

    #[test]
    fn a_press_says_how_many_clicks_and_which_keys() {
        let widget = PressWatch::new(Button::with_text("Tool").prepare());
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((200, 100)),
        );
        let reported = |harness: &mut TestHarness<PressWatch>| {
            let (mut pressed, mut buttons) = (Vec::new(), 0);
            while let Some((action, _)) = harness.pop_action_erased() {
                if let Some(press) = action.downcast_ref::<Pressed>() {
                    pressed.push(*press);
                }
                buttons += usize::from(action.downcast_ref::<ButtonPress>().is_some());
            }
            (pressed, buttons)
        };
        let middle = (100.0, 50.0);
        click(&mut harness, middle, 1, Modifiers::empty());
        click(&mut harness, middle, 2, Modifiers::empty());
        click(&mut harness, middle, 1, Modifiers::SHIFT);
        let (pressed, buttons) = reported(&mut harness);
        let said: Vec<(u8, Modifiers)> = pressed
            .iter()
            .map(|press| (press.count, press.modifiers))
            .collect();
        assert_eq!(
            said,
            [
                (1, Modifiers::empty()),
                (2, Modifiers::empty()),
                (1, Modifiers::SHIFT),
            ]
        );
        // Each says where the widget is in the window.
        assert!(
            pressed
                .iter()
                .all(|press| press.place.contains(Point::new(middle.0, middle.1)))
        );
        // The button inside still reports each press itself.
        assert_eq!(buttons, 3);
    }

    #[test]
    fn on_down_a_press_is_told_before_what_is_inside_acts_on_it() {
        let widget = PressWatch::new(Button::with_text("Swatch").prepare()).on_down();
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((200, 100)),
        );
        click(&mut harness, (100.0, 50.0), 1, Modifiers::SHIFT);
        // First the watch, as the press goes down; then the button, as it
        // is let go; and the watch says nothing more.
        let mut order = Vec::new();
        while let Some((action, _)) = harness.pop_action_erased() {
            if let Some(press) = action.downcast_ref::<Pressed>() {
                assert_eq!(press.modifiers, Modifiers::SHIFT);
                order.push("watch");
            }
            if action.downcast_ref::<ButtonPress>().is_some() {
                order.push("button");
            }
        }
        assert_eq!(order, ["watch", "button"]);
    }
}
