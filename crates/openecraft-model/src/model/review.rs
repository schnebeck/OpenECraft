//! Data of `crate::review` that the project file holds (see `docs/architecture.md`).

use crate::geom::P;
use super::is_zero;
use serde::{Deserialize, Serialize};
use openecraft_i18n::tr;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Review {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markups: Vec<Markup>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub approvals: Vec<Approval>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requests: Vec<ChangeRequest>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Comment {
    pub id: u64,
    pub rev: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// Page id; 0 = the whole project.
    pub page: u64,
    /// Position of the marker on the page.
    pub pos: P,
    pub author: String,
    pub date: String,
    pub text: String,
    pub status: Status,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replies: Vec<Reply>,
    /// Change request the comment belongs to (0 = none).
    #[serde(skip_serializing_if = "is_zero")]
    pub request: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reply {
    pub author: String,
    pub date: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Open,
    InProgress,
    Resolved,
    Rejected,
}

/// Decision of a user on a revision submitted for review.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Approval {
    pub id: u64,
    pub rev: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// Revision name.
    pub revision: String,
    /// Review round of the revision (approvals of earlier rounds are void).
    pub round: u32,
    pub user: String,
    pub date: String,
    pub approved: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Markup {
    pub id: u64,
    pub rev: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    pub page: u64,
    pub kind: MarkupKind,
    pub pen: Pen,
    pub a: P,
    pub b: P,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    pub author: String,
    pub date: String,
    /// Taken into the drawing: drawn faded.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}

/// Red: something to change; green: changed as built / done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pen {
    #[default]
    Red,
    Green,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkupKind {
    #[default]
    Line,
    Rect,
    /// Revision cloud around the rectangle `a`..`b`.
    Cloud,
    /// Text at `a`.
    Text,
}

/// A change request (ECR) from inside or outside the project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChangeRequest {
    pub id: u64,
    pub rev: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// Number, e.g. "CR-001" or the number of the external system.
    pub number: String,
    pub title: String,
    pub description: String,
    pub requester: String,
    /// System or organisation the request comes from.
    pub origin: String,
    pub date: String,
    pub priority: Priority,
    pub status: RequestStatus,
    /// Affected pages (ids).
    pub pages: Vec<u64>,
    /// Affected devices (tags).
    pub devices: Vec<super::device_ref::DeviceText>,
    /// Revision that implements the request.
    pub revision: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestStatus {
    #[default]
    New,
    Accepted,
    InWork,
    Implemented,
    Rejected,
    Closed,
}

/// Whether two positions are the same, a coordinate that is not a number too (`==` never finds it equal to itself).
fn same_point(a: P, b: P) -> bool {
    let same = |a: f32, b: f32| a == b || (a.is_nan() && b.is_nan());
    same(a.x, b.x) && same(a.y, b.y)
}

fn same_list<T>(a: &[T], b: &[T], same: impl Fn(&T, &T) -> bool) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
}

impl Comment {
    /// Whether the comments are the same, a position that is not a number too.
    pub fn same(&self, other: &Comment) -> bool {
        same_point(self.pos, other.pos) && Comment { pos: P::default(), ..self.clone() } == Comment { pos: P::default(), ..other.clone() }
    }
}

impl Markup {
    /// Whether the markups are the same, a position that is not a number too.
    pub fn same(&self, other: &Markup) -> bool {
        same_point(self.a, other.a) && same_point(self.b, other.b) && Markup { a: P::default(), b: P::default(), ..self.clone() } == Markup { a: P::default(), b: P::default(), ..other.clone() }
    }
}

impl Review {
    /// Whether `self` and `other` hold the same review, a position that is not a number too (`==` never finds such a
    /// review equal to itself; the PDF import and old files can hold one).
    pub fn same(&self, other: &Review) -> bool {
        self == other
            || (self.approvals == other.approvals
                && self.requests == other.requests
                && same_list(&self.comments, &other.comments, Comment::same)
                && same_list(&self.markups, &other.markups, Markup::same))
    }

    pub fn is_empty(&self) -> bool {
        self.comments.is_empty() && self.markups.is_empty() && self.approvals.is_empty() && self.requests.is_empty()
    }

    pub fn comment(&self, id: u64) -> Option<&Comment> {
        self.comments.iter().find(|c| c.id == id && !c.deleted)
    }

    pub fn comment_mut(&mut self, id: u64) -> Option<&mut Comment> {
        self.comments.iter_mut().find(|c| c.id == id && !c.deleted)
    }

    pub fn request(&self, id: u64) -> Option<&ChangeRequest> {
        self.requests.iter().find(|c| c.id == id && !c.deleted)
    }

    /// Comments that are not deleted.
    pub fn live_comments(&self) -> impl Iterator<Item = &Comment> {
        self.comments.iter().filter(|c| !c.deleted)
    }

    pub fn live_markups(&self) -> impl Iterator<Item = &Markup> {
        self.markups.iter().filter(|m| !m.deleted)
    }

    pub fn live_requests(&self) -> impl Iterator<Item = &ChangeRequest> {
        self.requests.iter().filter(|r| !r.deleted)
    }

    /// Number of a comment as shown on the page (1-based, in creation order).
    pub fn comment_number(&self, id: u64) -> usize {
        self.live_comments().position(|c| c.id == id).map(|i| i + 1).unwrap_or(0)
    }
}

impl RequestStatus {
    pub const ALL: [RequestStatus; 6] =
        [RequestStatus::New, RequestStatus::Accepted, RequestStatus::InWork, RequestStatus::Implemented, RequestStatus::Rejected, RequestStatus::Closed];

    pub fn title(self) -> &'static str {
        match self {
            RequestStatus::New => tr("new"),
            RequestStatus::Accepted => tr("accepted"),
            RequestStatus::InWork => tr("in work"),
            RequestStatus::Implemented => tr("implemented"),
            RequestStatus::Rejected => tr("rejected"),
            RequestStatus::Closed => tr("closed"),
        }
    }

    /// Name in exchange files.
    pub fn key(self) -> &'static str {
        match self {
            RequestStatus::New => "new",
            RequestStatus::Accepted => "accepted",
            RequestStatus::InWork => "in_work",
            RequestStatus::Implemented => "implemented",
            RequestStatus::Rejected => "rejected",
            RequestStatus::Closed => "closed",
        }
    }

    pub fn from_key(s: &str) -> Option<RequestStatus> {
        let s = s.trim().to_lowercase().replace([' ', '-'], "_");
        RequestStatus::ALL.into_iter().find(|r| r.key() == s)
    }

    pub fn is_done(self) -> bool {
        matches!(self, RequestStatus::Rejected | RequestStatus::Closed)
    }
}

impl Priority {
    pub const ALL: [Priority; 3] = [Priority::Low, Priority::Normal, Priority::High];

    pub fn title(self) -> &'static str {
        match self {
            Priority::Low => tr("low"),
            Priority::Normal => tr("normal"),
            Priority::High => tr("high"),
        }
    }

    /// Name in exchange files.
    pub fn key(self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Normal => "normal",
            Priority::High => "high",
        }
    }
}

impl MarkupKind {
    pub const ALL: [MarkupKind; 4] = [MarkupKind::Line, MarkupKind::Rect, MarkupKind::Cloud, MarkupKind::Text];

    pub fn title(self) -> &'static str {
        match self {
            MarkupKind::Line => tr("Line"),
            MarkupKind::Rect => tr("Rectangle"),
            MarkupKind::Cloud => tr("Cloud"),
            MarkupKind::Text => tr("Text"),
        }
    }
}

impl Pen {
    pub fn title(self) -> &'static str {
        match self {
            Pen::Red => tr("Redline"),
            Pen::Green => tr("Greenline"),
        }
    }
}

impl Status {
    pub const ALL: [Status; 4] = [Status::Open, Status::InProgress, Status::Resolved, Status::Rejected];

    pub fn title(self) -> &'static str {
        match self {
            Status::Open => tr("open"),
            Status::InProgress => tr("in progress"),
            Status::Resolved => tr("resolved"),
            Status::Rejected => tr("rejected"),
        }
    }

    pub fn is_done(self) -> bool {
        matches!(self, Status::Resolved | Status::Rejected)
    }
}
