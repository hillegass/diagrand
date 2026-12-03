//! The brands the program has, and which of them is in use: the two that
//! come with it, and the user's own, each kept as a file in a folder of the
//! user's (TOML; a GIMP palette there is read as a brand of colors alone).
//! A brand took the place of a palette on 3 December 2026, the owner's
//! decision: its colors are what colors are picked from.
//!
//! They are the program's and not any one window's or document's: every
//! window offers the same brand. Nothing here touches a document.
//!
//! A brand that comes with the program can be changed like any other.
//! It is then kept, changed, in the user's folder under its own name, and
//! used in place of the one built in until it is restored.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use diagrand_engine::brand::Brand;

/// What a window needs to know of the brands, to show them.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Shown {
    /// What each brand is called, in the order they are offered.
    pub names: Vec<String>,
    /// Which is in use.
    pub current: usize,
    /// The colors of the one in use.
    pub colors: Vec<[u8; 4]>,
    /// The one in use: its fonts and styles as well as its colors.
    pub brand: Arc<Brand>,
    /// Whether the one in use came with the program and has been changed,
    /// so that it can be put back as it came.
    pub restorable: bool,
}

/// The brands, and where the user's are kept.
pub(crate) struct Brands {
    /// The folder the user's brands are files in. `None` keeps them
    /// nowhere: they last as long as the program runs. Tests have none,
    /// so that no test writes among a person's own files.
    folder: Option<PathBuf>,
    /// Those that come with the program first, each as the user has
    /// changed it if they have, and then the user's own by name.
    all: Vec<Brand>,
    current: usize,
    /// What a window shows of each brand, by its place among them: for a
    /// window whose document was made in that brand.
    shown: Vec<Arc<Shown>>,
}

/// The name of the file, in the folder, that says which brand is in use.
const CURRENT: &str = "current.txt";

/// The name of the file a brand is kept in: its own name, less whatever
/// could not be part of a file's name anywhere.
fn file_name(brand: &str) -> String {
    let safe: String = brand
        .chars()
        .map(|c| match c {
            c if c.is_alphanumeric() => c,
            ' ' | '-' | '_' => c,
            _ => '_',
        })
        .collect();
    let safe = safe.trim();
    format!("{}.toml", if safe.is_empty() { "brand" } else { safe })
}

/// Reads a brand from a file, saying why not in words that name the file.
fn read(path: &Path) -> Result<Brand, String> {
    use diagrand_engine::brand::ReadError;
    let name = path.file_name().map_or_else(
        || "the file".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    Brand::read_file(path).map_err(|error| match error {
        ReadError::Missing => format!("{name} could not be read: it is not there"),
        ReadError::TooLarge => format!("{name} is too large to be a brand"),
        ReadError::Unreadable(error) => format!("{name} could not be read: {error}"),
        ReadError::NotABrand(why) => format!("{name} was not loaded: {why}"),
    })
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

/// The folder a person's brands are kept in, on this kind of machine.
pub(crate) fn user_folder() -> Option<PathBuf> {
    diagrand_engine::brand::user_folder()
}

impl Brands {
    /// The brands that come with the program, and nowhere to keep any
    /// other.
    pub(crate) fn standard() -> Self {
        let mut brands = Self {
            folder: None,
            all: Brand::standard(),
            current: 0,
            shown: Vec::new(),
        };
        brands.show();
        brands
    }

    /// The brands that come with the program and those in a folder,
    /// with the one last in use in use again. A file there that is not a
    /// brand is passed over; a folder that is not there is one with
    /// nothing in it yet.
    pub(crate) fn at(folder: PathBuf) -> Self {
        let mut brands = Self::standard();
        let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
            .map(|entries| {
                entries
                    .filter_map(|entry| Some(entry.ok()?.path()))
                    .filter(|path| {
                        path.extension().is_some_and(|kind| {
                            kind.eq_ignore_ascii_case("toml") || kind.eq_ignore_ascii_case("gpl")
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        for brand in files.iter().filter_map(|path| read(path).ok()) {
            brands.put(brand);
        }
        let last = std::fs::read_to_string(folder.join(CURRENT)).unwrap_or_default();
        brands.current = brands
            .all
            .iter()
            .position(|brand| brand.name == last.trim())
            .unwrap_or(0);
        brands.folder = Some(folder);
        brands.show();
        brands
    }

    /// What a window shows of them. The same `Arc` until something
    /// changes.
    pub(crate) fn shown(&self) -> Arc<Shown> {
        self.shown[self.current].clone()
    }

    /// What a window shows of them whose document was made in a brand,
    /// by its name (the owner's rule, 3 December 2026: the tools follow the
    /// document): that brand, if the program has it, and otherwise the one
    /// in use.
    pub(crate) fn shown_for(&self, made_in: Option<&str>) -> Arc<Shown> {
        made_in
            .and_then(|name| self.all.iter().position(|brand| brand.name == name))
            .map_or_else(|| self.shown(), |at| self.shown[at].clone())
    }

    /// The folder the user's brands are kept in, if they are kept.
    pub(crate) fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// A brand, by its place among them.
    pub(crate) fn get(&self, index: usize) -> Option<&Brand> {
        self.all.get(index)
    }

    /// The brand in use.
    pub(crate) fn current(&self) -> &Brand {
        &self.all[self.current]
    }

    fn standard_of(name: &str) -> Option<Brand> {
        Brand::standard()
            .into_iter()
            .find(|brand| brand.name == name)
    }

    fn show(&mut self) {
        let names: Vec<String> = self.all.iter().map(|brand| brand.name.clone()).collect();
        self.shown = self
            .all
            .iter()
            .enumerate()
            .map(|(at, brand)| {
                Arc::new(Shown {
                    names: names.clone(),
                    current: at,
                    colors: brand
                        .colors
                        .iter()
                        .map(|swatch| {
                            let [red, green, blue] = swatch.rgb;
                            [red, green, blue, 255]
                        })
                        .collect(),
                    brand: Arc::new(brand.clone()),
                    restorable: Self::standard_of(&brand.name)
                        .is_some_and(|standard| standard != *brand),
                })
            })
            .collect();
    }

    /// Puts a brand among the others: in place of one of its name, or
    /// after those that come with the program, by name. Returns where.
    fn put(&mut self, brand: Brand) -> usize {
        if let Some(at) = self.all.iter().position(|had| had.name == brand.name) {
            self.all[at] = brand;
            return at;
        }
        let standard = Brand::standard().len();
        let at = standard
            + self.all[standard..]
                .iter()
                .take_while(|had| had.name.to_lowercase() <= brand.name.to_lowercase())
                .count();
        self.all.insert(at, brand);
        if self.current >= at {
            self.current += 1;
        }
        at
    }

    /// Keeps the brand in use in its file, and that it is the one in
    /// use. Without a folder there is nothing to do.
    fn keep(&self) -> Result<(), String> {
        self.keep_brand(self.current)?;
        match &self.folder {
            Some(folder) => write(&folder.join(CURRENT), &self.current().name),
            None => Ok(()),
        }
    }

    /// Keeps a brand in its file, by its place among them.
    fn keep_brand(&self, index: usize) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        let current = &self.all[index];
        let file = folder.join(file_name(&current.name));
        // One that came with the program and is as it came needs no file,
        // and must not have a stale one.
        if Self::standard_of(&current.name).is_some_and(|standard| standard == *current) {
            let _ = std::fs::remove_file(&file);
        } else {
            write(&file, &current.write())?;
        }
        Ok(())
    }

    /// Takes another brand into use.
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

    /// Adds a color to the brand in use, or takes it out if it is
    /// there. Returns whether it is there now.
    #[cfg(test)]
    pub(crate) fn toggle(&mut self, rgb: [u8; 3]) -> Result<bool, String> {
        self.toggle_in(self.current, rgb)
    }

    /// The same, in a brand by its place among them.
    pub(crate) fn toggle_in(&mut self, index: usize, rgb: [u8; 3]) -> Result<bool, String> {
        let Some(brand) = self.all.get_mut(index) else {
            return Ok(false);
        };
        let there = if brand.has(rgb) {
            // A brand with no colors is no use for picking them.
            if brand.colors.len() == 1 {
                return Err("a brand keeps at least one color".into());
            }
            brand.remove(rgb);
            false
        } else if brand.add(rgb) {
            true
        } else {
            return Err("the brand has as many colors as it may".into());
        };
        self.show();
        self.keep_brand(index)?;
        Ok(there)
    }

    /// Takes a brand in, in place of any of its name, and into use.
    pub(crate) fn install(&mut self, brand: Brand) -> Result<(), String> {
        self.current = self.put(brand);
        self.show();
        self.keep()
    }

    /// Loads a brand from a file anywhere, and takes it in. Returns its
    /// name.
    pub(crate) fn load(&mut self, path: &Path) -> Result<String, String> {
        let brand = read(path)?;
        let name = brand.name.clone();
        self.install(brand)?;
        Ok(name)
    }

    /// Writes the brand in use to a file anywhere, under the name of
    /// the file, and takes that into use: so a brand is made by saving
    /// another under a new name. Returns the name.
    pub(crate) fn save_as(&mut self, path: &Path) -> Result<String, String> {
        let mut brand = self.current().clone();
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Read back as a file would be, so that the name is one a file
        // can give.
        brand.name = stem;
        let brand = Brand::parse(&brand.write(), "Brand")?;
        write(path, &brand.write())?;
        let name = brand.name.clone();
        self.install(brand)?;
        Ok(name)
    }

    /// Puts the brand in use back as it came with the program, if it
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
        let folder =
            std::env::temp_dir().join(format!("diagrand-brands-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_standard_brands_are_there_with_nothing_kept() {
        let mut brands = Brands::standard();
        let shown = brands.shown();
        assert_eq!(shown.names, ["Light", "Dark"]);
        assert_eq!(shown.current, 0);
        assert_eq!(shown.colors.len(), 11);
        assert_eq!(shown.colors[0], [255, 255, 255, 255]);
        assert!(!shown.restorable);
        // The same until something changes.
        assert!(Arc::ptr_eq(&shown, &brands.shown()));
        assert_eq!(brands.current().name, "Light");
        brands.choose(1).unwrap();
        assert_eq!(brands.shown().current, 1);
        assert_eq!(brands.current().name, "Dark");
        // Nothing is there to choose beyond the last.
        brands.choose(7).unwrap();
        assert_eq!(brands.shown().current, 1);
    }

    #[test]
    fn a_color_is_added_and_taken_out_and_a_standard_brand_restored() {
        let mut brands = Brands::standard();
        assert_eq!(brands.toggle([1, 2, 3]), Ok(true));
        let shown = brands.shown();
        assert_eq!(shown.colors.len(), 12);
        assert_eq!(shown.colors[11], [1, 2, 3, 255]);
        assert!(shown.restorable, "it came with the program and is changed");
        assert_eq!(brands.toggle([1, 2, 3]), Ok(false));
        assert!(!brands.shown().restorable, "and is as it came again");
        // One of its own colors can go, and comes back with the rest.
        assert_eq!(brands.toggle([0, 0, 0]), Ok(false));
        assert_eq!(brands.shown().colors.len(), 10);
        brands.restore().unwrap();
        assert_eq!(brands.shown().colors.len(), 11);
        assert!(!brands.shown().restorable);
    }

    #[test]
    fn brands_are_kept_in_a_folder_and_found_there_again() {
        let folder = folder("kept");
        let mut brands = Brands::at(folder.clone());
        assert_eq!(brands.shown().names, ["Light", "Dark"]);
        assert!(
            !folder.exists(),
            "nothing is written until something changes"
        );

        // A company's brand, from a file somewhere else.
        let elsewhere = self::folder("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        let brand = elsewhere.join("acme.toml");
        std::fs::write(
            &brand,
            "name = \"Acme\"\n[[color]]\nname = \"Acme blue\"\nhex = \"#00529B\"\n\
             [[color]]\nname = \"Acme gold\"\nhex = \"#FFB81C\"\n",
        )
        .unwrap();
        assert_eq!(brands.load(&brand).as_deref(), Ok("Acme"));
        assert_eq!(brands.shown().names, ["Light", "Dark", "Acme"]);
        assert_eq!(brands.current().name, "Acme");
        assert_eq!(
            brands.shown().colors,
            [[0, 82, 155, 255], [255, 184, 28, 255]]
        );
        assert!(folder.join("Acme.toml").exists());
        brands.toggle([9, 9, 9]).unwrap();

        // A standard one, changed, is kept too; unchanged, it has no file.
        brands.choose(1).unwrap();
        brands.toggle([7, 7, 7]).unwrap();
        assert!(folder.join("Dark.toml").exists());
        brands.choose(0).unwrap();
        assert!(!folder.join("Light.toml").exists());

        // Saving under a new name makes a brand of that name.
        brands.choose(2).unwrap();
        let copy = elsewhere.join("Acme dark.toml");
        assert_eq!(brands.save_as(&copy).as_deref(), Ok("Acme dark"));
        assert_eq!(brands.shown().names, ["Light", "Dark", "Acme", "Acme dark"]);
        assert_eq!(brands.current().name, "Acme dark");
        assert!(
            std::fs::read_to_string(&copy)
                .unwrap()
                .contains("name = \"Acme dark\"\n")
        );

        // The next time the program runs, all of it is there.
        let again = Brands::at(folder.clone());
        let shown = again.shown();
        assert_eq!(shown.names, ["Light", "Dark", "Acme", "Acme dark"]);
        assert_eq!(again.current().name, "Acme dark");
        assert_eq!(shown.colors.len(), 3);
        assert!(again.all[1].has([7, 7, 7]), "Dark as it was changed");
        assert_eq!(again.all[0], Brand::standard()[0]);

        // Restoring a standard one takes its file away.
        let mut again = again;
        again.choose(1).unwrap();
        assert!(again.shown().restorable);
        again.restore().unwrap();
        assert!(!folder.join("Dark.toml").exists());
        assert_eq!(Brands::at(folder).all[1], Brand::standard()[1]);
    }

    #[test]
    fn what_is_not_a_brand_is_not_loaded_and_says_why() {
        let folder = folder("refused");
        std::fs::create_dir_all(&folder).unwrap();
        let mut brands = Brands::standard();
        let missing = brands.load(&folder.join("none.toml")).unwrap_err();
        assert!(
            missing.starts_with("none.toml could not be read"),
            "{missing}"
        );
        let other = folder.join("notes.toml");
        std::fs::write(&other, "Dear all,\n").unwrap();
        let refused = brands.load(&other).unwrap_err();
        assert!(refused.contains("it is not a brand"), "{refused}");
        let huge = folder.join("huge.toml");
        std::fs::write(&huge, "GIMP Palette\n".repeat(40_000)).unwrap();
        assert!(brands.load(&huge).unwrap_err().contains("too large"));
        assert_eq!(brands.shown().names, ["Light", "Dark"]);
        // A file in the folder that is not a brand is passed over.
        assert_eq!(Brands::at(folder).shown().names, ["Light", "Dark"]);
        // The last color of a brand stays.
        let mut brands = Brands::standard();
        for swatch in Brand::standard()[0].colors[1..].to_vec() {
            brands.toggle(swatch.rgb).unwrap();
        }
        assert!(brands.toggle([255, 255, 255]).is_err());
        assert_eq!(brands.shown().colors.len(), 1);
        assert_eq!(file_name("Acme / Brand: 2026"), "Acme _ Brand_ 2026.toml");
        assert_eq!(file_name("///"), "___.toml");
        assert_eq!(file_name(""), "brand.toml");
    }
}
