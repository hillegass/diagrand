//! How typed values are read from plist dictionaries and written back
//! without losing anything.
//!
//! Each dictionary of the file format maps to a struct, called a *node*
//! here. A node has three parts:
//!
//! - **fields**: typed values read from keys the node understands;
//! - **children**: other nodes, read from keys whose values are dictionaries
//!   or arrays of dictionaries;
//! - a [`Source`]: the dictionary the node was read from, less its children.
//!
//! Writing a node does not regenerate its dictionary from the fields. It
//! starts from the source and changes only the keys whose meaning has changed
//! since reading ([`merge`]). Two consequences follow.
//!
//! 1. Keys the node does not understand are written back untouched.
//! 2. Keys it does understand are written back *exactly as they were*, down
//!    to the type of a number or an explicitly stated default, unless the
//!    field was edited. Opening and saving a document changes nothing.
//!
//! For this to be correct, a node's canonical form (what it would write from
//! its fields alone) must distinguish any two different field values. An
//! enumeration that keeps unrecognised values therefore keeps them whole.

use diagrand_format::plist_io::{Dictionary, Value};

use crate::geometry::{self, BezPath, Point, Rect, Size};

thread_local! {
    /// Whether nodes are being parsed only to learn their fields (`merge`'s
    /// canonical form of what was read), so that `Source::read` need not
    /// copy the dictionary each reads. Writing a large document spent a
    /// fifth of its allocations on those copies (4 December 2026).
    static FIELDS_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Where a node came from.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) enum Source {
    /// Created by Diagrand. Written in canonical form.
    #[default]
    New,
    /// Read from a file that did not have this dictionary at all. The fields
    /// hold defaults, and nothing is written unless one of them changes.
    Absent,
    /// Read from a file.
    Read {
        /// The dictionary as read, without the keys taken by children.
        rest: Dictionary,
        /// The keys taken by children.
        taken: Vec<String>,
    },
}

impl Source {
    /// Records a dictionary that has been read. `is_child` says which entries
    /// became child nodes; those are left out, as the children hold them.
    pub(crate) fn read(dict: &Dictionary, is_child: impl Fn(&str, &Value) -> bool) -> Self {
        // A node parsed only for its canonical form, by `merge`, has no use
        // for a copy of what it was read from.
        if FIELDS_ONLY.get() {
            return Self::New;
        }
        let mut rest = Dictionary::new();
        let mut taken = Vec::new();
        for (key, value) in dict {
            if is_child(key, value) {
                taken.push(key.clone());
            } else {
                rest.insert(key.clone(), value.clone());
            }
        }
        // Two readings of one dictionary must compare equal whatever order its
        // keys arrive in.
        taken.sort();
        Self::Read { rest, taken }
    }

    /// Whether the file had this key and a child took it.
    pub(crate) fn took(&self, key: &str) -> bool {
        matches!(self, Self::Read { taken, .. } if taken.iter().any(|taken| taken == key))
    }

    pub(crate) fn is_new(&self) -> bool {
        matches!(self, Self::New)
    }
}

/// A struct that is read from one dictionary of the file format.
pub(crate) trait Node: Sized {
    /// Reads the node from its dictionary. Every key is optional: a missing or
    /// malformed one leaves its field at the default.
    fn parse(dict: &Dictionary) -> Self;

    fn source_mut(&mut self) -> &mut Source;

    /// Reads the node from a dictionary the file may not have.
    fn parse_optional(dict: Option<&Dictionary>) -> Self {
        match dict {
            Some(dict) => Self::parse(dict),
            None => Self::with_source(Source::Absent),
        }
    }

    /// The node with every field at its default.
    fn with_source(source: Source) -> Self {
        let mut node = Self::parse(&Dictionary::new());
        *node.source_mut() = source;
        node
    }
}

/// A dictionary being written, and whether it differs in meaning from what
/// was read.
pub(crate) struct Written {
    pub(crate) dict: Dictionary,
    pub(crate) changed: bool,
}

impl Written {
    /// Adds a child dictionary, if the child has anything to write.
    pub(crate) fn child(&mut self, key: &str, child: Option<Written>) {
        if let Some(child) = child {
            self.changed |= child.changed;
            self.dict.insert(key.into(), Value::Dictionary(child.dict));
        }
    }

    /// Adds an array of child dictionaries. An empty array is written only if
    /// the file had one, or the node is new.
    pub(crate) fn children(
        &mut self,
        source: &Source,
        key: &str,
        children: impl IntoIterator<Item = Written>,
    ) {
        let mut array = Vec::new();
        for child in children {
            self.changed |= child.changed;
            array.push(Value::Dictionary(child.dict));
        }
        if !array.is_empty() || source.took(key) || source.is_new() {
            self.dict.insert(key.into(), Value::Array(array));
        }
    }

    /// The dictionary, unless it is empty and the file did not have it.
    pub(crate) fn unless_empty(self, source: &Source) -> Option<Written> {
        let stated = matches!(source, Source::Read { .. });
        (stated || !self.dict.is_empty()).then_some(self)
    }
}

/// Writes a node's own fields.
///
/// `new` is the canonical form of the fields as they are now, and `canonical`
/// produces the canonical form of a dictionary as read. Wherever the two agree
/// the source's entry is kept, whatever its spelling; wherever they differ the
/// new entry replaces it.
pub(crate) fn merge(
    source: &Source,
    canonical: impl FnOnce(&Dictionary) -> Fields,
    new: Fields,
) -> Written {
    let empty = Dictionary::new();
    let base = match source {
        Source::New => {
            return Written {
                dict: new.into_dictionary(),
                changed: true,
            };
        }
        Source::Absent => &empty,
        Source::Read { rest, .. } => rest,
    };

    let was = FIELDS_ONLY.replace(true);
    let old = canonical(base);
    FIELDS_ONLY.set(was);
    let mut dict = base.clone();
    let mut changed = false;
    for (key, value) in new.iter() {
        if old.get(key) != Some(value) {
            dict.insert(key.to_owned(), value.clone());
            changed = true;
        }
    }
    for (key, _) in old.iter() {
        if !new.contains_key(key) {
            dict.remove(key);
            changed = true;
        }
    }
    Written { dict, changed }
}

/// Reads a number, which writers have stored as a real, an integer or a
/// numeric string. Values that are not finite are ignored.
pub(crate) fn number(dict: &Dictionary, key: &str) -> Option<f64> {
    as_number(dict.get(key)?)
}

pub(crate) fn as_number(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Real(real) => *real,
        Value::Integer(integer) => integer
            .as_signed()
            .map(|value| value as f64)
            .or_else(|| integer.as_unsigned().map(|value| value as f64))?,
        Value::String(text) => text.trim().parse().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

/// Reads a whole number, accepting a real or a string that holds one.
pub(crate) fn integer(dict: &Dictionary, key: &str) -> Option<i64> {
    as_integer(dict.get(key)?)
}

pub(crate) fn as_integer(value: &Value) -> Option<i64> {
    match value {
        Value::Integer(integer) => integer.as_signed(),
        Value::String(text) => text.trim().parse().ok(),
        Value::Real(real) if real.fract() == 0.0 && real.abs() < 9e15 => Some(*real as i64),
        _ => None,
    }
}

/// Reads a boolean, which the format writes as `"YES"`/`"NO"` for some keys
/// and as a real boolean for others.
pub(crate) fn flag(dict: &Dictionary, key: &str) -> Option<bool> {
    match dict.get(key)? {
        Value::Boolean(value) => Some(*value),
        Value::String(text) if text.eq_ignore_ascii_case("YES") => Some(true),
        Value::String(text) if text.eq_ignore_ascii_case("NO") => Some(false),
        Value::Integer(integer) => integer.as_signed().map(|value| value != 0),
        _ => None,
    }
}

pub(crate) fn string(dict: &Dictionary, key: &str) -> Option<String> {
    dict.get(key)?.as_string().map(str::to_owned)
}

pub(crate) fn point(dict: &Dictionary, key: &str) -> Option<Point> {
    as_point(dict.get(key)?)
}

pub(crate) fn as_point(value: &Value) -> Option<Point> {
    let (x, y) = geometry::parse_pair(value.as_string()?)?;
    Some(Point::new(x, y))
}

pub(crate) fn size(dict: &Dictionary, key: &str) -> Option<Size> {
    let (width, height) = geometry::parse_pair(dict.get(key)?.as_string()?)?;
    Some(Size::new(width, height))
}

pub(crate) fn rect(dict: &Dictionary, key: &str) -> Option<Rect> {
    geometry::parse_rect(dict.get(key)?.as_string()?)
}

/// Reads an array in which every element must convert, or nothing.
pub(crate) fn list<T>(
    dict: &Dictionary,
    key: &str,
    convert: impl Fn(&Value) -> Option<T>,
) -> Option<Vec<T>> {
    dict.get(key)?.as_array()?.iter().map(convert).collect()
}

/// Reads an array of points.
pub(crate) fn as_points(value: &Value) -> Option<Vec<Point>> {
    value.as_array()?.iter().map(as_point).collect()
}

/// Reads a path as the file writes one: `{elements: [...]}`, each element a
/// dictionary naming `MOVETO`, `LINETO`, `CURVETO` or `CLOSE` and its points.
/// An element Diagrand cannot read spoils the whole path, since a path with a
/// piece missing is a different path.
pub(crate) fn path(dict: &Dictionary, key: &str) -> Option<BezPath> {
    let elements = dictionary(dict, key)?.get("elements")?.as_array()?;
    let mut path = BezPath::new();
    for element in elements {
        let element = element.as_dictionary()?;
        match element.get("element")?.as_string()? {
            "MOVETO" => path.move_to(point(element, "point")?),
            // A path cannot begin with anything but a move.
            _ if path.elements().is_empty() => return None,
            "LINETO" => path.line_to(point(element, "point")?),
            "CURVETO" => path.curve_to(
                point(element, "control1")?,
                point(element, "control2")?,
                point(element, "point")?,
            ),
            "CLOSE" => path.close_path(),
            _ => return None,
        }
    }
    Some(path)
}

/// A path as a document holds one: the inverse of [`path`]. A curve of the
/// second degree, which the file has no name for, is written as the curve
/// of the third degree that draws the same.
pub(crate) fn path_value(path: &BezPath) -> Value {
    use kurbo::PathEl;
    let point = |point: Point| Value::String(geometry::format_pair(point.x, point.y));
    let element = |name: &str, points: &[(&str, Point)]| {
        let mut dict = Dictionary::new();
        dict.insert("element".into(), Value::String(name.into()));
        for (key, at) in points {
            dict.insert((*key).into(), point(*at));
        }
        Value::Dictionary(dict)
    };
    let mut last = Point::ZERO;
    let mut elements = Vec::new();
    for piece in path.elements() {
        match *piece {
            PathEl::MoveTo(to) => {
                elements.push(element("MOVETO", &[("point", to)]));
                last = to;
            }
            PathEl::LineTo(to) => {
                elements.push(element("LINETO", &[("point", to)]));
                last = to;
            }
            PathEl::QuadTo(control, to) => {
                let first = last + (control - last) * (2.0 / 3.0);
                let second = to + (control - to) * (2.0 / 3.0);
                elements.push(element(
                    "CURVETO",
                    &[("control1", first), ("control2", second), ("point", to)],
                ));
                last = to;
            }
            PathEl::CurveTo(first, second, to) => {
                elements.push(element(
                    "CURVETO",
                    &[("control1", first), ("control2", second), ("point", to)],
                ));
                last = to;
            }
            PathEl::ClosePath => elements.push(element("CLOSE", &[])),
        }
    }
    let mut dict = Dictionary::new();
    dict.insert("elements".into(), Value::Array(elements));
    Value::Dictionary(dict)
}

/// The dictionary under a key, if that is what the value is.
pub(crate) fn dictionary<'a>(dict: &'a Dictionary, key: &str) -> Option<&'a Dictionary> {
    dict.get(key)?.as_dictionary()
}

/// The dictionaries under a key, if the value is an array of nothing else.
pub(crate) fn dictionaries<'a>(dict: &'a Dictionary, key: &str) -> Option<Vec<&'a Dictionary>> {
    as_dictionaries(dict.get(key)?)
}

pub(crate) fn as_dictionaries(value: &Value) -> Option<Vec<&Dictionary>> {
    value.as_array()?.iter().map(Value::as_dictionary).collect()
}

/// Builds the canonical form of a node's fields.
///
/// The keys are the format's own, known when the code is written, so they
/// are kept as they are and not allocated: a canonical form is only
/// compared, and its keys become the dictionary's only where they are
/// written (4 December 2026: a document's keys were a third of what writing
/// it allocated).
#[derive(Default, Debug, Clone, PartialEq)]
pub(crate) struct Fields(Vec<(&'static str, Value)>);

impl Fields {
    pub(crate) fn finish(self) -> Fields {
        self
    }

    /// The value under a key.
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(known, _)| *known == key)
            .map(|(_, value)| value)
    }

    pub(crate) fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&'static str, &Value)> {
        self.0.iter().map(|(key, value)| (*key, value))
    }

    /// As a dictionary, in the order the fields were given.
    pub(crate) fn into_dictionary(self) -> Dictionary {
        self.0
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect()
    }

    pub(crate) fn value(&mut self, key: &'static str, value: impl Into<Value>) {
        let value = value.into();
        // A key given twice keeps its place and takes the later value, as a
        // dictionary would.
        match self.0.iter_mut().find(|(known, _)| *known == key) {
            Some((_, old)) => *old = value,
            None => self.0.push((key, value)),
        }
    }

    pub(crate) fn real(&mut self, key: &'static str, value: f64) {
        self.value(key, Value::Real(value));
    }

    pub(crate) fn real_unless(&mut self, key: &'static str, value: f64, default: f64) {
        if value != default {
            self.real(key, value);
        }
    }

    pub(crate) fn integer(&mut self, key: &'static str, value: i64) {
        self.value(key, value);
    }

    pub(crate) fn integer_unless(&mut self, key: &'static str, value: i64, default: i64) {
        if value != default {
            self.integer(key, value);
        }
    }

    pub(crate) fn string(&mut self, key: &'static str, value: &str) {
        self.value(key, value);
    }

    pub(crate) fn optional_string(&mut self, key: &'static str, value: Option<&str>) {
        if let Some(value) = value {
            self.string(key, value);
        }
    }

    pub(crate) fn optional_real(&mut self, key: &'static str, value: Option<f64>) {
        if let Some(value) = value {
            self.real(key, value);
        }
    }

    /// Writes a real boolean.
    pub(crate) fn boolean(&mut self, key: &'static str, value: bool) {
        self.value(key, value);
    }

    /// Writes a real `true`, for a key that is only ever written when set.
    pub(crate) fn boolean_if_set(&mut self, key: &'static str, value: bool) {
        if value {
            self.boolean(key, true);
        }
    }

    /// Writes a real boolean, but only when the value is not the default.
    pub(crate) fn boolean_unless(&mut self, key: &'static str, value: bool, default: bool) {
        if value != default {
            self.boolean(key, value);
        }
    }

    /// Writes `"YES"` or `"NO"`, but only when the value is not the default.
    pub(crate) fn yes_no_unless(&mut self, key: &'static str, value: bool, default: bool) {
        if value != default {
            self.string(key, if value { "YES" } else { "NO" });
        }
    }

    pub(crate) fn pair(&mut self, key: &'static str, a: f64, b: f64) {
        self.value(key, geometry::format_pair(a, b));
    }

    pub(crate) fn rect(&mut self, key: &'static str, rect: &Rect) {
        self.value(key, geometry::format_rect(rect));
    }

    pub(crate) fn points(&mut self, key: &'static str, points: &[Point]) {
        let points = points
            .iter()
            .map(|point| Value::String(geometry::format_pair(point.x, point.y)))
            .collect();
        self.value(key, Value::Array(points));
    }

    pub(crate) fn reals(&mut self, key: &'static str, values: &[f64]) {
        self.value(
            key,
            Value::Array(values.iter().copied().map(Value::Real).collect()),
        );
    }
}

/// Sorts the keys of every dictionary in a value, as Apple's XML plist writer
/// does, so that the same document is always written the same way.
pub(crate) fn sort_keys(value: &mut Value) {
    match value {
        Value::Dictionary(dict) => {
            dict.sort_keys();
            for (_, value) in dict.iter_mut() {
                sort_keys(value);
            }
        }
        Value::Array(array) => array.iter_mut().for_each(sort_keys),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict(entries: &[(&str, Value)]) -> Dictionary {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    /// A node with one sparse field, `Width`, whose default is 1.
    fn canonical(width: f64) -> Fields {
        let mut fields = Fields::default();
        fields.real_unless("Width", width, 1.0);
        fields.finish()
    }

    fn read_width(dict: &Dictionary) -> f64 {
        number(dict, "Width").unwrap_or(1.0)
    }

    fn write(source: &Source, width: f64) -> Written {
        merge(source, |dict| canonical(read_width(dict)), canonical(width))
    }

    #[test]
    fn an_unchanged_node_is_written_as_it_was_read() {
        // A width stored as a string, a default stated explicitly, an unknown key.
        for original in [
            dict(&[("Width", "2.5".into()), ("Mystery", 7.into())]),
            dict(&[("Width", 1.into())]),
            dict(&[]),
        ] {
            let source = Source::read(&original, |_, _| false);
            let written = write(&source, read_width(&original));
            assert_eq!(written.dict, original);
            assert!(!written.changed);
        }
    }

    #[test]
    fn a_changed_field_replaces_only_its_own_key() {
        let original = dict(&[("Width", "2.5".into()), ("Mystery", 7.into())]);
        let source = Source::read(&original, |_, _| false);

        let written = write(&source, 4.0);
        assert!(written.changed);
        assert_eq!(
            written.dict,
            dict(&[("Width", Value::Real(4.0)), ("Mystery", 7.into())])
        );

        // Back to the default: the key goes, as the format writes no defaults.
        let written = write(&source, 1.0);
        assert_eq!(written.dict, dict(&[("Mystery", 7.into())]));
    }

    #[test]
    fn a_new_node_is_written_canonically() {
        let written = write(&Source::New, 3.0);
        assert!(written.changed);
        assert_eq!(written.dict, dict(&[("Width", Value::Real(3.0))]));
    }

    #[test]
    fn an_absent_node_stays_absent_until_it_changes() {
        let unchanged = write(&Source::Absent, 1.0);
        assert!(unchanged.unless_empty(&Source::Absent).is_none());

        let changed = write(&Source::Absent, 2.0).unless_empty(&Source::Absent);
        assert_eq!(changed.unwrap().dict, dict(&[("Width", Value::Real(2.0))]));

        // An empty dictionary that the file did state is written back.
        let source = Source::read(&Dictionary::new(), |_, _| false);
        assert!(write(&source, 1.0).unless_empty(&source).is_some());
    }

    #[test]
    fn children_are_left_out_of_the_source() {
        let original = dict(&[
            ("Style", Value::Dictionary(Dictionary::new())),
            ("ID", 4.into()),
        ]);
        let source = Source::read(&original, |key, value| {
            key == "Style" && value.as_dictionary().is_some()
        });
        assert!(source.took("Style"));
        assert!(!source.took("ID"));
        assert!(matches!(&source, Source::Read { rest, .. } if rest.len() == 1));
    }

    #[test]
    fn numbers_are_read_from_any_spelling() {
        let dict = dict(&[
            ("real", Value::Real(2.5)),
            ("int", 3.into()),
            ("text", "0.617347".into()),
            ("word", "wide".into()),
            ("nan", Value::Real(f64::NAN)),
            ("whole", Value::Real(4.0)),
        ]);
        assert_eq!(number(&dict, "real"), Some(2.5));
        assert_eq!(number(&dict, "int"), Some(3.0));
        assert_eq!(number(&dict, "text"), Some(0.617347));
        assert_eq!(number(&dict, "word"), None);
        assert_eq!(number(&dict, "nan"), None);
        assert_eq!(number(&dict, "missing"), None);

        assert_eq!(integer(&dict, "int"), Some(3));
        assert_eq!(integer(&dict, "whole"), Some(4));
        assert_eq!(integer(&dict, "real"), None);
    }

    #[test]
    fn booleans_are_read_from_any_spelling() {
        let dict = dict(&[
            ("yes", "YES".into()),
            ("no", "NO".into()),
            ("real", true.into()),
            ("one", 1.into()),
            ("other", "maybe".into()),
        ]);
        assert_eq!(flag(&dict, "yes"), Some(true));
        assert_eq!(flag(&dict, "no"), Some(false));
        assert_eq!(flag(&dict, "real"), Some(true));
        assert_eq!(flag(&dict, "one"), Some(true));
        assert_eq!(flag(&dict, "other"), None);
    }

    #[test]
    fn keys_are_sorted_at_every_level() {
        let inner = dict(&[("b", 1.into()), ("a", 2.into())]);
        let mut value = Value::Dictionary(dict(&[
            ("z", Value::Array(vec![Value::Dictionary(inner)])),
            ("m", 0.into()),
        ]));
        sort_keys(&mut value);

        let root = value.as_dictionary().unwrap();
        assert_eq!(root.keys().collect::<Vec<_>>(), ["m", "z"]);
        let inner = root["z"].as_array().unwrap()[0].as_dictionary().unwrap();
        assert_eq!(inner.keys().collect::<Vec<_>>(), ["a", "b"]);
    }
}
