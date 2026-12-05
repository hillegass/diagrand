//! Tests of the window: the program driven with no screen.

mod branding;
mod canvas_tab;
mod checking;
mod drawing;
mod equations;
mod inspecting;
mod looks;
mod menus_and_keys;
mod sheets;
mod the_sidebar;
mod the_stencils;
mod typing;
mod windows;

use diagrand_corpus::repository_document;
use diagrand_ui_kit::command::{Row, number};
use xilem::tokio::sync::mpsc::unbounded_channel;

use super::*;
use crate::work::{Type, carry_out};

/// The program with workers that work when told to.
struct Bench {
    app: App,
    /// Each window's worker: where its requests are sent, and where
    /// they arrive.
    workers: Vec<(
        WindowId,
        UnboundedSender<Request>,
        UnboundedReceiver<Request>,
    )>,
    text: Type,
}

impl Bench {
    fn new() -> Self {
        let mut bench = Self {
            app: App::new(MenuStyle::InWindow),
            workers: Vec::new(),
            text: Type::default(),
        };
        bench.staff();
        bench
    }

    /// Gives every window that has no worker one of the bench's.
    fn staff(&mut self) {
        for win in &mut self.app.windows {
            if !self.workers.iter().any(|(id, ..)| *id == win.id) {
                let (sender, requests) = unbounded_channel();
                win.employ(sender.clone());
                self.workers.push((win.id, sender, requests));
            }
        }
    }

    /// Gives every window back the bench's worker. Building a window's
    /// views in a test starts a worker of the toolkit's, which takes the
    /// bench's place, and what was asked of it then went nowhere.
    fn rehire(&mut self) {
        for (id, sender, _) in &self.workers {
            if let Some(win) = self.app.windows.iter_mut().find(|win| win.id == *id) {
                win.employ(sender.clone());
            }
        }
    }

    /// Carries out everything asked for so far, and whatever that leads
    /// to. Returns how many requests there were.
    fn work(&mut self) -> usize {
        let mut done = 0;
        loop {
            self.staff();
            let mut replies = Vec::new();
            for (id, _, requests) in &mut self.workers {
                while let Ok(request) = requests.try_recv() {
                    done += 1;
                    if let Some(reply) = carry_out(request, &self.text) {
                        replies.push((*id, reply));
                    }
                }
            }
            if replies.is_empty() {
                return done;
            }
            for (id, reply) in replies {
                self.app.heard(id, reply);
            }
        }
    }

    /// The window in front.
    fn front(&self) -> &Win {
        self.app.front().unwrap()
    }

    fn run(&mut self, command: Command) {
        self.app.run(self.app.front, command);
    }

    /// What the window in front hears from its worker.
    fn heard(&mut self, reply: Reply) {
        self.app.heard(self.app.front, reply);
    }

    /// Chooses a document in the front window's Open dialog.
    fn open(&mut self, document: &str) {
        let path = repository_document(document);
        self.heard(Reply::Chosen(Purpose::Open, Some(path)));
        self.work();
    }

    fn titles(&self) -> Vec<String> {
        self.app.windows.iter().map(Win::title).collect()
    }

    /// Opens a copy of a document that a test may change, and returns
    /// where the copy is.
    fn open_copy(&mut self, document: &str, test: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("diagrand-app-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let copy = directory.join(Path::new(document).file_name().unwrap());
        std::fs::copy(repository_document(document), &copy).unwrap();
        self.heard(Reply::Chosen(Purpose::Open, Some(copy.clone())));
        self.work();
        copy
    }

    /// The window in front, to change.
    fn front_mut(&mut self) -> &mut Win {
        let front = self.app.front;
        self.app.win(front).unwrap()
    }
}

fn picture(win: &Win) -> Option<&Arc<diagrand_render::DisplayList>> {
    let open = win.open.as_ref()?;
    open.drawn[open.canvas]
        .as_ref()
        .map(|(_, drawn)| &drawn.picture)
}

/// A place for messages to go when there is no window to take them.
#[derive(Debug)]
struct Nowhere;

impl xilem::core::RawProxy for Nowhere {
    fn send_message(
        &self,
        _path: Arc<[xilem::core::ViewId]>,
        _message: xilem::core::SendMessage,
    ) -> Result<(), xilem::core::ProxyError> {
        Ok(())
    }

    fn dyn_debug(&self) -> &dyn std::fmt::Debug {
        self
    }
}

/// A picture of a window: the color at each place.
struct Painted {
    width: u32,
    pixels: Vec<[u8; 4]>,
}

impl Painted {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.pixels[(y * self.width + x) as usize]
    }

    /// The places along a row that are a color.
    fn along(&self, y: u32, color: [u8; 4]) -> Vec<u32> {
        (0..self.width)
            .filter(|&x| self.at(x, y) == color)
            .collect()
    }

    /// How many colors there are along part of a row.
    fn colors(&self, x: std::ops::Range<u32>, y: u32) -> usize {
        x.map(|x| self.at(x, y))
            .collect::<std::collections::HashSet<_>>()
            .len()
    }
}

/// The front window's contents as first built, painted with no window.
fn painted(bench: &mut Bench, name: &str) -> Painted {
    painted_at(bench, name, (900, 600)).0
}

/// The same in a window of a size, with where each small picture that is
/// pressed (a tool's, a tab's) is in it, by what it says.
fn painted_at(
    bench: &mut Bench,
    name: &str,
    size: (u32, u32),
) -> (Painted, Vec<(String, kurbo::Rect)>) {
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::core::View as _;
    use xilem::masonry::core::Widget as _;
    use xilem::masonry::properties::Dimensions;
    use xilem::masonry::widgets::Passthrough;

    let runtime = Arc::new(xilem::tokio::runtime::Runtime::new().unwrap());
    let mut ctx = xilem::ViewCtx::new(Arc::new(Nowhere), runtime);
    let contents = view(bench.app.menus, bench.front());
    let (pod, mut state) = contents.build(&mut ctx, &mut bench.app);
    bench.rehire();
    let mut harness = TestHarness::create_with(
        theme::properties(),
        Passthrough::new(pod.new_widget)
            .prepare()
            .with_props(Dimensions::MAX),
        TestHarnessParams::default()
            .with_size(size)
            .with_background(theme::WINDOW),
    );
    // A picture the window draws itself (`xilem::view::canvas`, the
    // equation panel's) is painted only when the view is built again,
    // which the toolkit does once it is laid out: so here.
    if std::iter::from_fn(|| harness.pop_action_erased()).count() > 0 {
        let again = view(bench.app.menus, bench.front());
        harness.edit_root_widget(|mut root| {
            let mut inside = Passthrough::child_mut(&mut root);
            again.rebuild(
                &contents,
                &mut state,
                &mut ctx,
                inside.downcast(),
                &mut bench.app,
            );
        });
        bench.rehire();
    }
    let picture = harness.render();
    if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
        picture
            .save(Path::new(&directory).join(format!("{name}.png")))
            .unwrap();
    }
    // Building the window gave it a worker of its own. The bench's is
    // put back, so that work is still done when told.
    let front = bench.app.front;
    if let Some((_, sender, _)) = bench.workers.iter().find(|(id, ..)| *id == front) {
        let sender = sender.clone();
        bench.app.win(front).unwrap().employ(sender);
    }
    let mut pictures = Vec::new();
    harness.inspect_widgets(|widget| {
        if let Some(icon) = widget.downcast::<diagrand_ui_kit::Icon>() {
            pictures.push((
                icon.inner().description().to_owned(),
                widget.ctx().bounding_box(),
            ));
        }
    });
    (
        Painted {
            width: picture.width(),
            pixels: picture.pixels().map(|pixel| pixel.0).collect(),
        },
        pictures,
    )
}

/// Builds a window's contents with no screen, sends them an event, and
/// passes what the widgets report to the views, as the toolkit does.
/// Returns how many reports there were.
///
/// Every one must be answered with an action. That is what has the
/// toolkit ask the program again what it shows; any other answer leaves
/// the windows and the menu bar as they were until something else
/// happens, which once left the menus speaking for the wrong window.
fn told(bench: &mut Bench, id: WindowId, event: xilem::masonry::core::TextEvent) -> usize {
    driven(
        bench,
        id,
        vec![Box::new(move |harness| {
            harness.process_text_event(event);
        })],
    )
}

/// The window's contents under test: the toolkit's own wrapper round
/// what the program builds.
type Shown = masonry_testing::TestHarness<xilem::masonry::widgets::Passthrough>;

/// One thing done to a window under test.
type Step = Box<dyn FnOnce(&mut Shown)>;

/// As [`told`], for anything that can be done to a window: each step
/// is carried out, and what the widgets then report is passed to the
/// views. The views are not built again between the steps. Returns how
/// many reports the last step led to.
fn driven(bench: &mut Bench, id: WindowId, steps: Vec<Step>) -> usize {
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::core::{DynMessage, MessageCtx, MessageResult, View as _, ViewPathTracker as _};
    use xilem::masonry::core::Widget as _;
    use xilem::masonry::properties::Dimensions;
    use xilem::masonry::widgets::Passthrough;

    let runtime = Arc::new(xilem::tokio::runtime::Runtime::new().unwrap());
    let mut ctx = xilem::ViewCtx::new(Arc::new(Nowhere), runtime);
    let contents = view(bench.app.menus, bench.app.win(id).unwrap());
    let (pod, mut state) = contents.build(&mut ctx, &mut bench.app);
    bench.rehire();
    let mut harness = TestHarness::create_with(
        theme::properties(),
        Passthrough::new(pod.new_widget)
            .prepare()
            .with_props(Dimensions::MAX),
        TestHarnessParams::default()
            .with_size((900, 600))
            .with_background(theme::WINDOW),
    );
    host::give_keys(harness.render_root());
    // A field asked to have the keys has them, as the host gives them.
    for (_, label, whole) in bench.app.focuses.take() {
        assert!(
            host::focus_field(harness.render_root(), label, whole),
            "no field {label} to give the keys to"
        );
    }
    // What laying the window out reported (the canvas, its
    // magnification) is passed on too, but not counted.
    let mut reports = 0;
    for step in std::iter::once(None).chain(steps.into_iter().map(Some)) {
        if let Some(step) = step {
            step(&mut harness);
            reports = 0;
        }
        while let Some((action, widget)) = harness.pop_action_erased() {
            let said = format!(
                "{action:?} from {}",
                harness.get_widget_with_id(widget).short_type_name()
            );
            let path = ctx.get_id_path(widget).expect("a widget of a view").clone();
            let mut message =
                MessageCtx::new(std::mem::take(ctx.environment()), path, DynMessage(action));
            let answer = harness.edit_root_widget(|mut root| {
                let mut inside = Passthrough::child_mut(&mut root);
                contents.message(&mut state, &mut message, inside.downcast(), &mut bench.app)
            });
            // A picture drawn by the window (`xilem::view::canvas`, the
            // equation panel's) asks to be drawn again when it is laid out
            // at a new size, which is no report of the window's.
            // Nor is a press that a button passes over (one with the second
            // button, which a row's own watcher hears).
            if matches!(answer, MessageResult::RequestRebuild | MessageResult::Nop) {
                continue;
            }
            assert!(
                matches!(answer, MessageResult::Action(())),
                "answered {answer:?} to {said}"
            );
            reports += 1;
        }
    }
    reports
}

/// Where a graphic of the first canvas is, in the window in front.
fn where_is(bench: &Bench, id: i64) -> diagrand_model::Rect {
    let open = bench.front().open.as_ref().unwrap();
    open.loaded.document.canvases[0]
        .find(id)
        .unwrap()
        .bounds()
        .unwrap()
}

/// Whether the menus of the window in front let a command be run.
fn enabled(bench: &Bench, command: Command) -> bool {
    bench
        .front()
        .menus()
        .iter()
        .flat_map(|menu| menu.items.iter())
        .find_map(|item| match item {
            Item::Entry(entry) if entry.command == command => Some(entry.enabled),
            _ => None,
        })
        .unwrap()
}

/// Opens the panel a color is chosen in, as a press on its swatch does.
fn open_panel(name: &'static str) -> Command {
    Command::ColorPanel(PanelDo::Open(
        name,
        // Where the fill's swatch is in a window of the tests' size.
        kurbo::Rect::new(618.0, 234.0, 662.0, 256.0),
    ))
}

/// Which color the panel of the window in front is open for.
fn panel_of(bench: &Bench) -> Option<&'static str> {
    bench.front().color_panel.as_ref().map(|panel| panel.name)
}

/// A property of a graphic of the first canvas of the window in front.
fn read_property(bench: &Bench, id: i64, name: &str) -> String {
    let open = bench.front().open.as_ref().unwrap();
    let graphic = open.loaded.document.canvases[0].find(id).unwrap();
    properties::find(name).unwrap().read(graphic).unwrap()
}

/// Folds every part of the inspector but those named, so that a test is
/// about what it names wherever the parts begin folded or open.
fn open_only(bench: &mut Bench, titles: &[&'static str]) {
    bench.front_mut().folded = crate::inspector::PARTS
        .iter()
        .copied()
        .filter(|title| !titles.contains(title))
        .collect();
}

/// What the pop-up list named `name` shows as chosen, and where its
/// middle is: found by its name, not by its place among the others.
fn pop_up(harness: &mut Shown, name: &str) -> (Option<usize>, kurbo::Point) {
    let mut found = None;
    harness.inspect_widgets(|widget| {
        if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>()
            && button.inner().label() == Some(name)
        {
            found = Some((
                button.inner().chosen(),
                widget.ctx().bounding_box().center(),
            ));
        }
    });
    found.unwrap_or_else(|| panic!("no pop-up list for {name}"))
}

/// A step that presses the field for `name` and lets it go: found by its
/// name, not by where it is.
fn press_field(name: &'static str) -> Step {
    Box::new(move |harness| {
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(watch) = widget.downcast::<diagrand_ui_kit::FocusWatch>()
                && watch.inner().label() == Some(name)
            {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        let at = found.unwrap_or_else(|| panic!("no field for {name}"));
        harness.mouse_move(at);
        harness.mouse_button_press(Some(xilem::masonry::core::PointerButton::Primary));
        harness.mouse_button_release(Some(xilem::masonry::core::PointerButton::Primary));
    })
}

/// A step that moves the pointer onto the control whose words, shown
/// when the pointer rests on it, begin `words`: found by what it says,
/// not by where it is.
/// A double click on words, a label's, as the system sends one: the
/// second press counted as the second.
fn double_click_words(words: &'static str) -> Step {
    click_words(words, 2, xilem::masonry::core::keyboard::Modifiers::empty())
}

/// Clicks on words, a label's, so many times in a row with keys held.
fn click_words(
    words: &'static str,
    clicks: u8,
    modifiers: xilem::masonry::core::keyboard::Modifiers,
) -> Step {
    press_words(
        words,
        clicks,
        modifiers,
        xilem::masonry::core::PointerButton::Primary,
    )
}

/// Presses on words, a label's, with a button of the pointer, so many
/// times in a row with keys held.
fn press_words(
    words: &'static str,
    clicks: u8,
    modifiers: xilem::masonry::core::keyboard::Modifiers,
    button: xilem::masonry::core::PointerButton,
) -> Step {
    Box::new(move |harness| {
        use xilem::masonry::core::{
            PointerButtonEvent, PointerEvent, PointerInfo, PointerState, PointerType,
        };
        let mut found = None;
        harness.inspect_widgets(|widget| {
            // The first such words, from the top.
            let says = widget
                .downcast::<xilem::masonry::widgets::Label>()
                .is_some_and(|label| label.inner().text().as_ref() == words)
                || widget
                    .downcast::<diagrand_ui_kit::ElidedLabel>()
                    .is_some_and(|label| label.inner().text() == words);
            if says && found.is_none() {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        let at = found.unwrap_or_else(|| panic!("no words {words:?}"));
        harness.mouse_move(at);
        let pointer = PointerInfo {
            pointer_id: None,
            persistent_device_id: None,
            pointer_type: PointerType::Mouse,
        };
        for count in 1..=clicks {
            let state = PointerState {
                position: xilem::dpi::PhysicalPosition::new(at.x, at.y),
                count,
                modifiers,
                ..PointerState::default()
            };
            let event = |state: PointerState| PointerButtonEvent {
                button: Some(button),
                pointer,
                state,
            };
            harness.process_pointer_event(PointerEvent::Down(event(state.clone())));
            harness.process_pointer_event(PointerEvent::Up(event(state)));
        }
    })
}

fn point_at(words: &'static str) -> Step {
    Box::new(move |harness| {
        let mut found = None;
        harness.inspect_widgets(|widget| {
            if let Some(tipped) = widget.downcast::<diagrand_ui_kit::Tooltipped>()
                && tipped.inner().text().starts_with(words)
            {
                found = Some(widget.ctx().bounding_box().center());
            }
        });
        let at = found.unwrap_or_else(|| panic!("no control says {words:?}"));
        harness.mouse_move(at);
    })
}

/// The words of every choice of the pop-up list whose chosen choice says
/// `showing`.
fn pop_up_choices(harness: &mut Shown, showing: &str) -> Vec<String> {
    let mut found = Vec::new();
    harness.inspect_widgets(|widget| {
        if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>() {
            let words: Vec<String> = button
                .inner()
                .choices()
                .iter()
                .filter_map(|choice| choice.label().map(str::to_owned))
                .collect();
            let chosen = button
                .inner()
                .chosen()
                .and_then(|at| words.get(at).cloned());
            if chosen.as_deref() == Some(showing) {
                found = words;
            }
        }
    });
    found
}

/// What the Brand Style pop-up of the window in front shows: its
/// choices, the one in force, and what it says with none.
fn brand_style_shown(bench: &mut Bench) -> (Vec<String>, Option<usize>, String) {
    let front = bench.app.front;
    let found = Arc::new(std::sync::Mutex::new(None));
    let into = found.clone();
    driven(
        bench,
        front,
        vec![Box::new(move |harness| {
            harness.inspect_widgets(|widget| {
                if let Some(button) = widget.downcast::<diagrand_ui_kit::PopupButton>()
                    && button.inner().label() == Some("brand.style")
                {
                    let words = button
                        .inner()
                        .choices()
                        .iter()
                        .filter_map(|choice| choice.label().map(str::to_owned))
                        .collect();
                    *into.lock().unwrap() = Some((
                        words,
                        button.inner().chosen(),
                        button.inner().none().to_owned(),
                    ));
                }
            });
        })],
    );
    let shown = found.lock().unwrap().clone();
    shown.expect("no Brand Style pop-up")
}
