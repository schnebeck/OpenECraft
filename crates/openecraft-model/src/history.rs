//! Undo / redo of a project: every committed change of the project (from the canvas, the
//! property panel, dialogs, commands, ...) is one undo step of typed ops. A thin wrapper over the
//! [`Engine`]: a front end applies its ops to its working project and hands them to
//! [`History::track_ops`], which makes them one transaction with the derived state the fixups
//! wrote beside them (`docs/roadmap/plans/2-3-operations.md`).

use crate::changes::{ChangeSet, Objects};
use crate::engine::{ClientId, Engine, Log, Op, Origin, Past, Txn};
use crate::model::Project;

pub const MAX_STEPS: usize = 200;
/// Revisions whose change sets are kept (`History::changes_since`).
const MAX_CHANGES: usize = 512;

/// The redo steps before a batch ([`History::batch_mark`]).
pub struct BatchMark {
    redo: Vec<Txn>,
    ids: Vec<u64>,
}

pub struct History {
    /// Owns the committed project, the steps and the log.
    engine: Engine,
    /// Ids of the states around the steps, parallel to the engine's stacks (oldest first).
    undo: Vec<u64>,
    redo: Vec<u64>,
    /// Id of the committed state: undo and redo bring back the id of the state they
    /// restore, so a state can be recognised (e.g. the saved one).
    state: u64,
    next_state: u64,
    /// Incremented on every change; used to invalidate caches.
    pub rev: u64,
    /// What each revision after the first changed, with its objects, oldest first, and the log entry last looked at.
    changes: Vec<(u64, ChangeSet, Objects)>,
    seen: u64,
    /// Recorded with the next steps in the log; the front end sets them.
    pub client: ClientId,
    pub origin: Origin,
    /// The core has no clock on wasm: the front end sets the time of the next steps.
    pub time_ms: u64,
    /// The working project holds nothing but the next ops beyond the committed one, apart from
    /// the fields beside its objects ([`History::set_known`]).
    known: bool,
    /// Most undo steps kept (`settings::UNDO_STEPS`), and where it comes from: read from
    /// the committed project at every new step when the front end gives it.
    limit: usize,
    limit_of: Option<fn(&Project) -> usize>,
    /// The engine holds one step beyond the limit, the oldest, which undo does not reach:
    /// kept after a new step so that [`History::join_last`] still finds the step before it.
    spare: bool,
}

impl History {
    pub fn new(prj: &Project) -> History {
        History {
            engine: Engine::new(prj.clone()).with_limit(MAX_STEPS + 1),
            undo: Vec::new(),
            redo: Vec::new(),
            state: 1,
            next_state: 2,
            rev: 1,
            changes: Vec::new(),
            seen: 0,
            client: ClientId::default(),
            origin: Origin::default(),
            time_ms: 0,
            known: false,
            limit: MAX_STEPS,
            limit_of: None,
            spare: false,
        }
    }

    /// The most undo steps kept.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Keeps at most `steps` undo steps, the oldest dropped now. Undo and redo never
    /// drop a step: the redo steps stay until the next change clears them.
    pub fn set_limit(&mut self, steps: usize) {
        self.limit_of = None;
        self.keep(steps);
    }

    /// Reads the limit from the committed project by `limit_of` (the front ends give
    /// `settings::undo_steps`) now, at every new step before the oldest is dropped (so the
    /// step that raises it loses none) and at [`History::follow_limit`].
    pub fn limit_by(&mut self, limit_of: fn(&Project) -> usize) {
        self.limit_of = Some(limit_of);
        self.follow_limit();
    }

    /// Applies the limit `limit_by` reads again: the setting changed outside the project
    /// (the settings of this computer). [`History::replace`] and [`History::rebase`] do it.
    pub fn follow_limit(&mut self) {
        let steps = self.limit_of.map_or(self.limit, |f| f(self.engine.project()));
        self.keep(steps);
    }

    fn keep(&mut self, steps: usize) {
        self.cap_to(steps, 0);
    }

    /// Keeps the undo steps within the limit after a new step, and one step more in the
    /// engine for a [`History::join_last`] that follows, also at a limit of one.
    fn cap(&mut self) {
        let steps = self.limit_of.map_or(self.limit, |f| f(self.engine.project()));
        self.cap_to(steps, 1);
    }

    fn cap_to(&mut self, steps: usize, spare: usize) {
        self.limit = steps.max(1);
        self.engine.set_limit(self.limit + 1);
        self.engine.trim(self.client, self.limit + spare);
        let kept = self.engine.undo_steps(self.client);
        self.spare = kept > self.limit;
        // The ids go with the steps, the spare one included: a join takes one of each.
        let over = self.undo.len().saturating_sub(kept);
        self.undo.drain(..over);
    }

    /// The commands whose steps must not set the pages, device rows or parts whole (see [`Engine::with_typed`]).
    pub fn set_typed(&mut self, typed: &'static [&'static str]) {
        self.engine.set_typed(typed);
    }

    /// Makes `ops`, which were applied to `prj` already, one undo step named `command`
    /// (what `prj` holds beyond them is part of it, see [`Engine::apply_over`]). Returns
    /// whether a change was committed; a failing op changes nothing.
    ///
    /// After [`History::set_known`] the project is not compared whole: only the pages the ops
    /// name (and the fields beside the objects) are, so the cost is in proportion to the step.
    pub fn track_ops(&mut self, prj: &Project, ops: Vec<Op>, command: &str) -> bool {
        self.try_track_ops(prj, ops, command).unwrap_or(false)
    }

    /// [`History::track_ops`] that tells a step that does not fit (its ops are stale for the committed
    /// project) from one that changes nothing (`Ok(false)`).
    pub fn try_track_ops(&mut self, prj: &Project, ops: Vec<Op>, command: &str) -> Result<bool, crate::engine::EngineError> {
        let known = std::mem::take(&mut self.known);
        let pages = known.then(|| ChangeSet::of_ops_in(&ops, prj).only_pages()).flatten();
        let txn = Txn::new(self.client, self.origin, command, self.time_ms, ops);
        let done = self.engine.apply_over_in(txn, prj, pages.as_deref())?.is_some();
        Ok(self.stepped(done))
    }

    /// Tells that the project handed to the next [`History::track_ops`] was not written to since the
    /// last step except by the ops of that call (and by fixups that change the fields beside
    /// its pages, device rows and parts). Used up by that call, so a stale claim is no danger. The front
    /// end that knows its writes (`Session`) sets it; without it the whole project is compared.
    pub fn set_known(&mut self, known: bool) {
        self.known = known;
    }

    /// Moves the states on after a step was applied (or not).
    fn stepped(&mut self, done: bool) -> bool {
        if !done {
            return false;
        }
        let state = self.new_state();
        self.undo.push(std::mem::replace(&mut self.state, state));
        self.redo.clear();
        self.cap();
        self.rev += 1;
        self.record();
        true
    }

    /// Starts over with `prj` (opened or loaded again): undo must not bring back the
    /// project before. `rev` goes on, so that caches are rebuilt.
    pub fn replace(&mut self, prj: &Project, command: &str) {
        self.engine.replace(self.client, self.origin, command, self.time_ms, prj.clone());
        self.undo.clear();
        self.redo.clear();
        self.state = self.new_state();
        self.follow_limit();
        self.rev += 1;
        // A new project: everything changed, and the log was cleared.
        self.seen = self.engine.log().entries().last().map_or(0, |e| e.seq);
        self.push_changes(ChangeSet::all(), Objects::unknown());
    }

    /// Takes the undo steps of earlier sessions (roadmap 3.15, [`Engine::resume`]) into a history
    /// just started over ([`History::replace`]) with the project of a folder. Gives how many can
    /// be undone.
    pub fn resume(&mut self, past: impl IntoIterator<Item = Past>) -> usize {
        self.engine.resume(self.client, past);
        let ids: Vec<u64> = (0..self.engine.undo_steps(self.client)).map(|_| self.new_state()).collect();
        self.undo = ids;
        self.redo.clear();
        self.follow_limit();
        self.undo_steps()
    }

    /// Keeps what the newest log entry changed under the new revision.
    fn record(&mut self) {
        let last = self.engine.log().entries().last();
        let (set, objects) = match last {
            Some(e) if e.seq != self.seen => (ChangeSet::of_ops_in(&e.txn.ops, self.engine.project()), Objects::of_ops_in(&e.txn.ops, self.engine.project())),
            _ => Default::default(),
        };
        self.seen = last.map_or(0, |e| e.seq);
        self.push_changes(set, objects);
    }

    /// Keeps `set` as what the current revision changed.
    fn push_changes(&mut self, set: ChangeSet, objects: Objects) {
        self.changes.push((self.rev, set, objects));
        if self.changes.len() > MAX_CHANGES {
            self.changes.remove(0);
        }
    }

    /// The inputs changed since revision `rev` (by `track_ops`, undo, redo and rebase): none when
    /// `rev` is the current one, everything when the history no longer holds that far back.
    pub fn changes_since(&self, rev: u64) -> ChangeSet {
        if rev >= self.rev {
            return ChangeSet::default();
        }
        if self.changes.first().is_none_or(|(first, ..)| *first > rev + 1) {
            return ChangeSet::all();
        }
        let mut set = ChangeSet::default();
        self.changes.iter().filter(|(r, ..)| *r > rev).for_each(|(_, c, _)| set.extend(c));
        set
    }

    /// The objects created, changed, moved or deleted since revision `rev`, as [`History::changes_since`]: partial when
    /// the history no longer holds that far back.
    pub fn objects_since(&self, rev: u64) -> Objects {
        if rev >= self.rev {
            return Objects::default();
        }
        if self.changes.first().is_none_or(|(first, ..)| *first > rev + 1) {
            return Objects::unknown();
        }
        let mut objects = Objects::default();
        self.changes.iter().filter(|(r, ..)| *r > rev).for_each(|(.., o)| objects.extend(o));
        objects
    }

    /// Joins the newest undo step into the one before it, so that undo takes both back at once: a change that follows
    /// from the last one and was made a typed step of its own (pages of report blocks that follow a command). Nothing to
    /// join without two steps.
    pub fn join_last(&mut self) {
        if self.engine.undo_steps(self.client) > 1 {
            self.engine.join_last(self.client);
            // The state between the two steps is one no undo reaches any more.
            self.undo.pop();
            self.keep(self.limit);
        }
    }

    /// Where a batch starts: the redo steps it would drop ([`History::take_back_batch`] brings them back).
    pub fn batch_mark(&self) -> BatchMark {
        BatchMark { redo: self.engine.redo_stack(self.client).to_vec(), ids: self.redo.clone() }
    }

    /// [`History::join_last`] for the steps of a batch: what both changed is also kept as one revision, so that a
    /// batch of many steps keeps what it changed ([`History::changes_since`]) and not everything. The revision is the
    /// one of the batch's first step, which follows the revision before the batch (no one reads one in between).
    pub fn join_batch(&mut self) {
        if self.engine.undo_steps(self.client) < 2 {
            return;
        }
        self.join_last();
        if let [.., (_, before, objects), (_, last, last_objects)] = self.changes.as_mut_slice() {
            before.extend(last);
            objects.extend(last_objects);
            self.changes.pop();
        }
    }

    /// Names the newest undo step `command` (the steps of a batch joined into one).
    pub fn name_last(&mut self, command: &str) {
        self.engine.name_last(self.client, command);
    }

    /// Takes the joined step of a batch back for good: undone without the checks of [`History::undo`] (it is a step
    /// just made, which they let pass), the redo steps as they were at `mark`. Gives whether there was one.
    pub fn take_back_batch(&mut self, prj: &mut Project, mark: BatchMark) -> bool {
        if !self.step_back(prj) {
            return false;
        }
        // The oldest step the batch pushed beyond the limit can be undone again.
        self.spare = false;
        self.engine.set_redo(self.client, mark.redo);
        self.redo = mark.ids;
        true
    }

    fn new_state(&mut self) -> u64 {
        self.next_state += 1;
        self.next_state - 1
    }

    /// The project as last committed.
    pub fn committed(&self) -> &Project {
        self.engine.project()
    }

    /// Drops the loaded drawings of the pages on disk of the committed project for which `keep`
    /// is false (`Project::unload_graphics`): the pages shown last keep theirs.
    pub fn unload_graphics(&mut self, of: &std::sync::Arc<dyn crate::model::page_graphics::GraphicsSource>, keep: impl Fn(u64) -> bool) -> usize {
        self.engine.unload_graphics(of, keep)
    }

    /// Puts the drawings of the committed project held in memory on disk where `binder` names
    /// a file that holds them (`Project::bind_graphics`), as in the project, so that the pages
    /// of both stay equal without loading.
    pub fn bind_graphics(&mut self, binder: &crate::model::page_graphics::Binder<'_>) -> usize {
        self.engine.bind_graphics(binder)
    }

    /// Tries the graphics file of the page `page` again in the committed project
    /// (`Page::retry_graphics`).
    pub fn retry_graphics(&mut self, page: u64) -> bool {
        self.engine.retry_graphics(page)
    }

    /// The transactions applied so far (steps, undos, redos and rebases), oldest first.
    pub fn log(&self) -> &Log {
        self.engine.log()
    }

    /// Id of the committed state.
    pub fn state(&self) -> u64 {
        self.state
    }

    /// Applies `f` to the project and all undo / redo steps (changes of other users
    /// of a shared project, which undo must not take back); steps left without a change are dropped.
    pub fn rebase(&mut self, prj: &mut Project, f: impl Fn(&Project) -> Project) {
        let (undo, redo) = self.engine.rebase(self.client, self.origin, self.time_ms, &f);
        // The ids run parallel to the engine's stacks, aligned at their newest ends.
        let keep = |ids: &mut Vec<u64>, stay: &[bool]| {
            let n = ids.len();
            let mut i = 0;
            ids.retain(|_| {
                // How far from the newest end this id is, and the step as far from the end of `stay`.
                let back = n - 1 - i;
                i += 1;
                stay.len().checked_sub(back + 1).is_none_or(|j| stay[j])
            });
        };
        keep(&mut self.undo, &undo);
        keep(&mut self.redo, &redo);
        // Every state changes: none of them is a state seen before.
        let mut next = self.next_state;
        for id in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            *id = next;
            next += 1;
        }
        self.next_state = next;
        self.state = self.new_state();
        *prj = f(prj);
        self.follow_limit();
        self.rev += 1;
        self.record();
    }

    pub fn can_undo(&self) -> bool {
        self.undo_steps() > 0 && self.engine.can_undo(self.client)
    }

    pub fn can_redo(&self) -> bool {
        self.engine.can_redo(self.client)
    }

    /// The step [`History::undo`] takes back next: who made it and with which command.
    pub fn next_undo(&self) -> Option<&Txn> {
        self.engine.next_undo(self.client)
    }

    /// The step [`History::redo`] applies next.
    pub fn next_redo(&self) -> Option<&Txn> {
        self.engine.next_redo(self.client)
    }

    /// Steps that can be undone (the undo list of the quick access row).
    pub fn undo_steps(&self) -> usize {
        self.engine.undo_steps(self.client) - usize::from(self.spare)
    }

    pub fn redo_steps(&self) -> usize {
        self.engine.redo_steps(self.client)
    }

    /// Takes the last step back; gives the reason when that would change a protected object or device
    /// (roadmap 2.36) or what another client changed since (2.40), and then the project stays as it was.
    pub fn undo(&mut self, prj: &mut Project) -> Option<String> {
        let conflicts = if self.can_undo() { self.engine.undo_conflicts(self.client) } else { Vec::new() };
        if !conflicts.is_empty() {
            return Some(crate::engine::writes::notice(&conflicts, self.engine.project()));
        }
        let before = self.protected_before();
        if !self.step_back(prj) {
            return self.can_undo().then(|| self.drop_unfit());
        }
        let reason = before.and_then(|b| crate::model::protection::refused(&b, prj, crate::model::protection::SET_PROTECTION));
        if reason.is_some() {
            self.step_forward(prj);
        }
        reason
    }

    /// The last step no longer fits the project (one of an earlier session the files lost, a
    /// project changed behind the engine's back): it and the steps under it are dropped. The notice.
    fn drop_unfit(&mut self) -> String {
        use openecraft_base::error_kind::{coded, ErrorKind};
        self.engine.trim(self.client, 0);
        self.undo.clear();
        self.spare = false;
        coded(ErrorKind::Locked, openecraft_i18n::tr("Not undone: the project no longer holds what this step left").to_string())
    }

    /// Undo the rest (AG-23 step 4, after [`History::undo`] was refused for changes of others):
    /// takes back what of the last step no other client changed since. Gives the notice when
    /// they changed all of it, or the reason of a protection, and then the project stays as it was.
    pub fn undo_rest(&mut self, prj: &mut Project) -> Option<String> {
        if !self.can_undo() {
            return None;
        }
        let conflicts = self.engine.undo_conflicts(self.client);
        let before = self.protected_before();
        // Fails without changes of others only when the engine's project was changed behind its back, as in `step_back`.
        let Ok(Some(_)) = self.engine.undo_rest(self.client, self.time_ms) else {
            return (!conflicts.is_empty()).then(|| crate::engine::writes::notice(&conflicts, self.engine.project()));
        };
        // The project is no state of the history: the changes of others stay.
        self.undo.pop();
        let state = self.new_state();
        self.redo.push(std::mem::replace(&mut self.state, state));
        self.restore(prj);
        let reason = before.and_then(|b| crate::model::protection::refused(&b, prj, crate::model::protection::SET_PROTECTION));
        if reason.is_some() {
            self.step_forward(prj);
        }
        reason
    }

    /// Does the last undone step again; gives the reason when that would change a protected object or device
    /// or what another client changed since the undo (roadmap 2.40), and then the project stays as it was.
    pub fn redo(&mut self, prj: &mut Project) -> Option<String> {
        let conflicts = if self.can_redo() { self.engine.redo_conflicts(self.client) } else { Vec::new() };
        if !conflicts.is_empty() {
            return Some(crate::engine::writes::redo_notice(&conflicts, self.engine.project()));
        }
        let before = self.protected_before();
        if !self.step_forward(prj) {
            return None;
        }
        let reason = before.and_then(|b| crate::model::protection::refused(&b, prj, crate::model::protection::SET_PROTECTION));
        if reason.is_some() {
            self.step_back(prj);
        }
        reason
    }

    fn step_back(&mut self, prj: &mut Project) -> bool {
        if !self.can_undo() {
            return false;
        }
        // Fails only when the engine's project was changed behind its back: nothing to undo then.
        let Ok(Some(_)) = self.engine.undo(self.client, self.time_ms) else { return false };
        if let Some(id) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.state, id));
        }
        self.restore(prj);
        true
    }

    fn step_forward(&mut self, prj: &mut Project) -> bool {
        let Ok(Some(_)) = self.engine.redo(self.client, self.time_ms) else { return false };
        if let Some(id) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.state, id));
        }
        self.restore(prj);
        true
    }

    /// The committed project when it protects something (a copy only then): what undo and redo are held to.
    fn protected_before(&self) -> Option<Project> {
        (!self.engine.project().protection.is_empty()).then(|| self.engine.project().clone())
    }

    /// Drops what was changed in `prj` since the last commit, as an undo does: `prj` back to the
    /// committed project under a new revision whose change set names what came back, so that
    /// caches built from the dropped changes are built again.
    pub fn drop_uncommitted(&mut self, prj: &mut Project) {
        let set = crate::engine::Patch::between(self.engine.project(), prj).map_or_else(ChangeSet::default, |p| ChangeSet::of_patch(&p));
        self.revert_to_committed(prj);
        // No committed object changed: the project is back where the last event left it.
        self.push_changes(set, Objects::default());
    }

    /// Puts `prj` back to the committed project, dropping what was changed since.
    pub fn revert(&self, prj: &mut Project) {
        // Undo takes objects away, not their ids: the counter goes on after them.
        let floor = crate::model::IdFloor(prj.id_floor.0.max(prj.next_id), prj.id_floor.1.clone());
        let (cache, client, clients) = (prj.symbol_cache.clone(), prj.client, std::mem::take(&mut prj.clients));
        *prj = self.engine.project().clone();
        (prj.id_floor, prj.symbol_cache, prj.client) = (floor, cache, client);
        // A client number taken is never given back: the working copy keeps creating its
        // objects as it (`crate::working_copy`).
        for c in clients.0 {
            if prj.clients.get(c.number).is_none() {
                prj.clients.add(c);
            }
        }
    }

    /// Sets `prj` to the committed project, keeping the fields that take no part in comparison and the client of the working copy.
    fn restore(&mut self, prj: &mut Project) {
        self.revert_to_committed(prj);
        self.record();
    }

    /// Reverts `prj` to the committed project under a new revision, its device references settled.
    fn revert_to_committed(&mut self, prj: &mut Project) {
        self.revert(prj);
        // Ops put texts back; a symbol whose device row came back later is bound again.
        prj.settle_device_refs();
        self.rev += 1;
    }
}
