use super::*;
use crate::{default_catalog, ConnectionPoint, Exit};

#[test]
fn csv_roundtrip() {
    let parts = default_catalog();
    let csv = to_csv(&parts);
    let back = from_csv(&csv).unwrap();
    assert_eq!(parts.len(), back.len());
    for (a, b) in parts.iter().zip(&back) {
        assert_eq!(a.number, b.number);
        assert_eq!(a.functions, b.functions);
        assert_eq!(a.accessories, b.accessories);
        assert_eq!((a.accessory, a.accessory_mount, &a.fits), (b.accessory, b.accessory_mount, &b.fits), "{}", a.number);
        assert_eq!(a.description, b.description);
    }
}

#[test]
fn accessories_in_csv() {
    let part = Part { number: "OWN.AUX".into(), accessory: true, accessory_mount: crate::AccessoryMount::Left, fits: vec!["OWN.K1".into(), "OWN.K2".into()], ..Default::default() };
    let back = from_csv(&to_csv(std::slice::from_ref(&part))).unwrap();
    assert_eq!((back[0].accessory, back[0].accessory_mount, back[0].fits.clone()), (true, crate::AccessoryMount::Left, part.fits));
    // Files without the columns read plain parts.
    let plain = from_csv("Part number;Accessories
OWN.K1;OWN.AUX
").unwrap();
    assert_eq!((plain[0].accessory, plain[0].accessory_mount, plain[0].accessories.clone()), (false, crate::AccessoryMount::Auto, vec!["OWN.AUX".to_string()]));
}

#[test]
fn required_accessories_and_variants_in_csv() {
    let base = Part { number: "OWN.K1".into(), description: "Contactor".into(), accessories: vec!["OWN.AUX".into(), "OWN.SUP".into()], required_accessories: vec!["OWN.SUP".into()], ..Default::default() };
    let variant = Part { number: "OWN.K1-24V".into(), variant_of: "OWN.K1".into(), voltage: "24 V".into(), ..Default::default() };
    let back = from_csv(&to_csv(&[base.clone(), variant.clone()])).unwrap();
    assert_eq!((back[0].accessories.clone(), back[0].required_accessories.clone()), (base.accessories, base.required_accessories));
    assert_eq!((back[1].variant_of.as_str(), back[1].voltage.as_str()), ("OWN.K1", "24 V"));
    // The variant row keeps what it leaves empty at its default, so it takes it from its base.
    assert_eq!(&crate::variant::resolve(&back[1], &|n| back.iter().find(|p| p.number == n)).description, "Contactor");
    assert_eq!(back[1], variant, "a sparse variant reads back as it was written");
    // A required accessory is an accessory, also when the file lists it in one column only.
    let only = from_csv("Part number;Accessories;Required accessories\nOWN.K2;OWN.AUX;OWN.SUP, OWN.AUX\n").unwrap();
    assert_eq!((only[0].accessories.clone(), only[0].required_accessories.clone()), (vec!["OWN.AUX".to_string(), "OWN.SUP".to_string()], vec!["OWN.SUP".to_string(), "OWN.AUX".to_string()]));
    // Files without the columns (older exports) have neither.
    let old = from_csv("Part number;Accessories\nOWN.K3;OWN.AUX\n").unwrap();
    assert!(old[0].required_accessories.is_empty() && old[0].variant_of.is_empty());
}

#[test]
fn part_numbers_with_a_comma_keep_it_in_csv() {
    let part = Part { number: "PXC.T".into(), accessories: vec!["PXC.UT2,5-BU".into(), "PXC.D".into()], required_accessories: vec!["PXC.UT2,5-BU".into()], fits: vec!["PXC.UT2,5".into()], ..Default::default() };
    let back = from_csv(&to_csv(std::slice::from_ref(&part))).unwrap();
    assert_eq!((&back[0].accessories, &back[0].required_accessories, &back[0].fits), (&part.accessories, &part.required_accessories, &part.fits));
    // Without a comma in a number the cells stay as older versions write them.
    assert!(to_csv(&[Part { number: "X".into(), accessories: vec!["A".into(), "B".into()], ..Default::default() }]).contains(";A,B;"));
}

#[test]
fn a_variant_that_only_requires_an_accessory_keeps_the_accessories_of_its_base() {
    let base = Part { number: "OWN.K1".into(), accessories: vec!["OWN.A".into(), "OWN.B".into()], ..Default::default() };
    let variant = Part { number: "OWN.K1-24V".into(), variant_of: "OWN.K1".into(), required_accessories: vec!["OWN.A".into()], ..Default::default() };
    let back = from_csv(&to_csv(&[base, variant.clone()])).unwrap();
    assert_eq!(back[1], variant, "the variant row reads back as it was written");
    let resolved = crate::variant::resolve(&back[1], &|n| back.iter().find(|p| p.number == n));
    assert_eq!((resolved.accessories.clone(), resolved.required_accessories.clone()), (vec!["OWN.A".to_string(), "OWN.B".to_string()], vec!["OWN.A".to_string()]));
}

#[test]
fn json_import() {
    let db = PartsDb::default();
    let json = serde_json::to_string(&db).unwrap();
    assert_eq!(import(&json).unwrap().len(), db.len());
}

#[test]
fn connection_points_in_csv() {
    let mut part = Part { number: "OWN.K1".into(), ..Default::default() };
    part.connection_points = vec![
        ConnectionPoint { pin: "A1".into(), pos: [5.5, 0.0, 60.0], exit: Exit::Up, ..Default::default() },
        ConnectionPoint { pin: "14".into(), pos: [40.0, 74.0, 55.25], exit: Exit::Down, ..Default::default() },
    ];
    let csv = to_csv(std::slice::from_ref(&part));
    let header = csv.lines().next().unwrap();
    assert!(header.contains(";Connection points;Catalog;Lifecycle;Successor;Clearance top;") && header.ends_with(";Terminal type;Wall mounting;Floor mounting;Restricted areas;Components;Accessory;Accessory mounting;Fits;Links;Required accessories;Variant of;Variant"));
    assert!(csv.contains("A1:5.5/0/60/up|14:40/74/55.25/down"));
    assert_eq!(from_csv(&csv).unwrap()[0].connection_points, part.connection_points);
    // Files without the column (older exports) have no points.
    let old = "Part number;Description
OWN.K2;Relay
";
    assert!(from_csv(old).unwrap()[0].connection_points.is_empty());
}


#[test]
fn typed_mounting_data_in_csv() {
    let mut part = Part { number: "X.1".into(), ..Default::default() };
    part.mounting_data.power_loss = 7.5;
    part.mounting_data.set("Mounting holes", "M5: 9,12; 69,72");
    part.mounting_data.set("Door cutout", "Ø30.5");
    assert!(part.mounting_data.set("Front cutout", "45 x 60 @ 0/-10"));
    assert_eq!(part.mounting_data.front_cutouts.len(), 1);
    let csv = to_csv(std::slice::from_ref(&part));
    assert!(csv.lines().next().unwrap().contains(";Front cutout;"), "{csv}");
    let back = from_csv(&csv).unwrap();
    assert_eq!(back[0].mounting_data, part.mounting_data);
    // Values that cannot be read stay in the technical data.
    let text = "Part number;Power loss;Door cutout\nY.1;a lot;Ø22.5\n";
    let y = &from_csv(text).unwrap()[0];
    assert_eq!(y.mounting_data.door_cutouts, [crate::PlacedCutout::centered(crate::Cutout::Round { d: 22.5 })]);
    assert_eq!(y.tech_data, "Power loss: a lot");
}

#[test]
fn import_moves_technical_data_into_typed_fields() {
    let text = "Part number;Technical data\nZ.1;\"Power loss: 4 W\nCoil voltage: 24 V\"\n";
    let z = &crate::import(text).unwrap()[0];
    assert_eq!(z.mounting_data.power_loss, 4.0);
    assert_eq!(z.tech_data, "Coil voltage: 24 V");
}

#[test]
fn assembly_components_in_csv() {
    let mut part = Part { number: "ASM.1".into(), ..Default::default() };
    part.components = vec![crate::Component { number: "A".into(), quantity: 2.0 }, crate::Component { number: "B".into(), quantity: 1.0 }];
    let csv = to_csv(std::slice::from_ref(&part));
    assert!(csv.contains("A:2|B"));
    assert_eq!(from_csv(&csv).unwrap()[0].components, part.components);
    assert_eq!(crate::components_from_text("X:1,5 | Y"), vec![crate::Component { number: "X".into(), quantity: 1.5 }, crate::Component { number: "Y".into(), quantity: 1.0 }]);
}

#[test]
fn links_in_csv() {
    let mut part = Part { number: "L.1".into(), datasheet: "https://example.com/l1.pdf".into(), ..Default::default() };
    part.links = vec![crate::PartLink::new(crate::LinkKind::ProductPage, "https://example.com/p/L1"), crate::PartLink::new(crate::LinkKind::Edz, "https://example.com/L1.edz").titled("EPLAN macro")];
    let csv = to_csv(std::slice::from_ref(&part));
    assert!(csv.contains("ProductPage https://example.com/p/L1 | Edz https://example.com/L1.edz EPLAN macro"), "{csv}");
    let back = &from_csv(&csv).unwrap()[0];
    assert_eq!((back.datasheet.as_str(), &back.links), (part.datasheet.as_str(), &part.links));
}

#[test]
fn comment_lines_before_the_header_are_skipped() {
    let parts = [Part { number: "A-1".into(), description: "Relay".into(), ..Default::default() }];
    let text = format!("# format=openecraft-parts;server_version=0.1.2\n#second\n{}", to_csv(&parts));
    let read = import(&text).unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!((read[0].number.as_str(), read[0].description.as_str()), ("A-1", "Relay"));
}

#[test]
fn numbers_that_are_not_finite_read_as_zero() {
    let back = from_csv("Part number;Price;Width;Height;Depth;Weight
OWN.K1;NaN;inf;-inf;nan;1,5
").unwrap();
    let p = &back[0];
    assert_eq!((p.price, p.width, p.height, p.depth, p.weight), (0.0, 0.0, 0.0, 0.0, 1.5));
    assert_eq!(*p, back[0].clone(), "a part equals its clone");
}

#[test]
fn a_whole_variant_comes_back_whole() {
    let base = Part { number: "OWN.K1".into(), accessories: vec!["OWN.A".into()], weight: 2.0, ..Default::default() };
    let variant = Part { number: "OWN.K1-24V".into(), variant_of: "OWN.K1".into(), variant: "24V".into(), ..Default::default() };
    let back = from_csv(&to_csv(&[base, variant])).unwrap();
    assert_eq!((back[1].variant_of.as_str(), back[1].variant.as_str()), ("OWN.K1", "24V"));
    let whole = crate::variant::resolve(&back[1], &|n| back.iter().find(|p| p.number == n));
    assert!(whole.accessories.is_empty() && whole.weight == 0.0, "nothing is taken from the base");
}
