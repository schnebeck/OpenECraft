//! DWG export and import (AutoCAD 2004 binary drawings, read: R12 … 2018) through the
//! DXF code: the drawing is converted with `acadrust`, so pages, NC data and imported
//! drawings look exactly like their DXF counterparts. The DXF export of the pages is
//! converted the same way into a DXF of AutoCAD 2004 ([`pages_dxf_2004`]), with the
//! layers, line types and text style of [`openecraft_core::dxf`]. Pages can also be written as
//! sheets: a paper space layout per page in one DXF or DWG drawing ([`sheets`]). The
//! symbols are block references with their fields as attributes, unless exploded.

use openecraft_dxf::dxf_import::{self, DxfImport, DxfOptions};
use openecraft_core::model::Project;
use acadrust::io::dwg::{checksum::magic_sequence, crc::crc32};
use acadrust::io::dxf::code_page::{self, LegacyEncoding};
use acadrust::objects::ObjectType;
use acadrust::types::{DxfVersion, Handle};
use acadrust::{BlockRecord, CadDocument, DwgReadOptions, DwgReader, DwgWriter, DxfReader, DxfWriter, EntityType, Layer};
use openecraft_i18n::{tr, tr_fmt};
use std::borrow::Cow;
use std::io::Cursor;

/// Version of the written drawings: AutoCAD 2004, read by every current CAD program.
const VERSION: DxfVersion = DxfVersion::AC1018;

/// Whether the bytes are a DWG file (`AC10xx` / `AC1.x` version magic).
pub fn is_dwg(bytes: &[u8]) -> bool {
    bytes.len() > 6 && bytes.starts_with(b"AC1") && bytes[3..6].iter().all(u8::is_ascii_alphanumeric)
}

/// A DXF drawing as DWG.
pub fn from_dxf(dxf: &str) -> Result<Vec<u8>, String> {
    let mut doc = DxfReader::from_reader(Cursor::new(dxf.as_bytes().to_vec())).and_then(|r| r.read()).map_err(|e| tr_fmt!("DWG export failed: {}", e))?;
    doc.version = VERSION;
    written_dwg(&doc)
}

/// A drawing as a DWG file.
fn written_dwg(doc: &CadDocument) -> Result<Vec<u8>, String> {
    DwgWriter::write_to_vec(doc).map(with_second_header).map_err(|e| tr_fmt!("DWG export failed: {}", e))
}

/// Length of the encrypted file header of a drawing of AutoCAD 2004 and later: at 0x80
/// and again at the end of the file, where its "second header address" points.
const FILE_HEADER: usize = 0x6C;

/// The empty system page header in front of the second copy of the file header.
const EMPTY_PAGE: [u8; 20] = [0x3B, 0x0E, 0x63, 0x41, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0];

/// The end of a drawing of AutoCAD 2004 and later as the ODA readers expect it (#1421):
/// `acadrust` writes the second copy of the file header without the empty page header
/// in front of it, which nanoCAD then reports as a drawing to repair. Inserts it and
/// moves the address of the copy in both copies; other bytes are returned unchanged.
fn with_second_header(mut dwg: Vec<u8>) -> Vec<u8> {
    let magic = magic_sequence();
    let xor = |bytes: &[u8]| bytes.iter().zip(magic).map(|(b, m)| b ^ m).collect::<Vec<u8>>();
    let at = dwg.len().saturating_sub(FILE_HEADER);
    if at < 0x100 + EMPTY_PAGE.len() || dwg[0x80..0x80 + FILE_HEADER] != dwg[at..] || dwg[at - EMPTY_PAGE.len()..at] == EMPTY_PAGE {
        return dwg;
    }
    let mut header = xor(&dwg[at..]);
    if !header.starts_with(b"AcFssFcAJMB\0") || header[0x34..0x3C] != (at as u64).to_le_bytes() {
        return dwg;
    }
    header[0x34..0x3C].copy_from_slice(&((at + EMPTY_PAGE.len()) as u64).to_le_bytes());
    header[0x68..].fill(0);
    let crc = crc32(&header);
    header[0x68..].copy_from_slice(&crc.to_le_bytes());
    let header = xor(&header);
    dwg[0x80..0x80 + FILE_HEADER].copy_from_slice(&header);
    dwg.truncate(at);
    dwg.extend_from_slice(&EMPTY_PAGE);
    dwg.extend_from_slice(&header);
    dwg
}

/// A DWG drawing as ASCII DXF text.
pub fn to_dxf(dwg: &[u8]) -> Result<String, String> {
    let doc = read_dwg(dwg)?;
    let bytes = DxfWriter::new(&doc).write_to_vec().map_err(|e| tr_fmt!("Cannot read the DWG file: {}", e))?;
    Ok(decode(&bytes, legacy_encoding(doc.version, &doc.header.code_page)).replace("\r\n", "\n"))
}

/// A DWG drawing as an ASCII DXF file. Before AutoCAD 2007 the writer encodes the texts
/// in the drawing's code page (`$DWGCODEPAGE`, characters it lacks as `\U+XXXX`), which
/// the file declares, so a CAD program reads them right; later versions are UTF-8.
pub fn dxf_bytes(dwg: &[u8]) -> Result<Vec<u8>, String> {
    DxfWriter::new(&read_dwg(dwg)?).write_to_vec().map_err(|e| tr_fmt!("Cannot read the DWG file: {}", e))
}

fn read_dwg(dwg: &[u8]) -> Result<CadDocument, String> {
    if !is_dwg(dwg) {
        return Err(tr("Not a DWG file").into());
    }
    // Damaged drawings: what the failsafe reader recovers, if anything.
    match DwgReader::from_stream(Cursor::new(dwg.to_vec())).read() {
        Ok(doc) => Ok(doc),
        Err(e) => match DwgReader::from_stream_with_options(Cursor::new(dwg.to_vec()), DwgReadOptions::failsafe()).read() {
            Ok(doc) if doc.entities().next().is_some() => Ok(doc),
            _ => Err(tr_fmt!("Cannot read the DWG file: {}", e)),
        },
    }
}

/// The text of a DXF file. One that is no UTF-8 and older than AutoCAD 2007 has its
/// texts in the code page its header names (`$ACADVER`, `$DWGCODEPAGE`).
pub fn dxf_text(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.into(),
        Err(_) => {
            let (version, code_page) = header(bytes);
            decode(bytes, legacy_encoding(version, code_page))
        }
    }
}

/// `$ACADVER` and `$DWGCODEPAGE` of the header of a DXF file.
fn header(bytes: &[u8]) -> (DxfVersion, &str) {
    let mut lines = bytes.split(|&b| b == b'\n').map(|line| std::str::from_utf8(line).unwrap_or("").trim());
    let (mut version, mut code_page) = (DxfVersion::Unknown, "");
    while let (Some(code), Some(value)) = (lines.next(), lines.next()) {
        match (code, value) {
            ("0", "ENDSEC" | "EOF") => break,
            ("9", "$ACADVER") => version = lines.nth(1).map_or(DxfVersion::Unknown, DxfVersion::from_version_string),
            ("9", "$DWGCODEPAGE") => code_page = lines.nth(1).unwrap_or(""),
            _ => {}
        }
    }
    (version, code_page)
}

/// The code page of the texts of a drawing: none (UTF-8) from AutoCAD 2007 on.
fn legacy_encoding(version: DxfVersion, code_page: &str) -> Option<LegacyEncoding> {
    code_page::encoding_from_code_page(code_page).filter(|_| version < DxfVersion::AC1021)
}

fn decode(bytes: &[u8], encoding: Option<LegacyEncoding>) -> Cow<'_, str> {
    match encoding {
        Some(encoding) => encoding.decode(bytes).0,
        None => String::from_utf8_lossy(bytes),
    }
}

/// A drawing as ASCII DXF text, its texts decoded with the code page it is written in.
fn written_dxf(doc: &CadDocument) -> Result<String, acadrust::DxfError> {
    let bytes = DxfWriter::new(doc).write_to_vec()?;
    Ok(decode(&bytes, legacy_encoding(doc.version, &doc.header.code_page)).replace("\r\n", "\n"))
}

/// Pages as one drawing of AutoCAD 2004 in millimetres, side by side in model space as
/// [`openecraft_core::dxf::pages_dxf_with`] draws them (`blocks`: the symbols as block references).
pub fn pages_drawing(prj: &Project, an: &openecraft_core::analysis::Analysis, pages: &[usize], blocks: bool) -> Result<CadDocument, String> {
    let dxf = openecraft_core::dxf::pages_dxf_with(prj, an, pages, blocks);
    let mut doc = DxfReader::from_reader(Cursor::new(dxf.into_bytes())).and_then(|r| r.read()).map_err(|e| tr_fmt!("DXF export failed: {}", e))?;
    doc.version = VERSION;
    (doc.header.insertion_units, doc.header.measurement) = (4, 1);
    Ok(doc)
}

/// The page `page` in the coordinates of its reference drawing `id` as a drawing of
/// AutoCAD 2004 ([`openecraft_core::dxf::page_dxf_in_reference`]).
pub fn reference_drawing(prj: &Project, an: &openecraft_core::analysis::Analysis, page: usize, id: u64, with_reference: bool, blocks: bool) -> Result<CadDocument, String> {
    let dxf = openecraft_core::dxf::page_dxf_in_reference(prj, an, page, id, with_reference, blocks)?;
    let mut doc = DxfReader::from_reader(Cursor::new(dxf.into_bytes())).and_then(|r| r.read()).map_err(|e| tr_fmt!("DXF export failed: {}", e))?;
    doc.version = VERSION;
    (doc.header.insertion_units, doc.header.measurement) = (4, 1);
    Ok(doc)
}

/// [`reference_drawing`] as a DWG file.
pub fn reference_dwg(prj: &Project, an: &openecraft_core::analysis::Analysis, page: usize, id: u64, with_reference: bool, blocks: bool) -> Result<Vec<u8>, String> {
    written_dwg(&reference_drawing(prj, an, page, id, with_reference, blocks)?)
}

/// [`pages_drawing`] as an ASCII DXF drawing of AutoCAD 2004.
pub fn pages_dxf_2004(prj: &Project, an: &openecraft_core::analysis::Analysis, pages: &[usize], blocks: bool) -> Result<String, String> {
    ascii_dxf(&pages_drawing(prj, an, pages, blocks)?)
}

/// [`pages_drawing`] as a DWG drawing.
pub fn pages_dwg_with(prj: &Project, an: &openecraft_core::analysis::Analysis, pages: &[usize], blocks: bool) -> Result<Vec<u8>, String> {
    written_dwg(&pages_drawing(prj, an, pages, blocks)?)
}

/// An entity of another drawing, to be added to this one: without its handles.
fn detached(e: &EntityType) -> EntityType {
    let mut e = e.clone();
    let c = e.common_mut();
    (c.handle, c.owner_handle, c.layer_handle, c.linetype_handle) = (Handle::NULL, Handle::NULL, None, None);
    if let EntityType::Insert(insert) = &mut e {
        insert.seqend_handle = None;
        for a in &mut insert.attributes {
            (a.common.handle, a.common.owner_handle, a.common.layer_handle, a.common.linetype_handle) = (Handle::NULL, Handle::NULL, None, None);
        }
    }
    e
}

/// The block definitions of `page` that `doc` does not have yet (equal names mean
/// equal blocks, [`openecraft_core::dxf`] names them after their content).
fn copy_blocks(doc: &mut CadDocument, page: &CadDocument) -> Result<(), String> {
    for record in page.block_records.iter().filter(|b| !b.name.starts_with('*')) {
        if doc.block_records.get(&record.name).is_some() {
            continue;
        }
        let mut own = BlockRecord::new(record.name.clone());
        (own.handle, own.block_entity_handle, own.block_end_handle) = (doc.allocate_handle(), doc.allocate_handle(), doc.allocate_handle());
        (own.flags.has_attributes, own.base_point) = (record.flags.has_attributes, record.base_point);
        let owner = own.handle;
        doc.block_records.add(own)?;
        for e in page.entities_in_block(&record.name).filter(|e| !matches!(e, EntityType::Block(_) | EntityType::BlockEnd(_))) {
            let mut e = detached(e);
            e.common_mut().owner_handle = owner;
            doc.add_entity(e).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Name of a layout: the characters layout names cannot have replaced, unique.
fn layout_name(name: &str, taken: &[String]) -> String {
    let clean: String = name.chars().map(|c| if "<>/\\\":;?*|,=`".contains(c) || c.is_control() { '_' } else { c }).take(200).collect();
    let base = if clean.trim().is_empty() { "Page".to_string() } else { clean.trim().to_string() };
    let mut out = base.clone();
    let mut k = 2;
    while out.eq_ignore_ascii_case("Model") || taken.iter().any(|t| t.eq_ignore_ascii_case(&out)) {
        out = format!("{base} ({k})");
        k += 1;
    }
    out
}

/// Pages as one drawing with a paper space layout per page, named after the page
/// (AutoCAD 2004): each layout holds its page at 1:1 in millimetres on its paper, as
/// [`openecraft_core::dxf::pages_dxf_with`] draws it and on the same layers, the symbols as block
/// references unless `blocks` is off; model space stays empty.
pub fn sheets(prj: &Project, an: &openecraft_core::analysis::Analysis, pages: &[usize], blocks: bool) -> Result<CadDocument, String> {
    let failed = |e: acadrust::DxfError| tr_fmt!("DXF export failed: {}", e);
    let mut doc = CadDocument::with_version(VERSION);
    // Millimetres, metric; opened on the first layout.
    (doc.header.insertion_units, doc.header.measurement, doc.header.show_model_space) = (4, 1, false);
    let mut names: Vec<String> = Vec::new();
    for &i in pages {
        let page = DxfReader::from_reader(Cursor::new(openecraft_core::dxf::pages_dxf_with(prj, an, &[i], blocks).into_bytes())).and_then(|r| r.read()).map_err(failed)?;
        for l in page.layers.iter() {
            if doc.layers.contains(&l.name) {
                continue;
            }
            let mut own = Layer::new(l.name.clone());
            (own.color, own.line_type, own.flags) = (l.color, l.line_type.clone(), l.flags);
            doc.layers.add_or_replace(own);
        }
        for t in page.line_types.iter() {
            if doc.line_types.contains(&t.name) {
                continue;
            }
            let mut own = t.clone();
            own.handle = Handle::NULL;
            doc.line_types.add_or_replace(own);
        }
        for t in page.text_styles.iter() {
            if doc.text_styles.contains(&t.name) {
                continue;
            }
            let mut own = t.clone();
            own.handle = Handle::NULL;
            doc.text_styles.add_or_replace(own);
        }
        doc.assign_table_entry_handles();
        copy_blocks(&mut doc, &page).map_err(|e| tr_fmt!("DXF export failed: {}", e))?;
        let name = layout_name(&openecraft_core::structure::page_full_name(&prj.pages[i]), &names);
        if names.is_empty() {
            // The first page takes the layout every drawing has.
            rename_layout(&mut doc, "Layout1", &name);
        } else {
            doc.add_layout(&name).map_err(failed)?;
        }
        let (w, h) = openecraft_core::frame::of_page(prj, i).size();
        let (w, h) = (f64::from(w), f64::from(h));
        if let Some(ObjectType::Layout(l)) = doc.objects.values_mut().find(|o| matches!(o, ObjectType::Layout(l) if l.name == name)) {
            (l.paper_width, l.paper_height, l.plot_paper_units) = (w, h, 1);
            (l.min_limits, l.max_limits) = ((0.0, 0.0), (w, h));
            (l.min_extents, l.max_extents) = ((0.0, 0.0, 0.0), (w, h, 0.0));
        }
        for e in page.model_space_entities() {
            doc.add_entity_to_layout(detached(e), &name).map_err(failed)?;
        }
        names.push(name);
    }
    Ok(doc)
}

fn rename_layout(doc: &mut CadDocument, old: &str, new: &str) {
    for o in doc.objects.values_mut() {
        match o {
            ObjectType::Layout(l) if l.name == old => l.name = new.to_string(),
            ObjectType::Dictionary(d) => {
                for entry in d.entries.iter_mut().filter(|e| e.0 == old) {
                    entry.0 = new.to_string();
                }
            }
            _ => {}
        }
    }
}

/// [`sheets`] as an ASCII DXF drawing.
pub fn sheets_dxf(prj: &Project, an: &openecraft_core::analysis::Analysis, pages: &[usize], blocks: bool) -> Result<String, String> {
    ascii_dxf(&sheets(prj, an, pages, blocks)?)
}

/// A drawing as an ASCII DXF file: characters beyond ASCII as `\U+XXXX`, so the text
/// means the same in the code page the drawing names.
pub fn ascii_dxf(doc: &CadDocument) -> Result<String, String> {
    let dxf = written_dxf(doc).map_err(|e| tr_fmt!("DXF export failed: {}", e))?;
    let mut out = String::with_capacity(dxf.len());
    for c in dxf.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\U+{unit:04X}"));
            }
        }
    }
    Ok(out)
}

/// [`sheets`] as a DWG drawing.
pub fn sheets_dwg(prj: &Project, an: &openecraft_core::analysis::Analysis, pages: &[usize], blocks: bool) -> Result<Vec<u8>, String> {
    written_dwg(&sheets(prj, an, pages, blocks)?)
}

/// NC data of a sheet of an enclosure (face or leaf of the door) as DWG, like
/// [`openecraft_core::production::nc_dxf`].
pub fn nc_dwg(prj: &Project, enc: usize, sheet: impl Into<openecraft_core::panel::Sheet>) -> Result<Vec<u8>, String> {
    from_dxf(&openecraft_core::production::nc_dxf(prj, enc, sheet))
}

/// Inserts a DWG drawing as a new schematic page after `after` (see
/// [`dxf_import::import_page`]).
pub fn import_page(prj: &mut Project, dwg: &[u8], description: &str, after: usize, opts: DxfOptions) -> Result<DxfImport, String> {
    dxf_import::import_page(prj, &to_dxf(dwg)?, description, after, opts)
}

/// A DXF or DWG drawing as DXF text, told apart by the content.
pub fn drawing_dxf(bytes: &[u8]) -> Result<String, String> {
    if is_dwg(bytes) { to_dxf(bytes) } else { Ok(dxf_text(bytes).into_owned()) }
}

/// The modification time (seconds since 1970) and the size of a file; 0 where unknown.
pub fn file_stamp(path: &std::path::Path) -> (u64, u64) {
    let Ok(meta) = std::fs::metadata(path) else { return (0, 0) };
    let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    (modified, meta.len())
}

/// Reads the DXF or DWG file of a reference drawing: its drawing as DXF text, its
/// modification time and its size ([`file_stamp`]).
pub fn read_linked(path: &std::path::Path) -> Result<(String, u64, u64), String> {
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path.display(), openecraft_i18n::io_error(&e)))?;
    let (modified, size) = file_stamp(path);
    Ok((drawing_dxf(&bytes)?, modified, size))
}

/// Imports a DXF or DWG drawing, told apart by the content.
pub fn import_drawing(prj: &mut Project, bytes: &[u8], description: &str, after: usize, opts: DxfOptions) -> Result<DxfImport, String> {
    if is_dwg(bytes) {
        import_page(prj, bytes, description, after, opts)
    } else {
        dxf_import::import_page(prj, &dxf_text(bytes), description, after, opts)
    }
}

#[cfg(test)]
mod tests;
