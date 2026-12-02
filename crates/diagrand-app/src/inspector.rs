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
    let has = |name: &str| read(name).is_some();
    let one_of = |name: &'static str, options: &[(&str, &'static str)]| {
        choice(id, name, read(name).as_deref(), options)
    };
    // A field to type a value into, for a property of what is selected.
    let field = |name: &'static str, width: f64| {
        typed_field(win, name, read(name).unwrap_or_default(), width)
    };
    // Colours to pick from: the same few always, then those the document
    // uses already, a field for any other as #RRGGBB, and the picker.
    let colours = |name: &'static str| {
        let always: Vec<[u8; 4]> = SWATCHES.into_iter().filter_map(rgba).collect();
        let used = (!open.colours.is_empty()).then(|| squares(id, name, &open.colours));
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
        group((
            squares(id, name, &always),
            used,
            row((
                field(name, 110.0),
                command_button(id, &format!("{mark}Pick…"), Command::Pick(name)),
            )),
            picker,
        ))
    };
    // A number: a field to type it into, a button to make it less and one
    // to make it more.
    let number = |title: &str, name: &'static str, step: f64| {
        has(name).then(|| {
            named(
                title,
                row((
                    field(name, 64.0),
                    command_button(id, "−", Command::Set(name, Setting::Step(-step))),
                    command_button(id, "+", Command::Set(name, Setting::Step(step))),
                )),
            )
        })
    };
    // Two numbers side by side, each with its name.
    let pair = |first: (&str, &'static str), second: (&str, &'static str)| {
        row((
            label(first.0.to_owned()),
            field(first.1, 72.0),
            label(second.0.to_owned()),
            field(second.1, 72.0),
        ))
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
    let place = has("width").then(|| {
        group((
            pair(("X", "x"), ("Y", "y")),
            pair(("W", "width"), ("H", "height")),
        ))
    });
    let fill = has("fill").then(|| {
        group((
            named(
                "Fill",
                one_of("fill", &[("None", "none"), ("Solid", "solid")]),
            ),
            colours("fill.color"),
        ))
    });
    let stroke = has("stroke").then(|| {
        group((
            named(
                "Stroke",
                one_of("stroke", &[("None", "none"), ("Line", "single")]),
            ),
            colours("stroke.color"),
            number("Width", "stroke.width", 1.0),
        ))
    });
    let line = has("line.type").then(|| {
        let arrows = [("None", "none"), ("Arrow", "FilledArrow")];
        group((
            label("Line"),
            one_of(
                "line.type",
                &[
                    ("Straight", "straight"),
                    ("Curved", "curved"),
                    ("Square", "orthogonal"),
                ],
            ),
            named("Head", one_of("head", &arrows)),
            named("Tail", one_of("tail", &arrows)),
        ))
    });
    let text = has("font.size").then(|| {
        group((
            label("Text"),
            number("Size", "font.size", 1.0),
            one_of(
                "text.align",
                &[("Left", "left"), ("Centre", "center"), ("Right", "right")],
            ),
            colours("text.color"),
        ))
    });
    let shadow =
        has("shadow").then(|| named("Shadow", one_of("shadow", &[("On", "yes"), ("Off", "no")])));
    panel(
        (label(what), place, fill, stroke, line, text, shadow),
        INSPECTOR_WIDTH,
    )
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
