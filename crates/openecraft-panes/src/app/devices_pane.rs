//! The Devices pane (roadmap 2.41 PR 3, `docs/roadmap/plans/2-41-views.md`): the devices of a
//! shipped device view, from [`Session::view`], as lines of one height of which only those on
//! screen are drawn. The view is asked again only when the project, the filter, the work area or
//! the language changed ([`DevicesPane::update`]), so an idle frame evaluates no row; the titles
//! and places of a device are made only for its lines on screen.

use super::*;
use egui::collapsing_header::CollapsingState;
use egui::{Id, Rect, Response, Sense};
use openecraft_api::Plugins;
use openecraft_core::properties::Object;
use openecraft_core::structure;
use openecraft_ui::tree::TreeKey;
use openecraft_view::{TreeNode, ViewParams};

/// A line of the pane.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// A group of the view, open or not.
    Group { depth: usize, id: Id, title: String, open: bool },
    /// The row `row` of the view, a device; open, its places follow.
    Device { depth: usize, id: Id, row: usize, structured: bool, open: bool },
    /// The place `place` of the device of the row `row`.
    Place { depth: usize, row: usize, place: usize },
}

/// What the lines were made for.
#[derive(Clone, Debug, PartialEq)]
struct Stamp {
    generation: u64,
    filter: String,
    by_type: bool,
    area: String,
    lang: openecraft_i18n::Lang,
}

/// The view as last asked for.
struct Kept {
    tree: TreeNode,
    /// The devices of the rows of the view.
    tags: Vec<String>,
    lines: Vec<Line>,
}

/// The Devices pane: the filter, the grouping chosen and the lines of the view.
#[derive(Default)]
pub struct DevicesPane {
    pub filter: String,
    /// The devices by their type instead of their structure.
    pub by_type: bool,
    /// Drawn since the last [`DevicesPane::update`]: a hidden pane asks for nothing.
    shown: bool,
    /// What the view was last asked for, also when it could not be had: the error holds until
    /// something changes.
    asked: Option<Stamp>,
    kept: Option<Kept>,
    error: Option<String>,
    /// The node `*` was pressed on: it opens the nodes below when the lines are made again.
    expand_all: Option<Id>,
}

/// What a click in the pane asks for.
#[derive(Default)]
pub struct DevicesOut {
    /// A place: the page and the symbol.
    pub jump: Option<(usize, u64)>,
    pub menu: Option<(String, drawing_ui::DeviceAction)>,
}

/// The id the ids of the lines are made from.
fn root_id() -> Id {
    Id::unique("devices_pane")
}

impl DevicesPane {
    /// The shipped view the pane shows.
    pub fn view_name(&self) -> &'static str {
        if self.by_type {
            "devices_by_type"
        } else {
            "devices_by_structure"
        }
    }

    fn stamp(&self, session: &Session, area: &str) -> Stamp {
        Stamp { generation: session.prj.generation(), filter: self.filter.clone(), by_type: self.by_type, area: area.to_string(), lang: openecraft_i18n::lang() }
    }

    /// Whether the lines are those of the project, the filter, the work area `area` and the
    /// language of the moment.
    pub fn is_current(&self, session: &Session, area: &str) -> bool {
        self.asked.as_ref().is_some_and(|s| *s == self.stamp(session, area))
    }

    /// Brings the lines up to date, if the pane was drawn since the last call; before the panes
    /// are drawn, while the index is in the session. `area` is the name of the work area.
    pub fn update(&mut self, ctx: &egui::Context, session: &mut Session, plugins: &Plugins, area: &str) {
        if !std::mem::take(&mut self.shown) || self.is_current(session, area) {
            return;
        }
        self.asked = Some(self.stamp(session, area));
        let input = plugins.view_of(&session.prj, self.view_name()).and_then(|def| def.inputs.first().map(|i| i.name.clone()));
        let work = session.prj.structures.work_area(area).cloned();
        let params = ViewParams { inputs: input.map(|i| (i, self.filter.clone())).into_iter().collect(), area: work.as_ref(), current: None };
        match session.view(plugins, self.view_name(), &params) {
            Ok((tree, rows)) => {
                let tags = rows.rows.iter().map(|r| if let Object::Device(t) = &r.object { t.clone() } else { String::new() }).collect();
                let mut kept = Kept { tree, tags, lines: Vec::new() };
                kept.lines = self.lines(ctx, &session.prj, &session.index, &kept.tree, &kept.tags);
                self.kept = Some(kept);
                self.error = None;
            }
            Err(e) => {
                self.kept = None;
                self.error = Some(e);
            }
        }
    }

    /// The lines of `tree` with the groups and devices open as `ctx` keeps them; those below the
    /// node of `*` are opened.
    fn lines(&mut self, ctx: &egui::Context, prj: &Project, idx: &Index, tree: &TreeNode, tags: &[String]) -> Vec<Line> {
        let all = self.expand_all.take();
        let mut opened = Vec::new();
        let mut open = |id: Id, default: bool, below: bool| {
            if below {
                opened.push(id);
            }
            below || CollapsingState::load_with_default_open(ctx, id, default).is_open()
        };
        let mut out = Vec::new();
        push_lines(&mut out, &mut open, prj, idx, tree, tags, root_id(), 0, all, false);
        for id in opened {
            let mut state = CollapsingState::load_with_default_open(ctx, id, true);
            state.set_open(true);
            state.store(ctx);
        }
        out
    }

    /// The toolbar and the lines on screen. `placing`: the device being placed, `selected` the one
    /// selected, scrolled to when `scroll`.
    #[allow(clippy::too_many_arguments)]
    pub fn ui(&mut self, ui: &mut egui::Ui, session: &Session, idx: &Index, area: &str, placing: Option<&str>, selected: Option<&str>, scroll: bool) -> DevicesOut {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            openecraft_ui::ui_kit::row_from_right(ui, |ui| {
                if icons::toggle_button(ui, Icon::Parts, tr("Group the devices by their type (%, the type number of their part)"), self.by_type).clicked() {
                    self.by_type = !self.by_type;
                }
                let w = ui.available_width().max(80.0);
                ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr("Filter devices…")).desired_width(w));
            });
        });
        self.shown = true;
        if !self.is_current(session, area) {
            // The lines follow in the next frame (`update`).
            ui.ctx().request_repaint();
        }
        let mut out = DevicesOut::default();
        if let Some(e) = &self.error {
            ui.label(e.as_str());
        }
        if idx.devices.is_empty() {
            ui.weak(tr("No devices yet. Pick a symbol in the Insert center and click into the page."));
        }
        let Some(kept) = &self.kept else { return out };
        let prj = &session.prj;
        let row_h = row_height(ui);
        let mut changed = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row_h, kept.lines.len(), |ui, range| {
            let at = selected.filter(|_| scroll).and_then(|sel| kept.lines.iter().position(|l| matches!(l, Line::Device { row, .. } if kept.tags[*row] == sel)));
            if let Some(i) = at {
                let step = row_h + ui.spacing().item_spacing.y;
                let top = ui.max_rect().top() + (i as f32 - range.start as f32) * step;
                ui.scroll_to_rect(Rect::from_min_size(egui::pos2(ui.max_rect().left(), top), egui::vec2(ui.max_rect().width(), row_h)), None);
            }
            let shown = Shown { prj, idx, tags: &kept.tags, placing, selected };
            for line in &kept.lines[range] {
                if let Some(c) = shown.line(ui, row_h, line, &mut out) {
                    changed = Some(c);
                }
            }
        });
        if let Some(all) = changed {
            self.expand_all = all;
            let kept = self.kept.take().expect("kept above");
            let lines = self.lines(ui.ctx(), prj, idx, &kept.tree, &kept.tags);
            self.kept = Some(Kept { lines, ..kept });
        }
        out
    }
}

/// Adds the lines of the rows and groups of `node` at `depth`; the ids of its lines are made from
/// `id`. `open` gives whether a node is open by its id, whether it is open at first and whether it
/// is below the node of `*` (`all`).
#[allow(clippy::too_many_arguments)]
fn push_lines(out: &mut Vec<Line>, open: &mut dyn FnMut(Id, bool, bool) -> bool, prj: &Project, idx: &Index, node: &TreeNode, tags: &[String], id: Id, depth: usize, all: Option<Id>, below: bool) {
    for &row in &node.rows {
        let dev = id.with(&tags[row]);
        let is_open = open(dev, false, below);
        out.push(Line::Device { depth, id: dev, row, structured: node.structured, open: is_open });
        if is_open {
            let n = idx.devices.get(&tags[row]).map_or(0, |d| openecraft_view::places(prj, d).len());
            out.extend((0..n).map(|place| Line::Place { depth: depth + 1, row, place }));
        }
    }
    for c in &node.children {
        let group = id.with(&c.key);
        let is_open = open(group, true, below);
        out.push(Line::Group { depth, id: group, title: c.title.clone(), open: is_open });
        if is_open {
            push_lines(out, open, prj, idx, c, tags, group, depth + 1, all, below || all == Some(group));
        }
    }
}

/// The height of a line: that of a collapsing header.
fn row_height(ui: &egui::Ui) -> f32 {
    let text = ui.text_style_height(&egui::TextStyle::Monospace).max(ui.text_style_height(&egui::TextStyle::Button));
    (text + 2.0 * ui.spacing().button_padding.y).max(ui.spacing().interact_size.y)
}

/// What the lines on screen are drawn with.
struct Shown<'a> {
    prj: &'a Project,
    idx: &'a Index,
    tags: &'a [String],
    placing: Option<&'a str>,
    selected: Option<&'a str>,
}

impl Shown<'_> {
    /// Draws `line`; gives `Some` when a node was opened or closed (`Some(Some(id))`: by `*` on `id`).
    fn line(&self, ui: &mut egui::Ui, row_h: f32, line: &Line, out: &mut DevicesOut) -> Option<Option<Id>> {
        let (Line::Group { depth, .. } | Line::Device { depth, .. } | Line::Place { depth, .. }) = *line;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), Sense::hover());
        let rect = rect.with_min_x((rect.left() + depth as f32 * ui.spacing().indent).min(rect.right()));
        match line {
            Line::Group { id, title, open, .. } => header(ui, rect, *id, *open, true, RichText::new(title).strong().into()).1,
            Line::Device { id, row, structured, open, .. } => {
                let tag = &self.tags[*row];
                let title = openecraft_view::device_title(self.prj, tag, *structured);
                let is_placing = self.placing == Some(tag.as_str());
                let title = if is_placing { format!("{title}  ✏") } else { title };
                let mut text = RichText::new(title).monospace().strong();
                if is_placing {
                    text = text.color(openecraft_shell::style::tones(ui.visuals()).accent_fg);
                }
                if self.selected == Some(tag.as_str()) {
                    text = text.background_color(ui.visuals().selection.bg_fill);
                }
                let (response, changed) = header(ui, rect, *id, *open, false, text.into());
                // A device with further designations is shown in several groups.
                let further = structure::further_designations(self.prj, tag);
                let response = if further.is_empty() { response } else { response.on_hover_text(format!("{tag}\n{}", further.join("\n"))) };
                response.context_menu(|ui| {
                    if let Some(a) = drawing_ui::device_menu(ui, is_placing) {
                        out.menu = Some((tag.clone(), a));
                    }
                });
                changed
            }
            Line::Place { row, place, .. } => {
                let place = self.idx.devices.get(&self.tags[*row]).and_then(|d| openecraft_view::places(self.prj, d).into_iter().nth(*place))?;
                let link = ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| ui.link(place.text(tr)));
                if link.inner.clicked() {
                    out.jump = Some((place.loc.page, place.loc.sym_id));
                }
                None
            }
        }
    }
}

/// The header of a node in `rect`, drawn like a collapsing header: a click opens or closes it, and
/// it answers the keys of a tree ([`openecraft_ui::tree::row_keys`]). Gives `Some` when it was
/// opened or closed, `Some(Some(id))` by `*`.
fn header(ui: &mut egui::Ui, rect: Rect, id: Id, open: bool, default_open: bool, text: egui::WidgetText) -> (Response, Option<Option<Id>>) {
    let mut response = ui.interact(rect, id, Sense::click());
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
    if response.clicked() {
        state.toggle(ui);
        state.store(ui.ctx());
        response.mark_changed();
    }
    let indent = ui.spacing().indent;
    let galley = text.into_galley(ui, Some(egui::TextWrapMode::Truncate), (rect.width() - indent).max(0.0), egui::TextStyle::Button);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::DisclosureTriangle, ui.is_enabled(), galley.text()));
    ui.ctx().accesskit_node_builder(id, |node| node.set_expanded(state.is_open()));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact_selectable(&response, false);
        if ui.visuals().collapsing_header_frame {
            ui.painter().add(egui::epaint::RectShape::new(rect.expand(visuals.expansion), visuals.corner_radius, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside));
        }
        let (mut icon_rect, _) = ui.spacing().icon_rectangles(rect);
        icon_rect.set_center(egui::pos2(rect.left() + indent / 2.0, rect.center().y));
        egui::collapsing_header::paint_default_icon(ui, if state.is_open() { 1.0 } else { 0.0 }, &response.clone().with_new_rect(icon_rect));
        ui.painter().galley(egui::pos2(rect.left() + indent, rect.center().y - galley.size().y / 2.0), galley, visuals.text_color());
    }
    let key = openecraft_ui::tree::row_keys(ui, &response);
    let now = CollapsingState::load_with_default_open(ui.ctx(), id, default_open).is_open();
    let changed = match key {
        Some(TreeKey::ExpandAll) => Some(Some(id)),
        _ => (now != open).then_some(None),
    };
    (response, changed)
}

#[cfg(test)]
mod tests;
