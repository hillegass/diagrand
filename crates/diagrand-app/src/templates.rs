//! The style each drawing tool draws in: a graphic of its own kind, on no
//! canvas, that what the tool makes is made like.
//!
//! OmniGraffle's way, as the owner described it on 2 December 2026: while
//! a drawing tool is in hand the inspector shows the graphic not yet
//! drawn, and what is set there is what the tool draws with, from then on.
//! What is remembered is the style a graphic was drawn with: a line made
//! wider after it was drawn leaves the tool as it was.

use super::*;

/// One template to a drawing tool.
#[derive(Clone)]
pub(crate) struct Templates {
    shape: Arc<Graphic>,
    line: Arc<Graphic>,
    text: Arc<Graphic>,
}

impl Templates {
    /// Each as the engine makes it with nothing said of its style, so that
    /// a tool whose style nobody has touched draws as it always did.
    pub(crate) fn new() -> Self {
        let mut session = Session::new(Document::clone(&work::fresh().document));
        let mut made = |change: Change| -> Arc<Graphic> {
            let report = session.apply(&change).expect("made on an empty canvas");
            let id = report.changes[0].graphic.expect("a graphic was made");
            Arc::new(
                session.document().canvases[0]
                    .find(id)
                    .expect("made")
                    .clone(),
            )
        };
        Self {
            shape: made(Change::AddShape {
                canvas: 0,
                shape: "Rectangle".to_owned(),
                bounds: diagrand_model::Rect::new(0.0, 0.0, 100.0, 60.0),
                name: None,
                text: None,
            }),
            line: made(Change::DrawLine {
                canvas: 0,
                tail: EndPlace::Free(diagrand_model::Point::new(0.0, 200.0)),
                head: EndPlace::Free(diagrand_model::Point::new(100.0, 200.0)),
            }),
            text: made(Change::AddText {
                canvas: 0,
                at: diagrand_model::Point::new(0.0, 300.0),
                size: None,
                text: "Text".to_owned(),
                name: None,
            }),
        }
    }

    /// The template of a tool, if it draws.
    pub(crate) fn of(&self, tool: Mode) -> Option<&Arc<Graphic>> {
        match tool {
            Mode::Select => None,
            Mode::Shape => Some(&self.shape),
            Mode::Line => Some(&self.line),
            Mode::Text => Some(&self.text),
        }
    }

    fn of_mut(&mut self, tool: Mode) -> Option<&mut Arc<Graphic>> {
        match tool {
            Mode::Select => None,
            Mode::Shape => Some(&mut self.shape),
            Mode::Line => Some(&mut self.line),
            Mode::Text => Some(&mut self.text),
        }
    }

    /// Gives a property of a tool's template a value. A colour given to a
    /// fill or a stroke there is none of turns it on, as it does for what
    /// is selected. Returns whether anything changed.
    pub(crate) fn set(&mut self, tool: Mode, name: &str, value: &properties::Value) -> bool {
        let (Some(template), Some(property)) = (self.of_mut(tool), properties::find(name)) else {
            return false;
        };
        let before = Graphic::clone(template);
        let graphic = Arc::make_mut(template);
        let turn_on = match name {
            "fill.color" => Some(("fill", "none", "solid")),
            "stroke.color" | "stroke.width" => Some(("stroke", "none", "single")),
            _ => None,
        };
        if let Some((switch, off, on)) = turn_on
            && let Some(switch) = properties::find(switch)
            && switch.read(graphic).as_deref() == Some(off)
        {
            properties::set_on(graphic, switch, &properties::Value::Choice(on.to_owned()));
        }
        properties::set_on(graphic, property, value);
        *graphic != before
    }

    /// The command that makes what a gesture drew, made in the style of
    /// the tool that drew it. Any other command is left as it is.
    pub(crate) fn styled(&self, change: Change) -> Change {
        let like = match &change {
            Change::AddShape { .. } => &self.shape,
            Change::DrawLine { .. } | Change::AddLine { .. } => &self.line,
            Change::AddText { .. } => &self.text,
            _ => return change,
        };
        Change::Like {
            made: Box::new(change),
            like: like.clone(),
        }
    }
}
