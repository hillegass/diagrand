//! What goes into a picture of a canvas, in what order, and what comes out
//! as pixels.

use std::sync::Arc;

use diagrat_model::{
    Canvas, CanvasSizing, Color, Connection, FillKind, Graphic, GraphicKind, Group, Layer, Line,
    Point, Rect, Shape, Size, Vec2,
};
use diagrat_render::{
    Bitmap, Brush, Images, Item, NoText, Options, RasterError, build, build_with, dash_pattern,
    paint, to_svg,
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
    canvas.sizing = if size.is_some() {
        CanvasSizing::Fixed
    } else {
        CanvasSizing::Flexible
    };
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
    // A line, a white gap astride the outline, a line, and then the fill.
    assert_eq!(picture.pixel(97, 40), BLACK);
    assert_eq!(picture.pixel(100, 40), WHITE);
    assert_eq!(picture.pixel(103, 40), BLACK);
    assert_eq!(picture.pixel(108, 40), RED);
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
    let image = Arc::new(Bitmap {
        width: 2,
        height: 1,
        rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
    });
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
    use diagrat_render::to_pdf;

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
    let image = Arc::new(Bitmap {
        width: 1,
        height: 1,
        rgba: vec![0, 255, 0, 128],
    });
    let list = build_with(
        &canvas,
        &Options::default(),
        &mut NoText,
        &mut OneImage(image),
    );
    let pdf = to_pdf(&list).unwrap();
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
