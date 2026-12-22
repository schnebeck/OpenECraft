//! The built-in exports as registry entries ([`Exporter`]): drawings of the pages
//! (SVG, HTML, DXF), production and PLC lists, the lighting report, marking and the translation dictionary.
//! PDF, DWG, the exchange files (AutomationML, KBL, the harness interface, the wire
//! processing machines, KiCad, FreeCAD) and the panel layout and the harnesses in 3D
//! (glTF, STEP, IGES, IFC, JT, Parasolid XT, SolidCraft) are entries of the format crates,
//! which `openecraft_formats::exporters` lists with these at their places; its pieces `pub` here are what they share. The front ends offer them next to the exports of plugins; the language
//! of the texts is the host's business (`translation::with_language`).

use crate::charset::Charset;
use crate::ext::{Export, Exported, Exporter, Registry};
use crate::netlist::Netlist;
use crate::model::Project;
use crate::params::{optional, param, Args, Kind, Param};
use crate::render::lighting_report;
use crate::analysis::Analysis;
use openecraft_i18n::{tr, tr_const, tr_fmt};

pub const PAGE: Param = param("page", Kind::Str, tr_const!("Page name as shown by list_pages"));
pub const PAGE_OPT: Param = optional("page", Kind::Str, tr_const!("Page name as shown by list_pages (default: all pages)"));
pub const PAGES: Param = optional("pages", Kind::Str, tr_const!("Pages: names and ranges, e.g. 1-3, 5 (default: all pages)"));
pub const OUTPUT: Param = optional("output", Kind::Str, tr_const!("Output mode: colour (default), grey or bw (black and white); the plot style table of the project applies"));
const HARNESS: Param = param("harness", Kind::Str, tr_const!("Harness tag, e.g. -WH1"));
const SYSTEM: Param = optional("system", Kind::Str, tr_const!("System whose IDs the file gets, e.g. erp (default: openecraft, the IDs of this project, to import the file again after it was edited elsewhere)"));
pub const HARNESSES: Param = optional("harness", Kind::Str, tr_const!("Harness tag, e.g. -WH1 (default: all harnesses)"));
const SCHEME: Param = optional("scheme", Kind::Str, tr_const!("Labeling scheme (default: the scheme selected in the project)"));
const PLUGS: Param = optional("plug", Kind::Str, tr_const!("Plug tag, e.g. -X10 (default: all plugs)"));
const HANDOVER_ROOM: Param = optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1); without: every room"));
pub const REVISION_STYLE: Param = optional("style", Kind::Str, tr_const!("Revision style the changes are marked by in this export, by its name; empty: the built-in style (default: the choice of the project)"));
pub const REVISION_SINCE: Param = optional("since", Kind::Str, tr_const!("Revision the changes are marked since in this export, by its name; empty: the last released one (default: the choice of the project)"));
pub const ROOM: Param = optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1; default: all rooms with luminaires or a required illuminance)"));

fn marking_scheme(prj: &Project, a: &Args) -> Result<crate::marking::Scheme, String> {
    let name = a.str("scheme").filter(|s| !s.trim().is_empty());
    crate::marking::scheme(&prj.marking, name).ok_or_else(|| tr_fmt!("No labeling scheme named {}", name.unwrap_or_default()))
}

pub fn page_index(prj: &Project, a: &Args) -> Result<Option<usize>, String> {
    let Some(name) = a.str("page") else { return Ok(None) };
    crate::page_select::find_page(prj, name)?.map(Some).ok_or_else(|| tr_fmt!("No page named {}", name))
}

/// The page given, otherwise all pages.
pub fn pages(prj: &Project, a: &Args) -> Result<Vec<usize>, String> {
    Ok(match page_index(prj, a)? {
        Some(i) => vec![i],
        None => (0..prj.pages.len()).collect(),
    })
}

/// Runs the drawing export `f` with the revision marking of its arguments `style` and `since` ([`REVISION_STYLE`],
/// [`REVISION_SINCE`]): on a copy of the project that marks the changes so, with the changes of the copy. Without
/// them on the project as it is; the project and the screen never change.
pub fn marked<R>(prj: &Project, an: &Analysis, a: &Args, f: impl FnOnce(&Project, &Analysis) -> Result<R, String>) -> Result<R, String> {
    let (style, since) = (a.str("style"), a.str("since"));
    if style.is_none() && since.is_none() {
        return f(prj, an);
    }
    let mut copy = prj.clone();
    crate::revision::set_marking(&mut copy, style, since)?;
    let an = an.with_changes(crate::revision::pending(&copy));
    f(&copy, &an)
}

pub fn with_layout(prj: &Project) -> Result<(), String> {
    if prj.layout.enclosures.is_empty() {
        return Err(tr("The project has no panel layout").into());
    }
    Ok(())
}

/// The harness exports have nothing to write without harnesses (like `kbl`).
pub fn with_harnesses(prj: &Project) -> Result<(), String> {
    if prj.harnesses.is_empty() {
        return Err(tr("The project has no harnesses").into());
    }
    Ok(())
}

pub fn output(a: &Args) -> Result<crate::plotstyle::OutputMode, String> {
    let s = a.str("output").unwrap_or_default();
    crate::plotstyle::OutputMode::parse(s).ok_or_else(|| tr_fmt!("Unknown output mode {}, use colour, grey or bw", s))
}

pub fn text(f: impl Fn(&Project, &Analysis, &Args) -> Result<String, String> + Send + Sync + 'static) -> impl Fn(&Project, &Analysis, &Args) -> Result<Export, String> + Send + Sync + 'static {
    move |prj, an, a| f(prj, an, a).map(Export::Text)
}

/// A text export of the PLC points with the tag names in the characters of the argument
/// `charset` (an export profile), else in `charset`: the content of `f`, which names them
/// in the same characters, and the symbolic names that changed.
fn plc(charset: Charset, f: fn(&Project, &Netlist, &Charset) -> String) -> impl Fn(&Project, &Analysis, &Args) -> Result<Exported, String> + Send + Sync + 'static {
    move |prj, an, a| {
        let charset = crate::interchange::charset_of(a, charset.clone());
        Ok(Exported { content: Export::Text(f(prj, &an.netlist, &charset)), changed: crate::plc::changed_tags(prj, &an.netlist, &charset) })
    }
}

/// The built-in exports in the order of File › Export.
pub fn builtin() -> Vec<Exporter> {
    let mut reg = Registry::default();
    reg.exporter_with("svg", tr_const!("SVG image (one page)"), "svg", false, vec![PAGE, OUTPUT, REVISION_STYLE, REVISION_SINCE], text(|prj, an, a| {
        let i = page_index(prj, a)?.ok_or_else(|| tr("This format needs a page").to_string())?;
        marked(prj, an, a, |prj, an| Ok(crate::svg::page_svg_mode(prj, an, i, output(a)?)))
    }))
    .exporter_with("html", tr_const!("HTML document for printing"), "html", false, vec![PAGES, OUTPUT, REVISION_STYLE, REVISION_SINCE], text(|prj, an, a| {
        let pages = crate::page_select::parse(prj, a.str("pages").unwrap_or_default())?;
        marked(prj, an, a, |prj, an| Ok(crate::svg::print_document_pages(prj, an, &pages, output(a)?)))
    }))
    .exporter_with("wire_list", tr_const!("Production wire list (CSV)"), "csv", false, vec![], text(|prj, an, _| Ok(wire_list::production_wire_list(prj, an).to_csv_bom())))
    .exporter_with("plc_table", tr_const!("PLC symbol table (CSV)"), "csv", false, vec![], plc(crate::plc::identifier(), crate::plc::symbol_table_in))
    .accepts(crate::plc::identifier())
    .exporter_with("plc_variables", tr_const!("PLC global variables (IEC 61131-3)"), "st", false, vec![], plc(crate::plc::identifier(), crate::plc::global_variables_in))
    .accepts(crate::plc::identifier())
    .exporter_with("plc_tia", tr_const!("PLC tag table for Siemens TIA Portal (Excel)"), "xlsx", true, vec![], |prj, an, a| {
        let charset = crate::interchange::charset_of(a, crate::plc::tia_charset());
        let content = Export::Binary(crate::xlsx::write(&[("PLC Tags".into(), crate::plc::tia_tags_in(prj, &an.netlist, &charset))]));
        Ok(Exported { content, changed: crate::plc::changed_tags(prj, &an.netlist, &charset) })
    })
    .accepts(crate::plc::tia_charset())
    .exporter_with("plc_rockwell", tr_const!("PLC tags for Rockwell Studio 5000 (CSV)"), "csv", false, vec![], plc(crate::plc::rockwell_charset(), crate::plc::rockwell_tags_in))
    .accepts(crate::plc::rockwell_charset())
    .exporter_with("plc_step7", tr_const!("PLC symbol table for Siemens STEP 7 classic (SDF)"), "sdf", false, vec![], plc(crate::plc::step7_charset(), crate::plc::step7_sdf_in))
    .accepts(crate::plc::step7_charset())
    .exporter_with("plc_twincat", tr_const!("PLC global variable list for Beckhoff TwinCAT 3 (TcGVL)"), "TcGVL", false, vec![], plc(crate::plc::identifier(), crate::plc::twincat_gvl_in))
    .accepts(crate::plc::identifier())
    .exporter_with("plc_mitsubishi", tr_const!("PLC device comments for Mitsubishi GX Works (CSV)"), "csv", false, vec![], text(|prj, an, _| Ok(crate::plc::mitsubishi_comments(prj, &an.netlist))))
    .exporter_with("plc_schneider", tr_const!("PLC variables for Schneider Control Expert (XSY)"), "xsy", false, vec![], plc(crate::plc::schneider_charset(), crate::plc::schneider_xsy_in))
    .accepts(crate::plc::schneider_charset())
    .exporter_with("plc_plcnext", tr_const!("PLC variables for Phoenix Contact PLCnext Engineer (PLCopen XML)"), "xml", false, vec![], plc(crate::plc::identifier(), crate::plc::plcnext_xml_in))
    .accepts(crate::plc::identifier())
    .exporter_with("nailboard", tr_const!("Harness nailboard drawing to scale (SVG)"), "svg", false, vec![HARNESS], text(|prj, an, a| {
        let tag = a.req("harness");
        crate::nailboard::layout(prj, an, tag).map(|nb| crate::nailboard::svg(&nb)).ok_or_else(|| tr_fmt!("Harness {} has no wires", tag))
    }))
    .exporter_with("pinouts", tr_const!("Connector pin-outs: mating faces and pin tables (SVG)"), "svg", false, vec![PLUGS], text(|prj, an, a| {
        let plugs: Vec<String> = a.str("plug").filter(|p| !p.trim().is_empty()).map(|p| vec![p.to_string()]).unwrap_or_default();
        if let Some(p) = plugs.first().filter(|p| !crate::plugs::plug_tags(prj).contains(p)) {
            return Err(tr_fmt!("No plug {}", p));
        }
        Ok(crate::pinout::svg(prj, &an.netlist, &an.open, &plugs))
    }))
    .exporter_with("lighting_report", tr_const!("Lighting report: a sheet per room with the map of its illuminance (SVG)"), "svg", false, vec![ROOM], text(|prj, _, a| {
        let sheets = lighting_report::sheets_of(prj, a.str("room"))?;
        let (w, h) = lighting_report::stacked(&sheets);
        Ok(crate::svg::drawing_svg(w, h, |d| lighting_report::draw_stacked(d, prj, &sheets)))
    }))
    .exporter_with("lighting_stf", tr_const!("Rooms and luminaires for DIALux and Relux (STF)"), "stf", false, vec![HANDOVER_ROOM], text(|prj, _, a| {
        crate::lighting::stf::of(prj, a.str("room"), &|ri| crate::render::installation_plan::room_description(prj, ri).unwrap_or_default().to_string())
    }))
    .exporter_with("marking", tr_const!("Marking (CSV)"), "csv", false, vec![SCHEME], text(|prj, an, a| {
        let scheme = marking_scheme(prj, a)?;
        Ok(crate::marking::text(&crate::marking::markers(prj, &an.index, &an.connections), &scheme))
    }))
    .exporter_with("marking_xlsx", tr_const!("Marking (Excel)"), "xlsx", true, vec![SCHEME], |prj, an, a| {
        let scheme = marking_scheme(prj, a)?;
        Ok(Export::Binary(crate::marking::xlsx(&crate::marking::markers(prj, &an.index, &an.connections), &scheme)))
    })
    .exporter_with("device_list", tr_const!("Device list (CSV): tag, ID, description, part"), "csv", false, vec![SYSTEM], text(|prj, _, a| Ok(crate::interchange::device_list_csv(prj, a.str("system").unwrap_or_default()))))
    .exporter_with("dictionary", tr_const!("Translation dictionary (CSV)"), "csv", false, vec![], text(|prj, _, _| Ok(crate::translation::to_csv(prj))));
    reg.exporters
}

pub mod wire_list;

#[cfg(test)]
mod tests;
