use super::*;
use openecraft_core::store::ProjectStore;
// uses of the module

/// The editor with the demo project open on its second page.
fn app() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    app.closed = false;
    app.session.analysis = openecraft_analysis::builtin_analysis(&app.session.prj);
    app.session.page = 1;
    (app, ctx)
}

fn layouts(dxf: &str) -> usize {
    dxf.matches("AcDbLayout").count()
}

#[test]
fn sheets_of_all_pages_from_the_export_form() {
    let (mut app, ctx) = app();
    let e = app.plugins.exporter("dxf").cloned().unwrap();
    app.run_exporter(&ctx, &e, None);
    let (e, lang, mut texts) = app.export_form.take().expect("the form of the DXF export");
    let current = app.session.prj.pages[1].name.clone();
    let field = |name: &str| e.params.iter().position(|p| p.name == name).unwrap();
    assert_eq!(texts[field("page")], current, "the form starts with the current page");
    // Sheets with the page cleared: every page in one drawing.
    texts[field("page")].clear();
    texts[field("sheets")] = "true".into();
    let (name, args) = app.export_form_args(&e, lang.as_deref(), &texts).unwrap();
    assert!(!args.contains_key("page") && !name.contains("_page_"), "{name} {args:?}");
    let run = |args: &Map<String, serde_json::Value>| match (e.run)(&app.session.prj, &app.session.analysis, &Args(args)).unwrap().content {
        openecraft_api::Export::Text(t) => t,
        openecraft_api::Export::Binary(_) => panic!("DXF is text"),
    };
    let all = run(&args);
    let pages: Vec<usize> = (0..app.session.prj.pages.len()).collect();
    assert_eq!(layouts(&all), layouts(&openecraft_dwg::dwg::sheets_dxf(&app.session.prj, &app.session.analysis, &pages, true).unwrap()));
    // With the page kept, that page alone, named in the file name.
    texts[field("page")] = current.clone();
    let (name, args) = app.export_form_args(&e, lang.as_deref(), &texts).unwrap();
    assert_eq!(args["page"], current.as_str());
    assert!(name.ends_with(&format!("_page_{current}.dxf")), "{name}");
    assert!(layouts(&run(&args)) < layouts(&all));
    // Without the form the current page is exported as before.
    let (name, args) = app.export_args(&e, None, Map::new(), true);
    assert_eq!(args["page"], current.as_str());
    assert!(name.contains("_page_"));
}

#[test]
fn opening_a_newer_project_keeps_the_open_one() {
    use openecraft_core::model::NEWEST_FORMAT;
    let (mut app, ctx) = app();
    app.session.file_name = Some("open.oec".into());
    let prj = openecraft_core::sample::demo_project();
    let text = prj.to_json().replacen(&format!("\"format\": {},", prj.file_format().number()), &format!("\"format\": {},", (NEWEST_FORMAT + 1).number()), 1);
    // A project file, and a folder picked in the browser.
    let folder: Vec<(String, Vec<u8>)> = openecraft_core::storage::split(&prj).unwrap().into_iter()
        .map(|(name, content)| {
            if name != openecraft_core::storage::INDEX {
                return (format!("plant/{name}"), content);
            }
            let mut index: serde_json::Value = serde_json::from_slice(&content).unwrap();
            index["project"]["format"] = (NEWEST_FORMAT + 1).into();
            ("plant/plant.oecp".into(), serde_json::to_vec(&index).unwrap())
        })
        .collect();
    for (name, bytes, folder) in [("newer.oec", text.into_bytes(), None), ("plant.oecp", Vec::new(), Some(folder))] {
        let mut loaded = Loaded { purpose: Purpose::Project, name: name.into(), bytes, folder, handle: None };
        let pages = app.session.prj.pages.len();
        app.open_loaded_project(&ctx, &mut loaded, false);
        assert_eq!(app.session.prj.pages.len(), pages, "{name}");
        assert_eq!(app.session.file_name.as_deref(), Some("open.oec"), "{name}");
        assert!(!app.editor.read_only, "{name}");
        let message = app.messages.last().unwrap();
        assert!(message.level == crate::style::Level::Error && message.detail.contains("newer version"), "{name}: {}", message.detail);
        app.messages.clear();
    }
}

/// A project file of format 0.
const OLD: &str = r#"{ "info": { "name": "Old" }, "pages": [], "next_id": 1 }"#;

/// A folder of its own for the test with the project file `<stem>.oec` of format 0 in it.
fn older_file(test: &str, stem: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("openecraft-upgrade-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{stem}.oec"));
    std::fs::write(&file, OLD).unwrap();
    (dir, file)
}

fn load(file: &std::path::Path, purpose: Purpose) -> Loaded {
    Loaded { purpose, name: file.display().to_string(), bytes: std::fs::read(file).unwrap(), folder: None, handle: None }
}

#[test]
fn an_older_project_opens_only_after_the_upgrade_is_agreed() {
    let (dir, file) = older_file("agree", "old");
    let backup = dir.join("old.oec.format0.bak");
    let (mut app, ctx) = app();
    app.session.file_name = Some("open.oec".into());
    let name = app.session.prj.info.name.clone();
    // Cancel: the open project, its file and the older file stay as they were, no copy is made.
    app.open_loaded_project(&ctx, &mut load(&file, Purpose::Project), false);
    let up = app.upgrade.discard().expect("the question waits");
    assert!(up.question.contains("old.oec.format0.bak"), "{}", up.question);
    (up.decline)(&mut app);
    assert_eq!((app.session.prj.info.name.as_str(), app.session.file_name.as_deref()), (name.as_str(), Some("open.oec")));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD);
    assert!(!backup.exists());
    // Upgrade: the original as it was read is kept beside it, then the project opens, even
    // when the file changed while the question waited.
    app.open_loaded_project(&ctx, &mut load(&file, Purpose::Project), false);
    std::fs::write(&file, "changed meanwhile").unwrap();
    let up = app.upgrade.discard().unwrap();
    app.messages.clear();
    app.agree_upgrade(&ctx, up);
    assert_eq!(app.messages.len(), 1, "one message: {:?}", app.messages.iter().map(|m| &m.text).collect::<Vec<_>>());
    assert_eq!(app.session.prj.info.name, "Old");
    assert_eq!(app.session.file_name.as_deref(), Some(file.display().to_string().as_str()));
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), OLD);
    // A project of the current format opens without the question.
    let current = dir.join("current.oec");
    std::fs::write(&current, openecraft_core::sample::demo_project().to_json()).unwrap();
    app.messages.clear();
    app.open_loaded_project(&ctx, &mut load(&current, Purpose::Project), false);
    assert!(app.upgrade.pending().is_none());
    assert_eq!(app.messages.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["Opened current.oec"]);
    assert_eq!(app.session.file_name.as_deref(), Some(current.display().to_string().as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_window_of_an_older_project_opens_after_the_upgrade() {
    let (dir, file) = older_file("window", "old");
    let (mut app, ctx) = app();
    let windows = app.parked.len();
    app.open_loaded_project(&ctx, &mut load(&file, Purpose::ProjectInWindow), true);
    assert_eq!(app.parked.len(), windows);
    let up = app.upgrade.discard().unwrap();
    app.agree_upgrade(&ctx, up);
    assert_eq!(app.parked.len(), windows + 1);
    assert!(dir.join("old.oec.format0.bak").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_older_project_whose_original_cannot_be_kept_is_not_opened() {
    // The name of the copy is longer than file systems allow (255 characters).
    let (dir, file) = older_file("fail", &"x".repeat(243));
    let (mut app, ctx) = app();
    app.session.file_name = Some("open.oec".into());
    let pages = app.session.prj.pages.len();
    app.open_loaded_project(&ctx, &mut load(&file, Purpose::Project), false);
    let up = app.upgrade.discard().unwrap();
    app.agree_upgrade(&ctx, up);
    assert_eq!((app.session.prj.pages.len(), app.session.file_name.as_deref()), (pages, Some("open.oec")));
    assert!(app.messages.last().is_some_and(|m| m.level == crate::style::Level::Error), "{:?}", app.messages.last().map(|m| &m.text));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_picked_folder_of_an_older_format_asks_and_keeps_no_copy() {
    let folder: Vec<(String, Vec<u8>)> = openecraft_core::storage::split(&openecraft_core::sample::demo_project()).unwrap().into_iter()
        .map(|(name, content)| {
            if name != openecraft_core::storage::INDEX {
                return (format!("plant/{name}"), content);
            }
            let mut index: serde_json::Value = serde_json::from_slice(&content).unwrap();
            index["project"]["format"] = 2.into();
            ("plant/plant.oecp".into(), serde_json::to_vec(&index).unwrap())
        })
        .collect();
    let (mut app, ctx) = app();
    app.session.file_name = Some("open.oec".into());
    let mut loaded = Loaded { purpose: Purpose::Project, name: "plant.oecp".into(), bytes: Vec::new(), folder: Some(folder), handle: None };
    app.open_loaded_project(&ctx, &mut loaded, false);
    let up = app.upgrade.discard().expect("the question waits");
    assert!(matches!(up.keep, Keep::Stays) && up.conv.from == 2);
    assert_eq!(app.session.file_name.as_deref(), Some("open.oec"));
    app.agree_upgrade(&ctx, up);
    assert_eq!(app.session.file_name, None, "saving downloads a project file");
}

#[test]
fn an_older_project_with_a_backup_of_another_original_keeps_its_own() {
    let (dir, file) = older_file("other-backup", "old");
    std::fs::write(dir.join("old.oec.format0.bak"), "the first original").unwrap();
    let (mut app, ctx) = app();
    app.open_loaded_project(&ctx, &mut load(&file, Purpose::Project), false);
    let up = app.upgrade.discard().unwrap();
    assert!(up.question.contains("old.oec.format0.1.bak"), "{}", up.question);
    app.agree_upgrade(&ctx, up);
    assert_eq!(std::fs::read_to_string(dir.join("old.oec.format0.bak")).unwrap(), "the first original");
    assert_eq!(std::fs::read_to_string(dir.join("old.oec.format0.1.bak")).unwrap(), OLD);
    // The same original again: its backup is kept once.
    app.open_loaded_project(&ctx, &mut load(&file, Purpose::Project), false);
    let up = app.upgrade.discard().unwrap();
    assert!(up.question.contains("old.oec.format0.1.bak"), "{}", up.question);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file dropped onto the window, as the desktop hands it over.
#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn dropped(path: std::path::PathBuf) -> egui::DroppedFileHandle {
    std::sync::Arc::new(Dropped(path))
}

#[test]
fn a_project_file_or_folder_dropped_onto_the_window_opens() {
    let dir = std::env::temp_dir().join(format!("openecraft-drop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut prj = openecraft_core::sample::demo_project();
    prj.info.name = "Dropped file".into();
    let file = dir.join("dropped.oec");
    std::fs::write(&file, prj.to_json()).unwrap();
    prj.info.name = "Dropped folder".into();
    let manifest = dir.join("folder").join("Dropped.oecproj");
    openecraft_core::store::ProjectFolderStore::create(&manifest, &prj).unwrap();
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    std::fs::write(dir.join("photo.png"), "x").unwrap();

    let (mut app, ctx) = app();
    // Other files are named, the project stays.
    let (before, file_before) = (app.session.prj.clone(), app.session.file_name.clone());
    app.open_dropped(&ctx, vec![dropped(dir.join("notes.txt"))], None);
    app.poll_loaded(&ctx);
    assert_eq!(app.session.prj, before);
    assert_eq!(app.session.file_name, file_before);
    assert!(app.messages.last().unwrap().text.starts_with("notes.txt is not a project"));
    app.open_dropped(&ctx, vec![dropped(dir.join("notes.txt")), dropped(dir.join("photo.png"))], None);
    assert!(app.messages.last().unwrap().text.starts_with("notes.txt, photo.png are not projects"), "{}", app.messages.last().unwrap().text);
    assert_eq!(app.session.prj, before);
    // The first project among the dropped files opens.
    app.open_dropped(&ctx, vec![dropped(dir.join("notes.txt")), dropped(file.clone())], None);
    app.poll_loaded(&ctx);
    assert_eq!(app.session.prj.info.name, "Dropped file");
    assert_eq!(app.session.file_name.as_deref(), Some(file.display().to_string().as_str()));
    // A dropped folder opens the project folder in it.
    app.open_dropped(&ctx, vec![dropped(dir.join("folder"))], None);
    app.poll_loaded(&ctx);
    assert!(app.reading.is_some(), "a project folder is read beside the window");
    app.finish_reading(&ctx);
    assert_eq!(app.session.prj.info.name, "Dropped folder");
    assert_eq!(app.session.file_name.as_deref(), Some(manifest.display().to_string().as_str()));

    // With unsaved changes the question comes first.
    let (mut app, ctx) = self::app();
    app.session.prj.test_edit().info.company = "Changed".into();
    app.session.commit(true);
    assert!(app.session.dirty());
    app.open_dropped(&ctx, vec![dropped(file.clone())], None);
    assert!(matches!(app.discard.pending(), Some(Replace::Dropped(..))));
    assert_eq!(app.session.prj.info.company, "Changed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_dropped_project_replaces_the_project_of_the_window_it_lands_on() {
    use crate::projects::MAIN;
    let dir = std::env::temp_dir().join(format!("openecraft-drop-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut prj = Project::new_default();
    let (first, again) = (dir.join("first.oec"), dir.join("again.oec"));
    prj.info.name = "Dropped first".into();
    std::fs::write(&first, prj.to_json()).unwrap();
    prj.info.name = "Dropped again".into();
    std::fs::write(&again, prj.to_json()).unwrap();

    let (mut app, ctx) = app();
    app.own_windows = true;
    let mut second = Project::new_default();
    second.info.name = "Second".into();
    app.open_project_window(second, None);
    let n = *app.projects.ids().last().unwrap();
    let window = app.shell.windows.of_project(n).unwrap();
    // The window of the second project is in front; dropped onto the main window, the
    // main project is replaced.
    app.projects.focus(&app.shell.windows, Some(window));
    app.activate(n);
    app.open_dropped(&ctx, vec![dropped(first.clone())], None);
    app.poll_loaded(&ctx);
    assert_eq!((app.current, app.projects.front), (MAIN, MAIN));
    assert_eq!(app.session.prj.info.name, "Dropped first");
    assert_eq!(app.project_label(n), "Second");
    // Dropped onto the window of the second project, that one is replaced.
    app.open_dropped(&ctx, vec![dropped(again.clone())], Some(window));
    app.poll_loaded(&ctx);
    assert_eq!(app.current, n);
    assert_eq!(app.session.prj.info.name, "Dropped again");
    assert_eq!(app.project_label(MAIN), "Dropped first");
    // A window of panes of the project in front replaces that one.
    let nav = Pane::Navigator(crate::dock::LeftTab::Devices);
    let panes = app.shell.windows.open(&mut app.dock, nav).unwrap();
    app.bring_to_front(MAIN);
    app.open_dropped(&ctx, vec![dropped(again.clone())], Some(panes));
    app.poll_loaded(&ctx);
    assert_eq!((app.current, app.session.prj.info.name.as_str()), (MAIN, "Dropped again"));
    // A window of panes of two projects (the page shows the main one, the navigator the one
    // in front) is named, nothing is replaced.
    assert!(app.shell.windows.move_to(&mut app.dock, Pane::Page, panes));
    app.bring_to_front(n);
    let messages = app.messages.len();
    app.open_dropped(&ctx, vec![dropped(first.clone())], Some(panes));
    app.poll_loaded(&ctx);
    assert_eq!(app.project_label(n), "Dropped again");
    assert_eq!(app.project_label(MAIN), "Dropped again");
    assert!(app.messages.last().unwrap().text.contains("several projects"));
    // A window that is gone takes what was dropped onto it along.
    app.open_dropped(&ctx, vec![dropped(first.clone())], Some(panes + 100));
    assert_eq!(app.messages.len(), messages + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_question_about_a_drop_onto_a_window_is_about_the_project_of_that_window() {
    use crate::projects::MAIN;
    let dir = std::env::temp_dir().join(format!("openecraft-drop-question-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.oec");
    let mut prj = Project::new_default();
    prj.info.name = "Dropped B".into();
    std::fs::write(&file, prj.to_json()).unwrap();

    let (mut app, ctx) = app();
    app.own_windows = true;
    let mut second = Project::new_default();
    second.info.name = "Second".into();
    app.open_project_window(second, None);
    let n = *app.projects.ids().last().unwrap();
    let window = app.shell.windows.of_project(n).unwrap();
    app.bring_to_front(n);
    app.session.prj.test_edit().info.company = "Unsaved".into();
    app.session.commit(true);
    app.open_dropped(&ctx, vec![dropped(file.clone())], Some(window));
    assert!(matches!(app.discard.pending(), Some(Replace::Dropped(p, ..)) if *p == n));
    // The question is answered in the main window: the main project comes to the front.
    app.bring_to_front(MAIN);
    let main_before = app.session.prj.clone();
    // A drop meanwhile leaves the question as it is.
    app.open_dropped(&ctx, vec![dropped(file.clone())], None);
    assert!(app.messages.last().unwrap().text.contains("Answer the open question first"));
    assert!(matches!(app.discard.pending(), Some(Replace::Dropped(p, ..)) if *p == n));
    assert_eq!(app.current, MAIN);
    // Discard: the project of the window is replaced, the main one stays.
    let r = app.discard.discard().unwrap();
    app.perform(&ctx, r);
    app.poll_loaded(&ctx);
    assert_eq!(app.project_label(n), "Dropped B");
    app.bring_to_front(MAIN);
    assert_eq!(app.session.prj, main_before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_drop_never_replaces_an_action_waiting_for_its_answer() {
    let (mut app, ctx) = app();
    let file = std::env::temp_dir().join(format!("openecraft-drop-close-{}.oec", std::process::id()));
    std::fs::write(&file, Project::new_default().to_json()).unwrap();
    app.session.prj.test_edit().info.company = "Unsaved".into();
    app.session.commit(true);
    app.request_replace(&ctx, Replace::Close { restart: false });
    let (current, front) = (app.current, app.projects.front);
    app.open_dropped(&ctx, vec![dropped(file.clone())], None);
    assert!(matches!(app.discard.pending(), Some(Replace::Close { .. })));
    assert_eq!((app.current, app.projects.front), (current, front));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn copy_project_names_the_file_after_the_copy_and_holds_what_the_scope_takes() {
    use openecraft_core::project_copy::Scope;
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::CopyProject);
    let (project, mut c) = app.copy_project.clone().expect("the dialog opens");
    assert_eq!(project, app.current);
    assert_eq!((c.name.as_str(), c.scope), ("Demo conveyor copy", Scope::Full));
    assert!(c.problem().is_none());
    // Any name will do; the file gets `_` in place of the characters file systems refuse.
    c.name = "Line <4>: A/B".into();
    assert!(c.problem().is_none());
    assert_eq!(c.file_name("oec"), "Line _4__ A_B.oec");
    assert_eq!(c.copy(&app.session.prj).unwrap().info.name, "Line <4>: A/B");
    c.name = "  ".into();
    assert!(c.problem().is_some() && c.copy(&app.session.prj).is_err());

    // The copy holds only what the scope takes; the open project stays.
    let dir = std::env::temp_dir().join(format!("openecraft-copy-dialog-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let before = app.session.prj.clone();
    for scope in Scope::ALL {
        c = CopyProject { name: format!("Copy {}", scope.key()), scope };
        let path = dir.join(c.file_name("oec"));
        app.write_copy(&ctx, &c, Some(path.display().to_string()));
        let (copy, _, _) = openecraft_core::projects::read_path(&path).unwrap();
        assert_eq!(copy.info.name, c.name);
        assert!(copy.pages.iter().all(|p| scope.keeps(p.kind)) || scope == Scope::HeaderOnly, "{scope:?}");
        let expected = openecraft_core::project_copy::copy(&before, scope).pages.len();
        assert_eq!(copy.pages.len(), expected, "{scope:?}");
    }
    assert!(app.messages.last().unwrap().text.contains("Copy interactive.oec"));
    // A project folder goes into a folder of its own: the folder chosen holds files.
    c.name = "Folder copy".into();
    app.write_copy(&ctx, &c, Some(dir.join("Folder copy.oecproj").display().to_string()));
    assert!(dir.join("Folder copy").join("Folder copy.oecproj").is_file());
    assert!(!dir.join("Folder copy.oecproj").exists());
    assert_eq!(app.session.prj, before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_never_writes_over_the_open_project_or_another_file() {
    let (mut app, ctx) = app();
    let dir = std::env::temp_dir().join(format!("openecraft-copy-over-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let own = dir.join("Plant.oec");
    let saved = app.session.prj.to_json();
    std::fs::write(&own, &saved).unwrap();
    app.session.file_name = Some(own.display().to_string());
    let c = CopyProject { name: "Plant".into(), scope: openecraft_core::project_copy::Scope::HeaderOnly };
    app.write_copy(&ctx, &c, Some(own.display().to_string()));
    assert_eq!(std::fs::read_to_string(&own).unwrap(), saved, "the open project's file is unchanged");
    assert!(app.messages.last().unwrap().text.contains("nothing was written over"));
    // Nor the index of a split project.
    let index = dir.join("split").join("Plant.oecp");
    openecraft_core::store::FolderStore::create(&index, &app.session.prj).unwrap();
    let files = std::fs::read_dir(index.parent().unwrap()).unwrap().count();
    app.write_copy(&ctx, &c, Some(index.display().to_string()));
    assert_eq!(std::fs::read_dir(index.parent().unwrap()).unwrap().count(), files);
    assert!(openecraft_core::projects::read_path(&index).unwrap().0.pages.len() > 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_copy_dialog_copies_the_project_it_was_opened_for_and_closes_with_it() {
    let (mut app, ctx) = app();
    app.own_windows = true;
    app.run(&ctx, Cmd::CopyProject);
    let mut other = Project::new_default();
    other.info.name = "Other".into();
    app.open_project_window(other, None);
    let n = *app.projects.ids().last().unwrap();
    app.activate(n);
    // The dialog is drawn while the other project is in front: it stays the dialog of the first.
    ctx.run_ui(egui::RawInput::default(), |ui| app.copy_project_window(ui.ctx())).drop_without_applying_deltas();
    let (project, c) = app.copy_project.clone().expect("still open");
    assert_eq!((project, c.name.as_str()), (crate::projects::MAIN, "Demo conveyor copy"));
    // Copied with the other project in front, the copy is of the first.
    let dir = std::env::temp_dir().join(format!("openecraft-copy-bound-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("bound.oec");
    app.copy_with(&ctx, project, &c, Some(path.display().to_string()));
    assert_eq!(app.current, n, "the project in front stays");
    let (copy, _, _) = openecraft_core::projects::read_path(&path).unwrap();
    assert_eq!((copy.info.name.as_str(), copy.pages.len()), ("Demo conveyor copy", openecraft_core::sample::demo_project().pages.len()));
    let _ = std::fs::remove_dir_all(&dir);
    // Its project is replaced: the dialog closes.
    app.activate(crate::projects::MAIN);
    app.replace_project(Project::new_default(), None);
    assert!(app.copy_project.is_none());
}

#[test]
fn files_named_after_a_project_with_dots_keep_them() {
    use crate::app::vault_ui::What;
    let (mut app, _) = app();
    app.session.prj.test_edit().info.name = "Plant 1.2".into();
    let erp = openecraft_integration::integration::CONNECTORS.iter().position(|c| c.id == "erp").unwrap();
    assert_eq!(app.vault_name_for(&What::Connector(erp)), "Plant 1.2_erp.csv");
    assert_eq!(app.vault_name_for(&What::Project), "Plant 1.2.oec");
    // An export keeps a name ending in what looks like an extension.
    app.session.prj.test_edit().info.name = "Cabinet.x.x".into();
    let e = app.plugins.exporter("dxf").cloned().unwrap();
    let (name, _) = app.export_args(&e, None, Map::new(), false);
    assert_eq!(name, "Cabinet.x.x.dxf");
}

#[test]
fn only_the_load_of_a_dropped_file_replaces_the_project_it_was_dropped_onto() {
    use crate::projects::MAIN;
    let dir = std::env::temp_dir().join(format!("openecraft-drop-load-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut prj = Project::new_default();
    let (dropped_file, opened) = (dir.join("dropped.oec"), dir.join("opened.oec"));
    prj.info.name = "Dropped".into();
    std::fs::write(&dropped_file, prj.to_json()).unwrap();
    prj.info.name = "Opened".into();
    std::fs::write(&opened, prj.to_json()).unwrap();

    let (mut app, ctx) = app();
    app.own_windows = true;
    let mut second = Project::new_default();
    second.info.name = "Second".into();
    app.open_project_window(second, None);
    let n = *app.projects.ids().last().unwrap();
    app.bring_to_front(MAIN);
    // The file dropped onto the second project's window is read while the main one is in front.
    app.open_loaded_project(&ctx, &mut load(&dropped_file, Purpose::Dropped(n)), false);
    assert_eq!((app.current, app.session.prj.info.name.as_str()), (n, "Dropped"));
    // A file opened afterwards (a drop whose read failed leaves nothing behind) replaces the
    // project in front.
    app.bring_to_front(MAIN);
    app.open_loaded_project(&ctx, &mut load(&opened, Purpose::Project), false);
    assert_eq!((app.current, app.session.prj.info.name.as_str()), (MAIN, "Opened"));
    assert_eq!(app.project_label(n), "Dropped");
    // A project in a new window never takes the project of a drop.
    let before = app.projects.ids().len();
    app.open_loaded_project(&ctx, &mut load(&opened, Purpose::ProjectInWindow), true);
    assert_eq!((app.projects.ids().len(), app.project_label(n).as_str()), (before + 1, "Dropped"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn snapshot(app: &App) -> Project {
    Project::clone(&app.session.prj)
}

fn file(purpose: Purpose, name: &str, bytes: impl Into<Vec<u8>>) -> Loaded {
    Loaded { purpose, name: name.into(), bytes: bytes.into(), folder: None, handle: None }
}

fn errors(app: &App) -> Vec<String> {
    app.messages.iter().filter(|m| m.level == crate::style::Level::Error).map(|m| m.text.clone()).collect()
}

/// Checks that `f` changed the project as one undo step named `command` whose undo and redo are exact.
fn one_named_step(app: &mut App, command: &str, f: impl FnOnce(&mut App)) {
    let (before, rev) = (snapshot(app), app.session.history.rev);
    app.messages.clear();
    f(app);
    assert_eq!(errors(app), Vec::<String>::new(), "{command}");
    let after = snapshot(app);
    assert_ne!(after, before, "{command} changed nothing");
    assert_eq!(app.session.history.rev, rev + 1, "{command}: one undo step");
    assert_eq!(app.session.history.log().entries().last().unwrap().txn.command, command);
    app.session.undo();
    assert_eq!(snapshot(app), before, "{command}: undo");
    app.session.redo();
    assert_eq!(snapshot(app), after, "{command}: redo");
}

/// Checks that `f` reported an error and changed nothing, not even by a step.
fn changes_nothing(app: &mut App, what: &str, f: impl FnOnce(&mut App)) {
    let (before, rev, writes) = (snapshot(app), app.session.history.rev, app.session.prj.writes());
    app.messages.clear();
    f(app);
    assert!(!errors(app).is_empty(), "{what}: no error told");
    assert!(snapshot(app) == before, "{what} changed the project");
    assert_eq!((app.session.history.rev, app.session.prj.writes()), (rev, writes), "{what} made a step or wrote");
}

const NETLIST: &str = r#"(export (version "E")
  (design (source "io-board.kicad_sch") (tool "Eeschema 8.0.6"))
  (components
    (comp (ref "J1") (value "Conn_01x02") (footprint "TerminalBlock:TB_1x02") (libsource (lib "Connector") (part "Conn_01x02") (description "")))
    (comp (ref "R1") (value "10k") (footprint "Resistor_SMD:R_0603") (libsource (lib "Device") (part "R") (description "Resistor"))))
  (nets
    (net (code "1") (name "+24V") (node (ref "J1") (pin "1") (pintype "passive")) (node (ref "R1") (pin "1") (pintype "passive")))
    (net (code "2") (name "GND") (node (ref "J1") (pin "2") (pintype "passive")) (node (ref "R1") (pin "2") (pintype "passive")))))
"#;

const KICAD_SYMBOLS: &str = r#"(kicad_symbol_lib (version 20231120) (generator "kicad_symbol_editor")
  (symbol "R" (in_bom yes) (on_board yes)
    (property "Reference" "R" (at 2.032 0 90) (effects (font (size 1.27 1.27))))
    (property "Value" "R" (at 0 0 90) (effects (font (size 1.27 1.27))))
    (symbol "R_0_1" (rectangle (start -1.016 -2.54) (end 1.016 2.54) (stroke (width 0.254) (type default)) (fill (type none))))
    (symbol "R_1_1"
      (pin passive line (at 0 3.81 270) (length 1.27) (name "~" (effects (font (size 1.27 1.27)))) (number "1" (effects (font (size 1.27 1.27)))))
      (pin passive line (at 0 -3.81 90) (length 1.27) (name "~" (effects (font (size 1.27 1.27)))) (number "2" (effects (font (size 1.27 1.27))))))))
"#;

/// An EPLAN window macro with three contacts.
fn ema() -> String {
    let contact = |number: &str, pos: &str| format!(r#"<O17 A1="17/{number}" A1261="0" A1262="13" A1263="0" A185="{number}"><P150 P20013="Q"/><P11 P20406="X1"/><S40x1201 A762="{pos}"/><S61x183 A1061="0" A1063="0"><S16x1062 A161="1" A163=""/></S61x183></O17>"#);
    format!(r#"<EplanPxfRoot Name="drive" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0"><ESymLib ID="0" Name="SPECIAL"/>{}{}</MacroVariant></EplanPxfRoot>"#, contact("1", "0/0"), contact("2", "8/0"))
}

/// A PDF of one A4 landscape page with a note.
fn commented_pdf() -> Vec<u8> {
    let objs = [
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 841.89 595.28] /Annots [10 0 R] >>"),
        (10, "<< /Type /Annot /Subtype /Text /Rect [72 523.28 92 543.28] /Contents (Use a thicker wire) /T (Anna) >>"),
    ];
    let mut out = String::from("%PDF-1.4\n");
    for (n, body) in objs {
        out.push_str(&format!("{n} 0 obj\n{body}\nendobj\n"));
    }
    out.push_str("trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    out.into_bytes()
}

fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(2, 2).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn every_file_import_is_one_named_step_with_exact_undo_and_redo() {
    let (mut app, ctx) = app();
    let prj = snapshot(&app);
    let forms = serde_json::to_string(&openecraft_core::forms::FormLibrary { title_blocks: vec![openecraft_core::forms::Form { name: "Imported block".into(), ..Default::default() }], ..Default::default() }).unwrap();
    let kicad = openecraft_kicad::kicad::sym::import(KICAD_SYMBOLS, "Mine").unwrap();
    let symbols = serde_json::to_string(&openecraft_core::symlib::SymbolLibrary { symbols: kicad }).unwrap();
    let line = translation::source_lines(&prj).into_iter().next().unwrap();
    let dictionary = format!("{};nl\n\"{}\";Ingevoerd\n", prj.languages.source, line.replace('"', "\"\""));
    let templates = openecraft_core::page_templates::Library { page_templates: vec![openecraft_core::page_templates::from_page(&prj, 1, "Imported page")] }.to_json();
    let mut other = prj.clone();
    openecraft_core::review::add_request(&mut other, "Add an emergency stop", "Customer", "2026-12-01");
    let requests = openecraft_core::review::requests_json(&other);
    let mut other = prj.clone();
    other.check_settings.disabled.push("imported_check".into());
    let settings = openecraft_core::settings_scheme::export(&other);
    let point = openecraft_core::plc::points(&prj, &app.session.analysis.netlist).into_iter().find(|p| !p.address.is_empty()).expect("the demo has PLC points");
    let plc = format!("Address;Comment\n{};Imported comment\n", point.address);
    let dxf = openecraft_dwg::dwg::sheets_dxf(&prj, &app.session.analysis, &[1], false).unwrap();
    let styles = "PIAFILEVERSION_2.0,STBVER1\nlineweight_table{\n 0=0.0\n}\nplot_style{\n 0{\n  name=\"Normal\"\n  color=-1006632961\n  screen=100\n  lineweight=0\n }\n}\n";
    let imports = [
        (file(Purpose::Forms, "forms.json", forms), "import_forms"),
        (file(Purpose::Symbols, "symbols.json", symbols), "import_symbols"),
        (file(Purpose::Dictionary, "dictionary.csv", dictionary), "import_dictionary"),
        (file(Purpose::PageTemplates, "templates.json", templates), "import_page_templates"),
        (file(Purpose::ChangeRequests, "requests.json", requests), "import_change_requests"),
        (file(Purpose::PdfComments, "project.pdf", commented_pdf()), "import_pdf_comments"),
        (file(Purpose::SettingsScheme, "scheme.json", settings), "import_settings"),
        (file(Purpose::PlcTable, "symbols.csv", plc), "import_plc_symbol_table"),
        (file(Purpose::PlotStyles, "styles.stb", styles), "import_plot_styles"),
        (file(Purpose::Logo, "logo.png", png()), "set_logo"),
        (file(Purpose::Drawing, "drawing.dxf", dxf), "import_dxf"),
        (file(Purpose::KicadBoard, "board.net", NETLIST), "import_kicad_board"),
        (file(Purpose::Symbols, "mine.kicad_sym", KICAD_SYMBOLS), "import_kicad_symbols"),
        (file(Purpose::Symbols, "drive.ema", ema()), "import_ema"),
    ];
    for (loaded, command) in imports {
        one_named_step(&mut app, command, |app| app.file_loaded(&ctx, loaded));
    }
}

#[test]
fn file_imports_that_fail_change_nothing() {
    let (mut app, ctx) = app();
    // Read, but refused by the project: a page name several pages have.
    let mut other = snapshot(&app);
    other.pages[0].name = "1".into();
    openecraft_core::review::add_request(&mut other, "Add an emergency stop", "Customer", "2026-12-01");
    let id = other.review.requests[0].id;
    other.review.requests.iter_mut().find(|r| r.id == id).unwrap().pages = vec![other.pages[0].id];
    let requests = openecraft_core::review::requests_json(&other);
    let name = app.session.prj.pages[0].name.clone();
    app.session.edit(openecraft_core::engine::Origin::Editor, "rename", |prj| prj.pages[1].name = name);
    let failing = [
        file(Purpose::Forms, "forms.json", "[1]"),
        file(Purpose::Symbols, "symbols.json", "[1]"),
        file(Purpose::Dictionary, "dictionary.csv", ""),
        file(Purpose::PageTemplates, "templates.json", "[1]"),
        file(Purpose::ChangeRequests, "requests.json", requests),
        file(Purpose::PdfComments, "project.pdf", "no pdf"),
        file(Purpose::SettingsScheme, "scheme.json", "[1]"),
        file(Purpose::PlcTable, "symbols.csv", ""),
        file(Purpose::PlotStyles, "styles.ctb", "no table"),
        file(Purpose::Drawing, "drawing.dxf", "no drawing"),
        file(Purpose::KicadBoard, "board.net", "(export)"),
        file(Purpose::Symbols, "mine.kicad_sym", "(kicad_symbol_lib (symbol"),
        file(Purpose::Symbols, "drive.ema", "<no macro"),
    ];
    for loaded in failing {
        let what = loaded.name.clone();
        changes_nothing(&mut app, &what, |app| app.file_loaded(&ctx, loaded));
    }
}

#[test]
fn kicad_files_and_window_macros_are_refused_with_their_plugin_off() {
    let (mut app, ctx) = app();
    app.plugins.set_enabled("integration", false);
    app.plugins.set_enabled("drawing", false);
    let refused = [
        (file(Purpose::Symbols, "mine.kicad_sym", KICAD_SYMBOLS), "The plugin Integration is switched off"),
        (file(Purpose::KicadBoard, "board.net", NETLIST), "The plugin Integration is switched off"),
        (file(Purpose::Symbols, "drive.ema", ema()), "The plugin Drawing is switched off"),
    ];
    for (loaded, reason) in refused {
        let what = loaded.name.clone();
        changes_nothing(&mut app, &what, |app| app.file_loaded(&ctx, loaded));
        assert_eq!(errors(&app), [reason]);
    }
    assert!(app.macro_lib.macros.iter().all(|m| m.name != "drive"), "no window macro of a refused import");
}

#[test]
fn imported_parts_refresh_the_project_as_one_named_step() {
    let (mut app, ctx) = app();
    let mut part = app.session.prj.parts.first().cloned().expect("the demo has parts");
    part.description = "Imported description".into();
    let source = openecraft_edz::report::Source::read("parts.csv", b"number;description\n");
    one_named_step(&mut app, "import_parts", |app| app.add_parts(&ctx, Ok(vec![part.clone()]), false, source));
    assert_eq!(app.session.prj.parts.iter().find(|p| p.number == part.number).unwrap().description, "Imported description");
    assert!(app.parts_db.iter().any(|p| p.number == part.number && p.description == "Imported description"));
}

#[test]
fn a_model_read_for_a_part_of_the_project_is_one_named_step() {
    let (mut app, ctx) = app();
    let number = app.session.prj.parts.first().expect("the demo has parts").number.clone();
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="40mm" viewBox="0 0 20 40"><rect x="0" y="0" width="20" height="40"/></svg>"#;
    let read = || pe::read_model(pe::ModelKind::Front2d, "front.svg", svg);
    app.parts_ui.ask_model(crate::parts_ui::Source::Project, number.clone());
    one_named_step(&mut app, "assign_model", |app| app.model_read(&ctx, "front.svg", read()));
    assert!(app.session.prj.parts.iter().find(|p| p.number == number).unwrap().model_2d.is_some());
    // A model for a part of the database is no change of the project.
    let (before, rev) = (snapshot(&app), app.session.history.rev);
    let db = app.parts_db.summaries().first().expect("the database has parts").number.clone();
    app.parts_ui.ask_model(crate::parts_ui::Source::Database, db);
    app.model_read(&ctx, "front.svg", read());
    assert!(snapshot(&app) == before && app.session.history.rev == rev);
}

#[test]
fn parts_the_project_refuses_leave_the_database_as_it_was_and_report_the_failure() {
    use openecraft_core::symbols::{Func, PlcChannel};
    let (mut app, ctx) = app();
    // A PLC channel of the protected device -A3 without a part: the imported card would be linked to it.
    let key = "user:ema:test:1:0".to_string();
    let channel = PlcChannel { family: "test".into(), input: true, index: 0, designation: "U1".into(), address: String::new(), function_text: String::new(), analog: None, digital_terminal: None };
    let mut prj = Project::new_default();
    prj.symbols.push(openecraft_core::symlib::UserSymbol { key: key.clone(), func: Func::Plc, plc_channel: Some(channel), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 2, sym: key.clone(), tag: "-A3".into(), ..Default::default() });
    prj.names.insert("-A3".into(), 900);
    prj.protection.devices.insert(900, openecraft_core::model::protection::Source::Manual);
    app.session = crate::session::Session::new(prj, None);
    let mut card = parts::Part { number: "BEC.EL3174".into(), ..Default::default() };
    card.eplan_variants.push(serde_json::json!({"symbol":{"key":key}}).into());
    let source = openecraft_edz::report::Source::read("parts.csv", b"number;description\n");
    // Refused at the commit: the project is taken back, no undo step stays.
    let (before, steps, db) = (snapshot(&app), app.session.history.log().entries().len(), app.parts_db.to_vec());
    app.messages.clear();
    app.add_parts(&ctx, Ok(vec![card]), false, source);
    assert!(snapshot(&app) == before, "the project is as it was");
    assert_eq!(app.session.history.log().entries().len(), steps, "no undo step");
    assert!(!errors(&app).is_empty(), "the failure is told");
    assert!(app.parts_db.to_vec() == db, "the database keeps the parts the project has");
    assert!(app.parts_import.as_ref().unwrap().report.outcome.is_err(), "the report tells the failure");
}

#[test]
fn a_folder_opened_in_a_project_window_replaces_that_project_after_the_read() {
    use crate::projects::MAIN;
    let dir = std::env::temp_dir().join(format!("openecraft-open-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut prj = openecraft_core::sample::demo_project();
    prj.info.name = "Opened folder".into();
    let manifest = dir.join("folder").join("Opened.oecproj");
    openecraft_core::store::ProjectFolderStore::create(&manifest, &prj).unwrap();

    let (mut app, ctx) = app();
    app.own_windows = true;
    app.session.prj.test_edit().info.company = "Unsaved in the main window".into();
    app.session.commit(true);
    let main = app.session.prj.info.name.clone();
    let mut second = Project::new_default();
    second.info.name = "Second".into();
    app.open_project_window(second, None);
    let n = *app.projects.ids().last().unwrap();
    app.bring_to_front(n);
    // File › Open in the window of the second project, which has no unsaved changes.
    let loaded = Loaded { purpose: Purpose::Project, name: manifest.display().to_string(), bytes: Vec::new(), folder: None, handle: None };
    app.file_loaded(&ctx, loaded);
    assert!(app.reading.is_some(), "the folder is read beside the window");
    // The main window comes to the front while the folder is read.
    app.bring_to_front(MAIN);
    app.finish_reading(&ctx);
    assert_eq!(app.current, n);
    assert_eq!(app.project_label(n), "Opened folder");
    assert_eq!(app.project_label(MAIN), format!("{main} *"));
    app.bring_to_front(MAIN);
    assert_eq!(app.session.prj.info.company, "Unsaved in the main window", "the main project keeps its changes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_dropped_while_a_folder_is_read_opens_after_it() {
    let dir = std::env::temp_dir().join(format!("openecraft-drop-reading-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut prj = openecraft_core::sample::demo_project();
    prj.info.name = "Read folder".into();
    let manifest = dir.join("folder").join("Read.oecproj");
    openecraft_core::store::ProjectFolderStore::create(&manifest, &prj).unwrap();
    prj.info.name = "Dropped later".into();
    let file = dir.join("later.oec");
    std::fs::write(&file, prj.to_json()).unwrap();

    let (mut app, ctx) = app();
    app.take_opens(&ctx, vec![dropped(dir.join("folder"))]);
    assert!(app.reading.is_some(), "the folder is read beside the window");
    // A project dropped meanwhile waits: the read must not replace it afterwards.
    let before = app.session.prj.info.name.clone();
    app.take_opens(&ctx, vec![dropped(file.clone())]);
    assert_eq!(app.session.prj.info.name, before);
    assert!(app.reading.is_some());
    app.finish_reading(&ctx);
    assert_eq!(app.session.prj.info.name, "Read folder");
    // The last choice wins.
    app.take_opens(&ctx, Vec::new());
    assert_eq!(app.session.prj.info.name, "Dropped later");
    assert_eq!(app.session.file_name.as_deref(), Some(file.display().to_string().as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The editor with a project folder on a file system of its own (the browser's private one,
/// here in memory), as a folder kept in the browser is opened.
fn app_on_own_file_system() -> (App, egui::Context, openecraft_core::fsys::Fs) {
    let (mut app, ctx) = app();
    let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
    let manifest = std::path::PathBuf::from("/openecraft/projects/plant-1/plant.oecproj");
    openecraft_core::store::ProjectFolderStore::create_in(&fs, &manifest, &openecraft_core::sample::demo_project()).unwrap();
    let loaded = openecraft_core::store::ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap();
    app.replace_project_in(Some(fs.clone()), false, loaded.project, Some(manifest.display().to_string()));
    assert!(app.session.saves_per_operation() && app.session.on_own_file_system());
    (app, ctx, fs)
}

/// Save on a folder kept in the browser downloads nothing: the folder is saved with every change.
#[test]
fn save_on_a_folder_kept_in_the_browser_keeps_it_there() {
    let (mut app, ctx, _fs) = app_on_own_file_system();
    let file = app.session.file_name.clone();
    app.save(&ctx, false);
    assert_eq!(app.session.file_name, file);
    assert!(app.session.saves_per_operation() && app.session.on_own_file_system());
    assert!(app.messages.last().is_some_and(|m| m.detail.contains("saved with every change") || m.text.contains("saved with every change")));
}

/// The worker could not make a change: the folder takes no more, so Save no longer tells that it
/// is saved there and downloads the project.
#[test]
fn a_folder_kept_in_the_browser_that_cannot_be_written_is_downloaded_by_save() {
    use openecraft_core::fsys::mirror::MirrorFs;
    use openecraft_core::fsys::FileSystem;
    let (mut app, _ctx) = app();
    let mirror = std::sync::Arc::new(MirrorFs::new(1));
    mirror.load(mirror.id(), 0, vec![(std::path::PathBuf::from("/projects"), None)]).unwrap();
    let fs: openecraft_core::fsys::Fs = mirror.clone();
    let manifest = std::path::PathBuf::from("/projects/plant/plant.oecproj");
    openecraft_core::store::ProjectFolderStore::create_in(&fs, &manifest, &openecraft_core::sample::demo_project()).unwrap();
    let project = openecraft_core::store::ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    app.replace_project_in(Some(fs), false, project, Some(manifest.display().to_string()));
    assert!(app.kept_in_browser());
    app.session.prj.test_edit().info.name = "Edited".into();
    app.session.commit(true);
    app.session.fold_now();
    let batch = mirror.take();
    mirror.fail(batch.mirror, batch.first, "QuotaExceededError");
    assert!(app.session.poll_disk());
    assert!(!app.kept_in_browser() && app.session.dirty());
}

/// Saved as a file elsewhere (a download in the browser): the folder kept is no longer the
/// project's, and a read-only tab is read only no more.
#[test]
fn a_folder_kept_in_the_browser_saved_elsewhere_leaves_it() {
    let (mut app, ctx, _fs) = app_on_own_file_system();
    app.browser_read_only = true;
    app.saved(&ctx, Ok(Some(("plant.oecp".into(), 0))));
    assert!(!app.session.on_own_file_system() && !app.session.saves_per_operation());
    assert!(!app.browser_read_only && !app.view_only());
}

/// The unsaved-changes question on a folder kept in the browser whose last change its worker
/// has not confirmed yet: Save waits for the worker, then the action runs.
#[test]
fn save_in_the_question_waits_for_the_worker_of_a_folder_kept_in_the_browser() {
    use openecraft_core::fsys::mirror::MirrorFs;
    let (mut app, ctx) = app();
    let mirror = std::sync::Arc::new(MirrorFs::new(1));
    mirror.load(openecraft_core::fsys::FileSystem::id(&*mirror), 0, vec![(std::path::PathBuf::from("/projects"), None)]).unwrap();
    let fs: openecraft_core::fsys::Fs = mirror.clone();
    let manifest = std::path::PathBuf::from("/projects/plant/plant.oecproj");
    openecraft_core::store::ProjectFolderStore::create_in(&fs, &manifest, &openecraft_core::sample::demo_project()).unwrap();
    let loaded = openecraft_core::store::ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap();
    app.replace_project_in(Some(fs.clone()), false, loaded.project, Some(manifest.display().to_string()));
    let batch = mirror.take();
    mirror.confirm(batch.mirror, batch.last());
    app.session.prj.test_edit().info.name = "Edited".into();
    app.session.commit(true);
    app.session.fold_now();
    assert!(app.session.awaiting_disk());
    app.request_replace(&ctx, crate::app::Replace::Project(Box::new(openecraft_core::model::Project::new_default()), None));
    assert!(app.discard.pending().is_some());
    app.discard.save();
    app.save(&ctx, false);
    assert!(app.discard.after_save(!app.unsaved_projects(false).is_empty(), app.saves_under_way()).is_none());
    assert!(app.discard.saving() && !app.discard.not_saved, "the question waits for the worker");
    let batch = mirror.take();
    mirror.confirm(batch.mirror, batch.last());
    assert!(app.session.poll_disk() && !app.session.dirty());
    let r = app.discard.after_save(!app.unsaved_projects(false).is_empty(), app.saves_under_way()).expect("the action runs once saved");
    app.perform(&ctx, r);
    assert_eq!(app.session.prj.info.name, openecraft_core::model::Project::new_default().info.name);
}

/// Save asks before a project file of the format 8 is written in the newest format: Cancel writes
/// nothing, Upgrade keeps the original beside it first.
#[test]
fn saving_in_the_newest_format_asks_and_keeps_the_original() {
    use openecraft_core::model::{SymbolInst, FORMAT, DATED_FORMAT};
    let dir = std::env::temp_dir().join(format!("openecraft-raise-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plant.oec");
    let mut prj = openecraft_core::model::Project::default();
    prj.normalize();
    let original = prj.to_json();
    std::fs::write(&file, &original).unwrap();
    let (mut app, ctx) = app();
    app.replace_project(prj, Some(file.display().to_string()));
    // A main function keeps the other one auxiliary.
    app.session.prj.test_edit().pages[0].symbols.extend([false, true].map(|auxiliary| SymbolInst { id: 900_001 + u64::from(auxiliary), sym: "coil".into(), tag: "-K1".into(), auxiliary, ..Default::default() }));
    app.session.commit(true);
    app.save(&ctx, false);
    app.save(&ctx, false);
    assert_eq!(app.raised.len(), 1, "asked once at a time");
    assert!(app.saves_under_way());
    let backup = format!("plant.oec.format{FORMAT}.bak");
    let r = app.raised.remove(0);
    assert!(r.question.contains(&backup) && r.question.contains(&DATED_FORMAT.to_string()), "{}", r.question);
    assert!(app.session.dirty() && !dir.join(&backup).exists());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), original);
    app.agree_raised(&ctx, r);
    assert!(!app.session.dirty() && app.raised.is_empty());
    assert_eq!(std::fs::read_to_string(dir.join(&backup)).unwrap(), original);
    assert_eq!(openecraft_core::archive::file_format(&std::fs::read(&file).unwrap()), DATED_FORMAT);
    // Saved again without a question.
    app.save(&ctx, false);
    assert!(app.raised.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Discard changes takes those that wait for the newest file format out of the journal of the
/// folder: the next open does not replay them.
#[test]
fn discard_changes_takes_them_out_of_the_journal() {
    use openecraft_core::model::{Project, SymbolInst};
    use openecraft_core::store::{journal, ProjectFolderStore};
    let (mut app, ctx) = app();
    let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
    let manifest = std::path::PathBuf::from("/projects/plant/plant.oecproj");
    ProjectFolderStore::create_in(&fs, &manifest, &Project::default()).unwrap();
    let project = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    app.replace_project_in(Some(fs.clone()), false, project, Some(manifest.display().to_string()));
    app.session.prj.test_edit().pages[0].symbols.extend([false, true].map(|auxiliary| SymbolInst { id: 900_001 + u64::from(auxiliary), sym: "coil".into(), tag: "-K1".into(), auxiliary, ..Default::default() }));
    app.session.commit(true);
    let segments = || journal::segments(&*fs, manifest.parent().unwrap()).unwrap().segments.len();
    app.request_replace(&ctx, crate::app::Replace::Project(Box::new(Project::new_default()), None));
    assert!(app.discard.pending().is_some() && segments() == 1);
    app.discard_changes(&ctx, false);
    assert!(app.discard.pending().is_none() && segments() == 0);
}

#[test]
fn the_export_form_gives_the_revision_marking_chosen_in_it() {
    let (mut app, ctx) = app();
    let e = app.plugins.exporter("pdf").cloned().unwrap();
    app.run_exporter(&ctx, &e, None);
    let (e, lang, mut texts) = app.export_form.take().expect("the form of the PDF export");
    let field = |name: &str| e.params.iter().position(|p| p.name == name).unwrap();
    let (_, args) = app.export_form_args(&e, lang.as_deref(), &texts).unwrap();
    assert!(!args.contains_key("style") && !args.contains_key("since"), "as in the project: {args:?}");
    texts[field("style")] = CHOSEN.into();
    texts[field("since")] = format!("{CHOSEN}A");
    texts[field("pages")] = "=A1+CAB1".into();
    let (_, args) = app.export_form_args(&e, lang.as_deref(), &texts).unwrap();
    assert_eq!((args["style"].as_str(), args["since"].as_str()), (Some(""), Some("A")), "the built-in style, revision A");
    assert_eq!(args["pages"].as_str(), Some("=A1+CAB1"), "a designation keeps its =");
}

const DEVICES: &str = "tag;id;description\n-K1;4711;Main contactor\n";

/// A folder of its own for the test with the device list `devices.csv` in it.
fn device_list_file(test: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("openecraft-into-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("devices.csv");
    std::fs::write(&file, DEVICES).unwrap();
    (dir, file)
}

#[test]
fn a_dropped_device_list_opens_the_import_preview_of_the_open_project() {
    let (dir, file) = device_list_file("drop");
    let (mut app, ctx) = app();
    let before = app.session.prj.clone();
    app.open_dropped(&ctx, vec![dropped(file.clone())], None);
    app.poll_loaded(&ctx);
    assert!(app.discard.pending().is_none(), "nothing replaces the project");
    assert!(app.import_preview.open);
    assert_eq!(app.import_preview.merger_name(), Some("device_list"));
    assert_eq!(app.import_preview.source.as_ref().unwrap().name, "devices.csv");
    assert_eq!(app.session.prj, before, "nothing is imported before the preview is applied");
    // Chosen in File › Open, the same.
    app.import_preview.discard();
    app.open_loaded_project(&ctx, &mut load(&file, Purpose::Project), false);
    assert_eq!(app.import_preview.merger_name(), Some("device_list"));

    // Without an open project it says that one is needed.
    let (mut app, ctx) = self::app();
    app.closed = true;
    app.open_dropped(&ctx, vec![dropped(file.clone())], None);
    app.poll_loaded(&ctx);
    assert!(!app.import_preview.open && app.import_preview.source.is_none());
    let text = &app.messages.last().unwrap().text;
    assert!(text.contains("devices.csv") && text.contains("open or start a project first"), "{text}");
    app.open_loaded_project(&ctx, &mut load(&file, Purpose::Project), false);
    assert!(app.import_preview.source.is_none());
    assert!(app.messages.last().unwrap().text.contains("open or start a project first"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_file_still_opens_as_a_project() {
    let (dir, file) = device_list_file("project");
    let (mut app, ctx) = app();
    for name in ["plant.oec", "plant.oecz", "Plant.oecproj", "plant.epj", "plant.epr", "notes.txt"] {
        assert!(!app.imports_into(name), "{name}");
    }
    assert!(app.imports_into("devices.CSV"));
    // A project dropped with a device list opens; the device list is not shown.
    let project = dir.join("dropped.oec");
    let mut prj = Project::new_default();
    prj.info.name = "Dropped with a list".into();
    std::fs::write(&project, prj.to_json()).unwrap();
    app.open_dropped(&ctx, vec![dropped(file.clone()), dropped(project.clone())], None);
    app.poll_loaded(&ctx);
    assert_eq!(app.session.prj.info.name, "Dropped with a list");
    assert!(app.import_preview.source.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A plugin with a second import of device lists, which names its system `other`.
struct OtherList;

impl openecraft_api::Plugin for OtherList {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "other_list".into(), name: openecraft_api::Text::Borrowed("Other list"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        reg.merger("other_list", "Other list", &["csv"], vec![], |bytes, _| openecraft_core::interchange::device_csv(&String::from_utf8_lossy(bytes), "other"));
        Ok(())
    }
}

#[test]
fn the_preview_offers_every_import_of_the_extension_and_reads_the_file_again() {
    let (dir, file) = device_list_file("choice");
    let (mut app, ctx) = app();
    app.plugins.add(&OtherList, openecraft_api::Origin::External("other_list".into())).unwrap();
    app.open_dropped(&ctx, vec![dropped(file)], None);
    app.poll_loaded(&ctx);
    let offered: Vec<&str> = app.import_preview.mergers.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(offered, ["device_list", "other_list"]);
    app.import_preview.refresh(&app.session);
    let system = |app: &App| app.import_preview.proposal.as_ref().unwrap().as_ref().unwrap().system.clone();
    assert_eq!(system(&app), "csv");
    app.import_preview.choose_merger("other_list");
    app.import_preview.refresh(&app.session);
    assert_eq!(app.import_preview.merger_name(), Some("other_list"));
    assert_eq!(system(&app), "other", "read again by the import chosen");
    let _ = std::fs::remove_dir_all(&dir);
}
