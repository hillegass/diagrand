//! Reading RTF.
//!
//! This is a reader for the narrow dialect Cocoa writes, not for RTF at
//! large. It treats its input as untrusted: it never recurses, it bounds how
//! deeply groups may nest and how much text may come out, and it skips what
//! it does not know. It embeds nothing and follows nothing.
//!
//! One reader serves both callers: [`read`] wants the plain text and the font
//! names, and [`read_attributed`] wants the styles as well. They cannot
//! disagree about the text, because the same pass produces it.

use std::collections::HashMap;

use encoding_rs::Encoding;

use crate::attributed::{
    Alignment, AttributedText, CharacterAttributes, Color, ColorSpace, LineHeight, Paragraph,
    ParagraphAttributes, Run, ScriptPosition,
};

/// How deeply groups may nest before the reader gives up.
const MAX_DEPTH: usize = 100;

/// The most text the reader will produce, in bytes.
const MAX_TEXT: usize = 1 << 20;

/// The most fonts the reader will take from a font table.
const MAX_FONTS: usize = 1000;

/// The most colors the reader will take from a color table. A color
/// beyond these reads as the default color.
const MAX_COLORS: usize = 1000;

/// The most runs of styled text, and the most paragraphs, the reader will
/// tell apart. A run costs far more memory than the few bytes of RTF that
/// start one, so without a bound a hostile document could spend it freely.
const MAX_RUNS: usize = 100_000;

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

/// What was read from an RTF document, with its styles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rich {
    /// The text and its styles. The text is the one [`read`] returns, unless
    /// reading stopped at the limit on runs or paragraphs, which [`read`]
    /// does not have.
    pub attributed: AttributedText,
    /// The fonts in the font table, in order. Every font a run names is one
    /// of these.
    pub fonts: Vec<String>,
    /// Whether reading stopped early at one of the reader's limits.
    pub truncated: bool,
}

/// The text of an RTF document, without its formatting.
pub fn plain_text(rtf: &str) -> String {
    read(rtf).text
}

/// Reads an RTF document for its text and the names of its fonts.
pub fn read(rtf: &str) -> Plain {
    Reader::run(rtf, None).plain
}

/// Reads an RTF document for its text and the styles of its characters and
/// paragraphs.
pub fn read_attributed(rtf: &str) -> Rich {
    let reader = Reader::run(rtf, Some(Styles::default()));
    let Plain {
        text,
        fonts,
        truncated,
    } = reader.plain;
    let styles = reader.styles.unwrap_or_default();

    let mut runs = styles.runs;
    if let Some(last) = runs.last_mut() {
        last.range.end = text.len();
    }
    let mut paragraphs = styles.paragraphs;
    paragraphs.push(Paragraph {
        range: styles.paragraph_start..text.len(),
        attributes: styles.paragraph.resolve(),
    });
    Rich {
        attributed: AttributedText {
            text,
            runs,
            paragraphs,
        },
        fonts,
        truncated,
    }
}

/// How many documents [`read_shared`] remembers on each thread before it
/// forgets them all and begins again.
const REMEMBERED: usize = 1024;

/// Reads as [`read_attributed`] does, but what was read is shared with
/// whoever on the same thread reads the same document again. The window
/// reads the words of the shapes over and over, for the inspector, for the
/// fonts in use and for every drawing, a drag's included, and the words
/// themselves seldom change: reading them each time was most of what a
/// drag allocated (4 December 2026).
///
/// The same text gives the same result, so nothing remembered can be
/// stale. Past [`REMEMBERED`] documents it is all forgotten, which keeps
/// the memory bounded; a canvas with more words than that reads them as
/// before.
pub fn read_shared(rtf: &str) -> std::sync::Arc<Rich> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::Arc;
    thread_local! {
        static READ: RefCell<HashMap<Box<str>, Arc<Rich>>> = RefCell::new(HashMap::new());
    }
    READ.with(|read| {
        if let Some(rich) = read.borrow().get(rtf) {
            return rich.clone();
        }
        let rich = Arc::new(read_attributed(rtf));
        let mut read = read.borrow_mut();
        if read.len() >= REMEMBERED {
            read.clear();
        }
        read.insert(rtf.into(), rich.clone());
        rich
    })
}

/// What the reader is doing with the text of the current group.
#[derive(Clone, Copy, PartialEq)]
enum Destination {
    /// The body: text is kept.
    Body,
    /// The font table: text is font names, each ended by a semicolon.
    FontTable,
    /// The color table: each semicolon ends a color.
    ColorTable,
    /// Cocoa's second color table, which restates each color of the first
    /// in a named color space.
    ExpandedColorTable,
    /// A destination whose text is not content, such as document properties.
    Ignored,
}

/// The character formatting in force, as the control words stated it. Fonts
/// and colors are still numbers here: the tables turn them into names and
/// colors when a run begins.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Character {
    font: Option<i32>,
    /// `\fs`, in half-points.
    half_points: Option<i32>,
    /// `\fsmilli`, in thousandths of a point. Cocoa writes it after `\fs`
    /// when half-points are too coarse, and it then says the size.
    milli_points: Option<i32>,
    /// `\cf`: an index into the color table, where 0 is the default color.
    color: i32,
    bold: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    /// Space after each character, in twentieths of a point.
    kerning: Option<i32>,
    /// How far the baseline is raised, in half-points.
    raised: i32,
    script: ScriptPosition,
}

/// The paragraph formatting in force, in the units of the control words:
/// twentieths of a point throughout.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct ParagraphState {
    alignment: Alignment,
    /// `\sl`: at least this height when positive, exactly its magnitude when
    /// negative, natural when zero. With `multiple`, 240ths of a line.
    line: i32,
    /// `\slmult1`.
    multiple: bool,
    leading: i32,
    before: i32,
    after: i32,
    left: i32,
    first: i32,
    right: i32,
}

impl ParagraphState {
    fn resolve(&self) -> ParagraphAttributes {
        let points = |twips: i32| f64::from(twips) / 20.0;
        let magnitude = f64::from(self.line.unsigned_abs());
        ParagraphAttributes {
            alignment: self.alignment,
            line_height: match self.line {
                0 => LineHeight::Natural,
                _ if self.multiple => LineHeight::Multiple(magnitude / 240.0),
                line if line > 0 => LineHeight::AtLeast(magnitude / 20.0),
                _ => LineHeight::Exactly(magnitude / 20.0),
            },
            line_spacing: points(self.leading.max(0)),
            space_before: points(self.before.max(0)),
            space_after: points(self.after.max(0)),
            left_indent: points(self.left),
            first_line_indent: points(self.first),
            right_indent: points(self.right),
        }
    }
}

#[derive(Clone, Copy)]
struct Group {
    destination: Destination,
    /// How many characters follow a `\u` as a fallback for old readers.
    fallback: usize,
    character: Character,
    paragraph: ParagraphState,
}

/// The tables of a document, which give meaning to the numbers in the text.
#[derive(Default)]
struct Tables {
    /// The name of each font, by font number.
    names: HashMap<i32, String>,
    /// The classic color table. `None` is the default color, which is
    /// what the first entry always is.
    colors: Vec<Option<[u8; 3]>>,
    /// Cocoa's restatement of the color table. `None` where it defers to
    /// the classic table, or names a space this reader does not know.
    expanded: Vec<Option<Color>>,
}

impl Tables {
    /// The attributes a run has under some formatting.
    fn resolve(&self, character: &Character) -> CharacterAttributes {
        let size = match (character.milli_points, character.half_points) {
            (Some(milli), _) if milli > 0 => Some(f64::from(milli) / 1000.0),
            (_, Some(half)) if half > 0 => Some(f64::from(half) / 2.0),
            _ => None,
        };
        let color = usize::try_from(character.color)
            .ok()
            .filter(|index| *index > 0)
            .and_then(|index| {
                let expanded = self.expanded.get(index).copied().flatten();
                let classic = || {
                    let [red, green, blue] = self.colors.get(index).copied().flatten()?;
                    Some(Color {
                        red: f64::from(red) / 255.0,
                        green: f64::from(green) / 255.0,
                        blue: f64::from(blue) / 255.0,
                        alpha: 1.0,
                        space: ColorSpace::Classic,
                    })
                };
                expanded.or_else(classic)
            });
        CharacterAttributes {
            font: character
                .font
                .and_then(|number| self.names.get(&number).cloned()),
            size,
            color,
            bold: character.bold,
            italic: character.italic,
            underline: character.underline,
            strikethrough: character.strikethrough,
            kerning: character.kerning.map(|twips| f64::from(twips) / 20.0),
            baseline_shift: f64::from(character.raised) / 2.0,
            script: character.script,
        }
    }
}

/// A color of either color table, while its control words are being read.
#[derive(Default)]
struct ColorEntry {
    red: Option<i32>,
    green: Option<i32>,
    blue: Option<i32>,
    /// The space an entry of the expanded table names, if the reader knows
    /// it.
    space: Option<ColorSpace>,
    /// The components of an entry of the expanded table, in 100,000ths.
    components: [i32; 4],
    /// How many components the entry has given, including any beyond four.
    count: usize,
}

/// The styles of the text read so far. Kept only for [`read_attributed`].
#[derive(Default)]
struct Styles {
    /// The runs so far. The last one is still growing, and its end is not
    /// yet set.
    runs: Vec<Run>,
    /// The formatting the last run began under.
    current: Option<Character>,
    paragraphs: Vec<Paragraph>,
    /// Where the paragraph being read starts.
    paragraph_start: usize,
    /// The formatting of the paragraph being read.
    paragraph: ParagraphState,
    /// Whether the paragraph being read has any text yet. Its formatting is
    /// what was in force at its first character, which is how Cocoa reads
    /// it; until then it follows the control words.
    begun: bool,
}

/// Everything the reader keeps while it works.
struct Reader {
    plain: Plain,
    /// The styles, if they are wanted.
    styles: Option<Styles>,
    /// Whether a limit on the styles has been met, and nothing more is read.
    stopped: bool,
    group: Group,
    stack: Vec<Group>,
    tables: Tables,
    /// The encoding of fonts that do not name one: the document's code page.
    default_encoding: &'static Encoding,
    /// The encoding each font of the font table calls for, by font number.
    encodings: HashMap<i32, &'static Encoding>,
    /// The font of text that selects none, if the document names one.
    default_font: Option<i32>,
    /// The font the font table is describing.
    defining: Option<i32>,
    /// The name of that font, so far.
    name: String,
    /// The color a color table is describing.
    entry: ColorEntry,
    /// Bytes written as `\'hh` and not yet decoded. A character may take two.
    bytes: Vec<u8>,
    /// Fallback characters still to be skipped after a `\u`.
    skip: usize,
    /// The first half of a character written as two UTF-16 units.
    high: Option<u16>,
}

impl Reader {
    /// Reads a document to its end, or to a limit.
    fn run(rtf: &str, styles: Option<Styles>) -> Self {
        let mut reader = Reader {
            plain: Plain::default(),
            styles,
            stopped: false,
            group: Group {
                destination: Destination::Body,
                fallback: 1,
                character: Character::default(),
                paragraph: ParagraphState::default(),
            },
            stack: Vec::new(),
            tables: Tables::default(),
            default_encoding: encoding_rs::WINDOWS_1252,
            encodings: HashMap::new(),
            default_font: None,
            defining: None,
            name: String::new(),
            entry: ColorEntry::default(),
            bytes: Vec::new(),
            skip: 0,
            high: None,
        };
        reader.read(rtf);
        reader.decode_bytes();
        reader
    }

    /// Takes the document apart into text and control words.
    fn read(&mut self, rtf: &str) {
        let mut chars = rtf.chars().peekable();
        while let Some(c) = chars.next() {
            if self.plain.text.len() > MAX_TEXT {
                self.plain.truncated = true;
                break;
            }
            if self.stopped {
                break;
            }
            // A run of `\'hh` is decoded as a whole, when something else ends it.
            let continues_bytes = c == '\\' && chars.peek() == Some(&'\'');
            if !continues_bytes {
                self.decode_bytes();
            }

            match c {
                '{' => {
                    if self.stack.len() >= MAX_DEPTH {
                        self.plain.truncated = true;
                        break;
                    }
                    self.stack.push(self.group);
                    self.skip = 0;
                }
                '}' => {
                    match self.stack.pop() {
                        Some(outer) => self.group = outer,
                        None => break,
                    }
                    self.skip = 0;
                    if self.stack.is_empty() {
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
                            if self.skip > 0 {
                                self.skip -= 1;
                            } else {
                                self.bytes.push(byte);
                            }
                        }
                    }
                    // A backslash before a line end is how Cocoa writes a line break.
                    Some('\n') | Some('\r') => self.text('\n'),
                    Some(literal @ ('{' | '}' | '\\')) => self.text(literal),
                    Some('~') => self.text('\u{a0}'),
                    Some('_') => self.text('\u{2011}'),
                    Some('*') => self.group.destination = Destination::Ignored,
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
                        self.control(&word, number.parse().ok());
                    }
                    // Any other control symbol, such as the optional hyphen `\-`.
                    Some(_) => {}
                },
                other => self.text(other),
            }
        }
    }

    /// Handles a control word and its number, if it has one.
    fn control(&mut self, word: &str, parameter: Option<i32>) {
        // Most control words set a flag, and turn it off with a zero.
        let on = parameter != Some(0);
        let number = parameter.unwrap_or(0);
        let destination = self.group.destination;
        let character = &mut self.group.character;
        let paragraph = &mut self.group.paragraph;
        match word {
            "b" => character.bold = on,
            "i" => character.italic = on,
            "ul" => character.underline = on,
            "ulnone" => character.underline = false,
            // The other kinds of underline, which the model does not tell
            // apart from the plain one.
            "uld" | "uldb" | "uldash" | "uldashd" | "uldashdd" | "ulth" | "ulw" | "ulwave" => {
                character.underline = on;
            }
            "strike" | "striked" => character.strikethrough = on,
            "fs" => {
                character.half_points = parameter;
                character.milli_points = None;
            }
            "fsmilli" => character.milli_points = parameter,
            "cf" => character.color = number,
            // Cocoa states the same spacing twice, in quarter-points and
            // then exactly.
            "expnd" => character.kerning = Some(number.saturating_mul(5)),
            "expndtw" => character.kerning = Some(number),
            // `\kerning0` is how Cocoa writes a kern of zero, as distinct
            // from no word on kerning at all.
            "kerning" if parameter == Some(0) => {
                character.kerning = character.kerning.or(Some(0));
            }
            "up" => character.raised = parameter.unwrap_or(6),
            "dn" => character.raised = parameter.unwrap_or(6).saturating_neg(),
            "super" => character.script = ScriptPosition::Superscript,
            "sub" => character.script = ScriptPosition::Subscript,
            "nosupersub" => character.script = ScriptPosition::Normal,
            "plain" => {
                *character = Character {
                    font: self.default_font,
                    ..Character::default()
                };
            }
            "deff" => {
                self.default_font = parameter;
                character.font = character.font.or(parameter);
            }

            "pard" => *paragraph = ParagraphState::default(),
            "ql" => paragraph.alignment = Alignment::Left,
            "qc" => paragraph.alignment = Alignment::Center,
            "qr" => paragraph.alignment = Alignment::Right,
            "qj" => paragraph.alignment = Alignment::Justified,
            "qnatural" => paragraph.alignment = Alignment::Natural,
            "sl" => paragraph.line = number,
            "slmult" => paragraph.multiple = parameter == Some(1),
            "slleading" => paragraph.leading = number,
            "sb" => paragraph.before = number,
            "sa" => paragraph.after = number,
            "li" | "lin" => paragraph.left = number,
            "fi" => paragraph.first = number,
            "ri" | "rin" => paragraph.right = number,

            "red" if destination == Destination::ColorTable => self.entry.red = parameter,
            "green" if destination == Destination::ColorTable => self.entry.green = parameter,
            "blue" if destination == Destination::ColorTable => self.entry.blue = parameter,
            "csgray" if destination == Destination::ExpandedColorTable => {
                self.entry.space = Some(ColorSpace::GenericGray);
            }
            "cssrgb" if destination == Destination::ExpandedColorTable => {
                self.entry.space = Some(ColorSpace::Srgb);
            }
            "csgenericrgb" if destination == Destination::ExpandedColorTable => {
                self.entry.space = Some(ColorSpace::GenericRgb);
            }
            "cspthree" if destination == Destination::ExpandedColorTable => {
                self.entry.space = Some(ColorSpace::DisplayP3);
            }
            "c" if destination == Destination::ExpandedColorTable => {
                if let Some(component) = self.entry.components.get_mut(self.entry.count) {
                    *component = number;
                }
                self.entry.count = self.entry.count.saturating_add(1);
            }
            "colortbl" => {
                self.group.destination = Destination::ColorTable;
                self.entry = ColorEntry::default();
            }
            "expandedcolortbl" => {
                self.group.destination = Destination::ExpandedColorTable;
                self.entry = ColorEntry::default();
            }

            _ => self.other_control(word, parameter),
        }
        // A paragraph that has no text yet takes its formatting from the
        // control words as they come.
        if self.group.destination == Destination::Body
            && let Some(styles) = &mut self.styles
            && !styles.begun
        {
            styles.paragraph = self.group.paragraph;
        }
    }

    /// Handles the control words that stand for text, or say how text is
    /// encoded or where it belongs.
    fn other_control(&mut self, word: &str, parameter: Option<i32>) {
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
            "ansicpg" => self.default_encoding = code_page(parameter.unwrap_or(1252)),
            "mac" => self.default_encoding = encoding_rs::MACINTOSH,
            "f" => match self.group.destination {
                Destination::FontTable => self.defining = parameter,
                _ => self.group.character.font = parameter,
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
            "stylesheet" | "info" | "pict" | "object" | "header" | "footer" | "footnote"
            | "fldinst" | "listtable" | "listoverridetable" | "generator" | "NeXTGraphic" => {
                self.group.destination = Destination::Ignored;
            }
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
        if self.stopped {
            return;
        }
        match self.group.destination {
            Destination::Body => {
                if !self.begin_character() {
                    self.stopped = true;
                    self.plain.truncated = true;
                    return;
                }
                self.plain.text.push(c);
                if c == '\n' {
                    self.end_paragraph();
                }
            }
            Destination::FontTable if c == ';' => {
                let name = self.name.trim();
                if !name.is_empty() && self.plain.fonts.len() < MAX_FONTS {
                    self.plain.fonts.push(name.to_owned());
                    if let Some(number) = self.defining {
                        self.tables.names.insert(number, name.to_owned());
                    }
                }
                self.name.clear();
            }
            Destination::FontTable => {
                if self.name.len() < 200 {
                    self.name.push(c);
                }
            }
            Destination::ColorTable if c == ';' => self.end_color(),
            Destination::ExpandedColorTable if c == ';' => self.end_expanded_color(),
            Destination::ColorTable | Destination::ExpandedColorTable | Destination::Ignored => {}
        }
    }

    /// Notes the styles of a character about to join the text. Returns
    /// whether there is room for it.
    fn begin_character(&mut self) -> bool {
        let Some(styles) = &mut self.styles else {
            return true;
        };
        if !styles.begun {
            styles.paragraph = self.group.paragraph;
            styles.begun = true;
        }
        if styles.current != Some(self.group.character) {
            let attributes = self.tables.resolve(&self.group.character);
            // Different formatting can come to the same attributes: two
            // entries of the color table may hold one color.
            let same = styles
                .runs
                .last()
                .is_some_and(|last| last.attributes == attributes);
            if !same {
                if styles.runs.len() >= MAX_RUNS {
                    return false;
                }
                let at = self.plain.text.len();
                if let Some(last) = styles.runs.last_mut() {
                    last.range.end = at;
                }
                styles.runs.push(Run {
                    range: at..at,
                    attributes,
                });
            }
            styles.current = Some(self.group.character);
        }
        true
    }

    /// Closes the paragraph whose `\n` has just joined the text.
    fn end_paragraph(&mut self) {
        let Some(styles) = &mut self.styles else {
            return;
        };
        let end = self.plain.text.len();
        styles.paragraphs.push(Paragraph {
            range: styles.paragraph_start..end,
            attributes: styles.paragraph.resolve(),
        });
        styles.paragraph_start = end;
        styles.paragraph = self.group.paragraph;
        styles.begun = false;
        if styles.paragraphs.len() >= MAX_RUNS {
            self.stopped = true;
            self.plain.truncated = true;
        }
    }

    /// Closes an entry of the classic color table. One that states no
    /// component is the default color.
    fn end_color(&mut self) {
        let entry = std::mem::take(&mut self.entry);
        if self.tables.colors.len() < MAX_COLORS {
            let byte = |component: Option<i32>| component.unwrap_or(0).clamp(0, 255) as u8;
            let stated = entry.red.is_some() || entry.green.is_some() || entry.blue.is_some();
            let color = stated.then(|| [byte(entry.red), byte(entry.green), byte(entry.blue)]);
            self.tables.colors.push(color);
        }
    }

    /// Closes an entry of the expanded color table. An empty one, or one
    /// this reader cannot make sense of, defers to the classic table.
    fn end_expanded_color(&mut self) {
        let entry = std::mem::take(&mut self.entry);
        if self.tables.expanded.len() < MAX_COLORS {
            // A component is a share from 0 to 1 and is held to that:
            // OmniGraffle's own documents say `\c100001` now and then (its
            // German Mind Map does), a hair over from Cocoa's arithmetic,
            // which would otherwise come back as 100000 from our writer
            // and make a text read differently the second time.
            let unit =
                |index: usize| (f64::from(entry.components[index]) / 100_000.0).clamp(0.0, 1.0);
            // The last component is the alpha, where there is one more than
            // the space has channels.
            let color = match (entry.space, entry.count) {
                (Some(space @ ColorSpace::GenericGray), 1 | 2) => Some(Color {
                    red: unit(0),
                    green: unit(0),
                    blue: unit(0),
                    alpha: if entry.count == 2 { unit(1) } else { 1.0 },
                    space,
                }),
                (Some(ColorSpace::GenericGray) | None, _) => None,
                (Some(space), 3 | 4) => Some(Color {
                    red: unit(0),
                    green: unit(1),
                    blue: unit(2),
                    alpha: if entry.count == 4 { unit(3) } else { 1.0 },
                    space,
                }),
                (Some(_), _) => None,
            };
            self.tables.expanded.push(color);
        }
    }

    /// How bytes written as `\'hh` are decoded: a property of the font they
    /// are set in.
    fn encoding(&self) -> &'static Encoding {
        let font = match self.group.destination {
            // The bytes of a font's name are in the document's code page.
            Destination::FontTable => None,
            _ => self.group.character.font,
        };
        font.and_then(|font| self.encodings.get(&font).copied())
            .unwrap_or(self.default_encoding)
    }

    /// Decodes the bytes collected from a run of `\'hh`.
    fn decode_bytes(&mut self) {
        if self.bytes.is_empty() {
            return;
        }
        let bytes = std::mem::take(&mut self.bytes);
        let (decoded, _) = self.encoding().decode_without_bom_handling(&bytes);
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

/// A document thrown together from the pieces documents are made of, well
/// formed only by chance. The same seed gives the same document. Tests here
/// and of layout feed on these.
#[cfg(test)]
pub(crate) fn scrambled(seed: u64) -> String {
    const PIECES: &[&str] = &[
        "{",
        "}",
        "{",
        "}",
        r"\",
        ";",
        " ",
        "-",
        "7",
        "word",
        "two words ",
        "\\\n",
        r"\'e9",
        r"\'96\'7b",
        r"\'",
        concat!(r"\u", "12488 "),
        concat!(r"\u", "55357 "),
        concat!(r"\u", "56898 "),
        concat!(r"\u", "8232 "),
        r"\uc0 ",
        r"\*",
        r"\par ",
        r"\tab ",
        r"\b",
        r"\b0 ",
        r"\i ",
        r"\ul ",
        r"\ulnone ",
        r"\strike ",
        r"\f0 ",
        r"\f1 ",
        r"\f",
        r"\fs",
        r"\fs24 ",
        r"\fs86 ",
        r"\fsmilli19852 ",
        r"\cf0 ",
        r"\cf1 ",
        r"\cf2 ",
        r"\expnd0\expndtw0\kerning0 ",
        r"\expndtw30 ",
        r"\up6 ",
        r"\dn4 ",
        r"\super ",
        r"\nosupersub ",
        r"\plain ",
        r"\deff1 ",
        r"\pard",
        r"\ql ",
        r"\qc ",
        r"\qr ",
        r"\qj ",
        r"\sl-300 ",
        r"\sl360\slmult1 ",
        r"\slleading120 ",
        r"\sb100\sa200 ",
        r"\li360\fi-360\ri180 ",
        r"\red9",
        r"\c5",
        r"\cssrgb",
        r"{\fonttbl\f0\fnil Helvetica;\f1\fnil\fcharset128 HiraginoSans-W3;}",
        r"{\fonttbl",
        r"{\colortbl;\red255\green0\blue0;\red0\green0\blue255;}",
        r"{\colortbl",
        r"{\*\expandedcolortbl;;\cssrgb\c100000\c0\c0;\csgray\c50000\c50000;}",
        r"{\*\expandedcolortbl",
        r"{\info{\title x}}",
    ];
    // A linear congruential generator: small, and the same everywhere.
    let mut state = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let mut next = |below: usize| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as usize % below
    };
    let mut document = String::from(r"{\rtf1\ansi");
    for _ in 0..next(60) {
        document.push_str(PIECES[next(PIECES.len())]);
    }
    if next(4) > 0 {
        document.push('}');
    }
    document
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

    /// Reads a document with its styles, and checks what every reading must
    /// satisfy.
    fn attributed(rtf: &str) -> AttributedText {
        let rich = read_attributed(rtf);
        assert!(rich.attributed.is_consistent(), "{rtf:?}");
        assert_eq!(rich.attributed.text, read(rtf).text, "{rtf:?}");
        for run in &rich.attributed.runs {
            if let Some(font) = &run.attributes.font {
                assert!(rich.fonts.contains(font), "{rtf:?}");
            }
        }
        rich.attributed
    }

    /// The text of each run, with one of its attributes.
    fn pieces<T>(
        text: &AttributedText,
        attribute: impl Fn(&CharacterAttributes) -> T,
    ) -> Vec<(&str, T)> {
        text.runs
            .iter()
            .map(|run| (&text.text[run.range.clone()], attribute(&run.attributes)))
            .collect()
    }

    /// The text of each paragraph, with one of its attributes.
    fn paragraphs<T>(
        text: &AttributedText,
        attribute: impl Fn(&ParagraphAttributes) -> T,
    ) -> Vec<(&str, T)> {
        text.paragraphs
            .iter()
            .map(|paragraph| {
                (
                    &text.text[paragraph.range.clone()],
                    attribute(&paragraph.attributes),
                )
            })
            .collect()
    }

    #[test]
    fn reads_the_styles_of_a_cocoa_document() {
        let text = attributed(GARAGE);
        assert_eq!(text.text, "Garage");
        assert_eq!(text.runs.len(), 1);
        let run = &text.runs[0];
        assert_eq!(run.range, 0..6);
        assert_eq!(
            run.attributes,
            CharacterAttributes {
                font: Some("HelveticaNeue".into()),
                size: Some(43.0),
                color: Some(Color {
                    red: 0.4,
                    green: 0.4,
                    blue: 0.4,
                    alpha: 1.0,
                    space: ColorSpace::Srgb,
                }),
                ..Default::default()
            }
        );
        assert_eq!(text.paragraphs.len(), 1);
        assert_eq!(text.paragraphs[0].range, 0..6);
        assert_eq!(
            text.paragraphs[0].attributes,
            ParagraphAttributes {
                alignment: Alignment::Right,
                ..Default::default()
            }
        );
    }

    #[test]
    fn a_run_ends_where_the_formatting_changes() {
        let text = attributed(
            r"{\rtf1{\fonttbl\f0\fnil Helvetica;\f1\fnil Times-Roman;}\f0\fs24 a\b b\b0 c\i d\i0\f1\fs20 e}",
        );
        assert_eq!(text.text, "abcde");
        assert_eq!(
            pieces(&text, |a| (
                a.font.clone().unwrap(),
                a.size.unwrap(),
                a.bold,
                a.italic
            )),
            [
                ("a", ("Helvetica".to_owned(), 12.0, false, false)),
                ("b", ("Helvetica".to_owned(), 12.0, true, false)),
                ("c", ("Helvetica".to_owned(), 12.0, false, false)),
                ("d", ("Helvetica".to_owned(), 12.0, false, true)),
                ("e", ("Times-Roman".to_owned(), 10.0, false, false)),
            ]
        );
    }

    #[test]
    fn formatting_ends_with_its_group() {
        let text = attributed(r"{\rtf1 a{\b b{\i c}d}e}");
        assert_eq!(
            pieces(&text, |a| (a.bold, a.italic)),
            [
                ("a", (false, false)),
                ("b", (true, false)),
                ("c", (true, true)),
                ("d", (true, false)),
                ("e", (false, false)),
            ]
        );
    }

    #[test]
    fn neighbours_that_come_to_the_same_are_one_run() {
        // The same formatting, stated twice in different groups.
        assert_eq!(attributed(r"{\rtf1{\b a}{\b b}}").runs.len(), 1);
        // Formatting that is turned on and off again before any text.
        assert_eq!(attributed(r"{\rtf1 a\b\b0 b}").runs.len(), 1);
        // Two entries of the color table with one color.
        let text = attributed(
            r"{\rtf1{\colortbl;\red9\green9\blue9;\red9\green9\blue9;}\cf1 a\cf2 b\cf0 c}",
        );
        assert_eq!(text.runs.len(), 2);
        assert_eq!(text.runs[0].range, 0..2);
    }

    #[test]
    fn a_size_in_thousandths_outranks_one_in_halves() {
        let text = attributed(r"{\rtf1\fs39\fsmilli19852 a\fs24 b\fsmilli11500 c\fs0 d}");
        assert_eq!(
            pieces(&text, |a| a.size),
            [
                ("a", Some(19.852)),
                ("b", Some(12.0)),
                ("c", Some(11.5)),
                ("d", None),
            ]
        );
    }

    #[test]
    fn colors_come_from_the_expanded_table_where_it_speaks() {
        let rtf = concat!(
            r"{\rtf1{\colortbl;\red255\green255\blue255;\red83\green83\blue83;",
            r"\red63\green86\blue254;\red83\green103\blue112;\red0\green0\blue0;",
            r"\red0\green0\blue0;\red1\green2\blue3;}",
            r"{\*\expandedcolortbl;;\cssrgb\c40000\c40000\c40000;",
            r"\csgenericrgb\c24706\c33725\c99608;\cspthree\c41320\c47798\c50982\c50000;",
            r"\csgray\c0\c54000;\cssrgb\c0\c0\c0\cname textColor;\csunheardof\c1\c2\c3;}",
            r"\cf1 a\cf2 b\cf3 c\cf4 d\cf5 e\cf6 f\cf7 g\cf0 h\cf99 i\cf-1 j}",
        );
        let text = attributed(rtf);
        assert_eq!(text.text, "abcdefghij");
        let color = |red, green, blue, alpha, space| {
            Some(Color {
                red,
                green,
                blue,
                alpha,
                space,
            })
        };
        assert_eq!(
            pieces(&text, |a| a.color),
            [
                // An empty entry defers to the classic table.
                ("a", color(1.0, 1.0, 1.0, 1.0, ColorSpace::Classic)),
                ("b", color(0.4, 0.4, 0.4, 1.0, ColorSpace::Srgb)),
                (
                    "c",
                    color(0.24706, 0.33725, 0.99608, 1.0, ColorSpace::GenericRgb)
                ),
                (
                    "d",
                    color(0.4132, 0.47798, 0.50982, 0.5, ColorSpace::DisplayP3)
                ),
                ("e", color(0.0, 0.0, 0.0, 0.54, ColorSpace::GenericGray)),
                // A named color is taken at the value given for it.
                ("f", color(0.0, 0.0, 0.0, 1.0, ColorSpace::Srgb)),
                // An entry in a space the reader has not heard of defers to
                // the classic table too.
                (
                    "g",
                    color(
                        1.0 / 255.0,
                        2.0 / 255.0,
                        3.0 / 255.0,
                        1.0,
                        ColorSpace::Classic
                    )
                ),
                // Color 0 is the default, and so is one the table lacks.
                ("hij", None),
            ]
        );
    }

    #[test]
    fn a_classic_color_table_is_enough() {
        let text = attributed(r"{\rtf1{\colortbl;\red255\green0\blue999;}\cf1 a}");
        assert_eq!(
            text.runs[0].attributes.color,
            Some(Color {
                red: 1.0,
                green: 0.0,
                blue: 1.0,
                alpha: 1.0,
                space: ColorSpace::Classic,
            })
        );
    }

    #[test]
    fn reads_lines_under_and_through() {
        let text = attributed(r"{\rtf1\ul a\ulnone b\ul c\ul0 d\uldb e\strike f\strike0 g}");
        assert_eq!(
            pieces(&text, |a| (a.underline, a.strikethrough)),
            [
                ("a", (true, false)),
                ("b", (false, false)),
                ("c", (true, false)),
                ("d", (false, false)),
                ("e", (true, false)),
                ("f", (true, true)),
                ("g", (true, false)),
            ]
        );
    }

    #[test]
    fn reads_kerning() {
        let text = attributed(
            r"{\rtf1 a\expnd0\expndtw0\kerning0 b\kerning1\expnd2\expndtw10 c\expndtw-5 d{\kerning0 e}}",
        );
        assert_eq!(
            pieces(&text, |a| a.kerning),
            [
                ("a", None),
                ("b", Some(0.0)),
                ("c", Some(0.5)),
                // A kern of zero does not undo a kern that is stated.
                ("de", Some(-0.25)),
            ]
        );
    }

    #[test]
    fn reads_raised_and_lowered_text() {
        let text = attributed(r"{\rtf1\up6 a\dn4 b\up0 c\super d\sub e\nosupersub f}");
        assert_eq!(
            pieces(&text, |a| (a.baseline_shift, a.script)),
            [
                ("a", (3.0, ScriptPosition::Normal)),
                ("b", (-2.0, ScriptPosition::Normal)),
                ("c", (0.0, ScriptPosition::Normal)),
                ("d", (0.0, ScriptPosition::Superscript)),
                ("e", (0.0, ScriptPosition::Subscript)),
                ("f", (0.0, ScriptPosition::Normal)),
            ]
        );
    }

    #[test]
    fn plain_goes_back_to_the_default_font() {
        let text = attributed(
            r"{\rtf1\deff1{\fonttbl\f0\fnil Courier;\f1\fnil Geneva;}a\f0\b\fs40 b\plain c}",
        );
        assert_eq!(
            pieces(&text, |a| (a.font.clone(), a.size, a.bold)),
            [
                ("a", (Some("Geneva".to_owned()), None, false)),
                ("b", (Some("Courier".to_owned()), Some(20.0), true)),
                ("c", (Some("Geneva".to_owned()), None, false)),
            ]
        );
        // A font the table does not hold is no font.
        assert_eq!(attributed(r"{\rtf1\f7 a}").runs[0].attributes.font, None);
    }

    #[test]
    fn runs_lie_between_characters() {
        // One character from a byte, one from a Unicode escape, and one
        // written as two UTF-16 units.
        let rtf = concat!(
            r"{\rtf1\uc0 caf\'e9\b \u",
            "12488 ",
            r"\b0 \u",
            "55357 ",
            r"\u",
            "56898 }"
        );
        let text = attributed(rtf);
        assert_eq!(
            pieces(&text, |a| a.bold),
            [
                ("caf\u{e9}", false),
                ("\u{30c8}", true),
                ("\u{1f642}", false)
            ]
        );
    }

    #[test]
    fn a_paragraph_has_the_formatting_of_its_first_character() {
        let text = attributed(concat!(
            r"{\rtf1\pard\qc one\",
            "\n",
            r"two\par\pard\qr three\par\qj\pard\ql four\par\pard five\qc\par\qnatural six}",
        ));
        assert_eq!(
            paragraphs(&text, |a| a.alignment),
            [
                ("one\n", Alignment::Center),
                // A line break starts a paragraph in the same formatting.
                ("two\n", Alignment::Center),
                ("three\n", Alignment::Right),
                ("four\n", Alignment::Left),
                // What is said after the paragraph has begun is too late.
                ("five\n", Alignment::Natural),
                ("six", Alignment::Natural),
            ]
        );
    }

    #[test]
    fn reads_the_spacing_of_paragraphs() {
        let text = attributed(
            r"{\rtf1\pard\sl-700 a\par\pard\sl276\slmult1\sa200\ri-198 b\par\pard\slleading120\sb100 c\par\pard\sl300\li720\fi-360\ri360 d\par\pard e}",
        );
        let of = |index: usize| text.paragraphs[index].attributes;
        assert_eq!(
            of(0),
            ParagraphAttributes {
                line_height: LineHeight::Exactly(35.0),
                ..Default::default()
            }
        );
        assert_eq!(
            of(1),
            ParagraphAttributes {
                line_height: LineHeight::Multiple(1.15),
                space_after: 10.0,
                right_indent: -9.9,
                ..Default::default()
            }
        );
        assert_eq!(
            of(2),
            ParagraphAttributes {
                line_spacing: 6.0,
                space_before: 5.0,
                ..Default::default()
            }
        );
        assert_eq!(
            of(3),
            ParagraphAttributes {
                line_height: LineHeight::AtLeast(15.0),
                left_indent: 36.0,
                first_line_indent: -18.0,
                right_indent: 18.0,
                ..Default::default()
            }
        );
        assert_eq!(of(4), ParagraphAttributes::default());
    }

    #[test]
    fn there_is_a_paragraph_after_the_last_line_break() {
        let text = attributed(r"{\rtf1 one\par two\par}");
        assert_eq!(paragraphs(&text, |_| ()).len(), 3);
        assert_eq!(text.paragraphs[2].range, 8..8);

        // An empty text keeps the formatting it would have had, which is
        // where typing into an empty shape starts from.
        let text = attributed(
            r"{\rtf1{\fonttbl\f0\fnil Helvetica;}\pard\qc\partightenfactor0\f0\fs24 \cf0 }",
        );
        assert_eq!(text.text, "");
        assert!(text.runs.is_empty());
        assert_eq!(
            paragraphs(&text, |a| a.alignment),
            [("", Alignment::Center)]
        );
    }

    #[test]
    fn formatting_inside_other_destinations_is_not_the_texts() {
        let text = attributed(
            r"{\rtf1{\stylesheet{\s0\qr\b\fs99 Normal;}}{\info{\title\qc\i x}}{\*\unknown\qj\ul y}a}",
        );
        assert_eq!(text.text, "a");
        assert_eq!(text.runs[0].attributes, CharacterAttributes::default());
        assert_eq!(
            text.paragraphs[0].attributes,
            ParagraphAttributes::default()
        );
    }

    #[test]
    fn styles_survive_damage() {
        for rtf in [
            "",
            "plain words",
            r"{\rtf1\b unclosed",
            r"}{\rtf1 x}",
            r"{\rtf1\fs99999999999999 a\fs-10 b\fsmilli-1 c\fs",
            r"{\rtf1\cf99999999999 a\cf-2147483648 b}",
            r"{\rtf1\sl-2147483648\slmult1\li2147483647\fi-2147483648 a\par\sl2147483647 b}",
            r"{\rtf1\up2147483647 a\dn-2147483648 b\expnd2147483647 c\expndtw-2147483648 d}",
            r"{\rtf1{\colortbl\red\green\blue;;;\red-5;}{\*\expandedcolortbl\c1\c2\c3\c4\c5\c6;\cssrgb;\csgray;;}\cf1 a\cf2 b\cf3 c\cf4 d}",
            r"{\rtf1{\colortbl;\red1;}{\*\expandedcolortbl;\cssrgb\c99999999999\c-5\c0;}\cf1 a}",
            r"{\rtf1{\fonttbl\f0;\f1 ;;;}\f0 a\f1 b}",
            r"{\rtf1\pard\par\par\pard}",
        ] {
            attributed(rtf);
        }
    }

    #[test]
    fn every_prefix_of_a_document_reads() {
        let document = concat!(
            r"{\rtf1\ansi\ansicpg1252\cocoartf2578{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;",
            r"\f1\fnil\fcharset128 HiraginoSans-W3;}{\colortbl;\red255\green255\blue255;",
            r"\red83\green83\blue83;}{\*\expandedcolortbl;;\cssrgb\c40000\c40000\c40000;}",
            r"\pard\tx560\slleading120\qc\partightenfactor0\f0\b\fs42 \cf2 \expnd0\expndtw0",
            r"\kerning0 Caf\'e9\",
            "\n",
            r"\pard\qr\f1\b0\fs24 \cf0 \'96\'7b\'8e\'77\ul under\ulnone{\i it}\par}",
        );
        let whole = attributed(document);
        assert_eq!(whole.text, "Caf\u{e9}\n\u{672c}\u{6307}underit\n");
        assert_eq!(
            pieces(&whole, |a| (a.bold, a.underline, a.italic)),
            [
                ("Caf\u{e9}\n", (true, false, false)),
                ("\u{672c}\u{6307}", (false, false, false)),
                ("under", (false, true, false)),
                ("it", (false, false, true)),
                ("\n", (false, false, false)),
            ]
        );
        assert_eq!(whole.paragraphs.len(), 3);
        for end in 0..document.len() {
            attributed(&document[..end]);
        }
    }

    #[test]
    fn the_runs_are_bounded() {
        let many = format!(r"{{\rtf1 {}}}", r"\b a\b0 b".repeat(MAX_RUNS));
        let rich = read_attributed(&many);
        assert!(rich.truncated);
        assert_eq!(rich.attributed.runs.len(), MAX_RUNS);
        assert_eq!(rich.attributed.text.len(), MAX_RUNS);
        assert!(rich.attributed.is_consistent());
        // The plain reader keeps no runs, and so has no such limit.
        let plain = read(&many);
        assert!(!plain.truncated);
        assert_eq!(plain.text.len(), 2 * MAX_RUNS);

        let few = format!(r"{{\rtf1 {}}}", r"\b a\b0 b".repeat(100));
        assert!(!read_attributed(&few).truncated);
    }

    #[test]
    fn the_paragraphs_are_bounded() {
        let many = format!(r"{{\rtf1 {}}}", r"\par ".repeat(MAX_RUNS + 10));
        let rich = read_attributed(&many);
        assert!(rich.truncated);
        assert_eq!(rich.attributed.paragraphs.len(), MAX_RUNS + 1);
        assert!(rich.attributed.is_consistent());
    }

    #[test]
    fn scrambled_documents_read() {
        let mut styled = 0;
        for seed in 0..5000 {
            let text = attributed(&scrambled(seed));
            styled += usize::from(text.runs.len() > 1);
        }
        // The scrambling is not so thorough that nothing survives it.
        assert!(styled > 500, "{styled}");
    }

    #[test]
    fn a_document_read_again_is_shared_and_another_is_not() {
        let one = r"{\rtf1\ansi{\fonttbl\f0 Helvetica;}\f0\fs24 One}";
        let two = r"{\rtf1\ansi{\fonttbl\f0 Helvetica;}\f0\fs24 Two}";
        let first = read_shared(one);
        assert!(std::sync::Arc::ptr_eq(&first, &read_shared(one)));
        assert_eq!(*first, read_attributed(one));
        let other = read_shared(two);
        assert!(!std::sync::Arc::ptr_eq(&first, &other));
        assert_eq!(other.attributed.text, "Two");
    }
}
