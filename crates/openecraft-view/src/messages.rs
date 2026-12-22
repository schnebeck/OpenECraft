//! The rows of the views of the messages of the project check (root `issue`, the Messages pane)
//! and of the comments of the review (root `comment`, the Review pane), with the texts they show
//! and are found by: made once per check run or change, read without the interpreter.

use openecraft_core::format_lang::Value;
use openecraft_core::issue::Issue;
use openecraft_core::model::Project;
use openecraft_core::review::Status;
use openecraft_core::structure;
use std::collections::HashMap;

/// A message of the project check with the texts of its row.
#[derive(Clone, Debug, PartialEq)]
pub struct IssueRow {
    pub issue: Issue,
    /// The full name of the page of its target; empty without one.
    pub page: String,
    /// The tag of the symbol of its target.
    pub object: String,
    /// The title of the check that found it; its name when the check has none, its code when the
    /// title is empty.
    pub check: String,
    /// The category the check scheme in use gives its check; empty: none.
    pub category: String,
}

/// The names a view of messages reads: severity (`error`, `warning`, `info`), title of the check,
/// message, code, page, object, category and whether it is accepted.
pub const ISSUE_NAMES: [&str; 8] = ["issue.severity", "issue.check", "issue.message", "issue.code", "issue.page", "issue.object", "issue.category", "issue.accepted"];

impl IssueRow {
    /// The value of one of [`ISSUE_NAMES`].
    pub(crate) fn value(&self, text: &str) -> Option<Value> {
        let [severity, check, message, code, page, object, category, accepted] = ISSUE_NAMES;
        Some(Value::Text(match text.trim() {
            t if t == severity => self.issue.severity.key().to_string(),
            t if t == check => self.check.clone(),
            t if t == message => self.issue.message(),
            t if t == code => self.issue.code(),
            t if t == page => self.page.clone(),
            t if t == object => self.object.clone(),
            t if t == category => self.category.clone(),
            t if t == accepted => return Some(Value::Bool(self.issue.accepted)),
            _ => return None,
        }))
    }
}

/// The rows of `issues` of `prj` in their order; `checks` gives the titles of the checks by name.
pub fn issue_rows(prj: &Project, issues: &[Issue], checks: &HashMap<String, String>) -> Vec<IssueRow> {
    issues
        .iter()
        .map(|i| {
            let (page, object) = match i.target {
                Some((p, id)) => {
                    let page = prj.pages.get(p);
                    (page.map(structure::page_full_name).unwrap_or_default(), page.and_then(|pg| pg.symbols.iter().find(|s| s.id == id)).map(|s| s.tag.clone()).unwrap_or_default())
                }
                None => (String::new(), String::new()),
            };
            let check = checks.get(&i.check).cloned().unwrap_or_else(|| i.check.clone());
            let check = if check.is_empty() { i.code() } else { check };
            IssueRow { issue: i.clone(), page, object, check, category: prj.check_settings.category(&i.check).to_string() }
        })
        .collect()
}

/// A comment of the review with the texts of its row.
#[derive(Clone, Debug, PartialEq)]
pub struct CommentRow {
    pub id: u64,
    /// Its place in `Review::comments`, deleted ones counted.
    pub row: usize,
    /// Counted from 1 among the comments not deleted.
    pub number: usize,
    /// The index of its page; none for a comment on the whole project.
    pub page: Option<usize>,
    /// The full name of its page.
    pub page_name: String,
    pub status: Status,
    pub author: String,
    pub date: String,
    pub text: String,
}

/// The names a view of comments reads: number, status (`open`, `in_progress`, `resolved`,
/// `rejected`), page, author, date, text and whether it is done (resolved or rejected).
pub const COMMENT_NAMES: [&str; 7] = ["comment.number", "comment.status", "comment.page", "comment.author", "comment.date", "comment.text", "comment.done"];

impl CommentRow {
    /// The value of one of [`COMMENT_NAMES`].
    pub(crate) fn value(&self, text: &str) -> Option<Value> {
        let [number, status, page, author, date, comment, done] = COMMENT_NAMES;
        Some(Value::Text(match text.trim() {
            t if t == number => return Some(Value::Num(self.number as f64)),
            t if t == status => status_key(self.status).to_string(),
            t if t == page => self.page_name.clone(),
            t if t == author => self.author.clone(),
            t if t == date => self.date.clone(),
            t if t == comment => self.text.clone(),
            t if t == done => return Some(Value::Bool(self.status.is_done())),
            _ => return None,
        }))
    }

    /// The first line of its text.
    pub fn first_line(&self) -> &str {
        self.text.lines().next().unwrap_or("")
    }

    /// The title of its row: `#3 • open 1 · Ann: Check the fuse`, the status in the language of
    /// the moment.
    pub fn title(&self) -> String {
        format!("#{} • {} {} · {}: {}", self.number, self.status.title(), self.page_name, self.author, self.first_line())
    }
}

/// The stored name of a status.
fn status_key(s: Status) -> &'static str {
    match s {
        Status::Open => "open",
        Status::InProgress => "in_progress",
        Status::Resolved => "resolved",
        Status::Rejected => "rejected",
    }
}

/// The comments of `prj` that are not deleted, in their order.
pub fn comment_rows(prj: &Project) -> Vec<CommentRow> {
    let pages: HashMap<u64, usize> = prj.pages.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
    prj.review
        .comments
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.deleted)
        .enumerate()
        .map(|(n, (row, c))| {
            let page = pages.get(&c.page).copied();
            CommentRow {
                id: c.id,
                row,
                number: n + 1,
                page,
                page_name: page.map(|i| structure::page_full_name(&prj.pages[i])).unwrap_or_default(),
                status: c.status,
                author: c.author.clone(),
                date: c.date.clone(),
                text: c.text.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
