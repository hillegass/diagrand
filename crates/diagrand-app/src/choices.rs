//! What the inspector's pop-up lists offer: the arrowheads, each with a
//! picture of itself, and the families of fonts.

use std::sync::OnceLock;

use diagrand_ui_kit::Choice;
use kurbo::{Affine, BezPath, Line, Shape as _};

use super::*;

/// The arrowheads a line can have at one end, "None" first, each with a
/// picture of it at that end of a short line; and the name each is set by.
pub(crate) fn arrowheads(at_tail: bool) -> &'static (Vec<Choice>, Vec<&'static str>) {
    static HEADS: OnceLock<(Vec<Choice>, Vec<&'static str>)> = OnceLock::new();
    static TAILS: OnceLock<(Vec<Choice>, Vec<&'static str>)> = OnceLock::new();
    let made = if at_tail { &TAILS } else { &HEADS };
    made.get_or_init(|| {
        let mut choices = vec![Choice::item("None").with_picture(Arc::new(line_only(at_tail)))];
        let mut names = vec!["none"];
        for &name in diagrand_geom::arrowhead_names() {
            let Some(head) = diagrand_geom::arrowhead(name) else {
                continue;
            };
            choices
                .push(Choice::item(spaced(name)).with_picture(Arc::new(picture(&head, at_tail))));
            names.push(name);
        }
        (choices, names)
    })
}

/// A name written as words: `FilledArrow` as "Filled Arrow", and
/// `UMLInheritance` as "UML Inheritance": a capital begins a word after a
/// small letter, and so does the last of a run of capitals before one.
fn spaced(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut words = String::new();
    for (at, &c) in chars.iter().enumerate() {
        let before = at.checked_sub(1).map(|at| chars[at]);
        let after = chars.get(at + 1).copied();
        let begins = c.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || (before.is_uppercase() && after.is_some_and(char::is_lowercase))
            });
        if begins {
            words.push(' ');
        }
        words.push(c);
    }
    words
}

/// The grid a picture is drawn on, and where its line runs across it.
const GRID: f64 = 24.0;
const ENDS: (f64, f64) = (3.0, 21.0);
/// How much larger than for a line one point wide a head is drawn.
const LARGER: f64 = 1.6;

/// A short line, with no head.
fn line_only(_at_tail: bool) -> Glyph {
    let line = Line::new((ENDS.0, GRID / 2.0), (ENDS.1, GRID / 2.0)).to_path(0.1);
    Glyph::new(GRID).weight(1.5).stroke(&line.to_svg())
}

/// A short line with a head at its right end, or for a tail at its left.
fn picture(head: &diagrand_geom::Arrowhead, at_tail: bool) -> Glyph {
    // The head's tip is at its origin with its body toward positive x:
    // turned to point out of the line's end.
    let place = if at_tail {
        Affine::translate((ENDS.0, GRID / 2.0)) * Affine::scale(LARGER)
    } else {
        Affine::translate((ENDS.1, GRID / 2.0)) * Affine::scale_non_uniform(-LARGER, LARGER)
    };
    let outline: BezPath = place * head.path.clone();
    let back = head.line_stops_at * LARGER;
    let line = if at_tail {
        Line::new((ENDS.0 + back, GRID / 2.0), (ENDS.1, GRID / 2.0))
    } else {
        Line::new((ENDS.0, GRID / 2.0), (ENDS.1 - back, GRID / 2.0))
    };
    let glyph = Glyph::new(GRID)
        .weight(1.5)
        .stroke(&line.to_path(0.1).to_svg())
        .stroke(&outline.to_svg());
    if head.filled {
        glyph.fill(&outline.to_svg())
    } else {
        glyph
    }
}

/// Families of fonts in common use on the Mac and on Linux, each with the
/// name a document gives its plain face. Those this machine has are
/// offered.
const FAMILIES: [(&str, &str); 26] = [
    ("Helvetica Neue", "HelveticaNeue"),
    ("Helvetica", "Helvetica"),
    ("Arial", "ArialMT"),
    ("Avenir", "Avenir-Book"),
    ("Futura", "Futura-Medium"),
    ("Gill Sans", "GillSans"),
    ("Verdana", "Verdana"),
    ("Trebuchet MS", "TrebuchetMS"),
    ("Georgia", "Georgia"),
    ("Times New Roman", "TimesNewRomanPSMT"),
    ("Palatino", "Palatino-Roman"),
    ("Baskerville", "Baskerville"),
    ("Courier New", "CourierNewPSMT"),
    ("Menlo", "Menlo-Regular"),
    ("Noto Sans", "NotoSans-Regular"),
    ("Noto Serif", "NotoSerif-Regular"),
    ("Noto Sans Mono", "NotoSansMono-Regular"),
    ("DejaVu Sans", "DejaVuSans"),
    ("DejaVu Serif", "DejaVuSerif"),
    ("DejaVu Sans Mono", "DejaVuSansMono"),
    ("Liberation Sans", "LiberationSans"),
    ("Liberation Serif", "LiberationSerif"),
    ("Liberation Mono", "LiberationMono"),
    ("Ubuntu", "Ubuntu-Regular"),
    ("Fira Sans", "FiraSans-Regular"),
    ("Inter", "Inter-Regular"),
];

/// The families offered, as (what is shown, the name a document gives),
/// worked out once: the common ones this machine has.
fn installed() -> &'static Vec<(&'static str, &'static str)> {
    static FOUND: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    FOUND.get_or_init(|| {
        FAMILIES
            .iter()
            .copied()
            .filter(|(family, _)| crate::rich::has_family(family))
            .collect()
    })
}

/// The family a font's name is of, as a key to compare by: its words with
/// no spaces, before any `-` and without the endings of PostScript names.
fn family_key(name: &str) -> String {
    let family = name.split('-').next().unwrap_or(name);
    let family = family
        .strip_suffix("PSMT")
        .or_else(|| family.strip_suffix("MT"))
        .unwrap_or(family);
    family.replace(' ', "").to_lowercase()
}

/// The fonts offered for words that are set in `now` (or in several,
/// `None`): the common families this machine has, and `now` first if it is
/// not one of them; with the name each is set by, and which is in force.
pub(crate) fn fonts(now: Option<&str>) -> (Vec<Choice>, Vec<&'static str>, Option<usize>) {
    let mut choices = Vec::new();
    let mut names = Vec::new();
    let known = now.is_some_and(|now| {
        installed()
            .iter()
            .any(|(_, name)| family_key(name) == family_key(now))
    });
    if let Some(now) = now.filter(|_| !known) {
        choices.push(Choice::item(now));
        names.push(crate::rich::font_name(now));
        choices.push(Choice::Separator);
        names.push("");
    }
    for (family, name) in installed() {
        choices.push(Choice::item(*family));
        names.push(name);
    }
    let chosen = now.and_then(|now| {
        names
            .iter()
            .position(|name| !name.is_empty() && family_key(name) == family_key(now))
    });
    (choices, names, chosen)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_name_is_written_as_words() {
        assert_eq!(super::spaced("FilledArrow"), "Filled Arrow");
        assert_eq!(super::spaced("UMLInheritance"), "UML Inheritance");
        assert_eq!(super::spaced("Ball"), "Ball");
    }
}
