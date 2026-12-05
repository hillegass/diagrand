//! Attributed text: a string with the styles of its characters and paragraphs.
//!
//! This is Diagrand's own model of the text in a shape, independent of RTF
//! (which is how documents store it) and of Parley (which lays it out). It
//! keeps what the document said: a font is the PostScript name the font table
//! gave, a color stays in its own color space, and an attribute the document
//! left unstated stays unstated, for whoever lays the text out to supply.

use std::ops::Range;

/// A string with runs of character attributes and attributes for each
/// paragraph.
///
/// What a well-formed value promises, and [`is_consistent`] checks:
///
/// - the runs cover the text exactly and in order, each is non-empty, each
///   starts and ends between characters, and no two neighbours have equal
///   attributes;
/// - there is one entry in `paragraphs` for each paragraph, in order, and
///   together they cover the text exactly. A paragraph ends after its `\n`.
///   The last paragraph has no `\n` and may be empty: an empty text has one
///   empty paragraph, and so has a text that ends in `\n`.
///
/// [`is_consistent`]: AttributedText::is_consistent
#[derive(Debug, Clone, PartialEq)]
pub struct AttributedText {
    /// The characters, with every paragraph but the last ending in `\n`.
    pub text: String,
    pub runs: Vec<Run>,
    pub paragraphs: Vec<Paragraph>,
}

/// A stretch of text whose characters share their attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Where the run lies in the text, in bytes.
    pub range: Range<usize>,
    pub attributes: CharacterAttributes,
}

/// One paragraph and its attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct Paragraph {
    /// Where the paragraph lies in the text, in bytes, with the `\n` that
    /// ends it.
    pub range: Range<usize>,
    pub attributes: ParagraphAttributes,
}

/// The attributes of a character.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CharacterAttributes {
    /// The PostScript name of the font, exactly as the document gives it
    /// (`HelveticaNeue-Bold`). `None` where the document names no font.
    pub font: Option<String>,
    /// The size in points. `None` where the document states none.
    pub size: Option<f64>,
    /// The color. `None` is the default color, which is not the text's to
    /// know: the shape supplies it.
    pub color: Option<Color>,
    /// Bold asked for on top of whatever the font's name says.
    pub bold: bool,
    /// Italic asked for on top of whatever the font's name says.
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// Space added after each character, in points; negative tightens.
    /// `None` where the document says nothing about kerning, and `Some(0.0)`
    /// where it states that there is none, which Cocoa tells apart.
    pub kerning: Option<f64>,
    /// How far the baseline is raised, in points; negative lowers it.
    pub baseline_shift: f64,
    pub script: ScriptPosition,
}

/// Whether text is set as a superscript or a subscript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScriptPosition {
    #[default]
    Normal,
    Superscript,
    Subscript,
}

/// The attributes of a paragraph. Lengths are in points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ParagraphAttributes {
    pub alignment: Alignment,
    pub line_height: LineHeight,
    /// Space added between the lines of the paragraph.
    pub line_spacing: f64,
    pub space_before: f64,
    pub space_after: f64,
    /// The indent of every line from the left edge.
    pub left_indent: f64,
    /// The further indent of the first line, relative to `left_indent`.
    /// Negative for a hanging indent.
    pub first_line_indent: f64,
    /// The indent of every line from the right edge.
    pub right_indent: f64,
}

/// How the lines of a paragraph sit between the edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Alignment {
    /// Whatever suits the direction of the text, or whatever the shape says.
    /// This is also what a paragraph has when the document states nothing.
    #[default]
    Natural,
    Left,
    Center,
    Right,
    Justified,
}

/// How tall the lines of a paragraph are.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LineHeight {
    /// As tall as the fonts on the line ask.
    #[default]
    Natural,
    /// A multiple of the natural height.
    Multiple(f64),
    /// The natural height, but no less than this many points.
    AtLeast(f64),
    /// Exactly this many points, whatever is on the line.
    Exactly(f64),
}

/// A color as the document gives it: components from 0 to 1 in a named
/// color space. Nothing is converted on reading; [`Color::to_srgb`] converts
/// for drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
    pub space: ColorSpace,
}

/// The color spaces Cocoa names in RTF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    Srgb,
    /// Apple's Generic RGB: close to the sRGB primaries, with a gamma of 1.8.
    GenericRgb,
    DisplayP3,
    /// Generic grey with a gamma of 2.2. Red, green and blue are equal.
    GenericGray,
    /// The color comes from the classic color table alone, which names no
    /// space. Cocoa writes that table in Generic RGB, so that is how
    /// [`Color::to_srgb`] takes it.
    Classic,
}

impl Color {
    /// The color in sRGB, as straight (not premultiplied) red, green, blue
    /// and alpha from 0 to 1. Colors outside the sRGB gamut are clipped.
    ///
    /// The matrices are derived from the ICC profiles that define the spaces
    /// (Generic RGB Profile, Display P3 and sRGB), whose primaries are all
    /// stated relative to the same D50 white, so no adaptation is involved.
    pub fn to_srgb(&self) -> [f32; 4] {
        let rgb = [self.red, self.green, self.blue];
        let converted = match self.space {
            ColorSpace::Srgb => rgb,
            ColorSpace::GenericRgb | ColorSpace::Classic => convert(
                rgb,
                |c| c.powf(1.8),
                [
                    [1.0253, -0.0266, 0.0013],
                    [0.0194, 0.9480, 0.0326],
                    [-0.0018, -0.0014, 1.0032],
                ],
            ),
            ColorSpace::DisplayP3 => convert(
                rgb,
                srgb_decode,
                [
                    [1.2249, -0.2247, 0.0],
                    [-0.0420, 1.0419, 0.0],
                    [-0.0197, -0.0786, 1.0979],
                ],
            ),
            ColorSpace::GenericGray => convert(
                rgb,
                |c| c.powf(2.2),
                [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            ),
        };
        let unit = |c: f64| {
            let bounded = if c.is_nan() { 0.0 } else { c.clamp(0.0, 1.0) };
            bounded as f32
        };
        [
            unit(converted[0]),
            unit(converted[1]),
            unit(converted[2]),
            unit(self.alpha),
        ]
    }
}

/// Converts a color to sRGB: undoes the transfer curve of its own space,
/// applies the matrix that takes its linear light to sRGB's, and applies the
/// sRGB curve.
fn convert(rgb: [f64; 3], decode: impl Fn(f64) -> f64, matrix: [[f64; 3]; 3]) -> [f64; 3] {
    let linear = rgb.map(|c| decode(c.clamp(0.0, 1.0)));
    matrix.map(|row| {
        let c: f64 = row.iter().zip(linear).map(|(m, l)| m * l).sum();
        srgb_encode(c.clamp(0.0, 1.0))
    })
}

fn srgb_decode(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb_encode(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

impl Default for AttributedText {
    /// The empty text: no runs, and one empty paragraph.
    fn default() -> Self {
        Self::plain("")
    }
}

impl AttributedText {
    /// A text with no styles of its own: everything is left to the defaults
    /// of whoever lays it out.
    pub fn plain(text: impl Into<String>) -> Self {
        Self::uniform(
            text,
            CharacterAttributes::default(),
            ParagraphAttributes::default(),
        )
    }

    /// A text in one style throughout.
    pub fn uniform(
        text: impl Into<String>,
        character: CharacterAttributes,
        paragraph: ParagraphAttributes,
    ) -> Self {
        let text = text.into();
        let runs = if text.is_empty() {
            Vec::new()
        } else {
            vec![Run {
                range: 0..text.len(),
                attributes: character,
            }]
        };
        let mut paragraphs = Vec::new();
        let mut start = 0;
        for (at, _) in text.match_indices('\n') {
            paragraphs.push(Paragraph {
                range: start..at + 1,
                attributes: paragraph,
            });
            start = at + 1;
        }
        paragraphs.push(Paragraph {
            range: start..text.len(),
            attributes: paragraph,
        });
        Self {
            text,
            runs,
            paragraphs,
        }
    }

    /// The attributes of the character that starts at a byte offset, if
    /// there is one.
    pub fn attributes_at(&self, offset: usize) -> Option<&CharacterAttributes> {
        let after = self.runs.partition_point(|run| run.range.end <= offset);
        self.runs
            .get(after)
            .filter(|run| run.range.start <= offset)
            .map(|run| &run.attributes)
    }

    /// The paragraph that holds a byte offset. The end of the text belongs
    /// to the last paragraph.
    pub fn paragraph_at(&self, offset: usize) -> Option<&Paragraph> {
        let after = self
            .paragraphs
            .partition_point(|paragraph| paragraph.range.end <= offset);
        self.paragraphs
            .get(after)
            .filter(|paragraph| paragraph.range.start <= offset)
            .or(self.paragraphs.last())
    }

    /// Whether the runs and paragraphs describe the text as the type
    /// promises. What the RTF reader returns always does; a value assembled
    /// by hand may not.
    pub fn is_consistent(&self) -> bool {
        let text = &self.text;
        let mut at = 0;
        for (index, run) in self.runs.iter().enumerate() {
            let merged = index > 0 && self.runs[index - 1].attributes == run.attributes;
            if run.range.start != at
                || run.range.end <= at
                || !text.is_char_boundary(run.range.end)
                || merged
            {
                return false;
            }
            at = run.range.end;
        }
        if at != text.len() {
            return false;
        }

        let mut at = 0;
        for (index, paragraph) in self.paragraphs.iter().enumerate() {
            let range = &paragraph.range;
            if range.start != at || range.end < at || range.end > text.len() {
                return false;
            }
            let body = &text.as_bytes()[range.clone()];
            let breaks = body.iter().filter(|byte| **byte == b'\n').count();
            let last = index + 1 == self.paragraphs.len();
            let well_ended = if last {
                breaks == 0
            } else {
                breaks == 1 && body.last() == Some(&b'\n')
            };
            if !well_ended {
                return false;
            }
            at = range.end;
        }
        !self.paragraphs.is_empty() && at == text.len()
    }

    /// The style a character typed at a byte offset is given: that of the
    /// character before it, or where there is none the one after, or none
    /// at all in an empty text.
    pub fn style_at(&self, offset: usize) -> CharacterAttributes {
        let before = self.text[..offset.min(self.text.len())]
            .char_indices()
            .next_back()
            .map(|(at, _)| at);
        before
            .and_then(|at| self.attributes_at(at))
            .or_else(|| self.attributes_at(offset))
            .cloned()
            .unwrap_or_default()
    }

    /// Replaces a range of the text, in bytes, with other words, which take
    /// `style`, or if none is given the style of the character before them
    /// ([`style_at`](Self::style_at)). Paragraphs keep their attributes; one
    /// a new line begins takes those of the paragraph it was begun in, and
    /// paragraphs joined by taking a line out take those of the first. The
    /// range is moved to the nearest boundaries between characters.
    pub fn replace(
        &mut self,
        range: Range<usize>,
        with: &str,
        style: Option<&CharacterAttributes>,
    ) {
        let range = self.between_characters(range);
        let style = style.cloned().unwrap_or_else(|| self.style_at(range.start));
        let (mut characters, paragraphs) = self.parts();
        // The paragraphs the range begins and ends in, by their number.
        let paragraph_of = |offset: usize| self.text[..offset].matches('\n').count();
        let (first, last) = (paragraph_of(range.start), paragraph_of(range.end));
        let start = characters.partition_point(|(at, ..)| *at < range.start);
        let end = characters.partition_point(|(at, ..)| *at < range.end);
        let inserted: Vec<(usize, char, CharacterAttributes)> =
            with.chars().map(|c| (0, c, style.clone())).collect();
        characters.splice(start..end, inserted);
        let mut kept = paragraphs[..first].to_vec();
        kept.extend(std::iter::repeat_n(
            paragraphs[first],
            with.matches('\n').count() + 1,
        ));
        kept.extend_from_slice(&paragraphs[last + 1..]);
        *self = Self::from_parts(&characters, &kept);
    }

    /// Changes how a range of the text, in bytes, is set: `change` is given
    /// the attributes of each run in it, and may change them as it likes.
    pub fn restyle(&mut self, range: Range<usize>, change: impl Fn(&mut CharacterAttributes)) {
        let range = self.between_characters(range);
        let (mut characters, paragraphs) = self.parts();
        for (at, _, attributes) in &mut characters {
            if range.contains(at) {
                change(attributes);
            }
        }
        *self = Self::from_parts(&characters, &paragraphs);
    }

    /// Changes how the paragraphs a range of the text touches are set; an
    /// empty range touches the paragraph it is in.
    pub fn restyle_paragraphs(
        &mut self,
        range: Range<usize>,
        change: impl Fn(&mut ParagraphAttributes),
    ) {
        let range = self.between_characters(range);
        // An empty range is in the one paragraph that holds it.
        let holding = self
            .paragraph_at(range.start)
            .map(|paragraph| paragraph.range.clone());
        for paragraph in &mut self.paragraphs {
            let touched = if range.is_empty() {
                holding.as_ref() == Some(&paragraph.range)
            } else {
                range.start < paragraph.range.end && paragraph.range.start < range.end
            };
            if touched {
                change(&mut paragraph.attributes);
            }
        }
    }

    /// Whether every character of a range has what `test` asks: of an empty
    /// range, whether the character typed there would.
    pub fn all(&self, range: Range<usize>, test: impl Fn(&CharacterAttributes) -> bool) -> bool {
        let range = self.between_characters(range);
        if range.is_empty() {
            return test(&self.style_at(range.start));
        }
        self.runs
            .iter()
            .filter(|run| run.range.start < range.end && range.start < run.range.end)
            .all(|run| test(&run.attributes))
    }

    /// A range moved to the nearest boundaries between characters, within
    /// the text.
    fn between_characters(&self, range: Range<usize>) -> Range<usize> {
        let boundary = |mut at: usize| {
            at = at.min(self.text.len());
            while !self.text.is_char_boundary(at) {
                at -= 1;
            }
            at
        };
        let start = boundary(range.start);
        start..boundary(range.end).max(start)
    }

    /// Each character with where it is and its attributes, and the
    /// attributes of each paragraph in order.
    fn parts(
        &self,
    ) -> (
        Vec<(usize, char, CharacterAttributes)>,
        Vec<ParagraphAttributes>,
    ) {
        let characters = self
            .text
            .char_indices()
            .map(|(at, c)| (at, c, self.attributes_at(at).cloned().unwrap_or_default()))
            .collect();
        let paragraphs = self.paragraphs.iter().map(|p| p.attributes).collect();
        (characters, paragraphs)
    }

    /// A text from its characters with their attributes, and the attributes
    /// of each paragraph: as many as there are lines, the last of them used
    /// again should there be more lines.
    fn from_parts(
        characters: &[(usize, char, CharacterAttributes)],
        paragraphs: &[ParagraphAttributes],
    ) -> Self {
        let text: String = characters.iter().map(|(_, c, _)| *c).collect();
        let mut runs: Vec<Run> = Vec::new();
        let mut at = 0;
        for (_, c, attributes) in characters {
            let end = at + c.len_utf8();
            match runs.last_mut() {
                Some(last) if last.attributes == *attributes => last.range.end = end,
                _ => runs.push(Run {
                    range: at..end,
                    attributes: attributes.clone(),
                }),
            }
            at = end;
        }
        let mut uniform = Self::uniform(
            text,
            CharacterAttributes::default(),
            ParagraphAttributes::default(),
        );
        uniform.runs = runs;
        let last = paragraphs.last().copied().unwrap_or_default();
        for (index, paragraph) in uniform.paragraphs.iter_mut().enumerate() {
            paragraph.attributes = paragraphs.get(index).copied().unwrap_or(last);
        }
        uniform
    }
}

/// A font's PostScript name without one of its traits ("Bold", "Italic",
/// "Oblique"), as the name of the same family's face without it would
/// usually be: `HelveticaNeue-Bold` is `HelveticaNeue`, `Georgia-BoldItalic`
/// is `Georgia-Italic`, `Arial-BoldMT` is `ArialMT`. A name without the
/// trait is given back as it is.
pub fn without_trait(font: &str, name: &str) -> String {
    let Some((family, face)) = font.split_once('-') else {
        return font.to_owned();
    };
    if !face.contains(name) {
        return font.to_owned();
    }
    let rest = face.replacen(name, "", 1);
    match rest.as_str() {
        "" => family.to_owned(),
        "MT" | "PSMT" => format!("{family}{rest}"),
        _ => format!("{family}-{rest}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold() -> CharacterAttributes {
        CharacterAttributes {
            bold: true,
            ..Default::default()
        }
    }

    #[test]
    fn words_typed_take_the_style_of_the_character_before_them() {
        // "Save the record": "Save" bold.
        let mut text = AttributedText::plain("Save the record");
        text.restyle(0..4, |attributes| attributes.bold = true);
        assert!(text.is_consistent());
        assert_eq!(text.runs.len(), 2);
        // Typed at the end of "Save": bold; at the start of " the": also
        // bold, as the character before is; at the very start: bold, from
        // the character after.
        text.replace(4..4, "d", None);
        assert_eq!(text.text, "Saved the record");
        assert!(text.attributes_at(4).unwrap().bold);
        text.replace(0..0, "> ", None);
        assert!(text.attributes_at(0).unwrap().bold);
        // Over a stretch of both: the style of the character before.
        let at = text.text.find("the").unwrap();
        text.replace(at..at + 3, "a", None);
        assert_eq!(text.text, "> Saved a record");
        assert!(!text.attributes_at(at).unwrap().bold);
        // Given a style, it is that.
        text.replace(text.text.len()..text.text.len(), "!", Some(&bold()));
        assert!(text.attributes_at(text.text.len() - 1).unwrap().bold);
        assert!(text.is_consistent());
    }

    #[test]
    fn paragraphs_keep_their_settings_as_lines_come_and_go() {
        let mut text = AttributedText::plain("one\ntwo");
        text.restyle_paragraphs(4..4, |paragraph| paragraph.alignment = Alignment::Right);
        assert_eq!(text.paragraphs[0].attributes.alignment, Alignment::Natural);
        assert_eq!(text.paragraphs[1].attributes.alignment, Alignment::Right);
        // A new line in "two" makes a paragraph set as "two" was.
        text.replace(6..6, "\n", None);
        assert_eq!(text.text, "one\ntw\no");
        assert_eq!(text.paragraphs.len(), 3);
        assert_eq!(text.paragraphs[2].attributes.alignment, Alignment::Right);
        // Joined to "one" by taking out the line between, they are set as
        // "one" is.
        text.replace(3..4, "", None);
        assert_eq!(text.text, "onetw\no");
        assert_eq!(text.paragraphs[0].attributes.alignment, Alignment::Natural);
        assert!(text.is_consistent());
    }

    #[test]
    fn a_range_is_tested_and_changed_as_a_whole() {
        let mut text = AttributedText::plain("a bold word");
        assert!(!text.all(2..6, |attributes| attributes.bold));
        text.restyle(2..6, |attributes| attributes.bold = true);
        assert!(text.all(2..6, |attributes| attributes.bold));
        assert!(!text.all(0..6, |attributes| attributes.bold));
        // An empty range asks of the character typed there.
        assert!(text.all(6..6, |attributes| attributes.bold));
        // A range not on boundaries between characters is moved to them.
        let mut wide = AttributedText::plain("caf\u{e9}s");
        wide.restyle(4..5, |attributes| attributes.italic = true);
        assert!(wide.is_consistent());
    }

    #[test]
    fn a_trait_is_taken_out_of_a_font_name() {
        assert_eq!(without_trait("HelveticaNeue-Bold", "Bold"), "HelveticaNeue");
        assert_eq!(
            without_trait("Georgia-BoldItalic", "Bold"),
            "Georgia-Italic"
        );
        assert_eq!(without_trait("Arial-BoldMT", "Bold"), "ArialMT");
        assert_eq!(
            without_trait("Helvetica-BoldOblique", "Oblique"),
            "Helvetica-Bold"
        );
        assert_eq!(without_trait("HelveticaNeue", "Bold"), "HelveticaNeue");
    }

    #[test]
    fn a_plain_text_has_one_run_and_a_paragraph_for_each_line() {
        let text = AttributedText::plain("one\ntwo\n");
        assert_eq!(text.runs.len(), 1);
        assert_eq!(text.runs[0].range, 0..8);
        let ranges: Vec<_> = text.paragraphs.iter().map(|p| p.range.clone()).collect();
        assert_eq!(ranges, [0..4, 4..8, 8..8]);
        assert!(text.is_consistent());
    }

    #[test]
    fn the_empty_text_has_one_empty_paragraph() {
        let text = AttributedText::default();
        assert!(text.runs.is_empty());
        assert_eq!(text.paragraphs.len(), 1);
        assert_eq!(text.paragraphs[0].range, 0..0);
        assert!(text.is_consistent());
    }

    #[test]
    fn attributes_are_found_by_position() {
        let bold = CharacterAttributes {
            bold: true,
            ..Default::default()
        };
        let text = AttributedText {
            text: "ab\ncd".into(),
            runs: vec![
                Run {
                    range: 0..1,
                    attributes: CharacterAttributes::default(),
                },
                Run {
                    range: 1..5,
                    attributes: bold.clone(),
                },
            ],
            paragraphs: AttributedText::plain("ab\ncd").paragraphs,
        };
        assert!(text.is_consistent());
        assert_eq!(text.attributes_at(0), Some(&CharacterAttributes::default()));
        assert_eq!(text.attributes_at(1), Some(&bold));
        assert_eq!(text.attributes_at(4), Some(&bold));
        assert_eq!(text.attributes_at(5), None);
        assert_eq!(text.paragraph_at(2).unwrap().range, 0..3);
        assert_eq!(text.paragraph_at(3).unwrap().range, 3..5);
        assert_eq!(text.paragraph_at(5).unwrap().range, 3..5);
        assert_eq!(text.paragraph_at(99).unwrap().range, 3..5);
    }

    #[test]
    fn inconsistency_is_noticed() {
        let good = AttributedText::plain("a\u{e9}\nb");
        assert!(good.is_consistent());

        let mut gap = good.clone();
        gap.runs[0].range = 1..5;
        assert!(!gap.is_consistent());

        let mut short = good.clone();
        short.runs[0].range = 0..4;
        assert!(!short.is_consistent());

        let mut split = good.clone();
        split.runs = vec![
            Run {
                range: 0..2,
                attributes: CharacterAttributes::default(),
            },
            Run {
                range: 2..5,
                attributes: CharacterAttributes {
                    bold: true,
                    ..Default::default()
                },
            },
        ];
        assert!(!split.is_consistent(), "a run ends inside a character");

        let mut unmerged = good.clone();
        unmerged.runs = vec![
            Run {
                range: 0..1,
                attributes: CharacterAttributes::default(),
            },
            Run {
                range: 1..5,
                attributes: CharacterAttributes::default(),
            },
        ];
        assert!(!unmerged.is_consistent());

        let mut one_paragraph = good.clone();
        one_paragraph.paragraphs = vec![Paragraph {
            range: 0..5,
            attributes: ParagraphAttributes::default(),
        }];
        assert!(!one_paragraph.is_consistent());

        let mut none = good;
        none.paragraphs.clear();
        assert!(!none.is_consistent());
    }

    fn close(actual: [f32; 4], expected: [f32; 4]) -> bool {
        actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (a - e).abs() < 0.004)
    }

    fn color(red: f64, green: f64, blue: f64, space: ColorSpace) -> Color {
        Color {
            red,
            green,
            blue,
            alpha: 1.0,
            space,
        }
    }

    #[test]
    fn black_and_white_are_the_same_in_every_space() {
        for space in [
            ColorSpace::Srgb,
            ColorSpace::GenericRgb,
            ColorSpace::DisplayP3,
            ColorSpace::GenericGray,
            ColorSpace::Classic,
        ] {
            let white = color(1.0, 1.0, 1.0, space).to_srgb();
            assert!(close(white, [1.0, 1.0, 1.0, 1.0]), "{space:?}: {white:?}");
            let black = color(0.0, 0.0, 0.0, space).to_srgb();
            assert!(close(black, [0.0, 0.0, 0.0, 1.0]), "{space:?}: {black:?}");
        }
    }

    #[test]
    fn generic_rgb_is_converted_as_cocoa_pairs_it() {
        // Cocoa writes each color twice: in its own space, and in Generic
        // RGB in the classic table. For the sRGB grey 0.4 the classic table
        // says 83 of 255, so that must convert back to 0.4.
        let classic = color(
            83.0 / 255.0,
            83.0 / 255.0,
            83.0 / 255.0,
            ColorSpace::Classic,
        );
        assert!(close(classic.to_srgb(), [0.4, 0.4, 0.4, 1.0]));
        let generic = Color {
            space: ColorSpace::GenericRgb,
            ..classic
        };
        assert_eq!(generic.to_srgb(), classic.to_srgb());
    }

    #[test]
    fn display_p3_red_is_clipped_to_srgb_red() {
        let red = color(1.0, 0.0, 0.0, ColorSpace::DisplayP3).to_srgb();
        assert!(close(red, [1.0, 0.0, 0.0, 1.0]), "{red:?}");
        // A grey is a grey in both.
        let grey = color(0.5, 0.5, 0.5, ColorSpace::DisplayP3).to_srgb();
        assert!(close(grey, [0.5, 0.5, 0.5, 1.0]), "{grey:?}");
    }

    #[test]
    fn srgb_passes_through_and_alpha_is_kept() {
        let c = Color {
            red: 0.25,
            green: 0.5,
            blue: 0.75,
            alpha: 0.5,
            space: ColorSpace::Srgb,
        };
        assert_eq!(c.to_srgb(), [0.25, 0.5, 0.75, 0.5]);
        let wild = Color {
            red: f64::NAN,
            green: 7.0,
            blue: -1.0,
            alpha: f64::INFINITY,
            space: ColorSpace::Srgb,
        };
        assert_eq!(wild.to_srgb(), [0.0, 1.0, 0.0, 1.0]);
    }
}
