//! An open document, the edits made to it, and undoing them.
//!
//! A document is an immutable snapshot: an edit makes a new document that
//! shares every unchanged canvas, layer and graphic with the old one. Undo is
//! therefore a stack of snapshots, and no command needs a hand-written
//! inverse.
//!
//! Every edit is a [`Command`]: plain data that a menu item, a gesture or a
//! command line can each produce. Only a few exist so far. Commands that move
//! or reshape graphics wait until lines can be re-routed to follow.

use std::fmt;
use std::sync::Arc;

use diagrat_model::{Canvas, Document};

/// One edit to a document.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Gives a canvas a new title.
    RenameCanvas {
        /// The position of the canvas, counting from 0.
        canvas: usize,
        name: String,
    },
    /// Sets or clears the name of a graphic.
    SetName {
        canvas: usize,
        /// The ID of the graphic.
        graphic: i64,
        name: Option<String>,
    },
    /// Sets or clears the note attached to a graphic. The note is RTF.
    SetNotes {
        canvas: usize,
        graphic: i64,
        notes: Option<String>,
    },
}

/// Why a command could not be applied. The document is left as it was.
#[derive(Debug, Clone, PartialEq)]
pub enum CommandError {
    NoSuchCanvas { canvas: usize, count: usize },
    NoSuchGraphic { canvas: usize, graphic: i64 },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchCanvas { canvas, count } => write!(
                f,
                "there is no canvas {}; the document has {count}",
                canvas + 1
            ),
            Self::NoSuchGraphic { canvas, graphic } => {
                write!(f, "there is no graphic #{graphic} on canvas {}", canvas + 1)
            }
        }
    }
}

impl std::error::Error for CommandError {}

/// One thing a command changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub canvas: usize,
    /// The graphic changed, or `None` when it is the canvas itself.
    pub graphic: Option<i64>,
    /// The property changed, such as `name`.
    pub property: &'static str,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// What a command did. Empty when the document already was as asked.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChangeReport {
    pub changes: Vec<Change>,
}

/// One open document, as a front end sees it.
#[derive(Debug, Clone)]
pub struct Session {
    document: Arc<Document>,
    undo: Vec<Arc<Document>>,
    redo: Vec<Arc<Document>>,
}

impl Session {
    pub fn new(document: Document) -> Self {
        Self {
            document: Arc::new(document),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// The document as it now stands. Cheap to keep: it is a shared snapshot.
    pub fn document(&self) -> &Arc<Document> {
        &self.document
    }

    /// Applies a command. If it changes anything, that becomes one undo step
    /// and whatever had been undone can no longer be redone.
    pub fn apply(&mut self, command: &Command) -> Result<ChangeReport, CommandError> {
        let mut edited = Document::clone(&self.document);
        let report = run(&mut edited, command)?;
        if !report.changes.is_empty() {
            let before = std::mem::replace(&mut self.document, Arc::new(edited));
            self.undo.push(before);
            self.redo.clear();
        }
        Ok(report)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Steps back to before the last command. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo
            .push(std::mem::replace(&mut self.document, previous));
        true
    }

    /// Steps forward again after an undo. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.document, next));
        true
    }
}

/// Carries out a command on a document that is the caller's to change.
fn run(document: &mut Document, command: &Command) -> Result<ChangeReport, CommandError> {
    let mut report = ChangeReport::default();
    match command {
        Command::RenameCanvas { canvas, name } => {
            let index = *canvas;
            let current = &canvas_at(document, index)?.name;
            if current != name {
                report.changes.push(Change {
                    canvas: index,
                    graphic: None,
                    property: "name",
                    before: Some(current.clone()),
                    after: Some(name.clone()),
                });
                Arc::make_mut(&mut document.canvases[index]).name = name.clone();
            }
        }
        Command::SetName {
            canvas,
            graphic,
            name,
        } => set_text(
            document,
            *canvas,
            *graphic,
            "name",
            name,
            &mut report,
            |graphic| &mut graphic.name,
        )?,
        Command::SetNotes {
            canvas,
            graphic,
            notes,
        } => set_text(
            document,
            *canvas,
            *graphic,
            "notes",
            notes,
            &mut report,
            |graphic| &mut graphic.notes,
        )?,
    }
    Ok(report)
}

fn canvas_at(document: &Document, canvas: usize) -> Result<&Canvas, CommandError> {
    document
        .canvases
        .get(canvas)
        .map(|canvas| &**canvas)
        .ok_or(CommandError::NoSuchCanvas {
            canvas,
            count: document.canvases.len(),
        })
}

/// Sets one optional piece of text on a graphic, and records the change.
fn set_text(
    document: &mut Document,
    canvas: usize,
    id: i64,
    property: &'static str,
    value: &Option<String>,
    report: &mut ChangeReport,
    field: impl Fn(&mut diagrat_model::Graphic) -> &mut Option<String>,
) -> Result<(), CommandError> {
    let missing = CommandError::NoSuchGraphic {
        canvas,
        graphic: id,
    };
    // Look before touching anything, so that a command that changes nothing
    // copies nothing.
    let mut current = canvas_at(document, canvas)?
        .find(id)
        .ok_or(missing)?
        .clone();
    let before = field(&mut current).clone();
    if before != *value {
        Arc::make_mut(&mut document.canvases[canvas])
            .modify(id, |graphic| *field(graphic) = value.clone());
        report.changes.push(Change {
            canvas,
            graphic: Some(id),
            property,
            before,
            after: value.clone(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use diagrat_format::graffle::read_graffle_file;

    fn open(name: &str) -> (Document, diagrat_format::plist_io::Value) {
        let file = read_graffle_file(diagrat_corpus::repository_document(name)).unwrap();
        let loaded = Document::from_plist(&file.data).unwrap();
        (loaded.document, file.data)
    }

    fn first_graphic(document: &Document) -> i64 {
        document.canvases[0].graphics().next().unwrap().id
    }

    #[test]
    fn a_command_changes_the_document_and_reports_it() {
        let (document, _) = open("features/test.graffle");
        let id = first_graphic(&document);
        let mut session = Session::new(document);

        let report = session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: id,
                name: Some("outer".into()),
            })
            .unwrap();
        assert_eq!(
            report.changes,
            [Change {
                canvas: 0,
                graphic: Some(id),
                property: "name",
                before: None,
                after: Some("outer".into()),
            }]
        );
        let graphic = session.document().canvases[0].find(id).unwrap();
        assert_eq!(graphic.name.as_deref(), Some("outer"));
    }

    #[test]
    fn undo_restores_the_document_exactly() {
        let (document, original_plist) = open("features/test.graffle");
        let id = first_graphic(&document);
        let original = document.clone();
        let mut session = Session::new(document);

        let commands = [
            Command::RenameCanvas {
                canvas: 0,
                name: "Overview".into(),
            },
            Command::SetName {
                canvas: 0,
                graphic: id,
                name: Some("outer".into()),
            },
            Command::SetNotes {
                canvas: 0,
                graphic: id,
                notes: Some("{\\rtf1 remember}".into()),
            },
        ];
        let mut snapshots = vec![session.document().clone()];
        for command in &commands {
            assert_eq!(session.apply(command).unwrap().changes.len(), 1);
            snapshots.push(session.document().clone());
        }
        assert_ne!(**session.document(), original);

        // Back through every step, then forward again.
        for snapshot in snapshots.iter().rev().skip(1) {
            assert!(session.undo());
            assert_eq!(session.document(), snapshot);
        }
        assert!(!session.undo(), "nothing is left to undo");
        assert_eq!(**session.document(), original);
        assert_eq!(session.document().to_plist(), original_plist);

        for snapshot in snapshots.iter().skip(1) {
            assert!(session.redo());
            assert_eq!(session.document(), snapshot);
        }
        assert!(!session.redo());
    }

    #[test]
    fn an_edit_is_written_and_nothing_else_is() {
        let (document, original_plist) = open("features/test.graffle");
        let id = first_graphic(&document);
        let mut session = Session::new(document);
        session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: id,
                name: Some("outer".into()),
            })
            .unwrap();

        // Put the name into the original by hand; the two must then agree.
        let mut expected = original_plist;
        let sheet = expected.as_dictionary_mut().unwrap()["Sheets"]
            .as_array_mut()
            .unwrap()[0]
            .as_dictionary_mut()
            .unwrap();
        let graphic = sheet["GraphicsList"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .map(|graphic| graphic.as_dictionary_mut().unwrap())
            .find(|graphic| graphic["ID"].as_signed_integer() == Some(id))
            .unwrap();
        graphic.insert("Name".into(), "outer".into());
        assert_eq!(session.document().to_plist(), expected);
    }

    #[test]
    fn snapshots_share_what_did_not_change() {
        let (document, _) = open("features/test.graffle");
        let ids: Vec<i64> = document.canvases[0]
            .graphics()
            .map(|graphic| graphic.id)
            .collect();
        assert!(ids.len() >= 2);
        let mut session = Session::new(document);
        let before = session.document().clone();
        session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: ids[0],
                name: Some("outer".into()),
            })
            .unwrap();

        let after = session.document();
        let untouched = |document: &Document| {
            document.canvases[0]
                .graphics()
                .find(|graphic| graphic.id == ids[1])
                .unwrap()
                .clone()
        };
        assert!(Arc::ptr_eq(&untouched(&before), &untouched(after)));
    }

    #[test]
    fn a_command_that_changes_nothing_is_not_an_undo_step() {
        let (document, _) = open("features/test.graffle");
        let title = document.canvases[0].name.clone();
        let id = first_graphic(&document);
        let mut session = Session::new(document);

        let report = session
            .apply(&Command::RenameCanvas {
                canvas: 0,
                name: title,
            })
            .unwrap();
        assert!(report.changes.is_empty());
        let report = session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: id,
                name: None,
            })
            .unwrap();
        assert!(report.changes.is_empty());
        assert!(!session.can_undo());
    }

    #[test]
    fn a_new_command_discards_what_was_undone() {
        let (document, _) = open("features/test.graffle");
        let mut session = Session::new(document);
        let rename = |name: &str| Command::RenameCanvas {
            canvas: 0,
            name: name.into(),
        };
        session.apply(&rename("one")).unwrap();
        session.apply(&rename("two")).unwrap();
        assert!(session.undo());
        assert!(session.can_redo());

        session.apply(&rename("three")).unwrap();
        assert!(!session.can_redo());
        assert!(session.undo());
        assert_eq!(session.document().canvases[0].name, "one");
    }

    #[test]
    fn a_command_that_cannot_apply_leaves_the_document_alone() {
        let (document, _) = open("features/test.graffle");
        let mut session = Session::new(document);
        let before = session.document().clone();

        let error = session
            .apply(&Command::RenameCanvas {
                canvas: 4,
                name: "x".into(),
            })
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "there is no canvas 5; the document has 1"
        );

        let error = session
            .apply(&Command::SetName {
                canvas: 0,
                graphic: 9999,
                name: None,
            })
            .unwrap_err();
        assert_eq!(error.to_string(), "there is no graphic #9999 on canvas 1");

        assert!(Arc::ptr_eq(&before, session.document()));
        assert!(!session.can_undo());
    }
}
