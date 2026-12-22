//! Plot frames: paper format and orientation of a page, its border, the column /
//! row strips for cross references and the title block area. The project chooses a
//! default frame, every page may use another one; companies define their own frames.

use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::geom::{p, P, R};
use crate::model::{PageKind, Project};
pub use crate::model::frame::{ColumnNumbering, Labels, Ladder, Paper, PlotFrame};
use crate::model::structure::Aspect;

/// Width of the title block forms at scale 1 (they shrink on narrower frames).
pub const TITLE_W: f32 = 400.0;
/// Height of the title block forms at scale 1.
pub const TITLE_H: f32 = 32.0;

/// Frame of pages that do not choose one and whose project sets no default.
pub const DEFAULT: &str = "A3 landscape";

impl Paper {
    pub const ALL: [Paper; 9] = [Paper::A0, Paper::A1, Paper::A2, Paper::A3, Paper::A4, Paper::Letter, Paper::Legal, Paper::Tabloid, Paper::Custom];

    /// Portrait size in mm (short side first).
    pub fn size(self) -> Option<(f32, f32)> {
        Some(match self {
            Paper::A0 => (841.0, 1189.0),
            Paper::A1 => (594.0, 841.0),
            Paper::A2 => (420.0, 594.0),
            Paper::A3 => (297.0, 420.0),
            Paper::A4 => (210.0, 297.0),
            Paper::Letter => (215.9, 279.4),
            Paper::Legal => (215.9, 355.6),
            Paper::Tabloid => (279.4, 431.8),
            Paper::Custom => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Paper::A0 => "A0",
            Paper::A1 => "A1",
            Paper::A2 => "A2",
            Paper::A3 => "A3",
            Paper::A4 => "A4",
            Paper::Letter => "Letter",
            Paper::Legal => "Legal",
            Paper::Tabloid => "Tabloid",
            Paper::Custom => tr("Custom"),
        }
    }

    pub fn from_name(s: &str) -> Option<Paper> {
        Paper::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(s.trim()) || (*p == Paper::Custom && s.trim().eq_ignore_ascii_case("custom")))
    }
}

impl Labels {
    pub fn label(self, i: usize) -> String {
        match self {
            Labels::Numbers => (i + 1).to_string(),
            Labels::ZeroBasedNumbers => i.to_string(),
            Labels::Letters => {
                let mut n = i + 1;
                let mut s = Vec::new();
                while n > 0 {
                    s.push((b'A' + ((n - 1) % 26) as u8) as char);
                    n = (n - 1) / 26;
                }
                s.iter().rev().collect()
            }
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Labels::Numbers => tr("Numbers (1, 2, 3)"),
            Labels::ZeroBasedNumbers => tr("Numbers (0, 1, 2)"),
            Labels::Letters => tr("Letters (A, B, C)"),
        }
    }
}

impl ColumnNumbering {
    /// The choices of the frame editor: per page, over the project, over each aspect.
    pub fn all() -> Vec<ColumnNumbering> {
        [ColumnNumbering::Page, ColumnNumbering::Project].into_iter().chain(Aspect::ALL.map(ColumnNumbering::Structure)).collect()
    }

    pub fn title(self) -> String {
        match self {
            ColumnNumbering::Page => tr("Start again on every page").into(),
            ColumnNumbering::Project => tr("Over the project").into(),
            ColumnNumbering::Structure(a) => tr_fmt!("Over the structure: {}", a.title()),
        }
    }

    /// Name in commands: `page`, `project` or the key of an aspect (`function` …).
    pub fn key(self) -> &'static str {
        match self {
            ColumnNumbering::Page => "page",
            ColumnNumbering::Project => "project",
            ColumnNumbering::Structure(a) => a.key(),
        }
    }

    /// Accepts [`ColumnNumbering::key`] and the sign of an aspect.
    pub fn from_key(s: &str) -> Option<ColumnNumbering> {
        match s.trim().to_ascii_lowercase().as_str() {
            "page" => Some(ColumnNumbering::Page),
            "project" => Some(ColumnNumbering::Project),
            _ => Aspect::from_key(s).map(ColumnNumbering::Structure),
        }
    }
}

impl Default for PlotFrame {
    fn default() -> Self {
        PlotFrame {
            name: DEFAULT.into(),
            artwork: Vec::new(),
            visible: true,
            paper: Paper::A3,
            landscape: true,
            custom: [420.0, 297.0],
            margin: 10.0,
            margin_y: None,
            strip: 5.0,
            columns: 10,
            rows: 6,
            column_areas: Vec::new(),
            row_areas: Vec::new(),
            column_labels: Labels::Numbers,
            row_labels: Labels::Letters,
            column_numbering: ColumnNumbering::Page,
            strips: true,
            right_strip: false,
            bottom_strip: false,
            title_block: String::new(),
            title_height: 0.0,
            ladder: None,
        }
    }
}

impl PlotFrame {
    fn new(name: &str, paper: Paper, landscape: bool, columns: usize, rows: usize) -> PlotFrame {
        PlotFrame { name: name.into(), paper, landscape, columns, rows, ..Default::default() }
    }

    /// Whether `self` and `other` hold the same values, a measure that is not a number too (`==` never finds such a
    /// frame equal to itself).
    pub fn same(&self, other: &PlotFrame) -> bool {
        let areas = |f: &PlotFrame| f.column_areas.iter().chain(&f.row_areas).flatten().map(|v| v.to_bits()).collect::<Vec<_>>();
        let bits = |f: &PlotFrame| (f.custom.map(f32::to_bits), f.margin.to_bits(), f.margin_y.map(f32::to_bits), f.strip.to_bits(), f.title_height.to_bits(), areas(f));
        let bare = |f: &PlotFrame| PlotFrame { custom: [0.0; 2], margin: 0.0, margin_y: None, strip: 0.0, title_height: 0.0, column_areas: Vec::new(), row_areas: Vec::new(), ..f.clone() };
        self == other || (bits(self) == bits(other) && bare(self) == bare(other))
    }

    /// Paper width and height in mm.
    pub fn size(&self) -> (f32, f32) {
        match self.paper.size() {
            Some((s, l)) if self.landscape => (l, s),
            Some(portrait) => portrait,
            None => (self.custom[0].max(50.0), self.custom[1].max(50.0)),
        }
    }

    pub fn width(&self) -> f32 {
        self.size().0
    }

    pub fn height(&self) -> f32 {
        self.size().1
    }

    /// Sets the distance from the top and bottom paper edges; none or the value of
    /// `margin`: the border follows `margin` on all sides again.
    pub fn set_margin_y(&mut self, y: Option<f32>) {
        self.margin_y = y.filter(|&y| y != self.margin);
    }

    /// The border.
    pub fn border(&self) -> R {
        let (w, h) = self.size();
        let clamp = |m: f32| m.clamp(0.0, w.min(h) / 4.0);
        let (mx, my) = (clamp(self.margin), clamp(self.margin_y.unwrap_or(self.margin)));
        R { min: p(mx, my), max: p(w - mx, h - my) }
    }

    fn strip_w(&self) -> f32 {
        if self.strips { self.strip.max(0.0) } else { 0.0 }
    }

    /// Scale of the title block forms (they are drawn for a 400 mm wide border).
    pub fn title_scale(&self) -> f32 {
        (self.border().width() / TITLE_W).min(1.0)
    }

    /// Height of the title block on a 400 mm wide border: the frame's own or the
    /// standard one.
    pub fn title_height(&self) -> f32 {
        if self.title_height > 0.0 { self.title_height } else { TITLE_H }
    }

    /// Top left corner of the title block.
    pub fn title_origin(&self) -> P {
        let b = self.border();
        p(b.min.x, b.max.y - self.title_height() * self.title_scale())
    }

    /// Drawing area: inside the strips, above the title block.
    pub fn area(&self) -> R {
        let b = self.border();
        let s = self.strip_w();
        let (right, bottom) = (if self.right_strip { s } else { 0.0 }, if self.bottom_strip { s } else { 0.0 });
        R { min: p(b.min.x + s, b.min.y + s), max: p(b.max.x - right, self.title_origin().y - bottom) }
    }

    pub fn column_width(&self) -> f32 {
        self.area().width() / self.columns.max(1) as f32
    }

    pub fn row_height(&self) -> f32 {
        self.area().height() / self.rows.max(1) as f32
    }

    /// Number of columns: of the path areas, or the even ones.
    pub fn column_count(&self) -> usize {
        if self.column_areas.is_empty() { self.columns.max(1) } else { self.column_areas.len() }
    }

    pub fn row_count(&self) -> usize {
        if self.row_areas.is_empty() { self.rows.max(1) } else { self.row_areas.len() }
    }

    /// Left edge and width of column `i`: its path area, or the even column.
    pub fn column_span(&self, i: usize) -> (f32, f32) {
        match self.column_areas.get(i) {
            Some(&[x, w]) => (x, w),
            None => (self.area().min.x + i as f32 * self.column_width(), self.column_width()),
        }
    }

    /// Top edge and height of row `i`: its path area, or the even row.
    pub fn row_span(&self, i: usize) -> (f32, f32) {
        match self.row_areas.get(i) {
            Some(&[y, h]) => (y, h),
            None => (self.area().min.y + i as f32 * self.row_height(), self.row_height()),
        }
    }

    /// Middle of column `i` across the page: of its path area, or of the even column.
    pub fn column_centre(&self, i: usize) -> f32 {
        match self.column_areas.get(i) {
            Some(&[x, w]) => x + w / 2.0,
            None => self.area().min.x + (i as f32 + 0.5) * self.column_width(),
        }
    }

    /// Middle of row `i` down the page: of its path area, or of the even row.
    pub fn row_centre(&self, i: usize) -> f32 {
        match self.row_areas.get(i) {
            Some(&[y, h]) => y + h / 2.0,
            None => self.area().min.y + (i as f32 + 0.5) * self.row_height(),
        }
    }

    /// Column index (0-based) of a page position.
    pub fn column_index(&self, pos: P) -> usize {
        if !self.column_areas.is_empty() {
            return area_index(&self.column_areas, pos.x);
        }
        let c = ((pos.x - self.area().min.x) / self.column_width()).floor() as i64;
        c.clamp(0, self.columns.max(1) as i64 - 1) as usize
    }

    pub fn row_index(&self, pos: P) -> usize {
        if !self.row_areas.is_empty() {
            return area_index(&self.row_areas, pos.y);
        }
        let r = ((pos.y - self.area().min.y) / self.row_height()).floor() as i64;
        r.clamp(0, self.rows.max(1) as i64 - 1) as usize
    }

    /// Column label of a position on a page that numbers its columns per page (the
    /// project's pages: [`column_of`]).
    #[cfg(test)]
    fn column_of(&self, pos: P) -> String {
        self.column_labels.label(self.column_index(pos))
    }

    /// Whether a position lies inside the border of the frame (on it counts as inside).
    fn inside(&self, pos: P) -> bool {
        let b = self.border();
        pos.x >= b.min.x && pos.x <= b.max.x && pos.y >= b.min.y && pos.y <= b.max.y
    }

    /// The number of the rung of a ladder frame at `pos` on the page named `page`; none on
    /// other frames.
    pub fn rung(&self, page: &str, pos: P) -> Option<String> {
        self.rung_label(page, self.column_index(pos), self.row_index(pos))
    }

    /// The number of the rung in `row` of the ladder in `column` on the page named `page`:
    /// counted down the first column, then down the next, after the page name if the frame
    /// numbers so, with as many digits as the last rung (at least 2: page 20, 2001).
    pub fn rung_label(&self, page: &str, column: usize, row: usize) -> Option<String> {
        let ladder = self.ladder?;
        let first = ladder.first as usize;
        let n = first + column * self.row_count() + row;
        let width = (first + self.column_count() * self.row_count() - 1).to_string().len().max(2);
        Some(if ladder.page_prefix { format!("{page}{n:0width$}") } else { n.to_string() })
    }

    /// Designation of column `index` on a page whose columns start after `offset` others
    /// ([`column_offset`]).
    pub fn column_label(&self, index: usize, offset: usize) -> String {
        self.column_labels.label(index + offset)
    }

    pub fn row_of(&self, pos: P) -> String {
        self.row_labels.label(self.row_index(pos))
    }

    /// `A3 landscape, 420 x 297 mm`
    pub fn summary(&self) -> String {
        let (w, h) = self.size();
        let orientation = if w >= h { tr("landscape") } else { tr("portrait") };
        format!("{} {orientation}, {w:.0} x {h:.0} mm", self.paper.name())
    }
}

/// The path area holding `v`, or the nearest one (the first of equally near ones).
fn area_index(areas: &[[f32; 2]], v: f32) -> usize {
    let distance = |[at, size]: [f32; 2]| if v < at { at - v } else { (v - at - size).max(0.0) };
    (0..areas.len()).min_by(|&i, &j| distance(areas[i]).total_cmp(&distance(areas[j]))).unwrap_or(0)
}

/// Page kinds with column / row strips.
pub fn has_strips(kind: PageKind) -> bool {
    matches!(kind, PageKind::Schematic | PageKind::Overview | PageKind::InstallationPlan(_))
}

/// The built-in frames.
pub fn builtin() -> Vec<PlotFrame> {
    BUILTIN.iter().map(made).collect()
}

/// The built-in frame of a US project: ANSI B (11 x 17 in) with two ladders of 30 rungs
/// numbered after the page (NFPA 79).
pub const LADDER: &str = tr_const!("Tabloid ladder (NFPA)");

/// Name, paper, landscape, columns, rows, ladder.
type Builtin = (&'static str, Paper, bool, usize, usize, bool);

const BUILTIN: [Builtin; 10] = [
    (tr_const!("A3 landscape"), Paper::A3, true, 10, 6, false),
    (tr_const!("A3 portrait"), Paper::A3, false, 8, 10, false),
    (tr_const!("A4 landscape"), Paper::A4, true, 8, 5, false),
    (tr_const!("A4 portrait"), Paper::A4, false, 6, 8, false),
    (tr_const!("A2 landscape"), Paper::A2, true, 12, 8, false),
    (tr_const!("A1 landscape"), Paper::A1, true, 16, 10, false),
    (tr_const!("A0 landscape"), Paper::A0, true, 20, 14, false),
    (tr_const!("Letter landscape"), Paper::Letter, true, 8, 5, false),
    (tr_const!("Tabloid landscape"), Paper::Tabloid, true, 10, 6, false),
    (LADDER, Paper::Tabloid, true, 2, 30, true),
];

fn made(&(name, paper, landscape, columns, rows, ladder): &Builtin) -> PlotFrame {
    PlotFrame { ladder: ladder.then(Ladder::default), ..PlotFrame::new(name, paper, landscape, columns, rows) }
}

pub fn is_builtin(name: &str) -> bool {
    BUILTIN.iter().any(|b| b.0 == name)
}

/// Shown name: built-in frames are translated.
pub fn display_name(name: &str) -> String {
    match BUILTIN.iter().find(|b| b.0 == name) {
        Some(b) => tr(b.0).to_string(),
        None => name.to_string(),
    }
}

/// Names of all frames of a project (its own first, those of its standards with them).
pub fn names(prj: &Project) -> Vec<String> {
    let mut v: Vec<String> = prj.resolved_items("plot_frame", |s| s.plot_frame, |f| &f.name).into_iter().map(|f| f.name.clone()).collect();
    for (name, ..) in BUILTIN {
        if !v.iter().any(|n| n == name) {
            v.push(name.to_string());
        }
    }
    v
}

/// A frame by name as the list of standards finds it (the first standard that has it, or
/// its pin), then the built-in ones; unknown names give the default frame.
pub fn find(prj: &Project, name: &str) -> PlotFrame {
    if let Some(f) = prj.library_plot_frame(name) {
        return f.clone();
    }
    match BUILTIN.iter().find(|b| b.0 == name) {
        Some(b) => made(b),
        None => PlotFrame::default(),
    }
}

/// Default frame of the project.
pub fn project_default(prj: &Project) -> PlotFrame {
    let name = &prj.forms.default_frame;
    find(prj, if name.is_empty() { DEFAULT } else { name })
}

/// Name of the frame a page uses.
pub fn page_frame_name(prj: &Project, page_i: usize) -> &str {
    let own = &prj.pages[page_i].frame;
    let name = if !own.is_empty() { own } else { &prj.forms.default_frame };
    if name.is_empty() { DEFAULT } else { name }
}

/// Frame of a page.
pub fn of_page(prj: &Project, page_i: usize) -> PlotFrame {
    find(prj, page_frame_name(prj, page_i))
}

/// Whether two pages have the same identifiers of `aspect` and the aspects above it, so
/// that they count their columns on together.
fn same_group(a: &crate::model::Page, b: &crate::model::Page, aspect: Aspect) -> bool {
    use crate::model::structure_levels::page_aspect;
    Aspect::ALL.into_iter().take_while(|x| *x <= aspect).all(|x| page_aspect(a, x) == page_aspect(b, x))
}

/// Number of columns of each frame a page uses, looked up once per name.
struct FrameColumns<'a>(Vec<(&'a str, usize, ColumnNumbering)>);

impl<'a> FrameColumns<'a> {
    fn of(&mut self, prj: &'a Project, page_i: usize) -> (usize, ColumnNumbering) {
        let name = page_frame_name(prj, page_i);
        if let Some(&(_, n, numbering)) = self.0.iter().find(|f| f.0 == name) {
            return (n, numbering);
        }
        let f = find(prj, name);
        self.0.push((name, f.column_count(), f.column_numbering));
        (f.column_count(), f.column_numbering)
    }
}

/// How many columns the pages before `page_i` add to its column designations under
/// `numbering`: the columns of the earlier pages with strips (all of them, or those with
/// the same structure); 0 per page. Many pages at once: [`column_offsets`].
pub fn column_offset(prj: &Project, page_i: usize, numbering: ColumnNumbering) -> usize {
    if numbering == ColumnNumbering::Page || page_i >= prj.pages.len() {
        return 0;
    }
    if let Some(scoped) = scoped_offsets(prj) {
        let (offset, own) = scoped.get_or_init(|| offsets_and_numberings(prj))[page_i];
        if own == numbering {
            return offset;
        }
    }
    let own = &prj.pages[page_i];
    let mut frames = FrameColumns(Vec::new());
    let mut sum = 0;
    for (j, page) in prj.pages[..page_i].iter().enumerate() {
        let same = match numbering {
            ColumnNumbering::Structure(a) => same_group(page, own, a),
            _ => true,
        };
        if has_strips(page.kind) && same {
            sum += frames.of(prj, j).0;
        }
    }
    sum
}

/// [`column_offset`] of every page under the numbering of its own frame, in one pass.
pub fn column_offsets(prj: &Project) -> Vec<usize> {
    offsets_and_numberings(prj).into_iter().map(|(offset, _)| offset).collect()
}

/// [`column_offsets`] with the numbering of each page's frame.
fn offsets_and_numberings(prj: &Project) -> Vec<(usize, ColumnNumbering)> {
    let mut frames = FrameColumns(Vec::new());
    let mut project = 0;
    // Columns so far per aspect and identifiers of it and the aspects above.
    let mut groups: std::collections::HashMap<(Aspect, Vec<&str>), usize> = std::collections::HashMap::new();
    fn key(page: &crate::model::Page, a: Aspect) -> Vec<&str> {
        Aspect::ALL.into_iter().take_while(|x| *x <= a).map(|x| crate::model::structure_levels::page_aspect(page, x)).collect()
    }
    let mut out = Vec::with_capacity(prj.pages.len());
    for (i, page) in prj.pages.iter().enumerate() {
        let (columns, numbering) = frames.of(prj, i);
        let offset = match numbering {
            ColumnNumbering::Page => 0,
            ColumnNumbering::Project => project,
            ColumnNumbering::Structure(a) => groups.get(&(a, key(page, a))).copied().unwrap_or(0),
        };
        out.push((offset, numbering));
        if has_strips(page.kind) {
            project += columns;
            for a in Aspect::ALL {
                *groups.entry((a, key(page, a))).or_insert(0) += columns;
            }
        }
    }
    out
}

/// The offsets of all pages and the numbering of their frames, computed at their first use.
type Scoped = std::sync::Arc<std::sync::OnceLock<Vec<(usize, ColumnNumbering)>>>;
/// The offsets of the projects of the running [`with_column_offsets`] calls, by the
/// address of the project.
static SCOPES: std::sync::RwLock<Vec<(usize, Scoped)>> = std::sync::RwLock::new(Vec::new());

/// Runs `f` with the column offsets of all pages of `prj` computed once, at the first
/// [`column_offset`] that needs them, instead of in every call (each walks the earlier
/// pages): for code that names many columns (reports, checks, drawing a page). Also seen
/// by the threads `f` starts; `prj` is borrowed meanwhile, so it cannot change and no other
/// project takes its address.
pub fn with_column_offsets<T>(prj: &Project, f: impl FnOnce() -> T) -> T {
    struct Leave(Scoped);
    impl Drop for Leave {
        fn drop(&mut self) {
            SCOPES.write().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|(_, s)| !std::sync::Arc::ptr_eq(s, &self.0));
        }
    }
    let scoped = Scoped::default();
    SCOPES.write().unwrap_or_else(std::sync::PoisonError::into_inner).push((project_key(prj), scoped.clone()));
    let _leave = Leave(scoped);
    f()
}

fn project_key(prj: &Project) -> usize {
    prj as *const Project as usize
}

/// The offsets of a [`with_column_offsets`] call running for `prj`.
fn scoped_offsets(prj: &Project) -> Option<Scoped> {
    let key = project_key(prj);
    SCOPES.read().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(|(k, _)| *k == key).map(|(_, s)| s.clone())
}

/// Column designation of a position on a page, counted after the numbering of its frame; the
/// rung on a ladder frame.
pub fn column_of(prj: &Project, page_i: usize, pos: P) -> String {
    let frame = of_page(prj, page_i);
    if let Some(rung) = frame.rung(&prj.pages[page_i].name, pos) {
        return rung;
    }
    frame.column_label(frame.column_index(pos), column_offset(prj, page_i, frame.column_numbering))
}

/// The rung numbers of the page's ladder frame name the page too ([`Ladder::page_prefix`]).
pub fn rungs_name_page(prj: &Project, page_i: usize) -> bool {
    of_page(prj, page_i).ladder.is_some_and(|l| l.page_prefix)
}

/// [`column_of`] as a cross reference shows it: none outside the border of the frame.
pub fn column_at(prj: &Project, page_i: usize, pos: P) -> Option<String> {
    of_page(prj, page_i).inside(pos).then(|| column_of(prj, page_i, pos))
}

/// Designations of the first and the last column of a page; empty on pages without
/// strips.
pub fn column_range(prj: &Project, page_i: usize) -> (String, String) {
    if !has_strips(prj.pages[page_i].kind) {
        return Default::default();
    }
    let frame = of_page(prj, page_i);
    let page = &prj.pages[page_i].name;
    if let (Some(first), Some(last)) = (frame.rung_label(page, 0, 0), frame.rung_label(page, frame.column_count() - 1, frame.row_count() - 1)) {
        return (first, last);
    }
    let offset = column_offset(prj, page_i, frame.column_numbering);
    (frame.column_label(0, offset), frame.column_label(frame.column_count() - 1, offset))
}

/// Adds or replaces a frame of the project; refused for one a standard shadows
/// ([`Project::refuse_shadowed`]).
pub fn set(prj: &mut Project, frame: PlotFrame) -> Result<(), String> {
    prj.refuse_shadowed("plot_frame", &frame.name)?;
    match prj.forms.frames.iter_mut().find(|f| f.name == frame.name) {
        Some(f) => *f = frame,
        None => prj.forms.frames.push(frame),
    }
    Ok(())
}

/// Cross reference of a page position: `/3.4` (page name and column), formatted after
/// the project's cross reference settings (prefix, separator, row).
pub fn reference(prj: &Project, page_i: usize, pos: P) -> String {
    reference_named(prj, page_i, &prj.pages[page_i].name, pos)
}

/// [`reference`] with `page` in place of the page name.
pub fn reference_named(prj: &Project, page_i: usize, page: &str, pos: P) -> String {
    let x = &prj.xref;
    let frame = of_page(prj, page_i);
    // A rung names its place alone (and the page, if numbered after it): no row.
    match (frame.rung(page, pos), frame.ladder) {
        (Some(rung), Some(l)) if l.page_prefix => return format!("{}{rung}", x.prefix),
        (Some(rung), _) => return format!("{}{page}{}{rung}", x.prefix, x.separator),
        _ => {}
    }
    let row = if x.row { format!("{}{}", x.effective_row_separator(), frame.row_of(pos)) } else { String::new() };
    let column = frame.column_label(frame.column_index(pos), column_offset(prj, page_i, frame.column_numbering));
    format!("{}{page}{}{column}{row}", x.prefix, x.separator)
}

/// [`reference_named`] as a cross reference shows it: a position outside the plot frame
/// has no column (nor row), `/3`. Lists of locations keep the column of the nearest one.
pub fn cross_reference_named(prj: &Project, page_i: usize, page: &str, pos: P) -> String {
    if !of_page(prj, page_i).inside(pos) {
        return format!("{}{page}", prj.xref.prefix);
    }
    reference_named(prj, page_i, page, pos)
}

#[cfg(test)]
mod tests;
