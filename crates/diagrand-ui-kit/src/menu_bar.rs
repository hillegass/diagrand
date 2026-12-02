//! The menu bar as a Xilem view.
//!
//! The widget itself, and the menus that drop from it, are in
//! `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::command::{Menu, RowMenu, number};
use diagrand_masonry_extras::{Chosen, MenuBarWidget, MenuColors};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::{Pod, ViewCtx};

/// A menu bar for the window. `on_command` is given the command of the row
/// that was chosen.
pub fn menu_bar<State, Action, C, F>(menus: &[Menu<C>], on_command: F) -> MenuBar<State, C, F>
where
    C: Clone,
    F: Fn(&mut State, C) -> Action + Send + Sync + 'static,
{
    let (rows, commands) = number(menus);
    MenuBar {
        rows,
        commands,
        on_command,
        colors: MenuColors::default(),
        phantom: PhantomData,
    }
}

impl<State, C, F> MenuBar<State, C, F> {
    /// The bar in other colours than the toolkit's own dark ones. They are
    /// taken when the bar is made, and are the bar's from then on.
    pub fn colors(mut self, colors: MenuColors) -> Self {
        self.colors = colors;
        self
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct MenuBar<State, C, F> {
    rows: Vec<RowMenu>,
    commands: Vec<C>,
    on_command: F,
    colors: MenuColors,
    phantom: PhantomData<fn() -> State>,
}

impl<State, C, F> ViewMarker for MenuBar<State, C, F> {}

impl<State, Action, C, F> View<State, Action, ViewCtx> for MenuBar<State, C, F>
where
    State: 'static,
    C: Clone + 'static,
    F: Fn(&mut State, C) -> Action + Send + Sync + 'static,
{
    type Element = Pod<MenuBarWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        (
            ctx.with_action_widget(|ctx| {
                ctx.create_pod(MenuBarWidget::new(self.rows.clone()).with_colors(self.colors))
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
        if prev.rows != self.rows {
            MenuBarWidget::set_menus(&mut element, self.rows.clone());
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
        match message.take_message::<Chosen>() {
            Some(chosen) => {
                // An action, so that the application is asked again what
                // it shows.
                match self.commands.get(chosen.0) {
                    Some(command) => {
                        MessageResult::Action((self.on_command)(state, command.clone()))
                    }
                    None => MessageResult::Nop,
                }
            }
            None => MessageResult::Stale,
        }
    }
}
