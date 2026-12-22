use super::*;

#[test]
fn the_chosen_export_keeps_its_name_as_title_when_it_is_no_longer_offered() {
    let offers = vec![Offer { what: What::Export("pdf".into()), title: "PDF".into(), name: "Plant.pdf".into() }];
    assert_eq!(offer_title(&offers, &What::Export("pdf".into())), "PDF");
    assert_eq!(offer_title(&offers, &What::Export("gone".into())), "gone");
    assert_eq!(offer_title(&offers, &What::Connector(99)), "");
    assert_eq!(name_of(&offers, &What::Export("gone".into())), "");
}
