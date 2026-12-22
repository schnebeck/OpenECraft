use super::*;

#[test]
fn a_page_fills_the_printable_area_in_the_middle() {
    // A4 portrait on a portrait area of 2:3.
    let placed = place((210.0, 297.0), (2000, 3000));
    assert!(!placed.turned);
    assert_eq!(placed.height, 3000.min((297.0 * 2000.0 / 210.0) as i32));
    assert_eq!(placed.x, (2000 - placed.width) / 2);
    assert_eq!(placed.y, (3000 - placed.height) / 2);
    assert!(placed.width <= 2000 && placed.height <= 3000);
}

#[test]
fn a_landscape_page_is_turned_on_portrait_paper_and_not_on_landscape_paper() {
    let portrait = place((420.0, 297.0), (4800, 6800));
    assert!(portrait.turned);
    // Turned, the long side of the page runs down the paper.
    assert!(portrait.height > portrait.width);
    assert!(portrait.height <= 6800 && portrait.width <= 4800);
    let landscape = place((420.0, 297.0), (6800, 4800));
    assert!(!landscape.turned);
    assert!(landscape.width > landscape.height);
    // A square page is never turned.
    assert!(!place((100.0, 100.0), (1000, 2000)).turned);
}

#[test]
fn pages_are_drawn_at_most_at_the_highest_resolution() {
    // A3 on a 600 dpi area: drawn at 300 dpi in the orientation of the page.
    let placed = place((420.0, 297.0), (6800, 9800));
    assert!(placed.turned);
    let (w, h) = raster_size((420.0, 297.0), &placed);
    assert_eq!(w, (420.0f32 / 25.4 * MAX_DPI).round() as u32);
    assert!((w as f32 / h as f32 - 420.0 / 297.0).abs() < 0.01);
    // A small area is drawn at its own size.
    let small = place((210.0, 297.0), (200, 300));
    assert_eq!(raster_size((210.0, 297.0), &small), (small.width as u32, small.height as u32));
}

#[test]
fn the_ranges_of_the_dialog_name_the_pages_to_print() {
    assert_eq!(chosen(4, &[], None), vec![0, 1, 2, 3]);
    assert_eq!(chosen(5, &[(1, 2), (4, 9)], None), vec![0, 1, 3, 4]);
    assert_eq!(chosen(5, &[(3, 2)], None), vec![1, 2]);
    assert_eq!(chosen(5, &[(1, 2)], Some(3)), vec![3]);
    assert_eq!(chosen(2, &[], Some(5)), Vec::<usize>::new());
    assert_eq!(chosen(3, &[(0, 0)], None), Vec::<usize>::new());
}

/// A page 20 mm wide and 10 mm high: red on its left half.
const PAGE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20mm\" height=\"10mm\" viewBox=\"0 0 20 10\">\
                    <rect x=\"0\" y=\"0\" width=\"10\" height=\"10\" fill=\"#f00\"/></svg>";

#[test]
fn a_page_is_drawn_on_white_as_a_bitmap_of_blue_green_red() {
    let pixmap = raster(PAGE, (20, 10), fonts()).unwrap();
    let (w, h, bits) = bitmap(&pixmap, false);
    assert_eq!((w, h, bits.len()), (20, 10, 800));
    let at = |x: u32, y: u32| &bits[((y * w + x) * 4) as usize..((y * w + x) * 4 + 3) as usize];
    assert_eq!(at(2, 5), &[0, 0, 255]);
    assert_eq!(at(17, 5), &[255, 255, 255]);
}

#[test]
fn a_turned_page_has_its_top_at_the_left_edge() {
    let pixmap = raster(PAGE, (20, 10), fonts()).unwrap();
    let (w, h, bits) = bitmap(&pixmap, true);
    assert_eq!((w, h), (10, 20));
    let at = |x: u32, y: u32| &bits[((y * w + x) * 4) as usize..((y * w + x) * 4 + 3) as usize];
    // The left half of the page (red) is at the bottom once turned to the left.
    assert_eq!(at(5, 17), &[0, 0, 255]);
    assert_eq!(at(5, 2), &[255, 255, 255]);
}

#[test]
fn the_texts_of_a_page_have_a_font() {
    let fonts = fonts();
    let family = fonts.family_name(&usvg::fontdb::Family::SansSerif).to_string();
    assert!(fonts.faces().any(|f| f.families.iter().any(|(n, _)| *n == family)), "{family}");
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40mm\" height=\"10mm\" viewBox=\"0 0 40 10\" font-family=\"Arial, Helvetica, sans-serif\">\
               <text x=\"1\" y=\"8\" font-size=\"8\">-X1</text></svg>";
    let pixmap = raster(svg, (160, 40), fonts).unwrap();
    assert!(pixmap.pixels().iter().any(|p| p.red() < 128), "the text is drawn");
}
