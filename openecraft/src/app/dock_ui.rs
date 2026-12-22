use super::*;
use crate::dock::{self, Pane, ToolPane};
use crate::page_views::Place;
use openecraft_core::engine::Origin;
use openecraft_core::text_fields;
pub(crate) use openecraft_panes::app::dock_ui::*;


impl App {
    /// The panes of the workspace as the user arranged them.
    pub(super) fn docked(&mut self, ui: &mut egui::Ui, idx: &Index) {
        let edges = self.edge_tabs(ui);
        let mut tree = std::mem::replace(&mut self.dock, egui_tiles::Tree::empty(egui::Id::unique("dock_swap")));
        let request = self.tree_ui(ui, idx, &mut tree, None);
        if tree.root().is_none() || dock::panes(&tree).is_empty() {
            tree = dock::default_tree_for(self.workspace);
        }
        self.dock = tree;
        // A click on a tab shows another document: keys and the status bar follow it.
        if !self.floating.contains(&self.active_doc) && self.shell.windows.find(self.active_doc).is_none() {
            self.active_doc = dock::shown_document(&self.dock, self.active_doc);
        }
        if let Some(r) = request {
            self.pane_request(r, None);
        }
        self.edge_peek(ui.ctx(), idx, edges);
    }

    /// Draws a tree of panes: the main window's (`host` `None`) or a window's of panes.
    pub(super) fn tree_ui(&mut self, ui: &mut egui::Ui, idx: &Index, tree: &mut egui_tiles::Tree<Pane>, host: Option<u32>) -> Option<PaneRequest> {
        // In a window every pane can be closed: the main window keeps the documents.
        let documents = if host.is_some() { 2 } else { dock::panes(tree).iter().filter(|p| p.is_document()).count() };
        let windows = self.shell.windows.ids();
        let was = self.in_dock;
        self.in_dock = true;
        let mut behavior = Docked { app: self, idx, request: None, documents, compact: Vec::new(), room: Vec::new(), host, windows };
        // The frame between the panes: each pane a card of its own.
        let tones = crate::style::tones(ui.visuals());
        egui::Frame::new().fill(tones.frame).inner_margin(PANE_GAP / 2.0).show(ui, |ui| tree.ui(&mut behavior, ui));
        let request = behavior.request.take();
        self.in_dock = was;
        // egui_tiles shows the grab hand over tabs, which Windows draws as the move cross.
        ui.ctx().output_mut(|o| {
            if o.cursor_icon == egui::CursorIcon::Grab {
                o.cursor_icon = egui::CursorIcon::Default;
            }
        });
        request
    }

    /// Does what the pane menu of the main window (`host` `None`) or of a window of
    /// panes asked for.
    pub(super) fn pane_request(&mut self, request: PaneRequest, host: Option<u32>) {
        match request {
            PaneRequest::Show(p) => self.show_pane(p),
            PaneRequest::Float(p) => {
                dock::close(&mut self.dock, p);
                if dock::find(&self.dock, p).is_none() {
                    self.shell.placement.set(p, true);
                    self.show_pane(p);
                }
            }
            // The page is never closed: its window's close button puts it back.
            PaneRequest::Close(Pane::Page) if host.is_some() => {
                self.shell.windows.back(&mut self.dock, Pane::Page);
                self.show_pane(Pane::Page);
            }
            PaneRequest::Close(p) if host.is_some() => self.shell.windows.remove(p),
            PaneRequest::Close(p) => dock::close(&mut self.dock, p),
            PaneRequest::Help(p) => self.help_for(p),
            PaneRequest::AddNew(p, new) => {
                let tree = match host {
                    None => Some(&mut self.dock),
                    Some(id) => self.shell.windows.get_mut(id).map(|w| &mut w.tree),
                };
                if let Some(tree) = tree {
                    dock::add_beside(tree, p, new);
                }
            }
            PaneRequest::Split(p, dir) => {
                let tree = match host {
                    None => Some(&mut self.dock),
                    Some(id) => self.shell.windows.get_mut(id).map(|w| &mut w.tree),
                };
                if let Some(tree) = tree {
                    dock::split(tree, p, dir);
                }
            }
            PaneRequest::NewWindow(p) => self.open_in_window(p),
            PaneRequest::MoveTo(p, id) => {
                if self.shell.windows.move_to(&mut self.dock, p, id) {
                    self.raise_window = Some(id);
                }
            }
            PaneRequest::Back(p) => {
                self.shell.windows.back(&mut self.dock, p);
                self.show_pane(p);
            }
            PaneRequest::Hide(p) => self.hide_pane(p),
        }
    }

    /// Panes shown as windows, opening at the right of the editor; Dock puts them into
    /// the workspace (and they open docked from then on).
    pub(super) fn floating_panes(&mut self, ctx: &egui::Context) {
        if self.closed {
            // Without a project the panes of the project wait; the windows of panes too, so
            // that their free panes float (`show_pane`).
            self.floating.retain(|p| !crate::commands::pane_needs_project(*p) && dock::find(&self.dock, *p).is_none());
        } else {
            // A pane docked in the workspace switched to is shown there only.
            self.floating.retain(|p| dock::find(&self.dock, *p).is_none() && self.shell.windows.find(*p).is_none() && !self.shell.hidden.contains(*p));
        }
        let idx = std::mem::take(&mut self.session.index);
        let screen = ctx.content_rect();
        for (i, pane) in self.floating.clone().into_iter().enumerate() {
            let mut open = true;
            let mut dock_back = false;
            let mut own_window = false;
            let title = self.pane_title(pane).text().to_string();
            let id = egui::Id::unique(("floating", pane));
            let [w, h] = match pane {
                Pane::Tool(t) => t.window_size(),
                _ => [640.0, 440.0],
            };
            let size = egui::vec2(w.min(screen.width() * 0.9), h.min(screen.height() * 0.8));
            // Over the right side of the editor (the Insert center and the properties),
            // so that the page stays visible; egui keeps where and how large the user
            // left the window.
            let at = egui::pos2(screen.right() - 16.0, screen.top() + 140.0) + egui::vec2(-24.0, 24.0) * (i % 8) as f32;
            if self.raise == Some(pane) {
                self.raise = None;
                ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
            }
            let max = egui::vec2(screen.width() * 0.95, screen.height() * 0.9);
            egui::Window::new(title).id(id).open(&mut open).default_size(size).max_size(max).constrain(true).default_pos(at).pivot(egui::Align2::RIGHT_TOP).show(ctx, |ui| {
                // A pane of a window of panes waits there for a project.
                if !self.closed || self.shell.windows.find(pane).is_none() {
                    ui.horizontal(|ui| {
                        if icons::text_button(ui, Icon::Panes, tr("Dock")).on_hover_text(tr("Put the pane back into the workspace")).clicked() {
                            dock_back = true;
                        }
                        if self.own_windows && icons::text_button(ui, Icon::Float, tr("Open in new window")).on_hover_text(tr("Show the pane in a window of its own, to move to another monitor and maximize")).clicked() {
                            own_window = true;
                        }
                    });
                    ui.separator();
                }
                self.pane_ui(ui, pane, &idx);
            });
            if own_window {
                self.open_in_window(pane);
            } else if !open || dock_back {
                self.floating.retain(|p| *p != pane);
                if !open {
                    // The flag that asked for the pane would open it again next frame.
                    self.forget_request(pane);
                }
                if dock_back {
                    self.shell.placement.set(pane, false);
                    self.show_pane(pane);
                }
            }
        }
        self.session.index = idx;
    }

    /// The content of a pane.
    pub(super) fn pane_content(&mut self, ui: &mut egui::Ui, pane: Pane, idx: &Index) {
        // Clicks make a pane the active one: keys go to the document worked in.
        let pressed = ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(ui.max_rect());
        if pressed {
            self.active_pane = Some(pane);
            self.focus_pane = None;
            if pane.is_document() {
                self.active_doc = pane;
            }
        }
        if self.focus_pane == Some(pane) {
            ui.painter().rect_stroke(ui.max_rect().shrink(1.0), 2.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
        }
        // Without a project the panes of the project stay in their places, empty.
        if self.closed && crate::commands::pane_needs_project(pane) {
            let rect = ui.max_rect();
            if pane.is_document() {
                ui.painter().rect_filled(rect, 0.0, crate::style::tones(ui.visuals()).header);
            }
            let color = ui.visuals().weak_text_color();
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, tr("No project is open"), egui::TextStyle::Body.resolve(ui.style()), color);
            ui.allocate_rect(rect, egui::Sense::hover());
            return;
        }
        match pane {
            Pane::Page | Pane::PageView(_) => {
                let back = self.enter_page_view(pane, pressed);
                self.page_pane(ui, idx);
                self.leave_page_view(back);
            }
            Pane::Project(_) => self.page_pane(ui, idx),
            Pane::LayoutView => self.layout_view_pane(ui),
            Pane::WiringWorkbench => self.wiring_workbench_pane(ui),
            Pane::LightingView => {
                if let Some(e) = super::lighting_ui::lighting_view_pane(&mut self.session, &self.plugins, &mut self.lighting, ui) {
                    self.notify_error(ui.ctx(), e);
                }
            }
            pane => {
                egui::Frame::new().inner_margin(4).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    match pane {
                        Pane::Navigator(tab) => self.navigator(ui, idx, tab),
                        Pane::Library => self.insert_center_pane(ui),
                        Pane::Properties => {
                            egui::ScrollArea::vertical().id_salt("props").auto_shrink([false, false]).show(ui, |ui| self.properties(ui, idx));
                        }
                        Pane::LayoutSpaces => self.layout_spaces_pane(ui),
                        Pane::LayoutProperties => self.layout_properties_pane(ui),
                        Pane::WiringChecklist => self.wiring_checklist_pane(ui),
                        Pane::Tool(t) => self.tool_pane(ui, t),
                        Pane::Page | Pane::PageView(_) | Pane::Project(_) | Pane::LayoutView | Pane::WiringWorkbench | Pane::LightingView => {}
                    }
                });
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn tool_pane(&mut self, ui: &mut egui::Ui, t: ToolPane) {
        use ToolPane as T;
        match t {
            // Only the main window's stand-in while the page is in a window of its own
            // (`PaneWindows::keep_document`); dropped from stored arrangements.
            T::Start => self.start_page(ui),
            T::Help => self.help_pane(ui),
            T::Reports => self.reports_pane(ui),
            T::Tables => {
                let out = super::tables_ui::tables_pane(&mut self.session, &mut self.tables_ui, ui);
                let ctx = ui.ctx().clone();
                if let Some((name, csv)) = out.csv {
                    self.export(&ctx, name, ("CSV", "csv"), csv);
                }
                if let Some((name, bytes)) = out.xlsx {
                    self.export_bytes(&ctx, name, ("Excel", "xlsx"), &bytes);
                }
                if let Some(kind) = out.import {
                    self.io.open(&ctx, Purpose::Table(kind));
                }
                for n in out.notices {
                    self.notify(&ctx, n);
                }
                if let Some((page, id)) = out.jump {
                    self.goto(page, id);
                }
            }
            T::Find => {
                let out = super::find_ui::find_pane(&mut self.session, &mut self.find_ui, ui);
                if let Some(n) = out.notice {
                    self.notify(&ui.ctx().clone(), n);
                }
                if let Some((p, id)) = out.jump {
                    self.goto(p, id);
                }
                if let Some(pane) = out.show {
                    self.show_pane(pane);
                }
            }
            T::PageProperties => self.page_properties_pane(ui),
            T::Cables => {
                let out = super::cables_ui::cables_pane(&mut self.session, &self.parts_db, ui);
                let ctx = ui.ctx().clone();
                for e in out.errors {
                    self.notify_error(&ctx, e);
                }
                if out.overview {
                    self.report_kind = ReportKind::CableOverview.into();
                    self.show_reports = true;
                }
            }
            T::Potentials => {
                if super::potentials_ui::potentials_pane(&mut self.session, ui) {
                    self.report_kind = ReportKind::PotentialList.into();
                    self.show_reports = true;
                }
            }
            T::ConnectionClasses => {
                use openecraft_panes::app::connection_classes_ui as classes;
                if let Some(asked) = classes::connection_classes_pane(&mut self.session, ui) {
                    let step = asked.step;
                    self.ask_next_revision("edit_connection_classes", asked.refusal, move |prj| classes::apply_step(prj, &step));
                }
            }
            T::TerminalStrips => self.strips_pane(ui),
            T::Plugs => {
                let out = super::plugs_ui::plugs_pane(&mut self.session, &self.plugins, &mut self.plugs_ui, ui);
                if out.diagram {
                    self.report_kind = ReportKind::PlugDiagram.into();
                    self.show_reports = true;
                }
                if let Some((page, id)) = out.jump {
                    self.goto(page, id);
                }
                if let Some(e) = out.error {
                    self.notify_error(ui.ctx(), e);
                }
            }
            T::PlcOverview => self.plc_overview_pane(ui),
            T::PlcHardware => self.plc_hw_pane(ui),
            T::Macros => self.macros_pane(ui),
            T::Harnesses => {
                let mut out = super::harness_ui::harness_pane(&mut self.session, &self.plugins, &mut self.harness_ui, ui);
                let ctx = ui.ctx().clone();
                for e in out.errors.drain(..) {
                    self.notify_error(&ctx, e);
                }
                if out.report {
                    self.report_kind = openecraft_core::model::ReportKind::HarnessData.into();
                    self.show_reports = true;
                }
                self.harness_outputs(&ctx, &mut out);
                if let Some((name, tag)) = out.export {
                    if let Some(e) = self.plugins.exporter(name).cloned() {
                        let mut args = serde_json::Map::new();
                        if let Some(tag) = tag {
                            args.insert("harness".into(), tag.into());
                        }
                        self.run_exporter_with(&ctx, &e, None, args);
                    }
                }
            }
            T::FieldWiring => self.field_pane(ui),
            T::Buildings => self.buildings_pane(ui),
            T::Revisions => {
                let user = self.user_name();
                let out = super::revisions_ui::revisions_pane(&mut self.session, &mut self.revisions_ui, &user, &mut self.editor.show_revision_marks, ui);
                let ctx = ui.ctx().clone();
                match out.notice {
                    Some(Ok(msg)) => self.notify(&ctx, msg),
                    Some(Err(e)) => self.notify_error(&ctx, e),
                    None => {}
                }
                if let Some((pg, id)) = out.jump {
                    self.goto(pg, id);
                }
                if out.overview {
                    self.report_kind = ReportKind::RevisionOverview.into();
                    self.show_reports = true;
                }
            }
            T::Compare => {
                let user = self.user_name();
                if self.compare_ui.runner.is_none() && openecraft_ui::io::threads() {
                    self.compare_ui.runner = Some(crate::jobs::runner(ui.ctx()));
                }
                let out = super::compare_ui::compare_pane(&mut self.session, &mut self.compare_ui, &user, ui);
                let ctx = ui.ctx().clone();
                if out.open_file {
                    self.io.open(&ctx, Purpose::Compare);
                }
                if let Some(n) = out.notice {
                    self.notify(&ctx, n);
                }
                for e in out.errors {
                    self.notify_error(&ctx, e);
                }
                if let Some(pi) = out.jump {
                    self.goto(pi, 0);
                }
            }
            T::LibraryItems => super::library_items_ui::library_items_pane(&self.session, &mut self.library_items, ui),
            T::ImportPreview => {
                let out = super::import_preview_ui::import_preview_pane(&mut self.session, &mut self.import_preview, ui);
                let ctx = ui.ctx().clone();
                if out.open_file {
                    self.io.open(&ctx, Purpose::ImportInto);
                }
                if let Some(n) = out.notice {
                    self.notify_ok(&ctx, n);
                }
                for e in out.errors {
                    self.notify_error(&ctx, e);
                }
            }
            T::ChangeRequests => {
                let user = self.user_name();
                let out = super::requests_ui::requests_pane(&mut self.session, &mut self.requests_ui, &user, ui);
                let ctx = ui.ctx().clone();
                for e in out.errors {
                    self.notify_error(&ctx, e);
                }
                if out.import {
                    self.io.open(&ctx, Purpose::ChangeRequests);
                }
                if let Some((name, filter, content)) = out.export {
                    self.export(&ctx, name, filter, content);
                }
                if let Some(pi) = out.jump {
                    self.goto_page(pi, 0);
                }
                if let Some(hit) = out.review {
                    self.review_ui.select(Some(hit));
                    self.show_tab(LeftTab::Review);
                }
            }
            T::Preplanning => {
                let out = super::preplanning_ui::preplanning_pane(&mut self.session, &self.plugins, &mut self.preplanning_ui, &self.macro_lib, ui);
                let ctx = ui.ctx().clone();
                if out.import {
                    self.io.open(&ctx, Purpose::Preplanning);
                }
                if let Some((name, filter, bytes)) = out.export {
                    self.export_bytes(&ctx, name, filter, &bytes);
                }
            }
            T::SingleLine => {
                if let Some((page, id)) = super::singleline_ui::singleline_pane(&mut self.session, &mut self.singleline_ui, ui) {
                    self.goto(page, id);
                }
            }
            T::Process => {
                let out = super::process_ui::process_pane(&mut self.session, &self.plugins, &mut self.process_ui, ui);
                if let Some(k) = out.report {
                    self.report_kind = k;
                    self.show_reports = true;
                }
                if let Some((page, id)) = out.jump {
                    self.goto(page, id);
                }
            }
            T::Electrical => self.electrical_pane(ui),
            T::Inspection => {
                let user = self.user_name();
                let out = super::inspection_ui::inspection_pane(&mut self.session, &mut self.inspection_ui, &user, ui);
                if let Some((name, bytes)) = out.excel {
                    self.export_bytes(&ui.ctx().clone(), name, ("Excel", "xlsx"), &bytes);
                }
                if out.reports {
                    self.report_kind = ReportKind::InspectionSummary.into();
                    self.show_reports = true;
                }
                if let Some((page, id)) = out.jump {
                    self.goto(page, id);
                }
            }
            T::Integration => {
                let ctx = ui.ctx().clone();
                let out = super::integration_ui::integration_pane(&mut self.session, &self.plugins, &mut self.integration_ui, ui);
                if let Some(e) = out.error {
                    self.notify_error(&ctx, e);
                }
                for a in out.actions {
                    self.integration_action(&ctx, a);
                }
            }
            T::Languages => {
                let translators: Vec<_> = self.plugins.translators().cloned().collect();
                let out = super::languages_ui::languages_pane(&mut self.session, &mut self.languages_ui, &translators, ui);
                let ctx = ui.ctx().clone();
                if let Some(csv) = out.csv {
                    self.export(&ctx, "dictionary.csv".into(), ("CSV", "csv"), csv);
                }
                if out.import_csv {
                    self.io.open(&ctx, Purpose::Dictionary);
                }
                if let Some(l) = out.pdf {
                    self.export_pdf_in(&ctx, &l);
                }
                if let Some(n) = out.notice {
                    self.notify(&ctx, n);
                }
                for e in out.errors {
                    self.notify_error(&ctx, e);
                }
            }
            T::Configurator => self.config_pane(ui),
            T::ProjectTemplate => {
                if super::templates_ui::template_pane(&mut self.session, ui) {
                    self.save_as_template();
                }
            }
            T::Projects => self.projects_pane(ui),
            T::Structure => self.structure_pane(ui),
            T::PropertyDatabase => self.property_db_pane(ui),
            T::SymbolEditor => self.symbol_editor_pane(ui),
            T::Forms => self.forms_pane(ui),
            T::ReportDesigner => {
                let view_only = self.view_only();
                if let Some((page, id)) = super::report_designer_ui::report_designer_pane(&mut self.session, &mut self.report_designer_ui, &self.plugins, self.current, view_only, ui) {
                    self.goto(page, id);
                }
            }
            T::ReportBlocks => {
                let reports = self.report_list("");
                let out = super::report_blocks_ui::report_blocks_pane(&mut self.session, &mut self.report_blocks_ui, &reports, ui);
                let ctx = ui.ctx().clone();
                let notice = out.notice.or_else(|| out.generate.map(|i| self.generate_report_block(i))).or_else(|| out.generate_level.as_ref().map(|l| self.generate_report_level(l)));
                match notice {
                    Some(Ok(msg)) => self.notify(&ctx, msg),
                    Some(Err(e)) => self.notify_error(&ctx, e),
                    None => {}
                }
                if out.generate_all {
                    self.generate_report_blocks(&ctx);
                }
                if out.output_target {
                    self.io.open(&ctx, Purpose::OutputTarget);
                }
            }
            T::Parts => self.parts_pane(ui),
            T::DataPortal => self.portal_pane(ui),
            T::ProjectServer => self.remote_pane(ui),
            T::Vault => {
                let ctx = ui.ctx().clone();
                let offers = if self.vault.signed_in { self.vault_offers() } else { Vec::new() };
                for a in super::vault_ui::vault_pane(&mut self.vault, &mut self.vault_ui, &self.session.prj, &self.parts_db, &offers, ui) {
                    self.vault_action(&ctx, a);
                }
            }
            T::Plugins => self.plugins_pane(ui),
            T::PluginCommands => self.plugin_commands_pane(ui),
            T::PluginPanes => {
                if let Some((pg, id)) = super::plugins_ui::plugin_panes(ui, &mut self.plugins_ui, &self.plugins, self.current, &self.session.prj, self.session.prj.generation()) {
                    self.goto(pg, id);
                }
            }
            T::Assistant => self.assistant_pane(ui),
            T::Simulation => self.simulation_pane(ui),
            T::Timing => super::simulation_ui::simulation_timing_pane(&mut self.simulation, ui),
            T::PlcProgram => {
                if super::simulation_ui::simulation_plc_pane(&self.session, &self.plugins, &mut self.simulation, ui) {
                    self.simulation_apply_program(ui.ctx());
                }
            }
            T::Lighting => {
                if let Some(e) = super::lighting_ui::lighting_data_pane(&mut self.session, &self.plugins, &mut self.lighting, ui) {
                    self.notify_error(ui.ctx(), e);
                }
            }
            T::LightingResults => {
                if super::lighting_ui::lighting_results_pane(&mut self.session, &mut self.lighting, ui) {
                    self.show_pane(Pane::LightingView);
                }
            }
            T::LightingYear => {
                let ask = super::lighting_ui::lighting_year_pane(&mut self.session, &self.plugins, &mut self.lighting, ui);
                self.lighting_year_asked(ui.ctx(), ask);
            }
        }
    }

    /// Shows a navigator tab (opens it again if it was closed).
    pub(super) fn show_tab(&mut self, tab: LeftTab) {
        self.show_pane(Pane::Navigator(tab));
    }

    /// Title of a pane's tab; the messages and review tabs count what is open.
    pub(super) fn pane_title(&self, pane: Pane) -> egui::WidgetText {
        match pane {
            // The page tabs below name the page.
            Pane::Page => tr("Page").into(),
            Pane::PageView(n) => match self.view_page_name(n) {
                name if name.is_empty() => tr("Second page").into(),
                name => tr_fmt!("Page {}", name).into(),
            },
            Pane::Project(n) => self.project_label(n).into(),
            Pane::Properties => tr("Properties").into(),
            Pane::Navigator(LeftTab::Check) => {
                let n = self.session.analysis.issues.iter().filter(|i| i.severity == Severity::Error && !i.accepted).count();
                // After a cancelled check the count is of an earlier state.
                if self.session.issues_outdated() {
                    let title = if n > 0 { tr_fmt!("Messages ({})", n) } else { tr("Messages").to_string() };
                    RichText::new(format!("{title} ?")).weak().into()
                } else if n > 0 {
                    RichText::new(tr_fmt!("Messages ({})", n)).color(crate::style::colors(self.dark).error).into()
                } else {
                    tr("Messages").into()
                }
            }
            Pane::Navigator(LeftTab::Review) => {
                let n = self.session.prj.review.live_comments().filter(|c| !c.status.is_done()).count();
                if n > 0 { tr_fmt!("Review ({})", n).into() } else { tr("Review").into() }
            }
            Pane::Tool(ToolPane::Reports) => tr("Reports").into(),
            Pane::Tool(ToolPane::Find) => tr("Find").into(),
            Pane::Tool(ToolPane::Tables) => tr("Edit in table").into(),
            pane => match crate::commands::for_pane(pane) {
                Some(c) => tr(crate::commands::def(c).title).trim_end_matches('…').to_string().into(),
                None => String::new().into(),
            },
        }
    }

    /// The page being edited, with the page tabs above it.
    pub(super) fn page_pane(&mut self, ui: &mut egui::Ui, idx: &Index) {
        let ctx = ui.ctx().clone();
        self.page_tabs_bar(ui);
        let page = self.session.page;
        let locked_by = self.page_locked_by();
        self.editor.read_only = locked_by.is_some() || self.view_only();
        self.editor.read_only_reason = match locked_by {
            Some(user) => tr_fmt!("Locked by {} on the project server – read only", user),
            None if self.remote.viewer() => tr("You may only view this project.").to_string(),
            None if self.edited_in_another_tab() => tr("Another tab of the browser edits this project – read only").to_string(),
            None => String::new(),
        };
        self.editor.review_selected = self.review_ui.selected;
        self.editor.full_crosshair = self.shell.full_crosshair;
        self.simulation_on_page(page);
        // The page is read where it lies; a frame that writes it gives its change as ops, an edit
        // that stays open until the gesture ends (the commit after it makes it one undo step).
        // A drag keeps the copy between its frames, so that a frame of it copies nothing.
        let mut prj = openecraft_core::engine::CopyOnWrite::with_copy(&self.session.prj, self.page_copy.take(&self.session.prj));
        let out = self.editor.ui(ui, &mut prj, page, idx, &self.session.analysis);
        let ops = prj.ops();
        let copy = prj.into_copy().filter(|_| self.editor.busy());
        match self.session.apply_typed(ops) {
            Ok(()) => self.page_copy.keep(&self.session.prj, copy),
            Err(e) => self.notify_failure(&ctx, tr("The change could not be made an undo step and was not made"), e.to_string()),
        }
        self.end_texts_left(&ctx);
        if out.open_properties && matches!(self.editor.tool, Tool::Junction(_)) {
            self.show_symbol_tool_properties();
        } else if out.open_properties && !(out.double_clicked && self.double_click_shows_layout(&ctx)) {
            self.open_properties(&ctx);
        }
        if let Some(url) = out.open_url {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        if let Some((page, id)) = out.goto {
            self.goto(page, id);
        }
        if let Some(msg) = out.message {
            self.notify(&ctx, msg);
        }
        if let (Some(id), Some(part)) = (out.placed, out.placed_part) {
            self.placed(&ctx, page, id, &part);
            if matches!(self.editor.tool, Tool::Place(_)) {
                self.arm_part(&ctx, &part, None);
            }
        } else if let Some(id) = out.placed {
            let linked = link_placed_channel(&mut self.session, &self.parts_db, page, id);
            self.follow_up_of_placing(&ctx, linked);
        }
        if let Some((number, at)) = out.dropped_part {
            self.drop_part(&ctx, page, number, at);
        }
        if let Some(resp) = &out.response {
            self.simulation_hover(resp, page);
        }
        if let Some(resp) = &out.response {
            // A right click while the menu is open closes it; the next frame opens it
            // again at the new spot.
            let menu = egui::Popup::default_response_id(resp);
            let reopen = menu.with("reopen");
            let mut popup = egui::Popup::context_menu(resp);
            if ctx.data_mut(|d| d.remove_temp::<bool>(reopen)).is_some() {
                popup = popup.open_memory(egui::SetOpenCommand::Bool(true));
            } else if resp.secondary_clicked() && egui::Popup::is_id_open(&ctx, menu) {
                ctx.data_mut(|d| d.insert_temp(reopen, true));
                ctx.request_repaint();
            }
            popup.show(|ui| self.page_context_menu(ui));
        }
        if let Some(input) = out.review {
            self.review_input(&ctx, input);
        } else if let Some(at) = out.clicked {
            if self.simulation.sim.running() {
                self.simulation_click(&ctx, page, at);
            } else {
                self.review_pick(at);
            }
        }
    }

    /// Text mode was left: what its texts have set as their symbol gives it is not user defined any more.
    fn end_texts_left(&mut self, ctx: &egui::Context) {
        if self.editor.texts_left().is_empty() || self.editor.read_only {
            return;
        }
        if self.session.has_open_ops() {
            // Once the last change of the texts is a step.
            ctx.request_repaint();
            return;
        }
        // Not on a page another user has locked meanwhile.
        let locked: BTreeSet<u64> = (0..self.session.prj.pages.len()).filter(|i| self.page_holder(*i).is_some()).flat_map(|i| self.session.prj.pages[i].symbols.iter().map(|s| s.id)).collect();
        let owners = self.editor.texts_left() - &locked;
        if drop_given_texts(&mut self.session, &owners) {
            self.editor.end_texts_left();
        }
    }

    /// A symbol was placed with a part chosen in the Insert center: the part goes to
    /// its device.
    pub(super) fn placed(&mut self, ctx: &egui::Context, page_i: usize, id: u64, number: &str) {
        let assigned = assign_placed_part(&mut self.session, &self.parts_db, page_i, id, number);
        self.follow_up_of_placing(ctx, assigned);
    }

    /// The part or card link of a placed symbol that could not be written: the symbol stays placed.
    fn follow_up_of_placing(&mut self, ctx: &egui::Context, done: Result<(), String>) {
        if let Err(e) = done {
            self.notify_failure(ctx, tr("The part of the placed symbol could not be assigned."), e);
        }
    }

    /// Tabs of the pages opened lately, in the order of the pages; a click shows the page,
    /// the cross closes the tab.
    fn page_tabs_bar(&mut self, ui: &mut egui::Ui) {
        let current = self.session.prj.pages.get(self.session.page).map(|p| p.id);
        let mut goto = None;
        let mut close = None;
        let mut second = None;
        let mut freeze = false;
        let (frozen, own_windows) = (self.page_frozen(), self.own_windows);
        // The tab of the page shown is scrolled into view when the page changes.
        let seen = ui.scope_id().with(("page_tab_seen", self.current));
        let turned = ui.data(|d| d.get_temp::<Option<u64>>(seen)) != Some(current);
        ui.data_mut(|d| d.insert_temp(seen, current));
        openecraft_ui::ui_kit::row_from_right(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icons::button(ui, Icon::Plus, tr("New schematic page")).clicked() {
                self.add_page(PageKind::Schematic);
            }
            if self.current == crate::projects::MAIN {
                let tip = tr("Freeze page: cross references and jumps from the navigators open their target in a second page");
                if icons::toggle_button(ui, Icon::Pin, tip, frozen).clicked() {
                    freeze = true;
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt(("page_tabs_bar", self.current))
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for id in self.ordered_page_tabs() {
                                let Some((i, pg)) = self.session.prj.pages.iter().enumerate().find(|(_, p)| p.id == id) else { continue };
                                let name = structure::page_full_name(pg);
                                let full = if pg.description.is_empty() { name } else { format!("{name}  {}", pg.description) };
                                let label = dock::truncate_label(&full, 28);
                                let mut r = ui.selectable_label(Some(id) == current, RichText::new(&label).small());
                                if label != full {
                                    r = r.on_hover_text(&full);
                                }
                                if turned && Some(id) == current {
                                    r.scroll_to_me(None);
                                }
                                if r.clicked() {
                                    goto = Some(i);
                                }
                                if r.middle_clicked() {
                                    close = Some(id);
                                }
                                r.context_menu(|ui| {
                                    if ui.button(tr("Page properties…")).clicked() {
                                        self.page_props = Some(i);
                                        ui.close();
                                    }
                                    ui.separator();
                                    if icons::text_button(ui, Icon::SplitRight, tr("Second page on the right")).clicked() {
                                        second = Some((Place::Right, id));
                                        ui.close();
                                    }
                                    if icons::text_button(ui, Icon::SplitDown, tr("Second page below")).clicked() {
                                        second = Some((Place::Below, id));
                                        ui.close();
                                    }
                                    if own_windows && icons::text_button(ui, Icon::Float, tr("Open in new window")).on_hover_text(tr("Shows the page as a second page in a window of its own, to move to another monitor")).clicked() {
                                        second = Some((Place::Window, id));
                                        ui.close();
                                    }
                                    let mut on = frozen;
                                    if ui.checkbox(&mut on, tr("Freeze page")).clicked() {
                                        freeze = true;
                                        ui.close();
                                    }
                                    ui.separator();
                                    if self.page_tabs.len() > 1 && ui.button(tr("Close page tab")).clicked() {
                                        close = Some(id);
                                        ui.close();
                                    }
                                });
                                if self.page_tabs.len() > 1 && Some(id) == current && icons::button(ui, Icon::Close, tr("Close page tab")).clicked() {
                                    close = Some(id);
                                }
                            }
                        });
                    });
            });
        });
        if freeze {
            self.toggle_freeze();
        }
        if let Some((place, id)) = second {
            self.open_second_page(place, id);
        }
        // Turning to another page tab leaves the page where it is.
        if let Some(i) = goto {
            self.turn_page(i, 0);
        }
        if let Some(id) = close {
            self.close_page_tab(id);
        }
    }

    /// Right click on the page: the commands for the selection or the page.
    /// On a page that cannot be edited only the entries that change nothing are shown.
    fn page_context_menu(&mut self, ui: &mut egui::Ui) {
        let has_sel = !self.editor.selection.is_empty();
        let editable = self.page_editable();
        let shown = |c: Cmd| editable || !crate::commands::changes_page(c);
        if has_sel {
            if editable && self.core_label_definition().is_some() { self.cmd_button(ui, Cmd::AlignCoreLabels); }
            if self.selected_cable().is_some() {
                if self.selected_tag().is_none() { self.cmd_button(ui, Cmd::Properties); }
                self.cmd_button(ui, Cmd::RenameCable);
                ui.separator();
            }
            if self.selected_tag().is_some() {
                for c in [Cmd::Properties, Cmd::RenameDevice, Cmd::PartSelection].into_iter().filter(|c| shown(*c)) {
                    self.cmd_button(ui, c);
                }
                // A device placed in a cabinet or room: there in the layout or in 3D.
                let placed: Vec<Cmd> = [Cmd::ShowInLayout, Cmd::ShowIn3d].into_iter().filter(|c| self.cmd_enabled(*c)).collect();
                for c in placed {
                    self.cmd_button(ui, c);
                }
            }
            // The definition of the placed symbol, in the symbol editor; another symbol for it.
            let symbol: Vec<Cmd> = [Cmd::EditSymbol, Cmd::CopySymbolToProject, Cmd::ReplaceSymbol].into_iter().filter(|c| self.cmd_enabled(*c)).collect();
            for c in &symbol {
                self.cmd_button(ui, *c);
            }
            if self.selected_tag().is_some() || !symbol.is_empty() {
                ui.separator();
            }
            if editable && self.cmd_enabled(Cmd::TextMode) {
                self.cmd_button(ui, Cmd::TextMode);
                ui.separator();
            }
            if self.cmd_enabled(Cmd::ExchangeConnectionEnds) {
                self.cmd_button(ui, Cmd::ExchangeConnectionEnds);
                ui.separator();
            }
            for c in [Cmd::Cut, Cmd::Copy, Cmd::Delete, Cmd::Rotate, Cmd::Mirror].into_iter().filter(|c| shown(*c)) {
                self.cmd_button(ui, c);
            }
            if editable {
                ui.menu_button(tr("Align"), |ui| self.cmd_menu(ui, Cmd::Align));
                ui.menu_button(tr("Distribute"), |ui| self.cmd_menu(ui, Cmd::Distribute));
            }
            for c in [Cmd::MoveBy, Cmd::MultipleCopy, Cmd::AutoConnectSelection, Cmd::SaveSelectionAsMacro].into_iter().filter(|c| shown(*c)) {
                self.cmd_button(ui, c);
            }
            ui.separator();
            if icons::text_button(ui, Icon::Assistant, tr("Ask the AI assistant about the selection")).clicked() {
                self.assistant.settings.along.selection = true;
                self.ask_assistant(tr("Explain the selected items and how they are connected.").to_string());
                ui.close();
            }
        } else {
            for c in [Cmd::Paste, Cmd::SelectAll, Cmd::InsertCenter, Cmd::WireTool, Cmd::TextTool].into_iter().filter(|c| shown(*c)) {
                self.cmd_button(ui, c);
            }
            ui.separator();
            for c in [Cmd::PageProperties, Cmd::NewSchematicPage, Cmd::FitPage, Cmd::JoinCollinear].into_iter().filter(|c| shown(*c)) {
                self.cmd_button(ui, c);
            }
        }
    }
}


/// Size of the icon of a tab and its margin on either side.
const TAB_ICON: f32 = 14.0;
const TAB_MARGIN: f32 = 4.0;
/// The frame between the panes.
const PANE_GAP: f32 = 4.0;

/// Draws the panes of the tile tree with the app.
pub struct Docked<'a> {
    pub app: &'a mut App,
    pub idx: &'a Index,
    pub request: Option<PaneRequest>,
    pub documents: usize,
    /// Tabs of bars too narrow for their titles: icons with tooltips instead.
    pub compact: Vec<egui_tiles::TileId>,
    /// The active tab of a bar of tool panes and the width its title may take: the
    /// rest of the bar, so that the bar never scrolls.
    pub room: Vec<(egui_tiles::TileId, f32)>,
    /// The window of panes drawn (`None`: the main window).
    pub host: Option<u32>,
    /// The windows of panes there are.
    pub windows: Vec<u32>,
}

impl egui_tiles::Behavior<Pane> for Docked<'_> {
    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: egui_tiles::TileId, pane: &mut Pane) -> egui_tiles::UiResponse {
        ui.painter().rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
        self.app.pane_ui(ui, *pane, self.idx);
        egui_tiles::UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        self.app.pane_title(*pane)
    }

    /// A tab holding several panes (split inside a tab) is named after them.
    fn tab_title_for_tile(&mut self, tiles: &egui_tiles::Tiles<Pane>, tile: egui_tiles::TileId) -> egui::WidgetText {
        let mut panes = Vec::new();
        let mut open = vec![tile];
        while let Some(id) = open.pop() {
            match tiles.get(id) {
                Some(egui_tiles::Tile::Pane(p)) => panes.push(*p),
                Some(egui_tiles::Tile::Container(c)) => open.extend(c.children_vec().into_iter().rev()),
                None => {}
            }
        }
        match panes.as_slice() {
            [pane] => self.app.pane_title(*pane),
            _ => panes.iter().map(|p| self.app.pane_title(*p).text().to_string()).collect::<Vec<_>>().join(" + ").into(),
        }
    }

    fn is_tab_closable(&self, tiles: &egui_tiles::Tiles<Pane>, tile: egui_tiles::TileId) -> bool {
        tiles.get_pane(&tile).is_some_and(|p| p.has_close_button() && (!p.is_document() || self.documents > 1))
    }

    /// Tabs of a bar too narrow for their titles show their icon (the title on hover).
    /// The tabs of tool panes always do, but for the active one, which opens to its icon
    /// and as much of its title as the bar has room for.
    fn tab_ui(&mut self, tiles: &mut egui_tiles::Tiles<Pane>, ui: &mut egui::Ui, id: egui::Id, tile: egui_tiles::TileId, state: &egui_tiles::TabState) -> egui::Response {
        let r = self.tab(tiles, ui, id, tile, state);
        // The active tab: the colour of the content, with an accent line on top.
        if state.active && !state.is_being_dragged {
            let top = r.rect.shrink2(egui::vec2(0.5, 0.0));
            ui.painter().line_segment([top.left_top(), top.right_top()], egui::Stroke::new(2.0, ui.visuals().selection.stroke.color));
        }
        r
    }

    fn top_bar_right_ui(&mut self, tiles: &egui_tiles::Tiles<Pane>, ui: &mut egui::Ui, _tile: egui_tiles::TileId, tabs: &egui_tiles::Tabs, _scroll: &mut f32) {
        let Some(pane) = tabs.active.and_then(|id| tiles.get_pane(&id)).copied() else { return };
        // Titles that do not fit: icons, and a list of all tabs of the bar.
        let tools = tabs.children.iter().all(|c| tiles.get_pane(c).is_some_and(|p| !p.is_document()));
        let font = egui::TextStyle::Button.resolve(ui.style());
        let needed: f32 = if tools {
            // Icons only; the active tab's title takes the room left.
            tabs.children.len() as f32 * (TAB_ICON + 2.0 * TAB_MARGIN)
        } else {
            tabs.children
                .iter()
                .map(|c| {
                    let title = self.tab_title_for_tile(tiles, *c).text().to_string();
                    let close = if self.is_tab_closable(tiles, *c) { 16.0 } else { 0.0 };
                    ui.painter().layout_no_wrap(title, font.clone(), egui::Color32::WHITE).size().x + 16.0 + close
                })
                .sum()
        };
        // Bars of tool panes that do not fit scroll; they have no list of their own.
        let compact = !tools && tabs.children.len() > 1 && needed > ui.available_width() - 34.0;
        ui.add_space(4.0);
        let r = icons::button(ui, Icon::Dots, tr("Pane menu"));
        let table = match pane {
            Pane::Navigator(tab) => App::navigator_table(tab),
            _ => None,
        };
        let closable = self.host.is_some() || (pane != Pane::Page && (!pane.is_document() || self.documents > 1));
        let own_windows = self.app.own_windows;
        egui::Popup::menu(&r).show(|ui| {
            if let Some(k) = table {
                if icons::text_button(ui, Icon::Table, tr("Edit in table…")).clicked() {
                    self.app.tables_ui.show(k, "");
                    self.request = Some(PaneRequest::Show(Pane::Tool(ToolPane::Tables)));
                    ui.close();
                }
                ui.separator();
            }
            // Closed panes as tabs beside this one, in the sections of View › Panes.
            let groups = dock::closed_groups(tiles, |p| self.app.pane_shown(p) || self.app.floating.contains(&p) || self.app.shell.windows.find(p).is_some());
            if !groups.is_empty() {
                ui.menu_button(tr("Add pane"), |ui| {
                    for (title, panes) in groups {
                        ui.menu_button(tr(title), |ui| {
                            for p in panes {
                                if ui.button(self.app.pane_title(p)).clicked() {
                                    self.request = Some(PaneRequest::AddNew(pane, p));
                                    ui.close();
                                }
                            }
                        });
                    }
                });
                ui.separator();
            }
            if tabs.children.len() > 1 {
                if icons::text_button(ui, Icon::SplitRight, tr("Split right")).on_hover_text(tr("Show the pane beside its tabs")).clicked() {
                    self.request = Some(PaneRequest::Split(pane, egui_tiles::LinearDir::Horizontal));
                    ui.close();
                }
                if icons::text_button(ui, Icon::SplitDown, tr("Split down")).on_hover_text(tr("Show the pane below its tabs")).clicked() {
                    self.request = Some(PaneRequest::Split(pane, egui_tiles::LinearDir::Vertical));
                    ui.close();
                }
                ui.separator();
            }
            if self.host.is_none() && icons::text_button(ui, Icon::Float, tr("Float")).on_hover_text(tr("Show the pane as a window inside the editor")).clicked() {
                self.request = Some(PaneRequest::Float(pane));
                ui.close();
            }
            let hide = crate::commands::def(Cmd::HidePane);
            if self.host.is_none() && closable && pane.edge().is_some() && icons::text_button(ui, hide.icon, tr(hide.title)).on_hover_text(tr(hide.tip)).clicked() {
                self.request = Some(PaneRequest::Hide(pane));
                ui.close();
            }
            if own_windows && (closable || pane == Pane::Page) && !matches!(pane, Pane::Project(_)) {
                let alone = self.host.is_some() && tabs.children.len() == 1 && self.documents_in_window(tiles) == 1;
                if !alone && icons::text_button(ui, Icon::Float, tr("Open in new window")).on_hover_text(tr("Show the pane in a window of its own, to move to another monitor and maximize")).clicked() {
                    self.request = Some(PaneRequest::NewWindow(pane));
                    ui.close();
                }
                let others: Vec<u32> = self.windows.iter().copied().filter(|w| Some(*w) != self.host).collect();
                if !others.is_empty() {
                    ui.menu_button(tr("Move to window"), |ui| {
                        for w in others {
                            if ui.button(tr_fmt!("Window {}", w)).clicked() {
                                self.request = Some(PaneRequest::MoveTo(pane, w));
                                ui.close();
                            }
                        }
                    });
                }
                if self.host.is_some() && icons::text_button(ui, Icon::Panes, tr("Back to main window")).on_hover_text(tr("Put the pane back into the main window")).clicked() {
                    self.request = Some(PaneRequest::Back(pane));
                    ui.close();
                }
            }
            if closable && icons::text_button(ui, Icon::Close, tr("Close")).clicked() {
                self.request = Some(PaneRequest::Close(pane));
                ui.close();
            }
            if icons::text_button(ui, Icon::Help, tr("Help")).clicked() {
                self.request = Some(PaneRequest::Help(pane));
                ui.close();
            }
        });
        if compact {
            self.compact.extend(tabs.children.iter().copied());
            let r = icons::button(ui, Icon::ChevronDown, tr("All tabs"));
            egui::Popup::menu(&r).show(|ui| {
                for c in &tabs.children {
                    let Some(p) = tiles.get_pane(c).copied() else { continue };
                    let title = self.tab_title_for_tile(tiles, *c);
                    let picked = ui
                        .horizontal(|ui| {
                            icons::show(ui, pane_icon(p), 14.0);
                            ui.selectable_label(Some(*c) == tabs.active, title).clicked()
                        })
                        .inner;
                    if picked {
                        self.request = Some(PaneRequest::Show(p));
                        ui.close();
                    }
                }
            });
        }
        if tools {
            if let Some(active) = tabs.active {
                let tab = TAB_ICON + 2.0 * TAB_MARGIN;
                let close = if self.is_tab_closable(tiles, active) { 16.0 } else { 0.0 };
                let room = ui.available_width() - tabs.children.len() as f32 * tab - close - 6.0 - 8.0;
                self.room.push((active, room));
            }
        }
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        PANE_GAP
    }

    fn tab_bar_color(&self, visuals: &egui::Visuals) -> egui::Color32 {
        crate::style::tones(visuals).header
    }

    /// The gaps are the frame; the line between two panes shows when it is grabbed.
    fn resize_stroke(&self, style: &egui::Style, state: egui_tiles::ResizeState) -> egui::Stroke {
        match state {
            egui_tiles::ResizeState::Idle => egui::Stroke::NONE,
            egui_tiles::ResizeState::Hovering => egui::Stroke::new(2.0, style.visuals.selection.bg_fill),
            egui_tiles::ResizeState::Dragging => egui::Stroke::new(2.0, style.visuals.selection.stroke.color),
        }
    }

    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        egui_tiles::SimplificationOptions { all_panes_must_have_tabs: true, ..Default::default() }
    }
}

impl Docked<'_> {
    /// A tab: icon and title, or the icon alone (see `tab_ui`).
    fn tab(&mut self, tiles: &mut egui_tiles::Tiles<Pane>, ui: &mut egui::Ui, id: egui::Id, tile: egui_tiles::TileId, state: &egui_tiles::TabState) -> egui::Response {
        use egui_tiles::Behavior as _;
        let title = self.tab_title_for_tile(tiles, tile);
        let compact = self.compact.contains(&tile);
        let pane = tiles.get_pane(&tile).copied();
        match pane {
            Some(pane) if compact || !pane.is_document() => {
                let (icon, gap) = (TAB_ICON, 6.0);
                let room = self.room.iter().find(|(t, _)| *t == tile).map_or(f32::INFINITY, |(_, w)| *w);
                let font = egui::TextStyle::Button.resolve(ui.style());
                let mut job = egui::text::LayoutJob::simple_singleline(title.text().to_string(), font, egui::Color32::WHITE);
                job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
                let galley = ui.painter().layout_job(job);
                let open = state.active && (!compact || !pane.is_document()) && room >= 24.0;
                let full = icon + gap + galley.size().x;
                let width = ui.ctx().animate_value_with_time(id.with("width"), if open { full } else { icon }, 0.12);
                // Blanks as wide as the icon and the part of the title shown, painted over.
                let mut blank = egui::text::LayoutJob::default();
                blank.append(" ", (width - 3.0).max(0.0), egui::TextFormat::default());
                let closable = state.closable && open;
                let mut plain = PlainTab(blank.into(), TAB_MARGIN);
                let r = plain.tab_ui(tiles, ui, id, tile, &egui_tiles::TabState { closable, ..state.clone() });
                let color = if state.active { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
                let left = r.rect.left() + TAB_MARGIN;
                let at = egui::Rect::from_min_size(egui::pos2(left, r.rect.center().y - icon / 2.0), egui::Vec2::splat(icon));
                icons::paint(ui.painter(), at.shrink(0.5), pane_icon(pane), color);
                if width > icon + 1.0 {
                    let clip = egui::Rect::from_x_y_ranges(left..=left + width, r.rect.y_range());
                    let text = egui::pos2(left + icon + gap, r.rect.center().y - galley.size().y / 2.0);
                    ui.painter().with_clip_rect(clip.intersect(ui.clip_rect())).galley_with_override_text_color(text, galley.clone(), color);
                }
                if open && !galley.elided { r } else { r.on_hover_text(title.text()) }
            }
            _ => PlainTab(title, 8.0).tab_ui(tiles, ui, id, tile, state),
        }
    }

    /// The panes of the window drawn.
    pub fn documents_in_window(&self, tiles: &egui_tiles::Tiles<Pane>) -> usize {
        tiles.tiles().filter(|t| matches!(t, egui_tiles::Tile::Pane(_))).count()
    }
}

/// Drops the settings of the texts of `owners` that are as their symbol gives them ([`text_fields::drop_given`]), in
/// the undo step before it: nothing is seen of it, so it is none of its own. Gives false while there is a step to
/// redo, which a change would take away.
fn drop_given_texts(session: &mut Session, owners: &BTreeSet<u64>) -> bool {
    if session.history.can_redo() {
        return false;
    }
    if text_fields::has_given(&session.prj, owners) {
        let before = session.history.state();
        let done = session.edit_typed(Origin::Editor, "drop_given_texts", |prj| {
            let mut copy = openecraft_core::engine::CopyOnWrite::new(prj);
            text_fields::drop_given(copy.write(), owners);
            Ok(copy.ops())
        });
        if done.is_ok() && session.history.state() != before {
            session.history.join_last();
        }
    }
    true
}

#[cfg(test)]
mod tests;
