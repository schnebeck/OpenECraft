//! The views OpenECraft ships: the devices by structure and by type, the pages by section and by
//! the page tree, the connections (numbering units), the cables, the messages of the check by
//! category and the comments of the review.

use openecraft_core::forms::{LevelKey, ReportColumn, ReportRoot, ViewDef, ViewInput, ViewLevel};
use openecraft_core::structure::FURTHER_DESIGNATIONS;
use openecraft_i18n::tr_const;

/// The shipped views; their titles and labels are English, translated where they are shown.
pub fn shipped() -> Vec<ViewDef> {
    let devices = |name: &str, title: &'static str, by: LevelKey| ViewDef {
        name: name.into(),
        title: title.into(),
        root: ReportRoot::Device,
        levels: vec![ViewLevel { by }],
        inputs: vec![ViewInput { name: "text".into(), label: tr_const!("Filter devices…").into(), of: vec!["device.tag".into(), FURTHER_DESIGNATIONS.into()] }],
        ..Default::default()
    };
    let pages = |name: &str, title: &'static str, by: LevelKey| ViewDef {
        name: name.into(),
        title: title.into(),
        root: ReportRoot::Page,
        levels: vec![ViewLevel { by }, ViewLevel { by: LevelKey::PanelLayout }],
        ..Default::default()
    };
    vec![
        devices("devices_by_structure", tr_const!("Devices by structure"), LevelKey::Structure),
        devices("devices_by_type", tr_const!("Devices by type"), LevelKey::Type),
        pages("pages", tr_const!("Pages by section"), LevelKey::Section),
        pages("pages_by_structure", tr_const!("Pages by structure"), LevelKey::PageTree),
        ViewDef {
            name: "connections".into(),
            title: tr_const!("Connections").into(),
            root: ReportRoot::WireUnit,
            inputs: vec![ViewInput { name: "text".into(), label: tr_const!("Filter connections…").into(), of: crate::WIRE_NAMES.iter().map(|n| n.to_string()).collect() }],
            ..Default::default()
        },
        ViewDef { name: "cables".into(), title: tr_const!("Cables").into(), root: ReportRoot::Cable, ..Default::default() },
        ViewDef {
            name: "messages".into(),
            title: tr_const!("Messages").into(),
            root: ReportRoot::Issue,
            levels: vec![ViewLevel { by: LevelKey::Format("issue.category".into()) }],
            columns: vec![column(tr_const!("Check"), "issue.check"), column(tr_const!("Message"), "issue.message"), column(tr_const!("Page"), "issue.page"), column(tr_const!("Object"), "issue.object")],
            inputs: vec![ViewInput { name: "text".into(), label: tr_const!("Filter").into(), of: ["issue.message", "issue.code", "issue.page", "issue.object", "issue.check"].map(String::from).to_vec() }],
            ..Default::default()
        },
        ViewDef {
            name: "comments".into(),
            title: tr_const!("Comments").into(),
            root: ReportRoot::Comment,
            columns: vec![column(tr_const!("Number"), "comment.number"), column(tr_const!("Status"), "comment.status"), column(tr_const!("Page"), "comment.page"), column(tr_const!("Author"), "comment.author"), column(tr_const!("Text"), "comment.text")],
            ..Default::default()
        },
    ]
}

/// A column of a shipped view.
fn column(header: &'static str, format: &str) -> ReportColumn {
    ReportColumn { header: header.into(), format: format.into(), ..Default::default() }
}
