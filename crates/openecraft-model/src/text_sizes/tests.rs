use super::*;
use crate::geom::P;
use crate::model::arrangement::{ArrangedText, TagText, TextSettings, UserDefined};
use crate::model::forms::{Form, FormLayout, ReportForm, Show};
use crate::model::options::{ModelOption, Parked};
use crate::model::report_blocks::{PageTable, ReportPart};
use crate::model::wiring::WireLabel;
use crate::model::{PlacedProp, TextItem};
use crate::symbols::{Anchor, BlockAlign, FieldKind, PropertyBlock};
use std::collections::BTreeMap;

fn form_text() -> FormItem {
    FormItem::Text { pos: P::default(), text: "{page}".into(), size: 1.0, anchor: Anchor::Left, label: false, max_width: 0.0, width_factor: 1.0, bold: false, italic: false, angle: 0.0, color: None, show: Show::default() }
}

/// A project with a text size of every kind [`each`] visits, all of them 2 mm, and a parked
/// text of 0 (the size of the program).
fn every_kind() -> Project {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    pg.texts.push(TextItem::default());
    pg.symbols.push(SymbolInst {
        props: vec![PlacedProp::default()],
        pin_text: Some(ArrangedText::default()),
        contact_text: Some(ArrangedText::default()),
        tag_text: Some(TagText { size: 2.5, ..Default::default() }),
        user_defined: UserDefined { texts: BTreeMap::from([("LABEL".to_string(), TextSettings { size: Some(2.5), ..Default::default() })]) },
        ..Default::default()
    });
    let label = crate::model::panel::ItemLabel { size: Some(3.0), ..Default::default() };
    let item = crate::model::panel::PanelItem { label, ..Default::default() };
    let room_text = crate::model::panel::RoomText { of: crate::model::panel::RoomTextOf::Wall(0), label: crate::model::panel::ItemLabel { size: Some(3.0), ..Default::default() } };
    prj.layout.enclosures.push(crate::model::panel::Enclosure { items: vec![item], plan_texts: vec![room_text], ..Default::default() });
    let text = crate::model::field::FieldText { size: 0.5, ..Default::default() };
    prj.field.segments.push(crate::model::field::Segment { text, ..Default::default() });
    prj.field.places.push(crate::model::field::Place::default());
    let pg = &mut prj.pages[0];
    pg.wires.push(Wire { labels: vec![WireLabel::default()], ..Default::default() });
    pg.report = Some(ReportPart { frozen: Some(PageTable::default()), ..Default::default() });
    let mut parked_page = Page::default();
    parked_page.texts.push(TextItem::default());
    let parked = |item| Parked { page: 0, index: 0, item, order: Vec::new() };
    prj.model_options.options.push(ModelOption {
        parked: vec![parked(Item::Page(Box::new(parked_page))), parked(Item::Text(TextItem::default())), parked(Item::Symbol(Box::new(SymbolInst { props: vec![PlacedProp::default()], ..Default::default() }))), parked(Item::Wire(Box::new(Wire { labels: vec![WireLabel::default()], ..Default::default() })))],
        ..Default::default()
    });
    let block = PropertyBlock { rows: Vec::new(), pos: P::default(), step: P::default(), size: 1.0, anchor: Anchor::Left, angle: 0.0, align: BlockAlign::Start, color: None };
    let text = Prim::Text { pos: P::default(), text: "I>".into(), size: 1.0, anchor: Anchor::Left, angle: None, color: None };
    let field = Prim::Field { kind: FieldKind::Tag, pos: P::default(), size: 1.0, anchor: Anchor::Left, angle: None };
    prj.symbols.push(crate::symlib::UserSymbol { key: "own".into(), prims: vec![text.clone(), field, Prim::PropertyBlock(block)], ..Default::default() });
    prj.forms.title_blocks.push(Form { name: "TB".into(), items: vec![form_text()] });
    let layout = FormLayout { header: vec![form_text()], row: vec![form_text()], ..Default::default() };
    prj.forms.reports.insert(crate::model::ReportId::new("parts"), ReportForm { layout: Some(layout), ..Default::default() });
    prj.forms.schemes.push(crate::model::forms::ReportScheme { name: "S".into(), kind: crate::model::ReportId::new("parts"), form: ReportForm::default() });
    prj.forms.frames.push(crate::frame::PlotFrame { artwork: vec![text.clone()], ..Default::default() });
    prj.layers.push(crate::model::graphics::Layer::default());
    let mut content = crate::model::ops::Clip::default();
    content.texts.push(TextItem::default());
    content.symbols.push(SymbolInst { props: vec![PlacedProp::default()], ..Default::default() });
    content.wires.push(Wire { labels: vec![WireLabel::default()], ..Default::default() });
    content.symbol_defs.push(crate::symlib::UserSymbol { key: "def".into(), prims: vec![text.clone()], ..Default::default() });
    let template = crate::model::page_templates::PageTemplate { name: "T".into(), content, ..Default::default() };
    prj.page_templates.push(template.clone());
    prj.property_db.schemes.push(crate::model::props::Scheme {
        name: "P".into(),
        entries: vec![PlacedProp::default()],
        pin_labels: Some(ArrangedText::default()),
        contact_image: Some(ArrangedText::default()),
        ..Default::default()
    });
    let lib = crate::model::standards::Library { plot_frame: vec![crate::frame::PlotFrame { artwork: vec![text.clone()], ..Default::default() }], page_template: vec![template], ..Default::default() };
    prj.standards.libraries.insert("acme".into(), lib);
    each(&mut prj, &mut |s| *s = 2.0);
    if let Item::Text(t) = &mut prj.model_options.options[0].parked[1].item {
        t.size = 0.0;
    }
    prj.info.properties.remove(ISO_TEXT_HEIGHTS);
    prj
}

fn sizes(prj: &mut Project) -> Vec<f32> {
    let mut v = Vec::new();
    each(prj, &mut |s| v.push(*s));
    v
}

#[test]
fn every_kind_of_text_size_is_visited() {
    // Page: text, property, two arranged texts, wire label, frozen table; parked: page text,
    // text, property, wire label; own symbol: text, field, property block; title block; report
    // form: size, header, row; scheme; frame; stamp; layer; page template: text, property, wire
    // label, symbol definition; placement scheme: entry, pin labels, contact image; standard:
    // frame, page template (4); tag block of the page symbol; label of a panel item; text of the
    // floor plan of a room; name of a segment of the plant layout (the tag of a place left as
    // drawn is none); user defined text of the page symbol.
    assert_eq!(sizes(&mut every_kind()).len(), 38);
}

#[test]
fn each_mode_scales_rounds_or_keeps_the_sizes_and_marks_the_project() {
    let k = OLD_EM * HELVETICA_CAP;
    assert!((k - 0.8975).abs() < 1e-6);
    for (how, want) in [(Upgrade::Scale, 2.0 * k), (Upgrade::ScaleRound, 1.8), (Upgrade::Keep, 2.0)] {
        let mut prj = every_kind();
        assert!(!is_iso(&prj));
        upgrade(&mut prj, how);
        assert!(is_iso(&prj), "{how:?}");
        let v = sizes(&mut prj);
        assert!(v.iter().filter(|s| **s != 0.0).all(|s| (s - want).abs() < 1e-5), "{how:?} {v:?}");
        assert_eq!(v.iter().filter(|s| **s == 0.0).count(), 1, "a size of the program stays one");
    }
    // Rounded never below 0.1.
    let mut prj = every_kind();
    each(&mut prj, &mut |s| *s = 0.02);
    upgrade(&mut prj, Upgrade::ScaleRound);
    assert!(sizes(&mut prj).iter().all(|s| *s == 0.1));
}

#[test]
fn a_new_project_is_marked_and_a_file_without_the_mark_is_not() {
    assert!(is_iso(&Project::default()));
    let mut old = Project::default();
    old.info.properties.clear();
    let read: Project = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
    assert!(!is_iso(&read));
    let read: Project = serde_json::from_str(&serde_json::to_string(&Project::default()).unwrap()).unwrap();
    assert!(is_iso(&read));
    // Only "true" marks a project: a property set to anything else does not.
    old.info.properties.insert(ISO_TEXT_HEIGHTS.into(), "false".into());
    assert!(!is_iso(&old));
    assert_eq!(Upgrade::KEYS.map(Upgrade::parse), [Some(Upgrade::Scale), Some(Upgrade::ScaleRound), Some(Upgrade::Keep)]);
    assert_eq!(Upgrade::parse("shrink"), None);
}

/// The fields of the model named as a size (`size: f32`, `text_size: f32`, …) by file: each is
/// a text size [`each`] visits or is named here as none. A new one fails here until it is one
/// of them.
#[test]
fn every_size_of_the_model_is_known() {
    let expected: BTreeMap<&str, usize> = [
        ("model.rs", 5),                   // installation plan tag, room, legend: font sizes in pt; PlacedProp, TextItem
        ("model/arrangement.rs", 3),       // ArrangedText, TagText, TextSettings
        ("model/panel.rs", 1),             // ItemLabel
        ("model/field.rs", 1),             // FieldText
        ("model/forms.rs", 4),             // Stamp, ReportForm::text_size, FormItem::Text; FormItem::Qr is no text
        ("model/graphics.rs", 1),          // Layer::text_size
        ("model/report_blocks.rs", 1),     // PageTable::text_size
        ("model/revision_style.rs", 1),    // MarkerLook: the height of the revision triangle, no text size
        ("model/wiring.rs", 1),            // WireLabel
        ("props/layout.rs", 1),            // a laid out line, not stored
        ("symbols.rs", 3),                 // PropertyBlock, Prim::Text, Prim::Field
        ("text.rs", 1),                    // TextStyle, not stored
    ]
    .into();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    let mut dirs = vec![root.clone()];
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            if !name.ends_with(".rs") || name.ends_with("tests.rs") {
                continue;
            }
            let n: usize = std::fs::read_to_string(&path)
                .unwrap()
                .lines()
                .map(str::trim)
                .filter(|l| !l.starts_with("//") && !l.contains("fn ") && !l.starts_with("let "))
                .map(|l| l.matches("size: f32").count() + l.matches("size: Option<f32>").count())
                .sum();
            if n > 0 {
                found.insert(name, n);
            }
        }
    }
    let expected: BTreeMap<String, usize> = expected.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    assert_eq!(found, expected);
}
