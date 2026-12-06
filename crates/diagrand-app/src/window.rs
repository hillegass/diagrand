//! One window: showing a document, drawing it, changing it by the engine's
//! commands, and what it does when a command is run or work comes back.

use super::*;

impl Win {
    /// A window with nothing in it.
    pub(crate) fn new(place: usize) -> Self {
        let brand = brands::Brands::standard().shown();
        let (templates, shape) = Templates::of_brand(&brand.brand);
        Self {
            id: WindowId::next(),
            place,
            open: None,
            arrivals: Vec::new(),
            recovered: Vec::new(),
            autosaves: None,
            autosave_due: false,
            autosaved: None,
            untitled: 0,
            recovering: Vec::new(),
            checking: None,
            dismissed: Vec::new(),
            drawing: 0,
            accept_from: 0,
            in_flight: 0,
            again: false,
            work: None,
            waiting: Vec::new(),
            busy: None,
            zoom: 1.0,
            command: (0, ViewCommand::Fit),
            message: None,
            news: None,
            grid: true,
            rulers: true,
            magnets: false,
            smart_guides: true,
            // Closed to begin with: canvases and layers would puzzle
            // someone new to the program (the owner's wish, 3 December
            // 2026). View ▸ Sidebar opens it.
            sidebar: false,
            inspector: true,
            can_paste: false,
            keys: Keys::Commands,
            color_panel: None,
            renaming: None,
            unfolded_layers: std::collections::BTreeSet::new(),
            unfolded_groups: std::collections::BTreeSet::new(),
            row_places: diagrand_ui_kit::RowPlaces::default(),
            search: String::new(),
            align_to_canvas: false,
            space_by: (36.0, 36.0),
            equation_panel: None,
            context_menu: None,
            brand,
            exporting: None,
            new_brand: 0,
            new_sheet: false,
            brand_sheet: None,
            samples: 0,
            previews: 0,
            tab: Tab::Object,
            // The shadow's details seldom matter: its part begins folded,
            // with the checkbox for it beside its title.
            folded: std::collections::BTreeSet::from(["Shadow"]),
            layout: layout::Settings::default(),
            tool: Mode::Select,
            shape,
            tool_kept: false,
            kept_made: (0, Vec::new()),
            templates,
            words: None,
            styles: None,
            swatches_asked: 0,
            stencils: StencilsPanel::new(),
            made: false,
            to_size: false,
            settling: None,
            saving_as: None,
            leaving: None,
            stays: false,
        }
    }

    /// Where on the screen the window is first put. `None` leaves the first
    /// window to the system.
    pub(crate) fn position(&self) -> Option<LogicalPosition<f64>> {
        (self.place > 0).then(|| {
            let step = ((self.place - 1) % CASCADE_LENGTH) as f64 * CASCADE.1;
            LogicalPosition::new(CASCADE.0 + step, CASCADE.0 + step)
        })
    }

    /// Asks for some work.
    pub(crate) fn send(&mut self, request: Request) {
        match &self.work {
            Some(work) => {
                // The worker lasts as long as the window; if it is gone the
                // program is closing.
                let _ = work.send(request);
            }
            None => self.waiting.push(request),
        }
    }

    /// Takes on the worker, and gives it what was asked before it came.
    pub(crate) fn employ(&mut self, work: UnboundedSender<Request>) {
        for request in self.waiting.drain(..) {
            let _ = work.send(request);
        }
        self.work = Some(work);
    }

    /// Shows a document that has been read.
    pub(crate) fn show(&mut self, mut loaded: Loaded) {
        let canvases = loaded.document.canvases.len();
        // The window is to be the size that suits what it now shows.
        self.to_size = true;
        self.redraw();
        let session = Session::new(Document::clone(&loaded.document));
        loaded.document = session.document().clone();
        self.open = Some(Open {
            saved: session.document().clone(),
            session,
            selection: Vec::new(),
            points: Vec::new(),
            colors: colors_of(&loaded.document),
            stale_thumbnails: false,
            tried: None,
            loaded: Arc::new(loaded),
            canvas: 0,
            drawn: vec![None; canvases],
            asked: vec![0; canvases],
        });
        self.message = None;
        self.want_drawing();
    }

    /// The size that suits the document: a window of about twice the
    /// area the system would give, in such proportions that the canvas
    /// showing fits the part of the window the picture has, with the
    /// panels and rulers that are showing left out of the reckoning.
    /// `bar` is whether the menu bar is in the window. `None` with no
    /// document.
    pub(crate) fn fitting_size(&self, bar: bool) -> Option<(f64, f64)> {
        let open = self.open.as_ref()?;
        let canvas = &open.loaded.document.canvases[open.canvas];
        // The page, or for a canvas with no page what is on it.
        let (width, height) = match canvas.size {
            Some(size) if size.width > 0.0 && size.height > 0.0 => (size.width, size.height),
            _ => {
                let mut around: Option<diagrand_model::Rect> = None;
                for graphic in canvas.graphics() {
                    if let Some(bounds) = graphic.bounds() {
                        around = Some(match around {
                            Some(so_far) => so_far.union(&bounds),
                            None => bounds,
                        });
                    }
                }
                match around {
                    Some(around) if around.width > 0.0 && around.height > 0.0 => {
                        (around.width, around.height)
                    }
                    _ => (4.0, 3.0),
                }
            }
        };
        // Not so long or so tall that the window is a ribbon.
        let shape = (width / height).clamp(0.5, 2.4);
        let ruler = if self.rulers { canvas::RULER } else { 0.0 };
        let across = ruler
            + if self.sidebar { SIDEBAR_WIDTH } else { 0.0 }
            + if self.inspector { INSPECTOR_WIDTH } else { 0.0 };
        let down = ruler
            + TOOLBAR_HEIGHT
            + if bar {
                diagrand_ui_kit::BAR_HEIGHT
            } else {
                0.0
            };
        // The picture's part is `shape` times as wide as it is tall, and
        // the whole window has the area wanted: (across + shape * tall) *
        // (down + tall) = area, which is solved for how tall.
        let (a, b, c) = (shape, across + shape * down, across * down - WINDOW_AREA);
        let tall = ((b * b - 4.0 * a * c).sqrt() - b) / (2.0 * a);
        let mut size = (across + shape * tall, down + tall);
        // Kept within bounds, and in shape: if it is too tall it is made
        // narrower as well, and the other way about.
        if size.1 > WINDOW_MOST.1 {
            size = (across + shape * (WINDOW_MOST.1 - down), WINDOW_MOST.1);
        }
        if size.0 > WINDOW_MOST.0 {
            size = (WINDOW_MOST.0, down + (WINDOW_MOST.0 - across) / shape);
        }
        Some((
            size.0.round().max(WINDOW_LEAST.0),
            size.1.round().max(WINDOW_LEAST.1),
        ))
    }

    /// Asks for the canvas that is showing to be drawn, unless it has been
    /// or has been asked for.
    pub(crate) fn want_drawing(&mut self) {
        let drawing = self.drawing;
        let grid = self.grid;
        let Some(open) = &mut self.open else {
            return;
        };
        let canvas = open.canvas;
        let current = matches!(&open.drawn[canvas], Some((number, _)) if *number == drawing);
        if current || open.asked[canvas] == drawing {
            return;
        }
        // During a drag the pointer may move faster than a canvas can be
        // drawn. One drawing is in hand at a time: the next is asked for
        // when it comes back, and is then of wherever the drag has got to.
        if open.tried.is_some() && self.in_flight > 0 {
            self.again = true;
            return;
        }
        self.in_flight += 1;
        open.asked[canvas] = drawing;
        // What is drawn is what is shown: what is being tried, if anything.
        let document = match &open.tried {
            Some(tried) => Arc::new(Loaded {
                document: tried.clone(),
                ..Loaded::clone(&open.loaded)
            }),
            None => open.loaded.clone(),
        };
        let request = Request::Draw {
            document,
            serial: drawing,
            canvas,
            grid,
            // The small pictures of the layers do not change with the
            // grid, only with the document.
            thumbnails: open.drawn[canvas].is_none() || open.stale_thumbnails,
        };
        open.stale_thumbnails = false;
        self.send(request);
    }

    /// Changes the document. Says why if it cannot be done. Returns whether
    /// anything changed.
    pub(crate) fn change(&mut self, change: &Change) -> bool {
        self.carry_out(change).is_some()
    }

    /// Changes the document, and returns what was changed if anything was.
    pub(crate) fn carry_out(&mut self, change: &Change) -> Option<ChangeReport> {
        let open = self.open.as_mut()?;
        match open.session.apply(change) {
            Ok(report) if report.changes.is_empty() => None,
            Ok(report) => {
                self.message = None;
                self.changed();
                Some(report)
            }
            Err(error) => {
                self.message = Some(error.to_string());
                None
            }
        }
    }

    /// What is to be drawn has changed for good: the canvas showing is
    /// drawn again, and no drawing asked for before is of any use.
    pub(crate) fn redraw(&mut self) {
        self.drawing += 1;
        self.accept_from = self.drawing;
    }

    /// The command that does to the document what a gesture asks. `None`
    /// for one that only selects.
    pub(crate) fn command_for(canvas: usize, shape: &str, gesture: Gesture) -> Option<Change> {
        Some(match gesture {
            // What is in hand is the window's to know (`Win::pressed`).
            Gesture::Select(_) | Gesture::ChoosePoints { .. } | Gesture::Place { .. } => {
                return None;
            }
            Gesture::AddMagnet { on, at } => Change::AddMagnet {
                canvas,
                graphic: on,
                at,
            },
            Gesture::MoveMagnet {
                graphic,
                magnet,
                to,
            } => Change::MoveMagnet {
                canvas,
                graphic,
                magnet,
                to,
            },
            Gesture::DeleteMagnet { graphic, magnet } => Change::DeleteMagnet {
                canvas,
                graphic,
                magnet,
            },
            Gesture::AddShape { bounds } => Change::AddShape {
                canvas,
                shape: shape.to_owned(),
                bounds,
                name: None,
                text: None,
            },
            Gesture::AddLine { tail, via, head } => Change::DrawLine {
                canvas,
                tail,
                via,
                head,
            },
            Gesture::SetText {
                graphic,
                text,
                grown,
            } => grow(
                canvas,
                graphic,
                grown,
                Change::Set {
                    canvas,
                    graphics: vec![graphic],
                    property: "text".to_owned(),
                    value: diagrand_engine::properties::Value::Text(text),
                },
            ),
            Gesture::SetRich {
                graphic,
                text,
                grown,
            } => grow(
                canvas,
                graphic,
                grown,
                Change::SetRichText {
                    canvas,
                    graphic,
                    text,
                },
            ),
            Gesture::AddText { at, text, size } => Change::AddRichText {
                canvas,
                at,
                size,
                text,
            },
            Gesture::AddLabel {
                line,
                position,
                text,
                size,
            } => Change::AddLabel {
                canvas,
                line,
                position,
                size,
                text,
            },
            Gesture::Move { graphics, by } => Change::Move {
                canvas,
                graphics,
                by,
            },
            Gesture::Guides {
                vertical,
                horizontal,
            } => Change::SetGuides {
                canvas,
                vertical,
                horizontal,
            },
            Gesture::Copy { graphics, by } => Change::Duplicate {
                canvas,
                graphics,
                by,
            },
            Gesture::Stretch { graphics, from, to } => Change::Stretch {
                canvas,
                graphics,
                from,
                to,
            },
            Gesture::Resize { graphic, bounds } => Change::ResizeByHand {
                canvas,
                graphic,
                bounds,
            },
            Gesture::MovePoint { line, point, to } => Change::MoveLinePoint {
                canvas,
                line,
                point,
                to,
            },
            Gesture::AddPoint { line, at } => Change::AddLinePoint { canvas, line, at },
            Gesture::SetEnd { line, head, to } => Change::SetLineEnd {
                canvas,
                line,
                head,
                to,
            },
            Gesture::SlideLabel { label, position } => Change::Set {
                canvas,
                graphics: vec![label],
                property: "label.position".to_owned(),
                value: diagrand_engine::properties::Value::Number(position),
            },
        })
    }

    /// Takes in news of a press of the pointer on the canvas.
    ///
    /// While something is dragged, the document is shown as the drag would
    /// leave it: the command is tried on a copy, and the canvas drawn from
    /// that. The session is not touched until the pointer is let go, when
    /// the command is carried out once, as one step to undo.
    pub(crate) fn pressed(&mut self, report: Report) {
        // A press on the canvas puts the panel of styles away.
        self.styles = None;
        // A piece of a stencil in hand, shown where it would be put, or
        // put there: the window knows which piece (`stencils.rs`).
        match &report {
            Report::Trying(Some(Gesture::Place { at })) => return self.try_in_hand(*at),
            Report::Done(Gesture::Place { at }) => return self.place_in_hand(*at),
            _ => {}
        }
        let shape = self.shape;
        // What a tool draws is made in its style.
        let templates = self.templates.clone();
        let Some(open) = &mut self.open else {
            return;
        };
        let canvas = open.canvas;
        match report {
            Report::Done(Gesture::Select(graphics)) => {
                // Something chosen is what the inspector is then about: on
                // the Canvas tab it turns to Object, and the Properties tab,
                // which is about what is chosen too, stays.
                if !graphics.is_empty() && self.tab == Tab::Canvas {
                    self.tab = Tab::Object;
                }
                // The layers of what is chosen are unfolded in the sidebar,
                // so that its rows are there to be marked (the owner's
                // wish, 4 December 2026).
                let on = &open.loaded.document.canvases[canvas];
                for (index, layer) in on.layers.iter().enumerate() {
                    if layer
                        .graphics
                        .iter()
                        .any(|top| graphics.iter().any(|id| top.id == *id || top.contains(*id)))
                    {
                        self.unfolded_layers.insert(index);
                    }
                }
                open.selection = graphics;
                open.points.clear();
            }
            // Points of a line chosen: the line is what is selected.
            Report::Done(Gesture::ChoosePoints { line, points }) => {
                open.selection = vec![line];
                open.points = points;
            }
            Report::Done(gesture) => {
                let was_trying = open.tried.take().is_some();
                // What was drawn is selected after; so is a copy dragged
                // away, in place of what it is a copy of.
                let drew = matches!(
                    gesture,
                    Gesture::AddShape { .. }
                        | Gesture::AddLine { .. }
                        | Gesture::AddText { .. }
                        | Gesture::AddLabel { .. }
                        | Gesture::AddMagnet { .. }
                        | Gesture::Copy { .. }
                );
                // Words typed with the text tool: it is put down after.
                let wrote = matches!(gesture, Gesture::SetText { .. } | Gesture::SetRich { .. });
                // A point dragged is chosen, if it was not.
                let dragged_point = match &gesture {
                    Gesture::MovePoint { line, point, .. } => Some((*line, *point)),
                    _ => None,
                };
                // The words of an equation are its LaTeX, which the editor
                // measured as it was typed; its box is the engine's to
                // size, by what is drawn.
                let is_equation = |id: i64| {
                    open.session.document().canvases[canvas]
                        .find(id)
                        .and_then(diagrand_model::Graphic::as_shape)
                        .is_some_and(|shape| shape.equation)
                };
                let gesture = match gesture {
                    Gesture::SetText { graphic, text, .. } if is_equation(graphic) => {
                        Gesture::SetText {
                            graphic,
                            text,
                            grown: None,
                        }
                    }
                    Gesture::SetRich { graphic, text, .. } if is_equation(graphic) => {
                        Gesture::SetRich {
                            graphic,
                            text,
                            grown: None,
                        }
                    }
                    gesture => gesture,
                };
                let report = Self::command_for(canvas, shape, gesture)
                    .map(|change| templates.styled(change))
                    .and_then(|change| self.carry_out(&change));
                match report {
                    // What was drawn is selected, and the tool that drew it
                    // is put down: the next press chooses and moves.
                    Some(report) if drew => {
                        let made: Vec<i64> = report
                            .changes
                            .iter()
                            .filter(|change| change.property == "created")
                            .filter_map(|change| change.graphic)
                            .collect();
                        if self.tool_kept && self.kept_made.0 == canvas {
                            self.kept_made.1.extend(&made);
                        }
                        // A magnet given to a shape makes nothing to select;
                        // nor, until it is put down, does a kept tool.
                        if let Some(open) = &mut self.open
                            && !made.is_empty()
                            && !self.tool_kept
                        {
                            open.selection = made;
                        }
                        self.put_down_tool();
                    }
                    Some(_) => {}
                    // Nothing came of it: show the document as it is.
                    None if was_trying => self.changed(),
                    None => {}
                }
                if wrote && self.tool == Mode::Text {
                    self.put_down_tool();
                }
                if let (Some((line, point)), Some(open)) = (dragged_point, &mut self.open)
                    && !open.points.contains(&point)
                {
                    open.selection = vec![line];
                    open.points = vec![point];
                }
            }
            // Words are being typed on the canvas, or no longer are. (If
            // the keys have gone on to a field meanwhile, they stay its.)
            Report::Context(at) => self.context_menu = Some((at, false, ContextOf::Drawing)),
            Report::Equation { graphic, place } => {
                self.equation_panel(EquationDo::Open(graphic, place));
            }
            Report::Typing(true) => self.keys = Keys::Canvas,
            Report::Typing(false) => {
                self.words = None;
                if self.keys == Keys::Canvas {
                    self.keys = Keys::Commands;
                }
            }
            Report::Words {
                on,
                text,
                selection,
                typing,
            } => {
                self.words = Some(Words {
                    on,
                    text,
                    selection,
                    typing: typing.map(|style| *style),
                });
            }
            Report::Trying(gesture) => {
                let base = open.session.document().clone();
                let tried = gesture
                    .and_then(|gesture| Self::command_for(canvas, shape, gesture))
                    .map(|change| templates.styled(change))
                    .and_then(|change| {
                        let mut scratch = Session::new(Document::clone(&base));
                        scratch.apply(&change).ok()?;
                        Some(scratch.document().clone())
                    });
                self.show_tried(tried);
            }
        }
    }

    /// Takes in the document as the session now has it: after a change, an
    /// undo or a redo. What is showing is drawn again.
    pub(crate) fn changed(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        let document = open.session.document().clone();
        open.loaded = Arc::new(Loaded {
            document,
            ..Loaded::clone(&open.loaded)
        });
        // A canvas may have been added or taken away: then no drawing
        // that was kept is of the canvas it was kept for.
        let canvases = open.loaded.document.canvases.len();
        if open.drawn.len() != canvases {
            open.drawn = vec![None; canvases];
            open.asked = vec![0; canvases];
            open.canvas = open.canvas.min(canvases - 1);
            open.selection.clear();
        }
        // What is selected may be gone, or on a layer that has been
        // hidden or locked, where nothing can be selected.
        let canvas = &open.loaded.document.canvases[open.canvas];
        let within_reach: Vec<i64> = canvas
            .layers
            .iter()
            .filter(|layer| layer.visible && !layer.locked)
            .flat_map(|layer| &layer.graphics)
            .map(|graphic| graphic.id)
            .collect();
        open.selection.retain(|id| within_reach.contains(id));
        // The points chosen are kept while they are still points between
        // the ends of the one line selected.
        let between = match open.selection.as_slice() {
            [line] => canvas
                .find(*line)
                .and_then(diagrand_model::Graphic::as_line)
                .map_or(0, |line| line.points.len().saturating_sub(1)),
            _ => 0,
        };
        open.points.retain(|point| (1..between).contains(point));
        open.colors = colors_of(&open.loaded.document);
        open.stale_thumbnails = true;
        open.tried = None;
        self.redraw();
        self.want_drawing();
        self.autosave_soon();
        self.check_again();
    }

    /// Asks the worker to look again for what is wrong on the canvas
    /// showing, if the panel that shows it is open.
    pub(crate) fn check_again(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        let Some(checking) = &mut self.checking else {
            return;
        };
        checking.asked += 1;
        let request = Request::Check {
            document: open.loaded.clone(),
            canvas: open.canvas,
            serial: checking.asked,
        };
        self.send(request);
    }

    /// Does something with the panel of what is found wrong.
    pub(crate) fn checks(&mut self, what: CheckDo) {
        let finding = |win: &Win, at: usize| {
            win.checking
                .as_ref()
                .and_then(|checking| checking.findings.get(at))
                .cloned()
        };
        match what {
            CheckDo::Toggle => {
                if self.checking.take().is_none() && self.open.is_some() {
                    self.checking = Some(Checking {
                        findings: Vec::new(),
                        asked: 0,
                        shown: 0,
                    });
                    self.check_again();
                }
            }
            CheckDo::Show(at) => {
                let (Some(finding), Some(open)) = (finding(self, at), &self.open) else {
                    return;
                };
                let canvas = &open.loaded.document.canvases[open.canvas];
                let extent = finding
                    .graphics
                    .iter()
                    .filter_map(|id| canvas.find(*id))
                    .filter_map(|graphic| {
                        diagrand_geom::Frame::of(graphic)
                            .map(|frame| frame.extent())
                            .or_else(|| graphic.bounds())
                    })
                    .reduce(|all, one| all.union(&one));
                self.pressed(Report::Done(Gesture::Select(finding.graphics.clone())));
                if let Some(extent) = extent {
                    self.ask(ViewCommand::Reveal(kurbo::Rect::from(extent)));
                }
            }
            CheckDo::Fix(at) => {
                let (Some(finding), Some(open)) = (finding(self, at), &self.open) else {
                    return;
                };
                let canvas = &open.loaded.document.canvases[open.canvas];
                let commands = finding
                    .fix
                    .as_deref()
                    .and_then(|fix| diagrand_engine::check::fix_commands(fix, canvas, open.canvas));
                if let Some(commands) = commands {
                    self.change(&Change::Together(commands));
                }
            }
            CheckDo::Dismiss(at) => {
                let Some(finding) = finding(self, at) else {
                    return;
                };
                let canvas = self.open.as_ref().map_or(0, |open| open.canvas);
                self.dismissed
                    .push((finding.check, canvas, finding.graphics.clone()));
                if let Some(checking) = &mut self.checking {
                    checking.findings.remove(at);
                }
            }
        }
    }

    /// Opens a document read from a copy left over, as one with changes
    /// not yet saved, and keeps a copy of it again soon.
    pub(crate) fn show_recovered(&mut self, loaded: Loaded) {
        self.show(loaded);
        if let Some(open) = &mut self.open {
            // What its file holds is not known: it is to be saved.
            open.saved = Arc::new(Document::new());
        }
        self.autosave_soon();
    }

    /// After a change: a copy of the document is to be kept in a while, if
    /// it has changes not saved and none is already waited for; one with
    /// none needs none, and loses any it had.
    pub(crate) fn autosave_soon(&mut self) {
        if !self.open.as_ref().is_some_and(Open::edited) {
            self.forget_autosave();
            return;
        }
        if self.autosaves.is_none() || self.autosave_due {
            return;
        }
        self.autosave_due = true;
        self.send(Request::Wait(autosave::AFTER));
    }

    /// The time is up: keep a copy of the document as it now stands, if it
    /// still has changes not saved.
    pub(crate) fn autosave_now(&mut self) {
        self.autosave_due = false;
        let (Some(autosaves), Some(open)) = (&self.autosaves, &self.open) else {
            return;
        };
        if !open.edited() {
            return;
        }
        if self.untitled == 0 {
            self.untitled = autosave::Autosaves::untitled_number();
        }
        let original = open.loaded.path.clone();
        let copy = autosaves.copy_for(original.as_deref(), self.untitled);
        let note = autosaves.note(original.as_deref(), &open.loaded.name);
        let document = open.loaded.clone();
        // Saved somewhere else since, its copy has another name.
        if let Some(before) = self.autosaved.take()
            && before != copy
        {
            autosave::forget(&before);
        }
        self.autosaved = Some(copy.clone());
        self.send(Request::Autosave {
            document,
            copy,
            note,
        });
    }

    /// Takes away the copy kept of the document, if one is.
    pub(crate) fn forget_autosave(&mut self) {
        if let Some(copy) = self.autosaved.take() {
            autosave::forget(&copy);
        }
    }

    /// Does something with the copies left over that the sheet offers.
    pub(crate) fn recover(&mut self, what: RecoverDo) {
        let open = |win: &mut Win, at: usize| {
            if at < win.recovering.len() {
                let left = win.recovering.remove(at);
                win.send(Request::Recover(left));
            }
        };
        let discard = |win: &mut Win, at: usize| {
            if at < win.recovering.len() {
                autosave::forget(&win.recovering.remove(at).copy);
            }
        };
        match what {
            RecoverDo::Open(at) => open(self, at),
            RecoverDo::Discard(at) => discard(self, at),
            RecoverDo::OpenAll => {
                while !self.recovering.is_empty() {
                    open(self, 0);
                }
            }
            RecoverDo::DiscardAll => {
                while !self.recovering.is_empty() {
                    discard(self, 0);
                }
            }
            RecoverDo::Later => self.recovering.clear(),
        }
    }

    pub(crate) fn ask(&mut self, command: ViewCommand) {
        self.command = (self.command.0 + 1, command);
    }

    pub(crate) fn turn_to(&mut self, canvas: usize) {
        if let Some(open) = &mut self.open
            && canvas < open.drawn.len()
            && canvas != open.canvas
        {
            open.canvas = canvas;
            // A selection is of one canvas, and so are the layers unfolded
            // in the sidebar, by their places.
            open.selection.clear();
            self.unfolded_layers.clear();
            self.unfolded_groups.clear();
            self.want_drawing();
            self.check_again();
        }
    }

    /// What the tool in hand would draw in the style of a graphic, with the
    /// outline the shape tool draws.
    fn sample(&self, graphic: &Graphic) -> Option<Arc<Graphic>> {
        let mut made = self.templates.like(self.tool, graphic)?;
        if let GraphicKind::Shape(shape) = &mut made.kind
            && self.tool == Mode::Shape
        {
            shape.shape = match graphic.as_shape() {
                Some(other) if other.label_of.is_none() => other.shape.clone(),
                _ => self.shape.to_owned(),
            };
        }
        Some(Arc::new(made))
    }

    /// Opens the panel of styles for the drawing tool in hand, and asks for
    /// small pictures of them.
    pub(crate) fn show_styles(&mut self) {
        let (Some(template), Some(open)) = (self.template(), &self.open) else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let mut current = Graphic::clone(template);
        if let GraphicKind::Shape(shape) = &mut current.kind
            && self.tool == Mode::Shape
        {
            shape.shape = self.shape.to_owned();
        }
        let on_canvas = Templates::on_canvas(self.tool, canvas);
        let more = on_canvas.len().saturating_sub(MOST_STYLES);
        let mut samples = vec![Arc::new(current.clone())];
        // The brand's first (the owner's design, 3 December 2026).
        let mut brand = Vec::new();
        for (at, sample) in Templates::brand_styles(self.tool, &self.brand.brand) {
            let mut sample = Graphic::clone(&sample);
            if let GraphicKind::Shape(shape) = &mut sample.kind
                && !self.brand.brand.styles[at]
                    .settings
                    .iter()
                    .any(|(name, _)| name == "shape")
            {
                shape.shape = self.shape.to_owned();
            }
            let said = Templates::describe(self.tool, &sample);
            brand.push((at, format!("{}: {said}", self.brand.brand.styles[at].name)));
            samples.push(Arc::new(sample));
        }
        let mut choices = Vec::new();
        for graphic in on_canvas.iter().take(MOST_STYLES) {
            if let Some(sample) = self.sample(graphic) {
                choices.push((graphic.id, Templates::describe(self.tool, &sample)));
                samples.push(sample);
            }
        }
        self.swatches_asked += 1;
        let serial = self.swatches_asked;
        let document = open.loaded.clone();
        self.styles = Some(StylesPanel {
            current: Templates::describe(self.tool, &current),
            brand,
            choices,
            more,
            pictures: Vec::new(),
            serial,
            pressed_inside: false,
        });
        self.send(Request::Swatches {
            document,
            graphics: samples,
            serial,
        });
    }

    /// Takes up a tool, for one use.
    pub(crate) fn take_tool(&mut self, tool: Mode) {
        // A kept tool selects nothing it makes until it is put down, as in
        // OmniGraffle (the owner found the inspector giving a fill to the
        // tool's style and not to the shape just drawn, 3 December 2026);
        // put down for any other tool, it selects all it made.
        let (on, made) = std::mem::take(&mut self.kept_made);
        if self.tool_kept
            && tool != self.tool
            && let Some(open) = &mut self.open
            && open.canvas == on
        {
            let there = &open.loaded.document.canvases[on];
            let made: Vec<i64> = made
                .into_iter()
                .filter(|id| there.find(*id).is_some())
                .collect();
            if !made.is_empty() {
                open.selection = made;
            }
        }
        self.tool = tool;
        self.tool_kept = false;
        // Another tool taken lets go of a piece of a stencil in hand.
        if tool != Mode::Place {
            self.stencils.in_hand = None;
            self.stencils.fitted = None;
        }
        // A line being drawn a point at a time is given up, and with it
        // what was shown of it; and so is a piece shown where it would be
        // put. The canvas is drawn again as it is, at once: asked for
        // here, since nothing else may happen to ask for it (the owner
        // pressed Escape with a piece shown in a shape's place, and the
        // piece went on showing there: 5 December 2026).
        if let Some(open) = &mut self.open
            && open.tried.take().is_some()
        {
            self.redraw();
            self.want_drawing();
        }
        // A drawing tool's style is shown in the inspector. (A piece of
        // a stencil in hand has none, and its panel stays.)
        if !matches!(tool, Mode::Select | Mode::Place) {
            self.tab = Tab::Object;
        }
    }

    /// Puts down the tool that has just been used, and takes up the
    /// selection tool again, unless the tool is kept.
    pub(crate) fn put_down_tool(&mut self) {
        if !self.tool_kept {
            self.tool = Mode::Select;
        }
    }

    /// Asks whether the document's changes are to be saved before the
    /// window closes, unless that is being asked already.
    /// The question is shown in the window itself (`question_sheet`), not
    /// in a dialog of the system's: on Linux that needed another program,
    /// and where it was missing the window could not be closed.
    pub(crate) fn ask_before_leaving(&mut self) {
        if self.open.is_some() && self.leaving.is_none() {
            self.leaving = Some(Leaving::Asked);
        }
    }

    /// Whether the window is asking if its changes are to be saved, and
    /// waiting for the answer.
    pub(crate) fn asking(&self) -> bool {
        self.leaving == Some(Leaving::Asked)
    }

    /// The sheet up in the window, if one is: the export sheet, the
    /// question before it closes, or the choice of a new document's brand.
    /// While one is up, nothing else in the window is done.
    pub(crate) fn sheet(&self) -> Option<Sheet> {
        if !self.recovering.is_empty() {
            Some(Sheet::Recover)
        } else if self.exporting.is_some() {
            Some(Sheet::Export)
        } else if self.asking() {
            Some(Sheet::Question)
        } else if self.new_sheet {
            Some(Sheet::NewDocument)
        } else if self.brand_sheet.is_some() {
            Some(Sheet::Brands)
        } else if self.stencils.adding.is_some() {
            Some(Sheet::AddToStencil)
        } else if self.stencils.deleting.is_some() {
            Some(Sheet::DeleteStencil)
        } else {
            None
        }
    }

    /// Where Light is among the brands, which a new document is made in
    /// unless another is chosen: the first, if none is called so.
    pub(crate) fn light(&self) -> usize {
        self.brand
            .names
            .iter()
            .position(|name| name == "Light")
            .unwrap_or(0)
    }

    /// Does what a menu, a key or a button asked.
    pub(crate) fn run(&mut self, command: Command) {
        // While a sheet is up, it is all there is to do.
        if let Some(sheet) = self.sheet()
            && !sheet.takes(&command)
        {
            return;
        }
        // Anything else done closes the menu of the second button, and a
        // press anywhere but on it.
        match command {
            Command::ContextMenu { inside: Some(true) } => {
                if let Some((_, pressed, _)) = &mut self.context_menu {
                    *pressed = true;
                }
                return;
            }
            Command::ContextMenu {
                inside: Some(false),
            } => {
                if let Some((_, pressed, _)) = &mut self.context_menu
                    && !std::mem::take(pressed)
                {
                    self.context_menu = None;
                }
                return;
            }
            Command::ContextMenu { inside: None } => {
                self.context_menu = None;
                return;
            }
            _ => self.context_menu = None,
        }
        // Anything else done closes the panel a color is chosen in,
        // keeping the color.
        if !matches!(command, Command::ColorPanel(_)) {
            self.finish_color(true);
        }
        // So with the panel an equation is edited in, keeping the words.
        if !matches!(command, Command::EquationPanel(_)) {
            self.finish_equation(true);
        }
        // Anything else done puts the panel of styles away.
        if !matches!(
            command,
            Command::Styles
                | Command::TakeStyle(_)
                | Command::TakeBrandStyle(_)
                | Command::StylesPress { .. }
        ) {
            self.styles = None;
        }
        match command {
            // The program's affair, not a window's (`App::run`).
            Command::Quit
            | Command::Cut
            | Command::Copy
            | Command::Paste
            | Command::Brand(_)
            | Command::Brands(_)
            | Command::Close
            | Command::Answer(_) => {}
            // A tool chosen is for one use, unless it is then kept.
            Command::Select => self.take_tool(Mode::Select),
            Command::DrawShape(shape) => {
                self.take_tool(Mode::Shape);
                self.shape = shape;
            }
            Command::DrawLine => self.take_tool(Mode::Line),
            Command::WriteText => self.take_tool(Mode::Text),
            Command::PlaceMagnets => self.take_tool(Mode::Magnet),
            Command::Styles => {
                if self.styles.take().is_none() {
                    self.show_styles();
                }
            }
            // The panel hears a press on itself first, then the layer round
            // it hears the same press: only one that was not on the panel
            // puts it away.
            Command::StylesPress { inside } => {
                if let Some(panel) = &mut self.styles {
                    if inside {
                        panel.pressed_inside = true;
                    } else if !std::mem::take(&mut panel.pressed_inside) {
                        self.styles = None;
                    }
                }
            }
            Command::TakeStyle(id) => {
                self.styles = None;
                let Some(open) = &self.open else {
                    return;
                };
                let Some(graphic) = open.loaded.document.canvases[open.canvas].find(id) else {
                    return;
                };
                let graphic = graphic.clone();
                self.templates.take(self.tool, &graphic);
                // For the shape tool, its outline too, if it is one the
                // tool draws.
                if self.tool == Mode::Shape
                    && let Some(shape) = graphic.as_shape()
                    && let Some((_, outline)) =
                        SHAPES.iter().find(|(_, outline)| *outline == shape.shape)
                {
                    self.shape = outline;
                }
            }
            Command::TakeBrandStyle(index) => {
                self.styles = None;
                let brand = self.brand.brand.clone();
                if let Some(outline) = self.templates.take_brand(self.tool, &brand, index)
                    && let Some((_, drawn)) = SHAPES.iter().find(|(_, drawn)| **drawn == outline)
                    && self.tool == Mode::Shape
                {
                    self.shape = drawn;
                }
            }
            Command::Format(format) => self.format(format),
            Command::ApplyBrandStyle(index) => self.apply_brand_style(index),
            Command::KeepTool => {
                self.tool_kept = true;
                let on = self.open.as_ref().map_or(0, |open| open.canvas);
                self.kept_made = (on, Vec::new());
            }
            Command::Open => {
                let dialog = rfd::AsyncFileDialog::new()
                    .set_title("Open a document")
                    .add_filter("OmniGraffle documents", &DOCUMENT_KINDS)
                    .pick_file();
                self.send(Request::Choose(
                    Purpose::Open,
                    Box::pin(async move { dialog.await.map(|file| file.path().to_owned()) }),
                ));
            }
            // The sheet goes up: what is to be exported is chosen there,
            // with a picture of what it will be, before anything is asked
            // about where.
            Command::Export => {
                if let Some(open) = &self.open {
                    self.exporting = Some(ExportSheet {
                        how: Exporting::default(),
                        page: open.canvas,
                        preview: None,
                        asked: 0,
                    });
                    self.preview();
                }
            }
            Command::Exporting(what) => {
                let (Some(sheet), Some(open)) = (&mut self.exporting, &self.open) else {
                    return;
                };
                let canvases = open.loaded.document.canvases.len();
                match what {
                    ExportDo::As(format) => sheet.how.format = format,
                    ExportDo::Scale(scale) => sheet.how.scale = scale,
                    ExportDo::Transparent(transparent) => sheet.how.transparent = transparent,
                    ExportDo::NonPrinting(drawn) => sheet.how.non_printing = drawn,
                    ExportDo::Whole(whole) => {
                        sheet.how.whole = whole;
                        sheet.how.selected = false;
                        // One canvas alone is the one showing.
                        sheet.page = open.canvas;
                    }
                    ExportDo::Selection => {
                        sheet.how.whole = false;
                        sheet.how.selected = true;
                        sheet.page = open.canvas;
                    }
                    ExportDo::Paged(paged) => sheet.how.paged = paged,
                    ExportDo::Turn(by) => {
                        let last = canvases.saturating_sub(1);
                        sheet.page = sheet.page.saturating_add_signed(by).min(last);
                    }
                    ExportDo::Cancel => {
                        self.exporting = None;
                        return;
                    }
                    ExportDo::Go => {
                        let stem = Path::new(&open.loaded.name)
                            .file_stem()
                            .map(|stem| stem.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "diagram".into());
                        let extension = sheet.how.format.extension();
                        // A canvas to a file means a folder to hold them,
                        // which is what is then named.
                        let folder = sheet.how.makes_folder(canvases);
                        let dialog = rfd::AsyncFileDialog::new();
                        let dialog = if folder {
                            dialog
                                .set_title("Export every canvas into a folder")
                                .set_file_name(stem)
                        } else {
                            dialog
                                .set_title("Export")
                                .set_file_name(format!("{stem}.{extension}"))
                                .add_filter("Picture", &[extension])
                        };
                        let dialog = dialog.save_file();
                        self.send(Request::Choose(
                            Purpose::Export,
                            Box::pin(async move {
                                let path = dialog.await?.path().to_owned();
                                Some(if folder {
                                    path
                                } else {
                                    crate::work::ending_in(path, extension)
                                })
                            }),
                        ));
                        return;
                    }
                }
                // What it shows is what would now be exported.
                self.preview();
            }
            Command::ZoomIn => self.ask(ViewCommand::ZoomBy(ZOOM_STEP)),
            Command::ZoomOut => self.ask(ViewCommand::ZoomBy(1.0 / ZOOM_STEP)),
            Command::ActualSize => self.ask(ViewCommand::ActualSize),
            Command::Fit => self.ask(ViewCommand::Fit),
            Command::Pan(across, down) => {
                self.ask(ViewCommand::PanBy(Vec2::new(across, down) * LINE));
            }
            Command::Arrow { across, down, long } => {
                let Some(open) = &self.open else {
                    return;
                };
                if open.selection.is_empty() {
                    let steps = if long { LONG_STEP } else { 1.0 };
                    return self.run(Command::Pan(across * steps, down * steps));
                }
                let (canvas, graphics) = (open.canvas, self.chosen());
                if !graphics.is_empty() {
                    let far = if long { NUDGE.1 } else { NUDGE.0 };
                    self.change(&Change::Move {
                        canvas,
                        graphics,
                        by: Vec2::new(across, down) * far,
                    });
                }
            }
            Command::SelectAll if self.words.is_some() => {
                self.ask(ViewCommand::Clip(WordsClip::SelectAll));
            }
            Command::SelectAll => {
                if let Some(open) = &mut self.open {
                    // Front to back by layer, back to front within one:
                    // all that shows and is not locked.
                    let canvas = &open.loaded.document.canvases[open.canvas];
                    open.selection = canvas
                        .layers
                        .iter()
                        .rev()
                        .filter(|layer| layer.visible && !layer.locked)
                        .flat_map(|layer| &layer.graphics)
                        .filter(|graphic| !graphic.locked)
                        .map(|graphic| graphic.id)
                        .collect();
                    self.take_tool(Mode::Select);
                }
            }
            Command::Duplicate
            | Command::Order(_)
            | Command::Group
            | Command::Ungroup
            | Command::Swap
            | Command::Align(_)
            | Command::Distribute(_)
            | Command::SpaceBy(_)
            | Command::SameSize(_)
            | Command::SameSizeBoth
            | Command::AlignToGrid => self.arrange(command),
            Command::NaturalSize => self.ask_natural_sizes(),
            Command::Turn(by) => self.turn(by),
            Command::Flip(axis) => self.flip(axis),
            Command::Lock(on) => self.lock(on),
            Command::Grid => {
                self.grid = !self.grid;
                // Every canvas is now drawn wrongly; each is drawn again
                // when it is next shown.
                self.redraw();
                self.want_drawing();
            }
            Command::Rulers => self.rulers = !self.rulers,
            Command::Magnets => self.magnets = !self.magnets,
            Command::SmartGuides => self.smart_guides = !self.smart_guides,
            Command::Sidebar => self.sidebar = !self.sidebar,
            Command::Inspector => self.inspector = !self.inspector,
            Command::InspectorTab(tab) => {
                if self.inspector && self.tab == tab {
                    self.inspector = false;
                } else {
                    self.inspector = true;
                    self.tab = tab;
                }
                // The library is read again each time it is opened, so
                // that a stencil saved since is there.
                if self.inspector && self.tab == Tab::Stencils {
                    self.ask_for_library();
                }
            }
            Command::Stencils(what) => self.stencils(what),
            Command::Fold(title) => {
                if !self.folded.remove(title) {
                    self.folded.insert(title);
                }
            }
            Command::LayoutWay(direction) => self.layout.direction = direction,
            Command::SetCanvas(to) => {
                if let Some(open) = &self.open {
                    let canvas = open.canvas;
                    self.change(&Change::SetCanvas { canvas, to });
                }
            }
            Command::LayOut => {
                if let Some(open) = &self.open {
                    // Two or more things selected are laid out by
                    // themselves; with less, there is nothing to lay out
                    // but everything.
                    let chosen = self.chosen();
                    let change = Change::Layout {
                        canvas: open.canvas,
                        graphics: if chosen.len() >= 2 {
                            chosen
                        } else {
                            Vec::new()
                        },
                        settings: self.layout,
                    };
                    self.change(&change);
                }
            }
            Command::AddLayer(_)
            | Command::DeleteLayer(_)
            | Command::AddCanvas
            | Command::DeleteCanvas
            | Command::DeleteCanvasAt(_)
            | Command::Layer(..)
            | Command::MoveToLayer(_) => self.layers(command),
            // Dealt with above.
            Command::ContextMenu { .. } => {}
            Command::ColorPanel(what) => self.color_panel(what),
            Command::EquationPanel(what) => self.equation_panel(what),
            Command::Picture(what) => self.picture(what),
            Command::Reverse => self.reverse(),
            // The points chosen of a line are each stepped from where it is.
            Command::StepTyped(name, by)
                if matches!(
                    WindowSetting::of(name),
                    Some(WindowSetting::PointX | WindowSetting::PointY)
                ) =>
            {
                let by = if WindowSetting::of(name) == Some(WindowSetting::PointX) {
                    diagrand_model::Vec2::new(by, 0.0)
                } else {
                    diagrand_model::Vec2::new(0.0, by)
                };
                self.move_points(|at| at + by);
            }
            Command::StepTyped(name, by) => {
                if let Some(now) = self.typed_number(name) {
                    let stepped = (now + by).max(0.0);
                    self.set_as_typed(name, &format!("{stepped}"));
                }
            }
            Command::Set(name, setting) => self.set(name, setting),
            Command::Canvas(canvas) => self.turn_to(canvas),
            // Begun in `App::run`, which asks for the field to have the keys.
            Command::Rename(what) => self.renaming = Some(what),
            // What was typed is dropped before the field goes, so that its
            // losing the keys gives nothing.
            // The canvas showing stays: the menu is beside the name pressed.
            Command::SidebarMenu { about, at } => {
                self.context_menu = Some((at, false, about));
            }
            // As the second button on the canvas: what was chosen already
            // stays so, and anything else is chosen in its place.
            Command::ObjectMenu { graphic, at } => {
                if !self.selected().contains(&graphic) {
                    self.pick(graphic, false);
                }
                if self.selected().contains(&graphic) {
                    self.context_menu = Some((at, false, ContextOf::Drawing));
                }
            }
            Command::AddGuide { upright } => self.add_guide(upright),
            Command::DeleteGuide { upright, index } => self.change_guide(upright, index, None),
            Command::DropRow(dropped) => self.drop_row(dropped),
            Command::DismissMessage => self.message = None,
            Command::AlignTo(canvas) => self.align_to_canvas = canvas,
            Command::AlignAs(along) => {
                if self.align_to_canvas {
                    if let Some(open) = &self.open {
                        let change = Change::AlignToCanvas {
                            canvas: open.canvas,
                            graphics: self.chosen(),
                            along,
                        };
                        self.change(&change);
                    }
                } else {
                    self.arrange(Command::Align(along));
                }
            }
            Command::FoldGroup(group) => {
                if !self.unfolded_groups.remove(&group) {
                    self.unfolded_groups.insert(group);
                }
            }
            Command::FoldLayer(layer) => {
                if !self.unfolded_layers.remove(&layer) {
                    self.unfolded_layers.insert(layer);
                }
            }
            Command::Pick { graphic, adding } => self.pick(graphic, adding),
            Command::CancelRename => {
                if let Some(what) = self.renaming.take()
                    && matches!(&self.keys, Keys::Field(field) if field.name == what.field())
                {
                    self.keys = Keys::Commands;
                }
            }
            Command::PreviousCanvas => {
                if let Some(open) = &self.open {
                    self.turn_to(open.canvas.saturating_sub(1));
                }
            }
            Command::NextCanvas => {
                if let Some(open) = &self.open {
                    self.turn_to(open.canvas + 1);
                }
            }
            Command::Save => {
                let Some(open) = &self.open else {
                    return;
                };
                if open.loaded.path.is_none() {
                    // It has never been saved: where is it to go?
                    return self.run(Command::SaveAs);
                }
                // A package, a folder, is not written on Linux (the owner's
                // decision, 4 December 2026): it is saved as one file,
                // somewhere asked for, and the folder left as it was.
                if cfg!(target_os = "linux")
                    && open.loaded.file.form.container
                        == diagrand_format::graffle::Container::Package
                {
                    self.news =
                        Some("a package is saved as one file on Linux: say where".to_owned());
                    return self.run(Command::SaveAs);
                }
                if open.edited() {
                    let request = Request::Save {
                        document: open.loaded.clone(),
                    };
                    self.busy = Some("saving");
                    self.send(request);
                }
            }
            Command::SaveAs => {
                if let Some(open) = &self.open {
                    // The system's dialog asks, and the answer comes back
                    // as a place chosen (`heard`).
                    // A document with no file yet is named for a
                    // document, unless its name says what it is already:
                    // a copy of a stencil does (`StencilDo::EditCopy`),
                    // and is offered a place among a person's own
                    // stencils.
                    let is_kind = |name: &str, kind: &str| {
                        Path::new(name)
                            .extension()
                            .is_some_and(|ending| ending.eq_ignore_ascii_case(kind))
                    };
                    let name = &open.loaded.name;
                    let suggested = match &open.loaded.path {
                        Some(_) => name.clone(),
                        None if DOCUMENT_KINDS.iter().any(|kind| is_kind(name, kind)) => {
                            name.clone()
                        }
                        None => format!("{name}.graffle"),
                    };
                    let folder = (open.loaded.path.is_none()
                        && is_kind(name, diagrand_engine::stencil::KIND))
                    .then(|| self.stencils.folder.clone())
                    .flatten();
                    self.send(Request::AskWhere(suggested, folder));
                }
            }
            Command::Recover(what) => self.recover(what),
            Command::Checks(what) => self.checks(what),
            // The program's affair: it may need another window.
            Command::New
            | Command::NewExample
            | Command::NewDoc(_)
            | Command::MakeBrand
            | Command::DocumentBrand(_) => {}
            Command::Undo | Command::Redo => {
                let stepped = self.open.as_mut().is_some_and(|open| {
                    if command == Command::Undo {
                        open.session.undo()
                    } else {
                        open.session.redo()
                    }
                });
                if stepped {
                    self.message = None;
                    self.changed();
                }
                // A field that has the keys shows what its property now
                // is: what was being typed into it is let go, or leaving
                // the field would set it again.
                if let Keys::Field(field) = &mut self.keys {
                    field.draft = None;
                }
            }
            // With points of a line chosen, they go, and the line stays
            // (the owner's rule, 3 December 2026).
            Command::Delete
                if self
                    .open
                    .as_ref()
                    .is_some_and(|open| !open.points.is_empty()) =>
            {
                self.delete_points();
            }
            Command::LetGoOfPoints => {
                if let Some(open) = &mut self.open {
                    open.points.clear();
                }
            }
            Command::Delete => {
                if let Some(open) = &self.open
                    && !open.selection.is_empty()
                {
                    // The lines attached to what goes go with it.
                    let change = Change::Delete {
                        canvas: open.canvas,
                        graphics: open.selection.clone(),
                        keep_lines: false,
                    };
                    self.change(&change);
                }
            }
        }
    }

    /// Takes the points chosen out of their line, in one step: it runs
    /// through those that are left, or straight between its ends.
    pub(crate) fn delete_points(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        let ([line], points) = (open.selection.as_slice(), &open.points) else {
            return;
        };
        let canvas = &open.session.document().canvases[open.canvas];
        let Some(path) = canvas
            .find(*line)
            .and_then(diagrand_model::Graphic::as_line)
        else {
            return;
        };
        let last = path.points.len().saturating_sub(1);
        let via: Vec<diagrand_model::Point> = path
            .points
            .iter()
            .enumerate()
            .filter(|(index, _)| (1..last).contains(index) && !points.contains(index))
            .map(|(_, at)| *at)
            .collect();
        let change = Change::SetLineVia {
            canvas: open.canvas,
            line: *line,
            via,
        };
        if self.change(&change)
            && let Some(open) = &mut self.open
        {
            open.points.clear();
        }
    }

    /// Takes the answer to the question put before the window closes.
    pub(crate) fn answered(&mut self, answer: Answer) {
        match answer {
            // An answer nobody is waiting for is let go.
            _ if self.leaving != Some(Leaving::Asked) => {}
            Answer::Save => {
                self.leaving = Some(Leaving::Saving);
                self.run(Command::Save);
                let untitled = self
                    .open
                    .as_ref()
                    .is_some_and(|open| open.loaded.path.is_none());
                if self.busy != Some("saving") && !untitled {
                    // There was nothing to write after all. (A document
                    // with no place yet is being asked for one, and the
                    // window waits on that.)
                    self.leaving = Some(Leaving::Gone);
                }
            }
            Answer::Discard => self.leaving = Some(Leaving::Gone),
            Answer::Cancel => {
                self.leaving = None;
                self.stays = true;
            }
        }
    }

    /// Takes in what came of some work.
    pub(crate) fn heard(&mut self, reply: Reply) {
        match reply {
            Reply::Swatches { serial, pictures } => {
                if let Some(panel) = &mut self.styles
                    && panel.serial == serial
                {
                    panel.pictures = pictures;
                }
            }
            // The dialog asking where to save was dismissed. If the
            // document was being saved in order to be closed, it stays.
            Reply::Chosen(Purpose::SaveAs, None) => {
                if self.leaving.take().is_some() {
                    self.stays = true;
                }
            }
            Reply::Chosen(Purpose::SaveAs, Some(path)) => {
                if let Some(open) = &self.open {
                    // Written there as it stands, zipped, as OmniGraffle
                    // writes a document (the owner's decision, 4 December
                    // 2026: never a folder on Linux, and flat only by
                    // export); it is the window's document's place only
                    // once that has been done.
                    let request = Request::Save {
                        document: Arc::new(Loaded {
                            path: Some(path.clone()),
                            file: zipped(&open.loaded.file),
                            ..Loaded::clone(&open.loaded)
                        }),
                    };
                    self.saving_as = Some(path);
                    self.busy = Some("saving");
                    self.send(request);
                }
            }
            // A dialog for opening or exporting that was dismissed; and
            // a file for a brand, which the program hears of and not
            // the window (`App::heard`).
            Reply::Chosen(_, None) | Reply::Chosen(Purpose::LoadBrand | Purpose::SaveBrand, _) => {}
            // A picture chosen: read away from the window, then given.
            Reply::Chosen(purpose @ (Purpose::Picture | Purpose::Background), Some(path)) => {
                self.send(Request::ReadPicture(purpose, path));
            }
            Reply::Picture(Purpose::Background, Ok(image)) => {
                self.give_canvas_picture(Some(image));
            }
            Reply::Picture(_, Ok(image)) => self.give_picture(Some(image)),
            Reply::Picture(_, Err(message)) => self.message = Some(message),
            Reply::PictureSizes(sizes) => self.give_natural_sizes(&sizes),
            Reply::Stencils {
                serial,
                stencils,
                unread,
            } => self.library_arrived(serial, stencils, unread),
            Reply::StencilPictures { serial, pictures } => {
                self.stencil_pictures_drawn(serial, pictures);
            }
            // A stencil's file chosen to be added: copied away from the
            // window, into the folder a person's own are kept in.
            Reply::Chosen(Purpose::InstallStencil, Some(from)) => {
                if let Some(folder) = self.stencils.folder.clone() {
                    self.send(Request::InstallStencil { from, folder });
                }
            }
            Reply::StencilInstalled(added) => self.stencil_installed(added),
            Reply::AddedToStencil(added) => self.added_to_stencil(added),
            Reply::StencilMade(made) => self.stencil_made(made),
            Reply::WordsFit {
                of,
                canvas,
                graphic,
                bounds,
            } => self.words_fit(&of, canvas, graphic, bounds),
            Reply::StencilDeleted(gone) => self.stencil_deleted(gone),
            Reply::Waited => self.autosave_now(),
            Reply::Checked { serial, findings } => {
                let canvas = self.open.as_ref().map_or(0, |open| open.canvas);
                let dismissed = &self.dismissed;
                if let Some(checking) = &mut self.checking
                    && serial == checking.asked
                {
                    checking.shown = serial;
                    checking.findings = findings
                        .into_iter()
                        .filter(|finding| {
                            !dismissed.iter().any(|(check, on, graphics)| {
                                *check == finding.check
                                    && *on == canvas
                                    && *graphics == finding.graphics
                            })
                        })
                        .collect();
                }
            }
            Reply::Autosaved(copy, Ok(())) => {
                // Saved, or left with no changes, or kept under another
                // name since it was asked for: the copy is not wanted.
                let wanted = self.autosaved.as_ref() == Some(&copy)
                    && self.open.as_ref().is_some_and(Open::edited);
                if !wanted {
                    autosave::forget(&copy);
                }
            }
            Reply::Autosaved(_, Err(message)) => {
                self.news = Some(format!("no copy of the changes was kept: {message}"));
            }
            Reply::Recovered(Ok(loaded), left) => {
                autosave::forget(&left.copy);
                if self.open.is_none() {
                    self.show_recovered(*loaded);
                } else {
                    self.recovered.push(*loaded);
                }
            }
            Reply::Recovered(Err(message), _) => self.message = Some(message),
            Reply::Chosen(Purpose::Open, Some(path)) => {
                self.busy = Some("opening");
                self.send(Request::Open(path));
            }
            Reply::Chosen(Purpose::Export, Some(to)) => {
                // As the sheet had it, and the sheet is done with. With
                // no sheet, the name says what kind of picture.
                let how = self.exporting.take().map_or_else(
                    || Exporting {
                        format: Format::of(&to).unwrap_or(Format::Png),
                        ..Exporting::default()
                    },
                    |sheet| sheet.how,
                );
                if let Some(open) = &self.open {
                    let request = Request::Export {
                        document: self.export_source(&how),
                        canvas: open.canvas,
                        to,
                        how,
                    };
                    self.busy = Some("exporting");
                    self.send(request);
                }
            }
            Reply::Opened(result) => {
                self.busy = None;
                match result {
                    // A window with nothing in it takes the document. One
                    // that has a document keeps it, and the new one is set
                    // aside for a window of its own.
                    Ok(loaded) if self.open.is_none() => self.show(*loaded),
                    Ok(loaded) => self.arrivals.push(*loaded),
                    Err(message) => self.message = Some(message),
                }
            }
            Reply::Drawn {
                serial,
                canvas,
                drawn,
            } => {
                self.in_flight = self.in_flight.saturating_sub(1);
                let Some(open) = &mut self.open else {
                    return;
                };
                // Not for a document since closed, or a setting since
                // changed; and not older than what is showing.
                let wanted = serial >= self.accept_from
                    && canvas < open.drawn.len()
                    && !matches!(&open.drawn[canvas], Some((shown, _)) if *shown >= serial);
                if wanted && let Some(mut drawn) = drawn {
                    if drawn.thumbnails.is_empty()
                        && let Some((_, before)) = open.drawn[canvas].take()
                    {
                        drawn.thumbnails = before.thumbnails;
                    }
                    open.drawn[canvas] = Some((serial, drawn));
                }
                if std::mem::take(&mut self.again) {
                    self.want_drawing();
                }
            }
            Reply::BrandSampled { serial, picture } => {
                if let Some(sheet) = &mut self.brand_sheet
                    && sheet.asked == serial
                {
                    sheet.sample = picture;
                }
            }
            Reply::Previewed { serial, preview } => {
                if let Some(sheet) = &mut self.exporting
                    && sheet.asked == serial
                {
                    sheet.preview = preview;
                }
            }
            Reply::Exported(result) => {
                self.busy = None;
                match result.as_deref() {
                    Ok([to]) => self.news = Some(format!("exported to {}", to.display())),
                    Ok(files) => {
                        let folder = files
                            .first()
                            .and_then(|file| file.parent())
                            .unwrap_or(Path::new(""));
                        self.news = Some(format!(
                            "exported {} files to {}",
                            files.len(),
                            folder.display()
                        ));
                    }
                    Err(message) => self.message = Some(format!("not exported: {message}")),
                }
            }
            Reply::Saved(result) => {
                self.busy = None;
                match result {
                    Ok(written) => {
                        if let Some(open) = &mut self.open {
                            // What was written is what the file now holds,
                            // whatever has been changed since.
                            open.saved = written;
                            // Saved somewhere new, that is where it is.
                            if let Some(path) = self.saving_as.take() {
                                let name = path
                                    .file_name()
                                    .map(|name| name.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| open.loaded.name.clone());
                                open.loaded = Arc::new(Loaded {
                                    name,
                                    path: Some(path),
                                    file: zipped(&open.loaded.file),
                                    ..Loaded::clone(&open.loaded)
                                });
                            }
                        }
                        self.news = Some("saved".to_owned());
                        // What the file now holds needs no copy.
                        if !self.open.as_ref().is_some_and(Open::edited) {
                            self.forget_autosave();
                        }
                        // Saved in order to be closed.
                        if self.leaving == Some(Leaving::Saving) {
                            self.leaving = Some(Leaving::Gone);
                        }
                    }
                    Err(message) => {
                        self.saving_as = None;
                        self.message = Some(format!("not saved: {message}"));
                        // It cannot be closed without losing what it was
                        // asked to save.
                        if self.leaving.take().is_some() {
                            self.stays = true;
                        }
                    }
                }
            }
        }
    }

    /// What the window is called: the document, then the program.
    pub(crate) fn title(&self) -> String {
        match &self.open {
            Some(open) if open.edited() => format!("{} — edited — {NAME}", open.loaded.name),
            Some(open) => format!("{} — {NAME}", open.loaded.name),
            None => NAME.to_owned(),
        }
    }

    /// The line of news beside the buttons.
    /// Asks for a small picture of what the export sheet would now
    /// export.
    fn preview(&mut self) {
        let (Some(_), Some(how)) = (&self.open, self.exporting.as_ref().map(|sheet| sheet.how))
        else {
            return;
        };
        let document = self.export_source(&how);
        self.previews += 1;
        let Some(sheet) = &mut self.exporting else {
            return;
        };
        sheet.asked = self.previews;
        let request = Request::Preview {
            document,
            canvas: sheet.page,
            how,
            serial: self.previews,
        };
        self.send(request);
    }

    /// The document an export is made from: as it is, or with only what is
    /// selected on the canvas showing, and the labels of the lines among
    /// it, and that canvas as large as they are and no larger.
    pub(crate) fn export_source(&self, how: &Exporting) -> Arc<Loaded> {
        let Some(open) = &self.open else {
            return Arc::new(work::fresh());
        };
        let chosen = self.chosen();
        if !how.selected || chosen.is_empty() {
            return open.loaded.clone();
        }
        let mut document = Document::clone(&open.loaded.document);
        let canvas = Arc::make_mut(&mut document.canvases[open.canvas]);
        let kept = |graphic: &Graphic| {
            chosen.contains(&graphic.id)
                || graphic
                    .as_shape()
                    .and_then(|shape| shape.label_of.as_ref())
                    .is_some_and(|label| chosen.contains(&label.line))
        };
        for layer in &mut canvas.layers {
            Arc::make_mut(layer)
                .graphics
                .retain(|graphic| kept(graphic));
        }
        canvas.set_sizing(diagrand_model::CanvasSizing::Flexible);
        Arc::new(Loaded {
            document: Arc::new(document),
            ..Loaded::clone(&open.loaded)
        })
    }

    /// What the bar along the bottom says: how much is selected of how
    /// much there is, and then what is being done or what came of it.
    pub(crate) fn said(&self) -> String {
        let mut said = String::new();
        if let Some(open) = &self.open {
            let mut all = 0;
            open.shown().canvases[open.canvas].walk(|_, _| all += 1);
            let objects = if all == 1 { "object" } else { "objects" };
            said = match open.selection.len() {
                0 => format!("{all} {objects}"),
                selected => format!("{selected} of {all} {objects} selected"),
            };
            if let Some((_, drawn)) = &open.drawn[open.canvas] {
                let left_out = drawn.picture.omissions.count();
                if left_out > 0 {
                    said.push_str(&format!(" — {left_out} not drawn as the document asks"));
                }
            }
        }
        for news in [self.busy, self.news.as_deref()].into_iter().flatten() {
            if !said.is_empty() {
                said.push_str(" — ");
            }
            said.push_str(news);
        }
        said
    }

    pub(crate) fn status(&self) -> String {
        let mut status = String::new();
        if let Some(open) = &self.open {
            status.push_str(&open.loaded.name);
            if let Some((_, drawn)) = &open.drawn[open.canvas] {
                let size = drawn.picture.area;
                status.push_str(&format!(
                    " — {:.0} × {:.0} pt — {:.0}%",
                    size.width(),
                    size.height(),
                    self.zoom * 100.0
                ));
                let left_out = drawn.picture.omissions.count();
                if left_out > 0 {
                    status.push_str(&format!(
                        " — {left_out} objects not drawn as the document asks"
                    ));
                }
            }
        }
        // Everything it has to say: news and what went wrong.
        for news in [self.busy, self.news.as_deref(), self.message.as_deref()]
            .into_iter()
            .flatten()
        {
            if !status.is_empty() {
                status.push_str(" — ");
            }
            status.push_str(news);
        }
        status
    }
}

/// The change that gives a shape its words, and with them, if it grew to
/// hold them, its new bounds: both one step.
fn grow(canvas: usize, graphic: i64, grown: Option<diagrand_model::Rect>, words: Change) -> Change {
    match grown {
        Some(bounds) => Change::Together(vec![
            words,
            Change::SetBounds {
                canvas,
                graphic,
                bounds,
            },
        ]),
        None => words,
    }
}

/// A file as it is to be when saved somewhere new: zipped, as OmniGraffle
/// writes a document.
fn zipped(
    file: &diagrand_format::graffle::GraffleFile,
) -> Arc<diagrand_format::graffle::GraffleFile> {
    let mut file = file.clone();
    diagrand_engine::save::in_form(&mut file, diagrand_format::graffle::Form::ZIPPED);
    Arc::new(file)
}
