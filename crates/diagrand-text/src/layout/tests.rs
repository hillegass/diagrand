//! Tests of layout against whatever fonts this machine has. They assert what
//! must hold in any font, never where a particular font puts a glyph.

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use super::*;
use crate::attributed::{Color, ColorSpace, ParagraphAttributes, Run};
use crate::rtf;

const PANGRAM: &str = "The quick brown fox jumps over the lazy dog";

/// The system's fonts, found once for all the tests.
fn fonts() -> MutexGuard<'static, Fonts> {
    static FONTS: OnceLock<Mutex<Fonts>> = OnceLock::new();
    FONTS
        .get_or_init(|| Mutex::new(Fonts::system()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Options that leave lines at the left, where they are easiest to reason
/// about.
fn options() -> LayoutOptions {
    LayoutOptions {
        default_alignment: Alignment::Left,
        ..LayoutOptions::default()
    }
}

fn wrapped(width: f64) -> LayoutOptions {
    LayoutOptions {
        max_width: Some(width),
        ..options()
    }
}

/// Sets a text, and checks what every layout must satisfy.
fn set(text: &AttributedText, options: &LayoutOptions) -> Layout {
    let layout = fonts().layout(text, options);
    check(&text.text, &layout);
    layout
}

fn set_plain(text: &str, options: &LayoutOptions) -> Layout {
    set(&AttributedText::plain(text), options)
}

fn check(text: &str, layout: &Layout) {
    assert!(layout.width.is_finite() && layout.width >= 0.0);
    assert!(layout.height.is_finite() && layout.height >= 0.0);
    // The lines cover the text exactly, and go down the page.
    assert!(!layout.lines.is_empty());
    let mut at = 0;
    let mut top = f64::NEG_INFINITY;
    for line in &layout.lines {
        assert_eq!(line.range.start, at, "{text:?}");
        assert!(line.range.end >= at && text.is_char_boundary(line.range.end));
        at = line.range.end;
        for number in [line.top, line.baseline, line.bottom, line.x, line.width] {
            assert!(number.is_finite(), "{text:?}: {line:?}");
        }
        assert!(line.top >= top && line.bottom >= line.top, "{text:?}");
        assert!(line.width >= 0.0);
        top = line.top;
    }
    assert_eq!(at, text.len(), "{text:?}");
    for run in &layout.runs {
        assert!(!run.glyphs.is_empty());
        assert!(run.size > 0.0);
        assert!(run.x.is_finite() && run.baseline.is_finite() && run.advance.is_finite());
        assert!(
            run.glyphs
                .iter()
                .all(|g| g.x.is_finite() && g.y.is_finite())
        );
        assert!(text.contains(&run.text), "{text:?} has no {:?}", run.text);
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// A text in one style, stated through a closure that changes the default.
fn styled(text: &str, change: impl Fn(&mut CharacterAttributes)) -> AttributedText {
    let mut attributes = CharacterAttributes::default();
    change(&mut attributes);
    AttributedText::uniform(text, attributes, ParagraphAttributes::default())
}

/// A text in which the paragraphs have the given attributes.
fn paragraphs(text: &str, attributes: ParagraphAttributes) -> AttributedText {
    AttributedText::uniform(text, CharacterAttributes::default(), attributes)
}

/// A text with one stretch of it in another style.
fn with_stretch(
    text: &str,
    stretch: Range<usize>,
    change: impl Fn(&mut CharacterAttributes),
) -> AttributedText {
    let mut changed = CharacterAttributes::default();
    change(&mut changed);
    let mut runs = Vec::new();
    for (range, attributes) in [
        (0..stretch.start, CharacterAttributes::default()),
        (stretch.clone(), changed),
        (stretch.end..text.len(), CharacterAttributes::default()),
    ] {
        if !range.is_empty() {
            runs.push(Run { range, attributes });
        }
    }
    let attributed = AttributedText {
        runs,
        ..AttributedText::plain(text)
    };
    assert!(attributed.is_consistent());
    attributed
}

/// The PostScript name of the font a run was drawn in.
fn postscript_of(run: &GlyphRun) -> String {
    name_of(
        run.font.data.data(),
        run.font.index,
        StringId::POSTSCRIPT_NAME,
    )
    .unwrap_or_default()
}

#[test]
fn an_empty_text_has_one_line_of_the_default_font() {
    let empty = set_plain("", &options());
    assert_eq!(empty.lines.len(), 1);
    assert_eq!(empty.lines[0].range, 0..0);
    assert_eq!(empty.width, 0.0);
    assert!(empty.runs.is_empty());
    // As tall as a line with something on it, so that a caret has a size.
    let one = set_plain("x", &options());
    assert!(empty.height > 0.0);
    assert!(close(empty.height, one.height));
    assert!(close(empty.lines[0].baseline, one.lines[0].baseline));

    // And it follows the default size.
    let large = set_plain(
        "",
        &LayoutOptions {
            default_size: 64.0,
            ..options()
        },
    );
    assert!(large.height > empty.height * 2.0);
}

#[test]
fn an_explicit_line_break_makes_a_line() {
    let one = set_plain("one", &options());
    assert_eq!(one.lines.len(), 1);

    let two = set_plain("one\ntwo", &options());
    assert_eq!(two.lines.len(), 2);
    assert_eq!(two.lines[0].range, 0..4);
    assert_eq!(two.lines[1].range, 4..7);
    assert!(close(two.height, one.height * 2.0));
    assert!(two.lines[1].top >= two.lines[0].bottom - 0.01);

    // A line separator breaks the line without ending the paragraph.
    let separated = set_plain("one\u{2028}two", &options());
    assert_eq!(separated.lines.len(), 2);

    // The line after the last break is a line too, though an empty one.
    let trailing = set_plain("one\n", &options());
    assert_eq!(trailing.lines.len(), 2);
    assert_eq!(trailing.lines[1].range, 4..4);
    assert_eq!(trailing.lines[1].width, 0.0);
    assert!(close(trailing.height, two.height));

    let blank = set_plain("\n\n", &options());
    assert_eq!(blank.lines.len(), 3);
    assert!(blank.runs.is_empty());
}

#[test]
fn a_narrower_width_makes_more_lines() {
    let text = [PANGRAM; 3].join(" ");
    let unwrapped = set_plain(&text, &options());
    assert_eq!(unwrapped.lines.len(), 1);
    assert!(unwrapped.width > 100.0);

    let mut lines = 1;
    let mut height = unwrapped.height;
    for divisor in [2.0, 4.0, 8.0] {
        let width = unwrapped.width / divisor;
        let layout = set_plain(&text, &wrapped(width));
        assert!(layout.lines.len() > lines, "at a width of {width}");
        assert!(layout.height > height);
        // No word here is as wide as the narrowest of these widths.
        for line in &layout.lines {
            assert!(line.width <= width + 0.01, "{line:?} in {width}");
        }
        assert!(layout.width <= width + 0.01);
        lines = layout.lines.len();
        height = layout.height;
    }

    // Wide enough is as good as no limit.
    let roomy = set_plain(&text, &wrapped(unwrapped.width + 1.0));
    assert_eq!(roomy.lines.len(), 1);
    assert!(close(roomy.width, unwrapped.width));
}

#[test]
fn alignment_moves_lines() {
    let natural = set_plain(PANGRAM, &options()).width;
    let box_width = natural + 100.0;
    let aligned = |alignment| {
        set_plain(
            PANGRAM,
            &LayoutOptions {
                max_width: Some(box_width),
                default_alignment: alignment,
                ..LayoutOptions::default()
            },
        )
    };
    let left = aligned(Alignment::Left);
    let center = aligned(Alignment::Center);
    let right = aligned(Alignment::Right);
    assert!(close(left.lines[0].x, 0.0));
    assert!(close(center.lines[0].x, 50.0));
    assert!(close(right.lines[0].x, 100.0));
    // The glyphs move with their line.
    for layout in [&left, &center, &right] {
        assert!(close(layout.runs[0].x, layout.lines[0].x));
        assert!(close(layout.runs[0].glyphs[0].x, layout.lines[0].x));
        // The width is that of the text, not of the box it was set in.
        assert!(close(layout.width, natural));
    }
    // Left to right text starts at the left of its own accord.
    assert!(close(aligned(Alignment::Natural).lines[0].x, 0.0));
}

#[test]
fn a_justified_line_fills_the_width() {
    let text = [PANGRAM; 3].join(" ");
    let width = set_plain(PANGRAM, &options()).width;
    let ragged = set_plain(&text, &wrapped(width));
    let justified = set_plain(
        &text,
        &LayoutOptions {
            default_alignment: Alignment::Justified,
            ..wrapped(width)
        },
    );
    assert_eq!(ragged.lines.len(), justified.lines.len());
    assert!(justified.lines.len() >= 3);
    // Every line but the last reaches the right edge.
    let (last, others) = justified.lines.split_last().unwrap();
    for line in others {
        assert!(close(line.x, 0.0));
        assert!((line.width - width).abs() < 0.5, "{line:?} in {width}");
    }
    assert!(close(last.width, ragged.lines.last().unwrap().width));
}

#[test]
fn without_a_width_lines_are_aligned_in_the_widest() {
    let text = format!("{PANGRAM}\nx");
    let aligned = |alignment| {
        set_plain(
            &text,
            &LayoutOptions {
                default_alignment: alignment,
                ..LayoutOptions::default()
            },
        )
    };
    let left = aligned(Alignment::Left);
    let (wide, narrow) = (left.lines[0].width, left.lines[1].width);
    assert!(close(left.width, wide));
    assert!(close(left.lines[1].x, 0.0));

    let center = aligned(Alignment::Center);
    assert!(close(center.lines[0].x, 0.0));
    assert!(close(center.lines[1].x, (wide - narrow) / 2.0));
    assert!(close(center.runs[1].x, center.lines[1].x));
    assert!(close(center.runs[1].glyphs[0].x, center.lines[1].x));

    let right = aligned(Alignment::Right);
    assert!(close(right.lines[1].x, wide - narrow));
    assert!(close(right.width, wide));
}

#[test]
fn a_paragraph_states_its_own_alignment() {
    let mut text = AttributedText::plain(format!("{PANGRAM}\nx\ny\nz"));
    text.paragraphs[1].attributes.alignment = Alignment::Right;
    text.paragraphs[2].attributes.alignment = Alignment::Center;
    // The last says nothing, and so takes the default.
    let layout = set(&text, &options());
    let wide = layout.lines[0].width;
    let end = |line: &LineBox| line.x + line.width;
    assert!(close(end(&layout.lines[1]), wide));
    assert!(close(
        layout.lines[2].x + layout.lines[2].width / 2.0,
        wide / 2.0
    ));
    assert!(close(layout.lines[3].x, 0.0));
}

#[test]
fn a_larger_size_makes_a_taller_line() {
    let small = set(&styled("Hello", |a| a.size = Some(12.0)), &options());
    let large = set(&styled("Hello", |a| a.size = Some(36.0)), &options());
    assert!(large.height > small.height * 2.0);
    assert!(large.width > small.width * 2.0);
    assert_eq!(large.runs[0].size, 36.0);

    // One large word makes the whole line tall, and the words share a
    // baseline.
    let mixed = set(
        &with_stretch("Hello big world", 6..9, |a| a.size = Some(36.0)),
        &LayoutOptions {
            default_size: 12.0,
            ..options()
        },
    );
    assert_eq!(mixed.lines.len(), 1);
    assert!(close(mixed.height, large.height));
    assert_eq!(mixed.runs.len(), 3);
    let sizes: Vec<f32> = mixed.runs.iter().map(|run| run.size).collect();
    assert_eq!(sizes, [12.0, 36.0, 12.0]);
    for run in &mixed.runs {
        assert!(close(run.baseline, mixed.lines[0].baseline));
    }
}

#[test]
fn glyphs_advance_along_a_line() {
    let layout = set(&with_stretch(PANGRAM, 4..9, |a| a.bold = true), &options());
    assert_eq!(layout.runs.len(), 3);
    let mut x = f64::NEG_INFINITY;
    let mut glyphs = 0;
    for run in &layout.runs {
        assert!(run.x >= x - 0.01);
        assert!(run.advance > 0.0);
        for glyph in &run.glyphs {
            assert!(glyph.x > x, "{glyph:?} after {x}");
            assert!(glyph.x >= run.x - 0.01 && glyph.x <= run.x + run.advance + 0.01);
            assert!(close(glyph.y, run.baseline));
            x = glyph.x;
            glyphs += 1;
        }
    }
    // A ligature may stand for two letters, but not for many.
    assert!(glyphs > PANGRAM.len() / 2 && glyphs <= PANGRAM.len());
    let last = layout.runs.last().unwrap();
    assert!(close(last.x + last.advance, layout.width));
}

#[test]
fn runs_carry_their_text_and_style() {
    let red = Color {
        red: 1.0,
        green: 0.0,
        blue: 0.0,
        alpha: 0.5,
        space: ColorSpace::Srgb,
    };
    let text = with_stretch("plain bold plain", 6..10, |a| {
        a.bold = true;
        a.italic = true;
        a.color = Some(red);
    });
    let layout = set(
        &text,
        &LayoutOptions {
            default_color: [0.0, 0.0, 1.0, 1.0],
            ..options()
        },
    );
    let seen: Vec<_> = layout
        .runs
        .iter()
        .map(|run| {
            (
                run.text.as_str(),
                run.weight >= 700.0,
                run.italic,
                run.color,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("plain ", false, false, [0.0, 0.0, 1.0, 1.0]),
            ("bold", true, true, [1.0, 0.0, 0.0, 0.5]),
            (" plain", false, false, [0.0, 0.0, 1.0, 1.0]),
        ]
    );
    for run in &layout.runs {
        assert!(!run.family.is_empty());
        assert!(!run.font.data.data().is_empty());
    }
}

#[test]
fn other_scripts_yield_glyphs() {
    for text in [
        "שלום עולם",
        "مرحبا بالعالم",
        "日本語のテキストです。",
        "한국어 텍스트",
        "abc שלום def",
        "Ελληνικά и кириллица",
        "🙂 and a\u{301} and \u{200d}",
    ] {
        for options in [options(), wrapped(40.0), wrapped(0.0)] {
            let layout = set_plain(text, &options);
            assert!(!layout.runs.is_empty(), "{text:?}");
            assert!(layout.width > 0.0, "{text:?}");
        }
    }
}

#[test]
fn characters_that_draw_nothing_are_survived() {
    for text in [
        "\t",
        " ",
        "\u{a0}\u{feff}\u{200b}",
        "a\u{202e}b\u{202c}c",
        "\u{fffc}",
        "\u{0}\u{1}\u{7f}",
        "\r\r\n\u{2028}\u{2029}\u{85}",
        "a\u{2028}",
        "\u{2028}\u{2028}b",
    ] {
        for options in [options(), wrapped(40.0), wrapped(0.0)] {
            let layout = set_plain(text, &options);
            assert!(layout.height > 0.0, "{text:?}");
        }
    }
}

#[test]
fn a_line_is_as_tall_as_what_is_on_it() {
    let small = LayoutOptions {
        default_size: 10.0,
        ..options()
    };
    let line = set_plain("x", &small).height;
    // A large first word does not make the lines after it tall.
    let text = with_stretch("Big x\u{2028}x\u{2028}\u{2028}x", 0..3, |a| {
        a.size = Some(40.0);
    });
    let layout = set(&text, &small);
    assert_eq!(layout.lines.len(), 4);
    let heights: Vec<f64> = layout
        .lines
        .iter()
        .map(|line| line.bottom - line.top)
        .collect();
    assert!(heights[0] > 3.0 * line);
    // Nor is an empty line any shorter for having nothing on it.
    for height in &heights[1..] {
        assert!(close(*height, line), "{heights:?} against {line}");
    }
    assert!(close(layout.height, heights.iter().sum()));
}

#[test]
fn natural_alignment_follows_the_direction_of_the_text() {
    let natural = LayoutOptions {
        max_width: Some(500.0),
        default_alignment: Alignment::Natural,
        ..LayoutOptions::default()
    };
    let hebrew = set_plain("שלום עולם", &natural);
    let line = &hebrew.lines[0];
    assert!(line.width > 0.0 && line.width < 400.0);
    assert!(close(line.x + line.width, 500.0), "{line:?}");
    // Stated alignment wins over direction.
    let left = set_plain("שלום עולם", &wrapped(500.0));
    assert!(close(left.lines[0].x, 0.0));

    let latin = set_plain("hello", &natural);
    assert!(close(latin.lines[0].x, 0.0));
}

#[test]
fn lines_are_drawn_under_and_through() {
    let plain = set_plain("Hello", &options());
    assert!(plain.runs[0].underline.is_none() && plain.runs[0].strikethrough.is_none());

    let layout = set(
        &styled("Hello", |a| {
            a.underline = true;
            a.strikethrough = true;
        }),
        &options(),
    );
    let run = &layout.runs[0];
    let (under, through) = (run.underline.unwrap(), run.strikethrough.unwrap());
    assert!(under.thickness > 0.0 && through.thickness > 0.0);
    // One is below the baseline and the other above it.
    assert!(under.y >= run.baseline, "{under:?} at {}", run.baseline);
    assert!(through.y < run.baseline);
    assert!(through.y > layout.lines[0].top);
    assert!(under.y < layout.lines[0].bottom + 2.0);
}

#[test]
fn kerning_spreads_characters() {
    let tight = set_plain("Hello", &options());
    let none = set(&styled("Hello", |a| a.kerning = Some(0.0)), &options());
    let loose = set(&styled("Hello", |a| a.kerning = Some(4.0)), &options());
    assert!(close(tight.width, none.width));
    assert!(loose.width > tight.width + 4.0 * 3.0);
    assert!(loose.width < tight.width + 4.0 * 6.0);
}

#[test]
fn a_raised_run_has_a_higher_baseline() {
    let level = |change: fn(&mut CharacterAttributes)| {
        let layout = set(&with_stretch("ab", 1..2, change), &options());
        assert_eq!(layout.runs.len(), 2);
        // How far the second letter sits above the first.
        layout.runs[0].baseline - layout.runs[1].baseline
    };
    assert!(close(level(|a| a.baseline_shift = 5.0), 5.0));
    assert!(close(level(|a| a.baseline_shift = -3.0), -3.0));
    assert!(level(|a| a.script = ScriptPosition::Superscript) > 1.0);
    assert!(level(|a| a.script = ScriptPosition::Subscript) < -1.0);
}

#[test]
fn paragraphs_are_spaced_as_they_say() {
    let plain = set_plain("a\nb", &options());
    let line = plain.height / 2.0;
    let spaced = |attributes| set(&paragraphs("a\nb", attributes), &options());

    let before = spaced(ParagraphAttributes {
        space_before: 10.0,
        ..Default::default()
    });
    assert!(close(before.height, plain.height + 20.0));
    assert!(close(before.lines[0].top, 10.0));

    let after = spaced(ParagraphAttributes {
        space_after: 7.0,
        ..Default::default()
    });
    assert!(close(after.height, plain.height + 14.0));
    assert!(close(after.lines[1].top, line + 7.0));

    // Space between lines is between them, and not after the last.
    let apart = spaced(ParagraphAttributes {
        line_spacing: 6.0,
        ..Default::default()
    });
    assert!(close(apart.height, plain.height + 6.0));
    assert!(close(apart.lines[1].top, line + 6.0));

    let exact = spaced(ParagraphAttributes {
        line_height: LineHeight::Exactly(40.0),
        ..Default::default()
    });
    assert!(close(exact.height, 80.0));
    assert!(close(
        exact.lines[1].baseline - exact.lines[0].baseline,
        40.0
    ));

    let tall = spaced(ParagraphAttributes {
        line_height: LineHeight::AtLeast(100.0),
        ..Default::default()
    });
    assert!(close(tall.height, 200.0));
    for line in &tall.lines {
        assert!(close(line.bottom - line.top, 100.0));
    }
    // The glyphs go down with their line.
    assert!(close(tall.runs[1].baseline, tall.lines[1].baseline));
    assert!(close(tall.runs[1].glyphs[0].y, tall.lines[1].baseline));
    assert!(tall.lines[0].baseline > plain.lines[0].baseline + 50.0);

    // A minimum that the line already meets changes nothing.
    let low = spaced(ParagraphAttributes {
        line_height: LineHeight::AtLeast(1.0),
        ..Default::default()
    });
    assert!(close(low.height, plain.height));

    let double = spaced(ParagraphAttributes {
        line_height: LineHeight::Multiple(2.0),
        ..Default::default()
    });
    assert!(close(double.height, plain.height * 2.0));
}

#[test]
fn paragraphs_are_indented_as_they_say() {
    let plain = set_plain(PANGRAM, &options());
    let indented = |attributes, options: &LayoutOptions| {
        set(
            &paragraphs(&format!("{PANGRAM}\u{2028}{PANGRAM}"), attributes),
            options,
        )
    };

    let left = indented(
        ParagraphAttributes {
            left_indent: 30.0,
            ..Default::default()
        },
        &options(),
    );
    assert!(close(left.lines[0].x, 30.0) && close(left.lines[1].x, 30.0));
    assert!(close(left.runs[0].glyphs[0].x, 30.0));
    assert!(close(left.width, plain.width + 30.0));

    // The first line alone is indented further, or less.
    let first = indented(
        ParagraphAttributes {
            left_indent: 30.0,
            first_line_indent: 20.0,
            ..Default::default()
        },
        &options(),
    );
    assert!(close(first.lines[0].x, 50.0) && close(first.lines[1].x, 30.0));
    let hanging = indented(
        ParagraphAttributes {
            left_indent: 30.0,
            first_line_indent: -30.0,
            ..Default::default()
        },
        &options(),
    );
    assert!(close(hanging.lines[0].x, 0.0) && close(hanging.lines[1].x, 30.0));

    // The right indent keeps lines from the right edge.
    let right = indented(
        ParagraphAttributes {
            alignment: Alignment::Right,
            right_indent: 25.0,
            ..Default::default()
        },
        &wrapped(plain.width + 100.0),
    );
    for line in &right.lines {
        assert!(close(line.x + line.width, plain.width + 75.0));
    }
    let narrow = indented(
        ParagraphAttributes {
            left_indent: 10.0,
            right_indent: 25.0,
            ..Default::default()
        },
        &wrapped(plain.width),
    );
    assert!(narrow.lines.len() > 2);
    for line in &narrow.lines {
        assert!(line.x >= 9.99 && line.x + line.width <= plain.width - 24.99);
    }
}

#[test]
fn a_missing_font_is_substituted_and_reported() {
    let name = "NoSuchFontAnywhere-BoldItalic";
    let text = with_stretch("one two one", 4..7, |a| a.font = Some("AlsoMissing".into()));
    let layout = set(
        &text,
        &LayoutOptions {
            default_font: name.into(),
            ..options()
        },
    );
    // Each is reported once, however many runs asked for it.
    let requested: Vec<&str> = layout
        .substitutions
        .iter()
        .map(|substitution| substitution.requested.as_str())
        .collect();
    assert_eq!(requested, [name, "AlsoMissing"]);
    for substitution in &layout.substitutions {
        assert!(!substitution.family.is_empty());
    }
    // The style in the name survives the loss of the font.
    assert_eq!(layout.runs.len(), 3);
    assert!(layout.runs[0].weight >= 700.0 && layout.runs[0].italic);
    assert!(layout.runs[1].weight < 700.0 && !layout.runs[1].italic);
}

#[test]
fn a_font_is_found_by_family_or_by_postscript_name() {
    // Whatever this machine draws plain text in is a font it has.
    let found = set_plain("x", &options());
    let family = found.runs[0].family.clone();
    let postscript = postscript_of(&found.runs[0]);
    assert!(!family.is_empty() && !postscript.is_empty());

    let by_postscript = set(
        &styled("x", |a| a.font = Some(postscript.clone())),
        &options(),
    );
    assert_eq!(by_postscript.substitutions, []);
    assert_eq!(postscript_of(&by_postscript.runs[0]), postscript);
    assert_eq!(by_postscript.runs[0].family, family);

    let by_family = set(&styled("x", |a| a.font = Some(family.clone())), &options());
    assert_eq!(by_family.substitutions, []);
    assert_eq!(by_family.runs[0].family, family);
}

#[test]
fn a_font_that_is_found_is_the_font_that_draws() {
    // Fonts that many machines have. Any of them this machine has must come
    // out as itself, including those whose family has another face of the
    // same weight, slant and width, as Avenir has in Book and Roman.
    let names = [
        "Avenir-Roman",
        "Avenir-Book",
        "Avenir-Heavy",
        "HelveticaNeue",
        "HelveticaNeue-Bold",
        "HelveticaNeue-Medium",
        "HelveticaNeue-MediumItalic",
        "Helvetica",
        "Helvetica-Bold",
        "ArialMT",
        "Arial-BoldMT",
        "TimesNewRomanPSMT",
        "Courier",
        "DejaVuSans",
        "DejaVuSans-Bold",
        "LiberationSans",
        "LiberationSans-Bold",
        "NotoSans-Regular",
    ];
    let mut found = Vec::new();
    for name in names {
        if !fonts().face(name).exact {
            continue;
        }
        let layout = set(&styled("Hx", |a| a.font = Some(name.into())), &options());
        assert_eq!(layout.substitutions, [], "{name}");
        assert_eq!(postscript_of(&layout.runs[0]), name);
        found.push(name);
    }
    if cfg!(target_os = "macos") {
        // These come with the system, so the test cannot pass by finding
        // nothing.
        assert!(found.contains(&"Avenir-Roman") && found.contains(&"Avenir-Book"));
        assert!(found.contains(&"HelveticaNeue-MediumItalic"));
    }
}

#[test]
fn bold_asked_of_a_named_face_looks_to_its_family() {
    let found = set_plain("x", &options());
    let postscript = postscript_of(&found.runs[0]);
    let bold = set(
        &styled("x", |a| {
            a.font = Some(postscript.clone());
            a.bold = true;
        }),
        &options(),
    );
    assert_eq!(bold.substitutions, []);
    assert_eq!(bold.runs[0].family, found.runs[0].family);
    assert!(bold.runs[0].weight >= 700.0);
    // Either the family has a bold face, or the renderer is told to fake
    // one, or the face was heavy enough already.
    let face_changed = postscript_of(&bold.runs[0]) != postscript;
    assert!(face_changed || bold.runs[0].synthesis.embolden || found.runs[0].weight >= 500.0);
}

#[test]
fn registered_fonts_are_enough() {
    let found = set_plain("x", &options());
    let postscript = postscript_of(&found.runs[0]);
    let data = found.runs[0].font.data.data().to_vec();

    let mut bundled = Fonts::empty();
    assert_eq!(bundled.register(vec![1, 2, 3]), Vec::<String>::new());
    let families = bundled.register(data);
    assert!(families.contains(&found.runs[0].family), "{families:?}");

    let text = styled("x", |a| a.font = Some(postscript.clone()));
    let layout = bundled.layout(&text, &options());
    check("x", &layout);
    assert_eq!(layout.substitutions, []);
    assert_eq!(layout.runs.len(), 1);
    assert_eq!(postscript_of(&layout.runs[0]), postscript);
    assert!(close(layout.width, found.width));
    assert!(close(layout.height, found.height));

    // A font that is missing draws nothing until a family is named to stand
    // in for it.
    let missing = styled("x", |a| a.font = Some("NoSuchFontAnywhere".into()));
    assert!(bundled.layout(&missing, &options()).runs.is_empty());
    assert!(!bundled.set_fallback("No Such Family Anywhere"));
    assert!(bundled.set_fallback(&found.runs[0].family));
    let layout = bundled.layout(&missing, &options());
    check("x", &layout);
    assert_eq!(layout.runs.len(), 1);
    assert_eq!(layout.runs[0].family, found.runs[0].family);
    assert_eq!(
        layout.substitutions,
        [Substitution {
            requested: "NoSuchFontAnywhere".into(),
            family: found.runs[0].family.clone(),
        }]
    );
}

#[test]
fn having_no_fonts_is_survived() {
    let mut none = Fonts::empty();
    let layout = none.layout(&AttributedText::plain("one\ntwo"), &options());
    check("one\ntwo", &layout);
    assert_eq!(layout.lines.len(), 2);
    assert!(layout.runs.is_empty());
    assert!(layout.height > 0.0);
    assert_eq!(layout.substitutions.len(), 1);
}

#[test]
fn an_inconsistent_text_is_set_without_its_styles() {
    let mut text = AttributedText::plain("hello world");
    text.runs[0].range = 3..400;
    text.runs[0].attributes.size = Some(99.0);
    text.paragraphs.clear();
    assert!(!text.is_consistent());
    let layout = set(&text, &options());
    let plain = set_plain("hello world", &options());
    assert!(close(layout.width, plain.width));
    assert!(close(layout.height, plain.height));
}

#[test]
fn wild_numbers_are_survived() {
    let wild = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1.0,
        0.0,
        1e-300,
        1e300,
    ];
    for number in wild {
        let text = AttributedText::uniform(
            format!("{PANGRAM}\n{PANGRAM}"),
            CharacterAttributes {
                size: Some(number),
                kerning: Some(number),
                baseline_shift: number,
                ..Default::default()
            },
            ParagraphAttributes {
                line_height: LineHeight::Exactly(number),
                line_spacing: number,
                space_before: number,
                space_after: number,
                left_indent: number,
                first_line_indent: number,
                right_indent: number,
                ..Default::default()
            },
        );
        for line_height in [
            LineHeight::Multiple(number),
            LineHeight::AtLeast(number),
            LineHeight::Exactly(number),
        ] {
            let mut text = text.clone();
            for paragraph in &mut text.paragraphs {
                paragraph.attributes.line_height = line_height;
            }
            set(
                &text,
                &LayoutOptions {
                    max_width: Some(number),
                    default_size: number,
                    default_color: [number as f32; 4],
                    ..options()
                },
            );
        }
    }
}

#[test]
fn more_styles_than_parley_counts_are_survived() {
    // Every space bold and every letter not, in one long paragraph.
    let length = MAX_STYLES + 500;
    let bold = CharacterAttributes {
        bold: true,
        ..Default::default()
    };
    let text = AttributedText {
        runs: (0..length)
            .map(|at| Run {
                range: at..at + 1,
                attributes: if at % 2 == 0 {
                    CharacterAttributes::default()
                } else {
                    bold.clone()
                },
            })
            .collect(),
        ..AttributedText::plain("a ".repeat(length / 2))
    };
    assert!(text.is_consistent());
    let layout = set(&text, &wrapped(500.0));
    assert!(layout.lines.len() > 10);
}

#[test]
fn text_read_from_rtf_is_set() {
    let rtf = concat!(
        r"{\rtf1\ansi\ansicpg1252\cocoartf2578{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;}",
        r"{\colortbl;\red255\green255\blue255;\red83\green83\blue83;}",
        r"{\*\expandedcolortbl;;\cssrgb\c40000\c40000\c40000;}",
        r"\pard\qr\partightenfactor0\f0\fs86 \cf2 Garage\",
        "\n",
        r"\pard\qc\fs24 \cf0 for \b two\b0  cars}",
    );
    let text = rtf::read_attributed(rtf).attributed;
    let layout = set(&text, &options());
    assert_eq!(layout.lines.len(), 2);
    let seen: Vec<_> = layout
        .runs
        .iter()
        .map(|run| (run.text.as_str(), run.size, run.weight >= 700.0, run.color))
        .collect();
    assert_eq!(
        seen,
        [
            ("Garage", 43.0, false, [0.4, 0.4, 0.4, 1.0]),
            ("for ", 12.0, false, [0.0, 0.0, 0.0, 1.0]),
            ("two", 12.0, true, [0.0, 0.0, 0.0, 1.0]),
            (" cars", 12.0, false, [0.0, 0.0, 0.0, 1.0]),
        ]
    );
    // The first line is at the right, and the second is centred under it.
    let (first, second) = (&layout.lines[0], &layout.lines[1]);
    assert!(close(first.x + first.width, layout.width));
    assert!(close(second.x + second.width / 2.0, layout.width / 2.0));
    assert!(first.bottom - first.top > 2.0 * (second.bottom - second.top));
}

#[test]
fn scrambled_documents_are_set() {
    for seed in 0..400 {
        let text = rtf::read_attributed(&rtf::scrambled(seed)).attributed;
        for options in [options(), wrapped(60.0)] {
            let layout = set(&text, &options);
            let drawn = text.text.chars().any(|c| !c.is_whitespace());
            assert!(!drawn || !layout.runs.is_empty(), "{:?}", text.text);
        }
    }
}

#[test]
fn a_name_comes_apart_into_words() {
    assert_eq!(words("HelveticaNeue"), ["Helvetica", "Neue"]);
    assert_eq!(words("SFProText"), ["SF", "Pro", "Text"]);
    assert_eq!(words("BoldItalicMT"), ["Bold", "Italic", "MT"]);
    assert_eq!(words("Times New Roman"), ["Times", "New", "Roman"]);
    assert_eq!(words("W3"), ["W3"]);
    assert_eq!(words("Semi-Bold_It"), ["Semi", "Bold", "It"]);
    assert_eq!(words("helvetica"), ["helvetica"]);
    assert_eq!(words(""), Vec::<&str>::new());
    assert_eq!(words("\u{c9}t\u{e9}Neuf"), ["\u{c9}t\u{e9}", "Neuf"]);
}

#[test]
fn the_words_of_a_name_say_its_style() {
    let parse = |style: &str| {
        let traits = Traits::parse(&words(style));
        (
            traits.weight.value(),
            traits.style != FontStyle::Normal,
            traits.width.ratio(),
        )
    };
    assert_eq!(parse(""), (400.0, false, 1.0));
    assert_eq!(parse("Regular"), (400.0, false, 1.0));
    assert_eq!(parse("Bold"), (700.0, false, 1.0));
    assert_eq!(parse("BoldItalic"), (700.0, true, 1.0));
    assert_eq!(parse("BoldItalicMT"), (700.0, true, 1.0));
    assert_eq!(parse("Heavy"), (800.0, false, 1.0));
    assert_eq!(parse("Medium"), (500.0, false, 1.0));
    assert_eq!(parse("Light"), (300.0, false, 1.0));
    assert_eq!(parse("UltraLight"), (200.0, false, 1.0));
    assert_eq!(parse("DemiBold"), (600.0, false, 1.0));
    assert_eq!(parse("Semibold"), (600.0, false, 1.0));
    assert_eq!(parse("SemiBoldIt"), (600.0, true, 1.0));
    assert_eq!(parse("Oblique"), (400.0, true, 1.0));
    assert_eq!(parse("CondensedBold"), (700.0, false, 0.75));
    assert_eq!(parse("ExtraCondensed"), (400.0, false, 0.625));
    assert_eq!(parse("CondensedBlack"), (900.0, false, 0.75));
    assert_eq!(parse("W3"), (300.0, false, 1.0));
    assert_eq!(parse("W7"), (700.0, false, 1.0));
    // Words that say nothing about style are passed over.
    assert_eq!(parse("Blackoak"), (400.0, false, 1.0));
    assert_eq!(parse("Wonderful"), (400.0, false, 1.0));
}

#[test]
fn a_face_is_taken_out_of_its_file_whole() {
    let found = set_plain("x", &options());
    let font = &found.runs[0].font;
    let original = FontRef::from_index(font.data.data(), font.index).unwrap();
    let copy = lone_face(font.data.data(), font.index).unwrap();
    // The copy is a font file with one face, not a collection.
    let alone = FontRef::new(&copy).unwrap();
    assert_eq!(alone.ttc_index(), None);
    let records = original.table_directory.table_records();
    assert_eq!(alone.table_directory.table_records().len(), records.len());
    for record in records {
        let tag = record.tag();
        assert_eq!(
            alone.table_data(tag).unwrap().as_bytes(),
            original.table_data(tag).unwrap().as_bytes(),
            "{tag}"
        );
    }
    assert_eq!(
        name_of(&copy, 0, StringId::POSTSCRIPT_NAME),
        Some(postscript_of(&found.runs[0]))
    );

    // What is not a font has no faces to take.
    assert_eq!(lone_face(b"not a font", 0), None);
    assert_eq!(lone_face(&copy, 1), None);
    assert_eq!(lone_face(&copy[..copy.len() / 2], 0), None);
}

#[test]
fn symbols_are_told_from_writing() {
    for symbol in [
        '→', '✓', '★', '☎', '⌘', '∑', '◆', '❶', '☐', '•', '™', '\u{FFFD}',
    ] {
        assert!(is_symbol(symbol), "{symbol}");
    }
    // Letters of any script are not symbols, and nor is the punctuation of
    // ordinary prose, or anything invisible.
    for other in [
        'a', '1', ' ', '.', 'é', 'я', '中', 'ش', '—', '“', '’', '…', '\u{200B}', '\u{200D}',
        '\u{2028}', '🙂',
    ] {
        assert!(!is_symbol(other), "{other:?}");
    }

    fn stretches(text: &str) -> Vec<(&str, bool)> {
        symbol_stretches(text, 0..text.len())
            .into_iter()
            .map(|(range, symbols)| (&text[range], symbols))
            .collect()
    }
    assert_eq!(stretches("done"), [("done", false)]);
    assert_eq!(
        stretches("a → b ✓✓"),
        [("a ", false), ("→", true), (" b ", false), ("✓✓", true)]
    );
    // A mark that goes with a symbol stays with it.
    assert_eq!(
        stretches("⚠\u{FE0F}!e\u{301}"),
        [("⚠\u{FE0F}", true), ("!e\u{301}", false)]
    );
    // The stretches cover the range they were given and no more.
    let text = "x→y";
    assert_eq!(
        symbol_stretches(text, 1..4),
        [(1..4, true)],
        "the arrow is three bytes"
    );
    assert_eq!(symbol_stretches(text, 2..2), [(2..2, false)]);
    assert_eq!(symbol_stretches(text, 9..12), [(9..12, false)]);
}

#[test]
fn a_symbol_the_font_lacks_is_drawn_in_a_family_of_last_resort() {
    let system_resorts = fonts().last_resorts().to_vec();
    // Every family of last resort is one this machine has.
    for family in &system_resorts {
        assert!(
            LAST_RESORTS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(family))
        );
    }

    let symbols = ["✓", "→", "★", "☎", "⌘", "☐", "⚠", "❶"];
    let mut helped = None;
    for symbol in symbols {
        let text = format!("a {symbol} b");
        let layout = set_plain(&text, &options());
        // Every family that is reported is of the list, and drew something.
        for family in &layout.last_resorts {
            assert!(system_resorts.contains(family), "{family}");
            assert!(layout.runs.iter().any(|run| &run.family == family));
        }
        // The writing around a symbol is in the font it was before.
        let plain = set_plain("a", &options());
        assert_eq!(layout.runs[0].family, plain.runs[0].family, "{symbol}");
        let symbol_run = layout
            .runs
            .iter()
            .find(|run| run.text == symbol)
            .unwrap_or_else(|| panic!("{symbol} has no run of its own: {:?}", layout.runs));
        if system_resorts.contains(&symbol_run.family) && symbol_run.family != plain.runs[0].family
        {
            assert_eq!(
                layout.last_resorts,
                std::slice::from_ref(&symbol_run.family)
            );
            assert_eq!(layout.missing, 0, "{symbol}");
            helped.get_or_insert((symbol, plain.runs[0].clone(), symbol_run.clone()));
        }
    }
    // macOS always has Lucida Grande and Apple Symbols, and Helvetica Neue
    // has none of these symbols.
    if cfg!(target_os = "macos") {
        assert!(helped.is_some());
    }
    let Some((symbol, plain, resort)) = helped else {
        eprintln!("no family of last resort helped here: {system_resorts:?}");
        return;
    };

    // The same with two fonts and nothing else, so that nothing but the
    // list of last resorts can have found the second.
    let text = AttributedText::plain(format!("a {symbol} b"));
    let mut alone = Fonts::empty();
    alone.register(plain.font.data.data().to_vec());
    assert!(alone.set_fallback(&plain.family));
    assert!(alone.last_resorts().is_empty());
    let without = alone.layout(&text, &options());
    assert_eq!(without.missing, 1, "{symbol}");
    assert!(without.last_resorts.is_empty());

    alone.register(resort.font.data.data().to_vec());
    assert_eq!(alone.last_resorts(), std::slice::from_ref(&resort.family));
    let with = alone.layout(&text, &options());
    assert_eq!(with.missing, 0);
    assert_eq!(with.last_resorts, std::slice::from_ref(&resort.family));
    let families: Vec<&str> = with.runs.iter().map(|run| run.family.as_str()).collect();
    assert_eq!(families, [&plain.family, &resort.family, &plain.family]);
    let texts: Vec<&str> = with.runs.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(texts, ["a ", symbol, " b"]);

    // Asked for by name, a family of last resort is not a last resort.
    let postscript = postscript_of(&resort);
    let named = styled(symbol, |a| a.font = Some(postscript.clone()));
    let layout = alone.layout(&named, &options());
    assert!(layout.last_resorts.is_empty(), "{:?}", layout.last_resorts);
    assert_eq!(layout.missing, 0);
}

#[test]
fn lines_are_broken_to_the_room_each_is_given() {
    let text = AttributedText::plain(format!(
        "{PANGRAM} {PANGRAM} {PANGRAM}\nand a second paragraph"
    ));

    // The same room for every line is the same as a width.
    let plain = set(&text, &wrapped(200.0));
    let mut asked = Vec::new();
    let even = fonts().layout_in(&text, &wrapped(200.0), &mut |top, height| {
        asked.push((top, height));
        Place {
            top,
            x: 0.0,
            width: 200.0,
        }
    });
    check(&text.text, &even);
    let ranges = |layout: &Layout| -> Vec<Range<usize>> {
        layout.lines.iter().map(|line| line.range.clone()).collect()
    };
    assert_eq!(ranges(&even), ranges(&plain));
    assert!(close(even.height, plain.height));
    for (a, b) in even.lines.iter().zip(&plain.lines) {
        assert!(close(a.top, b.top) && close(a.x, b.x) && close(a.width, b.width));
    }
    // Every line was asked about, from the top down.
    assert!(asked.len() >= even.lines.len());
    assert_eq!(asked[0].0, 0.0);
    assert!(asked.iter().all(|(_, height)| *height > 0.0));
    assert!(asked.windows(2).all(|pair| pair[0].0 <= pair[1].0));

    // Room that widens down the page, as under the point of a triangle,
    // and starts further left as it does.
    let room = |top: f64| (300.0 - top * 2.0, 60.0 + top * 4.0);
    let widening = fonts().layout_in(&text, &wrapped(500.0), &mut |top, _| {
        let (x, width) = room(top);
        Place { top, x, width }
    });
    check(&text.text, &widening);
    assert!(widening.lines.len() > 3);
    for line in &widening.lines {
        let (x, width) = room(line.top);
        assert!(
            line.x >= x - 0.01 && line.x + line.width <= x + width + 0.01,
            "{line:?} is outside {x}..{}",
            x + width
        );
    }
    // The first line has the least room and holds the fewest characters.
    let lengths: Vec<usize> = widening.lines.iter().map(|line| line.range.len()).collect();
    assert!(lengths[0] < lengths[2], "{lengths:?}");
    // The glyphs are where their lines are.
    for run in &widening.runs {
        let line = widening
            .lines
            .iter()
            .find(|line| line.top <= run.baseline && run.baseline <= line.bottom)
            .expect("a run on no line");
        assert!(run.x >= line.x - 0.01 && run.x + run.advance <= line.x + line.width + 20.0);
    }

    // A centred paragraph is centred in the room each line has.
    let centred = LayoutOptions {
        default_alignment: Alignment::Center,
        ..wrapped(500.0)
    };
    let layout = fonts().layout_in(&text, &centred, &mut |top, _| Place {
        top,
        x: 100.0,
        width: 300.0,
    });
    for line in &layout.lines {
        assert!(close(line.x + line.width / 2.0, 250.0), "{line:?}");
    }
}

#[test]
fn a_line_goes_as_far_down_as_it_is_sent() {
    let text = AttributedText::plain(format!("{PANGRAM} {PANGRAM}"));
    // No line may start between 30 and 100 points down.
    let layout = fonts().layout_in(&text, &wrapped(150.0), &mut |top, height| {
        let top = if top + height > 30.0 && top < 100.0 {
            100.0
        } else {
            top
        };
        Place {
            top,
            x: 0.0,
            width: 150.0,
        }
    });
    check(&text.text, &layout);
    assert!(layout.lines.len() > 3);
    assert_eq!(layout.lines[0].top, 0.0);
    for line in &layout.lines {
        assert!(line.bottom <= 30.01 || line.top >= 100.0, "{line:?}");
    }
    assert!(layout.lines.iter().any(|line| line.top == 100.0));
    assert!(layout.height > 100.0);

    // Answers that are not places at all are survived: lines never go up,
    // and the text is all set.
    let wild = [
        Place {
            top: f64::NAN,
            x: f64::NAN,
            width: f64::NAN,
        },
        Place {
            top: -500.0,
            x: -1e300,
            width: -5.0,
        },
        Place {
            top: f64::INFINITY,
            x: f64::INFINITY,
            width: f64::INFINITY,
        },
        Place {
            top: 0.0,
            x: 0.0,
            width: 0.0,
        },
    ];
    for place in wild {
        let layout = fonts().layout_in(&text, &wrapped(150.0), &mut |_, _| place);
        check(&text.text, &layout);
    }
    let empty = fonts().layout_in(
        &AttributedText::plain(""),
        &wrapped(150.0),
        &mut |top, _| Place {
            top: top + 7.0,
            x: 0.0,
            width: 10.0,
        },
    );
    check("", &empty);
    assert_eq!(empty.lines[0].top, 7.0);
}

#[test]
fn a_word_too_long_for_a_line_is_broken_and_does_not_stick_out() {
    // OmniGraffle breaks a word that no line has room for, where the line
    // ends: a long name in a small circle goes onto several lines inside it.
    let word = "Incomprehensibilities";
    let text = format!("{word} of it");
    for font in ["HelveticaNeue", "Courier", "DejaVuSans"] {
        for size in [9.0, 16.0, 31.0] {
            let options = |width: Option<f64>| LayoutOptions {
                max_width: width,
                default_font: font.to_owned(),
                default_size: size,
                ..options()
            };
            let whole = set_plain(word, &options(None)).width;
            let width = whole / 2.5;
            let broken = set_plain(&text, &options(Some(width)));
            assert!(broken.lines.len() >= 3, "{font} {size}: {:?}", broken.lines);
            for line in &broken.lines {
                assert!(line.width <= width + 0.5, "{font} {size}: {line:?}");
            }
            assert!(broken.width <= width + 0.5);
            // A word that a line does have room for is left whole.
            let roomy = set_plain(&text, &options(Some(whole + 1.0)));
            assert!(text[roomy.lines[0].range.clone()].starts_with(word));
        }
    }
}

#[test]
fn a_line_that_does_not_fit_moves_down_to_where_it_does() {
    // One long word, and room that grows down the page: 4 points more for
    // every point down. In several fonts, since their lines are of
    // different heights and the first guess at a line's height is right
    // for only some of them. (A font that is not installed is replaced,
    // which is as good a font as any for this.)
    let word = "Incomprehensibilities";
    let text = AttributedText::plain(format!("{word} of it"));
    for font in [
        "HelveticaNeue",
        "Courier",
        "Georgia",
        "Menlo-Regular",
        "DejaVuSans",
    ] {
        for size in [9.0, 16.0, 31.0] {
            let options = |width: Option<f64>| LayoutOptions {
                max_width: width,
                default_font: font.to_owned(),
                default_size: size,
                ..options()
            };
            let natural = set_plain(word, &options(None));
            let needed = natural.width;
            let layout = fonts().layout_in(&text, &options(Some(1000.0)), &mut |top, _| Place {
                top,
                x: 0.0,
                width: 20.0 + top * 4.0,
            });
            check(&text.text, &layout);
            let first = &layout.lines[0];
            // The word is whole, on a line with room for it, and no lower
            // than it had to go by more than a couple of lines.
            assert!(text.text[first.range.clone()].starts_with(word));
            let room = 20.0 + first.top * 4.0;
            assert!(
                first.width <= room + 0.5,
                "{font} {size}: {first:?} in {room}"
            );
            let least = (needed - 20.0) / 4.0;
            assert!(
                first.top >= least - 0.5 && first.top < least + 2.5 * natural.height,
                "{font} {size}: {first:?}, at least {least}"
            );
        }
    }

    // Where there is never more room, the word stays where it was put and
    // spills.
    let narrow = fonts().layout_in(&text, &wrapped(1000.0), &mut |top, _| Place {
        top,
        x: 0.0,
        width: 20.0,
    });
    check(&text.text, &narrow);
    assert_eq!(narrow.lines[0].top, 0.0);
    assert!(narrow.lines[0].width > 20.0);
}

#[test]
fn every_boundary_between_characters_has_a_place_for_a_caret() {
    let mut fonts = Fonts::system();
    let mut text = AttributedText::plain("Save the\nrecord");
    text.restyle(0..4, |attributes| attributes.bold = true);
    let set = fonts.layout(&text, &LayoutOptions::default());
    let mut carets: Vec<(usize, f64)> =
        set.runs.iter().flat_map(|run| run.carets.clone()).collect();
    carets.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    carets.dedup_by_key(|caret| caret.0);
    let offsets: Vec<usize> = carets.iter().map(|caret| caret.0).collect();
    // Every boundary but the line's end before its break, which a line's
    // own range gives.
    for at in [0, 1, 4, 5, 8, 9, 15] {
        assert!(offsets.contains(&at), "{at} in {offsets:?}");
    }
    // Along a line they run left to right.
    let first: Vec<f64> = carets
        .iter()
        .filter(|caret| caret.0 <= 8)
        .map(|caret| caret.1)
        .collect();
    assert!(first.windows(2).all(|pair| pair[0] < pair[1]), "{first:?}");
}

#[test]
fn a_family_is_listed_once_whatever_its_weights() {
    let families = fonts().families();
    assert!(!families.is_empty());
    let names: Vec<&str> = families.iter().map(|(name, _)| name.as_str()).collect();
    // In alphabetical order, each once.
    let lower: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    assert!(lower.windows(2).all(|pair| pair[0] < pair[1]), "{names:?}");
    // No family is another with a weight after it, as fonts name
    // themselves for programs that know only regular and bold.
    const WEIGHTS: [&str; 12] = [
        "Thin",
        "Hair",
        "ExtraLight",
        "Light",
        "Book",
        "Medium",
        "SemiBold",
        "Bold",
        "ExtraBold",
        "Black",
        "Heavy",
        "UltraLight",
    ];
    // A font that calls its own typographic family so is another matter:
    // a Mac has Arial Black, a family of one face, beside Arial.
    let mut doubtful = Vec::new();
    for name in &names {
        for weight in WEIGHTS {
            if let Some(base) = name.strip_suffix(&format!(" {weight}"))
                && names.contains(&base)
            {
                doubtful.push((*name).to_owned());
            }
        }
    }
    let mut fonts = fonts();
    for name in doubtful {
        let family = fonts
            .context
            .collection
            .family_by_name(&name)
            .unwrap_or_else(|| panic!("{name} is listed and is no family"));
        for font in family.fonts() {
            let data = font
                .load(Some(&mut fonts.context.source_cache))
                .unwrap_or_else(|| panic!("a face of {name} cannot be read"));
            let own = name_of(data.data(), font.index(), StringId::TYPOGRAPHIC_FAMILY_NAME)
                .or_else(|| name_of(data.data(), font.index(), StringId::FAMILY_NAME));
            assert!(
                own.is_some_and(|own| own.eq_ignore_ascii_case(&name)),
                "{name} is listed beside the family it is a weight of"
            );
        }
    }
    // Each is set by the PostScript name of one of its faces.
    assert!(
        families
            .iter()
            .all(|(_, postscript)| !postscript.is_empty())
    );
}

/// A text measured is the size its layout is, and measured again the same
/// way is remembered; set another way it is measured afresh (4 December
/// 2026).
#[test]
fn a_text_measured_is_its_layouts_size_and_is_remembered() {
    let mut fonts = fonts();
    let text = AttributedText::plain("Save the record and go on");
    let wide = LayoutOptions::default();
    let narrow = LayoutOptions {
        max_width: Some(60.0),
        ..LayoutOptions::default()
    };
    let laid = fonts.layout(&text, &wide);
    let measured = fonts.measure("one", &text, &wide);
    assert_eq!((measured.width, measured.height), (laid.width, laid.height));
    assert_eq!(measured.substitutions, laid.substitutions);
    assert_eq!(fonts.measure("one", &text, &wide), measured);
    let wrapped = fonts.layout(&text, &narrow);
    let measured = fonts.measure("one", &text, &narrow);
    assert_eq!(
        (measured.width, measured.height),
        (wrapped.width, wrapped.height)
    );
}
