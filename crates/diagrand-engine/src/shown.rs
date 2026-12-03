//! Words from a file, made fit to show in a window: a brand's name, a
//! color's, a font's, a style's description. Such words are data, and may
//! hold anything; shown as they are, a control character or one that turns
//! the direction of the text round it could make them say something else.
//! (The command line does not use this: it quotes and escapes what it
//! prints, `diagrand_cli::text::quote`.)

/// Whether a character turns the direction of the text round it: the marks
/// and the embeddings, overrides and isolates of Unicode's bidirectional
/// text.
pub fn turns(c: char) -> bool {
    matches!(
        c,
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// Words fit to show: no control characters and none that turn the
/// direction of the text, no space at either end, and no more than
/// `longest` characters, the last of them an ellipsis where it was cut.
pub fn fit_to_show(words: &str, longest: usize) -> String {
    let kept: String = words
        .chars()
        .filter(|c| !c.is_control() && !turns(*c))
        .collect();
    let kept = kept.trim();
    match kept.char_indices().nth(longest.max(1) - 1) {
        Some((at, _)) if kept[at..].chars().count() > 1 => {
            format!("{}…", kept[..at].trim_end())
        }
        _ => kept.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_made_fit_to_show() {
        let hostile = format!("  A{}B{}C{}  ", '\u{1b}', '\u{202E}', '\u{7}');
        assert_eq!(fit_to_show(&hostile, 64), "ABC");
        assert_eq!(fit_to_show("Light", 5), "Light");
        assert_eq!(fit_to_show("Lighter", 5), "Ligh…");
        assert_eq!(fit_to_show("", 5), "");
        assert!(turns('\u{2067}') && !turns('a'));
    }
}
