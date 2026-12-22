use super::*;
use openecraft_core::fsys::MemoryFs;
use openecraft_parts::portal::{Attachment, AttachmentKind};
use openecraft_parts::{base64, Mesh3d, Part, Shared};

fn part(number: &str) -> Part {
    Part { number: number.into(), description: "Contactor".into(), manufacturer: "ACME".into(), ..Default::default() }
}

/// A database of an earlier version: a part with a picture, a 3D model and a file on a parts
/// server, and plain ones, not sorted.
fn earlier() -> PartsDb {
    let mesh = Mesh3d { vertices: vec![[0.0, 0.0, 0.0], [45.0, 0.0, 0.0], [0.0, 90.5, 0.0]], triangles: vec![[0, 1, 2]], colors: Vec::new() };
    let server = Attachment { id: "f-17".into(), name: "manual.pdf".into(), kind: AttachmentKind::Manual, size: 3 };
    let full = Part { picture: base64::encode(b"\xff\xd8 picture"), model_3d: Some(Shared::new(mesh)), attachments: vec![server], ..part("ACME.K1") };
    PartsDb::new(vec![part("ACME.K3"), full, part("acme.k2")])
}

/// A folder of the list as the parts folders spell it on this system.
fn path(root: &str, name: &str) -> String {
    Path::new(root).join(name).display().to_string()
}

fn numbers(db: &PartsDb) -> Vec<&str> {
    db.iter().map(|p| p.number.as_str()).collect()
}

/// The disk in memory as the parts folders take it.
fn disk(fs: &Arc<MemoryFs>) -> Fs {
    fs.clone()
}

/// Parts folders on a disk in memory, the first start of this version when `folders` is none.
fn folders(fs: &Arc<MemoryFs>, folders: Option<Folders>) -> PartsFolders {
    PartsFolders::new(folders, PathBuf::from("/data/parts"), Box::new(Native(fs.clone())))
}

#[test]
fn the_database_of_an_earlier_version_moves_into_the_default_folder_with_every_part() {
    let fs = MemoryFs::shared();
    let mut parts = folders(&fs, None);
    assert!(parts.waiting() && parts.kept().is_none());
    assert_eq!(parts.poll(), None, "nothing is read before the stored database arrived");
    parts.arrived(earlier());
    let db = parts.poll().unwrap();
    let mut sorted = earlier();
    sorted.sort();
    assert_eq!(db, sorted, "every part comes back as it was");
    assert!(parts.in_folder());
    assert_eq!(parts.kept(), Some(&Folders { list: vec![path("/data/parts", "default")], active: 0 }));
    assert!(fs.exists(Path::new("/data/parts/default/parts/ACME/K1.jpg")));
    // The next start reads the folder.
    let mut next = folders(&fs, parts.kept().cloned());
    assert_eq!(next.poll(), Some(sorted));
}

#[test]
fn a_database_that_cannot_move_stays_in_the_store_and_tells_why() {
    let fs = MemoryFs::shared();
    let mut parts = folders(&fs, None);
    // Two parts of one number would take one file.
    parts.arrived(PartsDb::new(vec![part("ACME.K1"), part("ACME.K1")]));
    assert_eq!(parts.poll(), None);
    assert!(parts.off() && parts.kept().is_none());
    assert!(parts.take_trouble().is_some_and(|why| why.contains("ACME.K1")));
}

#[test]
fn a_start_that_lost_the_list_does_not_move_the_database_again_over_later_edits() {
    let fs = MemoryFs::shared();
    let mut parts = folders(&fs, None);
    parts.arrived(earlier());
    let mut db = parts.poll().unwrap();
    db.upsert(part("ACME.NEW"));
    parts.writer(&db).unwrap().run(&db).unwrap();
    // The settings were not written before the app ended: the store's old value arrives again.
    let mut again = folders(&fs, None);
    again.arrived(earlier());
    assert!(again.poll().unwrap().get("ACME.NEW").is_some());
}

#[test]
fn a_save_writes_only_when_the_parts_changed_and_removes_deleted_parts() {
    let fs = MemoryFs::shared();
    let mut parts = folders(&fs, None);
    parts.arrived(earlier());
    let mut db = parts.poll().unwrap();
    assert!(parts.writer(&db).is_none(), "unchanged: nothing to write");
    db.retain(|p| p.number != "ACME.K3");
    parts.writer(&db).unwrap().run(&db).unwrap();
    assert!(parts.writer(&db).is_none());
    assert_eq!(numbers(&open(&disk(&fs), Path::new("/data/parts/default"))), numbers(&db));
}

#[test]
fn switching_folders_keeps_the_edits_of_each() {
    let fs = MemoryFs::shared();
    migrate(&disk(&fs), Path::new("/share/parts"), &PartsDb::new(vec![part("B.1")])).unwrap();
    let mut parts = folders(&fs, None);
    parts.arrived(PartsDb::new(vec![part("A.1")]));
    let mut db = parts.poll().unwrap();
    let b = parts.add("/share/parts");
    // An edit in A, then B.
    db.upsert(part("A.2"));
    parts.switch(b, &db).unwrap();
    db = parts.poll().unwrap();
    assert_eq!(numbers(&db), ["B.1"]);
    // An edit in B, then back to A: both edits are there.
    db.upsert(part("B.2"));
    parts.switch(0, &db).unwrap();
    db = parts.poll().unwrap();
    assert_eq!(numbers(&db), ["A.1", "A.2"]);
    parts.switch(b, &db).unwrap();
    assert_eq!(numbers(&parts.poll().unwrap()), ["B.1", "B.2"]);
    assert_eq!(parts.kept().unwrap().active, b);
}

#[test]
fn reset_starts_an_empty_folder_and_keeps_the_old_one_to_switch_back_to() {
    let fs = MemoryFs::shared();
    let mut parts = folders(&fs, None);
    parts.arrived(earlier());
    let mut db = parts.poll().unwrap();
    db.upsert(part("ACME.EDITED"));
    let dir = parts.reset(&db, "2026-12-20").unwrap();
    assert_eq!(dir, Path::new("/data/parts/2026-12-20"));
    assert_eq!(parts.poll().unwrap(), PartsDb::new(Vec::new()));
    assert_eq!(parts.kept().unwrap().list, [path("/data/parts", "default"), path("/data/parts", "2026-12-20")]);
    // A second reset on the same day gets a folder of its own.
    assert_eq!(parts.reset(&PartsDb::new(Vec::new()), "2026-12-20").unwrap(), Path::new("/data/parts/2026-12-20-2"));
    parts.poll().unwrap();
    parts.switch(0, &PartsDb::new(Vec::new())).unwrap();
    let back = parts.poll().unwrap();
    assert_eq!(back.len(), earlier().len() + 1);
    assert!(back.get("ACME.EDITED").is_some());
}

#[test]
fn the_list_takes_a_folder_once_and_never_drops_the_active_one() {
    let mut list = Folders { list: vec!["/a".into(), "/b".into()], active: 1 };
    assert_eq!(list.add("/b"), 1);
    assert_eq!(list.add("/c"), 2);
    assert!(!list.remove(1));
    assert!(list.remove(0));
    assert_eq!((list.active(), list.list.len()), (Some("/b"), 2));
    assert_eq!(Folders::name("C:\\data\\parts\\default"), "default");
    assert_eq!(Folders::name("/share/parts/"), "parts");
}

#[test]
fn a_save_leaves_the_parts_another_program_added_or_changed_in_the_folder() {
    let fs = MemoryFs::shared();
    let mut parts = folders(&fs, None);
    parts.arrived(PartsDb::new(vec![part("ACME.K1")]));
    let mut db = parts.poll().unwrap();
    // A `git pull` or a colleague on a share adds a part and changes one.
    let dir = Path::new("/data/parts").join(DEFAULT);
    parts_folder::write(&*fs, &dir, &[part("ACME.PULLED"), Part { description: "Changed elsewhere".into(), ..part("ACME.K1") }]).unwrap();
    db.upsert(part("ACME.K2"));
    parts.writer(&db).unwrap().run(&db).unwrap();
    let read = open(&disk(&fs), &dir);
    assert_eq!(numbers(&read), ["ACME.K1", "ACME.K2", "ACME.PULLED"]);
    assert_eq!(read.iter().next().unwrap().description, "Changed elsewhere");
}

#[test]
fn a_failed_write_is_taken_again_by_the_next_with_its_deletions() {
    let fs = MemoryFs::shared();
    let mut parts = folders(&fs, None);
    parts.arrived(PartsDb::new(vec![part("ACME.K1"), part("ACME.K2")]));
    let mut db = parts.poll().unwrap();
    db.retain(|p| p.number != "ACME.K1");
    db.upsert(part("ACME.K3"));
    // The temporary file of K3 cannot be written: a folder is in its place.
    let blocked = Path::new("/data/parts").join(DEFAULT).join("parts/ACME/K3.json.tmp");
    fs.create_dir_all(&blocked).unwrap();
    assert!(parts.writer(&db).unwrap().run(&db).is_err());
    assert!(parts.take_trouble().is_some());
    fs.remove_dir(&blocked).unwrap();
    parts.writer(&db).expect("the edits are written again").run(&db).unwrap();
    assert_eq!(numbers(&open(&disk(&fs), &Path::new("/data/parts").join(DEFAULT))), ["ACME.K2", "ACME.K3"]);
}

#[test]
fn a_switch_right_after_a_failed_write_writes_its_edits_into_the_folder_left() {
    let fs = MemoryFs::shared();
    migrate(&disk(&fs), Path::new("/share/parts"), &PartsDb::new(vec![part("B.1")])).unwrap();
    let mut parts = folders(&fs, None);
    parts.arrived(PartsDb::new(vec![part("ACME.K1")]));
    let mut db = parts.poll().unwrap();
    let b = parts.add("/share/parts");
    db.upsert(part("ACME.K2"));
    let blocked = Path::new("/data/parts").join(DEFAULT).join("parts/ACME/K2.json.tmp");
    fs.create_dir_all(&blocked).unwrap();
    assert!(parts.writer(&db).unwrap().run(&db).is_err());
    fs.remove_dir(&blocked).unwrap();
    // The failure was not taken by a poll before the switch (the save ran on another thread).
    parts.switch(b, &db).unwrap();
    assert_eq!(numbers(&open(&disk(&fs), &Path::new("/data/parts").join(DEFAULT))), ["ACME.K1", "ACME.K2"]);
    assert_eq!(numbers(&parts.poll().unwrap()), ["B.1"]);
    assert!(parts.take_trouble().is_some(), "the failed write is still told");
}

#[test]
fn two_failed_writes_are_both_taken_again_by_the_next() {
    let fs = MemoryFs::shared();
    let mut parts = folders(&fs, None);
    parts.arrived(PartsDb::new(vec![part("ACME.K1")]));
    let mut db = parts.poll().unwrap();
    let dir = Path::new("/data/parts").join(DEFAULT);
    let blocked = [dir.join("parts/ACME/K2.json.tmp"), dir.join("parts/ACME/K3.json.tmp")];
    for b in &blocked {
        fs.create_dir_all(b).unwrap();
    }
    // The next save is handed out before the one before ran, and both fail.
    db.upsert(part("ACME.K2"));
    let first = (parts.writer(&db).unwrap(), db.clone());
    db.upsert(part("ACME.K3"));
    let second = (parts.writer(&db).unwrap(), db.clone());
    assert!(first.0.run(&first.1).is_err());
    assert!(second.0.run(&second.1).is_err());
    for b in &blocked {
        fs.remove_dir(b).unwrap();
    }
    parts.writer(&db).expect("the edits are written again").run(&db).unwrap();
    assert_eq!(numbers(&open(&disk(&fs), &dir)), ["ACME.K1", "ACME.K2", "ACME.K3"]);
}

#[test]
fn the_example_catalog_and_the_bundled_catalogs_move_without_a_change() {
    let fs = MemoryFs::shared();
    migrate(&disk(&fs), Path::new("/example"), &PartsDb::default()).unwrap();
    let bundled: Vec<Part> = openecraft_parts::bundled::all().unwrap().into_iter().flat_map(|b| b.parts).collect();
    let mut seen = std::collections::BTreeSet::new();
    let bundled = PartsDb::new(bundled.into_iter().filter(|p| seen.insert(p.number.to_lowercase())).collect());
    migrate(&disk(&fs), Path::new("/bundled"), &bundled).unwrap();
}

/// A parts folder of 20 parts on a disk in memory (`ACME.K00` …, every third mounted on a wall),
/// opened once so that its index is built, the clock a second on so that no stamp is racily clean.
fn indexed() -> (Arc<MemoryFs>, Fs, PathBuf) {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/data/parts/default");
    let parts: Vec<Part> = (0..20)
        .map(|i| Part { group: if i % 2 == 0 { "Contactors" } else { "Relays" }.into(), mounting: if i % 3 == 0 { "Wall" } else { "" }.into(), ..part(&format!("ACME.K{i:02}")) })
        .collect();
    parts_folder::write(&*fs, &dir, &parts).unwrap();
    memory.advance(std::time::Duration::from_secs(1));
    open(&fs, &dir);
    memory.advance(std::time::Duration::from_secs(1));
    (memory, fs, dir)
}

fn index_file(dir: &Path) -> PathBuf {
    dir.join(".cache").join(parts_index::FILE)
}

#[test]
fn opening_a_folder_reads_no_part_file_until_a_part_is_used() {
    let (memory, fs, dir) = indexed();
    let reads = memory.reads();
    let db = open(&fs, &dir);
    assert_eq!(memory.reads() - reads, 1, "the index, no part file");
    assert_eq!(db.len(), 20);
    assert!(db.numbers().all(|n| !db.is_read(n)));
    let filter = openecraft_parts::PartFilter { wall_mount: true, group: Some("Contactors".into()), ..Default::default() };
    let shown: Vec<&str> = db.summaries().iter().filter(|p| filter.matches(p)).map(|p| p.number.as_str()).collect();
    assert_eq!(shown, ["ACME.K00", "ACME.K06", "ACME.K12", "ACME.K18"], "the tree filters by the summaries");
    assert_eq!(memory.reads() - reads, 1);
    assert_eq!(db.get("ACME.K07").unwrap().licence, "", "read whole");
    assert_eq!(memory.reads() - reads, 2, "the part file of the part used, once");
    assert!(db.is_read("ACME.K07") && !db.is_read("ACME.K08"));
    db.get("ACME.K07");
    assert_eq!(memory.reads() - reads, 2);
}

#[test]
fn a_part_changed_on_disk_before_it_is_used_is_read_as_it_is_now() {
    let (_, fs, dir) = indexed();
    let db = open(&fs, &dir);
    let changed = [Part { description: "Changed elsewhere".into(), ..part("ACME.K03") }];
    parts_folder::update(&*fs, &dir, &changed, &changed, &[], &|_| String::new()).unwrap();
    assert_eq!(db.summaries()[3].description, "Contactor", "the summary of the opening");
    assert_eq!(db.get("ACME.K03").unwrap().description, "Changed elsewhere");
    assert_eq!(open(&fs, &dir).summaries()[3].description, "Changed elsewhere", "opened again, the index has it too");
}

#[test]
fn a_save_reads_and_writes_only_the_parts_that_changed() {
    let (memory, fs, dir) = indexed();
    let mut parts = folders(&memory, Some(Folders { list: vec![dir.display().to_string()], active: 0 }));
    let mut db = parts.poll().unwrap();
    assert!(parts.writer(&db).is_none(), "nothing changed");
    let stamp = |n: &str| fs.stat(&dir.join(format!("parts/ACME/{n}.json"))).unwrap().modified;
    let before: HashMap<String, _> = db.numbers().map(|n| (n.to_string(), stamp(&n[5..]))).collect();
    memory.advance(std::time::Duration::from_secs(1));
    let reads = memory.reads();
    db.get_mut("ACME.K07").unwrap().description = "Changed".into();
    db.retain(|p| p.number != "ACME.K08");
    parts.writer(&db).unwrap().run(&db).unwrap();
    assert_eq!(memory.reads() - reads, 4, "the part files of K07 and K08, read for the edit, for the variants they may hold and to compare on writing");
    assert!(!fs.exists(&dir.join("parts/ACME/K08.json")));
    let written: Vec<&str> = db.numbers().filter(|n| stamp(&n[5..]) != before[*n]).collect();
    assert_eq!(written, ["ACME.K07"]);
    assert_eq!(open(&fs, &dir).get("ACME.K07").unwrap().description, "Changed");
}

#[test]
fn deleting_the_index_of_a_parts_folder_rebuilds_it_and_a_search_returns_the_same_hits() {
    let (_, fs, dir) = indexed();
    let queries = |db: &PartsDb| -> Vec<Vec<String>> {
        let q = |text: &str| openecraft_parts::api::PartQuery { q: Some(text.into()), ..Default::default() };
        [q(""), q("acme k07"), q("contactor"), q("no such part"), openecraft_parts::api::PartQuery { manufacturer: Some("ACME".into()), ..Default::default() }]
            .iter()
            .map(|query| query.search(db.summaries(), 0).parts.into_iter().map(|p| p.number).collect())
            .collect()
    };
    let first = queries(&open(&fs, &dir));
    assert_eq!(first, queries(&PartsDb::new(parts_folder::read(&*fs, &dir))), "the summaries find what the whole parts find");
    fs.remove_file(&index_file(&dir)).unwrap();
    let db = open(&fs, &dir);
    assert!(fs.is_file(&index_file(&dir)), "rebuilt");
    assert_eq!(queries(&db), first);
}

#[test]
fn the_insert_center_reads_no_part_of_the_database() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/data/parts/default");
    let representation = serde_json::json!({ "symbol": { "key": "EMA.CARD", "name": "Card", "plc_channel": { "designation": "1" } } });
    let card = Part { functions: vec![openecraft_parts::FunctionTemplate::default()], eplan_variants: vec![Shared::new(representation)], ..part("ACME.CARD") };
    parts_folder::write(&*fs, &dir, &[card, part("ACME.K1")]).unwrap();
    memory.advance(std::time::Duration::from_secs(1));
    open(&fs, &dir);
    memory.advance(std::time::Duration::from_secs(1));
    let db = open(&fs, &dir);
    let summary = &db.summaries()[0];
    assert!(!summary.functions.is_empty() && summary.has_eplan_representations(), "a device with a PLC card's symbol, known from the index");
    crate::insert_center::symbol_tree(&openecraft_core::model::Project::default(), &db, &crate::insert_center::InsertCenter::default());
    assert!(db.numbers().all(|n| !db.is_read(n)));
}

/// The speed of opening a large parts folder (plan 3.10, PR 5): the bundled parts 70 times under
/// numbers of their own, about 50,000 parts with their 3D models beside them, in the folder
/// `OPENECRAFT_BENCH_DIR` (written on the first run). `OPENECRAFT_BENCH_MODE=whole` reads every
/// part file as the editor did before parts were read on demand. Run by hand:
/// `OPENECRAFT_BENCH_DIR=<dir> cargo test -p openecraft-panes --release --lib opening_a_large -- --ignored --nocapture`.
#[test]
#[ignore = "a benchmark, run by hand"]
fn opening_a_large_parts_folder() {
    let Some(dir) = std::env::var_os("OPENECRAFT_BENCH_DIR").map(PathBuf::from) else { return };
    let whole = std::env::var("OPENECRAFT_BENCH_MODE").is_ok_and(|mode| mode == "whole");
    let fs = openecraft_core::fsys::native();
    if !fs.exists(&dir.join(parts_folder::PARTS)) {
        let mut seen = std::collections::BTreeSet::new();
        let bundled: Vec<Part> = openecraft_parts::bundled::all().unwrap().into_iter().flat_map(|b| b.parts).filter(|p| seen.insert(p.number.to_lowercase())).collect();
        for copy in 0..70 {
            let parts: Vec<Part> = bundled.iter().map(|p| Part { number: format!("{}.C{copy}", p.number), ..p.clone() }).collect();
            parts_folder::write(&*fs, &dir, &parts).unwrap();
        }
    }
    for run in ["first", "second"] {
        let start = std::time::Instant::now();
        let db = if whole {
            let mut db = PartsDb::new(parts_folder::read(&*fs, &dir));
            db.sort();
            db
        } else {
            open(&fs, &dir)
        };
        let opened = start.elapsed().as_millis();
        let number = db.summaries()[db.len() / 2].number.clone();
        let start = std::time::Instant::now();
        let used = db.get(&number).map(|p| p.functions.len());
        println!("{run} open ({}): {} parts in {opened} ms; one part used in {} us ({used:?})", if whole { "whole" } else { "on demand" }, db.len(), start.elapsed().as_micros());
    }
}

#[test]
fn a_variant_edited_or_following_its_base_is_kept_in_the_file_of_the_base() {
    let fs: Fs = MemoryFs::shared();
    let dir = PathBuf::from("/parts/v");
    fs.create_dir_all(&dir.join("parts")).unwrap();
    let base = Part { weight: 2.0, ..part("ACME.K1") };
    let variant = Part { number: "OTHER.9".into(), variant_of: "ACME.K1".into(), variant: "2".into(), voltage: "230 V".into(), weight: 0.0, ..base.clone() };
    let mut db = migrate(&fs, &dir, &PartsDb::new(vec![base, variant])).unwrap();
    let write = |db: &PartsDb, base: &PartsDb| Write { fs: fs.clone(), dir: dir.clone(), base: base.clone(), told: Told::default() }.run(db).unwrap();
    let saved = db.clone();
    db.change("ACME.K1", |p| {
        p.price = 9.0;
        p.weight = 3.0;
    });
    assert_eq!((db.get("OTHER.9").unwrap().price, db.get("OTHER.9").unwrap().weight), (9.0, 0.0));
    write(&db, &saved);
    let back = open(&fs, &dir);
    assert_eq!(back, db);
    // The variant gets another number: the entry of the old one goes from the file.
    let saved = db.clone();
    db.get_mut("OTHER.9").unwrap().number = "OTHER.10".into();
    db.sort();
    write(&db, &saved);
    assert_eq!(open(&fs, &dir).iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ACME.K1", "OTHER.10"]);
    assert!(!fs.exists(&dir.join("parts/OTHER")) || fs.list(&dir.join("parts/OTHER")).unwrap().is_empty());
    // The base gets another number: its variants go with it.
    let saved = db.clone();
    db.change("ACME.K1", |p| p.number = "ACME.K2".into());
    write(&db, &saved);
    let back = open(&fs, &dir);
    assert_eq!(back.get("OTHER.10").map(|p| (p.variant_of.as_str(), p.price)), Some(("ACME.K2", 9.0)));
    assert!(!fs.exists(&dir.join("parts/ACME/K1.json")));
}
