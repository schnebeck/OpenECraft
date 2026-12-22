//! The loaded plugins of a front end and the access to their extensions.

use crate::params::{self, Args};
use crate::{Check, CheckRun, Command, DeviceModel, EventHandler, Exporter, Importer, LetterScheme, Merger, PlcBackend, Prompt, Registry, Report, ReportStep, ReportSteps, Translator};
use crate::{external, is_snake_case, Info, Plugin};
use openecraft_core::engine::{Ctx, Origin as EngineOrigin};
use openecraft_core::error_kind::{self, ErrorKind};
use openecraft_core::forms::ViewDef;
use openecraft_core::history::{BatchMark, History};
use openecraft_core::model::Project;
use openecraft_core::analysis::Analysis;
use openecraft_core::collab::{self, FunctionRight, ProjectRight, Right, Rights};
use openecraft_core::ext::{CheckQueries, ReportSourceFn};
use openecraft_core::issue::{Issue, Severity};
use openecraft_i18n::tr_fmt;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// The parameter every built-in command that changes the project takes: yes to starting the next revision when the
/// edit would change released pages (see [`Plugins::run_txn`]).
pub const START_REVISION: &str = "start_revision";

/// Environment variable with folders of external plugins (separated like `PATH`).
pub const PLUGIN_PATH_VAR: &str = "OPENECRAFT_PLUGINS";

#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    BuiltIn,
    /// Folder of an external plugin.
    External(PathBuf),
}

pub struct Loaded {
    pub info: Info,
    pub origin: Origin,
    pub enabled: bool,
    pub registry: Registry,
}

/// Commands with their arguments, run as one ([`Plugins::run_batch`]).
pub type Batch = Vec<(Command, Map<String, Value>)>;

/// Where the event handlers of the plugins were last told of the project ([`Plugins::change_event`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    rev: u64,
    state: u64,
    /// The last log entry told of.
    seq: u64,
}

impl Told {
    /// The project as `history` has it now.
    pub fn at(history: &History) -> Told {
        Told { rev: history.rev, state: history.state(), seq: last_seq(history) }
    }
}

fn last_seq(history: &History) -> u64 {
    history.log().entries().last().map_or(0, |e| e.seq)
}

/// The steps of the log after `told`; all it holds when it was cleared since (a project opened).
fn steps_since(history: &History, told: Told) -> Vec<crate::EventStep> {
    let from = if last_seq(history) < told.seq { 0 } else { told.seq };
    let entries = history.log().entries().iter().filter(|e| e.seq > from);
    entries.map(|e| crate::EventStep { seq: e.seq, kind: e.kind, origin: e.txn.origin, command: e.txn.command.clone() }).collect()
}

/// Calls `handlers` ([`Plugins::event_handlers`]) with the part of `event` each subscribes to
/// ([`crate::ProjectEvent::only`]), on the thread of the caller. Answers their errors, one per handler.
pub fn tell(handlers: &[(String, EventHandler)], prj: &Project, event: &crate::ProjectEvent) -> Vec<String> {
    let told = handlers.iter().filter_map(|(id, h)| event.only(&h.of).map(|e| (id, h, e)));
    told.filter_map(|(id, h, e)| (h.run)(prj, &e).err().map(|e| tr_fmt!("Plugin {}: {}", id, e))).collect()
}

/// The reports of the enabled plugins ([`Plugins::report_list`]): a job asks them for those of its project
/// on its own thread, since a source of an external plugin gets the whole project and may take its time.
#[derive(Clone, Default)]
pub struct ReportList {
    fixed: Vec<Report>,
    sources: Vec<std::sync::Arc<ReportSourceFn>>,
    steps: ReportSteps,
}

impl ReportList {
    /// The reports for a project: the fixed ones, then those the report sources give for
    /// it ([`Registry::report_source`]). A name already listed is left out, so a
    /// project's report never hides a fixed one.
    pub fn of(&self, prj: &Project) -> Vec<Report> {
        let mut out = self.fixed.clone();
        for r in self.sources.iter().flat_map(|source| source(prj, &self.steps)) {
            if !out.iter().any(|o| o.name == r.name) {
                out.push(r);
            }
        }
        out
    }
}

/// An imperative, open-ended batch transaction on `history` and `prj` (roadmap 2.18 / 2.50):
/// callers interleave reads on the in-flight project with mutating commands, joining every
/// committed step immediately so the whole sequence becomes one undo step and one recompute.
/// Calling [`DynamicBatch::rollback`] reverts every step and restores the prior redo stack.
pub struct DynamicBatch<'a> {
    history: &'a mut History,
    prj: &'a mut Project,
    origin: EngineOrigin,
    sync_ids: bool,
    known: bool,
    mark: BatchMark,
    made: bool,
    kept: Vec<String>,
}

impl<'a> DynamicBatch<'a> {
    pub fn begin(history: &'a mut History, prj: &'a mut Project, origin: EngineOrigin, sync_ids: bool, known: bool) -> DynamicBatch<'a> {
        let mark = history.batch_mark();
        DynamicBatch { history, prj, origin, sync_ids, known, mark, made: false, kept: Vec::new() }
    }

    pub fn project(&self) -> &Project {
        self.prj
    }

    pub fn made(&self) -> bool {
        self.made
    }

    pub fn read(&mut self, f: impl FnOnce(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        f(self.prj)
    }

    /// Runs a registered plugin command inside the batch: read-only commands read the in-flight
    /// project without creating a history step; mutating commands run via [`Plugins::run_txn`]
    /// and join into the single batch transaction.
    pub fn step_command(&mut self, plugins: &Plugins, command: &Command, args: &Map<String, Value>) -> Result<Value, String> {
        if command.effect == crate::Effect::Read {
            return plugins.run_read(command, self.prj, args);
        }
        let state = self.history.state();
        self.history.set_known(self.known || self.made);
        let ran = plugins.run_txn(command, self.history, self.prj, self.origin, self.sync_ids, args);
        self.history.set_known(false);
        let (value, kept) = ran?;
        self.kept.extend(kept);
        if self.history.state() != state {
            if self.made {
                self.history.join_batch();
            }
            self.made = true;
        }
        Ok(value)
    }

    /// Runs a non-plugin host mutation (e.g. `add_page`, `assign_part`, `set_project_info`)
    /// inside the same batch transaction by diffing against the committed state and joining. The rights of `plugins`
    /// hold for it as for a command.
    pub fn step_change(&mut self, plugins: &Plugins, name: &str, f: impl FnOnce(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        plugins.may_use(name, crate::Effect::Change)?;
        let before = self.prj.clone();
        let state = self.history.state();
        let result = f(self.prj);
        let value = match result {
            Ok(v) => v,
            Err(e) => {
                *self.prj = before;
                return Err(e);
            }
        };
        if let Some(reason) = openecraft_core::model::protection::refused(self.history.committed(), self.prj, name)
            .or_else(|| openecraft_core::placements::refused(self.history.committed(), self.prj))
            .or_else(|| plugins.rights.refused(self.history.committed(), self.prj))
        {
            *self.prj = before;
            return Err(reason);
        }
        let ops: Vec<_> = openecraft_core::engine::diff(self.history.committed(), self.prj)
            .into_iter()
            .map(openecraft_core::engine::Op::Typed)
            .collect();
        if !ops.is_empty() {
            let own = std::mem::replace(&mut self.history.origin, self.origin);
            let done = self.history.track_ops(self.prj, ops, name);
            self.history.origin = own;
            if !done {
                *self.prj = before;
                return Err(openecraft_i18n::tr("The change could not be made an undo step and was not made").to_string());
            }
        }
        if self.history.state() != state {
            if self.made {
                self.history.join_batch();
            }
            self.made = true;
        }
        Ok(value)
    }

    /// Names the joined undo step `name` and returns any `structure_kept` warnings.
    pub fn commit(self, name: &str) -> Vec<String> {
        if self.made {
            self.history.name_last(name);
        }
        self.kept
    }

    /// Reverts every step made in this batch and restores the redo stack from [`DynamicBatch::begin`].
    pub fn rollback(self) {
        if self.made {
            self.history.take_back_batch(self.prj, self.mark);
        }
    }
}

#[derive(Default)]
pub struct Plugins {
    loaded: Vec<Loaded>,
    /// Plugins that could not be loaded (message per plugin).
    pub errors: Vec<String>,
    /// Command names of the front end itself, which plugins must not take.
    reserved: Vec<String>,
    /// Today's date for a revision a command starts (`start_revision`); the front end sets it, this crate reads no clock.
    pub today: Option<fn() -> String>,
    /// The device models of the enabled plugins, for the built-in simulation.
    models: crate::builtin::simulation::Models,
    /// The reports of the enabled plugins, for the built-in report blocks.
    reports: crate::builtin::reports::Reports,
    /// The rights of the user on the open project (roadmap 4.11); the default allows everything.
    rights: Rights,
    /// The translators of the enabled plugins, for the built-in `machine_translate`.
    translators: crate::builtin::languages::Translators,
}

impl Plugins {
    /// The built-in plugins.
    pub fn new(reserved: impl IntoIterator<Item = impl Into<String>>) -> Plugins {
        let mut p = Plugins { reserved: reserved.into_iter().map(Into::into).collect(), ..Default::default() };
        for plugin in crate::builtin::plugins_with(p.models.clone(), p.reports.clone(), p.translators.clone()) {
            if let Err(e) = p.add(plugin.as_ref(), Origin::BuiltIn) {
                p.errors.push(e);
            }
        }
        p
    }

    /// Registers a plugin. Fails (and adds nothing) for a duplicate id or name.
    pub fn add(&mut self, plugin: &dyn Plugin, origin: Origin) -> Result<(), String> {
        let info = plugin.info();
        if !is_snake_case(&info.id) {
            return Err(tr_fmt!("Plugin id '{}' is not snake_case", info.id));
        }
        if self.loaded.iter().any(|l| l.info.id == info.id) {
            return Err(tr_fmt!("Plugin {} is loaded twice", info.id));
        }
        let mut registry = Registry::default();
        plugin.register(&mut registry).map_err(|e| tr_fmt!("Plugin {}: {}", info.id, e))?;
        if origin == Origin::BuiltIn {
            // The built-in commands are classified in one table.
            for c in &mut registry.commands {
                c.effect = crate::builtin::effect(&c.name);
                if c.effect == crate::Effect::Change && !c.params.iter().any(|p| p.name == START_REVISION) {
                    c.params.push(params::optional(START_REVISION, params::Kind::Bool, openecraft_i18n::tr_const!("Starts the next revision when the change would edit released pages: they are unlocked and the revision keeps what they look like now")));
                }
                if c.right.is_none() {
                    c.right = crate::builtin::right(&c.name).map(|r| r.name().to_string());
                }
                if c.ctx.is_none() && crate::builtin::TYPED.contains(&c.name.as_str()) {
                    return Err(tr_fmt!("Plugin {}: command {} is listed in builtin::TYPED but has no context body", info.id, c.name));
                }
            }
        }
        if let Some((c, right)) = registry.commands.iter().find_map(|c| c.right.as_ref().filter(|r| FunctionRight::from_name(r).is_none()).map(|r| (c, r))) {
            return Err(tr_fmt!("Plugin {}: command {} needs the right {}, which does not exist", info.id, c.name, right));
        }
        // Without a project a command runs on an empty one that is thrown away: only one that
        // reads may say it needs none, so that no change is lost without a word.
        if let Some(c) = registry.commands.iter().find(|c| !c.needs_project && c.effect != crate::Effect::Read) {
            return Err(tr_fmt!("Plugin {}: command {} needs no project but may change it; only a command with the effect read can run without a project", info.id, c.name));
        }
        let mut seen: Vec<(&str, &str)> = Vec::new();
        for (kind, name) in registry.names() {
            let taken = seen.contains(&(kind, name))
                || self.loaded.iter().any(|l| l.registry.names().any(|n| n == (kind, name)))
                || (kind == "command" && self.reserved.iter().any(|r| r == name));
            if !is_snake_case(name) || taken {
                return Err(tr_fmt!("Plugin {}: the name '{}' is invalid or already taken", info.id, name));
            }
            seen.push((kind, name));
        }
        for s in &registry.symbols {
            let taken = registry.symbols.iter().filter(|o| o.key == s.key).count() > 1 || self.loaded.iter().any(|l| l.registry.symbols.iter().any(|o| o.key == s.key));
            // A key like `user:lamp@2` is the symbol `user:lamp` drawn larger.
            let scaled = openecraft_core::symlib::scale_of(&s.key).0 != s.key;
            if s.key.len() <= openecraft_core::symlib::PREFIX.len() || !s.key.starts_with(openecraft_core::symlib::PREFIX) || scaled || taken {
                return Err(tr_fmt!("Plugin {}: the symbol key '{}' must start with user: and be its own", info.id, s.key));
            }
        }
        if let Some(b) = registry.ribbon.iter().find(|b| !registry.commands.iter().any(|c| c.name == b.command)) {
            return Err(tr_fmt!("Plugin {}: the ribbon button {} starts the command {}, which the plugin does not have", info.id, crate::params::text(&b.title), b.command));
        }
        let params = registry.commands.iter().flat_map(|c| &c.params).chain(registry.prompts.iter().flat_map(|p| &p.params));
        for p in params {
            if !is_snake_case(&p.name) {
                return Err(tr_fmt!("Plugin {}: the name '{}' is invalid or already taken", info.id, p.name));
            }
        }
        // An export that read a drawing whose graphics file cannot be read fails, naming the
        // page, instead of writing the page without it (plan 3.27, section 6).
        for e in &mut registry.exporters {
            let run = e.run.clone();
            e.run = std::sync::Arc::new(move |prj: &Project, an: &Analysis, args: &Args| openecraft_core::model::page_graphics::drawings_read(|| run(prj, an, args))?);
        }
        self.loaded.push(Loaded { info, origin, enabled: true, registry });
        self.share();
        Ok(())
    }

    /// Hands the device models of the enabled plugins to the built-in simulation, their reports to the report blocks and
    /// their translators to `machine_translate`.
    fn share(&self) {
        if let Ok(mut models) = self.models.write() {
            models.set(self.device_models().cloned().collect());
            models.plc_backends = self.plc_backends().cloned().collect();
        }
        if let Ok(mut reports) = self.reports.write() {
            *reports = self.report_list();
        }
        if let Ok(mut translators) = self.translators.write() {
            *translators = self.translators().cloned().collect();
        }
    }

    /// Loads a plugin folder or the plugins in its subfolders (each with a `plugin.json`).
    pub fn load_dir(&mut self, dir: &Path) {
        if dir.join(external::MANIFEST).is_file() {
            self.load_plugin_dir(dir);
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            self.errors.push(tr_fmt!("Cannot read the plugin folder {}", dir.display()));
            return;
        };
        let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.join(external::MANIFEST).is_file()).collect();
        dirs.sort();
        for d in dirs {
            self.load_plugin_dir(&d);
        }
    }

    fn load_plugin_dir(&mut self, dir: &Path) {
        let result = external::External::open(dir).and_then(|plugin| self.add(&plugin, Origin::External(dir.to_path_buf())));
        if let Err(e) = result {
            self.errors.push(e);
        }
    }

    /// Loads the plugin folders of [`PLUGIN_PATH_VAR`].
    pub fn load_env(&mut self) {
        if let Some(var) = std::env::var_os(PLUGIN_PATH_VAR) {
            for dir in std::env::split_paths(&var).filter(|d| !d.as_os_str().is_empty()) {
                self.load_dir(&dir);
            }
        }
    }

    pub fn list(&self) -> &[Loaded] {
        &self.loaded
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        if let Some(l) = self.loaded.iter_mut().find(|l| l.info.id == id) {
            l.enabled = enabled;
        }
        self.share();
    }

    /// Ids of the disabled plugins (stored by the editor).
    pub fn disabled(&self) -> Vec<String> {
        self.loaded.iter().filter(|l| !l.enabled).map(|l| l.info.id.clone()).collect()
    }

    fn enabled(&self) -> impl Iterator<Item = &Registry> {
        self.loaded.iter().filter(|l| l.enabled).map(|l| &l.registry)
    }

    pub fn commands(&self) -> impl Iterator<Item = &Command> {
        self.enabled().flat_map(|r| &r.commands)
    }

    pub fn command(&self, name: &str) -> Option<&Command> {
        self.commands().find(|c| c.name == name)
    }

    pub fn checks(&self) -> impl Iterator<Item = &Check> {
        self.enabled().flat_map(|r| &r.checks)
    }

    /// The explanation of an issue in the current language: that of the check that found it (roadmap 6.10).
    pub fn explanation(&self, issue: &Issue) -> Option<String> {
        self.checks().find(|c| c.name == issue.check)?.explanation.as_ref().map(|t| params::text(t).to_string())
    }

    pub fn reports(&self) -> impl Iterator<Item = &Report> {
        self.enabled().flat_map(|r| &r.reports)
    }

    pub fn report(&self, name: &str) -> Option<&Report> {
        self.reports().find(|r| r.name == name)
    }

    /// The fixed reports and the report sources, to ask for the reports of a project on another thread.
    pub fn report_list(&self) -> ReportList {
        ReportList { fixed: self.reports().cloned().collect(), sources: self.enabled().flat_map(|r| &r.report_sources).cloned().collect(), steps: self.report_step_map() }
    }

    /// The reports for a project ([`ReportList::of`]). It waits for external plugins: not for every frame or
    /// edit on the thread of a window.
    pub fn reports_of(&self, prj: &Project) -> Vec<Report> {
        self.report_list().of(prj)
    }

    /// A report of [`Plugins::reports_of`] by its name.
    pub fn report_of(&self, prj: &Project, name: &str) -> Option<Report> {
        match self.report(name) {
            Some(r) => Some(r.clone()),
            None => {
                let steps = self.report_step_map();
                self.enabled().flat_map(|r| &r.report_sources).flat_map(|source| source(prj, &steps)).find(|r| r.name == name)
            }
        }
    }

    /// The event handlers of the enabled plugins, with the id of their plugin.
    pub fn event_handlers(&self) -> Vec<(String, EventHandler)> {
        self.loaded.iter().filter(|l| l.enabled).flat_map(|l| l.registry.events.iter().map(|h| (l.info.id.clone(), h.clone()))).collect()
    }

    /// The event of what changed since `told`; none when no enabled plugin listens, and when nothing changed in the
    /// end: an edit that was refused or taken back raises the revision, but the history is at the state before.
    pub fn change_event(&self, history: &History, told: Told) -> Option<crate::ProjectEvent> {
        if history.rev == told.rev || history.state() == told.state || !self.enabled().any(|r| !r.events.is_empty()) {
            return None;
        }
        let changes = history.changes_since(told.rev);
        (!changes.is_empty()).then(|| crate::ProjectEvent { steps: steps_since(history, told), ..event_of(&changes, &history.objects_since(told.rev), history.rev) })
    }

    /// Tells the event handlers of the enabled plugins what changed since `told` ([`Plugins::change_event`]) and waits
    /// for them. Answers the errors of the handlers, which never take the change back.
    pub fn project_changed(&self, prj: &Project, history: &History, told: Told) -> Vec<String> {
        self.change_event(history, told).map_or_else(Vec::new, |event| tell(&self.event_handlers(), prj, &event))
    }

    /// The symbols of the enabled plugins.
    pub fn symbols(&self) -> impl Iterator<Item = &openecraft_core::model::symlib::UserSymbol> {
        self.enabled().flat_map(|r| &r.symbols)
    }

    /// The symbols of the enabled plugins that the project cannot draw yet; with `keys`, only those of them.
    pub fn symbols_to_add(&self, prj: &Project, keys: Option<&[&str]>) -> Vec<openecraft_core::model::symlib::UserSymbol> {
        self.symbols().filter(|s| keys.is_none_or(|k| k.contains(&s.key.as_str())) && prj.symbol(&s.key).is_none()).cloned().collect()
    }

    /// The symbols of plugins that `command` needs in the library of the project: the one its argument `symbol` names,
    /// also by a scaled key (`…@2`), which names the symbol it scales.
    fn symbols_named(&self, command: &Command, prj: &Project, args: &Map<String, Value>) -> Vec<openecraft_core::model::symlib::UserSymbol> {
        match args.get("symbol").and_then(Value::as_str) {
            Some(key) if command.effect == crate::Effect::Change => self.symbols_to_add(prj, Some(&[openecraft_core::symlib::scale_of(key).0])),
            _ => Vec::new(),
        }
    }

    /// The panes of the enabled plugins.
    pub fn panes(&self) -> impl Iterator<Item = &crate::PluginPane> {
        self.enabled().flat_map(|r| &r.panes)
    }

    pub fn pane(&self, name: &str) -> Option<&crate::PluginPane> {
        self.panes().find(|p| p.name == name)
    }

    /// The code steps report definitions can name ([`Registry::report_step`]).
    pub fn report_steps(&self) -> impl Iterator<Item = &ReportStep> {
        self.enabled().flat_map(|r| &r.report_steps)
    }

    /// The code steps by their names, as a report definition runs them.
    pub fn report_step_map(&self) -> ReportSteps {
        self.report_steps().map(|s| (s.name.clone(), s.clone())).collect()
    }

    pub fn exporters(&self) -> impl Iterator<Item = &Exporter> {
        self.enabled().flat_map(|r| &r.exporters)
    }

    pub fn exporter(&self, name: &str) -> Option<&Exporter> {
        self.exporters().find(|e| e.name == name)
    }

    pub fn importers(&self) -> impl Iterator<Item = &Importer> {
        self.enabled().flat_map(|r| &r.importers)
    }

    pub fn importer(&self, name: &str) -> Option<&Importer> {
        self.importers().find(|i| i.name == name)
    }

    /// The importer that reads files with this name.
    pub fn importer_for(&self, file: &str) -> Option<&Importer> {
        self.importers().find(|i| i.reads(file))
    }

    /// The readers of files imported into the open project.
    pub fn mergers(&self) -> impl Iterator<Item = &Merger> {
        self.enabled().flat_map(|r| &r.mergers)
    }

    pub fn merger(&self, name: &str) -> Option<&Merger> {
        self.mergers().find(|m| m.name == name)
    }

    /// The merger that reads files with this name.
    pub fn merger_for(&self, file: &str) -> Option<&Merger> {
        self.mergers().find(|m| m.reads(file))
    }

    /// All mergers that read files with this name, the one of `merger_for` first.
    pub fn mergers_for(&self, file: &str) -> Vec<&Merger> {
        self.mergers().filter(|m| m.reads(file)).collect()
    }

    /// The schemes of letter codes the plugins offer (the built-in ones first).
    pub fn letter_schemes(&self) -> impl Iterator<Item = &LetterScheme> {
        self.enabled().flat_map(|r| &r.letter_schemes)
    }

    pub fn letter_scheme(&self, name: &str) -> Option<&LetterScheme> {
        self.letter_schemes().find(|s| s.name == name)
    }

    /// The views the plugins register (the built-in ones first).
    pub fn views(&self) -> impl Iterator<Item = &ViewDef> {
        self.enabled().flat_map(|r| &r.views)
    }

    /// The views for a project: the registered ones, then its own. A name already listed is left
    /// out, so a project's view never hides a registered one; so is a view without a name.
    pub fn views_of(&self, prj: &Project) -> Vec<ViewDef> {
        let mut out: Vec<ViewDef> = self.views().cloned().collect();
        for v in &prj.forms.view_defs {
            if !v.name.is_empty() && !out.iter().any(|o| o.name == v.name) {
                out.push(v.clone());
            }
        }
        out
    }

    /// A view of [`Plugins::views_of`] by its name.
    pub fn view_of(&self, prj: &Project, name: &str) -> Option<ViewDef> {
        self.views().chain(&prj.forms.view_defs).find(|v| !v.name.is_empty() && v.name == name).cloned()
    }

    /// The device models of the simulation, the built-in ones first; the simulation
    /// asks the last one first.
    pub fn device_models(&self) -> impl Iterator<Item = &DeviceModel> {
        self.enabled().flat_map(|r| &r.device_models)
    }

    /// The PLCs the simulation can run with, the built-in program first.
    pub fn plc_backends(&self) -> impl Iterator<Item = &PlcBackend> {
        self.enabled().flat_map(|r| &r.plc_backends)
    }

    pub fn plc_backend(&self, name: &str) -> Option<&PlcBackend> {
        self.plc_backends().find(|b| b.name == name)
    }

    /// Lets the command `simulate` link these PLCs outside the simulation (`*`: all): for a
    /// command line, where waiting for one holds up nothing. The editor runs them beside its window.
    pub fn allow_plc_links(&mut self, names: &[&str]) {
        if let Ok(mut models) = self.models.write() {
            models.links = names.iter().map(|n| n.to_string()).collect();
        }
    }

    /// The machine translations of the project texts, the built-in ones first.
    pub fn translators(&self) -> impl Iterator<Item = &Translator> {
        self.enabled().flat_map(|r| &r.translators)
    }

    pub fn prompts(&self) -> impl Iterator<Item = &Prompt> {
        self.enabled().flat_map(|r| &r.prompts)
    }

    pub fn prompt(&self, name: &str) -> Option<&Prompt> {
        self.prompts().find(|p| p.name == name)
    }

    /// The text of a prompt with its arguments checked.
    pub fn prompt_text(&self, prompt: &Prompt, prj: &Project, args: &Map<String, Value>) -> Result<String, String> {
        params::check(&prompt.params, args)?;
        (prompt.run)(prj, &Args(args))
    }

    /// The rights of the user on the open project, checked per operation (roadmap 4.11): the front end sets them when it
    /// opens a project (a shared one: from the project server), [`Rights::default`] allows everything.
    pub fn set_rights(&mut self, rights: Rights) {
        self.rights = rights;
    }

    pub fn rights(&self) -> &Rights {
        &self.rights
    }

    /// The right per function `command` needs, if any.
    pub fn command_right(&self, command: &str) -> Option<FunctionRight> {
        self.command(command)?.right.as_deref().and_then(FunctionRight::from_name)
    }

    /// Whether the rights allow `command` before it runs: its right per function and, for a command that changes the
    /// project, a right to edit or to review it. What a step changed is checked after it ([`Rights::refused`]), so a command cannot
    /// do more than its caller may.
    pub fn allowed(&self, command: &Command) -> Result<(), String> {
        self.may_run(command.right.as_deref().and_then(FunctionRight::from_name), command.effect)
    }

    /// Like [`Plugins::allowed`] for the built-in tool `name` of a front end, which is no command of a plugin.
    pub fn may_use(&self, name: &str, effect: crate::Effect) -> Result<(), String> {
        self.may_run(crate::builtin::right(name), effect)
    }

    /// Whether the rights allow what needs the right per function `right`, else the refusal.
    pub fn may(&self, right: FunctionRight) -> Result<(), String> {
        self.rights.function(right)
    }

    /// The one check of every way out of the project (files, prints, share links, uploads): the right to export.
    pub fn may_export(&self) -> Result<(), String> {
        self.may(FunctionRight::Export)
    }

    fn may_run(&self, right: Option<FunctionRight>, effect: crate::Effect) -> Result<(), String> {
        self.lacks(right, effect).map_or(Ok(()), |title| Err(collab::refusal(title)))
    }

    /// The right (its English title) missing for `command` ([`Plugins::allowed`]), for a front end that greys it out.
    pub fn missing_right(&self, command: &Command) -> Option<&'static str> {
        self.lacks(command.right.as_deref().and_then(FunctionRight::from_name), command.effect)
    }

    fn lacks(&self, right: Option<FunctionRight>, effect: crate::Effect) -> Option<&'static str> {
        // Reading needs no right per function, except exporting what is read.
        let right = right.filter(|r| effect != crate::Effect::Read || *r == FunctionRight::Export);
        if let Some(right) = right.filter(|r| !self.rights.may_function(*r)) {
            return Some(right.title());
        }
        // Who may only review runs a command that changes review records or inspection results: what it changed is checked after it.
        if effect == crate::Effect::Change && !self.rights.may_change() {
            return Some(ProjectRight::EditProject.title());
        }
        None
    }

    /// Checks the arguments (renamed parameters are also taken by their old names) and
    /// runs the command. A command that fails leaves the project as it was. The change
    /// is not recorded anywhere: front ends with a history use [`Plugins::run_txn`].
    pub fn run(&self, command: &Command, prj: &mut Project, args: &Map<String, Value>) -> Result<Value, String> {
        let args = crate::builtin::current_names(&command.name, args);
        error_kind::clear();
        params::check(&command.params, &args)?;
        self.allowed(command)?;
        let before = prj.clone();
        openecraft_core::model::released::clear();
        let symbols = self.symbols_named(command, prj, &args);
        add_symbols(prj, &symbols);
        let result = (command.run)(prj, &Args(&args)).and_then(|v| match self.rights.refused(&before, prj) {
            Some(reason) => Err(reason),
            None => Ok(v),
        });
        if result.is_err() {
            *prj = before;
        }
        result.map_err(command_error)
    }

    /// Like [`Plugins::run`] for a command that only reads: it runs on one copy of `prj`,
    /// which stays as it is whatever the command does.
    pub fn run_read(&self, command: &Command, prj: &Project, args: &Map<String, Value>) -> Result<Value, String> {
        let args = crate::builtin::current_names(&command.name, args);
        error_kind::clear();
        params::check(&command.params, &args)?;
        self.allowed(command)?;
        openecraft_core::model::released::clear();
        (command.run)(&mut prj.clone(), &Args(&args)).map_err(command_error)
    }

    /// Like [`Plugins::run`], as one transaction of `history` named after the command and
    /// made by `origin`: a failing command changes neither the project nor the log, a
    /// successful one is one undo step together with the fixups that follow it (ids of new
    /// devices with `sync_ids`, structure boxes, cable glands). The answer names what they
    /// did (`structure_kept`, `glands_added`, `glands_missing`); the devices that could not
    /// follow their structure box are also returned. `prj` is the working copy: the command
    /// runs on it and a failure puts it back as it was.
    pub fn run_txn(&self, command: &Command, history: &mut History, prj: &mut Project, origin: EngineOrigin, sync_ids: bool, args: &Map<String, Value>) -> Result<(Value, Vec<String>), String> {
        let args = crate::builtin::current_names(&command.name, args);
        error_kind::clear();
        params::check(&command.params, &args)?;
        self.allowed(command)?;
        // A command with a context takes its ops back when it fails: its project is copied only for the run that may start the next revision.
        let again = args.get(START_REVISION).and_then(Value::as_bool).unwrap_or(false);
        // A symbol of a plugin that the command names goes into the project's library in the same step.
        let symbols = self.symbols_named(command, prj, &args);
        let before = (command.ctx.is_none() || again).then(|| {
            openecraft_core::engine::stats::cloned_project();
            prj.clone()
        });
        history.set_typed(crate::builtin::TYPED);
        openecraft_core::model::released::clear();
        let mut run = Self::attempt(command, history, prj, sync_ids, &args, &symbols, None);
        // An edit of released pages: with `start_revision` the next revision is started in the same step and the command runs again.
        if let (Err(e), true, Some(before)) = (&run.0, again, &before) {
            if let Some(refusal) = openecraft_core::model::released::take(e).filter(|r| r.can_start_revision()) {
                *prj = before.clone();
                let date = self.today.map(|f| f()).unwrap_or_default();
                run = Self::attempt(command, history, prj, sync_ids, &args, &symbols, Some((&refusal.pages, &date)));
            }
        }
        let (result, ops, fixups) = run;
        // A step that changes a protected object or device is taken back (roadmap 2.36).
        // A command with a context has its fixups in its ops already; a plain one is looked at after its fixups too.
        // A command with a context is also asked whether it makes a message set to prevent errors (F15.2); a plain one after its fixups.
        let prevented = || command.ctx.as_ref().and_then(|_| crate::prevent::prevented(self.checks(), history.committed(), prj));
        let result = match result.map(|v| (v, openecraft_core::model::protection::refused(history.committed(), prj, &command.name).or_else(|| openecraft_core::placements::refused(history.committed(), prj)).or_else(|| self.rights.refused(history.committed(), prj)).or_else(prevented))) {
            Ok((_, Some(reason))) => {
                if before.is_none() {
                    let undo: Vec<_> = ops.iter().flatten().rev().map(openecraft_core::engine::Op::inverse).collect();
                    prj.apply_step(&undo).map_err(|e| e.to_string())?;
                }
                Err(reason)
            }
            r => r.map(|(v, _)| v),
        };
        let mut value = match result {
            Ok(v) => v,
            Err(e) => {
                if let Some(before) = before {
                    *prj = before;
                }
                // An edit of released pages that was not started: the error names the parameter.
                return Err(command_error(e));
            }
        };
        if sync_ids {
            prj.sync_device_ids();
        } else {
            // The setters leave a holder unbound: bind it, and look up a bound one whose text disagrees, as the sync does, without adding names rows.
            prj.bind_devices();
        }
        let (kept, glands) = fixups.unwrap_or_else(|| {
            let kept = openecraft_core::structure_boxes::follow(prj, history.committed());
            openecraft_core::conndef::follow(prj, history.committed(), None);
            openecraft_core::line::follow(prj, history.committed(), None);
            openecraft_core::checks::follow(prj, history.committed(), None);
            openecraft_core::model::jumper_links::follow(prj, history.committed(), None);
            let glands = openecraft_core::routing3d::glands::follow(prj, history.committed(), None);
            if sync_ids {
                prj.sync_device_ids();
            }
            prj.follow_library_ids(history.committed());
            (kept, glands)
        });
        if let Some(map) = value.as_object_mut() {
            if !kept.is_empty() {
                map.insert("structure_kept".into(), Value::from(kept.clone()));
            }
            if !glands.added.is_empty() {
                map.insert("glands_added".into(), Value::from(glands.added));
            }
            if !glands.unplaced.is_empty() {
                map.insert("glands_missing".into(), crate::builtin::panel::unplaced_json(&glands.unplaced));
            }
        }
        // Asked only for a plain command: one with a context was asked above (the guard of prevent errors runs checks).
        let refused = || openecraft_core::model::protection::refused(history.committed(), prj, &command.name).or_else(|| openecraft_core::placements::refused(history.committed(), prj)).or_else(|| self.rights.refused(history.committed(), prj)).or_else(|| crate::prevent::prevented(self.checks(), history.committed(), prj));
        if let Some(reason) = command.ctx.is_none().then(refused).flatten() {
            if let Some(before) = before {
                *prj = before;
            }
            return Err(reason);
        }
        // A plain command (`Registry::command`) changed the project in place: its step is the typed ops of what it did with
        // its fixups (`engine::diff`; where old files repeat ids, the pages are set whole, as on a copy).
        let ops = ops.unwrap_or_else(|| openecraft_core::engine::diff(history.committed(), prj).into_iter().map(openecraft_core::engine::Op::Typed).collect());
        let undo: Vec<_> = ops.iter().rev().map(openecraft_core::engine::Op::inverse).collect();
        let own = std::mem::replace(&mut history.origin, origin);
        let done = ops.is_empty() || history.track_ops(prj, ops, &command.name);
        history.origin = own;
        // The ops do not fit the committed project (an edit still pending, which the front ends commit first): the
        // command is taken back, so that no change is left without a step.
        if !done {
            match before {
                Some(before) => *prj = before,
                None => prj.apply_step(&undo).map_err(|e| e.to_string())?,
            }
            return Err(openecraft_i18n::tr("The change could not be made an undo step and was not made").to_string());
        }
        Ok((value, kept))
    }

    /// The commands of a batch as the `steps` of the tool `batch` name them (`[{"command": name, "args": {…}}]`), their
    /// arguments checked before any runs; an error names the step, counted from 0.
    pub fn batch(&self, steps: &[Value]) -> Result<Batch, String> {
        steps
            .iter()
            .enumerate()
            .map(|(i, step)| {
                let name = step.get("command").and_then(Value::as_str).ok_or_else(|| tr_fmt!("Step {} of the batch names no command", i))?;
                let command = self.command(name).ok_or_else(|| error_kind::coded(ErrorKind::NotFound, tr_fmt!("Step {} of the batch: unknown command {}", i, name)))?;
                let args = match step.get("args") {
                    None | Some(Value::Null) => Map::new(),
                    Some(Value::Object(args)) => crate::builtin::current_names(name, args),
                    Some(_) => return Err(tr_fmt!("Step {} of the batch: its args must be a JSON object", i)),
                };
                params::check(&command.params, &args).map_err(|e| error_kind::coded(error_kind::kind_of(&e), tr_fmt!("Step {} of the batch ({}): {}", i, name, e)))?;
                Ok((command.clone(), args))
            })
            .collect()
    }

    /// Runs the commands of `batch` one after another as one transaction of `history` (see [`Plugins::run_txn`]): one
    /// undo step named `batch`, so that whatever follows a change (the analysis, a redraw, a save) follows once. When a
    /// command fails the steps before it are taken back as well and the error names it; the project is as it was.
    /// `known`: nothing was written to `prj` beyond the last step (`History::set_known`); between the commands
    /// nothing else writes it. Gives the answer of every command and the devices that could not follow their
    /// structure box.
    pub fn run_batch(&self, batch: &Batch, history: &mut History, prj: &mut Project, origin: EngineOrigin, sync_ids: bool, known: bool) -> Result<(Vec<Value>, Vec<String>), String> {
        let (mut values, mut kept) = (Vec::with_capacity(batch.len()), Vec::new());
        let (mut made, mark) = (false, history.batch_mark());
        for (i, (command, args)) in batch.iter().enumerate() {
            let state = history.state();
            history.set_known(known || i > 0);
            let ran = self.run_txn(command, history, prj, origin, sync_ids, args);
            history.set_known(false);
            match ran {
                Ok((value, k)) => {
                    values.push(value);
                    kept.extend(k);
                }
                Err(e) => {
                    // The batch fails with the kind of the step that failed.
                    let kind = error_kind::kind_of(&e);
                    if made {
                        history.take_back_batch(prj, mark);
                    }
                    return Err(error_kind::coded(kind, tr_fmt!("Step {} of the batch ({}) failed, the batch was taken back: {}", i, command.name, e)));
                }
            }
            // Joined at once, so that a batch longer than the undo history keeps every step.
            if history.state() != state {
                if made {
                    history.join_batch();
                }
                made = true;
            }
        }
        if made {
            history.name_last(crate::output::BATCH.name);
        }
        Ok((values, kept))
    }

    /// One run of `command` on `prj`, with the next revision started for the released pages `start` first. Gives its
    /// result, the ops of a command with a context body and the fixups that followed it.
    #[allow(clippy::type_complexity)]
    fn attempt(command: &Command, history: &History, prj: &mut Project, sync_ids: bool, args: &Map<String, Value>, symbols: &[openecraft_core::model::symlib::UserSymbol], start: Option<(&[u64], &str)>) -> (Result<Value, String>, Option<Vec<openecraft_core::engine::Op>>, Option<(Vec<String>, openecraft_core::routing3d::glands::Glands)>) {
        let mut fixups = None;
        let (result, ops) = match &command.ctx {
            Some(body) => {
                let mut ctx = Ctx::new(prj);
                let start_next = |p: &mut Project, (pages, date): (&[u64], &str)| {
                    let author = openecraft_core::settings::signer(&[], &p.info.creator);
                    openecraft_core::revision::start_next(p, pages, date, &author).map(|_| ())
                };
                // A command that is no typed one (an external plugin's) starts the revision where old files repeat ids too.
                let added = match symbols {
                    [] => Ok(()),
                    _ => ctx.edit(|p| {
                        add_symbols(p, symbols);
                        Ok(())
                    }),
                };
                let mut result = added
                    .and_then(|()| match start {
                        Some(start) if crate::builtin::TYPED.contains(&command.name.as_str()) => ctx.edit(|p| start_next(p, start)),
                        Some(start) => edit_copy(&mut ctx, |p| start_next(p, start)),
                        None => Ok(()),
                    })
                    .and_then(|()| body(&mut ctx, &Args(args)));
                // Further placements follow their function (its tag, its data when it was deleted), before the ids are synced.
                if result.is_ok() && openecraft_core::placements::touched(ctx.ops()) {
                    let before = history.committed();
                    let follow = openecraft_core::placements::changes(ctx.project(), before);
                    if !follow.is_empty() {
                        result = result.and_then(|v| ctx.edit(|p| { follow.apply(p, before); Ok(()) }).map(|_| v));
                    }
                }
                // The ids of new devices are part of the step (`names`), not a leftover of it; they change the fields beside the pages only.
                if sync_ids {
                    result = result.and_then(|v| ctx.beside_pages().edit(|p| { p.sync_device_ids(); Ok(()) }).map(|_| v));
                }
                // The fixups are part of the command's ops too, so they are no breach of TYPED.
                if result.is_ok() {
                    let before = history.committed();
                    let mut done = None;
                    // Without structure boxes or regions that give identifiers the devices do not follow them, and the glands look at the pages the ops name only: no copy of the project.
                    let boxes = |p: &Project| p.pages.iter().any(openecraft_core::structure::has_givers);
                    let named = (!boxes(ctx.project()) && !boxes(before)).then(|| openecraft_core::changes::ChangeSet::of_ops_in(ctx.ops(), ctx.project()).only_pages()).flatten();
                    // Definition points follow their wires: an edit of their pages alone, most steps need none.
                    let loose = openecraft_core::conndef::loose_pages(ctx.project(), before, named.as_deref());
                    if !loose.is_empty() {
                        let bound = ctx.on_pages(&loose).edit(|p| {
                            openecraft_core::conndef::follow(p, before, Some(&loose));
                            Ok(())
                        });
                        // Where old files repeat ids the points are bound at the next open.
                        bound.unwrap_or_default();
                    }
                    if named.is_some() {
                        ctx.beside_pages();
                    }
                    // Where old files repeat ids the fixups cannot be typed ops: they are left to `run_txn`, which runs them on the
                    // project, and the step takes them as what differs beyond the ops.
                    let edited = ctx.edit(|p| {
                        let kept = if named.is_some() { Vec::new() } else { openecraft_core::structure_boxes::follow(p, before) };
                        let glands = openecraft_core::routing3d::glands::follow(p, before, named.as_deref());
                        // The accepted messages of what the step deleted go with it (beside the pages).
                        openecraft_core::checks::follow(p, before, named.as_deref());
                        // A deleted terminal leaves the jumpers of its strip in the same step (plan 2.21, decision B).
                        openecraft_core::model::jumper_links::follow(p, before, named.as_deref());
                        // The core rows of the cables follow the cores of the wires (plan 2.29, PR 2).
                        openecraft_core::line::follow(p, before, named.as_deref());
                        // An identifier the renamed devices no longer use is dropped in this step, not in the next one.
                        if sync_ids {
                            p.sync_device_ids();
                        }
                        // The library items lie beside the pages: a step that names pages only may still add, remove or rename one
                        // (it compares their keys, no copy).
                        p.follow_library_ids(before);
                        done = Some((kept, glands));
                        Ok(())
                    });
                    if edited.is_ok() {
                        fixups = done;
                    }
                }
                // A command that failed takes its ops back, so that the project is as it was.
                if result.is_err() {
                    ctx.rollback();
                }
                (result, Some(ctx.into_ops()))
            }
            None => {
                add_symbols(prj, symbols);
                let started = match start {
                    Some((pages, date)) => {
                        let author = openecraft_core::settings::signer(&[], &prj.info.creator);
                        openecraft_core::revision::start_next(prj, pages, date, &author).map(|_| ())
                    }
                    None => Ok(()),
                };
                let result = started.and_then(|()| (command.run)(prj, &Args(args)));
                if result.is_ok() {
                    let before = history.committed();
                    openecraft_core::placements::changes(prj, before).apply(prj, before);
                }
                (result, None)
            }
        };
        (result, ops, fixups)
    }

    /// Issues of all checks; a failing check is reported as error.
    /// Runs the enabled checks; the project's check settings change levels, hide
    /// switched off messages and mark accepted ones.
    /// The checks run at the same time where the platform has threads.
    pub fn check(&self, prj: &Project, an: &Analysis) -> Vec<Issue> {
        run_checks(self.checks(), prj, an)
    }

    /// A check run of a scope ([`run_check`]): the issues after it, from those of the run before (`previous`).
    pub fn check_run(&self, prj: &Project, an: &Analysis, run: &CheckRun, previous: &[Issue]) -> Vec<Issue> {
        run_check(self.checks(), prj, an, run, previous)
    }

    /// Like [`Plugins::check`], keeping the results of the checks that declare what they read in `queries`.
    pub fn check_in(&self, queries: &mut CheckQueries, prj: &Project, an: &Analysis) -> Vec<Issue> {
        run_checks_in(queries, self.checks(), prj, an)
    }
}

/// Adds symbols of plugins to the library of the project, which keeps its manual order. Without any the library stays
/// shared with the copies of the project.
fn add_symbols(prj: &mut Project, symbols: &[openecraft_core::model::symlib::UserSymbol]) {
    if !symbols.is_empty() {
        openecraft_core::symlib::merge(&mut prj.symbols, openecraft_core::symlib::SymbolLibrary { symbols: symbols.to_vec() });
    }
}

/// The error of a command as the command line and MCP show it: an edit of released pages names the parameter that
/// starts the next revision. Its kind (`locked`) stays with the new text.
fn command_error(e: String) -> String {
    match openecraft_core::model::released::take(&e) {
        Some(refusal) => error_kind::coded(ErrorKind::Locked, refusal.command_message()),
        None => e,
    }
}

/// Runs `checks` that the project enables (e.g. the checks of [`Plugins::checks`] taken
/// along to another thread) with the project's settings applied to what they find.
pub fn run_checks<'a>(checks: impl IntoIterator<Item = &'a Check>, prj: &Project, an: &Analysis) -> Vec<Issue> {
    // Nothing is kept for a run after this one: every check runs its function, no area is copied.
    checks_until(None, checks, prj, an, &|| false).unwrap_or_default()
}

/// Like [`run_checks`], with the results of `queries` from the runs before: a check that
/// declares what it reads runs again only when that changed; the others run now, at the
/// same time where the platform has threads. The issues follow the order of the checks.
pub fn run_checks_in<'a>(queries: &mut CheckQueries, checks: impl IntoIterator<Item = &'a Check>, prj: &Project, an: &Analysis) -> Vec<Issue> {
    run_checks_until(queries, checks, prj, an, &|| false).unwrap_or_default()
}

/// Like [`run_checks_in`], asking `cancelled` before each check: once it says yes no
/// further check starts and the result is `None` (what ran is dropped), so a job whose
/// project changed meanwhile stops at its next check instead of after the last one.
pub fn run_checks_until<'a>(queries: &mut CheckQueries, checks: impl IntoIterator<Item = &'a Check>, prj: &Project, an: &Analysis, cancelled: &(dyn Fn() -> bool + Sync)) -> Option<Vec<Issue>> {
    checks_until(Some(queries), checks, prj, an, cancelled)
}

/// [`run_checks_until`], with the queries or without (each check runs its function).
fn checks_until<'a>(queries: Option<&mut CheckQueries>, checks: impl IntoIterator<Item = &'a Check>, prj: &Project, an: &Analysis, cancelled: &(dyn Fn() -> bool + Sync)) -> Option<Vec<Issue>> {
    let checks: Vec<&Check> = checks.into_iter().filter(|c| c.runs(prj)).collect();
    if cancelled() {
        return None;
    }
    let queries = queries.map(|q| {
        q.prepare(checks.iter().copied(), prj, an);
        &*q
    });
    // Once a check saw the cancel, the others do not ask again.
    let stopped = std::sync::atomic::AtomicBool::new(false);
    let found = openecraft_core::frame::with_column_offsets(prj, || openecraft_core::analysis::par_map(&checks, |c| {
        if stopped.load(std::sync::atomic::Ordering::Relaxed) || cancelled() {
            stopped.store(true, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        Some(queries.and_then(|q| q.ask(c, prj, an)).unwrap_or_else(|| match (c.run)(prj, an) {
            Ok(found) => found,
            Err(e) => vec![openecraft_core::issue!(Severity::Error, None, "Check {} failed: {}", c.name, e)],
        }))
    }));
    let found: Vec<Vec<Issue>> = found.into_iter().collect::<Option<_>>()?;
    let labelled = checks.iter().zip(found).flat_map(|(c, issues)| {
        issues.into_iter().map(|mut i| {
            i.check = c.name.clone();
            i
        })
    });
    Some(openecraft_core::checks::apply_settings(prj, labelled.collect()))
}

/// The message of a check that failed.
const FAILED: &str = "Check {} failed: {}";

/// The issue says that its check failed: it found nothing else then.
pub(crate) fn is_failure(i: &Issue) -> bool {
    i.key() == Some(FAILED)
}

/// The name of the check that found an accepted issue, from its stored finding key
/// (`Issue::finding_key`, the code `check.template` or `check`).
pub fn accepted_check(id: &str) -> &str {
    openecraft_core::issue::key_check(id)
}

/// A check run of a scope (roadmap F15.3) with the project's settings applied: the issues
/// after it, from those of the run before (`previous`; empty on the command line).
///
/// - A local check with an entry per page ([`Check::pages`]) is asked about the pages of the
///   scope only; every other check runs whole and keeps the issues in the scope
///   ([`CheckRun::covering`]: by its target or any of its objects; an issue without either
///   lies in no scope but the project). Of a check asked about some pages only, the scope
///   holds its issues on those pages: it was not asked about the others.
/// - The issues of `previous` outside the scope stay as they are; those inside are replaced.
/// - Completed only: only the checks with an accepted issue run, and only the accepted
///   issues of the scope are replaced: those still found stay, the others are gone, and
///   every other issue of `previous` stays as it was. New issues are not added.
///
/// No query is kept: a scoped result is no result of the whole project.
pub fn run_check<'a>(checks: impl IntoIterator<Item = &'a Check>, prj: &Project, an: &Analysis, run: &CheckRun, previous: &[Issue]) -> Vec<Issue> {
    let completed: std::collections::BTreeSet<&str> = prj.check_settings.accepted.iter().map(|a| accepted_check(&a.id)).collect();
    let checks: Vec<&Check> = checks.into_iter().filter(|c| c.runs(prj)).filter(|c| !run.completed_only || completed.contains(c.name.as_str())).collect();
    let pages = run.pages().map(|p| p.into_iter().filter(|p| *p < prj.pages.len()).collect::<Vec<usize>>());
    let failed = |c: &Check, e: String| vec![openecraft_core::issue!(Severity::Error, None, "Check {} failed: {}", c.name, e)];
    let found = openecraft_core::analysis::par_map(&checks, |c| match (&c.pages, &pages) {
        (Some(some), Some(pages)) => some(prj, an, pages).unwrap_or_else(|e| failed(c, e)),
        _ => (c.run)(prj, an).unwrap_or_else(|e| failed(c, e)),
    });
    let labelled = checks.iter().zip(found).flat_map(|(c, issues)| {
        issues.into_iter().map(|mut i| {
            i.check = c.name.clone();
            i
        })
    });
    // A check that failed is reported whatever the scope, in place of its failure before.
    let ran: std::collections::BTreeSet<&str> = checks.iter().map(|c| c.name.as_str()).collect();
    let failure = is_failure;
    let covers = run.covering(prj);
    let paged: std::collections::BTreeSet<&str> = checks.iter().filter(|c| c.pages.is_some() && pages.is_some()).map(|c| c.name.as_str()).collect();
    let asked = |i: &Issue| !paged.contains(i.check.as_str()) || i.target.is_some_and(|t| pages.as_ref().is_some_and(|p| p.contains(&t.0)));
    let replaced = |i: &Issue| (failure(i) && ran.contains(i.check.as_str())) || (covers(i) && asked(i) && (!run.completed_only || i.accepted));
    let fresh = openecraft_core::checks::apply_settings(prj, labelled.collect()).into_iter().filter(|i| failure(i) || replaced(i));
    let mut issues: Vec<Issue> = previous.iter().filter(|i| !replaced(i)).cloned().chain(fresh).collect();
    issues.sort_by_key(|i| i.severity);
    issues
}

/// Changes the project of `ctx` by `f` on a copy and records what it did as typed ops (`engine::diff`), where old files
/// repeat ids with the pages, device rows or parts set whole: for the body of a command that is no typed one (an external
/// plugin's), which `Ctx::edit` would refuse there. A failing `f` changes nothing.
pub(crate) fn edit_copy<R>(ctx: &mut Ctx, f: impl FnOnce(&mut Project) -> Result<R, String>) -> Result<R, String> {
    let mut next = ctx.project().clone();
    let r = f(&mut next)?;
    for op in openecraft_core::engine::diff(ctx.project(), &next) {
        ctx.apply(op)?;
    }
    Ok(r)
}

/// The event of the changes `changes`, at `revision`.
/// The event of `changes` with the ids of `objects`; one of `everything` when the objects are not all known.
fn event_of(changes: &openecraft_core::changes::ChangeSet, objects: &openecraft_core::changes::Objects, revision: u64) -> crate::ProjectEvent {
    use openecraft_core::changes::Input;
    let mut e = crate::ProjectEvent { revision, everything: objects.partial, ..Default::default() };
    for ((change, kind), ids) in &objects.ids {
        e.objects.entry(change.name()).or_default().insert(*kind, ids.iter().copied().collect());
    }
    for input in &changes.0 {
        match input {
            Input::Page(id) => e.pages.push(*id),
            Input::Enclosure(id) => e.enclosures.push(*id),
            Input::Pages => e.areas.push("pages".into()),
            Input::Layout => e.areas.push("layout".into()),
            Input::Area(name) => e.areas.push((*name).into()),
            // Beside `Area("devices")`, which the event names.
            Input::Device(_) => {}
            Input::All => e.everything = true,
        }
    }
    e
}

#[cfg(test)]
mod tests;
