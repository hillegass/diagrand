//! Telling how a press on a view ended, how many clicks and with which
//! keys held, as a Xilem view.
//!
//! The widget that watches is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::{PressWatch, Pressed};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};
use xilem::{Pod, ViewCtx, WidgetView};

const CONTENT: ViewId = ViewId::new(0);

/// Wraps a view so that `on_press` is told of each press let go inside
/// it: which click in a row it was, and the modifier keys held. What the
/// view does with the press itself goes on as before.
pub fn press_watch<State, Action, V, F>(child: V, on_press: F) -> PressWatched<State, Action, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, Pressed) -> Action + Send + Sync + 'static,
{
    PressWatched {
        child,
        on_press,
        on_down: false,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct PressWatched<State, Action, V, F> {
    child: V,
    on_press: F,
    on_down: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, V, F> PressWatched<State, Action, V, F> {
    /// Tells of each press as it begins, before what is inside acts on it,
    /// rather than when it is let go: for a panel that wants to know where
    /// presses begin and that a button inside may close.
    pub fn on_down(mut self) -> Self {
        self.on_down = true;
        self
    }
}

impl<State, Action, V, F> ViewMarker for PressWatched<State, Action, V, F> {}

impl<State, Action, V, F> View<State, Action, ViewCtx> for PressWatched<State, Action, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, Pressed) -> Action + Send + Sync + 'static,
{
    type Element = Pod<PressWatch>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, child_state) = ctx.with_id(CONTENT, |ctx| self.child.build(ctx, state));
        let mut watch = PressWatch::new(child.new_widget);
        if self.on_down {
            watch = watch.on_down();
        }
        let pod = ctx.with_action_widget(|ctx| ctx.create_pod(watch));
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
        if self.on_down != prev.on_down {
            PressWatch::set_on_down(&mut element, self.on_down);
        }
        ctx.with_id(CONTENT, |ctx| {
            self.child.rebuild(
                &prev.child,
                view_state,
                ctx,
                PressWatch::child_mut(&mut element).downcast(),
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
                PressWatch::child_mut(&mut element).downcast(),
            );
        });
        ctx.teardown_action_source(element);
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
                PressWatch::child_mut(&mut element).downcast(),
                state,
            ),
            // An action, so that the application is asked again what it
            // shows.
            None => match message.take_message::<Pressed>() {
                Some(pressed) => MessageResult::Action((self.on_press)(state, *pressed)),
                None => MessageResult::Stale,
            },
            Some(_) => MessageResult::Stale,
        }
    }
}
