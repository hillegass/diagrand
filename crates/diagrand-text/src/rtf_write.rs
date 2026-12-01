//! Writing text as RTF.
//!
//! A document keeps the text of a shape as a Cocoa RTF document. This writes
//! one for text in a single style: one font, one size, one colour, one
//! alignment. It is what editing text with a single style needs; writing
//! text of several styles is still to come.
//!
//! The form follows what Cocoa writes and OmniGraffle has been seen to
//! accept: a font table, a colour table in two forms, one paragraph style,
//! and the text with everything outside ASCII as UTF-16 escapes.

use std::fmt::Write as _;

use crate::attributed::Alignment;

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

    // The colour table has white first, as Cocoa writes it, and then the
    // colour of the text; the expanded table says which space that is in.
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
    rtf.push('}');
    rtf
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
    fn a_see_through_colour_keeps_its_alpha_and_the_defaults_are_omnigraffles() {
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
