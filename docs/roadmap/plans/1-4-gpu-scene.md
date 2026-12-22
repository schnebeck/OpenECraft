# Plan 1.4: Retained GPU scene

Roadmap item [1.4](../phase-1-speed.md#1-4) (retained GPU scene with instanced symbols and a glyph atlas). Budgets:
[speed.md](../../architecture/speed.md#editing-speed), benchmarks: [architecture.md](../../architecture.md#benchmarks).
Cited code is `master` at `d7ec8a225` and the egui crates of
`Cargo.lock`, read and not run. **Assumption** marks what was not verified in code. Revised after the review of #614.

**Status.** PR 1 merged (#624). PR 2 (scene recorder) built: `crates/openecraft-canvas/src/scene2d.rs`. The hook
`object` of [1](#1-scene-per-page-chunks-per-object) is the existing `Draw::item` with `begin_symbol` / `end_symbol`
(already called before each item of `draw_sheet`); new is `Draw::detail(Option<f32>)`, called by `ref_drawing.rs`
per item and forwarded by `Clip`, `Scaled` (scaled) and `PlotDraw` with `item` and the symbol hooks. Circles are
expanded by the twin as egui tessellates them without its prepared discs (the coverage of the fragment shader's
distance); texts and pictures are drawn by the painter in both pictures until PR 3.

## Goal and done-when

A page is drawn by the graphics card from data that stays on it between frames. Panning and zooming send a few
numbers, an edit sends the changed objects; the pictures stay those of the `Draw` trait.

1. **Pan and drag at 60 fps.** In the frame benchmark, a pan frame and a drag frame of the 5,000-page benchmark
   project, and a pan frame of a page with 100,000 entities (speed.md), take under 16 ms at the 95th percentile.
2. **Nothing sent while panning.** A pan or zoom frame uploads no geometry, only the view and texts that come into
   view for the first time ([5](#5-glyph-atlas)), counted by the benchmark.
3. **Same pictures.** The picture tests draw every page of the demo and the example projects with the painter and
   with the scene and find no difference beyond the tolerance of [step 11](#11-picture-tests).
4. **Fallback.** Without OpenGL 3 / WebGL 2, after a GL error or with the setting off, the page is drawn by the
   painter as today, in a test.

## Current state (`master`)

- **Drawing interface** `crates/openecraft-model/src/draw.rs`: `Draw` (`line`, `poly`, `circle`, `text`,
  `styled_text`, `rect`, `image`, `image_quad`, `view`, `layer`, `begin_symbol` / `end_symbol`, `field`, `link`).
  Wrappers pass calls on to another `Draw`: `Clip` and `Scaled` (installation plans), `PlotDraw` (plot styles).
  Implemented by the canvas (`EguiDraw`), SVG (`openecraft-core/src/svg.rs`), PDF (`openecraft-pdf/src/pdf.rs`), DXF
  (`openecraft-core/src/dxf.rs`), plot styles (`plotstyle.rs`) and the panes (`openecraft-panes/src/app/drawing_ui.rs`).
- **Page drawing** `crates/openecraft-core/src/render.rs`: `draw_page_with_core_labels` draws, in this order,
  reference drawings, frame and stamp, the page kind's content (cover, report table, mounting, drilling, model view,
  installation plan, document; its reference drawings go through the wrappers `Clip` and `Scaled` of
  `render/installation_plan.rs`), images, shapes, dimensions, structure boxes, wires, junction dots, junctions, wire
  labels, symbols (`draw_page_symbol`: `begin_symbol`, `draw_prims_resolved`, annotations, `end_symbol`), cable and
  connection definitions, free texts, revision marks, review, macro boxes. Each symbol's prims are transformed per
  instance (`tf = s.pos + q.transform(s.rot, s.mirror)`, `rot: u8` in quarter turns), nothing is kept between calls.
- **Canvas** `crates/openecraft-canvas/src/editor.rs`: `Editor::ui` paints the canvas and the paper, the grid
  (`draw_grid`, one mesh), then the whole page through `EguiDraw` every frame, then previews, hover, snap markers,
  grips and handles with the painter. `EguiDraw` turns each call into egui shapes in screen points: strokes of
  `(width * zoom).max(1.0)`, dashes of `1.5` and `1.0` times `zoom.max(0.5)` per segment, polylines split where they
  turn back (`stroke_runs`), non-convex fills by ear clipping (`fill_mesh`, stopped by a guard), texts as galleys of
  `size * zoom * 1.25` points (none under 3), bold as a second copy, italic and width factor through `skewed`, images
  as textures. egui then tessellates and uploads all of it each frame, rounding axis-aligned line segments to pixel
  centres and galley origins to whole pixels (`TessellationOptions::round_line_segments_to_pixels`,
  `round_text_to_pixels`, both on by default). The only caches are the page index
  (`page_index`, hit tests), snap lines and the route preview.
- **Drag** (`Drag::Move`): `routing::Moving::step` changes the project at every grid step, so the session's history
  and analysis run on those frames ([1.2](../phase-1-speed.md#1-2), [1.3](../phase-1-speed.md#1-3)).
- **Changes:** `History::changes_since(rev)` gives a `ChangeSet` of `Input::Page(id)`, `Area(field)`, `All`
  (`crates/openecraft-model/src/changes.rs`): pages, not objects. Typed operations of
  [2.3](../phase-2-object-model.md#2-3) name objects, but nothing hands them to the canvas.
- **GL precedent:** the 3D view draws through an `egui_glow::CallbackFn` (`panel_ui/gpu3d.rs`): OpenGL 3 or WebGL 2
  checked with `ShaderVersion`, a renderer created in the callback, `failed()` switching back to the processor, the
  setting "Draw with the graphics card" (`shell.gpu_3d`, `openecraft/src/app/settings_ui.rs`) and
  `frame.gl().is_some()`. The setting is on by default (`ShellState::default`, `openecraft-panes/src/app.rs`), its
  row is "3D view" with a 3D-only tooltip, and its warning reads only `panel_ui.gpu_failed()`; the website has no
  settings and sets `studio.panel.gpu_3d = gl` itself (`website/src/views.rs`). egui, eframe, egui_glow 0.37, glow
  0.17; eframe built with `glow` only, also on the web. `egui_glow::ShaderVersion` has only `Gl120`, `Gl140`, `Es100`
  and `Es300`: desktop GL 3.x gets `#version 140`, which has no `layout(location)`, and GL below 3.3 may lack
  instanced arrays.
- **Around the page:** after `draw_page_with_core_labels`, `Editor::ui` draws the live simulation
  (`simulation::live::draw` with `live_phase`, which changes every animation frame) and keeps the `link` areas of
  the frame as `page_links`, which clicks on cross-references read. The app calls
  `editor.ui(ui, session.prj.legacy_mut(), ...)` (`openecraft/src/app/dock_ui.rs`, `website/src/views.rs`); a drag
  step is found later by the whole-project comparison of `Session::refresh`.
- **Colours:** `Palette::ink` draws an `Ink::Color` under 64 in every channel in the line colour on the dark canvas,
  so black wires and reference drawings (layers default to black) stay visible.
- **Frame statistics:** `openecraft_panes::frame_stats::FrameStats` and the setting `shell.frame_stats` show the frame
  time and frames per second in the title bar.
- **Fonts:** egui 0.37 shapes and rasterises (skrifa, harfrust, vello_cpu) into one font atlas per `Context`, shared
  by all viewports; the CJK subsets of `openecraft-fonts` are fallback fonts of egui. An atlas that overflows logs,
  overwrites from a third down, and is cleared at the next pass once more than 80 % full (`texture_atlas.rs`,
  `text/fonts.rs`).
- **Benchmarks:** `crates/openecraft-analysis/benches/speed.rs` times "page to Draw" (a counting back end, target
  16 ms, limit 100 ms) and "switch page (cold)". No frame benchmark exists: nothing measures egui's tessellation,
  uploads or a frame of `Editor::ui`.
- **Render tests** (`crates/openecraft-analysis/tests/it/render.rs`, `render/*/tests.rs`) record `Draw` calls and
  assert on them; no test compares pictures. `resvg` / `tiny-skia`, `image` and `png` are in `Cargo.lock`.

## Target

### 1. Scene per page, chunks per object

`crates/openecraft-canvas/src/scene2d.rs` (no GL): a `SceneBuilder` that implements `Draw` and records a page into
**chunks**, one per object (symbol, wire, shape, text, ...) and one per run of drawing that belongs to no object
(frame, report tables, dots). A new hook marks the objects:

```rust
/// The following elements draw the object `id` (canvas scene); None: the page itself.
fn object(&mut self, _id: Option<u64>) {}
```

`render` calls it before each item of `draw_page_with_core_labels`; the other back ends ignore it. A chunk keeps its
recorded calls, their hash and, once tessellated, its vertices. The scene of a page is its chunks in drawing order.
Every wrapper (`Clip`, `Scaled`, `PlotDraw`) forwards this hook and those of [4](#4-instanced-symbols) and
[6](#6-fidelity-to-the-draw-outputs). `SceneBuilder` also collects the `link` areas of the recording; the editor keeps
them as `page_links` until the next recording.

Vertices are in **page millimetres**, never in screen points, so they hold at any pan and zoom. One vertex format
for strokes, fills, glyphs and circles (position, extrusion direction, width in mm, kind, texture coordinates, ink),
about 36 bytes. The ink is an index into a palette uniform, or for `Ink::Color` the RGB with a flag; the shader
applies `Palette::ink`'s rule (dark palette and every channel under 64: the line colour). Switching light and dark
changes no vertex.

### 2. What is rebuilt

| Change | Work |
| --- | --- |
| Pan, zoom | The view uniform (origin, zoom, points per pixel). Zoom also re-lays out texts when it rests ([5](#5-glyph-atlas)). |
| Live simulation phase | Nothing: the live layer stays a painter overlay after the scene, as today |
| Selection, highlight, live simulation started or stopped | `Opts` changed: the page is recorded again, only chunks with a new hash are tessellated and uploaded. |
| Edit on the page (`Input::Page(id)` of `History::changes_since`) or new analysis revision | As above. |
| `Area` (library, settings, layers, forms), `All`, language | The page's scene is rebuilt. |
| Another `pixels_per_point` | Nothing is rebuilt: scenes are kept per page and scale ([9](#9-memory-browsers-phones-and-tablets)) |
| Graphics of a page loaded ([3.3](../phase-3-project-file.md#3-3), `graphics_ready`) | As an edit. |

Recording a page is the "page to Draw" step of the speed benchmark; it is paid on frames that change something,
never on a pan. Diffing by chunk hash means the scene does not need object-level changes from 2.3: a page-level
change set and the hash find the changed objects. If the drag benchmark misses its budget, PR 7 records only the
moving objects during a drag.

### 3. GPU path

`scene2d/gpu.rs`: an `egui_glow::CallbackFn` as in `gpu3d.rs`, drawn right after the paper and before the overlays, so
egui keeps the order: canvas and paper, grid, page scene, then previews, hover, snaps, grips and handles with the
painter as today. One shader program for the vertex format above, written to the subset of `#version 140` and
`#version 300 es` that `ShaderVersion` gives (attribute locations bound by `bind_attrib_location` as in `gpu3d.rs`, no
`layout`, explicit float conversions, `highp`), one vertex buffer per page with a range per chunk. A changed chunk
that fits is rewritten in place, otherwise appended; the buffer is compacted when a quarter is unused. Contiguous
ranges are one draw call. No eframe change, no wgpu: desktop and the web (WebGL 2) take the same code.

### 4. Instanced symbols

A second hook lets the scene take the plain geometry of a symbol:

```rust
/// Draws the lines, paths and circles of `def` placed as `s` itself (canvas scene);
/// true: the caller leaves them out. Texts, fields, blocks and pictures are drawn as before.
fn symbol_shapes(&mut self, _def: &SymbolDef, _s: &SymbolInst, _ink: Ink) -> bool { false }
```

`draw_symbol_resolved` asks it before the prims. The scene tessellates once, in symbol coordinates, the definition's
**leading geometry**: the `Line`, `Poly`, `Path` and `Circle` prims before its first prim of another kind (`Text`,
`Field`, `PropertyBlock`, `Image`, `PartPicture`), so geometry that comes after a picture or text in the file is never
moved under it. From that prim on, the symbol is drawn per instance into its chunk as today; PR 5 reports which share
of the geometry this instances in the examples. The mesh is cached by symbol key and content hash, counted in the byte
budget of [9](#9-memory-browsers-phones-and-tablets), held by the page scenes that use it and dropped when none does;
the cache is cleared when the project is replaced (`Input::All`). The scene records an instance: position, quarter
turns, mirror, ink (their own colours kept where `own()` keeps them today, by a flag per vertex). A device box drawn
to its size (`s.size`) is not instanced. Symbol texts are not instanced: `draw_symbol_text` keeps them readable and
rotates them unlike the geometry.

Order: the instances of a page are drawn per definition (one instanced draw each) where the symbols begin in the page
order, followed by the symbols' own chunks. Where an instance overlaps (bounding boxes, found when the page is
recorded) an instance of another definition or any chunk drawn between the first and the last instance of its
definition (pictures and texts of other symbols), the page keeps the exact order instead: one instanced draw per run
of consecutive instances of one definition.

Instancing needs `vertexAttribDivisor`: core in GL 3.3 and WebGL 2, otherwise `ARB_instanced_arrays`. The renderer
checks for it when created; without it the instances are expanded on the processor into the page buffer (same
pictures, more memory), and the function is never called.

### 5. Glyph atlas

The scene **reuses egui's font atlas and text layout**: a text is laid out by `layout_no_wrap` at the size the
painter would use and tessellated by `Tessellator::tessellate_text` (as `skewed` does), and its quads are stored in
page millimetres with the atlas coordinates. Shaping, kerning, fallback fonts, CJK and the glyph bitmaps are egui's,
so texts look as today. Bold, italic, width factor, rotation and underline are applied to the quads as `styled_text`
and `skewed` do; texts under 3 points are dropped in the shader.

- Only texts of chunks within the view and a margin of one view are laid out; the others when they come near. Laid
  out quads far from the view are dropped above a byte cap. A large reference drawing therefore does not fill the
  atlas with texts nobody sees.
- Panning lays out no text twice. During a zoom the quads are scaled; 150 ms after the last zoom step, texts whose
  size in pixels changed are laid out again (changed chunks only).
- When egui rebuilds its atlas (cleared when full, new fonts), the laid-out texts are laid out again, at most once per
  resting period; the zoom benchmark counts rebuilds. **Assumption:** the rebuild is visible to the canvas
  (`Fonts::font_image_size` or a full `TexturesDelta` of `TextureId::default()`); checked in PR 3.
- Text quads are kept per `pixels_per_point`: two windows of different scale showing one page each keep theirs,
  laid out at their scale, instead of rebuilding each other's.
- The GL texture comes from `egui_glow::Painter::texture(TextureId::default())`.
- Rejected: an own SDF atlas from the font files. It scales without re-layout, but differs from the painter at small
  sizes, rasterises the bundled fonts a second time and needs its own CJK handling.

### 6. Fidelity to the `Draw` outputs

| `Draw` output | Painter today | Scene |
| --- | --- | --- |
| Line width | `(width * zoom).max(1.0)` points | Same rule in the vertex shader |
| Anti-aliasing | egui's feathering, 1 pixel | The same feather ring per stroke and fill edge |
| Joins | Miter, split where a line turns back (`stroke_runs`) | Miter normals stored per vertex, same split rule |
| Pixel snapping | Axis-aligned segments centred on pixels by the width rule of `Stroke::round_center_to_pixel`; galley origins rounded to pixels | Axis-aligned stroke vertices flagged and their centre line rounded in the vertex shader by the same rule; each text's anchor rounded to pixels |
| Dashes | `1.5` / `1.0` times `zoom.max(0.5)`, restarted per segment | Distance along the segment in the shader, same lengths |
| Fills | Convex polygon or ear clipping (`fill_mesh`) | `fill_mesh` itself on the page points, built once |
| Hatching | Lines through `Draw` | Lines |
| Circles | Tessellated by egui, radius at least 1 point | A quad with the circle's distance in the fragment shader |
| Images, symbol bitmaps | egui textures | The same textures, as quads in the page vertex buffer order |
| Reference drawings | Items under 0.5 pixel or outside the view left out (`view()`) | All items recorded; a third hook `detail(size_mm)` stores each item's size and the shader drops it under 0.5 pixel; texts as in [5](#5-glyph-atlas) |
| Layers, plot colours, transparency (1.22, 1.23) | Resolved to `Ink` before `Draw` | Unchanged |
| Dark canvas | Near-black `Ink::Color` in the line colour (`Palette::ink`) | Same rule in the shader ([1](#1-scene-per-page-chunks-per-object)) |

`SceneBuilder::view()` returns `None`, so nothing is left out by the view while recording.

### 7. Hit testing, selection and overlays

Hit tests and snaps stay on the processor (`page_index`, `spatial::PageIndex`, [1.5](../phase-1-speed.md#1-5)); the
scene does no picking. Selection, linked and highlighted wires reach the scene as `Opts`, so only the changed chunks
change ([2](#2-what-is-rebuilt)). The live simulation, hover, previews, ghosts, the rubber band, snap markers, grips and
handles stay painter overlays drawn after the scene. Cross-reference clicks read the `page_links` of the last
recording.

### 8. Fallback

The painter path (`EguiDraw`) stays, and stays the back end of ghosts, previews, the symbol library and every view
not converted. The editor uses the scene when `Editor::gpu_pages` is on, `frame.gl()` exists, and the renderer
has not failed; a failure (no OpenGL 3 / WebGL 2, a shader or buffer error) logs, sets `failed` as in `gpu3d.rs` and
repaints with the painter.

- **PR 4 and 5:** `gpu_pages` is a separate switch, not stored, off by default, turned on by `OEC_GPU_PAGES=1` when
  the desktop editor starts (no UI text). The setting `shell.gpu_3d`, on by default, is untouched.
- **PR 6** merges it into the setting: `gpu_pages` follows `shell.gpu_3d`; the row becomes "Graphics card", the
  tooltip names pages and the 3D view, and the warning shows when either renderer's `failed()` is set (catalog entries
  in the four required and the further languages). The website sets the editor's flag from `gl` beside
  `studio.panel.gpu_3d = gl`. Users who turned the setting off for the 3D view keep the painter for pages too; the
  changelog fragment says so.

### 9. Memory, browsers, phones and tablets

- Scenes are kept for the shown pages of every editor (second page, windows of [1.19](../phase-1-speed.md#1-19)) and
  an LRU of the last pages shown, bounded by bytes together with the definition meshes
  ([question 4](#open-questions-for-the-maintainer)), which also makes a page switch back cheap. A scene is keyed by
  page and `pixels_per_point`.
- Estimate: a schematic page of the benchmark project a few hundred kilobytes, a page with 100,000 entities about
  30 MB; measured by the benchmark.
- The web editor and the website use WebGL 2 through the same code. Phones and tablets run the same path (GLES 3 or
  WebGL 2) with a smaller budget; touch pan and pinch only change the view. Memory, not time, is their limit
  (speed.md), so their LRU holds the shown page and one more.
- GPU resources belong to one GL context. **Assumption:** eframe's glow viewports share one context; if not, a
  scene uploads per context (checked with 1.19).

### 10. Frame benchmark

`crates/openecraft-canvas/benches/frame.rs`, `cargo bench -p openecraft-canvas --bench frame [-- 1000 | 5000 | big |
all]`, in the style of `speed.rs` (median and 95th percentile, target and limit per result, exit with an error over
a limit):

- **Projects:** `sample::bench_project(1000 | 5000, seed)` and a page with 100,000 entities (symbols, wires, texts,
  a reference drawing), new in `sample/bench.rs`.
- **Headless:** `Editor::ui` in an `egui::Context` (as `editor/tests.rs` does) at 1920 × 1080 points, then
  `ctx.tessellate`. Scenarios: 120 pan frames, 60 zoom frames, 120 drag frames moving a symbol one grid step each,
  driven as `dock_ui.rs` does: `Editor::ui` on `session.prj.legacy_mut()`, then `Session::refresh`, whose time is the
  session part (dev-dependency on `openecraft-session`); 60 frames alternating between 1.0 and 1.5 pixels per point
  on one page (two windows of different scale), which record nothing after the first two.
- **Measured per frame:** processor time of the canvas (UI pass, scene recording and diff, tessellation), processor
  time of the session on drag frames, reported apart, bytes uploaded and draw calls (the painter's meshes, or the
  scene's `SceneStats`, collected without GL), and atlas rebuilds in the zoom scenario.
- **Targets** 16 ms per frame, 0 bytes of geometry per pan frame; limits start at the measurement × 1.5 and ratchet
  as in [1.1](../phase-1-speed.md#1-1).
- **CI:** the 1,000-page run in the `bench` job of `ci.yml`, the 5,000-page and the 100,000-entity runs in
  `bench.yml` nightly. The graphics card's own time cannot be measured on runners: the existing frame statistics
  (`frame_stats`, setting `shell.frame_stats`) gain the GPU time of the page scene (timer queries where the driver
  has them) beside the processor time, for a run by hand.

### 11. Picture tests

`crates/openecraft-canvas/src/raster.rs` (test-only, tests in `raster/tests.rs`): a small processor rasteriser of
textured, coloured triangles in screen pixels, the way egui_glow blends them (premultiplied alpha). Both paths are
rasterised in the same run, so no reference pictures are stored:

- **Painter:** `Editor::ui` with the scene off, `ctx.tessellate`, egui's font image from the `TexturesDelta`.
- **Scene:** the same frame with the scene on; its vertex shader's arithmetic has a Rust twin
  (`scene2d::expand`) that turns the scene into screen triangles. A GL test checks the twin against the real shader.
- **Pages:** every page of the demo and of `sample::EXAMPLES`, plus a fixture page with every `Draw` feature (dashes,
  miters, non-convex fills, circles, styled, rotated, bold, italic, underlined and narrowed texts, Chinese and
  Japanese text, images, a symbol bitmap, a reference drawing, a black `Ink::Color` wire and reference layer,
  overlapping symbols, a symbol with geometry after its picture, another symbol's lines over a part picture, an
  installation plan with a reference drawing), at 0.5, 2 and 8 points per mm, 1, 1.25, 1.5 and 2 pixels per point,
  a whole and a fractional pan origin, light and dark.
- **Tolerance:** at most 0.5 % of the pixels differ by more than 24 of 255 in a channel, and no 3 × 3 block differs
  entirely by more than 64 (a missing or moved object). A failure writes both pictures and their difference as PNG
  under `target/pictures/`.
- **GL test:** draws the fixture page through the real renderer into a framebuffer, reads it back and compares it
  with the twin under the same tolerance, twice: in a desktop GL context (the `#version 140` shader) and in a GLES 3
  context (`EGL_OPENGL_ES_API`, the `#version 300 es` shader of the browsers). It needs EGL without a surface
  (glutin); it passes with a note where none can be made, and is required where `OEC_GL_TESTS=1`, which the Linux
  test job sets after installing Mesa (llvmpipe).
- The full sweep is listed in `.config/nextest.toml` as slow; the quick profile runs the fixture page only.

## Steps (each a pull request: buildable, tested, editor, CLI/MCP and website work as before)

**PR 1 (M). Frame benchmark and picture harness.** `benches/frame.rs` with the scenarios of [10](#10-frame-benchmark)
on the painter, the 100,000-entity page in `sample/bench.rs`, the CI and nightly jobs, the paragraph in
architecture.md "Benchmarks", the `[[bench]] name = "frame"` (`harness = false`) entry in
`crates/openecraft-canvas/Cargo.toml`, a line for `cargo bench -p openecraft-canvas --bench frame` (sizes, CI jobs)
in the AGENTS.md build list and the benchmark in the openecraft-canvas row of its crate table; `raster.rs` and the
painter half of the picture tests. Records today's numbers; the limits are those × 1.5. No behaviour changes.

**PR 2 (M). Scene recorder.** The hooks `object` and `detail` in `draw.rs`, their calls in `render.rs` and
`ref_drawing.rs`, their forwarding in `Clip`, `Scaled` and `PlotDraw`; `scene2d.rs`: `SceneBuilder`, chunks, hashes,
diff, links, tessellation of strokes, dashes, fills (`fill_mesh` on page points) and circles in millimetres, inks with
the dark rule, pixel snapping, the twin `expand`. Picture tests painter against scene for everything but text (texts
go to the painter in both pictures until PR 3). Not used by the editor yet.

**PR 3 (M). Texts through egui's atlas.** Galleys tessellated into chunk quads in millimetres, the styled text rules,
layout near the view only with its byte cap, quads per scale, re-layout after zoom and on an atlas rebuild. Picture
tests with texts, CJK pages included.

**PR 4 (M). GL renderer.** `scene2d/gpu.rs`: callback, shader, buffers, palette and view uniforms, images and the
font texture through `egui_glow`, `SceneStats`, the GPU time in `frame_stats`; `Editor::ui` draws the scene when
`gpu_pages` is on, the painter otherwise; the failure fallback; the GL test in both contexts and Mesa in the Linux
job. Off unless `OEC_GPU_PAGES=1` ([8](#8-fallback)).

**PR 5 (M). Instanced symbols.** The hook `symbol_shapes` and its use in `draw_symbol_resolved`; the leading geometry
of definitions as shared, counted meshes, instance buffers, the order rule with its overlap fallback, the
instanced-arrays check with the expanded path; the order fixtures in the picture tests. The benchmark shows the
recording time and memory per page before and after.

**PR 6 (S). On by default.** The page LRU by bytes, memory in the benchmark; `gpu_pages` merged into the setting
with the renamed row, tooltip and warning and their catalog entries; the website's editor flag from `gl`
(`website/src/views.rs`); docs: architecture.md "The editor" and speed.md; a `changelog.d` fragment. The
done-when is measured here.

**PR 7 (S, only if PR 6 misses the drag budget).** During a drag, record only the moving objects and their wires
(`Opts::only`), the whole page again when the drag ends.

## Order and parallelism

- PR 1 first: the numbers before anything changes. PR 2 after it; PR 3 and PR 4 in parallel after PR 2; PR 5 after
  PR 4; PR 6 last; PR 7 if needed.
- Independent of 2.3 and 2.4: the page-level change set exists. The whole-frame drag at 5,000 pages also needs 1.2
  ([question 1](#open-questions-for-the-maintainer)).
- Touches `render.rs` like [1.22](../phase-1-speed.md#1-22) and [1.23](../phase-1-speed.md#1-23) (small conflicts:
  hook calls only). 1.5 and 1.18 are separate (hit tests; the 3D view).

## Risks

- **egui changes:** only public API is used (`CallbackFn`, `Tessellator`, galleys, `ShaderVersion`, `Painter::texture`);
  every egui upgrade runs the picture tests and the GL test, which also cover the pixel snapping options.
- **eframe leaving glow:** the CPU half (recorder, chunks, twin) stays; only `gpu.rs` would be ported to wgpu.
- **Two paths to keep alike:** the painter stays as fallback; the picture tests compare both on every run, so a change
  of `Draw` that one path misses fails at once.
- **Order of overlapping symbols:** the overlap fallback keeps the exact order; the fixture page covers it.
- **Atlas churn on zoom:** re-layout only after the zoom rests; the benchmark's zoom scenario counts atlas rebuilds.
- **Old drivers and GPUs:** GL 3.0 to 3.2 without instanced arrays get the expanded path; other failures fall back
  to the painter and are logged.
- **WebGL 2 shader differences:** the GLES 3 half of the GL test compiles and draws the browsers' shader.
- **Atlas filled by texts:** layout near the view only, a byte cap, at most one full re-layout per resting period.
- **Mixed-DPI windows:** scenes per scale; the alternating-scale scenario guards it.
- **Few symbols instanced:** definitions with fields before their geometry instance little; PR 5 measures the share,
  and the plan holds without it (instancing saves memory and recording, not frame time).
- **Large reference drawings:** recorded whole once, small items dropped by `detail`; bounded by the LRU.

## Tests per step

PR 1: benchmark runs at each size and exits over a limit; painter pictures deterministic across two runs. PR 2: an
edit of one symbol changes one chunk, a selection change only the selected chunks, a pan none; pictures without text
match, with the black `Ink::Color` items on the dark canvas, fractional scales and origins and the installation plan;
`detail` drops small reference items as `view()` did, also through `Clip`; the recording's links equal the
painter's. PR 3: pictures with text match (CJK, styles, rotations); zoom re-lays out only after resting; an atlas
rebuild re-lays out at most once; texts far from the view are not laid out; two scales keep two scenes. PR 4: GL test
in both contexts against the twin; the fallback after an injected shader error; no geometry uploaded on a pan frame
(`SceneStats`); a click on a cross-reference after a pan with the scene on; the painter without `OEC_GPU_PAGES`. PR 5:
one definition mesh for many instances; geometry after a picture stays above it; the overlap pages keep the painter's
order; instance ink and own colours; the instanced-arrays check failing on purpose gives the same pictures; meshes
dropped when no scene uses them and on `Input::All`. PR 6: LRU evicts by bytes; switching back to a cached page
records nothing; the setting turns both renderers off and its warning reads both; the website draws through the scene
where `gl` is set; the done-when numbers. Every PR:
`cargo test --workspace`, both clippy lines, the glyph and catalog tests.

## Open questions for the maintainer

1. **Drag and 1.2:** a drag frame changes the project, so at 5,000 pages its time includes the history and analysis
   of the session. Default: 1.4 is done when the canvas part of the drag frame meets 16 ms; the whole drag frame at
   5,000 pages is checked again when 1.2 lands, and row 1.4's "Needs" stays "–".
2. **Picture tolerance:** default as in [11](#11-picture-tests) (0.5 % over 24, no 3 × 3 block over 64).
3. **Glyph atlas:** default egui's atlas; an own SDF atlas only if PR 6's zoom scenario shows atlas rebuilds costing
   more than a frame.
4. **Memory of the page scenes:** default the shown pages plus 64 MB of recent pages on desktop, 16 MB in the browser,
   the shown page and one more on phones and tablets; a setting later if asked for.
5. **One setting after PR 6:** default "Draw with the graphics card" in a row "Graphics card" governs pages and 3D;
   a driver that fails only one of them leaves the other on through the automatic fallback.
6. **Mesa in CI:** default the Linux test job installs it and requires the GL test in both contexts (about half a
   minute more).
7. **Byte cap of laid-out texts away from the view:** default 8 MB per page scene, measured on the 100,000-entity page
   in PR 3.
