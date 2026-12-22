//! Shared projects on the project server (`openecraft-project-server`): API types,
//! request paths and the rules that let several users edit one project at a time.
//!
//! Every page and the project-wide data (page list, devices, parts, layout,
//! settings, …) are locked separately ([`Target`]). A user changes only what they
//! have locked; saving merges their locked parts into the server's project and takes
//! everything else from the server ([`merge`]). New pages belong to the project-wide
//! data until they are saved. A save that names the revision it was edited from
//! ([`SaveRequest::base_revision`]) also takes over changes of free targets (they are
//! locked for the session first) and lists the changes it leaves out ([`save_plan`],
//! [`Snapshot::ignored`]). Review records (comments, markup, approvals, change
//! requests) and the results of the inspection need no lock: they are merged record by
//! record (`review::merge`, `inspection::merge`).
//!
//! | Method | Path | |
//! | --- | --- | --- |
//! | GET | `/api/v1/info` | [`ServerInfo`] |
//! | GET | `/api/v1/legal` | the legal notice of the operator (`openecraft_parts::legal::LegalNotice`; with the web page) |
//! | GET | `/api/v1/projects` | [`ProjectSummary`] list |
//! | POST | `/api/v1/projects` | [`CreateRequest`] → [`Opened`] |
//! | GET | `/api/v1/projects/{name}` | [`Snapshot`] |
//! | PUT | `/api/v1/projects/{name}` | [`SaveRequest`] → [`Snapshot`] |
//! | POST | `/api/v1/projects/{name}/open` | [`OpenRequest`] → [`Opened`] |
//! | POST | `/api/v1/projects/{name}/status` | [`Session`] → [`Status`] (keeps the session alive) |
//! | POST | `/api/v1/projects/{name}/snapshot` | [`Session`] → [`Snapshot`] (identifies own locks; foreign session ids stay hidden) |
//! | POST | `/api/v1/projects/{name}/lock` | [`LockRequest`] → [`Status`] |
//! | POST | `/api/v1/projects/{name}/release` | [`LockRequest`] → [`Status`] |
//! | POST | `/api/v1/projects/{name}/close` | [`Session`] → [`Status`] (releases all locks) |
//! | DELETE | `/api/v1/projects/{name}` | deletes a project without sessions ([`ProjectRight::Delete`]) |
//! | GET | `/api/v1/projects/{name}/access` | [`ProjectAccess`] ([`ProjectRight::ManageAccess`]) |
//! | PUT | `/api/v1/projects/{name}/access` | [`Grant`] list → [`ProjectAccess`] |
//! | GET | `/api/v1/projects/{name}/properties` | [`ProjectProperties`] (the project info as saved, without opening the project) |
//! | PUT | `/api/v1/projects/{name}/properties` | [`PropertiesUpdate`] → [`ProjectProperties`] (changes only the project info; [`ProjectRight::EditProject`], refused while the project data is locked) |
//! | POST | `/api/v1/projects/{name}/copy` | [`CopyRequest`] → [`Opened`] (a new project from the saved state, [`copy_of`]) |
//! | GET | `/api/v1/projects/{name}/inspection?lang=de` | [`InspectionSheet`] (the inspection and test report as saved, without opening the project) |
//! | PUT | `/api/v1/projects/{name}/inspection?lang=de` | [`InspectionUpdate`] → [`InspectionSheet`] (results of one circuit or source or the data of the report, without a lock; [`ProjectRight::Review`] or an editing right) |
//! | GET | `/api/v1/projects/{name}/inspection.xlsx?lang=de` | the report as an Excel workbook |
//! | PUT | `/api/v1/projects/{name}/folder` | [`ProjectMove`] → [`FolderList`] (moves the project to a folder; [`ProjectRight::EditProject`]) |
//! | GET | `/api/v1/folders` | [`FolderList`] (the folders of the server, [`folders`]) |
//! | POST | `/api/v1/folders` | [`FolderRequest`] → [`FolderList`] (creates a folder; [`ProjectRight::Create`] on the server) |
//! | POST | `/api/v1/folders/rename` | [`FolderRename`] → [`FolderList`] (renames or moves a folder with what it holds) |
//! | POST | `/api/v1/folders/delete` | [`FolderRequest`] → [`FolderList`] (deletes a folder without projects) |
//! | POST | `/api/v1/login` | [`LoginRequest`] → [`LoginResponse`] |
//! | GET | `/api/v1/session` | [`CurrentAccount`] (signed-in user sessions only) |
//! | POST | `/api/v1/logout` | ends the session of the bearer token |
//! | GET | `/api/v1/users` | [`ProjectUser`] list (administrators) |
//! | PUT | `/api/v1/users/{name}` | [`UserUpdate`] → [`ProjectUser`] (administrators) |
//! | DELETE | `/api/v1/users/{name}` | (administrators) |
//! | GET | `/api/v1/access` | `Settings` of [`ProjectRight`] (administrators) |
//! | PUT | `/api/v1/access` | `Policy` of [`ProjectRight`] (administrators) |
//!
//! With a server token, user accounts or directories every request needs
//! `Authorization: Bearer <token>`: the server token (full access) or the session
//! token of a user signed in with a local account or a directory (Active Directory,
//! LDAP). Their rights ([`ProjectRight`]) come from their built-in role
//! ([`ProjectRole`]) and the grants of the server's policy to them and their groups
//! (`openecraft_parts::access`); the scope of a grant is a project name. Errors are
//! returned as `openecraft_parts::api::ApiError` JSON.

use crate::model::{Page, Project, ProjectInfo, SymbolInst};
use openecraft_i18n::tr_const;
pub use openecraft_parts::access::{Access, Grant, Identity, Policy, Right, Settings, Subject, SERVER};
use openecraft_parts::api::encode_component;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub mod folders;
mod kept;
pub use folders::{folder_path, folders_path, valid_folder, valid_folder_name, FolderList, FolderRename, FolderRequest, ProjectMove};
pub use kept::{keep, kept_from_json, kept_to_json, restore, Kept, KeptReason, MAX_KEPT};

pub const API_PREFIX: &str = "/api/v1";
pub const DEFAULT_PORT: u16 = 8091;
/// Object ids reserved for a session when it opens a project, so that users never
/// create the same id.
pub const ID_BLOCK: u64 = 1_000_000;
/// A session without a status request for this long loses its locks.
pub const SESSION_TIMEOUT_SECS: u64 = 90;
/// How often clients send a status request.
pub const HEARTBEAT_SECS: f64 = 15.0;

/// Something a user can lock.
/// Also read capitalised (`{"Page": 3}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// Project-wide data: page list and order, devices, parts, layout, settings.
    #[serde(alias = "Project")]
    Project,
    /// Content and properties of a page (by page id).
    #[serde(alias = "Page")]
    Page(u64),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lock {
    pub target: Target,
    pub user: String,
    pub session: String,
}

/// User and session of a request.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub user: String,
    pub session: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
    pub projects: usize,
    /// The signed-in user of the request (`None`: anonymous or the server token).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<ProjectUser>,
    /// What the caller may do.
    pub access: Access<ProjectRight>,
    /// The server has a web page (`--web`).
    pub web: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectSummary {
    /// Name on the server (file name).
    pub name: String,
    /// Project name from the project info.
    pub title: String,
    pub pages: usize,
    pub revision: u64,
    /// Users working on the project.
    pub users: Vec<String>,
    /// What the caller may do with the project.
    pub rights: Vec<ProjectRight>,
    /// Who created and last changed the project; nothing from older servers.
    #[serde(flatten)]
    pub meta: ProjectMeta,
    /// The project it was copied from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copied_from: Option<CopySource>,
    /// The folder the project lies in ([`folders`]); empty at the top level and from older servers.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub folder: String,
}

/// Who created a shared project and who changed it last, as the server saw it: the
/// signed-in user (on servers without accounts the user name of the session), never
/// `ProjectInfo::creator`, which the users edit. Empty names and times of 0 are not
/// known (projects of earlier servers). Times are seconds since 1970 (UTC).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectMeta {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub created_by: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub created_at: u64,
    /// The user of the last save that changed the project (its creator before that).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub changed_by: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub changed_at: u64,
}

impl ProjectMeta {
    /// A project created by `user` at `now`.
    pub fn created(user: &str, now: u64) -> ProjectMeta {
        ProjectMeta { created_by: user.into(), created_at: now, changed_by: user.into(), changed_at: now }
    }

    /// The project was changed by `user` at `now`.
    pub fn changed(&mut self, user: &str, now: u64) {
        self.changed_by = user.into();
        self.changed_at = now;
    }
}

/// Where a copied project comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CopySource {
    pub name: String,
    /// Revision of the source that was copied.
    pub revision: u64,
}

/// The project info of a project as saved on the server, with what decides whether
/// the caller can change it now.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectProperties {
    /// Name on the server.
    pub name: String,
    pub revision: u64,
    pub info: ProjectInfo,
    /// User whose session has locked the project data: the info cannot be changed now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_by: Option<String>,
    /// What the caller may do with the project.
    pub rights: Vec<ProjectRight>,
    /// Who created and last changed the project.
    #[serde(flatten)]
    pub meta: ProjectMeta,
    /// The project it was copied from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copied_from: Option<CopySource>,
}

/// Changes the project info of a project that the caller has not opened.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PropertiesUpdate {
    /// Who changes them, where the caller is not signed in (as in [`OpenRequest`]).
    pub user: String,
    /// Revision the info was loaded at ([`ProjectProperties::revision`]): the change is
    /// refused (`412`) if the info was changed since.
    pub revision: u64,
    pub info: ProjectInfo,
}

/// The inspection and test report of a project as saved ([`crate::inspection`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectionSheet {
    pub name: String,
    pub revision: u64,
    /// What the caller may do: entering results needs [`ProjectRight::Review`],
    /// [`ProjectRight::EditPages`] or [`ProjectRight::EditProject`].
    pub rights: Vec<ProjectRight>,
    #[serde(flatten)]
    pub report: crate::inspection::Report,
}

/// Results of one circuit of the inspection, entered without opening the project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectionUpdate {
    /// Who enters them, where the caller is not signed in (as in [`OpenRequest`]).
    pub user: String,
    /// Device tag of the protective device of the circuit; empty: the values are those
    /// of `source` or (both empty) the data of the report and the visual inspection
    /// (`inspection::set_header`).
    pub circuit: String,
    /// Device tag of a power supply or transformer (`inspection::set_source`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// `rev` of the results (of the source, of the header) as loaded (0: none yet):
    /// refused (`409`) if they were changed since.
    pub rev: u64,
    /// Values by field (`inspection::Field::key`, `SourceField::key`, `HeaderField::key`,
    /// `check.<item>`); an empty value clears one.
    pub values: std::collections::BTreeMap<String, String>,
}

/// Creates a project from the saved state of another one and opens it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CopyRequest {
    /// Name of the new project on the server.
    pub name: String,
    pub user: String,
    /// Revision of the source the copy was prepared from; the copy is refused (`412`)
    /// if the source has another one now. 0: whatever is saved now.
    #[serde(skip_serializing_if = "is_zero")]
    pub revision: u64,
    /// Project info of the copy; none: that of the source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub info: Option<ProjectInfo>,
    /// Also copy the records of the source's reviews and releases ([`copy_of`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub records: bool,
}

/// HTTP status of a properties change or a copy refused because the project was
/// changed since the revision the request names.
pub const CHANGED_STATUS: u16 = 412;

/// The project a copy of `source` starts as, with the project info `info`. A copy is a
/// project of its own: without `records` it has no review records (comments, markup,
/// approvals with their signatures, change requests), released revisions or baselines
/// of the source. The approvers of the release workflow stay, like all other settings.
pub fn copy_of(source: &Project, info: Option<ProjectInfo>, records: bool) -> Project {
    let mut prj = source.clone();
    if let Some(info) = info {
        prj.info = info;
    }
    if !records {
        prj.review = Default::default();
        prj.inspection = Default::default();
        prj.revisions.clear();
    }
    prj
}

/// A free name for a copy of the project `source`: "`source` copy", then numbered.
/// `taken` are the names on the server.
pub fn copy_name(source: &str, taken: &[&str]) -> String {
    let free = |name: &str| valid_name(name) && !taken.iter().any(|t| name_key(t) == name_key(name));
    for n in 1..1000 {
        let suffix = if n == 1 { " copy".to_string() } else { format!(" copy {n}") };
        let stem: String = source.chars().take(64 - suffix.chars().count()).collect();
        let name = format!("{}{suffix}", stem.trim_end());
        if free(&name) {
            return name;
        }
    }
    String::new()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenRequest {
    pub user: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CreateRequest {
    pub name: String,
    pub user: String,
    pub project: Project,
}

/// The project as stored on the server.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub revision: u64,
    pub project: Project,
    pub locks: Vec<Lock>,
    /// Answer to a save: changes left out, because another session has locked them
    /// (see `locks`), another user changed them since the base revision or the user
    /// may not change them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<Target>,
}

/// Answer to opening a project: a new session with its id range.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opened {
    pub session: Session,
    /// First object id of the session; ids up to `first_id + ID_BLOCK` are its own.
    pub first_id: u64,
    pub snapshot: Snapshot,
    /// What the user may do with the project; empty from older servers.
    pub rights: Vec<ProjectRight>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub revision: u64,
    pub locks: Vec<Lock>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveRequest {
    pub session: Session,
    pub project: Project,
    /// Locks to release after saving.
    pub release: Vec<Target>,
    /// Server revision the project was edited from (the one last loaded). With it the
    /// server finds what the session changed ([`save_plan`]); 0 (older clients) or a
    /// revision the server no longer keeps: only what the session has locked is saved.
    #[serde(skip_serializing_if = "is_zero")]
    pub base_revision: u64,
    /// Save nothing (`409`) if a change would be left out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub strict: bool,
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

/// A session on a project as administrators see it (`GET /api/v1/sessions`): open
/// or ended. Times are seconds since 1970 (UTC).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionRecord {
    /// Number of the session, counted from the start of the server (the public part of
    /// its id; the rest is the key to it and never shown).
    pub number: u64,
    pub user: String,
    pub project: String,
    pub started: u64,
    /// Last request of the session.
    pub last_seen: u64,
    /// Saves to the server during the session.
    pub saves: u32,
    /// What the session holds locked (open sessions).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub locks: Vec<Target>,
    /// Names of the locked pages (open sessions; filled in by the server).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<SessionEnd>,
}

/// How a session ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionEnd {
    /// The project was closed.
    Closed,
    /// No request for [`SESSION_TIMEOUT_SECS`].
    Expired,
    /// The user signed out.
    SignedOut,
    /// The account was deleted.
    UserDeleted,
}

/// The open sessions and the history of ended ones, newest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionList {
    pub active: Vec<SessionRecord>,
    pub history: Vec<SessionRecord>,
    /// Ended sessions the server keeps (the oldest are dropped).
    pub kept: usize,
}

/// Why a request failed, for the state of the connection of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The server was not reached (no connection, timeout, a proxy without server).
    Unreachable,
    /// The session ended on the server (`410`: expired, or the server restarted).
    SessionEnded,
    /// The access token or the sign-in is not valid (any more) (`401`).
    SignedOut,
    /// The server answered with another error (conflict, missing right, not found, …).
    Refused,
}

impl Failure {
    /// From the HTTP status of the answer; None: no answer.
    pub fn of(status: Option<u16>) -> Failure {
        match status {
            None | Some(408 | 502 | 503 | 504) => Failure::Unreachable,
            Some(410) => Failure::SessionEnded,
            Some(401) => Failure::SignedOut,
            Some(_) => Failure::Refused,
        }
    }
}

/// A failed request: why, and the error as shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Failed {
    pub why: Failure,
    pub error: String,
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.error)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LockRequest {
    pub session: Session,
    pub targets: Vec<Target>,
}

/// What may be done on the project server. The scope of a right is the project
/// name; administering applies to the whole server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectRight {
    /// See the project in the list, open it read-only.
    View,
    /// Save review records (comments, markup, approvals) without locks.
    Review,
    /// Lock and change pages.
    EditPages,
    /// Lock and change the project-wide data (page list, devices, parts, settings).
    EditProject,
    /// Create projects (the scope is the new name).
    Create,
    Delete,
    /// Give and take rights on the project.
    ManageAccess,
    /// Manage users, roles and all grants.
    Administer,
}

impl Right for ProjectRight {
    const ALL: &'static [ProjectRight] = &[
        ProjectRight::View,
        ProjectRight::Review,
        ProjectRight::EditPages,
        ProjectRight::EditProject,
        ProjectRight::Create,
        ProjectRight::Delete,
        ProjectRight::ManageAccess,
        ProjectRight::Administer,
    ];
    const ROLES: &'static [&'static str] = &["viewer", "reviewer", "editor", "manager", "admin"];

    fn role(name: &str) -> Option<&'static [ProjectRight]> {
        ProjectRole::ALL.into_iter().find(|r| r.name().eq_ignore_ascii_case(name.trim())).map(ProjectRole::rights)
    }

    fn name(self) -> &'static str {
        match self {
            ProjectRight::View => "view",
            ProjectRight::Review => "review",
            ProjectRight::EditPages => "edit_pages",
            ProjectRight::EditProject => "edit_project",
            ProjectRight::Create => "create",
            ProjectRight::Delete => "delete",
            ProjectRight::ManageAccess => "manage_access",
            ProjectRight::Administer => "administer",
        }
    }

    fn title(self) -> &'static str {
        match self {
            ProjectRight::View => tr_const!("View projects"),
            ProjectRight::Review => tr_const!("Save reviews"),
            ProjectRight::EditPages => tr_const!("Edit pages"),
            ProjectRight::EditProject => tr_const!("Edit project data"),
            ProjectRight::Create => tr_const!("Create projects"),
            ProjectRight::Delete => tr_const!("Delete projects"),
            ProjectRight::ManageAccess => tr_const!("Manage project access"),
            ProjectRight::Administer => tr_const!("Administer the server"),
        }
    }

    fn server_wide(self) -> bool {
        self == ProjectRight::Administer
    }
}

/// Built-in roles of the project server. Ordered by permissions.
/// Also read capitalised, as the parts server writes its roles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectRole {
    /// Open projects read-only (no locks, no saving).
    #[default]
    #[serde(alias = "Viewer")]
    Viewer,
    /// Also save review records: comments, markup, approvals.
    #[serde(alias = "Reviewer")]
    Reviewer,
    /// Lock, change, save and create projects.
    #[serde(alias = "Editor")]
    Editor,
    /// Also delete projects and manage who may use them.
    #[serde(alias = "Manager")]
    Manager,
    /// Also manage the users, roles and all grants.
    #[serde(alias = "Admin")]
    Admin,
}

impl ProjectRole {
    pub const ALL: [ProjectRole; 5] = [ProjectRole::Viewer, ProjectRole::Reviewer, ProjectRole::Editor, ProjectRole::Manager, ProjectRole::Admin];

    /// English title, translated where it is shown.
    pub fn title(self) -> &'static str {
        match self {
            ProjectRole::Viewer => tr_const!("Viewer"),
            ProjectRole::Reviewer => tr_const!("Reviewer"),
            ProjectRole::Editor => tr_const!("Editor"),
            ProjectRole::Manager => tr_const!("Project manager"),
            ProjectRole::Admin => tr_const!("Administrator"),
        }
    }

    /// Name in grants and JSON.
    pub fn name(self) -> &'static str {
        match self {
            ProjectRole::Viewer => "viewer",
            ProjectRole::Reviewer => "reviewer",
            ProjectRole::Editor => "editor",
            ProjectRole::Manager => "manager",
            ProjectRole::Admin => "admin",
        }
    }

    pub fn rights(self) -> &'static [ProjectRight] {
        use ProjectRight::*;
        match self {
            ProjectRole::Viewer => &[View],
            ProjectRole::Reviewer => &[View, Review],
            ProjectRole::Editor => &[View, Review, EditPages, EditProject, Create],
            ProjectRole::Manager => &[View, Review, EditPages, EditProject, Create, Delete, ManageAccess],
            ProjectRole::Admin => ProjectRight::ALL,
        }
    }
}

impl ProjectRole {
    /// The rights per function of the role (roadmap 4.11).
    pub fn function_rights(self) -> &'static [FunctionRight] {
        use FunctionRight::*;
        match self {
            ProjectRole::Viewer | ProjectRole::Reviewer => &[Export],
            ProjectRole::Editor => &[EditLibrary, EditParts, Generate, Export],
            ProjectRole::Manager | ProjectRole::Admin => FunctionRight::ALL,
        }
    }
}

/// What a user may do in a project beyond changing its pages and data (roadmap 4.11): rights per function, given by
/// the same roles and grants as [`ProjectRight`]; a command names the one it needs (`openecraft_api::builtin::right`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FunctionRight {
    /// Symbols, macros, schemes and other library items of the project.
    EditLibrary,
    /// Parts and the parts of devices.
    EditParts,
    /// Reports, generated pages and generated devices.
    Generate,
    /// Revisions, their marking and the protection of what is released.
    Release,
    /// Exports and printing.
    Export,
}

impl Right for FunctionRight {
    const ALL: &'static [FunctionRight] = &[FunctionRight::EditLibrary, FunctionRight::EditParts, FunctionRight::Generate, FunctionRight::Release, FunctionRight::Export];
    const ROLES: &'static [&'static str] = ProjectRight::ROLES;

    fn role(name: &str) -> Option<&'static [FunctionRight]> {
        ProjectRole::ALL.into_iter().find(|r| r.name().eq_ignore_ascii_case(name.trim())).map(ProjectRole::function_rights)
    }

    fn name(self) -> &'static str {
        match self {
            FunctionRight::EditLibrary => "edit_library",
            FunctionRight::EditParts => "edit_parts",
            FunctionRight::Generate => "generate",
            FunctionRight::Release => "release",
            FunctionRight::Export => "export",
        }
    }

    fn title(self) -> &'static str {
        match self {
            FunctionRight::EditLibrary => tr_const!("Edit the library"),
            FunctionRight::EditParts => tr_const!("Edit parts"),
            FunctionRight::Generate => tr_const!("Generate"),
            FunctionRight::Release => tr_const!("Release"),
            FunctionRight::Export => tr_const!("Export"),
        }
    }

    fn server_wide(self) -> bool {
        false
    }
}

/// The rights of the user on the open project (roadmap 4.11), checked per operation by the plugin host. `None`: no
/// limit, as for a project opened from a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rights {
    pub project: Option<BTreeSet<ProjectRight>>,
    pub functions: Option<BTreeSet<FunctionRight>>,
}

impl Rights {
    /// The rights of a built-in role.
    pub fn of_role(role: ProjectRole) -> Rights {
        Rights { project: Some(role.rights().iter().copied().collect()), functions: Some(role.function_rights().iter().copied().collect()) }
    }

    /// The rights `access` gives on the project `scope`.
    pub fn of_access(project: &Access<ProjectRight>, functions: &Access<FunctionRight>, scope: &str) -> Rights {
        Rights {
            project: Some(ProjectRight::ALL.iter().copied().filter(|r| project.allows(scope, *r)).collect()),
            functions: Some(FunctionRight::ALL.iter().copied().filter(|r| functions.allows(scope, *r)).collect()),
        }
    }

    pub fn may(&self, right: ProjectRight) -> bool {
        self.project.as_ref().is_none_or(|set| set.contains(&right))
    }

    pub fn may_function(&self, right: FunctionRight) -> bool {
        self.functions.as_ref().is_none_or(|set| set.contains(&right))
    }

    /// [`Rights::may_function`] with the refusal of a missing right.
    pub fn function(&self, right: FunctionRight) -> Result<(), String> {
        if self.may_function(right) { Ok(()) } else { Err(refusal(right.title())) }
    }

    /// The rights on a shared project from what its server grants (`role`: of a server too old to tell the rights;
    /// neither: no limit). The server knows no rights per function: they follow from the project rights, as the
    /// built-in role with those has them.
    pub fn of_server(granted: &[ProjectRight], role: Option<ProjectRole>) -> Rights {
        let granted = match role {
            _ if !granted.is_empty() => granted,
            Some(role) => role.rights(),
            None => return Rights::default(),
        };
        let like = if granted.contains(&ProjectRight::ManageAccess) {
            ProjectRole::Manager
        } else if granted.contains(&ProjectRight::EditPages) || granted.contains(&ProjectRight::EditProject) {
            ProjectRole::Editor
        } else {
            ProjectRole::Viewer
        };
        Rights { project: Some(granted.iter().copied().collect()), functions: Some(like.function_rights().iter().copied().collect()) }
    }

    /// What both `self` and `other` allow.
    pub fn and(&self, other: &Rights) -> Rights {
        fn both<R: Copy + Ord>(a: &Option<BTreeSet<R>>, b: &Option<BTreeSet<R>>) -> Option<BTreeSet<R>> {
            match (a, b) {
                (Some(a), Some(b)) => Some(a & b),
                (a, b) => a.clone().or_else(|| b.clone()),
            }
        }
        Rights { project: both(&self.project, &other.project), functions: both(&self.functions, &other.functions) }
    }

    /// Whether something of the project may be changed: its pages, its data or its review records.
    pub fn may_change(&self) -> bool {
        [ProjectRight::Review, ProjectRight::EditPages, ProjectRight::EditProject].iter().any(|r| self.may(*r))
    }

    /// Why the change from `before` to `after` is not allowed: a page needs [`ProjectRight::EditPages`], everything
    /// else [`ProjectRight::EditProject`]; review records and inspection results need one of them or
    /// [`ProjectRight::Review`], as on the project server. A revision started, released, renamed or removed, the
    /// revision marking (style, since, marker), the approval workflow and the protection need
    /// [`FunctionRight::Release`], whatever did it (an open gesture too); a checkpoint is none. Coded as
    /// [`ErrorKind::Refused`].
    pub fn refused(&self, before: &Project, after: &Project) -> Option<String> {
        use crate::model::revision::State;
        fn revisions(p: &Project) -> impl Iterator<Item = (&str, bool)> {
            p.revisions.iter().filter(|r| r.state != State::Checkpoint).map(|r| (r.name.as_str(), r.state == State::Released))
        }
        let marking = |a: &Project, b: &Project| {
            let (a, b) = (&a.revision_marking, &b.revision_marking);
            a.style != b.style || a.since != b.since || a.marker != b.marker
        };
        let released = || !revisions(before).eq(revisions(after)) || marking(before, after) || before.workflow != after.workflow || before.protection != after.protection;
        if !self.may_function(FunctionRight::Release) && released() {
            return Some(refusal(FunctionRight::Release.title()));
        }
        self.project.as_ref()?;
        if !self.may_change() && (before.review != after.review || before.inspection != after.inspection) {
            return Some(refusal(ProjectRight::Review.title()));
        }
        changes(before, after)
            .into_iter()
            .map(|t| match t {
                Target::Project => ProjectRight::EditProject,
                Target::Page(_) => ProjectRight::EditPages,
            })
            .find(|r| !self.may(*r))
            .map(|r| refusal(r.title()))
    }
}

/// The refusal of an operation for a missing right (its English title).
pub fn refusal(title: &'static str) -> String {
    crate::error_kind::coded(crate::error_kind::ErrorKind::Refused, needs(title))
}

/// Which right is missing (its English title), as shown at a command that is greyed out for it.
pub fn needs(title: &'static str) -> String {
    openecraft_i18n::tr_fmt!("Needs the right {}", openecraft_i18n::tr(title))
}

/// A user of the project server (without credentials).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectUser {
    pub name: String,
    /// Built-in role on `projects`; none: only the grants of the server's policy count
    /// (the default for users of a directory).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<ProjectRole>,
    /// Projects the role applies to (names, `*` and `?` wildcards); empty = all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
    /// Directory the user signs in with; empty for a local account.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub provider: String,
    /// Groups for the grants (directory groups as `directory:group`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
}

impl ProjectUser {
    pub fn identity(&self) -> Identity {
        Identity { name: self.name.clone(), provider: self.provider.clone(), groups: self.groups.clone() }
    }

    /// What the built-in role gives: its rights on `projects` (an administrator's
    /// on everything).
    pub fn grants(&self) -> Vec<Grant> {
        let Some(role) = self.role else { return Vec::new() };
        let me = || Subject::User(self.name.clone());
        if role == ProjectRole::Admin || self.projects.iter().all(|p| p.trim().is_empty()) {
            return vec![Grant::new(me(), role.name(), SERVER)];
        }
        self.projects.iter().filter(|p| !p.trim().is_empty()).map(|p| Grant::new(me(), role.name(), p)).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoginRequest {
    /// Also read as `name` (the field of the parts server).
    #[serde(alias = "name")]
    pub user: String,
    pub password: String,
    /// Directory to sign in with; empty = the local accounts, then every directory.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub provider: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoginResponse {
    /// Session token for `Authorization: Bearer`.
    pub token: String,
    pub user: ProjectUser,
    /// What the user may do.
    pub access: Access<ProjectRight>,
}

/// Current identity and permissions of a signed-in user, without credentials.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CurrentAccount {
    pub user: ProjectUser,
    pub access: Access<ProjectRight>,
}

/// Creates or changes a user; a new local user needs a password (users of a
/// directory have none on the server).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    pub role: Option<ProjectRole>,
    pub projects: Vec<String>,
    /// Local groups; `None` keeps them. Groups of directory users come from the
    /// directory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<String>>,
}

/// Who may use a project (`GET /api/v1/projects/{name}/access`; `PUT` takes the grants).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectAccess {
    /// The grants on exactly this project.
    pub grants: Vec<Grant>,
    /// Roles that can be granted.
    pub roles: Vec<String>,
}

/// Path of a user, e.g. `/api/v1/users/anna`.
pub fn user_path(name: &str) -> String {
    format!("{API_PREFIX}/users/{}", encode_component(name))
}

/// Path of the grants of a project, e.g. `/api/v1/projects/Plant%201/access`.
pub fn access_path(name: &str) -> String {
    format!("{}/access", project_path(name))
}

/// Path of the project info of a project, e.g. `/api/v1/projects/Plant%201/properties`.
pub fn properties_path(name: &str) -> String {
    format!("{}/properties", project_path(name))
}

/// Path that copies a project, e.g. `/api/v1/projects/Plant%201/copy`.
pub fn copy_path(name: &str) -> String {
    format!("{}/copy", project_path(name))
}

/// Path of a project, e.g. `/api/v1/projects/Plant%201`.
pub fn project_path(name: &str) -> String {
    format!("{API_PREFIX}/projects/{}", encode_component(name))
}

/// Project names are file names on the server: letters, digits, space, `-`, `_`, `.`;
/// not starting or ending with a dot, at most 64 characters, no device name of
/// Windows (`CON`, `NUL`, `COM1` …).
pub fn valid_name(name: &str) -> bool {
    stored_name(name) && !name.ends_with('.') && !reserved_file_name(name)
}

/// Name of a project already stored on the server: the rules before device names and
/// a trailing dot were refused, so such projects stay available.
pub fn stored_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.trim() == name
        && name.chars().count() <= 64
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
}

/// Device names Windows does not allow as file names (also with an extension).
fn reserved_file_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0')
}

/// The key under which a project name is unique: file systems of Windows and macOS
/// do not tell upper and lower case apart.
pub fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// What a save does with the changes of a session.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavePlan {
    /// Free targets to lock for the session before merging.
    pub lock: Vec<Target>,
    /// Changes that are not taken over.
    pub ignored: Vec<Target>,
}

/// What a save takes over of the targets the session changed since its base revision
/// (`mine`): those it has locked; free ones it may change are locked for it first,
/// unless another user changed them since the base revision as well (`theirs`, they
/// would be lost). Targets another session has locked are left out.
pub fn save_plan(mine: &BTreeSet<Target>, theirs: &BTreeSet<Target>, locks: &[Lock], session: &str, may: impl Fn(Target) -> bool) -> SavePlan {
    let mut plan = SavePlan::default();
    for &t in mine {
        match locks.iter().find(|l| l.target == t) {
            Some(l) if l.session == session => {}
            None if !theirs.contains(&t) && may(t) => plan.lock.push(t),
            _ => plan.ignored.push(t),
        }
    }
    plan
}

/// `targets` of the changes from `base` to `mine` with those they cannot be separated from: a function
/// that was deleted, retagged or given the text of a new placement has its other half on the pages of its further placements
/// (`openecraft_core::placements`), and a symbol moved to another page is on both, so when one of these pages is
/// taken back the others are too.
pub fn with_tied(base: &Project, mine: &Project, targets: &[Target]) -> Vec<Target> {
    let mut out: Vec<Target> = targets.to_vec();
    if targets.is_empty() {
        return out;
    }
    let place = |prj: &Project| -> std::collections::HashMap<u64, u64> { prj.pages.iter().flat_map(|p| p.symbols.iter().map(move |s| (s.id, p.id))).collect() };
    let (was, is) = (place(base), place(mine));
    // Pages of the symbols that changed together, each as the targets of a set.
    let mut sets: std::collections::BTreeMap<u64, BTreeSet<Target>> = Default::default();
    let mut tie = |function: u64, symbols: [u64; 2]| {
        let set = sets.entry(function).or_default();
        for id in symbols.iter().flat_map(|s| [was.get(s), is.get(s)]).flatten() {
            // A page only one of them has belongs to the project target.
            let both = page(base, *id).is_some() && page(mine, *id).is_some();
            set.insert(if both { Target::Page(*id) } else { Target::Project });
        }
    };
    for s in base.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.is_placement()) {
        let Some((_, f)) = base.function_place(s) else { continue };
        let tag = is.get(&f.id).and_then(|p| page(mine, *p)).and_then(|p| p.symbols.iter().find(|s| s.id == f.id)).map(|f| f.tag.as_str());
        if tag != Some(f.tag.as_str()) {
            tie(f.id, [f.id, s.id]);
        }
    }
    for s in mine.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.is_placement()) {
        let before = was.get(&s.id).and_then(|p| page(base, *p)).and_then(|p| p.symbols.iter().find(|o| o.id == s.id));
        if before.is_none_or(|o| o.function != s.function) {
            tie(s.function, [s.function, s.id]);
        }
    }
    // The main role of a device and the function that had it: apart they leave two main functions or none.
    let symbols = |prj: &'_ Project| -> std::collections::HashMap<u64, SymbolInst> { prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.id != 0 && crate::placements::draws_main(prj, s)).map(|s| (s.id, s.clone())).collect() };
    if base.pages.iter().chain(&mine.pages).flat_map(|p| &p.symbols).any(|s| s.auxiliary) {
        let (old, new) = (symbols(base), symbols(mine));
        // What counts for the role: the tag, the symbol and the flag.
        let role = |s: Option<&SymbolInst>| s.map(|s| (s.tag.clone(), s.sym.clone(), s.auxiliary));
        let ids: BTreeSet<u64> = old.keys().chain(new.keys()).copied().filter(|id| role(old.get(id)) != role(new.get(id))).collect();
        let tags = |id: &u64| [old.get(id), new.get(id)].into_iter().flatten().map(|s| s.tag.as_str()).collect::<BTreeSet<_>>();
        for c in ids.iter().filter(|id| matches!((old.get(*id), new.get(*id)), (Some(o), Some(n)) if o.auxiliary != n.auxiliary)) {
            for m in ids.iter().filter(|m| *m != c && !tags(m).is_disjoint(&tags(c))) {
                tie(*c, [*c, *m]);
            }
        }
    }
    // A symbol moved to another page would be on both pages or on none. Ids that old files repeat tell nothing.
    let moved: BTreeSet<u64> = is.iter().filter(|(id, page)| **id != 0 && was.get(id).is_some_and(|p| p != *page)).map(|(id, _)| *id).collect();
    if !moved.is_empty() {
        let once = |prj: &Project| {
            let mut count: std::collections::HashMap<u64, usize> = Default::default();
            prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| moved.contains(&s.id)).for_each(|s| *count.entry(s.id).or_default() += 1);
            count
        };
        let (old, new) = (once(base), once(mine));
        for id in moved.iter().filter(|id| old[*id] == 1 && new[*id] == 1) {
            tie(*id, [*id, *id]);
        }
    }
    while let Some(set) = sets.values().find(|set| set.iter().any(|t| out.contains(t)) && !set.iter().all(|t| out.contains(t))) {
        let more: Vec<Target> = set.iter().filter(|t| !out.contains(t)).copied().collect();
        out.extend(more);
    }
    out
}

/// What a session may change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Owned {
    pub project: bool,
    pub pages: BTreeSet<u64>,
}

impl Owned {
    /// The locks of `session`.
    pub fn of(locks: &[Lock], session: &str) -> Owned {
        let mut owned = Owned::default();
        for l in locks.iter().filter(|l| l.session == session) {
            owned.add(l.target);
        }
        owned
    }

    /// Everything of `prj` except `targets`.
    pub fn all_but(prj: &Project, targets: &[Target]) -> Owned {
        let mut owned = Owned { project: true, pages: prj.pages.iter().map(|p| p.id).collect() };
        for t in targets {
            owned.remove(*t);
        }
        owned
    }

    pub fn add(&mut self, target: Target) {
        match target {
            Target::Project => self.project = true,
            Target::Page(id) => {
                self.pages.insert(id);
            }
        }
    }

    pub fn remove(&mut self, target: Target) {
        match target {
            Target::Project => self.project = false,
            Target::Page(id) => {
                self.pages.remove(&id);
            }
        }
    }

    pub fn contains(&self, target: Target) -> bool {
        match target {
            Target::Project => self.project,
            Target::Page(id) => self.pages.contains(&id),
        }
    }
}

fn page(prj: &Project, id: u64) -> Option<&Page> {
    prj.pages.iter().find(|p| p.id == id)
}

/// The objects whose property rows belong to a page: the page and its symbols.
fn page_objects(p: &Page) -> impl Iterator<Item = u64> + '_ {
    std::iter::once(p.id).chain(p.symbols.iter().map(|s| s.id))
}

/// The property rows of the objects of each page, in one pass over the rows.
fn rows_by_page(prj: &Project) -> std::collections::BTreeMap<u64, crate::model::prop_rows::PropRows> {
    if prj.property_rows.is_empty() {
        return Default::default();
    }
    let owner: std::collections::HashMap<u64, u64> = prj.pages.iter().flat_map(|p| page_objects(p).map(move |o| (o, p.id))).collect();
    prj.property_rows.group_by(|o| owner.get(&o).copied())
}

/// The property rows of the objects that are not on a page (project, devices, cables).
fn project_rows(prj: &Project) -> crate::model::prop_rows::PropRows {
    if prj.property_rows.is_empty() {
        return Default::default();
    }
    let on_pages: BTreeSet<u64> = prj.pages.iter().flat_map(page_objects).collect();
    prj.property_rows.extract(|id| !on_pages.contains(&id))
}

/// Combines the server's project (`theirs`) with a user's (`mine`): what `owned`
/// covers comes from `mine`, everything else from `theirs`. Pages that only `mine`
/// has are new pages of the project-wide data. `next_id` is the one of `mine`.
pub fn merge(theirs: &Project, mine: &Project, owned: &Owned) -> Project {
    let order = if owned.project { mine } else { theirs };
    // Pages taken from `mine`, with the property rows of their objects.
    let mut from_mine = BTreeSet::new();
    let pages = order
        .pages
        .iter()
        .map(|p| {
            let take_mine = owned.pages.contains(&p.id) || page(theirs, p.id).is_none();
            match (take_mine, page(mine, p.id)) {
                (true, Some(m)) => {
                    from_mine.insert(p.id);
                    m.clone()
                }
                _ => page(theirs, p.id).unwrap_or(p).clone(),
            }
        })
        .collect::<Vec<Page>>();
    let mut out = if owned.project { data_clone(mine) } else { data_clone(theirs) };
    // The values of custom properties of a page and its symbols belong to the page: the
    // rows are merged by key, each from the side its page comes from.
    if !mine.property_rows.is_empty() || !theirs.property_rows.is_empty() {
        let on_pages: BTreeSet<u64> = pages.iter().flat_map(page_objects).collect();
        out.property_rows.remove_where(|id| on_pages.contains(&id));
        let (mut rows_mine, mut rows_theirs) = (rows_by_page(mine), rows_by_page(theirs));
        for p in &pages {
            let side = if from_mine.contains(&p.id) { &mut rows_mine } else { &mut rows_theirs };
            if let Some(rows) = side.remove(&p.id) {
                out.property_rows.absorb(rows);
            }
        }
    }
    out.pages = pages;
    out.review = crate::review::merge(&theirs.review, &mine.review);
    out.inspection = crate::inspection::merge(&theirs.inspection, &mine.inspection);
    out.next_id = mine.next_id;
    out.client = mine.client;
    // Devices added without the project lock keep their ids; theirs win on a clash.
    for (tag, id) in &mine.names {
        out.names.entry(tag.clone()).or_insert(*id);
    }
    // The same for the identifiers of pages added without the lock: one row each, theirs keeps its id.
    out.structures.join(&theirs.structures, &mine.structures);
    out.sync_device_ids();
    out
}

/// Copy of the project without its pages and review.
fn data_clone(prj: &Project) -> Project {
    let mut out = Project::default();
    out.pages.clear();
    with_data(&mut out, prj);
    out
}

/// Sets the project-wide data of `out` to that of `src` (all but pages, review and
/// `next_id`).
fn with_data(out: &mut Project, src: &Project) {
    let Project {
        info,
        pages: _,
        sections,
        parts,
        import_sources,
        foreign_keys,
        devices,
        layout,
        cables,
        wire_numbering,
        device_tags,
        numbering,
        potentials,
        wire_defaults,
        connection_classes,
        wire_colors,
        wire_settings,
        strips,
        plugs,
        plc_cards,
        plc,
        revisions,
        harnesses,
        symbols,
        forms,
        report_blocks,
        configuration,
        template,
        marking,
        fluid,
        pct_loops,
        languages,
        wiring_marks,
        structures,
        page_templates,
        page_types,
        layers,
        line_types,
        default_layers,
        plot_table,
        workflow,
        baselines,
        electrical,
        grid,
        property_db,
        accept_properties_from_macros,
        format: _,
        field,
        subprojects,
        model_options,
        integration,
        check_settings,
        revision_marking,
        protection,
        simulation,
        xref,
        mounting_marks,
        preplanning,
        review: _,
        inspection: _,
        clients,
        names,
        stored_names: _,
        library_ids,
        standards,
        property_rows,
        extra,
        next_id: _,
        client: _,
        id_floor: _,
        symbol_cache: _,
        function_places: _,
    } = src;
    out.info = info.clone();
    out.sections = sections.clone();
    out.parts = parts.clone();
    out.import_sources = import_sources.clone();
    out.foreign_keys = foreign_keys.clone();
    out.devices = devices.clone();
    out.layout = layout.clone();
    out.cables = cables.clone();
    out.wire_numbering = wire_numbering.clone();
    out.device_tags = device_tags.clone();
    // Counters only go on: a value one side gave is never given again by the other.
    out.numbering.merge(numbering);
    out.potentials = potentials.clone();
    out.wire_defaults = wire_defaults.clone();
    out.connection_classes = connection_classes.clone();
    out.wire_colors = *wire_colors;
    out.wire_settings = wire_settings.clone();
    out.strips = strips.clone();
    out.plugs = plugs.clone();
    out.plc_cards = plc_cards.clone();
    out.plc = plc.clone();
    out.revisions = revisions.clone();
    out.harnesses = harnesses.clone();
    out.symbols = symbols.clone();
    out.forms = forms.clone();
    out.report_blocks = report_blocks.clone();
    out.configuration = configuration.clone();
    out.template = template.clone();
    out.marking = marking.clone();
    out.fluid = fluid.clone();
    out.pct_loops = pct_loops.clone();
    out.languages = languages.clone();
    out.wiring_marks = wiring_marks.clone();
    out.structures = structures.clone();
    out.page_templates = page_templates.clone();
    out.page_types = page_types.clone();
    out.layers = layers.clone();
    out.line_types = line_types.clone();
    out.default_layers = default_layers.clone();
    out.plot_table = plot_table.clone();
    out.workflow = workflow.clone();
    out.baselines = baselines.clone();
    out.electrical = electrical.clone();
    out.grid = grid.clone();
    out.property_db = property_db.clone();
    out.accept_properties_from_macros = *accept_properties_from_macros;
    out.field = field.clone();
    out.subprojects = subprojects.clone();
    out.model_options = model_options.clone();
    out.integration = integration.clone();
    out.clients = clients.clone();
    out.names = names.clone();
    out.library_ids = library_ids.clone();
    out.standards = standards.clone();
    out.property_rows = property_rows.clone();
    out.extra = extra.clone();
    out.check_settings = check_settings.clone();
    out.revision_marking = revision_marking.clone();
    out.protection = protection.clone();
    out.simulation = simulation.clone();
    out.xref = xref.clone();
    out.mounting_marks = mounting_marks.clone();
    out.preplanning = preplanning.clone();
}

/// Project-wide data equal (all but page contents, review and `next_id`; the page
/// list counts); a cable length or a frame measure that is not a number equals itself.
/// The review needs no lock, its records are merged one by one.
fn same_data(a: &Project, b: &Project) -> bool {
    let Project {
        info,
        pages,
        sections,
        parts,
        import_sources,
        foreign_keys,
        devices,
        layout,
        cables,
        wire_numbering,
        device_tags,
        // Counters need no lock: they are merged (`with_data`).
        numbering: _,
        potentials,
        wire_defaults,
        connection_classes,
        wire_colors,
        wire_settings,
        strips,
        plugs,
        plc_cards,
        plc,
        revisions,
        harnesses,
        symbols,
        forms,
        report_blocks,
        configuration,
        template,
        marking,
        fluid,
        pct_loops,
        languages,
        wiring_marks,
        structures,
        page_templates,
        page_types,
        layers,
        line_types,
        default_layers,
        plot_table,
        workflow,
        baselines,
        electrical,
        grid,
        property_db,
        accept_properties_from_macros,
        field,
        subprojects,
        model_options,
        format: _,
        integration,
        check_settings,
        revision_marking,
        protection,
        simulation,
        xref,
        mounting_marks,
        preplanning,
        review: _,
        inspection: _,
        clients,
        names: _,
        stored_names: _,
        library_ids: _,
        standards,
        property_rows: _,
        extra,
        next_id: _,
        client: _,
        id_floor: _,
        symbol_cache: _,
        function_places: _,
    } = a;
    pages.iter().map(|p| p.id).eq(b.pages.iter().map(|p| p.id))
        && *info == b.info
        && *sections == b.sections
        && *parts == b.parts
        && *import_sources == b.import_sources
        && *foreign_keys == b.foreign_keys
        && *devices == b.devices
        && *layout == b.layout
        && crate::model::Cable::same_list(cables, &b.cables)
        && *wire_numbering == b.wire_numbering
        && *device_tags == b.device_tags
        && *potentials == b.potentials
        && *wire_defaults == b.wire_defaults
        && *connection_classes == b.connection_classes
        && *wire_colors == b.wire_colors
        && *wire_settings == b.wire_settings
        && *strips == b.strips
        && *plugs == b.plugs
        && *plc_cards == b.plc_cards
        && *plc == b.plc
        && *revisions == b.revisions
        && *harnesses == b.harnesses
        && *symbols == b.symbols
        && forms.same(&b.forms)
        && *report_blocks == b.report_blocks
        && *configuration == b.configuration
        && *template == b.template
        && *marking == b.marking
        && *fluid == b.fluid
        && *pct_loops == b.pct_loops
        && *languages == b.languages
        && *wiring_marks == b.wiring_marks
        && structures.same_content(&b.structures)
        && *page_templates == b.page_templates
        && *page_types == b.page_types
        && *layers == b.layers
        && *line_types == b.line_types
        && *default_layers == b.default_layers
        && *plot_table == b.plot_table
        && *workflow == b.workflow
        && *baselines == b.baselines
        && *electrical == b.electrical
        && *grid == b.grid
        && *property_db == b.property_db
        && *accept_properties_from_macros == b.accept_properties_from_macros
        && *field == b.field
        && *subprojects == b.subprojects
        && *model_options == b.model_options
        && *integration == b.integration
        && *clients == b.clients
        && *extra == b.extra
        && *standards == b.standards
        && *check_settings == b.check_settings
        && *revision_marking == b.revision_marking
        && *protection == b.protection
        && *simulation == b.simulation
        && *xref == b.xref
        && *mounting_marks == b.mounting_marks
        && *preplanning == b.preplanning
        && (a.property_rows == b.property_rows || project_rows(a) == project_rows(b))
}

/// What differs between `a` and `b`. Changes of pages that `a` does not have count
/// as project-wide changes (new pages).
pub fn changes(a: &Project, b: &Project) -> BTreeSet<Target> {
    let mut out = BTreeSet::new();
    let rows_differ = a.property_rows != b.property_rows;
    let (rows_a, rows_b) = if rows_differ { (rows_by_page(a), rows_by_page(b)) } else { Default::default() };
    for pb in &b.pages {
        match page(a, pb.id) {
            Some(pa) if pa == pb && (!rows_differ || rows_a.get(&pa.id) == rows_b.get(&pb.id)) => {}
            Some(_) => {
                out.insert(Target::Page(pb.id));
            }
            None => {
                out.insert(Target::Project);
            }
        }
    }
    if !same_data(a, b) {
        out.insert(Target::Project);
    }
    out
}

/// Client side state of a project opened from the server.
#[derive(Clone, Debug, PartialEq)]
pub struct Shared {
    /// Name on the server.
    pub name: String,
    pub session: Session,
    /// Server revision of `base`.
    pub revision: u64,
    /// The server's project at `revision`.
    pub base: Project,
    pub locks: Vec<Lock>,
    /// Targets whose lock was requested but not answered yet.
    pub requested: BTreeSet<Target>,
    /// Locks granted while `base` was older than the server's project: not used
    /// until the newer project is loaded ([`Shared::update`]).
    pub fresh: BTreeSet<Target>,
    /// First object id after the session's id range.
    pub id_end: u64,
}

impl Shared {
    /// State after opening; the returned project is the one to edit.
    pub fn open(name: &str, opened: Opened) -> (Shared, Project) {
        let mut base = opened.snapshot.project;
        base.normalize();
        let mut prj = base.clone();
        prj.next_id = opened.first_id;
        let shared = Shared {
            name: name.to_string(),
            session: opened.session,
            revision: opened.snapshot.revision,
            base,
            locks: opened.snapshot.locks,
            requested: BTreeSet::new(),
            fresh: BTreeSet::new(),
            id_end: opened.first_id + ID_BLOCK,
        };
        (shared, prj)
    }

    /// What this session may change now.
    pub fn owned(&self) -> Owned {
        let mut owned = Owned::of(&self.locks, &self.session.session);
        for t in &self.fresh {
            owned.remove(*t);
        }
        owned
    }

    pub fn owns(&self, target: Target) -> bool {
        self.locks.iter().any(|l| l.target == target && l.session == self.session.session)
    }

    /// The lock of another session on `target`.
    pub fn holder(&self, target: Target) -> Option<&Lock> {
        self.locks.iter().find(|l| l.target == target && l.session != self.session.session)
    }

    /// Changes of `prj` that need a lock this session has neither got nor requested.
    pub fn unlocked_changes(&self, prj: &Project) -> Vec<Target> {
        let owned = self.owned();
        changes(&self.base, prj)
            .into_iter()
            .filter(|t| !owned.contains(*t) && !self.requested.contains(t) && !self.fresh.contains(t))
            .collect()
    }

    /// `prj` has changes the server takes on saving.
    pub fn has_changes(&self, prj: &Project) -> bool {
        let owned = self.owned();
        self.base.review != prj.review || self.base.inspection != prj.inspection || changes(&self.base, prj).into_iter().any(|t| owned.contains(t))
    }

    /// `prj` with `targets`, and what they cannot be separated from ([`with_tied`]), set back to the server's version.
    pub fn revert(&self, prj: &Project, targets: &[Target]) -> Project {
        merge(&self.base, prj, &Owned::all_but(prj, &with_tied(&self.base, prj, targets)))
    }

    /// Answer to a status, lock or release request. `granted` are the targets of a
    /// successful lock request. Returns true if the server has a newer project.
    pub fn status(&mut self, status: Status, granted: &[Target]) -> bool {
        let newer = status.revision > self.revision;
        for t in granted {
            self.requested.remove(t);
            if newer {
                self.fresh.insert(*t);
            }
        }
        if status.revision < self.revision {
            // Answered before a newer state this session already took (answers out of
            // order): its locks are out of date, only the granted ones are taken.
            for l in status.locks.into_iter().filter(|l| granted.contains(&l.target) && l.session == self.session.session) {
                if !self.locks.iter().any(|m| m.target == l.target) {
                    self.locks.push(l);
                }
            }
        } else {
            self.locks = status.locks;
        }
        newer
    }

    /// `prj` is the server's project as this session knows it: nothing to save.
    pub fn in_sync(&self, prj: &Project) -> bool {
        self.base.review == prj.review && self.base.inspection == prj.inspection && changes(&self.base, prj).is_empty()
    }

    /// A new session of the project after this one ended on the server (it expired or
    /// the server restarted), and the function that brings a local version (`prj`,
    /// edited from `base`, and its undo steps) onto the server's current project. Local
    /// changes stay where nobody else changed the same target meanwhile; they need their
    /// locks again. Where another user changed it too or removed the page, the server's
    /// version replaces them (found with [`Kept::capture`]). New objects get ids of the
    /// new session's range.
    pub fn reopen(&self, opened: Opened, prj: &Project) -> (Shared, impl Fn(&Project) -> Project) {
        let first_id = opened.first_id;
        let (shared, _) = Shared::open(&self.name, opened);
        let theirs = changes(&self.base, &shared.base);
        let mut owned = Owned::default();
        for t in changes(&self.base, prj) {
            let gone = matches!(t, Target::Page(id) if page(&shared.base, id).is_none());
            if !gone && !theirs.contains(&t) {
                owned.add(t);
            }
        }
        let base = shared.base.clone();
        (shared, move |mine: &Project| {
            let mut out = merge(&base, mine, &owned);
            out.next_id = out.next_id.max(first_id);
            out
        })
    }

    /// A lock request was refused.
    pub fn denied(&mut self, targets: &[Target]) {
        for t in targets {
            self.requested.remove(t);
        }
    }

    /// Takes a newer server state. Returns the fresh locks whose target another user
    /// changed in the meantime (the local change of them is replaced), and the
    /// function that brings a local version of the project (the edited one and the
    /// undo steps) up to date: it keeps what this session owns or is requesting, the
    /// rest comes from the server. What it replaces of the edited project is found with
    /// [`Kept::capture`].
    pub fn update(&mut self, snapshot: Snapshot) -> (Vec<Target>, impl Fn(&Project) -> Project) {
        self.update_keeping(snapshot, &[])
    }

    /// [`Shared::update`] that also keeps the local version of `keep`: targets the save
    /// answered by `snapshot` released, changed again while it was under way (their
    /// lock is requested again).
    pub fn update_keeping(&mut self, mut snapshot: Snapshot, keep: &[Target]) -> (Vec<Target>, impl Fn(&Project) -> Project) {
        snapshot.project.normalize();
        let changed = changes(&self.base, &snapshot.project);
        let lost: Vec<Target> = self.fresh.iter().copied().filter(|t| changed.contains(t)).collect();
        let mut owned = Owned::of(&snapshot.locks, &self.session.session);
        for t in &lost {
            owned.remove(*t);
        }
        // A lock still being requested: the local change waits for the answer, unless
        // another user changed the target meanwhile.
        for t in self.requested.iter().filter(|t| !changed.contains(t)).chain(keep) {
            owned.add(*t);
        }
        self.fresh.clear();
        self.revision = snapshot.revision;
        self.locks = snapshot.locks;
        self.base = snapshot.project;
        let base = self.base.clone();
        (lost, move |mine: &Project| merge(&base, mine, &owned))
    }
}

#[cfg(test)]
mod tests;
