//! Opening and saving OmniGraffle documents.
//!
//! A `.graffle`, `.gstencil` or `.gtemplate` document is one property list,
//! `data.plist`, packed in one of three ways:
//!
//! - **zipped**: a zip archive holding `data.plist` alongside resources such
//!   as `preview.jpeg` and placed images;
//! - **package**: a directory holding the same files;
//! - **flat**: the plist on its own, with no container.
//!
//! In each of them the plist may be binary or XML, and may be compressed with
//! gzip. All of this is detected on reading and recorded in [`Form`], so that
//! a document can be saved the way it was found.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::plist_io::{self, Value};

/// Name of the entry or file that holds the document plist.
const DATA_ENTRY: &str = "data.plist";

/// Most bytes a document may expand to, counting every entry and any gzip
/// layer. A small file can declare contents of any size, so reading stops here
/// rather than exhausting memory.
const MAX_UNCOMPRESSED_SIZE: u64 = 1 << 30;

/// How far below a package directory resources are looked for.
const MAX_PACKAGE_DEPTH: usize = 8;

/// How a document is packed on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Container {
    /// A zip archive. What OmniGraffle writes by default.
    Zip,
    /// A directory of files.
    Package,
    /// The plist alone.
    Flat,
}

/// How the document plist is encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Encoding {
    Binary,
    Xml,
}

/// The on-disk form of a document: container, plist encoding and compression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Form {
    pub container: Container,
    pub encoding: Encoding,
    /// Whether the plist itself is gzip-compressed.
    pub gzip: bool,
}

impl Form {
    /// A zip archive around a binary plist: what the current OmniGraffle
    /// writes, and Diagrand's default.
    pub const ZIPPED: Form = Form {
        container: Container::Zip,
        encoding: Encoding::Binary,
        gzip: false,
    };

    /// A bare XML plist, readable in a text editor.
    pub const FLAT_XML: Form = Form {
        container: Container::Flat,
        encoding: Encoding::Xml,
        gzip: false,
    };
}

impl Default for Form {
    fn default() -> Self {
        Self::ZIPPED
    }
}

impl fmt::Display for Form {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.container {
            Container::Zip => "zipped",
            Container::Package => "package",
            Container::Flat => "flat",
        })?;
        f.write_str(match self.encoding {
            Encoding::Binary => ", binary plist",
            Encoding::Xml => ", XML plist",
        })?;
        if self.gzip {
            f.write_str(", gzip")?;
        }
        Ok(())
    }
}

/// The contents of a document.
#[derive(Debug, Clone, PartialEq)]
pub struct GraffleFile {
    /// The document itself: the root of `data.plist`.
    pub data: Value,
    /// Every other file in the container, keyed by its name, such as
    /// `preview.jpeg`. Files in subdirectories of a package have `/` in their
    /// names. Empty for a flat document.
    pub resources: BTreeMap<String, Vec<u8>>,
    /// The form the document was read from, and the form it is saved in.
    pub form: Form,
}

/// Why a document could not be opened or saved.
#[derive(Debug)]
pub enum GraffleError {
    /// The file could not be read or written.
    Io(io::Error),
    /// The zip container is damaged or uses an unsupported feature, or the
    /// document cannot be stored in one (two entries named `data.plist`, say).
    Zip(ZipError),
    /// The gzip layer around the plist is damaged.
    Gzip(io::Error),
    /// The document plist is malformed or could not be encoded.
    Plist(plist_io::Error),
    /// The container has no `data.plist`.
    MissingData,
    /// The document expands to more than the size limit, in bytes.
    TooLarge { limit: u64 },
    /// A flat document cannot hold resources; `name` is one that would be lost.
    ResourcesNeedContainer { name: String },
    /// A resource's name would put it outside its package, or over its
    /// document, or names no file: empty, absolute, with a part that is
    /// empty, `.` or `..`.
    BadResourceName { name: String },
    /// Something Diagrand does not do yet.
    Unsupported(&'static str),
}

impl fmt::Display for GraffleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "could not access the document: {error}"),
            Self::Zip(error) => write!(f, "invalid zip container: {error}"),
            Self::Gzip(error) => write!(f, "invalid gzip data: {error}"),
            Self::Plist(error) => write!(f, "invalid document plist: {error}"),
            Self::MissingData => write!(f, "the document has no {DATA_ENTRY}"),
            Self::TooLarge { limit } => {
                write!(f, "the document expands to more than {limit} bytes")
            }
            Self::ResourcesNeedContainer { name } => write!(
                f,
                "a flat document cannot hold {name:?}; save it zipped instead"
            ),
            Self::BadResourceName { name } => {
                write!(f, "a package cannot hold a file named {name:?}")
            }
            Self::Unsupported(what) => write!(f, "{what} is not supported yet"),
        }
    }
}

impl std::error::Error for GraffleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) | Self::Gzip(error) => Some(error),
            Self::Zip(error) => Some(error),
            Self::Plist(error) => Some(error),
            Self::MissingData
            | Self::TooLarge { .. }
            | Self::ResourcesNeedContainer { .. }
            | Self::BadResourceName { .. }
            | Self::Unsupported(_) => None,
        }
    }
}

impl From<io::Error> for GraffleError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<ZipError> for GraffleError {
    fn from(error: ZipError) -> Self {
        match error {
            ZipError::Io(error) => Self::Io(error),
            error => Self::Zip(error),
        }
    }
}

impl From<plist_io::Error> for GraffleError {
    fn from(error: plist_io::Error) -> Self {
        Self::Plist(error)
    }
}

/// Opens a document from a file, or from a directory if it is a package.
pub fn read_graffle_file(path: impl AsRef<Path>) -> Result<GraffleFile, GraffleError> {
    let path = path.as_ref();
    let mut budget = Budget::new(MAX_UNCOMPRESSED_SIZE);
    if fs::metadata(path)?.is_dir() {
        read_package(path, &mut budget)
    } else {
        read_stream(File::open(path)?, &mut budget)
    }
}

/// Opens a zipped or flat document held in memory.
pub fn read_graffle_bytes(bytes: &[u8]) -> Result<GraffleFile, GraffleError> {
    read_stream(Cursor::new(bytes), &mut Budget::new(MAX_UNCOMPRESSED_SIZE))
}

/// The bytes a document may still expand to. Every read goes through it, and
/// it counts the bytes that actually arrive, never a size a header declares.
struct Budget {
    limit: u64,
    remaining: u64,
}

impl Budget {
    fn new(limit: u64) -> Self {
        Self {
            limit,
            remaining: limit,
        }
    }

    fn too_large(&self) -> GraffleError {
        GraffleError::TooLarge { limit: self.limit }
    }

    /// Reads a stream to its end, failing once it passes what is left.
    fn read<R: Read>(&mut self, reader: R) -> Result<Vec<u8>, GraffleError> {
        let mut contents = Vec::new();
        reader
            .take(self.remaining.saturating_add(1))
            .read_to_end(&mut contents)?;
        let size = contents.len() as u64;
        if size > self.remaining {
            return Err(self.too_large());
        }
        self.remaining -= size;
        Ok(contents)
    }
}

fn read_stream<R: Read + Seek>(
    mut reader: R,
    budget: &mut Budget,
) -> Result<GraffleFile, GraffleError> {
    if is_zip(&mut reader)? {
        read_zipped(reader, budget)
    } else {
        let (data, encoding, gzip) = decode_plist(budget.read(reader)?, budget)?;
        Ok(GraffleFile {
            data,
            resources: BTreeMap::new(),
            form: Form {
                container: Container::Flat,
                encoding,
                gzip,
            },
        })
    }
}

/// Reports whether the stream starts with a zip signature, leaving it rewound.
/// No plist encoding, compressed or not, can begin with these two bytes.
fn is_zip<R: Read + Seek>(reader: &mut R) -> io::Result<bool> {
    let mut signature = Vec::with_capacity(2);
    reader.by_ref().take(2).read_to_end(&mut signature)?;
    reader.seek(SeekFrom::Start(0))?;
    Ok(signature == b"PK")
}

/// Parses the bytes of `data.plist`, removing a gzip layer if there is one.
fn decode_plist(
    bytes: Vec<u8>,
    budget: &mut Budget,
) -> Result<(Value, Encoding, bool), GraffleError> {
    let gzip = bytes.starts_with(&[0x1f, 0x8b]);
    let bytes = if gzip {
        match budget.read(MultiGzDecoder::new(bytes.as_slice())) {
            Err(GraffleError::Io(error)) => return Err(GraffleError::Gzip(error)),
            other => other?,
        }
    } else {
        bytes
    };
    let encoding = if bytes.starts_with(b"bplist") {
        Encoding::Binary
    } else {
        Encoding::Xml
    };
    Ok((plist_io::read_plist_bytes(&bytes)?, encoding, gzip))
}

fn read_zipped<R: Read + Seek>(
    reader: R,
    budget: &mut Budget,
) -> Result<GraffleFile, GraffleError> {
    let mut archive = ZipArchive::new(reader)?;
    let mut data = None;
    let mut resources = BTreeMap::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        if entry.is_dir() {
            continue;
        }
        // The name is only ever a key: nothing is written to a path made from it.
        let name = entry.name()?.into_owned();
        let contents = budget.read(&mut entry)?;
        if name == DATA_ENTRY {
            data = Some(decode_plist(contents, budget)?);
        } else {
            resources.insert(name, contents);
        }
    }

    let (data, encoding, gzip) = data.ok_or(GraffleError::MissingData)?;
    Ok(GraffleFile {
        data,
        resources,
        form: Form {
            container: Container::Zip,
            encoding,
            gzip,
        },
    })
}

/// Reads a package: a directory holding `data.plist` and its resources.
///
/// Symbolic links inside the package are not followed, so a package cannot
/// pull in files from elsewhere on the disk.
fn read_package(directory: &Path, budget: &mut Budget) -> Result<GraffleFile, GraffleError> {
    let data_path = directory.join(DATA_ENTRY);
    match fs::symlink_metadata(&data_path) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Err(GraffleError::MissingData),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(GraffleError::MissingData);
        }
        Err(error) => return Err(error.into()),
    }
    let (data, encoding, gzip) = decode_plist(budget.read(File::open(&data_path)?)?, budget)?;

    let mut resources = BTreeMap::new();
    let mut pending: Vec<(PathBuf, String, usize)> = vec![(directory.to_owned(), String::new(), 0)];
    while let Some((path, prefix, depth)) = pending.pop() {
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            // `file_type` describes the entry itself; it does not follow links.
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if depth < MAX_PACKAGE_DEPTH {
                    pending.push((entry.path(), format!("{name}/"), depth + 1));
                }
            } else if kind.is_file() && name != DATA_ENTRY {
                resources.insert(name, budget.read(File::open(entry.path())?)?);
            }
        }
    }

    Ok(GraffleFile {
        data,
        resources,
        form: Form {
            container: Container::Package,
            encoding,
            gzip,
        },
    })
}

/// Saves a document to a file in the form it records, replacing any existing
/// file.
///
/// The document is written to a temporary file beside the destination and
/// moved into place, so a save that fails leaves an existing file as it was.
/// A package is written the same way, as a whole new directory
/// ([`write_package`]).
pub fn write_graffle_file(file: &GraffleFile, path: impl AsRef<Path>) -> Result<(), GraffleError> {
    let path = path.as_ref();
    if file.form.container == Container::Package {
        return write_package(file, path);
    }
    let bytes = write_graffle_bytes(file)?;
    let temporary = beside(path, "tmp")?;

    let written = (|| {
        let mut output = File::create(&temporary)?;
        output.write_all(&bytes)?;
        output.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(written?)
}

/// A name beside `path` for a file of this process's own, ending in
/// `.{pid}.{ending}`.
fn beside(path: &Path, ending: &str) -> io::Result<PathBuf> {
    let mut name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the path names no file"))?
        .to_owned();
    name.push(format!(".{}.{ending}", std::process::id()));
    Ok(path.with_file_name(name))
}

/// Writes a package: `data.plist` and every resource, each under its own
/// name, those with `/` in their names in directories of the same names. The
/// resources are written as they were read, whether Diagrand understands
/// them or not.
///
/// The whole package is written to a new directory beside the destination
/// and only then put in its place: what was there is moved aside, the new
/// one moved in, and what was there removed. A save that fails before the
/// last step leaves what was there as it was. Between the two moves there
/// is a moment when nothing is at the destination; a program that dies just
/// then leaves the old package beside it, ending `.old`.
fn write_package(file: &GraffleFile, path: &Path) -> Result<(), GraffleError> {
    // Every name is checked before anything is written.
    for name in file.resources.keys() {
        let parts: Vec<&str> = name.split('/').collect();
        let bad = name == DATA_ENTRY
            || parts.iter().any(|part| {
                part.is_empty() || *part == "." || *part == ".." || part.contains('\\')
            });
        if bad {
            return Err(GraffleError::BadResourceName { name: name.clone() });
        }
    }
    let plist = encode_plist(&file.data, file.form)?;
    let temporary = beside(path, "tmp")?;
    let aside = beside(path, "old")?;

    let write = |into: &Path, name: &str, contents: &[u8]| -> io::Result<()> {
        let to = into.join(name);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output = File::create(&to)?;
        output.write_all(contents)?;
        output.sync_all()
    };
    let written = (|| {
        if fs::symlink_metadata(&temporary).is_ok() {
            fs::remove_dir_all(&temporary)?;
        }
        fs::create_dir(&temporary)?;
        write(&temporary, DATA_ENTRY, &plist)?;
        for (name, contents) in &file.resources {
            write(&temporary, name, contents)?;
        }
        Ok::<_, io::Error>(())
    })();
    if let Err(error) = written {
        let _ = fs::remove_dir_all(&temporary);
        return Err(error.into());
    }

    // Into place.
    let there = fs::symlink_metadata(path).ok();
    if there.is_some()
        && let Err(error) = fs::rename(path, &aside)
    {
        let _ = fs::remove_dir_all(&temporary);
        return Err(error.into());
    }
    if let Err(error) = fs::rename(&temporary, path) {
        if there.is_some() {
            let _ = fs::rename(&aside, path);
        }
        let _ = fs::remove_dir_all(&temporary);
        return Err(error.into());
    }
    match there {
        Some(was) if was.is_dir() => fs::remove_dir_all(&aside)?,
        Some(_) => fs::remove_file(&aside)?,
        None => {}
    }
    Ok(())
}

/// Encodes a document in memory, in the form it records.
///
/// A zipped document holds `data.plist` first, then the resources in name
/// order. A flat document is the plist alone, and cannot hold resources.
/// A package is a directory, and is not bytes: [`write_graffle_file`]
/// writes one.
pub fn write_graffle_bytes(file: &GraffleFile) -> Result<Vec<u8>, GraffleError> {
    let plist = encode_plist(&file.data, file.form)?;
    match file.form.container {
        Container::Flat => match file.resources.keys().next() {
            Some(name) => Err(GraffleError::ResourcesNeedContainer { name: name.clone() }),
            None => Ok(plist),
        },
        Container::Zip => write_zipped(&plist, &file.resources),
        Container::Package => Err(GraffleError::Unsupported(
            "a package in memory (a package is a directory)",
        )),
    }
}

fn encode_plist(data: &Value, form: Form) -> Result<Vec<u8>, GraffleError> {
    let plist = match form.encoding {
        Encoding::Binary => plist_io::write_plist_bytes(data)?,
        Encoding::Xml => plist_io::write_plist_xml_bytes(data)?,
    };
    if !form.gzip {
        return Ok(plist);
    }
    // The default header carries no file name and no timestamp, so the same
    // document always compresses to the same bytes.
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&plist)?;
    Ok(encoder.finish()?)
}

fn write_zipped(
    plist: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<u8>, GraffleError> {
    let entries = std::iter::once((DATA_ENTRY, plist)).chain(
        resources
            .iter()
            .map(|(name, contents)| (name.as_str(), contents.as_slice())),
    );

    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, contents) in entries {
        // Entries larger than 4 GiB need the zip64 format, which must be asked for up front.
        let options =
            SimpleFileOptions::default().large_file(contents.len() as u64 > u64::from(u32::MAX));
        archive.start_file(name, options)?;
        archive.write_all(contents)?;
    }
    Ok(archive.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;
    use crate::plist_io::Dictionary;
    use std::sync::atomic::{AtomicU32, Ordering};

    const ZIPPED: &str = "features/test.graffle";
    const FLAT: &str = "features/Concentric Circles.graffle";

    /// A directory under the system's temporary directory, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "diagrand-format-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The graphics on the first canvas of a document.
    fn graphics(file: &GraffleFile) -> &Vec<Value> {
        let root = file.data.as_dictionary().unwrap();
        let sheet = root["Sheets"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap();
        sheet["GraphicsList"].as_array().unwrap()
    }

    /// A small document that is not a real diagram, in a given form.
    fn tiny(form: Form) -> GraffleFile {
        let mut root = Dictionary::new();
        root.insert("GraphDocumentVersion".into(), 16.into());
        root.insert("Creator".into(), "Größe → 図形".into());
        GraffleFile {
            data: Value::Dictionary(root),
            resources: BTreeMap::new(),
            form,
        }
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn opens_a_zipped_document() {
        let file = read_graffle_file(corpus(ZIPPED)).unwrap();
        let root = file.data.as_dictionary().unwrap();

        assert_eq!(file.form, Form::ZIPPED);
        assert_eq!(root["FileType"].as_string(), Some("zipped"));
        assert_eq!(root["GraphDocumentVersion"].as_signed_integer(), Some(16));
        assert_eq!(root["compressOnDiskKey"].as_boolean(), Some(false));
        assert!(!graphics(&file).is_empty());

        // The color profile is the one data object in the document.
        let profile = root["ColorProfiles"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap();
        assert_eq!(profile["data"].as_data().unwrap().len(), 3144);

        let names: Vec<&String> = file.resources.keys().collect();
        assert_eq!(names, ["preview.jpeg"]);
        let preview = &file.resources["preview.jpeg"];
        assert_eq!(preview.len(), 87104);
        assert!(
            preview.starts_with(&[0xFF, 0xD8]),
            "preview should be a JPEG"
        );
    }

    #[test]
    fn opens_a_flat_document() {
        let file = read_graffle_file(corpus(FLAT)).unwrap();
        let root = file.data.as_dictionary().unwrap();

        assert_eq!(file.form, Form::FLAT_XML);
        assert_eq!(root["FileType"].as_string(), Some("flat"));
        assert!(file.resources.is_empty());

        let shapes: Vec<_> = graphics(&file)
            .iter()
            .map(|graphic| graphic.as_dictionary().unwrap()["Shape"].as_string())
            .collect();
        assert_eq!(shapes, [Some("Circle"), Some("Circle")]);
    }

    #[test]
    fn memory_and_file_agree() {
        for name in [ZIPPED, FLAT] {
            let bytes = fs::read(corpus(name)).unwrap();
            assert_eq!(
                read_graffle_bytes(&bytes).unwrap(),
                read_graffle_file(corpus(name)).unwrap(),
                "{name}"
            );
        }
    }

    #[test]
    fn document_plist_survives_rewriting() {
        let file = read_graffle_file(corpus(ZIPPED)).unwrap();
        let bytes = plist_io::write_plist_bytes(&file.data).unwrap();
        assert_eq!(plist_io::read_plist_bytes(&bytes).unwrap(), file.data);
    }

    #[test]
    fn round_trips_through_memory() {
        let file = read_graffle_file(corpus(ZIPPED)).unwrap();
        let bytes = write_graffle_bytes(&file).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
        assert_eq!(read_graffle_bytes(&bytes).unwrap(), file);
    }

    #[test]
    fn round_trips_through_a_file() {
        let scratch = Scratch::new();
        let path = scratch.path("copy.graffle");
        let file = read_graffle_file(corpus(ZIPPED)).unwrap();
        write_graffle_file(&file, &path).unwrap();

        let on_disk = fs::read(&path).unwrap();
        assert_eq!(on_disk, write_graffle_bytes(&file).unwrap());
        assert_eq!(read_graffle_bytes(&on_disk).unwrap(), file);
    }

    #[test]
    fn every_writable_form_round_trips() {
        for container in [Container::Zip, Container::Flat] {
            for encoding in [Encoding::Binary, Encoding::Xml] {
                for gzip in [false, true] {
                    let file = tiny(Form {
                        container,
                        encoding,
                        gzip,
                    });
                    let bytes = write_graffle_bytes(&file).unwrap();
                    assert_eq!(read_graffle_bytes(&bytes).unwrap(), file, "{}", file.form);
                }
            }
        }
    }

    #[test]
    fn flat_forms_start_as_expected() {
        let xml = write_graffle_bytes(&tiny(Form::FLAT_XML)).unwrap();
        assert!(xml.starts_with(b"<?xml"));

        let binary = write_graffle_bytes(&tiny(Form {
            encoding: Encoding::Binary,
            ..Form::FLAT_XML
        }))
        .unwrap();
        assert!(binary.starts_with(b"bplist00"));

        let compressed = write_graffle_bytes(&tiny(Form {
            gzip: true,
            ..Form::FLAT_XML
        }))
        .unwrap();
        assert!(compressed.starts_with(&[0x1f, 0x8b]));
    }

    #[test]
    fn saving_is_deterministic() {
        for form in [
            Form::ZIPPED,
            Form {
                gzip: true,
                ..Form::FLAT_XML
            },
        ] {
            let file = tiny(form);
            assert_eq!(
                write_graffle_bytes(&file).unwrap(),
                write_graffle_bytes(&file).unwrap()
            );
        }
    }

    #[test]
    fn a_document_is_saved_in_the_form_it_was_read_in() {
        let file = read_graffle_file(corpus(FLAT)).unwrap();
        let bytes = write_graffle_bytes(&file).unwrap();
        assert!(bytes.starts_with(b"<?xml"));
        assert_eq!(read_graffle_bytes(&bytes).unwrap(), file);
    }

    #[test]
    fn writes_the_layout_omnigraffle_uses() {
        let mut file = read_graffle_file(corpus(ZIPPED)).unwrap();
        file.resources.insert("image1.png".into(), vec![0x89; 5000]);
        file.resources.insert("empty.dat".into(), Vec::new());
        let bytes = write_graffle_bytes(&file).unwrap();

        let mut archive = ZipArchive::new(Cursor::new(&bytes)).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|index| {
                archive
                    .by_index(index)
                    .unwrap()
                    .name()
                    .unwrap()
                    .into_owned()
            })
            .collect();
        assert_eq!(
            names,
            ["data.plist", "empty.dat", "image1.png", "preview.jpeg"]
        );

        let image = archive.by_name("image1.png").unwrap();
        assert_eq!(image.compression(), zip::CompressionMethod::Deflated);
        assert!(image.compressed_size() < image.size());

        assert_eq!(read_graffle_bytes(&bytes).unwrap(), file);
    }

    #[test]
    fn a_flat_document_can_be_saved_zipped() {
        let mut file = read_graffle_file(corpus(FLAT)).unwrap();
        file.form = Form::ZIPPED;
        let bytes = write_graffle_bytes(&file).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
        assert_eq!(read_graffle_bytes(&bytes).unwrap(), file);
    }

    #[test]
    fn a_flat_document_refuses_to_drop_resources() {
        let mut file = read_graffle_file(corpus(ZIPPED)).unwrap();
        file.form = Form::FLAT_XML;
        let error = write_graffle_bytes(&file).unwrap_err();
        assert!(
            matches!(&error, GraffleError::ResourcesNeedContainer { name } if name == "preview.jpeg"),
            "{error}"
        );
    }

    #[test]
    fn a_resource_cannot_shadow_the_document() {
        let mut file = read_graffle_file(corpus(ZIPPED)).unwrap();
        file.resources
            .insert("data.plist".into(), b"impostor".to_vec());
        let error = write_graffle_bytes(&file).unwrap_err();
        assert!(matches!(error, GraffleError::Zip(_)), "{error}");
    }

    #[test]
    fn opens_a_package() {
        let scratch = Scratch::new();
        let package = scratch.path("Shapes.gstencil");
        fs::create_dir_all(package.join("QuickLook")).unwrap();
        let plist = plist_io::write_plist_xml_bytes(&tiny(Form::default()).data).unwrap();
        fs::write(package.join("data.plist"), gzip(&plist)).unwrap();
        fs::write(package.join("image3.png"), b"png").unwrap();
        fs::write(package.join("QuickLook/Preview.pdf"), b"pdf").unwrap();

        let file = read_graffle_file(&package).unwrap();
        assert_eq!(
            file.form,
            Form {
                container: Container::Package,
                encoding: Encoding::Xml,
                gzip: true,
            }
        );
        assert_eq!(file.data, tiny(Form::default()).data);
        let names: Vec<&str> = file.resources.keys().map(String::as_str).collect();
        assert_eq!(names, ["QuickLook/Preview.pdf", "image3.png"]);
        assert_eq!(file.resources["image3.png"], b"png");

        let error = write_graffle_bytes(&file).unwrap_err();
        assert!(matches!(error, GraffleError::Unsupported(_)), "{error}");
    }

    /// Every file under a directory, by its name within it, and what it holds.
    fn listing(directory: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut found = BTreeMap::new();
        let mut pending = vec![(directory.to_owned(), String::new())];
        while let Some((path, prefix)) = pending.pop() {
            for entry in fs::read_dir(&path).unwrap() {
                let entry = entry.unwrap();
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                if entry.file_type().unwrap().is_dir() {
                    pending.push((entry.path(), format!("{name}/")));
                } else {
                    found.insert(name, fs::read(entry.path()).unwrap());
                }
            }
        }
        found
    }

    /// A package of the tiny document, with a picture and a file in a
    /// directory of its own.
    fn a_package() -> GraffleFile {
        let mut file = tiny(Form {
            container: Container::Package,
            encoding: Encoding::Binary,
            gzip: true,
        });
        file.resources.insert("image1.png".into(), b"png".to_vec());
        file.resources
            .insert("QuickLook/Preview.pdf".into(), b"pdf".to_vec());
        file
    }

    #[test]
    fn a_package_is_written_and_read_back_the_same() {
        let scratch = Scratch::new();
        let path = scratch.path("Shapes.graffle");
        let file = a_package();
        write_graffle_file(&file, &path).unwrap();
        assert_eq!(read_graffle_file(&path).unwrap(), file);
        let names: Vec<String> = listing(&path).into_keys().collect();
        assert_eq!(names, ["QuickLook/Preview.pdf", "data.plist", "image1.png"]);
        // Nothing is left beside it.
        let beside: Vec<_> = fs::read_dir(&scratch.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(beside, ["Shapes.graffle"]);
    }

    #[test]
    fn a_package_replaces_the_one_that_was_there() {
        let scratch = Scratch::new();
        let path = scratch.path("Shapes.graffle");
        write_graffle_file(&a_package(), &path).unwrap();
        // A file the document no longer has goes with the old package, and
        // one it has is written anew.
        let mut file = a_package();
        file.resources.remove("QuickLook/Preview.pdf");
        file.resources.insert("image1.png".into(), b"new".to_vec());
        write_graffle_file(&file, &path).unwrap();
        assert_eq!(read_graffle_file(&path).unwrap(), file);
        assert!(!path.join("QuickLook").join("Preview.pdf").exists());
        let beside: Vec<_> = fs::read_dir(&scratch.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(beside, ["Shapes.graffle"]);
    }

    #[test]
    fn a_package_cannot_be_written_outside_itself() {
        let scratch = Scratch::new();
        let path = scratch.path("Shapes.graffle");
        write_graffle_file(&a_package(), &path).unwrap();
        let before = listing(&path);
        for name in [
            "../escaped",
            "/etc/escaped",
            "a//b",
            "./a",
            "data.plist",
            "",
            "a/",
        ] {
            let mut file = a_package();
            file.resources.insert(name.into(), b"no".to_vec());
            let error = write_graffle_file(&file, &path).unwrap_err();
            assert!(
                matches!(&error, GraffleError::BadResourceName { name: bad } if bad == name),
                "{name}: {error}"
            );
        }
        // What was there is as it was, and nothing was written anywhere.
        assert_eq!(listing(&path), before);
        assert!(!scratch.path("escaped").exists());
        let beside: Vec<_> = fs::read_dir(&scratch.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(beside, ["Shapes.graffle"]);
    }

    #[test]
    fn a_package_that_cannot_be_written_leaves_the_old_one() {
        let scratch = Scratch::new();
        let path = scratch.path("Shapes.graffle");
        write_graffle_file(&a_package(), &path).unwrap();
        let before = listing(&path);
        // A file and a directory of the same name cannot both be written.
        let mut file = a_package();
        file.resources.insert("QuickLook".into(), b"file".to_vec());
        assert!(write_graffle_file(&file, &path).is_err());
        assert_eq!(listing(&path), before);
        let beside: Vec<_> = fs::read_dir(&scratch.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(beside, ["Shapes.graffle"]);
    }

    #[test]
    fn a_directory_without_a_document_is_rejected() {
        let scratch = Scratch::new();
        let error = read_graffle_file(&scratch.0).unwrap_err();
        assert!(matches!(error, GraffleError::MissingData), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_package_cannot_reach_outside_itself() {
        use std::os::unix::fs::symlink;

        let scratch = Scratch::new();
        fs::write(scratch.path("secret.txt"), b"private").unwrap();
        fs::create_dir(scratch.path("elsewhere")).unwrap();
        fs::write(scratch.path("elsewhere/inner.txt"), b"private").unwrap();

        let package = scratch.path("Linked.graffle");
        fs::create_dir(&package).unwrap();
        let plist = plist_io::write_plist_bytes(&tiny(Form::default()).data).unwrap();
        fs::write(package.join("data.plist"), &plist).unwrap();
        symlink(scratch.path("secret.txt"), package.join("image1.txt")).unwrap();
        symlink(scratch.path("elsewhere"), package.join("images")).unwrap();

        let file = read_graffle_file(&package).unwrap();
        assert!(file.resources.is_empty(), "{:?}", file.resources.keys());

        // A linked data.plist is not the package's own document either.
        fs::remove_file(package.join("data.plist")).unwrap();
        fs::write(scratch.path("real.plist"), &plist).unwrap();
        symlink(scratch.path("real.plist"), package.join("data.plist")).unwrap();
        let error = read_graffle_file(&package).unwrap_err();
        assert!(matches!(error, GraffleError::MissingData), "{error}");
    }

    #[test]
    fn a_save_replaces_the_file_and_leaves_nothing_behind() {
        let scratch = Scratch::new();
        let path = scratch.path("doc.graffle");
        fs::write(&path, b"previous contents").unwrap();

        write_graffle_file(&tiny(Form::FLAT_XML), &path).unwrap();
        assert_eq!(read_graffle_file(&path).unwrap(), tiny(Form::FLAT_XML));
        let names: Vec<_> = fs::read_dir(&scratch.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["doc.graffle"]);
    }

    #[test]
    fn a_failed_save_leaves_the_existing_file_alone() {
        let scratch = Scratch::new();
        let path = scratch.path("doc.graffle");
        fs::write(&path, b"previous contents").unwrap();

        let mut file = read_graffle_file(corpus(ZIPPED)).unwrap();
        file.form = Form::FLAT_XML;
        assert!(write_graffle_file(&file, &path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"previous contents");
    }

    #[test]
    fn a_failed_save_reports_an_io_error() {
        let file = read_graffle_file(corpus(ZIPPED)).unwrap();
        let error = write_graffle_file(&file, "/nonexistent/diagrand.graffle").unwrap_err();
        assert!(matches!(error, GraffleError::Io(_)), "{error}");
    }

    #[test]
    fn zip_without_a_document_is_rejected() {
        // The smallest valid zip: an end-of-central-directory record and nothing else.
        let mut empty = b"PK\x05\x06".to_vec();
        empty.resize(22, 0);
        let error = read_graffle_bytes(&empty).unwrap_err();
        assert!(matches!(error, GraffleError::MissingData), "{error}");
    }

    #[test]
    fn damaged_documents_are_rejected() {
        let bytes = fs::read(corpus(ZIPPED)).unwrap();

        let truncated = read_graffle_bytes(&bytes[..bytes.len() / 2]).unwrap_err();
        assert!(matches!(truncated, GraffleError::Zip(_)), "{truncated}");

        // Flip a byte inside the compressed data.plist.
        let mut corrupt = bytes.clone();
        corrupt[1000] ^= 0xFF;
        assert!(read_graffle_bytes(&corrupt).is_err());

        let garbage = read_graffle_bytes(b"neither a zip nor a plist").unwrap_err();
        assert!(matches!(garbage, GraffleError::Plist(_)), "{garbage}");

        let missing = read_graffle_file(corpus("no such file.graffle")).unwrap_err();
        assert!(matches!(missing, GraffleError::Io(_)), "{missing}");
    }

    #[test]
    fn damaged_gzip_is_rejected() {
        let compressed = write_graffle_bytes(&tiny(Form {
            gzip: true,
            ..Form::FLAT_XML
        }))
        .unwrap();

        for len in 2..compressed.len() {
            let error = read_graffle_bytes(&compressed[..len]).unwrap_err();
            assert!(
                matches!(error, GraffleError::Gzip(_) | GraffleError::Plist(_)),
                "truncated to {len}: {error}"
            );
        }
    }

    #[test]
    fn oversized_documents_are_rejected() {
        let bytes = fs::read(corpus(ZIPPED)).unwrap();

        // The two entries expand to 11185 + 87104 = 98289 bytes.
        assert!(read_stream(Cursor::new(&bytes), &mut Budget::new(98_289)).is_ok());
        let error = read_stream(Cursor::new(&bytes), &mut Budget::new(98_288)).unwrap_err();
        assert!(
            matches!(error, GraffleError::TooLarge { limit: 98_288 }),
            "{error}"
        );
    }

    #[test]
    fn a_gzip_bomb_is_rejected() {
        // Ten megabytes of zeros compress to about ten kilobytes.
        let bomb = gzip(&vec![0; 10 << 20]);
        assert!(bomb.len() < 20_000);

        let error = read_stream(Cursor::new(&bomb), &mut Budget::new(1 << 20)).unwrap_err();
        assert!(
            matches!(error, GraffleError::TooLarge { limit: 1_048_576 }),
            "{error}"
        );
    }
}
