use super::*;
use crate::model::{wiring::WiringMark, DeviceData, Project};

#[test]
fn a_key_by_id_is_the_mark_and_digits_with_a_pin() {
    assert_eq!(key_id("~17"), Some((17, None)));
    assert_eq!(key_id("~17:A1"), Some((17, Some("A1"))));
    assert_eq!(key_id("~17:A1:2"), Some((17, Some("A1:2"))), "a pin may hold a colon");
    for text in ["-K1", "-K1:1", "~", "~:A1", "~K1", "~17a", "~0", "~-1", "?17", "~99999999999999999999999"] {
        assert_eq!(key_id(text), None, "{text}");
    }
    for (id, pin) in [(17, None), (u64::MAX, Some("A1")), (1, Some(""))] {
        assert_eq!(key_id(&id_key(id, pin)), Some((id, pin)));
    }
}

#[test]
fn a_reference_reads_both_forms_and_writes_the_text() {
    let read = |json: &str| serde_json::from_str::<DeviceText>(json).unwrap();
    let text = read(r#""-K1:3""#);
    assert_eq!((text.as_str(), text.id()), ("-K1:3", None));
    for (json, waiting) in [(r#"{"id": 17, "pin": "A1"}"#, "?17:A1"), (r#"{"id": 17}"#, "?17"), (r#""~17:A1""#, "?17:A1"), (r#""~17""#, "?17")] {
        let by_id = read(json);
        assert_eq!((by_id.as_str(), by_id.id()), (waiting, Some(17)), "{json}");
    }
    assert_eq!(serde_json::to_string(&text).unwrap(), r#""-K1:3""#, "written as text");
    assert!(serde_json::from_str::<DeviceText>(r#"{"pin": "A1"}"#).is_err());
    assert!(serde_json::from_str::<DeviceText>(r#"{"id": 0}"#).is_err());
    let cable: CableText = serde_json::from_str(r#"{"id": 9}"#).unwrap();
    assert_eq!((cable.as_str(), cable.id()), ("?9", Some(9)));
    assert!(serde_json::from_str::<CableText>(r#"{"id": 9, "pin": "1"}"#).is_err(), "a cable has no pins");
}

#[test]
fn a_route_key_reads_its_ends_or_its_cable_by_id() {
    let read = |json: &str| serde_json::from_str::<RouteText>(json).unwrap();
    let both = read(r#""~17:A1|~23:B2""#);
    assert_eq!((both.as_str(), both.reference().ends.map(|e| e.0)), ("?17:A1|?23:B2", [17, 23]));
    let hose = read(r#""hose:-K1:1|~23:B2""#);
    assert_eq!((hose.as_str(), hose.reference().ends.map(|e| e.0)), ("hose:-K1:1|?23:B2", [0, 23]));
    let cable = read(r#""~9""#);
    assert_eq!((cable.as_str(), cable.reference().cable.0), ("?9", 9));
    let text = read(r#""-K1:1|-K2:2""#);
    assert_eq!((text.as_str(), text.id()), ("-K1:1|-K2:2", None));
}

/// A project file that names devices by id (the store form of roadmap 2.2b PR 5) reads as the
/// one that names them by tag: the rows of the device tables, the connection points and route
/// keys, also as map keys. An id the project lacks keeps `?<id>`.
#[test]
fn a_project_read_by_id_names_its_devices_by_tag() {
    let mut prj = Project::default();
    prj.names.insert("-K1".into(), 77);
    prj.devices.insert("-K1".into(), DeviceData { description: "Pump".into(), ..Default::default() });
    prj.wiring_marks = vec![WiringMark { from: "-K1:1".into(), to: "-K1:2".into(), ..Default::default() }; 2];
    let text = prj.to_json();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["devices"] = serde_json::json!({ "~77": v["devices"]["-K1"] });
    v["wiring_marks"][0]["from"] = serde_json::json!({ "id": 77, "pin": "1" });
    v["wiring_marks"][0]["to"] = "~77:2".into();
    v["wiring_marks"][1]["to"] = serde_json::json!({ "id": 99, "pin": "2" });
    let back = Project::read_json(&v.to_string()).unwrap();
    assert_eq!(back.devices.get("-K1").map(|d| d.description.as_str()), Some("Pump"));
    let ends = |m: &WiringMark| [(m.from.to_string(), m.from.id()), (m.to.to_string(), m.to.id())];
    assert_eq!(ends(&back.wiring_marks[0]), [("-K1:1".to_string(), Some(77)), ("-K1:2".to_string(), Some(77))]);
    assert_eq!(back.wiring_marks[1].to.as_str(), "?99:2");
    let plain = Project::read_json(&text).unwrap();
    assert_eq!((plain.devices, plain.wiring_marks[0].clone()), (back.devices, back.wiring_marks[0].clone()));
}
