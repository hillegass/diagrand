//! Putting down the piece of a stencil that is in hand: what it would do
//! where the pointer is, how it is shown there before it is let go, and
//! how it is put there.
//!
//! A piece in hand is a tool ([`Mode::Place`]): the canvas says where the
//! pointer is ([`Gesture::Place`]) and this says what comes of it. On a
//! shape, a group or a table the piece takes its place; on a line it goes
//! into the line; anywhere else it is put down (the owner's designs, 5
//! December 2026; `Plan/notes/window.md`, "The stencil library"). The
//! panel it is taken from is `stencils.rs`.

use super::*;
use crate::tool::place::Under;
use diagrand_engine::stencil;

impl Win {
    /// How large the piece in hand is, for the canvas, if one is.
    pub(crate) fn placing_size(&self) -> Option<(f64, f64)> {
        self.stencils
            .in_hand
            .as_ref()
            .filter(|_| self.tool == Mode::Place)
            .map(|held| held.size)
    }

    /// The command that puts the piece in hand on the canvas showing with
    /// its top left corner at a place.
    fn placing_change(&self, at: diagrand_model::Point) -> Option<Change> {
        let open = self.open.as_ref()?;
        let held = self
            .stencils
            .in_hand
            .as_ref()
            .filter(|_| self.tool == Mode::Place)?;
        // Put down on a shape, a group or a table, it takes that
        // thing's place (the owner's choice, 5 December 2026: always, with
        // no key to say otherwise, since "I can just drop the second one
        // next to the first and then drag it on top"). "On" is where the
        // pointer is, which is the piece's middle.
        let middle = diagrand_model::Point::new(at.x + held.size.0 / 2.0, at.y + held.size.1 / 2.0);
        let canvas = &open.session.document().canvases[open.canvas];
        // A line as a piece takes nothing's place and goes into nothing.
        let takes_places = self
            .stencils
            .library
            .get(held.key.stencil)
            .and_then(|from| from.document.canvases.get(held.key.canvas))
            .and_then(|canvas| canvas.find(held.key.id))
            .is_some_and(|piece| piece.as_line().is_none());
        // Put down on a line, it goes into the line, which becomes two
        // joined to it (the owner's design, 5 December 2026). A line is
        // thin, so as near as a press on one counts; the nearest the
        // front is taken. Only a piece put down does this, never a shape
        // moved over a line: "It would be annoying if I were just moving
        // a shape around and all the lines kept jumping to it." The tool
        // asks the same of the same place, to know whether to line the
        // piece up with what is round it (`Tool::place_at`).
        let reach = crate::canvas::REACH / self.zoom.max(f64::MIN_POSITIVE);
        Some(match crate::tool::place::under(canvas, middle, reach) {
            Under::Thing(thing) if takes_places => {
                stencil::replace_with(held.clip.clone(), open.canvas, thing)
            }
            Under::Line(line) if takes_places => Change::Insert {
                canvas: open.canvas,
                line,
                clip: held.clip.clone(),
                at: Some(middle),
            },
            _ => stencil::place_clip(held.clip.clone(), open.canvas, at),
        })
    }

    /// What the worker has said of the piece in hand in a thing's place,
    /// if it has been asked of this document, this thing and this piece
    /// and has answered: the bounds that hold the words, or `None` in it
    /// if they fit.
    fn fitted_for(&self, graphic: i64) -> Option<Option<diagrand_model::Rect>> {
        let open = self.open.as_ref()?;
        let held = self.stencils.in_hand.as_ref()?;
        self.stencils
            .fitted
            .as_ref()
            .filter(|fitted| {
                Arc::ptr_eq(&fitted.base, open.session.document())
                    && fitted.graphic == graphic
                    && fitted.key == held.key
            })
            .and_then(|fitted| fitted.answer)
    }

    /// The piece in hand in a thing's place, and made larger for its
    /// words where the worker has said it must be: one command, so that
    /// what is tried and what is done are the same.
    fn with_room(&self, change: Change) -> Change {
        let Change::Replace {
            canvas, graphic, ..
        } = &change
        else {
            return change;
        };
        match self.fitted_for(*graphic) {
            Some(Some(bounds)) => Change::Together(vec![
                change.clone(),
                Change::SetBounds {
                    canvas: *canvas,
                    graphic: *graphic,
                    bounds,
                },
            ]),
            _ => change,
        }
    }

    /// Shows the piece in hand where it would be put, without putting it
    /// there: the paste is tried on a copy of the document, as a drag is.
    ///
    /// **What is shown is what will be there** (the owner, 5 December
    /// 2026: "The preview that the user sees before they drop the shape?
    /// It is a different size than they see after they drop it"). A piece
    /// shown in a thing's place may have to grow for that thing's words,
    /// which only the worker, having the fonts, can say: so it is asked
    /// the first time the piece is shown over a thing, and when it
    /// answers the piece is shown again at the size it will have. Until
    /// then, a moment, it is shown as it would be were the words to fit.
    pub(crate) fn try_in_hand(&mut self, at: diagrand_model::Point) {
        let Some(change) = self.placing_change(at) else {
            self.show_tried(None);
            return;
        };
        let target = match &change {
            Change::Replace { graphic, .. } => Some(*graphic),
            _ => None,
        };
        let known = target.is_some_and(|graphic| self.fitted_for(graphic).is_some());
        let tried = self.open.as_ref().and_then(|open| {
            let mut scratch = Session::new(Document::clone(open.session.document()));
            scratch.apply(&self.with_room(change.clone())).ok()?;
            Some(scratch.document().clone())
        });
        // Asked once for this document, this thing and this piece.
        if let (Some(graphic), false, Some(tried), Some(open), Some(held)) =
            (target, known, &tried, &self.open, &self.stencils.in_hand)
        {
            let asked = self.stencils.fitted.as_ref().is_some_and(|fitted| {
                Arc::ptr_eq(&fitted.base, open.session.document())
                    && fitted.graphic == graphic
                    && fitted.key == held.key
            });
            if asked {
                if let Some(fitted) = &mut self.stencils.fitted {
                    fitted.at = at;
                }
            } else {
                self.stencils.fitted = Some(Fitted {
                    base: open.session.document().clone(),
                    graphic,
                    key: held.key,
                    asked_of: tried.clone(),
                    at,
                    answer: None,
                });
                let request = Request::FitWords {
                    document: Arc::new(Loaded {
                        document: tried.clone(),
                        ..Loaded::clone(&open.loaded)
                    }),
                    canvas: open.canvas,
                    graphic,
                };
                self.send(request);
            }
        }
        self.show_tried(tried);
    }

    /// Puts the piece in hand on the canvas showing, its top left corner
    /// at a place: one step to undo. It is selected, and the selection
    /// tool is back in hand.
    pub(crate) fn place_in_hand(&mut self, at: diagrand_model::Point) {
        let was_trying = self
            .open
            .as_mut()
            .is_some_and(|open| open.tried.take().is_some());
        let Some(change) = self.placing_change(at) else {
            if was_trying {
                self.changed();
            }
            return;
        };
        // In a thing's place, with the room its words want if the worker
        // has said: then it is done as it was shown, at once. If it was
        // put down before the worker answered, it is asked again of the
        // document as it then is, and grown when the answer comes
        // (`words_fit`).
        let replaced = match &change {
            Change::Replace { graphic, .. } => Some(*graphic),
            _ => None,
        };
        let measured = replaced.is_some_and(|graphic| self.fitted_for(graphic).is_some());
        let change = self.with_room(change);
        let into_a_line = matches!(change, Change::Insert { .. });
        match self.carry_out(&change) {
            Some(report) => {
                self.select_made(&report);
                // Of a piece put into a line, the piece: not the line
                // that was made to run on from it.
                if let (true, Some(open)) = (into_a_line, &mut self.open) {
                    let canvas = &open.loaded.document.canvases[open.canvas];
                    open.selection.retain(|id| {
                        canvas
                            .find(*id)
                            .is_some_and(|made| made.as_line().is_none())
                    });
                }
                self.take_tool(Mode::Select);
                self.stencils.fitted = None;
                if let (Some(graphic), false, Some(open)) = (replaced, measured, &self.open) {
                    let request = Request::FitWords {
                        document: open.loaded.clone(),
                        canvas: open.canvas,
                        graphic,
                    };
                    self.send(request);
                }
            }
            // It could not be put there (the layer in hand is locked,
            // say): what was shown of it goes, and it stays in hand.
            None if was_trying => self.changed(),
            None => {}
        }
    }
}

impl Win {
    /// A shape that took another's place has not room for its words: it
    /// is made larger about its middle, as a part of the step that put it
    /// there, so that one undo takes both back. Not if anything has been
    /// done to the document since.
    pub(crate) fn words_fit(
        &mut self,
        of: &Arc<Document>,
        canvas: usize,
        graphic: i64,
        bounds: Option<diagrand_model::Rect>,
    ) {
        // An answer about a piece being shown in a thing's place: kept,
        // and the piece shown again as it will be.
        if let Some(fitted) = &mut self.stencils.fitted
            && Arc::ptr_eq(&fitted.asked_of, of)
            && fitted.graphic == graphic
        {
            fitted.answer = Some(bounds);
            let at = fitted.at;
            let showing = self.tool == Mode::Place
                && self.open.as_ref().is_some_and(|open| open.tried.is_some());
            if showing {
                self.try_in_hand(at);
            }
            return;
        }
        // An answer about a piece that was put down before it was known.
        let (Some(bounds), Some(open)) = (bounds, &mut self.open) else {
            return;
        };
        if !Arc::ptr_eq(open.session.document(), of) {
            return;
        }
        let grown = open.session.amend(&Change::SetBounds {
            canvas,
            graphic,
            bounds,
        });
        if grown.is_ok_and(|report| !report.changes.is_empty()) {
            self.changed();
        }
    }
}
