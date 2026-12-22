//! Extension points: what a plugin or a built-in area adds to a [`Registry`]. The
//! front ends (editor, command line, MCP server) take commands, checks, reports,
//! exporters, importers, letter code schemes, prompts and device models of the
//! simulation from the registries of `openecraft_api::Plugins`, so an extension is
//! available everywhere at once.

use crate::engine::Ctx;
pub use crate::model::structure::LetterScheme;
use crate::model::Project;
use crate::params::{Args, Param, Text};
use crate::analysis::Analysis;
use crate::charset::{Changed, Charset};
use crate::issue::Issue;
use crate::model::forms::ViewDef;
use crate::report_queries::{Area, Reader};
use crate::simulation::plc::{PlcError, PlcLink, PlcProgram, PlcSetup};
use crate::simulation::Model;
use crate::table::Table;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

pub type CommandFn = dyn Fn(&mut Project, &Args) -> Result<Value, String> + Send + Sync;
/// The body of a command that works through a [`Ctx`] and so makes typed ops only.
pub type CtxFn = dyn Fn(&mut Ctx, &Args) -> Result<Value, String> + Send + Sync;
pub type CheckFn = dyn Fn(&Project, &Analysis) -> Result<Vec<Issue>, String> + Send + Sync;
/// The issues of a local check on some pages (their indices): the entry of a scoped run ([`Check::pages`]).
pub type PageCheckFn = dyn Fn(&Project, &Analysis, &[usize]) -> Result<Vec<Issue>, String> + Send + Sync;
pub type ReportFn = dyn Fn(&Project, &Analysis) -> Result<Table, String> + Send + Sync;
/// A report that declares what it reads ([`Report::reads`]).
pub type ReadsFn = dyn Fn(&Reader) -> Result<Table, String> + Send + Sync;
/// What a report reads that is neither the project nor its analysis: a number that is another when it changed.
pub type StampFn = dyn Fn() -> u64 + Send + Sync;
/// The reports a plugin offers for a project, which depend on it ([`Registry::report_source`]).
/// It gets the report steps of all plugins ([`Registry::report_step`]) for the reports it gives to use.
pub type ReportSourceFn = dyn Fn(&Project, &ReportSteps) -> Vec<Report> + Send + Sync;
/// A code step of a report definition: the table of the definition in, the table shown out.
pub type ReportStepFn = dyn Fn(&Project, &Analysis, Table) -> Result<Table, String> + Send + Sync;
/// A code step that declares what it reads ([`Registry::report_step_reads`]): the table of the definition in, the table shown out.
pub type StepReadsFn = dyn Fn(&Reader, Table) -> Result<Table, String> + Send + Sync;
/// The report steps of the enabled plugins by name.
pub type ReportSteps = std::collections::BTreeMap<String, ReportStep>;
pub type ExportFn = dyn Fn(&Project, &Analysis, &Args) -> Result<Exported, String> + Send + Sync;
pub type ImportFn = dyn Fn(&[u8], &Args) -> Result<Imported, String> + Send + Sync;
/// What a check of [`Check::declared`] reads of the project, compared by value.
pub type SliceFn = dyn Fn(&Project) -> Slice + Send + Sync;
/// A check that declares what it reads ([`Declared`]).
pub type DeclaredFn = dyn Fn(&Reader) -> Result<Vec<Issue>, String> + Send + Sync;
/// Reads a file into records to import into the open project ([`Merger`]).
pub type MergeFn = dyn Fn(&[u8], &Args) -> Result<crate::interchange::Incoming, String> + Send + Sync;
pub type NotesFn = dyn Fn(&[u8]) -> Result<Vec<String>, String> + Send + Sync;
pub type PromptFn = dyn Fn(&Project, &Args) -> Result<String, String> + Send + Sync;
/// Translates lines of the project texts from the source language into a target language ([`Translator`]):
/// one answer per line, `None` for a line it cannot translate.
pub type TranslateFn = dyn Fn(&[String], &str, &str) -> Result<Vec<Option<String>>, String> + Send + Sync;

/// What an importer read: a project of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub project: Project,
    /// What the file holds and the project does not: one sentence each, shown to the
    /// user after the import.
    pub left_out: Vec<String>,
}

/// What an exporter produced: a text file or a binary one.
#[derive(Clone, Debug, PartialEq)]
pub enum Export {
    Text(String),
    Binary(Vec<u8>),
}

impl Export {
    pub fn into_bytes(self) -> Vec<u8> {
        match self {
            Export::Text(t) => t.into_bytes(),
            Export::Binary(b) => b,
        }
    }

    /// The content of a text export; `None` for a binary one.
    pub fn text(self) -> Option<String> {
        match self {
            Export::Text(t) => Some(t),
            Export::Binary(_) => None,
        }
    }
}

/// What an exporter produced with the names it had to change for its target
/// ([`Exporter::accepts`]): the front ends show them, so no name is changed silently.
#[derive(Clone, Debug, PartialEq)]
pub struct Exported {
    pub content: Export,
    pub changed: Vec<Changed>,
}

impl From<Export> for Exported {
    fn from(content: Export) -> Exported {
        Exported { content, changed: Vec::new() }
    }
}

impl Exported {
    pub fn into_bytes(self) -> Vec<u8> {
        self.content.into_bytes()
    }

    /// The content of a text export; `None` for a binary one.
    pub fn text(self) -> Option<String> {
        self.content.text()
    }
}

/// What a command does, for clients that ask the user before a call (the annotations
/// of the MCP tools). A command that does not say is taken to change the project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Only reads: the project, files and servers stay as they are.
    Read,
    /// Only adds to the project: nothing in it is changed, replaced or removed.
    Add,
    /// May change, replace or remove what is there.
    #[default]
    Change,
}

/// Words of command names written in capitals in a title.
const ACRONYMS: [&str; 16] = ["plc", "pdf", "dxf", "dwg", "csv", "aml", "cnc", "pv", "emc", "pct", "ema", "eplan", "xml", "id", "io", "3d"];

/// The title of a command for lists that show one: its name as words (`set_plc_card`:
/// `Set PLC card`).
pub fn title(name: &str) -> String {
    let words: Vec<String> = name.split('_').filter(|w| !w.is_empty()).map(|w| if ACRONYMS.contains(&w) { w.to_uppercase() } else { w.to_string() }).collect();
    let mut title = words.join(" ");
    if let Some(first) = title.get(..1).map(str::to_uppercase) {
        title.replace_range(..1, &first);
    }
    title
}

/// A function on the project with typed parameters. Offered as command of the command
/// line, tool of the MCP server and entry of the editor's Plugins menu; changes of the
/// project become one undo step.
#[derive(Clone)]
pub struct Command {
    pub name: String,
    pub help: Text,
    pub params: Vec<Param>,
    pub effect: Effect,
    /// What every host can call; for a command with a [`Command::ctx`] it runs that body on a
    /// context and drops the ops.
    pub run: Arc<CommandFn>,
    /// The body of a command that makes typed ops through a [`Ctx`] (`Registry::command_ctx`):
    /// `Plugins::run_txn` records the ops as the step instead of finding the change by comparison.
    pub ctx: Option<Arc<CtxFn>>,
    /// The command reads the project (the default). One that only reads shipped data
    /// ([`Registry::without_project`]) runs in the editor (without an open project), on the command line
    /// and in the MCP server before a project is open, on an empty project; only a command
    /// with the effect [`Effect::Read`] may say so (`openecraft_api::Plugins::add` refuses others).
    pub needs_project: bool,
    /// The right per function the command needs besides the right to change what it changes (roadmap 4.11): the
    /// name of an `openecraft_core::collab::FunctionRight` (`edit_library`, `edit_parts`, `generate`, `release`,
    /// `export`); `None`: none.
    pub right: Option<String>,
}

/// Adds its issues to the project check.
///
/// `run` is what every host can call. `reads` says what the findings depend on: a check
/// written as a plain function reads [`Reads::Everything`] and runs again after every
/// change; one that declares its reads ([`Check::reading`], [`Check::declared`],
/// [`Registry::check_reads`]) runs again only when what it reads differs.
#[derive(Clone)]
pub struct Check {
    pub name: String,
    pub title: Text,
    pub run: Arc<CheckFn>,
    pub scope: Scope,
    pub reads: Reads,
    /// The issues on some pages, for a local check: a run on some pages calls it once with
    /// those pages. Without it a scoped run runs the check whole and keeps the issues in
    /// the scope ([`CheckRun`]).
    pub pages: Option<Arc<PageCheckFn>>,
    /// What its messages mean and how to fix them (roadmap 6.10), shown beside each message.
    pub explanation: Option<Text>,
    /// The trade of the check (F15.2): `electrical`, `fluid`, `installation`, `process`, …; empty: every trade. A
    /// check scheme that keeps other trades only ([`CheckScheme::trades`](crate::model::checks::CheckScheme::trades))
    /// does not run it.
    pub trade: String,
}

/// What a check run covers (roadmap F15.3): the whole project, pages, or objects on
/// pages (a selection, the objects of a function); the front ends turn a structure node
/// or a device tag into pages or objects.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RunScope {
    #[default]
    Project,
    /// Page indices.
    Pages(Vec<usize>),
    /// Objects as (page index, item id).
    Items(Vec<(usize, u64)>),
}

/// A check run: its scope, "apply to the entire project" (the scope is ignored, the
/// whole project is checked) and "check only completed findings" (only the findings
/// accepted as checked are checked again, see `openecraft_api::Plugins::check_run`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckRun {
    pub scope: RunScope,
    pub entire_project: bool,
    pub completed_only: bool,
}

impl CheckRun {
    /// The scope that applies: the whole project with [`CheckRun::entire_project`].
    pub fn scope(&self) -> &RunScope {
        if self.entire_project { &RunScope::Project } else { &self.scope }
    }

    /// The pages a local check is asked about; `None` for all.
    pub fn pages(&self) -> Option<std::collections::BTreeSet<usize>> {
        match self.scope() {
            RunScope::Project => None,
            RunScope::Pages(p) => Some(p.iter().copied().collect()),
            RunScope::Items(items) => Some(items.iter().map(|i| i.0).collect()),
        }
    }

    /// The objects of the scope in `prj` as ids: those of its items, or the pages of it and
    /// every object on them; `None` for the whole project.
    pub fn object_ids(&self, prj: &Project) -> Option<std::collections::BTreeSet<u64>> {
        match self.scope() {
            RunScope::Project => None,
            RunScope::Pages(p) => Some(p.iter().filter_map(|p| prj.pages.get(*p)).flat_map(|pg| std::iter::once(pg.id).chain(crate::options::item_ids(pg))).collect()),
            RunScope::Items(items) => Some(items.iter().map(|i| i.1).collect()),
        }
    }

    /// Which issues of `prj` lie in the scope (roadmap 2.34): every issue for the whole
    /// project, otherwise one whose target is on a page of the scope or any of whose objects
    /// ([`Issue::object_ids`]) is in it, so that a finding about objects in and out of the
    /// scope is in it by each of them. An issue without a target or objects lies in no scope.
    pub fn covering<'a>(&'a self, prj: &Project) -> impl Fn(&Issue) -> bool + 'a {
        let ids = self.object_ids(prj);
        move |issue| match (self.scope(), &ids) {
            (RunScope::Project, _) | (_, None) => true,
            (scope, Some(ids)) => matches!((scope, issue.target), (RunScope::Pages(p), Some((page, _))) if p.contains(&page)) || issue.object_ids().iter().any(|id| ids.contains(id)),
        }
    }

    /// The issue lies in the scope ([`CheckRun::covering`], which finds the objects of the scope once).
    pub fn covers(&self, prj: &Project, issue: &Issue) -> bool {
        self.covering(prj)(issue)
    }
}

/// Whether the findings of a check depend only on the objects it is asked about and their
/// neighbours (`Local`: a run for a scope computes only those) or on the whole project
/// (`Global`: duplicate names, completeness of a device). Default `Global`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Local,
    #[default]
    Global,
}

/// What a check reads.
#[derive(Clone, Default)]
pub enum Reads {
    /// The project and the analysis as a whole (the wrapper of an old `fn(&Project, &Analysis)`).
    #[default]
    Everything,
    /// The areas of the project and its analysis it declares, as the reports do ([`Report::areas`]).
    Declared(Declared),
}

/// The reads of a check: `run` finds the issues through a [`Reader`] of `areas` and of `slice`. The
/// issues are kept while those areas, the slice and the language stay as they are; reading
/// another area is a bug the tests see ([`CheckQueries::undeclared`]).
#[derive(Clone)]
pub struct Declared {
    pub areas: Vec<Area>,
    /// A part of the project compared by value ([`Check::declared`]), given to `run` by
    /// the reader (`Reader::slice`, inside this crate only): finer than the areas.
    pub slice: Option<Arc<SliceFn>>,
    pub run: Arc<DeclaredFn>,
}

/// The part of the project a declared check reads, compared by value.
#[derive(Clone)]
pub struct Slice {
    value: Arc<dyn Any + Send + Sync>,
    same: fn(&dyn Any, &dyn Any) -> bool,
}

impl Slice {
    pub fn new<V: PartialEq + Send + Sync + 'static>(value: V) -> Slice {
        Slice { value: Arc::new(value), same: |a, b| matches!((a.downcast_ref::<V>(), b.downcast_ref::<V>()), (Some(a), Some(b)) if a == b) }
    }

    pub fn get<V: 'static>(&self) -> &V {
        self.value.downcast_ref().expect("slice read with another type than it was made with")
    }
}

impl PartialEq for Slice {
    fn eq(&self, other: &Self) -> bool {
        (self.same)(&*self.value, &*other.value)
    }
}

impl Check {
    /// A check that reads `read` of the project and nothing else: `run` gets only that.
    pub fn declared<V: PartialEq + Send + Sync + 'static>(name: &str, title: impl Into<Text>, read: impl Fn(&Project) -> V + Send + Sync + 'static, run: impl Fn(&V) -> Vec<Issue> + Send + Sync + 'static) -> Check {
        let (read, run) = (Arc::new(read), Arc::new(run));
        let (whole_read, whole_run) = (read.clone(), run.clone());
        Check {
            name: name.into(),
            title: title.into(),
            run: Arc::new(move |prj, _| Ok(whole_run(&whole_read(prj)))),
            scope: Scope::Global,
            pages: None,
            explanation: None,
            trade: String::new(),
            reads: Reads::Declared(Declared { areas: Vec::new(), slice: Some(Arc::new(move |prj| Slice::new(read(prj)))), run: Arc::new(move |rd| Ok(run(rd.slice::<V>()))) }),
        }
    }

    /// A check that reads the `areas` of its [`Reader`] and nothing else (`Reader::view`, `Reader::netlist`, …).
    pub fn reading(name: &str, title: impl Into<Text>, areas: &[Area], run: impl Fn(&Reader) -> Result<Vec<Issue>, String> + Send + Sync + 'static) -> Check {
        let run = Arc::new(run);
        let whole = run.clone();
        Check {
            name: name.into(),
            title: title.into(),
            run: Arc::new(move |prj, an| whole(&Reader::plain(prj, an))),
            scope: Scope::Global,
            pages: None,
            explanation: None,
            trade: String::new(),
            reads: Reads::Declared(Declared { areas: areas.to_vec(), slice: None, run }),
        }
    }

    /// Adds `read` to what a check of [`Check::reading`] is kept by: what its areas do not
    /// hold (the settings of this computer). Its `run` reads the value itself.
    pub fn comparing<V: PartialEq + Send + Sync + 'static>(mut self, read: impl Fn(&Project) -> V + Send + Sync + 'static) -> Check {
        if let Reads::Declared(d) = &mut self.reads {
            d.slice = Some(Arc::new(move |prj| Slice::new(read(prj))));
        }
        self
    }

    /// Gives the check the explanation of its messages ([`Check::explanation`]).
    pub fn explained(mut self, text: impl Into<Text>) -> Check {
        self.explanation = Some(text.into());
        self
    }

    /// Gives the check its trade ([`Check::trade`]).
    pub fn of_trade(mut self, trade: &str) -> Check {
        self.trade = trade.into();
        self
    }

    /// The check runs on `prj`: switched on in its check scheme, and of a trade the scheme keeps.
    pub fn runs(&self, prj: &Project) -> bool {
        prj.check_settings.is_enabled(&self.name) && prj.check_settings.keeps_trade(&self.trade)
    }

    /// Marks the check as local.
    pub fn local(mut self) -> Check {
        self.scope = Scope::Local;
        self
    }

    /// Marks the check as local with `run` as its entry for some pages ([`Check::pages`]).
    pub fn on_pages(mut self, run: impl Fn(&Project, &Analysis, &[usize]) -> Result<Vec<Issue>, String> + Send + Sync + 'static) -> Check {
        self.scope = Scope::Local;
        self.pages = Some(Arc::new(run));
        self
    }
}

/// A table generated from the project (editor: Reports, command line: `report`).
#[derive(Clone)]
pub struct Report {
    pub name: String,
    pub title: Text,
    /// Further search terms besides the title, not translated: the standards the report
    /// follows (`DIN VDE 0100-600`, `IEC 60364-6`), other names of it.
    pub keywords: Vec<String>,
    pub run: Arc<ReportFn>,
    /// The same report for the queries, declaring through its [`Reader`] what it reads, so
    /// that its table is kept while that stays as it is. Without it `run` is wrapped and
    /// counts as reading everything (computed again for every analysis).
    pub reads: Option<Arc<ReadsFn>>,
    /// The parts of the project and the analysis `reads` takes from its [`Reader`]; empty for a report that reads everything.
    pub areas: Vec<Area>,
    /// A number for what the report reads besides those (the device models of the simulation): the
    /// table is computed again when it changes.
    pub stamp: Option<Arc<StampFn>>,
    /// What `run` and `reads` compute, for a report whose functions are made anew for each project
    /// (a report source): the queries tell the report by this number instead of the addresses of its
    /// functions, so its table is kept across analyses while the number stays. None: by the addresses, which a later
    /// report may get again: a source whose `reads` hold more than the name of the report sets the number.
    pub key: Option<u64>,
}

impl Report {
    /// Whether a search finds the report: every word of `query` is in its title as shown,
    /// its name or one of its keywords (all in one of them), ignoring case, spaces and
    /// punctuation, so that `VDE 0100 600` finds `DIN VDE 0100-600`.
    pub fn matches(&self, title: &str, query: &str) -> bool {
        let words: Vec<String> = query.split_whitespace().map(squeeze).filter(|w| !w.is_empty()).collect();
        words.is_empty()
            || [title, self.name.as_str()].into_iter().chain(self.keywords.iter().map(String::as_str)).map(squeeze).any(|t| words.iter().all(|w| t.contains(w.as_str())))
    }
}

/// Lower case letters and digits of a text, without spaces and punctuation.
fn squeeze(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// A file generated from the project (editor: File › Export, command line: `export`).
/// `params` are what the host may pass (by convention `page`, the name of one page,
/// and `file`, the name the file is written under).
#[derive(Clone)]
pub struct Exporter {
    pub name: String,
    pub title: Text,
    /// File extension without the dot.
    pub extension: String,
    /// The export is binary (it can only be written to a file).
    pub binary: bool,
    pub params: Vec<Param>,
    /// The characters the target accepts in the names the export writes (PLC tags,
    /// block names); `None` if it takes every name as it is. The export maps the rest
    /// and lists every name it changed ([`Exported::changed`]).
    pub accepts: Option<Charset>,
    pub run: Arc<ExportFn>,
}

/// Reads the project file of another program as a new project (editor: File › Open,
/// command line: `import_project`).
#[derive(Clone)]
pub struct Importer {
    pub name: String,
    pub title: Text,
    /// File extensions without the dot, in lower case.
    pub extensions: Vec<String>,
    /// What the user may choose for an import (the editor asks, the command line
    /// takes them as options).
    pub params: Vec<Param>,
    pub run: Arc<ImportFn>,
    /// What to know about a file before it is imported, in sentences: what helps to
    /// choose the parameters (the editor shows them above the parameters, the command
    /// line with `inspect`).
    pub notes: Option<Arc<NotesFn>>,
}

impl Importer {
    /// Whether the importer reads files with this name.
    pub fn reads(&self, file: &str) -> bool {
        let extension = file.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
        self.extensions.contains(&extension)
    }

    /// What to know about this file before it is imported; nothing for an importer
    /// that does not say.
    pub fn notes_of(&self, bytes: &[u8]) -> Result<Vec<String>, String> {
        self.notes.as_ref().map_or(Ok(Vec::new()), |notes| notes(bytes))
    }
}

/// Reads a file of another system into records that are imported into the open project
/// (command line and MCP: `import_into`): it never writes; the records are matched to the
/// objects of the project by foreign key, then by key, and shown as a proposal before they
/// are applied (`crate::interchange`).
#[derive(Clone)]
pub struct Merger {
    pub name: String,
    pub title: Text,
    /// File extensions without the dot, in lower case.
    pub extensions: Vec<String>,
    pub params: Vec<Param>,
    pub run: Arc<MergeFn>,
}

impl Merger {
    /// Whether the merger reads files with this name.
    pub fn reads(&self, file: &str) -> bool {
        let extension = file.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
        self.extensions.contains(&extension)
    }
}

/// A task for an AI assistant: the text of a request, written from the project and the
/// parameters (editor: `/name` in the AI assistant, MCP: `prompts/get`, command line:
/// `get_prompt`). The text is for the model and stays English; the model answers in
/// the language of the user.
#[derive(Clone)]
pub struct Prompt {
    pub name: String,
    pub title: Text,
    /// What the prompt asks for, shown in the lists of prompts.
    pub help: Text,
    pub params: Vec<Param>,
    pub run: Arc<PromptFn>,
}

/// A code step of report definitions ([`Registry::report_step`]).
#[derive(Clone)]
pub struct ReportStep {
    pub name: String,
    pub title: Text,
    pub run: Arc<ReportStepFn>,
    /// What the step reads, when it declares it ([`Registry::report_step_reads`]); None: everything.
    pub reads: Option<StepReads>,
}

/// The reads of a code step: `run` gets the table of the definition and a [`Reader`] of `areas`.
#[derive(Clone)]
pub struct StepReads {
    pub areas: Vec<Area>,
    /// A number of this registration of the step, never given twice in the process: the tables of the
    /// definitions naming it are kept only while it stays, so a plugin loaded again with another function
    /// never serves a table of the one before.
    pub id: u64,
    pub run: Arc<StepReadsFn>,
}

pub type PaneFn = dyn Fn(&Project) -> Result<Table, String> + Send + Sync;

/// What changed in the project since the last event of the front end (docs/architecture/automation.md): sent after
/// the commit, a batch or several steps as one event, with the ids of what changed and never its values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectEvent {
    /// The revision of the project the event brings the plugin to.
    pub revision: u64,
    /// Hidden ids of the pages added, removed or edited.
    pub pages: Vec<u64>,
    /// Hidden ids of the enclosures of the panel layout added, removed or edited.
    pub enclosures: Vec<u64>,
    /// Other parts of the project that changed: `pages` (the list or its order), `layout`, or the name of a field.
    pub areas: Vec<String>,
    /// The front end no longer knows what changed (a long history): anything may have.
    pub everything: bool,
    /// The steps that made the change, oldest first, as far as the log still holds them.
    pub steps: Vec<EventStep>,
    /// The ids of the objects by kind of change (`created`, `changed`, `moved`, `deleted`) and kind of object
    /// ([`crate::changes::OBJECT_KINDS`]). Not all when `everything` is set.
    pub objects: BTreeMap<&'static str, BTreeMap<&'static str, Vec<u64>>>,
}

/// What an event handler is told of ([`ProjectEvent::only`]); empty for every change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subscription {
    /// `pages`, `layout` or the name of a field of the project.
    pub areas: Vec<String>,
    /// Kinds of change of objects: `created`, `changed`, `moved`, `deleted`.
    pub kinds: Vec<String>,
    /// Kinds of objects ([`crate::changes::OBJECT_KINDS`]).
    pub objects: Vec<String>,
}

impl Subscription {
    /// The changes of `areas`.
    pub fn areas(areas: &[&str]) -> Subscription {
        Subscription { areas: areas.iter().map(|a| a.to_string()).collect(), ..Default::default() }
    }

    /// The changes of the objects of the kinds `objects` (all when empty) by the kinds of change `kinds` (all when empty).
    pub fn objects(kinds: &[&str], objects: &[&str]) -> Subscription {
        let names = |l: &[&str]| l.iter().map(|a| a.to_string()).collect();
        Subscription { kinds: names(kinds), objects: names(objects), ..Default::default() }
    }

    fn of_objects(&self) -> bool {
        !self.kinds.is_empty() || !self.objects.is_empty()
    }
}

/// A step of the log behind an event: a transaction done, undone or redone.
#[derive(Clone, Debug, PartialEq)]
pub struct EventStep {
    /// Its number in the log, rising with every step (a cleared log starts again).
    pub seq: u64,
    pub kind: crate::engine::Kind,
    pub origin: crate::engine::Origin,
    /// The command that made it; empty for a direct edit.
    pub command: String,
}

impl ProjectEvent {
    /// The part of the event that `of` subscribes to ([`EventHandler::of`]): of the areas, `pages` takes the page ids
    /// and the list of pages, `layout` the enclosure ids and the layout, any other name that area; `kinds` and
    /// `objects` take the ids of those objects. Without `kinds` and `objects` the objects stay whole; an empty
    /// subscription takes it all. `None` when nothing of it is left; an event of `everything` is left whole.
    pub fn only(&self, of: &Subscription) -> Option<ProjectEvent> {
        if self.everything || (of.areas.is_empty() && !of.of_objects()) {
            return Some(self.clone());
        }
        let has = |a: &str| of.areas.iter().any(|x| x == a);
        let mut e = ProjectEvent { revision: self.revision, steps: self.steps.clone(), ..Default::default() };
        if has("pages") {
            e.pages = self.pages.clone();
        }
        if has("layout") {
            e.enclosures = self.enclosures.clone();
        }
        e.areas = self.areas.iter().filter(|a| has(a)).cloned().collect();
        let wanted = |l: &[String], name: &str| l.is_empty() || l.iter().any(|x| x == name);
        e.objects = match of.of_objects() {
            false => self.objects.clone(),
            true => self
                .objects
                .iter()
                .filter(|(change, _)| wanted(&of.kinds, change))
                .map(|(change, by_kind)| (*change, by_kind.iter().filter(|(kind, _)| wanted(&of.objects, kind)).map(|(k, ids)| (*k, ids.clone())).collect::<BTreeMap<_, _>>()))
                .filter(|(_, by_kind)| !by_kind.is_empty())
                .collect(),
        };
        let objects = of.of_objects() && !e.objects.is_empty();
        (!e.pages.is_empty() || !e.enclosures.is_empty() || !e.areas.is_empty() || objects).then_some(e)
    }
}

pub type EventFn = dyn Fn(&Project, &ProjectEvent) -> Result<(), String> + Send + Sync;

/// A handler of a plugin called after the project changed: it reads the project and cannot change it.
#[derive(Clone)]
pub struct EventHandler {
    pub name: String,
    /// What it subscribes to ([`ProjectEvent::only`]).
    pub of: Subscription,
    pub run: Arc<EventFn>,
}

/// A pane of a plugin: a table of the open project that the editor shows in the pane Plugin panes and computes
/// again after every change; the command line and the MCP server give it with `plugin_pane`.
#[derive(Clone)]
pub struct PluginPane {
    pub name: String,
    pub title: Text,
    /// What the pane shows, in the list of panes.
    pub help: Text,
    pub run: Arc<PaneFn>,
}

/// A machine translation of the project texts (roadmap 4.13): the lines without a translation go to it only on an
/// explicit command (`machine_translate`, the Languages pane), and what it answers is filled as machine-made
/// (`crate::translation::fill`). A service it calls keeps its address and key in the settings of its plugin.
#[derive(Clone)]
pub struct Translator {
    pub name: String,
    pub title: Text,
    /// What it translates with, in the lists of translators.
    pub help: Text,
    pub run: Arc<TranslateFn>,
}

impl Translator {
    /// The translations of `lines` from `source` into `target` by line; lines without one are left out.
    pub fn translate(&self, lines: &[String], source: &str, target: &str) -> Result<BTreeMap<String, String>, String> {
        let answers = (self.run)(lines, source, target)?;
        if answers.len() != lines.len() {
            return Err(openecraft_i18n::tr_fmt!("The translator {} gave {} answers for {} lines", self.name, answers.len(), lines.len()));
        }
        Ok(lines.iter().zip(answers).filter_map(|(l, t)| Some((l.clone(), t.filter(|t| !t.trim().is_empty())?))).collect())
    }
}

/// A button of a plugin in the ribbon (Plugins tab): it starts a command of the same plugin.
#[derive(Clone, Debug, PartialEq)]
pub struct RibbonButton {
    /// The command the button starts, one of the plugin's own.
    pub command: String,
    pub title: Text,
    /// The group the button is in; empty: the group named after the plugin.
    pub group: Text,
}

/// Makes the program of a PLC that runs in the simulation; none: the outputs are what is
/// forced; an error stops the PLC with it.
pub type PlcProgramFn = dyn Fn(&PlcSetup, &Args) -> Result<Option<Box<dyn PlcProgram>>, PlcError> + Send + Sync;
/// Links a PLC outside the simulation; may wait (a process, the network), so it is called
/// beside the window.
pub type PlcLinkFn = dyn Fn(&PlcSetup, &Args) -> Result<Box<dyn PlcLink>, PlcError> + Send + Sync;

/// What a PLC backend runs.
#[derive(Clone)]
pub enum PlcKind {
    /// A program the simulation runs itself (the Structured Text interpreter).
    Program(Arc<PlcProgramFn>),
    /// A PLC outside the simulation (a PLC gateway).
    Link(Arc<PlcLinkFn>),
}

/// A PLC the simulation can run with ([`Registry::plc_backend`]): the built-in program
/// or a PLC gateway of a plugin.
#[derive(Clone)]
pub struct PlcBackend {
    pub name: String,
    pub title: Text,
    /// Its settings (an AMS Net ID, an address): of the computer, not of the project.
    pub params: Vec<Param>,
    pub kind: PlcKind,
    /// The program a link starts, with its folder: the user allows it before it first runs.
    pub starts: Option<String>,
}

impl PlcBackend {
    pub fn is_link(&self) -> bool {
        matches!(self.kind, PlcKind::Link(_))
    }
}

/// What one plugin adds. Names are snake_case and unique among all plugins (commands
/// also among the built-in commands of the front ends), see `openecraft_api::Plugins::add`.
#[derive(Clone, Default)]
pub struct Registry {
    pub commands: Vec<Command>,
    pub checks: Vec<Check>,
    pub reports: Vec<Report>,
    /// Reports that depend on the project, such as its report definitions: listed beside
    /// [`Registry::reports`] by `openecraft_api::Plugins::reports_of`.
    pub report_sources: Vec<Arc<ReportSourceFn>>,
    /// Code steps a report definition names (`ReportDef::code`), by name.
    pub report_steps: Vec<ReportStep>,
    pub exporters: Vec<Exporter>,
    pub importers: Vec<Importer>,
    /// Imports into the open project.
    pub mergers: Vec<Merger>,
    /// Letter codes of device tags a project can choose (`crate::letter_codes`).
    pub letter_schemes: Vec<LetterScheme>,
    /// Navigators and lists of objects, listed before those of the project by
    /// `openecraft_api::Plugins::views_of`.
    pub views: Vec<ViewDef>,
    pub prompts: Vec<Prompt>,
    /// How symbols behave in the simulation (`crate::simulation::models`).
    pub device_models: Vec<Model>,
    /// The PLCs the simulation can run with.
    pub plc_backends: Vec<PlcBackend>,
    /// Buttons in the ribbon that start commands of the plugin.
    pub ribbon: Vec<RibbonButton>,
    pub panes: Vec<PluginPane>,
    /// Symbols of the plugin: user symbols (key `user:…`) that a project gets in its library when one is placed
    /// (`place_symbol`) or when the editor adds them (Add plugin symbols), so that it draws them without the plugin.
    pub symbols: Vec<crate::model::symlib::UserSymbol>,
    pub events: Vec<EventHandler>,
    /// Machine translations of the project texts.
    pub translators: Vec<Translator>,
}

impl Registry {
    pub fn command(&mut self, name: impl Into<String>, help: impl Into<Text>, params: Vec<Param>, run: impl Fn(&mut Project, &Args) -> Result<Value, String> + Send + Sync + 'static) -> &mut Self {
        self.commands.push(Command { name: name.into(), help: help.into(), params, effect: Effect::default(), run: Arc::new(run), ctx: None, needs_project: true, right: None });
        self
    }

    /// Like [`Registry::command`] for a body that takes a [`Ctx`]: every change it makes is a
    /// typed op, so the step it makes in a history keeps the ids of what it creates, deletes
    /// and moves. The body may capture (the simulation keeps the device models of its host).
    pub fn command_ctx(&mut self, name: impl Into<String>, help: impl Into<Text>, params: Vec<Param>, run: impl Fn(&mut Ctx, &Args) -> Result<Value, String> + Send + Sync + 'static) -> &mut Self {
        let run = Arc::new(run);
        let plain = run.clone();
        self.commands.push(Command {
            name: name.into(),
            help: help.into(),
            params,
            effect: Effect::default(),
            run: Arc::new(move |prj, args| plain(&mut Ctx::new(prj), args)),
            ctx: Some(run),
            needs_project: true,
            right: None,
        });
        self
    }

    /// Says that the command added last needs no project: it only reads shipped data. Its
    /// effect must be [`Effect::Read`], or the plugin is refused when it is added.
    pub fn without_project(&mut self) -> &mut Self {
        if let Some(c) = self.commands.last_mut() {
            c.needs_project = false;
        }
        self
    }

    /// Says which right per function the command added last needs (roadmap 4.11); a name that is no right is refused
    /// when the plugin is added.
    pub fn right(&mut self, right: &str) -> &mut Self {
        if let Some(c) = self.commands.last_mut() {
            c.right = Some(right.into());
        }
        self
    }

    /// Says what the command added last does.
    pub fn effect(&mut self, effect: Effect) -> &mut Self {
        if let Some(c) = self.commands.last_mut() {
            c.effect = effect;
        }
        self
    }

    pub fn check(&mut self, name: impl Into<String>, title: impl Into<Text>, run: impl Fn(&Project, &Analysis) -> Result<Vec<Issue>, String> + Send + Sync + 'static) -> &mut Self {
        self.checks.push(Check { name: name.into(), title: title.into(), run: Arc::new(run), scope: Scope::Global, reads: Reads::Everything, pages: None, explanation: None, trade: String::new() });
        self
    }

    /// Gives the check added last the explanation of its messages ([`Check::explanation`]).
    pub fn explain(&mut self, text: impl Into<Text>) -> &mut Self {
        if let Some(c) = self.checks.last_mut() {
            c.explanation = Some(text.into());
        }
        self
    }

    /// Makes the check added last a query that declares what it reads: `reads` finds its issues from the
    /// `areas` of its [`Reader`], and they are kept while those and the language stay as they are. Without
    /// this a check added with [`Registry::check`] reads everything. (The reports have [`Registry::reads`].)
    pub fn check_reads(&mut self, areas: &[Area], reads: impl Fn(&Reader) -> Result<Vec<Issue>, String> + Send + Sync + 'static) -> &mut Self {
        if let Some(c) = self.checks.last_mut() {
            c.reads = Reads::Declared(Declared { areas: areas.to_vec(), slice: None, run: Arc::new(reads) });
        }
        self
    }

    /// Gives the check added last its trade ([`Check::trade`]; every trade when not said).
    pub fn check_trade(&mut self, trade: &str) -> &mut Self {
        if let Some(c) = self.checks.last_mut() {
            c.trade = trade.into();
        }
        self
    }

    /// Says whether the check added last is local or global ([`Scope`]; global when not said).
    pub fn scope(&mut self, scope: Scope) -> &mut Self {
        if let Some(c) = self.checks.last_mut() {
            c.scope = scope;
        }
        self
    }

    /// Makes the check added last local with `run` as its entry for some pages: a run on some
    /// pages asks it about those pages only, in one call ([`Check::pages`]).
    pub fn check_pages(&mut self, run: impl Fn(&Project, &Analysis, &[usize]) -> Result<Vec<Issue>, String> + Send + Sync + 'static) -> &mut Self {
        if let Some(c) = self.checks.last_mut() {
            c.scope = Scope::Local;
            c.pages = Some(Arc::new(run));
        }
        self
    }

    pub fn report(&mut self, name: impl Into<String>, title: impl Into<Text>, run: impl Fn(&Project, &Analysis) -> Result<Table, String> + Send + Sync + 'static) -> &mut Self {
        self.reports.push(Report { name: name.into(), title: title.into(), keywords: Vec::new(), run: Arc::new(run), reads: None, areas: Vec::new(), stamp: None, key: None });
        self
    }

    /// Makes the report added last a query that declares what it reads: `reads` is its table from the `areas` of
    /// its [`Reader`], and the table is kept while those and the language stay as they are. `stamp` is a number
    /// for what it reads beside them (the device models of the simulation). Without this a report added with
    /// [`Registry::report`] reads everything.
    pub fn reads(&mut self, areas: &[Area], stamp: Option<Arc<StampFn>>, reads: impl Fn(&Reader) -> Result<Table, String> + Send + Sync + 'static) -> &mut Self {
        if let Some(r) = self.reports.last_mut() {
            r.reads = Some(Arc::new(reads));
            r.areas = areas.to_vec();
            r.stamp = stamp;
        }
        self
    }

    /// Adds reports that depend on the project: `source` gives them for the project asked
    /// about. A report it gives under the name of a fixed report is not listed.
    pub fn report_source(&mut self, source: impl Fn(&Project, &ReportSteps) -> Vec<Report> + Send + Sync + 'static) -> &mut Self {
        self.report_sources.push(Arc::new(source));
        self
    }

    /// Adds a code step a report definition can name (`ReportDef::code`): it turns the
    /// table of the definition into the table shown.
    pub fn report_step(&mut self, name: impl Into<String>, title: impl Into<Text>, run: impl Fn(&Project, &Analysis, Table) -> Result<Table, String> + Send + Sync + 'static) -> &mut Self {
        self.report_steps.push(ReportStep { name: name.into(), title: title.into(), run: Arc::new(run), reads: None });
        self
    }

    /// Adds a code step that declares what it reads: `run` turns the table of the definition into the
    /// table shown from the `areas` of its [`Reader`], so a definition naming it is kept while those, its
    /// own areas and the definition stay as they are. [`Registry::report_step`] reads everything.
    pub fn report_step_reads(&mut self, name: impl Into<String>, title: impl Into<Text>, areas: &[Area], run: impl Fn(&Reader, Table) -> Result<Table, String> + Send + Sync + 'static) -> &mut Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let run: Arc<StepReadsFn> = Arc::new(run);
        let plain = run.clone();
        let reads = StepReads { areas: areas.to_vec(), id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), run };
        self.report_steps.push(ReportStep { name: name.into(), title: title.into(), run: Arc::new(move |prj, an, t| plain(&Reader::plain(prj, an), t)), reads: Some(reads) });
        self
    }

    /// Sets the search terms of the report added last ([`Report::keywords`]).
    pub fn keywords<S: Into<String>>(&mut self, words: impl IntoIterator<Item = S>) -> &mut Self {
        if let Some(r) = self.reports.last_mut() {
            r.keywords = words.into_iter().map(Into::into).collect();
        }
        self
    }

    /// A text export without parameters.
    pub fn exporter(&mut self, name: impl Into<String>, title: impl Into<Text>, extension: impl Into<String>, run: impl Fn(&Project) -> Result<String, String> + Send + Sync + 'static) -> &mut Self {
        self.exporter_with(name, title, extension, false, Vec::new(), move |prj, _, _| run(prj).map(Export::Text))
    }

    /// An export with parameters, binary if `binary`.
    pub fn exporter_with<R: Into<Exported>>(
        &mut self,
        name: impl Into<String>,
        title: impl Into<Text>,
        extension: impl Into<String>,
        binary: bool,
        params: Vec<Param>,
        run: impl Fn(&Project, &Analysis, &Args) -> Result<R, String> + Send + Sync + 'static,
    ) -> &mut Self {
        let run = move |prj: &Project, an: &Analysis, args: &Args| run(prj, an, args).map(Into::into);
        self.exporters.push(Exporter { name: name.into(), title: title.into(), extension: extension.into(), binary, params, accepts: None, run: Arc::new(run) });
        self
    }

    /// Declares the characters the target of the exporter added last accepts in names.
    pub fn accepts(&mut self, charset: Charset) -> &mut Self {
        if let Some(e) = self.exporters.last_mut() {
            e.accepts = Some(charset);
        }
        self
    }

    /// An importer of the files with these extensions (without the dot).
    pub fn importer(&mut self, name: impl Into<String>, title: impl Into<Text>, extensions: &[&str], run: impl Fn(&[u8]) -> Result<Imported, String> + Send + Sync + 'static) -> &mut Self {
        self.importer_with(name, title, extensions, Vec::new(), move |bytes, _| run(bytes))
    }

    /// An importer with parameters the user may choose.
    pub fn importer_with(
        &mut self,
        name: impl Into<String>,
        title: impl Into<Text>,
        extensions: &[&str],
        params: Vec<Param>,
        run: impl Fn(&[u8], &Args) -> Result<Imported, String> + Send + Sync + 'static,
    ) -> &mut Self {
        let extensions = extensions.iter().map(|e| e.trim_start_matches('.').to_lowercase()).collect();
        self.importers.push(Importer { name: name.into(), title: title.into(), extensions, params, run: Arc::new(run), notes: None });
        self
    }

    /// Lets the importer added last say what to know about a file before it is
    /// imported ([`Importer::notes`]).
    pub fn notes(&mut self, notes: impl Fn(&[u8]) -> Result<Vec<String>, String> + Send + Sync + 'static) -> &mut Self {
        if let Some(i) = self.importers.last_mut() {
            i.notes = Some(Arc::new(notes));
        }
        self
    }

    /// A scheme of letter codes: the code of each object class
    /// (`crate::letter_codes::CLASSES`), alternatives after `|`.
    pub fn letter_scheme(&mut self, scheme: LetterScheme) -> &mut Self {
        self.letter_schemes.push(scheme);
        self
    }

    /// A navigator or list of objects as a definition ([`ViewDef`]).
    pub fn view(&mut self, def: ViewDef) -> &mut Self {
        self.views.push(def);
        self
    }

    /// A prompt for AI assistants ([`Prompt`]).
    pub fn prompt(
        &mut self,
        name: impl Into<String>,
        title: impl Into<Text>,
        help: impl Into<Text>,
        params: Vec<Param>,
        run: impl Fn(&Project, &Args) -> Result<String, String> + Send + Sync + 'static,
    ) -> &mut Self {
        self.prompts.push(Prompt { name: name.into(), title: title.into(), help: help.into(), params, run: Arc::new(run) });
        self
    }

    /// A device model of the simulation: what a placed symbol is in the circuit. The
    /// model registered last is asked first.
    pub fn device_model(&mut self, model: Model) -> &mut Self {
        self.device_models.push(model);
        self
    }

    /// A PLC the simulation can run with: a program of its own, or a PLC outside it.
    pub fn plc_backend(&mut self, backend: PlcBackend) -> &mut Self {
        self.plc_backends.push(backend);
        self
    }

    /// A handler called after the project changed ([`ProjectEvent`]); an error it gives is shown, the change stays.
    pub fn on_change(&mut self, name: impl Into<String>, run: impl Fn(&Project, &ProjectEvent) -> Result<(), String> + Send + Sync + 'static) -> &mut Self {
        self.on_change_of(name, Subscription::default(), run)
    }

    /// [`Registry::on_change`] for the changes `of` only ([`ProjectEvent::only`]): the handler is called with
    /// that part of an event, and not at all for an event without it.
    pub fn on_change_of(&mut self, name: impl Into<String>, of: Subscription, run: impl Fn(&Project, &ProjectEvent) -> Result<(), String> + Send + Sync + 'static) -> &mut Self {
        self.events.push(EventHandler { name: name.into(), of, run: Arc::new(run) });
        self
    }

    /// A symbol of the plugin; its key starts with `user:`.
    pub fn symbol(&mut self, symbol: crate::model::symlib::UserSymbol) -> &mut Self {
        self.symbols.push(symbol);
        self
    }

    /// A pane that shows the table `run` makes of the open project.
    pub fn pane(&mut self, name: impl Into<String>, title: impl Into<Text>, help: impl Into<Text>, run: impl Fn(&Project) -> Result<Table, String> + Send + Sync + 'static) -> &mut Self {
        self.panes.push(PluginPane { name: name.into(), title: title.into(), help: help.into(), run: Arc::new(run) });
        self
    }

    /// A button in the ribbon that starts the plugin's command `command`, in the group `group` (empty: the plugin's).
    pub fn ribbon_button(&mut self, command: impl Into<String>, title: impl Into<Text>, group: impl Into<Text>) -> &mut Self {
        self.ribbon.push(RibbonButton { command: command.into(), title: title.into(), group: group.into() });
        self
    }

    /// A reader of files whose records are imported into the open project ([`Merger`]).
    pub fn merger(
        &mut self,
        name: impl Into<String>,
        title: impl Into<Text>,
        extensions: &[&str],
        params: Vec<Param>,
        run: impl Fn(&[u8], &Args) -> Result<crate::interchange::Incoming, String> + Send + Sync + 'static,
    ) -> &mut Self {
        let extensions = extensions.iter().map(|e| e.trim_start_matches('.').to_lowercase()).collect();
        self.mergers.push(Merger { name: name.into(), title: title.into(), extensions, params, run: Arc::new(run) });
        self
    }

    /// A machine translation of the project texts ([`Translator`]).
    pub fn translator(
        &mut self,
        name: impl Into<String>,
        title: impl Into<Text>,
        help: impl Into<Text>,
        run: impl Fn(&[String], &str, &str) -> Result<Vec<Option<String>>, String> + Send + Sync + 'static,
    ) -> &mut Self {
        self.translators.push(Translator { name: name.into(), title: title.into(), help: help.into(), run: Arc::new(run) });
        self
    }

    /// Names of everything registered, with the kind (for the uniqueness check).
    pub fn names(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let c = self.commands.iter().map(|x| ("command", x.name.as_str()));
        let k = self.checks.iter().map(|x| ("check", x.name.as_str()));
        let r = self.reports.iter().map(|x| ("report", x.name.as_str()));
        let e = self.exporters.iter().map(|x| ("exporter", x.name.as_str()));
        let i = self.importers.iter().map(|x| ("importer", x.name.as_str())).chain(self.mergers.iter().map(|x| ("merger", x.name.as_str())));
        let l = self.letter_schemes.iter().map(|x| ("letter_scheme", x.name.as_str()));
        let w = self.views.iter().map(|x| ("view", x.name.as_str()));
        let p = self.prompts.iter().map(|x| ("prompt", x.name.as_str()));
        let m = self.device_models.iter().map(|x| ("device_model", x.name.as_str()));
        let v = self.panes.iter().map(|x| ("pane", x.name.as_str()));
        let h = self.events.iter().map(|x| ("event", x.name.as_str()));
        let s = self.report_steps.iter().map(|x| ("report_step", x.name.as_str()));
        let t = self.translators.iter().map(|x| ("translator", x.name.as_str()));
        let b = self.plc_backends.iter().map(|x| ("plc_backend", x.name.as_str()));
        c.chain(k).chain(r).chain(e).chain(i).chain(l).chain(w).chain(p).chain(m).chain(v).chain(h).chain(s).chain(t).chain(b)
    }
}

mod queries;
pub use queries::CheckQueries;

#[cfg(test)]
mod tests;
