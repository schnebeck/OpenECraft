//! Reference drawings under a page or on the installation plan of a level: faint, in
//! the colours of their layers, only the layers that are shown (in print: printed);
//! on screen what lies outside the view or is smaller than a pixel is left out (the canvas
//! scene, which draws without a view, is told each item's size: [`Draw::detail`]).

use super::{Draw, Ink, TextStyle, VAnchor};
use crate::geom::{p, P, R};
use crate::ref_drawing::{self, Element, RefDrawing};

/// Width of the lines of reference drawings, mm on the page.
const WIDTH: f32 = 0.18;

/// A map of the plane: `x` and `y` are the images of the axes, `at` that of the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub x: P,
    pub y: P,
    pub at: P,
}

impl Affine {
    /// From the drawing of `r` (mm, y up) to its page or level ([`RefDrawing::place`]).
    pub fn of(r: &RefDrawing) -> Affine {
        let o = r.place(p(0.0, 0.0));
        let (x, y) = (r.place(p(1.0, 0.0)), r.place(p(0.0, 1.0)));
        Affine { x: p(x.x - o.x, x.y - o.y), y: p(y.x - o.x, y.y - o.y), at: o }
    }

    /// Scaled by `k`, then moved by `by`.
    pub fn scaled(k: f32, by: P) -> Affine {
        Affine { x: p(k, 0.0), y: p(0.0, k), at: by }
    }

    pub fn apply(&self, q: P) -> P {
        p(self.at.x + self.x.x * q.x + self.y.x * q.y, self.at.y + self.x.y * q.x + self.y.y * q.y)
    }

    /// `self`, then `outer`.
    pub fn then(&self, outer: &Affine) -> Affine {
        let lin = |v: P| p(outer.x.x * v.x + outer.y.x * v.y, outer.x.y * v.x + outer.y.y * v.y);
        Affine { x: lin(self.x), y: lin(self.y), at: outer.apply(self.at) }
    }

    /// The map back; none for a degenerate one.
    pub fn inverse(&self) -> Option<Affine> {
        let det = self.x.x * self.y.y - self.y.x * self.x.y;
        if det.abs() < 1e-12 {
            return None;
        }
        let (x, y) = (p(self.y.y / det, -self.x.y / det), p(-self.y.x / det, self.x.x / det));
        let back = Affine { x, y, at: p(0.0, 0.0) };
        let at = back.apply(self.at);
        Some(Affine { at: p(-at.x, -at.y), ..back })
    }

    /// Length on the target of a unit length.
    pub fn factor(&self) -> f32 {
        self.x.x.hypot(self.x.y)
    }

    /// Angle the x axis turns by, degrees counter-clockwise as seen on the page (y down).
    pub fn angle(&self) -> f32 {
        (-self.x.y).atan2(self.x.x).to_degrees()
    }

    /// The extent of the rectangle `r` mapped.
    pub fn rect(&self, r: &R) -> R {
        let mut out = R::nothing();
        for q in [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)] {
            out.extend(self.apply(q));
        }
        out
    }
}

/// From the building of the level `level` (x, z, mm) to the plant: where the reference
/// drawings of the level lie.
pub fn building_to_plant(prj: &crate::model::Project, level: u64) -> Affine {
    use crate::panel::buildings as bld;
    let Some((bi, _)) = bld::find_level(&prj.layout, level) else { return Affine::scaled(1.0, p(0.0, 0.0)) };
    let pose = bld::building_pose(&prj.layout.buildings[bi]);
    let at = |x: f32, z: f32| {
        let v = pose.apply([x, 0.0, z]);
        p(v[0], v[2])
    };
    let (o, x, y) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0));
    Affine { x: p(x.x - o.x, x.y - o.y), y: p(y.x - o.x, y.y - o.y), at: o }
}

/// `c` faded by `fade` per cent towards the paper.
fn faded(c: [u8; 3], fade: u8) -> [u8; 3] {
    let f = f32::from(fade.min(100)) / 100.0;
    c.map(|v| (f32::from(v) + (255.0 - f32::from(v)) * f).round() as u8)
}

/// The ink of each layer of the drawing of `r` (none: not drawn).
fn inks(r: &RefDrawing, g: &ref_drawing::Geometry, print: bool) -> Vec<Option<Ink>> {
    g.layers
        .iter()
        .map(|l| {
            let own = r.layer(&l.name).unwrap_or(l);
            let shown = own.visible && (own.print || !print);
            // White is the colour of black on dark screens in CAD programs.
            let rgb = own.color.filter(|c| *c != [255, 255, 255]).unwrap_or([0, 0, 0]);
            shown.then_some(Ink::Color(faded(rgb, r.fade)))
        })
        .collect()
}

/// Draws the reference drawing `r` through `map` (its drawing in mm to the page);
/// `print`: only the layers that are printed.
pub fn draw(d: &mut dyn Draw, r: &RefDrawing, map: &Affine, print: bool) {
    let decoded = ref_drawing::geometry(r);
    let Ok(g) = decoded.as_ref() else { return };
    let inks = inks(r, g, print);
    let k = map.factor();
    let turn = map.angle();
    // What can be seen, in the drawing's millimetres.
    let view = d.view().and_then(|(v, px)| map.inverse().map(|back| (back.rect(&v), px * k)));
    // Exports keep the drawing's layers apart from the project's.
    let names: Vec<String> = g.layers.iter().map(|l| format!("{}${}", r.name, l.name)).collect();
    let mut layer = usize::MAX;
    for it in &g.items {
        let Some(ink) = inks.get(it.layer).copied().flatten() else { continue };
        if let Some((v, px)) = view {
            let size = it.bounds.width().max(it.bounds.height()) * px;
            if !v.overlaps(&it.bounds) || size < 0.5 {
                continue;
            }
        }
        d.detail(Some(it.bounds.width().max(it.bounds.height()) * k));
        if it.layer != layer {
            layer = it.layer;
            d.layer(names.get(layer).map(String::as_str));
        }
        match &it.element {
            Element::Line(a, b, dashed) => d.line(map.apply(*a), map.apply(*b), WIDTH, ink, *dashed),
            Element::Path(pts, closed, true) => {
                let pts: Vec<P> = pts.iter().map(|q| map.apply(*q)).collect();
                let last = if *closed { pts.first().copied() } else { None };
                for w in pts.windows(2) {
                    d.line(w[0], w[1], WIDTH, ink, true);
                }
                if let (Some(first), Some(end)) = (last, pts.last()) {
                    d.line(*end, first, WIDTH, ink, true);
                }
            }
            Element::Path(pts, closed, false) => {
                let pts: Vec<P> = pts.iter().map(|q| map.apply(*q)).collect();
                d.poly(&pts, *closed, WIDTH, ink, false);
            }
            Element::Circle(c, rad) => d.circle(map.apply(*c), rad * k, WIDTH, ink, false),
            Element::Text { pos, text, height, angle, align } => {
                let st = TextStyle { angle: angle + turn, ..TextStyle::plain(height * k, *align, VAnchor::Middle) };
                // Further lines below the first, across the base line.
                let (sin, cos) = angle.to_radians().sin_cos();
                for (i, line) in text.lines().enumerate() {
                    let down = i as f32 * height * 1.4;
                    d.styled_text(map.apply(p(pos.x + down * sin, pos.y - down * cos)), line, &st, ink);
                }
            }
        }
    }
    d.detail(None);
    d.layer(None);
}

#[cfg(test)]
mod tests;
