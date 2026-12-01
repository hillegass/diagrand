//! `diagrand raw`: the property list underneath a document.
//!
//! An escape hatch. Whatever the typed commands do not show yet can be found
//! here, by walking the keys of the file.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_format::plist_io::{Dictionary, Value};

use crate::text::{count, quote, quote_limited};
use crate::{Failure, open_file};

/// How much of a string is shown when it is one value among many.
const STRING_LIMIT: usize = 100;

pub(crate) fn run(
    path: &Path,
    keypath: Option<&str>,
    depth: usize,
    json: bool,
    out: &mut String,
) -> Result<(), Failure> {
    let file = open_file(path)?;
    let value = match keypath {
        Some(keypath) if !keypath.is_empty() => find(&file.data, keypath)?,
        _ => &file.data,
    };

    if json {
        write_json(out, value, 0)?;
        writeln!(out)?;
    } else {
        match value {
            // A value asked for by name is shown whole.
            Value::String(text) => writeln!(out, "{}", quote(text))?,
            Value::Dictionary(_) | Value::Array(_) => write_tree(out, value, depth, 0)?,
            scalar => writeln!(out, "{}", scalar_text(scalar))?,
        }
    }
    Ok(())
}

/// Follows a keypath down from the root.
fn find<'a>(root: &'a Value, keypath: &str) -> Result<&'a Value, Failure> {
    let mut value = root;
    let mut walked = String::new();
    for step in keypath.split('.') {
        let here = if walked.is_empty() {
            "the root"
        } else {
            walked.as_str()
        };
        value = match value {
            Value::Dictionary(dict) => dict.get(step).ok_or_else(|| {
                Failure::new(format!("{here} has no key {}", quote(step)))
                    .hint(format!("its keys are: {}", key_list(dict)))
            })?,
            Value::Array(array) => step
                .parse::<usize>()
                .ok()
                .and_then(|index| array.get(index))
                .ok_or_else(|| {
                    Failure::new(format!("{here} has no item {}", quote(step))).hint(format!(
                        "it is a list of {}, counted from 0",
                        count(array.len(), "item", "items")
                    ))
                })?,
            _ => {
                return Err(Failure::new(format!(
                    "{here} is {}, so {} cannot be looked up in it",
                    kind(value),
                    quote(step)
                )));
            }
        };
        if !walked.is_empty() {
            walked.push('.');
        }
        walked.push_str(step);
    }
    Ok(value)
}

fn key_list(dict: &Dictionary) -> String {
    let mut keys: Vec<&String> = dict.keys().collect();
    keys.sort();
    let keys: Vec<String> = keys.into_iter().map(|key| bare_or_quoted(key)).collect();
    if keys.is_empty() {
        "(none)".into()
    } else {
        keys.join(", ")
    }
}

/// A key as it is written in a listing. Keys come from the document, so one
/// that is not a plain word is quoted like any other document text.
fn bare_or_quoted(key: &str) -> String {
    let plain = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ' '));
    if plain {
        key.to_owned()
    } else {
        quote_limited(key, STRING_LIMIT).0
    }
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Dictionary(_) => "a dictionary",
        Value::Array(_) => "a list",
        Value::String(_) => "a string",
        Value::Integer(_) | Value::Real(_) => "a number",
        Value::Boolean(_) => "a boolean",
        Value::Data(_) => "data",
        Value::Date(_) => "a date",
        _ => "a value",
    }
}

/// A value that is not a container, on one line.
fn scalar_text(value: &Value) -> String {
    match value {
        Value::String(text) => quote_limited(text, STRING_LIMIT).0,
        Value::Integer(integer) => integer.to_string(),
        Value::Real(real) => format!("{real:?}"),
        Value::Boolean(boolean) => boolean.to_string(),
        Value::Data(data) => format!("<data, {}>", count(data.len(), "byte", "bytes")),
        Value::Date(date) => format!("<date {}>", date.to_xml_format()),
        Value::Uid(uid) => format!("<uid {}>", uid.get()),
        Value::Dictionary(dict) => format!("{{{}}}", count(dict.len(), "key", "keys")),
        Value::Array(array) => format!("[{}]", count(array.len(), "item", "items")),
        _ => "<unknown>".into(),
    }
}

/// Writes a container as an indented tree, `depth` levels deep. Containers
/// below that are summarised by their size.
fn write_tree(out: &mut String, value: &Value, depth: usize, indent: usize) -> std::fmt::Result {
    let pad = "  ".repeat(indent);
    let entry = |out: &mut String, label: String, value: &Value| -> std::fmt::Result {
        let is_container = matches!(value, Value::Dictionary(_) | Value::Array(_));
        writeln!(out, "{pad}{label}: {}", scalar_text(value))?;
        if is_container && depth > 1 {
            write_tree(out, value, depth - 1, indent + 1)?;
        }
        Ok(())
    };
    match value {
        Value::Dictionary(dict) => {
            let mut keys: Vec<&String> = dict.keys().collect();
            keys.sort();
            for key in keys {
                entry(out, bare_or_quoted(key), &dict[key.as_str()])?;
            }
        }
        Value::Array(array) => {
            for (index, item) in array.iter().enumerate() {
                entry(out, index.to_string(), item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Writes a value as JSON. Keys are sorted. Types JSON lacks are written as
/// one-key objects: `{"$data": "<base64>"}`, `{"$date": "..."}`, `{"$uid": n}`.
fn write_json(out: &mut String, value: &Value, indent: usize) -> std::fmt::Result {
    let pad = "  ".repeat(indent + 1);
    let close = "  ".repeat(indent);
    match value {
        Value::Dictionary(dict) if dict.is_empty() => write!(out, "{{}}"),
        Value::Dictionary(dict) => {
            let mut keys: Vec<&String> = dict.keys().collect();
            keys.sort();
            writeln!(out, "{{")?;
            for (position, key) in keys.iter().enumerate() {
                write!(out, "{pad}{}: ", json_string(key))?;
                write_json(out, &dict[key.as_str()], indent + 1)?;
                writeln!(out, "{}", if position + 1 < keys.len() { "," } else { "" })?;
            }
            write!(out, "{close}}}")
        }
        Value::Array(array) if array.is_empty() => write!(out, "[]"),
        Value::Array(array) => {
            writeln!(out, "[")?;
            for (position, item) in array.iter().enumerate() {
                write!(out, "{pad}")?;
                write_json(out, item, indent + 1)?;
                writeln!(out, "{}", if position + 1 < array.len() { "," } else { "" })?;
            }
            write!(out, "{close}]")
        }
        Value::String(text) => write!(out, "{}", json_string(text)),
        Value::Integer(integer) => write!(out, "{integer}"),
        Value::Real(real) if real.is_finite() => write!(out, "{real:?}"),
        Value::Real(_) => write!(out, "null"),
        Value::Boolean(boolean) => write!(out, "{boolean}"),
        Value::Data(data) => write!(out, "{{\"$data\": \"{}\"}}", base64(data)),
        Value::Date(date) => write!(out, "{{\"$date\": {}}}", json_string(&date.to_xml_format())),
        Value::Uid(uid) => write!(out, "{{\"$uid\": {}}}", uid.get()),
        _ => write!(out, "null"),
    }
}

/// Writes a JSON string. Everything outside printable ASCII is escaped, so
/// the output is safe to show whatever the document holds.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            ' '..='~' => out.push(c),
            c => {
                let mut units = [0; 2];
                for unit in c.encode_utf16(&mut units) {
                    write!(out, "\\u{unit:04x}").expect("writing to a string cannot fail");
                }
            }
        }
    }
    out.push('"');
    out
}

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let bytes = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let bits = u32::from(bytes[0]) << 16 | u32::from(bytes[1]) << 8 | u32::from(bytes[2]);
        for position in 0..4 {
            if position <= chunk.len() {
                let index = (bits >> (18 - 6 * position)) & 0x3f;
                out.push(char::from(ALPHABET[index as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        for (data, encoded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(data.as_bytes()), encoded);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn json_strings_are_plain_ascii() {
        assert_eq!(json_string("a\"b\\c\nd"), r#""a\"b\\c\nd""#);
        let escaped = json_string("é→🙂\u{1b}");
        assert!(escaped.is_ascii());
        assert_eq!(escaped.matches("\\u").count(), 5);
    }

    #[test]
    fn keys_are_quoted_only_when_they_must_be() {
        assert_eq!(bare_or_quoted("GraphicsList"), "GraphicsList");
        assert_eq!(bare_or_quoted("image fill"), "image fill");
        assert_eq!(bare_or_quoted("a.b"), "\"a.b\"");
        assert_eq!(bare_or_quoted("x\u{1b}[2J"), "\"x\\u{1b}[2J\"");
    }
}
