//! Manufacturer catalogs shipped with OpenECraft, each a parts folder (`catalogs/<id>/`:
//! `catalog.json` with the catalog and the links of its parts, a file per part below
//! `parts/` as a project folder writes it, plan 3.10), the logo in
//! `catalogs/logos/<id>.svg`: installed into new databases of the parts server and with
//! `--install-catalogs`; the example projects take their manufacturer parts from them.

use crate::portal::Catalog;
use crate::{add_generated_models, Part, PartLink};
use serde::Deserialize;

/// Catalog id, its `catalog.json` and its part files, one entry per folder of `catalogs/`
/// (`build.rs`).
const FILES: &[(&str, &str, &[&str])] = include!(concat!(env!("OUT_DIR"), "/bundled.rs"));

/// The logos of the bundled catalogs: the companies' logos from Wikimedia Commons, or
/// neutral badges with the name where it has no freely licensed one (sources and
/// licences: `catalogs/logos/README.md`). Administrators replace them on their server.
const LOGOS: &[(&str, &str)] = &[
    ("abb", include_str!("../catalogs/logos/abb.svg")),
    ("beckhoff", include_str!("../catalogs/logos/beckhoff.svg")),
    ("cosmo", include_str!("../catalogs/logos/cosmo.svg")),
    ("dehn", include_str!("../catalogs/logos/dehn.svg")),
    ("gira", include_str!("../catalogs/logos/gira.svg")),
    ("hager", include_str!("../catalogs/logos/hager.svg")),
    ("janitza", include_str!("../catalogs/logos/janitza.svg")),
    ("ledvance", include_str!("../catalogs/logos/ledvance.svg")),
    ("jinko", include_str!("../catalogs/logos/jinko.svg")),
    ("longi", include_str!("../catalogs/logos/longi.svg")),
    ("loxone", include_str!("../catalogs/logos/loxone.svg")),
    ("mdt", include_str!("../catalogs/logos/mdt.svg")),
    ("mennekes", include_str!("../catalogs/logos/mennekes.svg")),
    ("merten", include_str!("../catalogs/logos/merten.svg")),
    ("phoenix_contact", include_str!("../catalogs/logos/phoenix_contact.svg")),
    ("pylontech", include_str!("../catalogs/logos/pylontech.svg")),
    ("schneider_electric", include_str!("../catalogs/logos/schneider_electric.svg")),
    ("siemens", include_str!("../catalogs/logos/siemens.svg")),
    ("signify", include_str!("../catalogs/logos/signify.svg")),
    ("spelsberg", include_str!("../catalogs/logos/spelsberg.svg")),
    ("striebel_john", include_str!("../catalogs/logos/striebel_john.svg")),
    ("victron", include_str!("../catalogs/logos/victron.svg")),
    ("wago", include_str!("../catalogs/logos/wago.svg")),
    ("weidmueller", include_str!("../catalogs/logos/weidmueller.svg")),
];

/// A catalog with its parts.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Bundle {
    pub catalog: Catalog,
    pub parts: Vec<Part>,
    /// Links every part of the catalog gets, with its fields put in
    /// ([`PartLink::expand`]: `{order_number}`, `{type_number}`, `{number}`): the
    /// manufacturer's product page of each part.
    pub part_links: Vec<PartLink>,
    /// The logo (SVG) the server gives the catalog while it has none.
    #[serde(skip)]
    pub logo: Option<&'static str>,
}

/// The logo of a bundled catalog (SVG).
pub fn logo(id: &str) -> Option<&'static str> {
    LOGOS.iter().find(|(i, _)| i.eq_ignore_ascii_case(id)).map(|(_, svg)| *svg)
}

pub fn ids() -> Vec<&'static str> {
    FILES.iter().map(|(id, _, _)| *id).collect()
}

/// A bundled catalog; its parts refer to it, get the licence of the catalog, the links of its
/// templates and generated models where they have none.
pub fn load(id: &str) -> Result<Bundle, String> {
    let (_, head, files) = FILES.iter().find(|(i, _, _)| i.eq_ignore_ascii_case(id)).ok_or_else(|| format!("unknown catalog {id} (bundled: {})", ids().join(", ")))?;
    let mut bundle: Bundle = serde_json::from_str(head).map_err(|e| format!("catalog {id}: {e}"))?;
    for file in *files {
        bundle.parts.extend(crate::variant::read_parts(file.as_bytes()).ok_or_else(|| format!("catalog {id}: a part file holds no part"))?);
    }
    fill(&mut bundle);
    bundle.logo = logo(id);
    Ok(bundle)
}

/// A catalog in one file (`{ catalog, part_links, parts }`), its parts filled in as [`load`]
/// fills them; without its logo.
pub fn parse(text: &str) -> Result<Bundle, String> {
    let mut bundle: Bundle = serde_json::from_str(text).map_err(|e| e.to_string())?;
    fill(&mut bundle);
    Ok(bundle)
}

fn fill(bundle: &mut Bundle) {
    for p in &mut bundle.parts {
        p.catalog = bundle.catalog.id.clone();
        if p.licence.trim().is_empty() {
            p.licence = bundle.catalog.licence.clone();
        }
        p.revision = 0;
        p.modified = 0;
        for t in &bundle.part_links {
            if !t.misses_field(p) {
                let link = t.expand(p);
                p.add_link(link);
            }
        }
        add_generated_models(p);
    }
    bundle.catalog.logo = None;
}

pub fn all() -> Result<Vec<Bundle>, String> {
    ids().into_iter().map(load).collect()
}

/// The generic catalog and the parts of all bundled catalogs: the data a new parts
/// server starts with.
pub fn default_parts() -> Vec<Part> {
    let mut parts = crate::default_catalog();
    parts.extend(all().unwrap_or_default().into_iter().flat_map(|b| b.parts));
    parts
}

#[cfg(test)]
mod tests;
