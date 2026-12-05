# 15 — Platforms: Linux first, macOS as well

Linux is the target. macOS is also supported, because development began
there and the OmniGraffle test oracle only exists there
([16-testing-and-oracle.md](16-testing-and-oracle.md)). From 2 December 2026
most of the work is done on Linux ("Moving to Linux", below). Windows is not planned,
but nothing in the design rules it out.

## What is portable and what is not

| Layer | Linux | macOS |
|---|---|---|
| Headless core and `diagrand` CLI | Yes | Yes. Plain Rust with no platform code. |
| Windowing (winit) | Wayland. X11 is not supported (the owner's decision, 2 December 2026) | Yes |
| GPU rendering (wgpu) | Vulkan, or OpenGL ES on older hardware | Metal |
| Fonts (Fontique) | Fontconfig | Core Text |
| Accessibility (AccessKit) | AT-SPI | NSAccessibility |
| Menu bar | In-window, our own widget (*built*) | Native, through `muda` (*built*) |
| File dialogs (`rfd`) | XDG desktop portal | Native panels |
| Clipboard | Our own layer, below | `NSPasteboard`, through the same trait |
| Printing | PDF handed to the print portal | PDF handed to the system print panel |

The platform-specific parts are implementations of traits defined in the core
([02-architecture.md](02-architecture.md)). Each has a Linux implementation, a
macOS implementation, and an in-memory one for tests.

## Linux details

### Moving to Linux

The owner's decision, 2 December 2026. What it changes:

- **What the first sitting found** (2 December 2026, Pop!_OS 26.04, the COSMIC desktop on Wayland, an Intel and an NVIDIA GPU). The build needed the four `-dev` packages CI installs, by the same names, and every test passed at once. The window came up and drew its document; the owner: "It looks great." Several windows opened. Two faults, both mended that day: **a window with changes could not be closed**, because the question about saving was `rfd`'s message dialog, which on Linux starts zenity, and where zenity is missing answers Cancel without a word (now a sheet in the window, `question_sheet`, on every system); and **Ctrl+W did nothing**, because Close had been left to the Mac's own Window menu and the menu bar in the window had none (now File ▸ Close). The toolkit warned that a window's size cannot be changed once it is made, when asked to take the size that suits its document: whether COSMIC resized it is not yet known. Vello draws on the GPU, and wgpu took the Intel one by itself (`WGPU_POWER_PREF=high` asks for the NVIDIA). What follows on this list, but for the question and closing, is still to be gone through.
- **The window had never been opened on Linux before then.** Everything below it is verified there by CI. The first sitting should go through, by hand: the window coming up on Wayland, and drawing (X11 is not supported and is not tried); the menu bar in the window, by pointer and by key; Control where the Mac has Command, for shortcuts and for adding to the selection; Open, Save As and Export through the file dialogs (`rfd`, by the XDG portal); the question before changes are lost (seen, and asked in the window since 2 December 2026); typing words into a shape; the window taking the size that suits its document, which the toolkit is asked for after the window exists and a compositor may refuse; the text, with fontconfig's fonts.
- **Three faults of the toolkit were found on the Mac and worked round** (`host.rs`). They may not be Linux's faults, and Linux will have others. A window that stays blank, keys that go nowhere and a program that will not end are what the three looked like.
- **Tests that read OmniGraffle's own documents skip**, as they do in CI: the application is not installed. They are the tests of the 80 bundled documents passing through unchanged, of reading its Japanese, Korean, Chinese and Russian samples, and the route scores against its bundled documents. Run them on the Mac before a change to the model's reading or writing, or to the RTF reader, is trusted.
- **OmniGraffle is on the Mac only.** Probes are written on either machine, opened and saved there by hand, and the saved copies committed, as before. Questions are saved up in [17-roadmap.md](17-roadmap.md) and asked a batch at a time.
- **The Mac's own parts go untested day to day**: the system's menu bar (`muda`), its rule that a menu's key runs only with Command held, the window's first frame being thrown away. CI still builds and tests on macOS at every push; a real window there is looked at when the Mac is next used.
- On Linux the workspace builds and tests natively, and it is macOS that can only be type-checked, if that: leave macOS to CI.

### Where the Linux build stands

The first CI run (1 December 2026) was the first build on Linux. On Ubuntu
the whole workspace compiled, tests and all, and passed the format check and
the lints. The tests of every crate that ran passed but one, and that one was
a real fault that Linux's fonts exposed and the Mac's default font had
hidden: text in a shape did not move down to find room when its font's lines
were not as tall as first guessed. It is fixed, and the test now tries
several fonts and sizes. The second run, the same day, passed on Ubuntu and
on macOS: format, lints and every test of every crate, the widgets' among
them. So the headless core, the command-line tool and the widgets as far as
tests reach are verified on Linux. Nobody has yet opened the window on a
Linux desktop.

What was done on the Mac beforehand:

- The whole workspace type-checks for `x86_64-unknown-linux-gnu` (`cargo check --workspace --target x86_64-unknown-linux-gnu`), which exercises the code that exists only off the Mac: the in-window menu bar in place of the system's, Control as the primary modifier.
- The in-window menu bar, which is what Linux will show, is tested on the Mac in the headless harness, and `DIAGRAND_MENUS=window` shows it in a real window there.
- A CI workflow (`.github/workflows/ci.yml`) builds, lints and tests on Ubuntu and macOS at every push to `master`. It passes on both.

To build on Linux: `pkg-config` and the fontconfig development package are needed at build time (Fontique links fontconfig); the Wayland and xkbcommon libraries are loaded at run time (and X11's, by a windowing library still built with it: see below). Checking from a Mac needs a stand-in `pkg-config` that answers `-lfontconfig`, since nothing is linked; tests cannot be type-checked that way, because the test harness pulls in a C library that wants a Linux C compiler.

### Display servers

- **Wayland only.** X11 is not supported (the owner's decision, 2 December 2026): nothing is built, tested or worked round for it. winit is still built as Xilem asks for it, with both, and chooses Wayland when it is available, so on an X11 desktop the program may come up and is on its own there. To be looked at on Linux: building winit without its `x11` feature, so that the program says plainly that it needs Wayland, and CI no longer installs `libx11-dev`. That depends on what Xilem's and Masonry's own features allow at the pinned commit, and cannot be tried from the Mac.
- GNOME on Wayland does not draw window decorations for the application, so winit draws them itself. The result must be checked on GNOME, KDE and at least one wlroots compositor.
- Fractional scaling is tested at 1×, 1.25×, 1.5× and 2×.
- Wayland does not let an application read or set its window position. Only size and maximised state are restored.

### Graphics

| Machine | Path |
|---|---|
| Any GPU with Vulkan or OpenGL ES 3 | Sparse-strips GPU renderer through wgpu. No compute shaders needed. |
| No usable GPU (some virtual machines, remote sessions) | Software Vulkan (Mesa lavapipe). A CPU presentation path is the fallback if that is too slow. |
| No display at all | The CLI. It renders with `vello_cpu` and needs nothing from the system. |

### Clipboard

Masonry offers only plain text, and nothing on Wayland without XWayland. A
diagram editor needs more, so the application owns its clipboard.

A copy offers several formats at once:

| Format | Purpose |
|---|---|
| `application/x-diagrand-graphics` | The copied objects as a binary plist in the document schema. Used for paste within and between Diagrand windows. |
| `image/svg+xml` | Paste into vector tools and browsers. |
| `image/png` | Paste into anything else. |
| `text/plain` | The text of the copied objects. |

Paste accepts those formats, plus images and plain text from other programs.

Implementation, behind one `Clipboard` trait. **It waits for winit 0.31**
(decided 2 December 2026, once X11 was given up):

- winit 0.31 gains a data-transfer API. When Xilem has moved to it, the layer is a thin wrapper over that, on Linux and the Mac alike, and is built then, with the next move of the pin.
- The other way was the standard data-device protocol on the application's own Wayland connection, obtained from winit (the data-control protocols are not enough on their own, because not every compositor offers them to ordinary applications). It is hard to get right on every compositor and would be thrown away at 0.31, so it is not built. To be looked at again only if the move upstream stalls: see how it stands before deciding.
- Until then, copy and paste work between Diagrand's own windows (`App::clipboard`) and not with other programs.

The same trait serves the "we need to put plists on the clipboard" requirement
that started the project: the payload is produced by `write_plist_bytes`.

### Drag and drop

- Inside the application (stencil to canvas, swatch to object, rows in the sidebar): our own drag session ([08-gui-shell-xilem.md](08-gui-shell-xilem.md)).
- Files dropped from a file manager (images, documents): needs drop events that Masonry's winit driver ignores today. Wayland support arrives with winit 0.31, and until then there is none.

### Fonts

OmniGraffle documents name macOS fonts, such as Helvetica Neue, that are not
present on Linux.

- A substitution table maps common macOS fonts to metric-compatible free fonts where they exist, and to a sensible default where they do not.
- A substitution never changes the document. The original font name is kept and written back.
- The user is told which fonts were substituted, and `diagrand check` reports it, because substituted text can wrap differently.
- The application bundles a small set of free fonts so that new documents look the same everywhere.

### Desktop integration

- XDG portals, through `ashpd`: file chooser, printing, opening URLs, and the light or dark color-scheme setting.
- A `.desktop` file and MIME types for `.graffle`, `.gstencil` and `.gtemplate`, plus a thumbnailer that calls `diagrand render`.
- Configuration, data and cache under the XDG base directories. Stencils and templates live in the data directory as a folder tree, as they do in OmniGraffle.
- A search provider is a later option; OmniGraffle exposes document text and metadata to Spotlight.

### Packaging

| Format | Notes |
|---|---|
| Flatpak | Primary. Portals fit its sandbox, and it brings its own graphics runtime. |
| AppImage | For users who want one file. |
| `.deb` and `.rpm` | Later, built with `cargo-deb` and `cargo-generate-rpm`. |
| Static CLI binary | `diagrand` alone, built against musl, for servers and containers. |

The toolchain is installed with rustup. Xilem's `main` branch needs a Rust
newer than most distributions package.

## macOS details

- The application builds and runs with the same code, using Metal through wgpu.
- The menu bar is native: the command table that drives the in-window menus on Linux fills a `muda` menu instead.
- Keyboard shortcuts use Command where Linux uses Control. The shortcut table stores a platform-neutral "primary" modifier.
- The clipboard implementation can also read and write OmniGraffle's own pasteboard type, which would allow copy and paste between the two programs. This is a stretch goal that needs the pasteboard format confirmed against the real application.
- A `.app` bundle is made by `packaging/macos/make_app.py` (4 December 2026, at the owner's wish): the release executable, an `Info.plist`, the icon from the pictures in `packaging/macos/Icon/`, and a signature, ad hoc unless an identity is named. Signing with a Developer ID and notarizing are options of the script that wait for there to be a reason to give a macOS build to anyone, and for the certificate that wants. Still to do before the bundle is a proper Mac application: hearing a document opened from the Finder (an application delegate of our own, as winit's notes on macOS show), with the kinds of document declared in the `Info.plist` once it does; and asking about changes not saved when the program is ended from the Dock or by logging out.

## What is deliberately left behind

These OmniGraffle features are tied to macOS or to Omni's services and are not
reproduced: AppleScript, LinkBack, Services, Dictation, the Touch Bar,
OmniPresence sync, Stenciltown, and licensing. The replacements for scripting
are the command-line tool and, later, an MCP server
([14-cli-for-claude.md](14-cli-for-claude.md)).

## Packages on Linux

On Linux Diagrand never writes a document as a folder (an OmniGraffle package): only flat or zipped (the owner's decision, 4 December 2026: Linux users are not used to packages). A package is still read. One opened and saved on Linux is saved as one zipped file, somewhere asked for, and the folder left as it was; Save As always writes zipped, and flat XML comes only by export or from the command line (4 December 2026).
