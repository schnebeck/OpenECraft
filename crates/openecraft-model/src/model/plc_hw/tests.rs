use super::*;
use crate::model::PlcCard;

#[test]
fn areas_parse_print_and_overlap() {
    let areas = AddressArea::parse_list("I0:16, q4:8").unwrap();
    assert_eq!(areas, vec![AddressArea::new(true, 0, 16), AddressArea::new(false, 4, 8)]);
    assert_eq!(areas.iter().map(ToString::to_string).collect::<Vec<_>>(), ["I0:16", "Q4:8"]);
    assert!(AddressArea::parse_list("").unwrap().is_empty());
    assert!(AddressArea::parse_list("X0:8").is_err());
    assert!(AddressArea::parse_list("I0").is_err());
    // An area of no bits would overlap the area around it without taking a bit of it.
    assert!(AddressArea::parse_list("I1:0").is_err());
    // Bits 0..16 and 8..16 of the inputs share byte 1; outputs are another process image.
    assert!(AddressArea::new(true, 0, 16).overlaps(&AddressArea::new(true, 1, 8)));
    assert!(!AddressArea::new(true, 0, 16).overlaps(&AddressArea::new(true, 2, 8)));
    assert!(!AddressArea::new(true, 0, 16).overlaps(&AddressArea::new(false, 0, 16)));
    // Four bits: the next card may start in the same byte only at bit 4, which byte starts cannot.
    assert!(AddressArea::new(true, 0, 4).overlaps(&AddressArea::new(true, 0, 8)));
}

#[test]
fn stored_areas_set_and_follow_the_start_bytes() {
    let mut card = PlcCard::default();
    card.set_areas(vec![AddressArea::new(true, 4, 16), AddressArea::new(false, 10, 8)]);
    assert_eq!((card.start_byte, card.output_byte), (4, Some(10)));
    let old = card.clone();
    (card.start_byte, card.output_byte) = (20, Some(30));
    card.follow_starts(&old);
    assert_eq!(card.areas, vec![AddressArea::new(true, 20, 16), AddressArea::new(false, 30, 8)]);
    // Outputs only: the start byte is that of the outputs.
    card.set_areas(vec![AddressArea::new(false, 6, 8)]);
    assert_eq!((card.start_byte, card.output_byte), (6, None));
}

#[test]
fn a_card_with_address_areas_is_written_in_the_newest_format() {
    let mut prj = crate::model::Project::default();
    prj.plc_cards.insert("-A1".into(), PlcCard { start_byte: 4, ..Default::default() });
    assert!(prj.file_format() < crate::model::NEWEST_FORMAT, "0.1.7 reads the start bytes as they are");
    prj.plc_cards.get_mut("-A1").unwrap().set_areas(vec![AddressArea::new(true, 4, 16)]);
    assert_eq!(prj.file_format(), crate::model::NEWEST_FORMAT, "0.1.7 would drop the areas on a save");
}
