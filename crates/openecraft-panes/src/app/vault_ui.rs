//! Autodesk Vault window: signing in, browsing and searching the folders of the vault,
//! importing one of its files (project, parts, 2D / 3D model of a part, drawing,
//! document, file of another system) and putting the project, exports and connector
//! exports into the vault. The client is `crate::vault`.

use crate::session::Session;
use crate::vault::{Use, Vault};
use egui::RichText;
use openecraft_client::vault::{Entry, FileVersion};
use openecraft_core::model::Project;
use openecraft_core::parts::PartsDb;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_integration::integration::CONNECTORS;
use openecraft_ui::icons::{self, Icon};
use openecraft_ui::part_editor::{self as pe, ModelKind};

/// Puts the model of the vault file `name` into the part `number`: into the project's part as the step
/// `assign_model`, else into the database's. Gives the message to show; a model that cannot be read changes
/// nothing.
pub fn import_part_model(session: &mut Session, db: &mut PartsDb, number: &str, kind: ModelKind, name: &str, bytes: &[u8]) -> Result<String, String> {
    if session.prj.parts.iter().any(|p| p.number == number) {
        return super::edit_step(session, "assign_model", |prj| {
            let part = prj.parts.iter_mut().find(|p| p.number == number).ok_or_else(|| tr_fmt!("part {} not found", number))?;
            pe::apply_model(part, kind, name, bytes)
        });
    }
    db.change(number, |part| pe::apply_model(part, kind, name, bytes)).ok_or_else(|| tr_fmt!("part {} not found", number))?
}

/// Example address of a Vault server (not translated).
pub const URL_HINT: &str = "https://vault.example.com";

/// What is put into the vault.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum What {
    #[default]
    Project,
    /// An export of the registry, by name.
    Export(String),
    /// A connector of the integration layer, by index.
    Connector(usize),
}

#[derive(Default)]
pub struct VaultUi {
    /// Use of the selected file; None: by its name.
    pub using: Option<Use>,
    /// Project part that gets a downloaded model.
    pub model_part: String,
    /// Connector reading a file of another system.
    pub connector: usize,
    pub what: What,
    pub name: String,
    pub comment: String,
    /// History revision of the project when it was checked in.
    pub saving_rev: u64,
}

pub enum Action {
    SignIn,
    SignOut,
    Refresh,
    Up(usize),
    Enter(String, String),
    Search,
    Import(FileVersion, Use),
    Upload,
    CheckIn,
    SyncItems,
}

/// One thing the Vault pane offers to put into the vault: its title and the file name it gets there.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub what: What,
    pub title: String,
    pub name: String,
}

/// The Vault pane: signing in, the folders and files of the vault, the import of the selected file and the upload. It
/// changes only the vault's fields and its own state; the clicks are given back. `offers` (the project, the exports
/// and the connectors) are only read once signed in.
pub fn vault_pane(vault: &mut Vault, st: &mut VaultUi, prj: &Project, db: &PartsDb, offers: &[Offer], ui: &mut egui::Ui) -> Vec<Action> {
    let mut actions = Vec::new();
    ui.scope(|ui| {
        egui::ScrollArea::vertical().id_salt("vault_pane").auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| login(vault, ui, &mut actions));
            if vault.signed_in {
                ui.add_space(6.0);
                openecraft_ui::ui_kit::card(ui, |ui| browser(vault, st, ui, &mut actions));
                ui.add_space(6.0);
                openecraft_ui::ui_kit::card(ui, |ui| import(vault, st, prj, db, ui, &mut actions));
                ui.add_space(6.0);
                openecraft_ui::ui_kit::card(ui, |ui| {
                    export(vault, st, offers, ui, &mut actions);
                    openecraft_ui::ui_kit::hairline(ui);
                    if ui
                        .button(tr("Update part links from Vault items"))
                        .on_hover_text(tr("Finds the Vault items of the project parts by item number or Part Number property and shows the changes of item ID, revision and lifecycle state for review"))
                        .clicked()
                    {
                        actions.push(Action::SyncItems);
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if vault.busy() {
                    ui.spinner();
                }
                ui.label(RichText::new(&vault.status).weak());
            });
        });
    });
    actions
}

fn login(v: &mut Vault, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    if v.signed_in {
        ui.horizontal(|ui| {
            ui.label(tr_fmt!("Signed in to {} as {}", v.vault_name, v.user));
            ui.weak(v.url.trim());
            if ui.button(tr("Sign out")).clicked() {
                actions.push(Action::SignOut);
            }
        });
        return;
    }
    let field_w = (ui.available_width() - 120.0).clamp(150.0, 320.0);
    egui::Grid::new("vault_login").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Server"));
        ui.add(egui::TextEdit::singleline(&mut v.url).hint_text(URL_HINT).desired_width(field_w));
        ui.end_row();
        ui.label(tr("Vault"));
        ui.add(egui::TextEdit::singleline(&mut v.vault_name).desired_width(field_w));
        ui.end_row();
        ui.label(tr("User name"));
        ui.add(egui::TextEdit::singleline(&mut v.user).desired_width(field_w));
        ui.end_row();
        ui.label(tr("Password"));
        let r = ui.add(egui::TextEdit::singleline(&mut v.password).password(true).desired_width(field_w));
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            actions.push(Action::SignIn);
        }
        ui.end_row();
        ui.label(tr("Access token"));
        ui.add(egui::TextEdit::singleline(&mut v.token).password(true).hint_text(tr("Instead of user name and password")).desired_width(field_w));
        ui.end_row();
    });
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!v.url.trim().is_empty() && !v.busy(), egui::Button::new(tr("Sign in"))).clicked() {
            actions.push(Action::SignIn);
        }
        ui.weak(tr("Vault Professional 2025.2 or newer (Vault Data API)"));
    });
}

fn browser(v: &mut Vault, st: &mut VaultUi, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        if icons::text_button(ui, Icon::Rotate, tr("Refresh")).clicked() {
            actions.push(Action::Refresh);
        }
        if ui.link("$").clicked() {
            actions.push(Action::Up(0));
        }
        for (i, (_, name)) in v.path.iter().enumerate() {
            ui.label("/");
            if ui.link(name).clicked() {
                actions.push(Action::Up(i + 1));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let search_w = (ui.available_width() - 90.0).clamp(140.0, 320.0);
        let r = ui.add(egui::TextEdit::singleline(&mut v.search).hint_text(tr("Search below this folder")).desired_width(search_w));
        if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || icons::text_button(ui, Icon::Find, tr("Search")).clicked() {
            actions.push(Action::Search);
        }
    });
    egui::ScrollArea::both().id_salt("vault_entries").max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new("vault_grid").num_columns(4).striped(true).show(ui, |ui| {
            ui.strong(tr("Name"));
            ui.strong(tr("Version"));
            ui.strong(tr("Revision"));
            ui.strong(tr("State"));
            ui.end_row();
            for (i, e) in v.entries.iter().enumerate() {
                match e {
                    Entry::Folder(f) => {
                        if ui.selectable_label(false, format!("🗀 {}", f.name)).clicked() {
                            actions.push(Action::Enter(f.id.clone(), f.name.clone()));
                        }
                        ui.label("");
                        ui.label("");
                        ui.label("");
                    }
                    Entry::File(f) => {
                        let name = if f.is_checked_out { format!("{} 🔒", f.name) } else { f.name.clone() };
                        let r = ui.selectable_label(v.selected == Some(i), name);
                        if r.clicked() {
                            v.selected = Some(i);
                            st.using = None;
                        }
                        if f.is_checked_out {
                            r.on_hover_text(tr("Checked out"));
                        }
                        ui.label(f.version_number().to_string());
                        ui.label(&f.revision);
                        ui.label(&f.state);
                    }
                    Entry::Item(it) => {
                        ui.label(format!("{} {}", it.number, it.title));
                        ui.label(it.version.round().to_string());
                        ui.label(&it.revision);
                        ui.label(&it.state);
                    }
                }
                ui.end_row();
            }
        });
    });
    if v.total > v.entries.len() {
        ui.weak(tr_fmt!("{} of {} entries shown: search to narrow the list", v.entries.len(), v.total));
    }
}

fn import(v: &Vault, st: &mut VaultUi, prj: &Project, db: &PartsDb, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let file = match v.selected.and_then(|i| v.entries.get(i)) {
        Some(Entry::File(f)) => f.clone(),
        _ => {
            ui.weak(tr("Select a file to import it"));
            return;
        }
    };
    let using = st.using.unwrap_or_else(|| Use::guess(&file.name));
    ui.horizontal_wrapped(|ui| {
        ui.strong(&file.name);
        egui::ComboBox::from_id_salt("vault_use").width(240.0).selected_text(using.title()).show_ui(ui, |ui| {
            for u in Use::ALL {
                if ui.selectable_label(u == using, u.title()).clicked() {
                    st.using = Some(u);
                }
            }
        });
        match using {
            Use::Model => {
                ui.label(tr("Part"));
                let shown = if st.model_part.is_empty() { tr("(choose a part)") } else { st.model_part.as_str() };
                egui::ComboBox::from_id_salt("vault_model_part").width(200.0).selected_text(shown).show_ui(ui, |ui| {
                    for p in prj.parts.iter().chain(db.summaries().iter()) {
                        ui.selectable_value(&mut st.model_part, p.number.clone(), &p.number);
                    }
                });
            }
            Use::Integration => {
                let c = &CONNECTORS[st.connector.min(CONNECTORS.len() - 1)];
                egui::ComboBox::from_id_salt("vault_connector").width(260.0).selected_text(format!("{} – {}", c.system.title(), tr(c.title))).show_ui(ui, |ui| {
                    for (i, c) in CONNECTORS.iter().enumerate() {
                        ui.selectable_value(&mut st.connector, i, format!("{} – {}", c.system.title(), tr(c.title)));
                    }
                });
            }
            _ => {}
        }
        let ready = using != Use::Model || !st.model_part.is_empty();
        if ui.add_enabled_ui(ready, |ui| icons::text_button(ui, Icon::Download, tr("Import"))).inner.clicked() {
            actions.push(Action::Import(file.clone(), using));
        }
    });
}

/// The title `offers` give `what`; an export they no longer offer (its plugin switched off) keeps its name.
fn offer_title(offers: &[Offer], what: &What) -> String {
    offers.iter().find(|o| o.what == *what).map(|o| o.title.clone()).unwrap_or_else(|| match what {
        What::Export(name) => name.clone(),
        _ => String::new(),
    })
}

/// The file name `offers` give `what` (empty for one they do not offer).
fn name_of(offers: &[Offer], what: &What) -> String {
    offers.iter().find(|o| o.what == *what).map(|o| o.name.clone()).unwrap_or_default()
}

fn export(v: &Vault, st: &mut VaultUi, offers: &[Offer], ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    if let Some(o) = &v.origin {
        if icons::text_button(ui, Icon::Upload, &tr_fmt!("Check in project as new version of {}", o.name)).on_hover_text(tr("Puts the project into the folder it was opened from")).clicked() {
            actions.push(Action::CheckIn);
        }
    }
    if st.name.is_empty() {
        st.name = name_of(offers, &st.what);
    }
    let mut what = st.what.clone();
    let selected = offer_title(offers, &what);
    let field_w = (ui.available_width() - 140.0).clamp(150.0, 360.0);
    egui::Grid::new("vault_export").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Put into the vault"));
        egui::ComboBox::from_id_salt("vault_what").width(field_w).selected_text(selected).show_ui(ui, |ui| {
            for o in offers {
                if ui.selectable_label(o.what == what, &o.title).clicked() {
                    what = o.what.clone();
                }
            }
        });
        ui.end_row();
        ui.label(tr("File name"));
        ui.add(egui::TextEdit::singleline(&mut st.name).desired_width(field_w));
        ui.end_row();
        ui.label(tr("Comment"));
        ui.add(egui::TextEdit::singleline(&mut st.comment).desired_width(field_w));
        ui.end_row();
    });
    if what != st.what {
        st.name = name_of(offers, &what);
        st.what = what;
    }
    let target = v.folder_path();
    if ui.add_enabled_ui(!v.busy(), |ui| icons::text_button(ui, Icon::Upload, &tr_fmt!("Upload to {}", target))).inner
        .on_hover_text(tr("A file of the same name in the folder gets a new version (checked out and in), otherwise the file is added"))
        .clicked()
    {
        actions.push(Action::Upload);
    }
}

#[cfg(test)]
mod tests;
