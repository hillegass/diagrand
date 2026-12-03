//! Telling when the keys come to a view, or leave it, as a Xilem view.
//!
//! The widget that watches is in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::{FocusWatch, FocusWithin};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};
use xilem::{Pod, ViewCtx, WidgetView};

const CONTENT: ViewId = ViewId::new(0);

/// Wraps a view so that `on_focus` is told when the focus comes to
/// something in it (`true`) or leaves it (`false`): a field that is about
/// to be typed in, say, or has been left.
pub fn focus_watch<State, Action, V, F>(child: V, on_focus: F) -> Watched<State, Action, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, bool) -> Action + Send + Sync + 'static,
{
    Watched {
        child,
        label: None,
        on_focus,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Watched<State, Action, V, F> {
    child: V,
    label: Option<String>,
    on_focus: F,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, V, F> Watched<State, Action, V, F> {
    /// What it holds is about, in a word: told to whoever cannot see it,
    /// and how a test finds it.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl<State, Action, V, F> ViewMarker for Watched<State, Action, V, F> {}

impl<State, Action, V, F> View<State, Action, ViewCtx> for Watched<State, Action, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, bool) -> Action + Send + Sync + 'static,
{
    type Element = Pod<FocusWatch>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, child_state) = ctx.with_id(CONTENT, |ctx| self.child.build(ctx, state));
        let pod = ctx.with_action_widget(|ctx| {
            ctx.create_pod(FocusWatch::new(child.new_widget).with_label(self.label.clone()))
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
        if prev.label != self.label {
            FocusWatch::set_label(&mut element, self.label.clone());
        }
        ctx.with_id(CONTENT, |ctx| {
            self.child.rebuild(
                &prev.child,
                view_state,
                ctx,
                FocusWatch::child_mut(&mut element).downcast(),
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
                FocusWatch::child_mut(&mut element).downcast(),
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
                FocusWatch::child_mut(&mut element).downcast(),
                state,
            ),
            // An action, so that the application is asked again what it
            // shows: its menus change with what has the keys.
            None => match message.take_message::<FocusWithin>() {
                Some(inside) => MessageResult::Action((self.on_focus)(state, inside.0)),
                None => MessageResult::Stale,
            },
            Some(_) => MessageResult::Stale,
        }
    }
}
