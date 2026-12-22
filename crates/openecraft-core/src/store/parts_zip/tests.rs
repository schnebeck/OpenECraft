use super::*;
use openecraft_parts::{base64, Mesh3d, Shared};

fn part(number: &str) -> Part {
    Part { number: number.into(), description: "Contactor".into(), manufacturer: "ACME".into(), ..Default::default() }
}

/// A parts folder with `catalog.json` (licence `CC0`), the parts and a datasheet of the first.
fn folder(parts: &[Part]) -> (MemoryFs, &'static Path) {
    let fs = MemoryFs::new();
    let dir = Path::new("/catalog");
    fs.create_dir_all(&dir.join(PARTS)).unwrap();
    fs.write(&dir.join(CATALOG), br#"{ "catalog": { "id": "acme", "name": "ACME", "licence": "CC0" } }"#).unwrap();
    let stem = crate::storage::part_file::stem(&parts[0].number);
    fs.create_dir_all(&dir.join(format!("{FILES}/{stem}"))).unwrap();
    fs.write(&dir.join(format!("{FILES}/{stem}/sheet.pdf")), b"%PDF-1.4").unwrap();
    parts_folder::write(&fs, dir, parts).unwrap();
    fs.create_dir_all(&dir.join(".cache")).unwrap();
    fs.write(&dir.join(".cache/parts-index.json"), b"{}").unwrap();
    (fs, dir)
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new("2026-12-20");
    for (name, data) in files {
        zip.add(name, data);
    }
    zip.finish()
}

#[test]
fn a_packed_folder_unpacks_to_the_same_parts_and_passes_the_gate() {
    let mesh = Mesh3d { vertices: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], triangles: vec![[0, 1, 2]], colors: Vec::new() };
    let first = Part { picture: base64::encode(&[0xff, 0xd8, 0xff]), model_3d: Some(Shared::new(mesh)), ..part("ACME.K1") };
    let (fs, dir) = folder(&[first, part("ACME.k2")]);
    let bytes = pack(&fs, dir, "2026-12-20").unwrap();
    let names: Vec<String> = read_zip(&bytes).unwrap().into_iter().map(|(name, _)| name).collect();
    assert!(names.iter().all(|n| !n.starts_with(".cache")), "{names:?}");
    assert!(names.contains(&"catalog.json".to_string()) && names.contains(&"files/ACME/K1/sheet.pdf".to_string()), "{names:?}");
    let unpacked = unpack(&bytes).unwrap();
    assert_eq!(unpacked.check(true), Vec::new());
    assert_eq!(unpacked.catalog().map(|c| (c.id, c.licence)), Some(("acme".into(), "CC0".into())));
    let parts = unpacked.parts();
    assert_eq!(parts.iter().map(|(_, p)| p.number.as_str()).collect::<Vec<_>>(), ["ACME.K1", "ACME.k2"]);
    // As the files hold them: the licence of the catalog is not given to the parts.
    assert!(parts.iter().all(|(_, p)| p.licence.is_empty()));
    assert_eq!(parts_folder::read(&fs, dir).into_iter().map(|p| Part { licence: String::new(), ..p }).collect::<Vec<_>>(), parts.iter().map(|(_, p)| p.clone()).collect::<Vec<_>>());
    let sheet = &parts[0].1.attachments[0];
    assert_eq!((sheet.id.as_str(), unpacked.file(&sheet.id)), ("files/ACME/K1/sheet.pdf", Some(b"%PDF-1.4".to_vec())));
}

#[test]
fn an_archive_of_the_folder_itself_is_taken_one_folder_down() {
    let (fs, dir) = folder(&[part("ACME.K1")]);
    let content = fs.read(&dir.join("parts/ACME/K1.json")).unwrap();
    let bytes = zip_of(&[("acme/", b""), ("acme/catalog.json", br#"{ "catalog": { "id": "acme" } }"#), ("acme/parts/ACME/K1.json", &content), ("__MACOSX/acme/._K1.json", b"x"), ("acme/.DS_Store", b"x")]);
    let unpacked = unpack(&bytes).unwrap();
    assert_eq!(unpacked.parts().len(), 1);
    assert_eq!(unpacked.catalog().map(|c| c.id), Some("acme".into()));
}

#[test]
fn names_outside_the_folder_and_other_files_are_refused() {
    for name in ["../evil.json", "/etc/passwd", "parts/../../x.json", "C:/x.json", "parts\\ACME\\K1.json", "parts//K1.json"] {
        assert!(unpack(&zip_of(&[("catalog.json", b"{}"), (name, b"{}")])).is_err(), "{name}");
    }
    assert!(unpack(&zip_of(&[("catalog.json", b"{}"), ("readme.txt", b"hi")])).is_err());
    assert!(unpack(b"no archive").is_err());
}

#[test]
fn a_part_that_fails_the_gate_is_named_by_its_file() {
    let (fs, dir) = folder(&[part("ACME.K1"), Part { description: String::new(), ..part("ACME.K2") }]);
    fs.write(&dir.join("parts/ACME/K3.json"), b"{ \"broken\": ").unwrap();
    let unpacked = unpack(&pack(&fs, dir, "2026-12-20").unwrap()).unwrap();
    let found: Vec<(String, String, &str)> = unpacked.check(true).into_iter().map(|f| (f.file, f.number, f.finding.check)).collect();
    assert_eq!(found, vec![("parts/ACME/K3.json".into(), String::new(), "read"), ("parts/ACME/K2.json".into(), "ACME.K2".into(), "part")]);
    assert_eq!(unpacked.parts().len(), 2);
}

#[test]
fn a_default_licence_is_given_only_to_a_catalog_that_names_none() {
    let licence = |catalog: Option<&[u8]>, default: &str| {
        let mut files: Vec<(&str, &[u8])> = vec![("parts/ACME/K1.json", &b"{}"[..])];
        files.extend(catalog.map(|c| ("catalog.json", c)));
        let unpacked = unpack(&zip_of(&files)).unwrap();
        unpacked.default_licence(default).unwrap();
        unpacked.catalog().map(|c| (c.id, c.licence))
    };
    assert_eq!(licence(Some(&br#"{ "catalog": { "id": "acme" } }"#[..]), "CC0"), Some(("acme".into(), "CC0".into())));
    assert_eq!(licence(Some(&br#"{ "catalog": { "id": "acme", "licence": "MIT" } }"#[..]), "CC0"), Some(("acme".into(), "MIT".into())));
    assert_eq!(licence(None, "CC0"), Some((String::new(), "CC0".into())));
    assert_eq!(licence(None, ""), None);
    assert_eq!(licence(Some(&b"{ broken"[..]), "CC0"), None);
}

#[test]
fn parts_in_no_folder_are_checked_as_written() {
    let clash = part("ACME.K1.MESH");
    let bad_picture = Part { picture: "not base64 !".into(), ..part("ACME.K2") };
    // Only the files: a part without a licence passes.
    let found: Vec<_> = parts_folder::check_unwritten(&[clash, bad_picture, part("ACME.K3")]).unwrap().into_iter().map(|(i, f)| (i, f.finding.check)).collect();
    assert_eq!(found, vec![(0, "clash"), (1, "read")]);
}
