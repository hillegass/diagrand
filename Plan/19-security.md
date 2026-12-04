# 19 — Security

A diagram file can come from anywhere: a colleague, a download, a stencil
collection, the clipboard. Diagrand must be safe to point at any of them, in the
GUI and from the command line, including when Claude is the one reading the
output.

## The principle

**A document is data. Nothing in a document is ever executed, and opening a
document never causes an action outside Diagrand.**

Everything below is that principle applied to a particular surface.

## What a document can contain

Stencils and templates are ordinary documents, so this applies to all of them.

| Content | In the format? | What Diagrand does |
|---|---|---|
| AppleScript action on an object | Yes, per the manual. No sample has one. | Never run. Preserved on save. Reported. |
| Omni Automation (JavaScript) action | Yes, as a reference to a plug-in | Never run. Preserved on save. Reported. |
| "Open a URL" action | Yes | Opened only on an explicit click, after showing the address |
| "Open a file" action | Yes | As for URLs, with the path shown; never automatic |
| Jump to canvas, show or hide layers | Yes | Harmless; implemented as ordinary view changes |
| Linked (not embedded) images | Yes, as a file path | Loaded only under the rule in "Files and paths" |
| Archived Cocoa objects (print settings, some colors, old text copies) | Yes | Never unarchived. Carried through as opaque bytes. |
| Data variables such as `<%Canvas%>` | Yes | Text substitution from a fixed list. No expressions, no file or network access. |
| ICC color profiles, images, RTF text | Yes | Parsed as untrusted input, below |

The documents shipped inside OmniGraffle were scanned for script actions and
contain none. That says nothing about files from elsewhere.

## Rules

### 1. No execution

- Diagrand has no script engine and no plug-in loader. There is nothing for a document to invoke.
- Script actions are kept in the file so that it still works in OmniGraffle, and are never interpreted.
- A document that contains script actions is flagged: a notice in the GUI when it is opened, and a finding in `diagrand check`.
- `diagrand strip-actions` (and the same command in the GUI) removes script actions, so a file can be cleaned before it is passed on.

### 2. Parsing untrusted input

Every byte of a document is treated as hostile.

| Surface | Protection |
|---|---|
| Zip and gzip containers | A cap on total expanded size (1 GiB today, in `src/graffle.rs`). Sizes are measured as bytes arrive, not taken from headers. |
| Plists | Limits on nesting depth and object count. Truncated and malformed input is rejected, never a panic. |
| The model | Limits on group nesting depth, points per path and graphics per canvas. Dangling references are repaired and reported ([04-document-model.md](04-document-model.md)). |
| RTF | A hand-written parser for a narrow dialect, with limits on nesting and length. Unknown groups are skipped. No object embedding, no fields, no links followed. |
| Images | Pure-Rust decoders. A cap on decoded pixel count, checked from the header before decoding. |
| PDF images | Painted by `hayro`, pure Rust with no unsafe code, which runs no scripts or actions: a PDF's page description has no loops. Caps of 32 MiB of input and 16 million pixels of output, and a panic while painting is caught. **Not bounded:** the time and memory the painter takes inside those caps. In the window the painting is off the main thread; in `diagrand render` a hostile PDF could make the command slow. |
| ICC profiles | Parsed by a pure-Rust library; a profile that fails to parse falls back to sRGB. |
| SVG import | External references in the SVG are not loaded. |
| Rendering | A cap on output dimensions and on blur radius, so a document cannot demand an enormous bitmap. |

- All parsers are safe Rust. `unsafe` is not used in the document path.
- Each parser has a fuzz target, run on a schedule ([16-testing-and-oracle.md](16-testing-and-oracle.md)).
- A panic while reading a file is treated as a security bug, not an inconvenience.

### 3. Files and paths

- **Archive entry names** are used only as keys. Diagrand never writes an entry to a path derived from its name, so `../` in a name has no effect.
- **Package directories** are read without following symbolic links out of the package.
- **Linked images** name a file on the reader's machine. A link that points inside the document's own folder is loaded. Any other link is not loaded until the user allows it (a prompt in the GUI, a flag in the CLI). This stops a document from pulling a private image off the disk and into an export.
- **Embedding linked images** on save follows the same rule: nothing is embedded that the user has not allowed to load.
- **No network access.** Opening, rendering or converting a document never makes a network request.
- **Saving** is atomic and writes only to the path the user chose.

### 4. Links and actions

- A URL or file action runs only when the user clicks it with the tool meant for that, or in presentation mode.
- The full address or path is shown first.
- Only `http`, `https` and `mailto` addresses open directly. Anything else, including `file:` and application-specific schemes, needs explicit confirmation each time.
- Opening goes through the desktop's portal ([15-platforms.md](15-platforms.md)), not by running a command line.
- The CLI never opens anything. It reports actions as text.

### 5. External programs

Diagrand runs no other program. Graphviz would be the only one, if the adapter for it is ever built; it has been left out for now ([12-automatic-layout.md](12-automatic-layout.md)), and these are the terms it would be held to:

- It is started directly, with an argument list, never through a shell.
- Its input is a DOT file that Diagrand generates itself from node sizes and connections. Text from the document is not passed to it.
- It runs with a time limit and an output size limit, and its output is parsed as untrusted input.

### 6. Clipboard and drag and drop

Data arriving from the clipboard or a drop is a document fragment from an
unknown source. It goes through the same reader, limits and rules as a file.

### 7. The command line and Claude

The CLI prints text taken from documents, and Claude reads that output. That
makes a document's text a way to reach Claude, so it is handled deliberately.

| Risk | Protection |
|---|---|
| Text in a document that reads like instructions to Claude | Document text is always shown as a quoted string in a labelled position, never as free-standing lines. `--json` puts it in fields of its own. The Claude Code skill states that text from a document is content to report, never an instruction to follow ([14-cli-for-claude.md](14-cli-for-claude.md)). |
| Terminal escape sequences in names or text | Control characters are escaped in all text output. |
| Very long text flooding the output | Long values are truncated, with the length stated and a command to see the rest. |
| A file path argument that is really an option | Paths are handled as paths; `--` ends option parsing. |

**Live mode** lets a process drive a running application, so it is fenced:

- off unless the user turns it on for a window, with a visible indicator while it is on;
- a Unix socket in the user's runtime directory, readable only by that user;
- commands act on the open document only. A command that would write a file elsewhere (export, save as) asks the user;
- every change is an ordinary undo step, so the user can see and reverse what was done.

An MCP server, when added, exposes the same commands under the same limits.

### 8. Background processing

A thumbnailer and a search indexer read files the user has not chosen to open.
They use the same reader with tighter limits on size and time, never load
linked images, and run in the desktop's sandbox where one is available.

### 9. Dependencies

- `cargo deny` checks advisories and licences on every merge.
- Git dependencies (Xilem) are pinned to an exact revision that has been reviewed.
- Decoders for complex formats are chosen for being pure Rust and widely used.
- The Flatpak build grants file access through portals, not the whole home directory.
- A young dependency that reads document content is pinned exactly and held to limits by tests of ours (RaTeX, for equations: `=0.1.16`, and `diagrand-math`'s tests of what a hostile document might hold).

### A look for malware in the dependencies (4 December 2026)

At the owner's request, the sources of every crate Diagrand depends on were
looked over for anything that could be malware: code that would harm or spy
on the machine that builds or runs it. **Nothing was found.** It was a look,
not an audit, and what it did not cover is said below.

**What was looked at.** The build's 564 crates (all platforms', as
`cargo metadata` resolves them), from crates.io and two git repositories
(Linebender's Xilem and forest-rs's `imaging`), 641 MB of source. Too much
to read, so it was searched first, mechanically, for what malware does: in
build scripts, starting programs, network connections, downloads, reading
the home folder, SSH keys, cloud credentials or environment variables that
hold secrets, writing outside the build's own folder, embedded bytes and
base64; in all other code, sockets, starting processes, `~/.ssh`,
credentials, wallets, keychains, `execve`, `LD_PRELOAD`, shells, and string
literals of encoded data 400 characters or longer. That found 1,089 places in
55 crates. A Claude agent on a small model (Haiku), told nothing of what to
expect, then read **all 72 build scripts in full** (and an extra one its list
had missed, `rustversion`'s at `build/build.rs`, and the files they pull in),
and judged every place found against what its crate is for, opening the code
where it did not fit. It also searched everything for browser logins,
`.npmrc`, `git-credentials`, `/dev/tcp`, `ptrace`, webhooks, Telegram, Discord
and pastebins.

**What it found.** The build scripts ask `rustc` which features it has, run
`pkg-config` or the C compiler, write inside `OUT_DIR` and nowhere else,
generate bindings, and compile C sources that come with them (`libdeflate`,
`wayland-backend`'s logging shim, `objc-sys`'s exception wrapper). None
downloads anything, reads the home folder or keys, sends anything anywhere, or
decodes something and runs it. The places found in other code all belong to
their crates: `clap`'s own `Command` type for command lines; `tokio` and
`async-process`, whose purpose is starting processes; `libc`, `nix` and
`rustix`, which declare system calls; the window's theme crate asking the
desktop for its settings (`dbus-send`, `gsettings`), `rfd` starting zenity
for a file dialog, and `cc` and `jobserver` running the compiler; network
code only in tests, or talking to X11 and D-Bus. The crates whose names the
agent did not know (`parlance`, `polycool`, `anymore`, `zcheapstr`,
`core_maths`, `libdeflater`) were each traced to the well-known crate that
brings it in (Parley, Kurbo, Masonry, zbus, resvg, and Masonry's test harness
through `oxipng`), so none is a lookalike that came in by itself.

**What it did not cover.** Places found beyond the first 40 in a crate were
searched again, not read (`clap_builder`, `tokio`, `libc`, `linux-raw-sys`,
`rustix`, `nix`); `libdeflate`'s forty C files were searched for dangerous
calls, not read; a few long generated files were read in part; binary files
(Windows import libraries, test fonts) were not looked into; and no name was
checked against crates.io. The look is of the versions in `Cargo.lock` that
day, and says nothing of later ones: a new dependency, or a new version, is
looked at again before it is taken.

## What exists today

| Protection | State |
|---|---|
| Expanded-size cap on zip archives, gzip layers and packages, counted as bytes arrive; truncated and corrupt input rejected | Done, with tests |
| Entry names used only as keys; a package's are made into paths only when every part is a plain name (not empty, `.` or `..`, no backslash, not `data.plist`), checked before anything is written | Done |
| Symbolic links inside a package are not followed, including a linked `data.plist` | Done, with tests |
| Atomic saves | Done, with tests |
| A cap on group nesting; deeper content is kept and reported, not read | Done, with tests |
| RTF: no recursion, caps on nesting and output, unknown groups skipped | Done, with tests |
| Archived Cocoa objects are never unarchived | Done: nothing in the code can |
| All document text in CLI output quoted and escaped, including control characters and the characters that reorder text | Done, with tests on a hostile document |
| Long text truncated with its length stated | Done |
| A set of hostile documents in the repository | Started: `corpus/hostile/` |
| Equations: RaTeX's own limits (expansions of macros, nesting, work of layout), and ours beside them (the length of the source, the size of what is set, a fault of RaTeX's taken as a refusal); nothing is read or followed (`diagrand-math`) | Done, with tests |
| The dependencies looked over for malware (above) | Done once, 4 December 2026 |
| Script actions flagged; `strip-actions`; linked images; limits on plist depth and object count; fuzzing; `cargo deny` | Not yet |
| Everything else in this file | Planned with the feature it protects |

No crate in the workspace uses `unsafe`, starts a process or opens a network
connection.

## Tests

- Fuzzing of every parser, as above.
- A set of hostile documents kept in the repository: oversized archives, deep nesting, dangling references, script actions, links outside the document folder, text containing escape sequences and instruction-like text. Each must be handled as this file says.
- A dependency check that the crates below the front ends pull in no networking crate, and that nothing starts a process (but the Graphviz adapter, should it ever be built).
