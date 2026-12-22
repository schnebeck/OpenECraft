use super::*;
use openecraft_core::ext::CheckQueries;
use openecraft_core::model::Page;
use openecraft_core::sample::demo_project;
use openecraft_core::store::{layout, ProjectFolder};

fn project_folder(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("openecraft-session-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    ProjectFolder::create(&dir.join("plant"), &demo_project()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    (dir, manifest)
}

/// The project of a folder, folded at every commit as before the journal (no wait).
fn open_folder(manifest: &std::path::Path) -> Session {
    let mut s = open_folder_timed(manifest);
    s.set_fold_times(FoldTimes { idle: std::time::Duration::ZERO, longest: std::time::Duration::ZERO });
    s
}

/// The project of a folder with the fold times of the editor.
fn open_folder_timed(manifest: &std::path::Path) -> Session {
    let mut s = Session::new(Project::default(), None);
    let loaded = ProjectFolder::open(manifest).unwrap().load().unwrap();
    s.replace(loaded.project, Some(manifest.display().to_string()), None);
    s
}

fn stored_name(manifest: &std::path::Path) -> String {
    ProjectFolder::open(manifest).unwrap().load().unwrap().project.info.name
}

/// A wire changed by an edit that places no definition points takes them along in the same
/// undo step, so that opening the project again binds nothing anew.
#[test]
fn definition_points_follow_their_wire_in_the_step_that_changes_it() {
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|pg| !pg.wires.is_empty()).unwrap();
    let (id, pos) = (prj.new_id(), prj.pages[page].wires[0].point_at(0.5));
    prj.pages[page].conn_defs.push(openecraft_core::model::ConnDef { id, pos, ..Default::default() });
    let mut s = Session::new(prj, None);
    let point = |s: &Session| s.prj.pages[page].conn_defs.iter().find(|c| c.id == id).unwrap().clone();
    let before = point(&s);
    assert_ne!(before.line, 0);
    let bend = openecraft_core::geom::p(12.0, 12.0);
    s.prj.test_edit().pages[page].wires.iter_mut().find(|w| w.id == before.line).unwrap().bend = Some([bend, bend]);
    s.commit(true);
    let after = point(&s);
    assert!(after.pos != before.pos && after.line == before.line, "{after:?}");
    let mut opened = (*s.prj).clone();
    opened.normalize();
    assert_eq!(opened.pages[page].conn_defs, s.prj.pages[page].conn_defs);
    s.undo();
    assert_eq!(point(&s), before);
    assert!(!s.dirty());
}

/// Roadmap 2.34: an object deleted in the editor takes the accepted message about it along in the same undo step; undo
/// brings both back.
#[test]
fn an_accepted_message_goes_with_its_object_in_one_undo_step() {
    let mut prj = demo_project();
    let (page, sym) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.first().map(|s| (i, s.id))).unwrap();
    let key = format!("devices.3f9a1c:0000abcd:{sym}");
    prj.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: key.clone(), ..Default::default() });
    let mut s = Session::new(prj, None);
    s.prj.test_edit().pages[page].symbols.retain(|x| x.id != sym);
    s.commit(true);
    assert!(s.prj.check_settings.accepted.is_empty());
    s.undo();
    assert_eq!(s.prj.check_settings.accepted.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), [key.as_str()]);
    assert!(s.prj.pages[page].symbols.iter().any(|x| x.id == sym));
    s.redo();
    assert!(s.prj.check_settings.accepted.is_empty());
}

/// Roadmap 2.21 PR 4 (decision B): deleting the middle terminal of a jumper a – b – c leaves a – c
/// in the same undo step, and the undo brings back both links.
#[test]
fn a_deleted_middle_terminal_leaves_its_neighbours_jumpered_in_one_undo_step() {
    use openecraft_core::model::JumperLink;
    use openecraft_core::strips;
    let mut prj = demo_project();
    let list = strips::terminals(&prj, "-X1");
    for t in &list[..3] {
        strips::set_jumper(&mut prj, "-X1", &t.key, 1);
    }
    let (a, b, c) = (list[0].id, list[1].id, list[2].id);
    let links = prj.strips["-X1"].links.clone();
    assert_eq!(links.len(), 2);
    let mut s = Session::new(prj, None);
    s.prj.test_edit().pages[list[1].page].symbols.retain(|x| x.id != b);
    s.commit(true);
    assert_eq!(s.prj.strips["-X1"].links, [JumperLink::new(a, c, Default::default())]);
    assert_eq!(strips::jumper_numbers(&s.prj, "-X1").len(), 2);
    s.undo();
    assert_eq!(s.prj.strips["-X1"].links, links);
    assert!(s.prj.pages[list[1].page].symbols.iter().any(|x| x.id == b));
    s.redo();
    assert_eq!(s.prj.strips["-X1"].links, [JumperLink::new(a, c, Default::default())]);
}

/// Roadmap 2.34 PR 2: a message accepted by the key its finding had before the check named its object gets the key it
/// has now once the checks ran, in the undo step before rather than in a step of its own.
#[test]
fn a_message_accepted_by_its_former_key_gets_its_new_key_in_the_step_before() {
    use openecraft_core::engine::Origin;
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id, sym: "coil".into(), tag: "-K1".into(), pos: openecraft_core::geom::P { x: 100.0, y: 100.0 }, ..Default::default() });
    let mut found = openecraft_core::issue!(openecraft_core::issue::Severity::Info, Some((0, id)), "{}: no part assigned", "-K1");
    found.check = "devices".into();
    let former = found.finding_key();
    let now = found.discriminated("").finding_key();
    assert_ne!(former, now);
    prj.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: former, ..Default::default() });
    let mut s = Session::new(prj, None);
    s.edit(Origin::default(), "rename_project", |p| p.info.name = "Renamed".into());
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    s.refresh(&plugins, false);
    assert_eq!(s.prj.check_settings.accepted.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), [now.as_str()]);
    assert_eq!(s.history.undo_steps(), 1, "in the step of the edit before");
    s.refresh(&plugins, false);
    assert!(s.analysis.issues.iter().any(|i| i.finding_key() == now && i.accepted));
    // The issues are read once, not in every frame.
    s.refresh(&plugins, false);
    assert!(s.issues_current() && s.keys_followed.is_some() && s.keys_followed == s.issues_of);
}

#[test]
fn a_commit_writes_the_change_to_the_project_folder_and_undo_writes_it_back() {
    let (_dir, manifest) = project_folder("per-op");
    let mut s = open_folder(&manifest);
    assert!(s.saves_per_operation() && !s.dirty());
    let before = s.prj.info.name.clone();
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(false);
    assert_eq!(stored_name(&manifest), before, "nothing is written while an edit is in progress");
    s.commit(true);
    assert!(!s.dirty(), "written at once: nothing to save");
    assert_eq!(stored_name(&manifest), "Changed");
    s.undo();
    s.commit(true);
    assert!(!s.dirty());
    assert_eq!(stored_name(&manifest), before);
    s.redo();
    s.commit(true);
    assert_eq!(stored_name(&manifest), "Changed");
}

#[test]
fn a_page_change_leaves_the_files_of_other_pages_alone() {
    let (dir, manifest) = project_folder("one-file");
    let mut s = open_folder(&manifest);
    let other = s.prj.pages.iter().position(|p| p.id != s.prj.pages[s.page].id).unwrap();
    let untouched = dir.join("plant").join("pages").join(format!("{}.json", s.prj.pages[other].id));
    let kept = std::fs::read(&untouched).unwrap();
    s.prj.test_edit().pages[s.page].name.push_str(" (edited)");
    s.commit(true);
    assert_eq!(std::fs::read(&untouched).unwrap(), kept);
    assert!(!s.dirty());
    assert_eq!(s.take_store_foreign(), 0);
}

#[test]
fn a_failed_write_keeps_the_project_unsaved_and_the_next_one_writes_everything() {
    let (_dir, manifest) = project_folder("failed");
    let mut s = open_folder(&manifest);
    let kept = std::fs::read(&manifest).unwrap();
    // The manifest cannot be opened: the write fails.
    std::fs::remove_file(&manifest).unwrap();
    s.prj.test_edit().info.name = "First".into();
    s.commit(true);
    assert!(s.dirty() && s.take_save_error().is_some());
    s.commit(true);
    assert!(s.take_save_error().is_none(), "the same state is not tried every frame");
    std::fs::write(&manifest, kept).unwrap();
    s.prj.test_edit().info.name = "Second".into();
    s.commit(true);
    assert!(!s.dirty());
    assert_eq!(stored_name(&manifest), "Second", "the edit of the failed write is not lost");
}

#[test]
fn files_of_another_program_are_kept_and_counted_by_a_commit() {
    let (dir, manifest) = project_folder("foreign-commit");
    let mut s = open_folder(&manifest);
    let id = s.prj.pages[s.page].id;
    let file = dir.join("plant").join("pages").join(format!("{id}.json"));
    std::fs::write(&file, "{\"foreign\":true}").unwrap();
    s.prj.test_edit().pages[s.page].name.push_str(" (edited)");
    s.commit(true);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"foreign\":true}");
    assert_eq!(s.take_store_foreign(), 1);
}

#[test]
fn projects_without_a_folder_are_saved_only_by_save() {
    let mut s = Session::new(demo_project(), Some("demo.oec".into()));
    assert!(!s.saves_per_operation());
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    assert!(s.dirty());
}

#[test]
fn a_new_session_starts_clean_on_the_first_schematic_page() {
    let s = Session::new(demo_project(), Some("demo.oec".into()));
    assert!(!s.dirty());
    assert_eq!(s.prj.pages[s.page].kind, PageKind::Schematic);
    assert_eq!(s.file_name.as_deref(), Some("demo.oec"));
}

#[test]
fn edits_make_the_session_dirty_until_saved_or_undone() {
    let mut s = Session::new(demo_project(), None);
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(false);
    assert!(!s.dirty(), "no commit while an edit is in progress");
    s.commit(true);
    assert!(s.dirty());
    // Undo back to the saved state leaves no changes, redo brings them back.
    s.undo();
    assert!(!s.dirty() && s.history.can_redo());
    s.redo();
    assert!(s.dirty());
    assert_eq!(s.prj.info.name, "Changed");
    s.mark_saved();
    assert!(!s.dirty());
    s.undo();
    assert!(s.dirty(), "the saved file holds the change undone");
    s.redo();
    assert!(!s.dirty());
}

#[test]
fn a_save_that_finishes_later_keeps_the_changes_since_it_began() {
    let mut s = Session::new(demo_project(), None);
    s.prj.test_edit().info.name = "Saving".into();
    s.commit(true);
    let began = s.history.state();
    s.prj.test_edit().info.name = "Edited meanwhile".into();
    s.commit(true);
    s.mark_saved_at(began);
    assert!(s.dirty(), "the edit made while saving is not saved");
    s.undo();
    assert!(!s.dirty());
}

#[test]
fn a_commit_is_reported_so_the_shell_repaints() {
    let mut s = Session::new(demo_project(), None);
    assert!(!s.commit(true), "nothing changed");
    s.prj.test_edit().info.name = "Changed".into();
    assert!(!s.commit(false));
    assert!(s.commit(true));
    assert!(!s.commit(true));
}

#[test]
fn a_project_restored_with_unsaved_changes_stays_dirty_until_saved() {
    let mut s = Session::new(demo_project(), Some("plant.oec".into()));
    assert!(s.untouched());
    s.mark_unsaved();
    assert!(s.dirty() && s.untouched());
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    s.undo();
    assert!(s.dirty(), "no state of the history is the file's");
    assert!(!s.untouched());
    s.mark_saved();
    assert!(!s.dirty());
}

#[test]
fn a_restored_dirty_project_with_a_folder_writes_on_its_next_commit() {
    let (_dir, manifest) = project_folder("restored");
    let base = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    let mut recovered = base.clone();
    recovered.info.name = "Recovered".into();
    let mut s = Session::new(recovered, Some(manifest.display().to_string()));
    s.mark_unsaved();
    assert!(!s.saves_per_operation());
    s.attach_store_to(base);
    assert!(s.saves_per_operation() && s.dirty(), "attached, still unsaved");
    s.commit(true);
    assert!(!s.dirty());
    assert_eq!(stored_name(&manifest), "Recovered");
}

#[test]
fn pages_with_contents_ask_and_released_or_locked_ones_cannot_be_deleted() {
    let mut s = Session::new(demo_project(), None);
    let full = s.prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    assert!(s.page_items(full) > 0);
    assert!(s.may_delete_page(full, false));
    assert!(!s.may_delete_page(full, true), "locked by another user");
    s.prj.test_edit().pages[full].locked = true;
    assert!(!s.may_delete_page(full, false), "released");
    let empty = Project { pages: vec![Page::new(1, "1", "", PageKind::Schematic), Page::new(2, "2", "", PageKind::Schematic)], ..Default::default() };
    let s = Session::new(empty, None);
    assert_eq!(s.page_items(1), 0, "an empty page is deleted without asking");
    let mut regions = s.prj.clone();
    regions.pages[1].regions.push(openecraft_core::model::region::Region { id: 50, ..Default::default() });
    assert_eq!(Session::new(regions, None).page_items(1), 1, "a page with a region asks");
    assert!(s.may_delete_page(1, false));
    let mut one = s.prj.clone();
    one.pages.truncate(1);
    assert!(!Session::new(one, None).may_delete_page(0, false), "the last page stays");
}

#[test]
fn the_guard_asks_only_with_unsaved_changes() {
    let mut g = Guard::default();
    assert_eq!(g.request(false, "open"), Some("open"));
    assert_eq!(g.pending(), None);
    assert_eq!(g.request(true, "open"), None);
    assert_eq!(g.pending(), Some(&"open"));
    g.cancel();
    assert_eq!(g.pending(), None);
    g.request(true, "close");
    assert_eq!(g.discard(), Some("close"));
    assert_eq!(g.pending(), None);
}

#[test]
fn deleting_a_page_counts_its_drawn_items_and_its_document() {
    use openecraft_core::document::Document;
    use openecraft_core::model::{Dimension, ImageItem, RefDrawing, Shape};
    let mut pg = Page::new(1, "1", "", PageKind::Document);
    pg.graphics_mut().shapes_mut().push(Shape { id: 2, ..Default::default() });
    pg.graphics_mut().dimensions_mut().push(Dimension { id: 3, ..Default::default() });
    pg.graphics_mut().images_mut().push(ImageItem { id: 4, ..Default::default() });
    pg.graphics_mut().ref_drawings_mut().push(RefDrawing { id: 6, ..Default::default() });
    *pg.graphics_mut().document_mut() = Some(Document::new("a.txt", b"a"));
    let mut only_drawing = Page::new(5, "2", "", PageKind::Schematic);
    only_drawing.graphics_mut().ref_drawings_mut().push(RefDrawing { id: 7, ..Default::default() });
    let s = Session::new(Project { pages: vec![pg, only_drawing, Page::new(8, "3", "", PageKind::Schematic)], ..Default::default() }, None);
    assert_eq!(s.page_items(0), 5, "a shape, a dimension, an image, a reference drawing and the document");
    assert_eq!(s.page_items(1), 1, "a page holding only a reference drawing asks");
    assert_eq!(s.page_items(2), 0);
    for page in 0..3 {
        assert_eq!(s.page_items_ready(page), Some(s.page_items(page)), "loaded fields are counted for the confirmation too");
    }
    assert_eq!(s.page_items_ready(9), None, "no page");
}

#[test]
fn save_in_the_guard_runs_the_action_after_a_successful_save() {
    let mut g = Guard::default();
    g.request(true, "new");
    g.save();
    assert!(g.saving());
    // A save on a server: nothing happens while it runs.
    assert_eq!(g.after_save(true, true), None);
    assert!(g.saving() && g.pending().is_some());
    assert_eq!(g.after_save(false, false), Some("new"));
    assert!(!g.saving() && g.pending().is_none());
    assert_eq!(g.after_save(false, false), None, "runs once");
}

#[test]
fn a_cancelled_or_failed_save_keeps_the_question() {
    let mut g = Guard::default();
    g.request(true, "open");
    g.save();
    assert_eq!(g.after_save(true, false), None);
    assert!(g.not_saved && !g.saving());
    assert_eq!(g.pending(), Some(&"open"), "the dialog stays open");
    // Without Save chosen a clean project runs nothing on its own.
    assert_eq!(g.after_save(false, false), None);
    assert_eq!(g.discard(), Some("open"));
}

#[test]
fn replacing_the_project_starts_a_new_history() {
    let mut s = Session::new(demo_project(), Some("a.oec".into()));
    s.page = 3;
    s.prj.test_edit().info.name = "Changed, then discarded".into();
    s.commit(true);
    let rev = s.history.rev;
    s.replace(Project::default(), None, None);
    assert_eq!((s.page, s.file_name.as_deref(), s.dirty()), (0, None, false));
    // Undo would put the discarded project under the new name (and saving would
    // overwrite the new file with it).
    assert!(!s.history.can_undo());
    s.undo();
    assert_eq!(s.prj.info.name, Project::default().info.name);
    assert!(s.history.rev > rev, "the analysis is built again");
}

#[test]
fn refresh_follows_the_history_and_the_plugins() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let devices = s.index.devices.len();
    assert!(devices > 0);
    assert!(s.analysis.reports().len() > 40, "the analysis knows the registered reports");
    let issues = s.analysis.issues.len();
    let page = s.page;
    s.prj.test_edit().pages[page].symbols.clear();
    s.refresh(&plugins, false);
    assert_eq!((s.analysis.issues.len(), s.index.devices.len()), (issues, devices), "nothing is rebuilt before the change is committed");
    s.refresh(&plugins, true);
    assert!(s.index.devices.len() < devices, "the index follows every frame while editing");
    assert_eq!(s.analysis.issues.len(), issues);
    s.commit(true);
    s.refresh(&plugins, false);
    assert!(s.analysis.index.devices.len() < devices, "the analysis follows the committed change");
    let rev = s.history.rev;
    s.invalidate();
    s.refresh(&plugins, false);
    assert_eq!(s.history.rev, rev, "a rebuild is no change");
}

#[test]
fn released_generated_and_locked_pages_cannot_be_edited() {
    let mut s = Session::new(demo_project(), None);
    let page = s.prj.pages.iter().position(|p| p.kind == PageKind::Schematic).unwrap();
    assert!(s.may_edit_page(page, false));
    assert!(!s.may_edit_page(page, true), "locked by another user or a viewer");
    s.prj.test_edit().pages[page].locked = true;
    assert!(!s.may_edit_page(page, false), "released");
    s.prj.test_edit().pages.push(Page::new(999, "99", "", PageKind::Mounting(1)));
    assert!(!s.may_edit_page(s.prj.pages.len() - 1, false), "generated");
    assert!(!s.may_edit_page(s.prj.pages.len(), false), "no such page");
}

/// Refreshes until the analysis built in the background is taken.
fn opened(s: &mut Session, plugins: &Plugins) {
    let start = std::time::Instant::now();
    while s.opening().is_some() {
        assert!(start.elapsed().as_secs() < 120, "the analysis is not ready");
        std::thread::sleep(std::time::Duration::from_millis(5));
        s.refresh(plugins, false);
    }
}

#[test]
fn an_opened_project_is_analysed_in_the_background() {
    let plugins = Plugins::new(Vec::<String>::new());
    // The project the app starts with too (restored from the last session).
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    if openecraft_core::analysis::threads() > 1 {
        assert!(s.opening().is_some(), "the start project is analysed in the background");
    }
    opened(&mut s, &plugins);
    assert!(!s.analysis.index.devices.is_empty());
    s.replace(demo_project(), Some("demo.oec".into()), None);
    s.refresh(&plugins, false);
    if openecraft_core::analysis::threads() > 1 {
        assert!(s.opening().is_some());
    }
    opened(&mut s, &plugins);
    let devices = s.analysis.index.devices.len();
    assert!(devices > 0 && devices == Index::build(&s.prj).devices.len());
    assert!(!s.dirty());
    // Edits are analysed at once again.
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    s.refresh(&plugins, false);
    assert!(s.opening().is_none());
}

#[test]
fn without_threads_the_opened_project_is_analysed_once_its_loading_screen_was_shown() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    // The browser: the build stops the window, so the loading screen must be on
    // screen before it runs.
    s.threaded = false;
    s.opening_shown();
    for _ in 0..3 {
        s.refresh(&plugins, false);
        assert!(s.opening().is_some(), "the loading screen was not shown yet");
        assert!(s.analysis.index.devices.is_empty());
    }
    s.opening_shown();
    s.refresh(&plugins, false);
    assert!(s.opening().is_none());
    assert!(!s.analysis.index.devices.is_empty());

    // So for a project opened later, also one replaced while it was waiting.
    s.replace(demo_project(), None, None);
    s.refresh(&plugins, false);
    s.opening_shown();
    s.replace(demo_project(), Some("demo.oec".into()), None);
    s.refresh(&plugins, false);
    assert!(s.opening().is_some(), "the screen was shown for the project before");
    s.opening_shown();
    s.refresh(&plugins, false);
    assert!(s.opening().is_none() && !s.analysis.index.devices.is_empty());
}

#[test]
fn waiting_for_the_opened_project_leaves_it_analysed() {
    let plugins = Plugins::new(Vec::<String>::new());
    for threaded in [true, false] {
        let mut s = Session::new(demo_project(), None);
        s.threaded = threaded;
        s.wait_opened(&plugins);
        assert!(s.opening().is_none());
        assert!(!s.analysis.index.devices.is_empty());
    }
}

#[test]
fn a_routing_searched_elsewhere_is_awaited_and_taken() {
    let plugins = Plugins::new(Vec::<String>::new());
    let prj = (openecraft_core::sample::EXAMPLES.iter().find(|e| e.key == "conveyor").unwrap().build)();
    let mut elsewhere = QueryDb::default();
    let found = elsewhere.analyse(&prj);
    assert!(!found.routing.items.is_empty());
    let searched = elsewhere.routing_searched().unwrap();

    let mut s = Session::new(prj.clone(), None);
    s.await_routing();
    for _ in 0..3 {
        s.refresh(&plugins, false);
        assert!(s.opening().is_some() && s.awaits_routing(), "the project is being opened until the routing is there");
        assert!(s.analysis.routing.items.is_empty(), "nothing is searched here meanwhile");
    }
    s.routing_found(Some(&searched));
    assert!(!s.awaits_routing());
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    assert_eq!(s.analysis.routing, found.routing);
    // A routing that arrives when none is awaited is not taken.
    s.routing_found(Some("no routing"));

    // Without one (the search failed) the analysis searches it here; so it does
    // for a project that replaced the one the search was for.
    s.await_routing();
    s.routing_found(None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    assert_eq!(s.analysis.routing, found.routing);
    s.await_routing();
    s.replace(prj, None, None);
    assert!(!s.awaits_routing());
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    assert_eq!(s.analysis.routing, found.routing);
}

#[test]
fn without_threads_the_routing_of_an_opened_panel_layout_is_searched_elsewhere() {
    let plugins = Plugins::new(Vec::<String>::new());
    let prj = (openecraft_core::sample::EXAMPLES.iter().find(|e| e.key == "conveyor").unwrap().build)();
    assert!(!prj.layout.enclosures.is_empty());
    let mut elsewhere = QueryDb::default();
    let found = elsewhere.analyse(&prj);
    let searched = elsewhere.routing_searched().unwrap();

    // The desktop builds it on another thread.
    let s = Session::new(prj.clone(), None);
    assert!(!s.routes_here());

    // The browser: the search would stop the page, a worker has it searched.
    let mut s = Session::new(prj.clone(), None);
    s.threaded = false;
    assert!(s.routes_here());
    s.await_routing();
    assert!(!s.routes_here(), "it is searched elsewhere");
    assert_eq!(s.opening().map(|p| p.step), Some(Step::Routing), "the loading screen tells what is being done");
    s.routing_found(Some(&searched));
    assert!(!s.routes_here(), "the analysis is built here with the routing found");
    s.opening_shown();
    s.refresh(&plugins, false);
    s.opening_shown();
    s.refresh(&plugins, false);
    assert!(s.opening().is_none());
    assert_eq!(s.analysis.routing, found.routing);
    assert!(!s.routes_here(), "an opened project is not searched elsewhere again");

    // A project opened next is searched elsewhere again; one without a panel layout
    // has no routing to search.
    s.replace(prj, None, None);
    assert!(s.routes_here());
    s.replace(Project::new_default(), None, None);
    assert!(s.prj.layout.enclosures.is_empty());
    assert!(!s.routes_here());
}

#[test]
fn a_project_replaced_while_opening_gets_its_own_analysis() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(Project::new_default(), None);
    s.replace(demo_project(), None, None);
    s.refresh(&plugins, false);
    s.replace(Project::new_default(), None, None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    assert_eq!(s.analysis.index.devices.len(), Index::build(&s.prj).devices.len());
}

#[test]
fn edits_of_the_layout_are_routed_in_the_background() {
    if analysis::threads() < 2 {
        return;
    }
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let before = s.analysis.routing.clone();
    assert!(!before.items.is_empty() && !s.routing());
    // A text changes no route: the routing is taken at once.
    let page = s.prj.pages.iter().position(|p| !p.texts.is_empty()).unwrap();
    s.prj.test_edit().pages[page].texts[0].text.push_str(" (new)");
    s.commit(true);
    s.refresh(&plugins, false);
    assert!(!s.analysis.routes_pending && !s.routing());
    assert_eq!(s.analysis.routing, before);
    // A device moved in the layout: the analysis follows at once, the routes when
    // they are found.
    let ei = s.prj.layout.enclosures.iter().position(|e| e.items.iter().any(|i| i.tag == "-K1")).unwrap();
    s.prj.test_edit().layout.enclosures[ei].items.iter_mut().find(|i| i.tag == "-K1").unwrap().x += 25.0;
    s.commit(true);
    s.refresh(&plugins, false);
    assert!(s.analysis.routes_pending && s.routing());
    assert!(s.analysis.routing.items.iter().all(|i| i.kind != openecraft_core::routing3d::RouteKind::Wire), "wires wait for their routes");
    let start = std::time::Instant::now();
    while s.routing() || s.analysis.routes_pending {
        assert!(start.elapsed().as_secs() < 120, "the routing is not ready");
        std::thread::sleep(std::time::Duration::from_millis(5));
        s.refresh(&plugins, false);
    }
    assert_eq!(s.analysis.routing, Analysis::build(&s.prj).routing, "as routed at once");
    assert_ne!(s.analysis.routing, before);
}

#[test]
fn without_threads_edits_and_languages_are_routed_elsewhere() {
    let plugins = Plugins::new(Vec::<String>::new());
    // The browser: no threads, a worker of the page searches the routing.
    let mut s = Session::new(demo_project(), None);
    s.threaded = false;
    s.search_routing_elsewhere(true);
    s.opening_shown();
    s.refresh(&plugins, false);
    s.opening_shown();
    s.refresh(&plugins, false);
    assert!(s.opening().is_none());
    let before = s.analysis.routing.clone();
    assert!(!before.items.is_empty() && !s.routing_wanted());
    let worker = |s: &Session| search_routing(&serde_json::to_string(&*s.prj).unwrap(), openecraft_i18n::lang().code(), "").unwrap();
    let move_k1 = |s: &mut Session| {
        let ei = s.prj.layout.enclosures.iter().position(|e| e.items.iter().any(|i| i.tag == "-K1")).unwrap();
        s.prj.test_edit().layout.enclosures[ei].items.iter_mut().find(|i| i.tag == "-K1").unwrap().x += 25.0;
        s.commit(true);
    };

    // A device moved in the layout: the analysis follows at once, the routes once the
    // worker found them; nothing is searched here meanwhile.
    move_k1(&mut s);
    s.refresh(&plugins, false);
    assert!(s.analysis.routes_pending && s.routing_wanted() && !s.routing());
    let stale = worker(&s);
    s.routing_asked();
    assert!(!s.routing_wanted() && s.routing(), "one search at a time");
    // Moved again while it was searched: its routing is of the state before.
    move_k1(&mut s);
    s.refresh(&plugins, false);
    assert!(s.analysis.routes_pending && !s.routing_wanted());
    s.routing_found(Some(&stale));
    s.refresh(&plugins, false);
    assert!(s.analysis.routes_pending && s.routing_wanted(), "the project as it is now is searched");
    let found = worker(&s);
    s.routing_asked();
    s.routing_found(Some(&found));
    s.refresh(&plugins, false);
    assert!(!s.analysis.routes_pending && !s.routing_wanted() && !s.routing());
    assert_eq!(s.analysis.routing, Analysis::build(&s.prj).routing, "as routed at once");
    assert_ne!(s.analysis.routing, before);

    // Another language: its routing is searched there too.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        s.refresh(&plugins, false);
        assert!(s.analysis.routes_pending && s.routing_wanted());
        let found = worker(&s);
        s.routing_asked();
        s.routing_found(Some(&found));
        s.refresh(&plugins, false);
        assert!(!s.analysis.routes_pending && !s.routing());
        assert_eq!(s.analysis.routing, Analysis::build(&s.prj).routing);
    });

    // The search failed, or the worker stopped: the routing is searched here.
    s.refresh(&plugins, false);
    assert!(s.routing_wanted());
    s.routing_asked();
    s.routing_found(None);
    s.refresh(&plugins, false);
    assert!(!s.analysis.routes_pending && !s.routing());
    move_k1(&mut s);
    s.refresh(&plugins, false);
    s.routing_asked();
    s.search_routing_elsewhere(false);
    assert!(!s.routing());
    s.refresh(&plugins, false);
    assert!(!s.analysis.routes_pending);
    assert_eq!(s.analysis.routing, Analysis::build(&s.prj).routing);
}

#[test]
fn a_snapshot_analyses_like_the_session() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let mut snapshot = s.snapshot(&plugins);
    // On another thread, as an export does.
    let an = std::thread::spawn(move || {
        let an = snapshot.analyse();
        (an.issues.len(), an.reports().len(), an.routing)
    })
    .join()
    .unwrap();
    assert_eq!(an, (s.analysis.issues.len(), s.analysis.reports().len(), s.analysis.routing.clone()));
}

#[test]
fn a_device_moved_into_a_structure_box_takes_its_structure_in_the_same_undo_step() {
    use openecraft_core::geom::p;
    use openecraft_core::structure::Dt;
    let mut prj = Project::default();
    prj.pages[0].location = "CAB1".into();
    let b = openecraft_core::structure_boxes::new_box(&mut prj, p(100.0, 100.0), p(200.0, 200.0), Dt::parse_structure("+FIELD"), "");
    prj.pages[0].structure_boxes.push(b);
    let id = prj.new_id();
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id, sym: "coil".into(), pos: p(20.0, 20.0), tag: "+CAB1-K1".into(), ..Default::default() });
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id: id + 100, sym: "coil".into(), pos: p(150.0, 150.0), tag: "+FIELD-K2".into(), ..Default::default() });
    let mut s = Session::new(prj, None);
    let start = s.prj.clone();
    // Dragging: nothing follows before the gesture ends.
    s.prj.test_edit().pages[0].symbols[0].pos = p(150.0, 120.0);
    s.commit(false);
    assert_eq!(s.prj.pages[0].symbols[0].tag, "+CAB1-K1");
    assert!(s.commit(true));
    assert_eq!(s.prj.pages[0].symbols[0].tag, "+FIELD-K1");
    s.undo();
    assert_eq!(s.prj, start);
    // A tag in use is kept and reported once.
    s.prj.test_edit().pages[0].symbols[0].tag = "+CAB1-K2".into();
    s.commit(true);
    s.prj.test_edit().pages[0].symbols[0].pos = p(150.0, 120.0);
    s.commit(true);
    assert_eq!(s.prj.pages[0].symbols[0].tag, "+CAB1-K2");
    assert_eq!(std::mem::take(&mut s.structure_kept).len(), 1);
    s.commit(true);
    assert!(s.structure_kept.is_empty());
}

#[test]
fn a_structure_box_change_leaves_no_phantom_undo_step_behind() {
    use openecraft_core::geom::p;
    use openecraft_core::structure::Dt;
    let mut prj = Project::default();
    let b = openecraft_core::structure_boxes::new_box(&mut prj, p(100.0, 100.0), p(200.0, 200.0), Dt::parse_structure("+FIELD"), "");
    prj.pages[0].structure_boxes.push(b);
    let id = prj.new_id();
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id, sym: "coil".into(), pos: p(150.0, 150.0), tag: "+FIELD-K2".into(), ..Default::default() });
    let mut s = Session::new(prj, None);
    let rows = |s: &Session| s.prj.structures.segments.iter().map(|r| r.identifier.clone()).collect::<Vec<_>>();
    assert!(rows(&s).contains(&"FIELD".to_string()));
    s.prj.test_edit().pages[0].structure_boxes[0].structure = Dt::parse_structure("+YARD");
    assert!(s.commit(true));
    assert_eq!(s.prj.pages[0].symbols[0].tag, "+YARD-K2");
    assert!(!rows(&s).contains(&"FIELD".to_string()));
    // The next frames change nothing: one undo step, and redo stays possible after an undo.
    assert!(!s.commit(true));
    s.undo();
    assert!(!s.commit(true));
    assert!(s.history.can_redo());
    assert_eq!(s.prj.pages[0].symbols[0].tag, "+FIELD-K2");
}

#[test]
fn files_of_another_program_are_taken_over_and_undo_keeps_them() {
    use openecraft_core::store::split_folder as folder;
    let dir = std::env::temp_dir().join(format!("openecraft-session-foreign-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let index = dir.join("p.oecp");
    folder::save(&index, &demo_project()).unwrap();
    let path = index.display().to_string();
    let (prj, _, read) = folder::open_tracked(&index).unwrap();
    let mut s = Session::new(Project::default(), None);
    s.replace(prj, Some(path.clone()), Some(read));
    assert!(s.tracked.as_ref().is_some_and(|t| t.is_for(&index)));
    // An edit of ours, committed as an undo step.
    s.prj.test_edit().pages[0].description = "Ours".into();
    assert!(s.commit(true));
    // Another program changes another page; our save keeps it.
    let mut theirs = demo_project();
    theirs.pages[1].description = "Theirs".into();
    let name = format!("pages/{}.json", theirs.pages[1].id);
    std::fs::write(dir.join(&name), &openecraft_core::storage::split(&theirs).unwrap()[&name]).unwrap();
    let saved = folder::save_tracked(&index, &s.prj, &mut s.tracked).unwrap();
    assert_eq!((saved.changed, saved.foreign), (1, 1));
    let names = s.tracked.as_ref().unwrap().foreign().clone();
    let (disk, _, read) = folder::open_tracked(&index).unwrap();
    s.take_over(&disk, &names, read);
    assert!(s.prj == disk && !s.dirty());
    assert_eq!((s.prj.pages[0].description.as_str(), s.prj.pages[1].description.as_str()), ("Ours", "Theirs"));
    // Undo takes back our edit and leaves theirs; the project then differs from its files.
    assert!(s.history.can_undo());
    s.undo();
    assert_eq!((s.prj.pages[0].description == "Ours", s.prj.pages[1].description.as_str()), (false, "Theirs"));
    assert!(s.dirty());

    // A restored project takes the stamps of the last run, if they are of its file.
    let stamps = folder::track(&index).unwrap();
    let mut restored = Session::new(demo_project(), Some(path));
    assert!(restored.tracked.as_ref() == Some(&folder::Tracked::unknown(&index)));
    restored.restore_tracked(Some(folder::track(&dir.join("other.oecp")).unwrap_or_default()));
    assert!(restored.tracked.as_ref() == Some(&folder::Tracked::unknown(&index)));
    restored.restore_tracked(Some(stamps.clone()));
    assert!(restored.tracked.as_ref() == Some(&stamps));
    let mut file = Session::new(demo_project(), Some("demo.oec".into()));
    file.restore_tracked(Some(stamps));
    assert!(file.tracked.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A device placed by any edit has its id after the commit, so later edits that
/// create objects do not change it and it is the same in every save.
#[test]
fn a_committed_device_keeps_its_id_in_later_saves() {
    let mut s = Session::new(demo_project(), None);
    let pi = s.prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    let mut sym = s.prj.pages[pi].symbols[0].clone();
    sym.id = s.prj.test_edit().new_id();
    sym.tag = "-K555".into();
    s.prj.test_edit().pages[pi].symbols.push(sym);
    s.commit(true);
    let id = s.prj.device_id("-K555").expect("id after the commit");
    let _ = s.prj.test_edit().new_id();
    s.commit(true);
    assert_eq!(s.prj.device_id("-K555"), Some(id));
    // The file names it by id: the row of its name.
    let saved: serde_json::Value = serde_json::from_str(&s.prj.to_json()).unwrap();
    assert!(saved["names"].as_array().unwrap().iter().any(|r| r["id"] == id && r["name"] == "-K555"));
}

#[test]
fn edit_commits_one_named_undo_step_from_its_origin() {
    use openecraft_core::engine::Origin;
    let mut s = Session::new(Project::default(), None);
    s.edit(Origin::Mcp, "rename_project", |p| p.info.name = "Renamed".into());
    assert_eq!(s.prj.info.name, "Renamed");
    assert_eq!(s.history.undo_steps(), 1);
    let entry = s.history.log().entries().last().unwrap();
    assert_eq!((entry.txn.origin, entry.txn.command.as_str()), (Origin::Mcp, "rename_project"));
    assert_eq!(s.history.origin, Origin::default(), "the origin of later steps is as before");
    s.undo();
    assert_eq!(s.prj.info.name, Project::default().info.name);
}

#[test]
fn undo_and_redo_keep_the_current_page_inside_the_project() {
    // Issue 785: a new section with its page at the end, shown, then undone from the ribbon: the panes
    // drawn later in the frame read the current page, which was one past the last.
    let mut s = Session::new(demo_project(), None);
    let pages = s.prj.pages.len();
    s.edit(openecraft_core::engine::Origin::default(), "new_section", |prj| {
        let id = openecraft_core::sections::add(prj, 0, "");
        openecraft_core::ops::add_page_in(prj, openecraft_core::model::PageKind::Schematic, id)
    });
    s.page = s.prj.pages.len() - 1;
    assert_eq!(s.page, pages, "the new page is the last");
    s.undo();
    assert_eq!(s.prj.pages.len(), pages);
    assert!(s.page < s.prj.pages.len());
    // Redo of a step that removed the last page.
    s.edit(openecraft_core::engine::Origin::default(), "delete_page", |prj| {
        prj.pages.pop();
    });
    s.undo();
    s.page = s.prj.pages.len() - 1;
    s.redo();
    assert!(s.page < s.prj.pages.len());
}

mod typed {
    use super::*;
    use openecraft_core::engine::{Op, Origin, PropRef, TypedOp, Value};
    use openecraft_core::geom::p;

    fn session() -> (Session, u64) {
        let s = Session::new(demo_project(), None);
        let id = s.prj.pages.iter().flat_map(|pg| &pg.symbols).next().unwrap().id;
        (s, id)
    }

    fn pos(s: &Session, id: u64) -> openecraft_core::geom::P {
        s.prj.pages.iter().flat_map(|pg| &pg.symbols).find(|x| x.id == id).unwrap().pos
    }

    fn set_pos(s: &Session, id: u64, x: f32) -> Op {
        Op::Typed(TypedOp::set(&s.prj, id, PropRef::SymbolPos, Value::Pos(p(x, 7.0))).unwrap())
    }

    #[test]
    fn a_region_with_values_only_keeps_the_commit_of_typed_ops_to_their_pages() {
        use openecraft_core::engine::stats;
        use openecraft_core::model::region::Region;
        let (mut s, id) = session();
        assert!(!s.prj.pages.iter().any(openecraft_core::structure::has_givers));
        let pi = s.prj.pages.iter().position(|pg| pg.symbols.iter().any(|x| x.id == id)).unwrap();
        let square = vec![p(0.0, 0.0), p(1000.0, 0.0), p(1000.0, 1000.0), p(0.0, 1000.0)];
        let region = Region { id: 9_000_001, polygon: square, values: [("user.zone".to_string(), "Z1".to_string())].into(), ..Default::default() };
        s.prj.test_edit().pages[pi].regions.push(region);
        s.commit(true);
        let pages = s.prj.pages.len();
        let op = set_pos(&s, id, 42.0);
        s.apply_ops(vec![op]).unwrap();
        stats::reset();
        s.commit(true);
        assert!(stats::counts().pages_compared < pages, "the typed ops name their page: no whole-project commit");
        // A region that gives an identifier renames devices: the project is compared whole.
        s.prj.test_edit().pages[pi].regions[0].assigns.location = "FIELD".into();
        s.commit(true);
        let op = set_pos(&s, id, 44.0);
        s.apply_ops(vec![op]).unwrap();
        stats::reset();
        s.commit(true);
        assert!(stats::counts().pages_compared >= pages);
    }

    #[test]
    fn undo_drops_the_open_edit_with_no_step_to_take_back() {
        let (mut s, id) = session();
        let start = pos(&s, id);
        assert!(!s.history.can_undo());
        let op = set_pos(&s, id, 42.0);
        s.apply_ops(vec![op]).unwrap();
        s.undo();
        assert!(!s.has_open_ops());
        assert_eq!(pos(&s, id), start, "the open edit is taken back");
        s.commit(true);
        assert_eq!(pos(&s, id), start);
        assert!(!s.history.can_undo(), "no step of the dropped edit");
    }

    #[test]
    fn the_device_index_forgets_an_open_edit_undone_with_no_step_to_take_back() {
        let (mut s, _) = session();
        let plugins = Plugins::new(Vec::<String>::new());
        s.refresh(&plugins, false);
        let sym = s.prj.pages.iter().flat_map(|pg| &pg.symbols).find(|x| !x.tag.is_empty()).unwrap().id;
        let op = Op::Typed(TypedOp::set(&s.prj, sym, PropRef::SymbolTag, Value::Text("-X999".into())).unwrap());
        s.apply_ops(vec![op]).unwrap();
        // While editing the index follows the open edit.
        s.refresh(&plugins, true);
        assert!(s.index.devices.contains_key("-X999"));
        let rev = s.history.rev;
        assert!(s.can_undo(), "an open edit can be undone");
        s.undo();
        assert!(s.history.rev > rev);
        assert!(!s.can_undo());
        // As the editor: the commit at the end of the frame, the index in the next one.
        s.commit(true);
        s.refresh(&plugins, false);
        assert!(!s.index.devices.contains_key("-X999"));
    }

    #[test]
    fn a_drag_is_one_undo_step_however_many_frames_it_took() {
        let (mut s, id) = session();
        let start = pos(&s, id);
        let steps = s.history.undo_steps();
        for x in 1..=60 {
            let op = set_pos(&s, id, x as f32);
            s.apply_ops(vec![op]).unwrap();
            // The user is still dragging: nothing is committed.
            assert!(!s.commit(false));
        }
        assert_eq!(s.history.undo_steps(), steps);
        assert!(s.has_open_ops() && s.commit(true));
        assert_eq!(s.history.undo_steps(), steps + 1);
        // The 60 frames are one op.
        let entry = s.history.log().entries().last().unwrap();
        assert_eq!(entry.txn.ops.len(), 1);
        assert_eq!(pos(&s, id), p(60.0, 7.0));
        s.undo();
        assert_eq!(pos(&s, id), start);
        s.redo();
        assert_eq!(pos(&s, id), p(60.0, 7.0));
    }

    #[test]
    fn a_drag_that_ends_where_it_began_is_no_step() {
        let (mut s, id) = session();
        let start = pos(&s, id);
        let steps = s.history.undo_steps();
        for x in [start.x + 5.0, start.x] {
            let op = Op::Typed(TypedOp::set(&s.prj, id, PropRef::SymbolPos, Value::Pos(p(x, start.y))).unwrap());
            s.apply_ops(vec![op]).unwrap();
        }
        assert!(!s.commit(true));
        assert_eq!(s.history.undo_steps(), steps);
    }

    fn plc_op(s: &Session, f: impl FnOnce(&mut openecraft_core::plc_hw::Hardware)) -> Op {
        use openecraft_core::engine::FieldValue;
        use std::sync::Arc;
        let mut hw = s.prj.plc.clone();
        f(&mut hw);
        Op::Typed(TypedOp::SetField { before: Arc::new(FieldValue::plc(s.prj.plc.clone())), after: Arc::new(FieldValue::plc(hw)) })
    }

    fn set_comment(s: &Session, comment: &str) -> Op {
        plc_op(s, |hw| hw.stations[0].comment = comment.into())
    }

    #[test]
    fn typing_into_a_field_is_one_op() {
        let (mut s, _) = session();
        let op = plc_op(&s, |hw| hw.stations.push(openecraft_core::plc_hw::Station { name: "PLC1".into(), ..Default::default() }));
        s.edit_ops(Origin::Editor, "set_station", vec![op]).unwrap();
        let (before, steps) = (s.prj.plc.clone(), s.history.undo_steps());
        for n in 1..=5 {
            let op = set_comment(&s, &"x".repeat(n));
            s.apply_ops(vec![op]).unwrap();
        }
        assert!(s.commit(true));
        assert_eq!(s.history.undo_steps(), steps + 1);
        let entry = s.history.log().entries().last().unwrap();
        assert_eq!(entry.txn.ops.len(), 1, "the keystrokes are one op");
        assert_eq!(s.prj.plc.stations[0].comment, "xxxxx");
        s.undo();
        assert!(s.prj.plc == before);
        s.redo();
        assert_eq!(s.prj.plc.stations[0].comment, "xxxxx");
        // Typed back to where it began: no op, no step.
        for c in ["y", "xxxxx"] {
            let op = set_comment(&s, c);
            s.apply_ops(vec![op]).unwrap();
        }
        assert!(!s.has_open_ops());
        assert!(!s.commit(true));
        assert_eq!(s.history.undo_steps(), steps + 1);
    }

    /// The ops that replace the first two wires of the first page with wires of colour `color`.
    fn colour_wires(s: &Session, color: &str) -> Vec<Op> {
        use openecraft_core::engine::Object;
        let pg = s.prj.pages.iter().find(|pg| pg.wires.len() >= 2).unwrap();
        pg.wires[..2]
            .iter()
            .map(|w| {
                let mut after = w.clone();
                after.color = color.into();
                Op::Typed(TypedOp::Update { object: w.id, page: pg.id, before: Object::Wire(Box::new(w.clone())), after: Object::Wire(Box::new(after)) })
            })
            .collect()
    }

    #[test]
    fn typing_into_the_field_of_whole_objects_is_one_op_per_object() {
        let (mut s, _) = session();
        let steps = s.history.undo_steps();
        let start = s.prj.pages.clone();
        for color in ["B", "BU", "BU WH"] {
            let ops = colour_wires(&s, color);
            s.apply_ops(ops).unwrap();
        }
        assert!(s.commit(true));
        assert_eq!(s.history.undo_steps(), steps + 1);
        let entry = s.history.log().entries().last().unwrap();
        assert_eq!(entry.txn.ops.len(), 2, "one op per wire");
        s.undo();
        assert!(s.prj.pages == start);
        // Typed back to where it began: no op, no step.
        let colors: Vec<String> = s.prj.pages.iter().find(|pg| pg.wires.len() >= 2).unwrap().wires[..2].iter().map(|w| w.color.clone()).collect();
        let ops = colour_wires(&s, "RD");
        s.apply_ops(ops).unwrap();
        let back: Vec<Op> = colour_wires(&s, "")
            .into_iter()
            .zip(&colors)
            .map(|(op, c)| match op {
                Op::Typed(TypedOp::Update { object, page, before, after: openecraft_core::engine::Object::Wire(mut w) }) => {
                    w.color = c.clone();
                    Op::Typed(TypedOp::Update { object, page, before, after: openecraft_core::engine::Object::Wire(w) })
                }
                op => op,
            })
            .collect();
        s.apply_ops(back).unwrap();
        assert!(!s.has_open_ops());
    }

    #[test]
    fn an_update_of_a_page_keeps_its_place_between_those_of_its_wire() {
        use openecraft_core::engine::{Object, PROJECT};
        let (mut s, _) = session();
        let start = s.prj.project.clone();
        let recolour = |s: &mut Session, color: &str| {
            let op = colour_wires(s, color).remove(0);
            s.apply_ops(vec![op]).unwrap();
        };
        recolour(&mut s, "B");
        // The page as it is now holds the wire in that colour.
        let pg = s.prj.pages.iter().find(|pg| pg.wires.len() >= 2).unwrap().clone();
        let mut after = pg.clone();
        after.description.push('x');
        s.apply_ops(vec![Op::Typed(TypedOp::Update { object: pg.id, page: PROJECT, before: Object::Page(Box::new(pg)), after: Object::Page(Box::new(after)) })]).unwrap();
        recolour(&mut s, "BU");
        assert_eq!(s.prj.open.len(), 3, "the wire is not merged past its page");
        // In this order the ops still apply to the project they began with.
        let mut again = start;
        again.apply_step(&s.prj.open).unwrap();
        assert!(again.pages == s.prj.pages);
    }

    #[test]
    fn a_failing_op_changes_nothing() {
        let (mut s, id) = session();
        let before = s.prj.clone();
        let good = set_pos(&s, id, 11.0);
        let rot = s.prj.pages.iter().flat_map(|pg| &pg.symbols).find(|x| x.id == id).unwrap().rot;
        let stale = Op::Typed(TypedOp::SetProp { object: id, page: 0, prop: PropRef::SymbolRot, before: Value::Quarters((rot + 1) % 4), after: Value::Quarters(1) });
        assert!(s.apply_ops(vec![good, stale]).is_err());
        assert!(!s.has_open_ops());
        assert!(s.prj == before);
    }

    #[test]
    fn delete_paste_and_undo_keep_the_ids() {
        use openecraft_core::ops;
        let (mut s, _) = session();
        let page = s.prj.pages.iter().position(|pg| pg.symbols.len() > 1).unwrap();
        let sel: std::collections::BTreeSet<u64> = s.prj.pages[page].symbols.iter().map(|x| x.id).take(2).collect();
        let before = s.prj.clone();
        let ops = ops::delete_ops(&s.prj, page, &sel).unwrap();
        s.edit_ops(Origin::Editor, "delete", ops).unwrap();
        assert!(s.prj.pages[page].symbols.iter().all(|x| !sel.contains(&x.id)));
        s.undo();
        assert!(s.prj == before);
        s.redo();
        s.undo();
        let ids: Vec<u64> = s.prj.pages[page].symbols.iter().map(|x| x.id).collect();
        assert_eq!(ids, before.pages[page].symbols.iter().map(|x| x.id).collect::<Vec<_>>());

        let clip = ops::copy(&s.prj.pages[page], &sel);
        let (pasted, ops) = ops::paste_ops(&s.prj, page, &clip, p(500.0, 500.0)).unwrap();
        s.edit_ops(Origin::Editor, "paste", ops).unwrap();
        let has = |s: &Session| pasted.iter().all(|id| s.prj.pages[page].symbols.iter().any(|x| x.id == *id));
        assert!(has(&s));
        s.undo();
        assert!(!pasted.iter().any(|id| s.prj.pages[page].symbols.iter().any(|x| x.id == *id)));
        s.redo();
        assert!(has(&s));
    }

    #[test]
    fn a_pending_edit_does_not_lose_a_delete() {
        use openecraft_core::ops;
        let (mut s, _) = session();
        let page = s.prj.pages.iter().position(|pg| pg.symbols.len() > 1).unwrap();
        let a = s.prj.pages[page].symbols[0].id;
        // An edit not committed yet (typing), then a delete of the same symbol.
        s.prj.test_edit().pages[page].symbols[0].label = "typing".into();
        let sel = std::collections::BTreeSet::from([a]);
        let ops = ops::delete_ops(&s.prj, page, &sel).unwrap();
        s.edit_ops(Origin::Editor, "delete", ops).unwrap();
        assert!(s.prj.pages[page].symbols.iter().all(|x| x.id != a));
        s.undo();
        assert!(s.prj.pages[page].symbols.iter().any(|x| x.id == a));
    }

    #[test]
    fn what_the_working_copy_gains_beyond_the_ops_joins_the_step() {
        // A new device gets its hidden id at the commit; undo takes it back with the symbol.
        let (mut s, _) = session();
        let page = 0;
        let def = s.prj.symbol("cb1").unwrap();
        let (id, ops) = openecraft_core::ops::place_symbol_ops(&s.prj, page, &Default::default(), &def, p(40.0, 40.0), 0, false).unwrap();
        s.edit_ops(Origin::Editor, "place", ops).unwrap();
        let tag = s.prj.pages[page].symbols.iter().find(|x| x.id == id).unwrap().tag.clone();
        assert!(s.prj.device_id(&tag).is_some());
        let with = s.prj.clone();
        s.undo();
        assert!(s.prj.device_id(&tag).is_none());
        s.redo();
        assert!(s.prj == with);
    }
}

mod queries {
    use super::*;
    use openecraft_core::engine::{Op, Origin, PropRef, TypedOp, Value};
    use openecraft_core::geom::p;
    use openecraft_core::model::ReportKind;
    use openecraft_i18n::Lang;

    fn simple() -> (Session, Plugins) {
        let plugins = Plugins::new(Vec::<String>::new());
        let mut s = Session::new((openecraft_core::sample::EXAMPLES[0].build)(), None);
        s.refresh(&plugins, false);
        opened(&mut s, &plugins);
        assert!(s.prj.layout.enclosures.is_empty(), "no routing to wait for");
        (s, plugins)
    }

    fn clear_page(s: &mut Session) {
        let page = s.page;
        s.prj.test_edit().pages[page].symbols.clear();
        s.commit(true);
    }

    fn counts(s: &Session) -> (usize, usize, usize) {
        let q = s.queries();
        (q.recomputed("page_index"), q.recomputed("page_scan"), q.reports_recomputed())
    }

    fn same_as_fresh(s: &Session) {
        let fresh = Analysis::build(&s.prj);
        let an = &s.analysis;
        assert_eq!(an.index, fresh.index);
        assert!(an.netlist == fresh.netlist && an.open == fresh.open);
        assert_eq!(an.connections, fresh.connections);
        assert_eq!(an.wiring, fresh.wiring);
        assert_eq!(an.changes, fresh.changes);
    }

    fn move_first_symbol(s: &mut Session, x: f32) {
        let id = s.prj.pages.iter().flat_map(|pg| &pg.symbols).next().unwrap().id;
        let op = Op::Typed(TypedOp::set(&s.prj, id, PropRef::SymbolPos, Value::Pos(p(x, 7.0))).unwrap());
        s.edit_ops(Origin::Editor, "move", vec![op]).unwrap();
    }

    #[test]
    fn edits_on_pages_of_old_files_without_ids_are_taken() {
        let (mut s, plugins) = simple();
        for pg in &mut s.prj.test_edit().pages {
            pg.id = 0;
        }
        s.commit(true);
        s.refresh(&plugins, false);
        for x in [1.0, 2.0] {
            move_first_symbol(&mut s, x);
            s.refresh(&plugins, false);
            same_as_fresh(&s);
        }
    }

    #[test]
    fn the_revision_changes_follow_an_edit_after_an_undone_release() {
        let (mut s, plugins) = simple();
        openecraft_core::revision::create(&mut s.prj.test_edit(), "A", "2024-01-01", "me", "", false);
        s.commit(true);
        s.refresh(&plugins, false);
        s.undo();
        s.refresh(&plugins, false);
        move_first_symbol(&mut s, 3.0);
        s.refresh(&plugins, false);
        openecraft_core::revision::create(&mut s.prj.test_edit(), "B", "2024-01-02", "me", "", false);
        s.commit(true);
        s.refresh(&plugins, false);
        same_as_fresh(&s);
        s.prj.test_edit().revisions.pop();
        move_first_symbol(&mut s, 4.0);
        s.refresh(&plugins, false);
        same_as_fresh(&s);
    }

    #[test]
    fn an_idle_frame_computes_nothing() {
        let (mut s, plugins) = simple();
        let (id, before) = (s.analysis.id, counts(&s));
        for _ in 0..3 {
            s.refresh(&plugins, false);
        }
        assert_eq!((s.analysis.id, counts(&s)), (id, before));
    }

    #[test]
    fn an_edit_computes_only_what_it_touches() {
        let (mut s, plugins) = simple();
        let (id, (pages, scans, _)) = (s.analysis.id, counts(&s));
        assert!(s.prj.pages.iter().filter(|p| !p.symbols.is_empty()).count() > 0);
        clear_page(&mut s);
        s.refresh(&plugins, false);
        let (now_pages, now_scans, _) = counts(&s);
        assert_ne!(s.analysis.id, id);
        assert_eq!(now_pages - pages, 1, "the index reads the page again and patches its merge");
        assert!(now_scans - scans <= 2, "one page is scanned for each of the two netlists");
        same_as_fresh(&s);
    }

    #[test]
    fn edits_that_cancel_out_before_the_frame_compute_nothing() {
        let (mut s, plugins) = simple();
        let before = counts(&s);
        clear_page(&mut s);
        s.undo();
        s.refresh(&plugins, false);
        assert_eq!(counts(&s), before);
        assert_eq!(s.analysis_rev, s.history.rev);
    }

    #[test]
    fn a_language_switch_computes_the_reports_again_and_nothing_else() {
        let (mut s, plugins) = simple();
        s.analysis.report(&s.prj, ReportKind::ALL[0]).unwrap();
        let (pages, scans, tables) = counts(&s);
        assert!(tables > 0);
        let other = if openecraft_i18n::lang() == Lang::De { Lang::En } else { Lang::De };
        openecraft_i18n::with_lang(other, || {
            s.refresh(&plugins, false);
            s.analysis.report(&s.prj, ReportKind::ALL[0]).unwrap();
            assert_eq!(counts(&s), (pages, scans, tables + 1));
        });
    }

    #[test]
    fn the_results_equal_a_fresh_build_after_a_sequence_of_edits() {
        let (mut s, plugins) = simple();
        for step in 0..4 {
            match step {
                0 | 2 => clear_page(&mut s),
                1 => s.undo(),
                _ => {
                    let page = s.prj.pages.len() - 1;
                    s.prj.test_edit().pages.remove(page);
                    s.commit(true);
                }
            }
            s.refresh(&plugins, false);
            same_as_fresh(&s);
        }
    }

    #[test]
    fn an_edit_compares_only_the_pages_it_names() {
        let (mut s, plugins) = simple();
        let pages = s.prj.pages.len();
        assert!(pages > 1);
        clear_page(&mut s);
        s.refresh(&plugins, false);
        // The netlist queries, the index and the panel queries compare the one page.
        assert_eq!(s.queries().compared(), 3);
        same_as_fresh(&s);
        let mut fresh = QueryDb::default();
        fresh.analyse(&s.prj);
        assert_eq!(fresh.compared(), 3 * pages, "without a change set every page is compared");
    }

    #[test]
    fn a_language_switch_compares_no_page() {
        let (mut s, plugins) = simple();
        let other = if openecraft_i18n::lang() == Lang::De { Lang::En } else { Lang::De };
        openecraft_i18n::with_lang(other, || s.refresh(&plugins, false));
        assert_eq!(s.queries().compared(), 0);
    }

    #[test]
    fn an_added_page_and_a_changed_project_field_are_taken() {
        let (mut s, plugins) = simple();
        let mut page = s.prj.pages[s.page].clone();
        page.id = page.id.wrapping_add(1_000_003);
        s.prj.test_edit().pages.push(page);
        s.commit(true);
        s.refresh(&plugins, false);
        same_as_fresh(&s);
        s.prj.test_edit().info.name.push('x');
        s.commit(true);
        s.refresh(&plugins, false);
        same_as_fresh(&s);
        s.prj.test_edit().pages.swap(0, 1);
        s.commit(true);
        s.refresh(&plugins, false);
        same_as_fresh(&s);
    }

    #[test]
    fn a_replaced_project_is_built_without_a_change_set() {
        let (mut s, plugins) = simple();
        let other = (openecraft_core::sample::EXAMPLES[1].build)();
        s.replace(other, None, None);
        s.refresh(&plugins, false);
        opened(&mut s, &plugins);
        same_as_fresh(&s);
    }

    #[test]
    fn a_snapshot_keeps_the_results_of_the_session() {
        let (s, plugins) = simple();
        let mut snapshot = s.snapshot(&plugins);
        let before = s.queries().recomputed("page_index");
        snapshot.analyse();
        assert_eq!(snapshot.queries().recomputed("page_index"), before, "nothing is computed again");
    }
}

/// Roadmap 1.2: a frame without a write compares nothing, and the index reads again only
/// the pages an edit changed.
#[test]
fn an_idle_frame_compares_nothing_and_the_index_reads_only_changed_pages() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(openecraft_core::sample::bench_project(20, 1), None);
    s.refresh(&plugins, false);
    let (rev, writes, builds) = (s.history.rev, s.prj.writes(), s.index_db.builds());
    assert!(builds > 0);
    // Idle frames: no commit, no index build.
    assert!(!s.commit(true));
    s.refresh(&plugins, true);
    s.refresh(&plugins, false);
    assert_eq!((s.history.rev, s.prj.writes(), s.index_db.builds()), (rev, writes, builds), "an idle frame builds no index");
    // A committed edit of one page: one page compared.
    let (pi, si) = s.prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().position(|x| !x.tag.is_empty() && s.index.devices.keys().any(|k| k.ends_with(&x.tag))).map(|si| (pi, si))).unwrap();
    s.prj.test_edit().pages[pi].symbols[si].tag = "-K99".into();
    assert!(s.commit(true));
    s.refresh(&plugins, false);
    assert_eq!(s.index_db.compared(), 1);
    assert_eq!(s.index, Index::build(&s.prj));
    assert!(s.index.devices.keys().any(|k| k.contains("K99")), "{:?}", s.index.devices.keys().take(5).collect::<Vec<_>>());
    // Undo is applied by the history: no write to compare, the index follows the revision.
    s.undo();
    assert!(!s.commit(true));
    s.refresh(&plugins, false);
    assert!(!s.index.devices.keys().any(|k| k.contains("K99")));
    assert_eq!(s.index, Index::build(&s.prj));
    // A drag (writes not committed yet): the index follows every write.
    s.prj.test_edit().pages[pi].symbols[si].tag = "-K98".into();
    assert!(!s.commit(false));
    s.refresh(&plugins, true);
    assert!(s.index.devices.keys().any(|k| k.contains("K98")));
}

#[test]
fn the_first_commit_after_opening_a_folder_of_an_older_format_writes_its_pages_as_rows() {
    let dir = std::env::temp_dir().join(format!("openecraft-session-older-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut named = demo_project();
    for (i, pg) in named.pages.iter_mut().enumerate().take(3) {
        (pg.function, pg.location) = (format!("A1.P{i}"), "CAB1".to_string());
    }
    named.normalize();
    ProjectFolder::create(&dir.join("plant"), &named).unwrap();
    let dir = dir.join("plant");
    let manifest = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let demo = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    let held: Vec<_> = demo.pages.iter().filter(|p| openecraft_core::model::structure_refs::held_on(p) > 0).collect();
    assert!(held.len() > 1, "the demo names structure identifiers");
    // The folder as format 5 wrote it: the pages hold their identifiers as texts.
    for pg in &demo.pages {
        std::fs::write(dir.join(format!("pages/{}.json", pg.id)), serde_json::to_string(pg).unwrap()).unwrap();
    }
    let index = dir.join("project.json");
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    v["project"]["format"] = serde_json::json!(5);
    std::fs::write(&index, serde_json::to_string(&v).unwrap()).unwrap();
    let mut s = open_folder(&manifest);
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    assert!(!s.dirty());
    for pg in held {
        let text = std::fs::read_to_string(dir.join(format!("pages/{}.json", pg.id))).unwrap();
        assert!(!text.contains(&format!("\"{}\"", pg.function)) || pg.function.is_empty(), "page {}: {text}", pg.id);
    }
    // The pages read back as they were.
    let back = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    assert_eq!(back.pages.iter().map(|p| p.function.clone()).collect::<Vec<_>>(), demo.pages.iter().map(|p| p.function.clone()).collect::<Vec<_>>());
}

mod tracked_changes {
    use super::*;
    use openecraft_core::changes::Input;
    use openecraft_core::engine::{stats, Op, Origin, PropRef, TypedOp, Value};
    use openecraft_core::geom::p;
    use openecraft_core::model::Project;

    /// A session on a large project, its analysis built, and the symbol of a page in the middle.
    fn large() -> (Session, Plugins, u64, u64) {
        let plugins = Plugins::new(Vec::<String>::new());
        let mut s = Session::new(openecraft_core::sample::bench_project(120, 1), None);
        s.refresh(&plugins, false);
        let pg = (s.prj.pages.len() / 2..).map(|i| &s.prj.pages[i]).find(|pg| !pg.symbols.is_empty()).unwrap();
        let (page, sym) = (pg.id, pg.symbols[0].id);
        (s, plugins, page, sym)
    }

    fn set_pos(s: &Session, id: u64, x: f32) -> Op {
        Op::Typed(TypedOp::set(&s.prj, id, PropRef::SymbolPos, Value::Pos(p(x, 7.0))).unwrap())
    }

    #[test]
    fn a_typed_edit_compares_and_copies_the_page_it_changed_only() {
        let (mut s, plugins, page, sym) = large();
        let before: Project = (*s.prj).clone();
        let rev = s.history.rev;
        let op = set_pos(&s, sym, 33.0);
        stats::reset();
        s.edit_ops(Origin::Editor, "move", vec![op]).unwrap();
        let counts = stats::counts();
        assert_eq!(counts.projects_cloned, 0, "{counts:?}");
        assert!(counts.pages_compared <= 2 && counts.pages_cloned <= 2, "{counts:?}");
        // The change set names the page and nothing else among the pages.
        let changes = s.history.changes_since(rev);
        assert!(changes.contains(Input::Page(page)) && !changes.contains(Input::Pages) && !changes.contains(Input::All), "{changes:?}");
        s.refresh(&plugins, false);
        assert_eq!(s.index, Index::build(&s.prj));
        // Undo and redo are exact.
        let after: Project = (*s.prj).clone();
        s.undo();
        assert!(s.prj == before);
        s.redo();
        assert!(s.prj == after);
    }

    #[test]
    fn a_drag_is_one_step_and_compares_one_page_at_its_end() {
        let (mut s, _, _, sym) = large();
        let before: Project = (*s.prj).clone();
        let steps = s.history.undo_steps();
        stats::reset();
        for x in 1..=20 {
            let op = set_pos(&s, sym, x as f32);
            s.apply_ops(vec![op]).unwrap();
            assert!(!s.commit(false));
        }
        assert_eq!(stats::counts().pages_compared, 0, "no comparison while dragging");
        assert!(s.commit(true));
        assert_eq!(s.history.undo_steps(), steps + 1);
        assert_eq!(s.history.log().entries().last().unwrap().txn.ops.len(), 1);
        let counts = stats::counts();
        assert_eq!(counts.projects_cloned, 0, "{counts:?}");
        assert!(counts.pages_compared <= 2, "{counts:?}");
        s.undo();
        assert!(s.prj == before);
    }

    #[test]
    fn a_command_of_one_page_compares_and_copies_that_page_only() {
        let (mut s, plugins, page, sym) = large();
        let name = s.prj.pages.iter().find(|pg| pg.id == page).unwrap().name.clone();
        let before: Project = (*s.prj).clone();
        let command = plugins.command("move_items").expect("built in").clone();
        let args = serde_json::json!({ "page": name, "ids": [sym], "dx": 5.0, "dy": 0.0 });
        let rev = s.history.rev;
        stats::reset();
        s.run_command(&plugins, &command, Origin::Editor, args.as_object().unwrap()).unwrap();
        let counts = stats::counts();
        assert_eq!(counts.projects_cloned, 0, "{counts:?}");
        assert!(counts.pages_compared <= 3, "{counts:?}");
        assert!(s.history.rev > rev && s.prj.pages.iter().find(|pg| pg.id == page).unwrap().symbols[0].pos != before.pages.iter().find(|pg| pg.id == page).unwrap().symbols[0].pos);
        let changes = s.history.changes_since(rev);
        assert!(changes.contains(Input::Page(page)) && !changes.contains(Input::All), "{changes:?}");
        let after: Project = (*s.prj).clone();
        s.undo();
        assert!(s.prj == before);
        s.redo();
        assert!(s.prj == after);
        // A failing command changes nothing and copies no project either.
        let bad = serde_json::json!({ "page": name, "ids": [sym], "dx": 1.0e6, "dy": 0.0 });
        stats::reset();
        assert!(s.run_command(&plugins, &command, Origin::Editor, bad.as_object().unwrap()).is_err());
        assert!(s.prj == after);
        assert_eq!(stats::counts().projects_cloned, 0);
    }

    /// What a one-symbol move made and committed costs the engine on the benchmark project of `pages` pages, after a
    /// first move has synced the ids of the project just opened.
    fn own_edit(pages: usize) -> stats::Counts {
        let mut s = Session::new(openecraft_core::sample::bench_project(pages, 1), None);
        let sym = s.prj.pages.iter().skip(10).find(|pg| !pg.symbols.is_empty()).unwrap().symbols[0].id;
        stats::reset();
        s.edit_ops(Origin::Editor, "move", vec![set_pos(&s, sym, 31.0)]).unwrap();
        assert!(stats::counts().ids_synced > 0, "the first commit syncs the ids of the project");
        let op = set_pos(&s, sym, 33.0);
        stats::reset();
        s.edit_ops(Origin::Editor, "move", vec![op]).unwrap();
        stats::counts()
    }

    #[test]
    fn an_own_edit_costs_the_same_on_a_project_four_times_as_large() {
        let (small, large) = (own_edit(60), own_edit(240));
        assert_eq!(small, large, "the pages and rows compared and copied follow the change, not the project");
        assert_eq!((small.projects_cloned, small.ids_synced), (0, 0), "{small:?}");
        assert!(small.pages_compared <= 2, "{small:?}");
    }

    #[test]
    fn a_move_syncs_no_ids_but_a_new_tag_and_an_undo_do() {
        let (mut s, _, _, sym) = large();
        s.edit_ops(Origin::Editor, "move", vec![set_pos(&s, sym, 31.0)]).unwrap();
        stats::reset();
        s.edit_ops(Origin::Editor, "move", vec![set_pos(&s, sym, 32.0)]).unwrap();
        assert_eq!(stats::counts().ids_synced, 0);
        // A new tag gives a device: its id is synced in the same step.
        let op = Op::Typed(TypedOp::set(&s.prj, sym, PropRef::SymbolTag, Value::Text("-K9999".into())).unwrap());
        stats::reset();
        s.edit_ops(Origin::Editor, "tag", vec![op]).unwrap();
        assert!(stats::counts().ids_synced > 0);
        assert!(s.prj.names.contains_key("-K9999"), "the new device has its id");
        // After an undo the next move syncs once again.
        s.undo();
        stats::reset();
        s.edit_ops(Origin::Editor, "move", vec![set_pos(&s, sym, 34.0)]).unwrap();
        assert!(stats::counts().ids_synced > 0);
        assert!(!s.prj.names.contains_key("-K9999"));
    }

    #[test]
    fn moves_on_a_project_holding_a_value_that_is_no_number_commit_without_a_panic() {
        let mut prj = openecraft_core::sample::bench_project(20, 1);
        prj.forms.frames.push(openecraft_core::frame::PlotFrame { name: "NaN".into(), margin: f32::NAN, ..Default::default() });
        let mut s = Session::new(prj, None);
        let sym = s.prj.pages.iter().find(|pg| !pg.symbols.is_empty()).unwrap().symbols[0].id;
        for x in [31.0, 32.0, 33.0] {
            s.edit_ops(Origin::Editor, "move", vec![set_pos(&s, sym, x)]).unwrap();
        }
        assert_eq!(s.prj.pages.iter().flat_map(|pg| &pg.symbols).find(|x| x.id == sym).unwrap().pos.x, 33.0);
    }

    #[test]
    fn an_idle_frame_copies_and_compares_nothing() {
        let (mut s, plugins, _, _) = large();
        stats::reset();
        for _ in 0..5 {
            assert!(!s.commit(true));
            s.refresh(&plugins, true);
        }
        let counts = stats::counts();
        assert_eq!((counts.pages_compared, counts.projects_cloned, counts.pages_cloned, counts.fields_cloned), (0, 0, 0, 0));
    }
}

#[test]
fn an_editor_rename_of_a_device_is_one_id_keyed_op_and_undo_and_redo_keep_the_id() {
    use openecraft_core::engine::{Op, Origin, TypedOp};
    let mut prj = demo_project();
    prj.normalize();
    let tag = prj.pages.iter().flat_map(|pg| &pg.symbols).find(|x| !x.tag.is_empty() && prj.names.contains_key(&x.tag)).unwrap().tag.clone();
    let id = prj.names[&tag];
    let mut s = Session::new(prj.clone(), None);
    s.edit(Origin::Editor, "rename_device", |p| openecraft_core::ops::rename_device(p, &tag, "-Z9"));
    let renames: Vec<_> = s.history.log().entries().last().unwrap().txn.ops.iter().filter(|o| matches!(o, Op::Typed(TypedOp::RenameDevice { .. }))).collect();
    assert_eq!(renames, [&Op::Typed(TypedOp::RenameDevice { id, before: tag.clone(), after: "-Z9".into() })]);
    assert_eq!(s.prj.names.get("-Z9"), Some(&id));
    let after = s.prj.clone();
    s.undo();
    assert!(s.prj == prj && s.prj.names.get(&tag) == Some(&id));
    s.redo();
    assert!(s.prj == after && s.prj.names.get("-Z9") == Some(&id));
}

type Queue = Arc<Mutex<Vec<openecraft_jobs::Work>>>;
type Calls = Arc<Mutex<Vec<(std::thread::ThreadId, String)>>>;

/// A runner that keeps the work until the test runs it.
fn queued() -> (Runner, Queue) {
    let queue = Queue::default();
    let q = queue.clone();
    (Runner::new(move |work| q.lock().unwrap().push(work), || {}), queue)
}

/// Runs the queued work, each on a thread of its own, in the order it was started.
fn drain(queue: &Queue) {
    let work: Vec<_> = std::mem::take(&mut *queue.lock().unwrap());
    for w in work {
        std::thread::spawn(w).join().unwrap();
    }
}

/// A check that tells on which thread it ran and for which project name.
struct Counting(Calls);

impl openecraft_api::Plugin for Counting {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "counting".into(), name: openecraft_api::Text::Borrowed("Counting"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        let calls = self.0.clone();
        reg.check("counting_check", "Counting", move |prj, _| {
            calls.lock().unwrap().push((std::thread::current().id(), prj.info.name.clone()));
            Ok(vec![Issue::plain(openecraft_core::issue::Severity::Info, prj.info.name.clone(), None)])
        });
        Ok(())
    }
}

fn counting_plugins() -> (Plugins, Calls) {
    let calls = Calls::default();
    let mut plugins = Plugins::new(Vec::<String>::new());
    plugins.add(&Counting(calls.clone()), openecraft_api::Origin::BuiltIn).unwrap();
    (plugins, calls)
}

fn rename(s: &mut Session, name: &str) {
    s.edit(openecraft_core::engine::Origin::default(), "rename_project", |p| p.info.name = name.into());
}

fn named(s: &Session) -> Vec<String> {
    s.analysis.issues.iter().filter(|i| i.check == "counting_check").map(|i| i.message()).collect()
}

/// Runs the queued work and the frames after it until nothing is left to build or check.
fn settle(s: &mut Session, plugins: &Plugins, queue: &Queue) {
    for _ in 0..20 {
        drain(queue);
        s.refresh(plugins, false);
        if !s.checking() && queue.lock().unwrap().is_empty() {
            return;
        }
    }
    panic!("the build and the checks do not end");
}

#[test]
fn the_structure_and_the_checks_of_an_edit_run_beside_the_window() {
    let (plugins, calls) = counting_plugins();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    calls.lock().unwrap().clear();
    let (issues, here, id, scanned) = (s.analysis.issues.len(), std::thread::current().id(), s.analysis.id, s.queries().scanned());
    rename(&mut s, "Edited");
    s.refresh(&plugins, false);
    assert!(s.checking() && queue.lock().unwrap().len() == 1, "the structure waits for a thread");
    assert!(calls.lock().unwrap().is_empty(), "no check ran in the frame of the edit");
    assert_eq!(s.analysis.id, id, "the analysis shown is the one before: nothing was built in the frame");
    assert_eq!(s.queries().scanned(), scanned, "no page was scanned in the frame");
    assert!(!s.analysis_current());
    assert_eq!(s.analysis.issues.len(), issues, "the issues before stay until the new ones are there");
    drain(&queue);
    assert!(s.checking(), "the result is taken by the next frame");
    s.refresh(&plugins, false);
    assert_ne!(s.analysis.id, id, "the structure of the newest revision is adopted");
    assert!(s.analysis_current());
    assert!(s.checking() && queue.lock().unwrap().len() == 1, "its checks wait for a thread");
    assert!(calls.lock().unwrap().is_empty());
    drain(&queue);
    s.refresh(&plugins, false);
    assert!(!s.checking());
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert!(calls.iter().all(|(t, name)| *t != here && name == "Edited"));
    assert_eq!(named(&s), vec!["Edited".to_string()]);
}

/// A plugin that tells on which thread it was asked for the reports of a project, and offers one named after it.
struct Listing(Calls);

impl openecraft_api::Plugin for Listing {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "listing".into(), name: openecraft_api::Text::Borrowed("Listing"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        let calls = self.0.clone();
        reg.report_source(move |prj, _| {
            calls.lock().unwrap().push((std::thread::current().id(), prj.info.name.clone()));
            let mut own = openecraft_api::Registry::default();
            own.report(format!("of_{}", prj.info.name), "Own", |_, _| Ok(Default::default()));
            own.reports
        });
        Ok(())
    }
}

#[test]
fn the_reports_of_a_project_are_asked_for_beside_the_window_once_per_edit() {
    let calls = Calls::default();
    let mut plugins = Plugins::new(Vec::<String>::new());
    plugins.add(&Listing(calls.clone()), openecraft_api::Origin::BuiltIn).unwrap();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    calls.lock().unwrap().clear();
    // A page less: the analysis shown is emptied until the build is there.
    s.edit(openecraft_core::engine::Origin::default(), "delete_page", |p| {
        p.info.name = "edited".into();
        p.pages.pop();
    });
    s.refresh(&plugins, false);
    assert!(calls.lock().unwrap().is_empty(), "the window does not wait for the plugin");
    assert!(s.analysis.reports().iter().any(|r| r.name == "device_list"), "the reports stay listed meanwhile");
    settle(&mut s, &plugins, &queue);
    assert!(s.analysis.reports().iter().any(|r| r.name == "of_edited"));
    let here = std::thread::current().id();
    let calls = calls.lock().unwrap();
    assert!(calls.len() == 1 && calls.iter().all(|(t, name)| *t != here && name == "edited"), "{calls:?}");
}

/// A plugin with a report of one row that tells on which thread it was made.
struct Slow(Calls);

impl openecraft_api::Plugin for Slow {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "slow".into(), name: openecraft_api::Text::Borrowed("Slow"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        let calls = self.0.clone();
        reg.report("slow_names", "Slow", move |prj, _| {
            calls.lock().unwrap().push((std::thread::current().id(), prj.info.name.clone()));
            let mut t = Table::new(["Name"]);
            t.push(vec![prj.info.name.clone()], None);
            Ok(t)
        });
        Ok(())
    }
}

#[test]
fn the_table_of_a_plugin_on_the_page_shown_is_made_beside_the_window() {
    use openecraft_core::report_blocks::{generate_all_with, page_table, ReportBlock};
    let calls = Calls::default();
    let mut plugins = Plugins::new(Vec::<String>::new());
    plugins.add(&Slow(calls.clone()), openecraft_api::Origin::BuiltIn).unwrap();
    let mut prj = demo_project();
    let kind = ReportId::new("slow_names");
    prj.report_blocks.push(ReportBlock { name: "Names".into(), kind, auto: true, ..Default::default() });
    let reports = plugins.reports_of(&prj);
    generate_all_with(&mut prj, reports).unwrap();
    let mut s = Session::new(prj, None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    s.page = s.prj.pages.iter().position(|p| p.kind == PageKind::Report(kind)).unwrap();
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    calls.lock().unwrap().clear();
    rename(&mut s, "Edited");
    s.refresh(&plugins, false);
    settle(&mut s, &plugins, &queue);
    // The page asks for its table when it is drawn.
    assert_eq!(page_table(&s.prj, &s.analysis, s.page).unwrap().rows, [["Edited"]]);
    let here = std::thread::current().id();
    let calls = calls.lock().unwrap();
    assert!(!calls.is_empty() && calls.iter().all(|(t, _)| *t != here), "{calls:?}");
}

#[test]
fn the_table_of_a_definition_on_the_page_shown_is_made_beside_the_window() {
    use openecraft_core::forms::{ReportColumn, ReportDef};
    use openecraft_core::report_blocks::{generate_all_with, page_table, ReportBlock};
    use openecraft_core::settings::{with_levels, Levels, UNDO_STEPS};
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let kind = ReportId::new("project_names");
    prj.forms.report_defs.push(ReportDef { name: "project_names".into(), columns: ["project.name", "project.undo_steps"].map(|f| ReportColumn { header: f.into(), format: f.into(), ..Default::default() }).into(), ..Default::default() });
    prj.report_blocks.push(ReportBlock { name: "Names".into(), kind, auto: true, ..Default::default() });
    let reports = plugins.reports_of(&prj);
    generate_all_with(&mut prj, reports).unwrap();
    let mut s = Session::new(prj, None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    s.page = s.prj.pages.iter().position(|p| p.kind == PageKind::Report(kind)).unwrap();
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    rename(&mut s, "Edited");
    s.refresh(&plugins, false);
    let before = s.analysis.reports_computed();
    drain(&queue);
    assert!(s.analysis.reports_computed() > before, "made by the build");
    settle(&mut s, &plugins, &queue);
    let table = page_table(&s.prj, &s.analysis, s.page).unwrap();
    assert!(!table.rows.is_empty() && table.rows.iter().all(|r| r[0] == "Edited"), "{:?}", table.rows);

    // The window asked the analysis before for its table meanwhile; the next edit still gives a new one.
    rename(&mut s, "Again");
    s.refresh(&plugins, false);
    drain(&queue);
    let shown = |s: &Session| page_table(&s.prj, &s.analysis, s.page).unwrap().rows[0].clone();
    assert_eq!(shown(&s)[0], "Edited", "the analysis shown gives its table");
    settle(&mut s, &plugins, &queue);
    assert_eq!(shown(&s)[0], "Again");
    rename(&mut s, "Last");
    s.refresh(&plugins, false);
    settle(&mut s, &plugins, &queue);
    assert_eq!(shown(&s)[0], "Last");

    // After a change of a setting of this computer the window computes nothing: the next analysis does.
    let before = shown(&s)[1].clone();
    assert_ne!(before, "4321");
    let levels = || Levels { user: [(UNDO_STEPS.to_string(), "4321".to_string())].into(), ..Default::default() };
    assert_eq!(with_levels(levels(), || shown(&s))[1], before);
    with_levels(levels(), || {
        s.set_runner(None);
        s.invalidate();
        s.refresh(&plugins, false);
        assert_eq!(shown(&s)[1], "4321");
    });
}

#[test]
fn an_edit_during_the_build_cancels_it_and_the_next_result_is_the_newest() {
    let (plugins, calls) = counting_plugins();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    calls.lock().unwrap().clear();
    rename(&mut s, "First");
    s.refresh(&plugins, false);
    assert!(s.checking());
    rename(&mut s, "Second");
    s.refresh(&plugins, false);
    assert_eq!(queue.lock().unwrap().len(), 2, "one build for each revision");
    drain(&queue);
    s.refresh(&plugins, false);
    assert!(s.analysis_current(), "the build of the first revision was not adopted, the second one was");
    settle(&mut s, &plugins, &queue);
    assert_eq!(calls.lock().unwrap().iter().map(|(_, n)| n.clone()).collect::<Vec<_>>(), vec!["Second".to_string()], "the first run stopped before its checks");
    assert_eq!(named(&s), vec!["Second".to_string()]);
}

#[test]
fn an_edit_while_the_structure_is_built_stops_the_build_at_its_next_step() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let queue = Queue::default();
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let (entered_tx, release_rx) = (Mutex::new(entered_tx), Mutex::new(release_rx));
    let (notified, first) = (Arc::new(std::sync::atomic::AtomicUsize::new(0)), Arc::new(std::sync::atomic::AtomicBool::new(true)));
    let (q, n) = (queue.clone(), notified.clone());
    // The job reports at each step: the first report of the first job waits for the test.
    let runner = Runner::new(move |work| q.lock().unwrap().push(work), move || {
        n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if first.swap(false, std::sync::atomic::Ordering::SeqCst) {
            entered_tx.lock().unwrap().send(()).unwrap();
            release_rx.lock().unwrap().recv().unwrap();
        }
    });
    s.set_runner(Some(runner));
    s.threaded = false;
    rename(&mut s, "First");
    s.refresh(&plugins, false);
    let first_job = std::mem::take(&mut *queue.lock().unwrap()).pop().expect("the build of the first revision");
    let running = std::thread::spawn(first_job);
    entered_rx.recv().unwrap();
    // The first build is at its first step: an edit and a frame cancel it.
    rename(&mut s, "Second");
    s.refresh(&plugins, false);
    release_tx.send(()).unwrap();
    running.join().unwrap();
    assert_eq!(notified.load(std::sync::atomic::Ordering::SeqCst), 2, "the build reported its first step and its end, not the steps after");
    assert!(s.checking() && !s.analysis_current());
    settle(&mut s, &plugins, &queue);
    assert!(s.analysis_current());
    let fresh = QueryDb::default().analyse(&s.prj);
    assert_eq!(format!("{:?}", s.analysis.netlist.nets), format!("{:?}", fresh.netlist.nets));
    assert_eq!(format!("{:?}", s.analysis.connections), format!("{:?}", fresh.connections));
}

/// A check that, for the project named "First", tells it started and waits until it is released.
struct Gate {
    entered: Mutex<std::sync::mpsc::Sender<()>>,
    release: Arc<Mutex<std::sync::mpsc::Receiver<()>>>,
    calls: Calls,
}

impl openecraft_api::Plugin for Gate {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "gate".into(), name: openecraft_api::Text::Borrowed("Gate"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        let (entered, release, calls) = (self.entered.lock().unwrap().clone(), self.release.clone(), self.calls.clone());
        reg.check("counting_check", "Gate", move |prj, _| {
            calls.lock().unwrap().push((std::thread::current().id(), prj.info.name.clone()));
            if prj.info.name == "First" {
                entered.send(()).unwrap();
                release.lock().unwrap().recv().unwrap();
            }
            Ok(vec![Issue::plain(openecraft_core::issue::Severity::Info, prj.info.name.clone(), None)])
        });
        Ok(())
    }
}

#[test]
fn an_edit_while_the_checks_run_cancels_the_running_job() {
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let calls = Calls::default();
    let mut plugins = Plugins::new(Vec::<String>::new());
    let gate = Gate { entered: Mutex::new(entered_tx), release: Arc::new(Mutex::new(release_rx)), calls: calls.clone() };
    plugins.add(&gate, openecraft_api::Origin::BuiltIn).unwrap();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    calls.lock().unwrap().clear();
    rename(&mut s, "First");
    s.refresh(&plugins, false);
    drain(&queue);
    s.refresh(&plugins, false);
    let first = std::mem::take(&mut *queue.lock().unwrap()).pop().expect("the checks of the first revision");
    let running = std::thread::spawn(first);
    entered_rx.recv().unwrap();
    // The first job is inside its check now: an edit and a frame cancel it.
    rename(&mut s, "Second");
    s.refresh(&plugins, false);
    release_tx.send(()).unwrap();
    running.join().unwrap();
    s.refresh(&plugins, false);
    assert!(s.checking(), "the build of the newest revision is still to run");
    assert!(named(&s).iter().all(|n| n != "First"), "the cancelled run is not adopted");
    settle(&mut s, &plugins, &queue);
    assert_eq!(named(&s), vec!["Second".to_string()]);
    assert_eq!(calls.lock().unwrap().iter().filter(|(_, n)| n == "First").count(), 1);
}

#[test]
fn a_run_of_the_checks_stops_at_its_next_check_once_cancelled() {
    let (plugins, _) = counting_plugins();
    let prj = demo_project();
    let mut cache = QueryDb::default();
    let an = cache.analyse(&prj);
    let checks: Vec<Check> = plugins.checks().cloned().collect();
    assert!(checks.len() > 3);
    let asked = std::sync::atomic::AtomicUsize::new(0);
    let cancelled = || asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= 2;
    assert!(openecraft_api::run_checks_until(cache.checks_mut(), &checks, &prj, &an, &cancelled).is_none());
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) < checks.len(), "no check started after the cancel");
    assert!(openecraft_api::run_checks_until(&mut CheckQueries::default(), &checks, &prj, &an, &|| false).is_some());
}

/// What an analysis holds of the project, as text, to compare two builds.
fn digest(an: &Analysis) -> String {
    format!("{:?}\n{:?}\n{:?}\n{:?}\n{:?}", an.netlist.nets, an.open.nets, an.connections, an.wiring, an.routing)
}

fn same_analysis_on_a_worker_inline_and_synchronously(e: &openecraft_core::sample::Example) {
    let plugins = Plugins::new(Vec::<String>::new());
    let open = |runner: Option<Runner>| {
        let mut s = Session::new((e.build)(), None);
        s.refresh(&plugins, false);
        opened(&mut s, &plugins);
        s.threaded = false;
        s.set_runner(runner);
        s
    };
    // A move of the first symbol and a rename, committed as one edit.
    let edit = |s: &mut Session| {
        s.edit(openecraft_core::engine::Origin::default(), "edit", |p| {
            p.info.name = "Edited".into();
            if let Some(sym) = p.pages.iter_mut().find_map(|pg| pg.symbols.first_mut()) {
                sym.pos.x += 5.0;
            }
        });
    };
    let mut sync = open(None);
    edit(&mut sync);
    sync.refresh(&plugins, false);
    let found = |s: &Session| s.analysis.issues.iter().map(|i| (i.check.clone(), i.message(), i.severity, i.target)).collect::<Vec<_>>();
    let (runner, queue) = queued();
    let mut beside = open(Some(runner));
    edit(&mut beside);
    beside.refresh(&plugins, false);
    assert!(beside.checking(), "{}: waits for its thread", e.key);
    settle(&mut beside, &plugins, &queue);
    assert!(beside.analysis_current(), "{}", e.key);
    assert_eq!(digest(&beside.analysis), digest(&sync.analysis), "{}: on a worker", e.key);
    assert_eq!(found(&beside), found(&sync), "{}: the issues on a worker", e.key);
    let mut inline = open(Some(Runner::inline()));
    edit(&mut inline);
    inline.refresh(&plugins, false);
    assert!(!inline.checking() && inline.analysis_current(), "{}: without threads", e.key);
    assert_eq!(digest(&inline.analysis), digest(&sync.analysis), "{}: without threads", e.key);
    assert_eq!(found(&inline), found(&sync), "{}: the issues without threads", e.key);
}

#[test]
fn the_analysis_of_the_worker_the_inline_runner_and_the_synchronous_path_are_the_same_on_the_first_example() {
    same_analysis_on_a_worker_inline_and_synchronously(&openecraft_core::sample::EXAMPLES[0]);
}

#[test]
#[ignore = "slow: routes every example in a debug build, times out on a busy machine; run by hand with --ignored"]
fn the_analysis_of_the_worker_the_inline_runner_and_the_synchronous_path_are_the_same_on_every_example() {
    for e in openecraft_core::sample::EXAMPLES.iter() {
        same_analysis_on_a_worker_inline_and_synchronously(e);
    }
}

/// A Draw that only counts what it is given.
#[derive(Default)]
struct Count(usize);

impl openecraft_core::render::Draw for Count {
    fn line(&mut self, _: openecraft_core::geom::P, _: openecraft_core::geom::P, _: f32, _: openecraft_core::render::Ink, _: bool) {
        self.0 += 1;
    }
    fn poly(&mut self, _: &[openecraft_core::geom::P], _: bool, _: f32, _: openecraft_core::render::Ink, _: bool) {
        self.0 += 1;
    }
    fn circle(&mut self, _: openecraft_core::geom::P, _: f32, _: f32, _: openecraft_core::render::Ink, _: bool) {
        self.0 += 1;
    }
    fn text(&mut self, _: openecraft_core::geom::P, _: &str, _: f32, _: openecraft_core::symbols::Anchor, _: openecraft_core::render::VAnchor, _: openecraft_core::render::Ink) {
        self.0 += 1;
    }
}

/// Draws every page and asks for every report with the analysis the session shows.
fn read_everything(s: &Session, plugins: &Plugins) {
    let opts = openecraft_core::render::Opts::default();
    for page in 0..s.prj.pages.len() {
        openecraft_core::render::draw_page(&mut Count::default(), &s.prj, &s.index, &s.analysis, page, &opts);
    }
    for r in plugins.reports() {
        let _ = s.analysis.report(&s.prj, openecraft_core::model::ReportId::new(&r.name));
    }
    for i in &s.analysis.issues {
        let _ = i.target.and_then(|(p, id)| s.prj.pages.get(p).and_then(|pg| pg.symbols.iter().find(|y| y.id == id)));
    }
}

#[test]
fn readers_never_see_an_analysis_that_names_places_the_project_no_longer_has() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    let page = s.prj.pages.iter().position(|p| p.symbols.len() > 1).expect("a page with symbols");
    // A move keeps the places: the analysis before is read as it is.
    s.edit(openecraft_core::engine::Origin::default(), "move", |p| p.pages[page].symbols[0].pos.x += 3.0);
    s.refresh(&plugins, false);
    assert!(!s.analysis_current() && s.analysis.id != 0, "the analysis before stays");
    read_everything(&s, &plugins);
    // A deleted device, page or wire changes them: the views get an empty analysis until the build lands.
    type Deletion = (&'static str, Box<dyn Fn(&mut Project)>);
    let deletions: Vec<Deletion> = vec![
        ("a device", Box::new(move |p| drop(p.pages[page].symbols.remove(0)))),
        ("a page", Box::new(move |p| drop(p.pages.remove(page)))),
        ("a wire", Box::new(|p| {
            if let Some(pg) = p.pages.iter_mut().find(|pg| !pg.wires.is_empty()) {
                pg.wires.remove(0);
            }
        })),
    ];
    for (what, delete) in deletions {
        settle(&mut s, &plugins, &queue);
        let before = s.analysis.id;
        s.edit(openecraft_core::engine::Origin::default(), "delete", |p| delete(p));
        s.refresh(&plugins, false);
        assert!(s.checking() && !s.analysis_current(), "{what}: the build is not done");
        assert_eq!(s.analysis.id, 0, "{what}: the analysis of before names places that are gone");
        assert_ne!(before, 0);
        read_everything(&s, &plugins);
        settle(&mut s, &plugins, &queue);
        assert!(s.analysis_current() && s.analysis.id != 0, "{what}: the new analysis is shown");
        assert_eq!(digest(&s.analysis), digest(&QueryDb::default().analyse(&s.prj)), "{what}");
        read_everything(&s, &plugins);
    }
}

#[test]
fn analysis_now_builds_what_a_command_that_writes_needs() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    let page = s.prj.pages.iter().position(|p| p.symbols.len() > 1).unwrap();
    s.edit(openecraft_core::engine::Origin::default(), "delete", |p| drop(p.pages[page].symbols.remove(0)));
    s.refresh(&plugins, false);
    assert_eq!(s.analysis.id, 0);
    s.analysis_now(&plugins);
    assert!(s.analysis_current() && s.analysis.id != 0, "built at once, here");
    assert_eq!(digest(&s.analysis), digest(&QueryDb::default().analyse(&s.prj)));
    settle(&mut s, &plugins, &queue);
    assert!(!s.checking());
}

#[test]
fn the_plugins_changing_while_a_build_runs_builds_again() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    rename(&mut s, "Edited");
    s.refresh(&plugins, false);
    s.invalidate();
    drain(&queue);
    s.refresh(&plugins, false);
    assert!(!s.analysis_current() || s.checking(), "the result of before the change is not trusted");
    settle(&mut s, &plugins, &queue);
    assert!(s.analysis_current());
}

#[test]
fn a_new_project_drops_the_checks_of_the_old_one() {
    let (plugins, calls) = counting_plugins();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    rename(&mut s, "Old");
    s.refresh(&plugins, false);
    assert!(s.checking());
    calls.lock().unwrap().clear();
    s.replace(demo_project(), None, None);
    assert!(!s.checking());
    drain(&queue);
    s.refresh(&plugins, false);
    assert!(calls.lock().unwrap().iter().all(|(_, name)| name != "Old"), "the checks of the old project never ran");
}

/// A report that tells on which thread it ran and gives the name of the project.
struct Tally(Calls);

impl openecraft_api::Plugin for Tally {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "tally".into(), name: openecraft_api::Text::Borrowed("Tally"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        let calls = self.0.clone();
        reg.report("tally_report", "Tally", move |prj, _| {
            calls.lock().unwrap().push((std::thread::current().id(), prj.info.name.clone()));
            let mut table = openecraft_core::table::Table::new(["Name"]);
            table.push(vec![prj.info.name.clone()], None);
            Ok(table)
        });
        Ok(())
    }
}

#[test]
fn a_report_is_made_beside_the_window_and_follows_the_edits() {
    let calls = Calls::default();
    let mut plugins = Plugins::new(Vec::<String>::new());
    plugins.add(&Tally(calls.clone()), openecraft_api::Origin::BuiltIn).unwrap();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    let (id, here) = (openecraft_core::model::ReportId::new("tally_report"), std::thread::current().id());
    assert!(s.report(id).is_none(), "the table is not made in the frame that asks for it");
    assert!(calls.lock().unwrap().is_empty() && queue.lock().unwrap().len() == 1);
    assert!(s.report(id).is_none() && queue.lock().unwrap().len() == 1, "asking again starts no second job");
    drain(&queue);
    s.refresh(&plugins, false);
    let table = s.report(id).expect("the table is ready");
    assert!(table.to_csv_bom().contains(&s.prj.info.name));
    assert!(queue.lock().unwrap().is_empty(), "nothing more to make");
    // An edit: the table before is shown until the analysis of the edit is there, which brings the new one.
    let name = s.prj.info.name.clone();
    rename(&mut s, "Edited");
    s.refresh(&plugins, false);
    assert!(s.report(id).expect("the earlier table").to_csv_bom().contains(&name));
    assert_eq!(queue.lock().unwrap().len(), 1, "only the build of the analysis is waiting");
    settle(&mut s, &plugins, &queue);
    assert!(s.report(id).expect("the new table").to_csv_bom().contains("Edited"));
    assert!(queue.lock().unwrap().is_empty());
    assert!(calls.lock().unwrap().iter().all(|(t, _)| *t != here), "no report ran on the thread of the window");
}

/// A report that declares that it reads the pages; counts how often its table is made.
struct PagesTally(Arc<std::sync::atomic::AtomicUsize>);

impl openecraft_api::Plugin for PagesTally {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "pages_tally".into(), name: openecraft_api::Text::Borrowed("Pages tally"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        use openecraft_core::report_queries::Area;
        let made = self.0.clone();
        reg.report("pages_tally", "Pages", |_, _| Ok(openecraft_core::table::Table::default()));
        reg.reads(&[Area::Pages], None, move |rd| {
            made.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut table = openecraft_core::table::Table::new(["Pages"]);
            table.push(vec![rd.view(&[Area::Pages]).pages.len().to_string()], None);
            Ok(table)
        });
        Ok(())
    }
}

#[test]
fn a_report_that_declares_its_reads_is_kept_by_the_builds_beside_the_window() {
    let made = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = || made.load(std::sync::atomic::Ordering::Relaxed);
    let mut plugins = Plugins::new(Vec::<String>::new());
    plugins.add(&PagesTally(made.clone()), openecraft_api::Origin::BuiltIn).unwrap();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    let id = openecraft_core::model::ReportId::new("pages_tally");
    assert!(s.report(id).is_none());
    settle(&mut s, &plugins, &queue);
    let first = s.report(id).expect("the table is ready");
    assert_eq!(count(), 1);
    // The project info is not read: the build of the edit keeps the table.
    rename(&mut s, "Edited");
    settle(&mut s, &plugins, &queue);
    assert!(Arc::ptr_eq(&first, &s.report(id).expect("the table")));
    assert_eq!(count(), 1, "the build beside the window kept the table");
    // A page is read: made again.
    s.edit(openecraft_core::engine::Origin::default(), "describe_page", |p| p.pages[0].description.push('x'));
    settle(&mut s, &plugins, &queue);
    s.report(id).expect("the new table");
    assert_eq!(count(), 2);
}

/// A check that declares that it reads the pages; counts how often it runs.
struct PagesCheck(Arc<std::sync::atomic::AtomicUsize>);

impl openecraft_api::Plugin for PagesCheck {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "pages_check".into(), name: openecraft_api::Text::Borrowed("Pages check"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        use openecraft_core::report_queries::Area;
        let ran = self.0.clone();
        reg.check("pages_check", "Pages", |_, _| Ok(Vec::new())).check_reads(&[Area::Pages], move |rd| {
            ran.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(vec![Issue::plain(openecraft_core::issue::Severity::Info, rd.view(&[Area::Pages]).pages[0].description.clone(), None)])
        });
        Ok(())
    }
}

fn pages_check(s: &Session) -> Vec<String> {
    s.analysis.issues.iter().filter(|i| i.check == "pages_check").map(|i| i.message()).collect()
}

#[test]
fn a_check_that_declares_its_reads_is_kept_by_the_builds_beside_the_window() {
    let ran = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = || ran.load(std::sync::atomic::Ordering::Relaxed);
    let mut plugins = Plugins::new(Vec::<String>::new());
    plugins.add(&PagesCheck(ran.clone()), openecraft_api::Origin::BuiltIn).unwrap();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    rename(&mut s, "First");
    settle(&mut s, &plugins, &queue);
    let ran_once = count();
    assert!(ran_once >= 1);
    // The project info is not read: neither the build nor the checks of the edit run it again.
    rename(&mut s, "Edited");
    settle(&mut s, &plugins, &queue);
    rename(&mut s, "Edited again");
    settle(&mut s, &plugins, &queue);
    assert_eq!(count(), ran_once, "the checks beside the window kept its issues");
    // A page is read: it runs again, and its issue is the new one.
    s.edit(openecraft_core::engine::Origin::default(), "describe_page", |p| p.pages[0].description = "described".into());
    settle(&mut s, &plugins, &queue);
    assert_eq!(count(), ran_once + 1);
    assert_eq!(pages_check(&s), vec!["described".to_string()]);
}

#[test]
fn without_a_runner_a_report_is_made_at_once() {
    let calls = Calls::default();
    let mut plugins = Plugins::new(Vec::<String>::new());
    plugins.add(&Tally(calls.clone()), openecraft_api::Origin::BuiltIn).unwrap();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let table = s.report(openecraft_core::model::ReportId::new("tally_report")).expect("made at once");
    assert!(table.to_csv_bom().contains(&s.prj.info.name));
}

#[test]
fn a_report_the_registry_does_not_have_is_not_started_again_every_frame() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    let id = openecraft_core::model::ReportId::new("removed_plugin_report");
    assert!(s.report(id).is_none() && s.report_pending(id) && queue.lock().unwrap().len() == 1);
    drain(&queue);
    s.refresh(&plugins, false);
    for _ in 0..3 {
        assert!(s.report(id).is_none());
        assert!(!s.report_pending(id), "no spinner for a report that is not there");
        assert!(queue.lock().unwrap().is_empty(), "no job is started again");
    }
}

#[test]
fn a_build_started_for_stale_plugins_is_not_the_analysis_a_command_may_use() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    s.invalidate();
    s.refresh(&plugins, false);
    assert!(!queue.lock().unwrap().is_empty(), "the build runs beside the window");
    assert!(!s.analysis_current(), "the analysis of the old plugins is not current while the build runs");
    let id = s.analysis.id;
    s.analysis_now(&plugins);
    assert!(s.analysis_current() && s.analysis.id != id, "built here at once");
    settle(&mut s, &plugins, &queue);
    assert!(s.analysis_current());
}

#[test]
fn the_routes_before_a_change_of_shape_stay_the_interim_routing_of_the_build() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = true;
    let routes = s.analysis.routing.clone();
    assert!(!routes.items.is_empty());
    let page = s.prj.pages.iter().position(|p| p.symbols.len() > 1).unwrap();
    s.edit(openecraft_core::engine::Origin::default(), "delete", |p| drop(p.pages[page].symbols.remove(0)));
    s.refresh(&plugins, false);
    assert_eq!(s.analysis.id, 0, "the analysis shown is the empty one");
    assert_eq!(s.earlier_routing(true), routes, "the build and the next one start from the routes of before");
    drop(queue);
}

#[test]
fn pages_a_report_block_follows_with_belong_to_the_undo_step_of_the_change() {
    use openecraft_core::model::ReportKind;
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let at = s.prj.pages.len();
    openecraft_core::ops::add_page(&mut s.prj.test_edit(), PageKind::Report(ReportKind::DeviceList.into()), at);
    openecraft_core::report_blocks::continue_page(&mut s.prj.test_edit(), &s.analysis, at, true).unwrap();
    s.commit(true);
    s.refresh(&plugins, false);
    let mine = |s: &Session| s.prj.pages.iter().filter(|p| p.report.as_ref().is_some_and(|r| !r.block.is_empty())).count();
    let pages = mine(&s);
    assert!(pages > 1, "a page per group");
    // A page of the block removed by hand: the block puts it back in the same undo step.
    let last = s.prj.pages.iter().rposition(|p| p.report.as_ref().is_some_and(|r| !r.block.is_empty())).unwrap();
    s.prj.test_edit().pages.remove(last);
    s.commit(true);
    let steps = s.history.undo_steps();
    s.refresh(&plugins, false);
    assert_eq!((mine(&s), s.history.undo_steps()), (pages, steps), "the page is back without an undo step of its own");
    assert!(!s.commit(true), "nothing left to commit");
    // Undo goes back past the change; nothing comes back and redo stays.
    s.undo();
    s.refresh(&plugins, false);
    s.commit(true);
    assert_eq!((mine(&s), s.history.undo_steps()), (pages, steps - 1));
    assert!(s.history.can_redo());
    s.undo();
    s.refresh(&plugins, false);
    s.commit(true);
    assert_eq!(mine(&s), 0, "back before the block");
}

#[test]
fn a_swap_of_device_tags_through_apply_ops_binds_every_symbol_and_is_undone() {
    use openecraft_core::engine::{Op, PropRef, TypedOp, Value};
    let mut prj = demo_project();
    prj.sync_device_ids();
    let mut swapped = prj.clone();
    openecraft_core::ops::rename_device(&mut swapped, "-K1", "-TMP");
    openecraft_core::ops::rename_device(&mut swapped, "-F1", "-K1");
    openecraft_core::ops::rename_device(&mut swapped, "-TMP", "-F1");
    let tags = |p: &Project| p.pages.iter().flat_map(|pg| &pg.symbols).map(|s| (s.id, s.tag.clone(), s.device.0)).collect::<Vec<_>>();
    let (k1, f1) = (prj.names["-K1"], prj.names["-F1"]);
    let mut ops: Vec<Op> = prj.pages.iter().flat_map(|pg| &pg.symbols).filter_map(|s| {
        let to = match s.tag.as_str() {
            "-K1" => "-F1",
            "-F1" => "-K1",
            _ => return None,
        };
        TypedOp::set(&prj, s.id, PropRef::SymbolTag, Value::Text(to.into())).map(Op::Typed)
    }).collect();
    ops.extend([(k1, "-K1", "-TMP"), (f1, "-F1", "-K1"), (k1, "-TMP", "-F1")].map(|(id, b, a)| Op::Typed(TypedOp::RenameDevice { id, before: b.into(), after: a.into() })));
    let before = tags(&prj);
    let mut s = Session::new(prj, None);
    // Open ops: the working copy is bound before the commit (which would bind it again).
    s.apply_ops(ops).unwrap();
    assert_eq!(tags(&s.prj.project), tags(&swapped));
    s.commit_as(true, "swap");
    assert_eq!(tags(&s.prj.project), tags(&swapped));
    assert_eq!(tags(s.history.committed()), tags(&swapped));
    s.undo();
    assert_eq!(tags(&s.prj.project), before);
}

/// The new device tag `tag` of the edit still open: its device gets an id at the commit.
fn open_tag(s: &mut Session, tag: &str) {
    use openecraft_core::engine::{PropRef, Value};
    let id = s.prj.pages.iter().flat_map(|pg| &pg.symbols).find(|x| !x.tag.is_empty()).unwrap().id;
    let op = TypedOp::set(&s.prj, id, PropRef::SymbolTag, Value::Text(tag.into())).unwrap();
    s.apply_ops(vec![Op::Typed(op)]).unwrap();
}

#[test]
fn a_typed_edit_commits_the_open_edit_first_and_builds_its_ops_after_it() {
    use openecraft_core::engine::{FieldValue, Origin};
    let mut s = Session::new(demo_project(), None);
    let start = s.prj.next_id;
    open_tag(&mut s, "-QNEW99");
    let rev = s.history.rev;
    let mut seen = 0;
    s.edit_typed(Origin::Editor, "x", |prj| {
        seen = prj.next_id;
        Ok(vec![TypedOp::set_field(FieldValue::next_id(prj.next_id), FieldValue::next_id(prj.next_id + 5))])
    })
    .unwrap();
    assert!(seen > start, "the commit's fixups gave the new device an id before the ops were built");
    assert_eq!(s.prj.next_id, seen + 5);
    assert_eq!(s.history.rev, rev + 2, "the open edit and the typed edit are a step each");
    s.undo();
    assert_eq!(s.prj.next_id, seen);
    assert!(s.prj.all_tags().iter().any(|t| t == "-QNEW99"));
    // A refusal after an open edit: the edit is committed, the typed step changes nothing.
    s.redo();
    open_tag(&mut s, "-QNEW98");
    let rev = s.history.rev;
    assert_eq!(s.edit_typed(Origin::Editor, "x", |_| Err("no".into())), Err("no".to_string()));
    assert!(!s.has_open_ops());
    assert_eq!(s.history.rev, rev + 1, "the open edit became a step of its own");
    assert!(s.prj.all_tags().iter().any(|t| t == "-QNEW98"));
    // A refusal and no ops: no step.
    let (before, rev) = (Project::clone(&s.prj), s.history.rev);
    assert_eq!(s.edit_typed(Origin::Editor, "x", |_| Err("no".into())), Err("no".to_string()));
    assert_eq!(s.edit_typed(Origin::Editor, "x", |_| Ok(Vec::new())), Ok(()));
    assert_eq!((Project::clone(&s.prj), s.history.rev), (before, rev));
}

#[test]
fn a_command_commits_the_open_edit_first_as_a_step_of_its_own() {
    use openecraft_core::engine::Origin;
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    open_tag(&mut s, "-QNEW99");
    let rev = s.history.rev;
    let command = plugins.command("add_segment").expect("built in").clone();
    let args = serde_json::json!({ "name": "Plant" });
    s.run_command(&plugins, &command, Origin::Editor, args.as_object().unwrap()).unwrap();
    assert_eq!(s.history.rev, rev + 2, "the open edit and the command are a step each");
    assert!(!s.has_open_ops());
    s.undo();
    assert!(s.prj.preplanning.segments.is_empty());
    assert!(s.prj.all_tags().iter().any(|t| t == "-QNEW99"));
}

#[test]
fn a_command_commits_a_write_not_committed_yet_first_as_a_step_of_its_own() {
    use openecraft_core::engine::Origin;
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.prj.test_edit().info.name = "Written".into();
    let rev = s.history.rev;
    let command = plugins.command("add_segment").expect("built in").clone();
    let args = serde_json::json!({ "name": "Plant" });
    s.run_command(&plugins, &command, Origin::Editor, args.as_object().unwrap()).unwrap();
    assert_eq!(s.history.rev, rev + 2, "the write and the command are a step each");
    s.undo();
    assert!(s.prj.preplanning.segments.is_empty());
    assert_eq!(s.prj.info.name, "Written");
}

#[test]
fn a_renamed_library_item_keeps_its_id_in_the_project_folder() {
    use openecraft_core::engine::Origin;
    let (dir, manifest) = project_folder("library-ids");
    let mut s = open_folder(&manifest);
    assert!(s.prj.library_ids.is_empty(), "an item read without an id keeps none until an edit adds, removes or renames one");
    s.edit(Origin::Editor, "edit_part", |p| p.parts[0].description.push_str(" (edited)"));
    assert!(s.prj.library_ids.is_empty(), "an edit of an item's content gives no ids");
    s.edit(Origin::Editor, "add_layer", |p| p.layers.push(serde_json::from_str(r#"{"name": "Hidden"}"#).unwrap()));
    assert!(openecraft_core::uuid::is_v7(&s.prj.library_ids["layer"]["Hidden"]));
    assert!(!s.prj.library_ids.contains_key("part"), "the items read keep the ids their files name");
    let old = s.prj.parts[0].number.clone();
    let number = format!("{old}-NEW");
    let renamed = number.clone();
    s.edit(Origin::Editor, "rename_part", move |p| p.parts[0].number = renamed);
    let id = openecraft_core::model::Project::derived_library_id("part", &old);
    assert_eq!(s.prj.library_ids["part"][&number], id);
    let stored = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    assert_eq!(stored.library_ids["part"][&number], id);
    assert!(stored.library_ids["layer"].contains_key("Hidden"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_frame_value_changed_and_back_in_one_gesture_is_no_step_with_a_measure_that_is_not_a_number() {
    use openecraft_core::engine::{FieldValue, Op, TypedOp};
    let mut prj = demo_project();
    prj.forms.frames.push(openecraft_core::frame::PlotFrame { name: "Odd".into(), margin: f32::NAN, columns: 10, ..Default::default() });
    let mut s = Session::new(prj, None);
    s.mark_saved();
    let rev = s.history.rev;
    for columns in [11, 10] {
        let mut next = s.prj.forms.clone();
        next.frames[0].columns = columns;
        let op = TypedOp::set_field(FieldValue::forms(s.prj.forms.clone()), FieldValue::forms(next));
        s.apply_ops(vec![Op::Typed(op)]).unwrap();
    }
    assert!(!s.has_open_ops());
    s.commit(true);
    assert_eq!(s.history.rev, rev);
    assert!(!s.dirty());
}

/// A session of the browser: no threads, the checks in the worker of the page.
fn checked_elsewhere() -> (Session, Plugins) {
    checked_elsewhere_with(demo_project())
}

/// [`checked_elsewhere`] on the project `prj`.
fn checked_elsewhere_with(prj: Project) -> (Session, Plugins) {
    let plugins = crate::worker::plugins(None);
    let mut s = Session::new(prj, None);
    s.threaded = false;
    s.refresh(&plugins, false);
    s.opening_shown();
    s.refresh(&plugins, false);
    assert!(s.opening().is_none() && s.analysis_current());
    s.check_elsewhere(true);
    (s, plugins)
}

/// Places the first symbol of the project a second time: a device placed twice.
fn place_twice(s: &mut Session) {
    s.edit(openecraft_core::engine::Origin::default(), "place_twice", crate::testing::place_twice);
}

/// The issues of the project as the session finds them without a worker.
fn found_here(s: &Session, plugins: &Plugins) -> Vec<Issue> {
    crate::testing::found_here(&s.prj, plugins, openecraft_i18n::lang()).0
}

#[test]
fn without_threads_the_checks_of_an_edit_run_in_the_worker() {
    let (mut s, plugins) = checked_elsewhere();
    // A device placed twice changes the places of the project: issues that point at one go.
    let before: Vec<Issue> = s.analysis.issues.iter().filter(|i| i.target.is_none()).cloned().collect();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    assert!(s.analysis_current(), "the structure is built here");
    assert_eq!(s.analysis.issues, before, "the issues before stay while the worker checks");
    assert!(s.checking() && s.checks_in_worker());
    let (job, input) = s.check_request(&plugins).expect("the checks go to the worker");
    assert_eq!(s.checks_asked(), Some(job));
    assert!(s.check_request(&plugins).is_none(), "sent once");
    let answer = crate::worker::run(crate::worker::CHECK, &input);
    s.checks_found(job, answer, &plugins);
    assert!(!s.checking());
    let expected = found_here(&s, &plugins);
    assert_ne!(expected, before, "the edit changes what the checks find");
    assert_eq!(s.analysis.issues, expected);
}

#[test]
fn an_answer_for_an_earlier_state_is_not_shown() {
    let (mut s, plugins) = checked_elsewhere();
    // A device placed twice changes the places of the project: issues that point at one go.
    let before: Vec<Issue> = s.analysis.issues.iter().filter(|i| i.target.is_none()).cloned().collect();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (first, input) = s.check_request(&plugins).unwrap();
    rename(&mut s, "Later");
    s.refresh(&plugins, false);
    let (second, newer) = s.check_request(&plugins).expect("the newer state is checked");
    assert_ne!(first, second);
    s.checks_found(first, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert_eq!(s.analysis.issues, before, "the answer to the job before is ignored");
    assert_eq!(s.checks_asked(), Some(second));
    s.checks_found(second, crate::worker::run(crate::worker::CHECK, &newer), &plugins);
    assert_eq!(s.analysis.issues, found_here(&s, &plugins));
}

#[test]
fn cancelled_checks_are_not_sent_again_until_the_next_change() {
    let (mut s, plugins) = checked_elsewhere();
    // A device placed twice changes the places of the project: issues that point at one go.
    let before: Vec<Issue> = s.analysis.issues.iter().filter(|i| i.target.is_none()).cloned().collect();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (job, input) = s.check_request(&plugins).unwrap();
    s.cancel_checks();
    assert!(!s.checking() && !s.checks_in_worker());
    for _ in 0..3 {
        s.refresh(&plugins, false);
        assert!(s.check_request(&plugins).is_none(), "a frame after Cancel does not start the checks again");
    }
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert_eq!(s.analysis.issues, before, "a late answer is not taken");
    rename(&mut s, "Next");
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some(), "the next change is checked");
}

#[test]
fn a_job_the_worker_lost_is_sent_again() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (job, _) = s.check_request(&plugins).unwrap();
    s.checks_lost();
    let (again, input) = s.check_request(&plugins).expect("sent again");
    assert_ne!(job, again);
    s.checks_found(again, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert_eq!(s.analysis.issues, found_here(&s, &plugins));
}

#[test]
fn a_job_the_worker_refused_runs_here_and_so_do_the_checks_of_the_project_after_it() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (job, _) = s.check_request(&plugins).unwrap();
    let refusal = format!("{}check", openecraft_jobs::remote::UNKNOWN_KIND);
    s.checks_found(job, Err(refusal.clone()), &plugins);
    assert_eq!(s.analysis.issues, found_here(&s, &plugins), "checked here");
    s.check_elsewhere(true);
    rename(&mut s, "After");
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_none() && !s.checking(), "the checks of the next change run here");
    assert_eq!(s.analysis.issues, found_here(&s, &plugins));
    // Another project is checked in the worker again.
    s.replace(crate::testing::with_errors(), None, None);
    s.refresh(&plugins, false);
    s.opening_shown();
    s.refresh(&plugins, false);
    assert!(s.opening().is_none() && s.checks_in_worker());
    let (job, input) = s.check_request(&plugins).expect("the worker checks the project opened");
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert_eq!(s.analysis.issues, found_here(&s, &plugins));
}

#[test]
fn a_job_that_failed_in_the_worker_is_checked_here_once_and_the_worker_stays() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (job, _) = s.check_request(&plugins).unwrap();
    s.checks_found(job, Err("RuntimeError: unreachable".into()), &plugins);
    assert_eq!(s.analysis.issues, found_here(&s, &plugins), "checked here");
    assert!(!s.checking());
    rename(&mut s, "After");
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some(), "the next change goes to the worker");
}

#[test]
fn a_project_with_a_number_json_does_not_have_is_checked_here_and_the_next_change_in_the_worker() {
    // A value that is no number cannot be an op (it is not equal to itself): the project holds it when it is opened.
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    prj.pages[page].symbols[0].pos.x = f32::NAN;
    let (mut s, plugins) = checked_elsewhere_with(prj);
    // A build of the project, here a change of the plugins.
    s.plugins_changed();
    s.refresh(&plugins, false);
    let (job, input) = s.check_request(&plugins).unwrap();
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert!(!s.checking() && s.issues_current(), "checked here");
    assert!(s.checks_elsewhere && !s.checks_refused, "the worker stays on");
    // The next build (a change of the plugins here) goes to the worker again.
    s.plugins_changed();
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some(), "not latched as a refusal");
}

#[test]
fn a_worker_without_the_texts_of_the_language_leaves_that_state_to_the_editor() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (job, _) = s.check_request(&plugins).unwrap();
    s.checks_found(job, Err(format!("{}en", crate::worker::NO_TEXTS)), &plugins);
    assert!(!s.checking() && s.issues_current(), "checked here");
    assert_eq!(s.analysis.issues, found_here(&s, &plugins));
    assert!(s.checks_elsewhere && !s.checks_refused, "the worker stays on");
    rename(&mut s, "After");
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some(), "the next change goes to the worker again");
}

#[test]
fn a_cancel_lasts_until_the_next_change_also_a_language_switched_back() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some());
    s.cancel_checks();
    assert!(s.issues_outdated());
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        s.refresh(&plugins, false);
        let (job, input) = s.check_request(&plugins).expect("the language changed: checked again");
        s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
        assert!(s.issues_current());
    });
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some(), "the state cancelled before is checked when seen again");
}

#[test]
fn a_worker_with_other_checks_than_the_editor_is_refused() {
    let (mut s, mut plugins) = checked_elsewhere();
    plugins.add(&crate::testing::Extra, openecraft_api::Origin::BuiltIn).unwrap();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (job, input) = s.check_request(&plugins).unwrap();
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert_eq!(s.analysis.issues, found_here(&s, &plugins), "checked here");
    rename(&mut s, "After");
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_none() && !s.checking(), "the editor checks the project itself from then on");
}

#[test]
fn a_write_not_committed_yet_waits_and_never_reaches_the_worker() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    s.prj.test_edit().info.name = "Uncommitted".into();
    assert!(s.check_request(&plugins).is_none(), "a drag or a field being typed in is not checked");
    assert!(s.checks_in_worker(), "the check still waits");
    s.commit(true);
    s.refresh(&plugins, false);
    let (_, input) = s.check_request(&plugins).unwrap();
    assert!(input.contains("Uncommitted"), "the committed state is sent");
}

#[test]
fn a_refusal_while_a_newer_state_waits_checks_that_state_here() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (job, _) = s.check_request(&plugins).unwrap();
    rename(&mut s, "Newer");
    s.refresh(&plugins, false);
    assert!(s.checks_in_worker());
    s.checks_found(job, Err(format!("{}check", openecraft_jobs::remote::UNKNOWN_KIND)), &plugins);
    assert!(s.check_request(&plugins).is_none() && !s.checking(), "nothing is left waiting for the worker");
    assert_eq!(s.analysis.issues, found_here(&s, &plugins), "the newer state is checked here");
}

#[test]
fn issues_that_point_at_a_place_go_when_the_pages_change_while_the_worker_checks() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    let (job, input) = s.check_request(&plugins).unwrap();
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert!(s.analysis.issues.iter().any(|i| i.target.is_some()));
    rename(&mut s, "Out");
    s.refresh(&plugins, false);
    let (job, input) = s.check_request(&plugins).unwrap();
    assert!(s.analysis.issues.iter().any(|i| i.target.is_some()), "the places are the same after a rename");
    s.edit(openecraft_core::engine::Origin::default(), "delete_page", |p| {
        p.pages.remove(0);
    });
    s.refresh(&plugins, false);
    assert!(s.analysis.issues.iter().all(|i| i.target.is_none()), "no issue points at a page that moved");
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert!(s.analysis.issues.iter().all(|i| i.target.is_none()), "the answer for the state before is not shown");
    s.cancel_checks();
    assert!(s.analysis.issues.iter().all(|i| i.target.is_none()));
}

#[test]
fn accepted_issues_are_not_offered_as_gone_while_the_worker_checks_or_after_cancel() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    assert!(!s.issues_current(), "the issues are of the state before");
    let (job, input) = s.check_request(&plugins).unwrap();
    assert!(!s.issues_current() && s.checking() && !s.issues_outdated(), "while the worker checks, the issues are not current");
    assert!(s.stale_accepted().is_none(), "nor is known which accepted message is still reported");
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert!(s.issues_current() && s.stale_accepted().is_some());
    let placed = s.analysis.issues.iter().find(|i| i.target.is_some()).unwrap().finding_key();
    // Accepting a message that points at a place, and a text added: the places change.
    s.edit(openecraft_core::engine::Origin::default(), "accept", |p| {
        p.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: placed.clone(), message: String::new(), note: String::new(), user: String::new(), date: String::new(), keyed: false, content: String::new() });
        p.pages[0].texts.push(Default::default());
    });
    s.refresh(&plugins, false);
    s.cancel_checks();
    assert!(!openecraft_core::checks::stale_accepted(&s.prj, &s.analysis.issues).is_empty(), "the message is hidden, not gone");
    assert!(openecraft_core::checks::stale_accepted(&s.prj, &found_here(&s, &plugins)).is_empty());
    assert!(!s.issues_current() && s.stale_accepted().is_none(), "so it is neither offered for removal nor shown as still reported");
    assert!(s.issues_outdated(), "nothing checks: the front ends mark the results and offer Check again");
}

#[test]
fn a_plugin_switched_off_or_check_again_after_cancel_checks_in_the_worker() {
    let (mut s, mut plugins) = checked_elsewhere();
    plugins.add(&crate::testing::Extra, openecraft_api::Origin::BuiltIn).unwrap();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    s.cancel_checks();
    plugins.set_enabled("extra", false);
    s.plugins_changed();
    s.refresh(&plugins, false);
    assert!(s.checks_in_worker(), "the plugins changed: the project is checked again");
    s.cancel_checks();
    assert!(!s.issues_current());
    s.plugins_changed();
    s.refresh(&plugins, false);
    let (job, input) = s.check_request(&plugins).expect("Check again sends the checks");
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert!(s.issues_current());
}

#[test]
fn accepted_issues_are_not_offered_as_gone_while_the_analysis_is_built_beside_the_window() {
    let plugins = crate::worker::plugins(None);
    let mut s = Session::new(crate::testing::with_errors(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let placed = s.analysis.issues.iter().find(|i| i.target.is_some()).unwrap().finding_key();
    s.edit(openecraft_core::engine::Origin::default(), "accept", |p| {
        p.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: placed.clone(), message: String::new(), note: String::new(), user: String::new(), date: String::new(), keyed: false, content: String::new() });
    });
    s.refresh(&plugins, false);
    assert!(s.issues_current() && s.stale_accepted().is_some_and(|v| v.is_empty()));
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = true;
    // A text added changes the places: the analysis shown is the empty one until the build is adopted.
    s.edit(openecraft_core::engine::Origin::default(), "text", |p| p.pages[0].texts.push(Default::default()));
    s.refresh(&plugins, false);
    assert_eq!(s.analysis.id, 0);
    assert!(!s.issues_current() && s.stale_accepted().is_none(), "the accepted message is not offered for removal");
    drop(queue);
}

#[test]
fn report_blocks_that_still_fit_their_rows_cost_no_copy_of_the_project_after_an_edit() {
    use openecraft_core::engine::stats;
    use openecraft_core::model::ReportKind;
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let at = s.prj.pages.len();
    openecraft_core::ops::add_page(&mut s.prj.test_edit(), PageKind::Report(ReportKind::DeviceList.into()), at);
    openecraft_core::report_blocks::continue_page(&mut s.prj.test_edit(), &s.analysis, at, true).unwrap();
    s.commit(true);
    s.refresh(&plugins, false);
    s.commit(true);
    assert!(s.prj.report_blocks.iter().any(|b| b.auto));
    let pages = s.prj.pages.len();
    rename(&mut s, "Renamed");
    stats::reset();
    s.refresh(&plugins, false);
    assert!(s.analysis_current());
    assert_eq!(stats::counts().projects_cloned, 0, "the blocks fit: nothing to copy");
    assert_eq!(s.prj.pages.len(), pages);
}

#[test]
fn report_blocks_that_follow_without_a_change_do_not_hold_back_the_checks() {
    use openecraft_core::model::ReportKind;
    let (mut s, plugins) = checked_elsewhere();
    let at = s.prj.pages.len();
    openecraft_core::ops::add_page(&mut s.prj.test_edit(), PageKind::Report(ReportKind::DeviceList.into()), at);
    openecraft_core::report_blocks::continue_page(&mut s.prj.test_edit(), &s.analysis, at, true).unwrap();
    s.commit(true);
    s.refresh(&plugins, false);
    s.commit(true);
    s.refresh(&plugins, false);
    assert!(s.prj.report_blocks.iter().any(|b| b.auto));
    rename(&mut s, "Renamed");
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some(), "the block changed nothing: no write waits for a commit");
}

#[test]
fn a_routing_found_after_cancel_does_not_check_again() {
    let (mut s, plugins) = checked_elsewhere();
    s.search_routing_elsewhere(true);
    let ei = s.prj.layout.enclosures.iter().position(|e| e.items.iter().any(|i| i.tag == "-K1")).unwrap();
    s.prj.test_edit().layout.enclosures[ei].items.iter_mut().find(|i| i.tag == "-K1").unwrap().x += 25.0;
    s.commit(true);
    s.refresh(&plugins, false);
    assert!(s.analysis.routes_pending && s.routing_wanted());
    let found = search_routing(&serde_json::to_string(&*s.prj).unwrap(), openecraft_i18n::lang().code(), "").unwrap();
    s.routing_asked();
    s.cancel_checks();
    s.routing_found(Some(&found));
    s.refresh(&plugins, false);
    assert!(!s.checks_in_worker() && s.check_request(&plugins).is_none(), "cancelled until the next change");
    rename(&mut s, "After");
    s.refresh(&plugins, false);
    assert!(s.checks_in_worker(), "the next change is checked");
}

#[test]
fn an_opened_project_and_another_language_are_checked_in_the_worker() {
    let plugins = crate::worker::plugins(None);
    let mut s = Session::new(crate::testing::with_errors(), None);
    s.threaded = false;
    s.check_elsewhere(true);
    s.refresh(&plugins, false);
    s.opening_shown();
    s.refresh(&plugins, false);
    assert!(s.opening().is_none() && s.analysis.issues.is_empty(), "the build of the opened project runs no check");
    let (job, input) = s.check_request(&plugins).expect("the worker checks it");
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    let expected = found_here(&s, &plugins);
    assert!(!expected.is_empty());
    assert_eq!(s.analysis.issues, expected);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        s.refresh(&plugins, false);
        let (job, input) = s.check_request(&plugins).expect("another language is checked in the worker");
        s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
        assert_eq!(s.analysis.issues, found_here(&s, &plugins));
    });
}

#[test]
fn the_checks_wait_for_a_routing_searched_elsewhere() {
    let (mut s, plugins) = checked_elsewhere();
    s.search_routing_elsewhere(true);
    let ei = s.prj.layout.enclosures.iter().position(|e| e.items.iter().any(|i| i.tag == "-K1")).unwrap();
    s.prj.test_edit().layout.enclosures[ei].items.iter_mut().find(|i| i.tag == "-K1").unwrap().x += 25.0;
    s.commit(true);
    s.refresh(&plugins, false);
    assert!(s.analysis.routes_pending && s.routing_wanted());
    assert!(s.checks_in_worker() && s.check_request(&plugins).is_none(), "the checks wait while the routing is wanted");
    let found = search_routing(&serde_json::to_string(&*s.prj).unwrap(), openecraft_i18n::lang().code(), "").unwrap();
    s.routing_asked();
    assert!(s.check_request(&plugins).is_none(), "and while it is searched");
    s.routing_found(Some(&found));
    s.refresh(&plugins, false);
    assert!(!s.analysis.routes_pending);
    let (job, input) = s.check_request(&plugins).expect("the analysis with the routing is checked");
    assert!(input.contains("\"routing\":\""), "the worker takes the routing found");
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert_eq!(s.analysis.issues, found_here(&s, &plugins));
}

#[test]
fn checks_waiting_for_the_worker_run_here_when_it_stops() {
    let (mut s, plugins) = checked_elsewhere();
    place_twice(&mut s);
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some());
    s.check_elsewhere(false);
    assert!(!s.checks_in_worker());
    s.refresh(&plugins, false);
    assert_eq!(s.analysis.issues, found_here(&s, &plugins));
}

#[test]
fn the_undo_steps_follow_the_setting_at_a_new_step_and_never_at_undo() {
    use openecraft_core::settings::{self, UNDO_STEPS};
    let mut s = Session::new(openecraft_core::model::Project::default(), None);
    assert_eq!(s.history.limit(), openecraft_core::history::MAX_STEPS);
    s.edit(openecraft_core::engine::Origin::Editor, "set_setting", |prj| settings::set(prj, UNDO_STEPS, "3").unwrap());
    assert_eq!(s.history.limit(), 3);
    s.undo();
    assert_eq!(s.history.limit(), 3, "undo drops no step and leaves the limit");
    assert!(s.history.can_redo());
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |prj| prj.info.name = "Other".into());
    assert_eq!(s.history.limit(), openecraft_core::history::MAX_STEPS, "the next step reads the setting");
    let levels = settings::Levels { user: [(UNDO_STEPS.to_string(), "6".to_string())].into_iter().collect(), ..Default::default() };
    settings::with_levels(levels, || s.follow_undo_steps());
    assert_eq!(s.history.limit(), 6);
}

#[test]
fn a_command_that_changes_the_undo_steps_applies_them_at_its_step() {
    use openecraft_core::settings::{self, UNDO_STEPS};
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(openecraft_core::model::Project::default(), None);
    let command = plugins.command("set_setting").expect("a built-in command").clone();
    let args = serde_json::json!({ "key": UNDO_STEPS, "value": "4" });
    s.run_command(&plugins, &command, openecraft_core::engine::Origin::Mcp, args.as_object().unwrap()).unwrap();
    assert_eq!(s.history.limit(), 4);
    assert_eq!(settings::undo_steps(&s.prj), 4);
}

#[test]
fn a_part_file_another_program_changed_keeps_the_part_in_memory_in_the_parts_filter() {
    let (_dir, manifest) = project_folder("parts-index");
    let mut s = open_folder(&manifest);
    s.attach_store();
    let (number, old) = s.prj.parts.iter().find(|p| !p.description.is_empty()).map(|p| (p.number.clone(), p.description.clone())).unwrap();
    // Another program (a pull) changes the part file behind the session.
    let mut theirs = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    theirs.parts.iter_mut().find(|p| p.number == number).unwrap().description = "Kiwi".into();
    ProjectFolder::open(&manifest).unwrap().save(&theirs).unwrap();
    s.prj.test_edit().pages[0].name.push_str(" (edited)");
    s.commit(true);
    let index = s.parts_index().expect("a folder has an index");
    let narrowing = index.narrowing(&s.prj.parts);
    let kept: Vec<&str> = narrowing.filter_text(&old, &s.prj.parts).into_iter().map(|p| p.number.as_str()).collect();
    assert!(kept.contains(&number.as_str()), "{kept:?}");
    assert!(kept.len() < s.prj.parts.len(), "the index narrows the other parts");
    let plain: Vec<&str> = s.prj.parts.iter().filter(|p| p.matches_text(&old)).map(|p| p.number.as_str()).collect();
    assert_eq!(narrowing.filter_text(&old, &s.prj.parts).into_iter().filter(|p| p.matches_text(&old)).map(|p| p.number.as_str()).collect::<Vec<_>>(), plain);
    assert!(Session::new(demo_project(), None).parts_index().is_none(), "no folder, no index");
}

#[test]
fn a_part_edited_before_a_commit_is_filtered_by_its_text_in_memory() {
    let (_dir, manifest) = project_folder("parts-index-uncommitted");
    let mut s = open_folder(&manifest);
    s.attach_store();
    let index = s.parts_index().expect("a folder has an index");
    let number = s.prj.parts[0].number.clone();
    // The parts pane edits a part between commits: the index of this state still has the old text.
    s.prj.test_edit().parts[0].description = "Dingo".into();
    let again = s.parts_index().unwrap();
    assert!(Arc::ptr_eq(&index, &again), "the disk index is kept for the state");
    let kept: Vec<&str> = again.narrowing(&s.prj.parts).filter_text("dingo", &s.prj.parts).into_iter().map(|p| p.number.as_str()).collect();
    assert!(kept.contains(&number.as_str()), "{kept:?}");
    let narrowing = s.parts_narrowing().unwrap();
    let kept: Vec<&str> = narrowing.filter_text("dingo", &s.prj.parts).into_iter().map(|p| p.number.as_str()).collect();
    assert!(kept.contains(&number.as_str()), "{kept:?}");
}

#[test]
fn the_narrowing_of_the_parts_is_kept_until_an_edit_changes_their_searched_text() {
    let (_dir, manifest) = project_folder("parts-narrowing");
    let mut s = open_folder(&manifest);
    s.attach_store();
    let first = s.parts_narrowing().expect("a folder has an index");
    // Frames without an edit, or with one outside the searched fields, keep it.
    assert!(Arc::ptr_eq(&first, &s.parts_narrowing().unwrap()));
    s.prj.test_edit().parts[0].picture = "other".into();
    assert!(Arc::ptr_eq(&first, &s.parts_narrowing().unwrap()));
    // An edit of the pane before a commit builds it again.
    let number = s.prj.parts[0].number.clone();
    s.prj.test_edit().parts[0].description = "Numbat".into();
    let second = s.parts_narrowing().unwrap();
    assert!(!Arc::ptr_eq(&first, &second));
    assert!(second.fits(&s.prj.parts));
    let kept: Vec<&str> = second.filter_text("numbat", &s.prj.parts).into_iter().map(|p| p.number.as_str()).collect();
    assert!(kept.contains(&number.as_str()), "{kept:?}");
    assert!(Arc::ptr_eq(&second, &s.parts_narrowing().unwrap()));
    // A committed edit (another state) builds it again too.
    s.prj.test_edit().pages[0].name.push_str(" (edited)");
    s.commit(true);
    assert!(!Arc::ptr_eq(&second, &s.parts_narrowing().unwrap()));
    assert!(Session::new(demo_project(), None).parts_narrowing().is_none(), "no folder, no narrowing");
}

#[test]
fn a_review_value_changed_and_back_in_one_gesture_is_no_step_with_a_position_that_is_not_a_number() {
    use openecraft_core::engine::{FieldValue, Op, TypedOp};
    let mut prj = demo_project();
    let page = prj.pages[0].id;
    let id = openecraft_core::review::add_comment(&mut prj, page, openecraft_core::geom::p(f32::NAN, 1.0), "a", "d", "");
    let mut s = Session::new(prj, None);
    s.mark_saved();
    let rev = s.history.rev;
    for text in ["x", ""] {
        let mut next = s.prj.review.clone();
        next.comments.iter_mut().find(|c| c.id == id).unwrap().text = text.into();
        let op = TypedOp::set_field(FieldValue::review(s.prj.review.clone()), FieldValue::review(next));
        s.apply_ops(vec![Op::Typed(op)]).unwrap();
    }
    assert!(!s.has_open_ops());
    s.commit(true);
    assert_eq!(s.history.rev, rev);
    assert!(!s.dirty());
}

/// A clock the test moves: milliseconds since 1970.
fn test_clock(s: &mut Session) -> Arc<std::sync::atomic::AtomicU64> {
    let now = Arc::new(std::sync::atomic::AtomicU64::new(1_796_306_709_120));
    let read = now.clone();
    s.set_clock(move || read.load(std::sync::atomic::Ordering::Relaxed));
    now
}

fn advance(clock: &std::sync::atomic::AtomicU64, ms: u64) {
    clock.fetch_add(ms, std::sync::atomic::Ordering::Relaxed);
}

/// The commands of the lines in the journal of the folder, in the order of their numbers.
fn journaled(manifest: &std::path::Path) -> Vec<String> {
    let segments = openecraft_core::store::journal::segments(&openecraft_core::fsys::Native, manifest.parent().unwrap()).unwrap();
    let mut lines: Vec<_> = segments.segments.into_iter().flat_map(|s| s.lines).collect();
    lines.sort_by_key(|l| l.seq);
    lines.into_iter().map(|l| l.command).collect()
}

#[test]
fn a_commit_goes_to_the_journal_at_once_and_to_the_files_after_the_idle_time() {
    let (_dir, manifest) = project_folder("idle");
    let mut s = open_folder_timed(&manifest);
    let clock = test_clock(&mut s);
    let before = s.prj.info.name.clone();
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "Changed".into());
    assert_eq!(stored_name(&manifest), before, "the files wait");
    assert!(s.dirty());
    assert_eq!(s.fold_due_in(), Some(std::time::Duration::from_secs(2)));
    s.undo();
    s.commit(true);
    s.redo();
    s.commit(true);
    s.journal.as_mut().unwrap().flush().unwrap();
    assert_eq!(journaled(&manifest), ["rename", "undo", "redo"], "every transaction is a line, on the disk");
    advance(&clock, 1_999);
    s.commit(true);
    assert_eq!(stored_name(&manifest), before);
    advance(&clock, 1);
    s.commit(true);
    assert_eq!(stored_name(&manifest), "Changed", "folded after 2 s without an edit");
    assert!(!s.dirty() && s.fold_due_in().is_none());
    assert!(journaled(&manifest).is_empty(), "the folded lines are dropped");
    let dir = manifest.parent().unwrap();
    assert_eq!(openecraft_core::store::journal::last_seq(&openecraft_core::fsys::Native, dir).unwrap(), 3, "with their number kept");
    // … and kept in the history, in the segment of this session.
    let history = openecraft_core::store::journal_history::read(&openecraft_core::fsys::Native, dir);
    let session = s.journal.as_ref().unwrap().session().to_string();
    assert!(history.len() == 1 && history[0].name.ends_with(&format!("-{session}.jsonl")), "{history:?}");
    assert_eq!(history[0].lines.iter().map(|l| l.command.as_str()).collect::<Vec<_>>(), ["rename", "undo", "redo"]);
    assert!(openecraft_core::store::journal_history::check(&openecraft_core::fsys::Native, dir).is_empty());
}

#[test]
fn continuous_editing_folds_within_the_longest_time() {
    let (_dir, manifest) = project_folder("longest");
    let mut s = open_folder_timed(&manifest);
    let clock = test_clock(&mut s);
    let mut folded_at = None;
    for second in 1..=12u64 {
        s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = format!("Edit {second}"));
        if folded_at.is_none() && stored_name(&manifest).starts_with("Edit") {
            folded_at = Some(second - 1);
        }
        advance(&clock, 1_000);
    }
    let at = folded_at.expect("folded while the edits kept coming");
    assert!(at <= 10, "folded after {at} s");
}

#[test]
fn closing_or_replacing_the_project_folds_what_waits() {
    let (_dir, manifest) = project_folder("close");
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "Closed".into());
    assert_ne!(stored_name(&manifest), "Closed");
    drop(s);
    assert_eq!(stored_name(&manifest), "Closed");
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "Replaced".into());
    s.replace(Project::default(), None, None);
    assert_eq!(stored_name(&manifest), "Replaced");
    assert!(journaled(&manifest).is_empty());
}

#[test]
fn the_project_of_the_start_is_not_written_to_the_folder_it_is_attached_to() {
    let (_dir, manifest) = project_folder("start-up");
    let before = stored_name(&manifest);
    let attached = || {
        let base = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
        let mut start = base.clone();
        start.info.name = "Start-up".into();
        let mut s = Session::new(start, Some(manifest.display().to_string()));
        s.mark_unsaved();
        s.attach_store_to(base);
        s
    };
    // The stored copy takes the place of the session.
    drop(attached());
    assert_eq!(stored_name(&manifest), before);
    let mut s = attached();
    assert!(!s.fold_committed());
    s.replace(Project::default(), None, None);
    assert_eq!(stored_name(&manifest), before);
}

#[test]
fn the_same_folder_opened_again_shows_what_waited() {
    let (_dir, manifest) = project_folder("again");
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    let read = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "Waiting".into());
    s.replace(read, Some(manifest.display().to_string()), None);
    assert_eq!(s.prj.info.name, "Waiting");
    assert_eq!(stored_name(&manifest), "Waiting");
    assert!(!s.dirty());
}

#[test]
fn a_clock_set_back_does_not_hold_the_fold_up() {
    let (_dir, manifest) = project_folder("clock-back");
    let mut s = open_folder_timed(&manifest);
    let clock = test_clock(&mut s);
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "Earlier".into());
    s.fold_when_due();
    assert!(s.dirty(), "not yet");
    clock.fetch_sub(3_600_000, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(s.fold_due_in(), Some(std::time::Duration::ZERO));
    s.fold_when_due();
    assert_eq!(stored_name(&manifest), "Earlier");
}

#[test]
fn transactions_the_log_dropped_before_the_journal_got_them_are_folded_at_once() {
    let (_dir, manifest) = project_folder("log-gap");
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    // One undo step: the log keeps four entries.
    s.history.set_limit(1);
    let handed = s.journaled;
    for n in 1..=6 {
        s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = format!("Edit {n}"));
    }
    assert!(!stored_name(&manifest).starts_with("Edit"));
    // As if none of them had been handed over yet: the first two are gone.
    (s.journaled, s.unfolded_since) = (handed, None);
    s.commit(true);
    assert_eq!(stored_name(&manifest), "Edit 6");
}

#[test]
fn a_journal_that_cannot_be_opened_folds_every_commit() {
    let (_dir, manifest) = project_folder("no-journal");
    // The folded number cannot be read: the journal would give numbers twice.
    let journal = manifest.parent().unwrap().join("journal");
    std::fs::create_dir_all(&journal).unwrap();
    std::fs::write(journal.join("seq.json"), "not a number").unwrap();
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "At once".into());
    assert_eq!(stored_name(&manifest), "At once");
}

#[test]
fn an_edit_of_a_protected_page_is_taken_back_with_its_reason() {
    use openecraft_core::model::protection::Source;
    let mut prj = openecraft_core::sample::demo_project();
    let id = prj.pages[0].id;
    prj.protection.objects.insert(id, Source::Manual);
    let mut s = Session::new(prj, None);
    let before = s.prj.pages[0].clone();
    s.prj.test_edit().pages[0].name.push_str(" (edited)");
    assert!(s.commit(true));
    assert_eq!(s.prj.pages[0], before);
    assert_eq!(std::mem::take(&mut s.refused).len(), 1);
    assert!(!s.history.can_undo(), "no step was made");
    s.prj.test_edit().pages[1].name.push_str(" (edited)");
    assert!(s.commit(true) && s.refused.is_empty());
}

#[test]
fn protections_change_by_their_command_alone_undo_and_refuse_edits_with_the_reason() {
    let mut s = Session::new(openecraft_core::sample::demo_project(), None);
    let id = s.prj.pages[0].id;
    s.prj.test_edit().pages[0].name.push_str(" (edited)");
    assert!(s.commit(true));
    s.prj.test_edit().protection.objects.insert(id, openecraft_core::model::protection::Source::Manual);
    // Only set_protection changes the protections: as a plain edit it is taken back.
    assert!(s.commit(true));
    assert_eq!(std::mem::take(&mut s.refused).len(), 1);
    s.edit(openecraft_core::engine::Origin::Editor, openecraft_core::model::protection::SET_PROTECTION, |p| p.protection.objects.insert(id, Default::default()));
    assert!(s.refused.is_empty());
    let edited = s.prj.pages[0].clone();
    s.undo();
    assert!(s.prj.protection.objects.is_empty(), "the protection step itself undoes");
    s.redo();
    assert!(s.prj.protection.objects.contains_key(&id) && s.refused.is_empty());
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.pages[0].name.push('!'));
    assert_eq!(s.refused.len(), 1);
    assert_eq!(s.prj.pages[0], edited);
}

#[test]
fn typed_ops_on_a_protected_page_give_the_refusal_as_their_error() {
    use openecraft_core::model::protection::Source;
    let mut prj = openecraft_core::sample::demo_project();
    let page = prj.pages.iter().position(|pg| !pg.symbols.is_empty()).unwrap();
    let id = prj.pages[page].id;
    prj.protection.objects.insert(id, Source::Manual);
    let mut s = Session::new(prj, None);
    let before = s.prj.pages[page].clone();
    let sel = std::collections::BTreeSet::from([s.prj.pages[page].symbols[0].id]);
    let ops = openecraft_core::ops::delete_ops(&s.prj, page, &sel).unwrap();
    let e = s.edit_ops(openecraft_core::engine::Origin::Editor, "delete", ops).unwrap_err().to_string();
    assert!(e.contains("protected"), "{e}");
    assert_eq!(s.prj.pages[page], before);
    assert!(s.refused.is_empty() && s.structure_kept.is_empty(), "the caller shows the error, no note of a step taken back");
    assert!(!s.history.can_undo());
}

#[test]
fn the_first_job_of_a_project_opened_says_so_once() {
    let (mut s, _) = checked_elsewhere();
    assert!(!s.checks_of_another_project());
    s.replace(demo_project(), None, None);
    assert!(s.checks_of_another_project(), "the worker stops the job of the project before at once");
    assert!(!s.checks_of_another_project());
}

/// Ends the session as a kill would: its journal has its lines on the disk, the files wait
/// for a fold that never comes (no fold on close).
fn kill(mut s: Session) {
    let journal = s.journal.as_mut().unwrap();
    journal.flush().unwrap();
    journal.release_live();
    std::mem::forget(s);
}

/// Renames page `index` of the session as one typed step.
fn rename_page(s: &mut Session, index: usize, name: &str) {
    let op = TypedOp::set(&s.prj, s.prj.pages[index].id, openecraft_core::engine::PropRef::PageName, openecraft_core::engine::Value::Text(name.into())).unwrap();
    s.edit_ops(openecraft_core::engine::Origin::Editor, "rename_page", vec![Op::Typed(op)]).unwrap();
}

fn stored_page_name(manifest: &std::path::Path, index: usize) -> String {
    ProjectFolder::open(manifest).unwrap().load().unwrap().project.pages[index].name.clone()
}

#[test]
fn a_kill_after_an_operation_loses_nothing_on_reopening() {
    let (_dir, manifest) = project_folder("kill");
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    let before = stored_name(&manifest);
    s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "Killed".into());
    rename_page(&mut s, 0, "Killed page");
    kill(s);
    assert_eq!(stored_name(&manifest), before, "the files never got the changes");
    let mut s = open_folder_timed(&manifest);
    assert_eq!((s.prj.info.name.as_str(), s.prj.pages[0].name.as_str()), ("Killed", "Killed page"), "replayed from the journal");
    assert!(s.replay_conflicts().is_empty());
    assert_eq!(s.take_notes().len(), 1, "the replay is told");
    assert!(s.can_undo(), "the steps of the session killed are undone after the takeover");
    // The next fold writes them and drops the replayed segments.
    s.commit(true);
    assert_eq!(stored_name(&manifest), "Killed");
    assert_eq!(stored_page_name(&manifest, 0), "Killed page");
    assert!(journaled(&manifest).is_empty());
    drop(s);
    // Opened again: nothing to replay.
    let mut s = open_folder_timed(&manifest);
    assert!(s.take_notes().is_empty());
    assert_eq!(s.prj.info.name, "Killed");
}

#[test]
fn an_own_step_of_an_earlier_session_is_undone_after_reopening() {
    let (_dir, manifest) = project_folder("resume");
    let mut s = open_folder_timed(&manifest);
    let clock = test_clock(&mut s);
    let before = s.prj.pages[0].name.clone();
    rename_page(&mut s, 0, "Renamed");
    advance(&clock, 60_000);
    s.fold_when_due();
    assert_eq!(stored_page_name(&manifest, 0), "Renamed");
    drop(s);
    let mut s = open_folder_timed(&manifest);
    assert!(s.can_undo());
    s.undo();
    assert!(s.refused.is_empty(), "{:?}", s.refused);
    assert_eq!(s.prj.pages[0].name, before);
    assert!(!s.can_undo(), "opening the folder is no step");
}

#[test]
fn a_takeover_undoes_the_last_step_of_the_session_killed() {
    let (_dir, manifest) = project_folder("takeover");
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    let before = s.prj.pages[0].name.clone();
    rename_page(&mut s, 0, "First");
    rename_page(&mut s, 0, "Second");
    kill(s);
    let mut s = open_folder_timed(&manifest);
    assert_eq!(s.prj.pages[0].name, "Second");
    s.undo();
    assert_eq!(s.prj.pages[0].name, "First");
    s.undo();
    assert_eq!(s.prj.pages[0].name, before);
    s.redo();
    assert_eq!(s.prj.pages[0].name, "First");
}

#[test]
fn a_kill_before_the_fold_of_a_replay_replays_the_same_again() {
    let (_dir, manifest) = project_folder("kill-twice");
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    rename_page(&mut s, 0, "Once");
    kill(s);
    let s = open_folder_timed(&manifest);
    let first = s.prj.clone();
    // Ended again before the fold of the replay.
    std::mem::forget(s);
    let s = open_folder_timed(&manifest);
    assert!(s.prj.pages == first.pages && s.prj.pages[0].name == "Once");
}

#[test]
fn a_replay_over_files_git_changed_merges_other_properties_and_keeps_the_files_values_of_the_same() {
    let (_dir, manifest) = project_folder("git");
    let mut s = open_folder_timed(&manifest);
    let _clock = test_clock(&mut s);
    rename_page(&mut s, 0, "Ours 0");
    rename_page(&mut s, 1, "Ours 1");
    kill(s);
    // A pull brings page 1 renamed otherwise and a new description of page 2.
    let dir = manifest.parent().unwrap();
    let mut theirs = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    theirs.pages[1].name = "Theirs 1".into();
    theirs.pages[2].description = "Theirs".into();
    let files = openecraft_core::storage::split(&theirs).unwrap();
    for index in [1, 2] {
        let name = format!("pages/{}.json", theirs.pages[index].id);
        std::fs::write(dir.join(&name), &files[&name]).unwrap();
    }
    let mut s = open_folder_timed(&manifest);
    assert_eq!(s.prj.pages[0].name, "Ours 0", "a page git did not change");
    assert_eq!(s.prj.pages[1].name, "Theirs 1", "the files' value of the same property stays");
    assert_eq!(s.prj.pages[2].description, "Theirs", "git's change of another page stays");
    assert_eq!(s.replay_conflicts().len(), 1);
    assert_eq!(s.replay_conflicts()[0].property, "PageName");
    let notes = s.take_notes();
    assert_eq!(notes.len(), 2, "{notes:?}");
    // The user takes the journal's value: one step to undo.
    s.take_replayed(&[0]).unwrap();
    assert_eq!(s.prj.pages[1].name, "Ours 1");
    assert!(s.replay_conflicts().is_empty() && s.can_undo());
    s.commit(true);
    drop(s);
    assert_eq!(stored_page_name(&manifest, 1), "Ours 1");
    assert_eq!(stored_page_name(&manifest, 0), "Ours 0");
    assert!(journaled(&manifest).is_empty());
}

#[test]
fn a_second_session_leaves_the_lines_of_a_running_one_to_it() {
    let (_dir, manifest) = project_folder("live");
    let mut first = open_folder_timed(&manifest);
    let _clock = test_clock(&mut first);
    let before = stored_page_name(&manifest, 0);
    rename_page(&mut first, 0, "Running");
    first.journal.as_mut().unwrap().flush().unwrap();
    // Another editor opens the folder while the first waits for its fold.
    let mut second = open_folder_timed(&manifest);
    assert_eq!(second.prj.pages[0].name, before, "not replayed: the first folds it");
    assert_eq!(second.take_notes().len(), 1, "told that another program has changes not in the files");
    second.commit(true);
    assert_eq!(stored_page_name(&manifest, 0), before, "not written by the second");
    assert_eq!(journaled(&manifest), ["rename_page"], "the segment of the running session stays");
    drop(second);
    // Killed: its lines are replayed at the next opening.
    kill(first);
    let s = open_folder_timed(&manifest);
    assert_eq!(s.prj.pages[0].name, "Running");
}

#[test]
fn the_author_is_the_identity_of_the_user_else_the_login_name() {
    use openecraft_core::settings::{self, Levels};
    use openecraft_core::store::history::login_name;
    let mut levels = Levels::default();
    settings::set_in(&mut levels.user, settings::IDENTITY, "Ann Smith").unwrap();
    assert_eq!(settings::with_levels(levels.clone(), default_author), "Ann Smith");
    assert_eq!(settings::with_levels(levels.clone(), || Session::new(Project::default(), None).writer.author.clone()), "Ann Smith", "the editor's writer");
    let mut s = settings::with_levels(levels.clone(), || Session::new(Project::default(), None));
    settings::with_levels(levels.clone(), || s.replace(Project::default(), None, None));
    assert_eq!(s.writer.author, "Ann Smith", "another project keeps the author");
    assert_eq!(settings::with_levels(Levels::default(), default_author), login_name());
    settings::with_levels(Levels::default(), || s.follow_author());
    assert_eq!(s.writer.author, login_name(), "an identity taken away while the project is open");
    settings::with_levels(levels, || s.follow_author());
    assert_eq!(s.writer.author, "Ann Smith", "and one set");
}

#[test]
fn a_held_copy_is_given_back_only_while_the_project_is_unchanged() {
    let mut s = Session::new(demo_project(), None);
    let mut held = HeldCopy::default();
    held.keep(&s.prj, Some(Box::new(Project::clone(&s.prj))));
    assert!(held.take(&s.prj).is_some(), "the project did not change");
    assert!(held.take(&s.prj).is_none(), "taken once");
    // Every route that changes the project ends the copy: an edit, undo, redo, a state of a server, another project.
    let changes: [fn(&mut Session); 5] = [
        |s| s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.pages[0].description = "Mains".into()),
        |s| s.undo(),
        |s| s.redo(),
        |s| s.sync(|p| { let mut p = p.clone(); p.pages[0].description = "Server".into(); p }),
        |s| s.replace(demo_project(), None, None),
    ];
    for change in changes {
        held.keep(&s.prj, Some(Box::new(Project::clone(&s.prj))));
        change(&mut s);
        assert!(held.take(&s.prj).is_none());
    }
}

/// A folder of 40 pages with a line drawn on each, opened in a session (plan 3.27, section 6).
fn drawn_folder(tag: &str) -> (std::path::PathBuf, std::path::PathBuf, Session) {
    let dir = std::env::temp_dir().join(format!("openecraft-session-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut prj = demo_project();
    while prj.pages.len() < 40 {
        let id = prj.new_id();
        prj.pages.push(Page::new(id, &format!("{id}"), "", PageKind::Schematic));
    }
    for i in 0..prj.pages.len() {
        let id = prj.new_id();
        prj.pages[i].graphics_mut().shapes_mut().push(openecraft_core::model::Shape { id, ..Default::default() });
    }
    ProjectFolder::create(&dir.join("a"), &prj).unwrap();
    let manifest = manifest_in(&dir.join("a"));
    let mut s = open_folder(&manifest);
    s.attach_store();
    (dir, manifest, s)
}

/// Shows the pages `pages` one after the other, as the editor does.
fn show(s: &mut Session, pages: impl IntoIterator<Item = usize>) {
    for page in pages {
        s.page = page;
        s.prj.pages[page].graphics();
        s.keep_shown_drawings();
    }
}

/// Counts the events it is told of; with `1` it fails each.
struct Recorder(std::sync::Arc<std::sync::atomic::AtomicUsize>, bool);

impl openecraft_api::Plugin for Recorder {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "recorder".into(), name: openecraft_api::Text::Borrowed("Recorder"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        let (seen, fail) = (self.0.clone(), self.1);
        reg.on_change("record", move |_, _| {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if fail { Err("full".into()) } else { Ok(()) }
        });
        Ok(())
    }
}

#[test]
fn the_pages_shown_last_keep_their_drawings_in_the_project_and_its_history() {
    let (_dir, _manifest, mut s) = drawn_folder("drawn-recent");
    assert!(s.prj.pages.iter().all(|pg| pg.graphics_if_loaded().is_none()), "the open loads no drawing");
    show(&mut s, 0..=openecraft_core::model::RecentPages::DESKTOP);
    assert!(s.prj.pages[0].graphics_if_loaded().is_none(), "the first page left the list");
    assert!(s.history.committed().pages[0].graphics_if_loaded().is_none(), "in the history too");
    assert!(s.prj.pages[1..=openecraft_core::model::RecentPages::DESKTOP].iter().all(|pg| pg.graphics_if_loaded().is_some()));
    assert!(s.prj.pages[openecraft_core::model::RecentPages::DESKTOP + 1..].iter().all(|pg| pg.graphics_if_loaded().is_none()), "pages not shown stay on disk");
}

#[test]
fn drawings_saved_into_another_folder_are_not_read_again_from_the_first() {
    let (dir, manifest, mut s) = drawn_folder("drawn-save-as");
    // Save as: the session takes the new folder (`App::saved`).
    ProjectFolder::create(&dir.join("b"), &s.prj).unwrap();
    let copy = manifest_in(&dir.join("b"));
    s.file_name = Some(copy.display().to_string());
    s.attach_store();
    show(&mut s, 0..=openecraft_core::model::RecentPages::DESKTOP);
    // The first folder goes (deleted, or another branch checked out in it).
    let page = s.prj.pages[0].id;
    std::fs::remove_file(manifest.parent().unwrap().join(openecraft_core::storage::graphics::path(page))).unwrap();
    assert_eq!(s.prj.pages[0].graphics().shapes().len(), 1, "the page keeps its drawing");
}

/// Plan 3.27 / 3.3, PR 9: Save as into a new folder rebinds the pages on disk to its files, so
/// that deleting the old folder leaves every page and undo step its drawing, and the pages not
/// shown keep no drawing loaded.
#[test]
fn save_as_into_a_new_folder_then_deleting_the_old_one_shows_every_page() {
    let (dir, _manifest, mut s) = drawn_folder("drawn-rebind");
    show(&mut s, [0]);
    // An edit: the undo step holds the drawing before it.
    let id = s.prj.pages[1].graphics().shapes()[0].id;
    s.prj.test_edit().pages[1].graphics_mut().shapes_mut()[0].a.x += 10.0;
    s.commit(true);
    ProjectFolder::create(&dir.join("b"), &s.prj).unwrap();
    s.file_name = Some(manifest_in(&dir.join("b")).display().to_string());
    s.attach_store();
    let new: Arc<dyn GraphicsSource> = s.drawings.clone().unwrap();
    assert!(s.prj.pages[2..].iter().all(|pg| pg.graphics_on_disk().is_some_and(|cell| cell.is_of(&new) && !cell.is_loaded())), "read from the new folder, not loaded");
    assert!(s.prj.pages[1].graphics_on_disk().is_some_and(|cell| cell.is_of(&new)), "the edited page saved goes on disk too");
    std::fs::remove_dir_all(dir.join("a")).unwrap();
    assert!(s.prj.pages.iter().all(|pg| pg.graphics().shapes().len() == 1), "every page shows its drawing");
    s.undo();
    let moved = s.prj.pages[1].graphics().shapes().iter().find(|sh| sh.id == id).map(|sh| sh.a.x);
    assert_eq!(moved, Some(0.0), "the undo step keeps the drawing before the edit");
}

#[test]
fn save_as_a_project_file_loads_the_drawings_of_the_folder() {
    let (dir, _manifest, mut s) = drawn_folder("drawn-oec");
    let file = dir.join("copy.oec");
    std::fs::write(&file, s.prj.to_json()).unwrap();
    s.file_name = Some(file.display().to_string());
    s.attach_store();
    std::fs::remove_dir_all(dir.join("a")).unwrap();
    assert!(s.prj.pages.iter().all(|pg| pg.graphics().shapes().len() == 1), "the project file holds every drawing, and so does the session");
}

fn manifest_in(dir: &std::path::Path) -> std::path::PathBuf {
    std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap()
}

#[test]
fn a_drawing_another_program_changed_is_noted_once_its_page_is_shown() {
    let (_dir, manifest, mut s) = drawn_folder("drawn-changed");
    let page = s.prj.pages[1].id;
    let empty = openecraft_core::storage::graphics_file(Page::default().graphics()).unwrap();
    std::fs::write(manifest.parent().unwrap().join(openecraft_core::storage::graphics::path(page)), empty).unwrap();
    show(&mut s, [1]);
    assert!(s.prj.pages[1].graphics().is_empty(), "the page shows the file as it is");
    let notes = s.take_notes();
    assert!(notes.len() == 1 && notes[0].contains("drawings of 1 pages"), "{notes:?}");
    show(&mut s, [2, 1]);
    assert!(s.take_notes().is_empty(), "noted once");
}

#[test]
fn the_copy_of_the_folder_lets_go_of_the_drawings_too() {
    let (_dir, _manifest, mut s) = drawn_folder("drawn-stored");
    show(&mut s, 0..=openecraft_core::model::RecentPages::DESKTOP);
    let stored = s.stored.as_ref().expect("a folder");
    assert!(stored.pages[0].graphics_if_loaded().is_none(), "the cell it shared with the project is not kept loaded");
    assert!(stored.pages[1].graphics_if_loaded().is_some(), "a page shown last stays");
    assert!(stored == &*s.prj, "still the project as the folder holds it");
}

#[test]
fn a_page_shown_beside_the_one_worked_in_keeps_its_drawing() {
    let (_dir, _manifest, mut s) = drawn_folder("drawn-beside");
    s.show_also(vec![s.prj.pages[0].id]);
    show(&mut s, 0..=openecraft_core::model::RecentPages::DESKTOP + 3);
    assert!(s.prj.pages[0].graphics_if_loaded().is_some(), "a second page stays loaded");
    assert!(s.prj.pages[1].graphics_if_loaded().is_none());
}

/// Review of PR 9: Save as takes over the drawings of the old folder that only the history holds
/// (every page of the project in memory), so that deleting the old folder leaves them.
#[test]
fn save_as_takes_over_the_drawings_only_the_history_holds() {
    let (dir, _manifest, mut s) = drawn_folder("drawn-history");
    let whole = Project::from_json(&s.prj.to_json()).unwrap();
    s.prj.test_edit().pages = whole.pages;
    s.commit(true);
    assert!(s.prj.pages.iter().all(|pg| pg.graphics_on_disk().is_none()));
    assert!(s.history.committed().pages.iter().all(|pg| pg.graphics_on_disk().is_some_and(|cell| !cell.is_loaded())), "the history keeps the pages on disk");
    ProjectFolder::create(&dir.join("b"), &s.prj).unwrap();
    s.file_name = Some(manifest_in(&dir.join("b")).display().to_string());
    s.attach_store();
    std::fs::remove_dir_all(dir.join("a")).unwrap();
    assert!(s.history.committed().pages.iter().all(|pg| pg.graphics().shapes().len() == 1), "the history keeps every drawing");
}

/// Review of PR 9: a project detached from its folder (an upgrade declined) loads no drawing:
/// nothing was saved elsewhere, the folder stays.
#[test]
fn detaching_from_the_folder_loads_no_drawing() {
    let (_dir, _manifest, mut s) = drawn_folder("drawn-detach");
    s.file_name = None;
    s.attach_store();
    assert!(s.prj.pages.iter().all(|pg| pg.graphics_on_disk().is_some_and(|cell| !cell.is_loaded())));
}

/// Review of PR 9: the drawings in memory are compared with the files of the folder when a page
/// leaves the list only after a write to it, not again at every page that leaves.
#[test]
fn pages_leaving_the_list_compare_the_drawings_in_memory_only_after_a_write() {
    let (_dir, _manifest, mut s) = drawn_folder("drawn-compare");
    let drawings = s.drawings.clone().unwrap();
    // Edits not written (a folder that cannot be written): every drawing in memory.
    for pg in &mut s.prj.test_edit().pages {
        let id = pg.id;
        pg.graphics_mut().shapes_mut().push(openecraft_core::model::Shape { id: id + 1_000_000, ..Default::default() });
    }
    let before = drawings.compared();
    show(&mut s, 0..40);
    show(&mut s, 0..40);
    assert_eq!(drawings.compared(), before, "nothing was written: no drawing compared");
    s.commit(true);
    show(&mut s, 0..40);
    assert!(drawings.compared() > before, "compared after the write");
    let compared = drawings.compared();
    show(&mut s, 0..40);
    assert_eq!(drawings.compared(), compared, "once");
}

/// Review of PR 9: Save as notes the drawings of undo steps the old folder could not give, so
/// that it is kept.
#[test]
fn save_as_notes_drawings_of_undo_steps_the_old_folder_cannot_give() {
    let (dir, manifest, mut s) = drawn_folder("drawn-unread");
    let page = s.prj.pages[1].id;
    // An edit the folder did not take (it cannot be written): the history keeps the drawing before
    // it on disk once the page left the pages shown last.
    s.prj.test_edit().pages[1].graphics_mut().shapes_mut().push(openecraft_core::model::Shape { id: 9_999_999, ..Default::default() });
    show(&mut s, 0..40);
    assert!(s.history.committed().pages[1].graphics_on_disk().is_some_and(|cell| !cell.is_loaded()));
    std::fs::write(manifest.parent().unwrap().join(openecraft_core::storage::graphics::path(page)), b"{\"shapes\": [{\"id\": ").unwrap();
    ProjectFolder::create(&dir.join("b"), &s.prj).unwrap();
    s.file_name = Some(manifest_in(&dir.join("b")).display().to_string());
    s.take_notes();
    s.attach_store();
    let notes = s.take_notes();
    assert!(notes.iter().any(|n| n.contains("keep that folder")), "{notes:?}");
}

#[test]
fn the_plugins_are_told_of_a_change_once_by_the_refresh_after_it() {
    let seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut plugins = Plugins::default();
    plugins.add(&Recorder(seen.clone(), false), openecraft_api::Origin::BuiltIn).unwrap();
    let mut s = Session::new(openecraft_core::sample::demo_project(), None);
    s.refresh(&plugins, false);
    assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 0, "opening is no change");
    s.edit(openecraft_core::engine::Origin::Editor, "rename_project", |p| p.info.name = "Renamed".into());
    s.refresh(&plugins, false);
    s.refresh(&plugins, false);
    assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 1);
    // The editor opens another project in the same session.
    s.replace(Project::default(), None, None);
    s.refresh(&plugins, false);
    s.restart_history("open_remote");
    s.refresh(&plugins, false);
    assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 1, "opening is no change");
}

#[test]
fn the_plugins_are_told_beside_the_window_and_changes_meanwhile_are_one_event() {
    let seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = || seen.load(std::sync::atomic::Ordering::SeqCst);
    let mut plugins = Plugins::default();
    plugins.add(&Recorder(seen.clone(), true), openecraft_api::Origin::BuiltIn).unwrap();
    let mut s = Session::new(demo_project(), None);
    s.refresh(&plugins, false);
    opened(&mut s, &plugins);
    let (runner, queue) = queued();
    s.set_runner(Some(runner));
    s.threaded = false;
    for name in ["First", "Second", "Third"] {
        rename(&mut s, name);
        s.refresh(&plugins, false);
    }
    assert_eq!(count(), 0, "a frame does not wait for a plugin");
    drain(&queue);
    assert_eq!(count(), 1, "one round at a time");
    s.refresh(&plugins, false);
    drain(&queue);
    assert_eq!(count(), 2, "the changes made meanwhile are one event");
    settle(&mut s, &plugins, &queue);
    s.refresh(&plugins, false);
    assert_eq!(count(), 2);
    let notes = s.take_notes();
    assert!(notes.len() == 2 && notes.iter().all(|n| n.contains("recorder") && n.contains("full")), "{notes:?}");
}

#[test]
fn commits_write_the_open_cache_at_most_once_a_minute_and_the_close_the_last() {
    use openecraft_core::store::cache::Context;
    let ctx = Context::new(b"the session's user", "session build");
    let cache = ctx.file();
    let (dir, manifest) = project_folder("open-cache");
    let cache = dir.join("plant").join(cache);
    layout::with_open_cache(ctx, || {
        let mut s = open_folder(&manifest);
        assert!(cache.is_file(), "the open of the files wrote the cache");
        let page = s.page;
        s.prj.test_edit().pages[page].name.push_str(" (first)");
        s.commit(true);
        let first = std::fs::read(&cache).unwrap();
        assert!(String::from_utf8_lossy(&first).contains(" (first)"), "the first commit writes the cache");
        s.prj.test_edit().pages[page].name.push_str(" (second)");
        s.commit(true);
        assert_eq!(std::fs::read(&cache).unwrap(), first, "within the minute the cache is not written again");
        // The close writes what the last commit left in the folder, not an edit since.
        s.prj.test_edit().pages[page].name.push_str(" (not written)");
        let last = s.closing_cache_write().expect("a commit is not in the cache");
        assert_eq!(last.run(&|| false), Ok(true));
        let closed = String::from_utf8_lossy(&std::fs::read(&cache).unwrap()).into_owned();
        assert!(closed.contains(" (first) (second)") && !closed.contains("(not written)"));
        let reopened = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
        assert!(reopened.pages[page].name.ends_with(" (first) (second)"));
    });
    // Read without the cache, the files give the same project.
    let files = ProjectFolder::open(&manifest).unwrap().peek().unwrap().project;
    let cached = layout::with_open_cache(Context::new(b"the session's user", "session build"), || ProjectFolder::open(&manifest).unwrap().peek().unwrap().project);
    assert!(files == cached);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_session_without_a_commit_writes_no_cache_at_the_close() {
    let (dir, manifest) = project_folder("no-commit-cache");
    let s = open_folder(&manifest);
    assert!(s.closing_cache_write().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_commit_hands_its_cache_write_to_the_writer_and_never_writes_it_itself() {
    use openecraft_core::store::cache::{Context, Writer};
    let ctx = Context::new(b"the session's user", "session build");
    let (dir, manifest) = project_folder("open-cache-writer");
    let cache = dir.join("plant").join(ctx.file());
    layout::with_open_cache(ctx, || {
        let mut s = open_folder(&manifest);
        let writer = Writer::held();
        s.cache_writer = Some(writer.clone());
        let before = std::fs::read(&cache).unwrap();
        let page = s.page;
        s.prj.test_edit().pages[page].name.push_str(" (first)");
        s.commit(true);
        assert!(std::fs::read(&cache).unwrap() == before, "the commit left the cache to the writer");
        let mut held = writer.take_held();
        assert_eq!(held.len(), 1);
        assert_eq!(held.remove(0).run(&|| false), Ok(true));
        assert!(String::from_utf8_lossy(&std::fs::read(&cache).unwrap()).contains(" (first)"));
        // A commit within the minute is written when another project replaces this one.
        s.prj.test_edit().pages[page].name.push_str(" (second)");
        s.commit(true);
        assert!(writer.take_held().is_empty(), "within the minute");
        s.replace(Project::default(), None, None);
        let mut held = writer.take_held();
        assert_eq!(held.len(), 1, "the project replaced hands its due write over");
        assert_eq!(held.remove(0).run(&|| false), Ok(true));
        assert!(String::from_utf8_lossy(&std::fs::read(&cache).unwrap()).contains(" (first) (second)"));
        assert!(s.closing_cache_write().is_none());
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_save_as_to_another_folder_within_the_minute_hands_over_the_write_of_the_folder_before() {
    use openecraft_core::store::cache::{Context, Writer};
    let (dir, manifest) = project_folder("open-cache-save-as");
    let (other_dir, other) = project_folder("open-cache-save-as-to");
    layout::with_open_cache(Context::new(b"the session's user", "session build"), || {
        let mut s = open_folder(&manifest);
        let writer = Writer::held();
        s.cache_writer = Some(writer.clone());
        let page = s.page;
        s.prj.test_edit().pages[page].name.push_str(" (first)");
        s.commit(true);
        assert_eq!(writer.take_held().len(), 1);
        s.prj.test_edit().pages[page].name.push_str(" (second)");
        s.commit(true);
        assert!(writer.take_held().is_empty(), "within the minute");
        // File › Save as: the project goes on in the other folder.
        s.file_name = Some(other.display().to_string());
        s.attach_store();
        let held = writer.take_held();
        assert_eq!(held.len(), 1, "the commit of the folder before still reaches its cache");
        assert_eq!(held[0].folder(), manifest.parent().unwrap());
        // The same folder attached again has no write of the folder before to hand over.
        s.prj.test_edit().pages[page].name.push_str(" (third)");
        s.commit(true);
        writer.take_held();
        s.prj.test_edit().pages[page].name.push_str(" (fourth)");
        s.commit(true);
        s.attach_store();
        assert!(writer.take_held().is_empty());
    });
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other_dir);
}

#[test]
fn a_clock_set_back_does_not_hold_back_the_writes_of_the_open_cache() {
    use openecraft_core::store::cache::{Context, Writer};
    let (dir, manifest) = project_folder("open-cache-clock");
    layout::with_open_cache(Context::new(b"the session's user", "session build"), || {
        let mut s = open_folder(&manifest);
        let writer = Writer::held();
        s.cache_writer = Some(writer.clone());
        let page = s.page;
        s.prj.test_edit().pages[page].name.push_str(" (first)");
        s.commit(true);
        assert_eq!(writer.take_held().len(), 1);
        // The clock was set back an hour after the write.
        s.cache_written = s.cache_written.map(|at| at + 3_600_000);
        s.prj.test_edit().pages[page].name.push_str(" (second)");
        s.commit(true);
        assert_eq!(writer.take_held().len(), 1, "a time before the last write is not within the minute");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_closed_hands_over_the_write_its_commits_left_due() {
    use openecraft_core::store::cache::{Context, Writer};
    let (dir, manifest) = project_folder("open-cache-closed");
    layout::with_open_cache(Context::new(b"the session's user", "session build"), || {
        let mut s = open_folder(&manifest);
        let writer = Writer::held();
        s.cache_writer = Some(writer.clone());
        let page = s.page;
        for edit in [" (first)", " (second)"] {
            s.prj.test_edit().pages[page].name.push_str(edit);
            s.commit(true);
        }
        assert_eq!(writer.take_held().len(), 1);
        s.close_cache();
        assert_eq!(writer.take_held().len(), 1, "the window of the project closed");
        assert!(s.closing_cache_write().is_none(), "handed over once");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_whose_ops_do_not_fit_is_taken_back_and_told_and_undo_loses_nothing() {
    use openecraft_core::engine::{Op, PropRef, TypedOp, Value};
    // A symbol at no finite place (an import before numbers were checked): every op on its page finds the page changed,
    // as NaN is not equal to itself. Compared as JSON for the same reason.
    let json = |p: &Project| serde_json::to_value(p).unwrap();
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| p.symbols.len() > 1).unwrap();
    prj.pages[page].symbols[0].pos.x = f32::NAN;
    let opened = json(&prj);
    let mut s = Session::new(prj, None);
    s.mark_saved();
    let other = s.prj.pages[page].symbols[1].id;
    let op = TypedOp::set(&s.prj, other, PropRef::SymbolPos, Value::Pos(openecraft_core::geom::p(5.0, 7.0))).unwrap();
    s.apply_ops(vec![Op::Typed(op)]).unwrap();
    assert!(s.commit(true), "the refusal is shown");
    assert!(s.take_notes().iter().any(|n| n.contains("was not made")), "the user is told");
    assert!(!s.has_open_ops());
    assert!(!s.history.can_undo(), "no step");
    assert_eq!(json(&s.prj), json(s.history.committed()), "the edit and its fixups are taken back");
    assert_eq!(json(&s.prj), opened);
    assert!(!s.dirty(), "nothing changed, nothing to save");
    s.undo();
    assert_eq!(json(&s.prj), opened, "undo loses nothing");
}

#[test]
fn an_edit_taken_back_tells_of_no_device_kept_out_of_a_structure_box() {
    use openecraft_core::engine::{Op, PropRef, TypedOp, Value};
    use openecraft_core::geom::p;
    use openecraft_core::structure::Dt;
    let json = |prj: &Project| serde_json::to_value(prj).unwrap();
    let mut prj = Project::default();
    prj.pages[0].location = "CAB1".into();
    let b = openecraft_core::structure_boxes::new_box(&mut prj, p(100.0, 100.0), p(200.0, 200.0), Dt::parse_structure("+FIELD"), "");
    prj.pages[0].structure_boxes.push(b);
    let id = prj.new_id();
    // Moved into the box, K1 would take the tag of K2 there: it is kept out, which a step that stands tells.
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id, sym: "coil".into(), pos: p(20.0, 20.0), tag: "+CAB1-K2".into(), ..Default::default() });
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id: id + 100, sym: "coil".into(), pos: p(150.0, 150.0), tag: "+FIELD-K2".into(), ..Default::default() });
    // A symbol at no finite place on the same page: the step does not fit and is taken back.
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id: id + 200, sym: "coil".into(), pos: p(f32::NAN, 20.0), ..Default::default() });
    let mut s = Session::new(prj, None);
    let opened = json(&s.prj);
    let op = TypedOp::set(&s.prj, id, PropRef::SymbolPos, Value::Pos(p(150.0, 120.0))).unwrap();
    s.apply_ops(vec![Op::Typed(op)]).unwrap();
    assert!(s.commit(true), "the refusal is shown");
    let notes = s.take_notes();
    assert_eq!(notes.len(), 1, "only the edit taken back, no device kept out by it: {notes:?}");
    assert!(notes[0].contains("was not made"));
    assert!(!s.history.can_undo());
    assert_eq!(json(&s.prj), opened);
}

/// Roadmap F15.3: after the checks of an edit were cancelled, a check of one page finds the messages
/// of that page in the project as it is now and leaves the others as they were; the messages stay of
/// an earlier state, and the next check of the whole project replaces them all.
#[test]
fn a_check_of_one_page_brings_its_messages_up_to_date_until_the_next_full_check() {
    let (mut s, plugins) = checked_elsewhere();
    assert!(!s.can_check_scoped(), "the messages are of the project as it is: nothing to bring up to date");
    let one_page = openecraft_api::CheckRun { scope: openecraft_api::RunScope::Pages(vec![0]), ..Default::default() };
    assert!(!s.check_scoped(&plugins, &one_page));
    let pages: Vec<usize> = s.prj.pages.iter().enumerate().filter(|(_, pg)| pg.kind == openecraft_core::model::PageKind::Schematic).map(|(i, _)| i).take(2).collect();
    s.edit(openecraft_core::engine::Origin::default(), "notes", |prj| {
        for &page in &pages {
            for (dx, text) in [(0.0, "First note"), (4.0, "Second note")] {
                let id = prj.new_id();
                prj.pages[page].texts.push(openecraft_core::model::TextItem { id, pos: openecraft_core::geom::P { x: 150.0 + dx, y: 240.0 }, text: text.into(), ..Default::default() });
            }
        }
    });
    s.refresh(&plugins, false);
    assert!(s.check_request(&plugins).is_some());
    s.cancel_checks();
    assert!(s.issues_outdated() && s.can_check_scoped());
    let unreadable = |s: &Session| -> Vec<usize> { s.analysis.issues.iter().filter(|i| i.check == "readability").filter_map(|i| i.target.map(|t| t.0)).collect() };
    let before: Vec<Issue> = s.analysis.issues.clone();
    let run = openecraft_api::CheckRun { scope: openecraft_api::RunScope::Pages(vec![pages[0]]), ..Default::default() };
    assert!(s.check_scoped(&plugins, &run));
    assert_eq!(unreadable(&s), [pages[0]], "only the page checked has the messages of now");
    let covers = run.covering(&s.prj);
    let elsewhere = |issues: &[Issue]| -> Vec<Issue> { issues.iter().filter(|i| !covers(i)).cloned().collect() };
    assert_eq!(elsewhere(&s.analysis.issues), elsewhere(&before), "the other messages stay as they were");
    assert!(s.issues_outdated(), "still of an earlier state for the rest of the project");

    s.plugins_changed();
    s.refresh(&plugins, false);
    let (job, input) = s.check_request(&plugins).expect("checked again");
    s.checks_found(job, crate::worker::run(crate::worker::CHECK, &input), &plugins);
    assert!(s.issues_current());
    let mut all = unreadable(&s);
    all.sort_unstable();
    assert_eq!(all, pages, "the check of the whole project replaces the scoped result");
    assert_eq!(s.analysis.issues, found_here(&s, &plugins));
}

#[test]
fn a_batch_is_one_undo_step_written_once_and_a_failing_one_changes_nothing() {
    use openecraft_core::engine::Origin;
    let plugins = Plugins::new(Vec::<String>::new());
    let (dir, manifest) = project_folder("batch");
    let mut s = open_folder(&manifest);
    let page = s.prj.pages.iter().find(|p| p.kind == openecraft_core::model::PageKind::Schematic).expect("a schematic page").name.clone();
    let text = |i: usize| serde_json::json!({ "command": "add_text", "args": { "page": page, "x": 20 + (i % 90) * 4, "y": 20 + (i / 90) * 4, "text": format!("T{i}") } });
    // A command run alone is written to the folder at once: one write each.
    let add_text = plugins.command("add_text").unwrap().clone();
    let writes = s.store_writes();
    for i in 0..3 {
        s.run_command(&plugins, &add_text, Origin::Mcp, text(i)["args"].as_object().unwrap()).unwrap();
    }
    assert_eq!(s.store_writes() - writes, 3);
    let (before, steps, writes) = (s.prj.project.clone(), s.history.undo_steps(), s.store_writes());
    let batch = plugins.batch(&(3..1003).map(text).collect::<Vec<_>>()).unwrap();
    assert_eq!(s.run_batch(&plugins, &batch, Origin::Mcp).unwrap().len(), 1000);
    assert_eq!(s.history.undo_steps(), steps + 1);
    assert_eq!(s.store_writes() - writes, 1, "the batch is written once");
    assert!(!s.dirty());
    s.undo();
    assert_eq!(s.prj, before);
    let mut steps = (0..5).map(text).collect::<Vec<_>>();
    steps[3]["args"]["page"] = "no such page".into();
    let e = s.run_batch(&plugins, &plugins.batch(&steps).unwrap(), Origin::Mcp).unwrap_err();
    assert!(e.contains("Step 3 "), "{e}");
    assert_eq!(s.prj, before);
    assert!(s.history.can_redo(), "the batch undone before can still be redone");
    let _ = std::fs::remove_dir_all(dir);
}

/// -K1 (id 100) with its further placements 200 and 300 on two other pages.
fn placed_thrice() -> Session {
    use openecraft_core::model::{Page, PageKind, SymbolInst};
    let symbol = |id: u64, function: u64| {
        let mut s = SymbolInst { id, sym: "coil".into(), pos: openecraft_core::geom::p(40.0, 40.0), function, ..SymbolInst::default() };
        s.set_tag("-K1");
        s
    };
    let mut prj = Project { next_id: 1000, ..Project::default() };
    prj.pages = (1..=3).map(|i| Page::new(i, &i.to_string(), "", PageKind::Schematic)).collect();
    prj.pages[0].symbols.push(SymbolInst { function_text: "Pump".into(), ..symbol(100, 0) });
    prj.pages[1].symbols.push(symbol(200, 100));
    prj.pages[2].symbols.push(symbol(300, 100));
    prj.foreign_keys.put("ERP", "4711", Some(100));
    prj.sync_device_ids();
    Session::new(prj, None)
}

fn links(s: &Session) -> Vec<(u64, u64, String, String)> {
    s.prj.pages.iter().flat_map(|p| &p.symbols).map(|s| (s.id, s.function, s.tag.clone(), s.function_text.clone())).collect()
}

fn row(id: u64, function: u64, tag: &str, text: &str) -> (u64, u64, String, String) {
    (id, function, tag.into(), text.into())
}

#[test]
fn retagging_the_function_takes_its_placements_along_and_undo_returns_both() {
    use openecraft_core::engine::{Origin, PropRef, Value};
    let mut s = placed_thrice();
    let before = s.prj.project.clone();
    s.edit_typed(Origin::Editor, "retag", |p| Ok(vec![TypedOp::set(p, 100, PropRef::SymbolTag, Value::Text("-K7".into())).unwrap()])).unwrap();
    assert_eq!(links(&s), [row(100, 0, "-K7", "Pump"), row(200, 100, "-K7", ""), row(300, 100, "-K7", "")]);
    assert!(s.prj.device_ids_current());
    s.undo();
    assert_eq!(s.prj.project, before);
    s.redo();
    assert_eq!(links(&s)[1], row(200, 100, "-K7", ""));
    // The tag of a placement alone is not its own.
    let e = s.edit_typed(Origin::Editor, "retag", |p| Ok(vec![TypedOp::set(p, 200, PropRef::SymbolTag, Value::Text("-K8".into())).unwrap()])).unwrap_err();
    assert!(e.contains("placement"), "{e}");
    assert_eq!(links(&s)[1], row(200, 100, "-K7", ""));
}

#[test]
fn deleting_the_function_hands_it_to_the_first_placement() {
    use openecraft_core::engine::Origin;
    let mut s = placed_thrice();
    let before = s.prj.project.clone();
    s.edit_typed(Origin::Editor, "delete", |p| Ok(vec![TypedOp::delete(p, 100).unwrap()])).unwrap();
    assert_eq!(links(&s), [row(200, 0, "-K1", "Pump"), row(300, 200, "-K1", "")]);
    assert_eq!(s.prj.foreign_keys.object("ERP", "4711"), Some(200));
    s.undo();
    assert_eq!(s.prj.project, before, "one undo step");
    // With its page it is gone too.
    s.edit_typed(Origin::Editor, "delete", |p| Ok(vec![TypedOp::delete(p, 1).unwrap()])).unwrap();
    assert_eq!(links(&s)[0], row(200, 0, "-K1", "Pump"));
    s.undo();
    // All symbols in one step: nothing is left to take over.
    s.edit_typed(Origin::Editor, "delete", |p| Ok([100, 200, 300].iter().map(|id| TypedOp::delete(p, *id).unwrap()).collect())).unwrap();
    assert!(links(&s).is_empty());
    s.undo();
    assert_eq!(s.prj.project, before);
}

#[test]
fn an_inactive_option_keeps_the_link() {
    let mut s = placed_thrice();
    s.edit(openecraft_core::engine::Origin::Editor, "option", |p| {
        p.model_options.options.push(openecraft_core::options::ModelOption { name: "A".into(), active: true, ..Default::default() });
        openecraft_core::options::assign(p, "A", &[100]).unwrap();
        openecraft_core::options::set_active(p, "A", false).unwrap();
    });
    assert_eq!(links(&s), [row(200, 100, "-K1", ""), row(300, 100, "-K1", "")]);
    s.edit(openecraft_core::engine::Origin::Editor, "option", |p| openecraft_core::options::set_active(p, "A", true).unwrap());
    let function = s.prj.pages[1].symbols[0].function;
    assert_eq!((function, s.prj.function_of(&s.prj.pages[1].symbols[0]).function_text.as_str()), (100, "Pump"));
}

#[test]
fn text_written_onto_a_placement_is_refused() {
    let mut s = placed_thrice();
    let before = s.prj.project.clone();
    s.prj.test_edit().pages[1].symbols[0].function_text = "Lost".into();
    assert!(s.commit(true));
    let refused = std::mem::take(&mut s.refused);
    assert!(refused.len() == 1 && refused[0].contains("at its function"), "{refused:?}");
    assert_eq!(s.prj.project.pages, before.pages);
    // Moving it is fine.
    s.prj.test_edit().pages[1].symbols[0].pos.x += 20.0;
    assert!(s.commit(true) && s.refused.is_empty());
}

#[test]
fn a_placement_of_a_protected_device_can_be_deleted_and_its_function_not() {
    use openecraft_core::engine::Origin;
    let mut s = placed_thrice();
    let device = s.prj.device_id("-K1").unwrap();
    s.edit(Origin::Editor, openecraft_core::model::protection::SET_PROTECTION, |p| p.protection.devices.insert(device, Default::default()));
    s.edit_typed(Origin::Editor, "delete", |p| Ok(vec![TypedOp::delete(p, 300).unwrap()])).unwrap();
    assert!(s.edit_typed(Origin::Editor, "delete", |p| Ok(vec![TypedOp::delete(p, 100).unwrap()])).is_err());
    assert_eq!(links(&s).len(), 2);
}

/// A project folder on a file system of its own (the browser's private one, here in memory),
/// folded at every commit.
fn folder_on(fs: &openecraft_core::fsys::Fs) -> (Session, std::path::PathBuf) {
    let manifest = std::path::PathBuf::from("/projects/plant/plant.oecproj");
    ProjectFolderStore::create_in(fs, &manifest, &demo_project()).unwrap();
    let loaded = ProjectFolderStore::open_in(fs, &manifest).unwrap().load().unwrap();
    let mut s = Session::new(Project::default(), None);
    s.replace_in(Some(fs.clone()), loaded.project, Some(manifest.display().to_string()), None);
    s.set_fold_times(FoldTimes { idle: std::time::Duration::ZERO, longest: std::time::Duration::ZERO });
    (s, manifest)
}

fn name_on(fs: &openecraft_core::fsys::Fs, manifest: &std::path::Path) -> String {
    ProjectFolderStore::open_in(fs, manifest).unwrap().load().unwrap().project.info.name
}

#[test]
fn a_project_folder_on_another_file_system_is_saved_per_operation_there() {
    let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    assert!(s.saves_per_operation() && !s.dirty());
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    assert!(!s.dirty() && !s.awaiting_disk(), "a write in memory is done when it returns");
    assert_eq!(name_on(&fs, &manifest), "Changed");
    assert!(s.take_save_error().is_none());
    assert!(!std::path::Path::new("/projects/plant").exists(), "nothing on the computer's disk");
    // The next project without a file system of its own is on the computer's disk again.
    s.replace(demo_project(), None, None);
    assert!(!s.saves_per_operation());
}

/// Nothing waits on a file system of its own (a sleep panics in the browser), and its folder gets
/// no daily backup; on the computer's disk the writer waits as before.
#[test]
fn a_folder_on_another_file_system_waits_for_nothing_and_takes_no_backup() {
    let mem = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let fs: openecraft_core::fsys::Fs = mem.clone();
    let (mut s, _manifest) = folder_on(&fs);
    assert_eq!(s.writer.wait, std::time::Duration::ZERO);
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    assert!(!s.dirty());
    assert!(!mem.files().iter().any(|f| f.ends_with("backup.oecz")), "{:?}", mem.files());
    s.replace(demo_project(), None, None);
    assert_eq!(s.writer.wait, openecraft_core::store::history::WAIT);
}

/// The browser's mirror: a write is on the disk once its worker confirmed it. Until then the
/// project shows as not saved, and the frame never waits for the worker.
#[test]
fn a_project_folder_on_the_mirror_is_saved_once_the_worker_confirmed_its_changes() {
    use openecraft_core::fsys::mirror::MirrorFs;
    let mirror = std::sync::Arc::new(MirrorFs::new(1));
    mirror.load(openecraft_core::fsys::FileSystem::id(&*mirror), 0, vec![(std::path::PathBuf::from("/projects"), None)]).unwrap();
    let fs: openecraft_core::fsys::Fs = mirror.clone();
    let (mut s, manifest) = folder_on(&fs);
    let batch = mirror.take();
    mirror.confirm(batch.mirror, batch.last());
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    assert_eq!(name_on(&fs, &manifest), "Changed", "written to the mirror at once");
    assert!(s.dirty() && s.awaiting_disk(), "not on the disk before the worker confirmed it");
    assert!(!s.poll_disk(), "nothing confirmed yet");
    let batch = mirror.take();
    assert!(!batch.changes.is_empty());
    mirror.confirm(batch.mirror, batch.last());
    assert!(s.poll_disk());
    assert!(!s.dirty() && !s.awaiting_disk());
    // An edit after the save waits again; one the worker could not make is an error and stays unsaved.
    s.prj.test_edit().info.name = "Again".into();
    s.commit(true);
    let batch = mirror.take();
    mirror.fail(batch.mirror, batch.first, "QuotaExceededError");
    assert!(!s.folder_failed() && s.poll_disk());
    assert!(s.dirty() && !s.awaiting_disk());
    assert!(s.take_save_error().is_some_and(|e| e.contains("QuotaExceededError")));
    // The file system takes no more: no fold is tried again, and the failure is told once.
    assert!(s.folder_failed() && s.fold_due_in().is_none());
    s.commit(true);
    assert!(!s.fold_committed() && s.dirty() && s.take_save_error().is_none());
}

/// The operation journal of the folder on its file system: each committed step a line, an
/// undo with the command `undo`, and the lines on the mirror durable once the worker confirmed them.
#[test]
fn a_journaled_folder_writes_a_line_per_step_on_its_file_system() {
    use openecraft_core::store::journal;
    let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    s.set_fold_times(FoldTimes::default());
    let _clock = test_clock(&mut s);
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    s.undo();
    s.commit(true);
    let dir = manifest.parent().unwrap();
    let lines: Vec<(u64, String)> = journal::segments(&*fs, dir).unwrap().segments.into_iter().flat_map(|seg| seg.lines).map(|l| (l.seq, l.command)).collect();
    assert_eq!(lines, vec![(1, String::new()), (2, "undo".to_string())]);
    assert_eq!(s.journal_status().map(|st| st.durable), Some(2));
    // A replacement folds what waits, and the numbers go on.
    let loaded = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap();
    s.replace_in(Some(fs.clone()), loaded.project, Some(manifest.display().to_string()), None);
    assert!(journal::segments(&*fs, dir).unwrap().segments.is_empty(), "the folded lines are dropped");
    s.prj.test_edit().info.name = "Again".into();
    s.commit(true);
    assert_eq!(s.journal_status().map(|st| st.durable), Some(3));
}

/// The lines of the journal name the author of the revision lines: the identity set, also
/// one set while the folder is open.
#[test]
fn journal_lines_name_the_identity_of_the_user() {
    use openecraft_core::settings::{self, Levels};
    use openecraft_core::store::journal;
    let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    s.set_fold_times(FoldTimes::default());
    let _clock = test_clock(&mut s);
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    let mut levels = Levels::default();
    settings::set_in(&mut levels.user, settings::IDENTITY, "Ann Smith").unwrap();
    settings::with_levels(levels, || s.follow_author());
    s.prj.test_edit().info.name = "Again".into();
    s.commit(true);
    let authors: Vec<String> = journal::segments(&*fs, manifest.parent().unwrap()).unwrap().segments.into_iter().flat_map(|seg| seg.lines).map(|l| l.author).collect();
    assert_eq!(authors, [default_author(), "Ann Smith".to_string()]);
}

/// A folder another tab of the browser edits is shown, never written.
#[test]
fn a_detached_folder_is_not_written() {
    let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    s.detach_store();
    assert!(!s.saves_per_operation() && s.journal_status().is_none());
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    assert!(s.dirty());
    assert_ne!(name_on(&fs, &manifest), "Changed");
}

/// An undo back to the saved state while the write of the edit is not confirmed yet: the folder
/// holds the edit, so the undo is written too, and the project shows as unsaved until the worker
/// confirmed it.
#[test]
fn an_undo_to_the_saved_state_before_the_worker_confirmed_the_edit_is_written() {
    use openecraft_core::fsys::mirror::MirrorFs;
    let mirror = std::sync::Arc::new(MirrorFs::new(1));
    mirror.load(openecraft_core::fsys::FileSystem::id(&*mirror), 0, vec![(std::path::PathBuf::from("/projects"), None)]).unwrap();
    let fs: openecraft_core::fsys::Fs = mirror.clone();
    let (mut s, manifest) = folder_on(&fs);
    let batch = mirror.take();
    mirror.confirm(batch.mirror, batch.last());
    let before = name_on(&fs, &manifest);
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    assert_eq!(name_on(&fs, &manifest), "Changed");
    s.undo();
    s.commit(true);
    assert_eq!(name_on(&fs, &manifest), before, "the undo is written to the folder");
    assert!(s.dirty() && s.awaiting_disk(), "unsaved until the worker confirmed the undo");
    let batch = mirror.take();
    mirror.confirm(batch.mirror, batch.last());
    assert!(s.poll_disk());
    assert!(!s.dirty() && !s.awaiting_disk());
}

/// A folder of another file system saved as a file elsewhere (a download in the browser): the
/// session leaves that file system, and its journal takes no more steps.
#[test]
fn a_folder_saved_as_a_file_elsewhere_leaves_its_file_system_and_journal() {
    use openecraft_core::store::journal;
    let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    // As App::saved does after a download.
    s.file_name = Some("Plant.oecp".into());
    s.work_on_copy();
    s.mark_saved();
    s.attach_store();
    assert!(!s.saves_per_operation() && !s.on_own_file_system() && s.journal_status().is_none());
    s.prj.test_edit().info.name = "After".into();
    s.commit(true);
    assert!(journal::segments(&*fs, manifest.parent().unwrap()).unwrap().segments.is_empty(), "no line for a step the folder never gets");
    assert_eq!(name_on(&fs, &manifest), "Changed");
}

/// A write to the folder made before the session is told to wait for an earlier mark (the links
/// made on opening a folder copied in): the project counts as saved only once the worker
/// confirmed the later write too.
#[test]
fn an_earlier_mark_awaited_after_a_later_write_keeps_waiting_for_the_later_one() {
    use openecraft_core::fsys::mirror::MirrorFs;
    use openecraft_core::fsys::FileSystem;
    let mirror = std::sync::Arc::new(MirrorFs::new(1));
    mirror.load(FileSystem::id(&*mirror), 0, vec![(std::path::PathBuf::from("/projects"), None)]).unwrap();
    let fs: openecraft_core::fsys::Fs = mirror.clone();
    let (mut s, _manifest) = folder_on(&fs);
    let copied = FileSystem::barrier(&*mirror);
    s.prj.test_edit().info.name = "Linked".into();
    s.commit(true);
    s.await_disk(copied);
    let batch = mirror.take();
    mirror.confirm(batch.mirror, copied);
    s.poll_disk();
    assert!(s.dirty() && s.awaiting_disk(), "the later write is not on the disk yet");
    mirror.confirm(batch.mirror, batch.last());
    assert!(s.poll_disk() && !s.dirty());
}

/// Writes of the folder awaited after the project was marked saved (a copy, a folder opened
/// again) that never reach the disk: the project is unsaved and the failure is told.
#[test]
fn an_awaited_write_that_fails_leaves_the_project_unsaved() {
    use openecraft_core::fsys::mirror::MirrorFs;
    use openecraft_core::fsys::FileSystem;
    let mirror = std::sync::Arc::new(MirrorFs::new(1));
    mirror.load(FileSystem::id(&*mirror), 0, vec![(std::path::PathBuf::from("/projects"), None)]).unwrap();
    let fs: openecraft_core::fsys::Fs = mirror.clone();
    let (mut s, _manifest) = folder_on(&fs);
    s.await_disk(FileSystem::barrier(&*mirror));
    assert!(s.dirty() && s.awaiting_disk());
    let batch = mirror.take();
    mirror.fail(batch.mirror, batch.first, "QuotaExceededError");
    assert!(s.poll_disk());
    assert!(s.dirty() && !s.awaiting_disk(), "the folder lacks the write");
    assert!(s.take_save_error().is_some_and(|e| e.contains("QuotaExceededError")));
}

#[test]
fn a_page_shown_anew_tries_its_damaged_drawing_again() {
    let (dir, manifest, mut s) = drawn_folder("drawn-retry");
    let page = s.prj.pages[1].id;
    let path = manifest.parent().unwrap().join(openecraft_core::storage::graphics::path(page));
    let good = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"{\"shapes\": [").unwrap();
    show(&mut s, [1]);
    assert!(s.prj.pages[1].graphics().is_empty() && s.prj.pages[1].graphics_failed().is_some());
    std::fs::write(&path, good).unwrap();
    show(&mut s, [2, 1]);
    assert_eq!(s.prj.pages[1].graphics().shapes().len(), 1);
    assert!(s.history.committed().pages[1].graphics_failed().is_none(), "an edit of it reaches the committed project");
    assert!(s.stored.as_ref().unwrap().pages[1].graphics_failed().is_none(), "and the folder");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_drawings_an_export_loaded_go_again() {
    let (dir, _manifest, mut s) = drawn_folder("drawn-export");
    s.set_clock(|| 1_000_000);
    show(&mut s, [0]);
    let export = |s: &Session| {
        for _ in 0..3 {
            s.prj.pages.iter().for_each(|pg| pg.with_graphics(|_| ()));
        }
        s.prj.pages.iter().for_each(|pg| { pg.graphics(); });
    };
    export(&s);
    s.keep_shown_drawings();
    assert!(s.prj.pages[0].graphics_if_loaded().is_some(), "the page shown stays");
    assert!(s.prj.pages[1..].iter().all(|pg| pg.graphics_if_loaded().is_none()));
    export(&s);
    s.keep_shown_drawings();
    assert!(s.prj.pages[1].graphics_if_loaded().is_some(), "not again within a minute");
    let _ = std::fs::remove_dir_all(dir);
}

/// A project folder of the file format 8 whose project comes to need the newest one is not
/// written before the user agrees; it stays unsaved, and an undo writes it again.
#[test]
fn a_folder_is_raised_to_the_newest_format_only_once_agreed() {
    use openecraft_core::model::{SymbolInst, DATED_FORMAT, FORMAT};
    let dir = std::env::temp_dir().join(format!("openecraft-session-raise-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = dir.join("plant").join("plant.oecproj");
    ProjectFolderStore::create(&manifest, &Project::default()).unwrap();
    let on_disk = || layout::format_on_disk(&openecraft_core::fsys::Native, &manifest);
    assert_eq!(on_disk(), Some(FORMAT));
    let mut s = open_folder(&manifest);
    // A main function keeps the other one auxiliary.
    let raise = |s: &mut Session| {
        s.prj.test_edit().pages[0].symbols.extend([false, true].map(|auxiliary| SymbolInst { id: 900_001 + u64::from(auxiliary), sym: "coil".into(), tag: "-K1".into(), auxiliary, ..Default::default() }));
        s.commit(true);
    };
    raise(&mut s);
    assert!(s.dirty() && s.take_raise());
    assert_eq!((on_disk(), s.raised_from(), s.fold_due_in()), (Some(FORMAT), Some(FORMAT), None));
    // After Cancel another edit does not ask again, Save does.
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    assert!(s.dirty() && !s.take_raise());
    s.fold_now();
    assert!(s.dirty() && s.take_raise());
    // Without what needs the format the folder is written as before.
    s.undo();
    s.undo();
    s.commit(true);
    assert!(!s.dirty() && !s.take_raise());
    assert_eq!(on_disk(), Some(FORMAT));
    raise(&mut s);
    assert!(s.dirty() && s.take_raise());
    s.agree_raise();
    s.fold_now();
    assert!(!s.dirty());
    assert_eq!((on_disk(), s.raised_from()), (Some(DATED_FORMAT), None));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Changes that wait for the newest file format and were discarded are not replayed on the next
/// open, nor those of an ended run of this client; those of another client are.
#[test]
fn discarded_changes_that_wait_for_the_newest_format_do_not_come_back() {
    use openecraft_core::model::{SymbolInst, FORMAT};
    let dir = std::env::temp_dir().join(format!("openecraft-session-discard-raise-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = dir.join("plant").join("plant.oecproj");
    ProjectFolderStore::create(&manifest, &Project::default()).unwrap();
    let killed = || {
        let mut s = open_folder(&manifest);
        s.prj.test_edit().pages[0].symbols.extend([false, true].map(|auxiliary| SymbolInst { id: 900_001 + u64::from(auxiliary), sym: "coil".into(), tag: "-K1".into(), auxiliary, ..Default::default() }));
        s.commit(true);
        assert!(s.dirty() && s.raise.held);
        kill(s);
    };
    let discarded = || {
        let mut s = open_folder(&manifest);
        assert_eq!(s.prj.pages[0].symbols.len(), 2, "replayed");
        s.prj.test_edit().info.name = "Discarded".into();
        s.commit(true);
        assert!(s.dirty() && s.raise.held);
        s.discard_unfolded();
    };
    killed();
    discarded();
    assert!(journaled(&manifest).is_empty());
    let mut s = open_folder(&manifest);
    s.commit(true);
    assert!(s.prj.pages[0].symbols.is_empty() && s.prj.info.name != "Discarded" && !s.dirty());
    assert_eq!(layout::format_on_disk(&openecraft_core::fsys::Native, &manifest), Some(FORMAT));
    drop(s);
    // The same lines of another client stay.
    killed();
    let journal = manifest.parent().unwrap().join("journal");
    let segment = std::fs::read_dir(&journal).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).find(|n| n.ends_with(".jsonl")).unwrap();
    std::fs::rename(journal.join(&segment), journal.join(format!("9-{}", segment.split_once('-').unwrap().1))).unwrap();
    discarded();
    assert_eq!(journaled(&manifest).len(), 1);
    let s = open_folder(&manifest);
    assert!(s.prj.pages[0].symbols.len() == 2 && s.prj.info.name != "Discarded");
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn discarded_changes_of_a_failed_fold_do_not_come_back() {
    let (dir, manifest) = project_folder("discard-failed");
    let before = stored_name(&manifest);
    let kept = std::fs::read(&manifest).unwrap();
    let failed = || {
        let mut s = open_folder(&manifest);
        // The manifest cannot be opened: the write fails.
        std::fs::remove_file(&manifest).unwrap();
        s.edit(openecraft_core::engine::Origin::Editor, "rename", |p| p.info.name = "Discarded".into());
        assert!(s.dirty() && s.take_save_error().is_some());
        std::fs::write(&manifest, &kept).unwrap();
        s.discard_unfolded();
        assert!(!s.fold_committed() && s.fold_due_in().is_none(), "not tried again");
        s
    };
    drop(failed());
    assert!(journaled(&manifest).is_empty());
    // The same folder opened again.
    let mut s = failed();
    s.replace(ProjectFolder::open(&manifest).unwrap().load().unwrap().project, Some(manifest.display().to_string()), None);
    assert_eq!(s.prj.info.name, before);
    assert!(journaled(&manifest).is_empty() && stored_name(&manifest) == before);
    drop(s);
    // The user goes on after all: the next edit keeps them.
    let mut s = failed();
    rename_page(&mut s, 0, "Kept");
    assert!(!s.dirty());
    drop(s);
    assert_eq!((stored_name(&manifest).as_str(), stored_page_name(&manifest, 0).as_str()), ("Discarded", "Kept"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Roadmap 2.43: a library symbol edited in the session fits its placed symbols at the commit, so a pin removed
/// and added again gets a new connection point, not the dropped one with its values; undo takes both back.
#[test]
fn a_library_symbol_edit_fits_the_connection_points_of_its_placed_symbols() {
    use openecraft_core::engine::{FieldValue, TypedOp};
    use openecraft_core::model::SymbolInst;
    use openecraft_core::symlib::{UserPin, UserSymbol};
    let symbol = |labels: &[&str]| UserSymbol {
        key: "user:box".into(),
        name: "Box".into(),
        pins: labels.iter().enumerate().map(|(i, l)| UserPin { pos: openecraft_core::geom::p(0.0, i as f32 * 4.0), label: l.to_string(), internal: false }).collect(),
        ..Default::default()
    };
    let mut prj = Project::default();
    prj.symbols.push(symbol(&["1", "2", "3"]));
    let mut placed = SymbolInst { id: 10, sym: "user:box".into(), pins: vec!["1".into(), "2".into(), "3".into()], ..Default::default() };
    placed.set_point_value(2, "direction", "out").unwrap();
    prj.pages[0].symbols.push(placed);
    let mut s = Session::new(prj, None);
    let edit = |s: &mut Session, labels: &[&str]| {
        let mut symbols = s.prj.symbols.clone();
        symbols[0] = symbol(labels);
        let op = TypedOp::set_field(FieldValue::symbols(s.prj.symbols.clone()), FieldValue::symbols(symbols));
        s.apply_ops(vec![Op::Typed(op)]).unwrap();
        s.commit(true);
    };
    edit(&mut s, &["1", "2"]);
    let placed = &s.prj.pages[0].symbols[0];
    assert_eq!((placed.pins.len(), placed.point_max, placed.point_values.len()), (2, 3, 0), "the third point is dropped with its value");
    edit(&mut s, &["1", "2", "3"]);
    let placed = &s.prj.pages[0].symbols[0];
    assert_eq!((placed.pins.len(), placed.point_id(2), placed.point_values.len()), (3, 4, 0), "a new point");
    s.undo();
    s.undo();
    let placed = &s.prj.pages[0].symbols[0];
    assert_eq!((placed.point_id(2), placed.point_max, placed.point_values.len()), (3, 0, 1));
}

/// Roadmap 4.11: a direct edit of the editor is checked against the rights as a command is, and taken back with its
/// reason when the right is missing.
#[test]
fn a_direct_edit_without_the_right_is_taken_back() {
    use openecraft_core::collab::{ProjectRight, Rights};
    let mut s = Session::new(demo_project(), None);
    let before = s.prj.project.clone();
    s.rights = Rights { project: Some([ProjectRight::View, ProjectRight::EditProject].into()), functions: None };
    s.prj.test_edit().pages[0].description = "changed".into();
    s.commit(true);
    assert_eq!(s.prj.project, before, "a page needs edit_pages");
    assert_eq!(s.refused.len(), 1);
    assert_eq!(openecraft_core::error_kind::kind_of(&s.refused[0]), openecraft_core::error_kind::ErrorKind::Refused);
    s.rights = Rights { project: Some([ProjectRight::EditPages].into()), functions: None };
    s.prj.test_edit().pages[0].description = "changed".into();
    s.commit(true);
    assert_eq!(s.prj.pages[0].description, "changed");
}

/// A check that finds every page whose name ends in 9.
struct PageNines;

impl openecraft_api::Plugin for PageNines {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "page_nines".into(), name: openecraft_api::Text::Borrowed("Nines"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        reg.check("page_nines", "Nines", |prj, _| {
            let found = prj.pages.iter().enumerate().filter(|(_, pg)| pg.name.ends_with('9'));
            Ok(found.map(|(i, pg)| Issue::plain(openecraft_core::issue::Severity::Error, format!("{} ends in 9", pg.name), Some((i, pg.id)))).collect())
        });
        Ok(())
    }
}

#[test]
fn a_commit_that_makes_a_message_set_to_prevent_is_taken_back_with_the_page() {
    use openecraft_core::model::checks::CheckType;
    let mut plugins = Plugins::default();
    plugins.add(&PageNines, openecraft_api::Origin::BuiltIn).unwrap();
    let mut prj = demo_project();
    prj.check_settings.set_check_type("page_nines", Some(CheckType::Prevent));
    let mut s = Session::new(prj, None);
    s.refresh_analysis(&plugins);
    let before = s.prj.pages[1].clone();
    s.prj.test_edit().pages[1].name.push('9');
    assert!(s.commit(true));
    assert_eq!(s.prj.pages[1], before);
    let refused = std::mem::take(&mut s.refused);
    assert!(refused.len() == 1 && refused[0].contains(&format!("page {}9", before.name)), "{refused:?}");
    assert!(!s.history.can_undo(), "no step was made");
    s.prj.test_edit().pages[1].name.push('X');
    assert!(s.commit(true) && s.refused.is_empty() && s.history.can_undo());
}

/// Roadmap 4.11: locking pages in the Revisions pane and the look of the revision marker, an open gesture committed
/// without a name, need the right to release.
#[test]
fn page_locks_and_the_marker_look_need_the_right_to_release() {
    use openecraft_core::collab::{ProjectRole, Rights};
    let mut s = Session::new(demo_project(), None);
    let before = s.prj.project.clone();
    s.rights = Rights::of_role(ProjectRole::Editor);
    s.prj.test_edit().pages[0].locked = !before.pages[0].locked;
    s.commit_as(true, "lock_page");
    assert_eq!((&s.prj.project, s.refused.len()), (&before, 1));
    s.prj.test_edit().revision_marking.marker.size = 5.0;
    s.commit(true);
    assert_eq!((&s.prj.project, s.refused.len()), (&before, 2));
    s.rights = Rights::of_role(ProjectRole::Manager);
    s.prj.test_edit().revision_marking.marker.size = 5.0;
    s.commit(true);
    assert_eq!((s.prj.revision_marking.marker.size, s.refused.len()), (5.0, 2));
}

/// Roadmap 4.11: a direct edit named like a command needs the right per function of the command.
#[test]
fn a_direct_edit_needs_the_right_per_function_of_its_command() {
    use openecraft_core::collab::Rights;
    let mut s = Session::new(demo_project(), None);
    let before = s.prj.project.clone();
    s.rights = Rights { project: None, functions: Some(Default::default()) };
    s.prj.test_edit().info.name = "changed".into();
    s.commit_as(true, "import_symbols");
    assert_eq!((&s.prj.project, s.refused.len()), (&before, 1));
    s.prj.test_edit().info.name = "changed".into();
    s.commit_as(true, "set_project_info");
    assert_eq!((s.prj.info.name.as_str(), s.refused.len()), ("changed", 1));
}

/// A language chosen with no edit of the project computes the block values again (review of #1358).
#[test]
fn block_values_follow_a_language_change_without_an_edit() {
    use openecraft_core::properties::{define, set, FormatDef, Group, Object, ObjectClass, PropDef};
    use openecraft_i18n::{with_lang, Lang};
    let user = |key: &str| PropDef { key: key.into(), name: key.into(), class: ObjectClass::Device, group: Group::User, ..Default::default() };
    let mut prj = Project::default();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, PropDef { format: FormatDef { text: "\"X\" & user.code".into(), ..Default::default() }, ..user("user.label") }).unwrap();
    prj.devices.insert("-K1".into(), openecraft_core::model::DeviceData::default());
    let k1 = Object::Device("-K1".into());
    set(&mut prj, &k1, "user.code", "a").unwrap();
    let s = Session::new(prj, None);
    assert_eq!(with_lang(Lang::En, || s.block_value(&k1, "user.label")), "Xa");
    assert_eq!(with_lang(Lang::En, || s.block_value(&k1, "user.label")), "Xa");
    assert_eq!(s.block_values_computed(), 1);
    assert_eq!(with_lang(Lang::De, || s.block_value(&k1, "user.label")), "Xa");
    assert_eq!(s.block_values_computed(), 2);
}

/// A block property that shows a setting of this computer follows a change of the setting with no edit of the
/// project, as the reports do (review of #1371).
#[test]
fn block_values_follow_a_setting_of_this_computer_without_an_edit() {
    use openecraft_core::properties::{define, FormatDef, Group, Object, ObjectClass, PropDef};
    use openecraft_core::settings::{with_levels, Levels, UNDO_STEPS};
    let mut prj = Project::default();
    define(&mut prj, PropDef { key: "user.steps".into(), name: "user.steps".into(), class: ObjectClass::Device, group: Group::User, format: FormatDef { text: "project.undo_steps".into(), ..Default::default() }, ..Default::default() }).unwrap();
    prj.devices.insert("-K1".into(), openecraft_core::model::DeviceData::default());
    let k1 = Object::Device("-K1".into());
    let s = Session::new(prj, None);
    let with = |steps: &str| with_levels(Levels { user: [(UNDO_STEPS.to_string(), steps.to_string())].into(), ..Default::default() }, || s.values().get(&k1, "user.steps"));
    assert_eq!(with("4321"), "4321");
    assert_eq!(with("4321"), "4321");
    assert_eq!(s.block_values_computed(), 1);
    assert_eq!(with("4322"), "4322");
    assert_eq!(s.block_values_computed(), 2);
}

/// Block values follow edits, undo and redo of the session, and an edit computes
/// again only those whose reads changed.
#[test]
fn block_values_follow_edits_undo_and_redo_and_only_changed_ones_are_computed() {
    use openecraft_core::properties::{define, set, FormatDef, Group, Object, ObjectClass, PropDef};
    let user = |key: &str| PropDef { key: key.into(), name: key.into(), class: ObjectClass::Device, group: Group::User, ..Default::default() };
    let mut prj = Project::default();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, PropDef { format: FormatDef { text: "\"X\" & user.code".into(), ..Default::default() }, ..user("user.label") }).unwrap();
    for tag in ["-K1", "-K2"] {
        prj.devices.insert(tag.into(), openecraft_core::model::DeviceData::default());
        set(&mut prj, &Object::Device(tag.into()), "user.code", "a").unwrap();
    }
    let (k1, k2) = (Object::Device("-K1".into()), Object::Device("-K2".into()));
    let mut s = Session::new(prj, None);
    assert_eq!((s.block_value(&k1, "user.label"), s.block_value(&k2, "user.label")), ("Xa".into(), "Xa".into()));
    assert_eq!(s.block_values_computed(), 2);

    s.edit(openecraft_core::engine::Origin::default(), "set_property", |p| set(p, &Object::Device("-K1".into()), "user.code", "b").unwrap());
    assert_eq!((s.block_value(&k1, "user.label"), s.block_value(&k2, "user.label")), ("Xb".into(), "Xa".into()));
    assert_eq!(s.block_values_computed(), 3);
    s.undo();
    assert_eq!(s.block_value(&k1, "user.label"), "Xa");
    s.redo();
    assert_eq!(s.block_value(&k1, "user.label"), "Xb");
    assert_eq!(s.block_value(&k2, "user.label"), "Xa");
    assert_eq!(s.block_values_computed(), 5);
}

/// Roadmap 2.7 PR 7b: what the front ends read through the session (the properties pane, the tables pane) equals
/// `properties::get` on the demo and every example with block properties added, after edits, undo, redo and a change
/// of the language, which computes the block properties again.
#[test]
fn values_read_through_the_session_equal_a_full_computation_on_the_demo_and_the_examples() {
    use openecraft_core::properties::{self, define, keys_of, set, FormatDef, Group, Object, ObjectClass, PropDef};
    use openecraft_core::tables::{self, TableKind};
    let user = |key: &str, class| PropDef { key: key.into(), name: key.into(), class, group: Group::User, ..Default::default() };
    let block = |key: &str, class, text: &str| PropDef { format: FormatDef { text: text.into(), ..Default::default() }, ..user(key, class) };
    let projects = std::iter::once(demo_project()).chain(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.build)()));
    for mut prj in projects {
        define(&mut prj, user("user.code", ObjectClass::Device)).unwrap();
        define(&mut prj, user("user.prefix", ObjectClass::Project)).unwrap();
        define(&mut prj, block("user.label", ObjectClass::Device, "project.user.prefix & \"-\" & user.code")).unwrap();
        define(&mut prj, block("user.f_label", ObjectClass::Function, "\"F:\" & device.user.code")).unwrap();
        let mut objects = vec![Object::Project];
        objects.extend(prj.pages.iter().take(20).map(|p| Object::Page(p.id)));
        objects.extend(prj.all_tags().into_iter().take(30).map(Object::Device));
        objects.extend(prj.pages.iter().flat_map(|p| p.symbols.iter()).filter(|s| !s.is_placement()).take(30).map(|s| Object::Function(s.id)));
        objects.extend(prj.cables.iter().take(10).map(|c| Object::Cable(c.tag.clone())));
        let Some(first) = prj.all_tags().into_iter().next() else { continue };
        let first = Object::Device(first);
        let s = std::cell::RefCell::new(Session::new(prj, None));
        let same = |what: &str| {
            let s = s.borrow();
            let values = s.values();
            for obj in objects.iter().filter(|o| o.exists(&s.prj)) {
                for (k, _) in keys_of(&s.prj, obj, false, false) {
                    assert_eq!(values.get(obj, &k), properties::get(&s.prj, obj, &k), "{what}: {obj:?} {k}");
                    assert_eq!(values.display(obj, &k), properties::display(&s.prj, obj, &k), "{what}: {obj:?} {k}");
                }
            }
            let (nl, open) = (&s.analysis.netlist, &s.analysis.open);
            for kind in [TableKind::Devices, TableKind::Cables] {
                assert_eq!(tables::rows_with(&s.prj, &|o, k| values.get(o, k), nl, open, kind, &Default::default()), tables::rows_in(&s.prj, nl, open, kind, &Default::default()), "{what}: {kind:?}");
            }
        };
        same("opened");
        let edit = |key: &str, obj: &Object, value: &str| {
            let (obj, key, value) = (obj.clone(), key.to_string(), value.to_string());
            s.borrow_mut().edit(openecraft_core::engine::Origin::default(), "set_property", move |p| set(p, &obj, &key, &value).unwrap());
        };
        edit("user.code", &first, "c1");
        same("device edited");
        edit("user.prefix", &Object::Project, "P");
        same("project edited");
        s.borrow_mut().undo();
        same("undone");
        s.borrow_mut().redo();
        same("redone");
        let computed = s.borrow().block_values_computed();
        openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || same("in German"));
        assert!(s.borrow().block_values_computed() > computed, "a change of the language computes the block properties again");
    }
}
