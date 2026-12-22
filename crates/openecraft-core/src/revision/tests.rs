use super::*;
use crate::sample::demo_project;

#[test]
fn changes_since_the_last_revision() {
    let mut prj = demo_project();
    assert!(pending(&prj).is_empty(), "no revision yet");
    create(&mut prj, "A", "2026-10-20", "NS", "first release", true);
    assert_eq!(prj.info.revision, "A");
    assert!(prj.pages.iter().all(|p| p.locked));
    assert!(pending(&prj).is_empty());

    // Unlock, then change a symbol, delete a wire, add a text, add a page.
    for pg in &mut prj.pages {
        pg.locked = false;
    }
    assert!(pending(&prj).is_empty(), "locking alone is no change");
    let pg = &mut prj.pages[1];
    pg.symbols[0].function_text = "changed".into();
    let removed = pg.wires.remove(0).id;
    pg.texts.push(crate::model::TextItem { id: 9999, text: "note".into(), ..Default::default() });
    prj.pages.push(Page::new(10_000, "9", "new page", crate::model::PageKind::Schematic));
    let changes = pending(&prj);
    let page1 = changes.iter().find(|c| c.page == Some(1)).unwrap();
    let kinds: Vec<(ChangeKind, &str)> = page1.changes.iter().map(|c| (c.kind, c.what)).collect();
    assert!(kinds.contains(&(ChangeKind::Modified, "Symbol")));
    assert!(kinds.contains(&(ChangeKind::Added, "Text")));
    assert!(page1.changes.iter().any(|c| c.kind == ChangeKind::Removed && c.id == removed));
    assert!(changes.iter().any(|c| c.name == "9" && c.changes[0].what == "Page"));
    assert_eq!(overview(&prj).len(), changes.iter().map(|c| c.changes.len()).sum::<usize>());

    // A deleted page is reported as removed.
    prj.pages.remove(3);
    assert!(pending(&prj).iter().any(|c| c.page.is_none() && c.changes[0].kind == ChangeKind::Removed));
}

#[test]
fn revision_names_count_up() {
    let mut prj = Project::default();
    assert_eq!(next_name(&prj), "A");
    for (last, next) in [("A", "B"), ("Z", "ZA"), ("01", "02"), ("9", "10"), ("B1", "B1A")] {
        prj.revisions = vec![Revision { name: last.into(), ..Default::default() }];
        assert_eq!(next_name(&prj), next, "after {last}");
    }
}

#[test]
fn snapshots_are_shared_and_serialized_as_pages() {
    let mut prj = demo_project();
    create(&mut prj, "A", "", "", "", false);
    let copy = prj.clone();
    assert!(Arc::ptr_eq(&copy.revisions[0].pages.0, &prj.revisions[0].pages.0));
    assert_eq!(copy, prj);
    let json = serde_json::to_string(&prj).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back.revisions[0].pages.0.len(), prj.pages.len());
    assert_eq!(back, prj);
}

#[test]
fn releasing_without_workflow_keeps_the_project() {
    let mut prj = demo_project();
    create(&mut prj, "A", "2026-10-23", "anna", "", false);
    assert_eq!(status(&prj, 0), Status::Released);
    assert!(!prj.revisions[0].project.is_default());
    assert!(open_revision(&prj).is_none());
    // Files of older versions: revisions without state are released.
    let old: Revision = serde_json::from_str(r#"{"name": "X"}"#).unwrap();
    assert_eq!(old.state, State::Released);
}

#[test]
fn approval_workflow() {
    let mut prj = demo_project();
    create(&mut prj, "A", "", "", "", false);
    prj.workflow = Workflow { approvers: vec!["Anna".into(), "Ben".into(), "Cleo".into()], required: 2 };
    assert_eq!(prj.workflow.needed(), 2);

    prj.pages[1].description = "changed".into();
    create(&mut prj, "B", "2026-10-23", "dev", "motor changed", true);
    let i = 1;
    assert_eq!(status(&prj, i), Status::Draft);
    assert_eq!(next_name(&prj), "B", "marks show the revision being prepared");
    assert_eq!(prj.info.revision, "A");
    assert_eq!(pending(&prj).len(), 1, "changes since the released revision");
    assert!(decide(&mut prj, i, "anna", "", true, "").is_err(), "not in review");
    assert!(release(&mut prj, i, true).is_err());

    submit(&mut prj, i).unwrap();
    assert_eq!(status(&prj, i), Status::InReview);
    assert!(decide(&mut prj, i, "mallory", "", true, "").is_err());
    decide(&mut prj, i, "anna", "2026-10-24", true, "").unwrap();
    assert_eq!(status(&prj, i), Status::InReview);
    decide(&mut prj, i, "Ben", "2026-10-24", false, "wrong fuse").unwrap();
    assert_eq!(status(&prj, i), Status::Rejected);
    // Ben changes his mind: one decision per user.
    decide(&mut prj, i, "ben", "2026-10-25", true, "").unwrap();
    assert_eq!(decisions(&prj, i).len(), 2);
    assert_eq!(status(&prj, i), Status::Approved);

    // Changed after the approval: release refused, submit again voids the approvals.
    prj.pages[1].description = "changed again".into();
    assert!(release(&mut prj, i, true).is_err());
    submit(&mut prj, i).unwrap();
    assert_eq!(prj.revisions[i].round, 2);
    assert!(decisions(&prj, i).is_empty());
    decide(&mut prj, i, "cleo", "", true, "").unwrap();
    decide(&mut prj, i, "anna", "", true, "").unwrap();
    release(&mut prj, i, true).unwrap();
    assert_eq!(status(&prj, i), Status::Released);
    assert_eq!(prj.info.revision, "B");
    assert!(prj.pages.iter().all(|p| p.locked));
    assert!(prj.revisions.iter().all(|r| !r.project.is_default()));
    assert!(pending(&prj).is_empty());
    assert_eq!(next_name(&prj), "C");
}

#[test]
fn withdraw_and_discard() {
    let mut prj = demo_project();
    prj.workflow.approvers = vec!["anna".into()];
    create(&mut prj, "A", "", "", "", false);
    submit(&mut prj, 0).unwrap();
    withdraw(&mut prj, 0);
    assert_eq!(status(&prj, 0), Status::Draft);
    discard(&mut prj, 0);
    assert!(prj.revisions.is_empty());
}

#[test]
fn changed_items_list_their_changed_properties() {
    let old = crate::sample::demo_project().pages;
    let mut new = old.clone();
    let pi = new.iter().position(|p| p.symbols.iter().any(|s| !s.tag.is_empty()) && !p.wires.is_empty()).unwrap();
    let si = new[pi].symbols.iter().position(|s| !s.tag.is_empty()).unwrap();
    let old_tag = new[pi].symbols[si].tag.clone();
    new[pi].symbols[si].tag = "-K99".into();
    new[pi].symbols[si].pos.x += 8.0;
    new[pi].wires[0].color = "VT".into();
    new[pi].description = "Changed page".into();
    let changes = compare(&old, &new);
    let pc = changes.iter().find(|c| c.page == Some(pi)).unwrap();
    let sym = pc.changes.iter().find(|c| c.what == "Symbol").unwrap();
    let fields: Vec<&str> = sym.details.iter().map(|d| d.field).collect();
    assert_eq!(fields, ["Device tag", "Position"]);
    assert_eq!((sym.details[0].old.as_str(), sym.details[0].new.as_str()), (old_tag.as_str(), "-K99"));
    assert!(sym.details_text().starts_with(&format!("Device tag: {old_tag} › -K99")));
    let wire = pc.changes.iter().find(|c| c.what == "Wire").unwrap();
    assert_eq!(wire.details[0].field, "Colour");
    assert_eq!(wire.details[0].new, "VT");
    let page = pc.changes.iter().find(|c| c.what == "Page").unwrap();
    assert_eq!(page.details[0].field, "Description");
}

#[test]
fn all_page_content_counts_as_a_change() {
    let mut prj = demo_project();
    create(&mut prj, "A", "", "", "", false);
    let old = prj.pages.clone();
    let pg = &mut prj.pages[1];
    pg.graphics_mut().dimensions_mut().push(crate::model::Dimension { id: 900_001, ..Default::default() });
    pg.cable_defs.push(crate::model::CableDef { id: 900_002, cable: "-W9".into(), ..Default::default() });
    pg.conn_defs.push(crate::model::ConnDef { id: 900_003, ..Default::default() });
    pg.values.insert("page.drawing_number".into(), "D-17".into());
    let changes = compare(&old, &prj.pages);
    let whats: Vec<&str> = changes.iter().flat_map(|pc| pc.changes.iter().map(|c| c.what)).collect();
    for what in ["Dimension", "Cable definition", "Connection definition point", "Page"] {
        assert!(whats.contains(&what), "{what}: {whats:?}");
    }
    let page = changes[0].changes.iter().find(|c| c.what == "Page").unwrap();
    assert_eq!(page.details.iter().map(|d| d.field).collect::<Vec<_>>(), ["Page properties"]);
}

#[test]
fn a_region_value_change_is_a_change_of_the_page() {
    let mut prj = demo_project();
    create(&mut prj, "A", "", "", "", false);
    prj.pages[1].regions.push(crate::model::region::Region { id: 900_010, ..Default::default() });
    let old = prj.pages.clone();
    prj.pages[1].regions[0].values.insert("user.zone".into(), "Z2".into());
    let changes = compare(&old, &prj.pages);
    let region = changes[0].changes.iter().find(|c| c.what == "Region").unwrap();
    assert_eq!((region.id, region.kind), (900_010, ChangeKind::Modified));
    assert!(!changes[0].changes.iter().any(|c| c.what == "Page"));
}

#[test]
fn changes_after_the_approval_need_a_new_submission() {
    let mut prj = demo_project();
    create(&mut prj, "A", "", "", "", false);
    prj.workflow = Workflow { approvers: vec!["Anna".into()], required: 1 };
    prj.pages[1].description = "changed".into();
    create(&mut prj, "B", "", "", "", false);
    submit(&mut prj, 1).unwrap();
    decide(&mut prj, 1, "Anna", "", true, "").unwrap();
    prj.pages[1].graphics_mut().dimensions_mut().push(crate::model::Dimension { id: 900_001, ..Default::default() });
    assert!(release(&mut prj, 1, false).is_err());
    submit(&mut prj, 1).unwrap();
    decide(&mut prj, 1, "Anna", "", true, "").unwrap();
    release(&mut prj, 1, true).unwrap();
}

#[test]
fn a_new_level_of_a_terminal_is_a_change() {
    let o = SymbolInst { sym: "term".into(), tag: "-X1".into(), label: "1".into(), ..Default::default() };
    let n = SymbolInst { level: Some(2), ..o.clone() };
    let d = symbol_details(&o, &n);
    assert_eq!(d.iter().map(|d| (d.field, d.old.as_str(), d.new.as_str())).collect::<Vec<_>>(), [("Terminal level", "", "2")]);
}

#[test]
fn a_level_that_did_not_fit_is_no_change_of_level() {
    // 255 is what a level that did not fit is held as; it counts as no level.
    let o = SymbolInst { sym: "term".into(), tag: "-X1".into(), label: "1".into(), ..Default::default() };
    let n = SymbolInst { level: Some(255), ..o.clone() };
    let d = symbol_details(&o, &n);
    assert!(!d.iter().any(|d| d.field == "Terminal level" || d.new.contains("255")), "{:?}", d.iter().map(|d| (d.field, d.new.clone())).collect::<Vec<_>>());
}

fn released_demo() -> Project {
    let mut prj = demo_project();
    create(&mut prj, "A", "2026-10-01", "T. Tester", "First release", true);
    prj
}

#[test]
fn a_changed_reference_drawing_is_named_as_a_change_of_the_page() {
    let mut prj = released_demo();
    let id = prj.new_id();
    prj.pages[1].graphics_mut().ref_drawings_mut().push(crate::model::RefDrawing { id, name: "xref".into(), ..Default::default() });
    let changes = pending(&prj);
    let page = changes.iter().find(|pc| pc.page_id == prj.pages[1].id).expect("the page is changed");
    let details: Vec<&str> = page.changes.iter().filter(|c| c.what == "Page").flat_map(|c| c.details.iter().map(|d| d.field)).collect();
    assert_eq!(details, ["Reference drawings"]);
}

#[test]
fn the_next_revision_keeps_the_released_pages_and_unlocks_only_the_named_ones() {
    let mut prj = released_demo();
    let id = prj.pages[1].id;
    let name = start_next(&mut prj, &[id], "2026-11-01", "T. Tester").unwrap();
    assert_eq!(name, "B");
    assert_eq!(prj.revisions.len(), 2);
    assert_eq!((prj.revisions[1].state, prj.revisions[1].date.as_str()), (State::Draft, "2026-11-01"));
    assert_eq!(open_revision(&prj), Some(1));
    assert_eq!(prj.info.revision, "A");
    assert!(prj.pages.iter().all(|p| p.locked == (p.id != id)));
    assert!(pending(&prj).is_empty());
    // The draft takes the next edit too.
    let other = prj.pages[2].id;
    assert_eq!(start_next(&mut prj, &[other], "", "").unwrap(), "B");
    assert_eq!(prj.revisions.len(), 2);
    assert_eq!(prj.pages.iter().filter(|p| !p.locked).count(), 2);
}

#[test]
fn a_page_the_last_release_does_not_hold_is_added_to_it() {
    let mut prj = released_demo();
    let mut page = prj.pages[0].clone();
    page.id = prj.new_id();
    page.name = "99".into();
    page.locked = true;
    prj.pages.push(page.clone());
    start_next(&mut prj, &[page.id], "", "").unwrap();
    assert!(prj.revisions[0].pages.0.iter().any(|p| p.id == page.id && p.locked));
    assert!(pending(&prj).is_empty());
}

#[test]
fn pages_locked_without_a_release_are_released_as_a_revision_first() {
    let mut prj = demo_project();
    prj.pages.iter_mut().for_each(|p| p.locked = true);
    let id = prj.pages[0].id;
    assert_eq!(start_next(&mut prj, &[id], "2026-11-01", "T. Tester").unwrap(), "B");
    assert_eq!(prj.revisions.iter().map(|r| (r.name.as_str(), r.state)).collect::<Vec<_>>(), [("A", State::Released), ("B", State::Draft)]);
    assert_eq!((prj.info.revision.as_str(), prj.revisions[0].project.is_default(), prj.revisions[1].project.is_default()), ("A", false, true));
    assert!(prj.revisions[0].pages.0.iter().all(|p| p.locked));
}

#[test]
fn a_revision_in_review_or_a_subproject_stops_it() {
    let mut prj = released_demo();
    let id = prj.pages[0].id;
    prj.workflow.approvers = vec!["M. Weber".into()];
    start_next(&mut prj, &[id], "", "").unwrap();
    submit(&mut prj, 1).unwrap();
    let before = prj.clone();
    let other = prj.pages[1].id;
    let e = start_next(&mut prj, &[other], "", "").unwrap_err();
    assert!(e.contains("in review"), "{e}");
    assert_eq!(prj, before);

    let mut prj = released_demo();
    let id = prj.pages[0].id;
    crate::subproject::extract(&mut prj, "sub", "", &[id], "2026-10-02").unwrap();
    let before = prj.clone();
    let e = start_next(&mut prj, &[id], "", "").unwrap_err();
    assert!(e.contains("subproject sub"), "{e}");
    assert_eq!(prj, before);
}

#[test]
fn the_first_revision_is_the_one_of_the_project() {
    let mut prj = demo_project();
    prj.info.revision = "0".into();
    assert_eq!((next_name(&prj), next_for_change(&prj)), ("0".to_string(), "1".to_string()));
    prj.pages.iter_mut().for_each(|p| p.locked = true);
    let id = prj.pages[0].id;
    assert_eq!(start_next(&mut prj, &[id], "", "").unwrap(), "1");
    assert_eq!(prj.revisions.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["0", "1"]);
    assert_eq!(prj.info.revision, "0");
    prj.info.revision = " ".into();
    prj.revisions.clear();
    assert_eq!(next_name(&prj), "A", "a blank revision");
}

#[test]
fn the_name_for_a_change_is_the_one_start_next_gives() {
    // Nothing released yet: A is released first, the change goes into B.
    let mut prj = demo_project();
    prj.pages.iter_mut().for_each(|p| p.locked = true);
    assert_eq!(next_name(&prj), "A");
    assert_eq!(next_for_change(&prj), "B");
    let id = prj.pages[0].id;
    assert_eq!(start_next(&mut prj, &[id], "", "").unwrap(), "B");
    // With a draft open, and after a release.
    assert_eq!(next_for_change(&prj), "B");
    let mut prj = released_demo();
    let id = prj.pages[0].id;
    assert_eq!(next_for_change(&prj), "B");
    assert_eq!(start_next(&mut prj, &[id], "", "").unwrap(), "B");
    assert_eq!(next_for_change(&prj), "B");
}

#[test]
fn a_change_in_the_next_revision_needs_the_yes_and_is_all_or_nothing() {
    use crate::model::released::Refusal;
    let mut prj = released_demo();
    let before = prj.clone();
    let id = prj.pages[1].id;
    let edit = |prj: &mut Project| {
        let refusal = Refusal::of(prj, [id]);
        if !refusal.is_empty() {
            return Err(refusal.refuse());
        }
        prj.info.description = "changed".into();
        Ok(())
    };
    let e = change_in_next_revision(&mut prj, false, "2026-12-01", edit).unwrap_err();
    assert!(e.contains("start_revision"), "{e}");
    assert_eq!(prj, before);
    change_in_next_revision(&mut prj, true, "2026-12-01", edit).unwrap();
    assert_eq!((prj.info.description.as_str(), prj.revisions[1].date.as_str()), ("changed", "2026-12-01"));
    // A later error takes the revision back too.
    let mut prj = before.clone();
    let e = change_in_next_revision(&mut prj, true, "", |prj| {
        let refusal = Refusal::of(prj, [id]);
        if !refusal.is_empty() {
            return Err(refusal.refuse());
        }
        Err::<(), _>("no".to_string())
    })
    .unwrap_err();
    assert_eq!(e, "no");
    assert_eq!(prj, before);
}

#[test]
fn the_override_identity_is_the_author_of_the_next_revision() {
    use crate::model::released::Refusal;
    use crate::settings::{with_levels, Levels, IDENTITY};
    let id = released_demo().pages[1].id;
    let edit = |prj: &mut Project| {
        let refusal = Refusal::of(prj, [id]);
        if !refusal.is_empty() {
            return Err(refusal.refuse());
        }
        prj.info.description = "changed".into();
        Ok(())
    };
    let mut prj = released_demo();
    prj.info.creator = "Creator".into();
    let user = Levels { user: [(IDENTITY.to_string(), "J. Doe".to_string())].into_iter().collect(), ..Levels::default() };
    with_levels(user, || change_in_next_revision(&mut prj, true, "2026-12-01", edit)).unwrap();
    assert_eq!(prj.revisions.last().map(|r| r.author.as_str()), Some("J. Doe"));
    let mut prj = released_demo();
    prj.info.creator = "Creator".into();
    change_in_next_revision(&mut prj, true, "2026-12-01", edit).unwrap();
    assert_eq!(prj.revisions.last().map(|r| r.author.as_str()), Some("Creator"), "without an identity: the creator");
}

#[test]
fn regions_added_moved_and_removed_are_listed_one_by_one() {
    use crate::model::region::Region;
    let square = |x: f32| vec![p(x, 10.0), p(x + 20.0, 10.0), p(x + 20.0, 30.0), p(x, 30.0)];
    let mut old = Project::default();
    old.pages[0].regions = vec![Region { id: 100, name: "Field".into(), polygon: square(10.0), ..Default::default() }, Region { id: 101, polygon: square(60.0), ..Default::default() }];
    let mut new = old.clone();
    new.pages[0].regions[0].polygon = square(20.0);
    new.pages[0].regions.remove(1);
    new.pages[0].regions.push(Region { id: 102, name: "Yard".into(), polygon: square(120.0), ..Default::default() });
    let changes: Vec<(u64, ChangeKind, String)> = compare(&old.pages, &new.pages).into_iter().flat_map(|pc| pc.changes).filter(|c| c.what == "Region").map(|c| (c.id, c.kind, c.label)).collect();
    assert_eq!(changes.len(), 3, "{changes:?}");
    assert!(changes.contains(&(100, ChangeKind::Modified, "Field".into())));
    assert!(changes.iter().any(|c| c.0 == 101 && c.1 == ChangeKind::Removed));
    assert!(changes.contains(&(102, ChangeKind::Added, "Yard".into())));
}

/// Regression (plan 2.20 PR 4): the wire numbers of an older file move onto points in the
/// pages of its revisions and their projects too, with the same IDs: nothing shows as changed,
/// and a revision in review still releases.
#[test]
fn wire_numbers_of_an_older_file_move_in_its_revisions_too() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 10, a: p(0.0, 0.0), b: p(40.0, 0.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 11, a: p(40.0, 0.0), b: p(40.0, 20.0), ..Default::default() });
    prj.fix_next_id();
    create(&mut prj, "A", "", "", "", false);
    prj.workflow = Workflow { approvers: vec!["anna".into()], required: 0 };
    create(&mut prj, "B", "", "", "", false);
    submit(&mut prj, 1).unwrap();
    decide(&mut prj, 1, "anna", "", true, "").unwrap();
    let mut old: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    let mut numbered = 0;
    let mut number = |pgs: &mut serde_json::Value| {
        let wires = pgs[0]["wires"].as_array_mut().unwrap();
        wires[0]["number"] = "5".into();
        (wires[1]["number"], wires[1]["number_fixed"]) = ("W7".into(), true.into());
        numbered += 1;
    };
    number(&mut old["pages"]);
    old["revisions"].as_array_mut().unwrap().iter_mut().for_each(|r| number(&mut r["pages"]));
    number(&mut old["revisions"][0]["project"]["pages"]);
    assert_eq!(numbered, 4);
    let mut prj = Project::from_json(&old.to_string()).unwrap();
    assert_eq!(prj.pages[0].conn_defs.len(), 2);
    assert_eq!(prj.revisions[0].pages.0[0].conn_defs, prj.pages[0].conn_defs);
    assert_eq!(prj.revisions[0].project.0.pages[0].conn_defs, prj.pages[0].conn_defs);
    assert!(pending(&prj).is_empty(), "{:?}", pending(&prj));
    release(&mut prj, 1, false).unwrap();
    // A number changed since is a change of its wire, which is the jump target.
    crate::conndef::set_number(&mut prj, &[(0, 10)], "6", true);
    let rows: Vec<(String, Option<(usize, u64)>)> = overview(&prj).into_iter().map(|r| (r.3, r.4)).collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].1, Some((0, 10)));
}

#[test]
fn a_symbol_made_a_further_placement_says_so() {
    let o = SymbolInst { sym: "sl_cb".into(), tag: "-Q1".into(), ..Default::default() };
    let n = SymbolInst { function: 100, ..o.clone() };
    let d = symbol_details(&o, &n);
    assert_eq!(d.iter().map(|d| (d.field, d.old.as_str(), d.new.as_str())).collect::<Vec<_>>(), [("Further placement of", "", "#100")]);
}

/// A folder whose graphics files cannot be read.
struct Damaged;

impl crate::model::page_graphics::GraphicsSource for Damaged {
    fn load(&self, _page: u64, _hash: &str) -> Result<(crate::model::page_graphics::Drawing, String), String> {
        Err("damaged".into())
    }
}

#[test]
fn a_drawing_that_cannot_be_read_is_not_marked_as_deleted() {
    let mut released = demo_project().pages.remove(0);
    released.graphics_mut().shapes_mut().push(Shape { id: 900_001, ..Default::default() });
    let mut now = released.clone();
    let summary = now.graphics().summary();
    now.put_on_disk(Arc::new(Damaged), "h".into(), summary);
    let changes = compare(std::slice::from_ref(&released), std::slice::from_ref(&now));
    assert!(changes.iter().flat_map(|c| &c.changes).all(|c| c.what != "Graphic"), "{:?}", changes.iter().flat_map(|c| &c.changes).map(|c| (c.what, c.kind)).collect::<Vec<_>>());
    let mut drawn = Drawn::default();
    for _ in 0..2 {
        compare_drawn(std::slice::from_ref(&released), std::slice::from_ref(&now), &mut drawn);
    }
    assert!(drawn.diffs.is_empty(), "nothing is kept of a drawing not read");
}

/// A revision stored by a build without the binding of definition points: the points are no
/// change, and an approved revision can still be released.
#[test]
fn the_binding_of_a_definition_point_is_no_change() {
    let mut prj = demo_project();
    let i = prj.pages.iter().position(|pg| !pg.wires.is_empty()).unwrap();
    let pos = prj.pages[i].wires[0].point_at(0.5);
    prj.pages[i].conn_defs.push(ConnDef { id: 900_020, pos, ..Default::default() });
    create(&mut prj, "A", "", "", "", false);
    prj.workflow = Workflow { approvers: vec!["Anna".into()], required: 1 };
    prj.pages[i].description = "changed".into();
    create(&mut prj, "B", "", "", "", false);
    submit(&mut prj, 1).unwrap();
    decide(&mut prj, 1, "Anna", "", true, "").unwrap();
    let old = prj.pages.clone();
    prj.pages[i].bind_points();
    assert_ne!(prj.pages[i].conn_defs.last().unwrap().line, 0);
    assert!(compare(&old, &prj.pages).is_empty());
    release(&mut prj, 1, false).unwrap();
}

#[test]
fn changes_since_an_older_revision_include_those_since_the_last() {
    let mut prj = demo_project();
    create(&mut prj, "A", "2026-12-18", "ann", "first", false);
    prj.pages[1].symbols[0].function_text = "since A".into();
    create(&mut prj, "B", "2026-12-19", "ann", "second", false);
    prj.pages[2].texts.push(crate::model::TextItem { id: 99_999, text: "since B".into(), ..Default::default() });
    assert_eq!(by_name(&prj, "A"), Some(0));
    assert_eq!(pending(&prj), pending_since(&prj, 1));
    let since_b: Vec<(u64, u64)> = pending_since(&prj, 1).iter().flat_map(|pc| pc.changes.iter().map(|c| (pc.page_id, c.id))).collect();
    let since_a: Vec<(u64, u64)> = pending_since(&prj, 0).iter().flat_map(|pc| pc.changes.iter().map(|c| (pc.page_id, c.id))).collect();
    assert!(since_b.iter().all(|c| since_a.contains(c)), "{since_b:?} in {since_a:?}");
    assert!(since_a.len() > since_b.len());
    assert!(overview_since(&prj, 0).len() > overview(&prj).len());
    assert!(pending_since(&prj, 9).is_empty());
}

#[test]
fn a_release_keeps_the_whole_project() {
    let mut prj = demo_project();
    create(&mut prj, "A", "2026-12-18", "ann", "first", false);
    assert!(prj.baselines.is_empty());
    let r = &prj.revisions[0];
    assert_eq!(*crate::properties::pages_with_rows(&r.project.0), *r.pages.0);
    assert!(r.project.0.revisions.is_empty() && r.project.0.info.revision == "A");
}

#[test]
fn a_checkpoint_takes_no_index_and_locks_nothing() {
    let mut prj = demo_project();
    create(&mut prj, "A", "2026-12-18", "ann", "first", false);
    add_checkpoint(&mut prj, "Before rework", "2026-12-19", "ann", "").unwrap();
    assert_eq!(status(&prj, 1), Status::Checkpoint);
    assert!(prj.pages.iter().all(|p| !p.locked));
    assert_eq!((next_name(&prj), open_revision(&prj), last_released_index(&prj)), ("B".to_string(), None, Some(0)));
    assert!(add_checkpoint(&mut prj, "A", "", "", "").is_err() && add_checkpoint(&mut prj, " ", "", "", "").is_err());
    // Changes since a checkpoint are listed like those since a revision; it can be discarded.
    prj.pages[0].description = "changed".into();
    assert!(!pending_since(&prj, 1).is_empty());
    assert_eq!(crate::compare::kept_project(&prj, 1).unwrap().pages[0].description, prj.revisions[0].project.0.pages[0].description);
    create(&mut prj, "B", "2026-12-20", "ann", "second", false);
    assert_eq!((next_name(&prj), last_released_index(&prj)), ("C".to_string(), Some(2)));
    discard(&mut prj, 1);
    assert_eq!(prj.revisions.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    // Without a revision a checkpoint leaves the first index to the first revision.
    let mut fresh = demo_project();
    add_checkpoint(&mut fresh, "Start", "", "", "").unwrap();
    assert_eq!((next_name(&fresh), next_for_change(&fresh)), (first_name(&fresh), successor(&first_name(&fresh))));
}

#[test]
fn the_changes_are_marked_since_the_chosen_revision_or_the_last_released_one() {
    let mut prj = crate::sample::demo_project();
    assert_eq!(marked_index(&prj), None);
    create(&mut prj, "A", "2026-12-18", "ann", "first", false);
    create(&mut prj, "B", "2026-12-19", "ann", "second", false);
    assert_eq!(marked_index(&prj), Some(1));
    prj.revision_marking.since = "A".into();
    assert_eq!(marked_index(&prj), Some(0));
    // A name no revision has: the last released one.
    prj.revision_marking.since = "Q".into();
    assert_eq!(marked_index(&prj), Some(1));
}

/// The demo with the numbering scheme of the revision index `elements`, named `AKS`, chosen.
fn with_index_scheme(elements: Vec<crate::model::revision_index::Element>) -> Project {
    use crate::model::revision_index::IndexScheme;
    let mut prj = demo_project();
    let was = prj.clone();
    prj.revision_marking.index_schemes.push(IndexScheme { name: "AKS".into(), elements, ..IndexScheme::default() });
    prj.sync_library_ids(&was);
    set_index_scheme(&mut prj, "AKS").unwrap();
    prj
}

fn aks() -> Project {
    use crate::model::revision_index::Element;
    with_index_scheme(vec![Element::Counter { characters: "AKS".into(), width: 0, filler: String::new() }])
}

#[test]
fn a_scheme_with_the_characters_a_k_s_suggests_a_k_s_aa_ak() {
    let mut prj = aks();
    let mut names = Vec::new();
    for _ in 0..5 {
        let name = next_name(&prj);
        assert_eq!(breaks_sequence(&prj, &name), None, "the suggestion fits");
        create(&mut prj, &name, "2026-12-20", "ann", "", false);
        names.push(name);
    }
    assert_eq!(names, ["A", "K", "S", "AA", "AK"]);
    // Without the scheme the project counts as before.
    set_index_scheme(&mut prj, "").unwrap();
    assert_eq!(next_name(&prj), "AL");
    assert!(set_index_scheme(&mut prj, "Other").is_err());
}

#[test]
fn a_typed_index_that_breaks_the_sequence_warns_once_and_restarts_the_counter() {
    let mut prj = aks();
    create(&mut prj, "A", "2026-12-20", "ann", "", false);
    // S instead of K: a warning that names the expected index; once created, the count goes on from S.
    assert_eq!(breaks_sequence(&prj, " S ").as_deref(), Some("K"));
    create(&mut prj, "S", "2026-12-20", "ann", "", false);
    assert_eq!(next_name(&prj), "AA");
    assert_eq!(breaks_sequence(&prj, "AA"), None, "no second warning: the sequence goes on from S");
    // An index the scheme does not write: the count goes on from the last one it does.
    assert_eq!(breaks_sequence(&prj, "X1").as_deref(), Some("AA"));
    create(&mut prj, "X1", "2026-12-20", "ann", "", false);
    assert_eq!(next_name(&prj), "AA");
    // A checkpoint takes no index.
    add_checkpoint(&mut prj, "Before rework", "2026-12-21", "ann", "").unwrap();
    assert_eq!(next_name(&prj), "AA");
    // No warning without a scheme.
    set_index_scheme(&mut prj, "").unwrap();
    assert_eq!(breaks_sequence(&prj, "Q"), None);
}

#[test]
fn the_first_index_and_the_one_for_a_change_follow_the_scheme() {
    use crate::model::revision_index::Element;
    let numbers = || with_index_scheme(vec![Element::Separator { text: "R".into() }, Element::Counter { characters: String::new(), width: 2, filler: String::new() }]);
    let mut prj = numbers();
    assert_eq!((next_name(&prj), next_for_change(&prj)), ("R01".to_string(), "R02".to_string()));
    // The revision the project is at, when the scheme writes it.
    prj.info.revision = "R00".into();
    assert_eq!((next_name(&prj), next_for_change(&prj)), ("R00".to_string(), "R01".to_string()));
    prj.info.revision = "B".into();
    assert_eq!(next_name(&prj), "R01", "not written by the scheme");
    // A scheme that cannot number is not chosen.
    let mut broken = numbers();
    broken.revision_marking.index_schemes[0].elements.pop();
    assert!(set_index_scheme(&mut broken, "AKS").is_err());
}

/// #1362: a revision, released or not, can be corrected and deleted; deleting the released one
/// gives the project the revision before it.
#[test]
fn revisions_are_edited_and_deleted_released_ones_too() {
    let mut prj = demo_project();
    create(&mut prj, "A", "2026-10-20", "NS", "first release", false);
    create(&mut prj, "B", "2026-11-02", "NS", "second", false);
    prj.revision_marking.since = "B".into();
    edit(&mut prj, 1, Some(" 2026-11-03 "), None, Some("Second release")).unwrap();
    let b = &prj.revisions[1];
    assert_eq!((b.date.as_str(), b.author.as_str(), b.description.as_str()), ("2026-11-03", "NS", "Second release"));
    assert!(edit(&mut prj, 5, None, None, None).is_err());
    assert_eq!(prj.info.revision, "B");
    let deleted = delete(&mut prj, 1).unwrap();
    assert_eq!(deleted.name, "B");
    assert_eq!(prj.info.revision, "A", "the project is at the revision before again");
    assert!(prj.revision_marking.since.is_empty(), "marks since a deleted revision are since the last released one");
    assert_eq!(marked_index(&prj), Some(0));
    delete(&mut prj, 0).unwrap();
    assert!(prj.revisions.is_empty() && prj.info.revision.is_empty());
    assert!(delete(&mut prj, 0).is_err());
}
