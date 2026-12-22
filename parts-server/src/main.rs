//! OpenECraft parts server: the data portal of all OpenECraft installations (desktop
//! and web). Hosts manufacturer catalogs with faceted search, part history and
//! lifecycle, attachments (datasheets, models, macros), users with roles and a web
//! page for browsing. Runs independently of the editor.
//!
//! ```text
//! openecraft-parts-server --bind 0.0.0.0:8090 --data parts-db.sqlite --token <secret>
//! openecraft-parts-server --storage json --data parts-db.json --parts parts
//! openecraft-parts-server --install-catalogs all
//! openecraft-parts-server --config parts-server.toml
//! ```
//!
//! `--config` reads the settings of the options from a TOML file (`settings`,
//! `parts-server.example.toml`); options on the command line win.
//!
//! Without `--token` (or `OPENECRAFT_TOKEN`), user accounts and directories the
//! server is read-only. Users sign in with a local account or with a directory
//! (Active Directory, LDAP) of the access settings (`--access`, default
//! `<data>.access.json`); their rights per manufacturer come from their role and the
//! grants to them and their groups (of the directory or defined on the server).

// The tests run on many threads at once, which the allocator of Windows serialises:
// with mimalloc they run side by side.
#[cfg(test)]
#[global_allocator]
static TEST_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod auth;
mod bundled;
mod cloudflare;
mod folder_zip;
mod groups;
mod routes;
mod settings;
mod storage;
mod uploads;
mod web;

use clap::Parser;
use openecraft_parts::portal::{Role, User};
use storage::{StorageKind, Store};

fn fail(msg: String) -> ! {
    log::error!("{msg}");
    std::process::exit(1);
}

fn migrate(from: &std::path::Path, kind: StorageKind, to: &std::path::Path) {
    use storage::open_backend;
    let mut source = open_backend(StorageKind::resolve(None, from), from).unwrap_or_else(|e| fail(format!("cannot open {}: {e}", from.display())));
    // A database whose parts are in parts folders gives them from there.
    let parts = from.with_extension("parts");
    if parts.join(storage::catalog_folders::MARKER).is_file() {
        source = Box::new(storage::catalog_folders::FolderBackend::open(source, &parts).unwrap_or_else(|e| fail(format!("cannot open {}: {e}", parts.display()))));
    }
    let mut target = open_backend(kind, to).unwrap_or_else(|e| fail(format!("cannot open {}: {e}", to.display())));
    if target.revision() != 0 {
        fail(format!("{} is not empty: migrate into a new database", to.display()));
    }
    match storage::migrate(source.as_ref(), target.as_mut()) {
        Ok(n) => log::info!("copied {n} parts from {} to {}", from.display(), to.display()),
        Err(e) => fail(format!("migration failed: {e}")),
    }
}

fn add_admin(store: &mut Store, name: &str) {
    let password = std::env::var("OPENECRAFT_ADMIN_PASSWORD").unwrap_or_default();
    if password.is_empty() {
        fail("--admin-user needs the password in OPENECRAFT_ADMIN_PASSWORD".into());
    }
    if let Err(e) = openecraft_auth::check_password(&password) {
        fail(format!("--admin-user: {e}"));
    }
    let mut account = store.account(name).cloned().unwrap_or_default();
    account.user = User { name: name.trim().into(), role: Role::Admin, manufacturer: String::new(), ..Default::default() };
    account.password = auth::hash_password(&password).unwrap_or_else(|e| fail(e));
    account.sessions.clear();
    if let Err(e) = store.put_account(account) {
        fail(format!("cannot save user {name}: {e}"));
    }
    log::info!("administrator {name} ready");
}

fn install_catalogs(store: &mut Store, ids: &[String]) {
    let ids: Vec<String> = if ids.iter().any(|i| i.eq_ignore_ascii_case("all")) { bundled::ids().into_iter().map(String::from).collect() } else { ids.to_vec() };
    for id in ids {
        let bundle = bundled::load(id.trim()).unwrap_or_else(|e| fail(e));
        let name = bundle.catalog.name.clone();
        match store.install(bundle) {
            Ok(r) => {
                log::info!("catalog {name}: {} parts added, {} updated, {} kept", r.added, r.updated, r.kept.len());
                for number in &r.kept {
                    log::info!("  kept {number} (changed on this server)");
                }
            }
            Err(e) => fail(format!("cannot install catalog {name}: {e}")),
        }
    }
}

/// The groups local accounts named become groups of the server ([`groups::adopt`]).
fn adopt_groups(store: &mut Store, access: &mut openecraft_auth::AccessFile<openecraft_parts::portal::PartsRight>) {
    let Some((accounts, defined)) = groups::adopt(store.accounts(), &access.config.groups) else { return };
    access.set_groups(defined).unwrap_or_else(|e| fail(e));
    let n = accounts.len();
    for a in accounts {
        if let Err(e) = store.put_account(a) {
            fail(format!("cannot save the groups of the users: {e}"));
        }
    }
    log::info!("the groups of {n} users are now groups of the server");
}

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = settings::Settings::new(settings::Args::parse()).unwrap_or_else(|e| fail(e));
    let kind = args.storage;
    if let Some(from) = &args.migrate_from {
        migrate(from, kind, &args.data);
    }
    let started = std::time::Instant::now();
    let mut store = Store::open_with_parts(kind, &args.data, Some(&args.parts)).unwrap_or_else(|e| fail(format!("cannot open parts database: {e}")));
    log::info!("parts database opened in {:.1} s", started.elapsed().as_secs_f64());
    match store.reindex() {
        Ok(0) => {}
        Ok(n) => log::info!("{n} part files changed outside the server: read again, with a history entry each"),
        Err(e) => log::warn!("part files not read again: {e}"),
    }
    if let Some(name) = &args.admin_user {
        add_admin(&mut store, name);
    }
    install_catalogs(&mut store, &args.install_catalogs);
    store.set_retention(args.history);
    let trim_started = std::time::Instant::now();
    let trimmed = store.trim_history(args.history);
    log::info!("history checked against its limits in {:.1} s", trim_started.elapsed().as_secs_f64());
    match trimmed {
        Ok((0, _)) => {}
        Ok((entries, files)) => log::info!("removed {entries} history entries and {files} files beyond the history limits; an administrator can compact the database to free the space"),
        Err(e) => log::warn!("history not trimmed: {e}"),
    }
    let started = std::time::Instant::now();
    match store.collect_garbage_if_changed() {
        Ok(None) => log::info!("no change since the last clean-up of unused files, skipped"),
        Ok(Some(n)) => log::info!("removed {n} unused files ({:.1} s)", started.elapsed().as_secs_f64()),
        Err(e) => log::warn!("unused files not removed: {e}"),
    }
    let started = std::time::Instant::now();
    match store.fill_model_flags() {
        Ok(0) => {}
        Ok(n) => log::info!("models of {n} parts noted for the dashboard in {:.1} s (once)", started.elapsed().as_secs_f64()),
        Err(e) => log::warn!("models not noted, the dashboard counts them as missing: {e}"),
    }
    store.set_search_index(args.search_index);
    if args.search_index {
        let started = std::time::Instant::now();
        match store.warm_up() {
            Ok(n) => log::info!("search index of {n} parts built in {:.1} s", started.elapsed().as_secs_f64()),
            Err(e) => log::warn!("search index not built: {e}"),
        }
    } else {
        log::info!("search index not kept in memory (search_index = false): every search reads all parts");
    }
    log::info!(
        "{} parts loaded from {} ({}, revision {})",
        store.count().unwrap_or(0),
        args.data.display(),
        store.kind(),
        store.revision
    );
    let mut access = openecraft_auth::AccessFile::open(&args.access, routes::default_access()).unwrap_or_else(|e| fail(format!("cannot read the access settings: {e}")));
    for d in &access.config.directories {
        log::info!("sign-in with directory {} ({})", d.id, d.url);
    }
    if let Some(cf) = &access.config.cloudflare_access {
        log::info!("sign-in with Cloudflare Access ({}, users as {}:…)", cf.issuer(), cf.id);
        if !args.bind.ip().is_loopback() {
            log::warn!("Cloudflare Access is set up but the server listens on {}: clients reaching it directly sign in with its own accounts only", args.bind);
        }
    }
    for p in &args.trusted_proxies {
        log::info!("client addresses of requests from {p} are taken from CF-Connecting-IP / X-Forwarded-For");
    }
    adopt_groups(&mut store, &mut access);
    let token = args.token;
    if openecraft_auth::server_config::secret_on_command_line(std::env::args(), "--token") {
        log::warn!("--token on the command line can be read by other users of this machine: use OPENECRAFT_TOKEN or the configuration file");
    }
    if token.is_none() && store.accounts().is_empty() && access.config.directories.is_empty() && access.config.cloudflare_access.is_none() {
        log::warn!("no access token, users or directories: the server is read-only");
    }
    let registration = args.registration.unwrap_or(access.config.registration);
    if registration {
        log::info!("users may register themselves{}", if args.registration.is_some() { " (start options)" } else { "" });
    }
    if let Some(shown) = args.dashboard {
        log::info!("dashboard {} (start options)", if shown { "shown" } else { "hidden" });
    }
    let mut state = routes::AppState::new(store, token, access).with_registration(args.registration).with_dashboard(args.dashboard).with_shared_parts(args.shared_parts).with_legal(args.legal).with_trusted_proxies(args.trusted_proxies);
    let importer = args.importer.clone().unwrap_or_else(uploads::default_importer);
    if importer.is_file() {
        let config = uploads::Config {
            dir: args.data.with_extension("uploads"),
            importer,
            master_data: args.master_data.clone(),
            max_bytes: args.max_upload_gb << 30,
            server: uploads::local_address(args.bind),
        };
        log::info!("EDZ files of at most {} GB can be uploaded, imported by {}{}", args.max_upload_gb, config.importer.display(), config.master_data.as_ref().map_or(String::new(), |d| format!(" with the master data of {}", d.display())));
        match uploads::Uploads::new(config) {
            Ok(u) => state = state.with_uploads(u),
            Err(e) => log::warn!("uploads not possible: {e}"),
        }
    } else {
        log::info!("no importer at {}: EDZ files cannot be uploaded", importer.display());
    }
    if let Some(verifier) = state.cloudflare.clone() {
        tokio::spawn(async move { verifier.prefetch().await });
    }
    if let Some(interval) = args.parts_check {
        let store = state.store.clone();
        std::thread::spawn(move || storage::outside::watch(&store, interval));
    }
    let store = state.store.clone();
    let listener = tokio::net::TcpListener::bind(args.bind).await.unwrap_or_else(|e| fail(format!("cannot listen on {}: {e}", args.bind)));
    match &args.base_path {
        Some(base) => log::info!("listening on http://{} (also under {base})", args.bind),
        None => log::info!("listening on http://{}", args.bind),
    }
    let shutdown = async {
        tokio::signal::ctrl_c().await.ok();
        log::info!("shutting down");
    };
    let app = openecraft_web::base_path::under(args.base_path.as_deref(), routes::router(state)).into_make_service_with_connect_info::<std::net::SocketAddr>();
    if let Err(e) = axum::serve(listener, app).with_graceful_shutdown(shutdown).await {
        fail(format!("server error: {e}"));
    }
    // A look for outside changes that is storing some finishes first; none starts any more. The
    // store has no Drop that writes: every change is stored when it is made.
    std::mem::forget(store.lock());
}
