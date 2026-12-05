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

/// A brand's text with another name: the line that names it changed, or
/// one put in before anything else it says. The name is what a brand's
/// file may be called by: something, on one line, and not too long.
pub(crate) fn named(text: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a brand wants a name".into());
    }
    if name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err("a brand's name is a few words on one line".into());
    }
    let quoted: String = name
        .chars()
        .flat_map(|c| match c {
            '"' | '\\' => vec!['\\', c],
            c => vec![c],
        })
        .collect();
    let line = format!("name = \"{quoted}\"");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    // What the brand says of itself comes before its first table.
    let tables = lines
        .iter()
        .position(|line| line.trim_start().starts_with('['))
        .unwrap_or(lines.len());
    let names = |line: &String| {
        line.trim_start()
            .strip_prefix("name")
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    };
    match lines[..tables].iter().position(names) {
        Some(at) => lines[at] = line,
        None => {
            // After the comments it begins with, if it has any.
            let at = lines[..tables]
                .iter()
                .position(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
                .unwrap_or(tables);
            lines.insert(at, line);
            if at == tables && tables < lines.len() - 1 {
                lines.insert(at + 1, String::new());
            }
        }
    }
    Ok(lines.join("\n") + "\n")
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
        } else if read(&file).is_ok_and(|kept| kept == *current) {
            // A file that already says this brand is left as it is, with
            // whatever a person wrote in it beside: the brand sheet keeps
            // the text as it was typed, comments and all (5 December 2026).
        } else {
            write(&file, &current.write())?;
        }
        Ok(())
    }

    /// A brand as text, for whoever edits it, by its place among them: its
    /// own file in the user's folder as it is, comments and all, where
    /// that says the brand as the program has it; the file it came with
    /// the program in, where it is as it came; and otherwise the brand
    /// written out.
    pub(crate) fn text_of(&self, index: usize) -> Option<String> {
        let brand = self.all.get(index)?;
        let kept = self.folder.as_ref().and_then(|folder| {
            let file = folder.join(file_name(&brand.name));
            let text = std::fs::read_to_string(&file).ok()?;
            (Brand::parse(&text, &brand.name).ok().as_ref() == Some(brand)).then_some(text)
        });
        Some(kept.unwrap_or_else(|| {
            Brand::standard_text(&brand.name)
                .filter(|text| Brand::parse(text, &brand.name).ok().as_ref() == Some(brand))
                .map_or_else(|| brand.write(), str::to_owned)
        }))
    }

    /// Puts what was typed in place of a brand, by its place among them,
    /// and keeps the text as typed in the brand's file. The text must be a
    /// brand, and of the same name: under another name it is another
    /// brand, which [`save_new`](Self::save_new) makes.
    pub(crate) fn overwrite(&mut self, index: usize, text: &str) -> Result<(), String> {
        let Some(had) = self.all.get(index) else {
            return Ok(());
        };
        let brand = Brand::parse(text, &had.name)?;
        if brand.name != had.name {
            return Err(format!(
                "its name is now {:?}: save it as a new brand",
                brand.name
            ));
        }
        self.keep_text(&brand, text)?;
        self.all[index] = brand;
        self.show();
        Ok(())
    }

    /// Makes a new brand of what was typed, under a name no brand has,
    /// kept as typed in a file of its own but for its name. It is put
    /// among the others, and the brand in use stays the one it was.
    /// Returns where it is, and its text as kept.
    pub(crate) fn save_new(&mut self, name: &str, text: &str) -> Result<(usize, String), String> {
        let text = named(text, name)?;
        let brand = Brand::parse(&text, name)?;
        let file = file_name(&brand.name);
        if let Some(taken) = self
            .all
            .iter()
            .find(|had| had.name.eq_ignore_ascii_case(&brand.name) || file_name(&had.name) == file)
        {
            return Err(format!("there is a brand called {:?} already", taken.name));
        }
        self.keep_text(&brand, &text)?;
        let at = self.put(brand);
        self.show();
        Ok((at, text))
    }

    /// Takes a brand away, by its place among them, and every file in the
    /// user's folder that gives it; it cannot be had back. One that comes
    /// with the program stays: it is put back as it came instead, from the
    /// sheet. If it was the brand in use, the first is from then on.
    pub(crate) fn delete(&mut self, index: usize) -> Result<(), String> {
        let Some(brand) = self.all.get(index) else {
            return Ok(());
        };
        if Self::standard_of(&brand.name).is_some() {
            return Err(format!("{} comes with Diagrand, and stays", brand.name));
        }
        let name = brand.name.clone();
        self.forget_files(&name)?;
        self.all.remove(index);
        let was_in_use = self.current == index;
        if was_in_use {
            self.current = 0;
        } else if self.current > index {
            self.current -= 1;
        }
        self.show();
        match &self.folder {
            Some(folder) if was_in_use => write(&folder.join(CURRENT), &self.current().name),
            _ => Ok(()),
        }
    }

    /// Gives a brand another name, by its place among them: its text as
    /// kept, but for the line that names it, in a file of the new name,
    /// and the files that gave it under the old one taken away. One that
    /// comes with the program keeps its name, and a name that is taken is
    /// refused. It is still the brand in use if it was. Returns where it
    /// now is among them.
    pub(crate) fn rename(&mut self, index: usize, name: &str) -> Result<usize, String> {
        let (Some(had), Some(text)) = (self.all.get(index), self.text_of(index)) else {
            return Err("there is no such brand".into());
        };
        if Self::standard_of(&had.name).is_some() {
            return Err(format!(
                "{} comes with Diagrand, and keeps its name",
                had.name
            ));
        }
        let old = had.name.clone();
        let text = named(&text, name)?;
        let brand = Brand::parse(&text, name)?;
        if brand.name == old {
            return Ok(index);
        }
        let file = file_name(&brand.name);
        if let Some(taken) = self.all.iter().enumerate().find_map(|(at, other)| {
            (at != index
                && (other.name.eq_ignore_ascii_case(&brand.name) || file_name(&other.name) == file))
                .then_some(&other.name)
        }) {
            return Err(format!("there is a brand called {taken:?} already"));
        }
        // The new file first: if it cannot be written, nothing is lost.
        self.keep_text(&brand, &text)?;
        let kept = self.folder.as_ref().map(|folder| folder.join(&file));
        self.forget_files_but(&old, kept.as_deref())?;
        let in_use = self.current == index;
        self.all.remove(index);
        if !in_use && self.current > index {
            self.current -= 1;
        }
        let at = self.put(brand);
        if in_use {
            self.current = at;
        }
        self.show();
        match &self.folder {
            Some(folder) if in_use => {
                write(&folder.join(CURRENT), &self.current().name)?;
            }
            _ => {}
        }
        Ok(at)
    }

    /// Takes away every file in the user's folder that gives a brand of a
    /// name: its TOML, and a palette it was read from.
    fn forget_files(&self, name: &str) -> Result<(), String> {
        self.forget_files_but(name, None)
    }

    /// The same, leaving one file alone.
    fn forget_files_but(&self, name: &str, but: Option<&Path>) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        let Ok(entries) = std::fs::read_dir(folder) else {
            return Ok(());
        };
        for path in entries.filter_map(|entry| Some(entry.ok()?.path())) {
            let is_brand = path.extension().is_some_and(|kind| {
                kind.eq_ignore_ascii_case("toml") || kind.eq_ignore_ascii_case("gpl")
            });
            if !is_brand || but == Some(path.as_path()) {
                continue;
            }
            if read(&path).is_ok_and(|brand| brand.name == name) {
                std::fs::remove_file(&path).map_err(|error| {
                    format!(
                        "{} could not be taken away: {error}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    )
                })?;
            }
        }
        Ok(())
    }

    /// Keeps a brand's text in its file, as typed. One that came with the
    /// program and is as it came needs no file, and must not have a stale
    /// one. Without a folder there is nothing to do.
    fn keep_text(&self, brand: &Brand, text: &str) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        let file = folder.join(file_name(&brand.name));
        if Self::standard_of(&brand.name).is_some_and(|standard| standard == *brand) {
            let _ = std::fs::remove_file(&file);
            Ok(())
        } else {
            write(&file, text)
        }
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
        // Its text as it is kept, before anything changes: the color is
        // put into that, or taken out of it, so that what a person wrote
        // in the brand's file beside its colors stays (the owner's wish,
        // 5 December 2026; the brand was written out afresh before, and
        // its comments went).
        let text = self.text_of(index);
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
        let brand = brand.clone();
        self.show();
        let edited = text.and_then(|text| match brand.colors.last() {
            Some(added) if there => Brand::text_with_color(&text, added),
            _ => Brand::text_without_color(&text, rgb),
        });
        // Only if the text then says the brand as it now is; where it is
        // written some other way, the brand is written out as before.
        match edited.filter(|text| Brand::parse(text, &brand.name).ok().as_ref() == Some(&brand)) {
            Some(text) => self.keep_text(&brand, &text)?,
            None => self.keep_brand(index)?,
        }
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
    /// A brand is edited as text (the owner's design, 5 December 2026):
    /// its text is its file's, comments and all; what is typed is kept as
    /// typed, in place of the brand or as a new one under a name of its
    /// own; and a color added afterwards rewrites the file only then.
    #[test]
    fn a_brand_is_edited_as_text_and_kept_as_typed() {
        let folder = folder("as-text");
        let mut brands = Brands::at(folder.clone());
        // One that comes with the program is the file it came in.
        let light = brands.text_of(0).unwrap();
        assert_eq!(light, Brand::standard_text("Light").unwrap());
        // A new brand of it, under a name of its own, the text kept but
        // for the name; the brand in use is still Light.
        let typed = format!("# My own note.\n{light}");
        let (at, kept) = brands.save_new("Ours", &typed).unwrap();
        assert_eq!(brands.shown().names, ["Light", "Dark", "Ours"]);
        assert_eq!(brands.current().name, "Light");
        assert!(kept.starts_with("# My own note.\n"));
        assert!(kept.contains("name = \"Ours\""));
        assert!(!kept.contains("name = \"Light\""));
        assert_eq!(
            std::fs::read_to_string(folder.join("Ours.toml")).unwrap(),
            kept
        );
        assert_eq!(brands.text_of(at).unwrap(), kept);
        // A name that is taken, or no name, or text that is no brand.
        assert!(
            brands
                .save_new("ours", &typed)
                .unwrap_err()
                .contains("already")
        );
        assert!(brands.save_new("Light", &typed).is_err());
        assert!(brands.save_new("  ", &typed).is_err());
        assert!(brands.save_new("Other", "[[color").is_err());
        assert_eq!(brands.shown().names.len(), 3);
        // Typed over: a color changed, the comment kept.
        let changed = kept.replace("#FFFFFF", "#FFFEFD");
        brands.overwrite(at, &changed).unwrap();
        assert_eq!(brands.get(at).unwrap().colors[0].rgb, [0xFF, 0xFE, 0xFD]);
        assert_eq!(brands.text_of(at).unwrap(), changed);
        // Under another name it is another brand, and is not written.
        let renamed = changed.replace("name = \"Ours\"", "name = \"Theirs\"");
        assert!(
            brands
                .overwrite(at, &renamed)
                .unwrap_err()
                .contains("new brand")
        );
        assert!(brands.overwrite(at, "[[color").is_err());
        assert_eq!(brands.text_of(at).unwrap(), changed);
        // Chosen, which keeps it: the file is left as it was typed.
        brands.choose(at).unwrap();
        brands.choose(0).unwrap();
        assert_eq!(
            std::fs::read_to_string(folder.join("Ours.toml")).unwrap(),
            changed
        );
        // Read again by a program started afterwards.
        let again = Brands::at(folder.clone());
        assert_eq!(again.text_of(at).unwrap(), changed);
        // One that comes with the program, typed over, is kept in the
        // folder; typed back as it came, its file goes.
        brands
            .overwrite(0, &light.replace("#FFFFFF", "#FFFEFD"))
            .unwrap();
        assert!(folder.join("Light.toml").exists());
        assert!(brands.shown().restorable);
        brands.overwrite(0, &light).unwrap();
        assert!(!folder.join("Light.toml").exists());
        assert!(!brands.shown().restorable);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_brands_text_is_given_another_name() {
        assert_eq!(
            named("# Note\nname = \"Old\"\nbackground = \"#000000\"\n", "New").unwrap(),
            "# Note\nname = \"New\"\nbackground = \"#000000\"\n"
        );
        // None said: put in after the comments it begins with, and a name
        // inside a table is not the brand's.
        assert_eq!(
            named(
                "# Note\n\n[[color]]\nname = \"Red\"\nhex = \"#FF0000\"\n",
                "A \"B\""
            )
            .unwrap(),
            "# Note\n\nname = \"A \\\"B\\\"\"\n\n[[color]]\nname = \"Red\"\nhex = \"#FF0000\"\n"
        );
        assert_eq!(
            Brand::parse(&named("background = \"#000000\"", "X").unwrap(), "y")
                .unwrap()
                .name,
            "X"
        );
        assert!(named("", "").is_err());
        assert!(named("", "two\nlines").is_err());
    }
    /// A brand of the user's is renamed and deleted (the owner's wish,
    /// 5 December 2026); one that comes with the program is neither.
    #[test]
    fn a_brand_is_renamed_and_deleted_with_its_files() {
        let folder = folder("rename-delete");
        let mut brands = Brands::at(folder.clone());
        let light = brands.text_of(0).unwrap();
        let (at, _) = brands
            .save_new("Ours", &format!("# A note.\n{light}"))
            .unwrap();
        let (other, _) = brands.save_new("Zed", &light).unwrap();
        brands.choose(at).unwrap();
        // Renamed: a file of the new name with the note kept, the old one
        // gone, still the brand in use, and put where its name comes.
        assert!(brands.rename(at, "dark").unwrap_err().contains("already"));
        assert!(brands.rename(at, "Zed").is_err());
        assert!(brands.rename(at, " ").is_err());
        assert!(
            brands
                .rename(0, "Lighter")
                .unwrap_err()
                .contains("comes with")
        );
        let now = brands.rename(at, "Yours").unwrap();
        assert_eq!(brands.shown().names, ["Light", "Dark", "Yours", "Zed"]);
        assert_eq!(brands.current().name, "Yours");
        assert!(!folder.join("Ours.toml").exists());
        let kept = std::fs::read_to_string(folder.join("Yours.toml")).unwrap();
        assert!(kept.starts_with("# A note.\n"));
        assert!(kept.contains("name = \"Yours\""));
        assert_eq!(brands.text_of(now).unwrap(), kept);
        assert_eq!(
            std::fs::read_to_string(folder.join(CURRENT)).unwrap(),
            "Yours"
        );
        // Under a name that comes later, it moves down the list.
        let moved = brands.rename(now, "Zz").unwrap();
        assert_eq!(brands.shown().names, ["Light", "Dark", "Zed", "Zz"]);
        assert_eq!(moved, 3);
        assert_eq!(brands.current().name, "Zz");
        let _ = other;
        // A program started afterwards finds them so.
        assert_eq!(
            Brands::at(folder.clone()).shown().names,
            ["Light", "Dark", "Zed", "Zz"]
        );
        // Deleted: gone with its file; it was in use, and Light is now.
        assert!(brands.delete(0).unwrap_err().contains("comes with"));
        brands.delete(moved).unwrap();
        assert_eq!(brands.shown().names, ["Light", "Dark", "Zed"]);
        assert_eq!(brands.current().name, "Light");
        assert!(!folder.join("Zz.toml").exists());
        // One not in use, before the one in use, goes too.
        brands.choose(1).unwrap();
        brands.delete(2).unwrap();
        assert_eq!(brands.shown().names, ["Light", "Dark"]);
        assert_eq!(brands.current().name, "Dark");
        assert_eq!(Brands::at(folder.clone()).shown().names, ["Light", "Dark"]);
        let _ = std::fs::remove_dir_all(&folder);
    }
    /// A color added to a brand from the color panel, or taken out, leaves
    /// what a person wrote in the brand's file as it was (the owner's
    /// wish, 5 December 2026): only the color's own lines come or go.
    #[test]
    fn a_color_added_or_taken_out_keeps_what_was_written_in_the_file() {
        let folder = folder("comments-kept");
        let mut brands = Brands::at(folder.clone());
        let light = brands.text_of(0).unwrap();
        let noted = light.replace(
            "[[font]]\nname = \"Body\"",
            "# Ours.\n[[font]]\nname = \"Body\"",
        );
        let (at, kept) = brands
            .save_new("Ours", &format!("# A note at the top.\n{noted}"))
            .unwrap();
        let file = folder.join("Ours.toml");
        // Added: the file is as it was but for one table more.
        let teal = [0x12, 0x9A, 0x8C];
        assert!(brands.toggle_in(at, teal).unwrap());
        let added = std::fs::read_to_string(&file).unwrap();
        assert!(added.starts_with("# A note at the top.\n# Light, a brand"));
        assert!(added.contains("[[color]]\nhex = \"#129A8C\"\n\n# Ours.\n[[font]]"));
        assert_eq!(added.replace("[[color]]\nhex = \"#129A8C\"\n\n", ""), kept);
        assert!(brands.get(at).unwrap().has(teal));
        assert_eq!(brands.text_of(at).unwrap(), added);
        // Read again by a program started afterwards, it is that brand.
        assert_eq!(Brands::at(folder.clone()).get(at), brands.get(at));
        // Taken out: the file as it was first kept.
        assert!(!brands.toggle_in(at, teal).unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), kept);
        // One it had from the start, taken out: its table goes, the notes stay.
        assert!(!brands.toggle_in(at, [0xE6, 0xE6, 0xE6]).unwrap());
        let less = std::fs::read_to_string(&file).unwrap();
        assert!(!less.contains("Light gray"));
        assert!(less.starts_with("# A note at the top.\n") && less.contains("# Ours.\n[[font]]"));
        // One that comes with the program keeps the words it came with.
        assert!(brands.toggle_in(0, teal).unwrap());
        let ours = std::fs::read_to_string(folder.join("Light.toml")).unwrap();
        assert!(ours.starts_with("# Light, a brand that comes with Diagrand"));
        assert!(ours.contains("hex = \"#129A8C\""));
        assert!(!brands.toggle_in(0, teal).unwrap());
        assert!(!folder.join("Light.toml").exists(), "as it came again");
        // Written another way, the brand is written out, as it always was.
        std::fs::write(
            folder.join("Inline.toml"),
            "# Lost.\nname = \"Inline\"\ncolor = [{ hex = \"#010203\" }]\n",
        )
        .unwrap();
        let mut again = Brands::at(folder.clone());
        let inline = again
            .shown()
            .names
            .iter()
            .position(|name| name == "Inline")
            .unwrap();
        assert!(again.toggle_in(inline, teal).unwrap());
        let written = std::fs::read_to_string(folder.join("Inline.toml")).unwrap();
        assert!(!written.contains("# Lost.") && written.contains("#129A8C"));
        assert!(again.get(inline).unwrap().has(teal));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
