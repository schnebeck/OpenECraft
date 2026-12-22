//! Data of `crate::ops` that the project file holds (see `docs/architecture.md`).

use super::*;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use crate::geom::{P, R};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Clip {
    pub magic: String,
    /// Explicit insertion point for imported window macros.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<P>,
    /// Structure of the page the clip was copied from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub assignment: String,
    pub function: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub installation: String,
    pub location: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub other: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub product: String,
    pub symbols: Vec<SymbolInst>,
    /// Definitions needed when this clip is inserted into another project.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub symbol_defs: super::symlib::SymbolList,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub devices: BTreeMap<String, DeviceData>,
    /// Explicit literal accessory articles to add when extending an existing device.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub device_part_additions: BTreeMap<String, BTreeSet<String>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    /// Cable definitions owned by this clip, with their catalog references.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cables: Vec<Cable>,
    /// Strip data of the copied terminals: their order, jumpers and levels.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub strips: BTreeMap<String, StripData>,
    /// Pin order of the copied plug pins.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub plugs: BTreeMap<String, super::plugs::PlugData>,
    /// Cards of the copied PLC points and the stations they are plugged into.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub plc_cards: BTreeMap<String, PlcCard>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plc_stations: Vec<super::plc_hw::Station>,
    /// Auxiliary functions that stayed in the project when the main function of their device was cut (roadmap 2.19): the
    /// first of them is the main one until the clip is pasted.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub left_auxiliary: BTreeSet<u64>,
    pub wires: Vec<Wire>,
    pub texts: Vec<TextItem>,
    pub shapes: Vec<Shape>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dimensions: Vec<Dimension>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageItem>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conn_defs: Vec<ConnDef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cable_defs: Vec<CableDef>,
    #[serde(skip)]
    pub symbol_cache: crate::symlib::SymbolCache,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub junctions: Vec<Junction>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub structure_boxes: Vec<super::structure::StructureBox>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<super::region::Region>,
}

impl Clip {
    /// Turns the content by `rot` quarter turns clockwise around its origin after
    /// mirroring it at the vertical axis through the origin (as [`P::transform`]); the
    /// turns of symbols and connection symbols add to their own.
    pub fn transform(&mut self, rot: u8, mirror: bool) {
        if rot.is_multiple_of(4) && !mirror {
            return;
        }
        let f = |q: P| q.transform(rot, mirror);
        self.anchor = self.anchor.map(f);
        for s in &mut self.symbols {
            s.pos = f(s.pos);
            // Mirroring reverses the turn the symbol had.
            let own = if mirror { (4 - s.rot % 4) % 4 } else { s.rot % 4 };
            s.rot = (own + rot) % 4;
            s.mirror ^= mirror;
        }
        let angle = |a: f32| (a - 90.0 * f32::from(rot % 4)).rem_euclid(360.0);
        for w in &mut self.wires {
            w.a = f(w.a);
            w.b = f(w.b);
            if let Some(c) = &mut w.bend {
                *c = c.map(f);
            }
            for label in &mut w.labels {
                label.offset = f(label.offset);
                label.angle = angle(label.angle);
            }
        }
        for t in &mut self.texts {
            t.pos = f(t.pos);
            t.angle = angle(t.angle);
        }
        for s in &mut self.shapes {
            crate::graphics::map_shape(s, f);
            // A mirrored arc (or sector) runs the other way round from its start.
            if mirror && s.kind == ShapeKind::Arc {
                s.sweep = -s.sweep;
            }
        }
        for d in &mut self.dimensions {
            d.a = f(d.a);
            d.b = f(d.b);
        }
        // Images keep their size and turn: their middle goes round.
        for i in &mut self.images {
            let half = (i.b - i.a) * 0.5;
            let mid = f(i.a + half);
            (i.a, i.b) = (mid - half, mid + half);
            i.angle = angle(i.angle);
        }
        for c in &mut self.conn_defs {
            c.pos = f(c.pos);
        }
        for c in &mut self.cable_defs {
            c.a = f(c.a);
            c.b = f(c.b);
        }
        for j in &mut self.junctions {
            j.pos = f(j.pos);
            if mirror {
                j.mirror();
            }
            for _ in 0..rot % 4 {
                j.turn();
            }
        }
        for b in &mut self.structure_boxes {
            let r = R::from_points(f(b.a), f(b.b));
            (b.a, b.b) = (r.min, r.max);
        }
        for r in &mut self.regions {
            r.polygon.iter_mut().for_each(|q| *q = f(*q));
        }
    }

    /// Resolve a portable definition before consulting the destination project.
    pub fn symbol(&self, project: &Project, key: &str) -> Option<crate::symbols::SymbolRef> {
        if !key.starts_with(crate::symlib::PREFIX) {
            return project.symbol(key);
        }
        self.symbol_cache.table(&self.symbol_defs, &project.standards).get(key).or_else(|| project.symbol(key))
    }

    /// Full visible extent for previews; insertion still uses the clip's anchor.
    pub fn drawing_bounds(&self) -> R {
        let mut bounds = self.bounds();
        let symbols = self.symbol_cache.table(&self.symbol_defs, &Default::default());
        for instance in &self.symbols {
            if let Some(definition) = symbols.get(&instance.sym) {
                let b = definition.bounds;
                for q in [b.min, crate::geom::p(b.max.x,b.min.y), b.max, crate::geom::p(b.min.x,b.max.y)] {
                    bounds.extend(instance.pos + q.transform(instance.rot,instance.mirror));
                }
            }
        }
        bounds
    }
    /// Carry the definitions and catalog records used by these copied instances.
    pub fn include_project_data(&mut self, project: &Project) {
        crate::placements::detach_lone(&mut self.symbols.iter_mut().collect::<Vec<_>>(), project, crate::properties::row_texts);
        for instance in &self.symbols {
            let key = crate::symlib::scale_of(&instance.sym).0;
            if !self.symbol_defs.iter().any(|s| s.key == key) {
                if let Some(definition) = project.symbols.iter().find(|s| s.key == key) {
                    self.symbol_defs.push(definition.clone());
                }
            }
            if let Some(device) = project.devices.get(&instance.tag) {
                self.devices.entry(instance.tag.clone()).or_insert_with(|| device.clone());
            } else if project.device_id(&instance.tag).is_some_and(|id| project.property_rows.has_object(id)) {
                // A device with nothing but rows has no entry of its own.
                self.devices.entry(instance.tag.clone()).or_default();
            }
        }
        let cable_tags:BTreeSet<_>=self.symbols.iter().map(|s|s.tag.as_str())
            .chain(self.symbols.iter().map(|s|s.values.cable()))
            .chain(self.wires.iter().map(|w|w.cable.as_str()))
            .chain(self.conn_defs.iter().map(|x|x.cable.as_str()))
            .chain(self.cable_defs.iter().map(|x|x.cable.as_str())).filter(|t|!t.is_empty()).collect();
        for cable in &project.cables {
            if cable_tags.contains(cable.tag.as_str()) && !self.cables.iter().any(|c|c.tag==cable.tag) {
                self.cables.push(cable.clone());
            }
        }
        for number in self.devices.values().flat_map(|d|d.parts.iter().map(|p|p.number.as_str()))
            .chain(self.cables.iter().map(|c|c.part.as_str())).filter(|n|!n.is_empty()) {
            // A variant comes with its bases, or it would lose what it takes from them (roadmap 2.22).
            openecraft_parts::variant::push_with_bases(&mut self.parts, number, &|n| project.parts.iter().find(|p| p.number == n).cloned());
        }
        // The rows of the copied objects travel as text in their values (a pasted object has
        // new ids); the text is read like a row and becomes one again when it is changed.
        if !project.property_rows.is_empty() {
            for s in &mut self.symbols {
                for (key, text) in crate::properties::row_texts(project, s.id) {
                    s.values.insert_missing(key, text);
                }
            }
            for (tag, device) in &mut self.devices {
                for (key, text) in project.device_id(tag).map(|id| crate::properties::row_texts(project, id)).unwrap_or_default() {
                    device.values.entry(key).or_insert(text);
                }
            }
            for cable in &mut self.cables {
                for (key, text) in crate::properties::row_texts(project, cable.id) {
                    cable.values.entry(key).or_insert(text);
                }
            }
        }
        self.include_strip_plug_and_plc_data(project);
    }

    /// Turns the orders by designation of the strips and plugs of an older clip or macro into
    /// keys on its terminals and pins ([`terminal_order::upgrade`]), the levels by designation
    /// of its strips into levels and blocks ([`terminal_blocks::upgrade`]), then its jumpers by number
    /// into links ([`jumper_links::upgrade`]).
    pub fn upgrade_terminal_order(&mut self, project: &Project) {
        let kinds: BTreeMap<u64, bool> = self.symbols.iter().filter_map(|s| Some((s.id, terminal_order::kind_of(s, &*self.symbol(project, &s.sym)?)?))).collect();
        let mut all: Vec<&mut SymbolInst> = self.symbols.iter_mut().collect();
        terminal_order::upgrade(&mut all, self.strips.iter_mut(), self.plugs.iter_mut(), |s| kinds.get(&s.id).copied());
        let mut all: Vec<(bool, &mut SymbolInst)> = self.symbols.iter_mut().map(|s| (true, s)).collect();
        terminal_blocks::upgrade(&mut all, self.strips.iter_mut(), |s| kinds.get(&s.id).copied());
        let all: Vec<&SymbolInst> = self.symbols.iter().collect();
        // A terminal on the block of another designation is named by its designation alone, as
        // [`Project::terminal_key`] names it: the base of the block is a symbol of the clip.
        let base = |s: &SymbolInst| (s.block != 0).then(|| all.iter().find(|b| b.id == s.block && b.id != s.id && b.tag == s.tag)).flatten().map(|b| b.label.as_str());
        jumper_links::upgrade(&all, self.strips.iter_mut(), |s| kinds.get(&s.id) == Some(&true), |s| terminal_blocks::key(s, base(s)));
    }

    /// Whether the clip holds an order by designations of a strip or plug, or jumpers by number,
    /// of an older clip or macro ([`Clip::upgrade_terminal_order`]).
    pub fn has_legacy_order(&self) -> bool {
        self.strips.values().any(|d| !d.order.is_empty() || !d.levels.is_empty() || jumper_links::is_legacy(d)) || self.plugs.values().any(|d| !d.order.is_empty())
    }

    /// The strip, plug and PLC card data of the copied terminals, pins and PLC points;
    /// a jumper keeps the links between its copied terminals, joined over those not copied
    /// ([`jumper_links::copied`]).
    fn include_strip_plug_and_plc_data(&mut self, project: &Project) {
        let tags: BTreeSet<&str> = self.symbols.iter().map(|s| s.tag.as_str()).filter(|t| !t.is_empty()).collect();
        let mut strips = BTreeMap::new();
        let mut plugs = BTreeMap::new();
        for &tag in &tags {
            if let (Some(data), false) = (project.strips.get(tag), self.strips.contains_key(tag)) {
                let ids: BTreeSet<u64> = self.symbols.iter().filter(|s| s.tag == tag).map(|s| s.id).collect();
                let all: Vec<&SymbolInst> = project.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == tag).collect();
                strips.insert(tag.to_string(), StripData {
                    links: jumper_links::copied(&data.links, &ids, &all, tag),
                    ..data.clone()
                });
            }
            if let (Some(data), false) = (project.plugs.get(tag), self.plugs.contains_key(tag)) {
                plugs.insert(tag.to_string(), crate::model::plugs::PlugData { mate: None, ..data.clone() });
            }
        }
        let cards: Vec<(String, PlcCard)> = tags.iter().filter_map(|t| project.plc_cards.get(*t).map(|c| (t.to_string(), c.clone()))).collect();
        self.strips.extend(strips);
        self.plugs.extend(plugs);
        // The clip names stations and bus systems: their IDs mean nothing in the project it is pasted into.
        for (tag, card) in cards {
            if let Some(station) = project.plc.station_by_id(card.station) {
                if !self.plc_stations.iter().any(|s| s.name == station.name) {
                    self.plc_stations.push(project.plc.named(station));
                }
            }
            self.plc_cards.entry(tag).or_insert_with(|| project.plc.card_named(&card));
        }
    }

    /// Structure of the page the clip was copied from.
    pub fn structure(&self) -> crate::structure::Dt {
        crate::structure::Dt {
            assignment: self.assignment.clone(),
            function: self.function.clone(),
            installation: self.installation.clone(),
            location: self.location.clone(),
            other: self.other.clone(),
            product: self.product.clone(),
            name: String::new(),
        }
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
            && self.wires.is_empty()
            && self.texts.is_empty()
            && self.shapes.is_empty()
            && self.dimensions.is_empty()
            && self.images.is_empty()
            && self.conn_defs.is_empty()
            && self.cable_defs.is_empty()
            && self.junctions.is_empty()
            && self.structure_boxes.is_empty()
            && self.regions.is_empty()
    }

    pub fn bounds(&self) -> R {
        let mut r = R::nothing();
        for s in &self.symbols {
            r.extend(s.pos);
        }
        for w in &self.wires {
            r.extend(w.a);
            r.extend(w.b);
        }
        for t in &self.texts {
            r.extend(t.pos);
        }
        for s in &self.shapes {
            r.union(crate::graphics::shape_bounds(s));
        }
        for d in &self.dimensions {
            r.extend(d.a);
            r.extend(d.b);
        }
        for i in &self.images {
            r.extend(i.a);
            r.extend(i.b);
        }
        for c in &self.conn_defs {
            r.extend(c.pos);
        }
        for c in &self.cable_defs {
            r.extend(c.a);
            r.extend(c.b);
        }
        for j in &self.junctions {
            r.extend(j.pos);
        }
        for b in &self.structure_boxes {
            r.union(b.rect());
        }
        for x in &self.regions {
            r.union(x.bounds());
        }
        r
    }
}
