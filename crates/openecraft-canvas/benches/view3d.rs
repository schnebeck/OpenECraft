//! The 3D view of a large panel layout (roadmap 1.18): all enclosures of
//! `sample::layout_bench_project` in the 3D view of `PanelUi`, in a headless `egui::Context`
//! of 1920 × 1080 points, drawn by the graphics card as in the editor (the scene is uploaded
//! when it changes, a frame only passes the camera).
//!
//!     cargo bench -p openecraft-canvas --bench view3d              # 500 pages
//!     cargo bench -p openecraft-canvas --bench view3d -- 1000      # the pages of the project
//!
//! Measured: the build of the scene (the first frame), the processor time of a frame while the
//! camera orbits (UI pass and tessellation; the time of the graphics card itself is not
//! measured, as in `frame.rs`), picking the item under the pointer at 1,000 places of the view,
//! and clicks on items with the frame that shows them selected: one in the current enclosure
//! selects it, one in another enclosure switches to it too (the camera is fitted again), one
//! that meets a wire in front of the item selects the wire; the scene stays, only the colours
//! of the selection change. The bytes of the vertices the
//! graphics card gets are reported, and the memory taken: what the scene holds and the
//! most taken while it is built and while items are clicked (counted by the allocator).

use egui::epaint::Primitive;
use egui::{pos2, vec2, Event, Pos2, RawInput, Rect, Vec2};
use openecraft_canvas::panel_ui::{PanelUi, View};
use openecraft_core::analysis::Analysis;
use openecraft_core::model::Project;
use openecraft_core::parts::PartsDb;
use openecraft_core::sample::{layout_bench_project, BENCH_SEED, LAYOUT_BENCH_PAGES};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// The system allocator, counting the bytes taken now and the most taken since
/// [`Heap::mark`].
struct Heap;

static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

impl Heap {
    fn took(n: usize) {
        let now = NOW.fetch_add(n, Ordering::Relaxed) + n;
        PEAK.fetch_max(now, Ordering::Relaxed);
    }

    /// Megabytes taken now.
    fn now() -> f64 {
        NOW.load(Ordering::Relaxed) as f64 / 1e6
    }

    /// Megabytes taken at most since the last mark; marks again.
    fn mark() -> f64 {
        let peak = PEAK.swap(NOW.load(Ordering::Relaxed), Ordering::Relaxed);
        peak as f64 / 1e6
    }
}

// SAFETY: every call goes on to the system allocator unchanged; only sizes are counted.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            Heap::took(layout.size());
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        NOW.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if !p.is_null() {
            NOW.fetch_sub(layout.size(), Ordering::Relaxed);
            Heap::took(new_size);
        }
        p
    }
}

#[global_allocator]
static HEAP: Heap = Heap;

const SCREEN: Vec2 = vec2(1920.0, 1080.0);

/// `target`: the budget of roadmap 1.18 (60 fps: 16 ms a frame; picking under 1 ms), only
/// reported. `limit`: what the run enforces on the project of [`LAYOUT_BENCH_PAGES`] pages, about
/// twice the first measurement on a desktop.
struct Budget {
    name: &'static str,
    unit: &'static str,
    target: Option<f64>,
    limit: f64,
}

const BUILD: Budget = Budget { name: "scene build", unit: "ms", target: None, limit: 8_000.0 };
const ORBIT: Budget = Budget { name: "orbit, frame p95", unit: "ms", target: Some(16.0), limit: 5.0 };
const ZOOM: Budget = Budget { name: "zoom at the pointer, frame median", unit: "ms", target: Some(16.0), limit: 10.0 };
const SELECT: Budget = Budget { name: "select an item, 2 frames median", unit: "ms", target: Some(33.0), limit: 50.0 };
const SWITCH: Budget = Budget { name: "switch enclosure, 2 frames median", unit: "ms", target: Some(33.0), limit: 50.0 };
const WIRE: Budget = Budget { name: "select a wire, 2 frames median", unit: "ms", target: Some(33.0), limit: 50.0 };
const PICK: Budget = Budget { name: "pick p95", unit: "ms", target: Some(1.0), limit: 2.0 };

fn percentile(v: &[f64], p: f64) -> f64 {
    let mut t = v.to_vec();
    t.sort_by(f64::total_cmp);
    t[(((t.len() as f64) * p).ceil() as usize).clamp(1, t.len()) - 1]
}

fn median(v: &[f64]) -> f64 {
    percentile(v, 0.5)
}

/// The 3D view of all enclosures in its own context.
struct Harness {
    ctx: egui::Context,
    ui: PanelUi,
    prj: Project,
    an: Analysis,
    db: PartsDb,
    time: f64,
    /// Where the view was drawn in the last frame.
    rect: Rect,
}

impl Harness {
    fn new(prj: Project) -> Harness {
        let an = Analysis::build(&prj);
        let ctx = egui::Context::default();
        openecraft_ui::fonts::install(&ctx, &[]);
        let mut ui = PanelUi::default();
        (ui.view, ui.show_site, ui.show_wires, ui.gpu_3d) = (View::ThreeD, true, true, true);
        ui.show_enclosure(&prj, 0);
        Harness { ctx, ui, prj, an, db: PartsDb::default(), time: 0.0, rect: Rect::NOTHING }
    }

    /// One frame of the view (UI pass and tessellation), its time in milliseconds and the
    /// vertices tessellated.
    fn frame(&mut self, events: Vec<Event>) -> (f64, usize) {
        self.time += 1.0 / 60.0;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, time: Some(self.time), ..Default::default() };
        let at = Instant::now();
        let (ui, prj, an, db) = (&mut self.ui, &mut self.prj, &self.an, &self.db);
        let mut rect = Rect::NOTHING;
        let out = self.ctx.run_ui(input, |root| {
            rect = root.available_rect_before_wrap();
            ui.canvas(root, prj, an, db);
        });
        let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let ms = at.elapsed().as_secs_f64() * 1000.0;
        self.rect = rect;
        let vertices = prims.iter().map(|p| if let Primitive::Mesh(m) = &p.primitive { m.vertices.len() } else { 0 }).sum();
        (ms, vertices)
    }

    /// Frames until the wires, cables and tubes are laid out on their thread: how many. It
    /// gives up after 10 minutes and says so.
    fn settle(&mut self) -> usize {
        let (mut n, start) = (0, Instant::now());
        while self.ui.laying_out_3d() {
            if start.elapsed().as_secs() >= 600 {
                eprintln!("the wires were not laid out after {n} frames: the results are of the scene without them");
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.frame(Vec::new());
            n += 1;
        }
        self.frame(Vec::new());
        n
    }
}

/// `n` frames (120) orbiting the camera by a drag with the left button, back and forth.
fn orbit(h: &mut Harness, n: usize) -> Vec<f64> {
    let from = h.rect.center();
    let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    h.frame(vec![Event::PointerMoved(from), button(from, true)]);
    let (mut times, mut x) = (Vec::new(), 0.0);
    for k in 0..n {
        x += if k / 30 % 2 == 0 { 6.0 } else { -6.0 };
        times.push(h.frame(vec![Event::PointerMoved(from + vec2(x, 0.0))]).0);
    }
    h.frame(vec![button(from + vec2(x, 0.0), false)]);
    times
}

/// Places of the view on a grid of `n` points, off the pixel centres.
fn places(rect: Rect, n: usize) -> Vec<Pos2> {
    (0..n).map(|i| pos2(rect.left() + (i * 37 % 1000) as f32 / 1000.0 * rect.width() + 0.37, rect.top() + (i * 91 % 997) as f32 / 997.0 * rect.height() + 0.61)).collect()
}

/// `n` picks (1,000) of the item under the pointer: their times and how many met an item.
fn pick(h: &mut Harness, n: usize) -> (Vec<f64>, usize) {
    let (mut times, mut found) = (Vec::new(), 0);
    let rect = h.rect;
    for at in places(rect, n) {
        let t = Instant::now();
        found += h.ui.item_at_3d(&h.ctx, &h.prj, &h.an, rect, at).is_some() as usize;
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    (times, found)
}

/// What clicks on items do.
#[derive(Default)]
struct Clicks {
    /// Times (ms) of the frame of each click and the next one, which shows the item
    /// selected: of those in the current enclosure and of those in another one.
    select: Vec<f64>,
    switch: Vec<f64>,
    /// Of those that picked a wire in front of the item.
    wire: Vec<f64>,
    /// Clicks that picked something else.
    other: usize,
}

/// `n` clicks (10) of each kind on different items of the view, each found where the view is
/// then: first in the enclosure that most of the items in view are in (made the current one),
/// then in other enclosures (the view is zoomed in again after each, as it was).
fn clicks(h: &mut Harness, n: usize) -> Clicks {
    let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let rect = h.rect;
    let mut seen: Vec<usize> = places(rect, 1000).into_iter().filter_map(|at| h.ui.item_at_3d(&h.ctx, &h.prj, &h.an, rect, at)).map(|i| i.0).collect();
    seen.sort_unstable();
    let most = seen.chunk_by(|a, b| a == b).max_by_key(|c| c.len()).map_or(0, |c| c[0]);
    h.ui.enclosure = most;
    h.frame(Vec::new());
    let (mut out, mut clicked) = (Clicks::default(), Vec::new());
    for here in [true, false] {
        for _ in 0..4 * n {
            if (if here { &out.select } else { &out.switch }).len() == n {
                break;
            }
            let (rect, current) = (h.rect, h.ui.enclosure);
            let found = places(rect, 1000).into_iter().find_map(|at| h.ui.item_at_3d(&h.ctx, &h.prj, &h.an, rect, at).filter(|i| !clicked.contains(i) && (i.0 == current) == here).map(|i| (at, i)));
            let Some((at, (k, id))) = found else { break };
            clicked.push((k, id));
            h.frame(vec![Event::PointerMoved(at)]);
            h.frame(vec![button(at, true)]);
            let click = h.frame(vec![button(at, false)]).0;
            let ms = click + h.frame(Vec::new()).0;
            // A new scene may lay its wires out again: done before the next click.
            h.settle();
            if h.ui.selected_wire.is_some() {
                out.wire.push(ms);
            } else if h.ui.selection.iter().copied().collect::<Vec<_>>() != [id] || h.ui.enclosure != k {
                out.other += 1;
            } else if here {
                out.select.push(ms);
            } else {
                out.switch.push(ms);
            }
            if !here {
                zoom_in(h, 12);
            }
        }
    }
    out
}

/// `n` frames (12) zooming in at the middle of the view, onto the face under the pointer.
fn zoom_in(h: &mut Harness, n: usize) -> Vec<f64> {
    let at = h.rect.center();
    (0..n).map(|_| h.frame(vec![Event::PointerMoved(at), Event::Zoom(1.3)]).0).collect()
}

/// Prints one result and returns whether it is within its limit (enforced on the project of
/// [`LAYOUT_BENCH_PAGES`] pages only).
fn report(what: &str, enforced: bool, b: &Budget, value: f64, extra: &str) -> bool {
    let target = b.target.map_or("-".to_string(), |t| format!("{t:.0}"));
    let over = enforced && value > b.limit;
    let note = if over { "OVER LIMIT" } else if b.target.is_some_and(|t| value > t) { "over target" } else { "ok" };
    println!("{what:<10} {:<30} {value:>10.2} {:<2}   target {target:>5}   limit {:>8.0}   {note}{extra}", b.name, b.unit, b.limit);
    !over
}

fn main() {
    let arg = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    let pages = match arg.as_deref().map(str::parse::<usize>) {
        None => LAYOUT_BENCH_PAGES,
        Some(Ok(n)) if n >= 2 => n,
        _ => {
            eprintln!("unknown size '{}': the pages of the project, e.g. {LAYOUT_BENCH_PAGES}", arg.unwrap_or_default());
            std::process::exit(2);
        }
    };
    let enforced = pages == LAYOUT_BENCH_PAGES;
    let what = format!("{pages} pages");
    let prj = layout_bench_project(pages, BENCH_SEED);
    let items: usize = prj.layout.enclosures.iter().map(|e| e.items.len()).sum();
    println!("{what}: {} enclosures, {items} items, {} devices", prj.layout.enclosures.len(), prj.devices.len());
    let mut h = Harness::new(prj);
    let before = Heap::now();
    Heap::mark();
    let (build, _) = h.frame(Vec::new());
    let settled = h.settle();
    let mut ok = report(&what, enforced, &BUILD, build, &format!("   (wires laid out after {settled} more frames)"));
    let built = Heap::mark();
    println!("{what:<10} {:<30} {:>10.1} MB   (at most {:.1} MB more while it was built; {before:.1} MB before: project, analysis)", "memory of the scene", Heap::now() - before, built - before);
    let (instanced, plain) = h.ui.vertex_bytes_3d();
    println!("{what:<10} {:<30} {:>10.1} MB   ({:.1} MB without instances)", "vertices for the graphics card", instanced as f64 / 1e6, plain as f64 / 1e6);
    let times = orbit(&mut h, 120);
    ok &= report(&what, enforced, &ORBIT, percentile(&times, 0.95), &format!("   (median {:.2} ms)", median(&times)));
    let picks = |h: &mut Harness, ok: &mut bool, view: &str| {
        let (times, found) = pick(h, 1000);
        let max = times.iter().copied().fold(0.0, f64::max);
        *ok &= report(&what, enforced, &PICK, percentile(&times, 0.95), &format!("   ({view}: median {:.3} ms, max {max:.3} ms, {found} of {} on an item)", median(&times), times.len()));
    };
    picks(&mut h, &mut ok, "all in view");
    let times = zoom_in(&mut h, 12);
    ok &= report(&what, enforced, &ZOOM, median(&times), &format!("   (max {:.2} ms)", times.iter().copied().fold(0.0, f64::max)));
    picks(&mut h, &mut ok, "zoomed in");
    Heap::mark();
    let c = clicks(&mut h, 10);
    println!("{what:<10} {:<30} {:>10.1} MB   (most memory taken while clicking, all included)", "memory while clicking", Heap::mark());
    for (budget, times) in [(&SELECT, &c.select), (&SWITCH, &c.switch), (&WIRE, &c.wire)] {
        if times.is_empty() {
            println!("{what:<10} {:<30} no item to click", budget.name);
            continue;
        }
        ok &= report(&what, enforced, budget, median(times), &format!("   ({} clicks, max {:.1} ms)", times.len(), times.iter().copied().fold(0.0, f64::max)));
    }
    if c.other > 0 {
        println!("{what:<10} {} clicks picked something else and are left out", c.other);
    }
    if !ok {
        eprintln!("3D view budget exceeded");
        std::process::exit(1);
    }
}
