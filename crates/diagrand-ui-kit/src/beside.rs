//! A panel hung beside a control, kept inside the window, as a Xilem view.
//!
//! The widget is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::Beside;
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};
use xilem::masonry::kurbo::Rect;
use xilem::{Pod, ViewCtx, WidgetView};

const CONTENT: ViewId = ViewId::new(0);

/// Puts a view to the left of `anchor` (a place in the window), its top
/// level with the anchor's, moved as it must be to stay inside: the view
/// this is given all the room of, a layer over the window.
pub fn beside<State, Action, V>(child: V, anchor: Rect) -> BesideView<State, Action, V>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    BesideView {
        child,
        anchor,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct BesideView<State, Action, V> {
    child: V,
    anchor: Rect,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, V> ViewMarker for BesideView<State, Action, V> {}

impl<State, Action, V> View<State, Action, ViewCtx> for BesideView<State, Action, V>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    type Element = Pod<Beside>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, child_state) = ctx.with_id(CONTENT, |ctx| self.child.build(ctx, state));
        let pod = ctx.create_pod(Beside::new(child.new_widget, self.anchor));
        (pod, child_state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) {
        if prev.anchor != self.anchor {
            Beside::set_anchor(&mut element, self.anchor);
        }
        ctx.with_id(CONTENT, |ctx| {
            self.child.rebuild(
                &prev.child,
                view_state,
                ctx,
                Beside::child_mut(&mut element).downcast(),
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
            self.child
                .teardown(view_state, ctx, Beside::child_mut(&mut element).downcast());
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_first() {
            Some(CONTENT) => self.child.message(
                view_state,
                message,
                Beside::child_mut(&mut element).downcast(),
                state,
            ),
            _ => MessageResult::Stale,
        }
    }
}
