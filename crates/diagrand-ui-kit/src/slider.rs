//! The slider as a Xilem view.
//!
//! The widget itself is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::{Slid, Slider, SliderColors};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::{Pod, ViewCtx};

/// A slider showing a value from 0 to 1, or none (Mixed). `on_slide` is
/// given each value while it is dragged, with `false`, and the one it is
/// let go at with `true`.
pub fn slider<State, Action, F>(value: Option<f64>, on_slide: F) -> SliderView<State, F>
where
    F: Fn(&mut State, f64, bool) -> Action + Send + Sync + 'static,
{
    SliderView {
        value,
        colors: SliderColors::default(),
        on_slide,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct SliderView<State, F> {
    value: Option<f64>,
    colors: SliderColors,
    on_slide: F,
    phantom: PhantomData<fn() -> State>,
}

impl<State, F> SliderView<State, F> {
    /// Paints it in these colors.
    pub fn colors(mut self, colors: SliderColors) -> Self {
        self.colors = colors;
        self
    }
}

impl<State, F> ViewMarker for SliderView<State, F> {}

impl<State, Action, F> View<State, Action, ViewCtx> for SliderView<State, F>
where
    State: 'static,
    F: Fn(&mut State, f64, bool) -> Action + Send + Sync + 'static,
{
    type Element = Pod<Slider>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        (
            ctx.with_action_widget(|ctx| {
                ctx.create_pod(Slider::new(self.value).with_colors(self.colors))
            }),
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
        if prev.value != self.value {
            Slider::set_value(&mut element, self.value);
        }
        if prev.colors != self.colors {
            Slider::set_colors(&mut element, self.colors);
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
        match message.take_message::<Slid>() {
            // An action, so that the application is asked again what it
            // shows.
            Some(slid) => MessageResult::Action((self.on_slide)(state, slid.value, slid.done)),
            None => MessageResult::Stale,
        }
    }
}
