//! Writes the example document, which shows off as much of Diagrand as
//! one document can: something to open in the window and play with. It is
//! made by the engine (`diagrand_engine::example`), and the window's New
//! Example Document opens the same.
//!
//! ```text
//! cargo run -p diagrand-cli --example showcase -- examples/showcase.graffle
//! ```
//!
//! Run it again to have the document back as it was.

use std::path::PathBuf;

use diagrand_format::graffle::write_graffle_file;

fn main() {
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("examples/showcase.graffle"));
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        std::fs::create_dir_all(folder).expect("the folder could not be made");
    }
    write_graffle_file(&diagrand_engine::example::showcase(), &path)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
    println!("wrote {}", path.display());
}
