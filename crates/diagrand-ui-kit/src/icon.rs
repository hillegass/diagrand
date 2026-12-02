//! An icon as a Xilem view.
//!
//! The widget itself, and the [`Glyph`] it shows, are in
//! `diagrand-masonry-extras`.

use std::marker::PhantomData;
use std::sync::Arc;

use diagrand_masonry_extras::{Glyph, Icon};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::{Color, Pod, ViewCtx};

/// A glyph painted in a colour, 18 pixels each way unless told otherwise.
/// `description` is what it stands for, in words, for whoever cannot see
/// it.
pub fn icon<State, Action>(
    glyph: Arc<Glyph>,
    color: Color,
    description: impl Into<String>,
) -> IconView<State, Action> {
    IconView {
        glyph,
        color,
        description: description.into(),
        side: 18.0,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct IconView<State, Action> {
    glyph: Arc<Glyph>,
    color: Color,
    description: String,
    side: f64,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action> IconView<State, Action> {
    /// The same at another size, in pixels each way.
    pub fn side(mut self, side: f64) -> Self {
        self.side = side;
        self
    }
}

impl<State, Action> ViewMarker for IconView<State, Action> {}

impl<State, Action> View<State, Action, ViewCtx> for IconView<State, Action>
where
    State: 'static,
    Action: 'static,
{
    type Element = Pod<Icon>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = Icon::new(self.glyph.clone(), self.color)
            .with_side(self.side)
            .with_description(self.description.clone());
        (ctx.create_pod(widget), ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        if !Arc::ptr_eq(&prev.glyph, &self.glyph) && prev.glyph != self.glyph {
            Icon::set_glyph(&mut element, self.glyph.clone());
        }
        if prev.color != self.color {
            Icon::set_color(&mut element, self.color);
        }
        if prev.description != self.description {
            Icon::set_description(&mut element, self.description.clone());
        }
        if prev.side != self.side {
            Icon::set_side(&mut element, self.side);
        }
    }

    fn teardown(&self, (): &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}

    fn message(
        &self,
        (): &mut Self::ViewState,
        _message: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        _state: &mut State,
    ) -> MessageResult<Action> {
        // An icon reports nothing.
        MessageResult::Stale
    }
}
