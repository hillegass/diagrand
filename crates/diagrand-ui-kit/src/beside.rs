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
        right: false,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct BesideView<State, Action, V> {
    child: V,
    anchor: Rect,
    right: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, V> BesideView<State, Action, V> {
    /// Puts it to the right of the anchor where there is room, as a menu
    /// at the pointer goes.
    pub fn to_the_right(mut self) -> Self {
        self.right = true;
        self
    }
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
        let mut beside = Beside::new(child.new_widget, self.anchor);
        if self.right {
            beside = beside.to_the_right();
        }
        let pod = ctx.create_pod(beside);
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
        if prev.right != self.right {
            Beside::set_right(&mut element, self.right);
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
