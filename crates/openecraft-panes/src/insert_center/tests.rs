use super::*;

/// The entries of a node and of the nodes below it, in tree order.
fn entries(node: &CatalogNode) -> Vec<Entry> {
    node.children.iter().flat_map(entries).chain(node.items.iter().map(|(_, e)| e.clone())).collect()
}

/// The prefixes of the nodes from the top to the one that holds `entry`.
fn path_of(nodes: &[CatalogNode], entry: &Entry) -> Option<Vec<String>> {
    for n in nodes {
        if n.items.iter().any(|(_, e)| e == entry) {
            return Some(vec![n.prefix.clone()]);
        }
        if let Some(mut rest) = path_of(&n.children, entry) {
            rest.insert(0, n.prefix.clone());
            return Some(rest);
        }
    }
    None
}

fn no_parts() -> PartsDb {
    PartsDb::new(vec![])
}

fn user_project() -> Project {
    use openecraft_core::symlib::UserSymbol;
    let mut prj = Project::default();
    prj.symbols.push(UserSymbol { key: "user:valve".into(), name: "Valve block".into(), library: "Plant".into(), ..Default::default() });
    prj
}

#[test]
fn tree_top_level_order() {
    let nodes = symbol_tree(&user_project(), &no_parts(), &InsertCenter::default());
    let prefixes: Vec<&str> = nodes.iter().map(|n| n.prefix.as_str()).collect();
    assert_eq!(prefixes[0], "user:Plant");
    assert_eq!(prefixes[1], "set:iec");
    assert!(prefixes[2..].iter().all(|p| p.starts_with("set:")), "{prefixes:?}");
    // Under the IEC set the trades by number: electrical engineering first.
    let trades: Vec<&str> = nodes[1].children.iter().map(|n| n.prefix.as_str()).collect();
    assert_eq!(trades.first(), Some(&"1"));
    assert!(trades.windows(2).all(|w| ItemNumber::parse(w[0]) < ItemNumber::parse(w[1])), "{trades:?}");
}

#[test]
fn no_contact_under_electrical_contacts() {
    let nodes = symbol_tree(&Project::default(), &no_parts(), &InsertCenter::default());
    assert_eq!(path_of(&nodes, &Entry::Symbol("no".into())).unwrap(), ["set:iec", "1", "1.10", "1.10.20"]);
    let iec = &nodes[0];
    let contacts = &iec.children[0].children.iter().find(|n| n.prefix == "1.10").unwrap().children.iter().find(|n| n.prefix == "1.10.20").unwrap();
    assert_eq!(contacts.title, openecraft_i18n::tr("Contacts"));
    assert!(contacts.items.windows(2).all(|w| w[0].0 <= w[1].0), "sorted by number");
}

#[test]
fn search_prunes_empty_nodes() {
    let center = InsertCenter { query: "RCD".into(), ..Default::default() };
    let nodes = symbol_tree(&Project::default(), &no_parts(), &center);
    // The tree keeps only the nodes with matches (the editor opens them while a search runs).
    fn check(nodes: &[CatalogNode]) {
        for n in nodes {
            assert!(n.count > 0, "{} is empty", n.prefix);
            assert_eq!(n.count, entries(n).len(), "{}", n.prefix);
            check(&n.children);
        }
    }
    check(&nodes);
    let found: Vec<Entry> = nodes.iter().flat_map(entries).collect();
    assert!(found.contains(&Entry::Symbol("rcd4".into())));
    assert!(!found.contains(&Entry::Symbol("no".into())));
}

#[test]
fn set_roots_only_with_several_sets() {
    let all = symbol_tree(&Project::default(), &no_parts(), &InsertCenter::default());
    assert!(all.len() > 1 && all.iter().all(|n| n.prefix.starts_with("set:")));
    let center = InsertCenter { query: "RCD".into(), ..Default::default() };
    let found = symbol_tree(&Project::default(), &no_parts(), &center);
    assert!(!found.is_empty());
    assert!(found.iter().all(|n| !n.prefix.starts_with("set:")), "one set: its trades at the top");
}

#[test]
fn user_libraries_first() {
    let center = InsertCenter { query: "valve".into(), ..Default::default() };
    let nodes = symbol_tree(&user_project(), &no_parts(), &center);
    assert_eq!(nodes[0].prefix, "user:Plant");
    assert_eq!(entries(&nodes[0]), [Entry::Symbol("user:valve".into())]);
}

/// User symbols have no item number yet (their name is not one), and one without a name is
/// still listed.
#[test]
fn user_symbols_have_no_number_and_stay_listed_without_a_name() {
    use openecraft_core::symlib::UserSymbol;
    let mut prj = user_project();
    prj.symbols.push(UserSymbol { key: "user:unnamed".into(), name: String::new(), library: "Plant".into(), ..Default::default() });
    let nodes = symbol_tree(&prj, &no_parts(), &InsertCenter::default());
    let plant = &nodes[0];
    assert_eq!(plant.count, 2);
    assert!(plant.items.iter().all(|(n, _)| n.is_none()));
    assert!(entries(plant).contains(&Entry::Symbol("user:unnamed".into())));
}

#[test]
fn search_finds_the_start_of_a_number() {
    let center = InsertCenter { query: "1.10.20".into(), ..Default::default() };
    let nodes = symbol_tree(&Project::default(), &no_parts(), &center);
    let found: Vec<Entry> = nodes.iter().flat_map(entries).collect();
    assert!(found.contains(&Entry::Symbol("no".into())), "the NO contact is 1.10.20.10.2.0.1.A");
    assert!(!found.contains(&Entry::Symbol("coil".into())));
    // Whole segments only: `1.1` is no start of `1.10`.
    assert!(!InsertCenter { query: "1.1".into(), ..Default::default() }.matches_number(&ItemNumber::parse("1.10.20").unwrap()));
}

/// A digit alone is no number search: `3` would bring the whole trade 3 (process engineering).
#[test]
fn a_digit_alone_finds_texts_only() {
    let center = InsertCenter { query: "3".into(), ..Default::default() };
    assert!(!center.matches_number(&ItemNumber::parse("3.10.10.10.2.0.1.A").unwrap()));
    let found: Vec<Entry> = symbol_tree(&Project::default(), &no_parts(), &center).iter().flat_map(entries).collect();
    assert!(!found.contains(&Entry::Symbol("pid_pump".into())), "3.10.10.10.2.0.1.A, no 3 in its texts");
    assert!(found.iter().all(|e| match e {
        Entry::Symbol(k) => openecraft_core::item_schemes::symbol_number(k).is_none_or(|n| !n.to_string().starts_with("3.") || k.contains('3')),
        _ => true,
    }));
}

/// A number and a word, placeholders, lower case and a dot at the end while typing find an entry.
#[test]
fn a_number_is_one_word_of_the_search() {
    let n = ItemNumber::parse("1.10.20.10.2.0.1.A").unwrap();
    for query in ["1.10.20", "1.10.20.", "1.10.*", "1.?0.20", "1.10.20.10.2.0.1.a"] {
        assert!(InsertCenter { query: query.into(), ..Default::default() }.matches_number(&n), "{query}");
    }
    assert!(!InsertCenter { query: "1.".into(), ..Default::default() }.matches_number(&ItemNumber::parse("2.10").unwrap()));
    let center = InsertCenter { query: "1.10.20 nc".into(), ..Default::default() };
    let found: Vec<Entry> = symbol_tree(&Project::default(), &no_parts(), &center).iter().flat_map(entries).collect();
    assert!(found.contains(&Entry::Symbol("nc".into())) && !found.contains(&Entry::Symbol("no".into())), "{found:?}");
    let mut lib = openecraft_core::macros::MacroLibrary::default();
    lib.macros.push(openecraft_core::macros::Macro { name: "M1".into(), category: "Motors".into(), ..Default::default() });
    let tree = macro_tree(&lib, &InsertCenter { query: "motors.m1".into(), ..Default::default() });
    assert_eq!(tree.count, 1);
}

/// The titles of the symbol categories, with the standards they name, still find their symbols.
#[test]
fn category_titles_and_their_standards_find_symbols() {
    for (query, key) in [("P&ID", "pid_pump"), ("10628", "pid_pump"), ("Motors / Loads", "motor3")] {
        let center = InsertCenter { query: query.into(), ..Default::default() };
        let found: Vec<Entry> = symbol_tree(&Project::default(), &no_parts(), &center).iter().flat_map(entries).collect();
        assert!(found.contains(&Entry::Symbol(key.into())), "{query}: {key}");
    }
}

/// The titles shown in the tree find their symbols: a category, an area, a trade, a set.
#[test]
fn searching_a_node_title_lists_its_symbols() {
    let tr = openecraft_i18n::tr;
    for (title, key) in [(tr("Signal devices"), "lamp"), (tr("Coils and contacts"), "no"), (tr("Process engineering"), "pid_pump")] {
        let center = InsertCenter { query: title.into(), ..Default::default() };
        let found: Vec<Entry> = symbol_tree(&Project::default(), &no_parts(), &center).iter().flat_map(entries).collect();
        assert!(found.contains(&Entry::Symbol(key.into())), "{title}: {key}");
    }
    let center = InsertCenter { query: openecraft_core::symbols::Category::Nfpa.title().into(), ..Default::default() };
    let found: Vec<Entry> = symbol_tree(&Project::default(), &no_parts(), &center).iter().flat_map(entries).collect();
    assert!(found.contains(&Entry::Symbol("nfpa_ol".into())), "an NFPA symbol without an IEC twin keeps its key");
    assert!(!found.contains(&Entry::Symbol("nfpa_no".into())), "an alias is not offered");
}

/// The old keys of the national sets and of NFPA are not offered (roadmap 3.32); the project's
/// standards draw the IEC keys.
#[test]
fn the_aliases_of_the_standards_are_not_offered() {
    let found: Vec<Entry> = symbol_tree(&Project::default(), &no_parts(), &InsertCenter::default()).iter().flat_map(entries).collect();
    for alias in ["gb_coil_km", "gost_no", "jis_lamp", "ch_term", "nfpa_no"] {
        assert!(!found.contains(&Entry::Symbol(alias.into())), "{alias}");
    }
    for key in ["coil", "term", "no", "nfpa_ol"] {
        assert!(found.contains(&Entry::Symbol(key.into())), "{key}");
    }
}

/// The single-line symbols of overview pages have a node of their own, closed at first.
#[test]
fn single_line_symbols_in_one_node() {
    let nodes = symbol_tree(&Project::default(), &no_parts(), &InsertCenter::default());
    let sl = nodes.iter().find(|n| n.prefix == "set:single_line").expect("a node for the single-line symbols");
    assert!(!sl.initially_open);
    assert_eq!(sl.title, openecraft_core::symbols::Category::SingleLine.title());
    let inside = entries(sl);
    for d in openecraft_core::symbols::library() {
        let e = Entry::Symbol(d.key.to_string());
        assert_eq!(inside.contains(&e), d.category == openecraft_core::symbols::Category::SingleLine, "{}", d.key);
    }
    assert_eq!(path_of(&nodes, &Entry::Symbol("inst_socket".into())).unwrap()[..3], ["set:iec", "1", "1.180.10"], "installation symbols under installation devices");
}

#[test]
fn macros_grouped_by_category() {
    use openecraft_core::macros::{Macro, MacroLibrary};
    let m = |name: &str, category: &str| Macro { name: name.into(), category: category.into(), ..Default::default() };
    let lib = MacroLibrary { macros: vec![m("Fan", "Motors / Star-delta"), m("Pump", "Motors / Star-delta"), m("Feed", "Motors / Direct"), m("Loose", "")] };
    let root = macro_tree(&lib, &InsertCenter::default());
    assert_eq!(root.count, 4);
    assert_eq!(root.items.iter().map(|(_, e)| e.clone()).collect::<Vec<_>>(), [Entry::Macro("Loose".into())]);
    let motors = &root.children[0];
    assert_eq!(motors.title, "Motors");
    let titles: Vec<&str> = motors.children.iter().map(|n| n.title.as_str()).collect();
    assert_eq!(titles, ["Direct", "Star-delta"]);
    assert_eq!(entries(&motors.children[1]), [Entry::Macro("Fan".into()), Entry::Macro("Pump".into())]);
    let found = macro_tree(&lib, &InsertCenter { query: "pump".into(), ..Default::default() });
    assert_eq!(entries(&found), [Entry::Macro("Pump".into())]);
    // One category of one subcategory: one node with both names.
    assert_eq!(found.children[0].title, "Motors / Star-delta");
}

/// A slash without blanks belongs to a flat category name, as before the category paths.
#[test]
fn flat_macro_categories_with_a_slash_stay_one_node() {
    use openecraft_core::macros::{Macro, MacroLibrary};
    let m = |name: &str, category: &str| Macro { name: name.into(), category: category.into(), ..Default::default() };
    let lib = MacroLibrary { macros: vec![m("DI 16", "I/O modules"), m("DO 16", "I/O modules"), m("PSU", "AC/DC converters")] };
    let root = macro_tree(&lib, &InsertCenter::default());
    let titles: Vec<&str> = root.children.iter().map(|n| n.title.as_str()).collect();
    assert_eq!(titles, ["AC/DC converters", "I/O modules"]);
    assert_eq!(root.children[1].count, 2);
}

/// Macros sort like the macro library: the numbers in their names by value.
#[test]
fn macros_in_natural_order() {
    use openecraft_core::macros::{Macro, MacroLibrary};
    let m = |name: &str| Macro { name: name.into(), category: "Motors".into(), ..Default::default() };
    let lib = MacroLibrary { macros: vec![m("Motor 10 kW"), m("Motor 2 kW"), m("Motor 2.2 kW")] };
    let root = macro_tree(&lib, &InsertCenter::default());
    assert_eq!(entries(&root), [Entry::Macro("Motor 2 kW".into()), Entry::Macro("Motor 2.2 kW".into()), Entry::Macro("Motor 10 kW".into())]);
}

/// A macro without a name has no number but stays in the tree and in its count.
#[test]
fn unnamed_macros_stay_listed() {
    use openecraft_core::macros::{Macro, MacroLibrary};
    let lib = MacroLibrary { macros: vec![Macro { name: "Fan".into(), category: "Motors".into(), ..Default::default() }, Macro { name: " ".into(), category: "EPLAN".into(), ..Default::default() }] };
    let root = macro_tree(&lib, &InsertCenter::default());
    assert_eq!(root.count, 2);
    assert!(root.items.iter().any(|(n, e)| n.is_none() && *e == Entry::Macro(" ".into())));
    let found = macro_tree(&lib, &InsertCenter { query: "Motors.Fan".into(), ..Default::default() });
    assert_eq!(entries(&found), [Entry::Macro("Fan".into())], "found by its number");
}

#[test]
fn macro_tree_is_cached_until_the_library_or_the_search_changes() {
    use openecraft_core::macros::{Macro, MacroLibrary};
    let mut lib = MacroLibrary { macros: vec![Macro { name: "Fan".into(), category: "Motors".into(), ..Default::default() }] };
    let mut center = InsertCenter::default();
    let mut cache = CatalogCache::default();
    let first = cache.macros(&lib, &center);
    assert!(Arc::ptr_eq(&first, &cache.macros(&lib, &center)), "a frame without changes reuses the tree");
    lib.macros[0].category = "Pumps".into();
    let renamed = cache.macros(&lib, &center);
    assert_eq!(renamed.children[0].title, "Pumps");
    center.query = "nothing".into();
    assert_eq!(cache.macros(&lib, &center).count, 0);
}

#[test]
fn favorite_keys_still_resolve() {
    let prj = user_project();
    let nodes = symbol_tree(&prj, &no_parts(), &InsertCenter::default());
    let all: Vec<Entry> = nodes.iter().flat_map(entries).collect();
    assert!(all.len() > 400);
    for e in &all {
        assert_eq!(Entry::from_key(&e.key()).as_ref(), Some(e));
        let Entry::Symbol(k) = e else { panic!("{e:?}") };
        assert!(prj.symbol(k).is_some(), "{k}");
    }
    assert!(all.contains(&Entry::Symbol("no".into())));
}

#[test]
fn catalog_scrolling_reuses_groups_and_edits_refresh_search_results() {
    use openecraft_core::{parts::Part, symlib::UserSymbol};
    let mut prj = Project::default();
    let mut db = PartsDb::new(vec![]);
    prj.symbols.push(UserSymbol { key: "user:scroll".into(), name: "Scroll relay".into(), library: "Scroll library".into(), ..Default::default() });
    let mut center = InsertCenter { query: "Scroll".into(), ..Default::default() };
    let mut cache = CatalogCache::default();
    let initial = cache.get(&prj, &db, &center);
    assert_eq!(initial.len(), 1);
    assert_eq!(entries(&initial[0]), [Entry::Symbol("user:scroll".into())]);
    assert!(Arc::ptr_eq(&initial, &cache.get(&prj, &db, &center)));
    prj.info.name = "Drawing edit does not change the symbol catalog".into();
    assert!(Arc::ptr_eq(&initial, &cache.get(&prj, &db, &center)));
    // A same-length definition edit must invalidate the cache too.
    prj.symbols[0].name = "Renamed contact".into();
    center.query = "relay".into();
    assert!(!cache.get(&prj, &db, &center).iter().any(|g| entries(g).contains(&Entry::Symbol("user:scroll".into()))));
    center.query = "Renamed".into();
    let renamed = cache.get(&prj, &db, &center);
    assert_eq!(entries(&renamed[0]), [Entry::Symbol("user:scroll".into())]);
    prj.parts.push(Part { number: "local".into(), ..Default::default() });
    let local = cache.get(&prj, &db, &center);
    assert!(!Arc::ptr_eq(&local, &renamed));
    db.push(Part { number: "global".into(), ..Default::default() });
    let catalog = cache.get(&prj, &db, &center);
    assert!(!Arc::ptr_eq(&catalog, &local));
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        assert!(!Arc::ptr_eq(&catalog, &cache.get(&prj, &db, &center)));
    });
    let replacement = Project::default();
    assert!(cache.get(&replacement, &db, &center).is_empty());
}

#[test]
fn unplaced_results_are_reused_and_invalidated_by_edits_undo_replacement_and_catalog() {
    use openecraft_core::{history::History, model::potentials::PotentialDef};
    let mut prj = Project::default();
    let mut history = History::new(&prj);
    let mut db = PartsDb::new(vec![]);
    let mut cache = UnplacedCache::default();
    let original = cache.get(&prj, &db, history.rev).to_vec();
    let allocation = cache.entries.as_ptr();
    assert_eq!(cache.get(&prj, &db, history.rev).as_ptr(), allocation);
    prj.potentials.push(PotentialDef { name: "+48V".into(), ..Default::default() });
    commit(&mut history, &prj);
    assert!(cache.get(&prj, &db, history.rev).iter().any(|u| u.label == "+48V"));
    history.undo(&mut prj);
    assert_eq!(cache.get(&prj, &db, history.rev), original);
    history.redo(&mut prj);
    assert!(cache.get(&prj, &db, history.rev).iter().any(|u| u.label == "+48V"));
    // Session::replace advances the history revision even for a new project.
    assert_eq!(cache.get(&Project::default(), &db, history.rev + 1), original);
    prj.devices.insert("-K99".into(), openecraft_core::model::DeviceData {
        parts: vec![openecraft_core::parts::PartRef { number: "catalog-relay".into(), ..Default::default() }],
        ..Default::default()
    });
    commit(&mut history, &prj);
    assert!(!cache.get(&prj, &db, history.rev).iter().any(|u| u.tag == "-K99"));
    db.push(openecraft_core::parts::Part {
        number: "catalog-relay".into(),
        functions: vec![openecraft_core::parts::FunctionTemplate::new(openecraft_core::parts::FnKind::No, "13 14")],
        ..Default::default()
    });
    assert!(cache.get(&prj, &db, history.rev).iter().any(|u| u.tag == "-K99" && u.pins == ["13", "14"]));
    assert_eq!(cache.key.as_ref().unwrap().2, db);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        cache.get(&prj, &db, history.rev);
        assert_eq!(cache.key.as_ref().unwrap().1, openecraft_i18n::Lang::De);
    });
}

#[test]
fn card_variants_form_one_loose_entry_or_one_catalog_device() {
    use openecraft_core::{
        parts::Part,
        symbols::{Func, PlcChannel},
        symlib::UserSymbol,
    };
    let mut p = Project::default();
    let mut part = Part { number: "BEC.EL1008".into(), ..Default::default() };
    for i in 0..8 {
        let key = format!("user:ema:EL1008:1:{i}");
        let channel = PlcChannel {
            family: "EL1008".into(),
            input: true,
            index: i,
            designation: format!("Channel {}", i + 1),
            address: String::new(),
            function_text: String::new(),
            analog: None,
            digital_terminal: None,
        };
        p.symbols.push(UserSymbol { key: key.clone(), func: Func::Plc, plc_channel: Some(channel), ..Default::default() });
        part.eplan_variants.push(serde_json::json!({"symbol":{"key":key,"plc_channel":{}}}).into());
    }
    p.symbols.push(UserSymbol { key: "user:ema:EL1008:4:0".into(), ..Default::default() });
    part.eplan_variants.push(serde_json::json!({"symbol":{"key":"user:ema:EL1008:4:0"}}).into());
    let mut db = PartsDb::new(vec![]);
    let loose = listed_user_symbols(&p, &db);
    assert_eq!(loose.len(), 1);
    assert_eq!(loose[0].key, "user:ema:EL1008:1:0");
    db.push(part);
    assert!(listed_user_symbols(&p, &db).is_empty());
}

#[test]
fn keys_round_trip() {
    for e in [Entry::Symbol("coil".into()), Entry::Macro("Motor star-delta".into()), Entry::Part("3RT2016:1BB41".into())] {
        assert_eq!(Entry::from_key(&e.key()), Some(e));
    }
    assert_eq!(Entry::from_key("symbol:"), None);
    assert_eq!(Entry::from_key("rocket:x"), None);
    assert_eq!(Entry::from_key("nonsense"), None);
}

#[test]
fn recent_entries_come_first_and_are_limited() {
    let mut ic = InsertCenter::default();
    for i in 0..25 {
        ic.used(&Entry::Symbol(format!("s{i}")));
    }
    assert_eq!(ic.recent.len(), RECENT);
    assert_eq!(ic.recent[0], "symbol:s24");
    ic.used(&Entry::Symbol("s10".into()));
    assert_eq!(ic.recent[0], "symbol:s10");
    assert_eq!(ic.recent.iter().filter(|k| *k == "symbol:s10").count(), 1);
}

#[test]
fn favorites_toggle_and_are_exchanged() {
    let mut ic = InsertCenter::default();
    let coil = Entry::Symbol("coil".into());
    ic.toggle_favorite(&coil);
    assert!(ic.is_favorite(&coil));
    ic.toggle_favorite(&Entry::Macro("M1".into()));
    let json = ic.favorites_json();
    ic.toggle_favorite(&coil);
    assert!(!ic.is_favorite(&coil));
    assert_eq!(ic.favorites(), vec![Entry::Macro("M1".into())]);
    assert_eq!(ic.import_favorites(&json), Ok(1), "only the coil is new");
    assert!(ic.import_favorites("{").is_err());
}

#[test]
fn search_uses_all_words_and_placeholders() {
    let mut ic = InsertCenter { query: "con no".into(), ..Default::default() };
    assert!(ic.matches(&["Contact NO", "K"]));
    assert!(!ic.matches(&["Contact NC", "K"]));
    ic.query = "c?il".into();
    assert!(ic.matches(&["Relay coil"]));
    ic.query = String::new();
    assert!(ic.matches(&["anything"]));
}

#[test]
fn search_finds_abbreviations_and_synonyms() {
    let mut ic = InsertCenter { query: "RCD".into(), ..Default::default() };
    assert!(ic.matches(&["Residual current device 4-pole", "F"]));
    assert!(!ic.matches(&["Circuit breaker 1-pole", "F"]));
    ic.query = "fi 4-pole".into();
    assert!(ic.matches(&["Residual current device 4-pole", "F"]));
    ic.query = "mcb".into();
    assert!(ic.matches(&["Leitungsschutzschalter B16", "Hager"]));
    // The built-in symbols are found by their abbreviations too.
    ic.query = "RCD".into();
    let nodes = symbol_tree(&Project::default(), &PartsDb::new(vec![]), &ic);
    assert!(nodes.iter().flat_map(entries).any(|e| e == Entry::Symbol("rcd4".into())));
}

fn three_favorites() -> InsertCenter {
    InsertCenter { favorites: vec!["symbol:coil".into(), "macro:M1".into(), "part:P1".into()], ..Default::default() }
}

#[test]
fn a_moved_favorite_keeps_its_place_in_the_storage_json() {
    let mut ic = three_favorites();
    assert!(ic.move_favorite("part:P1", Some("symbol:coil")));
    let stored: InsertCenter = serde_json::from_str(&serde_json::to_string(&ic).unwrap()).unwrap();
    assert_eq!(stored.favorites, ["part:P1", "symbol:coil", "macro:M1"]);
    assert!(ic.move_favorite("part:P1", None));
    assert_eq!(ic.favorites, ["symbol:coil", "macro:M1", "part:P1"]);
    assert!(!ic.move_favorite("part:P9", None), "not a favorite");
    assert!(!ic.move_favorite("part:P1", Some("part:P9")), "before one that is no favorite");
}

#[test]
fn moving_the_first_favorite_up_and_the_last_down_changes_nothing() {
    let mut ic = three_favorites();
    let keys = ic.favorites.clone();
    assert_eq!(openecraft_core::model::list_step(&keys, 0, true), None);
    assert_eq!(openecraft_core::model::list_step(&keys, 2, false), None);
    // The step of the menu: the last one down is the end it is at already.
    assert!(!ic.move_favorite("part:P1", None));
    assert!(!ic.move_favorite("symbol:coil", Some("symbol:coil")));
    assert_eq!(ic, three_favorites());
}

#[test]
fn export_and_import_keep_the_order() {
    let mut ic = three_favorites();
    ic.move_favorite("macro:M1", Some("symbol:coil"));
    let json = ic.favorites_json();
    let mut other = InsertCenter::default();
    assert_eq!(other.import_favorites(&json), Ok(3));
    assert_eq!(other.favorites, ["macro:M1", "symbol:coil", "part:P1"]);
}

/// #593 review: the steps went over favorites the Insert center does not show (a symbol of
/// another project, a part not reachable), so a click changed nothing visible.
#[test]
fn favorites_step_over_the_shown_ones_and_the_hidden_ones_keep_their_place() {
    let mut ic = InsertCenter { favorites: vec!["symbol:A".into(), "symbol:X".into(), "symbol:B".into()], ..Default::default() };
    let shown = |ic: &InsertCenter| ic.shown_favorites(|e| *e != Entry::Symbol("X".into())).iter().map(Entry::key).collect::<Vec<_>>();
    let keys = shown(&ic);
    assert_eq!(keys, ["symbol:A", "symbol:B"]);
    assert_eq!(openecraft_core::model::list_step(&keys, 1, false), None, "B is the last one shown");
    let (key, before) = openecraft_core::model::list_step(&keys, 1, true).unwrap();
    assert!(ic.move_favorite(&key, before.as_deref()));
    assert_eq!(shown(&ic), ["symbol:B", "symbol:A"]);
    assert_eq!(ic.favorites, ["symbol:B", "symbol:A", "symbol:X"]);
    let (key, before) = openecraft_core::model::list_step(&shown(&ic), 0, false).unwrap();
    assert!(ic.move_favorite(&key, before.as_deref()));
    assert_eq!(shown(&ic), ["symbol:A", "symbol:B"]);
    assert!(ic.favorites.contains(&"symbol:X".to_string()));
}

/// Makes what `prj` changed since the committed project one step of `h`, as the typed ops of the change.
fn commit(h: &mut openecraft_core::history::History, prj: &Project) -> bool {
    let ops = openecraft_core::engine::diff(h.committed(), prj).into_iter().map(openecraft_core::engine::Op::Typed).collect();
    h.track_ops(prj, ops, "")
}

#[test]
fn builtin_tree_has_the_paths_of_the_insert_center() {
    // The symbol editor's *Copy built-in…* finds a symbol where the Insert center shows it.
    let center = InsertCenter::default();
    let heater = Entry::Symbol("heater".into());
    let all = symbol_tree(&Project::default(), &no_parts(), &center);
    let builtin = builtin_symbol_tree(&center, &[]);
    assert_eq!(path_of(&builtin, &heater), path_of(&all, &heater));
    assert!(path_of(&builtin, &heater).is_some_and(|p| p.iter().any(|s| s == "1.180.10")));
    let center = InsertCenter { query: "heating".into(), ..Default::default() };
    let found: Vec<Entry> = builtin_symbol_tree(&center, &[]).iter().flat_map(entries).collect();
    assert!(found.contains(&heater) && found.iter().all(|e| matches!(e, Entry::Symbol(_))));
}

#[test]
fn the_copy_of_a_built_in_symbol_is_listed_beside_it() {
    let mut prj = Project::default();
    let mut copy = openecraft_core::symlib::from_def(openecraft_core::symbols::builtin("heater").unwrap(), &prj.symbols);
    copy.name = "Heater 1 kW".into();
    let key = copy.key.clone();
    prj.symbols.push(copy);
    let tree = builtin_symbol_tree(&InsertCenter::default(), &prj.symbols);
    let heater = Entry::Symbol("heater".into());
    assert_eq!(path_of(&tree, &Entry::Symbol(key.clone())), path_of(&tree, &heater));
    let center = InsertCenter { query: "1 kW".into(), ..Default::default() };
    let found: Vec<Entry> = builtin_symbol_tree(&center, &prj.symbols).iter().flat_map(entries).collect();
    assert!(found.contains(&Entry::Symbol(key)));
}

#[test]
fn a_project_symbol_shows_its_item_number_and_is_found_by_it() {
    let mut prj = user_project();
    prj.symbols.iter_mut().find(|u| u.key == "user:valve").unwrap().number = "2.10.10.10.0.10.1.A".into();
    let valve = |nodes: &[CatalogNode]| nodes.iter().find(|n| n.prefix == "user:Plant").and_then(|n| n.items.iter().find(|(_, e)| *e == Entry::Symbol("user:valve".into())).cloned());
    let (number, _) = valve(&symbol_tree(&prj, &no_parts(), &InsertCenter::default())).expect("listed in its library");
    assert_eq!(number.map(|n| n.to_string()).as_deref(), Some("2.10.10.10.0.10.1.A"));
    let search = |query: &str| valve(&symbol_tree(&prj, &no_parts(), &InsertCenter { query: query.into(), ..Default::default() }));
    assert!(search("2.10.10").is_some(), "found by the start of its number");
    assert!(search("2.20.10").is_none());
}
