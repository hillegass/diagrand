//! A pop-up list: a button that shows which of several choices is in force,
//! and when pressed opens a list of them to choose another.
//!
//! Masonry's `Selector` does the same for a few words at a time. This one is
//! for an inspector, and does what the systems' own do (Cocoa's pop-up
//! button above all):
//!
//! - The list opens with the choice in force over the button, its words
//!   where the button's were, so the eye need not move; it is kept inside
//!   the window. With none in force it drops below.
//! - A click opens it and leaves it open, to click a row; or one press,
//!   dragged to a row and let go there, chooses it.
//! - A choice may have a small picture beside its words (an [`Glyph`]), and
//!   the list may have separators and rows that cannot be chosen now.
//! - With the list open the button has the keys: the arrows move through
//!   the rows, Return or Space chooses, Escape puts the list away, and
//!   letters typed find the first row whose words begin with them. With it
//!   shut, Return, Space or an arrow opens it.
//! - With no choice in force (what it is about has several), the button
//!   says so ("Mixed") and no row has the check mark.
//! - A list taller than the window is as tall as the window, and scrolls:
//!   by the wheel, and to keep the row the keys reach in view.
//!
//! The keys are only lent to the list: they go back to whatever had them
//! when it closes, as a menu of the menu bar's do.

use std::sync::Arc;

use masonry::accesskit::{Node, Role};
use masonry::core::keyboard::{Key, KeyState, NamedKey};
use masonry::core::{
    AccessCtx, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
    PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PointerScrollEvent, PointerUpdate,
    PropertiesMut, PropertiesRef, RegisterCtx, ScrollDelta, Subwindow, SubwindowType, TextEvent,
    Widget, WidgetId, WidgetMut, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, BezPath, Line, Point, Rect, Shape as _, Size, Stroke};
use masonry::layout::{AsUnit, LenReq, Length};
use masonry::parley::{FontContext, Layout, LayoutContext};

use crate::command::Words;
use crate::icon::{Glyph, paint_glyph};
use crate::menu_bar::{MenuColors, set_text};

/// How tall a row of the list is, and the button.
const ROW_HEIGHT: f64 = 24.0;
const SEPARATOR_HEIGHT: f64 = 9.0;
/// Room at the top and the foot of the list.
const LIST_PAD: f64 = 4.0;
/// Where a row's picture begins, across, and its words: room for the check
/// mark is to the left of both.
const PICTURE_AT: f64 = 24.0;
const PICTURE_SIDE: f64 = 16.0;
const WORDS_GAP: f64 = 6.0;
/// Room after the words of a row, and in the button for its arrows.
const SIDE_PAD: f64 = 12.0;
const ARROWS: f64 = 18.0;
/// Where the button's picture or words begin, from its left edge.
const BUTTON_PAD: f64 = 8.0;
/// How near the edges of the window the list may come.
const MARGIN: f64 = 4.0;
/// How far the pointer must move from where the list opened before letting
/// go over a row chooses it, so that a click opens the list and no more.
const STILL: f64 = 3.0;

/// One row of a pop-up list.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Item {
        label: Words,
        /// A small picture beside the words.
        picture: Option<Arc<Glyph>>,
        /// Whether it can be chosen now.
        enabled: bool,
    },
    Separator,
}

impl Choice {
    /// A row with words, which can be chosen.
    pub fn item(label: impl Into<Words>) -> Self {
        Self::Item {
            label: label.into(),
            picture: None,
            enabled: true,
        }
    }

    /// The same with a picture beside its words.
    pub fn with_picture(self, glyph: Arc<Glyph>) -> Self {
        match self {
            Self::Item { label, enabled, .. } => Self::Item {
                label,
                picture: Some(glyph),
                enabled,
            },
            separator => separator,
        }
    }

    /// The same, but not to be chosen now.
    pub fn disabled(self) -> Self {
        match self {
            Self::Item { label, picture, .. } => Self::Item {
                label,
                picture,
                enabled: false,
            },
            separator => separator,
        }
    }

    fn can_choose(&self) -> bool {
        matches!(self, Self::Item { enabled: true, .. })
    }

    /// Its words; none for a line between choices.
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Item { label, .. } => Some(label),
            Self::Separator => None,
        }
    }

    fn picture(&self) -> Option<&Arc<Glyph>> {
        match self {
            Self::Item { picture, .. } => picture.as_ref(),
            Self::Separator => None,
        }
    }
}

/// Reported when a row is chosen: its place among the choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupChosen(pub usize);

/// The row after or before one, among those that can be chosen, going round
/// at the ends.
fn step(choices: &[Choice], from: Option<usize>, forward: bool) -> Option<usize> {
    let count = choices.len();
    (1..=count)
        .map(|offset| match (from, forward) {
            (None, true) => offset - 1,
            (None, false) => count - offset,
            (Some(from), true) => (from + offset) % count,
            (Some(from), false) => (from + count - offset % count) % count,
        })
        .find(|index| choices[*index].can_choose())
}

/// The first row that can be chosen whose words begin with what was typed,
/// letters as letters whatever their case.
fn typed_to(choices: &[Choice], typed: &str) -> Option<usize> {
    let typed = typed.to_lowercase();
    choices.iter().position(|choice| {
        choice.can_choose()
            && choice
                .label()
                .is_some_and(|label| label.to_lowercase().starts_with(&typed))
    })
}

/// Where each row begins, down a list, and how tall the list is.
fn tops(choices: &[Choice]) -> (Vec<f64>, f64) {
    let mut top = LIST_PAD;
    let tops = choices
        .iter()
        .map(|choice| {
            let this = top;
            top += match choice {
                Choice::Item { .. } => ROW_HEIGHT,
                Choice::Separator => SEPARATOR_HEIGHT,
            };
            this
        })
        .collect();
    (tops, top + LIST_PAD)
}

/// The button of a pop-up list.
pub struct PopupButton {
    /// What it chooses, in a word: told to whoever cannot see it, and how
    /// a test finds it.
    label: Option<String>,
    choices: Vec<Choice>,
    /// The choice in force; none where what the button is about has more
    /// than one.
    chosen: Option<usize>,
    /// What the button says with no choice in force.
    none: String,
    colors: MenuColors,
    words: Vec<Option<Layout<BrushIndex>>>,
    none_words: Option<Layout<BrushIndex>>,
    stale: bool,
    size: Size,
    /// The row the keys or the pointer have reached, while the list is
    /// open.
    highlight: Option<usize>,
    open: bool,
    /// What had the keys before the list opened.
    lent_from: Option<WidgetId>,
    /// Letters typed to find a row, while the list is open.
    typed: String,
    /// The list's widget, while it is open.
    list: Option<WidgetId>,
}

impl PopupButton {
    pub fn new(choices: Vec<Choice>, chosen: Option<usize>) -> Self {
        Self {
            label: None,
            chosen: chosen.filter(|index| *index < choices.len()),
            choices,
            none: "Mixed".to_owned(),
            colors: MenuColors::LIGHT,
            words: Vec::new(),
            none_words: None,
            stale: true,
            size: Size::ZERO,
            highlight: None,
            open: false,
            lent_from: None,
            typed: String::new(),
            list: None,
        }
    }

    pub fn with_label(mut self, label: Option<String>) -> Self {
        self.label = label;
        self
    }

    /// What it chooses, if it was said.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    pub fn set_label(this: &mut WidgetMut<'_, Self>, label: Option<String>) {
        this.widget.label = label;
        this.ctx.request_accessibility_update();
    }

    /// Says something else with no choice in force.
    pub fn set_none(this: &mut WidgetMut<'_, Self>, none: String) {
        if this.widget.none != none {
            this.widget.none = none;
            this.widget.stale = true;
            this.ctx.request_layout();
            this.ctx.request_render();
        }
    }

    /// The same, in other colors.
    pub fn with_colors(mut self, colors: MenuColors) -> Self {
        self.colors = colors;
        self
    }

    /// The same, saying something else with no choice in force.
    pub fn with_none(mut self, none: impl Into<String>) -> Self {
        self.none = none.into();
        self
    }

    /// Shows other choices, or another in force. An open list is put
    /// away if its rows change.
    pub fn set(this: &mut WidgetMut<'_, Self>, choices: Vec<Choice>, chosen: Option<usize>) {
        if this.widget.choices != choices {
            if let Some(list) = this.ctx.get_attached_subwindow::<PopupList>() {
                this.ctx.remove_subwindow(list);
            }
            this.widget.open = false;
            this.widget.choices = choices;
            this.widget.stale = true;
            this.ctx.request_layout();
        }
        this.widget.chosen = chosen.filter(|index| *index < this.widget.choices.len());
        this.ctx.request_render();
    }

    /// The choices it offers.
    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// What it says with no choice in force.
    pub fn none(&self) -> &str {
        &self.none
    }

    /// The choice in force, for tests.
    pub fn chosen(&self) -> Option<usize> {
        self.chosen
    }

    /// Whether the list is open, for tests.
    pub fn is_open(&self) -> bool {
        self.open
    }

    fn set_words(&mut self, contexts: (&mut FontContext, &mut LayoutContext<BrushIndex>)) {
        if !self.stale {
            return;
        }
        let (font_ctx, layout_ctx) = contexts;
        self.words = self
            .choices
            .iter()
            .map(|choice| {
                choice
                    .label()
                    .map(|label| set_text((&mut *font_ctx, &mut *layout_ctx), label))
            })
            .collect();
        self.none_words = Some(set_text((&mut *font_ctx, &mut *layout_ctx), &self.none));
        self.stale = false;
    }

    /// How wide the button is: as its widest choice, with room for a
    /// picture if any has one, and for its arrows.
    fn natural_width(&self) -> f64 {
        let pictures = self.choices.iter().any(|choice| choice.picture().is_some());
        let widest = self
            .words
            .iter()
            .flatten()
            .chain(self.none_words.iter())
            .map(|words| f64::from(words.width()))
            .fold(0.0, f64::max);
        let picture = if pictures {
            PICTURE_SIDE + WORDS_GAP
        } else {
            0.0
        };
        (BUTTON_PAD + picture + widest + ARROWS + BUTTON_PAD).ceil()
    }

    fn show(&mut self, ctx: &mut EventCtx<'_>, pressed_at: Option<Point>) {
        if self.open {
            return;
        }
        self.lent_from = ctx.focus_target_id().filter(|id| *id != ctx.widget_id());
        self.highlight = self.chosen.or_else(|| step(&self.choices, None, true));
        self.typed.clear();
        let button = Rect::from_points(
            ctx.to_window(Point::ORIGIN),
            ctx.to_window(Point::new(self.size.width, self.size.height)),
        );
        let list = PopupList::new(
            self.lent_from,
            ctx.widget_id(),
            self.choices.clone(),
            self.chosen,
            self.highlight,
            button,
            pressed_at,
            self.colors,
        );
        let first = list.wanted(None);
        let list = NewWidget::new(list);
        self.list = Some(list.id());
        ctx.create_attached_subwindow(SubwindowType::Other, list, first);
        ctx.request_focus();
        self.open = true;
        ctx.request_render();
    }

    fn close(&mut self, ctx: &mut EventCtx<'_>, chosen: Option<usize>) {
        if let Some(list) = ctx.get_attached_subwindow::<PopupList>() {
            ctx.remove_subwindow(list);
        }
        self.open = false;
        self.highlight = None;
        if let Some(lent) = self.lent_from.take() {
            ctx.set_focus(lent);
        }
        if let Some(index) = chosen {
            self.chosen = Some(index);
            ctx.submit_action::<PopupChosen>(PopupChosen(index));
        }
        ctx.request_render();
    }

    /// Tells the open list which row to show as reached.
    fn pass_highlight(&self, ctx: &mut EventCtx<'_>) {
        let highlight = self.highlight;
        if let Some(list) = self.list
            && ctx.get_attached_subwindow::<PopupList>().is_some()
        {
            ctx.mutate_later(list, move |mut list| {
                let mut list = list.downcast::<PopupList>();
                list.widget.highlight = highlight;
                list.widget.reveal(highlight);
                list.ctx.request_render();
            });
        }
    }
}

impl Widget for PopupButton {
    type Action = PopupChosen;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if let PointerEvent::Down(PointerButtonEvent {
            button: None | Some(PointerButton::Primary),
            state,
            ..
        }) = event
        {
            if self.open {
                self.close(ctx, None);
            } else {
                let at = ctx.to_window(ctx.local_position(state.position));
                self.show(ctx, Some(at));
            }
            ctx.set_handled();
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let TextEvent::Keyboard(key) = event else {
            return;
        };
        if key.state != KeyState::Down {
            return;
        }
        if !self.open {
            if matches!(
                key.key,
                Key::Named(NamedKey::Enter | NamedKey::ArrowDown | NamedKey::ArrowUp)
            ) || key.key == Key::Character(" ".into())
            {
                self.show(ctx, None);
                ctx.set_handled();
            }
            return;
        }
        match &key.key {
            Key::Named(NamedKey::ArrowDown) => {
                self.highlight = step(&self.choices, self.highlight, true);
                self.typed.clear();
                self.pass_highlight(ctx);
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.highlight = step(&self.choices, self.highlight, false);
                self.typed.clear();
                self.pass_highlight(ctx);
            }
            Key::Named(NamedKey::Enter) => {
                let chosen = self.highlight;
                self.close(ctx, chosen);
            }
            Key::Character(space) if space == " " && self.typed.is_empty() => {
                let chosen = self.highlight;
                self.close(ctx, chosen);
            }
            Key::Named(NamedKey::Escape | NamedKey::Tab) => self.close(ctx, None),
            Key::Character(letters) if !key.modifiers.ctrl() && !key.modifiers.meta() => {
                self.typed.push_str(letters);
                if let Some(found) = typed_to(&self.choices, &self.typed) {
                    self.highlight = Some(found);
                    self.pass_highlight(ctx);
                }
            }
            // With the list open, other keys do nothing, and go no further.
            _ => {}
        }
        ctx.set_handled();
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        self.set_words(ctx.text_contexts());
        match axis {
            Axis::Horizontal => self.natural_width().px(),
            Axis::Vertical => ROW_HEIGHT.px(),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.set_words(ctx.text_contexts());
        self.size = size;
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let whole = self.size.to_rect().inset(-0.5);
        let rounded = whole.to_rounded_rect(4.0);
        let behind = if self.open || ctx.is_active() {
            self.colors.bar
        } else {
            self.colors.menu
        };
        painter.fill(rounded, behind).draw();
        let edge = if ctx.is_focus_target() {
            self.colors.highlight
        } else {
            self.colors.edge
        };
        painter.stroke(rounded, &Stroke::new(1.0), edge).draw();
        // The choice in force, its picture and its words; or with none, what
        // the button says then, dimmed.
        let mut left = BUTTON_PAD;
        let (words, color) = match self.chosen {
            Some(index) => (
                self.words.get(index).and_then(Option::as_ref),
                self.colors.text,
            ),
            None => (self.none_words.as_ref(), self.colors.dim),
        };
        if let Some(picture) = self.chosen.and_then(|index| self.choices[index].picture()) {
            let top = (self.size.height - PICTURE_SIDE) / 2.0;
            paint_glyph(
                painter,
                picture,
                Rect::new(left, top, left + PICTURE_SIDE, top + PICTURE_SIDE),
                color,
            );
        }
        if self.choices.iter().any(|choice| choice.picture().is_some()) {
            left += PICTURE_SIDE + WORDS_GAP;
        }
        if let Some(words) = words {
            let down = (self.size.height - f64::from(words.height())) / 2.0;
            render_text(
                painter,
                Affine::translate((left, down)),
                words,
                &[color.into()],
                true,
            );
        }
        // Two small arrows, up and down, at the right: a list to choose from.
        let x = self.size.width - BUTTON_PAD - 4.0;
        let middle = self.size.height / 2.0;
        let mut arrows = BezPath::new();
        arrows.move_to((x - 3.5, middle - 2.0));
        arrows.line_to((x, middle - 5.5));
        arrows.line_to((x + 3.5, middle - 2.0));
        arrows.move_to((x - 3.5, middle + 2.0));
        arrows.line_to((x, middle + 5.5));
        arrows.line_to((x + 3.5, middle + 2.0));
        painter
            .stroke(&arrows, &Stroke::new(1.3), self.colors.dim)
            .draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::ComboBox
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        let shown = match self.chosen {
            Some(index) => self.choices[index].label().unwrap_or_default().to_owned(),
            None => self.none.clone(),
        };
        node.set_value(shown);
        if let Some(label) = &self.label {
            node.set_label(label.clone());
        }
        if self.open {
            node.set_expanded(true);
        } else {
            node.set_expanded(false);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// The open list of a pop-up button: a subwindow over the rest.
pub struct PopupList {
    /// What had the keys before the list opened, to have them back.
    lent_from: Option<WidgetId>,
    button: WidgetId,
    choices: Vec<Choice>,
    chosen: Option<usize>,
    highlight: Option<usize>,
    /// The button, in the window's coordinates.
    anchor: Rect,
    /// Where the press that opened the list was, in the window; and
    /// whether the pointer has since moved far enough from it that letting
    /// go chooses.
    pressed_at: Option<Point>,
    moved: bool,
    words: Vec<Option<Layout<BrushIndex>>>,
    tops: Vec<f64>,
    natural: Size,
    size: Size,
    /// The window's size, once it is known, and where the list was last
    /// put, in the window.
    window: Size,
    put: Option<Point>,
    /// How far down its rows the list is scrolled, when it is taller than
    /// the window.
    scroll: f64,
    colors: MenuColors,
}

impl PopupList {
    #[allow(
        clippy::too_many_arguments,
        reason = "each says where the list is or what it shows"
    )]
    fn new(
        lent_from: Option<WidgetId>,
        button: WidgetId,
        choices: Vec<Choice>,
        chosen: Option<usize>,
        highlight: Option<usize>,
        anchor: Rect,
        pressed_at: Option<Point>,
        colors: MenuColors,
    ) -> Self {
        let (tops, height) = tops(&choices);
        Self {
            lent_from,
            button,
            choices,
            chosen,
            highlight,
            anchor,
            pressed_at,
            moved: pressed_at.is_none(),
            words: Vec::new(),
            tops,
            natural: Size::new(anchor.width(), height),
            size: Size::ZERO,
            window: Size::ZERO,
            put: None,
            scroll: 0.0,
            colors,
        }
    }

    /// Where the list's top left corner is to be, in the window: with the
    /// choice in force over the button, its words where the button's are,
    /// or with none below the button; and inside the window, when its size
    /// is known.
    fn wanted(&self, window: Option<Size>) -> Point {
        // The button's picture or words begin BUTTON_PAD in, a row's
        // PICTURE_AT in: the list is moved left by the difference.
        let x = self.anchor.x0 + BUTTON_PAD - PICTURE_AT;
        let y = match self.chosen {
            Some(index) => {
                self.anchor.y0 - self.tops[index] + (self.anchor.height() - ROW_HEIGHT) / 2.0
            }
            None => self.anchor.y1,
        };
        let mut at = Point::new(x, y);
        if let Some(window) = window.filter(|window| window.width > 0.0 && window.height > 0.0) {
            let size = Size::new(self.natural.width, self.shown_height(window));
            at.x = at.x.min(window.width - size.width - MARGIN).max(MARGIN);
            at.y = at.y.min(window.height - size.height - MARGIN).max(MARGIN);
        }
        Point::new(at.x.round(), at.y.round())
    }

    fn set_words(&mut self, contexts: (&mut FontContext, &mut LayoutContext<BrushIndex>)) {
        if self.words.len() == self.choices.len() {
            return;
        }
        let (font_ctx, layout_ctx) = contexts;
        self.words = self
            .choices
            .iter()
            .map(|choice| {
                choice
                    .label()
                    .map(|label| set_text((&mut *font_ctx, &mut *layout_ctx), label))
            })
            .collect();
        let pictures = self.choices.iter().any(|choice| choice.picture().is_some());
        let widest = self
            .words
            .iter()
            .flatten()
            .map(|words| f64::from(words.width()))
            .fold(0.0, f64::max);
        let picture = if pictures {
            PICTURE_SIDE + WORDS_GAP
        } else {
            0.0
        };
        let width = (PICTURE_AT + picture + widest + SIDE_PAD + ARROWS)
            .max(self.anchor.width() + PICTURE_AT - BUTTON_PAD);
        self.natural.width = width.ceil();
    }

    /// The row at a place in the list, if it can be chosen.
    fn row_at(&self, at: Point) -> Option<usize> {
        if !(0.0..self.size.width).contains(&at.x) || !(0.0..self.size.height).contains(&at.y) {
            return None;
        }
        let at = Point::new(at.x, at.y + self.scroll);
        self.tops.iter().enumerate().position(|(index, &top)| {
            let height = match self.choices[index] {
                Choice::Item { .. } => ROW_HEIGHT,
                Choice::Separator => SEPARATOR_HEIGHT,
            };
            (top..top + height).contains(&at.y) && self.choices[index].can_choose()
        })
    }

    /// How tall the list is shown: all of it, or as much as the window
    /// holds.
    fn shown_height(&self, window: Size) -> f64 {
        if window.height > 0.0 {
            self.natural
                .height
                .min(window.height - 2.0 * MARGIN)
                .max(ROW_HEIGHT)
        } else {
            self.natural.height
        }
    }

    /// The furthest the list can be scrolled.
    fn most_scroll(&self) -> f64 {
        (self.natural.height - self.size.height).max(0.0)
    }

    /// Scrolls so that a row is in view.
    fn reveal(&mut self, row: Option<usize>) {
        let Some(row) = row else {
            return;
        };
        let top = self.tops[row];
        if top < self.scroll + LIST_PAD {
            self.scroll = (top - LIST_PAD).max(0.0);
        } else if top + ROW_HEIGHT > self.scroll + self.size.height - LIST_PAD {
            self.scroll = top + ROW_HEIGHT + LIST_PAD - self.size.height;
        }
        self.scroll = self.scroll.clamp(0.0, self.most_scroll());
    }

    fn set_highlight(&mut self, ctx: &mut EventCtx<'_>, highlight: Option<usize>) {
        if self.highlight == highlight {
            return;
        }
        self.highlight = highlight;
        ctx.request_render();
        ctx.mutate_later(self.button, move |mut button| {
            button.downcast::<PopupButton>().widget.highlight = highlight;
        });
    }

    /// Puts the list away, and has the button report the row chosen, if
    /// one was.
    fn finish(&mut self, ctx: &mut EventCtx<'_>, chosen: Option<usize>) {
        let Some(this) = ctx.subwindow_id() else {
            return;
        };
        ctx.remove_subwindow(this);
        // The keys go back to what lent them.
        if let Some(lent) = self.lent_from {
            ctx.set_focus(lent);
        }
        ctx.mutate_later(self.button, move |mut button| {
            let mut button = button.downcast::<PopupButton>();
            button.widget.open = false;
            button.widget.highlight = None;
            button.widget.lent_from = None;
            if let Some(index) = chosen {
                button.widget.chosen = Some(index);
                button.ctx.submit_action::<PopupChosen>(PopupChosen(index));
            }
            button.ctx.request_render();
        });
    }
}

impl Widget for PopupList {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Move(PointerUpdate { current, .. }) => {
                let window = ctx.to_window(ctx.local_position(current.position));
                if let Some(pressed) = self.pressed_at
                    && (window - pressed).hypot() > STILL
                {
                    self.moved = true;
                }
                let over = self.row_at(ctx.local_position(current.position));
                self.set_highlight(ctx, over);
            }
            PointerEvent::Leave(..) => self.set_highlight(ctx, None),
            PointerEvent::Scroll(PointerScrollEvent { delta, .. }) => {
                let down = match *delta {
                    ScrollDelta::PixelDelta(pixels) => pixels.y,
                    ScrollDelta::LineDelta(_, y) => f64::from(y) * ROW_HEIGHT,
                    ScrollDelta::PageDelta(_, y) => f64::from(y) * self.size.height,
                };
                self.scroll = (self.scroll - down).clamp(0.0, self.most_scroll());
                ctx.request_render();
                ctx.set_handled();
            }
            PointerEvent::Down(..) => {
                // A second press, in the list: its letting go chooses.
                self.moved = true;
                ctx.set_handled();
            }
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                state,
                ..
            }) => {
                // The letting go of the click that opened the list leaves
                // it open.
                if self.moved
                    && let Some(row) = self.row_at(ctx.local_position(state.position))
                {
                    self.finish(ctx, Some(row));
                }
                self.moved = true;
                ctx.set_handled();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        self.set_words(ctx.text_contexts());
        // A subwindow is measured in the window, so this is the window's
        // size, which says where the list may go.
        if let Some(length) = ctx.context_size().length(axis) {
            match axis {
                Axis::Horizontal => self.window.width = length.get(),
                Axis::Vertical => self.window.height = length.get(),
            }
        }
        match axis {
            Axis::Horizontal => self.natural.width.px(),
            Axis::Vertical => self.shown_height(self.window).px(),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.set_words(ctx.text_contexts());
        let first = self.size == Size::ZERO;
        self.size = size;
        // Opened, the row in force is in view.
        if first {
            self.reveal(self.chosen.or(self.highlight));
        }
        // Now that its size and the window's are known, where it goes.
        if self.window.width > 0.0 && self.window.height > 0.0 {
            let wanted = self.wanted(Some(self.window));
            if self.put != Some(wanted) {
                self.put = Some(wanted);
                ctx.mutate_self_later(move |mut this| {
                    if let Some(id) = this.ctx.subwindow_id() {
                        this.ctx.reposition_subwindow(id, wanted);
                    }
                });
            }
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let whole = self.size.to_rect();
        painter.fill_rect(whole, self.colors.menu);
        painter
            .stroke(whole.inset(-0.5), &Stroke::new(1.0), self.colors.edge)
            .draw();
        let pictures = self.choices.iter().any(|choice| choice.picture().is_some());
        painter.push_fill_clip_transformed(whole.to_path(0.1), Affine::IDENTITY);
        for (index, choice) in self.choices.iter().enumerate() {
            let top = self.tops[index] - self.scroll;
            if top + ROW_HEIGHT < 0.0 || top > self.size.height {
                continue;
            }
            let Choice::Item {
                enabled, picture, ..
            } = choice
            else {
                let middle = top + SEPARATOR_HEIGHT / 2.0;
                painter
                    .stroke(
                        Line::new((0.0, middle), (self.size.width, middle)),
                        &Stroke::new(1.0),
                        self.colors.edge,
                    )
                    .draw();
                continue;
            };
            let lit = self.highlight == Some(index) && *enabled;
            if lit {
                painter.fill_rect(
                    Rect::new(1.0, top, self.size.width - 1.0, top + ROW_HEIGHT),
                    self.colors.highlight,
                );
            }
            let color = match (lit, *enabled) {
                (true, _) => self.colors.highlighted_text,
                (false, true) => self.colors.text,
                (false, false) => self.colors.dim,
            };
            if self.chosen == Some(index) {
                let mut mark = BezPath::new();
                mark.move_to((8.0, top + 12.5));
                mark.line_to((11.5, top + 16.0));
                mark.line_to((17.0, top + 8.0));
                painter.stroke(&mark, &Stroke::new(1.6), color).draw();
            }
            let mut left = PICTURE_AT;
            if let Some(picture) = picture {
                let down = top + (ROW_HEIGHT - PICTURE_SIDE) / 2.0;
                paint_glyph(
                    painter,
                    picture,
                    Rect::new(left, down, left + PICTURE_SIDE, down + PICTURE_SIDE),
                    color,
                );
            }
            if pictures {
                left += PICTURE_SIDE + WORDS_GAP;
            }
            if let Some(words) = self.words.get(index).and_then(Option::as_ref) {
                let down = top + (ROW_HEIGHT - f64::from(words.height())) / 2.0;
                render_text(
                    painter,
                    Affine::translate((left, down)),
                    words,
                    &[color.into()],
                    true,
                );
            }
        }
        painter.pop_clip();
        // A list that scrolls shows how far it is down its rows.
        if self.most_scroll() > 0.0 {
            let share = self.size.height / self.natural.height;
            let length = (self.size.height * share).max(16.0);
            let down = (self.size.height - length) * self.scroll / self.most_scroll();
            let bar = Rect::new(
                self.size.width - 5.0,
                down + 2.0,
                self.size.width - 2.0,
                down + length - 2.0,
            );
            painter
                .fill(bar.to_rounded_rect(1.5), self.colors.dim)
                .draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::ListBox
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn as_subwindow(&mut self) -> Option<&mut dyn Subwindow> {
        Some(self)
    }
}

impl Subwindow for PopupList {
    fn capture_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let dismiss = match event {
            // A press outside the list puts it away. One on the button is
            // the button's to answer, which puts it away too.
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                let at = ctx.local_position(state.position);
                !self.size.to_rect().contains(at) && !self.anchor.contains(ctx.to_window(at))
            }
            PointerEvent::Cancel(..) => true,
            _ => false,
        };
        if dismiss {
            self.finish(ctx, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use masonry::core::keyboard::KeyboardEvent;
    use masonry::core::{DefaultProperties, PropertySet, WidgetTag};
    use masonry::widgets::Flex;
    use masonry_testing::{TestHarness, TestHarnessParams};

    use super::*;

    fn arrow() -> Arc<Glyph> {
        Arc::new(Glyph::new(24.0).stroke("M4 12 H18 M13 7 L19 12 L13 17"))
    }

    fn choices() -> Vec<Choice> {
        vec![
            Choice::item("None"),
            Choice::Separator,
            Choice::item("Arrow").with_picture(arrow()),
            Choice::item("Bar").disabled(),
            Choice::item("Ball"),
            Choice::item("Diamond"),
        ]
    }

    /// A button in the middle of a window, with what it says it chose.
    fn harness(chosen: Option<usize>) -> (TestHarness<Flex>, WidgetTag<PopupButton>) {
        let tag = WidgetTag::<PopupButton>::named("popup");
        let root = Flex::column()
            .with_fixed_spacer(150.px())
            .with_fixed(PopupButton::new(choices(), chosen).prepare().with_tag(tag));
        let harness = TestHarness::create_with(
            DefaultProperties::default(),
            root.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((400, 400)),
        );
        (harness, tag)
    }

    fn chosen(harness: &mut TestHarness<Flex>) -> Vec<usize> {
        let mut all = Vec::new();
        while let Some((action, _)) = harness.pop_action::<PopupChosen>() {
            all.push(action.0);
        }
        all
    }

    fn middle(harness: &TestHarness<Flex>, tag: WidgetTag<PopupButton>) -> Point {
        harness.get_widget(tag).ctx().bounding_box().center()
    }

    /// Where a row of the open list is, in the window.
    fn row(harness: &mut TestHarness<Flex>, row: usize) -> Point {
        let tag = WidgetTag::<PopupButton>::named("popup");
        let id = harness
            .get_widget(tag)
            .inner()
            .list
            .expect("the list is open");
        let list = harness.get_widget_with_id(id).ctx().bounding_box();
        let (tops, _) = tops(&choices());
        Point::new(list.x0 + 40.0, list.y0 + tops[row] + ROW_HEIGHT / 2.0)
    }

    fn key(harness: &mut TestHarness<Flex>, key: Key) {
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key,
            ..KeyboardEvent::default()
        }));
    }

    fn is_open(harness: &TestHarness<Flex>, tag: WidgetTag<PopupButton>) -> bool {
        harness.get_widget(tag).inner().is_open()
    }

    #[test]
    fn a_click_opens_the_list_and_a_click_on_a_row_chooses_it() {
        let (mut harness, tag) = harness(Some(2));
        let button = middle(&harness, tag);
        harness.mouse_move(button);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert!(is_open(&harness, tag), "a click leaves it open");
        assert_eq!(chosen(&mut harness), []);
        // The choice in force is over the button.
        let arrow = row(&mut harness, 2);
        assert!(
            (arrow.y - button.y).abs() < 2.0,
            "{arrow:?} against {button:?}"
        );
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            let _ = harness
                .render()
                .save(std::path::Path::new(&directory).join("popup-open.png"));
        }
        let ball = row(&mut harness, 4);
        harness.mouse_move(ball);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert_eq!(chosen(&mut harness), [4]);
        assert!(!is_open(&harness, tag));
        assert_eq!(harness.get_widget(tag).inner().chosen(), Some(4));
    }

    #[test]
    fn one_press_dragged_to_a_row_and_let_go_chooses_it() {
        let (mut harness, tag) = harness(Some(0));
        harness.mouse_move(middle(&harness, tag));
        harness.mouse_button_press(None);
        let diamond = row(&mut harness, 5);
        harness.mouse_move(diamond);
        harness.mouse_button_release(None);
        assert_eq!(chosen(&mut harness), [5]);
        assert!(!is_open(&harness, tag));
    }

    #[test]
    fn a_list_taller_than_the_window_scrolls_to_the_row_reached() {
        let tag = WidgetTag::<PopupButton>::named("popup");
        let many: Vec<Choice> = (0..40).map(|n| Choice::item(format!("Row {n}"))).collect();
        let root = Flex::column()
            .with_fixed_spacer(20.px())
            .with_fixed(PopupButton::new(many, Some(0)).prepare().with_tag(tag));
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            root.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((300, 300)),
        );
        harness.focus_on(tag);
        key(&mut harness, Key::Named(NamedKey::Enter));
        let id = harness.get_widget(tag).inner().list.expect("open");
        let list = harness.get_widget_with_id(id);
        // As tall as the window holds, not as its forty rows would be.
        assert!(list.ctx().bounding_box().height() <= 300.0);
        let scroll = |harness: &TestHarness<Flex>| {
            harness
                .get_widget_with_id(id)
                .downcast::<PopupList>()
                .unwrap()
                .inner()
                .scroll
        };
        assert_eq!(scroll(&harness), 0.0);
        // Up from the first goes round to the last, which is scrolled to.
        key(&mut harness, Key::Named(NamedKey::ArrowUp));
        assert!(scroll(&harness) > 0.0);
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            let _ = harness
                .render()
                .save(std::path::Path::new(&directory).join("popup-scrolled.png"));
        }
        key(&mut harness, Key::Named(NamedKey::Enter));
        assert_eq!(chosen(&mut harness), [39]);
    }

    #[test]
    fn the_keys_move_through_the_list_and_choose() {
        let (mut harness, tag) = harness(None);
        harness.focus_on(tag);
        // With none in force, the list drops below, at the first row.
        key(&mut harness, Key::Named(NamedKey::ArrowDown));
        assert!(is_open(&harness, tag));
        let below = row(&mut harness, 0);
        assert!(below.y > middle(&harness, tag).y);
        // Down past the separator to "Arrow", then past "Bar", which cannot
        // be chosen, to "Ball".
        key(&mut harness, Key::Named(NamedKey::ArrowDown));
        key(&mut harness, Key::Named(NamedKey::ArrowDown));
        key(&mut harness, Key::Named(NamedKey::Enter));
        assert_eq!(chosen(&mut harness), [4]);
        // Letters find a row; Escape chooses nothing.
        key(&mut harness, Key::Named(NamedKey::Enter));
        key(&mut harness, Key::Character("d".into()));
        key(&mut harness, Key::Named(NamedKey::Escape));
        assert_eq!(chosen(&mut harness), []);
        assert!(!is_open(&harness, tag));
        key(&mut harness, Key::Character(" ".into()));
        key(&mut harness, Key::Character("d".into()));
        key(&mut harness, Key::Named(NamedKey::Enter));
        assert_eq!(chosen(&mut harness), [5]);
        // The keys are the button's again.
        assert_eq!(
            harness.focused_widget_id(),
            Some(harness.get_widget(tag).id())
        );
    }
}
