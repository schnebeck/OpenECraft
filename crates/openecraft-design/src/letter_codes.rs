//! Letter codes of device tags (IEC 81346-2): the letters of `-K1`, `-QA1` say what
//! the device is for. Devices are sorted into object classes ([`CLASSES`], and the
//! classes a scheme adds) by the class set for them, the symbol of their main function
//! or the product group of their part ([`device_classes`]); a scheme ([`LetterScheme`])
//! gives the code of every class. The project's scheme gives new devices their letters, the check compares
//! the tags with it and [`convert`] renames the devices of a project into another one.
//!
//! Built in are the main classes and the subclasses of IEC 81346-2:2009, the classes
//! of IEC 81346-2:2019 and the letters of DIN 40719-2 / IEC 61346-2 before them;
//! plugins add schemes of their own (`Registry::letter_schemes`).

use crate::issue::{Issue, Severity};
use crate::model::{Project, SymbolInst};
use crate::parts::FnKind;
use crate::structure::{letters_of, Dt};
use crate::symbols::{Category, ContactKind, Func, SymbolDef};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};

pub use crate::model::structure::LetterScheme;

/// An object class: key, title, its codes in the seven built-in schemes (IEC 81346-2:2009
/// one letter, two letters, IEC 81346-2:2019, DIN 40719-2, GB/T 7159, GOST 2.710, JIS C 0401);
/// further accepted codes after `|`.
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str);

pub static CLASSES: &[Row] = &[
    ("relay", tr_const!("Relay, time relay, counter"), "K", "KF", "KF", "K", "KA|KT", "K|KT", "R|TLR"),
    ("contactor", tr_const!("Contactor"), "Q", "QA", "QA", "K", "KM", "KM", "MC"),
    ("circuit_breaker", tr_const!("Circuit breaker"), "Q|F", "QA|FC", "QA|FC", "Q|F", "QF", "QF", "MCCB|CB"),
    ("miniature_circuit_breaker", tr_const!("Miniature circuit breaker"), "F|Q", "FC|QA", "FC|QA", "F|Q", "QF", "QF", "MCCB|CB"),
    ("motor_protection", tr_const!("Motor protection switch"), "Q|F", "QA|FC", "QA|FC", "Q|F", "QF|QM", "QF", "MCCB|THR"),
    ("overload_relay", tr_const!("Overload relay"), "F", "FC", "FC", "F", "FR", "KK", "THR"),
    ("fuse", tr_const!("Fuse"), "F", "FC", "FC", "F", "FU", "FU", "F"),
    ("residual_current_device", tr_const!("Residual current device"), "F", "FB", "FB", "F", "QF|QR", "QF", "ELCB"),
    ("surge_protection", tr_const!("Surge protective device"), "F|R", "FA|RA", "FA|RA", "F|R", "F|FV", "FV|F", "SPD|LA"),
    ("disconnector", tr_const!("Disconnector, main switch"), "Q", "QB", "QB", "Q", "QS", "QS", "DS"),
    ("soft_starter", tr_const!("Soft starter"), "Q|T", "QA|TA", "QA|TA", "Q|U|A", "U|QS", "U", "SST|U"),
    ("semiconductor_switch", tr_const!("Thyristor, triac, transistor"), "Q|K", "QA|KF", "QA|KF", "V", "VT|VS", "VT|VS", "TR|THY"),
    ("diode", tr_const!("Diode"), "R|F", "RA|FA", "RA|FA", "V", "VD", "VD", "D"),
    ("optocoupler", tr_const!("Optocoupler"), "K|T", "KF|TF", "KF|TF", "V|U", "U|VO", "U", "PC"),
    ("manual_switch", tr_const!("Push button, switch"), "S", "SF", "SJ|SF|SG|SH|SK", "S", "SB|SA", "SB|SA", "PBS|COS|S"),
    ("position_switch", tr_const!("Position switch, proximity sensor"), "B", "BG", "BG", "S|B", "SQ", "SQ", "LS|PRS"),
    ("temperature_sensor", tr_const!("Temperature sensor"), "B", "BT", "BT", "B|S", "BT|ST", "BK|SK", "THS|TS"),
    ("pressure_sensor", tr_const!("Pressure sensor"), "B", "BP", "BP", "B|S", "BP|SP", "BP|SP", "PRS|PS"),
    ("level_sensor", tr_const!("Level sensor"), "B", "BL", "BL", "B|S", "BL|SL", "BL|SL", "FLTS|LS"),
    ("flow_sensor", tr_const!("Flow sensor"), "B", "BF", "BF", "B|S", "BF|SF", "BF|SF", "FLS"),
    ("sensor", tr_const!("Sensor, measuring transducer"), "B", "B", "B", "B", "B", "B", "SE|B"),
    ("smoke_detector", tr_const!("Smoke detector"), "B", "BF|BQ|BR", "BQ|BR", "B", "B", "B", "SD|B"),
    ("signal_lamp", tr_const!("Signal lamp"), "P", "PF", "PF", "H", "HL", "HL", "PL"),
    ("acoustic_signal", tr_const!("Horn, buzzer, bell"), "P", "PJ", "PJ", "H", "HA", "HA", "BZ|BL"),
    ("meter", tr_const!("Meter"), "P", "PG", "PG", "P", "P", "P", "AM|VM|M"),
    ("motor", tr_const!("Motor"), "M", "MA", "MA", "M", "M", "M", "M|IM"),
    ("linear_motor", tr_const!("Linear motor"), "M", "MA", "MB", "M", "M", "M", "M"),
    ("fan", tr_const!("Fan"), "G|M", "GQ|MA", "GQ|MA", "M", "M", "M", "M|F"),
    ("solenoid", tr_const!("Solenoid"), "M", "MB", "MB", "Y", "YA", "YA", "SOL"),
    ("brake", tr_const!("Brake"), "Q|R", "QL|RL", "RL|QL", "Y", "YB", "YB", "BR|MB"),
    ("clutch", tr_const!("Clutch"), "Q", "Q", "XP|Q", "Y", "YC", "YC", "CL"),
    ("valve", tr_const!("Valve, solenoid valve"), "Q", "QM", "QM", "Y", "YV", "YA", "SV"),
    ("transformer", tr_const!("Transformer"), "T", "TA", "TA", "T", "TC|T", "T", "T|TR"),
    ("current_transformer", tr_const!("Current transformer"), "T|B", "TA|BE", "BC|TA", "T", "TA", "TA", "CT"),
    ("power_supply", tr_const!("Power supply unit"), "T|G", "TB|TA", "TC|TB", "G|T", "G|U", "G|U", "PSU|G"),
    ("converter", tr_const!("Inverter, DC/DC converter, charge controller"), "T", "TB|TA", "TB|TA", "U|T", "U", "U", "INV|U"),
    ("frequency_converter", tr_const!("Frequency converter"), "T", "TA|TB", "TA|TB", "U|T", "U", "U", "INV"),
    ("rectifier", tr_const!("Rectifier"), "T", "TB", "TB", "V|T", "U", "U", "REC"),
    ("battery", tr_const!("Battery"), "G|C", "GB|CC", "GB|CC", "G", "GB", "GB", "BAT"),
    ("pv_generator", tr_const!("PV generator"), "G", "GC", "GC", "G", "G", "G", "PV|G"),
    ("capacitor", tr_const!("Capacitor"), "C", "CA", "CA", "C", "C", "C", "C"),
    ("inductor", tr_const!("Inductor, choke"), "R|C", "RA|CB", "RA|CB", "L", "L", "L", "L"),
    ("resistor", tr_const!("Resistor"), "R", "RA", "RA", "R", "R", "R", "R"),
    ("heater", tr_const!("Heater"), "E", "EB", "EB", "E", "EH", "EK", "H"),
    ("luminaire", tr_const!("Luminaire"), "E", "EA", "EA", "E", "EL", "EL", "LT|L"),
    ("terminal", tr_const!("Terminal strip"), "X", "XD", "XD", "X", "XT", "XT", "TB"),
    ("plug", tr_const!("Plug, socket outlet"), "X", "XD", "XD", "X", "XS|XP", "XS|XP", "CN"),
    ("signal_outlet", tr_const!("Data or antenna outlet"), "X", "XF|XG", "XG|XF", "X", "XS", "XS", "J|CN"),
    ("plc", tr_const!("PLC"), "K|A", "KF|A", "KE|KF|A", "A|K", "A", "A", "PLC"),
    ("cable", tr_const!("Cable"), "W", "WD|WG", "WD|WG", "W", "W", "W", "W"),
];

/// The built-in schemes: name, title, description, column of [`CLASSES`], one letter.
pub static BUILTIN: &[(&str, &str, &str, usize, bool)] = &[
    (
        "iec_81346_2009",
        tr_const!("IEC 81346-2:2009, one letter"),
        tr_const!("Main classes of the edition of 2009, as most schematics use them: -K1 relay, -Q1 contactor, -S1 push button"),
        0,
        true,
    ),
    (
        "iec_81346_2009_two_letters",
        tr_const!("IEC 81346-2:2009, two letters"),
        tr_const!("Subclasses of the edition of 2009: -KF1 relay, -QA1 contactor, -SF1 push button"),
        1,
        false,
    ),
    (
        "iec_81346_2019",
        tr_const!("IEC 81346-2:2019"),
        tr_const!("Classes of the edition of 2019 after the inherent function: -KF1 relay, -QA1 contactor, -SJ1 push button"),
        2,
        false,
    ),
    (
        "din_40719",
        tr_const!("DIN 40719-2 / IEC 61346-2 (older schematics)"),
        tr_const!("Letters before IEC 81346: -K1 relay and contactor, -H1 signal lamp, -V1 diode, -Y1 solenoid valve"),
        3,
        true,
    ),
    (
        "gb_7159",
        tr_const!("GB/T 7159 (China)"),
        tr_const!("Device letters of the Chinese standard, as the GB symbols carry them: -KA1 relay, -KM1 contactor, -QF1 circuit breaker, -SB1 push button"),
        4,
        false,
    ),
    (
        "gost_2_710",
        tr_const!("GOST 2.710 (Russia and the CIS)"),
        tr_const!("Device letters of the ESKD, as the GOST symbols carry them: -K1 relay, -KM1 contactor, -KK1 thermal relay, -SB1 push button"),
        5,
        false,
    ),
    (
        "jis_c_0401",
        tr_const!("JIS C 0401 (Japan)"),
        tr_const!("Device letters of the Japanese standard, as the JIS symbols carry them: -R1 relay, -MC1 contactor, -MCCB1 circuit breaker, -PBS1 push button"),
        6,
        false,
    ),
];

/// The classes of parts by their product subgroup or group (the names of the parts
/// editor and of EPLAN), compared without case; groups that hold devices of several
/// classes (relays and contactors, signal devices) have none.
pub static PART_GROUPS: &[(&str, &str)] = &[
    ("Power contactor", "contactor"),
    ("Relay", "relay"),
    ("Timer relay", "relay"),
    ("Safety relay", "relay"),
    ("Motor protection switch", "motor_protection"),
    ("Circuit breaker", "circuit_breaker"),
    ("Residual current device", "residual_current_device"),
    ("Fuse", "fuse"),
    ("Overload relay", "overload_relay"),
    ("Main switch", "disconnector"),
    ("Surge protection", "surge_protection"),
    ("Pushbutton", "manual_switch"),
    ("Emergency stop", "manual_switch"),
    ("Selector switch", "manual_switch"),
    ("Key switch", "manual_switch"),
    ("Proximity sensor", "position_switch"),
    ("Position switch", "position_switch"),
    ("Pressure switch", "pressure_sensor"),
    ("Temperature switch", "temperature_sensor"),
    ("Level switch", "level_sensor"),
    ("Transmitter", "sensor"),
    ("Indicator lamp", "signal_lamp"),
    ("Horn", "acoustic_signal"),
    ("Ammeter", "meter"),
    ("Voltmeter", "meter"),
    ("Current transformer", "current_transformer"),
    ("Three-phase motor", "motor"),
    ("Single-phase motor", "motor"),
    ("Brake motor", "motor"),
    ("DC motor", "motor"),
    ("Frequency converter", "frequency_converter"),
    ("Soft starter", "soft_starter"),
    ("Power supply", "power_supply"),
    ("Control transformer", "transformer"),
    ("Battery", "battery"),
    ("DC-DC converter", "converter"),
    ("Inverter / charger", "converter"),
    ("Solar charge controller", "converter"),
    ("PV module", "pv_generator"),
    ("Socket outlet", "plug"),
    ("Enclosure heater", "heater"),
    ("Feed-through terminal", "terminal"),
    ("PE terminal", "terminal"),
    ("N terminal", "terminal"),
    ("Disconnect terminal", "terminal"),
    ("Fuse terminal", "terminal"),
    ("Plug connector", "plug"),
    ("Digital input module", "plc"),
    ("Digital output module", "plc"),
    ("Analog input module", "plc"),
    ("Analog output module", "plc"),
    ("CPU", "plc"),
    ("Bus coupler", "plc"),
    ("Solenoid valve", "valve"),
    ("Directional valve", "valve"),
    ("Resistor", "resistor"),
    ("Capacitor", "capacitor"),
    ("Varistor", "surge_protection"),
    ("Diode", "diode"),
    ("Power cable", "cable"),
    ("Control cable", "cable"),
    // Product groups
    ("Terminals", "terminal"),
    ("Plugs", "plug"),
    ("Connectors", "plug"),
    ("Motors", "motor"),
    ("Capacitors", "capacitor"),
    ("Resistors", "resistor"),
    ("Inductors", "inductor"),
    ("Transformers", "transformer"),
    ("PLC", "plc"),
    ("Cables", "cable"),
    ("Valves", "valve"),
    ("Brake", "brake"),
    ("Heating", "heater"),
    ("Light", "luminaire"),
    ("Rectifier", "rectifier"),
    ("Ventilator", "fan"),
];

/// The property of a device that sets its class.
pub const DEVICE_CLASS: &str = "device.letter_class";

/// Title of a built-in class in the current language (the key for another one).
pub fn class_title(class: &str) -> String {
    CLASSES.iter().find(|r| r.0 == class).map_or_else(|| class.to_string(), |r| tr(r.1).to_string())
}

/// Title of a class of the project: a built-in one or one of its scheme.
pub fn class_title_in(prj: &Project, class: &str) -> String {
    if CLASSES.iter().any(|r| r.0 == class) {
        return class_title(class);
    }
    scheme(prj).and_then(|s| s.classes.get(class).filter(|t| !t.is_empty()).cloned()).unwrap_or_else(|| class.to_string())
}

/// The classes a device of the project can have (key, title): the built-in ones and
/// the ones its scheme adds.
pub fn classes(prj: &Project) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = CLASSES.iter().map(|r| (r.0.to_string(), tr(r.1).to_string())).collect();
    if let Some(s) = scheme(prj) {
        for (key, title) in &s.classes {
            if !v.iter().any(|c| c.0 == *key) {
                v.push((key.clone(), if title.is_empty() { key.clone() } else { title.clone() }));
            }
        }
    }
    v
}

/// The class of a part by its product subgroup, else its product group.
pub fn class_of_part(part: &openecraft_parts::Part) -> Option<&'static str> {
    let find = |name: &str| PART_GROUPS.iter().find(|g| g.0.eq_ignore_ascii_case(name.trim())).map(|g| g.1);
    find(&part.subgroup).or_else(|| find(&part.group))
}

/// The class of the devices of a symbol: the one of a user symbol, else the built-in one.
pub fn symbol_class(prj: &Project, def: &SymbolDef) -> Option<String> {
    let own = prj.symbols.iter().find(|u| u.key == def.key).map(|u| u.class.trim()).filter(|c| !c.is_empty());
    own.map(str::to_string).or_else(|| class_of_symbol(def).map(str::to_string))
}

/// The built-in schemes with their codes.
pub fn builtin() -> Vec<LetterScheme> {
    BUILTIN.iter().map(|&(name, title, description, column, one_letter)| builtin_scheme(name, title, description, column, one_letter)).collect()
}

fn builtin_scheme(name: &str, title: &str, description: &str, column: usize, one_letter: bool) -> LetterScheme {
    let codes = CLASSES.iter().map(|r| (r.0.to_string(), [r.2, r.3, r.4, r.5, r.6, r.7, r.8][column].to_string())).collect();
    LetterScheme { name: name.into(), title: title.into(), description: description.into(), codes, classes: BTreeMap::new(), one_letter }
}

/// The scheme with its codes: a built-in one stored by its name is completed.
pub fn resolve(s: &LetterScheme) -> LetterScheme {
    if !s.codes.is_empty() {
        return s.clone();
    }
    BUILTIN.iter().find(|b| b.0 == s.name).map_or_else(|| s.clone(), |&(name, title, description, column, one)| builtin_scheme(name, title, description, column, one))
}

/// The scheme of the project with its codes; None without one.
pub fn scheme(prj: &Project) -> Option<LetterScheme> {
    prj.structures.letters.as_ref().map(resolve)
}

/// What the project stores of a scheme: a built-in one by its name.
pub fn stored(s: &LetterScheme) -> LetterScheme {
    if BUILTIN.iter().any(|b| b.0 == s.name) {
        LetterScheme { name: s.name.clone(), ..Default::default() }
    } else {
        s.clone()
    }
}

/// Title of a scheme in the current language.
pub fn title(s: &LetterScheme) -> String {
    match BUILTIN.iter().find(|b| b.0 == s.name) {
        Some(b) => tr(b.1).to_string(),
        None if s.title.is_empty() && s.name == OWN => tr("Letter codes of the project").to_string(),
        None if s.title.is_empty() => s.name.clone(),
        None => s.title.clone(),
    }
}

/// Description of a scheme in the current language.
pub fn description(s: &LetterScheme) -> String {
    match BUILTIN.iter().find(|b| b.0 == s.name) {
        Some(b) => tr(b.2).to_string(),
        None if s.description.is_empty() && s.name == OWN => tr("The codes set class by class for this project; a project template passes them on").to_string(),
        None => s.description.clone(),
    }
}

/// Name of the scheme a project has of its own, its codes set class by class ([`set_code`]).
pub const OWN: &str = "project";

/// A code as a scheme keeps it: letters A to Z, further accepted codes after `|` (a comma
/// is read as `|` too); empty for none.
pub fn check_code(code: &str) -> Result<String, String> {
    let codes: Vec<String> = code.split(['|', ',']).map(|c| c.trim().to_ascii_uppercase()).filter(|c| !c.is_empty()).collect();
    if let Some(bad) = codes.iter().find(|c| !c.chars().all(|ch| ch.is_ascii_uppercase())) {
        return Err(tr_fmt!("A letter code has the letters A to Z only: {}", bad));
    }
    Ok(codes.join("|"))
}

/// Sets the code of a class in the project's scheme, or clears it (`None` or empty: its
/// devices get the letters of their symbols). The scheme becomes the project's own
/// ([`OWN`]), starting with the codes of the one chosen before; without a code left the
/// project has no scheme. Devices keep their tags ([`convert`] renames them). Returns
/// the code set.
pub fn set_code(prj: &mut Project, class: &str, code: Option<&str>) -> Result<Option<String>, String> {
    let class = class.trim();
    if !classes(prj).iter().any(|c| c.0 == class) {
        return Err(tr_fmt!("Unknown letter-code class: {}", class));
    }
    let code = code.map(check_code).transpose()?.filter(|c| !c.is_empty());
    let current = scheme(prj);
    if current.as_ref().and_then(|s| s.codes.get(class)) == code.as_ref() {
        return Ok(code);
    }
    let mut s = match current {
        Some(s) if s.name == OWN => s,
        Some(s) => LetterScheme { name: OWN.into(), codes: s.codes, classes: s.classes, one_letter: s.one_letter, ..Default::default() },
        None => LetterScheme { name: OWN.into(), ..Default::default() },
    };
    match &code {
        Some(c) => s.codes.insert(class.to_string(), c.clone()),
        None => s.codes.remove(class),
    };
    prj.structures.letters = (!s.codes.is_empty() || !s.classes.is_empty()).then_some(s);
    Ok(code)
}

/// A class with the letters its built-in symbols have and its code in the project's scheme.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeRow {
    pub class: String,
    pub title: String,
    /// Letters of the built-in symbols of the class, separated by `|`.
    pub symbols: String,
    /// Code in the project's scheme, further accepted ones after `|`.
    pub code: Option<String>,
}

/// The letters of the symbols `defs` by their class, separated by `|`.
fn letters_of_classes<'a>(defs: impl Iterator<Item = &'a SymbolDef>) -> BTreeMap<&'static str, String> {
    let mut letters: BTreeMap<&'static str, Vec<&'static str>> = BTreeMap::new();
    for d in defs {
        if let Some(class) = class_of_symbol(d) {
            let v = letters.entry(class).or_default();
            if !v.contains(&d.letter) {
                v.push(d.letter);
            }
        }
    }
    letters.into_iter().map(|(class, v)| (class, v.join("|"))).collect()
}

/// The letters of the classes as the project's standards draw them: without a list of standards
/// those of the first drawings, read once; with one, those of the drawings the list gives, kept
/// while the list and its pins stay the same (the Structure pane asks every frame), for a few
/// lists at once (projects in several windows). They read the shipped symbols only, which do
/// not change while the program runs, so the list is all they depend on.
pub fn letters_of_standards(prj: &Project) -> Arc<BTreeMap<&'static str, String>> {
    static PLAIN: OnceLock<Arc<BTreeMap<&'static str, String>>> = OnceLock::new();
    type Listed = (Vec<String>, BTreeMap<String, String>, Arc<BTreeMap<&'static str, String>>);
    static LISTED: Mutex<Vec<Listed>> = Mutex::new(Vec::new());
    const KEPT: usize = 8;
    let table = prj.symbol_table();
    let Some(standards) = table.standards.as_deref() else {
        return PLAIN.get_or_init(|| Arc::new(letters_of_classes(crate::symbols::library().iter()))).clone();
    };
    let find = |cache: &[Listed]| cache.iter().find(|(list, pins, _)| *list == standards.list && *pins == standards.pins).map(|(_, _, letters)| letters.clone());
    if let Some(letters) = find(&LISTED.lock().unwrap_or_else(|e| e.into_inner())) {
        return letters;
    }
    let drawn: Vec<_> = crate::symbols::library().iter().filter_map(|d| table.get(d.key)).collect();
    let letters = Arc::new(letters_of_classes(drawn.iter().map(|d| &**d)));
    let mut cache = LISTED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(letters) = find(&cache) {
        return letters;
    }
    if cache.len() == KEPT {
        cache.remove(0);
    }
    cache.push((standards.list.clone(), standards.pins.clone(), letters.clone()));
    letters
}

/// The classes of the project with the letters of their symbols and their codes.
pub fn code_rows(prj: &Project) -> Vec<CodeRow> {
    let letters = letters_of_standards(prj);
    let s = scheme(prj);
    classes(prj)
        .into_iter()
        .map(|(class, title)| {
            let code = s.as_ref().and_then(|s| s.codes.get(&class)).cloned();
            CodeRow { symbols: letters.get(class.as_str()).cloned().unwrap_or_default(), code, class, title }
        })
        .collect()
}

/// The first code of a class in a scheme, the one new devices get.
pub fn code<'a>(s: &'a LetterScheme, class: &str) -> Option<&'a str> {
    s.codes.get(class).and_then(|c| c.split('|').map(str::trim).find(|c| !c.is_empty()))
}

/// The letters of a tag fit the codes of a class: equal to one of them, or a coarser
/// (`Q` for `QA`) or finer (`QAA` for `QA`) level of it.
pub fn fits(codes: &str, letters: &str) -> bool {
    !letters.is_empty() && codes.split('|').map(str::trim).filter(|c| !c.is_empty()).any(|c| c.starts_with(letters) || letters.starts_with(c))
}

/// Symbols of the national sets keep their national letters.
fn national(def: &SymbolDef) -> bool {
    matches!(def.category, Category::Gb | Category::Gost | Category::Jis)
}

/// The class of a symbol: the one its shipped file names (the Swiss terminals that of the IEC
/// terminals they are drawn like), else that of its function kind ([`class_of_kind`]); None for
/// symbols of no class (contacts, graphics, fluid and process components, user symbols).
pub fn class_of_symbol(def: &SymbolDef) -> Option<&'static str> {
    if national(def) || !def.library.is_empty() {
        return None;
    }
    let key = crate::symbols::iec_equivalent(def.key).unwrap_or(def.key);
    crate::symbols::shipped_class(key).or_else(|| class_of_kind(def))
}

/// The class of a shipped symbol whose file names none, by its function kind and its letter.
fn class_of_kind(def: &SymbolDef) -> Option<&'static str> {
    let letter = def.letter;
    Some(match crate::parts::kind_of_symbol(def.key)? {
        FnKind::PushbuttonNo | FnKind::PushbuttonNc | FnKind::SwitchNo | FnKind::SwitchNc if letter.starts_with('S') => "manual_switch",
        FnKind::Sensor | FnKind::SensorNc | FnKind::Transmitter if letter.starts_with('B') => "sensor",
        FnKind::Coil if letter == "K" => "relay",
        FnKind::Fuse | FnKind::Fuse3 => "fuse",
        FnKind::Breaker1 | FnKind::Breaker2 => "miniature_circuit_breaker",
        FnKind::Breaker3 | FnKind::Breaker4 => "circuit_breaker",
        FnKind::ResidualCurrent => "residual_current_device",
        FnKind::SurgeProtection => "surge_protection",
        FnKind::MotorProtection => "motor_protection",
        FnKind::Overload => "overload_relay",
        FnKind::Disconnector3 | FnKind::Disconnector4 => "disconnector",
        FnKind::Motor3 | FnKind::Motor1 | FnKind::MotorDc => "motor",
        FnKind::FrequencyConverter => "frequency_converter",
        FnKind::SoftStarter => "soft_starter",
        FnKind::Heater => "heater",
        FnKind::Meter => "meter",
        FnKind::Transformer => "transformer",
        FnKind::CurrentTransformer => "current_transformer",
        FnKind::Battery => "battery",
        FnKind::PvGenerator => "pv_generator",
        FnKind::Terminal => "terminal",
        FnKind::PlugPin | FnKind::SocketOutlet => "plug",
        FnKind::PlcInput | FnKind::PlcOutput | FnKind::PlcAnalogInput | FnKind::PlcAnalogOutput => "plc",
        _ => return None,
    })
}

/// The letters new devices of a class get: the code of the project's scheme, else
/// `fallback` (only its first letter in a scheme of one letter).
pub fn letter_for(prj: &Project, class: Option<&str>, fallback: &str) -> String {
    let Some(s) = scheme(prj) else { return fallback.to_string() };
    match class.and_then(|c| code(&s, c)) {
        Some(c) => c.to_string(),
        None if s.one_letter => fallback.chars().take(1).collect(),
        None => fallback.to_string(),
    }
}

/// The letters a new device of a symbol gets.
pub fn letter(prj: &Project, def: &SymbolDef) -> String {
    if national(def) {
        return def.letter.to_string();
    }
    letter_for(prj, symbol_class(prj, def).as_deref(), def.letter)
}

/// Where a device has its class from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Set for the device ([`DEVICE_CLASS`]).
    Device,
    /// The symbol of its main function (a user symbol's class or a built-in one).
    Symbol,
    /// The product group of its part.
    Part,
    Cable,
}

impl Source {
    /// Name in commands.
    pub fn key(self) -> &'static str {
        match self {
            Source::Device => "device",
            Source::Symbol => "symbol",
            Source::Part => "part",
            Source::Cable => "cable",
        }
    }
}

/// A device with its class, where it comes from and the place of a symbol of the
/// device (page index, item id; none for a device without symbol).
#[derive(Clone, Debug, PartialEq)]
pub struct Classified {
    pub class: String,
    pub target: Option<(usize, u64)>,
    pub source: Source,
}

/// The class set for a device, if any.
pub fn device_class(prj: &Project, tag: &str) -> Option<String> {
    prj.device_own(tag, DEVICE_CLASS).map(|c| c.trim().to_string()).filter(|c| !c.is_empty())
}

/// The classes of the devices of the project, by tag: the class set for the device,
/// else the one of the symbol of its main function (else a PLC, terminal or plug
/// function, else an overview; a relay with main contacts is a contactor), else the one
/// of its part. Cables are of the class `cable`.
pub fn device_classes(prj: &Project) -> BTreeMap<String, Classified> {
    classify(prj, None)
}

/// The class of one device ([`device_classes`]).
pub fn class_of_device(prj: &Project, tag: &str) -> Option<Classified> {
    classify(prj, Some(tag)).remove(tag)
}

fn classify(prj: &Project, only: Option<&str>) -> BTreeMap<String, Classified> {
    let wanted = |tag: &str| !tag.is_empty() && only.is_none_or(|t| t == tag);
    let own: BTreeMap<&str, &str> = prj.symbols.iter().map(|u| (u.key.as_str(), u.class.trim())).filter(|u| !u.1.is_empty()).collect();
    let mut best: BTreeMap<String, (u8, Classified)> = BTreeMap::new();
    let mut first: BTreeMap<&str, (usize, u64)> = BTreeMap::new();
    let mut main_contacts: BTreeSet<&str> = BTreeSet::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for s in pg.symbols.iter().filter(|s| wanted(&s.tag)) {
            first.entry(&s.tag).or_insert((pi, s.id));
            let Some(def) = prj.symbol(&s.sym) else { continue };
            if s.func(&def) == Func::Aux(ContactKind::MainNo) {
                main_contacts.insert(&s.tag);
            }
            let rank = match s.func(&def) {
                Func::Main { .. } => 0,
                Func::Plc | Func::Terminal | Func::Plug(_) => 1,
                Func::Overview => 2,
                _ => continue,
            };
            let Some(class) = own.get(def.key).copied().or_else(|| class_of_symbol(&def)) else { continue };
            if best.get(&s.tag).is_none_or(|(r, _)| rank < *r) {
                best.insert(s.tag.clone(), (rank, Classified { class: class.to_string(), target: Some((pi, s.id)), source: Source::Symbol }));
            }
        }
    }
    let mut out: BTreeMap<String, Classified> = best
        .into_iter()
        .map(|(tag, (_, mut c))| {
            if c.class == "relay" && main_contacts.contains(tag.as_str()) {
                c.class = "contactor".into();
            }
            (tag, c)
        })
        .collect();
    for (tag, d) in prj.devices.iter().filter(|(t, _)| wanted(t)) {
        let target = first.get(tag.as_str()).copied();
        if let Some(class) = device_class(prj, tag) {
            out.insert(tag.clone(), Classified { class: class.to_string(), target, source: Source::Device });
        } else if !out.contains_key(tag) {
            if let Some(class) = d.parts.iter().find_map(|r| crate::parts::project_part(prj, &r.number).and_then(|p| class_of_part(&p))) {
                out.insert(tag.clone(), Classified { class: class.to_string(), target, source: Source::Part });
            }
        }
    }
    for c in prj.cables.iter().filter(|c| wanted(&c.tag)) {
        out.entry(c.tag.clone()).or_insert(Classified { class: "cable".into(), target: None, source: Source::Cable });
    }
    out
}

/// Devices whose letters do not fit the project's scheme (none without a scheme) and
/// devices of a class the project does not know.
pub fn problems(prj: &Project) -> Vec<Issue> {
    let s = scheme(prj);
    let known: BTreeSet<String> = classes(prj).into_iter().map(|c| c.0).collect();
    let mut v = Vec::new();
    for (tag, c) in device_classes(prj) {
        if !known.contains(&c.class) {
            v.push(crate::issue!(Severity::Warning, c.target, "{}: there is no letter-code class {}", tag, c.class));
            continue;
        }
        let Some(s) = &s else { continue };
        let (Some(codes), Some(letters)) = (s.codes.get(&c.class), letters_of(&Dt::parse(&tag).name)) else { continue };
        if !fits(codes, &letters) {
            let want = code(s, &c.class).unwrap_or_default();
            v.push(crate::issue!(Severity::Warning, c.target, "{}: the class {} has the letter code {} in {}", tag, class_title_in(prj, &c.class), want, title(s)));
        }
    }
    v
}

/// The tag of a device with other letters: `-K1` → `-QA1`, `=A1-1K2` → `=A1-1QA2`.
pub fn with_letters(tag: &str, letters: &str) -> String {
    let mut dt = Dt::parse(tag);
    let Some(old) = letters_of(&dt.name) else { return tag.to_string() };
    let body = dt.name.trim_start_matches('-');
    let digits = body.len() - body.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &body[digits + old.len()..];
    dt.name = format!("-{}{letters}{rest}", &body[..digits]);
    dt.tag()
}

/// Renames the devices whose letters do not fit `to` into the codes of their class
/// there and makes `to` the scheme of the project. A tag that is taken gets the next
/// free number. Returns the renames (old, new tag).
pub fn convert(prj: &mut Project, to: &LetterScheme) -> Result<Vec<(String, String)>, String> {
    let to = resolve(to);
    if to.name.is_empty() {
        return Err(tr("The letter code scheme needs a name").into());
    }
    let plans: Vec<(String, String)> = device_classes(prj)
        .into_iter()
        .filter_map(|(tag, c)| {
            let (codes, want, letters) = (to.codes.get(&c.class)?, code(&to, &c.class)?, letters_of(&Dt::parse(&tag).name)?);
            (!fits(codes, &letters)).then(|| (tag, want.to_string()))
        })
        .collect();
    let leaving: BTreeSet<&str> = plans.iter().map(|(t, _)| t.as_str()).collect();
    let released = crate::model::released::Refusal::of(prj, prj.pages.iter().filter(|pg| pg.symbols.iter().any(|s: &SymbolInst| leaving.contains(s.tag.as_str()))).map(|pg| pg.id));
    if !released.is_empty() {
        return Err(released.refuse());
    }
    let existing = crate::structure::device_tags(prj);
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut renames: Vec<(String, String)> = Vec::new();
    for (tag, want) in &plans {
        let mut new = with_letters(tag, want);
        if taken.contains(&new) || (existing.contains(&new) && !leaving.contains(new.as_str())) {
            let mut reserved = taken.clone();
            reserved.extend(existing.iter().cloned());
            new = prj.next_tag_reserved(&Dt::parse(tag).structure(), want, &reserved);
        }
        taken.insert(new.clone());
        renames.push((tag.clone(), new));
    }
    // Through names of their own first, so that renames into each other's tags do not merge devices.
    let tmp = |i: usize| format!("-~letter_codes~{i}");
    for (i, (from, _)) in renames.iter().enumerate() {
        crate::ops::rename_device(prj, from, &tmp(i));
    }
    for (i, (_, to)) in renames.iter().enumerate() {
        crate::ops::rename_device(prj, &tmp(i), to);
    }
    prj.structures.letters = Some(stored(&to));
    Ok(renames)
}
