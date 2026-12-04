//! The document: the root of `data.plist`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use diagrand_format::plist_io::{Dictionary, Value};

use crate::canvas::Canvas;
use crate::graphic::GraphicKind;
use crate::issue::{Issue, IssueKind};
use crate::raw::{self, Fields, Source, Written};

/// The schema version the current OmniGraffle writes, and the newest Diagrand
/// knows.
pub const CURRENT_VERSION: i64 = 16;

/// What can be said of a document in its `UserInfo`, as OmniGraffle's
/// Document Data inspector has it, in its order: the name it is shown by,
/// its key, and whether it is a list. The keys of the five fields and of
/// Authors are as OmniGraffle wrote them (`corpus/probes/byhand.graffle`, 4
/// December 2026; Comments is `kMDItemComments`, with an s, where
/// Spotlight's own is without). The other four lists follow Spotlight's
/// names and have not been seen.
pub const DOCUMENT_DATA: &[(&str, &str, bool)] = &[
    ("Subject", "kMDItemSubject", false),
    ("Copyright", "kMDItemCopyright", false),
    ("Version", "kMDItemVersion", false),
    ("Description", "kMDItemDescription", false),
    ("Comments", "kMDItemComments", false),
    ("Authors", "kMDItemAuthors", true),
    ("Organizations", "kMDItemOrganizations", true),
    ("Languages", "kMDItemLanguages", true),
    ("Keywords", "kMDItemKeywords", true),
    ("Projects", "kMDItemProjects", true),
];

/// The key in a document's `UserInfo` that names the brand it was made in
/// (the owner's decision, 3 December 2026).
pub const BRAND_KEY: &str = "Brand";

/// A whole document.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// The schema version: `GraphDocumentVersion`.
    pub version: i64,
    /// The canvases, in tab order.
    pub canvases: Vec<Arc<Canvas>>,
    /// The application that wrote the file: a bundle identifier and a build
    /// number.
    pub application: Vec<String>,
    pub creator: Option<String>,
    pub modifier: Option<String>,
    /// When the document was created, as `yyyy-MM-dd HH:mm:ss Z`.
    pub created: Option<String>,
    /// When the document was last saved, in the same form.
    pub modified: Option<String>,
    /// The names of the image files the document holds, such as `image3.png`.
    pub images: Vec<String>,
    /// Image files added since the document was read, by name, with their
    /// bytes: they are carried here until the document is written, when
    /// they join the files beside its property list. Not part of the
    /// property list itself.
    pub added_images: BTreeMap<String, Arc<Vec<u8>>>,
    /// `UserInfo`: what is said of the document beside its drawing, as a
    /// dictionary (OmniGraffle keeps Spotlight's description and subject
    /// there). Diagrand keeps the brand a document was made in there, under
    /// [`BRAND_KEY`]. Kept whole, whatever else it holds.
    pub user_info: Option<Dictionary>,
    layout: Layout,
    source: Source,
}

/// Where a document keeps its canvases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Layout {
    /// In a list, `Sheets`: every document since OmniGraffle 6.
    #[default]
    Sheets,
    /// Schema versions 4 and 6, from OmniGraffle 5 and earlier, have one
    /// canvas whose keys sit in the root beside the document's own. Such a
    /// document is written back the same way while it still has one canvas.
    Root,
}

/// A document, and what was tolerated while reading it.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub document: Document,
    pub issues: Vec<Issue>,
}

/// Why a property list could not be read as a document.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelError {
    /// The property list is not an OmniGraffle document at all.
    NotADocument(&'static str),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotADocument(why) => write!(f, "not an OmniGraffle document: {why}"),
        }
    }
}

impl std::error::Error for ModelError {}

impl Document {
    /// An empty document with one canvas.
    pub fn new() -> Self {
        Self {
            version: CURRENT_VERSION,
            canvases: vec![Arc::new(Canvas::new(1, "Canvas 1"))],
            ..Self::parse_shallow(&Dictionary::new(), Source::New)
        }
    }

    /// Adds an image file to the document, `extension` saying what kind
    /// (`png`, `jpg`, `tiff`, `pdf`), and returns the number a shape names
    /// it by: one more than any image the document has, its file being
    /// `image` and that number, as OmniGraffle names them. The same bytes
    /// added again are given the number they have.
    pub fn add_image(&mut self, extension: &str, bytes: Arc<Vec<u8>>) -> i64 {
        let number = |name: &str| -> Option<i64> {
            let stem = name.rsplit('/').next()?.split('.').next()?;
            stem.strip_prefix("image")?.parse().ok()
        };
        if let Some((name, _)) = self.added_images.iter().find(|(_, held)| **held == bytes)
            && let Some(id) = number(name)
        {
            return id;
        }
        let next = self
            .images
            .iter()
            .filter_map(|name| number(name))
            .max()
            .unwrap_or(0)
            + 1;
        let name = format!("image{next}.{extension}");
        self.images.push(name.clone());
        self.added_images.insert(name, bytes);
        next
    }

    /// Reads a document from the root of its property list.
    pub fn from_plist(root: &Value) -> Result<Loaded, ModelError> {
        let dict = root
            .as_dictionary()
            .ok_or(ModelError::NotADocument("the root is not a dictionary"))?;
        let version = raw::integer(dict, "GraphDocumentVersion")
            .ok_or(ModelError::NotADocument("it has no GraphDocumentVersion"))?;

        let mut issues = Vec::new();
        if version > CURRENT_VERSION {
            issues.push(Issue::document(
                IssueKind::NewerVersion,
                format!(
                    "written by schema version {version}; Diagrand knows up to \
                     {CURRENT_VERSION}, and keeps what it does not understand"
                ),
            ));
        }

        if !dict.contains_key("Sheets") && dict.contains_key("GraphicsList") {
            // The old layout: one canvas, its keys in the root. The root is
            // dealt out between the canvas and the document, and writing
            // puts the two hands back together.
            let (mut of_canvas, mut of_document) = (Dictionary::new(), Dictionary::new());
            for (key, value) in dict {
                if Canvas::KEYS.contains(&key.as_str()) {
                    of_canvas.insert(key.clone(), value.clone());
                } else {
                    of_document.insert(key.clone(), value.clone());
                }
            }
            let source = Source::read(&of_document, |_, _| false);
            let mut document = Self::parse_shallow(&of_document, source);
            document.layout = Layout::Root;
            document
                .canvases
                .push(Arc::new(Canvas::read(&of_canvas, &mut issues)));
            for issue in &mut issues {
                if issue.kind != IssueKind::NewerVersion {
                    issue.canvas = Some(1);
                }
            }
            issues.extend(document.integrity());
            return Ok(Loaded { document, issues });
        }

        let source = Source::read(dict, |key, value| {
            key == "Sheets" && raw::as_dictionaries(value).is_some()
        });
        let mut document = Self::parse_shallow(dict, source);
        if let Some(sheets) = raw::dictionaries(dict, "Sheets") {
            for (index, sheet) in sheets.into_iter().enumerate() {
                let first = issues.len();
                document
                    .canvases
                    .push(Arc::new(Canvas::read(sheet, &mut issues)));
                for issue in &mut issues[first..] {
                    issue.canvas = Some(index + 1);
                }
            }
        } else if dict.contains_key("Sheets") {
            issues.push(Issue::document(
                IssueKind::MalformedList,
                "`Sheets` is not a list of canvases; it is kept but not read".into(),
            ));
        }
        issues.extend(document.integrity());
        Ok(Loaded { document, issues })
    }

    /// Reads the document's own fields, leaving it with no canvases.
    fn parse_shallow(dict: &Dictionary, source: Source) -> Self {
        let strings = |key| {
            raw::list(dict, key, |value| value.as_string().map(str::to_owned)).unwrap_or_default()
        };
        Self {
            version: raw::integer(dict, "GraphDocumentVersion").unwrap_or(CURRENT_VERSION),
            canvases: Vec::new(),
            application: strings("ApplicationVersion"),
            creator: raw::string(dict, "Creator"),
            modifier: raw::string(dict, "Modifier"),
            created: raw::string(dict, "CreationDate"),
            modified: raw::string(dict, "ModificationDate"),
            images: strings("ImageList"),
            added_images: BTreeMap::new(),
            user_info: raw::dictionary(dict, "UserInfo").cloned(),
            layout: Layout::Sheets,
            source,
        }
    }

    fn canonical(&self) -> Dictionary {
        let strings = |values: &[String]| {
            Value::Array(values.iter().map(|value| value.as_str().into()).collect())
        };
        let mut fields = Fields::default();
        fields.integer("GraphDocumentVersion", self.version);
        if !self.application.is_empty() {
            fields.value("ApplicationVersion", strings(&self.application));
        }
        fields.optional_string("Creator", self.creator.as_deref());
        fields.optional_string("Modifier", self.modifier.as_deref());
        fields.optional_string("CreationDate", self.created.as_deref());
        fields.optional_string("ModificationDate", self.modified.as_deref());
        if !self.images.is_empty() {
            fields.value("ImageList", strings(&self.images));
        }
        if let Some(user_info) = &self.user_info {
            fields.value("UserInfo", Value::Dictionary(user_info.clone()));
        }
        fields.finish()
    }

    /// The name of the brand the document was made in, as its `UserInfo`
    /// says, if it says.
    pub fn brand(&self) -> Option<&str> {
        self.user_info.as_ref()?.get(BRAND_KEY)?.as_string()
    }

    /// Says in the document's `UserInfo` which brand it was made in, or
    /// says nothing of one, keeping whatever else is there. A `UserInfo`
    /// left with nothing in it is taken away.
    pub fn set_brand(&mut self, brand: Option<&str>) {
        let mut info = self.user_info.take().unwrap_or_default();
        match brand {
            Some(name) => {
                info.insert(BRAND_KEY.to_owned(), Value::String(name.to_owned()));
            }
            None => {
                info.remove(BRAND_KEY);
            }
        }
        self.user_info = (!info.is_empty()).then_some(info);
    }

    /// What the document's `UserInfo` says under a key, as words: a text
    /// as it is, a list of texts joined by commas. `None` if it says
    /// nothing there, or nothing that is words.
    pub fn data(&self, key: &str) -> Option<String> {
        match self.user_info.as_ref()?.get(key)? {
            Value::String(text) => Some(text.clone()),
            Value::Array(items) => {
                let words: Vec<&str> = items.iter().filter_map(Value::as_string).collect();
                Some(words.join(", "))
            }
            _ => None,
        }
    }

    /// Says something of the document in its `UserInfo` under a key, or
    /// with nothing (empty words) takes the key away; `list` writes it as a
    /// list, its words parted at commas, as OmniGraffle keeps its authors
    /// and keywords. Whatever else is there is kept.
    pub fn set_data(&mut self, key: &str, words: &str, list: bool) {
        let mut info = self.user_info.take().unwrap_or_default();
        let words = words.trim();
        if words.is_empty() {
            info.remove(key);
        } else if list {
            let items: Vec<Value> = words
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(|item| Value::String(item.to_owned()))
                .collect();
            info.insert(key.to_owned(), Value::Array(items));
        } else {
            info.insert(key.to_owned(), Value::String(words.to_owned()));
        }
        self.user_info = (!info.is_empty()).then_some(info);
    }

    /// The ICC color profiles the document carries, each with the name a
    /// color uses for it in its `space`. They are not part of the model:
    /// they are written back as they were read.
    pub fn color_profiles(&self) -> Vec<(&str, &[u8])> {
        let Source::Read { rest, .. } = &self.source else {
            return Vec::new();
        };
        rest.get("ColorProfiles")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|profile| {
                let profile = profile.as_dictionary()?;
                Some((
                    profile.get("space")?.as_string()?,
                    profile.get("data")?.as_data()?,
                ))
            })
            .collect()
    }

    /// Writes the document as the root of a property list.
    ///
    /// Everything that has not been changed since the document was read is
    /// written exactly as it was read. Dictionary keys come out sorted.
    pub fn to_plist(&self) -> Value {
        let mut written: Written = raw::merge(
            &self.source,
            |dict| Self::parse_shallow(dict, Source::New).canonical(),
            self.canonical(),
        );
        match (self.layout, self.canvases.as_slice()) {
            (Layout::Root, [canvas]) => written.dict.extend(canvas.write().dict),
            // The old layout has room for one canvas only.
            _ => {
                let canvases = self.canvases.iter().map(|canvas| canvas.write());
                written.children(&self.source, "Sheets", canvases);
            }
        }

        let mut root = Value::Dictionary(written.dict);
        raw::sort_keys(&mut root);
        root
    }

    /// The document as Diagrand would write it from nothing: every key it
    /// understands in canonical form, and every key it does not, gone.
    ///
    /// Saving never does this. It exists to measure how closely the canonical
    /// form matches what OmniGraffle writes, which is what a document created
    /// by Diagrand will look like.
    pub fn canonical_form(&self) -> Self {
        let mut document = self.clone();
        document.source = Source::New;
        document.layout = Layout::Sheets;
        for canvas in &mut document.canvases {
            Arc::make_mut(canvas).forget_source();
        }
        document
    }

    /// Checks the references inside the document: that IDs are unique on each
    /// canvas, and that every connection, label and image leads somewhere.
    pub fn integrity(&self) -> Vec<Issue> {
        let image_numbers: HashSet<i64> = self
            .images
            .iter()
            .filter_map(|name| {
                let digits = name.strip_prefix("image")?.split('.').next()?;
                digits.parse().ok()
            })
            .collect();

        let mut issues = Vec::new();
        for (index, canvas) in self.canvases.iter().enumerate() {
            let mut report = |kind, graphic, message| {
                issues.push(Issue {
                    kind,
                    canvas: Some(index + 1),
                    graphic: Some(graphic),
                    message,
                });
            };

            // Which IDs exist, and which of them are lines.
            let mut lines: HashMap<i64, bool> = HashMap::new();
            canvas.walk(|graphic, _| {
                let is_line = matches!(graphic.kind, GraphicKind::Line(_));
                if lines.insert(graphic.id, is_line).is_some() {
                    report(
                        IssueKind::DuplicateId,
                        graphic.id,
                        "another graphic on this canvas has the same ID".into(),
                    );
                }
            });

            canvas.walk(|graphic, _| match &graphic.kind {
                GraphicKind::Line(line) => {
                    for (end, connection) in [("tail", &line.tail), ("head", &line.head)] {
                        let Some(connection) = connection else {
                            continue;
                        };
                        if !lines.contains_key(&connection.target) {
                            report(
                                IssueKind::DanglingReference,
                                graphic.id,
                                format!(
                                    "its {end} is attached to #{}, which does not exist",
                                    connection.target
                                ),
                            );
                        }
                    }
                }
                GraphicKind::Shape(shape) => {
                    if let Some(label) = &shape.label_of {
                        match lines.get(&label.line) {
                            Some(true) => {}
                            Some(false) => report(
                                IssueKind::DanglingReference,
                                graphic.id,
                                format!("it labels #{}, which is not a line", label.line),
                            ),
                            None => report(
                                IssueKind::DanglingReference,
                                graphic.id,
                                format!("it labels #{}, which does not exist", label.line),
                            ),
                        }
                    }
                    if let Some(image) = shape.image
                        && !image_numbers.contains(&image)
                    {
                        report(
                            IssueKind::MissingImage,
                            graphic.id,
                            format!("it shows image {image}, which the document does not list"),
                        );
                    }
                }
                _ => {}
            });
        }
        issues
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    /// An image added is numbered after those the document has, its file
    /// named as OmniGraffle names one, and listed; the same bytes again are
    /// the same image.
    #[test]
    fn an_image_added_is_numbered_after_those_there_are() {
        let mut document = super::Document::new();
        document.images = vec!["image3.png".to_owned(), "image1.jpg".to_owned()];
        let photo = std::sync::Arc::new(vec![1, 2, 3]);
        assert_eq!(document.add_image("jpg", photo.clone()), 4);
        assert_eq!(
            document.images.last().map(String::as_str),
            Some("image4.jpg")
        );
        assert!(document.added_images.contains_key("image4.jpg"));
        assert_eq!(document.add_image("jpg", photo), 4, "the same bytes again");
        assert_eq!(document.add_image("png", std::sync::Arc::new(vec![9])), 5);
        assert_eq!(
            super::Document::new().add_image("png", std::sync::Arc::new(vec![0])),
            1
        );
    }

    use super::*;

    fn dict(entries: &[(&str, Value)]) -> Dictionary {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    fn shape(id: i64) -> Dictionary {
        dict(&[
            ("Class", "ShapedGraphic".into()),
            ("ID", id.into()),
            ("Bounds", "{{0, 0}, {10, 10}}".into()),
        ])
    }

    fn line(id: i64, tail: i64, head: i64) -> Dictionary {
        dict(&[
            ("Class", "LineGraphic".into()),
            ("ID", id.into()),
            (
                "Points",
                Value::Array(vec!["{0, 0}".into(), "{9, 9}".into()]),
            ),
            ("Tail", Value::Dictionary(dict(&[("ID", tail.into())]))),
            ("Head", Value::Dictionary(dict(&[("ID", head.into())]))),
        ])
    }

    fn document(graphics: Vec<Dictionary>) -> Value {
        let sheet = dict(&[
            ("SheetTitle", "Canvas 1".into()),
            ("UniqueID", 1.into()),
            (
                "GraphicsList",
                Value::Array(graphics.into_iter().map(Value::Dictionary).collect()),
            ),
        ]);
        Value::Dictionary(dict(&[
            ("GraphDocumentVersion", 16.into()),
            (
                "ApplicationVersion",
                Value::Array(vec!["com.omnigroup.OmniGraffle7".into(), "205.58.4".into()]),
            ),
            ("Creator", "Someone".into()),
            ("ReadOnly", "NO".into()),
            ("ImageList", Value::Array(vec!["image3.png".into()])),
            (
                "WindowInfo",
                Value::Dictionary(dict(&[("Zoom", "1".into())])),
            ),
            ("Sheets", Value::Array(vec![Value::Dictionary(sheet)])),
        ]))
    }

    #[test]
    fn the_brand_is_kept_in_the_user_info_beside_what_else_is_there() {
        let mut root = Dictionary::new();
        root.insert("GraphDocumentVersion".into(), 16.into());
        let mut info = Dictionary::new();
        info.insert("kMDItemSubject".into(), "Flows".into());
        root.insert("UserInfo".into(), Value::Dictionary(info));
        let read = Document::from_plist(&Value::Dictionary(root.clone()))
            .unwrap()
            .document;
        assert_eq!(read.brand(), None);
        // Untouched, written back as it was.
        assert_eq!(
            read.to_plist().as_dictionary().unwrap()["UserInfo"],
            root["UserInfo"]
        );
        let mut branded = read.clone();
        branded.set_brand(Some("Dark"));
        let written = branded.to_plist();
        let info = written.as_dictionary().unwrap()["UserInfo"]
            .as_dictionary()
            .unwrap();
        assert_eq!(info["Brand"].as_string(), Some("Dark"));
        assert_eq!(info["kMDItemSubject"].as_string(), Some("Flows"));
        let again = Document::from_plist(&written).unwrap().document;
        assert_eq!(again.brand(), Some("Dark"));
        // Said of no brand, the rest stays; with nothing left, it goes.
        branded.set_brand(None);
        assert_eq!(branded.user_info, read.user_info);
        let mut bare = Document::new();
        bare.set_brand(Some("Light"));
        bare.set_brand(None);
        assert!(
            !bare
                .to_plist()
                .as_dictionary()
                .unwrap()
                .contains_key("UserInfo")
        );
    }

    #[test]
    fn reads_a_document() {
        let loaded =
            Document::from_plist(&document(vec![shape(2), shape(3), line(4, 2, 3)])).unwrap();
        assert!(loaded.issues.is_empty(), "{:?}", loaded.issues);

        let document = loaded.document;
        assert_eq!(document.version, 16);
        assert_eq!(document.application[1], "205.58.4");
        assert_eq!(document.creator.as_deref(), Some("Someone"));
        assert_eq!(document.images, ["image3.png"]);
        assert_eq!(document.canvases.len(), 1);
        assert_eq!(document.canvases[0].graphics().count(), 3);
    }

    #[test]
    fn an_unchanged_document_is_written_as_read() {
        let original = document(vec![shape(2), shape(3), line(4, 2, 3)]);
        let loaded = Document::from_plist(&original).unwrap();
        assert_eq!(loaded.document.to_plist(), original);
    }

    #[test]
    fn lists_the_color_profiles_a_document_carries() {
        let original = document(vec![shape(2)]);
        let none = Document::from_plist(&original).unwrap().document;
        assert!(none.color_profiles().is_empty());
        assert!(Document::new().color_profiles().is_empty());

        let mut root = original.as_dictionary().unwrap().clone();
        let profile = |name: &str, data: &[u8]| {
            Value::Dictionary(dict(&[
                ("space", name.into()),
                ("data", Value::Data(data.to_vec())),
            ]))
        };
        root.insert(
            "ColorProfiles".into(),
            Value::Array(vec![
                profile("abc", &[1, 2, 3]),
                // Entries that are not profiles are passed over.
                Value::Dictionary(dict(&[("space", "nameless".into())])),
                "nonsense".into(),
                profile("def", &[4]),
            ]),
        );
        let root = Value::Dictionary(root);
        let document = Document::from_plist(&root).unwrap().document;
        assert_eq!(
            document.color_profiles(),
            [("abc", &[1, 2, 3][..]), ("def", &[4][..])]
        );
        assert_eq!(document.to_plist(), root);
    }

    #[test]
    fn keys_are_written_sorted() {
        let original = document(vec![shape(2)]);
        let written = Document::from_plist(&original).unwrap().document.to_plist();
        let keys: Vec<&String> = written.as_dictionary().unwrap().keys().collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
    }

    #[test]
    fn an_edit_reaches_the_file() {
        let original = document(vec![shape(2)]);
        let mut document = Document::from_plist(&original).unwrap().document;
        document.modifier = Some("diagrand".into());
        Arc::make_mut(&mut document.canvases[0]).name = "Overview".into();

        let written = document.to_plist();
        let root = written.as_dictionary().unwrap();
        assert_eq!(root["Modifier"].as_string(), Some("diagrand"));
        assert_eq!(
            root["WindowInfo"],
            original.as_dictionary().unwrap()["WindowInfo"]
        );
        let sheet = root["Sheets"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap();
        assert_eq!(sheet["SheetTitle"].as_string(), Some("Overview"));
        assert_eq!(sheet["UniqueID"], 1.into());
    }

    #[test]
    fn a_new_document_can_be_read_back() {
        let written = Document::new().to_plist();
        let root = written.as_dictionary().unwrap();
        assert_eq!(root["GraphDocumentVersion"], 16.into());

        let loaded = Document::from_plist(&written).unwrap();
        assert!(loaded.issues.is_empty());
        assert_eq!(loaded.document.canvases[0].name, "Canvas 1");
        assert_eq!(loaded.document.canvases[0].layers[0].name, "Layer 1");
        assert_eq!(loaded.document.to_plist(), written);
    }

    #[test]
    fn rejects_what_is_not_a_document() {
        for (value, expected) in [
            (Value::Array(Vec::new()), "the root is not a dictionary"),
            (
                Value::Dictionary(dict(&[("Sheets", Value::Array(Vec::new()))])),
                "it has no GraphDocumentVersion",
            ),
        ] {
            assert_eq!(
                Document::from_plist(&value).unwrap_err(),
                ModelError::NotADocument(expected)
            );
        }
    }

    #[test]
    fn the_old_single_canvas_layout_is_read() {
        let old = Value::Dictionary(dict(&[
            ("GraphDocumentVersion", 4.into()),
            ("SheetTitle", "Only".into()),
            ("CanvasColor", Value::Dictionary(dict(&[("w", "1".into())]))),
            ("Creator", "someone".into()),
            ("GraphicsList", Value::Array(Vec::new())),
        ]));
        let loaded = Document::from_plist(&old).unwrap();
        assert!(loaded.issues.is_empty(), "{:?}", loaded.issues);
        let document = loaded.document;
        assert_eq!(document.version, 4);
        assert_eq!(document.creator.as_deref(), Some("someone"));
        assert_eq!(document.canvases.len(), 1);
        assert_eq!(document.canvases[0].name, "Only");
        // Written back, the canvas is still in the root and nothing is lost.
        assert_eq!(document.to_plist(), old);
        // Read again, it is the same document.
        assert_eq!(
            Document::from_plist(&document.to_plist()).unwrap().document,
            document
        );
    }

    #[test]
    fn a_newer_version_is_read_with_a_warning() {
        let mut newer = document(vec![shape(2)]);
        let root = newer.as_dictionary_mut().unwrap();
        root.insert("GraphDocumentVersion".into(), 17.into());
        root.insert("FutureKey".into(), "kept".into());

        let loaded = Document::from_plist(&newer).unwrap();
        assert_eq!(loaded.issues.len(), 1);
        assert_eq!(loaded.issues[0].kind, IssueKind::NewerVersion);
        assert_eq!(loaded.document.to_plist(), newer);
    }

    #[test]
    fn broken_references_are_reported() {
        let mut label = shape(5);
        label.insert("Line".into(), Value::Dictionary(dict(&[("ID", 2.into())])));
        let mut picture = shape(6);
        picture.insert("ImageID".into(), 9.into());
        let mut listed = shape(7);
        listed.insert("ImageID".into(), 3.into());

        let loaded = Document::from_plist(&document(vec![
            shape(2),
            shape(2),
            line(4, 2, 99),
            label,
            picture,
            listed,
        ]))
        .unwrap();
        let found: Vec<(IssueKind, Option<i64>)> = loaded
            .issues
            .iter()
            .map(|issue| (issue.kind, issue.graphic))
            .collect();
        assert_eq!(
            found,
            [
                (IssueKind::DuplicateId, Some(2)),
                (IssueKind::MissingImage, Some(6)),
                (IssueKind::DanglingReference, Some(5)),
                (IssueKind::DanglingReference, Some(4)),
            ]
        );
        assert!(loaded.issues.iter().all(|issue| issue.canvas == Some(1)));
        assert!(
            loaded.issues[3].to_string().contains("#99"),
            "{}",
            loaded.issues[3]
        );
    }
}
