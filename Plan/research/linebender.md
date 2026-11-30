# Linebender stack for a large desktop diagram editor: state as of 2026-11-30

Research date: 2026-11-30. Target: Linux (Wayland and X11) first.

## How to read this document

Every claim carries one of three tags:

- **[V26]** verified today against a primary source dated 2026 (crates.io API, a repo `main` branch cloned today, a changelog entry or blog post dated 2026).
- **[OLD]** from a source dated 2025 or earlier, or from background knowledge not re-verified today. May be stale.
- **[UNK]** could not determine.

Primary sources used:

- crates.io API and `cargo search` / `cargo info`, queried 2026-11-30.
- Shallow clones taken 2026-11-30 of `linebender/xilem` (commit `0c1a6e02`, 2026-11-30), `linebender/vello` (`d0edd37d`, 2026-11-30), `linebender/kurbo` (`6bc7521b`, 2026-11-26), `linebender/parley` (`2f36b1d8`, 2026-11-30), `linebender/peniko` (`a8ad89c7`, 2026-08-27), `forest-rs/imaging` (`737371ca`, 2026-11-30).
- Linebender blog index: https://linebender.org/blog/ (39 posts; the last status report is "Linebender in 2026 Q1", 2026-04-19).
- GitHub public API for releases, commits, issues and PRs of `linebender/xilem`.

Not consulted: the Linebender Zulip (https://xi.zulipchat.com/). It is public but was not fetched, so any roadmap discussion that lives only there is missing from this report.

---

## 0. The three facts that shape everything else

1. **Xilem and Masonry have not had a crates.io release for 13 months.** The latest is 0.4.0, published 2025-10-29. `main` has since diverged a great deal (new layout protocol, new paint API, renamed concepts). [V26] https://github.com/linebender/xilem/releases/tag/v0.4.0 and crates.io API (`updated=2025-10-29`).
2. **The renderer story changed in 2026.** The original compute-shader `vello` crate now lives under `research/` in the Vello repo and is described as "an experimental implementation". The project's forward path is the "Sparse Strips" pair: `vello_cpu` ("the most mature choice") and `vello_gpu` (renamed from `vello_hybrid` on 2026-10-02; "intended to become the primary renderer for production GPU use cases as it matures"). [V26] https://github.com/linebender/vello/blob/main/README.md
3. **Masonry no longer paints into a `vello::Scene`.** Since 2026-03-24 (xilem PR #1696) widgets paint through `imaging::Painter`, a backend-neutral command stream from the `forest-rs/imaging` project (experimental, v0.0.2). Any tutorial or example showing `fn paint(..., scene: &mut Scene)` is describing 0.4.0 or earlier. [V26] https://github.com/linebender/xilem/blob/main/masonry/src/doc/implementing_widget.md , https://github.com/forest-rs/imaging

---

## 1. Versions and maturity

### 1.1 Core crates (crates.io API, 2026-11-30) [V26]

| Crate | Latest | Published | MSRV | Licence | Notes |
|---|---|---|---|---|---|
| `xilem` | 0.4.0 | 2025-10-29 | 1.88 | Apache-2.0 | 3 releases ever (0.1 May 2024, 0.3 May 2025, 0.4 Oct 2025). `main` requires Rust **1.100** (`rust-version` in workspace Cargo.toml and CI `RUST_MIN_VER`; the READMEs still say 1.96). |
| `xilem_core`, `xilem_web` | 0.4.0 | 2025-10-29 | 1.88 | Apache-2.0 | |
| `masonry`, `masonry_core`, `masonry_winit`, `masonry_testing` | 0.4.0 | 2025-10-29 | 1.88 | Apache-2.0 | `main` adds `masonry_imaging` and `xilem_masonry` (unpublished). |
| `tree_arena` | 0.2.0 | 2025-10-29 | 1.88 | Apache-2.0 | Masonry's widget storage. |
| `vello` (compute, "research") | 0.12.0 | 2026-11-11 | 1.89 | Apache-2.0 OR MIT | 15 releases; 0.9 May, 0.10 Aug, 0.11 Oct, 0.12 Nov 2026. README still says "alpha state". |
| `vello_cpu` | 0.4.0 | 2026-11-11 | 1.89 | Apache-2.0 OR MIT | 0.1.0 2026-07-29, 0.2.0 2026-08-07, 0.3.0 2026-10-02, 0.4.0 2026-11-11. ~12M recent downloads. |
| `vello_gpu` | 0.4.0 | 2026-11-11 | 1.89 | Apache-2.0 OR MIT | New name of `vello_hybrid` since 0.3.0 (2026-10-02). |
| `vello_hybrid` | 0.2.0 | 2026-08-07 | 1.88 | Apache-2.0 OR MIT | **Dead name.** No further releases; use `vello_gpu`. |
| `vello_common` | 0.4.0 | 2026-11-11 | 1.89 | Apache-2.0 OR MIT | Shared by CPU and GPU renderers. |
| `glifo` | 0.5.0 | 2026-11-11 | 1.89 | Apache-2.0 OR MIT | Glyph rendering/caching shared by `vello_cpu` and `vello_gpu`; "should be considered in development" (Q1 2026 blog). |
| `vello_api` | 0.0.7 | 2026-03-24 | 1.92 | Apache-2.0 OR MIT | Unified-API attempt; blog says it "proved more complex than intended". Single release. Treat as stalled. |
| `kurbo` | 0.13.1 | 2026-05-13 | 1.85 | Apache-2.0 OR MIT | 0.12 Sep 2025, 0.13.0 Nov 2025, 0.13.1 May 2026. Unreleased `main` has a new cubic-offset algorithm (2.8x faster stroking). |
| `peniko` | 0.6.1 | 2026-05-15 | 1.85 | Apache-2.0 OR MIT | 0.6.0 2026-01-09. |
| `color` | 0.3.3 | 2026-05-05 | 1.82 | Apache-2.0 OR MIT | |
| `parley` | 0.13.0 | 2026-11-06 (crates.io 11-12) | 1.88 | Apache-2.0 OR MIT | Fast cadence in 2026: 0.8 Mar, 0.9 Apr, 0.10 Jun, 0.11 Jun, 0.11.1 Aug, 0.12 Oct, 0.13 Nov. Unreleased `main` MSRV is 1.96. |
| `parley_engine` | 0.13.0 | 2026-11-12 | 1.88 | Apache-2.0 OR MIT | New in 0.12 (Oct 2026): lower-level analysis/shaping layer under Parley. |
| `fontique` | 0.13.0 | 2026-11-12 | 1.88 | Apache-2.0 OR MIT | Versioned with Parley. |
| `accesskit` | 0.25.2 | 2026-10-25 | 1.87 | MIT OR Apache-2.0 | Separate org (AccessKit). |
| `accesskit_unix` | 0.24.1 | 2026-10-25 | 1.87 | MIT OR Apache-2.0 | AT-SPI adapter. |
| `accesskit_winit` | 0.34.2 | 2026-10-25 | 1.87 | Apache-2.0 | |
| `anymore` | 1.0.0 | 2025-08-04 | 1.86 | Apache-2.0 OR MIT | `AnyDebug`; used for Masonry actions. Stable, tiny. |
| `ui-events`, `ui-events-winit` | 0.3.0 | 2026-01-18 | 1.85 | Apache-2.0 OR MIT | Pointer/keyboard event vocabulary used by Masonry (forest-rs). |
| `fearless_simd` | 1.3.0 | 2026 | | | 1.0 announced 2026-09-22 (https://linebender.org/blog/fearless-simd-1-0/). |
| `winit` | stable 0.30.13 (2026-03-02); 0.31.0-beta.4 (2026-10-24) | | 1.86 | Apache-2.0 | See section 4. |
| `wgpu` | 30.0.2 | 2026-11-12 | 1.87 | MIT OR Apache-2.0 | Xilem `main`, `vello` 0.11+, `vello_gpu` 0.3+ all use wgpu 30. |

### 1.2 Newer "forest-rs" crates (Linebender-adjacent, same people) [V26]

Source: https://github.com/forest-rs (org listing via GitHub API today).

| Crate | Latest | Published | Status |
|---|---|---|---|
| `imaging` | 0.0.2 | 2026-11-30 | "The core API is experimental and may change." Repo created 2026-02-02. Masonry `main` pins it by **git rev**, not a crates.io version. |
| `imaging_vello_cpu`, `imaging_wgpu`, `imaging_vello`, `imaging_vello_hybrid` | 0.0.3 | 2026 | Backends for `imaging`. Also `imaging_tiny_skia` (first published today), `imaging_skia`, `svg_imaging`, `velato_imaging`. |
| `understory_view2d` | 0.1.0 | 2026-05-17 | Headless pan/zoom camera (`Viewport2D`), world/device conversion, fit-to-view. |
| `understory_virtual_list` | 0.1.2 | 2026-05-22 | Used by Masonry's `VirtualScroll` since 2026-07-03. |
| `understory_timing` | 0.1.2 | 2026 | Used by Masonry timers. |
| `understory_anchor`, `understory_overlay` | 0.1.0 | 2026 | Headless popover/menu geometry and lifecycle. Xilem PR #1879 (open, 2026-11-27) adopts anchoring for tooltips and selector menus. |
| Other `understory_*` (`box_tree`, `index`, `precise_hit`, `selection`, `responder`, `event_state`, `node_graph`, `outline`, `inspector`, `focus`, ...) | not on crates.io | | The README describes them, but the crates.io API returns "does not exist" for the ones checked (`understory_index`, `understory_box_tree`, `understory_precise_hit`, `understory_selection`, `understory_responder`, `understory_node_graph`, `understory_event_state`). Git dependency only. https://github.com/forest-rs/understory |
| `overstory` | 0.0.1 | 2026-05-28 | A separate WPF/WinUI-inspired retained toolkit by the same author. "Early, pre-release", no CI. Has a node-graph demo. Not a Xilem replacement today, but shows where one maintainer's attention is going. https://github.com/forest-rs/overstory |
| `subduction` | not on crates.io under that name | | System-compositor integration experiment (video, native-view embedding). |

### 1.3 Stated stability

- Xilem/Masonry: "This is alpha-quality software. There are plenty of missing features. We expect to continue active development, including making major breaking changes." (0.4.0 release notes, 2025-10-29) [OLD, but nothing newer supersedes it]. The repo README today still opens with "An experimental Rust architecture for reactive UI". [V26]
- The 0.4.0 notes promised a changelog from then on; **there is still no CHANGELOG.md in the Xilem repo** (404 on `main`). [V26]
- MSRV policy across Linebender: MSRV bumps are not treated as breaking and can land in patch releases. [V26] (every README)
- Vello CPU: "a solid CPU-only 2D renderer with broad, reliable feature support". Vello GPU: "slightly less mature than its CPU-only counterpart". Vello compute: alpha / research. [V26]
- Parley: described by Raph Levien on 2026-11-21 as the solved-problem text layout choice, "funded by Google, Canva, and Dioxus (now Cognition), and used by most new toolkits". [V26] https://linebender.org/blog/next-100-guis/

### 1.4 Activity and staffing signals [V26]

- Xilem commits per month (GitHub API, last 300 commits): 2025-12: 34, 2026-01: 67, 02: 34, 03: 23, 04: 46, 05: 27, **06: 1, 07: 6, 08: 10, 09: 1, 10: 8**, 11: 21. There was a five-month lull from June to October 2026, with a clear pickup in the last week of November 2026.
- Authors of the last 100 commits (since 2026-04-15): PoignardAzur 32, xStrom 18, waywardmonkeys 9, tomcur 7, RagibHasin 6, others.
- "Raph Levien and Daniel McNab ... have moved across the world and started full-time jobs at Canva. Work on Linebender crates remains a core part of their responsibilities." Weekly office hours "paused for the rest of the year". The monthly status blog stopped after the Q1 post. https://linebender.org/blog/tmil-25/ (2026-04-19)
- Vello and Parley, by contrast, shipped releases every 4 to 6 weeks through 2026 with detailed changelogs.

---

## 2. Xilem and Masonry architecture as it is now

Two APIs exist and they are not compatible. Decide first which one you are on.

| | crates.io 0.4.0 (Oct 2025) | git `main` (Nov 2026) |
|---|---|---|
| Layout | `fn layout(&mut self, ctx, props: &mut PropertiesMut, bc: &BoxConstraints) -> Size` | `fn measure(&mut self, ctx, props, axis: Axis, len_req: LenReq, cross_length: Option<Length>) -> Length` plus `fn layout(&mut self, ctx, props, size: Size)` |
| Paint | `fn paint(&mut self, ctx, props, scene: &mut vello::Scene)` | `fn paint(&mut self, ctx, props, painter: &mut imaging::Painter<'_>)` plus optional `pre_paint` / `post_paint` |
| Overlays | "layers" (basic) | "subwindows" (renamed 2026-11-24, #1870), attached subwindows, tooltip and selector menu |
| Renderer | Vello compute 0.6 hardcoded | `imaging` with cargo features `imaging_vello` (default), `imaging_vello_hybrid`, `imaging_skia` |
| Deps | vello 0.6, parley 0.6, accesskit 0.21, winit 0.30.12 | wgpu 30, parley 0.12, accesskit 0.25.2, winit 0.30.13, kurbo 0.13.1, peniko 0.6.1 |
| Widget coords | physical-ish | logical pixels (#1787, 2026-05-11), `Length` type |

Sources: https://docs.rs/masonry_core/0.4.0/masonry_core/core/trait.Widget.html [OLD], `masonry_core/src/core/widget.rs` on `main` [V26], crates.io dependency API [V26].

Everything below describes **`main`** unless marked otherwise.

### 2.1 Crate layering [V26]

Source: https://github.com/linebender/xilem/blob/main/ARCHITECTURE.md

- `xilem_core`: the `View` trait, view sequences, `lens`, `map_state`, `map_action`, `memoize`, `fork`, `run_once`, environment (`provides` / `with_context`).
- `xilem_masonry`: the Masonry backend (all the views, `Pod`, `ViewCtx`, `WidgetView`).
- `xilem`: batteries-included wrapper (winit event loop, tokio runtime, `Xilem`, `window`, `WindowOptions`).
- `masonry_core`: widget tree engine, passes, contexts, properties, events.
- `masonry`: built-in widgets, properties, default theme.
- `masonry_winit`: winit driver (windows, IME, clipboard, AccessKit, rendering surfaces).
- `masonry_imaging`: bridge to `imaging` backends. An open draft PR (#1887, 2026-11-29) proposes removing this crate again, so expect churn here.
- `masonry_testing`: headless `TestHarness`, renders screenshots with `imaging_vello_cpu`, snapshot assertions.

### 2.2 How a Xilem app is structured [V26]

- **State**: one owned app-state struct. `Xilem::new_simple(state, logic, WindowOptions::new("title"))` for one window, or `Xilem::new(state, logic)` where `logic: fn(&mut State) -> impl Iterator<Item = WindowView<State>>` for several. The state implements `AppState { fn keep_running(&self) -> bool }`. Run with `.run_in(EventLoop::with_user_event())`.
- **View functions**: plain functions returning `impl WidgetView<State> + use<>`. They are re-run after every state mutation; the new view tree is diffed against the previous one and the retained Masonry widget tree is patched. Views are cheap, short-lived values.
- **Components and lenses**: a component is just a function over a sub-state. Adapt with `lens(component, |parent| &mut parent.child)`, `view.map_state(|parent| &mut parent.child)`, and `view.map_action(|state, child_action| ...)`. The app state is available during reconciliation since 0.4 (#1079), which improved `lens`.
- **Message passing**: widgets call `ctx.submit_action::<Self::Action>(...)`; Masonry delivers it to the driver; Xilem routes it down the view tree by id path to `View::message`, which usually runs the user's closure with `&mut State` and returns `MessageResult::{Action, RequestRebuild, Nop, Stale}`.
- **Async**: `xilem` re-exports `tokio`. `task(init_future, on_event)` runs a future tied to a view's lifetime and feeds messages back through a `MessageProxy`; `worker(...)` is the same with a channel for sending work in; `fork(view, task)` attaches a non-widget view alongside a widget view; `run_once`. There is an open PR to allow `smol` instead (#1833). Example: `xilem/examples/http_cats.rs`, `stopwatch.rs`.
- **Avoiding rebuild cost**: `memoize(data, |data| view)` and `frozen(...)` skip subtrees whose inputs did not change. For a diagram canvas this matters: do not express thousands of shapes as individual views. Put the document behind one custom widget and feed it changes.
- **Dynamic typing**: `AnyWidgetView` / `.boxed()`, `OneOf` for enum-like branches.
- **Environment/context**: `provides(...)` / `with_context(...)` (early; "Early environment/context support" in 0.4 notes). An `AppCtx` for shared app-wide services is an open PR (#1766).
- **Styling**: `Style` trait methods on views set Masonry properties (padding, background, border, corner radius, ...); properties now cascade (#1691, 2026-04-02); tree-wide default properties can be swapped at runtime (#1821, #1822).
- Docs: https://github.com/linebender/xilem/blob/main/xilem/ARCHITECTURE.md (its "Writing Xilem code" section is self-marked "TODO - This section needs a rewrite"), https://github.com/linebender/xilem/blob/main/docs/xilem_tutorial.md , examples under https://github.com/linebender/xilem/tree/main/xilem/examples (`components.rs`, `elm.rs`, `state_machine.rs`, `memoization.rs`, `multiple_windows.rs`, `to_do_mvc.rs`, `canvas.rs`, `external_event_loop.rs`).

### 2.3 The Masonry `Widget` trait on `main` [V26]

Source: `masonry_core/src/core/widget.rs` at `0c1a6e02`; tutorial at https://github.com/linebender/xilem/blob/main/masonry/src/doc/implementing_widget.md and https://github.com/linebender/xilem/blob/main/masonry/src/doc/implementing_container_widget.md

Required:

```rust
type Action: Any + Debug;
fn register_children(&mut self, ctx: &mut RegisterCtx<'_>);
fn measure(&mut self, ctx: &mut MeasureCtx<'_>, props: &PropertiesRef<'_>,
           axis: Axis, len_req: LenReq, cross_length: Option<Length>) -> Length;
fn layout(&mut self, ctx: &mut LayoutCtx<'_>, props: &PropertiesRef<'_>, size: Size);
fn paint(&mut self, ctx: &mut PaintCtx<'_>, props: &PropertiesRef<'_>, painter: &mut Painter<'_>);
fn accessibility_role(&self) -> Role;
fn accessibility(&mut self, ctx: &mut AccessCtx<'_>, props: &PropertiesRef<'_>, node: &mut Node);
fn children_ids(&self) -> ChildrenIds;
```

Provided (override as needed):

```rust
fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, props: &mut PropertiesMut<'_>, event: &PointerEvent);
fn on_text_event(&mut self, ctx: &mut EventCtx<'_>, props: &mut PropertiesMut<'_>, event: &TextEvent);
fn on_access_event(&mut self, ctx: &mut EventCtx<'_>, props: &mut PropertiesMut<'_>, event: &AccessEvent);
fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, props: &mut PropertiesMut<'_>, interval: u64);
fn on_action(&mut self, ctx: &mut ActionCtx<'_>, props: &mut PropertiesMut<'_>, action: &ErasedAction, source: WidgetId);
fn update(&mut self, ctx: &mut UpdateCtx<'_>, props: &mut PropertiesMut<'_>, event: &Update);
fn property_changed(&mut self, ctx: &mut UpdateCtx<'_>, property_type: TypeId);
fn compose(&mut self, ctx: &mut ComposeCtx<'_>);
fn pre_paint(...); fn post_paint(...);
fn as_subwindow(&mut self) -> Option<&mut dyn Subwindow>;
fn accepts_pointer_interaction(&self) -> bool;      // default true
fn propagates_pointer_interaction(&self) -> bool;   // default true
fn accepts_focus(&self) -> bool;                     // default false
fn accepts_text_input(&self) -> bool;                // default false (true enables IME)
fn get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon;
fn find_widget_under_pointer<'c>(&'c self, ctx: QueryCtx<'c>, pos: Point) -> Option<WidgetRef<'c, dyn Widget>>;
fn make_trace_span(&self, id: WidgetId) -> Span; fn get_debug_text(&self) -> Option<String>;
```

Events:

- `PointerEvent` is `ui_events::pointer::PointerEvent`: `Down`, `Up`, `Move`, `Cancel`, `Enter`, `Leave`, `Scroll`, `Gesture`. [V26] https://docs.rs/ui-events/0.3.0/ui_events/pointer/enum.PointerEvent.html . What `Gesture` carries on Linux (pinch on Wayland touchpads) was not verified. [UNK]
- `TextEvent`: `Keyboard(KeyboardEvent)`, `Ime(Ime)`, `WindowFocusChange(bool)`, `ClipboardPaste(String)`. The source carries the comment `// TODO - Handle rich text copy-pasting`.
- `Update`: `WidgetAdded`, `DisabledChanged`, `StashedChanged`, `HoveredChanged`, `ChildHoveredChanged`, `ActiveChanged`, `FocusChanged`, `ChildFocusChanged`, `RequestPanToChild(Rect)`, `TimerExpired(TimerKey)`, `FontsChanged`.
- `AccessEvent { action: accesskit::Action, data }`.

Context methods you will use in a canvas widget (all in `masonry_core/src/core/contexts.rs`):

- Pointer: `capture_pointer()`, `release_pointer()`, `local_position(physical_pos) -> Point`, `to_local`, `to_window`, `is_hovered`, `is_active`, `has_pointer_capture`.
- Focus and text: `request_focus()`, `set_focus(id)`, `resign_focus()`, `is_focused`, `set_ime_area(Rect)`, `clear_ime_area()`, `set_clipboard(String)`.
- Invalidation: `request_render()`, `request_paint_only()`, `request_pre_paint()`, `request_post_paint()`, `request_layout()`, `request_compose()`, `request_anim_frame()`, `request_accessibility_update()`, `request_cursor_icon_change()`.
- Timers (added today, #1890): `set_timer(TimerKey, Duration)`, `cancel_timer`, delivered as `Update::TimerExpired`.
- Geometry: `content_box()`, `border_box()`, `paint_box()`, `bounding_box()`, `window_transform()`, `scale_factor()`, `set_clip_path(Rect)`, `set_paint_insets`.
- Text: `text_contexts() -> (&mut FontContext, &mut LayoutContext<BrushIndex>)` gives the shared Parley contexts; `masonry::core::render_text` draws a Parley layout into a `Painter`.
- Children: `LayoutCtx::{compute_size, run_layout, place_child}`, `ComposeCtx::set_child_scroll_translation`, `set_transform(Affine)` on a child via `WidgetMut`, `mutate_self_later` / `mutate_child_later`.
- Overlays: `create_subwindow`, `create_attached_subwindow`, `reposition_subwindow`, `remove_subwindow`.
- Window: `drag_window()`, `drag_resize_window()`, `toggle_maximized()`, `minimize()`, `exit()`, `show_window_menu()` (enough to build client-side decorations).

Mutation from outside goes through `WidgetMut<'_, W>` setter functions that set the right invalidation flags, for example `fn set_color(this: &mut WidgetMut<'_, Self>, c: Color) { this.widget.color = c; this.ctx.request_paint_only(); }`.

Painting: `imaging::Painter` offers `fill(shape, brush)`, `fill_rect`, `stroke(shape, &Stroke, brush)`, `glyphs(...)`, `blurred_rounded_rect`, `draw_image`, `push_clip`/`with_fill_clip`/`with_stroke_clip`, `push_group`/`with_group` (opacity, blend, filters), `record_mask`/`with_masked_group`, `replay(&record::Scene)`, with builder modifiers `.transform(Affine)`, `.fill_rule(..)`, `.brush_transform(..)`, `.composite(..)`, `.draw()`. Shapes are Kurbo; brushes are Peniko. [V26] `imaging/src/painter.rs`. Per-backend feature coverage "varies across backends" (imaging README).

### 2.4 Exposing a custom widget as a Xilem view [V26]

Pattern, modelled on `xilem_masonry/src/view/canvas.rs` (a sketch: the `build`/`rebuild`/`teardown`/`message` signatures are copied from `main`, the bodies are illustrative and the exact return type of `take_message` should be checked against the pinned commit):

```rust
impl<State: 'static, Action, F> View<State, Action, ViewCtx> for MyView<State, F> {
    type Element = Pod<MyWidget>;
    type ViewState = ();
    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, ()) {
        (ctx.with_action_widget(|ctx| ctx.create_pod(MyWidget::new(..))), ())
    }
    fn rebuild(&self, prev: &Self, _: &mut (), _ctx: &mut ViewCtx,
               mut element: Mut<'_, Self::Element>, state: &mut State) {
        if self.x != prev.x { MyWidget::set_x(&mut element, self.x.clone()); }
    }
    fn teardown(&self, _: &mut (), _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}
    fn message(&self, _: &mut (), message: &mut MessageCtx,
               _element: Mut<'_, Self::Element>, state: &mut State) -> MessageResult<Action> {
        match message.take_message::<MyWidgetAction>() {
            Some(action) => MessageResult::Action((self.callback)(state, *action)),
            None => MessageResult::Stale,
        }
    }
}
impl<State, F> ViewMarker for MyView<State, F> {}
```

`with_action_widget` registers the widget so its `submit_action` calls are routed to this view's `message`.

### 2.5 Planning the diagram canvas

The built-in `Canvas` widget (added December 2025, #1519) is not enough. It stores an `imaging::record::Scene`, re-records the whole scene from a closure on every Xilem rebuild, emits only `CanvasSizeChanged`, and handles no input. [V26] `masonry/src/widgets/canvas.rs`. Write a dedicated Masonry widget:

- **Ownership**: the widget holds a cheap handle to the document (for example `Arc` snapshot plus revision counter) and its own transient interaction state (camera, hover, drag-in-progress, rubber band). The Xilem view passes the new snapshot in `rebuild`; the widget emits semantic actions (`MoveShapes{..}`, `BeginTextEdit(id)`, `SelectionChanged`) that the app applies to the model and its undo stack. Keep per-pointer-move feedback inside the widget (`request_paint_only`) so the Xilem view tree is not rebuilt at 120 Hz.
- **Pan/zoom**: keep an `Affine` (or `understory_view2d::Viewport2D`) in the widget; handle `PointerEvent::Scroll` and `Gesture`; apply via `painter.fill(..).transform(view)`. `Portal` is a scroll area with scrollbars, not a zoomable infinite canvas.
- **Hit testing**: do it yourself inside `on_pointer_event` after `ctx.local_position(..)` and the inverse camera transform. Masonry's own hit testing is rect/clip based per widget (`find_widget_under_pointer`). Use Kurbo `Shape::contains`/`winding`, `ParamCurveNearest::nearest` for lines, plus a spatial index (`rstar`, or `understory_index`/`understory_box_tree`/`understory_precise_hit` from git).
- **Drag interactions**: `ctx.capture_pointer()` on `Down`, track on `Move`, commit on `Up`, revert on `Cancel`. Reference implementations: `masonry/src/widgets/split.rs`, `slider.rs`, `scroll_bar.rs`, `text_area.rs`.
- **Cursor**: `get_cursor(ctx, pos) -> CursorIcon` plus `ctx.request_cursor_icon_change()` when the answer changes without pointer motion.
- **In-place text editing**, two routes:
  1. Make the canvas a container widget and add a child `TextArea<true>` positioned with `place_child` and scaled with a child transform; it brings selection, IME, clipboard and accessibility for free, but it is **single-style text** (see section 7).
  2. Own a `parley::PlainEditor` (or your own rich-text editor built on `Layout`, `Cursor`, `Selection`) inside the canvas widget; return `true` from `accepts_focus` and `accepts_text_input`; handle `TextEvent::Keyboard`/`Ime`/`ClipboardPaste`; call `ctx.set_ime_area(..)`. `masonry/src/widgets/text_area.rs` is the template (about 1,400 lines).
- **Accessibility**: `accessibility_role() -> Role::Canvas`; to expose shapes, push extra nodes through `AccessCtx::tree_update()` with ids from `AccessCtx::next_node_id()`.
- **Testing**: `masonry_testing::TestHarness` drives pointer/keyboard events headlessly and snapshot-tests renders (`assert_render_snapshot!`); recent commits add interaction tests to examples (#1862).

Best current examples:

- https://github.com/linebender/xilem/blob/main/masonry/examples/custom_widget.rs
- https://github.com/linebender/xilem/blob/main/masonry/src/widgets/canvas.rs and https://github.com/linebender/xilem/blob/main/xilem_masonry/src/view/canvas.rs , https://github.com/linebender/xilem/blob/main/xilem/examples/canvas.rs
- https://github.com/linebender/xilem/blob/main/masonry/src/widgets/text_area.rs (focus, IME, clipboard, Parley editor, AccessKit text)
- https://github.com/linebender/xilem/blob/main/masonry/src/widgets/portal.rs (scrolling, compose pass)
- https://github.com/linebender/xilem/blob/main/masonry_core/src/doc/masonry_concepts.md and `pass_system.md`
- **Runebender** (the Xilem port of the font editor), https://github.com/fontgarden/runebender (redirects from `eliheuer/runebender-xilem`; 117 stars, pushed 2026-11-30, about 1,650 commits, 390 Rust files). Its glyph editor is the closest existing analogue to a diagram canvas: see `src/application/view/canvas/editor/{view.rs, pointer.rs, keyboard.rs, paint.rs, menu.rs, tools/{select,pen,hand,shapes,text}.rs}`. [V26]

---

## 3. Widget inventory

### 3.1 Masonry widgets on `main` (file list of `masonry/src/widgets/`, 2026-11-30) [V26]

`Align`, `Badge`, `Badged`, `Button`, `Canvas`, `Checkbox`, `CollapsePanel`, `DisclosureButton`, `Divider`, `Flex`, `Grid`, `Image`, `IndexedStack`, `Label`, `Pagination`, `Passthrough`, `Portal`, `ProgressBar`, `Prose`, `RadioButton`, `RadioGroup`, `ResizeObserver`, `ScrollBar`, `Selector` (+ `SelectorItem`), `SizedBox`, `Slider`, `Spinner`, `Split`, `StepInput`, `Svg`, `Switch`, `TextArea`, `TextInput`, `VariableLabel`, `VirtualScroll`, `ZStack`. Subwindow widgets: `Tooltip`, `SelectorMenu`.

### 3.2 Xilem views on `main` (`xilem_masonry/src/view/`) [V26]

`badge`, `badged`, `button` (incl. `text_button`), `canvas`, `checkbox`, `collapse_panel`, `divider`, `flex` (`flex_row`/`flex_col`), `grid`, `image`, `indexed_stack`, `label`, `portal`, `progress_bar`, `prose`, `radio_button`, `radio_group`, `resize_observer`, `sized_box`, `slider`, `spinner`, `split`, `svg`, `switch`, `text_input`, `transformed`, `variable_label`, `virtual_scroll`, `zstack`, plus non-widget `task`, `worker`, `prop`.

Masonry widgets with **no Xilem view yet**: `Selector` (the dropdown), `StepInput`, `Pagination`, `Tooltip`, standalone `TextArea`, `DisclosureButton`, `Align`.

In crates.io 0.4.0 you additionally lose everything added since October 2025: `Canvas`, `Svg`, `Divider`, `CollapsePanel`, `StepInput`, `RadioButton`/`RadioGroup`, `Switch`, `Selector`, `Badge`, `Pagination`, `ResizeObserver`, tooltips. (Derived from commit dates; the 0.4.0 notes list "New slider widget" and "Basic layer system" as the newest items.) [V26 for dates]

### 3.3 Mapping to what a diagram editor needs

| Need | Status on `main` | Notes |
|---|---|---|
| Button, checkbox, radio, switch | Exists | Hover/pressed styling for buttons is an open PR (#1829). |
| Single-line text input | Exists (`TextInput`) | Placeholder, alignment, clip. Known bug: unbound Ctrl/Alt chords type the letter (#1855, open, 2026-10-17). |
| Multi-line text area | Exists (`TextArea`, `Prose` read-only) | Single style for the whole text. |
| Slider | Exists | |
| Number stepper | Masonry `StepInput` exists | No Xilem view. |
| Scroll area | Exists (`Portal`) | Auto-hiding scrollbars (#1773). |
| Split panes | Exists (`Split`) | Two children, draggable bar, min lengths, start/end anchored split point. |
| Flex and grid layout | Exists | Grid track sizing added 2026-08-07 (#1794). Wrapping grid requested (#1785). |
| Stack / z-order | Exists (`ZStack`, `IndexedStack`) | |
| Lists / virtual scrolling | Exists (`VirtualScroll`) | 1-D, on `understory_virtual_list`. No selection model, no multi-column table. |
| Images, SVG display | Exists (`Image`, `Svg` via usvg) | |
| Spinner, progress bar | Exists | |
| Collapsible panel | Exists (`CollapsePanel`) | Useful for inspectors. |
| Tooltip | Masonry only | No Xilem view; anchoring PR open (#1879); tooltip events draft (#1889). |
| Dropdown / combo box | Masonry `Selector` only, string options only | No Xilem view; no editable combo box. |
| Canvas | Exists but display-only | See 2.5. |
| **Tabs** | **Missing** | `IndexedStack` gives the content switch; tab bar must be built. |
| **Tree view** | **Missing** | `understory_outline`/`understory_inspector` are headless helpers (git only). Community: `xilem_extras` (below). |
| **Table / data grid** | **Missing** | |
| **Menu bar, context menu, popup menu** | **Missing** | Tracking issue #1343 (open since 2025-08). |
| **Popover / general floating panel** | **Missing as a widget** | Subwindow API exists to build on. |
| **Modal dialog** | **Missing** | Issue #356 "Re-add Dialog feature" open since 2023. |
| **Colour picker** | **Missing** | The gallery has a demo `horizontal_color_picker.rs`, not a library widget. |
| **Toolbar, status bar, dock/panel manager** | **Missing** | Compose from flex + buttons. |
| **Rich-text editor** | **Missing** | |
| **Drag-and-drop source/target widgets** | **Missing** | |
| Icon set / icon button | Missing | Use `Svg` or glyph fonts. |

Community widget crates seen in Xilem issues (health not verified [UNK]): `xilem_extras` by baltobor (tree views, lists, tables, calendars, a muda-based native menu wrapper), https://github.com/baltobor/xilem_extras ; `gnui` (GNOME-styled widgets), https://codeberg.org/gnui/gnui . Both mentioned in https://github.com/linebender/xilem/issues/1765 and #1768 (April 2026).

---

## 4. Desktop integration

Windowing: Xilem `main` and 0.4.0 both use **winit 0.30** (0.30.13 on `main`). [V26] A tracking issue for moving to winit 0.31 was opened 2026-11-25 (#1874) with a draft PR (#1875); it notes "Winit 0.31 is reportedly coming soon" and "there's no migration guide yet". winit 0.31 has been in beta since 2025-11-16 (beta.4 on 2026-10-24). [V26] https://github.com/linebender/xilem/issues/1874

| Capability | Status in Xilem/Masonry `main` | Workaround / crate |
|---|---|---|
| **Multiple windows** | **Supported** since 0.4 (#1038, #992, #1388). `window(id, title, view)` per window, `WindowId::next()`, per-window `on_close`. Example `xilem/examples/multiple_windows.rs`. [V26] | None needed. Parent/child and modal relationships are not exposed. |
| **Menu bar** | **Missing.** | In-app menu bar built from Masonry subwindows is the only portable Linux route. `muda` 0.22.0 (2026-11-25, healthy) gives native menus on macOS/Windows; on Linux it is GTK-based and needs a GTK window, which a winit window is not [OLD, verify]. Runebender uses `muda` on macOS only. [V26 from its Cargo.toml] |
| **Context menus** | **Missing.** Subwindow machinery exists (`create_subwindow`, `SubwindowType::{Tooltip, Selector, Other}`), and `SelectorMenu` is a working precedent. [V26] | Build a `Menu`/`MenuItem` subwindow widget. `understory_anchor`/`understory_overlay` (0.1.0 on crates.io) provide placement and dismiss logic. Popups are in-window layers today, so they cannot extend past the window edge; winit 0.31 adds native popups (`WindowType::Popup` with xdg-positioner semantics) which Masonry could adopt later. [V26 winit changelog] |
| **Modal dialogs** | **Missing** (#356). | In-window overlay via `zstack` or a subwindow with an input-blocking scrim; or a second top-level window (not truly modal on winit 0.30). winit unreleased adds `WindowType::Dialog` / `with_modal()` on Wayland (xdg-dialog-v1), Windows and macOS. [V26] For simple message boxes, `rfd::MessageDialog`. |
| **Native file open/save dialogs** | Not in Xilem. | `rfd` 0.18.0 (2026-11-07, 22M recent downloads, MIT). On Linux use the `xdg-portal` feature (no GTK link); needs xdg-desktop-portal running. Runebender does exactly this (`rfd` with `default-features = false, features = ["xdg-portal"]`). Call via `task`/`tokio` using `AsyncFileDialog`. [V26] |
| **Clipboard: plain text** | Supported through `copypasta` 0.10.2 (last release 2025-04). Copy via `ctx.set_clipboard(String)`; paste is detected by `masonry_winit` as a hard-coded Ctrl+V (Cmd+V on macOS) and delivered as `TextEvent::ClipboardPaste(String)`. [V26] | **On Wayland without XWayland the clipboard silently does nothing**: construction falls back to `NopClipboardContext` (source comment in `masonry_winit/src/event_loop_runner.rs`; issue #1419, open since 2025-10-15). |
| **Clipboard: custom MIME types, images** | **Missing.** Only `String`. | Bypass Masonry and own the clipboard yourself. Options: `arboard` 3.7.0 (2026-10-15): text, HTML, images, file lists; enable feature `wayland-data-control` for native Wayland, which depends on the compositor supporting `ext-data-control-v1` or `wlr-data-control` [V26 arboard README]; it has no arbitrary-MIME API [OLD, verify]. `wl-clipboard-rs` 0.9.5 (2026-10-26): arbitrary MIME types on Wayland, same data-control protocol requirement. `smithay-clipboard` 0.7.3 (2025-11): uses the normal `wl_data_device` path that every compositor supports, but needs the app's `wl_display` pointer (obtainable from winit via raw-window-handle) and is text-oriented [OLD, verify]. X11: `x11rb`-based (`arboard`, or `clipboard-rs` 0.3.5). Longer term, winit 0.31.0-beta.4 adds `ActiveEventLoop::clipboard`/`set_clipboard` "through the data transfer API, implemented on Wayland, X11, macOS and Windows" plus primary selection; that is the likely proper fix once Xilem moves to 0.31. [V26] For a diagram app the practical plan is: put your native format on a custom MIME type plus `image/svg+xml`, `image/png` and `text/plain` fallbacks, behind your own small clipboard trait. |
| **Drag and drop within the app** | No framework support, but fully doable inside one widget with pointer capture. Across widgets (palette to canvas) there is no drag session concept; you must coordinate through app state and a top-level overlay. [V26: no DnD code in the repo outside `xilem_web`] | Build it. |
| **Drag and drop from/to other apps** | **Missing.** `masonry_winit` does not handle winit's file-drop events at all (the only `drag_and_drop` hit is a Windows-specific window attribute). [V26] | Not reachable without patching `masonry_winit`. On winit 0.30, Wayland drag-and-drop was not implemented; the winit issue "Support drag and drop on wayland" (#1881) was closed as completed on 2026-08-03 via PR #4571, so it arrives with 0.31. winit 0.31 reworks DnD into `DragEntered`/`DragPosition`/`DragDropped`/`DragLeft` with a data-transfer id, and has outgoing-drag events (`OutgoingDragDropped`, `OutgoingDragCanceled`). [V26] https://github.com/rust-windowing/winit/issues/1881 , https://docs.rs/winit/0.31.0-beta.4/winit/event/enum.WindowEvent.html |
| **Keyboard shortcuts / accelerators** | **No accelerator system.** Key events go to the focused widget; if nothing is focused they go to the "focus fallback" widget, which Xilem sets to the window's root widget. [V26] `masonry_concepts.md` "Focus fallback" | Wrap the window content in a custom root widget that implements `on_text_event`, matches `KeyboardEvent` (key + modifiers) against your command table, and submits an action. Text widgets will consume keys first when focused. Note Ctrl+V is intercepted by the driver before widgets see it. |
| **IME and text input** | **Supported.** winit `Ime` events are forwarded as `TextEvent::Ime`; `TextArea` drives Parley's compose (`set_compose`/`clear_compose`); widgets opt in with `accepts_text_input` and position the candidate window with `set_ime_area`. [V26] | Some rough edges are open (#1692 on `Ime::Disabled`, draft #1700 to adopt ui-events text input events). winit 0.31 adds `Ime::DeleteSurrounding` and a new IME request API. Test with fcitx5 and ibus on both Wayland and X11. |
| **Custom cursors** | Per-widget cursors are limited to named system cursors (`cursor_icon::CursorIcon`). `WindowOptions::with_cursor` accepts a winit `Cursor` (which can be a custom image) but only per window at creation. [V26] | For tool cursors (pen, connector, rotate): draw a software cursor in the canvas and hide the system cursor, or patch `masonry_winit` to accept custom cursors. winit itself supports custom cursor images on X11 and Wayland. [OLD] |
| **HiDPI / fractional scaling** | Supported. Widgets work in logical pixels since 2026-05; `scale_factor()` on contexts; `WindowEvent::Rescale`; pixel snapping is being reworked (drafts #1803, #1876). [V26] | winit 0.30 supports Wayland fractional scaling [OLD]. X11 scale detection relies on Xft.dpi / RandR heuristics [OLD]. |
| **Accessibility on Linux** | Supported in principle. `accesskit_winit` is built with the `accesskit_unix` (AT-SPI over D-Bus) and `tokio` features; every widget has `accessibility_role` and `accessibility`; text widgets expose AccessKit text properties (parley#563). [V26] | Levien, 2026-11-21: AccessKit is "basically solved" for most toolkits, but "rich text editing accessibility" is unfinished. A custom canvas is opaque unless you add nodes yourself. A macOS perf issue with accessibility enabled is open (#1863). Quality with Orca on Linux was not tested. [UNK] |
| **Printing** | **Nothing in the stack.** | Render to PDF (section 5.6) and hand it to the system: the XDG Print portal via `ashpd` 0.14.3 (2026-11-21) [OLD for the Print portal API details], or spawn `lp`/`lpr`, or the `printers` crate 2.3.0 (2026-02). |
| **Window state persistence** | Nothing built in. `WindowOptions` has `with_initial_inner_size`, `with_initial_position`, min/max size. [V26] | Persist size/maximized yourself. Wayland does not let clients read or set window position [OLD]. |
| **Theming / dark mode** | One built-in default theme (`masonry/src/theme.rs`). No light/dark pair and no system colour-scheme detection ("there is not light/dark themes or an way to auto detect the system color scheme yet", contributor reply 2026-04-22; maintainer: "we have the beginnings of a style system in place"). Default properties can be replaced at init and swapped at runtime (#1821/#1822); base colour option (#1776). A `WindowTheme` enum exists but is unused. [V26] https://github.com/linebender/xilem/issues/1765 , #1768 | Define your own property sets for light and dark; read the system preference from the XDG Settings portal (`org.freedesktop.appearance color-scheme`) via `ashpd`. winit 0.30 documents `ThemeChanged` as unsupported on X11 and Wayland. [V26] https://docs.rs/winit/0.30.13/winit/event/enum.WindowEvent.html |
| Global default font | Not settable app-wide (issue #1768). | Set per widget, or patch defaults. |
| Autofocus / programmatic focus from views | Missing in Xilem views (PR #1867 open, 2026-11-26). `request_focus` exists in Masonry. | Custom widget or wait for the PR. |

**Winit on Linux** [OLD unless noted]: winit 0.30 supports both X11 and Wayland in one binary, choosing Wayland when available; on Wayland, GNOME needs client-side decorations (winit draws them through `sctk-adwaita`). Build requirements stated in the Xilem README today: `pkg-config`, `clang`, and dev packages for wayland, libxkbcommon(-x11), libxcb, vulkan-loader. [V26]

---

## 5. Vello rendering

### 5.1 Which renderer [V26]

Source: https://github.com/linebender/vello/blob/main/README.md , `vello_cpu/README.md`, `vello_gpu/README.md`, `research/vello_research/README.md`.

| Renderer | Hardware | Maturity (project's own words) | Known limitations (project's own words) |
|---|---|---|---|
| `vello_cpu` 0.4.0 | None. SIMD (fearless_simd; NEON, SSE4.2/AVX2/AVX-512, WASM SIMD) and optional multithreading. | "the most mature choice when predictable CPU rendering, software rendering, or support for devices without a suitable GPU is required" | Complex filter graphs unsupported "and will panic"; in multi-threaded mode even simple filters unsupported; glyph caching experimental; `Resources` lifecycle API "suboptimal"; more perf work pending on x86 and multithreading. Canvas dimensions are `u16`. |
| `vello_gpu` 0.4.0 | wgpu (Vulkan/Metal/DX12/GL) **without compute shaders**, or native WebGL2. CPU does path processing and strip scheduling; GPU rasterises strips and composites. | "solid ... broad, reliable feature support"; "slightly less mature than ... Vello CPU"; "intended to become the primary renderer for production GPU use cases" | Will panic on: mask layers, complex filter graphs, some blend modes for non-isolated blending. Glyph caching experimental. wgpu backend "not yet fully optimized". "Some failures panic instead of being reported". Slower than compute Vello on vector-heavy dynamic scenes. |
| `vello` 0.12.0 (compute) | **Requires compute shaders.** | "experimental implementation"; README warning: "alpha state" | Still listed as open: blur and filter effects (vello#476), conflation artifacts (#49), GPU memory allocation strategy (#366), glyph caching (#204). |

### 5.2 Features relevant to a diagram editor

Verified from `vello_cpu` `RenderContext` method list and changelogs [V26]:

- Fills (non-zero / even-odd), strokes with Kurbo `Stroke` (width, joins miter/round/bevel, caps butt/square/round, miter limit, dash pattern and offset).
- Paints: solid, linear/radial/sweep gradients (sweep is a cargo feature `gradient_sweep` in `vello_gpu`), images with extend modes and nearest/bilinear/bicubic sampling, paint transform, tint.
- Clipping: `push_clip_path`, `push_clip_rect` (non-isolated), `push_clip_layer`.
- Layers: `push_layer`, `push_opacity_layer`, `push_blend_layer(BlendMode)` (Peniko mix and compose modes), `push_mask_layer` (not in `vello_gpu` yet).
- Blur and shadows: `fill_blurred_rounded_rect` and `fill_blurred_rounded_rect_in` (cheap analytic box shadows, including inset); filter layers with `FilterPrimitive::{Flood, GaussianBlur (anisotropic since 0.4.0), DropShadow, DropShadowOnly}`; "linear filter chains" unreleased on `main`. Arbitrary-shape drop shadows therefore work through filter layers on `vello_cpu` single-threaded and `vello_gpu`; not in compute `vello`.
- Text: `glyph_run(font)` builder with fill/stroke glyphs, hinting, variable-font coords, synthetic embolden, colour emoji and bitmap glyphs, through `glifo`.
- Transforms: full affine.

Compute `vello` (`vello::Scene`): fill, stroke, `push_layer(blend, alpha, transform, clip)`, `draw_image`, `draw_glyphs`, `draw_blurred_rounded_rect(_in)`; gradients incl. sweep; no general blur/filters. [V26 for the open-issue list; API shape OLD]

What Masonry actually exposes is the `imaging::Painter` subset (2.3), lowered to whichever backend feature you compiled. Feature coverage differs per backend. [V26]

### 5.3 GPU requirements on Linux and fallbacks

- Xilem `main` default feature `imaging_vello` selects compute Vello, so it needs a wgpu adapter with compute shaders; in practice Vulkan. `masonry_winit` picks backends via `wgpu::Backends::from_env()` (`WGPU_BACKEND`) with defaults. [V26] `masonry_winit/src/vello_util.rs`
- Feature `imaging_vello_hybrid` selects the sparse-strips GPU renderer, which works without compute shaders (GLES3/WebGL2-class GPUs). Exposed as a Xilem cargo feature since 2026-09-14 (#1847). [V26] Note the imaging backend is still named `imaging_vello_hybrid`; whether it already targets `vello_gpu` 0.4 or the old `vello_hybrid` 0.2 was not checked. [UNK]
- Feature `imaging_skia` (Skia with its GPU backend) is a third option; heavy C++ dependency. [V26]
- **There is no CPU-only windowed path in Masonry `main` today.** The Q1 2026 blog said Masonry "can now run where a GPU is unavailable, via Vello CPU", but `vello_cpu` was removed from `masonry_imaging` on 2026-11-28 (#1882); `masonry_testing` still uses `imaging_vello_cpu` for headless screenshots. [V26] On a machine with no usable GPU you depend on a software Vulkan/GL driver (Mesa lavapipe/llvmpipe) [OLD], or you write your own presentation path (render with `vello_cpu` into a buffer and present with `softbuffer` 0.4.8).
- In crates.io 0.4.0, compute Vello 0.6 is the only renderer. [V26]

### 5.4 Headless PNG export (command-line tool, no display)

Recommended: **`vello_cpu`**, with no wgpu, no winit and no display server.

```rust
use vello_cpu::{RenderContext, Resources, Pixmap};
let mut ctx = RenderContext::new(width_u16, height_u16);
let mut resources = Resources::new();
ctx.set_paint(color); ctx.fill_path(&bez_path); // set_stroke/stroke_path, glyph_run, push_layer, ...
ctx.flush();
let mut pixmap = Pixmap::new(width_u16, height_u16);
ctx.render(&mut pixmap, &mut resources);
let png_bytes = pixmap.into_png()?;   // `png` feature, on by default
```

[V26] `vello_cpu/README.md`, `vello_common/src/pixmap.rs` (`Pixmap::into_png`). Caveats: dimensions are `u16` (max 65,535 px per side); for larger exports render tiles using `RasterizerSettings::offset` (signed since 0.4.0) and stitch. Use the `f32_pipeline` feature with `RenderMode::OptimizeQuality` for export quality. Avoid multi-threaded mode if you use filters.

If your drawing code targets `imaging::Painter` (so the app and the exporter share one paint routine): record into `imaging::record::Scene`, then `imaging_vello_cpu::VelloCpuRenderer::new(w, h).render_scene(&scene, w, h)`. Example: https://github.com/forest-rs/imaging/blob/main/imaging_examples/examples/render_png_vello_cpu.rs [V26]. `imaging_tiny_skia` (published today) is a second CPU backend.

GPU headless also exists (`research/examples/headless` for compute Vello; `vello_gpu/examples/render_to_file.rs`) but needs a GPU or software Vulkan, so it is the wrong default for a CLI. [V26]

Strong recommendation: **write the document renderer once against an abstraction you own** (or `imaging::Painter` + `record::Scene`), so screen, PNG, SVG and PDF all come from the same traversal.

### 5.5 SVG output

- **No Vello/Kurbo/imaging SVG exporter exists.** `vello_svg` 0.11.0 (2026-09-10) is import/render only and still targets compute `vello` 0.10; `svg_imaging` and `anyrender_svg` are also import. [V26]
- Kurbo helps directly: `BezPath::to_svg()` produces path data, `Affine::as_coeffs()` gives the `matrix(...)` values. [V26] `kurbo/src/svg.rs`
- Generation: write SVG yourself (it is a small serializer for a diagram model) using `xmlwriter` 0.1.0 [OLD] or `quick-xml` 0.42.0 (2026-08) [V26], or the `svg` crate 0.18.0 (last release 2024-09; stable but quiet) [V26]. None accept Kurbo/Peniko types; you map them. An `imaging::PaintSink` that emits SVG is a natural place to put this.
- Text in SVG: either emit `<text>` (viewer-dependent layout) or convert glyph outlines to paths via Skrifa for fidelity.
- For round-trip tests, parse the output with `usvg` 0.50.0 and rasterise with `resvg` 0.50.0 (both 2026-11-11, Linebender-stewarded). [V26]

### 5.6 PDF output

- **No Vello-based PDF backend.** [V26: none in the Vello or imaging workspaces]
- **`krilla` 0.8.2** (2026-06-04; repo pushed 2026-11-29; by Laurenz Stampfl, who also writes `vello_cpu`; used by Typst) is the recommended crate. Fills, strokes, linear/radial/sweep gradients, patterns, clip paths, alpha and luminosity masks, blend modes, layer isolation, images, a positioned-glyph text API with font subsetting, outlines, links, tagged PDF, PDF/A and PDF/UA. MSRV 1.92. [V26] https://github.com/LaurenzV/krilla
  - It does **not** take Kurbo/Peniko types: its dependencies are `tiny-skia-path`, `skrifa`, `pdf-writer`; it has its own path builder and paint types. Conversion from `kurbo::PathEl` is a mechanical element-by-element mapping. [V26 from the dependency list; exact type names OLD]
  - Feed it Parley's positioned glyph runs to get selectable, searchable text.
- Alternatives: `pdf-writer` 0.15.0 (2026-05, low level); `printpdf` 0.13.0 (2026-11-25); `svg2pdf` 0.13.0 (last release 2025-03; SVG to PDF, so you could reuse your SVG exporter, with text fidelity caveats); `imaging_skia` to Skia's own PDF/SVG canvases (untested idea, heavy). [V26 for versions]

---

## 6. Kurbo geometry (0.13.1) [V26 unless noted]

Source: `kurbo/src/` module list and CHANGELOG at `6bc7521b`.

| Need | Kurbo support |
|---|---|
| Path construction | `BezPath` (`move_to`, `line_to`, `quad_to`, `curve_to`, `close_path`, `extend`, `from_vec`, `into_elements`), `PathEl`, `PathSeg`; primitives `Line`, `Rect`, `RoundedRect` (per-corner `RoundedRectRadii`), `Circle`, `CircleSegment`, `Ellipse`, `Arc`, `Triangle`, `QuadBez`, `CubicBez`, `QuadSpline`; all via the `Shape` trait (`path_elements(tolerance)`, `to_path`). SVG path data parse/print; `SvgArc`. |
| Stroke expansion | `stroke(path, &Stroke, &StrokeOpts, tolerance) -> BezPath`, `stroke_with` + reusable `StrokeCtx` (0.12). Joins, caps, miter limit. "Much faster" in 0.12; unreleased `main` is a further 2.8x on the tiger. |
| Dashing | `dash(iter, offset, pattern)` iterator and dash fields on `Stroke`; `StrokeOpts::stable_dash_order` (0.13.1); odd-length pattern fix (0.13.1). |
| Offsetting | `offset::offset_cubic` (new algorithm unreleased), `offset_cubic_pair` (unreleased), `expand_path` / `expand_path_signed` anisotropic path expansion (0.13.1). There is no single "offset this whole closed path robustly with self-intersection cleanup" call; combine stroking with a boolean-ops crate. |
| Flattening | `flatten(path, tolerance, callback)`, `BezPath::flatten`. |
| Hit testing | `Shape::contains(Point)`, `Shape::winding(Point)` (robustness improved in 0.13.1), fast paths for `Rect`/`RoundedRect`. For stroke hit testing use `nearest` distance against half-width, or test `contains` on the expanded stroke. |
| Nearest point | `ParamCurveNearest::nearest(point, accuracy)` on segments; `PathSeg::min_dist(other, accuracy)` (segment-to-segment minimum distance). No whole-`BezPath` nearest: iterate `segments()`. |
| Intersection | `PathSeg::intersect_line(Line) -> ArrayVec<LineIntersection, 3>` only. **No general curve-curve or path-path intersection API.** For connector-to-shape-outline clipping, line intersection plus subdivision covers most needs; otherwise use `linesweeper` or `flo_curves`. |
| Arc length | `ParamCurveArclen::{arclen, inv_arclen}`; `Shape::perimeter`. |
| Bounding boxes | `Shape::bounding_box()` (tight), `BezPath::control_box()` (loose, fast), `ParamCurveExtrema`. |
| Area, moments | `Shape::area`, `ParamCurveArea`, `Moments`. |
| Transforms | `Affine` (translate/scale/rotate/skew/reflect, `pre_*`/`then_*`, inverse, determinant, norms), `TranslateScale`; `Affine * BezPath`. Many methods are `const` since 0.13. |
| Curve fitting / simplification | `fit_to_bezpath`, `fit_to_bezpath_opt`, `simplify::simplify_bezpath`, `cubics_to_quadratic_splines`. Useful for freehand tools. |
| Subdivision | `ParamCurve::{eval, subsegment, subdivide}`, `ParamCurveDeriv`, `ParamCurveCurvature`. Gives tangents for arrowheads and labels along connectors. |
| Rounded rects | `RoundedRect`, per-corner radii. |
| Serialisation | `serde`, `schemars` features. `euclid` interop. |

**Boolean path operations: not in Kurbo.** [V26] Options:

- **`linesweeper` 0.5.0** (2026-10-05, MIT/Apache, by Joe Neeman, a Kurbo contributor). Works directly on `kurbo::BezPath` (depends on `kurbo ^0.13.0`), keeps curves as curves, `binary_op(&a, &b, FillRule, BinaryOp::{Union, Intersection, Difference, Xor})`, n-ary via `Topology`. Self-described "early beta". The repo has **moved from GitHub to Radicle** (the GitHub README says so), which affects issue reporting. Runebender uses it. Best fit for this stack. [V26] https://github.com/jneem/linesweeper
- **`i_overlay` 9.2.1** (2026-11-27, very actively released, 6M recent downloads). Robust and fast, but polygon-only: flatten Kurbo curves first and you lose curve fidelity. Good for hit regions and for outline offsetting/buffering. [V26]
- `flo_curves` 0.8.1 (2026-08-25): Bezier-preserving path arithmetic with its own types. [V26 version; capability OLD]
- `lyon` 1.0.19 (2026-03): tessellation, not booleans. `geo-booleanop` 0.3.2 (2020): abandoned. [V26]

---

## 7. Parley text (0.13.0)

Sources: `parley/README.md`, `CHANGELOG.md`, `parley/src/editing/` at `2f36b1d8`. [V26 unless noted]

- **Rich text (per-range attributes)**: yes, for layout. Three builders: `RangedBuilder` (`push_default(StyleProperty)`, `push(StyleProperty, range)`), `TreeBuilder` (nested spans, CSS-like whitespace collapsing), `StyleRunBuilder` (shared style table plus non-overlapping runs). Properties include font family stack, size, weight, style, width, variations, features, brush, underline and strikethrough (with offset, size, brush), line height, letter and word spacing, locale, word-break / overflow-wrap, `text-indent` (#551), vertical-align (0.12), collapsed-space (0.13). Brush is a generic type parameter, so you choose your own paint representation.
- **Inline boxes**: yes (inline objects such as icons or embedded shapes), represented by U+FFFC since 0.13 (breaking change).
- **Layout and line breaking**: `Layout::break_all_lines(max_width)`, incremental `BreakerState`, re-break and re-align without reshaping. Segmentation via ICU4X (parley#436); external dictionaries for Thai/CJK segmentation (0.13). Whitespace hanging per CSS Text 4 (0.12). Soft wrap inside graphemes merged today (#992).
- **Alignment**: `Start`, `End`, `Left`, `Center`, `Right`, `Justify`. **Breaking in 0.13**: `Layout::align` removed; call `Layout::set_alignment` before line breaking.
- **Bidirectional text**: yes (bidi resolution, visual reordering, `BaseDirection`, `Layout::primary_caret` added in 0.13 for mixed-direction carets).
- **Shaping**: HarfRust (pure-Rust HarfBuzz port, 0.16.2); Swash was dropped for shaping in 2025. Fonts read via Skrifa/read-fonts.
- **Vertical text**: not found in the changelog or style list. [UNK, probably unsupported]
- **Editing**: `PlainEditor<T>` and `PlainEditorDriver` with the full set of caret movement, word/line selection, shift-click extension, delete/backdelete (by grapheme and word), IME composition (`set_compose`, `set_compose_byte_range`, `clear_compose`, `finish_compose`, `ime_cursor_area`), selection and cursor geometry, AccessKit integration, generation counter. **But its own doc comment says: "Basic plain text editor with a single style applied to the entire text."** There is no rich-text editor in Parley. A third-party fork exists purely to add ranged styles to the editor (`refract-parley` on crates.io), which confirms the gap. The lower-level `Cursor` and `Selection` types work on any `Layout`, so a rich-text editor (attributed string + style spans + undo) can be built on them; plan to write it. An `attributed_text` crate (0.1.0) sits in the Parley workspace but is not published on crates.io.
- **Undo for text**: none in Parley.
- **Font discovery and fallback (Fontique)**: Linux backend is Fontconfig (`fontique/src/backend/fontconfig.rs`); system font enumeration, generic families, script/locale-aware fallback, registering in-memory fonts and (since #540) loading from provided paths. A Fontconfig-specific default-font fix landed in Xilem on 2026-07-03 (#1831), so test on several distros.
- **Rendering**: Parley outputs positioned glyph runs; you draw them with `vello_cpu`/`vello_gpu` `glyph_run` (via `glifo`), `vello::Scene::draw_glyphs`, `imaging::Painter::glyphs`, or Masonry's `render_text`. Examples in the Parley repo: `examples/vello_cpu_render`, `tiny_skia_render`, `swash_render`, `editor`.
- **Text on a path: not supported anywhere in the stack.** No hits in the Parley tree; nothing in Vello/Kurbo. To do it yourself: lay out one line with Parley, then place each glyph (or cluster) with `glyph_transform` using Kurbo `ParamCurveArclen::inv_arclen` for position and `ParamCurveDeriv` for the tangent. Feasible, because the renderers accept per-run transforms and Skrifa gives outlines, but it is your code.
- `parley_engine` (new, 0.12+): if you need your own line breaker (for example text wrapped inside non-rectangular shapes), this exposes analysis and shaping without Parley's CSS-style line model.

---

## 8. Other ecosystem crates

Versions and dates from the crates.io API on 2026-11-30 [V26]; capability descriptions are [OLD] unless a README was read today.

**Graph layout**

| Crate | Version (date) | Notes |
|---|---|---|
| `rust-sugiyama` | 0.4.0 (2025-09-21), MIT | Layered (Sugiyama) layout on petgraph; returns node coordinates only (no edge routing). Small but the most established pure-Rust option. |
| `dagre` | 0.1.2 (2026-10-30), Apache-2.0 | New (first release 2026-04) Rust port of dagre. Low downloads; evaluate. |
| `dagre-rs` 0.1.0 (2025-10), `dagre_rust` 0.0.5 (2023) | | Older ports, effectively dormant. |
| `layout-rs` | 0.1.3 (2025-04-24), MIT | Graphviz-dot-like layout and rendering in pure Rust; quiet. |
| `mermaid-rs-renderer` | 0.3.1 (2026-07-06), MIT | Contains its own layered layout for 23 diagram types; 238k recent downloads. Worth reading for algorithms. |
| `graphviz-rust` | 0.9.10 (2026-11-14) | Builds DOT and shells out to the `dot` binary. Calling Graphviz with `-Tjson`/`-Tplain` remains the most capable hierarchical layout with edge routing, at the cost of an external dependency. |
| `fdg-sim` | 0.9.1 (2022-12) | Force-directed; unmaintained. `forceatlas2` 0.8.0 is AGPL-3.0. A basic force-directed layout is simple enough to write in-house. |
| `petgraph` | 0.8.3 (2025-09-30) | Graph data structure of choice. |
| `understory_node_graph` | git only | Headless node-graph document/projection/hit-testing with replaceable edge routing; forest-rs. Inspiration more than dependency. |

No Rust port of ELK was found. [UNK beyond one search]

**SVG**: `usvg` / `resvg` 0.50.0 (2026-11-11), under Linebender stewardship since late 2024; `roxmltree` 0.21.2 (2026-10). Masonry's `Svg` widget uses usvg 0.47.

**RTF**: `rtf-parser` 0.5.0 (2026-11-09, MIT; parser only); `rtf-parser-tt` 0.7.0 (2026-11-25; fork with code pages and document structure); `rtf-grimoire` 0.2.1 (2023, tokenizer). **No maintained RTF writer was found**; plan to write a small emitter. [V26 versions; UNK whether a writer exists under another name]

**Colour management**: `moxcms` 0.9.2 (2026-11-07; pure Rust ICC, BSD-3/Apache, 78M recent downloads because the `image` ecosystem depends on it) is the default choice; `lcms2` 6.3.0 (2026-11-18; bindings to Little CMS, C dependency); `qcms` 0.3.0 (2024-01, quiet). Linebender `color` does colour-space maths (sRGB, Display P3, Oklab/Oklch, etc.) with no ICC support. Vello renders in sRGB; there is no colour-managed output path. [V26 versions]

**Images**: `image` 0.25.10 (2026-03-10); `zune-jpeg`, `png` 0.18, `image-webp`; `jxl-oxide` 0.12.6; `tiff` 0.11.3. `tiny-skia` 0.12.0 (2026-02) as an independent CPU rasteriser.

**Undo/redo**: `undo` 0.52.0 (2025-03-08; command-pattern `Record`/`History` tree; quiet but complete). Many editors implement undo as snapshots over persistent data structures (`im`, `rpds`) instead. CRDT documents with built-in undo, if collaboration is ever a goal: `loro` 1.19.1 (2026-11-24), `yrs` 0.28.2 (2026-11-19).

**Desktop glue**: `rfd` 0.18.0, `arboard` 3.7.0, `wl-clipboard-rs` 0.9.5, `smithay-clipboard` 0.7.3, `muda` 0.22.0, `ashpd` 0.14.3 (XDG portals: file chooser, print, settings/colour scheme, open-URI), `softbuffer` 0.4.8, `notify` (file watching).

**Other toolkits/abstractions around the same renderer**: `anyrender` 0.15.1 / `anyrender_vello` 0.16.1 (2026-11-24; Blitz's canvas-like abstraction; https://github.com/DioxusLabs/blitz , 4.5k stars); `taffy` 0.16.1 (2026-11-30; flexbox/grid layout); `cosmic-text` 0.19.0 (alternative text stack).

**Real apps on this stack (for inspiration)**

- **Runebender** (Xilem + Masonry + Kurbo + Parley + linesweeper + rfd + muda-on-macOS), https://github.com/fontgarden/runebender . First alpha `0.1.0-alpha.1` is a macOS build; "Linux source builds ... are experimental". **It depends on a personal fork of Xilem pinned to a git rev** (`eliheuer/xilem`, "Based on upstream Xilem 271a27a") to carry a wgpu/Metal workaround, uses `copypasta` directly, and pins `accesskit_consumer`. This is the realistic shape of a large Xilem app today. [V26]
- **Graphite** (2D vector/raster editor; 28k stars; pushed 2026-11-30), https://github.com/GraphiteEditor/Graphite . Uses Vello and Kurbo for rendering/geometry with its own UI [OLD for details]. A Graphite developer asked winit for Wayland DnD in August 2025, which suggests a winit-based desktop shell. [V26 for that comment]
- **Drafft.ink** (infinite-canvas whiteboard, AGPL-3.0, 592 stars, pushed 2026-11-26), https://github.com/PatWie/drafft-ink . Listed by the Q1 2026 Linebender post as a Parley user; "built with Rust & WebGPU". UI toolkit not determined. [V26 / UNK]
- Xilem-based small apps named in the Q1 2026 post: Boomaga-IPP (virtual printer), Scrolled Quran; plus `xilem-chess` (README screenshot) and Placehero (in-repo Mastodon client, "very early stages").
- Vello/Parley adopters named in 2026: Bevy (switched text to Parley/Fontique), CuTTY (Alacritty fork on Vello + Parley), Gosub browser engine, Takumi, Blitz/Dioxus Native. [V26] https://linebender.org/blog/tmil-25/
- No shipping diagram or design tool built on Xilem/Masonry was found. [UNK beyond the searches made]

---

## 9. Risks and what is coming

### 9.1 Biggest risks, in order

1. **Release vacuum and git pinning.** crates.io 0.4.0 is 13 months old and locks you to vello 0.6, parley 0.6, accesskit 0.21 with the old layout/paint API. `main` cannot currently be published because it depends on `imaging` by git rev ("TODO: Switch back to released versions once imaging publishes its wgpu 30 support"). A serious app must pin a `main` commit (or a fork, as Runebender does) and budget for regular rebases. [V26]
2. **API churn on `main` is high and ongoing.** In 2026 alone: new layout protocol (`measure`/`layout`, `LenReq`, `Length`), paint moved to `imaging`, properties made cascading, layers renamed to subwindows, logical-pixel coordinates, `with_auto_id` renamed `prepare`, timers added, pixel snapping being reworked for the third time, `masonry_imaging` added in April and proposed for removal in November. No changelog. [V26]
3. **Missing desktop fundamentals**: menus and context menus, modal dialogs, popups outside the window, clipboard beyond plain text (and no clipboard at all on pure Wayland), external drag and drop, accelerators, custom cursors, tabs/tree/table widgets, dark mode, rich-text editing. Each is buildable, but together they are a large fraction of a diagram editor's shell. [V26]
4. **Maintainer bandwidth.** Two core people took full-time jobs at Canva in early 2026; office hours paused; the monthly report stopped in April; Xilem had a five-month commit lull (June to October 2026). One maintainer is building a separate toolkit (`overstory`). Activity resumed in late November 2026, led by PoignardAzur. Renderer and text layers are well staffed; the widget/toolkit layer is thin. [V26]
5. **winit 0.31 migration** is pending and large (`dyn Window`, `dyn ActiveEventLoop`, no generic user event, new IME and DnD APIs), touching Xilem, `accesskit_winit` and `ui-events-winit`. It is also the unlock for clipboard data transfer, Wayland DnD and native popups, so several gaps above wait on it. [V26] #1874
6. **Renderer transition.** Default Masonry rendering is still compute Vello, which the Vello project now labels research. A move to `vello_gpu` as the default is the obvious direction but is not announced. `vello_gpu` and `vello_cpu` still panic on some features (mask layers on GPU, complex filters) and state that "some failures panic instead of being reported". No CPU-only windowed fallback in Masonry at the moment. [V26]
7. **`imaging` is v0.0.x and experimental**, yet it is now the paint API every widget is written against. [V26]
8. **MSRV moves fast**: Xilem `main` requires Rust 1.100 (current stable as of mid-November 2026); krilla, rfd, muda need 1.92. Distro-packaged toolchains will not build this; ship with rustup. [V26]
9. **Text**: Parley has breaking changes in most releases (alignment API in 0.13, inline boxes in 0.13, engine split in 0.12). Rich-text editing, text on a path and vertical text are yours to build. [V26]
10. **Accessibility of a custom canvas** is entirely your work; rich-text accessibility is acknowledged as unfinished upstream. [V26]

### 9.2 What the roadmap says

- There is **no current published roadmap document.** The last roadmap posts are from 2024 (https://linebender.org/blog/xilem-2024/ , https://linebender.org/blog/roadmap-may-2024/). The December 2025 and Q1 2026 reports contain no forward commitments for Xilem. [V26] Zulip was not checked. [UNK]
- Signals from open issues and PRs (2026-11): switch to winit 0.31 (#1874/#1875); anchored tooltips and menus using `understory_anchor` (#1879); tooltip events (#1889); layers and menus tracking issue (#1343: Menu, MenuItem, Tooltip, Dialog layer types; platform child windows as an option); `AppCtx` shared services (#1766); autofocus (#1867); pixel snapping rework (#1876); wgpu device handling refactor (#1886); ui-events text input adoption (#1700); embedded screen reader proof of concept (#1508). [V26]
- Vello: sparse strips (`vello_cpu`, `vello_gpu`) are the investment area; linear filter chains, hint cache configuration and memory controls are unreleased on `main`; glyph caching is being hardened. [V26]
- Levien's 2026-11-21 essay frames the direction as modular pieces (Parley, AccessKit, renderers, a future compositor layer via `subduction`) rather than promising a finished Xilem; it explicitly says Xilem's reactive layer and Masonry are independent, and suggests separating UI "design" from "execution". [V26] https://linebender.org/blog/next-100-guis/

### 9.3 Practical implications for planning

- Treat **Kurbo, Peniko, Color, Parley/Fontique, vello_cpu, AccessKit, krilla, usvg/resvg** as dependable foundations with normal 0.x churn.
- Treat **Masonry (git `main`)** as a capable but moving widget engine, and **Xilem** as a thin, pleasant reactive layer on top. Keep your own code layered so that the document model, geometry, hit testing, text editing, export (PNG/SVG/PDF) and command/undo system have **no dependency on Xilem or Masonry**. Then the toolkit-facing surface is one canvas widget, a shell of panels, and a set of adapters (clipboard, dialogs, menus, shortcuts) behind your own traits.
- Pin one Xilem commit, vendor or fork if needed, and schedule rebases around upstream milestones (the winit 0.31 switch is the next obvious one).
- Budget explicitly for building: menu system, context menus, modal dialogs, tabs, tree view, colour picker, shortcut dispatcher, clipboard layer with custom MIME types for X11 and Wayland, drag-and-drop, rich-text editor, SVG writer, PDF writer adapter.

---

## Appendix: could not determine

- Linebender Zulip discussions and any informal 2026/2027 roadmap there.
- Whether `imaging_vello_hybrid` already wraps `vello_gpu` 0.4 or the retired `vello_hybrid` 0.2.
- Pinch/rotate gesture delivery through `ui-events` `PointerEvent::Gesture` on Wayland and X11.
- Real-world quality of Masonry's AT-SPI output with Orca.
- Whether `muda` can attach a menu bar to a winit window on Linux today (believed not; GTK only).
- Whether `arboard` or `smithay-clipboard` now expose arbitrary MIME types.
- Vertical text support in Parley.
- Existence of a maintained Rust RTF writer or an ELK port.
- Which UI toolkit Drafft.ink and Graphite's desktop shell use today.
- Expected date of winit 0.31 final and of the next Xilem release.
