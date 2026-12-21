use super::*;
use crate::model::panel::{Enclosure, ItemKind};

fn sample() -> Project {
    let mut prj = Project::default();
    let device = PanelItem { id: 1, kind: ItemKind::Device, tag: "-K1".into(), x: 100.0, y: 100.0, w: 45.0, h: 90.0, ..Default::default() };
    let empty = PanelItem { id: 3, kind: ItemKind::Device, x: 200.0, y: 100.0, w: 45.0, h: 90.0, ..Default::default() };
    let duct = PanelItem { id: 2, kind: ItemKind::Duct, part: "GEN.DUCT40x60".into(), x: 20.0, y: 20.0, w: 400.0, h: 40.0, ..Default::default() };
    prj.layout.enclosures.push(Enclosure { width: 600.0, height: 600.0, items: vec![device, duct, empty], ..Default::default() });
    prj
}

#[test]
fn the_labels_of_the_items_are_fields_also_an_empty_one_in_reading_order() {
    let prj = sample();
    let fields = fields(&prj, 0, Face::Plate, false, &BTreeSet::from([1, 2, 3]));
    let keys: Vec<(u64, bool)> = fields.iter().map(|f| (f.owner, f.empty)).collect();
    assert_eq!(keys, [(2, false), (1, false), (3, true)]);
    assert!(fields.iter().all(|f| f.key == FieldKey::ItemLabel));
    assert_eq!(fields[1].name, label_name(ItemLabelKind::Tag));
    assert!(super::fields(&prj, 0, Face::Plate, false, &BTreeSet::from([1])).len() == 1);
}

#[test]
fn a_label_is_moved_turned_sized_wrapped_and_reset() {
    let mut prj = sample();
    let from = origin(&prj, 0, Face::Plate, false, 1);
    assert_eq!(from, P::default());
    assert!(place(&mut prj, 0, 1, from, p(30.0, -70.0)));
    let f = &fields(&prj, 0, Face::Plate, false, &BTreeSet::from([1]))[0];
    assert!((f.bounds.center() - p(152.5, 75.0)).len() < 1e-3, "{:?}", f.bounds);
    assert!(set_format(&mut prj, 0, 1, &Format { angle: Some(270.0), size: Some(0.1), width: Some(-3.0), bold: Some(true), ..Default::default() }));
    let l = &item(&prj, 0, 1).unwrap().label;
    assert_eq!((l.angle, l.size, l.width, l.text.bold), (Some(-90.0), Some(0.5), 0.0, true));
    let fmt = format_of(&prj, 0, Face::Plate, false, 1);
    assert_eq!((fmt.angle, fmt.bold, fmt.anchor, fmt.layer), (Some(-90.0), Some(true), None, None));
    assert_eq!(owner_point(&prj, 0, 1, p(152.5, 75.0)), Some(p(145.0, 100.0)));
    assert!(reset(&mut prj, 0, 1));
    assert!(item(&prj, 0, 1).unwrap().label.is_auto());
    assert!(!reset(&mut prj, 0, 1));
}

#[test]
fn discard_takes_a_label_back_to_how_it_was_kept_reset_to_the_drawing() {
    let mut prj = sample();
    place(&mut prj, 0, 1, P::default(), p(0.0, -40.0));
    let mut snap = LabelSnapshot::take(&prj, 0, &BTreeSet::from([1]));
    let kept = item(&prj, 0, 1).unwrap().label.clone();
    place(&mut prj, 0, 1, p(0.0, -40.0), p(10.0, 0.0));
    set_format(&mut prj, 0, 1, &Format { angle: Some(45.0), ..Format::default() });
    assert!(snap.changed(&prj, 0, 1));
    assert!(snap.discard(&mut prj, 0, 1));
    assert_eq!(item(&prj, 0, 1).unwrap().label, kept);
    assert!(!snap.changed(&prj, 0, 1));
    // An item added later is kept as it is then.
    set_format(&mut prj, 0, 2, &Format { size: Some(9.0), ..Format::default() });
    snap.add(&prj, 0, &BTreeSet::from([1, 2]));
    reset(&mut prj, 0, 2);
    assert!(snap.discard(&mut prj, 0, 2));
    assert_eq!(item(&prj, 0, 2).unwrap().label.size, Some(9.0));
    assert!(reset(&mut prj, 0, 1) && item(&prj, 0, 1).unwrap().label.is_auto());
}
