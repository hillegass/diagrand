//! One line of words that ends in an ellipsis where it is cut, as a Xilem
//! view. The widget is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::ElidedLabel;
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::{Color, Pod, ViewCtx};

/// Words in one line, as wide as they need or as they are given,
/// whichever is less, cut short with "…" where they have too little room.
pub fn elided_label<State, Action>(
    text: impl Into<String>,
    size: f32,
    color: Color,
) -> ElidedLabelView<State, Action> {
    ElidedLabelView {
        text: text.into(),
        size,
        color,
        bold: false,
        wraps: false,
        centered: false,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ElidedLabelView<State, Action> {
    text: String,
    size: f32,
    color: Color,
    bold: bool,
    wraps: bool,
    centered: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action> ElidedLabelView<State, Action> {
    /// In bold.
    pub fn bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    /// Drawn in the middle of its room.
    pub fn centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    /// Broken into lines to fit its room, as a paragraph, not cut short.
    pub fn wraps(mut self, wraps: bool) -> Self {
        self.wraps = wraps;
        self
    }
}

impl<State, Action> ViewMarker for ElidedLabelView<State, Action> {}

impl<State, Action> View<State, Action, ViewCtx> for ElidedLabelView<State, Action>
where
    State: 'static,
    Action: 'static,
{
    type Element = Pod<ElidedLabel>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = ElidedLabel::new(self.text.clone(), self.size, self.color)
            .with_bold(self.bold)
            .with_wrapping(self.wraps)
            .with_centering(self.centered);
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
        if prev.text != self.text {
            ElidedLabel::set_text(&mut element, self.text.clone());
        }
        if prev.size != self.size {
            ElidedLabel::set_size(&mut element, self.size);
        }
        if prev.centered != self.centered {
            ElidedLabel::set_centering(&mut element, self.centered);
        }
        if prev.wraps != self.wraps {
            ElidedLabel::set_wrapping(&mut element, self.wraps);
        }
        if prev.bold != self.bold {
            ElidedLabel::set_bold(&mut element, self.bold);
        }
        if prev.color != self.color {
            ElidedLabel::set_color(&mut element, self.color);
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
        MessageResult::Stale
    }
}
