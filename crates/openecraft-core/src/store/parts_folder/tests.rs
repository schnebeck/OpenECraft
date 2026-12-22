use super::*;
use crate::fsys::MemoryFs;
use openecraft_parts::quality::Severity;

fn part(number: &str) -> Part {
    Part { number: number.into(), description: "Contactor".into(), manufacturer: "ACME".into(), licence: "Datasheet of ACME".into(), ..Default::default() }
}

/// A parts folder with `parts` in a new memory file system.
fn folder(parts: &[Part]) -> (MemoryFs, &'static Path) {
    let fs = MemoryFs::new();
    let dir = Path::new("/catalog");
    fs.create_dir_all(&dir.join(PARTS)).unwrap();
    write(&fs, dir, parts).unwrap();
    (fs, dir)
}

fn checks(fs: &MemoryFs, dir: &Path) -> Vec<(String, &'static str)> {
    check(fs, dir, true).into_iter().map(|f| (f.file, f.finding.check)).collect()
}

#[test]
fn a_folder_written_as_a_project_writes_its_parts_passes() {
    let (fs, dir) = folder(&[part("ACME.K1"), part("ACME.k2"), part("CON")]);
    assert_eq!(fs.read(&dir.join("parts/ACME/K1.json")).ok().and_then(|b| library::read_parts(&b)).map(|mut p| p.remove(0).number), Some("ACME.K1".into()));
    assert_eq!(check(&fs, dir, true), Vec::new());
}

#[test]
fn a_file_that_is_no_part_or_not_named_by_its_number_is_an_error() {
    let (fs, dir) = folder(&[part("ACME.K1"), part("ACME.K2")]);
    fs.rename(&dir.join("parts/ACME/K2.json"), &dir.join("parts/ACME/K9.json")).unwrap();
    fs.write(&dir.join("parts/ACME/broken.json"), b"{ \"number\": \"ACME.X\" }\n").unwrap();
    // A model beside a part is no part file.
    fs.write(&dir.join("parts/ACME/K1.mesh.json"), b"{}").unwrap();
    assert_eq!(checks(&fs, dir), vec![("parts/ACME/K9.json".into(), "file_name"), ("parts/ACME/broken.json".into(), "read")]);
}

#[test]
fn a_file_not_laid_out_as_a_project_writes_it_is_an_error() {
    let (fs, dir) = folder(&[part("ACME.K1")]);
    let path = dir.join("parts/ACME/K1.json");
    let value: serde_json::Value = serde_json::from_slice(&fs.read(&path).unwrap()).unwrap();
    fs.write(&path, serde_json::to_string(&value).unwrap().as_bytes()).unwrap();
    assert_eq!(checks(&fs, dir), vec![("parts/ACME/K1.json".into(), "canonical")]);
}

#[test]
fn a_file_with_the_line_ends_of_windows_is_written_as_a_project_writes_it() {
    // A checkout by git with `core.autocrlf` (Git for Windows) writes `\r\n`.
    let (fs, dir) = folder(&[part("ACME.K1")]);
    let path = dir.join("parts/ACME/K1.json");
    let text = String::from_utf8(fs.read(&path).unwrap()).unwrap();
    assert!(text.contains('\n') && !text.contains('\r'));
    fs.write(&path, text.replace('\n', "\r\n").as_bytes()).unwrap();
    assert_eq!(check(&fs, dir, true), Vec::new());
}

#[test]
fn the_findings_of_the_parts_name_their_files() {
    let (fs, dir) = folder(&[part("ACME.K1"), Part { licence: String::new(), ..part("ACME.K2") }]);
    let found = check(&fs, dir, true);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].file.as_str(), found[0].number.as_str(), found[0].finding.check, found[0].finding.severity), ("parts/ACME/K2.json", "ACME.K2", "part", Severity::Error));
}

fn with_files() -> Part {
    let mesh = Mesh3d { vertices: vec![[0.0, 0.0, 0.0], [45.0, 0.0, 0.0], [0.0, 90.5, 0.0]], triangles: vec![[0, 1, 2]], colors: Vec::new() };
    let server = Attachment { id: "f-17".into(), name: "manual.pdf".into(), kind: AttachmentKind::Manual, size: 3 };
    Part { picture: base64::encode(b"\xff\xd8 picture"), model_3d: Some(Shared::new(mesh)), attachments: vec![server], ..part("ACME.K1") }
}

#[test]
fn the_picture_and_the_model_go_beside_the_part_file_and_come_back_on_read() {
    let (fs, dir) = folder(&[with_files(), part("ACME.K2")]);
    assert_eq!(fs.read(&dir.join("parts/ACME/K1.jpg")).unwrap(), b"\xff\xd8 picture");
    assert!(fs.exists(&dir.join("parts/ACME/K1.mesh.json")));
    let stored = library::read_parts(&fs.read(&dir.join("parts/ACME/K1.json")).unwrap()).unwrap().remove(0);
    assert!(stored.picture.is_empty() && stored.model_3d.is_none());
    assert_eq!(stored.attachments, with_files().attachments, "attachments on a server stay in the part file");
    let read = read(&fs, dir);
    assert_eq!(read.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ACME.K1", "ACME.K2"]);
    assert_eq!(read[0], with_files());
    assert_eq!(check(&fs, dir, true), Vec::new());
}

#[test]
fn other_files_of_a_part_are_attachments_by_their_folder() {
    let (fs, dir) = folder(&[part("ACME.K1")]);
    fs.create_dir_all(&dir.join("files/ACME/K1")).unwrap();
    fs.write(&dir.join("files/ACME/K1/sheet.pdf"), b"%PDF-").unwrap();
    let k1 = read(&fs, dir).remove(0);
    assert_eq!(k1.attachments, vec![Attachment { id: "files/ACME/K1/sheet.pdf".into(), name: "sheet.pdf".into(), kind: AttachmentKind::Datasheet, size: 5 }]);
    assert_eq!(check(&fs, dir, true), Vec::new());
    // Written again, the part file does not name the file of the folder.
    write(&fs, dir, &[k1]).unwrap();
    assert!(library::read_parts(&fs.read(&dir.join("parts/ACME/K1.json")).unwrap()).unwrap().remove(0).attachments.is_empty());
}

#[test]
fn a_file_of_no_part_and_a_picture_in_the_part_file_are_errors() {
    let (fs, dir) = folder(&[part("ACME.K1")]);
    fs.write(&dir.join("parts/ACME/K9.jpg"), b"jpg").unwrap();
    fs.write(&dir.join("parts/ACME/notes.txt"), b"text").unwrap();
    fs.create_dir_all(&dir.join("files/ACME/K9")).unwrap();
    fs.write(&dir.join("files/ACME/K9/sheet.pdf"), b"pdf").unwrap();
    fs.write(&dir.join("parts/ACME/K1.mesh.json"), b"[1, 2]").unwrap();
    assert_eq!(
        checks(&fs, dir),
        vec![("parts/ACME/K1.mesh.json".into(), "read"), ("parts/ACME/K9.jpg".into(), "stray"), ("parts/ACME/notes.txt".into(), "stray"), ("files/ACME/K9/sheet.pdf".into(), "stray")]
    );
    // A project's part file keeps its picture inside; in a parts folder it is beside it.
    let inline = Project { parts: vec![Part { picture: base64::encode(b"jpg"), ..part("ACME.K2") }], ..Default::default() };
    let mut files = split(&inline).unwrap();
    library::extract(&mut files).unwrap();
    fs.write(&dir.join("parts/ACME/K2.json"), &files[&format!("{}ACME/K2.json", library::part_dir())]).unwrap();
    assert!(checks(&fs, dir).contains(&("parts/ACME/K2.json".into(), "beside")));
}

#[test]
fn parts_that_would_take_one_file_are_refused_and_reported() {
    // `ACME.K1.MESH` would be written over the model of `ACME.K1` where case is ignored.
    let fs = MemoryFs::new();
    let dir = Path::new("/catalog");
    assert!(write(&fs, dir, &[with_files(), part("ACME.K1.MESH")]).unwrap_err().contains("ACME.K1.MESH"));
    assert!(write(&fs, dir, &[part("ACME.K1"), part("ACME.K1")]).unwrap_err().contains("same file"));
    assert!(!fs.exists(&dir.join("parts/ACME/K1.json")), "nothing is written");
    // Put there by another program, the part file in the model's place is named.
    let (fs, dir) = folder(&[part("ACME.K1")]);
    fs.write(&dir.join("parts/ACME/K1.mesh.json"), &fs.read(&dir.join("parts/ACME/K1.json")).unwrap()).unwrap();
    assert_eq!(checks(&fs, dir), vec![("parts/ACME/K1.mesh.json".into(), "clash")]);
}

#[test]
fn the_parts_take_the_licence_of_the_catalog_and_a_catalog_that_does_not_read_is_named() {
    let (fs, dir) = folder(&[Part { licence: String::new(), ..part("ACME.K1") }]);
    fs.write(&dir.join(CATALOG), br#"{ "catalog": { "id": "acme", "licence": "Datasheets of ACME" } }"#).unwrap();
    assert_eq!(check(&fs, dir, true), Vec::new());
    fs.write(&dir.join(CATALOG), b"{ \"catalog\": ").unwrap();
    assert_eq!(checks(&fs, dir), vec![(CATALOG.to_string(), "read"), ("parts/ACME/K1.json".into(), "part")]);
}

#[test]
fn a_path_named_in_a_part_file_is_not_taken() {
    let (fs, dir) = folder(&[part("ACME.K1")]);
    // Put there by hand or by another program: write never names a file of the folder.
    let secret = Attachment { id: "files/../../secret".into(), name: "secret".into(), kind: AttachmentKind::Other, size: 1 };
    let named = Project { parts: vec![Part { attachments: vec![secret], ..part("ACME.K2") }], ..Default::default() };
    let mut files = split(&named).unwrap();
    library::extract(&mut files).unwrap();
    fs.write(&dir.join("parts/ACME/K2.json"), &files[&format!("{}ACME/K2.json", library::part_dir())]).unwrap();
    assert_eq!(checks(&fs, dir), vec![("parts/ACME/K2.json".into(), "beside")]);
    assert!(read(&fs, dir).iter().all(|p| p.attachments.is_empty()));
}

#[test]
fn a_file_of_the_folder_that_is_not_in_it_is_refused_on_write() {
    // Left out of the part file, it would be lost.
    let fs = MemoryFs::new();
    let dir = Path::new("/catalog");
    let sheet = Attachment { id: "files/ACME/K1/sheet.pdf".into(), name: "sheet.pdf".into(), kind: AttachmentKind::Datasheet, size: 5 };
    let k1 = Part { attachments: vec![sheet], ..part("ACME.K1") };
    assert!(write(&fs, dir, std::slice::from_ref(&k1)).unwrap_err().contains("files/ACME/K1/sheet.pdf"));
    assert!(!fs.exists(&dir.join("parts/ACME/K1.json")), "nothing is written");
    // Another part's folder is not this part's.
    let k2 = Part { attachments: k1.attachments.clone(), ..part("ACME.K2") };
    fs.create_dir_all(&dir.join("files/ACME/K1")).unwrap();
    fs.write(&dir.join("files/ACME/K1/sheet.pdf"), b"%PDF-").unwrap();
    assert!(write(&fs, dir, &[k2]).is_err());
    write(&fs, dir, &[k1]).unwrap();
    assert_eq!(read(&fs, dir)[0].attachments.len(), 1);
}

/// #1071: the bundled catalogs are parts folders that pass the gate, and their parts are the
/// ones the project's reader of part files reads from them.
#[test]
fn the_bundled_catalogs_are_parts_folders_that_pass() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openecraft-parts/catalogs");
    for id in openecraft_parts::bundled::ids() {
        let dir = root.join(id);
        let found = check(&crate::fsys::Native, &dir, true);
        assert!(found.is_empty(), "{id}: {found:?}");
        // `bundled::load` and `build.rs` take the part files only: a picture, model or other file
        // beside a bundled part would be lost until they read them too.
        let beside = read(&crate::fsys::Native, &dir).into_iter().filter(|p| !p.picture.is_empty() || p.model_3d.is_some() || p.attachments.iter().any(|a| a.id.starts_with(FILES))).map(|p| p.number).collect::<Vec<_>>();
        assert!(beside.is_empty(), "{id}: bundled::load does not read the files beside these parts yet: {beside:?}");
        let mut read: Vec<String> = walk_listed(&crate::fsys::Native, &dir.join(PARTS)).into_iter().filter_map(|(path, _)| library::read_parts(&std::fs::read(path).unwrap())).flatten().map(|p| p.number).collect();
        let mut loaded: Vec<String> = openecraft_parts::bundled::load(id).unwrap().parts.into_iter().map(|p| p.number).collect();
        read.sort();
        loaded.sort();
        assert!(!read.is_empty());
        assert_eq!(read, loaded, "{id}");
    }
}

#[test]
fn sync_removes_the_files_of_parts_gone_and_writes_only_what_changed() {
    let (fs, dir) = folder(&[with_files(), part("ACME.K2"), part("ACME.K3")]);
    fs.write(&dir.join(CATALOG), b"{}").unwrap();
    fs.create_dir_all(&dir.join("files/ACME/K2")).unwrap();
    fs.write(&dir.join("files/ACME/K2/sheet.pdf"), b"%PDF-").unwrap();
    fs.write(&dir.join("parts/ACME/notes.txt"), b"mine").unwrap();
    // K1 loses its picture and model, K2 is deleted, K3 is renumbered to K4.
    let k1 = Part { picture: String::new(), model_3d: None, ..with_files() };
    let synced = sync(&fs, dir, &[k1.clone(), part("ACME.K4")]).unwrap();
    // K1's part file holds no picture or model: only K4 is written.
    assert_eq!(synced, Synced { written: 1, removed: 4, ..Synced::default() });
    assert_eq!(read(&fs, dir).iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ACME.K1", "ACME.K4"]);
    for gone in ["parts/ACME/K1.jpg", "parts/ACME/K1.mesh.json", "parts/ACME/K2.json", "parts/ACME/K3.json"] {
        assert!(!fs.exists(&dir.join(gone)), "{gone}");
    }
    // What is no part file stays: the catalog, the files of a part, other files.
    for kept in [CATALOG, "files/ACME/K2/sheet.pdf", "parts/ACME/notes.txt"] {
        assert!(fs.exists(&dir.join(kept)), "{kept}");
    }
    // Nothing changed: nothing written, also when a checkout made the line ends `\r\n`.
    let k4 = dir.join("parts/ACME/K4.json");
    let crlf = String::from_utf8(fs.read(&k4).unwrap()).unwrap().replace('\n', "\r\n");
    fs.write(&k4, crlf.as_bytes()).unwrap();
    assert_eq!(sync(&fs, dir, &[k1, part("ACME.K4")]).unwrap(), Synced::default());
}

#[test]
fn sync_refuses_clashing_parts_before_it_changes_anything() {
    let (fs, dir) = folder(&[part("ACME.K1")]);
    assert!(sync(&fs, dir, &[part("ACME.K2"), part("ACME.K2")]).is_err());
    assert_eq!(read(&fs, dir).iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ACME.K1"]);
}

#[test]
fn update_writes_the_edits_and_leaves_the_parts_others_added_or_changed() {
    let (fs, dir) = folder(&[with_files(), part("ACME.K2"), part("ACME.K3")]);
    // Another program adds K5 and changes K3 after the folder was read.
    write(&fs, dir, &[part("ACME.K5"), Part { description: "Changed elsewhere".into(), ..part("ACME.K3") }]).unwrap();
    // The edits: K1 loses its picture and model, K2 is deleted, K4 is new.
    let k1 = Part { picture: String::new(), model_3d: None, ..with_files() };
    let all = [k1.clone(), part("ACME.K3"), part("ACME.K4")];
    let synced = update(&fs, dir, &all, &[k1, part("ACME.K4")], &["ACME.K2".into()], &|_| String::new()).unwrap();
    assert_eq!((synced.written, synced.removed, synced.skipped.len()), (1, 3, 0));
    let read = read(&fs, dir);
    assert_eq!(read.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ACME.K1", "ACME.K3", "ACME.K4", "ACME.K5"]);
    assert_eq!(read[1].description, "Changed elsewhere");
    assert!(read[0].picture.is_empty() && read[0].model_3d.is_none());
    // A picture that is no base64 is left out and named; the part file is written.
    let bad = Part { picture: "not base64!".into(), ..part("ACME.K6") };
    let synced = update(&fs, dir, std::slice::from_ref(&bad), std::slice::from_ref(&bad), &[], &|_| String::new()).unwrap();
    assert_eq!(synced.skipped, ["ACME.K6"]);
    assert!(fs.exists(&dir.join("parts/ACME/K6.json")));
    // Clashes among all the parts are refused before anything changes.
    assert!(update(&fs, dir, &[part("ACME.K7"), part("ACME.K7")], &[part("ACME.K7")], &["ACME.K1".into()], &|_| String::new()).is_err());
    assert!(fs.exists(&dir.join("parts/ACME/K1.json")) && !fs.exists(&dir.join("parts/ACME/K7.json")));
}

#[test]
fn one_part_is_read_as_the_whole_folder_reads_it() {
    let (fs, dir) = folder(&[with_files(), part("ACME.K2")]);
    fs.create_dir_all(&dir.join("files/ACME/K2")).unwrap();
    fs.write(&dir.join("files/ACME/K2/sheet.pdf"), b"%PDF-").unwrap();
    fs.write(&dir.join(CATALOG), br#"{ "catalog": { "licence": "CC-BY 4.0" } }"#).unwrap();
    let mut no_licence = part("ACME.K3");
    no_licence.licence.clear();
    update(&fs, dir, &[no_licence.clone()], &[no_licence], &[], &|_| String::new()).unwrap();
    let licence = licence(&fs, dir);
    assert_eq!(licence, "CC-BY 4.0");
    for whole in read(&fs, dir) {
        let rel = format!("{PARTS}/{}.json", part_file::stem(&whole.number));
        assert_eq!(read_part(&fs, dir, &rel, &whole.number, &licence), Some(whole.clone()), "{rel}");
    }
    assert_eq!(read_part(&fs, dir, "parts/ACME/K1.mesh.json", "ACME.K1", ""), None, "a 3D model is no part");
}

#[test]
fn every_bundled_part_is_read_alone_as_the_folder_reads_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openecraft-parts/catalogs");
    for id in openecraft_parts::bundled::ids() {
        let dir = root.join(id);
        let licence = licence(&crate::fsys::Native, &dir);
        for whole in read(&crate::fsys::Native, &dir) {
            let rel = format!("{PARTS}/{}.json", part_file::stem(&whole.number));
            assert_eq!(read_part(&crate::fsys::Native, &dir, &rel, &whole.number, &licence).as_ref(), Some(&whole), "{id}: {rel}");
        }
    }
}

/// A part with values in fields a variant can set back, and three variants of it.
fn family() -> Vec<Part> {
    let k1 = Part { weight: 0.4, width: 45.0, price: 12.5, voltage: "24 V".into(), accessories: vec!["ACME.AUX".into()], datasheet: "k1.pdf".into(), revision: 7, ..with_files() };
    let of = |id: &str, number: &str, p: &Part| Part { number: number.into(), variant_of: "ACME.K1".into(), variant: id.into(), revision: 3, ..p.clone() };
    let v2 = Part { voltage: "230 V".into(), ..of("2", "ACME.K1-V2", &k1) };
    // Everything the base has and this one does not.
    let v3 = Part { weight: 0.0, accessories: Vec::new(), datasheet: String::new(), description: String::new(), picture: String::new(), model_3d: None, attachments: Vec::new(), ..of("10", "ACME.K1-V10", &k1) };
    // A number of its own, a picture of its own.
    let own = Part { picture: base64::encode(b"\xff\xd8 own"), ..of("B", "OTHER.77", &k1) };
    vec![k1, v2, v3, own]
}

fn none(_: &str) -> String {
    String::new()
}

fn raw(fs: &MemoryFs, dir: &Path, rel: &str) -> serde_json::Value {
    serde_json::from_slice(&fs.read(&dir.join(rel)).unwrap()).unwrap()
}

fn by_number(mut parts: Vec<Part>) -> Vec<Part> {
    parts.sort_by(|a, b| a.number.cmp(&b.number));
    parts
}

#[test]
fn the_variants_of_a_part_are_in_its_file_with_only_what_differs() {
    let (fs, dir) = folder(&family());
    assert_eq!(by_number(read(&fs, dir)), by_number(family()));
    assert_eq!(check(&fs, dir, true).into_iter().filter(|f| f.finding.check != "part").collect::<Vec<_>>(), Vec::new());
    let file = raw(&fs, dir, "parts/ACME/K1.json");
    assert_eq!(file["format"], 2);
    let variants = file["variants"].as_array().unwrap();
    assert_eq!(variants[0], serde_json::json!({ "variant": "2", "number": "ACME.K1-V2", "voltage": "230 V", "revision": 3 }));
    assert_eq!(variants[1]["number"], "ACME.K1-V10", "sorted as people count");
    for key in ["picture", "model_3d"] {
        assert!(variants[1][key].is_null() && variants[1].as_object().unwrap().contains_key(key), "{key}");
    }
    assert_eq!((variants[1]["weight"].as_f64(), variants[1]["description"].as_str()), (Some(0.0), Some("")));
    for rel in ["parts/ACME/K1-V2.json", "parts/ACME/K1-V10.json", "parts/OTHER/77.json", "parts/ACME/K1-V2.jpg", "parts/ACME/K1-V2.mesh.json"] {
        assert!(!fs.exists(&dir.join(rel)), "{rel}");
    }
    assert_eq!(fs.read(&dir.join("parts/OTHER/77.jpg")).unwrap(), b"\xff\xd8 own");
    // One part of the file alone, as the folder read on demand reads it.
    for p in family() {
        assert_eq!(read_part(&fs, dir, "parts/ACME/K1.json", &p.number, ""), Some(p));
    }
    assert_eq!(read_part(&fs, dir, "parts/ACME/K1.json", "ACME.K1-V9", ""), None);
    // A part without variants is written as before.
    let (fs, dir) = folder(&[part("ACME.K1")]);
    let file = raw(&fs, dir, "parts/ACME/K1.json");
    assert!(file["format"] == 1 && file.get("variants").is_none());
}

#[test]
fn a_change_of_the_base_reaches_the_variants_that_do_not_name_the_field() {
    let (fs, dir) = folder(&family());
    let k1 = Part { price: 20.0, voltage: "48 V".into(), description: "New".into(), ..family().remove(0) };
    let all = [std::slice::from_ref(&k1), &family()[1..]].concat();
    update(&fs, dir, &all, &[k1], &[], &none).unwrap();
    let back = read(&fs, dir);
    let get = |n: &str| back.iter().find(|p| p.number == n).unwrap();
    assert_eq!((get("ACME.K1-V2").price, get("ACME.K1-V2").voltage.as_str(), get("ACME.K1-V2").description.as_str()), (20.0, "230 V", "New"));
    assert_eq!((get("ACME.K1-V10").price, get("ACME.K1-V10").description.as_str(), get("ACME.K1-V10").weight), (20.0, "", 0.0));
}

#[test]
fn a_variant_written_alone_keeps_the_others_and_one_removed_goes_alone() {
    let (fs, dir) = folder(&family());
    let v2 = Part { width: 0.0, ..family().remove(1) };
    let mut all = family();
    all[1] = v2.clone();
    update(&fs, dir, &all, std::slice::from_ref(&v2), &[], &none).unwrap();
    assert_eq!(by_number(read(&fs, dir)), by_number(all.clone()));
    // Without a word on the file it was in, a removed variant is known by its base alone.
    let gone = "OTHER.77".to_string();
    all.retain(|p| p.number != gone);
    update(&fs, dir, &all, &[], std::slice::from_ref(&gone), &|n| if n == "OTHER.77" { "ACME.K1".into() } else { String::new() }).unwrap();
    assert_eq!(by_number(read(&fs, dir)), by_number(all));
    assert!(!fs.exists(&dir.join("parts/OTHER/77.jpg")));
}

#[test]
fn the_variants_of_a_removed_part_stay_whole_in_files_of_their_own() {
    let (fs, dir) = folder(&family());
    fs.create_dir_all(&dir.join("files/ACME/K1")).unwrap();
    let rest = family()[1..].to_vec();
    update(&fs, dir, &rest, &[], &["ACME.K1".into()], &none).unwrap();
    assert_eq!(by_number(read(&fs, dir)), by_number(rest.clone()));
    assert!(!fs.exists(&dir.join("parts/ACME/K1.json")) && fs.exists(&dir.join("parts/ACME/K1-V2.json")));
    // The base comes back: each is taken into its file with the next change of it.
    let all = family();
    update(&fs, dir, &all, &all, &[], &none).unwrap();
    assert_eq!(by_number(read(&fs, dir)), by_number(all));
    assert!(fs.exists(&dir.join("parts/ACME/K1.json")) && !fs.exists(&dir.join("parts/ACME/K1-V2.json")) && !fs.exists(&dir.join("parts/OTHER/77.json")));
}

#[test]
fn sync_takes_variants_into_the_file_of_their_base() {
    let (fs, dir) = folder(&family().into_iter().map(|p| Part { variant_of: String::new(), variant: String::new(), ..p }).collect::<Vec<_>>());
    assert!(fs.exists(&dir.join("parts/OTHER/77.json")));
    sync(&fs, dir, &family()).unwrap();
    assert_eq!(by_number(read(&fs, dir)), by_number(family()));
    assert!(!fs.exists(&dir.join("parts/OTHER/77.json")) && !fs.exists(&dir.join("parts/ACME/K1-V2.jpg")));
    assert_eq!(sync(&fs, dir, &family()).unwrap(), Synced::default());
}

#[test]
fn the_files_in_the_folder_of_a_part_are_those_of_its_variants_too() {
    let k1 = part("ACME.K1");
    let v2 = Part { number: "ACME.K1-V2".into(), variant_of: "ACME.K1".into(), variant: "2".into(), ..k1.clone() };
    let v3 = Part { number: "ACME.K1-V3".into(), variant: "3".into(), ..v2.clone() };
    let (fs, dir) = folder(&[k1, v2, v3]);
    for (rel, bytes) in [("files/ACME/K1/sheet.pdf", b"sheet"), ("files/ACME/K1/notes.txt", b"notes")] {
        fs.create_dir_all(&dir.join("files/ACME/K1")).unwrap();
        fs.write(&dir.join(rel), bytes).unwrap();
    }
    let mut all = read(&fs, dir);
    assert!(all.iter().all(|p| p.attachments.len() == 2), "{all:?}");
    assert_eq!(check(&fs, dir, true), Vec::new());
    // One that has only some of them gets those into its own folder.
    all[1].attachments.retain(|a| a.name == "sheet.pdf");
    update(&fs, dir, &all, &all[1..2], &[], &none).unwrap();
    let back = read(&fs, dir);
    assert_eq!(back.iter().map(|p| p.attachments.len()).collect::<Vec<_>>(), [2, 1, 2]);
    assert_eq!(back[1].attachments[0].id, "files/ACME/K1-V2/sheet.pdf");
    // Its base gone, a variant that had all of them has them still.
    let mut rest = back[1..].to_vec();
    rest.iter_mut().for_each(|p| p.price = 1.0);
    update(&fs, dir, &rest, &rest, &["ACME.K1".into()], &none).unwrap();
    assert_eq!(read(&fs, dir).iter().map(|p| p.attachments.len()).collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn a_variant_of_a_part_of_another_folder_has_a_file_of_its_own() {
    let lone = family().remove(1);
    let (fs, dir) = folder(std::slice::from_ref(&lone));
    assert_eq!(read(&fs, dir), [lone]);
    assert_eq!(raw(&fs, dir, "parts/ACME/K1-V2.json")["item"]["variant_of"], "ACME.K1");
}

#[test]
fn a_variant_file_as_versions_before_wrote_it_is_read_and_taken_in() {
    let k1 = Part { weight: 0.4, ..part("ACME.K1") };
    let sparse = Part { number: "ACME.K1.24V".into(), variant_of: "ACME.K1".into(), voltage: "24 V".into(), ..Default::default() };
    let deep = Part { number: "ACME.DEEP".into(), variant_of: "ACME.K1.24V".into(), width: 5.0, ..Default::default() };
    let (fs, dir) = folder(&[k1, sparse, deep]);
    assert!(fs.exists(&dir.join("parts/ACME/K1.24V.json")));
    let all = read(&fs, dir);
    let get = |n: &str| all.iter().find(|p| p.number == n).unwrap();
    assert_eq!((get("ACME.K1.24V").weight, get("ACME.K1.24V").variant.as_str()), (0.4, "24V"));
    assert_eq!((get("ACME.DEEP").variant_of.as_str(), get("ACME.DEEP").voltage.as_str(), get("ACME.DEEP").variant.as_str()), ("ACME.K1", "24 V", "ACME.DEEP"));
    update(&fs, dir, &all, &all, &[], &none).unwrap();
    assert_eq!(by_number(read(&fs, dir)), by_number(all));
    assert!(!fs.exists(&dir.join("parts/ACME/K1.24V.json")) && !fs.exists(&dir.join("parts/ACME/DEEP.json")));
}

#[test]
fn a_file_with_variants_that_does_not_read_is_never_written_over() {
    let (fs, dir) = folder(&family());
    let path = dir.join("parts/ACME/K1.json");
    let good = String::from_utf8(fs.read(&path).unwrap()).unwrap();
    for (bad, found) in [(good.replace("\"format\": 2", "\"format\": 3"), "read"), (good.replace("\"number\": \"ACME.K1-V2\"", "\"number\": 5"), "variant")] {
        assert_ne!(bad, good);
        fs.write(&path, bad.as_bytes()).unwrap();
        assert!(checks(&fs, dir).contains(&("parts/ACME/K1.json".into(), found)), "{:?}", checks(&fs, dir));
        assert!(update(&fs, dir, &family(), &family()[..1], &[], &none).is_err());
        assert_eq!(fs.read(&path).unwrap(), bad.as_bytes());
    }
}

#[test]
fn an_id_twice_in_a_file_is_an_error() {
    let mut parts = family();
    parts[2].variant = "2".into();
    let (fs, dir) = folder(&parts);
    assert!(checks(&fs, dir).contains(&("parts/ACME/K1.json".into(), "variant")));
    assert_eq!(read(&fs, dir).len(), 4);
}

#[test]
fn a_file_of_a_base_that_does_not_read_is_neither_removed_nor_written_over() {
    let conflicted = |good: &str| format!("<<<<<<< ours\n{good}=======\n{good}>>>>>>> theirs\n");
    // A base without variants in its file, a merge left its markers in it: a change of its variant leaves it.
    let (fs, dir) = folder(&family()[..1]);
    let path = dir.join("parts/ACME/K1.json");
    let bad = conflicted(&String::from_utf8(fs.read(&path).unwrap()).unwrap());
    fs.write(&path, bad.as_bytes()).unwrap();
    let v2 = family().remove(1);
    update(&fs, dir, std::slice::from_ref(&v2), std::slice::from_ref(&v2), &[], &none).unwrap();
    assert_eq!(fs.read(&path).unwrap(), bad.as_bytes());
    assert!(fs.exists(&dir.join("parts/ACME/K1.jpg")) && fs.exists(&dir.join("parts/ACME/K1.mesh.json")) && fs.exists(&dir.join("parts/ACME/K1-V2.json")));
    // A file with variants and the markers of a merge is written over by no change.
    let all = family();
    let (fs, dir) = folder(&all);
    let bad = conflicted(&String::from_utf8(fs.read(&path).unwrap()).unwrap());
    fs.write(&path, bad.as_bytes()).unwrap();
    for changed in [&all[..1], &all[1..2]] {
        assert!(update(&fs, dir, changed, changed, &[], &none).is_err());
        assert_eq!(fs.read(&path).unwrap(), bad.as_bytes());
    }
}
