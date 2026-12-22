//! What the items of a page draw, as far as reading it goes ([`drawn`]): every text with
//! the box its letters cover and the item it belongs to, and every line; and where a text
//! of one item overlaps a text of another or lies on a line of another ([`findings`]), or is
//! too small or not in the drawing area ([`faults`]), for the check `readability`. Sizes are
//! heights of the capitals (ISO 3098), whatever the basis of the project's sizes. The page
//! is drawn through [`draw_sheet`], the path of the canvas and the exports, so what is
//! checked is what is printed.

use super::*;
use crate::netlist::Netlist;
use rstar::{RTree, RTreeObject, AABB};

/// How deep two boxes, or a box and a line, have to overlap to count (mm): letters that
/// only touch are still read.
const TOUCH: f32 = 0.1;
/// How far a size may be below the limit and still count as equal (mm): sizes are scaled.
const SIZE_STEP: f32 = 0.01;
/// Corners of the polygon a circle is checked as.
const CIRCLE_STEPS: usize = 16;

/// Width of a line of a text as the PDF export draws it: a mono text in Courier, whose letters
/// are 0.6 of its em wide, the em that makes its capitals the size high.
fn line_width(line: &str, style: &TextStyle) -> f32 {
    use crate::text_height::{em, COURIER_CAP};
    match style.font {
        crate::model::PropFont::Mono => line.chars().count() as f32 * 0.6 * em(style.size, COURIER_CAP),
        crate::model::PropFont::Default => text::drawn_width(line, style.size, style.bold),
    }
}

/// The corners of a text as the exports draw it (top left, top right, bottom right, bottom
/// left as it reads): as wide as the PDF export draws it, from the height of its capitals down
/// to its descenders, slanted letters leaning out to the right, turned with it. What a frame
/// around the text must enclose.
pub fn text_corners(pos: P, shown: &str, style: &TextStyle) -> [P; 4] {
    let s = style.size;
    let w = shown.lines().map(|l| line_width(l, style)).fold(0.0, f32::max) * style.width;
    let x = match style.h {
        Anchor::Left => 0.0,
        Anchor::Center => -w / 2.0,
        Anchor::Right => -w,
    };
    let base = s * baseline(style.v);
    let lean = if style.italic { s * 0.25 } else { 0.0 };
    let r = R::from_points(p(x, base - s * CAP_HEIGHT), p(x + w + lean, base + s * 0.25));
    [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)].map(|q| pos + text::rotate(q, style.angle))
}

/// The point of the baseline of a text at `pos` that belongs to its anchor: its start, middle
/// or end as it is aligned. Unlike the frame it does not depend on the letters.
pub fn baseline_point(pos: P, style: &TextStyle) -> P {
    pos + text::rotate(p(0.0, style.size * baseline(style.v)), style.angle)
}

/// The baseline of a text at `pos`: its [`baseline_point`] and its angle.
pub fn baseline_of(pos: P, style: &TextStyle) -> (P, f32) {
    (baseline_point(pos, style), style.angle)
}

/// The texts `draw` draws: the corners of each ([`text_corners`]), its angle and its
/// [`baseline_point`].
fn drawn_texts(draw: impl FnOnce(&mut dyn Draw)) -> Vec<([P; 4], f32, P)> {
    #[derive(Default)]
    struct Corners(Vec<([P; 4], f32, P)>);
    impl Draw for Corners {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
            self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
        }
        fn styled_text(&mut self, pos: P, shown: &str, style: &TextStyle, _: Ink) {
            if !shown.trim().is_empty() && style.size > 0.0 {
                self.0.push((text_corners(pos, shown, style), style.angle, baseline_point(pos, style)));
            }
        }
    }
    let mut c = Corners::default();
    draw(&mut c);
    c.0
}

/// The baseline ([`baseline_of`]) of the first text `draw` draws; None when it draws no text.
pub fn first_baseline(draw: impl FnOnce(&mut dyn Draw)) -> Option<(P, f32)> {
    drawn_texts(draw).first().map(|t| (t.2, t.1))
}

/// The frame around every text `draw` draws, each measured as [`text_corners`] does, turned
/// as the first one is; None when it draws no text.
pub fn drawn_frame(draw: impl FnOnce(&mut dyn Draw)) -> Option<[P; 4]> {
    let texts = drawn_texts(draw);
    let (first, angle, _) = *texts.first()?;
    let o = first[0];
    let mut r = R::nothing();
    for q in texts.iter().flat_map(|(cs, ..)| cs) {
        r.extend(text::rotate(*q - o, -angle));
    }
    Some([r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)].map(|q| o + text::rotate(q, angle)))
}

/// The frame of a text at `pos` that shows nothing: three letters wide, as high as a line, so
/// that it can be picked.
pub fn empty_frame(pos: P, style: &TextStyle) -> [P; 4] {
    let (s, w) = (style.size, style.size * text::LETTER * 3.0);
    let x = match style.h {
        Anchor::Left => 0.0,
        Anchor::Center => -w / 2.0,
        Anchor::Right => -w,
    };
    let base = s * baseline(style.v);
    let r = R::from_points(p(x, base - s * CAP_HEIGHT), p(x + w, base + s * 0.25));
    [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)].map(|q| pos + text::rotate(q, style.angle))
}

/// A text as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnText {
    /// The item of the page it belongs to (a placed symbol, a wire, a free text, …).
    pub owner: u64,
    /// The owner is a placed symbol.
    pub symbol: bool,
    /// Part of the graphics of the symbol (a qualifier, IEC 60617), not a text it shows: held
    /// to the least height only.
    pub graphic: bool,
    pub text: String,
    /// The anchor point and the turn of the text (degrees, counter-clockwise).
    pub at: P,
    pub angle: f32,
    /// The height of its capitals, mm on paper.
    pub size: f32,
    /// The box of the letters around `at` before the turn: from the baseline up to the
    /// height of the capitals (descenders left out, so a wire number just above its wire is
    /// clear), as wide as the PDF export draws it.
    pub local: R,
}

impl DrawnText {
    /// The corners of the box on the page.
    pub fn corners(&self) -> [P; 4] {
        self.local.corners().map(|q| self.at + text::rotate(q, self.angle))
    }

    fn bounds(&self) -> R {
        let mut r = R::nothing();
        self.corners().into_iter().for_each(|q| r.extend(q));
        r
    }

    /// A point of the page in the frame of the text (its anchor at the origin, not turned).
    fn local_point(&self, q: P) -> P {
        text::rotate(q - self.at, -self.angle)
    }

    /// The box of `other`, grown by `by`, in the frame of this text.
    fn local_bounds(&self, other: &DrawnText, by: f32) -> R {
        let mut r = R::nothing();
        for q in other.local.expand(by).corners() {
            r.extend(self.local_point(other.at + text::rotate(q, other.angle)));
        }
        r
    }

    /// Do the letters of the two texts overlap?
    pub fn overlaps(&self, other: &DrawnText) -> bool {
        self.meets(other, -TOUCH / 2.0)
    }

    /// Are the letters of the two texts closer than `clearance`?
    pub fn closer_than(&self, other: &DrawnText, clearance: f32) -> bool {
        self.meets(other, clearance / 2.0)
    }

    /// Do the boxes of the two texts, both grown by `by`, overlap? Two boxes overlap when
    /// they do in the directions of both (separating axes).
    fn meets(&self, other: &DrawnText, by: f32) -> bool {
        let inside = |a: &DrawnText, b: &DrawnText| {
            let r = a.local.expand(by);
            r.is_valid() && r.overlaps(&a.local_bounds(b, by))
        };
        inside(self, other) && inside(other, self)
    }

    /// Does the line `a`-`b` run through the letters?
    pub fn crossed_by(&self, a: P, b: P) -> bool {
        let r = self.local.expand(-TOUCH);
        r.is_valid() && r.crosses(self.local_point(a), self.local_point(b))
    }
}

/// A line as drawn (also the edges of polygons and circles).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnLine {
    pub owner: u64,
    pub symbol: bool,
    pub a: P,
    pub b: P,
}

/// What the items of a page draw, in the order they are drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub texts: Vec<DrawnText>,
    pub lines: Vec<DrawnLine>,
}

/// A [`Draw`] that keeps the texts and lines of the items of a page.
#[derive(Default)]
struct Recorder {
    drawn: Drawn,
    item: Option<u64>,
    symbol: Option<u64>,
    graphic: bool,
}

impl Recorder {
    fn owner(&self) -> Option<(u64, bool)> {
        self.symbol.map(|s| (s, true)).or(self.item.map(|i| (i, false)))
    }

    /// Lines in these inks are not read: backgrounds of texts, previews, connection points shown on screen.
    fn kept(ink: Ink) -> bool {
        !matches!(ink, Ink::Paper | Ink::Ghost | Ink::Pin)
    }

    fn edge(&mut self, a: P, b: P, ink: Ink) {
        if let (Some((owner, symbol)), true) = (self.owner(), Self::kept(ink)) {
            self.drawn.lines.push(DrawnLine { owner, symbol, a, b });
        }
    }
}

impl Draw for Recorder {
    fn line(&mut self, a: P, b: P, _: f32, ink: Ink, _: bool) {
        self.edge(a, b, ink);
    }

    fn poly(&mut self, pts: &[P], closed: bool, _: f32, ink: Ink, _: bool) {
        for w in pts.windows(2) {
            self.edge(w[0], w[1], ink);
        }
        if let (true, [first, .., last]) = (closed, pts) {
            self.edge(*last, *first, ink);
        }
    }

    fn circle(&mut self, c: P, r: f32, _: f32, ink: Ink, _: bool) {
        let at = |i: usize| {
            let a = i as f32 * std::f32::consts::TAU / CIRCLE_STEPS as f32;
            c + p(a.cos(), a.sin()) * r
        };
        for i in 0..CIRCLE_STEPS {
            self.edge(at(i), at(i + 1), ink);
        }
    }

    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
    }

    fn styled_text(&mut self, pos: P, shown: &str, style: &TextStyle, ink: Ink) {
        let Some((owner, symbol)) = self.owner() else { return };
        if !Self::kept(ink) || shown.trim().is_empty() || style.size <= 0.0 {
            return;
        }
        let s = style.size;
        let w = shown.lines().map(|l| line_width(l, style)).fold(0.0, f32::max) * style.width;
        let x = match style.h {
            Anchor::Left => 0.0,
            Anchor::Center => -w / 2.0,
            Anchor::Right => -w,
        };
        // The baseline as the PDF and SVG exports place it.
        let base = s * baseline(style.v);
        let local = R::from_points(p(x, base - s * CAP_HEIGHT), p(x + w, base));
        let graphic = symbol && self.graphic;
        self.drawn.texts.push(DrawnText { owner, symbol, graphic, text: shown.to_string(), at: pos, angle: style.angle, size: s, local });
    }

    fn image(&mut self, _: &ImageItem) {}

    fn image_quad(&mut self, _: &ImageItem, _: &[P; 4]) {}

    fn begin_symbol(&mut self, _: &SymbolDef, s: &SymbolInst) {
        self.symbol = Some(s.id);
    }

    fn end_symbol(&mut self) {
        self.symbol = None;
    }

    fn item(&mut self, id: Option<u64>) {
        self.item = id;
    }

    fn graphic(&mut self, on: bool) {
        self.graphic = on;
    }
}

/// What the items of page `page_i` draw as printed: without the frame, the revision marks,
/// the reference drawings, the drawing (pictures, shapes, dimensions: graphics, which no check
/// reads, so that a page on disk loads none) and what the kind of the page generates (reports,
/// mounting layouts), with the layers that are printed.
pub fn drawn(prj: &Project, idx: &Index, nets: &Netlist, open: &Netlist, page_i: usize) -> Drawn {
    let labels = core_labels_with_index(prj, idx, page_i);
    let opts = Opts { hide_frame: true, hide_ref_drawings: true, hide_revision_marks: true, plain_wires: true, hide_drawing: true, ..Default::default() };
    let mut rec = Recorder::default();
    draw_sheet(&mut rec, prj, idx, (nets, open), page_i, &opts, &labels);
    rec.drawn
}

/// What a text of an item runs into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    /// A text of another item (`Finding::other_text`).
    Text,
    /// A wire or a line of another item that is not a symbol (shapes, junctions, cable
    /// definitions, …).
    Line,
    /// The graphics of another placed symbol.
    Symbol,
    /// The space around a text of another item (`Finding::other_text`), which it does not
    /// overlap.
    Near,
}

/// A text of `item` that runs into `other`; one per pair of items and kind of clash. An item
/// is its id with whether it is a placed symbol, as [`DrawnText`] has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub clash: Clash,
    pub item: (u64, bool),
    pub other: (u64, bool),
    /// The text of `item` (index into [`Drawn::texts`]).
    pub text: usize,
    /// The text of `other` it overlaps or is too close to ([`Clash::Text`], [`Clash::Near`]).
    pub other_text: Option<usize>,
}

struct Boxed {
    i: usize,
    r: R,
}

impl RTreeObject for Boxed {
    type Envelope = AABB<[f32; 2]>;
    fn envelope(&self) -> Self::Envelope {
        AABB::from_corners([self.r.min.x, self.r.min.y], [self.r.max.x, self.r.max.y])
    }
}

/// Where a text of one item overlaps a text of another or lies on a line of another. The
/// texts and lines of one item never count against each other: a symbol draws its texts on
/// and beside its own graphics by design (connection point designations at their pins, the
/// texts of a black box inside it). The text drawn later is the one found (it lies on top).
/// Texts of two items that do not overlap but are closer than `clearance` (mm, 0: none) are
/// found too, unless other texts of the two overlap.
pub fn findings(drawn: &Drawn, clearance: f32) -> Vec<Finding> {
    let texts = &drawn.texts;
    let tree = RTree::bulk_load(texts.iter().enumerate().map(|(i, t)| Boxed { i, r: t.bounds() }).collect());
    let near = |r: R| -> Vec<usize> {
        let mut v: Vec<usize> = tree.locate_in_envelope_intersecting(&Boxed { i: 0, r }.envelope()).map(|b| b.i).collect();
        v.sort_unstable();
        v
    };
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    for (j, b) in texts.iter().enumerate() {
        for i in near(b.bounds()).into_iter().take_while(|i| *i < j) {
            let a = &texts[i];
            let (ka, kb) = ((a.owner, a.symbol), (b.owner, b.symbol));
            if ka != kb && b.overlaps(a) && seen.insert((Clash::Text as u8, ka.min(kb), ka.max(kb))) {
                found.push(Finding { clash: Clash::Text, item: kb, other: ka, text: j, other_text: Some(i) });
            }
        }
    }
    if clearance > 0.0 {
        for (j, b) in texts.iter().enumerate() {
            for i in near(b.bounds().expand(clearance)).into_iter().take_while(|i| *i < j) {
                let a = &texts[i];
                let (ka, kb) = ((a.owner, a.symbol), (b.owner, b.symbol));
                let pair = (ka.min(kb), ka.max(kb));
                if ka != kb && !seen.contains(&(Clash::Text as u8, pair.0, pair.1)) && b.closer_than(a, clearance) && seen.insert((Clash::Near as u8, pair.0, pair.1)) {
                    found.push(Finding { clash: Clash::Near, item: kb, other: ka, text: j, other_text: Some(i) });
                }
            }
        }
    }
    for l in &drawn.lines {
        let clash = if l.symbol { Clash::Symbol } else { Clash::Line };
        for i in near(R::from_points(l.a, l.b)) {
            let t = &texts[i];
            let (kt, kl) = ((t.owner, t.symbol), (l.owner, l.symbol));
            if kt != kl && t.crossed_by(l.a, l.b) && seen.insert((clash as u8, kt, kl)) {
                found.push(Finding { clash, item: kt, other: kl, text: i, other_text: None });
            }
        }
    }
    found
}

/// Where the texts of the items of a page belong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// The drawing area.
    pub area: R,
    /// The area of the title block, if the page has one.
    pub title_block: Option<R>,
}

/// The drawing area and the title block of page `page_i` as its plot frame draws them: inside
/// the border and the column and row strips (only the kinds of pages that show them), above
/// the title block (a page whose title block form is empty has none). A frame with a drawing
/// of its own says nothing about where its title block is: the area is all inside its
/// margins. A hidden frame leaves the whole sheet.
pub fn sheet(prj: &Project, page_i: usize) -> Sheet {
    let f = crate::frame::of_page(prj, page_i);
    let b = f.border();
    if !f.visible {
        return Sheet { area: R::from_points(p(0.0, 0.0), p(f.width(), f.height())), title_block: None };
    }
    if !f.artwork.is_empty() {
        return Sheet { area: b, title_block: None };
    }
    let strips = f.strips && crate::frame::has_strips(prj.pages[page_i].kind);
    let top = f.title_origin();
    let mut area = if strips { f.area() } else { R { min: b.min, max: p(b.max.x, top.y) } };
    if !crate::forms::title_block(prj, page_i).items.is_empty() {
        // The forms are as wide as their scale makes them, also on a wider sheet.
        let block = R { min: top, max: p(top.x + crate::frame::TITLE_W * f.title_scale(), b.max.y) };
        return Sheet { area, title_block: Some(block) };
    }
    if !(strips && f.bottom_strip) {
        area.max.y = b.max.y;
    }
    Sheet { area, title_block: None }
}

/// What is wrong with a text on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    /// It runs into the title block.
    TitleBlock,
    /// It leaves the drawing area.
    Outside,
    /// It is smaller than the minimum (a warning).
    Small,
    /// It is smaller than the least height (an error).
    BelowFloor,
}

/// A text of `item` that is too small or not in the drawing area; one per item and kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: FaultKind,
    pub item: (u64, bool),
    /// Index into [`Drawn::texts`].
    pub text: usize,
}

/// The texts that run into the title block or leave the drawing area of `sheet`, and of every
/// item with texts too small its worst one: below `floor` (mm, any text) a
/// [`FaultKind::BelowFloor`], else below `min_height` (mm, not the graphics of a symbol) a
/// [`FaultKind::Small`]; 0 leaves the limit out. A text gets one of them at most. The texts of
/// the plot frame and the title block are not among those [`drawn`] gives.
pub fn faults(drawn: &Drawn, sheet: &Sheet, min_height: f32, floor: f32) -> Vec<Fault> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    // Of every item the text that is too small: under the floor first, then the smallest.
    let mut small: BTreeMap<(u64, bool), (FaultKind, usize)> = BTreeMap::new();
    let below = |t: &DrawnText, limit: f32| t.size < limit - SIZE_STEP;
    for (i, t) in drawn.texts.iter().enumerate() {
        let (item, r) = ((t.owner, t.symbol), t.bounds());
        let kind = if sheet.title_block.is_some_and(|b| b.expand(-TOUCH).overlaps(&r)) {
            Some(FaultKind::TitleBlock)
        } else {
            (!sheet.area.expand(TOUCH).contains_rect(&r)).then_some(FaultKind::Outside)
        };
        if let Some(kind) = kind.filter(|k| seen.insert((*k as u8, item))) {
            found.push(Fault { kind, item, text: i });
        }
        let kind = if below(t, floor) {
            FaultKind::BelowFloor
        } else if !t.graphic && below(t, min_height) {
            FaultKind::Small
        } else {
            continue;
        };
        let worse = |(k, s): &(FaultKind, usize)| (kind == FaultKind::BelowFloor && *k != FaultKind::BelowFloor) || (kind == *k && t.size < drawn.texts[*s].size);
        if small.get(&item).is_none_or(worse) {
            small.insert(item, (kind, i));
        }
    }
    found.extend(small.into_iter().map(|(item, (kind, text))| Fault { kind, item, text }));
    found
}

#[cfg(test)]
mod tests;
