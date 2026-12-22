//! State the tools work on: the open project (with its file, undo history and saved
//! state), the parts server and Autodesk Vault. The command line uses one session per
//! call, the MCP server one for the whole connection.

use crate::parts_server::{Http, Server};
use crate::project_server::ProjectServer;
use crate::vault::Vault;
use openecraft_core::archive::{self, Conversion};
use openecraft_api::output::Files;
use openecraft_api::params::Args;
use openecraft_api::Plugins;
use openecraft_core::analysis::{Analysis, QueryDb};
use openecraft_core::collab::{ProjectRole, Rights};
use openecraft_core::engine::{self, Op};
use openecraft_core::history::History;
use openecraft_core::model::{Project, FORMAT};
use openecraft_core::working_copy;
use openecraft_core::store::history::Writer;
use openecraft_core::store::{journal_history as folder_history, journal, layout, replay, split_folder as folder, Loaded, ProjectFolderStore, ProjectStore, Saved};
use openecraft_i18n::{tr, tr_fmt};
use openecraft_core::store::parts_index::PartsIndex;
use openecraft_parts::api::{PartQuery, SearchResult};
use openecraft_session::copies::{self, CopyNotice};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// Whether a project of an older file format may be written over in the current format.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Upgrade {
    /// `open_project` with `upgrade`: the original is kept beside it, then written over.
    Agreed,
    /// `open_project` without `upgrade`: it is not written; opening it with `upgrade` agrees.
    Ask,
    /// `--project` without `--upgrade`: `convert_project` upgrades the file.
    Convert,
}

struct Older {
    path: PathBuf,
    conv: Conversion,
    upgrade: Upgrade,
}

pub struct Session {
    project: Option<Project>,
    pub path: Option<PathBuf>,
    /// Archive the project was read from: saving writes a project file, not the archive.
    pub archive: Option<PathBuf>,
    /// The files of a split project as they were when it was opened or last saved.
    tracked: Option<folder::Tracked>,
    /// A working copy of a project folder or split project: what the computer's record
    /// keys it by, and whether its client number was registered when it was read and is
    /// not in the files yet ([`openecraft_core::working_copy`]).
    working: Option<(String, bool)>,
    /// Whether the project folder looks like a copy made by hand: `open_project` says so
    /// and `new_project_id` gives it an ID of its own.
    copies: CopyNotice,
    /// Project as last opened / saved; `None` if it was never saved.
    saved: Option<Project>,
    /// The files of the project folder were compared with `saved` since it was read: they are of
    /// this layout and format and name the rows it has (`ProjectStore::pages_stale`; otherwise the
    /// first write writes every file).
    rows_checked: bool,
    history: Option<History>,
    /// The number of the last step of the log of `history` kept in the history of the project
    /// folder ([`Session::keep_history`]).
    historied: u64,
    /// What the event handlers of the plugins were last told of.
    told: openecraft_api::Told,
    /// The query databases of the analysis: a tool takes what the edits since the last one did not change.
    queries: QueryDb,
    /// The analyses built ([`Session::analysis`], [`Session::checked`]): the tests count them.
    #[cfg(test)]
    pub analyses: u64,
    /// The file the project was read from when opening converted it from an older format:
    /// it is written over only with consent, after a backup of it (D-R5).
    older: Option<Older>,
    /// Whether the file of the project may be raised to the newest file format when a change
    /// needs it; none for a file this session wrote first, which is no older project.
    raise: Option<Upgrade>,
    /// Files of the project folder changed since this app last wrote it, as [`Session::open`]
    /// or a save that met changes of another program found them (a git merge or pull): the
    /// project data is to be checked.
    pub changed: Vec<String>,
    /// Warnings for the answer of the tool that runs ([`Session::take_warnings`]).
    warnings: Vec<String>,
    /// The segments of the journal of the project folder replayed on opening and the highest
    /// number replayed: they go once the folder holds the replayed changes.
    replayed: Option<(Vec<String>, u64)>,
    pub server: Server,
    pub vault: Vault,
    /// The project server the user named, if any ([`Session::open_shared`]).
    pub project_server: Option<ProjectServer>,
    /// The rights of `--as-role`, kept for every project of the session (roadmap 4.11).
    role_rights: Rights,
    /// What the project server grants on the open project; no limit for one of a file.
    server_rights: Rights,
    /// The open project is this one of the project server and has no file yet.
    shared: Option<String>,
    /// Built-in plugins; the command line adds the external ones (see `main`).
    pub plugins: Plugins,
    /// Tools the MCP server offers: names or prefixes ending in `*`; empty = all
    /// (`OPENECRAFT_MCP_TOOLS`).
    pub mcp_tools: Vec<String>,
    /// `OPENECRAFT_MCP_TOOLS` was set: the offer is a boundary, not only a short list.
    pub mcp_tools_restricted: bool,
    /// Folder the files of the MCP tools must be in; `None` = anywhere (the command
    /// line). See `mcp::root_from_env`.
    pub mcp_root: Option<PathBuf>,
    /// Folder of the project templates of the user (`--templates`,
    /// `OPENECRAFT_TEMPLATES`, otherwise in the data folder of the editor); `None` in
    /// the tests.
    pub templates: Option<PathBuf>,
    /// Where the changes of `edit` come from; the MCP server sets `Mcp`.
    pub origin: openecraft_core::engine::Origin,
    /// The running simulation of the open project (`simulation_step`).
    pub simulation: Option<openecraft_core::simulation::Run>,
    /// The search index of the parts of the project folder as last read, by the manifest
    /// ([`Session::search_local`]); none inside: the folder cannot hold one.
    parts_index: RefCell<Option<(PathBuf, Option<PartsIndex>)>>,
    /// The revision lines of the library items the writes of the project folder make
    /// (`store::history`): one segment per working copy, day and branch.
    pub writer: Writer,
    /// The author of the revision lines and the history lines (`--author`); none: the identity the user set, else the login name.
    pub author: Option<String>,
    /// Writes no project: a dry run of `run_script`; saving is refused, a project folder is not written.
    pub dry_run: bool,
    /// Writes a project folder only on [`Session::write_back`], not after every tool: a project of `run_script`, which
    /// a failing step leaves unwritten like a project file.
    pub hold_writes: bool,
}

impl Session {
    pub fn new(server: Server) -> Session {
        let vault = Vault::new(Box::new(Http));
        let mut plugins = Plugins::new(crate::tools::names());
        plugins.today = Some(crate::tools::today);
        Session::with(server, vault, plugins)
    }

    fn with(server: Server, vault: Vault, plugins: Plugins) -> Session {
        Session {
            project: None,
            path: None,
            archive: None,
            tracked: None,
            working: None,
            copies: CopyNotice::default(),
            saved: None,
            rows_checked: false,
            history: None,
            historied: 0,
            told: Default::default(),
            queries: QueryDb::default(),
            #[cfg(test)]
            analyses: 0,
            older: None,
            raise: Some(Upgrade::Ask),
            changed: Vec::new(),
            warnings: Vec::new(),
            replayed: None,
            server,
            vault,
            project_server: None,
            role_rights: Rights::default(),
            server_rights: Rights::default(),
            shared: None,
            plugins,
            mcp_tools: Vec::new(),
            mcp_tools_restricted: false,
            mcp_root: None,
            templates: None,
            origin: openecraft_core::engine::Origin::Cli,
            simulation: None,
            parts_index: RefCell::new(None),
            writer: Writer::cli(),
            author: None,
            dry_run: false,
            hold_writes: false,
        }
    }

    /// A session of its own for one project of `run_script`: it has the parts server, the vault and the plugins of
    /// this one until [`Session::give_back`] returns them, and the project open here stays as it is.
    pub fn lend(&mut self) -> Session {
        let server = std::mem::replace(&mut self.server, Server::from_settings(&crate::args::Options::default(), |_| None));
        let vault = std::mem::replace(&mut self.vault, Vault::new(Box::new(Http)));
        let mut run = Session::with(server, vault, std::mem::take(&mut self.plugins));
        run.role_rights = self.role_rights.clone();
        run.follow_rights();
        run.templates = self.templates.clone();
        run.mcp_tools = self.mcp_tools.clone();
        run.mcp_tools_restricted = self.mcp_tools_restricted;
        run.mcp_root = self.mcp_root.clone();
        run.origin = self.origin;
        run
    }

    /// Takes back what [`Session::lend`] lent `run`.
    pub fn give_back(&mut self, run: Session) {
        self.server = run.server;
        self.vault = run.vault;
        self.plugins = run.plugins;
        self.follow_rights();
    }

    /// Limits every project of the session to the rights of `role` (`--as-role`): it only takes rights away.
    pub fn set_role(&mut self, role: ProjectRole) {
        self.role_rights = Rights::of_role(role);
        self.follow_rights();
    }

    /// The commands run under what both the role and the project server allow.
    fn follow_rights(&mut self) {
        self.plugins.set_rights(self.role_rights.and(&self.server_rights));
    }

    /// The open project comes from a file or is new: only the role limits it.
    fn own_project(&mut self) {
        self.server_rights = Rights::default();
        self.shared = None;
        self.follow_rights();
    }

    /// Opens the project `name` of the project server with the rights the server grants on it. It has no file, and its
    /// changes are not sent back.
    pub fn open_shared(&mut self, name: &str) -> Result<(), String> {
        let server = self.project_server.as_ref().ok_or_else(|| tr("No project server chosen: name it with --project-server or OPENECRAFT_PROJECT_SERVER").to_string())?;
        let (prj, rights) = server.open(name)?;
        self.replace(prj, None);
        self.saved = self.project.clone();
        self.server_rights = rights;
        self.shared = Some(name.to_string());
        self.follow_rights();
        Ok(())
    }

    pub fn project(&self) -> Result<&Project, String> {
        self.project.as_ref().ok_or_else(no_project)
    }

    /// The analysis of the open project with the reports of the plugins, built on the
    /// query databases of the session like the editor's (no checks: [`Session::checked`]).
    pub fn analysis(&mut self) -> Result<Analysis, String> {
        #[cfg(test)]
        {
            self.analyses += 1;
        }
        let prj = self.project.as_ref().ok_or_else(no_project)?;
        Ok(openecraft_session::session::analyse(prj, &mut self.queries, None, self.plugins.reports_of(prj), |_, _, _| Vec::new(), &|_| {}))
    }

    /// Like [`Session::analysis`], with the issues of the checks of the plugins.
    pub fn checked(&mut self) -> Result<Analysis, String> {
        #[cfg(test)]
        {
            self.analyses += 1;
        }
        let prj = self.project.as_ref().ok_or_else(no_project)?;
        let plugins = &self.plugins;
        Ok(openecraft_session::session::analyse(prj, &mut self.queries, None, plugins.reports_of(prj), |p, a, q| plugins.check_in(q, p, a), &|_| {}))
    }

    /// Whether the project is a project folder (its path is a manifest).
    pub(crate) fn is_folder(&self) -> bool {
        self.path.as_deref().is_some_and(layout::is_manifest)
    }

    /// Changes the project by `f` on a copy as one undo step named `command` ([`crate::tools::edit_copy`]).
    /// Only the tests write this way; the tools go through [`Session::edit_typed`].
    #[cfg(test)]
    pub fn edit<R>(&mut self, command: &str, f: impl FnOnce(&mut Project) -> R) -> Result<R, String> {
        crate::tools::edit_copy(self, command, |p| Ok(f(p)))
    }

    /// Makes the copy of the open project `build` returns one undo step named `command`, made of the typed ops of what it
    /// changed (`engine::diff`) with the fixups of [`Session::commit`]. No change makes no step. When `build` fails or the
    /// step is refused nothing changes and the error is given. `build` only reads the project, so no write bypasses an op.
    pub fn edit_typed<R>(&mut self, command: &str, build: impl FnOnce(&Project) -> Result<(Project, R), String>) -> Result<R, String> {
        let (origin, folder) = (self.origin, self.is_folder());
        let prj = self.project.as_mut().ok_or_else(no_project)?;
        let (mut next, r) = build(prj)?;
        if let Some(h) = &self.history {
            // Further placements follow their function: its new device tag, or its data when it was deleted.
            openecraft_core::placements::changes(&next, h.committed()).apply(&mut next, h.committed());
        }
        fixups(&mut next, folder, self.history.as_ref());
        // The tools of the command line are held to the rights of the commands (roadmap 4.11, `--as-role`).
        if let Some(reason) = self.plugins.rights().refused(prj, &next) {
            return Err(reason);
        }
        if let Some(h) = &mut self.history {
            if let Some(reason) = openecraft_core::model::protection::refused(h.committed(), &next, command).or_else(|| openecraft_core::placements::refused(h.committed(), &next)) {
                return Err(reason);
            }
            let ops: Vec<Op> = engine::diff(h.committed(), &next).into_iter().map(Op::Typed).collect();
            // The ops are all that differs from the committed project.
            let done = ops.is_empty() || with_origin(h, origin, |h| {
                h.set_known(true);
                h.track_ops(&next, ops, command)
            });
            if !done {
                return Err(tr("The change could not be made an undo step and was not made").to_string());
            }
        }
        *prj = next;
        Ok(r)
    }

    /// The steps done in the log of the history (not their undo and redo), oldest first: where each came from and its name.
    #[cfg(test)]
    pub fn steps(&self) -> Vec<(engine::Origin, String)> {
        self.history.iter().flat_map(|h| h.log().entries()).filter(|e| e.kind == engine::Kind::Do).map(|e| (e.txn.origin, e.txn.command.clone())).collect()
    }

    /// Runs a tool of `openecraft_api::output` on a copy of the open project: what it changed is one undo step named
    /// after it ([`Session::edit_typed`]), a failure changes nothing. A tool that only reads makes no step; without a
    /// project the tool gets none.
    pub fn run_output(&mut self, tool: &openecraft_api::output::Tool, args: &Args, files: &mut dyn Files) -> Result<serde_json::Value, String> {
        // A tool that only reads gets the project itself, no copy.
        if openecraft_api::output::effect_of(tool, args.0) == openecraft_api::Effect::Read {
            return openecraft_api::output::run(tool, &self.plugins, self.project.as_mut(), args, files);
        }
        let Some(prj) = &self.project else { return openecraft_api::output::run(tool, &self.plugins, None, args, files) };
        let mut next = prj.clone();
        let value = openecraft_api::output::run(tool, &self.plugins, Some(&mut next), args, files)?;
        // A file the tool wrote stays written: a step that cannot be recorded is a warning then, not a failure.
        let wrote = tool.params.iter().any(|p| p.name == "path");
        match self.edit_typed(tool.name, |_| Ok((next, ()))) {
            Err(e) if wrote => self.warnings.push(e),
            done => done?,
        }
        Ok(value)
    }

    /// Replaces the project. `path` is the file it was read from (counts as saved).
    pub fn replace(&mut self, prj: Project, path: Option<PathBuf>) {
        // Not read from that folder: nothing is known of its files, so a save
        // replaces none that differs from the project.
        let tracked = path.as_deref().filter(|p| folder::is_index(p)).map(folder::Tracked::unknown);
        self.replace_tracked(prj, path, tracked);
        self.own_project();
    }

    /// Like [`Session::replace`], with the files of a split project as they were read.
    fn replace_tracked(&mut self, mut prj: Project, path: Option<PathBuf>, tracked: Option<folder::Tracked>) {
        prj.normalize();
        // Files before the core rows of the cables (plan 2.29, PR 2) get them from their wires, as in the editor's session.
        openecraft_core::line::migrate(&mut prj);
        self.forget_parts_index();
        self.rows_checked = false;
        self.older = None;
        self.replayed = None;
        self.raise = Some(Upgrade::Ask);
        self.working = path.as_deref().and_then(layout::project_key).map(|key| {
            let registered = prj.work_here(&key);
            (key, registered)
        });
        self.copies.check(path.as_deref());
        self.tracked = tracked;
        match &mut self.history {
            Some(h) => {
                h.origin = self.origin;
                h.replace(&prj, "replace_project");
            }
            None => self.history = Some(History::new(&prj)),
        }
        // Opening is no step of the history.
        self.historied = self.last_step();
        if let Some(h) = &mut self.history {
            h.limit_by(openecraft_core::settings::undo_steps);
        }
        // Another project is no change of it: its plugins are told of what changes from here.
        self.told = self.history.as_ref().map(openecraft_api::Told::at).unwrap_or_default();
        // Another project: a writer of its own (the lines of the one before are written as it goes).
        if path != self.path {
            self.writer.replace(self.new_writer());
        } else {
            self.writer.log_restarted();
        }
        self.saved = path.is_some().then(|| prj.clone());
        self.path = path;
        self.archive = None;
        self.project = Some(prj);
        self.simulation = None;
    }

    /// Opens a project file or archive for `--project`: one of an older file format is
    /// read, but not written ([`Upgrade::Convert`]).
    pub fn open(&mut self, path: &str) -> Result<Conversion, String> {
        log::debug!("open {path}");
        self.open_as(path, Upgrade::Convert)
    }

    /// Opens a project file or archive, converted to the current file format in memory:
    /// nothing is written but the open cache of a project folder, in its `.cache/`, which
    /// ignores itself in git. Whether a file of an older format may be written over is `upgrade`.
    /// A project folder replays the lines of its journal that programs ended before their
    /// fold left ([`replay_journal`]): the next write puts them into the files. The lines of
    /// a program that has the folder open now are its own to fold and stay as they are.
    pub fn open_as(&mut self, path: &str, upgrade: Upgrade) -> Result<Conversion, String> {
        self.changed.clear();
        let file = PathBuf::from(path);
        let (conv, is_archive) = if folder::is_index(&file) {
            let (prj, conv, tracked) = folder::open_tracked(&file)?;
            self.replace_tracked(prj, Some(file.clone()), Some(tracked));
            self.own_project();
            (conv, false)
        } else if layout::is_manifest(&file) {
            let Loaded { mut project, conversion: conv, changed } = ProjectFolderStore::open(&file)?.load()?;
            let replayed = replay_journal(&file, &mut project);
            self.replace(project, Some(file.clone()));
            self.changed = changed;
            if let Some((base, replayed)) = replayed {
                // The folder lacks the replayed changes: the next write puts them there.
                if base.is_some() {
                    self.saved = base;
                }
                self.warnings.extend(replayed.notes());
                self.replayed = Some((replayed.segments, replayed.seq));
            }
            (conv, false)
        } else {
            let (prj, conv, is_archive) = read_project(&file)?;
            // Saving writes a project file, not the archive.
            self.replace(prj, (!is_archive).then(|| file.clone()));
            if is_archive {
                // Counts as saved: only changes made after opening are refused.
                self.saved = self.project.clone();
                self.archive = Some(file.clone());
            }
            (conv, is_archive)
        };
        self.raise = Some(upgrade);
        // An archive is never written over.
        if conv.converted() && !is_archive {
            self.older = Some(Older { path: file, conv: conv.clone(), upgrade });
        }
        Ok(conv)
    }

    /// Before `target` is written: when it is the file of an older format the project was
    /// read from, or one the project now raises to the newest format, refuses without consent,
    /// otherwise keeps the original beside it first.
    fn keep_original(&mut self, target: &Path) -> Result<(), String> {
        self.keep_older(target)?;
        let Some(from) = self.raised_from(target) else { return Ok(()) };
        match self.raise {
            None => Ok(()),
            Some(Upgrade::Agreed) => openecraft_core::store::keep_original(target, from).map(|_| ()),
            Some(_) => Err(not_raised(target, from, self.raised_to())),
        }
    }

    /// The format of the file of the project at `target` when writing it raises that to the newest one.
    fn raised_from(&self, target: &Path) -> Option<openecraft_core::model::FileFormat> {
        self.path.as_deref().filter(|p| same_file(p, target))?;
        openecraft_core::store::raised_from(&openecraft_core::fsys::Native, target, self.project.as_ref()?)
    }

    /// The format a save raises the file of the project to.
    fn raised_to(&self) -> openecraft_core::model::FileFormat {
        self.project.as_ref().map_or(openecraft_core::model::NEWEST_FORMAT, |p| p.file_format())
    }

    /// [`Session::keep_original`] for a file opening converted from an older format.
    fn keep_older(&mut self, target: &Path) -> Result<(), String> {
        let Some(o) = self.older.as_ref().filter(|o| same_file(&o.path, target)) else { return Ok(()) };
        if o.upgrade != Upgrade::Agreed {
            return Err(self.not_written().unwrap_or_default());
        }
        backup_original(&o.path, &o.conv)?;
        self.older = None;
        Ok(())
    }

    /// Why the file of an older format the project was read from is not written, and what
    /// agrees to it; none when it may be written.
    pub fn not_written(&self) -> Option<String> {
        let Some(o) = self.older.as_ref() else {
            let path = self.path.as_deref().filter(|_| !matches!(self.raise, None | Some(Upgrade::Agreed)))?;
            return self.raised_from(path).map(|from| not_raised(path, from, self.raised_to()));
        };
        let name = o.path.display();
        match o.upgrade {
            Upgrade::Ask => Some(tr_fmt!("{} is in the older file format {} and is not written: open it or save it with upgrade to write it in format {} (the original is kept beside it)", name, o.conv.from, FORMAT)),
            Upgrade::Convert => Some(tr_fmt!("{} is in the older file format {} and is not written: convert it with convert_project to format {} first (the original is kept beside it)", name, o.conv.from, FORMAT)),
            Upgrade::Agreed => None,
        }
    }

    /// The changes of a project folder that [`Session::commit`] could not write for want of
    /// consent: the answer of the tool says so, they are not dropped in silence.
    pub fn unwritten(&self) -> Option<String> {
        let folder = self.path.as_deref().is_some_and(layout::is_manifest);
        if folder && self.unsaved() { self.not_written() } else { None }
    }

    /// Agrees that the file of an older format the project was read from is written over
    /// (`save_project` with `upgrade`): the changes made since opening it stay.
    pub fn agree_upgrade(&mut self) {
        if self.raise.is_some() {
            self.raise = Some(Upgrade::Agreed);
        }
        if let Some(o) = &mut self.older {
            o.upgrade = Upgrade::Agreed;
        }
    }

    /// `path` was converted on disk (`convert_project`): the project read from it no longer
    /// writes over a file of an older format.
    pub fn converted_on_disk(&mut self, path: &Path) {
        if self.older.as_ref().is_some_and(|o| same_file(&o.path, path)) {
            self.older = None;
        }
    }

    /// Saves to `path`, or to the file of the project. Returns the file.
    pub fn save(&mut self, path: Option<&str>) -> Result<PathBuf, String> {
        if self.dry_run {
            return Err(tr("A dry run writes no project").into());
        }
        self.forget_parts_index();
        // Devices placed in any way get their hidden id in the file: on a copy, which becomes the project once it is
        // written. A project whose devices all have their ids is written as it is.
        let synced = match self.project()?.complete() {
            std::borrow::Cow::Owned(prj) => Some(prj),
            std::borrow::Cow::Borrowed(_) => None,
        };
        let no_file = || match &self.archive {
            Some(a) => tr_fmt!("{} is an archive: pass a path to save the project as a project file", a.display()),
            None => tr("The project has no file yet: pass a path").to_string(),
        };
        let path = path.map(PathBuf::from).or_else(|| self.path.clone()).ok_or_else(no_file)?;
        self.keep_original(&path)?;
        // Another file than the one it was read from: the project is this session's there.
        let new = !self.path.as_deref().is_some_and(|p| same_file(p, &path));
        // Saved as another file: a project of its own, with an ID of its own (that of a
        // project folder saved over), as a copy of a shared project; a project without an ID gets one with its first file.
        let before = self.project()?.info.id.clone();
        let renew = if self.path.is_some() { new } else { before.is_empty() || self.shared.is_some() };
        if renew {
            self.take_project_id(layout::id_at(&path));
        }
        let id = self.project()?.info.id.clone();
        let synced = synced.map(|mut prj| {
            prj.info.id = id;
            prj
        });
        let saved = self.write_to(path, synced).inspect_err(|_| self.take_project_id(before.clone()))?;
        if new {
            self.raise = None;
        }
        Ok(saved)
    }

    /// Writes the project to `path` ([`Session::save`]): as `synced`, if its devices got their ids.
    fn write_to(&mut self, path: PathBuf, synced: Option<Project>) -> Result<PathBuf, String> {
        let prj = synced.as_ref().or(self.project.as_ref()).ok_or_else(no_project)?;
        // The record of the counter before the files that hold the new ids: without it they are not written.
        self.keep_counter_of(prj)?;
        if layout::is_manifest(&path) {
            // A new manifest makes a folder of its own: `create` refuses one with other files in it.
            let (path, saved) = if path.is_file() {
                self.writer.set_origin(self.origin);
                self.writer.command = "save_project".into();
                let saved = ProjectFolderStore::save_to(&path, prj, Some(&mut self.writer))?;
                (path, saved)
            } else {
                let path = layout::place(&path);
                ProjectFolderStore::create(&path, prj)?;
                (path, Saved::default())
            };
            let same = self.path.as_deref() == Some(path.as_path());
            if saved.foreign > 0 {
                // Another program changed files of the folder meanwhile: they were
                // kept, the project is read again with them and they are listed.
                let Loaded { project, changed, .. } = ProjectFolderStore::open(&path)?.load()?;
                // The run's changes are in the files all the same: into the history before the log starts anew.
                if let Some(dir) = path.parent().filter(|_| same) {
                    if let Some((segments, seq)) = self.replayed.take() {
                        drop_replayed(dir, &segments, seq);
                    }
                    self.keep_history(dir);
                }
                self.replace_tracked(project, Some(path.clone()), None);
                self.changed = changed;
            } else {
                // The folder the journal was replayed from holds the replayed changes now.
                if let Some((segments, seq)) = self.replayed.take().filter(|_| same) {
                    if let Some(dir) = path.parent() {
                        drop_replayed(dir, &segments, seq);
                    }
                }
                self.written(synced);
                // The steps since the last write are in the folder now; another folder starts without them.
                match path.parent().filter(|_| same) {
                    Some(dir) => self.keep_history(dir),
                    None => self.historied = self.last_step(),
                }
                self.take_drawings(Some(&path));
                self.changed.clear();
                self.path = Some(path.clone());
                self.work_on_copy();
            }
            return Ok(path);
        }
        if !folder::is_index(&path) {
            // A file another program rewrote in a newer format is kept (D-R5).
            if let Ok(bytes) = std::fs::read(&path) {
                archive::refuse_newer_file(&bytes)?;
            }
            std::fs::write(&path, prj.checked_json()?).map_err(|e| tr_fmt!("Cannot write {}: {}", path.display(), openecraft_i18n::io_error(&e)))?;
            self.written(synced);
            self.take_drawings(None);
            self.path = Some(path.clone());
            // A project file: no folder that could be a copy.
            self.copies.check(Some(&path));
            return Ok(path);
        }
        let saved = folder::save_tracked(&path, prj, &mut self.tracked)?;
        // Another program changed files of the folder meanwhile (git): they were
        // kept and are taken over into the project and its undo steps, which
        // must not take back the changes of others. Read before the ids are a step: a failure records none.
        let foreign = if saved.foreign > 0 {
            let names = self.tracked.as_ref().map(|t| t.foreign().clone()).unwrap_or_default();
            let (disk, _, tracked) = folder::open_tracked(&path)?;
            Some((names, disk, tracked))
        } else {
            None
        };
        self.written(synced);
        self.take_drawings(None);
        if let Some((names, disk, tracked)) = foreign {
            if let (Some(history), Some(prj)) = (&mut self.history, &mut self.project) {
                history.rebase(prj, |p| openecraft_core::storage::take_over(p, &disk, &names));
            }
            self.tracked = Some(tracked);
            self.saved = self.project.clone();
        }
        self.path = Some(path.clone());
        self.work_on_copy();
        Ok(path)
    }

    /// A project folder takes every change at once: the changes of `project` since
    /// the last write go into the folder. A failed write leaves the project unsaved,
    /// so that `write_back` tries again with a full save and reports the error.
    fn write_folder(&mut self) {
        if self.dry_run || self.hold_writes {
            return;
        }
        let (Some(path), Some(prj), Some(saved)) = (self.path.as_ref().filter(|p| layout::is_manifest(p) && p.is_file()), &self.project, &self.saved) else { return };
        if prj == saved {
            return;
        }
        // Without consent the folder of an older format stays as it is: `write_back` names what to do.
        let path = path.clone();
        if self.keep_original(&path).is_err() {
            return;
        }
        let (Some(prj), Some(saved)) = (&self.project, &self.saved) else { return };
        // The files as read may name other rows than the project has (an older format, rows that loading joined): the first write puts them right.
        let checked = self.rows_checked;
        // The record of the counter before the files that hold the new ids: without it the
        // project stays unsaved and `write_back` reports the error.
        if let Some((key, _)) = &self.working {
            if working_copy::keep_here(prj, key).is_err() {
                return;
            }
        }
        // The client number registered on reading is not in the folder yet.
        let mut base = saved.clone();
        if let Some((_, true)) = self.working {
            base.clients.0.retain(|c| c.number != prj.client);
        }
        // The line names the last step that changed library items.
        if let Some(history) = &self.history {
            self.writer.follow(history.log(), self.origin);
        }
        self.writer.client = prj.client;
        let writer = &mut self.writer;
        let done = ProjectFolderStore::open(&path).and_then(|mut store| {
            let stale = !checked && store.pages_stale(&base)?;
            let changes = store.changes(Some(&base), prj, stale)?;
            let saved = store.commit_with(&changes, Some(writer))?;
            // Files another program changed: an error, as a commit of the trait gives it.
            if saved.foreign > 0 { Err(String::new()) } else { Ok(saved) }
        });
        // An error also covers files another program changed (kept as they are): a full save by `write_back` reads them in.
        if done.is_ok() {
            self.saved = self.project.clone();
            self.rows_checked = true;
            if let (Some((segments, seq)), Some(dir)) = (self.replayed.take(), path.parent()) {
                drop_replayed(dir, &segments, seq);
            }
            // After the replayed lines: the run's lines are numbered after them.
            if let Some(dir) = path.parent() {
                self.keep_history(dir);
            }
            if let Some((_, registered)) = &mut self.working {
                *registered = false;
            }
        }
    }

    /// The number of the last step of the log of the undo history; 0 without one.
    fn last_step(&self) -> u64 {
        self.history.as_ref().and_then(|h| h.log().entries().last().map(|e| e.seq)).unwrap_or(0)
    }

    /// Keeps the steps written to the project folder of `dir` since the last write (undo and
    /// redo as such) in its history, in the segment of the runs of the command line of today
    /// and the branch of git ([`folder_history::record_run`]), naming the author of the
    /// revision lines. An error is a warning: the
    /// changes are in the files, and the steps are tried again with the next write.
    fn keep_history(&mut self, dir: &Path) {
        let (Some(h), Some(prj)) = (&self.history, &self.project) else { return };
        let entries = h.log().entries();
        let last = entries.last().map_or(0, |e| e.seq);
        // The log starts anew with a replacement.
        if last < self.historied {
            self.historied = 0;
        }
        let txns: Vec<engine::Txn> = entries
            .iter()
            .filter(|e| e.seq > self.historied)
            .map(|e| match e.kind {
                engine::Kind::Do => e.txn.clone(),
                engine::Kind::Undo => engine::Txn { command: "undo".into(), ..e.txn.clone() },
                engine::Kind::Redo => engine::Txn { command: "redo".into(), ..e.txn.clone() },
            })
            .collect();
        let fs = openecraft_core::fsys::Native;
        let session = folder_history::run_session(folder_history::git_branch(&fs, dir).as_deref());
        match folder_history::record_run(&fs, dir, prj.client, &session, &self.writer.author, &txns, openecraft_core::uuid::now_ms()) {
            Ok(_) => self.historied = last,
            Err(e) => self.warnings.push(tr_fmt!("The history of the project folder cannot be written: {}", openecraft_i18n::io_error(&e))),
        }
    }

    /// The project was saved to a project folder or split project: from now on it is a
    /// working copy of it and creates its objects as this computer's client number. Its
    /// registration is written with the next change.
    fn work_on_copy(&mut self) {
        self.working = None;
        self.copies.check(self.path.as_deref());
        let Some(key) = self.path.as_deref().and_then(layout::project_key) else { return };
        let Some(prj) = self.project.as_mut() else { return };
        let registered = prj.work_here(&key);
        // The registration is no step: the committed project and the undo steps take it too, as the editor does.
        if let Some(h) = &mut self.history {
            let committed = h.committed();
            if (committed.client, &committed.clients) != (prj.client, &prj.clients) {
                let copy = prj.working_copy();
                h.rebase(prj, |p| {
                    let mut p = p.clone();
                    p.go_on_as(&copy);
                    p
                });
            }
        }
        if let (true, Some(saved)) = (registered, self.saved.as_mut()) {
            // Nor is it a change of its own: the next write takes it along.
            saved.clients = prj.clients.clone();
            saved.client = prj.client;
            saved.next_id = prj.next_id;
            saved.id_floor = prj.id_floor.clone();
        }
        self.working = Some((key, registered));
    }

    /// Gives the open project folder a new project ID; it then creates its objects under
    /// a client number registered with the new ID. The counter of the old ID is kept
    /// first: the folder it was copied from goes on with it. Returns the new ID.
    pub fn new_project_id(&mut self) -> Result<String, String> {
        if let Some(path) = self.path.clone() {
            self.keep_older(&path)?;
        }
        let id = copies::renew(self.path.as_deref(), || self.keep_counter())?;
        self.take_project_id(id.clone());
        self.work_on_copy();
        Ok(id)
    }

    /// The project takes the project ID `id`, the base of the GUIDs of its objects in
    /// exchange files: no step of its own, nor a change to save.
    fn take_project_id(&mut self, id: String) {
        let Some(prj) = self.project.as_mut() else { return };
        if prj.info.id == id {
            return;
        }
        prj.info.id.clone_from(&id);
        if let Some(h) = &mut self.history {
            h.rebase(prj, |p| {
                let mut p = p.clone();
                p.info.id.clone_from(&id);
                p
            });
        }
        if let Some(saved) = self.saved.as_mut() {
            saved.info.id = id;
        }
    }

    /// The copy keeps the project ID of its original: it is no longer told as a copy.
    /// Returns whether the folder was told as a copy and is kept.
    pub fn keep_project_id(&mut self) -> Result<bool, String> {
        copies::project_folder(self.path.as_deref())?;
        Ok(self.copies.keep())
    }

    /// The manifest of the folder this project folder looks like a copy of (canonical).
    pub fn copy_of(&self) -> Option<&str> {
        self.copies.of()
    }

    /// Keeps the counter of a working copy in the computer's record.
    fn keep_counter(&self) -> Result<(), String> {
        self.project.as_ref().map_or(Ok(()), |prj| self.keep_counter_of(prj))
    }

    /// Keeps the counter of `prj`, the open project as it is to be written, in the computer's record.
    fn keep_counter_of(&self, prj: &Project) -> Result<(), String> {
        match &self.working {
            Some((key, _)) => working_copy::keep_here(prj, key),
            None => Ok(()),
        }
    }

    /// The project was written: as `synced`, the open project with the ids its devices got for the file, or as it is
    /// (`None`). The ids are a step of their own, which undo takes back alone; a step that cannot be recorded leaves
    /// the save standing, with a warning. Keeps what was written as saved.
    fn written(&mut self, synced: Option<Project>) {
        let Some(prj) = synced else {
            self.saved = self.project.clone();
            return;
        };
        self.saved = Some(prj.clone());
        if let Err(e) = self.edit_typed("sync_device_ids", |_| Ok((prj, ()))) {
            self.warnings.push(e);
        }
    }

    /// The drawings of the pages after the project was saved to `folder` (plan 3.27, PR 9):
    /// those on disk of another folder are read from its files from now on; saved to a file
    /// that holds them all (none), they are loaded, so that the folder they came from may go.
    /// The folder it was saved to before (`self.path`) counts too: its drawings may be held by
    /// undo steps alone.
    fn take_drawings(&mut self, folder: Option<&Path>) {
        let Some(prj) = &self.project else { return };
        let from = self.path.as_deref().filter(|p| layout::is_manifest(p) && Some(*p) != folder).and_then(|p| ProjectFolderStore::open(p).ok()).map(|store| store.graphics());
        let failed = match folder.and_then(|f| ProjectFolderStore::open(f).ok()) {
            Some(store) => store.graphics().adopt(prj, from.as_ref()).failed,
            None => layout::hold_drawings(prj, from.as_ref()).failed,
        };
        // Drawings of undo steps the folder saved to before could not give: it is still needed.
        if failed > 0 {
            self.warnings.push(tr_fmt!("{} drawings kept for undo could not be read from the folder the project was saved to before: keep that folder", failed));
        }
    }

    /// A writer of the revision lines naming the author of `--author`, if given.
    pub fn new_writer(&self) -> Writer {
        let mut writer = Writer::cli();
        writer.author = self.author_name();
        writer
    }

    /// The author the revision lines name: `--author`, else the identity the user set
    /// (`settings::IDENTITY`), else the login name.
    fn author_name(&self) -> String {
        self.author.as_deref().map(str::trim).filter(|a| !a.is_empty()).map_or_else(openecraft_session::session::default_author, str::to_string)
    }

    /// Sets the author of the revision lines (`--author`), for the open project's writer too.
    pub fn set_author(&mut self, author: Option<String>) {
        self.author = author;
        self.follow_author();
    }

    /// The next revision lines name the author the settings of this computer give now, unless
    /// `--author` names one: after a write of a settings file.
    pub fn follow_author(&mut self) {
        self.writer.author = self.author_name();
    }

    /// The history of the library items of the open project folder, read now; none for a
    /// project that is not in a folder.
    pub fn library_history(&self) -> Option<openecraft_core::store::history::LibraryHistory> {
        let mut history = openecraft_core::store::history::library(&openecraft_core::fsys::Native, &self.folder()?);
        history.unsaved = self.unsaved() || self.writer.pending() > 0;
        Some(history)
    }

    /// The project folder of the open project; none for a project that is not in one.
    pub fn folder(&self) -> Option<PathBuf> {
        let manifest = self.path.as_deref().filter(|p| layout::is_manifest(p) && p.is_file())?;
        manifest.parent().map(Path::to_path_buf)
    }

    /// What the check of the history of the open project folder finds: the library items
    /// (`LibraryHistory::check`) and the segments of its history that fail their hash chain (`journal_history::check`).
    pub fn history_check(&self) -> Vec<String> {
        let (Some(history), Some(prj), Some(dir)) = (self.library_history(), self.project.as_ref(), self.folder()) else { return Vec::new() };
        let mut notes = openecraft_core::storage::library::items(prj).map(|items| history.check(&items.items)).unwrap_or_default();
        let broken = openecraft_core::store::journal_history::check(&openecraft_core::fsys::Native, &dir);
        notes.extend(broken.iter().map(|b| tr_fmt!("The history segment {} fails its hash chain or cannot be read; project_history lists the details", b.segment())));
        notes
    }

    /// Adds a warning to the answer of the tool that runs.
    pub fn warn(&mut self, warning: String) {
        self.warnings.push(warning);
    }

    /// The warnings of the last tool for its answer: a change of the project that could not be recorded after a file was
    /// written, pages of report blocks that could not follow a command, or what the writer of the revision lines has to
    /// tell (a lock taken over, lines given up).
    pub fn take_warnings(&mut self) -> Vec<String> {
        let mut warnings = std::mem::take(&mut self.warnings);
        warnings.extend(self.writer.take_notes().iter().map(|n| n.message()));
        warnings
    }

    /// [`PartQuery::search`] of the parts of the open project and the built-in catalog, with
    /// the same result: through the search index of a project folder (roadmap 3.10), read once
    /// after an open or save; only the parts in memory that are as their files were indexed are
    /// narrowed by it (a part edited since, or whose file another program changed, is searched).
    pub fn search_local(&self, query: &PartQuery) -> SearchResult {
        let prj = self.project.as_ref();
        let local = openecraft_core::parts::local_parts(prj);
        // A query without words keeps every part: nothing to narrow.
        let words = query.q.as_deref().is_some_and(|q| !q.trim().is_empty());
        let folder = self.path.as_deref().filter(|path| words && layout::is_manifest(path));
        let mut cached = self.parts_index.borrow_mut();
        if let (Some(_), Some(path)) = (prj, folder) {
            if cached.as_ref().is_none_or(|(at, _)| at != path) {
                *cached = Some((path.to_path_buf(), ProjectFolderStore::open(path).ok().and_then(|store| store.parts_index()).map(|(index, _)| index)));
            }
        }
        match (prj, cached.as_ref().and_then(|(_, index)| index.as_ref()).filter(|_| folder.is_some())) {
            (Some(prj), Some(index)) => index.narrowing(&prj.parts).search(query, &prj.parts, &local[prj.parts.len()..], 0),
            _ => query.search(&local.into_iter().cloned().collect::<Vec<_>>(), 0),
        }
    }

    /// The files of the project changed: the search index is read again.
    fn forget_parts_index(&self) {
        self.parts_index.borrow_mut().take();
    }

    /// The project has changes that are not in its file.
    pub fn unsaved(&self) -> bool {
        self.project.is_some() && self.saved != self.project
    }

    /// The command line has no session: changes are written back to the project file
    /// at once. An archive is not rewritten, the changes are refused instead.
    pub fn write_back(&mut self) -> Result<(), String> {
        if !self.unsaved() || self.dry_run {
            return Ok(());
        }
        match (&self.path, &self.archive) {
            (Some(_), _) => self.save(None).map(|_| ()),
            (None, Some(a)) => Err(tr_fmt!("{} is an archive and stays unchanged: save the project as a project file (save_project --path <file>.oec) or convert the archive (convert_project)", a.display())),
            (None, None) => match &self.shared {
                Some(name) => Err(openecraft_api::coded(openecraft_api::ErrorKind::Refused, tr_fmt!("{} is a shared project: the command line does not send changes to the project server, nothing was changed. Change it in the editor", name))),
                None => Ok(()),
            },
        }
    }

    /// Runs a command of a plugin on the open project as one transaction of the history
    /// (see [`Plugins::run_txn`]): the change is one undo step, a failure changes nothing.
    /// A command that needs no project runs on an empty one while none is open. Report blocks that follow the project get
    /// pages for the rows the command added or removed, in its undo step.
    pub fn run_command(&mut self, command: &openecraft_api::Command, args: &serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Value, String> {
        let sync_ids = self.is_folder();
        let (Some(prj), Some(h)) = (&mut self.project, &mut self.history) else {
            if command.needs_project {
                return Err(no_project());
            }
            return (command.run)(&mut Project::default(), &openecraft_api::params::Args(args));
        };
        let before = h.state();
        let (value, _) = self.plugins.run_txn(command, h, prj, self.origin, sync_ids, args)?;
        let after = self.history.as_ref().map(History::state);
        // A follow that cannot be a step leaves the command's step as it is; the answer warns.
        if let Err(e) = self.follow_report_blocks() {
            self.warnings.push(e);
        }
        // The pages that follow join the step of the command; after a command that changed nothing they stay a step of their own.
        if let Some(h) = self.history.as_mut().filter(|h| after != Some(before) && Some(h.state()) != after) {
            h.join_last();
        }
        Ok(value)
    }

    /// Runs the commands of `batch` as one transaction of the history (see [`Plugins::run_batch`]): one undo step, a
    /// failure of any of them changes nothing and names it. Report blocks that follow the project get their pages once,
    /// after the last command, in the same undo step.
    pub fn run_batch(&mut self, batch: &openecraft_api::Batch) -> Result<Vec<serde_json::Value>, String> {
        let sync_ids = self.is_folder();
        let (Some(prj), Some(h)) = (&mut self.project, &mut self.history) else { return Err(no_project()) };
        let before = h.state();
        let (values, _) = self.plugins.run_batch(batch, h, prj, self.origin, sync_ids, false)?;
        let after = self.history.as_ref().map(History::state);
        if let Err(e) = self.follow_report_blocks() {
            self.warnings.push(e);
        }
        if let Some(h) = self.history.as_mut().filter(|h| after != Some(before) && Some(h.state()) != after) {
            h.join_last();
        }
        Ok(values)
    }

    /// Runs a sandboxed JavaScript program (`run_code`) inside one [`openecraft_api::DynamicBatch`]
    /// with per-command allowlist (`OPENECRAFT_MCP_TOOLS`) and path confinement (`OPENECRAFT_MCP_ROOT`).
    pub fn run_code(&mut self, code: &str, dry_run: bool) -> Result<serde_json::Value, String> {
        let dry_run = dry_run || self.dry_run;
        let sync_ids = self.is_folder();
        let offer = crate::mcp::offer_of(self);
        let root = self.mcp_root.clone();
        let tools = openecraft_assistant::host::project_tools(&self.plugins);
        let (Some(prj), Some(h)) = (&mut self.project, &mut self.history) else { return Err(no_project()) };
        let before = h.state();
        let mut batch = openecraft_api::DynamicBatch::begin(h, prj, self.origin, sync_ids, false);
        let mut confine = |prj: &openecraft_core::model::Project, name: &str, args: &mut serde_json::Map<String, serde_json::Value>| -> Result<(), String> {
            if let Some(r) = &root {
                crate::mcp::confine_call(r, Some(prj), name, args)?;
            }
            Ok(())
        };
        let ran = openecraft_assistant::codemode::run_in_batch(
            code,
            dry_run,
            &self.plugins,
            &tools,
            &offer,
            &mut batch,
            false,
            &mut confine,
            &|| false,
        );
        let value = match ran {
            Ok((value, true)) => {
                batch.commit(openecraft_api::output::RUN_CODE.name);
                value
            }
            Ok((value, false)) => {
                batch.rollback();
                return Ok(value);
            }
            Err(e) => {
                batch.rollback();
                return Err(e);
            }
        };
        let after = self.history.as_ref().map(History::state);
        if let Err(e) = self.follow_report_blocks() {
            self.warnings.push(e);
        }
        if let Some(h) = self.history.as_mut().filter(|h| after != Some(before) && Some(h.state()) != after) {
            h.join_last();
        }
        Ok(value)
    }

    /// Report blocks that follow the project get pages for the rows added or removed: a step of their own, which
    /// [`Session::run_command`] joins to the command's.
    fn follow_report_blocks(&mut self) -> Result<(), String> {
        if !self.project()?.report_blocks.iter().any(|b| b.auto) {
            return Ok(());
        }
        let an = self.analysis()?;
        // Read first: the project is copied and compared only when a block gets pages, not after every command.
        if !openecraft_core::report_blocks::outdated(self.project()?, &an) {
            return Ok(());
        }
        self.edit_typed("follow_report_blocks", |prj| {
            engine::stats::cloned_project();
            let mut next = prj.clone();
            openecraft_core::report_blocks::follow(&mut next, &an);
            Ok((next, ()))
        })
    }

    /// The state of the history (none without a project): [`Session::take_back`] returns to it.
    pub fn state(&self) -> Option<u64> {
        self.history.as_ref().map(History::state)
    }

    /// Puts back the project as it was before a failed tool, at the state `state` with the project `before`: the steps
    /// it made are undone. A tool that replaced the whole project (opened one) left no step to undo back to that state:
    /// the one before is put back the same way, as a replacement. A tool that made no step touches nothing (the
    /// projects are not compared: one holding a value that is no number never equals itself).
    pub fn take_back(&mut self, state: Option<u64>, before: Project) {
        while self.state() != state && self.can_undo() && self.undo().is_ok_and(|done| done) {}
        if self.project.is_some() && self.state() != state && !self.can_undo() {
            if let Some(h) = &mut self.history {
                h.replace(&before, "take_back");
                // The project is as the plugins know it.
                self.told = openecraft_api::Told::at(h);
            }
            self.project = Some(before);
        }
    }

    /// After a tool: a project folder takes its changes at once. Every change of the tool is a step of its own
    /// ([`Session::edit_typed`], [`Session::run_command`]), so there is nothing left to record.
    pub fn commit(&mut self) {
        self.write_folder();
        if let (Some(h), Some(prj)) = (&self.history, &self.project) {
            let errors = self.plugins.project_changed(prj, h, self.told);
            self.told = openecraft_api::Told::at(h);
            self.warnings.extend(errors);
        }
    }

    /// Keeps as many undo steps as the setting asks for now (`settings::UNDO_STEPS`):
    /// after a write of a settings file. A new step reads it by itself
    /// (`History::limit_by`); undo and redo never drop a step.
    pub fn follow_undo_steps(&mut self) {
        if let Some(h) = &mut self.history {
            h.follow_limit();
        }
    }

    pub fn can_undo(&self) -> bool {
        self.history.as_ref().is_some_and(|h| h.can_undo())
    }

    pub fn can_redo(&self) -> bool {
        self.history.as_ref().is_some_and(|h| h.can_redo())
    }

    /// Undoes the last change; false if there is none.
    pub fn undo(&mut self) -> Result<bool, String> {
        let (Some(h), Some(prj)) = (&mut self.history, &mut self.project) else { return Err(no_project()) };
        let can = h.can_undo();
        let refused = h.undo(prj);
        self.write_folder();
        refused.map_or(Ok(can), Err)
    }

    pub fn redo(&mut self) -> Result<bool, String> {
        let (Some(h), Some(prj)) = (&mut self.history, &mut self.project) else { return Err(no_project()) };
        let can = h.can_redo();
        let refused = h.redo(prj);
        self.write_folder();
        refused.map_or(Ok(can), Err)
    }
}

/// Reads a project file, the index of a split project or an archive (`true`), only to read
/// it: a project folder gets no open cache and is not remembered for a save.
pub fn read_project(path: &Path) -> Result<(Project, Conversion, bool), String> {
    openecraft_core::projects::peek_path(path)
}

/// [`read_project`] of a project written over next (`vault_open`, `convert_project` in place):
/// the files of a project folder are remembered for the save that follows, its open cache is
/// not written ([`openecraft_core::projects::read_path`]).
pub fn read_project_to_write(path: &Path) -> Result<(Project, Conversion, bool), String> {
    openecraft_core::projects::read_path(path)
}

/// The fixups after every change of a tool: devices placed in any way get their hidden id now (project folders), so it
/// stays the same in every write; library items added, removed or renamed get and keep their ids, as in the editor.
fn fixups(prj: &mut Project, folder: bool, history: Option<&History>) {
    if folder {
        prj.sync_device_ids();
    }
    if let Some(h) = history {
        prj.follow_library_ids(h.committed());
        openecraft_core::conndef::follow(prj, h.committed(), None);
        openecraft_core::line::follow(prj, h.committed(), None);
        openecraft_core::checks::follow(prj, h.committed(), None);
        openecraft_core::model::jumper_links::follow(prj, h.committed(), None);
    }
}

/// Runs `f` with the steps it makes coming from `origin`.
fn with_origin<T>(h: &mut History, origin: engine::Origin, f: impl FnOnce(&mut History) -> T) -> T {
    let own = std::mem::replace(&mut h.origin, origin);
    let r = f(h);
    h.origin = own;
    r
}

/// Why the project at `path`, of the format `from`, is not written in the format `to`.
fn not_raised(path: &Path, from: openecraft_core::model::FileFormat, to: openecraft_core::model::FileFormat) -> String {
    tr_fmt!("{} is in file format {} and is not written: the project now needs file format {}, which earlier versions of OpenECraft cannot open; pass upgrade to write it (the original is kept beside it)", path.display(), from, to)
}

fn no_project() -> String {
    tr("No project is open: use open_project or new_project first").to_string()
}

/// Keeps the original of a project of an older format before it is written over
/// ([`openecraft_core::store::backup_original`]).
pub fn backup_original(path: &Path, conv: &Conversion) -> Result<(), String> {
    openecraft_core::store::backup_original(path, conv, None).map(|_| ())
}

/// Replays the lines of the journal of the project folder of `manifest` that its files lack
/// over `prj`, the project of the files (`openecraft_core::store::replay`): the project of
/// the files (normalised) when the replay changed `prj`, and what it did; none when there is
/// nothing to replay. A run of the command line keeps no journal: the next write of the
/// project puts the replayed changes into the files ([`drop_replayed`]).
fn replay_journal(manifest: &Path, prj: &mut Project) -> Option<(Option<Project>, replay::Replayed)> {
    let dir = manifest.parent()?;
    let pending = replay::pending(&openecraft_core::fsys::Native, dir).ok().filter(|p| !p.is_empty() || p.has_live())?;
    let foreign = ProjectFolderStore::open(manifest).ok().and_then(|store| store.changed_since_fold()).is_none_or(|changed| !changed.is_empty());
    prj.normalize();
    let base = prj.clone();
    let replayed = pending.replay(prj, foreign);
    Some((replayed.report.changed().then_some(base), replayed))
}

/// The folder `dir` holds the replayed changes up to `seq`: the number is recorded as folded
/// and the replayed segments go. Best effort: the lines left are applied already at the next replay.
fn drop_replayed(dir: &Path, segments: &[String], seq: u64) {
    let fs = openecraft_core::fsys::Native;
    let Ok(folded) = journal::folded_seq(&fs, dir) else { return };
    // An editor that opened the folder since: its lines are not in the files.
    let seq = journal::live_floor(&fs, dir, None).map_or(seq, |first| seq.min(first - 1));
    if journal::write_seq(&fs, dir, folded.max(seq)).is_ok() {
        replay::drop_replayed(&fs, dir, segments, folded.max(seq));
    }
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

#[cfg(test)]
mod tests;
