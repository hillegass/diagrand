//! Choosing a colour by pointing at it.
//!
//! A square of every tint and shade of one hue, with a strip under it to
//! choose the hue and another for how much of the colour shows. The colour
//! is held as hue, saturation and brightness, so that dragging through
//! black or grey, where every hue is the same colour, does not lose the
//! hue.

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerButtonEvent,
    PointerEvent, PointerUpdate, PropertiesMut, PropertiesRef, RegisterCtx, Widget, WidgetMut,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Circle, Point, Rect, Size, Stroke};
use masonry::layout::{LenReq, Length};
use masonry::peniko::{Color, Gradient};

/// How tall the square is, how tall each strip, and the room between, in
/// pixels.
const SQUARE: f64 = 120.0;
const STRIP: f64 = 14.0;
const GAP: f64 = 6.0;

/// How wide the picker is when nothing says.
const WIDTH: f64 = 200.0;

/// Reported while a colour is being chosen and when it has been.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picked {
    /// Red, green, blue and how much of the colour shows.
    pub rgba: [u8; 4],
    /// Whether the pointer has been let go: until then the colour is only
    /// being tried.
    pub done: bool,
}

/// The part of the picker the pointer went down in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Square,
    Hue,
    Alpha,
}

/// A colour picker: a square of saturation and brightness, a strip of
/// hues and a strip of how much shows.
pub struct ColorPicker {
    /// The hue in degrees, from 0 to 360, and the rest from 0 to 1.
    hue: f64,
    saturation: f64,
    brightness: f64,
    alpha: f64,
    size: Size,
    held: Option<Part>,
}

/// The colour of a hue, a saturation and a brightness.
fn to_rgb(hue: f64, saturation: f64, brightness: f64) -> [u8; 3] {
    let sixth = (hue.rem_euclid(360.0)) / 60.0;
    let chroma = brightness * saturation;
    let second = chroma * (1.0 - (sixth % 2.0 - 1.0).abs());
    let (red, green, blue) = match sixth as u8 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let lift = brightness - chroma;
    [red, green, blue].map(|part| ((part + lift) * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// The hue, saturation and brightness of a colour. A grey has no hue of
/// its own and is given 0.
fn from_rgb([red, green, blue]: [u8; 3]) -> (f64, f64, f64) {
    let [red, green, blue] = [red, green, blue].map(|part| f64::from(part) / 255.0);
    let most = red.max(green).max(blue);
    let least = red.min(green).min(blue);
    let spread = most - least;
    let hue = if spread == 0.0 {
        0.0
    } else if most == red {
        60.0 * ((green - blue) / spread).rem_euclid(6.0)
    } else if most == green {
        60.0 * ((blue - red) / spread + 2.0)
    } else {
        60.0 * ((red - green) / spread + 4.0)
    };
    let saturation = if most == 0.0 { 0.0 } else { spread / most };
    (hue, saturation, most)
}

impl ColorPicker {
    pub fn new(rgba: [u8; 4]) -> Self {
        let (hue, saturation, brightness) = from_rgb([rgba[0], rgba[1], rgba[2]]);
        Self {
            hue,
            saturation,
            brightness,
            alpha: f64::from(rgba[3]) / 255.0,
            size: Size::ZERO,
            held: None,
        }
    }

    /// The colour chosen.
    pub fn rgba(&self) -> [u8; 4] {
        let [red, green, blue] = to_rgb(self.hue, self.saturation, self.brightness);
        [red, green, blue, (self.alpha * 255.0).round() as u8]
    }

    /// Shows another colour. If it is the colour showing already, nothing
    /// changes: in particular the hue is kept, where the colour is a grey
    /// and could be of any hue.
    pub fn set_color(this: &mut WidgetMut<'_, Self>, rgba: [u8; 4]) {
        if this.widget.rgba() == rgba {
            return;
        }
        let held = this.widget.held;
        let size = this.widget.size;
        *this.widget = Self::new(rgba);
        this.widget.held = held;
        this.widget.size = size;
        this.ctx.request_paint_only();
    }

    fn square(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.width, SQUARE)
    }

    fn strip(&self, which: usize) -> Rect {
        let top = SQUARE + GAP + which as f64 * (STRIP + GAP);
        Rect::new(0.0, top, self.size.width, top + STRIP)
    }

    /// Takes the colour at a point of the part that is held.
    fn take(&mut self, part: Part, at: Point) {
        let across = if self.size.width > 0.0 {
            (at.x / self.size.width).clamp(0.0, 1.0)
        } else {
            0.0
        };
        match part {
            Part::Square => {
                self.saturation = across;
                self.brightness = 1.0 - (at.y / SQUARE).clamp(0.0, 1.0);
            }
            Part::Hue => self.hue = across * 360.0,
            Part::Alpha => self.alpha = across,
        }
    }
}

impl Widget for ColorPicker {
    type Action = Picked;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                let at = ctx.local_position(state.position);
                let part = if at.y <= SQUARE + GAP / 2.0 {
                    Part::Square
                } else if at.y <= SQUARE + GAP + STRIP + GAP / 2.0 {
                    Part::Hue
                } else {
                    Part::Alpha
                };
                self.held = Some(part);
                self.take(part, at);
                ctx.capture_pointer();
                ctx.submit_action::<Picked>(Picked {
                    rgba: self.rgba(),
                    done: false,
                });
                ctx.request_paint_only();
                ctx.set_handled();
            }
            PointerEvent::Move(PointerUpdate { current, .. }) => {
                if let Some(part) = self.held {
                    let before = self.rgba();
                    self.take(part, ctx.local_position(current.position));
                    if self.rgba() != before {
                        ctx.submit_action::<Picked>(Picked {
                            rgba: self.rgba(),
                            done: false,
                        });
                    }
                    ctx.request_paint_only();
                }
            }
            PointerEvent::Up(..) | PointerEvent::Cancel(..) => {
                if self.held.take().is_some() {
                    ctx.submit_action::<Picked>(Picked {
                        rgba: self.rgba(),
                        done: true,
                    });
                    ctx.request_paint_only();
                }
            }
            _ => {}
        }
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        match (axis, len_req) {
            (Axis::Vertical, _) => Length::const_px(SQUARE + 2.0 * (GAP + STRIP)),
            (Axis::Horizontal, LenReq::FitContent(space)) => space,
            (Axis::Horizontal, _) => Length::const_px(WIDTH),
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.size = size;
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let width = self.size.width;
        let clear = |color: Color| color.with_alpha(0.0);
        let [red, green, blue] = to_rgb(self.hue, 1.0, 1.0);
        let pure = Color::from_rgb8(red, green, blue);

        // The square: the hue, whitened toward the left and darkened
        // toward the bottom.
        let square = self.square();
        painter.fill_rect(square, pure);
        let whiten = Gradient::new_linear((0.0, 0.0), (width, 0.0))
            .with_stops([Color::WHITE, clear(Color::WHITE)]);
        painter.fill_rect(square, &whiten);
        let darken = Gradient::new_linear((0.0, 0.0), (0.0, SQUARE))
            .with_stops([clear(Color::BLACK), Color::BLACK]);
        painter.fill_rect(square, &darken);

        // The hues, all round the circle.
        let hues = self.strip(0);
        let round = [0.0, 60.0, 120.0, 180.0, 240.0, 300.0, 360.0].map(|hue| {
            let [red, green, blue] = to_rgb(hue, 1.0, 1.0);
            Color::from_rgb8(red, green, blue)
        });
        painter.fill_rect(
            hues,
            &Gradient::new_linear((0.0, 0.0), (width, 0.0)).with_stops(round),
        );

        // How much shows: from none of the colour, over grey, to all.
        let shows = self.strip(1);
        let [red, green, blue, _] = self.rgba();
        let whole = Color::from_rgb8(red, green, blue);
        painter.fill_rect(shows, Color::from_rgb8(0x80, 0x80, 0x80));
        painter.fill_rect(
            shows,
            &Gradient::new_linear((0.0, 0.0), (width, 0.0)).with_stops([clear(whole), whole]),
        );

        // Where the colour is in each: a ring in the square, a bar on
        // each strip, in white edged with black so as to show on anything.
        let spot = Point::new(self.saturation * width, (1.0 - self.brightness) * SQUARE);
        for (radius, color) in [(5.5, Color::BLACK), (4.5, Color::WHITE)] {
            painter
                .stroke(Circle::new(spot, radius), &Stroke::new(1.0), color)
                .draw();
        }
        for (strip, share) in [(hues, self.hue / 360.0), (shows, self.alpha)] {
            let x = (share * width).clamp(1.5, (width - 1.5).max(1.5));
            let bar = Rect::new(x - 1.5, strip.y0 - 1.0, x + 1.5, strip.y1 + 1.0);
            painter.fill_rect(bar, Color::WHITE);
            painter.stroke(bar, &Stroke::new(1.0), Color::BLACK).draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::ColorWell
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

#[cfg(test)]
mod tests {
    use masonry::core::{DefaultProperties, PropertySet};
    use masonry_testing::{TestHarness, TestHarnessParams};

    use super::*;

    #[test]
    fn colours_survive_being_taken_apart_and_put_together() {
        for rgb in [
            [0, 0, 0],
            [255, 255, 255],
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [58, 123, 213],
            [128, 128, 128],
            [250, 10, 249],
        ] {
            let (hue, saturation, brightness) = from_rgb(rgb);
            assert_eq!(to_rgb(hue, saturation, brightness), rgb, "{rgb:?}");
        }
        assert_eq!(from_rgb([255, 0, 0]), (0.0, 1.0, 1.0));
        assert_eq!(to_rgb(360.0, 1.0, 1.0), [255, 0, 0]);
        assert_eq!(to_rgb(120.0, 1.0, 0.5), [0, 128, 0]);
    }

    #[test]
    fn a_colour_is_chosen_by_pointing() {
        let widget = ColorPicker::new([255, 0, 0, 255]);
        let mut harness = TestHarness::create_with(
            DefaultProperties::default(),
            widget.prepare().with_props(PropertySet::default()),
            TestHarnessParams::default().with_size((200, 160)),
        );
        let picked = |harness: &mut TestHarness<ColorPicker>| {
            let mut all = Vec::new();
            while let Some((action, _)) = harness.pop_action::<Picked>() {
                all.push(action);
            }
            all
        };
        // The middle of the square is half as strong and half as bright.
        harness.mouse_move(Point::new(100.0, 60.0));
        harness.mouse_button_press(None);
        let tried = Picked {
            rgba: [128, 64, 64, 255],
            done: false,
        };
        assert_eq!(picked(&mut harness), [tried]);
        // Dragged to the bottom, and on past it, it is black; let go, it
        // is chosen.
        harness.mouse_move(Point::new(100.0, 400.0));
        harness.mouse_button_release(None);
        let black = [0, 0, 0, 255];
        assert_eq!(
            picked(&mut harness),
            [
                Picked {
                    rgba: black,
                    done: false
                },
                Picked {
                    rgba: black,
                    done: true
                }
            ]
        );
        // Black has no hue, but the picker has not forgotten red: back
        // at the top right corner it is red again. Told that the colour
        // is black, which it is, it keeps the hue too.
        harness.edit_root_widget(|mut widget| ColorPicker::set_color(&mut widget, black));
        harness.mouse_move(Point::new(150.0, 10.0));
        harness.mouse_button_press(None);
        harness.mouse_move(Point::new(300.0, -50.0));
        harness.mouse_button_release(None);
        assert_eq!(picked(&mut harness).last().unwrap().rgba, [255, 0, 0, 255]);

        // The strip of hues: a third of the way along is green.
        harness.mouse_move(Point::new(200.0 / 3.0, 133.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        assert_eq!(picked(&mut harness).last().unwrap().rgba, [0, 255, 0, 255]);
        // The strip under it: half way along, half of it shows.
        harness.mouse_move(Point::new(100.0, 153.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        let half = picked(&mut harness);
        assert_eq!(half.last().unwrap().rgba, [0, 255, 0, 128]);
        assert!(half.last().unwrap().done);
        // Without a button held, moving the pointer chooses nothing.
        harness.mouse_move(Point::new(10.0, 10.0));
        assert_eq!(picked(&mut harness), []);

        // Given another colour, it shows that one.
        harness.edit_root_widget(|mut widget| {
            ColorPicker::set_color(&mut widget, [0, 0, 255, 255]);
            assert_eq!(widget.widget.rgba(), [0, 0, 255, 255]);
        });
        if let Some(directory) = std::env::var_os("DIAGRAND_APP_DUMP") {
            let picture = harness.render();
            picture
                .save(std::path::Path::new(&directory).join("color-picker.png"))
                .unwrap();
        }
    }
}
