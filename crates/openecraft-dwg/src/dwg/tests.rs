use super::*;
use acadrust::objects::ObjectType;
use openecraft_core::panel::Face;
use openecraft_core::sample::demo_project;

fn pages_dwg(prj: &Project, pages: &[usize]) -> Result<Vec<u8>, String> {
    pages_dwg_with(prj, &openecraft_analysis::builtin_analysis(prj), pages, true)
}

fn k1_page(prj: &Project) -> usize {
    prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-K1")).unwrap()
}

#[test]
fn pages_as_dwg() {
    let demo = demo_project();
    let dwg = pages_dwg(&demo, &[k1_page(&demo)]).unwrap();
    assert!(dwg.starts_with(b"AC1018"));
    assert!(is_dwg(&dwg));
    let dxf = to_dxf(&dwg).unwrap();
    assert!(dxf.contains("\nOEC_WIRES\n") && dxf.contains("\nOEC_FRAME\n"));
}

#[test]
fn exported_pages_come_back() {
    let demo = demo_project();
    let page = k1_page(&demo);
    let mut prj = Project::default();
    let from_dxf = dxf_import::import_page(&mut prj, &openecraft_core::dxf::pages_dxf_with(&demo, &openecraft_analysis::builtin_analysis(&demo), &[page], true), "x", 0, DxfOptions::default()).unwrap();
    let mut prj = Project::default();
    let r = import_page(&mut prj, &pages_dwg(&demo, &[page]).unwrap(), "Old drawing", 0, DxfOptions::default()).unwrap();
    assert_eq!((r.lines, r.texts), (from_dxf.lines, from_dxf.texts), "{r:?}");
    assert!((r.scale - from_dxf.scale).abs() < 1e-3);
    assert_eq!(prj.pages[r.page].description, "Old drawing");
    assert!(prj.pages[r.page].texts.iter().any(|t| t.text.contains("-K1")));
}

#[test]
fn nc_data_as_dwg() {
    let demo = demo_project();
    let dxf = to_dxf(&nc_dwg(&demo, 0, Face::Plate).unwrap()).unwrap();
    assert!(dxf.contains("\nPLATE\n") && dxf.contains("HOLE_D"));
}

#[test]
fn drawings_are_told_apart_by_content() {
    let demo = demo_project();
    let page = k1_page(&demo);
    let mut prj = Project::default();
    let a = import_drawing(&mut prj, &pages_dwg(&demo, &[page]).unwrap(), "a", 0, DxfOptions::default()).unwrap();
    let b = import_drawing(&mut prj, openecraft_core::dxf::pages_dxf_with(&demo, &openecraft_analysis::builtin_analysis(&demo), &[page], true).as_bytes(), "b", 0, DxfOptions::default()).unwrap();
    assert_eq!(a.lines, b.lines);
    assert_eq!(prj.pages.len(), 3);
}

#[test]
fn files_that_are_no_dwg_are_refused() {
    assert!(!is_dwg(b"0\nSECTION\n"));
    assert!(!is_dwg(b"AC1"));
    assert!(to_dxf(b"hello").unwrap_err().contains("DWG"));
    assert!(to_dxf(b"AC1018 broken").is_err());
    let mut prj = Project::default();
    assert!(import_page(&mut prj, b"AC1015\0\0\0\0\0", "x", 0, DxfOptions::default()).is_err());
    assert_eq!(prj.pages.len(), 1);
}

/// The file header of a drawing of AutoCAD 2004 at `at`, decrypted.
fn file_header(dwg: &[u8], at: usize) -> Vec<u8> {
    dwg[at..at + FILE_HEADER].iter().zip(magic_sequence()).map(|(b, m)| b ^ m).collect()
}

#[test]
fn the_second_file_header_follows_an_empty_page_header() {
    // #1421: nanoCAD repaired the drawings, the empty page header in front of the copy was missing.
    let demo = demo_project();
    let dwg = pages_dwg(&demo, &[k1_page(&demo)]).unwrap();
    let at = dwg.len() - FILE_HEADER;
    assert_eq!(dwg[at - EMPTY_PAGE.len()..at], EMPTY_PAGE);
    assert_eq!(dwg[at..], dwg[0x80..0x80 + FILE_HEADER]);
    let mut header = file_header(&dwg, 0x80);
    assert!(header.starts_with(b"AcFssFcAJMB\0"));
    assert_eq!(header[0x34..0x3C], (at as u64).to_le_bytes());
    let crc = header[0x68..].to_vec();
    header[0x68..].fill(0);
    assert_eq!(crc, crc32(&header).to_le_bytes());
    assert_eq!(with_second_header(dwg.clone()), dwg);
    assert!(to_dxf(&dwg).unwrap().contains("\nOEC_WIRES\n"));
    for dwg in [nc_dwg(&demo, 0, Face::Plate).unwrap(), sheets_dwg(&demo, &openecraft_analysis::builtin_analysis(&demo), &[k1_page(&demo)], true).unwrap()] {
        assert_eq!(dwg[dwg.len() - FILE_HEADER - EMPTY_PAGE.len()..dwg.len() - FILE_HEADER], EMPTY_PAGE);
    }
    // Other bytes are left as they are.
    assert_eq!(with_second_header(b"AC1015 drawing".to_vec()), b"AC1015 drawing");
}

/// A DWG drawing with one text, its texts written in the code page `code_page`.
fn dwg_with_text(text: &str, code_page: &str) -> Vec<u8> {
    let dxf = format!("0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\n0\n10\n10\n20\n10\n40\n2.5\n1\n{text}\n0\nENDSEC\n0\nEOF\n");
    let mut doc = DxfReader::from_reader(Cursor::new(dxf.into_bytes())).unwrap().read().unwrap();
    doc.version = VERSION;
    doc.header.code_page = code_page.into();
    DwgWriter::write_to_vec(&doc).unwrap()
}

#[test]
fn texts_of_a_dwg_keep_their_characters() {
    // In the code page, and beyond it (written as \U+03A9).
    let dwg = dwg_with_text(r"Ferrule 0.75 mm\U+00B2, 10 \U+03A9", "ANSI_1252");
    let mut prj = Project::default();
    let r = import_page(&mut prj, &dwg, "x", 0, DxfOptions::default()).unwrap();
    assert!(prj.pages[r.page].texts.iter().any(|t| t.text == "Ferrule 0.75 mm², 10 Ω"), "{:?}", prj.pages[r.page].texts);
    // A drawing of another code page.
    let dwg = dwg_with_text(r"\U+041A\U+043B\U+0435\U+043C\U+043C\U+0430", "ANSI_1251");
    let dxf = to_dxf(&dwg).unwrap();
    assert!(dxf.contains("\nКлемма\n") && !dxf.contains('\u{FFFD}'), "{dxf}");
    // As a DXF file the texts stay in the code page the file declares.
    let file = dxf_bytes(&dwg).unwrap();
    assert!(std::str::from_utf8(&file).is_err());
    assert!(file.windows(9).any(|w| w == b"ANSI_1251") && file.windows(6).any(|w| w == b"\xCA\xEB\xE5\xEC\xEC\xE0"));
    assert!(dxf_text(&file).contains("\nКлемма"));
}

/// A DXF file of the version `version` in the code page `code_page`, with one text.
fn legacy_dxf(version: &str, code_page: &str, text: &[u8]) -> Vec<u8> {
    let mut dxf = format!("0\r\nSECTION\r\n2\r\nHEADER\r\n9\r\n$ACADVER\r\n1\r\n{version}\r\n9\r\n$DWGCODEPAGE\r\n3\r\n{code_page}\r\n0\r\nENDSEC\r\n").into_bytes();
    dxf.extend_from_slice(b"0\r\nSECTION\r\n2\r\nENTITIES\r\n0\r\nTEXT\r\n8\r\n0\r\n10\r\n10\r\n20\r\n10\r\n40\r\n2.5\r\n1\r\n");
    dxf.extend_from_slice(text);
    dxf.extend_from_slice(b"\r\n0\r\nENDSEC\r\n0\r\nEOF\r\n");
    dxf
}

#[test]
fn texts_of_a_dxf_of_a_code_page_keep_their_characters() {
    let mut prj = Project::default();
    let r = import_drawing(&mut prj, &legacy_dxf("AC1018", "ANSI_1252", b"Ferrule 0.75 mm\xB2"), "x", 0, DxfOptions::default()).unwrap();
    assert!(prj.pages[r.page].texts.iter().any(|t| t.text == "Ferrule 0.75 mm²"), "{:?}", prj.pages[r.page].texts);
    assert!(dxf_text(&legacy_dxf("AC1018", "ANSI_1251", b"\xCA\xEB\xE5\xEC\xEC\xE0")).contains("\nКлемма\r\n"));
    // UTF-8 files stay UTF-8 whatever their header says, and so do files of AutoCAD 2007 on.
    assert!(dxf_text(&legacy_dxf("AC1018", "ANSI_1252", "mm²".as_bytes())).contains("\nmm²\r\n"));
    assert!(dxf_text(&legacy_dxf("AC1021", "ANSI_1252", b"mm\xB2")).contains("\nmm\u{FFFD}\r\n"));
}

/// The layouts of a drawing besides model space with the number of their entities.
fn layouts(doc: &CadDocument) -> Vec<(String, usize, f64, f64)> {
    let mut out: Vec<(i16, String, usize, f64, f64)> = doc
        .objects
        .values()
        .filter_map(|o| match o {
            ObjectType::Layout(l) if l.name != "Model" => {
                let n = doc.block_records.iter().find(|b| b.handle == l.block_record).map_or(0, |b| b.entity_handles.len());
                Some((l.tab_order, l.name.clone(), n, l.paper_width, l.paper_height))
            }
            _ => None,
        })
        .collect();
    out.sort_by_key(|l| l.0);
    out.into_iter().map(|(_, name, n, w, h)| (name, n, w, h)).collect()
}

#[test]
fn pages_as_sheets() {
    let demo = demo_project();
    let an = openecraft_analysis::builtin_analysis(&demo);
    let pages = [0, k1_page(&demo)];
    let doc = sheets(&demo, &an, &pages, true).unwrap();
    // A layout per page with its paper and the entities of the page; model space empty.
    let names: Vec<String> = pages.iter().map(|i| layout_name(&openecraft_core::structure::page_full_name(&demo.pages[*i]), &[])).collect();
    let got = layouts(&doc);
    assert_eq!(got.iter().map(|l| l.0.clone()).collect::<Vec<_>>(), names);
    let page = |i: usize| DxfReader::from_reader(Cursor::new(openecraft_core::dxf::pages_dxf_with(&demo, &an, &[i], true).into_bytes())).unwrap().read().unwrap().model_space_entities().count();
    for (l, i) in got.iter().zip(pages) {
        let (w, h) = openecraft_core::frame::of_page(&demo, i).size();
        assert_eq!((l.2, l.3), (f64::from(w), f64::from(h)));
        assert!(l.1 >= page(i) && page(i) > 20, "{l:?}");
    }
    assert_eq!(doc.model_space_entities().count(), 0);
    assert!(doc.layers.contains("OEC_WIRES") && doc.layers.contains("OEC_FRAME"));
    // Written as DXF and DWG of AutoCAD 2004, the layouts come back.
    let dxf = sheets_dxf(&demo, &an, &pages, true).unwrap();
    assert!(dxf.contains("AC1018") && dxf.contains("AcDbLayout"));
    let back = DxfReader::from_reader(Cursor::new(dxf.into_bytes())).unwrap().read().unwrap();
    assert_eq!(layouts(&back).iter().map(|l| (l.0.clone(), l.1)).collect::<Vec<_>>(), got.iter().map(|l| (l.0.clone(), l.1)).collect::<Vec<_>>());
    // Millimetres, metric, opened on the first layout.
    assert_eq!((back.header.insertion_units, back.header.measurement, back.header.show_model_space), (4, 1, false));
    let dwg = sheets_dwg(&demo, &an, &pages, true).unwrap();
    assert!(dwg.starts_with(b"AC1018"));
    let back = DwgReader::from_stream(Cursor::new(dwg)).read().unwrap();
    assert_eq!(layouts(&back).iter().map(|l| l.0.clone()).collect::<Vec<_>>(), names);
    assert_eq!((back.header.insertion_units, back.header.measurement, back.header.show_model_space), (4, 1, false));
}

#[test]
fn layout_names_are_valid_and_unique() {
    assert_eq!(layout_name("=A1+CAB1/3", &[]), "_A1+CAB1_3");
    assert_eq!(layout_name("Model", &[]), "Model (2)");
    assert_eq!(layout_name("1", &["1".to_string()]), "1 (2)");
    assert_eq!(layout_name(" ", &[]), "Page");
}

#[test]
fn sheets_keep_characters_beyond_ascii() {
    let demo = demo_project();
    let an = openecraft_analysis::builtin_analysis(&demo);
    let page = (0..demo.pages.len()).find(|&i| openecraft_core::dxf::pages_dxf_with(&demo, &an, &[i], true).contains(r"mm\U+00B2")).expect("a page with mm²");
    // In the DXF as \U+XXXX, which means the same in any code page.
    let dxf = sheets_dxf(&demo, &an, &[page], true).unwrap();
    assert!(dxf.is_ascii() && dxf.contains(r"mm\U+00B2") && !dxf.contains("U+FFFD"));
    // In the DWG in its code page: read back, the characters are there.
    assert!(to_dxf(&sheets_dwg(&demo, &an, &[page], true).unwrap()).unwrap().contains("mm²"));
}

/// The block references of a drawing with their attributes (tag, value), sorted.
fn references(doc: &CadDocument) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<_> = doc
        .entities()
        .filter_map(|e| match e {
            EntityType::Insert(i) => Some((i.block_name.clone(), i.attributes.iter().map(|a| (a.tag.clone(), a.value.clone())).collect())),
            _ => None,
        })
        .collect();
    out.sort();
    out
}

#[test]
fn sheets_keep_symbols_as_blocks() {
    let demo = demo_project();
    let an = openecraft_analysis::builtin_analysis(&demo);
    let page = k1_page(&demo);
    let doc = sheets(&demo, &an, &[page], true).unwrap();
    let refs = references(&doc);
    assert_eq!(refs.len(), demo.pages[page].symbols.iter().filter(|s| demo.symbol(&s.sym).is_some()).count());
    let k1 = refs.iter().find(|r| r.1.contains(&(openecraft_core::dxf::TAG_ATTRIBUTE.into(), "-K1".into()))).expect("-K1");
    assert!(k1.1.iter().any(|(tag, value)| tag == "TAG" && value.ends_with("K1")), "{k1:?}");
    // The blocks are defined with the attributes, and the references are in the layout.
    let definition = doc.entities_in_block(&k1.0).filter(|e| matches!(e, EntityType::AttributeDefinition(_))).count();
    assert_eq!(definition, k1.1.len());
    assert!(doc.block_records.get(&k1.0).is_some_and(|b| b.flags.has_attributes));
    assert_eq!(doc.model_space_entities().count(), 0);
    // Written as DXF and as DWG, they come back.
    let dxf = sheets_dxf(&demo, &an, &[page], true).unwrap();
    assert_eq!(references(&DxfReader::from_reader(Cursor::new(dxf.into_bytes())).unwrap().read().unwrap()), refs);
    let dwg = sheets_dwg(&demo, &an, &[page], true).unwrap();
    assert_eq!(references(&DwgReader::from_stream(Cursor::new(dwg)).read().unwrap()), refs);
    // Side by side in model space too.
    let side_by_side = pages_dwg_with(&demo, &an, &[page], true).unwrap();
    assert_eq!(references(&DwgReader::from_stream(Cursor::new(side_by_side)).read().unwrap()), refs);
    // Exploded, there are none.
    assert!(references(&sheets(&demo, &an, &[page], false).unwrap()).is_empty());
}

#[test]
fn pages_as_a_drawing_of_autocad_2004() {
    let demo = demo_project();
    let an = openecraft_analysis::builtin_analysis(&demo);
    let pages = [0, k1_page(&demo)];
    let dxf = pages_dxf_2004(&demo, &an, &pages, true).unwrap();
    assert!(dxf.is_ascii());
    let back = DxfReader::from_reader(Cursor::new(dxf.into_bytes())).unwrap().read().unwrap();
    assert_eq!(back.version, DxfVersion::AC1018);
    // Millimetres, metric; the pages side by side in model space as the R12 drawing has them.
    assert_eq!((back.header.insertion_units, back.header.measurement), (4, 1));
    let r12 = DxfReader::from_reader(Cursor::new(openecraft_core::dxf::pages_dxf_with(&demo, &an, &pages, true).into_bytes())).unwrap().read().unwrap();
    assert_eq!(back.model_space_entities().count(), r12.model_space_entities().count());
    // #1023: the layer of the hidden attributes is off, texts start on their baseline. A text
    // aligned left on its baseline has no alignment point in a DWG (it reads back as 0, 0).
    let off = |doc: &CadDocument| doc.layers.iter().filter(|l| l.is_off()).map(|l| l.name.clone()).collect::<Vec<_>>();
    assert_eq!(off(&back), [openecraft_core::dxf::HIDDEN_LAYER]);
    let shifted = |doc: &CadDocument| doc.entities().filter(|e| match e {
        EntityType::Insert(i) => i.attributes.iter().any(|a| a.horizontal_alignment != acadrust::entities::HorizontalAlignment::Left && a.insertion_point.distance(&a.alignment_point) > 0.5),
        EntityType::Text(t) => t.alignment_point.is_some_and(|p| t.insertion_point.distance(&p) > 0.5),
        _ => false,
    }).count();
    assert!(shifted(&r12) > 20);
    assert_eq!(shifted(&back), shifted(&r12));
    // OpenECraft's layers, line types and text style, used by every text.
    assert!(back.layers.contains("OEC_WIRES") && back.line_types.contains("DASHED"));
    assert!(back.text_styles.get(openecraft_core::dxf::TEXT_STYLE).is_some_and(|s| s.font_file == "arial.ttf"));
    let texts: Vec<&str> = back.entities().filter_map(|e| match e {
        EntityType::Text(t) => Some(t.style.as_str()),
        _ => None,
    }).collect();
    assert!(texts.len() > 20 && texts.iter().all(|s| *s == openecraft_core::dxf::TEXT_STYLE), "{texts:?}");
    // The DWG is the same drawing.
    let dwg = DwgReader::from_stream(Cursor::new(pages_dwg_with(&demo, &an, &pages, true).unwrap())).read().unwrap();
    assert_eq!(dwg.model_space_entities().count(), back.model_space_entities().count());
    assert_eq!((off(&dwg), shifted(&dwg)), (off(&back), shifted(&back)));
    assert_eq!(off(&sheets(&demo, &an, &pages, true).unwrap()), off(&back));
    assert!(dwg.text_styles.get(openecraft_core::dxf::TEXT_STYLE).is_some());
    // Sheets have the text style too.
    assert!(sheets(&demo, &an, &pages, true).unwrap().text_styles.get(openecraft_core::dxf::TEXT_STYLE).is_some());
}

#[test]
fn junction_dots_stay_filled_in_a_dwg() {
    use openecraft_core::model::Wire;
    use openecraft_core::geom::{p, P};
    let mut prj = Project::default();
    for (id, b) in [(1, p(60.0, 60.0)), (2, p(140.0, 60.0)), (3, p(100.0, 86.0))] {
        prj.pages[0].wires.push(Wire { id, a: p(100.0, 60.0), b, ..Default::default() });
    }
    let dxf = to_dxf(&pages_dwg(&prj, &[0]).unwrap()).unwrap();
    // The dot as a polyline with a width, read back as the circle it fills, beside its outline.
    use openecraft_core::dxf_geometry::{geometry, num, parse, Geo};
    let ents = parse(&dxf).unwrap().entities;
    let width = |i: usize| match ents[i][0].1.as_str() {
        "LWPOLYLINE" => num(&ents[i], 43, 0.0).max(num(&ents[i], 40, 0.0)),
        "POLYLINE" => num(&ents[i], 40, 0.0).max(ents.get(i + 1).map_or(0.0, |v| num(v, 40, 0.0))),
        _ => 0.0,
    };
    assert!((0..ents.len()).any(|i| width(i) > 0.1), "a polyline with a width");
    let circles: Vec<(P, f32)> = geometry(&dxf).unwrap().0.into_iter().filter_map(|g| if let Geo::Circle(c, r, _) = g.1 { Some((c, r)) } else { None }).collect();
    assert_eq!(circles.len(), 2, "{circles:?}");
    assert!(circles[0].0.same(circles[1].0) && (circles[0].1 - circles[1].1).abs() < 1e-3, "{circles:?}");
}
