use super::*;

fn find<'a>(parts: &'a [Part]) -> impl Fn(&str) -> Option<&'a Part> {
    move |n: &str| parts.iter().find(|p| p.number == n)
}

fn base() -> Part {
    Part { number: "T.BASE".into(), manufacturer: "Maker".into(), description: "Contactor".into(), price: 12.5, price_unit: 10, width: 45.0, accessories: vec!["T.AUX".into()], revision: 7, ..Default::default() }
}

#[test]
fn a_variant_takes_what_it_leaves_at_its_default_from_its_base() {
    let parts = vec![base(), Part { number: "T.24V".into(), variant_of: "T.BASE".into(), voltage: "24 V".into(), width: 55.0, ..Default::default() }];
    let v = resolve(&parts[1], &find(&parts));
    assert_eq!((v.number.as_str(), v.variant_of.as_str(), v.manufacturer.as_str(), v.description.as_str()), ("T.24V", "T.BASE", "Maker", "Contactor"));
    assert_eq!((v.price, v.price_unit, v.width, v.voltage.as_str()), (12.5, 10, 55.0, "24 V"));
    assert_eq!((v.accessories.clone(), v.revision), (vec!["T.AUX".to_string()], 0), "the revision stays the variant's own");
    // A part that is no variant, or whose base is unknown, is not copied.
    assert!(matches!(resolve(&parts[0], &find(&parts)), Cow::Borrowed(_)));
    let lone = Part { number: "T.LONE".into(), variant_of: "T.GONE".into(), ..Default::default() };
    assert!(matches!(resolve(&lone, &find(&parts)), Cow::Borrowed(p) if p.manufacturer.is_empty()));
}

#[test]
fn a_chain_of_variants_resolves_in_order_and_a_cycle_ends_it() {
    let parts = vec![
        base(),
        Part { number: "T.24V".into(), variant_of: "T.BASE".into(), voltage: "24 V".into(), ..Default::default() },
        Part { number: "T.24V.AUX".into(), variant_of: "T.24V".into(), price: 20.0, ..Default::default() },
    ];
    let v = resolve(&parts[2], &find(&parts));
    assert_eq!((v.voltage.as_str(), v.price, v.manufacturer.as_str()), ("24 V", 20.0, "Maker"));
    assert_eq!(cycle("T.24V.AUX", &find(&parts)), None);
    let looped = vec![
        Part { number: "T.A".into(), variant_of: "T.B".into(), note: "a".into(), ..Default::default() },
        Part { number: "T.B".into(), variant_of: "T.A".into(), description: "b".into(), ..Default::default() },
        Part { number: "T.C".into(), variant_of: "T.A".into(), ..Default::default() },
    ];
    let a = resolve(&looped[0], &find(&looped));
    assert_eq!((a.note.as_str(), a.description.as_str()), ("a", "b"));
    assert_eq!(cycle("T.A", &find(&looped)), Some(vec!["T.A".to_string(), "T.B".into()]));
    assert_eq!(cycle("T.C", &find(&looped)), None, "T.C leads into the cycle but is not on it");
}

#[test]
fn a_part_file_without_a_base_writes_no_variant_of() {
    let json = serde_json::to_value(base()).unwrap();
    assert!(json.get("variant_of").is_none());
    let v: Part = serde_json::from_value(serde_json::json!({ "number": "T.24V", "variant_of": "T.BASE" })).unwrap();
    assert_eq!(v.variant_of, "T.BASE");
}

#[test]
fn pushing_a_variant_names_the_parts_it_added() {
    let source = [
        Part { number: "T.A".into(), ..Default::default() },
        Part { number: "T.B".into(), variant_of: "T.A".into(), ..Default::default() },
        Part { number: "T.C".into(), variant_of: "T.B".into(), ..Default::default() },
    ];
    let find = |n: &str| source.iter().find(|p| p.number == n).cloned();
    let mut parts = vec![source[2].clone()];
    assert_eq!(push_with_bases(&mut parts, "T.C", &find), ["T.B", "T.A"], "the bases of a part already there");
    assert!(push_with_bases(&mut parts, "T.C", &find).is_empty());
    assert_eq!(parts.len(), 3);
}

fn file(variants: serde_json::Value) -> Vec<u8> {
    let item = serde_json::to_value(base()).unwrap();
    serde_json::to_vec(&serde_json::json!({ "format": 2, "kind": "part", "item": item, "variants": variants })).unwrap()
}

#[test]
fn a_part_file_gives_its_variants_whole() {
    let bytes = file(serde_json::json!([
        { "variant": "2", "number": "T.BASE-V2", "voltage": "24 V" },
        { "variant": "3", "number": "OTHER.3", "description": "", "price": 0, "accessories": [], "price_unit": null },
        { "number": "T.PLAIN" },
    ]));
    let parts = read_parts(&bytes).unwrap();
    assert_eq!(parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["T.BASE", "T.BASE-V2", "OTHER.3", "T.PLAIN"]);
    assert_eq!((parts[1].description.as_str(), parts[1].price, parts[1].voltage.as_str(), parts[1].revision), ("Contactor", 12.5, "24 V", 0));
    assert_eq!((parts[2].description.as_str(), parts[2].price, parts[2].price_unit, parts[2].manufacturer.as_str()), ("", 0.0, 1, "Maker"));
    assert!(parts[2].accessories.is_empty());
    assert_eq!(parts[3].variant, "T.PLAIN", "never without an ID: it would count as one that takes fields");
    assert!(parts[1..].iter().all(|p| p.is_variant() && p.variant_of == "T.BASE"));
    // Whole: nothing is taken from the base a second time.
    assert!(matches!(resolve(&parts[2], &find(&parts)), Cow::Borrowed(p) if p.description.is_empty()));
    for bad in [serde_json::json!([{ "variant": "2" }]), serde_json::json!([{ "number": "T.X", "width": "wide" }])] {
        assert!(read_parts(&file(bad)).is_none());
    }
    let newer = String::from_utf8(bytes).unwrap().replace("\"format\":2", "\"format\":3");
    assert!(PartRecord::read(newer.as_bytes()).is_err());
}

#[test]
fn the_id_of_a_variant_comes_from_its_number() {
    for (number, id) in [("K1-V2", "2"), ("K1-v12", "12"), ("K1.24V", "24V"), ("K1-VX", "VX"), ("OTHER", "OTHER"), ("K1", "K1")] {
        assert_eq!(id_of("K1", number), id, "{number}");
    }
}

#[test]
fn a_part_that_takes_fields_becomes_a_whole_variant_of_the_first_base() {
    let part = |number: &str, of: &str| Part { number: number.into(), variant_of: of.into(), ..Default::default() };
    let mut parts = vec![base(), Part { voltage: "24 V".into(), ..part("T.BASE-V2", "T.BASE") }, part("T.DEEP", "T.BASE-V2"), part("T.LONE", "T.GONE"), part("T.A", "T.B"), part("T.B", "T.A")];
    adopt_all(&mut parts);
    assert_eq!((parts[1].variant.as_str(), parts[1].width), ("2", 45.0));
    assert_eq!((parts[2].variant_of.as_str(), parts[2].voltage.as_str()), ("T.BASE", "24 V"));
    assert!(parts[3..].iter().all(Part::inherits), "no base, or a cycle: as they are");
}

#[test]
fn a_variant_follows_the_fields_it_had_from_its_base() {
    let mesh = |x: f32| Some(crate::Shared::new(crate::Mesh3d { vertices: vec![[x, 0.0, 0.0]], ..Default::default() }));
    let old = Part { model_3d: mesh(1.0), picture: "aa".into(), ..base() };
    let v = Part { number: "V".into(), variant_of: "T.BASE".into(), variant: "2".into(), price: 1.0, revision: 3, ..old.clone() };
    let new = Part { number: "T.NEW".into(), price: 5.0, width: 0.0, accessories: Vec::new(), description: "New".into(), model_3d: mesh(2.0), picture: String::new(), revision: 9, ..old.clone() };
    let out = follow(&old, &new, &v, &|_| false);
    assert_eq!(out, Part { number: "V".into(), variant_of: "T.NEW".into(), variant: "2".into(), price: 1.0, revision: 3, ..new.clone() });
    let kept = follow(&old, &new, &v, &|key| key == "width" || key == "picture");
    assert_eq!((kept.width, kept.picture.as_str()), (45.0, "aa"));
}
