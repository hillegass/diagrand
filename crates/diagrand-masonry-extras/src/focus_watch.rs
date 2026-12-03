//! Telling when the keys come to a part of a window, or leave it.
//!
//! A widget hears when it gains the focus itself, and a container hears
//! when something inside it does, but neither says so to the application.
//! An application sometimes has to know: while a field is being typed in,
//! a key that would otherwise run a command by itself must not, and on
//! some systems it is the system's menu bar that would take the key, long
//! before any widget sees it. This widget is wrapped round the field, or
//! round anything else, and reports each time the focus comes inside it or
//! goes out again.

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesMut,
    PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Size};
use masonry::layout::{LenReq, Length};

/// Reported when the focus comes to something inside the widget (`true`)
/// or leaves for somewhere outside it (`false`). Moving from one thing
/// inside to another is not reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusWithin(pub bool);

/// A widget that holds one other and reports when the focus is inside it.
/// It draws nothing and takes exactly the room of what it holds.
pub struct FocusWatch {
    child: WidgetPod<dyn Widget>,
    /// What it holds is about, in a word: told to whoever cannot see it,
    /// and how a test finds it.
    label: Option<String>,
}

impl FocusWatch {
    pub fn new(child: NewWidget<impl Widget + ?Sized>) -> Self {
        Self {
            child: child.erased().to_pod(),
            label: None,
        }
    }

    pub fn with_label(mut self, label: Option<String>) -> Self {
        self.label = label;
        self
    }

    /// What it holds is about, if it was said.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    pub fn set_label(this: &mut WidgetMut<'_, Self>, label: Option<String>) {
        this.widget.label = label;
        this.ctx.request_accessibility_update();
    }

    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for FocusWatch {
    type Action = FocusWithin;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::ChildFocusChanged(inside) = event {
            ctx.submit_action::<FocusWithin>(FocusWithin(*inside));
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
        if let Some(label) = &self.label {
            node.set_label(label.clone());
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

#[cfg(test)]
mod tests {
    use masonry::core::{DefaultProperties, PropertySet, WidgetTag};
    use masonry::widgets::TextArea;
    use masonry_testing::{TestHarness, TestHarnessParams};

    use super::*;

    #[test]
    fn the_focus_coming_and_going_is_reported() {
        let field = WidgetTag::<TextArea<true>>::named("field");
        let widget = FocusWatch::new(TextArea::new_editable("12").prepare().with_tag(field));
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((200, 100)),
        );
        // What the field itself reports is passed over.
        let reported = |harness: &mut TestHarness<FocusWatch>| {
            let mut all = Vec::new();
            while let Some((action, _)) = harness.pop_action_erased() {
                if let Some(focus) = action.downcast_ref::<FocusWithin>() {
                    all.push(*focus);
                }
            }
            all
        };
        assert_eq!(reported(&mut harness), []);
        harness.focus_on(field);
        assert_eq!(reported(&mut harness), [FocusWithin(true)]);
        // Typing in the field changes nothing about where the focus is.
        harness.keyboard_type_chars("3");
        assert_eq!(reported(&mut harness), []);
        harness.clear_focus();
        assert_eq!(reported(&mut harness), [FocusWithin(false)]);
    }
}
