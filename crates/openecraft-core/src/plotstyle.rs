//! Plot style tables: colour-dependent (`.ctb`) and named (`.stb`) tables that change the
//! colour, screening and line weight of the printed lines, and the output mode colour,
//! grey or black and white. The tables of AutoCAD are zlib-compressed text (a header line,
//! then a body of `key=value` lines and `name{ … }` blocks); the reader follows the public
//! descriptions of that format. [`PlotDraw`] applies a table to any [`Draw`] back end, so
//! SVG and PDF show the same.

use crate::geom::P;
use crate::model::{Project, VAnchor};
use crate::render::{Draw, Ink, TextStyle};
use crate::symbols::Anchor;
use openecraft_i18n::tr;

/// How the printed lines are coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputMode {
    #[default]
    Colour,
    Grey,
    BlackWhite,
}

impl OutputMode {
    /// `colour`, `grey` or `bw` (also `black_white`, `monochrome`); empty = colour.
    pub fn parse(s: &str) -> Option<OutputMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "colour" | "color" => Some(OutputMode::Colour),
            "grey" | "gray" | "greyscale" | "grayscale" => Some(OutputMode::Grey),
            "bw" | "black_white" | "black-white" | "monochrome" => Some(OutputMode::BlackWhite),
            _ => None,
        }
    }
}

pub use crate::model::graphics::{PlotStyle, PlotTable};

/// Reads a `.ctb` or `.stb` file (compressed or plain text).
pub fn parse(bytes: &[u8]) -> Result<PlotTable, String> {
    let bad = || tr("Not a plot style table").to_string();
    let text = body(bytes).ok_or_else(bad)?;
    let table = parse_body(&text);
    if table.styles.is_empty() {
        return Err(bad());
    }
    Ok(table)
}

/// The text of the file: after the header line zlib data (found by its header bytes) or
/// plain text.
fn body(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(b"PIAFILEVERSION") {
        return None;
    }
    let first_line = bytes.iter().position(|&b| b == b'\n')?;
    let compressed = String::from_utf8_lossy(&bytes[..first_line]).to_ascii_lowercase().contains("compress");
    if !compressed {
        return Some(String::from_utf8_lossy(&bytes[first_line + 1..]).into_owned());
    }
    // shortcut: scans for the zlib header after the codec line instead of a fixed offset;
    // upgrade when a file defeats it.
    (first_line..bytes.len().saturating_sub(1))
        .filter(|&i| bytes[i] == 0x78 && matches!(bytes[i + 1], 0x01 | 0x5e | 0x9c | 0xda))
        .find_map(|i| miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&bytes[i..], 16 << 20).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn parse_body(text: &str) -> PlotTable {
    let mut path: Vec<String> = Vec::new();
    let mut styles: Vec<(usize, PlotStyle, Option<usize>)> = Vec::new();
    let mut weights: Vec<f32> = Vec::new();
    let mut color_dependent = false;
    for raw in text.lines() {
        let line = raw.trim_matches(|c: char| c.is_whitespace() || c == '\0');
        if line.is_empty() {
            continue;
        }
        if line == "}" {
            path.pop();
        } else if let Some(name) = line.strip_suffix('{') {
            let name = name.trim().to_string();
            if name == "aci_table" {
                color_dependent = true;
            }
            if path.len() == 1 && path[0] == "plot_style" {
                if let Ok(n) = name.parse() {
                    styles.push((n, PlotStyle { screen: 100, ..Default::default() }, None));
                }
            }
            path.push(name);
        } else if let Some((key, value)) = line.split_once('=') {
            let (key, value) = (key.trim(), value.trim().trim_matches('"'));
            match path.as_slice() {
                [t] if t == "lineweight_table" => {
                    if let (Ok(i), Ok(w)) = (key.parse::<usize>(), value.parse::<f32>()) {
                        if weights.len() <= i {
                            weights.resize(i + 1, 0.0);
                        }
                        weights[i] = w;
                    }
                }
                [t, _] if t == "plot_style" => {
                    let Some((_, s, w)) = styles.last_mut() else { continue };
                    match key {
                        "name" => s.name = value.to_string(),
                        "color" => s.color = color_of(value),
                        "screen" => s.screen = value.parse::<u8>().unwrap_or(100).min(100),
                        "lineweight" => *w = value.parse().ok(),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    styles.sort_by_key(|s| s.0);
    let styles = styles
        .into_iter()
        .map(|(_, mut s, w)| {
            // Weight 0 is "use the object's weight".
            s.weight = w.and_then(|i| weights.get(i).copied()).filter(|w| *w > 0.0);
            s
        })
        .collect();
    PlotTable { color_dependent, styles }
}

/// The colour a style stores (a signed 32 bit value): `0xC3FFFFFF` and -1 mean the colour of
/// the object, `0xC3` with a colour index is that index, anything else (`0xC2RRGGBB`,
/// `0xFF000000` of the monochrome tables) holds the colour in its low 24 bits.
fn color_of(value: &str) -> Option<[u8; 3]> {
    let v = value.parse::<i64>().ok()? as u32;
    match v {
        u32::MAX | 0xc3ff_ffff => None,
        v if v >> 24 == 0xc3 => Some(aci_rgb(v as u8)),
        v => Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]),
    }
}

pub use crate::graphics::{aci_of, aci_rgb};

/// The colour an ink is drawn in.
pub fn ink_rgb(ink: Ink) -> [u8; 3] {
    match ink {
        Ink::Frame | Ink::FrameText => [0x55; 3],
        Ink::CrossRef => [0x1a, 0x3d, 0x8f],
        Ink::Error => [0xcc, 0, 0],
        Ink::Plate => [0xf2; 3],
        Ink::Fill => [0xdc; 3],
        Ink::Color(c) => c,
        Ink::Paper => [255; 3],
        _ => [0; 3],
    }
}

fn luminance(c: [u8; 3]) -> f32 {
    0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32
}

/// Ink and line weight (mm, None = the object's) of an element under a style and a mode.
pub fn plot_ink(style: Option<&PlotStyle>, mode: OutputMode, ink: Ink) -> (Ink, Option<f32>) {
    if ink == Ink::Paper {
        return (ink, None);
    }
    let fill = matches!(ink, Ink::Plate | Ink::Fill);
    let mut rgb = ink_rgb(ink);
    let mut weight = None;
    if let Some(s) = style {
        rgb = s.color.unwrap_or(rgb);
        weight = s.weight;
        if s.screen < 100 {
            let k = s.screen as f32 / 100.0;
            rgb = rgb.map(|c| (255.0 - (255.0 - c as f32) * k).round() as u8);
        }
    }
    let rgb = match mode {
        OutputMode::Colour => rgb,
        OutputMode::Grey => [luminance(rgb).round() as u8; 3],
        OutputMode::BlackWhite if fill => [255; 3],
        OutputMode::BlackWhite => [0; 3],
    };
    // Inks nothing changes keep their name.
    let same = style.is_none() && mode == OutputMode::Colour;
    (if same { ink } else { Ink::Color(rgb) }, weight)
}

/// Applies the plot style table of a project and an output mode to what a back end draws.
pub struct PlotDraw<'a> {
    inner: &'a mut dyn Draw,
    prj: &'a Project,
    mode: OutputMode,
    layer_style: Option<&'a PlotStyle>,
}

impl<'a> PlotDraw<'a> {
    pub fn new(inner: &'a mut dyn Draw, prj: &'a Project, mode: OutputMode) -> PlotDraw<'a> {
        PlotDraw { inner, prj, mode, layer_style: None }
    }

    /// Whether drawing through a `PlotDraw` changes anything.
    pub fn needed(prj: &Project, mode: OutputMode) -> bool {
        prj.library_plot_table().is_some() || mode != OutputMode::Colour
    }

    fn map(&mut self, ink: Ink, width: f32) -> (Ink, f32) {
        let prj = self.prj;
        let style = match prj.library_plot_table() {
            // Light fills stay with the output mode: a table must not turn them into ink.
            _ if matches!(ink, Ink::Paper | Ink::Plate | Ink::Fill) => None,
            Some(t) if t.color_dependent => t.styles.get(aci_of(ink_rgb(ink)) as usize - 1),
            Some(_) => self.layer_style,
            None => None,
        };
        let (out, weight) = plot_ink(style, self.mode, ink);
        // The group (PDF layer) stays that of the original ink.
        self.inner.group(ink);
        (out, if width > 0.0 { weight.unwrap_or(width) } else { width })
    }
}

impl Draw for PlotDraw<'_> {
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        let (ink, width) = self.map(ink, width);
        self.inner.line(a, b, width, ink, dashed);
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        let (ink, width) = self.map(ink, width);
        self.inner.poly(pts, closed, width, ink, fill);
    }
    fn fan(&mut self, c: P, pts: &[P], ink: Ink) {
        let (ink, _) = self.map(ink, 0.0);
        self.inner.fan(c, pts, ink);
    }
    fn curve(&mut self, pieces: &[crate::geom::Cubic], closed: bool, width: f32, ink: Ink, fill: bool) {
        let (ink, width) = self.map(ink, width);
        self.inner.curve(pieces, closed, width, ink, fill);
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        let (ink, width) = self.map(ink, width);
        self.inner.circle(c, r, width, ink, fill);
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        let (ink, _) = self.map(ink, 0.0);
        self.inner.text(pos, text, size, h, v, ink);
    }
    fn styled_text(&mut self, pos: P, text: &str, style: &TextStyle, ink: Ink) {
        let (ink, _) = self.map(ink, 0.0);
        self.inner.styled_text(pos, text, style, ink);
    }
    fn link(&mut self, min: P, max: P, page: usize) {
        self.inner.link(min, max, page);
    }
    fn link_at(&mut self, min: P, max: P, page: usize, at: P) {
        self.inner.link_at(min, max, page, at);
    }
    fn measure(&self, part: &str, text: &str, size: f32) -> f32 {
        self.inner.measure(part, text, size)
    }
    fn link_url(&mut self, min: P, max: P, url: &str) {
        self.inner.link_url(min, max, url);
    }
    fn image(&mut self, img: &crate::model::ImageItem) {
        self.inner.image(img);
    }
    fn image_quad(&mut self, img: &crate::model::ImageItem, corners: &[P; 4]) {
        self.inner.image_quad(img, corners);
    }
    fn layer(&mut self, name: Option<&str>) {
        let prj = self.prj;
        self.layer_style = name.and_then(|n| {
            let plot = &crate::graphics::layer(prj, n)?.plot_style;
            let plot = if plot.is_empty() { "Normal" } else { plot };
            prj.library_plot_table()?.styles.iter().find(|s| s.name.eq_ignore_ascii_case(plot))
        });
        self.inner.layer(name);
    }
    fn item(&mut self, id: Option<u64>) {
        self.inner.item(id);
    }
    fn begin_symbol(&mut self, def: &crate::symbols::SymbolDef, s: &crate::model::SymbolInst) {
        self.inner.begin_symbol(def, s);
    }
    fn end_symbol(&mut self) {
        self.inner.end_symbol();
    }
    fn detail(&mut self, size: Option<f32>) {
        self.inner.detail(size);
    }
}

#[cfg(test)]
mod tests;
