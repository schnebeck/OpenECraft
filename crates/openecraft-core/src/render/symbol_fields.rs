//! The texts the graphics of a symbol write from its device ([`Prim::Field`]: the number and
//! strip tag of a terminal, the label of a lamp, …) at a placed symbol. The symbol definition
//! gives each its place and look, what is set at the placed symbol ([`UserDefined::texts`])
//! goes before that, setting by setting.

use super::*;
use crate::model::TextSettings;

/// A field of the graphics of a placed symbol, as it is drawn.
pub struct SymbolField {
    /// Its name among the settings of the placed symbol ([`UserDefined::texts`]).
    pub key: String,
    pub kind: FieldKind,
    /// The text; empty when the field shows none.
    pub text: String,
    /// Anchor of its first line on the page.
    pub pos: P,
    pub style: TextStyle,
    /// Place and look its symbol gives it.
    pub given: (P, TextStyle),
}

impl SymbolField {
    /// Takes out of `set` what is as the symbol gives it anyway: that is not user defined.
    pub fn drop_given(&self, s: &SymbolInst, set: &mut TextSettings) {
        let (pos, style) = &self.given;
        let same = |a: f32, b: f32| (a - b).abs() < 1e-3;
        set.offset = set.offset.filter(|o| (s.pos + o.transform(s.rot, s.mirror)).dist(*pos) >= 1e-3);
        set.size = set.size.filter(|v| !same(*v, style.size));
        set.anchor = set.anchor.filter(|a| *a != style.h);
        set.angle = set.angle.filter(|a| !same((a - style.angle + 180.0).rem_euclid(360.0), 180.0));
        set.bold = set.bold.filter(|b| *b != style.bold);
        set.italic = set.italic.filter(|b| *b != style.italic);
    }
}

/// The name of a field in the settings of a placed symbol: its kind, from the second field of
/// a kind on with its number (`LABEL`, `LABEL#2`), so that a changed symbol keeps them.
pub(super) fn key(kind: FieldKind, before: usize) -> String {
    let name = field_name(kind);
    if before == 0 { name } else { format!("{name}#{}", before + 1) }
}

/// Place and look of a text with the settings `set` of the placed symbol in place of those of
/// its symbol.
pub(super) fn user_defined(s: &SymbolInst, set: &TextSettings, pos: P, mut style: TextStyle) -> (P, TextStyle) {
    style.size = set.size.unwrap_or(style.size);
    style.h = set.anchor.unwrap_or(style.h);
    style.angle = set.angle.unwrap_or(style.angle);
    style.bold = set.bold.unwrap_or(style.bold);
    style.italic = set.italic.unwrap_or(style.italic);
    (set.offset.map_or(pos, |o| s.pos + o.transform(s.rot, s.mirror)), style)
}

/// Place and look the symbol gives a field at `s`.
pub(super) fn from_symbol(s: &SymbolInst, kind: FieldKind, pos: P, size: f32, anchor: Anchor, angle: Option<f32>, graphics: &dyn Fn() -> R) -> (P, TextStyle) {
    let plain = TextStyle::plain(size, anchor, VAnchor::Middle);
    let style = match angle {
        Some(a) if kind == FieldKind::FunctionText => symbol_text_style(s, plain, a),
        Some(a) => TextStyle { angle: (if s.mirror { 180. - a } else { a }) - 90. * s.rot as f32, ..plain },
        None => TextStyle { h: rotated_anchor(anchor, s, pos, graphics), ..plain },
    };
    (s.pos + pos.transform(s.rot, s.mirror), style)
}

/// Draws a text of the graphics with its place and look, line by line.
pub fn draw(d: &mut dyn Draw, (pos, style): (P, TextStyle), text: &str, ink: Ink) {
    for (i, line) in text.lines().enumerate() {
        d.styled_text(pos + text::rotate(p(0.0, i as f32 * style.size * text::LINE), style.angle), line, &style, ink);
    }
}

/// The fields of the graphics of the placed symbol `s` in the order of its symbol. The name of
/// an interruption point is none of them: it has a place of its own.
pub fn symbol_fields(prj: &Project, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> Vec<SymbolField> {
    if s.size.is_some() || !def.prims.iter().any(|q| matches!(q, Prim::Field { .. })) {
        return Vec::new();
    }
    let page = &prj.pages[page_i];
    let tag = if hides_tag(prj, page_i, def, s) { String::new() } else { structure::relative_at(page, s.pos, &s.tag) };
    let mut shown = with_function_texts(prj, s, tag);
    for pin in def.pins.iter().skip(shown.pins.len()) {
        shown.pins.push(pin.label.into());
    }
    let potential = potential::label_at(def, s);
    let mut out: Vec<SymbolField> = Vec::new();
    for prim in def.prims.iter() {
        let Prim::Field { kind, pos, size, anchor, angle } = prim else { continue };
        if *kind == FieldKind::Label && def.func == Func::Interruption {
            continue;
        }
        let key = key(*kind, out.iter().filter(|f| field_name(f.kind) == field_name(*kind)).count());
        let given = match potential {
            Some((q, h, size)) if *kind == FieldKind::Label => (q, TextStyle::plain(size, h, VAnchor::Middle)),
            _ => from_symbol(s, *kind, *pos, *size, *anchor, *angle, &|| crate::symbols::bounds_of(&def.prims, std::iter::empty())),
        };
        let (pos, style) = match s.user_defined.texts.get(&key) {
            Some(set) => user_defined(s, set, given.0, given.1),
            None => given,
        };
        out.push(SymbolField { key, kind: *kind, text: field_text(&shown, *kind, Some(&prj.structures.notation)), pos, style, given });
    }
    out
}
