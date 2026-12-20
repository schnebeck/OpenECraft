//! Graphical report pages (in the spirit of EPLAN's graphical forms): the terminal
//! diagram draws the strip with a box per terminal, jumper bridges and the targets on
//! both sides; the cable diagram draws each cable with its cores from end to end; the
//! plug diagram draws each plug with its socket and pin halves per pin; the PLC
//! assignment draws each card as a module with inputs coming in from the left and
//! outputs going out to the right.
//! They work from the rows of the report page in the report's own column order.

use super::{text_width, Draw, Ink, VAnchor, SYMBOL_W};
use crate::frame::PlotFrame;
use crate::geom::{p, P};
use crate::model::{JumperKind, ReportId, ReportKind};
use crate::report_blocks::PageTable;
use crate::symbols::Anchor;
use openecraft_i18n::{tr, tr_fmt};

/// Height of a row of a graphical report (mm).
const ROW: f32 = 6.0;
const SIZE: f32 = 2.2;

fn cell(row: &[String], i: usize) -> &str {
    row.get(i).map(String::as_str).unwrap_or("")
}

/// Shortens a text to `max` characters (with an ellipsis).
fn fit(s: &str, max: usize) -> String {
    if s.chars().count() > max && max > 1 {
        s.chars().take(max - 1).collect::<String>() + "…"
    } else {
        s.to_string()
    }
}

/// Draws the connection targets of a terminal ("-F2:2, -K1:A1"): the devices of the
/// project link to their page and stand in the colour of cross references.
fn targets(d: &mut dyn Draw, t: &PageTable, pos: P, text: &str, h: Anchor) {
    let tag = |s: &str| s.split([':', ' ']).next().unwrap_or("").to_string();
    let pages: Vec<(usize, &str, Option<usize>)> = {
        let mut at = 0;
        text.split(", ").map(|s| { let o = (at, s, t.tag_pages.get(&tag(s)).copied()); at += s.chars().count() + 2; o }).collect()
    };
    let linked = pages.iter().any(|(_, _, pg)| pg.is_some());
    d.text(pos, text, SIZE, h, VAnchor::Middle, if linked { Ink::CrossRef } else { Ink::Text });
    let total = text_width(text, SIZE);
    let left = match h { Anchor::Left => pos.x, Anchor::Center => pos.x - total / 2.0, Anchor::Right => pos.x - total };
    for (at, s, pg) in pages {
        if let Some(pg) = pg {
            let x = left + at as f32 * SIZE * crate::text::LETTER;
            d.link(p(x, pos.y - SIZE * 0.7), p(x + text_width(s, SIZE), pos.y + SIZE * 0.7), pg);
        }
    }
}

/// Draws a graphical report page; false if the report has no graphical form.
pub fn draw(d: &mut dyn Draw, kind: ReportId, t: &PageTable, frame: &PlotFrame) -> bool {
    if kind == ReportId::from(ReportKind::CopperBars) {
        super::bar_drawing::draw(d, t, frame);
    } else if kind == ReportId::from(ReportKind::TerminalDiagram) {
        terminal_diagram(d, t, frame);
    } else if kind == ReportId::from(ReportKind::CableDiagram) {
        cable_diagram(d, t, frame);
    } else if kind == ReportId::from(ReportKind::PlugDiagram) {
        plug_diagram(d, t, frame);
    } else if kind == ReportId::from(ReportKind::PlcAssignment) {
        plc_diagram(d, t, frame);
    } else {
        return false;
    }
    true
}

/// Rows of the terminal diagram (columns: strip, terminal, level, jumper, external,
/// internal, potential, location, function text, jumper kind, conductor kind, external
/// and internal wired): every terminal a box with its designation, level and conductor
/// (`L1`, `N`, `PE`: readable on a black and white print too), the wires to its targets
/// – in the colours of IEC 60445 when the page asks for them –, the jumpers lying on the
/// boxes, every kind by its shape (busbar and mounting rail a thick bar, plug-in jumper
/// a bar, saddle jumper a double bar, wire jumper dashed) with a legend.
fn terminal_diagram(d: &mut dyn Draw, t: &PageTable, frame: &PlotFrame) {
    let area = frame.area();
    let (x0, x1) = (area.min.x + 7.0, area.max.x - 10.0);
    let top = area.min.y;
    d.text(p(x0, top + 9.0), &t.title, 6.0, Anchor::Left, VAnchor::Middle, Ink::Text);
    let w = x1 - x0;
    // Columns: potential | external targets | strip | internal targets | function text | location.
    let (pot_x, ext_r, box_l) = (x0, x0 + w * 0.36, x0 + w * 0.40);
    // Jumpers lie on the boxes; one whose terminals overlap another's takes the next
    // track, and the boxes grow when a strip needs more than three tracks.
    let tracks = jumper_tracks(t);
    let track_count = tracks.values().copied().max().map_or(0, |m| m + 1);
    let box_r = box_l + 18.0 + JUMPER_TRACK * track_count.saturating_sub(3) as f32;
    // The designation right of the jumper tracks, the level and conductor at the right edge.
    let name_x = (box_l + JUMPER_LEFT + JUMPER_TRACK * track_count as f32 + box_r - 2.4) / 2.0;
    let (int_l, ft_l, loc_r) = (box_r + 4.0, x0 + w * 0.80, x1);
    let mut y = top + 19.0;
    // The headers of the columns the page shows (a hidden column has an empty header).
    let shown = |c: usize| t.headers.get(c).is_none_or(|h| !h.is_empty());
    for (c, x, h, a) in [(6, pot_x, tr("Potential"), Anchor::Left), (4, ext_r, tr("External"), Anchor::Right), (1, (box_l + box_r) / 2.0, tr("Terminal"), Anchor::Center), (5, int_l, tr("Internal"), Anchor::Left), (8, ft_l, tr("Function text"), Anchor::Left), (7, loc_r, tr("Location"), Anchor::Right)] {
        if shown(c) {
            d.text(p(x, y), h, 2.4, a, VAnchor::Middle, Ink::Text);
        }
    }
    y += 4.0;
    d.line(p(x0, y), p(x1, y), 0.3, Ink::Frame, false);
    let mut strip = String::new();
    // (strip/jumper, y of the terminal, kind, the mounting rail, conductor)
    let mut jumpers: Vec<(String, f32, JumperKind, bool, String)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    // Characters that fit: a little wider than the average, so that a long list of
    // targets does not run into the potential.
    // Designations are mostly capitals and signs, wider than the mean character.
    let ext_chars = ((ext_r - pot_x - 18.0) / (SIZE * 0.8)) as usize;
    let int_chars = ((ft_l - int_l - 4.0) / (SIZE * 0.8)) as usize;
    let ft_chars = ((loc_r - ft_l - 16.0) / (SIZE * 0.7)) as usize;
    let rail = JumperKind::RAIL;
    let rail_title = tr("mounting rail");
    // The block of levels being drawn (strip, designation, top, spare) and the bottom of
    // the row before.
    let mut block: Option<(String, String, f32, bool)> = None;
    let mut last_bottom = 0.0f32;
    // The frame and designation of a block of levels from its top to `bottom`.
    let close_block = |d: &mut dyn Draw, b: Option<(String, String, f32, bool)>, bottom: f32| {
        if let Some((_, name, top, spare)) = b {
            d.rect(p(box_l, top + 0.6), p(box_r, bottom - 0.6), SYMBOL_W * 1.5, if spare { Ink::Frame } else { Ink::Line }, false);
            d.text(p(name_x, (top + bottom) / 2.0), &name, 2.6, Anchor::Center, VAnchor::Middle, if spare { Ink::FrameText } else { Ink::Text });
        }
    };
    for (ri, row) in t.rows.iter().enumerate() {
        let target = t.targets.get(ri).copied().flatten();
        let (label, level, jumper) = (cell(row, 1), cell(row, 2), cell(row, 3));
        let (ext, int, pot, loc, ft) = (cell(row, 4), cell(row, 5), cell(row, 6), cell(row, 7), cell(row, 8));
        let (kind, conductor) = (cell(row, 9), cell(row, 10));
        // Jumper rows are listed below the strip.
        if target.is_none() && !jumper.is_empty() {
            notes.push([label, jumper, ext, int, loc, ft].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("  "));
            continue;
        }
        if cell(row, 0) != strip {
            close_block(d, block.take(), last_bottom);
            strip = cell(row, 0).to_string();
            y += 2.0;
            d.text(p(box_l, y + 2.5), &strip, 3.0, Anchor::Left, VAnchor::Middle, Ink::Text);
            y += 6.0;
        }
        let mid = y + ROW / 2.0;
        let accessory = target.is_none() && ft.is_empty() && !ext.is_empty();
        if accessory {
            // End bracket / end plate: a narrow filled bar with its part.
            d.rect(p(box_l, y + 1.8), p(box_r, y + ROW - 1.8), SYMBOL_W, Ink::Frame, true);
            d.text(p(int_l, mid), &fit(&format!("{label}  {ext}"), int_chars), SIZE, Anchor::Left, VAnchor::Middle, Ink::FrameText);
            y += ROW;
            continue;
        }
        let spare = target.is_none();
        // The levels of one terminal (3, 3@2, 3@3) are one block: one frame around them, its
        // designation once in the middle, the level and conductor in every row.
        let shown = designation(label);
        let continues = !level.is_empty() && block.as_ref().is_some_and(|b: &(String, String, f32, bool)| b.0 == strip && b.1 == shown && last_bottom == y);
        if !continues {
            close_block(d, block.take(), last_bottom);
            if level.is_empty() {
                d.rect(p(box_l, y + 0.6), p(box_r, y + ROW - 0.6), SYMBOL_W * 1.5, if spare { Ink::Frame } else { Ink::Line }, false);
                d.text(p(name_x, mid), shown, 2.6, Anchor::Center, VAnchor::Middle, if spare { Ink::FrameText } else { Ink::Text });
            } else {
                block = Some((strip.clone(), shown.to_string(), y, spare));
            }
        } else {
            // The border between two levels of the block.
            d.line(p(box_l, y), p(box_r, y), SYMBOL_W * 0.5, Ink::Frame, true);
        }
        last_bottom = y + ROW;
        if !level.is_empty() {
            d.text(p(box_r - 0.9, y + 2.1), level, 1.3, Anchor::Right, VAnchor::Middle, Ink::FrameText);
        }
        if !conductor.is_empty() {
            d.text(p(box_r - 0.9, y + ROW - 2.1), conductor, 1.3, Anchor::Right, VAnchor::Middle, Ink::FrameText);
        }
        if !spare {
            let ink = if t.colors { conductor_ink(conductor) } else { Ink::Line };
            for (a, b) in [(p(ext_r + 1.0, mid), p(box_l, mid)), (p(box_r, mid), p(int_l - 1.0, mid))] {
                d.line(a, b, SYMBOL_W * if t.colors { 2.0 } else { 1.0 }, ink, false);
                if t.colors && conductor == "PE" {
                    d.line(a, b, SYMBOL_W, Ink::Color([230, 200, 0]), true);
                }
            }
            d.circle(p(box_l, mid), 0.5, 0.0, Ink::Line, true);
            d.circle(p(box_r, mid), 0.5, 0.0, Ink::Line, true);
        }
        targets(d, t, p(ext_r, mid), &fit(ext, ext_chars), Anchor::Right);
        targets(d, t, p(int_l, mid), &fit(int, int_chars), Anchor::Left);
        d.text(p(pot_x, mid), &fit(pot, 10), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
        d.text(p(ft_l, mid), &fit(ft, ft_chars), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
        if !loc.is_empty() {
            d.text(p(loc_r, mid), loc, SIZE, Anchor::Right, VAnchor::Middle, Ink::CrossRef);
            if let Some((page, _)) = target {
                d.link(p(loc_r - 14.0, y), p(loc_r, y + ROW), page);
            }
        }
        if kind == rail {
            jumpers.push((format!("{strip}/{rail}"), mid, JumperKind::Busbar, true, conductor.to_string()));
        } else if !jumper.is_empty() {
            jumpers.push((format!("{strip}/{jumper}"), mid, JumperKind::from_code(kind).unwrap_or_default(), false, conductor.to_string()));
        }
        y += ROW;
    }
    close_block(d, block.take(), last_bottom);
    // Jumpers on the boxes, side by side in the left part of the boxes (the designation
    // stands in the right part), each kind by its shape.
    let mut keys: Vec<&String> = jumpers.iter().map(|j| &j.0).collect();
    keys.dedup();
    let mut seen: Vec<&String> = Vec::new();
    // Legend entries: (kind, title).
    let mut used: Vec<(JumperKind, &str)> = Vec::new();
    for key in keys {
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let name = key.split_once('/').map_or(key.as_str(), |(_, n)| n);
        let track = tracks.get(key.as_str()).copied().unwrap_or(0);
        let dots: Vec<&(String, f32, JumperKind, bool, String)> = jumpers.iter().filter(|j| &j.0 == key).collect();
        let (Some(a), Some(b)) = (dots.first(), dots.last()) else { continue };
        let bx = box_l + JUMPER_LEFT + JUMPER_TRACK * track as f32;
        // In colours the jumper takes the colour of its conductor (an N busbar blue …).
        let ink = if t.colors { conductor_ink(&a.4) } else { Ink::Line };
        let (kind, on_rail) = (a.2, a.3);
        let entry = (kind, if on_rail { rail_title } else { kind.title() });
        if !used.contains(&entry) {
            used.push(entry);
        }
        jumper_bar(d, kind, p(bx, a.1), p(bx, b.1), ink, t.colors && a.4 == "PE");
        for j in &dots {
            // A dot wider than the bar where the jumper is plugged: a terminal it only passes has none.
            d.circle(p(bx, j.1), if kind == JumperKind::Busbar { 1.25 } else { 0.85 }, 0.0, ink, true);
        }
        // The number right of the first dot, inside the box (not on its frame).
        if !on_rail && t.jumper_numbers {
            d.text(p(bx + 1.5, a.1 + 1.2), name, 1.3, Anchor::Left, VAnchor::Middle, Ink::FrameText);
        }
    }
    // Legend of the kinds of jumpers drawn.
    let mut lx = x1;
    for (kind, title) in used.iter().rev() {
        lx -= title.chars().count() as f32 * 1.1 + 8.0;
        jumper_bar(d, *kind, p(lx + 1.0, top + 9.0), p(lx + 5.0, top + 9.0), Ink::Line, false);
        d.text(p(lx + 6.0, top + 9.0), title, 1.8, Anchor::Left, VAnchor::Middle, Ink::Text);
    }
    y += 3.0;
    for n in &notes {
        d.text(p(x0, y + 2.0), &fit(n, ((x1 - x0) / (SIZE * 0.6)) as usize), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
        y += 4.5;
    }
    footer(d, t, frame);
}

/// The designation of a terminal key: `3` of `3@2` (the level is drawn beside it).
pub(super) fn designation(key: &str) -> &str {
    key.split_once('@').map_or(key, |(d, _)| d)
}

/// Colour of a conductor after IEC 60445: L1 brown, L2 black, L3 grey, N blue, PE green
/// (with yellow dashes drawn over it); others the line colour.
fn conductor_ink(conductor: &str) -> Ink {
    match conductor {
        "L1" => Ink::Color([130, 75, 30]),
        "L3" => Ink::Color([128, 128, 128]),
        "N" => Ink::Color([30, 100, 200]),
        "PE" => Ink::Color([0, 140, 60]),
        _ => Ink::Line,
    }
}

/// Distance between the tracks of the jumpers lying on the terminals (mm).
const JUMPER_TRACK: f32 = 3.2;
/// The first track: that far right of the left edge of the boxes (mm).
const JUMPER_LEFT: f32 = 3.2;

/// The track of every jumper of a terminal diagram page (key `strip/jumper`, the mounting
/// rail `strip/rail`): the first free one of its strip whose jumpers do not
/// overlap it, so that jumpers one after the other share a track.
pub(super) fn jumper_tracks(t: &PageTable) -> std::collections::HashMap<String, usize> {
    let rail = JumperKind::RAIL;
    // key -> (strip, first row, last row)
    let mut spans: Vec<(String, String, usize, usize)> = Vec::new();
    for (ri, row) in t.rows.iter().enumerate() {
        let target = t.targets.get(ri).copied().flatten();
        let jumper = cell(row, 3);
        if target.is_none() && !jumper.is_empty() {
            continue;
        }
        let key = if cell(row, 9) == rail { format!("{}/{rail}", cell(row, 0)) } else if jumper.is_empty() { continue } else { format!("{}/{jumper}", cell(row, 0)) };
        match spans.iter_mut().find(|s| s.0 == key) {
            Some(s) => s.3 = ri,
            None => spans.push((key, cell(row, 0).to_string(), ri, ri)),
        }
    }
    let mut out = std::collections::HashMap::new();
    let mut placed: Vec<(String, usize, usize, usize)> = Vec::new();
    for (key, strip, a, b) in spans {
        let track = (0..).find(|k| !placed.iter().any(|(s, x, y, tk)| *s == strip && tk == k && a <= *y && *x <= b)).unwrap_or(0);
        placed.push((strip, a, b, track));
        out.insert(key, track);
    }
    out
}

/// The bar of a jumper from `a` to `b` as its kind looks. Kinds of jumpers by their
/// shape, black as printed: a busbar (and the mounting rail) a
/// thick bar, a plug-in jumper a bar with its teeth, a saddle jumper a double bar, a wire
/// jumper a dashed wire, a level bridge an open bar; `pe` adds the yellow dashes of a PE conductor in colours.
fn jumper_bar(d: &mut dyn Draw, kind: JumperKind, a: P, b: P, ink: Ink, pe: bool) {
    if pe {
        jumper_bar(d, kind, a, b, ink, false);
        d.line(a, b, SYMBOL_W * 2.0, Ink::Color([230, 200, 0]), true);
        return;
    }
    match kind {
        JumperKind::Busbar => d.line(a, b, SYMBOL_W * 6.0, ink, false),
        JumperKind::PlugIn => d.line(a, b, SYMBOL_W * 2.5, ink, false),
        JumperKind::Saddle => {
            let off = if (b.x - a.x).abs() > (b.y - a.y).abs() { p(0.0, 0.6) } else { p(0.6, 0.0) };
            d.line(p(a.x - off.x, a.y - off.y), p(b.x - off.x, b.y - off.y), SYMBOL_W * 1.5, ink, false);
            d.line(p(a.x + off.x, a.y + off.y), p(b.x + off.x, b.y + off.y), SYMBOL_W * 1.5, ink, false);
        }
        JumperKind::Wire => d.line(a, b, SYMBOL_W * 1.5, ink, true),
        JumperKind::Level => {
            let off = if (b.x - a.x).abs() > (b.y - a.y).abs() { p(0.0, 0.6) } else { p(0.6, 0.0) };
            d.rect(p(a.x - off.x, a.y - off.y), p(b.x + off.x, b.y + off.y), SYMBOL_W * 1.5, ink, false);
        }
    }
}

/// Rows of the cable diagram (columns: cable, core, from, to, potential, wire number,
/// cross-section): every cable a band with its cores.
fn cable_diagram(d: &mut dyn Draw, t: &PageTable, frame: &PlotFrame) {
    let area = frame.area();
    let (x0, x1) = (area.min.x + 7.0, area.max.x - 10.0);
    let top = area.min.y;
    d.text(p(x0, top + 9.0), &t.title, 6.0, Anchor::Left, VAnchor::Middle, Ink::Text);
    let w = x1 - x0;
    let (from_r, cab_l) = (x0 + w * 0.34, x0 + w * 0.40);
    let cab_r = cab_l + w * 0.20;
    let to_l = cab_r + w * 0.06;
    let mut y = top + 19.0;
    for (x, h, a) in [(from_r, tr("From"), Anchor::Right), ((cab_l + cab_r) / 2.0, tr("Cable"), Anchor::Center), (to_l, tr("To"), Anchor::Left)] {
        d.text(p(x, y), h, 2.4, a, VAnchor::Middle, Ink::Text);
    }
    y += 4.0;
    d.line(p(x0, y), p(x1, y), 0.3, Ink::Frame, false);
    let chars_from = ((from_r - x0 - 2.0) / (SIZE * 0.6)) as usize;
    let chars_to = ((x1 - to_l) / (SIZE * 0.6)) as usize;
    let mut i = 0;
    while i < t.rows.len() {
        let tag = cell(&t.rows[i], 0).to_string();
        let n = t.rows[i..].iter().take_while(|r| cell(r, 0) == tag).count();
        let band_top = y + 6.0;
        let band_bottom = band_top + n as f32 * ROW;
        let cs = cell(&t.rows[i], 6);
        d.text(p((cab_l + cab_r) / 2.0, y + 3.0), format!("{tag}  {cs}").trim(), 2.8, Anchor::Center, VAnchor::Middle, Ink::Text);
        d.rect(p(cab_l, band_top), p(cab_r, band_bottom), SYMBOL_W * 2.0, Ink::Line, false);
        for (k, row) in t.rows[i..i + n].iter().enumerate() {
            let mid = band_top + (k as f32 + 0.5) * ROW;
            let (core, from, to, pot, number) = (cell(row, 1), cell(row, 2), cell(row, 3), cell(row, 4), cell(row, 5));
            let reserve = to.is_empty() && pot.is_empty() && number.is_empty();
            d.line(p(from_r + 1.0, mid), p(to_l - 1.0, mid), SYMBOL_W, Ink::Line, reserve);
            // The core designation sits in a gap of the core line inside the band.
            let cx = (cab_l + cab_r) / 2.0;
            d.rect(p(cx - 5.0, mid - 1.6), p(cx + 5.0, mid + 1.6), 0.0, Ink::Paper, true);
            d.text(p(cx, mid), core, SIZE, Anchor::Center, VAnchor::Middle, Ink::Text);
            d.text(p(from_r, mid), &fit(from, chars_from), SIZE, Anchor::Right, VAnchor::Middle, if reserve { Ink::FrameText } else { Ink::Text });
            d.text(p(to_l, mid), &fit(to, chars_to), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
            let info = [pot, number].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("  ");
            if !info.is_empty() {
                d.text(p(cab_r + 1.0, mid - 1.3), &info, 1.5, Anchor::Left, VAnchor::Middle, Ink::FrameText);
            }
            if let Some(Some((page, _))) = t.targets.get(i + k) {
                d.link(p(x0, mid - ROW / 2.0), p(x1, mid + ROW / 2.0), *page);
            }
        }
        y = band_bottom + 4.0;
        i += n;
    }
    footer(d, t, frame);
}

/// Rows of the plug diagram (columns: plug, pin, socket side, pin side, potential,
/// location, function text): every plug a housing split into its socket and pin half,
/// a row per pin with the targets on both sides.
fn plug_diagram(d: &mut dyn Draw, t: &PageTable, frame: &PlotFrame) {
    let area = frame.area();
    let (x0, x1) = (area.min.x + 7.0, area.max.x - 10.0);
    let top = area.min.y;
    d.text(p(x0, top + 9.0), &t.title, 6.0, Anchor::Left, VAnchor::Middle, Ink::Text);
    let w = x1 - x0;
    let (pot_x, sock_r, house_l) = (x0, x0 + w * 0.34, x0 + w * 0.38);
    let house_r = house_l + 24.0;
    let face = (house_l + house_r) / 2.0;
    let (pin_l, ft_l, loc_r) = (house_r + 4.0, x0 + w * 0.78, x1);
    let mut y = top + 19.0;
    for (x, h, a) in [(sock_r, tr("Socket side"), Anchor::Right), (face, tr("Pin"), Anchor::Center), (pin_l, tr("Pin side"), Anchor::Left), (ft_l, tr("Function text"), Anchor::Left)] {
        d.text(p(x, y), h, 2.4, a, VAnchor::Middle, Ink::Text);
    }
    y += 4.0;
    d.line(p(x0, y), p(x1, y), 0.3, Ink::Frame, false);
    let sock_chars = ((sock_r - pot_x - 16.0) / (SIZE * 0.6)) as usize;
    let pin_chars = ((ft_l - pin_l - 2.0) / (SIZE * 0.6)) as usize;
    let ft_chars = ((loc_r - ft_l - 16.0) / (SIZE * 0.6)) as usize;
    let mut i = 0;
    while i < t.rows.len() {
        let plug = cell(&t.rows[i], 0).to_string();
        let n = t.rows[i..].iter().take_while(|r| cell(r, 0) == plug).count();
        d.text(p(house_l, y + 4.0), &plug, 3.0, Anchor::Left, VAnchor::Middle, Ink::Text);
        let (h_top, h_bottom) = (y + 7.0, y + 7.0 + n as f32 * ROW);
        d.rect(p(house_l, h_top), p(house_r, h_bottom), SYMBOL_W * 2.0, Ink::Line, false);
        d.line(p(face, h_top), p(face, h_bottom), SYMBOL_W, Ink::Frame, true);
        for (k, row) in t.rows[i..i + n].iter().enumerate() {
            let mid = h_top + (k as f32 + 0.5) * ROW;
            let (pin, sock, side, pot, loc, ft) = (cell(row, 1), cell(row, 2), cell(row, 3), cell(row, 4), cell(row, 5), cell(row, 6));
            // Socket: a cup opening towards the mating face; pin: a line ending in it.
            d.line(p(sock_r + 1.0, mid), p(face - 3.0, mid), SYMBOL_W, Ink::Line, sock.is_empty());
            d.poly(&[p(face - 1.2, mid - 1.2), p(face - 2.4, mid - 1.2), p(face - 2.4, mid + 1.2), p(face - 1.2, mid + 1.2)], false, SYMBOL_W, Ink::Line, false);
            d.line(p(face - 0.4, mid), p(pin_l - 1.0, mid), SYMBOL_W, Ink::Line, side.is_empty());
            d.rect(p(face + 2.5, mid - 1.6), p(face + 9.5, mid + 1.6), 0.0, Ink::Paper, true);
            d.text(p(face + 6.0, mid), pin, SIZE, Anchor::Center, VAnchor::Middle, Ink::Text);
            d.text(p(sock_r, mid), &fit(sock, sock_chars), SIZE, Anchor::Right, VAnchor::Middle, Ink::Text);
            d.text(p(pin_l, mid), &fit(side, pin_chars), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
            d.text(p(pot_x, mid), &fit(pot, 10), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
            d.text(p(ft_l, mid), &fit(ft, ft_chars), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
            if !loc.is_empty() {
                d.text(p(loc_r, mid), loc, SIZE, Anchor::Right, VAnchor::Middle, Ink::CrossRef);
            }
            if let Some(Some((page, _))) = t.targets.get(i + k) {
                d.link(p(x0, mid - ROW / 2.0), p(x1, mid + ROW / 2.0), *page);
            }
        }
        y = h_bottom + 4.0;
        i += n;
    }
    footer(d, t, frame);
}

/// Rows of the PLC assignment (columns: card, address, type, function text, connected
/// to, location): every card a module with its channels; inputs come in from the
/// device on the left, outputs go out to the device on the right.
fn plc_diagram(d: &mut dyn Draw, t: &PageTable, frame: &PlotFrame) {
    let area = frame.area();
    let (x0, x1) = (area.min.x + 7.0, area.max.x - 10.0);
    let top = area.min.y;
    d.text(p(x0, top + 9.0), &t.title, 6.0, Anchor::Left, VAnchor::Middle, Ink::Text);
    let w = x1 - x0;
    let (in_r, mod_l) = (x0 + w * 0.30, x0 + w * 0.36);
    let mod_r = mod_l + 30.0;
    let (out_l, ft_l, loc_r) = (mod_r + 6.0, x0 + w * 0.66, x1);
    let mut y = top + 19.0;
    for (x, h, a) in [(in_r, tr("Inputs from"), Anchor::Right), ((mod_l + mod_r) / 2.0, tr("PLC card"), Anchor::Center), (out_l, tr("Outputs to"), Anchor::Left), (ft_l, tr("Function text"), Anchor::Left)] {
        d.text(p(x, y), h, 2.4, a, VAnchor::Middle, Ink::Text);
    }
    y += 4.0;
    d.line(p(x0, y), p(x1, y), 0.3, Ink::Frame, false);
    let side_chars = ((in_r - x0 - 2.0) / (SIZE * 0.6)) as usize;
    let out_chars = ((ft_l - out_l - 2.0) / (SIZE * 0.6)) as usize;
    let ft_chars = ((loc_r - ft_l - 16.0) / (SIZE * 0.6)) as usize;
    let mut i = 0;
    while i < t.rows.len() {
        let card = cell(&t.rows[i], 0).to_string();
        let n = t.rows[i..].iter().take_while(|r| cell(r, 0) == card).count();
        d.text(p(mod_l, y + 4.0), &card, 3.0, Anchor::Left, VAnchor::Middle, Ink::Text);
        let (m_top, m_bottom) = (y + 7.0, y + 7.0 + n as f32 * ROW);
        d.rect(p(mod_l, m_top), p(mod_r, m_bottom), SYMBOL_W * 2.0, Ink::Line, false);
        for (k, row) in t.rows[i..i + n].iter().enumerate() {
            let mid = m_top + (k as f32 + 0.5) * ROW;
            let (addr, kind, ft, to, loc) = (cell(row, 1), cell(row, 2), cell(row, 3), cell(row, 4), cell(row, 5));
            let input = !kind.to_ascii_uppercase().contains('O') && !kind.to_ascii_uppercase().starts_with('Q');
            d.text(p((mod_l + mod_r) / 2.0, mid), &format!("{addr}  {kind}"), SIZE, Anchor::Center, VAnchor::Middle, Ink::Text);
            let open = to.is_empty();
            if input {
                d.line(p(in_r + 1.0, mid), p(mod_l, mid), SYMBOL_W, Ink::Line, open);
                d.poly(&[p(mod_l - 1.8, mid - 0.9), p(mod_l, mid), p(mod_l - 1.8, mid + 0.9)], true, 0.0, Ink::Line, true);
                d.text(p(in_r, mid), &fit(to, side_chars), SIZE, Anchor::Right, VAnchor::Middle, Ink::Text);
            } else {
                d.line(p(mod_r, mid), p(out_l - 1.0, mid), SYMBOL_W, Ink::Line, open);
                d.poly(&[p(out_l - 2.8, mid - 0.9), p(out_l - 1.0, mid), p(out_l - 2.8, mid + 0.9)], true, 0.0, Ink::Line, true);
                d.text(p(out_l, mid), &fit(to, out_chars), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
            }
            d.text(p(ft_l, mid), &fit(ft, ft_chars), SIZE, Anchor::Left, VAnchor::Middle, Ink::Text);
            if !loc.is_empty() {
                d.text(p(loc_r, mid), loc, SIZE, Anchor::Right, VAnchor::Middle, Ink::CrossRef);
            }
            if let Some(Some((page, _))) = t.targets.get(i + k) {
                d.link(p(x0, mid - ROW / 2.0), p(x1, mid + ROW / 2.0), *page);
            }
        }
        y = m_bottom + 4.0;
        i += n;
    }
    footer(d, t, frame);
}

/// The note under a report page: empty, continued, or more rows.
fn footer(d: &mut dyn Draw, t: &PageTable, frame: &PlotFrame) {
    let area = frame.area();
    let note = if t.rows.is_empty() {
        Some(tr("(no entries)").to_string())
    } else if t.continued {
        Some(tr("Continued on the next page").to_string())
    } else if t.more > 0 {
        Some(tr_fmt!("… {} more rows: Page properties › Continue on following pages", t.more))
    } else {
        None
    };
    if let Some(n) = note {
        d.text(p(area.min.x + 7.0, area.max.y - 10.0), &n, 2.4, Anchor::Left, VAnchor::Middle, Ink::FrameText);
    }
}
