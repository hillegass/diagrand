//! Writing text as RTF.
//!
//! A document keeps the text of a shape as a Cocoa RTF document. This
//! writes one for text in a single style ([`write_plain`]), and for text of
//! as many styles as an [`AttributedText`] holds ([`write_attributed`]).
//!
//! The form follows what Cocoa writes and OmniGraffle has been seen to
//! accept: a font table, a color table in two forms, paragraph styles, and
//! the text with everything outside ASCII as UTF-16 escapes. Text of
//! several styles puts each run in a group of its own, which Cocoa does
//! not; that OmniGraffle reads it so is still to be seen.

use std::fmt::Write as _;

use crate::attributed::{
    Alignment, AttributedText, CharacterAttributes, Color, ColorSpace, LineHeight,
    ParagraphAttributes, ScriptPosition,
};

/// One style for a whole text.
#[derive(Debug, Clone, PartialEq)]
pub struct PlainStyle {
    /// The PostScript name of the font.
    pub font: String,
    /// The size in points.
    pub size: f64,
    /// Red, green, blue and alpha in sRGB, each from 0 to 1.
    pub color: [f64; 4],
    pub alignment: Alignment,
}

impl Default for PlainStyle {
    /// What OmniGraffle gives new text: Helvetica Neue at 16 points, black,
    /// centred.
    fn default() -> Self {
        Self {
            font: "HelveticaNeue".to_owned(),
            size: 16.0,
            color: [0.0, 0.0, 0.0, 1.0],
            alignment: Alignment::Center,
        }
    }
}

/// A number from 0 to 1, whatever it was given.
fn unit(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Writes text in one style as an RTF document.
///
/// A font name is written as far as it is plain: the characters that would
/// end it or open a group are left out, so no name can break the document.
pub fn write_plain(text: &str, style: &PlainStyle) -> String {
    let backslash = '\\';
    let mut rtf = String::new();
    let font: String = style
        .font
        .chars()
        .filter(|c| !matches!(c, ';' | '{' | '}' | '\\') && !c.is_control())
        .collect();
    let font = if font.trim().is_empty() {
        PlainStyle::default().font
    } else {
        font
    };
    let [red, green, blue, alpha] = style.color.map(unit);
    let byte = |value: f64| (value * 255.0).round() as u8;
    let part = |value: f64| (value * 100_000.0).round() as u32;
    // Sizes are written in half points.
    let size = if style.size.is_finite() && style.size > 0.0 {
        style.size.min(4000.0)
    } else {
        PlainStyle::default().size
    };
    let half_points = (size * 2.0).round().max(1.0) as u32;
    let alignment = match style.alignment {
        Alignment::Left => "ql",
        Alignment::Center => "qc",
        Alignment::Right => "qr",
        Alignment::Justified => "qj",
        Alignment::Natural => "qnatural",
    };

    // The color table has white first, as Cocoa writes it, and then the
    // color of the text; the expanded table says which space that is in.
    let _ = write!(
        rtf,
        "{{{b}rtf1{b}ansi{b}ansicpg1252{b}cocoartf2822\n\
         {b}cocoatextscaling0{b}cocoaplatform0{{{b}fonttbl{b}f0{b}fnil{b}fcharset0 {font};}}\n\
         {{{b}colortbl;{b}red255{b}green255{b}blue255;{b}red{}{b}green{}{b}blue{};}}\n\
         {{{b}*{b}expandedcolortbl;;{b}cssrgb{b}c{}{b}c{}{b}c{}",
        byte(red),
        byte(green),
        byte(blue),
        part(red),
        part(green),
        part(blue),
        b = backslash,
    );
    if alpha < 1.0 {
        let _ = write!(rtf, "{backslash}c{}", part(alpha));
    }
    let _ = write!(
        rtf,
        ";}}\n{b}pard{b}{alignment}{b}partightenfactor0\n\n{b}f0{b}fs{half_points} {b}cf2 ",
        b = backslash,
    );

    push_text(&mut rtf, text);
    rtf.push('}');
    rtf
}

/// Writes the characters of a text, escaped as RTF needs them.
fn push_text(rtf: &mut String, text: &str) {
    let backslash = '\\';
    for character in text.chars() {
        match character {
            '\n' => {
                // A backslash at the end of a line is a paragraph break.
                rtf.push(backslash);
                rtf.push('\n');
            }
            '\t' => {
                let _ = write!(rtf, "{backslash}tab ");
            }
            '\\' | '{' | '}' => {
                rtf.push(backslash);
                rtf.push(character);
            }
            c if (c as u32) < 32 || c as u32 == 127 => {
                let _ = write!(rtf, "{backslash}'{:02x}", c as u32);
            }
            c if c.is_ascii() => rtf.push(c),
            c => {
                // UTF-16, each unit as a signed 16-bit number, with nothing
                // to skip after it.
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(rtf, "{backslash}uc0{backslash}u{} ", *unit as i16);
                }
            }
        }
    }
}

/// A font's name as far as it is plain: the characters that would end it
/// or open a group are left out, so no name can break the document.
fn plain_name(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, ';' | '{' | '}' | '\\') && !c.is_control())
        .collect()
}

/// A length in points as twentieths of a point, which is how RTF states
/// most lengths, within what its numbers can hold.
fn twips(points: f64) -> i32 {
    if points.is_finite() {
        (points * 20.0).round().clamp(-1_000_000.0, 1_000_000.0) as i32
    } else {
        0
    }
}

/// Writes text of any number of styles as an RTF document, so that reading
/// it back ([`read_attributed`](crate::rtf::read_attributed)) gives the
/// same text, runs and paragraphs. Each run is a group of its own, so that
/// what it does not state it does not have, and each paragraph begins by
/// stating its own formatting in full.
pub fn write_attributed(text: &AttributedText) -> String {
    let backslash = '\\';
    // The fonts and the colors the runs use, each once, in the order met.
    let mut fonts: Vec<String> = Vec::new();
    let mut colors: Vec<Color> = Vec::new();
    for run in &text.runs {
        if let Some(font) = &run.attributes.font {
            let font = plain_name(font);
            if !font.trim().is_empty() && !fonts.contains(&font) {
                fonts.push(font);
            }
        }
        if let Some(color) = run.attributes.color
            && !colors.contains(&color)
        {
            colors.push(color);
        }
    }

    let mut rtf = String::new();
    let _ = write!(
        rtf,
        "{{{b}rtf1{b}ansi{b}ansicpg1252{b}cocoartf2822\n\
         {b}cocoatextscaling0{b}cocoaplatform0{{{b}fonttbl",
        b = backslash,
    );
    for (number, font) in fonts.iter().enumerate() {
        let _ = write!(
            rtf,
            "{backslash}f{number}{backslash}fnil{backslash}fcharset0 {font};"
        );
    }
    // The classic table first, its first entry the default color; then
    // Cocoa's own, which says which space each is in. A color of the
    // classic table alone has an empty entry there, and is read from the
    // classic table.
    let _ = write!(rtf, "}}\n{{{backslash}colortbl;");
    let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    for color in &colors {
        let _ = write!(
            rtf,
            "{b}red{}{b}green{}{b}blue{};",
            byte(color.red),
            byte(color.green),
            byte(color.blue),
            b = backslash,
        );
    }
    let _ = write!(rtf, "}}\n{{{backslash}*{backslash}expandedcolortbl;");
    let part = |value: f64| {
        if value.is_finite() {
            (value.clamp(0.0, 1.0) * 100_000.0).round() as u32
        } else {
            0
        }
    };
    for color in &colors {
        let components: &[f64] = match color.space {
            ColorSpace::Classic => &[],
            ColorSpace::GenericGray => &[color.red],
            _ => &[color.red, color.green, color.blue],
        };
        let space = match color.space {
            ColorSpace::Classic => "",
            ColorSpace::Srgb => "cssrgb",
            ColorSpace::GenericRgb => "csgenericrgb",
            ColorSpace::DisplayP3 => "cspthree",
            ColorSpace::GenericGray => "csgray",
        };
        if !space.is_empty() {
            let _ = write!(rtf, "{backslash}{space}");
            for component in components {
                let _ = write!(rtf, "{backslash}c{}", part(*component));
            }
            if color.alpha < 1.0 {
                let _ = write!(rtf, "{backslash}c{}", part(color.alpha));
            }
        }
        rtf.push(';');
    }
    rtf.push_str("}\n");

    for paragraph in &text.paragraphs {
        push_paragraph(&mut rtf, &paragraph.attributes);
        for run in &text.runs {
            let start = run.range.start.max(paragraph.range.start);
            let end = run.range.end.min(paragraph.range.end);
            if start >= end {
                continue;
            }
            rtf.push('{');
            let before = rtf.len();
            push_character(&mut rtf, &run.attributes, &fonts, &colors);
            // A space ends the last control word; with none, it would be
            // part of the text.
            if rtf.len() > before {
                rtf.push(' ');
            }
            push_text(&mut rtf, &text.text[start..end]);
            rtf.push('}');
        }
    }
    rtf.push('}');
    rtf
}

/// States the formatting of a paragraph, from nothing.
fn push_paragraph(rtf: &mut String, paragraph: &ParagraphAttributes) {
    let backslash = '\\';
    let alignment = match paragraph.alignment {
        Alignment::Left => "ql",
        Alignment::Center => "qc",
        Alignment::Right => "qr",
        Alignment::Justified => "qj",
        Alignment::Natural => "qnatural",
    };
    let _ = write!(rtf, "{backslash}pard{backslash}{alignment}");
    match paragraph.line_height {
        LineHeight::Natural => {}
        LineHeight::Multiple(multiple) => {
            let lines = if multiple.is_finite() {
                (multiple * 240.0).round().clamp(0.0, 1_000_000.0) as i32
            } else {
                0
            };
            let _ = write!(rtf, "{backslash}sl{lines}{backslash}slmult1");
        }
        LineHeight::AtLeast(points) => {
            let _ = write!(rtf, "{backslash}sl{}", twips(points).max(0));
        }
        LineHeight::Exactly(points) => {
            let _ = write!(rtf, "{backslash}sl-{}", twips(points).max(0));
        }
    }
    for (word, points) in [
        ("slleading", paragraph.line_spacing),
        ("sb", paragraph.space_before),
        ("sa", paragraph.space_after),
        ("li", paragraph.left_indent),
        ("fi", paragraph.first_line_indent),
        ("ri", paragraph.right_indent),
    ] {
        let twips = twips(points);
        if twips != 0 {
            let _ = write!(rtf, "{backslash}{word}{twips}");
        }
    }
    rtf.push('\n');
}

/// States the formatting of a run, from nothing: what it does not say, it
/// does not have.
fn push_character(
    rtf: &mut String,
    character: &CharacterAttributes,
    fonts: &[String],
    colors: &[Color],
) {
    let backslash = '\\';
    if let Some(number) = character
        .font
        .as_deref()
        .and_then(|font| fonts.iter().position(|known| *known == plain_name(font)))
    {
        let _ = write!(rtf, "{backslash}f{number}");
    }
    if let Some(size) = character
        .size
        .filter(|size| size.is_finite() && *size > 0.0)
    {
        let size = size.min(4000.0);
        let half_points = (size * 2.0).round().max(1.0) as i32;
        let _ = write!(rtf, "{backslash}fs{half_points}");
        // Half points are too coarse for this size: Cocoa then states it
        // exactly as well, in thousandths.
        if f64::from(half_points) != size * 2.0 {
            let _ = write!(rtf, "{backslash}fsmilli{}", (size * 1000.0).round() as i32);
        }
    }
    if let Some(index) = character
        .color
        .and_then(|color| colors.iter().position(|known| *known == color))
    {
        let _ = write!(rtf, "{backslash}cf{}", index + 1);
    }
    for (on, word) in [
        (character.bold, "b"),
        (character.italic, "i"),
        (character.underline, "ul"),
        (character.strikethrough, "strike"),
    ] {
        if on {
            let _ = write!(rtf, "{backslash}{word}");
        }
    }
    if let Some(kerning) = character.kerning {
        let _ = write!(rtf, "{backslash}expndtw{}", twips(kerning));
    }
    let raised = if character.baseline_shift.is_finite() {
        (character.baseline_shift * 2.0)
            .round()
            .clamp(-100_000.0, 100_000.0) as i32
    } else {
        0
    };
    if raised > 0 {
        let _ = write!(rtf, "{backslash}up{raised}");
    } else if raised < 0 {
        let _ = write!(rtf, "{backslash}dn{}", -raised);
    }
    match character.script {
        ScriptPosition::Normal => {}
        ScriptPosition::Superscript => {
            let _ = write!(rtf, "{backslash}super");
        }
        ScriptPosition::Subscript => {
            let _ = write!(rtf, "{backslash}sub");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributed::ColorSpace;
    use crate::rtf::read_attributed;

    /// Writes a text and reads it back.
    fn round_trip(text: &str, style: &PlainStyle) -> crate::attributed::AttributedText {
        let rtf = write_plain(text, style);
        assert!(rtf.is_ascii(), "{rtf}");
        let rich = read_attributed(&rtf);
        assert!(!rich.truncated);
        rich.attributed
    }

    #[test]
    fn what_is_written_is_read_back_the_same() {
        let style = PlainStyle {
            font: "Georgia-Bold".to_owned(),
            size: 13.5,
            color: [0.2, 0.4, 0.6, 1.0],
            alignment: Alignment::Right,
        };
        let text = "Save record\nand go on";
        let read = round_trip(text, &style);
        assert_eq!(read.text, text);
        assert_eq!(read.runs.len(), 1);
        let attributes = &read.runs[0].attributes;
        assert_eq!(attributes.font.as_deref(), Some("Georgia-Bold"));
        assert_eq!(attributes.size, Some(13.5));
        let color = attributes.color.unwrap();
        assert_eq!(color.space, ColorSpace::Srgb);
        assert!((color.red - 0.2).abs() < 1e-5 && (color.blue - 0.6).abs() < 1e-5);
        assert_eq!(color.alpha, 1.0);
        assert_eq!(read.paragraphs.len(), 2);
        for paragraph in &read.paragraphs {
            assert_eq!(paragraph.attributes.alignment, Alignment::Right);
        }
    }

    #[test]
    fn every_kind_of_character_survives() {
        let style = PlainStyle::default();
        for text in [
            "",
            "plain",
            "braces {and} back\\slash; semi",
            "tab\there",
            "three\n\nparagraphs",
            "caf\u{e9} na\u{ef}ve \u{2014} \u{20ac}5",
            "\u{65e5}\u{672c}\u{8a9e} \u{d55c}\u{ae00}",
            // Outside the first plane: two UTF-16 units each.
            "\u{1f600} \u{1d11e}",
            "bell\u{7}and escape\u{1b}[31m",
            "\\u8364 is not an escape here",
        ] {
            assert_eq!(round_trip(text, &style).text, text, "{text:?}");
        }
    }

    #[test]
    fn a_see_through_color_keeps_its_alpha_and_the_defaults_are_omnigraffles() {
        let faint = PlainStyle {
            color: [1.0, 0.0, 0.0, 0.25],
            ..PlainStyle::default()
        };
        let read = round_trip("x", &faint);
        let color = read.runs[0].attributes.color.unwrap();
        assert!((color.alpha - 0.25).abs() < 1e-5);
        assert_eq!(
            read.runs[0].attributes.font.as_deref(),
            Some("HelveticaNeue")
        );
        assert_eq!(read.runs[0].attributes.size, Some(16.0));
        assert_eq!(read.paragraphs[0].attributes.alignment, Alignment::Center);
    }

    /// Reads a text, writes it with all its styles, and reads that back:
    /// the two readings must be the same.
    fn styles_round_trip(source: &str) -> crate::attributed::AttributedText {
        let first = read_attributed(source).attributed;
        assert!(first.is_consistent());
        let written = write_attributed(&first);
        assert!(written.is_ascii(), "{written}");
        let second = read_attributed(&written);
        assert!(!second.truncated);
        assert_eq!(second.attributed, first, "{written}");
        first
    }

    #[test]
    fn text_of_several_styles_is_written_as_it_was_read() {
        // As Cocoa writes it: two fonts, a size finer than half a point,
        // colors in each space, bold, italic, underline, struck through,
        // kerning, a raised superscript, and three paragraphs that are not
        // set alike.
        let source = concat!(
            r"{\rtf1\ansi\ansicpg1252\cocoartf2822",
            r"{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;\f1\fnil\fcharset0 Georgia-Bold;}",
            r"{\colortbl;\red255\green255\blue255;\red200\green0\blue0;\red10\green20\blue30;\red128\green128\blue128;\red0\green0\blue255;}",
            r"{\*\expandedcolortbl;;\cssrgb\c80000\c0\c0;\csgenericrgb\c4000\c8000\c12000\c50000;\csgray\c50000;\cspthree\c0\c0\c100000;}",
            r"\pard\qc\sl360\slmult1\sb120\sa60\partightenfactor0",
            "\n",
            r"\f0\fs24 \cf2 Plain and \b bold\b0  and \i\ul italic\i0\ulnone .\",
            "\n",
            r"\pard\ql\li720\fi-360\ri240\sl-280\slleading40\partightenfactor0",
            "\n",
            r"\f1\fs27\fsmilli13500 \cf3 Georgia \cf4\strike gray\strike0 \cf5\expnd2\expndtw10 spaced\kerning0\expnd0\expndtw0 \up6\super 2\nosupersub\up0 \",
            "\n",
            r"\pard\qr\sl300 \cf0 last",
            "}",
        );
        let read = styles_round_trip(source);
        assert!(read.runs.len() >= 8, "{:?}", read.runs);
        assert_eq!(read.paragraphs.len(), 3);
        // Of one style, or of none at all, too.
        styles_round_trip(&write_plain(
            "one style\nthroughout",
            &PlainStyle::default(),
        ));
        let none = AttributedText::plain("no style of its own");
        assert_eq!(read_attributed(&write_attributed(&none)).attributed, none);
        let empty = AttributedText::plain("");
        assert_eq!(read_attributed(&write_attributed(&empty)).attributed, empty);
    }

    #[test]
    fn nothing_in_a_style_can_break_the_document() {
        let wild = PlainStyle {
            font: "Evil;}{\\rtf1 \\'00\u{1b}".to_owned(),
            size: f64::NAN,
            color: [f64::NAN, -3.0, 9.0, f64::INFINITY],
            alignment: Alignment::Natural,
        };
        let read = round_trip("still here", &wild);
        assert_eq!(read.text, "still here");
        assert_eq!(read.runs[0].attributes.size, Some(16.0));
        let nameless = PlainStyle {
            font: ";;".to_owned(),
            size: -4.0,
            ..PlainStyle::default()
        };
        let read = round_trip("named", &nameless);
        assert_eq!(
            read.runs[0].attributes.font.as_deref(),
            Some("HelveticaNeue")
        );
    }
}
