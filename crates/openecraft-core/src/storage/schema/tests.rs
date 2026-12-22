use super::*;

fn learnt(files: &[(&str, &str)]) -> BTreeMap<String, Value> {
    let texts = schemas(files.iter().map(|(name, content)| (*name, content.as_bytes())), &Project::default()).unwrap();
    texts.into_iter().map(|(kind, text)| (kind, serde_json::from_str(&text).unwrap())).collect()
}

#[test]
fn every_file_has_its_kind() {
    for (name, kind) in [
        ("project.oecp", Some("index")),
        ("project.json", Some("index")),
        ("Plant.oecproj", Some("manifest")),
        ("pages/12.json", Some("page")),
        ("pages/12.graphics.json", Some("graphics")),
        ("data/devices/a/-K1~1234.json", Some("data.devices")),
        ("data/cables/0.16-31.json", Some("data.cables")),
        ("data/cables/order.json", Some("order")),
        ("data/forms.json", Some("data.forms")),
        ("data/plc.json", Some("data.plc")),
        ("data/plc_cards/b/x.json", Some("data.plc_cards")),
        ("data/clients/1.json", Some("data.clients")),
        ("data/parts/SIE/3RT2015-1BB41.json", Some("data.parts")),
        ("library/general/part/SIE/3RT2015-1BB41.json", Some("library.part")),
        ("library/general/title_block/A3.json", Some("library.title_block")),
        ("library/general/part.order.json", Some("order")),
        ("files/abc.png", None),
        ("data/unknown.json", None),
        ("pages/a/b/c.json", None),
    ] {
        assert_eq!(kind_of(name).as_deref(), kind, "{name}");
    }
    let kinds = kinds();
    assert!(kinds.contains(&"data.property_rows".to_string()) && kinds.contains(&"library.symbol".to_string()));
}

#[test]
fn every_kind_has_a_schema_also_without_samples() {
    let schemas = learnt(&[]);
    assert_eq!(schemas.keys().cloned().collect::<Vec<_>>(), { let mut k = kinds(); k.sort(); k });
    assert_eq!(schemas["page"], json!({ "$schema": DIALECT, "title": "page" }));
    assert_eq!(schemas["order"]["items"], json!({ "type": "string" }));
}

#[test]
fn records_are_learnt_inside_the_frame_of_their_file() {
    let schemas = learnt(&[
        ("data/devices/a/-K1~1.json", r#"{"-K1": {"tag": "-K1", "pins": [1, 2.5], "props": {"-X1": "a", "0.12": null}}}"#),
        ("data/devices/b/-K2~2.json", r#"{"-K2": {"tag": "-K2", "kind": {"Motor": {"kw": 3}}, "props": {"a b": 1}}}"#),
        ("data/cables/0.0-15.json", r#"{"0.3": {"id": 3}, "0.4": {"id": 4, "name": "W1"}}"#),
        ("library/general/title_block/A3.json", r#"{"format": 1, "id": "u", "kind": "title_block", "standard": "general", "key": "A3", "name": "A3", "item": {"name": "A3", "width": 420}}"#),
    ]);
    let devices = &schemas["data.devices"];
    assert_eq!(devices["minProperties"], 1);
    assert!(devices.get("maxProperties").is_none(), "a map kept whole holds every key");
    let device = &devices["additionalProperties"];
    assert_eq!(device["type"], "object");
    assert_eq!(device["properties"]["tag"], json!({ "type": "string" }));
    // An integer and a float are both numbers: the files write a whole float as an integer.
    assert_eq!(device["properties"]["pins"], json!({ "type": "array", "items": { "type": "number" } }));
    // Field names and variants of an enum are properties ...
    assert_eq!(device["properties"]["kind"]["properties"]["Motor"]["properties"]["kw"], json!({ "type": "number" }));
    // ... the values of an object keyed by tags, IDs or texts one schema.
    assert_eq!(device["properties"]["props"], json!({ "type": "object", "additionalProperties": { "type": ["null", "number", "string"] } }));
    let cables = &schemas["data.cables"];
    assert_eq!(cables["anyOf"][0]["propertyNames"]["pattern"], "^[0-9]+\\.[0-9]+$");
    assert_eq!(cables["anyOf"][0]["additionalProperties"]["properties"]["name"], json!({ "type": "string" }));
    let block = &schemas["library.title_block"];
    assert_eq!(block["properties"]["kind"], json!({ "const": "title_block" }));
    assert_eq!(block["properties"]["item"]["properties"]["width"], json!({ "type": "number" }));
    assert_eq!(block["$schema"], DIALECT);
}

#[test]
fn a_project_gives_the_files_of_both_forms() {
    let files = files_of(&Project::default()).unwrap();
    assert!(files.iter().any(|(name, _)| name == INDEX));
    assert!(files.iter().all(|(name, content)| kind_of(name).is_none() || serde_json::from_slice::<Value>(content).is_ok()), "every file with a kind is JSON");
    schemas(files.iter().map(|(name, content)| (name.as_str(), content.as_slice())), &Project::default()).unwrap();
}

#[test]
fn a_file_that_is_no_json_is_named() {
    let e = schemas([("pages/1.json", b"{".as_slice())], &Project::default()).unwrap_err();
    assert!(e.starts_with("pages/1.json: "), "{e}");
}

#[test]
fn the_other_files_the_reader_takes_fit_their_schema() {
    let schemas = learnt(&[
        ("data/cables/0.0-15.json", r#"{"0.3": {"id": 3, "name": "W1"}}"#),
        ("data/symbols.json", r#"[{"key": "a", "width": 2}]"#),
    ]);
    // A group kind: the group file, the record file of layout 4 and before, the whole list.
    let cables = &schemas["data.cables"]["anyOf"];
    assert_eq!(cables[0]["type"], "object");
    assert_eq!(cables[1]["required"], json!(["id"]));
    assert_eq!(cables[1]["properties"]["name"], json!({ "type": "string" }));
    assert_eq!(cables[2]["items"]["properties"]["id"], json!({ "type": "number" }));
    // A list kind: the file of a record, or the whole list whose records are learnt.
    let symbols = &schemas["data.symbols"]["anyOf"];
    assert_eq!(symbols[0]["properties"]["width"], json!({ "type": "number" }));
    assert_eq!(symbols[1]["type"], "array");
    assert_eq!(symbols[1]["items"], symbols[0]);
}

#[test]
fn an_enum_seen_with_data_also_is_a_string() {
    let schemas = learnt(&[("data/layout.json", r#"{"paths": [{"face": {"Wall": 2}, "at": {"x": 1}}]}"#)]);
    let path = &schemas["data.layout"]["properties"]["paths"]["items"]["properties"];
    // `Face::Wall(2)` was there, `"Roof"` may be.
    assert_eq!(path["face"]["type"], json!(["object", "string"]));
    assert_eq!(path["at"]["type"], "object");
}

#[test]
fn a_property_of_the_project_is_in_the_schema_of_its_values() {
    use crate::model::properties::{DataType, ObjectClass, PropDef};
    let mut prj = Project::default();
    let def = |key: &str, ty: DataType| PropDef { key: key.into(), name: key.into(), class: ObjectClass::Device, ty, ..Default::default() };
    crate::properties::define(&mut prj, PropDef { unit_group: "power".into(), unit: "kW".into(), ..def("user.max_load", DataType::Quantity) }).unwrap();
    crate::properties::define(&mut prj, PropDef { choices: vec!["IP54".into(), "IP65".into()], ..def("user.rating", DataType::Choice) }).unwrap();
    crate::properties::define(&mut prj, PropDef { indices: 3, ..def("user.slot", DataType::Integer) }).unwrap();
    let id = |key: &str| crate::schema::Schema::of(&prj).by_name(key).unwrap().id.to_string();
    let texts = schemas([], &prj).unwrap();
    let rows: Value = serde_json::from_str(&texts["data.property_rows"]).unwrap();
    let values = &rows["$defs"]["values"];
    // Every form of the group file takes them.
    assert_eq!(rows["anyOf"][0]["additionalProperties"]["properties"]["values"], json!({ "$ref": "#/$defs/values" }));
    assert_eq!(rows["anyOf"][2]["items"]["properties"]["values"], json!({ "$ref": "#/$defs/values" }));
    let load = &values["properties"][id("user.max_load")];
    assert_eq!(load["title"], "user.max_load");
    assert_eq!(load["anyOf"][0]["properties"]["group"], json!({ "const": "power" }));
    assert_eq!(load["anyOf"][1], json!({ "$ref": "#/$defs/value" }), "a text that did not fit the type stays allowed");
    assert!(load["description"].as_str().unwrap().contains("in W, shown in kW"), "{load}");
    assert_eq!(values["properties"][id("user.rating")]["anyOf"][0]["properties"]["text"], json!({ "enum": ["IP54", "IP65"] }));
    let slot = format!("^{}\\[[0-9]+\\]$", id("user.slot").replace('.', "\\."));
    assert_eq!(values["patternProperties"][&slot]["anyOf"][0]["properties"]["int"], json!({ "type": "integer" }));
    assert!(values["properties"].get(id("user.slot")).is_none(), "a property with indices has a value per index");
    // A built-in property kept in rows is there too, one kept elsewhere (a field of the model) is not.
    let builtin = crate::schema::Schema::of(&prj).iter().find(|d| d.builtin && crate::properties::rows_backed(d)).unwrap();
    assert_eq!(values["properties"][builtin.id.to_string()]["title"], builtin.key.as_str());
    let field = crate::schema::Schema::of(&prj).iter().find(|d| d.field).unwrap();
    assert!(values["properties"].get(field.id.to_string()).is_none());
    // Without the definitions only the built-in ones.
    let plain: Value = serde_json::from_str(&schemas([], &Project::default()).unwrap()["data.property_rows"]).unwrap();
    assert!(plain["$defs"]["values"]["properties"].get(id("user.max_load")).is_none());
}

#[test]
fn the_editor_settings_give_every_kind_its_files() {
    let settings = editor_settings(".cache/schemas");
    let all = settings["json.schemas"].as_array().unwrap();
    assert_eq!(all.len(), kinds().len());
    let of = |kind: &str| all.iter().find(|s| s["url"] == format!("./.cache/schemas/{kind}.schema.json")).unwrap()["fileMatch"].clone();
    assert_eq!(of("index"), json!(["/project.json", "/project.oecp"]));
    assert_eq!(of("page"), json!(["/pages/*.json", "/pages/*/*.json", "!/pages/**/*.graphics.json"]));
    assert_eq!(of("data.devices"), json!(["/data/devices.json", "/data/devices/**/*.json", "!/data/devices/order.json"]));
    assert_eq!(of("library.part"), json!(["/library/general/part/*.json", "/library/general/part/*/*.json"]));
}

#[test]
fn every_value_takes_any_form_a_row_holds() {
    use crate::model::prop_rows::encode;
    use crate::model::prop_value::PropValue;
    // A row keeps the form it was written in: a property made a choice or a number after it had
    // values still has them as they were, so the schema of each property allows every form.
    let prj = Project::default();
    let rows: Value = serde_json::from_str(&schemas([], &prj).unwrap()["data.property_rows"]).unwrap();
    let any = json!({ "$ref": "#/$defs/value" });
    let values = &rows["$defs"]["values"];
    let all: Vec<&Value> = values["properties"].as_object().unwrap().values().chain(values["patternProperties"].as_object().unwrap().values()).collect();
    assert!(all.iter().any(|d| d["anyOf"][0]["properties"]["text"].get("enum").is_some()), "a built-in choice");
    for d in all {
        assert_eq!(d["anyOf"].as_array().unwrap().last(), Some(&any), "{d}");
    }
    let forms = rows["$defs"]["value"]["anyOf"].as_array().unwrap();
    let kind = |v: &Value| match v {
        Value::String(_) => "string",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        _ => "other",
    };
    let takes = |form: &Value, key: &str, v: &Value| {
        let types: Vec<&str> = match &form["properties"][key]["type"] {
            Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
            one => one.as_str().into_iter().collect(),
        };
        types.contains(&kind(v)) || (kind(v) == "integer" && types.contains(&"number"))
    };
    let group = crate::schema::Schema::of(&prj).iter().find_map(|d| d.unit_group()).unwrap();
    let all_forms = [
        PropValue::Text("x".into()),
        PropValue::Int(5),
        PropValue::Real(2.5),
        PropValue::Real(f64::INFINITY),
        PropValue::Bool(true),
        PropValue::Date("2026-12-22".into()),
        PropValue::DateTime("2026-12-22T10:00".into()),
        PropValue::Quantity { si: 1.0, group },
        PropValue::Quantity { si: f64::NAN, group },
    ];
    for v in all_forms {
        let encoded = encode(&v);
        let fields = encoded.as_object().unwrap();
        let keys: BTreeSet<&str> = fields.keys().map(String::as_str).collect();
        let fits = |form: &&Value| {
            let required: BTreeSet<&str> = form["required"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
            required == keys && fields.iter().all(|(k, v)| takes(form, k, v))
        };
        assert!(forms.iter().any(|form| fits(&form)), "{encoded}");
    }
}
