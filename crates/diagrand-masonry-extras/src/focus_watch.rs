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
    AccessCtx, ActionCtx, ChildrenIds, ErasedAction, LayoutCtx, MeasureCtx, NewWidget, PaintCtx,
    PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetId, WidgetMut,
    WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, Size};
use masonry::layout::{LenReq, Length};
use masonry::widgets::{TextAction, TextArea, TextInput};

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
    /// The text of the field it holds as last known, where it is to bring
    /// the place of each edit into sight ([`with_following`]).
    ///
    /// [`with_following`]: Self::with_following
    following: Option<String>,
}

impl FocusWatch {
    pub fn new(child: NewWidget<impl Widget + ?Sized>) -> Self {
        Self {
            child: child.erased().to_pod(),
            label: None,
            following: None,
        }
    }

    /// Has it bring the place of each edit into sight, for a field of
    /// several lines inside something that scrolls: a text area does not
    /// ask for its caret to be shown, so that typing at the foot of what
    /// can be seen goes on out of sight. `text` is what the field holds
    /// now. When the field reports that its text has changed, the line
    /// the change begins on is asked to be scrolled to, with a line above
    /// and below it. Lines are taken to be of one height and not to wrap,
    /// which holds for a field whose width is not constrained. Moving the
    /// caret without changing the text is not followed: nothing is
    /// reported of it.
    pub fn with_following(mut self, text: Option<String>) -> Self {
        self.following = text;
        self
    }

    /// Selects so much of the text of the field it holds, from one byte to
    /// another, if what it holds is a text field: a line a program wants
    /// looked at. Returns whether it holds one. Neither index may fall
    /// inside a character.
    pub fn select(this: &mut WidgetMut<'_, Self>, start: usize, end: usize) -> bool {
        let mut child = this.ctx.get_mut(&mut this.widget.child);
        let Some(mut field) = child.try_downcast::<TextInput>() else {
            return false;
        };
        let mut area = TextInput::text_mut(&mut field);
        TextArea::select_byte_range(&mut area, start, end);
        true
    }

    /// The runtime equivalent of [`with_following`](Self::with_following):
    /// what the field holds now, as the application has it.
    pub fn set_following(this: &mut WidgetMut<'_, Self>, text: Option<String>) {
        this.widget.following = text;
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

    fn on_action(
        &mut self,
        ctx: &mut ActionCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        action: &ErasedAction,
        _source: WidgetId,
    ) {
        let (Some(was), Some(TextAction::Changed(now))) =
            (&self.following, action.downcast_ref::<TextAction>())
        else {
            return;
        };
        // The line the two first differ on: where the edit was made.
        let same = was
            .bytes()
            .zip(now.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        let line = now.as_bytes()[..same]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count();
        // The field is still as tall as it was before the edit, so a
        // line's height is reckoned from the lines it then had.
        let lines = was.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let each = ctx.content_box().height() / lines as f64;
        let top = each * line as f64;
        if each.is_finite() && each > 0.0 {
            ctx.request_scroll_to(Rect::new(0.0, top - each, 1.0, top + 2.0 * each));
        }
        self.following = Some(now.clone());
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

    /// Told to follow edits, it asks whatever scrolls it to bring the line
    /// an edit is on into sight: a field of many lines in a portal, typed
    /// in at its end, is scrolled to its end.
    #[test]
    fn an_edit_out_of_sight_is_scrolled_to() {
        use masonry::widgets::Portal;
        let field = WidgetTag::<TextArea<true>>::named("field");
        let portal = WidgetTag::<Portal<FocusWatch>>::named("portal");
        let text: String = (1..=60).map(|line| format!("line {line}\n")).collect();
        let build = |following: Option<String>| {
            let watch = FocusWatch::new(TextArea::new_editable(&text).prepare().with_tag(field))
                .with_following(following);
            TestHarness::create_with(
                DefaultProperties::default(),
                Portal::new(watch.prepare())
                    .prepare()
                    .with_tag(portal)
                    .with_props(PropertySet::default()),
                TestHarnessParams::default().with_size((200, 100)),
            )
        };
        let scrolled = |harness: &mut TestHarness<Portal<FocusWatch>>| {
            harness.get_widget(portal).inner().get_viewport_pos().y
        };
        // Typed in at its end, where the caret is put by selecting what
        // is there: followed, the foot of the text comes into sight.
        for (following, follows) in [(Some(text.clone()), true), (None, false)] {
            let mut harness = build(following);
            assert_eq!(scrolled(&mut harness), 0.0);
            harness.focus_on(field);
            harness.edit_widget(field, |mut area| {
                TextArea::select_text(&mut area, "line 60\n");
            });
            harness.keyboard_type_chars("the end");
            assert_eq!(scrolled(&mut harness) > 100.0, follows);
        }
    }
    /// A program selects some of the text of the field it holds: what is
    /// typed next goes in its place, the keys given to the field after.
    #[test]
    fn some_of_the_fields_text_is_selected_from_outside() {
        let area = WidgetTag::<TextArea<true>>::named("area");
        let field = TextInput::from_text_area(
            TextArea::new_editable("one\ntwo\nthree")
                .prepare()
                .with_tag(area),
        );
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            FocusWatch::new(field.prepare())
                .prepare()
                .with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((200, 100)),
        );
        let held = harness.edit_root_widget(|mut watch| FocusWatch::select(&mut watch, 4, 7));
        assert!(held);
        harness.focus_on(area);
        harness.keyboard_type_chars("2");
        assert_eq!(
            harness.get_widget(area).inner().text().to_string(),
            "one\n2\nthree"
        );
        // Round something that is no field, there is nothing to select in.
        let mut other = TestHarness::create_with(
            DefaultProperties::default(),
            FocusWatch::new(TextArea::new_editable("x").prepare())
                .prepare()
                .with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((200, 100)),
        );
        assert!(!other.edit_root_widget(|mut watch| FocusWatch::select(&mut watch, 0, 1)));
    }
}
