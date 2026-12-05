//! The rows the panels of a window are built of.
//!
//! A panel is a column as wide as its panel and no wider: it scrolls up
//! and down and never sideways, and each row in it is given the panel's
//! width to share out. Rows that once ran off the side of their panel were
//! rows of things at their own widths, in a column that let them be as
//! wide as they liked.

use xilem::masonry::core::ArcStr;
use xilem::masonry::widgets::Button;
use xilem::view::FlexSequence;

use super::*;
use diagrand_ui_kit::Choice;
use diagrand_ui_kit::command::Words;

/// The room between the things in a row, and between rows that belong
/// together, in pixels.
pub(crate) const GAP: f64 = 4.0;

/// The room between one group of rows and the next.
pub(crate) const BETWEEN: f64 = 12.0;

/// The room round the edge of a panel.
const EDGE: f64 = 8.0;

/// How wide the name at the start of a row is.
pub(crate) const NAMED: f64 = 56.0;

/// How many squares of color go across a row.
pub(crate) const SQUARES_ACROSS: usize = 11;

/// How big words are in the window: smaller than the toolkit has them,
/// as a program with many controls to a panel wants them.
pub(crate) const TEXT: f32 = 13.0;

/// Words, at the size the window has them. Every label in the window is
/// one of these, so that all are of a size.
pub(crate) fn label(text: impl Into<ArcStr>) -> xilem::view::Label {
    xilem::view::label(text).text_size(TEXT)
}

/// The title of a part of a panel: its words in bold.
pub(crate) fn heading(text: &str) -> xilem::view::Label {
    label(text.to_owned()).weight(xilem::FontWeight::BOLD)
}

/// No words, shared: a button with none, of which a panel of colors has
/// dozens made again for every drawing, then allocates nothing for them.
fn no_words() -> ArcStr {
    static NONE: std::sync::LazyLock<ArcStr> = std::sync::LazyLock::new(|| "".into());
    NONE.clone()
}

/// A button with words on it, at the window's size.
pub(crate) fn text_button<T, F>(
    text: T,
    callback: F,
) -> impl WidgetView<App, Widget = Button> + use<T, F>
where
    T: Into<ArcStr>,
    F: Fn(&mut App) + Send + Sync + 'static,
{
    xilem::view::button(label(text), callback)
}

/// A button with a picture on it and no words. `says` is what it does:
/// shown beside it while the pointer rests there, and told to whoever
/// cannot see the picture. One that is the one of several in force is
/// dark, with its picture light.
pub(crate) fn icon_button<F>(
    glyph: &std::sync::Arc<Glyph>,
    says: &str,
    chosen: bool,
    callback: F,
) -> impl WidgetView<App> + use<F>
where
    F: Fn(&mut App) + Send + Sync + 'static,
{
    icon_button_if(glyph, says, chosen, true, callback)
}

/// The same, dimmed and not to be pressed where `enabled` says what it
/// does cannot be done now.
pub(crate) fn icon_button_if<F>(
    glyph: &std::sync::Arc<Glyph>,
    says: &str,
    chosen: bool,
    enabled: bool,
    callback: F,
) -> impl WidgetView<App> + use<F>
where
    F: Fn(&mut App) + Send + Sync + 'static,
{
    let (ink, behind) = match (enabled, chosen) {
        (false, _) => (colors::DIM, colors::CONTROL),
        (true, true) => (colors::ON_STRONG, colors::STRONG),
        (true, false) => (colors::TEXT, colors::CONTROL),
    };
    tooltip(
        xilem::view::button(icon(glyph.clone(), ink, says), callback)
            .disabled(!enabled)
            .background_color(behind)
            .padding(Length::const_px(4.0)),
        says,
    )
    .colors(TooltipColors::LIGHT)
}

/// One of the window's pictures, as `icons.rs` keeps them.
pub(crate) type Picture = &'static std::sync::LazyLock<std::sync::Arc<Glyph>>;

/// How big the picture of one of several set close together is.
const SEGMENT: f64 = 16.0;

/// One of several things, chosen by pressing its picture: the pictures
/// side by side and close set, the one in force dark, as the tool in hand
/// is in the toolbar, and none dark where what it is about has several
/// (`chosen` is then `None`). Each has the words that say what it does and
/// the command it runs. OmniGraffle's inspector has these where ours had
/// pop-up lists (the owner's wish, 5 December 2026).
pub(crate) fn segments(
    id: WindowId,
    options: Vec<(Picture, &str, Command)>,
    chosen: Option<usize>,
) -> impl WidgetView<App> + use<> {
    let buttons: Vec<_> = options
        .into_iter()
        .enumerate()
        .map(|(index, (glyph, says, command))| {
            let (ink, behind) = if chosen == Some(index) {
                (colors::ON_STRONG, colors::STRONG)
            } else {
                (colors::TEXT, colors::CONTROL)
            };
            tooltip(
                xilem::view::button(
                    icon((**glyph).clone(), ink, says).side(SEGMENT),
                    move |app: &mut App| app.run(id, command),
                )
                .background_color(behind)
                .padding(Length::const_px(2.0)),
                says,
            )
            .colors(TooltipColors::LIGHT)
        })
        .collect();
    flex_row(buttons).gap(Length::const_px(1.0))
}

/// One of several values for a property, chosen by pressing its picture:
/// each with the words that say what it is and the value as `diagrand set`
/// takes it. `now` is the value in force, or `None` where what is
/// selected has several.
pub(crate) fn icon_choice(
    id: WindowId,
    name: &'static str,
    now: Option<&str>,
    options: &[(Picture, &'static str, &'static str)],
) -> impl WidgetView<App> + use<> {
    let chosen = options.iter().position(|(_, _, value)| now == Some(*value));
    let options = options
        .iter()
        .map(|(glyph, says, value)| (*glyph, *says, Command::Set(name, Setting::To(value))))
        .collect();
    segments(id, options, chosen)
}

/// A button with a picture on it that runs a command in a window, dimmed
/// where `enabled` says the command would not work now.
pub(crate) fn command_icon_if(
    id: WindowId,
    glyph: Picture,
    says: &str,
    command: Command,
    enabled: bool,
) -> impl WidgetView<App> + use<> {
    icon_button_if(glyph, says, false, enabled, move |app: &mut App| {
        app.run(id, command);
    })
}

/// Two numbers side by side, each named by a picture in place of a
/// letter: the picture, then its field filling what room it has, twice
/// over. `says` is what each picture stands for, shown when the pointer
/// rests on it.
pub(crate) fn pictured_row<A, B>(
    first: (Picture, &str, A),
    second: (Picture, &str, B),
) -> impl WidgetView<App> + use<A, B>
where
    A: WidgetView<App>,
    B: WidgetView<App>,
{
    let picture = |glyph: Picture, says: &str| {
        tooltip(icon((**glyph).clone(), colors::TEXT, says).side(18.0), says)
            .colors(TooltipColors::LIGHT)
    };
    flex_row((
        picture(first.0, first.1),
        first.2.flex(1.0),
        picture(second.0, second.1),
        second.2.flex(1.0),
    ))
    .gap(Length::const_px(GAP))
}

/// A small button with a picture on it, for a row of a list, which it
/// does not make taller: a "+" beside a canvas's name.
pub(crate) fn small_icon_button<F>(
    glyph: &std::sync::Arc<Glyph>,
    says: &str,
    callback: F,
) -> impl WidgetView<App> + use<F>
where
    F: Fn(&mut App) + Send + Sync + 'static,
{
    tooltip(
        xilem::view::button(icon(glyph.clone(), colors::TEXT, says).side(12.0), callback)
            .background_color(colors::CONTROL)
            .padding(Length::const_px(1.0)),
        says,
    )
    .colors(TooltipColors::LIGHT)
}

/// A row of a list that can be chosen: flat, its words at the left, and
/// when it is the one chosen, on a band of grey. `mark` is a small
/// picture before the words, if the row has one; `strong` has the words
/// in bold.
pub(crate) fn tree_row<F>(
    mark: Option<&std::sync::Arc<Glyph>>,
    text: String,
    chosen: bool,
    strong: bool,
    callback: F,
) -> impl WidgetView<App> + use<F>
where
    F: Fn(&mut App) + Send + Sync + 'static,
{
    let behind = if chosen {
        colors::CHOSEN
    } else {
        colors::PANEL
    };
    // Its words take the room there is, and end in "…" where they do not
    // all fit (the owner's wish, 4 December 2026).
    let words = diagrand_ui_kit::elided_label(text, TEXT, colors::TEXT).bold(strong);
    xilem::view::button(
        flex_row((
            mark.map(|mark| icon(mark.clone(), colors::DIM, "").side(11.0)),
            words.flex(1.0),
        ))
        .gap(Length::const_px(4.0)),
        callback,
    )
    .background_color(behind)
    .border_color(xilem::Color::TRANSPARENT)
    // Nothing above or below its words: the rows of a list close together
    // (the owner's wish, 4 December 2026: the gap between the words of one
    // row and the next 40% of what it was).
    .padding(xilem::masonry::properties::Padding::from_vh(
        Length::const_px(0.0),
        Length::const_px(3.0),
    ))
}

/// A small picture that is pressed to switch something on or off: dark
/// when it is on and pale when it is off, with no edge round it. `says`
/// is what pressing it will do.
pub(crate) fn icon_toggle<F>(
    glyph: &std::sync::Arc<Glyph>,
    says: &str,
    on: bool,
    callback: F,
) -> impl WidgetView<App> + use<F>
where
    F: Fn(&mut App) + Send + Sync + 'static,
{
    let ink = if on { colors::TEXT } else { colors::DIM };
    tooltip(
        xilem::view::button(icon(glyph.clone(), ink, says).side(15.0), callback)
            .background_color(colors::PANEL)
            .border_color(xilem::Color::TRANSPARENT)
            .padding(Length::const_px(1.0)),
        says,
    )
    .colors(TooltipColors::LIGHT)
}

/// A part of a panel that folds: a line to part it from the last, its
/// title with a mark that says whether it is open, and under that its
/// rows when it is. Pressing the title folds it away or opens it again
/// ([`Command::Fold`]); which are folded is the window's to remember.
pub(crate) fn folding<Seq>(
    win: &Win,
    title: &'static str,
    rows: Seq,
) -> impl WidgetView<App> + use<Seq>
where
    Seq: FlexSequence<App, ()>,
{
    folding_with(win, title, None::<xilem::view::Label>, rows)
}

/// A part as [`folding`] makes it, with something more beside its title,
/// at the right: a checkbox that turns the whole thing on or off, say,
/// which is there whether the part is folded or not.
pub(crate) fn folding_with<Seq, V>(
    win: &Win,
    title: &'static str,
    beside: Option<V>,
    rows: Seq,
) -> impl WidgetView<App> + use<Seq, V>
where
    Seq: FlexSequence<App, ()>,
    V: WidgetView<App>,
{
    // Every part is in the list of them, which tests fold by.
    debug_assert!(
        crate::inspector::PARTS.contains(&title),
        "{title} is not in inspector::PARTS"
    );
    let id = win.id;
    let folded = win.folded.contains(title);
    let mark: &std::sync::Arc<Glyph> = if folded {
        &icons::FOLDED
    } else {
        &icons::UNFOLDED
    };
    let head = xilem::view::button(
        flex_row((
            icon(mark.clone(), colors::DIM, "").side(12.0),
            heading(title),
        ))
        .gap(Length::const_px(3.0)),
        move |app: &mut App| app.run(id, Command::Fold(title)),
    )
    .background_color(colors::PANEL)
    .border_color(xilem::Color::TRANSPARENT)
    .padding(Length::const_px(1.0));
    flex_col((
        edge_across(),
        flex_row((head, xilem::view::FlexSpacer::Flex(1.0), beside)),
        (!folded).then(|| group(rows)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::const_px(BETWEEN / 2.0))
}

/// A line across, a pixel thick, between two parts of the window.
pub(crate) fn edge_across() -> impl WidgetView<App> + use<> {
    sized_box(flex_row(()))
        .fixed_height(Length::const_px(1.0))
        .background_color(colors::EDGE)
}

/// A line down, a pixel thick, between two parts of the window.
pub(crate) fn edge_down() -> impl WidgetView<App> + use<> {
    sized_box(flex_col(()))
        .fixed_width(Length::const_px(1.0))
        .background_color(colors::EDGE)
}

/// A panel so many pixels wide: rows one under another, each as wide as
/// the panel, scrolling up and down when there are too many to show.
/// The room a row of a [`panel`] of a width has: the width less the
/// column's margins and its padding, one of each at each side.
pub(crate) const fn room(width: f64) -> f64 {
    width - 4.0 * EDGE
}

pub(crate) fn panel<Seq>(rows: Seq, width: f64) -> impl WidgetView<App> + use<Seq>
where
    Seq: FlexSequence<App, ()>,
{
    panel_on(rows, width, colors::PANEL)
}

/// A panel as [`panel`], on a ground of another color: what is found
/// wrong on a canvas is on the pale yellow of the band for errors.
pub(crate) fn panel_on<Seq>(
    rows: Seq,
    width: f64,
    ground: xilem::Color,
) -> impl WidgetView<App> + use<Seq>
where
    Seq: FlexSequence<App, ()>,
{
    // The column is given its width outright. Left to find it, a column
    // is as wide as the widest thing in it would like to be, and every
    // row is then stretched to that, off the side of the panel.
    let column = sized_box(
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(BETWEEN)),
    )
    .fixed_width(Length::const_px(width - 2.0 * EDGE))
    .padding(Length::const_px(EDGE));
    sized_box(portal(column).constrain_horizontal(true))
        .fixed_width(Length::const_px(width))
        .background_color(ground)
}

/// A panel as [`panel`], its rows given all its width but `left` at the
/// left and `right` at the right: the sidebar, whose list reaches nearly
/// to the scroll bar (the owner's wish, 4 December 2026).
pub(crate) fn panel_within<Seq>(
    rows: Seq,
    width: f64,
    left: f64,
    right: f64,
) -> impl WidgetView<App> + use<Seq>
where
    Seq: FlexSequence<App, ()>,
{
    let column = sized_box(
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(BETWEEN)),
    )
    .fixed_width(Length::const_px(width))
    .padding(xilem::masonry::properties::Padding {
        top: Length::const_px(EDGE),
        bottom: Length::const_px(EDGE),
        left: Length::const_px(left),
        right: Length::const_px(right),
    });
    sized_box(portal(column).constrain_horizontal(true))
        .fixed_width(Length::const_px(width))
        .background_color(colors::PANEL)
}

/// Rows that belong together, close under one another.
pub(crate) fn group<Seq>(rows: Seq) -> impl WidgetView<App> + use<Seq>
where
    Seq: FlexSequence<App, ()>,
{
    flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(GAP))
}

/// Things side by side, each as wide as it is.
pub(crate) fn row<Seq>(things: Seq) -> impl WidgetView<App> + use<Seq>
where
    Seq: FlexSequence<App, ()>,
{
    flex_row(things).gap(Length::const_px(GAP))
}

/// A row that begins with a name, in a column of its own so that what
/// follows the names lines up, and gives what follows the rest of the row.
pub(crate) fn named<V>(name: &str, control: V) -> impl WidgetView<App> + use<V>
where
    V: WidgetView<App>,
{
    flex_row((
        // Set at the right of its column, against what it names (the
        // owner's wish, 3 December 2026).
        sized_box(label(name.to_owned()).text_alignment(xilem::TextAlign::End))
            .fixed_width(Length::const_px(NAMED)),
        control.flex(1.0),
    ))
    .gap(Length::const_px(GAP))
}

/// The same, the name's column as wide as said: for short names beside
/// wide controls.
pub(crate) fn named_in<V>(name: &str, width: f64, control: V) -> impl WidgetView<App> + use<V>
where
    V: WidgetView<App>,
{
    flex_row((
        sized_box(label(name.to_owned()).text_alignment(xilem::TextAlign::End))
            .fixed_width(Length::const_px(width)),
        control.flex(1.0),
    ))
    .gap(Length::const_px(GAP))
}

/// A button that runs a command in a window.
pub(crate) fn command_button(
    id: WindowId,
    title: &str,
    command: Command,
) -> impl WidgetView<App> + use<> {
    text_button(title.to_owned(), move |app: &mut App| app.run(id, command))
}

/// One of several values for a property, chosen from a pop-up list of
/// them, which shows the one in force, or "Mixed" where what it is about
/// has several (`now` is then `None`).
pub(crate) fn choice(
    id: WindowId,
    name: &'static str,
    now: Option<&str>,
    options: &[(&'static str, &'static str)],
) -> impl WidgetView<App> + use<> {
    let chosen = options.iter().position(|(_, value)| now == Some(*value));
    let choices = options
        .iter()
        .map(|(title, value)| (*title, Command::Set(name, Setting::To(value))))
        .collect();
    pick(id, choices, chosen).label(name)
}

/// One of several things, chosen from a pop-up list: each with the words
/// it is shown by and the command it runs. A row of buttons would take the
/// width of the panel; a list takes no more than its words.
pub(crate) fn pick(
    id: WindowId,
    options: Vec<(impl Into<Words>, Command)>,
    chosen: Option<usize>,
) -> diagrand_ui_kit::PopupView<App, impl Fn(&mut App, usize) + Send + Sync + 'static> {
    let (choices, commands): (Vec<Choice>, Vec<Command>) = options
        .into_iter()
        .map(|(title, command)| (Choice::item(title), command))
        .unzip();
    popup_list(choices, chosen, move |app: &mut App, index| {
        if let Some(command) = commands.get(index) {
            app.run(id, *command);
        }
    })
}

/// Squares of color to pick one from, so many to a row: a press on one
/// runs the command `to` makes of its color.
pub(crate) fn squares(
    id: WindowId,
    colors: &[[u8; 4]],
    to: fn([u8; 4]) -> Command,
) -> impl WidgetView<App> + use<> {
    let rows: Vec<_> = colors
        .chunks(SQUARES_ACROSS)
        .map(|across| {
            let squares: Vec<_> = across
                .iter()
                .map(|&[red, green, blue, alpha]| {
                    // What the color is called, for whoever cannot tell
                    // colors apart (the owner's wish, 2 December 2026),
                    // and exactly, as it would be typed.
                    let says = format!(
                        "{} (#{red:02X}{green:02X}{blue:02X})",
                        diagrand_engine::colors::color_name([red, green, blue])
                    );
                    tooltip(
                        sized_box(
                            text_button(no_words(), move |app: &mut App| {
                                app.run(id, to([red, green, blue, alpha]));
                            })
                            .background_color(xilem::Color::from_rgba8(red, green, blue, alpha)),
                        )
                        .fixed_width(Length::const_px(SWATCH))
                        .fixed_height(Length::const_px(SWATCH)),
                        says,
                    )
                    .colors(TooltipColors::LIGHT)
                })
                .collect();
            flex_row(squares).gap(Length::const_px(3.0))
        })
        .collect();
    flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::const_px(3.0))
}

/// A field to type a name or a value into, for whatever `name` stands
/// for. It shows `now`, or while it is being typed in what has been typed;
/// Return, or leaving the field, makes of that what the window makes of
/// the name ([`Win::set_as_typed`]). It is wrapped so that the window knows
/// when it has the keys, and no key then runs a command by itself.
pub(crate) fn typed_field(
    win: &Win,
    name: &'static str,
    now: String,
    width: f64,
) -> impl WidgetView<App> + use<> {
    typed_field_saying(win, name, now, width, "")
}

/// A field as [`typed_field`], which when it is empty shows `placeholder`
/// in grey: "Mixed" where what it is about has no one value.
pub(crate) fn typed_field_saying(
    win: &Win,
    name: &'static str,
    now: String,
    width: f64,
    placeholder: &'static str,
) -> impl WidgetView<App> + use<> {
    sized_box(field_of(win, name, now, placeholder, false)).fixed_width(Length::const_px(width))
}

/// A field as [`typed_field`], as wide as the room it is given.
pub(crate) fn typed_field_stretched(
    win: &Win,
    name: &'static str,
    now: String,
    placeholder: &'static str,
) -> impl WidgetView<App> + use<> {
    field_of(win, name, now, placeholder, false)
}

/// A field of several lines, as wide as the room it is given, in which
/// Return begins a new line: what is typed is given when the field loses
/// the keys (to a press elsewhere, or Tab). For a note.
pub(crate) fn lines_field(
    win: &Win,
    name: &'static str,
    now: String,
) -> impl WidgetView<App> + use<> {
    field_of(win, name, now, "", true)
}

/// A field for a number, as wide as the room it is given, with a stepper
/// beside it that makes the number `step` more or less (the owner's
/// design, 3 December 2026).
/// What a step of it runs is `to` of the name and the step: a property
/// of what is selected is stepped by `Command::Set`, anything else the
/// window keeps by `Command::StepTyped`.
pub(crate) fn stepped_field(
    win: &Win,
    name: &'static str,
    now: String,
    placeholder: &'static str,
    step: f64,
    to: fn(&'static str, f64) -> Command,
) -> impl WidgetView<App> + use<> {
    let id = win.id;
    flex_row((
        field_of(win, name, now, placeholder, false).flex(1.0),
        stepper(move |app: &mut App, up: bool| {
            let by = if up { step } else { -step };
            app.run(id, to(name, by));
        }),
    ))
    .gap(Length::const_px(2.0))
}

/// The field itself, of no set width, wrapped so that the window knows
/// when it has the keys.
fn field_of(
    win: &Win,
    name: &'static str,
    now: String,
    placeholder: &'static str,
    several_lines: bool,
) -> impl WidgetView<App> + use<> {
    let id = win.id;
    let shown = match &win.keys {
        Keys::Field(Field {
            name: typed_in,
            draft: Some(draft),
        }) if *typed_in == name => draft.clone(),
        _ => now,
    };
    let typed = move |app: &mut App, text: String| {
        if let Some(win) = app.win(id) {
            win.field_typed(name, text);
        }
    };
    let entered = move |app: &mut App, text: String| {
        if let Some(win) = app.win(id) {
            win.field_entered(name, &text);
        }
    };
    // Escape, which the field keeps for itself: a name being typed in the
    // sidebar is left as it was (the owner's word, 4 December 2026).
    let cancelled = move |app: &mut App, _: String| {
        if let Some(win) = app.win(id)
            && win.renaming.is_some_and(|what| what.field() == name)
        {
            win.run(Command::CancelRename);
        }
        // Escape in the sidebar's search empties it.
        if name == WindowSetting::Search.name()
            && let Some(win) = app.win(id)
        {
            win.search.clear();
            win.field_typed(name, String::new());
        }
    };
    let focus = move |app: &mut App, inside: bool| {
        if let Some(win) = app.win(id) {
            win.field_focus(name, inside);
        }
    };
    focus_watch(
        text_input(shown, typed)
            .text_size(TEXT)
            .placeholder(placeholder)
            .insert_newline(if several_lines {
                xilem::InsertNewline::OnEnter
            } else {
                xilem::InsertNewline::Never
            })
            .on_enter(entered)
            .on_cancel(cancelled),
        focus,
    )
    // Known by its name, to a screen reader and to a test.
    .label(name)
}

/// A row of a table of four columns: a letter set at the right of its
/// column, then what it names filling its own, twice over. Geometry's X
/// and Y, and W and H, are two such rows (the owner's design,
/// 3 December 2026).
pub(crate) fn table_row<A, B>(
    first: (&'static str, A),
    second: (&'static str, B),
) -> impl WidgetView<App> + use<A, B>
where
    A: WidgetView<App>,
    B: WidgetView<App>,
{
    let letter = |text: &'static str| {
        sized_box(label(text).text_alignment(xilem::TextAlign::End))
            .fixed_width(Length::const_px(LETTER))
    };
    flex_row((
        letter(first.0),
        first.1.flex(1.0),
        letter(second.0),
        second.1.flex(1.0),
    ))
    .gap(Length::const_px(GAP))
}

/// How wide the column of a letter that names a number is, in a table.
const LETTER: f64 = 12.0;
