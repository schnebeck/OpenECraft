//! The drawing interface the pages are drawn through ([`Draw`]): the canvas, the SVG, PDF
//! and DXF exports implement it, so what you see is what you print.

use crate::geom::{cubic_points, p, Cubic, P, R};
use crate::model::{ImageItem, SymbolInst, VAnchor};

use crate::symbols::{Anchor, SymbolDef};
use crate::text::TextStyle;

/// Height of capitals in sizes of a text: a size is the height of the capitals (ISO 3098,
/// [`crate::text_height`]).
pub const CAP_HEIGHT: f32 = 1.0;

/// Offset of the baseline of a text below its anchor point, in sizes of the text, as
/// the SVG and PDF exports draw it (in ems of the reference font).
pub const fn baseline(v: VAnchor) -> f32 {
    use crate::text_height::EM;
    match v {
        VAnchor::Top => 0.76 * EM,
        VAnchor::Middle => 0.28 * EM,
        VAnchor::Bottom => -0.08 * EM,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Line,
    Wire,
    Text,
    Frame,
    FrameText,
    Selected,
    Highlight,
    Ghost,
    Pin,
    CrossRef,
    Error,
    /// Light fill of mounting plates.
    Plate,
    /// Fill of devices / ducts in mounting layouts.
    Fill,
    /// Wire drawn in its own colour (RGB).
    Color([u8; 3]),
    /// Paper colour (opaque backgrounds of texts).
    Paper,
}

pub trait Draw {
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool);
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool);
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool);
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink);
    /// Text with rotation and style (free texts); back ends that cannot draw them
    /// show the plain text.
    fn styled_text(&mut self, pos: P, text: &str, style: &TextStyle, ink: Ink) {
        self.text(pos, text, style.size, style.h, style.v, ink);
    }
    /// Fills the area from `c` to each edge of the line through `pts` (a sector);
    /// back ends without filled outlines of many points (DXF) draw it as triangles.
    fn fan(&mut self, c: P, pts: &[P], ink: Ink) {
        let mut all = Vec::with_capacity(pts.len() + 1);
        all.push(c);
        all.extend_from_slice(pts);
        self.poly(&all, true, 0.0, ink, true);
    }
    /// Draws Bézier pieces that follow one another (a spline); `closed`: the last ends
    /// where the first starts. By default the line through points along them; back ends
    /// with curves (SVG, PDF) write the pieces themselves.
    fn curve(&mut self, pieces: &[Cubic], closed: bool, width: f32, ink: Ink, fill: bool) {
        let mut pts = cubic_points(pieces);
        if closed && pts.len() > 1 {
            pts.pop();
        }
        self.poly(&pts, closed, width, ink, fill);
    }
    fn rect(&mut self, a: P, b: P, width: f32, ink: Ink, fill: bool) {
        self.poly(&[a, p(b.x, a.y), b, p(a.x, b.y)], true, width, ink, fill);
    }
    /// The part of the page that can be seen and how many pixels a millimetre of the
    /// page has there (on screen); none: everything is drawn (exports). Large
    /// reference drawings leave out what lies outside or is too small to see.
    fn view(&self) -> Option<(R, f32)> {
        None
    }
    /// Marks the area `min`..`max` as a link to another page (PDF export).
    fn link(&mut self, _min: P, _max: P, _page: usize) {}
    /// Marks the area `min`..`max` as a link to the point `at` of another page (PDF
    /// export); back ends without positions link to the page.
    fn link_at(&mut self, min: P, max: P, page: usize, _at: P) {
        self.link(min, max, page);
    }
    /// The symbol the next link leads to (`symbol_targets`); back ends that link to pages need it not.
    fn link_symbol(&mut self, _id: u64) {}
    /// Width of `part` of the plain text `text` (a prefix or a word of it) at `size`, as
    /// this back end draws `text`; links over parts of a text are placed with it.
    fn measure(&self, part: &str, _text: &str, size: f32) -> f32 {
        crate::text::drawn_width(part, size, false)
    }
    /// Marks the area `min`..`max` as a hyperlink (PDF and SVG export).
    fn link_url(&mut self, _min: P, _max: P, _url: &str) {}
    /// Draws a bitmap; back ends that cannot show it draw a frame with its name.
    fn image(&mut self, img: &ImageItem) {
        image_placeholder(self, img);
    }
    /// Bitmap on an affine quadrilateral, used by rotated and mirrored symbols.
    fn image_quad(&mut self, img: &ImageItem, corners: &[P; 4]) {
        let mut image = img.clone();
        let mut bounds = R::from_points(corners[0], corners[2]);
        for corner in corners { bounds.extend(*corner); }
        image.a = bounds.min;
        image.b = bounds.max;
        self.image(&image);
    }
    /// The ink the next element was drawn in before a plot style changed it (PDF layer groups).
    fn group(&mut self, _ink: Ink) {}
    /// Layer of the following elements (DXF layers); None = by ink.
    fn layer(&mut self, _name: Option<&str>) {}
    /// The following elements up to [`Draw::end_symbol`] draw the placed symbol `s`
    /// with its texts (DXF / DWG: a block reference).
    fn begin_symbol(&mut self, _def: &SymbolDef, _s: &SymbolInst) {}
    fn end_symbol(&mut self) {}
    /// The following elements draw the item `id` of the page (a wire, a free text, a
    /// shape, …); None: no item of the page (frame, reports). Placed symbols say so with
    /// [`Draw::begin_symbol`].
    fn item(&mut self, _id: Option<u64>) {}
    /// The following elements draw an item of a reference drawing `size` mm large on the page;
    /// the canvas scene leaves it out where it is smaller than half a pixel, as [`Draw::view`]
    /// does on screen. None: drawn at every size.
    fn detail(&mut self, _size: Option<f32>) {}
    /// The following texts show the field `name` of the symbol, such as `TAG` or
    /// `PIN_1` (DXF / DWG: attributes); None = plain texts.
    fn field(&mut self, _name: Option<&str>) {}
    /// The following texts up to `graphic(false)` are part of the graphics of a symbol (its
    /// qualifiers, IEC 60617), not texts it shows (tag, properties, connection points).
    fn graphic(&mut self, _on: bool) {}
}

/// Frame with crossed diagonals and the file name in place of a bitmap.
pub fn image_placeholder<D: Draw + ?Sized>(d: &mut D, img: &ImageItem) {
    let r = R::from_points(img.a, img.b);
    d.rect(r.min, r.max, SYMBOL_W, Ink::Frame, false);
    d.line(r.min, r.max, SYMBOL_W * 0.5, Ink::Frame, false);
    d.line(p(r.min.x, r.max.y), p(r.max.x, r.min.y), SYMBOL_W * 0.5, Ink::Frame, false);
    d.text(r.center(), &img.file.name, 2.0, Anchor::Center, VAnchor::Middle, Ink::FrameText);
}

/// The line width of symbols.
pub const SYMBOL_W: f32 = 0.25;
