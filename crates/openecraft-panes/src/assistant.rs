//! The AI assistant of the editor without its UI: the settings, the keys (credential
//! store of the system), the streamed requests to the provider, the agent programs of
//! subscriptions with their own endpoint, the chats of the project and the MCP
//! endpoint for other agents. The loop of a request is
//! `openecraft_assistant::agent`, the tools are `openecraft_assistant::host`.

use openecraft_assistant::agent::{Agent, Approvals, Mode};
use openecraft_assistant::chat::Message;
use openecraft_assistant::endpoint::{Endpoint, Incoming};
use openecraft_assistant::program::{self, Output, Run, Session};
use openecraft_assistant::provider::{HttpRequest, Kind, Method, Provider};
use openecraft_client::assistant_keys;
use openecraft_client::ehttp;
use openecraft_core::model::Project;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Storage key of the settings.
pub const STORAGE_KEY: &str = "assistant";

/// Port of the MCP endpoint unless the user chooses another.
pub const DEFAULT_PORT: u16 = 8767;

/// Chats kept per project, at most.
const CHATS: usize = 30;

/// The key of the chats of a project without a file.
pub const UNSAVED: &str = "unsaved";

/// What goes along with a request.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Along {
    pub page: bool,
    pub selection: bool,
    pub issues: bool,
}

impl Default for Along {
    fn default() -> Self {
        Along { page: true, selection: true, issues: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub providers: Vec<Provider>,
    /// Id of the provider in use.
    pub current: String,
    pub mode: Mode,
    pub approvals: Approvals,
    pub along: Along,
    /// The user read that requests go to the provider with parts of the project.
    pub consent: bool,
    /// The MCP endpoint for agents on this computer is on.
    pub endpoint: bool,
    pub port: u16,
    /// Changes of agents through the endpoint run without asking.
    pub endpoint_trusted: bool,
    next_id: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            providers: Vec::new(),
            current: String::new(),
            mode: Mode::Agent,
            approvals: Approvals::default(),
            along: Along::default(),
            consent: false,
            endpoint: false,
            port: DEFAULT_PORT,
            endpoint_trusted: false,
            next_id: 1,
        }
    }
}

impl Settings {
    pub fn provider(&self) -> Option<&Provider> {
        self.providers.iter().find(|p| p.id == self.current).or(self.providers.first())
    }

    /// Adds a provider of `kind` and makes it the one in use.
    pub fn add(&mut self, kind: Kind) -> String {
        let id = format!("{}-{}", serde_json::to_value(kind).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(), self.next_id);
        self.next_id += 1;
        self.providers.push(Provider::new(kind, id.clone()));
        self.current = id.clone();
        id
    }

    pub fn remove(&mut self, id: &str) {
        self.providers.retain(|p| p.id != id);
        if self.current == id {
            self.current = self.providers.first().map(|p| p.id.clone()).unwrap_or_default();
        }
    }
}

/// A chat kept with the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    pub id: u64,
    pub title: String,
    pub when: String,
    pub messages: Vec<Message>,
    /// The conversation of the agent program the chat goes on with.
    #[serde(default)]
    pub session: Option<Session>,
}

/// What the threads of the requests deliver.
enum Event {
    Status(u64, u16),
    Chunk(u64, Vec<u8>),
    End(u64),
    Failed(u64, String),
    Models(String, Result<Vec<String>, String>),
    Key(String, Option<String>),
    Token(Option<String>),
    /// The version of the program of a provider (or why it does not start).
    Version(String, Result<String, String>),
}

/// A change an agent asks for through the endpoint, waiting for the user.
pub struct External {
    pub incoming: Incoming,
    pub tool: String,
    pub args: serde_json::Map<String, serde_json::Value>,
}

pub struct Assistant {
    pub settings: Settings,
    pub agent: Agent,
    pub input: String,
    /// Keys of the providers for this session (from the credential store or typed).
    keys: HashMap<String, String>,
    /// A key typed in the settings, not yet taken; whether to keep it.
    pub key_edit: HashMap<String, (String, bool)>,
    inbox: Arc<Mutex<Vec<Event>>>,
    /// The request whose answer is wanted; a stopped one is no longer.
    generation: Arc<AtomicU64>,
    /// An answer with an error status: its status and body so far.
    failed: Option<(u16, Vec<u8>)>,
    /// The project before each request of the user: (index of its message, project).
    pub checkpoints: Vec<(usize, Project)>,
    /// A request is under way.
    pub running: bool,
    pub chats: Vec<Chat>,
    pub chat: Option<u64>,
    /// Key of the project whose chats are loaded.
    chats_of: Option<String>,
    /// The chat goes on with the project saved for the first time: it joins its chats.
    carry: bool,
    store: openecraft_ui::io::Store,
    pub models_loading: BTreeSet<String>,
    pub models_error: HashMap<String, String>,
    pub key_error: Option<String>,
    /// The MCP endpoint, its token and the error of its start.
    pub endpoint: Option<Endpoint>,
    pub endpoint_error: Option<String>,
    pub token: String,
    pub external: VecDeque<External>,
    /// Tools an agent of the endpoint may use without asking, for this session.
    pub external_allowed: BTreeSet<String>,
    /// Device tags for `#` mentions, with the revision they were read at.
    pub tags: (u64, Vec<String>),
    /// The agent program running the request, its endpoint (started with the first
    /// request) and the changes it asks for, waiting for the user.
    run: Option<Run>,
    pub program_endpoint: Option<Endpoint>,
    program_token: String,
    pub program_waiting: VecDeque<External>,
    /// Programs being checked, and what the check found.
    pub checking: BTreeSet<String>,
    pub versions: HashMap<String, Result<String, String>>,
}

impl Assistant {
    pub fn new(settings: Settings) -> Assistant {
        let mode = settings.mode;
        Assistant {
            settings,
            agent: Agent::new(mode),
            input: String::new(),
            keys: HashMap::new(),
            key_edit: HashMap::new(),
            inbox: Arc::default(),
            generation: Arc::default(),
            failed: None,
            checkpoints: Vec::new(),
            running: false,
            chats: Vec::new(),
            chat: None,
            chats_of: None,
            carry: false,
            store: crate::stored::app_store(),
            models_loading: BTreeSet::new(),
            models_error: HashMap::new(),
            key_error: None,
            endpoint: None,
            endpoint_error: None,
            token: String::new(),
            external: VecDeque::new(),
            external_allowed: BTreeSet::new(),
            tags: (0, Vec::new()),
            run: None,
            program_endpoint: None,
            program_token: String::new(),
            program_waiting: VecDeque::new(),
            checking: BTreeSet::new(),
            versions: HashMap::new(),
        }
    }

    /// Reads the kept keys and the token of the endpoint (in the background: the
    /// credential store may wait for another program).
    pub fn load_secrets(&self, ctx: &egui::Context) {
        let ids: Vec<String> = self.settings.providers.iter().map(|p| p.id.clone()).collect();
        let (inbox, ctx) = (self.inbox.clone(), ctx.clone());
        openecraft_ui::io::background(move || {
            for id in ids {
                let key = assistant_keys::load_key(&id).ok().flatten();
                inbox.lock().unwrap().push(Event::Key(id, key));
            }
            let token = assistant_keys::load_endpoint_token().ok().flatten();
            inbox.lock().unwrap().push(Event::Token(token));
            ctx.request_repaint();
        });
    }

    pub fn key(&self, id: &str) -> &str {
        self.keys.get(id).map(String::as_str).unwrap_or_default()
    }

    pub fn has_key(&self, id: &str) -> bool {
        !self.key(id).is_empty()
    }

    /// Takes the key typed for provider `id`; kept in the credential store if asked.
    pub fn set_key(&mut self, id: &str, key: String, keep: bool) {
        let key = key.trim().to_string();
        self.key_error = None;
        if keep || key.is_empty() {
            let result = if key.is_empty() { assistant_keys::forget_key(id) } else { assistant_keys::save_key(id, &key) };
            if let Err(e) = result {
                self.key_error = Some(e.to_string());
            }
        }
        if key.is_empty() {
            self.keys.remove(id);
        } else {
            self.keys.insert(id.to_string(), key);
        }
    }

    pub fn forget_provider(&mut self, id: &str) {
        let _ = assistant_keys::forget_key(id);
        self.keys.remove(id);
        self.settings.remove(id);
    }

    /// Asks the provider `id` for its models.
    pub fn load_models(&mut self, ctx: &egui::Context, id: &str) {
        let Some(p) = self.settings.providers.iter().find(|p| p.id == id).cloned() else { return };
        self.models_loading.insert(id.to_string());
        self.models_error.remove(id);
        let (inbox, ctx, id) = (self.inbox.clone(), ctx.clone(), id.to_string());
        openecraft_client::fetch(request(p.models_request(self.key(&p.id))), move |r| {
            let result = match r {
                Ok(r) if r.ok => p.parse_models(&r.bytes),
                Ok(r) => Err(p.error_message(r.status, &r.bytes)),
                Err(e) => Err(e),
            };
            inbox.lock().unwrap().push(Event::Models(id, result));
            ctx.request_repaint();
        });
    }

    /// Sends a request for the next answer of the model; the answer streams into the
    /// inbox.
    pub fn send(&mut self, ctx: &egui::Context, req: HttpRequest) {
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.failed = None;
        let (inbox, ctx, current) = (self.inbox.clone(), ctx.clone(), self.generation.clone());
        ehttp::streaming::fetch(request(req), move |part| {
            if current.load(Ordering::SeqCst) != gen {
                return ControlFlow::Break(());
            }
            let event = match part {
                Ok(ehttp::streaming::Part::Response(r)) => Event::Status(gen, r.status),
                // An empty chunk ends the answer.
                Ok(ehttp::streaming::Part::Chunk(bytes)) if bytes.is_empty() => Event::End(gen),
                Ok(ehttp::streaming::Part::Chunk(bytes)) => Event::Chunk(gen, bytes),
                Err(e) => Event::Failed(gen, e),
            };
            let end = matches!(event, Event::End(_) | Event::Failed(..));
            inbox.lock().unwrap().push(event);
            ctx.request_repaint();
            if end { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        });
    }

    /// Stops the request under way: its answer is no longer wanted.
    pub fn stop(&mut self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.agent.stop();
        self.run = None;
        for e in self.program_waiting.drain(..) {
            refuse(e.incoming, openecraft_api::ErrorKind::Cancelled, "The user stopped the request.");
        }
    }

    /// Starts the agent program of provider `p` with the request `input`.
    pub fn start_program(&mut self, ctx: &egui::Context, p: &Provider, input: String, session: Option<String>) {
        let Some(name) = p.kind.program() else { return };
        if !openecraft_ui::io::has_file_system() {
            self.agent.fail(openecraft_i18n::tr("The agent programs of subscriptions run only in the desktop app.").to_string());
            return;
        }
        if self.program_endpoint.is_none() {
            self.program_token = openecraft_ui::io::random_token();
            let c = ctx.clone();
            match Endpoint::start(0, self.program_token.clone(), Arc::new(move || c.request_repaint())) {
                Ok(e) => self.program_endpoint = Some(e),
                Err(e) => {
                    self.agent.fail(openecraft_i18n::tr_fmt!("The endpoint cannot start: {}", e));
                    return;
                }
            }
        }
        let url = self.program_endpoint.as_ref().map(Endpoint::url).unwrap_or_default();
        let tag = std::process::id().to_string();
        let setup = program::Setup { url: &url, token: &self.program_token, model: &p.model, session: session.as_deref(), tag: &tag, prompt: &input };
        let Some(launch) = program::launch(p.kind, &setup) else { return };
        let c = ctx.clone();
        let started = program::find(&p.program, name).and_then(|path| Run::start(&path, &launch, &program::folder(), Arc::new(move || c.request_repaint())));
        match started {
            Ok(run) => self.run = Some(run),
            Err(e) => self.agent.fail(e),
        }
    }

    /// Checks that the program of provider `id` is installed and starts.
    pub fn check_program(&mut self, ctx: &egui::Context, id: &str) {
        let Some(p) = self.settings.providers.iter().find(|p| p.id == id) else { return };
        let Some(name) = p.kind.program() else { return };
        let (given, inbox, ctx, id) = (p.program.clone(), self.inbox.clone(), ctx.clone(), id.to_string());
        self.checking.insert(id.clone());
        openecraft_ui::io::background(move || {
            let result = program::find(&given, name).and_then(|path| program::version(&path).map(|v| format!("{v} ({})", path.display())));
            inbox.lock().unwrap().push(Event::Version(id, result));
            ctx.request_repaint();
        });
    }

    /// Applies what the requests delivered.
    pub fn poll(&mut self) {
        let outputs = self.run.as_ref().map(Run::poll).unwrap_or_default();
        for out in outputs {
            match out {
                Output::Line(line) => self.agent.program_line(&line),
                Output::Exit { ok, errors } => {
                    let failure = (!ok && !errors.trim().is_empty()).then(|| openecraft_i18n::tr_fmt!("The program stopped with an error: {}", errors));
                    self.agent.program_end(failure);
                    self.run = None;
                }
            }
        }
        let events = std::mem::take(&mut *self.inbox.lock().unwrap());
        let gen = self.generation.load(Ordering::SeqCst);
        for e in events {
            match e {
                Event::Status(g, status) if g == gen && !(200..300).contains(&status) => self.failed = Some((status, Vec::new())),
                Event::Status(..) => {}
                Event::Chunk(g, bytes) if g == gen => match &mut self.failed {
                    Some((_, body)) => body.extend(bytes),
                    None => self.agent.feed(&bytes),
                },
                Event::End(g) if g == gen => match self.failed.take() {
                    Some((status, body)) => {
                        let message = self.settings.provider().map(|p| p.error_message(status, &body)).unwrap_or_default();
                        self.agent.fail(message);
                    }
                    None => self.agent.end(),
                },
                Event::Failed(g, e) if g == gen => self.agent.fail(openecraft_i18n::tr_fmt!("The service cannot be reached: {}", e)),
                Event::Chunk(..) | Event::End(_) | Event::Failed(..) => {}
                Event::Models(id, result) => {
                    self.models_loading.remove(&id);
                    match result {
                        Ok(models) => {
                            if let Some(p) = self.settings.providers.iter_mut().find(|p| p.id == id) {
                                if p.model.trim().is_empty() {
                                    p.model = models.first().cloned().unwrap_or_default();
                                }
                                p.models = models;
                            }
                        }
                        Err(e) => {
                            self.models_error.insert(id, e);
                        }
                    }
                }
                Event::Key(id, Some(key)) => {
                    self.keys.entry(id).or_insert(key);
                }
                Event::Key(..) => {}
                Event::Version(id, result) => {
                    self.checking.remove(&id);
                    self.versions.insert(id, result);
                }
                // Only the desktop has the endpoint.
                Event::Token(token) => {
                    if self.token.is_empty() && openecraft_ui::io::has_file_system() {
                        self.token = token.unwrap_or_else(|| {
                            let token = openecraft_ui::io::random_token();
                            let _ = assistant_keys::save_endpoint_token(&token);
                            token
                        });
                    }
                }
            }
        }
    }

    /// A new token for the endpoint: agents set up with the old one lose access.
    pub fn new_token(&mut self) {
        self.token = openecraft_ui::io::random_token();
        let _ = assistant_keys::save_endpoint_token(&self.token);
        self.endpoint = None;
        // Started again with the new token, also after a start that failed.
        self.endpoint_error = None;
        // Changes asked for with the old token do not run either.
        self.refuse_external();
    }

    /// Refuses the changes agents of the endpoint asked for that still wait for the
    /// user: the endpoint stopped or its token changed.
    pub fn refuse_external(&mut self) {
        for e in self.external.drain(..) {
            let id = e.incoming.message.get("id").cloned().unwrap_or_default();
            e.incoming.answer(Some(openecraft_assistant::mcp::error(id, -32000, "the editor stopped its MCP endpoint")));
        }
    }

    /// Starts or stops the endpoint as the settings say (desktop only).
    pub fn follow_endpoint(&mut self, ctx: &egui::Context) {
        let wanted = self.settings.endpoint && openecraft_ui::io::has_file_system() && !self.token.is_empty();
        let port_changed = self.endpoint.as_ref().is_some_and(|e| e.port() != self.settings.port);
        if (!wanted || port_changed) && self.endpoint.take().is_some() {
            self.refuse_external();
        }
        if wanted && self.endpoint.is_none() && self.endpoint_error.is_none() {
            let c = ctx.clone();
            match Endpoint::start(self.settings.port, self.token.clone(), Arc::new(move || c.request_repaint())) {
                Ok(e) => self.endpoint = Some(e),
                Err(e) => self.endpoint_error = Some(e),
            }
        }
    }

    /// The chats of the project with the key `key` (its file): loaded when it changed.
    pub fn follow_project(&mut self, ctx: &egui::Context, key: &str) {
        // A request under way finishes first.
        if self.chats_of.as_deref() == Some(key) || (self.chats_of.is_some() && self.agent.busy()) {
            while let Some((k, value)) = self.store.poll() {
                if Some(k.as_str()) == self.chats_of.as_deref().map(chats_key).as_deref() {
                    self.chats = value.and_then(|v| serde_json::from_slice(&v).ok()).unwrap_or_default();
                    if std::mem::take(&mut self.carry) {
                        self.chat = None;
                        self.keep_chat();
                    }
                }
            }
            return;
        }
        self.carry = self.chats_of.as_deref() == Some(UNSAVED) && !self.agent.messages.is_empty();
        self.chats_of = Some(key.to_string());
        self.chats.clear();
        if !self.carry {
            self.new_chat();
        }
        self.store.load(ctx, &chats_key(key));
    }

    pub fn new_chat(&mut self) {
        self.agent = Agent::new(self.settings.mode);
        self.chat = None;
        self.checkpoints.clear();
    }

    pub fn open_chat(&mut self, id: u64) {
        if let Some(c) = self.chats.iter().find(|c| c.id == id) {
            self.agent = Agent::with_messages(c.messages.clone(), self.settings.mode);
            self.agent.session = c.session.clone();
            self.chat = Some(id);
            self.checkpoints.clear();
        }
    }

    pub fn delete_chat(&mut self, id: u64) {
        self.chats.retain(|c| c.id != id);
        if self.chat == Some(id) {
            self.new_chat();
        }
        self.save_chats();
    }

    /// Keeps the current chat with the project.
    pub fn keep_chat(&mut self) {
        if self.agent.messages.is_empty() {
            return;
        }
        let title: String = self.agent.messages.iter().find(|m| m.is_request()).map(|m| m.text()).unwrap_or_default().chars().take(60).collect();
        let id = *self.chat.get_or_insert_with(|| self.chats.iter().map(|c| c.id).max().unwrap_or(0) + 1);
        let chat = Chat { id, title, when: openecraft_ui::io::now_text(), messages: self.agent.messages.clone(), session: self.agent.session.clone() };
        self.chats.retain(|c| c.id != id);
        self.chats.insert(0, chat);
        self.chats.truncate(CHATS);
        self.save_chats();
    }

    fn save_chats(&self) {
        if let Some(key) = &self.chats_of {
            self.store.store(&chats_key(key), serde_json::to_vec(&self.chats).unwrap_or_default());
        }
    }
}

/// Answers a call of an agent with an error result the agent reads, of the kind `kind` (`refused` where it may
/// not change the project or the user did not allow it, `cancelled` where the user stopped the request).
pub fn refuse(incoming: Incoming, kind: openecraft_api::ErrorKind, text: &str) {
    let id = incoming.message.get("id").cloned().unwrap_or(serde_json::Value::Null);
    let refused = serde_json::json!({ "jsonrpc": "2.0", "id": id, "result": openecraft_assistant::mcp::error_result(kind, text) });
    incoming.answer(Some(refused));
}

fn chats_key(project: &str) -> String {
    format!("assistant-chats-{}", &openecraft_client::update::sha256(project.as_bytes())[..16])
}

fn request(r: HttpRequest) -> ehttp::Request {
    let mut req = match r.method {
        Method::Get => ehttp::Request::get(&r.url),
        Method::Post => ehttp::Request::post(&r.url, r.body),
    };
    for (k, v) in r.headers {
        req.headers.insert(k, v);
    }
    // Long answers of the model stream for minutes.
    req.timeout = None;
    req
}

#[cfg(test)]
mod tests;
