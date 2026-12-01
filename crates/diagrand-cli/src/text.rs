//! How values are written in listings.
//!
//! Text taken from a document is data, and a listing may be read by a
//! language model or shown in a terminal. So document text is only ever
//! written inside quotes, with anything that could act on a terminal or
//! disguise the text written as an escape.

use std::fmt::Write as _;

/// The longest piece of document text a listing shows unless asked for more.
pub const DEFAULT_TEXT_LIMIT: usize = 60;

/// Writes document text as a quoted string, shortened to `limit` characters.
/// A limit of 0 means no limit. The second value says whether it was shortened.
pub fn quote_limited(text: &str, limit: usize) -> (String, bool) {
    let total = text.chars().count();
    let shown = if limit == 0 { total } else { total.min(limit) };
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars().take(shown) {
        escape_into(&mut quoted, c);
    }
    quoted.push('"');
    if shown < total {
        write!(quoted, "… (+{} more)", total - shown).expect("writing to a string cannot fail");
    }
    (quoted, shown < total)
}

/// Writes document text as a quoted string, in full.
pub fn quote(text: &str) -> String {
    quote_limited(text, 0).0
}

/// Appends one character of document text, escaped if it is not plain.
fn escape_into(out: &mut String, c: char) {
    match c {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\t' => out.push_str("\\t"),
        '\r' => out.push_str("\\r"),
        c if is_unsafe(c) => {
            write!(out, "\\u{{{:x}}}", u32::from(c)).expect("writing to a string cannot fail");
        }
        c => out.push(c),
    }
}

/// Whether text can be printed as it is: nothing in it would change how
/// the text around it is displayed.
pub fn is_plain(text: &str) -> bool {
    !text.chars().any(is_unsafe)
}

/// Whether a character could change how the text around it is displayed:
/// control characters, which include the escape that starts terminal
/// sequences, and the invisible characters that reorder or hide text.
fn is_unsafe(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
        )
}

/// Writes an object's name as a handle: `@start`, or `@"two words"` when the
/// name is not a single plain word.
pub fn handle(name: &str) -> String {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if plain {
        format!("@{name}")
    } else {
        format!("@{}", quote_limited(name, DEFAULT_TEXT_LIMIT).0)
    }
}

/// Writes a number for a listing: at most two decimals, no trailing zeros.
pub fn number(value: f64) -> String {
    let mut text = format!("{value:.2}");
    if text.contains('.') {
        let kept = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(kept);
    }
    if text == "-0" { "0".into() } else { text }
}

/// Writes a count with its noun: `1 canvas`, `3 canvases`.
pub fn count(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_only_quoted() {
        assert_eq!(quote("Save record"), "\"Save record\"");
        assert_eq!(quote("Größe → 図形"), "\"Größe → 図形\"");
        assert_eq!(quote(""), "\"\"");
    }

    #[test]
    fn quotes_and_line_ends_are_escaped() {
        assert_eq!(quote("say \"hi\"\n\tnow\\"), r#""say \"hi\"\n\tnow\\""#);
    }

    #[test]
    fn terminal_and_invisible_characters_are_escaped() {
        // An escape sequence that would clear the screen, a bell, and a
        // character that reverses the direction of the text after it.
        let hostile = "\u{1b}[2J\u{7}safe\u{202e}txt";
        let quoted = quote(hostile);
        assert_eq!(quoted, r#""\u{1b}[2J\u{7}safe\u{202e}txt""#);
        assert!(quoted.chars().all(|c| !is_unsafe(c)));
    }

    #[test]
    fn long_text_is_shortened_and_says_so() {
        let (quoted, shortened) = quote_limited("abcdefghij", 4);
        assert_eq!(quoted, "\"abcd\"… (+6 more)");
        assert!(shortened);

        assert_eq!(quote_limited("abcd", 4), ("\"abcd\"".into(), false));
        assert_eq!(
            quote_limited("abcdefghij", 0),
            ("\"abcdefghij\"".into(), false)
        );
        // Counted in characters, not bytes.
        assert_eq!(quote_limited("図形図形", 2).0, "\"図形\"… (+2 more)");
    }

    #[test]
    fn handles_are_bare_only_when_plain() {
        assert_eq!(handle("start"), "@start");
        assert_eq!(handle("node-2.a_b"), "@node-2.a_b");
        assert_eq!(handle("Save record"), "@\"Save record\"");
        assert_eq!(handle("a\"b"), "@\"a\\\"b\"");
        assert_eq!(handle(""), "@\"\"");
    }

    #[test]
    fn numbers_are_short() {
        for (value, text) in [
            (175.0, "175"),
            (0.5, "0.5"),
            (12.345, "12.35"),
            (99.999, "100"),
            (-0.001, "0"),
            (-3.10, "-3.1"),
            (1e9, "1000000000"),
        ] {
            assert_eq!(number(value), text);
        }
    }

    #[test]
    fn counts_agree_with_their_nouns() {
        assert_eq!(count(1, "canvas", "canvases"), "1 canvas");
        assert_eq!(count(0, "canvas", "canvases"), "0 canvases");
    }
}
