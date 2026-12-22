//! Coordinates of the page editor (F02.6): the base point the status bar measures from,
//! the increment of the arrow keys, coordinates in grid units and typed points.
//! View state of the editor like zoom and offset: nothing of it is saved in the project.

use openecraft_core::arrange;
use openecraft_core::geom::P;
use openecraft_core::us::INCH;

/// Increments offered beside the grid size (mm).
pub const INCREMENTS: [f32; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Coords {
    /// The page (id) and the point on it coordinates are shown and typed relative to in
    /// this page pane; none, on every other page and in every other page pane: the origin.
    /// One per page pane: a base point set on another page moves there.
    pub base: Option<(u64, P)>,
    /// The next click or typed point sets the base point.
    pub picking_base: bool,
    /// Step of the arrow keys (mm); none: the grid size.
    pub increment: Option<f32>,
    /// The status bar shows coordinates in steps of the grid instead of mm.
    pub grid_units: bool,
    /// The text of the coordinate entry window while it is open.
    pub entry: Option<String>,
    /// The field of the coordinate entry window takes the keys in its next frame.
    pub entry_focus: bool,
    /// Enter on the empty field of the window: the editor finishes the wire or shape.
    pub finish: bool,
    /// The project measures in inches (`openecraft_core::us`): shown and typed in inches.
    pub inches: bool,
}

/// `v` with `decimals` places: a value the formatting rounds to zero shows as 0, never -0.
fn shown(v: f32, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    match s.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_string(),
        _ => s,
    }
}

impl Coords {
    /// The base point on page `page`: none on every other page.
    pub fn base_on(&self, page: u64) -> Option<P> {
        self.base.filter(|(id, _)| *id == page).map(|(_, q)| q)
    }

    /// The point coordinates on page `page` start from: its base point or the origin.
    pub fn origin(&self, page: u64) -> P {
        self.base_on(page).unwrap_or_default()
    }

    /// Sets the base point of page `page`, the one of this page pane (a base point on another
    /// page goes); the page origin is no base point of its own.
    pub fn set_base(&mut self, page: u64, q: P) {
        self.base = (q != P::default()).then_some((page, q));
        self.picking_base = false;
    }

    /// Opens the coordinate entry window with an empty field that takes the keys.
    pub fn open_entry(&mut self) {
        self.entry = Some(String::new());
        self.entry_focus = true;
    }

    /// Forgets what belongs to the project shown: the base point, picking it and the window.
    pub fn project_replaced(&mut self) {
        self.base = None;
        self.picking_base = false;
        self.entry = None;
        self.finish = false;
    }

    /// The step of the arrow keys with grid size `grid`.
    pub fn increment(&self, grid: f32) -> f32 {
        self.increment.filter(|i| i.is_finite() && *i > 0.0).unwrap_or(grid)
    }

    /// `q` on page `page` relative to its base point, in mm or in steps of `grid`.
    pub fn relative(&self, page: u64, q: P, grid: f32) -> (f32, f32) {
        let d = q - self.origin(page);
        if self.grid_units && grid > 0.0 { (d.x / grid, d.y / grid) } else { (d.x, d.y) }
    }

    /// The position `q` on page `page` as the status bar shows it (`wide`: with labels and
    /// unit); `Δ` marks coordinates relative to a base point other than the origin.
    pub fn readout(&self, page: u64, q: Option<P>, grid: f32, wide: bool) -> String {
        let Some(q) = q else { return "x –  y –".to_string() };
        let (x, y) = self.relative(page, q, grid);
        let delta = if self.base_on(page).is_some() { "Δ " } else { "" };
        if self.inches && !(self.grid_units && grid > 0.0) {
            let (x, y) = (x / INCH, y / INCH);
            return if wide { format!("{delta}x {:>7}  y {:>7} in", shown(x, 2), shown(y, 2)) } else { format!("{delta}{} / {}", shown(x, 2), shown(y, 2)) };
        }
        match (wide, self.grid_units && grid > 0.0) {
            (true, false) => format!("{delta}x {:>7}  y {:>7} mm", shown(x, 1), shown(y, 1)),
            (true, true) => format!("{delta}x {:>6}  y {:>6} × {grid} mm", shown(x, 2), shown(y, 2)),
            (false, false) => format!("{delta}{} / {}", shown(x, 0), shown(y, 0)),
            (false, true) => format!("{delta}{} / {} ×{grid}", shown(x, 1), shown(y, 1)),
        }
    }

    /// The base point of page `page` as the coordinate window shows it: one decimal like
    /// the status bar.
    pub fn base_text(&self, page: u64) -> Option<(String, String)> {
        if self.inches {
            self.base_on(page).map(|b| (shown(b.x / INCH, 2), shown(b.y / INCH, 2)))
        } else {
            self.base_on(page).map(|b| (shown(b.x, 1), shown(b.y, 1)))
        }
    }

    /// A point typed on page `page` ([`arrange::parse_point`]), always in mm, also while the
    /// status bar counts in grid steps: `x y` and `length<angle` from the base point (also
    /// while a new base point is picked: what the status bar showed), `@dx dy` and
    /// `@length<angle` from `last`, and with `!` before them `x y` and `length<angle` from
    /// the page origin.
    pub fn parse(&self, page: u64, text: &str, last: Option<P>) -> Option<P> {
        let t = text.trim();
        let (on_page, t) = match t.strip_prefix('!') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, t),
        };
        // In inches the whole entry is read in inches: `last` too, and the point found.
        let q = if self.inches { arrange::parse_point(t, last.map(|l| l * (1.0 / INCH)))? * INCH } else { arrange::parse_point(t, last)? };
        let q = if on_page || t.starts_with('@') { q } else { q + self.origin(page) };
        (q.x.is_finite() && q.y.is_finite()).then_some(q)
    }

    /// The settings of the user another editor takes over (increment, grid units); the
    /// base point stays with the page pane it was set in.
    pub fn take_settings(&mut self, from: &Coords) {
        self.increment = from.increment;
        self.grid_units = from.grid_units;
    }

    /// Another editor becomes the one worked in: it takes over picking the base point and
    /// the coordinate window, as it takes over the tool (the settings come with
    /// [`Coords::take_settings`]).
    pub fn hand_over(&mut self, to: &mut Coords) {
        to.picking_base = std::mem::take(&mut self.picking_base);
        to.entry = self.entry.take();
        to.entry_focus = std::mem::take(&mut self.entry_focus);
        to.finish = std::mem::take(&mut self.finish);
    }
}

#[cfg(test)]
mod tests;
