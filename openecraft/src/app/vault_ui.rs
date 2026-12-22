use super::App;
use crate::io::{Loaded, Purpose, PROJECT_EXT};
use crate::vault::{Origin, Reply, Use};
use openecraft_api::params::text;
use openecraft_client::vault::{item_records, FileVersion};
use openecraft_integration::integration::CONNECTORS;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::part_editor::ModelKind;
use serde_json::Map;
pub(crate) use openecraft_panes::app::vault_ui::*;

impl App {
    /// Handles the answers of the vault.
    pub(super) fn poll_vault(&mut self, ctx: &egui::Context) {
        for reply in self.vault.poll(ctx) {
            match reply {
                Reply::Downloaded(using, file, Ok(bytes)) => self.use_vault_file(ctx, using, &file, bytes),
                Reply::Uploaded(project, Ok(up)) => {
                    if project {
                        let folder = if up.version.parent_folder_id.is_empty() { self.vault.folder() } else { up.version.parent_folder_id.clone() };
                        self.vault.origin = Some(Origin { folder, name: up.version.name.clone() });
                        if self.session.history.rev == self.vault_ui.saving_rev {
                            self.session.mark_saved();
                        }
                    }
                    self.notify(ctx, self.vault.status.clone());
                }
                Reply::Items(Ok(found)) => {
                    if found.is_empty() {
                        self.notify(ctx, tr("No Vault item matches a part of the project"));
                    } else {
                        self.integration_review("plm", "Autodesk Vault", item_records(&found));
                        self.notify(ctx, tr_fmt!("{} Vault items found: review the changes in the integration window", found.len()));
                    }
                }
                Reply::SignedIn(Err(_)) | Reply::Downloaded(_, _, Err(_)) | Reply::Uploaded(_, Err(_)) | Reply::Items(Err(_)) => self.notify_error(ctx, self.vault.status.clone()),
                Reply::SignedIn(Ok(_)) | Reply::Contents(..) | Reply::SignedOut => {}
            }
        }
    }

    /// A downloaded file of the vault is used as chosen.
    fn use_vault_file(&mut self, ctx: &egui::Context, using: Use, file: &FileVersion, bytes: Vec<u8>) {
        let loaded = |purpose| Loaded { purpose, name: file.name.clone(), bytes: bytes.clone(), folder: None, handle: None };
        match using {
            Use::Project => match openecraft_core::archive::read_project(&bytes) {
                Ok((prj, conv)) => {
                    let folder = if file.parent_folder_id.is_empty() { self.vault.folder() } else { file.parent_folder_id.clone() };
                    let origin = Origin { folder, name: file.name.clone() };
                    let note = tr_fmt!("Opened {} from Vault (version {})", file.name, file.version_number());
                    let open = Box::new(move |app: &mut App, _: &egui::Context| {
                        // Saving goes back to the vault (Check in project), not to a local file.
                        app.replace_project(prj, None);
                        app.vault.origin = Some(origin);
                    });
                    // Earlier versions stay in the vault.
                    let up = super::files::Upgrade { name: file.name.clone(), conv, keep: super::files::Keep::Stays, question: String::new(), note: Some(note), handle: None, open, decline: |_| {} };
                    self.ask_upgrade(ctx, up);
                }
                Err(e) => self.notify_error(ctx, e),
            },
            Use::Parts => self.import_parts(ctx, "", &bytes),
            Use::Model => {
                let number = self.vault_ui.model_part.clone();
                let kind = if file.name.to_lowercase().ends_with(".svg") { ModelKind::Front2d } else { ModelKind::Mesh3d };
                let msg = import_part_model(&mut self.session, &mut self.parts_db, &number, kind, &file.name, &bytes).unwrap_or_else(|e| tr_fmt!("Model import failed: {}", e));
                self.notify(ctx, msg);
            }
            Use::Drawing => self.import_drawing(ctx, &loaded(Purpose::Drawing)),
            Use::Document => self.load_document(ctx, &loaded(Purpose::Document)),
            Use::Integration => {
                let id = CONNECTORS[self.vault_ui.connector.min(CONNECTORS.len() - 1)].id;
                self.integration_review(id, &file.name, String::from_utf8_lossy(&bytes).into_owned());
            }
            Use::Save => {
                let ext = file.name.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_else(|| "bin".into());
                self.save_bytes(ctx, file.name.clone(), (tr("File"), &ext), &bytes);
            }
        }
    }

    /// What the Vault pane offers to put into the vault: the project, the exports of the plugins and the files of the
    /// connectors.
    pub(super) fn vault_offers(&self) -> Vec<Offer> {
        std::iter::once(What::Project)
            .chain(self.plugins.exporters().map(|e| What::Export(e.name.clone())))
            .chain((0..CONNECTORS.len()).map(What::Connector))
            .map(|what| Offer { title: self.what_title(&what), name: self.vault_name_for(&what), what })
            .collect()
    }

    fn what_title(&self, what: &What) -> String {
        match what {
            What::Project => tr("Project file").to_string(),
            What::Export(name) => self.plugins.exporter(name).map(|e| text(&e.title).to_string()).unwrap_or_else(|| name.clone()),
            What::Connector(i) => CONNECTORS.get(*i).map(|c| format!("{} – {}", c.system.title(), tr(c.title))).unwrap_or_default(),
        }
    }

    /// File name in the vault for `what`.
    pub(super) fn vault_name_for(&self, what: &What) -> String {
        match what {
            What::Project => self.vault.origin.as_ref().map(|o| o.name.clone()).unwrap_or_else(|| self.suggested_name(PROJECT_EXT)),
            What::Export(name) => self.plugins.exporter(name).map(|e| self.suggested_name(&e.extension)).unwrap_or_default(),
            What::Connector(i) => CONNECTORS.get(*i).map(|c| c.file_name(&openecraft_core::projects::file_stem(&self.session.prj.info.name))).unwrap_or_default(),
        }
    }

    /// Content of what is put into the vault.
    fn vault_content(&mut self, what: &What) -> Result<Vec<u8>, String> {
        self.plugins.may_export()?;
        match what {
            What::Project => self.session.prj.checked_json().map(String::into_bytes),
            What::Export(name) => {
                let e = self.plugins.exporter(name).cloned().ok_or_else(|| tr_fmt!("Unknown format: {}", name))?;
                let mut extra = Map::new();
                if let Some(h) = self.harness_ui.sel.clone().or_else(|| self.session.prj.harnesses.first().map(|h| h.tag.clone())).filter(|_| e.params.iter().any(|p| p.name == "harness")) {
                    extra.insert("harness".into(), h.into());
                }
                self.exporter_output(&e, None, extra).map(|(_, bytes)| bytes)
            }
            What::Connector(i) => {
                let c = CONNECTORS.get(*i).ok_or_else(|| tr_fmt!("Unknown connector: {}", i))?;
                let today = self.today();
                match crate::app::integration_ui::integration_step(&mut self.session, &self.plugins, crate::app::integration_ui::Step::Export(c, today))? {
                    crate::app::integration_ui::Done::Text(text) => Ok(text.into_bytes()),
                    _ => Err("the export gave no file".to_string()),
                }
            }
        }
    }

    pub(super) fn vault_action(&mut self, ctx: &egui::Context, a: Action) {
        match a {
            Action::SignIn => self.vault.sign_in(),
            Action::SignOut => self.vault.sign_out(),
            Action::Refresh => self.vault.refresh(),
            Action::Up(depth) => self.vault.up_to(depth),
            Action::Enter(id, name) => self.vault.enter(&id, &name),
            Action::Search => self.vault.find(),
            Action::Import(file, Use::Project) => self.request_replace(ctx, super::Replace::Vault(Box::new(file))),
            Action::Import(file, using) => self.vault.download(file, using),
            Action::Upload => {
                let what = self.vault_ui.what.clone();
                let name = self.vault_ui.name.trim().to_string();
                if name.is_empty() {
                    return self.notify(ctx, tr_fmt!("Missing parameter: {}", tr("File name")));
                }
                match self.vault_content(&what) {
                    Ok(data) => {
                        self.vault_ui.saving_rev = self.session.history.rev;
                        let folder = self.vault.folder();
                        let comment = std::mem::take(&mut self.vault_ui.comment);
                        self.vault.upload(&folder, &name, data, &comment, what == What::Project);
                    }
                    Err(e) => self.notify_error(ctx, tr_fmt!("Export failed: {}", e)),
                }
            }
            Action::CheckIn => {
                if let Err(e) = self.check_in_project() {
                    self.notify_error(ctx, tr_fmt!("Saving failed: {}", e));
                }
            }
            Action::SyncItems => {
                let numbers = self.session.prj.parts.iter().map(|p| p.number.clone()).collect();
                self.vault.lookup_items(numbers);
            }
        }
    }

    /// Checks the main project in as a new version of the file it was opened from,
    /// whichever window is in front. An error: a drawing of it cannot be read.
    pub(super) fn check_in_project(&mut self) -> Result<(), String> {
        self.with_main(|app| {
            let Some(o) = app.vault.origin.clone() else { return Ok(()) };
            app.plugins.may_export()?;
            let data = app.session.prj.checked_json()?.into_bytes();
            app.vault_ui.saving_rev = app.session.history.rev;
            let comment = std::mem::take(&mut app.vault_ui.comment);
            app.vault.upload(&o.folder, &o.name, data, &comment, true);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
