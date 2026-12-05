//! How long reading and writing a document takes, and how much it
//! allocates, stage by stage: what every `diagrand` command pays before and
//! after it does anything.
//!
//! ```text
//! cargo run --release -p diagrand-cli --example speed -- FILE...
//! cargo run --release -p diagrand-cli --example speed -- --make 2000 big.graffle
//! ```
//!
//! `--make N PATH` writes a document of N shapes, each with words, joined
//! in a chain by N - 1 lines with labels, made by the engine, to measure a
//! document larger than the corpus has. Each stage is run until a second
//! has passed, at least three times, and the fastest is given, with what
//! one run of it allocates.

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use diagrand_engine::save::file_for;
use diagrand_engine::session::{Command, Session};
use diagrand_format::graffle::{
    Form, GraffleFile, read_graffle_bytes, write_graffle_bytes, write_graffle_file,
};
use diagrand_format::plist_io;
use diagrand_model::{Document, Rect};

struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Runs `stage` until a second has passed and at least three times, and
/// prints the fastest run and what one run allocates.
fn measure<T>(name: &str, mut stage: impl FnMut() -> T) -> T {
    let mut fastest = Duration::MAX;
    let mut runs = 0;
    let began = Instant::now();
    let mut counted = None;
    loop {
        let (allocations, bytes) = (
            ALLOCATIONS.load(Ordering::Relaxed),
            BYTES.load(Ordering::Relaxed),
        );
        let start = Instant::now();
        let result = stage();
        let took = start.elapsed();
        counted.get_or_insert((
            ALLOCATIONS.load(Ordering::Relaxed) - allocations,
            BYTES.load(Ordering::Relaxed) - bytes,
        ));
        fastest = fastest.min(took);
        runs += 1;
        if runs >= 3 && began.elapsed() > Duration::from_secs(1) {
            let (allocations, bytes) = counted.unwrap();
            println!(
                "  {name:<28} {:>9.2} ms {:>10} allocations {:>9.1} MB",
                fastest.as_secs_f64() * 1000.0,
                allocations,
                bytes as f64 / 1e6
            );
            return result;
        }
        drop(result);
    }
}

fn report(path: &Path) {
    let bytes = std::fs::read(path).unwrap();
    let file = read_graffle_bytes(&bytes).unwrap();
    let plist = match file.form.encoding {
        diagrand_format::graffle::Encoding::Binary => {
            plist_io::write_plist_bytes(&file.data).unwrap()
        }
        diagrand_format::graffle::Encoding::Xml => {
            plist_io::write_plist_xml_bytes(&file.data).unwrap()
        }
    };
    let document = Document::from_plist(&file.data).unwrap().document;
    let graphics: usize = document
        .canvases
        .iter()
        .flat_map(|canvas| &canvas.layers)
        .map(|layer| layer.graphics.len())
        .sum();
    println!(
        "{}: {:.0} KB on disk, data.plist {:.0} KB {:?}, {} canvases, {} graphics at the top of layers",
        path.display(),
        bytes.len() as f64 / 1e3,
        plist.len() as f64 / 1e3,
        file.form,
        document.canvases.len(),
        graphics
    );
    println!("  reading");
    measure("whole file to GraffleFile", || {
        read_graffle_bytes(&bytes).unwrap()
    });
    measure("plist alone", || {
        plist_io::read_plist_bytes(&plist).unwrap()
    });
    measure("Document::from_plist", || {
        Document::from_plist(&file.data).unwrap()
    });
    println!("  writing, nothing changed");
    measure("Document::to_plist", || document.to_plist());
    measure("file_for", || file_for(&file, &document));
    let written = file_for(&file, &document);
    measure("plist alone", || match file.form.encoding {
        diagrand_format::graffle::Encoding::Binary => {
            plist_io::write_plist_bytes(&written.data).unwrap()
        }
        diagrand_format::graffle::Encoding::Xml => {
            plist_io::write_plist_xml_bytes(&written.data).unwrap()
        }
    });
    measure("write_graffle_bytes", || {
        write_graffle_bytes(&written).unwrap()
    });
    println!("  a command (move the first graphic)");
    let first = document
        .canvases
        .first()
        .and_then(|canvas| {
            canvas
                .layers
                .iter()
                .flat_map(|layer| &layer.graphics)
                .next()
        })
        .map(|graphic| graphic.id);
    if let Some(first) = first {
        let moved = measure("Session::apply move", || {
            let mut session = Session::new(document.clone());
            session
                .apply(&Command::Move {
                    canvas: 0,
                    graphics: vec![first],
                    by: kurbo::Vec2::new(5.0, 0.0),
                })
                .unwrap();
            session
        });
        let changed = file_for(&file, moved.document());
        measure("file_for after", || file_for(&file, moved.document()));
        measure("write_graffle_bytes after", || {
            write_graffle_bytes(&changed).unwrap()
        });
    }
    println!("  all of a command: read, parse, move, write {:>6.2} ms", {
        let start = Instant::now();
        let file = read_graffle_bytes(&bytes).unwrap();
        let document = Document::from_plist(&file.data).unwrap().document;
        let mut session = Session::new(document);
        if let Some(first) = first {
            session
                .apply(&Command::Move {
                    canvas: 0,
                    graphics: vec![first],
                    by: kurbo::Vec2::new(5.0, 0.0),
                })
                .unwrap();
        }
        let out = write_graffle_bytes(&file_for(&file, session.document())).unwrap();
        drop(out);
        start.elapsed().as_secs_f64() * 1000.0
    });
}

/// A document of `count` shapes with words, chained by lines with labels.
fn make(count: usize, path: &Path) {
    let mut session = Session::new(Document::new());
    let across = (count as f64).sqrt().ceil() as usize;
    let mut ids = Vec::with_capacity(count);
    for at in 0..count {
        let (column, row) = (at % across, at / across);
        session
            .apply(&Command::AddShape {
                canvas: 0,
                shape: "Rectangle".to_owned(),
                bounds: Rect::new(column as f64 * 160.0, row as f64 * 100.0, 120.0, 60.0),
                name: None,
                text: Some(format!("Step {at}")),
            })
            .unwrap();
        let canvas = &session.document().canvases[0];
        let newest = canvas
            .layers
            .iter()
            .flat_map(|layer| &layer.graphics)
            .map(|graphic| graphic.id)
            .max()
            .unwrap();
        ids.push(newest);
    }
    for pair in ids.windows(2) {
        session
            .apply(&Command::Connect {
                canvas: 0,
                tail: pair[0],
                head: pair[1],
                label: Some("next".to_owned()),
                tail_magnet: None,
                head_magnet: None,
            })
            .unwrap();
    }
    let file = GraffleFile {
        data: session.document().to_plist(),
        resources: Default::default(),
        form: Form::ZIPPED,
    };
    write_graffle_file(&file, path).unwrap();
    println!("wrote {} ({count} shapes)", path.display());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // One stage once, for a profiler: `--once to_plist FILE`.
    if args.first().map(String::as_str) == Some("--once") {
        let bytes = std::fs::read(&args[2]).unwrap();
        let file = read_graffle_bytes(&bytes).unwrap();
        let document = Document::from_plist(&file.data).unwrap().document;
        match args[1].as_str() {
            "to_plist" => drop(document.to_plist()),
            "from_plist" => drop(Document::from_plist(&file.data).unwrap()),
            "read" => drop(read_graffle_bytes(&bytes).unwrap()),
            "write" => drop(write_graffle_bytes(&file_for(&file, &document)).unwrap()),
            other => panic!("no stage {other}"),
        }
        return;
    }
    if args.first().map(String::as_str) == Some("--make") {
        let count = args[1].parse().expect("a count");
        make(count, &PathBuf::from(&args[2]));
        return;
    }
    for path in args {
        report(Path::new(&path));
    }
}
