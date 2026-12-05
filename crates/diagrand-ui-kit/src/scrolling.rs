//! Something that scrolls and can be told what to bring into sight.
//!
//! Xilem's `portal` scrolls what it holds and says nothing more; Masonry's
//! `Portal` under it can be asked to show a place (`pan_viewport_to`), but
//! only by whoever holds the widget, which a view built of views does
//! not. This is that view again with the asking added: a program that
//! selects a line of a long text can have the line shown.

use std::marker::PhantomData;

use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::masonry::kurbo::Rect;
use xilem::masonry::widgets::Portal;
use xilem::{Pod, ViewCtx, WidgetView};

/// A view that scrolls what it holds, both ways, as `portal` does.
pub fn scrolling<Child, State, Action>(child: Child) -> Scrolling<Child, State, Action>
where
    State: 'static,
    Action: 'static,
    Child: WidgetView<State, Action>,
{
    Scrolling {
        child,
        must_fill: false,
        showing: None,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Scrolling<V, State, Action> {
    child: V,
    must_fill: bool,
    showing: Option<(u64, f64, f64)>,
    phantom: PhantomData<fn(State) -> Action>,
}

impl<V, State, Action> Scrolling<V, State, Action> {
    /// Whether what it holds is made at least as big as the room there is.
    pub fn must_fill(mut self, must_fill: bool) -> Self {
        self.must_fill = must_fill;
        self
    }

    /// Brings a band of what it holds into sight, from its left edge, when
    /// this is first said or said otherwise than before: from so far down
    /// to so far down, each a share of its height from 0 at the top to 1
    /// at the foot. The number is there so that the same band can be
    /// asked for twice. It scrolls no further than it must, and not at
    /// all if the band can be seen.
    pub fn showing(mut self, band: Option<(u64, f64, f64)>) -> Self {
        self.showing = band;
        self
    }
}

impl<V, State, Action> ViewMarker for Scrolling<V, State, Action> {}

impl<Child, State, Action> View<State, Action, ViewCtx> for Scrolling<Child, State, Action>
where
    Child: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<Portal<Child::Widget>>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, child_state) = self.child.build(ctx, state);
        let pod = ctx.create_pod(Portal::new(child.new_widget).content_must_fill(self.must_fill));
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
        if self.must_fill != prev.must_fill {
            Portal::set_content_must_fill(&mut element, self.must_fill);
        }
        {
            let child = Portal::child_mut(&mut element);
            self.child
                .rebuild(&prev.child, view_state, ctx, child, state);
        }
        if prev.showing != self.showing
            && let Some((_, from, to)) = self.showing
        {
            let height = Portal::child_mut(&mut element).ctx.border_box().height();
            let band = Rect::new(
                0.0,
                height * from.clamp(0.0, 1.0),
                1.0,
                height * to.clamp(0.0, 1.0),
            );
            Portal::pan_viewport_to(&mut element, band);
        }
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let child = Portal::child_mut(&mut element);
        self.child.teardown(view_state, ctx, child);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<Action> {
        let child = Portal::child_mut(&mut element);
        self.child.message(view_state, message, child, state)
    }
}
