//! Commands as data: what the menus hold and which keys run them.
//!
//! Nothing here knows the toolkit. An application describes its menus once,
//! as values of [`Menu`], and the same description feeds the menu bar drawn
//! in the window, the menu bar of the system where there is one, and the
//! table of keyboard shortcuts. So a command has one name, one shortcut and
//! one answer to "can it be done now".

use std::borrow::Cow;

/// The words of a menu or of a line in one. Most are fixed, and are kept
/// without copying: the menus are described again for every drawing of a
/// window, a drag's included, and a copy of every name each time was most
/// of what a drag allocated (4 December 2026).
pub type Words = Cow<'static, str>;

/// Which kind of system the program is running on, as far as menus and
/// shortcuts go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// The primary modifier is Command and the menu bar is the system's.
    Mac,
    /// The primary modifier is Control and the menu bar is in the window.
    Other,
}

impl Platform {
    /// The system this was built for.
    pub const fn here() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Other
        }
    }
}

/// A key, without its modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyName {
    /// A key that types a character. Letters are in lower case.
    Character(char),
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    /// The key that deletes backward: "delete" on a Mac's keyboard.
    Backspace,
    /// The key that deletes forward.
    Delete,
    Escape,
    /// Return, or Enter.
    Enter,
    Tab,
}

/// The modifiers held while a key was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    /// Command on a Mac, Control elsewhere.
    pub primary: bool,
    pub shift: bool,
    /// Any other modifier: Alt, or the one of Control and Command that is
    /// not the primary.
    pub other: bool,
}

/// A key that runs a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// Whether the primary modifier must be held.
    pub primary: bool,
    pub shift: bool,
    pub key: KeyName,
}

impl Shortcut {
    /// The primary modifier and a character: Command-O, Control-O.
    pub const fn primary(key: char) -> Self {
        Self {
            primary: true,
            shift: false,
            key: KeyName::Character(key),
        }
    }

    /// A key on its own.
    pub const fn plain(key: KeyName) -> Self {
        Self {
            primary: false,
            shift: false,
            key,
        }
    }

    /// The same with Shift held as well.
    pub const fn with_shift(mut self) -> Self {
        self.shift = true;
        self
    }

    /// Whether a key press is this shortcut.
    pub fn matches(&self, key: KeyName, held: Held) -> bool {
        if held.primary != self.primary || held.other {
            return false;
        }
        if key == self.key && held.shift == self.shift {
            return true;
        }
        // The key that types `=` types `+` with Shift, and "zoom in" is
        // thought of as either.
        self.key == KeyName::Character('=') && key == KeyName::Character('+')
    }

    /// How the shortcut is written beside its command in a menu.
    ///
    /// A letter is written as it is typed: small, unless Shift is part of
    /// the shortcut. A capital says "hold Shift" to whoever reads it, and
    /// a key that takes a tool by itself is `s`, not `S`.
    pub fn label(&self, platform: Platform) -> String {
        let key = match self.key {
            KeyName::Character(character) if self.shift => character.to_uppercase().to_string(),
            KeyName::Character(character) => character.to_lowercase().to_string(),
            KeyName::ArrowLeft => "←".to_owned(),
            KeyName::ArrowRight => "→".to_owned(),
            KeyName::ArrowUp => "↑".to_owned(),
            KeyName::ArrowDown => "↓".to_owned(),
            // On a Mac, the symbols its keyboards and menus have. Elsewhere
            // the words on the keys: the symbols are not the custom there,
            // and many fonts lack them, which showed an empty box for
            // Delete in a menu on Linux (3 December 2026).
            KeyName::Backspace if platform == Platform::Mac => "⌫".to_owned(),
            KeyName::Delete if platform == Platform::Mac => "⌦".to_owned(),
            KeyName::Escape if platform == Platform::Mac => "⎋".to_owned(),
            KeyName::Enter if platform == Platform::Mac => "↩".to_owned(),
            KeyName::Tab if platform == Platform::Mac => "⇥".to_owned(),
            KeyName::Backspace => "Backspace".to_owned(),
            KeyName::Delete => "Del".to_owned(),
            KeyName::Escape => "Esc".to_owned(),
            KeyName::Enter => "Enter".to_owned(),
            KeyName::Tab => "Tab".to_owned(),
        };
        let mut label = String::new();
        match platform {
            Platform::Mac => {
                if self.shift {
                    label.push('⇧');
                }
                if self.primary {
                    label.push('⌘');
                }
            }
            Platform::Other => {
                if self.primary {
                    label.push_str("Ctrl+");
                }
                if self.shift {
                    label.push_str("Shift+");
                }
            }
        }
        label.push_str(&key);
        label
    }
}

/// One command in a menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry<C> {
    pub command: C,
    pub label: Words,
    pub shortcut: Option<Shortcut>,
    /// Whether the command can be run now. One that cannot is shown dimmed,
    /// and its shortcut does nothing.
    pub enabled: bool,
    /// For a command that switches something on and off, or picks one of
    /// several: whether it is on. `None` for a plain command.
    pub checked: Option<bool>,
}

impl<C> Entry<C> {
    pub fn new(command: C, label: impl Into<Words>) -> Self {
        Self {
            command,
            label: label.into(),
            shortcut: None,
            enabled: true,
            checked: None,
        }
    }

    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }
}

/// One line of a menu.
#[derive(Debug, Clone, PartialEq)]
pub enum Item<C> {
    Entry(Entry<C>),
    Separator,
}

impl<C> From<Entry<C>> for Item<C> {
    fn from(entry: Entry<C>) -> Self {
        Self::Entry(entry)
    }
}

/// One menu of the menu bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu<C> {
    pub title: Words,
    pub items: Vec<Item<C>>,
}

impl<C> Menu<C> {
    pub fn new(title: impl Into<Words>, items: Vec<Item<C>>) -> Self {
        Self {
            title: title.into(),
            items,
        }
    }
}

/// A key bound to a command, whether or not the command is in a menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding<C> {
    pub shortcut: Shortcut,
    pub command: C,
    pub enabled: bool,
}

/// The shortcuts of every command in some menus.
pub fn bindings<C: Clone>(menus: &[Menu<C>]) -> Vec<Binding<C>> {
    let mut bindings = Vec::new();
    for menu in menus {
        for item in &menu.items {
            if let Item::Entry(entry) = item
                && let Some(shortcut) = entry.shortcut
            {
                bindings.push(Binding {
                    shortcut,
                    command: entry.command.clone(),
                    enabled: entry.enabled,
                });
            }
        }
    }
    bindings
}

/// A line of a menu as a widget shows it: the command is a number, which is
/// its place in the list [`number`] returns beside the rows.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Entry {
        index: usize,
        label: Words,
        shortcut: Option<Shortcut>,
        enabled: bool,
        checked: Option<bool>,
    },
    Separator,
}

/// A menu as a widget shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct RowMenu {
    pub title: Words,
    pub rows: Vec<Row>,
}

/// Numbers the commands of some menus, so that a widget need not know what
/// kind of thing a command is.
pub fn number<C: Clone>(menus: &[Menu<C>]) -> (Vec<RowMenu>, Vec<C>) {
    let mut commands = Vec::new();
    let menus = menus
        .iter()
        .map(|menu| RowMenu {
            title: menu.title.clone(),
            rows: menu
                .items
                .iter()
                .map(|item| match item {
                    Item::Separator => Row::Separator,
                    Item::Entry(entry) => {
                        commands.push(entry.command.clone());
                        Row::Entry {
                            index: commands.len() - 1,
                            label: entry.label.clone(),
                            shortcut: entry.shortcut,
                            enabled: entry.enabled,
                            checked: entry.checked,
                        }
                    }
                })
                .collect(),
        })
        .collect();
    (menus, commands)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIMARY: Held = Held {
        primary: true,
        shift: false,
        other: false,
    };

    #[test]
    fn a_shortcut_needs_exactly_its_modifiers() {
        let open = Shortcut::primary('o');
        assert!(open.matches(KeyName::Character('o'), PRIMARY));
        assert!(!open.matches(KeyName::Character('o'), Held::default()));
        assert!(!open.matches(KeyName::Character('p'), PRIMARY));
        let with_shift = Held {
            shift: true,
            ..PRIMARY
        };
        assert!(!open.matches(KeyName::Character('o'), with_shift));
        assert!(
            open.with_shift()
                .matches(KeyName::Character('o'), with_shift)
        );
        let with_alt = Held {
            other: true,
            ..PRIMARY
        };
        assert!(!open.matches(KeyName::Character('o'), with_alt));

        let left = Shortcut::plain(KeyName::ArrowLeft);
        assert!(left.matches(KeyName::ArrowLeft, Held::default()));
        assert!(!left.matches(KeyName::ArrowLeft, PRIMARY));
    }

    #[test]
    fn plus_is_the_same_key_as_equals() {
        let zoom_in = Shortcut::primary('=');
        assert!(zoom_in.matches(KeyName::Character('='), PRIMARY));
        let with_shift = Held {
            shift: true,
            ..PRIMARY
        };
        assert!(zoom_in.matches(KeyName::Character('+'), with_shift));
        assert!(!Shortcut::primary('-').matches(KeyName::Character('+'), with_shift));
    }

    #[test]
    fn shortcuts_are_written_the_way_of_the_system() {
        let export = Shortcut::primary('e').with_shift();
        assert_eq!(export.label(Platform::Mac), "⇧⌘E");
        assert_eq!(export.label(Platform::Other), "Ctrl+Shift+E");
        assert_eq!(Shortcut::primary('=').label(Platform::Other), "Ctrl+=");
        // A letter is a capital only where Shift is held with it.
        let save = Shortcut::primary('S');
        assert_eq!(save.label(Platform::Mac), "⌘s");
        assert_eq!(save.label(Platform::Other), "Ctrl+s");
        let tool = Shortcut::plain(KeyName::Character('s'));
        assert_eq!(tool.label(Platform::Mac), "s");
        assert_eq!(tool.label(Platform::Other), "s");
        assert_eq!(
            Shortcut::plain(KeyName::ArrowUp).label(Platform::Other),
            "↑"
        );
    }

    #[test]
    fn commands_are_numbered_in_order_and_bindings_collected() {
        let menus = vec![
            Menu::new(
                "File",
                vec![
                    Entry::new("open", "Open…")
                        .shortcut(Shortcut::primary('o'))
                        .into(),
                    Item::Separator,
                    Entry::new("export", "Export…").enabled(false).into(),
                ],
            ),
            Menu::new(
                "View",
                vec![
                    Entry::new("grid", "Grid")
                        .checked(true)
                        .shortcut(Shortcut::primary('g'))
                        .enabled(false)
                        .into(),
                ],
            ),
        ];
        let (rows, commands) = number(&menus);
        assert_eq!(commands, ["open", "export", "grid"]);
        assert_eq!(rows[0].rows.len(), 3);
        assert_eq!(rows[0].rows[1], Row::Separator);
        assert!(matches!(
            rows[1].rows[0],
            Row::Entry {
                index: 2,
                checked: Some(true),
                enabled: false,
                ..
            }
        ));
        let bound = bindings(&menus);
        assert_eq!(bound.len(), 2);
        assert_eq!(bound[0].command, "open");
        assert!(bound[0].enabled && !bound[1].enabled);
    }
}

#[cfg(test)]
mod key_words {
    use super::*;

    #[test]
    fn keys_with_no_letter_are_written_as_the_platform_writes_them() {
        let delete = Shortcut::plain(KeyName::Backspace);
        assert_eq!(delete.label(Platform::Mac), "⌫");
        assert_eq!(delete.label(Platform::Other), "Backspace");
        assert_eq!(
            Shortcut::plain(KeyName::Escape).label(Platform::Other),
            "Esc"
        );
    }
}
