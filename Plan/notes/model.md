# How the model keeps documents whole

The rules by which a document that is not touched is written back as it was, and an edit changes only its own keys. Read it before touching `diagrand-model`.

These notes were a section of `CLAUDE.md` until 4 December 2026, when that file was cut down to what every session needs. They are kept as they were written. Add to them the day a thing is learned.

Every struct read from a plist dictionary (a *node*) keeps that dictionary as
its `source`, less the keys that became child nodes. Writing computes the
canonical form of the fields as they are now and as they were read; where the
two agree, the original entry is written back exactly, and where they differ
the new one replaces it. So an untouched document is written back identical,
and an edit changes only its own keys. All 80 documents shipped with
OmniGraffle pass through unchanged, and a test holds that.

Rules that follow, each learned the hard way or nearly:

- **The canonical form must tell any two field values apart.** An enumeration that meets an unknown value keeps it whole (`Routing::Other { line_type, bezier }`), never a bare `Other`. Otherwise changing away from the unknown value cannot remove its keys.
- **Reading a node's own fields must not depend on its children.** The old canonical form is computed from the source with the children stripped. (This is why layers are stored front to back, in file order: `ActiveLayerIndex` stays a plain index.)
- **Reading never fails.** A missing or malformed key leaves the field at its default and stays in the source. Only "not a document at all" and the old single-canvas layout are errors.
- **A child key is taken from the source only if its value has the expected type.** A `Style` that is a string stays where it is.
- **Three kinds of source:** `New` (made by Diagrand; written canonically in full), `Absent` (the file had no such dictionary; written only if it changes), `Read`.
- **Caches are dropped when stale, and a line's route is regenerated:** changed text loses `RTFD`; a changed color loses `archive`. A line's `LogicalPath` follows `Line::route`: `AsRead` writes the file's own back unless the line changed, when it is left out; `Forgotten` (`Line::forget_route`) leaves it out; `Computed` (`Line::set_route`) writes the route the line now holds. `arrange::settle` forgets and then sets, so anything that goes through it is right. A picture of the document in the file (`!Preview`, `preview.jpeg`) is left out once the document differs (`engine::save::file_for`).
- Dictionary equality in the `plist` crate ignores key order. `Source` sorts its list of taken keys for the same reason.
- Our own `Rect` is origin and size, not Kurbo's two corners, so a width survives a move.
- **Pictures added are carried in the document until it is written** (`Document::added_images`, `Document::add_image`, 4 December 2026): a picture's bytes live beside the property list, in the file's `resources`, which the model does not hold; one added since the document was read is held here, numbered after those it has (`imageN.ext`, listed in `images`), drawn from here (`DocumentImages::with_added`) and put among the resources by `save::file_for`, which writes a flat document that has gained one as zipped, and says so in its `FileType`. **A picture's sizing, scale and place are now written**, in OmniGraffle's keys (`ManualSizeImage`, `TiledImage`, `StretchImage`, `Scale`, `ScaleY`, `Offset`), a manual size always with its scale.
- **A graphic's `Layer` key that names no layer is written back as it was read only while its canvas has as many layers as the file gave it** (`Canvas::layers_read`, `assign_layer`). The key is kept so that a broken document is not mended behind anyone's back; but once a layer was deleted, a key that had been right named none, was taken for one that never did, and was written back wrong. The command line found it the day `layer delete` was written; the window had been doing it since layers were built.
- **A canonical form is a `Fields`, a list keyed by `&'static str`, not a `Dictionary`** (4 December 2026, for speed: the keys of the canonical forms were a third of all that writing a document allocated). Its keys are allocated only where an entry is written into the dictionary (`merge`, `Fields::into_dictionary` for a new node). A key given twice keeps its place and takes the later value, as a dictionary would. A field's key must be a literal or a constant.
- **While `merge` works out the canonical form of what was read, `Source::read` keeps nothing** (the thread-local `FIELDS_ONLY` in `raw.rs`): the node parsed then is thrown away once its fields are known, and copying its dictionary was a fifth of what writing allocated. No `canonical` reads its node's source; one that did would see `Source::New` there.
- **A whole number is written by a fast way** (`push_number` in `geometry.rs`): below 10^16 it has fewer than seventeen digits, so it comes out as `%.17g` would write it, and a test holds the two ways the same. Pairs and rectangles are written into one string each.
- **`Canvas::find` looks in an index of where each graphic is, and never trusts it** (`Places` in `canvas.rs`, 4 December 2026: looking graphics up was a fifth of drawing a canvas of 6,000). The layers are public and changed directly everywhere, so nothing keeps the index up to date: each place it gives is looked at and taken only if the graphic there has the ID asked; otherwise the canvas is searched, and if the graphic is found the index is worked out again. A copy of a canvas starts with the index of the one it copies. Two graphics of one ID (a broken document, `duplicate-id`) are found as before, the first in the walk, if they were there when the index was worked out; two made so afterwards may be found either way. A test changes a canvas every way it can and holds `find` to what a search gives.
