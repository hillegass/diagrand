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

use masonry_winit::app::{AppDriver, MasonryState, MasonryUserEvent, NewWindow};
use xilem::masonry::app::RenderRoot;
use xilem::masonry::theme::default_property_set;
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

/// Runs the program until its last window closes, or `ended` is set.
pub fn run(
    event_loop: EventLoop<MasonryUserEvent>,
    windows: Vec<NewWindow>,
    driver: impl AppDriver + 'static,
    ended: Ended,
) -> Result<(), EventLoopError> {
    // Whoever set up logging first keeps it.
    let _ = xilem::masonry::app::try_init_tracing();
    let mut host = Host {
        state: MasonryState::new(
            event_loop.create_proxy(),
            event_loop.owned_display_handle(),
            windows,
            default_property_set(),
        ),
        driver: Box::new(driver),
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
