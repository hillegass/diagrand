//! The event loop, run here and not by the toolkit.
//!
//! The toolkit's own loop does two things wrong for a program with several
//! windows, and it is made to be replaced: every event is passed to the
//! toolkit as its own loop passes it, and two things are added.
//!
//! - **A window that comes into view is painted.** On a Mac the painter
//!   skips a frame for a window the system says cannot be seen, and a window
//!   that has just been made cannot be seen for a moment. The toolkit lets
//!   the frame go and paints again only when something changes, so a window
//!   whose last change came in that moment stayed empty until it was
//!   resized.
//! - **Every window is given its keys.** The toolkit sends a key that no
//!   widget has asked for to the root of the window, but only in windows
//!   that were there when the program started. A window made later heard no
//!   keys, and never heard that it had come to the front.
//!
//! And a third thing is mended. **The program ends when it is told to.**
//! The toolkit notes that the application wants to end and acts on the note
//! only after the next event from a window. Told to end by something that
//! is not from a window (Quit in the system's menu bar comes this way), it
//! went on running until the pointer next moved over a window. The
//! application sets a flag ([`Ended`]) that is looked at after every event.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use std::sync::Mutex;

use masonry_winit::app::{
    AppDriver, DriverCtx, MasonryState, MasonryUserEvent, NewWindow, WgpuContext,
    WindowId as Window,
};
use xilem::dpi::LogicalSize;
use xilem::masonry::app::RenderRoot;
use xilem::masonry::core::{ErasedAction, WidgetId};
use xilem::masonry::widgets::Passthrough;
use xilem::winit::application::ApplicationHandler;
use xilem::winit::error::EventLoopError;
use xilem::winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use xilem::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use xilem::winit::window::WindowId;

/// Whether the application has said that the program is to end. The
/// application keeps one copy and the event loop another.
#[derive(Debug, Clone, Default)]
pub struct Ended(Arc<AtomicBool>);

impl Ended {
    /// Says that the program is to end.
    pub fn set(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Sizes that windows are to be given, in the system's own points. The
/// application asks, and the event loop carries it out: the toolkit lets a
/// window's size be said only when the window is made.
#[derive(Debug, Clone, Default)]
pub struct Resizes(Arc<Mutex<Vec<Resize>>>);

/// A window, and the size it is to be given: across and down.
type Resize = (Window, (f64, f64));

impl Resizes {
    /// Asks for a window, which must exist, to be given a size.
    pub fn ask(&self, window: Window, size: (f64, f64)) {
        if let Ok(mut asked) = self.0.lock() {
            asked.push((window, size));
        }
    }

    /// What has been asked for and not yet done.
    pub fn take(&self) -> Vec<Resize> {
        self.0
            .lock()
            .map(|mut asked| std::mem::take(&mut *asked))
            .unwrap_or_default()
    }
}

/// Fields that are to have the keys once the window has been built
/// again, by the label each is known by (`focus_watch(…).label(…)`): a
/// field that appears where there was none, as a name in the sidebar when
/// it is renamed. A widget can take the keys only while it handles an
/// event, and the field does not exist until after the event that asked
/// for it, so the driver gives them after each action
/// (`Plan/21-suggestions-for-linebender.md`).
#[derive(Clone, Default)]
pub struct Focuses(Arc<Mutex<Vec<Focus>>>);

/// A window, the label of the field in it that is to have the keys, and
/// whether all its words are to be selected.
type Focus = (Window, &'static str, bool);

impl Focuses {
    /// Asks for the field labelled `label` in a window to have the keys,
    /// with all its words selected, so that what is typed replaces them.
    pub fn ask(&self, window: Window, label: &'static str) {
        if let Ok(mut asked) = self.0.lock() {
            asked.push((window, label, true));
        }
    }

    /// The same, with whatever is selected in the field left so: for a
    /// field a program has just selected some lines of (the brand's
    /// text, 5 December 2026).
    pub fn ask_as_it_is(&self, window: Window, label: &'static str) {
        if let Ok(mut asked) = self.0.lock() {
            asked.push((window, label, false));
        }
    }

    /// What has been asked for and not yet done: the window, the field's
    /// label, and whether all its words are to be selected.
    pub fn take(&self) -> Vec<Focus> {
        self.0
            .lock()
            .map(|mut asked| std::mem::take(&mut *asked))
            .unwrap_or_default()
    }
}

/// Gives the keys to the field labelled `label`, if the window has one:
/// to the first thing in it that takes them, with all its words selected
/// if `whole` says so, so that what is typed replaces them. Says whether
/// it did.
pub fn focus_field(root: &mut RenderRoot, label: &str, whole: bool) -> bool {
    use xilem::masonry::core::WidgetRef;
    fn takes_keys(widget: WidgetRef<'_, dyn xilem::masonry::core::Widget>) -> Option<WidgetId> {
        if widget.ctx().accepts_focus() {
            return Some(widget.id());
        }
        widget.children().into_iter().find_map(takes_keys)
    }
    fn find(
        widget: WidgetRef<'_, dyn xilem::masonry::core::Widget>,
        label: &str,
    ) -> Option<WidgetId> {
        if let Some(watch) = widget.downcast::<diagrand_ui_kit::FocusWatch>()
            && watch.inner().label() == Some(label)
        {
            return takes_keys(widget);
        }
        widget
            .children()
            .into_iter()
            .find_map(|child| find(child, label))
    }
    let Some(id) = find(root.get_subwindow_root(0), label) else {
        return false;
    };
    root.edit_widget(id, |mut widget| {
        if whole
            && let Some(mut area) = widget.try_downcast::<xilem::masonry::widgets::TextArea<true>>()
        {
            let end = area.widget.text().to_string().len();
            xilem::masonry::widgets::TextArea::select_byte_range(&mut area, 0, end);
        }
    });
    root.focus_on(Some(id))
}

/// How much of a screen is left clear round a window that is given a
/// size, across and down, for the system's menu bar, a dock and the
/// window's own title.
const CLEAR: (f64, f64) = (40.0, 140.0);

/// The application's driver, with the sizes it asks for carried out after
/// each thing it does.
struct Sizing<D> {
    driver: D,
    resizes: Resizes,
    focuses: Focuses,
}

impl<D> Sizing<D> {
    fn resize(&self, ctx: &mut DriverCtx<'_>) {
        for (window, (width, height)) in self.resizes.take() {
            let handle = ctx.window(window).handle();
            // No larger than the screen it is on has room for.
            let (mut width, mut height) = (width, height);
            if let Some(monitor) = handle.current_monitor() {
                let room: LogicalSize<f64> = monitor.size().to_logical(monitor.scale_factor());
                width = width.min(room.width - CLEAR.0);
                height = height.min(room.height - CLEAR.1);
            }
            let _ = handle.request_inner_size(LogicalSize::new(width, height));
        }
        for (window, label, whole) in self.focuses.take() {
            focus_field(ctx.render_root(window), label, whole);
        }
    }
}

impl<D: AppDriver> AppDriver for Sizing<D> {
    fn on_action(
        &mut self,
        window: Window,
        ctx: &mut DriverCtx<'_>,
        widget: WidgetId,
        action: ErasedAction,
    ) {
        self.driver.on_action(window, ctx, widget, action);
        self.resize(ctx);
    }

    fn on_async_action(&mut self, window: Window, ctx: &mut DriverCtx<'_>, action: ErasedAction) {
        self.driver.on_async_action(window, ctx, action);
        self.resize(ctx);
    }

    fn on_start(&mut self, state: &mut MasonryState) {
        self.driver.on_start(state);
    }

    fn on_close_requested(&mut self, window: Window, ctx: &mut DriverCtx<'_>) {
        self.driver.on_close_requested(window, ctx);
    }

    fn on_wgpu_ready(&mut self, wgpu: &WgpuContext<'_>) {
        self.driver.on_wgpu_ready(wgpu);
    }
}

/// Runs the program until its last window closes, or `ended` is set.
pub fn run(
    event_loop: EventLoop<MasonryUserEvent>,
    windows: Vec<NewWindow>,
    driver: impl AppDriver + 'static,
    ended: Ended,
    resizes: Resizes,
    focuses: Focuses,
) -> Result<(), EventLoopError> {
    // Whoever set up logging first keeps it.
    let _ = xilem::masonry::app::try_init_tracing();
    let mut host = Host {
        state: MasonryState::new(
            event_loop.create_proxy(),
            event_loop.owned_display_handle(),
            windows,
            // The light look, for every window.
            diagrand_ui_kit::theme::properties(),
        ),
        driver: Box::new(Sizing {
            driver,
            resizes,
            focuses,
        }),
        ended,
    };
    event_loop.run_app(&mut host)
}

struct Host {
    state: MasonryState,
    driver: Box<dyn AppDriver>,
    ended: Ended,
}

impl Host {
    /// Stops the event loop if the application has said the program is to
    /// end.
    fn end_if_told(&self, event_loop: &ActiveEventLoop) {
        if self.ended.is_set() {
            event_loop.exit();
        }
    }

    /// Has each window send the keys nothing wanted to the widget at its
    /// root, as the toolkit does for the windows it starts with.
    fn give_keys(&mut self) {
        if self.state.is_suspended() {
            return;
        }
        for root in self.state.roots() {
            give_keys(root);
        }
    }
}

/// Has a window send the keys nothing wanted to the widget the application
/// put at its root, which the toolkit wraps in one of its own.
pub fn give_keys(root: &mut RenderRoot) {
    let inside = root
        .get_subwindow_root(0)
        .downcast::<Passthrough>()
        .map(|outer| outer.inner().inner_id());
    if let Some(inside) = inside {
        root.set_focus_fallback(Some(inside));
    }
}

impl ApplicationHandler<MasonryUserEvent> for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.state.handle_resumed(event_loop, &mut *self.driver);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.state.handle_suspended(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        let came_into_view = matches!(event, WindowEvent::Occluded(false));
        self.state
            .handle_window_event(event_loop, window, event, self.driver.as_mut());
        if came_into_view {
            // Whatever was painted while it could not be seen was thrown
            // away: paint it now.
            self.state.handle_window_event(
                event_loop,
                window,
                WindowEvent::RedrawRequested,
                self.driver.as_mut(),
            );
        }
        self.give_keys();
        self.end_if_told(event_loop);
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, device: DeviceId, event: DeviceEvent) {
        self.state
            .handle_device_event(event_loop, device, event, self.driver.as_mut());
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: MasonryUserEvent) {
        self.state
            .handle_user_event(event_loop, event, self.driver.as_mut());
        // A window is made when the program hears that a document has been
        // read, which comes this way.
        self.give_keys();
        // And so does what is chosen in the system's menu bar, Quit among
        // it, which the toolkit would not act on until a window next had
        // something to say.
        self.end_if_told(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.state.handle_about_to_wait(event_loop);
        let wakeup = self.state.next_timer_wakeup();
        event_loop.set_control_flow(wakeup.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.state
            .handle_new_events(event_loop, cause, self.driver.as_mut());
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.state.handle_exiting(event_loop);
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.state.handle_memory_warning(event_loop);
    }
}
