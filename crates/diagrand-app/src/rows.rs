//! The rows the panels of a window are built of.
//!
//! A panel is a column as wide as its panel and no wider: it scrolls up
//! and down and never sideways, and each row in it is given the panel's
//! width to share out. Rows that once ran off the side of their panel were
//! rows of things at their own widths, in a column that let them be as
//! wide as they liked.

use xilem::view::FlexSequence;

use super::*;

/// The room between the things in a row, and between rows that belong
/// together, in pixels.
const GAP: f64 = 4.0;

/// The room between one group of rows and the next.
const BETWEEN: f64 = 12.0;

/// The room round the edge of a panel.
const EDGE: f64 = 8.0;

/// How wide the name at the start of a row is.
const NAMED: f64 = 56.0;

/// How many squares of colour go across a row.
pub(crate) const SQUARES_ACROSS: usize = 11;

/// A panel so many pixels wide: rows one under another, each as wide as
/// the panel, scrolling up and down when there are too many to show.
pub(crate) fn panel<Seq>(rows: Seq, width: f64) -> impl WidgetView<App> + use<Seq>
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
    sized_box(portal(column).constrain_horizontal(true)).fixed_width(Length::const_px(width))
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

/// Things side by side that share the width of their row between them, so
/// that however many there are they do not run off the side.
pub(crate) fn sharing<V>(things: Vec<V>) -> impl WidgetView<App> + use<V>
where
    V: WidgetView<App>,
{
    let shares: Vec<_> = things.into_iter().map(|thing| thing.flex(1.0)).collect();
    flex_row(shares).gap(Length::const_px(GAP))
}

/// A row that begins with a name, in a column of its own so that what
/// follows the names lines up, and gives what follows the rest of the row.
pub(crate) fn named<V>(name: &str, control: V) -> impl WidgetView<App> + use<V>
where
    V: WidgetView<App>,
{
    flex_row((
        sized_box(label(name.to_owned())).fixed_width(Length::const_px(NAMED)),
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

/// One of several values of a property: a button for each, sharing the
/// row, the one that is so now marked.
pub(crate) fn choice(
    id: WindowId,
    name: &'static str,
    now: Option<&str>,
    options: &[(&str, &'static str)],
) -> impl WidgetView<App> + use<> {
    let buttons: Vec<_> = options
        .iter()
        .map(|(title, value)| {
            let mark = if now == Some(*value) { "▸ " } else { "" };
            command_button(
                id,
                &format!("{mark}{title}"),
                Command::Set(name, Setting::To(value)),
            )
        })
        .collect();
    sharing(buttons)
}

/// Squares of colour to pick one from for a property, so many to a row.
pub(crate) fn squares(
    id: WindowId,
    name: &'static str,
    colours: &[[u8; 4]],
) -> impl WidgetView<App> + use<> {
    let rows: Vec<_> = colours
        .chunks(SQUARES_ACROSS)
        .map(|across| {
            let squares: Vec<_> = across
                .iter()
                .map(|&[red, green, blue, alpha]| {
                    sized_box(
                        text_button(String::new(), move |app: &mut App| {
                            let colour = Setting::Color([red, green, blue, alpha]);
                            app.run(id, Command::Set(name, colour));
                        })
                        .background_color(xilem::Color::from_rgba8(red, green, blue, alpha)),
                    )
                    .fixed_width(Length::const_px(SWATCH))
                    .fixed_height(Length::const_px(SWATCH))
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
    let focus = move |app: &mut App, inside: bool| {
        if let Some(win) = app.win(id) {
            win.field_focus(name, inside);
        }
    };
    focus_watch(
        sized_box(text_input(shown, typed).on_enter(entered)).fixed_width(Length::const_px(width)),
        focus,
    )
}
