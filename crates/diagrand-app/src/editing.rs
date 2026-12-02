//! What a window does to its document from the menus, the inspector and
//! the sidebar: setting properties, arranging, layers and canvases, the
//! clipboard, and the fields that are typed in.

use super::*;

impl Win {
    /// What is selected, all but labels: a label goes where its line
    /// goes, and is not moved, copied or arranged by itself.
    /// The template of the tool in hand, if it is a drawing tool: what the
    /// inspector shows and sets in place of what is selected.
    pub(crate) fn template(&self) -> Option<&Arc<Graphic>> {
        self.templates.of(self.tool)
    }

    /// What the inspector is about: the tool's template while a drawing
    /// tool is in hand, and otherwise what is selected, on a canvas.
    pub(crate) fn inspected<'a>(&'a self, canvas: &'a diagrand_model::Canvas) -> Vec<&'a Graphic> {
        if let Some(template) = self.template() {
            return vec![template];
        }
        self.open
            .as_ref()
            .map(|open| {
                open.selection
                    .iter()
                    .filter_map(|id| canvas.find(*id))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn chosen(&self) -> Vec<i64> {
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let is_label = |id: &i64| {
            canvas
                .find(*id)
                .and_then(|graphic| graphic.as_shape())
                .is_some_and(|shape| shape.label_of.is_some())
        };
        open.selection
            .iter()
            .copied()
            .filter(|id| !is_label(id))
            .collect()
    }

    /// Whether keys are being typed as letters: into words on the canvas,
    /// or into a field of the inspector.
    pub(crate) fn is_typing(&self) -> bool {
        self.keys != Keys::Commands
    }

    /// The keys have come to a field of the inspector, or left it. What
    /// was typed into a field that is left is made of it.
    pub(crate) fn field_focus(&mut self, name: &'static str, inside: bool) {
        if inside {
            self.keys = Keys::Field(Field { name, draft: None });
        } else if matches!(&self.keys, Keys::Field(field) if field.name == name) {
            let left = std::mem::replace(&mut self.keys, Keys::Commands);
            if let Keys::Field(Field {
                draft: Some(draft), ..
            }) = left
            {
                self.set_as_typed(name, &draft);
            }
        }
    }

    /// Something was typed into a field of the inspector.
    pub(crate) fn field_typed(&mut self, name: &'static str, text: String) {
        self.keys = Keys::Field(Field {
            name,
            draft: Some(text),
        });
    }

    /// Return was pressed in a field of the inspector: what is in it is
    /// made of it. The field keeps the keys.
    pub(crate) fn field_entered(&mut self, name: &'static str, text: &str) {
        self.keys = Keys::Field(Field { name, draft: None });
        self.set_as_typed(name, text);
    }

    /// Gives a property of what is selected the value that was typed for
    /// it, if that is a value it can have, and says why not if it is not.
    pub(crate) fn set_as_typed(&mut self, name: &'static str, text: &str) {
        // Two fields are not of what is selected: the name of the canvas
        // showing, and that of the layer in hand.
        if let (Some(open), "canvas.name" | "layer.name") = (&self.open, name) {
            let canvas = open.canvas;
            let on = &open.loaded.document.canvases[canvas];
            let change = if name == "canvas.name" {
                Change::RenameCanvas {
                    canvas,
                    name: text.trim().to_owned(),
                }
            } else {
                Change::SetLayer {
                    canvas,
                    layer: on.active_layer.min(on.layers.len().saturating_sub(1)),
                    to: LayerSetting::Name(text.to_owned()),
                }
            };
            if !text.trim().is_empty() {
                self.change(&change);
            }
            return;
        }
        // On the export sheet, how fine a bitmap is to be.
        if name == "export.ppi" {
            match text.trim().parse::<f64>() {
                Ok(per_inch) if (PPI.0..=PPI.1).contains(&per_inch) => {
                    self.message = None;
                    self.run(Command::Exporting(ExportDo::Scale(per_inch / 72.0)));
                }
                _ => {
                    self.message = Some(format!(
                        "a picture has from {} to {} pixels to the inch",
                        PPI.0, PPI.1
                    ));
                }
            }
            return;
        }
        // Nor are these: the size and the grid of the canvas showing, and
        // the gaps a layout leaves, which are the window's to remember.
        if let "canvas.width" | "canvas.height" | "grid.spacing" | "layout.rank" | "layout.gap" =
            name
        {
            let Ok(value) = text.trim().parse::<f64>() else {
                self.message = Some(format!("{name} is a number of points"));
                return;
            };
            match name {
                "layout.rank" | "layout.gap" if !(0.0..=10_000.0).contains(&value) => {
                    self.message = Some("a gap is nought or more".to_owned());
                }
                "layout.rank" => self.layout.rank_gap = value,
                "layout.gap" => self.layout.gap = value,
                "canvas.width" => self.run(Command::SetCanvas(CanvasSetting::Width(value))),
                "canvas.height" => self.run(Command::SetCanvas(CanvasSetting::Height(value))),
                _ => self.run(Command::SetCanvas(CanvasSetting::GridSpacing(value))),
            }
            return;
        }
        let Some(property) = properties::find(name) else {
            return;
        };
        match property.parse(text.trim()) {
            Ok(value) => self.set_value(name, value),
            Err(message) => self.message = Some(message),
        }
    }

    /// Gives a property of what is selected a value: of as much of it as
    /// the property belongs to, so that with shapes and lines selected a
    /// colour for filling goes to the shapes. It is one step to undo.
    pub(crate) fn set(&mut self, name: &'static str, setting: Setting) {
        let Some(open) = &self.open else {
            return;
        };
        let Some(property) = properties::find(name) else {
            return;
        };
        let on = &open.loaded.document.canvases[open.canvas];
        let now: Vec<String> = self
            .inspected(on)
            .iter()
            .filter_map(|graphic| property.read(graphic))
            .collect();
        let Some(first) = now.first() else {
            return;
        };
        let value = match setting {
            Setting::To(text) => property.parse(text),
            Setting::Color(parts) => Ok(properties::Value::Color(
                parts.map(|part| f64::from(part) / 255.0),
            )),
            Setting::Step(by) => {
                let stepped = first.parse::<f64>().unwrap_or(0.0) + by;
                Ok(properties::Value::Number(match property.kind {
                    properties::Kind::Number { least, most } => stepped.clamp(least, most),
                    _ => stepped,
                }))
            }
        };
        match value {
            Ok(value) => self.set_value(name, value),
            Err(message) => self.message = Some(message),
        }
    }

    /// The engine's commands that give a property of what is selected a
    /// value: none if nothing selected has the property.
    pub(crate) fn changes_to_set(
        &self,
        name: &'static str,
        value: properties::Value,
    ) -> Vec<Change> {
        let mut changes = Vec::new();
        let (Some(open), Some(property)) = (&self.open, properties::find(name)) else {
            return changes;
        };
        let canvas = open.canvas;
        // The document as it is, whatever is being tried on it meanwhile.
        let on = &open.session.document().canvases[canvas];
        let having = |property: &properties::Property| -> Vec<(i64, String)> {
            open.selection
                .iter()
                .filter_map(|id| Some((*id, property.read(on.find(*id)?)?)))
                .collect()
        };
        let now = having(property);
        if now.is_empty() {
            return changes;
        }
        // A colour given to what is not filled, or has no stroke, is no
        // use unless that is turned on as well.
        let turn_on = match name {
            "fill.color" => Some(("fill", "none", "solid")),
            "stroke.color" | "stroke.width" => Some(("stroke", "none", "single")),
            _ => None,
        };
        if let Some((switch, off, on_value)) = turn_on
            && let Some(switch_property) = properties::find(switch)
        {
            let dark: Vec<i64> = having(switch_property)
                .into_iter()
                .filter(|(id, is)| is == off && now.iter().any(|(other, _)| other == id))
                .map(|(id, _)| id)
                .collect();
            if !dark.is_empty() {
                changes.push(Change::Set {
                    canvas,
                    graphics: dark,
                    property: switch.to_owned(),
                    value: properties::Value::Choice(on_value.to_owned()),
                });
            }
        }
        changes.push(Change::Set {
            canvas,
            graphics: now.iter().map(|(id, _)| *id).collect(),
            property: name.to_owned(),
            value,
        });
        changes
    }

    /// Gives a property of what is selected a value, as [`set`](Self::set)
    /// says.
    pub(crate) fn set_value(&mut self, name: &'static str, value: properties::Value) {
        // While a drawing tool is in hand, it is the tool's style that is
        // set: the document is not touched, and there is nothing to undo.
        if self.template().is_some() {
            let tool = self.tool;
            if self.templates.set(tool, name, &value) {
                self.message = None;
            }
            return;
        }
        let changes = self.changes_to_set(name, value);
        let Some(open) = &mut self.open else {
            return;
        };
        if changes.is_empty() {
            return;
        }
        match open.session.apply_all(&changes) {
            Ok(report) if report.changes.is_empty() => {}
            Ok(_) => {
                self.message = None;
                self.changed();
            }
            Err(error) => self.message = Some(error.to_string()),
        }
    }

    /// A colour was pointed at in the picker for a property. While the
    /// The colour a property has now, on the first of what is selected
    /// that has it: what the inspector shows for it.
    pub(crate) fn colour_now(&self, name: &str) -> Option<[u8; 4]> {
        let open = self.open.as_ref()?;
        let canvas = &open.shown().canvases[open.canvas];
        let property = properties::find(name)?;
        self.inspected(canvas)
            .into_iter()
            .find_map(|graphic| property.read(graphic))
            .as_deref()
            .and_then(rgba)
    }

    /// pointer is held the colour is only tried: the document is shown as
    /// it would be, as a shape is while it is dragged. Let go, the colour
    /// is given, in one step.
    pub(crate) fn picked(&mut self, name: &'static str, rgba: [u8; 4], done: bool) {
        let value = properties::Value::Color(rgba.map(|part| f64::from(part) / 255.0));
        // A tool's style is set as the colour is pointed at: nothing is
        // drawn with it until the tool draws.
        if self.template().is_some() {
            self.set_value(name, value);
            return;
        }
        if done {
            self.set_value(name, value);
            // If that changed nothing, what was tried is still showing.
            if self.open.as_ref().is_some_and(|open| open.tried.is_some()) {
                self.changed();
            }
            return;
        }
        let changes = self.changes_to_set(name, value);
        let Some(open) = &self.open else {
            return;
        };
        let mut scratch = Session::new(Document::clone(open.session.document()));
        let tried = (!changes.is_empty() && scratch.apply_all(&changes).is_ok())
            .then(|| scratch.document().clone());
        self.show_tried(tried);
    }

    /// Shows the document as something being tried would leave it, without
    /// changing it; or with `None`, as it is.
    pub(crate) fn show_tried(&mut self, tried: Option<Arc<Document>>) {
        let Some(open) = &mut self.open else {
            return;
        };
        open.tried = tried;
        if open.tried.is_some() {
            // Another drawing of the same thing being tried: those on the
            // way are still worth showing.
            self.drawing += 1;
        } else {
            self.redraw();
        }
        self.want_drawing();
    }

    /// Carries out one of the commands for layers and canvases, by the
    /// engine's command for it.
    pub(crate) fn layers(&mut self, command: Command) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = open.canvas;
        let on = &open.loaded.document.canvases[canvas];
        let active = on.active_layer.min(on.layers.len().saturating_sub(1));
        let change = match command {
            Command::AddLayer => Change::AddLayer { canvas, name: None },
            Command::DeleteLayer => Change::DeleteLayer {
                canvas,
                layer: active,
            },
            Command::Layer(layer, what) => match what {
                LayerDo::Place(to) => Change::MoveLayer { canvas, layer, to },
                LayerDo::Activate => Change::SetLayer {
                    canvas,
                    layer,
                    to: LayerSetting::Active,
                },
                LayerDo::Show(visible) => Change::SetLayer {
                    canvas,
                    layer,
                    to: LayerSetting::Visible(visible),
                },
                LayerDo::Print(prints) => Change::SetLayer {
                    canvas,
                    layer,
                    to: LayerSetting::Prints(prints),
                },
                LayerDo::Lock(locked) => Change::SetLayer {
                    canvas,
                    layer,
                    to: LayerSetting::Locked(locked),
                },
            },
            Command::MoveHere(layer) => Change::Relayer {
                canvas,
                graphics: self.chosen(),
                layer,
            },
            // The new canvas is like the one showing: its size, its grid.
            Command::AddCanvas => Change::AddCanvas {
                name: None,
                like: Some(canvas),
            },
            Command::DeleteCanvas => Change::DeleteCanvas { canvas },
            _ => return,
        };
        let Some(report) = self.carry_out(&change) else {
            return;
        };
        // A canvas that has just been made is the one to look at.
        if command == Command::AddCanvas
            && let Some(made) = report.changes.first()
        {
            self.turn_to(made.canvas);
        }
    }

    /// Carries out one of the commands that arrange what is selected, by
    /// the engine's command of the same name.
    pub(crate) fn arrange(&mut self, command: Command) {
        let Some(open) = &self.open else {
            return;
        };
        let (canvas, graphics) = (open.canvas, self.chosen());
        if graphics.is_empty() {
            return;
        }
        match command {
            Command::Duplicate => {
                let copy = Change::Duplicate {
                    canvas,
                    graphics,
                    by: Vec2::new(PASTE_STEP, PASTE_STEP),
                };
                if let Some(report) = self.carry_out(&copy) {
                    self.select_made(&report);
                }
            }
            Command::Order(to) => {
                self.change(&Change::Order {
                    canvas,
                    graphics,
                    to,
                });
            }
            Command::Group => {
                let group = Change::Group {
                    canvas,
                    graphics,
                    name: None,
                };
                if let Some(report) = self.carry_out(&group) {
                    self.select_made(&report);
                }
            }
            Command::Ungroup => {
                // What was in the groups is what is selected afterwards.
                let on = &open.loaded.document.canvases[canvas];
                let freed: Vec<i64> = graphics
                    .iter()
                    .filter_map(|id| on.find(*id))
                    .flat_map(|group| group.members().iter().map(|member| member.id))
                    .collect();
                if self.change(&Change::Ungroup { canvas, graphics })
                    && let Some(open) = &mut self.open
                {
                    let on = &open.loaded.document.canvases[canvas];
                    open.selection = freed
                        .into_iter()
                        .filter(|id| on.find(*id).is_some())
                        .collect();
                }
            }
            Command::Align(along) => {
                self.change(&Change::Align {
                    canvas,
                    graphics,
                    along,
                });
            }
            Command::Distribute(axis) => {
                self.change(&Change::Distribute {
                    canvas,
                    graphics,
                    axis,
                    gap: None,
                });
            }
            _ => {}
        }
    }

    /// A copy of what is selected, to be pasted: `None` if there is
    /// nothing in it. A label alone is nothing: it goes with its line.
    pub(crate) fn copied(&self) -> Option<Arc<Clip>> {
        let open = self.open.as_ref()?;
        let clip = open.session.copy(open.canvas, &open.selection).ok()?;
        (!clip.is_empty()).then_some(clip)
    }

    /// Puts what was cut or copied on the canvas showing, so many steps
    /// aside from where it was, and selects it. Returns whether it did.
    pub(crate) fn paste(&mut self, clip: Arc<Clip>, steps: usize) -> bool {
        let Some(open) = &self.open else {
            return false;
        };
        let aside = PASTE_STEP * steps as f64;
        let change = Change::Paste {
            canvas: open.canvas,
            clip,
            by: Vec2::new(aside, aside),
        };
        let Some(report) = self.carry_out(&change) else {
            return false;
        };
        self.select_made(&report);
        self.tool = Mode::Select;
        true
    }

    /// Selects what a change made, all but labels, which are their lines'.
    pub(crate) fn select_made(&mut self, report: &ChangeReport) {
        let Some(open) = &mut self.open else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let is_label = |id: i64| {
            canvas
                .find(id)
                .and_then(|graphic| graphic.as_shape())
                .is_some_and(|shape| shape.label_of.is_some())
        };
        open.selection = report
            .changes
            .iter()
            .filter(|change| change.property == "created")
            .filter_map(|change| change.graphic)
            .filter(|id| !is_label(*id))
            .collect();
    }
}
