use super::*;
use crate::model::PageKind;

#[test]
fn imported_source_records_participate_in_project_data_and_merge() {
    let mut source = Project::default();
    source.import_sources.insert("catalog".into(), openecraft_parts::Shared::new(serde_json::json!({"table": [1, 2]})));
    let mut target = Project::default();
    assert!(!same_data(&source, &target));
    with_data(&mut target, &source);
    assert!(same_data(&source, &target));
    let text = serde_json::to_string(&target).unwrap();
    let restored: Project = serde_json::from_str(&text).unwrap();
    assert_eq!(restored.import_sources, source.import_sources);
}

#[test]
fn foreign_keys_participate_in_project_data() {
    let mut source = Project::default();
    let page = source.pages[0].id;
    source.foreign_keys.put("erp", "4711", Some(page));
    let mut target = Project::default();
    assert!(!same_data(&source, &target));
    with_data(&mut target, &source);
    assert!(same_data(&source, &target));
    assert_eq!(target.foreign_keys, source.foreign_keys);
}

fn project() -> Project {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "Motors", PageKind::Schematic));
    prj
}

fn ids(prj: &Project) -> (u64, u64) {
    (prj.pages[0].id, prj.pages[1].id)
}

fn lock(target: Target, session: &str) -> Lock {
    Lock { target, user: format!("user {session}"), session: session.into() }
}

#[test]
fn merge_takes_owned_pages_from_mine() {
    let theirs = project();
    let (a, b) = ids(&theirs);
    let mut mine = theirs.clone();
    mine.pages[0].description = "mine A".into();
    mine.pages[1].description = "mine B".into();
    mine.info.name = "mine".into();
    let mut theirs = theirs;
    theirs.pages[1].description = "theirs B".into();
    let owned = Owned { project: false, pages: [a].into() };
    let out = merge(&theirs, &mine, &owned);
    assert_eq!(out.pages[0].description, "mine A");
    assert_eq!(out.pages[1].description, "theirs B");
    assert_eq!(out.info.name, theirs.info.name);
    assert_eq!(out.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![a, b]);
}

#[test]
fn merge_with_project_lock_takes_page_list_and_data_from_mine() {
    let theirs = project();
    let (a, b) = ids(&theirs);
    let mut mine = theirs.clone();
    mine.info.name = "renamed".into();
    mine.pages.swap(0, 1);
    mine.pages[0].description = "edited without page lock".into();
    let new = mine.new_id();
    mine.pages.push(Page::new(new, "3", "New", PageKind::Schematic));
    let owned = Owned { project: true, pages: BTreeSet::new() };
    let out = merge(&theirs, &mine, &owned);
    assert_eq!(out.info.name, "renamed");
    assert_eq!(out.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![b, a, new]);
    // Page contents need the page lock; new pages come with the project lock.
    assert_eq!(out.pages[0].description, theirs.pages[1].description);
    assert_eq!(out.pages[2].description, "New");
}

#[test]
fn merge_without_project_lock_keeps_deleted_pages() {
    let theirs = project();
    let (a, b) = ids(&theirs);
    let mut mine = theirs.clone();
    mine.pages.remove(0);
    let out = merge(&theirs, &mine, &Owned { project: false, pages: [a, b].into() });
    assert_eq!(out.pages.len(), 2);
    let out = merge(&theirs, &mine, &Owned { project: true, pages: BTreeSet::new() });
    assert_eq!(out.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![b]);
}

#[test]
fn merge_keeps_my_next_id() {
    let theirs = project();
    let mut mine = theirs.clone();
    mine.next_id = 5_000_000;
    assert_eq!(merge(&theirs, &mine, &Owned::default()).next_id, 5_000_000);
}

#[test]
fn a_measure_that_is_not_a_number_is_no_change() {
    let mut a = project();
    a.cables.push(crate::model::Cable { tag: "-W1".into(), length: f32::NAN, ..Default::default() });
    a.forms.frames.push(crate::frame::PlotFrame { name: "Odd".into(), title_height: f32::NAN, ..Default::default() });
    a.forms.stamp.size = f32::NAN;
    let terminals = crate::model::ReportId::new("terminals");
    let odd = crate::model::forms::ReportForm { text_size: f32::NAN, widths: [("Tag".to_string(), f32::NAN)].into(), ..Default::default() };
    a.forms.schemes.push(crate::model::forms::ReportScheme { name: "Odd".into(), kind: terminals, form: odd.clone() });
    a.forms.reports.insert(terminals, odd);
    let b = a.clone();
    // Not a lock to ask for, not a kept change to take over again.
    assert!(changes(&a, &b).is_empty());
    let kept = Kept { targets: vec![Target::Project], project: b.clone(), ..Default::default() };
    assert!(kept.differing(&a).is_empty());
    // Another value is still a change.
    let mut c = b;
    c.forms.stamp.size = 5.0;
    assert_eq!(changes(&a, &c), [Target::Project].into());
}

#[test]
fn changes_by_target() {
    let a = project();
    let (p1, p2) = ids(&a);
    let mut b = a.clone();
    assert!(changes(&a, &b).is_empty());
    b.next_id += 100;
    assert!(changes(&a, &b).is_empty());
    b.pages[1].description = "x".into();
    assert_eq!(changes(&a, &b), [Target::Page(p2)].into());
    b.devices.insert("-K1".into(), Default::default());
    assert_eq!(changes(&a, &b), [Target::Project, Target::Page(p2)].into());
    let mut c = a.clone();
    c.pages.swap(0, 1);
    assert_eq!(changes(&a, &c), [Target::Project].into());
    let mut d = a.clone();
    let id = d.new_id();
    d.pages.push(Page::new(id, "9", "", PageKind::Schematic));
    assert_eq!(changes(&a, &d), [Target::Project].into());
    let _ = p1;
}

fn shared(locks: Vec<Lock>) -> (Shared, Project) {
    let opened = Opened {
        session: Session { user: "me".into(), session: "s1".into() },
        first_id: 2_000_000,
        snapshot: Snapshot { revision: 3, project: project(), locks, ..Default::default() },
        rights: Vec::new(),
    };
    Shared::open("plant", opened)
}

#[test]
fn opening_uses_the_session_id_range() {
    let (sh, prj) = shared(Vec::new());
    assert_eq!(prj.next_id, 2_000_000);
    assert_eq!(sh.id_end, 2_000_000 + ID_BLOCK);
    assert_eq!(sh.revision, 3);
}

#[test]
fn unlocked_changes_skip_owned_and_requested() {
    let (mut sh, mut prj) = shared(Vec::new());
    let (a, b) = ids(&prj);
    sh.locks = vec![lock(Target::Page(a), "s1"), lock(Target::Page(b), "s2")];
    prj.pages[0].description = "x".into();
    prj.pages[1].description = "y".into();
    prj.info.name = "z".into();
    assert_eq!(sh.unlocked_changes(&prj), vec![Target::Project, Target::Page(b)]);
    assert_eq!(sh.holder(Target::Page(b)).unwrap().session, "s2");
    assert!(sh.holder(Target::Page(a)).is_none());
    sh.requested.insert(Target::Project);
    assert_eq!(sh.unlocked_changes(&prj), vec![Target::Page(b)]);
    assert!(sh.has_changes(&prj));
}

#[test]
fn revert_restores_the_server_version() {
    let (sh, mut prj) = shared(Vec::new());
    prj.pages[0].description = "x".into();
    prj.pages[1].description = "y".into();
    prj.info.name = "z".into();
    let b = prj.pages[1].id;
    let out = sh.revert(&prj, &[Target::Page(b), Target::Project]);
    assert_eq!(out.pages[0].description, "x");
    assert_eq!(out.pages[1].description, sh.base.pages[1].description);
    assert_eq!(out.info.name, sh.base.info.name);
    assert_eq!(out.next_id, prj.next_id);
}

#[test]
fn locks_granted_on_an_old_state_are_checked_on_update() {
    let (mut sh, mut prj) = shared(Vec::new());
    let (a, b) = ids(&prj);
    prj.pages[0].description = "mine A".into();
    prj.pages[1].description = "mine B".into();
    sh.requested.extend([Target::Page(a), Target::Page(b)]);
    let mine = vec![lock(Target::Page(a), "s1"), lock(Target::Page(b), "s1")];
    assert!(sh.status(Status { revision: 4, locks: mine.clone() }, &[Target::Page(a), Target::Page(b)]));
    assert!(sh.requested.is_empty());
    // Not used before the newer project is loaded.
    assert!(!sh.owned().contains(Target::Page(a)));

    // Another user changed page B before the lock was granted.
    let mut server = sh.base.clone();
    server.pages[1].description = "theirs B".into();
    server.info.name = "theirs".into();
    let (lost, apply) = sh.update(Snapshot { revision: 4, project: server, locks: mine, ..Default::default() });
    assert_eq!(lost, vec![Target::Page(b)]);
    let out = apply(&prj);
    assert_eq!(out.pages[0].description, "mine A");
    assert_eq!(out.pages[1].description, "theirs B");
    assert_eq!(out.info.name, "theirs");
    assert!(sh.fresh.is_empty());
    assert!(sh.owned().contains(Target::Page(b)));
    assert_eq!(sh.revision, 4);
}

#[test]
fn a_status_older_than_the_taken_state_keeps_the_locks() {
    let (a, b) = ids(&project());
    let (mut sh, _) = shared(vec![lock(Target::Page(a), "s1"), lock(Target::Project, "s2")]);
    sh.requested.insert(Target::Page(b));
    // Revision 2 was answered before revision 3 was taken: page A was not released.
    let stale = vec![lock(Target::Page(b), "s1"), lock(Target::Page(a), "s2")];
    assert!(!sh.status(Status { revision: 2, locks: stale }, &[Target::Page(b)]));
    assert!(sh.owns(Target::Page(a)) && sh.owns(Target::Page(b)));
    assert!(sh.holder(Target::Project).is_some() && sh.requested.is_empty());
    assert_eq!(sh.revision, 3);
    // An answer of the same revision is current.
    assert!(!sh.status(Status { revision: 3, locks: Vec::new() }, &[]));
    assert!(sh.locks.is_empty());
}

#[test]
fn released_targets_changed_while_saving_stay_local() {
    let (mut sh, mut prj) = shared(Vec::new());
    let (a, b) = ids(&prj);
    let mut saved = sh.base.clone();
    saved.pages[0].description = "saved A".into();
    prj.pages[0].description = "edited again A".into();
    prj.pages[1].description = "unlocked B".into();
    assert!(!sh.in_sync(&prj));
    let (lost, apply) = sh.update_keeping(Snapshot { revision: 4, project: saved.clone(), ..Default::default() }, &[Target::Page(a)]);
    assert!(lost.is_empty());
    let out = apply(&prj);
    assert_eq!(out.pages[0].description, "edited again A");
    assert_eq!(out.pages[1].description, sh.base.pages[1].description);
    assert!(!sh.owns(Target::Page(b)));
    assert!(sh.in_sync(&apply(&saved)));
}

#[test]
fn denied_locks_are_no_longer_requested() {
    let (mut sh, _) = shared(Vec::new());
    sh.requested.insert(Target::Project);
    sh.denied(&[Target::Project]);
    assert!(sh.requested.is_empty());
    assert!(!sh.status(Status { revision: 3, locks: Vec::new() }, &[]));
}

#[test]
fn names_and_paths() {
    assert!(valid_name("Plant 1"));
    assert!(valid_name("line-2_v1.0"));
    assert!(!valid_name(""));
    assert!(!valid_name(" a"));
    assert!(!valid_name(".hidden"));
    assert!(!valid_name("a/b"));
    assert!(!valid_name("a\\b"));
    assert!(!valid_name(&"x".repeat(65)));
    assert!(!valid_name("Plant."));
    for reserved in ["CON", "nul", "Aux.oec", "com1", "LPT9"] {
        assert!(!valid_name(reserved), "{reserved}");
    }
    assert!(valid_name("COM0"));
    assert!(valid_name("Console"));
    assert!(stored_name("CON") && stored_name("Plant."), "existing projects stay available");
    assert_eq!(name_key("Plant"), name_key("plant"));
    assert_eq!(project_path("Plant 1"), "/api/v1/projects/Plant%201");
}

#[test]
fn api_types_round_trip() {
    let req = LockRequest { session: Session { user: "u".into(), session: "s".into() }, targets: vec![Target::Project, Target::Page(7)] };
    let json = serde_json::to_string(&req).unwrap();
    assert!(json.contains(r#""page":7"#));
    assert_eq!(serde_json::from_str::<LockRequest>(&json).unwrap(), req);
}

#[test]
fn review_records_need_no_lock() {
    let (sh, mut prj) = shared(Vec::new());
    let page = prj.pages[0].id;
    crate::review::add_comment(&mut prj, page, crate::geom::p(1.0, 1.0), "me", "", "check fuse");
    assert!(sh.unlocked_changes(&prj).is_empty());
    assert!(sh.has_changes(&prj));
    // Saved without any lock, kept next to a comment of another user.
    let mut theirs = sh.base.clone();
    crate::review::add_comment(&mut theirs, page, crate::geom::p(2.0, 2.0), "ben", "", "other");
    theirs.review.comments[0].id = 77;
    let out = merge(&theirs, &prj, &Owned::default());
    assert_eq!(out.review.live_comments().count(), 2);
}

/// Results of the inspection entered elsewhere (the web page on a tablet) meanwhile
/// stay when an editor saves, and the editor's own results need no lock.
#[test]
fn inspection_results_need_no_lock() {
    use crate::inspection::{set, Field};
    let (sh, mut prj) = shared(Vec::new());
    set(&mut prj, "-F1", Field::Insulation, "250").unwrap();
    assert!(sh.unlocked_changes(&prj).is_empty());
    assert!(sh.has_changes(&prj) && !sh.in_sync(&prj));
    let mut theirs = sh.base.clone();
    set(&mut theirs, "-F2", Field::LoopImpedance, "0.4").unwrap();
    let out = merge(&theirs, &prj, &Owned::default());
    assert_eq!(out.inspection.results.len(), 2);
    assert_eq!(out.inspection.result("-F1").unwrap().insulation, "250");
}

#[test]
fn roles_and_projects_of_users() {
    let rights = |u: &ProjectUser, project: &str| Policy::<ProjectRight>::default().access(&u.identity(), &u.grants()).rights(project);
    let user = |role, projects: &[&str]| ProjectUser { name: "u".into(), role, projects: projects.iter().map(|p| p.to_string()).collect(), ..Default::default() };
    let viewer = user(Some(ProjectRole::Viewer), &[]);
    assert_eq!(rights(&viewer, "Plant 1").into_iter().collect::<Vec<_>>(), [ProjectRight::View]);
    let editor = user(Some(ProjectRole::Editor), &["Plant*"]);
    assert!(rights(&editor, "Plant 2").contains(&ProjectRight::EditPages));
    assert!(rights(&editor, "Office").is_empty());
    let admin = user(Some(ProjectRole::Admin), &["none"]);
    assert!(rights(&admin, "Office").contains(&ProjectRight::Delete), "administrators see everything");
    assert!(rights(&admin, SERVER).contains(&ProjectRight::Administer));
    assert!(user(None, &[]).grants().is_empty(), "directory users start without rights");
    assert!(ProjectRole::Viewer < ProjectRole::Reviewer && ProjectRole::Editor < ProjectRole::Manager && ProjectRole::Manager < ProjectRole::Admin);
    for role in ProjectRole::ALL {
        assert_eq!(ProjectRight::role(role.name()), Some(role.rights()));
    }
    assert_eq!(ProjectRight::ROLES, ProjectRole::ALL.map(ProjectRole::name));
    assert_eq!(user_path("anna b"), "/api/v1/users/anna%20b");
    assert_eq!(access_path("Plant 1"), "/api/v1/projects/Plant%201/access");
}

#[test]
fn old_user_files_keep_their_role() {
    let u: ProjectUser = serde_json::from_str(r#"{"name":"anna","role":"editor","projects":["Plant*"]}"#).unwrap();
    assert_eq!(u.role, Some(ProjectRole::Editor));
    assert_eq!(serde_json::to_string(&ProjectUser { name: "x".into(), ..Default::default() }).unwrap(), r#"{"name":"x"}"#);
}

#[test]
fn roles_and_targets_are_read_in_either_case() {
    assert_eq!(serde_json::from_str::<ProjectRole>(r#""Editor""#).unwrap(), ProjectRole::Editor);
    assert_eq!(serde_json::from_str::<ProjectRole>(r#""editor""#).unwrap(), ProjectRole::Editor);
    assert_eq!(serde_json::from_str::<Target>(r#"{"Page": 3}"#).unwrap(), Target::Page(3));
    assert_eq!(serde_json::to_string(&Target::Project).unwrap(), r#""project""#);
}

#[test]
fn a_save_locks_free_changes_and_leaves_out_the_rest() {
    let lock = |t, s: &str| Lock { target: t, user: s.into(), session: s.into() };
    let locks = vec![lock(Target::Page(1), "me"), lock(Target::Page(2), "other")];
    let mine = BTreeSet::from([Target::Page(1), Target::Page(2), Target::Page(3), Target::Page(4), Target::Page(5), Target::Project]);
    // Page 4 was changed by another user since the base revision; page 5 is not allowed.
    let theirs = BTreeSet::from([Target::Page(4)]);
    let plan = save_plan(&mine, &theirs, &locks, "me", |t| t != Target::Page(5));
    assert_eq!(plan.lock, vec![Target::Project, Target::Page(3)]);
    assert_eq!(plan.ignored, vec![Target::Page(2), Target::Page(4), Target::Page(5)]);
}

#[test]
fn older_save_requests_still_parse() {
    let req: SaveRequest = serde_json::from_str(r#"{"session": {"user": "a", "session": "1"}, "release": []}"#).unwrap();
    assert_eq!((req.base_revision, req.strict), (0, false));
    let json = serde_json::to_string(&Snapshot::default()).unwrap();
    assert!(!json.contains("ignored"), "{json}");
}

#[test]
fn failures_tell_the_state_of_the_connection() {
    assert_eq!(Failure::of(None), Failure::Unreachable);
    assert_eq!(Failure::of(Some(503)), Failure::Unreachable);
    assert_eq!(Failure::of(Some(410)), Failure::SessionEnded);
    assert_eq!(Failure::of(Some(401)), Failure::SignedOut);
    for status in [403, 404, 409, 500] {
        assert_eq!(Failure::of(Some(status)), Failure::Refused);
    }
    assert_eq!(Failed { why: Failure::Refused, error: "locked".into() }.to_string(), "locked");
}

#[test]
fn reopening_keeps_local_changes_nobody_else_made() {
    let (sh, mut prj) = shared(Vec::new());
    let (a, b) = ids(&prj);
    prj.pages[0].description = "mine A".into();
    prj.pages[1].description = "mine B".into();
    prj.info.name = "mine".into();
    // Meanwhile another user changed page B and the project data.
    let mut theirs = sh.base.clone();
    theirs.pages[1].description = "theirs B".into();
    theirs.info.name = "theirs".into();
    let opened = Opened {
        session: Session { user: "me".into(), session: "s2".into() },
        first_id: 5_000_000,
        snapshot: Snapshot { revision: 7, project: theirs, locks: vec![lock(Target::Page(a), "s9")], ..Default::default() },
        rights: Vec::new(),
    };
    let (new, apply) = sh.reopen(opened, &prj);
    assert_eq!((new.name.as_str(), new.session.session.as_str(), new.revision, new.id_end), ("plant", "s2", 7, 5_000_000 + ID_BLOCK));
    assert!(new.locks.iter().all(|l| l.session != "s2"), "the new session holds no lock yet");
    let out = apply(&prj);
    assert_eq!(out.pages[0].description, "mine A", "a change nobody else made stays (it locks again)");
    assert_eq!(out.pages[1].description, "theirs B");
    assert_eq!(out.info.name, "theirs");
    assert_eq!(out.next_id, 5_000_000);
    assert_eq!(new.unlocked_changes(&out), vec![Target::Page(a)]);
    let kept = Kept::capture(&sh.base, &prj, &out, KeptReason::Changed).unwrap();
    assert_eq!(kept.targets, vec![Target::Project, Target::Page(b)]);
}

#[test]
fn a_copy_starts_without_the_records_of_the_source() {
    let mut source = project();
    source.info.name = "Source".into();
    source.workflow.approvers = vec!["anna".into()];
    source.revisions.push(crate::model::revision::Revision { name: "A".into(), ..Default::default() });
    source.review.comments.push(crate::model::review::Comment { id: 9, text: "check".into(), ..Default::default() });
    crate::inspection::set(&mut source, "-F1", crate::inspection::Field::Insulation, "250").unwrap();

    let mut info = source.info.clone();
    info.name = "Copy".into();
    let copy = copy_of(&source, Some(info), false);
    assert_eq!(copy.info.name, "Copy");
    assert_eq!(copy.pages, source.pages);
    assert!(copy.review.is_empty() && copy.inspection.is_empty() && copy.revisions.is_empty());
    assert_eq!(copy.workflow, source.workflow, "settings stay");
    // The same but for the info and the records.
    let mut same = copy.clone();
    same.info = source.info.clone();
    same.review = source.review.clone();
    same.inspection = source.inspection.clone();
    same.revisions = source.revisions.clone();
    assert_eq!(same, source);

    assert_eq!(copy_of(&source, None, true), source);
}

#[test]
fn names_of_copies_are_free_and_valid() {
    assert_eq!(copy_name("Plant 1", &["Plant 1"]), "Plant 1 copy");
    assert_eq!(copy_name("Plant 1", &["Plant 1", "plant 1 COPY", "Plant 1 copy 2"]), "Plant 1 copy 3");
    // At most 64 characters.
    let long = "x".repeat(64);
    let name = copy_name(&long, &[&long]);
    assert_eq!(name, format!("{} copy", "x".repeat(59)));
    assert!(valid_name(&name));
    assert_eq!(properties_path("Plant 1"), "/api/v1/projects/Plant%201/properties");
    assert_eq!(copy_path("Plant 1"), "/api/v1/projects/Plant%201/copy");
}

#[test]
fn older_servers_and_clients_understand_each_other() {
    // A list entry of a server without creation records.
    let old: ProjectSummary = serde_json::from_str(r#"{"name":"p","title":"P","pages":2,"revision":3,"users":[],"rights":["view"]}"#).unwrap();
    assert_eq!((old.meta.clone(), old.copied_from.clone()), (ProjectMeta::default(), None));
    let json = serde_json::to_string(&old).unwrap();
    assert!(!json.contains("created") && !json.contains("copied_from"), "{json}");
    // The answer about the properties has the record of the list, flat.
    let props = ProjectProperties { meta: ProjectMeta::created("anna", 5), copied_from: Some(CopySource { name: "p".into(), revision: 3 }), ..Default::default() };
    let json = serde_json::to_value(&props).unwrap();
    assert_eq!((json["created_by"].as_str(), json["copied_from"]["revision"].as_u64()), (Some("anna"), Some(3)));
    assert_eq!(serde_json::from_value::<ProjectProperties>(json).unwrap(), props);
    let copy = CopyRequest { name: "p copy".into(), user: "ben".into(), ..Default::default() };
    assert_eq!(serde_json::to_string(&copy).unwrap(), r#"{"name":"p copy","user":"ben"}"#);
}

/// A paste on a page the user holds a lock for gives the devices ids, which needs no
/// project lock, and a merge keeps them.
#[test]
fn device_ids_need_no_project_lock_and_survive_a_merge() {
    let (sh, mut prj) = shared(Vec::new());
    let tag = "-K77".to_string();
    let sym = crate::model::SymbolInst { id: prj.new_id(), sym: "coil".into(), tag: tag.clone(), ..Default::default() };
    prj.pages[0].symbols.push(sym);
    prj.sync_device_ids();
    assert!(prj.device_id(&tag).is_some());
    assert!(!sh.unlocked_changes(&prj).contains(&Target::Project));
    let page = prj.pages[0].id;
    let owned = Owned { project: false, pages: [page].into() };
    let out = merge(&sh.base, &prj, &owned);
    assert_eq!(out.device_id(&tag), prj.device_id(&tag));
}

/// A project with a custom text property of symbols and of the project, a symbol on each page.
fn project_with_rows() -> (Project, crate::properties::PropId) {
    use crate::properties::{self, DataType, ObjectClass, PropDef};
    let mut prj = project();
    for (i, page) in prj.pages.iter_mut().enumerate() {
        page.symbols.push(crate::model::SymbolInst { id: 100 + i as u64, sym: "coil".into(), tag: format!("-K{i}"), ..Default::default() });
    }
    prj.normalize();
    properties::define(&mut prj, PropDef { key: "user.note".into(), name: "Note".into(), class: ObjectClass::Function, ty: DataType::Text, ..Default::default() }).unwrap();
    properties::define(&mut prj, PropDef { key: "user.project_note".into(), name: "Project note".into(), class: ObjectClass::Project, ty: DataType::Text, ..Default::default() }).unwrap();
    let id = properties::all_defs(&prj).find(|d| d.key == "user.note").unwrap().id;
    (prj, id)
}

#[test]
fn a_row_of_a_symbol_is_a_change_of_its_page_and_a_row_of_the_project_one_of_the_project() {
    use crate::properties::{self, Object};
    let (a, _) = project_with_rows();
    let (_, p2) = ids(&a);
    let mut b = a.clone();
    properties::set(&mut b, &Object::Function(101), "user.note", "x").unwrap();
    assert_eq!(changes(&a, &b), [Target::Page(p2)].into(), "only the page of the symbol");
    let mut c = a.clone();
    properties::set(&mut c, &Object::Project, "user.project_note", "x").unwrap();
    assert_eq!(changes(&a, &c), [Target::Project].into());
    assert!(!same_data(&a, &c) && same_data(&a, &b));
}

#[test]
fn rows_are_merged_by_object_and_property_from_the_side_that_owns_them() {
    use crate::properties::{self, Object};
    let (base, note) = project_with_rows();
    let (_, p2) = ids(&base);
    // The server has a row on page 1 and the project; I hold the lock of page 2 and wrote there.
    let mut theirs = base.clone();
    properties::set(&mut theirs, &Object::Function(100), "user.note", "theirs on page 1").unwrap();
    properties::set(&mut theirs, &Object::Project, "user.project_note", "theirs").unwrap();
    let mut mine = base.clone();
    properties::set(&mut mine, &Object::Function(101), "user.note", "mine on page 2").unwrap();
    properties::set(&mut mine, &Object::Function(100), "user.note", "mine on page 1 (not locked)").unwrap();
    properties::set(&mut mine, &Object::Project, "user.project_note", "mine (not locked)").unwrap();
    let out = merge(&theirs, &mine, &Owned { project: false, pages: [p2].into() });
    let text = |out: &Project, object: u64| out.property_rows.get(object, note, 0).map(|v| v.to_text());
    assert_eq!(text(&out, 101).as_deref(), Some("mine on page 2"));
    assert_eq!(text(&out, 100).as_deref(), Some("theirs on page 1"));
    assert_eq!(properties::get(&out, &Object::Project, "user.project_note"), "theirs");
    // With the project lock the project row is mine; page 1 is still theirs.
    let out = merge(&theirs, &mine, &Owned { project: true, pages: [p2].into() });
    assert_eq!(properties::get(&out, &Object::Project, "user.project_note"), "mine (not locked)");
    assert_eq!(text(&out, 100).as_deref(), Some("theirs on page 1"));
    // A row I removed on my page is removed in the result.
    let mut cleared = mine.clone();
    properties::set(&mut cleared, &Object::Function(101), "user.note", "").unwrap();
    let out = merge(&mine, &cleared, &Owned { project: false, pages: [p2].into() });
    assert_eq!(text(&out, 101), None);
}

#[test]
fn rows_of_many_pages_are_compared_by_page() {
    use crate::properties::{self, Object};
    let (mut a, _) = project_with_rows();
    for i in 0..300u64 {
        let id = 1000 + 3 * i;
        let mut pg = Page::new(id, &format!("p{i}"), "", crate::model::PageKind::Schematic);
        pg.symbols.push(crate::model::SymbolInst { id: id + 1, sym: "coil".into(), tag: format!("-Q{i}"), ..Default::default() });
        a.pages.push(pg);
    }
    a.normalize();
    for i in 0..300u64 {
        properties::set(&mut a, &Object::Function(1001 + 3 * i), "user.note", "x").unwrap();
    }
    let mut b = a.clone();
    assert!(changes(&a, &b).is_empty());
    properties::set(&mut b, &Object::Function(1001 + 3 * 123), "user.note", "y").unwrap();
    assert_eq!(changes(&a, &b), [Target::Page(1000 + 3 * 123)].into());
    // Merged: the page I own brings its row, the others stay as the server has them.
    let merged = merge(&a, &b, &Owned { project: false, pages: [1000 + 3 * 123].into() });
    assert_eq!(properties::get(&merged, &Object::Function(1001 + 3 * 123), "user.note"), "y");
    assert_eq!(properties::get(&merged, &Object::Function(1001 + 3 * 7), "user.note"), "x");
}

/// Roadmap 2.2b decision 10: two sides gave the same device tag two ids; the merge joins them
/// into the one of the server (theirs win), and the rows of the tag sit under it.
#[test]
fn equal_names_with_two_ids_are_joined_into_the_id_of_theirs() {
    let base = project();
    let place = |prj: &mut Project, page: usize, id: u64| {
        let sym = crate::model::SymbolInst { id, sym: "coil".into(), tag: "-K90".into(), ..Default::default() };
        prj.pages[page].symbols.push(sym);
        prj.devices.entry("-K90".into()).or_default().description = format!("page {page}");
        prj.strips.entry("-K90".into()).or_default().spares = page as u32 + 1;
        prj.sync_device_ids();
    };
    let mut theirs = base.clone();
    place(&mut theirs, 0, 500);
    let mut mine = base.clone();
    mine.next_id = theirs.next_id + 100;
    place(&mut mine, 1, 501);
    let (theirs_id, mine_id) = (theirs.device_id("-K90").unwrap(), mine.device_id("-K90").unwrap());
    assert_ne!(theirs_id, mine_id, "the two sides gave two ids");
    let owned = Owned { project: false, pages: [mine.pages[1].id].into() };
    let out = merge(&theirs, &mine, &owned);
    assert_eq!(out.device_id("-K90"), Some(theirs_id));
    assert!(!out.object_ids().contains(&mine_id), "the id of mine is gone");
    assert_eq!((out.devices.id_of("-K90"), out.strips.id_of("-K90")), (Some(theirs_id), Some(theirs_id)));
    assert!(out.device_tables_agree());
    assert_eq!(out.devices.len(), 1);
}

#[test]
fn roles_give_their_rights_per_function() {
    use FunctionRight::*;
    assert_eq!(ProjectRole::Viewer.function_rights(), [Export]);
    assert_eq!(ProjectRole::Reviewer.function_rights(), [Export]);
    assert_eq!(ProjectRole::Editor.function_rights(), [EditLibrary, EditParts, Generate, Export]);
    assert_eq!(ProjectRole::Manager.function_rights(), FunctionRight::ALL);
    assert_eq!(ProjectRole::Admin.function_rights(), FunctionRight::ALL);
    for role in ProjectRole::ALL {
        assert_eq!(FunctionRight::role(role.name()), Some(role.function_rights()));
        assert_eq!(FunctionRight::role(&format!(" {} ", role.name().to_uppercase())), Some(role.function_rights()), "the name of a role in any case");
        let rights = Rights::of_role(role);
        assert!(FunctionRight::ALL.iter().all(|r| rights.may_function(*r) == role.function_rights().contains(r)));
        assert!(ProjectRight::ALL.iter().all(|r| rights.may(*r) == role.rights().contains(r)));
    }
    assert_eq!(FunctionRight::ROLES, ProjectRight::ROLES);
    assert!(FunctionRight::role("nobody").is_none());
    assert!(FunctionRight::ALL.iter().all(|r| !r.server_wide()));
}

#[test]
fn function_rights_are_found_by_their_names() {
    for r in FunctionRight::ALL {
        assert_eq!(FunctionRight::from_name(r.name()), Some(*r));
        assert_eq!(serde_json::to_string(r).unwrap(), format!("\"{}\"", r.name()), "stored by the name it is found by");
        assert_eq!(serde_json::from_str::<FunctionRight>(&format!("\"{}\"", r.name())).unwrap(), *r);
    }
    assert!(FunctionRight::from_name("no_such_right").is_none());
}

#[test]
fn rights_by_default_allow_everything() {
    let rights = Rights::default();
    assert!(ProjectRight::ALL.iter().all(|r| rights.may(*r)));
    assert!(FunctionRight::ALL.iter().all(|r| rights.may_function(*r)));
    let before = project();
    let mut after = before.clone();
    after.info.name = "Changed".into();
    after.pages[0].description = "Changed".into();
    assert!(rights.refused(&before, &after).is_none());
}

#[test]
fn a_change_needs_the_right_of_what_it_changes() {
    let only = |r: &[ProjectRight]| Rights { project: Some(r.iter().copied().collect()), functions: None };
    let before = project();
    let mut page = before.clone();
    page.pages[0].description = "Changed".into();
    let mut info = before.clone();
    info.info.name = "Changed".into();
    let pages = only(&[ProjectRight::EditPages]);
    let data = only(&[ProjectRight::EditProject]);
    assert!(pages.refused(&before, &page).is_none());
    assert!(data.refused(&before, &info).is_none());
    let e = data.refused(&before, &page).expect("a page needs edit_pages");
    assert_eq!(crate::error_kind::kind_of(&e), crate::error_kind::ErrorKind::Refused);
    assert!(pages.refused(&before, &info).is_some(), "the project data needs edit_project");
    assert!(only(&[]).refused(&before, &before).is_none(), "no change needs no right");
    let mut reviewed = before.clone();
    let page = reviewed.pages[0].id;
    crate::review::add_comment(&mut reviewed, page, crate::geom::p(1.0, 1.0), "me", "", "check fuse");
    assert!(only(&[ProjectRight::View]).refused(&before, &reviewed).is_some(), "a comment needs the right to review");
    assert!(only(&[ProjectRight::Review]).refused(&before, &reviewed).is_none());
    assert!(pages.refused(&before, &reviewed).is_none(), "who edits may review");
    let mut marked = before.clone();
    crate::revision::add_checkpoint(&mut marked, "before the test", "2026-01-01", "me", "").unwrap();
    assert!(Rights::of_role(ProjectRole::Editor).refused(&before, &marked).is_none(), "a checkpoint releases nothing");
    marked.revisions.push(crate::revision::Revision { name: "Z".into(), ..Default::default() });
    assert!(Rights::of_role(ProjectRole::Editor).refused(&before, &marked).is_some(), "a revision needs the right to release");
    assert!(Rights::of_role(ProjectRole::Manager).refused(&before, &marked).is_none());
    assert_eq!(crate::error_kind::kind_of(&refusal(FunctionRight::Export.title())), crate::error_kind::ErrorKind::Refused);
}

/// Roadmap 4.11: the revision marking and the approval workflow need the right to release by what changed, also when
/// no command names them (the marker look and the workflow are open gestures of the editor).
#[test]
fn the_marking_and_the_workflow_need_the_right_to_release() {
    let (editor, manager) = (Rights::of_role(ProjectRole::Editor), Rights::of_role(ProjectRole::Manager));
    let before = project();
    let mut marker = before.clone();
    marker.revision_marking.marker.size = 5.0;
    let mut workflow = before.clone();
    workflow.workflow.approvers.push("Kim".into());
    for after in [&marker, &workflow] {
        let e = editor.refused(&before, after).expect("needs the right to release");
        assert_eq!(crate::error_kind::kind_of(&e), crate::error_kind::ErrorKind::Refused);
        assert!(manager.refused(&before, after).is_none());
    }
}

/// Roadmap 4.11: the rights per function follow from what the server grants, not from the role of the user, which may
/// belong to other projects; two limits together allow what both allow.
#[test]
fn the_rights_of_a_server_and_of_a_role_only_take_away() {
    use ProjectRight::*;
    let functions = |granted: &[ProjectRight]| Rights::of_server(granted, Some(ProjectRole::Admin)).functions.unwrap().into_iter().collect::<Vec<_>>();
    assert_eq!(functions(&[View]), ProjectRole::Viewer.function_rights());
    assert_eq!(functions(&[View, Review]), ProjectRole::Reviewer.function_rights());
    assert_eq!(functions(&[View, EditPages]).len(), ProjectRole::Editor.function_rights().len());
    assert!(functions(ProjectRole::Manager.rights()).contains(&FunctionRight::Release));
    assert_eq!(Rights::of_server(&[], None), Rights::default(), "an old server without accounts");
    assert_eq!(Rights::of_server(&[], Some(ProjectRole::Viewer)), Rights::of_role(ProjectRole::Viewer));
    let (viewer, admin) = (Rights::of_role(ProjectRole::Viewer), Rights::of_role(ProjectRole::Admin));
    assert_eq!(admin.and(&viewer), viewer);
    assert_eq!(viewer.and(&admin), viewer);
    assert_eq!(Rights::default().and(&viewer), viewer);
}
