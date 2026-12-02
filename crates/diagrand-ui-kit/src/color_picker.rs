//! The colour picker as a Xilem view.
//!
//! The widget itself is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::{ColorPicker, Picked};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::{Pod, ViewCtx};

/// A colour picker showing a colour: red, green, blue and how much of it
/// shows. `on_pick` is given each colour the pointer passes over while it
/// is held down, with `false`, and the one it is let go at with `true`.
pub fn color_picker<State, Action, F>(rgba: [u8; 4], on_pick: F) -> Picker<State, F>
where
    F: Fn(&mut State, [u8; 4], bool) -> Action + Send + Sync + 'static,
{
    Picker {
        rgba,
        on_pick,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Picker<State, F> {
    rgba: [u8; 4],
    on_pick: F,
    phantom: PhantomData<fn() -> State>,
}

impl<State, F> ViewMarker for Picker<State, F> {}

impl<State, Action, F> View<State, Action, ViewCtx> for Picker<State, F>
where
    State: 'static,
    F: Fn(&mut State, [u8; 4], bool) -> Action + Send + Sync + 'static,
{
    type Element = Pod<ColorPicker>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        (
            ctx.with_action_widget(|ctx| ctx.create_pod(ColorPicker::new(self.rgba))),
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
        // The widget keeps the colour it shows if this is that colour, so
        // a colour it reported coming back to it changes nothing.
        if prev.rgba != self.rgba {
            ColorPicker::set_color(&mut element, self.rgba);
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
        match message.take_message::<Picked>() {
            // An action, so that the application is asked again what it
            // shows.
            Some(picked) => MessageResult::Action((self.on_pick)(state, picked.rgba, picked.done)),
            None => MessageResult::Stale,
        }
    }
}
