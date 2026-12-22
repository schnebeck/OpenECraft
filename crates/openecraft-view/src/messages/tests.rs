use super::*;
use crate::{cells, row_title, rows, rows_with, shipped, target, tree, ViewParams};
use openecraft_core::analysis::Analysis;
use openecraft_core::forms::ViewDef;
use openecraft_core::geom::p;
use openecraft_core::index::Index;
use openecraft_core::issue::Severity;
use openecraft_core::properties::Object;
use openecraft_core::{review, sample};

fn view(name: &str) -> ViewDef {
    shipped().into_iter().find(|v| v.name == name).unwrap()
}

/// The demo with three messages: one at a symbol of a page, one without a target, one accepted of
/// another check.
fn checked() -> (Project, Analysis, Index) {
    let prj = sample::demo_project();
    let (page, sym) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.iter().find(|s| !s.tag.is_empty()).map(|s| (i, s.id))).unwrap();
    let mut an = Analysis::default();
    let mut found = Issue::plain(Severity::Error, "Short circuit", Some((page, sym)));
    found.check = "wires".into();
    let mut whole = Issue::plain(Severity::Info, "No title block", None);
    whole.check = "pages".into();
    let mut accepted = Issue::plain(Severity::Warning, "Spare contact", None);
    accepted.check = "devices".into();
    accepted.accepted = true;
    an.issues = vec![found, whole, accepted];
    let idx = Index::build(&prj);
    (prj, an, idx)
}

#[test]
fn the_rows_of_messages_carry_their_texts_and_lead_to_their_target() {
    let (mut prj, an, idx) = checked();
    prj.check_settings.active_mut().change("wires", |e| e.category = "Wiring".into());
    let checks: HashMap<String, String> = [("wires".to_string(), "Wires".to_string()), ("pages".to_string(), String::new())].into();
    let def = view("messages");
    let found = rows_with(&prj, &idx, Some(&an), &checks, &def).unwrap();
    let issues: Vec<&IssueRow> = found.rows.iter().map(|r| r.issue().unwrap()).collect();
    assert_eq!(issues.len(), 3);
    let first = &found.rows[0];
    let (page, sym) = an.issues[0].target.unwrap();
    let tag = prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag.clone();
    assert_eq!(first.object, Object::Issue(an.issues[0].finding_key()));
    assert_eq!(cells(&prj, &def, first), ["Wires".to_string(), "Short circuit".into(), structure::page_full_name(&prj.pages[page]), tag.clone()]);
    assert_eq!(row_title(&prj, &def, first, false), "Short circuit");
    assert_eq!(target(&idx, first), Some((page, sym)));
    // A check with an empty title shows the code, one without a title its name.
    assert_eq!((issues[1].check.as_str(), issues[2].check.as_str()), (an.issues[1].code().as_str(), "devices"));
    assert_eq!(issues[0].value("issue.category"), Some(Value::Text("Wiring".into())));
    assert_eq!(issues[2].value("issue.accepted"), Some(Value::Bool(true)));
    assert_eq!(issues[2].value("issue.severity"), Some(Value::Text("warning".into())));
    // Grouped by category: the named ones first, the others last.
    let root = tree(&prj, &def, &found, &ViewParams::default()).unwrap();
    assert_eq!(root.children.iter().map(|c| (c.id(), c.rows.len())).collect::<Vec<_>>(), [("Wiring", 1), ("", 2)]);
    // The text typed finds a message by its text, code, page, object and check, in any case.
    let typed = |text: &str| tree(&prj, &def, &found, &ViewParams { inputs: [("text".to_string(), text.to_string())].into(), ..Default::default() }).unwrap().count;
    assert_eq!((typed("SHORT"), typed("wires"), typed(&tag), typed("spare"), typed("nothing like it")), (1, 1, 1, 1, 0));
    assert_eq!(typed(&an.issues[1].code()), 1);
}

#[test]
fn a_view_of_messages_needs_the_check() {
    let (prj, _, idx) = checked();
    assert!(crate::needs_analysis(&view("messages")));
    assert!(rows(&prj, &idx, &view("messages")).is_err());
}

#[test]
fn the_comments_are_numbered_among_those_not_deleted() {
    let mut prj = sample::demo_project();
    let (first, second) = (prj.pages[0].id, prj.pages[1].id);
    let a = review::add_comment(&mut prj, first, p(1.0, 1.0), "ann", "2026-12-01", "Check the fuse\nand the cable");
    let gone = review::add_comment(&mut prj, second, p(1.0, 1.0), "bob", "2026-12-02", "gone");
    let b = review::add_comment(&mut prj, second, p(2.0, 1.0), "bob", "2026-12-03", "Done");
    let whole = review::add_comment(&mut prj, 0, p(2.0, 1.0), "cy", "2026-12-04", "All pages");
    prj.review.comments.iter_mut().find(|c| c.id == gone).unwrap().deleted = true;
    prj.review.comments.iter_mut().find(|c| c.id == b).unwrap().status = Status::Resolved;
    let idx = Index::build(&prj);
    let def = view("comments");
    let found = rows(&prj, &idx, &def).unwrap();
    let listed: Vec<(Object, usize, usize, Option<usize>)> = found.rows.iter().map(|r| r.comment().unwrap()).map(|c| (Object::Comment(c.id), c.row, c.number, c.page)).collect();
    assert_eq!(listed, [(Object::Comment(a), 0, 1, Some(0)), (Object::Comment(b), 2, 2, Some(1)), (Object::Comment(whole), 3, 3, None)]);
    let row = &found.rows[0];
    assert_eq!(cells(&prj, &def, row), ["1".to_string(), "open".into(), structure::page_full_name(&prj.pages[0]), "ann".into(), "Check the fuse\nand the cable".into()]);
    assert_eq!(row_title(&prj, &def, row, false), format!("#1 • {} {} · ann: Check the fuse", Status::Open.title(), structure::page_full_name(&prj.pages[0])));
    assert_eq!(found.rows[1].comment().unwrap().value("comment.done"), Some(Value::Bool(true)));
    // An object of the command line.
    assert_eq!(Object::parse(&prj, &format!("comment:{b}")), Ok(Object::Comment(b)));
    assert!(Object::parse(&prj, &format!("comment:{gone}")).is_err());
}
