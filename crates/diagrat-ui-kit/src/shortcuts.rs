//! Keyboard shortcuts for a whole window.
//!
//! The toolkit sends a key to the widget that has the focus and then to each
//! widget around it in turn, ending at the root; with nothing focused it
//! goes to the root alone. So a widget placed at the root sees every key
//! that nothing inside wanted, which is exactly when a shortcut should run:
//! a text field that is being typed into takes its keys first.

use std::marker::PhantomData;

use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};
use xilem::masonry::accesskit::{Node, Role};
use xilem::masonry::core::keyboard::{Key, Modifiers, NamedKey};
use xilem::masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesMut,
    PropertiesRef, RegisterCtx, TextEvent, Widget, WidgetMut, WidgetPod,
};
use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::{Axis, Point, Size};
use xilem::masonry::layout::{LenReq, Length};
use xilem::{Pod, ViewCtx, WidgetView};

use crate::command::{Binding, Held, KeyName, Platform, Shortcut};

/// Reported when a key ran a command, or a menu did: the number of the
/// command in the list the widget was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen(pub usize);

/// What the widget at the root of a window reports: a command run by a key,
/// or the window coming to the front or leaving it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootEvent {
    Chosen(usize),
    Focused(bool),
}

/// The key of a key press, if it is one a shortcut can name.
pub(crate) fn key_name(key: &Key) -> Option<KeyName> {
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some(KeyName::ArrowLeft),
        Key::Named(NamedKey::ArrowRight) => Some(KeyName::ArrowRight),
        Key::Named(NamedKey::ArrowUp) => Some(KeyName::ArrowUp),
        Key::Named(NamedKey::ArrowDown) => Some(KeyName::ArrowDown),
        Key::Character(typed) => {
            let mut characters = typed.chars();
            let first = characters.next()?;
            if characters.next().is_some() {
                return None;
            }
            Some(KeyName::Character(
                first.to_lowercase().next().unwrap_or(first),
            ))
        }
        _ => None,
    }
}

/// The modifiers of a key press, as shortcuts think of them.
pub(crate) fn held(modifiers: Modifiers, platform: Platform) -> Held {
    let (primary, secondary) = match platform {
        Platform::Mac => (modifiers.meta(), modifiers.ctrl()),
        Platform::Other => (modifiers.ctrl(), modifiers.meta()),
    };
    Held {
        primary,
        shift: modifiers.shift(),
        other: secondary || modifiers.alt(),
    }
}

/// A widget that holds the whole of a window's contents and runs a command
/// when a key nothing inside wanted is one of its shortcuts.
pub struct ShortcutsWidget {
    child: WidgetPod<dyn Widget>,
    /// Each shortcut and whether its command can be run now.
    table: Vec<(Shortcut, bool)>,
    platform: Platform,
}

impl ShortcutsWidget {
    pub fn new(child: NewWidget<impl Widget + ?Sized>, table: Vec<(Shortcut, bool)>) -> Self {
        Self {
            child: child.erased().to_pod(),
            table,
            platform: Platform::here(),
        }
    }

    /// Reads modifiers the way another kind of system does. For tests.
    pub fn on_platform(mut self, platform: Platform) -> Self {
        self.platform = platform;
        self
    }

    pub fn set_table(this: &mut WidgetMut<'_, Self>, table: Vec<(Shortcut, bool)>) {
        this.widget.table = table;
    }

    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for ShortcutsWidget {
    type Action = RootEvent;

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let key = match event {
            TextEvent::Keyboard(key) => key,
            TextEvent::WindowFocusChange(focused) => {
                // Like a key, this reaches the root whatever has the focus.
                ctx.submit_action::<RootEvent>(RootEvent::Focused(*focused));
                return;
            }
            _ => return,
        };
        if !key.state.is_down() || key.is_composing {
            return;
        }
        let Some(name) = key_name(&key.key) else {
            return;
        };
        let held = held(key.modifiers, self.platform);
        let found = self
            .table
            .iter()
            .position(|(shortcut, _)| shortcut.matches(name, held));
        if let Some(index) = found {
            // The key is spent even if the command cannot be run now, so
            // that it does not turn into something else.
            if self.table[index].1 {
                ctx.submit_action::<RootEvent>(RootEvent::Chosen(index));
            }
            ctx.set_handled();
        }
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
    F: Fn(&mut State, C) + Send + Sync + 'static,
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
type OnFocus<State> = Box<dyn Fn(&mut State, bool) + Send + Sync>;

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Shortcuts<State, Action, C, V, F> {
    child: V,
    bindings: Vec<Binding<C>>,
    on_command: F,
    on_focus: Option<OnFocus<State>>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, Action, C, V, F> Shortcuts<State, Action, C, V, F> {
    /// Has `on_focus` told when the window comes to the front (`true`) or
    /// leaves it. An application with several windows uses this to know
    /// which of them a menu outside any window speaks for.
    pub fn on_focus(mut self, on_focus: impl Fn(&mut State, bool) + Send + Sync + 'static) -> Self {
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
    F: Fn(&mut State, C) + Send + Sync + 'static,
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
                    if let Some(binding) = self.bindings.get(*index) {
                        (self.on_command)(state, binding.command.clone());
                    }
                    MessageResult::RequestRebuild
                }
                Some(RootEvent::Focused(focused)) => {
                    if let Some(on_focus) = &self.on_focus {
                        on_focus(state, *focused);
                    }
                    MessageResult::RequestRebuild
                }
                None => MessageResult::Stale,
            },
            Some(_) => MessageResult::Stale,
        }
    }
}

#[cfg(test)]
mod tests {
    use masonry_testing::{TestHarness, TestHarnessParams};
    use xilem::masonry::core::keyboard::{KeyState, KeyboardEvent};
    use xilem::masonry::core::{DefaultProperties, PropertySet, WidgetTag};
    use xilem::masonry::widgets::Label;

    use super::*;

    fn press(key: Key, modifiers: Modifiers) -> TextEvent {
        TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key,
            modifiers,
            ..KeyboardEvent::default()
        })
    }

    #[test]
    fn a_key_with_nothing_focused_runs_its_command() {
        let table = vec![
            (Shortcut::primary('o'), true),
            (Shortcut::primary('e').with_shift(), false),
            (Shortcut::plain(KeyName::ArrowLeft), true),
        ];
        let widget = ShortcutsWidget::new(Label::new("contents").prepare(), table)
            .on_platform(Platform::Other);
        let tag = WidgetTag::named("shortcuts");
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget
                .prepare()
                .with_props(PropertySet::default())
                .with_tag(tag),
            TestHarnessParams::default().with_size((200, 100)),
        );
        harness.set_focus_fallback(tag);
        let chosen = |harness: &mut TestHarness<ShortcutsWidget>| {
            let mut all = Vec::new();
            while let Some((action, _)) = harness.pop_action::<RootEvent>() {
                all.push(action);
            }
            all
        };

        harness.process_text_event(press(Key::Character("o".into()), Modifiers::CONTROL));
        assert_eq!(chosen(&mut harness), [RootEvent::Chosen(0)]);
        // The letter alone is not the shortcut, nor is it with Command here.
        harness.process_text_event(press(Key::Character("o".into()), Modifiers::default()));
        harness.process_text_event(press(Key::Character("o".into()), Modifiers::META));
        assert_eq!(chosen(&mut harness), []);
        // With Shift the letter arrives in upper case.
        harness.process_text_event(press(
            Key::Character("E".into()),
            Modifiers::CONTROL | Modifiers::SHIFT,
        ));
        assert_eq!(chosen(&mut harness), [], "the command is switched off");
        harness.process_text_event(press(Key::Named(NamedKey::ArrowLeft), Modifiers::default()));
        assert_eq!(chosen(&mut harness), [RootEvent::Chosen(2)]);
        // The window coming to the front is reported too.
        harness.process_text_event(TextEvent::WindowFocusChange(true));
        assert_eq!(chosen(&mut harness), [RootEvent::Focused(true)]);
    }

    #[test]
    fn modifiers_are_read_the_way_of_the_system() {
        let mac = held(Modifiers::META | Modifiers::SHIFT, Platform::Mac);
        assert!(mac.primary && mac.shift && !mac.other);
        assert!(held(Modifiers::CONTROL, Platform::Mac).other);
        assert!(held(Modifiers::CONTROL, Platform::Other).primary);
        assert!(held(Modifiers::ALT, Platform::Other).other);
        assert_eq!(
            key_name(&Key::Character("O".into())),
            Some(KeyName::Character('o'))
        );
        assert_eq!(key_name(&Key::Character("ab".into())), None);
        assert_eq!(key_name(&Key::Named(NamedKey::Enter)), None);
    }
}
