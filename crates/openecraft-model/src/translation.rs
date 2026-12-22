//! Project texts in several languages (in the spirit of EPLAN's multi-language
//! texts): the texts of the project (function texts, page descriptions, free texts,
//! device and cable descriptions …) are written in the source language; a
//! translation dictionary of the project maps each line to the target languages.
//! Documentation is put out per language: [`with_language`] translates the project
//! texts and generates the reports, title blocks and check messages in that
//! language, too, if the UI knows it.

use openecraft_i18n::{tr, Lang};
use crate::model::prop_value::PropValue;
use crate::model::Project;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::RwLock;
pub use crate::model::translation::Languages;

impl Default for Languages {
    fn default() -> Self {
        Languages { source: "en".into(), targets: Vec::new(), dictionary: BTreeMap::new(), machine: BTreeMap::new() }
    }
}

impl Languages {
    pub fn is_default(&self) -> bool {
        *self == Languages::default()
    }

    /// Source and target languages.
    pub fn all(&self) -> Vec<String> {
        std::iter::once(self.source.clone()).chain(self.targets.iter().cloned()).collect()
    }

    /// Whether the translation of `line` into `lang` was made by a machine and not set by a person since.
    pub fn is_machine(&self, line: &str, lang: &str) -> bool {
        self.machine.get(line.trim()).is_some_and(|l| l.contains(lang))
    }

    /// [`set`] on the languages alone.
    pub fn set(&mut self, line: &str, lang: &str, translation: &str) {
        unmark(&mut self.machine, line, lang);
        let entry = self.dictionary.entry(line.trim().to_string()).or_default();
        if translation.trim().is_empty() {
            entry.remove(lang);
        } else {
            entry.insert(lang.to_string(), translation.trim().to_string());
        }
    }

    pub fn lookup(&self, line: &str, lang: &str) -> Option<&str> {
        self.dictionary.get(line.trim())?.get(lang).map(String::as_str).filter(|t| !t.trim().is_empty())
    }

    /// A text in `lang`: every line with a translation is replaced, the others stay.
    pub fn translate(&self, text: &str, lang: &str) -> String {
        if lang == self.source || !text.chars().any(char::is_alphabetic) {
            return text.to_string();
        }
        text.split('\n')
            .map(|line| match self.lookup(line, lang) {
                Some(t) => {
                    let indent = &line[..line.len() - line.trim_start().len()];
                    format!("{indent}{t}")
                }
                None => line.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Normalized language code: lower case, `de_DE` → `de-de`; None if it is no code.
pub fn normalize_code(code: &str) -> Option<String> {
    let c = code.trim().to_ascii_lowercase().replace('_', "-");
    let mut parts = c.split('-');
    let primary = parts.next()?;
    // Two letters must be a language of ISO 639-1; three letters are ISO 639-2 / 3.
    let known = primary.len() == 3 || ISO_639_1.contains(&primary);
    let ok = known && (2..=3).contains(&primary.len()) && primary.chars().all(|ch| ch.is_ascii_lowercase()) && parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|ch| ch.is_ascii_alphanumeric()));
    ok.then_some(c)
}

/// The two-letter language codes of ISO 639-1.
pub const ISO_639_1: &[&str] = &[
    "aa", "ab", "ae", "af", "ak", "am", "an", "ar", "as", "av", "ay", "az", "ba", "be", "bg", "bh", "bi", "bm", "bn", "bo", "br", "bs", "ca", "ce", "ch", "co", "cr",
    "cs", "cu", "cv", "cy", "da", "de", "dv", "dz", "ee", "el", "en", "eo", "es", "et", "eu", "fa", "ff", "fi", "fj", "fo", "fr", "fy", "ga", "gd", "gl", "gn", "gu",
    "gv", "ha", "he", "hi", "ho", "hr", "ht", "hu", "hy", "hz", "ia", "id", "ie", "ig", "ii", "ik", "io", "is", "it", "iu", "ja", "jv", "ka", "kg", "ki", "kj", "kk",
    "kl", "km", "kn", "ko", "kr", "ks", "ku", "kv", "kw", "ky", "la", "lb", "lg", "li", "ln", "lo", "lt", "lu", "lv", "mg", "mh", "mi", "mk", "ml", "mn", "mr", "ms",
    "mt", "my", "na", "nb", "nd", "ne", "ng", "nl", "nn", "no", "nr", "nv", "ny", "oc", "oj", "om", "or", "os", "pa", "pi", "pl", "ps", "pt", "qu", "rm", "rn", "ro",
    "ru", "rw", "sa", "sc", "sd", "se", "sg", "si", "sk", "sl", "sm", "sn", "so", "sq", "sr", "ss", "st", "su", "sv", "sw", "ta", "te", "tg", "th", "ti", "tk", "tl",
    "tn", "to", "tr", "ts", "tt", "tw", "ty", "ug", "uk", "ur", "uz", "ve", "vi", "vo", "wa", "wo", "xh", "yi", "yo", "za", "zh", "zu",
];

/// Name of a language for menus: the native name of the UI languages, else the code.
pub fn language_name(code: &str) -> String {
    match Lang::from_code(code) {
        Some(l) if l.code() == code => format!("{} ({code})", l.native_name()),
        _ => code.to_string(),
    }
}

/// Where a translatable text of the project is: the kind of its object (`project`, `page`, `symbol`, `text`,
/// `device`, `cable`, `plc_card`, `harness`, `potential`, `pct_loop`, `revision`), its page, its id or tag and the
/// field (`description`, `function_text`, `text` or the key of a property with the Translate flag).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub kind: &'static str,
    pub page: Option<u64>,
    pub object: String,
    pub field: String,
}

fn place(kind: &'static str, page: Option<u64>, object: impl ToString, field: &str) -> Place {
    Place { kind, page, object: object.to_string(), field: field.to_string() }
}

/// The definitions whose values are translated (the Translate flag): the project's own, the built-in ones have none.
fn flagged(prj: &Project) -> impl Iterator<Item = &crate::model::properties::PropDef> {
    prj.property_db.properties.iter().filter(|d| d.translate)
}

/// The key of a value without its index (`key[2]` → `key`).
fn base_key(key: &str) -> &str {
    key.split_once('[').map_or(key, |(base, _)| base)
}

/// The kind, page and name of the objects whose property rows can hold texts, by their hidden id.
fn owners(prj: &Project) -> BTreeMap<u64, (&'static str, Option<u64>, String)> {
    let mut out = BTreeMap::from([(0, ("project", None, String::new()))]);
    for pg in &prj.pages {
        out.insert(pg.id, ("page", Some(pg.id), pg.id.to_string()));
        out.extend(pg.symbols.iter().map(|s| (s.id, ("symbol", Some(pg.id), s.id.to_string()))));
    }
    out.extend(prj.devices.keys().filter_map(|tag| Some((prj.device_id(tag)?, ("device", None, tag.clone())))));
    out.extend(prj.cables.iter().map(|c| (c.id, ("cable", None, c.id.to_string()))));
    out
}

/// Calls `f` for every translatable text of the project with its place.
fn visit(prj: &mut Project, f: &mut dyn FnMut(&mut String, Place)) {
    let keys: BTreeSet<String> = flagged(prj).map(|d| d.key.clone()).collect();
    let rows: Vec<(crate::model::properties::PropId, String)> = flagged(prj).filter(|d| !d.id.is_none()).map(|d| (d.id, d.key.clone())).collect();
    if !rows.is_empty() {
        let owners = owners(prj);
        for (prop, key) in rows {
            let texts: Vec<(u64, u16, String)> = prj.property_rows.of_prop(prop).filter_map(|(o, i, v)| match v {
                PropValue::Text(t) => Some((o, i, t.clone())),
                _ => None,
            }).collect();
            for (object, index, mut text) in texts {
                let (kind, page, name) = owners.get(&object).cloned().unwrap_or(("object", None, object.to_string()));
                let field = if index > 0 { format!("{key}[{index}]") } else { key.clone() };
                let before = text.clone();
                f(&mut text, Place { kind, page, object: name, field });
                if text != before {
                    prj.property_rows.set(object, prop, index, Some(PropValue::Text(text)));
                }
            }
        }
    }
    let values = |values: &mut crate::model::properties::Values, kind: &'static str, page: Option<u64>, object: &str, f: &mut dyn FnMut(&mut String, Place)| {
        for (k, v) in values.iter_mut().filter(|(k, _)| keys.contains(base_key(k))) {
            f(v, place(kind, page, object, k));
        }
    };
    f(&mut prj.info.description, place("project", None, "", "description"));
    values(&mut prj.info.properties, "project", None, "", f);
    for pg in &mut prj.pages {
        let page = Some(pg.id);
        f(&mut pg.description, place("page", page, pg.id, "description"));
        pg.values.edit(|v| values(v, "page", page, &pg.id.to_string(), f));
        for s in &mut pg.symbols {
            f(&mut s.function_text, place("symbol", page, s.id, "function_text"));
            s.values.edit(|v| values(v, "symbol", page, &s.id.to_string(), f));
        }
        pg.texts.iter_mut().for_each(|t| f(&mut t.text, place("text", page, t.id, "text")));
    }
    for (tag, d) in prj.devices.iter_mut() {
        f(&mut d.description, place("device", None, tag, "description"));
        values(&mut d.values, "device", None, tag, f);
    }
    for c in &mut prj.cables {
        f(&mut c.description, place("cable", None, c.id, "description"));
        values(&mut c.values, "cable", None, &c.id.to_string(), f);
    }
    prj.plc_cards.iter_mut().for_each(|(tag, c)| f(&mut c.description, place("plc_card", None, tag, "description")));
    prj.harnesses.iter_mut().for_each(|h| f(&mut h.description, place("harness", None, h.id, "description")));
    prj.potentials.iter_mut().for_each(|p| f(&mut p.description, place("potential", None, &p.name, "description")));
    prj.pct_loops.iter_mut().for_each(|l| f(&mut l.description, place("pct_loop", None, &l.name, "description")));
    prj.revisions.iter_mut().for_each(|r| f(&mut r.description, place("revision", None, &r.name, "description")));
}

/// The translated lines of a text: those with letters, trimmed.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(str::trim).filter(|l| l.chars().any(char::is_alphabetic))
}

/// The lines of the project texts that are translated (with letters), sorted.
pub fn source_lines(prj: &Project) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    visit(&mut prj.clone(), &mut |t, _| out.extend(lines(t).map(String::from)));
    out
}

/// A line of the project texts without a translation into a language, with the places it is used
/// and the translation the system dictionary has for it.
#[derive(Clone, Debug, PartialEq)]
pub struct MissingWord {
    pub text: String,
    pub places: Vec<Place>,
    pub system: Option<String>,
}

/// The missing-word query: the distinct lines of the project texts that have no translation into `lang`,
/// sorted, each with its places. Nothing for the source language.
pub fn missing_words(prj: &Project, lang: &str) -> Vec<MissingWord> {
    if lang == prj.languages.source {
        return Vec::new();
    }
    let mut out: BTreeMap<String, Vec<Place>> = BTreeMap::new();
    visit(&mut prj.clone(), &mut |t, at| {
        for l in lines(t).filter(|l| prj.languages.lookup(l, lang).is_none()) {
            out.entry(l.to_string()).or_default().push(at.clone());
        }
    });
    with_system(|dict| out.into_iter().map(|(text, places)| MissingWord { system: suggestion(dict, &text, &prj.languages.source, lang), text, places }).collect())
}

/// The project with its texts in `lang`.
pub fn translated(prj: &Project, lang: &str) -> Project {
    let mut out = prj.clone();
    if lang != prj.languages.source {
        let langs = prj.languages.clone();
        visit(&mut out, &mut |t, _| *t = langs.translate(t, lang));
    }
    out
}

/// Generates output in `lang`: project texts from the dictionary, generated texts
/// (reports, title blocks) in that language if the UI has it, otherwise in English.
pub fn with_language<R>(prj: &Project, lang: &str, f: impl FnOnce(&Project) -> R) -> R {
    let t = translated(prj, lang);
    match Lang::from_code(lang) {
        Some(l) => openecraft_i18n::with_lang(l, || f(&t)),
        None => openecraft_i18n::with_lang(Lang::En, || f(&t)),
    }
}

/// Source lines without a translation into `lang`.
pub fn missing(prj: &Project, lang: &str) -> Vec<String> {
    if lang == prj.languages.source {
        return Vec::new();
    }
    source_lines(prj).into_iter().filter(|l| prj.languages.lookup(l, lang).is_none()).collect()
}

/// Source line → language code → translation.
pub type Dictionary = BTreeMap<String, BTreeMap<String, String>>;

/// The dictionary shared by all projects of this computer (roadmap 3.11): read by the front end from its file
/// (`openecraft_client::places`), consulted by [`missing_words`]. It never changes the output of a project by
/// itself; [`take_system`] copies its translations into the project.
static SYSTEM: RwLock<Dictionary> = RwLock::new(BTreeMap::new());

thread_local! {
    /// The dictionary of [`with_system_dictionary`], which wins over the installed one on this thread.
    static SYSTEM_OVERRIDE: RefCell<Option<Dictionary>> = const { RefCell::new(None) };
}

/// Puts the system dictionary in place for every project of the program.
pub fn install_system(dict: Dictionary) {
    *SYSTEM.write().unwrap_or_else(|e| e.into_inner()) = dict;
}

/// Runs `f` with the system dictionary in place.
pub fn with_system<R>(f: impl FnOnce(&Dictionary) -> R) -> R {
    SYSTEM_OVERRIDE.with(|o| match &*o.borrow() {
        Some(d) => f(d),
        None => f(&SYSTEM.read().unwrap_or_else(|e| e.into_inner())),
    })
}

/// Runs `f` with `dict` as the system dictionary on this thread alone (tests: the installed one is shared by
/// every thread).
#[doc(hidden)]
pub fn with_system_dictionary<R>(dict: Dictionary, f: impl FnOnce() -> R) -> R {
    let before = SYSTEM_OVERRIDE.with(|o| o.replace(Some(dict)));
    let out = f();
    SYSTEM_OVERRIDE.with(|o| *o.borrow_mut() = before);
    out
}

/// The translation of `line`, a text in the language `source`, into `lang` a dictionary has: of that code, else
/// of a code of the same language (`de` finds `de-de` and the reverse). An entry that has the line as a text of
/// other languages and not of `source` (the language of the first column of its CSV) has none: its line is a
/// word of another language spelt alike.
pub fn suggestion(dict: &Dictionary, line: &str, source: &str, lang: &str) -> Option<String> {
    let line = line.trim();
    let entry = dict.get(line)?;
    let primary = |c: &str| c.split('-').next().unwrap_or(c).to_string();
    let of_line: Vec<&String> = entry.iter().filter(|(_, t)| t.trim() == line).map(|(c, _)| c).collect();
    if !of_line.is_empty() && !of_line.iter().any(|c| primary(c) == primary(source)) {
        return None;
    }
    let usable = |t: &&String| !t.trim().is_empty();
    entry.get(lang).filter(usable).or_else(|| entry.iter().find(|(c, t)| primary(c) == primary(lang) && usable(t)).map(|(_, t)| t)).cloned()
}

/// A line of a dictionary offered while a text is typed, with its translations into the target languages.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub text: String,
    pub translations: BTreeMap<String, String>,
    /// From the system dictionary, not the project's.
    pub system: bool,
}

/// The lines of the project and system dictionaries that match `typed` (case ignored) and have a translation into a
/// target language: those that begin with it first, then those that contain it, each sorted. At most `limit`. A
/// line both have gets the translations of both, the project's winning.
pub fn suggestions(prj: &Project, typed: &str, limit: usize) -> Vec<Suggestion> {
    suggestions_within(prj, typed, limit, None).0
}

/// [`suggestions`] among the lines `within` alone when given: the lines an earlier typed text that `typed` contains
/// matched, so that a longer text does not read the whole dictionaries again. Also gives the lines of both
/// dictionaries that match `typed`, for the next call.
pub fn suggestions_within(prj: &Project, typed: &str, limit: usize, within: Option<&[String]>) -> (Vec<Suggestion>, Vec<String>) {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let matches = |l: &&String| l.to_lowercase().contains(&typed);
    let langs = &prj.languages;
    let mut lines: Vec<String> = Vec::new();
    let mut found: BTreeMap<String, Suggestion> = BTreeMap::new();
    let project: Vec<&String> = match within {
        Some(w) => w.iter().filter(|l| langs.dictionary.contains_key(l.as_str())).collect(),
        None => langs.dictionary.keys().collect(),
    };
    for line in project.into_iter().filter(matches) {
        lines.push(line.clone());
        let translations: BTreeMap<String, String> = langs.targets.iter().filter_map(|t| Some((t.clone(), langs.lookup(line, t)?.to_string()))).collect();
        if !translations.is_empty() {
            found.insert(line.clone(), Suggestion { text: line.clone(), translations, system: false });
        }
    }
    with_system(|dict| {
        let system: Vec<&String> = match within {
            Some(w) => w.iter().filter(|l| dict.contains_key(l.as_str())).collect(),
            None => dict.keys().collect(),
        };
        for line in system.into_iter().filter(matches) {
            lines.push(line.clone());
            let more: BTreeMap<String, String> = langs.targets.iter().filter_map(|t| Some((t.clone(), suggestion(dict, line, &langs.source, t)?))).collect();
            if more.is_empty() {
                continue;
            }
            let s = found.entry(line.trim().to_string()).or_insert_with(|| Suggestion { text: line.trim().to_string(), translations: BTreeMap::new(), system: true });
            for (lang, t) in more {
                s.translations.entry(lang).or_insert(t);
            }
        }
    });
    lines.sort();
    lines.dedup();
    let (mut out, contains): (Vec<Suggestion>, Vec<Suggestion>) = found.into_values().partition(|s| s.text.to_lowercase().starts_with(&typed));
    out.extend(contains);
    out.truncate(limit);
    (out, lines)
}

/// Puts the translations of a chosen [`Suggestion`] into the project dictionary where the line has none in that
/// language; a translation of the project stays. Returns how many.
pub fn take(langs: &mut Languages, s: &Suggestion) -> usize {
    let new: Vec<(&String, &String)> = s.translations.iter().filter(|(lang, _)| langs.lookup(&s.text, lang).is_none()).collect();
    for (lang, t) in &new {
        langs.set(&s.text, lang, t);
    }
    new.len()
}

/// Copies the translations of the system dictionary into the project dictionary for the lines of the project
/// texts that miss one in a target language. Returns how many.
pub fn take_system(prj: &mut Project) -> usize {
    let mut found = Vec::new();
    for lang in prj.languages.targets.clone() {
        found.extend(missing_words(prj, &lang).into_iter().filter_map(|m| Some((m.text, lang.clone(), m.system?))));
    }
    for (line, lang, t) in &found {
        set(prj, line, lang, t);
    }
    found.len()
}

/// Puts the non-empty translations of `other` into `dict` (they win). Returns the number of lines that had one.
pub fn merge(dict: &mut Dictionary, other: Dictionary) -> usize {
    let mut n = 0;
    for (line, tr) in other {
        let tr: Vec<(String, String)> = tr.into_iter().filter(|(_, t)| !t.trim().is_empty()).collect();
        if tr.is_empty() {
            continue;
        }
        let entry = dict.entry(line.trim().to_string()).or_default();
        for (code, t) in tr {
            entry.insert(code, t.trim().to_string());
        }
        n += 1;
    }
    n
}

/// A dictionary read from the CSV of [`from_csv`] (the first column the source line, one column per language
/// code; semicolons or tabs): the file of the system dictionary and the dictionaries imported into it. A language
/// code heading the first column is kept as a column of every line, so that [`suggestion`] knows the language of
/// the lines.
pub fn dictionary_from_csv(text: &str) -> Result<Dictionary, String> {
    let mut prj = Project { pages: Vec::new(), ..Project::default() };
    prj.languages.source = String::new();
    from_csv(&mut prj, text)?;
    let mut dict = prj.languages.dictionary;
    let first = text.lines().find(|l| !l.trim().is_empty()).and_then(|l| csv_fields(l).into_iter().next());
    if let Some(source) = first.and_then(|h| normalize_code(h.trim_start_matches('\u{feff}'))) {
        for (line, tr) in &mut dict {
            tr.entry(source.clone()).or_insert_with(|| line.clone());
        }
    }
    Ok(dict)
}

/// A dictionary as the CSV of [`to_csv`], its languages in the order of their codes; the first column is headed
/// by `source`.
pub fn dictionary_to_csv(dict: &Dictionary, source: &str) -> String {
    let codes: BTreeSet<&String> = dict.values().flat_map(|t| t.keys()).filter(|c| *c != source).collect();
    let mut prj = Project { pages: Vec::new(), ..Project::default() };
    prj.languages.source = source.to_string();
    prj.languages.targets = codes.into_iter().cloned().collect();
    prj.languages.dictionary = dict.clone();
    to_csv(&prj)
}

/// Adds the lines of the project texts to the dictionary. Returns how many are new.
pub fn collect(prj: &mut Project) -> usize {
    let mut n = 0;
    for line in source_lines(prj) {
        if let std::collections::btree_map::Entry::Vacant(e) = prj.languages.dictionary.entry(line) {
            e.insert(BTreeMap::new());
            n += 1;
        }
    }
    n
}

/// Removes dictionary entries the project no longer uses. Returns how many.
pub fn remove_unused(prj: &mut Project) -> usize {
    let lines = source_lines(prj);
    let before = prj.languages.dictionary.len();
    prj.languages.dictionary.retain(|k, _| lines.contains(k));
    prj.languages.machine.retain(|k, _| lines.contains(k));
    before - prj.languages.dictionary.len()
}

/// Sets (or with an empty text removes) the translation of a source line, made by a person: a machine-made mark of
/// it goes.
pub fn set(prj: &mut Project, line: &str, lang: &str, translation: &str) {
    prj.languages.set(line, lang, translation);
}

/// Removes the machine-made mark of the translation of `line` into `lang` from the marks of [`Languages::machine`].
pub fn unmark(machine: &mut BTreeMap<String, BTreeSet<String>>, line: &str, lang: &str) {
    if let Some(l) = machine.get_mut(line.trim()) {
        l.remove(lang);
        if l.is_empty() {
            machine.remove(line.trim());
        }
    }
}

/// Fills the lines without a translation into `lang` with the translations of a machine (source line → translation)
/// and marks them machine-made. A line that has a translation already, or an empty one, is skipped. Returns how many
/// were filled and how many skipped.
pub fn fill(prj: &mut Project, lang: &str, translations: &BTreeMap<String, String>) -> (usize, usize) {
    let mut filled = 0;
    for (line, t) in translations {
        if t.trim().is_empty() || line.trim().is_empty() || prj.languages.lookup(line, lang).is_some() {
            continue;
        }
        set(prj, line, lang, t);
        prj.languages.machine.entry(line.trim().to_string()).or_default().insert(lang.to_string());
        filled += 1;
    }
    (filled, translations.len() - filled)
}

/// Dictionary as CSV for translators: one column per language, source first.
pub fn to_csv(prj: &Project) -> String {
    let langs = &prj.languages;
    // Tabs separate columns on reading too.
    let esc = |s: &str| if s.contains([';', '\t', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut out = langs.all().join(";");
    out.push('\n');
    for (line, tr) in &langs.dictionary {
        let mut row = vec![esc(line)];
        row.extend(langs.targets.iter().map(|l| esc(tr.get(l).map(String::as_str).unwrap_or(""))));
        out.push_str(&row.join(";"));
        out.push('\n');
    }
    out
}

fn csv_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ';' | '\t' if !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Reads a dictionary CSV (first column the source text, one column per language
/// code); non-empty translations are taken over, new languages are added as targets.
/// Returns the number of translations read.
pub fn from_csv(prj: &mut Project, text: &str) -> Result<usize, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = csv_fields(lines.next().ok_or_else(|| tr("The file is empty").to_string())?);
    let mut codes = Vec::new();
    for h in header.iter().skip(1) {
        codes.push(normalize_code(h.trim_start_matches('\u{feff}')).ok_or_else(|| openecraft_i18n::tr_fmt!("Not a language code: {}", h))?);
    }
    for c in &codes {
        if *c != prj.languages.source && !prj.languages.targets.contains(c) {
            prj.languages.targets.push(c.clone());
        }
    }
    let mut n = 0;
    for line in lines {
        let f = csv_fields(line);
        let Some(source) = f.first().map(|s| s.trim()).filter(|s| !s.is_empty()) else { continue };
        for (code, value) in codes.iter().zip(f.iter().skip(1)) {
            if !value.trim().is_empty() && *code != prj.languages.source {
                set(prj, source, code, value);
                n += 1;
            }
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests;
