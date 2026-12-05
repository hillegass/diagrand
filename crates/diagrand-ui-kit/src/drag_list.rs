//! Rows of a list dragged to another place in it, as Xilem views. The
//! widgets are in `diagrand-masonry-extras`.

use std::marker::PhantomData;

use diagrand_masonry_extras::{Accepts, DragList, DragRow, Dropped, RowKey, RowPlaces};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};
use xilem::{Color, Pod, ViewCtx, WidgetView};

const CONTENT: ViewId = ViewId::new(0);

/// A row of a [`drag_list`], standing for `key`. `places` is the list's.
pub fn drag_row<State, Action, V>(
    child: V,
    key: RowKey,
    places: RowPlaces,
) -> DragRowView<State, Action, V>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    DragRowView {
        child,
        key,
        places,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct DragRowView<State, Action, V> {
    child: V,
    key: RowKey,
    places: RowPlaces,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, V> ViewMarker for DragRowView<State, Action, V> {}

impl<State, Action, V> View<State, Action, ViewCtx> for DragRowView<State, Action, V>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    type Element = Pod<DragRow>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, child_state) = ctx.with_id(CONTENT, |ctx| self.child.build(ctx, state));
        let row = DragRow::new(child.new_widget, self.key, self.places.clone());
        (ctx.create_pod(row), child_state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) {
        if self.key != prev.key || !self.places.same(&prev.places) {
            DragRow::set_key(&mut element, self.key, self.places.clone());
        }
        ctx.with_id(CONTENT, |ctx| {
            self.child.rebuild(
                &prev.child,
                view_state,
                ctx,
                DragRow::child_mut(&mut element).downcast(),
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
            self.child
                .teardown(view_state, ctx, DragRow::child_mut(&mut element).downcast());
        });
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
                DragRow::child_mut(&mut element).downcast(),
                state,
            ),
            _ => MessageResult::Stale,
        }
    }
}

/// A list whose [`drag_row`]s can be dragged to another place in it.
/// `rows` are their keys from the top, `accepts` says where each may go,
/// and `on_drop` is told where one was let go.
pub fn drag_list<State, Action, V, F>(
    child: V,
    places: RowPlaces,
    rows: Vec<RowKey>,
    accepts: Accepts,
    line: Color,
    on_drop: F,
) -> DragListView<State, Action, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, Dropped) -> Action + Send + Sync + 'static,
{
    DragListView {
        child,
        places,
        rows,
        accepts,
        line,
        on_drop,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct DragListView<State, Action, V, F> {
    child: V,
    places: RowPlaces,
    rows: Vec<RowKey>,
    accepts: Accepts,
    line: Color,
    on_drop: F,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, V, F> ViewMarker for DragListView<State, Action, V, F> {}

impl<State, Action, V, F> View<State, Action, ViewCtx> for DragListView<State, Action, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, Dropped) -> Action + Send + Sync + 'static,
{
    type Element = Pod<DragList>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, child_state) = ctx.with_id(CONTENT, |ctx| self.child.build(ctx, state));
        let list = DragList::new(
            child.new_widget,
            self.places.clone(),
            self.rows.clone(),
            self.accepts.clone(),
            self.line,
        );
        let pod = ctx.with_action_widget(|ctx| ctx.create_pod(list));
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
        // Where each may go is said anew each time, as the rows may be.
        DragList::set_rows(&mut element, self.rows.clone(), self.accepts.clone());
        if !self.places.same(&prev.places) {
            DragList::set_places(&mut element, self.places.clone());
        }
        ctx.with_id(CONTENT, |ctx| {
            self.child.rebuild(
                &prev.child,
                view_state,
                ctx,
                DragList::child_mut(&mut element).downcast(),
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
                DragList::child_mut(&mut element).downcast(),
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
                DragList::child_mut(&mut element).downcast(),
                state,
            ),
            None => match message.take_message::<Dropped>() {
                Some(dropped) => MessageResult::Action((self.on_drop)(state, *dropped)),
                None => MessageResult::Stale,
            },
            Some(_) => MessageResult::Stale,
        }
    }
}
