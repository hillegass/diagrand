//! What goes into a picture of a canvas, in what order, and what comes out
//! as pixels.

use std::sync::Arc;

use diagrand_model::{
    Canvas, CanvasSizing, Color, Connection, FillKind, Graphic, GraphicKind, Group, ImageSizing,
    Layer, Line, Point, Rect, Shape, Size, Vec2,
};
use diagrand_render::{
    Bitmap, Brush, Colors, Images, Item, NoText, Options, RasterError, build, build_with,
    dash_pattern, paint, to_svg,
};

fn shape(id: i64, name: &str, bounds: Rect) -> Graphic {
    let mut graphic = Graphic::new(
        id,
        GraphicKind::Shape(Shape {
            shape: name.into(),
            bounds,
            ..Shape::default()
        }),
    );
    graphic.style.shadow.draws = false;
    graphic
}

fn filled(id: i64, bounds: Rect, color: [f64; 3]) -> Graphic {
    let mut graphic = shape(id, "Rectangle", bounds);
    graphic.style.fill.color = Some(Color::srgb(color[0], color[1], color[2]));
    graphic.style.stroke.draws = false;
    graphic
}

fn line(id: i64, points: &[(f64, f64)]) -> Graphic {
    let mut graphic = Graphic::new(
        id,
        GraphicKind::Line(Line {
            points: points.iter().map(|&point| Point::from(point)).collect(),
            ..Line::default()
        }),
    );
    graphic.style.shadow.draws = false;
    graphic
}

fn canvas(size: Option<(f64, f64)>, layers: Vec<(&str, Vec<Graphic>)>) -> Canvas {
    let mut canvas = Canvas::new(1, "Test");
    canvas.size = size.map(|(width, height)| Size::new(width, height));
    canvas.set_sizing(if size.is_some() {
        CanvasSizing::Fixed
    } else {
        CanvasSizing::Flexible
    });
    // The model lists layers front to back.
    canvas.layers = layers
        .into_iter()
        .map(|(name, graphics)| {
            let mut layer = Layer::new(name);
            layer.graphics = graphics.into_iter().map(Arc::new).collect();
            Arc::new(layer)
        })
        .collect();
    canvas
}

fn solid(item: &Item) -> Option<[u8; 4]> {
    match item {
        Item::Fill {
            brush: Brush::Solid(color),
            ..
        }
        | Item::Stroke {
            brush: Brush::Solid(color),
            ..
        } => Some(*color),
        _ => None,
    }
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

#[test]
fn paints_the_background_then_layers_back_to_front() {
    let canvas = canvas(
        Some((100.0, 100.0)),
        vec![
            (
                "front",
                vec![filled(1, Rect::new(0.0, 0.0, 10.0, 10.0), [1.0, 0.0, 0.0])],
            ),
            (
                "back",
                vec![
                    filled(2, Rect::new(0.0, 0.0, 10.0, 10.0), [0.0, 1.0, 0.0]),
                    filled(3, Rect::new(0.0, 0.0, 10.0, 10.0), [0.0, 0.0, 1.0]),
                ],
            ),
        ],
    );
    let list = build(&canvas, &Options::default(), &mut NoText);
    let colors: Vec<[u8; 4]> = list.items.iter().filter_map(solid).collect();
    assert_eq!(colors, [WHITE, GREEN, BLUE, RED]);
    assert_eq!(list.area, kurbo::Rect::new(0.0, 0.0, 100.0, 100.0));
    assert!(list.omissions.is_empty());

    let bare = Options {
        background: false,
        ..Options::default()
    };
    let colors: Vec<[u8; 4]> = build(&canvas, &bare, &mut NoText)
        .items
        .iter()
        .filter_map(solid)
        .collect();
    assert_eq!(colors, [GREEN, BLUE, RED]);
}

#[test]
fn a_layer_that_is_switched_off_is_left_out_unless_asked_for() {
    let mut canvas = canvas(
        Some((100.0, 100.0)),
        vec![
            (
                "shown",
                vec![filled(1, Rect::new(0.0, 0.0, 10.0, 10.0), [1.0, 0.0, 0.0])],
            ),
            (
                "hidden",
                vec![filled(2, Rect::new(0.0, 0.0, 10.0, 10.0), [0.0, 1.0, 0.0])],
            ),
        ],
    );
    Arc::make_mut(&mut canvas.layers[1]).visible = false;
    let colors = |options: &Options| -> Vec<[u8; 4]> {
        build(&canvas, options, &mut NoText)
            .items
            .iter()
            .filter_map(solid)
            .collect()
    };
    assert_eq!(colors(&Options::default()), [WHITE, RED]);
    let all = Options {
        hidden_layers: true,
        ..Options::default()
    };
    assert_eq!(colors(&all), [WHITE, GREEN, RED]);
    // A layer marked as not to be printed is drawn unless it is asked
    // to be left out.
    let mut marked = canvas.clone();
    let hidden = Arc::make_mut(&mut marked.layers[1]);
    hidden.visible = true;
    hidden.prints = false;
    let colors = |options: &Options| -> Vec<[u8; 4]> {
        build(&marked, options, &mut NoText)
            .items
            .iter()
            .filter_map(solid)
            .collect()
    };
    assert_eq!(colors(&Options::default()), [WHITE, GREEN, RED]);
    let printed = Options {
        non_printing: false,
        ..Options::default()
    };
    assert_eq!(colors(&printed), [WHITE, RED]);
}

#[test]
fn a_canvas_without_a_fixed_size_is_drawn_as_far_as_its_graphics_reach() {
    let mut wide = line(2, &[(0.0, 50.0), (300.0, 50.0)]);
    wide.style.stroke.width = 4.0;
    let canvas = canvas(
        None,
        vec![(
            "only",
            vec![
                filled(1, Rect::new(100.0, 100.0, 50.0, 50.0), [1.0, 0.0, 0.0]),
                wide,
            ],
        )],
    );
    let area = build(&canvas, &Options::default(), &mut NoText).area;
    assert!(area.x0 < 0.0 && area.x0 > -40.0, "{area:?}");
    assert!(area.x1 > 300.0 && area.x1 < 340.0, "{area:?}");
    assert!(area.y0 < 50.0 && area.y1 > 150.0, "{area:?}");

    let empty = self::canvas(None, vec![("only", Vec::new())]);
    let area = build(&empty, &Options::default(), &mut NoText).area;
    assert!(area.width() > 0.0 && area.height() > 0.0);
}

#[test]
fn shadows_beneath_the_layer_come_before_every_graphic_of_it() {
    let mut first = filled(1, Rect::new(0.0, 0.0, 10.0, 10.0), [1.0, 0.0, 0.0]);
    first.style.shadow.draws = true;
    let mut second = filled(2, Rect::new(0.0, 0.0, 10.0, 10.0), [0.0, 1.0, 0.0]);
    second.style.shadow.draws = true;
    second.style.shadow.offset = Vec2::new(3.0, 4.0);
    let mut beneath = filled(3, Rect::new(0.0, 0.0, 10.0, 10.0), [0.0, 0.0, 1.0]);
    beneath.style.shadow.draws = true;
    beneath.style.shadow.beneath = true;

    let canvas = canvas(
        Some((50.0, 50.0)),
        vec![("only", vec![first, second, beneath])],
    );
    let list = build(&canvas, &Options::default(), &mut NoText);
    assert!(list.is_balanced());
    let kinds: String = list
        .items
        .iter()
        .map(|item| match item {
            Item::PushShadow { .. } => 'S',
            Item::Pop => ')',
            Item::Fill { .. } => 'f',
            Item::Stroke { .. } => 's',
            Item::PushClip { .. } => 'C',
            Item::Glyphs(_) => 't',
            Item::Image { .. } => 'i',
        })
        .collect();
    // Background; the shadows of the first two; then each body, the third
    // with its own shadow just before it.
    assert_eq!(kinds, "fSf)Sf)ffSf)f");
    let Item::PushShadow {
        offset,
        blur,
        color,
    } = &list.items[4]
    else {
        panic!("not a shadow");
    };
    assert_eq!(*offset, Vec2::new(3.0, 4.0));
    assert!(*blur > 0.0);
    // The default shadow is black at half strength.
    assert_eq!(&color[..3], &[0, 0, 0]);
    assert!((126..=129).contains(&color[3]), "{color:?}");
}

#[test]
fn a_group_opens_into_its_members() {
    let group = Graphic::new(
        9,
        GraphicKind::Group(Group {
            members: vec![
                Arc::new(filled(1, Rect::new(0.0, 0.0, 10.0, 10.0), [1.0, 0.0, 0.0])),
                Arc::new(filled(2, Rect::new(0.0, 0.0, 10.0, 10.0), [0.0, 1.0, 0.0])),
            ],
            connects_as_one: false,
        }),
    );
    let canvas = canvas(Some((50.0, 50.0)), vec![("only", vec![group])]);
    let colors: Vec<[u8; 4]> = build(&canvas, &Options::default(), &mut NoText)
        .items
        .iter()
        .filter_map(solid)
        .collect();
    // The group itself paints nothing, whatever its style says.
    assert_eq!(colors, [WHITE, RED, GREEN]);
}

#[test]
fn lines_carry_their_arrowheads_and_dashes() {
    let mut arrow = line(1, &[(0.0, 10.0), (100.0, 10.0)]);
    arrow.style.stroke.head_arrow = Some("FilledArrow".into());
    arrow.style.stroke.pattern = 1;
    arrow.style.stroke.width = 2.0;
    let canvas = canvas(Some((120.0, 20.0)), vec![("only", vec![arrow])]);
    let list = build(&canvas, &Options::default(), &mut NoText);
    let Item::Stroke { stroke, .. } = &list.items[1] else {
        panic!("the line is not stroked");
    };
    // Dashes are given for a line one point wide and grow with it.
    assert_eq!(stroke.dash_pattern.as_slice(), &[8.0, 8.0]);
    assert_eq!(stroke.width, 2.0);
    // The head is filled and outlined, and its outline is not dashed.
    assert!(matches!(list.items[2], Item::Fill { .. }));
    let Item::Stroke {
        stroke: outline, ..
    } = &list.items[3]
    else {
        panic!("the arrowhead is not outlined");
    };
    assert!(outline.dash_pattern.is_empty());
    assert_eq!(dash_pattern(0), &[] as &[f64]);
    assert_eq!(dash_pattern(3), &[8.0, 4.0, 1.0, 4.0]);
    assert_eq!(dash_pattern(99), &[] as &[f64]);
}

#[test]
fn says_what_it_does_not_draw() {
    let mut unknown = shape(1, "pdfImport-7", Rect::new(0.0, 0.0, 10.0, 10.0));
    unknown.style.fill.kind = FillKind::Marker;
    let mut pictured = shape(2, "Rectangle", Rect::new(0.0, 0.0, 10.0, 10.0));
    if let GraphicKind::Shape(shape) = &mut pictured.kind {
        shape.image = Some(4);
        shape.text.rtf = Some("{\\rtf1 Hello}".into());
    }
    pictured.style.stroke.freehand = true;
    let canvas = canvas(Some((50.0, 50.0)), vec![("only", vec![unknown, pictured])]);
    let omissions = build(&canvas, &Options::default(), &mut NoText).omissions;
    assert_eq!(omissions.unknown_shapes, [(1, "pdfImport-7".to_owned())]);
    assert_eq!(omissions.fills, [1]);
    assert_eq!(omissions.images, [2]);
    assert_eq!(omissions.strokes, [2]);
    assert_eq!(omissions.texts, [2]);
}

#[test]
fn an_inner_stroke_is_clipped_to_its_outline() {
    let mut inner = shape(1, "Circle", Rect::new(10.0, 10.0, 40.0, 40.0));
    inner.style.stroke.inner = true;
    inner.style.stroke.width = 4.0;
    let canvas = canvas(Some((60.0, 60.0)), vec![("only", vec![inner])]);
    let list = build(&canvas, &Options::default(), &mut NoText);
    assert!(matches!(list.items[2], Item::PushClip { .. }));
    let Item::Stroke { stroke, .. } = &list.items[3] else {
        panic!("no stroke inside the clip");
    };
    assert_eq!(stroke.width, 8.0);
    assert!(matches!(list.items[4], Item::Pop));

    // Nothing is painted outside the circle's own edge.
    let picture = paint(&list, 2.0).unwrap();
    assert_eq!(picture.pixel(18, 60), WHITE);
    assert_eq!(picture.pixel(24, 60), [0, 0, 0, 255]);
}

#[test]
fn pixels_are_where_the_canvas_says() {
    let mut joined = line(3, &[(0.0, 0.0), (1.0, 1.0)]);
    if let GraphicKind::Line(line) = &mut joined.kind {
        line.tail = Some(Connection::to(1));
        line.head = Some(Connection::to(2));
    }
    joined.style.stroke.width = 4.0;
    joined.style.stroke.color = Some(Color::srgb(0.0, 0.0, 1.0));
    let canvas = canvas(
        Some((200.0, 100.0)),
        vec![(
            "only",
            vec![
                filled(1, Rect::new(10.0, 30.0, 40.0, 40.0), [1.0, 0.0, 0.0]),
                filled(2, Rect::new(150.0, 30.0, 40.0, 40.0), [0.0, 1.0, 0.0]),
                joined,
            ],
        )],
    );
    let list = build(&canvas, &Options::default(), &mut NoText);
    let picture = paint(&list, 1.0).unwrap();
    assert_eq!((picture.width(), picture.height()), (200, 100));
    assert_eq!(picture.pixel(30, 50), RED);
    assert_eq!(picture.pixel(170, 50), GREEN);
    // The line runs between the two boxes and stops at their edges.
    assert_eq!(picture.pixel(100, 50), BLUE);
    assert_eq!(picture.pixel(100, 40), WHITE);
    assert_eq!(picture.pixel(5, 5), WHITE);

    let doubled = paint(&list, 2.0).unwrap();
    assert_eq!((doubled.width(), doubled.height()), (400, 200));
    assert_eq!(doubled.pixel(60, 100), RED);
    let png = doubled.into_png().unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn a_shadow_falls_where_its_offset_puts_it() {
    let mut casting = filled(1, Rect::new(20.0, 20.0, 20.0, 20.0), [1.0, 0.0, 0.0]);
    casting.style.shadow.draws = true;
    casting.style.shadow.offset = Vec2::new(30.0, 0.0);
    casting.style.shadow.blur = 0.0;
    casting.style.shadow.color = Some(Color::srgb(0.0, 0.0, 1.0));
    let canvas = canvas(Some((100.0, 60.0)), vec![("only", vec![casting])]);
    let list = build(&canvas, &Options::default(), &mut NoText);
    for scale in [1.0, 2.0] {
        let picture = paint(&list, scale).unwrap();
        let at = |x: f64, y: f64| picture.pixel((x * scale) as u32, (y * scale) as u32);
        assert_eq!(at(30.0, 30.0), RED, "at {scale}×");
        // The shadow is the shape moved 30 points to the right, in blue.
        assert_eq!(at(60.0, 30.0), BLUE, "at {scale}×");
        assert_eq!(at(60.0, 10.0), WHITE, "at {scale}×");
        assert_eq!(at(85.0, 30.0), WHITE, "at {scale}×");
    }
}

#[test]
fn a_picture_too_large_is_refused() {
    let canvas = canvas(Some((1000.0, 1000.0)), vec![("only", Vec::new())]);
    let list = build(&canvas, &Options::default(), &mut NoText);
    assert!(matches!(paint(&list, 100.0), Err(RasterError::Size { .. })));
    assert!(matches!(paint(&list, 11.0), Err(RasterError::Size { .. })));
    assert!(matches!(paint(&list, 0.0), Err(RasterError::Scale(_))));
    assert!(matches!(paint(&list, f64::NAN), Err(RasterError::Scale(_))));
    // However small the scale, a picture has at least one pixel.
    let speck = paint(&list, 0.0001).unwrap();
    assert_eq!((speck.width(), speck.height()), (1, 1));
    assert!(paint(&list, 0.5).is_ok());
}

#[test]
fn an_outer_stroke_stays_outside_and_a_double_one_has_a_gap() {
    let mut outer = shape(1, "Rectangle", Rect::new(20.0, 20.0, 40.0, 40.0));
    outer.style.stroke.outer = true;
    outer.style.stroke.width = 6.0;
    outer.style.fill.color = Some(Color::srgb(1.0, 0.0, 0.0));
    let mut double = shape(2, "Rectangle", Rect::new(100.0, 20.0, 40.0, 40.0));
    double.style.stroke.gap_ratio = Some(0.5);
    double.style.stroke.width = 8.0;
    double.style.fill.color = Some(Color::srgb(1.0, 0.0, 0.0));
    let canvas = canvas(Some((160.0, 80.0)), vec![("only", vec![outer, double])]);
    let list = build(&canvas, &Options::default(), &mut NoText);
    assert!(list.is_balanced() && list.omissions.is_empty());
    let picture = paint(&list, 1.0).unwrap();
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    // Outside the outline the stroke; just inside it, the fill untouched.
    assert_eq!(picture.pixel(17, 40), BLACK);
    assert_eq!(picture.pixel(22, 40), RED);
    assert_eq!(picture.pixel(10, 40), WHITE);
    // A line, a gap astride the outline with nothing drawn in it (the
    // canvas outside, the fill inside), a line, and then the fill.
    assert_eq!(picture.pixel(96, 40), BLACK);
    assert_eq!(picture.pixel(98, 40), WHITE);
    assert_eq!(picture.pixel(101, 40), RED);
    assert_eq!(picture.pixel(103, 40), BLACK);
    assert_eq!(picture.pixel(108, 40), RED);
}

/// A double line is drawn as a double outline is: two lines with nothing
/// between them, so that what is behind shows through, round its corners
/// too (4 December 2026; until then the gap was painted white, which the
/// owner found looked terrible on a dark canvas).
#[test]
fn a_double_line_has_an_empty_gap_down_its_middle() {
    let mut behind = shape(1, "Rectangle", Rect::new(0.0, 0.0, 160.0, 80.0));
    behind.style.fill.color = Some(Color::srgb(1.0, 0.0, 0.0));
    behind.style.stroke.draws = false;
    // Along, then down: a corner turning right.
    let mut double = line(2, &[(20.0, 30.0), (80.0, 30.0), (80.0, 75.0)]);
    double.style.stroke.gap_ratio = Some(0.5);
    double.style.stroke.width = 8.0;
    let drawn = canvas(Some((160.0, 80.0)), vec![("only", vec![behind, double])]);
    let list = build(&drawn, &Options::default(), &mut NoText);
    assert!(list.is_balanced() && list.omissions.is_empty());
    let picture = paint(&list, 1.0).unwrap();
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    // Across it, half way along: a line, the gap, a line.
    assert_eq!(picture.pixel(50, 26), BLACK);
    assert_eq!(picture.pixel(50, 29), RED);
    assert_eq!(picture.pixel(50, 30), RED);
    assert_eq!(picture.pixel(50, 33), BLACK);
    assert_eq!(picture.pixel(50, 20), RED);
    // Down the other leg the same.
    assert_eq!(picture.pixel(76, 60), BLACK);
    assert_eq!(picture.pixel(80, 60), RED);
    assert_eq!(picture.pixel(83, 60), BLACK);
    // And at the corner, the gap is empty on both sides of the bend:
    // nothing of the inside line crosses it.
    for (x, y) in [(79, 29), (80, 30), (78, 30), (79, 31), (81, 29)] {
        assert_eq!(picture.pixel(x, y), RED, "at {x},{y}");
    }
    // The outside line goes round the corner, and the inside one meets
    // itself there.
    assert_eq!(picture.pixel(70, 27), BLACK);
    assert_eq!(picture.pixel(83, 40), BLACK);
    assert_eq!(picture.pixel(77, 33), BLACK);

    // A gap given a color in the document is painted in it.
    let mut double = line(2, &[(20.0, 30.0), (80.0, 30.0), (80.0, 75.0)]);
    double.style.stroke.gap_ratio = Some(0.5);
    double.style.stroke.width = 8.0;
    double.style.stroke.gap_color = Some(Color::srgb(0.0, 0.0, 1.0));
    let colored = canvas(Some((160.0, 80.0)), vec![("only", vec![double])]);
    let picture = paint(&build(&colored, &Options::default(), &mut NoText), 1.0).unwrap();
    assert_eq!(picture.pixel(50, 30), [0, 0, 255, 255]);
}

/// Hands out one image, whatever number is asked for below 10.
struct OneImage(Arc<Bitmap>);

impl Images for OneImage {
    fn image(&mut self, id: i64) -> Option<Arc<Bitmap>> {
        (id < 10).then(|| self.0.clone())
    }
}

#[test]
fn an_image_fills_its_shape_and_shows_through_the_outline() {
    // Two pixels: red on the left, blue on the right.
    let image = Arc::new(Bitmap::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]));
    let mut pictured = shape(1, "Circle", Rect::new(20.0, 20.0, 80.0, 40.0));
    pictured.style.fill.draws = false;
    pictured.style.stroke.draws = false;
    let mut missing = pictured.clone();
    missing.id = 2;
    for (graphic, number) in [(&mut pictured, 4), (&mut missing, 40)] {
        if let GraphicKind::Shape(shape) = &mut graphic.kind {
            shape.image = Some(number);
        }
    }
    let canvas = canvas(Some((120.0, 80.0)), vec![("only", vec![pictured, missing])]);
    let list = build_with(
        &canvas,
        &Options::default(),
        &mut NoText,
        &mut OneImage(image),
    );
    assert!(list.is_balanced());
    // The image the document does not have is reported, and only that one.
    assert_eq!(list.omissions.images, [2]);

    let picture = paint(&list, 1.0).unwrap();
    let near = |pixel: [u8; 4], wanted: [u8; 4]| {
        pixel.iter().zip(wanted).all(|(&a, b)| a.abs_diff(b) < 40)
    };
    // Stretched across the frame: red toward the left, blue toward the right.
    assert!(
        near(picture.pixel(32, 40), RED),
        "{:?}",
        picture.pixel(32, 40)
    );
    assert!(
        near(picture.pixel(88, 40), BLUE),
        "{:?}",
        picture.pixel(88, 40)
    );
    // And cut to the ellipse: the corner of the frame is still the page.
    assert_eq!(picture.pixel(22, 22), WHITE);

    let svg = to_svg(&list);
    assert!(svg.contains(r#"<image x="20" y="20" width="80" height="40" preserveAspectRatio="none" href="data:image/png;base64,iVBOR"#));

    // Without a source of images, both are left out and both are reported.
    let bare = build(&canvas, &Options::default(), &mut NoText);
    assert_eq!(bare.omissions.images, [1, 2]);
}

#[test]
fn a_pdf_holds_everything_a_picture_can() {
    use diagrand_render::to_pdf;

    // A gradient, a dashed inner stroke, a shadow, an image and a line with
    // an arrowhead: every kind of item the list has, bar text.
    let mut fancy = shape(1, "Circle", Rect::new(20.0, 20.0, 80.0, 40.0));
    fancy.style.fill.kind = FillKind::Linear;
    fancy.style.fill.gradient_color = Some(Color::srgb(0.0, 0.0, 1.0));
    fancy.style.stroke.inner = true;
    fancy.style.stroke.pattern = 1;
    fancy.style.shadow.draws = true;
    if let GraphicKind::Shape(shape) = &mut fancy.kind {
        shape.image = Some(1);
    }
    let mut arrow = line(2, &[(10.0, 70.0), (110.0, 70.0)]);
    arrow.style.stroke.head_arrow = Some("FilledArrow".into());
    let canvas = canvas(Some((120.0, 80.0)), vec![("only", vec![fancy, arrow])]);
    let image = Arc::new(Bitmap::new(1, 1, vec![0, 255, 0, 128]));
    let list = build_with(
        &canvas,
        &Options::default(),
        &mut NoText,
        &mut OneImage(image),
    );
    let pdf = to_pdf(&list).unwrap();
    // Two pictures make a longer PDF, of two pages, and none makes no PDF.
    let two = diagrand_render::to_pdf_pages(&[list.clone(), list.clone()]).unwrap();
    assert!(two.len() > pdf.len());
    assert!(diagrand_render::to_pdf_pages(&[]).is_err());
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(pdf.len() > 500);
    // The same list twice gives the same file: nothing in it depends on the
    // time or on chance.
    assert_eq!(to_pdf(&list).unwrap(), pdf);

    // A list that is out of balance still makes a file.
    let mut broken = list.clone();
    broken.items.insert(0, Item::Pop);
    broken.items.push(Item::PushClip {
        path: kurbo::BezPath::new(),
        transform: kurbo::Affine::IDENTITY,
    });
    assert!(to_pdf(&broken).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn the_grid_is_drawn_only_when_asked_for_and_shown() {
    let mut gridded = canvas(
        Some((100.0, 60.0)),
        vec![(
            "only",
            vec![filled(
                1,
                Rect::new(10.0, 10.0, 20.0, 20.0),
                [1.0, 0.0, 0.0],
            )],
        )],
    );
    gridded.grid.spacing = Some(10.0);
    gridded.grid.major_every = Some(5);
    gridded.grid.visible = true;
    let with_grid = Options {
        grid: true,
        ..Options::default()
    };
    let strokes = |canvas: &Canvas, options: &Options| -> Vec<usize> {
        build(canvas, options, &mut NoText)
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Stroke { path, .. } => Some(path.segments().count()),
                _ => None,
            })
            .collect()
    };
    // Export leaves the grid out.
    assert!(strokes(&gridded, &Options::default()).is_empty());
    // Eleven lines down and seven across every 10 points; three and two
    // every 50.
    assert_eq!(strokes(&gridded, &with_grid), [18, 5]);
    // Behind the graphics unless the canvas says in front.
    let order = |canvas: &Canvas| -> String {
        build(canvas, &with_grid, &mut NoText)
            .items
            .iter()
            .map(|item| {
                if matches!(item, Item::Stroke { .. }) {
                    'g'
                } else {
                    'f'
                }
            })
            .collect()
    };
    assert_eq!(order(&gridded), "fggf");
    gridded.grid.in_front = true;
    assert_eq!(order(&gridded), "ffgg");
    gridded.grid.draws_major = false;
    assert_eq!(strokes(&gridded, &with_grid), [18]);
    gridded.grid.visible = false;
    assert!(strokes(&gridded, &with_grid).is_empty());

    // A grid far too fine for its canvas is thinned, not drawn line by line.
    gridded.grid.visible = true;
    gridded.grid.spacing = Some(0.001);
    assert!(strokes(&gridded, &with_grid)[0] < 200);
}

#[test]
fn colors_are_brought_to_srgb_from_the_space_the_document_names() {
    // The same numbers three times: as sRGB, in a profile the document
    // carries, and in that profile when the picture is not told of it.
    let p3 = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    let mut wide = filled(1, Rect::new(0.0, 0.0, 10.0, 10.0), [1.0, 0.0, 0.0]);
    let mut in_p3 = Color::srgb(1.0, 0.2, 0.2);
    in_p3.space = Some("abc123".into());
    wide.style.fill.color = Some(in_p3.clone());
    wide.style.fill.kind = FillKind::Linear;
    wide.style.fill.gradient_color = Some(in_p3.clone());
    wide.style.stroke.draws = true;
    wide.style.stroke.color = Some(in_p3.clone());
    wide.style.shadow.draws = true;
    wide.style.shadow.color = Some(in_p3);
    let canvas = canvas(Some((20.0, 20.0)), vec![("only", vec![wide])]);

    let unconverted = [255, 51, 51, 255];
    let colors_of = |options: &Options| -> Vec<[u8; 4]> {
        let list = build(&canvas, options, &mut NoText);
        let mut colors = Vec::new();
        for item in &list.items {
            match item {
                Item::Fill {
                    brush: Brush::Linear { stops, .. },
                    ..
                } => colors.extend(stops.iter().map(|stop| stop.color)),
                Item::PushShadow { color, .. } => colors.push(*color),
                item => colors.extend(solid(item)),
            }
        }
        colors
    };
    let plain = colors_of(&Options::default());
    // The page, then the shadow, both ends of the fill, and the stroke.
    assert_eq!(plain.len(), 5 + 3, "{plain:?}");
    assert!(plain[1..].iter().all(|color| *color == unconverted));

    let told = Options {
        colors: Colors::default().with_profile("abc123", &p3),
        ..Options::default()
    };
    let converted = colors_of(&told);
    assert_eq!(converted[0], WHITE);
    // A red beyond what sRGB can show: red as far as it goes, and less of
    // the others than the numbers said.
    for color in &converted[1..] {
        assert!(
            color[0] == 255 && color[1] < 40 && color[2] < 45,
            "{color:?}"
        );
    }
}

#[test]
fn a_canvas_with_a_color_and_no_background_graphic_is_that_color() {
    use diagrand_format::plist_io::{Dictionary, Value};
    use diagrand_model::Document;

    // The layout of schema version 4: one canvas, its keys in the root, and
    // its color stated on its own.
    let color: Dictionary = [
        ("r".to_owned(), Value::Real(0.0)),
        ("g".to_owned(), Value::Real(0.0)),
        ("b".to_owned(), Value::Real(1.0)),
        ("space".to_owned(), Value::String("srgb".into())),
    ]
    .into_iter()
    .collect();
    let root: Dictionary = [
        ("GraphDocumentVersion".to_owned(), Value::Integer(4.into())),
        ("GraphicsList".to_owned(), Value::Array(Vec::new())),
        ("CanvasColor".to_owned(), Value::Dictionary(color)),
        ("CanvasSize".to_owned(), Value::String("{50, 40}".into())),
    ]
    .into_iter()
    .collect();
    let root = Value::Dictionary(root);
    let document = Document::from_plist(&root).unwrap().document;
    let canvas = &document.canvases[0];
    assert!(canvas.background.is_none());
    assert_eq!(
        canvas.canvas_color().map(Color::hex).as_deref(),
        Some("#0000FF")
    );

    let list = build(canvas, &Options::default(), &mut NoText);
    assert_eq!(list.items.iter().filter_map(solid).next(), Some(BLUE));
    // The color goes back where it came from.
    assert_eq!(document.to_plist(), root);

    // A background graphic, where there is one, has the say.
    let mut newer = (**canvas).clone();
    newer.background = Some(Arc::new(filled(
        0,
        Rect::new(0.0, 0.0, 50.0, 40.0),
        [1.0, 0.0, 0.0],
    )));
    let list = build(&newer, &Options::default(), &mut NoText);
    assert_eq!(list.items.iter().filter_map(solid).next(), Some(RED));
}

/// A shape that shows image 1 and nothing else.
fn pictured(id: i64, bounds: Rect, sizing: ImageSizing, opacity: f64) -> Graphic {
    let mut graphic = shape(id, "Rectangle", bounds);
    graphic.style.fill.draws = false;
    graphic.style.stroke.draws = false;
    if let GraphicKind::Shape(shape) = &mut graphic.kind {
        shape.image = Some(1);
        shape.image_sizing = sizing;
        shape.image_opacity = opacity;
    }
    graphic
}

#[test]
fn an_image_is_as_faint_as_the_document_says() {
    let image = Arc::new(Bitmap::new(1, 1, vec![255, 0, 0, 255]));
    let bounds = Rect::new(10.0, 10.0, 20.0, 20.0);
    let canvas = canvas(
        Some((40.0, 40.0)),
        vec![(
            "only",
            vec![pictured(1, bounds, ImageSizing::Stretched, 0.5)],
        )],
    );
    let list = build_with(
        &canvas,
        &Options::default(),
        &mut NoText,
        &mut OneImage(image.clone()),
    );
    assert!(list.omissions.is_empty());
    let opacity = list.items.iter().find_map(|item| match item {
        Item::Image { opacity, .. } => Some(*opacity),
        _ => None,
    });
    assert_eq!(opacity, Some(0.5));
    // Red at half strength over the white page.
    let pixel = paint(&list, 1.0).unwrap().pixel(20, 20);
    assert!(
        pixel[0] == 255 && pixel[1].abs_diff(128) < 4 && pixel[2].abs_diff(128) < 4,
        "{pixel:?}"
    );
    assert!(to_svg(&list).contains(r#"opacity="0.5""#));

    // Numbers that are no opacity do no harm.
    for (wild, drawn) in [(7.0, 1.0), (-1.0, 0.0), (f64::NAN, 1.0)] {
        let canvas = canvas_of_one(pictured(1, bounds, ImageSizing::Stretched, wild));
        let list = build_with(
            &canvas,
            &Options::default(),
            &mut NoText,
            &mut OneImage(image.clone()),
        );
        assert!(
            list.items
                .iter()
                .any(|item| matches!(item, Item::Image { opacity, .. } if *opacity == drawn)),
            "{wild}"
        );
    }
}

fn canvas_of_one(graphic: Graphic) -> Canvas {
    canvas(Some((40.0, 40.0)), vec![("only", vec![graphic])])
}

#[test]
fn an_image_can_be_shown_at_a_size_of_its_own_or_tiled() {
    // Four pixels by four: red on the left half, blue on the right.
    let mut rgba = Vec::new();
    for _ in 0..4 {
        rgba.extend([
            255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255,
        ]);
    }
    let image = Arc::new(Bitmap::new(4, 4, rgba));
    let drawn = |bounds: Rect, sizing, scale: Option<(f64, f64)>, offset: Option<Point>| {
        let mut graphic = pictured(7, bounds, sizing, 1.0);
        if let GraphicKind::Shape(shape) = &mut graphic.kind {
            shape.image_scale = scale;
            shape.image_offset = offset;
        }
        let list = build_with(
            &canvas_of_one(graphic),
            &Options::default(),
            &mut NoText,
            &mut OneImage(image.clone()),
        );
        assert!(list.is_balanced());
        list
    };
    let row = |list: &diagrand_render::DisplayList, y: u32, places: &[(u32, [u8; 4])]| {
        let picture = paint(list, 1.0).unwrap();
        for &(x, wanted) in places {
            assert_eq!(picture.pixel(x, y), wanted, "at {x},{y}");
        }
    };

    // The shape runs from 10 to 30 across and from 10 to 22 down; its
    // middle is at 20, 16.
    let bounds = Rect::new(10.0, 10.0, 20.0, 12.0);

    // At a manual size the image is drawn once, in the middle: here four
    // points square, with the page showing around it.
    let manual = drawn(bounds, ImageSizing::Manual, Some((1.0, 1.0)), None);
    row(
        &manual,
        15,
        &[
            (17, WHITE),
            (18, RED),
            (19, RED),
            (20, BLUE),
            (21, BLUE),
            (22, WHITE),
        ],
    );
    row(&manual, 13, &[(19, WHITE)]);
    row(&manual, 18, &[(19, WHITE)]);
    assert!(manual.omissions.is_empty());

    // Twice as wide and no taller. (Where red meets blue the two are
    // blended, as an enlarged image is.)
    let wide = drawn(bounds, ImageSizing::Manual, Some((2.0, 1.0)), None);
    row(
        &wide,
        15,
        &[
            (15, WHITE),
            (16, RED),
            (18, RED),
            (21, BLUE),
            (23, BLUE),
            (24, WHITE),
        ],
    );
    row(&wide, 13, &[(19, WHITE)]);

    // With no scale it is at its own size.
    let plain = drawn(bounds, ImageSizing::Manual, None, None);
    row(
        &plain,
        15,
        &[(17, WHITE), (18, RED), (21, BLUE), (22, WHITE)],
    );

    // An offset moves it. One whole would put it just outside the shape:
    // across, half of 20 and 4 points, which is 12. A quarter is 3 points
    // to the right, and a quarter of half of 12 and 4 is 2 points upward.
    let moved = drawn(
        bounds,
        ImageSizing::Manual,
        None,
        Some(Point::new(0.25, 0.25)),
    );
    row(
        &moved,
        13,
        &[(20, WHITE), (21, RED), (24, BLUE), (25, WHITE)],
    );
    row(&moved, 11, &[(22, WHITE)]);
    row(&moved, 12, &[(22, RED)]);
    row(&moved, 15, &[(22, RED)]);
    row(&moved, 16, &[(22, WHITE)]);
    assert!(moved.omissions.is_empty());

    // An offset of one carries it just out of the shape, and a larger one
    // carries it no further: nothing of it shows.
    for offset in [
        Point::new(1.0, 0.0),
        Point::new(10.0, 5.0),
        Point::new(0.0, -15.0),
    ] {
        let gone = drawn(bounds, ImageSizing::Manual, None, Some(offset));
        row(
            &gone,
            15,
            &[(11, WHITE), (19, WHITE), (20, WHITE), (28, WHITE)],
        );
        row(&gone, 11, &[(11, WHITE), (20, WHITE), (28, WHITE)]);
        row(&gone, 20, &[(11, WHITE), (20, WHITE), (28, WHITE)]);
    }

    // Tiled, one copy is in the middle of the shape and the rest are laid
    // from it. A shape 18 points wide has its middle at 19, so copies begin
    // at 9, 13, 17, 21 and 25, and the shape's edge cuts the first in half.
    let narrow = Rect::new(10.0, 10.0, 18.0, 12.0);
    let tiled = drawn(narrow, ImageSizing::Tiled, None, None);
    row(
        &tiled,
        15,
        &[
            (9, WHITE),
            (10, RED),
            (11, BLUE),
            (12, BLUE),
            (13, RED),
            (14, RED),
            (15, BLUE),
            (26, RED),
            (27, BLUE),
            (28, WHITE),
        ],
    );
    row(&tiled, 9, &[(15, WHITE)]);
    row(&tiled, 10, &[(15, BLUE)]);
    row(&tiled, 21, &[(15, BLUE)]);
    row(&tiled, 22, &[(15, WHITE)]);
    assert!(tiled.omissions.is_empty());

    // An offset moves the copies with the one in the middle. A whole
    // offset across is half of 18 and 4 points, eleven: a point short of
    // three copies, so the copies that began at 9 and 13 begin at 12 and 16.
    let slid = drawn(narrow, ImageSizing::Tiled, None, Some(Point::new(1.0, 0.0)));
    row(
        &slid,
        15,
        &[
            (10, BLUE),
            (11, BLUE),
            (12, RED),
            (13, RED),
            (14, BLUE),
            (16, RED),
        ],
    );
    // And beyond one it moves no further.
    let further = drawn(narrow, ImageSizing::Tiled, None, Some(Point::new(7.0, 0.0)));
    row(
        &further,
        15,
        &[(10, BLUE), (12, RED), (14, BLUE), (16, RED)],
    );

    // At half size the copies are two points wide: red, blue, red, blue.
    let small = drawn(narrow, ImageSizing::Tiled, Some((0.5, 0.5)), None);
    row(
        &small,
        15,
        &[(10, RED), (11, BLUE), (12, RED), (13, BLUE), (27, BLUE)],
    );

    // A shape far too large to tile has its image stretched, and one with no
    // size has nothing drawn in it; neither is a failure.
    for bounds in [
        Rect::new(0.0, 0.0, 9000.0, 9000.0),
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(0.0, 0.0, f64::NAN, 5.0),
    ] {
        drawn(bounds, ImageSizing::Tiled, None, None);
        drawn(bounds, ImageSizing::Tiled, Some((1e-9, 1e9)), None);
        drawn(bounds, ImageSizing::Manual, Some((1e300, 1e300)), None);
    }

    // Stretched, as before, nothing is reported, whatever else is said.
    let stretched = drawn(
        bounds,
        ImageSizing::Stretched,
        Some((2.0, 2.0)),
        Some(Point::new(3.0, 3.0)),
    );
    row(
        &stretched,
        15,
        &[(10, RED), (17, RED), (22, BLUE), (29, BLUE)],
    );
    assert!(stretched.omissions.is_empty());
}

#[test]
fn a_pdf_in_a_shape_is_painted_as_an_image() {
    // A page 60 points by 40: red, with a blue square in its top left
    // corner. Diagrand's own PDF writer makes it.
    let page = canvas(
        Some((60.0, 40.0)),
        vec![(
            "only",
            vec![
                filled(1, Rect::new(0.0, 0.0, 60.0, 40.0), [1.0, 0.0, 0.0]),
                filled(2, Rect::new(0.0, 0.0, 20.0, 20.0), [0.0, 0.0, 1.0]),
            ],
        )],
    );
    let pdf = diagrand_render::to_pdf(&build(&page, &Options::default(), &mut NoText)).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));

    let bitmap = Bitmap::decode(&pdf).unwrap();
    // Painted at two pixels to the point, and it knows it.
    assert_eq!((bitmap.width, bitmap.height, bitmap.dpi), (120, 80, 144));
    assert_eq!(bitmap.natural_size(), kurbo::Size::new(60.0, 40.0));
    let pixel = |x: usize, y: usize| -> [u8; 4] {
        let at = (y * bitmap.width as usize + x) * 4;
        bitmap.rgba[at..at + 4].try_into().unwrap()
    };
    assert_eq!(pixel(10, 10), BLUE);
    assert_eq!(pixel(100, 60), RED);
    assert_eq!(pixel(60, 10), RED);

    // What says it is a PDF and is not one costs an image and no more.
    use diagrand_render::ImageError;
    assert_eq!(
        Bitmap::decode(b"%PDF-1.7\nnothing more"),
        Err(ImageError::Damaged)
    );
    assert_eq!(
        Bitmap::decode(b"junk before %PDF-1.4 and junk after"),
        Err(ImageError::Damaged)
    );
    // Every cut of a real one is read or refused, and never brings the
    // program down.
    for length in (0..pdf.len()).step_by(pdf.len() / 40 + 1) {
        let _ = Bitmap::decode(&pdf[..length]);
    }
    let mut scrambled = pdf.clone();
    for index in (0..scrambled.len()).step_by(97) {
        scrambled[index] = scrambled[index].wrapping_add(31);
    }
    let _ = Bitmap::decode(&scrambled);
    // One too large to consider is refused before it is read.
    let mut huge = pdf.clone();
    huge.resize(33 << 20, b' ');
    assert_eq!(Bitmap::decode(&huge), Err(ImageError::TooLarge));
}

/// A canvas's background may have a picture, over its color and under
/// everything else, fitted to the whole canvas as a shape's is to its
/// bounds (4 December 2026).
#[test]
fn a_background_picture_covers_the_canvas_over_its_color() {
    let image = Arc::new(Bitmap::new(1, 1, vec![255, 0, 0, 255]));
    let mut canvas = canvas(
        Some((40.0, 30.0)),
        vec![(
            "only",
            vec![filled(1, Rect::new(5.0, 5.0, 10.0, 10.0), [0.0, 0.0, 1.0])],
        )],
    );
    let mut background = pictured(
        0,
        Rect::new(0.0, 0.0, 40.0, 30.0),
        ImageSizing::Stretched,
        1.0,
    );
    background.style.fill.draws = true;
    canvas.background = Some(Arc::new(background));
    let list = build_with(
        &canvas,
        &Options::default(),
        &mut NoText,
        &mut OneImage(image.clone()),
    );
    assert!(list.omissions.is_empty());
    let kinds: Vec<usize> = list
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, Item::Image { .. } | Item::Fill { .. }))
        .map(|(at, _)| at)
        .collect();
    let image_at = list
        .items
        .iter()
        .position(|item| matches!(item, Item::Image { .. }))
        .unwrap();
    // The background's color first, then its picture, then the shape.
    assert_eq!(kinds[1], image_at, "{:?}", list.items);
    match &list.items[image_at] {
        Item::Image { rect, .. } => assert_eq!(*rect, kurbo::Rect::new(0.0, 0.0, 40.0, 30.0)),
        _ => unreachable!(),
    }
    let painted = paint(&list, 1.0).unwrap();
    assert_eq!(painted.pixel(35, 25)[..3], [255, 0, 0], "the picture");
    assert_eq!(painted.pixel(10, 10)[..3], [0, 0, 255], "the shape over it");

    // Without a source of images it is left out and reported.
    let bare = build(&canvas, &Options::default(), &mut NoText);
    assert_eq!(bare.omissions.images, [0]);
}
