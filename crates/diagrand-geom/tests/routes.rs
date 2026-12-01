//! Compares the routes Diagrand works out with the routes OmniGraffle saved.
//!
//! A document written by OmniGraffle 7 keeps, with every line, the route it
//! drew. Those are reference answers computed by the program this one must
//! agree with, and there are hundreds of them in the documents installed
//! with it. They are read in place, and the test passes vacuously where
//! OmniGraffle is not installed.

use std::collections::BTreeMap;

use diagrand_corpus::{installed_documents, repository_document};
use diagrand_format::graffle::read_graffle_file;
use diagrand_geom::{logical_path, round_corners, route};
use diagrand_model::{BezPath, Document, Routing};
use kurbo::PathEl;

/// How far apart, in points, two routes may be and still count as the same.
const TOLERANCE: f64 = 0.5;

fn points_of(path: &BezPath) -> Vec<kurbo::Point> {
    let mut points = Vec::new();
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(point) | PathEl::LineTo(point) => points.push(point),
            PathEl::QuadTo(a, b) => points.extend([a, b]),
            PathEl::CurveTo(a, b, c) => points.extend([a, b, c]),
            PathEl::ClosePath => {}
        }
    }
    points
}

/// Whether two routes trace the same path: each stays within the tolerance
/// of the other all the way along. Comparing shapes and not lists of points
/// lets a route with a redundant point in the middle of a straight run
/// still match.
fn same_route(ours: &BezPath, theirs: &BezPath) -> bool {
    fn within(a: &BezPath, b: &BezPath) -> bool {
        let segments: Vec<kurbo::PathSeg> = b.segments().collect();
        let mut samples = Vec::new();
        kurbo::flatten(a.elements().iter().copied(), 0.05, |element| {
            if let PathEl::MoveTo(point) | PathEl::LineTo(point) = element {
                samples.push(point);
            }
        });
        // Also look between the corners, where two routes with the same
        // corners in a different order would differ.
        let mut between = Vec::new();
        for pair in samples.windows(2) {
            between.push(pair[0].midpoint(pair[1]));
        }
        samples.extend(between);
        samples.iter().all(|&sample| {
            segments.iter().any(|segment| {
                use kurbo::ParamCurveNearest as _;
                segment.nearest(sample, 1e-3).distance_sq <= TOLERANCE * TOLERANCE
            })
        })
    }
    if ours.segments().next().is_none() || theirs.segments().next().is_none() {
        return points_of(ours)
            .first()
            .zip(points_of(theirs).first())
            .is_some_and(|(a, b)| (*a - *b).hypot() <= TOLERANCE);
    }
    within(ours, theirs) && within(theirs, ours)
}

#[derive(Default)]
struct Tally {
    same: usize,
    total: usize,
}

fn compare(path: &std::path::Path, tallies: &mut BTreeMap<String, Tally>) {
    let Ok(file) = read_graffle_file(path) else {
        return;
    };
    let Ok(loaded) = Document::from_plist(&file.data) else {
        return;
    };
    for canvas in &loaded.document.canvases {
        canvas.walk(|graphic, _| {
            let Some(line) = graphic.as_line() else {
                return;
            };
            let Some(theirs) = &line.stored_path else {
                return;
            };
            let stroke = &graphic.style.stroke;
            let mut ours = logical_path(graphic, canvas);
            if matches!(stroke.routing, Routing::Straight | Routing::Orthogonal) {
                ours = round_corners(&ours, stroke.corner_radius);
            }
            let attached = match (line.tail.is_some(), line.head.is_some()) {
                (false, false) => "free",
                (true, true) => "attached",
                _ => "half attached",
            };
            let kind = format!("{} {}", stroke.routing.name(), attached);
            let tally = tallies.entry(kind.clone()).or_default();
            tally.total += 1;
            if same_route(&ours, theirs) {
                tally.same += 1;
            } else if shows(&kind) && tally.total - tally.same <= 6 {
                // The first few disagreements of a kind, for whoever is
                // working on the router: `ROUTE_DEBUG=orthogonal cargo test
                // -p diagrand-geom --test routes -- --nocapture`.
                eprintln!(
                    "--- {} #{} {kind}\n ours   {:?}\n theirs {:?}",
                    path.display(),
                    graphic.id,
                    points_of(&ours),
                    points_of(theirs)
                );
            }
        });
    }
}

/// Whether disagreements of a kind are to be printed.
fn shows(kind: &str) -> bool {
    std::env::var("ROUTE_DEBUG").is_ok_and(|wanted| kind.starts_with(&wanted))
}

fn share(tallies: &BTreeMap<String, Tally>, kind: &str) -> Option<f64> {
    let tally = tallies.get(kind)?;
    (tally.total > 0).then_some(tally.same as f64 / tally.total as f64)
}

#[test]
fn routes_agree_with_the_ones_omnigraffle_saved() {
    let mut tallies = BTreeMap::new();
    for path in installed_documents() {
        compare(&path, &mut tallies);
    }
    for (kind, tally) in &tallies {
        eprintln!("{kind:28} {:4} of {:4} the same", tally.same, tally.total);
    }
    // The floors are what the router reaches today, rounded down. They are
    // here so that it can only get better; raise them when it does.
    for (kind, floor) in FLOORS {
        if let Some(share) = share(&tallies, kind) {
            assert!(
                share >= *floor,
                "{kind}: only {:.1}% of routes agree, below the floor of {:.0}%",
                share * 100.0,
                floor * 100.0
            );
        }
    }
}

const FLOORS: &[(&str, f64)] = &[
    ("straight free", 1.0),
    ("straight attached", 0.99),
    ("curved free", 1.0),
    ("curved attached", 0.99),
    // Most of these orthogonal routes were saved by older builds of
    // OmniGraffle, which put the middle bar off centre by an amount that
    // depended on the arrowhead. The current build puts it half way, as the
    // probe saved by it shows (the next test), and so does Diagrand.
    ("orthogonal attached", 0.5),
];

#[test]
fn routes_agree_for_the_documents_omnigraffle_saved_for_us() {
    // OmniGraffle opened documents Diagrand wrote and saved the routes it
    // drew. Every one of them is the route Diagrand works out: straight,
    // curved and orthogonal lines in the first, and in the second 69
    // orthogonal lines with every arrowhead at two widths, and eight
    // straight ones between shapes with thin and thick strokes.
    for (name, expected) in [
        ("features/flow2.graffle", 4),
        ("probes/arrows2.graffle", 69 + 8 + 70),
        // An orthogonal line given a point to pass through, and then
        // another: each stretch runs level first and then upright. Beside
        // it in each document, one with no points of its own.
        ("probes/bar1.graffle", 2),
        ("probes/bar2.graffle", 2),
    ] {
        let mut tallies = BTreeMap::new();
        compare(&repository_document(name), &mut tallies);
        let mut total = 0;
        for (kind, tally) in &tallies {
            eprintln!(
                "{name}: {kind:28} {:4} of {:4} the same",
                tally.same, tally.total
            );
            assert_eq!(tally.same, tally.total, "{name}: {kind}");
            total += tally.total;
        }
        assert_eq!(total, expected, "{name}: the number of saved routes");
    }
}

#[test]
fn labels_sit_where_omnigraffle_put_them() {
    // The same two documents. OmniGraffle works out the bounds of a label
    // from its line, so each label it saved says where along the line, and
    // how far to the side, Diagrand must put one. The probe varies the
    // strokes of the shapes at the ends and the arrowhead.
    let mut labels = 0;
    for name in ["features/flow2.graffle", "probes/arrows2.graffle"] {
        let file = read_graffle_file(repository_document(name)).unwrap();
        let loaded = Document::from_plist(&file.data).unwrap();
        for canvas in &loaded.document.canvases {
            canvas.walk(|graphic, _| {
                let Some(shape) = graphic.as_shape() else {
                    return;
                };
                let Some(label) = &shape.label_of else {
                    return;
                };
                let line = canvas.find(label.line).expect("a label names its line");
                let ours = route(line, canvas)
                    .and_then(|routed| routed.label_center(label.position, label.offset))
                    .expect("the line shows");
                let theirs = shape.bounds.center();
                assert!(
                    (ours - theirs).hypot() < 0.01,
                    "{name}: label #{} belongs at {theirs:?}, not {ours:?}",
                    graphic.id
                );
                labels += 1;
            });
        }
    }
    assert_eq!(labels, 10);
}

#[test]
fn labels_in_the_installed_documents_are_scored() {
    // A report, not a demand: how far each label OmniGraffle saved is from
    // where Diagrand would put it along the route saved beside it, by kind
    // of line. Run with --nocapture to see it.
    let mut by_kind: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for path in installed_documents() {
        let Ok(file) = read_graffle_file(&path) else {
            continue;
        };
        let Ok(loaded) = Document::from_plist(&file.data) else {
            continue;
        };
        for canvas in &loaded.document.canvases {
            canvas.walk(|graphic, _| {
                let Some(shape) = graphic.as_shape() else {
                    return;
                };
                let Some(label) = &shape.label_of else {
                    return;
                };
                let Some(line) = canvas.find(label.line) else {
                    return;
                };
                let Some(inner) = line.as_line() else {
                    return;
                };
                if inner.stored_path.is_none() {
                    return;
                }
                let Some(ours) = route(line, canvas)
                    .and_then(|routed| routed.label_center(label.position, label.offset))
                else {
                    return;
                };
                let kind = match &line.style.stroke.routing {
                    Routing::Straight => "straight",
                    Routing::Curved => "curved",
                    Routing::Orthogonal => "orthogonal",
                    _ => "other",
                };
                let kind = format!("{kind}, orientation {}", label.orientation);
                by_kind
                    .entry(kind)
                    .or_default()
                    .push((ours - shape.bounds.center()).hypot());
            });
        }
    }
    for (kind, mut off) in by_kind {
        off.sort_by(f64::total_cmp);
        let within = |limit: f64| off.iter().filter(|by| **by <= limit).count();
        println!(
            "{kind}: {} labels, {} within 0.5, {} within 6, median {:.2}, worst {:.2}",
            off.len(),
            within(0.5),
            within(6.0),
            off[off.len() / 2],
            off[off.len() - 1]
        );
    }
}
