//! What the inspector's pop-up lists offer: the outlines of shapes and the
//! arrowheads, each with a picture of itself, and the families of fonts.

use std::sync::OnceLock;

use diagrand_ui_kit::Choice;
use kurbo::{Affine, BezPath, Line, Shape as _};

use super::*;

/// Words kept for as long as the program runs, for a list that is made
/// once: the inspector hands its lists to a view for every drawing, a
/// drag's included, and words borrowed are not copied each time.
fn kept(words: String) -> &'static str {
    Box::leak(words.into_boxed_str())
}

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
            choices.push(
                Choice::item(kept(spaced(name))).with_picture(Arc::new(picture(&head, at_tail))),
            );
            names.push(name);
        }
        (choices, names)
    })
}

/// The outlines a shape can have, each with a picture of it and the words
/// it is shown by; and the name each is set by.
pub(crate) fn outlines() -> &'static (Vec<Choice>, Vec<&'static str>) {
    static MADE: OnceLock<(Vec<Choice>, Vec<&'static str>)> = OnceLock::new();
    MADE.get_or_init(|| {
        let mut choices = Vec::new();
        let mut names = Vec::new();
        for &name in diagrand_geom::builtin_names() {
            // `Star` is an old name: a star is written `AdjustableStar`.
            let name = if name == "Star" {
                "AdjustableStar"
            } else {
                name
            };
            let shape = diagrand_model::Shape {
                bounds: diagrand_model::Rect::new(3.0, 5.0, GRID - 6.0, GRID - 10.0),
                shape: name.to_owned(),
                ..diagrand_model::Shape::default()
            };
            let outline = diagrand_geom::outline(&shape, 0.0, None);
            if !outline.known {
                continue;
            }
            let glyph = Glyph::new(GRID)
                .weight(1.5)
                .stroke(&outline.stroke.to_svg());
            choices.push(Choice::item(kept(outline_words(name))).with_picture(Arc::new(glyph)));
            names.push(name);
        }
        (choices, names)
    })
}

/// The words an outline is shown by.
fn outline_words(name: &str) -> String {
    match name {
        "Rectangle" => "Box".to_owned(),
        "RoundRect" => "Rounded Box".to_owned(),
        "AdjustableStar" => "Star".to_owned(),
        "Trapazoid" => "Trapezoid".to_owned(),
        "iOSAppIcon" => "iOS App Icon".to_owned(),
        _ => spaced(name.strip_suffix("Shape").unwrap_or(name)),
    }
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

/// Every family of fonts this machine has, as (what is shown, the name a
/// document gives its plainest face), worked out once.
fn installed() -> &'static Vec<(String, &'static str)> {
    static FOUND: OnceLock<Vec<(String, &'static str)>> = OnceLock::new();
    FOUND.get_or_init(|| {
        crate::rich::families()
            .into_iter()
            .map(|(family, postscript)| (family, crate::rich::font_name(&postscript)))
            .collect()
    })
}

/// The family a font's name is of, as a key to compare by: its words with
/// no spaces, before any `-` and without the endings of PostScript names,
/// in small letters.
fn family_key(name: &str) -> String {
    key_chars(name).collect()
}

/// The letters of a font's [`family_key`], one at a time.
fn key_chars(name: &str) -> impl Iterator<Item = char> + '_ {
    let family = name.split('-').next().unwrap_or(name);
    let family = family
        .strip_suffix("PSMT")
        .or_else(|| family.strip_suffix("MT"))
        .unwrap_or(family);
    family
        .chars()
        .filter(|c| *c != ' ')
        .flat_map(char::to_lowercase)
}

/// Whether two fonts' names are of the same family, by [`family_key`],
/// with no key made: the font list compares many each time it is made.
fn same_family(a: &str, b: &str) -> bool {
    key_chars(a).eq(key_chars(b))
}

/// The name a font of a family is set by: the PostScript name of the
/// plainest face this machine has of it, or for a family it lacks, its
/// name with no spaces, as a PostScript name is written.
pub(crate) fn set_name(family: &str) -> &'static str {
    match installed_family(family) {
        Some((_, postscript)) => postscript,
        None => crate::rich::font_name(&family.replace(' ', "")),
    }
}

/// Whether this machine has a family of fonts by this name.
pub(crate) fn is_installed(family: &str) -> bool {
    installed_family(family).is_some()
}

/// The installed family a font's name is of, if there is one: found by
/// its key in an index made once, since the window asks several times
/// each time it is built (a drag had grown slow, 3 December 2026).
fn installed_family(name: &str) -> Option<&'static (String, &'static str)> {
    static INDEX: OnceLock<std::collections::HashMap<String, usize>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let mut index = std::collections::HashMap::new();
        for (at, (family, postscript)) in installed().iter().enumerate() {
            // The first family a key names wins, as the search in order did.
            index.entry(family_key(family)).or_insert(at);
            index.entry(family_key(postscript)).or_insert(at);
        }
        index
    });
    index.get(&family_key(name)).map(|at| &installed()[*at])
}

/// The family a font is of, as a person would call it: the installed
/// family, or for a font this machine lacks, its name written as words
/// ("HelveticaNeue-Bold" as "Helvetica Neue").
pub(crate) fn family_of(name: &str) -> String {
    match installed_family(name) {
        Some((family, _)) => family.clone(),
        None => spaced(name.split('-').next().unwrap_or(name)),
    }
}

/// The fonts the words on a canvas are set in, and that its shapes with no
/// words yet will set theirs in: each by its name as a document gives it.
pub(crate) fn used_on(canvas: &diagrand_model::Canvas) -> Vec<String> {
    let mut used = Vec::new();
    canvas.walk(|graphic, _| {
        let Some(shape) = graphic.as_shape() else {
            return;
        };
        // Read through the words' shared reading, and each font kept
        // once: this is asked for every drawing, a drag's included.
        let read = shape
            .text
            .rtf
            .as_deref()
            .map(diagrand_text::rtf::read_shared);
        let runs = read
            .as_ref()
            .map_or(&[][..], |read| &read.attributed.runs[..]);
        let empty = read
            .as_ref()
            .is_none_or(|read| read.attributed.text.is_empty());
        let fonts = runs.iter().map(|run| {
            run.attributes
                .font
                .as_deref()
                .unwrap_or(graphic.font.effective_font())
        });
        for font in std::iter::once(graphic.font.effective_font())
            .filter(|_| empty)
            .chain(fonts)
        {
            if !used.iter().any(|seen| seen == font) {
                used.push(font.to_owned());
            }
        }
    });
    used
}

/// The fonts offered for words that are set in `now` (or in several,
/// `None`): first the families of the brand in use, each the first of its
/// font's families this machine has, in its order (the
/// owner's design, 3 December 2026), then below a line those `used` on the
/// canvas that the brand has not, each family once and in alphabetical
/// order, then below a line every family this machine has (the owner's
/// wish, 2 December 2026: a diagram uses two or three); with the name each
/// is set by, and which is in force.
pub(crate) fn fonts(
    now: Option<&str>,
    brand: &[String],
    used: &[String],
) -> (Vec<Choice>, Vec<&'static str>, Option<usize>) {
    let mut choices = Vec::new();
    let mut names = Vec::new();
    // The brand's, as shown and as set: a family is set by its plainest
    // face, or one this machine lacks by its name without spaces, as a
    // PostScript name is written.
    let mut branded: Vec<(String, &'static str)> = Vec::new();
    for family in brand {
        // One this machine lacks says so (the owner's wish, 3 December
        // 2026): its words would be drawn in another.
        let entry = match installed_family(family) {
            Some((family, postscript)) => (family.clone(), *postscript),
            None => (format!("{family} (not installed)"), set_name(family)),
        };
        if !branded.iter().any(|(_, set)| same_family(set, entry.1)) {
            branded.push(entry);
        }
    }
    for (shown, set) in &branded {
        choices.push(Choice::item(shown.clone()));
        names.push(*set);
    }
    if !branded.is_empty() {
        choices.push(Choice::Separator);
        names.push("");
    }
    // The families in use, as shown and as set: the installed family a
    // name is of, or the name itself for a font this machine lacks.
    let mut top: Vec<(String, &'static str)> = Vec::new();
    for name in used.iter().map(String::as_str).chain(now) {
        let entry = match installed_family(name) {
            Some((family, postscript)) => (family.clone(), *postscript),
            // Not on this machine: shown by its family, written as words,
            // and set by its family's name, its plain face.
            None => {
                let family = name.split('-').next().unwrap_or(name);
                (spaced(family), crate::rich::font_name(family))
            }
        };
        if !top
            .iter()
            .chain(&branded)
            .any(|(_, set)| same_family(set, entry.1))
        {
            top.push(entry);
        }
    }
    top.sort_by_key(|(shown, _)| shown.to_lowercase());
    for (shown, set) in &top {
        choices.push(Choice::item(shown.clone()));
        names.push(*set);
    }
    if !top.is_empty() {
        choices.push(Choice::Separator);
        names.push("");
    }
    // Every family this machine has, borrowed, not copied: the inspector
    // makes this list for every drawing, a drag's included.
    for (family, postscript) in installed() {
        choices.push(Choice::item(family.as_str()));
        names.push(*postscript);
    }
    let chosen = now.and_then(|now| {
        names
            .iter()
            .position(|name| !name.is_empty() && same_family(name, now))
    });
    (choices, names, chosen)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_brands_fonts_come_first_and_once() {
        let brand = ["Helvetica Neue".to_owned(), "Georgia".to_owned()];
        let used = ["Georgia".to_owned(), "Courier".to_owned()];
        let (choices, names, chosen) = super::fonts(Some("Georgia"), &brand, &used);
        let key = |name: &str| super::family_key(name);
        // The brand's two, in its order, then a line.
        assert_eq!(key(names[0]), "helveticaneue");
        assert_eq!(key(names[1]), "georgia");
        assert_eq!(names[2], "");
        assert_eq!(chosen, Some(1), "Georgia, where the brand has it");
        // Then what the canvas uses that the brand has not, then a line.
        assert_eq!(
            key(names[3]),
            key(super::installed_family("Courier").map_or("Courier", |(_, set)| set))
        );
        assert_eq!(names[4], "");
        assert_eq!(choices.len(), names.len());
        // A family this machine lacks says so.
        let (choices, _, _) = super::fonts(None, &["No Such Sans".to_owned()], &[]);
        assert_eq!(choices[0].label(), Some("No Such Sans (not installed)"));
        // With no brand fonts, no line for them.
        let (_, names, _) = super::fonts(None, &[], &used);
        assert_ne!(names[0], "");
    }

    #[test]
    fn a_name_is_written_as_words() {
        assert_eq!(super::spaced("FilledArrow"), "Filled Arrow");
        assert_eq!(super::spaced("UMLInheritance"), "UML Inheritance");
        assert_eq!(super::spaced("Ball"), "Ball");
    }

    #[test]
    fn every_outline_is_offered_with_a_picture() {
        use diagrand_ui_kit::Choice;
        let (choices, names) = super::outlines();
        assert_eq!(choices.len(), names.len());
        assert_eq!(names.first(), Some(&"Rectangle"));
        assert!(names.contains(&"AdjustableStar") && !names.contains(&"Star"));
        for choice in choices {
            let Choice::Item { label, picture, .. } = choice else {
                panic!("a line among the outlines");
            };
            assert!(
                picture.as_ref().is_some_and(|glyph| !glyph.is_empty()),
                "{label}"
            );
        }
        let mut words: Vec<_> = names
            .iter()
            .map(|name| super::outline_words(name))
            .collect();
        words.sort();
        words.dedup();
        assert_eq!(words.len(), names.len(), "two outlines shown alike");
    }

    #[test]
    fn the_fonts_in_use_come_first_then_every_family() {
        use diagrand_ui_kit::Choice;
        let used = [
            "HelveticaNeue-Bold".to_owned(),
            "HelveticaNeue".to_owned(),
            "Georgia".to_owned(),
        ];
        let (choices, names, chosen) = super::fonts(Some("HelveticaNeue"), &[], &used);
        let shown: Vec<&str> = choices
            .iter()
            .map(|choice| match choice {
                Choice::Item { label, .. } => &**label,
                Choice::Separator => "--",
            })
            .collect();
        // Two families in use, each once, in alphabetical order, and the
        // line under them; the one in force is the first.
        let line = shown.iter().position(|shown| *shown == "--").unwrap();
        assert_eq!(line, 2, "{shown:?}");
        assert!(shown[0].to_lowercase().starts_with("georgia"), "{shown:?}");
        assert!(
            shown[1]
                .to_lowercase()
                .replace(' ', "")
                .starts_with("helveticaneue")
        );
        assert_eq!(chosen, Some(1));
        assert_eq!(names[line], "");
        // Below, every family this machine has, in alphabetical order.
        let rest: Vec<String> = shown[line + 1..].iter().map(|s| s.to_lowercase()).collect();
        assert!(rest.windows(2).all(|pair| pair[0] <= pair[1]));
        assert_eq!(rest.len(), super::installed().len());
        // With none in force, nothing is chosen.
        assert_eq!(super::fonts(None, &[], &used).2, None);
    }
}
