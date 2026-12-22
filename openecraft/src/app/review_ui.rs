use openecraft_ui::icons::{self, Icon};
use super::{App, LeftTab};
use crate::editor::{ReviewInput, Tool};
use openecraft_core::geom::P;
use openecraft_core::review::{self, Hit, MarkupKind, Status};
use egui::RichText;
use openecraft_i18n::{tr, tr_fmt};
pub(crate) use openecraft_panes::app::review_ui::*;

impl App {
    /// Name for comments, markup, approvals, new revisions and the approval workflow (the
    /// name checked against the approvers), by `settings::signer`: a name the project server
    /// or the sign-in knows, else the override identity of Settings › General, else the
    /// account name of this computer, else the project's creator.
    pub(super) fn user_name(&self) -> String {
        let account = openecraft_core::settings::account_name();
        let fallback = if account.trim().is_empty() { self.session.prj.info.creator.clone() } else { account };
        openecraft_core::settings::signer(&self.remote.known_names(), &fallback)
    }

    pub(super) fn today(&self) -> String {
        openecraft_ui::io::today()
    }

    /// Adds what a review tool drew on the canvas, as one undo step.
    pub(super) fn review_input(&mut self, ctx: &egui::Context, input: ReviewInput) {
        let page = self.session.prj.pages[self.session.page].id;
        let (user, date) = (self.user_name(), self.today());
        let comment = matches!(input, ReviewInput::Comment(_));
        let step = match input {
            ReviewInput::Comment(at) => Step::AddComment { page, at, user, date },
            ReviewInput::Markup(kind, pen, a, b) => {
                let text = if kind == MarkupKind::Text && self.review_ui.markup_text.trim().is_empty() {
                    tr("Text").to_string()
                } else {
                    self.review_ui.markup_text.clone()
                };
                let text = if kind == MarkupKind::Text { text } else { String::new() };
                Step::AddMarkup(review::Markup { page, kind, pen, a, b, text, author: user, date, ..Default::default() })
            }
        };
        if self.review_edit(ctx, step) && comment {
            self.editor.set_tool(Tool::Select);
        }
    }

    /// Runs the click as one undo step; what it added is selected, what it deleted or sent leaves the pane. The state
    /// of the pane stays as it is when the step fails.
    fn review_edit(&mut self, ctx: &egui::Context, step: Step) -> bool {
        let reply = matches!(step, Step::Reply { .. });
        let delete = matches!(step, Step::DeleteComment(_) | Step::DeleteMarkup(_));
        match review_step(&mut self.session, step) {
            Ok(hit) => {
                if reply {
                    self.review_ui.reply.clear();
                }
                if delete {
                    self.review_ui.select(None);
                }
                if let Some(hit) = hit {
                    self.review_ui.select(Some(hit));
                    self.show_tab(LeftTab::Review);
                }
                true
            }
            Err(e) => {
                self.notify_error(ctx, e);
                false
            }
        }
    }

    /// Selects the comment or markup at a click of the select tool.
    pub(super) fn review_pick(&mut self, at: P) {
        if !self.editor.review_layer {
            return;
        }
        let page = self.session.prj.pages[self.session.page].id;
        let tolerance = 6.0 / self.editor.zoom;
        self.review_ui.select(review::hit(&self.session.prj, page, at, tolerance));
        if self.review_ui.selected.is_some() {
            self.editor.selection.clear();
            self.show_tab(LeftTab::Review);
        }
    }

    /// The "Review" tab of the navigator.
    pub(super) fn review_tab(&mut self, ui: &mut egui::Ui) {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.editor.review_layer, tr("Show on the pages"));
                ui.checkbox(&mut self.review_ui.all_pages, tr("All pages"));
                ui.checkbox(&mut self.review_ui.show_done, tr("Done ones too"));
                if ui.button(tr("Import PDF comments…")).on_hover_text(tr("Comments a reviewer made in a PDF export of the project (Acrobat or another PDF viewer)")).clicked() {
                    self.io.open(ui.ctx(), crate::io::Purpose::PdfComments);
                }
            });
        });
        if let Tool::Markup(MarkupKind::Text, _) = self.editor.tool {
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.review_ui.markup_text).hint_text(tr("Markup text")).desired_rows(2).desired_width(f32::INFINITY));
            });
            ui.add_space(6.0);
        }
        let page_id = self.session.prj.pages[self.session.page].id;
        let open = self.session.prj.review.live_comments().filter(|c| !c.status.is_done()).count();
        let mut goto = None;
        let selected = self.review_ui.selected_comment(&self.session.prj.review);
        if !self.review_ui.is_current(&self.session) {
            // The comments follow in the next frame (`ReviewUi::update`).
            ui.ctx().request_repaint();
        }
        let comments = self.review_ui.shown_comments(self.session.page, selected);
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, &tr_fmt!("Comments ({} open)", open));
            for c in &comments {
                let this = selected == Some(Target::Comment { id: c.id, row: c.row });
                let mut job = egui::text::LayoutJob::default();
                let normal = egui::TextFormat { color: ui.visuals().text_color(), ..Default::default() };
                job.append(&format!("#{} ", c.number), 0.0, normal.clone());
                job.append(&format!("• {} ", c.status.title()), 0.0, egui::TextFormat { color: status_color(c.status), ..normal.clone() });
                job.append(&format!("{} · {}: {}", c.page_name, c.author, c.first_line()), 0.0, normal);
                if ui.selectable_label(this, job).clicked() {
                    goto = Some((c.page, c.id, c.row));
                }
            }
            if comments.is_empty() {
                ui.weak(tr("(no entries)"));
            }
        });
        if let Some((page, id, row)) = goto {
            if let Some(pi) = page {
                if pi != self.session.page {
                    self.goto_page(pi, 0);
                }
            }
            self.review_ui.select_comment(id, row);
        }
        match self.review_ui.selected_comment(&self.session.prj.review) {
            Some(target) => {
                ui.add_space(6.0);
                self.comment_details(ui, target);
            }
            // The comment is gone (deleted by another user of a shared project).
            None if matches!(self.review_ui.selected, Some(Hit::Comment(_))) => self.review_ui.select(None),
            None => {}
        }

        ui.add_space(6.0);
        let ctx = ui.ctx().clone();
        let mut steps = Vec::new();
        let mut typed = None;
        let markups: Vec<(usize, review::Markup)> = self.session.prj.review.markups.iter().enumerate().filter(|(_, m)| !m.deleted && m.page == page_id).map(|(row, m)| (row, m.clone())).collect();
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, tr("Markup on this page"));
            if markups.is_empty() {
                ui.weak(tr("None – draw it with the redline / greenline tools of the toolbar."));
            }
            for (row, m) in markups {
                let target = Target::Markup { id: m.id, row };
                ui.horizontal_wrapped(|ui| {
                    let label = RichText::new(format!("{} {}", m.pen.title(), m.kind.title())).color(pen_color(m.pen));
                    if ui.selectable_label(self.review_ui.selected == Some(Hit::Markup(m.id)), label).on_hover_text(format!("{} {}", m.author, m.date)).clicked() {
                        self.review_ui.select(Some(Hit::Markup(m.id)));
                    }
                    let mut done = m.done;
                    if ui.checkbox(&mut done, tr("taken over")).on_hover_text(tr("Taken into the drawing: drawn faded")).changed() {
                        steps.push(Step::MarkupDone(target, done));
                    }
                    if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                        steps.push(Step::DeleteMarkup(target));
                    }
                });
                if m.kind == MarkupKind::Text && self.review_ui.selected == Some(Hit::Markup(m.id)) {
                    let mut text = m.text.clone();
                    ui.add(egui::TextEdit::multiline(&mut text).desired_rows(2).desired_width(f32::INFINITY));
                    if text != m.text {
                        typed = Some((target, text));
                    }
                }
            }
        });
        self.review_typed(&ctx, typed);
        for step in steps {
            self.review_edit(&ctx, step);
        }
    }

    /// The text typed so far: an open edit, one undo step when the typing ends.
    fn review_typed(&mut self, ctx: &egui::Context, typed: Option<(Target, String)>) {
        if let Some((target, text)) = typed {
            if let Err(e) = open_text(&mut self.session, target, &text) {
                self.notify_error(ctx, e);
            }
        }
    }

    fn comment_details(&mut self, ui: &mut egui::Ui, target: Target) {
        let ctx = ui.ctx().clone();
        let Target::Comment { id, row } = target else { return };
        let Some(c) = self.session.prj.review.comments.get(row).cloned() else { return };
        // A reply typed for another comment is not this one's.
        if self.review_ui.reply_for != Some(target) {
            self.review_ui.reply.clear();
            self.review_ui.reply_for = Some(target);
        }
        let mut steps = Vec::new();
        let mut text = c.text.clone();
        let (mut status, mut request) = (c.status, c.request);
        let comment_num = self.session.prj.review.comments[..=row].iter().filter(|c| !c.deleted).count();
        let req_shown = self.session.prj.review.request(request).map(|r| format!("{} {}", r.number, r.title)).unwrap_or_else(|| tr("(none)").to_string());
        let requests = review::sorted_requests(&self.session.prj);
        let user_name = self.user_name();
        let today = self.today();
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, &tr_fmt!("Comment #{} – {} {}", comment_num, c.author, c.date));
            ui.add(egui::TextEdit::multiline(&mut text).hint_text(tr("What should be checked or changed?")).desired_rows(3).desired_width(f32::INFINITY));
            egui::Grid::new(("comment_meta", id)).num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(tr("Status"));
                egui::ComboBox::from_id_salt(("comment_status", id)).selected_text(RichText::new(status.title()).color(status_color(status))).show_ui(ui, |ui| {
                    for s in Status::ALL {
                        ui.selectable_value(&mut status, s, RichText::new(s.title()).color(status_color(s)));
                    }
                });
                ui.end_row();
                ui.label(tr("Change request"));
                egui::ComboBox::from_id_salt(("comment_request", id)).selected_text(req_shown).width(160.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut request, 0, tr("(none)"));
                    for r in &requests {
                        ui.selectable_value(&mut request, r.id, format!("{} {}", r.number, r.title));
                    }
                });
                ui.end_row();
            });
            if !c.replies.is_empty() {
                openecraft_ui::ui_kit::hairline(ui);
                for r in &c.replies {
                    ui.label(RichText::new(format!("{} {}", r.author, r.date)).small().weak());
                    ui.label(&r.text);
                }
            }
            openecraft_ui::ui_kit::row_from_right(ui, |ui| {
                if ui.add_enabled(!self.review_ui.reply.trim().is_empty(), egui::Button::new(tr("Reply"))).clicked() {
                    steps.push(Step::Reply { target, user: user_name.clone(), date: today.clone(), text: self.review_ui.reply.clone() });
                }
                let w = ui.available_width().max(100.0);
                ui.add(egui::TextEdit::singleline(&mut self.review_ui.reply).hint_text(tr("Reply…")).desired_width(w));
            });
            if icons::text_button(ui, Icon::Delete, tr("Delete comment")).clicked() {
                steps.push(Step::DeleteComment(target));
            }
        });
        if status != c.status {
            steps.push(Step::Status(target, status));
        }
        if request != c.request {
            steps.push(Step::Request(target, request));
        }
        self.review_typed(&ctx, (text != c.text).then_some((target, text)));
        for step in steps {
            self.review_edit(&ctx, step);
        }
    }
}

#[cfg(test)]
mod tests;
