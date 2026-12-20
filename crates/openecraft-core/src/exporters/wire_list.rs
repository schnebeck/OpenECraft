//! The production wire list: the table the wire processing exporters write.

use crate::analysis::Analysis;
use crate::model::Project;
use crate::netlist::pin_designation;
use crate::table::Table;
use openecraft_i18n::{tr_const, tr_fmt};

/// Wire list for production (wire processing machines): one row per connection
/// with wire number, ends, colour, cross-section, the routed length if the devices
/// are placed in the panel layout, end treatment of both ends (stripping length,
/// ferrule or terminal, see [`crate::production::end_at`]) and
/// cable core. Panel wires come first, sorted by cross-section, colour and length
/// (machine batches).
pub fn production_wire_list(prj: &Project, an: &Analysis) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Wire no."), 0.8),
        (tr_const!("From"), 1.6),
        (tr_const!("To"), 1.6),
        (tr_const!("Colour"), 0.7),
        ("Cross-section", 0.9),
        (tr_const!("Length (mm)"), 0.9),
        (tr_const!("Strip (mm)"), 0.7),
        (tr_const!("Termination (from)"), 1.4),
        (tr_const!("Termination (to)"), 1.4),
        (tr_const!("Terminal parts"), 1.2),
        (tr_const!("Cable"), 0.8),
        (tr_const!("Core"), 0.6),
        (tr_const!("Potential"), 1.0),
    ]);
    // (routed length, cells, jump target)
    type Row = (Option<f32>, Vec<String>, Option<(usize, u64)>);
    let mut rows: Vec<Row> = Vec::new();
    let wire_ends = &an.ends;
    // A jumper between terminals is no wire to cut.
    for c in an.connections.iter().filter(|c| c.joint.is_empty()) {
        let (from, to) = (pin_designation(prj, c.a), pin_designation(prj, c.b));
        let length = an.wiring.iter().find(|w| (w.from == from && w.to == to) || (w.from == to && w.to == from)).map(|w| w.length);
        // Cable cores are processed with their cable, not as single wires.
        let ends = [(&from, &to), (&to, &from)].map(|(at, other)| wire_ends.end(prj, at, other, &c.cross_section).filter(|_| c.cable.is_empty()));
        let both = |f: &dyn Fn(&crate::production::EndTreatment) -> String| {
            let [a, b] = ends.map(|e| e.map(|e| f(&e)).unwrap_or_default());
            if a == b { a } else { format!("{a} / {b}") }
        };
        let [from_end, to_end] = [(&from, &to), (&to, &from)].map(|(at, other)| {
            let Some(e) = ends[usize::from(at == &to)] else { return String::new() };
            match wire_ends.twin(prj, at, other) {
                Some(t) => tr_fmt!("{}, together with the wire to {}", e.describe(), t.with),
                None => e.describe(),
            }
        });
        let target = Some((c.a.page, prj.pages[c.a.page].symbols[c.a.sym].id));
        rows.push((
            length,
            vec![
                c.number.clone(),
                from,
                to,
                c.color.clone(),
                c.cross_section.clone(),
                length.map(|l| format!("{l:.0}")).unwrap_or_default(),
                both(&|e| format!("{:.0}", e.strip)),
                from_end,
                to_end,
                both(&|e| if e.shared { "–".into() } else { e.part() }),
                c.cable.clone(),
                c.core.clone(),
                c.potential.clone(),
            ],
            target,
        ));
    }
    let cs = |r: &Vec<String>| crate::production::cross_section_mm2(&r[4]).unwrap_or(0.0);
    rows.sort_by(|a, b| {
        b.0.is_some()
            .cmp(&a.0.is_some())
            .then(cs(&a.1).total_cmp(&cs(&b.1)))
            .then(a.1[3].cmp(&b.1[3]))
            .then(a.0.unwrap_or(0.0).total_cmp(&b.0.unwrap_or(0.0)))
    });
    for (_, row, target) in rows {
        t.push(row, target);
    }
    t
}
