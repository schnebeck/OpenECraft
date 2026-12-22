//! How structure identifiers are written (plan 4.6, docs/architecture/standards.md "Structure
//! identifiers"): the prefix of every aspect and the separator of its levels. Tags stay stored
//! in the default notation; a [`Notation`] holds only what differs from it, and [`check`]
//! refuses one under which a tag could be read two ways.

use super::Aspect;
use openecraft_i18n::tr_fmt;

/// The separator of the levels of an identifier where the notation sets none.
pub const DEFAULT_SEPARATOR: &str = ".";

/// Signs that prefixes and separators must not hold: the document kind, the page
/// number, connection points and the reserved characters ([`super::RESERVED`]).
const FIXED: [char; 5] = ['&', '/', ':', '\\', '?'];

/// The prefix and separator of the aspects where they differ from the default
/// ([`Aspect::prefix`], [`DEFAULT_SEPARATOR`]); empty = the default notation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notation {
    pub aspects: Vec<AspectNotation>,
}

/// One aspect's notation; an empty text keeps the default.
#[derive(Clone, Debug, PartialEq)]
pub struct AspectNotation {
    pub aspect: Aspect,
    pub prefix: String,
    pub separator: String,
}

impl Notation {
    pub fn is_empty(&self) -> bool {
        self.aspects.is_empty()
    }

    fn own(&self, aspect: Aspect) -> Option<&AspectNotation> {
        self.aspects.iter().find(|n| n.aspect == aspect)
    }

    pub fn prefix(&self, aspect: Aspect) -> &str {
        self.own(aspect).map(|n| n.prefix.as_str()).filter(|p| !p.is_empty()).unwrap_or(aspect.prefix())
    }

    pub fn separator(&self, aspect: Aspect) -> &str {
        self.own(aspect).map(|n| n.separator.as_str()).filter(|s| !s.is_empty()).unwrap_or(DEFAULT_SEPARATOR)
    }

    /// Sets the prefix and / or separator of `aspect` (None keeps it, empty or the default
    /// restores the default); the aspect's row goes when both are the default.
    pub fn set(&mut self, aspect: Aspect, prefix: Option<&str>, separator: Option<&str>) {
        let prefix = prefix.map_or_else(|| self.prefix(aspect).to_string(), str::to_string);
        let separator = separator.map_or_else(|| self.separator(aspect).to_string(), str::to_string);
        let prefix = if prefix == aspect.prefix() { String::new() } else { prefix };
        let separator = if separator == DEFAULT_SEPARATOR { String::new() } else { separator };
        self.aspects.retain(|n| n.aspect != aspect);
        if !prefix.is_empty() || !separator.is_empty() {
            self.aspects.push(AspectNotation { aspect, prefix, separator });
            self.aspects.sort_by_key(|n| n.aspect);
        }
    }

    /// A stored tag or structure (default notation) as shown in this notation:
    /// `=A1.P2+CAB1-K1` → `=A1=P2@CAB1-K1`. Text that is no tag passes unchanged.
    pub fn show(&self, tag: &str) -> String {
        if self.is_empty() { tag.to_string() } else { translate(tag, None, self, &Notation::default()) }
    }

    /// A tag typed in this notation as stored (default notation); the reverse of [`Notation::show`].
    pub fn read(&self, typed: &str) -> String {
        if self.is_empty() { typed.to_string() } else { translate(typed, None, &Notation::default(), self) }
    }

    /// A level of `aspect` in the structure tree (`=A1`, `.P2`) as shown.
    pub fn label(&self, aspect: Aspect, label: &str) -> String {
        if self.is_empty() { label.to_string() } else { translate(label, Some(aspect), self, &Notation::default()) }
    }

    /// The first character of `s` that a prefix or separator of this notation uses and the
    /// default does not: a stored identifier or tag holding it would be shown ambiguously.
    pub fn reserved_in(&self, s: &str) -> Option<char> {
        let own = |c: &char| !DEFAULT_SIGNS.contains(*c) && self.aspects.iter().any(|n| n.prefix.contains(*c) || n.separator.contains(*c));
        s.chars().find(own)
    }
}

/// The signs of the default notation, which keep their meaning in a stored tag.
const DEFAULT_SIGNS: &str = "=+#-.";

/// `s` written in `from` as written in `to`: the longest prefix of `from` starts an aspect,
/// the separator of the aspect read last a level; a separator equal to its own aspect's
/// prefix (`=A1=B2`) is a level. `aspect` is the one `s` continues (a tree label `.P2`).
fn translate(s: &str, mut aspect: Option<Aspect>, to: &Notation, from: &Notation) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let prefix = Aspect::ALL.into_iter().filter(|&a| rest.starts_with(from.prefix(a))).max_by_key(|&a| from.prefix(a).len());
        let level = aspect.filter(|&a| rest.starts_with(from.separator(a)) && prefix.is_none_or(|p| from.prefix(p).len() <= from.separator(a).len()));
        if let Some(a) = level {
            out.push_str(to.separator(a));
            rest = &rest[from.separator(a).len()..];
        } else if let Some(p) = prefix {
            out.push_str(to.prefix(p));
            rest = &rest[from.prefix(p).len()..];
            aspect = Some(p);
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// Refuses a notation that breaks a rule of standards.md, with the conflict and a tag that
/// reads two ways: a prefix of 1 to 4 and a separator of 1 or 2 characters, neither with
/// letters, digits, blanks or [`FIXED`] signs; every aspect its own prefix; a separator
/// is never the prefix of another aspect. One prefix may start another (`=`, `==`): the
/// longest match wins, and a separator may be its own aspect's prefix (`=A1=B2`).
pub fn check(n: &Notation) -> Result<(), String> {
    let bad = |s: &str| s.chars().any(|c| c.is_alphanumeric() || c.is_whitespace() || c.is_control() || FIXED.contains(&c));
    for a in Aspect::ALL {
        let (prefix, sep) = (n.prefix(a), n.separator(a));
        if !(1..=4).contains(&prefix.chars().count()) {
            return Err(tr_fmt!("The prefix of {} must be 1 to 4 characters long", a.title()));
        }
        if !(1..=2).contains(&sep.chars().count()) {
            return Err(tr_fmt!("The separator of {} must be 1 or 2 characters long", a.title()));
        }
        if bad(prefix) {
            return Err(tr_fmt!("Prefix {} of {} must not contain letters, digits, blanks, the signs & / : or reserved characters", prefix, a.title()));
        }
        if bad(sep) {
            return Err(tr_fmt!("Separator {} of {} must not contain letters, digits, blanks, the signs & / : or reserved characters", sep, a.title()));
        }
    }
    for a in Aspect::ALL {
        for b in Aspect::ALL.into_iter().filter(|&b| b != a) {
            if a < b && n.prefix(a) == n.prefix(b) {
                return Err(tr_fmt!("{} and {} have the same prefix {}: {} would read as either", a.title(), b.title(), n.prefix(a), format!("{}A1", n.prefix(a))));
            }
            if n.separator(a) == n.prefix(b) {
                let tag = format!("{}A1{}B2", n.prefix(a), n.separator(a));
                return Err(tr_fmt!("Separator {} of {} is the prefix of {}: {} would read as a level of {} or as {}", n.separator(a), a.title(), b.title(), tag, a.title(), b.title()));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
