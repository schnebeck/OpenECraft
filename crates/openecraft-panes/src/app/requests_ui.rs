//! Change requests window: requests from inside or outside the project with
//! status, affected pages and devices, the implementing revision and linked
//! comments; exchange with other systems as CSV or JSON.

use openecraft_ui::icons::{self, Icon};
use super::edit_copy;
use crate::session::Session;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::review::{self, ChangeRequest, Hit, Priority, Record, RequestStatus};
use openecraft_core::structure;
use egui::{Color32, RichText};
use openecraft_i18n::{tr, tr_fmt};

#[derive(Default)]
pub struct RequestsUi {
    pub open: bool,
    pub selected: Option<u64>,
    /// Also list rejected and closed requests.
    pub show_done: bool,
    /// Devices as edited (comma separated).
    pub devices: String,
    pub devices_for: u64,
    /// The list of devices the text was made from, to refill it when the request's list changes under it.
    pub devices_from: Vec<String>,
}

pub fn status_color(s: RequestStatus) -> Color32 {
    match s {
        RequestStatus::New => crate::style::lock(),
        RequestStatus::Accepted | RequestStatus::InWork => crate::style::info(),
        RequestStatus::Implemented => crate::style::ok(),
        RequestStatus::Rejected | RequestStatus::Closed => crate::style::neutral(),
    }
}

/// What the pane asks of the app after drawing.
#[derive(Default)]
pub struct RequestsOut {
    /// Ask for a file of requests to import.
    pub import: bool,
    /// File name, filter and content to save.
    pub export: Option<(String, (&'static str, &'static str), String)>,
    /// Select the page (index).
    pub jump: Option<usize>,
    /// Show the review tab with this hit selected.
    pub review: Option<Hit>,
    /// Reasons an action was refused.
    pub errors: Vec<String>,
}

/// A click of the pane: one undo step each.
pub enum Step {
    /// A new request of the user, on the date.
    Add(String, String),
    /// A comment of the user, on the page of the row and the id, linked to the request.
    Comment { request: u64, page_row: usize, page: u64, user: String, date: String },
    /// Deletes the request of the id.
    Delete(u64),
}

/// What the details of a request ask for, collected while drawing.
#[derive(Default)]
pub struct Drawn {
    steps: Vec<Step>,
    /// The request as edited.
    edit: Option<ChangeRequest>,
}

/// Draws the pane; `user` is the author of a new request or comment.
pub fn requests_pane(session: &mut Session, st: &mut RequestsUi, user: &str, ui: &mut egui::Ui) -> RequestsOut {
    let mut out = RequestsOut::default();
    let mut drawn = Drawn::default();
    {
        let mut new = false;
        let mut export = None;
        ui.scope(|ui| {
            openecraft_ui::ui_kit::toolbar(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    new = icons::text_button(ui, Icon::Plus, tr("New request")).clicked();
                    out.import = icons::text_button(ui, Icon::FolderOpen, tr("Import…")).on_hover_text(tr("CSV or JSON from another system; known numbers are updated")).clicked();
                    if icons::text_button(ui, Icon::Download, tr("Export CSV")).clicked() {
                        export = Some(false);
                    }
                    if icons::text_button(ui, Icon::Download, tr("Export JSON")).clicked() {
                        export = Some(true);
                    }
                    ui.checkbox(&mut st.show_done, tr("Rejected and closed ones too"));
                });
            });
            egui::Panel::left("request_list").resizable(true).default_size(300.0).min_size(160.0).frame(egui::Frame::NONE.inner_margin(egui::Margin { right: 6, ..Default::default() })).show(ui, |ui| {
                openecraft_ui::ui_kit::card(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for r in review::sorted_requests(&session.prj) {
                            if r.status.is_done() && !st.show_done && st.selected != Some(r.id) {
                                continue;
                            }
                            let mut job = egui::text::LayoutJob::default();
                            let normal = egui::TextFormat { color: ui.visuals().text_color(), ..Default::default() };
                            job.append(&format!("{} ", r.number), 0.0, egui::TextFormat { color: ui.visuals().strong_text_color(), ..normal.clone() });
                            job.append(&format!("• {} ", r.status.title()), 0.0, egui::TextFormat { color: status_color(r.status), ..normal.clone() });
                            if r.priority == Priority::High {
                                job.append("! ", 0.0, egui::TextFormat { color: crate::style::error(), ..normal.clone() });
                            }
                            job.append(&r.title, 0.0, normal);
                            if ui.selectable_label(st.selected == Some(r.id), job).clicked() {
                                st.selected = Some(r.id);
                            }
                        }
                        if session.prj.review.live_requests().next().is_none() {
                            ui.weak(tr("No change requests yet."));
                        }
                    });
                });
            });
            egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 6, ..Default::default() })).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("request_details").auto_shrink([false, false]).show(ui, |ui| {
                    match st.selected.and_then(|id| session.prj.review.request(id).cloned()) {
                        Some(r) => request_details(session, st, user, &mut out, &mut drawn, ui, r),
                        None => {
                            openecraft_ui::ui_kit::card(ui, |ui| {
                                ui.weak(tr("Select a request."));
                            });
                        }
                    }
                });
            });
        });
        if new {
            drawn.steps.insert(0, Step::Add(user.to_string(), openecraft_ui::io::today()));
        }
        out.export = match export {
            Some(true) => Some(("change-requests.json".into(), ("JSON", "json"), review::requests_json(&session.prj))),
            Some(false) => Some(("change-requests.csv".into(), ("CSV", "csv"), review::requests_csv(&session.prj))),
            None => None,
        };
    }
    if let Some(after) = drawn.edit {
        if let Err(error) = open_request(session, after) {
            out.errors.push(error);
        }
    }
    for step in drawn.steps {
        let kind = match step {
            Step::Add(..) => 0,
            Step::Comment { .. } => 1,
            Step::Delete(_) => 2,
        };
        match (requests_step(session, step), kind) {
            (Ok(id), 0) => st.selected = Some(id),
            (Ok(id), 1) => out.review = Some(Hit::Comment(id)),
            (Ok(id), _) if st.selected == Some(id) => st.selected = None,
            (Ok(_), _) => {}
            (Err(error), _) => out.errors.push(error),
        }
    }
    out
}

/// The request `after` instead of the project's request of its id, as an edit that stays open while the user types:
/// one undo step at the commit after the gesture. A request that is gone is refused.
pub fn open_request(session: &mut Session, after: ChangeRequest) -> Result<(), String> {
    let review = &session.prj.review;
    let Some(i) = review.requests.iter().position(|r| r.id == after.id && !r.deleted) else { return Err(tr("The change request is gone").to_string()) };
    if review.requests[i] == after {
        return Ok(());
    }
    let mut next = review.clone();
    next.requests[i] = after;
    let op = TypedOp::set_field(FieldValue::review(review.clone()), FieldValue::review(next));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// Runs the click `step` as one undo step named for it and gives the id of what it made. A step the project
/// changed under (a page or request gone) is refused and changes nothing.
pub fn requests_step(session: &mut Session, step: Step) -> Result<u64, String> {
    let mut made = 0;
    match step {
        Step::Add(user, date) => edit_copy(session, "add_request", |prj| {
            made = review::add_request(prj, tr("New change request"), &user, &date);
            Ok(())
        }),
        Step::Comment { request, page_row, page, user, date } => edit_copy(session, "add_comment", |prj| {
            if prj.pages.get(page_row).is_none_or(|p| p.id != page) {
                return Err(tr("The page has changed").to_string());
            }
            if prj.review.request(request).is_none() {
                return Err(tr("The change request is gone").to_string());
            }
            made = review::add_comment(prj, page, openecraft_core::geom::p(20.0, 20.0), &user, &date, "");
            if let Some(c) = prj.review.comment_mut(made) {
                c.request = request;
            }
            Ok(())
        }),
        Step::Delete(id) => {
            made = id;
            edit_copy(session, "edit_request", |prj| {
                let Some(r) = prj.review.requests.iter_mut().find(|r| r.id == id && !r.deleted) else { return Err(tr("The change request is gone").to_string()) };
                r.deleted = true;
                r.bump();
                Ok(())
            })
        }
    }?;
    Ok(made)
}

pub fn request_details(session: &Session, st: &mut RequestsUi, user: &str, out: &mut RequestsOut, drawn: &mut Drawn, ui: &mut egui::Ui, r: ChangeRequest) {
    {
        let mut e = r.clone();
        openecraft_ui::ui_kit::card(ui, |ui| {
            egui::Grid::new(("request", r.id)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr("Number"));
                ui.text_edit_singleline(&mut e.number);
                ui.end_row();
                ui.label(tr("Title"));
                ui.add(egui::TextEdit::singleline(&mut e.title).desired_width(f32::INFINITY));
                ui.end_row();
                ui.label(tr("Description"));
                ui.add(egui::TextEdit::multiline(&mut e.description).desired_rows(3).desired_width(f32::INFINITY));
                ui.end_row();
                ui.label(tr("Requester"));
                ui.text_edit_singleline(&mut e.requester);
                ui.end_row();
                ui.label(tr("Origin"));
                ui.add(egui::TextEdit::singleline(&mut e.origin).hint_text(tr("e.g. customer, ERP, PLM")));
                ui.end_row();
                ui.label(tr("Date"));
                ui.add(egui::TextEdit::singleline(&mut e.date).hint_text(tr("YYYY-MM-DD")).desired_width(100.0));
                ui.end_row();
                ui.label(tr("Priority"));
                egui::ComboBox::from_id_salt(("request_priority", r.id)).selected_text(e.priority.title()).show_ui(ui, |ui| {
                    for p in Priority::ALL {
                        ui.selectable_value(&mut e.priority, p, p.title());
                    }
                });
                ui.end_row();
                ui.label(tr("Status"));
                egui::ComboBox::from_id_salt(("request_status", r.id)).selected_text(RichText::new(e.status.title()).color(status_color(e.status))).show_ui(ui, |ui| {
                    for s in RequestStatus::ALL {
                        ui.selectable_value(&mut e.status, s, RichText::new(s.title()).color(status_color(s)));
                    }
                });
                ui.end_row();
                ui.label(tr("Revision"));
                let shown = if e.revision.is_empty() { tr("(none)").to_string() } else { e.revision.clone() };
                egui::ComboBox::from_id_salt(("request_revision", r.id)).selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut e.revision, String::new(), tr("(none)"));
                    let mut names: Vec<String> = session.prj.revisions.iter().filter(|r| r.is_revision()).map(|r| r.name.clone()).collect();
                    let next = openecraft_core::revision::next_name(&session.prj);
                    if !names.contains(&next) {
                        names.push(next);
                    }
                    for n in names {
                        ui.selectable_value(&mut e.revision, n.clone(), n);
                    }
                });
                ui.end_row();
                ui.label(tr("Devices"));
                let devices_id = ui.make_persistent_id(("request_devices", r.id));
                // Refilled when another request is shown, or the list changed (undo, import) while the field is not being typed in.
                let shown: Vec<String> = r.devices.iter().map(|d| d.to_string()).collect();
                if st.devices_for != r.id || (st.devices_from != shown && !ui.memory(|m| m.has_focus(devices_id))) {
                    st.devices = shown.join(", ");
                    st.devices_from = shown;
                    st.devices_for = r.id;
                }
                if ui.add(egui::TextEdit::singleline(&mut st.devices).id(devices_id).hint_text(tr("Device tags, separated by commas")).desired_width(f32::INFINITY)).changed() {
                    let typed: Vec<String> = st.devices.split(',').map(|d| d.trim().to_string()).filter(|d| !d.is_empty()).collect();
                    openecraft_core::model::device_ref::set_texts(&mut e.devices, typed.clone());
                    st.devices_from = typed;
                }
                ui.end_row();
            });
        });
        ui.add_space(6.0);
        let mut goto = None;
        let mut show_comment = None;
        let (add_comment, delete) = openecraft_ui::ui_kit::card(ui, |ui| {
            egui::CollapsingHeader::new(RichText::new(tr_fmt!("Affected pages ({})", e.pages.len())).strong()).id_salt(("request_pages", r.id)).show(ui, |ui| {
                for (i, pg) in session.prj.pages.iter().enumerate() {
                    let mut on = e.pages.contains(&pg.id);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut on, format!("{} {}", structure::page_full_name(pg), pg.description)).changed() {
                            if on {
                                e.pages.push(pg.id);
                            } else {
                                e.pages.retain(|p| *p != pg.id);
                            }
                        }
                        if on && icons::button(ui, Icon::Next, tr("Go to page")).clicked() {
                            goto = Some(i);
                        }
                    });
                }
            });
            openecraft_ui::ui_kit::hairline(ui);
            let comments: Vec<(u64, u64, String)> = session.prj.review.live_comments().filter(|c| c.request == r.id).map(|c| (c.id, c.page, format!("#{} {}: {}", session.prj.review.comment_number(c.id), c.status.title(), c.text.lines().next().unwrap_or("")))).collect();
            openecraft_ui::ui_kit::card_header(ui, &tr_fmt!("Comments ({})", comments.len()));
            for (id, page, text) in comments {
                if ui.link(text).clicked() {
                    show_comment = Some((id, page));
                }
            }
            let add_comment = icons::text_button(ui, Icon::Comment, tr("Comment on the current page")).on_hover_text(tr("Linked to this request")).clicked();
            openecraft_ui::ui_kit::hairline(ui);
            let delete = icons::text_button(ui, Icon::Delete, tr("Delete request")).clicked();
            (add_comment, delete)
        });

        if delete {
            drawn.steps.push(Step::Delete(r.id));
        } else if e != r {
            e.bump();
            drawn.edit = Some(e);
        }
        if add_comment {
            let page_row = session.page;
            let page = session.prj.pages[page_row].id;
            drawn.steps.push(Step::Comment { request: r.id, page_row, page, user: user.to_string(), date: openecraft_ui::io::today() });
        }
        if let Some((id, page)) = show_comment {
            if let Some(pi) = session.prj.pages.iter().position(|p| p.id == page) {
                out.jump = Some(pi);
            }
            out.review = Some(Hit::Comment(id));
        }
        if let Some(i) = goto {
            out.jump = Some(i);
        }
    }
}
