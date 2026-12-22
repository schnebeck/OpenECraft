//! The Connections pane (roadmap 2.41 PR 5, `docs/roadmap/plans/2-41-views.md`): the numbering
//! units of the shipped view `connections`, from [`Session::view`], which builds them once per
//! analysis. The view is asked again only when the analysis or the filter changed
//! ([`ConnectionsPane::update`]), so an idle frame evaluates no row; only the lines on screen are
//! drawn.

use super::*;
use openecraft_api::Plugins;
use openecraft_view::{TreeNode, ViewParams, WireUnit};

/// The shipped view the pane shows.
pub const VIEW: &str = "connections";

/// What the lines were made for.
#[derive(Clone, Debug, PartialEq)]
struct Stamp {
    analysis: u64,
    filter: String,
}

/// The Connections pane: the filter and the numbering units it keeps.
#[derive(Default)]
pub struct ConnectionsPane {
    pub filter: String,
    /// Drawn since the last [`ConnectionsPane::update`]: a hidden pane asks for nothing.
    shown: bool,
    /// What the view was last asked for, also when it could not be had: the error holds until
    /// something changes.
    asked: Option<Stamp>,
    kept: Option<Vec<WireUnit>>,
    error: Option<String>,
}

/// What a click in the pane asks for.
#[derive(Default)]
pub struct ConnectionsOut {
    /// A wire: the page and its id.
    pub jump: Option<(usize, u64)>,
    /// The wires of a unit, to select those on the page shown.
    pub select: Option<Vec<(usize, u64)>>,
    /// The wire in whose middle a connection definition point is placed.
    pub define: Option<(usize, u64)>,
}

/// The rows of `node` and the groups below it, in their order.
fn rows_of(node: &TreeNode, out: &mut Vec<usize>) {
    out.extend(&node.rows);
    node.children.iter().for_each(|c| rows_of(c, out));
}

impl ConnectionsPane {
    fn stamp(&self, session: &Session) -> Stamp {
        Stamp { analysis: session.analysis.id, filter: self.filter.clone() }
    }

    /// Whether the units are those of the analysis and the filter of the moment.
    pub fn is_current(&self, session: &Session) -> bool {
        self.asked.as_ref().is_some_and(|s| *s == self.stamp(session))
    }

    /// The units shown, in their order.
    pub fn units(&self) -> &[WireUnit] {
        self.kept.as_deref().unwrap_or(&[])
    }

    /// Brings the units up to date, if the pane was drawn since the last call; before the panes
    /// are drawn, while the index is in the session.
    pub fn update(&mut self, session: &mut Session, plugins: &Plugins) {
        if !std::mem::take(&mut self.shown) || self.is_current(session) {
            return;
        }
        self.asked = Some(self.stamp(session));
        let params = ViewParams { inputs: [("text".to_string(), self.filter.clone())].into(), ..Default::default() };
        match session.view(plugins, VIEW, &params) {
            Ok((tree, rows)) => {
                let mut shown = Vec::new();
                rows_of(&tree, &mut shown);
                let units = shown.into_iter().filter_map(|i| rows.rows[i].unit().cloned()).collect();
                self.kept = Some(units);
                self.error = None;
            }
            Err(e) => {
                self.kept = None;
                self.error = Some(e);
            }
        }
    }

    /// The filter and the lines on screen; `can_define`: the command that places a connection
    /// definition point is there.
    pub fn ui(&mut self, ui: &mut egui::Ui, session: &Session, can_define: bool) -> ConnectionsOut {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            let w = ui.available_width().max(80.0);
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr("Filter connections…")).desired_width(w));
        });
        self.shown = true;
        if !self.is_current(session) {
            // The units follow in the next frame (`update`).
            ui.ctx().request_repaint();
        }
        let mut out = ConnectionsOut::default();
        if let Some(e) = &self.error {
            ui.label(e.as_str());
        }
        let units = self.units();
        ui.weak(tr_fmt!("{} connections", units.len()));
        let row_h = ui.spacing().interact_size.y.max(20.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row_h, units.len(), |ui, range| {
            for unit in &units[range] {
                let first = unit.wires[0];
                let r = ui.add(egui::Button::selectable(false, RichText::new(unit.title()).monospace()).truncate());
                if r.clicked() {
                    out.jump = Some(first);
                }
                r.context_menu(|ui| {
                    if ui.button(tr("Show")).clicked() {
                        out.jump = Some(first);
                    }
                    if ui.button(tr("Select wires on this page")).clicked() {
                        out.select = Some(unit.wires.clone());
                    }
                    if ui.add_enabled(can_define, egui::Button::new(tr("Place connection definition point"))).on_hover_text(tr("In the middle of the first wire")).on_disabled_hover_text(tr("The plugin of this command is switched off")).clicked() {
                        out.define = Some(first);
                    }
                });
            }
        });
        out
    }
}

#[cfg(test)]
mod tests;
