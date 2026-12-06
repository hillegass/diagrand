//! What a window does to its document from the menus, the inspector and
//! the sidebar: setting properties, arranging, layers and canvases, the
//! clipboard, and the fields that are typed in.

use super::*;

/// The words of a shape that the Format menu and the toolbar's style
/// buttons may restyle: none for what is not a shape, has no words, or is
/// locked or on a locked layer, which the engine would refuse (the owner's
/// question, 4 December 2026: what of a locked shape selected?).
fn words_to_style(canvas: &diagrand_model::Canvas, id: i64) -> Option<&str> {
    if !diagrand_engine::may_change(canvas, id) {
        return None;
    }
    canvas
        .find(id)
        .and_then(Graphic::as_shape)
        .and_then(|shape| shape.text.rtf.as_deref())
}

impl Win {
    /// What is selected, all but labels: a label goes where its line
    /// goes, and is not moved, copied or arranged by itself.
    /// The template of the tool in hand, if it is a drawing tool: what the
    /// inspector shows and sets in place of what is selected.
    pub(crate) fn template(&self) -> Option<&Arc<Graphic>> {
        self.templates.of(self.tool)
    }

    /// What a property comes to over what the inspector is about: one
    /// value, or Mixed where they differ (the owner's choice, 2 December
    /// 2026). While words are typed, a property of words is read over the
    /// words selected, or of the character typed next; otherwise over all
    /// the words of everything selected, and any other property over
    /// everything selected that has it. `None` where nothing has it.
    pub(crate) fn reading(
        &self,
        name: &str,
        canvas: &diagrand_model::Canvas,
    ) -> Option<properties::Reading> {
        use diagrand_text::attributed::AttributedText;
        if let Some(words) = &self.words
            && properties::OF_WORDS.contains(&name)
        {
            let template = self.templates.of(Mode::Text);
            let graphic = words
                .on
                .and_then(|id| canvas.find(id))
                .or(template.map(|template| &**template))?;
            // With nothing selected and a style chosen for what is typed
            // next, that style is what is read.
            if words.selection.is_empty()
                && let Some(style) = &words.typing
            {
                let paragraph = words
                    .text
                    .paragraph_at(words.selection.start)
                    .map(|paragraph| paragraph.attributes)
                    .unwrap_or_default();
                let next = AttributedText::uniform("x", style.clone(), paragraph);
                return properties::read_words(name, &next, 0..1, graphic);
            }
            return properties::read_words(name, &words.text, words.selection.clone(), graphic);
        }
        self.each_inspected(canvas)
            .filter_map(|graphic| properties::read_over(name, graphic))
            .reduce(properties::Reading::and)
    }

    /// Gives a property of words a value while words are typed: to the
    /// words selected, or to what is typed next, through the editor.
    /// Returns whether it was one of words and so was given.
    fn set_words(&mut self, name: &str, value: &properties::Value) -> bool {
        if self.words.is_none() || !properties::OF_WORDS.contains(&name) {
            return false;
        }
        let format = match (name, value) {
            ("font", properties::Value::Text(font)) => {
                TextFormat::Font(crate::rich::font_name(font))
            }
            ("font.size", properties::Value::Number(size)) => TextFormat::Size(*size),
            ("text.color", properties::Value::Color(rgba)) => TextFormat::Color(*rgba),
            ("text.align", properties::Value::Choice(choice)) => {
                use diagrand_text::attributed::Alignment;
                TextFormat::Align(match choice.as_str() {
                    "left" => Alignment::Left,
                    "right" => Alignment::Right,
                    "justify" => Alignment::Justified,
                    _ => Alignment::Center,
                })
            }
            _ => return true,
        };
        self.ask(ViewCommand::Format(format));
        true
    }

    /// Whether anything selected has words, for the Format menu.
    /// The commands that give what is selected a style of the brand in
    /// use, by its place among the brand's styles: to each thing selected
    /// that the style is for (a group by what is in it), each setting
    /// that applies. Empty where it would give nothing to anything.
    pub(crate) fn brand_style_commands(&self, index: usize) -> Vec<Change> {
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let Some(style) = self.brand.brand.styles.get(index) else {
            return Vec::new();
        };
        let style = templates::branded(&self.brand.brand, style);
        let document = open.session.document();
        style.given_to(open.canvas, &document.canvases[open.canvas], &self.chosen())
    }

    /// Whether a style of the brand would give anything to what is
    /// selected: what the menus and the inspector ask each time they are
    /// built, so it is answered without making the commands or looking at
    /// the machine's fonts (a drag had grown slow on 3 December 2026, nine
    /// times a drawing making them).
    pub(crate) fn brand_style_applies(&self, index: usize) -> bool {
        let (Some(open), Some(style)) = (&self.open, self.brand.brand.styles.get(index)) else {
            return false;
        };
        let canvas = &open.session.document().canvases[open.canvas];
        style.applies_to(canvas, &self.chosen())
    }

    /// Which of the brand's styles what is selected has, for the Brand
    /// Style pop-up to show (the owner's design, 4 December 2026): the
    /// index of the style where every graphic selected has the same one
    /// (the first in the brand's order that it has,
    /// `BrandStyle::is_on`), and otherwise none, with what the pop-up
    /// says then: Mixed where they differ, Apply Style… where none has
    /// one.
    pub(crate) fn brand_style_in_force(&self) -> (Option<usize>, &'static str) {
        const NONE: &str = "Apply Style…";
        let Some(open) = &self.open else {
            return (None, NONE);
        };
        let canvas = &open.session.document().canvases[open.canvas];
        let brand = &self.brand.brand;
        let styles: Vec<_> = brand
            .styles
            .iter()
            .map(|style| templates::branded(brand, style))
            .collect();
        let mut seen: Option<Option<usize>> = None;
        for graphic in self.chosen().iter().filter_map(|id| canvas.find(*id)) {
            let has = styles.iter().position(|style| style.is_on(graphic));
            match seen {
                None => seen = Some(has),
                Some(was) if was != has => return (None, "Mixed"),
                Some(_) => {}
            }
        }
        (seen.flatten(), NONE)
    }

    /// Gives what is selected a style of the brand in use, in one step
    /// (the owner's design, 3 December 2026).
    pub(crate) fn apply_brand_style(&mut self, index: usize) {
        let commands = self.brand_style_commands(index);
        if !commands.is_empty() {
            self.change(&Change::Together(commands));
        }
    }

    pub(crate) fn has_words_chosen(&self) -> bool {
        let Some(open) = &self.open else {
            return false;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        self.chosen()
            .iter()
            .any(|id| words_to_style(canvas, *id).is_some())
    }

    /// Whether the words the Format menu would act on are bold, italic or
    /// underlined (`format` one of those): `None` where there are no words
    /// to act on, so that its button is dimmed; `Some(true)` where all of
    /// them are, so that it shows dark; `Some(false)` where none or only
    /// some are (the owner's design, 4 December 2026). While words are
    /// typed, the words selected, or the style of what is typed next;
    /// otherwise all the words of what is selected.
    pub(crate) fn format_state(&self, format: TextFormat) -> Option<bool> {
        use crate::rich::Rich;
        if let Some(words) = &self.words {
            let range = words.selection.clone();
            return Some(match (&words.typing, range.is_empty()) {
                (Some(typing), true) => Rich::styled(typing, format),
                _ => Rich::has(&words.text, range, format),
            });
        }
        let open = self.open.as_ref()?;
        let canvas = &open.loaded.document.canvases[open.canvas];
        let mut any = false;
        let mut all = true;
        for id in self.chosen() {
            let Some(rtf) = words_to_style(canvas, id) else {
                continue;
            };
            let rich = diagrand_text::rtf::read_shared(rtf);
            if rich.attributed.text.is_empty() {
                continue;
            }
            any = true;
            all &= Rich::has(&rich.attributed, 0..rich.attributed.text.len(), format);
        }
        any.then_some(all)
    }

    /// Changes how words are set, from the Format menu: while words are
    /// typed on the canvas, the editor's, where they are selected;
    /// otherwise all the words of each thing selected, in one step.
    pub(crate) fn format(&mut self, format: TextFormat) {
        if self.words.is_some() {
            self.ask(ViewCommand::Format(format));
            return;
        }
        let Some(open) = &self.open else {
            return;
        };
        let canvas = open.canvas;
        let on = &open.session.document().canvases[canvas];
        let changes: Vec<Change> = self
            .chosen()
            .iter()
            .filter_map(|id| {
                let rtf = words_to_style(on, *id)?;
                let graphic = on.find(*id)?;
                let shape = graphic.as_shape()?;
                let words = diagrand_text::rtf::read_attributed(rtf);
                if words.attributed.text.is_empty() {
                    return None;
                }
                let size = diagrand_text::shape::setting(graphic, shape, &shape.bounds)
                    .options
                    .default_size;
                let mut rich = crate::rich::Rich::new(words.attributed);
                rich.format(format, size);
                Some(Change::SetRichText {
                    canvas,
                    graphic: *id,
                    text: rich.text,
                })
            })
            .collect();
        if changes.is_empty() {
            return;
        }
        let Some(open) = &mut self.open else {
            return;
        };
        match open.session.apply_all(&changes) {
            Ok(report) if report.changes.is_empty() => {}
            Ok(_) => {
                self.message = None;
                self.changed();
            }
            Err(error) => self.message = Some(error.to_string()),
        }
    }

    /// What the inspector is about: the tool's template while a drawing
    /// tool is in hand, and otherwise what is selected, on a canvas.
    pub(crate) fn inspected<'a>(&'a self, canvas: &'a diagrand_model::Canvas) -> Vec<&'a Graphic> {
        self.each_inspected(canvas).collect()
    }

    /// The same, one at a time, with nothing collected: each property
    /// the inspector shows reads them, for every drawing.
    pub(crate) fn each_inspected<'a>(
        &'a self,
        canvas: &'a diagrand_model::Canvas,
    ) -> impl Iterator<Item = &'a Graphic> + 'a {
        let template = self.template().map(|template| &**template);
        let selection = match (template, &self.open) {
            (None, Some(open)) => &open.selection[..],
            _ => &[],
        };
        template
            .into_iter()
            .chain(selection.iter().filter_map(|id| canvas.find(*id)))
    }

    /// Everything selected, labels too: what the sidebar marks as chosen
    /// (a label chosen from its row was selected and not marked, 4
    /// December 2026).
    pub(crate) fn selected(&self) -> &[i64] {
        self.open
            .as_ref()
            .map_or(&[], |open| open.selection.as_slice())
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
        // A name in the sidebar is renamed until its field loses the keys
        // (to Tab, or a press elsewhere), and is given then.
        if !inside && self.renaming.is_some_and(|what| what.field() == name) {
            self.renaming = None;
        }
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
        // The stencil library narrows as it is typed, and what it then
        // shows may not have its pictures yet.
        if name == WindowSetting::StencilSearch.name() {
            self.want_stencil_pictures();
        }
    }

    /// Return was pressed in a field of the inspector: what is in it is
    /// made of it. The field keeps the keys.
    pub(crate) fn field_entered(&mut self, name: &'static str, text: &str) {
        self.keys = Keys::Field(Field { name, draft: None });
        self.set_as_typed(name, text);
        // Return ends the renaming of a name in the sidebar: its field
        // goes, and the keys with it.
        if self.renaming.is_some_and(|what| what.field() == name) {
            self.renaming = None;
            self.keys = Keys::Commands;
        }
        // Return in the panel a color is chosen in keeps the color and
        // closes it, as Return anywhere in the panel does.
        if WindowSetting::of(name) == Some(WindowSetting::ColorHex) && self.message.is_none() {
            self.keys = Keys::Commands;
            self.color_panel(PanelDo::Done);
        }
    }

    /// Gives a property of what is selected the value that was typed for
    /// it, if that is a value it can have, and says why not if it is not.
    pub(crate) fn set_as_typed(&mut self, name: &'static str, text: &str) {
        match WindowSetting::of(name) {
            Some(setting) => self.set_window_setting(setting, text),
            None => self.set_property_as_typed(name, text),
        }
    }

    /// Sets what a field that is no property of graphics stands for.
    fn set_window_setting(&mut self, setting: WindowSetting, text: &str) {
        let number = |what: &str| -> Result<f64, String> {
            text.trim()
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .ok_or_else(|| format!("{what} is a number of points"))
        };
        match setting {
            // Two fields are not of what is selected: the name of the
            // canvas showing, and that of the layer in hand.
            WindowSetting::CanvasName | WindowSetting::LayerName => {
                let Some(open) = &self.open else {
                    return;
                };
                let canvas = open.canvas;
                let on = &open.loaded.document.canvases[canvas];
                let change = if setting == WindowSetting::CanvasName {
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
            }
            // In the panel a color is chosen in, its hex, tried as any
            // color chosen there is (Return there keeps it:
            // `field_entered`).
            WindowSetting::ColorHex => {
                let parsed =
                    properties::find("fill.color").and_then(|color| color.parse(text).ok());
                match parsed {
                    Some(properties::Value::Color(parts)) => {
                        self.message = None;
                        let rgba = parts.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
                        self.color_panel(PanelDo::Try(rgba));
                    }
                    _ => {
                        self.message = Some("a color is #RRGGBB, or #RRGGBBAA".to_owned());
                    }
                }
            }
            // On the export sheet, how fine a bitmap is to be.
            WindowSetting::ExportPpi => match text.trim().parse::<f64>() {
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
            },
            // What is said of the document.
            WindowSetting::DocumentData(key) => {
                self.change(&Change::SetDocumentData {
                    key: key.to_owned(),
                    words: text.to_owned(),
                });
            }
            // Where the points chosen of a line are: each given the place
            // typed, across or down.
            WindowSetting::PointX | WindowSetting::PointY => {
                let value = match number(setting.name()) {
                    Ok(value) => value,
                    Err(message) => {
                        self.message = Some(message);
                        return;
                    }
                };
                self.move_points(|at| {
                    if setting == WindowSetting::PointX {
                        diagrand_model::Point::new(value, at.y)
                    } else {
                        diagrand_model::Point::new(at.x, value)
                    }
                });
            }
            // What the sidebar's list is narrowed to.
            WindowSetting::Search => self.search = text.to_owned(),
            // What the stencil library's pieces are narrowed to.
            WindowSetting::StencilSearch => {
                self.stencils.search = text.to_owned();
                self.want_stencil_pictures();
            }
            // The note kept with the canvas showing.
            WindowSetting::CanvasNote => {
                if let Some(open) = &self.open {
                    let change = Change::SetCanvasNote {
                        canvas: open.canvas,
                        note: Some(text.to_owned()),
                    };
                    self.change(&change);
                }
            }
            // What the canvas showing is measured in, and to what scale.
            WindowSetting::CanvasScale => match diagrand_model::Scale::parse(text) {
                Some(scale) => {
                    self.message = None;
                    self.run(Command::SetCanvas(CanvasSetting::Scale(scale)));
                }
                None => {
                    self.message = Some(
                        "a scale is so much of one unit for so much of another: 1 in = 1 ft"
                            .to_owned(),
                    );
                }
            },
            // A ruler guide moved by typing where it is.
            WindowSetting::Guide { upright, index } => match text.trim().parse::<f64>() {
                Ok(at) if at.is_finite() && at.abs() < 1e7 => {
                    self.message = None;
                    self.change_guide(upright, index, Some(at));
                }
                _ => self.message = Some("a guide is at a number of points".to_owned()),
            },
            // The size and the grid of the canvas showing, and the gaps a
            // layout leaves, which are the window's to remember.
            WindowSetting::CanvasWidth
            | WindowSetting::CanvasHeight
            | WindowSetting::GridSpacing
            | WindowSetting::LayoutRank
            | WindowSetting::LayoutGap
            | WindowSetting::SpacingAcross
            | WindowSetting::SpacingDown => {
                let Ok(value) = text.trim().parse::<f64>() else {
                    self.message = Some(format!("{} is a number of points", setting.name()));
                    return;
                };
                match setting {
                    WindowSetting::LayoutRank
                    | WindowSetting::LayoutGap
                    | WindowSetting::SpacingAcross
                    | WindowSetting::SpacingDown
                        if !(0.0..=10_000.0).contains(&value) =>
                    {
                        self.message = Some("a gap is nought or more".to_owned());
                    }
                    WindowSetting::LayoutRank => self.layout.rank_gap = value,
                    WindowSetting::LayoutGap => self.layout.gap = value,
                    WindowSetting::SpacingAcross => self.space_by.0 = value,
                    WindowSetting::SpacingDown => self.space_by.1 = value,
                    WindowSetting::CanvasWidth => {
                        self.run(Command::SetCanvas(CanvasSetting::Width(value)));
                    }
                    WindowSetting::CanvasHeight => {
                        self.run(Command::SetCanvas(CanvasSetting::Height(value)));
                    }
                    _ => self.run(Command::SetCanvas(CanvasSetting::GridSpacing(value))),
                }
            }
            // Neither is typed into a field of its own: the background's
            // color comes from the color panel, and the equation's words
            // are tried as they are typed (`Win::equation_typed`).
            WindowSetting::CanvasBackground
            | WindowSetting::Equation
            | WindowSetting::BrandText => {}
            // What a new stencil is to be called, kept until Add is
            // pressed on its sheet.
            WindowSetting::StencilName => {
                if let Some(adding) = &mut self.stencils.adding {
                    adding.name = text.trim().to_owned();
                    adding.problem = None;
                }
            }
            // What a new brand is to be called, kept until Save is
            // pressed on the brand sheet.
            WindowSetting::BrandName => {
                if let Some(sheet) = &mut self.brand_sheet
                    && sheet.naming.is_some()
                {
                    sheet.naming = Some(text.trim().to_owned());
                }
            }
        }
    }

    /// Gives a property of what is selected the value typed for it.
    fn set_property_as_typed(&mut self, name: &'static str, text: &str) {
        let Some(property) = properties::find(name) else {
            return;
        };
        match property.parse(text.trim()) {
            Ok(value) => self.set_value(name, value),
            Err(message) => self.message = Some(message),
        }
    }

    /// Moves each point chosen of the line selected to where `to` takes
    /// it, in one step.
    pub(crate) fn move_points(
        &mut self,
        to: impl Fn(diagrand_model::Point) -> diagrand_model::Point,
    ) {
        let Some(open) = &self.open else {
            return;
        };
        let [line] = open.selection.as_slice() else {
            return;
        };
        let canvas = &open.session.document().canvases[open.canvas];
        let Some(path) = canvas.find(*line).and_then(Graphic::as_line) else {
            return;
        };
        let changes: Vec<Change> = open
            .points
            .iter()
            .filter_map(|point| {
                let at = *path.points.get(*point)?;
                let moved = to(at);
                (moved != at).then_some(Change::MoveLinePoint {
                    canvas: open.canvas,
                    line: *line,
                    point: *point,
                    to: moved,
                })
            })
            .collect();
        if !changes.is_empty() {
            self.change(&Change::Together(changes));
        }
    }

    /// Where the points chosen of the line selected are, across and down:
    /// one number each where they all agree.
    pub(crate) fn points_at(&self) -> Option<(Option<f64>, Option<f64>)> {
        let open = self.open.as_ref()?;
        let [line] = open.selection.as_slice() else {
            return None;
        };
        if open.points.is_empty() {
            return None;
        }
        let canvas = &open.loaded.document.canvases[open.canvas];
        let path = canvas.find(*line)?.as_line()?;
        let places: Vec<diagrand_model::Point> = open
            .points
            .iter()
            .filter_map(|point| path.points.get(*point).copied())
            .collect();
        let one = |part: fn(&diagrand_model::Point) -> f64| {
            let first = part(places.first()?);
            places.iter().all(|at| part(at) == first).then_some(first)
        };
        Some((one(|at| at.x), one(|at| at.y)))
    }

    /// The number a field that is not a property shows: the canvas's
    /// size, its grid's spacing, the gaps of a layout.
    pub(crate) fn typed_number(&self, name: &str) -> Option<f64> {
        let open = self.open.as_ref()?;
        let canvas = &open.loaded.document.canvases[open.canvas];
        match WindowSetting::of(name)? {
            WindowSetting::CanvasWidth => canvas.size.map(|size| size.width),
            WindowSetting::CanvasHeight => canvas.size.map(|size| size.height),
            WindowSetting::GridSpacing => Some(canvas.grid.spacing.unwrap_or(0.0)),
            WindowSetting::LayoutRank => Some(self.layout.rank_gap),
            WindowSetting::LayoutGap => Some(self.layout.gap),
            WindowSetting::SpacingAcross => Some(self.space_by.0),
            WindowSetting::SpacingDown => Some(self.space_by.1),
            WindowSetting::Guide { upright, index } => {
                let guides = if upright {
                    &canvas.vertical_guides
                } else {
                    &canvas.horizontal_guides
                };
                guides.get(index).copied()
            }
            // Not numbers stepped from where they are (a point's fields
            // are stepped by `Command::StepTyped` itself).
            WindowSetting::CanvasName
            | WindowSetting::LayerName
            | WindowSetting::CanvasNote
            | WindowSetting::CanvasScale
            | WindowSetting::CanvasBackground
            | WindowSetting::PointX
            | WindowSetting::PointY
            | WindowSetting::ColorHex
            | WindowSetting::ExportPpi
            | WindowSetting::Search
            | WindowSetting::StencilSearch
            | WindowSetting::StencilName
            | WindowSetting::Equation
            | WindowSetting::BrandText
            | WindowSetting::BrandName
            | WindowSetting::DocumentData(_) => None,
        }
    }

    /// Gives a property of what is selected a value: of as much of it as
    /// the property belongs to, so that with shapes and lines selected a
    /// color for filling goes to the shapes. It is one step to undo.
    pub(crate) fn set(&mut self, name: &'static str, setting: Setting) {
        let Some(open) = &self.open else {
            return;
        };
        // A size stepped while words are typed is stepped for each of them
        // from its own, as Bigger and Smaller are.
        if let (Some(_), "font.size", Setting::Step(by)) = (&self.words, name, &setting) {
            self.ask(ViewCommand::Format(TextFormat::SizeBy(*by)));
            return;
        }
        // Any other property of words, given while words are typed, is
        // theirs, whatever is selected.
        if self.words.is_some() && properties::OF_WORDS.contains(&name) {
            let Some(property) = properties::find(name) else {
                return;
            };
            let value = match setting {
                Setting::To(text) => property.parse(text),
                Setting::Color(parts) => Ok(properties::Value::Color(
                    parts.map(|part| f64::from(part) / 255.0),
                )),
                Setting::Step(_) => return,
            };
            match value {
                Ok(value) => {
                    self.set_words(name, &value);
                }
                Err(message) => self.message = Some(message),
            }
            return;
        }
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
        // A color given to what is not filled, or has no stroke, is no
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
        // While words are typed, a property of words is theirs.
        if self.set_words(name, &value) {
            return;
        }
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

    /// A color was pointed at in the picker for a property. While the
    /// The color a property has now, on the first of what is selected
    /// that has it: what the inspector shows for it.
    pub(crate) fn color_now(&self, name: &str) -> Option<[u8; 4]> {
        let open = self.open.as_ref()?;
        let canvas = &open.shown().canvases[open.canvas];
        // The canvas's background: white where it has none of its own.
        if WindowSetting::of(name) == Some(WindowSetting::CanvasBackground) {
            let [red, green, blue] =
                crate::inspector::background_of(canvas).unwrap_or([255, 255, 255]);
            return Some([red, green, blue, 255]);
        }
        // Where it is Mixed, there is no one color: the picker begins at
        // that of the first thing selected.
        match self.reading(name, canvas)? {
            properties::Reading::One(color) => rgba(&color),
            properties::Reading::Mixed => {
                let property = properties::find(name)?;
                self.inspected(canvas)
                    .into_iter()
                    .find_map(|graphic| property.read(graphic))
                    .as_deref()
                    .and_then(rgba)
            }
        }
    }

    /// pointer is held the color is only tried: the document is shown as
    /// it would be, as a shape is while it is dragged. Let go, the color
    /// is given, in one step.
    pub(crate) fn picked(&mut self, name: &'static str, rgba: [u8; 4], done: bool) {
        // The canvas's background is the canvas's, whatever is selected:
        // tried as it is pointed at, given in one step when let go.
        if WindowSetting::of(name) == Some(WindowSetting::CanvasBackground) {
            let Some(open) = &self.open else {
                return;
            };
            let [red, green, blue, _] = rgba;
            let change = Change::SetCanvas {
                canvas: open.canvas,
                to: CanvasSetting::Background([red, green, blue]),
            };
            if done {
                self.change(&change);
                if self.open.as_ref().is_some_and(|open| open.tried.is_some()) {
                    self.show_tried(None);
                }
            } else {
                let mut scratch = Session::new(Document::clone(open.session.document()));
                let tried = scratch
                    .apply_all(std::slice::from_ref(&change))
                    .is_ok()
                    .then(|| scratch.document().clone());
                self.show_tried(tried);
            }
            return;
        }
        let value = color_value(rgba);
        // A tool's style is set as the color is pointed at: nothing is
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

    /// Does something with the panel a color is chosen in.
    pub(crate) fn color_panel(&mut self, what: PanelDo) {
        match what {
            PanelDo::Open(name, place) => {
                self.finish_color(true);
                self.color_panel = Some(ColorPanel {
                    name,
                    place,
                    color: None,
                    pressed_inside: false,
                });
            }
            PanelDo::Square([red, green, blue, _]) => {
                let alpha = self.panel_color().map_or(255, |[.., alpha]| alpha);
                self.try_color([red, green, blue, alpha]);
            }
            PanelDo::Try(rgba) => self.try_color(rgba),
            PanelDo::Done => self.finish_color(true),
            PanelDo::Cancel => self.finish_color(false),
            PanelDo::Press { inside } => {
                if let Some(panel) = &mut self.color_panel {
                    if inside {
                        panel.pressed_inside = true;
                    } else if !std::mem::take(&mut panel.pressed_inside) {
                        self.finish_color(true);
                    }
                }
            }
        }
    }

    /// Makes the lines selected run the other way, in one step.
    pub(crate) fn reverse(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let lines: Vec<i64> = open
            .selection
            .iter()
            .copied()
            .filter(|id| canvas.find(*id).and_then(Graphic::as_line).is_some())
            .collect();
        if lines.is_empty() {
            return;
        }
        let change = Change::ReverseLines {
            canvas: open.canvas,
            lines,
        };
        self.change(&change);
    }

    /// Fills the shapes selected with a picture chosen in the system's file
    /// dialog, or takes theirs away (4 December 2026). The dialog is made
    /// here and waited on by the worker, as Open's is.
    pub(crate) fn picture(&mut self, what: PictureDo) {
        match what {
            PictureDo::Choose | PictureDo::ChooseBackground => {
                let purpose = if what == PictureDo::Choose {
                    Purpose::Picture
                } else {
                    Purpose::Background
                };
                let dialog = rfd::AsyncFileDialog::new()
                    .set_title("Choose a picture")
                    .add_filter("Picture", &diagrand_engine::session::IMAGE_EXTENSIONS)
                    .pick_file();
                self.send(Request::Choose(
                    purpose,
                    Box::pin(async move { dialog.await.map(|file| file.path().to_owned()) }),
                ));
            }
            PictureDo::Remove => self.give_picture(None),
            PictureDo::RemoveBackground => self.give_canvas_picture(None),
        }
    }

    /// Gives the canvas showing a picture behind everything on it, or with
    /// `None` takes its picture away, in one step.
    pub(crate) fn give_canvas_picture(
        &mut self,
        image: Option<diagrand_engine::session::NewImage>,
    ) {
        let Some(open) = &self.open else {
            return;
        };
        let change = Change::SetCanvasImage {
            canvas: open.canvas,
            image,
        };
        self.change(&change);
    }

    /// Gives the shapes selected a picture, or with `None` takes theirs
    /// away, in one step. Lines, labels and groups among what is selected
    /// are passed over.
    pub(crate) fn give_picture(&mut self, image: Option<diagrand_engine::session::NewImage>) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let shapes: Vec<i64> = self
            .chosen()
            .into_iter()
            .filter(|id| canvas.find(*id).and_then(Graphic::as_shape).is_some())
            .collect();
        if shapes.is_empty() {
            return;
        }
        let change = Change::SetImage {
            canvas: open.canvas,
            graphics: shapes,
            image,
        };
        self.change(&change);
    }

    /// Selects an object from its row in the sidebar, as a click on the
    /// canvas would: in place of what is selected, or added to it, or
    /// taken from it. What is on a layer hidden or locked is not.
    pub(crate) fn pick(&mut self, graphic: i64, adding: bool) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        // At the top of its layer, or in a group there.
        let choosable = canvas.layers.iter().any(|layer| {
            layer.visible
                && !layer.locked
                && layer
                    .graphics
                    .iter()
                    .any(|top| top.id == graphic || top.contains(graphic))
        });
        if !choosable {
            return;
        }
        // What it covers, turned as it is; a line, by its points.
        let extent = canvas.find(graphic).and_then(|found| {
            diagrand_geom::Frame::of(found)
                .map(|frame| frame.extent())
                .or_else(|| found.bounds())
        });
        let mut chosen = open.selection.clone();
        if !adding {
            chosen = vec![graphic];
        } else if let Some(at) = chosen.iter().position(|id| *id == graphic) {
            chosen.remove(at);
        } else {
            chosen.push(graphic);
        }
        let chosen_now = chosen.contains(&graphic);
        self.pressed(Report::Done(Gesture::Select(chosen)));
        // Chosen from its row, it is scrolled into sight, by as little as
        // will do (the owner's wish, 4 December 2026).
        if chosen_now && let Some(extent) = extent {
            self.ask(ViewCommand::Reveal(kurbo::Rect::from(extent)));
        }
    }

    /// Adds a ruler guide to the canvas showing, in its middle, or a step
    /// past the last guide that way if one is there already. One step.
    pub(crate) fn add_guide(&mut self, upright: bool) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let (mut vertical, mut horizontal) = (
            canvas.vertical_guides.clone(),
            canvas.horizontal_guides.clone(),
        );
        let middle = canvas
            .size
            .map_or(diagrand_model::Point::new(100.0, 100.0), |size| {
                diagrand_model::Point::new((size.width / 2.0).round(), (size.height / 2.0).round())
            });
        let (guides, at) = if upright {
            (&mut vertical, middle.x)
        } else {
            (&mut horizontal, middle.y)
        };
        let mut at = at;
        while guides.iter().any(|guide| (guide - at).abs() < 1.0) {
            at += GUIDE_STEP;
        }
        guides.push(at);
        let change = Change::SetGuides {
            canvas: open.canvas,
            vertical,
            horizontal,
        };
        self.change(&change);
    }

    /// Moves a ruler guide of the canvas showing to `to`, or with `None`
    /// takes it away. One step.
    pub(crate) fn change_guide(&mut self, upright: bool, index: usize, to: Option<f64>) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let (mut vertical, mut horizontal) = (
            canvas.vertical_guides.clone(),
            canvas.horizontal_guides.clone(),
        );
        let guides = if upright {
            &mut vertical
        } else {
            &mut horizontal
        };
        if index >= guides.len() {
            return;
        }
        match to {
            Some(at) => guides[index] = at,
            None => {
                guides.remove(index);
            }
        }
        let change = Change::SetGuides {
            canvas: open.canvas,
            vertical,
            horizontal,
        };
        self.change(&change);
    }

    /// Carries out a row of the sidebar dragged and let go by another, in
    /// one step: a canvas or a layer put in another place among its kind,
    /// what is selected (or the object dragged, if it is not) restacked
    /// in front of or behind another object or at the front of a layer,
    /// or moved to another canvas (4 December 2026).
    pub(crate) fn drop_row(&mut self, dropped: diagrand_ui_kit::Dropped) {
        use crate::sidebar::SideRow;
        use diagrand_ui_kit::DropPlace;
        let Some(open) = &self.open else {
            return;
        };
        let showing = open.canvas;
        let canvas = &open.loaded.document.canvases[showing];
        let before = dropped.place == DropPlace::Before;
        // The place among its kind a thing at `from` goes to, let go by
        // the one at `onto`.
        let to = |from: usize, onto: usize| match (before, from < onto) {
            (true, true) => onto - 1,
            (true, false) => onto,
            (false, true) => onto,
            (false, false) => onto + 1,
        };
        // What goes: what is selected if the object dragged is among it,
        // and otherwise that object alone; only what stands on a layer.
        let going = |from: i64| -> Vec<i64> {
            let selection = &open.selection;
            let on_top = |id: &i64| {
                canvas
                    .layers
                    .iter()
                    .any(|layer| layer.graphics.iter().any(|top| top.id == *id))
            };
            if selection.contains(&from) {
                selection.iter().copied().filter(on_top).collect()
            } else {
                vec![from]
            }
        };
        // The frontmost graphic of a layer behind `place` (an index of its
        // graphics, kept back to front) that is not going.
        let behind = |layer: usize, place: usize, going: &[i64]| -> Option<i64> {
            canvas.layers[layer].graphics[..place]
                .iter()
                .rev()
                .map(|graphic| graphic.id)
                .find(|id| !going.contains(id))
        };
        let layer_of = |id: i64| {
            canvas.layers.iter().enumerate().find_map(|(at, layer)| {
                layer
                    .graphics
                    .iter()
                    .position(|graphic| graphic.id == id)
                    .map(|place| (at, place))
            })
        };
        let change = match (SideRow::of(dropped.from), SideRow::of(dropped.onto)) {
            (SideRow::Canvas(from), SideRow::Canvas(onto)) => {
                let to = to(from, onto);
                if to == from {
                    return;
                }
                // The canvas showing stays showing, wherever it now is.
                let now = if showing == from {
                    to
                } else if from < showing && to >= showing {
                    showing - 1
                } else if from > showing && to <= showing {
                    showing + 1
                } else {
                    showing
                };
                if self.change(&Change::MoveCanvas { from, to }) {
                    if let Some(open) = &mut self.open {
                        let canvases = open.loaded.document.canvases.len();
                        open.drawn = vec![None; canvases];
                        open.asked = vec![0; canvases];
                        open.canvas = now;
                    }
                    self.unfolded_layers.clear();
                    self.unfolded_groups.clear();
                    self.want_drawing();
                }
                return;
            }
            // A layer onto another canvas: moved there, or with Option held
            // copied there, in front of its layers.
            (SideRow::Layer(layer), SideRow::Canvas(to)) => {
                let change = Change::LayerToCanvas {
                    canvas: showing,
                    layer,
                    to,
                    keep: dropped.copy,
                };
                if self.change(&change) {
                    self.unfolded_layers.clear();
                }
                return;
            }
            (SideRow::Layer(from), SideRow::Layer(onto)) => Change::MoveLayer {
                canvas: showing,
                layer: from,
                to: to(from, onto),
            },
            // Into a group: what is selected, or the object dragged, at the
            // front of what is in it. (With Option held, it is moved all
            // the same: a copy's IDs are not known until it is made.)
            (SideRow::Object(from), SideRow::Object(group)) if dropped.place == DropPlace::Into => {
                let graphics: Vec<i64> =
                    going(from).into_iter().filter(|id| *id != group).collect();
                Change::IntoGroup {
                    canvas: showing,
                    graphics,
                    group,
                }
            }
            // With Option held, a copy goes there and the original stays,
            // as on the canvas (the owner's word, 4 December 2026).
            (SideRow::Object(from), SideRow::Object(onto)) => {
                let graphics = going(from);
                let Some((layer, place)) = layer_of(onto) else {
                    return;
                };
                // A copy's originals stay, and may be what it goes by.
                let staying: &[i64] = if dropped.copy { &[] } else { &graphics };
                let in_front_of = if before {
                    Some(onto)
                } else {
                    behind(layer, place, staying)
                };
                if dropped.copy {
                    Change::CopyTo {
                        canvas: showing,
                        graphics,
                        layer,
                        in_front_of,
                    }
                } else {
                    Change::Restack {
                        canvas: showing,
                        graphics,
                        layer,
                        in_front_of,
                    }
                }
            }
            (SideRow::Object(from), SideRow::Layer(layer)) => {
                let graphics = going(from);
                let staying: &[i64] = if dropped.copy { &[] } else { &graphics };
                let in_front_of = behind(layer, canvas.layers[layer].graphics.len(), staying);
                if dropped.copy {
                    Change::CopyTo {
                        canvas: showing,
                        graphics,
                        layer,
                        in_front_of,
                    }
                } else {
                    Change::Restack {
                        canvas: showing,
                        graphics,
                        layer,
                        in_front_of,
                    }
                }
            }
            (SideRow::Object(from), SideRow::Canvas(to)) if dropped.copy => {
                // Pasted there, where it is here.
                let Ok(clip) = open.session.copy(showing, &going(from)) else {
                    return;
                };
                Change::Paste {
                    canvas: to,
                    clip,
                    by: Vec2::ZERO,
                }
            }
            (SideRow::Object(from), SideRow::Canvas(to)) => Change::MoveToCanvas {
                canvas: showing,
                graphics: going(from),
                to,
            },
            _ => return,
        };
        self.change(&change);
    }

    /// The shapes selected that have a picture.
    pub(crate) fn with_pictures(&self) -> Vec<i64> {
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        self.chosen()
            .into_iter()
            .filter(|id| {
                canvas
                    .find(*id)
                    .and_then(Graphic::as_shape)
                    .is_some_and(|shape| shape.image.is_some())
            })
            .collect()
    }

    /// Asks the worker how large the pictures of the shapes selected are
    /// of themselves, for Natural Size: reading a picture can take a
    /// moment.
    pub(crate) fn ask_natural_sizes(&mut self) {
        let graphics = self.with_pictures();
        let Some(open) = &self.open else {
            return;
        };
        if graphics.is_empty() {
            return;
        }
        let request = Request::PictureSizes {
            document: open.loaded.clone(),
            canvas: open.canvas,
            graphics,
        };
        self.send(request);
    }

    /// Makes each shape the size of its picture, about its middle, as Make
    /// Same Size does, in one step.
    pub(crate) fn give_natural_sizes(&mut self, sizes: &[(i64, (f64, f64))]) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = &open.loaded.document.canvases[open.canvas];
        let changes: Vec<Change> = sizes
            .iter()
            .filter_map(|(id, (width, height))| {
                let bounds = canvas.find(*id)?.as_shape()?.bounds;
                let middle = bounds.center();
                let natural = diagrand_model::Rect::new(
                    middle.x - width / 2.0,
                    middle.y - height / 2.0,
                    *width,
                    *height,
                );
                (natural != bounds).then_some(Change::SetBounds {
                    canvas: open.canvas,
                    graphic: *id,
                    bounds: natural,
                })
            })
            .collect();
        if !changes.is_empty() {
            self.carry_or_try(changes, true);
        }
    }

    /// Does something with the panel an equation is edited in (Plan/20,
    /// section 6), as the color panel does with colors.
    pub(crate) fn equation_panel(&mut self, what: EquationDo) {
        match what {
            EquationDo::Open(graphic, place) => {
                self.finish_equation(true);
                let Some(open) = &self.open else {
                    return;
                };
                let canvas = &open.session.document().canvases[open.canvas];
                // Only for words that are an equation: a press on the row's
                // name, which ticks nothing, opens nothing.
                let Some(shape) = canvas
                    .find(graphic)
                    .and_then(Graphic::as_shape)
                    .filter(|shape| shape.equation)
                else {
                    return;
                };
                let was = shape
                    .text
                    .rtf
                    .as_deref()
                    .map(|rtf| diagrand_text::rtf::read_shared(rtf).attributed.text.clone())
                    .unwrap_or_default();
                self.equation_panel = Some(EquationPanel {
                    graphic,
                    place,
                    latex: was.clone(),
                    was,
                    pressed_inside: false,
                });
            }
            EquationDo::Done => self.finish_equation(true),
            EquationDo::Cancel => self.finish_equation(false),
            EquationDo::Press { inside } => {
                if let Some(panel) = &mut self.equation_panel {
                    if inside {
                        panel.pressed_inside = true;
                    } else if !std::mem::take(&mut panel.pressed_inside) {
                        self.finish_equation(true);
                    }
                }
            }
        }
    }

    /// Something was typed in the panel an equation is edited in: it is
    /// tried on the drawing, as a color pointed at in its panel is.
    pub(crate) fn equation_typed(&mut self, latex: String) {
        let Some(panel) = &mut self.equation_panel else {
            return;
        };
        panel.latex = latex;
        let change = self.equation_change();
        let Some(open) = &self.open else {
            return;
        };
        let mut scratch = Session::new(Document::clone(open.session.document()));
        let tried = change
            .and_then(|change| scratch.apply(&change).ok())
            .map(|_| scratch.document().clone());
        self.show_tried(tried);
    }

    /// The change that gives the shape the words typed in the panel, if
    /// they differ from what it has.
    fn equation_change(&self) -> Option<Change> {
        let panel = self.equation_panel.as_ref()?;
        let open = self.open.as_ref()?;
        (panel.latex != panel.was).then(|| Change::Set {
            canvas: open.canvas,
            graphics: vec![panel.graphic],
            property: "text".to_owned(),
            value: properties::Value::Text(panel.latex.clone()),
        })
    }

    /// Closes the panel an equation is edited in, if it is open: keeping
    /// what was typed, in one step, or putting back what there was.
    pub(crate) fn finish_equation(&mut self, keep: bool) {
        let change = self.equation_change().filter(|_| keep);
        if self.equation_panel.take().is_none() {
            return;
        }
        if self.keys
            == Keys::Field(Field {
                name: WindowSetting::Equation.name(),
                draft: None,
            })
        {
            self.keys = Keys::Commands;
        }
        let tried = self.open.as_ref().is_some_and(|open| open.tried.is_some());
        match change {
            Some(change) => {
                if self.carry_out(&change).is_none() && tried {
                    self.show_tried(None);
                }
            }
            None if tried => self.show_tried(None),
            None => {}
        }
    }

    /// The color the panel shows: the one chosen in it, or the one its
    /// property has now.
    pub(crate) fn panel_color(&self) -> Option<[u8; 4]> {
        let panel = self.color_panel.as_ref()?;
        panel.color.or_else(|| self.color_now(panel.name))
    }

    /// Whether a property's color can only be given, not tried on the
    /// drawing: a drawing tool's style, and the words being typed.
    fn given_not_tried(&self, name: &str) -> bool {
        WindowSetting::of(name) != Some(WindowSetting::CanvasBackground)
            && (self.template().is_some()
                || (self.words.is_some() && properties::OF_WORDS.contains(&name)))
    }

    /// Shows a color chosen in the panel on the drawing, without giving
    /// it.
    fn try_color(&mut self, rgba: [u8; 4]) {
        let Some(panel) = &mut self.color_panel else {
            return;
        };
        panel.color = Some(rgba);
        let name = panel.name;
        if !self.given_not_tried(name) {
            self.picked(name, rgba, false);
        }
    }

    /// Closes the panel a color is chosen in, if it is open: keeping the
    /// color chosen in it, in one step, or putting back what there was.
    pub(crate) fn finish_color(&mut self, keep: bool) {
        let Some(panel) = self.color_panel.take() else {
            return;
        };
        match (keep, panel.color) {
            (true, Some(rgba)) => self.picked(panel.name, rgba, true),
            _ => {
                if self.open.as_ref().is_some_and(|open| open.tried.is_some()) {
                    self.show_tried(None);
                }
            }
        }
    }

    /// The opacity of a color property set from its slider: tried on the
    /// drawing while it is dragged, given in one step when it is let go.
    /// Each thing keeps its own color, only how much of it shows changes.
    pub(crate) fn opacity(&mut self, name: &'static str, share: f64, done: bool) {
        let alpha = (share.clamp(0.0, 1.0) * 255.0).round() as u8;
        // A tool's style and words being typed have one color: theirs.
        if self.given_not_tried(name) {
            if done && let Some([red, green, blue, _]) = self.color_now(name) {
                self.picked(name, [red, green, blue, alpha], true);
            }
            return;
        }
        let (Some(open), Some(property)) = (&self.open, properties::find(name)) else {
            return;
        };
        let canvas = open.canvas;
        let on = &open.session.document().canvases[canvas];
        // What is selected, by the color each has now.
        let mut by_color: Vec<([u8; 4], Vec<i64>)> = Vec::new();
        for id in &open.selection {
            let Some(color) = on
                .find(*id)
                .and_then(|graphic| property.read(graphic))
                .as_deref()
                .and_then(rgba)
            else {
                continue;
            };
            let [red, green, blue, _] = color;
            let color = [red, green, blue, alpha];
            match by_color.iter_mut().find(|(seen, _)| *seen == color) {
                Some((_, ids)) => ids.push(*id),
                None => by_color.push((color, vec![*id])),
            }
        }
        let Some((first, _)) = by_color.first() else {
            return;
        };
        // What has no fill or no stroke is given one, as for a color.
        let mut changes: Vec<Change> = self
            .changes_to_set(name, color_value(*first))
            .into_iter()
            .filter(|change| !matches!(change, Change::Set { property, .. } if property == name))
            .collect();
        for (color, graphics) in by_color {
            changes.push(Change::Set {
                canvas,
                graphics,
                property: name.to_owned(),
                value: color_value(color),
            });
        }
        self.carry_or_try(changes, done);
    }

    /// Turns each shape selected so many degrees clockwise from where it
    /// is, as one step: each from its own turn, kept from 0 to 360.
    pub(crate) fn turn(&mut self, by: f64) {
        let (Some(open), Some(property)) = (&self.open, properties::find("rotation")) else {
            return;
        };
        let canvas = open.canvas;
        let on = &open.session.document().canvases[canvas];
        // What is selected, by the turn it will have.
        let mut by_turn: Vec<(f64, Vec<i64>)> = Vec::new();
        for id in self.chosen() {
            let Some(now) = on
                .find(id)
                .and_then(|graphic| property.read(graphic))
                .and_then(|now| now.parse::<f64>().ok())
            else {
                continue;
            };
            let turned = (now + by).rem_euclid(360.0);
            match by_turn.iter_mut().find(|(seen, _)| *seen == turned) {
                Some((_, ids)) => ids.push(id),
                None => by_turn.push((turned, vec![id])),
            }
        }
        let changes: Vec<Change> = by_turn
            .into_iter()
            .map(|(turned, graphics)| Change::Set {
                canvas,
                graphics,
                property: "rotation".to_owned(),
                value: properties::Value::Number(turned),
            })
            .collect();
        if !changes.is_empty() {
            self.carry_or_try(changes, true);
        }
    }

    /// Locks what is selected against change, or unlocks it. One step.
    pub(crate) fn lock(&mut self, on: bool) {
        let changes = self.changes_to_set("locked", properties::Value::Flag(on));
        if !changes.is_empty() {
            self.carry_or_try(changes, true);
        }
    }

    /// Turns what is selected over, from how it is now: a shape where it
    /// is, a group as a whole (the engine's `Flip`). Labels are left out.
    /// One step.
    pub(crate) fn flip(&mut self, axis: Axis) {
        let Some(open) = &self.open else {
            return;
        };
        let canvas = open.canvas;
        let on = &open.session.document().canvases[canvas];
        let graphics: Vec<i64> = self
            .chosen()
            .into_iter()
            .filter(|id| {
                on.find(*id).is_some_and(|graphic| {
                    graphic
                        .as_shape()
                        .is_none_or(|shape| shape.label_of.is_none())
                })
            })
            .collect();
        if graphics.is_empty() {
            return;
        }
        self.change(&Change::Flip {
            canvas,
            graphics,
            across: axis == Axis::Across,
        });
    }

    /// Turns each shape selected to so many degrees, from the slider in the
    /// inspector: tried on the drawing while it is dragged, given in one
    /// step when it is let go. Kept from 0 to 360.
    pub(crate) fn set_turn(&mut self, degrees: f64, done: bool) {
        let turn = (degrees.round()).rem_euclid(360.0);
        let value = properties::Value::Number(turn);
        // A drawing tool's style has a turn of its own.
        if self.template().is_some() {
            if done {
                self.set_value("rotation", value);
            }
            return;
        }
        let changes = self.changes_to_set("rotation", value);
        if !changes.is_empty() {
            self.carry_or_try(changes, done);
        }
    }

    /// Gives the labels selected an angle, from the slider: tried as it is
    /// dragged, and one step when let go.
    /// Gives what is selected a number from a slider: tried as it is
    /// dragged, and one step when let go.
    pub(crate) fn set_slid(&mut self, name: &'static str, value: f64, done: bool) {
        let changes = self.changes_to_set(name, properties::Value::Number(value));
        if !changes.is_empty() {
            self.carry_or_try(changes, done);
        }
    }

    pub(crate) fn set_label_angle(&mut self, degrees: f64, done: bool) {
        let value = properties::Value::Number(degrees.round().clamp(-180.0, 180.0));
        let changes = self.changes_to_set("label.angle", value);
        if !changes.is_empty() {
            self.carry_or_try(changes, done);
        }
    }

    /// Carries out changes in one step, or with `done` false only shows
    /// the document as they would leave it.
    fn carry_or_try(&mut self, changes: Vec<Change>, done: bool) {
        let Some(open) = &mut self.open else {
            return;
        };
        if !done {
            let mut scratch = Session::new(Document::clone(open.session.document()));
            let tried = (!changes.is_empty() && scratch.apply_all(&changes).is_ok())
                .then(|| scratch.document().clone());
            self.show_tried(tried);
            return;
        }
        let was_trying = open.tried.is_some();
        match open.session.apply_all(&changes) {
            Ok(report) if !report.changes.is_empty() => {
                self.message = None;
                self.changed();
            }
            Ok(_) if was_trying => self.show_tried(None),
            Ok(_) => {}
            Err(error) => {
                self.message = Some(error.to_string());
                if was_trying {
                    self.show_tried(None);
                }
            }
        }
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
        // Choosing the layer new things go on is no step to undo, and no
        // change to save for (the owner's word, 4 December 2026): it is
        // kept, and written with the document when it is next saved.
        if let Command::Layer(layer, LayerDo::Activate) = command {
            let Some(open) = &mut self.open else {
                return;
            };
            let was_edited = open.edited();
            match open.session.choose_layer(open.canvas, layer) {
                Ok(true) => {
                    if !was_edited {
                        open.saved = open.session.document().clone();
                    }
                    self.changed();
                }
                Ok(false) => {}
                Err(error) => self.message = Some(error.to_string()),
            }
            return;
        }
        let Some(open) = &self.open else {
            return;
        };
        let canvas = open.canvas;
        let change = match command {
            Command::AddLayer(to) => Change::AddLayer {
                canvas: to,
                name: None,
            },
            Command::DeleteLayer(layer) => Change::DeleteLayer { canvas, layer },
            Command::Layer(layer, what) => match what {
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
            // The new canvas is like the one showing: its size, its grid.
            // And the brand's background, as one step.
            Command::AddCanvas => {
                let add = Change::AddCanvas {
                    name: None,
                    like: Some(canvas),
                };
                match self.brand.brand.background {
                    Some(rgb) => Change::Together(vec![
                        add,
                        Change::SetCanvas {
                            canvas: open.loaded.document.canvases.len(),
                            to: CanvasSetting::Background(rgb),
                        },
                    ]),
                    None => add,
                }
            }
            Command::DeleteCanvas => Change::DeleteCanvas { canvas },
            Command::DeleteCanvasAt(at) => Change::DeleteCanvas { canvas: at },
            Command::MoveToLayer(layer) => Change::Relayer {
                canvas,
                graphics: self.chosen(),
                layer,
            },
            _ => return,
        };
        let Some(report) = self.carry_out(&change) else {
            return;
        };
        // A canvas that has just been made is the one to look at, and so
        // is one just given a layer: only the canvas showing lists its
        // layers.
        if command == Command::AddCanvas
            && let Some(made) = report.changes.first()
        {
            self.turn_to(made.canvas);
        }
        if let Command::AddLayer(to) = command
            && to != canvas
        {
            self.turn_to(to);
        }
        // A canvas taken away before the one showing moves it up a place:
        // it is still the one shown.
        if let Command::DeleteCanvasAt(at) = command
            && at < canvas
            && let Some(open) = &mut self.open
        {
            open.canvas = canvas - 1;
            self.want_drawing();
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
            // The two things selected exchange places, whatever lines and
            // labels are selected with them; what was selected stays so.
            Command::Swap => {
                let on = &open.session.document().canvases[canvas];
                if let Some((first, second)) = self.to_swap() {
                    match diagrand_engine::swap(on, canvas, first, second) {
                        Ok(swap) => {
                            self.change(&swap);
                        }
                        Err(error) => self.message = Some(error.to_string()),
                    }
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
            Command::AlignToGrid => {
                self.change(&Change::AlignToGrid { canvas, graphics });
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
            Command::SpaceBy(axis) => {
                let gap = match axis {
                    Axis::Across => self.space_by.0,
                    Axis::Down => self.space_by.1,
                };
                self.change(&Change::Distribute {
                    canvas,
                    graphics,
                    axis,
                    gap: Some(gap),
                });
            }
            Command::SameSizeBoth => {
                let changes = [Axis::Across, Axis::Down]
                    .into_iter()
                    .map(|axis| Change::MatchSize {
                        canvas,
                        graphics: graphics.clone(),
                        axis,
                    })
                    .collect();
                self.carry_or_try(changes, true);
            }
            Command::SameSize(axis) => {
                self.change(&Change::MatchSize {
                    canvas,
                    graphics,
                    axis,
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
    /// The two things Arrange ▸ Swap would have exchange places: of what
    /// is selected, what is neither a line nor a line's label, if that is
    /// exactly two. **Lines and labels selected with them do not count**
    /// (the owner's rule, 6 December 2026: "For the purposes of swap,
    /// lines and line labels are not swappable objects. So the menu
    /// should be enabled if exactly two shapes are selected, regardless
    /// of how many lines and line labels are selected"): a box dragged
    /// round two steps of a flow takes in the line between them.
    pub(crate) fn to_swap(&self) -> Option<(i64, i64)> {
        let open = self.open.as_ref()?;
        let canvas = &open.loaded.document.canvases[open.canvas];
        let things: Vec<i64> = self
            .chosen()
            .iter()
            .copied()
            .filter(|id| {
                canvas.find(*id).is_some_and(|graphic| {
                    graphic.as_line().is_none()
                        && !graphic
                            .as_shape()
                            .is_some_and(|shape| shape.label_of.is_some())
                })
            })
            .collect();
        match things[..] {
            [first, second] => Some((first, second)),
            _ => None,
        }
    }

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

/// A color as the engine's table of properties takes it.
fn color_value(rgba: [u8; 4]) -> properties::Value {
    properties::Value::Color(rgba.map(|part| f64::from(part) / 255.0))
}

/// How far apart guides added one after another are, in points.
const GUIDE_STEP: f64 = 20.0;

/// The fields of the ruler guides in the Canvas tab, upright and level,
/// by their places: a field's name is fixed, so there are as many as a
/// canvas is likely to have, and any more are counted and not listed.
pub(crate) const GUIDE_FIELDS: [[&str; 12]; 2] = [
    [
        "guide.upright.0",
        "guide.upright.1",
        "guide.upright.2",
        "guide.upright.3",
        "guide.upright.4",
        "guide.upright.5",
        "guide.upright.6",
        "guide.upright.7",
        "guide.upright.8",
        "guide.upright.9",
        "guide.upright.10",
        "guide.upright.11",
    ],
    [
        "guide.level.0",
        "guide.level.1",
        "guide.level.2",
        "guide.level.3",
        "guide.level.4",
        "guide.level.5",
        "guide.level.6",
        "guide.level.7",
        "guide.level.8",
        "guide.level.9",
        "guide.level.10",
        "guide.level.11",
    ],
];
