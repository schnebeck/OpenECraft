//! Blocking client for the project server (`openecraft-project-server`): opens a shared project to read it, with the
//! rights the server grants on it. The requests come from `openecraft_client`; changes are not sent back.

use crate::args::Options;
use crate::parts_server::{Http, Transport};
use openecraft_client::{decode, ehttp, ProjectEndpoint};
use openecraft_core::collab::{ProjectSummary, Rights, ServerInfo, Snapshot};
use openecraft_core::model::Project;
use openecraft_i18n::tr_fmt;

pub struct ProjectServer {
    pub endpoint: ProjectEndpoint,
    pub transport: Box<dyn Transport>,
}

impl ProjectServer {
    /// The server the user named: `--project-server` / `--project-token`, otherwise `OPENECRAFT_PROJECT_SERVER` /
    /// `OPENECRAFT_PROJECT_TOKEN` of `env`.
    pub fn from_settings(o: &Options, env: impl Fn(&str) -> Option<String>) -> Option<ProjectServer> {
        let given = |option: &Option<String>, name: &str| option.clone().or_else(|| env(name)).filter(|v| !v.trim().is_empty());
        let url = given(&o.project_server, "OPENECRAFT_PROJECT_SERVER")?;
        let token = given(&o.project_token, "OPENECRAFT_PROJECT_TOKEN").unwrap_or_default();
        Some(ProjectServer { endpoint: ProjectEndpoint { url, token }, transport: Box::new(Http) })
    }

    fn get<T: serde::de::DeserializeOwned>(&self, request: ehttp::Request) -> Result<T, String> {
        decode(self.transport.fetch(&request))
    }

    /// The project `name` as it is on the server and what the user of the token may do with it.
    pub fn open(&self, name: &str) -> Result<(Project, Rights), String> {
        let list: Vec<ProjectSummary> = self.get(self.endpoint.list())?;
        let summary = list.into_iter().find(|p| p.name == name).ok_or_else(|| {
            openecraft_api::coded(openecraft_api::ErrorKind::NotFound, tr_fmt!("The project server has no project {} for this user", name))
        })?;
        // A server too old to tell the rights: the role of the user.
        let role = if summary.rights.is_empty() { self.get::<ServerInfo>(self.endpoint.info())?.user.and_then(|u| u.role) } else { None };
        let snapshot: Snapshot = self.get(self.endpoint.snapshot(name))?;
        Ok((snapshot.project, Rights::of_server(&summary.rights, role)))
    }
}

#[cfg(test)]
mod tests;
