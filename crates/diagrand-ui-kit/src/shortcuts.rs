//! Keyboard shortcuts for a whole window, as a Xilem view.
//!
//! The widget that catches the keys is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::command::{Binding, Shortcut};
use diagrand_masonry_extras::{RootEvent, ShortcutsWidget};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};
use xilem::{Pod, ViewCtx, WidgetView};

const CONTENT: ViewId = ViewId::new(0);

/// Wraps the contents of a window so that keys run commands. It must be the
/// outermost view of the window, since that is where unwanted keys end up.
pub fn shortcuts<State, Action, C, V, F>(
    child: V,
    bindings: Vec<Binding<C>>,
    on_command: F,
) -> Shortcuts<State, Action, C, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, C) -> Action + Send + Sync + 'static,
{
    Shortcuts {
        child,
        bindings,
        on_command,
        on_focus: None,
        phantom: PhantomData,
    }
}

/// What is told when the window comes to the front or leaves it.
type OnFocus<State, Action> = Box<dyn Fn(&mut State, bool) -> Action + Send + Sync>;

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Shortcuts<State, Action, C, V, F> {
    child: V,
    bindings: Vec<Binding<C>>,
    on_command: F,
    on_focus: Option<OnFocus<State, Action>>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, C, V, F> Shortcuts<State, Action, C, V, F> {
    /// Has `on_focus` told when the window comes to the front (`true`) or
    /// leaves it. An application with several windows uses this to know
    /// which of them a menu outside any window speaks for.
    pub fn on_focus(
        mut self,
        on_focus: impl Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_focus = Some(Box::new(on_focus));
        self
    }

    fn table(&self) -> Vec<(Shortcut, bool)> {
        self.bindings
            .iter()
            .map(|binding| (binding.shortcut, binding.enabled))
            .collect()
    }
}

impl<State, Action, C, V, F> ViewMarker for Shortcuts<State, Action, C, V, F> {}

impl<State, Action, C, V, F> View<State, Action, ViewCtx> for Shortcuts<State, Action, C, V, F>
where
    State: 'static,
    Action: 'static,
    C: Clone + 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, C) -> Action + Send + Sync + 'static,
{
    type Element = Pod<ShortcutsWidget>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, child_state) = ctx.with_id(CONTENT, |ctx| self.child.build(ctx, state));
        let pod = ctx.with_action_widget(|ctx| {
            ctx.create_pod(ShortcutsWidget::new(child.new_widget, self.table()))
        });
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
        let table = self.table();
        if table != prev.table() {
            ShortcutsWidget::set_table(&mut element, table);
        }
        ctx.with_id(CONTENT, |ctx| {
            self.child.rebuild(
                &prev.child,
                view_state,
                ctx,
                ShortcutsWidget::child_mut(&mut element).downcast(),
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
                ShortcutsWidget::child_mut(&mut element).downcast(),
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
                ShortcutsWidget::child_mut(&mut element).downcast(),
                state,
            ),
            None => match message.take_message::<RootEvent>().as_deref() {
                Some(RootEvent::Chosen(index)) => {
                    // What a command does is seen only if the application
                    // is asked again what it shows: an action, not a
                    // rebuilding of what it showed before.
                    match self.bindings.get(*index) {
                        Some(binding) => {
                            MessageResult::Action((self.on_command)(state, binding.command.clone()))
                        }
                        None => MessageResult::Nop,
                    }
                }
                Some(RootEvent::Focused(focused)) => match &self.on_focus {
                    Some(on_focus) => MessageResult::Action(on_focus(state, *focused)),
                    None => MessageResult::Nop,
                },
                None => MessageResult::Stale,
            },
            Some(_) => MessageResult::Stale,
        }
    }
}
