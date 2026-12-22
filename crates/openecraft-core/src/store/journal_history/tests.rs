use super::*;
use crate::engine::object::{PropRef, Value};
use crate::engine::{ClientId, Op, Origin, TypedOp, PROJECT};
use crate::fsys::MemoryFs;
use std::process::Command;

/// The transaction that renames the page `page` to `name`.
fn txn(name: &str) -> Txn {
    let op = TypedOp::SetProp { object: 7, page: PROJECT, prop: PropRef::PageName, before: Value::Text(String::new()), after: Value::Text(name.into()) };
    Txn::new(ClientId(1), Origin::Editor, "rename_page", 0, vec![Op::Typed(op)])
}

/// Line `seq` of `client` in `session` on 2026-12-03 (`ms` after its midnight).
fn line(seq: u64, client: u16, session: &str, ms: u64) -> Line {
    Line::at(seq, client, session, &txn(&format!("P{seq}")), 1_796_256_000_000 + ms)
}

fn dir() -> &'static Path {
    Path::new("/plant")
}

#[test]
fn folded_lines_go_to_the_segment_of_their_client_session_and_day() {
    let fs = MemoryFs::default();
    let next_day = 86_400_000;
    let lines = [line(1, 12, "a1b2", 0), line(3, 14, "c3d4", 5), line(2, 12, "a1b2", 9), line(4, 12, "a1b2", next_day)];
    assert_eq!(keep(&fs, dir(), &lines).unwrap(), 4);
    let segments = read(&fs, dir());
    let names: Vec<String> = segments.iter().map(Segment::id).collect();
    assert_eq!(names, ["12/2026-12-03-a1b2.jsonl", "12/2026-12-04-a1b2.jsonl", "14/2026-12-03-c3d4.jsonl"]);
    assert_eq!(segments[0].lines.iter().map(|l| l.seq).collect::<Vec<_>>(), [1, 2], "in the order of their numbers");
    // The day after follows the day before; another client starts a chain of its own.
    assert_eq!(segments[1].follows.iter().map(|f| f.segment.as_str()).collect::<Vec<_>>(), ["2026-12-03-a1b2.jsonl"]);
    assert!(segments[0].follows.is_empty() && segments[2].follows.is_empty());
    // A fold repeated after a crash adds nothing twice.
    assert_eq!(keep(&fs, dir(), &lines).unwrap(), 0);
    assert_eq!(keep(&fs, dir(), &[line(5, 12, "a1b2", next_day + 1)]).unwrap(), 1);
    assert_eq!(read(&fs, dir())[1].lines.len(), 2);
    assert!(check(&fs, dir()).is_empty(), "{:?}", check(&fs, dir()));
}

#[test]
fn a_torn_last_line_is_cut_before_the_next_lines() {
    let fs = MemoryFs::default();
    keep(&fs, dir(), &[line(1, 12, "a1b2", 0)]).unwrap();
    let path = dir().join(segment_path("12", "2026-12-03", "a1b2"));
    fs.append(&path, b"{\"v\":1,\"seq\":2,").unwrap();
    assert_eq!(keep(&fs, dir(), &[line(2, 12, "a1b2", 1)]).unwrap(), 1);
    let segment = &read(&fs, dir())[0];
    assert_eq!((segment.lines.len(), &segment.error), (2, &None));
}

#[test]
fn a_changed_or_missing_segment_fails_the_chain() {
    let fs = MemoryFs::default();
    keep(&fs, dir(), &[line(1, 12, "a1b2", 0)]).unwrap();
    keep(&fs, dir(), &[line(2, 12, "e5f6", 1)]).unwrap();
    keep(&fs, dir(), &[line(3, 12, "0a0b", 2)]).unwrap();
    assert!(check(&fs, dir()).is_empty());
    let first = dir().join(segment_path("12", "2026-12-03", "a1b2"));
    let original = fs.read(&first).unwrap();
    // Appending to a followed segment keeps the chain (the follower hashed what it saw) …
    keep(&fs, dir(), &[line(4, 12, "a1b2", 3)]).unwrap();
    assert!(check(&fs, dir()).is_empty());
    // … a changed line does not, nor line ends converted by git.
    let changed = String::from_utf8(original.clone()).unwrap().replace("P1", "P9");
    fs.write(&first, changed.as_bytes()).unwrap();
    let by = "12/2026-12-03-e5f6.jsonl".to_string();
    assert_eq!(check(&fs, dir()), [Broken::Changed { segment: "12/2026-12-03-a1b2.jsonl".into(), by: by.clone() }]);
    let crlf = String::from_utf8(original).unwrap().replace('\n', "\r\n");
    fs.write(&first, crlf.as_bytes()).unwrap();
    assert_eq!(check(&fs, dir()).len(), 1);
    fs.remove_file(&first).unwrap();
    assert_eq!(check(&fs, dir()), [Broken::Missing { segment: "12/2026-12-03-a1b2.jsonl".into(), by }]);
    // A segment without its header, a line that cannot be read.
    let third = dir().join(segment_path("12", "2026-12-03", "0a0b"));
    fs.write(&third, b"{\"v\":1}\n").unwrap();
    assert!(check(&fs, dir()).contains(&Broken::Header { segment: "12/2026-12-03-0a0b.jsonl".into() }));
}

#[test]
fn the_order_of_two_clients_operations_is_rebuilt() {
    let fs = MemoryFs::default();
    // One writer numbers the lines of both clients of a shared session, folded in two parts.
    keep(&fs, dir(), &[line(1, 12, "a1b2", 0), line(2, 14, "a1b2", 1), line(4, 12, "a1b2", 3)]).unwrap();
    keep(&fs, dir(), &[line(3, 14, "a1b2", 2), line(5, 14, "a1b2", 4)]).unwrap();
    // A later session of client 14 on another computer counts from 1 again: after what it follows.
    keep(&fs, dir(), &[line(1, 14, "c3d4", 10), line(2, 14, "c3d4", 11)]).unwrap();
    let segments = read(&fs, dir());
    let order: Vec<(u16, u64)> = ordered(&segments).iter().map(|l| (l.client.parse().unwrap(), l.seq)).collect();
    assert_eq!(order, [(12, 1), (14, 2), (14, 3), (12, 4), (14, 5), (14, 1), (14, 2)]);
}

#[test]
fn runs_of_the_command_line_share_one_segment_per_day_and_branch() {
    let fs = MemoryFs::default();
    let now = 1_796_256_000_000;
    assert_eq!(run_session(None), "cli");
    assert_eq!(run_session(Some("main")), "cli-main");
    let (a, b) = (run_session(Some("feat/x")), run_session(Some("feat_x")));
    assert!(a.starts_with("cli-feat_x-") && a != b, "{a} {b}");
    assert_eq!(record_run(&fs, dir(), 12, "cli-main", "Ann", &[txn("A"), txn("B")], now).unwrap(), 2);
    assert_eq!(record_run(&fs, dir(), 12, "cli-main", "", &[txn("C")], now + 60_000).unwrap(), 1);
    record_run(&fs, dir(), 12, "cli-other", "", &[txn("D")], now).unwrap();
    let segments = read(&fs, dir());
    assert_eq!(segments.iter().map(Segment::id).collect::<Vec<_>>(), ["12/2026-12-03-cli-main.jsonl", "12/2026-12-03-cli-other.jsonl"]);
    assert_eq!(segments[0].lines.iter().map(|l| l.seq).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(segments[0].lines.iter().map(|l| l.author.as_str()).collect::<Vec<_>>(), ["Ann", "Ann", ""]);
    // Recorded as folded: a writer of the journal goes on after them.
    assert_eq!(journal::last_seq(&fs, dir()).unwrap(), 4);
    assert_eq!(segments[1].lines[0].seq, 4);
}

#[test]
fn the_branch_is_read_from_the_head_of_git() {
    let fs = MemoryFs::default();
    assert_eq!(git_branch(&fs, Path::new("/repo/plant")), None);
    fs.create_dir_all(Path::new("/repo/.git")).unwrap();
    fs.write(Path::new("/repo/.git/HEAD"), b"ref: refs/heads/feat/x\n").unwrap();
    fs.create_dir_all(Path::new("/repo/plant")).unwrap();
    assert_eq!(git_branch(&fs, Path::new("/repo/plant")).as_deref(), Some("feat/x"));
    // A worktree: `.git` is a file naming the folder; a detached HEAD has no branch.
    fs.create_dir_all(Path::new("/wt/plant")).unwrap();
    fs.write(Path::new("/wt/.git"), b"gitdir: /repo/.git/worktrees/wt\n").unwrap();
    fs.create_dir_all(Path::new("/repo/.git/worktrees/wt")).unwrap();
    fs.write(Path::new("/repo/.git/worktrees/wt/HEAD"), b"0123456789abcdef0123456789abcdef01234567\n").unwrap();
    assert_eq!(git_branch(&fs, Path::new("/wt/plant")), None);
}

/// Runs git in `dir`; none when there is no git (outside CI).
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output();
    match out {
        Ok(out) if out.status.success() => Some(String::from_utf8_lossy(&out.stdout).trim().to_string()),
        Ok(out) => panic!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr)),
        Err(e) => {
            // CI always has git: there the test must run.
            assert!(std::env::var_os("CI").is_none(), "git is needed: {e}");
            None
        }
    }
}

fn repo(name: &str) -> Option<PathBuf> {
    let root = std::env::temp_dir().join(format!("openecraft-history-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q"])?;
    for (key, value) in [("user.name", "test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] {
        git(&root, &["config", key, value]).unwrap();
    }
    // A project folder: its `.gitattributes` keeps the line ends of the history.
    crate::store::ProjectFolderStore::create(&root.join("P").join("P.oecproj"), &crate::model::Project::default()).unwrap();
    Some(root)
}

fn commit(root: &Path, message: &str) {
    git(root, &["add", "-A"]).unwrap();
    git(root, &["commit", "-q", "-m", message]).unwrap();
}

#[test]
fn two_branches_merge_their_history_without_a_conflict() {
    let Some(root) = repo("merge") else { return };
    let (fs, dir) = (crate::fsys::Native, root.join("P"));
    keep(&fs, &dir, &[line(1, 12, "base", 0)]).unwrap();
    commit(&root, "base");
    let main = git(&root, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap();
    git(&root, &["checkout", "-q", "-b", "other"]).unwrap();
    keep(&fs, &dir, &[line(2, 12, "one", 1)]).unwrap();
    record_run(&fs, &dir, 12, &run_session(git_branch(&fs, &dir).as_deref()), "", &[txn("X")], 1_796_256_000_100).unwrap();
    commit(&root, "other");
    git(&root, &["checkout", "-q", &main]).unwrap();
    keep(&fs, &dir, &[line(2, 12, "two", 2)]).unwrap();
    record_run(&fs, &dir, 12, &run_session(git_branch(&fs, &dir).as_deref()), "", &[txn("Y")], 1_796_256_000_200).unwrap();
    commit(&root, "main");
    git(&root, &["merge", "-q", "--no-edit", "other"]).unwrap();
    assert!(git(&root, &["status", "--porcelain"]).unwrap().is_empty(), "merged without a conflict");
    assert!(check(&fs, &dir).is_empty(), "{:?}", check(&fs, &dir));
    // The next segment follows the heads of both branches.
    keep(&fs, &dir, &[line(9, 12, "next", 9)]).unwrap();
    let segments = read(&fs, &dir);
    let next = segments.iter().find(|s| s.name.contains("next")).unwrap();
    let mut follows: Vec<&str> = next.follows.iter().map(|f| f.segment.as_str()).collect();
    follows.sort_unstable();
    let mut heads = [format!("2026-12-03-{}.jsonl", run_session(Some(&main))), "2026-12-03-cli-other.jsonl".to_string()];
    heads.sort_unstable();
    assert_eq!(follows, heads);
    assert!(check(&fs, &dir).is_empty());
    assert_eq!(ordered(&segments).last().map(|l| l.seq), Some(9));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_checkout_with_autocrlf_keeps_the_chain() {
    let Some(root) = repo("crlf") else { return };
    let (fs, dir) = (crate::fsys::Native, root.join("P"));
    keep(&fs, &dir, &[line(1, 12, "a1b2", 0), line(2, 12, "a1b2", 1)]).unwrap();
    keep(&fs, &dir, &[line(3, 12, "c3d4", 2)]).unwrap();
    commit(&root, "history");
    let clone = root.with_extension("clone");
    let _ = std::fs::remove_dir_all(&clone);
    let out = Command::new("git").args(["-c", "core.autocrlf=true", "clone", "-q", "-c", "core.autocrlf=true"]).arg(&root).arg(&clone).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let cloned = clone.join("P");
    assert!(!fs.read(&cloned.join(segment_path("12", "2026-12-03", "a1b2"))).unwrap().contains(&b'\r'));
    assert!(check(&fs, &cloned).is_empty(), "{:?}", check(&fs, &cloned));
    assert_eq!(read(&fs, &cloned).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&clone);
}

#[test]
fn the_revision_lines_of_the_library_items_share_the_folder_and_are_no_error_of_either() {
    let fs = MemoryFs::default();
    keep(&fs, dir(), &[line(1, 12, "a1b2", 0)]).unwrap();
    // A segment of the library items' writer (plan 3.13): no header, lines of its own form.
    let library = r#"{"v":1,"copy":"0a0b0c0d","seq":1,"client":"12","session":"0a0b0c0d-s1","time":"2026-12-03T00:00:00.000Z","front_end":"editor","author":"x","command":"save","library":[{"kind":"symbol","id":"s1","key":"user:x","hash":"h1","prev":[]}]}"#;
    fs.write(&dir().join("history/12/2026-12-03-0a0b0c0d-s1.jsonl"), format!("{library}\n").as_bytes()).unwrap();
    // A sync as the first save of a session: the copied line comes first.
    let copied = format!(r#"{{"v":1,"copy":"0a0b0c0d","seq":2,"copied":{}}}"#, library.replace("0a0b0c0d", "bbbb0000").replace("h1", "h0"));
    fs.write(&dir().join("history/12/2026-12-03-0a0b0c0d-s2.jsonl"), format!("{copied}\n").as_bytes()).unwrap();
    assert!(check(&fs, dir()).is_empty());
    assert_eq!(ordered(&read(&fs, dir())).len(), 1);
    let items = super::super::history::library(&fs, dir());
    assert_eq!((items.damaged, items.items.len()), (0, 1));
}

#[test]
fn a_query_filters_the_ordered_lines_and_names_a_broken_chain() {
    let fs = MemoryFs::default();
    let next_day = 86_400_000;
    let device = TypedOp::RenameDevice { id: 42, before: "-K1".into(), after: "-K2".into() };
    let rename = Line::at(3, 14, "c3d4", &Txn::new(ClientId(14), Origin::Cli, "rename_device", 0, vec![Op::Typed(device)]), 1_796_256_000_000 + next_day).by("Ann");
    keep(&fs, dir(), &[line(1, 12, "a1b2", 0), line(2, 12, "a1b2", 1), rename]).unwrap();
    let all = query(&fs, dir(), &Query::default());
    assert_eq!(all["matched"], 3);
    assert_eq!(all["lines"].as_array().unwrap().iter().map(|l| l["seq"].as_u64().unwrap()).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(all["lines"][0]["ops"][0]["set_prop"]["after"], serde_json::json!({ "text": "P1" }), "{}", all["lines"][0]);
    assert_eq!(all["broken"], serde_json::json!([]));
    // By object (a page of the property, a device by its ID), client, author, front end, command and time.
    let ask = |q: Query| query(&fs, dir(), &q)["lines"].as_array().unwrap().iter().map(|l| l["seq"].as_u64().unwrap()).collect::<Vec<_>>();
    assert_eq!(ask(Query { object: Some(7), ..Query::default() }), [1, 2]);
    assert_eq!(ask(Query { object: Some(42), ..Query::default() }), [3]);
    assert_eq!(ask(Query { client: Some("12".into()), ..Query::default() }), [1, 2]);
    assert_eq!(ask(Query { author: Some("Ann".into()), ..Query::default() }), [3]);
    assert_eq!(all["lines"][2]["author"], "Ann");
    assert_eq!(ask(Query { front_end: Some(Origin::Cli), ..Query::default() }), [3]);
    assert_eq!(ask(Query { command: Some("rename_page".into()), ..Query::default() }), [1, 2]);
    assert_eq!(ask(Query { since: Some("2026-12-04".into()), ..Query::default() }), [3]);
    assert_eq!(ask(Query { until: Some("2026-12-03".into()), ..Query::default() }), [1, 2], "the whole day");
    assert_eq!(ask(Query { limit: 2, ..Query::default() }), [2, 3], "the latest");
    // A changed segment is named.
    let first = dir().join(segment_path("12", "2026-12-03", "a1b2"));
    keep(&fs, dir(), &[line(4, 12, "e5f6", 2)]).unwrap();
    let changed = String::from_utf8(fs.read(&first).unwrap()).unwrap().replace("P1", "P9");
    fs.write(&first, changed.as_bytes()).unwrap();
    assert_eq!(query(&fs, dir(), &Query::default())["broken"], serde_json::json!([{ "kind": "changed", "segment": "12/2026-12-03-a1b2.jsonl", "by": "12/2026-12-03-e5f6.jsonl" }]));
}

/// A query by the id of a device answers the same for lines of version 1, whose row ops name the
/// device by its tag only, as for lines of version 2, which carry its id: across a rename too, and
/// never with the row of another device (roadmap 2.2b PR 5).
#[test]
fn a_query_by_device_answers_the_same_for_lines_of_both_versions() {
    let row = |tag: &str, id: Option<u64>, before: Option<&str>, after: Option<&str>| {
        let data = |d: Option<&str>| d.map(|d| Box::new(crate::model::DeviceData { description: d.into(), ..Default::default() }));
        TypedOp::Device { tag: tag.into(), id, before: data(before), after: data(after) }
    };
    let txns = |v2: bool| {
        let id = |id: u64| v2.then_some(id);
        [
            vec![row("-K1", None, None, Some("Pump")), TypedOp::DeviceId { tag: "-K1".into(), before: None, after: Some(77) }],
            vec![row("-K1", id(77), Some("Pump"), Some("Fan"))],
            vec![TypedOp::RenameDevice { id: 77, before: "-K1".into(), after: "-K2".into() }],
            vec![row("-K5", id(99), Some("Valve"), Some("Gate"))],
            vec![row("-K2", id(77), Some("Fan"), Some("Fan 2"))],
            vec![row("-K2", id(77), Some("Fan 2"), None), TypedOp::DeviceId { tag: "-K2".into(), before: Some(77), after: None }],
        ]
    };
    let answer = |v2: bool| {
        let fs = MemoryFs::default();
        let lines: Vec<Line> = txns(v2)
            .into_iter()
            .enumerate()
            .map(|(i, ops)| {
                let mut line = Line::at(i as u64 + 1, 12, "a1b2", &Txn::new(ClientId(12), Origin::Editor, "edit", 0, ops.into_iter().map(Op::Typed).collect()), 1_796_256_000_000);
                line.v = if v2 { 2 } else { 1 };
                line
            })
            .collect();
        keep(&fs, dir(), &lines).unwrap();
        query(&fs, dir(), &Query { object: Some(77), ..Query::default() })
    };
    let (v1, v2) = (answer(false), answer(true));
    assert_eq!(v1["lines"].as_array().unwrap().iter().map(|l| l["seq"].as_u64().unwrap()).collect::<Vec<_>>(), [1, 2, 3, 5, 6]);
    assert_eq!(v1["lines"][3]["ops"][0], serde_json::json!({ "device": { "objects": [77], "of": "-K2" } }));
    assert_eq!(v1, v2);
}

#[test]
fn the_past_of_undo_is_the_history_then_the_journal_it_lacks() {
    let fs = MemoryFs::default();
    let undo = Line { command: "undo".into(), ..line(4, 12, "e5f6", 3) };
    keep(&fs, dir(), &[line(1, 12, "a1b2", 0), line(2, 14, "c3d4", 1).by("Bob"), line(3, 12, "e5f6", 2)]).unwrap();
    // The journal still holds the last two lines of the session; the history has the first of them.
    let journal = dir().join(journal::DIR);
    fs.create_dir_all(&journal).unwrap();
    let text = line(3, 12, "e5f6", 2).to_json() + &undo.to_json();
    fs.write_atomic(&journal.join(journal::segment_name(12, "2026-12-03", "e5f6", 0)), text.as_bytes()).unwrap();
    let me = ClientId(0);
    let past = past(&fs, dir(), 12, me);
    let who = |author: &str, ms: u64| Who { author: author.into(), time: crate::engine::journal::utc_time(1_796_256_000_000 + ms) };
    let step = |client, name: &str| Txn { client, ..txn(name) };
    assert_eq!(past, [Past::Do(step(me, "P1"), who("", 0)), Past::Do(step(ClientId(14), "P2"), who("Bob", 1)), Past::Do(step(me, "P3"), who("", 2)), Past::Undo(me, 1)]);
}

/// A step of a line of a newer format (devices named by id) is not put on the undo stack as it
/// was read: no undo crosses it.
#[test]
fn a_step_of_a_newer_line_format_is_a_barrier() {
    let fs = MemoryFs::default();
    let newer = Line { v: crate::engine::journal::VERSION + 1, ..line(2, 12, "a1b2", 1) };
    keep(&fs, dir(), &[line(1, 12, "a1b2", 0), newer]).unwrap();
    let past = past(&fs, dir(), 12, ClientId(0));
    assert!(matches!(past.as_slice(), [Past::Do(..), Past::Barrier]), "{past:?}");
}

/// A line of the version this build writes carries the id of a device row beside its tag: undone
/// after a reopen, it takes the row back by its tag. A line that names the device by its id alone
/// is a barrier, so that no undo writes the id key into the project (roadmap 2.2b PR 5).
#[test]
fn a_device_row_of_the_written_version_is_undone_after_a_reopen_and_one_named_by_id_is_a_barrier() {
    use crate::engine::Engine;
    let data = |d: &str| Some(Box::new(crate::model::DeviceData { description: d.into(), ..Default::default() }));
    let mut prj = crate::model::Project::default();
    prj.names.insert("-K1".into(), 77);
    prj.devices.insert("-K1".into(), crate::model::DeviceData { description: "Fan".into(), ..Default::default() });
    prj.adopt_device_ids();
    let edit = |tag: &str| Txn::new(ClientId(1), Origin::Editor, "edit", 0, vec![Op::Typed(TypedOp::Device { tag: tag.into(), id: Some(77), before: data("Pump"), after: data("Fan") })]);
    let fs = MemoryFs::default();
    let written = Line::at(1, 12, "a1b2", &edit("-K1"), 1_796_256_000_000);
    assert_eq!(written.v, crate::engine::journal::VERSION);
    keep(&fs, dir(), &[written]).unwrap();
    let mut e = Engine::new(prj);
    e.resume(ClientId(0), past(&fs, dir(), 12, ClientId(0)));
    assert_eq!(e.undo_steps(ClientId(0)), 1);
    e.undo(ClientId(0), 0).unwrap();
    assert_eq!(e.project().devices.get("-K1").map(|d| d.description.as_str()), Some("Pump"));

    let fs = MemoryFs::default();
    let by_id = format!("{}77", crate::model::structure_refs::PENDING_MARK);
    keep(&fs, dir(), &[Line::at(1, 12, "a1b2", &edit(&by_id), 1_796_256_000_000)]).unwrap();
    let past = past(&fs, dir(), 12, ClientId(0));
    assert!(matches!(past.as_slice(), [Past::Barrier]), "{past:?}");
}

#[test]
fn another_client_with_the_number_of_the_own_id_stays_another() {
    let fs = MemoryFs::default();
    keep(&fs, dir(), &[line(1, 0, "a1b2", 0)]).unwrap();
    let Some(Past::Do(txn, _)) = past(&fs, dir(), 12, ClientId(0)).pop() else { panic!("a step") };
    assert_eq!(txn.client, ClientId(ELSEWHERE));
}

#[test]
fn an_undo_after_reopening_is_refused_over_a_later_write_of_another_client() {
    use crate::engine::Engine;
    let fs = MemoryFs::default();
    let rename = |name: &str, before: &str| Txn::new(ClientId(1), Origin::Editor, "rename_page", 0, vec![Op::Typed(TypedOp::SetProp { object: 7, page: PROJECT, prop: PropRef::PageName, before: Value::Text(before.into()), after: Value::Text(name.into()) })]);
    let lines = [Line::at(1, 12, "a1b2", &rename("Mine", ""), 1_796_256_000_000), Line::at(2, 14, "c3d4", &rename("Theirs", "Mine"), 1_796_256_300_000).by("Bob")];
    keep(&fs, dir(), &lines).unwrap();
    let mut e = Engine::new(crate::model::Project::default());
    e.resume(ClientId(0), past(&fs, dir(), 12, ClientId(0)));
    assert_eq!(e.undo_steps(ClientId(0)), 1);
    let conflicts = e.undo_conflicts(ClientId(0));
    let notice = crate::engine::writes::notice(&conflicts, e.project());
    assert!(notice.contains("Bob (2026-12-03 00:05 UTC)"), "{notice}");
}

#[test]
fn undo_after_a_reopen_reads_the_history_back_to_the_day_with_enough_own_lines() {
    let fs = MemoryFs::default();
    let day = 86_400_000;
    keep(&fs, dir(), &[line(1, 12, "a1b2", 0), line(2, 14, "c3d4", 1), line(3, 12, "a1b2", day), line(4, 12, "a1b2", 2 * day), line(5, 14, "c3d4", 2 * day + 1)]).unwrap();
    let days = |want| {
        let (segments, cut) = recent(&fs, dir(), "12", want);
        (segments.iter().map(Segment::id).collect::<Vec<_>>(), cut)
    };
    // A day is read whole: the other client's lines of the newest day too.
    assert_eq!(days(1), (vec!["12/2026-12-05-a1b2.jsonl".to_string(), "14/2026-12-05-c3d4.jsonl".to_string()], true));
    assert_eq!(days(2).0.len(), 3);
    let (mut all, cut) = days(9);
    all.sort();
    assert!(!cut);
    assert_eq!(all, read(&fs, dir()).iter().map(Segment::id).collect::<Vec<_>>());
}

#[test]
fn the_steps_of_a_session_that_runs_now_are_not_undone_by_another() {
    let fs = crate::fsys::Native;
    let dir = std::env::temp_dir().join(format!("openecraft-past-{}-live", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    // Two windows of this computer: one runs on, the other ended.
    keep(&fs, &dir, &[line(1, 12, "a1b2", 0), line(2, 12, "e5f6", 1)]).unwrap();
    std::fs::create_dir_all(dir.join(journal::DIR)).unwrap();
    let held = fs.hold(&dir.join(journal::DIR).join(journal::live_name(12, "a1b2"))).unwrap();
    let clients = |steps: Vec<Past>| steps.into_iter().filter_map(|p| if let Past::Do(t, _) = p { Some(t.client) } else { None }).collect::<Vec<_>>();
    assert_eq!(clients(past(&fs, &dir, 12, ClientId(0))), [ClientId(12 + ELSEWHERE), ClientId(0)]);
    drop(held);
    assert_eq!(clients(past(&fs, &dir, 12, ClientId(0))), [ClientId(0), ClientId(0)], "it ended");
    _ = std::fs::remove_dir_all(&dir);
}
