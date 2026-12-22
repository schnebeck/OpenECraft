//! Project server window and shared editing: opening and saving projects on the
//! project server, locks on pages and on the project data. Changes without a lock
//! request it; changes of what another user has locked are taken back. Local changes
//! replaced by the server's version are kept (`Remote::kept`) to be compared, exported
//! or taken over again.

use egui::RichText;
use openecraft_core::collab::{CopySource, ProjectMeta};
use openecraft_ui::icons::{self, Icon};
use openecraft_parts::date_time_from_unix;
use openecraft_i18n::{tr, tr_fmt};

/// What the dialog of a server project's properties asks for.
#[derive(Clone, Copy)]
pub enum DraftAction {
    /// Create the copy, or save the changed properties.
    Confirm,
    Reload,
    Close,
}

/// Who created a project on the server and when, and what it was copied from; none
/// if the server has no record (projects of earlier servers).
pub fn created_text(meta: &ProjectMeta, from: Option<&CopySource>) -> Option<String> {
    if meta.created_by.is_empty() && meta.created_at == 0 {
        return None;
    }
    let by = if meta.created_by.is_empty() { tr("Unknown") } else { meta.created_by.as_str() };
    let when = if meta.created_at == 0 { tr("Unknown").to_string() } else { utc(meta.created_at) };
    Some(match from {
        Some(from) => tr_fmt!("{}, {} (copy of {}, revision {})", by, when, from.name, from.revision),
        None => format!("{by}, {when}"),
    })
}

/// What to do with a kept copy of local changes.
#[derive(Clone, Copy)]
pub enum KeptAction {
    Compare,
    TakeOver,
    Export,
    Discard,
}

/// Created by, last changed by and last changed at as the project list shows them:
/// what the server does not know (projects of earlier servers) is named so.
pub fn meta_texts(meta: &ProjectMeta) -> [String; 3] {
    let known = |name: &str| if name.is_empty() { tr("Unknown").to_string() } else { name.to_string() };
    [known(&meta.created_by), known(&meta.changed_by), if meta.changed_at == 0 { tr("Unknown").to_string() } else { utc(meta.changed_at) }]
}

pub fn utc(secs: u64) -> String {
    format!("{} UTC", date_time_from_unix(secs))
}

/// What is dragged in the tree of the server's projects.
#[derive(Clone, Debug, PartialEq)]
enum Dragged {
    Project(String),
    Folder(String),
}

/// A click in the tree of the server's projects, done after it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum TreeAction {
    /// The project is selected (`true`: and opened).
    Select(String, bool),
    /// The project moves to the folder (`""`: the top level).
    Move(String, String),
    /// The folder moves into another one (`""`: the top level).
    MoveFolder(String, String),
    NewFolder(String),
    Rename(String),
    Delete(String),
}

/// The projects of the server in their folders as rows of a table: name, project, pages,
/// users, who created and changed them, when. Folders open and close with a click; projects
/// and folders are dragged onto a folder (or onto *Top level*) to move them there, and a
/// right click offers the same. Servers without folders show the projects alone.
pub fn project_tree(ui: &mut egui::Ui, remote: &mut crate::remote::Remote, selected: Option<&str>, has_user: bool) -> Vec<TreeAction> {
    use crate::remote::folders::{rows, Row};
    use openecraft_core::collab::folders::{folder_name, parent};
    let mut actions = Vec::new();
    let organize = remote.folders.is_some();
    let folders = remote.folders.clone().unwrap_or_default();
    let view = &mut remote.folder_view;
    let rows = rows(&folders, &remote.projects, &view.open, &view.filter);
    let searching = !view.filter.trim().is_empty();
    let dragging = egui::DragAndDrop::has_payload_of_type::<Dragged>(ui.ctx());
    let indent = |ui: &mut egui::Ui, depth: usize| ui.add_space(depth as f32 * 16.0);
    // Where a drop lands: a folder of the tree or the top level.
    let dropped = |r: &egui::Response, into: &str, actions: &mut Vec<TreeAction>| {
        if let Some(d) = r.dnd_release_payload::<Dragged>() {
            match &*d {
                Dragged::Project(name) => actions.push(TreeAction::Move(name.clone(), into.to_string())),
                Dragged::Folder(path) if parent(path) != into => actions.push(TreeAction::MoveFolder(path.clone(), into.to_string())),
                Dragged::Folder(_) => {}
            }
        }
    };
    egui::Grid::new("remote_projects").striped(true).num_columns(7).show(ui, |ui| {
        for h in [tr("Name"), tr("Project"), tr("Pages"), tr("Users"), tr("Created by"), tr("Last changed by"), tr("Last changed")] {
            ui.strong(h);
        }
        ui.end_row();
        if organize && dragging {
            let r = ui.selectable_label(false, RichText::new(tr("Top level")).italics()).on_hover_text(tr("Drop here to move to the top level"));
            dropped(&r, "", &mut actions);
            ui.end_row();
        }
        for row in &rows {
            match row {
                Row::Folder { path, depth, open, projects } => {
                    let r = ui
                        .horizontal(|ui| {
                            indent(ui, *depth);
                            let (rect, toggle) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                            icons::paint(ui.painter(), rect, if *open { Icon::ChevronDown } else { Icon::ChevronRight }, ui.visuals().weak_text_color());
                            icons::show(ui, Icon::FolderOpen, 16.0);
                            let r = ui.selectable_label(false, RichText::new(folder_name(path)).strong()).interact(egui::Sense::drag());
                            if !searching && (toggle.clicked() || r.clicked()) {
                                if *open {
                                    view.open.remove(path);
                                } else {
                                    view.open.insert(path.clone());
                                }
                            }
                            r
                        })
                        .inner;
                    if organize {
                        r.dnd_set_drag_payload(Dragged::Folder(path.clone()));
                        if r.dnd_hover_payload::<Dragged>().is_some() {
                            ui.painter().rect_stroke(r.rect.expand(1.0), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Outside);
                        }
                        dropped(&r, path, &mut actions);
                        r.context_menu(|ui| {
                            if ui.button(tr("New folder in it…")).clicked() {
                                actions.push(TreeAction::NewFolder(path.clone()));
                            }
                            if ui.button(tr("Rename folder…")).clicked() {
                                actions.push(TreeAction::Rename(path.clone()));
                            }
                            let empty = *projects == 0;
                            let delete = ui.add_enabled(empty, egui::Button::new(tr("Delete folder"))).on_disabled_hover_text(tr("Move the projects out of the folder first"));
                            if delete.clicked() {
                                actions.push(TreeAction::Delete(path.clone()));
                            }
                        });
                    }
                    ui.weak(tr_fmt!("{} projects", projects));
                    ui.end_row();
                }
                Row::Project { index, depth } => {
                    let p = &remote.projects[*index];
                    let [created_by, changed_by, changed_at] = meta_texts(&p.meta);
                    let r = ui
                        .horizontal(|ui| {
                            indent(ui, *depth + usize::from(organize));
                            ui.selectable_label(selected == Some(p.name.as_str()), &p.name).interact(egui::Sense::drag())
                        })
                        .inner;
                    if r.clicked() {
                        actions.push(TreeAction::Select(p.name.clone(), false));
                    }
                    if r.double_clicked() && has_user {
                        actions.push(TreeAction::Select(p.name.clone(), true));
                    }
                    if organize {
                        r.dnd_set_drag_payload(Dragged::Project(p.name.clone()));
                        r.context_menu(|ui| {
                            ui.menu_button(tr("Move to"), |ui| {
                                if !p.folder.is_empty() && ui.button(tr("Top level")).clicked() {
                                    actions.push(TreeAction::Move(p.name.clone(), String::new()));
                                }
                                for f in folders.iter().filter(|f| **f != p.folder) {
                                    if ui.button(f).clicked() {
                                        actions.push(TreeAction::Move(p.name.clone(), f.clone()));
                                    }
                                }
                            });
                        });
                    }
                    ui.label(&p.title);
                    ui.label(p.pages.to_string());
                    ui.label(p.users.join(", "));
                    let created = ui.label(created_by);
                    if p.meta.created_at > 0 {
                        created.on_hover_text(tr_fmt!("Created {}", utc(p.meta.created_at)));
                    }
                    ui.label(changed_by);
                    ui.label(changed_at);
                    ui.end_row();
                }
            }
        }
    });
    if rows.is_empty() && searching {
        ui.weak(tr("No projects found"));
    }
    actions
}

/// The row that names a new folder or renames one; `Some(path)` when confirmed.
pub fn folder_edit_row(ui: &mut egui::Ui, edit: &mut crate::remote::folders::FolderEdit, taken: &[String]) -> Option<Option<String>> {
    use openecraft_core::collab::folders::{folder_name, join, valid_folder, valid_folder_name};
    let mut answer = None;
    ui.horizontal(|ui| {
        match &edit.from {
            Some(from) => ui.label(tr_fmt!("Rename the folder {} to", folder_name(from))),
            None if edit.parent.is_empty() => ui.label(tr("New folder")),
            None => ui.label(tr_fmt!("New folder in {}", edit.parent)),
        };
        let r = ui.add(openecraft_ui::ui_kit::text_field(ui, &mut edit.name, 200.0).hint_text(tr("Name of the folder")));
        let path = join(&edit.parent, edit.name.trim());
        let ok = valid_folder_name(edit.name.trim()) && valid_folder(&path) && !taken.contains(&path);
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let confirm = ui.add_enabled(ok, egui::Button::new(tr("OK"))).on_disabled_hover_text(tr("A name not used in this folder, without /"));
        if ok && (confirm.clicked() || enter) {
            answer = Some(Some(path));
        }
        if ui.button(tr("Cancel")).clicked() {
            answer = Some(None);
        }
    });
    answer
}
