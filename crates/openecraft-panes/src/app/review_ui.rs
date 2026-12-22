//! Review: comments with status and replies, redline / greenline markup (the
//! "Review" tab of the navigator and the review tools of the toolbar). The list of comments comes
//! from the shipped view `comments` (roadmap 2.41 PR 8, [`CommentsView`]).

use super::edit_copy;
use crate::session::Session;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::geom::P;
use openecraft_core::review::{self, Hit, Markup, Pen, Record, Reply, Review, Status};
use openecraft_api::Plugins;
use openecraft_i18n::tr;
use openecraft_view::{CommentRow, ViewParams};
use egui::Color32;

#[derive(Default)]
pub struct ReviewUi {
    pub selected: Option<Hit>,
    /// List the comments of all pages, not only of the current one.
    pub all_pages: bool,
    /// Also list resolved and rejected comments.
    pub show_done: bool,
    pub pen: Pen,
    /// The reply typed so far and the comment it is typed for: shown and sent only for that one.
    pub reply: String,
    pub reply_for: Option<Target>,
    /// The row of the selected comment as listed, with its id (old files may repeat an id).
    comment_row: Option<(u64, usize)>,
    /// Text of the next text markup.
    pub markup_text: String,
    pub comments: CommentsView,
}

/// The shipped view the list of comments shows.
pub const VIEW: &str = "comments";

/// The comments of the shipped view `comments`, made by the session once per change of the
/// project ([`Session::view`]); the switches of the pane are applied when it is drawn
/// ([`ReviewUi::shown_comments`]).
#[derive(Default)]
pub struct CommentsView {
    /// Drawn since the last [`ReviewUi::update`]: a hidden pane asks for nothing.
    shown: bool,
    /// The generation of the project the comments were asked for in; none while hidden.
    asked: Option<u64>,
    rows: Vec<CommentRow>,
    pub error: Option<String>,
}

impl ReviewUi {
    /// Brings the comments up to date, if the pane was drawn since the last call; before the panes
    /// are drawn, while the index is in the session.
    pub fn update(&mut self, session: &mut Session, plugins: &Plugins) {
        let v = &mut self.comments;
        if !std::mem::take(&mut v.shown) {
            v.asked = None;
            return;
        }
        if v.asked == Some(session.prj.generation()) {
            return;
        }
        v.asked = Some(session.prj.generation());
        match session.view(plugins, VIEW, &ViewParams::default()) {
            Ok((tree, rows)) => {
                v.rows = tree.rows.iter().filter_map(|&i| rows.rows[i].comment().cloned()).collect();
                v.error = None;
            }
            Err(e) => {
                v.rows.clear();
                v.error = Some(e);
            }
        }
    }

    /// Whether the comments are those of the project of the moment: if not, the pane asks for
    /// another frame.
    pub fn is_current(&self, session: &Session) -> bool {
        self.comments.asked == Some(session.prj.generation())
    }

    /// The comments the switches keep: those of the page `page` unless all pages are listed, done
    /// ones only when asked for or selected (`selected`). Marks the pane drawn.
    pub fn shown_comments(&mut self, page: usize, selected: Option<Target>) -> Vec<&CommentRow> {
        self.comments.shown = true;
        let keep = |c: &&CommentRow| (self.all_pages || c.page == Some(page)) && (self.show_done || !c.status.is_done() || selected == Some(Target::Comment { id: c.id, row: c.row }));
        self.comments.rows.iter().filter(keep).collect()
    }

    /// Selects what the canvas or the requests pane hit.
    pub fn select(&mut self, hit: Option<Hit>) {
        self.selected = hit;
        self.comment_row = None;
    }

    /// Forgets the selection and the typed reply: another project came into the window.
    pub fn forget_project(&mut self) {
        self.select(None);
        self.reply.clear();
        self.reply_for = None;
    }

    /// Selects the comment in the row `row` of the stored list.
    pub fn select_comment(&mut self, id: u64, row: usize) {
        self.selected = Some(Hit::Comment(id));
        self.comment_row = Some((id, row));
    }

    /// The selected comment: the row it was listed in when it still holds it, else the first live one of its id.
    pub fn selected_comment(&self, review: &Review) -> Option<Target> {
        let Some(Hit::Comment(id)) = self.selected else { return None };
        match self.comment_row.filter(|&(i, row)| i == id && review.comments.get(row).is_some_and(|c| c.id == id && !c.deleted)) {
            Some((_, row)) => Some(Target::Comment { id, row }),
            None => Target::comment(review, id),
        }
    }
}

pub fn status_color(s: Status) -> Color32 {
    match s {
        Status::Open => crate::style::lock(),
        Status::InProgress => crate::style::info(),
        Status::Resolved => crate::style::ok(),
        Status::Rejected => crate::style::neutral(),
    }
}

pub fn pen_color(pen: Pen) -> Color32 {
    match pen {
        Pen::Red => Color32::from_rgb(220, 40, 40),
        Pen::Green => Color32::from_rgb(30, 160, 70),
    }
}

/// A comment or a markup of the stored lists: the id and the row the pane read it from, so that an old file that
/// repeats an id is addressed exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Comment { id: u64, row: usize },
    Markup { id: u64, row: usize },
}

impl Target {
    /// The target of the comment `id` as the pane shows it: the first one that is not deleted.
    pub fn comment(review: &Review, id: u64) -> Option<Target> {
        review.comments.iter().position(|c| c.id == id && !c.deleted).map(|row| Target::Comment { id, row })
    }
}

/// A click in the Review pane or on the page with a review tool, one undo step ([`review_step`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// A new comment on the page at the position, by the user on the date.
    AddComment { page: u64, at: P, user: String, date: String },
    /// A new markup (its id comes with the step).
    AddMarkup(Markup),
    /// Marks the markup as taken into the drawing, or not.
    MarkupDone(Target, bool),
    DeleteMarkup(Target),
    Status(Target, Status),
    /// The change request of the comment (0: none).
    Request(Target, u64),
    /// A reply to the comment, by the user on the date.
    Reply { target: Target, user: String, date: String, text: String },
    DeleteComment(Target),
}

/// Why a step or an edit of a comment or markup that is no longer there is refused.
pub fn gone() -> String {
    tr("The comment or markup is no longer in the project").to_string()
}

/// Runs the click `step` as one undo step (an edit still open, a text typed, is committed first); gives the hit of what
/// it added. The comment or markup it changes is addressed by its id and row as stored; when it is gone nothing changes
/// and the error is given. No plugin command covers these: they are steps of the pane.
pub fn review_step(session: &mut Session, step: Step) -> Result<Option<Hit>, String> {
    let mut added = None;
    match step {
        Step::AddComment { page, at, user, date } => edit_copy(session, "add_comment", |prj| {
            added = Some(Hit::Comment(review::add_comment(prj, page, at, &user, &date, "")));
            Ok(())
        }),
        Step::AddMarkup(markup) => edit_copy(session, "add_markup", |prj| {
            added = Some(Hit::Markup(review::add_markup(prj, markup)));
            Ok(())
        }),
        Step::MarkupDone(target, done) => change_markup(session, target, "set_markup_done", |m| m.done = done),
        Step::DeleteMarkup(target) => change_markup(session, target, "delete_markup", |m| m.deleted = true),
        Step::Status(target, status) => change_comment(session, target, "set_comment_status", |c| c.status = status),
        Step::Request(target, request) => change_comment(session, target, "set_comment_request", |c| c.request = request),
        Step::Reply { target, user, date, text } => change_comment(session, target, "reply_to_comment", |c| c.replies.push(Reply { author: user, date, text: text.trim().to_string() })),
        Step::DeleteComment(target) => change_comment(session, target, "delete_comment", |c| c.deleted = true),
    }?;
    Ok(added)
}

fn change_comment(session: &mut Session, target: Target, command: &str, f: impl FnOnce(&mut review::Comment)) -> Result<(), String> {
    edit_copy(session, command, |prj| {
        let Target::Comment { id, row } = target else { return Err(gone()) };
        let c = prj.review.comments.get_mut(row).filter(|c| c.id == id && !c.deleted).ok_or_else(gone)?;
        f(c);
        c.bump();
        Ok(())
    })
}

fn change_markup(session: &mut Session, target: Target, command: &str, f: impl FnOnce(&mut Markup)) -> Result<(), String> {
    edit_copy(session, command, |prj| {
        let Target::Markup { id, row } = target else { return Err(gone()) };
        let m = prj.review.markups.get_mut(row).filter(|m| m.id == id && !m.deleted).ok_or_else(gone)?;
        f(m);
        m.bump();
        Ok(())
    })
}

/// The text of a comment or of a text markup as typed so far: an edit that stays open while the user types, one undo
/// step at the commit after the gesture. Does nothing when the text is the stored one.
pub fn open_text(session: &mut Session, target: Target, text: &str) -> Result<(), String> {
    let mut after = session.prj.review.clone();
    let stored = match target {
        Target::Comment { id, row } => after.comments.get_mut(row).filter(|c| c.id == id && !c.deleted).map(|c| {
            let same = c.text == text;
            c.text = text.to_string();
            if !same {
                c.bump();
            }
            same
        }),
        Target::Markup { id, row } => after.markups.get_mut(row).filter(|m| m.id == id && !m.deleted).map(|m| {
            let same = m.text == text;
            m.text = text.to_string();
            if !same {
                m.bump();
            }
            same
        }),
    };
    match stored {
        None => Err(gone()),
        Some(true) => Ok(()),
        Some(false) => {
            // Made from the project's own field: the op fits.
            let op = TypedOp::set_field(FieldValue::review(session.prj.review.clone()), FieldValue::review(after));
            session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
        }
    }
}
