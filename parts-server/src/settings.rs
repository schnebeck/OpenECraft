//! Settings of the parts server: the command line options (and their environment
//! variables) win over the configuration file (`--config`, TOML with the option names as
//! keys, see `parts-server.example.toml`), the file over the defaults.

use crate::storage::StorageKind;
use clap::Parser;
use openecraft_auth::server_config;
use openecraft_parts::api::{HistoryRetention, DEFAULT_PORT, HISTORY_KEEP};
use openecraft_parts::legal::LegalNotice;
use serde::Deserialize;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

/// Seconds between two looks for changes made outside the server.
pub const PARTS_CHECK_INTERVAL: u64 = 60;

#[derive(Parser)]
#[command(version, about = "Data portal (global parts database) server for OpenECraft")]
pub struct Args {
    /// Configuration file (TOML) with the settings of the options below, e.g.
    /// `bind = "0.0.0.0:8090"`; options given on the command line win.
    #[arg(long, env = "OPENECRAFT_PARTS_SERVER_CONFIG")]
    config: Option<PathBuf>,
    /// Address to listen on [default: 127.0.0.1:8090].
    #[arg(long)]
    bind: Option<SocketAddr>,
    /// Storage backend. Default: JSON for a `.json` data file, SQLite otherwise.
    #[arg(long, value_enum)]
    storage: Option<StorageKind>,
    /// Database file (created with the example and the bundled catalogs if missing)
    /// [default: parts-db.sqlite].
    #[arg(long)]
    data: Option<PathBuf>,
    /// Folder of the parts and catalogs: one parts folder per catalog with one JSON file
    /// per part, as everywhere else; the parts of an existing database are copied there
    /// once [default: `<data>.parts` next to the database].
    #[arg(long, env = "OPENECRAFT_PARTS")]
    parts: Option<PathBuf>,
    /// Seconds between two looks at the folder of the parts for changes other programs made
    /// (an edit, a `git pull`, a file dropped beside a part); 0 looks only at startup
    /// [default: 60].
    #[arg(long, env = "OPENECRAFT_PARTS_CHECK_INTERVAL")]
    parts_check_interval: Option<u64>,
    /// The server holds the shared parts of OpenECraft (`true`): a part suggested on the web
    /// page or imported with a catalog archive must state its licence. A server of your own
    /// needs none [default: false].
    #[arg(long, env = "OPENECRAFT_SHARED_PARTS", value_parser = clap::builder::BoolishValueParser::new())]
    shared_parts: Option<bool>,
    /// Copy all data of this database into a new, empty `--data` database first
    /// (e.g. `--migrate-from parts-db.json` when changing to SQLite).
    #[arg(long)]
    migrate_from: Option<PathBuf>,
    /// Administrator token. Without a token changes need user accounts.
    #[arg(long, env = "OPENECRAFT_TOKEN", hide_env_values = true)]
    token: Option<String>,
    /// Create this administrator account (or reset its password) at startup; the
    /// password is read from OPENECRAFT_ADMIN_PASSWORD.
    #[arg(long, env = "OPENECRAFT_ADMIN_USER")]
    admin_user: Option<String>,
    /// Install or update bundled manufacturer catalogs at startup: `all` or ids
    /// (e.g. `siemens`). Parts changed by users are kept.
    #[arg(long, value_delimiter = ',')]
    install_catalogs: Vec<String>,
    /// Access settings: directories (Active Directory, LDAP), roles and grants.
    /// Default: `<data>.access.json` next to the database.
    #[arg(long)]
    access: Option<PathBuf>,
    /// Let users register themselves (`true`) or not (`false`) as readers; without it
    /// administrators switch it on the web page.
    #[arg(long, env = "OPENECRAFT_REGISTRATION", value_parser = clap::builder::BoolishValueParser::new())]
    registration: Option<bool>,
    /// Show the dashboard (graphs of the parts) on the web page (`true`) or not
    /// (`false`); without it administrators switch it on the web page.
    #[arg(long, env = "OPENECRAFT_DASHBOARD", value_parser = clap::builder::BoolishValueParser::new())]
    dashboard: Option<bool>,
    /// Keep the search index (the parts reduced to what a search reads, about 1.5 to 2
    /// kB a part) in memory between requests (`true`) or build it for each search and drop it
    /// afterwards (`false`: less memory at rest, slower searches) [default: true].
    #[arg(long, env = "OPENECRAFT_SEARCH_INDEX", value_parser = clap::builder::BoolishValueParser::new())]
    search_index: Option<bool>,
    /// Reverse proxy whose `CF-Connecting-IP` or `X-Forwarded-For` header names the
    /// client (counted for failed sign-ins), e.g. `127.0.0.1` for cloudflared on this
    /// machine; repeatable.
    #[arg(long = "trusted-proxy", value_delimiter = ',')]
    trusted_proxies: Vec<IpAddr>,
    /// Path the server is also reached under behind a reverse proxy that sends it on,
    /// e.g. `/parts` for `https://example.com/parts`; the root keeps working.
    #[arg(long, env = "OPENECRAFT_BASE_PATH")]
    base_path: Option<String>,
    /// History entries kept per part; lowering it removes the older ones at the next
    /// start [default: 20].
    #[arg(long, env = "OPENECRAFT_HISTORY_KEEP", value_parser = clap::value_parser!(u64).range(1..))]
    history_keep: Option<u64>,
    /// History entries older than this many days are removed (the newest entry of a
    /// part always stays) [default: no limit].
    #[arg(long, env = "OPENECRAFT_HISTORY_MAX_AGE_DAYS")]
    history_max_age_days: Option<u64>,
    /// The command line program that imports uploaded EDZ files [default:
    /// `openecraft-cli` beside the server; without it nothing can be uploaded].
    #[arg(long, env = "OPENECRAFT_IMPORTER")]
    importer: Option<PathBuf>,
    /// Folder of EPLAN symbol library exports (`.esl`) the imports of uploaded EDZ files
    /// take the symbols from that the macros only name.
    #[arg(long, env = "OPENECRAFT_MASTER_DATA")]
    master_data: Option<PathBuf>,
    /// Largest EDZ file that can be uploaded, in gigabytes [default: 10].
    #[arg(long, env = "OPENECRAFT_MAX_UPLOAD_GB", value_parser = clap::value_parser!(u64).range(1..))]
    max_upload_gb: Option<u64>,
}

/// The configuration file: the options without `--config` and `--migrate-from`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    bind: Option<SocketAddr>,
    storage: Option<StorageKind>,
    data: Option<PathBuf>,
    parts: Option<PathBuf>,
    parts_check_interval: Option<u64>,
    shared_parts: Option<bool>,
    token: Option<String>,
    admin_user: Option<String>,
    install_catalogs: Vec<String>,
    access: Option<PathBuf>,
    registration: Option<bool>,
    dashboard: Option<bool>,
    search_index: Option<bool>,
    trusted_proxies: Vec<IpAddr>,
    base_path: Option<String>,
    history_keep: Option<u64>,
    history_max_age_days: Option<u64>,
    importer: Option<PathBuf>,
    master_data: Option<PathBuf>,
    max_upload_gb: Option<u64>,
    /// The legal notice of the operator (`[legal]`; the variables `OPENECRAFT_LEGAL_…` win).
    legal: LegalNotice,
}

/// The settings the server runs with.
#[derive(Debug, PartialEq)]
pub struct Settings {
    pub bind: SocketAddr,
    pub storage: StorageKind,
    pub data: PathBuf,
    /// The folder of the parts folders.
    pub parts: PathBuf,
    /// Time between two looks for changes made outside the server; none: only at startup.
    pub parts_check: Option<Duration>,
    /// The server holds the shared parts of OpenECraft, which state their licence.
    pub shared_parts: bool,
    pub migrate_from: Option<PathBuf>,
    /// Administrator token (not empty).
    pub token: Option<String>,
    /// Administrator to create (not empty).
    pub admin_user: Option<String>,
    pub install_catalogs: Vec<String>,
    pub access: PathBuf,
    /// Registration of users fixed by the start options; `None`: as administrators set it.
    pub registration: Option<bool>,
    /// Dashboard shown or hidden by the start options; `None`: as administrators set it.
    pub dashboard: Option<bool>,
    /// Search index kept in memory between requests.
    pub search_index: bool,
    /// Reverse proxies whose headers name the client.
    pub trusted_proxies: Vec<IpAddr>,
    /// Path the server is also reached under (`/parts`, no trailing slash).
    pub base_path: Option<String>,
    /// History kept per part.
    pub history: HistoryRetention,
    /// The legal notice of the operator, shown by the web page.
    pub legal: LegalNotice,
    /// The program that imports uploaded EDZ files; `None`: beside the server.
    pub importer: Option<PathBuf>,
    /// EPLAN master data for the imports of uploaded files.
    pub master_data: Option<PathBuf>,
    /// Largest upload in gigabytes.
    pub max_upload_gb: u64,
}

impl Settings {
    /// The settings of the command line and of its configuration file.
    pub fn new(args: Args) -> Result<Settings, String> {
        let file = match &args.config {
            Some(path) => server_config::load(path)?,
            None => File::default(),
        };
        let mut settings = Settings::checked(args, file)?;
        settings.legal = settings.legal.with_environment(|variable| std::env::var(variable).ok());
        Ok(settings)
    }

    /// [`Settings::merge`] with the settings that can be wrong checked.
    fn checked(args: Args, file: File) -> Result<Settings, String> {
        let base_path = openecraft_web::base_path::parse(args.base_path.as_deref().or(file.base_path.as_deref()).unwrap_or(""))?;
        Ok(Settings { base_path, ..Settings::merge(args, file) })
    }

    fn merge(args: Args, file: File) -> Settings {
        let in_file = |p: PathBuf| match &args.config {
            Some(config) => server_config::relative_to(config, p),
            None => p,
        };
        let data = args.data.or(file.data.map(in_file)).unwrap_or_else(|| PathBuf::from("parts-db.sqlite"));
        let access = args.access.or(file.access.map(in_file)).unwrap_or_else(|| data.with_extension("access.json"));
        let parts = args.parts.or(file.parts.map(in_file)).unwrap_or_else(|| data.with_extension("parts"));
        Settings {
            bind: args.bind.or(file.bind).unwrap_or(SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT))),
            storage: StorageKind::resolve(args.storage.or(file.storage), &data),
            parts_check: Some(args.parts_check_interval.or(file.parts_check_interval).unwrap_or(PARTS_CHECK_INTERVAL)).filter(|s| *s > 0).map(Duration::from_secs),
            shared_parts: args.shared_parts.or(file.shared_parts).unwrap_or(false),
            migrate_from: args.migrate_from,
            token: args.token.or(file.token).filter(|t| !t.trim().is_empty()),
            admin_user: args.admin_user.or(file.admin_user).filter(|n| !n.trim().is_empty()),
            install_catalogs: if args.install_catalogs.is_empty() { file.install_catalogs } else { args.install_catalogs },
            registration: args.registration.or(file.registration),
            dashboard: args.dashboard.or(file.dashboard),
            search_index: args.search_index.or(file.search_index).unwrap_or(true),
            trusted_proxies: if args.trusted_proxies.is_empty() { file.trusted_proxies } else { args.trusted_proxies },
            base_path: None,
            history: HistoryRetention {
                keep: args.history_keep.or(file.history_keep).map_or(HISTORY_KEEP, |n| usize::try_from(n).unwrap_or(usize::MAX).max(1)),
                max_age_days: args.history_max_age_days.or(file.history_max_age_days),
            },
            legal: file.legal,
            importer: args.importer.or(file.importer.map(in_file)),
            master_data: args.master_data.or(file.master_data.map(in_file)),
            max_upload_gb: args.max_upload_gb.or(file.max_upload_gb).unwrap_or(crate::uploads::DEFAULT_MAX_GB).max(1),
            data,
            parts,
            access,
        }
    }
}

#[cfg(test)]
mod tests;
