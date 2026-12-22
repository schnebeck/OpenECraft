//! Parts server tools: the functions of the parts manager and the data portal
//! (faceted search, catalogs, files, users, roles and grants, favorites, update check)
//! without a window.

use super::{edit_copy, optional, param, Args, Kind, Tool};
use crate::session::Session;
use openecraft_client::{Endpoint, PortalKind};
use openecraft_core::fsys;
use openecraft_core::store::parts_folder;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_parts::access::{Grant, Policy, Right, Role as DefinedRole, Subject, SERVER};
use openecraft_parts::api::{Compact, PartQuery, UserUpdate};
use openecraft_parts::portal::{self, catalog_id, AttachmentKind, Catalog, Facet, Lifecycle, PartsRight, Role, Sort};
use openecraft_parts::{Part, TopGroup};
use serde_json::{json, Value};

const NUMBER: super::Param = param("number", Kind::Str, tr_const!("Part number"));

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "import_eplan_symbols",
        help: tr_const!("Imports EPLAN symbols from a file, a selected article in a folder or all window macros of a folder; from an EPLAN project export (PXF) it reads the symbol definitions into the symbol library like the command import_eplan_symbol_definitions, so that window macros get their connection points"),
        params: &[
            param("path", Kind::Str, tr_const!("EPLAN archive, macro, article XML, vendor folder or project export (PXF)")),
            optional("part", Kind::Str, tr_const!("Part number to import from a vendor folder (without one: all macros of the folder); for a 3D macro, the project part that gets its model")),
            openecraft_api::builtin::drawing::EPLAN_SYMBOLS,
            openecraft_api::builtin::drawing::EPLAN_REFRESH,
        ],
        needs_project: true,
        run: import_eplan_symbols,
    },
    Tool {
        name: "parts_connect",
        help: tr_const!("Sets the parts server (URL and access token, or user and password) and shows its state"),
        params: &[
            optional("kind", Kind::Str, tr_const!("Kind of server: OpenECraft (parts server) or Eplan (EPLAN Data Portal: searching and reading only, the token is the personal access token of the EPLAN account)")),
            optional("url", Kind::Str, tr_const!("Server URL, e.g. http://127.0.0.1:8090")),
            optional("token", Kind::Str, tr_const!("Access token for changes")),
            optional("user", Kind::Str, tr_const!("User name to sign in with")),
            optional("password", Kind::Str, tr_const!("Password of the user")),
        ],
        needs_project: false,
        run: connect,
    },
    Tool {
        name: "parts_sign_in_access",
        help: tr_const!("Signs in to the parts server behind Cloudflare Access in the web browser (managed OAuth) and saves the sign-in for this Windows user; OpenECraft, the command line and MCP use it"),
        params: &[optional("url", Kind::Str, tr_const!("Server URL, e.g. http://127.0.0.1:8090"))],
        needs_project: false,
        run: sign_in_access,
    },
    Tool {
        name: "parts_sign_out_access",
        help: tr_const!("Removes the sign-in with Cloudflare Access saved for the parts server"),
        params: &[optional("url", Kind::Str, tr_const!("Server URL, e.g. http://127.0.0.1:8090"))],
        needs_project: false,
        run: sign_out_access,
    },
    Tool {
        name: "parts_search",
        help: tr_const!("Searches the parts on the parts server (data portal) by text, groups, catalog, lifecycle and technical data; without a parts server, the parts of the project and the built-in catalog"),
        params: &[
            optional("query", Kind::Str, tr_const!("Text in number, type, manufacturer, description, groups or catalog; every word must occur")),
            optional("top_group", Kind::Str, tr_const!("Product top group: Electrical, Fluid, Mechanics or Process")),
            optional("group", Kind::Str, tr_const!("Product group")),
            optional("subgroup", Kind::Str, tr_const!("Product subgroup")),
            optional("manufacturer", Kind::Str, tr_const!("Manufacturer")),
            optional("catalog", Kind::Str, tr_const!("Catalog id")),
            optional("lifecycle", Kind::Str, tr_const!("Lifecycle: Active, PhaseOut or Discontinued")),
            optional("attributes", Kind::Object, tr_const!("Technical data that must match, e.g. {\"Voltage\": \"24 V DC\", \"Poles\": \"3\"}")),
            optional("sort", Kind::Str, tr_const!("Order: Number, Manufacturer, Description, Price or Modified")),
            optional("descending", Kind::Bool, tr_const!("Descending order")),
            optional("offset", Kind::Int, tr_const!("Number of hits to skip")),
            optional("limit", Kind::Int, tr_const!("Maximum number of hits (default 50)")),
            optional("full", Kind::Bool, tr_const!("Return all part data instead of a summary")),
            optional("facets", Kind::Bool, tr_const!("Also return the facets: values of groups, manufacturers, catalogs, lifecycle and technical data with their counts")),
            optional("local", Kind::Bool, tr_const!("Search only the parts of the project and the built-in catalog")),
        ],
        needs_project: false,
        run: search,
    },
    Tool {
        name: "parts_history",
        help: tr_const!("Shows the changes of a part on the parts server, or the part as of one change"),
        params: &[NUMBER, optional("revision", Kind::Int, tr_const!("Revision of the change; returns the part as it was"))],
        needs_project: false,
        run: history,
    },
    Tool {
        name: "parts_attach",
        help: tr_const!("Stores a file (datasheet, image, model, macro …) with a part on the parts server"),
        params: &[
            NUMBER,
            param("path", Kind::Str, tr_const!("File to upload")),
            optional("kind", Kind::Str, tr_const!("Datasheet, Image, Manual, Certificate, Drawing, Model3d, Photometry, Macro or Other (default: by file name)")),
        ],
        needs_project: false,
        run: attach,
    },
    Tool {
        name: "parts_detach",
        help: tr_const!("Removes a file from a part on the parts server"),
        params: &[NUMBER, param("id", Kind::Str, tr_const!("File id (see the attachments of parts_get)"))],
        needs_project: false,
        run: detach,
    },
    Tool {
        name: "parts_file",
        help: tr_const!("Downloads a file of a part from the parts server"),
        params: &[param("id", Kind::Str, tr_const!("File id (see the attachments of parts_get)")), param("path", Kind::Str, tr_const!("Output file"))],
        needs_project: false,
        run: file,
    },
    Tool {
        name: "parts_catalogs",
        help: tr_const!("Lists the catalogs of the parts server with their number of parts"),
        params: &[],
        needs_project: false,
        run: catalogs,
    },
    Tool {
        name: "parts_catalog_save",
        help: tr_const!("Creates or changes a catalog on the parts server (id, name, manufacturer, version, description)"),
        params: &[param("catalog", Kind::Object, tr_const!("Catalog data; without id it is derived from the name"))],
        needs_project: false,
        run: catalog_save,
    },
    Tool {
        name: "parts_catalog_delete",
        help: tr_const!("Deletes a catalog without parts from the parts server"),
        params: &[param("id", Kind::Str, tr_const!("Catalog id"))],
        needs_project: false,
        run: catalog_delete,
    },
    Tool {
        name: "parts_company_forms",
        help: tr_const!("Adds the company's form library of the parts server (title blocks, report schemes, plot frames) or its grid operator profiles to the project"),
        params: &[
            optional(
                "publish",
                Kind::Bool,
                tr_const!("Stores the project's own title blocks, report schemes and plot frames as the company's form library on the parts server (editors)"),
            ),
            optional("library", Kind::Str, tr_const!("forms (default) or grid_operators: the grid operator profiles the project brings along")),
        ],
        needs_project: true,
        run: company_forms,
    },
    Tool {
        name: "parts_favorites",
        help: tr_const!("Shows the favorites of the signed in user, optionally adding or removing a part"),
        params: &[optional("add", Kind::Str, tr_const!("Part number to add")), optional("remove", Kind::Str, tr_const!("Part number to remove"))],
        needs_project: false,
        run: favorites,
    },
    Tool {
        name: "parts_users",
        help: tr_const!("Lists the users of the parts server (administrators only)"),
        params: &[],
        needs_project: false,
        run: users,
    },
    Tool {
        name: "parts_user_save",
        help: tr_const!("Creates or changes a user of the parts server (administrators only)"),
        params: &[
            param("name", Kind::Str, tr_const!("User name")),
            param("role", Kind::Str, tr_const!("Reader, Manufacturer, Editor or Admin")),
            optional("manufacturer", Kind::Str, tr_const!("Manufacturer whose parts a manufacturer user maintains")),
            optional("password", Kind::Str, tr_const!("Password (needed for new users; empty keeps the current one)")),
            optional("groups", Kind::Str, tr_const!("Local groups of the user, separated by commas")),
        ],
        needs_project: false,
        run: user_save,
    },
    Tool {
        name: "parts_user_delete",
        help: tr_const!("Deletes a user of the parts server (administrators only)"),
        params: &[param("name", Kind::Str, tr_const!("User name"))],
        needs_project: false,
        run: user_delete,
    },
    Tool {
        name: "parts_user_approve",
        help: tr_const!("Approves a user who registered on the parts server, so that they can sign in (administrators only)"),
        params: &[param("name", Kind::Str, tr_const!("User name"))],
        needs_project: false,
        run: user_approve,
    },
    Tool {
        name: "parts_access",
        help: tr_const!("Shows the roles, grants and directories of the parts server, optionally setting the role of anonymous requests (administrators only)"),
        params: &[optional("anonymous", Kind::Str, tr_const!("Role of requests without sign-in; none: sign-in needed for reading"))],
        needs_project: false,
        run: access,
    },
    Tool {
        name: "parts_registration",
        help: tr_const!("Shows whether users may register themselves on the parts server (as readers), optionally opening or closing the registration (administrators only)"),
        params: &[
            optional("enabled", Kind::Bool, tr_const!("Open (true) or close (false) the registration")),
            optional("approval", Kind::Bool, tr_const!("New accounts wait for the approval of an administrator (true) or sign in at once (false)")),
        ],
        needs_project: false,
        run: registration,
    },
    Tool {
        name: "parts_compact",
        help: tr_const!("Trims the history of all parts on the parts server, removes the files nothing uses any more and compacts the database (administrators only)"),
        params: &[
            optional("keep", Kind::Int, tr_const!("History entries kept per part (default: the setting of the server)")),
            optional("max_age_days", Kind::Int, tr_const!("Remove history entries older than this many days; the newest entry of a part stays (default: the setting of the server)")),
        ],
        needs_project: false,
        run: compact,
    },
    Tool {
        name: "parts_grant",
        help: tr_const!("Gives a user or group a role on a manufacturer (scope) of the parts server, with deny takes its rights away, with revoke removes grants (administrators only)"),
        params: &[
            param("subject", Kind::Str, tr_const!("user or group")),
            param("name", Kind::Str, tr_const!("User or group name (wildcards; directory groups as directory:group)")),
            optional("role", Kind::Str, tr_const!("Role: reader, manufacturer, editor, admin or a defined role")),
            optional("scope", Kind::Str, tr_const!("Manufacturer (wildcards); default * (everything)")),
            optional("deny", Kind::Bool, tr_const!("Take the rights of the role away instead")),
            optional("revoke", Kind::Bool, tr_const!("Remove the grants of the user or group (only of this role and scope, if given)")),
        ],
        needs_project: false,
        run: grant,
    },
    Tool {
        name: "parts_role",
        help: tr_const!("Defines, changes or deletes a role of the parts server (administrators only)"),
        params: &[
            param("name", Kind::Str, tr_const!("Role name")),
            optional("rights", Kind::Str, tr_const!("Rights separated by commas: read, edit_parts, delete_parts, edit_catalogs, administer")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("delete", Kind::Bool, tr_const!("Delete the role")),
        ],
        needs_project: false,
        run: role,
    },
    Tool {
        name: "parts_check_updates",
        help: tr_const!("Compares the project parts with the parts server: newer versions, phase-out, discontinued and removed parts"),
        params: &[optional("apply", Kind::Bool, tr_const!("Replace the project parts by their newer server versions"))],
        needs_project: true,
        run: check_updates,
    },
    Tool {
        name: "parts_get",
        help: tr_const!("Shows all data of a part of the parts server, the project or the built-in catalog"),
        params: &[NUMBER],
        needs_project: false,
        run: get,
    },
    Tool {
        name: "parts_save",
        help: tr_const!("Creates or replaces a part on the parts server (same JSON as parts_get; missing fields are empty)"),
        params: &[param("part", Kind::Object, tr_const!("Part data"))],
        needs_project: false,
        run: save,
    },
    Tool {
        name: "parts_rename",
        help: tr_const!("Changes the number of a part on the parts server"),
        params: &[NUMBER, param("new_number", Kind::Str, tr_const!("New part number"))],
        needs_project: false,
        run: rename,
    },
    Tool {
        name: "parts_delete",
        help: tr_const!("Deletes a part from the parts server"),
        params: &[NUMBER],
        needs_project: false,
        run: delete,
    },
    Tool {
        name: "parts_import",
        help: tr_const!("Imports a parts file into the parts server; the pictures and macros of an EDZ file are stored with their parts"),
        params: &[
            param("path", Kind::Str, tr_const!("CSV, JSON, BMEcat, EPLAN XML, EDZ or ZIP file")),
            optional("part", Kind::Str, tr_const!("Part number to import from a vendor folder")),
            optional("master_data", Kind::Str, tr_const!("Folder of EPLAN symbol library exports (.esl): the definitions of the symbols the macros only name are taken from it")),
        ],
        needs_project: false,
        run: import,
    },
    Tool {
        name: "parts_export",
        help: tr_const!("Exports all parts of the parts server as CSV or EPLAN parts XML"),
        params: &[
            optional("path", Kind::Str, tr_const!("Output file; without it the content is returned")),
            optional("format", Kind::Str, tr_const!("csv (default) or eplan_xml")),
        ],
        needs_project: false,
        run: export,
    },
    Tool {
        name: "check_parts",
        help: tr_const!("Checks parts with the quality gate of the parts server: a parts folder (part files below parts/) or a catalog file in the form of the bundled catalogs. Errors are files that are no part or are named or written otherwise than a project writes them, parts the parts server would refuse and part numbers given twice or in another case; warnings are values that do not fit together (a current far above power over voltage). Fails if there are errors, with the findings as JSON on the last line"),
        params: &[
            param("path", Kind::Str, tr_const!("Parts folder or catalog file (JSON)")),
            optional("check", Kind::Str, tr_const!("Only the findings of this check: part, duplicate, number_case, current_power, read, file_name, canonical, beside, clash or stray")),
            optional("shared", Kind::Bool, tr_const!("The parts are meant for the shared parts of OpenECraft: each needs its licence")),
        ],
        needs_project: false,
        run: check_parts,
    },
];

/// The findings of the quality gate (#1071) over a parts folder or a catalog file.
fn check_parts(_: &mut Session, a: &Args) -> Result<Value, String> {
    use openecraft_parts::quality::{self, Severity};
    let checks = [quality::CHECKS, parts_folder::CHECKS].concat();
    if let Some(check) = a.str("check").filter(|c| !checks.contains(c)) {
        return Err(tr_fmt!("{} is no check of the parts; the checks are: {}", check, checks.join(", ")));
    }
    let shared = a.flag("shared");
    let path = std::path::Path::new(a.str("path").unwrap_or_default());
    let found: Vec<parts_folder::FileFinding> = if path.is_dir() {
        // A folder one level too deep or mistyped would pass with no parts.
        if !path.join(parts_folder::PARTS).is_dir() {
            return Err(tr_fmt!("{} is no parts folder: it has no folder parts/", fsys::display_path(path)));
        }
        parts_folder::check(&fsys::Native, path, shared)
    } else {
        let text = std::fs::read_to_string(path).map_err(|e| tr_fmt!("Cannot read {}: {}", fsys::display_path(path), openecraft_i18n::io_error(&e)))?;
        let parts = openecraft_parts::bundled::parse(&text).map_err(|e| tr_fmt!("{} is no catalog: {}", fsys::display_path(path), e))?.parts;
        openecraft_parts::quality::check_parts(&parts, shared).into_iter().map(|(i, finding)| parts_folder::FileFinding { file: String::new(), number: parts[i].number.clone(), finding }).collect()
    };
    let found: Vec<_> = found.into_iter().filter(|f| a.str("check").is_none_or(|c| f.finding.check == c)).collect();
    let errors = found.iter().filter(|f| f.finding.severity == Severity::Error).count();
    // The texts of the gate are English; they are translated here, where they are shown.
    let message = |f: &parts_folder::FileFinding| {
        let args: Vec<&dyn std::fmt::Display> = f.finding.args.iter().map(|a| a as &dyn std::fmt::Display).collect();
        openecraft_i18n::tr_args(f.finding.template, &args)
    };
    let records: Vec<Value> = found.iter().map(|f| json!({ "file": f.file, "number": f.number, "severity": f.finding.severity, "check": f.finding.check, "message": message(f) })).collect();
    let result = json!({ "errors": errors, "warnings": found.len() - errors, "findings": records });
    if errors == 0 {
        return Ok(result);
    }
    let lines: Vec<String> = found
        .iter()
        .map(|f| {
            let name = if f.file.is_empty() { &f.number } else { &f.file };
            match f.finding.severity {
                Severity::Error => tr_fmt!("{} error: {} ({})", name, message(f), f.finding.check),
                Severity::Warning => tr_fmt!("{} warning: {} ({})", name, message(f), f.finding.check),
            }
        })
        .collect();
    Err(format!("{}\n{}\n{result}", tr_fmt!("The parts have {} errors:", errors), lines.join("\n")))
}

fn connect(s: &mut Session, a: &Args) -> Result<Value, String> {
    if let Some(kind) = optional_choice(a, "kind", &PortalKind::ALL)?.filter(|k| *k != s.server.kind) {
        s.server.kind = kind;
        s.server.endpoint = Endpoint { url: kind.default_url(), token: String::new() };
        s.server.chosen = false;
    }
    if let Some(url) = a.str("url") {
        s.server.endpoint.url = url.into();
        s.server.chosen = true;
    }
    if a.str("token").is_some() || a.str("user").is_some() {
        s.server.may_sign_in()?;
    }
    if let Some(token) = a.str("token") {
        s.server.endpoint.token = token.into();
    }
    if let Some(user) = a.str("user") {
        s.server.login(user, a.str("password").unwrap_or(""))?;
    }
    let info = s.server.info()?;
    Ok(json!({ "kind": s.server.kind, "url": s.server.endpoint.url, "info": info }))
}

/// The parts server of the call (`url`); Cloudflare Access is only in front of it.
fn access_server(s: &mut Session, a: &Args) -> Result<(), String> {
    if let Some(url) = a.str("url") {
        s.server.endpoint.url = url.into();
        s.server.chosen = true;
    }
    if s.server.kind != PortalKind::OpenECraft {
        return Err(tr("Cloudflare Access is only in front of an OpenECraft parts server").into());
    }
    Ok(())
}

fn sign_in_access(s: &mut Session, a: &Args) -> Result<Value, String> {
    access_server(s, a)?;
    s.server.sign_in_access(&open_in_browser)?;
    let info = s.server.info()?;
    Ok(json!({ "url": s.server.endpoint.url, "info": info }))
}

fn sign_out_access(s: &mut Session, a: &Args) -> Result<Value, String> {
    access_server(s, a)?;
    let removed = s.server.sign_out_access()?;
    Ok(json!({ "url": s.server.endpoint.url, "removed": removed }))
}

/// Opens the page in the web browser of the user; the address also goes to the error
/// output for systems without one (standard output belongs to the answer or MCP).
fn open_in_browser(page: &str) {
    eprintln!("{}", tr_fmt!("Sign in in the web browser: {}", page));
    // Without a browser the address printed above is enough.
    let _ = if cfg!(windows) {
        std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", page]).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(page).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(page).spawn()
    };
}

/// A value of an enumeration by its name (case insensitive), e.g. `PhaseOut`.
fn choice<T: Copy + std::fmt::Debug>(all: &[T], name: &str, text: &str) -> Result<T, String> {
    all.iter()
        .copied()
        .find(|v| format!("{v:?}").eq_ignore_ascii_case(text.trim()))
        .ok_or_else(|| tr_fmt!("Unknown {}: {} (possible: {})", name, text, all.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(", ")))
}

fn optional_choice<T: Copy + std::fmt::Debug>(a: &Args, key: &str, all: &[T]) -> Result<Option<T>, String> {
    a.str(key).map(|t| choice(all, key, t)).transpose()
}

fn search(s: &mut Session, a: &Args) -> Result<Value, String> {
    let text = |k: &str| a.str(k).map(String::from);
    let attributes = match a.value("attributes") {
        Some(Value::Object(m)) => m.iter().map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))).collect(),
        _ => Vec::new(),
    };
    let query = PartQuery {
        q: text("query"),
        top_group: optional_choice(a, "top_group", &TopGroup::ALL)?,
        group: text("group"),
        subgroup: text("subgroup"),
        manufacturer: text("manufacturer"),
        catalog: text("catalog"),
        lifecycle: optional_choice(a, "lifecycle", &Lifecycle::ALL)?,
        attributes,
        sort: optional_choice(a, "sort", &Sort::ALL)?.unwrap_or_default(),
        descending: a.flag("descending"),
        brief: !a.flag("full"),
        offset: a.int("offset").map(|o| o.max(0) as usize),
        limit: Some(a.int("limit").unwrap_or(50).max(0) as usize),
        ..Default::default()
    };
    // Without a parts server: the parts of the project and the built-in catalog.
    let local = |query: &PartQuery| s.search_local(query);
    let (r, source, unreachable) = if a.flag("local") {
        (local(&query), "local", None)
    } else {
        match s.server.search(&query) {
            Ok(r) => (r, "server", None),
            Err(e) => (local(&query), "local", Some(e)),
        }
    };
    let parts: Vec<Value> = if a.flag("full") {
        r.parts.iter().map(|p| serde_json::to_value(p).unwrap_or_default()).collect()
    } else {
        r.parts
            .iter()
            .map(|p| {
                let mut v = json!({
                    "number": p.number,
                    "manufacturer": p.manufacturer,
                    "type_number": p.type_number,
                    "description": p.description,
                    "group": p.group,
                });
                if !p.lifecycle.is_active() {
                    v["lifecycle"] = json!(p.lifecycle);
                    v["successor"] = json!(p.successor);
                }
                if !p.catalog.is_empty() {
                    v["catalog"] = json!(p.catalog);
                }
                v
            })
            .collect()
    };
    let mut out = json!({ "total": r.total, "offset": r.offset, "parts": parts, "source": source });
    if let Some(e) = unreachable {
        out["server_error"] = json!(e);
    }
    if a.flag("facets") {
        let facets = |list: &[Facet]| -> Value {
            list.iter().map(|f| (f.name.clone(), f.values.iter().map(|v| json!([v.value, v.count])).collect::<Value>())).collect::<serde_json::Map<_, _>>().into()
        };
        out["facets"] = facets(&r.facets);
        out["attributes"] = facets(&r.attributes);
    }
    Ok(out)
}

fn history(s: &mut Session, a: &Args) -> Result<Value, String> {
    let number = a.req("number");
    match a.int("revision") {
        Some(rev) => {
            let part = s.server.history_part(number, rev.max(0) as u64)?.ok_or_else(|| tr_fmt!("Part {} has no version {}", number, rev))?;
            Ok(serde_json::to_value(part).unwrap_or_default())
        }
        None => Ok(serde_json::to_value(s.server.history(number)?).unwrap_or_default()),
    }
}

fn attach(s: &mut Session, a: &Args) -> Result<Value, String> {
    let (number, path) = (a.req("number"), a.req("path"));
    let kind = optional_choice(a, "kind", &AttachmentKind::ALL)?;
    let data = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.into());
    let part = s.server.attach(number, &name, kind, data)?;
    Ok(json!({ "number": part.number, "attachments": part.attachments }))
}

fn detach(s: &mut Session, a: &Args) -> Result<Value, String> {
    let part = s.server.detach(a.req("number"), a.req("id"))?;
    Ok(json!({ "number": part.number, "attachments": part.attachments }))
}

fn file(s: &mut Session, a: &Args) -> Result<Value, String> {
    let (id, path) = (a.req("id"), a.req("path"));
    let data = s.server.file(id)?;
    std::fs::write(path, &data).map_err(|e| tr_fmt!("Cannot write {}: {}", path, openecraft_i18n::io_error(&e)))?;
    Ok(json!({ "path": path, "bytes": data.len() }))
}

fn company_forms(s: &mut Session, a: &Args) -> Result<Value, String> {
    use openecraft_core::forms::{self, FormLibrary};
    match a.str("library").unwrap_or("forms") {
        "forms" => {}
        "grid_operators" => return grid_profiles(s, a),
        other => return Err(tr_fmt!("Unknown library: {}", other)),
    }
    if a.flag("publish") {
        return publish_company_forms(s);
    }
    let json = s.server.library(openecraft_parts::api::FORMS_LIBRARY)?.ok_or_else(|| tr("The parts server has no form library yet").to_string())?;
    let lib = FormLibrary::from_json(&json).map_err(|e| tr_fmt!("Not a title block file: {}", e))?;
    let n = edit_copy(s, "parts_company_forms", |prj| Ok(forms::merge(prj, lib)))?;
    Ok(json!({ "title_blocks": n.title_blocks, "schemes": n.schemes, "report_definitions": n.report_defs, "frames": n.frames, "shadowed": n.shadowed }))
}

fn publish_company_forms(s: &mut Session) -> Result<Value, String> {
    s.plugins.may_export()?;
    let lib = openecraft_core::forms::FormLibrary::of(s.project()?);
    if lib.is_empty() {
        return Err(tr("The project has no title blocks, report schemes or plot frames of its own").into());
    }
    let json = serde_json::to_string(&lib).unwrap_or_default();
    s.server.save_library(openecraft_parts::api::FORMS_LIBRARY, &json)?;
    Ok(json!({ "title_blocks": lib.title_blocks.len(), "schemes": lib.schemes.len(), "report_definitions": lib.report_defs.len(), "frames": lib.frames.len(), "bytes": json.len() }))
}

fn grid_profiles(s: &mut Session, a: &Args) -> Result<Value, String> {
    use openecraft_core::grid;
    if a.flag("publish") {
        s.plugins.may_export()?;
        let profiles = s.project()?.grid.profiles.clone();
        if profiles.is_empty() {
            return Err(tr("The project brings no grid operator profiles along").into());
        }
        s.server.save_library(grid::LIBRARY, &grid::export(&profiles))?;
        return Ok(json!({ "published": profiles.iter().map(|p| p.id.clone()).collect::<Vec<_>>() }));
    }
    let json = s.server.library(grid::LIBRARY)?.ok_or_else(|| tr("The parts server has no grid operator profiles yet").to_string())?;
    let profiles = grid::import(&json)?;
    let ids: Vec<String> = profiles.iter().map(|p| p.id.clone()).collect();
    edit_copy(s, "import_grid_operators", |prj| Ok(grid::add_profiles(prj, profiles)))?;
    Ok(json!({ "imported": ids }))
}

fn catalogs(s: &mut Session, _: &Args) -> Result<Value, String> {
    Ok(serde_json::to_value(s.server.catalogs()?).unwrap_or_default())
}

fn catalog_save(s: &mut Session, a: &Args) -> Result<Value, String> {
    let mut c: Catalog = serde_json::from_value(a.value("catalog").cloned().unwrap_or_default()).map_err(|e| tr_fmt!("Not a valid catalog: {}", e))?;
    if c.id.trim().is_empty() {
        c.id = catalog_id(&c.name);
    }
    if c.id.is_empty() {
        return Err(tr("The catalog needs a name").to_string());
    }
    Ok(serde_json::to_value(s.server.save_catalog(&c)?).unwrap_or_default())
}

fn catalog_delete(s: &mut Session, a: &Args) -> Result<Value, String> {
    let id = a.req("id");
    s.server.delete_catalog(id)?;
    Ok(json!({ "deleted": id }))
}

fn favorites(s: &mut Session, a: &Args) -> Result<Value, String> {
    let mut list = s.server.favorites()?;
    let before = list.clone();
    if let Some(n) = a.str("add").filter(|n| !list.iter().any(|f| f == n)) {
        list.push(n.into());
    }
    if let Some(n) = a.str("remove") {
        list.retain(|f| f != n);
    }
    if list != before {
        list = s.server.set_favorites(&list)?;
    }
    Ok(json!(list))
}

fn users(s: &mut Session, _: &Args) -> Result<Value, String> {
    Ok(serde_json::to_value(s.server.users()?).unwrap_or_default())
}

fn user_save(s: &mut Session, a: &Args) -> Result<Value, String> {
    let update = UserUpdate {
        role: choice(&Role::ALL, "role", a.req("role"))?,
        manufacturer: a.str("manufacturer").unwrap_or("").into(),
        password: a.str("password").unwrap_or("").into(),
        groups: a.str("groups").map(list),
    };
    Ok(serde_json::to_value(s.server.save_user(a.req("name"), &update)?).unwrap_or_default())
}

fn user_delete(s: &mut Session, a: &Args) -> Result<Value, String> {
    let name = a.req("name");
    s.server.delete_user(name)?;
    Ok(json!({ "deleted": name }))
}

/// Comma separated values without blanks.
fn list(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|v| !v.is_empty()).map(String::from).collect()
}

fn subject(a: &Args) -> Result<Subject, String> {
    let name = a.req("name").trim().to_string();
    match a.req("subject").trim().to_lowercase().as_str() {
        "user" => Ok(Subject::User(name)),
        "group" => Ok(Subject::Group(name)),
        other => Err(tr_fmt!("Unknown {}: {} (possible: {})", "subject", other, "user, group")),
    }
}

/// Changes the policy of the server and returns the new settings.
fn change_policy(s: &mut Session, change: impl FnOnce(&mut Policy<PartsRight>) -> Result<(), String>) -> Result<Value, String> {
    let mut policy = s.server.access()?.policy;
    change(&mut policy)?;
    Ok(serde_json::to_value(s.server.save_access(&policy)?).unwrap_or_default())
}

fn access(s: &mut Session, a: &Args) -> Result<Value, String> {
    match a.str("anonymous") {
        Some(role) => change_policy(s, |p| {
            p.anonymous = if role.trim().eq_ignore_ascii_case("none") { String::new() } else { role.trim().into() };
            Ok(())
        }),
        None => Ok(serde_json::to_value(s.server.access()?).unwrap_or_default()),
    }
}

fn registration(s: &mut Session, a: &Args) -> Result<Value, String> {
    let mut r = s.server.registration()?;
    let (enabled, approval) = (a.value("enabled").and_then(Value::as_bool), a.value("approval").and_then(Value::as_bool));
    if enabled.is_some() || approval.is_some() {
        r.enabled = enabled.unwrap_or(r.enabled);
        r.approval = approval.unwrap_or(r.approval);
        r = s.server.save_registration(&r)?;
    }
    Ok(serde_json::to_value(r).unwrap_or_default())
}

fn compact(s: &mut Session, a: &Args) -> Result<Value, String> {
    let request = Compact { keep: a.int("keep").map(|n| n.max(1) as usize), max_age_days: a.int("max_age_days").map(|d| d.max(0) as u64) };
    Ok(serde_json::to_value(s.server.compact(&request)?).unwrap_or_default())
}

fn user_approve(s: &mut Session, a: &Args) -> Result<Value, String> {
    Ok(serde_json::to_value(s.server.approve_user(a.req("name"))?).unwrap_or_default())
}

fn grant(s: &mut Session, a: &Args) -> Result<Value, String> {
    let subject = subject(a)?;
    let (role, scope) = (a.str("role").map(str::trim), a.str("scope").map(str::trim));
    if a.flag("revoke") {
        return change_policy(s, |p| {
            let before = p.grants.len();
            p.grants.retain(|g| !(g.subject == subject && role.is_none_or(|r| g.role.eq_ignore_ascii_case(r)) && scope.is_none_or(|sc| g.scope().eq_ignore_ascii_case(sc))));
            if p.grants.len() == before {
                return Err(tr_fmt!("No grant of {} found", subject.name()));
            }
            Ok(())
        });
    }
    let grant = Grant { deny: a.flag("deny"), ..Grant::new(subject, role.unwrap_or(""), scope.unwrap_or(SERVER)) };
    change_policy(s, |p| {
        p.grants.retain(|g| !(g.subject == grant.subject && g.role.eq_ignore_ascii_case(&grant.role) && g.scope().eq_ignore_ascii_case(grant.scope())));
        p.grants.push(grant);
        Ok(())
    })
}

fn role(s: &mut Session, a: &Args) -> Result<Value, String> {
    let name = a.req("name").trim().to_string();
    if a.flag("delete") {
        return change_policy(s, |p| {
            let before = p.roles.len();
            p.roles.retain(|r| !r.name.eq_ignore_ascii_case(&name));
            if p.roles.len() == before {
                return Err(tr_fmt!("No role {} defined", name));
            }
            Ok(())
        });
    }
    let rights = list(a.str("rights").unwrap_or(""))
        .iter()
        .map(|r| PartsRight::from_name(r).ok_or_else(|| tr_fmt!("Unknown {}: {} (possible: {})", "right", r, PartsRight::ALL.iter().map(|x| x.name()).collect::<Vec<_>>().join(", "))))
        .collect::<Result<_, _>>()?;
    let role = DefinedRole { name, description: a.str("description").unwrap_or("").into(), rights };
    change_policy(s, |p| {
        p.roles.retain(|r| !r.name.eq_ignore_ascii_case(&role.name));
        p.roles.push(role);
        Ok(())
    })
}

fn check_updates(s: &mut Session, a: &Args) -> Result<Value, String> {
    let local = s.server.kind.update_candidates(&s.project()?.parts);
    let remote = s.server.versions(&local)?;
    let updates = portal::check_updates(&local, &remote);
    let applied = if a.flag("apply") { edit_copy(s, "parts_check_updates", |prj| Ok(portal::apply_updates(&mut prj.parts, &remote, &updates)))? } else { 0 };
    Ok(json!({ "updates": updates, "applied": applied }))
}

fn existing(s: &Session, number: &str) -> Result<Part, String> {
    s.server.get(number)?.ok_or_else(|| tr_fmt!("Unknown part: {}", number))
}

fn get(s: &mut Session, a: &Args) -> Result<Value, String> {
    let number = a.req("number");
    let local = || openecraft_core::parts::local_parts(s.project().ok()).into_iter().find(|p| p.number == number).cloned();
    let part = match s.server.get(number) {
        Ok(Some(part)) => part,
        Ok(None) => local().ok_or_else(|| tr_fmt!("Unknown part: {}", number))?,
        Err(e) => local().ok_or(e)?,
    };
    Ok(serde_json::to_value(part).unwrap_or_default())
}

fn save(s: &mut Session, a: &Args) -> Result<Value, String> {
    let part: Part = serde_json::from_value(a.value("part").cloned().unwrap_or_default()).map_err(|e| tr_fmt!("Not a valid part: {}", e))?;
    if part.number.trim().is_empty() {
        return Err(tr("The part number must not be empty").to_string());
    }
    s.server.put(&part)?;
    Ok(json!({ "saved": part.number }))
}

fn rename(s: &mut Session, a: &Args) -> Result<Value, String> {
    let (number, new) = (a.req("number"), a.req("new_number").trim());
    let mut part = existing(s, number)?;
    if new.is_empty() {
        return Err(tr("The part number must not be empty").to_string());
    }
    if new != number && s.server.get(new)?.is_some() {
        return Err(tr("Part number already exists").to_string());
    }
    part.number = new.into();
    s.server.put(&part)?;
    if new != number {
        s.server.delete(number)?;
    }
    Ok(json!({ "old": number, "new": new }))
}

fn delete(s: &mut Session, a: &Args) -> Result<Value, String> {
    let number = a.req("number");
    existing(s, number)?;
    s.server.delete(number)?;
    Ok(json!({ "deleted": number }))
}

fn import_eplan_symbols(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = std::path::absolute(a.req("path")).map_err(|e| e.to_string())?;
    let part = a.str("part").filter(|n| !n.is_empty());
    edit_copy(s, "import_eplan_symbols", |project| eplan_symbols(project, &path, part, a))
}

/// The symbols of `path` into the project (see [`import_eplan_symbols`]).
fn eplan_symbols(project: &mut openecraft_core::model::Project, path: &std::path::Path, part: Option<&str>, a: &Args) -> Result<Value, String> {
    use openecraft_core::symlib::ema;
    if path.is_file() && is_project_export(path) {
        return symbol_definitions(project, path, a);
    }
    if path.is_dir() && part.is_none() {
        return import_macro_folder(project, path);
    }
    let mut model = None;
    let macro_file = path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| openecraft_edz::MACRO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()));
    let (parts, variants) = if macro_file && path.is_file() {
        let bytes = openecraft_edz::folder::bytes(path)?;
        let text = openecraft_edz::decode_text(&bytes);
        let variants = ema::decode_with_library(&text, &project.symbols)?;
        model = macro_model(project, &text, part)?;
        (Vec::new(), variants)
    } else {
        let package = if path.is_dir() {
            let number = part.unwrap_or_default();
            openecraft_edz::folder::index(path)?.part_with_library(number,&project.symbols)?
        } else {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            if !openecraft_edz::is_edz(&data) && !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("xml")) {
                return Err(tr("Expected an EPLAN archive, window macro or article XML").to_string());
            }
            openecraft_edz::folder::read_with_library(path, &data, &project.symbols)?
        };
        let variants =
            package.parts.iter().flat_map(|p| &p.eplan_variants).filter_map(|v| serde::Deserialize::deserialize(v.as_ref()).ok()).collect();
        (package.parts, variants)
    };
    let added = ema::import_project(project, &variants);
    let diagnostics: Vec<_> = parts
        .iter()
        .flat_map(|p| p.eplan_variants.iter().filter(|v| v["symbol"].is_null()).map(|v| json!({"part":p.number,"diagnostic":v})))
        .collect();
    let numbers: Vec<_> = parts.iter().map(|p| p.number.clone()).collect();
    for part in parts {
        if !openecraft_core::parts::refresh_in_project(project, &part) {
            project.parts.push(part);
        }
    }
    if !numbers.is_empty() {
        openecraft_core::parts::link_unassigned_plc_parts(project, &openecraft_core::parts::PartsDb::new(Vec::new()), None);
        project.refresh_rail_mounts();
    }
    let report = variant_report(project, &variants);
    let mut out = json!({"added":added,"parts":numbers,"variants":report,"diagnostics":diagnostics});
    if let Some(model) = model {
        out["model_3d"] = model;
    }
    Ok(out)
}

fn variant_report(project: &openecraft_core::model::Project, variants: &[openecraft_core::symlib::ema::Variant]) -> Vec<Value> {
    variants
        .iter()
        .map(|v| {
            json!({
                "key":v.symbol.key,
                "pins":v.definitions().map(|s| s.pins.len()).sum::<usize>(),
                "graphics":v.definitions().map(|s| s.prims.len()).sum::<usize>(),
                "warnings":v.warnings,
                "unresolved":v.unresolved,
                "connection_markers":v.connection_markers,
                "transfers":v.transfers,
                "placeholders":v.placeholders,
                "existing_definition_differs":v.definitions().any(|incoming| project.symbols.iter().find(|s| s.key==incoming.key).is_some_and(|s| s!=incoming))
            })
        })
        .collect()
}

/// The 3D model of a 3D window macro for the report (or why its bodies were not read);
/// the project part `part` gets it. The symbol library holds no 3D models.
fn macro_model(project: &mut openecraft_core::model::Project, text: &str, part: Option<&str>) -> Result<Option<Value>, String> {
    let mesh = match openecraft_edz::layout::model(text) {
        Ok(Some(mesh)) => mesh,
        Ok(None) => return Ok(None),
        Err(error) => return Ok(Some(json!({ "error": error }))),
    };
    let mut report = json!({ "triangles": mesh.triangles.len(), "size": mesh.size() });
    if let Some(number) = part {
        let p = project.parts.iter_mut().find(|p| p.number == number).ok_or_else(|| tr_fmt!("Unknown part: {}", number))?;
        p.model_3d = Some(mesh.into());
        report["part"] = json!(number);
    }
    Ok(Some(report))
}

/// Every window macro below a folder into the symbol library, one report per file.
fn import_macro_folder(project: &mut openecraft_core::model::Project, dir: &std::path::Path) -> Result<Value, String> {
    use openecraft_core::symlib::ema;
    let macros = openecraft_edz::folder::index(dir)?.macros;
    if macros.is_empty() {
        return Err(tr("The folder has no EPLAN window macros").to_string());
    }
    let mut added = 0;
    let mut files = Vec::new();
    for file in &macros {
        let name = file.strip_prefix(dir).unwrap_or(file).to_string_lossy().replace('\\', "/");
        let text = match openecraft_edz::folder::bytes(file) {
            Ok(bytes) => openecraft_edz::decode_text(&bytes),
            Err(error) => {
                files.push(json!({ "file": name, "error": error }));
                continue;
            }
        };
        let variants = match ema::decode_source(&text, Some(&name), &project.symbols) {
            Ok(variants) => variants,
            Err(error) => {
                files.push(json!({ "file": name, "error": error }));
                continue;
            }
        };
        let n = ema::import_project(project, &variants);
        added += n;
        let mut report = json!({ "file": name, "added": n, "variants": variant_report(project, &variants) });
        if let Some(model) = macro_model(project, &text, None)? {
            report["model_3d"] = model;
        }
        files.push(report);
    }
    Ok(json!({ "added": added, "files": files }))
}

/// The file is an EPLAN project export (`EplanPxfRoot` of the type `Project`) or the export
/// of a symbol library (`SymbolLibrary`, `.esl`), whatever its extension: by the root at its
/// start.
fn is_project_export(path: &std::path::Path) -> bool {
    use std::io::Read;
    let mut head = Vec::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(64 * 1024).read_to_end(&mut head));
    read.is_ok() && openecraft_core::symlib::ema::definitions::is_definitions_export(&openecraft_edz::decode_text(&head))
}

/// The definitions of an EPLAN project export: the file read for the command
/// `import_eplan_symbol_definitions` of the drawing plugin.
fn symbol_definitions(project: &mut openecraft_core::model::Project, path: &std::path::Path, a: &Args) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path.display(), openecraft_i18n::io_error(&e)))?;
    let text = String::from_utf8(bytes).unwrap_or_else(|e| openecraft_edz::decode_text(e.as_bytes()));
    let mut args = serde_json::Map::new();
    args.insert("xml".into(), text.into());
    for key in ["symbols", "refresh"] {
        if let Some(value) = a.value(key) {
            args.insert(key.into(), value.clone());
        }
    }
    openecraft_api::builtin::drawing::import_eplan_symbol_definitions(project, &Args(&args))
}

fn import(s: &mut Session, a: &Args) -> Result<Value, String> {
    use openecraft_edz::master_data::{read_with, Found, MasterData};
    s.server.writable()?;
    let path = a.req("path");
    let mut master = a.str("master_data").filter(|d| !d.is_empty()).map(MasterData::new);
    if let Some(m) = &master {
        m.libraries()?;
    }
    let mut found = Found::default();
    let mut result = if std::path::Path::new(path).is_dir() {
        let number = a.str("part").filter(|n| !n.is_empty()).ok_or_else(|| tr("Select a part number for folder import").to_string())?;
        let index = openecraft_edz::folder::index(std::path::Path::new(path))?;
        let (edz, f) = read_with(&[], master.as_mut(), |m| index.part_with_library(number, m))?;
        add_found(&mut found, f);
        import_package(s, edz)?
    } else if is_large_edz(std::path::Path::new(path)) {
        import_large_edz(s, std::path::Path::new(path), master.as_mut(), &mut found)?
    } else {
        let content = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
        if std::path::Path::new(path).extension().is_some_and(|s| s.eq_ignore_ascii_case("xml")) && openecraft_parts::is_eplan_xml(&String::from_utf8_lossy(&content)) {
            let path = std::path::absolute(path).map_err(|e| e.to_string())?;
            let article = openecraft_edz::folder::Article::new(&path, &content)?;
            import_article(s, article, PIECE, master.as_mut(), &mut found)?
        } else if openecraft_edz::package::is_zip(&content) {
            // The command line has no STEP reader: the model is attached as a file.
            return import_package(s, openecraft_edz::package::read(&content, None)?);
        } else if !openecraft_edz::is_edz(&content) {
            let result = s.server.import(content)?;
            return Ok(json!({ "imported": result.imported, "revision": result.revision }));
        } else {
            let (edz, f) = read_with(&[], master.as_mut(), |m| openecraft_edz::folder::read_with_library(std::path::Path::new(path), &content, m))?;
            add_found(&mut found, f);
            import_package(s, edz)?
        }
    };
    if master.is_some() {
        result["symbol_definitions"] = json!(found.definitions.len());
        result["not_in_master_data"] = json!(found.missing);
        if let Some(error) = found.error {
            result["master_data_error"] = json!(error);
        }
    }
    Ok(result)
}

/// Whether `path` is an EDZ archive too large to read in memory
/// ([`openecraft_edz::IN_MEMORY`]).
fn is_large_edz(path: &std::path::Path) -> bool {
    use std::io::Read;
    let large = std::fs::metadata(path).is_ok_and(|m| m.len() > openecraft_edz::IN_MEMORY);
    let mut head = [0u8; 6];
    large && std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok() && openecraft_edz::is_edz(&head)
}

/// Most an EDZ archive imported from a folder may unpack to.
const LARGE_UNPACKED: u64 = 64 << 30;

/// Parts XML files of an unpacked EDZ archive read and uploaded at once.
const FILES_PER_STEP: usize = 2000;

/// A folder removed with its content when dropped.
struct TempDir(std::path::PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Uploads the parts of an EDZ archive of several gigabytes: unpacked to a temporary
/// folder and read a few thousand parts files at a time ([`openecraft_edz::folder::Unpacked`]),
/// so that neither the archive nor its parts are in memory at once. Tells its progress
/// on stderr (`progress <done> <of>`).
fn import_large_edz(
    s: &mut Session,
    path: &std::path::Path,
    mut master: Option<&mut openecraft_edz::master_data::MasterData>,
    found: &mut openecraft_edz::master_data::Found,
) -> Result<Value, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = TempDir(std::env::temp_dir().join(format!("openecraft-edz-{}-{stamp}", std::process::id())));
    eprintln!("unpacking {}", path.display());
    openecraft_edz::unpack_to(path, &dir.0, LARGE_UNPACKED)?;
    let unpacked = openecraft_edz::folder::Unpacked::new(&dir.0)?;
    let files = unpacked.files();
    let (mut imported, mut merged, mut attached, mut revision) = (0, 0, 0, Value::Null);
    let (mut renamed, mut skipped, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for (i, step) in files.chunks(FILES_PER_STEP).enumerate() {
        eprintln!("progress {} {}", i * FILES_PER_STEP, files.len());
        // A step that fails is noted: the others are imported.
        let r = match unpacked.article(step).and_then(|article| {
            if article.parts.is_empty() {
                return Ok(Value::Null);
            }
            import_article(s, article, PIECE, master.as_deref_mut(), found)
        }) {
            Ok(r) => r,
            Err(error) => {
                eprintln!("error in parts files {} to {}: {error}", i * FILES_PER_STEP + 1, i * FILES_PER_STEP + step.len());
                failed.push(json!({ "files": format!("{}-{}", i * FILES_PER_STEP + 1, i * FILES_PER_STEP + step.len()), "error": error }));
                continue;
            }
        };
        if r.is_null() {
            continue;
        }
        imported += r["imported"].as_u64().unwrap_or(0);
        merged += r["merged"].as_u64().unwrap_or(0);
        attached += r["attached"].as_array().map_or(0, Vec::len);
        renamed.extend(r["renamed"].as_array().cloned().unwrap_or_default());
        skipped.extend(r["skipped"].as_array().cloned().unwrap_or_default());
        revision = r["revision"].clone();
    }
    eprintln!("progress {} {}", files.len(), files.len());
    if imported == 0 && !failed.is_empty() {
        return Err(failed[0]["error"].as_str().unwrap_or_default().to_string());
    }
    Ok(json!({ "imported": imported, "merged": merged, "renamed": renamed, "revision": revision, "attached": attached, "skipped": skipped, "failed": failed }))
}

/// Adds what one reading took from the master data to what the import took so far.
fn add_found(all: &mut openecraft_edz::master_data::Found, f: openecraft_edz::master_data::Found) {
    for d in f.definitions {
        if !all.definitions.iter().any(|have| have.key == d.key) {
            all.definitions.push(d);
        }
    }
    for m in f.missing {
        if !all.missing.contains(&m) {
            all.missing.push(m);
        }
    }
    all.missing.sort();
    all.error = all.error.take().or(f.error);
}

/// What the JSON of the parts of an import held in memory at once comes to before they
/// are uploaded (one request); their files may come to [`FILES_PER_PIECE`] times that.
const PIECE: usize = openecraft_parts::api::IMPORT_BATCH;

/// The bytes of the files held before an upload, in pieces of the parts' JSON: the
/// files go one request each anyway, and a macro shared by a family of parts would
/// otherwise send its parts a few at a time.
const FILES_PER_PIECE: usize = 8;

/// Part numbers asked for in one search for the server's copies of imported parts.
const NUMBERS_PER_SEARCH: usize = 500;

/// Uploads the parts of an EDZ file (see [`import_parts`]).
fn import_package(s: &mut Session, edz: openecraft_edz::Edz) -> Result<Value, String> {
    let openecraft_edz::Edz { parts, mut files } = edz;
    import_parts(s, parts, PIECE, |indices, parts| {
        let numbers: Vec<&str> = indices.iter().map(|&i| parts[i].number.as_str()).collect();
        // The files of no part come with the last call (no indices).
        let (mine, rest) = files.drain(..).partition(|f| indices.is_empty() || numbers.contains(&f.part.as_str()));
        files = rest;
        Ok(openecraft_edz::Edz { parts: indices.iter().map(|&i| parts[i].clone()).collect(), files: mine })
    })
}

/// Uploads the parts of an EPLAN parts XML file, loading the macros, pictures and models
/// of a few parts at a time (see [`import_parts`]).
fn import_article(
    s: &mut Session,
    article: openecraft_edz::folder::Article,
    piece: usize,
    mut master: Option<&mut openecraft_edz::master_data::MasterData>,
    found: &mut openecraft_edz::master_data::Found,
) -> Result<Value, String> {
    let parts = article.parts.clone();
    import_parts(s, parts, piece, |indices, _| {
        let (edz, f) = openecraft_edz::master_data::read_with(&[], master.as_deref_mut(), |m| article.load(indices, m))?;
        add_found(found, f);
        Ok(edz)
    })
}

/// The part without what is not needed to tell which known part an imported one is
/// ([`openecraft_parts::merge::find_known`]): the data of its files.
fn without_files(mut part: Part) -> Part {
    part.eplan_variants.clear();
    part.model_3d = None;
    part.model_2d = None;
    part.source_data = None;
    part.picture.clear();
    part
}

/// Uploads imported parts merged into the parts of the server and of the shipped catalogs
/// they are ([`openecraft_parts::merge`]), then their files. `parts` are the imported
/// parts without the data of their files: `load` gives the parts of some of their
/// indices with it (and the files of no part for no indices). The parts of one number
/// after the merge are loaded, merged and uploaded together, the others in pieces of
/// about `piece` bytes, so that the macros and models of a large catalog are never in
/// memory at once.
fn import_parts(
    s: &mut Session,
    parts: Vec<Part>,
    piece: usize,
    mut load: impl FnMut(&[usize], &[Part]) -> Result<openecraft_edz::Edz, String>,
) -> Result<Value, String> {
    use openecraft_parts::merge;
    let shipped: Vec<Part> = openecraft_parts::bundled::all().unwrap_or_default().into_iter().flat_map(|b| b.parts).collect();
    let shipped_refs: Vec<&Part> = shipped.iter().collect();
    // The server's copy of each part, by its own number or the number it has in a
    // shipped catalog: without its models, in the order of the imported parts.
    let mut wanted: Vec<String> = Vec::new();
    for p in &parts {
        let number = merge::find_known(p, &shipped_refs).map_or(p.number.as_str(), |k| k.number.as_str());
        if !wanted.iter().any(|n| n == number) {
            wanted.push(number.to_string());
        }
    }
    let mut found = Vec::new();
    for numbers in wanted.chunks(NUMBERS_PER_SEARCH) {
        let query = PartQuery { numbers: numbers.to_vec(), brief: true, ..Default::default() };
        found.extend(s.server.search(&query)?.parts.into_iter().map(without_files));
    }
    let on_server: Vec<Part> = wanted.iter().filter_map(|n| found.iter().position(|p| &p.number == n).map(|i| found.swap_remove(i))).collect();
    let known: Vec<&Part> = on_server.iter().chain(&shipped).collect();
    // The known part of each imported part (as merge::merge_imported finds it), and the
    // imported parts by their number after the merge.
    let (mut matches, mut renamed, mut merged_count) = (Vec::new(), Vec::new(), 0);
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        let k = merge::find_known(p, &known).and_then(|k| known.iter().position(|q| std::ptr::eq(*q, k)));
        let number = match k {
            Some(k) => {
                if known[k].number != p.number {
                    renamed.push((p.number.clone(), known[k].number.clone()));
                }
                merged_count += 1;
                &known[k].number
            }
            None => &p.number,
        };
        match groups.iter_mut().find(|(n, _)| n == number) {
            Some((_, indices)) => indices.push(i),
            None => groups.push((number.clone(), vec![i])),
        }
        matches.push(k);
    }
    // The numbers of a family that share one macro one after the other: it is read and
    // decoded once for them.
    groups.sort_by_cached_key(|(_, indices)| parts[indices[0]].eplan_macro.to_lowercase());
    let numbers = |n: &str| renamed.iter().find(|(from, _)| from == n).map_or(n.to_string(), |(_, to)| to.clone());
    // A shipped catalog the server does not have (an administrator removed it) is not
    // named: the server refuses parts of a catalog it lacks.
    let catalogs: Option<Vec<String>> = s.server.catalogs().ok().map(|c| c.into_iter().map(|c| c.id.to_lowercase()).collect());
    let mut result = openecraft_parts::api::ImportResult::default();
    let (mut attached, mut skipped) = (Vec::new(), Vec::new());
    // The JSON of the parts to upload (each part is serialized once) and their files.
    let (mut pending, mut files, mut size, mut file_size): (Vec<Vec<u8>>, _, _, _) = (Vec::new(), Vec::new(), 0, 0);
    let mut upload = |s: &mut Session, pending: Vec<Vec<u8>>, files: Vec<openecraft_edz::EdzFile>| -> Result<(), String> {
        // In batches below the server's limit: the models of an EDZ file make it large.
        for body in openecraft_parts::api::import_bodies(pending) {
            let r = s.server.import(body)?;
            result.imported += r.imported;
            result.revision = r.revision;
        }
        for f in files {
            let number = numbers(&f.part);
            // More than the server takes (a 3D macro of 40 MB): the part has its model.
            if f.data.len() > openecraft_parts::api::MAX_BODY {
                skipped.push(json!({ "number": number, "file": f.name, "bytes": f.data.len() }));
                continue;
            }
            s.server.attach(&number, &f.name, Some(f.kind), f.data)?;
            attached.push(json!({ "number": number, "file": f.name }));
        }
        Ok(())
    };
    for (_, indices) in &groups {
        let edz = load(indices, &parts)?;
        let mut group = merge::Merged::default();
        // The whole server part, downloaded once for the parts of the group it is.
        let mut full: Option<(usize, Option<Part>)> = None;
        for (p, &i) in edz.parts.into_iter().zip(indices) {
            if let Some(k) = matches[i].filter(|&k| k < on_server.len() && full.as_ref().is_none_or(|(f, _)| *f != k)) {
                full = Some((k, s.server.get(&known[k].number)?));
            }
            let server = full.as_ref().filter(|(f, _)| Some(*f) == matches[i]).and_then(|(_, p)| p.as_ref());
            group.add(p, matches[i].map(|k| server.unwrap_or(known[k])));
        }
        merge::rename_references(&mut group.parts, &renamed);
        for p in &mut group.parts {
            if catalogs.as_ref().is_some_and(|c| !p.catalog.trim().is_empty() && !c.contains(&p.catalog.trim().to_lowercase())) {
                p.catalog.clear();
            }
        }
        for p in &group.parts {
            let json = serde_json::to_vec(p).map_err(|e| e.to_string())?;
            size += json.len();
            pending.push(json);
        }
        file_size += edz.files.iter().map(|f| f.data.len()).sum::<usize>();
        files.extend(edz.files);
        if size >= piece || file_size >= piece.saturating_mul(FILES_PER_PIECE) {
            upload(s, std::mem::take(&mut pending), std::mem::take(&mut files))?;
            (size, file_size) = (0, 0);
        }
    }
    files.extend(load(&[], &parts)?.files);
    upload(s, pending, files)?;
    let renamed: Vec<Value> = renamed.iter().map(|(from, to)| json!({ "imported": from, "number": to })).collect();
    Ok(json!({ "imported": result.imported, "merged": merged_count, "renamed": renamed, "revision": result.revision, "attached": attached, "skipped": skipped }))
}

fn export(s: &mut Session, a: &Args) -> Result<Value, String> {
    let csv = s.server.export()?;
    let csv = match a.str("format").unwrap_or("csv") {
        "csv" => csv,
        "eplan_xml" => openecraft_core::parts::to_eplan_xml(&openecraft_core::parts::from_csv(&csv)?),
        other => return Err(tr_fmt!("Unknown format: {}", other)),
    };
    match a.str("path") {
        Some(path) => {
            std::fs::write(path, &csv).map_err(|e| tr_fmt!("Cannot write {}: {}", path, openecraft_i18n::io_error(&e)))?;
            Ok(json!({ "path": path, "bytes": csv.len() }))
        }
        None => Ok(Value::String(csv)),
    }
}

#[cfg(test)]
mod tests;
