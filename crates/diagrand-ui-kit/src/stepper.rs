//! The stepper as a Xilem view.
//!
//! The widget itself is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::{Stepped, Stepper, StepperColors};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::{Pod, ViewCtx};

/// A stepper. `on_step` is told `true` when its upper half is pressed,
/// for more, and `false` for its lower, for less.
pub fn stepper<State, Action, F>(on_step: F) -> StepperView<State, F>
where
    F: Fn(&mut State, bool) -> Action + Send + Sync + 'static,
{
    StepperView {
        colors: StepperColors::default(),
        on_step,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct StepperView<State, F> {
    colors: StepperColors,
    on_step: F,
    phantom: PhantomData<fn() -> State>,
}

impl<State, F> StepperView<State, F> {
    /// Paints it in these colors.
    pub fn colors(mut self, colors: StepperColors) -> Self {
        self.colors = colors;
        self
    }
}

impl<State, F> ViewMarker for StepperView<State, F> {}

impl<State, Action, F> View<State, Action, ViewCtx> for StepperView<State, F>
where
    State: 'static,
    F: Fn(&mut State, bool) -> Action + Send + Sync + 'static,
{
    type Element = Pod<Stepper>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        (
            ctx.with_action_widget(|ctx| ctx.create_pod(Stepper::new().with_colors(self.colors))),
            (),
        )
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        if prev.colors != self.colors {
            Stepper::set_colors(&mut element, self.colors);
        }
    }

    fn teardown(
        &self,
        (): &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.teardown_action_source(element);
    }

    fn message(
        &self,
        (): &mut Self::ViewState,
        message: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_message::<Stepped>() {
            // An action, so that the application is asked again what it
            // shows.
            Some(stepped) => MessageResult::Action((self.on_step)(state, stepped.up)),
            None => MessageResult::Stale,
        }
    }
}
