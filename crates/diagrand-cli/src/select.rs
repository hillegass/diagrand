//! Selectors: naming objects by what they are, wherever a command takes
//! objects. `diagrand selectors` prints the whole of it ([`list`]).
//!
//! A selector is a kind (`shape`, `line`, …) or nothing, and then any
//! number of narrowings, each cutting down what the last left:
//! `:Diamond`, `[fill.color=#FFF2CC]`, `:layer(Notes)`, `:in(#9)`,
//! `:connected(#3)`, `:from(#3)`, `:to(#3)`, `:within(X,Y,W,H)`. The labels
//! of lines are matched only by `label`: they go wherever their lines go,
//! and a command given one with the rest would refuse the lot.

use std::collections::HashSet;
use std::fmt::Write as _;

use diagrand_engine::properties::{self, Kind, Property};
use diagrand_engine::styles::shows;
use diagrand_model::{Canvas, Graphic, GraphicKind, Rect};

use crate::Failure;
use crate::text::quote;

/// What to say of any selector that cannot be read.
const HOW: &str = "diagrand selectors says how objects are selected; for example \
                   'shape:Diamond', 'line[stroke.width>1]', ':layer(Notes)'";

/// The kinds a selector begins with.
const KINDS: &[&str] = &["all", "shape", "line", "label", "group", "table", "image"];

/// The narrowings that take something in brackets.
const CALLS: &[&str] = &["layer", "in", "connected", "from", "to", "within"];

/// How a property is compared with a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Is,
    IsNot,
    Has,
    Less,
    LessOrSame,
    More,
    MoreOrSame,
}

enum Part {
    Kind(&'static str),
    /// A shape's outline, by name.
    Outline(String),
    Test {
        property: &'static Property,
        op: Op,
        value: String,
    },
    /// One of [`CALLS`], with what was in its brackets.
    Call(&'static str, String),
}

/// Splits what was given for objects at its commas, but not at a comma
/// inside brackets or quotes: `'#3,shape[text="a,b"],:within(0,0,9,9)'`
/// is three.
pub(crate) fn split(argument: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let (mut depth, mut quoted, mut escaped, mut from) = (0_usize, false, false, 0);
    for (at, c) in argument.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => depth = depth.saturating_sub(1),
            ',' if !quoted && depth == 0 => {
                pieces.push(argument[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    pieces.push(argument[from..].trim());
    pieces
}

/// A selector being read, a character at a time.
struct Reading<'a> {
    whole: &'a str,
    rest: &'a str,
}

impl<'a> Reading<'a> {
    fn wrong(&self, why: &str) -> Failure {
        Failure::new(format!("{} is not a selector: {why}", quote(self.whole))).hint(HOW)
    }

    fn eat(&mut self, c: char) -> bool {
        match self.rest.strip_prefix(c) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// The run of characters at the front that `allowed` lets through.
    fn run(&mut self, allowed: fn(char) -> bool) -> &'a str {
        let end = self
            .rest
            .find(|c: char| !allowed(c))
            .unwrap_or(self.rest.len());
        let (run, rest) = self.rest.split_at(end);
        self.rest = rest;
        run
    }

    /// What stands before a closing bracket, and past the bracket: in
    /// quotes, where `\"` is a quote and `\\` a backslash, or bare, as far
    /// as the bracket that closes this one.
    fn value(&mut self, close: char) -> Result<String, Failure> {
        self.rest = self.rest.trim_start();
        let mut value = String::new();
        if self.eat('"') {
            let mut closed = false;
            let mut characters = self.rest.char_indices();
            while let Some((at, c)) = characters.next() {
                match c {
                    '\\' => match characters.next() {
                        Some((_, escaped)) => value.push(escaped),
                        None => break,
                    },
                    '"' => {
                        self.rest = self.rest[at + 1..].trim_start();
                        closed = true;
                        break;
                    }
                    other => value.push(other),
                }
            }
            if !closed {
                return Err(self.wrong("a \" is not closed"));
            }
            if !self.eat(close) {
                return Err(self.wrong(&format!("a {close} is missing after the quotes")));
            }
            return Ok(value);
        }
        let mut depth = 0_usize;
        for (at, c) in self.rest.char_indices() {
            match c {
                '(' | '[' => depth += 1,
                c if c == close && depth == 0 => {
                    value = self.rest[..at].trim().to_owned();
                    self.rest = &self.rest[at + 1..];
                    return Ok(value);
                }
                ')' | ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        Err(self.wrong(&format!("a {close} is missing")))
    }
}

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '_'
}

/// Reads `[property op value]`, the `[` already taken.
fn test(reading: &mut Reading<'_>) -> Result<Part, Failure> {
    reading.rest = reading.rest.trim_start();
    let name = reading.run(is_name);
    let Some(property) = properties::find(name) else {
        let near = properties::suggestions(name);
        let near: Vec<&str> = near.iter().take(12).copied().collect();
        return Err(
            Failure::new(format!("there is no property called {}", quote(name))).hint(format!(
                "did you mean one of: {}; diagrand properties lists them all",
                near.join(", ")
            )),
        );
    };
    reading.rest = reading.rest.trim_start();
    let ops = [
        ("!=", Op::IsNot),
        ("~=", Op::Has),
        ("<=", Op::LessOrSame),
        (">=", Op::MoreOrSame),
        ("=", Op::Is),
        ("<", Op::Less),
        (">", Op::More),
    ];
    let Some((sign, op)) = ops
        .into_iter()
        .find(|(sign, _)| reading.rest.starts_with(sign))
    else {
        return Err(reading.wrong("after a property comes =, !=, ~=, <, <=, > or >= and a value"));
    };
    reading.rest = &reading.rest[sign.len()..];
    let value = reading.value(']')?;
    let example = format!("[{}{sign}…]", property.name);
    let takes = |what: &str| {
        Failure::new(format!(
            "{example} cannot be asked: {} is {what}",
            property.name
        ))
        .hint(format!(
            "{} takes {}",
            property.name,
            property.kind.describe()
        ))
    };
    let is_text = matches!(
        property.kind,
        Kind::Text | Kind::ShapeName | Kind::ArrowName
    );
    let is_number = matches!(property.kind, Kind::Number { .. });
    match op {
        Op::Has if !is_text => return Err(takes("not text, and ~= looks inside text")),
        Op::Less | Op::LessOrSame | Op::More | Op::MoreOrSame if !is_number => {
            return Err(takes("not a number, and only numbers are more or less"));
        }
        _ => {}
    }
    if is_number {
        if value.trim().parse::<f64>().is_err() {
            return Err(takes("a number, and what it is compared with is not"));
        }
    } else if !is_text && matches!(op, Op::Is | Op::IsNot) {
        // A colour, a choice, yes or no: it must be something the
        // property could be.
        property
            .parse(&value)
            .map_err(|why| Failure::new(format!("{example} cannot be asked: {why}")).hint(HOW))?;
    }
    Ok(Part::Test {
        property,
        op,
        value,
    })
}

fn parse(whole: &str) -> Result<Vec<Part>, Failure> {
    let mut reading = Reading { whole, rest: whole };
    let mut parts = Vec::new();
    // What is neither a kind nor a narrowing is most likely a name without
    // its @, or an ID without its #.
    let unnamed = || {
        Failure::new(format!("{} does not name an object", quote(whole))).hint(format!(
            "name objects as #ID or @name, such as '#3' or @start; several can be joined \
             with commas ('#3,#4'). In a shell, quote # so that it is not read as a \
             comment. Or select them by kind: {}; {HOW}",
            KINDS.join(", ")
        ))
    };
    // A word at the front is a kind, or a narrowing written without its
    // colon: `in(#9)`.
    let word = reading.run(is_letter);
    if !word.is_empty() {
        if let Some(call) = CALLS
            .iter()
            .find(|call| **call == word && reading.rest.starts_with('('))
        {
            reading.eat('(');
            parts.push(Part::Call(call, reading.value(')')?));
        } else if let Some(kind) = KINDS.iter().find(|kind| **kind == word) {
            parts.push(Part::Kind(kind));
        } else {
            return Err(unnamed());
        }
    } else if !reading.rest.starts_with([':', '[']) {
        return Err(unnamed());
    }
    while !reading.rest.is_empty() {
        if reading.eat('[') {
            parts.push(test(&mut reading)?);
        } else if reading.eat(':') {
            let word = reading.run(is_name);
            if reading.eat('(') {
                let Some(call) = CALLS.iter().find(|call| **call == word) else {
                    return Err(reading.wrong(&format!(
                        "what can be asked with brackets is {}",
                        CALLS.join(", ")
                    )));
                };
                parts.push(Part::Call(call, reading.value(')')?));
            } else if word.is_empty() {
                return Err(reading.wrong("after a colon comes an outline or a narrowing"));
            } else {
                parts.push(Part::Outline(word.to_owned()));
            }
        } else {
            return Err(reading.wrong("a narrowing begins with : or ["));
        }
    }
    if parts.is_empty() {
        return Err(reading.wrong("there is nothing in it"));
    }
    Ok(parts)
}

/// Whether a graphic's property stands to a value as asked.
fn passes(graphic: &Graphic, property: &Property, op: Op, wanted: &str) -> bool {
    // A colour that is not drawn with is not the colour of anything.
    if !shows(graphic, property.name) {
        return false;
    }
    let Some(found) = property.read(graphic) else {
        return false;
    };
    if matches!(property.kind, Kind::Number { .. }) {
        let (Ok(found), Ok(wanted)) = (found.parse::<f64>(), wanted.trim().parse::<f64>()) else {
            return false;
        };
        return match op {
            Op::Is => found == wanted,
            Op::IsNot => found != wanted,
            Op::Less => found < wanted,
            Op::LessOrSame => found <= wanted,
            Op::More => found > wanted,
            Op::MoreOrSame => found >= wanted,
            Op::Has => false,
        };
    }
    let same = match property.kind {
        Kind::Text => found == wanted,
        // Names of outlines and arrowheads, in capitals or not.
        Kind::ShapeName | Kind::ArrowName => found.eq_ignore_ascii_case(wanted),
        // Whatever is written two ways: #fff2cc and #FFF2CC, yes and true.
        _ => match (property.parse(&found), property.parse(wanted)) {
            (Ok(found), Ok(wanted)) => found == wanted,
            _ => found.eq_ignore_ascii_case(wanted),
        },
    };
    match op {
        Op::Is => same,
        Op::IsNot => !same,
        Op::Has => found.to_lowercase().contains(&wanted.to_lowercase()),
        _ => false,
    }
}

/// The IDs a narrowing in brackets lets through.
fn called(canvas: &Canvas, call: &str, argument: &str) -> Result<HashSet<i64>, Failure> {
    let mut found = HashSet::new();
    let mut take = |graphic: &Graphic| {
        graphic.walk(0, &mut |inner, _| {
            found.insert(inner.id);
        });
    };
    match call {
        "layer" => {
            let layer = crate::edit::layer_named(canvas, argument)?;
            canvas.layers[layer]
                .graphics
                .iter()
                .for_each(|graphic| take(graphic));
        }
        "in" => {
            for id in crate::edit::resolve(canvas, &[argument.to_owned()])? {
                if let Some(holder) = canvas.find(id) {
                    holder.members().iter().for_each(|member| take(member));
                }
            }
        }
        "within" => {
            let numbers: Vec<f64> = argument
                .split(',')
                .filter_map(|number| number.trim().parse().ok())
                .filter(|number: &f64| number.is_finite())
                .collect();
            let [x, y, width, height] = numbers[..] else {
                return Err(
                    Failure::new(format!(":within({}) is not a box", quote(argument)))
                        .hint("give its corner and its size, as :within(X,Y,WIDTH,HEIGHT)"),
                );
            };
            let inside = |bounds: &Rect| {
                bounds.x >= x
                    && bounds.y >= y
                    && bounds.x + bounds.width <= x + width
                    && bounds.y + bounds.height <= y + height
            };
            canvas.walk(|graphic, _| {
                if graphic.bounds().is_some_and(|bounds| inside(&bounds)) {
                    found.insert(graphic.id);
                }
            });
        }
        // The lines on something, and what is at their other ends.
        _ => {
            let ends: HashSet<i64> = crate::edit::resolve(canvas, &[argument.to_owned()])?
                .into_iter()
                .collect();
            canvas.walk(|graphic, _| {
                let Some(line) = graphic.as_line() else {
                    return;
                };
                let tail = line.tail.as_ref().map(|end| end.target);
                let head = line.head.as_ref().map(|end| end.target);
                let on = |end: Option<i64>| end.is_some_and(|end| ends.contains(&end));
                // Leaving it, the line and what it reaches; arriving, the
                // line and where it comes from.
                if call != "to" && on(tail) {
                    found.insert(graphic.id);
                    found.extend(head);
                }
                if call != "from" && on(head) {
                    found.insert(graphic.id);
                    found.extend(tail);
                }
            });
            // Not itself, unless a line joins it to itself.
            if call == "connected" {
                found.retain(|id| !ends.contains(id));
            }
        }
    }
    Ok(found)
}

/// The objects of a canvas that a selector matches, back to front. None
/// is not a fault here: whoever asked says what it means.
pub(crate) fn select(canvas: &Canvas, selector: &str) -> Result<Vec<i64>, Failure> {
    let parts = parse(selector)?;
    let is_label = |graphic: &Graphic| {
        graphic
            .as_shape()
            .is_some_and(|shape| shape.label_of.is_some())
    };
    let labels = parts.iter().any(|part| matches!(part, Part::Kind("label")));
    let mut found: Vec<&Graphic> = Vec::new();
    canvas.walk(|graphic, _| {
        if is_label(graphic) == labels {
            found.push(graphic);
        }
    });
    for part in &parts {
        match part {
            Part::Kind(kind) => found.retain(|graphic| match (*kind, &graphic.kind) {
                ("all" | "label", _) => true,
                ("shape", GraphicKind::Shape(_)) => true,
                ("image", GraphicKind::Shape(shape)) => shape.image.is_some(),
                ("line", GraphicKind::Line(_)) => true,
                ("group", GraphicKind::Group(_)) => true,
                ("table", GraphicKind::Table(_)) => true,
                _ => false,
            }),
            Part::Outline(name) => found.retain(|graphic| {
                graphic
                    .as_shape()
                    .is_some_and(|shape| shape.shape.eq_ignore_ascii_case(name))
            }),
            Part::Test {
                property,
                op,
                value,
            } => found.retain(|graphic| passes(graphic, property, *op, value)),
            Part::Call(call, argument) => {
                let let_through = called(canvas, call, argument)?;
                found.retain(|graphic| let_through.contains(&graphic.id));
            }
        }
    }
    Ok(found.iter().map(|graphic| graphic.id).collect())
}

/// `selectors`: how objects are named.
pub(crate) fn list(out: &mut String) -> Result<(), Failure> {
    writeln!(
        out,
        "ways to name objects, wherever a command takes OBJECTS; quote each in a shell"
    )?;
    for (form, meaning) in [
        ("#3", "the object with ID 3"),
        ("@save", "the object named save"),
        (
            "shape  line  group  table  image",
            "every object of that kind, inside groups too",
        ),
        (
            "label",
            "the labels of lines, which nothing else here matches: they go with their lines",
        ),
        ("all", "every object but those labels"),
        (
            "shape:Diamond",
            "shapes with that outline (diagrand shapes lists the outlines)",
        ),
        (
            "[fill.color=#F8CECC]",
            "objects with a property at a value (diagrand properties lists them); also !=",
        ),
        ("[font.size<10]", "for a number: < <= > >="),
        (
            "[text~=error]",
            "for text: has this in it, in capitals or not. Quote what has a ] in it: [text~=\"a]b\"]",
        ),
        (
            ":layer(Notes)",
            "what is on a layer, by its name or its number from the front",
        ),
        (":in(#9)", "what is inside a group or a table"),
        (
            ":connected(#3)",
            "the lines on an object, and what they join it to",
        ),
        (
            ":from(#3)  :to(#3)",
            "the lines leaving it and what they reach; the lines arriving and where they come from",
        ),
        (
            ":within(100,100,400,300)",
            "what is wholly inside a box, given as X,Y,WIDTH,HEIGHT",
        ),
        (
            "@save[fill.color=#DAE8FC]",
            "one object, by name or #ID, if that is so of it: nothing, if it is not",
        ),
    ] {
        writeln!(out, "  {form:<34} {meaning}")?;
    }
    for line in [
        "one after another, each narrows the last: 'shape:Diamond[fill.color=#FFF2CC]', \
         'line:connected(@check)[stroke.width>1]', 'shape:layer(Notes)[text~=draft]'",
        "several, as words or joined by commas, are taken together: '#3,#4' @save 'line:to(@save)'",
        "a colour, a width or a font counts only where it shows: [fill.color=#FFFFFF] passes \
         over a shape with no fill, and [font.size<10] over one with no words",
        "diagrand describe FILE SELECTOR lists what a selector matches, and changes nothing",
    ] {
        writeln!(out, "{line}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commas_inside_brackets_and_quotes_do_not_split() {
        assert_eq!(split("#3, #4"), ["#3", "#4"]);
        assert_eq!(
            split("#3,shape[text=\"a,b\"],:within(0,0,9,9)"),
            ["#3", "shape[text=\"a,b\"]", ":within(0,0,9,9)"]
        );
        assert_eq!(
            split("[text=\"a\\\",b\"],line"),
            ["[text=\"a\\\",b\"]", "line"]
        );
        assert_eq!(split("@a"), ["@a"]);
    }

    #[test]
    fn a_selector_is_read_part_by_part() {
        let read = |text: &str| -> Vec<String> {
            parse(text)
                .unwrap_or_else(|_| panic!("{text}"))
                .iter()
                .map(|part| match part {
                    Part::Kind(kind) => format!("kind {kind}"),
                    Part::Outline(name) => format!("outline {name}"),
                    Part::Test {
                        property,
                        op,
                        value,
                    } => format!("{} {op:?} {value}", property.name),
                    Part::Call(call, argument) => format!("{call} {argument}"),
                })
                .collect()
        };
        assert_eq!(read("shape"), ["kind shape"]);
        assert_eq!(
            read("shape:Diamond[fill.color=#FFF2CC][font.size>=10]"),
            [
                "kind shape",
                "outline Diamond",
                "fill.color Is #FFF2CC",
                "font.size MoreOrSame 10"
            ]
        );
        assert_eq!(
            read("line:connected(@check):layer( Notes )"),
            ["kind line", "connected @check", "layer Notes"]
        );
        assert_eq!(read("in(#9)"), ["in #9"]);
        assert_eq!(read(":in(shape:layer(2))"), ["in shape:layer(2)"]);
        assert_eq!(read("[text ~= \"a ] \\\"b\\\"\"]"), ["text Has a ] \"b\""]);
        assert_eq!(read(":layer(\"a) b\")"), ["layer a) b"]);
        for wrong in [
            "",
            "start",
            "shape:",
            "shape[fill.colour=#FFF]",
            "shape[fill",
            "shape[fill=solidd]",
            "shape[fill<3]",
            "shape[width~=3]",
            "shape[width<wide]",
            "shape:near(#3)",
            "shape:in(#3",
            "shape]",
            "[text=\"open]",
        ] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
    }
}
