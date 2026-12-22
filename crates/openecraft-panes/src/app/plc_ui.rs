//! PLC hardware window: stations with racks and modules, bus systems with the port
//! connections and a topology view, device descriptions, automatic configuration and
//! the exchange with PLC programming systems (AutomationML, IEC 61131-3).

use crate::session::Session;
use openecraft_core::engine::{self, FieldValue, Op, TypedOp};
use openecraft_core::model::{PlcCard, Project};
use openecraft_core::plc_hw::{Hardware, PortRef, Scheme, Station};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stations,
    Bus,
    Descriptions,
}

#[derive(Default)]
pub struct PlcUi {
    pub open: bool,
    pub tab: Tab,
    pub station: String,
    pub rename: String,
    pub new_a: PortRef,
    pub new_b: PortRef,
    pub new_cable: String,
    /// The automatic configuration creates no bus cables.
    pub no_cables: bool,
}

pub enum Action {
    Auto,
    ExportAml,
    ImportAml,
    ExportIec,
    ImportDescriptions,
    AddStation,
    RemoveStation(String),
    Rename(String, String),
    Scheme(usize, Scheme),
    AddCard(String),
    Card(String, PlcCard),
    /// A rack with the next free number for the station.
    AddRack(String),
    /// The station and the number of a rack to remove.
    RemoveRack(String, String),
    AddNetwork,
    RemoveNetwork(String),
    Connect,
    Disconnect(usize),
    CreateCables,
}

/// A choice of the racks of the station `st` for a card: its rack's ID in `rack` (0: none).
pub fn rack_combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, rack: &mut u64, st: &Station) {
    let shown = st.racks.iter().find(|r| r.id == *rack).map_or("–", |r| r.number.as_str());
    egui::ComboBox::from_id_salt(id).width(50.0).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(rack, 0, "–");
        for r in &st.racks {
            ui.selectable_value(rack, r.id, &r.number);
        }
    });
}

pub fn combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut String, options: &[String], width: f32) {
    egui::ComboBox::from_id_salt(id).width(width).selected_text(value.as_str()).show_ui(ui, |ui| {
        ui.selectable_value(value, String::new(), "–");
        for o in options {
            ui.selectable_value(value, o.clone(), o);
        }
    });
}

/// The op that sets the PLC hardware of the project, now `before`, to `after`.
pub fn plc_op(before: &Hardware, after: Hardware) -> TypedOp {
    TypedOp::set_field(FieldValue::plc(before.clone()), FieldValue::plc(after))
}

/// The settings `data` of the card `card` instead of the project's (`plc::set_card`: a new start byte, or a new slot
/// for Rockwell addresses, readdresses the card), as an edit that stays open while the user drags or types in a field
/// of the row: one undo step at the commit after the gesture. The command `set_plc_card` is not used for it: it
/// would make one step per frame of a drag.
pub fn open_card(session: &mut Session, card: &str, data: PlcCard) -> Result<(), String> {
    let prj: &Project = &session.prj;
    let old = prj.plc_cards.get(card).cloned().unwrap_or_default();
    // The scheme of the station the card is in afterwards, as `plc::set_card` asks it.
    let rockwell = prj.plc.station_by_id(data.station).is_some_and(|s| s.scheme == Scheme::Rockwell);
    let moved = (old.start_byte, old.output_byte) != (data.start_byte, data.output_byte) || (rockwell && old.slot != data.slot);
    if !moved {
        // Nothing is readdressed: only the card settings change, made from the project's own field.
        let mut cards = prj.plc_cards.clone();
        cards.insert(card.into(), data);
        if cards == prj.plc_cards {
            return Ok(());
        }
        let op = TypedOp::set_field(FieldValue::plc_cards(prj.plc_cards.clone()), FieldValue::plc_cards(cards));
        return session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string());
    }
    let mut next = prj.clone();
    openecraft_core::plc::set_card(&mut next, card, data);
    let ops = engine::diff(prj, &next);
    if ops.is_empty() {
        return Ok(());
    }
    session.apply_ops(ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
}
