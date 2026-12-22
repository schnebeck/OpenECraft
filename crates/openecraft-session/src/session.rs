//! The open project and what the editor derives from it: undo history, analysis,
//! device index, saved state and file name. No UI code, so the rules (dirty, first
//! page, when the analysis is rebuilt) are unit tested; `App` adds the windows.

use openecraft_core::store::split_folder::Tracked;
use openecraft_core::store::journal::{self, Journal};
use openecraft_core::store::parts_index::{Narrowing, PartsIndex};
use openecraft_core::fsys::Fs;
use openecraft_core::store::history::Writer;
use openecraft_core::store::{cache, fold, layout, replay, ProjectFolderStore, ProjectStore};
use openecraft_core::engine::replay::Conflict;
use openecraft_api::{Check, Plugins, Report, ReportList, Told};
use openecraft_core::analysis::{self, Analysis, QueryDb, Issue, Progress, Step};
use openecraft_core::engine::{EngineError, Object, Op, TypedOp};
use openecraft_core::history::History;
use openecraft_core::model::page_graphics::GraphicsSource;
use openecraft_core::index::Index;
use openecraft_core::ext::CheckQueries;
use openecraft_core::model::{Page, PageGraphics, PageKind, Project, ReportId};
use openecraft_core::table::Table;
use openecraft_core::working_copy;
use crate::copies::{self, CopyNotice};
use std::collections::{BTreeSet, HashMap, HashSet};
use crate::shape;
use openecraft_jobs::{Ctx, Outcome, Runner, Slots};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Whether the project folder may be written in the newest file format when it is in an older one
/// on the disk ([`Session::raised_from`]).
#[derive(Default)]
struct Raise {
    agreed: bool,
    /// The folds wait for the answer; a new transaction looks again.
    held: bool,
    /// The question is to be asked ([`Session::take_raise`]).
    ask: bool,
    /// It was asked: not again for every edit after Cancel.
    told: bool,
}

/// The open project: readable through `Deref`, written only by typed ops ([`Session::apply_ops`],
/// a command, the history). A field of its own, so that a borrow of it leaves the rest of the
/// session (page, analysis, probe) free. It counts the writes, so that a frame without
/// one compares nothing (roadmap 1.2).
pub struct Prj {
    project: Project,
    writes: u64,
    /// Typed ops applied to the project since the last commit: one transaction, whatever
    /// number of frames a drag took ([`Session::apply_ops`]).
    open: Vec<Op>,
    generation: u64,
}

/// So many graphics files read let go the drawings of the pages not shown last, not sooner
/// than [`DRAWINGS_PAUSE_MS`] after the last time: what reads every page again and again does not
/// read the files each time.
const DRAWINGS_READ: usize = 100;
const DRAWINGS_PAUSE_MS: u64 = 60_000;

/// The last [`Prj::generation`] given out: every state of every open project has its own.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The reports beyond the built-in ones (a plugin's, a definition of the project) the window asks for by itself once
/// an analysis is shown: those of the report blocks that follow the project, of the page shown and the `wanted` ones.
fn plugin_reports_drawn(prj: &Project, page: usize, wanted: &[ReportId]) -> Vec<ReportId> {
    let shown = prj.pages.get(page).filter(|p| p.report.as_ref().is_none_or(|r| r.frozen.is_none())).and_then(|p| match p.kind {
        PageKind::Report(kind) => Some(kind),
        _ => None,
    });
    let following = prj.report_blocks.iter().filter(|b| b.auto).map(|b| b.kind);
    following.chain(shown).chain(wanted.iter().copied()).filter(|kind| kind.builtin().is_none()).collect()
}

/// Makes the tables of `kinds` on the thread of the build, since a plugin may take its time: the reports of `analysis`
/// then give them at once, for as long as it is shown. They are made outside the queries, which the window asks for
/// other tables meanwhile; the table of one that declares its reads is then kept by them over edits
/// ([`Analysis::make_report`]).
fn make_tables(analysis: &mut Analysis, prj: &Project, kinds: &[ReportId], cancelled: impl Fn() -> bool) {
    let mut reports = analysis.reports().to_vec();
    for kind in kinds.iter().take_while(|_| !cancelled()) {
        let Some(r) = reports.iter_mut().find(|r| r.name == kind.as_str() && r.reads.is_none()) else { continue };
        let table = openecraft_core::frame::with_column_offsets(prj, || (r.run)(prj, analysis)).unwrap_or_default();
        r.run = Arc::new(move |_: &Project, _: &Analysis| Ok(table.clone()));
    }
    analysis.set_reports(reports);
    for kind in kinds.iter().take_while(|_| !cancelled()) {
        analysis.make_report(prj, *kind);
    }
}

fn next_generation() -> u64 {
    GENERATION.fetch_add(1, Ordering::Relaxed) + 1
}

impl std::ops::Deref for Prj {
    type Target = Project;
    fn deref(&self) -> &Project {
        &self.project
    }
}

impl std::fmt::Debug for Prj {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.project.fmt(f)
    }
}

impl PartialEq<Project> for Prj {
    fn eq(&self, other: &Project) -> bool {
        self.project == *other
    }
}

impl Prj {
    fn new(project: Project, writes: u64) -> Prj {
        Prj { project, writes, open: Vec::new(), generation: next_generation() }
    }

    /// A number that changes with every change of the project, by any route (edits, undo, redo, the
    /// states of a server, another project): a view that keeps a copy of the project between frames
    /// knows by it that the copy is still the project.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    fn changed(&mut self) {
        self.generation = next_generation();
    }

    /// How many times the project was written (typed ops).
    pub fn writes(&self) -> u64 {
        self.writes
    }

    /// Drops the loaded drawings of the pages on disk for which `keep` is false
    /// (`Project::unload_graphics`): no change of the project, which stays equal.
    pub fn unload_graphics(&mut self, of: &Arc<dyn GraphicsSource>, keep: impl Fn(u64) -> bool) -> usize {
        self.project.unload_graphics(of, keep)
    }

    /// Puts the drawings held in memory on disk where `binder` names a file that holds them
    /// (`Project::bind_graphics`): no change of the project, which stays equal.
    pub fn bind_graphics(&mut self, binder: &openecraft_core::model::page_graphics::Binder<'_>) -> usize {
        self.project.bind_graphics(binder)
    }

    /// Tries the graphics file of a page that could not be read again (`Page::retry_graphics`): no
    /// change of the project, but a copy a view keeps holds the error.
    fn retry_graphics(&mut self, page: u64) -> bool {
        let retried = self.project.retry_graphics(page);
        if retried {
            self.changed();
        }
        retried
    }

    /// Adds `op`, applied to the project already, to the open ones; setting a property or a field or replacing an
    /// object twice (every frame of a drag, every keystroke) leaves one op.
    fn open_op(&mut self, op: Op) {
        let open = &mut self.open;
        if let Op::Typed(TypedOp::SetField { before: field, after }) = &op {
            let found = open.iter().rposition(|o| !matches!(o, Op::Typed(TypedOp::SetField { .. }))).map_or(0, |i| i + 1);
            let same = open[found..].iter().rposition(|o| matches!(o, Op::Typed(TypedOp::SetField { before: x, .. }) if x.name() == field.name()));
            if let Some(i) = same {
                let Op::Typed(TypedOp::SetField { before, after: now }) = &mut open[found + i] else { return };
                *now = after.clone();
                if before.same(now) {
                    open.remove(found + i);
                }
                return;
            }
        }
        // An object replaced whole every frame (typing into a field with no property): one op per object.
        // Not a page: its update holds its objects, so neither moves past an update of the other.
        let replaced = |o: &Op| match o {
            Op::Typed(TypedOp::Update { object, page, after, .. }) if !matches!(after, Object::Page(_)) => Some((*object, *page)),
            _ => None,
        };
        if let (Some(key), Op::Typed(TypedOp::Update { after, .. })) = (replaced(&op), &op) {
            let found = open.iter().rposition(|o| replaced(o).is_none()).map_or(0, |i| i + 1);
            let same = open[found..].iter().position(|o| replaced(o) == Some(key));
            if let Some(i) = same {
                let Op::Typed(TypedOp::Update { before, after: now, .. }) = &mut open[found + i] else { return };
                *now = after.clone();
                if before == now {
                    open.remove(found + i);
                }
                return;
            }
        }
        // shortcut: scans back over the open property ops, upgrade to an index when a drag of thousands of objects shows in a profile.
        if let Op::Typed(TypedOp::SetProp { object, prop, after, .. }) = &op {
            let found = open.iter().rposition(|o| !matches!(o, Op::Typed(TypedOp::SetProp { .. }))).map_or(0, |i| i + 1);
            let same = open[found..].iter().position(|o| matches!(o, Op::Typed(TypedOp::SetProp { object: x, prop: y, .. }) if x == object && y == prop));
            if let Some(i) = same {
                let Op::Typed(TypedOp::SetProp { before, after: now, .. }) = &mut open[found + i] else { return };
                *now = after.clone();
                if before == now {
                    open.remove(found + i);
                }
                return;
            }
        }
        open.push(op);
    }
}

/// The copy of the project a view drawn every frame keeps while a gesture goes on
/// (`engine::CopyOnWrite::with_copy`), so that a frame of a drag copies nothing: it is given back only
/// while the project has not changed since ([`Prj::generation`]).
#[derive(Default)]
pub struct HeldCopy(Option<(u64, Box<Project>)>);

impl HeldCopy {
    /// The copy kept, if `prj` is still the project it is a copy of.
    pub fn take(&mut self, prj: &Prj) -> Option<Box<Project>> {
        self.0.take().filter(|(generation, _)| *generation == prj.generation()).map(|(_, copy)| copy)
    }

    /// Keeps `copy`, equal to `prj` now (its ops applied), for the next frame.
    pub fn keep(&mut self, prj: &Prj, copy: Option<Box<Project>>) {
        self.0 = copy.map(|copy| (prj.generation(), copy));
    }
}

pub struct Session {
    pub prj: Prj,
    /// Index of the page shown.
    pub page: usize,
    /// The pages shown last, whose drawings stay loaded ([`Session::refresh`]).
    shown_pages: openecraft_core::model::RecentPages,
    /// The pages shown beside the page worked in ([`Session::show_also`]).
    shown_also: Vec<u64>,
    pub history: History,
    pub analysis: Analysis,
    /// Page scans of the last analysis: only changed pages are scanned again.
    cache: QueryDb,
    /// The history revision whose change sets the analysis has taken
    /// ([`Session::analysis_outdated`]).
    analysis_rev: u64,
    /// The history revision the queries of `cache` hold the project of; none: they hold
    /// another project or none (the next build compares everything).
    cache_rev: Option<u64>,
    /// The next `refresh` builds the analysis whatever changed ([`Session::invalidate`]).
    stale: bool,
    analysis_lang: openecraft_i18n::Lang,
    /// Device index; while an edit is in progress it follows every frame.
    pub index: Index,
    /// The query database the index is built by: only pages that changed are read again.
    index_db: openecraft_core::index::IndexDb,
    /// The revision and the count of writes the index was built at.
    index_rev: u64,
    /// The values of the block properties kept between edits.
    block_values: std::cell::RefCell<openecraft_core::block_format::queries::BlockValues>,
    /// The generation of the project and the stamp of the settings of this computer the block
    /// values were synced at.
    block_values_gen: std::cell::Cell<Option<(u64, u64)>>,
    /// The views asked for, kept to be updated when asked again ([`Session::view`]).
    views: crate::views::Views,
    /// What the event handlers of the plugins were last told of.
    told: Told,
    /// The event handlers running beside the window, one round at a time under the one key `()`: their errors.
    telling: Slots<(), Vec<String>>,
    index_writes: Option<u64>,
    /// The count of writes at the last commit: a commit without a write since compares nothing.
    committed_writes: u64,
    /// The revision a commit left with the ids of the devices synced: a move of symbols after it syncs nothing.
    ids_synced_rev: Option<u64>,
    /// History state of the last save; none: the project differs from every file.
    saved: Option<u64>,
    /// File the project was opened from or saved to.
    pub file_name: Option<String>,
    /// The files of a split project as they were when it was opened or last saved:
    /// a save writes what differs from them and leaves what another program changed.
    pub tracked: Option<Tracked>,
    /// A working copy of a project folder or split project: what the computer's record
    /// keys it by, and whether its client number was registered when it was opened, so
    /// that the first write of the folder holds the client file
    /// ([`openecraft_core::working_copy`]).
    working: Option<(String, bool)>,
    /// Whether the project folder looks like a copy made by hand: the editor offers a new
    /// project ID.
    copies: CopyNotice,
    /// A project folder (`.oecproj`) is saved per operation: the project as the folder
    /// holds it, which every committed change is written against ([`Session::commit`]).
    /// None: the project has no folder (Save writes it).
    stored: Option<Project>,
    /// The file system of the project file (`file_name`); none: the computer's disk. A project
    /// folder on the browser's private file system is opened, saved and journaled on its mirror.
    fs: Option<Fs>,
    /// The history state of the last fold into the folder and the mark of its changes
    /// (`FileSystem::barrier`) while the file system has not confirmed them: the project counts as
    /// saved once it did ([`Session::poll_disk`]).
    unconfirmed: Option<(u64, u64)>,
    /// The file system could not make a change of the folder and takes no more: nothing is
    /// folded, and the project stays unsaved until it is saved elsewhere.
    lost: bool,
    /// The drawings of the pages of the folder of `stored` (plan 3.27, section 6): the only ones
    /// the pages shown last let go ([`Session::refresh`]); its files another program changed
    /// are noted once ([`Session::take_notes`]).
    drawings: Option<Arc<layout::FolderGraphics>>,
    drawings_changed: Vec<String>,
    /// The graphics files read and the time (`clock`) when drawings were last let go.
    drawings_dropped: (usize, u64),
    /// How many writes to the folder had succeeded when the drawings in memory were last
    /// compared with its files ([`Session::bind_drawings`]): only a write makes another match.
    bound_writes: Option<u64>,
    /// The files of the folder were compared with `stored` since it was attached: they are of this
    /// layout and format and name the rows it has (`ProjectStore::pages_stale`; otherwise the first
    /// write writes every file); until then the first write checks.
    stored_checked: bool,
    /// The manifest of the folder `stored` is the project of.
    stored_at: Option<std::path::PathBuf>,
    /// The history revision `stored` holds: the next fold writes the files of what changed
    /// since ([`History::changes_since`]); none: it compares the whole project.
    folded_rev: Option<u64>,
    /// The operation journal of the folder (plan 3.26): every committed transaction is a line
    /// of it at once, and the files follow in a fold ([`Session::fold_now`]). None: no folder,
    /// or a journal that could not be opened (then every commit folds at once).
    journal: Option<Journal>,
    /// The number of the last entry of the history's log handed to the journal.
    journaled: u64,
    /// The segments of the journal of other sessions replayed on opening the folder: they go
    /// once a fold holds their lines ([`replay::drop_replayed`]).
    replayed: Vec<String>,
    /// The number of the journal at the last fold: its later lines are not in the files.
    folded_line: u64,
    /// The user discards what the folder lacks ([`Session::discard_unfolded`]).
    discarded: bool,
    /// The changes of the replay the project kept its own values for, with the ops that take
    /// the journal's ([`Session::take_replayed`]).
    replay_conflicts: Vec<Conflict>,
    /// What the replay did, to show once ([`Session::take_notes`]).
    replay_notes: Vec<String>,
    /// When the first transaction the files lack and the last transaction were committed
    /// (milliseconds of `clock`).
    unfolded_since: Option<u64>,
    last_edit: u64,
    fold_times: FoldTimes,
    /// After a failed fold: when it is tried again (0: at the next commit, a new transaction
    /// came) and how many failed in a row. The error is shown once per transaction.
    fold_retry: Option<(u64, u32)>,
    /// Milliseconds since 1970 (`openecraft_core::uuid::now_ms`; tests set their own).
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
    /// How many times the project was written to its folder ([`Session::store_writes`]).
    store_writes: u64,
    /// Whether the folder may be written in the newest file format.
    raise: Raise,
    save_error: Option<String>,
    /// Files of the folder another program changed that a write would have replaced.
    store_foreign: usize,
    /// When the open cache of the folder was last handed over (milliseconds of
    /// `uuid::now_ms`): after a commit at most once a minute.
    cache_written: Option<u64>,
    /// The folder a commit wrote since its open cache was last handed over: its write is
    /// handed over by a later commit, when the project goes to another file or is closed,
    /// or at the close; with the file name of the folder.
    cache_due: Option<(String, layout::CacheRefresh)>,
    /// Who writes the open cache of the folder: none, the writer of the process (tests: a
    /// held one).
    pub cache_writer: Option<cache::Writer>,
    /// The revision lines of the library items this session's writes of the project folder
    /// make (`store::history`): one writer per open project.
    pub writer: Writer,
    /// The project is new to the session (at its start or replaced) and has no analysis
    /// yet: the next one is built in the background (`opening`).
    replaced: bool,
    /// The analysis of the opened project being built on another thread.
    opening: Option<Opening>,
    /// Without threads: the build of `opening`, run by the first `refresh` after the
    /// loading screen was shown ([`Session::opening_shown`]).
    waiting: Option<Box<dyn FnOnce() + Send>>,
    /// The loading screen of `opening` was on screen: the build that stops the window
    /// (`waiting`) may run.
    shown: bool,
    /// The analysis of an opened project may be built on another thread.
    threaded: bool,
    /// Where the checks of an analysis run (the editor gives the runner of its threads,
    /// [`Session::set_runner`]); none: here, at once, as the command line and the tests
    /// have them.
    runner: Option<Runner>,
    /// The checks of the analysis shown, running beside the window under the one key `()`:
    /// the checks of a newer analysis cancel them.
    checking: Slots<(), Checked>,
    /// The structure of the project (netlists, wiring, index, panels) being built beside the window
    /// under the one key `()`: a newer revision cancels the build before.
    rebuilding: Slots<(), Option<Rebuilt>>,
    /// The revision and language `rebuilding` builds the analysis of.
    rebuilding_for: Option<(u64, openecraft_i18n::Lang)>,
    /// The routing of the analysis emptied because the shape of the project changed: the interim routing of the next build.
    kept_routing: Option<openecraft_core::routing3d::Routing>,
    /// The shape of the project the analysis shown was built for ([`shape::of`]); none: it is
    /// empty or not known, so that it is replaced by an empty one when the project changes.
    shown_shape: Option<u64>,
    /// The build beside the window failed: the next one runs here, where a failure shows.
    build_here: bool,
    /// The report tables computed beside the window ([`Session::report`]).
    reports: Mutex<Reports>,
    /// The 3D routing is searched elsewhere ([`Session::await_routing`]).
    awaiting: bool,
    /// The search elsewhere for the project opened ended: its analysis is built here.
    searched: bool,
    /// The 3D routing of an edited project being searched on another thread: the
    /// analysis after an edit takes it from the cache once it is there.
    routing: Option<Routed>,
    /// The search in the background failed: the next analysis searches here, where a
    /// failure shows. Also after a routing searched elsewhere was adopted: the next
    /// analysis takes it from the cache instead of searching.
    route_here: bool,
    /// Without threads the front end has the 3D routing after an edit searched
    /// elsewhere ([`Session::search_routing_elsewhere`]).
    elsewhere: bool,
    /// The history revision and language whose 3D routing is being searched
    /// elsewhere ([`Session::routing_asked`]).
    asked: Option<(u64, openecraft_i18n::Lang)>,
    /// Without threads the front end has the checks run in a worker
    /// ([`Session::check_elsewhere`]); false once the worker refused a job of this project.
    checks_elsewhere: bool,
    /// What the front end asked for last with [`Session::check_elsewhere`].
    checks_offered: bool,
    /// The worker refused a job of this project (it has other checks): its checks run here.
    checks_refused: bool,
    /// The checks of the plugins with a kind of message set to prevent errors (F15.2), taken at the last refresh: a commit
    /// that makes a new message of such a kind is refused ([`openecraft_api::prevent::prevented`]).
    prevent_checks: Vec<Check>,
    /// The history revision and language whose checks are to be sent to the worker
    /// ([`Session::check_request`]).
    checks_wanted: Option<(u64, openecraft_i18n::Lang)>,
    /// The job of the worker checking: its number, the history revision and the language.
    checks_asked: Option<(u64, u64, openecraft_i18n::Lang)>,
    /// The history revision and language whose checks were cancelled ([`Session::cancel_checks`]):
    /// a build of the same state (the routing came) does not send them again.
    checks_cancelled: Option<(u64, openecraft_i18n::Lang)>,
    /// The project was replaced since the last job for the worker ([`Session::checks_of_another_project`]).
    checks_replaced: bool,
    /// The history revision and language the issues shown were found for ([`Session::issues_current`]).
    issues_of: Option<(u64, openecraft_i18n::Lang)>,
    /// The issues ([`Session::issues_of`]) whose former keys were followed: each set is read once, not in every frame.
    keys_followed: Option<(u64, openecraft_i18n::Lang)>,
    /// The search index of the parts of the folder ([`Session::parts_index`]) at a history
    /// state of the project of a file; none inside without a folder or index.
    parts_index: Option<(u64, Option<String>, Option<Arc<PartsIndex>>)>,
    /// The narrowing of the parts by it ([`Session::parts_narrowing`]) at a history state.
    parts_narrowing: Option<(u64, Option<String>, Arc<Narrowing>)>,
    /// Devices that could not follow the structure box they were moved into (see
    /// `openecraft_core::structure_boxes::follow`), to be shown once.
    pub structure_kept: Vec<String>,
    /// Edits taken back, with their reason, to be shown once: they changed a protected object or device (roadmap 2.36),
    /// or their ops did not fit the committed project.
    pub refused: Vec<String>,
    /// The rights of the user on the project (roadmap 4.11): direct edits are checked against them when committed, as
    /// the commands of `Plugins` (which hold the same rights) are; the default allows everything.
    pub rights: openecraft_core::collab::Rights,
    /// The device probed in the views (schematic, layout, 3D, bill of materials, PLC).
    pub probe: openecraft_core::cross_select::probe::Probe,
    /// What the last look at the library folder saw ([`Session::poll_library`]).
    library_watch: openecraft_core::store::library_watch::Watch,
}

/// When the transactions of the journal are folded into the files of the project folder
/// (plan 3.26, decision 2): after `idle` without a commit, and after `longest` of commits
/// that keep coming; at once on Save, close and replacement ([`Session::fold_now`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoldTimes {
    pub idle: std::time::Duration,
    pub longest: std::time::Duration,
}

impl Default for FoldTimes {
    fn default() -> FoldTimes {
        FoldTimes { idle: std::time::Duration::from_secs(2), longest: std::time::Duration::from_secs(10) }
    }
}

/// The wait before a failed fold is tried again, doubled after each failure up to the most.
const FOLD_RETRY_MS: u64 = 1_000;
const FOLD_RETRY_MAX_MS: u64 = 30_000;

fn ms(time: std::time::Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

impl Drop for Session {
    /// Closing the project folds what its folder lacks.
    fn drop(&mut self) {
        self.leave_folder();
    }
}

/// An analysis built in the background for the history revision `rev` in the language
/// `lang`.
struct Opening {
    rev: u64,
    lang: openecraft_i18n::Lang,
    /// Built without the checks: the worker of the front end runs them
    /// ([`Session::check_elsewhere`]).
    checks_elsewhere: bool,
    /// Where the build is and, once it is done, its result.
    shared: Arc<Mutex<Built>>,
}

/// What the checks of an analysis found on another thread, for the history revision `rev`
/// in the language `lang`, with the results of the checks that declare what they read.
struct Checked {
    issues: Vec<Issue>,
    queries: CheckQueries,
    rev: u64,
    lang: openecraft_i18n::Lang,
}

/// The analysis a worker built beside the window for the history revision `rev` in the language
/// `lang`, with the queries it ran on and what the checks of it start from.
struct Rebuilt {
    analysis: Analysis,
    cache: QueryDb,
    rev: u64,
    lang: openecraft_i18n::Lang,
    /// The shape of the project it was built from ([`shape::of`]).
    shape: u64,
    /// The project, the queries and the routing of the state it was built from, for the checks.
    snapshot: Snapshot3,
    /// The tables of the reports the views showed ([`Session::report`]), made with it.
    tables: Vec<(ReportId, Arc<Table>)>,
}

/// What the checks of an analysis run on: the project, the queries as built and the routing.
type Snapshot3 = (Project, QueryDb, Option<openecraft_core::routing3d::Routing>);

/// The report tables a front end asked for: each with the analysis (its `id`) it was made for, the
/// reports it wants again with every analysis, the jobs making them and the ones that failed there.
#[derive(Default)]
struct Reports {
    tables: HashMap<ReportId, (u64, Arc<Table>)>,
    wanted: BTreeSet<ReportId>,
    jobs: Slots<ReportId, Option<Arc<Table>>>,
    /// The analysis (its `id`) each job runs for.
    running: HashMap<ReportId, u64>,
    failed: HashSet<(ReportId, u64)>,
    /// The reports a job found nothing to make for (the registry does not have them): not asked again for that analysis.
    absent: HashSet<(ReportId, u64)>,
}

/// Stops the build of the analysis at its next step (a panic that is not one: it carries no message).
struct Stopped;

/// The cache of a 3D routing searched in the background, once it is done (an error if
/// the search failed).
type Routed = Arc<Mutex<Option<Result<QueryDb, ()>>>>;

/// Where a build in the background starts.
const STARTED: Progress = Progress { step: Step::Netlists, done: 0, total: 0 };

/// Milliseconds between two writes of the open cache of a project folder after commits.
const CACHE_EVERY: u64 = 60_000;

struct Built {
    progress: Progress,
    result: Option<Result<(Analysis, QueryDb), ()>>,
}

/// For a split project: its files as they are now. (A project folder keeps what it
/// read itself, `ProjectFolder`.)
fn track(file_name: Option<&str>) -> Option<Tracked> {
    let index = std::path::Path::new(file_name.filter(|f| openecraft_core::store::split_folder::is_index(std::path::Path::new(f)))?);
    // The project was not read from the folder just now (it is restored, or came
    // from elsewhere): nothing is known of the files, so a save replaces none that
    // differs from the project. The app puts the stamps of the last run in place.
    Some(Tracked::unknown(index))
}

/// For a project folder or split project: its new objects get ids of this computer's
/// client number, apart from those of other copies of the folder.
/// `fs`: the file system of the folder, none for the computer's disk.
fn work(prj: &mut Project, file_name: Option<&str>, fs: Option<&Fs>) -> Option<(String, bool)> {
    let path = std::path::Path::new(file_name?);
    let key = match fs {
        Some(fs) => layout::project_key_in(fs, path),
        None => layout::project_key(path),
    }?;
    let registered = prj.work_here(&key);
    Some((key, registered))
}

/// For a project folder: replays the lines of its journal that its files lack over `prj`,
/// the project of the files (plan 3.26 PR 3), but those of a program that has the folder
/// open now ([`journal::is_live`]), which folds them itself. Gives the project of the files (normalised)
/// when the replay changed `prj`, and what it did; none when the journal holds nothing of
/// other sessions. A journal that cannot be read is left for the writer, which refuses it too.
fn replay_journal(fs: &Fs, file_name: Option<&str>, prj: &mut Project) -> Option<(Option<Project>, replay::Replayed)> {
    let manifest = std::path::Path::new(file_name?);
    let dir = manifest.parent().filter(|_| layout::is_manifest(manifest) && fs.is_file(manifest))?;
    let pending = replay::pending(&**fs, dir).ok()?;
    if pending.is_empty() {
        // Segments a fold held already, left by a program ended before it dropped them.
        return (!pending.segments().is_empty() || pending.has_live()).then(|| (None, pending.replay(prj, false)));
    }
    // The hash check: files changed since the last fold (a pull, another program) make it a replay over foreign changes.
    let foreign = ProjectFolderStore::open_in(fs, manifest).ok().and_then(|store| store.changed_since_fold()).is_none_or(|changed| !changed.is_empty());
    prj.normalize();
    let base = prj.clone();
    let replayed = pending.replay(prj, foreign);
    Some((replayed.report.changed().then_some(base), replayed))
}

impl Session {
    /// Opens `prj` (normalised) on its first schematic page; it counts as saved. Its
    /// analysis is built in the background like that of a project opened later (the
    /// project at the start of the app, restored from the last session). The normalisation
    /// and the working copy are written before the history starts: no step undoes them.
    pub fn new(mut prj: Project, file_name: Option<String>) -> Session {
        prj.normalize();
        openecraft_core::line::migrate(&mut prj);
        let tracked = track(file_name.as_deref());
        let working = work(&mut prj, file_name.as_deref(), None);
        let mut copies = CopyNotice::default();
        copies.check(file_name.as_deref().map(std::path::Path::new));
        let mut history = History::new(&prj);
        history.limit_by(openecraft_core::settings::undo_steps);
        let saved = Some(history.state());
        let page = first_schematic(&prj);
        let told = Told::at(&history);
        Session {
            shown_pages: Default::default(),
            shown_also: Vec::new(),
            prj: Prj::new(prj, 0),
            page,
            history,
            analysis: Analysis::default(),
            cache: QueryDb::default(),
            analysis_rev: 0,
            cache_rev: None,
            stale: false,
            analysis_lang: openecraft_i18n::lang(),
            index: Index::default(),
            index_db: Default::default(),
            index_rev: 0,
            block_values: Default::default(),
            block_values_gen: Default::default(),
            views: Default::default(),
            told,
            telling: Slots::default(),
            index_writes: None,
            committed_writes: 0,
            ids_synced_rev: None,
            saved,
            file_name,
            tracked,
            working,
            copies,
            stored: None,
            fs: None,
            unconfirmed: None,
            lost: false,
            drawings: None,
            drawings_changed: Vec::new(),
            drawings_dropped: (0, 0),
            stored_at: None,
            folded_rev: None,
            journal: None,
            journaled: 0,
            replayed: Vec::new(),
            folded_line: 0,
            discarded: false,
            replay_conflicts: Vec::new(),
            replay_notes: Vec::new(),
            unfolded_since: None,
            last_edit: 0,
            fold_times: FoldTimes::default(),
            fold_retry: None,
            clock: Box::new(openecraft_core::uuid::now_ms),
            store_writes: 0,
            bound_writes: None,
            raise: Raise::default(),
            stored_checked: false,
            save_error: None,
            store_foreign: 0,
            cache_written: None,
            cache_due: None,
            cache_writer: None,
            writer: editor_writer(),
            replaced: true,
            opening: None,
            waiting: None,
            shown: false,
            threaded: analysis::threads() >= 2,
            runner: None,
            checking: Slots::default(),
            rebuilding: Slots::default(),
            rebuilding_for: None,
            kept_routing: None,
            shown_shape: None,
            build_here: false,
            reports: Mutex::default(),
            awaiting: false,
            searched: false,
            routing: None,
            route_here: false,
            elsewhere: false,
            asked: None,
            checks_elsewhere: false,
            checks_offered: false,
            checks_refused: false,
            prevent_checks: Vec::new(),
            checks_wanted: None,
            checks_asked: None,
            checks_cancelled: None,
            checks_replaced: false,
            issues_of: None,
            keys_followed: None,
            parts_index: None,
            parts_narrowing: None,
            structure_kept: Vec::new(),
            refused: Vec::new(),
            rights: Default::default(),
            probe: Default::default(),
            library_watch: Default::default(),
        }
    }

    /// Replaces the project; the replacement counts as saved. Its history starts
    /// anew: undo must not bring back the project before (whose changes may have been
    /// discarded) under the file name of this one.
    /// `tracked`: the files of a split project as it was read (none: they are looked
    /// at now). As in [`Session::new`], the normalisation and the working copy are written
    /// before the history starts again.
    pub fn replace(&mut self, prj: Project, file_name: Option<String>, tracked: Option<Tracked>) {
        self.replace_in(None, prj, file_name, tracked);
    }

    /// [`Session::replace`] with a project file on the file system `fs` (none: the computer's
    /// disk): a project folder there is saved per operation on it ([`Session::attach_store`]).
    /// A file system of its own (the browser's private one) has no record of the computer's
    /// folders, so its folder is never told as a copy. The project before is folded into its
    /// folder first. A project folder replays the transactions of its journal that its files
    /// lack ([`replay`]): the next fold writes them.
    pub fn replace_in(&mut self, fs: Option<Fs>, mut prj: Project, file_name: Option<String>, tracked: Option<Tracked>) {
        // What the folder of the project before lacks goes there first. The same folder opened
        // again was read without it: it is read once more.
        let here = |fs: &Option<Fs>| fs.as_ref().map(|fs| fs.id());
        let same = file_name.is_some() && here(&self.fs) == here(&fs) && self.stored_at.as_deref() == file_name.as_deref().map(std::path::Path::new);
        if self.leave_folder() && same {
            if let Some(loaded) = self.stored_at.as_deref().and_then(|m| self.folder(m).and_then(|f| f.load()).ok()) {
                prj = loaded.project;
            }
        }
        let replayed = replay_journal(&fs.clone().unwrap_or_else(openecraft_core::fsys::native), file_name.as_deref(), &mut prj);
        prj.normalize();
        openecraft_core::line::migrate(&mut prj);
        self.fs = fs;
        let read = tracked.filter(|t| file_name.as_deref().is_some_and(|f| openecraft_core::store::split_folder::is_index(std::path::Path::new(f)) && t.is_for(std::path::Path::new(f))));
        self.tracked = read.or_else(|| track(file_name.as_deref()));
        self.working = work(&mut prj, file_name.as_deref(), self.fs.as_ref());
        // A write: the new project has a generation of its own, and the views that kept a copy drop it.
        self.prj = Prj::new(prj, self.prj.writes + 1);
        self.copies.check(file_name.as_deref().filter(|_| self.fs.is_none()).map(std::path::Path::new));
        self.file_name = file_name;
        // Another project: a writer of its own (the lines of the one before are written as it goes).
        let mut writer = editor_writer();
        if self.fs.is_some() {
            // Nothing may wait in the browser (`thread::sleep` panics there): a lock held is tried
            // again at the next fold.
            writer.wait = std::time::Duration::ZERO;
        }
        self.writer.replace(writer);
        // Agreed for the project before.
        self.raise = Raise::default();
        // A new project: no drawings of a folder before.
        self.attach(None);
        self.page = first_schematic(&self.prj);
        // A new revision, so that the analysis and the index are built again.
        self.restart_history("replace_project");
        self.resume_history();
        // The folder holds the replacement: no line of the journal.
        self.journaled = self.history.log().entries().last().map_or(0, |e| e.seq);
        self.committed_writes = self.prj.writes();
        self.mark_saved();
        self.replay_conflicts.clear();
        if let Some((base, replayed)) = replayed.filter(|_| self.stored.is_some()) {
            // The files lack the replayed changes: the next fold writes them and drops the segments.
            if let Some(base) = base {
                self.stored = Some(base);
            }
            self.unfolded_since = Some(0);
            self.last_edit = 0;
            self.replay_notes = replayed.notes();
            self.replay_conflicts = replayed.report.conflicts;
            self.replayed = replayed.segments;
        }
        self.replaced = true;
        self.cache_rev = None;
        self.opening = None;
        self.checking.cancel(&());
        self.checks_wanted = None;
        self.checks_asked = None;
        self.checks_cancelled = None;
        self.checks_replaced = true;
        // A refusal of the worker was of the project before.
        self.checks_refused = false;
        self.checks_elsewhere = self.checks_offered;
        self.rebuilding.cancel(&());
        self.rebuilding_for = None;
        self.build_here = false;
        self.reports = Mutex::default();
        self.waiting = None;
        self.awaiting = false;
        self.searched = false;
        self.routing = None;
        self.asked = None;
        self.probe = Default::default();
    }

    /// Starts the history over with the project as it is (it was opened). An opened project is no change of it: the
    /// plugins are told of what changes from here.
    pub fn restart_history(&mut self, command: &str) {
        self.history.replace(&self.prj, command);
        self.writer.log_restarted();
        self.told = Told::at(&self.history);
    }

    /// The undo steps of this client in earlier sessions of its project folder, from the history and
    /// the journal there (roadmap 3.15, D-R4): undo goes on across a reopen or a takeover.
    fn resume_history(&mut self) {
        let Some(dir) = self.stored.as_ref().and(self.stored_at.as_deref()).and_then(std::path::Path::parent) else { return };
        let past = openecraft_core::store::journal_history::past(&*self.file_system(), dir, self.prj.client, self.history.client);
        self.history.resume(past);
    }

    /// The 3D routing of the project as it is now is searched elsewhere (the worker
    /// of a web page, where the session has no threads and a search would stop the
    /// page): the analysis is not built until [`Session::routing_found`], and the
    /// project counts as being opened meanwhile ([`Session::opening`]).
    pub fn await_routing(&mut self) {
        self.awaiting = true;
        self.replaced = true;
        self.opening = None;
        self.waiting = None;
    }

    /// The search of [`Session::await_routing`] ended: with the routing it found
    /// ([`QueryDb::routing_searched`]), which the analysis takes, or with none, and the
    /// analysis searches it here.
    /// A search asked for after an edit ([`Session::routing_asked`]) is taken only if
    /// the project and the language are still as they were: the next analysis builds
    /// with it; otherwise [`Session::routing_wanted`] asks for the project as it is now.
    pub fn routing_found(&mut self, searched: Option<&str>) {
        if !std::mem::take(&mut self.awaiting) {
            if self.asked.take() == Some((self.history.rev, openecraft_i18n::lang())) {
                // The next analysis takes it; without one (the search failed) or one
                // that cannot be read it searches here, where a failure shows.
                if let Some(searched) = searched {
                    let _ = self.cache.adopt_routing(searched);
                }
                self.route_here = true;
                self.invalidate();
            }
            return;
        }
        self.searched = true;
        if let Some(searched) = searched {
            // One that cannot be read is searched here.
            let _ = self.cache.adopt_routing(searched);
        }
    }

    /// Without threads, the front end searches the 3D routing after an edit or a
    /// change of the language elsewhere (the worker of a web page), where a search
    /// would stop the window: the analysis is built without it, keeping what still
    /// fits of the routing before, until the routing asked for
    /// ([`Session::routing_wanted`]) is found.
    pub fn search_routing_elsewhere(&mut self, on: bool) {
        self.elsewhere = on;
        if !on && self.asked.take().is_some() {
            self.route_here = true;
            self.invalidate();
        }
    }

    /// The analysis has a routing standing in for one not searched yet
    /// ([`Analysis::routes_pending`]) and the front end searches routings elsewhere:
    /// it is to search the routing of the project as it is now, then call
    /// [`Session::routing_asked`] and, once it is found, [`Session::routing_found`].
    pub fn routing_wanted(&self) -> bool {
        self.elsewhere && self.asked.is_none() && !self.awaiting && self.opening.is_none() && self.analysis.routes_pending
    }

    /// The routing of the project as it is now is being searched elsewhere.
    pub fn routing_asked(&mut self) {
        self.asked = Some((self.history.rev, openecraft_i18n::lang()));
    }

    /// The analysis waits for a routing searched elsewhere.
    pub fn awaits_routing(&self) -> bool {
        self.awaiting
    }

    /// The next `refresh` would build the analysis of the project just opened here,
    /// without threads, searching its 3D routing (a project with a panel layout),
    /// which stops the window for seconds: a front end with a worker has the routing
    /// searched there instead ([`Session::await_routing`]).
    pub fn routes_here(&self) -> bool {
        !self.threaded
            && self.replaced
            && !self.awaiting
            && !self.searched
            && self.opening.is_none()
            && !self.prj.layout.enclosures.is_empty()
            && self.analysis_outdated(openecraft_i18n::lang())
    }

    /// Puts the files of the split project in place as an earlier run of the app
    /// read them (stored with the project that is restored at the start).
    pub fn restore_tracked(&mut self, tracked: Option<Tracked>) {
        let index = self.file_name.as_deref().filter(|f| openecraft_core::store::split_folder::is_index(std::path::Path::new(f))).map(std::path::Path::new);
        if let Some(tracked) = tracked.filter(|t| index.is_some_and(|index| t.is_for(index))) {
            self.tracked = Some(tracked);
        }
    }

    /// Takes over the files another program changed in the folder (`names`) from
    /// the project read again, into the project and its undo and redo steps: undo
    /// must not take back the changes of others. The result counts as saved.
    pub fn take_over(&mut self, from: &Project, names: &std::collections::BTreeSet<String>, tracked: Tracked) {
        self.rebase(|p| openecraft_core::storage::take_over(p, from, names));
        self.tracked = Some(tracked);
        self.page = self.page.min(self.prj.pages.len().saturating_sub(1));
        self.mark_saved();
    }

    /// Changes the project by `f` as a change the user did not make (the server of a shared project refused
    /// edits, or gave the id counter): into the project and its undo and redo steps (`History::rebase`,
    /// logged as one `Op::Rebase`), the route the server's newer states take. It is no undo step of its
    /// own, so undo never brings back an edit the server refused. An edit still open stays open.
    pub fn sync(&mut self, f: impl Fn(&Project) -> Project) {
        self.rebase(f);
        self.clamp_page();
    }

    /// Changes the project and its undo and redo steps by `f` (`History::rebase`). An edit still open
    /// is made again of the typed ops between the new committed project and the project, so that it
    /// fits the committed project it is committed onto.
    fn rebase(&mut self, f: impl Fn(&Project) -> Project) {
        self.prj.changed();
        self.history.rebase(&mut self.prj.project, f);
        if !self.prj.open.is_empty() {
            self.prj.open = openecraft_core::engine::diff(self.history.committed(), &self.prj).into_iter().map(Op::Typed).collect();
        }
    }

    /// The project was just read from, or saved to, its folder (`.oecproj`): from now on
    /// every committed change is written to it ([`Session::commit`]). Without a folder
    /// the project is saved only by Save.
    /// The journal of the folder starts a new editing session; what the folder before lacked
    /// is not written to it (fold first, as Save and [`Session::replace`] do).
    pub fn attach_store(&mut self) {
        let from = self.drawings.take();
        self.attach(from);
    }

    /// [`Session::attach_store`]; `from`: the folder the project was saved to before (none for a
    /// new project), whose drawings its undo steps may hold.
    fn attach(&mut self, from: Option<Arc<layout::FolderGraphics>>) {
        let fs = self.file_system();
        let folder = self.file_name.as_deref().map(std::path::Path::new).filter(|f| layout::is_manifest(f) && fs.is_file(f)).map(std::path::Path::to_path_buf);
        self.drawings = folder.as_deref().and_then(|f| self.folder(f).ok()).map(|f| f.graphics());
        self.take_drawings(from.as_ref());
        self.stored = folder.as_ref().map(|_| {
            let mut base = self.prj.clone();
            // The client number registered on opening is not in the folder yet.
            if let Some((_, true)) = self.working {
                base.clients.0.retain(|c| c.number != base.client);
            }
            base
        });
        if folder.is_none() {
            // Saved elsewhere (a download in the browser): the folder takes no more steps.
            self.fs = None;
        }
        self.attach_journal(folder);
    }

    /// The folder is not written (another tab of the browser edits it): the project is shown
    /// and its changes stay unsaved. Call it before any edit: what waits for a fold is dropped.
    pub fn detach_store(&mut self) {
        self.stored = None;
        self.attach_journal(None);
    }

    /// The file system of the project file: the one given to [`Session::replace_in`], else the
    /// computer's disk.
    pub fn file_system(&self) -> Fs {
        self.fs.clone().unwrap_or_else(openecraft_core::fsys::native)
    }

    /// The project file is on a file system of its own (the browser's private one), not on the
    /// computer's disk.
    pub fn on_own_file_system(&self) -> bool {
        self.fs.is_some()
    }

    /// The folder could not be written: the last fold failed, or its file system lost a change.
    pub fn folder_failed(&self) -> bool {
        self.lost || self.fold_retry.is_some()
    }

    /// The project folder of `manifest` on the file system of the project file. One of its own has
    /// no daily backup, which nobody could reach there, and no open cache until the times of its
    /// files are checked in browsers (plan 3.30).
    fn folder(&self, manifest: &std::path::Path) -> Result<ProjectFolderStore, String> {
        let store = ProjectFolderStore::open_in(&self.file_system(), manifest)?;
        Ok(if self.fs.is_some() { store.without_copies() } else { store })
    }

    /// What the journal of the folder has written, flushed and has on the disk for sure; none
    /// without one.
    pub fn journal_status(&self) -> Option<journal::Status> {
        self.journal.as_ref().map(Journal::status)
    }

    /// The folder of `manifest` (none: no folder) takes the committed changes from now on,
    /// through a journal of its own: written by a thread on the computer's disk, on this one on
    /// a file system of its own (the browser has no threads).
    fn attach_journal(&mut self, manifest: Option<std::path::PathBuf>) {
        // The journal before writes what waits before the new one counts on.
        self.journal = None;
        let open = if self.fs.is_some() { Journal::open_inline } else { Journal::open };
        self.journal = manifest.as_deref().and_then(|m| m.parent()).and_then(|dir| open(self.file_system(), dir, self.prj.client).ok());
        if let Some(j) = &mut self.journal {
            j.set_author(&self.writer.author);
        }
        self.stored_at = manifest;
        self.journaled = self.history.log().entries().last().map_or(0, |e| e.seq);
        self.folded_rev = None;
        self.stored_checked = false;
        self.fold_retry = None;
        self.unfolded_since = None;
        self.replayed.clear();
        self.folded_line = 0;
        self.discarded = false;
        self.unconfirmed = None;
        self.lost = false;
        self.settle_cache();
        self.raise = Raise { agreed: self.raise.agreed, ..Raise::default() };
    }

    /// The format the project's file or folder has on the disk when saving raises it to the newest
    /// file format, which the user has not agreed to yet ([`openecraft_core::store::raised_from`]).
    pub fn raised_from(&self) -> Option<openecraft_core::model::FileFormat> {
        let path = self.file_name.as_deref().filter(|_| !self.raise.agreed)?;
        openecraft_core::store::raised_from(&*self.file_system(), std::path::Path::new(path), &self.prj)
    }

    /// The user agreed to the newest file format, or the file is one this session wrote first.
    pub fn agree_raise(&mut self) {
        self.raise = Raise { agreed: true, ..Raise::default() };
    }

    /// The user agreed to the newest file format ([`Session::agree_raise`]).
    pub fn raise_agreed(&self) -> bool {
        self.raise.agreed
    }

    /// Whether the folder waits for an answer about the newest file format, once for each time
    /// the project comes to need it and each Save.
    pub fn take_raise(&mut self) -> bool {
        std::mem::take(&mut self.raise.ask)
    }

    /// Whether the fold waits: it would raise the folder to the newest file format without the
    /// user's consent. The changes stay unsaved meanwhile.
    fn hold_raise(&mut self) -> bool {
        if self.raise.agreed {
            return false;
        }
        let from = self.stored_at.as_deref().and_then(|m| openecraft_core::store::raised_from(&*self.file_system(), m, self.history.committed()));
        if from.is_none() {
            self.raise = Raise::default();
            return false;
        }
        self.raise.held = true;
        if !std::mem::replace(&mut self.raise.told, true) {
            self.raise.ask = true;
        }
        true
    }

    /// The drawings of the pages after the project was read from or saved to its file (plan 3.27,
    /// PR 9): saved into a folder from another (Save as), those on disk are read from the new
    /// folder's files from now on (`FolderGraphics::adopt`) and those held in memory that its files
    /// hold go on disk; saved as a file that holds them all (`.oec`, `.oecp`), those on disk are
    /// loaded, so that the folder they came from may go. Detached from its file, or with a folder
    /// that cannot be opened, they stay as they are: nothing was saved elsewhere.
    fn take_drawings(&mut self, from: Option<&Arc<layout::FolderGraphics>>) {
        match self.drawings.clone() {
            Some(folder) => {
                let adopted = folder.adopt(&self.prj, from);
                self.bind_drawings(&folder);
                self.note_unread(adopted.failed);
            }
            None if self.file_name.as_deref().is_some_and(|f| !layout::is_manifest(std::path::Path::new(f))) => {
                let held = layout::hold_drawings(&self.prj, from);
                self.note_unread(held.failed);
            }
            None => {}
        }
    }

    /// Drawings of undo steps the folder saved to before could not give (Save as): it is still needed.
    fn note_unread(&mut self, failed: usize) {
        if failed > 0 {
            self.drawings_changed.push(openecraft_i18n::tr_fmt!("{} drawings kept for undo could not be read from the folder the project was saved to before: keep that folder", failed));
        }
    }

    /// Puts the drawings held in memory that the files of `folder` hold on disk, in the project,
    /// its history and the copy of the folder alike (so that their pages stay equal without
    /// loading); those of the pages shown last stay loaded.
    fn bind_drawings(&mut self, folder: &Arc<layout::FolderGraphics>) {
        self.bound_writes = Some(self.store_writes);
        let shown = self.shown_pages.clone();
        let current = self.prj.pages.get(self.page).map(|pg| pg.id);
        let also = self.shown_also.clone();
        let keep = move |page: u64| shown.holds(page) || current == Some(page) || also.contains(&page);
        let binder = folder.binder(&keep);
        self.prj.bind_graphics(&binder);
        self.history.bind_graphics(&binder);
        if let Some(stored) = &mut self.stored {
            stored.bind_graphics(&binder);
        }
    }

    /// Like [`Session::attach_store`] for a project restored with unsaved changes: `base`
    /// is the folder as it is on disk; the project and its unsaved state stay, so that the
    /// next commit writes the recovered changes.
    pub fn attach_store_to(&mut self, base: Project) {
        self.drawings = self.file_name.as_deref().and_then(|f| self.folder(std::path::Path::new(f)).ok()).map(|f| f.graphics());
        self.stored = Some(base);
        let folder = self.file_name.as_deref().map(std::path::PathBuf::from).filter(|f| layout::is_manifest(f));
        self.attach_journal(folder);
    }

    /// The project was attached to its file anew: the commits of another folder before
    /// (replaced, File › Save as) still reach its cache; those of the same folder, read or
    /// saved again, are in the cache that read or save writes.
    fn settle_cache(&mut self) {
        if self.cache_due.as_ref().is_some_and(|(of, _)| self.file_name.as_deref() != Some(of.as_str())) {
            self.hand_over_cache();
        }
        self.cache_written = None;
        self.cache_due = None;
    }

    /// Hands the write of the open cache of the folder (`store::cache`) to the writer of the
    /// process: the folder as the commits left it, never an edit not written
    /// (`ProjectFolder::refresh_cache`), at most once a minute ([`CACHE_EVERY`]; a clock set
    /// back since the last does not hold it back); a commit within the minute is written by
    /// a later one, when the project goes to another file or is closed
    /// ([`Session::close_cache`]), or at the close ([`Session::closing_cache_write`]).
    fn write_open_cache(&mut self, store: &ProjectFolderStore) {
        let now = openecraft_core::uuid::now_ms();
        let Some(file) = self.file_name.clone() else { return };
        self.cache_due = Some((file, store.cache_refresh()));
        if self.cache_written.is_some_and(|at| now.checked_sub(at).is_some_and(|since| since < CACHE_EVERY)) {
            return;
        }
        self.hand_over_cache();
        self.cache_written = Some(now);
    }

    /// The project is closed (its window, the session dropped): the write of the open cache
    /// its commits left due is handed to the writer.
    pub fn close_cache(&mut self) {
        self.hand_over_cache();
    }

    /// Hands the write of the open cache a commit left due to the writer.
    fn hand_over_cache(&mut self) {
        if let Some(write) = self.cache_due.take().and_then(|(_, due)| due.write()) {
            cache::submit_to(self.cache_writer.as_ref(), write);
        }
    }

    /// The write of the open cache of the folder at the close of the project, when a commit
    /// wrote the folder since its cache was last handed over; none without a folder. Reads
    /// no file: the folder is the one of the commit. Run it beside the window
    /// ([`cache::Write::run`]): it is the last, and stops the writes before it.
    pub fn closing_cache_write(&self) -> Option<cache::Write> {
        self.cache_due.as_ref()?.1.write()
    }

    /// The project is saved per operation: it has a folder.
    pub fn saves_per_operation(&self) -> bool {
        self.stored.is_some()
    }

    /// The error of the last write to the folder, once. The project stays unsaved.
    pub fn take_save_error(&mut self) -> Option<String> {
        self.save_error.take()
    }

    /// Files another program changed that the last writes did not replace, once.
    pub fn take_store_foreign(&mut self) -> usize {
        std::mem::take(&mut self.store_foreign)
    }

    /// The last write to the folder is written, but its file system has not confirmed it on
    /// the disk yet (the worker of the browser's private file system): the project shows as not
    /// yet saved.
    pub fn awaiting_disk(&self) -> bool {
        self.unconfirmed.is_some()
    }

    /// The folder was written on its file system up to `mark` (`FileSystem::barrier`) apart from
    /// the session (a folder copied into the browser's private file system): the project counts
    /// as saved once the file system confirmed it ([`Session::poll_disk`]).
    pub fn await_disk(&mut self, mark: u64) {
        // The state the folder holds, not that of steps made since (they wait for a fold).
        if let (true, Some(state)) = (self.stored.is_some(), self.in_folder()) {
            // A write of the session after the mark (the links made on opening) is waited for too.
            let mark = self.unconfirmed.map_or(mark, |(_, written)| written.max(mark));
            self.unconfirmed = Some((state, mark));
            self.poll_disk();
        }
    }

    /// Takes what the file system confirmed since (never waits; every frame): the project is
    /// saved as of the write the disk now has; a write that never reaches the disk is a save
    /// error, and the project stays unsaved. Returns whether anything changed.
    pub fn poll_disk(&mut self) -> bool {
        let Some((state, mark)) = self.unconfirmed else { return false };
        match self.file_system().durable(mark) {
            Ok(false) => false,
            Ok(true) => {
                self.unconfirmed = None;
                self.mark_saved_at(state);
                true
            }
            Err(e) => {
                self.unconfirmed = None;
                // The folder lacks a write marked saved before it (a copy, a folder opened again): unsaved at any state.
                self.saved = None;
                self.lost = true;
                self.save_error = Some(openecraft_i18n::tr_fmt!("The project folder could not be written: {}", openecraft_i18n::io_error(&e)));
                true
            }
        }
    }

    /// Hands the committed transactions (an edit, undo or redo) to the journal and folds them
    /// into the files when it is time ([`FoldTimes`]).
    fn flush_store(&mut self) {
        if self.stored.is_none() {
            return;
        }
        self.feed_journal();
        if self.unfolded() && self.fold_due((self.clock)()) {
            self.fold();
        }
    }

    /// Folds the committed transactions when it is time, for a project whose window is not
    /// drawn (a drawn one commits: [`Session::commit`]).
    pub fn fold_when_due(&mut self) {
        self.flush_store();
    }

    /// Hands the entries of the history's log not handed yet to the journal: one line per
    /// transaction, an undo or redo with the command `undo` or `redo`.
    fn feed_journal(&mut self) {
        let entries = self.history.log().entries();
        let last = entries.last().map_or(0, |e| e.seq);
        // The log starts anew with a replacement.
        if last < self.journaled {
            self.journaled = 0;
        }
        let fresh: Vec<&openecraft_core::engine::log::Entry> = entries.iter().filter(|e| e.seq > self.journaled).collect();
        if fresh.is_empty() {
            return;
        }
        // The log keeps few entries (twice the undo steps): those it dropped since the last time
        // have no line, so a fold keeps them at once.
        if fresh[0].seq > self.journaled + 1 {
            self.unfolded_since = Some(0);
        }
        if let Some(journal) = &mut self.journal {
            for entry in fresh {
                let command = match entry.kind {
                    openecraft_core::engine::log::Kind::Do => None,
                    openecraft_core::engine::log::Kind::Undo => Some("undo"),
                    openecraft_core::engine::log::Kind::Redo => Some("redo"),
                };
                let recorded = match command {
                    None => journal.record(&entry.txn),
                    Some(command) => journal.record(&openecraft_core::engine::Txn { command: command.into(), ..entry.txn.clone() }),
                };
                // A line the journal refuses (a number that is no finite number) is kept by a fold at once.
                if recorded.is_err() {
                    self.unfolded_since = Some(0);
                }
            }
        }
        self.journaled = last;
        // An undo may have taken back what needs the newest file format.
        self.raise.held = false;
        // The user went on with the project after all.
        self.discarded = false;
        let now = (self.clock)();
        self.unfolded_since.get_or_insert(now);
        self.last_edit = now;
        // A new transaction tries a failed fold again at once.
        if let Some((at, _)) = &mut self.fold_retry {
            *at = 0;
        }
    }

    /// Whether the folder lacks something of the project: changes not folded, or changes the
    /// journal does not have (a project restored with unsaved changes, a client number registered).
    fn unfolded(&self) -> bool {
        self.stored.is_some() && !self.lost && !self.raise.held && !self.discarded && (self.in_folder() != Some(self.history.state()) || self.unfolded_since.is_some())
    }

    /// The history state the folder holds, confirmed by its file system or not yet.
    fn in_folder(&self) -> Option<u64> {
        self.unconfirmed.map(|(at, _)| at).or(self.saved)
    }

    /// Whether a fold is due at `now`: after the idle time or the longest time of
    /// [`FoldTimes`], at once without a journal that writes (none, or one that cannot write
    /// its lines) or for changes the journal does not have, and when a failed fold is to be
    /// tried again. A clock set back never holds a fold up: a time still to come counts as over.
    fn fold_due(&self, now: u64) -> bool {
        if let Some((at, _)) = self.fold_retry {
            return now >= at || at > now.saturating_add(FOLD_RETRY_MAX_MS);
        }
        if self.journal.as_ref().is_none_or(Journal::is_read_only) {
            return true;
        }
        match self.unfolded_since {
            None => true,
            Some(_) if now < self.last_edit => true,
            Some(since) => now.saturating_sub(self.last_edit) >= ms(self.fold_times.idle) || now.saturating_sub(since) >= ms(self.fold_times.longest),
        }
    }

    /// How long until the next fold is due, for a front end that sleeps between events: none
    /// when the folder lacks nothing.
    pub fn fold_due_in(&self) -> Option<std::time::Duration> {
        if !self.unfolded() {
            return None;
        }
        let now = (self.clock)();
        if self.fold_due(now) {
            return Some(std::time::Duration::ZERO);
        }
        let at = match (self.fold_retry, self.unfolded_since) {
            (Some((at, _)), _) => at,
            (None, Some(since)) if self.journal.as_ref().is_some_and(|j| !j.is_read_only()) => self.last_edit.saturating_add(ms(self.fold_times.idle)).min(since.saturating_add(ms(self.fold_times.longest))),
            _ => now,
        };
        Some(std::time::Duration::from_millis(at.saturating_sub(now)))
    }

    /// Folds the transactions of this session the files lack: when it closes, before its project
    /// is replaced, a question about unsaved changes or the state of the app is stored; returns whether the files got them. A project that only counts as unsaved is
    /// not written: the one the editor starts with is attached to the folder of the last session
    /// ([`Session::attach_store_to`]) before the stored copy takes its place.
    pub fn fold_committed(&mut self) -> bool {
        if self.stored.is_none() || self.lost {
            return false;
        }
        self.feed_journal();
        if self.unfolded_since.is_none() || self.discarded {
            return false;
        }
        self.fold();
        self.unfolded_since.is_none()
    }

    /// The user discards the changes the folder lacks (they wait for the newest file format, or
    /// a fold failed): nothing folds them, and closing or replacing the project takes their lines
    /// out of the journal, so that the next open does not replay them. Another edit or Save keeps them after all.
    pub fn discard_unfolded(&mut self) {
        if self.stored.is_some() {
            self.feed_journal();
            self.discarded = true;
        }
    }

    /// The project leaves its folder: folds what the folder lacks ([`Session::fold_committed`]),
    /// or drops it once discarded. Returns whether the files got it.
    fn leave_folder(&mut self) -> bool {
        let folded = self.fold_committed();
        if self.discarded {
            self.drop_discarded();
        }
        folded
    }

    /// Removes the lines not in the files from the journal: those of this session, and those of
    /// this client replayed on opening. The lines of other clients stay, and those of a fold that
    /// stopped half-way, which the next open finishes.
    fn drop_discarded(&mut self) {
        self.discarded = false;
        let Some(dir) = self.stored_at.as_deref().and_then(|m| m.parent()).map(std::path::Path::to_path_buf) else { return };
        let fs = self.file_system();
        if let Some(journal) = self.journal.take() {
            let (client, session) = (journal.client(), journal.session().to_string());
            // Writes what waits, before its segments go.
            drop(journal);
            let own = |name: &str| {
                let (other, number, _, named, _, _) = journal::segment_key(name);
                !other && number == client && named == session
            };
            journal::discard(&*fs, &dir, self.folded_line, own);
        }
        replay::discard_replayed(&*fs, &dir, &std::mem::take(&mut self.replayed), self.prj.client);
        self.unfolded_since = None;
    }

    /// Folds what the folder lacks into its files now (Save), also changes that are no
    /// transaction of this session (a project restored with unsaved changes).
    pub fn fold_now(&mut self) {
        if self.stored.is_none() {
            return;
        }
        self.feed_journal();
        // Save asks again about the newest file format.
        (self.raise.held, self.raise.told) = (false, false);
        self.discarded = false;
        if self.unfolded() {
            self.fold();
        }
    }

    /// The times of the folds.
    pub fn set_fold_times(&mut self, times: FoldTimes) {
        self.fold_times = times;
    }

    /// Takes the time of the folds from `clock` (milliseconds) instead of the system's.
    pub fn set_clock(&mut self, clock: impl Fn() -> u64 + Send + Sync + 'static) {
        self.clock = Box::new(clock);
    }

    /// Why the journal cannot write its lines, in the language of the moment: the folds keep
    /// the changes then, at every commit.
    pub fn journal_error(&self) -> Option<String> {
        self.journal.as_ref().and_then(Journal::error).map(|e| e.message())
    }

    /// The changes of the journal replayed on opening that conflict with changes made to the
    /// files meanwhile: the project kept the files' values.
    pub fn replay_conflicts(&self) -> &[Conflict] {
        &self.replay_conflicts
    }

    /// Takes the journal's values of the replay conflicts `picked` (indices of
    /// [`Session::replay_conflicts`]) as one undo step; the other conflicts keep the files'
    /// values. The list is empty afterwards. An error, changing nothing, when one of them no
    /// longer fits the project (it was edited since).
    pub fn take_replayed(&mut self, picked: &[usize]) -> Result<(), EngineError> {
        let ops: Vec<Op> = picked.iter().filter_map(|&i| self.replay_conflicts.get(i)?.ours.clone()).map(Op::Typed).collect();
        self.replay_conflicts.clear();
        if ops.is_empty() {
            return Ok(());
        }
        self.edit_ops(openecraft_core::engine::Origin::Editor, "replay_conflicts", ops)
    }

    /// Writes the files of the transactions since the last fold, with the last folded
    /// sequence number, as one step (`fold`); then the folded segments of the journal go.
    /// shortcut: on the calling thread, only the changed files; a writer thread when a fold is
    /// seen to stop the window (plan 3-1 PR 3)
    fn fold(&mut self) {
        if self.hold_raise() {
            return;
        }
        let (Some(base), Some(manifest)) = (&self.stored, self.stored_at.clone()) else { return };
        // Every line of the transactions folded is in the journal before its number is.
        let disk = self.file_system();
        let seq = self.journal.as_mut().map(|j| {
            j.new_segment();
            let _ = j.flush();
            // Below the lines of another program that has the folder open: they are not in these files.
            let floor = manifest.parent().and_then(|dir| journal::live_floor(&*disk, dir, Some((j.client(), j.session()))));
            floor.map_or(j.seq(), |first| j.seq().min(first - 1))
        });
        // The record of the counter before the files that hold the new ids: without it they are not written.
        let folder = self.keep_counter().and_then(|()| self.folder(&manifest));
        let (checked, committed) = (self.stored_checked, self.history.committed());
        let touched = self.folded_rev.map(|rev| self.history.changes_since(rev));
        // The folder as read may name other rows than the project has (an older format, rows that loading joined): the first write puts them right.
        // The revision line names the last step of the fold that changed library items.
        self.writer.follow(self.history.log(), openecraft_core::engine::Origin::Editor);
        self.writer.client = self.prj.client;
        let writer = &mut self.writer;
        // No wait in the browser, see `replace_in`.
        let retry = if self.fs.is_some() { fold::Retry { tries: 1, ..Default::default() } } else { fold::Retry::default() };
        let write = |mut store: ProjectFolderStore| {
            let stale = !checked && store.pages_stale(base)?;
            let changes = match &touched {
                Some(set) if !stale => store.touched(base, committed, set)?,
                _ => store.changes(Some(base), committed, stale)?,
            };
            store.commit_folded(&changes, seq, &retry, Some(writer)).map(|saved| (store, saved))
        };
        match folder.map_err(fold::Stopped::from).and_then(write) {
            Ok((store, saved)) => {
                self.store_writes += 1;
                self.stored = Some(committed.clone());
                self.folded_rev = Some(self.history.rev);
                self.stored_checked = true;
                if let Some((_, registered)) = &mut self.working {
                    *registered = false;
                }
                self.fold_retry = None;
                self.unfolded_since = None;
                self.folded_line = self.journal.as_ref().map_or(0, Journal::seq);
                self.store_foreign += saved.foreign;
                // On a file system that confirms later (the browser's) the folder is saved once it did.
                let fs = self.file_system();
                self.unconfirmed = Some((self.history.state(), fs.barrier()));
                self.poll_disk();
                self.write_open_cache(&store);
                if let (Some(journal), Some(seq), Some(dir)) = (&self.journal, seq, manifest.parent()) {
                    journal::drop_folded(&*fs, dir, journal.client(), journal.session(), seq);
                    replay::drop_replayed(&*fs, dir, &std::mem::take(&mut self.replayed), seq);
                }
            }
            Err(fold::Stopped { error, journaled }) => {
                // The next fold finishes this step first: its changes count from here, also when
                // an undo takes these back meanwhile.
                if journaled {
                    self.stored = Some(committed.clone());
                    self.folded_rev = Some(self.history.rev);
                    self.stored_checked = true;
                    self.folded_line = self.journal.as_ref().map_or(0, Journal::seq);
                }
                let (at, failed) = self.fold_retry.unwrap_or((0, 0));
                // Shown once per transaction, not at every try.
                if at == 0 {
                    self.save_error = Some(error);
                }
                let wait = FOLD_RETRY_MS.saturating_mul(1 << failed.min(5)).min(FOLD_RETRY_MAX_MS);
                self.fold_retry = Some(((self.clock)().saturating_add(wait).max(1), failed + 1));
            }
        }
    }

    /// The project became a working copy of the folder it was saved to or opened from
    /// (`file_name`): it creates its objects as this computer's client number. The number
    /// is no change of the project but derived state of the computer: written in place, then
    /// the committed project and the undo steps take it too (`History::rebase`), so that
    /// undo never takes it back. What else it sets (`id_floor`) is never compared.
    pub fn work_on_copy(&mut self) {
        self.prj.changed();
        self.working = work(&mut self.prj.project, self.file_name.as_deref(), self.fs.as_ref());
        self.copies.check(self.file_name.as_deref().filter(|_| self.fs.is_none()).map(std::path::Path::new));
        let committed = self.history.committed();
        if (committed.client, &committed.clients) != (self.prj.client, &self.prj.clients) {
            let copy = self.prj.working_copy();
            self.rebase(|p| {
                let mut p = p.clone();
                p.go_on_as(&copy);
                p
            });
        }
    }

    /// The folder this project folder looks like a copy of, as people write paths.
    pub fn copy_of(&self) -> Option<String> {
        self.copies.shown()
    }

    /// The notice of the copy was closed: not told again for this folder in this session.
    pub fn dismiss_copy(&mut self) {
        self.copies.dismiss();
    }

    /// The copy keeps the project ID of its original: it is no longer told as a copy.
    /// Returns whether the folder was told as a copy and is kept.
    pub fn keep_project_id(&mut self) -> bool {
        self.copies.keep()
    }

    /// Gives the project folder a new project ID: a project of its own, which creates its
    /// objects under a client number registered with the new ID ([`copies::renew`]).
    pub fn new_project_id(&mut self) -> Result<String, String> {
        let id = copies::renew(self.file_name.as_deref().map(std::path::Path::new), || self.keep_counter())?;
        self.take_project_id(id.clone());
        // The number taken is no change: it is written with the next one.
        let saved = !self.dirty();
        self.work_on_copy();
        if saved {
            self.mark_saved();
        }
        Ok(id)
    }

    /// The project takes the project ID `id`, the base of the GUIDs of its objects in
    /// exchange files: no step of its own, nor a change to save.
    pub fn take_project_id(&mut self, id: String) {
        if self.prj.info.id == id {
            return;
        }
        let saved = !self.dirty();
        self.rebase(|p| {
            let mut p = p.clone();
            p.info.id.clone_from(&id);
            p
        });
        if saved {
            self.mark_saved();
        }
    }

    /// The project is to be saved as `path`: saved as another file than its own, it becomes
    /// a project of its own with a new project ID (that of a project folder saved over); a
    /// project without an ID gets one with its first file. Returns the ID before, to take back
    /// when the write fails.
    pub fn id_for_save(&mut self, path: &str) -> String {
        let before = self.prj.info.id.clone();
        let renew = match self.file_name.as_deref() {
            Some(file) => file != path,
            None => before.is_empty(),
        };
        if renew {
            self.take_project_id(layout::id_at(std::path::Path::new(path)));
        }
        before
    }

    /// Keeps the counter of a working copy in the computer's record; done before every
    /// write of the files, which must not be written after an error
    /// ([`openecraft_core::working_copy`]).
    pub fn keep_counter(&self) -> Result<(), String> {
        match &self.working {
            Some((key, _)) => working_copy::keep_here(&self.prj, key),
            None => Ok(()),
        }
    }

    /// The search index of the parts of the project folder (`.cache/parts-index.json`, roadmap
    /// 3.10), brought up to date with the part files once per history state. A search narrows by
    /// [`PartsIndex::narrowing`] of the parts as they are when it runs, so a part edited since
    /// (also before a commit) or changed by another program is always searched. None without a
    /// folder, or when the folder cannot hold the index. Reads the folder: call it only for a
    /// search.
    pub fn parts_index(&mut self) -> Option<Arc<PartsIndex>> {
        let state = self.history.state();
        if !self.parts_index.as_ref().is_some_and(|(at, file, _)| *at == state && *file == self.file_name) {
            let folder = self.file_name.as_deref().filter(|_| self.stored.is_some()).and_then(|f| self.folder(std::path::Path::new(f)).ok());
            let index = folder.and_then(|store| store.parts_index()).map(|(index, _)| Arc::new(index));
            self.parts_index = Some((state, self.file_name.clone(), index));
        }
        self.parts_index.as_ref().and_then(|(_, _, index)| index.clone())
    }

    /// [`PartsIndex::narrowing`] of the parts of the project by [`Session::parts_index`], kept
    /// per history state and built again when an edit not committed yet (the parts pane edits
    /// between commits) changed the searched text of a part ([`Narrowing::fits`]). None as
    /// for the index.
    pub fn parts_narrowing(&mut self) -> Option<Arc<Narrowing>> {
        let index = self.parts_index()?;
        let state = self.history.state();
        let keep = self.parts_narrowing.as_ref().is_some_and(|(at, file, narrowing)| *at == state && *file == self.file_name && narrowing.fits(&self.prj.parts));
        if !keep {
            self.parts_narrowing = Some((state, self.file_name.clone(), Arc::new(index.narrowing(&self.prj.parts))));
        }
        self.parts_narrowing.as_ref().map(|(_, _, narrowing)| narrowing.clone())
    }

    /// Changes since the last save (undo back to the saved state leaves none), or a write its file
    /// system has not confirmed yet ([`Session::awaiting_disk`]).
    pub fn dirty(&self) -> bool {
        self.saved != Some(self.history.state()) || self.unconfirmed.is_some()
    }

    pub fn mark_saved(&mut self) {
        self.saved = Some(self.history.state());
    }

    /// A save that finished later (the browser writes in the background) saved the
    /// project as it was at `state` ([`History::state`]); changes since stay unsaved.
    pub fn mark_saved_at(&mut self, state: u64) {
        self.saved = Some(state);
    }

    /// The project has changes no file holds (e.g. restored after the app was closed
    /// with unsaved changes).
    pub fn mark_unsaved(&mut self) {
        self.saved = None;
    }

    /// Nothing happened since the session started: no edit, undo or replacement.
    pub fn untouched(&self) -> bool {
        self.history.rev == 1
    }

    /// Keeps the page index inside the project.
    pub fn clamp_page(&mut self) {
        self.page = self.page.min(self.prj.pages.len().saturating_sub(1));
    }

    /// Applies typed ops to the project and keeps them open: they become one undo step at
    /// the next [`Session::commit`] that may commit, however many calls came before (the
    /// frames of a drag). A failing op changes nothing, the earlier ones of the call are
    /// taken back.
    pub fn apply_ops(&mut self, ops: Vec<Op>) -> Result<(), EngineError> {
        self.prj.writes += ops.len() as u64;
        self.prj.changed();
        self.prj.project.apply_step(&ops)?;
        ops.into_iter().for_each(|op| self.prj.open_op(op));
        Ok(())
    }

    /// [`Session::apply_ops`] for typed ops, such as what a view drawn in a frame wrote
    /// (`engine::CopyOnWrite::ops`); no ops write nothing.
    pub fn apply_typed(&mut self, ops: Vec<TypedOp>) -> Result<(), EngineError> {
        if ops.is_empty() {
            return Ok(());
        }
        self.apply_ops(ops.into_iter().map(Op::Typed).collect())
    }

    /// Like [`Session::apply_ops`], committed at once as one undo step named `command`.
    pub fn edit_ops(&mut self, origin: openecraft_core::engine::Origin, command: &str, ops: Vec<Op>) -> Result<(), EngineError> {
        self.apply_ops(ops)?;
        let before = std::mem::replace(&mut self.history.origin, origin);
        let committed = self.commit_checked(true, command);
        self.history.origin = before;
        committed.map(|_| ()).map_err(EngineError::Invalid)
    }

    /// Whether [`Session::undo`] has something to take back: a step, or an edit still open.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo() || self.has_open_ops()
    }

    /// Commits an edit still open, then applies the ops `build` makes from the committed project as one undo step named
    /// `command`, recorded as coming from `origin`. The ops are built after the commit, whose fixups (ids of new devices,
    /// structure boxes, cable glands) may change the fields they start from. The open edit is committed in any case; when
    /// `build` fails or an op does not fit, the typed step changes nothing and the error is given. No ops make no step.
    pub fn edit_typed(&mut self, origin: openecraft_core::engine::Origin, command: &str, build: impl FnOnce(&Project) -> Result<Vec<TypedOp>, String>) -> Result<(), String> {
        if self.has_open_ops() {
            self.commit(true);
        }
        let ops = build(&self.prj)?;
        if ops.is_empty() {
            return Ok(());
        }
        self.edit_ops(origin, command, ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
    }

    /// Whether ops wait for the end of the gesture.
    pub fn has_open_ops(&self) -> bool {
        !self.prj.open.is_empty()
    }

    /// Runs a command of `plugins` as one transaction (see `Plugins::run_txn`): when it fails
    /// the project is as it was; the fixups of structure boxes and cable glands are part of
    /// its undo step. An edit still open or written but not committed is committed first, as a step of its own, so that
    /// the command's ops fit the committed project. Gives its answer with what the fixups did added.
    pub fn run_command(&mut self, plugins: &Plugins, command: &openecraft_api::Command, origin: openecraft_core::engine::Origin, args: &serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Value, String> {
        // Nothing written since the last commit compares nothing.
        self.commit(true);
        // Nothing written beyond the last commit: the step compares the pages its ops name, not the project.
        self.history.set_known(self.prj.open.is_empty());
        self.prj.changed();
        let ran = plugins.run_txn(command, &mut self.history, &mut self.prj.project, origin, true, args);
        self.history.set_known(false);
        let (value, kept) = ran?;
        self.structure_kept.extend(kept);
        self.flush_store();
        Ok(value)
    }

    /// Runs the commands of `batch` as one transaction (see `Plugins::run_batch`): one undo step, written to the
    /// project's store once and analysed once, at the next refresh. When a command fails the project is as it was and
    /// the error names the step. Gives the answer of every command.
    pub fn run_batch(&mut self, plugins: &Plugins, batch: &openecraft_api::Batch, origin: openecraft_core::engine::Origin) -> Result<Vec<serde_json::Value>, String> {
        self.commit(true);
        let known = self.prj.open.is_empty();
        self.prj.changed();
        let (values, kept) = plugins.run_batch(batch, &mut self.history, &mut self.prj.project, origin, true, known)?;
        self.structure_kept.extend(kept);
        self.flush_store();
        Ok(values)
    }

    /// Runs an imperative dynamic batch (e.g. `run_code`): commits and flushes to disk only when
    /// the callback returns `Ok((value, true))`; rolls back cleanly without flushing on `false`
    /// (`dry_run`) or `Err`.
    pub fn with_dynamic_batch<T>(
        &mut self,
        origin: openecraft_core::engine::Origin,
        step_name: &str,
        f: impl FnOnce(&mut openecraft_api::DynamicBatch<'_>) -> Result<(T, bool), String>,
    ) -> Result<T, String> {
        self.commit(true);
        let known = self.prj.open.is_empty();
        let mut batch = openecraft_api::DynamicBatch::begin(&mut self.history, &mut self.prj.project, origin, true, known);
        match f(&mut batch) {
            Ok((value, true)) => {
                let made = batch.made();
                let kept = batch.commit(step_name);
                if made {
                    self.prj.changed();
                    self.structure_kept.extend(kept);
                    self.flush_store();
                }
                Ok(value)
            }
            Ok((value, false)) => {
                batch.rollback();
                Ok(value)
            }
            Err(e) => {
                batch.rollback();
                Err(e)
            }
        }
    }

    /// How many times the project was written to its project folder since the session began: once per change, once
    /// per batch.
    pub fn store_writes(&self) -> u64 {
        self.store_writes
    }

    /// The warnings to show once: devices kept out of structure boxes, edits taken back ([`Session::refused`]), what the
    /// writer of the revision lines has to tell (a lock taken over, lines given up).
    pub fn take_notes(&mut self) -> Vec<String> {
        let mut notes = std::mem::take(&mut self.replay_notes);
        notes.append(&mut self.structure_kept);
        notes.append(&mut self.refused);
        notes.append(&mut self.drawings_changed);
        notes.extend(self.writer.take_notes().iter().map(|n| n.message()));
        notes
    }

    /// Makes the finished edits one undo step (`can_commit` is false while the user
    /// is still dragging or typing).
    /// Returns whether a change was committed (the shell shows it at once). Devices
    /// moved into or out of structure boxes take their structure in the same undo step.
    pub fn commit(&mut self, can_commit: bool) -> bool {
        self.commit_as(can_commit, "")
    }

    /// [`Session::commit_checked`] where a refusal is kept to be shown ([`Session::take_notes`]).
    fn commit_as(&mut self, can_commit: bool, command: &str) -> bool {
        self.commit_checked(can_commit, command).unwrap_or_else(|reason| {
            self.refused.push(reason);
            true
        })
    }

    /// Commits as [`Session::commit`]; an edit of a protected object or device (roadmap 2.36), or one whose ops do
    /// not fit the committed project, is taken back with its fixups and its reason given.
    fn commit_checked(&mut self, can_commit: bool, command: &str) -> Result<bool, String> {
        // Nothing written since the last commit: no comparison of the project (an idle frame).
        if !can_commit {
            return Ok(false);
        }
        // Every write is an open op: without one nothing changed (ops that took each other back).
        if self.prj.open.is_empty() {
            self.committed_writes = self.prj.writes();
            // An undo, or a project still unsaved in its folder, goes to the files.
            self.flush_store();
            return Ok(false);
        }
        // Further placements follow their function: its new device tag, or its data when it was deleted. Their changes
        // are ops of this step too, on pages it may not have named.
        let touched = openecraft_core::placements::touched(&self.prj.open);
        if touched {
            let committed = self.history.committed();
            let follow = openecraft_core::placements::changes(&self.prj, committed);
            if !follow.is_empty() {
                let mut next = self.prj.project.clone();
                follow.apply(&mut next, committed);
                let ops = openecraft_core::engine::diff(&self.prj, &next);
                if let Err(e) = self.apply_typed(ops) {
                    self.drop_open();
                    return Err(e.to_string());
                }
            }
        }
        // Placed symbols follow a library symbol whose pins changed: their designations and connection points (roadmap
        // 2.43), as ops of this step on the pages, so a pin added again later gets a new point.
        let symbols = |op: &Op| matches!(op, Op::Typed(TypedOp::SetField { after, .. }) if after.name() == "symbols");
        if self.prj.open.iter().any(symbols) {
            let mut next = self.prj.project.clone();
            next.fit_symbol_points();
            if let Err(e) = self.apply_typed(openecraft_core::engine::diff(&self.prj, &next)) {
                self.drop_open();
                return Err(e.to_string());
            }
        }
        // The ops name the pages they changed, so the commit compares those and the fields beside the pages, not the
        // project (roadmap 1.2). Structure boxes and regions that give identifiers rename devices on other pages: with
        // them the whole project is compared for what the fixups did.
        let boxes = |p: &Project| p.pages.iter().any(openecraft_core::structure::has_givers);
        let named = (!boxes(&self.prj) && !boxes(self.history.committed()))
            .then(|| openecraft_core::changes::ChangeSet::of_ops_in(&self.prj.open, &self.prj).only_pages())
            .flatten();
        // The fixups: derived state that joins the step of the ops it follows (`History::track_ops`), so that undo takes
        // it back with them.
        // Ops beside the pages (a layer, a part) may add, remove or rename library items.
        let beside = !self.prj.open.iter().all(openecraft_core::engine::op::on_page);
        // Symbols moved, turned or mirrored on a project whose ids are synced give no device, name or level: the walk of the
        // whole project that syncs the ids is left out (roadmap 1.2). Undo, redo and a rebase change the revision. Named
        // pages mean no structure boxes or regions that give identifiers, which would rename devices by their place.
        let ids_kept = named.is_some() && self.ids_synced_rev == Some(self.history.rev) && self.prj.open.iter().all(moves_symbols);
        let kept = {
            // Devices placed in any way get their hidden id now, so it stays the same in every save.
            let committed = self.history.committed();
            self.prj.writes += 1;
            self.prj.changed();
            let (prj, pages) = (&mut self.prj.project, named.as_deref());
            // Read only, by what the sync writes: a comparison of the project would fail on a value that is no number.
            debug_assert!(!ids_kept || prj.device_ids_current(), "a move of symbols left device ids to sync");
            if !ids_kept {
                sync_ids(prj);
            }
            // Library items added, removed or renamed get and keep their ids; ops on what pages hold touch none.
            if pages.is_none() || beside {
                prj.follow_library_ids(committed);
            }
            let kept = openecraft_core::structure_boxes::follow(prj, committed);
            // Definition points follow their wires.
            openecraft_core::conndef::follow(prj, committed, pages);
            // The core rows of the cables follow the cores of the wires (plan 2.29, PR 2).
            openecraft_core::line::follow(prj, committed, pages);
            // The accepted messages of what the step deleted go with it.
            openecraft_core::checks::follow(prj, committed, pages);
            // A deleted terminal leaves the jumpers of its strip in the same step (plan 2.21, decision B).
            openecraft_core::model::jumper_links::follow(prj, committed, pages);
            // New cables leaving an enclosure get their cable glands.
            let glands = openecraft_core::routing3d::glands::follow(prj, committed, pages);
            // The fixups renamed devices: an identifier they no longer use is dropped in this step, not in the next one.
            if !ids_kept || !glands.added.is_empty() {
                sync_ids(prj);
            }
            kept
        };
        let placed = || touched.then(|| openecraft_core::placements::refused(self.history.committed(), &self.prj)).flatten();
        let rights = || {
            let function = openecraft_api::builtin::right(command).and_then(|r| self.rights.function(r).err());
            function.or_else(|| self.rights.refused(self.history.committed(), &self.prj))
        };
        let prevented = || openecraft_api::prevent::prevented(&self.prevent_checks, self.history.committed(), &self.prj);
        if let Some(reason) = openecraft_core::model::protection::refused(self.history.committed(), &self.prj, command).or_else(placed).or_else(rights).or_else(prevented) {
            self.drop_open();
            return Err(reason);
        }
        let ops = std::mem::take(&mut self.prj.open);
        self.history.set_known(named.is_some());
        let Ok(changed) = self.history.try_track_ops(&self.prj, ops, command) else {
            // The ops do not fit the committed project (a value that is not equal to itself, a NaN, makes every op on
            // it stale): an edit kept without a step would be lost by the next undo and never saved, so it is taken back.
            self.drop_open();
            return Err(openecraft_i18n::tr("The change could not be made an undo step and was not made").to_string());
        };
        self.ids_synced_rev = Some(self.history.rev);
        // Devices kept out of their structure box are shown for a step that stands only.
        self.structure_kept.extend(kept);
        self.committed_writes = self.prj.writes();
        self.flush_store();
        Ok(changed)
    }

    /// Keeps as many undo steps as the setting asks for now (`settings::UNDO_STEPS`, at
    /// any level): after the settings of this computer changed. A new step, a project put
    /// in place and a rebase read it by themselves (`History::limit_by`); undo and redo
    /// never drop a step.
    pub fn follow_undo_steps(&mut self) {
        self.history.follow_limit();
    }

    /// The next revision lines and journal lines name the identity set now ([`default_author`]):
    /// after the settings of this computer changed.
    pub fn follow_author(&mut self) {
        self.writer.author = default_author();
        if let Some(j) = &mut self.journal {
            j.set_author(&self.writer.author);
        }
    }

    /// Takes the edit still open back: the project as last committed.
    fn drop_open(&mut self) {
        self.prj.open.clear();
        self.prj.changed();
        self.history.drop_uncommitted(&mut self.prj.project);
        self.committed_writes = self.prj.writes();
    }

    /// Rebuilds the analysis after a committed change or a change of the language
    /// (reports and checks of `plugins`), and the device index after a committed
    /// change or, while `editing`, a write (by the index query: pages that did not change
    /// are not read again; a frame without either builds nothing). The analysis of a project just opened
    /// is built in the background ([`Session::opening`]); after an edit, where threads
    /// are, only the 3D routing is searched in the background, without them where the
    /// front end searches it elsewhere ([`Session::search_routing_elsewhere`])
    /// ([`Analysis::routes_pending`] until it is ready, then the analysis is built
    /// again with it).
    pub fn refresh(&mut self, plugins: &Plugins, editing: bool) {
        self.keep_shown_drawings();
        self.refresh_analysis(plugins);
        self.tell_plugins(plugins);
        self.refresh_index(editing);
    }

    /// The device index of [`Session::refresh`]; the views kept learn the tags it changed.
    pub(crate) fn refresh_index(&mut self, editing: bool) {
        let writes = self.prj.writes();
        // Writes not committed yet reach the index while `editing` only (a drag shows its devices as it goes).
        if self.index_rev == self.history.rev && (!editing || self.index_writes == Some(writes)) {
            return;
        }
        // Committed changes are known by the history; writes not yet committed (a drag) are not: their pages are compared.
        let changes = (self.index_writes.is_some() && writes == self.committed_writes && self.prj.open.is_empty()).then(|| self.history.changes_since(self.index_rev));
        self.index = self.index_db.build_changed(&self.prj, changes.as_ref());
        self.views.index_changed(self.index_db.changed_tags());
        self.index_rev = self.history.rev;
        self.index_writes = Some(writes);
    }

    /// The view `name` of the plugins or the project ([`Plugins::view_of`]) with what the user
    /// chose: the groups it shows and the rows they index. Its rows are kept and brought up to date
    /// here, not when the project changes: a view no pane shows costs nothing. The index is built
    /// first if a committed change has not reached it ([`Session::refresh`]); a view of the analysis
    /// (the numbering units) reads the analysis of the moment and is built again once per analysis;
    /// a view of the messages when they changed.
    pub fn view(&mut self, plugins: &Plugins, name: &str, params: &openecraft_view::ViewParams) -> Result<(openecraft_view::TreeNode, &openecraft_view::ViewRows), String> {
        self.refresh_index(false);
        let def = plugins.view_of(&self.prj, name).ok_or_else(|| openecraft_i18n::tr_fmt!("Unknown view: {}", name).to_string())?;
        let open = openecraft_core::changes::ChangeSet::of_ops(&self.prj.open);
        let history = &self.history;
        let checks = || plugins.checks().map(|c| (c.name.clone(), openecraft_api::params::text(&c.title).to_string())).collect();
        let rows = self.views.rows(&self.prj, &self.index, &self.analysis, checks, def.clone(), history.rev, |rev| history.changes_since(rev), open)?;
        let tree = openecraft_view::tree(&self.prj, &def, rows, params)?;
        Ok((tree, rows))
    }

    /// How many rows the views of [`Session::view`] have evaluated, for tests and benchmarks.
    pub fn views_evaluated(&self) -> usize {
        self.views.evaluated()
    }

    /// Keeps the drawings of the pages shown last loaded and drops those of the others that
    /// are on disk and unchanged (plan 3.27, section 6: the 32 most recent), in the project, its
    /// history and the copy of the folder (`stored`, which shares the pages' cells). A page shown
    /// anew whose drawing could not be read is tried again in all three.
    fn keep_shown_drawings(&mut self) {
        let Some(id) = self.prj.pages.get(self.page).map(|pg| pg.id) else { return };
        let Some(drawings) = self.drawings.clone() else { return };
        if self.shown_pages.last() != Some(id) && self.prj.retry_graphics(id) {
            self.history.retry_graphics(id);
            if let Some(stored) = &mut self.stored {
                stored.retry_graphics(id);
            }
        }
        let mut dropped = false;
        for page in self.shown_also.iter().copied().chain([id]) {
            dropped |= self.shown_pages.show(page);
        }
        // An export or a check that read many pages loaded them all without showing one.
        let read = drawings.loaded();
        if !dropped && read.abs_diff(self.drawings_dropped.0) > DRAWINGS_READ {
            dropped = (self.clock)() >= self.drawings_dropped.1 + DRAWINGS_PAUSE_MS;
        }
        if dropped {
            self.drawings_dropped = (read, (self.clock)());
            // Edited drawings the folder's files hold now (saved) go on disk too: compared again only
            // after a write, not at every page that leaves the list.
            if self.bound_writes != Some(self.store_writes) {
                self.bind_drawings(&drawings);
            }
            // Only drawings of the folder saved to go: one of another folder (the project was
            // saved as, or the page copied) is not read there again.
            let (shown, of): (_, Arc<dyn GraphicsSource>) = (&self.shown_pages, drawings.clone());
            self.prj.unload_graphics(&of, |page| shown.holds(page));
            self.history.unload_graphics(&of, |page| shown.holds(page));
            if let Some(stored) = &mut self.stored {
                stored.unload_graphics(&of, |page| shown.holds(page));
            }
        }
        let changed = drawings.take_changed().len();
        if changed > 0 {
            self.drawings_changed.push(openecraft_i18n::tr_fmt!("Another program changed the drawings of {} pages since the project was opened: they are shown as their files are now", changed));
        }
    }

    /// The pages the front end shows beside the page worked in (second pages, a frozen page,
    /// a page in a window of its own): their drawings stay loaded like those of the pages shown
    /// last ([`Session::refresh`]).
    pub fn show_also(&mut self, pages: Vec<u64>) {
        self.shown_also = pages;
    }

    /// Tells the event handlers of `plugins` what was committed since they were last told: beside the window where there
    /// is a runner ([`Session::set_runner`]), since a plugin program may take long. While they run the next event
    /// waits and gathers what changes, so that events keep their order and none is lost.
    fn tell_plugins(&mut self, plugins: &Plugins) {
        for (_, outcome) in self.telling.finished() {
            match outcome {
                Outcome::Done(errors) => self.refused.extend(errors),
                Outcome::Failed(e) => self.refused.push(e),
                Outcome::Cancelled => {}
            }
        }
        if !self.telling.is_empty() {
            return;
        }
        let event = plugins.change_event(&self.history, self.told);
        self.told = Told::at(&self.history);
        let Some(event) = event else { return };
        let handlers = plugins.event_handlers();
        // The committed project: the open one may hold a drag.
        let Some(runner) = self.runner.clone() else {
            self.refused.extend(openecraft_api::tell(&handlers, self.history.committed(), &event));
            return;
        };
        let (prj, lang) = (self.history.committed().clone(), openecraft_i18n::lang());
        let job = move |_: &Ctx| openecraft_i18n::with_lang(lang, || openecraft_api::tell(&handlers, &prj, &event));
        self.telling.start(&runner, (), openecraft_i18n::tr("Plugins"), job);
    }

    /// Rebuilds the analysis like [`Session::refresh`], but not the device index: a
    /// front end that holds the index while it draws (and puts it back afterwards)
    /// has the next `refresh` build it.
    pub fn refresh_analysis(&mut self, plugins: &Plugins) {
        self.prevent_checks = openecraft_api::prevent::guarding(plugins.checks(), &self.prj).into_iter().cloned().collect();
        self.take_opened();
        self.take_routed();
        self.take_rebuilt(plugins);
        self.take_checked(plugins);
        self.take_reports();
        self.follow_former_keys();
        let lang = openecraft_i18n::lang();
        if self.opening.is_none() && !self.awaiting && self.analysis_outdated(lang) {
            if self.replaced {
                self.open_in_background(plugins.checks().cloned().collect(), plugins.report_list());
            } else {
                match self.runner.clone() {
                    Some(runner) if !std::mem::take(&mut self.build_here) => self.rebuild_beside(&runner, plugins, lang),
                    runner => self.rebuild_here(plugins, lang, runner.as_ref()),
                }
            }
        }
    }

    /// The analysis of the project as it is now, built here at once (the structure; the checks beside the
    /// window where there is a runner) when it is not there yet. A command that writes to the project from the
    /// netlists or the wiring calls it first: the analysis shown may be of an earlier state.
    pub fn analysis_now(&mut self, plugins: &Plugins) {
        let lang = openecraft_i18n::lang();
        if self.opening.is_none() && !self.awaiting && !self.replaced && self.analysis_outdated(lang) {
            self.rebuild_here(plugins, lang, self.runner.clone().as_ref());
        }
    }

    /// The table of report `id` for the analysis shown. Where the checks run beside the window
    /// ([`Session::set_runner`]) it is made there too: `None` until it is ready (the window repaints then),
    /// and the table of an earlier analysis is given meanwhile. Without a runner it is made at once.
    /// A command that writes or exports from the table calls [`Session::analysis_now`] and asks
    /// [`Analysis::report`] itself.
    pub fn report(&self, id: impl Into<ReportId>) -> Option<Arc<Table>> {
        let id = id.into();
        let Some(runner) = &self.runner else { return self.analysis.report(&self.prj, id) };
        let Ok(mut st) = self.reports.lock() else { return self.analysis.report(&self.prj, id) };
        st.wanted.insert(id);
        let earlier = st.tables.get(&id).cloned();
        let an = self.analysis.id;
        if let Some((made_for, table)) = &earlier {
            if *made_for == an {
                return Some(table.clone());
            }
        }
        // While the analysis is being built, or empty, the build brings the table.
        if !self.rebuilding.is_empty() || !self.analysis_current() || an == 0 {
            return earlier.map(|(_, t)| t);
        }
        if st.absent.contains(&(id, an)) {
            return None;
        }
        if st.failed.contains(&(id, an)) {
            return self.analysis.report(&self.prj, id);
        }
        if st.running.get(&id) != Some(&an) {
            let (prj, mut queries, before, reports, lang) = (self.prj.clone(), self.cache.clone(), self.analysis.routing.clone(), self.analysis.reports().to_vec(), openecraft_i18n::lang());
            queries.set_changes(openecraft_core::changes::ChangeSet::default());
            let job = move |ctx: &Ctx| -> Option<Arc<Table>> {
                openecraft_i18n::with_lang(lang, || {
                    if ctx.cancelled() {
                        return None;
                    }
                    let mut analysis = analyse(&prj, &mut queries, Some(&before), reports, |_, _, _| Vec::new(), &|_| {});
                    if ctx.cancelled() {
                        return None;
                    }
                    analysis.make_report(&prj, id);
                    analysis.report(&prj, id)
                })
            };
            st.jobs.start(runner, id, openecraft_i18n::tr("Generating the report"), job);
            st.running.insert(id, an);
        }
        earlier.map(|(_, t)| t)
    }

    /// [`Session::report`] gave `None` because the table is still being made (not because there is none).
    pub fn report_pending(&self, id: impl Into<ReportId>) -> bool {
        let id = id.into();
        self.runner.is_some() && self.reports.lock().is_ok_and(|st| !st.absent.contains(&(id, self.analysis.id)))
    }

    /// The table [`Session::report`] gives for `id` is of the analysis shown, which is of the project as it is now:
    /// what a click on a row may look up in the analysis.
    pub fn report_current(&self, id: impl Into<ReportId>) -> bool {
        let id = id.into();
        if self.runner.is_none() {
            return true;
        }
        self.analysis_current() && self.rebuilding.is_empty() && self.reports.lock().is_ok_and(|st| st.tables.get(&id).is_some_and(|(an, _)| *an == self.analysis.id))
    }

    /// Takes the report tables made beside the window; one that cannot be made there is made here the next time it is asked for.
    fn take_reports(&mut self) {
        let an = self.analysis.id;
        let Ok(mut st) = self.reports.lock() else { return };
        for (id, outcome) in st.jobs.finished() {
            let made_for = st.running.remove(&id).unwrap_or(0);
            match outcome {
                Outcome::Done(Some(table)) if made_for == an => {
                    st.tables.insert(id, (made_for, table));
                }
                Outcome::Done(None) => {
                    st.absent.insert((id, made_for));
                }
                Outcome::Done(_) | Outcome::Cancelled => {}
                Outcome::Failed(_) => {
                    st.failed.insert((id, made_for));
                }
            }
        }
    }

    /// The tables made with the analysis just adopted, which they are of.
    fn adopt_tables(&mut self, tables: Vec<(ReportId, Arc<Table>)>) {
        let an = self.analysis.id;
        let Ok(mut st) = self.reports.lock() else { return };
        let wanted: Vec<ReportId> = st.wanted.iter().copied().collect();
        // The jobs of the analysis before make tables of it.
        for id in wanted {
            st.jobs.cancel(&id);
            st.running.remove(&id);
        }
        st.failed.clear();
        st.absent.clear();
        for (id, table) in tables {
            st.tables.insert(id, (an, table));
        }
    }

    /// Builds the analysis on this thread; with a `runner` only the structure (the views read its
    /// netlists), the checks, which read everything, find their issues on a copy beside the window and the
    /// issues of before stay until then.
    fn rebuild_here(&mut self, plugins: &Plugins, lang: openecraft_i18n::Lang, runner: Option<&Runner>) {
        self.rebuilding.cancel(&());
        self.rebuilding_for = None;
        // The queries take what the edits since their last build changed, not the whole project.
        if let Some(rev) = self.cache_rev {
            self.cache.set_changes(self.history.changes_since(rev));
        }
        let before = ((self.threaded || self.elsewhere) && !std::mem::take(&mut self.route_here)).then(|| self.earlier_routing(false));
        // A cancel holds until the next change: a state seen again later (a language switched back) is checked.
        if self.checks_cancelled.is_some_and(|c| c != (self.history.rev, lang)) {
            self.checks_cancelled = None;
        }
        match runner {
            // The worker of the front end checks the project as it is now, unless its checks were cancelled.
            None if self.checks_elsewhere => {
                self.build_keeping_issues(plugins, before);
                if self.checks_cancelled.is_none() {
                    self.checks_wanted = Some((self.history.rev, lang));
                }
            }
            None => {
                self.analysis = analyse(&self.prj, &mut self.cache, before.as_ref(), plugins.reports_of(&self.prj), |p, a, q| plugins.check_in(q, p, a), &|_| {});
                self.issues_of = Some((self.history.rev, lang));
            }
            Some(runner) => {
                self.build_keeping_issues(plugins, before);
                // The copy is taken after the build: the project has not changed since, so the build of the job
                // takes everything from the queries (no change to compute) and is quick.
                let mut queries = self.cache.clone();
                queries.set_changes(openecraft_core::changes::ChangeSet::default());
                let snapshot = (self.prj.clone(), queries, Some(self.analysis.routing.clone()));
                self.check_beside(runner, plugins, snapshot, lang);
            }
        }
        self.analysis_rev = self.history.rev;
        self.cache_rev = Some(self.history.rev);
        self.stale = false;
        self.analysis_lang = lang;
        self.shown_shape = Some(shape::of(&self.prj));
        self.adopt_tables(Vec::new());
        self.follow_report_blocks();
        if self.analysis.routes_pending && self.routing.is_none() && self.threaded {
            self.route_in_background();
        }
        // A runner that runs at once (no threads) has the issues ready now.
        self.take_checked(plugins);
    }

    /// Builds the analysis without its checks: the issues of before stay until the checks end,
    /// those that point at a place only while the places of the project are the same.
    fn build_keeping_issues(&mut self, plugins: &Plugins, before: Option<openecraft_core::routing3d::Routing>) {
        let shape = self.shown_shape;
        let issues = std::mem::take(&mut self.analysis.issues);
        self.analysis = analyse(&self.prj, &mut self.cache, before.as_ref(), plugins.reports_of(&self.prj), |_, _, _| Vec::new(), &|_| {});
        self.analysis.issues = issues;
        self.drop_misplaced(shape);
    }

    /// Builds the structure of the analysis on a worker of `runner` ([`Session::set_runner`]), for the
    /// revision and language of now, on a copy of the project and of the queries (with the change set since
    /// their last build). The frame shows the analysis it has until the build is adopted
    /// ([`Session::take_rebuilt`]), and only while the places the analysis names still hold the same
    /// objects ([`shape::of`]): after pages, devices or wires were added, deleted or reordered it shows an
    /// empty analysis, so that no reader looks up a place that is not there. A newer revision cancels the
    /// build before at its next step.
    fn rebuild_beside(&mut self, runner: &Runner, plugins: &Plugins, lang: openecraft_i18n::Lang) {
        let rev = self.history.rev;
        if self.rebuilding_for == Some((rev, lang)) && !self.stale {
            return;
        }
        // Taken before the shown analysis is emptied below: the interim routing of the build.
        let before = ((self.threaded || self.elsewhere) && !std::mem::take(&mut self.route_here)).then(|| self.earlier_routing(true));
        if self.analysis.id != 0 && self.shown_shape != Some(shape::of(&self.prj)) {
            self.kept_routing = Some(self.analysis.routing.clone());
            let mut empty = Analysis::default();
            // Those listed so far: the build asks for the reports of the project as it is now.
            empty.set_reports(self.analysis.reports().to_vec());
            let old = std::mem::replace(&mut self.analysis, empty);
            self.discard(old);
            self.shown_shape = None;
            self.issues_of = None;
        }
        self.stale = false;
        // The checks of the analysis before read a state that is gone.
        self.checking.cancel(&());
        let mut queries = self.cache.clone();
        if let Some(from) = self.cache_rev {
            queries.set_changes(self.history.changes_since(from));
        }
        let (prj, reports) = (self.prj.clone(), plugins.report_list());
        let wanted: Vec<ReportId> = self.reports.lock().map(|r| r.wanted.iter().copied().collect()).unwrap_or_default();
        let drawn = plugin_reports_drawn(&self.prj, self.page, &wanted);
        let job = move |ctx: &Ctx| -> Option<Rebuilt> {
            // Stops the build at its next step: the unwinding is caught below and is not a failure.
            let progress = |p: Progress| {
                if ctx.cancelled() {
                    std::panic::resume_unwind(Box::new(Stopped));
                }
                if p.done == 0 {
                    let at = Step::ALL.iter().position(|s| *s == p.step).unwrap_or(0);
                    ctx.progress(at as f32 / Step::ALL.len() as f32, p.step.title());
                }
            };
            let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                openecraft_i18n::with_lang(lang, || {
                    if ctx.cancelled() {
                        return None;
                    }
                    let mut analysis = analyse(&prj, &mut queries, before.as_ref(), reports.of(&prj), |_, _, _| Vec::new(), &progress);
                    make_tables(&mut analysis, &prj, &drawn, || ctx.cancelled());
                    let shape = shape::of(&prj);
                    // For the checks, which start from the queries as built.
                    let mut for_checks = queries.clone();
                    for_checks.set_changes(openecraft_core::changes::ChangeSet::default());
                    let routing = Some(analysis.routing.clone());
                    // The tables the views show are made here, so that they find them when the analysis is shown.
                    let tables = wanted.into_iter().take_while(|_| !ctx.cancelled()).filter_map(|id| analysis.report(&prj, id).map(|t| (id, t))).collect();
                    Some(Rebuilt { analysis, cache: queries, rev, lang, shape, snapshot: (prj, for_checks, routing), tables })
                })
            }));
            match built {
                Ok(r) => r,
                Err(_) if ctx.cancelled() => None,
                Err(e) => std::panic::resume_unwind(e),
            }
        };
        self.rebuilding.start(runner, (), openecraft_i18n::tr("Analysing the project"), job);
        self.rebuilding_for = Some((rev, lang));
        // A runner that runs at once (no threads) has the analysis ready now.
        self.take_rebuilt(plugins);
    }

    /// Drops what the frame no longer needs (an analysis or the queries of a project of a thousand pages take
    /// longer to free than a frame may take) on a thread of its own where there is a runner, which is where
    /// there are threads; a thread that cannot be started drops it here.
    fn discard<T: Send + 'static>(&self, old: T) {
        if self.runner.is_none() {
            return drop(old);
        }
        let slot = Arc::new(Mutex::new(Some(old)));
        let handed = slot.clone();
        if std::thread::Builder::new().spawn(move || drop(handed.lock().ok().and_then(|mut o| o.take()))).is_err() {
            drop(slot.lock().ok().and_then(|mut o| o.take()));
        }
    }

    /// Takes the analysis built beside the window once it is ready: it is shown when it is of the revision
    /// and language of now (and the plugins did not change since), and its checks start. Its queries are
    /// kept either way, so that the next build compares only what changed after it.
    fn take_rebuilt(&mut self, plugins: &Plugins) {
        for (_, outcome) in self.rebuilding.finished() {
            match outcome {
                Outcome::Done(Some(mut r)) if !self.stale => {
                    // A build runs no checks: the results the checks kept since it started (a check job that ended
                    // meanwhile) are newer than those of its copy, so they stay, and its checks start from them.
                    *r.cache.checks_mut() = std::mem::take(self.cache.checks_mut());
                    *r.snapshot.1.checks_mut() = r.cache.checks_mut().clone();
                    let old = std::mem::replace(&mut self.cache, r.cache);
                    self.discard(old);
                    self.cache_rev = Some(r.rev);
                    if r.rev == self.history.rev && r.lang == openecraft_i18n::lang() {
                        let mut analysis = r.analysis;
                        if self.shown_shape == Some(r.shape) {
                            analysis.issues = std::mem::take(&mut self.analysis.issues);
                        }
                        let old = std::mem::replace(&mut self.analysis, analysis);
                        self.discard(old);
                        self.adopt_tables(r.tables);
                        self.analysis_rev = r.rev;
                        self.analysis_lang = r.lang;
                        self.shown_shape = Some(r.shape);
                        self.kept_routing = None;
                        self.follow_report_blocks();
                        if self.analysis.routes_pending && self.routing.is_none() && self.threaded {
                            self.route_in_background();
                        }
                        if let Some(runner) = self.runner.clone() {
                            self.check_beside(&runner, plugins, r.snapshot, r.lang);
                        }
                    }
                }
                // Cancelled, or invalidated since (the plugins changed, the 3D routing came): the next build does it.
                Outcome::Done(_) | Outcome::Cancelled => {}
                // Built here, where a failure shows.
                Outcome::Failed(_) => self.build_here = true,
            }
        }
        if self.rebuilding.is_empty() {
            self.rebuilding_for = None;
        }
        self.take_checked(plugins);
    }

    /// Report blocks that follow the project get pages for the rows added or removed, in the undo step of
    /// the change (or the undo) that moved the rows: a step of their own would come back after every undo.
    /// The pages are typed ops (the ops of what `report_blocks::follow` did to a copy): joined to the last step when no
    /// edit is pending, otherwise kept open for the commit of that edit.
    fn follow_report_blocks(&mut self) {
        // Read first: the project is copied only when a block gets pages, not after every edit (roadmap 1.2).
        if !openecraft_core::report_blocks::outdated(&self.prj, &self.analysis) {
            return;
        }
        openecraft_core::engine::stats::cloned_project();
        let mut next = Project::clone(&self.prj);
        // A write is counted only for pages added or removed: one that changes nothing would hold back
        // the checks in a worker until a commit ([`Session::check_request`]).
        if openecraft_core::report_blocks::follow(&mut next, &self.analysis) == 0 {
            return;
        }
        let ops: Vec<Op> = openecraft_core::engine::diff(&self.prj, &next).into_iter().map(Op::Typed).collect();
        if ops.is_empty() {
            return;
        }
        if !self.prj.open.is_empty() || self.prj.writes() != self.committed_writes {
            _ = self.apply_ops(ops);
            return;
        }
        self.prj.changed();
        if self.prj.project.apply_step(&ops).is_err() {
            return;
        }
        match self.history.try_track_ops(&self.prj, ops, "follow_report_blocks") {
            Ok(true) => self.history.join_last(),
            Ok(false) => {}
            // No step holds the pages: they are taken back, the project stays as committed.
            Err(_) => self.history.drop_uncommitted(&mut self.prj.project),
        }
    }

    /// Accepted messages stored by the key their finding had before its check named its objects
    /// ([`openecraft_core::issue::Issue::former_key`], roadmap 2.34) get the key it has now, and those
    /// stored by it are marked for file format 11 (`checks::follow_former_keys`), once the
    /// issues of the project as it is are known, in the undo step before (as the pages of report blocks
    /// do): a step of their own would come back after every undo.
    fn follow_former_keys(&mut self) {
        if self.prj.check_settings.accepted.is_empty() || !self.issues_current() || self.analysis_rev != self.history.rev {
            return;
        }
        // Called in every frame: the issues are read once.
        if self.keys_followed == self.issues_of {
            return;
        }
        self.keys_followed = self.issues_of;
        if !openecraft_core::checks::former_keys_to_follow(&self.prj, &self.analysis.issues) {
            return;
        }
        openecraft_core::engine::stats::cloned_project();
        let mut next = Project::clone(&self.prj);
        if openecraft_core::checks::follow_former_keys(&mut next, &self.analysis.issues) == 0 {
            return;
        }
        let ops: Vec<Op> = openecraft_core::engine::diff(&self.prj, &next).into_iter().map(Op::Typed).collect();
        // An edit still open takes them in its step.
        if ops.is_empty() || !self.prj.open.is_empty() || self.prj.writes() != self.committed_writes {
            if !ops.is_empty() {
                _ = self.apply_ops(ops);
            }
            return;
        }
        self.prj.changed();
        if self.prj.project.apply_step(&ops).is_err() {
            return;
        }
        match self.history.try_track_ops(&self.prj, ops, "follow_former_keys") {
            Ok(true) => self.history.join_last(),
            Ok(false) => {}
            Err(_) => self.history.drop_uncommitted(&mut self.prj.project),
        }
    }

    /// The checks run beside the window ([`Session::set_runner`]): the front end tells it
    /// by `runner`; without one they run in `refresh`.
    pub fn set_runner(&mut self, runner: Option<Runner>) {
        self.runner = runner;
    }

    /// There is a runner for the checks ([`Session::set_runner`]).
    pub fn has_runner(&self) -> bool {
        self.runner.is_some()
    }

    /// The checks of the analysis shown are running beside the window: its issues are
    /// those of an earlier state until they end.
    pub fn checking(&self) -> bool {
        !self.checking.is_empty() || !self.rebuilding.is_empty() || self.checks_in_worker()
    }

    /// Without threads (the browser) the front end runs the checks in a worker, where they
    /// do not stop the window and are cancelled by stopping it: after an edit the analysis
    /// is built here without them, the issues before stay, and the front end sends
    /// [`Session::check_request`] to the worker and hands its answer to
    /// [`Session::checks_found`]. Switched off (the worker failed), a job not answered yet
    /// runs here. Ignored after the worker refused a job of this project
    /// ([`crate::worker::refused`]).
    pub fn check_elsewhere(&mut self, on: bool) {
        self.checks_offered = on;
        let on = on && !self.checks_refused;
        if self.checks_elsewhere == on {
            return;
        }
        self.checks_elsewhere = on;
        if !on && (self.checks_wanted.take().is_some() | self.checks_asked.take().is_some()) {
            self.invalidate();
        }
    }

    /// The checks of the analysis shown are to run in the worker or run there
    /// ([`Session::check_elsewhere`]): they are cancelled by stopping it.
    pub fn checks_in_worker(&self) -> bool {
        self.checks_wanted.is_some() || self.checks_asked.is_some()
    }

    /// The checks of the analysis shown are to run in the worker: the number of the job
    /// and its input ([`crate::worker::check_input`]) to send there, for the plugins and the
    /// language of now. A job sent before is of an earlier state: its answer is ignored.
    /// While the 3D routing is searched elsewhere the checks wait for the analysis built
    /// with it ([`Session::routing_found`]), so that the worker does not search it too, and
    /// while the project has writes not committed yet (a drag, a field being typed in), so
    /// that the worker checks the project the analysis was built of.
    pub fn check_request(&mut self, plugins: &Plugins) -> Option<(u64, String)> {
        let (rev, lang) = self.checks_wanted?;
        if !self.checks_elsewhere || self.awaiting || (self.elsewhere && (self.analysis.routes_pending || self.asked.is_some())) {
            return None;
        }
        if self.prj.writes() != self.committed_writes || !self.prj.open.is_empty() {
            return None;
        }
        self.checks_wanted = None;
        if rev != self.history.rev || rev != self.analysis_rev || lang != self.analysis_lang || lang != openecraft_i18n::lang() {
            return None;
        }
        let Ok(input) = crate::worker::check_input(&self.prj, plugins, &self.cache, lang) else {
            self.check_here(plugins);
            return None;
        };
        static JOBS: AtomicU64 = AtomicU64::new(0);
        let job = JOBS.fetch_add(1, Ordering::Relaxed) + 1;
        self.checks_asked = Some((job, rev, lang));
        Some((job, input))
    }

    /// The job of [`Session::check_request`] is of another project than the one before
    /// (opened since): the worker stops the one it runs at once. Once per project.
    pub fn checks_of_another_project(&mut self) -> bool {
        std::mem::take(&mut self.checks_replaced)
    }

    /// The number of the job checking in the worker ([`Session::check_request`]).
    pub fn checks_asked(&self) -> Option<u64> {
        self.checks_asked.map(|(job, _, _)| job)
    }

    /// The answer of the worker to job `job` ([`Session::check_request`]): the issues it
    /// found ([`crate::worker::read_issues`]) replace those shown when they are of the analysis
    /// shown. A job that failed there runs here; one the worker refused
    /// ([`crate::worker::refused`]) too, and so do the checks of this project from then on.
    pub fn checks_found(&mut self, job: u64, answer: Result<String, String>, plugins: &Plugins) {
        let Some((asked, rev, lang)) = self.checks_asked else { return };
        if asked != job {
            return;
        }
        self.checks_asked = None;
        let shown = rev == self.analysis_rev && lang == self.analysis_lang;
        match answer.and_then(|text| crate::worker::read_issues(&text)) {
            Ok(mut issues) if shown => {
                issues.sort_by_key(|i| i.severity);
                self.analysis.issues = issues;
                self.issues_of = Some((rev, lang));
                self.follow_former_keys();
            }
            Ok(_) => self.drop_misplaced(self.shown_shape),
            Err(error) => {
                let now = (self.analysis_rev, self.analysis_lang);
                let wanted_now = self.checks_wanted == Some(now);
                if crate::worker::refused(&error) {
                    self.checks_refused = true;
                    self.checks_elsewhere = false;
                    self.checks_wanted = None;
                } else if wanted_now {
                    // The analysis shown was built again since: the worker checks it.
                    return;
                }
                if (shown || wanted_now) && self.analysis_current() {
                    self.checks_wanted = None;
                    self.check_here(plugins);
                }
            }
        }
    }

    /// The worker lost the job checking (it was stopped or started again): it is sent
    /// again if it is still of the analysis shown.
    pub fn checks_lost(&mut self) {
        if let Some((_, rev, lang)) = self.checks_asked.take() {
            if rev == self.analysis_rev && lang == self.analysis_lang {
                self.checks_wanted = Some((rev, lang));
            }
        }
    }

    /// Cancels the checks in the worker ([`Session::checks_in_worker`]; the front end stops
    /// it): the issues shown stay those of an earlier state until the next change checks
    /// the project again.
    pub fn cancel_checks(&mut self) {
        if self.checks_wanted.take().is_some() | self.checks_asked.take().is_some() {
            self.checks_cancelled = Some((self.analysis_rev, self.analysis_lang));
        }
        self.drop_misplaced(self.shown_shape);
    }

    /// Drops the issues that point at a place when they were found in a project of another
    /// shape than now (`shape`, [`shape::of`]): pages, devices or wires were added, deleted or
    /// reordered since, so their places may hold other objects.
    fn drop_misplaced(&mut self, shape: Option<u64>) {
        if shape != Some(shape::of(&self.prj)) {
            self.analysis.issues.retain(|i| i.target.is_none());
        }
    }

    /// A check run of a part of the project can bring the messages of that part up to date: the
    /// messages shown are of an earlier state (the checks were cancelled or still run) while the
    /// analysis shown is that of the project as it is now, no build runs and no edit is open.
    pub fn can_check_scoped(&self) -> bool {
        !self.issues_current()
            && self.analysis.id != 0
            && self.analysis_rev == self.history.rev
            && self.analysis_lang == openecraft_i18n::lang()
            && !self.stale
            && self.rebuilding_for.is_none()
            && !self.has_open_ops()
            && self.shown_shape == Some(shape::of(&self.prj))
    }

    /// A check run of a scope on the analysis shown (roadmap F15.3, `Plugins::check_run`): the
    /// messages of the scope are found again in the project as it is now, the others stay as the
    /// earlier state gave them (those pointing at a place only while the places are the same,
    /// [`Session::drop_misplaced`]). The messages stay marked as of an earlier state
    /// ([`Session::issues_current`]); the next check of the whole project replaces them all.
    /// False, changing nothing, when [`Session::can_check_scoped`] says no.
    pub fn check_scoped(&mut self, plugins: &Plugins, run: &openecraft_api::CheckRun) -> bool {
        if !self.can_check_scoped() {
            return false;
        }
        self.drop_misplaced(self.shown_shape);
        self.analysis.issues = plugins.check_run(&self.prj, &self.analysis, run, &self.analysis.issues);
        true
    }

    /// Runs the checks of the analysis shown here.
    fn check_here(&mut self, plugins: &Plugins) {
        let mut issues = plugins.check_in(self.cache.checks_mut(), &self.prj, &self.analysis);
        issues.sort_by_key(|i| i.severity);
        self.analysis.issues = issues;
        self.issues_of = Some((self.analysis_rev, self.analysis_lang));
    }

    /// The issues shown were found in the analysis shown: false while its checks run or
    /// after they were cancelled, when they are those of an earlier state (or fewer), so
    /// that an accepted issue missing from them may still hold.
    pub fn issues_current(&self) -> bool {
        self.issues_of == Some((self.analysis_rev, self.analysis_lang))
    }

    /// The issues shown are of an earlier state and no check runs that brings the current
    /// ones (its checks were cancelled): the front ends mark them and offer to check again
    /// ([`Session::plugins_changed`]).
    pub fn issues_outdated(&self) -> bool {
        !self.issues_current() && !self.checking()
    }

    /// The ids of the accepted issues the checks no longer report; `None` while the issues
    /// shown are not those of the analysis shown ([`Session::issues_current`]): then it is not
    /// known whether an accepted issue is still reported.
    pub fn stale_accepted(&self) -> Option<Vec<String>> {
        self.issues_current().then(|| openecraft_core::checks::stale_accepted(&self.prj, &self.analysis.issues).into_iter().map(|a| a.id.clone()).collect())
    }

    /// Starts the checks of the analysis just built (its reports are those of the project) on `snapshot` (the project, the queries and the routing
    /// of the state before as the analysis took them), for the revision and language of now. They
    /// cancel the checks of the analysis before and stop at their own next check once cancelled
    /// (a newer revision).
    fn check_beside(&mut self, runner: &Runner, plugins: &Plugins, snapshot: (Project, QueryDb, Option<openecraft_core::routing3d::Routing>), lang: openecraft_i18n::Lang) {
        let (prj, mut cache, before) = snapshot;
        let (checks, reports, rev) = (plugins.checks().cloned().collect::<Vec<Check>>(), self.analysis.reports().to_vec(), self.history.rev);
        let job = move |ctx: &Ctx| {
            let mut checked = Checked { issues: Vec::new(), queries: CheckQueries::default(), rev, lang };
            openecraft_i18n::with_lang(lang, || {
                if ctx.cancelled() {
                    return;
                }
                let an = analyse(&prj, &mut cache, before.as_ref(), reports, |_, _, _| Vec::new(), &|_| {});
                if ctx.cancelled() {
                    return;
                }
                let cancelled = || ctx.cancelled();
                let Some(mut issues) = openecraft_api::run_checks_until(cache.checks_mut(), &checks, &prj, &an, &cancelled) else { return };
                issues.sort_by_key(|i| i.severity);
                checked.issues = issues;
                checked.queries = std::mem::take(cache.checks_mut());
            });
            checked
        };
        self.checking.start(runner, (), openecraft_i18n::tr("Checking the project"), job);
    }

    /// Takes the issues the checks found beside the window once they are ready: they replace
    /// those of the analysis shown when they are of its revision and language (otherwise
    /// the analysis after is being checked). A check that failed beside the window runs here.
    fn take_checked(&mut self, plugins: &Plugins) {
        for (_, outcome) in self.checking.finished() {
            match outcome {
                Outcome::Done(c) => {
                    *self.cache.checks_mut() = c.queries;
                    if c.rev == self.analysis_rev && c.lang == self.analysis_lang {
                        self.analysis.issues = c.issues;
                        self.issues_of = Some((c.rev, c.lang));
                    }
                }
                Outcome::Cancelled => {}
                // Run here, where a failure shows.
                // Only for the state shown; otherwise the next job does it.
                Outcome::Failed(_) if self.analysis_rev == self.history.rev && self.analysis_lang == openecraft_i18n::lang() => self.check_here(plugins),
                Outcome::Failed(_) => {}
            }
        }
    }

    /// The analysis needs a build: the language, the plugins or the project (revision)
    /// changed. The queries of the cache then take from the build what they have to
    /// compute again (an edit that is undone before the frame computes nothing).
    fn analysis_outdated(&self, lang: openecraft_i18n::Lang) -> bool {
        // A build beside the window that started for a stale analysis (plugins, routing) is not adopted yet.
        self.stale || self.analysis_lang != lang || self.analysis_rev != self.history.rev || self.rebuilding_for.is_some()
    }

    /// The routing the next build starts from: that of the analysis shown, or of the one that was emptied
    /// for a changed shape of the project (`keep`: a copy, the build beside the window is not adopted yet).
    fn earlier_routing(&mut self, keep: bool) -> openecraft_core::routing3d::Routing {
        if self.analysis.id == 0 {
            let kept = if keep { self.kept_routing.clone() } else { self.kept_routing.take() };
            return kept.unwrap_or_default();
        }
        if keep {
            self.analysis.routing.clone()
        } else {
            std::mem::take(&mut self.analysis.routing)
        }
    }

    /// The analysis is of the project and the language as they are now.
    pub fn analysis_current(&self) -> bool {
        !self.analysis_outdated(openecraft_i18n::lang())
    }

    /// The query databases of the analysis, for counters.
    pub fn queries(&self) -> &QueryDb {
        &self.cache
    }

    /// The value of a property as `properties::get` gives it; a block property is computed again
    /// only when something its format read changed since it was last asked for (roadmap 2.7 PR 7).
    pub fn block_value(&self, obj: &openecraft_core::properties::Object, key: &str) -> String {
        self.values().get(obj, key)
    }

    /// The values of the project as the front ends read them: block properties kept between
    /// edits ([`Session::block_value`]), synced with the project first and when a setting of this
    /// computer changed, which a format may show (`settings::stamp`, as the reports).
    /// A changed language is seen by `BlockValues::get` itself.
    pub fn values(&self) -> openecraft_core::block_format::queries::Reader<'_> {
        let generation = (self.prj.generation(), openecraft_core::settings::stamp());
        if self.block_values_gen.get() != Some(generation) {
            if let Ok(mut values) = self.block_values.try_borrow_mut() {
                values.sync(&self.prj);
                self.block_values_gen.set(Some(generation));
            }
        }
        openecraft_core::block_format::queries::Reader::kept(&self.prj, &self.block_values)
    }

    /// The block properties computed by [`Session::block_value`] since the project was opened.
    pub fn block_values_computed(&self) -> usize {
        self.block_values.borrow().computed()
    }

    /// Where the analysis of the project just opened is while it is built in the
    /// background: the editor shows it instead of the project.
    pub fn opening(&self) -> Option<Progress> {
        if self.awaiting {
            return Some(Progress { step: Step::Routing, done: 0, total: 0 });
        }
        let o = self.opening.as_ref()?;
        Some(o.shared.lock().ok().map(|b| b.progress).unwrap_or(STARTED))
    }

    /// The front end shows the loading screen of [`Session::opening`] (fully drawn,
    /// not only laid out): without threads the build, which stops the window until it
    /// is done, runs at the next `refresh`, so that the screen stays meanwhile.
    pub fn opening_shown(&mut self) {
        self.shown = self.waiting.is_some();
    }

    /// Refreshes until the project just opened is analysed, as the window does while it
    /// shows the loading screen (benchmarks and tests that start from an open project).
    pub fn wait_opened(&mut self, plugins: &Plugins) {
        self.refresh(plugins, false);
        while self.opening().is_some() {
            self.opening_shown();
            std::thread::sleep(std::time::Duration::from_millis(10));
            self.refresh(plugins, false);
        }
    }

    /// Starts building the analysis of the project on another thread, or (without
    /// threads) has the next `refresh` build it once the loading screen was shown
    /// ([`Session::opening_shown`]).
    fn open_in_background(&mut self, checks: Vec<Check>, reports: ReportList) {
        // Without threads the build waits for the loading screen; the worker of the front end runs the checks.
        let checks_elsewhere = self.checks_elsewhere && !self.threaded;
        let checks = if checks_elsewhere { Vec::new() } else { checks };
        let shared = Arc::new(Mutex::new(Built { progress: STARTED, result: None }));
        let (rev, lang) = (self.history.rev, openecraft_i18n::lang());
        let prj = self.prj.clone();
        let drawn = plugin_reports_drawn(&self.prj, self.page, &[]);
        let mut cache = std::mem::take(&mut self.cache);
        self.cache_rev = None;
        self.checking.cancel(&());
        self.rebuilding.cancel(&());
        self.rebuilding_for = None;
        let job = {
            let shared = shared.clone();
            move || {
                let progress = |p| {
                    if let Ok(mut b) = shared.lock() {
                        b.progress = p;
                    }
                };
                let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    openecraft_i18n::with_lang(lang, || {
                        let mut an = analyse(&prj, &mut cache, None, reports.of(&prj), |p, a, q| openecraft_api::run_checks_in(q, &checks, p, a), &progress);
                        make_tables(&mut an, &prj, &drawn, || false);
                        (an, cache)
                    })
                }));
                if let Ok(mut b) = shared.lock() {
                    b.result = Some(built.map_err(|_| ()));
                }
            }
        };
        if self.threaded {
            std::thread::spawn(job);
        } else {
            self.waiting = Some(Box::new(job));
            self.shown = false;
        }
        self.opening = Some(Opening { rev, lang, checks_elsewhere, shared });
    }

    /// Takes the analysis built in the background once it is ready (or builds it,
    /// without threads, once the loading screen was shown). One built for an earlier
    /// state or language is dropped and the next `refresh` builds it again.
    fn take_opened(&mut self) {
        if std::mem::take(&mut self.shown) {
            if let Some(job) = self.waiting.take() {
                job();
            }
        }
        let Some(o) = &self.opening else { return };
        let Some(result) = o.shared.lock().ok().and_then(|mut b| b.result.take()) else { return };
        let (rev, lang, checks_elsewhere) = (o.rev, o.lang, o.checks_elsewhere);
        self.opening = None;
        match result {
            Ok((analysis, cache)) => {
                self.cache = cache;
                self.cache_rev = Some(rev);
                if rev == self.history.rev && lang == openecraft_i18n::lang() {
                    self.analysis = analysis;
                    self.analysis_rev = rev;
                    self.stale = false;
                    self.analysis_lang = lang;
                    self.shown_shape = Some(shape::of(&self.prj));
                    self.replaced = false;
                    if !checks_elsewhere {
                        self.issues_of = Some((rev, lang));
                    } else if self.checks_elsewhere {
                        self.checks_wanted = Some((rev, lang));
                    } else {
                        // The worker stopped meanwhile: the next build checks here.
                        self.invalidate();
                    }
                } else {
                    // Of another state or language: its routing is searched anew.
                    self.searched = false;
                }
            }
            // Built again here, where a failure shows.
            Err(_) => self.replaced = false,
        }
    }

    /// Searches the 3D routing of the project as it is now on another thread (see
    /// [`Session::refresh`]).
    fn route_in_background(&mut self) {
        let shared = Arc::new(Mutex::new(None));
        let (prj, mut cache, lang) = (self.prj.clone(), self.cache.clone(), openecraft_i18n::lang());
        let out = shared.clone();
        std::thread::spawn(move || {
            let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                openecraft_i18n::with_lang(lang, || cache.analyse(&prj));
                cache
            }));
            if let Ok(mut o) = out.lock() {
                *o = Some(built.map_err(|_| ()));
            }
        });
        self.routing = Some(shared);
    }

    /// Takes the 3D routing searched in the background once it is ready; the next
    /// `refresh` builds the analysis again with it (or, if the project changed in the
    /// meantime, searches again).
    fn take_routed(&mut self) {
        let Some(shared) = &self.routing else { return };
        let Some(result) = shared.lock().ok().and_then(|mut r| r.take()) else { return };
        self.routing = None;
        match result {
            Ok(cache) => self.cache.keep_routing(cache),
            Err(()) => self.route_here = true,
        }
        self.invalidate();
    }

    /// The 3D routing is being searched in the background or elsewhere.
    pub fn routing(&self) -> bool {
        self.routing.is_some() || self.asked.is_some()
    }

    /// What an analysis of the project as it is now needs on another thread (an
    /// export): the project, the cache and the reports and checks of `plugins`.
    pub fn snapshot(&self, plugins: &Plugins) -> Snapshot {
        Snapshot {
            prj: self.prj.clone(),
            cache: self.cache.clone(),
            checks: plugins.checks().cloned().collect(),
            reports: plugins.report_list(),
            lang: openecraft_i18n::lang(),
        }
    }

    /// The next `refresh` rebuilds the analysis (plugins changed).
    pub fn invalidate(&mut self) {
        self.stale = true;
    }

    /// The plugins were switched on or off, or the user asks to check again: the next
    /// `refresh` builds and checks the project, also after its checks were cancelled
    /// ([`Session::cancel_checks`]).
    pub fn plugins_changed(&mut self) {
        self.checks_cancelled = None;
        self.invalidate();
    }

    /// Takes back the last step and drops the edit still open. With no step to take back the open
    /// edit alone is dropped: the project goes back to the committed one. The current page stays
    /// inside the project: the panes drawn later in the frame read it (a page added by the step is gone).
    pub fn undo(&mut self) {
        if !self.prj.open.is_empty() && !self.history.can_undo() {
            self.drop_open();
        } else {
            self.prj.open.clear();
            // The history applies the step: not a write to compare at the next commit.
            self.prj.changed();
            self.refused.extend(self.history.undo(&mut self.prj.project));
        }
        self.clamp_page();
    }

    /// Takes the newest step back for good, the redo steps as they were at `mark` ([`History::take_back_batch`]):
    /// a step made on trial that turned out not to be wanted (the symbols of a part put into the project to place it,
    /// then nothing placed). Gives whether there was one.
    pub fn take_back(&mut self, mark: openecraft_core::history::BatchMark) -> bool {
        self.prj.open.clear();
        self.prj.changed();
        let taken = self.history.take_back_batch(&mut self.prj.project, mark);
        self.clamp_page();
        taken
    }

    /// Applies the step taken back last again; the current page stays inside the project as in [`Self::undo`].
    pub fn redo(&mut self) {
        self.prj.open.clear();
        self.prj.changed();
        self.refused.extend(self.history.redo(&mut self.prj.project));
        self.clamp_page();
    }

    /// Whether the items of page `page` may be changed: not released, not generated
    /// (reports, mounting layouts), not read only for this user (locked by another user
    /// of a shared project, a viewer).
    pub fn may_edit_page(&self, page: usize, read_only: bool) -> bool {
        self.prj.pages.get(page).is_some_and(|p| p.is_editable()) && !read_only
    }

    /// Whether page `page` may be deleted: not the last one, not released, not locked
    /// by another user of a shared project.
    pub fn may_delete_page(&self, page: usize, locked_by_other: bool) -> bool {
        self.prj.pages.len() > 1 && self.prj.pages.get(page).is_some_and(|p| !p.locked) && !locked_by_other
    }

    /// What deleting page `page` loses: its items (a document page counts its file);
    /// an empty page is deleted without asking. For the delete command: it takes the drawn
    /// fields of the page.
    pub fn page_items(&self, page: usize) -> usize {
        self.page_items_with(page, |p| Some(p.graphics())).unwrap_or(0)
    }

    /// [`Self::page_items`] for painting (the confirmation of the delete): none while the drawn
    /// fields of the page are not loaded, so that it never waits.
    pub fn page_items_ready(&self, page: usize) -> Option<usize> {
        self.page_items_with(page, Page::graphics_ready)
    }

    fn page_items_with<'a>(&'a self, page: usize, drawn: impl FnOnce(&'a Page) -> Option<PageGraphics<'a>>) -> Option<usize> {
        let p = self.prj.pages.get(page)?;
        // Every drawn field, from the one list of them, so that a new one is counted too.
        let (document, shapes, dimensions, images, ref_drawings) = drawn(p)?.parts();
        let drawn = usize::from(document.is_some()) + shapes.len() + dimensions.len() + images.len() + ref_drawings.len();
        Some(drawn + p.symbols.len() + p.wires.len() + p.texts.len() + p.conn_defs.len() + p.cable_defs.len() + p.junctions.len() + p.macro_boxes.len() + p.structure_boxes.len() + p.regions.len())
    }
}

/// The project and what its analysis needs, taken to another thread
/// ([`Session::snapshot`]).
pub struct Snapshot {
    pub prj: Project,
    cache: QueryDb,
    checks: Vec<Check>,
    pub reports: ReportList,
    lang: openecraft_i18n::Lang,
}

impl Snapshot {
    /// The query databases the analysis of the snapshot runs on.
    pub fn queries(&self) -> &QueryDb {
        &self.cache
    }

    /// The analysis of the project with the reports and the issues of the checks, in
    /// the language of the editor when the snapshot was taken.
    pub fn analyse(&mut self) -> Analysis {
        let Snapshot { prj, cache, checks, reports, lang } = self;
        openecraft_i18n::with_lang(*lang, || analyse(prj, cache, None, reports.of(prj), |p, a, q| openecraft_api::run_checks_in(q, checks.iter(), p, a), &|_| {}))
    }
}

/// The 3D routing of a project (as JSON) in a language, for the analysis of the same
/// project elsewhere ([`Session::await_routing`], [`Session::routing_found`]): the
/// worker of a web page runs it, where a search would stop the page.
/// `prebuilt`: a routing of the project from the build of the page (none: empty); it
/// is taken instead of a search if it is of the wiring of the project.
pub fn search_routing(project: &str, lang: &str, prebuilt: &str) -> Result<String, String> {
    let prj = Project::read_json(project)?;
    let lang = openecraft_i18n::Lang::from_code(lang).ok_or_else(|| openecraft_i18n::tr_fmt!("Unknown language: {}", lang))?;
    let mut cache = QueryDb::default();
    if !prebuilt.is_empty() {
        // One that cannot be read is searched.
        let _ = cache.adopt_routing(prebuilt);
    }
    openecraft_i18n::with_lang(lang, || cache.analyse(&prj));
    cache.routing_searched().ok_or_else(|| openecraft_i18n::tr("Loading…").to_string())
}

/// The analysis of `prj` with the reports and the issues `check` finds, telling
/// `progress` each step; with `before`, the 3D routing is not searched
/// ([`QueryDb::analyse_kept`]).
pub fn analyse(prj: &Project, cache: &mut QueryDb, before: Option<&openecraft_core::routing3d::Routing>, reports: impl IntoIterator<Item = Report>, check: impl Fn(&Project, &Analysis, &mut openecraft_core::ext::CheckQueries) -> Vec<Issue>, progress: &(dyn Fn(Progress) + Sync)) -> Analysis {
    let mut an = match before {
        Some(before) => cache.analyse_kept_progress(prj, before, progress),
        None => cache.analyse_progress(prj, progress),
    };
    an.set_reports(reports);
    progress(Progress { step: Step::Checks, done: 0, total: 0 });
    an.issues = check(prj, &an, cache.checks_mut());
    an.issues.sort_by_key(|i| i.severity);
    an
}

/// The question before an action drops unsaved changes (a new or opened project,
/// closing the window): the action waits for the answer, after Save until the save
/// has finished.
#[derive(Debug)]
pub struct Guard<A> {
    pending: Option<A>,
    saving: bool,
    /// The last save of the question ended with changes left (cancelled or failed).
    pub not_saved: bool,
}

impl<A> Default for Guard<A> {
    fn default() -> Self {
        Guard { pending: None, saving: false, not_saved: false }
    }
}

impl<A> Guard<A> {
    /// The action runs now (returned) unless it would drop unsaved changes: then it
    /// waits for the answer.
    pub fn request(&mut self, dirty: bool, action: A) -> Option<A> {
        if !dirty {
            return Some(action);
        }
        self.pending = Some(action);
        self.saving = false;
        self.not_saved = false;
        None
    }

    /// The action waiting for the answer.
    pub fn pending(&self) -> Option<&A> {
        self.pending.as_ref()
    }

    /// Discard: the waiting action runs.
    pub fn discard(&mut self) -> Option<A> {
        self.saving = false;
        self.pending.take()
    }

    pub fn cancel(&mut self) {
        self.pending = None;
        self.saving = false;
    }

    /// Save was chosen: the action waits for the save.
    pub fn save(&mut self) {
        self.saving = self.pending.is_some();
        self.not_saved = false;
    }

    /// A save is running for the question.
    pub fn saving(&self) -> bool {
        self.saving
    }

    /// Call after a save attempt and every frame while saving (`busy`: a save on a
    /// server is still running). Returns the action once the project is clean; a save
    /// that ended with changes left keeps the question open.
    pub fn after_save(&mut self, dirty: bool, busy: bool) -> Option<A> {
        if !self.saving {
            return None;
        }
        if !dirty {
            self.saving = false;
            return self.pending.take();
        }
        if !busy {
            self.saving = false;
            self.not_saved = true;
        }
        None
    }
}

fn first_schematic(prj: &Project) -> usize {
    prj.pages.iter().position(|p| p.kind == PageKind::Schematic).unwrap_or(0)
}

/// The author the revision lines of library items name: the identity the user set
/// (`settings::IDENTITY`, Settings › General), else the login name.
pub fn default_author() -> String {
    openecraft_core::settings::identity_or(&openecraft_core::store::history::login_name())
}

/// The writer of the revision lines of the editor's project, naming [`default_author`].
fn editor_writer() -> Writer {
    let mut w = Writer::editor();
    w.author = default_author();
    w
}

/// Syncs the ids of the devices of the whole project ([`Project::sync_device_ids`]), counted.
fn sync_ids(prj: &mut Project) {
    openecraft_core::engine::stats::synced_ids();
    prj.sync_device_ids();
}

/// `op` moves, turns or mirrors a symbol: it gives no device, name or structure level and takes none away.
fn moves_symbols(op: &Op) -> bool {
    use openecraft_core::engine::PropRef;
    matches!(op, Op::Typed(TypedOp::SetProp { prop: PropRef::SymbolPos | PropRef::SymbolRot | PropRef::SymbolMirror, .. }))
}

mod library_files;
pub use library_files::{LibraryFiles, LIBRARY_FILES};

#[cfg(any(test, feature = "test-support"))]
mod test_support;
#[cfg(any(test, feature = "test-support"))]
pub use test_support::TestEdit;

#[cfg(test)]
mod tests;
