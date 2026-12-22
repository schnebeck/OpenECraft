use super::*;
use crate::analysis::Analysis;
use crate::sample::demo_project;

fn svg(prj: &Project, page_i: usize) -> String {
    crate::svg::page_svg_with(prj, &Analysis::build(prj), page_i)
}

/// The texts of a drawing (the content of its `<text>` elements).
fn texts(svg: &str) -> Vec<String> {
    svg.split("<text").skip(1).filter_map(|t| t.split_once('>').and_then(|(_, rest)| rest.split_once("</text>")).map(|(text, _)| text.to_string())).collect()
}

/// #1362: the built-in layout of a cover sheet becomes texts and a box of the page that draw the
/// same, follow the project and are the user's to change.
#[test]
fn the_built_in_cover_sheet_becomes_items_of_the_page() {
    let mut prj = demo_project();
    assert!(!own_layout(&prj, &prj.pages[0]));
    let before = texts(&svg(&prj, 0));
    let ids = edit_layout(&mut prj, 0).unwrap();
    let page = &prj.pages[0];
    assert!(own_layout(&prj, page));
    assert_eq!(ids.len(), page.texts.len() + page.graphics().shapes().len());
    assert_eq!(page.graphics().shapes().len(), 1, "the box");
    assert!(page.texts.iter().any(|t| t.text == "{company}") && page.texts.iter().any(|t| t.text == "{sheets}"));
    let mut after = texts(&svg(&prj, 0));
    let mut was = before.clone();
    after.sort();
    was.sort();
    assert_eq!(after, was, "the page shows the same texts, drawn once");
    // The values follow the project.
    prj.info.company = "ACME Controls".into();
    let acme = |prj: &Project| texts(&svg(prj, 0)).iter().filter(|t| *t == "ACME Controls").count();
    let shown = acme(&prj);
    assert!(shown > 0);
    // The user's items alone: one deleted is gone from the drawing (the title block keeps its own).
    prj.pages[0].texts.retain(|t| t.text != "{company}");
    assert_eq!(acme(&prj), shown - 1);
    assert!(edit_layout(&mut prj, 0).is_err(), "it has its own layout already");
    assert!(edit_layout(&mut prj, 1).is_err(), "no cover sheet");
}


/// #1362: a copy of the built-in cover sheet is a template of the project whose cover sheet is
/// the user's to change: the built-in layout as texts and a box, the built-in one switched off.
#[test]
fn a_copy_of_the_built_in_cover_sheet_is_editable() {
    let mut prj = crate::sample::demo_project();
    let t = copy_template(&prj, "Cover sheet", " ACME cover ").unwrap();
    assert_eq!((t.name.as_str(), t.kind), ("ACME cover", PageKind::Cover));
    assert_eq!(t.values.get(LAYOUT).map(String::as_str), Some(OWN));
    assert!(t.content.texts.iter().any(|x| x.text == "{project}") && t.content.shapes.len() == 1);
    page_templates::save(&mut prj, t.clone()).unwrap();
    let saved = page_templates::find(&prj, "ACME cover").unwrap();
    let at = page_templates::insert(&mut prj, &saved, 1);
    let page = &prj.pages[at];
    assert!(own_layout(&prj, page), "the new page draws its own layout");
    assert_eq!(page.texts.len(), t.content.texts.len());
    // A copy of the copy keeps its content as it is.
    let again = copy_template(&prj, "ACME cover", "ACME cover 2").unwrap();
    assert_eq!(again.content.texts.len(), t.content.texts.len());
    assert!(copy_template(&prj, "Cover sheet", "ACME cover").is_err(), "the name is taken");
    assert!(copy_template(&prj, "Cover sheet", " ").is_err());
    assert!(copy_template(&prj, "Nothing", "X").is_err());
    // Other built-in templates are copied as they are.
    let schematic = copy_template(&prj, "Schematic", "My schematic").unwrap();
    assert!(schematic.content.is_empty() && schematic.values.is_empty());
}
