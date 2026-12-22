//! The built-in exports that need this crate (PDF, DXF and DWG and the exchange files of the panel layout
//! and the harnesses in 3D, SolidCraft among them) as registry entries ([`Exporter`]). [`builtin`] is the whole list of
//! `openecraft_core::exporters::builtin` with them at their places in File › Export.

use crate::page_image::{self, DEFAULT_WIDTH, WIDTHS};
use openecraft_core::exporters::{marked, output, page_index, pages, text, with_harnesses, with_layout, HARNESSES, OUTPUT, PAGE, PAGES, PAGE_OPT, REVISION_SINCE, REVISION_STYLE, ROOM};
use openecraft_core::charset::{Changed, Charset};
use openecraft_core::ext::{Export, Exported, Exporter, Registry};
use openecraft_core::params::{optional, Args, Kind, Param};
use openecraft_core::render::{lighting_report, Draw};
use openecraft_harness_formats::wire_machines;
use openecraft_i18n::{tr, tr_const};

const FILE: Param = optional("file", Kind::Str, tr_const!("File name written into the file header"));
const PDFA: Param = optional("pdfa", Kind::Bool, tr_const!("PDF/A-3b for archiving (fonts embedded, XMP metadata, sRGB output intent)"));
const SHEETS: Param = optional("sheets", Kind::Bool, tr_const!("A paper space layout per page (AutoCAD 2004) instead of the pages side by side in model space"));
const EXPLODE: Param = optional("explode", Kind::Bool, tr_const!("Symbols as single lines and texts instead of blocks with their device tags and connection points as attributes"));
const HARNESS_OPT: Param = optional("harness", Kind::Str, tr_const!("Harness tag, e.g. -WH1 (default: the only harness of the project)"));
const ALL_SYMBOLS: Param = optional("all", Kind::Bool, tr_const!("All symbols of the library instead of those the project uses"));
const REFERENCE: Param = optional("reference", Kind::Str, tr_const!("Reference drawing (name or id): the page that has it in its coordinates, for the other trade to take in as an external reference"));
const WITH_REFERENCE: Param = optional("with_reference", Kind::Bool, tr_const!("With the reference drawings themselves (with reference)"));
const WIDTH: Param = optional("width", Kind::Int, tr_const!("Width of the picture in pixels, 100 to 10000 (default: 2000)")).range(*WIDTHS.start(), *WIDTHS.end());
const LAYERS: Param = optional("layers", Kind::Bool, tr_const!("Layers a viewer can switch (one per drawing layer or kind of line)"));


/// What writes a wire machine list with the names and markings in the characters given.
type WireMachine = fn(&openecraft_core::model::Project, &openecraft_core::analysis::Analysis, Option<&str>, Option<&Charset>) -> Result<(String, Vec<Changed>), String>;

/// A wire machine list with the names and markings in the characters of the argument `charset`
/// (an export profile), else as the project has them; and those that changed.
fn wire_machine(accepts: fn() -> Charset, f: WireMachine) -> impl Fn(&openecraft_core::model::Project, &openecraft_core::analysis::Analysis, &Args) -> Result<Exported, String> + Send + Sync + 'static {
    move |prj, an, a| {
        with_harnesses(prj)?;
        let charset = a.value(openecraft_core::interchange::CHARSET).map(|_| openecraft_core::interchange::charset_of(a, accepts()));
        let (text, changed) = f(prj, an, a.str("harness"), charset.as_ref())?;
        Ok(Exported { content: Export::Text(text), changed })
    }
}

/// What draws a sheet of the lighting report.
type Sheet<'a> = Box<dyn Fn(&mut dyn Draw) + 'a>;

/// The page and the reference drawing of the option `reference`, if given.
fn in_reference(prj: &openecraft_core::model::Project, a: &Args) -> Result<Option<(usize, u64)>, String> {
    let Some(key) = a.str("reference").filter(|k| !k.trim().is_empty()) else { return Ok(None) };
    let page = match a.str("page") {
        Some(_) => pages(prj, a)?.first().copied(),
        None => None,
    };
    openecraft_core::ref_drawing::on_page(prj, page, key).map(Some)
}

fn file_name<'a>(a: &'a Args, default: &'a str) -> &'a str {
    a.str("file").filter(|f| !f.trim().is_empty()).unwrap_or(default)
}

fn width(a: &Args) -> i64 {
    a.int("width").unwrap_or(DEFAULT_WIDTH)
}

/// The entries of this crate with the entry of the core list each follows.
const PLACES: &[(&str, &str)] = &[
    ("aml", "plc_plcnext"),
    ("kbl", "aml"),
    ("kbl_zip", "kbl"),
    ("harness_json", "kbl_zip"),
    ("harness_processing", "harness_json"),
    ("wire_komax", "harness_processing"),
    ("wire_schleuniger", "wire_komax"),
    ("wire_rittal", "wire_schleuniger"),
    ("png", "svg"),
    ("png_zip", "png"),
    ("pdf", "html"),
    ("dxf", "pdf"),
    ("dwg", "dxf"),
    ("lighting_report_pdf", "lighting_report"),
    ("lighting_ifc", "lighting_stf"),
    ("harness_gltf", "wire_rittal"),
    ("harness_jt", "harness_gltf"),
    ("harness_solidcraft", "harness_jt"),
    ("gltf", "marking_xlsx"),
    ("step", "gltf"),
    ("iges", "step"),
    ("ifc", "iges"),
    ("jt", "ifc"),
    ("parasolid", "jt"),
    ("solidcraft", "parasolid"),
    ("kicad_netlist", "solidcraft"),
    ("kicad_symbols", "kicad_netlist"),
    ("freecad", "kicad_symbols"),
];

fn entries() -> Vec<Exporter> {
    let mut reg = Registry::default();
    reg
    .exporter_with("aml", tr_const!("PLC hardware (AutomationML)"), "aml", false, vec![], text(|prj, an, _| Ok(openecraft_aml::aml::export(prj, &an.netlist))))
    .exporter_with("kbl", tr_const!("Harness (KBL, VDA 4964)"), "kbl", false, vec![HARNESS_OPT], text(|prj, an, a| openecraft_harness_formats::kbl::export(prj, an, a.str("harness"))))
    .exporter_with("kbl_zip", tr_const!("All harnesses as KBL files (ZIP)"), "zip", true, vec![], |prj, an, _| {
        with_harnesses(prj)?;
        Ok(Export::Binary(openecraft_harness_formats::kbl::zip(prj, an)))
    })
    .exporter_with("harness_json", tr_const!("Harness interface for machines and tools (JSON)"), "json", false, vec![HARNESSES], text(|prj, an, a| {
        with_harnesses(prj)?;
        openecraft_harness_formats::harness_export::document(prj, an, a.str("harness")).map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
    }))
    .exporter_with("harness_processing", tr_const!("Wire processing list for cutting and crimping machines (CSV)"), "csv", false, vec![HARNESSES], text(|prj, an, a| {
        with_harnesses(prj)?;
        openecraft_harness_formats::harness_export::processing_list(prj, an, a.str("harness"))
    }))
    .exporter_with("wire_komax", tr_const!("Wire processing list for Komax machines (CSV)"), "csv", false, vec![HARNESSES], wire_machine(wire_machines::komax_charset, wire_machines::komax_in))
    .accepts(wire_machines::komax_charset())
    .exporter_with("wire_schleuniger", tr_const!("Wire processing list for Schleuniger machines (XML)"), "xml", false, vec![HARNESSES], wire_machine(wire_machines::schleuniger_charset, wire_machines::schleuniger_in))
    .accepts(wire_machines::schleuniger_charset())
    .exporter_with("wire_rittal", tr_const!("Wire processing list for Rittal Wire Terminal (CSV)"), "csv", false, vec![HARNESSES], wire_machine(wire_machines::rittal_charset, wire_machines::rittal_in))
    .accepts(wire_machines::rittal_charset())
    .exporter_with("png", tr_const!("PNG picture (one page)"), "png", true, vec![PAGE, WIDTH, OUTPUT, REVISION_STYLE, REVISION_SINCE], |prj, an, a| {
        let page = page_index(prj, a)?.ok_or_else(|| tr("This format needs a page").to_string())?;
        marked(prj, an, a, |prj, an| page_image::png(prj, an, page, width(a), output(a)?).map(Export::Binary))
    })
    .exporter_with("png_zip", tr_const!("Pages as PNG pictures (ZIP)"), "zip", true, vec![PAGES, WIDTH, OUTPUT, REVISION_STYLE, REVISION_SINCE], |prj, an, a| {
        let pages = openecraft_core::page_select::parse(prj, a.str("pages").unwrap_or_default())?;
        marked(prj, an, a, |prj, an| page_image::png_zip(prj, an, &pages, width(a), output(a)?).map(Export::Binary))
    })
    .exporter_with("pdf", tr_const!("PDF document (bookmarks, linked cross references)"), "pdf", false, vec![PAGES, PDFA, LAYERS, OUTPUT, REVISION_STYLE, REVISION_SINCE], text(|prj, an, a| {
        let options = crate::pdf::Options { pdfa: a.flag("pdfa"), layers: a.flag("layers"), output: output(a)? };
        let pages = openecraft_core::page_select::parse(prj, a.str("pages").unwrap_or_default())?;
        marked(prj, an, a, |prj, an| Ok(crate::pdf::document_pages_with(prj, an, &pages, options)))
    }))
    .exporter_with("dxf", tr_const!("DXF drawing"), "dxf", false, vec![PAGE_OPT, SHEETS, EXPLODE, REFERENCE, WITH_REFERENCE, REVISION_STYLE, REVISION_SINCE], text(|prj, an, a| {
        let (pages, blocks) = (pages(prj, a)?, !a.flag("explode"));
        let reference = in_reference(prj, a)?;
        marked(prj, an, a, |prj, an| {
            if let Some((page, id)) = reference {
                return crate::dwg::ascii_dxf(&crate::dwg::reference_drawing(prj, an, page, id, a.flag("with_reference"), blocks)?);
            }
            if a.flag("sheets") { crate::dwg::sheets_dxf(prj, an, &pages, blocks) } else { crate::dwg::pages_dxf_2004(prj, an, &pages, blocks) }
        })
    }))
    .exporter_with("dwg", tr_const!("DWG drawing"), "dwg", true, vec![PAGE_OPT, SHEETS, EXPLODE, REFERENCE, WITH_REFERENCE, REVISION_STYLE, REVISION_SINCE], |prj, an, a| {
        let (pages, blocks) = (pages(prj, a)?, !a.flag("explode"));
        let reference = in_reference(prj, a)?;
        marked(prj, an, a, |prj, an| {
            if let Some((page, id)) = reference {
                return crate::dwg::reference_dwg(prj, an, page, id, a.flag("with_reference"), blocks).map(Export::Binary);
            }
            if a.flag("sheets") { crate::dwg::sheets_dwg(prj, an, &pages, blocks) } else { crate::dwg::pages_dwg_with(prj, an, &pages, blocks) }.map(Export::Binary)
        })
    })
    .exporter_with("lighting_report_pdf", tr_const!("Lighting report: a page per room with the map of its illuminance (PDF)"), "pdf", false, vec![ROOM], text(|prj, _, a| {
        let sheets = lighting_report::sheets_of(prj, a.str("room"))?;
        let draws: Vec<Sheet<'_>> = (0..sheets.len().max(1)).map(|k| -> Sheet<'_> { let sheets = &sheets; Box::new(move |d| lighting_report::draw_page(d, prj, sheets, k)) }).collect();
        let pages: Vec<openecraft_pdf::pdf::Drawing> = lighting_report::page_titles(prj, &sheets).into_iter().zip(&draws).map(|(title, draw)| openecraft_pdf::pdf::Drawing { title, size: lighting_report::SHEET, draw: draw.as_ref() }).collect();
        Ok(openecraft_pdf::pdf::drawings(&prj.info.name, &pages))
    }))
    .exporter_with("lighting_ifc", tr_const!("Rooms and luminaires for DIALux and Relux (IFC)"), "ifc", false, vec![FILE], text(|prj, _, a| Ok(crate::export3d::rooms_ifc(prj, file_name(a, "rooms.ifc")))))
    .exporter_with("harness_gltf", tr_const!("Harnesses in 3D (glTF)"), "gltf", false, vec![HARNESSES], text(|prj, an, a| {
        with_harnesses(prj)?;
        crate::export3d::harness_gltf(prj, an, a.str("harness"))
    }))
    .exporter_with("harness_jt", tr_const!("Harnesses in 3D (JT)"), "jt", true, vec![HARNESSES], |prj, an, a| {
        with_harnesses(prj)?;
        crate::export3d::harness_jt(prj, an, a.str("harness")).map(Export::Binary)
    })
    .exporter_with("harness_solidcraft", tr_const!("Harnesses in 3D (SolidCraft)"), "sc", true, vec![HARNESSES], |prj, an, a| {
        with_harnesses(prj)?;
        crate::export3d::harness_solidcraft(prj, an, a.str("harness")).map(Export::Binary)
    })
    .exporter_with("gltf", tr_const!("Panel layout in 3D (glTF)"), "gltf", false, vec![], text(|prj, _, _| {
        with_layout(prj)?;
        Ok(crate::export3d::gltf(prj))
    }))
    .exporter_with("step", tr_const!("Panel layout in 3D (STEP)"), "stp", false, vec![FILE], text(|prj, _, a| {
        with_layout(prj)?;
        Ok(crate::export3d::step(prj, file_name(a, "panel.stp")))
    }))
    .exporter_with("iges", tr_const!("Panel layout in 3D (IGES)"), "igs", false, vec![FILE], text(|prj, _, a| {
        with_layout(prj)?;
        Ok(crate::export3d::iges(prj, file_name(a, "panel.igs")))
    }))
    .exporter_with("ifc", tr_const!("Panel layout in 3D (IFC)"), "ifc", false, vec![FILE], text(|prj, _, a| {
        with_layout(prj)?;
        Ok(crate::export3d::ifc(prj, file_name(a, "panel.ifc")))
    }))
    .exporter_with("jt", tr_const!("Panel layout in 3D (JT)"), "jt", true, vec![], |prj, _, _| {
        with_layout(prj)?;
        Ok(Export::Binary(crate::export3d::jt(prj)))
    })
    .exporter_with("parasolid", tr_const!("Panel layout in 3D (Parasolid XT)"), "x_t", false, vec![], text(|prj, _, _| {
        with_layout(prj)?;
        Ok(crate::export3d::parasolid(prj))
    }))
    .exporter_with("solidcraft", tr_const!("Panel layout in 3D (SolidCraft)"), "sc", true, vec![], |prj, _, _| {
        with_layout(prj)?;
        Ok(Export::Binary(crate::export3d::solidcraft(prj)))
    })
    .exporter_with("kicad_netlist", tr_const!("KiCad netlist of the devices and potentials (.net)"), "net", false, vec![], text(|prj, an, _| Ok(openecraft_kicad::kicad::net::export(prj, an))))
    .exporter_with("kicad_symbols", tr_const!("KiCad symbol library (.kicad_sym)"), "kicad_sym", false, vec![ALL_SYMBOLS], text(|prj, _, a| Ok(openecraft_kicad::kicad::sym::export_project(prj, a.flag("all")))))
    .exporter_with("freecad", tr_const!("Panel layout in 3D for FreeCAD (macro)"), "FCMacro", false, vec![], text(|prj, _, _| {
        with_layout(prj)?;
        Ok(openecraft_freecad::freecad::macro_text(prj))
    }));
    reg.exporters
}

/// The built-in exports in the order of File › Export.
pub fn builtin() -> Vec<Exporter> {
    let mut all = openecraft_core::exporters::builtin();
    for (entry, (name, after)) in entries().into_iter().zip(PLACES) {
        debug_assert_eq!(&entry.name, name);
        let at = all.iter().position(|e| e.name == *after).expect("the entry it follows") + 1;
        all.insert(at, entry);
    }
    all
}

#[cfg(test)]
mod tests;
