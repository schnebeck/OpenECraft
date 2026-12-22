#![allow(unused_imports)]
use openecraft_core::model::device_ref::*;
// uses of the module

use openecraft_core::history::History;
use openecraft_core::model::{Project, SymbolInst};
use openecraft_core::sample;

fn examples() -> Vec<(&'static str, Project)> {
    sample::EXAMPLES.iter().map(|e| (e.key, (e.build)())).collect()
}

fn symbols(prj: &Project) -> impl Iterator<Item = &SymbolInst> {
    prj.pages.iter().flat_map(|pg| pg.symbols.iter())
}

/// The first tag shown by symbols that two or more symbols name (a device with several symbols).
fn shared_tag(prj: &Project) -> Option<String> {
    let mut count = std::collections::BTreeMap::<&str, usize>::new();
    for s in symbols(prj).filter(|s| !s.tag.is_empty() && prj.names.contains_key(s.tag.as_str())) {
        *count.entry(s.tag.as_str()).or_default() += 1;
    }
    count.into_iter().find(|(_, n)| *n > 1).map(|(t, _)| t.to_string())
}

#[test]
fn references_never_differ() {
    assert_eq!(DeviceRef(3), DeviceRef(0));
    assert_eq!(DeviceRef(3).id(), Some(3));
    assert_eq!(DeviceRef::default().id(), None);
}

#[test]
fn every_example_is_bound_after_building_and_after_reading() {
    for (key, prj) in examples() {
        assert!(prj.refs_agree().0, "{key} built");
        let bound = symbols(&prj).filter(|s| s.device.id().is_some()).count();
        assert!(symbols(&prj).any(|s| !s.tag.is_empty()) == (bound > 0), "{key}: tags and ids");
        let back = Project::from_json(&prj.to_json()).unwrap();
        assert!(back.refs_agree().0, "{key} read");
        assert_eq!(symbols(&back).filter(|s| s.device.id().is_some()).count(), bound, "{key} read");
        for s in symbols(&back).filter(|s| s.device.id().is_some()) {
            assert_eq!(back.names.get(s.tag.as_str()).copied(), s.device.id(), "{key} {}", s.tag);
        }
    }
}

#[test]
fn the_exchange_form_of_every_example_has_no_ids_and_is_unchanged() {
    for (key, prj) in examples() {
        let mut unbound = prj.clone();
        for pg in &mut unbound.pages {
            pg.symbols.iter_mut().for_each(|s| s.device = DeviceRef(0));
        }
        assert_eq!(prj.to_json(), unbound.to_json(), "{key}");
        assert_eq!(prj, unbound, "{key}: ids take no part in ==");
    }
}

#[test]
fn renaming_a_device_row_shows_the_new_tag_on_every_symbol_without_a_text_edit() {
    for (key, mut prj) in examples() {
        let Some(old) = shared_tag(&prj) else { continue };
        let id = prj.names[old.as_str()];
        let new = format!("{old}9");
        // Only the row of the device is renamed.
        prj.names.rename(&old, &new);
        assert!(!prj.refs_agree().0, "{key}: the texts are behind the row");
        prj.refresh_device_tags();
        assert!(prj.refs_agree().0, "{key}");
        let shown: Vec<_> = symbols(&prj).filter(|s| s.device.id() == Some(id)).collect();
        assert!(shown.len() > 1 && shown.iter().all(|s| s.tag == new), "{key}: {old}");
        assert!(symbols(&prj).all(|s| s.tag != old), "{key}: {old} is gone");
    }
}

#[test]
fn the_rename_of_a_device_moves_every_reference_and_keeps_the_agreement() {
    for (key, mut prj) in examples() {
        let Some(old) = shared_tag(&prj) else { continue };
        let id = prj.names[old.as_str()];
        let new = format!("{old}9");
        openecraft_core::ops::rename_device(&mut prj, &old, &new);
        assert!(prj.refs_agree().0, "{key}");
        assert!(symbols(&prj).filter(|s| s.device.id() == Some(id)).all(|s| s.tag == new), "{key}");
        assert_eq!(prj.names.get(new.as_str()), Some(&id), "{key}");
    }
}

#[test]
fn entering_an_existing_tag_joins_that_device_and_a_new_one_gets_a_row() {
    let mut prj = sample::demo_project();
    let (a, b) = {
        let mut tags = prj.names.keys().cloned();
        (tags.next().unwrap(), tags.next().unwrap())
    };
    let (pg, i) = prj.pages.iter().enumerate().find_map(|(pg, p)| p.symbols.iter().position(|s| s.tag == a).map(|i| (pg, i))).unwrap();
    let id_b = prj.names[b.as_str()];
    prj.pages[pg].symbols[i].set_tag(b.clone());
    assert_eq!(prj.pages[pg].symbols[i].device.id(), None, "the setter leaves the symbol unbound");
    prj.sync_device_ids();
    assert_eq!(prj.pages[pg].symbols[i].device.id(), Some(id_b), "joined the device {b}");
    let rows = prj.names.len();
    prj.pages[pg].symbols[i].set_tag("-QNEW1");
    prj.sync_device_ids();
    let new = prj.pages[pg].symbols[i].device.id().unwrap();
    assert_eq!(prj.names["-QNEW1"], new);
    assert!(prj.names.len() <= rows + 1 && new != id_b);
    assert!(prj.refs_agree().0);
}

#[test]
fn a_text_that_bypassed_the_setter_is_repaired() {
    let mut prj = sample::demo_project();
    let tags: Vec<String> = prj.names.keys().take(2).cloned().collect();
    let s = prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|s| s.tag == tags[0]).unwrap();
    s.tag = tags[1].clone();
    assert!(!prj.refs_agree().0);
    let done = openecraft_core::verify::repair(&mut prj);
    assert!(done.iter().any(|d| d == "Symbols bound to the device of their tag"), "{done:?}");
    assert!(prj.refs_agree().0);
}

#[test]
fn a_rename_to_a_tag_that_exists_merges_into_that_device() {
    let mut prj = sample::demo_project();
    let tags: Vec<String> = prj.names.keys().take(2).cloned().collect();
    let (from, to) = (&tags[0], &tags[1]);
    let into = prj.names[to.as_str()];
    openecraft_core::ops::rename_device(&mut prj, from, to);
    assert!(prj.refs_agree().0);
    assert!(symbols(&prj).filter(|s| s.tag == *to).all(|s| s.device.id() == Some(into)));
}

#[test]
fn a_symbol_copied_from_another_project_is_bound_to_the_device_of_its_tag_here() {
    let mut prj = sample::demo_project();
    let other = sample::example("self_holding_relay").unwrap();
    let mut s = symbols(&other).find(|s| !s.tag.is_empty() && other.names.contains_key(s.tag.as_str())).unwrap().clone();
    assert!(s.device.id().is_some());
    s.tag = "-QCOPY1".into();
    s.id = prj.new_id();
    prj.pages[0].symbols.push(s);
    prj.sync_device_ids();
    assert!(prj.refs_agree().0);
    let s = prj.pages[0].symbols.last().unwrap();
    assert!(s.device.id().is_some());
    assert_eq!(s.device.id(), prj.names.get("-QCOPY1").copied());
}

/// Text and id agree after every step of a random run: tag edits that join, create and
/// rename devices, whole-project replacement, undo and redo.
#[test]
fn id_and_text_agree_after_every_step_of_a_random_run() {
    let mut prj = sample::bench_project(6, 3);
    prj.sync_device_ids();
    let mut history = History::new(&prj);
    let mut seed = 99u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for step in 0..400 {
        match next() % 10 {
            0..=2 => {
                // A tag typed into a symbol: an existing device, or a new one.
                let tags: Vec<String> = prj.names.keys().cloned().collect();
                let pi = next() % prj.pages.len();
                if prj.pages[pi].symbols.is_empty() || tags.is_empty() {
                    continue;
                }
                let si = next() % prj.pages[pi].symbols.len();
                let tag = if next() % 2 == 0 { tags[next() % tags.len()].clone() } else { format!("-QR{step}") };
                prj.pages[pi].symbols[si].set_tag(tag);
                prj.sync_device_ids();
            }
            3 | 4 => {
                let tags: Vec<String> = prj.names.keys().cloned().collect();
                let old = tags[next() % tags.len()].clone();
                let new = if next() % 3 == 0 { tags[next() % tags.len()].clone() } else { format!("{old}x") };
                if openecraft_core::ops::rename_problem(&prj, &old, &new).is_none() {
                    // No sync after it: the operation itself keeps text and id in agreement.
                    openecraft_core::ops::rename_device(&mut prj, &old, &new);
                }
            }
            5 => {
                // A text that bypasses the setter: the project binds it again.
                let pi = next() % prj.pages.len();
                if let Some(s) = prj.pages[pi].symbols.first_mut() {
                    s.tag = format!("-QD{step}");
                }
                prj.sync_device_ids();
            }
            6 | 7 => _ = history.undo(&mut prj),
            _ => _ = history.redo(&mut prj),
        }
        assert!(prj.refs_agree().0, "after step {step}");
        super::commit(&mut history, &prj);
    }
}

#[test]
fn a_rename_of_a_device_leaves_the_cable_symbols_with_the_same_tag_alone() {
    let mut prj = sample::demo_project();
    let old = shared_tag(&prj).unwrap();
    let id = prj.new_id();
    prj.cables.push(openecraft_core::model::Cable { id, tag: old.clone(), ..Default::default() });
    let mut cable_symbol = symbols(&prj).find(|s| s.tag == old).unwrap().clone();
    cable_symbol.id = prj.new_id();
    cable_symbol.values.insert("function.cable".into(), old.clone());
    prj.pages.iter_mut().find(|p| p.symbols.iter().any(|s| s.tag == old)).unwrap().symbols.push(cable_symbol.clone());
    prj.sync_device_ids();
    assert!(prj.refs_agree().0);
    let new = format!("{old}9");
    openecraft_core::ops::rename_device(&mut prj, &old, &new);
    assert!(prj.refs_agree().0);
    let shown = symbols(&prj).find(|s| s.id == cable_symbol.id).unwrap();
    assert_eq!((shown.tag.as_str(), shown.values["function.cable"].as_str()), (old.as_str(), old.as_str()));
    assert!(prj.cables.iter().any(|c| c.tag == old));
    assert!(symbols(&prj).filter(|s| s.id != cable_symbol.id && !s.is_cable_symbol()).all(|s| s.tag != old));
    assert!(symbols(&prj).any(|s| s.tag == new && s.device.id().is_some()));
}

#[test]
fn a_rename_of_a_device_binds_a_symbol_set_by_text_in_the_same_step() {
    let mut prj = sample::demo_project();
    let tags: Vec<String> = prj.names.keys().take(2).cloned().collect();
    let (pg, i) = prj.pages.iter().enumerate().find_map(|(pg, p)| p.symbols.iter().position(|s| s.tag == tags[1]).map(|i| (pg, i))).unwrap();
    // Set through the setter and renamed with no commit between: unbound while the row exists.
    prj.pages[pg].symbols[i].set_tag(tags[0].clone());
    openecraft_core::ops::rename_device(&mut prj, &tags[0], "-QZ9");
    assert!(prj.refs_agree().0);
    assert_eq!(prj.pages[pg].symbols[i].device.id(), prj.names.get("-QZ9").copied());
}

fn clip_of_other_project() -> (openecraft_core::ops::Clip, Project) {
    let other = sample::example("self_holding_relay").unwrap();
    let page = other.pages.iter().find(|p| p.symbols.iter().any(|s| !s.tag.is_empty())).unwrap();
    let all: std::collections::BTreeSet<u64> = openecraft_core::ops::all_ids(page).into_iter().collect();
    (openecraft_core::ops::copy(page, &all), other)
}

#[test]
fn a_paste_from_another_project_binds_to_the_devices_of_this_one() {
    let mut prj = sample::demo_project();
    let (clip, _) = clip_of_other_project();
    let before = prj.names.clone();
    let pasted = openecraft_core::ops::paste(&mut prj, 0, &clip, openecraft_core::geom::p(30.0, 30.0));
    prj.sync_device_ids();
    assert!(prj.refs_agree().0);
    let mine: Vec<_> = prj.pages[0].symbols.iter().filter(|s| pasted.contains(&s.id) && !s.tag.is_empty()).collect();
    assert!(!mine.is_empty());
    for s in mine {
        assert_eq!(s.device.id(), prj.names.get(s.tag.as_str()).copied(), "{}", s.tag);
        assert!(s.device.id().is_some());
    }
    // The devices this project had keep their ids.
    assert!(before.iter().all(|(t, id)| prj.names.get(t.as_str()) == Some(id)));
}

#[test]
fn a_macro_inserted_from_another_project_binds_to_the_devices_of_this_one() {
    let mut prj = sample::demo_project();
    let (_, other) = clip_of_other_project();
    let page = other.pages.iter().find(|p| p.symbols.iter().any(|s| !s.tag.is_empty())).unwrap();
    let m = openecraft_core::macros::from_page(page, "m");
    let at = openecraft_core::macros::insert_page(&mut prj, 0, &m, &Default::default());
    prj.sync_device_ids();
    assert!(prj.refs_agree().0);
    let bound = prj.pages[at].symbols.iter().filter(|s| !s.tag.is_empty()).all(|s| s.device.id() == prj.names.get(s.tag.as_str()).copied() && s.device.id().is_some());
    assert!(bound);
}

#[test]
fn the_netlist_after_a_rename_equals_one_of_a_project_built_again() {
    for (key, mut prj) in examples() {
        let Some(old) = shared_tag(&prj) else { continue };
        openecraft_core::ops::rename_device(&mut prj, &old, &format!("{old}9"));
        let again = Project::from_json(&prj.to_json()).unwrap();
        let (a, b) = (openecraft_core::netlist::Netlist::build(&prj, true), openecraft_core::netlist::Netlist::build(&again, true));
        assert_eq!(format!("{:?}", a.nets), format!("{:?}", b.nets), "{key}");
        assert!(again.refs_agree().0, "{key}");
    }
}

#[test]
fn a_snapshot_keeps_its_texts_when_the_project_renames_a_device() {
    let mut prj = sample::demo_project();
    let old = shared_tag(&prj).unwrap();
    let mut history = History::new(&prj);
    let snapshot = prj.clone();
    openecraft_core::ops::rename_device(&mut prj, &old, &format!("{old}9"));
    assert!(symbols(&snapshot).any(|s| s.tag == old) && symbols(&snapshot).all(|s| s.tag != format!("{old}9")));
    assert!(snapshot.refs_agree().0);
    super::commit(&mut history, &prj);
    assert!(history.committed().refs_agree().0);
    assert!(symbols(history.committed()).all(|s| s.tag != old));
    history.undo(&mut prj);
    assert!(prj.refs_agree().0);
    assert!(symbols(&prj).any(|s| s.tag == old));
}

// ---- Wires, connection definitions and cable definitions name their cable by id ----


/// The demo project with two cables whose tags the wires of its first pages, a connection
/// definition and a cable definition name.
fn cabled_project() -> Project {
    use openecraft_core::model::{Cable, CableDef, ConnDef};
    let mut prj = sample::demo_project();
    for tag in ["-WT1", "-WT2"] {
        let id = prj.new_id();
        prj.cables.push(Cable { id, tag: tag.into(), cores: "1 2 3".into(), ..Default::default() });
    }
    let mut n = 0;
    for pg in &mut prj.pages {
        for w in pg.wires.iter_mut().take(3) {
            w.set_cable(["-WT1", "-WT2"][n % 2]);
            w.core = "1".into();
            n += 1;
        }
    }
    assert!(n >= 4, "the demo has wires");
    let (c, d) = (prj.new_id(), prj.new_id());
    prj.pages[0].conn_defs.push(ConnDef { id: c, cable: "-WT1".into(), core: "2".into(), ..Default::default() });
    prj.pages[0].cable_defs.push(CableDef { id: d, cable: "-WT2".into(), ..Default::default() });
    prj.sync_device_ids();
    prj
}

/// The kind, text and bound id of every cable holder of the pages.
fn cable_holders(prj: &Project) -> Vec<(&'static str, String, Option<u64>)> {
    let mut v = Vec::new();
    for pg in &prj.pages {
        v.extend(pg.wires.iter().filter(|w| !w.cable.is_empty()).map(|w| ("wire", w.cable.clone(), w.cable_ref.id())));
        v.extend(pg.conn_defs.iter().filter(|c| !c.cable.is_empty()).map(|c| ("conn", c.cable.clone(), c.cable_ref.id())));
        v.extend(pg.cable_defs.iter().filter(|c| !c.cable.is_empty()).map(|c| ("def", c.cable.clone(), c.cable_ref.id())));
    }
    v
}

fn cable_id(prj: &Project, tag: &str) -> u64 {
    prj.cables.iter().find(|c| c.tag == tag).unwrap().id
}

/// The first page with two wires.
fn with_wires(prj: &Project) -> usize {
    prj.pages.iter().position(|pg| pg.wires.len() >= 2).unwrap()
}

fn wire_mut(prj: &mut Project, i: usize) -> &mut openecraft_core::model::Wire {
    let page = with_wires(prj);
    &mut prj.pages[page].wires[i]
}

fn all_agree(prj: &Project) -> bool {
    let (d, c, _, _) = prj.refs_agree();
    d && c
}

#[test]
fn the_cable_references_never_differ() {
    use openecraft_core::model::device_ref::CableRef;
    assert_eq!(CableRef(3), CableRef(0));
    assert_eq!(CableRef(3).id(), Some(3));
    assert_eq!(CableRef::default().id(), None);
}

#[test]
fn every_example_agrees_on_its_cables_after_building_and_reading_and_its_exchange_form_is_unchanged() {
    for (key, prj) in examples() {
        assert!(prj.refs_agree().1, "{key} built");
        let mut unbound = prj.clone();
        for pg in &mut unbound.pages {
            pg.wires.iter_mut().for_each(|w| w.cable_ref = Default::default());
            pg.conn_defs.iter_mut().for_each(|c| c.cable_ref = Default::default());
            pg.cable_defs.iter_mut().for_each(|c| c.cable_ref = Default::default());
        }
        assert_eq!(prj.to_json(), unbound.to_json(), "{key}");
        assert_eq!(prj, unbound, "{key}: ids take no part in ==");
        let back = Project::from_json(&prj.to_json()).unwrap();
        assert!(back.refs_agree().1, "{key} read");
        assert_eq!(cable_holders(&back), cable_holders(&prj), "{key} read: the same holders are bound");
        for (_, tag, id) in cable_holders(&back) {
            assert_eq!(id.is_some(), back.cables.iter().any(|c| c.tag == tag), "{key} {tag}");
        }
    }
}

#[test]
fn the_fixture_binds_every_holder_to_its_cable() {
    let prj = cabled_project();
    assert!(all_agree(&prj));
    let holders = cable_holders(&prj);
    assert!(holders.iter().any(|h| h.0 == "wire") && holders.iter().any(|h| h.0 == "conn") && holders.iter().any(|h| h.0 == "def"));
    for (kind, tag, id) in holders {
        assert_eq!(id, Some(cable_id(&prj, &tag)), "{kind} {tag}");
    }
}

#[test]
fn renaming_a_cable_row_shows_the_new_tag_on_every_holder_without_a_text_edit() {
    let mut prj = cabled_project();
    let id = cable_id(&prj, "-WT1");
    prj.cables.iter_mut().find(|c| c.id == id).unwrap().tag = "-WT1X".into();
    assert!(!prj.refs_agree().1, "the texts are behind the row");
    prj.refresh_device_tags();
    assert!(prj.refs_agree().1);
    let shown: Vec<_> = cable_holders(&prj).into_iter().filter(|h| h.2 == Some(id)).collect();
    assert!(shown.len() >= 3 && shown.iter().all(|h| h.1 == "-WT1X"), "{shown:?}");
    assert!(cable_holders(&prj).iter().all(|h| h.1 != "-WT1"));
}

#[test]
fn the_rename_of_a_cable_moves_every_holder_and_keeps_the_agreement_with_no_sync() {
    let mut prj = cabled_project();
    let id = cable_id(&prj, "-WT2");
    // A wire set by text in the same step is bound too.
    wire_mut(&mut prj, 0).set_cable("-WT2");
    assert_eq!(openecraft_core::ops::rename_project_cable(&mut prj, id, "-WT2Z"), Ok(true));
    assert!(prj.refs_agree().1);
    let shown: Vec<_> = cable_holders(&prj).into_iter().filter(|h| h.2 == Some(id)).collect();
    assert!(shown.len() >= 3 && shown.iter().all(|h| h.1 == "-WT2Z"), "{shown:?}");
    assert!(cable_holders(&prj).iter().all(|h| h.1 != "-WT2"));
}

#[test]
fn a_device_and_a_cable_sharing_one_tag_stay_apart() {
    let mut prj = cabled_project();
    // A device with the tag of the cable -W1.
    let mut s = symbols(&prj).find(|s| !s.tag.is_empty() && !s.is_cable_symbol()).unwrap().clone();
    s.id = prj.new_id();
    s.set_tag("-WT1");
    prj.pages[0].symbols.push(s);
    prj.sync_device_ids();
    assert!(all_agree(&prj));
    let device = prj.names["-WT1"];
    let cable = cable_id(&prj, "-WT1");
    let holders = |prj: &Project, tag: &str| cable_holders(prj).iter().filter(|h| h.1 == tag).count();
    let n = holders(&prj, "-WT1");
    assert!(n > 0);
    // Renaming the device leaves the cable and everything bound to it.
    openecraft_core::ops::rename_device(&mut prj, "-WT1", "-WT1D");
    assert!(all_agree(&prj));
    assert_eq!(holders(&prj, "-WT1"), n);
    assert!(prj.cables.iter().any(|c| c.tag == "-WT1") && symbols(&prj).any(|s| s.tag == "-WT1D" && s.device.id() == Some(device)));
    // Renaming the cable leaves the device.
    openecraft_core::ops::rename_project_cable(&mut prj, cable, "-WT1C").unwrap();
    assert!(all_agree(&prj));
    assert_eq!(holders(&prj, "-WT1C"), n);
    assert!(symbols(&prj).any(|s| s.tag == "-WT1D" && s.device.id() == Some(device)));
}

#[test]
fn renaming_a_cable_that_shares_its_tag_with_a_device_leaves_the_device() {
    let mut prj = cabled_project();
    let mut s = symbols(&prj).find(|s| !s.tag.is_empty() && !s.is_cable_symbol()).unwrap().clone();
    s.id = prj.new_id();
    s.set_tag("-WT1");
    prj.pages[0].symbols.push(s);
    prj.sync_device_ids();
    let device = prj.names["-WT1"];
    let cable = cable_id(&prj, "-WT1");
    openecraft_core::ops::rename_project_cable(&mut prj, cable, "-WT1C").unwrap();
    assert!(all_agree(&prj));
    assert_eq!(prj.names.get("-WT1"), Some(&device));
    assert!(symbols(&prj).any(|s| s.tag == "-WT1" && s.device.id() == Some(device)));
    assert!(!symbols(&prj).any(|s| s.tag == "-WT1C" && !s.is_cable_symbol()));
}

#[test]
fn two_cables_with_one_id_keep_the_texts_of_their_holders() {
    let mut prj = cabled_project();
    let w1 = cable_id(&prj, "-WT1");
    prj.cables.iter_mut().find(|c| c.tag == "-WT2").unwrap().id = w1;
    let texts = |prj: &Project| cable_holders(prj).into_iter().map(|h| h.1).collect::<Vec<_>>();
    let before = texts(&prj);
    prj.sync_device_ids();
    prj.settle_device_refs();
    assert_eq!(texts(&prj), before);
    assert!(cable_holders(&prj).iter().filter(|h| h.1.starts_with("-WT")).all(|h| h.2.is_none()));
    assert!(prj.refs_agree().1);
}

#[test]
fn entering_an_existing_cable_tag_joins_that_cable_and_a_new_tag_stays_unbound() {
    let mut prj = cabled_project();
    let w2 = cable_id(&prj, "-WT2");
    wire_mut(&mut prj, 0).set_cable("-WT2");
    assert_eq!(wire_mut(&mut prj, 0).cable_ref.id(), None, "the setter leaves the wire unbound");
    prj.sync_device_ids();
    assert_eq!(wire_mut(&mut prj, 0).cable_ref.id(), Some(w2));
    wire_mut(&mut prj, 0).set_cable("-NOCABLE");
    prj.sync_device_ids();
    assert_eq!(wire_mut(&mut prj, 0).cable_ref.id(), None);
    assert!(prj.refs_agree().1);
    // A cable added later with that tag is joined by the next sync.
    let id = prj.new_id();
    prj.cables.push(openecraft_core::model::Cable { id, tag: "-NOCABLE".into(), ..Default::default() });
    assert!(!prj.refs_agree().1);
    prj.sync_device_ids();
    assert_eq!(wire_mut(&mut prj, 0).cable_ref.id(), Some(id));
}

#[test]
fn a_cable_text_that_bypassed_the_setter_is_repaired() {
    let mut prj = cabled_project();
    wire_mut(&mut prj, 0).cable = "-WT2".into();
    wire_mut(&mut prj, 1).cable = "-WT1".into();
    assert!(!prj.refs_agree().1);
    let done = openecraft_core::verify::repair(&mut prj);
    assert!(prj.refs_agree().1);
    assert!(done.iter().any(|d| d == "Wires, cable symbols, connection definitions, cable definitions, bus connections and field cables bound to the cable of their tag"), "{done:?}");
}

#[test]
fn a_cable_removed_unbinds_its_holders_and_undo_binds_them_again() {
    let mut prj = cabled_project();
    let mut history = History::new(&prj);
    let index = prj.cables.iter().position(|c| c.tag == "-WT1").unwrap();
    openecraft_core::ops::remove_cable(&mut prj, index);
    prj.sync_device_ids();
    assert!(prj.refs_agree().1);
    assert!(cable_holders(&prj).iter().all(|h| h.1 != "-WT1"));
    super::commit(&mut history, &prj);
    history.undo(&mut prj);
    assert!(prj.refs_agree().1);
    let id = cable_id(&prj, "-WT1");
    assert!(cable_holders(&prj).iter().filter(|h| h.1 == "-WT1").all(|h| h.2 == Some(id)));
}

/// A cable renamed only in its row, forward and back, by a patch of the cables alone, a whole-field
/// op of the cables alone, and whole-field ops of the pages and the cables in either order.
#[test]
fn a_cables_only_or_pages_only_change_decides_the_text_forward_and_back() {
    use openecraft_core::engine::{FieldValue, Op, Patch, TypedOp};
    use std::sync::Arc;
    let before = cabled_project();
    let id = cable_id(&before, "-WT1");
    let n = cable_holders(&before).iter().filter(|h| h.2 == Some(id)).count();
    let mut after = before.clone();
    after.cables.iter_mut().find(|c| c.id == id).unwrap().tag = "-WT1X".into();
    let bound = |prj: &Project, tag: &str| cable_holders(prj).iter().filter(|h| h.1 == tag && h.2 == Some(id)).count();
    let check = |prj: &Project, shows: &str, gone: &str, what: &str| {
        assert!(all_agree(prj), "{what}");
        assert_eq!((bound(prj, shows), bound(prj, gone)), (n, 0), "{what}: the row decides the text and the binding stays: id {id} {:?}", cable_holders(prj));
    };
    let patch = Patch::between(&before, &after).unwrap();
    let mut prj = before.clone();
    Op::Rebase(Box::new(patch.clone())).apply(&mut prj).unwrap();
    check(&prj, "-WT1X", "-WT1", "patch forward");
    Op::Rebase(Box::new(patch.inverse())).apply(&mut prj).unwrap();
    check(&prj, "-WT1", "-WT1X", "patch back");
    // A field op of the cables alone, settled at the end of the step like the engine does.
    let op = TypedOp::SetField { before: Arc::new(FieldValue::cables(before.cables.clone())), after: Arc::new(FieldValue::cables(after.cables.clone())) };
    let mut prj = before.clone();
    Op::Typed(op.clone()).apply(&mut prj).unwrap();
    assert_eq!(bound(&prj, "-WT1"), n, "the op alone keeps the binding");
    prj.settle_device_refs();
    check(&prj, "-WT1X", "-WT1", "op forward");
    Op::Typed(op.inverse()).apply(&mut prj).unwrap();
    prj.settle_device_refs();
    check(&prj, "-WT1", "-WT1X", "op back");
    // The pages and the cables, in either order, after a rename that changed both.
    let mut both = before.clone();
    openecraft_core::ops::rename_project_cable(&mut both, id, "-WT1Y").unwrap();
    for order in [[true, false], [false, true]] {
        let ops: Vec<TypedOp> = order
            .iter()
            .map(|pages| {
                let (b, a) = if *pages { (FieldValue::pages(before.pages.clone()), FieldValue::pages(both.pages.clone())) } else { (FieldValue::cables(before.cables.clone()), FieldValue::cables(both.cables.clone())) };
                TypedOp::SetField { before: Arc::new(b), after: Arc::new(a) }
            })
            .collect();
        let mut prj = before.clone();
        ops.iter().for_each(|op| Op::Typed(op.clone()).apply(&mut prj).unwrap());
        check(&prj, "-WT1Y", "-WT1", &format!("fields forward {order:?}"));
        ops.iter().rev().for_each(|op| Op::Typed(op.inverse()).apply(&mut prj).unwrap());
        check(&prj, "-WT1", "-WT1Y", &format!("fields back {order:?}"));
    }
}

fn cabled_clip() -> (openecraft_core::ops::Clip, Project) {
    let other = cabled_project();
    let page = &other.pages[with_wires(&other)];
    let all: std::collections::BTreeSet<u64> = openecraft_core::ops::all_ids(page).into_iter().collect();
    (openecraft_core::ops::copy(page, &all), other)
}

#[test]
fn a_paste_from_another_project_binds_the_cable_holders_to_the_cables_of_this_one() {
    let mut prj = sample::demo_project();
    prj.sync_device_ids();
    let (clip, _) = cabled_clip();
    let before = prj.pages[0].wires.len();
    openecraft_core::ops::paste(&mut prj, 0, &clip, openecraft_core::geom::p(30.0, 30.0));
    prj.sync_device_ids();
    assert!(all_agree(&prj));
    assert!(prj.pages[0].wires.len() > before);
    for (kind, tag, id) in cable_holders(&prj) {
        assert_eq!(id, prj.cables.iter().find(|c| c.tag == tag).map(|c| c.id), "{kind} {tag}");
    }
}

#[test]
fn a_macro_inserted_from_another_project_binds_the_cable_holders_to_the_cables_of_this_one() {
    let mut prj = sample::demo_project();
    let (_, other) = cabled_clip();
    let m = openecraft_core::macros::from_page(&other.pages[with_wires(&other)], "m");
    let at = openecraft_core::macros::insert_page(&mut prj, 0, &m, &Default::default());
    prj.sync_device_ids();
    assert!(all_agree(&prj));
    for w in prj.pages[at].wires.iter().filter(|w| !w.cable.is_empty()) {
        assert_eq!(w.cable_ref.id(), prj.cables.iter().find(|c| c.tag == w.cable).map(|c| c.id), "{}", w.cable);
    }
}

#[test]
fn a_macro_fills_the_placeholders_of_the_cables_through_the_setters() {
    let (_, other) = cabled_clip();
    use openecraft_core::model::{CableDef, ConnDef};
    let mut m = openecraft_core::macros::from_page(&other.pages[with_wires(&other)], "m");
    m.clip.conn_defs.push(ConnDef::default());
    m.clip.cable_defs.push(CableDef::default());
    // Bound ids the text no longer names: filling the placeholders has to clear them.
    for w in m.clip.wires.iter_mut().filter(|w| !w.cable.is_empty()) {
        w.cable = "-WT{n}".into();
        w.cable_ref = CableRef(99);
    }
    for (cable, r) in m.clip.conn_defs.iter_mut().map(|c| (&mut c.cable, &mut c.cable_ref)).chain(m.clip.cable_defs.iter_mut().map(|c| (&mut c.cable, &mut c.cable_ref))) {
        *cable = "-WT{n}".into();
        *r = CableRef(99);
    }
    assert!(m.placeholders().contains(&"n".to_string()));
    let clip = m.resolve(&[("n".to_string(), "7".to_string())].into());
    let filled = |cable: &str, r: CableRef| cable == "-WT7" && r.id().is_none();
    assert!(clip.wires.iter().filter(|w| !w.cable.is_empty()).all(|w| filled(&w.cable, w.cable_ref)));
    assert!(!clip.conn_defs.is_empty() && clip.conn_defs.iter().all(|c| filled(&c.cable, c.cable_ref)));
    assert!(!clip.cable_defs.is_empty() && clip.cable_defs.iter().all(|c| filled(&c.cable, c.cable_ref)));
}

#[test]
fn a_snapshot_keeps_its_cable_texts_when_the_project_renames_a_cable() {
    let mut prj = cabled_project();
    let mut history = History::new(&prj);
    let snapshot = prj.clone();
    let id = cable_id(&prj, "-WT1");
    openecraft_core::ops::rename_project_cable(&mut prj, id, "-WT1Q").unwrap();
    assert!(cable_holders(&snapshot).iter().any(|h| h.1 == "-WT1") && cable_holders(&snapshot).iter().all(|h| h.1 != "-WT1Q"));
    assert!(snapshot.refs_agree().1);
    super::commit(&mut history, &prj);
    assert!(history.committed().refs_agree().1);
    assert!(cable_holders(history.committed()).iter().all(|h| h.1 != "-WT1"));
    history.undo(&mut prj);
    assert!(prj.refs_agree().1);
    assert!(cable_holders(&prj).iter().any(|h| h.1 == "-WT1"));
}

/// Text and id of every holder (devices and cables) agree after every step of a random run: cables
/// typed into wires and side tables, cables renamed and added, devices renamed beside them, a text that bypasses
/// the setter, undo and redo; no sync after a rename.
#[test]
fn id_and_text_of_cables_agree_after_every_step_of_a_random_run() {
    let mut prj = side_cabled();
    let mut history = History::new(&prj);
    let mut seed = 7u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for step in 0..500 {
        let wires: Vec<(usize, usize)> = prj.pages.iter().enumerate().flat_map(|(p, pg)| (0..pg.wires.len()).map(move |w| (p, w))).collect();
        match next() % 13 {
            12 => {
                // A cable typed into a bus connection, a field route or a cable accessory.
                let tags: Vec<String> = prj.cables.iter().map(|c| c.tag.clone()).collect();
                let tag = if next() % 3 > 0 && !tags.is_empty() { tags[next() % tags.len()].clone() } else { format!("-WS{step}") };
                match next() % 3 {
                    0 => prj.plc.connections[0].cable.set(tag),
                    1 => prj.field.routes[0].cable.set(tag),
                    _ => prj.field.accessories[0].cable.set(tag),
                }
                prj.sync_device_ids();
            }
            0..=2 => {
                // A cable typed into a wire: one that exists, or one that does not.
                let (p, w) = wires[next() % wires.len()];
                let tags: Vec<String> = prj.cables.iter().map(|c| c.tag.clone()).collect();
                let tag = if next() % 3 > 0 && !tags.is_empty() { tags[next() % tags.len()].clone() } else { format!("-WR{step}") };
                prj.pages[p].wires[w].set_cable(tag);
                prj.sync_device_ids();
            }
            3 | 4 => {
                if prj.cables.is_empty() {
                    continue;
                }
                let id = prj.cables[next() % prj.cables.len()].id;
                let new = format!("{}r", prj.cables.iter().find(|c| c.id == id).unwrap().tag);
                if openecraft_core::ops::cable_rename_problem(&prj, id, &new).is_none() {
                    openecraft_core::ops::rename_project_cable(&mut prj, id, &new).unwrap();
                }
            }
            5 => {
                // A cable added: the wires that named its tag join it.
                let id = prj.new_id();
                let tag = prj.pages.iter().flat_map(|p| &p.wires).map(|w| w.cable.clone()).find(|t| !t.is_empty() && prj.cable(t).is_none());
                if let Some(tag) = tag {
                    prj.cables.push(openecraft_core::model::Cable { id, tag, ..Default::default() });
                    prj.sync_device_ids();
                }
            }
            6 => {
                // A text that bypasses the setter: the project binds it again.
                let (p, w) = wires[next() % wires.len()];
                prj.pages[p].wires[w].cable = format!("-WD{step}");
                prj.sync_device_ids();
            }
            7 => {
                // A device renamed beside the cables.
                let tags: Vec<String> = prj.names.keys().cloned().collect();
                let old = tags[next() % tags.len()].clone();
                let new = format!("{old}x");
                if openecraft_core::ops::rename_problem(&prj, &old, &new).is_none() {
                    openecraft_core::ops::rename_device(&mut prj, &old, &new);
                }
            }
            8 | 9 => _ = history.undo(&mut prj),
            _ => _ = history.redo(&mut prj),
        }
        assert!(all_agree(&prj), "after step {step}");
        super::commit(&mut history, &prj);
        assert!(all_agree(history.committed()), "committed after step {step}");
    }
}

fn cable_symbol_on(prj: &mut Project, tag: &str) {
    let mut s = symbols(prj).find(|s| !s.tag.is_empty() && !s.is_cable_symbol()).unwrap().clone();
    s.id = prj.new_id();
    s.set_tag(tag);
    s.values.insert("function.cable".into(), tag.into());
    prj.pages[0].symbols.push(s);
    prj.sync_device_ids();
}

#[test]
fn a_cable_symbol_follows_the_row_of_its_cable_in_tag_and_value() {
    let mut prj = cabled_project();
    cable_symbol_on(&mut prj, "-WT1");
    let id = cable_id(&prj, "-WT1");
    assert_eq!(symbols(&prj).filter(|s| s.is_cable_symbol() && s.cable_ref.id() == Some(id)).count(), 1);
    assert!(symbols(&prj).filter(|s| s.is_cable_symbol()).all(|s| s.device.id().is_none()));
    assert!(all_agree(&prj));
    prj.cables.iter_mut().find(|c| c.id == id).unwrap().tag = "-WT1X".into();
    assert!(!prj.refs_agree().1);
    prj.settle_device_refs();
    assert!(all_agree(&prj));
    let s = symbols(&prj).find(|s| s.cable_ref.id() == Some(id)).unwrap();
    assert_eq!((s.tag.as_str(), s.values["function.cable"].as_str()), ("-WT1X", "-WT1X"));
    assert!(s.is_cable_symbol());
}

#[test]
fn a_symbol_that_stopped_being_a_cable_symbol_is_unbound_from_the_cable() {
    let mut prj = cabled_project();
    cable_symbol_on(&mut prj, "-WT2");
    let s = prj.pages[0].symbols.last_mut().unwrap();
    s.values.insert("function.cable".into(), "-WT1".into());
    prj.settle_device_refs();
    assert!(symbols(&prj).all(|s| s.is_cable_symbol() || s.cable_ref.id().is_none()));
    assert!(all_agree(&prj));
}

// ---- Enclosures and panel items name their devices by id ----

/// The kind, text and bound id of every device text of the cabinet layouts.
fn layout_holders(prj: &Project) -> Vec<(&'static str, String, Option<u64>)> {
    let mut v = Vec::new();
    for e in &prj.layout.enclosures {
        v.push(("enclosure", e.device_tag.clone(), e.device.id()));
        v.push(("enclosure owner", e.owner_device.clone(), e.owner.id()));
        for it in &e.items {
            v.push(("item", it.tag.clone(), it.device.id()));
            v.push(("item owner", it.owner_device.clone(), it.owner.id()));
        }
    }
    v.retain(|h| !h.1.is_empty());
    v
}

/// The demo project whose enclosure is the article of `-Q1`, owned by `-K1`, and whose rails are
/// owned by `-K1` too.
fn laid_out() -> Project {
    let mut prj = sample::demo_project();
    let e = &mut prj.layout.enclosures[0];
    e.set_device_tag("-Q1");
    e.set_owner_device("-K1");
    for it in e.items.iter_mut().filter(|it| it.kind == openecraft_core::panel::ItemKind::Rail) {
        it.set_owner_device("-K1");
    }
    prj.sync_device_ids();
    prj
}

fn all_three_agree(prj: &Project) -> bool {
    prj.refs_agree() == (true, true, true, true)
}

/// The index of the item of device `tag` in the first enclosure.
fn item_of(prj: &Project, tag: &str) -> usize {
    prj.layout.enclosures[0].items.iter().position(|it| it.tag == tag).unwrap()
}

#[test]
fn every_example_agrees_on_its_layout_after_building_and_reading_and_its_exchange_form_is_unchanged() {
    let mut with_items = 0;
    for (key, prj) in examples() {
        assert!(prj.refs_agree().2, "{key} built");
        let mut unbound = prj.clone();
        for e in &mut unbound.layout.enclosures {
            (e.device, e.owner) = Default::default();
            e.items.iter_mut().for_each(|it| (it.device, it.owner) = Default::default());
        }
        assert_eq!(prj.to_json(), unbound.to_json(), "{key}");
        assert_eq!(prj, unbound, "{key}: ids take no part in ==");
        let back = Project::from_json(&prj.to_json()).unwrap();
        assert!(back.refs_agree().2, "{key} read");
        assert_eq!(layout_holders(&back), layout_holders(&prj), "{key} read: the same holders are bound");
        for (kind, tag, id) in layout_holders(&back) {
            assert_eq!(id, back.names.get(tag.as_str()).copied(), "{key} {kind} {tag}");
        }
        with_items += usize::from(layout_holders(&prj).iter().any(|h| h.2.is_some()));
    }
    assert!(with_items > 0, "an example has panel items");
}

#[test]
fn the_layout_fixture_binds_enclosure_items_and_owners() {
    let prj = laid_out();
    assert!(all_three_agree(&prj));
    let holders = layout_holders(&prj);
    for kind in ["enclosure", "enclosure owner", "item", "item owner"] {
        assert!(holders.iter().any(|h| h.0 == kind && h.2.is_some()), "{kind}: {holders:?}");
    }
}

#[test]
fn renaming_a_device_row_shows_the_new_tag_on_its_enclosure_and_panel_items_without_a_text_edit() {
    let mut prj = laid_out();
    let id = prj.names["-K1"];
    prj.names.rename("-K1", "-K1X");
    assert!(!prj.refs_agree().2, "the texts are behind the row");
    prj.refresh_device_tags();
    assert!(prj.refs_agree().2);
    let shown: Vec<_> = layout_holders(&prj).into_iter().filter(|h| h.2 == Some(id)).collect();
    for kind in ["enclosure owner", "item", "item owner"] {
        assert!(shown.iter().any(|h| h.0 == kind), "{kind}: {shown:?}");
    }
    assert!(shown.iter().all(|h| h.1 == "-K1X"), "{shown:?}");
    assert!(layout_holders(&prj).iter().all(|h| h.1 != "-K1"));
}

#[test]
fn the_rename_of_a_device_moves_its_layout_references_and_keeps_the_agreement_with_no_sync() {
    let mut prj = laid_out();
    let (q, k) = (prj.names["-Q1"], prj.names["-K1"]);
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K7");
    openecraft_core::ops::rename_device(&mut prj, "-Q1", "-Q7");
    assert!(all_three_agree(&prj));
    let e = &prj.layout.enclosures[0];
    assert_eq!((e.device_tag.as_str(), e.device.id()), ("-Q7", Some(q)));
    assert_eq!((e.owner_device.as_str(), e.owner.id()), ("-K7", Some(k)));
    assert!(layout_holders(&prj).iter().filter(|h| h.2 == Some(k)).all(|h| h.1 == "-K7"));
}

#[test]
fn entering_an_existing_tag_into_a_panel_item_or_an_enclosure_owner_joins_that_device() {
    let mut prj = laid_out();
    let i = item_of(&prj, "-F1");
    let k = prj.names["-K1"];
    prj.layout.enclosures[0].items[i].set_owner_device("-K1");
    assert_eq!(prj.layout.enclosures[0].items[i].owner.id(), None, "the setter leaves the item unbound");
    prj.sync_device_ids();
    assert_eq!(prj.layout.enclosures[0].items[i].owner.id(), Some(k));
    // A tag without a row stays unbound; one that becomes a device is joined by the next sync.
    prj.layout.enclosures[0].set_owner_device("-NOROW");
    prj.sync_device_ids();
    assert_eq!(prj.layout.enclosures[0].owner.id(), None);
    assert!(prj.refs_agree().2);
    prj.layout.enclosures[0].items[i].set_tag("-NOROW");
    prj.sync_device_ids();
    let row = prj.names.get("-NOROW").copied();
    assert!(row.is_some(), "the tag of a panel item is a device");
    assert_eq!((prj.layout.enclosures[0].owner.id(), prj.layout.enclosures[0].items[i].device.id()), (row, row));
    assert!(prj.refs_agree().2);
}

#[test]
fn a_layout_text_that_bypassed_the_setter_is_repaired() {
    let mut prj = laid_out();
    let i = item_of(&prj, "-F1");
    prj.layout.enclosures[0].items[i].tag = "-T1".into();
    prj.layout.enclosures[0].owner_device = "-Q1".into();
    assert!(!prj.refs_agree().2);
    let done = openecraft_core::verify::repair(&mut prj);
    assert!(done.iter().any(|d| d == "Enclosures and panel items bound to the device of their tag"), "{done:?}");
    assert!(all_three_agree(&prj));
    assert_eq!(prj.layout.enclosures[0].owner.id(), prj.names.get("-Q1").copied());
}

/// A device renamed only in its row, forward and back, by a patch of the names alone, and by
/// whole-field ops of the layout and the names in either order.
#[test]
fn a_layout_or_names_change_decides_the_text_forward_and_back() {
    use openecraft_core::engine::{FieldValue, Op, Patch, TypedOp};
    use std::sync::Arc;
    let before = laid_out();
    let id = before.names["-K1"];
    let n = layout_holders(&before).iter().filter(|h| h.2 == Some(id)).count();
    let bound = |prj: &Project, tag: &str| layout_holders(prj).iter().filter(|h| h.1 == tag && h.2 == Some(id)).count();
    let check = |prj: &Project, shows: &str, gone: &str, what: &str| {
        assert!(all_three_agree(prj), "{what}");
        assert_eq!((bound(prj, shows), bound(prj, gone)), (n, 0), "{what}: {:?}", layout_holders(prj));
    };
    let mut after = before.clone();
    after.names.rename("-K1", "-K1X");
    let patch = Patch::between(&before, &after).unwrap();
    let mut prj = before.clone();
    Op::Rebase(Box::new(patch.clone())).apply(&mut prj).unwrap();
    check(&prj, "-K1X", "-K1", "names patch forward");
    Op::Rebase(Box::new(patch.inverse())).apply(&mut prj).unwrap();
    check(&prj, "-K1", "-K1X", "names patch back");
    // The layout and the names, in either order, after a rename that changed both.
    let mut both = before.clone();
    openecraft_core::ops::rename_device(&mut both, "-K1", "-K1Y");
    for order in [[true, false], [false, true]] {
        let ops: Vec<TypedOp> = order
            .iter()
            .map(|layout| {
                let (b, a) = if *layout { (FieldValue::layout(before.layout.clone()), FieldValue::layout(both.layout.clone())) } else { (FieldValue::names(before.names.clone()), FieldValue::names(both.names.clone())) };
                TypedOp::SetField { before: Arc::new(b), after: Arc::new(a) }
            })
            .collect();
        let mut prj = before.clone();
        ops.iter().for_each(|op| Op::Typed(op.clone()).apply(&mut prj).unwrap());
        prj.settle_device_refs();
        check(&prj, "-K1Y", "-K1", &format!("fields forward {order:?}"));
        ops.iter().rev().for_each(|op| Op::Typed(op.inverse()).apply(&mut prj).unwrap());
        prj.settle_device_refs();
        check(&prj, "-K1", "-K1Y", &format!("fields back {order:?}"));
    }
}

#[test]
fn a_panel_item_pasted_from_another_project_keeps_its_owner_when_an_id_there_names_another_device_here() {
    // The other project has the ids of this one, under other tags: its -K1, which owns the rails, is -KX.
    let mut other = laid_out();
    openecraft_core::ops::rename_device(&mut other, "-K1", "-KX");
    let e = &other.layout.enclosures[0];
    let rail = e.items.iter().find(|it| it.owner_device == "-KX").unwrap();
    assert!(rail.owner.id().is_some());
    let clip = openecraft_core::panel::copy_items(e, &[rail.id]);
    let mut prj = laid_out();
    let ids = openecraft_core::panel::paste_items(&mut prj, 0, &clip, openecraft_core::panel::Face::Plate, openecraft_core::geom::p(300.0, 600.0));
    // A rename before the next sync shows the rows on the bound holders first.
    openecraft_core::ops::rename_device(&mut prj, "-T1", "-T9");
    let pasted = prj.layout.enclosures[0].items.iter().find(|it| it.id == ids[0]).unwrap();
    assert_eq!(pasted.owner_device, "-KX", "the id of the other project names -K1 here");
    assert!(all_three_agree(&prj));
}

#[test]
fn a_panel_macro_leaves_the_items_without_a_free_device_without_a_tag() {
    let mut prj = laid_out();
    let i = item_of(&prj, "-K1");
    let m = openecraft_core::panel::macro_from_items(&prj.layout.enclosures[0], &[prj.layout.enclosures[0].items[i].id], "m").unwrap();
    assert!(m.items.iter().all(|it| it.tag.is_empty() && it.owner_device.is_empty()));
    // -K1 is placed: the copy of its item finds no free device and becomes an accessory.
    let ids = openecraft_core::panel::insert_macro(&mut prj, 0, &m, openecraft_core::panel::Face::Plate, openecraft_core::geom::p(300.0, 600.0));
    prj.settle_device_refs();
    let new = prj.layout.enclosures[0].items.iter().find(|it| it.id == ids[0]).unwrap();
    assert_eq!(new.tag, "", "a tag cleared stays cleared");
    assert_eq!(prj.layout.enclosures[0].items.iter().filter(|it| it.tag == "-K1").count(), 1);
    assert!(all_three_agree(&prj));
}

#[test]
fn a_snapshot_keeps_its_layout_texts_when_the_project_renames_a_device() {
    let mut prj = laid_out();
    let mut history = History::new(&prj);
    let snapshot = prj.clone();
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K1Q");
    assert!(layout_holders(&snapshot).iter().any(|h| h.1 == "-K1") && layout_holders(&snapshot).iter().all(|h| h.1 != "-K1Q"));
    assert!(snapshot.refs_agree().2);
    super::commit(&mut history, &prj);
    assert!(history.committed().refs_agree().2);
    assert!(layout_holders(history.committed()).iter().all(|h| h.1 != "-K1"));
    history.undo(&mut prj);
    assert!(all_three_agree(&prj));
    assert!(layout_holders(&prj).iter().any(|h| h.1 == "-K1"));
}

/// Text and id of every holder agree after every step of a random run: tags and owners typed into
/// panel items and the enclosure, devices renamed (also into each other), a text that bypasses the
/// setter, undo and redo; no sync after a rename.
#[test]
fn id_and_text_of_the_layout_agree_after_every_step_of_a_random_run() {
    let mut prj = laid_out();
    let mut history = History::new(&prj);
    let mut seed = 11u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for step in 0..400 {
        let items = prj.layout.enclosures[0].items.len();
        let tags: Vec<String> = prj.names.keys().cloned().collect();
        let tag = if next() % 3 > 0 { tags[next() % tags.len()].clone() } else { format!("-QL{step}") };
        match next() % 12 {
            0 | 1 => {
                let i = next() % items;
                prj.layout.enclosures[0].items[i].set_tag(tag);
                prj.sync_device_ids();
            }
            2 => {
                let i = next() % items;
                prj.layout.enclosures[0].items[i].set_owner_device(tag);
                prj.sync_device_ids();
            }
            3 => {
                if next() % 2 == 0 {
                    prj.layout.enclosures[0].set_device_tag(tag);
                } else {
                    prj.layout.enclosures[0].set_owner_device(tag);
                }
                prj.sync_device_ids();
            }
            4 | 5 => {
                let old = tags[next() % tags.len()].clone();
                let new = if next() % 3 == 0 { tags[next() % tags.len()].clone() } else { format!("{old}x") };
                if openecraft_core::ops::rename_problem(&prj, &old, &new).is_none() {
                    openecraft_core::ops::rename_device(&mut prj, &old, &new);
                }
            }
            6 => {
                let i = next() % items;
                prj.layout.enclosures[0].items[i].tag = format!("-QD{step}");
                prj.sync_device_ids();
            }
            7..=8 => _ = history.undo(&mut prj),
            _ => _ = history.redo(&mut prj),
        }
        assert!(all_three_agree(&prj), "after step {step}");
        super::commit(&mut history, &prj);
        assert!(all_three_agree(history.committed()), "committed after step {step}");
    }
}

// ---- Harnesses and cable accessories name their devices by id ----

/// The kind, the device tag and the bound id of every device text of the harnesses and the cable
/// accessories (a connection point by its tag part).
fn harness_holders(prj: &Project) -> Vec<(&'static str, String, Option<u64>)> {
    let mut v = Vec::new();
    for h in &prj.harnesses {
        for c in h.connections.iter().flatten() {
            v.push(("connection", point_tag(c).to_string(), c.id()));
        }
        for c in h.nodes.iter().flat_map(|n| &n.connectors) {
            v.push(("connector", c.to_string(), c.id()));
        }
        for e in &h.ends {
            v.push(("end", e.device.clone(), e.device_ref.id()));
        }
    }
    for a in &prj.field.accessories {
        v.push(("accessory", a.at.clone(), a.at_device.id()));
    }
    v.retain(|h| !h.1.is_empty());
    v
}

/// The demo project whose door harness -WH1 has its connectors -S1 and -P1 at a node, an end
/// treatment at -S1, and whose motor cable -W1 has a gland at -M1.
fn harnessed() -> Project {
    let mut prj = sample::demo_project();
    let h = prj.harnesses.iter_mut().find(|h| h.tag == "-WH1").unwrap();
    h.nodes.push(openecraft_core::model::harness::Node { id: "N1".into(), connectors: vec!["-S1".into(), "-P1".into()], ..Default::default() });
    h.ends.push(openecraft_core::model::harness::End { device: "-S1".into(), terminal: "CRIMP".into(), ..Default::default() });
    prj.field.accessories.push(openecraft_core::model::field::Accessory { id: 1, cable: "-W1".into(), at: "-M1".into(), count: 1, ..Default::default() });
    prj.sync_device_ids();
    prj
}

fn four_agree(prj: &Project) -> bool {
    prj.refs_agree() == (true, true, true, true)
}

/// The texts of the connections of -WH1.
fn wh1(prj: &Project) -> Vec<[String; 2]> {
    prj.harnesses.iter().find(|h| h.tag == "-WH1").unwrap().connections.iter().map(openecraft_core::harness::texts).collect()
}

#[test]
fn every_example_agrees_on_its_harnesses_after_building_and_reading_and_its_exchange_form_is_unchanged() {
    let mut bound = 0;
    for (key, prj) in examples().into_iter().chain([("demo", sample::demo_project()), ("harnessed", harnessed())]) {
        assert!(prj.refs_agree().3, "{key} built");
        let mut unbound = Project::from_json(&prj.to_json()).unwrap();
        for h in &mut unbound.harnesses {
            h.ends.iter_mut().for_each(|e| e.device_ref = Default::default());
            h.connections.iter_mut().flatten().for_each(|c| *c = c.to_string().into());
            h.nodes.iter_mut().flat_map(|n| &mut n.connectors).for_each(|c| *c = c.to_string().into());
        }
        unbound.field.accessories.iter_mut().for_each(|a| a.at_device = Default::default());
        assert!(harness_holders(&unbound).iter().all(|h| h.2.is_none()), "{key}: unbound");
        assert_eq!(prj.to_json(), unbound.to_json(), "{key}");
        assert_eq!(prj, unbound, "{key}: ids take no part in ==");
        let back = Project::from_json(&prj.to_json()).unwrap();
        assert!(back.refs_agree().3, "{key} read");
        assert_eq!(harness_holders(&back), harness_holders(&prj), "{key} read: the same holders are bound");
        for (kind, tag, id) in harness_holders(&back) {
            assert_eq!(id, back.names.get(tag.as_str()).copied(), "{key} {kind} {tag}");
        }
        if key != "harnessed" {
            bound += harness_holders(&prj).iter().filter(|h| h.2.is_some()).count();
        }
    }
    assert!(bound > 0, "an example or the demo has a bound harness holder");
}

#[test]
fn the_harness_fixture_binds_connections_connectors_ends_and_accessories() {
    let prj = harnessed();
    assert!(four_agree(&prj));
    let holders = harness_holders(&prj);
    for kind in ["connection", "connector", "end", "accessory"] {
        assert!(holders.iter().any(|h| h.0 == kind && h.2.is_some()), "{kind}: {holders:?}");
    }
    // A connection point that names no device (a potential, an interruption) stays unbound.
    let mut prj = prj;
    prj.harnesses[0].connections.push(["=L1".into(), "»X1".into()]);
    prj.sync_device_ids();
    assert!(prj.harnesses[0].connections.last().unwrap().iter().all(|c| c.id().is_none()));
    assert!(four_agree(&prj));
}

#[test]
fn renaming_a_device_row_shows_the_new_tag_on_its_harness_and_accessories_keeping_the_pins_and_the_key_order() {
    let mut prj = harnessed();
    let s1 = prj.names["-S1"];
    let before = wh1(&prj);
    // -S1 sorts before the other end of its connections; -Z1 after it.
    assert!(before.iter().any(|c| point_tag(&c[0]) == "-S1"));
    prj.names.rename("-S1", "-Z1");
    prj.names.rename("-M1", "-M9");
    assert!(!prj.refs_agree().3, "the texts are behind the rows");
    prj.refresh_device_tags();
    assert!(prj.refs_agree().3);
    let shown: Vec<_> = harness_holders(&prj).into_iter().filter(|h| h.2 == Some(s1)).collect();
    for kind in ["connection", "connector", "end"] {
        assert!(shown.iter().any(|h| h.0 == kind), "{kind}: {shown:?}");
    }
    assert!(shown.iter().all(|h| h.1 == "-Z1"), "{shown:?}");
    assert_eq!(prj.field.accessories[0].at, "-M9");
    let after = wh1(&prj);
    let renamed = |c: &[String; 2]| c.clone().map(|e| e.strip_prefix("-S1:").map_or(e.clone(), |pin| format!("-Z1:{pin}")));
    for c in &before {
        let k = openecraft_core::harness::key(&renamed(c)[0], &renamed(c)[1]);
        assert!(after.contains(&k), "{c:?} kept its pins and is found under its key");
        assert_eq!(openecraft_core::harness::of(&prj, &k[1], &k[0]), "-WH1");
    }
    assert!(after.iter().all(|c| *c == openecraft_core::harness::key(&c[0], &c[1])), "{after:?}");
}

/// The schematic and the harness follow a device renamed in its row alone (a names patch of
/// another client): the harness connections are still those of the schematic.
#[test]
fn a_device_renamed_in_its_row_leaves_no_harness_connection_stale() {
    use openecraft_core::engine::{Op, Patch};
    let before = harnessed();
    assert!(openecraft_core::harness::stale(&before, &openecraft_core::analysis::Analysis::build(&before)).is_empty());
    let mut after = before.clone();
    after.names.rename("-S1", "-Z1");
    let patch = Patch::between(&before, &after).unwrap();
    let mut prj = before.clone();
    Op::Rebase(Box::new(patch)).apply(&mut prj).unwrap();
    assert!(four_agree(&prj));
    assert!(wh1(&prj).iter().any(|c| point_tag(&c[1]) == "-Z1"));
    assert_eq!(openecraft_core::harness::stale(&prj, &openecraft_core::analysis::Analysis::build(&prj)), vec![]);
}

#[test]
fn the_rename_of_a_device_moves_its_harness_references_and_keeps_the_agreement_with_no_sync() {
    let mut prj = harnessed();
    let (s, m) = (prj.names["-S1"], prj.names["-M1"]);
    openecraft_core::ops::rename_device(&mut prj, "-S1", "-S7");
    openecraft_core::ops::rename_device(&mut prj, "-M1", "-M7");
    assert!(four_agree(&prj));
    assert!(harness_holders(&prj).iter().filter(|h| h.2 == Some(s)).all(|h| h.1 == "-S7"));
    assert_eq!((prj.field.accessories[0].at.as_str(), prj.field.accessories[0].at_device.id()), ("-M7", Some(m)));
    // A rename into a device that exists merges: the holders join that device.
    let p1 = prj.names["-P1"];
    openecraft_core::ops::rename_device(&mut prj, "-S7", "-P1");
    assert!(four_agree(&prj));
    assert!(harness_holders(&prj).iter().filter(|h| h.1 == "-P1").all(|h| h.2 == Some(p1)));
}

#[test]
fn entering_an_existing_tag_into_a_harness_or_an_accessory_joins_that_device() {
    let mut prj = harnessed();
    let k = prj.names["-K1"];
    let h = &mut prj.harnesses[0];
    h.ends[0].set_device("-K1");
    h.nodes[0].connectors[1].set("-K1");
    prj.field.accessories[0].set_at("-K1");
    let typed = |prj: &Project| [prj.harnesses[0].ends[0].device_ref.id(), prj.harnesses[0].nodes[0].connectors[1].id(), prj.field.accessories[0].at_device.id()];
    assert_eq!(typed(&prj), [None; 3], "the setters leave them unbound");
    prj.sync_device_ids();
    assert_eq!(typed(&prj), [Some(k); 3]);
    // A tag without a row stays unbound.
    prj.field.accessories[0].set_at("-NOROW");
    prj.sync_device_ids();
    assert_eq!(prj.field.accessories[0].at_device.id(), None);
    assert!(four_agree(&prj));
}

#[test]
fn a_harness_text_that_bypassed_the_setter_is_repaired() {
    let mut prj = harnessed();
    prj.harnesses[0].ends[0].device = "-P2".into();
    prj.field.accessories[0].at = "-X1".into();
    assert!(!prj.refs_agree().3);
    let v = openecraft_core::verify::verify_with(&prj, &openecraft_core::analysis::Analysis::build(&prj));
    assert!(v.findings.iter().any(|i| i.message == "A harness or a cable accessory shows a tag other than the name of its device"), "{:?}", v.findings);
    let done = openecraft_core::verify::repair(&mut prj);
    assert!(done.iter().any(|d| d == "Harnesses and cable accessories bound to the device of their tag"), "{done:?}");
    assert!(four_agree(&prj));
    assert_eq!(prj.harnesses[0].ends[0].device_ref.id(), prj.names.get("-P2").copied());
    assert_eq!(prj.field.accessories[0].at_device.id(), prj.names.get("-X1").copied());
}

/// A device renamed only in its row by a patch of the names alone, forward and back, and by
/// whole-field ops of the pages, the layout, the harnesses or the field and the names in either order.
#[test]
fn a_harness_field_or_names_change_decides_the_text_forward_and_back() {
    use openecraft_core::engine::{FieldValue, Op, Patch, TypedOp};
    use std::sync::Arc;
    let before = harnessed();
    let (s1, m1) = (before.names["-S1"], before.names["-M1"]);
    let n = harness_holders(&before).iter().filter(|h| h.2 == Some(s1) || h.2 == Some(m1)).count();
    let bound = |prj: &Project, suffix: &str| harness_holders(prj).iter().filter(|h| (h.2 == Some(s1) && h.1 == format!("-S1{suffix}")) || (h.2 == Some(m1) && h.1 == format!("-M1{suffix}"))).count();
    let check = |prj: &Project, shows: &str, gone: &str, what: &str| {
        assert!(four_agree(prj), "{what}");
        assert_eq!((bound(prj, shows), bound(prj, gone)), (n, 0), "{what}: {:?}", harness_holders(prj));
        assert!(wh1(prj).iter().all(|c| *c == openecraft_core::harness::key(&c[0], &c[1])), "{what}: key order");
        // The symbols of the devices, on pages no op set, keep them too.
        assert!(symbols(prj).filter(|s| s.device.id() == Some(s1)).count() > 0, "{what}: symbols of -S1");
    };
    let mut after = before.clone();
    after.names.rename("-S1", "-S1X");
    after.names.rename("-M1", "-M1X");
    let patch = Patch::between(&before, &after).unwrap();
    let mut prj = before.clone();
    Op::Rebase(Box::new(patch.clone())).apply(&mut prj).unwrap();
    check(&prj, "X", "", "names patch forward");
    Op::Rebase(Box::new(patch.inverse())).apply(&mut prj).unwrap();
    check(&prj, "", "X", "names patch back");
    let mut both = before.clone();
    openecraft_core::ops::rename_device(&mut both, "-S1", "-S1Y");
    openecraft_core::ops::rename_device(&mut both, "-M1", "-M1Y");
    // A field the ops put leaves the holders of the fields no op sets, whose texts are behind the
    // names op of the step, with their ids (all four were unbound when the whole project was bound
    // by text after a names op).
    for field in ["pages", "layout", "harnesses", "field"] {
        for order in [[true, false], [false, true]] {
            let value = |p: &Project| match field {
                "pages" => FieldValue::pages(p.pages.clone()),
                "layout" => FieldValue::layout(p.layout.clone()),
                "harnesses" => FieldValue::harnesses(p.harnesses.clone()),
                _ => FieldValue::field(p.field.clone()),
            };
            let ops: Vec<TypedOp> = order
                .iter()
                .map(|first| {
                    let (b, a) = if *first { (value(&before), value(&both)) } else { (FieldValue::names(before.names.clone()), FieldValue::names(both.names.clone())) };
                    TypedOp::SetField { before: Arc::new(b), after: Arc::new(a) }
                })
                .collect();
            let mut prj = before.clone();
            ops.iter().for_each(|op| Op::Typed(op.clone()).apply(&mut prj).unwrap());
            prj.settle_device_refs();
            // The other field is not set by these ops: its holders follow the names row.
            check(&prj, "Y", "", &format!("{field} forward {order:?}"));
            ops.iter().rev().for_each(|op| Op::Typed(op.inverse()).apply(&mut prj).unwrap());
            prj.settle_device_refs();
            check(&prj, "", "Y", &format!("{field} back {order:?}"));
        }
    }
}

#[test]
fn a_snapshot_keeps_its_harness_texts_when_the_project_renames_a_device() {
    let mut prj = harnessed();
    let mut history = History::new(&prj);
    let snapshot = prj.clone();
    openecraft_core::ops::rename_device(&mut prj, "-S1", "-S1Q");
    assert!(harness_holders(&snapshot).iter().any(|h| h.1 == "-S1") && harness_holders(&snapshot).iter().all(|h| h.1 != "-S1Q"));
    assert!(snapshot.refs_agree().3);
    super::commit(&mut history, &prj);
    assert!(history.committed().refs_agree().3);
    assert!(harness_holders(history.committed()).iter().all(|h| h.1 != "-S1"));
    history.undo(&mut prj);
    assert!(four_agree(&prj));
    assert!(harness_holders(&prj).iter().any(|h| h.1 == "-S1"));
    history.redo(&mut prj);
    assert!(four_agree(&prj));
    assert!(harness_holders(&prj).iter().all(|h| h.1 != "-S1"));
}

/// Text and id of every harness and accessory holder agree after every step of a random run:
/// connectors, ends and accessories typed, connections assigned and removed, devices renamed
/// (also into each other), a text that bypasses the setter, undo and redo; no sync after a rename.
#[test]
fn id_and_text_of_the_harnesses_agree_after_every_step_of_a_random_run() {
    let mut prj = harnessed();
    let mut history = History::new(&prj);
    let mut seed = 17u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for step in 0..400 {
        let tags: Vec<String> = prj.names.keys().cloned().collect();
        let tag = if next() % 3 > 0 { tags[next() % tags.len()].clone() } else { format!("-HL{step}") };
        match next() % 13 {
            0 => {
                let n = prj.harnesses[0].nodes[0].connectors.len();
                if n > 0 && next() % 2 == 0 {
                    let i = next() % n;
                    prj.harnesses[0].nodes[0].connectors[i].set(tag);
                } else {
                    prj.harnesses[0].nodes[0].connectors.push(tag.into());
                }
                prj.sync_device_ids();
            }
            1 => {
                let n = prj.harnesses[0].ends.len();
                prj.harnesses[0].ends[next() % n].set_device(tag);
                prj.sync_device_ids();
            }
            2 => {
                prj.field.accessories[0].set_at(tag);
                prj.sync_device_ids();
            }
            3 => {
                // Remove one connection and assign one by text, so the list keeps its length.
                let k = wh1(&prj);
                if !k.is_empty() {
                    let c = &k[next() % k.len()];
                    openecraft_core::harness::assign(&mut prj, &c[0], &c[1], "");
                }
                openecraft_core::harness::assign(&mut prj, &format!("{tag}:{step}"), "-X1:1", "-WH1");
                prj.sync_device_ids();
            }
            4 | 5 => {
                let old = tags[next() % tags.len()].clone();
                let new = if next() % 3 == 0 { tags[next() % tags.len()].clone() } else { format!("{old}x") };
                if openecraft_core::ops::rename_problem(&prj, &old, &new).is_none() {
                    openecraft_core::ops::rename_device(&mut prj, &old, &new);
                }
            }
            6 => {
                prj.harnesses[0].ends[0].device = format!("-HD{step}");
                prj.sync_device_ids();
            }
            7 | 8 => _ = history.undo(&mut prj),
            9 | 10 => _ = history.redo(&mut prj),
            _ => {
                let mut names = prj.names.clone();
                let old = tags[next() % tags.len()].clone();
                if !names.contains_key(format!("{old}r").as_str()) {
                    names.rename(&old, &format!("{old}r"));
                    prj.names = names;
                    prj.settle_device_refs();
                }
            }
        }
        assert!(four_agree(&prj), "after step {step}");
        assert!(wh1(&prj).iter().all(|c| *c == openecraft_core::harness::key(&c[0], &c[1])), "key order after step {step}");
        super::commit(&mut history, &prj);
        assert!(four_agree(history.committed()), "committed after step {step}");
    }
}

/// Two devices with panel items swap their tags in one step (as a renumbering does through
/// temporary names); taking the ops of the step back gives every item its own device, text and id.
#[test]
fn undoing_a_swap_of_two_device_tags_gives_each_panel_item_its_own_device_back() {
    use openecraft_core::engine::{diff, Op};
    let before = laid_out();
    let (k, f) = (before.names["-K1"], before.names["-F1"]);
    let mut after = before.clone();
    openecraft_core::ops::rename_device(&mut after, "-K1", "-KTMP");
    openecraft_core::ops::rename_device(&mut after, "-F1", "-K1");
    openecraft_core::ops::rename_device(&mut after, "-KTMP", "-F1");
    let (ik, i_f) = (item_of(&before, "-K1"), item_of(&before, "-F1"));
    let shows = |prj: &Project, i: usize| {
        let it = &prj.layout.enclosures[0].items[i];
        (it.tag.clone(), it.device.id())
    };
    assert_eq!((shows(&after, ik), shows(&after, i_f)), (("-F1".into(), Some(k)), ("-K1".into(), Some(f))));
    let ops = diff(&before, &after);
    assert!(ops.iter().any(|op| matches!(op, openecraft_core::engine::TypedOp::SetField { after, .. } if after.name() == "layout")));
    let mut prj = after.clone();
    ops.iter().rev().for_each(|op| Op::Typed(op.inverse()).apply(&mut prj).unwrap());
    prj.settle_device_refs();
    assert_eq!((shows(&prj, ik), shows(&prj, i_f)), (("-K1".into(), Some(k)), ("-F1".into(), Some(f))));
    assert_eq!(layout_holders(&prj), layout_holders(&before));
    assert!(all_three_agree(&prj));
}

#[test]
fn a_tag_whose_first_cable_has_no_usable_id_binds_no_holder() {
    for first in [0, 1] {
        let mut prj = cabled_project();
        let w1 = cable_id(&prj, "-WT1");
        // A cable with the tag -WT1 before the others, with no id or with the id of -WT2.
        let id = if first == 0 { 0 } else { cable_id(&prj, "-WT2") };
        prj.cables.insert(0, openecraft_core::model::Cable { id, tag: "-WT1".into(), ..Default::default() });
        prj.settle_device_refs();
        assert_eq!(prj.cable("-WT1").map(|c| c.id), Some(id));
        let holders = cable_holders(&prj);
        assert!(holders.iter().filter(|h| h.1 == "-WT1").all(|h| h.2.is_none()), "{first}: no holder binds to the later cable {w1}: {holders:?}");
        assert!(holders.iter().any(|h| h.1 == "-WT1"));
        assert!(prj.refs_agree().1, "{first}");
    }
}

/// Two devices with harness holders and a cable accessory swap their tags in one step; taking the
/// ops of the step back gives every connection, connector, end and accessory its own device back.
#[test]
fn undoing_a_swap_of_two_device_tags_gives_each_harness_holder_its_own_device_back() {
    use openecraft_core::engine::{diff, Op, TypedOp};
    let before = harnessed();
    let mut after = before.clone();
    openecraft_core::ops::rename_device(&mut after, "-S1", "-STMP");
    openecraft_core::ops::rename_device(&mut after, "-M1", "-S1");
    openecraft_core::ops::rename_device(&mut after, "-STMP", "-M1");
    assert_ne!(harness_holders(&after), harness_holders(&before));
    let ops = diff(&before, &after);
    for field in ["harnesses", "field"] {
        assert!(ops.iter().any(|op| matches!(op, TypedOp::SetField { after, .. } if after.name() == field)), "{field}");
    }
    let mut prj = after.clone();
    ops.iter().rev().for_each(|op| Op::Typed(op.inverse()).apply(&mut prj).unwrap());
    prj.settle_device_refs();
    assert_eq!(harness_holders(&prj), harness_holders(&before));
    assert!(four_agree(&prj));
}

/// A stored connection out of key order (edited by hand or written by another tool) keeps its
/// order when no end of it changes, so settling a step leaves it as the working copy has it; a
/// renamed end puts it in key order.
#[test]
fn settling_reorders_only_the_connections_whose_ends_changed() {
    let mut prj = harnessed();
    prj.harnesses[0].connections.push(["-X1:1".into(), "-K1:13".into()]);
    prj.sync_device_ids();
    let last = |prj: &Project| prj.harnesses[0].connections.last().unwrap().clone().map(|c| c.to_string());
    assert!(prj.harnesses[0].connections.last().unwrap().iter().all(|c| c.id().is_some()));
    let before = prj.clone();
    prj.settle_device_refs();
    assert_eq!(prj.harnesses[0].connections, before.harnesses[0].connections);
    assert_eq!(last(&prj), ["-X1:1", "-K1:13"]);
    prj.names.rename("-X1", "-A9");
    prj.settle_device_refs();
    assert_eq!(last(&prj), ["-A9:1", "-K1:13"]);
    prj.names.rename("-A9", "-Z9");
    prj.settle_device_refs();
    assert_eq!(last(&prj), ["-K1:13", "-Z9:1"]);
}

/// Renaming a device puts only the connections with an end at it in key order: a stored
/// connection out of key order that does not reach the device keeps its order.
#[test]
fn renaming_a_device_reorders_only_the_connections_at_it() {
    let mut prj = harnessed();
    prj.harnesses[0].connections.push(["-X1:1".into(), "-K1:13".into()]);
    prj.sync_device_ids();
    let last = |prj: &Project| prj.harnesses[0].connections.last().unwrap().clone().map(|c| c.to_string());
    openecraft_core::ops::rename_device(&mut prj, "-S1", "-S9");
    assert_eq!(last(&prj), ["-X1:1", "-K1:13"]);
    openecraft_core::ops::rename_device(&mut prj, "-X1", "-Z9");
    assert_eq!(last(&prj), ["-K1:13", "-Z9:1"]);
    assert!(four_agree(&prj));
}

// ---- Loops, safety subsystems, change requests and inspection records name their devices by id ----

/// The kind, the text and the bound id of every device the side tables list.
fn side_holders(prj: &Project) -> Vec<(&'static str, String, Option<u64>)> {
    let mut v = Vec::new();
    for t in prj.pct_loops.iter().flat_map(|l| &l.devices) {
        v.push(("loop", t.to_string(), t.id()));
    }
    for s in prj.electrical.safety.iter().flat_map(|f| &f.subsystems) {
        v.extend(s.devices.iter().map(|t| ("channel", t.to_string(), t.id())));
        v.extend(s.channel2.iter().map(|t| ("channel2", t.to_string(), t.id())));
    }
    for t in prj.review.requests.iter().flat_map(|r| &r.devices) {
        v.push(("request", t.to_string(), t.id()));
    }
    v.extend(prj.inspection.results.iter().map(|r| ("circuit", r.circuit.to_string(), r.circuit.id())));
    v.extend(prj.inspection.sources.iter().map(|s| ("source", s.device.to_string(), s.device.id())));
    // Part 2: per-device records.
    let mut push = |kind: &'static str, t: &DeviceText| v.push((kind, t.to_string(), t.id()));
    for g in &prj.fluid.groups {
        push("group", &g.tag);
        g.members.iter().for_each(|t| push("member", t));
    }
    prj.fluid.links.values().flatten().for_each(|t| push("link", t));
    prj.plc.stations.iter().for_each(|s| push("station", &s.tag));
    for pl in prj.layout.manufacturing.bars.iter().filter_map(|b| b.place.as_ref()) {
        push("joint", &pl.start_joint);
        push("joint", &pl.end_joint);
    }
    for a in prj.layout.plot.solar.iter().chain(prj.layout.buildings.iter().flat_map(|b| b.roofs.iter().flat_map(|r| &r.solar))) {
        push("pv", &a.device);
        push("earthing", &a.earthing);
        push("combiner", &a.combiner);
        a.strings.iter().for_each(|s| push("inverter", &s.inverter));
    }
    prj.layout.buildings.iter().flat_map(|b| &b.electrodes).for_each(|e| push("electrode", &e.busbar));
    for m in &prj.simulation.motions {
        m.forward.iter().chain(&m.back).for_each(|t| push("motion", t));
        m.switches.iter().for_each(|c| push("cam", &c.device));
    }
    prj.simulation.scenarios.iter().flat_map(|s| &s.steps).filter_map(|s| s.device()).for_each(|t| push("step", t));
    v.retain(|h| !h.1.is_empty());
    v
}

/// The demo project with a loop listing -K1 and -S1, a safety subsystem with -S1 and -K1 on its two
/// channels, a change request naming -M1 and a tag without a device, and inspection records of -F1 and -T1.
fn side_tabled() -> Project {
    use openecraft_core::model::{inspection, process, review, safety};
    let mut prj = sample::demo_project();
    prj.pct_loops.push(process::PctLoop { name: "101".into(), devices: vec!["-K1".into(), "-S1".into()], ..Default::default() });
    let sub = safety::Subsystem { name: "Stop".into(), devices: vec!["-S1".into()], channel2: vec!["-K1".into()], ..Default::default() };
    prj.electrical.safety.push(safety::SafetyFunction { name: "SF1".into(), subsystems: vec![sub], ..Default::default() });
    prj.review.requests.push(review::ChangeRequest { id: 900, rev: 1, number: "CR-1".into(), devices: vec!["-M1".into(), "-NOROW".into()], ..Default::default() });
    prj.inspection.results.push(inspection::TestResult { circuit: "-F1".into(), rev: 1, ..Default::default() });
    prj.inspection.sources.push(inspection::SourceResult { device: "-T1".into(), rev: 1, ..Default::default() });
    side_tabled_2(&mut prj);
    prj.sync_device_ids();
    // The station raises the format the project is written in.
    prj.format = prj.file_format();
    prj
}

/// Part 2: a fluid group -K1 of -S1 and a member without a device, -QM1 linked to -K1 and -M1, a PLC station
/// headed by -S1, a copper bar joined to -K1 and to bar L2, a solar array of -M1 earthed at -S1 with combiner
/// and inverter -K1, an earth electrode at -S1, a motion and a scenario of -K1, -M1 and -S1.
fn side_tabled_2(prj: &mut Project) {
    use openecraft_core::model::{electrofluid, manufacturing, panel, plc_hw, simulation};
    let [bar, string, pv, electrode, building, station]: [u64; 6] = std::array::from_fn(|_| prj.new_id());
    prj.fluid.groups.push(electrofluid::DeviceGroup { tag: "-K1".into(), members: vec!["-S1".into(), "-NOGRP".into()], ..Default::default() });
    prj.fluid.links.insert("-QM1".into(), vec!["-K1".into(), "-M1".into()]);
    prj.plc.stations.push(plc_hw::Station { id: station, name: "ST9".into(), tag: "-S1".into(), ..Default::default() });
    let place = manufacturing::BarPlace { start_joint: "-K1".into(), end_joint: "L2".into(), ..Default::default() };
    prj.layout.manufacturing.bars.push(manufacturing::CopperBar { id: bar, name: "L9".into(), place: Some(place), ..Default::default() });
    let string = panel::PvString { id: string, name: "S1".into(), inverter: "-K1".into(), ..Default::default() };
    prj.layout.plot.solar.push(panel::PvArray { id: pv, device: "-M1".into(), earthing: "-S1".into(), combiner: "-K1".into(), strings: vec![string], ..Default::default() });
    let electrode = panel::Electrode { id: electrode, busbar: "-S1".into(), ..Default::default() };
    prj.layout.buildings.push(panel::Building { id: building, name: "B9".into(), electrodes: vec![electrode], ..Default::default() });
    let cam = simulation::Cam { device: "-S1".into(), from: 90.0, to: 100.0 };
    prj.simulation.motions.push(simulation::Motion { name: "Slide".into(), forward: vec!["-K1".into()], back: vec!["-M1".into()], switches: vec![cam], ..Default::default() });
    let steps = vec![simulation::Step::Set { device: "-S1".into(), on: true }, simulation::Step::Expect { device: "-K1".into(), state: simulation::Expected::On }, simulation::Step::Fault { device: "-M1".into(), fault: None }];
    prj.simulation.scenarios.push(simulation::Scenario { name: "Start".into(), steps, ..Default::default() });
}

fn with_sides_agree(prj: &Project) -> bool {
    four_agree(prj) && prj.side_refs_agree()
}

/// Whether every holder bound to `id` shows `tag` and there is at least one.
fn shows(prj: &Project, id: u64, tag: &str) -> bool {
    let bound: Vec<_> = side_holders(prj).into_iter().filter(|h| h.2 == Some(id)).collect();
    !bound.is_empty() && bound.iter().all(|h| h.1 == tag)
}

#[test]
fn the_side_tables_are_bound_after_building_and_reading_and_their_exchange_form_is_unchanged() {
    for (key, prj) in examples().into_iter().chain([("side_tabled", side_tabled())]) {
        assert!(prj.side_refs_agree(), "{key} built");
        let mut unbound = Project::from_json(&prj.to_json()).unwrap();
        unbound.unbind_devices();
        assert!(side_holders(&unbound).iter().all(|h| h.2.is_none()), "{key}: unbound");
        assert_eq!(prj.to_json(), unbound.to_json(), "{key}");
        assert_eq!(prj, unbound, "{key}: ids take no part in ==");
        let back = Project::from_json(&prj.to_json()).unwrap();
        assert!(back.side_refs_agree(), "{key} read");
        assert_eq!(side_holders(&back), side_holders(&prj), "{key} read: the same holders are bound");
        for (kind, tag, id) in side_holders(&back) {
            assert_eq!(id, back.names.get(tag.as_str()).copied(), "{key} {kind} {tag}");
        }
    }
    let holders = side_holders(&side_tabled());
    for kind in ["loop", "channel", "channel2", "request", "circuit", "source", "group", "member", "link", "station", "joint", "pv", "earthing", "combiner", "inverter", "electrode", "motion", "cam", "step"] {
        assert!(holders.iter().any(|h| h.0 == kind && h.2.is_some()), "{kind}: {holders:?}");
    }
    assert!(holders.iter().any(|h| h.1 == "-NOROW" && h.2.is_none()), "a tag without a device stays unbound");
    assert!(holders.iter().any(|h| h.1 == "-NOGRP" && h.2.is_none()) && holders.iter().any(|h| h.1 == "L2" && h.2.is_none()), "a member without a device and a joint to a bar stay unbound");
}

#[test]
fn the_old_file_form_of_the_side_tables_round_trips_unchanged() {
    let prj = side_tabled();
    let json = prj.to_json();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["pct_loops"][0]["devices"], serde_json::json!(["-K1", "-S1"]));
    assert_eq!(value["review"]["requests"][0]["devices"], serde_json::json!(["-M1", "-NOROW"]));
    assert_eq!(value["inspection"]["results"][0]["circuit"], "-F1");
    assert_eq!(value["inspection"]["sources"][0]["device"], "-T1");
    assert_eq!(value["fluid"]["groups"][0]["tag"], "-K1");
    assert_eq!(value["fluid"]["groups"][0]["members"], serde_json::json!(["-S1", "-NOGRP"]));
    assert_eq!(value["fluid"]["links"], serde_json::json!({"-QM1": ["-K1", "-M1"]}));
    assert_eq!(value["plc"]["stations"][0]["tag"], "-S1");
    let bar = value["layout"]["manufacturing"]["bars"].as_array().unwrap().iter().find(|b| b["name"] == "L9").unwrap();
    assert_eq!((&bar["place"]["start_joint"], &bar["place"]["end_joint"]), (&serde_json::json!("-K1"), &serde_json::json!("L2")));
    let pv = value["layout"]["plot"]["solar"].as_array().unwrap().last().unwrap();
    assert_eq!([&pv["device"], &pv["earthing"], &pv["combiner"], &pv["strings"][0]["inverter"]], [&serde_json::json!("-M1"), &serde_json::json!("-S1"), &serde_json::json!("-K1"), &serde_json::json!("-K1")]);
    let building = value["layout"]["buildings"].as_array().unwrap().last().unwrap();
    assert_eq!(building["electrodes"][0]["busbar"], "-S1");
    let motion = value["simulation"]["motions"].as_array().unwrap().last().unwrap();
    assert_eq!((&motion["forward"], &motion["back"], &motion["switches"][0]["device"]), (&serde_json::json!(["-K1"]), &serde_json::json!(["-M1"]), &serde_json::json!("-S1")));
    let steps = &value["simulation"]["scenarios"].as_array().unwrap().last().unwrap()["steps"];
    assert_eq!(steps[0], serde_json::json!({"Set": {"device": "-S1", "on": true}}));
    // An empty device of a solar array or an electrode is left out as before.
    let mut empty = prj.clone();
    empty.layout.plot.solar.last_mut().unwrap().combiner.set("");
    let value: serde_json::Value = serde_json::from_str(&empty.to_json()).unwrap();
    assert!(value["layout"]["plot"]["solar"].as_array().unwrap().last().unwrap().get("combiner").is_none());
    assert_eq!(Project::from_json(&json).unwrap().to_json(), json);
}

#[test]
fn renaming_a_device_row_shows_the_new_tag_in_the_side_tables() {
    let mut prj = side_tabled();
    let (k1, f1) = (prj.names["-K1"], prj.names["-F1"]);
    prj.names.rename("-K1", "-K9");
    prj.names.rename("-F1", "-F9");
    assert!(!prj.side_refs_agree(), "the texts are behind the rows");
    prj.refresh_device_tags();
    assert!(with_sides_agree(&prj));
    assert!(shows(&prj, k1, "-K9") && shows(&prj, f1, "-F9"));
}

#[test]
fn the_rename_of_a_device_moves_the_side_tables_and_a_merge_joins_the_other_device() {
    let mut prj = side_tabled();
    let (k1, m1) = (prj.names["-K1"], prj.names["-M1"]);
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K7");
    openecraft_core::ops::rename_device(&mut prj, "-M1", "-M7");
    assert!(with_sides_agree(&prj));
    assert!(shows(&prj, k1, "-K7") && shows(&prj, m1, "-M7"));
    assert_eq!(prj.review.requests[0].rev, 2, "a request that named the device gets a new revision");
    let s1 = prj.names["-S1"];
    openecraft_core::ops::rename_device(&mut prj, "-K7", "-S1");
    assert!(with_sides_agree(&prj));
    assert!(side_holders(&prj).iter().filter(|h| h.1 == "-S1").all(|h| h.2 == Some(s1)));
    assert!(side_holders(&prj).iter().all(|h| h.2 != Some(k1)));
}

/// Decision 10 of plan 2.2: a placed function retagged leaves its device. The sole function of a device moved to a
/// free tag renames the device, so the side tables follow; a function of a device with others leaves them with it.
#[test]
fn retagging_a_placed_function_moves_the_side_tables_only_when_the_device_is_renamed() {
    let mut prj = side_tabled();
    let functions = |prj: &Project, tag: &str| prj.pages.iter().flat_map(|pg| &pg.symbols).filter(|s| s.tag == tag).map(|s| s.id).collect::<Vec<_>>();
    let (k1, t1) = (prj.names["-K1"], prj.names["-T1"]);
    assert_eq!(functions(&prj, "-T1").len(), 1, "-T1 has one function");
    let t1_function = functions(&prj, "-T1")[0];
    assert!(openecraft_core::placement_ops::retag(&mut prj, t1_function, "-T8").unwrap());
    prj.sync_device_ids();
    assert!(with_sides_agree(&prj));
    assert_eq!(prj.names.get("-T8"), Some(&t1), "the device is renamed and keeps its id");
    assert!(shows(&prj, t1, "-T8"));
    let contact = *functions(&prj, "-K1").last().unwrap();
    assert!(functions(&prj, "-K1").len() > 1);
    assert!(openecraft_core::placement_ops::retag(&mut prj, contact, "-K8").unwrap());
    prj.sync_device_ids();
    assert!(with_sides_agree(&prj));
    assert!(shows(&prj, k1, "-K1"), "the device -K1 stays in the loop and the safety function");
}

#[test]
fn deleting_a_device_leaves_its_tag_in_the_side_tables_unbound() {
    let mut prj = side_tabled();
    let m1 = prj.names["-M1"];
    for pg in &mut prj.pages {
        pg.symbols.retain(|s| s.tag != "-M1");
    }
    prj.devices.remove("-M1");
    prj.layout.enclosures.iter_mut().for_each(|e| e.items.retain(|it| it.tag != "-M1"));
    prj.sync_device_ids();
    assert!(!prj.names.contains_key("-M1"));
    assert!(with_sides_agree(&prj));
    assert!(side_holders(&prj).iter().any(|h| h.1 == "-M1" && h.2.is_none()));
    assert!(side_holders(&prj).iter().all(|h| h.2 != Some(m1)));
}

#[test]
fn entering_a_tag_into_a_side_table_joins_that_device_and_an_edit_keeps_the_ids_of_the_others() {
    let mut prj = side_tabled();
    let (k1, s1, p1) = (prj.names["-K1"], prj.names["-S1"], prj.names["-P1"]);
    // A list edited in a form or a command: the tags that stay keep their ids.
    prj.names.rename("-K1", "-K5");
    openecraft_core::model::device_ref::set_texts(&mut prj.pct_loops[0].devices, ["-P1".to_string(), "-K1".into(), "-S1".into()]);
    let ids: Vec<_> = prj.pct_loops[0].devices.iter().map(|t| t.id()).collect();
    assert_eq!(ids, [None, Some(k1), Some(s1)]);
    prj.names.rename("-K5", "-K1");
    prj.sync_device_ids();
    assert_eq!(prj.pct_loops[0].devices.iter().map(|t| t.id()).collect::<Vec<_>>(), [Some(p1), Some(k1), Some(s1)]);
    prj.inspection.results[0].circuit.set("-K1");
    prj.sync_device_ids();
    assert_eq!(prj.inspection.results[0].circuit.id(), Some(k1));
    assert!(with_sides_agree(&prj));
}

#[test]
fn a_side_table_bound_to_another_device_is_repaired() {
    let mut prj = side_tabled();
    let k1 = prj.names["-K1"];
    // A row renamed without the walk that follows it: the texts are behind the row.
    prj.names.rename("-S1", "-S5");
    assert!(!prj.side_refs_agree());
    let v = openecraft_core::verify::verify_with(&prj, &openecraft_core::analysis::Analysis::build(&prj));
    assert!(v.findings.iter().any(|i| i.message == "A list of devices outside the pages shows a tag other than the name of its device"), "{:?}", v.findings);
    let done = openecraft_core::verify::repair(&mut prj);
    assert!(done.iter().any(|d| d == "Lists of devices outside the pages bound to the device of their tag"), "{done:?}");
    assert!(prj.side_refs_agree());
    assert_eq!(prj.pct_loops[0].devices[0].id(), Some(k1));
    assert_eq!(prj.pct_loops[0].devices[1].id(), None, "-S1 names no device now");
    assert_eq!(prj.plc.stations[0].tag.id(), None, "nor at the PLC station");
    assert_eq!(prj.fluid.groups[0].tag.id(), Some(k1));
}

/// A device renamed only in its row by a patch of the names, forward and back, and by whole-field ops of
/// each side table and of the names in either order.
#[test]
fn a_side_table_or_names_change_decides_the_text_forward_and_back() {
    use openecraft_core::engine::{FieldValue, Op, Patch, TypedOp};
    use std::sync::Arc;
    let before = side_tabled();
    let (k1, s1) = (before.names["-K1"], before.names["-S1"]);
    let check = |prj: &Project, k: &str, s: &str, what: &str| {
        assert!(with_sides_agree(prj), "{what}");
        assert!(shows(prj, k1, k) && shows(prj, s1, s), "{what}: {:?}", side_holders(prj));
    };
    let mut after = before.clone();
    after.names.rename("-K1", "-K1X");
    after.names.rename("-S1", "-S1X");
    let patch = Patch::between(&before, &after).unwrap();
    let mut prj = before.clone();
    Op::Rebase(Box::new(patch.clone())).apply(&mut prj).unwrap();
    check(&prj, "-K1X", "-S1X", "names patch forward");
    Op::Rebase(Box::new(patch.inverse())).apply(&mut prj).unwrap();
    check(&prj, "-K1", "-S1", "names patch back");
    let mut both = before.clone();
    openecraft_core::ops::rename_device(&mut both, "-K1", "-K1Y");
    openecraft_core::ops::rename_device(&mut both, "-S1", "-S1Y");
    for field in ["pct_loops", "electrical", "review", "inspection", "fluid", "plc", "simulation", "layout"] {
        for order in [[true, false], [false, true]] {
            let value = |p: &Project| match field {
                "pct_loops" => FieldValue::pct_loops(p.pct_loops.clone()),
                "electrical" => FieldValue::electrical(p.electrical.clone()),
                "review" => FieldValue::review(p.review.clone()),
                "fluid" => FieldValue::fluid(p.fluid.clone()),
                "plc" => FieldValue::plc(p.plc.clone()),
                "simulation" => FieldValue::simulation(p.simulation.clone()),
                "layout" => FieldValue::layout(p.layout.clone()),
                _ => FieldValue::inspection(p.inspection.clone()),
            };
            let ops: Vec<TypedOp> = order
                .iter()
                .map(|first| {
                    let (b, a) = if *first { (value(&before), value(&both)) } else { (FieldValue::names(before.names.clone()), FieldValue::names(both.names.clone())) };
                    TypedOp::SetField { before: Arc::new(b), after: Arc::new(a) }
                })
                .collect();
            let mut prj = before.clone();
            ops.iter().for_each(|op| Op::Typed(op.clone()).apply(&mut prj).unwrap());
            prj.settle_device_refs();
            check(&prj, "-K1Y", "-S1Y", &format!("{field} forward {order:?}"));
            ops.iter().rev().for_each(|op| Op::Typed(op.inverse()).apply(&mut prj).unwrap());
            prj.settle_device_refs();
            check(&prj, "-K1", "-S1", &format!("{field} back {order:?}"));
        }
    }
}

#[test]
fn undo_and_redo_of_a_rename_keep_the_side_tables_with_their_devices() {
    let mut prj = side_tabled();
    let k1 = prj.names["-K1"];
    let mut history = History::new(&prj);
    let snapshot = prj.clone();
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K1Q");
    assert!(shows(&snapshot, k1, "-K1") && snapshot.side_refs_agree());
    super::commit(&mut history, &prj);
    assert!(history.committed().side_refs_agree());
    history.undo(&mut prj);
    assert!(with_sides_agree(&prj));
    assert!(shows(&prj, k1, "-K1"));
    history.redo(&mut prj);
    assert!(with_sides_agree(&prj));
    assert!(shows(&prj, k1, "-K1Q"));
}

/// Text and id of every side-table holder agree after every step of a random run: tags typed into the
/// lists, records added, devices renamed (also into each other), rows renamed alone, undo and redo.
#[test]
fn id_and_text_of_the_side_tables_agree_after_every_step_of_a_random_run() {
    let mut prj = side_tabled();
    let mut history = History::new(&prj);
    let mut seed = 23u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for step in 0..400 {
        let tags: Vec<String> = prj.names.keys().cloned().collect();
        let tag = if next() % 3 > 0 { tags[next() % tags.len()].clone() } else { format!("-HL{step}") };
        match next() % 17 {
            0 => {
                let mut texts: Vec<String> = prj.pct_loops[0].devices.iter().map(|t| t.to_string()).collect();
                if texts.len() > 3 {
                    texts.remove(next() % texts.len());
                }
                texts.push(tag);
                openecraft_core::model::device_ref::set_texts(&mut prj.pct_loops[0].devices, texts);
                prj.sync_device_ids();
            }
            1 => {
                let s = &mut prj.electrical.safety[0].subsystems[0];
                let list = if next() % 2 == 0 { &mut s.devices } else { &mut s.channel2 };
                openecraft_core::model::device_ref::set_texts(list, [tag]);
                prj.sync_device_ids();
            }
            2 => {
                openecraft_core::inspection::set(&mut prj, &tag, openecraft_core::inspection::Field::Remark, &format!("r{step}")).unwrap();
                prj.sync_device_ids();
            }
            3 => {
                prj.review.requests[0].devices.push(tag.into());
                prj.sync_device_ids();
            }
            4 | 5 => {
                let old = tags[next() % tags.len()].clone();
                let new = if next() % 3 == 0 { tags[next() % tags.len()].clone() } else { format!("{old}x") };
                if openecraft_core::ops::rename_problem(&prj, &old, &new).is_none() {
                    openecraft_core::ops::rename_device(&mut prj, &old, &new);
                }
            }
            12 => {
                let mut texts: Vec<String> = prj.fluid.groups[0].members.iter().map(|t| t.to_string()).collect();
                texts.rotate_left(1);
                texts.truncate(2);
                texts.push(tag);
                openecraft_core::model::device_ref::set_texts(&mut prj.fluid.groups[0].members, texts);
                prj.sync_device_ids();
            }
            13 => {
                let list = &mut prj.simulation.motions.last_mut().unwrap().forward;
                openecraft_core::model::device_ref::set_texts(list, [tag]);
                prj.sync_device_ids();
            }
            14 => {
                match next() % 4 {
                    0 => prj.plc.stations[0].tag.set(tag),
                    1 => prj.layout.plot.solar.last_mut().unwrap().strings[0].inverter.set(tag),
                    2 => prj.layout.buildings.last_mut().unwrap().electrodes[0].busbar.set(tag),
                    _ => prj.layout.manufacturing.bars.iter_mut().find_map(|b| b.place.as_mut()).unwrap().end_joint.set(tag),
                }
                prj.sync_device_ids();
            }
            15 => {
                let step = prj.simulation.scenarios.last_mut().unwrap().steps.iter_mut().find_map(|s| s.device_mut()).unwrap();
                step.set(tag);
                prj.sync_device_ids();
            }
            16 => {
                let links = prj.fluid.links.entry("-QM1".into()).or_default();
                let mut texts: Vec<String> = links.iter().map(|t| t.to_string()).collect();
                texts.retain(|t| *t != tag);
                texts.insert(0, tag);
                texts.truncate(3);
                openecraft_core::model::device_ref::set_texts(links, texts);
                prj.sync_device_ids();
            }
            6 | 7 => _ = history.undo(&mut prj),
            8 | 9 => _ = history.redo(&mut prj),
            _ => {
                let mut names = prj.names.clone();
                let old = tags[next() % tags.len()].clone();
                if !names.contains_key(format!("{old}r").as_str()) {
                    names.rename(&old, &format!("{old}r"));
                    prj.names = names;
                    prj.settle_device_refs();
                }
            }
        }
        assert!(with_sides_agree(&prj), "after step {step}");
        super::commit(&mut history, &prj);
        assert!(with_sides_agree(history.committed()), "committed after step {step}");
    }
}

// ---- Bus connections, field routes and cable accessories name their cable by id (part 3) ----

/// [`cabled_project`] with a bus connection on -WT1, a field route of -WT2 and a cable accessory of -WT1.
fn side_cabled() -> Project {
    use openecraft_core::model::{field, plc_hw};
    let mut prj = cabled_project();
    prj.plc.connections.push(plc_hw::BusConnection { cable: "-WT1".into(), ..Default::default() });
    prj.field.routes.push(field::RouteDef { cable: "-WT2".into(), ..Default::default() });
    let id = prj.new_id();
    prj.field.accessories.push(field::Accessory { id, cable: "-WT1".into(), count: 1, ..Default::default() });
    prj.sync_device_ids();
    prj
}

/// The kind, text and bound id of the cable of every bus connection, field route and cable accessory.
fn side_cable_holders(prj: &Project) -> Vec<(&'static str, String, Option<u64>)> {
    let mut v: Vec<_> = prj.plc.connections.iter().map(|c| ("bus", c.cable.to_string(), c.cable.id())).collect();
    v.extend(prj.field.routes.iter().map(|r| ("route", r.cable.to_string(), r.cable.id())));
    v.extend(prj.field.accessories.iter().map(|a| ("accessory", a.cable.to_string(), a.cable.id())));
    v.retain(|h| !h.1.is_empty());
    v
}

#[test]
fn the_side_cables_are_bound_after_building_and_reading_and_their_exchange_form_is_unchanged() {
    let prj = side_cabled();
    assert!(prj.refs_agree().1);
    let holders = side_cable_holders(&prj);
    for kind in ["bus", "route", "accessory"] {
        assert!(holders.iter().any(|h| h.0 == kind && h.2.is_some()), "{kind}: {holders:?}");
    }
    for (kind, tag, id) in &holders {
        assert_eq!(*id, Some(cable_id(&prj, tag)), "{kind} {tag}");
    }
    let json = prj.to_json();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["plc"]["connections"][0]["cable"], "-WT1");
    assert_eq!(value["field"]["routes"][0]["cable"], "-WT2");
    assert_eq!(value["field"]["accessories"][0]["cable"], "-WT1");
    let mut unbound = Project::from_json(&json).unwrap();
    unbound.unbind_devices();
    assert!(side_cable_holders(&unbound).iter().all(|h| h.2.is_none()));
    assert_eq!(unbound.to_json(), json);
    assert_eq!(prj, unbound, "ids take no part in ==");
    let back = Project::from_json(&json).unwrap();
    assert!(back.refs_agree().1);
    assert_eq!(side_cable_holders(&back), holders);
    // A cable that does not exist stays unbound and agrees.
    let mut prj = prj;
    prj.field.routes[0].cable.set("-NOCABLE");
    prj.sync_device_ids();
    assert_eq!(prj.field.routes[0].cable.id(), None);
    assert!(prj.refs_agree().1);
}

#[test]
fn the_side_cables_follow_the_row_and_the_rename_of_their_cable() {
    let mut prj = side_cabled();
    let (w1, w2) = (cable_id(&prj, "-WT1"), cable_id(&prj, "-WT2"));
    prj.cables.iter_mut().find(|c| c.id == w1).unwrap().tag = "-WT1X".into();
    assert!(!prj.refs_agree().1, "the texts are behind the row");
    prj.refresh_device_tags();
    assert!(prj.refs_agree().1);
    assert_eq!(prj.plc.connections[0].cable, "-WT1X");
    assert_eq!(prj.field.accessories[0].cable, "-WT1X");
    openecraft_core::ops::rename_project_cable(&mut prj, w2, "-WT2Z").unwrap();
    assert!(prj.refs_agree().1);
    assert_eq!((prj.field.routes[0].cable.as_str(), prj.field.routes[0].cable.id()), ("-WT2Z", Some(w2)));
    // A device renamed to nothing of a cable leaves them alone.
    let device = prj.names.keys().next().unwrap().clone();
    openecraft_core::ops::rename_device(&mut prj, &device, "-WT1Q");
    assert_eq!(side_cable_holders(&prj).iter().map(|h| h.2).collect::<Vec<_>>(), [Some(w1), Some(w2), Some(w1)]);
}

#[test]
fn a_side_cable_behind_its_row_is_repaired() {
    let mut prj = side_cabled();
    let w2 = cable_id(&prj, "-WT2");
    // A row renamed without the walk that follows it: the texts are behind the row.
    prj.cables.iter_mut().find(|c| c.tag == "-WT1").unwrap().tag = "-WT1R".into();
    assert!(!prj.refs_agree().1);
    let v = openecraft_core::verify::verify_with(&prj, &openecraft_core::analysis::Analysis::build(&prj));
    assert!(v.findings.iter().any(|i| i.message == "A wire, cable symbol, connection definition, cable definition, bus connection or field cable shows a tag other than the name of its cable"), "{:?}", v.findings);
    let done = openecraft_core::verify::repair(&mut prj);
    assert!(done.iter().any(|d| d == "Wires, cable symbols, connection definitions, cable definitions, bus connections and field cables bound to the cable of their tag"), "{done:?}");
    assert!(prj.refs_agree().1);
    assert_eq!(prj.plc.connections[0].cable.id(), None, "-WT1 names no cable now");
    assert_eq!(prj.field.routes[0].cable.id(), Some(w2));
}

#[test]
fn a_cable_removed_clears_its_bus_connection_and_undo_binds_it_again() {
    let mut prj = side_cabled();
    let mut history = History::new(&prj);
    let index = prj.cables.iter().position(|c| c.tag == "-WT1").unwrap();
    openecraft_core::ops::remove_cable(&mut prj, index);
    prj.sync_device_ids();
    assert!(prj.refs_agree().1);
    assert_eq!((prj.plc.connections[0].cable.as_str(), prj.plc.connections[0].cable.id()), ("", None));
    assert!(prj.field.accessories.is_empty());
    super::commit(&mut history, &prj);
    history.undo(&mut prj);
    assert!(prj.refs_agree().1);
    let id = cable_id(&prj, "-WT1");
    assert_eq!(prj.plc.connections[0].cable.id(), Some(id));
    assert_eq!(prj.field.accessories[0].cable.id(), Some(id));
}

/// A cable renamed only in its row by a patch of the cables, forward and back, and by whole-field ops of
/// the PLC hardware or the field wiring and of the cables in either order.
#[test]
fn a_side_table_or_cables_change_decides_the_cable_text_forward_and_back() {
    use openecraft_core::engine::{FieldValue, Op, Patch, TypedOp};
    use std::sync::Arc;
    let before = side_cabled();
    let (w1, w2) = (cable_id(&before, "-WT1"), cable_id(&before, "-WT2"));
    let check = |prj: &Project, a: &str, b: &str, what: &str| {
        assert!(prj.refs_agree().1, "{what}");
        let holders = side_cable_holders(prj);
        assert!(holders.iter().all(|h| h.2 == Some(if h.1 == a { w1 } else { w2 }) && (h.1 == a || h.1 == b)), "{what}: {holders:?}");
    };
    let mut after = before.clone();
    after.cables.iter_mut().find(|c| c.id == w1).unwrap().tag = "-WT1X".into();
    after.cables.iter_mut().find(|c| c.id == w2).unwrap().tag = "-WT2X".into();
    let patch = Patch::between(&before, &after).unwrap();
    let mut prj = before.clone();
    Op::Rebase(Box::new(patch.clone())).apply(&mut prj).unwrap();
    check(&prj, "-WT1X", "-WT2X", "cables patch forward");
    Op::Rebase(Box::new(patch.inverse())).apply(&mut prj).unwrap();
    check(&prj, "-WT1", "-WT2", "cables patch back");
    let mut both = before.clone();
    openecraft_core::ops::rename_project_cable(&mut both, w1, "-WT1Y").unwrap();
    openecraft_core::ops::rename_project_cable(&mut both, w2, "-WT2Y").unwrap();
    for field in ["plc", "field"] {
        for order in [[true, false], [false, true]] {
            let value = |p: &Project| if field == "plc" { FieldValue::plc(p.plc.clone()) } else { FieldValue::field(p.field.clone()) };
            let ops: Vec<TypedOp> = order
                .iter()
                .map(|first| {
                    let (b, a) = if *first { (value(&before), value(&both)) } else { (FieldValue::cables(before.cables.clone()), FieldValue::cables(both.cables.clone())) };
                    TypedOp::SetField { before: Arc::new(b), after: Arc::new(a) }
                })
                .collect();
            let mut prj = before.clone();
            ops.iter().for_each(|op| Op::Typed(op.clone()).apply(&mut prj).unwrap());
            prj.settle_device_refs();
            check(&prj, "-WT1Y", "-WT2Y", &format!("{field} forward {order:?}"));
            ops.iter().rev().for_each(|op| Op::Typed(op.inverse()).apply(&mut prj).unwrap());
            prj.settle_device_refs();
            check(&prj, "-WT1", "-WT2", &format!("{field} back {order:?}"));
        }
    }
}

// ---- Connection points `tag:pin` and route keys name their devices and cables by id (part 4) ----

/// [`cabled_project`] with a wiring mark, terminations and a connection source at connection points of -K1,
/// -S1 and -T1 and of a tag without a device, frozen routes and control points of a wire, a tube and the cable
/// -WT1, layings of a wire and of the cable -WT2, and fluid links of -K1 and -S1.
fn side_pointed() -> Project {
    use openecraft_core::model::panel::{ConnectionSource, WireTermination};
    use openecraft_core::model::routing3d::{ControlPoint, FrozenRoute, Laying, RouteControl};
    use openecraft_core::model::wiring::WiringMark;
    let mut prj = cabled_project();
    prj.wiring_marks.push(WiringMark { from: "-K1:A1".into(), to: "-S1:13".into(), ..Default::default() });
    prj.wiring_marks.push(WiringMark { from: "-T1:1".into(), to: "-NOROW:2".into(), ..Default::default() });
    let termination = |at: &str, to: &str| WireTermination { at: at.into(), to: to.into(), kind: openecraft_core::production::Termination::Bare };
    prj.layout.terminations.extend([termination("-K1:A2", ""), termination("-S1", "-K1:A1")]);
    prj.layout.connection_sources.push(ConnectionSource { source: "-S1:14".into(), target: "-K1:A1".into() });
    for key in ["-K1:A1|-S1:13", "hose:-M1:1|-K1:2", "-WT1"] {
        prj.layout.frozen.push(FrozenRoute { key: key.into(), ..Default::default() });
        prj.layout.controls.push(RouteControl { key: key.into(), points: vec![ControlPoint::default()] });
    }
    prj.layout.laying.insert("-S1:14|-M1:1".into(), Laying::Wall);
    prj.layout.laying.insert("-K1:1|-M1:1".into(), Laying::Floor);
    prj.layout.laying.insert("-WT2".into(), Laying::Surface);
    prj.fluid.links.insert("-K1".into(), vec!["-M1".into()]);
    prj.fluid.links.insert("-S1".into(), vec!["-T1".into()]);
    prj.sync_device_ids();
    prj
}

/// The kind, the device tag (the cable tag of a cable route) and the bound id of every connection point and
/// route key end of [`side_pointed`], in the order of the fields.
fn point_holders(prj: &Project) -> Vec<(&'static str, String, Option<u64>)> {
    let mut v = Vec::new();
    let mut point = |kind: &'static str, t: &DeviceText| v.push((kind, point_tag(t).to_string(), t.id()));
    prj.wiring_marks.iter().flat_map(|m| [&m.from, &m.to]).for_each(|t| point("mark", t));
    prj.layout.terminations.iter().flat_map(|t| [&t.at, &t.to]).for_each(|t| point("termination", t));
    prj.layout.connection_sources.iter().flat_map(|c| [&c.source, &c.target]).for_each(|t| point("source", t));
    prj.fluid.links.keys().for_each(|t| point("link_key", t));
    let l = &prj.layout;
    let keys = l.frozen.iter().map(|f| ("frozen", &f.key)).chain(l.controls.iter().map(|c| ("control", &c.key))).chain(l.laying.keys().map(|k| ("laying", k)));
    for (kind, key) in keys {
        let r = key.reference();
        match key.strip_prefix("hose:").unwrap_or(key).split_once('|') {
            Some((a, b)) => v.extend([(kind, point_tag(a).to_string(), r.ends[0].id()), (kind, point_tag(b).to_string(), r.ends[1].id())]),
            None => v.push((kind, key.to_string(), r.cable.id())),
        }
    }
    v.retain(|h| !h.1.is_empty());
    v
}

/// The texts of the connection points and route keys.
fn point_texts(prj: &Project) -> Vec<String> {
    let l = &prj.layout;
    let points = prj.wiring_marks.iter().flat_map(|m| [&m.from, &m.to]).chain(l.terminations.iter().flat_map(|t| [&t.at, &t.to])).chain(l.connection_sources.iter().flat_map(|c| [&c.source, &c.target]));
    let keys = l.frozen.iter().map(|f| &f.key).chain(l.controls.iter().map(|c| &c.key)).chain(l.laying.keys());
    points.map(|t| t.to_string()).chain(keys.map(|k| k.to_string())).chain(prj.fluid.links.keys().map(|k| k.to_string())).collect()
}

fn points_agree(prj: &Project) -> bool {
    with_sides_agree(prj) && prj.refs_agree().1
}

/// Whether every point or route end bound to `id` shows `tag` and there is at least one.
fn points_show(prj: &Project, id: u64, tag: &str) -> bool {
    let bound: Vec<_> = point_holders(prj).into_iter().filter(|h| h.2 == Some(id)).collect();
    !bound.is_empty() && bound.iter().all(|h| h.1 == tag)
}

#[test]
fn the_points_and_route_keys_are_bound_after_building_and_reading_and_their_exchange_form_is_unchanged() {
    let prj = side_pointed();
    assert!(points_agree(&prj));
    let holders = point_holders(&prj);
    for (kind, tag, id) in &holders {
        let row = if prj.cables.iter().any(|c| c.tag == *tag) { Some(cable_id(&prj, tag)) } else { prj.names.get(tag.as_str()).copied() };
        assert_eq!(*id, row, "{kind} {tag}");
    }
    for kind in ["mark", "termination", "source", "link_key", "frozen", "control", "laying"] {
        assert!(holders.iter().any(|h| h.0 == kind && h.2.is_some()), "{kind}: {holders:?}");
    }
    assert!(holders.iter().any(|h| h.1 == "-NOROW" && h.2.is_none()), "a tag without a device stays unbound");
    assert!(holders.iter().any(|h| h.1 == "-WT1" && h.2 == Some(cable_id(&prj, "-WT1"))), "a cable route names its cable");
    let json = prj.to_json();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["wiring_marks"][0]["from"], "-K1:A1");
    assert_eq!(value["wiring_marks"][0]["to"], "-S1:13");
    let terminations = &value["layout"]["terminations"];
    assert_eq!((&terminations[0]["at"], terminations[0].get("to")), (&serde_json::json!("-K1:A2"), None), "an empty other end is left out as before");
    assert_eq!(terminations[1]["to"], "-K1:A1");
    assert_eq!(value["layout"]["connection_sources"][0], serde_json::json!({"source": "-S1:14", "target": "-K1:A1"}));
    let frozen: Vec<_> = value["layout"]["frozen"].as_array().unwrap().iter().map(|f| f["key"].clone()).collect();
    assert!(frozen.ends_with(&[serde_json::json!("-K1:A1|-S1:13"), serde_json::json!("hose:-M1:1|-K1:2"), serde_json::json!("-WT1")]), "{frozen:?}");
    assert_eq!(value["layout"]["laying"]["-WT2"], serde_json::json!("Surface"));
    assert_eq!(value["layout"]["laying"]["-S1:14|-M1:1"], serde_json::json!("Wall"));
    assert_eq!(value["fluid"]["links"]["-K1"], serde_json::json!(["-M1"]));
    let mut unbound = Project::from_json(&json).unwrap();
    unbound.unbind_devices();
    assert!(point_holders(&unbound).iter().all(|h| h.2.is_none()));
    assert_eq!(unbound.to_json(), json);
    assert_eq!(prj, unbound, "ids take no part in ==");
    let back = Project::from_json(&json).unwrap();
    assert!(points_agree(&back));
    assert_eq!(point_holders(&back), holders);
    assert_eq!(back.to_json(), json, "the old file form round-trips unchanged");
}

#[test]
fn renaming_a_device_or_cable_row_shows_the_new_tag_in_the_points_and_route_keys_with_their_pins() {
    let mut prj = side_pointed();
    let (k1, s1, w1) = (prj.names["-K1"], prj.names["-S1"], cable_id(&prj, "-WT1"));
    prj.names.rename("-K1", "-K9");
    prj.cables.iter_mut().find(|c| c.id == w1).unwrap().tag = "-WT9".into();
    assert!(!prj.side_refs_agree() && !prj.refs_agree().1, "the texts are behind the rows");
    prj.refresh_device_tags();
    assert!(points_agree(&prj));
    assert!(points_show(&prj, k1, "-K9") && points_show(&prj, s1, "-S1"));
    let texts = point_texts(&prj);
    for t in ["-K9:A1", "-S1:13", "-K9:A2", "-K9:A1|-S1:13", "hose:-M1:1|-K9:2", "-WT9", "-K9:1|-M1:1", "-WT2", "-K9"] {
        assert!(texts.iter().any(|x| x == t), "{t}: {texts:?}");
    }
    assert!(texts.iter().all(|t| !t.contains("-K1") && t != "-WT1"), "{texts:?}");
    assert_eq!(prj.layout.laying.get("-K9:1|-M1:1"), Some(&openecraft_core::model::routing3d::Laying::Floor), "the laying moved to its new key");
    assert_eq!(prj.fluid.links.get("-K9").map(|l| l[0].as_str()), Some("-M1"));
}

#[test]
fn the_rename_of_a_device_moves_the_points_and_route_keys_and_a_merge_joins_the_other_device() {
    use openecraft_core::model::routing3d::Laying;
    let mut prj = side_pointed();
    let (k1, s1, m1) = (prj.names["-K1"], prj.names["-S1"], prj.names["-M1"]);
    openecraft_core::ops::rename_device(&mut prj, "-M1", "-M7");
    assert!(points_agree(&prj));
    assert!(points_show(&prj, m1, "-M7") && point_texts(&prj).iter().any(|t| t == "hose:-M7:1|-K1:2"));
    // -K1 merged into -S1: the laying of -K1:1|-M7:1 moves, the fluid links join.
    prj.layout.laying.insert("-S1:1|-M7:1".into(), Laying::Wall);
    prj.sync_device_ids();
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-S1");
    assert!(points_agree(&prj));
    assert!(point_holders(&prj).iter().all(|h| h.2 != Some(k1)), "{:?}", point_holders(&prj));
    assert!(points_show(&prj, s1, "-S1"));
    assert_eq!(prj.layout.laying.get("-S1:1|-M7:1"), Some(&Laying::Wall), "a key that existed stays");
    assert_eq!(prj.fluid.links.get("-S1").map(|l| l.iter().map(|t| t.to_string()).collect::<Vec<_>>()), Some(vec!["-T1".to_string(), "-M7".into()]));
    assert_eq!(prj.fluid.links.keys().find(|k| *k == "-S1").and_then(|k| k.id()), Some(s1));
}

/// Decision 10 of plan 2.2: the sole function of -T1 moved to a free tag renames the device, so its points follow.
#[test]
fn retagging_the_sole_function_of_a_device_moves_its_points() {
    let mut prj = side_pointed();
    let t1 = prj.names["-T1"];
    let function = prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.tag == "-T1").unwrap().id;
    assert!(openecraft_core::placement_ops::retag(&mut prj, function, "-T8").unwrap());
    prj.sync_device_ids();
    assert!(points_agree(&prj));
    assert!(points_show(&prj, t1, "-T8"));
    assert_eq!(prj.wiring_marks[1].from, "-T8:1");
}

#[test]
fn deleting_a_device_leaves_its_points_and_route_keys_unbound() {
    let mut prj = side_pointed();
    let m1 = prj.names["-M1"];
    for pg in &mut prj.pages {
        pg.symbols.retain(|s| s.tag != "-M1");
    }
    prj.devices.remove("-M1");
    prj.layout.enclosures.iter_mut().for_each(|e| e.items.retain(|it| it.tag != "-M1"));
    prj.sync_device_ids();
    assert!(!prj.names.contains_key("-M1"));
    assert!(points_agree(&prj));
    assert!(point_holders(&prj).iter().any(|h| h.1 == "-M1" && h.2.is_none()));
    assert!(point_holders(&prj).iter().all(|h| h.2 != Some(m1)));
}

#[test]
fn a_point_behind_its_row_is_repaired() {
    let mut prj = side_pointed();
    prj.names.rename("-S1", "-S5");
    assert!(!prj.side_refs_agree());
    let done = openecraft_core::verify::repair(&mut prj);
    assert!(done.iter().any(|d| d == "Lists of devices outside the pages bound to the device of their tag"), "{done:?}");
    assert!(points_agree(&prj));
    assert_eq!(prj.wiring_marks[0].to.id(), None, "-S1 names no device now");
    assert_eq!(prj.wiring_marks[0].from.id(), Some(prj.names["-K1"]));
}

/// A device renamed only in its row by a patch of the names, forward and back, and by whole-field ops of the wiring
/// marks, the layout or the fluid settings and of the names in either order; a cable the same with the cables.
#[test]
fn a_points_or_names_change_decides_the_text_forward_and_back() {
    use openecraft_core::engine::{FieldValue, Op, Patch, TypedOp};
    use std::sync::Arc;
    let before = side_pointed();
    let (k1, s1, w1) = (before.names["-K1"], before.names["-S1"], cable_id(&before, "-WT1"));
    let check = |prj: &Project, k: &str, s: &str, w: &str, what: &str| {
        assert!(points_agree(prj), "{what}");
        assert!(points_show(prj, k1, k) && points_show(prj, s1, s), "{what}: {:?}", point_holders(prj));
        assert!(point_holders(prj).iter().filter(|h| h.2 == Some(w1) && prj.cables.iter().any(|c| c.tag == h.1)).all(|h| h.1 == w), "{what}");
    };
    let mut after = before.clone();
    after.names.rename("-K1", "-K1X");
    after.names.rename("-S1", "-S1X");
    after.cables.iter_mut().find(|c| c.id == w1).unwrap().tag = "-WT1X".into();
    let patch = Patch::between(&before, &after).unwrap();
    let mut prj = before.clone();
    Op::Rebase(Box::new(patch.clone())).apply(&mut prj).unwrap();
    check(&prj, "-K1X", "-S1X", "-WT1X", "rows patch forward");
    Op::Rebase(Box::new(patch.inverse())).apply(&mut prj).unwrap();
    check(&prj, "-K1", "-S1", "-WT1", "rows patch back");
    let mut both = before.clone();
    openecraft_core::ops::rename_device(&mut both, "-K1", "-K1Y");
    openecraft_core::ops::rename_device(&mut both, "-S1", "-S1Y");
    openecraft_core::ops::rename_project_cable(&mut both, w1, "-WT1Y").unwrap();
    for field in ["wiring_marks", "layout", "fluid"] {
        for order in [[true, false], [false, true]] {
            let value = |p: &Project| match field {
                "wiring_marks" => FieldValue::wiring_marks(p.wiring_marks.clone()),
                "layout" => FieldValue::layout(p.layout.clone()),
                _ => FieldValue::fluid(p.fluid.clone()),
            };
            let ops: Vec<TypedOp> = order
                .iter()
                .flat_map(|first| {
                    if *first {
                        vec![(value(&before), value(&both))]
                    } else {
                        vec![(FieldValue::names(before.names.clone()), FieldValue::names(both.names.clone())), (FieldValue::cables(before.cables.clone()), FieldValue::cables(both.cables.clone()))]
                    }
                })
                .map(|(b, a)| TypedOp::SetField { before: Arc::new(b), after: Arc::new(a) })
                .collect();
            let mut prj = before.clone();
            ops.iter().for_each(|op| Op::Typed(op.clone()).apply(&mut prj).unwrap());
            prj.settle_device_refs();
            check(&prj, "-K1Y", "-S1Y", "-WT1Y", &format!("{field} forward {order:?}"));
            ops.iter().rev().for_each(|op| Op::Typed(op.inverse()).apply(&mut prj).unwrap());
            prj.settle_device_refs();
            check(&prj, "-K1", "-S1", "-WT1", &format!("{field} back {order:?}"));
        }
    }
}

#[test]
fn undo_and_redo_of_a_rename_keep_the_points_with_their_devices() {
    let mut prj = side_pointed();
    let k1 = prj.names["-K1"];
    let mut history = History::new(&prj);
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K1Q");
    super::commit(&mut history, &prj);
    assert!(points_agree(history.committed()));
    history.undo(&mut prj);
    assert!(points_agree(&prj));
    assert!(points_show(&prj, k1, "-K1"));
    history.redo(&mut prj);
    assert!(points_agree(&prj));
    assert!(points_show(&prj, k1, "-K1Q"));
    assert!(point_texts(&prj).iter().any(|t| t == "-K1Q:A1|-S1:13"));
}

/// Text and id of every connection point and route key agree after every step of a random run: points and keys
/// typed, devices and cables renamed (also into each other), rows renamed alone, undo and redo.
#[test]
fn id_and_text_of_the_points_and_route_keys_agree_after_every_step_of_a_random_run() {
    use openecraft_core::model::routing3d::{Laying, RouteControl};
    let mut prj = side_pointed();
    let mut history = History::new(&prj);
    let mut seed = 29u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for step in 0..400 {
        let tags: Vec<String> = prj.names.keys().cloned().collect();
        let tag = if next() % 3 > 0 { tags[next() % tags.len()].clone() } else { format!("-HL{step}") };
        let other = tags[next() % tags.len()].clone();
        match next() % 12 {
            0 => {
                let m = &mut prj.wiring_marks[next() % 2];
                if next() % 2 == 0 { m.from.set(format!("{tag}:1")) } else { m.to.set(format!("{tag}:2")) }
                prj.sync_device_ids();
            }
            1 => {
                let t = &mut prj.layout.terminations[next() % 2];
                if next() % 2 == 0 { t.at.set(tag) } else { t.to.set(format!("{tag}:3")) }
                prj.sync_device_ids();
            }
            2 => {
                let key = if next() % 3 == 0 { "-WT2".to_string() } else { format!("{tag}:1|{other}:2") };
                prj.layout.laying.insert(key.as_str().into(), [Laying::Wall, Laying::Floor][next() % 2]);
                prj.layout.controls.retain(|c| c.key != key);
                prj.layout.controls.push(RouteControl { key: key.into(), points: Vec::new() });
                prj.sync_device_ids();
            }
            3 => {
                prj.fluid.links.insert(tag.into(), vec![other.into()]);
                prj.sync_device_ids();
            }
            4 | 5 => {
                let old = tags[next() % tags.len()].clone();
                let new = if next() % 3 == 0 { other } else { format!("{old}x") };
                if openecraft_core::ops::rename_problem(&prj, &old, &new).is_none() {
                    openecraft_core::ops::rename_device(&mut prj, &old, &new);
                }
            }
            6 => _ = history.undo(&mut prj),
            7 => _ = history.redo(&mut prj),
            8 => {
                let c = &prj.cables[next() % prj.cables.len()];
                let (id, new) = (c.id, format!("{}c", c.tag));
                _ = openecraft_core::ops::rename_project_cable(&mut prj, id, &new);
            }
            _ => {
                let mut names = prj.names.clone();
                let old = tags[next() % tags.len()].clone();
                if !names.contains_key(format!("{old}r").as_str()) {
                    names.rename(&old, &format!("{old}r"));
                    prj.names = names;
                    prj.settle_device_refs();
                }
            }
        }
        assert!(points_agree(&prj), "after step {step}: {:?}", point_holders(&prj));
        super::commit(&mut history, &prj);
        assert!(points_agree(history.committed()), "committed after step {step}");
    }
}
