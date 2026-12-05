//! Words typed on the canvas, with their styles: the editor.
//!
//! The toolkit's own editor holds one style for the whole of its text, so it
//! could not show a bold word in the middle of a line, nor keep it. This one
//! holds the text as the document does, runs and paragraphs and all
//! (`AttributedText`), lays it out with the same code that draws the canvas,
//! and draws it the same way, so that words look as they will once typed.
//!
//! [`Rich`] is the text, what is selected and the style the next character
//! typed is to have, with what can be done to them, and has no toolkit
//! types. [`RichEditor`] is the widget round it: it lays the text out, finds
//! where a caret stands and what a press points at, hears keys and the
//! pointer, and draws.

use std::cell::RefCell;
use std::ops::Range;

use diagrand_render::{DisplayList, Omissions, layout_items};
use diagrand_text::attributed::{Alignment, AttributedText, CharacterAttributes, without_trait};
use diagrand_text::layout::{Fonts, Layout, LayoutOptions};
use xilem::masonry::accesskit::{Node, Role};
use xilem::masonry::core::keyboard::{Key, KeyState, NamedKey};
use xilem::masonry::core::{
    AccessCtx, ChildrenIds, CursorIcon, EventCtx, Ime, LayoutCtx, MeasureCtx, PaintCtx,
    PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Widget,
    WidgetMut,
};
use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::{Affine, Axis, Line, Point, Rect, Size};
use xilem::masonry::layout::{LenReq, Length};
use xilem::masonry::peniko::Color;

use crate::replay::{Extents, Images, replay};

/// What the Edit menu does to the words being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    Cut,
    Copy,
    /// Pastes the words this program copied last: the menu cannot read
    /// the system's clipboard, which comes only with the key.
    Paste,
    SelectAll,
}

/// Words copied, with their styles: kept so that words copied here and
/// pasted here keep them. The system's clipboard has them plain; a paste
/// whose words are these is given their styles back.
#[derive(Debug, Clone, PartialEq)]
pub struct Copied {
    pub text: String,
    /// Each stretch of one style, from the start of `text`, in bytes.
    pub styles: Vec<(Range<usize>, CharacterAttributes)>,
}

thread_local! {
    static COPIED: RefCell<Option<Copied>> = const { RefCell::new(None) };
}

/// The words copied last, here.
pub fn copied() -> Option<Copied> {
    COPIED.with(|copied| copied.borrow().clone())
}

/// What can be done to how words are set, from the Format menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    Bold,
    Italic,
    Underline,
    /// One step larger, or smaller, on the sizes a menu offers.
    Bigger,
    Smaller,
    /// How the paragraphs are aligned.
    Align(Alignment),
    /// A font, by its PostScript name; a size in points; a size made
    /// larger or smaller by so many points; a color, as red, green, blue
    /// and alpha in sRGB: from the inspector, while words are typed.
    Font(&'static str),
    Size(f64),
    SizeBy(f64),
    Color([f64; 4]),
}

/// A font's name kept for as long as the program runs, so that a command
/// can carry it and still be copied as plain data. Each name is kept once;
/// there are only so many fonts.
pub fn font_name(name: &str) -> &'static str {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(kept) = names.get(name) {
        return kept;
    }
    let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(kept);
    kept
}

/// The sizes Bigger and Smaller step through.
const SIZES: [f64; 17] = [
    8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 48.0, 64.0,
    72.0,
];

/// The text being typed, what is selected in it, and the style the next
/// character typed is to have when that was chosen with nothing selected.
#[derive(Debug, Clone, PartialEq)]
pub struct Rich {
    pub text: AttributedText,
    /// Where the selection began, and where it ends now: byte offsets.
    pub anchor: usize,
    pub focus: usize,
    /// A style chosen with nothing selected, for what is typed next.
    pub typing: Option<CharacterAttributes>,
}

impl Rich {
    /// A text with all of it selected, so that typing replaces it.
    pub fn new(text: AttributedText) -> Self {
        let end = text.text.len();
        Self {
            text,
            anchor: 0,
            focus: end,
            typing: None,
        }
    }

    /// What is selected, from its start to its end.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }

    /// Puts the caret somewhere, or with `extend` moves the end of the
    /// selection there.
    pub fn move_to(&mut self, offset: usize, extend: bool) {
        let offset = offset.min(self.text.text.len());
        self.focus = offset;
        if !extend {
            self.anchor = offset;
        }
        self.typing = None;
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.focus = self.text.text.len();
        self.typing = None;
    }

    /// What is selected, with its styles, or nothing if nothing is.
    pub fn copy(&self) -> Option<Copied> {
        let range = self.selection();
        if range.is_empty() {
            return None;
        }
        let styles = self
            .text
            .runs
            .iter()
            .filter(|run| run.range.start < range.end && run.range.end > range.start)
            .map(|run| {
                let start = run.range.start.max(range.start) - range.start;
                let end = run.range.end.min(range.end) - range.start;
                (start..end, run.attributes.clone())
            })
            .collect();
        Some(Copied {
            text: self.text.text[range].to_string(),
            styles,
        })
    }

    /// Pastes words over what is selected: in the styles they were copied
    /// with, if they were copied here, and otherwise as typed words are
    /// set. Line ends of every kind become the document's.
    pub fn paste(&mut self, words: &str, copied: Option<&Copied>) {
        let words = words.replace("\r\n", "\n").replace('\r', "\n");
        if words.is_empty() {
            return;
        }
        let start = self.selection().start;
        self.insert(&words);
        if let Some(copied) = copied.filter(|copied| copied.text == words) {
            for (range, style) in &copied.styles {
                let range = start + range.start..start + range.end;
                self.text.restyle(range, |now| *now = style.clone());
            }
        }
    }

    /// Types words over what is selected.
    pub fn insert(&mut self, words: &str) {
        let range = self.selection();
        let typing = self.typing.take();
        self.text.replace(range.clone(), words, typing.as_ref());
        let at = range.start + words.len();
        self.anchor = at;
        self.focus = at;
    }

    /// Takes out what is selected, or with nothing selected the character
    /// before the caret, or with `forward` the one after it.
    pub fn delete(&mut self, forward: bool) {
        let mut range = self.selection();
        if range.is_empty() {
            range = if forward {
                range.start..self.next(range.start)
            } else {
                self.previous(range.start)..range.start
            };
        }
        if range.is_empty() {
            return;
        }
        let had = self.text.style_at(range.start);
        self.text.replace(range.clone(), "", None);
        self.anchor = range.start;
        self.focus = range.start;
        // With every character gone, what is typed next is set as they
        // were, and not in the default: a Dark shape's words typed again
        // had come out black (3 December 2026).
        self.typing = self.text.text.is_empty().then_some(had);
    }

    /// The boundary between characters after an offset, or before it.
    pub fn next(&self, offset: usize) -> usize {
        self.text.text[offset..]
            .chars()
            .next()
            .map_or(offset, |c| offset + c.len_utf8())
    }

    pub fn previous(&self, offset: usize) -> usize {
        self.text.text[..offset]
            .chars()
            .next_back()
            .map_or(offset, |c| offset - c.len_utf8())
    }

    /// The start of the word after the caret, or of the one before it:
    /// words are letters and digits, and what is between them is passed.
    pub fn next_word(&self, offset: usize) -> usize {
        let text = &self.text.text;
        let mut at = offset;
        let mut chars = text[offset..].chars().peekable();
        while let Some(c) = chars.peek().copied().filter(|c| !c.is_alphanumeric()) {
            at += c.len_utf8();
            chars.next();
        }
        while let Some(c) = chars.peek().copied().filter(|c| c.is_alphanumeric()) {
            at += c.len_utf8();
            chars.next();
        }
        at
    }

    pub fn previous_word(&self, offset: usize) -> usize {
        let text = &self.text.text;
        let mut at = offset;
        let mut chars = text[..offset].chars().rev().peekable();
        while let Some(c) = chars.peek().copied().filter(|c| !c.is_alphanumeric()) {
            at -= c.len_utf8();
            chars.next();
        }
        while let Some(c) = chars.peek().copied().filter(|c| c.is_alphanumeric()) {
            at -= c.len_utf8();
            chars.next();
        }
        at
    }

    /// The word an offset is in, for a double click: letters and digits
    /// together, or a single other character.
    pub fn word_at(&self, offset: usize) -> Range<usize> {
        let text = &self.text.text;
        let is_word = |c: char| c.is_alphanumeric();
        let here = text[offset.min(text.len())..].chars().next();
        if !here.is_some_and(is_word) {
            return offset..self.next(offset);
        }
        let mut start = offset;
        for c in text[..offset].chars().rev() {
            if !is_word(c) {
                break;
            }
            start -= c.len_utf8();
        }
        let mut end = offset;
        for c in text[offset..].chars() {
            if !is_word(c) {
                break;
            }
            end += c.len_utf8();
        }
        start..end
    }

    /// Changes how what is selected is set, or with nothing selected how
    /// what is typed next will be. `size` is the size of words that state
    /// none. Bold, italic and underline are turned on unless all of it has
    /// them already, when they are turned off.
    /// Whether all of a range of words is bold, italic or underlined, as
    /// `format` judges it before turning the style on or off: by the style
    /// itself or by the name of the font (`HelveticaNeue-Bold`). An empty
    /// range is judged by the style at it. Any other format is never had.
    pub fn has(text: &AttributedText, range: Range<usize>, format: Format) -> bool {
        match format {
            Format::Bold => text.all(range, Self::is_bold),
            Format::Italic => text.all(range, Self::is_italic),
            Format::Underline => text.all(range, |attributes| attributes.underline),
            _ => false,
        }
    }

    /// Whether a style is bold, or italic, or underlined, as `has` judges
    /// a range.
    pub fn styled(attributes: &CharacterAttributes, format: Format) -> bool {
        match format {
            Format::Bold => Self::is_bold(attributes),
            Format::Italic => Self::is_italic(attributes),
            Format::Underline => attributes.underline,
            _ => false,
        }
    }

    fn is_bold(attributes: &CharacterAttributes) -> bool {
        attributes.bold
            || attributes
                .font
                .as_deref()
                .is_some_and(|font| font.contains("Bold"))
    }

    fn is_italic(attributes: &CharacterAttributes) -> bool {
        attributes.italic
            || attributes
                .font
                .as_deref()
                .is_some_and(|font| font.contains("Italic") || font.contains("Oblique"))
    }

    pub fn format(&mut self, format: Format, size: f64) {
        let range = self.selection();
        if let Format::Align(alignment) = format {
            self.text
                .restyle_paragraphs(range, |paragraph| paragraph.alignment = alignment);
            return;
        }
        let on = !Self::has(&self.text, range.clone(), format);
        let change = |attributes: &mut CharacterAttributes| match format {
            Format::Bold => {
                attributes.bold = on;
                if !on && let Some(font) = &attributes.font {
                    attributes.font = Some(without_trait(font, "Bold"));
                }
            }
            Format::Italic => {
                attributes.italic = on;
                if !on && let Some(font) = &attributes.font {
                    let font = without_trait(font, "Italic");
                    attributes.font = Some(without_trait(&font, "Oblique"));
                }
            }
            Format::Underline => attributes.underline = on,
            Format::Bigger | Format::Smaller => {
                let now = attributes.size.unwrap_or(size);
                attributes.size = Some(step(now, format == Format::Bigger));
            }
            Format::Font(font) => attributes.font = Some(font.to_owned()),
            Format::Size(points) => attributes.size = Some(points.clamp(1.0, 2000.0)),
            Format::SizeBy(points) => {
                let now = attributes.size.unwrap_or(size);
                attributes.size = Some((now + points).clamp(1.0, 2000.0));
            }
            Format::Color([red, green, blue, alpha]) => {
                attributes.color = Some(diagrand_text::attributed::Color {
                    red,
                    green,
                    blue,
                    alpha,
                    space: diagrand_text::attributed::ColorSpace::Srgb,
                });
            }
            Format::Align(_) => {}
        };
        if range.is_empty() {
            let mut typing = self
                .typing
                .take()
                .unwrap_or_else(|| self.text.style_at(range.start));
            change(&mut typing);
            self.typing = Some(typing);
        } else {
            self.text.restyle(range, change);
        }
    }
}

/// The next size up from a size, or down, on the sizes a menu offers.
fn step(size: f64, up: bool) -> f64 {
    if up {
        SIZES
            .iter()
            .copied()
            .find(|s| *s > size)
            .unwrap_or(size + 12.0)
    } else {
        SIZES
            .iter()
            .rev()
            .copied()
            .find(|s| *s < size)
            .unwrap_or((size - 1.0).max(1.0))
    }
}

/// Where a caret stands in laid-out text, in its points: its x, and the top
/// and bottom of its line.
pub fn caret_at(layout: &Layout, offset: usize) -> (f64, f64, f64) {
    let line = layout
        .lines
        .iter()
        .find(|line| line.range.contains(&offset))
        .or(layout.lines.last());
    let Some(line) = line else {
        return (0.0, 0.0, 0.0);
    };
    let on_line = |baseline: f64| baseline >= line.top && baseline <= line.bottom;
    let x = layout
        .runs
        .iter()
        .filter(|run| on_line(run.baseline))
        .flat_map(|run| run.carets.iter())
        .find(|(at, _)| *at == offset)
        .map(|(_, x)| *x)
        .unwrap_or(if offset <= line.range.start {
            line.x
        } else {
            line.x + line.width
        });
    (x, line.top, line.bottom)
}

/// What a point points at in laid-out text: the boundary between characters
/// nearest it, on the line it is beside.
pub fn offset_at(layout: &Layout, point: Point) -> usize {
    let Some(line) = layout
        .lines
        .iter()
        .find(|line| point.y < line.bottom)
        .or(layout.lines.last())
    else {
        return 0;
    };
    let on_line = |baseline: f64| baseline >= line.top && baseline <= line.bottom;
    // Not past the end of the line's words: a line's `\n` is no place to
    // stand.
    let last = if line.range.end > line.range.start && layout_ends_with_break(layout, line) {
        line.range.end - 1
    } else {
        line.range.end
    };
    layout
        .runs
        .iter()
        .filter(|run| on_line(run.baseline))
        .flat_map(|run| run.carets.iter())
        .filter(|(at, _)| *at >= line.range.start && *at <= last)
        .min_by(|a, b| (a.1 - point.x).abs().total_cmp(&(b.1 - point.x).abs()))
        .map_or(line.range.start, |(at, _)| *at)
}

/// Whether a line ends with a break: every line but the text's last does,
/// when it ends a paragraph.
fn layout_ends_with_break(layout: &Layout, line: &diagrand_text::layout::LineBox) -> bool {
    layout
        .lines
        .last()
        .is_some_and(|last| last.range != line.range)
        && layout
            .lines
            .iter()
            .any(|other| other.range.start == line.range.end)
        && line.range.end > 0
}

thread_local! {
    /// The editor's own fonts, so that it never waits on a worker drawing.
    static FONTS: RefCell<Option<Fonts>> = const { RefCell::new(None) };
}

/// Every family of fonts this machine has, each with the PostScript name
/// of its plainest face, asked of the editor's fonts, so that the window
/// waits on no worker.
pub fn families() -> Vec<(String, String)> {
    FONTS.with(|fonts| {
        let mut fonts = fonts.borrow_mut();
        fonts.get_or_insert_with(Fonts::system).families()
    })
}

/// Lays a text out with the editor's fonts.
fn set(text: &AttributedText, options: &LayoutOptions) -> Layout {
    FONTS.with(|fonts| {
        let mut fonts = fonts.borrow_mut();
        fonts
            .get_or_insert_with(Fonts::system)
            .layout(text, options)
    })
}

/// What the editor reports.
#[derive(Debug, Clone, PartialEq)]
pub enum EditorAction {
    /// The words are now these, and as laid out this big, in points.
    Changed(AttributedText, (f64, f64)),
    /// Escape was pressed.
    Cancelled,
    /// What is selected, and the style chosen for what is typed next if
    /// one was: said whenever either changes.
    Selected(Range<usize>, Option<CharacterAttributes>),
}

/// The editor as a widget: the text laid out at a magnification, drawn
/// with what is selected behind it and the caret where it stands.
pub struct RichEditor {
    rich: Rich,
    /// How words that state nothing are set, and how wide they may be, in
    /// points.
    options: LayoutOptions,
    /// Pixels to a point.
    zoom: f64,
    layout: Layout,
    /// The words drawn, in points, and where each item reaches.
    picture: (DisplayList, Extents),
    images: Images,
    /// The x a caret moving up or down keeps to.
    goal: Option<f64>,
    /// The selection last said, so that it is said again only when it
    /// changes.
    said: Option<(Range<usize>, Option<CharacterAttributes>)>,
    selection_color: Color,
    caret_color: Color,
}

impl RichEditor {
    pub fn new() -> Self {
        let options = LayoutOptions::default();
        let layout = set(&AttributedText::default(), &options);
        Self {
            rich: Rich::new(AttributedText::default()),
            options,
            zoom: 1.0,
            picture: picture(layout.clone()),
            layout,
            images: Images::default(),
            goal: None,
            said: None,
            selection_color: Color::from_rgba8(0x3D, 0x86, 0xF7, 0x50),
            caret_color: Color::BLACK,
        }
    }

    /// Begins on a text, all of it selected, set as `options` says at a
    /// magnification.
    pub fn begin(
        this: &mut WidgetMut<'_, Self>,
        text: AttributedText,
        options: LayoutOptions,
        zoom: f64,
        caret: Color,
        typing: Option<CharacterAttributes>,
    ) {
        this.widget.rich = Rich::new(text);
        this.widget.rich.typing = typing;
        this.widget.options = options;
        this.widget.zoom = zoom;
        this.widget.caret_color = caret;
        this.widget.goal = None;
        this.widget.said = None;
        this.widget.relayout();
        let ctx = &mut this.ctx;
        this.widget
            .say_selection(|action| ctx.submit_action::<EditorAction>(action));
        this.ctx.request_layout();
    }

    /// Changes how what is selected is set, from the Format menu.
    pub fn format(this: &mut WidgetMut<'_, Self>, format: Format) {
        let size = this.widget.options.default_size;
        this.widget.rich.format(format, size);
        this.widget.changed();
        this.ctx
            .submit_action::<EditorAction>(EditorAction::Changed(
                this.widget.rich.text.clone(),
                (this.widget.layout.width, this.widget.layout.height),
            ));
        let ctx = &mut this.ctx;
        this.widget
            .say_selection(|action| ctx.submit_action::<EditorAction>(action));
        this.ctx.request_layout();
    }

    /// Cuts, copies, pastes or selects all, from the Edit menu.
    pub fn clip(this: &mut WidgetMut<'_, Self>, clip: Clip) {
        let rich = &mut this.widget.rich;
        let before = rich.text.clone();
        match clip {
            Clip::Cut | Clip::Copy => {
                if let Some(copied) = rich.copy() {
                    this.ctx.set_clipboard(copied.text.clone());
                    COPIED.with(|kept| *kept.borrow_mut() = Some(copied));
                    if clip == Clip::Cut {
                        rich.delete(false);
                    }
                }
            }
            Clip::Paste => {
                if let Some(copied) = copied() {
                    rich.paste(&copied.text.clone(), Some(&copied));
                }
            }
            Clip::SelectAll => rich.select_all(),
        }
        if this.widget.rich.text != before {
            this.widget.changed();
            this.ctx
                .submit_action::<EditorAction>(EditorAction::Changed(
                    this.widget.rich.text.clone(),
                    (this.widget.layout.width, this.widget.layout.height),
                ));
            this.ctx.request_layout();
        }
        let ctx = &mut this.ctx;
        this.widget
            .say_selection(|action| ctx.submit_action::<EditorAction>(action));
        this.ctx.request_paint_only();
    }

    fn relayout(&mut self) {
        self.layout = set(&self.rich.text, &self.options);
        self.picture = picture(self.layout.clone());
    }

    fn changed(&mut self) {
        self.relayout();
    }

    /// Says what is selected, if that is not what was said last.
    fn say_selection(&mut self, submit: impl FnOnce(EditorAction)) {
        let now = (self.rich.selection(), self.rich.typing.clone());
        if self.said.as_ref() != Some(&now) {
            self.said = Some(now.clone());
            submit(EditorAction::Selected(now.0, now.1));
        }
    }

    /// The text's x, in points, where its widest line would begin: what
    /// its lines are drawn from.
    fn left(&self) -> f64 {
        0.0
    }

    fn view(&self) -> Affine {
        Affine::scale(self.zoom) * Affine::translate((self.left(), 0.0))
    }

    /// Moves the caret up or down a line, keeping to the x it had.
    fn vertical(&mut self, down: bool, extend: bool) {
        let (x, top, bottom) = caret_at(&self.layout, self.rich.focus);
        let goal = *self.goal.get_or_insert(x);
        let y = if down { bottom + 1.0 } else { top - 1.0 };
        let offset = if y < 0.0 {
            0
        } else if y > self.layout.height {
            self.rich.text.text.len()
        } else {
            offset_at(&self.layout, Point::new(goal, y))
        };
        let keep = self.goal;
        self.rich.move_to(offset, extend);
        self.goal = keep;
    }
}

impl Default for RichEditor {
    fn default() -> Self {
        Self::new()
    }
}

/// The display list a laid-out text is drawn from, in its own points.
fn picture(layout: Layout) -> (DisplayList, Extents) {
    let area = diagrand_model::Rect::new(0.0, 0.0, layout.width.max(1.0), layout.height.max(1.0));
    let mut items = Vec::new();
    layout_items(layout, Affine::IDENTITY, &mut items);
    let list = DisplayList {
        area: area.into(),
        items,
        omissions: Omissions::default(),
    };
    let extents = Extents::of(&list);
    (list, extents)
}

impl Widget for RichEditor {
    type Action = EditorAction;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn accepts_text_input(&self) -> bool {
        true
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let at = |ctx: &EventCtx<'_>, position| {
            let local = ctx.local_position(position);
            Point::new(local.x / self.zoom, local.y / self.zoom)
        };
        match event {
            PointerEvent::Down(down) => {
                ctx.request_focus();
                ctx.capture_pointer();
                let point = at(ctx, down.state.position);
                let offset = offset_at(&self.layout, point);
                match down.state.count {
                    2 => {
                        let word = self.rich.word_at(offset);
                        self.rich.move_to(word.start, false);
                        self.rich.move_to(word.end, true);
                    }
                    3.. => {
                        let paragraph = self
                            .rich
                            .text
                            .paragraph_at(offset)
                            .map_or(0..0, |paragraph| paragraph.range.clone());
                        let end = if self.rich.text.text[paragraph.clone()].ends_with('\n') {
                            paragraph.end - 1
                        } else {
                            paragraph.end
                        };
                        self.rich.move_to(paragraph.start, false);
                        self.rich.move_to(end, true);
                    }
                    _ => self.rich.move_to(offset, down.state.modifiers.shift()),
                }
                self.goal = None;
                self.say_selection(|action| ctx.submit_action::<EditorAction>(action));
                ctx.set_handled();
                ctx.request_paint_only();
            }
            PointerEvent::Move(moved) if ctx.is_active() => {
                let point = at(ctx, moved.current.position);
                self.rich.move_to(offset_at(&self.layout, point), true);
                self.goal = None;
                self.say_selection(|action| ctx.submit_action::<EditorAction>(action));
                ctx.request_paint_only();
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
        let before = self.rich.text.clone();
        match event {
            TextEvent::Keyboard(key) if key.state == KeyState::Down => {
                let shift = key.modifiers.shift();
                let primary = if cfg!(target_os = "macos") {
                    key.modifiers.meta()
                } else {
                    key.modifiers.ctrl()
                };
                // Words are moved by with Option on a Mac, Control elsewhere.
                let by_word = if cfg!(target_os = "macos") {
                    key.modifiers.alt()
                } else {
                    key.modifiers.ctrl()
                };
                let rich = &mut self.rich;
                let mut vertical = None;
                match &key.key {
                    Key::Named(NamedKey::Backspace) => rich.delete(false),
                    Key::Named(NamedKey::Delete) => rich.delete(true),
                    Key::Named(NamedKey::Enter) => rich.insert("\n"),
                    // Tab ends the typing, as Escape does, keeping the
                    // words (the owner's rule, 2 December 2026).
                    Key::Named(NamedKey::Escape | NamedKey::Tab) => {
                        ctx.submit_action::<EditorAction>(EditorAction::Cancelled);
                    }
                    Key::Named(NamedKey::ArrowLeft) => {
                        let range = rich.selection();
                        let to = if by_word {
                            rich.previous_word(rich.focus)
                        } else if !shift && !range.is_empty() {
                            range.start
                        } else {
                            rich.previous(rich.focus)
                        };
                        rich.move_to(to, shift);
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        let range = rich.selection();
                        let to = if by_word {
                            rich.next_word(rich.focus)
                        } else if !shift && !range.is_empty() {
                            range.end
                        } else {
                            rich.next(rich.focus)
                        };
                        rich.move_to(to, shift);
                    }
                    Key::Named(NamedKey::ArrowUp) => vertical = Some(false),
                    Key::Named(NamedKey::ArrowDown) => vertical = Some(true),
                    Key::Named(NamedKey::Home) => {
                        let start = rich
                            .text
                            .paragraph_at(rich.focus)
                            .map_or(0, |paragraph| paragraph.range.start);
                        rich.move_to(start, shift);
                    }
                    Key::Named(NamedKey::End) => {
                        let end = rich.text.paragraph_at(rich.focus).map_or(0, |paragraph| {
                            paragraph.range.end
                                - usize::from(
                                    rich.text.text[paragraph.range.clone()].ends_with('\n'),
                                )
                        });
                        rich.move_to(end, shift);
                    }
                    Key::Character(c) if primary && c.eq_ignore_ascii_case("a") => {
                        rich.select_all();
                    }
                    // Cut and copy are the words' while they are typed, not
                    // the shape's. Paste comes as `ClipboardPaste`, below.
                    Key::Character(c)
                        if primary
                            && (c.eq_ignore_ascii_case("c") || c.eq_ignore_ascii_case("x")) =>
                    {
                        if let Some(copied) = rich.copy() {
                            ctx.set_clipboard(copied.text.clone());
                            COPIED.with(|kept| *kept.borrow_mut() = Some(copied));
                            if c.eq_ignore_ascii_case("x") {
                                rich.delete(false);
                            }
                        }
                    }
                    // Anything else with the command key held is a command,
                    // for the menus.
                    Key::Character(_) if primary || key.modifiers.ctrl() => return,
                    Key::Character(c) => rich.insert(c),
                    _ => return,
                }
                match vertical {
                    Some(down) => self.vertical(down, shift),
                    None => self.goal = None,
                }
                ctx.set_handled();
            }
            TextEvent::Ime(Ime::Commit(words)) => {
                self.rich.insert(words);
                ctx.set_handled();
            }
            // What the system's clipboard held, read when the paste key was
            // pressed.
            TextEvent::ClipboardPaste(words) => {
                self.rich.paste(words, copied().as_ref());
                ctx.set_handled();
            }
            _ => return,
        }
        if self.rich.text != before {
            self.changed();
            ctx.submit_action::<EditorAction>(EditorAction::Changed(
                self.rich.text.clone(),
                (self.layout.width, self.layout.height),
            ));
            ctx.request_layout();
        }
        self.say_selection(|action| ctx.submit_action::<EditorAction>(action));
        ctx.request_paint_only();
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        // Room for the caret after the last character.
        let points = match axis {
            Axis::Horizontal => {
                self.options.max_width.unwrap_or(self.layout.width) + 2.0 / self.zoom
            }
            Axis::Vertical => self.layout.height,
        };
        Length::px(points * self.zoom)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {
        let (x, top, bottom) = caret_at(&self.layout, self.rich.focus);
        ctx.set_ime_area(Rect::new(x, top, x + 1.0, bottom).scale_from_origin(self.zoom));
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let view = self.view();
        // What is selected, line by line, behind the words.
        let range = self.rich.selection();
        if !range.is_empty() {
            for line in &self.layout.lines {
                let start = range.start.max(line.range.start);
                let end = range.end.min(line.range.end);
                if start >= end && !(line.range.is_empty() && range.contains(&line.range.start)) {
                    continue;
                }
                let (left, top, bottom) = caret_at(&self.layout, start);
                let right = if end >= line.range.end {
                    line.x + line.width + 4.0
                } else {
                    caret_at(&self.layout, end).0
                };
                painter
                    .fill(
                        view.transform_rect_bbox(Rect::new(
                            left,
                            top,
                            right.max(left + 2.0),
                            bottom,
                        )),
                        self.selection_color,
                    )
                    .draw();
            }
        }
        // All of the words show: the editor is as big as they are.
        let showing = Rect::new(-1.0e6, -1.0e6, 1.0e6, 1.0e6);
        replay(
            painter,
            &self.picture.0,
            &self.picture.1,
            view,
            showing,
            &mut self.images,
        );
        // The caret, where nothing is selected and the keys are here.
        if range.is_empty() && ctx.is_focus_target() {
            let (x, top, bottom) = caret_at(&self.layout, self.rich.focus);
            let line = Line::new((x, top), (x, bottom));
            painter
                .stroke(
                    view * line,
                    &xilem::masonry::kurbo::Stroke::new(1.0 / self.zoom),
                    self.caret_color,
                )
                .draw();
        }
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        CursorIcon::Text
    }

    fn accessibility_role(&self) -> Role {
        Role::MultilineTextInput
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_value(self.rich.text.text.clone());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_start(text: &str) -> Rich {
        let mut rich = Rich::new(AttributedText::plain(text));
        rich.move_to(0, false);
        rich
    }

    #[test]
    fn words_copied_here_are_pasted_with_their_styles() {
        let mut rich = at_start("a bold word");
        rich.move_to(2, false);
        rich.move_to(6, true);
        rich.format(Format::Bold, 16.0);
        // Nothing selected, nothing to copy.
        rich.move_to(1, false);
        assert_eq!(rich.copy(), None);
        // "bold w": four bold letters and two plain.
        rich.move_to(2, false);
        rich.move_to(8, true);
        let copied = rich.copy().unwrap();
        assert_eq!(copied.text, "bold w");
        assert_eq!(copied.styles.len(), 2, "{:?}", copied.styles);
        assert_eq!(copied.styles[0].0, 0..4);
        assert!(copied.styles[0].1.bold && !copied.styles[1].1.bold);

        // Pasted at the start, the copy keeps its bold.
        rich.move_to(0, false);
        rich.paste("bold w", Some(&copied));
        assert_eq!(rich.text.text, "bold wa bold word");
        assert!(rich.text.all(0..4, |a| a.bold));
        assert!(!rich.text.all(4..6, |a| a.bold));
        assert_eq!(rich.focus, 6);
        // Other words, from elsewhere, are set as typed words are, and
        // their line ends are made the document's.
        rich.move_to(rich.text.text.len(), false);
        rich.paste(" one\r\ntwo\rthree", Some(&copied));
        assert!(
            rich.text.text.ends_with("word one\ntwo\nthree"),
            "{:?}",
            rich.text.text
        );
        assert!(!rich.text.all(17..rich.text.text.len(), |a| a.bold));
        assert!(rich.text.is_consistent());
    }

    #[test]
    fn words_are_typed_deleted_and_moved_through() {
        let mut rich = Rich::new(AttributedText::plain("Save"));
        // All of it selected at first: typing replaces it.
        rich.insert("Keep");
        assert_eq!(rich.text.text, "Keep");
        rich.insert(" it");
        assert_eq!(rich.text.text, "Keep it");
        rich.delete(false);
        assert_eq!(rich.text.text, "Keep i");
        rich.move_to(0, false);
        rich.delete(true);
        assert_eq!(rich.text.text, "eep i");
        assert_eq!(rich.next_word(0), 3);
        assert_eq!(rich.previous_word(5), 4);
        assert_eq!(rich.word_at(1), 0..3);
        // Past the ends nothing happens.
        rich.move_to(0, false);
        rich.delete(false);
        assert_eq!(rich.text.text, "eep i");
    }

    #[test]
    fn words_deleted_to_nothing_and_typed_again_keep_their_style() {
        // White bold words, as a Dark shape's are.
        let white = CharacterAttributes {
            color: Some(diagrand_text::attributed::Color {
                red: 1.0,
                green: 1.0,
                blue: 1.0,
                alpha: 1.0,
                space: diagrand_text::attributed::ColorSpace::Srgb,
            }),
            font: Some("HelveticaNeue-Bold".to_owned()),
            ..CharacterAttributes::default()
        };
        let mut rich = Rich::new(AttributedText::uniform(
            "Go",
            white.clone(),
            diagrand_text::attributed::ParagraphAttributes::default(),
        ));
        rich.move_to(2, false);
        rich.delete(false);
        rich.delete(false);
        assert!(rich.text.text.is_empty());
        rich.insert("Stop");
        assert_eq!(rich.text.style_at(0).color, white.color);
        assert_eq!(rich.text.style_at(0).font, white.font);
        // Selected whole and deleted, the same.
        rich.select_all();
        rich.delete(false);
        rich.insert("X");
        assert_eq!(rich.text.style_at(0).color, white.color);
    }

    #[test]
    fn a_style_is_given_to_what_is_selected_or_typed_next() {
        let mut rich = at_start("a bold word");
        rich.move_to(2, false);
        rich.move_to(6, true);
        rich.format(Format::Bold, 16.0);
        assert!(rich.text.all(2..6, |a| a.bold));
        assert!(!rich.text.all(0..2, |a| a.bold));
        // Again, it is taken off.
        rich.format(Format::Bold, 16.0);
        assert!(!rich.text.all(2..6, |a| a.bold));
        // With nothing selected, what is typed next has it.
        rich.move_to(rich.text.text.len(), false);
        rich.format(Format::Italic, 16.0);
        rich.insert("!");
        let last = rich.text.text.len() - 1;
        assert!(rich.text.attributes_at(last).unwrap().italic);
        assert!(!rich.text.attributes_at(0).unwrap().italic);
        // Sizes step through the menu's.
        rich.select_all();
        rich.format(Format::Bigger, 16.0);
        assert_eq!(rich.text.attributes_at(0).unwrap().size, Some(18.0));
        rich.format(Format::Smaller, 16.0);
        rich.format(Format::Smaller, 16.0);
        assert_eq!(rich.text.attributes_at(0).unwrap().size, Some(14.0));
        // Bold that is in the name of the font is taken out of it.
        let mut named = at_start("named");
        named
            .text
            .restyle(0..5, |a| a.font = Some("HelveticaNeue-Bold".into()));
        named.select_all();
        named.format(Format::Bold, 16.0);
        assert_eq!(
            named.text.attributes_at(0).unwrap().font.as_deref(),
            Some("HelveticaNeue")
        );
    }

    #[test]
    fn a_caret_stands_between_characters_and_a_point_finds_one() {
        let text = AttributedText::plain("Save the\nrecord");
        let layout = set(&text, &LayoutOptions::default());
        let (start, top, bottom) = caret_at(&layout, 0);
        let (later, ..) = caret_at(&layout, 4);
        assert!(later > start && bottom > top);
        // The second line is lower.
        let (_, second, _) = caret_at(&layout, 10);
        assert!(second >= bottom - 0.01);
        // A point at the caret's place finds it again; one far to the right
        // of the first line finds its end, not the break after it.
        assert_eq!(
            offset_at(&layout, Point::new(later, (top + bottom) / 2.0)),
            4
        );
        assert_eq!(
            offset_at(&layout, Point::new(10_000.0, (top + bottom) / 2.0)),
            8
        );
        assert_eq!(offset_at(&layout, Point::new(-50.0, second + 1.0)), 9);
    }
}
