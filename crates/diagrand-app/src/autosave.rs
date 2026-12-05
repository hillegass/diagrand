//! Copies of documents with changes not saved, kept so that a crash loses
//! little (the owner's design, 4 December 2026).
//!
//! Each open document with changes not saved has one copy at most, in a
//! folder of the program's own (`folder`), written over each time, about a
//! minute after a change, by the worker. The copy goes when the document is
//! saved, when it is closed without saving, and when the program ends as it
//! should: after a clean ending the folder is empty. What is there when the
//! program starts was left by one that did not end so, and is offered back.
//!
//! Beside each copy is a note (`NAME.note`): where the document's own file
//! is, if it has one, what it is called, when the copy was written, and
//! which running Diagrand wrote it. Every running Diagrand holds a lock on a
//! file of its own in the folder (`running-…`); a copy whose writer's lock
//! can be taken was left by one that is no longer running, and one whose
//! writer still holds its lock is that one's, and is left alone.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use diagrand_format::graffle::{Container, Form, GraffleFile, write_graffle_file};

/// How long after a change the copy is written.
pub(crate) const AFTER: Duration = Duration::from_secs(60);

/// The first line of every note, which says what it is.
const NOTE_HEAD: &str = "diagrand autosave 1";

/// Where the copies are kept: the folder the system sets aside for a
/// program's own working state. `None` where there is no home to put it
/// in.
pub(crate) fn folder() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
        Some(PathBuf::from(home).join("Library/Application Support/Diagrand/Autosave"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let state = std::env::var_os("XDG_STATE_HOME")
            .filter(|state| !state.is_empty())
            .map(PathBuf::from)
            .filter(|state| state.is_absolute())
            .or_else(|| {
                let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
                Some(PathBuf::from(home).join(".local/state"))
            })?;
        Some(state.join("diagrand/autosave"))
    }
}

/// The program's place in the folder: the folder, and the lock that says
/// this Diagrand is running, held for as long as it is.
pub(crate) struct Autosaves {
    folder: PathBuf,
    /// The name of this Diagrand's lock file, which its notes give.
    writer: String,
    /// The lock file, locked; let go when the program ends.
    _running: File,
}

impl std::fmt::Debug for Autosaves {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Autosaves({})", self.folder.display())
    }
}

/// What a copy says of itself.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Note {
    /// The document's own file, if it has one.
    pub original: Option<PathBuf>,
    /// What the document is called.
    pub name: String,
    /// When the copy was written, in seconds since 1970.
    pub written: u64,
    /// The lock file of the Diagrand that wrote it.
    pub writer: String,
}

/// A copy left by a Diagrand that is not running.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LeftOver {
    pub copy: PathBuf,
    pub note: Note,
    /// Whether the document's own file was changed after the copy was
    /// written (by OmniGraffle, say).
    pub changed_since: bool,
}

/// The numbers given to documents that have no file, one each, so that two
/// have copies of their own.
static UNTITLED: AtomicUsize = AtomicUsize::new(1);

impl Autosaves {
    /// Takes a place in a folder, making it if need be.
    pub(crate) fn at(folder: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&folder)?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let writer = format!("running-{}-{nonce}", std::process::id());
        let running = File::create(folder.join(&writer))?;
        running.try_lock().map_err(io::Error::other)?;
        Ok(Self {
            folder,
            writer,
            _running: running,
        })
    }

    /// A number for a document with no file, for `copy_for`.
    pub(crate) fn untitled_number() -> usize {
        UNTITLED.fetch_add(1, Ordering::Relaxed)
    }

    /// Where the copy of a document is kept: by its file's name and a mark
    /// of where that file is, so that two of one name in different folders
    /// do not share one; or for one with no file, by its number and this
    /// Diagrand.
    pub(crate) fn copy_for(&self, original: Option<&Path>, untitled: usize) -> PathBuf {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let stem = match original {
            Some(path) => {
                path.hash(&mut hasher);
                path.file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default()
            }
            None => {
                (&self.writer, untitled).hash(&mut hasher);
                format!("Untitled {untitled}")
            }
        };
        // Nothing that could make another folder of it.
        let stem: String = stem
            .chars()
            .map(|c| {
                if c == '/' || c == '\\' || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .take(60)
            .collect();
        let mark = hasher.finish() & 0xFF_FFFF;
        self.folder.join(format!("{stem} {mark:06x}.graffle"))
    }

    /// The note for a copy this Diagrand writes now.
    pub(crate) fn note(&self, original: Option<&Path>, name: &str) -> Note {
        Note {
            original: original.map(Path::to_owned),
            name: name.to_owned(),
            written: now(),
            writer: self.writer.clone(),
        }
    }

    /// The copies left by Diagrands that are not running, the newest
    /// first. Their lock files are taken away as they are found.
    pub(crate) fn left_over(&self) -> Vec<LeftOver> {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut dead = std::collections::BTreeSet::new();
        for entry in entries.flatten() {
            let path = entry.path();
            // A lock file nobody holds, left by one that ended with nothing
            // to keep: taken away.
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("running-") && name != self.writer {
                if self.has_ended(&name) {
                    dead.insert(name);
                }
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "note") {
                continue;
            }
            let copy = path.with_extension("");
            let Some(note) = fs::read_to_string(&path)
                .ok()
                .and_then(|text| Note::read(&text))
            else {
                continue;
            };
            if note.writer == self.writer || !copy.is_file() {
                continue;
            }
            if !self.has_ended(&note.writer) {
                continue;
            }
            dead.insert(note.writer.clone());
            let changed_since = note.original.as_deref().is_some_and(|original| {
                fs::metadata(original)
                    .and_then(|meta| meta.modified())
                    .ok()
                    .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                    .is_some_and(|modified| modified.as_secs() > note.written)
            });
            found.push(LeftOver {
                copy,
                note,
                changed_since,
            });
        }
        for writer in dead {
            let _ = fs::remove_file(self.folder.join(writer));
        }
        found.sort_by_key(|left| std::cmp::Reverse(left.note.written));
        found
    }

    /// Whether the Diagrand that holds a lock file has ended: its file is
    /// gone, or its lock can be taken.
    fn has_ended(&self, writer: &str) -> bool {
        if !writer.starts_with("running-") || writer.contains(['/', '\\']) {
            return false;
        }
        match File::open(self.folder.join(writer)) {
            Err(_) => true,
            Ok(file) => file.try_lock().is_ok(),
        }
    }
}

impl Drop for Autosaves {
    /// A Diagrand that ends as it should takes its lock file away.
    fn drop(&mut self) {
        let _ = fs::remove_file(self.folder.join(&self.writer));
    }
}

impl Note {
    /// The note as written beside a copy. A path is written as the hex of
    /// its bytes, so that nothing in it can break a line.
    fn write(&self) -> String {
        let original = self
            .original
            .as_deref()
            .map(|path| hex(path.as_os_str().as_encoded_bytes()))
            .unwrap_or_default();
        format!(
            "{NOTE_HEAD}\noriginal={original}\nname={}\nwritten={}\nwriter={}\n",
            hex(self.name.as_bytes()),
            self.written,
            self.writer
        )
    }

    /// Reads a note; `None` for anything that is not one.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != NOTE_HEAD {
            return None;
        }
        let mut note = Note {
            original: None,
            name: String::new(),
            written: 0,
            writer: String::new(),
        };
        for line in lines {
            let (key, value) = line.split_once('=')?;
            match key {
                "original" if !value.is_empty() => {
                    let bytes = unhex(value)?;
                    // Bytes that came from a path, as this program wrote them.
                    let text = String::from_utf8(bytes).ok()?;
                    note.original = Some(PathBuf::from(text));
                }
                "original" => {}
                "name" => note.name = String::from_utf8(unhex(value)?).ok()?,
                "written" => note.written = value.parse().ok()?,
                "writer" => note.writer = value.to_owned(),
                _ => {}
            }
        }
        (!note.writer.is_empty()).then_some(note)
    }
}

/// Writes a copy and its note, each whole and then moved into place. The
/// copy is in the form its document's file is in, so that the document
/// saved from it stays so; a package is written zipped.
pub(crate) fn write(copy: &Path, note: &Note, file: &GraffleFile) -> Result<(), String> {
    let mut file = file.clone();
    if file.form.container == Container::Package {
        file.form = Form::ZIPPED;
    }
    write_graffle_file(&file, copy).map_err(|error| error.to_string())?;
    let note_path = note_of(copy);
    let partial = note_path.with_extension("note-partial");
    fs::write(&partial, note.write()).map_err(|error| error.to_string())?;
    fs::rename(&partial, &note_path).map_err(|error| error.to_string())
}

/// Takes a copy and its note away.
pub(crate) fn forget(copy: &Path) {
    let _ = fs::remove_file(note_of(copy));
    let _ = fs::remove_file(copy);
}

/// The note beside a copy.
fn note_of(copy: &Path) -> PathBuf {
    let mut name = copy.as_os_str().to_owned();
    name.push(".note");
    PathBuf::from(name)
}

/// Seconds since 1970.
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// How long ago a copy was written, in words: "just now", "12 minutes ago",
/// "3 hours ago", "2 days ago".
pub(crate) fn ago(written: u64) -> String {
    let seconds = now().saturating_sub(written);
    let (count, unit) = match seconds {
        0..60 => return "just now".to_owned(),
        60..3600 => (seconds / 60, "minute"),
        3600..86_400 => (seconds / 3600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    if count == 1 {
        format!("1 {unit} ago")
    } else {
        format!("{count} {unit}s ago")
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("diagrand-autosave-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_note_is_read_back_as_it_was_written() {
        let note = Note {
            original: Some(PathBuf::from("/some where/flow\nchart.graffle")),
            name: "flow\nchart.graffle".to_owned(),
            written: 1_796_400_000,
            writer: "running-1-2".to_owned(),
        };
        assert_eq!(Note::read(&note.write()), Some(note.clone()));
        let untitled = Note {
            original: None,
            ..note
        };
        assert_eq!(Note::read(&untitled.write()), Some(untitled));
        assert_eq!(Note::read("something else"), None);
    }

    #[test]
    fn copies_are_named_apart_and_kept_in_the_folder() {
        let folder = scratch("names");
        let saves = Autosaves::at(folder.clone()).unwrap();
        let one = saves.copy_for(Some(Path::new("/a/flow.graffle")), 0);
        let two = saves.copy_for(Some(Path::new("/b/flow.graffle")), 0);
        assert_ne!(one, two);
        assert_eq!(one.parent(), Some(folder.as_path()));
        assert!(
            one.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("flow ")
        );
        let untitled = saves.copy_for(None, 3);
        assert!(
            untitled
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("Untitled 3 ")
        );
        let odd = saves.copy_for(Some(Path::new("/a/../\u{7}x.graffle")), 0);
        assert_eq!(odd.parent(), Some(folder.as_path()));
        drop(saves);
        let _ = fs::remove_dir_all(&folder);
    }

    /// What a running Diagrand wrote is its own; what one that ended left
    /// is offered, and its lock file taken away.
    #[test]
    fn only_what_an_ended_diagrand_left_is_offered() {
        let folder = scratch("left");
        let file = GraffleFile {
            data: diagrand_model::Document::new().to_plist(),
            resources: Default::default(),
            form: Form::FLAT_XML,
        };
        // A Diagrand that crashed: its lock file is there, and nobody holds
        // it.
        fs::create_dir_all(&folder).unwrap();
        let lock = folder.join("running-1-0");
        File::create(&lock).unwrap();
        let running = Autosaves::at(folder.clone()).unwrap();
        let copy = running.copy_for(Some(Path::new("/a/flow.graffle")), 0);
        let note = Note {
            writer: "running-1-0".to_owned(),
            ..running.note(Some(Path::new("/a/flow.graffle")), "flow.graffle")
        };
        write(&copy, &note, &file).unwrap();
        // One this Diagrand, still running, wrote.
        let theirs = running.copy_for(None, 1);
        write(&theirs, &running.note(None, "Untitled"), &file).unwrap();
        let looking = Autosaves::at(folder.clone()).unwrap();
        let found = looking.left_over();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].copy, copy);
        assert_eq!(found[0].note.name, "flow.graffle");
        assert!(!found[0].changed_since, "there is no such file");
        assert!(!lock.exists(), "its lock file is taken away");
        forget(&copy);
        assert!(looking.left_over().is_empty());
        // One that ended with nothing to keep leaves only its lock file,
        // which is taken away too.
        File::create(folder.join("running-2-0")).unwrap();
        assert!(looking.left_over().is_empty());
        assert!(!folder.join("running-2-0").exists());
        drop((running, looking));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn how_long_ago_is_said_in_words() {
        assert_eq!(ago(now()), "just now");
        assert_eq!(ago(now() - 60), "1 minute ago");
        assert_eq!(ago(now() - 12 * 60), "12 minutes ago");
        assert_eq!(ago(now() - 3 * 3600), "3 hours ago");
        assert_eq!(ago(now() - 2 * 86_400), "2 days ago");
    }
}
