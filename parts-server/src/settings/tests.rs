use super::*;

fn args(cli: &[&str]) -> Args {
    Args::try_parse_from(std::iter::once("openecraft-parts-server").chain(cli.iter().copied())).unwrap()
}

fn file(text: &str) -> File {
    server_config::parse(text).unwrap()
}

#[test]
fn without_options_the_defaults_apply() {
    let s = Settings::merge(args(&["--token", " "]), File::default());
    assert_eq!(s.bind, SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT)));
    assert_eq!(s.data, PathBuf::from("parts-db.sqlite"));
    assert_eq!(s.storage, StorageKind::Sqlite);
    assert_eq!(s.access, PathBuf::from("parts-db.access.json"));
    assert_eq!(s.parts, PathBuf::from("parts-db.parts"));
    assert_eq!(s.parts_check, Some(Duration::from_secs(PARTS_CHECK_INTERVAL)));
    assert!(!s.shared_parts, "a server of one's own needs no licences");
    assert_eq!(s.token, None, "an empty token is no token");
    assert!(s.install_catalogs.is_empty());
    assert_eq!(s.registration, None, "administrators decide");
    assert_eq!(s.history, HistoryRetention::default());
}

#[test]
fn the_history_retention_is_set_by_the_options() {
    let s = Settings::merge(args(&["--history-keep", "3"]), file("history_keep = 10\nhistory_max_age_days = 90\n"));
    assert_eq!(s.history, HistoryRetention { keep: 3, max_age_days: Some(90) }, "the command line wins");
    let s = Settings::merge(args(&[]), file("history_keep = 0\n"));
    assert_eq!(s.history.keep, 1, "the newest entry always stays");
    assert!(Args::try_parse_from(["openecraft-parts-server", "--history-keep", "0"]).is_err());
}

#[test]
fn the_look_for_outside_changes_is_set_by_the_options() {
    use clap::CommandFactory;
    let f = || file("parts_check_interval = 5\n");
    assert_eq!(Settings::merge(args(&[]), f()).parts_check, Some(Duration::from_secs(5)));
    assert_eq!(Settings::merge(args(&["--parts-check-interval", "90"]), f()).parts_check, Some(Duration::from_secs(90)), "the command line wins");
    assert_eq!(Settings::merge(args(&["--parts-check-interval", "0"]), f()).parts_check, None, "only at startup");
    let command = Args::command();
    let env = |id: &str| command.get_arguments().find(|a| a.get_id() == id).and_then(|a| a.get_env()).and_then(|e| e.to_str().map(String::from));
    assert_eq!(env("parts_check_interval").as_deref(), Some("OPENECRAFT_PARTS_CHECK_INTERVAL"));
    assert_eq!(env("shared_parts").as_deref(), Some("OPENECRAFT_SHARED_PARTS"));
}

#[test]
fn a_server_of_the_shared_parts_is_set_up_by_the_options() {
    assert!(Settings::merge(args(&[]), file("shared_parts = true\n")).shared_parts);
    assert!(!Settings::merge(args(&["--shared-parts", "off"]), file("shared_parts = true\n")).shared_parts, "the command line wins");
}

#[test]
fn registration_is_fixed_by_the_options() {
    assert_eq!(Settings::merge(args(&[]), file("registration = true\n")).registration, Some(true));
    assert_eq!(Settings::merge(args(&["--registration", "off"]), file("registration = true\n")).registration, Some(false));
    assert_eq!(Settings::merge(args(&["--registration", "yes"]), File::default()).registration, Some(true));
}

#[test]
fn the_file_sets_what_the_command_line_leaves_open() {
    let f = file("bind = \"0.0.0.0:9000\"\ndata = \"/srv/parts.json\"\ntoken = \"secret\"\nadmin_user = \"admin\"\ninstall_catalogs = [\"all\"]\n");
    let s = Settings::merge(args(&["--bind", "127.0.0.1:9100"]), f);
    assert_eq!(s.bind, "127.0.0.1:9100".parse().unwrap(), "the command line wins");
    assert_eq!(s.data, PathBuf::from("/srv/parts.json"));
    assert_eq!(s.storage, StorageKind::Json, "from the extension of the data file");
    assert_eq!(s.access, PathBuf::from("/srv/parts.access.json"));
    assert_eq!(s.token.as_deref(), Some("secret"));
    assert_eq!(s.admin_user.as_deref(), Some("admin"));
    assert_eq!(s.install_catalogs, vec!["all"]);
    let s = Settings::merge(args(&["--install-catalogs", "siemens", "--storage", "sqlite"]), file("install_catalogs = [\"all\"]\nstorage = \"json\"\n"));
    assert_eq!(s.install_catalogs, vec!["siemens"]);
    assert_eq!(s.storage, StorageKind::Sqlite);
}

#[test]
fn paths_in_the_file_are_relative_to_it() {
    let dir = std::env::temp_dir().join(format!("openecraft-parts-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("parts-server.toml");
    std::fs::write(&config, "data = \"db/parts.sqlite\"\naccess = \"access.json\"\nparts = \"catalogs\"\n").unwrap();
    let s = Settings::new(args(&["--config", config.to_str().unwrap()])).unwrap();
    assert_eq!(s.data, dir.join("db/parts.sqlite"));
    assert_eq!(s.access, dir.join("access.json"));
    assert_eq!(s.parts, dir.join("catalogs"));
    // Paths on the command line stay relative to the working directory.
    let s = Settings::new(args(&["--config", config.to_str().unwrap(), "--data", "here.sqlite"])).unwrap();
    assert_eq!(s.data, PathBuf::from("here.sqlite"));
    std::fs::write(&config, "migrate_from = \"old.json\"\n").unwrap();
    assert!(Settings::new(args(&["--config", config.to_str().unwrap()])).unwrap_err().contains("migrate_from"), "only on the command line");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_example_configuration_is_valid() {
    let f = file(include_str!("../../parts-server.example.toml"));
    assert!(f.bind.is_some() && f.data.is_some());
}

#[test]
fn the_admin_user_can_come_from_the_environment() {
    use clap::CommandFactory;
    let command = Args::command();
    let arg = command.get_arguments().find(|a| a.get_id() == "admin_user").unwrap();
    assert_eq!(arg.get_env(), Some(std::ffi::OsStr::new("OPENECRAFT_ADMIN_USER")));
    let s = Settings::merge(args(&["--admin-user", " "]), File::default());
    assert_eq!(s.admin_user, None, "an empty name is no administrator");
}

#[test]
fn the_dashboard_is_switched_by_the_options() {
    use clap::CommandFactory;
    assert_eq!(Settings::merge(args(&[]), File::default()).dashboard, None, "administrators decide");
    assert_eq!(Settings::merge(args(&[]), file("dashboard = false\n")).dashboard, Some(false));
    assert_eq!(Settings::merge(args(&["--dashboard", "on"]), file("dashboard = false\n")).dashboard, Some(true));
    let command = Args::command();
    let arg = command.get_arguments().find(|a| a.get_id() == "dashboard").unwrap();
    assert_eq!(arg.get_env(), Some(std::ffi::OsStr::new("OPENECRAFT_DASHBOARD")));
}

#[test]
fn the_file_holds_the_legal_notice_of_the_operator() {
    let f = file("[legal]\nname = \"ACME GmbH\"\naddress = \"Street 1 | 12345 City\"\nprivacy = \"Hosted by ACME\"\n");
    let s = Settings::merge(args(&[]), f);
    assert!(s.legal.shown());
    assert_eq!(s.legal.lines("address"), ["Street 1", "12345 City"]);
    assert_eq!(s.legal.field("privacy"), "Hosted by ACME");
    assert!(!Settings::merge(args(&[]), File::default()).legal.shown());
    assert!(server_config::parse::<File>("[legal]\nnmae = \"x\"\n").is_err(), "a misspelt field is refused");
}

#[test]
fn trusted_proxies_come_from_the_options_or_the_file() {
    let local = || vec![IpAddr::from([127, 0, 0, 1])];
    assert!(Settings::merge(args(&[]), File::default()).trusted_proxies.is_empty());
    assert_eq!(Settings::merge(args(&[]), file("trusted_proxies = [\"127.0.0.1\"]\n")).trusted_proxies, local());
    assert_eq!(Settings::merge(args(&["--trusted-proxy", "127.0.0.1"]), file("trusted_proxies = [\"10.0.0.1\"]\n")).trusted_proxies, local());
}

#[test]
fn the_base_path_comes_from_the_options_or_the_file() {
    assert_eq!(Settings::checked(args(&[]), File::default()).unwrap().base_path, None);
    assert_eq!(Settings::checked(args(&[]), file("base_path = \"/parts/\"
")).unwrap().base_path.as_deref(), Some("/parts"));
    assert_eq!(Settings::checked(args(&["--base-path", "/oec"]), file("base_path = \"/parts\"
")).unwrap().base_path.as_deref(), Some("/oec"));
    assert!(Settings::checked(args(&["--base-path", "parts"]), File::default()).is_err());
}

#[test]
fn the_search_index_is_kept_unless_switched_off() {
    assert!(Settings::merge(args(&[]), File::default()).search_index, "kept by default");
    assert!(!Settings::merge(args(&[]), file("search_index = false\n")).search_index);
    assert!(Settings::merge(args(&["--search-index", "true"]), file("search_index = false\n")).search_index, "the command line wins");
}
