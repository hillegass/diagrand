//! A few words shown beside a view while the pointer rests on it, as a
//! Xilem view.
//!
//! The widget that shows them is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::{TooltipColors, Tooltipped};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};
use xilem::{Pod, ViewCtx, WidgetView};

const CONTENT: ViewId = ViewId::new(0);

/// Wraps a view so that `text` is shown beside it while the pointer rests
/// on it: what a button with no words on it is for. With no text the view
/// is as it was.
pub fn tooltip<State, Action, V>(child: V, text: impl Into<String>) -> Tipped<State, Action, V>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    Tipped {
        child,
        text: text.into(),
        colors: TooltipColors::default(),
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Tipped<State, Action, V> {
    child: V,
    text: String,
    colors: TooltipColors,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, V> Tipped<State, Action, V> {
    /// The words in other colours than the toolkit's own dark ones. They
    /// are taken when the view is made.
    pub fn colors(mut self, colors: TooltipColors) -> Self {
        self.colors = colors;
        self
    }
}

impl<State, Action, V> ViewMarker for Tipped<State, Action, V> {}

impl<State, Action, V> View<State, Action, ViewCtx> for Tipped<State, Action, V>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    type Element = Pod<Tooltipped>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, child_state) = ctx.with_id(CONTENT, |ctx| self.child.build(ctx, state));
        let widget = Tooltipped::new(child.new_widget, self.text.clone()).with_colors(self.colors);
        (ctx.create_pod(widget), child_state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) {
        if prev.text != self.text {
            Tooltipped::set_text(&mut element, self.text.clone());
        }
        ctx.with_id(CONTENT, |ctx| {
            self.child.rebuild(
                &prev.child,
                view_state,
                ctx,
                Tooltipped::child_mut(&mut element).downcast(),
                state,
            );
        });
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(CONTENT, |ctx| {
            self.child.teardown(
                view_state,
                ctx,
                Tooltipped::child_mut(&mut element).downcast(),
            );
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<Action> {
        // The words report nothing: whatever comes is for what is inside.
        match message.take_first() {
            Some(CONTENT) => self.child.message(
                view_state,
                message,
                Tooltipped::child_mut(&mut element).downcast(),
                state,
            ),
            _ => MessageResult::Stale,
        }
    }
}
