//! That the command line can do what the engine can (`Plan/23`, the first
//! proposal, taken up on 4 December 2026): every command of the engine's is
//! named here with the `diagrand` command that gives it, or why it has
//! none. The `match` has no catch-all, so a command added to the engine
//! does not compile until someone decides; and a test holds that every
//! `diagrand` command named is one there is.

use diagrand_engine::session::Command;

/// How the command line reaches an engine command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    /// By this `diagrand` command (and the words after it, said here only
    /// to be read).
    Cli(&'static str, &'static str),
    /// It is the window's alone, for this reason.
    Window(&'static str),
    /// Not yet on the command line: work still to do, listed so that it is
    /// seen. (None is, since 4 December 2026.)
    #[allow(dead_code)]
    NotYet(&'static str),
}

/// The form a command of the engine's has on the command line.
pub(crate) fn form(command: &Command) -> Form {
    use Form::{Cli, Window};
    match command {
        Command::RenameCanvas { .. } => Cli("canvas", "rename"),
        Command::SetName { .. } => Cli("set", "name=…"),
        Command::SetNotes { .. } => Cli("set", "note=…"),
        Command::Move { .. } => Cli("move", ""),
        Command::MoveLinePoint { .. } | Command::AddLinePoint { .. } => {
            Cli("bend", "--via, every point at once")
        }
        Command::Layout { .. } => Cli("layout", ""),
        Command::SetCanvas { .. } => Cli("canvas", "size, grid, scale, background"),
        Command::SetBrand { .. } => Cli("document", "brand"),
        Command::SetDocumentData { .. } => Cli("document", "data"),
        Command::AddMagnet { .. } => Cli("add", "magnet"),
        Command::MoveMagnet { .. } | Command::DeleteMagnet { .. } => {
            Cli("set", "magnets=…, every magnet at once")
        }
        Command::SetGuides { .. } => Cli("canvas", "guides --upright --level"),
        Command::SetImage { .. } => Cli("image", "--picture, --remove"),
        Command::SetLineVia { .. } => Cli("bend", ""),
        Command::ReverseLines { .. } => Cli("reverse", ""),
        Command::SetLineEnd { .. } => Cli("end", "--head, --tail; --on, --at"),
        Command::Stretch { .. } => Window("several things stretched by one handle"),
        Command::SetBounds { .. } => Cli("resize", ""),
        Command::ResizeByHand { .. } => Window("a shape resized by its handle"),
        Command::AddShape { .. } => Cli("add", "shape"),
        Command::AddText { .. } => Cli("add", "text"),
        Command::AddRichText { .. } => {
            Window("words typed with their styles; add text, then style")
        }
        Command::AddLabel { .. } => Cli("add", "label --on"),
        Command::SetRichText { .. } => Cli("style", ""),
        Command::Like { .. } => Cli("add", "--style"),
        Command::Together(_) => Window("several commands as one step; apply runs a script as one"),
        Command::AddLine { .. } => Cli("add", "line"),
        Command::AddLayer { .. } => Cli("layer", "add"),
        Command::DeleteLayer { .. } => Cli("layer", "delete"),
        Command::SetLayer { .. } => Cli("layer", "rename, show, hide, lock, print, activate"),
        Command::MoveLayer { .. } => Cli("layer", "move"),
        Command::Restack { .. } => Cli("relayer", "--in-front-of, --back"),
        Command::CopyTo { .. } => Window("a row dragged with Option; duplicate, then relayer"),
        Command::IntoGroup { .. } => Cli("group", "--into"),
        Command::LayerToCanvas { .. } => Cli("layer", "move --to-canvas, --copy"),
        Command::MoveCanvas { .. } => Cli("canvas", "move"),
        Command::SetCanvasNote { .. } => Cli("canvas", "note"),
        Command::SetCanvasImage { .. } => Cli("canvas", "background --picture, --no-picture"),
        Command::MoveToCanvas { .. } => Cli("relayer", "--to-canvas"),
        Command::Relayer { .. } => Cli("relayer", "--to"),
        Command::AddCanvas { .. } => Cli("canvas", "add"),
        Command::DeleteCanvas { .. } => Cli("canvas", "delete"),
        Command::Paste { .. } => Cli(
            "place",
            "a piece of a stencil; the clipboard is the window's",
        ),
        Command::Replace { .. } => Cli("replace", "--with STENCIL PIECE"),
        Command::Insert { .. } => Cli("insert", "--with STENCIL PIECE"),
        Command::Swap { .. } => Cli("swap", ""),
        Command::DrawLine { .. } => Cli("add", "line --via"),
        Command::Align { .. } => Cli("align", ""),
        Command::Flip { .. } => Cli("flip", ""),
        Command::AlignToGrid { .. } => Cli("align", "--grid"),
        Command::AlignToCanvas { .. } => Cli("align", "--with-canvas"),
        Command::Distribute { .. } => Cli("distribute", ""),
        Command::MatchSize { .. } => Cli("same-size", ""),
        Command::Order { .. } => Cli("order", ""),
        Command::Group { .. } => Cli("group", ""),
        Command::Ungroup { .. } => Cli("ungroup", ""),
        Command::Duplicate { .. } => Cli("duplicate", ""),
        Command::Connect { .. } => Cli("connect", ""),
        Command::Delete { .. } => Cli("delete", ""),
        Command::Set { .. } => Cli("set", ""),
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    /// Every `diagrand` command `form` names is one there is, and what is
    /// not yet on the command line is said here, so that a change to it is
    /// seen.
    #[test]
    fn every_engine_command_reaches_the_command_line_or_says_why_not() {
        let source = include_str!("parity.rs");
        let body = &source[..source.find("#[cfg(test)]").expect("the tests are below")];
        let commands: Vec<String> = crate::Cli::command()
            .get_subcommands()
            .map(|command| command.get_name().to_owned())
            .collect();
        let mut named = 0;
        for piece in body.split("Cli(\"").skip(1) {
            let name = &piece[..piece.find('"').expect("a name ends")];
            assert!(
                commands.iter().any(|command| command == name),
                "diagrand has no command {name:?}"
            );
            named += 1;
        }
        assert!(named > 40, "{named}");
        assert_eq!(
            super::form(&diagrand_engine::session::Command::Together(Vec::new())),
            super::Form::Window("several commands as one step; apply runs a script as one")
        );
        let not_yet = body.matches("NotYet(\"").count();
        assert_eq!(
            not_yet, 0,
            "what is not yet on the command line changed: say so in Plan/notes/command-line.md"
        );
    }
}
