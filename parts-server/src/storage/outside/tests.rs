use super::*;
use crate::auth::sha256_hex;
use crate::storage::catalog_folders::attach;
use crate::storage::tests::temp_file;
use crate::storage::SqliteBackend;
use openecraft_core::storage::part_file;
use openecraft_parts::api::PartQuery;
use openecraft_parts::portal::ChangeKind;
use openecraft_parts::base64;
use std::path::PathBuf;

const NOW: Duration = Duration::ZERO;

fn part(number: &str) -> Part {
    Part { number: number.into(), description: format!("Relay {number}"), manufacturer: "Acme".into(), catalog: "acme".into(), ..Default::default() }
}

/// A server on parts folders with the catalogs `acme` (`ACME.K1` with a picture and a file,
/// `ACME.K2`) and `beta` (no parts), and the folder of its parts.
fn server() -> (Mutex<Store>, PathBuf) {
    let path = temp_file("parts.sqlite");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let dir = path.with_extension("parts");
    let mut store = Store::with_backend(attach(Box::new(SqliteBackend::open(&path).unwrap()), &dir).unwrap(), Vec::new()).unwrap();
    for id in ["acme", "beta"] {
        store.put_catalog(Catalog { id: id.into(), name: id.into(), ..Default::default() }).unwrap();
    }
    store.put_parts("ann", vec![Part { picture: base64::encode(b"\xff\xd8 picture"), ..part("ACME.K1") }, part("ACME.K2")]).unwrap();
    store.attach("ann", "ACME.K1", "sheet.pdf", None, b"%PDF-1".to_vec()).unwrap();
    store.reindex().unwrap();
    (Mutex::new(store), dir)
}

fn end(store: Mutex<Store>, dir: &Path) {
    drop(store);
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}

fn changes(store: &Mutex<Store>, number: &str) -> Vec<ChangeKind> {
    lock(store).history(number).unwrap().iter().map(|h| h.change).collect()
}

fn get(store: &Mutex<Store>, number: &str) -> Part {
    lock(store).get(number).unwrap().unwrap()
}

fn hits(store: &Mutex<Store>, text: &str) -> usize {
    lock(store).search(&PartQuery { q: Some(text.into()), limit: Some(50), ..Default::default() }).unwrap().total
}

/// Changes the text of a file (and its length, as two writes can have the same time).
fn edit(file: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains(from), "{text}");
    std::fs::write(file, text.replace(from, to)).unwrap();
}

/// A part file as another program writes it.
fn put_part(dir: &Path, folder: &str, part: &Part) -> PathBuf {
    parts_folder::update(&Native, &dir.join(folder), std::slice::from_ref(part), std::slice::from_ref(part), &[], &|_| String::new()).unwrap();
    dir.join(folder).join(PARTS).join(format!("{}.json", part_file::stem(&part.number)))
}

#[test]
fn nothing_changed_outside_leaves_the_store_as_it_is() {
    let (store, dir) = server();
    assert_eq!(hits(&store, "relay"), 2);
    assert_eq!(look(&store, NOW).unwrap(), 0);
    // What the server writes itself is no change of another program.
    {
        let mut store = lock(&store);
        store.put_parts("ann", vec![Part { note: "new".into(), ..part("ACME.K2") }, part("ACME.K3")]).unwrap();
        let p = store.attach("ann", "ACME.K2", "a.txt", None, b"a".to_vec()).unwrap().unwrap();
        store.attach("ann", "ACME.K2", "a.txt", None, b"b".to_vec()).unwrap();
        store.attach("ann", "ACME.K2", "b.txt", None, b"b".to_vec()).unwrap();
        assert_eq!(p.attachments.len(), 1);
        let id = store.get("ACME.K2").unwrap().unwrap().attachments[1].id.clone();
        store.detach("ann", "ACME.K2", &id).unwrap();
        let moved = Part { catalog: "beta".into(), ..store.get("ACME.K2").unwrap().unwrap() };
        store.put_parts("ann", vec![moved]).unwrap();
        store.put_catalog(Catalog { id: "gamma".into(), name: "Gamma".into(), ..Default::default() }).unwrap();
        store.delete("ann", "ACME.K3").unwrap();
    }
    let listed = list(&dir).unwrap();
    let groups = lock(&store).outside_groups(&listed);
    assert!(groups.is_empty(), "{groups:?}");
    let revision = lock(&store).revision;
    assert_eq!(look(&store, NOW).unwrap(), 0);
    assert_eq!(lock(&store).revision, revision);
    end(store, &dir);
}

#[test]
fn parts_changed_added_and_removed_are_found_while_the_server_runs() {
    let (store, dir) = server();
    assert_eq!(hits(&store, "relay"), 2);
    edit(&dir.join("acme/parts/ACME/K1.json"), "Relay ACME.K1", "Contactor by hand");
    std::fs::remove_file(dir.join("acme/parts/ACME/K2.json")).unwrap();
    // Names no catalog: it stays in the catalog whose folder it lies in.
    put_part(&dir, "acme", &Part { catalog: String::new(), ..part("ACME.K9") });
    assert_eq!(look(&store, NOW).unwrap(), 3);
    assert_eq!(get(&store, "ACME.K1").description, "Contactor by hand");
    assert_eq!(changes(&store, "ACME.K1")[0], ChangeKind::Changed);
    assert!(lock(&store).get("ACME.K2").unwrap().is_none());
    assert_eq!(changes(&store, "ACME.K2")[0], ChangeKind::Deleted);
    assert_eq!((get(&store, "ACME.K9").catalog.as_str(), changes(&store, "ACME.K9")), ("acme", vec![ChangeKind::Created]));
    assert!(dir.join("acme/parts/ACME/K9.json").is_file());
    assert_eq!(lock(&store).history("ACME.K1").unwrap()[0].user, "", "no user");
    // The search follows.
    assert_eq!((hits(&store, "contactor"), hits(&store, "relay")), (1, 1));
    assert_eq!(look(&store, NOW).unwrap(), 0, "each change once");
    let listed = list(&dir).unwrap();
    assert!(lock(&store).outside_groups(&listed).is_empty(), "nothing left to read");
    // A part back in its file is there again.
    put_part(&dir, "acme", &part("ACME.K2"));
    assert_eq!(look(&store, NOW).unwrap(), 1);
    assert_eq!(changes(&store, "ACME.K2")[0], ChangeKind::Created);
    end(store, &dir);
}

#[test]
fn a_file_with_variants_changed_outside_gives_each_of_its_parts_and_drops_none() {
    let (store, dir) = server();
    let base = get(&store, "ACME.K1");
    let of = |id: &str| Part { number: format!("ACME.K1-V{id}"), variant_of: "ACME.K1".into(), variant: id.into(), voltage: format!("{id} V"), ..base.clone() };
    lock(&store).put_parts("ann", vec![of("2"), of("3")]).unwrap();
    let file = dir.join("acme/parts/ACME/K1.json");
    assert!(!dir.join("acme/parts/ACME/K1-V2.json").exists());
    look(&store, NOW).unwrap();
    // Another program changes the base and one variant in the file of the base.
    edit(&file, "\"Relay ACME.K1\"", "\"Contactor by hand\"");
    edit(&file, "\"3 V\"", "\"30 V\"");
    look(&store, NOW).unwrap();
    assert_eq!((get(&store, "ACME.K1").description.as_str(), get(&store, "ACME.K1-V2").description.as_str()), ("Contactor by hand", "Contactor by hand"));
    assert_eq!((get(&store, "ACME.K1-V2").voltage.as_str(), get(&store, "ACME.K1-V3").voltage.as_str()), ("2 V", "30 V"));
    end(store, &dir);
}

#[test]
fn a_file_put_beside_a_part_or_replaced_is_taken_in_and_a_removed_one_stays() {
    let (store, dir) = server();
    let files = dir.join("acme/files/ACME/K1");
    let old = get(&store, "ACME.K1").attachments[0].id.clone();
    std::fs::write(files.join("wiring.txt"), b"wire it").unwrap();
    std::fs::write(files.join("sheet.pdf"), b"%PDF-2").unwrap();
    std::fs::write(files.join("Thumbs.db"), b"system").unwrap();
    std::fs::write(files.join("~$sheet.docx"), b"open").unwrap();
    assert_eq!(look(&store, NOW).unwrap(), 1);
    let p = get(&store, "ACME.K1");
    let id = |name: &str| p.attachments.iter().find(|a| a.name == name).map(|a| a.id.clone());
    assert_eq!(p.attachments.len(), 2, "{:?}", p.attachments);
    assert_eq!((id("sheet.pdf"), id("wiring.txt")), (Some(sha256_hex(b"%PDF-2")), Some(sha256_hex(b"wire it"))));
    let stored = |id: &str| lock(&store).file(id).unwrap().map(|f| f.data);
    assert_eq!(stored(&sha256_hex(b"%PDF-2")).unwrap(), b"%PDF-2", "the new version is served");
    assert_eq!(stored(&old).unwrap(), b"%PDF-1", "the old one is that of the history");
    // A picture replaced beside the part.
    std::fs::write(dir.join("acme/parts/ACME/K1.jpg"), b"\xff\xd8 another").unwrap();
    assert_eq!(look(&store, NOW).unwrap(), 1);
    assert_eq!(get(&store, "ACME.K1").picture, base64::encode(b"\xff\xd8 another"));
    // Removed: the database has it, the part keeps it.
    std::fs::remove_file(files.join("sheet.pdf")).unwrap();
    assert_eq!(look(&store, NOW).unwrap(), 0);
    assert_eq!(get(&store, "ACME.K1").attachments.len(), 2);
    assert_eq!(stored(&sha256_hex(b"%PDF-2")).unwrap(), b"%PDF-2");
    end(store, &dir);
}

#[test]
fn a_file_put_beside_a_part_is_not_written_over_by_one_attached_on_the_server_before_the_look() {
    let (store, dir) = server();
    let file = dir.join("acme/files/ACME/K2/manual.pdf");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"outside").unwrap();
    lock(&store).attach("ann", "ACME.K2", "manual.pdf", None, b"server".to_vec()).unwrap().unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"outside", "left for the look");
    assert_eq!(look(&store, NOW).unwrap(), 1);
    let ids: Vec<String> = get(&store, "ACME.K2").attachments.iter().map(|a| a.id.clone()).collect();
    assert_eq!(ids, vec![sha256_hex(b"outside")]);
    assert_eq!(lock(&store).file(&sha256_hex(b"server")).unwrap().unwrap().data, b"server", "the one of the server is that of the history");
    // Once taken in, it is written over as before.
    lock(&store).attach("ann", "ACME.K2", "manual.pdf", None, b"again".to_vec()).unwrap().unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"again");
    assert_eq!(look(&store, NOW).unwrap(), 0);
    end(store, &dir);
}

#[test]
fn a_file_replaced_or_added_while_the_server_was_stopped_is_taken_in_at_the_start() {
    let (store, dir) = server();
    let files = dir.join("acme/files/ACME/K1");
    drop(store);
    std::fs::write(files.join("sheet.pdf"), b"%PDF-2 longer").unwrap();
    std::fs::write(files.join("wiring.txt"), b"wire it").unwrap();
    let database = dir.with_extension("sqlite");
    let open = || Store::with_backend(attach(Box::new(SqliteBackend::open(&database).unwrap()), &dir).unwrap(), Vec::new()).unwrap();
    let mut store = open();
    assert_eq!(store.reindex().unwrap(), 1);
    let p = store.get("ACME.K1").unwrap().unwrap();
    assert_eq!(p.attachments.len(), 2);
    assert!(p.attachments.iter().any(|a| a.id == sha256_hex(b"%PDF-2 longer")));
    assert_eq!(store.reindex().unwrap(), 0);
    drop(store);
    assert_eq!(open().reindex().unwrap(), 0);
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}

#[test]
fn a_file_still_being_written_waits() {
    let (store, dir) = server();
    let file = dir.join("acme/parts/ACME/K1.json");
    let text = std::fs::read_to_string(&file).unwrap().replace("Relay ACME.K1", "Contactor");
    // Cut short: no part, so the server keeps the one it knew.
    std::fs::write(&file, &text[..text.len() / 2]).unwrap();
    assert_eq!(look(&store, NOW).unwrap(), 0);
    assert_eq!(changes(&store, "ACME.K1"), vec![ChangeKind::Changed, ChangeKind::Created]);
    std::fs::write(&file, &text).unwrap();
    assert_eq!(look(&store, NOW).unwrap(), 1);
    assert_eq!(get(&store, "ACME.K1").description, "Contactor");
    // Written again after it was found: left for the next look, then one change.
    edit(&file, "Contactor", "Contactor 1");
    let mut groups = lock(&store).outside_groups(&list(&dir).unwrap());
    groups.iter_mut().for_each(|g| g.mark(&dir).unwrap());
    let content = read(&dir, &groups[0]).unwrap();
    edit(&file, "Contactor 1", "Contactor 1 and 2");
    assert_eq!(lock(&store).take_outside(vec![(groups[0].clone(), content)]).unwrap(), 0);
    assert_eq!(look(&store, NOW).unwrap(), 1);
    assert_eq!(get(&store, "ACME.K1").description, "Contactor 1 and 2");
    end(store, &dir);
}

#[test]
fn a_part_saved_on_the_server_meanwhile_is_not_undone() {
    let (store, dir) = server();
    std::fs::write(dir.join("acme/files/ACME/K1/wiring.txt"), b"wire it").unwrap();
    let mut groups = lock(&store).outside_groups(&list(&dir).unwrap());
    groups.iter_mut().for_each(|g| g.mark(&dir).unwrap());
    let content = read(&dir, &groups[0]).unwrap();
    let saved = Part { note: "saved meanwhile".into(), ..get(&store, "ACME.K1") };
    lock(&store).put_parts("ann", vec![saved]).unwrap();
    assert_eq!(lock(&store).take_outside(vec![(groups[0].clone(), content)]).unwrap(), 0);
    assert_eq!(look(&store, NOW).unwrap(), 1);
    let p = get(&store, "ACME.K1");
    assert_eq!((p.note.as_str(), p.attachments.len()), ("saved meanwhile", 2));
    end(store, &dir);
}

#[test]
fn a_part_moved_to_another_folder_or_in_two_is_one_part() {
    let (store, dir) = server();
    let (from, to) = (dir.join("acme/parts/ACME/K2.json"), dir.join("beta/parts/ACME/K2.json"));
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(&from, &to).unwrap();
    assert_eq!(look(&store, NOW).unwrap(), 0, "in two files: the first is served");
    edit(&to, "Relay ACME.K2", "The second");
    assert_eq!(look(&store, NOW).unwrap(), 0);
    assert_eq!(get(&store, "ACME.K2").description, "Relay ACME.K2");
    // The first goes: the other is found at once or by the next look.
    std::fs::remove_file(&from).unwrap();
    look(&store, NOW).unwrap();
    look(&store, NOW).unwrap();
    assert_eq!(get(&store, "ACME.K2").description, "The second");
    // Moved in one go: no change, and served from where it is now.
    let k1 = dir.join("acme/parts/ACME/K1.json");
    for end in ["json", "jpg"] {
        std::fs::rename(k1.with_extension(end), dir.join("beta/parts/ACME").join(format!("K1.{end}"))).unwrap();
    }
    let before = changes(&store, "ACME.K1");
    assert_eq!(look(&store, NOW).unwrap(), 0);
    assert_eq!((get(&store, "ACME.K1").description.as_str(), changes(&store, "ACME.K1")), ("Relay ACME.K1", before));
    end(store, &dir);
}

#[test]
fn a_folder_that_is_not_there_changes_nothing() {
    let (store, dir) = server();
    let away = dir.with_extension("away");
    std::fs::rename(&dir, &away).unwrap();
    assert!(look(&store, NOW).is_err());
    std::fs::create_dir_all(&dir).unwrap();
    assert!(look(&store, NOW).is_err(), "an empty folder without the marker of the server");
    std::fs::remove_dir(&dir).unwrap();
    std::fs::rename(&away, &dir).unwrap();
    assert_eq!(look(&store, NOW).unwrap(), 0);
    assert_eq!(get(&store, "ACME.K1").description, "Relay ACME.K1");
    end(store, &dir);
}

#[test]
fn a_catalog_changed_outside_is_read_again() {
    let (store, dir) = server();
    edit(&dir.join("acme/catalog.json"), "\"name\": \"acme\"", "\"name\": \"Acme relays\"");
    assert_eq!(look(&store, NOW).unwrap(), 0, "no part changed");
    assert_eq!(lock(&store).catalog("acme").unwrap().unwrap().name, "Acme relays");
    end(store, &dir);
}

#[test]
fn a_database_has_no_folders_to_look_at() {
    let store = Mutex::new(Store::in_memory(vec![part("ACME.K1")]));
    assert_eq!(look(&store, NOW).unwrap(), 0);
}

/// Times a look on a folder of `PARTS` parts (20000 when not set): `cargo test --release -p
/// openecraft-parts-server outside_benchmark -- --ignored --nocapture`.
#[test]
#[ignore]
fn outside_benchmark() {
    let n: usize = std::env::var("PARTS").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000);
    let path = temp_file("bench.sqlite");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut db = Store::with_backend(Box::new(SqliteBackend::open(&path).unwrap()), Vec::new()).unwrap();
    for i in (0..n).step_by(5_000) {
        db.put_parts("bench", (i..(i + 5_000).min(n)).map(|i| Part { catalog: String::new(), ..part(&format!("ACME.K{i:06}")) }).collect()).unwrap();
    }
    drop(db);
    let dir = path.with_extension("parts");
    let time = |label: &str, f: &mut dyn FnMut() -> usize| {
        let started = std::time::Instant::now();
        let found = f();
        println!("{label}: {:.1} ms ({found})", started.elapsed().as_secs_f64() * 1000.0);
    };
    let open = || Store::with_backend(attach(Box::new(SqliteBackend::open(&path).unwrap()), &dir).unwrap(), Vec::new()).unwrap();
    drop(open());
    let mut store = open();
    time("start", &mut || store.reindex().unwrap());
    store.warm_up().unwrap();
    let store = Mutex::new(store);
    for _ in 0..5 {
        time("listing, without the store", &mut || list(&dir).unwrap().len());
        let listed = list(&dir).unwrap();
        time("comparing, with the store", &mut || lock(&store).outside_groups(&listed).len());
        time("a look that finds nothing", &mut || look(&store, NOW).unwrap());
    }
    edit(&dir.join("_/parts/ACME/K000001.json"), "Relay", "Contactor");
    time("a look that finds one part", &mut || look(&store, NOW).unwrap());
    for i in 0..200 {
        edit(&dir.join(format!("_/parts/ACME/K{i:06}.json")), "ACME.K", "ACME K");
    }
    time("a look at 200 files", &mut || look(&store, NOW).unwrap());
    time("the look after it", &mut || look(&store, NOW).unwrap());
    let one = vec![Part { note: "x".into(), catalog: String::new(), ..part("ACME.K000002") }];
    time("one part saved on the server", &mut || lock(&store).put_parts("ann", one.clone()).map(|_| 1).unwrap());
    end(store, &dir);
}
