//! Settings of the project check stored with the project: the check schemes (library kind
//! `check_scheme`, roadmap 2.34) with the one the project uses, and messages accepted as
//! checked (in the spirit of EPLAN's check schemes and message management). A scheme says per
//! check whether it runs, the level of its messages and its category, and per kind of message
//! its level. The checks switched off and the message levels of the project itself, as files of
//! earlier versions hold them, become the scheme [`OWN`] on load ([`CheckSettings::upgrade`]).
//! A scheme has a stable ID (issue #1126): the project names the scheme it uses by that ID, its
//! name is only shown, so a rename changes nothing else. Files that named the scheme by its name
//! are resolved once on load ([`CheckSettings::resolve_ids`]).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Level a message is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Error,
    Warning,
    Info,
    /// Not shown at all.
    Off,
}

impl Level {
    /// The word of the level in the commands of the check settings (`set_message_level`).
    pub fn key(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Info => "info",
            Level::Off => "off",
        }
    }
}

/// The type of check of a kind of message (F15.2): when its messages are looked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckType {
    /// Not looked for: folded into the level [`Level::Off`] on load ([`CheckScheme::fold_none`]).
    None,
    /// After every edit, in the background.
    Online,
    /// An edit that makes such a message is refused.
    Prevent,
    /// Only by the run of its module (panel layout, harness, fluid).
    Module,
    /// On a check run (the type of a kind without one); a type of a newer build is taken as this one.
    #[default]
    #[serde(other)]
    Offline,
}

impl CheckType {
    pub const ALL: [CheckType; 5] = [CheckType::None, CheckType::Offline, CheckType::Online, CheckType::Prevent, CheckType::Module];

    /// The word of the type in the command `set_message_type`.
    pub fn key(self) -> &'static str {
        match self {
            CheckType::None => "none",
            CheckType::Offline => "offline",
            CheckType::Online => "online",
            CheckType::Prevent => "prevent",
            CheckType::Module => "module",
        }
    }
}

/// A finding accepted as checked, the state record of its key (roadmap 2.34): hidden from
/// the open messages as long as the check finds it with the same key (same check, objects
/// and discriminator, by default the arguments of the message).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Accepted {
    /// Key of the finding (`Issue::finding_key`); the fingerprints of earlier versions are keys
    /// of the same form, so they are taken as they are.
    pub id: String,
    /// The message as it was shown when it was accepted.
    pub message: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub user: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// The key names the objects of the finding and its discriminator (`Issue::former_key`
    /// differs, roadmap 2.34): the builds of format 10 find another key for the finding, so the
    /// project is written in [`crate::model::NEWEST_FORMAT`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keyed: bool,
    /// What the message said when it was accepted (`Issue::content_key`); empty: not known. With
    /// [`CheckSettings::reopen_changed`] a message that says something else now is open again.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub content: String,
}

impl Accepted {
    /// The acceptance holds for `issue`, found with the key of this record: also when the message
    /// says something else now, unless `reopen_changed` asks otherwise.
    pub fn holds_for(&self, issue_content: &str, reopen_changed: bool) -> bool {
        !reopen_changed || self.content.is_empty() || self.content == issue_content
    }
}

/// The name of the scheme the checks switched off and the message levels of a project of an
/// earlier version become, and of the one a change of a project without a scheme makes.
pub const OWN: &str = "project";

/// Built-in checks that run only where the scheme the project uses switches them on.
// shortcut: a list of built-in names, plugins cannot declare such a check; give `Check` a flag when one needs it.
pub const OFF_BY_DEFAULT: &[&str] = &["jumpered_open_points"];

/// The check runs where no scheme says anything about it.
pub fn on_by_default(check: &str) -> bool {
    !OFF_BY_DEFAULT.contains(&check)
}

/// What a check scheme says about one check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckEntry {
    /// The check runs.
    #[serde(skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// The level of all its messages; a level of a kind of message ([`CheckScheme::levels`]) comes first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<Level>,
    /// The category the message list groups its messages by.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub category: String,
}

fn is_true(b: &bool) -> bool {
    *b
}

impl Default for CheckEntry {
    fn default() -> Self {
        CheckEntry { enabled: true, severity: None, category: String::new() }
    }
}

/// A check scheme, a library item (`check_scheme`) filed by its name and referenced by its ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CheckScheme {
    /// The stable ID ([`CheckSettings::fresh_id`]); also the hidden ID of the library item
    /// (`Project::sync_library_ids`), so that a library sync matches the copies of a scheme by it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    /// The level of the library the project's copy came from: `company` or the name of a
    /// standard (3.6); empty: made in the project.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub origin: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Check name → what the scheme says about it; a check without an entry runs as it is.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: BTreeMap<String, CheckEntry>,
    /// Message code (`Issue::code`) → level it is shown with.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, Level>,
    /// Message code or check name → type of check (F15.2); missing: [`CheckType::Offline`]. Builds without it run
    /// every kind offline.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub types: BTreeMap<String, CheckType>,
    /// The trades whose checks run (F15.2, `Check::trade`: `electrical`, `fluid`, …); empty: every trade. A check
    /// of no trade runs under every scheme.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trades: Vec<String>,
}

impl CheckScheme {
    /// The type of check of the messages of code `code` (`check.hash`): that of the kind, else that of its check.
    pub fn check_type(&self, code: &str) -> CheckType {
        self.types.get(code).or_else(|| self.types.get(code.split('.').next().unwrap_or_default())).copied().unwrap_or_default()
    }

    /// Some kind of message of `check`, or the check itself, is set to prevent errors.
    pub fn prevents(&self, check: &str) -> bool {
        self.types.iter().any(|(key, t)| *t == CheckType::Prevent && key.split('.').next() == Some(check))
    }

    /// The kinds set to [`CheckType::None`] become the level [`Level::Off`], so that one field says "not shown".
    pub fn fold_none(&mut self) {
        let none: Vec<String> = self.types.iter().filter(|(_, t)| **t == CheckType::None).map(|(k, _)| k.clone()).collect();
        for key in none {
            self.types.remove(&key);
            if key.contains('.') {
                self.levels.insert(key, Level::Off);
            } else {
                self.change(&key, |e| e.severity = Some(Level::Off));
            }
        }
    }

    /// The check runs under this scheme.
    pub fn enabled(&self, check: &str) -> bool {
        self.checks.get(check).map_or(on_by_default(check), |e| e.enabled)
    }

    /// The level of the messages of code `code` (`check.hash`): that of the kind of message,
    /// else that of its check, else none (the check's own).
    pub fn level(&self, code: &str) -> Option<Level> {
        self.levels.get(code).copied().or_else(|| self.checks.get(code.split('.').next().unwrap_or_default()).and_then(|e| e.severity))
    }

    /// Changes the entry of `check`; an entry that says nothing goes.
    pub fn change(&mut self, check: &str, f: impl FnOnce(&mut CheckEntry)) {
        let default = CheckEntry { enabled: on_by_default(check), ..CheckEntry::default() };
        let entry = self.checks.entry(check.to_string()).or_insert_with(|| default.clone());
        f(entry);
        if *entry == default {
            self.checks.remove(check);
        }
    }

    /// The names of the checks switched off, sorted.
    pub fn disabled(&self) -> Vec<String> {
        self.checks.iter().filter(|(_, e)| !e.enabled).map(|(n, _)| n.clone()).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CheckSettings {
    /// Names of the checks that do not run, as files of earlier versions hold them; empty after
    /// [`CheckSettings::upgrade`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub disabled: Vec<String>,
    /// Message code (`Issue::code`) → level it is shown with, as files of earlier versions hold
    /// them; empty after [`CheckSettings::upgrade`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, Level>,
    /// The ID of the check scheme the project uses ([`CheckScheme::id`]); empty: none, every
    /// check as it is.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scheme_id: String,
    /// The name of the check scheme the project uses, as files before the IDs hold it; empty
    /// after [`CheckSettings::resolve_ids`].
    #[serde(rename = "scheme", skip_serializing)]
    pub scheme_name: String,
    /// The check schemes of the project (library kind `check_scheme`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub schemes: Vec<CheckScheme>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accepted: Vec<Accepted>,
    /// An accepted message comes back as open when its text changes (a device or pin renamed, a
    /// value changed), instead of staying accepted while its check finds it about the same
    /// objects (#1150). Builds without it keep such a message accepted.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reopen_changed: bool,
}

impl CheckSettings {
    pub fn is_default(&self) -> bool {
        self.disabled.is_empty() && self.levels.is_empty() && self.scheme_id.is_empty() && self.scheme_name.is_empty() && self.schemes.is_empty() && self.accepted.is_empty() && !self.reopen_changed
    }

    /// The acceptance stored for the finding of the key `id` or the key `former` it had before
    /// (`Issue::finding_key`, `Issue::former_key`), whether it still holds or not.
    pub fn acceptance_of(&self, id: &str, former: Option<&str>) -> Option<&Accepted> {
        self.accepted.iter().find(|a| a.id == id || former == Some(a.id.as_str()))
    }

    /// The scheme the project uses, none when it names none or one it lacks.
    pub fn active(&self) -> Option<&CheckScheme> {
        (!self.scheme_id.is_empty()).then(|| self.schemes.iter().find(|s| s.id == self.scheme_id)).flatten()
    }

    /// The scheme with the ID `key`, else the one named `key`.
    pub fn find(&self, key: &str) -> Option<&CheckScheme> {
        self.schemes.iter().find(|s| s.id == key).or_else(|| self.schemes.iter().find(|s| s.name == key))
    }

    /// An ID for a new scheme named `name`: a UUIDv7, as every library item added gets; the
    /// scheme [`OWN`] a load makes of the settings of an earlier version gets the ID derived from
    /// its name (`Project::derived_library_id`), so that every load of that file agrees on it.
    pub fn fresh_id(&self, name: &str) -> String {
        let id = super::Project::derived_library_id("check_scheme", name);
        if name == OWN && !self.schemes.iter().any(|s| s.id == id) {
            id
        } else {
            crate::uuid::v7()
        }
    }

    /// Adds the scheme `scheme` with a fresh ID ([`CheckSettings::fresh_id`]) and gives the ID.
    pub fn add(&mut self, mut scheme: CheckScheme) -> String {
        scheme.id = self.fresh_id(&scheme.name);
        let id = scheme.id.clone();
        self.schemes.push(scheme);
        id
    }

    /// The scheme the project uses to be changed: made ([`OWN`], with the ID the project names)
    /// when there is none; one named [`OWN`] is taken when the project names none.
    pub fn active_mut(&mut self) -> &mut CheckScheme {
        if self.scheme_id.is_empty() {
            self.scheme_id = match self.schemes.iter().find(|s| s.name == OWN) {
                Some(own) => own.id.clone(),
                None => self.add(CheckScheme { name: OWN.into(), ..CheckScheme::default() }),
            };
        }
        let at = match self.schemes.iter().position(|s| s.id == self.scheme_id) {
            Some(at) => at,
            None => {
                // An ID no scheme has (deleted on another branch): made anew under a name no other
                // scheme has, as its library file is keyed by the name.
                let name = std::iter::once(OWN.to_string()).chain((2..).map(|n| format!("{OWN} {n}"))).find(|n| !self.schemes.iter().any(|s| s.name == *n)).expect("a free name");
                self.schemes.push(CheckScheme { id: self.scheme_id.clone(), name, ..CheckScheme::default() });
                self.schemes.len() - 1
            }
        };
        &mut self.schemes[at]
    }

    /// Gives the schemes of a file before the IDs the ID `id_of` their name (the hidden ID their
    /// library item had) and names the scheme the project uses by its ID instead of its name; a
    /// name no scheme has keeps the ID derived from it. A scheme whose ID another holds gets a
    /// fresh one. Runs once on load (`Project::normalize`); a second run changes nothing.
    pub fn resolve_ids(&mut self, id_of: impl Fn(&str) -> String) {
        let mut used = std::collections::BTreeSet::new();
        for at in 0..self.schemes.len() {
            let scheme = &self.schemes[at];
            if scheme.id.is_empty() || used.contains(&scheme.id) {
                let id = Some(id_of(&scheme.name)).filter(|id| !used.contains(id) && !self.schemes.iter().any(|s| s.id == *id)).unwrap_or_else(crate::uuid::v7);
                self.schemes[at].id = id;
            }
            used.insert(self.schemes[at].id.clone());
        }
        let name = std::mem::take(&mut self.scheme_name);
        if !name.is_empty() && self.scheme_id.is_empty() {
            self.scheme_id = self.schemes.iter().find(|s| s.name == name).map(|s| s.id.clone()).unwrap_or_else(|| id_of(&name));
        }
    }

    /// Moves the checks switched off and the message levels of a file of an earlier version
    /// into the scheme the project uses (made as [`OWN`]); the scheme's own levels stay.
    pub fn upgrade(&mut self) {
        if self.disabled.is_empty() && self.levels.is_empty() {
            return;
        }
        let (disabled, levels) = (std::mem::take(&mut self.disabled), std::mem::take(&mut self.levels));
        let scheme = self.active_mut();
        for name in disabled {
            scheme.change(&name, |e| e.enabled = false);
        }
        for (code, level) in levels {
            scheme.levels.entry(code).or_insert(level);
        }
    }

    /// The check runs.
    pub fn is_enabled(&self, check: &str) -> bool {
        !self.disabled.iter().any(|d| d == check) && self.active().map_or(on_by_default(check), |s| s.enabled(check))
    }

    /// The checks of `trade` run under the scheme the project uses ([`CheckScheme::trades`]); a check of no trade always does.
    pub fn keeps_trade(&self, trade: &str) -> bool {
        trade.is_empty() || self.active().is_none_or(|s| s.trades.is_empty() || s.trades.iter().any(|t| t == trade))
    }

    /// The level messages of code `code` are shown with, none: their own.
    pub fn level(&self, code: &str) -> Option<Level> {
        let check = || self.active().and_then(|s| s.checks.get(code.split('.').next().unwrap_or_default())).and_then(|e| e.severity);
        self.active().and_then(|s| s.levels.get(code).copied()).or_else(|| self.levels.get(code).copied()).or_else(check)
    }

    /// The names of the checks switched off, sorted.
    pub fn disabled_checks(&self) -> Vec<String> {
        let mut out = self.active().map(CheckScheme::disabled).unwrap_or_default();
        out.extend(self.disabled.iter().cloned());
        out.sort();
        out.dedup();
        out
    }

    /// The levels of the kinds of messages.
    pub fn message_levels(&self) -> BTreeMap<String, Level> {
        let mut out = self.levels.clone();
        out.extend(self.active().map(|s| s.levels.clone()).unwrap_or_default());
        out
    }

    /// The category of the messages of `check`; empty: none.
    pub fn category(&self, check: &str) -> &str {
        self.active().and_then(|s| s.checks.get(check)).map(|e| e.category.as_str()).unwrap_or_default()
    }

    /// Switches a check on or off in the scheme the project uses.
    pub fn set_enabled(&mut self, check: &str, on: bool) {
        self.upgrade();
        self.active_mut().change(check, |e| e.enabled = on);
    }

    /// Changes the level of a kind of message in the scheme the project uses; none takes the change back.
    pub fn set_level(&mut self, code: &str, level: Option<Level>) {
        self.upgrade();
        let levels = &mut self.active_mut().levels;
        match level {
            Some(l) => levels.insert(code.to_string(), l),
            None => levels.remove(code),
        };
    }

    /// The type of check of the messages of code `code` in the scheme the project uses.
    pub fn check_type(&self, code: &str) -> CheckType {
        self.active().map(|s| s.check_type(code)).unwrap_or_default()
    }

    /// Changes the type of check of a kind of message or a check in the scheme the project uses; none and
    /// [`CheckType::Offline`] take the change back, [`CheckType::None`] becomes the level [`Level::Off`].
    pub fn set_check_type(&mut self, code: &str, t: Option<CheckType>) {
        self.upgrade();
        let scheme = self.active_mut();
        match t {
            None | Some(CheckType::Offline) => scheme.types.remove(code),
            Some(t) => scheme.types.insert(code.to_string(), t),
        };
        scheme.fold_none();
    }

    /// Switches off exactly the checks `names` in the scheme the project uses.
    pub fn set_disabled(&mut self, names: &[String]) {
        self.upgrade();
        let scheme = self.active_mut();
        for name in scheme.disabled() {
            scheme.change(&name, |e| e.enabled = true);
        }
        for name in names {
            scheme.change(name, |e| e.enabled = false);
        }
    }

    /// Sets the levels of the kinds of messages of the scheme the project uses.
    pub fn set_levels(&mut self, levels: BTreeMap<String, Level>) {
        self.upgrade();
        self.active_mut().levels = levels;
    }
}

#[cfg(test)]
mod tests;
