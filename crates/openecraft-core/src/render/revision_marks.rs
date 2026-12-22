//! The revision marks of a page drawn by the rules of the project's revision style (roadmap
//! 3.19): the items changed since the last revision in the colour, line type and line weight of
//! their mark ([`Restyled`]), and the revision marker beside them in the colour and on the layer
//! of their mark ([`draw_markers`]), the items deleted since then where they were and the clouds
//! around changed items ([`draw_deleted_and_clouds`]) and the marker of a changed page. The
//! built-in style only puts the marker, so a project that chooses no style draws what it drew
//! before styles.

use super::{patterned, Anchor, Draw, Ink, Opts, TextStyle, VAnchor};
use crate::analysis::Analysis;
use crate::geom::{cubic_points, p, Cubic, P, R};
use crate::index::Index;
use crate::model::graphics::LineTypeDef;
use crate::model::revision_style::{Change, Deleted, Mark, MarkerLook, Object, PageMarker, RevisionStyle};
use crate::model::{ImageItem, Project, SymbolInst};
use crate::symbols::SymbolDef;
use crate::revision::{self, ChangeKind};
use std::collections::HashMap;

/// The kind of change and the kind of object of a change of the comparison.
pub fn classify(c: &revision::Change) -> (Change, Object) {
    let object = match c.what {
        "Page" => return (Change::Page, Object::Page),
        "Symbol" | "Cable definition" => Object::Symbol,
        // The number of a wire has the ID of its wire and is drawn with it.
        "Wire" | "Wire number" | "Connection definition point" | "T-junction" => Object::Wire,
        "Text" => Object::Text,
        _ => Object::Graphic,
    };
    let change = match c.kind {
        ChangeKind::Added => Change::Added,
        ChangeKind::Removed => Change::Deleted,
        // Only the position changed: a move.
        ChangeKind::Modified if !c.details.is_empty() && c.details.iter().all(|d| d.field == "Position") => Change::Moved,
        ChangeKind::Modified => Change::Changed,
    };
    (change, object)
}

/// What a changed item is drawn with: the mark of its kind of object, and for a symbol that of
/// its property texts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemMark {
    pub item: Mark,
    pub texts: Mark,
}

impl ItemMark {
    fn changes_drawing(&self) -> bool {
        [&self.item, &self.texts].iter().any(|m| m.color.is_some() || m.line_type.is_some() || m.line_weight.is_some() || m.layer.is_some())
    }
}

/// The marks of the items of page `page_i` changed since the last revision that change how they
/// are drawn, by item id; none when there is no such item (the built-in style marks none).
pub fn item_marks(style: &RevisionStyle, an: &Analysis, page_i: usize) -> HashMap<u64, ItemMark> {
    let mut out = HashMap::new();
    let Some(pc) = an.changes.iter().find(|c| c.page == Some(page_i)) else { return out };
    for c in pc.changes.iter().filter(|c| c.kind != ChangeKind::Removed) {
        let (change, object) = classify(c);
        if object == Object::Page {
            continue;
        }
        let mark = ItemMark { item: style.mark(change, object), texts: if object == Object::Symbol { style.mark(change, Object::PropertyText) } else { Mark::default() } };
        if mark.changes_drawing() {
            out.insert(c.id, mark);
        }
    }
    out
}

/// Triangle with the upcoming revision index beside every item changed since the last revision
/// (at the title block for changed page properties and new pages) whose mark has the marker, in
/// the colour of the mark (none: the highlight) and on its layer; the project's [`MarkerLook`]
/// hides them or gives them its colour and size.
pub fn draw_markers(d: &mut dyn Draw, prj: &Project, an: &Analysis, page_i: usize) {
    let look = &prj.revision_marking.marker;
    if look.hidden {
        return;
    }
    let Some(pc) = an.changes.iter().find(|c| c.page == Some(page_i)) else { return };
    let style = prj.revision_style();
    let k = look.height() / MarkerLook::SIZE;
    let name = crate::revision::next_name(prj);
    let mut done: Vec<(i64, i64)> = Vec::new();
    for c in &pc.changes {
        let (change, object) = classify(c);
        let mark = style.mark(change, object);
        if mark.marker != Some(true) {
            continue;
        }
        let at = if object == Object::Page { p(203.0, 262.0) } else { c.pos + p(3.5, -3.5) * k.max(1.0) };
        // One mark per spot (e.g. a moved wire split into several).
        if done.contains(&at.key()) {
            continue;
        }
        done.push(at.key());
        marker(d, at, &name, &mark, look);
    }
    if style.page_marker != PageMarker::None && !pc.changes.is_empty() {
        let at = match style.page_marker {
            PageMarker::Margin => p(crate::frame::of_page(prj, page_i).size().0 - 8.0, 6.0),
            _ => p(203.0, 262.0),
        };
        if !done.contains(&at.key()) {
            let mark = style.mark(Change::Page, Object::Page);
            marker(d, at, &name, &mark, look);
        }
    }
}

/// The triangle with the revision name `name` at `at`, in the colour and on the layer of `mark`,
/// the colour and the size of the project's `look` over them.
fn marker(d: &mut dyn Draw, at: P, name: &str, mark: &Mark, look: &MarkerLook) {
    let ink = look.color.or(mark.color).map_or(Ink::Highlight, Ink::Color);
    let k = look.height() / MarkerLook::SIZE;
    if let Some(layer) = &mark.layer {
        d.layer(Some(layer));
    }
    d.poly(&[at + p(0.0, -2.4) * k, at + p(2.2, 1.4) * k, at + p(-2.2, 1.4) * k], true, 0.2, ink, false);
    d.text(at + p(0.0, 0.3) * k, name, 1.5 * k, Anchor::Center, VAnchor::Middle, ink);
    if mark.layer.is_some() {
        d.layer(None);
    }
}

/// How far a cloud stands off the item it encloses (mm).
const CLOUD_GAP: f32 = 1.5;

/// The items of page `page_i` deleted since the last revision drawn where they were, as the style's
/// [`Deleted`] says, from the page of the revision; and a cloud around every changed or deleted item
/// whose mark has one. Drawn as marks only: the deleted items are no items of the drawing (no
/// [`Draw::item`], no symbol blocks), so neither selection nor an export as data finds them.
pub fn draw_deleted_and_clouds(d: &mut dyn Draw, prj: &Project, idx: &Index, an: &Analysis, page_i: usize, opts: &Opts) {
    let Some(pc) = an.changes.iter().find(|c| c.page == Some(page_i)) else { return };
    let style = prj.revision_style();
    // Deleted items by id with their mark, and the items with a cloud (deleted ones apart).
    let mut deleted: HashMap<u64, Mark> = HashMap::new();
    let (mut clouds, mut deleted_clouds): (HashMap<u64, Mark>, HashMap<u64, Mark>) = Default::default();
    for c in &pc.changes {
        let (change, object) = classify(c);
        if object == Object::Page {
            continue;
        }
        let mark = style.mark(change, object);
        let removed = c.kind == ChangeKind::Removed;
        if mark.cloud == Some(true) {
            if removed { &mut deleted_clouds } else { &mut clouds }.insert(c.id, mark.clone());
        }
        if removed && style.deleted != Deleted::Hidden && style.rules.contains_key(&Change::Deleted) {
            deleted.insert(c.id, mark);
        }
    }
    if deleted.is_empty() && deleted_clouds.is_empty() && clouds.is_empty() {
        return;
    }
    // Marks, not items of the drawing.
    d.item(None);
    if !deleted.is_empty() || !deleted_clouds.is_empty() {
        let page_id = prj.pages[page_i].id;
        if let Some(old) = revision::marked_index(prj).map(|i| &prj.revisions[i]).and_then(|r| r.pages.0.iter().find(|pg| pg.id == page_id)) {
            // The page of the revision alone, without the device index (cross references) and the
            // connections of today's pages: their page numbers are not those of `was`.
            let mut was = prj.without_pages();
            was.pages.push(old.clone());
            let mut ids: HashMap<u64, Mark> = deleted_clouds.clone();
            ids.extend(deleted.iter().map(|(id, m)| (*id, m.clone())));
            let mut pick = Pick::new(Some(d), &ids, style.deleted, &deleted);
            let none = crate::netlist::Netlist::default();
            let alone = Opts { hide_cross_references: true, ..plain(opts) };
            draw_sheet(&mut pick, &was, &Index::default(), (&none, &none), 0, &alone);
            let bounds = pick.finish();
            if style.deleted == Deleted::StruckThrough {
                for (id, mark) in &deleted {
                    if let Some(r) = bounds.get(id) {
                        let ink = mark.color.map_or(Ink::Ghost, Ink::Color);
                        on_layer(d, mark, |d| d.line(p(r.min.x, r.max.y), p(r.max.x, r.min.y), mark.line_weight.unwrap_or(0.35), ink, false));
                    }
                }
            }
            draw_clouds(d, &deleted_clouds, &bounds);
        }
    }
    if !clouds.is_empty() {
        let mut pick = Pick::new(None, &clouds, Deleted::Hidden, &clouds);
        draw_sheet(&mut pick, prj, idx, (&an.netlist, &an.open), page_i, &plain(opts));
        let bounds = pick.finish();
        draw_clouds(d, &clouds, &bounds);
    }
}

/// `opts` without the marks of the comparison, the selection and the highlights of the editor.
fn plain(opts: &Opts) -> Opts {
    Opts { screen: opts.screen, hide_drawing: opts.hide_drawing, ..Opts::default() }
}

/// The sheet of page `page_i` of `prj` drawn with the connections `nets` (all, open) as `opts` say.
fn draw_sheet(d: &mut dyn Draw, prj: &Project, idx: &Index, nets: (&crate::netlist::Netlist, &crate::netlist::Netlist), page_i: usize, opts: &Opts) {
    prj.pages[page_i].with_graphics(|g| super::draw_sheet_drawn(d, prj, idx, nets, page_i, opts, &[], (!opts.hide_drawing).then_some(g)));
}

fn draw_clouds(d: &mut dyn Draw, marks: &HashMap<u64, Mark>, bounds: &HashMap<u64, R>) {
    // In the order of the ids, so that the drawing is the same each time.
    let mut ids: Vec<&u64> = marks.keys().collect();
    ids.sort();
    for id in ids {
        let (Some(r), mark) = (bounds.get(id), &marks[id]) else { continue };
        let r = R { min: r.min - p(CLOUD_GAP, CLOUD_GAP), max: r.max + p(CLOUD_GAP, CLOUD_GAP) };
        let ink = mark.color.map_or(Ink::Highlight, Ink::Color);
        on_layer(d, mark, |d| crate::review::cloud(d, r, mark.line_weight.unwrap_or(0.35), ink));
    }
}

fn on_layer(d: &mut dyn Draw, mark: &Mark, f: impl FnOnce(&mut dyn Draw)) {
    if let Some(layer) = &mark.layer {
        d.layer(Some(layer));
    }
    f(d);
    if mark.layer.is_some() {
        d.layer(None);
    }
}

/// Takes the bounds of the items of `ids` from a drawing and draws those of `drawn` through
/// `inner` as deleted items: in the colour of their mark (none: the ghost ink), dashed for an
/// outline, on the layer of their mark; texts and graphics, not items (no [`Draw::item`], no
/// symbols, fields or links).
struct Pick<'a, 'd> {
    inner: Option<&'a mut (dyn Draw + 'd)>,
    ids: &'a HashMap<u64, Mark>,
    how: Deleted,
    drawn: &'a HashMap<u64, Mark>,
    item: Option<u64>,
    symbol: Option<u64>,
    bounds: HashMap<u64, R>,
    layer: Option<String>,
}

impl<'a, 'd> Pick<'a, 'd> {
    fn new(inner: Option<&'a mut (dyn Draw + 'd)>, ids: &'a HashMap<u64, Mark>, how: Deleted, drawn: &'a HashMap<u64, Mark>) -> Pick<'a, 'd> {
        Pick { inner, ids, how, drawn, item: None, symbol: None, bounds: HashMap::new(), layer: None }
    }

    /// The bounds of the items, `inner` back on the layer of the drawing.
    fn finish(mut self) -> HashMap<u64, R> {
        if let (Some(d), Some(_)) = (self.inner.as_deref_mut(), &self.layer) {
            d.layer(None);
        }
        self.bounds
    }

    /// Takes the points of what is drawn now; the back end and the mark to draw it with, when it is drawn.
    fn take(&mut self, pts: &[P]) -> Option<(&mut (dyn Draw + 'd), Mark)> {
        let id = self.symbol.or(self.item).filter(|id| self.ids.contains_key(id))?;
        let r = self.bounds.entry(id).or_insert_with(R::nothing);
        pts.iter().for_each(|q| r.extend(*q));
        let mark = self.drawn.get(&id)?.clone();
        let d = self.inner.as_deref_mut()?;
        if mark.layer != self.layer {
            d.layer(mark.layer.as_deref());
            self.layer = mark.layer.clone();
        }
        Some((d, mark))
    }

    fn ink(mark: &Mark, ink: Ink) -> Ink {
        match ink {
            Ink::Paper | Ink::Plate | Ink::Fill => ink,
            _ => mark.color.map_or(Ink::Ghost, Ink::Color),
        }
    }

    fn width(mark: &Mark, width: f32) -> f32 {
        mark.line_weight.filter(|_| width > 0.0).unwrap_or(width)
    }
}

impl Draw for Pick<'_, '_> {
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        let outline = self.how == Deleted::Outline;
        if let Some((d, mark)) = self.take(&[a, b]) {
            d.line(a, b, Pick::width(&mark, width), Pick::ink(&mark, ink), dashed || outline);
        }
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        let outline = self.how == Deleted::Outline;
        if let Some((d, mark)) = self.take(pts) {
            let (width, ink) = (Pick::width(&mark, width), Pick::ink(&mark, ink));
            if outline && !fill {
                // Dashed: as separate lines, since a polygon has no dashes.
                let n = if closed { pts.len() } else { pts.len().saturating_sub(1) };
                for i in 0..n {
                    d.line(pts[i], pts[(i + 1) % pts.len()], width, ink, true);
                }
            } else if !(outline && fill) {
                d.poly(pts, closed, width, ink, fill);
            }
        }
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        let outline = self.how == Deleted::Outline;
        if let Some((d, mark)) = self.take(&[c - p(r, r), c + p(r, r)]) {
            if !(outline && fill) {
                d.circle(c, r, Pick::width(&mark, width), Pick::ink(&mark, ink), fill);
            }
        }
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        let w = self.measure(text, text, size);
        let x = match h {
            Anchor::Left => pos.x,
            Anchor::Center => pos.x - w / 2.0,
            Anchor::Right => pos.x - w,
        };
        let y = match v {
            VAnchor::Top => pos.y,
            VAnchor::Middle => pos.y - size / 2.0,
            VAnchor::Bottom => pos.y - size,
        };
        if let Some((d, mark)) = self.take(&[p(x, y), p(x + w, y + size)]) {
            d.text(pos, text, size, h, v, Pick::ink(&mark, ink));
        }
    }
    fn image(&mut self, img: &ImageItem) {
        self.take(&[img.a, img.b]);
    }
    fn measure(&self, part: &str, text: &str, size: f32) -> f32 {
        match &self.inner {
            Some(d) => d.measure(part, text, size),
            None => crate::text::drawn_width(part, size, false),
        }
    }
    fn begin_symbol(&mut self, _def: &SymbolDef, s: &SymbolInst) {
        self.symbol = Some(s.id);
    }
    fn end_symbol(&mut self) {
        self.symbol = None;
    }
    fn item(&mut self, id: Option<u64>) {
        self.item = id;
    }
}

/// Draws through `inner` and draws the items of `marks` (announced by [`Draw::item`] and
/// [`Draw::begin_symbol`]) by their mark: colour, line type, line weight and layer; the property
/// texts of a symbol by its text mark. Selected items keep the ink of the selection, fills and
/// backgrounds theirs.
pub struct Restyled<'a> {
    inner: &'a mut dyn Draw,
    marks: &'a HashMap<u64, ItemMark>,
    line_types: &'a [LineTypeDef],
    item: Option<u64>,
    symbol: Option<u64>,
    field: bool,
    /// The layer the drawing asked for, and the one `inner` draws on.
    asked: Option<String>,
    drawn: Option<String>,
}

impl<'a> Restyled<'a> {
    pub fn new(inner: &'a mut dyn Draw, marks: &'a HashMap<u64, ItemMark>, prj: &'a Project) -> Restyled<'a> {
        Restyled { inner, marks, line_types: &prj.line_types, item: None, symbol: None, field: false, asked: None, drawn: None }
    }

    /// Puts `inner` on the layer of the mark of what is drawn now, otherwise on the one the
    /// drawing asked for.
    fn follow_layer(&mut self) {
        let want = self.mark().and_then(|m| m.layer.clone()).or_else(|| self.asked.clone());
        if want != self.drawn {
            self.inner.layer(want.as_deref());
            self.drawn = want;
        }
    }

    /// The mark of what is drawn now, none for an item without one.
    fn mark(&self) -> Option<&'a Mark> {
        let marks = self.marks;
        let m = marks.get(&self.symbol.or(self.item)?)?;
        Some(if self.field { &m.texts } else { &m.item })
    }

    fn ink(&self, ink: Ink) -> Ink {
        match (self.mark().and_then(|m| m.color), ink) {
            (_, Ink::Selected | Ink::Paper | Ink::Plate | Ink::Fill | Ink::Ghost) => ink,
            (Some(c), _) => Ink::Color(c),
            (None, _) => ink,
        }
    }

    fn width(&self, width: f32) -> f32 {
        match self.mark().and_then(|m| m.line_weight) {
            Some(w) if width > 0.0 && w > 0.0 => w,
            _ => width,
        }
    }

    /// The strokes of the line type of the mark on a line `width` wide; none: drawn as it is.
    fn dashes(&self, width: f32) -> Option<crate::graphics::Dashes> {
        let name = self.mark()?.line_type.as_deref()?;
        crate::graphics::find_line_type(self.line_types, name)?.dashes(0.0, width)
    }
}

impl Draw for Restyled<'_> {
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        let (ink, width) = (self.ink(ink), self.width(width));
        match self.dashes(width) {
            Some(dashes) => patterned(self.inner, &[a, b], false, width, ink, dashes.period, &dashes.marks),
            None => self.inner.line(a, b, width, ink, dashed),
        }
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        let (ink, width) = (self.ink(ink), self.width(width));
        match self.dashes(width).filter(|_| !fill && pts.len() > 1) {
            Some(dashes) => patterned(self.inner, pts, closed, width, ink, dashes.period, &dashes.marks),
            None => self.inner.poly(pts, closed, width, ink, fill),
        }
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        let (ink, width) = (self.ink(ink), self.width(width));
        self.inner.circle(c, r, width, ink, fill);
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        let ink = self.ink(ink);
        self.inner.text(pos, text, size, h, v, ink);
    }
    fn styled_text(&mut self, pos: P, text: &str, style: &TextStyle, ink: Ink) {
        let ink = self.ink(ink);
        self.inner.styled_text(pos, text, style, ink);
    }
    fn fan(&mut self, c: P, pts: &[P], ink: Ink) {
        let ink = self.ink(ink);
        self.inner.fan(c, pts, ink);
    }
    fn curve(&mut self, pieces: &[Cubic], closed: bool, width: f32, ink: Ink, fill: bool) {
        let (ink, width) = (self.ink(ink), self.width(width));
        match self.dashes(width).filter(|_| !fill) {
            Some(dashes) => {
                let mut pts = cubic_points(pieces);
                if closed && pts.len() > 1 {
                    pts.pop();
                }
                patterned(self.inner, &pts, closed, width, ink, dashes.period, &dashes.marks);
            }
            None => self.inner.curve(pieces, closed, width, ink, fill),
        }
    }
    fn rect(&mut self, a: P, b: P, width: f32, ink: Ink, fill: bool) {
        if !fill && self.dashes(self.width(width)).is_some() {
            return self.poly(&[a, p(b.x, a.y), b, p(a.x, b.y)], true, width, ink, fill);
        }
        let (ink, width) = (self.ink(ink), self.width(width));
        self.inner.rect(a, b, width, ink, fill);
    }
    fn view(&self) -> Option<(crate::geom::R, f32)> {
        self.inner.view()
    }
    fn link(&mut self, min: P, max: P, page: usize) {
        self.inner.link(min, max, page);
    }
    fn link_at(&mut self, min: P, max: P, page: usize, at: P) {
        self.inner.link_at(min, max, page, at);
    }
    fn link_symbol(&mut self, id: u64) {
        self.inner.link_symbol(id);
    }
    fn measure(&self, part: &str, text: &str, size: f32) -> f32 {
        self.inner.measure(part, text, size)
    }
    fn link_url(&mut self, min: P, max: P, url: &str) {
        self.inner.link_url(min, max, url);
    }
    fn image(&mut self, img: &ImageItem) {
        self.inner.image(img);
    }
    fn image_quad(&mut self, img: &ImageItem, corners: &[P; 4]) {
        self.inner.image_quad(img, corners);
    }
    fn group(&mut self, ink: Ink) {
        self.inner.group(ink);
    }
    fn layer(&mut self, name: Option<&str>) {
        self.asked = name.map(String::from);
        if self.mark().is_some_and(|m| m.layer.is_some()) {
            self.follow_layer();
        } else {
            self.inner.layer(name);
            self.drawn = self.asked.clone();
        }
    }
    fn begin_symbol(&mut self, def: &SymbolDef, s: &SymbolInst) {
        self.symbol = Some(s.id);
        self.follow_layer();
        self.inner.begin_symbol(def, s);
    }
    fn end_symbol(&mut self) {
        self.symbol = None;
        self.inner.end_symbol();
        self.follow_layer();
    }
    fn item(&mut self, id: Option<u64>) {
        self.item = id;
        self.follow_layer();
        self.inner.item(id);
    }
    fn field(&mut self, name: Option<&str>) {
        self.field = name.is_some();
        self.follow_layer();
        self.inner.field(name);
    }
    fn graphic(&mut self, on: bool) {
        self.inner.graphic(on);
    }
}

#[cfg(test)]
mod tests;
