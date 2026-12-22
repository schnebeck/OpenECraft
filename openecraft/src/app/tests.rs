use super::*;
// uses of the module
use eframe::Storage as _;
use openecraft_core::store::ProjectStore as _;

#[test]
fn page_tabs_follow_the_order_of_the_pages() {
    let mut prj = Project {
        pages: ["1", "2", "2.1", "3", "10"].iter().enumerate().map(|(i, n)| Page::new(i as u64 + 1, n, "", PageKind::Schematic)).collect(),
        ..Default::default()
    };
    // Opened last page first; a tab of a deleted page is left out.
    let opened = vec![5, 1, 3, 99];
    assert_eq!(ordered_page_tabs(&prj, &opened), [1, 3, 5]);
    // Move page up / down changes the order of the tabs too.
    prj.pages.swap(0, 4);
    assert_eq!(ordered_page_tabs(&prj, &opened), [5, 3, 1]);
    assert!(ordered_page_tabs(&prj, &[]).is_empty());
}

#[test]
fn tablet_mode_of_a_wiring_start_is_not_stored() {
    let mut shell = ShellState { tablet_once: true, ..Default::default() };
    assert!(shell.tablet());
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert!(!stored.tablet(), "the next normal start has no tablet mode");
    // Switching it off ends it for the session too; switching it on is stored.
    shell.set_tablet(false);
    assert!(!shell.tablet());
    shell.set_tablet(true);
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert!(stored.tablet());
}

#[test]
fn the_tablet_mode_stored_before_the_densities_is_the_touch_density() {
    let mut old: ShellState = serde_json::from_str(r#"{"tablet": true}"#).unwrap();
    old.migrate_density();
    assert_eq!(old.density, crate::style::Density::Touch);
    assert!(old.tablet());
    let stored = serde_json::to_string(&old).unwrap();
    assert!(!stored.contains("\"tablet\""), "{stored}");
    let mut none: ShellState = serde_json::from_str("{}").unwrap();
    none.migrate_density();
    assert_eq!(none.density, crate::style::Density::Compact);
}

#[test]
fn a_wiring_start_shows_the_touch_density_over_the_one_chosen() {
    let mut shell = ShellState { density: crate::style::Density::Comfortable, tablet_once: true, ..Default::default() };
    assert_eq!(shell.density(), crate::style::Density::Touch);
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert_eq!(stored.density(), crate::style::Density::Comfortable);
    shell.set_density(crate::style::Density::Compact);
    assert_eq!(shell.density(), crate::style::Density::Compact, "a density chosen ends the tablet mode of the session");
}

#[test]
fn a_closed_project_is_stored_with_the_shell() {
    let shell = ShellState { closed: true, ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert!(stored.closed);
    let old: ShellState = serde_json::from_str("{}").unwrap();
    assert!(!old.closed, "stores written before have a project open");
}

#[test]
fn the_last_page_is_stored_with_the_shell() {
    let shell = ShellState { last_page: 42, ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert_eq!(stored.last_page, 42);
    let old: ShellState = serde_json::from_str(r#"{"startup": "ReopenLast", "startup_migrated": true}"#).unwrap();
    assert_eq!(old.last_page, 0, "stores written before name no page: the project opens as before");
    assert_eq!(old.startup, crate::startup::Startup::ReopenLast);
}

/// The editor at its start with the demo project restored from `file`, the last session
/// ended on its last page; the start runs with the user level `user`.
fn started(file: Option<String>, unsaved: bool, user: &[(&str, &str)]) -> App {
    started_with(file, unsaved, user, None, crate::startup::Startup::ReopenLast)
}

/// As [`started`], the editor started with the file `arg` of the command line and the
/// choice `startup` of Settings › On startup.
fn started_with(file: Option<String>, unsaved: bool, user: &[(&str, &str)], arg: Option<String>, startup: crate::startup::Startup) -> App {
    use openecraft_core::settings;
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), file);
    app.closed = false;
    if unsaved {
        app.session.mark_unsaved();
    }
    app.shell.startup = startup;
    app.shell.last_page = app.session.prj.pages.last().unwrap().id;
    // As `App::new` asks it for the restored file.
    app.gone_at_start = app.restored_gone();
    let levels = settings::Levels { user: user.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() };
    settings::with_levels(levels, || app.open_first(arg, false));
    app
}

fn start_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("openecraft-start-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // A folder that holds something: an empty one may be a mount point that is not mounted.
    std::fs::write(dir.join("other.txt"), "").unwrap();
    dir
}

#[test]
fn the_reopened_project_shows_the_page_of_the_last_session_with_the_setting_on() {
    let dir = start_dir("page");
    let file = dir.join("plant.oec");
    std::fs::write(&file, "kept").unwrap();
    let file = file.display().to_string();
    let on = started(Some(file.clone()), false, &[(openecraft_core::settings::REOPEN_PAGE, "true")]);
    assert_eq!(on.session.page, on.session.prj.pages.len() - 1);
    assert!(!on.closed && on.session.file_name.as_deref() == Some(file.as_str()));
    let off = started(Some(file), false, &[]);
    assert_ne!(off.session.page, off.session.prj.pages.len() - 1, "without the setting the project opens as before");
    assert!(!off.closed);
}

#[test]
fn the_page_of_the_last_session_is_not_shown_in_another_project() {
    use crate::startup::Target;
    let dir = start_dir("other");
    let file = dir.join("plant.oec");
    std::fs::write(&file, "kept").unwrap();
    let file = file.display().to_string();
    let mut app = started(Some(file.clone()), false, &[(openecraft_core::settings::REOPEN_PAGE, "true")]);
    // It waits for the project of the last session (an upgrade, say) and no other.
    assert_eq!(app.pending_page.as_ref().map(|p| &p.of), Some(&Target::File(file.clone())));
    assert_eq!(app.take_pending_page(&Target::File(dir.join("other.oec").display().to_string())), None);
    assert!(app.pending_page.is_none(), "another project opened: dropped");
    // Any other project that replaces it drops it too.
    let mut app = started(Some(file.clone()), false, &[(openecraft_core::settings::REOPEN_PAGE, "true")]);
    app.replace_project(openecraft_core::sample::demo_project(), None);
    assert!(app.pending_page.is_none());
}

#[test]
fn a_gone_project_folder_is_let_go_whichever_way_the_editor_starts() {
    let dir = start_dir("folder");
    let manifest = dir.join("Plant.oecproj").join("Plant.oecproj").display().to_string();
    assert!(is_gone(&manifest), "the folder of the project is not there, the one it was in is");
    // Started with another file: the unsaved changes are detached, so Save does not make the folder again.
    let other = dir.join("broken.oec").display().to_string();
    let app = started_with(Some(manifest.clone()), true, &[], Some(other.clone()), crate::startup::Startup::ReopenLast);
    assert!(app.session.file_name.is_none() && app.session.dirty());
    assert!(app.messages.iter().any(|m| m.text.contains("unsaved changes stay open")));
    // Without unsaved changes another project opens: the warning says only that it is gone.
    let app = started_with(Some(manifest.clone()), false, &[], Some(other), crate::startup::Startup::ReopenLast);
    let told = app.messages.last().expect("a warning");
    assert!(told.text.ends_with("of the last session is gone.") && told.detail == manifest, "{}", told.text);
}

#[test]
fn a_gone_specific_project_of_the_start_is_not_opened_again() {
    use crate::startup::{Startup, Target};
    let dir = start_dir("specific");
    let file = dir.join("plant.oec").display().to_string();
    let specific = Startup::Project(Target::File(file.clone()));
    // Unsaved changes stay open, detached: no discard question for a file that is not there.
    let app = started_with(Some(file.clone()), true, &[], None, specific.clone());
    assert!(app.discard.pending().is_none(), "no discard question");
    assert!(!app.closed && app.session.file_name.is_none() && app.session.dirty());
    assert!(app.messages.last().is_some_and(|m| m.text.contains("unsaved changes stay open")));
    // Without them the editor starts without a project and tries no open.
    let app = started_with(Some(file), false, &[], None, specific);
    assert!(app.closed && app.discard.pending().is_none());
    assert!(app.messages.last().is_some_and(|m| m.text.contains("starts without a project")));
}

#[test]
fn a_project_on_a_missing_drive_is_kept() {
    // A file at the root of a drive letter no volume has: only the check of the root keeps it.
    let free = ('D'..='Z').rev().map(|c| format!(r"{c}:\")).find(|d| cfg!(windows) && std::path::Path::new(d).try_exists().is_ok_and(|t| !t));
    let Some(drive) = free else { return };
    let path = format!("{drive}plant.oec");
    assert!(!is_gone(&path), "{path}");
    let app = started(Some(path.clone()), false, &[]);
    assert!(!app.closed && app.session.file_name.as_deref() == Some(path.as_str()));
}

#[test]
fn a_file_in_an_empty_folder_is_kept() {
    // An unmounted mount point stays an empty folder.
    let dir = start_dir("mount");
    let mount = dir.join("nas");
    std::fs::create_dir_all(&mount).unwrap();
    let path = mount.join("plant.oec").display().to_string();
    assert!(!is_gone(&path), "{path}");
    let app = started(Some(path.clone()), false, &[]);
    assert!(!app.closed && app.session.file_name.as_deref() == Some(path.as_str()));
}

#[test]
fn a_restored_project_whose_file_is_gone_is_told() {
    let dir = start_dir("gone");
    for name in ["plant.oec", "Plant.oecproj", &format!("plant.{}", crate::io::INDEX_EXT)] {
        let path = dir.join(name).display().to_string();
        assert!(is_gone(&path), "{name}");
        // Without unsaved changes the editor starts without a project.
        let app = started(Some(path.clone()), false, &[]);
        assert!(app.closed, "{name}");
        let told = app.messages.last().expect("a warning");
        assert!(matches!(told.level, crate::style::Level::Warning) && told.text.contains("starts without a project"), "{}", told.text);
        // Unsaved changes stay open, detached from the file.
        let app = started(Some(path.clone()), true, &[]);
        assert!(!app.closed && app.session.file_name.is_none() && app.session.dirty(), "{name}");
        assert!(app.messages.last().is_some_and(|m| m.text.contains("unsaved changes stay open")));
    }
    // A file that is there, and a relative path, are not taken for gone.
    std::fs::write(dir.join("there.oec"), "x").unwrap();
    assert!(!is_gone(&dir.join("there.oec").display().to_string()));
    assert!(!is_gone("plant.oec"));
}

#[test]
fn the_unsaved_state_is_stored_with_the_shell() {
    let shell = ShellState { dirty: true, ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert!(stored.dirty);
    let old: ShellState = serde_json::from_str("{}").unwrap();
    assert!(!old.dirty, "stores written before have no flag");
}

#[test]
fn the_schematic_crosshair_setting_is_stored_with_the_shell() {
    let shell = ShellState { full_crosshair: true, ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert!(stored.full_crosshair);
    let old: ShellState = serde_json::from_str("{}").unwrap();
    assert!(!old.full_crosshair, "stores written before use the short crosshair");
}

#[test]
fn the_dark_theme_keeps_white_sheets_unless_switched_off() {
    assert!(ShellState::default().white_sheets);
    let old: ShellState = serde_json::from_str("{}").unwrap();
    assert!(old.white_sheets, "stores written before get white sheets too");
    let shell = ShellState { white_sheets: false, ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert!(!stored.white_sheets);
}

#[test]
fn catalog_logos_are_shown_unless_switched_off() {
    let shell = ShellState { catalog_logos: false, ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert!(!stored.catalog_logos);
    let old: ShellState = serde_json::from_str("{}").unwrap();
    assert!(old.catalog_logos, "stores written before show the logos");
}

#[test]
fn the_discord_button_is_shown_until_hidden() {
    let shell = ShellState { discord_button: false, ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert!(!stored.discord_button);
    let old: ShellState = serde_json::from_str("{}").unwrap();
    assert!(old.discord_button, "stores written before show the button");
}

#[test]
fn wheel_source_policy_is_stored_with_the_shell() {
    let shell = ShellState {
        nav: openecraft_ui::nav::Settings {
            wheel_source_policy: openecraft_ui::nav::WheelSourcePolicy::AssumeWindowsTrackpad,
            ..Default::default()
        },
        ..Default::default()
    };
    let stored = serde_json::to_value(&shell).unwrap();
    let restored: ShellState = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(
        restored.nav.wheel_source_policy,
        openecraft_ui::nav::WheelSourcePolicy::AssumeWindowsTrackpad
    );

    let mut old_value = serde_json::to_value(ShellState {
        nav: openecraft_ui::nav::Settings {
            wheel_source_policy: openecraft_ui::nav::WheelSourcePolicy::Strict,
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    old_value
        .as_object_mut()
        .unwrap()
        .remove("wheel_source_policy_migrated");
    let mut old: ShellState = serde_json::from_value(old_value).unwrap();
    old.migrate_wheel_source_policy();
    assert_eq!(
        old.nav.wheel_source_policy,
        openecraft_ui::nav::WheelSourcePolicy::AssumeWindowsTrackpad,
        "previously saved default settings pan on unknown-source input"
    );

    let mut customized = ShellState {
        wheel_source_policy_migrated: true,
        nav: openecraft_ui::nav::Settings {
            wheel_source_policy: openecraft_ui::nav::WheelSourcePolicy::Strict,
            ..Default::default()
        },
        ..Default::default()
    };
    customized.migrate_wheel_source_policy();
    assert_eq!(
        customized.nav.wheel_source_policy,
        openecraft_ui::nav::WheelSourcePolicy::Strict,
        "an explicit user choice is preserved"
    );
}

#[test]
fn the_startup_setting_is_stored_with_the_shell() {
    use crate::startup::{ServerProject, Startup, Target};
    let startup = Startup::Project(Target::Server(ServerProject { url: "http://srv:8091".into(), name: "plant".into() }));
    let shell = ShellState { startup: startup.clone(), ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert_eq!(stored.startup, startup);
    let old: ShellState = serde_json::from_str("{}").unwrap();
    assert_eq!(old.startup, Startup::ProjectManager, "the editor starts on the welcome page");
}

#[test]
fn the_former_default_of_reopening_the_last_project_becomes_the_start_page() {
    use crate::startup::Startup;
    // Stored by an earlier version, which reopened the last project by default.
    let mut old: ShellState = serde_json::from_str(r#"{"startup":"ReopenLast"}"#).unwrap();
    old.migrate_startup();
    assert_eq!(old.startup, Startup::ProjectManager);
    // Chosen again in Settings › On startup: it stays.
    let mut chosen: ShellState = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
    chosen.startup = Startup::ReopenLast;
    chosen.migrate_startup();
    assert_eq!(chosen.startup, Startup::ReopenLast);
    let mut other: ShellState = serde_json::from_str(r#"{"startup":"ProjectServer"}"#).unwrap();
    other.migrate_startup();
    assert_eq!(other.startup, Startup::ProjectServer);
}

#[test]
fn counts_of_one_use_their_own_sentence() {
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        assert_eq!(errors_warnings(1, 1), "1 error, 1 warning");
        assert_eq!(errors_warnings(1, 3), "1 error, 3 warnings");
        assert_eq!(errors_warnings(2, 1), "2 errors, 1 warning");
        assert_eq!(errors_warnings(0, 0), "0 errors, 0 warnings");
        assert_eq!(counted(1, "1 note", "x".into()), "1 note");
        assert_eq!(counted(4, "1 note", "4 notes".into()), "4 notes");
    });
}

#[test]
fn updates_switched_off_before_stay_off() {
    let mut old: ShellState = serde_json::from_str(r#"{"update_check":false}"#).unwrap();
    old.migrate_update_check();
    assert_eq!(old.updates, crate::updater::Policy::Off);
    let mut new: ShellState = serde_json::from_str("{}").unwrap();
    new.migrate_update_check();
    assert_eq!(new.updates, crate::updater::Policy::Automatic, "stores written before install as before");
    let shell = ShellState { updates: crate::updater::Policy::Ask, skipped_version: "0.2.0".into(), ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert_eq!(stored.updates, crate::updater::Policy::Ask);
    assert_eq!(stored.skipped_version, "0.2.0");
}

#[test]
fn a_new_desktop_project_is_saved_as_a_project_folder() {
    assert_eq!(files::save_ext(None, true), "oecproj");
    assert_eq!(files::save_ext(Some("plant.oecproj"), true), "oecproj");
    assert_eq!(files::save_ext(Some("plant.oec"), true), "oec", "a file stays a file");
    assert_eq!(files::save_ext(None, false), "oec", "the web editor downloads one file");
}

/// The editor with the demo project open.
fn demo_app() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    app.closed = false;
    (app, ctx)
}

#[test]
fn a_folder_that_fails_to_open_at_the_start_is_detached() {
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-reopen", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let prj = openecraft_core::sample::demo_project();
    openecraft_core::store::layout::ProjectFolder::create(&dir.join("plant"), &prj).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| openecraft_core::store::layout::is_manifest(p)).unwrap();
    let page = std::fs::read_dir(dir.join("plant/pages")).unwrap().flatten().map(|e| e.path()).next().unwrap();
    let good = std::fs::read_to_string(&page).unwrap();
    std::fs::write(&page, format!("<<<<<<< HEAD\n{good}\n=======\n{good}\n>>>>>>> theirs\n")).unwrap();
    for unsaved in [false, true] {
        let (mut app, ctx) = demo_app();
        app.session.file_name = Some(manifest.display().to_string());
        app.reopen_folder(&ctx, manifest.display().to_string(), unsaved);
        app.finish_reading(&ctx);
        assert_eq!(app.session.file_name, None, "Save asks for a new place");
        assert!(app.messages.last().is_some_and(|m| m.level == crate::style::Level::Error));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The storage of eframe in memory.
#[derive(Default)]
struct Memory(HashMap<String, String>);

impl eframe::Storage for Memory {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_string(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

#[test]
fn a_stored_project_that_cannot_be_read_leaves_the_demo_without_the_file() {
    // As a copy of a newer format: `archive::unpack` refuses it (tested in core).
    let mut storage = Memory::default();
    storage.set_string("project_packed", "oec-deflate-base64:not a project".into());
    storage.set_string("file_name", serde_json::to_string(&Some("plant.oec")).unwrap());
    let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    cc.storage = Some(&storage);
    let app = App::new(&cc);
    // Saving the demo must not replace the file the copy belonged to.
    assert_eq!(app.session.file_name, None);
    // The user learns why the copy is not shown.
    assert!(app.messages.iter().any(|m| m.text.starts_with("The recovery copy of the last session") && m.level == crate::style::Level::Error));
    assert_eq!(app.session.prj.info.name, openecraft_core::sample::demo_project().info.name);
    // A readable copy is shown and keeps its file.
    let mut prj = Project::default();
    prj.info.name = "Stored".into();
    storage.set_string("project_packed", openecraft_core::archive::pack(&prj));
    let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    cc.storage = Some(&storage);
    let app = App::new(&cc);
    assert_eq!((app.session.prj.info.name.as_str(), app.session.file_name.as_deref()), ("Stored", Some("plant.oec")));
}

#[test]
fn a_stored_copy_that_cannot_be_read_and_its_file_are_kept_until_the_project_changes() {
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    let dir = std::env::temp_dir().join(format!("openecraft-app-foreign-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    app.autosave.use_store_for_test(openecraft_ui::io::Store::at(dir.display().to_string()));
    app.autosave.foreign_copy = true;
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    let mut storage = Memory::default();
    let (packed, file_name) = ("oec-deflate-base64:a copy of a newer version".to_string(), serde_json::to_string(&Some("plant.oec")).unwrap());
    storage.set_string("project_packed", packed.clone());
    storage.set_string("file_name", file_name.clone());
    eframe::App::save(&mut app, &mut storage);
    assert_eq!((storage.get_string("project_packed"), storage.get_string("file_name")), (Some(packed.clone()), Some(file_name.clone())));
    // An edit makes the project the user's.
    app.session.prj.test_edit().info.name = "edited".into();
    app.session.commit(true);
    eframe::App::save(&mut app, &mut storage);
    assert_ne!(storage.get_string("project_packed"), Some(packed));
    assert_eq!(storage.get_string("file_name"), Some("null".into()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_split_project_of_a_newer_format_is_not_reopened_at_start() {
    use openecraft_core::model::NEWEST_FORMAT;
    let dir = std::env::temp_dir().join(format!("openecraft-app-newer-split-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let index = dir.join("plant.oecp");
    openecraft_core::store::FolderStore::create(&index, &Project::default()).unwrap();
    let mut file: serde_json::Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    file["project"]["format"] = (NEWEST_FORMAT + 1).into();
    std::fs::write(&index, serde_json::to_vec(&file).unwrap()).unwrap();
    let mut storage = Memory::default();
    storage.set_string("project_packed", openecraft_core::archive::pack(&Project::default()));
    storage.set_string("file_name", serde_json::to_string(&Some(index.display().to_string())).unwrap());
    let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    cc.storage = Some(&storage);
    let app = App::new(&cc);
    // The copy of the last session is not attached to the folder, and the refusal is told.
    assert_eq!(app.session.file_name, None);
    assert!(app.messages.iter().any(|m| m.level == crate::style::Level::Error && m.detail.contains("newer version")), "{:?}", app.messages.iter().map(|m| &m.detail).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stored_copy_that_cannot_be_read_and_its_file_stay_after_the_start_up() {
    let mut storage = Memory::default();
    let (packed, file_name) = ("oec-deflate-base64:a copy of a newer version".to_string(), serde_json::to_string(&Some("plant.oec")).unwrap());
    storage.set_string("project_packed", packed.clone());
    storage.set_string("file_name", file_name.clone());
    let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    cc.storage = Some(&storage);
    // The default start-up (the welcome page) closes the project: no change of the user.
    let mut app = App::new(&cc).start(false, false, None);
    eframe::App::save(&mut app, &mut storage);
    assert_eq!((storage.get_string("project_packed"), storage.get_string("file_name")), (Some(packed), Some(file_name)));
}

#[test]
fn a_folder_of_an_older_format_reopened_at_the_start_asks_first() {
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-older-folder", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    openecraft_core::store::layout::ProjectFolder::create(&dir.join("plant"), &openecraft_core::sample::demo_project()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| openecraft_core::store::layout::is_manifest(p)).unwrap().display().to_string();
    let index = dir.join("plant/project.json");
    let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    json["project"]["format"] = 2.into();
    let old = serde_json::to_string_pretty(&json).unwrap();
    std::fs::write(&index, &old).unwrap();
    let backup = dir.join("plant.format2.bak");
    // A folder of the current format is read again without a question or a message.
    let current = dir.join("current");
    openecraft_core::store::layout::ProjectFolder::create(&current, &openecraft_core::sample::demo_project()).unwrap();
    let current = std::fs::read_dir(&current).unwrap().flatten().map(|e| e.path()).find(|p| openecraft_core::store::layout::is_manifest(p)).unwrap().display().to_string();
    let (mut app, ctx) = demo_app();
    app.session.file_name = Some(current.clone());
    app.reopen_folder(&ctx, current.clone(), false);
    app.finish_reading(&ctx);
    assert!(app.upgrade.pending().is_none() && app.messages.is_empty(), "{:?}", app.messages.iter().map(|m| &m.text).collect::<Vec<_>>());
    assert_eq!(app.session.file_name.as_deref(), Some(current.as_str()));
    for unsaved in [false, true] {
        // Cancel: the recovered project stays, unsaved and detached from the folder.
        let (mut app, ctx) = demo_app();
        app.session.file_name = Some(manifest.clone());
        app.reopen_folder(&ctx, manifest.clone(), unsaved);
        app.finish_reading(&ctx);
        let up = app.upgrade.discard().expect("the question waits");
        (up.decline)(&mut app);
        assert_eq!(app.session.file_name, None, "Save asks for a new place");
        assert!(app.session.dirty());
        assert_eq!(std::fs::read_to_string(&index).unwrap(), old);
        assert!(!backup.exists());
        // Upgrade: the folder is kept beside it first.
        app.session.file_name = Some(manifest.clone());
        app.reopen_folder(&ctx, manifest.clone(), unsaved);
        app.finish_reading(&ctx);
        let up = app.upgrade.discard().unwrap();
        app.agree_upgrade(&ctx, up);
        assert_eq!(app.session.file_name.as_deref(), Some(manifest.as_str()));
        assert!(backup.join("project.json").is_file());
        std::fs::remove_dir_all(&backup).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_recovery_copy_of_an_older_project_file_asks_at_the_start() {
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-older-file", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("old.oec");
    let old = r#"{ "info": { "name": "Old" }, "pages": [], "next_id": 1 }"#;
    std::fs::write(&file, old).unwrap();
    let backup = dir.join("old.oec.format0.bak");
    let mut storage = Memory::default();
    // The recovery copy itself is of the current format: it is the app's own.
    storage.set_string("project_packed", openecraft_core::archive::pack(&Project::default()));
    storage.set_string("file_name", serde_json::to_string(&Some(file.display().to_string())).unwrap());
    let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    cc.storage = Some(&storage);
    // Cancel: the copy stays, unsaved and detached from the file.
    let mut app = App::new(&cc);
    let up = app.upgrade.discard().expect("the question waits");
    (up.decline)(&mut app);
    assert_eq!(app.session.file_name, None);
    assert!(app.session.dirty());
    assert!(!backup.exists());
    // Upgrade: the original is kept, the copy stays attached to the file.
    let mut app = App::new(&cc);
    let up = app.upgrade.discard().unwrap();
    app.agree_upgrade(&cc.egui_ctx, up);
    assert_eq!(app.session.file_name.as_deref(), Some(file.display().to_string().as_str()));
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), old);
    // A start-up that opens no project of the last session drops the question.
    let app = App::new(&cc).start(false, false, None);
    assert!(app.upgrade.pending().is_none());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The storage of a start-up whose last session restores `file` (`unsaved`: with changes).
fn restored(file: &std::path::Path, unsaved: bool) -> Memory {
    let mut storage = Memory::default();
    storage.set_string("project_packed", openecraft_core::archive::pack(&Project::default()));
    storage.set_string("file_name", serde_json::to_string(&Some(file.display().to_string())).unwrap());
    storage.set_string(UI_KEY, serde_json::to_string(&ShellState { dirty: unsaved, ..Default::default() }).unwrap());
    storage
}

#[test]
fn a_file_given_at_the_start_drops_the_question_about_the_restored_one() {
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-start-file", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let old = dir.join("old.oec");
    std::fs::write(&old, r#"{ "info": { "name": "Old" }, "pages": [], "next_id": 1 }"#).unwrap();
    let other = dir.join("plant.oec");
    std::fs::write(&other, openecraft_core::sample::demo_project().to_json()).unwrap();
    let storage = restored(&old, false);
    let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    cc.storage = Some(&storage);
    let app = App::new(&cc);
    assert!(app.upgrade.pending().is_some());
    // The question is about a project the user does not open: dropped, not answered.
    let app = app.start(false, false, Some(other.display().to_string()));
    assert!(app.upgrade.pending().is_none());
    assert_eq!(app.session.file_name.as_deref(), Some(old.display().to_string().as_str()), "not detached");
    assert!(!dir.join("old.oec.format0.bak").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_restored_split_project_of_an_older_format_with_changes_asks_at_the_start() {
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-older-split", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let index = dir.join("plant").join("plant.oecp");
    openecraft_core::store::FolderStore::create(&index, &Project::default()).unwrap();
    let mut file: serde_json::Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    file["project"]["format"] = 2.into();
    std::fs::write(&index, serde_json::to_vec(&file).unwrap()).unwrap();
    for unsaved in [false, true] {
        let storage = restored(&index, unsaved);
        let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        cc.storage = Some(&storage);
        let mut app = App::new(&cc);
        let up = app.upgrade.discard().unwrap_or_else(|| panic!("the question waits (unsaved: {unsaved})"));
        assert!(up.question.contains("plant.format2.bak"), "{}", up.question);
        (up.decline)(&mut app);
        assert_eq!(app.session.file_name, None);
        assert!(app.session.dirty());
    }
    assert!(!dir.join("plant.format2.bak").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_restored_file_that_cannot_be_read_is_detached_at_the_start() {
    // A folder in place of the file: it is there but cannot be read as a file.
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-unreadable", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("old.oec");
    std::fs::create_dir_all(&file).unwrap();
    let storage = restored(&file, false);
    let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    cc.storage = Some(&storage);
    let app = App::new(&cc);
    assert!(app.upgrade.pending().is_none());
    assert_eq!(app.session.file_name, None, "Save asks for a new place");
    assert!(app.messages.iter().any(|m| m.level == crate::style::Level::Error));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_file_that_cannot_be_read_is_told() {
    let (mut app, ctx) = demo_app();
    let missing = std::env::temp_dir().join(format!("openecraft-app-{}-missing.oec", std::process::id()));
    app.request_replace(&ctx, Replace::Path(missing.display().to_string()));
    assert!(app.messages.last().is_some_and(|m| m.level == crate::style::Level::Error));
}

/// An app whose project has the PLC channel symbol of card `-A3` and the parts database the card
/// `BEC.EL3174` owning it and the relay `REL.1`; gives the channel and a relay to place.
fn placing_app() -> (App, SymbolInst, SymbolInst) {
    use openecraft_core::symbols::{Func, PlcChannel};
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    let mut prj = Project::new_default();
    let key = "user:ema:test:1:0".to_string();
    let channel = PlcChannel { family: "test".into(), input: true, index: 0, designation: "U1".into(), address: String::new(), function_text: String::new(), analog: None, digital_terminal: None };
    prj.symbols.push(openecraft_core::symlib::UserSymbol { key: key.clone(), func: Func::Plc, plc_channel: Some(channel), ..Default::default() });
    let mut card = openecraft_core::parts::Part { number: "BEC.EL3174".into(), ..Default::default() };
    card.eplan_variants.push(serde_json::json!({"symbol":{"key":key}}).into());
    let relay = openecraft_core::parts::Part { number: "REL.1".into(), ..Default::default() };
    app.parts_db = PartsDb::new(vec![card, relay]);
    app.session = crate::session::Session::new(prj, None);
    app.closed = false;
    let id = app.session.prj.next_id + 100;
    let channel = SymbolInst { id, sym: key, tag: "-A3".into(), ..Default::default() };
    let relay = SymbolInst { id: id + 1, sym: "relay_coil".into(), tag: "-K1".into(), ..Default::default() };
    (app, channel, relay)
}

#[test]
fn placing_a_plc_channel_links_its_card_in_the_undo_step_of_the_placing() {
    let (mut app, channel, _) = placing_app();
    let before = (*app.session.prj).clone();
    // The page editor's write of the frame, not committed yet.
    app.session.prj.test_edit().pages[0].symbols.push(channel.clone());
    dock_ui::link_placed_channel(&mut app.session, &app.parts_db, 0, channel.id).unwrap();
    assert!(app.session.commit(true));
    assert_eq!(app.session.prj.devices["-A3"].parts[0].number, "BEC.EL3174");
    app.session.undo();
    assert!(app.session.prj == before, "one undo takes back the symbol and the link");
}

#[test]
fn placing_with_a_part_assigns_it_in_the_undo_step_of_the_placing() {
    let (mut app, _, relay) = placing_app();
    let before = (*app.session.prj).clone();
    app.session.prj.test_edit().pages[0].symbols.push(relay.clone());
    app.placed(&egui::Context::default(), 0, relay.id, "REL.1");
    assert!(app.session.commit(true));
    let placed = app.session.prj.pages[0].symbols.iter().find(|s| s.id == relay.id).unwrap();
    assert_eq!(placed.values.get("function.part_number").map(String::as_str), Some("REL.1"));
    assert_eq!(app.session.prj.devices["-K1"].parts[0].number, "REL.1");
    app.session.undo();
    assert!(app.session.prj == before, "one undo takes back the symbol and the part");
}

#[test]
fn a_refused_follow_up_of_a_placing_changes_nothing() {
    let (mut app, channel, relay) = placing_app();
    let before = (*app.session.prj).clone();
    app.session.prj.test_edit().pages[0].symbols.push(relay.clone());
    assert!(app.session.commit(true));
    let placed = (*app.session.prj).clone();
    // A stale symbol or page, a channel not placed: no ops, the placing stays as it was.
    app.placed(&egui::Context::default(), 0, relay.id + 50, "REL.1");
    app.placed(&egui::Context::default(), 7, relay.id, "REL.1");
    dock_ui::link_placed_channel(&mut app.session, &app.parts_db, 0, channel.id).unwrap();
    assert!(!app.session.has_open_ops());
    assert!(app.session.prj == placed);
    assert!(!app.session.commit(true));
    assert!(app.session.prj.pages[0].symbols.iter().any(|s| s.id == relay.id));
    app.session.undo();
    assert!(app.session.prj == before);
}

#[test]
fn a_part_that_cannot_be_assigned_is_told_and_the_symbol_stays_placed() {
    let (mut app, _, relay) = placing_app();
    // A part of no finite price (an import before numbers were checked): the parts differ from themselves, so no op fits and
    // the history takes no step while it is there; the follow-up is refused and told, the symbol stays placed.
    let mut prj = (*app.session.prj).clone();
    prj.parts.push(openecraft_core::parts::Part { number: "ODD.1".into(), price: f32::NAN, ..Default::default() });
    let symbols = prj.pages[0].symbols.clone();
    // Placed before the session is made: no step could record it.
    prj.pages[0].symbols.push(relay.clone());
    app.session = crate::session::Session::new(prj, None);
    app.placed(&egui::Context::default(), 0, relay.id, "REL.1");
    assert!(!app.session.has_open_ops());
    assert!(app.messages.last().is_some_and(|m| m.level == crate::style::Level::Error), "the user is told");
    let placed = app.session.prj.pages[0].symbols.iter().find(|s| s.id == relay.id).expect("still placed");
    assert!(!placed.values.contains_key("function.part_number"));
    assert_eq!(app.session.prj.pages[0].symbols.len(), symbols.len() + 1);
    assert!(!app.session.prj.devices.get("-K1").is_some_and(|d| !d.parts.is_empty()));
}

fn command_of_last_step(app: &App) -> String {
    app.session.history.log().entries().last().unwrap().txn.command.clone()
}

#[test]
fn adding_a_page_is_one_named_step_with_exact_undo_and_redo() {
    let (mut app, _ctx) = demo_app();
    app.session.page = 0;
    let before = Project::clone(&app.session.prj);
    let rev = app.session.history.rev;
    app.add_page(PageKind::Cover);
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!(command_of_last_step(&app), "add_page");
    assert_eq!(app.session.prj.pages.len(), before.pages.len() + 1);
    assert_eq!(app.session.page, 1, "the new page is shown");
    assert_eq!(app.session.prj.pages[1].kind, PageKind::Cover);
    let after = Project::clone(&app.session.prj);
    app.session.undo();
    assert_eq!(Project::clone(&app.session.prj), before);
    app.session.redo();
    assert_eq!(Project::clone(&app.session.prj), after);
}

#[test]
fn adding_plan_pages_is_one_named_step_and_an_unknown_building_changes_nothing() {
    let (mut app, ctx) = demo_app();
    let at = {
        let prj = &mut app.session.prj;
        let b = openecraft_core::panel::buildings::add_building(&mut prj.test_edit(), "+H1").unwrap();
        let level = prj.layout.buildings[b].levels[0].id;
        let id = prj.test_edit().new_id();
        prj.test_edit().layout.enclosures.push(openecraft_core::model::panel::Enclosure { id, name: "+ROOM1".into(), kind: openecraft_core::model::panel::EnclosureKind::Room, level, ..Default::default() });
        prj.pages.len()
    };
    app.session.commit(true);
    let before = Project::clone(&app.session.prj);
    let rev = app.session.history.rev;
    app.add_plan_pages(&ctx, "+NONE");
    assert_eq!(app.session.history.rev, rev, "no step");
    assert_eq!(Project::clone(&app.session.prj), before);
    assert!(app.messages.last().is_some_and(|m| m.level == crate::style::Level::Error));
    app.session.page = at - 1;
    app.add_plan_pages(&ctx, "+H1");
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!(command_of_last_step(&app), "add_plan_pages");
    assert_eq!(app.session.prj.pages.len(), at + 1);
    assert_eq!(app.session.page, at, "the first new page is shown");
    let after = Project::clone(&app.session.prj);
    app.session.undo();
    assert_eq!(Project::clone(&app.session.prj), before);
    app.session.redo();
    assert_eq!(Project::clone(&app.session.prj), after);
}

/// A project with a PLC channel of the tag -A3 and no part on it, and the catalog part that owns the channel.
fn with_unassigned_plc_part() -> (Project, PartsDb) {
    use openecraft_core::symbols::{Func, PlcChannel};
    use openecraft_core::symlib::UserSymbol;
    let key = "user:ema:test:1:0".to_string();
    let channel = PlcChannel { family: "test".into(), input: true, index: 0, designation: "U1".into(), address: String::new(), function_text: String::new(), analog: None, digital_terminal: None };
    let mut prj = Project::new_default();
    prj.symbols.push(UserSymbol { key: key.clone(), func: Func::Plc, plc_channel: Some(channel), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 2, sym: key.clone(), tag: "-A3".into(), ..Default::default() });
    let mut card = Part { number: "BEC.EL3174".into(), ..Default::default() };
    card.eplan_variants.push(serde_json::json!({"symbol":{"key":key}}).into());
    (prj, PartsDb::new(vec![card]))
}

#[test]
fn opening_a_project_with_an_unassigned_plc_part_links_it_in_one_named_step() {
    let (mut app, _ctx) = demo_app();
    let (prj, db) = with_unassigned_plc_part();
    app.parts_db = db;
    app.replace_project(prj, None);
    assert_eq!(app.session.prj.devices["-A3"].parts[0].number, "BEC.EL3174", "linked");
    assert_eq!(command_of_last_step(&app), "link_unassigned_plc_parts");
    assert!(app.session.dirty(), "changed by the link: unsaved");
    assert!(app.session.can_undo());
    // Nothing to link: no step, the project opens saved.
    app.replace_project(Project::new_default(), None);
    assert!(!app.session.can_undo());
    assert!(!app.session.dirty());
}

#[test]
fn the_links_made_on_opening_a_project_folder_are_written_to_it() {
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-linked-folder", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let index = dir.join("plant").join("Plant.oecproj");
    let (prj, db) = with_unassigned_plc_part();
    openecraft_core::store::ProjectFolderStore::create(&index, &prj).unwrap();
    assert!(openecraft_core::store::ProjectFolderStore::open(&index).unwrap().load().unwrap().project.devices.get("-A3").is_none_or(|d| d.parts.is_empty()));
    let (mut app, _ctx) = demo_app();
    app.parts_db = db;
    app.replace_project(prj, Some(index.display().to_string()));
    app.session.commit(true);
    // The linked part is a part reference, which needs the newest file format (roadmap 2.22): the
    // fold waits for the user's consent to it.
    assert!(app.session.raised_from().is_some());
    app.session.agree_raise();
    // The operation journal's transactions reach the files with a fold.
    app.session.fold_now();
    let stored = openecraft_core::store::ProjectFolderStore::open(&index).unwrap().load().unwrap().project;
    assert_eq!(stored.devices["-A3"].parts[0].number, "BEC.EL3174", "the folder holds the link");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A kept folder of the browser opened read only (another tab holds its lock) takes no edit on
/// opening: its PLC parts are not linked, nothing is written to its folder and it opens saved.
#[test]
fn a_folder_another_tab_edits_is_opened_without_writing_it() {
    let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
    let manifest = std::path::PathBuf::from("/openecraft/projects/plant-1/Plant.oecproj");
    let (prj, db) = with_unassigned_plc_part();
    openecraft_core::store::ProjectFolderStore::create_in(&fs, &manifest, &prj).unwrap();
    let dir = manifest.parent().unwrap();
    let before = openecraft_core::fsys::mirror::snapshot(&*fs, dir).unwrap();
    let (mut app, ctx) = demo_app();
    app.parts_db = db;
    let project = openecraft_core::store::ProjectFolderStore::open_in(&fs, &manifest).unwrap().without_copies().load().unwrap().project;
    app.browser_opened(&ctx, crate::browser_projects::Opened { project, manifest: manifest.clone(), fs: fs.clone(), read_only: true, written: None });
    app.session.commit(true);
    assert!(app.view_only() && !app.session.saves_per_operation());
    assert!(!app.session.dirty(), "nothing to save for a project only shown");
    assert!(!app.session.can_undo(), "no step on opening");
    assert!(openecraft_core::fsys::mirror::snapshot(&*fs, dir).unwrap() == before, "the folder of the other tab is not written");
}

#[test]
fn building_an_app_leaves_the_writes_of_the_open_cache_where_they_were() {
    // The program installs the writer before its window opens; an App of a test never does,
    // so the caches its folders write stay written at once, whatever test ran before.
    let _ = demo_app();
    assert!(!openecraft_core::store::cache::writes_in_background());
}

/// A project folder of `tag` of the demo project named `name`, and its manifest.
fn demo_folder(tag: &str, name: &str) -> (std::path::PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut prj = openecraft_core::sample::demo_project();
    prj.info.name = name.into();
    let manifest = dir.join("plant").join("Plant.oecproj");
    openecraft_core::store::ProjectFolderStore::create(&manifest, &prj).unwrap();
    (dir, manifest.display().to_string())
}

#[test]
fn a_project_chosen_while_the_last_folder_is_read_at_the_start_stays() {
    let (dir, manifest) = demo_folder("reopen-replaced", "Last session");
    // Settings › On startup shows File › Start: the folder read meanwhile is not opened.
    let (mut app, ctx) = demo_app();
    app.session.file_name = Some(manifest.clone());
    app.reopen_folder(&ctx, manifest.clone(), false);
    app.close_project();
    app.finish_reading(&ctx);
    assert!(app.closed);
    assert_eq!(app.session.file_name, None);
    assert_ne!(app.session.prj.info.name, "Last session");
    // The project of a share link opened at the start.
    let (mut app, ctx) = demo_app();
    app.session.file_name = Some(manifest.clone());
    app.reopen_folder(&ctx, manifest.clone(), false);
    let mut linked = Project::new_with_id();
    linked.info.name = "Linked".into();
    let mut app = app.open_shared(&ctx, Some(&openecraft_core::share::code(&linked)));
    app.finish_reading(&ctx);
    assert_eq!(app.session.prj.info.name, "Linked");
    assert_eq!(app.session.file_name, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_folder_read_again_at_the_start_shows_the_page_of_the_last_session_after_frames() {
    use crate::startup::{PendingPage, Target};
    let (dir, manifest) = demo_folder("reopen-page", "Last page");
    for unsaved in [false, true] {
        let (mut app, ctx) = demo_app();
        app.session.file_name = Some(manifest.clone());
        if unsaved {
            app.session.mark_unsaved();
        }
        let last = app.session.prj.pages.len() - 1;
        // As the start sets it (`apply_startup`) for the folder it reads again.
        app.pending_page = Some(PendingPage { of: Target::File(manifest.clone()), page: app.session.prj.pages[last].id });
        app.show_last_page(app.session.prj.pages[last].id);
        app.reopen_folder(&ctx, manifest.clone(), unsaved);
        // A frame drawn while the folder is read keeps the page waiting for it.
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), ..Default::default() };
        ctx.run_ui(input, |ui| eframe::App::ui(&mut app, ui, &mut frame)).drop_without_applying_deltas();
        app.finish_reading(&ctx);
        // Unsaved changes keep the restored project, attached to the folder read.
        assert_eq!(app.session.prj.info.name != "Last page", unsaved);
        assert_eq!(app.session.page, last, "unsaved: {unsaved}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_with_unsaved_changes_while_a_folder_is_read_asks_at_once() {
    let (dir, manifest) = demo_folder("reading-close", "Being read");
    for unsaved in [false, true] {
        let (mut app, ctx) = demo_app();
        app.session.prj.test_edit().info.company = "Unsaved".into();
        app.session.commit(true);
        if unsaved {
            // The folder of the last session, read again under its unsaved changes.
            app.session.file_name = Some(manifest.clone());
            app.reopen_folder(&ctx, manifest.clone(), true);
        } else {
            app.read_folder(&ctx, manifest.clone(), files::AfterReading::Loaded { handle: None, bytes: Vec::new(), new_window: false, target: None });
        }
        app.request_replace(&ctx, Replace::Close { restart: false });
        assert!(matches!(app.discard.pending(), Some(Replace::Close { .. })));
        // The question is drawn in place of the window of the read, which may never end.
        assert!(app.reading.is_none(), "the read is no longer waited for");
        assert_eq!(app.session.prj.info.company, "Unsaved");
        if unsaved {
            assert_eq!(app.session.file_name, None, "Save asks for a new place");
        } else {
            // A close cancelled in the question leaves the open undone: it is told.
            assert!(app.messages.last().is_some_and(|m| m.text.contains("was not opened: the read was stopped")));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Draws a frame of the main window.
fn draw_frame(app: &mut App, ctx: &egui::Context) {
    let mut frame = eframe::Frame::_new_kittest();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), ..Default::default() };
    ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame)).drop_without_applying_deltas();
}

#[test]
fn an_agent_changes_nothing_while_a_folder_is_read_to_replace_the_project() {
    use openecraft_assistant::agent::{Agent, Mode};
    use openecraft_assistant::provider::{Kind, Provider};
    let (dir, manifest) = demo_folder("reading-agent", "Being read");
    let (mut app, ctx) = demo_app();
    let pages = app.session.prj.pages.len();
    // The project was unchanged when the open began: nothing asked about it.
    assert!(!app.session.dirty());
    // The assistant follows the open project first: a frame.
    draw_frame(&mut app, &ctx);
    let release = app.read_folder_held(&ctx, manifest.clone(), files::AfterReading::Loaded { handle: None, bytes: Vec::new(), new_window: false, target: None });
    // The answer of the agent adds a page, every change allowed.
    app.assistant.settings.approvals.everything = true;
    let mut agent = Agent::new(Mode::Agent);
    agent.ask(None, "Add a page".into());
    agent.request(&Provider::new(Kind::Anthropic, "a"), "key", "sys", &[]).expect("a request is due");
    let call = serde_json::json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "tool_use", "id": "t1", "name": "add_page", "input": {} } });
    let input = serde_json::json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "input_json_delta", "partial_json": "{\"name\": \"99\"}" } });
    let stop = serde_json::json!({ "type": "message_delta", "delta": { "stop_reason": "tool_use" } });
    for e in [serde_json::json!({ "type": "message_start", "message": {} }), call, input, serde_json::json!({ "type": "content_block_stop", "index": 0 }), stop, serde_json::json!({ "type": "message_stop" })] {
        agent.feed(format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap()).as_bytes());
    }
    agent.end();
    app.assistant.agent = agent;
    draw_frame(&mut app, &ctx);
    assert!(!app.session.dirty(), "no change of the project the read replaces without a question");
    assert_eq!(app.session.prj.pages.len(), pages);
    release.send(()).unwrap();
    app.finish_reading(&ctx);
    assert_eq!(app.session.prj.info.name, "Being read");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_given_at_the_start_does_not_wait_for_the_folder_of_the_last_session() {
    let (dir, manifest) = demo_folder("reopen-file", "Last session");
    let mut chosen = openecraft_core::sample::demo_project();
    chosen.info.name = "Chosen".into();
    let file = dir.join("chosen.oec");
    std::fs::write(&file, chosen.to_json()).unwrap();
    let (mut app, ctx) = demo_app();
    app.session.file_name = Some(manifest.clone());
    // A share that stopped answering: the read of the last session's folder never ends.
    let _held = app.read_folder_held(&ctx, manifest.clone(), files::AfterReading::Reopened { unsaved: false });
    app.open_first(Some(file.display().to_string()), false);
    assert!(app.reading.is_none(), "the start's choice does not wait for the read");
    app.take_opens(&ctx, Vec::new());
    assert_eq!(app.session.prj.info.name, "Chosen");
    assert_eq!(app.session.file_name.as_deref(), Some(file.display().to_string().as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_close_cancelled_reads_the_folder_of_the_last_session_again() {
    let (dir, manifest) = demo_folder("reading-cancel-close", "Being read");
    let (mut app, ctx) = demo_app();
    app.session.prj.test_edit().info.company = "Unsaved".into();
    app.session.commit(true);
    app.session.file_name = Some(manifest.clone());
    let _held = app.read_folder_held(&ctx, manifest.clone(), files::AfterReading::Reopened { unsaved: true });
    let errors = app.messages.len();
    app.request_replace(&ctx, Replace::Close { restart: false });
    assert!(app.reading.is_none());
    // Cancel: the folder is the project's again and read again, nothing told as failed.
    app.discard_cancelled(&ctx);
    assert_eq!(app.session.file_name.as_deref(), Some(manifest.as_str()));
    assert_eq!(app.messages.len(), errors, "no read failed");
    app.finish_reading(&ctx);
    assert_eq!(app.session.prj.info.company, "Unsaved");
    assert_eq!(app.session.file_name.as_deref(), Some(manifest.as_str()));
    // Discard: the next start reads the folder again, it keeps it.
    let (mut app, ctx) = demo_app();
    app.session.prj.test_edit().info.company = "Unsaved".into();
    app.session.commit(true);
    app.session.file_name = Some(manifest.clone());
    let _held = app.read_folder_held(&ctx, manifest.clone(), files::AfterReading::Reopened { unsaved: true });
    app.request_replace(&ctx, Replace::Close { restart: false });
    let r = app.discard.discard().expect("the close");
    app.perform(&ctx, r);
    assert_eq!(app.session.file_name.as_deref(), Some(manifest.as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cancel_in_the_window_of_a_read_keeps_the_open_project() {
    let (dir, manifest) = demo_folder("reading-cancel", "Being read");
    let (mut app, ctx) = demo_app();
    let _held = app.read_folder_held(&ctx, manifest.clone(), files::AfterReading::Loaded { handle: None, bytes: Vec::new(), new_window: false, target: None });
    app.cancel_reading(&ctx);
    assert!(app.reading.is_none());
    assert_ne!(app.session.prj.info.name, "Being read");
    // The folder of the last session: let go of, Save asks for a new place.
    let (mut app, ctx) = demo_app();
    app.session.file_name = Some(manifest.clone());
    let _held = app.read_folder_held(&ctx, manifest.clone(), files::AfterReading::Reopened { unsaved: false });
    app.cancel_reading(&ctx);
    assert!(app.reading.is_none());
    assert_eq!(app.session.file_name, None);
    assert!(app.messages.last().is_some_and(|m| m.text.contains("was not read again")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_of_the_last_seconds_in_a_project_folder_asks_nothing_and_is_kept() {
    let dir = std::env::temp_dir().join(format!("openecraft-app-{}-fold-ask", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let index = dir.join("plant").join("Plant.oecproj");
    openecraft_core::store::ProjectFolderStore::create(&index, &openecraft_core::sample::demo_project()).unwrap();
    let prj = openecraft_core::store::ProjectFolderStore::open(&index).unwrap().load().unwrap().project;
    let (mut app, ctx) = demo_app();
    app.replace_project(prj, Some(index.display().to_string()));
    app.session.commit(true);
    app.fold_projects();
    app.session.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "Just now".into());
    app.request_replace(&ctx, Replace::Project(Box::new(Project::new_default()), None));
    assert!(app.discard.pending().is_none());
    let stored = openecraft_core::store::ProjectFolderStore::open(&index).unwrap().load().unwrap().project;
    assert_eq!(stored.info.name, "Just now");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_open_dialogs_are_stored_with_the_shell() {
    let shell = ShellState { open_dialogs: vec!["project_properties".into()], ..Default::default() };
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&shell).unwrap()).unwrap();
    assert_eq!(stored.open_dialogs, ["project_properties"]);
    let old: ShellState = serde_json::from_str(r#"{"startup": "ReopenLast"}"#).unwrap();
    assert!(old.open_dialogs.is_empty(), "stores written before name no dialogs");
}

/// The editor started from `storage` (what an earlier one saved), reopening the last
/// project with the user level `user`.
fn restarted(storage: &Memory, user: &[(&str, &str)]) -> App {
    use openecraft_core::settings;
    let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    cc.storage = Some(storage);
    let mut app = App::new(&cc);
    let levels = settings::Levels { user: user.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() };
    settings::with_levels(levels, || app.open_first(None, false));
    app
}

#[test]
fn the_dialogs_open_at_exit_open_again_at_the_start_with_the_setting_on() {
    use super::dialog::Kept;
    use openecraft_core::settings::REOPEN_DIALOGS;
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    let mut prj = openecraft_core::sample::demo_project();
    let section = openecraft_core::sections::add(&mut prj, 0, "A");
    app.session = crate::session::Session::new(prj, None);
    app.closed = false;
    app.shell.startup = crate::startup::Startup::ReopenLast;
    app.settings.open = true;
    app.settings.node = settings_ui::Node::Startup;
    app.show_project = true;
    app.section_props = Some(section);
    app.open_maintenance();
    let open = vec![Kept::Settings(settings_ui::Node::Startup), Kept::ProjectProperties, Kept::SectionProperties(section), Kept::ProjectMaintenance];
    assert_eq!(app.kept_dialogs(), open);
    let mut storage = Memory::default();
    eframe::App::save(&mut app, &mut storage);

    let on = restarted(&storage, &[(REOPEN_DIALOGS, "true")]);
    assert!(!on.closed);
    assert_eq!(on.kept_dialogs(), open, "the same dialogs open again");
    assert_eq!(on.settings.node, settings_ui::Node::Startup);
    let off = restarted(&storage, &[]);
    assert!(off.kept_dialogs().is_empty(), "without the setting the editor starts as before");
    // Only with the last project: the start page opens none of them.
    let mut shell: ShellState = serde_json::from_str(&storage.get_string(UI_KEY).unwrap()).unwrap();
    shell.startup = crate::startup::Startup::ProjectManager;
    shell.startup_chosen = true;
    let mut elsewhere = Memory(storage.0.clone());
    elsewhere.set_string(UI_KEY, serde_json::to_string(&shell).unwrap());
    assert!(restarted(&elsewhere, &[(REOPEN_DIALOGS, "true")]).kept_dialogs().is_empty());
}

#[test]
fn the_properties_of_a_section_that_is_gone_stay_closed_at_the_start() {
    use super::dialog::Kept;
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    app.reopen_dialogs(&[Kept::SectionProperties(9_999_999), Kept::DeviceNumbering, Kept::RenumberPages]);
    assert_eq!(app.section_props, None);
    assert_eq!(app.kept_dialogs(), [Kept::DeviceNumbering, Kept::RenumberPages]);
}

#[test]
fn the_device_numbering_opened_again_starts_from_the_format_of_the_project() {
    use super::dialog::Kept;
    let mut prj = openecraft_core::sample::demo_project();
    prj.device_tags.by_format = true;
    prj.device_tags.format = "{letter}{page}_{n}".into();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    app.session = crate::session::Session::new(prj, None);
    app.reopen_dialogs(&[Kept::DeviceNumbering]);
    assert!(app.numbering_ui.show_devices);
    assert_eq!(app.numbering_ui.devices.format, "{letter}{page}_{n}", "as the command opens it");
}

#[test]
fn no_dialogs_open_over_the_demo_in_place_of_a_stored_copy_that_could_not_be_read() {
    use super::dialog::Kept;
    use openecraft_core::settings;
    let start = |foreign_copy: bool| {
        let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
        app.closed = false;
        app.autosave.foreign_copy = foreign_copy;
        app.autosave.started(&app.session);
        app.shell.startup = crate::startup::Startup::ReopenLast;
        app.shell.open_dialogs = vec![Kept::RenumberPages.key()];
        let user = [(settings::REOPEN_DIALOGS.to_string(), "true".to_string())].into_iter().collect();
        settings::with_levels(settings::Levels { user, ..Default::default() }, || app.open_first(None, false));
        app
    };
    assert_eq!(start(false).kept_dialogs(), [Kept::RenumberPages]);
    let mut refused = start(true);
    assert!(refused.kept_dialogs().is_empty());
    // They stay stored with the copy, for the version that reads it.
    let mut storage = Memory::default();
    eframe::App::save(&mut refused, &mut storage);
    let shell: ShellState = serde_json::from_str(&storage.get_string(UI_KEY).unwrap()).unwrap();
    assert_eq!(shell.open_dialogs, [Kept::RenumberPages.key()]);
}
