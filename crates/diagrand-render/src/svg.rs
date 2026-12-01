//! Writes a display list as SVG.
//!
//! Almost nothing from a document reaches the output as text: an SVG made
//! here holds numbers, colours and path data. The one exception is the text
//! of shapes, which is written as text so that it can be selected and
//! searched, and is escaped on the way.

use std::fmt::Write as _;

use kurbo::{Affine, Cap, Join};

use crate::display::{Brush, DisplayList, Item, Rgba, Stop};

/// Writes a picture as an SVG document, one point to a user unit.
pub fn to_svg(list: &DisplayList) -> String {
    let area = list.area;
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {w} {h}">"#,
        x = number(area.x0),
        y = number(area.y0),
        w = number(area.width()),
        h = number(area.height()),
    );

    let mut writer = Writer {
        out,
        next_id: 1,
        // A shadow may fall outside the picture and still blur into it.
        filter_region: area.inflate(area.width().max(1.0), area.height().max(1.0)),
    };
    let mut open = 0_usize;
    for item in &list.items {
        match item {
            Item::Fill {
                path,
                brush,
                transform,
            } => {
                let paint = writer.paint(brush, "fill");
                let _ = writeln!(
                    writer.out,
                    r#"<path d="{}"{}{}/>"#,
                    path.to_svg(),
                    paint,
                    matrix(transform)
                );
            }
            Item::Stroke {
                path,
                stroke,
                brush,
                transform,
            } => {
                let paint = writer.paint(brush, "stroke");
                let mut style = format!(r#" stroke-width="{}""#, number(stroke.width));
                // The same cap is used at both ends and on every dash.
                match stroke.start_cap {
                    Cap::Butt => {}
                    Cap::Round => style.push_str(r#" stroke-linecap="round""#),
                    Cap::Square => style.push_str(r#" stroke-linecap="square""#),
                }
                match stroke.join {
                    Join::Miter => {
                        let _ = write!(
                            style,
                            r#" stroke-miterlimit="{}""#,
                            number(stroke.miter_limit)
                        );
                    }
                    Join::Round => style.push_str(r#" stroke-linejoin="round""#),
                    Join::Bevel => style.push_str(r#" stroke-linejoin="bevel""#),
                }
                if !stroke.dash_pattern.is_empty() {
                    let dashes: Vec<String> = stroke
                        .dash_pattern
                        .iter()
                        .map(|&dash| number(dash))
                        .collect();
                    let _ = write!(style, r#" stroke-dasharray="{}""#, dashes.join(" "));
                    if stroke.dash_offset != 0.0 {
                        let _ = write!(
                            style,
                            r#" stroke-dashoffset="{}""#,
                            number(stroke.dash_offset)
                        );
                    }
                }
                let _ = writeln!(
                    writer.out,
                    r#"<path d="{}" fill="none"{}{}{}/>"#,
                    path.to_svg(),
                    paint,
                    style,
                    matrix(transform)
                );
            }
            Item::Image {
                image,
                rect,
                opacity,
                transform,
            } => {
                let mut style = String::new();
                if *opacity < 1.0 {
                    let _ = write!(style, r#" opacity="{}""#, number(f64::from(*opacity)));
                }
                let _ = writeln!(
                    writer.out,
                    r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none"{}{} href="data:image/png;base64,{}"/>"#,
                    number(rect.x0),
                    number(rect.y0),
                    number(rect.width()),
                    number(rect.height()),
                    style,
                    matrix(transform),
                    base64(&image.to_png()),
                );
            }
            Item::Glyphs(run) => {
                let mut style = String::new();
                if (run.weight - 400.0).abs() > 1.0 {
                    let _ = write!(style, r#" font-weight="{}""#, number(f64::from(run.weight)));
                }
                if run.italic {
                    style.push_str(r#" font-style="italic""#);
                }
                // The advance pins the run to the width it was set at, even
                // if the reader's font would set it wider or narrower.
                let _ = writeln!(
                    writer.out,
                    r#"<text x="{}" y="{}" font-family="{}" font-size="{}"{}{} textLength="{}" lengthAdjust="spacingAndGlyphs" xml:space="preserve"{}>{}</text>"#,
                    number(run.origin.x),
                    number(run.origin.y),
                    escape(&run.family),
                    number(f64::from(run.size)),
                    style,
                    solid(run.color, "fill"),
                    number(run.advance),
                    matrix(&run.transform),
                    escape(&run.text),
                );
            }
            Item::PushClip { path, transform } => {
                let id = writer.id("clip");
                let _ = writeln!(
                    writer.out,
                    r#"<clipPath id="{id}"><path d="{}"{}/></clipPath>"#,
                    path.to_svg(),
                    matrix(transform)
                );
                let _ = writeln!(writer.out, r#"<g clip-path="url(#{id})">"#);
                open += 1;
            }
            Item::PushShadow {
                color,
                offset,
                blur,
            } => {
                let id = writer.id("shadow");
                let region = writer.filter_region;
                let _ = writeln!(
                    writer.out,
                    concat!(
                        r#"<filter id="{id}" filterUnits="userSpaceOnUse" x="{x}" y="{y}" width="{w}" height="{h}">"#,
                        r#"<feGaussianBlur in="SourceAlpha" stdDeviation="{blur}"/>"#,
                        r#"<feOffset dx="{dx}" dy="{dy}" result="cast"/>"#,
                        r#"<feFlood flood-color="{color}" flood-opacity="{opacity}"/>"#,
                        r#"<feComposite in2="cast" operator="in"/>"#,
                        "</filter>"
                    ),
                    id = id,
                    x = number(region.x0),
                    y = number(region.y0),
                    w = number(region.width()),
                    h = number(region.height()),
                    blur = number(*blur),
                    dx = number(offset.x),
                    dy = number(offset.y),
                    color = hex(*color),
                    opacity = number(f64::from(color[3]) / 255.0),
                );
                let _ = writeln!(writer.out, r#"<g filter="url(#{id})">"#);
                open += 1;
            }
            Item::Pop => {
                // An unmatched pop would close the document itself.
                if open > 0 {
                    open -= 1;
                    writer.out.push_str("</g>\n");
                }
            }
        }
    }
    for _ in 0..open {
        writer.out.push_str("</g>\n");
    }
    writer.out.push_str("</svg>\n");
    writer.out
}

struct Writer {
    out: String,
    next_id: usize,
    filter_region: kurbo::Rect,
}

impl Writer {
    fn id(&mut self, kind: &str) -> String {
        let id = format!("{kind}{}", self.next_id);
        self.next_id += 1;
        id
    }

    /// The attributes that paint with a brush, writing a gradient's
    /// definition first if it needs one. `role` is `fill` or `stroke`.
    fn paint(&mut self, brush: &Brush, role: &str) -> String {
        match brush {
            Brush::Solid(color) => solid(*color, role),
            Brush::Linear { from, to, stops } => {
                let id = self.id("gradient");
                let _ = writeln!(
                    self.out,
                    r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">{}</linearGradient>"#,
                    number(from.x),
                    number(from.y),
                    number(to.x),
                    number(to.y),
                    stop_elements(stops)
                );
                format!(r#" {role}="url(#{id})""#)
            }
            Brush::Radial {
                center,
                radius,
                stops,
            } => {
                let id = self.id("gradient");
                let _ = writeln!(
                    self.out,
                    r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">{}</radialGradient>"#,
                    number(center.x),
                    number(center.y),
                    number(*radius),
                    stop_elements(stops)
                );
                format!(r#" {role}="url(#{id})""#)
            }
        }
    }
}

fn solid(color: Rgba, role: &str) -> String {
    let mut attributes = format!(r#" {role}="{}""#, hex(color));
    if color[3] != 255 {
        let _ = write!(
            attributes,
            r#" {role}-opacity="{}""#,
            number(f64::from(color[3]) / 255.0)
        );
    }
    attributes
}

fn stop_elements(stops: &[Stop]) -> String {
    let mut out = String::new();
    for stop in stops {
        let _ = write!(
            out,
            r#"<stop offset="{}" stop-color="{}""#,
            number(f64::from(stop.offset)),
            hex(stop.color)
        );
        if stop.color[3] != 255 {
            let _ = write!(
                out,
                r#" stop-opacity="{}""#,
                number(f64::from(stop.color[3]) / 255.0)
            );
        }
        out.push_str("/>");
    }
    out
}

/// Text made safe to stand in an XML document, as content or inside a
/// quoted attribute. Characters XML does not allow at all are left out.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '\t' | '\n' | '\r' => escaped.push(' '),
            character if character.is_control() => {}
            // Not characters, and not allowed in XML.
            '\u{FFFE}' | '\u{FFFF}' => {}
            character => escaped.push(character),
        }
    }
    escaped
}

/// Bytes in base 64, for a file held inside the document.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = u32::from(chunk[0]) << 16
            | u32::from(*chunk.get(1).unwrap_or(&0)) << 8
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            if index <= chunk.len() {
                let six = (group >> (18 - 6 * index)) & 63;
                out.push(ALPHABET[six as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn hex(color: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

/// The `transform` attribute for a transform, or nothing for the identity.
fn matrix(transform: &Affine) -> String {
    if *transform == Affine::IDENTITY {
        return String::new();
    }
    let coefficients: Vec<String> = transform
        .as_coeffs()
        .iter()
        .map(|&coefficient| number(coefficient))
        .collect();
    format!(r#" transform="matrix({})""#, coefficients.join(" "))
}

/// A number with no more digits than a picture needs, and nothing that is
/// not a number.
fn number(value: f64) -> String {
    if !value.is_finite() {
        return "0".into();
    }
    let mut text = format!("{value:.4}");
    if text.contains('.') {
        let kept = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(kept);
    }
    if text == "-0" { "0".into() } else { text }
}

#[cfg(test)]
mod tests {
    use kurbo::{BezPath, Point, Rect, Stroke, Vec2};

    use super::*;

    fn square() -> BezPath {
        Rect::new(10.0, 10.0, 60.0, 60.0).to_path(0.1)
    }

    use kurbo::Shape as _;

    #[test]
    fn base64_pads_as_it_should() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xFB, 0xFF]), "+/8=");
    }

    #[test]
    fn numbers_are_short_and_always_numbers() {
        assert_eq!(number(1.0), "1");
        assert_eq!(number(0.5), "0.5");
        assert_eq!(number(-0.00001), "0");
        assert_eq!(number(1.0 / 3.0), "0.3333");
        assert_eq!(number(f64::NAN), "0");
        assert_eq!(number(f64::INFINITY), "0");
    }

    #[test]
    fn writes_fills_strokes_and_groups() {
        let list = DisplayList {
            area: Rect::new(0.0, 0.0, 100.0, 80.0),
            omissions: Default::default(),
            items: vec![
                Item::PushShadow {
                    color: [0, 0, 0, 128],
                    offset: Vec2::new(0.0, 2.0),
                    blur: 1.5,
                },
                Item::Fill {
                    path: square(),
                    brush: Brush::Solid([255, 0, 0, 255]),
                    transform: Affine::IDENTITY,
                },
                Item::Pop,
                Item::Fill {
                    path: square(),
                    brush: Brush::Linear {
                        from: Point::new(10.0, 10.0),
                        to: Point::new(60.0, 10.0),
                        stops: vec![
                            Stop {
                                offset: 0.0,
                                color: [255, 255, 255, 255],
                            },
                            Stop {
                                offset: 1.0,
                                color: [0, 0, 255, 128],
                            },
                        ],
                    },
                    transform: Affine::translate((5.0, 0.0)),
                },
                Item::Stroke {
                    path: square(),
                    stroke: Stroke::new(2.0).with_dashes(0.0, [4.0, 4.0]),
                    brush: Brush::Solid([0, 0, 0, 128]),
                    transform: Affine::IDENTITY,
                },
            ],
        };
        let svg = to_svg(&list);
        assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" viewBox="0 0 100 80">"#));
        assert!(svg.trim_end().ends_with("</svg>"));
        assert!(svg.contains(r#"<filter id="shadow1""#));
        assert!(svg.contains(r#"flood-opacity="0.502""#));
        assert!(svg.contains(r#"<linearGradient id="gradient2""#));
        assert!(svg.contains(r#"fill="url(#gradient2)" transform="matrix(1 0 0 1 5 0)""#));
        assert!(svg.contains(r##"stroke="#000000" stroke-opacity="0.502" stroke-width="2""##));
        assert!(svg.contains(r#"stroke-dasharray="4 4""#));
        assert_eq!(svg.matches("<g ").count(), svg.matches("</g>").count());
    }

    #[test]
    fn an_unbalanced_list_still_makes_a_well_formed_document() {
        let list = DisplayList {
            area: Rect::new(0.0, 0.0, 10.0, 10.0),
            omissions: Default::default(),
            items: vec![
                Item::Pop,
                Item::PushClip {
                    path: square(),
                    transform: Affine::IDENTITY,
                },
            ],
        };
        let svg = to_svg(&list);
        assert_eq!(svg.matches("<g ").count(), 1);
        assert_eq!(svg.matches("</g>").count(), 1);
    }
}
