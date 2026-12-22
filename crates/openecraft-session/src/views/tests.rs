use super::*;
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::engine::Origin;
use openecraft_core::forms::{LevelKey, ReportRoot, ReportSort, ViewLevel};
use openecraft_core::model::{PageKind, SymbolInst};
use openecraft_core::sample::{demo_project, structured_bench_project};
use openecraft_core::structure::{FURTHER_DESIGNATIONS, TYPE_DESIGNATION};
use openecraft_view::{tree, ViewParams};

/// xorshift64: the same sequence on every machine.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// A view of the project's own that is not local: it sorts.
fn sorted_view() -> ViewDef {
    ViewDef {
        name: "devices_backwards".into(),
        root: ReportRoot::Device,
        levels: vec![ViewLevel { by: LevelKey::Type }],
        sorts: vec![ReportSort { format: "device.tag".into(), descending: true }],
        ..Default::default()
    }
}

/// An edit of a test: what it does and the change.
type Edit = (String, Box<dyn FnOnce(&mut Project)>);

const VIEWS: [&str; 5] = ["devices_by_structure", "devices_by_type", "devices_backwards", "pages", "pages_by_structure"];

/// One random edit, committed or (`open`) left open; returns what it did.
fn edit(s: &mut Session, rng: &mut Rng, open: bool) -> String {
    let schematics: Vec<usize> = (0..s.prj.pages.len()).filter(|&i| s.prj.pages[i].kind == PageKind::Schematic).collect();
    let page = schematics[rng.below(schematics.len())];
    let n = s.prj.pages[page].symbols.len();
    let tags: Vec<String> = s.prj.devices.keys().cloned().collect();
    let tag = tags[rng.below(tags.len())].clone();
    let k = rng.below(5);
    let (what, f): Edit = match rng.below(9) {
        0 if n > 0 => {
            let i = rng.below(n);
            (format!("move symbol {i} of page {page}"), Box::new(move |p| p.pages[page].symbols[i].pos.x += 4.0))
        }
        1 if n > 0 => {
            let i = rng.below(n);
            let new = [format!("-Z{k}"), format!("=A{k}-Z{k}"), format!("=A1+L{k}-Q{k}")][k % 3].clone();
            (format!("retag symbol {i} of page {page} to {new}"), Box::new(move |p| p.pages[page].symbols[i].tag = new))
        }
        2 if n > 0 => {
            let i = rng.below(n);
            (format!("remove symbol {i} of page {page}"), Box::new(move |p| drop(p.pages[page].symbols.remove(i))))
        }
        3 => {
            let further = ["", "=B1", "=B2-K9\n+C4", "not a designation"][k % 4];
            (format!("further designations of {tag}: {further:?}"), Box::new(move |p| drop(p.devices.entry(tag).or_default().values.insert(FURTHER_DESIGNATIONS.into(), further.into()))))
        }
        4 => (format!("type designation of {tag}"), Box::new(move |p| drop(p.devices.entry(tag).or_default().values.insert(TYPE_DESIGNATION.into(), format!("T{k}"))))),
        5 if schematics.len() > 2 => (format!("remove page {page}"), Box::new(move |p| drop(p.pages.remove(page)))),
        6 => (
            format!("copy page {page}"),
            Box::new(move |p| {
                let mut copy = p.pages[page].clone();
                copy.id = p.new_id();
                for s in &mut copy.symbols {
                    s.id = p.new_id();
                    s.tag = s.tag.replace('-', "-C");
                }
                p.pages.push(copy);
            }),
        ),
        7 => {
            let other = schematics[rng.below(schematics.len())];
            (format!("swap pages {page} and {other}"), Box::new(move |p| p.pages.swap(page, other)))
        }
        _ => (
            format!("new symbol on page {page}"),
            Box::new(move |p| {
                let id = p.new_id();
                p.pages[page].symbols.push(SymbolInst { id, sym: "coil".into(), tag: format!("-N{k}"), ..Default::default() });
            }),
        ),
    };
    if open {
        f(&mut s.prj.test_edit());
        format!("{what} (open)")
    } else {
        s.edit(Origin::default(), "test", f);
        what
    }
}

/// Every view as kept equals one evaluated anew, rows and groups.
fn assert_fresh(s: &mut Session, plugins: &Plugins, step: &str) {
    for name in VIEWS {
        let params = ViewParams::default();
        let (shown, rows) = s.view(plugins, name, &params).unwrap();
        let rows = rows.clone();
        let def = plugins.view_of(&s.prj, name).unwrap();
        let fresh = openecraft_view::rows(&s.prj, &s.index, &def).unwrap();
        assert_eq!(rows, fresh, "{name} after {step}");
        assert_eq!(shown, tree(&s.prj, &def, &fresh, &params).unwrap(), "{name} after {step}");
    }
}

#[test]
fn an_updated_view_equals_a_fresh_one_after_random_edits_undo_and_redo() {
    let plugins = Plugins::new(Vec::<String>::new());
    for (seed, prj) in [(7, demo_project()), (11, structured_bench_project(24, 3))] {
        let mut prj = prj;
        prj.forms.view_defs.push(sorted_view());
        let mut s = Session::new(prj, None);
        let mut rng = Rng(seed);
        assert_fresh(&mut s, &plugins, "opening");
        for step in 0..120 {
            let what = match rng.below(10) {
                0 => {
                    s.undo();
                    "undo".to_string()
                }
                1 => {
                    s.redo();
                    "redo".to_string()
                }
                2 => {
                    let what = edit(&mut s, &mut rng, true);
                    // Shown while open, then committed.
                    assert_fresh(&mut s, &plugins, &what);
                    s.commit(true);
                    what
                }
                _ => edit(&mut s, &mut rng, false),
            };
            // Now and then a view is not looked at for a few steps, as a hidden pane.
            if rng.below(3) > 0 {
                assert_fresh(&mut s, &plugins, &format!("step {step}: {what}"));
            }
        }
        assert_fresh(&mut s, &plugins, "the end");
    }
}

#[test]
fn an_edit_of_one_page_evaluates_only_its_devices_and_a_view_not_asked_for_nothing() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(structured_bench_project(40, 1), None);
    let params = ViewParams::default();
    s.view(&plugins, "devices_by_structure", &params).unwrap();
    let all = s.views_evaluated();
    assert_eq!(all, s.index.devices.len(), "opened: every device once");
    s.view(&plugins, "devices_by_structure", &params).unwrap();
    assert_eq!(s.views_evaluated(), all, "no change: no row");
    let page = 10;
    let on_page: BTreeSet<String> = s.prj.pages[page].symbols.iter().map(|x| x.tag.clone()).filter(|t| !t.is_empty()).collect();
    s.edit(Origin::default(), "move", |p| p.pages[page].symbols[3].pos.x += 8.0);
    s.view(&plugins, "devices_by_structure", &params).unwrap();
    let one = s.views_evaluated() - all;
    assert!((1..=on_page.len()).contains(&one), "{one} rows for {} devices on the page", on_page.len());
    // A hidden view: edits pass without a row; asked again, it evaluates what they changed.
    let before = s.views_evaluated();
    for x in 0..5 {
        s.edit(Origin::default(), "move", |p| p.pages[page].symbols[3].pos.x += x as f32);
        s.refresh_index(false);
    }
    assert_eq!(s.views_evaluated(), before);
    s.view(&plugins, "devices_by_structure", &params).unwrap();
    assert!(s.views_evaluated() - before <= on_page.len());
    // Typing in the filter evaluates nothing.
    let before = s.views_evaluated();
    let typed = ViewParams { inputs: [("text".to_string(), "-k1".to_string())].into(), area: None, current: None };
    let (root, _) = s.view(&plugins, "devices_by_structure", &typed).unwrap();
    assert!(root.count > 0 && root.count < s.index.devices.len());
    assert_eq!(s.views_evaluated(), before);
}

#[test]
fn an_unknown_view_is_an_error() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    assert!(s.view(&plugins, "no_such_view", &ViewParams::default()).is_err());
}

#[test]
fn the_view_of_the_pages_is_evaluated_once_per_change_and_follows_a_new_section() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    let params = ViewParams::default();
    s.view(&plugins, "pages", &params).unwrap();
    let all = s.views_evaluated();
    assert_eq!(all, s.prj.pages.len());
    s.view(&plugins, "pages", &params).unwrap();
    assert_eq!(s.views_evaluated(), all, "no change: no row");
    s.edit(Origin::default(), "section", |p| {
        p.sections.push(openecraft_core::model::Section { id: 5, number: "1".into(), ..Default::default() });
        p.pages[0].section = 5;
    });
    let (root, _) = s.view(&plugins, "pages", &params).unwrap();
    assert_eq!(s.views_evaluated(), all + s.prj.pages.len());
    assert_eq!(root.count, s.prj.pages.len());
    let section = root.children.iter().find(|c| c.id() == "5").expect("the new section");
    assert_eq!(section.rows.len(), 1);
}

#[test]
fn a_view_of_the_numbering_units_is_built_once_per_analysis() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.wait_opened(&plugins);
    let params = ViewParams::default();
    let units = s.view(&plugins, "connections", &params).unwrap().1.rows.len();
    assert!(units > 0 && s.views_evaluated() == units, "{units}");
    // Asked again, with a filter typed and after an edit the analysis has not followed yet: no build.
    let typed = ViewParams { inputs: [("text".to_string(), "-k".to_string())].into(), ..Default::default() };
    let (root, _) = s.view(&plugins, "connections", &typed).unwrap();
    assert!(root.count < units);
    let page = s.prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    s.edit(Origin::default(), "move", |p| p.pages[page].symbols[0].pos.x += 8.0);
    s.view(&plugins, "connections", &params).unwrap();
    assert_eq!(s.views_evaluated(), units);
    // The analysis of the edit: one build, then none.
    s.refresh(&plugins, false);
    let rows = s.view(&plugins, "connections", &params).unwrap().1.clone();
    let now = rows.rows.len();
    assert_eq!(rows, openecraft_view::rows_in(&s.prj, &s.index, Some(&s.analysis), &plugins.view_of(&s.prj, "connections").unwrap()).unwrap());
    s.view(&plugins, "connections", &params).unwrap();
    assert_eq!(s.views_evaluated(), units + now);
}

#[test]
fn a_view_of_the_messages_is_made_again_only_when_they_or_the_project_changed() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.wait_opened(&plugins);
    let found = |text: &str| {
        let mut i = Issue::plain(openecraft_core::issue::Severity::Warning, text, None);
        i.check = "devices".into();
        i
    };
    s.analysis.issues = vec![found("one"), found("two")];
    let params = ViewParams::default();
    let messages = |s: &mut Session| s.view(&plugins, "messages", &params).unwrap().1.rows.iter().map(|r| r.issue().unwrap().issue.message()).collect::<Vec<_>>();
    assert_eq!(messages(&mut s), ["one", "two"]);
    let made = s.views_evaluated();
    // Asked again with a filter typed: no row made.
    let typed = ViewParams { inputs: [("text".to_string(), "two".to_string())].into(), ..Default::default() };
    assert_eq!(s.view(&plugins, "messages", &typed).unwrap().0.count, 1);
    assert_eq!(s.views_evaluated(), made);
    // A check run of a part changes the messages of the same analysis.
    s.analysis.issues.push(found("three"));
    assert_eq!(messages(&mut s), ["one", "two", "three"]);
    assert_eq!(s.views_evaluated(), made + 3);
    // An edit of the project: the page names of the rows are read again.
    let page = s.prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    s.edit(Origin::default(), "move", |p| p.pages[page].symbols[0].pos.x += 8.0);
    messages(&mut s);
    assert_eq!(s.views_evaluated(), made + 6);
}

#[test]
fn a_view_of_the_comments_follows_an_added_comment_and_undo() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(demo_project(), None);
    s.wait_opened(&plugins);
    let params = ViewParams::default();
    let count = |s: &mut Session| s.view(&plugins, "comments", &params).unwrap().1.rows.len();
    assert_eq!(count(&mut s), 0);
    let page = s.prj.pages[0].id;
    s.edit(Origin::default(), "comment", |p| {
        openecraft_core::review::add_comment(p, page, openecraft_core::geom::p(1.0, 1.0), "ann", "2026-12-21", "Check");
    });
    assert_eq!(count(&mut s), 1);
    let made = s.views_evaluated();
    assert_eq!(count(&mut s), 1);
    assert_eq!(s.views_evaluated(), made, "an idle ask makes no row");
    s.undo();
    assert_eq!(count(&mut s), 0);
}
