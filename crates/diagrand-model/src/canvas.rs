//! Canvases and their layers.

use std::sync::Arc;

use diagrand_format::plist_io::Dictionary;

use crate::color::Color;
use crate::geometry::{BezPath, Rect, Size};
use crate::graphic::Graphic;
use crate::issue::{Issue, IssueKind};
use crate::raw::{self, Fields, Node, Source, Written};

/// How a canvas takes its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CanvasSizing {
    /// A set size.
    Fixed,
    /// Grows to hold its contents.
    Flexible,
    /// Without edges.
    Infinite,
    /// A `CanvasSizingMode` Diagrand does not know.
    Other(i64),
}

impl CanvasSizing {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Flexible => "flexible",
            Self::Infinite => "infinite",
            Self::Other(_) => "other",
        }
    }
}

/// One canvas: a page of the document. The file calls it a sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Canvas {
    /// Unique within the document.
    pub id: i64,
    pub name: String,
    /// The size in points. `None` in old files, which size a canvas by pages.
    pub size: Option<Size>,
    /// How the canvas takes its size. Read by [`Canvas::sizing`] and set by
    /// [`Canvas::set_sizing`] alone, so that it cannot be changed without
    /// `grows` being kept in step.
    sizing: CanvasSizing,
    /// Which ways the canvas may grow: OmniGraffle's `AutoAdjust`, a bit
    /// for each of the four ways, 15 for all and 0 for none. Its own
    /// flexible canvases and those without edges say 15, and **a canvas
    /// without edges that says nothing here it takes for a fixed one a
    /// point across** (`corpus/probes/edgeless2.graffle`, 4 December 2026).
    grows: i64,
    /// The layers, front to back, as OmniGraffle's sidebar lists them. There
    /// is always at least one.
    pub layers: Vec<Arc<Layer>>,
    /// Which layer new graphics go on: an index into `layers`.
    pub active_layer: usize,
    /// The graphic that paints the canvas itself.
    pub background: Option<Arc<Graphic>>,
    /// The color of the canvas in the oldest documents, which have no
    /// background graphic to say it. Read only: it is written back as it
    /// was read.
    canvas_color: Option<Color>,
    pub grid: Grid,
    /// The x positions of the vertical ruler guides.
    pub vertical_guides: Vec<f64>,
    /// The y positions of the horizontal ruler guides.
    pub horizontal_guides: Vec<f64>,
    /// The ruler scale, as OmniGraffle writes it: `1 in = 1 ft`.
    pub display_scale: Option<String>,
    /// A note kept with the canvas, plain words, drawn nowhere: its Canvas
    /// Data. Kept in its `UserInfo` under [`CANVAS_NOTE_KEY`], where
    /// OmniGraffle leaves a key it does not know; what key OmniGraffle
    /// keeps its own canvas notes under is not known (4 December 2026).
    pub note: Option<String>,
    /// What Diagrand keeps of its own in the canvas's `UserInfo`.
    own: CanvasOwn,
    /// The outlines this canvas defines for its own shapes to name. Read
    /// only: they are written back as they were read.
    custom_shapes: Arc<Vec<CustomShape>>,
    /// How many layers the file gave it; none for a canvas made here. A
    /// graphic's `Layer` key that named no layer is written back as it was
    /// only while this is still how many there are.
    layers_read: usize,
    source: Source,
    /// Where each graphic is, by its ID, for `find`.
    places: Places,
}

/// Where each graphic of a canvas was when it was last looked for, by ID:
/// what makes `Canvas::find` quick on a canvas of thousands (4 December
/// 2026: looking graphics up was a fifth of drawing a canvas of 6,000).
///
/// It is never trusted. The layers are anyone's to change, so it may be out
/// of date: each place it gives is looked at, and taken only if the graphic
/// there has the ID asked for. Where it gives none, or a wrong one, the
/// canvas is searched as it always was, and if the graphic is found there
/// the places are worked out again. So `find` gives what a search gives,
/// whatever was changed, but for two graphics of one ID, which no document
/// should have (`check`'s `duplicate-id`): a canvas that has them when its
/// places are worked out keeps none, and is searched, so that the first is
/// the one found; two made so later may be found either way.
#[derive(Default)]
struct Places(std::sync::Mutex<Option<Arc<PlaceIndex>>>);

/// The places of a canvas's graphics, or `None` where IDs repeat.
type PlaceIndex = Option<std::collections::HashMap<i64, Place>>;

/// A graphic's place: its layer, its place among the layer's graphics,
/// and its place in each group on the way down to it.
struct Place {
    layer: u32,
    top: u32,
    deeper: Box<[u32]>,
}

impl Places {
    fn index(&self) -> Option<Arc<PlaceIndex>> {
        self.0.lock().ok()?.clone()
    }

    fn set(&self, index: Arc<PlaceIndex>) {
        if let Ok(mut places) = self.0.lock() {
            *places = Some(index);
        }
    }
}

/// A copy of a canvas begins with the places of the one it copies, which
/// are right for it until it is changed.
impl Clone for Places {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.index()))
    }
}

/// The places say nothing of what a canvas is.
impl PartialEq for Places {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for Places {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Places")
    }
}

/// An outline defined by a canvas, which its shapes refer to by name.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomShape {
    pub name: String,
    /// The outline, in a frame whose origin is the centre of a shape's bounds
    /// and whose unit is their full width and height.
    pub outline: BezPath,
    /// Where text goes, in fractions of the frame from its top left corner.
    pub text_area: Option<Rect>,
}

impl CustomShape {
    fn read(dict: &Dictionary) -> Option<Self> {
        Some(Self {
            name: raw::string(dict, "ShapeName")?,
            outline: raw::path(dict, "StrokePath")?,
            // Imported outlines state an empty text area, meaning none.
            text_area: raw::rect(dict, "TextBounds")
                .filter(|area| area.width > 0.0 && area.height > 0.0),
        })
    }
}

impl Canvas {
    /// Every key of a canvas's dictionary that the model reads. In a document
    /// of the old layout these are the keys of the root that belong to the
    /// canvas and not to the document.
    pub(crate) const KEYS: &[&str] = &[
        "UniqueID",
        "SheetTitle",
        "CanvasSize",
        "CanvasSizingMode",
        "AutoAdjust",
        "ActiveLayerIndex",
        "VerticalGuides",
        "HorizontalGuides",
        "DisplayScale",
        "ExportShapes",
        "Layers",
        "GraphicsList",
        "BackgroundGraphic",
        "GridInfo",
        "CanvasColor",
    ];

    /// An empty canvas with one layer.
    pub fn new(id: i64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            ..Self::parse_shallow(&Dictionary::new(), Source::New)
        }
    }

    /// The outline a canvas defines under a name, if it defines one.
    pub fn custom_shape(&self, name: &str) -> Option<&CustomShape> {
        self.custom_shapes.iter().find(|shape| shape.name == name)
    }

    /// The color of the canvas itself, where the document states one apart
    /// from a background graphic. Schema version 4 did.
    pub fn canvas_color(&self) -> Option<&Color> {
        self.canvas_color.as_ref()
    }

    /// Every top-level graphic, back to front across all layers: the order
    /// they are painted in.
    pub fn graphics(&self) -> impl Iterator<Item = &Arc<Graphic>> {
        self.layers.iter().rev().flat_map(|layer| &layer.graphics)
    }

    /// Calls `visit` for every graphic at every level of nesting, back to
    /// front, with its depth.
    pub fn walk<'a>(&'a self, mut visit: impl FnMut(&'a Graphic, usize)) {
        for graphic in self.graphics() {
            graphic.walk(0, &mut visit);
        }
    }

    /// The graphic with an ID, at any level of nesting.
    pub fn find(&self, id: i64) -> Option<&Graphic> {
        let index = match self.places.index() {
            Some(index) => index,
            None => {
                let index = Arc::new(self.place_index());
                self.places.set(Arc::clone(&index));
                index
            }
        };
        if let Some(places) = index.as_ref()
            && let Some(found) = places.get(&id).and_then(|place| self.at(place))
            && found.id == id
        {
            return Some(found);
        }
        let found = self.graphics().find_map(|graphic| graphic.find(id));
        // Found where the places did not say: they are out of date.
        if found.is_some() && index.is_some() {
            self.places.set(Arc::new(self.place_index()));
        }
        found
    }

    /// The graphic at a place, if there is one there.
    fn at(&self, place: &Place) -> Option<&Graphic> {
        let layer = self.layers.get(place.layer as usize)?;
        let mut graphic: &Graphic = layer.graphics.get(place.top as usize)?;
        for step in &place.deeper {
            graphic = graphic.members().get(*step as usize)?;
        }
        Some(graphic)
    }

    /// Where every graphic is now, in one walk; `None` if two have one ID.
    fn place_index(&self) -> PlaceIndex {
        fn visit(
            graphic: &Graphic,
            layer: u32,
            top: u32,
            path: &mut Vec<u32>,
            places: &mut std::collections::HashMap<i64, Place>,
        ) -> bool {
            let place = Place {
                layer,
                top,
                deeper: path.as_slice().into(),
            };
            if places.insert(graphic.id, place).is_some() {
                return false;
            }
            for (at, member) in graphic.members().iter().enumerate() {
                path.push(at as u32);
                let alone = visit(member, layer, top, path, places);
                path.pop();
                if !alone {
                    return false;
                }
            }
            true
        }
        let mut places = std::collections::HashMap::new();
        let mut path = Vec::new();
        for (layer, on) in self.layers.iter().enumerate() {
            for (top, graphic) in on.graphics.iter().enumerate() {
                if !visit(graphic, layer as u32, top as u32, &mut path, &mut places) {
                    return None;
                }
            }
        }
        Some(places)
    }

    /// Edits the graphic with an ID, at any level of nesting. Returns whether
    /// there is one.
    ///
    /// Only the layer and the groups on the way to the graphic are copied;
    /// everything else stays shared with other snapshots of the document.
    pub fn modify(&mut self, id: i64, edit: impl FnOnce(&mut Graphic)) -> bool {
        for layer in &mut self.layers {
            let holder = layer
                .graphics
                .iter()
                .position(|graphic| graphic.contains(id));
            if let Some(holder) = holder {
                let layer = Arc::make_mut(layer);
                return Graphic::modify_within(&mut layer.graphics[holder], id, edit);
            }
        }
        false
    }

    pub(crate) fn forget_source(&mut self) {
        self.source = Source::New;
        self.grid.source = Source::New;
        self.own.source = Source::New;
        if let Some(background) = &mut self.background {
            Arc::make_mut(background).forget_source();
        }
        for layer in &mut self.layers {
            let layer = Arc::make_mut(layer);
            layer.source = Source::New;
            for graphic in &mut layer.graphics {
                Arc::make_mut(graphic).forget_source();
            }
        }
    }

    /// Reads a canvas and everything on it.
    pub(crate) fn read(dict: &Dictionary, issues: &mut Vec<Issue>) -> Self {
        let source = Source::read(dict, |key, value| match key {
            "BackgroundGraphic" | "GridInfo" | "UserInfo" => value.as_dictionary().is_some(),
            "Layers" | "GraphicsList" => raw::as_dictionaries(value).is_some(),
            _ => false,
        });
        let mut canvas = Self::parse_shallow(dict, source);

        if let Some(layers) = raw::dictionaries(dict, "Layers") {
            if !layers.is_empty() {
                canvas.layers = layers.into_iter().map(Layer::parse).map(Arc::new).collect();
            }
        } else if dict.contains_key("Layers") {
            issues.push(Issue::document(
                IssueKind::MalformedList,
                "`Layers` is not a list of layers; it is kept but not read".into(),
            ));
        }
        canvas.layers_read = canvas.layers.len();

        canvas.background = raw::dictionary(dict, "BackgroundGraphic")
            .map(|background| Arc::new(Graphic::read(background, 0, issues)));

        if let Some(graphics) = raw::dictionaries(dict, "GraphicsList") {
            let last = canvas.layers.len() as i64 - 1;
            for graphic in graphics {
                let stated = raw::integer(graphic, "Layer").unwrap_or(0);
                let graphic = Graphic::read(graphic, 0, issues);
                if !(0..=last).contains(&stated) {
                    issues.push(Issue::graphic(
                        IssueKind::LayerOutOfRange,
                        graphic.id,
                        format!("names layer {stated}, but the canvas has only {}", last + 1),
                    ));
                }
                let layer = Arc::make_mut(&mut canvas.layers[stated.clamp(0, last) as usize]);
                layer.graphics.push(Arc::new(graphic));
            }
            // The file lists graphics front to back; layers hold them back to front.
            for layer in &mut canvas.layers {
                Arc::make_mut(layer).graphics.reverse();
            }
        } else if dict.contains_key("GraphicsList") {
            issues.push(Issue::document(
                IssueKind::MalformedList,
                "`GraphicsList` is not a list of graphics; it is kept but not read".into(),
            ));
        }
        canvas
    }

    /// Every way a canvas may grow, as [`Canvas::grows`] says it.
    pub const GROWS_EVERY_WAY: i64 = 15;

    /// How the canvas takes its size.
    pub fn sizing(&self) -> CanvasSizing {
        self.sizing
    }

    /// Which ways the canvas may grow, as the file says it (`AutoAdjust`):
    /// [`Canvas::GROWS_EVERY_WAY`] for all four, 0 for none.
    pub fn grows(&self) -> i64 {
        self.grows
    }

    /// Takes its size as another canvas does, growing the ways it grows.
    pub fn set_sizing_as(&mut self, other: &Canvas) {
        self.sizing = other.sizing;
        self.grows = other.grows;
    }

    /// Says how the canvas takes its size, and with it which ways it may
    /// grow: a fixed one no way; a flexible one or one without edges every
    /// way, unless it already says some ways, which are kept.
    pub fn set_sizing(&mut self, sizing: CanvasSizing) {
        self.sizing = sizing;
        match sizing {
            CanvasSizing::Fixed => self.grows = 0,
            CanvasSizing::Flexible | CanvasSizing::Infinite => {
                if self.grows == 0 {
                    self.grows = Self::GROWS_EVERY_WAY;
                }
            }
            CanvasSizing::Other(_) => {}
        }
    }

    /// Reads the canvas's own fields, leaving it with one empty layer.
    fn parse_shallow(dict: &Dictionary, source: Source) -> Self {
        Self {
            id: raw::integer(dict, "UniqueID").unwrap_or(0),
            name: raw::string(dict, "SheetTitle").unwrap_or_default(),
            size: raw::size(dict, "CanvasSize"),
            sizing: match raw::integer(dict, "CanvasSizingMode") {
                None | Some(0) => CanvasSizing::Fixed,
                Some(1) => CanvasSizing::Flexible,
                Some(2) => CanvasSizing::Infinite,
                Some(code) => CanvasSizing::Other(code),
            },
            grows: raw::integer(dict, "AutoAdjust").unwrap_or(0),
            layers: vec![Arc::new(Layer::new(Layer::DEFAULT_NAME))],
            active_layer: raw::integer(dict, "ActiveLayerIndex")
                .and_then(|index| usize::try_from(index).ok())
                .unwrap_or(0),
            background: None,
            canvas_color: Color::read_key(dict, "CanvasColor"),
            grid: Grid::parse_optional(raw::dictionary(dict, "GridInfo")),
            vertical_guides: raw::list(dict, "VerticalGuides", raw::as_number).unwrap_or_default(),
            horizontal_guides: raw::list(dict, "HorizontalGuides", raw::as_number)
                .unwrap_or_default(),
            display_scale: raw::string(dict, "DisplayScale"),
            note: None,
            own: CanvasOwn::parse_optional(raw::dictionary(dict, "UserInfo")),
            custom_shapes: Arc::new(
                raw::dictionaries(dict, "ExportShapes")
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(CustomShape::read)
                    .collect(),
            ),
            layers_read: 0,
            source,
            places: Places::default(),
        }
        .with_own_note()
    }

    /// Takes the note out of what Diagrand keeps in its `UserInfo`.
    fn with_own_note(mut self) -> Self {
        self.note = self.own.note.clone();
        self
    }

    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        fields.integer("UniqueID", self.id);
        fields.string("SheetTitle", &self.name);
        if let Some(size) = self.size {
            fields.pair("CanvasSize", size.width, size.height);
        }
        fields.integer(
            "CanvasSizingMode",
            match self.sizing {
                CanvasSizing::Fixed => 0,
                CanvasSizing::Flexible => 1,
                CanvasSizing::Infinite => 2,
                CanvasSizing::Other(code) => code,
            },
        );
        // OmniGraffle writes a nought here too; one that was read stays as
        // it was, and Diagrand writes none of its own.
        if self.grows != 0 {
            fields.integer("AutoAdjust", self.grows);
        }
        fields.integer("ActiveLayerIndex", self.active_layer as i64);
        if !self.vertical_guides.is_empty() {
            fields.reals("VerticalGuides", &self.vertical_guides);
        }
        if !self.horizontal_guides.is_empty() {
            fields.reals("HorizontalGuides", &self.horizontal_guides);
        }
        fields.optional_string("DisplayScale", self.display_scale.as_deref());
        fields.finish()
    }

    pub(crate) fn write(&self) -> Written {
        let mut written = raw::merge(
            &self.source,
            |dict| Self::parse_shallow(dict, Source::New).canonical(),
            self.canonical(),
        );
        written.child(
            "BackgroundGraphic",
            self.background
                .as_ref()
                .map(|background| background.write()),
        );
        written.child("GridInfo", self.grid.write());
        written.child("UserInfo", self.own.write(self.note.as_deref()));

        // A file may leave its one layer unstated, and then so do we.
        let unstated = !self.source.is_new()
            && !self.source.took("Layers")
            && matches!(self.layers.as_slice(), [layer] if layer.is_unstated());
        let layers = self.layers.iter().filter(|_| !unstated);
        written.children(&self.source, "Layers", layers.map(|layer| layer.write()));

        let count = self.layers.len();
        let mut graphics = Vec::new();
        for (index, layer) in self.layers.iter().enumerate() {
            for graphic in layer.graphics.iter().rev() {
                let mut graphic_written = graphic.write();
                assign_layer(
                    &mut graphic_written,
                    index,
                    count,
                    graphic.is_new(),
                    count == self.layers_read,
                );
                graphics.push(graphic_written);
            }
        }
        written.children(&self.source, "GraphicsList", graphics);
        written
    }
}

/// Makes a top-level graphic's `Layer` key agree with the layer that holds it.
///
/// The key is left as it was read whenever it already leads to this layer. A
/// file writes it only when the canvas has more than one layer. One that
/// named no layer was taken to mean the nearest, and is left alone too
/// (`as_read`), but only while the canvas has as many layers as the file
/// gave it: once a layer has been taken away, a key that was right names
/// none, and must not be mistaken for one that never did.
fn assign_layer(written: &mut Written, index: usize, count: usize, is_new: bool, as_read: bool) {
    let index = index as i64;
    let stated = raw::integer(&written.dict, "Layer");
    let last = count as i64 - 1;
    let leads_to = match stated.unwrap_or(0) {
        stated if as_read => stated.clamp(0, last),
        // No layer: whatever the index, it is not this one.
        stated if !(0..=last).contains(&stated) => -1,
        stated => stated,
    };
    let wanted = stated.is_none() && is_new && count > 1;
    if leads_to != index || wanted {
        written.dict.insert("Layer".into(), index.into());
        written.changed = true;
    }
}

/// A layer of a canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub prints: bool,
    pub locked: bool,
    /// Whether the layer holds artboards.
    pub artboard: bool,
    /// The top-level graphics on the layer, back to front: the order they are
    /// painted in.
    pub graphics: Vec<Arc<Graphic>>,
    source: Source,
}

impl Layer {
    const DEFAULT_NAME: &str = "Layer 1";

    /// An empty, visible, unlocked layer.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::with_source(Source::New)
        }
    }

    /// Whether this is the layer a canvas is given when its file states none.
    fn is_unstated(&self) -> bool {
        self.source.is_new()
            && self.name == Self::DEFAULT_NAME
            && self.visible
            && self.prints
            && !self.locked
            && !self.artboard
    }

    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        fields.string("Name", &self.name);
        fields.boolean("View", self.visible);
        fields.boolean("Print", self.prints);
        fields.boolean("Lock", self.locked);
        fields.boolean("Artboards", self.artboard);
        fields.finish()
    }

    fn write(&self) -> Written {
        raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        )
    }
}

/// The key, in a canvas's `UserInfo`, that keeps its note ([`Canvas::note`]).
pub const CANVAS_NOTE_KEY: &str = "DiagrandNote";

/// What Diagrand keeps of its own among a canvas's `UserInfo`, as a
/// graphic's `OwnData` does: whatever else is there stays as it was read.
#[derive(Debug, Clone, PartialEq)]
struct CanvasOwn {
    /// The note as the file had it ([`Canvas::note`], which is what is
    /// written).
    note: Option<String>,
    source: Source,
}

impl Node for CanvasOwn {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            note: raw::string(dict, CANVAS_NOTE_KEY),
            source: Source::read(dict, |_, _| false),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl CanvasOwn {
    fn canonical(note: Option<&str>) -> Fields {
        let mut fields = Fields::default();
        fields.optional_string(CANVAS_NOTE_KEY, note);
        fields.finish()
    }

    /// The dictionary to write, with this note.
    fn write(&self, note: Option<&str>) -> Option<Written> {
        raw::merge(
            &self.source,
            |dict| Self::canonical(Self::parse(dict).note.as_deref()),
            Self::canonical(note),
        )
        .unless_empty(&self.source)
    }
}

impl Node for Layer {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            name: raw::string(dict, "Name").unwrap_or_default(),
            visible: raw::flag(dict, "View").unwrap_or(true),
            prints: raw::flag(dict, "Print").unwrap_or(true),
            locked: raw::flag(dict, "Lock").unwrap_or(false),
            artboard: raw::flag(dict, "Artboards").unwrap_or(false),
            graphics: Vec::new(),
            source: Source::read(dict, |_, _| false),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

/// The grid of a canvas: the `GridInfo` dictionary.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    /// The distance between minor grid lines, in points. `None` when the file
    /// does not say.
    pub spacing: Option<f64>,
    /// How many minor squares make a major one. `None` as for `spacing`.
    pub major_every: Option<i64>,
    pub visible: bool,
    pub snaps: bool,
    pub in_front: bool,
    pub draws_major: bool,
    source: Source,
}

impl Node for Grid {
    fn parse(dict: &Dictionary) -> Self {
        Self {
            spacing: raw::number(dict, "GridSpacing"),
            major_every: raw::integer(dict, "MajorGridSpacing"),
            visible: raw::flag(dict, "ShowsGrid").unwrap_or(false),
            snaps: raw::flag(dict, "SnapsToGrid").unwrap_or(false),
            in_front: raw::flag(dict, "GridInFront").unwrap_or(false),
            draws_major: raw::flag(dict, "DrawMajorGrid").unwrap_or(true),
            source: Source::read(dict, |_, _| false),
        }
    }

    fn source_mut(&mut self) -> &mut Source {
        &mut self.source
    }
}

impl Grid {
    fn canonical(&self) -> Fields {
        let mut fields = Fields::default();
        fields.optional_real("GridSpacing", self.spacing);
        if let Some(major_every) = self.major_every {
            fields.integer("MajorGridSpacing", major_every);
        }
        fields.yes_no_unless("ShowsGrid", self.visible, false);
        fields.yes_no_unless("SnapsToGrid", self.snaps, false);
        fields.yes_no_unless("GridInFront", self.in_front, false);
        fields.yes_no_unless("DrawMajorGrid", self.draws_major, true);
        fields.finish()
    }

    fn write(&self) -> Option<Written> {
        raw::merge(
            &self.source,
            |dict| Self::parse(dict).canonical(),
            self.canonical(),
        )
        .unless_empty(&self.source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphic::{GraphicKind, Shape};
    use diagrand_format::plist_io::Value;

    fn a_shape(id: i64) -> Arc<Graphic> {
        Arc::new(Graphic::new(id, GraphicKind::Shape(Shape::default())))
    }

    fn group(id: i64, members: Vec<Arc<Graphic>>) -> Arc<Graphic> {
        Arc::new(Graphic::new(
            id,
            GraphicKind::Group(crate::graphic::Group {
                members,
                connects_as_one: false,
            }),
        ))
    }

    /// The walk `find` gave before it had places, for comparison.
    fn searched(canvas: &Canvas, id: i64) -> Option<&Graphic> {
        let mut found = None;
        canvas.walk(|graphic, _| {
            if graphic.id == id && found.is_none() {
                found = Some(graphic);
            }
        });
        found
    }

    fn same(canvas: &Canvas, ids: &[i64]) {
        for id in ids {
            assert_eq!(
                canvas.find(*id).map(|graphic| graphic as *const Graphic),
                searched(canvas, *id).map(|graphic| graphic as *const Graphic),
                "#{id}"
            );
        }
    }

    /// `find` gives what a search of the canvas gives, however the canvas
    /// was changed since it last looked (4 December 2026).
    #[test]
    fn find_gives_what_a_search_gives_whatever_was_changed() {
        let ids: Vec<i64> = (1..=12).collect();
        let mut canvas = Canvas::new(1, "Test");
        Arc::make_mut(&mut canvas.layers[0]).graphics = vec![
            a_shape(1),
            a_shape(2),
            group(3, vec![a_shape(4), a_shape(5)]),
        ];
        same(&canvas, &ids);
        // Added, at the top and in a group.
        Arc::make_mut(&mut canvas.layers[0])
            .graphics
            .insert(0, a_shape(6));
        same(&canvas, &ids);
        let layer = Arc::make_mut(&mut canvas.layers[0]);
        let last = layer.graphics.len() - 1;
        if let GraphicKind::Group(group) = &mut Arc::make_mut(&mut layer.graphics[last]).kind {
            group.members.insert(0, a_shape(7));
        }
        same(&canvas, &ids);
        // Restacked, taken away, and on a layer of its own.
        Arc::make_mut(&mut canvas.layers[0]).graphics.reverse();
        same(&canvas, &ids);
        Arc::make_mut(&mut canvas.layers[0]).graphics.remove(1);
        same(&canvas, &ids);
        let mut layer = Layer::new("Other");
        layer.graphics = vec![a_shape(8), group(9, vec![group(10, vec![a_shape(11)])])];
        canvas.layers.insert(0, Arc::new(layer));
        same(&canvas, &ids);
        // A copy changed apart from what it copies.
        let mut copy = canvas.clone();
        Arc::make_mut(&mut copy.layers[0]).graphics.clear();
        same(&copy, &ids);
        same(&canvas, &ids);
        assert_eq!(canvas.find(12), None);
        // Two of one ID, which a document should never have (`check`'s
        // `duplicate-id`): one made so after the places were worked out
        // is found as one of the two; one read so, as the first in the
        // walk, the places being kept for neither.
        Arc::make_mut(&mut canvas.layers[1])
            .graphics
            .push(a_shape(8));
        assert_eq!(canvas.find(8).map(|graphic| graphic.id), Some(8));
        let read_so = Canvas {
            places: Places::default(),
            ..canvas.clone()
        };
        same(&read_so, &ids);
    }

    fn dict(entries: &[(&str, Value)]) -> Dictionary {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    fn shape(id: i64, layer: Option<i64>) -> Value {
        let mut shape = dict(&[
            ("Class", "ShapedGraphic".into()),
            ("ID", id.into()),
            ("Bounds", "{{0, 0}, {10, 10}}".into()),
        ]);
        if let Some(layer) = layer {
            shape.insert("Layer".into(), layer.into());
        }
        Value::Dictionary(shape)
    }

    fn layer(name: &str, locked: bool) -> Value {
        Value::Dictionary(dict(&[
            ("Name", name.into()),
            ("View", true.into()),
            ("Print", true.into()),
            ("Lock", locked.into()),
            ("Artboards", false.into()),
        ]))
    }

    /// A canvas with two layers: 5 and 6 on the front layer, 7 on the back.
    fn two_layers() -> Dictionary {
        dict(&[
            ("SheetTitle", "Network".into()),
            ("UniqueID", 4.into()),
            ("CanvasSize", "{787, 505}".into()),
            ("CanvasSizingMode", 2.into()),
            ("ActiveLayerIndex", 1.into()),
            ("HPages", 1.into()),
            (
                "GridInfo",
                Value::Dictionary(dict(&[
                    ("GridSpacing", Value::Real(10.0)),
                    ("SnapsToGrid", "YES".into()),
                ])),
            ),
            (
                "Layers",
                Value::Array(vec![layer("Notes", false), layer("Base", true)]),
            ),
            (
                "GraphicsList",
                Value::Array(vec![
                    shape(5, Some(0)),
                    shape(6, Some(0)),
                    shape(7, Some(1)),
                ]),
            ),
            (
                "BackgroundGraphic",
                Value::Dictionary(dict(&[
                    ("Class", "GraffleShapes.CanvasBackgroundGraphic".into()),
                    ("ID", 0.into()),
                    ("Bounds", "{{0, 0}, {787, 505}}".into()),
                ])),
            ),
        ])
    }

    fn read(dict: &Dictionary) -> Canvas {
        let mut issues = Vec::new();
        let canvas = Canvas::read(dict, &mut issues);
        assert!(issues.is_empty(), "{issues:?}");
        canvas
    }

    fn ids(layer: &Layer) -> Vec<i64> {
        layer.graphics.iter().map(|graphic| graphic.id).collect()
    }

    #[test]
    fn reads_a_canvas() {
        let canvas = read(&two_layers());
        assert_eq!(canvas.id, 4);
        assert_eq!(canvas.name, "Network");
        assert_eq!(canvas.size, Some(Size::new(787.0, 505.0)));
        assert_eq!(canvas.sizing, CanvasSizing::Infinite);
        assert_eq!(canvas.active_layer, 1);
        assert_eq!(canvas.grid.spacing, Some(10.0));
        assert!(canvas.grid.snaps && !canvas.grid.visible);

        let names: Vec<&str> = canvas
            .layers
            .iter()
            .map(|layer| layer.name.as_str())
            .collect();
        assert_eq!(names, ["Notes", "Base"]);
        assert!(canvas.layers[1].locked);
        assert_eq!(
            ids(&canvas.layers[0]),
            [6, 5],
            "back to front within a layer"
        );
        assert_eq!(ids(&canvas.layers[1]), [7]);

        let painted: Vec<i64> = canvas.graphics().map(|graphic| graphic.id).collect();
        assert_eq!(painted, [7, 6, 5]);
        assert_eq!(canvas.find(6).map(|graphic| graphic.id), Some(6));
        assert!(canvas.find(99).is_none());

        let background = canvas.background.as_ref().unwrap();
        let class = background.as_shape().map(|shape| shape.class);
        assert_eq!(class, Some(crate::graphic::ShapeClass::CanvasBackground));
    }

    #[test]
    fn editing_a_graphic_copies_only_the_way_to_it() {
        let original = read(&two_layers());
        let mut edited = original.clone();
        assert!(edited.modify(6, |graphic| graphic.name = Some("six".into())));
        assert!(!edited.modify(99, |_| unreachable!()));

        assert_eq!(edited.find(6).unwrap().name.as_deref(), Some("six"));
        assert_eq!(
            original.find(6).unwrap().name,
            None,
            "the snapshot is untouched"
        );
        // The other layer, and the other graphic on this one, are still shared.
        assert!(Arc::ptr_eq(&original.layers[1], &edited.layers[1]));
        assert!(Arc::ptr_eq(
            &original.layers[0].graphics[1],
            &edited.layers[0].graphics[1]
        ));
        assert!(!Arc::ptr_eq(
            &original.layers[0].graphics[0],
            &edited.layers[0].graphics[0]
        ));
    }

    #[test]
    fn an_unchanged_canvas_is_written_as_read() {
        let written = read(&two_layers()).write();
        assert_eq!(written.dict, two_layers());
        assert!(!written.changed);
    }

    #[test]
    fn a_canvas_without_layers_gets_one_and_keeps_quiet_about_it() {
        let original = dict(&[
            ("SheetTitle", "Canvas 1".into()),
            ("UniqueID", 1.into()),
            (
                "GraphicsList",
                Value::Array(vec![shape(2, None), shape(3, None)]),
            ),
        ]);
        let canvas = read(&original);
        assert_eq!(canvas.layers.len(), 1);
        assert_eq!(ids(&canvas.layers[0]), [3, 2]);
        assert_eq!(canvas.write().dict, original);
    }

    #[test]
    fn moving_a_graphic_between_layers_rewrites_its_layer() {
        let mut canvas = read(&two_layers());
        let moved = Arc::make_mut(&mut canvas.layers[0]).graphics.pop().unwrap();
        assert_eq!(moved.id, 5);
        Arc::make_mut(&mut canvas.layers[1]).graphics.push(moved);

        let mut expected = two_layers();
        expected.insert(
            "GraphicsList".into(),
            Value::Array(vec![
                shape(6, Some(0)),
                shape(5, Some(1)),
                shape(7, Some(1)),
            ]),
        );
        assert_eq!(canvas.write().dict, expected);
    }

    #[test]
    fn a_new_graphic_states_its_layer_only_when_there_is_a_choice() {
        let new_shape = || Arc::new(Graphic::new(20, GraphicKind::Shape(Shape::default())));

        let mut canvas = read(&two_layers());
        Arc::make_mut(&mut canvas.layers[0])
            .graphics
            .push(new_shape());
        let written = canvas.write().dict;
        let front = written["GraphicsList"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap();
        assert_eq!(front["ID"], 20.into());
        assert_eq!(front["Layer"], 0.into());

        let mut canvas = Canvas::new(1, "Canvas 1");
        Arc::make_mut(&mut canvas.layers[0])
            .graphics
            .push(new_shape());
        let written = canvas.write().dict;
        let only = written["GraphicsList"].as_array().unwrap()[0]
            .as_dictionary()
            .unwrap();
        assert!(!only.contains_key("Layer"));
    }

    #[test]
    fn a_new_canvas_is_written_in_full() {
        let mut canvas = Canvas::new(3, "Overview");
        canvas.size = Some(Size::new(800.0, 600.0));
        let written = canvas.write().dict;
        assert_eq!(
            written,
            dict(&[
                ("UniqueID", 3.into()),
                ("SheetTitle", "Overview".into()),
                ("CanvasSize", "{800, 600}".into()),
                ("CanvasSizingMode", 0.into()),
                ("ActiveLayerIndex", 0.into()),
                ("Layers", Value::Array(vec![layer("Layer 1", false)])),
                ("GraphicsList", Value::Array(Vec::new())),
            ])
        );
    }

    #[test]
    fn a_layer_taken_away_leaves_no_graphic_naming_a_layer_that_is_gone() {
        let original = dict(&[
            ("SheetTitle", "Canvas 1".into()),
            ("UniqueID", 1.into()),
            (
                "Layers",
                Value::Array(vec![
                    layer("Front", false),
                    layer("Middle", false),
                    layer("Back", false),
                ]),
            ),
            ("GraphicsList", Value::Array(vec![shape(2, Some(2))])),
        ]);
        let mut issues = Vec::new();
        let mut canvas = Canvas::read(&original, &mut issues);
        assert!(issues.is_empty());
        canvas.layers.remove(0);
        let written = canvas.write().dict;
        let graphics = written["GraphicsList"].as_array().unwrap();
        assert_eq!(
            graphics[0].as_dictionary().unwrap()["Layer"],
            1.into(),
            "the shape is on the back layer, which is now the second"
        );
        let mut issues = Vec::new();
        Canvas::read(&written, &mut issues);
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn a_layer_that_does_not_exist_is_reported_and_tolerated() {
        let original = dict(&[
            ("SheetTitle", "Canvas 1".into()),
            ("UniqueID", 1.into()),
            ("Layers", Value::Array(vec![layer("Only", false)])),
            ("GraphicsList", Value::Array(vec![shape(2, Some(3))])),
        ]);
        let mut issues = Vec::new();
        let canvas = Canvas::read(&original, &mut issues);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, IssueKind::LayerOutOfRange);
        assert_eq!(ids(&canvas.layers[0]), [2]);
        assert_eq!(
            canvas.write().dict,
            original,
            "not repaired behind the user's back"
        );
    }

    #[test]
    fn a_malformed_graphics_list_is_kept() {
        let original = dict(&[
            ("SheetTitle", "Canvas 1".into()),
            (
                "GraphicsList",
                Value::Array(vec![shape(2, None), "stray".into()]),
            ),
        ]);
        let mut issues = Vec::new();
        let canvas = Canvas::read(&original, &mut issues);
        assert_eq!(issues[0].kind, IssueKind::MalformedList);
        assert_eq!(canvas.graphics().count(), 0);
        assert_eq!(canvas.write().dict, original);
    }
}
