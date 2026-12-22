//! Name of potential arrows: clear of the arrow head at every turn.

use super::*;

/// Where the name of a turned potential arrow goes and how it is anchored, as far from
/// the arrow as the baseline is when the arrow points down:
/// - arrow pointing up: centred below the arrow head;
/// - arrow running sideways: above the conductor, starting beyond the tip of the
///   arrow head and running along the conductor. Beyond the base it would run into
///   the page frame at the edge of the page, and above the arrow head into a rail
///   4 mm above; above the conductor it stays clear of a rail 4 mm away on either side.
///
/// None where the label field draws it: an arrow pointing down, a label field not
/// centred above the connection point, a symbol without an arrow head.
pub(super) fn label_at(def: &SymbolDef, s: &SymbolInst) -> Option<(P, Anchor, f32)> {
    if def.func != Func::Potential {
        return None;
    }
    let (pos, size) = def.prims.iter().find_map(|q| match q {
        Prim::Field { kind: FieldKind::Label, pos, size, anchor: Anchor::Center, angle: None } if pos.x == 0.0 && pos.y < 0.0 => Some((*pos, *size)),
        _ => None,
    })?;
    let out = p(0.0, -1.0).transform(s.rot, s.mirror);
    if out.y < -0.5 {
        return None;
    }
    let pts = def.prims.iter().find_map(|q| match q {
        Prim::Poly { pts, closed: true, .. } => Some(pts),
        _ => None,
    })?;
    let mut head = R::nothing();
    let mut turned = R::nothing();
    for q in pts {
        head.extend(*q);
        turned.extend(s.pos + q.transform(s.rot, s.mirror));
    }
    let middle = baseline(VAnchor::Middle) * size;
    let gap = head.min.y - pos.y - middle;
    if out.y > 0.5 {
        return Some((p(turned.center().x, turned.max.y + gap + CAP_HEIGHT * size - middle), Anchor::Center, size));
    }
    let y = s.pos.y - gap - middle;
    Some(if out.x > 0.0 { (p(turned.min.x - gap, y), Anchor::Right, size) } else { (p(turned.max.x + gap, y), Anchor::Left, size) })
}

/// The name, drawn with the symbol graphics in place of its label field.
pub(super) fn draw_label(d: &mut dyn Draw, (at, anchor, size): (P, Anchor, f32), s: &SymbolInst, ink: Ink) {
    if s.label.is_empty() {
        return;
    }
    let ink = if ink == Ink::Line { Ink::Text } else { ink };
    with_field(d, &field_name(FieldKind::Label), |d| match s.user_defined.texts.get(&symbol_fields::key(FieldKind::Label, 0)) {
        Some(set) => symbol_fields::draw(d, symbol_fields::user_defined(s, set, at, TextStyle::plain(size, anchor, VAnchor::Middle)), &s.label, ink),
        None => d.text(at, &s.label, size, anchor, VAnchor::Middle, ink),
    });
}

#[cfg(test)]
mod tests;
