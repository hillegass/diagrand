//! The canvas: a widget that shows a picture of a diagram and lets it be
//! moved about and magnified.
//!
//! The widget owns the view of the picture: how large, and which part. A
//! drag or a turn of the wheel changes that and repaints, without the rest
//! of the window hearing of it. Only a change of magnification is reported,
//! so that the window can show the figure.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

use diagrand_model::RulerScale;
use diagrand_render::DisplayList;
use kurbo::{Affine, Axis, Line, Point, Rect, Size, Stroke, Vec2};
use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::masonry::accesskit::{Node, Role};
use xilem::masonry::core::{
    AccessCtx, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx,
    PointerButtonEvent, PointerEvent, PointerGesture, PointerScrollEvent, PointerUpdate,
    PropertiesMut, PropertiesRef, RegisterCtx, ScrollDelta, Widget, WidgetMut, render_text,
};
use xilem::masonry::imaging::Painter;
use xilem::masonry::layout::{LenReq, Length};
use xilem::masonry::parley::{GenericFamily, Layout, StyleProperty};
use xilem::masonry::theme;
use xilem::peniko::Color;
use xilem::{Pod, ViewCtx};

use crate::replay::{Extents, Images, replay};
use crate::ruler::marks;

/// The smallest and largest magnification: 5% and 6,400%.
const ZOOM_RANGE: (f64, f64) = (0.05, 64.0);

/// How much of the widget a picture fills when it is fitted to it.
const FIT_SHARE: f64 = 0.94;

/// The distance one notch of a wheel, or one press of an arrow key, moves
/// the picture, in pixels.
pub const LINE: f64 = 40.0;

/// How wide a ruler is, in pixels.
pub const RULER: f64 = 18.0;

/// The size of the numbers on a ruler.
const RULER_TEXT: f32 = 9.5;

/// How long the marks on a ruler are: one with a number, and one between.
const MARK_LENGTHS: (f64, f64) = (RULER, 5.0);

/// No more numbers than this are kept set, ready to paint.
const MOST_KEPT_NUMBERS: usize = 512;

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
    /// Move the view over the picture, by so many pixels.
    PanBy(Vec2),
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
    /// What the rulers measure in, if they are showing.
    rulers: Option<RulerScale>,
    /// The numbers on the rulers, set and kept from one painting to the
    /// next.
    numbers: HashMap<String, Layout<BrushIndex>>,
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
            rulers: None,
            numbers: HashMap::new(),
        }
    }

    /// Shows rulers along the top and the left, or takes them away.
    pub fn with_rulers(mut self, rulers: Option<RulerScale>) -> Self {
        self.rulers = rulers;
        self
    }

    /// The part of the widget the picture shows through: all of it but the
    /// rulers.
    fn window(&self) -> Rect {
        let edge = if self.rulers.is_some() { RULER } else { 0.0 };
        Rect::new(
            edge.min(self.size.width),
            edge.min(self.size.height),
            self.size.width,
            self.size.height,
        )
    }

    /// Magnification and place that show the whole picture in the widget.
    fn fit(&mut self) {
        let area = self.list.area;
        let window = self.window();
        if window.is_zero_area() || area.is_zero_area() {
            return;
        }
        let zoom = (window.width() / area.width()).min(window.height() / area.height()) * FIT_SHARE;
        self.zoom = zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        self.center_on(area.center());
        self.fitted = true;
    }

    fn center_on(&mut self, point: Point) {
        self.origin = point - self.middle().to_vec2() / self.zoom;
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

    /// The middle of the part the picture shows through.
    fn middle(&self) -> Point {
        self.window().center()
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

    /// Shows rulers, or takes them away. A picture that was fitted is
    /// fitted again to the room that is left.
    pub fn set_rulers(this: &mut WidgetMut<'_, Self>, rulers: Option<RulerScale>) {
        if this.widget.rulers == rulers {
            return;
        }
        let had = this.widget.rulers.is_some();
        this.widget.rulers = rulers;
        if had != rulers.is_some() && this.widget.fitted {
            this.widget.fit();
            let zoom = this.widget.zoom;
            this.ctx.submit_action::<ZoomChanged>(ZoomChanged(zoom));
        }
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
            ViewCommand::PanBy(pixels) => {
                if pixels.x.is_finite() && pixels.y.is_finite() {
                    widget.origin += pixels / widget.zoom;
                    widget.fitted = false;
                }
            }
        }
        let zoom = widget.zoom;
        this.ctx.submit_action::<ZoomChanged>(ZoomChanged(zoom));
        this.ctx.request_render();
    }
}

impl DiagramWidget {
    /// A number, or the name of a unit, set in the small type of the
    /// rulers. Each is set once and kept.
    fn number(&mut self, ctx: &mut PaintCtx<'_>, text: &str) -> &Layout<BrushIndex> {
        if self.numbers.len() >= MOST_KEPT_NUMBERS && !self.numbers.contains_key(text) {
            self.numbers.clear();
        }
        self.numbers.entry(text.to_owned()).or_insert_with(|| {
            let (font_ctx, layout_ctx) = ctx.text_contexts();
            let mut builder = layout_ctx.ranged_builder(font_ctx, text, 1.0, true);
            builder.push_default(StyleProperty::FontSize(RULER_TEXT));
            builder.push_default(GenericFamily::SystemUi);
            let mut layout = Layout::new();
            builder.build_into(&mut layout, text);
            layout.break_all_lines(None);
            layout
        })
    }

    /// Paints the rulers over the edges of the picture: one along the top,
    /// one down the left, and the name of the unit where they meet.
    fn paint_rulers(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        painter: &mut Painter<'_>,
        scale: RulerScale,
    ) {
        const PAPER: Color = theme::ZYNC_800;
        const INK: Color = theme::ZYNC_500;
        const NUMBERS: Color = theme::TEXT_COLOR;
        let size = self.size;
        let stroke = Stroke::new(1.0);
        painter.fill_rect(Rect::new(0.0, 0.0, size.width, RULER), PAPER);
        painter.fill_rect(Rect::new(0.0, 0.0, RULER, size.height), PAPER);

        // Along the top. The ruler begins where the left one ends.
        let start = self.origin.x + RULER / self.zoom;
        for mark in marks(start, self.zoom, size.width - RULER, scale) {
            // Marks sit on whole pixels, so that they are sharp.
            let x = (RULER + mark.at).floor() + 0.5;
            let length = if mark.label.is_some() {
                MARK_LENGTHS.0
            } else {
                MARK_LENGTHS.1
            };
            painter
                .stroke(Line::new((x, RULER - length), (x, RULER)), &stroke, INK)
                .draw();
            if let Some(label) = &mark.label {
                let number = self.number(ctx, label);
                render_text(
                    painter,
                    Affine::translate((x + 3.0, 1.0)),
                    number,
                    &[NUMBERS.into()],
                    true,
                );
            }
        }

        // Down the left, with its numbers turned to read upward.
        let start = self.origin.y + RULER / self.zoom;
        for mark in marks(start, self.zoom, size.height - RULER, scale) {
            let y = (RULER + mark.at).floor() + 0.5;
            let length = if mark.label.is_some() {
                MARK_LENGTHS.0
            } else {
                MARK_LENGTHS.1
            };
            painter
                .stroke(Line::new((RULER - length, y), (RULER, y)), &stroke, INK)
                .draw();
            if let Some(label) = &mark.label {
                let number = self.number(ctx, label);
                let turned = Affine::translate((1.0, y - 3.0))
                    * Affine::rotate(-std::f64::consts::FRAC_PI_2);
                render_text(painter, turned, number, &[NUMBERS.into()], true);
            }
        }

        // The corner, over the ends of both, says what the numbers count.
        painter.fill_rect(Rect::new(0.0, 0.0, RULER, RULER), PAPER);
        let unit = self.number(ctx, scale.unit.abbreviation());
        let across = (RULER - f64::from(unit.width())) / 2.0;
        let down = (RULER - f64::from(unit.height())) / 2.0;
        render_text(
            painter,
            Affine::translate((across.max(0.0), down.max(0.0))),
            unit,
            &[INK.into()],
            true,
        );
        painter
            .stroke(
                Line::new((0.0, RULER - 0.5), (size.width, RULER - 0.5)),
                &stroke,
                INK,
            )
            .draw();
        painter
            .stroke(
                Line::new((RULER - 0.5, 0.0), (RULER - 0.5, size.height)),
                &stroke,
                INK,
            )
            .draw();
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
        ctx: &mut PaintCtx<'_>,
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
        if let Some(scale) = self.rulers {
            self.paint_rulers(ctx, painter, scale);
        }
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
        rulers: None,
        on_zoom,
        phantom: PhantomData,
    }
}

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Diagram<State, F> {
    list: Arc<DisplayList>,
    command: (u64, ViewCommand),
    rulers: Option<RulerScale>,
    on_zoom: F,
    phantom: PhantomData<fn() -> State>,
}

impl<State, F> Diagram<State, F> {
    /// Shows rulers along the top and the left, measuring in a unit.
    pub fn rulers(mut self, rulers: Option<RulerScale>) -> Self {
        self.rulers = rulers;
        self
    }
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
            ctx.with_action_widget(|ctx| {
                ctx.create_pod(DiagramWidget::new(self.list.clone()).with_rulers(self.rulers))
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
        if prev.rulers != self.rulers {
            DiagramWidget::set_rulers(&mut element, self.rulers);
        }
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
    use diagrand_corpus::repository_document;
    use diagrand_format::graffle::read_graffle_file;
    use diagrand_model::Document;
    use diagrand_render::{NoText, Options, build};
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
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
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
    fn the_window_can_move_the_view_by_a_step() {
        let mut harness = harness(400, 400);
        let (fitted, before) = view_of(&mut harness);
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::PanBy(Vec2::new(LINE, 0.0)));
        });
        let (zoom, after) = view_of(&mut harness);
        assert_eq!(zoom, fitted);
        // The view moves right, so the picture moves left, by one step.
        let moved = after * START_AT - before * START_AT;
        assert!(
            (moved.x + LINE).abs() < 1e-9 && moved.y.abs() < 1e-9,
            "{moved:?}"
        );
        // A step that is no number moves nothing.
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::apply(&mut widget, ViewCommand::PanBy(Vec2::new(f64::NAN, 0.0)));
        });
        assert_eq!(view_of(&mut harness).1, after);
    }

    #[test]
    fn rulers_take_the_top_and_left_and_the_picture_fits_in_the_rest() {
        let mut harness = harness(400, 400);
        let (plain, _) = view_of(&mut harness);
        let without = harness.render();
        harness.edit_root_widget(|mut widget| {
            DiagramWidget::set_rulers(&mut widget, Some(RulerScale::default()));
        });
        let (ruled, view) = view_of(&mut harness);
        // 800 points across in what is left of 400 pixels.
        assert!(
            (ruled - (400.0 - RULER) / 800.0 * FIT_SHARE).abs() < 1e-9,
            "{ruled}"
        );
        // The middle of the canvas is in the middle of what is left.
        let middle = view * Point::new(400.0, 300.0);
        let expected = Point::new((400.0 + RULER) / 2.0, (400.0 + RULER) / 2.0);
        assert!((middle - expected).hypot() < 1e-6, "{middle:?}");

        let with = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            with.save(std::path::Path::new(&directory).join("canvas-rulers.png"))
                .unwrap();
        }
        // The rulers cover the desk along the top and the left, and leave
        // the rest alone.
        assert_eq!(without.get_pixel(200, 5).0, DESK);
        assert_ne!(with.get_pixel(200, 5).0, DESK);
        assert_ne!(with.get_pixel(5, 200).0, DESK);
        assert_eq!(with.get_pixel(395, 395).0, DESK);
        assert_eq!(seen(&mut harness, START_AT), START);
        // Somewhere along the top there is a mark: not all one colour.
        let top: std::collections::HashSet<[u8; 4]> = (RULER as u32 + 1..400)
            .map(|x| with.get_pixel(x, RULER as u32 - 3).0)
            .collect();
        assert!(top.len() > 1, "the top ruler has no marks");

        // Taking them away gives the room back.
        harness.edit_root_widget(|mut widget| DiagramWidget::set_rulers(&mut widget, None));
        assert_eq!(view_of(&mut harness).0, plain);
    }

    #[test]
    fn only_what_is_in_view_is_drawn() {
        use diagrand_model::{Canvas, Graphic, GraphicKind, Layer, Rect, Shape, Size};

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
