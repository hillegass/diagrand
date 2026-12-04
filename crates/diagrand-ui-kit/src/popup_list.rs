//! The pop-up list as a Xilem view.
//!
//! The widget itself is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::{Choice, MenuColors, PopupButton, PopupChosen};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::{Pod, ViewCtx};

/// A pop-up list of choices, showing the one in force, or with none
/// ("Mixed") where what it is about has several. `on_choose` is given the
/// place among the choices of the one chosen.
pub fn popup_list<State, Action, F>(
    choices: Vec<Choice>,
    chosen: Option<usize>,
    on_choose: F,
) -> PopupView<State, F>
where
    F: Fn(&mut State, usize) -> Action + Send + Sync + 'static,
{
    PopupView {
        label: None,
        none: None,
        choices,
        chosen,
        colors: MenuColors::LIGHT,
        on_choose,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct PopupView<State, F> {
    label: Option<String>,
    none: Option<String>,
    choices: Vec<Choice>,
    chosen: Option<usize>,
    colors: MenuColors,
    on_choose: F,
    phantom: PhantomData<fn() -> State>,
}

impl<State, F> PopupView<State, F> {
    /// What it chooses, in a word: told to whoever cannot see it, and
    /// how a test finds it.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// What it says with no choice in force, in place of "Mixed": for a
    /// list that does something rather than shows something, or one whose
    /// value may be none of its choices.
    pub fn none(mut self, none: impl Into<String>) -> Self {
        self.none = Some(none.into());
        self
    }

    /// The same, in other colors.
    pub fn colors(mut self, colors: MenuColors) -> Self {
        self.colors = colors;
        self
    }
}

impl<State, F> ViewMarker for PopupView<State, F> {}

impl<State, Action, F> View<State, Action, ViewCtx> for PopupView<State, F>
where
    State: 'static,
    F: Fn(&mut State, usize) -> Action + Send + Sync + 'static,
{
    type Element = Pod<PopupButton>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let mut button = PopupButton::new(self.choices.clone(), self.chosen)
            .with_colors(self.colors)
            .with_label(self.label.clone());
        if let Some(none) = &self.none {
            button = button.with_none(none.clone());
        }
        (ctx.with_action_widget(|ctx| ctx.create_pod(button)), ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        // What it shows is what the view says, not what was last chosen
        // in it: a choice the application did not take, or that leaves
        // it saying the same as before, is put back (the Brand Style
        // pop-up went on showing a style after another shape was
        // selected, 4 December 2026).
        if prev.choices != self.choices
            || prev.chosen != self.chosen
            || element.widget.chosen() != self.chosen
        {
            PopupButton::set(&mut element, self.choices.clone(), self.chosen);
        }
        if prev.label != self.label {
            PopupButton::set_label(&mut element, self.label.clone());
        }
        if prev.none != self.none {
            PopupButton::set_none(
                &mut element,
                self.none.clone().unwrap_or_else(|| "Mixed".to_owned()),
            );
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
        match message.take_message::<PopupChosen>() {
            // An action, so that the application is asked again what it
            // shows.
            Some(chosen) => MessageResult::Action((self.on_choose)(state, chosen.0)),
            None => MessageResult::Stale,
        }
    }
}
