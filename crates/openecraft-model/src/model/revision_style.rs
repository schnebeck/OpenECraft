//! Revision styles (roadmap 3.19): how the changes since a revision are marked, a library
//! item (`revision_style`) keyed by its name and chosen by the project by its library ID
//! (`Project::library_ids`, #1126), so that a rename keeps the choice. One rule per kind of
//! change ([`Change`]) and, inside it, marks per kind of object ([`Object`]). The marks are
//! computed from the revision and drawn by the style, never stored on the objects. A project
//! that chooses none uses the [built-in default](RevisionStyle::builtin), which draws the
//! triangle with the revision name at every change, as the marks were before styles.

use super::extra::Extra;
use super::Project;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// The library kind of the revision styles.
pub const KIND: &str = "revision_style";

/// A kind of change since a revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Added,
    Changed,
    Deleted,
    /// Only the position changed: a kind of its own, so that a style marks it apart (without a
    /// rule for it, a move is not marked).
    Moved,
    /// A property of the page changed, or the page is new.
    Page,
}

impl Change {
    pub const ALL: [Change; 5] = [Change::Added, Change::Changed, Change::Deleted, Change::Moved, Change::Page];
}

/// A kind of object a rule marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Object {
    Symbol,
    Wire,
    Text,
    PropertyText,
    Graphic,
    Page,
}

impl Object {
    pub const ALL: [Object; 6] = [Object::Symbol, Object::Wire, Object::Text, Object::PropertyText, Object::Graphic, Object::Page];
}

/// How a deleted object is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deleted {
    /// Not drawn: only its marks show where it was.
    #[default]
    Hidden,
    /// Its outline where it was.
    Outline,
    /// Drawn where it was and struck through.
    StruckThrough,
}

/// Where a changed page gets a marker of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageMarker {
    #[default]
    None,
    TitleBlock,
    Margin,
}

/// What a changed object gets; a field left out says nothing, so that the mark of a kind of
/// object takes the rest from the mark of its rule ([`Mark::over`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    /// The colour it is drawn in; none: its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// The line type (an entry of the line-type table) it is drawn with; none: its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_type: Option<String>,
    /// The line weight in mm it is drawn with; none: its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_weight: Option<f32>,
    /// The layer the marks are drawn on; none: that of the object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// A revision cloud around it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud: Option<bool>,
    /// The revision marker (a triangle with the revision name) beside it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker: Option<bool>,
    #[serde(flatten, skip_serializing_if = "Extra::is_empty")]
    pub extra: Extra,
}

impl Mark {
    /// This mark, its fields left out taken from `base`.
    pub fn over(&self, base: &Mark) -> Mark {
        Mark {
            color: self.color.or(base.color),
            line_type: self.line_type.clone().or_else(|| base.line_type.clone()),
            line_weight: self.line_weight.or(base.line_weight),
            layer: self.layer.clone().or_else(|| base.layer.clone()),
            cloud: self.cloud.or(base.cloud),
            marker: self.marker.or(base.marker),
            extra: self.extra.clone(),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Mark::default()
    }
}

/// The rule of a kind of change: the mark of every kind of object, and the marks of some
/// kinds of object that differ from it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    #[serde(skip_serializing_if = "Mark::is_empty")]
    pub mark: Mark,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub objects: BTreeMap<Object, Mark>,
    #[serde(flatten, skip_serializing_if = "Extra::is_empty")]
    pub extra: Extra,
}

/// A revision style, a library item ([`KIND`]) keyed by its name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RevisionStyle {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The rule of each kind of change; a kind without one is not marked.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rules: BTreeMap<Change, Rule>,
    #[serde(skip_serializing_if = "is_default")]
    pub deleted: Deleted,
    #[serde(skip_serializing_if = "is_default")]
    pub page_marker: PageMarker,
    #[serde(flatten, skip_serializing_if = "Extra::is_empty")]
    pub extra: Extra,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

impl RevisionStyle {
    /// The style of a project that chooses none: the revision marker at every change, in the
    /// highlight colour of the drawing, nothing else (the marks before revision styles). It has no
    /// name and is never stored.
    pub fn builtin() -> RevisionStyle {
        let marker = Rule { mark: Mark { marker: Some(true), ..Mark::default() }, ..Rule::default() };
        RevisionStyle { rules: Change::ALL.into_iter().map(|change| (change, marker.clone())).collect(), ..RevisionStyle::default() }
    }

    /// The mark of an object of kind `object` changed as `change`: the mark of the object over that of
    /// the rule; none without a rule for the change.
    pub fn mark(&self, change: Change, object: Object) -> Mark {
        let Some(rule) = self.rules.get(&change) else { return Mark::default() };
        rule.objects.get(&object).map_or_else(|| rule.mark.clone(), |mark| mark.over(&rule.mark))
    }
}

/// The revision styles of the project and the one it uses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RevisionMarking {
    /// The library ID of the style the project uses; empty: the built-in default.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// The revision styles of the project (library kind [`KIND`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<RevisionStyle>,
    /// The name of the revision the changes are marked since; empty: the last released one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub since: String,
    /// The library ID of the numbering scheme of the revision index the project uses (roadmap F19.4);
    /// empty: the built-in counting.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub index_scheme: String,
    /// The numbering schemes of the revision index of the project (library kind
    /// [`super::revision_index::KIND`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub index_schemes: Vec<super::revision_index::IndexScheme>,
    /// How the project draws the revision marker, over what the style says.
    #[serde(skip_serializing_if = "is_default")]
    pub marker: MarkerLook,
    #[serde(flatten, skip_serializing_if = "Extra::is_empty")]
    pub extra: Extra,
}

/// The look of the revision marker (the triangle with the revision name) of a project: it is
/// hidden, or drawn in a colour and a size of its own, whatever the marks of the style say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MarkerLook {
    /// No triangle at all, also where the style puts one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// The colour of every triangle; none: that of the mark, else the highlight of the drawing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// The height of the triangle in mm; 0: [`MarkerLook::SIZE`].
    #[serde(skip_serializing_if = "is_default")]
    pub size: f32,
}

impl MarkerLook {
    /// The height of the triangle in mm unless the project chooses another.
    pub const SIZE: f32 = 3.8;
    /// The smallest and the largest height the project may choose.
    pub const SIZES: std::ops::RangeInclusive<f32> = 1.5..=20.0;

    /// The height of the triangle in mm.
    pub fn height(&self) -> f32 {
        if self.size > 0.0 { self.size.clamp(*Self::SIZES.start(), *Self::SIZES.end()) } else { Self::SIZE }
    }
}

impl RevisionMarking {
    pub fn is_default(&self) -> bool {
        *self == RevisionMarking::default()
    }
}

impl Project {
    /// The stored revision style with the library ID `id`.
    pub fn revision_style_by_id(&self, id: &str) -> Option<&RevisionStyle> {
        if id.is_empty() {
            return None;
        }
        self.revision_marking.styles.iter().find(|s| !s.name.is_empty() && self.library_id(KIND, &s.name) == id)
    }

    /// The revision style the project uses: the one it chooses, else (none chosen, or one it no
    /// longer has) the built-in default.
    pub fn revision_style(&self) -> Cow<'_, RevisionStyle> {
        match self.revision_style_by_id(&self.revision_marking.style) {
            Some(style) => Cow::Borrowed(style),
            None => Cow::Owned(RevisionStyle::builtin()),
        }
    }

    /// Chooses the revision style with the library ID `id`; empty: the built-in default. An ID no
    /// style of the project has is refused.
    pub fn choose_revision_style(&mut self, id: &str) -> Result<(), String> {
        if !id.is_empty() && self.revision_style_by_id(id).is_none() {
            return Err(openecraft_i18n::tr_fmt!("No revision style with the ID {}", id));
        }
        self.revision_marking.style = id.to_string();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
