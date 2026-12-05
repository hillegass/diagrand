//! Rows of a list dragged to another place in it.
//!
//! A list whose rows can be dragged must know where every row is, to tell
//! where one is dropped; but its rows may lie at any depth inside it
//! (rows of a group under rows of a layer under a canvas's), and a widget
//! sees only its own children. So each row that takes part is wrapped in a
//! [`DragRow`], which writes where it is in the window, under the key it
//! stands for, into a table it shares with the [`DragList`] round the
//! whole list. The list hears every press and move over its rows, as they
//! come up to it; a press on a row that moves more than a few pixels
//! becomes a drag. While dragging it draws a line where the row would go,
//! over the rows, and scrolls what holds it when the pointer comes near
//! its edge; let go, it says where the row was dropped. Which places a row
//! may go is the caller's to say, row by row.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use masonry::accesskit::{Node, Role};
use masonry::core::keyboard::{Key, KeyState, NamedKey};
use masonry::core::{
    AccessCtx, ChildrenIds, ComposeCtx, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx,
    PointerButton, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, TextEvent, Widget,
    WidgetMut, WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Line, Point, Rect, Size, Stroke};
use masonry::layout::{LenReq, Length};
use masonry::peniko::Color;

/// What a row stands for, as the caller numbers them.
pub type RowKey = u64;

/// Where a row is dropped, by another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropPlace {
    /// Just above it in the list.
    Before,
    /// Just below it.
    After,
    /// On it: into it, where it holds others.
    Into,
}

/// Said when a row is dragged and let go where it may go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dropped {
    /// The row pressed and dragged.
    pub from: RowKey,
    /// The row it was let go by.
    pub onto: RowKey,
    pub place: DropPlace,
    /// Whether Option (Alt) was held as it was let go: a copy is to go
    /// there, and the row dragged to stay, as on a canvas.
    pub copy: bool,
}

/// Whether a row may be dropped by another, and how: the row dragged, the
/// row it is over, and the place.
pub type Accepts = Arc<dyn Fn(RowKey, RowKey, DropPlace) -> bool + Send + Sync>;

/// Where each row is in the window, by its key: written by the rows,
/// read by the list.
#[derive(Clone, Default, Debug)]
pub struct RowPlaces(Arc<Mutex<BTreeMap<RowKey, Rect>>>);

impl RowPlaces {
    fn put(&self, key: RowKey, place: Rect) {
        if let Ok(mut places) = self.0.lock() {
            places.insert(key, place);
        }
    }

    /// Whether two are the same table.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Forgets where rows no longer listed were, which a drag could
    /// otherwise take for rows still there.
    fn keep_only(&self, rows: &[RowKey]) {
        if let Ok(mut places) = self.0.lock() {
            places.retain(|key, _| rows.contains(key));
        }
    }

    fn get(&self, key: RowKey) -> Option<Rect> {
        self.0.lock().ok()?.get(&key).copied()
    }
}

/// How far, in pixels, a press must move before it is a drag: less, and
/// it is a click.
const SLOP: f64 = 4.0;

/// How near the edge of what shows the pointer must come for it to scroll,
/// in pixels.
const NEAR_EDGE: f64 = 24.0;

/// One row of a [`DragList`]: draws nothing of its own, and notes where it
/// is in the window under its key whenever it is placed.
pub struct DragRow {
    child: WidgetPod<dyn Widget>,
    key: RowKey,
    places: RowPlaces,
}

impl DragRow {
    pub fn new(child: NewWidget<impl Widget + ?Sized>, key: RowKey, places: RowPlaces) -> Self {
        Self {
            child: child.erased().to_pod(),
            key,
            places,
        }
    }

    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }

    pub fn set_key(this: &mut WidgetMut<'_, Self>, key: RowKey, places: RowPlaces) {
        this.widget.key = key;
        this.widget.places = places;
        this.ctx.request_compose();
    }
}

impl Widget for DragRow {
    type Action = ();

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.child, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.child, size);
        ctx.place_child(&mut self.child, Point::ORIGIN);
        ctx.derive_baselines(&self.child);
    }

    fn compose(&mut self, ctx: &mut ComposeCtx<'_>) {
        self.places.put(self.key, ctx.bounding_box());
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
        // Where it is now, should it have moved with nothing composed.
        self.places.put(self.key, ctx.bounding_box());
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

/// A press on a row, and whether it has become a drag.
#[derive(Debug, Clone, Copy)]
struct Drag {
    from: RowKey,
    /// Where it was pressed, in the window.
    start: Point,
    dragging: bool,
    /// Where it would go if let go now.
    target: Option<(RowKey, DropPlace)>,
    /// Where the pointer is now, in the window.
    at: Point,
    /// Whether Option (Alt) is held now: a copy.
    copy: bool,
}

/// A list whose [`DragRow`]s can be dragged to another place in it.
pub struct DragList {
    child: WidgetPod<dyn Widget>,
    places: RowPlaces,
    /// The rows, in the order they are in, top to bottom.
    rows: Vec<RowKey>,
    accepts: Accepts,
    line: Color,
    drag: Option<Drag>,
}

impl DragList {
    pub fn new(
        child: NewWidget<impl Widget + ?Sized>,
        places: RowPlaces,
        rows: Vec<RowKey>,
        accepts: Accepts,
        line: Color,
    ) -> Self {
        Self {
            child: child.erased().to_pod(),
            places,
            rows,
            accepts,
            line,
            drag: None,
        }
    }

    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }

    /// The rows as they are now, and where each may go. A drag goes on if
    /// its row is still there.
    pub fn set_rows(this: &mut WidgetMut<'_, Self>, rows: Vec<RowKey>, accepts: Accepts) {
        if let Some(drag) = this.widget.drag
            && !rows.contains(&drag.from)
        {
            this.widget.drag = None;
        }
        this.widget.places.keep_only(&rows);
        this.widget.rows = rows;
        this.widget.accepts = accepts;
        this.ctx.request_post_paint();
    }

    pub fn set_places(this: &mut WidgetMut<'_, Self>, places: RowPlaces) {
        this.widget.places = places;
    }

    /// Whether a row is being dragged now.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some_and(|drag| drag.dragging)
    }

    /// The row at a point of the window, if any.
    fn row_at(&self, at: Point) -> Option<RowKey> {
        self.rows.iter().copied().find(|key| {
            self.places
                .get(*key)
                .is_some_and(|place| place.contains(at))
        })
    }

    /// Where a row dragged would go with the pointer at a point of the
    /// window: by the row under the pointer, or the nearest above or below
    /// it, above or below its middle, or on it where it takes rows into
    /// it and the pointer is in its middle half.
    fn target(&self, from: RowKey, at: Point) -> Option<(RowKey, DropPlace)> {
        let placed: Vec<(RowKey, Rect)> = self
            .rows
            .iter()
            .filter_map(|key| self.places.get(*key).map(|place| (*key, place)))
            .collect();
        let (key, place) = placed
            .iter()
            .copied()
            .find(|(_, place)| at.y >= place.y0 && at.y < place.y1)
            .or_else(|| {
                placed.iter().copied().min_by(|a, b| {
                    let gap = |place: Rect| (place.center().y - at.y).abs();
                    gap(a.1).total_cmp(&gap(b.1))
                })
            })?;
        let accepts = |place| (self.accepts)(from, key, place);
        let quarter = place.height() / 4.0;
        if at.y > place.y0 + quarter && at.y < place.y1 - quarter && accepts(DropPlace::Into) {
            return Some((key, DropPlace::Into));
        }
        let near = if at.y < place.center().y {
            DropPlace::Before
        } else {
            DropPlace::After
        };
        let far = if near == DropPlace::Before {
            DropPlace::After
        } else {
            DropPlace::Before
        };
        [near, far]
            .into_iter()
            .find(|place| accepts(*place))
            .map(|place| (key, place))
    }

    fn window_point(ctx: &EventCtx<'_>, position: masonry::dpi::PhysicalPosition<f64>) -> Point {
        ctx.window_transform() * ctx.local_position(position)
    }
}

impl Widget for DragList {
    type Action = Dropped;

    // What a row does with a press goes on as before: the events come here
    // after it, and are not marked as handled, but for the letting go
    // that ends a drag.
    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(down) => {
                let plain = !down.state.modifiers.ctrl() && !down.state.modifiers.shift();
                let first = matches!(down.button, None | Some(PointerButton::Primary));
                let at = Self::window_point(ctx, down.state.position);
                self.drag = (plain && first && down.state.count <= 1)
                    .then(|| self.row_at(at))
                    .flatten()
                    .map(|from| Drag {
                        from,
                        start: at,
                        dragging: false,
                        target: None,
                        at,
                        copy: false,
                    });
            }
            PointerEvent::Move(moved) => {
                let Some(mut drag) = self.drag else {
                    return;
                };
                let at = Self::window_point(ctx, moved.current.position);
                if !drag.dragging && (at - drag.start).hypot() > SLOP {
                    drag.dragging = true;
                    ctx.request_focus();
                }
                drag.at = at;
                drag.copy = moved.current.modifiers.alt();
                if drag.dragging {
                    drag.target = self.target(drag.from, at);
                    // Near the edge of what shows, what holds the list
                    // scrolls to show a little more past the pointer.
                    let local = ctx.local_position(moved.current.position);
                    ctx.request_scroll_to(Rect::new(
                        local.x,
                        local.y - NEAR_EDGE,
                        local.x + 1.0,
                        local.y + NEAR_EDGE,
                    ));
                    ctx.request_post_paint();
                }
                self.drag = Some(drag);
            }
            PointerEvent::Up(up) => {
                if let Some(drag) = self.drag.take()
                    && drag.dragging
                {
                    if ctx.has_focus_target() {
                        ctx.resign_focus();
                    }
                    let copy = up.state.modifiers.alt();
                    if let Some((onto, place)) = drag.target
                        && onto != drag.from
                    {
                        ctx.submit_action::<Dropped>(Dropped {
                            from: drag.from,
                            onto,
                            place,
                            copy,
                        });
                    }
                    ctx.request_post_paint();
                }
            }
            PointerEvent::Cancel(_) => {
                self.drag = None;
                ctx.request_post_paint();
            }
            _ => {}
        }
    }

    // Escape puts a drag away, the row going nowhere. The list takes the
    // keys when a drag begins, so that it hears it, and gives them up when
    // the drag ends.
    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if let TextEvent::Keyboard(key) = event
            && key.state == KeyState::Down
            && key.key == Key::Named(NamedKey::Escape)
            && self.is_dragging()
        {
            self.drag = None;
            ctx.set_handled();
            ctx.request_post_paint();
            ctx.resign_focus();
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.child, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.child, size);
        ctx.place_child(&mut self.child, Point::ORIGIN);
        ctx.derive_baselines(&self.child);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    // Over the rows: the row dragged dimmed, and a line where it would go,
    // or a box round the row it would go into.
    fn post_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let Some(drag) = self.drag.filter(|drag| drag.dragging) else {
            return;
        };
        let to_here = ctx.window_transform().inverse();
        if let Some(from) = self.places.get(drag.from) {
            // The row dragged, pale where it was; and a ghost of it, a box
            // of its size, following the pointer.
            painter
                .fill(
                    to_here.transform_rect_bbox(from),
                    Color::from_rgba8(255, 255, 255, 150),
                )
                .draw();
            let ghost = to_here.transform_rect_bbox(from + (drag.at - drag.start));
            let rounded = ghost.to_rounded_rect(4.0);
            painter.fill(rounded, self.line.with_alpha(0.12)).draw();
            painter
                .stroke(rounded, &Stroke::new(1.0), self.line.with_alpha(0.6))
                .draw();
            // A copy: a plus in a ring at the ghost's right end.
            if drag.copy {
                let middle = Point::new(ghost.x1 - 10.0, ghost.center().y);
                let ring = masonry::kurbo::Circle::new(middle, 6.0);
                painter.fill(ring, self.line).draw();
                let plus = Stroke::new(1.5);
                let white = Color::WHITE;
                painter
                    .stroke(
                        Line::new(middle - (3.0, 0.0), middle + (3.0, 0.0)),
                        &plus,
                        white,
                    )
                    .draw();
                painter
                    .stroke(
                        Line::new(middle - (0.0, 3.0), middle + (0.0, 3.0)),
                        &plus,
                        white,
                    )
                    .draw();
            }
        }
        let Some((onto, place)) = drag.target else {
            return;
        };
        let Some(row) = self.places.get(onto) else {
            return;
        };
        let row = to_here.transform_rect_bbox(row);
        let stroke = Stroke::new(2.0);
        match place {
            DropPlace::Into => {
                painter.stroke(row.inset(-1.0), &stroke, self.line).draw();
            }
            DropPlace::Before | DropPlace::After => {
                let y = if place == DropPlace::Before {
                    row.y0
                } else {
                    row.y1
                };
                painter
                    .stroke(Line::new((row.x0, y), (row.x1, y)), &stroke, self.line)
                    .draw();
            }
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::List
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

#[cfg(test)]
mod tests {
    use masonry::core::{DefaultProperties, PropertySet};
    use masonry::widgets::{Button, Flex, SizedBox};
    use masonry_testing::{TestHarness, TestHarnessParams};

    use super::*;

    /// Four rows, 30 pixels high, keyed 10, 11, 12, 13 from the top; each
    /// may go before or after another, and into 13.
    fn list() -> TestHarness<DragList> {
        let places = RowPlaces::default();
        let mut column = Flex::column();
        for key in 10..14 {
            let button = Button::with_text(format!("Row {key}"));
            let row = SizedBox::new(NewWidget::new(button)).height(Length::px(30.0));
            column = column.with_fixed(NewWidget::new(DragRow::new(
                NewWidget::new(row),
                key,
                places.clone(),
            )));
        }
        let accepts: Accepts = Arc::new(|_, onto, place| place != DropPlace::Into || onto == 13);
        let widget = DragList::new(
            NewWidget::new(column),
            places,
            (10..14).collect(),
            accepts,
            Color::BLACK,
        );
        TestHarness::create_with(
            DefaultProperties::default(),
            NewWidget::new(widget).with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((200, 200)),
        )
    }

    fn dropped(harness: &mut TestHarness<DragList>) -> Vec<Dropped> {
        let mut found = Vec::new();
        while let Some((action, _)) = harness.pop_action_erased() {
            if let Some(dropped) = action.downcast_ref::<Dropped>() {
                found.push(*dropped);
            }
        }
        found
    }

    /// Where the middle of a row is: the rows' places are as they were
    /// laid out.
    fn middle(harness: &mut TestHarness<DragList>, key: RowKey) -> Point {
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(row) = widget.downcast::<DragRow>()
                && row.inner().key == key
            {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        found.unwrap()
    }

    #[test]
    fn a_row_dragged_is_dropped_where_it_is_let_go() {
        let mut harness = list();
        let _ = harness.render();
        let from = middle(&mut harness, 10);
        let onto = middle(&mut harness, 12);
        // A click is no drag.
        harness.mouse_move(from);
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_button_release(Some(PointerButton::Primary));
        assert_eq!(dropped(&mut harness), []);
        // Pressed on row 10 and let go on the lower half of row 12: after
        // it.
        harness.mouse_move(from);
        harness.mouse_button_press(Some(PointerButton::Primary));
        let still = harness.render();
        harness.mouse_move(onto + (0.0, 10.0));
        assert!(harness.root_widget().inner().is_dragging());
        // While dragging, something is drawn that was not.
        let dragging = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            dragging
                .save(std::path::Path::new(&directory).join("drag-list.png"))
                .unwrap();
        }
        assert_ne!(
            still.as_raw(),
            dragging.as_raw(),
            "nothing is drawn while dragging"
        );
        harness.mouse_button_release(Some(PointerButton::Primary));
        assert_eq!(
            dropped(&mut harness),
            [Dropped {
                from: 10,
                onto: 12,
                place: DropPlace::After,
                copy: false,
            }]
        );
        // On the middle of row 13, which takes rows: into it.
        let into = middle(&mut harness, 13);
        harness.mouse_move(from);
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_move(into);
        harness.mouse_button_release(Some(PointerButton::Primary));
        assert_eq!(
            dropped(&mut harness),
            [Dropped {
                from: 10,
                onto: 13,
                place: DropPlace::Into,
                copy: false,
            }]
        );
        // Escape puts a drag away: let go after it, nothing.
        harness.mouse_move(from);
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_move(onto);
        assert!(harness.root_widget().inner().is_dragging());
        harness.process_text_event(masonry::core::TextEvent::Keyboard(
            masonry::core::keyboard::KeyboardEvent {
                state: KeyState::Down,
                key: Key::Named(NamedKey::Escape),
                ..Default::default()
            },
        ));
        assert!(!harness.root_widget().inner().is_dragging());
        harness.mouse_button_release(Some(PointerButton::Primary));
        assert_eq!(dropped(&mut harness), []);
        // Let go on itself, nothing.
        harness.mouse_move(from);
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_move(from + (0.0, 8.0));
        harness.mouse_button_release(Some(PointerButton::Primary));
        assert_eq!(dropped(&mut harness), []);
    }
}
