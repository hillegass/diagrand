//! The canvas: a widget that shows a picture of a diagram and lets it be
//! moved about and magnified.
//!
//! The widget owns the view of the picture: how large, and which part. A
//! drag or a turn of the wheel changes that and repaints, without the rest
//! of the window hearing of it. Only a change of magnification is reported,
//! so that the window can show the figure.

use std::marker::PhantomData;
use std::sync::Arc;

use diagrat_render::DisplayList;
use kurbo::{Affine, Axis, Point, Size, Vec2};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::masonry::accesskit::{Node, Role};
use xilem::masonry::core::keyboard::{Key, NamedKey};
use xilem::masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerButtonEvent,
    PointerEvent, PointerGesture, PointerScrollEvent, PointerUpdate, PropertiesMut, PropertiesRef,
    RegisterCtx, ScrollDelta, TextEvent, Widget, WidgetMut,
};
use xilem::masonry::imaging::Painter;
use xilem::masonry::layout::{LenReq, Length};
use xilem::peniko::Color;
use xilem::{Pod, ViewCtx};

use crate::replay::{Extents, Images, replay};

/// The smallest and largest magnification: 5% and 6,400%.
const ZOOM_RANGE: (f64, f64) = (0.05, 64.0);

/// How much of the widget a picture fills when it is fitted to it.
const FIT_SHARE: f64 = 0.94;

/// The distance one notch of a wheel, or one press of an arrow key, moves
/// the picture, in pixels.
const LINE: f64 = 40.0;

/// How much one step of magnifying magnifies.
pub const ZOOM_STEP: f64 = 1.25;

/// Something the window asks of the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewCommand {
    /// Show the whole picture.
    Fit,
    /// One point to a pixel.
    ActualSize,
    /// Magnify by a factor about the middle of the view.
    ZoomBy(f64),
}

/// Reported when the magnification changes.
#[derive(Debug)]
pub struct ZoomChanged(pub f64);

/// The widget.
pub struct DiagramWidget {
    list: Arc<DisplayList>,
    extents: Extents,
    images: Images,
    /// How many items the last painting drew.
    drawn: usize,
    /// Pixels to the point.
    zoom: f64,
    /// The point of the canvas at the widget's top left corner.
    origin: Point,
    size: Size,
    /// Whether the picture is still as it was fitted, and so should be
    /// fitted again when the widget changes size.
    fitted: bool,
    /// While dragging: where the pointer went down, and the origin then.
    drag: Option<(Point, Point)>,
}

impl DiagramWidget {
    pub fn new(list: Arc<DisplayList>) -> Self {
        Self {
            extents: Extents::of(&list),
            list,
            images: Images::default(),
            drawn: 0,
            zoom: 1.0,
            origin: Point::ZERO,
            size: Size::ZERO,
            fitted: true,
            drag: None,
        }
    }

    /// Magnification and place that show the whole picture in the widget.
    fn fit(&mut self) {
        let area = self.list.area;
        if self.size.width <= 0.0 || self.size.height <= 0.0 || area.is_zero_area() {
            return;
        }
        let zoom =
            (self.size.width / area.width()).min(self.size.height / area.height()) * FIT_SHARE;
        self.zoom = zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        self.center_on(area.center());
        self.fitted = true;
    }

    fn center_on(&mut self, point: Point) {
        self.origin = point - self.size.to_vec2() / (2.0 * self.zoom);
    }

    /// Magnifies by a factor, keeping the point under `anchor` (in the
    /// widget's own coordinates) where it is. Returns whether the
    /// magnification changed.
    fn zoom_about(&mut self, factor: f64, anchor: Point) -> bool {
        self.zoom_to(self.zoom * factor, anchor)
    }

    /// Sets the magnification, keeping the point under `anchor` where it is.
    /// Returns whether the magnification changed.
    fn zoom_to(&mut self, zoom: f64, anchor: Point) -> bool {
        if !zoom.is_finite() {
            return false;
        }
        let zoom = zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        if zoom == self.zoom {
            return false;
        }
        let held = self.origin + anchor.to_vec2() / self.zoom;
        self.zoom = zoom;
        self.origin = held - anchor.to_vec2() / zoom;
        self.fitted = false;
        true
    }

    fn middle(&self) -> Point {
        (self.size.to_vec2() / 2.0).to_point()
    }

    /// Carries points on the canvas to the widget's coordinates.
    fn view(&self) -> Affine {
        Affine::scale(self.zoom) * Affine::translate(-self.origin.to_vec2())
    }

    /// Shows another picture, fitted to the widget.
    pub fn set_picture(this: &mut WidgetMut<'_, Self>, list: Arc<DisplayList>) {
        this.widget.extents = Extents::of(&list);
        this.widget.list = list;
        this.widget.images.clear();
        this.widget.fit();
        let zoom = this.widget.zoom;
        this.ctx.submit_action::<ZoomChanged>(ZoomChanged(zoom));
        this.ctx.request_render();
    }

    /// Carries out what the window asked.
    pub fn apply(this: &mut WidgetMut<'_, Self>, command: ViewCommand) {
        let widget = &mut *this.widget;
        match command {
            ViewCommand::Fit => widget.fit(),
            ViewCommand::ActualSize => {
                let middle = widget.middle();
                widget.zoom_to(1.0, middle);
            }
            ViewCommand::ZoomBy(factor) => {
                let middle = widget.middle();
                widget.zoom_about(factor, middle);
            }
        }
        let zoom = widget.zoom;
        this.ctx.submit_action::<ZoomChanged>(ZoomChanged(zoom));
        this.ctx.request_render();
    }
}

impl Widget for DiagramWidget {
    type Action = ZoomChanged;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                ctx.capture_pointer();
                ctx.request_focus();
                self.drag = Some((ctx.local_position(state.position), self.origin));
                ctx.set_handled();
            }
            PointerEvent::Move(PointerUpdate { current, .. }) if ctx.is_active() => {
                if let Some((start, origin)) = self.drag {
                    let now = ctx.local_position(current.position);
                    self.origin = origin - (now - start) / self.zoom;
                    self.fitted = false;
                    ctx.request_paint_only();
                }
            }
            PointerEvent::Up(..) | PointerEvent::Cancel(..) => self.drag = None,
            PointerEvent::Scroll(PointerScrollEvent { delta, state, .. }) => {
                let moved = match *delta {
                    ScrollDelta::PixelDelta(pixels) => Vec2::new(pixels.x, pixels.y),
                    ScrollDelta::LineDelta(x, y) => Vec2::new(f64::from(x), f64::from(y)) * LINE,
                    ScrollDelta::PageDelta(x, y) => Vec2::new(
                        f64::from(x) * self.size.width,
                        f64::from(y) * self.size.height,
                    ),
                };
                if state.modifiers.ctrl() || state.modifiers.meta() {
                    // With the key held, the wheel magnifies about the pointer.
                    let anchor = ctx.local_position(state.position);
                    if self.zoom_about((moved.y / 240.0).exp(), anchor) {
                        ctx.submit_action::<ZoomChanged>(ZoomChanged(self.zoom));
                    }
                } else {
                    self.origin -= moved / self.zoom;
                    self.fitted = false;
                }
                ctx.request_paint_only();
                ctx.set_handled();
            }
            PointerEvent::Gesture(gesture) => {
                if let PointerGesture::Pinch(amount) = gesture.gesture {
                    let anchor = ctx.local_position(gesture.state.position);
                    if self.zoom_about(1.0 + f64::from(amount), anchor) {
                        ctx.submit_action::<ZoomChanged>(ZoomChanged(self.zoom));
                    }
                    ctx.request_paint_only();
                    ctx.set_handled();
                }
            }
            _ => {}
        }
    }

    /// Keys, when the canvas has the focus. The arrows move the picture.
    /// With Control or Command held, `=` and `-` magnify and reduce, `0`
    /// gives the actual size and `9` fits the picture to the window.
    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let TextEvent::Keyboard(key) = event else {
            return;
        };
        if !key.state.is_down() {
            return;
        }
        let step = if key.modifiers.shift() {
            LINE * 4.0
        } else {
            LINE
        } / self.zoom;
        let command = key.modifiers.ctrl() || key.modifiers.meta();
        let zoom_before = self.zoom;
        let mut fitted = false;
        match &key.key {
            Key::Named(NamedKey::ArrowLeft) => self.origin.x -= step,
            Key::Named(NamedKey::ArrowRight) => self.origin.x += step,
            Key::Named(NamedKey::ArrowUp) => self.origin.y -= step,
            Key::Named(NamedKey::ArrowDown) => self.origin.y += step,
            Key::Character(character) if command => {
                let middle = self.middle();
                match character.as_str() {
                    "=" | "+" => {
                        self.zoom_about(ZOOM_STEP, middle);
                    }
                    "-" => {
                        self.zoom_about(1.0 / ZOOM_STEP, middle);
                    }
                    "0" => {
                        self.zoom_to(1.0, middle);
                    }
                    "9" => {
                        self.fit();
                        fitted = true;
                    }
                    _ => return,
                }
            }
            _ => return,
        }
        self.fitted = fitted;
        if self.zoom != zoom_before {
            ctx.submit_action::<ZoomChanged>(ZoomChanged(self.zoom));
        }
        ctx.request_paint_only();
        ctx.set_handled();
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        _axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        // The canvas takes whatever room it is given.
        match len_req {
            LenReq::FitContent(space) => space,
            _ => Length::const_px(200.0),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        if self.size != size {
            self.size = size;
            if self.fitted {
                self.fit();
                ctx.submit_action::<ZoomChanged>(ZoomChanged(self.zoom));
            }
        }
        ctx.set_clip_path(size.to_rect());
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        // The desk the canvas lies on.
        painter.fill_rect(self.size.to_rect(), Color::from_rgb8(0x8E, 0x8E, 0x93));
        let view = self.view();
        // The part of the canvas the widget shows.
        let showing = kurbo::Rect::from_origin_size(self.origin, self.size / self.zoom);
        self.drawn = replay(
            painter,
            &self.list,
            &self.extents,
            view,
            showing,
            &mut self.images,
        );
    }

    fn accessibility_role(&self) -> Role {
        Role::Canvas
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_description("The diagram");
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// A view of a picture. `command` is carried out when its number changes,
/// and `on_zoom` hears of every change of magnification.
pub fn diagram<State, F>(
    list: Arc<DisplayList>,
    command: (u64, ViewCommand),
    on_zoom: F,
) -> Diagram<State, F>
where
    F: Fn(&mut State, f64) + Send + Sync + 'static,
{
    Diagram {
        list,
        command,
        on_zoom,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Diagram<State, F> {
    list: Arc<DisplayList>,
    command: (u64, ViewCommand),
    on_zoom: F,
    phantom: PhantomData<fn() -> State>,
}

impl<State, F> ViewMarker for Diagram<State, F> {}

impl<State, Action, F> View<State, Action, ViewCtx> for Diagram<State, F>
where
    State: 'static,
    F: Fn(&mut State, f64) + Send + Sync + 'static,
{
    type Element = Pod<DiagramWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        (
            ctx.with_action_widget(|ctx| ctx.create_pod(DiagramWidget::new(self.list.clone()))),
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
        if !Arc::ptr_eq(&prev.list, &self.list) {
            DiagramWidget::set_picture(&mut element, self.list.clone());
        }
        if prev.command.0 != self.command.0 {
            DiagramWidget::apply(&mut element, self.command.1);
        }
    }

    fn teardown(&self, (): &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}

    fn message(
        &self,
        (): &mut Self::ViewState,
        message: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_message::<ZoomChanged>() {
            Some(changed) => {
                (self.on_zoom)(state, changed.0);
                MessageResult::RequestRebuild
            }
            None => MessageResult::Stale,
        }
    }
}

#[cfg(test)]
mod tests {
    use diagrat_corpus::repository_document;
    use diagrat_format::graffle::read_graffle_file;
    use diagrat_model::Document;
    use diagrat_render::{NoText, Options, build};
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::masonry::core::{DefaultProperties, PropertySet};

    use super::*;

    const DESK: [u8; 4] = [0x8E, 0x8E, 0x93, 0xFF];
    const PAGE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    /// The fill of the circle named `start` in the flow document.
    const START: [u8; 4] = [0xD5, 0xE8, 0xD4, 0xFF];
    /// The middle of that circle, on the canvas.
    const START_AT: Point = Point::new(140.0, 80.0);

    /// The flow document's first canvas, 800 by 600, in a window of the
    /// given size. Text is left out so that no font matters.
    fn harness(width: u32, height: u32) -> TestHarness<DiagramWidget> {
        let file = read_graffle_file(repository_document("features/flow.graffle")).unwrap();
        let loaded = Document::from_plist(&file.data).unwrap();
        let list = build(
            &loaded.document.canvases[0],
            &Options::default(),
            &mut NoText,
        );
        let widget = DiagramWidget::new(Arc::new(list.with_shadows_as_images(3.0)));
        TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((width, height)),
        )
    }

    fn view_of(harness: &mut TestHarness<DiagramWidget>) -> (f64, Affine) {
        harness.edit_root_widget(|widget| (widget.widget.zoom, widget.widget.view()))
    }

    /// The colour the window shows where a point of the canvas is.
    fn seen(harness: &mut TestHarness<DiagramWidget>, on_canvas: Point) -> [u8; 4] {
        let (_, view) = view_of(harness);
        let at = view * on_canvas;
        harness.render().get_pixel(at.x as u32, at.y as u32).0
    }

    #[test]
    fn a_picture_opens_fitted_to_the_window() {
        let mut harness = harness(400, 400);
        let (zoom, _) = view_of(&mut harness);
        // 800 points across in 400 pixels, with a little room around it.
        assert!((zoom - 0.5 * FIT_SHARE).abs() < 1e-9, "{zoom}");
        let picture = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAT_APP_DUMP") {
            picture
                .save(std::path::Path::new(&directory).join("canvas-fitted.png"))
                .unwrap();
        }
        // The page is centred: desk above and below it, page in the middle.
        assert_eq!(picture.get_pixel(200, 10).0, DESK);
        assert_eq!(picture.get_pixel(200, 390).0, DESK);
        assert_eq!(picture.get_pixel(200, 200).0, PAGE);
        assert_eq!(seen(&mut harness, START_AT), START);
    }

    #[test]
    fn dragging_moves_the_picture_with_the_pointer() {
        let mut harness = harness(400, 400);
        let (zoom, before) = view_of(&mut harness);
        let grabbed = before * START_AT;
        harness.mouse_move(grabbed);
        harness.mouse_button_press(None);
        harness.mouse_move(grabbed + Vec2::new(60.0, -25.0));
        harness.mouse_button_release(None);
        let (zoom_after, after) = view_of(&mut harness);
        assert_eq!(zoom_after, zoom);
        // The point that was grabbed is still under the pointer.
        let now = after * START_AT;
        assert!(
            (now - (grabbed + Vec2::new(60.0, -25.0))).hypot() < 1e-6,
            "{now:?}"
        );
        assert_eq!(seen(&mut harness, START_AT), START);
        // Without a button held, moving the pointer moves nothing.
        harness.mouse_move(grabbed);
        assert_eq!(view_of(&mut harness).1, after);
    }

    #[test]
    fn the_window_can_ask_for_a_size_and_for_the_whole_picture() {
        let mut harness = harness(400, 300);
        let (fitted, _) = view_of(&mut harness);
        let middle = Point::new(200.0, 150.0);

        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::ActualSize);
        });
        let (zoom, view) = view_of(&mut harness);
        assert_eq!(zoom, 1.0);
        // Magnifying keeps the middle of the view where it was: the middle
        // of the canvas.
        assert!((view * Point::new(400.0, 300.0) - middle).hypot() < 1e-6);
        assert_eq!(seen(&mut harness, Point::new(400.0, 300.0)), PAGE);

        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::ZoomBy(2.0));
        });
        assert_eq!(view_of(&mut harness).0, 2.0);

        // However hard it is pushed, the magnification stays in range.
        for _ in 0..40 {
            harness.edit_root_widget(|mut widget| {
                DiagramWidget::apply(&mut widget, ViewCommand::ZoomBy(10.0));
            });
        }
        assert_eq!(view_of(&mut harness).0, ZOOM_RANGE.1);

        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::Fit);
        });
        assert_eq!(view_of(&mut harness).0, fitted);
        assert_eq!(seen(&mut harness, START_AT), START);
    }

    #[test]
    fn keys_move_and_magnify_once_the_canvas_has_the_focus() {
        use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent, Modifiers};

        let mut harness = harness(400, 400);
        let key = |key: Key, modifiers: Modifiers| {
            TextEvent::Keyboard(KeyboardEvent {
                state: KeyState::Down,
                key,
                modifiers,
                ..KeyboardEvent::default()
            })
        };
        // A click gives the canvas the focus.
        harness.mouse_move(Point::new(200.0, 200.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);

        let (fitted, before) = view_of(&mut harness);
        harness.process_text_event(key(Key::Named(NamedKey::ArrowRight), Modifiers::default()));
        let (_, after) = view_of(&mut harness);
        // The view moves right, so the picture moves left, by one step.
        let moved = after * START_AT - before * START_AT;
        assert!(
            (moved.x + LINE).abs() < 1e-9 && moved.y.abs() < 1e-9,
            "{moved:?}"
        );

        harness.process_text_event(key(Key::Character("=".into()), Modifiers::CONTROL));
        assert!((view_of(&mut harness).0 - fitted * ZOOM_STEP).abs() < 1e-12);
        harness.process_text_event(key(Key::Character("0".into()), Modifiers::META));
        assert_eq!(view_of(&mut harness).0, 1.0);
        harness.process_text_event(key(Key::Character("9".into()), Modifiers::CONTROL));
        assert_eq!(view_of(&mut harness).0, fitted);
        // Without the modifier, a character is not a command.
        harness.process_text_event(key(Key::Character("0".into()), Modifiers::default()));
        assert_eq!(view_of(&mut harness).0, fitted);
    }

    #[test]
    fn only_what_is_in_view_is_drawn() {
        use diagrat_model::{Canvas, Graphic, GraphicKind, Layer, Rect, Shape, Size};

        // Ten thousand boxes, a hundred to a row.
        let mut layer = Layer::new("Layer 1");
        for index in 0..10_000 {
            let (column, row) = (index % 100, index / 100);
            let mut graphic = Graphic::new(
                index + 1,
                GraphicKind::Shape(Shape {
                    bounds: Rect::new(column as f64 * 30.0, row as f64 * 30.0, 20.0, 20.0),
                    ..Shape::default()
                }),
            );
            graphic.style.shadow.draws = false;
            layer.graphics.push(Arc::new(graphic));
        }
        let mut canvas = Canvas::new(1, "Many");
        canvas.size = Some(Size::new(3000.0, 3000.0));
        canvas.layers = vec![Arc::new(layer)];
        let list = build(&canvas, &Options::default(), &mut NoText);
        // The page, and a fill and a stroke for each box.
        assert_eq!(list.items.len(), 20_001);

        let widget = DiagramWidget::new(Arc::new(list));
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((600, 600)),
        );
        let drawn = |harness: &mut TestHarness<DiagramWidget>| {
            harness.render();
            harness.edit_root_widget(|widget| widget.widget.drawn)
        };
        // Fitted, everything shows.
        let started = std::time::Instant::now();
        assert_eq!(drawn(&mut harness), 20_001);
        let whole = started.elapsed();

        // At actual size the window shows 600 points of 3,000 each way:
        // about four hundred boxes of the ten thousand.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::ActualSize);
        });
        let started = std::time::Instant::now();
        let shown = drawn(&mut harness);
        let part = started.elapsed();
        assert!((700..1100).contains(&shown), "{shown} items drawn");
        eprintln!("10,000 boxes: all of them in {whole:?}, the part in view in {part:?}");
    }

    #[test]
    fn the_wheel_moves_the_picture() {
        let mut harness = harness(400, 400);
        let (_, before) = view_of(&mut harness);
        harness.mouse_move(Point::new(200.0, 200.0));
        harness.mouse_wheel(Vec2::new(0.0, 30.0));
        let (_, after) = view_of(&mut harness);
        let moved = after * START_AT - before * START_AT;
        assert!(moved.x.abs() < 1e-9 && moved.y.abs() > 1.0, "{moved:?}");
    }
}
