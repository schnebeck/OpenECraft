use super::{App, Deferred};
use crate::assistant::{refuse, External, DEFAULT_PORT};
use egui::RichText;
use openecraft_assistant::agent::{self, Allow, Mode};
use openecraft_assistant::chat::{Block, Role};
use openecraft_assistant::host::{approval_names, editor_effect, editor_offer, EditorHost, Host, Workspace};
use openecraft_assistant::provider::Kind;
use openecraft_assistant::{context, mcp, program};
use openecraft_api::{Command, Effect, Plugins};
use openecraft_i18n::{tr, tr_fmt};
use openecraft_shell::dock::{Pane, ToolPane};
use openecraft_core::model::Project;
use openecraft_ui::icons::{self, Icon};
use crate::session::Session;
use serde_json::{json, Map, Value};
pub(crate) use openecraft_panes::app::assistant_ui::*;

/// The open project for the tools of the assistant and of agents: a tool that reads writes
/// nothing, one that changes the project is one undo step named after it and made by an agent
/// (`Origin::Mcp`), one that fails changes nothing. The flag: the user is in the middle of an edit
/// (a drag, a field typed in), which `undo` and `redo` of an agent must not throw away.
pub(super) struct Tools<'a>(pub &'a mut Session, pub bool);

impl Workspace for Tools<'_> {
    fn project(&self) -> &Project {
        &self.0.prj
    }

    fn read(&mut self, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        f(&mut Project::clone(&self.0.prj))
    }

    fn run_command(&mut self, plugins: &Plugins, command: &Command, args: &Map<String, Value>) -> Result<Value, String> {
        self.0.run_command(plugins, command, openecraft_core::engine::Origin::Mcp, args)
    }

    fn run_batch(&mut self, plugins: &Plugins, batch: &openecraft_api::Batch) -> Result<Vec<Value>, String> {
        self.0.run_batch(plugins, batch, openecraft_core::engine::Origin::Mcp)
    }

    fn run_code(&mut self, plugins: &Plugins, code: &str, dry_run: bool, offer: &openecraft_assistant::host::Offer, read_only: bool) -> Result<Value, String> {
        let tools = openecraft_assistant::host::project_tools(plugins);
        let mut no_files = |_: &Project, name: &str, args: &mut Map<String, Value>| -> Result<(), String> {
            if openecraft_assistant::host::names_file(name, args) {
                return Err(openecraft_api::coded(
                    openecraft_api::ErrorKind::Refused,
                    format!("{name} reads and writes no files here"),
                ));
            }
            Ok(())
        };
        self.0.with_dynamic_batch(openecraft_core::engine::Origin::Mcp, openecraft_api::output::RUN_CODE.name, |batch| {
            openecraft_assistant::codemode::run_in_batch(code, dry_run, plugins, &tools, offer, batch, read_only, &mut no_files, &|| false)
        })
    }

    fn change(&mut self, name: &str, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        let mut value = Value::Null;
        super::edit_copy_as(self.0, openecraft_core::engine::Origin::Mcp, name, |prj| {
            value = f(prj)?;
            Ok(())
        })?;
        Ok(value)
    }

    fn folder(&self) -> Option<(openecraft_core::fsys::Fs, std::path::PathBuf)> {
        let manifest = self.0.file_name.as_deref().map(std::path::Path::new).filter(|f| openecraft_core::store::layout::is_manifest(f) && f.is_file())?;
        Some((openecraft_core::fsys::native(), manifest.parent()?.to_path_buf()))
    }

    fn fold(&mut self) -> Result<(), String> {
        self.0.fold_committed();
        if self.0.dirty() {
            return Err("The project folder lacks the last changes of the project (it could not be written, or the user has not agreed to its newer file format), so its library history is out of date: ask the user to save the project in the editor, then try again".into());
        }
        Ok(())
    }

    fn note_sync(&mut self, notes: Vec<openecraft_core::store::history::Synced>) {
        self.0.writer.note_sync(notes);
    }

    fn library_files(&mut self) -> Result<openecraft_core::store::library_watch::LibraryFiles, String> {
        if self.1 {
            return Err("The user is editing the project in the editor right now: try apply_library_files again once the edit is done".into());
        }
        self.0.check_library(openecraft_core::engine::Origin::Mcp).ok_or_else(|| "The project is not in a project folder on this computer, or an edit is open: its library files cannot be read back now".to_string())
    }

    fn undo(&mut self) -> Result<Value, String> {
        self.settle()?;
        let next = self.0.history.next_undo().map(|t| (t.origin, t.command.clone()));
        let can = agents_step(next, "take back")?;
        let refused = self.0.refused.len();
        if can {
            self.0.undo();
        }
        self.moved("undone", can, refused)
    }

    fn redo(&mut self) -> Result<Value, String> {
        self.settle()?;
        let next = self.0.history.next_redo().map(|t| (t.origin, t.command.clone()));
        let can = agents_step(next, "bring again")?;
        let refused = self.0.refused.len();
        if can {
            self.0.redo();
        }
        self.moved("redone", can, refused)
    }

    fn editing(&self) -> bool {
        self.1
    }

    fn saving(&self) -> Result<Value, String> {
        let file = self.0.file_name.as_ref().ok_or_else(|| openecraft_assistant::host::NO_FILE.to_string())?;
        Ok(json!({ "file": file, "unsaved": self.0.dirty() }))
    }

    fn about(&self) -> Map<String, Value> {
        let s = &self.0;
        [("file", json!(s.file_name)), ("unsaved", json!(s.dirty())), ("can_undo", json!(s.can_undo())), ("can_redo", json!(s.history.can_redo()))].into_iter().map(|(k, v)| (k.to_string(), v)).collect()
    }
}

/// Whether there is a step for `undo` or `redo` of an agent: only one an agent made (`Origin::Mcp`); a step of
/// the user is the user's to take back.
fn agents_step(next: Option<(openecraft_core::engine::Origin, String)>, verb: &str) -> Result<bool, String> {
    match next {
        None => Ok(false),
        Some((openecraft_core::engine::Origin::Mcp, _)) => Ok(true),
        Some((_, command)) => {
            let what = if command.is_empty() { "an edit".to_string() } else { command };
            Err(format!("The next step to {verb} was made by the user in the editor ({what}): an agent takes back and brings again only its own steps"))
        }
    }
}

impl Tools<'_> {
    /// Before `undo` or `redo`: no edit of the user still open; a finished one becomes its own step first.
    fn settle(&mut self) -> Result<(), String> {
        if self.1 || self.0.has_open_ops() {
            return Err("The user is editing the project in the editor right now: try undo or redo again once the edit is done".into());
        }
        self.0.commit(true);
        Ok(())
    }

    /// The answer of `undo` or `redo`: whether there was a step (`done`), or why the history refused it.
    fn moved(&mut self, done: &str, can: bool, refused: usize) -> Result<Value, String> {
        if self.0.refused.len() > refused {
            // The refusal stays in the session too, which shows it as for the editor's own undo.
            return Err(self.0.refused[refused..].join("\n"));
        }
        Ok(json!({ done: can, "can_undo": self.0.can_undo(), "can_redo": self.0.history.can_redo() }))
    }
}

/// The chat field of the assistant: typing there is no edit of the project (`viewport_busy`).
pub(super) fn chat_input() -> egui::Id {
    egui::Id::unique("assistant_input")
}

/// What the tools of a host did: changed the project, moved in its undo history.
#[derive(Clone, Copy)]
struct Changed {
    project: bool,
    undone: bool,
}

/// What the tools of the editor asked of the window: a page and items to show, page tabs to
/// close, a save of the project.
#[derive(Default)]
struct Wanted {
    show: Option<(usize, Vec<u64>)>,
    closed: Vec<u64>,
    save: bool,
}

/// What the calls on `host` did and asked of the window.
fn outcome(host: &mut EditorHost) -> (Changed, Wanted) {
    let changed = Changed { project: host.project.changed, undone: host.project.undone };
    (changed, Wanted { show: host.show.take(), closed: std::mem::take(&mut host.closed), save: std::mem::take(&mut host.save) })
}

impl App {
    /// Every frame: the answers of the model, the tool calls, the next request and the
    /// messages of agents through the endpoint.
    pub(super) fn assistant_frame(&mut self, ctx: &egui::Context) {
        let key = self.session.file_name.clone().unwrap_or_else(|| crate::assistant::UNSAVED.to_string());
        self.assistant.follow_project(ctx, &key);
        self.assistant.poll();
        self.assistant.follow_endpoint(ctx);
        let (page, selection) = self.agent_view();
        let busy = self.input_busy(ctx);
        let tabs = self.ordered_page_tabs();
        let a = &mut self.assistant;
        let (changed, wanted) = {
            let mut work = Tools(&mut self.session, busy);
            let mut host = EditorHost::new(&self.plugins, &mut work, page, selection).with_tabs(tabs);
            let offer = editor_offer();
            a.agent.advance(&mut host, &offer, &a.settings.approvals);
            if a.agent.busy() && !a.agent.streaming() && a.agent.waiting().is_none() {
                match a.settings.provider().cloned() {
                    Some(p) if p.kind.program().is_some() => {
                        let lang = openecraft_i18n::lang();
                        let instructions = agent::system(program::INSTRUCTIONS, a.agent.mode, &format!("{} ({})", lang.native_name(), lang.code()));
                        if let Some((input, session)) = a.agent.program_request(p.kind, &instructions) {
                            a.start_program(ctx, &p, input, session);
                        }
                    }
                    Some(p) => {
                        let tools = a.agent.tools(&host, &offer);
                        let lang = openecraft_i18n::lang();
                        let system = agent::system(&host.instructions(), a.agent.mode, &format!("{} ({})", lang.native_name(), lang.code()));
                        let key = a.key(&p.id).to_string();
                        if let Some(req) = a.agent.request(&p, &key, &system, &tools) {
                            a.send(ctx, req);
                        }
                    }
                    None => {
                        a.agent.stop();
                        a.agent.notice = Some(tr("Connect an AI service in the settings first.").to_string());
                    }
                }
            }
            outcome(&mut host)
        };
        // What the tools showed is applied after this frame: the next calls see it already.
        let shown = wanted.show.clone();
        self.assistant_changed(ctx, changed, wanted);
        let mut view = shown.unwrap_or_else(|| self.agent_view());
        let busy = self.assistant.agent.busy();
        if !busy && self.assistant.running {
            self.assistant.running = false;
            self.session.commit(true);
            self.assistant.keep_chat();
        }
        self.endpoint_frame(ctx, &mut view);
        self.program_frame(ctx, &mut view);
    }

    /// The tools changed the project or want to show something, close page tabs or save the project.
    fn assistant_changed(&mut self, ctx: &egui::Context, changed: Changed, wanted: Wanted) {
        if changed.undone {
            // As the undo of the editor: no gesture goes on over steps taken back, no pane reads the analysis before.
            self.editor.cancel();
            self.session.refresh_analysis(&self.plugins);
        }
        if changed.project {
            self.session.commit(true);
            self.find_ui.clear_results();
            self.unplaced_cache = Default::default();
            ctx.request_repaint();
        }
        if !wanted.closed.is_empty() {
            let current = self.session.prj.pages.get(self.session.page).map(|p| p.id);
            self.page_tabs.retain(|t| !wanted.closed.contains(t));
            // The page whose tab closed is left at once, before its tab would be opened again for it.
            if let (Some((page, _)), true) = (&wanted.show, current.is_some_and(|c| wanted.closed.contains(&c))) {
                self.turn_page(*page, 0);
            }
        }
        if let Some((page, ids)) = wanted.show {
            self.deferred.push(Deferred::Select(page, ids));
        }
        if wanted.save {
            self.save(ctx, false);
        }
    }

    /// The messages of agents through the endpoint: changes wait for the user unless
    /// they are allowed.
    fn endpoint_frame(&mut self, ctx: &egui::Context, view: &mut (usize, Vec<u64>)) {
        let incoming = self.assistant.endpoint.as_ref().map(|e| e.poll()).unwrap_or_default();
        for inc in incoming {
            let asks = mcp::called(&inc.message).and_then(|(tool, args)| {
                let effect = self.tool_effect(&tool, &args);
                let a = &self.assistant;
                let approvals = &a.settings.approvals;
                let allowed = effect == Effect::Read || a.settings.endpoint_trusted || approvals.everything || self.approval_names(&tool, &args).iter().all(|n| approvals.always.contains(n) || a.external_allowed.contains(n));
                (!allowed).then_some((tool, args))
            });
            match asks {
                Some((tool, args)) => {
                    self.assistant.external.push_back(External { incoming: inc, tool, args });
                    self.show_pane(Pane::Tool(ToolPane::Assistant));
                    self.notify(ctx, tr("An AI agent asks to change the project: see the AI assistant."));
                }
                None => self.answer_external(ctx, inc, view),
            }
        }
    }

    /// What an approval of a call covers: the tool, or the commands of a batch that change the project.
    fn approval_names(&self, tool: &str, args: &Map<String, Value>) -> Vec<String> {
        approval_names(tool, args, |n, a| editor_effect(&self.plugins, n, a))
    }

    /// The title of a change waiting for the user: the tool, with the commands of a batch that change the project.
    fn change_title(&self, tool: &str, args: &Map<String, Value>) -> String {
        let title = openecraft_api::title(tool);
        match self.approval_names(tool, args) {
            names if names.len() == 1 && names[0] == tool => title,
            names => format!("{title} ({})", names.iter().map(|n| openecraft_api::title(n)).collect::<Vec<_>>().join(", ")),
        }
    }

    /// What a tool of the editor's MCP offer does: read, or change the project.
    fn tool_effect(&self, tool: &str, args: &Map<String, Value>) -> Effect {
        editor_effect(&self.plugins, tool, args).unwrap_or(Effect::Read)
    }

    /// The calls of the agent program running a request: changes as those of the
    /// assistant (never in Ask mode, otherwise once allowed).
    fn program_frame(&mut self, ctx: &egui::Context, view: &mut (usize, Vec<u64>)) {
        let incoming = self.assistant.program_endpoint.as_ref().map(|e| e.poll()).unwrap_or_default();
        for inc in incoming {
            let change = mcp::called(&inc.message).and_then(|(tool, args)| {
                (self.tool_effect(&tool, &args) != Effect::Read).then_some((tool, args))
            });
            let a = &self.assistant;
            match change {
                Some(_) if a.agent.mode == Mode::Ask => {
                    refuse(inc, openecraft_api::ErrorKind::Refused, "This tool changes the project, which the assistant may not do in Ask mode; the user can switch to Agent mode.");
                }
                Some((tool, args)) if !(a.settings.approvals.everything || self.approval_names(&tool, &args).iter().all(|n| a.settings.approvals.always.contains(n) || a.agent.allowed(n))) => {
                    self.assistant.program_waiting.push_back(External { incoming: inc, tool, args });
                }
                _ => self.answer_external(ctx, inc, view),
            }
        }
    }

    /// Answers the call of an agent on the page and selection of `view`, which follows what the call showed.
    fn answer_external(&mut self, ctx: &egui::Context, inc: openecraft_assistant::endpoint::Incoming, view: &mut (usize, Vec<u64>)) {
        let busy = self.input_busy(ctx);
        let page_id = self.session.prj.pages.get(view.0).map(|p| p.id);
        let tabs = self.ordered_page_tabs();
        let (reply, changed, wanted) = {
            let mut work = Tools(&mut self.session, busy);
            let mut host = EditorHost::new(&self.plugins, &mut work, view.0, view.1.clone()).with_tabs(tabs);
            let reply = mcp::handle(&mut host, &editor_offer(), &inc.message);
            let (changed, wanted) = outcome(&mut host);
            (reply, changed, wanted)
        };
        inc.answer(reply);
        let shown = wanted.show.clone();
        self.assistant_changed(ctx, changed, wanted);
        self.follow_view(view, page_id, changed, shown);
    }

    /// The page and the selection of agents after a call on `view`, whose page had the id
    /// `page_id`: what the call showed or, after a change or a step taken back, that page where
    /// it is now (also one a call of this frame opened, not shown yet) with the items still on
    /// it; the page of the panes once it is gone.
    fn follow_view(&self, view: &mut (usize, Vec<u64>), page_id: Option<u64>, changed: Changed, shown: Option<(usize, Vec<u64>)>) {
        match shown {
            Some(shown) => *view = shown,
            None if changed.project || changed.undone => {
                let prj = &self.session.prj;
                *view = match page_id.and_then(|id| prj.pages.iter().position(|p| p.id == id)) {
                    Some(page) => {
                        let on = openecraft_core::ops::all_ids(&prj.pages[page]);
                        (page, view.1.iter().copied().filter(|id| on.contains(id)).collect())
                    }
                    None => self.agent_view(),
                };
            }
            None => {}
        }
    }

    /// The page and the selection the tools of agents work on: those of the page pane worked
    /// in or, when it is frozen, those of the page pane that took its last jump (where
    /// open_page and show_items opened a page); only items still on the page.
    pub(super) fn agent_view(&self) -> (usize, Vec<u64>) {
        let jumped = self.stepped_view().filter(|_| self.page_frozen()).and_then(|n| self.views.slots.iter().find(|s| s.view == n));
        let (page, selection) = jumped
            .and_then(|s| self.session.prj.pages.iter().position(|p| p.id == s.page).map(|i| (i, &s.editor.selection)))
            .unwrap_or((self.session.page, &self.editor.selection));
        let page = page.min(self.session.prj.pages.len().saturating_sub(1));
        let on = self.session.prj.pages.get(page).map(openecraft_core::ops::all_ids).unwrap_or_default();
        (page, selection.iter().copied().filter(|id| on.contains(id)).collect())
    }

    /// Sends the request typed (or `text`); `/name` runs a prompt of the plugins.
    pub(super) fn send_to_assistant(&mut self, text: String) {
        let text = text.trim().to_string();
        if text.is_empty() || self.assistant.agent.busy() {
            return;
        }
        let text = match self.expand_prompt(&text) {
            Ok(t) => t,
            Err(e) => {
                self.assistant.agent.notice = Some(e);
                return;
            }
        };
        let along = self.assistant.settings.along;
        let selection: Vec<u64> = if along.selection { self.editor.selection.iter().copied().collect() } else { Vec::new() };
        let issues = along.issues.then_some((self.session.analysis.issues.as_slice(), !self.session.issues_outdated()));
        let mut ctx_text = context::context(&self.session.prj, along.page.then_some(self.session.page), &selection, issues);
        let mentioned = self.mentions(&text);
        if !mentioned.is_empty() {
            ctx_text = format!("{ctx_text}\nMentioned: {}.", mentioned.join(", ")).trim().to_string();
        }
        // Edits before the request are an undo step of their own; each change of a tool is one too.
        self.session.commit(true);
        self.assistant.running = true;
        let at = self.assistant.agent.messages.len();
        self.assistant.checkpoints.push((at, self.session.prj.clone()));
        self.assistant.agent.mode = self.assistant.settings.mode;
        self.assistant.agent.ask(Some(ctx_text), text);
        self.assistant.input.clear();
    }

    /// `/name words`: the text of the prompt `name`, the words its first parameter.
    fn expand_prompt(&self, text: &str) -> Result<String, String> {
        let Some(rest) = text.strip_prefix('/') else { return Ok(text.to_string()) };
        let (name, words) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let Some(prompt) = self.plugins.prompt(name) else { return Ok(text.to_string()) };
        let mut args = Map::new();
        if let (Some(p), false) = (prompt.params.first(), words.trim().is_empty()) {
            args.insert(p.name.to_string(), Value::String(words.trim().to_string()));
        }
        openecraft_api::output::prompt_text(&self.plugins, &self.session.prj, name, &args)
    }

    /// The pages and devices named with `#` in `text`.
    fn mentions(&self, text: &str) -> Vec<String> {
        let prj = &self.session.prj;
        text.split_whitespace()
            .filter_map(|w| w.strip_prefix('#'))
            .map(|w| w.trim_end_matches([',', '.', ';', ':', '?', '!']))
            .filter(|w| !w.is_empty())
            .filter_map(|w| {
                if let Ok(Some(p)) = openecraft_core::structure::find_page(prj, w) {
                    Some(format!("page {} (index {p})", openecraft_core::structure::page_full_name(&prj.pages[p])))
                } else {
                    self.assistant.tags.1.iter().any(|t| t == w).then(|| format!("device {w}"))
                }
            })
            .collect()
    }

    /// Opens the assistant with a request about a message of the project check.
    pub(super) fn ask_about_issue(&mut self, issue: &openecraft_core::issue::Issue) {
        let place = issue.target.and_then(|(p, _)| self.session.prj.pages.get(p)).map(openecraft_core::structure::page_full_name);
        let text = match place {
            Some(page) => tr_fmt!("Explain this message of the project check on page {} and how to fix it: {}", page, issue.message()),
            None => tr_fmt!("Explain this message of the project check and how to fix it: {}", issue.message()),
        };
        self.ask_assistant(text);
    }

    /// Opens the assistant with a request; it is sent at once when a service is ready.
    pub(super) fn ask_assistant(&mut self, text: String) {
        self.show_pane(Pane::Tool(ToolPane::Assistant));
        let ready = self.assistant.settings.consent && self.assistant.settings.provider().is_some_and(|p| p.problem().is_none());
        if ready && !self.assistant.agent.busy() {
            self.send_to_assistant(text);
        } else {
            self.assistant.input = text;
        }
    }

    /// Goes back to before the request `at`: the project and the chat. When the project
    /// cannot be restored, the chat, its checkpoints and a running request stay as they are.
    pub(super) fn restore_checkpoint(&mut self, at: usize) {
        let Some(pos) = self.assistant.checkpoints.iter().position(|(i, _)| *i == at) else { return };
        let prj = self.assistant.checkpoints[pos].1.clone();
        // The restore is an undo step of its own.
        if let Err(e) = super::edit_copy(&mut self.session, "restore_checkpoint", |p| {
            *p = prj;
            Ok(())
        }) {
            self.assistant.agent.notice = Some(tr_fmt!("The project could not be restored to before this request: {}", e));
            return;
        }
        self.assistant.stop();
        let text = self.assistant.agent.messages.get(at).map(|m| m.text()).unwrap_or_default();
        self.assistant.agent.truncate(at);
        self.assistant.checkpoints.truncate(pos);
        self.assistant.running = false;
        self.find_ui.clear_results();
        self.unplaced_cache = Default::default();
        self.assistant.input = text;
        self.assistant.keep_chat();
    }

    pub(super) fn assistant_pane(&mut self, ui: &mut egui::Ui) {
        openecraft_ui::ui_kit::toolbar(ui, |ui| self.assistant_header(ui));
        if self.assistant.settings.providers.is_empty() {
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.label(tr("Connect the AI service of your choice: Anthropic (Claude), OpenAI, Google Gemini, Mistral, OpenRouter, a model on this computer (Ollama, LM Studio) or any service with the OpenAI interface."));
                if openecraft_ui::io::has_file_system() {
                    ui.label(tr("With a Claude, ChatGPT or Gemini subscription, use its agent program on this computer instead: Claude Code, Codex or Gemini CLI."));
                }
                if icons::text_button(ui, Icon::Settings, tr("Connect an AI service…")).clicked() {
                    self.settings.open_at(super::settings_ui::Node::Assistant);
                }
            });
            return;
        }
        if !self.assistant.settings.consent {
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.label(tr("The assistant sends your requests, what goes along with them (page, selection, messages of the check) and the results of its tools to the AI service you chose. Its terms decide what happens with them."));
                if ui.button(tr("Understood")).clicked() {
                    self.assistant.settings.consent = true;
                }
            });
            return;
        }
        let mut restore = None;
        let mut decision = None;
        let mut external = None;
        let mut asked = None;
        egui::Panel::bottom("assistant_input_panel").frame(egui::Frame::NONE).show(ui, |ui| {
            ui.add_space(4.0);
            openecraft_ui::ui_kit::card(ui, |ui| self.assistant_input(ui));
        });
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("assistant_chat").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                restore = self.chat_messages(ui);
                decision = self.approval_card(ui);
                asked = self.program_card(ui);
                external = self.external_card(ui);
                if let Some(n) = &self.assistant.agent.notice {
                    ui.label(RichText::new(n).color(crate::style::error()));
                }
            });
        });
        // What was chosen runs once the pane is drawn.
        if let Some(at) = restore {
            self.restore_checkpoint(at);
        }
        if let Some(allow) = decision {
            let (page, selection) = self.agent_view();
            let busy = self.input_busy(ui.ctx());
            let tabs = self.ordered_page_tabs();
            let a = &mut self.assistant;
            let (changed, wanted) = {
                let mut work = Tools(&mut self.session, busy);
                let mut host = EditorHost::new(&self.plugins, &mut work, page, selection).with_tabs(tabs);
                a.agent.decide(allow, &mut host, &editor_offer(), &mut a.settings.approvals);
                outcome(&mut host)
            };
            self.assistant_changed(&ui.ctx().clone(), changed, wanted);
        }
        if let Some(allow) = external {
            self.decide_external(&ui.ctx().clone(), allow);
        }
        if let Some(allow) = asked {
            self.decide_program(&ui.ctx().clone(), allow);
        }
    }

    fn assistant_header(&mut self, ui: &mut egui::Ui) {
        // The pane is narrow beside the page: the row wraps.
        ui.horizontal_wrapped(|ui| {
            let s = &mut self.assistant.settings;
            let shown = s.provider().map(|p| if p.model.is_empty() { p.name.clone() } else { p.model.clone() }).unwrap_or_default();
            let tip = s.provider().map(|p| p.name.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("assistant_model").selected_text(shown).width(140.0).show_ui(ui, |ui| {
                for p in s.providers.clone() {
                    let mut models = if p.models.is_empty() { vec![p.model.clone()] } else { p.models.clone() };
                    // A program without a model uses the one it is set to.
                    let program = p.kind.program().is_some();
                    if program {
                        models.retain(|m| !m.is_empty());
                        models.insert(0, String::new());
                    }
                    for m in models.into_iter().filter(|m| program || !m.is_empty()) {
                        let on = s.current == p.id && m == p.model;
                        let label = if m.is_empty() { p.name.clone() } else { format!("{} · {m}", p.name) };
                        if ui.selectable_label(on, label).clicked() {
                            s.current = p.id.clone();
                            if let Some(q) = s.providers.iter_mut().find(|q| q.id == p.id) {
                                q.model = m;
                            }
                        }
                    }
                }
            })
            .response
            .on_hover_text(tip);
            let busy = self.assistant.agent.busy();
            ui.add_enabled_ui(!busy, |ui| {
                let mode = &mut self.assistant.settings.mode;
                ui.selectable_value(mode, Mode::Ask, tr("Ask")).on_hover_text(tr("The assistant reads the project and answers; it changes nothing"));
                ui.selectable_value(mode, Mode::Agent, tr("Agent")).on_hover_text(tr("The assistant may change the project; you allow each change"));
            });
            if icons::button(ui, Icon::Plus, tr("New chat")).clicked() {
                self.assistant.stop();
                self.assistant.new_chat();
            }
            let mut open = None;
            let mut delete = None;
            ui.menu_button(tr("Chats"), |ui| {
                if self.assistant.chats.is_empty() {
                    ui.weak(tr("(no entries)"));
                }
                for c in &self.assistant.chats {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(self.assistant.chat == Some(c.id), &c.title).on_hover_text(&c.when).clicked() {
                            open = Some(c.id);
                            ui.close();
                        }
                        if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                            delete = Some(c.id);
                        }
                    });
                }
            });
            if let Some(id) = open {
                self.assistant.stop();
                self.assistant.open_chat(id);
            }
            if let Some(id) = delete {
                self.assistant.delete_chat(id);
            }
            if icons::button(ui, Icon::Settings, tr("Settings")).clicked() {
                self.settings.open_at(super::settings_ui::Node::Assistant);
            }
        });
    }

    /// The messages of the chat; returns the request to restore.
    fn chat_messages(&self, ui: &mut egui::Ui) -> Option<usize> {
        let mut restore = None;
        let busy = self.assistant.agent.busy();
        for (i, m) in self.assistant.agent.messages.iter().enumerate() {
            match m.role {
                Role::User if m.is_request() => {
                    ui.add_space(6.0);
                    openecraft_ui::ui_kit::card(ui, |ui| {
                        ui.label(RichText::new(m.text()).strong());
                        if let Some(Block::Context { text }) = m.blocks.iter().find(|b| matches!(b, Block::Context { .. })) {
                            egui::CollapsingHeader::new(RichText::new(tr("Context")).weak()).id_salt(("assistant_context", i)).show(ui, |ui| {
                                ui.weak(text);
                            });
                        }
                        if !busy && self.assistant.checkpoints.iter().any(|(at, _)| *at == i) {
                            let r = icons::text_button(ui, Icon::Undo, tr("Restore")).on_hover_text(tr("Go back to before this request: the project and the chat"));
                            if r.clicked() {
                                restore = Some(i);
                            }
                        }
                    });
                }
                Role::User => {}
                Role::Assistant => {
                    for b in &m.blocks {
                        match b {
                            Block::Text { text } => {
                                let lines: Vec<&str> = text.lines().collect();
                                super::help_pane::markdown(ui, &lines);
                            }
                            Block::ToolUse { id, name, input } | Block::Ran { id, name, input, .. } => self.tool_row(ui, id, name, input),
                            _ => {}
                        }
                    }
                }
            }
        }
        if let Some((text, calling)) = self.assistant.agent.partial() {
            let lines: Vec<&str> = text.lines().collect();
            super::help_pane::markdown(ui, &lines);
            ui.horizontal(|ui| {
                ui.spinner();
                match calling.last() {
                    Some(tool) => ui.weak(tr_fmt!("Calling {}…", openecraft_api::title(tool))),
                    None => ui.weak(tr("Writing…")),
                };
            });
        } else if busy && self.assistant.agent.waiting().is_none() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak(tr("Waiting for the model…"));
            });
        }
        restore
    }

    /// A tool call with its arguments and result.
    fn tool_row(&self, ui: &mut egui::Ui, id: &str, name: &str, input: &Value) {
        let (shown, args) = match openecraft_assistant::host::target(name, input.as_object().unwrap_or(&Map::new())) {
            Ok((tool, args)) => (tool, Value::Object(args)),
            Err(_) => (name.to_string(), input.clone()),
        };
        let result = self.assistant.agent.result(id);
        let (icon, color) = match result {
            Some((_, true)) => (Icon::Error, crate::style::error()),
            Some(_) => (Icon::Check, crate::style::ok()),
            None => (Icon::Clock, ui.visuals().weak_text_color()),
        };
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            icons::paint(ui.painter(), rect, icon, color);
            egui::CollapsingHeader::new(openecraft_api::title(&shown)).id_salt(("assistant_tool", id)).show(ui, |ui| {
                ui.monospace(serde_json::to_string_pretty(&args).unwrap_or_default());
                if let Some((text, _)) = result {
                    ui.separator();
                    let short: String = text.chars().take(2000).collect();
                    ui.monospace(short);
                }
            });
        });
    }

    /// The change waiting for the user's approval.
    fn approval_card(&self, ui: &mut egui::Ui) -> Option<Allow> {
        let call = self.assistant.agent.waiting()?;
        change_card(ui, &tr_fmt!("The assistant wants to change the project: {}", self.change_title(&call.tool, &call.args)), &call.args, tr("Allow in this chat"))
    }

    /// The first change of the agent program of a subscription waiting for the user.
    fn program_card(&self, ui: &mut egui::Ui) -> Option<Allow> {
        let e = self.assistant.program_waiting.front()?;
        change_card(ui, &tr_fmt!("The assistant wants to change the project: {}", self.change_title(&e.tool, &e.args)), &e.args, tr("Allow in this chat"))
    }

    /// The first change of an agent through the endpoint waiting for the user.
    fn external_card(&self, ui: &mut egui::Ui) -> Option<Allow> {
        let e = self.assistant.external.front()?;
        change_card(ui, &tr_fmt!("An AI agent connected over MCP wants to change the project: {}", self.change_title(&e.tool, &e.args)), &e.args, tr("Allow until the editor closes"))
    }

    fn decide_program(&mut self, ctx: &egui::Context, allow: Allow) {
        let Some(e) = self.assistant.program_waiting.pop_front() else { return };
        match allow {
            Allow::Skip => {
                refuse(e.incoming, openecraft_api::ErrorKind::Refused, "The user did not allow this call.");
                return;
            }
            Allow::Chat => self.approval_names(&e.tool, &e.args).iter().for_each(|n| self.assistant.agent.allow(n)),
            Allow::Always => {
                let names = self.approval_names(&e.tool, &e.args);
                self.assistant.settings.approvals.always.extend(names);
            }
            Allow::Once => {}
        }
        let mut view = self.agent_view();
        self.answer_external(ctx, e.incoming, &mut view);
    }

    fn decide_external(&mut self, ctx: &egui::Context, allow: Allow) {
        let Some(e) = self.assistant.external.pop_front() else { return };
        match allow {
            Allow::Skip => {
                refuse(e.incoming, openecraft_api::ErrorKind::Refused, "The user of the editor did not allow this call.");
                return;
            }
            Allow::Chat => {
                let names = self.approval_names(&e.tool, &e.args);
                self.assistant.external_allowed.extend(names);
            }
            Allow::Always => {
                let names = self.approval_names(&e.tool, &e.args);
                self.assistant.settings.approvals.always.extend(names);
            }
            Allow::Once => {}
        }
        let mut view = self.agent_view();
        self.answer_external(ctx, e.incoming, &mut view);
    }

    fn assistant_input(&mut self, ui: &mut egui::Ui) {
        self.context_chips(ui);
        let busy = self.assistant.agent.busy();
        let id = chat_input();
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
        let r = ui.add(
            egui::TextEdit::multiline(&mut self.assistant.input)
                .id(id)
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text(tr("Ask or tell the assistant… # names a page or device, / a prompt")),
        );
        let mut send = r.has_focus() && enter && !busy;
        if send {
            // The Enter that sends is no new line.
            let t = self.assistant.input.trim_end_matches(['\n', '\r']).to_string();
            self.assistant.input = t;
        }
        self.suggestions(ui, id);
        ui.horizontal(|ui| {
            if busy {
                if icons::text_button(ui, Icon::Close, tr("Stop request")).clicked() {
                    self.assistant.stop();
                }
            } else {
                send |= ui.add_enabled_ui(!self.assistant.input.trim().is_empty(), |ui| icons::text_button(ui, Icon::Next, tr("Send"))).inner.clicked();
            }
            let undo = self.session.history.undo_steps();
            ui.weak(tr_fmt!("{} undo steps", undo)).on_hover_text(tr("Every change of the assistant is an undo step of its own"));
        });
        if send {
            let text = std::mem::take(&mut self.assistant.input);
            self.send_to_assistant(text);
        }
    }

    /// What goes along with the next request.
    fn context_chips(&mut self, ui: &mut egui::Ui) {
        let page = self.session.prj.pages.get(self.session.page).map(openecraft_core::structure::page_full_name).unwrap_or_default();
        let selected = self.editor.selection.len();
        let errors = self.session.analysis.issues.iter().filter(|i| !i.accepted && i.severity == openecraft_core::issue::Severity::Error).count();
        let current = !self.session.issues_outdated();
        let along = &mut self.assistant.settings.along;
        ui.horizontal_wrapped(|ui| {
            ui.weak(tr("Along:"));
            ui.toggle_value(&mut along.page, tr_fmt!("Page {}", page)).on_hover_text(tr("The page shown goes along with the request"));
            ui.toggle_value(&mut along.selection, tr_fmt!("Selection ({})", selected)).on_hover_text(tr("The items selected on the page go along with the request"));
            // Of an earlier state after a cancel: the label is marked like the status bar's count.
            let check = if current { tr_fmt!("Check ({} errors)", errors) } else { format!("{} ?", tr_fmt!("Check ({} errors)", errors)) };
            ui.toggle_value(&mut along.issues, check).on_hover_text(tr("The messages of the project check go along with the request"));
        });
    }

    /// Pages and devices for a `#` being typed, prompts for a `/` at the start.
    fn suggestions(&mut self, ui: &mut egui::Ui, input: egui::Id) {
        let text = self.assistant.input.clone();
        let word = text.rsplit(char::is_whitespace).next().unwrap_or_default();
        let mut pick = None;
        if let Some(typed) = word.strip_prefix('#') {
            let rev = self.session.history.rev;
            if self.assistant.tags.0 != rev {
                let idx = openecraft_core::index::Index::build(&self.session.prj);
                self.assistant.tags = (rev, idx.sorted_tags().into_iter().cloned().collect());
            }
            let typed = typed.to_lowercase();
            let pages = self.session.prj.pages.iter().map(openecraft_core::structure::page_full_name);
            let found: Vec<String> = pages.chain(self.assistant.tags.1.iter().cloned()).filter(|n| n.to_lowercase().contains(&typed)).take(SUGGESTIONS).collect();
            ui.horizontal_wrapped(|ui| {
                for n in found {
                    if ui.small_button(format!("#{n}")).clicked() {
                        pick = Some(format!("{}#{n} ", &text[..text.len() - word.len()]));
                    }
                }
            });
        } else if let Some(typed) = text.strip_prefix('/').filter(|t| !t.contains(char::is_whitespace)) {
            ui.horizontal_wrapped(|ui| {
                for p in self.plugins.prompts().filter(|p| p.name.starts_with(typed)).take(SUGGESTIONS) {
                    let r = ui.small_button(format!("/{}", p.name));
                    let tip = format!("{}
{}", openecraft_api::params::text(&p.title), openecraft_api::params::text(&p.help));
                    if r.on_hover_text(tip).clicked() {
                        pick = Some(format!("/{} ", p.name));
                    }
                }
            });
        }
        if let Some(t) = pick {
            self.assistant.input = t;
            ui.memory_mut(|m| m.request_focus(input));
        }
    }

    /// The settings of the assistant: services, approvals and the MCP endpoint.
    pub(super) fn assistant_settings(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.weak(tr("The assistant uses the AI service you connect, with your own key. Keys are kept in the credential store of the system (Windows) or for this session only; never in the settings or the project."));
        let programs = openecraft_ui::io::has_file_system();
        if programs {
            ui.weak(tr("With a Claude, ChatGPT or Gemini subscription, add its agent program instead of a key: Claude Code, Codex or Gemini CLI, installed on this computer and signed in there. The editor never sees your account; the program reaches the open project only through the tools of the editor, and its changes wait for you as those of the assistant."));
        }
        let mut remove = None;
        let mut load = None;
        let mut check = None;
        let mut keys = Vec::new();
        let with_key: Vec<String> = self.assistant.settings.providers.iter().filter(|p| self.assistant.has_key(&p.id)).map(|p| p.id.clone()).collect();
        for p in self.assistant.settings.providers.iter_mut() {
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut self.assistant.settings.current, p.id.clone(), "");
                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut p.name, 200.0));
                    ui.weak(tr(p.kind.title()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                            remove = Some(p.id.clone());
                        }
                    });
                });
                if p.kind.program().is_some() {
                    if program_settings(ui, p, self.assistant.checking.contains(&p.id), self.assistant.versions.get(&p.id)) {
                        check = Some(p.id.clone());
                    }
                    return;
                }
                egui::Grid::new(("assistant_provider", &p.id)).num_columns(2).min_col_width(80.0).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Address"));
                    ui.add(egui::TextEdit::singleline(&mut p.url).desired_width(ui.available_width().min(360.0)));
                    ui.end_row();
                    ui.label(tr("Model"));
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt(("assistant_models", &p.id)).selected_text(p.model.clone()).width(190.0).show_ui(ui, |ui| {
                            for m in p.models.clone() {
                                ui.selectable_value(&mut p.model, m.clone(), m);
                            }
                        });
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut p.model, 150.0));
                        let loading = self.assistant.models_loading.contains(&p.id);
                        if ui.add_enabled(!loading, egui::Button::new(tr("Load models"))).clicked() {
                            load = Some(p.id.clone());
                        }
                        if loading {
                            ui.spinner();
                        }
                    });
                    ui.end_row();
                    if !p.kind.local() || p.kind == Kind::Custom {
                        ui.label(tr("Key"));
                        ui.horizontal_wrapped(|ui| {
                            let has = with_key.contains(&p.id);
                            let (typed, keep) = self.assistant.key_edit.entry(p.id.clone()).or_insert_with(|| (String::new(), openecraft_client::assistant_keys::available()));
                            let hint = if has { tr("(set, type to replace)") } else { tr("API key of the service") };
                            ui.add(egui::TextEdit::singleline(typed).password(true).hint_text(hint).desired_width(210.0));
                            ui.add_enabled(openecraft_client::assistant_keys::available(), egui::Checkbox::new(keep, tr("Keep")))
                                .on_hover_text(tr("Keep the key in the credential store of the system; otherwise it lasts until the editor closes"));
                            if ui.button(tr("Use key")).clicked() {
                                keys.push((p.id.clone(), std::mem::take(typed), *keep));
                            }
                        });
                        ui.end_row();
                    }
                });
                if let Some(e) = self.assistant.models_error.get(&p.id) {
                    ui.label(RichText::new(e).color(crate::style::error()));
                }
                if let Some(problem) = p.problem() {
                    ui.weak(problem);
                }
            });
        }
        for (id, key, keep) in keys {
            self.assistant.set_key(&id, key, keep);
            load = Some(id);
        }
        if let Some(e) = &self.assistant.key_error {
            ui.label(RichText::new(e).color(crate::style::error()));
        }
        if let Some(id) = remove {
            self.assistant.forget_provider(&id);
        }
        if let Some(id) = load {
            self.assistant.load_models(&ctx, &id);
        }
        if let Some(id) = check {
            self.assistant.check_program(&ctx, &id);
        }
        ui.menu_button(tr("Add an AI service"), |ui| {
            for kind in Kind::ALL.into_iter().filter(|k| programs || k.program().is_none()) {
                if ui.button(tr(kind.title())).clicked() {
                    let id = self.assistant.settings.add(kind);
                    if kind.program().is_some() {
                        self.assistant.check_program(&ctx, &id);
                    } else if kind.local() {
                        self.assistant.load_models(&ctx, &id);
                    }
                    ui.close();
                }
            }
        });
        ui.weak(tr("In the browser only services that allow requests from web pages work (Anthropic does; for Ollama set OLLAMA_ORIGINS)."));

        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, tr("Changes"));
            let approvals = &mut self.assistant.settings.approvals;
            ui.checkbox(&mut approvals.everything, tr("Run every change of the assistant without asking"))
                .on_hover_text(tr("Each request can still be taken back with one undo or Restore"));
            if !approvals.always.is_empty() {
                ui.weak(tr("Always allowed:"));
                let mut drop = None;
                ui.horizontal_wrapped(|ui| {
                    for t in &approvals.always {
                        if ui.small_button(format!("{} ×", openecraft_api::title(t))).on_hover_text(tr("Ask again before this change")).clicked() {
                            drop = Some(t.clone());
                        }
                    }
                });
                if let Some(t) = drop {
                    approvals.always.remove(&t);
                }
            }
        });

        if openecraft_ui::io::has_file_system() {
            self.endpoint_settings(ui);
        }
    }

    /// The MCP endpoint for agents on this computer.
    fn endpoint_settings(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, tr("AI agents on this computer (MCP)"));
            ui.weak(tr("Claude Code, Claude Desktop, VS Code, Cursor and other agents can use the project open in the editor through the Model Context Protocol. Only programs on this computer with the token reach it."));
            let s = &mut self.assistant.settings;
            let before = (s.endpoint, s.port);
            ui.checkbox(&mut s.endpoint, tr("Let AI agents use the open project"));
            ui.horizontal(|ui| {
                ui.label(tr("Port"));
                ui.add(egui::DragValue::new(&mut s.port).range(1024..=65535).clamp_existing_to_range(false));
                if s.port != DEFAULT_PORT && ui.small_button(tr("Default")).clicked() {
                    s.port = DEFAULT_PORT;
                }
            });
            ui.checkbox(&mut s.endpoint_trusted, tr("Changes of agents run without asking"));
            if before != (s.endpoint, s.port) {
                self.assistant.endpoint_error = None;
            }
            if let Some(e) = &self.assistant.endpoint_error {
                ui.label(RichText::new(tr_fmt!("The endpoint cannot start: {}", e)).color(crate::style::error()));
            }
            let Some(endpoint) = &self.assistant.endpoint else { return };
            let (url, token) = (endpoint.url(), self.assistant.token.clone());
            ui.label(RichText::new(tr_fmt!("Listening on {}", url)).color(crate::style::ok()));
            let snippets = [
                ("Claude Code", format!("claude mcp add --transport http openecraft {url} --header \"Authorization: Bearer {token}\"")),
                ("VS Code, Cursor (mcp.json)", format!("{{ \"servers\": {{ \"openecraft\": {{ \"type\": \"http\", \"url\": \"{url}\", \"headers\": {{ \"Authorization\": \"Bearer {token}\" }} }} }} }}")),
                (tr("Agents that start a program (Claude Desktop)"), format!("openecraft-cli mcp --attach {url} --token {token}")),
            ];
            for (title, text) in snippets {
                ui.horizontal(|ui| {
                    if icons::button(ui, Icon::Copy, tr("Copy")).clicked() {
                        ctx.copy_text(text.clone());
                    }
                    ui.label(title);
                });
            }
            if ui.button(tr("New token")).on_hover_text(tr("Agents set up with the old token lose access")).clicked() {
                self.assistant.new_token();
            }
        });
    }
}

#[cfg(test)]
mod tests;
