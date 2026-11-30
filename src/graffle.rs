//! Opening and saving OmniGraffle documents.
//!
//! A `.graffle` file comes in two shapes:
//!
//! - **zipped**: a zip archive holding `data.plist` (the document, as a binary
//!   plist) alongside resources such as `preview.jpeg` and placed images;
//! - **flat**: the document plist on its own, with no container.
//!
//! Both are read into a [`GraffleFile`]. Saving always produces the zipped shape.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;

use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::plist_io::{self, Value};

/// Name of the zip entry that holds the document plist.
const DATA_ENTRY: &str = "data.plist";

/// Most bytes a zipped document may expand to. A small archive can declare
/// contents of any size, so reading stops here rather than exhausting memory.
const MAX_UNCOMPRESSED_SIZE: u64 = 1 << 30;

/// The contents of a `.graffle` document.
#[derive(Debug, Clone, PartialEq)]
pub struct GraffleFile {
    /// The document itself: the root of `data.plist`.
    pub data: Value,
    /// Every other entry in the archive, keyed by its name, such as
    /// `preview.jpeg`. Empty for a flat document.
    pub resources: BTreeMap<String, Vec<u8>>,
}

/// Why a `.graffle` document could not be opened or saved.
#[derive(Debug)]
pub enum GraffleError {
    /// The file could not be read or written.
    Io(io::Error),
    /// The zip container is damaged or uses an unsupported feature, or the
    /// document cannot be stored in one (two entries named `data.plist`, say).
    Zip(ZipError),
    /// The document plist is malformed or could not be encoded.
    Plist(plist_io::Error),
    /// The zip container has no `data.plist` entry.
    MissingData,
    /// The zip container expands to more than the size limit, in bytes.
    TooLarge { limit: u64 },
}

impl fmt::Display for GraffleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "could not access the document: {error}"),
            Self::Zip(error) => write!(f, "invalid zip container: {error}"),
            Self::Plist(error) => write!(f, "invalid document plist: {error}"),
            Self::MissingData => write!(f, "the document has no {DATA_ENTRY}"),
            Self::TooLarge { limit } => {
                write!(f, "the document expands to more than {limit} bytes")
            }
        }
    }
}

impl std::error::Error for GraffleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Zip(error) => Some(error),
            Self::Plist(error) => Some(error),
            Self::MissingData | Self::TooLarge { .. } => None,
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

/// Opens a `.graffle` document from a file.
pub fn read_graffle_file(path: impl AsRef<Path>) -> Result<GraffleFile, GraffleError> {
    read_graffle(BufReader::new(File::open(path)?), MAX_UNCOMPRESSED_SIZE)
}

/// Opens a `.graffle` document held in memory.
pub fn read_graffle_bytes(bytes: &[u8]) -> Result<GraffleFile, GraffleError> {
    read_graffle(Cursor::new(bytes), MAX_UNCOMPRESSED_SIZE)
}

fn read_graffle<R: Read + Seek>(mut reader: R, limit: u64) -> Result<GraffleFile, GraffleError> {
    if is_zip(&mut reader)? {
        read_zipped(reader, limit)
    } else {
        Ok(GraffleFile {
            data: Value::from_reader(reader)?,
            resources: BTreeMap::new(),
        })
    }
}

/// Reports whether the stream starts with a zip signature, leaving it rewound.
/// No plist encoding can begin with these two bytes.
fn is_zip<R: Read + Seek>(reader: &mut R) -> io::Result<bool> {
    let mut signature = Vec::with_capacity(2);
    reader.by_ref().take(2).read_to_end(&mut signature)?;
    reader.seek(SeekFrom::Start(0))?;
    Ok(signature == b"PK")
}

fn read_zipped<R: Read + Seek>(reader: R, limit: u64) -> Result<GraffleFile, GraffleError> {
    let mut archive = ZipArchive::new(reader)?;
    let mut remaining = limit;
    let mut data = None;
    let mut resources = BTreeMap::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name()?.into_owned();

        // Trust the bytes that actually arrive, not the size the entry declares.
        let mut contents = Vec::new();
        entry
            .by_ref()
            .take(remaining + 1)
            .read_to_end(&mut contents)?;
        let size = contents.len() as u64;
        if size > remaining {
            return Err(GraffleError::TooLarge { limit });
        }
        remaining -= size;

        if name == DATA_ENTRY {
            data = Some(plist_io::read_plist_bytes(&contents)?);
        } else {
            resources.insert(name, contents);
        }
    }

    Ok(GraffleFile {
        data: data.ok_or(GraffleError::MissingData)?,
        resources,
    })
}

/// Saves a document to a file as a zipped `.graffle`, replacing any existing file.
///
/// The document is encoded in full before the file is touched, so one that
/// cannot be encoded leaves an existing file as it was.
pub fn write_graffle_file(file: &GraffleFile, path: impl AsRef<Path>) -> Result<(), GraffleError> {
    let bytes = write_graffle_bytes(file)?;
    let mut output = File::create(path)?;
    output.write_all(&bytes)?;
    output.sync_all()?;
    Ok(())
}

/// Encodes a document in memory as a zipped `.graffle`.
///
/// `data.plist` comes first, then the resources in name order.
pub fn write_graffle_bytes(file: &GraffleFile) -> Result<Vec<u8>, GraffleError> {
    let plist = plist_io::write_plist_bytes(&file.data)?;
    let entries = std::iter::once((DATA_ENTRY, plist.as_slice())).chain(
        file.resources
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
    use std::path::PathBuf;

    fn sample(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
    }

    /// The graphics on the first canvas of a document.
    fn graphics(file: &GraffleFile) -> &Vec<Value> {
        let root = file.data.as_dictionary().unwrap();
        let sheet = root["Sheets"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap();
        sheet["GraphicsList"].as_array().unwrap()
    }

    #[test]
    fn opens_a_zipped_document() {
        let file = read_graffle_file(sample("test.graffle")).unwrap();
        let root = file.data.as_dictionary().unwrap();

        assert_eq!(root["FileType"].as_string(), Some("zipped"));
        assert_eq!(root["GraphDocumentVersion"].as_signed_integer(), Some(16));
        assert_eq!(root["compressOnDiskKey"].as_boolean(), Some(false));
        assert!(!graphics(&file).is_empty());

        // The colour profile is the one data object in the document.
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
        let file = read_graffle_file(sample("Concentric Circles.graffle")).unwrap();
        let root = file.data.as_dictionary().unwrap();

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
        for name in ["test.graffle", "Concentric Circles.graffle"] {
            let bytes = std::fs::read(sample(name)).unwrap();
            assert_eq!(
                read_graffle_bytes(&bytes).unwrap(),
                read_graffle_file(sample(name)).unwrap(),
                "{name}"
            );
        }
    }

    #[test]
    fn document_plist_survives_rewriting() {
        let file = read_graffle_file(sample("test.graffle")).unwrap();
        let bytes = plist_io::write_plist_bytes(&file.data).unwrap();
        assert_eq!(plist_io::read_plist_bytes(&bytes).unwrap(), file.data);
    }

    #[test]
    fn round_trips_through_memory() {
        let file = read_graffle_file(sample("test.graffle")).unwrap();
        let bytes = write_graffle_bytes(&file).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
        assert_eq!(read_graffle_bytes(&bytes).unwrap(), file);
    }

    #[test]
    fn round_trips_through_a_file() {
        let path = std::env::temp_dir().join(format!("diagrat-{}.graffle", std::process::id()));
        let file = read_graffle_file(sample("test.graffle")).unwrap();
        write_graffle_file(&file, &path).unwrap();
        let on_disk = std::fs::read(&path);
        std::fs::remove_file(&path).unwrap();

        let on_disk = on_disk.unwrap();
        assert_eq!(on_disk, write_graffle_bytes(&file).unwrap());
        assert_eq!(read_graffle_bytes(&on_disk).unwrap(), file);
    }

    #[test]
    fn writes_the_layout_omnigraffle_uses() {
        let mut file = read_graffle_file(sample("test.graffle")).unwrap();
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
        let file = read_graffle_file(sample("Concentric Circles.graffle")).unwrap();
        let bytes = write_graffle_bytes(&file).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
        assert_eq!(read_graffle_bytes(&bytes).unwrap(), file);
    }

    #[test]
    fn a_resource_cannot_shadow_the_document() {
        let mut file = read_graffle_file(sample("test.graffle")).unwrap();
        file.resources
            .insert("data.plist".into(), b"impostor".to_vec());
        let error = write_graffle_bytes(&file).unwrap_err();
        assert!(matches!(error, GraffleError::Zip(_)), "{error}");
    }

    #[test]
    fn a_failed_save_reports_an_io_error() {
        let file = read_graffle_file(sample("test.graffle")).unwrap();
        let error = write_graffle_file(&file, "/nonexistent/diagrat.graffle").unwrap_err();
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
        let bytes = std::fs::read(sample("test.graffle")).unwrap();

        let truncated = read_graffle_bytes(&bytes[..bytes.len() / 2]).unwrap_err();
        assert!(matches!(truncated, GraffleError::Zip(_)), "{truncated}");

        // Flip a byte inside the compressed data.plist.
        let mut corrupt = bytes.clone();
        corrupt[1000] ^= 0xFF;
        assert!(read_graffle_bytes(&corrupt).is_err());

        let garbage = read_graffle_bytes(b"neither a zip nor a plist").unwrap_err();
        assert!(matches!(garbage, GraffleError::Plist(_)), "{garbage}");

        let missing = read_graffle_file(sample("no such file.graffle")).unwrap_err();
        assert!(matches!(missing, GraffleError::Io(_)), "{missing}");
    }

    #[test]
    fn oversized_documents_are_rejected() {
        let bytes = std::fs::read(sample("test.graffle")).unwrap();

        // The two entries expand to 12624 + 87104 = 99728 bytes.
        assert!(read_graffle(Cursor::new(&bytes), 99_728).is_ok());
        let error = read_graffle(Cursor::new(&bytes), 99_727).unwrap_err();
        assert!(
            matches!(error, GraffleError::TooLarge { limit: 99_727 }),
            "{error}"
        );
    }
}
