//! The same menus in the system's menu bar, on macOS.
//!
//! The menus an application describes are built again as the system's own,
//! with the application menu in front and a Window menu behind, as every
//! Mac program has. The system then draws them, runs their shortcuts, and
//! calls back with the number of the command that was chosen.

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use diagrand_masonry_extras::command::{KeyName, Menu, Row, RowMenu, Shortcut, number};

/// The menus in the system's menu bar. It must be made and used on the main
/// thread, after the application has started.
pub struct NativeMenus {
    name: String,
    /// What the menu bar shows now.
    shown: Option<Vec<RowMenu>>,
    /// The system's menu, kept alive while it shows.
    menu: Option<muda::Menu>,
    /// Whether a failure has been reported already.
    complained: bool,
}

/// What the row that ends the program is called among the system's rows.
const QUIT_ID: &str = "quit";

impl NativeMenus {
    /// The number given when Quit is chosen in the application's own menu.
    /// The system's own Quit would end the program there and then; this
    /// one asks the application, which may have documents to save first.
    pub const QUIT: usize = usize::MAX;

    /// `name` is the application's, for its own menu. `on_command` is called
    /// with the number of a command when it is chosen from a menu or by its
    /// shortcut, and with [`QUIT`](Self::QUIT) when the program is asked
    /// to end.
    pub fn new(
        name: impl Into<String>,
        on_command: impl Fn(usize) + Send + Sync + 'static,
    ) -> Self {
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            // Rows that are ours have a number for a name; the system's own
            // (Hide and the rest) do not come here at all.
            if event.id.0 == QUIT_ID {
                on_command(Self::QUIT);
            } else if let Ok(index) = event.id.0.parse::<usize>() {
                on_command(index);
            }
        })));
        Self {
            name: name.into(),
            shown: None,
            menu: None,
            complained: false,
        }
    }

    /// Shows these menus, unless they are what the menu bar shows already.
    /// Returns the commands in the order of their numbers.
    pub fn show<C: Clone>(&mut self, menus: &[Menu<C>]) -> Vec<C> {
        let (rows, commands) = number(menus);
        if self.shown.as_ref() != Some(&rows) {
            match build(&self.name, &rows) {
                Ok(menu) => self.menu = Some(menu),
                Err(error) if !self.complained => {
                    eprintln!("warning: the menu bar could not be set up: {error}");
                    self.complained = true;
                }
                Err(_) => {}
            }
            self.shown = Some(rows);
        }
        commands
    }
}

fn build(name: &str, rows: &[RowMenu]) -> muda::Result<muda::Menu> {
    let menu = muda::Menu::new();

    let application = Submenu::new(name, true);
    application.append_items(&[
        &PredefinedMenuItem::about(Some(&format!("About {name}")), None),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::services(None),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::hide(Some(&format!("Hide {name}"))),
        &PredefinedMenuItem::hide_others(None),
        &PredefinedMenuItem::show_all(None),
        &PredefinedMenuItem::separator(),
        &MenuItem::with_id(
            QUIT_ID,
            format!("Quit {name}"),
            true,
            Some(Accelerator::new(Modifiers::META, Code::KeyQ)),
        ),
    ])?;
    menu.append(&application)?;

    for row_menu in rows {
        let submenu = Submenu::new(&row_menu.title, true);
        for row in &row_menu.rows {
            match row {
                Row::Separator => submenu.append(&PredefinedMenuItem::separator())?,
                Row::Entry {
                    index,
                    label,
                    shortcut,
                    enabled,
                    checked,
                } => {
                    let id = index.to_string();
                    let key = shortcut.and_then(accelerator);
                    match checked {
                        Some(checked) => submenu
                            .append(&CheckMenuItem::with_id(id, label, *enabled, *checked, key))?,
                        None => submenu.append(&MenuItem::with_id(id, label, *enabled, key))?,
                    }
                }
            }
        }
        menu.append(&submenu)?;
    }

    let window = Submenu::new("Window", true);
    window.append_items(&[
        &PredefinedMenuItem::minimize(None),
        &PredefinedMenuItem::maximize(Some("Zoom")),
        &PredefinedMenuItem::fullscreen(None),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::close_window(None),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::bring_all_to_front(None),
    ])?;
    menu.append(&window)?;

    menu.init_for_nsapp();
    window.set_as_windows_menu_for_nsapp();
    Ok(menu)
}

/// A shortcut as the system's menus take it. `None` for a key they have no
/// name for; the command is then in the menu without a shortcut.
fn accelerator(shortcut: Shortcut) -> Option<Accelerator> {
    let code = match shortcut.key {
        KeyName::ArrowLeft => Code::ArrowLeft,
        KeyName::ArrowRight => Code::ArrowRight,
        KeyName::ArrowUp => Code::ArrowUp,
        KeyName::ArrowDown => Code::ArrowDown,
        KeyName::Backspace => Code::Backspace,
        KeyName::Delete => Code::Delete,
        KeyName::Escape => Code::Escape,
        KeyName::Enter => Code::Enter,
        KeyName::Tab => Code::Tab,
        KeyName::Character(character) => code_of(character)?,
    };
    let mut modifiers = Modifiers::empty();
    if shortcut.primary {
        modifiers |= Modifiers::META;
    }
    if shortcut.shift {
        modifiers |= Modifiers::SHIFT;
    }
    Some(Accelerator::new(modifiers, code))
}

fn code_of(character: char) -> Option<Code> {
    const LETTERS: [Code; 26] = [
        Code::KeyA,
        Code::KeyB,
        Code::KeyC,
        Code::KeyD,
        Code::KeyE,
        Code::KeyF,
        Code::KeyG,
        Code::KeyH,
        Code::KeyI,
        Code::KeyJ,
        Code::KeyK,
        Code::KeyL,
        Code::KeyM,
        Code::KeyN,
        Code::KeyO,
        Code::KeyP,
        Code::KeyQ,
        Code::KeyR,
        Code::KeyS,
        Code::KeyT,
        Code::KeyU,
        Code::KeyV,
        Code::KeyW,
        Code::KeyX,
        Code::KeyY,
        Code::KeyZ,
    ];
    const DIGITS: [Code; 10] = [
        Code::Digit0,
        Code::Digit1,
        Code::Digit2,
        Code::Digit3,
        Code::Digit4,
        Code::Digit5,
        Code::Digit6,
        Code::Digit7,
        Code::Digit8,
        Code::Digit9,
    ];
    Some(match character {
        'a'..='z' => LETTERS[(character as u8 - b'a') as usize],
        '0'..='9' => DIGITS[(character as u8 - b'0') as usize],
        '=' => Code::Equal,
        '-' => Code::Minus,
        ',' => Code::Comma,
        '.' => Code::Period,
        '/' => Code::Slash,
        ';' => Code::Semicolon,
        '\'' => Code::Quote,
        '[' => Code::BracketLeft,
        ']' => Code::BracketRight,
        '\\' => Code::Backslash,
        '`' => Code::Backquote,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_become_the_systems_accelerators() {
        let open = accelerator(Shortcut::primary('o')).unwrap();
        assert_eq!(open, Accelerator::new(Modifiers::META, Code::KeyO));
        let export = accelerator(Shortcut::primary('e').with_shift()).unwrap();
        assert_eq!(
            export,
            Accelerator::new(Modifiers::META | Modifiers::SHIFT, Code::KeyE)
        );
        assert_eq!(
            accelerator(Shortcut::primary('=')).unwrap(),
            Accelerator::new(Modifiers::META, Code::Equal)
        );
        assert_eq!(
            accelerator(Shortcut::primary('9')).unwrap(),
            Accelerator::new(Modifiers::META, Code::Digit9)
        );
        assert_eq!(
            accelerator(Shortcut::plain(KeyName::ArrowLeft)).unwrap(),
            Accelerator::new(Modifiers::empty(), Code::ArrowLeft)
        );
        assert!(accelerator(Shortcut::primary('é')).is_none());
    }
}
