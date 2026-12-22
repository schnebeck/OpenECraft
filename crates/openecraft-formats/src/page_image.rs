//! Pages as pictures (PNG): the SVG of a page drawn on white with the bundled fonts, so
//! that a picture shows what the SVG export and the print show, on every machine alike.

use openecraft_core::analysis::Analysis;
use openecraft_core::model::Project;
use openecraft_core::plotstyle::OutputMode;
use openecraft_core::{projects, structure, svg, zip};
use openecraft_i18n::{tr, tr_fmt};
use resvg::{tiny_skia, usvg};
use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::sync::{Arc, OnceLock};

/// Pixels a picture can be wide: an A3 page of the widest is drawn in 280 MB.
pub const WIDTHS: RangeInclusive<i64> = 100..=10_000;
pub const DEFAULT_WIDTH: i64 = 2_000;
/// Pixels a picture can have: 600 MB to draw it in; every sheet of the A series fits at the
/// widest, a tall custom sheet needs a smaller width.
pub const MAX_PIXELS: u64 = 150_000_000;

/// The fonts of the editor and none of the machine.
fn fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            let mut load = |data: &[u8]| {
                let ids = db.load_font_source(usvg::fontdb::Source::Binary(Arc::new(data.to_vec())));
                ids.first().and_then(|id| db.face(*id)).and_then(|face| face.families.first()).map(|(name, _)| name.clone()).unwrap_or_default()
            };
            let (sans, mono) = (load(epaint_default_fonts::UBUNTU_LIGHT), load(epaint_default_fonts::HACK_REGULAR));
            load(epaint_default_fonts::NOTO_EMOJI_REGULAR);
            load(epaint_default_fonts::EMOJI_ICON);
            for font in &openecraft_fonts::CJK {
                load(font.data);
            }
            db.set_sans_serif_family(sans.clone());
            db.set_serif_family(sans);
            db.set_monospace_family(mono);
            Arc::new(db)
        })
        .clone()
}

/// The page as a PNG file `width` pixels wide, in the proportions of its sheet.
pub fn png(prj: &Project, an: &Analysis, page: usize, width: i64, mode: OutputMode) -> Result<Vec<u8>, String> {
    if !WIDTHS.contains(&width) {
        return Err(tr_fmt!("A picture is {} to {} pixels wide, not {}", WIDTHS.start(), WIDTHS.end(), width));
    }
    let fonts = fonts();
    let family = fonts.family_name(&usvg::fontdb::Family::SansSerif).to_string();
    let options = usvg::Options { fontdb: fonts, font_family: family, ..Default::default() };
    let tree = usvg::Tree::from_str(&svg::page_svg_mode(prj, an, page, mode), &options).map_err(|e| e.to_string())?;
    let scale = width as f32 / tree.size().width();
    let height = ((tree.size().height() * scale).round() as u32).max(1);
    if width as u64 * u64::from(height) > MAX_PIXELS {
        return Err(tr_fmt!("A picture of {} x {} pixels is too large (at most {} million pixels): choose a smaller width", width, height, MAX_PIXELS / 1_000_000));
    }
    let width = width as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or_else(|| tr("The picture is too large").to_string())?;
    pixmap.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // The red, green and blue of each pixel moved to the front, instead of a second buffer.
    let pixels = width as usize * height as usize;
    let data = pixmap.data_mut();
    for i in 0..pixels {
        data.copy_within(i * 4..i * 4 + 3, i * 3);
    }
    let rgb = &data[..pixels * 3];
    let mut out = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut out, width, height);
    encoder.set_color(::png::ColorType::Rgb);
    encoder.set_depth(::png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgb).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// The pages as a ZIP archive with a PNG file each, named after the page.
pub fn png_zip(prj: &Project, an: &Analysis, pages: &[usize], width: i64, mode: OutputMode) -> Result<Vec<u8>, String> {
    let mut archive = zip::ZipWriter::new(&prj.info.date);
    for (name, &page) in names(prj, pages, "png").iter().zip(pages) {
        archive.add(name, &png(prj, an, page, width, mode)?);
    }
    Ok(archive.finish())
}

/// A file name per page from its full name (`=A1+CAB1/3` → `=A1+CAB1_3.png`), none twice,
/// also where the case of letters does not count.
fn names(prj: &Project, pages: &[usize], ext: &str) -> Vec<String> {
    let mut used = HashSet::new();
    pages
        .iter()
        .map(|&page| {
            let full = structure::page_full_name(&prj.pages[page]);
            let mut name = projects::file_name(&full, ext);
            let mut n = 2;
            while !used.insert(name.to_lowercase()) {
                name = projects::file_name(&format!("{full} ({n})"), ext);
                n += 1;
            }
            name
        })
        .collect()
}

#[cfg(test)]
mod tests;
