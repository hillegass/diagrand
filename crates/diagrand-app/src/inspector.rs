//! The panel down the right of a window: how what is selected is drawn,
//! and the means to change it.

use super::*;

/// The panel that says how what is selected is drawn, and changes it: its
/// fill, its stroke, its line, its words. Each thing in it runs
/// [`Command::Set`], which is the engine's `set` by another road.
pub(crate) fn inspector(win: &Win, open: &Open) -> impl WidgetView<App> + use<> {
    let id = win.id;
    // What it says is what the window shows: a colour being tried in the
    // picker is the colour its field and its picker show.
    let canvas = &open.shown().canvases[open.canvas];
    let selected: Vec<&Graphic> = open
        .selection
        .iter()
        .filter_map(|id| canvas.find(*id))
        .collect();
    // What a property is now: for the first of what is selected that has
    // it.
    let read = |name: &str| -> Option<String> {
        let property = properties::find(name)?;
        selected.iter().find_map(|graphic| property.read(graphic))
    };
    let set = move |title: String, name: &'static str, to: Setting| {
        text_button(title, move |app: &mut App| {
            app.run(id, Command::Set(name, to));
        })
    };
    // One of several, the one it is now marked.
    let choice = |name: &'static str, options: &[(&str, &'static str)]| {
        let now = read(name);
        let buttons: Vec<_> = options
            .iter()
            .map(|(title, value)| {
                let mark = if now.as_deref() == Some(*value) {
                    "▸ "
                } else {
                    ""
                };
                set(format!("{mark}{title}"), name, Setting::To(value))
            })
            .collect();
        flex_row(buttons).gap(Length::const_px(4.0))
    };
    // A field to type a value into, for a property of what is selected.
    let field = |name: &'static str, width: f64| {
        typed_field(win, name, read(name).unwrap_or_default(), width)
    };
    // Colours to pick from: the same few always, then those the document
    // uses already, and a field for any other, as #RRGGBB.
    let square = move |name: &'static str, [red, green, blue, alpha]: [u8; 4]| {
        sized_box(
            text_button(String::new(), move |app: &mut App| {
                let colour = Setting::Color([red, green, blue, alpha]);
                app.run(id, Command::Set(name, colour));
            })
            .background_color(xilem::Color::from_rgba8(red, green, blue, alpha)),
        )
        .fixed_width(Length::const_px(SWATCH))
        .fixed_height(Length::const_px(SWATCH))
    };
    let colours = |name: &'static str| {
        let always: Vec<_> = SWATCHES
            .into_iter()
            .filter_map(rgba)
            .map(|colour| square(name, colour))
            .collect();
        let used: Vec<_> = open
            .colours
            .iter()
            .map(|colour| square(name, *colour))
            .collect();
        let used = (!used.is_empty()).then(|| flex_row(used).gap(Length::const_px(3.0)));
        // The picker for this colour, when it is the one open.
        let open_here = win.picking == Some(name);
        let now = read(name)
            .as_deref()
            .and_then(rgba)
            .unwrap_or([0, 0, 0, 255]);
        let picker = open_here.then(|| {
            color_picker(now, move |app: &mut App, rgba, done| {
                if let Some(win) = app.win(id) {
                    win.picked(name, rgba, done);
                }
            })
        });
        let mark = if open_here { "▸ " } else { "" };
        flex_col((
            flex_row(always).gap(Length::const_px(3.0)),
            used,
            flex_row((
                field(name, 110.0),
                text_button(format!("{mark}Pick…"), move |app: &mut App| {
                    app.run(id, Command::Pick(name));
                }),
            ))
            .gap(Length::const_px(4.0)),
            picker,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::const_px(4.0))
    };
    // A number: a field to type it into, a button to make it less and one
    // to make it more.
    let number = |title: &str, name: &'static str, step: f64| {
        read(name).map(|_| {
            flex_row((
                label(title.to_owned()),
                field(name, 64.0),
                set("−".to_owned(), name, Setting::Step(-step)),
                set("+".to_owned(), name, Setting::Step(step)),
            ))
            .gap(Length::const_px(4.0))
        })
    };
    // Two numbers side by side, each with its name.
    let pair = |first: (&str, &'static str), second: (&str, &'static str)| {
        flex_row((
            label(first.0.to_owned()),
            field(first.1, 72.0),
            label(second.0.to_owned()),
            field(second.1, 72.0),
        ))
        .gap(Length::const_px(4.0))
    };
    let what = match selected.as_slice() {
        [] => "Nothing is selected".to_owned(),
        [one] => {
            let kind = match &one.kind {
                GraphicKind::Line(_) => "Line",
                GraphicKind::Group(_) => "Group",
                GraphicKind::Table(_) => "Table",
                GraphicKind::Shape(shape) if shape.label_of.is_some() => "Label",
                _ => "Shape",
            };
            format!("{kind} #{}", one.id)
        }
        several => format!("{} objects", several.len()),
    };
    let has = |name: &str| read(name).is_some();
    let place = has("width").then(|| {
        flex_col((
            pair(("X", "x"), ("Y", "y")),
            pair(("W", "width"), ("H", "height")),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let fill = has("fill").then(|| {
        flex_col((
            flex_row((
                label("Fill"),
                choice("fill", &[("None", "none"), ("Solid", "solid")]),
            )),
            colours("fill.color"),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let stroke = has("stroke").then(|| {
        flex_col((
            flex_row((
                label("Stroke"),
                choice("stroke", &[("None", "none"), ("Line", "single")]),
            )),
            colours("stroke.color"),
            number("Width", "stroke.width", 1.0),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let line = has("line.type").then(|| {
        let arrows = [("None", "none"), ("Arrow", "FilledArrow")];
        flex_col((
            label("Line"),
            choice(
                "line.type",
                &[
                    ("Straight", "straight"),
                    ("Curved", "curved"),
                    ("Square", "orthogonal"),
                ],
            ),
            flex_row((label("Head"), choice("head", &arrows))),
            flex_row((label("Tail"), choice("tail", &arrows))),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let text = has("font.size").then(|| {
        flex_col((
            label("Text"),
            number("Size", "font.size", 1.0),
            choice(
                "text.align",
                &[("Left", "left"), ("Centre", "center"), ("Right", "right")],
            ),
            colours("text.color"),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
    });
    let shadow = has("shadow").then(|| {
        flex_row((
            label("Shadow"),
            choice("shadow", &[("On", "yes"), ("Off", "no")]),
        ))
    });
    sized_box(portal(
        flex_col((label(what), place, fill, stroke, line, text, shadow))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::const_px(12.0))
            .padding(Length::const_px(8.0)),
    ))
    .fixed_width(Length::const_px(INSPECTOR_WIDTH))
}

/// A colour written as `#RRGGBB` or `#RRGGBBAA`, in its parts.
pub(crate) fn rgba(hex: &str) -> Option<[u8; 4]> {
    let digits = hex.strip_prefix('#')?;
    let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    match digits.len() {
        6 => Some([part(0)?, part(2)?, part(4)?, 255]),
        8 => Some([part(0)?, part(2)?, part(4)?, part(6)?]),
        _ => None,
    }
}

/// The colours a document uses for filling, stroking and words, the most
/// used first, less those the inspector offers anyway: at most a row of
/// them.
pub(crate) fn colours_of(document: &Document) -> Vec<[u8; 4]> {
    let mut counted: Vec<([u8; 4], usize)> = Vec::new();
    let switched = [
        ("fill.color", Some(("fill", "none"))),
        ("stroke.color", Some(("stroke", "none"))),
        ("text.color", None),
    ];
    for canvas in &document.canvases {
        canvas.walk(|graphic, _| {
            for (name, switch) in switched {
                let read = |name: &str| properties::find(name)?.read(graphic);
                // A colour that is not drawn with is not one in use.
                if switch.is_some_and(|(switch, off)| read(switch).as_deref() == Some(off)) {
                    continue;
                }
                let Some(colour) = read(name).as_deref().and_then(rgba) else {
                    continue;
                };
                match counted.iter_mut().find(|(seen, _)| *seen == colour) {
                    Some((_, times)) => *times += 1,
                    None => counted.push((colour, 1)),
                }
            }
        });
    }
    let offered: Vec<[u8; 4]> = SWATCHES.into_iter().filter_map(rgba).collect();
    counted.retain(|(colour, _)| !offered.contains(colour));
    counted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    counted
        .into_iter()
        .take(SWATCHES.len())
        .map(|(colour, _)| colour)
        .collect()
}
