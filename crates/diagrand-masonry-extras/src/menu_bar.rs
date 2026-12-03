//! A menu bar drawn in the window, and the menus that drop from it.
//!
//! The bar is a row of titles. Pressing one opens its menu in the toolkit's
//! layer above the window's contents; while a menu is open, moving over
//! another title opens that one instead. A command is run by releasing the
//! pointer over it, so both a click on the title and then a click on the
//! command, and one press dragged from the title to the command, work.
//!
//! With a menu open the bar has the focus: the arrow keys move between
//! menus and commands, Return runs the command and Escape closes the menu.

use masonry::accesskit::{Node, Role};
use masonry::core::keyboard::{Key, NamedKey};
use masonry::core::{
    AccessCtx, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
    PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PointerUpdate, PropertiesMut,
    PropertiesRef, RegisterCtx, Subwindow, SubwindowType, TextEvent, Widget, WidgetId, WidgetMut,
    render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, BezPath, Line, Point, Rect, Size, Stroke};
use masonry::layout::{AsUnit, LenReq, Length};
use masonry::parley::{
    FontContext, GenericFamily, Layout, LayoutContext, LineHeight, StyleProperty,
};
use masonry::peniko::Color;
use masonry::theme;

use crate::command::{Platform, Row, RowMenu};
use crate::shortcuts::Chosen;

/// The height of the bar.
pub const BAR_HEIGHT: f64 = 26.0;
/// The room on each side of a title.
const TITLE_PAD: f64 = 10.0;
const TEXT_SIZE: f32 = 13.0;
const ROW_HEIGHT: f64 = 24.0;
const SEPARATOR_HEIGHT: f64 = 9.0;
/// The room above the first row of a menu and below the last.
const MENU_PAD: f64 = 4.0;
/// The room on the left of a row, where a check mark goes.
const GUTTER: f64 = 24.0;
/// The least room between a command and its shortcut.
const SHORTCUT_GAP: f64 = 28.0;
const SIDE_PAD: f64 = 12.0;
const MIN_MENU_WIDTH: f64 = 150.0;

/// The colors a menu bar and its menus are drawn in.
///
/// Masonry's own theme is dark, and [`MenuColors::DARK`] goes with it. An
/// application with a look of its own gives the bar colors to match
/// ([`MenuBarWidget::with_colors`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuColors {
    /// Behind the titles along the bar.
    pub bar: Color,
    /// Behind the rows of an open menu.
    pub menu: Color,
    /// The line under the bar and round a menu, and the rules between
    /// rows.
    pub edge: Color,
    pub text: Color,
    /// The text of a row that cannot be chosen now, and of a shortcut.
    pub dim: Color,
    /// Behind the title of the open menu and the row the pointer is on.
    pub highlight: Color,
    /// The text on the highlight.
    pub highlighted_text: Color,
}

impl MenuColors {
    /// To go with Masonry's own theme.
    pub const DARK: Self = Self {
        bar: theme::ZYNC_800,
        menu: theme::ZYNC_800,
        edge: theme::ZYNC_600,
        text: theme::TEXT_COLOR,
        dim: theme::ZYNC_500,
        highlight: theme::ACCENT_COLOR,
        highlighted_text: theme::TEXT_COLOR,
    };

    /// Dark text on pale grey, as menus are on most desktops by day.
    pub const LIGHT: Self = Self {
        bar: Color::from_rgb8(0xF6, 0xF6, 0xF6),
        menu: Color::from_rgb8(0xFB, 0xFB, 0xFB),
        edge: Color::from_rgb8(0xC8, 0xC8, 0xC8),
        text: Color::from_rgb8(0x26, 0x26, 0x26),
        dim: Color::from_rgb8(0x9A, 0x9A, 0x9A),
        highlight: Color::from_rgb8(0x3D, 0x86, 0xF7),
        highlighted_text: Color::WHITE,
    };
}

impl Default for MenuColors {
    fn default() -> Self {
        Self::DARK
    }
}

/// Sets one line of text in the system's interface font.
pub(crate) fn set_text(
    (font_ctx, layout_ctx): (&mut FontContext, &mut LayoutContext<BrushIndex>),
    text: &str,
) -> Layout<BrushIndex> {
    let mut builder = layout_ctx.ranged_builder(font_ctx, text, 1.0, true);
    builder.push_default(StyleProperty::FontSize(TEXT_SIZE));
    builder.push_default(GenericFamily::SystemUi);
    builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.2)));
    let mut layout = Layout::new();
    builder.build_into(&mut layout, text);
    layout.break_all_lines(None);
    layout
}

/// The row after or before one, among those that can be chosen, going round
/// at the ends.
fn step(rows: &[Row], from: Option<usize>, forward: bool) -> Option<usize> {
    let count = rows.len();
    let can_choose = |index: usize| matches!(rows[index], Row::Entry { enabled: true, .. });
    let start = match (from, forward) {
        (Some(from), true) => from + 1,
        (Some(from), false) => from + count - 1,
        (None, true) => 0,
        (None, false) => count.saturating_sub(1),
    };
    (0..count)
        .map(|offset| {
            if forward {
                (start + offset) % count
            } else {
                (start + count - offset) % count
            }
        })
        .find(|&index| can_choose(index))
}

/// The menu bar.
pub struct MenuBarWidget {
    menus: Vec<RowMenu>,
    titles: Vec<Layout<BrushIndex>>,
    /// Where each title begins and ends, across the bar.
    spans: Vec<(f64, f64)>,
    /// Whether the titles must be set again.
    stale: bool,
    size: Size,
    /// The menu that is open.
    open: Option<usize>,
    /// The widget showing it.
    popup: Option<WidgetId>,
    /// The row of the open menu that the keys have reached.
    highlight: Option<usize>,
    /// What had the keys before a menu was opened, to have them back when
    /// it closes: the keys are lent to the menu, not taken from it.
    lent_from: Option<WidgetId>,
    platform: Platform,
    colors: MenuColors,
}

thread_local! {
    /// How many menus of menu bars are open on this thread.
    static OPEN_MENUS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether a menu of a menu bar is open. A widget that loses the keys may
/// ask: while a menu is open they are only lent to it, and come back when
/// it closes, so that what was being done there, words being typed, say,
/// need not end.
pub fn a_menu_is_open() -> bool {
    OPEN_MENUS.with(|open| open.get() > 0)
}

impl MenuBarWidget {
    /// The same bar in other colors than Masonry's own dark ones.
    pub fn with_colors(mut self, colors: MenuColors) -> Self {
        self.colors = colors;
        self
    }

    pub fn new(menus: Vec<RowMenu>) -> Self {
        Self {
            colors: MenuColors::default(),
            menus,
            titles: Vec::new(),
            spans: Vec::new(),
            stale: true,
            size: Size::ZERO,
            open: None,
            popup: None,
            highlight: None,
            lent_from: None,
            platform: Platform::here(),
        }
    }

    /// Writes shortcuts the way another kind of system does. For tests.
    pub fn on_platform(mut self, platform: Platform) -> Self {
        self.platform = platform;
        self
    }

    /// Shows other menus. An open menu is closed, since its rows may no
    /// longer be the same commands.
    pub fn set_menus(this: &mut WidgetMut<'_, Self>, menus: Vec<RowMenu>) {
        if let Some(popup) = this.ctx.get_attached_subwindow::<MenuPopup>() {
            this.ctx.remove_subwindow(popup);
        }
        this.widget.forget_menu();
        let titles_changed = this.widget.menus.len() != menus.len()
            || this
                .widget
                .menus
                .iter()
                .zip(&menus)
                .any(|(old, new)| old.title != new.title);
        this.widget.menus = menus;
        if titles_changed {
            this.widget.stale = true;
            this.ctx.request_layout();
        }
        this.ctx.request_render();
    }

    /// Which menu is open, for tests.
    pub fn open_menu(&self) -> Option<usize> {
        self.open
    }

    fn forget_menu(&mut self) {
        if self.open.take().is_some() {
            OPEN_MENUS.with(|open| open.set(open.get().saturating_sub(1)));
        }
        self.popup = None;
        self.highlight = None;
    }

    fn set_titles(&mut self, contexts: (&mut FontContext, &mut LayoutContext<BrushIndex>)) {
        if !self.stale {
            return;
        }
        let (font_ctx, layout_ctx) = contexts;
        self.titles = self
            .menus
            .iter()
            .map(|menu| set_text((&mut *font_ctx, &mut *layout_ctx), &menu.title))
            .collect();
        let mut left = 0.0;
        self.spans = self
            .titles
            .iter()
            .map(|title| {
                let span = (left, left + f64::from(title.width()) + 2.0 * TITLE_PAD);
                left = span.1;
                span
            })
            .collect();
        self.stale = false;
    }

    fn title_at(&self, at: Point) -> Option<usize> {
        if !(0.0..BAR_HEIGHT).contains(&at.y) {
            return None;
        }
        self.spans
            .iter()
            .position(|&(left, right)| (left..right).contains(&at.x))
    }

    /// The menu that is open, having checked that it still is.
    fn open_now(&mut self, ctx: &EventCtx<'_>) -> Option<usize> {
        if ctx.get_attached_subwindow::<MenuPopup>().is_none() {
            self.forget_menu();
        }
        self.open
    }

    fn show(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        let Some(&(left, _)) = self.spans.get(index) else {
            return;
        };
        let corner = ctx.to_window(Point::new(left, BAR_HEIGHT));
        // The bar as the menu sees it, so that the menu can leave presses
        // on the bar to the bar.
        let bar = Rect::from_origin_size(
            ctx.to_window(Point::ORIGIN),
            Size::new(self.size.width, BAR_HEIGHT),
        ) - corner.to_vec2();
        // Whatever had the keys lends them to the menu.
        if self.open.is_none() {
            self.lent_from = ctx.focus_target_id().filter(|id| *id != ctx.widget_id());
            OPEN_MENUS.with(|open| open.set(open.get() + 1));
        }
        let popup = NewWidget::new(MenuPopup::new(
            self.lent_from,
            ctx.widget_id(),
            self.menus[index].rows.clone(),
            bar,
            self.platform,
            self.colors,
        ));
        self.popup = Some(popup.id());
        self.open = Some(index);
        self.highlight = None;
        // A menu already open gives way to this one. It is removed here and
        // not left to the toolkit, which loses track of the new menu when
        // it replaces the old one itself.
        if let Some(old) = ctx.get_attached_subwindow::<MenuPopup>() {
            ctx.remove_subwindow(old);
        }
        ctx.create_attached_subwindow(SubwindowType::Other, popup, corner);
        ctx.request_focus();
        ctx.request_render();
    }

    fn close(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(popup) = ctx.get_attached_subwindow::<MenuPopup>() {
            ctx.remove_subwindow(popup);
        }
        self.forget_menu();
        // The keys go back to what lent them.
        if let Some(lent) = self.lent_from.take() {
            ctx.set_focus(lent);
        }
        ctx.request_render();
    }

    /// Tells the open menu which row to show as reached.
    fn pass_highlight(&self, ctx: &mut EventCtx<'_>) {
        let highlight = self.highlight;
        if let Some(popup) = self.popup
            && ctx.get_attached_subwindow::<MenuPopup>().is_some()
        {
            ctx.mutate_later(popup, move |mut popup| {
                let mut popup = popup.downcast::<MenuPopup>();
                popup.widget.highlight = highlight;
                popup.ctx.request_render();
            });
        }
    }
}

impl Widget for MenuBarWidget {
    type Action = Chosen;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                let Some(index) = self.title_at(ctx.local_position(state.position)) else {
                    return;
                };
                if self.open_now(ctx) == Some(index) {
                    self.close(ctx);
                } else {
                    self.show(ctx, index);
                }
                ctx.set_handled();
            }
            PointerEvent::Move(PointerUpdate { current, .. }) => {
                let Some(open) = self.open_now(ctx) else {
                    return;
                };
                if let Some(index) = self.title_at(ctx.local_position(current.position))
                    && index != open
                {
                    self.show(ctx, index);
                }
            }
            _ => {}
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let Some(open) = self.open_now(ctx) else {
            return;
        };
        let key = match event {
            TextEvent::WindowFocusChange(false) => {
                self.close(ctx);
                return;
            }
            TextEvent::Keyboard(key) if key.state.is_down() => key,
            _ => return,
        };
        let count = self.menus.len();
        match &key.key {
            Key::Named(NamedKey::Escape) => self.close(ctx),
            Key::Named(NamedKey::ArrowLeft) => self.show(ctx, (open + count - 1) % count),
            Key::Named(NamedKey::ArrowRight) => self.show(ctx, (open + 1) % count),
            Key::Named(NamedKey::ArrowDown) => {
                self.highlight = step(&self.menus[open].rows, self.highlight, true);
                self.pass_highlight(ctx);
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.highlight = step(&self.menus[open].rows, self.highlight, false);
                self.pass_highlight(ctx);
            }
            Key::Named(NamedKey::Enter) => {
                let chosen = self
                    .highlight
                    .and_then(|row| self.menus[open].rows.get(row))
                    .and_then(|row| match row {
                        Row::Entry {
                            index,
                            enabled: true,
                            ..
                        } => Some(*index),
                        _ => None,
                    });
                if let Some(index) = chosen {
                    self.close(ctx);
                    ctx.submit_action::<Chosen>(Chosen(index));
                }
            }
            // With a menu open, other keys do nothing; they go no further.
            _ => {}
        }
        ctx.set_handled();
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        match (axis, len_req) {
            (Axis::Vertical, _) => Length::const_px(BAR_HEIGHT),
            (Axis::Horizontal, LenReq::FitContent(space)) => space,
            (Axis::Horizontal, _) => {
                self.set_titles(ctx.text_contexts());
                self.spans.last().map_or(0.0, |span| span.1).px()
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.size = size;
        self.set_titles(ctx.text_contexts());
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        painter.fill_rect(
            Rect::new(0.0, 0.0, self.size.width, BAR_HEIGHT),
            self.colors.bar,
        );
        for (index, (title, &(left, right))) in self.titles.iter().zip(&self.spans).enumerate() {
            if self.open == Some(index) {
                painter.fill_rect(
                    Rect::new(left, 0.0, right, BAR_HEIGHT),
                    self.colors.highlight,
                );
            }
            let down = (BAR_HEIGHT - f64::from(title.height())) / 2.0;
            let color = if self.open == Some(index) {
                self.colors.highlighted_text
            } else {
                self.colors.text
            };
            render_text(
                painter,
                Affine::translate((left + TITLE_PAD, down)),
                title,
                &[color.into()],
                true,
            );
        }
        let bottom = BAR_HEIGHT - 0.5;
        painter
            .stroke(
                Line::new((0.0, bottom), (self.size.width, bottom)),
                &Stroke::new(1.0),
                self.colors.edge,
            )
            .draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::MenuBar
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        let titles: Vec<&str> = self.menus.iter().map(|menu| menu.title.as_str()).collect();
        node.set_description(titles.join(", "));
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// The text of one row of a menu, set.
struct RowText {
    label: Layout<BrushIndex>,
    shortcut: Option<Layout<BrushIndex>>,
}

/// An open menu: the rows of commands that hang from a title.
pub struct MenuPopup {
    /// What had the keys before the menu opened, to have them back.
    lent_from: Option<WidgetId>,
    /// The menu bar this hangs from.
    bar: WidgetId,
    rows: Vec<Row>,
    /// The bar, in this widget's coordinates.
    bar_box: Rect,
    texts: Vec<Option<RowText>>,
    /// Where each row begins, down the menu.
    tops: Vec<f64>,
    natural: Size,
    size: Size,
    /// The row the pointer is over, or that the keys have reached.
    highlight: Option<usize>,
    platform: Platform,
    colors: MenuColors,
}

impl MenuPopup {
    fn new(
        lent_from: Option<WidgetId>,
        bar: WidgetId,
        rows: Vec<Row>,
        bar_box: Rect,
        platform: Platform,
        colors: MenuColors,
    ) -> Self {
        Self {
            lent_from,
            colors,
            bar,
            rows,
            bar_box,
            texts: Vec::new(),
            tops: Vec::new(),
            natural: Size::ZERO,
            size: Size::ZERO,
            highlight: None,
            platform,
        }
    }

    /// Sets the text of the rows, once, and works out how large the menu is.
    fn set_rows(&mut self, contexts: (&mut FontContext, &mut LayoutContext<BrushIndex>)) {
        if self.texts.len() == self.rows.len() {
            return;
        }
        let (font_ctx, layout_ctx) = contexts;
        let platform = self.platform;
        self.texts = self
            .rows
            .iter()
            .map(|row| match row {
                Row::Separator => None,
                Row::Entry {
                    label, shortcut, ..
                } => Some(RowText {
                    label: set_text((&mut *font_ctx, &mut *layout_ctx), label),
                    shortcut: shortcut.map(|shortcut| {
                        set_text(
                            (&mut *font_ctx, &mut *layout_ctx),
                            &shortcut.label(platform),
                        )
                    }),
                }),
            })
            .collect();
        let mut top = MENU_PAD;
        let mut width = MIN_MENU_WIDTH;
        self.tops.clear();
        for text in &self.texts {
            self.tops.push(top);
            match text {
                None => top += SEPARATOR_HEIGHT,
                Some(text) => {
                    top += ROW_HEIGHT;
                    let shortcut = text
                        .shortcut
                        .as_ref()
                        .map_or(0.0, |shortcut| SHORTCUT_GAP + f64::from(shortcut.width()));
                    width = width.max(GUTTER + f64::from(text.label.width()) + shortcut + SIDE_PAD);
                }
            }
        }
        self.natural = Size::new(width.ceil(), top + MENU_PAD);
    }

    fn row_height(&self, index: usize) -> f64 {
        match self.rows[index] {
            Row::Separator => SEPARATOR_HEIGHT,
            Row::Entry { .. } => ROW_HEIGHT,
        }
    }

    /// The row at a place, if it is a command that can be run.
    fn command_at(&self, at: Point) -> Option<usize> {
        if !(0.0..self.size.width).contains(&at.x) {
            return None;
        }
        self.tops.iter().enumerate().position(|(index, &top)| {
            (top..top + self.row_height(index)).contains(&at.y)
                && matches!(self.rows[index], Row::Entry { enabled: true, .. })
        })
    }

    fn set_highlight(&mut self, ctx: &mut EventCtx<'_>, highlight: Option<usize>) {
        if self.highlight == highlight {
            return;
        }
        self.highlight = highlight;
        ctx.request_render();
        ctx.mutate_later(self.bar, move |mut bar| {
            bar.downcast::<MenuBarWidget>().widget.highlight = highlight;
        });
    }

    /// Closes the menu, and has the bar report the command if one was
    /// chosen.
    fn finish(&mut self, ctx: &mut EventCtx<'_>, chosen: Option<usize>) {
        let Some(this) = ctx.subwindow_id() else {
            return;
        };
        // The keys go back to what lent them, before the command is done.
        if let Some(lent) = self.lent_from {
            ctx.set_focus(lent);
        }
        ctx.mutate_later(self.bar, move |mut bar| {
            let mut bar = bar.downcast::<MenuBarWidget>();
            bar.widget.forget_menu();
            bar.widget.lent_from = None;
            if let Some(index) = chosen {
                bar.ctx.submit_action::<Chosen>(Chosen(index));
            }
            bar.ctx.request_render();
        });
        ctx.remove_subwindow(this);
    }
}

impl Widget for MenuPopup {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Move(PointerUpdate { current, .. }) => {
                let over = self.command_at(ctx.local_position(current.position));
                self.set_highlight(ctx, over);
            }
            PointerEvent::Leave(..) => self.set_highlight(ctx, None),
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                state,
                ..
            }) => {
                let over = self.command_at(ctx.local_position(state.position));
                if let Some(row) = over
                    && let Row::Entry { index, .. } = self.rows[row]
                {
                    self.finish(ctx, Some(index));
                }
                ctx.set_handled();
            }
            PointerEvent::Down(..) => ctx.set_handled(),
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
        self.set_rows(ctx.text_contexts());
        match axis {
            Axis::Horizontal => self.natural.width.px(),
            Axis::Vertical => self.natural.height.px(),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.set_rows(ctx.text_contexts());
        self.size = size;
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
        for (index, (row, text)) in self.rows.iter().zip(&self.texts).enumerate() {
            let top = self.tops[index];
            let (
                Row::Entry {
                    enabled, checked, ..
                },
                Some(text),
            ) = (row, text)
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
            if self.highlight == Some(index) && *enabled {
                painter.fill_rect(
                    Rect::new(1.0, top, self.size.width - 1.0, top + ROW_HEIGHT),
                    self.colors.highlight,
                );
            }
            let lit = self.highlight == Some(index) && *enabled;
            let color = match (lit, *enabled) {
                (true, _) => self.colors.highlighted_text,
                (false, true) => self.colors.text,
                (false, false) => self.colors.dim,
            };
            if *checked == Some(true) {
                let mut mark = BezPath::new();
                mark.move_to((8.0, top + 12.5));
                mark.line_to((11.5, top + 16.0));
                mark.line_to((17.0, top + 8.0));
                painter.stroke(&mark, &Stroke::new(1.6), color).draw();
            }
            let down = top + (ROW_HEIGHT - f64::from(text.label.height())) / 2.0;
            render_text(
                painter,
                Affine::translate((GUTTER, down)),
                &text.label,
                &[color.into()],
                true,
            );
            if let Some(shortcut) = &text.shortcut {
                let left = self.size.width - SIDE_PAD - f64::from(shortcut.width());
                let shortcut_color = if lit {
                    self.colors.highlighted_text
                } else {
                    self.colors.dim
                };
                render_text(
                    painter,
                    Affine::translate((left, down)),
                    shortcut,
                    &[shortcut_color.into()],
                    true,
                );
            }
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Menu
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

impl Subwindow for MenuPopup {
    fn capture_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let dismiss = match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                // A press outside the menu closes it. One on the bar is the
                // bar's to answer: it may be asking for another menu.
                let at = ctx.local_position(state.position);
                !self.size.to_rect().contains(at) && !self.bar_box.contains(at)
            }
            PointerEvent::Cancel(..) => true,
            _ => false,
        };
        if dismiss {
            self.finish(ctx, None);
        }
    }
}

/// How far below the bar's top a menu's row is, for tests that click one.
#[cfg(test)]
fn row_middle(rows: &[Row], row: usize) -> masonry::kurbo::Vec2 {
    let mut top = BAR_HEIGHT + MENU_PAD;
    for earlier in &rows[..row] {
        top += match earlier {
            Row::Separator => SEPARATOR_HEIGHT,
            Row::Entry { .. } => ROW_HEIGHT,
        };
    }
    masonry::kurbo::Vec2::new(40.0, top + ROW_HEIGHT / 2.0)
}

#[cfg(test)]
mod tests {
    use masonry::core::keyboard::{KeyState, KeyboardEvent};
    use masonry::core::{DefaultProperties, PropertySet};
    use masonry_testing::{TestHarness, TestHarnessParams};

    use super::*;
    use crate::command::{Entry, Item, Menu, Shortcut, number};

    fn menus() -> Vec<RowMenu> {
        let menus = vec![
            Menu::new(
                "File",
                vec![
                    Entry::new("open", "Open…")
                        .shortcut(Shortcut::primary('o'))
                        .into(),
                    Item::Separator,
                    Entry::new("export", "Export…").enabled(false).into(),
                    Entry::new("close", "Close").into(),
                ],
            ),
            Menu::new(
                "View",
                vec![
                    Entry::new("grid", "Grid").checked(true).into(),
                    Entry::new("fit", "Fit in Window")
                        .shortcut(Shortcut::primary('9'))
                        .into(),
                ],
            ),
        ];
        number(&menus).0
    }

    fn harness() -> TestHarness<MenuBarWidget> {
        let widget = MenuBarWidget::new(menus()).on_platform(Platform::Other);
        TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((400, 300)),
        )
    }

    fn open(harness: &mut TestHarness<MenuBarWidget>) -> Option<usize> {
        harness.edit_root_widget(|bar| bar.widget.open_menu())
    }

    fn chosen(harness: &mut TestHarness<MenuBarWidget>) -> Vec<usize> {
        let mut all = Vec::new();
        while let Some((action, _)) = harness.pop_action::<Chosen>() {
            all.push(action.0);
        }
        all
    }

    /// The middle of a title, across the bar.
    fn title(harness: &mut TestHarness<MenuBarWidget>, index: usize) -> Point {
        let (left, right) = harness.edit_root_widget(|bar| bar.widget.spans[index]);
        Point::new((left + right) / 2.0, BAR_HEIGHT / 2.0)
    }

    fn click(harness: &mut TestHarness<MenuBarWidget>, at: Point) {
        harness.mouse_move(at);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
    }

    fn press(harness: &mut TestHarness<MenuBarWidget>, key: NamedKey) {
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Named(key),
            ..KeyboardEvent::default()
        }));
    }

    #[test]
    fn the_keys_are_lent_to_an_open_menu_and_given_back() {
        use masonry::core::WidgetTag;
        use masonry::widgets::{Flex, TextArea};
        let bar = WidgetTag::<MenuBarWidget>::named("bar");
        let field = WidgetTag::<TextArea<true>>::named("field");
        let root = Flex::column()
            .with_fixed(
                MenuBarWidget::new(menus())
                    .on_platform(Platform::Other)
                    .prepare()
                    .with_tag(bar),
            )
            .with_fixed(TextArea::new_editable("words").prepare().with_tag(field));
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            root.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((400, 300)),
        );
        let field_id = harness.get_widget(field).id();
        let bar_id = harness.get_widget(bar).id();
        let file = {
            let (left, right) = harness.get_widget(bar).inner().spans[0];
            Point::new((left + right) / 2.0, BAR_HEIGHT / 2.0)
        };
        let key = |harness: &mut TestHarness<Flex>, key: NamedKey| {
            harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
                state: KeyState::Down,
                key: Key::Named(key),
                ..KeyboardEvent::default()
            }));
        };
        // The field has the keys; a menu opened, the menu has them, and
        // whoever asks is told that one is open.
        harness.focus_on(field);
        assert!(!a_menu_is_open());
        harness.mouse_move(file);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert!(a_menu_is_open());
        assert_eq!(harness.focused_widget_id(), Some(bar_id));
        // Put away with Escape, the field has them back.
        key(&mut harness, NamedKey::Escape);
        assert!(!a_menu_is_open());
        assert_eq!(harness.focused_widget_id(), Some(field_id));
        // And so when a row is chosen.
        harness.mouse_move(file);
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        key(&mut harness, NamedKey::ArrowDown);
        key(&mut harness, NamedKey::Enter);
        assert!(!a_menu_is_open());
        assert_eq!(harness.focused_widget_id(), Some(field_id));
    }

    #[test]
    fn a_title_opens_its_menu_and_a_row_runs_its_command() {
        let mut harness = harness();
        let file = title(&mut harness, 0);
        assert_eq!(open(&mut harness), None);
        let closed = harness.render();
        click(&mut harness, file);
        assert_eq!(open(&mut harness), Some(0));
        let opened = harness.render();
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            opened
                .save(std::path::Path::new(&directory).join("menu-open.png"))
                .unwrap();
        }
        // The menu is drawn below the bar, where there was nothing.
        let below = (30, (BAR_HEIGHT + 40.0) as u32);
        assert_ne!(
            opened.get_pixel(below.0, below.1),
            closed.get_pixel(below.0, below.1)
        );

        // "Close" is the fourth row.
        let rows = menus()[0].rows.clone();
        let close = Point::new(0.0, 0.0) + row_middle(&rows, 3);
        click(&mut harness, close);
        assert_eq!(chosen(&mut harness), [2]);
        assert_eq!(open(&mut harness), None);
    }

    #[test]
    fn a_command_that_is_off_and_a_press_elsewhere_run_nothing() {
        let mut harness = harness();
        let file = title(&mut harness, 0);
        let rows = menus()[0].rows.clone();
        click(&mut harness, file);
        // "Export…" is switched off: releasing over it does nothing, and
        // the menu stays.
        click(&mut harness, Point::new(0.0, 0.0) + row_middle(&rows, 2));
        assert_eq!(chosen(&mut harness), []);
        assert_eq!(open(&mut harness), Some(0));
        // A press away from the menu closes it.
        click(&mut harness, Point::new(350.0, 250.0));
        assert_eq!(open(&mut harness), None);
        assert_eq!(chosen(&mut harness), []);
        // And the title closes the menu it opened.
        click(&mut harness, file);
        assert_eq!(open(&mut harness), Some(0));
        click(&mut harness, file);
        assert_eq!(open(&mut harness), None);
    }

    #[test]
    fn one_press_dragged_to_a_row_runs_it_and_moving_along_the_bar_changes_menu() {
        let mut harness = harness();
        let file = title(&mut harness, 0);
        let view = title(&mut harness, 1);
        harness.mouse_move(file);
        harness.mouse_button_press(None);
        assert_eq!(open(&mut harness), Some(0));
        harness.mouse_move(view);
        assert_eq!(open(&mut harness), Some(1));
        // Down to "Fit in Window", the second row of the View menu.
        let rows = menus()[1].rows.clone();
        let (left, _) = harness.edit_root_widget(|bar| bar.widget.spans[1]);
        harness.mouse_move(Point::new(left, 0.0) + row_middle(&rows, 1));
        harness.mouse_button_release(None);
        assert_eq!(chosen(&mut harness), [4]);
        assert_eq!(open(&mut harness), None);
    }

    #[test]
    fn keys_move_through_an_open_menu() {
        let mut harness = harness();
        let file = title(&mut harness, 0);
        click(&mut harness, file);
        // Down reaches "Open…", then skips the line and the command that is
        // off to reach "Close".
        press(&mut harness, NamedKey::ArrowDown);
        press(&mut harness, NamedKey::ArrowDown);
        press(&mut harness, NamedKey::Enter);
        assert_eq!(chosen(&mut harness), [2]);
        assert_eq!(open(&mut harness), None);

        click(&mut harness, file);
        press(&mut harness, NamedKey::ArrowRight);
        assert_eq!(open(&mut harness), Some(1));
        press(&mut harness, NamedKey::ArrowUp);
        press(&mut harness, NamedKey::Enter);
        assert_eq!(chosen(&mut harness), [4]);

        click(&mut harness, file);
        press(&mut harness, NamedKey::Escape);
        assert_eq!(open(&mut harness), None);
        // With no menu open the bar leaves keys alone.
        press(&mut harness, NamedKey::Enter);
        assert_eq!(chosen(&mut harness), []);
    }

    #[test]
    fn rows_are_stepped_through_skipping_what_cannot_be_chosen() {
        let rows = menus()[0].rows.clone();
        assert_eq!(step(&rows, None, true), Some(0));
        assert_eq!(step(&rows, Some(0), true), Some(3));
        assert_eq!(step(&rows, Some(3), true), Some(0));
        assert_eq!(step(&rows, None, false), Some(3));
        assert_eq!(step(&rows, Some(3), false), Some(0));
        assert_eq!(step(&[Row::Separator], None, true), None);
        assert_eq!(step(&[], None, false), None);
    }
}
