//! The palettes the program has to pick colours from, and which of them
//! is in use: the two that come with it, and the user's own, each kept as
//! a file in a folder of the user's.
//!
//! They are the program's and not any one window's or document's: every
//! window offers the same palette. Nothing here touches a document.
//!
//! A palette that comes with the program can be changed like any other.
//! It is then kept, changed, in the user's folder under its own name, and
//! used in place of the one built in until it is restored.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use diagrand_engine::palette::{LARGEST_FILE, Palette};

/// What a window needs to know of the palettes, to show them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Shown {
    /// What each palette is called, in the order they are offered.
    pub names: Vec<String>,
    /// Which is in use.
    pub current: usize,
    /// The colours of the one in use.
    pub colours: Vec<[u8; 4]>,
    /// Whether the one in use came with the program and has been changed,
    /// so that it can be put back as it came.
    pub restorable: bool,
}

/// The palettes, and where the user's are kept.
pub(crate) struct Palettes {
    /// The folder the user's palettes are files in. `None` keeps them
    /// nowhere: they last as long as the program runs. Tests have none,
    /// so that no test writes among a person's own files.
    folder: Option<PathBuf>,
    /// Those that come with the program first, each as the user has
    /// changed it if they have, and then the user's own by name.
    all: Vec<Palette>,
    current: usize,
    shown: Arc<Shown>,
}

/// The name of the file, in the folder, that says which palette is in use.
const CURRENT: &str = "current.txt";

/// The name of the file a palette is kept in: its own name, less whatever
/// could not be part of a file's name anywhere.
fn file_name(palette: &str) -> String {
    let safe: String = palette
        .chars()
        .map(|c| match c {
            c if c.is_alphanumeric() => c,
            ' ' | '-' | '_' => c,
            _ => '_',
        })
        .collect();
    let safe = safe.trim();
    format!("{}.gpl", if safe.is_empty() { "palette" } else { safe })
}

/// Reads a palette from a file, refusing one too large to be one.
fn read(path: &Path) -> Result<Palette, String> {
    let name = path.file_name().map_or_else(
        || "the file".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let size = std::fs::metadata(path)
        .map_err(|error| format!("{name} could not be read: {error}"))?
        .len();
    if size > LARGEST_FILE {
        return Err(format!("{name} is too large to be a palette"));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("{name} could not be read: {error}"))?;
    let called = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    Palette::parse(&text, &called).map_err(|why| format!("{name} was not loaded: {why}"))
}

/// Writes a file whole or not at all.
fn write(path: &Path, text: &str) -> Result<(), String> {
    let wrong = |error: std::io::Error| {
        format!(
            "{} could not be written: {error}",
            path.file_name().unwrap_or_default().to_string_lossy()
        )
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(wrong)?;
    }
    let beside = path.with_extension("writing");
    std::fs::write(&beside, text).map_err(wrong)?;
    std::fs::rename(&beside, path).map_err(wrong)
}

/// The folder a person's palettes are kept in, on this kind of machine:
/// among the program's own files in their home folder.
pub(crate) fn user_folder() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let folder = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support/Diagrand")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .or_else(|| Some(home()?.join(".config")))?
            .join("diagrand")
    };
    Some(folder.join("palettes"))
}

impl Palettes {
    /// The palettes that come with the program, and nowhere to keep any
    /// other.
    pub(crate) fn standard() -> Self {
        let mut palettes = Self {
            folder: None,
            all: Palette::standard(),
            current: 0,
            shown: Arc::default(),
        };
        palettes.show();
        palettes
    }

    /// The palettes that come with the program and those in a folder,
    /// with the one last in use in use again. A file there that is not a
    /// palette is passed over; a folder that is not there is one with
    /// nothing in it yet.
    pub(crate) fn at(folder: PathBuf) -> Self {
        let mut palettes = Self::standard();
        let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
            .map(|entries| {
                entries
                    .filter_map(|entry| Some(entry.ok()?.path()))
                    .filter(|path| {
                        path.extension()
                            .is_some_and(|kind| kind.eq_ignore_ascii_case("gpl"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        for palette in files.iter().filter_map(|path| read(path).ok()) {
            palettes.put(palette);
        }
        let last = std::fs::read_to_string(folder.join(CURRENT)).unwrap_or_default();
        palettes.current = palettes
            .all
            .iter()
            .position(|palette| palette.name == last.trim())
            .unwrap_or(0);
        palettes.folder = Some(folder);
        palettes.show();
        palettes
    }

    /// What a window shows of them. The same `Arc` until something
    /// changes.
    pub(crate) fn shown(&self) -> Arc<Shown> {
        self.shown.clone()
    }

    /// The folder the user's palettes are kept in, if they are kept.
    pub(crate) fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// The palette in use.
    pub(crate) fn current(&self) -> &Palette {
        &self.all[self.current]
    }

    fn standard_of(name: &str) -> Option<Palette> {
        Palette::standard()
            .into_iter()
            .find(|palette| palette.name == name)
    }

    fn show(&mut self) {
        let current = self.current();
        self.shown = Arc::new(Shown {
            names: self
                .all
                .iter()
                .map(|palette| palette.name.clone())
                .collect(),
            current: self.current,
            colours: current
                .colours
                .iter()
                .map(|swatch| {
                    let [red, green, blue] = swatch.rgb;
                    [red, green, blue, 255]
                })
                .collect(),
            restorable: Self::standard_of(&current.name)
                .is_some_and(|standard| standard != *current),
        });
    }

    /// Puts a palette among the others: in place of one of its name, or
    /// after those that come with the program, by name. Returns where.
    fn put(&mut self, palette: Palette) -> usize {
        if let Some(at) = self.all.iter().position(|had| had.name == palette.name) {
            self.all[at] = palette;
            return at;
        }
        let standard = Palette::standard().len();
        let at = standard
            + self.all[standard..]
                .iter()
                .take_while(|had| had.name.to_lowercase() <= palette.name.to_lowercase())
                .count();
        self.all.insert(at, palette);
        if self.current >= at {
            self.current += 1;
        }
        at
    }

    /// Keeps the palette in use in its file, and that it is the one in
    /// use. Without a folder there is nothing to do.
    fn keep(&self) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        let current = self.current();
        let file = folder.join(file_name(&current.name));
        // One that came with the program and is as it came needs no file,
        // and must not have a stale one.
        if Self::standard_of(&current.name).is_some_and(|standard| standard == *current) {
            let _ = std::fs::remove_file(&file);
        } else {
            write(&file, &current.write())?;
        }
        write(&folder.join(CURRENT), &current.name)
    }

    /// Takes another palette into use.
    pub(crate) fn choose(&mut self, index: usize) -> Result<(), String> {
        if index >= self.all.len() || index == self.current {
            return Ok(());
        }
        self.current = index;
        self.show();
        match &self.folder {
            Some(folder) => write(&folder.join(CURRENT), &self.current().name),
            None => Ok(()),
        }
    }

    /// Adds a colour to the palette in use, or takes it out if it is
    /// there. Returns whether it is there now.
    pub(crate) fn toggle(&mut self, rgb: [u8; 3]) -> Result<bool, String> {
        let palette = &mut self.all[self.current];
        let there = if palette.has(rgb) {
            // A palette with nothing in it is no palette.
            if palette.colours.len() == 1 {
                return Err("a palette keeps at least one colour".into());
            }
            palette.remove(rgb);
            false
        } else if palette.add(rgb) {
            true
        } else {
            return Err("the palette is full".into());
        };
        self.show();
        self.keep()?;
        Ok(there)
    }

    /// Takes a palette in, in place of any of its name, and into use.
    pub(crate) fn install(&mut self, palette: Palette) -> Result<(), String> {
        self.current = self.put(palette);
        self.show();
        self.keep()
    }

    /// Loads a palette from a file anywhere, and takes it in. Returns its
    /// name.
    pub(crate) fn load(&mut self, path: &Path) -> Result<String, String> {
        let palette = read(path)?;
        let name = palette.name.clone();
        self.install(palette)?;
        Ok(name)
    }

    /// Writes the palette in use to a file anywhere, under the name of
    /// the file, and takes that into use: so a palette is made by saving
    /// another under a new name. Returns the name.
    pub(crate) fn save_as(&mut self, path: &Path) -> Result<String, String> {
        let mut palette = self.current().clone();
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Read back as a file would be, so that the name is one a file
        // can give.
        palette.name = stem;
        let palette = Palette::parse(&palette.write(), "Palette")?;
        write(path, &palette.write())?;
        let name = palette.name.clone();
        self.install(palette)?;
        Ok(name)
    }

    /// Puts the palette in use back as it came with the program, if it
    /// came with it.
    pub(crate) fn restore(&mut self) -> Result<(), String> {
        let Some(standard) = Self::standard_of(&self.current().name) else {
            return Ok(());
        };
        self.all[self.current] = standard;
        self.show();
        self.keep()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("diagrand-palettes-{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_standard_palettes_are_there_with_nothing_kept() {
        let mut palettes = Palettes::standard();
        let shown = palettes.shown();
        assert_eq!(shown.names, ["Soft", "Bold"]);
        assert_eq!(shown.current, 0);
        assert_eq!(shown.colours.len(), 11);
        assert_eq!(shown.colours[0], [255, 255, 255, 255]);
        assert!(!shown.restorable);
        // The same until something changes.
        assert!(Arc::ptr_eq(&shown, &palettes.shown()));
        palettes.choose(1).unwrap();
        assert_eq!(palettes.shown().current, 1);
        assert_eq!(palettes.current().name, "Bold");
        // Nothing is there to choose beyond the last.
        palettes.choose(7).unwrap();
        assert_eq!(palettes.shown().current, 1);
    }

    #[test]
    fn a_colour_is_added_and_taken_out_and_a_standard_palette_restored() {
        let mut palettes = Palettes::standard();
        assert_eq!(palettes.toggle([1, 2, 3]), Ok(true));
        let shown = palettes.shown();
        assert_eq!(shown.colours.len(), 12);
        assert_eq!(shown.colours[11], [1, 2, 3, 255]);
        assert!(shown.restorable, "it came with the program and is changed");
        assert_eq!(palettes.toggle([1, 2, 3]), Ok(false));
        assert!(!palettes.shown().restorable, "and is as it came again");
        // One of its own colours can go, and comes back with the rest.
        assert_eq!(palettes.toggle([0, 0, 0]), Ok(false));
        assert_eq!(palettes.shown().colours.len(), 10);
        palettes.restore().unwrap();
        assert_eq!(palettes.shown().colours.len(), 11);
        assert!(!palettes.shown().restorable);
    }

    #[test]
    fn palettes_are_kept_in_a_folder_and_found_there_again() {
        let folder = folder("kept");
        let mut palettes = Palettes::at(folder.clone());
        assert_eq!(palettes.shown().names, ["Soft", "Bold"]);
        assert!(
            !folder.exists(),
            "nothing is written until something changes"
        );

        // A company's palette, from a file somewhere else.
        let elsewhere = self::folder("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        let brand = elsewhere.join("acme.gpl");
        std::fs::write(
            &brand,
            "GIMP Palette\nName: Acme\n#\n0 82 155 Acme blue\n255 184 28 Acme gold\n",
        )
        .unwrap();
        assert_eq!(palettes.load(&brand).as_deref(), Ok("Acme"));
        assert_eq!(palettes.shown().names, ["Soft", "Bold", "Acme"]);
        assert_eq!(palettes.current().name, "Acme");
        assert_eq!(
            palettes.shown().colours,
            [[0, 82, 155, 255], [255, 184, 28, 255]]
        );
        assert!(folder.join("Acme.gpl").exists());
        palettes.toggle([9, 9, 9]).unwrap();

        // A standard one, changed, is kept too; unchanged, it has no file.
        palettes.choose(1).unwrap();
        palettes.toggle([7, 7, 7]).unwrap();
        assert!(folder.join("Bold.gpl").exists());
        palettes.choose(0).unwrap();
        assert!(!folder.join("Soft.gpl").exists());

        // Saving under a new name makes a palette of that name.
        palettes.choose(2).unwrap();
        let copy = elsewhere.join("Acme dark.gpl");
        assert_eq!(palettes.save_as(&copy).as_deref(), Ok("Acme dark"));
        assert_eq!(
            palettes.shown().names,
            ["Soft", "Bold", "Acme", "Acme dark"]
        );
        assert_eq!(palettes.current().name, "Acme dark");
        assert!(
            std::fs::read_to_string(&copy)
                .unwrap()
                .contains("Name: Acme dark\n")
        );

        // The next time the program runs, all of it is there.
        let again = Palettes::at(folder.clone());
        let shown = again.shown();
        assert_eq!(shown.names, ["Soft", "Bold", "Acme", "Acme dark"]);
        assert_eq!(again.current().name, "Acme dark");
        assert_eq!(shown.colours.len(), 3);
        assert!(again.all[1].has([7, 7, 7]), "Bold as it was changed");
        assert_eq!(again.all[0], Palette::standard()[0]);

        // Restoring a standard one takes its file away.
        let mut again = again;
        again.choose(1).unwrap();
        assert!(again.shown().restorable);
        again.restore().unwrap();
        assert!(!folder.join("Bold.gpl").exists());
        assert_eq!(Palettes::at(folder).all[1], Palette::standard()[1]);
    }

    #[test]
    fn what_is_not_a_palette_is_not_loaded_and_says_why() {
        let folder = folder("refused");
        std::fs::create_dir_all(&folder).unwrap();
        let mut palettes = Palettes::standard();
        let missing = palettes.load(&folder.join("none.gpl")).unwrap_err();
        assert!(
            missing.starts_with("none.gpl could not be read"),
            "{missing}"
        );
        let other = folder.join("notes.gpl");
        std::fs::write(&other, "Dear all,\n").unwrap();
        let refused = palettes.load(&other).unwrap_err();
        assert!(refused.contains("it is not a GIMP palette"), "{refused}");
        let huge = folder.join("huge.gpl");
        std::fs::write(&huge, "GIMP Palette\n".repeat(40_000)).unwrap();
        assert!(palettes.load(&huge).unwrap_err().contains("too large"));
        assert_eq!(palettes.shown().names, ["Soft", "Bold"]);
        // A file in the folder that is not a palette is passed over.
        assert_eq!(Palettes::at(folder).shown().names, ["Soft", "Bold"]);
        // The last colour of a palette stays.
        let mut palettes = Palettes::standard();
        for swatch in Palette::standard()[0].colours[1..].to_vec() {
            palettes.toggle(swatch.rgb).unwrap();
        }
        assert!(palettes.toggle([255, 255, 255]).is_err());
        assert_eq!(palettes.shown().colours.len(), 1);
        assert_eq!(file_name("Acme / Brand: 2026"), "Acme _ Brand_ 2026.gpl");
        assert_eq!(file_name("///"), "___.gpl");
        assert_eq!(file_name(""), "palette.gpl");
    }
}
