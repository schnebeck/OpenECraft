//! Speed budgets of `docs/architecture.md` ("Benchmarks"): measures opening (also of a project
//! folder with the open cache, and one page of a drawn copy of it shown from the cache: the page and graphics files read, the drawings loaded and memory), an edit with
//! the analysis refresh, drawing and switching a page and the full checks on the benchmark projects of
//! `sample::bench_project` and fails when one is over its budget; before them an own edit on 500 pages
//! (with `all` and `scaling` also on 2,000, which fails when its time grows with the project); and the device
//! view on the structured variant of the project (`sample::structured_bench_project`, roadmap 2.41): opened, brought
//! up to date after an edit and filtered, with the grouping of the navigator today timed beside it.
//!
//!     cargo bench -p openecraft-analysis --bench speed               # 1,000 pages
//!     cargo bench -p openecraft-analysis --bench speed -- all        # 1,000 and 5,000 pages
//!     cargo bench -p openecraft-analysis --bench speed -- 5000       # one size
//!     cargo bench -p openecraft-analysis --bench speed -- scaling    # the own edit on 500 and 2,000 pages only
//!     cargo bench -p openecraft-analysis --bench speed -- block      # the block properties only
//!
//! No benchmark crate: each measurement is the median of a few runs of a closure (one run
//! at 5,000 pages).

use openecraft_api::Plugins;
use openecraft_core::analysis::{Analysis, QueryDb};
use openecraft_core::engine::{Op, PropRef, TypedOp, Value};
use openecraft_core::geom::P;
use openecraft_core::history::History;
use openecraft_core::model::prop_value::PropValue;
use openecraft_core::interchange;
use openecraft_core::model::{DeviceData, Project, Shape};
use openecraft_core::phases;
use openecraft_core::render::{draw_page, Draw, Ink, Opts, VAnchor};
use openecraft_core::symbols::Anchor;
use openecraft_jobs::Runner;
use openecraft_session::session::Session;
use openecraft_core::sample::{bench_project, structured_bench_project, BENCH_SEED, BENCH_SIZES};
use openecraft_core::index::Index;
use openecraft_view::{device_groups_in, structure_tree, ViewParams};
use openecraft_core::store::cache::{self, Context};
use openecraft_core::store::layout::with_open_cache;
use openecraft_core::fsys::{self, Entry, FileSystem, Fs, Stat};
use openecraft_core::storage::{graphics, stamps};
use openecraft_core::store::{ProjectFolderStore, ProjectStore};
use std::alloc::{GlobalAlloc, Layout, System};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// `target_ms`: the budget of `docs/architecture.md` (None: the document names none); only
/// reported, as the editor does not reach it yet. `limit_ms`: what CI enforces for 1,000 and
/// 5,000 pages: the measurement on a CI machine with a wide margin, to be lowered towards the
/// target as the architecture lands (`docs/architecture.md`).
struct Budget {
    name: &'static str,
    target_ms: Option<f64>,
    limit_ms: [f64; 2],
}

const OPEN: Budget = Budget { name: "open", target_ms: Some(1000.0), limit_ms: [40_000.0, 400_000.0] };
const FOLDER_MISS: Budget = Budget { name: "open folder, cache written", target_ms: None, limit_ms: [120_000.0, 1_200_000.0] };
const FOLDER_HIT: Budget = Budget { name: "open folder from its cache", target_ms: Some(1000.0), limit_ms: [30_000.0, 300_000.0] };
const FOLDER_SHOW: Budget = Budget { name: "open from cache, page shown", target_ms: Some(1000.0), limit_ms: [30_000.0, 300_000.0] };
const FOLDER_SAVE: Budget = Budget { name: "save folder, cache written", target_ms: None, limit_ms: [180_000.0, 1_800_000.0] };
const EDIT: Budget = Budget { name: "edit + analysis refresh", target_ms: Some(100.0), limit_ms: [30_000.0, 200_000.0] };
const EDIT_FRAME_WORKER: Budget = Budget { name: "edit frame, analysis on worker", target_ms: Some(100.0), limit_ms: [30_000.0, 200_000.0] };
const EDIT_FRAME_INLINE: Budget = Budget { name: "edit frame, analysis inline", target_ms: None, limit_ms: [60_000.0, 400_000.0] };
const SNAPSHOT: Budget = Budget { name: "snapshot (project + queries)", target_ms: Some(10.0), limit_ms: [5_000.0, 50_000.0] };
const COMMIT: Budget = Budget { name: "commit one edit (tracked)", target_ms: Some(10.0), limit_ms: [1_000.0, 10_000.0] };
const OWN_EDIT: Budget = Budget { name: "own edit (session commit)", target_ms: Some(10.0), limit_ms: [3.0, 10.0] };
/// How many times the time of the own edit may grow for four times the pages: 4 would be in proportion to the project.
const OWN_EDIT_GROWTH: f64 = 4.5;
/// Below this time on 2,000 pages the growth is not judged: the median of a tenth of a millisecond is mostly noise.
const OWN_EDIT_GROWTH_FLOOR_MS: f64 = 1.0;
/// A device list of [`REIMPORT_ROWS`] rows imported again by the foreign keys of its system, as `import_into` applies
/// it, and the device list written with those keys (3.22 follow-ups PR 4): the keys found by their index, not by a
/// search through the system per row. Independent of the size of the benchmark project.
const REIMPORT: Budget = Budget { name: "re-import 100,000 rows", target_ms: None, limit_ms: [20_000.0, 20_000.0] };
const EXPORT_KEYS: Budget = Budget { name: "device list with keys", target_ms: None, limit_ms: [20_000.0, 20_000.0] };
const REIMPORT_ROWS: usize = 100_000;
const BLOCK_FULL: Budget = Budget { name: "block values, all computed", target_ms: None, limit_ms: [500.0, 500.0] };
const BLOCK_ONE: Budget = Budget { name: "block values, one read edited", target_ms: None, limit_ms: [200.0, 200.0] };
const BLOCK_PAGE: Budget = Budget { name: "  a page of them, all edited", target_ms: Some(100.0), limit_ms: [50.0, 50.0] };
const BLOCK_ALL: Budget = Budget { name: "block values, all reads edited", target_ms: None, limit_ms: [400.0, 400.0] };
const BLOCK_TABLE_PLAIN: Budget = Budget { name: "devices table, every value computed", target_ms: None, limit_ms: [300.0, 300.0] };
const BLOCK_TABLE: Budget = Budget { name: "devices table, block values kept", target_ms: None, limit_ms: [300.0, 300.0] };
const BLOCK_TABLE_EDIT: Budget = Budget { name: "  the same after an edit of one", target_ms: None, limit_ms: [300.0, 300.0] };
const BLOCK_ROWS: usize = 10_000;
/// The block properties a page shows in [`block_budgets`].
const BLOCK_PAGE_ROWS: usize = 200;
const COMMIT_WHOLE: Budget = Budget { name: "commit one edit (whole compare)", target_ms: None, limit_ms: [5_000.0, 50_000.0] };
const PAGE: Budget = Budget { name: "page to Draw", target_ms: Some(16.0), limit_ms: [100.0, 100.0] };
const SWITCH: Budget = Budget { name: "switch page (cold)", target_ms: Some(50.0), limit_ms: [250.0, 250.0] };
const COLLAB: Budget = Budget { name: "collab changes (property rows)", target_ms: Some(100.0), limit_ms: [2_000.0, 20_000.0] };
const SYNC: Budget = Budget { name: "sync ids (current)", target_ms: None, limit_ms: [1_000.0, 10_000.0] };
const SYNC_STRUCTURE: Budget = Budget { name: "  of it: structure rows", target_ms: None, limit_ms: [500.0, 5_000.0] };
const CHECKS: Budget = Budget { name: "full checks", target_ms: None, limit_ms: [15_000.0, 120_000.0] };
const VIEW_OPEN: Budget = Budget { name: "open device tree", target_ms: Some(100.0), limit_ms: [LIMIT_VIEW_OPEN, 10.0 * LIMIT_VIEW_OPEN] };
const VIEW_OPEN_TODAY: Budget = Budget { name: "  today: grouping", target_ms: None, limit_ms: [f64::INFINITY, f64::INFINITY] };
const VIEW_EDIT: Budget = Budget { name: "edit, view updated", target_ms: Some(10.0), limit_ms: [LIMIT_VIEW_EDIT, 10.0 * LIMIT_VIEW_EDIT] };
const VIEW_FILTER: Budget = Budget { name: "filter keystroke", target_ms: Some(16.0), limit_ms: [LIMIT_VIEW_FILTER, 10.0 * LIMIT_VIEW_FILTER] };
const VIEW_FILTER_TODAY: Budget = Budget { name: "  today: filtered grouping", target_ms: None, limit_ms: [f64::INFINITY, f64::INFINITY] };
/// The limits of the device view on 1,000 pages; 5,000 pages get ten times as much.
const LIMIT_VIEW_OPEN: f64 = 2_000.0;
const LIMIT_VIEW_EDIT: f64 = 500.0;
const LIMIT_VIEW_FILTER: f64 = 500.0;

/// The global allocator, counting the bytes allocated and freed while [`COUNTING`] is on: what
/// an open project holds is what dropping it frees (plan 3.27, done-when 5). Off, an allocation
/// only reads a flag no thread writes, so the other budgets are measured as without it.
struct Counting;

static COUNTING: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicIsize = AtomicIsize::new(0);

fn counted(bytes: isize) {
    if COUNTING.load(Ordering::Relaxed) {
        LIVE.fetch_add(bytes, Ordering::Relaxed);
    }
}

// SAFETY: every call is passed on to the system allocator unchanged; only the sizes are counted.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            counted(layout.size() as isize);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) };
        counted(-(layout.size() as isize));
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, layout, size) };
        if !q.is_null() {
            counted(size as isize - layout.size() as isize);
        }
        q
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// The bytes `drop` frees, less those it allocates: what the values it drops held.
fn freed_by(drop: impl FnOnce()) -> isize {
    COUNTING.store(true, Ordering::SeqCst);
    let before = LIVE.load(Ordering::SeqCst);
    drop();
    let freed = before - LIVE.load(Ordering::SeqCst);
    COUNTING.store(false, Ordering::SeqCst);
    freed
}

/// The file system of the computer, counting the page files and the graphics files read.
#[derive(Debug)]
struct PagesRead {
    disk: Fs,
    pages: AtomicUsize,
    drawings: AtomicUsize,
}

impl PagesRead {
    /// The page files and the graphics files read so far.
    fn read(&self) -> (usize, usize) {
        (self.pages.load(Ordering::SeqCst), self.drawings.load(Ordering::SeqCst))
    }
}

impl FileSystem for PagesRead {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        if path.to_string_lossy().ends_with(graphics::EXT) {
            self.drawings.fetch_add(1, Ordering::SeqCst);
        } else if path.parent().and_then(Path::file_name).is_some_and(|dir| dir == "pages") {
            self.pages.fetch_add(1, Ordering::SeqCst);
        }
        self.disk.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.disk.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.disk.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.disk.rename(from, to)
    }
    fn append(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.disk.append(path, bytes)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.disk.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.disk.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.disk.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        self.disk.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.disk.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.disk.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.disk.canonicalize(path)
    }
    fn copy(&self, from: &Path, to: &Path) -> io::Result<u64> {
        self.disk.copy(from, to)
    }
    fn link_target(&self, path: &Path) -> Option<PathBuf> {
        self.disk.link_target(path)
    }
    fn id(&self) -> u64 {
        self.disk.id()
    }
    fn hold(&self, path: &Path) -> io::Result<Box<dyn Send>> {
        self.disk.hold(path)
    }
}

/// One open of [`open_and_show`].
struct Shown {
    ms: f64,
    /// The page files and the graphics files the open read.
    read_by_open: (usize, usize),
    /// The graphics files read by the open and the page shown.
    drawings_read: usize,
    /// The pages whose drawing was loaded (`FolderGraphics::loaded`).
    loaded: usize,
    /// The pages left on disk, not loaded.
    on_disk: usize,
    /// The bytes the open project held (freed when it is dropped), without the stamps of the
    /// folder the process keeps for its saves.
    held: isize,
}

/// Opens the folder `manifest` from its open cache and shows one page (loads its drawing, as the
/// editor's canvas does): the time, the files read, the pages whose drawing was loaded and the
/// bytes the open project holds (plan 3.27 / 3.3 PR 11, done-when 1, 3 and 5 together).
fn open_and_show(manifest: &Path) -> Shown {
    let fs = Arc::new(PagesRead { disk: fsys::native(), pages: AtomicUsize::new(0), drawings: AtomicUsize::new(0) });
    let disk: Fs = fs.clone();
    let at = Instant::now();
    let store = ProjectFolderStore::open_in(&disk, manifest).expect("open");
    let prj = store.load().expect("load").project;
    let read_by_open = fs.read();
    let shown = prj.pages.iter().position(|pg| pg.graphics_on_disk().is_some()).expect("a page with a drawing on disk");
    let drawn = prj.pages[shown].graphics().is_empty();
    let ms = at.elapsed().as_secs_f64() * 1000.0;
    std::hint::black_box(drawn);
    let on_disk = prj.pages.iter().filter(|pg| pg.graphics_on_disk().is_some_and(|cell| !cell.is_loaded())).count();
    let loaded = store.graphics().loaded();
    drop(disk);
    let held = freed_by(|| drop((prj, store)));
    Shown { ms, read_by_open, drawings_read: fs.read().1, loaded, on_disk, held }
}

/// A Draw that only counts what it is given.
#[derive(Default)]
struct Count(usize);

impl Draw for Count {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {
        self.0 += 1;
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {
        self.0 += 1;
    }
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {
        self.0 += 1;
    }
    fn text(&mut self, _: P, _: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.0 += 1;
    }
}

fn median_ms(runs: usize, mut f: impl FnMut()) -> f64 {
    let t = (0..runs)
        .map(|_| {
            let at = Instant::now();
            f();
            at.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    median(t)
}

fn median(mut t: Vec<f64>) -> f64 {
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

/// Prints one result and returns whether it is within its CI limit.
fn report(pages: usize, size: usize, b: &Budget, ms: f64) -> bool {
    report_on(&format!("{pages:>5} pages"), size, b, ms)
}

/// [`report`] of a measurement on something else than the benchmark project (`on`).
fn report_on(on: &str, size: usize, b: &Budget, ms: f64) -> bool {
    let limit = b.limit_ms[size];
    let target = b.target_ms.map_or("-".to_string(), |t| format!("{t:.0}"));
    let note = if ms > limit { "OVER LIMIT" } else if b.target_ms.is_some_and(|t| ms > t) { "over target" } else { "ok" };
    println!("{on}  {:<26} {ms:>10.1} ms   target {target:>5} ms   CI limit {limit:>8.0} ms   {note}", b.name);
    ms <= limit
}

/// The lines drawn on every page of [`drawn_folder`], on three layers: as many drawn items as a
/// page of a real project has, so that the open cache holds as many drawn IDs and layers.
const DRAWN_PER_PAGE: usize = 200;

/// A project folder in `dir` of `prj` with [`DRAWN_PER_PAGE`] lines drawn on every page, opened
/// twice: the first open writes its open cache, the second, a time step of the file system after
/// the files were written (`stamps::resolution`: 2 s on FAT or a share of whole seconds), takes
/// their stamps anew, so that the opens after it hash no file (as a person's next open). Its
/// manifest.
fn drawn_folder(dir: &Path, prj: &Project) -> PathBuf {
    let mut drawn = prj.clone();
    for i in 0..drawn.pages.len() {
        let lines: Vec<Shape> = (0..DRAWN_PER_PAGE)
            .map(|n| {
                let (x, y) = ((n % 20) as f32 * 10.0, (n / 20) as f32 * 10.0);
                Shape { id: drawn.new_id(), a: P { x, y }, b: P { x: x + 8.0, y }, layer: format!("Layer {}", n % 3), ..Default::default() }
            })
            .collect();
        drawn.pages[i].graphics_mut().shapes_mut().extend(lines);
    }
    let _ = std::fs::remove_dir_all(dir);
    let manifest = dir.join("Drawn.oecproj");
    ProjectFolderStore::create(&manifest, &drawn).expect("project folder");
    let graphics_files = dir.join(graphics::path(drawn.pages[0].id)).parent().expect("folder of the pages").to_path_buf();
    let stats: Vec<Stat> = fsys::native().list(&graphics_files).expect("graphics files").into_iter().map(|e| e.stat).collect();
    let step = stamps::resolution(&stats);
    drop(ProjectFolderStore::open(&manifest).expect("open").load().expect("load"));
    std::thread::sleep(step + std::time::Duration::from_millis(50));
    drop(ProjectFolderStore::open(&manifest).expect("open").load().expect("load"));
    manifest
}

/// A project folder of `prj` opened and saved the way the published builds do (built with a build ID: with
/// the open cache, `store::cache`): opened from its files, which writes the cache, opened from the cache,
/// opened from the cache with one page shown (the drawings loaded and the memory of the open project
/// printed), and saved whole, which writes it again. The files only, without the analysis.
fn folder_budgets(pages: usize, size: usize, runs: usize, prj: &Project) -> bool {
    let dir = std::env::temp_dir().join(format!("openecraft-speed-{}-{pages}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = dir.join("Bench.oecproj");
    ProjectFolderStore::create(&manifest, prj).expect("project folder");
    let cached = || std::fs::read_dir(dir.join(cache::DIR)).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().ends_with(".bin"))));
    let ok = with_open_cache(Context::new(b"speed", "speed build"), || {
        let open = || drop(ProjectFolderStore::open(&manifest).expect("open").load().expect("load"));
        let mut ok = report(pages, size, &FOLDER_MISS, median_ms(runs, || {
            let _ = std::fs::remove_dir_all(dir.join(cache::DIR));
            open();
        }));
        assert!(cached(), "an open of the files writes the open cache");
        ok &= report(pages, size, &FOLDER_HIT, median_ms(runs, open));
        // Done-when 1, 3 and 5 together, on the project with `DRAWN_PER_PAGE` lines drawn on every
        // page (a graphics file each, whose drawn IDs and layers the cache keeps; the benchmark
        // project has none): from the cache, no page or graphics file is
        // read until a page is shown, showing one reads and loads that drawing only; the memory
        // the open project holds.
        let drawn_dir = dir.with_extension("drawn");
        let drawn = drawn_folder(&drawn_dir, prj);
        let shown: Vec<Shown> = (0..runs).map(|_| open_and_show(&drawn)).collect();
        let _ = std::fs::remove_dir_all(&drawn_dir);
        ok &= report(pages, size, &FOLDER_SHOW, median(shown.iter().map(|s| s.ms).collect()));
        let last = shown.last().expect("a run");
        println!(
            "{pages:>5} pages    read by the open: {} page, {} graphics files; drawings loaded {}, on disk {}; open project {:.1} MB",
            last.read_by_open.0,
            last.read_by_open.1,
            last.loaded,
            last.on_disk,
            last.held as f64 / 1e6
        );
        for s in &shown {
            assert_eq!(s.read_by_open, (0, 0), "an open from the cache reads no page or graphics file");
            assert_eq!((s.loaded, s.drawings_read), (1, 1), "showing one page reads and loads one drawing");
        }
        open_phases(pages, &manifest);
        ok &= report(pages, size, &FOLDER_SAVE, median_ms(runs, || {
            let _ = std::fs::remove_dir_all(dir.join(cache::DIR));
            ProjectFolderStore::open(&manifest).expect("open").save(prj).expect("save");
        }));
        assert!(cached(), "a save writes the open cache");
        ok
    });
    let _ = std::fs::remove_dir_all(&dir);
    ok
}

/// Prints the phases of an open of the project folder of `manifest` from its cache as the editor opens it
/// (`openecraft_core::phases`): the store, the session (which normalises again) and the analysis.
fn open_phases(pages: usize, manifest: &std::path::Path) {
    let plugins = Plugins::new(Vec::<String>::new());
    let ((), phases) = phases::measure(|| {
        let loaded = phases::time("store", || ProjectFolderStore::open(manifest).expect("open").load().expect("load"));
        let mut session = phases::time("session", || Session::new(loaded.project, None));
        phases::time("analysis", || session.wait_opened(&plugins));
    });
    println!("{pages:>5} pages  open folder from its cache, in phases: {phases}");
}

/// Moves one symbol and refreshes the session the way a frame of the editor does after an edit (typed ops, known
/// change set), then polls frames until the analysis and the checks are done. Gives the longest time the UI
/// thread spent in one frame, the structure and the checks run apart on a worker (`checks_on_worker`) or in
/// the frame of the edit.
fn longest_frame(s: &mut Session, plugins: &Plugins, edits: usize, checks_on_worker: bool) -> f64 {
    s.set_runner(checks_on_worker.then(|| Runner::new(|work| drop(std::thread::spawn(work)), || {})));
    let (page, mut longest, mut waited) = (s.prj.pages.len() / 2, 0.0f64, 0);
    let sym = s.prj.pages[page].symbols[3].id;
    for k in 0..edits {
        let at = Instant::now();
        let x = 50.0 + 2.0 * (k as f32 + 1.0);
        let op = Op::Typed(TypedOp::set(&s.prj, sym, PropRef::SymbolPos, Value::Pos(P { x, y: 7.0 })).expect("symbol"));
        s.edit_ops(openecraft_core::engine::Origin::default(), "move", vec![op]).expect("op");
        s.refresh(plugins, false);
        longest = longest.max(at.elapsed().as_secs_f64() * 1000.0);
        // The frames while the checks run: each one only asks whether they are done.
        while s.checking() {
            waited += 1;
            let at = Instant::now();
            s.refresh(plugins, false);
            longest = longest.max(at.elapsed().as_secs_f64() * 1000.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    assert!(!checks_on_worker || waited > 0, "the analysis never ran beside the window");
    assert!(!s.checking() && s.analysis_current(), "the last frame shows the analysis of the project");
    longest
}

/// The grouping of the Devices navigator today, on every frame: the tags whose tag or further designations
/// hold `text`, grouped by structure.
fn today(prj: &Project, idx: &Index, text: &str) -> usize {
    let holds = |t: &String| t.to_lowercase().contains(text) || openecraft_core::structure::further_designations(prj, t).iter().any(|d| d.to_lowercase().contains(text));
    let groups = device_groups_in(prj, idx.sorted_tags().into_iter().filter(|t| holds(t)));
    structure_tree(prj, groups).len()
}

/// The device view of roadmap 2.41 on the structured benchmark project: opened (index, rows and tree), after an edit of
/// one symbol (the index patched and the rows of that page's devices evaluated) and on a keystroke in its filter (no
/// row evaluated), each beside the grouping of today's navigator.
fn view_budgets(pages: usize, size: usize, runs: impl Fn(usize) -> usize) -> bool {
    let prj = structured_bench_project(pages, BENCH_SEED);
    let plugins = Plugins::new(Vec::<String>::new());
    let name = "devices_by_structure";
    let def = plugins.view_of(&prj, name).expect("shipped view");
    let params = ViewParams::default();
    let mut ok = report(pages, size, &VIEW_OPEN, median_ms(runs(3), || {
        let idx = Index::build(&prj);
        let rows = openecraft_view::rows(&prj, &idx, &def).expect("rows");
        assert!(openecraft_view::tree(&prj, &def, &rows, &params).expect("tree").count > 0);
    }));
    let idx = Index::build(&prj);
    report(pages, size, &VIEW_OPEN_TODAY, median_ms(runs(3), || assert!(today(&prj, &idx, "") > 0)));

    let mut s = Session::new(prj, None);
    s.view(&plugins, name, &params).expect("view");
    let page = pages / 2;
    let sym = s.prj.pages[page].symbols[3].id;
    let on_page = s.prj.pages[page].symbols.iter().filter(|x| !x.tag.is_empty()).count();
    let mut times = Vec::new();
    for k in 0..runs(9) {
        let op = Op::Typed(TypedOp::set(&s.prj, sym, PropRef::SymbolPos, Value::Pos(P { x: 50.0 + 2.0 * k as f32, y: 7.0 })).expect("symbol"));
        s.edit_ops(openecraft_core::engine::Origin::default(), "move", vec![op]).expect("op");
        let evaluated = s.views_evaluated();
        let at = Instant::now();
        s.view(&plugins, name, &params).expect("view");
        times.push(at.elapsed().as_secs_f64() * 1000.0);
        assert!(s.views_evaluated() - evaluated <= on_page, "an edit of one page evaluates only its devices");
    }
    ok &= report(pages, size, &VIEW_EDIT, median(times));

    let (mut k, evaluated) = (0, s.views_evaluated());
    ok &= report(pages, size, &VIEW_FILTER, median_ms(9, || {
        k += 1;
        let typed = ViewParams { inputs: [("text".to_string(), format!("-k{k}"))].into(), area: None, current: None };
        s.view(&plugins, name, &typed).expect("view");
    }));
    assert_eq!(s.views_evaluated(), evaluated, "typing evaluates no row");
    report(pages, size, &VIEW_FILTER_TODAY, median_ms(9, || {
        k += 1;
        today(&s.prj, &s.index, &format!("-k{k}"));
    }));
    ok
}

/// A project of [`REIMPORT_ROWS`] devices, each with a foreign key of the system `erp`, and its device list from that
/// system with a new description for every device and a tenth more new devices: imported again as `import_into` applies
/// it (proposed, applied to a copy, the ops of the difference applied to the project), and the device list written.
fn reimport_budgets() -> bool {
    let n = REIMPORT_ROWS;
    let mut prj = Project { pages: Vec::new(), ..Default::default() };
    for i in 0..n {
        prj.devices.insert(format!("-K{i}"), DeviceData { description: format!("Contactor {i}"), ..Default::default() });
    }
    prj.sync_device_ids();
    for i in 0..n {
        let id = prj.device_id(&format!("-K{i}")).expect("id");
        prj.foreign_keys.put("erp", &format!("E{i}"), Some(id));
    }
    let csv: String = std::iter::once("tag;id;description\n".to_string()).chain((0..n + n / 10).map(|i| format!("-K{i};E{i};Changed {i}\n"))).collect();
    let ms = median_ms(3, || {
        let incoming = interchange::device_csv(&csv, "erp").expect("device list");
        let proposal = interchange::propose(&prj, &incoming).expect("proposal");
        assert_eq!((proposal.count(interchange::Action::Change), proposal.count(interchange::Action::Add)), (n, n / 10));
        let mut next = prj.clone();
        interchange::apply(&mut next, &proposal);
        let mut out = prj.clone();
        for op in openecraft_core::engine::diff(&prj, &next) {
            Op::Typed(op).apply(&mut out).expect("op");
        }
        assert_eq!(out.foreign_keys.of_system("erp").count(), n + n / 10);
    });
    let mut ok = report_on("    keys", 0, &REIMPORT, ms);
    ok &= report_on("    keys", 0, &EXPORT_KEYS, median_ms(3, || assert!(interchange::device_list_csv(&prj, "erp").len() > n)));
    ok
}

/// [`BLOCK_ROWS`] devices with a block property each that reads the device's code and a value of the project
/// (roadmap 2.7 PR 7): every value computed, then brought up to date by `BlockValues` after an edit of one code
/// (one value computed again) and after an edit of the project's value (all of them), each time all asked for; the
/// budget of speed.md is the edit of the project's value with only the values of a page asked for.
fn block_budgets() -> bool {
    use openecraft_core::block_format::queries::BlockValues;
    use openecraft_core::properties::{define, set, FormatDef, Group, Object, ObjectClass, PropDef};
    let user = |key: &str, class| PropDef { key: key.into(), name: key.into(), class, group: Group::User, ..Default::default() };
    let mut prj = Project { pages: Vec::new(), ..Default::default() };
    define(&mut prj, user("user.code", ObjectClass::Device)).expect("define");
    define(&mut prj, user("user.prefix", ObjectClass::Project)).expect("define");
    let format = FormatDef { text: "project.user.prefix & \"-\" & user.code".into(), ..Default::default() };
    define(&mut prj, PropDef { format, ..user("user.label", ObjectClass::Device) }).expect("define");
    let objects: Vec<Object> = (0..BLOCK_ROWS).map(|i| Object::Device(format!("-K{i}"))).collect();
    for (i, o) in objects.iter().enumerate() {
        prj.devices.insert(format!("-K{i}"), DeviceData::default());
        set(&mut prj, o, "user.code", &format!("C{i}")).expect("code");
    }
    let mut values = BlockValues::new();
    let all = |values: &mut BlockValues, prj: &Project| objects.iter().map(|o| values.get(prj, o, "user.label").len()).sum::<usize>();
    let mut ok = report_on("    block", 0, &BLOCK_FULL, median_ms(3, || {
        let mut fresh = BlockValues::new();
        assert!(all(&mut fresh, &prj) > BLOCK_ROWS);
    }));
    values.sync(&prj);
    all(&mut values, &prj);
    let mut n = 0;
    ok &= report_on("    block", 0, &BLOCK_ONE, median_ms(5, || {
        n += 1;
        set(&mut prj, &Object::Device("-K7".into()), "user.code", &format!("N{n}")).expect("code");
        let before = values.computed();
        values.sync(&prj);
        all(&mut values, &prj);
        assert_eq!(values.computed(), before + 1);
    }));
    ok &= report_on("    block", 0, &BLOCK_PAGE, median_ms(5, || {
        n += 1;
        set(&mut prj, &Object::Project, "user.prefix", &format!("P{n}")).expect("prefix");
        let before = values.computed();
        values.sync(&prj);
        let shown: usize = objects[..BLOCK_PAGE_ROWS].iter().map(|o| values.get(&prj, o, "user.label").len()).sum();
        assert!(shown > BLOCK_PAGE_ROWS);
        assert_eq!(values.computed(), before + BLOCK_PAGE_ROWS);
    }));
    ok &= report_on("    block", 0, &BLOCK_ALL, median_ms(3, || {
        n += 1;
        set(&mut prj, &Object::Project, "user.prefix", &format!("P{n}")).expect("prefix");
        let before = values.computed();
        values.sync(&prj);
        all(&mut values, &prj);
        assert_eq!(values.computed(), before + BLOCK_ROWS);
    }));
    ok & block_table_budgets()
}

/// The devices table of the tables pane drawn again (roadmap 2.7 PR 7b) on the benchmark project of 500 pages with a block
/// property column that reads the device's code and a value of the project: every value computed as before
/// (`tables::rows_in`) and read through the session (`tables::rows_with`), measured in turns; then after an edit
/// of one device's code (one value computed again).
fn block_table_budgets() -> bool {
    use openecraft_core::properties::{define, set, FormatDef, Group, Object, ObjectClass, PropDef};
    use openecraft_core::tables::{self, TableKind};
    let user = |key: &str, class| PropDef { key: key.into(), name: key.into(), class, group: Group::User, ..Default::default() };
    let mut prj = bench_project(SCALING_SIZES[0], BENCH_SEED);
    define(&mut prj, user("user.code", ObjectClass::Device)).expect("define");
    define(&mut prj, user("user.prefix", ObjectClass::Project)).expect("define");
    let format = FormatDef { text: "project.user.prefix & \"-\" & user.code".into(), ..Default::default() };
    define(&mut prj, PropDef { format, ..user("user.label", ObjectClass::Device) }).expect("define");
    let tags = prj.all_tags();
    for (i, tag) in tags.iter().enumerate() {
        set(&mut prj, &Object::Device(tag.clone()), "user.code", &format!("C{i}")).expect("code");
    }
    let mut s = Session::new(prj, None);
    let units = Default::default();
    let plain = |s: &Session| tables::rows_in(&s.prj, &s.analysis.netlist, &s.analysis.open, TableKind::Devices, &units);
    let kept = |s: &Session| {
        let values = s.values();
        tables::rows_with(&s.prj, &|o, k| values.get(o, k), &s.analysis.netlist, &s.analysis.open, TableKind::Devices, &units)
    };
    assert_eq!(kept(&s), plain(&s));
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for _ in 0..7 {
        a.push(median_ms(1, || assert!(!plain(&s).is_empty())));
        b.push(median_ms(1, || assert!(!kept(&s).is_empty())));
    }
    println!("    devices table: {} devices", tags.len());
    let mut ok = report_on("    block", 0, &BLOCK_TABLE_PLAIN, median(a));
    ok &= report_on("    block", 0, &BLOCK_TABLE, median(b));
    let mut n = 0;
    let first = Object::Device(tags[0].clone());
    let mut drawn = Vec::new();
    for _ in 0..5 {
        n += 1;
        let mut after: Project = (*s.prj).clone();
        set(&mut after, &first, "user.code", &format!("N{n}")).expect("code");
        let ops = openecraft_core::engine::diff(&s.prj, &after).into_iter().map(Op::Typed).collect();
        s.edit_ops(openecraft_core::engine::Origin::default(), "set_property", ops).expect("edit");
        let before = s.block_values_computed();
        drawn.push(median_ms(1, || assert!(!kept(&s).is_empty())));
        assert_eq!(s.block_values_computed(), before + 1);
    }
    ok & report_on("    block", 0, &BLOCK_TABLE_EDIT, median(drawn))
}

/// The sizes of [`own_edit_budgets`]: four times the pages.
const SCALING_SIZES: [usize; 2] = [500, 2000];

/// The time of an own edit as the editor makes it (one symbol moved by a typed op and committed with its fixups by the
/// session, without the analysis after it) on the benchmark project of `pages` pages.
fn own_edit_ms(pages: usize) -> f64 {
    let mut s = Session::new(bench_project(pages, BENCH_SEED), None);
    let sym = s.prj.pages[10..].iter().find(|pg| !pg.symbols.is_empty()).expect("a page with symbols").symbols[0].id;
    let mut x = 0.0;
    median_ms(9, || {
        x += 2.0;
        let op = Op::Typed(TypedOp::set(&s.prj, sym, PropRef::SymbolPos, Value::Pos(P { x, y: 7.0 })).expect("symbol"));
        s.edit_ops(openecraft_core::engine::Origin::default(), "move", vec![op]).expect("op");
    })
}

/// The own edit on 500 pages and, with `scaling`, on 2,000 pages too: tracked changes (roadmap 1.2) make it cost about
/// the same on both, where a walk of the project would cost four times as much on the larger one, which fails.
fn own_edit_budgets(scaling: bool) -> bool {
    let small = own_edit_ms(SCALING_SIZES[0]);
    let mut ok = report(SCALING_SIZES[0], 0, &OWN_EDIT, small);
    if !scaling {
        return ok;
    }
    let large = own_edit_ms(SCALING_SIZES[1]);
    ok &= report(SCALING_SIZES[1], 1, &OWN_EDIT, large);
    let growth = large / small.max(1e-6);
    let judged = large >= OWN_EDIT_GROWTH_FLOOR_MS;
    let note = if !judged { "not judged" } else if growth > OWN_EDIT_GROWTH { "OVER LIMIT" } else { "ok" };
    println!("{}x the pages  own edit {growth:.2}x the time   CI limit {OWN_EDIT_GROWTH:.1}x (4.0: in proportion to the project)   {note}", SCALING_SIZES[1] / SCALING_SIZES[0]);
    ok && !(judged && growth > OWN_EDIT_GROWTH)
}

fn main() {
    let arg = std::env::args().skip(1).find(|a| !a.starts_with('-')).unwrap_or_default();
    let sizes: Vec<(usize, usize)> = BENCH_SIZES.iter().copied().enumerate().filter(|(_, n)| arg == "all" || arg.is_empty() && *n == BENCH_SIZES[0] || arg == n.to_string()).collect();
    if arg == "block" {
        std::process::exit(if block_budgets() { 0 } else { 1 });
    }
    if sizes.is_empty() && arg != "scaling" {
        eprintln!("unknown size '{arg}': all, scaling, block, {:?}", BENCH_SIZES);
        std::process::exit(2);
    }
    // The 2,000-page project runs nightly (D-R8): with `all`, or alone with `scaling`.
    let mut ok = own_edit_budgets(arg == "all" || arg == "scaling");
    ok &= reimport_budgets();
    ok &= block_budgets();
    for (size, pages) in sizes {
        // The large project takes minutes per run: one run each, the small ones a median.
        let runs = |n: usize| if pages > 2000 { 1 } else { n };
        let mut prj = bench_project(pages, BENCH_SEED);
        let json = prj.to_json();
        ok &= report(pages, size, &OPEN, median_ms(runs(3), || drop(Analysis::build(&Project::from_json(&json).expect("project")))));
        ok &= folder_budgets(pages, size, runs(3), &prj);

        // After every edit the ids of the devices and of the structure levels are synced: a project that is current must cost little.
        prj.sync_device_ids();
        ok &= report(pages, size, &SYNC, median_ms(runs(5), || prj.sync_device_ids()));
        ok &= report(pages, size, &SYNC_STRUCTURE, median_ms(runs(5), || prj.sync_structure_ids()));

        let mut cache = QueryDb::default();
        let mut an = cache.analyse(&prj);
        let (page, mut moved) = (pages / 2, 0.0);
        ok &= report(pages, size, &EDIT, median_ms(runs(5), || {
            moved += 2.0;
            prj.pages[page].symbols[3].pos.x += moved;
            // The way the session refreshes after an edit: the routing of the state before stands in.
            an = cache.analyse_kept(&prj, &an.routing);
        }));

        // The editor: the structure of an edit (netlists, wiring, index, panels) and then its checks run on a worker;
        // the frame of the edit only copies the project and the queries, the frames after it ask whether the
        // jobs are done and the frame that adopts the structure swaps it in. Without a runner `refresh` builds
        // and checks in the frame. The longest frame of either is the time the window is blocked.
        let plugins = Plugins::new(Vec::<String>::new());
        let mut session = Session::new(prj.clone(), None);
        session.wait_opened(&plugins);
        ok &= report(pages, size, &SNAPSHOT, median_ms(runs(5), || drop((session.prj.clone(), session.queries().clone(), session.analysis.routing.clone()))));
        ok &= report(pages, size, &EDIT_FRAME_WORKER, longest_frame(&mut session, &plugins, runs(5), true));
        ok &= report(pages, size, &EDIT_FRAME_INLINE, longest_frame(&mut session, &plugins, runs(3), false));
        drop(session);

        // What the history costs to commit one small edit of one symbol, apart from the analysis: the edit names its page
        // (`set_known`), or the whole project is compared as for a write that names nothing.
        let sym = prj.pages[page].symbols[3].id;
        let mut h = History::new(&prj);
        let mut commit = |known: bool| {
            moved += 2.0;
            let op = Op::Typed(TypedOp::set(&prj, sym, PropRef::SymbolPos, Value::Pos(P { x: moved, y: 7.0 })).expect("symbol"));
            op.apply(&mut prj).expect("op");
            h.set_known(known);
            assert!(h.track_ops(&prj, vec![op], "move"));
        };
        ok &= report(pages, size, &COMMIT, median_ms(runs(9), || commit(true)));
        ok &= report(pages, size, &COMMIT_WHOLE, median_ms(runs(5), || commit(false)));

        let opts = Opts::default();
        let mut n = 0;
        ok &= report(pages, size, &PAGE, median_ms(9, || {
            let mut d = Count::default();
            draw_page(&mut d, &prj, &an.index, &an, page, &opts);
            n = d.0;
        }));
        assert!(n > 100, "the page drew {n} elements");

        // Another page each run, none drawn before: what a click in the navigator costs.
        let mut next = 0;
        ok &= report(pages, size, &SWITCH, median_ms(9, || {
            next += 7;
            draw_page(&mut Count::default(), &prj, &an.index, &an, (page + next) % pages, &opts);
        }));

        // A custom value on every symbol: what the server sync compares on every change.
        let def = openecraft_core::properties::PropDef { key: "user.bench".into(), name: "Bench".into(), class: openecraft_core::properties::ObjectClass::Function, ..Default::default() };
        openecraft_core::properties::define(&mut prj, def).expect("define");
        let prop = openecraft_core::properties::all_defs(&prj).find(|d| d.key == "user.bench").expect("defined").id;
        let ids: Vec<u64> = prj.pages.iter().flat_map(|p| p.symbols.iter().map(|s| s.id)).collect();
        for id in &ids {
            prj.property_rows.set(*id, prop, 0, Some(PropValue::Text("x".into())));
        }
        let mut other = prj.clone();
        other.property_rows.set(ids[ids.len() / 2], prop, 0, Some(PropValue::Text("y".into())));
        ok &= report(pages, size, &COLLAB, median_ms(runs(5), || assert_eq!(openecraft_core::collab::changes(&prj, &other).len(), 1)));

        ok &= report(pages, size, &CHECKS, median_ms(runs(3), || drop(openecraft_analysis::checks::run_builtin(&prj, &an))));
        ok &= view_budgets(pages, size, runs);
    }
    if !ok {
        eprintln!("speed budget exceeded");
        std::process::exit(1);
    }
}
