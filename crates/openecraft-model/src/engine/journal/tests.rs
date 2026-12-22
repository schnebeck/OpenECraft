use super::*;
use crate::engine::{ClientId, FieldValue, Patch};
use crate::engine::object::{PropRef, Value};
use crate::model::{Page, Project};

fn line_of(seq: u64, client: u16, session: &str, txn: &Txn) -> Line {
    Line::at(seq, client, session, txn, txn.time_ms)
}

fn read_segment(bytes: &[u8]) -> Result<Vec<Line>, LineError> {
    let read = lines(bytes);
    read.error.map_or(Ok(read.lines), Err)
}

fn txn(ops: Vec<Op>) -> Txn {
    Txn::new(ClientId(1), Origin::Cli, "move_symbol", 1_796_306_709_120, ops)
}

fn device_id() -> Op {
    Op::Typed(TypedOp::DeviceId { tag: "-K1".into(), before: None, after: Some(12 << 40 | 88) })
}

#[test]
fn a_line_round_trips_through_json() {
    let line = line_of(4711, 12, "a1b2", &txn(vec![device_id(), Op::ReplaceProject]));
    let json = line.to_json();
    assert!(json.ends_with('\n') && !json[..json.len() - 1].contains('\n'), "one line: {json}");
    assert!(json.starts_with(r#"{"v":2,"seq":4711,"client":"12","session":"a1b2","time":"2026-12-03T14:05:09.120Z","front_end":"cli","command":"move_symbol","ops":[{"typed":"#), "{json}");
    assert_eq!(read_segment(json.as_bytes()).unwrap(), vec![line.clone()]);
    assert_eq!(line.date(), "2026-12-03");
}

#[test]
fn the_author_is_written_when_named_and_a_line_without_one_reads() {
    let line = line_of(1, 12, "a1b2", &txn(vec![device_id()])).by("Ann");
    let json = line.to_json();
    assert!(json.contains(r#""front_end":"cli","author":"Ann","command""#), "{json}");
    assert_eq!(read_segment(json.as_bytes()).unwrap(), vec![line.clone()]);
    // A line of the version before has no author.
    let before = json.replace(r#""author":"Ann","#, "");
    assert_eq!(read_segment(before.as_bytes()).unwrap()[0].author, "");
    assert_eq!(Line { author: String::new(), ..line }.to_json(), before);
}

#[test]
fn times_are_utc_with_milliseconds() {
    assert_eq!(utc_time(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(utc_time(86_399_999), "1970-01-01T23:59:59.999Z");
}

#[test]
fn whole_objects_are_written_as_their_field_names() {
    let pages = TypedOp::set_field(FieldValue::pages(Vec::new()), FieldValue::pages(vec![Page::default(); 3]));
    assert!(pages.is_whole_objects());
    let setting = TypedOp::set_field(FieldValue::wire_colors(false), FieldValue::wire_colors(true));
    let line = line_of(1, 0, "s", &txn(vec![Op::Typed(pages), Op::Typed(setting.clone())]));
    assert_eq!(line.ops, vec![LineOp::Fields(vec!["pages".into()]), LineOp::Typed(setting)], "a setting keeps its values");
    assert!(line.to_json().contains(r#"{"fields":["pages"]}"#));
}

#[test]
fn a_rebase_is_written_as_its_field_names() {
    let before = Project::default();
    let mut after = before.clone();
    after.pages.push(Page::default());
    after.wire_colors = !after.wire_colors;
    let patch = Patch::between(&before, &after).unwrap();
    let line = line_of(2, 0, "s", &txn(vec![Op::Rebase(Box::new(patch))]));
    assert_eq!(line.ops, vec![LineOp::Fields(vec!["pages".into(), "wire_colors".into()])]);
    assert!(!line.to_json().contains("before"), "no values: {}", line.to_json());
}

#[test]
fn a_torn_last_line_is_ignored() {
    let (a, b) = (line_of(1, 0, "s", &txn(vec![device_id()])), line_of(2, 0, "s", &txn(vec![])));
    let whole = a.to_json() + &b.to_json();
    let torn = &whole[..whole.len() - 5];
    assert_eq!(read_segment(torn.as_bytes()).unwrap(), vec![a.clone()], "cut in the middle");
    let no_newline = &whole[..whole.len() - 1];
    assert_eq!(read_segment(no_newline.as_bytes()).unwrap(), vec![a.clone()], "a line without its newline was not finished");
    let garbage = a.to_json() + "{\"v\":1,\"se\n";
    assert_eq!(read_segment(garbage.as_bytes()).unwrap(), vec![a.clone()], "a last line that does not parse");
    assert_eq!(read_segment(b"").unwrap(), Vec::new());
    assert_eq!(read_segment((whole.clone() + "\n").as_bytes()).unwrap(), vec![a, b], "empty lines are skipped");
}

#[test]
fn a_torn_line_in_the_middle_is_an_error() {
    let (a, b) = (line_of(1, 0, "s", &txn(vec![device_id()])), line_of(2, 0, "s", &txn(vec![])));
    let text = a.to_json() + "{\"v\":1,\"se\n" + &b.to_json();
    let error = read_segment(text.as_bytes()).unwrap_err();
    assert_eq!(error.line, 2);
    let read = lines(text.as_bytes());
    assert_eq!((read.lines, read.error.map(|e| e.line), read.max_seq), (vec![a, b], Some(2), 2), "the lines around it can still be read");
}

#[test]
fn a_line_of_a_newer_format_is_an_error() {
    let mut line = line_of(1, 0, "s", &txn(vec![]));
    line.v = READ_VERSION + 1;
    let text = line.to_json() + &line_of(2, 0, "s", &txn(vec![])).to_json();
    assert!(read_segment(text.as_bytes()).unwrap_err().message.contains("newer"));
}

#[test]
fn a_complete_last_line_of_a_newer_format_is_an_error_not_a_torn_line() {
    let mut line = line_of(7, 0, "s", &txn(vec![]));
    line.v = READ_VERSION + 1;
    let read = lines(line.to_json().as_bytes());
    assert_eq!((read.lines.len(), read.error.map(|e| e.line), read.max_seq), (0, Some(1), 7));
    let trailing = line.to_json() + "\n";
    assert_eq!(lines(trailing.as_bytes()).error.map(|e| e.line), Some(1), "an empty line after it changes nothing");
}

#[test]
fn a_last_line_with_an_unknown_op_is_an_error_and_counts_its_number() {
    let known = line_of(1, 0, "s", &txn(vec![])).to_json();
    let unknown = r#"{"v":1,"seq":9,"client":"0","session":"s","time":"2026-12-03T14:05:09.120Z","front_end":"cli","command":"x","ops":[{"typed":{"weld":{}}}]}"#;
    let read = lines((known + unknown + "\n").as_bytes());
    assert_eq!((read.lines.len(), read.error.map(|e| e.line), read.max_seq), (1, Some(2), 9));
}

#[test]
fn a_complete_last_line_that_is_no_json_is_torn() {
    let a = line_of(3, 0, "s", &txn(vec![]));
    let read = lines((a.to_json() + "{\"v\":1,\"se\n").as_bytes());
    assert_eq!((read.lines, read.error, read.max_seq), (vec![a], None, 3));
}

#[test]
fn the_highest_number_is_read_without_the_ops() {
    let a = line_of(4, 0, "s", &txn(vec![device_id()])).to_json();
    let newer = r#"{"v":2,"seq":9}"#.to_string() + "\n";
    let torn = r#"{"v":1,"seq":99,"#;
    let text = a + &newer + torn;
    assert_eq!(max_seq(text.as_bytes()), 9);
    assert_eq!(lines(text.as_bytes()).max_seq, 9, "both count alike");
}

#[test]
fn a_line_with_a_number_that_is_not_finite_is_refused() {
    let scale = |after| Op::Typed(TypedOp::SetProp { object: 1, page: 1, prop: PropRef::PageScale, before: Value::Num(1.0), after: Value::Num(after) });
    let fine = line_of(1, 0, "s", &txn(vec![scale(0.1)]));
    assert_eq!(read_segment(fine.encode().unwrap().as_bytes()).unwrap(), vec![fine]);
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let line = line_of(2, 0, "s", &txn(vec![scale(x)]));
        assert!(line.encode().is_err(), "{x} would be written as null");
    }
}

/// Line version 2 may name a device by its id where version 1 has its tag (roadmap 2.2b PR 5):
/// both read, the id kept for the replay to name.
#[test]
fn a_line_of_version_2_reads_devices_named_by_id() {
    let ops = vec![device_id(), Op::Typed(TypedOp::Device { tag: "-K1".into(), id: None, before: None, after: Some(Default::default()) })];
    let line = line_of(1, 0, "s", &txn(ops));
    let mut line = line;
    line.v = 1;
    let old = line.to_json();
    let mut v: serde_json::Value = serde_json::from_str(&old).unwrap();
    v["v"] = 2.into();
    v["ops"][1]["typed"]["device"]["tag"] = 77.into();
    let read = read_segment((old.clone() + &v.to_string() + "\n").as_bytes()).unwrap();
    assert_eq!(read[0], line, "a line of version 1 reads as it was");
    let LineOp::Typed(TypedOp::Device { tag, .. }) = &read[1].ops[1] else { panic!("{:?}", read[1].ops) };
    assert_eq!(crate::engine::object::key_id(tag), Some(77));
    assert_eq!(crate::engine::object::key_id("-K1"), None);
}

/// Lines are written in version 2: a device row op carries the id of its device beside the tag
/// (roadmap 2.2b PR 5); a line of version 1 has none and reads as it was.
#[test]
fn a_device_row_op_is_written_with_its_id_and_a_line_of_version_1_reads_without() {
    let op = Op::Typed(TypedOp::Device { tag: "-K1".into(), id: Some(77), before: None, after: Some(Default::default()) });
    let line = line_of(1, 0, "s", &txn(vec![op]));
    let json = line.encode().unwrap();
    assert!(json.starts_with(r#"{"v":2,"#) && json.contains(r#"{"device":{"tag":"-K1","id":77,"#), "{json}");
    let v1 = r#"{"v":1,"seq":2,"client":"0","session":"s","time":"2026-12-03T14:05:09.120Z","front_end":"cli","command":"c","ops":[{"typed":{"device":{"tag":"-K1","before":null,"after":null}}}]}"#;
    let read = read_segment(format!("{json}{v1}\n").as_bytes()).unwrap();
    assert_eq!(read[0], line);
    assert_eq!((read[1].v, &read[1].ops[..]), (1, &[LineOp::Typed(TypedOp::Device { tag: "-K1".into(), id: None, before: None, after: None })][..]));
}
