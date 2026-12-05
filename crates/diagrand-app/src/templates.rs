//! The style each drawing tool draws in: a graphic of its own kind, on no
//! canvas, that what the tool makes is made like.
//!
//! OmniGraffle's way, as the owner described it on 2 December 2026: while
//! a drawing tool is in hand the inspector shows the graphic not yet
//! drawn, and what is set there is what the tool draws with, from then on.
//! What is remembered is the style a graphic was drawn with: a line made
//! wider after it was drawn leaves the tool as it was.

use super::*;
use diagrand_engine::brand::{Brand, BrandStyle, StyleFor};
use diagrand_engine::styles::{DRAWN, shows};

/// One template to a drawing tool.
#[derive(Clone)]
pub(crate) struct Templates {
    shape: Arc<Graphic>,
    line: Arc<Graphic>,
    text: Arc<Graphic>,
}

impl Templates {
    /// Each as the engine makes it with nothing said of its style, so that
    /// a tool whose style nobody has touched draws as it always did.
    pub(crate) fn new() -> Self {
        let mut session = Session::new(Document::clone(&work::fresh().document));
        let mut made = |change: Change| -> Arc<Graphic> {
            let report = session.apply(&change).expect("made on an empty canvas");
            let id = report.changes[0].graphic.expect("a graphic was made");
            Arc::new(
                session.document().canvases[0]
                    .find(id)
                    .expect("made")
                    .clone(),
            )
        };
        Self {
            shape: made(Change::AddShape {
                canvas: 0,
                shape: "Rectangle".to_owned(),
                bounds: diagrand_model::Rect::new(0.0, 0.0, 100.0, 60.0),
                name: None,
                text: None,
            }),
            // Curved, to begin with (the owner's wish, 3 December 2026): a
            // line through points bends smoothly through them.
            line: {
                let mut line = Graphic::clone(&made(Change::DrawLine {
                    canvas: 0,
                    tail: EndPlace::Free(diagrand_model::Point::new(0.0, 200.0)),
                    via: Vec::new(),
                    head: EndPlace::Free(diagrand_model::Point::new(100.0, 200.0)),
                }));
                if let Some(kind) = properties::find("line.type") {
                    properties::set_on(
                        &mut line,
                        kind,
                        &properties::Value::Choice("curved".into()),
                    );
                }
                Arc::new(line)
            },
            text: made(Change::AddText {
                canvas: 0,
                at: diagrand_model::Point::new(0.0, 300.0),
                size: None,
                text: "Text".to_owned(),
                name: None,
            }),
        }
    }

    /// Each in the brand's style for what it makes, if it has one
    /// ([`Brand::first_for`]), and the outline the shape tool draws: the
    /// one that style names, if the tool draws it, or else a rectangle.
    pub(crate) fn of_brand(brand: &Brand) -> (Self, &'static str) {
        let mut made = Self::new();
        let mut outline = SHAPES[0].1;
        for (tool, kind) in [
            (Mode::Shape, StyleFor::Shapes),
            (Mode::Line, StyleFor::Lines),
            (Mode::Text, StyleFor::Text),
        ] {
            let Some(template) = made.of_mut(tool) else {
                continue;
            };
            // Words are set in the brand's font unless its style says
            // otherwise; with no style, still in its font.
            let plain = BrandStyle {
                name: String::new(),
                for_: vec![kind],
                settings: Vec::new(),
            };
            let style = branded(brand, brand.first_for(kind, template).unwrap_or(&plain));
            *template = style.on(template);
            if tool == Mode::Shape
                && let Some(shape) = template.as_shape()
                && let Some((_, drawn)) = SHAPES.iter().find(|(_, drawn)| *drawn == shape.shape)
            {
                outline = drawn;
            }
        }
        (made, outline)
    }

    /// What a brand's style would be for, made by a tool.
    pub(crate) fn kind_of(tool: Mode) -> Option<StyleFor> {
        match tool {
            Mode::Select => None,
            Mode::Shape => Some(StyleFor::Shapes),
            Mode::Line => Some(StyleFor::Lines),
            Mode::Text => Some(StyleFor::Text),
            Mode::Magnet | Mode::Place => None,
        }
    }

    /// The brand's styles a tool may draw in, each with its place among
    /// them and the tool's own graphic in that style, as a tool nobody has
    /// touched would draw it: those for what the tool makes, and those
    /// that say nothing and fit it.
    pub(crate) fn brand_styles(tool: Mode, brand: &Brand) -> Vec<(usize, Arc<Graphic>)> {
        let (Some(kind), Some(plain)) = (Self::kind_of(tool), Self::new().of(tool).cloned()) else {
            return Vec::new();
        };
        brand
            .styles
            .iter()
            .enumerate()
            .filter(|(_, style)| style.is_for(kind, &plain))
            .map(|(at, style)| (at, branded(brand, style).on(&plain)))
            .collect()
    }

    /// Has a tool draw in a style of the brand from now on: its own graphic
    /// as nobody has touched it, given that style. Returns the outline the
    /// style names, if it names one.
    pub(crate) fn take_brand(&mut self, tool: Mode, brand: &Brand, index: usize) -> Option<String> {
        let (_, made) = Self::brand_styles(tool, brand)
            .into_iter()
            .find(|(at, _)| *at == index)?;
        let outline = made.as_shape().map(|shape| shape.shape.clone());
        *self.of_mut(tool)? = made;
        outline.filter(|_| {
            brand.styles[index]
                .settings
                .iter()
                .any(|(name, _)| name == "shape")
        })
    }

    /// The template of a tool, if it draws.
    pub(crate) fn of(&self, tool: Mode) -> Option<&Arc<Graphic>> {
        match tool {
            Mode::Select | Mode::Magnet | Mode::Place => None,
            Mode::Shape => Some(&self.shape),
            Mode::Line => Some(&self.line),
            Mode::Text => Some(&self.text),
        }
    }

    fn of_mut(&mut self, tool: Mode) -> Option<&mut Arc<Graphic>> {
        match tool {
            Mode::Select | Mode::Magnet | Mode::Place => None,
            Mode::Shape => Some(&mut self.shape),
            Mode::Line => Some(&mut self.line),
            Mode::Text => Some(&mut self.text),
        }
    }

    /// Gives a property of a tool's template a value. A color given to a
    /// fill or a stroke there is none of turns it on, as it does for what
    /// is selected. Returns whether anything changed.
    pub(crate) fn set(&mut self, tool: Mode, name: &str, value: &properties::Value) -> bool {
        let (Some(template), Some(property)) = (self.of_mut(tool), properties::find(name)) else {
            return false;
        };
        let before = Graphic::clone(template);
        let graphic = Arc::make_mut(template);
        let turn_on = match name {
            "fill.color" => Some(("fill", "none", "solid")),
            "stroke.color" | "stroke.width" => Some(("stroke", "none", "single")),
            _ => None,
        };
        if let Some((switch, off, on)) = turn_on
            && let Some(switch) = properties::find(switch)
            && switch.read(graphic).as_deref() == Some(off)
        {
            properties::set_on(graphic, switch, &properties::Value::Choice(on.to_owned()));
        }
        properties::set_on(graphic, property, value);
        *graphic != before
    }

    /// What a tool would draw in the style of a graphic: its template, with
    /// each property of how the graphic is drawn ([`DRAWN`]) that the
    /// template has, how its words are set among them.
    pub(crate) fn like(&self, tool: Mode, graphic: &Graphic) -> Option<Graphic> {
        let mut made = Graphic::clone(self.of(tool)?);
        for &name in DRAWN {
            let Some(property) = properties::find(name) else {
                continue;
            };
            let Some(value) = property
                .read(graphic)
                .and_then(|text| property.parse(&text).ok())
            else {
                continue;
            };
            properties::set_on(&mut made, property, &value);
        }
        Some(made)
    }

    /// Has a tool draw in the style of a graphic from now on.
    pub(crate) fn take(&mut self, tool: Mode, graphic: &Graphic) {
        if let Some(made) = self.like(tool, graphic)
            && let Some(template) = self.of_mut(tool)
        {
            *template = Arc::new(made);
        }
    }

    /// Each different style of the things a tool makes on a canvas, the one
    /// last drawn in first (the owner's wish, 2 December 2026), as the
    /// graphic last drawn that way: for the shape tool its outline counts
    /// as well. Labels, groups and tables are made by no tool, and are left
    /// out. Which was drawn last is told by the IDs, since each new graphic
    /// is given the next after the largest on its canvas, here and in
    /// OmniGraffle.
    pub(crate) fn on_canvas(tool: Mode, canvas: &diagrand_model::Canvas) -> Vec<Arc<Graphic>> {
        let mut seen: Vec<(Vec<String>, Arc<Graphic>)> = Vec::new();
        canvas.walk(|graphic, _| {
            if made_by(graphic) != Some(tool) {
                return;
            }
            // How words are set is the text tool's whole style, and no part
            // of the others': a shape with words is not of another style
            // than the same shape without.
            let words = |name: &&&str| matches!(**name, "font" | "font.size" | "text.color");
            let mut key: Vec<String> = DRAWN
                .iter()
                .filter(|name| tool == Mode::Text || !words(name))
                .filter(|name| shows(graphic, name))
                .filter_map(|name| properties::find(name)?.read(graphic))
                .collect();
            if let Some(shape) = graphic.as_shape() {
                key.push(shape.shape.clone());
            }
            match seen.iter_mut().find(|(seen, _)| *seen == key) {
                Some((_, newest)) if newest.id < graphic.id => *newest = Arc::new(graphic.clone()),
                Some(_) => {}
                None => seen.push((key, Arc::new(graphic.clone()))),
            }
        });
        seen.sort_by_key(|(_, newest)| std::cmp::Reverse(newest.id));
        seen.into_iter().map(|(_, graphic)| graphic).collect()
    }

    /// A few words on how a graphic is drawn, as a tool would draw it: what
    /// it is, then what differs from a tool's style that nobody has
    /// touched. Values from a document are shown as `diagrand` shows them.
    pub(crate) fn describe(tool: Mode, graphic: &Graphic) -> String {
        let fresh = Self::new();
        let Some(plain) = fresh.of(tool) else {
            return String::new();
        };
        let mut words = vec![match (&graphic.kind, tool) {
            (GraphicKind::Line(_), _) => "Line".to_owned(),
            (_, Mode::Text) => "Text".to_owned(),
            (GraphicKind::Shape(shape), _) => shape.shape.clone(),
            _ => String::new(),
        }];
        let read = |graphic: &Graphic, name: &str| properties::find(name)?.read(graphic);
        // The text tool's styles are told apart by their font: its family
        // is always said, first (the owner's wish, 3 December 2026).
        if tool == Mode::Text
            && let Some(font) = read(graphic, "font")
        {
            words.push(crate::choices::family_of(&font));
        }
        for &name in DRAWN {
            if !shows(graphic, name) || (tool == Mode::Text && name == "font") {
                continue;
            }
            let (Some(value), was) = (read(graphic, name), read(plain, name)) else {
                continue;
            };
            if was.as_deref() == Some(value.as_str()) {
                continue;
            }
            let said = match (name, value.as_str()) {
                ("fill" | "stroke", "none") => format!("no {name}"),
                ("shadow", "no") => "no shadow".to_owned(),
                ("shadow", "yes") => "shadow".to_owned(),
                // A fill or stroke turned on is said by its color.
                ("fill" | "stroke", _) => continue,
                // A color by its everyday name, which is what a person
                // would call it.
                (_, color) if name.ends_with("color") || name.ends_with("color2") => {
                    match rgba(color) {
                        Some([red, green, blue, _]) => format!(
                            "{}: {}",
                            said_as(name),
                            diagrand_engine::colors::color_name([red, green, blue])
                        ),
                        None => format!("{}: {}", said_as(name), value),
                    }
                }
                // Each pair said with a colon, so that the eye finds the
                // pairs (the owner's wish, 2 December 2026).
                _ => format!("{}: {}", said_as(name), value),
            };
            words.push(said);
        }
        words.retain(|word| !word.is_empty());
        tidy(&words.join(", "))
    }

    /// The command that makes what a gesture drew, made in the style of
    /// the tool that drew it. Any other command is left as it is.
    pub(crate) fn styled(&self, change: Change) -> Change {
        let like = match &change {
            Change::AddShape { .. } => &self.shape,
            Change::DrawLine { .. } | Change::AddLine { .. } => &self.line,
            Change::AddText { .. } => &self.text,
            _ => return change,
        };
        Change::Like {
            made: Box::new(change),
            like: like.clone(),
        }
    }
}

/// A brand's style as it is given: with the brand's font for words where
/// it names none ([`Brand::with_words_font`]), by the name this machine
/// sets that family by.
pub(crate) fn branded(brand: &Brand, style: &BrandStyle) -> BrandStyle {
    let installed = &mut crate::choices::is_installed;
    let mut style = brand.with_words_font(style, installed);
    if let Some(font) = brand.words_font() {
        let (family, _) = font.chosen(installed);
        for (name, value) in &mut style.settings {
            if name == "font" && *value == family.replace(' ', "") {
                *value = crate::choices::set_name(family).to_owned();
            }
        }
    }
    style
}

/// Which tool makes such a graphic: a line the line tool, words with no
/// box the text tool, any other shape the shape tool. A label, a group or
/// a table no tool makes. (What a brand's style is for, as a tool.)
fn made_by(graphic: &Graphic) -> Option<Mode> {
    Some(match StyleFor::of(graphic)? {
        StyleFor::Shapes => Mode::Shape,
        StyleFor::Lines => Mode::Line,
        StyleFor::Text => Mode::Text,
    })
}

/// How a property is said in a style's description.
fn said_as(name: &str) -> &str {
    match name {
        "fill.color" => "fill",
        "fill.color2" => "to",
        "fill.angle" => "angle",
        "stroke.color" => "stroke",
        "stroke.width" => "width",
        "stroke.dash" => "dash",
        "stroke.corner" => "corner",
        "line.type" => "line",
        "font.size" => "size",
        "text.color" => "text",
        other => other,
    }
}

/// Words that may hold names from a document (an outline, a font), made
/// fit to show: cut short, and with nothing in them that is not for
/// showing, no control characters and none that turn the direction of the
/// text round them.
fn tidy(words: &str) -> String {
    diagrand_engine::shown::fit_to_show(words, 80)
}
