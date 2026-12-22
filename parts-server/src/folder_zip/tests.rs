use super::*;
use openecraft_parts::portal::{Attachment, AttachmentKind};

#[test]
fn attached_files_get_names_a_file_system_takes_once_per_part() {
    let mut taken = BTreeSet::new();
    let first = file_name("C:/docs/sheet.pdf", &taken);
    assert_eq!(first, "C__docs_sheet.pdf");
    taken.insert(first.to_lowercase());
    assert_eq!(file_name("c:/DOCS/sheet.PDF", &taken), "c__DOCS_sheet (2).PDF");
    assert_eq!(file_name("..", &BTreeSet::new()), "file");
}

#[test]
fn a_packed_catalog_unpacks_with_its_files_under_the_ids_of_their_content() {
    let catalog = Catalog { id: "acme".into(), name: "ACME".into(), licence: "CC0".into(), ..Default::default() };
    let sheet = Attachment { id: "abc".into(), name: "sheet.pdf".into(), kind: AttachmentKind::Datasheet, size: 8 };
    let lost = Attachment { id: "gone".into(), name: "lost.pdf".into(), kind: AttachmentKind::Datasheet, size: 1 };
    let part = Part { number: "ACME.K1".into(), description: "Relay".into(), manufacturer: "ACME".into(), catalog: "acme".into(), attachments: vec![sheet, lost], ..Default::default() };
    let zip = pack(&catalog, vec![part], &|id| (id == "abc").then(|| b"%PDF-1.4".to_vec()), "2026-12-20").unwrap();
    let unpacked = unpack(&zip, "", true).unwrap();
    assert!(unpacked.failed.is_empty(), "{:?}", unpacked.failed);
    assert_eq!(unpacked.catalog.map(|c| (c.id, c.licence)), Some(("acme".into(), "CC0".into())));
    let (file, part) = &unpacked.parts[0];
    assert_eq!(file, "parts/ACME/K1.json");
    assert_eq!(part.attachments.iter().map(|a| (a.id.as_str(), a.name.as_str(), a.size)).collect::<Vec<_>>(), [(sha256_hex(b"%PDF-1.4").as_str(), "sheet.pdf", 8)]);
    assert_eq!(unpacked.files.iter().map(|f| (f.name.as_str(), f.data.as_slice())).collect::<Vec<_>>(), [("sheet.pdf", b"%PDF-1.4".as_slice())]);
}
