//! Reading RTF.
//!
//! This is a reader for the narrow dialect Cocoa writes, not for RTF at
//! large. It treats its input as untrusted: it never recurses, it bounds how
//! deeply groups may nest and how much text may come out, and it skips what
//! it does not know. It embeds nothing and follows nothing.

use std::collections::HashMap;

use encoding_rs::Encoding;

/// How deeply groups may nest before the reader gives up.
const MAX_DEPTH: usize = 100;

/// The most text the reader will produce, in bytes.
const MAX_TEXT: usize = 1 << 20;

/// The most fonts the reader will take from a font table.
const MAX_FONTS: usize = 1000;

/// What was read from an RTF document.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plain {
    /// The text, with paragraphs and line breaks as `\n`.
    pub text: String,
    /// The fonts in the font table, in order. Cocoa writes PostScript names.
    pub fonts: Vec<String>,
    /// Whether reading stopped early at one of the reader's limits.
    pub truncated: bool,
}

/// The text of an RTF document, without its formatting.
pub fn plain_text(rtf: &str) -> String {
    read(rtf).text
}

/// What the reader is doing with the text of the current group.
#[derive(Clone, Copy, PartialEq)]
enum Destination {
    /// The body: text is kept.
    Body,
    /// The font table: text is font names, each ended by a semicolon.
    FontTable,
    /// A destination whose text is not content, such as the colour table.
    Ignored,
}

#[derive(Clone, Copy)]
struct Group {
    destination: Destination,
    /// How many characters follow a `\u` as a fallback for old readers.
    fallback: usize,
    /// How bytes written as `\'hh` are decoded: a property of the font.
    encoding: &'static Encoding,
}

/// Everything the reader keeps while it works.
struct Reader {
    plain: Plain,
    group: Group,
    stack: Vec<Group>,
    /// The encoding of fonts that do not name one: the document's code page.
    default_encoding: &'static Encoding,
    /// The encoding each font of the font table calls for, by font number.
    encodings: HashMap<i32, &'static Encoding>,
    /// The font the font table is describing.
    defining: Option<i32>,
    /// The name of that font, so far.
    name: String,
    /// Bytes written as `\'hh` and not yet decoded. A character may take two.
    bytes: Vec<u8>,
    /// Fallback characters still to be skipped after a `\u`.
    skip: usize,
    /// The first half of a character written as two UTF-16 units.
    high: Option<u16>,
}

/// Reads an RTF document.
pub fn read(rtf: &str) -> Plain {
    let mut reader = Reader {
        plain: Plain::default(),
        group: Group {
            destination: Destination::Body,
            fallback: 1,
            encoding: encoding_rs::WINDOWS_1252,
        },
        stack: Vec::new(),
        default_encoding: encoding_rs::WINDOWS_1252,
        encodings: HashMap::new(),
        defining: None,
        name: String::new(),
        bytes: Vec::new(),
        skip: 0,
        high: None,
    };

    let mut chars = rtf.chars().peekable();
    while let Some(c) = chars.next() {
        if reader.plain.text.len() > MAX_TEXT {
            reader.plain.truncated = true;
            break;
        }
        // A run of `\'hh` is decoded as a whole, when something else ends it.
        let continues_bytes = c == '\\' && chars.peek() == Some(&'\'');
        if !continues_bytes {
            reader.decode_bytes();
        }

        match c {
            '{' => {
                if reader.stack.len() >= MAX_DEPTH {
                    reader.plain.truncated = true;
                    break;
                }
                reader.stack.push(reader.group);
                reader.skip = 0;
            }
            '}' => {
                match reader.stack.pop() {
                    Some(outer) => reader.group = outer,
                    None => break,
                }
                reader.skip = 0;
                if reader.stack.is_empty() {
                    // The document's own group has closed.
                    break;
                }
            }
            '\r' | '\n' => {}
            '\\' => match chars.next() {
                None => break,
                Some('\'') => {
                    let digits: String =
                        [chars.next(), chars.next()].into_iter().flatten().collect();
                    if digits.len() == 2
                        && let Ok(byte) = u8::from_str_radix(&digits, 16)
                    {
                        if reader.skip > 0 {
                            reader.skip -= 1;
                        } else {
                            reader.bytes.push(byte);
                        }
                    }
                }
                // A backslash before a line end is how Cocoa writes a line break.
                Some('\n') | Some('\r') => reader.text('\n'),
                Some(literal @ ('{' | '}' | '\\')) => reader.text(literal),
                Some('~') => reader.text('\u{a0}'),
                Some('_') => reader.text('\u{2011}'),
                Some('*') => reader.group.destination = Destination::Ignored,
                Some(letter) if letter.is_ascii_alphabetic() => {
                    let mut word = String::from(letter);
                    while let Some(next) = chars.next_if(char::is_ascii_alphabetic) {
                        if word.len() < 32 {
                            word.push(next);
                        }
                    }
                    let mut number = String::new();
                    if let Some(sign) = chars.next_if_eq(&'-') {
                        number.push(sign);
                    }
                    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                        if number.len() < 12 {
                            number.push(digit);
                        }
                    }
                    // One space after a control word belongs to it.
                    chars.next_if_eq(&' ');
                    reader.control(&word, number.parse().ok());
                }
                // Any other control symbol, such as the optional hyphen `\-`.
                Some(_) => {}
            },
            other => reader.text(other),
        }
    }
    reader.decode_bytes();
    reader.plain
}

impl Reader {
    /// Handles a control word and its number, if it has one.
    fn control(&mut self, word: &str, parameter: Option<i32>) {
        match word {
            "par" | "line" | "sect" | "page" => self.text('\n'),
            "tab" => self.text('\t'),
            "emdash" => self.text('\u{2014}'),
            "endash" => self.text('\u{2013}'),
            "lquote" => self.text('\u{2018}'),
            "rquote" => self.text('\u{2019}'),
            "ldblquote" => self.text('\u{201c}'),
            "rdblquote" => self.text('\u{201d}'),
            "bullet" => self.text('\u{2022}'),
            "uc" => {
                self.group.fallback = parameter
                    .and_then(|count| usize::try_from(count).ok())
                    .unwrap_or(1);
            }
            "u" => {
                // RTF writes UTF-16 units as signed 16-bit numbers.
                let unit = parameter.map(|number| number as u16);
                let decoded = match (self.high.take(), unit) {
                    // No number, or the null character: nothing to add.
                    (_, None | Some(0)) => None,
                    (Some(high), Some(low @ 0xDC00..=0xDFFF)) => {
                        char::decode_utf16([high, low]).next().and_then(Result::ok)
                    }
                    (_, Some(first @ 0xD800..=0xDBFF)) => {
                        self.high = Some(first);
                        None
                    }
                    (_, Some(unit)) => char::from_u32(u32::from(unit)),
                };
                if let Some(decoded) = decoded {
                    self.emit(decoded);
                }
                self.skip = self.group.fallback;
            }
            "ansicpg" => {
                self.default_encoding = code_page(parameter.unwrap_or(1252));
                self.group.encoding = self.default_encoding;
            }
            "mac" => {
                self.default_encoding = encoding_rs::MACINTOSH;
                self.group.encoding = self.default_encoding;
            }
            "f" => match self.group.destination {
                Destination::FontTable => self.defining = parameter,
                _ => {
                    self.group.encoding = parameter
                        .and_then(|font| self.encodings.get(&font).copied())
                        .unwrap_or(self.default_encoding);
                }
            },
            "fcharset" if self.group.destination == Destination::FontTable => {
                if let Some(font) = self.defining
                    && self.encodings.len() < MAX_FONTS
                {
                    let encoding = character_set(parameter.unwrap_or(0), self.default_encoding);
                    self.encodings.insert(font, encoding);
                }
            }
            "fonttbl" => self.group.destination = Destination::FontTable,
            "colortbl" | "stylesheet" | "info" | "pict" | "object" | "header" | "footer"
            | "footnote" | "fldinst" | "listtable" | "listoverridetable" | "generator"
            | "NeXTGraphic" => self.group.destination = Destination::Ignored,
            _ => {}
        }
    }

    /// Takes one character of text, unless it is the fallback for a `\u`.
    fn text(&mut self, c: char) {
        if self.skip > 0 {
            self.skip -= 1;
        } else {
            self.emit(c);
        }
    }

    /// Sends one character where the current group says it belongs.
    fn emit(&mut self, c: char) {
        match self.group.destination {
            Destination::Body => self.plain.text.push(c),
            Destination::FontTable if c == ';' => {
                let name = self.name.trim();
                if !name.is_empty() && self.plain.fonts.len() < MAX_FONTS {
                    self.plain.fonts.push(name.to_owned());
                }
                self.name.clear();
            }
            Destination::FontTable => {
                if self.name.len() < 200 {
                    self.name.push(c);
                }
            }
            Destination::Ignored => {}
        }
    }

    /// Decodes the bytes collected from a run of `\'hh`.
    fn decode_bytes(&mut self) {
        if self.bytes.is_empty() {
            return;
        }
        let bytes = std::mem::take(&mut self.bytes);
        let (decoded, _) = self.group.encoding.decode_without_bom_handling(&bytes);
        for c in decoded.chars() {
            self.emit(c);
        }
    }
}

/// The encoding of a Windows code page, as `\ansicpg` names it.
fn code_page(number: i32) -> &'static Encoding {
    match number {
        874 => encoding_rs::WINDOWS_874,
        932 => encoding_rs::SHIFT_JIS,
        936 => encoding_rs::GBK,
        949 => encoding_rs::EUC_KR,
        950 => encoding_rs::BIG5,
        1250 => encoding_rs::WINDOWS_1250,
        1251 => encoding_rs::WINDOWS_1251,
        1253 => encoding_rs::WINDOWS_1253,
        1254 => encoding_rs::WINDOWS_1254,
        1255 => encoding_rs::WINDOWS_1255,
        1256 => encoding_rs::WINDOWS_1256,
        1257 => encoding_rs::WINDOWS_1257,
        1258 => encoding_rs::WINDOWS_1258,
        10000 => encoding_rs::MACINTOSH,
        _ => encoding_rs::WINDOWS_1252,
    }
}

/// The encoding of a font's character set, as `\fcharset` names it.
fn character_set(number: i32, default: &'static Encoding) -> &'static Encoding {
    match number {
        77 => encoding_rs::MACINTOSH,
        128 => encoding_rs::SHIFT_JIS,
        129 => encoding_rs::EUC_KR,
        134 => encoding_rs::GBK,
        136 => encoding_rs::BIG5,
        161 => encoding_rs::WINDOWS_1253,
        162 => encoding_rs::WINDOWS_1254,
        163 => encoding_rs::WINDOWS_1258,
        177 => encoding_rs::WINDOWS_1255,
        178 => encoding_rs::WINDOWS_1256,
        186 => encoding_rs::WINDOWS_1257,
        204 => encoding_rs::WINDOWS_1251,
        222 => encoding_rs::WINDOWS_874,
        238 => encoding_rs::WINDOWS_1250,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A complete value as OmniGraffle 7 writes it.
    const GARAGE: &str = r"{\rtf1\ansi\ansicpg1252\cocoartf2578
\cocoatextscaling0\cocoaplatform0{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;}
{\colortbl;\red255\green255\blue255;\red83\green83\blue83;}
{\*\expandedcolortbl;;\cssrgb\c40000\c40000\c40000;}
\deftab720
\pard\pardeftab720\qr\partightenfactor0

\f0\fs86 \cf2 Garage}";

    #[test]
    fn reads_a_cocoa_document() {
        let plain = read(GARAGE);
        assert_eq!(plain.text, "Garage");
        assert_eq!(plain.fonts, ["HelveticaNeue"]);
        assert!(!plain.truncated);
    }

    #[test]
    fn reads_several_fonts() {
        let rtf = r"{\rtf1{\fonttbl\f0\fswiss\fcharset0 Helvetica-Bold;\f1\fnil\fcharset0 Avenir-Heavy;}\f0 a\f1 b}";
        let plain = read(rtf);
        assert_eq!(plain.fonts, ["Helvetica-Bold", "Avenir-Heavy"]);
        assert_eq!(plain.text, "ab");

        // Other writers give each font a group of its own.
        let rtf = r"{\rtf1{\fonttbl{\f0\froman Times New Roman;}{\f1\fswiss Arial;}}x}";
        assert_eq!(read(rtf).fonts, ["Times New Roman", "Arial"]);
    }

    #[test]
    fn line_breaks_and_paragraphs_become_newlines() {
        let rtf = "{\\rtf1 one\\\ntwo\\par three\\line four\\tab five}";
        assert_eq!(plain_text(rtf), "one\ntwo\nthree\nfour\tfive");
    }

    #[test]
    fn raw_line_ends_are_not_text() {
        assert_eq!(plain_text("{\\rtf1 on\r\ne}"), "one");
    }

    #[test]
    fn decodes_escaped_characters() {
        assert_eq!(
            plain_text(r"{\rtf1 f\'fcr 5\'80 \'93so\'94}"),
            "für 5€ “so”"
        );
        assert_eq!(plain_text(r"{\rtf1 a\{b\}c\\d\~e}"), "a{b}c\\d\u{a0}e");
        assert_eq!(plain_text(r"{\rtf1 soft\-hyphen}"), "softhyphen");
    }

    #[test]
    fn decodes_unicode() {
        // Cocoa turns the fallback off with \uc0.
        assert_eq!(plain_text(r"{\rtf1 \uc0\u12488 \u22259 }"), "ト図");
        // Other writers follow each character with a fallback to be skipped.
        assert_eq!(plain_text(r"{\rtf1 \u8364?5 \u233\'e9t\'e9}"), "€5 été");
        // Negative numbers are the upper half of the 16-bit range.
        assert_eq!(plain_text(r"{\rtf1 \uc0\u-3913 }"), "\u{f0b7}");
        // Characters beyond the 16-bit range come as two units.
        assert_eq!(plain_text(r"{\rtf1 \uc0\u55357 \u56898 }"), "🙂");
        assert_eq!(plain_text(r"{\rtf1 \uc0\u-10179 \u-8638 }"), "🙂");
    }

    #[test]
    fn bytes_are_decoded_in_the_character_set_of_their_font() {
        // Shift-JIS: two bytes to a character, the second of which may be a
        // backslash (0x5c) and must not be taken for one.
        assert_eq!(
            plain_text(
                r"{\rtf1\ansi\ansicpg1252{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;\f1\fnil\fcharset128 HiraginoSans-W3;}\f0 1 \f1 \'96\'7b\'8e\'77\'8f\'5c\f0  caf\'e9}"
            ),
            "1 本指十 café"
        );
        // Cyrillic.
        assert_eq!(
            plain_text(r"{\rtf1{\fonttbl\f0\fcharset204 Arial;}\f0 \'c4\'e0}"),
            "Да"
        );
        // A document from the classic Mac OS.
        assert_eq!(
            plain_text(r"{\rtf1\mac{\fonttbl\f0\fnil Geneva;}\f0 caf\'8e}"),
            "café"
        );
    }

    #[test]
    fn a_fallback_setting_ends_with_its_group() {
        assert_eq!(plain_text(r"{\rtf1 {\uc0\u233 x}\u233?y}"), "éxéy");
    }

    #[test]
    fn skips_what_is_not_content() {
        let rtf = r"{\rtf1{\info{\author Someone}}{\*\generator Riched20;}{\pict\picw1 0102}{\field{\*\fldinst HYPERLINK x}{\fldrslt link}} text}";
        assert_eq!(plain_text(rtf), "link text");
    }

    #[test]
    fn stops_at_the_end_of_the_document() {
        assert_eq!(plain_text(r"{\rtf1 inside} outside"), "inside");
    }

    #[test]
    fn tolerates_damage() {
        for (rtf, expected) in [
            ("", ""),
            ("plain words", "plain words"),
            (r"{\rtf1 unclosed", "unclosed"),
            (r"}{\rtf1 x}", ""),
            (r"{\rtf1 ends with a backslash\", "ends with a backslash"),
            (r"{\rtf1 bad \'zz hex \'4", "bad  hex "),
            (r"{\rtf1 \u99999999999999999999 x}", ""),
            (r"{\rtf1 \uc99999999999 \u65 x}", "A"),
        ] {
            let plain = read(rtf);
            assert_eq!(plain.text, expected, "{rtf:?}");
            assert!(!plain.truncated, "{rtf:?}");
        }
    }

    #[test]
    fn nesting_is_bounded() {
        let deep = format!("{}text{}", "{".repeat(5000), "}".repeat(5000));
        let plain = read(&deep);
        assert!(plain.truncated);
        assert_eq!(plain.text, "");

        let shallow = format!("{}text{}", "{".repeat(50), "}".repeat(50));
        assert_eq!(read(&shallow).text, "text");
    }

    #[test]
    fn output_is_bounded() {
        let long = format!("{{\\rtf1 {}}}", "x".repeat(MAX_TEXT * 2));
        let plain = read(&long);
        assert!(plain.truncated);
        assert!(plain.text.len() <= MAX_TEXT + 4);
    }
}
