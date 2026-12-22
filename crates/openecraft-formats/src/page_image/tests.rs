use super::*;
use openecraft_core::sample::demo_project;

/// Width, height and RGB pixels of a PNG file.
fn decoded(bytes: &[u8]) -> (u32, u32, Vec<[u8; 3]>) {
    let mut reader = ::png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!((info.color_type, info.bit_depth), (::png::ColorType::Rgb, ::png::BitDepth::Eight));
    (info.width, info.height, data[..info.buffer_size()].as_chunks::<3>().0.to_vec())
}

fn setup() -> (Project, Analysis) {
    let prj = demo_project();
    let an = openecraft_analysis::builtin_analysis(&prj);
    (prj, an)
}

fn coloured(pixels: &[[u8; 3]]) -> usize {
    pixels.iter().filter(|p| p[0].abs_diff(p[1]) > 2 || p[1].abs_diff(p[2]) > 2).count()
}

#[test]
fn a_page_is_drawn_at_the_width_in_the_proportions_of_its_sheet() {
    let (prj, an) = setup();
    let (w, h) = openecraft_core::frame::of_page(&prj, 0).size();
    for width in [300, 1200] {
        let (pw, ph, pixels) = decoded(&png(&prj, &an, 0, width, OutputMode::Colour).unwrap());
        assert_eq!(i64::from(pw), width);
        assert!((ph as f32 - width as f32 * h / w).abs() <= 1.5, "{pw} x {ph} for {w} x {h} mm");
        // Drawn on white, not transparent and not empty.
        assert_eq!(pixels[0], [255, 255, 255]);
        assert!(pixels.iter().any(|p| p[0] < 100));
    }
}

#[test]
fn black_and_white_has_no_colour() {
    let (prj, an) = setup();
    let page = (0..prj.pages.len()).find(|&i| coloured(&decoded(&png(&prj, &an, i, 800, OutputMode::Colour).unwrap()).2) > 0).expect("a page with colours");
    let (_, _, pixels) = decoded(&png(&prj, &an, page, 800, OutputMode::BlackWhite).unwrap());
    assert_eq!(coloured(&pixels), 0);
    assert!(pixels.iter().any(|p| p[0] < 100));
}

#[test]
fn texts_of_every_script_are_drawn() {
    let dark = |text: &str| {
        let mut prj = Project::default();
        openecraft_core::ops::add_page(&mut prj, openecraft_core::model::PageKind::Schematic, 0);
        prj.pages.truncate(1);
        prj.pages[0].texts.push(openecraft_core::model::TextItem { id: 9_999, pos: openecraft_core::geom::p(100.0, 100.0), text: text.into(), size: 20.0, ..Default::default() });
        let an = openecraft_analysis::builtin_analysis(&prj);
        decoded(&png(&prj, &an, 0, 1000, OutputMode::BlackWhite).unwrap()).2
    };
    let empty = dark("");
    let mut seen = HashSet::new();
    for text in ["K", "Ж", "页", "図", "면"] {
        let changed: Vec<usize> = dark(text).iter().zip(&empty).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect();
        assert!(changed.len() > 50, "{text}: {} pixels", changed.len());
        // Not the same box for every missing character.
        assert!(seen.insert(changed), "{text}");
    }
}

#[test]
fn the_width_has_limits() {
    let (prj, an) = setup();
    for width in [-1, 0, 99, 10_001] {
        assert_eq!(png(&prj, &an, 0, width, OutputMode::Colour).unwrap_err(), format!("A picture is 100 to 10000 pixels wide, not {width}"));
    }
}

#[test]
fn a_tall_page_is_refused_before_it_is_drawn() {
    let (mut prj, _) = setup();
    let strip = openecraft_core::frame::PlotFrame { name: "Strip".into(), paper: openecraft_core::frame::Paper::Custom, custom: [50.0, 5000.0], ..Default::default() };
    openecraft_core::frame::set(&mut prj, strip).unwrap();
    prj.pages[0].frame = "Strip".into();
    let an = openecraft_analysis::builtin_analysis(&prj);
    // 10000 x 1000000 pixels would be 40 GB.
    let err = png(&prj, &an, 0, 10_000, OutputMode::Colour).unwrap_err();
    assert!(err.starts_with("A picture of 10000 x ") && err.contains("150 million"), "{err}");
    let (pw, ph, _) = decoded(&png(&prj, &an, 0, 100, OutputMode::Colour).unwrap());
    assert_eq!(pw, 100);
    assert!(ph.abs_diff(10_000) <= 2, "{ph}");
}

#[test]
fn the_archive_has_a_file_per_page_named_after_it() {
    let (mut prj, _) = setup();
    prj.pages.truncate(3);
    prj.pages[0].name = "1".into();
    prj.pages[1].name = "a".into();
    prj.pages[2].name = "A".into();
    for page in &mut prj.pages {
        (page.function, page.location) = ("A1".into(), "CAB1".into());
    }
    let an = openecraft_analysis::builtin_analysis(&prj);
    let files = zip::read_zip(&png_zip(&prj, &an, &[0, 1, 2], 400, OutputMode::Colour).unwrap()).unwrap();
    assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["=A1+CAB1_1.png", "=A1+CAB1_a.png", "=A1+CAB1_A (2).png"]);
    for (i, (_, bytes)) in files.iter().enumerate() {
        assert_eq!(*bytes, png(&prj, &an, i, 400, OutputMode::Colour).unwrap());
    }
}
