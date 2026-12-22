//! The Messages pane (the messages of the project check as a sortable table with
//! filters, accepting, levels) and the check settings (checks switched off, changed
//! levels, accepted messages), the check scheme in use and the messages grouped by the category
//! the scheme gives their check. The messages come from the shipped view `messages` (roadmap 2.41
//! PR 8, [`MessagesView`]).

use openecraft_i18n::tr;
use super::{edit_copy, plugins_ui};
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::issue::{Issue, Severity};
use openecraft_core::model::checks::{CheckSettings, Level};
use openecraft_core::model::natural_cmp;
use openecraft_view::{IssueRow, TreeNode, ViewParams};
use serde_json::json;

pub struct CheckUi {
    pub show_settings: bool,
    pub errors: bool,
    pub warnings: bool,
    pub notes: bool,
    pub accepted: bool,
    pub current_page: bool,
    pub filter: String,
    /// Column sorted by and descending.
    pub sort: (usize, bool),
    /// The reason typed for accepting a message (its context menu).
    pub reason: String,
    pub view: MessagesView,
}

impl Default for CheckUi {
    fn default() -> Self {
        CheckUi { show_settings: false, errors: true, warnings: true, notes: true, accepted: false, current_page: false, filter: String::new(), sort: (0, false), reason: String::new(), view: MessagesView::default() }
    }
}

impl CheckUi {
    /// Brings the messages up to date with the filter typed, if the pane was drawn since the last
    /// call; before the panes are drawn, while the index is in the session.
    pub fn update(&mut self, session: &mut Session, plugins: &Plugins) {
        self.view.update(session, plugins, &self.filter);
    }

    /// Whether the messages were asked for with the project and the filter of the moment: if not,
    /// the pane asks for another frame.
    pub fn is_current(&self, session: &Session) -> bool {
        self.view.asked.as_ref().is_some_and(|(generation, filter)| *generation == session.prj.generation() && *filter == self.filter)
    }

    /// The messages the switches of the pane keep, by category, each group sorted by the column
    /// chosen; `page`: the page shown. Marks the pane drawn.
    pub fn shown(&mut self, page: usize) -> Vec<(&str, Vec<&IssueRow>)> {
        self.view.shown = true;
        let kept = |i: &&IssueRow| {
            let severity = match i.issue.severity {
                Severity::Error => self.errors,
                Severity::Warning => self.warnings,
                Severity::Info => self.notes,
            };
            severity && (self.accepted || !i.issue.accepted) && (!self.current_page || i.issue.target.is_some_and(|t| t.0 == page))
        };
        let mut groups: Vec<(&str, Vec<&IssueRow>)> = self.view.groups.iter().map(|(c, rows)| (c.as_str(), rows.iter().filter(kept).collect())).filter(|g: &(&str, Vec<&IssueRow>)| !g.1.is_empty()).collect();
        for (_, rows) in &mut groups {
            sort_messages(rows, self.sort);
        }
        groups
    }
}

/// The shipped view the Messages pane lists.
pub const VIEW: &str = "messages";

/// The messages of the shipped view `messages`, grouped by the category of their check and found
/// by the text typed. The session makes its rows once per check run, change of the project or
/// language ([`Session::view`]); the switches of the pane and the column sorted by are applied when
/// it is drawn ([`CheckUi::shown`]).
#[derive(Default)]
pub struct MessagesView {
    /// Drawn since the last [`MessagesView::update`]: a hidden pane asks for nothing.
    shown: bool,
    /// The generation of the project and the filter of the last update; none while hidden.
    asked: Option<(u64, String)>,
    /// The categories (empty: none) with their messages, in the order of the view.
    groups: Vec<(String, Vec<IssueRow>)>,
    pub error: Option<String>,
}

impl MessagesView {
    fn update(&mut self, session: &mut Session, plugins: &Plugins, filter: &str) {
        if !std::mem::take(&mut self.shown) {
            self.asked = None;
            return;
        }
        // Asked in every frame drawn: the session makes the rows again only when the messages, the
        // project or the language changed, a check run of a part changes no generation.
        self.asked = Some((session.prj.generation(), filter.to_string()));
        let params = ViewParams { inputs: [("text".to_string(), filter.to_string())].into(), ..Default::default() };
        match session.view(plugins, VIEW, &params) {
            Ok((tree, rows)) => {
                let messages = |node: &TreeNode| {
                    let mut at = Vec::new();
                    rows_of(node, &mut at);
                    at.into_iter().filter_map(|i| rows.rows[i].issue().cloned()).collect::<Vec<_>>()
                };
                let mut groups = vec![(String::new(), tree.rows.iter().filter_map(|&i| rows.rows[i].issue().cloned()).collect::<Vec<_>>())];
                groups.extend(tree.children.iter().map(|c| (c.id().to_string(), messages(c))));
                groups.retain(|g| !g.1.is_empty());
                self.groups = groups;
                self.error = None;
            }
            Err(e) => {
                self.groups.clear();
                self.error = Some(e);
            }
        }
    }
}

/// The rows of `node` and the groups below it, in their order.
fn rows_of(node: &TreeNode, out: &mut Vec<usize>) {
    out.extend(&node.rows);
    node.children.iter().for_each(|c| rows_of(c, out));
}

/// Sorts the messages of a group by the column `sort.0` of the pane (0: severity, 1 or 5: check,
/// 2: message, 3: page, 4: object), descending when `sort.1`; equal ones keep their order.
pub fn sort_messages(rows: &mut [&IssueRow], sort: (usize, bool)) {
    rows.sort_by(|a, b| {
        let o = match sort.0 {
            1 | 5 => a.check.cmp(&b.check).then_with(|| a.issue.code().cmp(&b.issue.code())),
            2 => a.issue.message().cmp(&b.issue.message()),
            3 => natural_cmp(&a.page, &b.page),
            4 => natural_cmp(&a.object, &b.object),
            _ => (a.issue.severity as u8).cmp(&(b.issue.severity as u8)),
        };
        if sort.1 {
            o.reverse()
        } else {
            o
        }
    });
}

pub fn level_title(l: Level) -> &'static str {
    match l {
        Level::Error => tr("Error"),
        Level::Warning => tr("Warning"),
        Level::Info => tr("Note"),
        Level::Off => tr("Off"),
    }
}

pub enum Action {
    Jump(usize, u64),
    /// A message of the panel layout checks: the layout view comes to the front.
    ShowLayout,
    /// Accepts the message (`true`, with a reason) or takes the acceptance back: the user and the date come when it is handled.
    Accept(Issue, bool, String),
    /// A change of the check settings: one undo step ([`check_step`]).
    Edit(Step),
    /// The AI assistant explains the message.
    Ask(Issue),
}

/// A click of the Messages pane or the check settings that changes the project.
pub enum Step {
    /// Accepts the message (`true`) or takes the acceptance back, by the user on the date, with a reason (`note`).
    Accept { issue: Issue, on: bool, note: String, user: String, date: String },
    /// Takes the acceptance with the stored id back (the list of accepted messages), whatever the id is.
    Unaccept(String),
    /// Takes the changed level with the stored code back (the list of changed levels), whatever the code is.
    RemoveLevel(String),
    /// The level of a kind of message (its code); `None`: as the check defines it.
    Level(String, Option<Level>),
    /// Switches the check of the name on or off.
    Check(String, bool),
    /// Takes the acceptance of the messages (by fingerprint) back, as the check no longer reports them.
    RemoveStale(Vec<String>),
    /// Takes the checks switched off and the message levels of a check scheme file (its text).
    ApplyScheme(String),
    /// Lets the project use the check scheme of the name; empty: none.
    UseScheme(String),
    /// Accepted messages come back when their text changes (`true`) or stay accepted.
    ReopenChanged(bool),
    /// Runs the quick fix of a message: the command of the plugins with its arguments.
    Fix(String, serde_json::Value),
}

/// What the hover of a message tells about its acceptance: who accepted it when and why, or that it was accepted
/// before it said what it says now (`CheckSettings::reopen_changed`, #1150); none for a message never accepted.
pub fn acceptance_text(settings: &CheckSettings, issue: &Issue) -> Option<String> {
    use openecraft_i18n::tr_fmt;
    let a = openecraft_core::checks::acceptance(settings, issue)?;
    let who = match (a.user.trim(), a.date.trim()) {
        ("", "") => tr("Accepted as checked").to_string(),
        (user, "") => tr_fmt!("Accepted as checked by {}", user),
        ("", date) => tr_fmt!("Accepted as checked on {}", date),
        (user, date) => tr_fmt!("Accepted as checked by {} on {}", user, date),
    };
    let mut text = if a.note.trim().is_empty() { who } else { tr_fmt!("{}: {}", who, a.note.trim()) };
    if !issue.accepted {
        text = tr_fmt!("{}. The message has changed since; it said: {}", text, a.message);
    }
    Some(text)
}

/// The names of the check schemes of the project, in their order, and the one in use (empty: none).
pub fn schemes(settings: &CheckSettings) -> (Vec<String>, String) {
    (settings.schemes.iter().map(|s| s.name.clone()).collect(), settings.active().map(|s| s.name.clone()).unwrap_or_default())
}

/// The settings `after` (the project's, with a note typed) instead of the project's, as an edit that stays open while the
/// user types: one undo step at the commit after the gesture.
pub fn open_check_settings(session: &mut Session, after: CheckSettings) -> Result<(), String> {
    if after == session.prj.check_settings {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::check_settings(session.prj.check_settings.clone()), FieldValue::check_settings(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// The commands of the check settings plugin are there (the plugin is switched on).
pub fn commands_on(plugins: &Plugins) -> bool {
    ["accept_message", "set_message_level", "set_check", "use_check_scheme", "reopen_changed_messages"].iter().all(|c| plugins.command(c).is_some())
}

/// Why the clicks that run its commands are unavailable.
pub fn plugin_off() -> &'static str {
    tr("The plugin Check settings is switched off")
}

/// Runs the click `step` as one undo step (an edit still open, a note typed, is committed first). Accepting, the
/// message levels and switching a check on or off run the commands of the check settings plugin; with the plugin
/// switched off they give [`plugin_off`] and change nothing (the pane disables them); taking back what no check reports any more and
/// importing a check scheme have no command and are steps of the pane.
pub fn check_step(session: &mut Session, plugins: &Plugins, step: Step) -> Result<(), String> {
    let command_step = matches!(step, Step::Accept { .. } | Step::Level(..) | Step::Check(..) | Step::UseScheme(..) | Step::ReopenChanged(..));
    if command_step && !commands_on(plugins) {
        return Err(plugin_off().to_string());
    }
    match step {
        Step::Accept { issue, on, note, user, date } => {
            let args = json!({ "fingerprint": issue.finding_key(), "accept": on, "message": issue.message(), "user": user, "date": date, "note": note, "content": issue.content_key() });
            plugins_ui::run_named(session, plugins, "accept_message", args).map(|_| ())
        }
        // The stored key as it is: the commands trim and validate, and a scheme file may hold any key.
        Step::Unaccept(id) => edit_copy(session, "remove_accepted_message", |prj| {
            prj.check_settings.accepted.retain(|a| a.id != id);
            Ok(())
        }),
        Step::RemoveLevel(code) => edit_copy(session, "remove_message_level", |prj| {
            prj.check_settings.set_level(&code, None);
            Ok(())
        }),
        Step::Level(code, level) => {
            let level = level.map_or("default", Level::key);
            plugins_ui::run_named(session, plugins, "set_message_level", json!({ "code": code, "level": level })).map(|_| ())
        }
        Step::Check(name, enabled) => plugins_ui::run_named(session, plugins, "set_check", json!({ "name": name, "enabled": enabled })).map(|_| ()),
        Step::UseScheme(name) => plugins_ui::run_named(session, plugins, "use_check_scheme", json!({ "name": name })).map(|_| ()),
        Step::ReopenChanged(on) => plugins_ui::run_named(session, plugins, "reopen_changed_messages", json!({ "enabled": on })).map(|_| ()),
        Step::Fix(command, args) => plugins_ui::run_named(session, plugins, &command, args).map(|_| ()),
        Step::ApplyScheme(json) => edit_copy(session, "import_check_scheme", |prj| openecraft_core::checks::apply_scheme(prj, &json)),
        Step::RemoveStale(ids) => edit_copy(session, "remove_stale_accepted", |prj| {
            prj.check_settings.accepted.retain(|a| !ids.contains(&a.id));
            Ok(())
        }),
    }
}
