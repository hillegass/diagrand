//! Reading and writing property lists, to and from files or memory.
//!
//! Reading accepts any plist encoding (binary or XML) and detects which one it
//! has been given. Writing produces a binary plist unless XML is asked for by
//! name: binary is what OmniGraffle stores in its documents and puts on the
//! clipboard.

use std::io::Cursor;
use std::path::Path;

pub use plist::{Date, Dictionary, Error, Uid, Value};

/// Reads a plist from a file.
pub fn read_plist_file(path: impl AsRef<Path>) -> Result<Value, Error> {
    Value::from_file(path)
}

/// Reads a plist from memory, such as data taken off the clipboard.
pub fn read_plist_bytes(bytes: &[u8]) -> Result<Value, Error> {
    Value::from_reader(Cursor::new(bytes))
}

/// Writes a binary plist to a file, replacing any existing file.
pub fn write_plist_file(value: &Value, path: impl AsRef<Path>) -> Result<(), Error> {
    value.to_file_binary(path)
}

/// Encodes a binary plist in memory, such as data bound for the clipboard.
pub fn write_plist_bytes(value: &Value) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    value.to_writer_binary(&mut bytes)?;
    Ok(bytes)
}

/// Encodes an XML plist in memory, the form older OmniGraffle documents use.
pub fn write_plist_xml_bytes(value: &Value) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    value.to_writer_xml(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    /// One value of every plist type, including the awkward cases: integers of
    /// each width, a non-ASCII string (stored as UTF-16), and nested containers.
    fn sample() -> Value {
        let mut inner = Dictionary::new();
        inner.insert("Bounds".into(), "{{100, 100}, {300, 300}}".into());
        inner.insert("ID".into(), 2.into());

        let mut root = Dictionary::new();
        root.insert("true".into(), true.into());
        root.insert("false".into(), false.into());
        root.insert("small".into(), 7.into());
        root.insert("negative".into(), (-40_000).into());
        root.insert("big".into(), u64::MAX.into());
        root.insert("real".into(), 611.999_999_046_325_7.into());
        root.insert("ascii".into(), "ShapedGraphic".into());
        root.insert("unicode".into(), "Größe → 図形 🙂".into());
        root.insert("empty".into(), "".into());
        root.insert("data".into(), Value::Data((0..=255).collect()));
        root.insert(
            "date".into(),
            Value::Date((UNIX_EPOCH + Duration::from_secs(1_796_064_618)).into()),
        );
        root.insert("uid".into(), Value::Uid(Uid::new(42)));
        root.insert(
            "array".into(),
            Value::Array(vec![1.into(), "".into(), Value::Dictionary(inner)]),
        );
        root.insert("no entries".into(), Value::Dictionary(Dictionary::new()));
        Value::Dictionary(root)
    }

    #[test]
    fn round_trips_through_memory() {
        let value = sample();
        let bytes = write_plist_bytes(&value).unwrap();
        assert!(bytes.starts_with(b"bplist00"));
        assert_eq!(read_plist_bytes(&bytes).unwrap(), value);
    }

    #[test]
    fn round_trips_through_a_file() {
        let path =
            std::env::temp_dir().join(format!("diagrand-plist-{}.plist", std::process::id()));
        let value = sample();
        write_plist_file(&value, &path).unwrap();
        let read_back = read_plist_file(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read_back.unwrap(), value);
    }

    #[test]
    fn file_and_memory_encodings_match() {
        let path = std::env::temp_dir().join(format!("diagrand-same-{}.plist", std::process::id()));
        let value = sample();
        write_plist_file(&value, &path).unwrap();
        let on_disk = std::fs::read(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(on_disk.unwrap(), write_plist_bytes(&value).unwrap());
    }

    #[test]
    fn preserves_dictionary_key_order() {
        let bytes = write_plist_bytes(&sample()).unwrap();
        let value = read_plist_bytes(&bytes).unwrap();
        let keys: Vec<&String> = value.as_dictionary().unwrap().keys().collect();
        assert_eq!(&keys[..4], ["true", "false", "small", "negative"]);
    }

    #[test]
    fn reads_xml_plists() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Shape</key><string>Circle</string></dict></plist>"#;
        let value = read_plist_bytes(xml).unwrap();
        let shape = value.as_dictionary().unwrap()["Shape"].as_string();
        assert_eq!(shape, Some("Circle"));
    }

    #[test]
    fn round_trips_through_xml() {
        // XML has no way to write a UID, the one type only keyed archives use.
        let mut value = sample();
        assert!(write_plist_xml_bytes(&value).is_err());
        value.as_dictionary_mut().unwrap().remove("uid");

        let bytes = write_plist_xml_bytes(&value).unwrap();
        assert!(bytes.starts_with(b"<?xml"));
        assert_eq!(read_plist_bytes(&bytes).unwrap(), value);
    }

    #[test]
    fn rejects_malformed_input() {
        assert!(read_plist_bytes(b"").is_err());
        assert!(read_plist_bytes(b"not a plist").is_err());

        // A valid plist cut short anywhere must fail cleanly, never panic.
        let bytes = write_plist_bytes(&sample()).unwrap();
        for len in 0..bytes.len() {
            assert!(
                read_plist_bytes(&bytes[..len]).is_err(),
                "truncated to {len}"
            );
        }
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let error = read_plist_file("/nonexistent/diagrand.plist").unwrap_err();
        assert!(error.is_io());
    }
}
