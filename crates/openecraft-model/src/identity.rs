//! The hidden ids ([`crate::objectid`]) of the objects of a project: all of them
//! listed, the ids of the devices (named by their tags), the client of a working copy.

use crate::model::Project;
use std::collections::{BTreeMap, BTreeSet};

/// The fields of the project whose holders [`Project::each_ref_mut`] walks: the names its `only`
/// and [`Project::bind_devices_of`] take.
const REF_FIELDS: [&str; 13] = ["pages", "layout", "harnesses", "field", "model_options", "pct_loops", "electrical", "review", "inspection", "fluid", "plc", "simulation", "wiring_marks"];

impl Project {
    /// Every hidden id stored in the project: pages and the objects on them, the
    /// panel layout, cables, harnesses, field wiring, the content of inactive options,
    /// the devices, the levels of the structure identifiers, the pre-planning and the bus systems
    /// and stations of the PLC hardware.
    pub fn object_ids(&self) -> Vec<u64> {
        let mut ids = Vec::new();
        for pg in &self.pages {
            ids.push(pg.id);
            ids.extend(crate::options::item_ids(pg));
        }
        ids.extend(self.ids_off_pages());
        ids
    }

    /// The ids of [`Self::object_ids`] after those of the pages and their items.
    pub fn ids_off_pages(&self) -> Vec<u64> {
        let mut ids = Vec::new();
        for e in &self.layout.enclosures {
            ids.push(e.id);
            ids.extend(e.items.iter().map(|i| i.id));
            ids.extend(e.inner_walls.iter().map(|w| w.id).chain(e.paths.iter().map(|p| p.id)).chain(e.door_crossings.iter().map(|c| c.id)));
            ids.extend(e.planes.iter().map(|p| p.id).chain(e.constraints.iter().map(|c| c.id)));
            ids.extend(e.obstructions.iter().map(|o| o.id).chain(e.task_areas.iter().map(|t| t.id)).chain(e.observers.iter().map(|o| o.id)));
        }
        for b in &self.layout.buildings {
            ids.push(b.id);
            ids.extend(b.levels.iter().map(|l| l.id).chain(b.shafts.iter().map(|s| s.id)));
            ids.extend(b.levels.iter().flat_map(|l| l.escape_routes.iter().map(|r| r.id)));
        }
        ids.extend(self.layout.site_links.iter().map(|l| l.id).chain(self.layout.route_rules.iter().map(|r| r.id)));
        ids.extend(self.cables.iter().map(|c| c.id));
        ids.extend(self.cables.iter().flat_map(|c| c.row_ids()));
        ids.extend(self.harnesses.iter().map(|h| h.id));
        let f = &self.field;
        ids.extend(f.nodes.iter().map(|x| x.id).chain(f.segments.iter().map(|x| x.id)).chain(f.outlines.iter().map(|x| x.id)));
        ids.extend(f.bonds.iter().map(|x| x.id).chain(f.accessories.iter().map(|x| x.id)));
        ids.extend(self.switched_off_ids());
        ids.extend(self.names.values());
        ids.extend(self.devices.values().flat_map(|d| &d.parts).map(|r| r.id).filter(|id| *id != 0));
        ids.extend(self.structures.segments.iter().map(|s| s.id).filter(|id| *id != 0));
        ids.extend(self.preplanning.ids());
        ids.extend(self.records.keys());
        // Bus systems and PLC stations (roadmap 2.30 PR 1 and 2): a file of older builds gives them IDs on load.
        ids.extend(self.plc.networks.iter().map(|n| n.id).chain(self.plc.stations.iter().map(|s| s.id)).filter(|id| *id != 0));
        // The bus ports of other devices (PR 5) and the racks (PR 3).
        ids.extend(self.plc.ports.iter().map(|p| p.id).filter(|id| *id != 0));
        ids.extend(self.plc.stations.iter().flat_map(|s| &s.racks).map(|r| r.id).filter(|id| *id != 0));
        ids
    }

    /// The hidden id of the device with `tag`.
    pub fn device_id(&self, tag: &str) -> Option<u64> {
        self.names.get(tag).copied()
    }

    /// Writes the own value of a property of the function (symbol) `id` ([`crate::properties::put`]).
    pub fn put_function_value(&mut self, id: u64, key: &str, value: &str) {
        crate::properties::put(self, &crate::properties::Object::Function(id), key, value);
    }

    /// Writes the own value of a property of the device `tag` ([`crate::properties::put`]).
    pub fn put_device_value(&mut self, tag: &str, key: &str, value: &str) {
        crate::properties::put(self, &crate::properties::Object::Device(tag.into()), key, value);
    }

    /// Writes the own value of a property of the cable `tag` ([`crate::properties::put`]).
    pub fn put_cable_value(&mut self, tag: &str, key: &str, value: &str) {
        crate::properties::put(self, &crate::properties::Object::Cable(tag.into()), key, value);
    }

    /// The rows of an object as key and text ([`crate::properties::row_texts`]).
    pub fn row_values(&self, object: u64) -> Vec<(String, String)> {
        crate::properties::row_texts(self, object)
    }

    /// The text rows of the built-in property `key`, to change in place.
    pub fn row_texts_mut(&mut self, key: &str) -> impl Iterator<Item = &mut String> {
        let prop = crate::schema::builtin_by_name(key).map(|d| d.id);
        self.property_rows.texts_mut(prop.unwrap_or_default()).filter(move |_| prop.is_some())
    }

    /// The own text of a property of the device `tag` ([`crate::properties::own`]).
    pub fn device_own(&self, tag: &str, key: &str) -> Option<std::borrow::Cow<'_, str>> {
        let d = self.devices.get(tag);
        match self.device_id(tag) {
            Some(id) => crate::properties::own(self, id, d.map_or(crate::properties::no_values(), |d| &d.values), key),
            None => crate::properties::map_text(self, &d?.values, key),
        }
    }

    /// Tags that name a device: placed, unplaced and of the cabinet layouts.
    pub fn device_tags(&self) -> BTreeSet<&str> {
        let placed = self.pages.iter().flat_map(|pg| pg.symbols.iter()).map(|s| s.tag.as_str());
        placed.chain(self.unplaced_tags()).filter(|t| !t.is_empty()).collect()
    }

    /// Whether every device and every structure identifier has an id and no id is left
    /// over.
    pub fn device_ids_current(&self) -> bool {
        let tags = self.device_tags();
        tags.len() == self.names.keys().filter(|t| crate::model::names::lost_rows(t).is_empty()).count()
            && tags.iter().all(|t| self.names.contains_key(*t))
            && !self.has_dead_rows()
            && self.structure_ids_current()
            && crate::model::part_refs::settled(self.devices.values())
    }

    /// Whether property rows of objects that are gone are left (see [`Project::sync_device_ids`]).
    fn has_dead_rows(&self) -> bool {
        if self.property_rows.is_empty() {
            return false;
        }
        let live = self.live_ids();
        let schema = crate::schema::Schema::of(self);
        self.property_rows.has_dead(|id| live.contains(&id), |p| schema.by_id(p).is_some())
    }

    /// The ids of all objects, and 0 for the project itself.
    fn live_ids(&self) -> BTreeSet<u64> {
        self.object_ids().into_iter().chain([0]).collect()
    }

    /// Gives every device without one an id and drops the ids of devices that are
    /// gone. A renamed device brings its id along ([`crate::ops::rename_device`]). The
    /// levels of the structure identifiers get theirs too ([`Project::sync_structure_ids`]).
    pub fn sync_device_ids(&mut self) {
        self.sync_structure_ids();
        let tags: BTreeSet<String> = self.device_tags().into_iter().map(String::from).collect();
        // The id of a name whose structure row the file lacks stays (`verify` lists it): its values stay with it.
        self.names.retain(|t, _| tags.contains(t) || !crate::model::names::lost_rows(t).is_empty());
        for tag in tags {
            if !self.names.contains_key(&tag) {
                let id = self.new_id();
                self.names.insert(tag, id);
            }
        }
        self.adopt_device_ids();
        self.bind_devices();
        self.settle_part_refs();
        // The values of an object that is gone go with it; those of a removed definition
        // or of a property this version does not know stay, hidden.
        if self.has_dead_rows() {
            let live = self.live_ids();
            let known: BTreeSet<_> = self.property_rows.props().into_iter().filter(|p| crate::schema::Schema::of(self).by_id(*p).is_some()).collect();
            self.property_rows.retain_objects(|id| live.contains(&id), |p| known.contains(&p));
        }
    }

    /// Gives the part references without an id, or with one another row has, an id and a role
    /// ([`crate::model::part_refs::settle`], roadmap 2.22).
    pub fn settle_part_refs(&mut self) {
        if crate::model::part_refs::settled(self.devices.values()) {
            return;
        }
        let mut devices = std::mem::take(&mut self.devices);
        let parts = std::mem::take(&mut self.parts);
        // The parts of the project: an assigned part is copied into it (`parts::ensure_in_project`).
        let own = |n: &str| parts.iter().find(|p| p.number == n);
        // A variant of an accessory is an accessory: its role comes from the resolved part (roadmap 2.22).
        let resolved: Vec<openecraft_parts::Part> = parts.iter().filter(|p| p.inherits()).map(|p| openecraft_parts::variant::resolve(p, &own).into_owned()).collect();
        let find = |n: &str| resolved.iter().find(|p| p.number == n).or_else(|| own(n));
        crate::model::part_refs::settle(devices.values_mut(), &find, &mut || self.new_id());
        self.parts = parts;
        self.devices = devices;
    }

    /// The kinds of [`Project::library_keys`] that are one item, keyed `project`: their ID is
    /// always the derived one, so that two branches that each add the item agree on it.
    pub const ONE_ITEM_KINDS: [&'static str; 2] = ["plot_style_table", "dictionary"];

    /// The keys of the library items by kind, as the library files of a project folder
    /// name them (`storage::library`): one item of a kind per key. A report form is keyed by
    /// its report; the plot style table and the dictionary are one item each, keyed `project`; a
    /// labeling scheme, a report definition, a check scheme, a view definition, a revision style, an
    /// import scheme, an export profile and a numbering scheme of the revision index by its name; a
    /// segment definition by its key, a stored script by its name.
    pub fn library_keys(&self) -> [(&'static str, Vec<&str>); 27] {
        fn names<T>(list: &[T], key: impl Fn(&T) -> &str) -> Vec<&str> {
            list.iter().map(key).filter(|k| !k.is_empty()).collect()
        }
        let (forms, db) = (&self.forms, &self.property_db);
        [
            ("part", names(&self.parts, |p| &p.number)),
            ("symbol", names(&self.symbols[..], |s| &s.key)),
            ("title_block", names(&forms.title_blocks, |f| &f.name)),
            ("plot_frame", names(&forms.frames, |f| &f.name)),
            ("macro", names(&self.layout.macros, |m| &m.name)),
            ("report_scheme", names(&forms.schemes, |s| &s.name)),
            ("property_scheme", names(&db.schemes, |s| &s.name)),
            ("function_definition", names(&db.functions, |f| &f.key)),
            ("property", names(&db.properties, |p| &p.key)),
            ("table", names(&db.replacements, |t| &t.name)),
            ("page_template", names(&self.page_templates, |t| &t.name)),
            ("layer", names(&self.layers, |l| &l.name)),
            ("report_form", forms.reports.keys().map(|r| r.as_str()).filter(|k| !k.is_empty()).collect()),
            ("rule_set", names(&self.electrical.rule_sets, |r| &r.name)),
            ("plot_style_table", self.plot_table.iter().map(|_| "project").collect()),
            ("dictionary", (!self.languages.dictionary.is_empty()).then_some("project").into_iter().collect()),
            ("labeling_scheme", names(&self.marking.schemes, |s| &s.name)),
            ("page_type", names(&self.page_types, |t| &t.key)),
            ("report_definition", names(&forms.report_defs, |r| &r.name)),
            ("check_scheme", names(&self.check_settings.schemes, |s| &s.name)),
            ("view_definition", names(&forms.view_defs, |v| &v.name)),
            ("revision_style", names(&self.revision_marking.styles, |s| &s.name)),
            ("import_scheme", names(&self.integration.import_schemes, |s| &s.name)),
            ("export_profile", names(&self.integration.export_profiles, |p| &p.name)),
            ("revision_index_scheme", names(&self.revision_marking.index_schemes, |s| &s.name)),
            ("segment_definition", names(&self.preplanning.definitions, |d| &d.key)),
            ("script", names(&self.scripts, |s| &s.name)),
        ]
    }

    /// The ID of a library item without one of its own in [`Project::library_ids`]: derived
    /// from the standard `general`, the kind and the key, as the library files of the first
    /// version named every item (`storage::library`).
    pub fn derived_library_id(kind: &str, key: &str) -> String {
        Project::derived_standard_library_id("general", kind, key)
    }

    /// The ID derived from a standard, a kind and a key: that of a shipped symbol (roadmap 3.32).
    pub fn derived_standard_library_id(standard: &str, kind: &str, key: &str) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(format!("{standard}/{kind}/{key}").as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect()
    }

    /// The hidden ID of the library item `key` of `kind`: its own, or else the derived one.
    pub fn library_id(&self, kind: &str, key: &str) -> String {
        self.library_ids.get(kind).and_then(|ids| ids.get(key)).cloned().unwrap_or_else(|| Project::derived_library_id(kind, key))
    }

    /// Gives the library items added since `before` a hidden ID (a UUIDv7) and drops the
    /// IDs of items that are gone. An item of `before` keeps its ID, also the derived one
    /// of an item without its own, which [`Project::library_ids`] does not hold: the files
    /// of the other items stay as they are. When the keys of a kind lost one key and
    /// gained one, that is a rename and the ID goes along; the typed operations of 3.5 will
    /// carry the ID instead. While two items of a kind share a key (a name typed over that of
    /// another), the IDs of the keys gone in that edit are kept for the next one, so that the rename
    /// that follows takes its ID along. An ID two items share stays with the item it is derived from, else with the first;
    /// the other gets a new one. The item of a kind of [`Project::ONE_ITEM_KINDS`] keeps the
    /// derived ID; a check scheme's item has the scheme's own ID.
    pub fn sync_library_ids(&mut self, before: &Project) {
        let prior: BTreeMap<&str, BTreeSet<&str>> = before.library_keys().into_iter().map(|(kind, keys)| (kind, keys.into_iter().collect())).collect();
        let mut old = std::mem::take(&mut self.library_ids);
        // The ID of every item by kind and key, and whether it is the one derived from that key.
        let mut found: Vec<(&'static str, String, String, bool)> = Vec::new();
        for (kind, keys) in self.library_keys() {
            let stored = old.remove(kind).unwrap_or_default();
            let count = keys.len();
            let keys: BTreeSet<&str> = keys.into_iter().collect();
            let known: BTreeSet<&str> = prior.get(kind).into_iter().flatten().copied().chain(stored.keys().map(String::as_str)).collect();
            let had = |key: &str| stored.get(key).cloned().unwrap_or_else(|| Project::derived_library_id(kind, key));
            let gone: Vec<&str> = known.difference(&keys).copied().collect();
            let new: Vec<&str> = keys.difference(&known).copied().collect();
            // The keys gone in this edit; the others were kept by the edit before.
            let now: Vec<&str> = gone.iter().copied().filter(|key| prior.get(kind).is_some_and(|prior| prior.contains(key))).collect();
            let renamed = match (&now[..], &gone[..], &new[..]) {
                ([gone], _, [new]) | ([], [gone], [new]) => Some((*new, had(gone))),
                _ => None,
            };
            if count != keys.len() && renamed.is_none() {
                found.extend(now.iter().map(|gone| (kind, gone.to_string(), had(gone), false)));
            }
            for key in keys {
                // A check scheme holds its ID (#1126): its library item has that one.
                let held = (kind == "check_scheme").then(|| self.check_settings.schemes.iter().find(|s| s.name == key)).flatten().map(|s| s.id.clone()).filter(|id| !id.is_empty());
                let id = held.unwrap_or_else(|| match &renamed {
                    Some((new, id)) if *new == key => id.clone(),
                    _ if known.contains(key) => had(key),
                    _ => String::new(),
                });
                let own = id == Project::derived_library_id(kind, key);
                found.push((kind, key.to_string(), id, own));
            }
        }
        let mut used: BTreeSet<String> = found.iter().filter(|f| f.3).map(|f| f.2.clone()).collect();
        for (kind, key, id, own) in found {
            if own || Project::ONE_ITEM_KINDS.contains(&kind) {
                continue;
            }
            let id = if id.is_empty() || !used.insert(id.clone()) { crate::uuid::v7() } else { id };
            used.insert(id.clone());
            self.library_ids.entry(kind.to_string()).or_default().insert(key, id);
        }
    }

    /// [`Project::sync_library_ids`] after an edit from `before`, when it added, removed or
    /// renamed library items: an edit of their content or their order alone leaves the IDs
    /// as they are.
    pub fn follow_library_ids(&mut self, before: &Project) {
        if self.library_ids == before.library_ids && same_library_keys(self, before) {
            return;
        }
        self.sync_library_ids(before);
    }

    /// Calls `sym` with every symbol on a page and of an inactive option, `cable` with the text and
    /// the reference of every wire, connection definition and cable definition there, and `device`
    /// with the text and the reference of every device of the cabinet layouts (enclosures and panel
    /// items, their device and their owner), of the harnesses (connectors at the nodes, end
    /// treatments, and the device tag of both connection points of a connection, without the pin)
    /// and of the accessories of field cables, the cables of bus connections, field routes and cable
    /// accessories, and of the devices the side tables list (loops, safety
    /// subsystems, change requests, inspection records, fluid groups and links with their keys, PLC station heads, solar
    /// arrays, earth electrodes, bar joints, simulation motions and steps), of the connection points of wiring marks,
    /// terminations and connection sources (the device of `tag:pin`) and of the route keys of frozen routes, control
    /// points and layings (the devices of the ends, or the cable): the references that name a device or a cable by id,
    /// [`crate::model::device_ref`]. The cables are looked up once, and only when a holder asks.
    /// `only` names the one field of the project to walk ([`REF_FIELDS`]); `None` walks them all.
    /// `unsettled`: a page whose holders are bound as their texts say is left out ([`page_settled`]), as the
    /// walk would change nothing on it and copy it if it is shared.
    fn each_ref_mut(
        &mut self,
        only: Option<&str>,
        unsettled: bool,
        mut sym: impl FnMut(&crate::model::name_table::NameTable, &Cables, &mut crate::model::SymbolInst),
        mut cable: impl FnMut(&Cables, &mut String, &mut crate::model::device_ref::CableRef),
        mut device: impl FnMut(&crate::model::name_table::NameTable, &mut String, &mut crate::model::device_ref::DeviceRef),
    ) {
        let names = &self.names;
        let cables = Cables::of(&self.cables);
        debug_assert!(only.is_none_or(|o| REF_FIELDS.contains(&o)), "no device references in field {only:?}");
        let walks = |field: &str| only.is_none_or(|o| o == field);
        if walks("pages") {
            self.pages.iter_mut().filter(|pg| !unsettled || !page_settled(pg, names, &cables)).for_each(|pg| page_refs(pg, names, &cables, &mut sym, &mut cable));
        }
        let mut held = |text: &mut String, r: &mut crate::model::device_ref::DeviceRef| {
            if !text.is_empty() || r.id().is_some() {
                device(names, text, r);
            }
        };
        if walks("layout") {
            for e in &mut self.layout.enclosures {
                held(&mut e.device_tag, &mut e.device);
                held(&mut e.owner_device, &mut e.owner);
                for crate::model::panel::PanelItem { tag, device, owner_device, owner, .. } in &mut e.items {
                    held(tag, device);
                    held(owner_device, owner);
                }
            }
        }
        // The connection points and route keys (roadmap 2.2b PR 4, part 4): the device of each `tag:pin`, the
        // devices of the ends of a wire or tube route `a|b`, the cable of a cable route. A map keyed by them is
        // built again (a key that changes moves; one that meets a key that stays joins it as `tag_fields::visit` does).
        let mut point = |t: &mut crate::model::device_ref::DeviceText| {
            let (text, r) = t.parts_mut();
            point_ref(text, r, &mut held);
        };
        if walks("wiring_marks") {
            self.wiring_marks.iter_mut().flat_map(|m| [&mut m.from, &mut m.to]).for_each(&mut point);
        }
        if walks("layout") {
            let l = &mut self.layout;
            l.terminations.iter_mut().flat_map(|crate::model::panel::WireTermination { at, to, .. }| [at, to]).for_each(&mut point);
            l.connection_sources.iter_mut().flat_map(|c| [&mut c.source, &mut c.target]).for_each(&mut point);
            let mut route = |t: &mut crate::model::device_ref::RouteText| route_ref(t, &mut held, &mut |text, r| cable(&cables, text, r));
            l.frozen.iter_mut().for_each(|f| route(&mut f.key));
            l.controls.iter_mut().flat_map(|c| std::iter::once(&mut c.key).chain(&mut c.follow).chain(&mut c.further)).for_each(&mut route);
            l.route_rules.iter_mut().filter_map(|r| r.wire_mut()).for_each(&mut route);
            rebuild(&mut l.laying, |k| route(k), |_, _| {});
        }
        if walks("fluid") {
            rebuild(&mut self.fluid.links, |k| {
                let (text, r) = k.parts_mut();
                held(text, r);
            }, |kept, moved| kept.extend(moved));
        }
        // Side tables of the layout (roadmap 2.2b PR 4): bar joints, solar arrays, earth electrodes.
        let mut text = |t: &mut crate::model::device_ref::DeviceText| {
            let (text, r) = t.parts_mut();
            held(text, r);
        };
        if walks("layout") {
            for pl in self.layout.manufacturing.bars.iter_mut().filter_map(|b| b.place.as_mut()) {
                text(&mut pl.start_joint);
                text(&mut pl.end_joint);
            }
            let buildings = self.layout.buildings.iter_mut();
            for a in self.layout.plot.solar.iter_mut().chain(buildings.flat_map(|b| b.roofs.iter_mut().flat_map(|r| &mut r.solar))) {
                let crate::model::panel::PvArray { device, earthing, combiner, strings, .. } = a;
                [device, earthing, combiner].into_iter().chain(strings.iter_mut().map(|s| &mut s.inverter)).for_each(&mut text);
            }
            self.layout.buildings.iter_mut().flat_map(|b| &mut b.electrodes).for_each(|e| text(&mut e.busbar));
        }
        if walks("harnesses") {
            for h in &mut self.harnesses {
                for c in &mut h.connections {
                    let mut changed = false;
                    for end in c.iter_mut() {
                        let (text, r) = end.parts_mut();
                        changed |= point_ref(text, r, &mut held);
                    }
                    // A connection whose ends changed keeps the order of its key, so it is found by it; the others keep their order.
                    if changed {
                        crate::model::harness::sort_ends(c);
                    }
                }
                for c in h.nodes.iter_mut().flat_map(|n| &mut n.connectors) {
                    let (text, r) = c.parts_mut();
                    held(text, r);
                }
                for crate::model::harness::End { device, device_ref, .. } in &mut h.ends {
                    held(device, device_ref);
                }
            }
        }
        if walks("field") {
            for crate::model::field::Accessory { at, at_device, .. } in &mut self.field.accessories {
                held(at, at_device);
            }
        }
        // The cables of the side tables (roadmap 2.2b PR 4): bus connections, field routes and cable accessories.
        let mut cable_text = |field: &str, texts: &mut dyn Iterator<Item = &mut crate::model::device_ref::CableText>| {
            if walks(field) {
                for t in texts.filter(|t| !t.is_empty() || t.id().is_some()) {
                    let (text, r) = t.parts_mut();
                    cable(&cables, text, r);
                }
            }
        };
        cable_text("plc", &mut self.plc.connections.iter_mut().map(|crate::model::plc_hw::BusConnection { cable, .. }| cable));
        let routes = self.field.routes.iter_mut().map(|crate::model::field::RouteDef { cable, .. }| cable);
        cable_text("field", &mut routes.chain(self.field.accessories.iter_mut().map(|crate::model::field::Accessory { cable, .. }| cable)));
        // The side tables that list devices (roadmap 2.2b PR 4): loops, safety subsystems, change requests, inspection records.
        let mut list = |field: &str, texts: &mut dyn Iterator<Item = &mut crate::model::device_ref::DeviceText>| {
            if walks(field) {
                texts.for_each(|t| {
                    let (text, r) = t.parts_mut();
                    held(text, r);
                });
            }
        };
        list("pct_loops", &mut self.pct_loops.iter_mut().flat_map(|l| &mut l.devices));
        list("electrical", &mut self.electrical.safety.iter_mut().flat_map(|f| &mut f.subsystems).flat_map(|s| s.devices.iter_mut().chain(&mut s.channel2)));
        list("review", &mut self.review.requests.iter_mut().flat_map(|r| &mut r.devices));
        list("inspection", &mut self.inspection.results.iter_mut().map(|r| &mut r.circuit).chain(self.inspection.sources.iter_mut().map(|crate::model::inspection::SourceResult { device, .. }| device)));
        list("fluid", &mut self.fluid.groups.iter_mut().flat_map(|crate::model::electrofluid::DeviceGroup { tag, members, .. }| std::iter::once(tag).chain(members)).chain(self.fluid.links.values_mut().flatten()));
        list("plc", &mut self.plc.stations.iter_mut().map(|crate::model::plc_hw::Station { tag, .. }| tag).chain(self.plc.ports.iter_mut().map(|crate::model::plc_hw::BusPort { device, .. }| device)));
        let sim = &mut self.simulation;
        list("simulation", &mut sim.motions.iter_mut().flat_map(|m| m.forward.iter_mut().chain(&mut m.back).chain(m.switches.iter_mut().map(|crate::model::simulation::Cam { device, .. }| device))).chain(sim.scenarios.iter_mut().flat_map(|s| &mut s.steps).filter_map(crate::model::simulation::Step::device_mut)));
        if walks("model_options") {
            let held = &mut self.model_options;
            held.switched_off_pages.iter_mut().chain(&mut held.lost).for_each(|p| item_refs(&mut p.item, names, &cables, &mut sym, &mut cable));
        }
    }

    /// Binds every symbol to the device of its tag (a cable symbol to the cable of its tag), every
    /// wire, connection definition and cable definition to the cable of its text, and every
    /// enclosure, panel item, harness connector, end and connection point and cable accessory to
    /// the devices of its texts: a tag that
    /// has a row joins that device or cable, a reference that disagrees with its text (a copy from
    /// another project, a text set without the setter) is looked up again. Texts without a row
    /// stay unbound.
    pub fn bind_devices(&mut self) {
        self.bind_devices_in(None);
    }

    /// [`Project::bind_devices`] for the holders of one field (`pages`, `layout`, `harnesses`,
    /// `field`) only: a whole field that came back is bound by its texts, while the holders of the
    /// other fields keep their ids even when their texts are behind a row that changed earlier in
    /// the step ([`Project::settle_device_refs`] brings them up at its end).
    pub fn bind_devices_of(&mut self, field: &str) {
        self.bind_devices_in(Some(field));
    }

    fn bind_devices_in(&mut self, only: Option<&str>) {
        self.each_ref_mut(
            only,
            true,
            |names, cables, s| {
                let cable_symbol = !s.tag.is_empty() && s.is_cable_symbol();
                if s.tag.is_empty() || cable_symbol {
                    s.device = Default::default();
                } else if names.tag_of(s.device.0) != Some(s.tag.as_str()) {
                    s.device = crate::model::device_ref::DeviceRef(names.get(s.tag.as_str()).copied().unwrap_or(0));
                }
                if !cable_symbol {
                    s.cable_ref = Default::default();
                } else if cables.id_of(&s.tag) != s.cable_ref.0 {
                    s.cable_ref = crate::model::device_ref::CableRef(cables.id_of(&s.tag));
                }
            },
            |cables, text, r| {
                if text.is_empty() {
                    *r = Default::default();
                } else if cables.id_of(text) != r.0 {
                    *r = crate::model::device_ref::CableRef(cables.id_of(text));
                }
            },
            |names, text, r| {
                if text.is_empty() {
                    *r = Default::default();
                } else if names.tag_of(r.0) != Some(text.as_str()) {
                    *r = crate::model::device_ref::DeviceRef(names.get(text.as_str()).copied().unwrap_or(0));
                }
            },
        );
    }

    /// Binds the symbols, cable holders and layout, harness and accessory devices that are not bound to the device or cable of their
    /// text, if it has a row; the bound ones keep their id even when their text is behind the row
    /// ([`Project::settle_device_refs`] brings it up).
    pub fn bind_unbound_devices(&mut self) {
        self.each_ref_mut(
            None,
            true,
            |names, cables, s| {
                if s.tag.is_empty() {
                    return;
                }
                if s.is_cable_symbol() {
                    if s.cable_ref.id().is_none() {
                        s.cable_ref = crate::model::device_ref::CableRef(cables.id_of(&s.tag));
                    }
                } else if s.device.id().is_none() {
                    s.device = crate::model::device_ref::DeviceRef(names.get(s.tag.as_str()).copied().unwrap_or(0));
                }
            },
            |cables, text, r| {
                if r.id().is_none() && !text.is_empty() {
                    *r = crate::model::device_ref::CableRef(cables.id_of(text));
                }
            },
            |names, text, r| {
                if r.id().is_none() && !text.is_empty() {
                    *r = crate::model::device_ref::DeviceRef(names.get(text.as_str()).copied().unwrap_or(0));
                }
            },
        );
    }

    /// Unbinds every holder and keeps the rows of the four device tables under pending ids:
    /// the references and the tables as a project read from its written form has them, before
    /// [`Project::adopt_device_ids`] and [`Project::bind_devices`].
    pub fn unbind_devices(&mut self) {
        self.devices.forget_ids();
        self.strips.forget_ids();
        self.plugs.forget_ids();
        self.plc_cards.forget_ids();
        self.each_ref_mut(
            None,
            false,
            |_, _, crate::model::SymbolInst { device, cable_ref, .. }| {
                *device = Default::default();
                *cable_ref = Default::default();
            },
            |_, _, r| *r = Default::default(),
            |_, _, r| *r = Default::default(),
        );
    }

    /// The ids every holder is bound to (0: unbound), in the order of the walk of
    /// [`Project::bind_devices`]: references take no part in `==`, so two projects are bound
    /// alike when these are equal.
    pub fn bound_ids(&mut self) -> Vec<u64> {
        let ids = std::cell::RefCell::new(Vec::new());
        self.each_ref_mut(
            None,
            false,
            |_, _, s| ids.borrow_mut().extend([s.device.0, s.cable_ref.0]),
            |_, _, r| ids.borrow_mut().push(r.0),
            |_, _, r| ids.borrow_mut().push(r.0),
        );
        ids.into_inner()
    }

    /// Binds every symbol of `symbols` (`None`: every symbol) that shows one of `tags` to the device the
    /// tag names now (unbound when none does): what a step renamed ([`Project::bind_step`]). No walk when there is none.
    pub(crate) fn bind_shown(&mut self, tags: &std::collections::HashSet<&str>, symbols: Option<&std::collections::HashSet<u64>>) {
        if tags.is_empty() || symbols.is_some_and(|ids| ids.is_empty()) {
            return;
        }
        self.each_ref_mut(
            None,
            true,
            |names, _, s| {
                if !s.is_cable_symbol() && tags.contains(s.tag.as_str()) && symbols.is_none_or(|ids| ids.contains(&s.id)) {
                    s.device = crate::model::device_ref::DeviceRef(names.get(s.tag.as_str()).copied().unwrap_or(0));
                }
            },
            |_, _, _| {},
            |_, _, _| {},
        );
    }

    /// After a set of ops, patches or fields came back (undo, redo, a change set): the row of a
    /// device or cable decides the text of the holders bound to it, then every holder is bound by
    /// its text.
    pub fn settle_device_refs(&mut self) {
        self.refresh_device_tags();
        self.bind_devices();
    }

    /// Names what a file named by id (the store form of roadmap 2.2b PR 5) by the tags of the ids:
    /// the rows of the four device tables and every holder ([`Project::refresh_device_tags`]). An id
    /// of `rowless` stands for the device or cable of its tag; a device without a row gets its id back.
    pub(crate) fn resolve_device_keys(&mut self, rowless: &crate::model::names::Rowless) {
        if !rowless.is_empty() {
            self.name_rowless(rowless);
        }
        let names = &self.names;
        let mut resolve = |tag_of: &dyn Fn(u64) -> Option<String>| {
            self.devices.resolve_keys(tag_of);
            self.strips.resolve_keys(tag_of);
            self.plugs.resolve_keys(tag_of);
            self.plc_cards.resolve_keys(tag_of);
        };
        // The row of the id that has the name first: one of a joined id takes only a tag that is free.
        resolve(&|id| names.tag_of(id).map(String::from));
        resolve(&|id| rowless.devices.get(&id).cloned());
        self.refresh_device_tags();
    }

    /// Names every holder of an id of `rowless` by its tag and binds it to what has the tag now.
    fn name_rowless(&mut self, rowless: &crate::model::names::Rowless) {
        use crate::model::device_ref::{CableRef, DeviceRef};
        let waiting = |t: &String| t.strip_prefix('?').and_then(|id| id.parse::<u64>().ok());
        let tables = self.devices.keys().chain(self.strips.keys()).chain(self.plugs.keys()).chain(self.plc_cards.keys());
        let named = std::cell::RefCell::new(tables.filter_map(waiting).collect::<BTreeSet<u64>>());
        self.each_ref_mut(
            None,
            false,
            |_, _, s| named.borrow_mut().extend(s.device.id()),
            |_, _, _| {},
            |_, _, r| named.borrow_mut().extend(r.id()),
        );
        for id in named.into_inner() {
            let Some(tag) = rowless.devices.get(&id) else { continue };
            if self.names.tag_of(id).is_none() && !self.names.contains_key(tag.as_str()) {
                self.names.insert(tag.clone(), id);
            }
        }
        self.each_ref_mut(
            None,
            false,
            |names, _, crate::model::SymbolInst { tag: text, device, .. }| {
                if let Some(tag) = device.id().filter(|id| names.tag_of(*id).is_none()).and_then(|id| rowless.devices.get(&id)) {
                    *text = tag.clone();
                    *device = DeviceRef(names.get(tag.as_str()).copied().unwrap_or(0));
                }
            },
            |cables, text, r| {
                if let Some(tag) = r.id().filter(|id| cables.tag_of(*id).is_none()).and_then(|id| rowless.cables.get(&id)) {
                    *text = tag.clone();
                    *r = CableRef(cables.id_of(tag));
                }
            },
            |names, text, r| {
                if let Some(tag) = r.id().filter(|id| names.tag_of(*id).is_none()).and_then(|id| rowless.devices.get(&id)) {
                    *text = tag.clone();
                    *r = DeviceRef(names.get(tag.as_str()).copied().unwrap_or(0));
                }
            },
        );
    }

    /// Makes the text of every bound holder the tag of its device or cable: after the row of a
    /// device or a cable got another name, every symbol (a cable symbol also its `function.cable`
    /// value), wire, connection definition, cable definition, enclosure, panel item, harness
    /// connector, end and connection point and cable accessory shows it without a text edit.
    pub fn refresh_device_tags(&mut self) {
        self.each_ref_mut(
            None,
            true,
            |names, cables, s| {
                if s.device.id().is_none() && s.cable_ref.id().is_none() {
                    return;
                }
                let cable_symbol = s.is_cable_symbol();
                let tag = if cable_symbol { s.cable_ref.id().and_then(|id| cables.tag_of(id)) } else { s.device.id().and_then(|id| names.tag_of(id)) };
                if let Some(tag) = tag.filter(|t| *t != s.tag) {
                    s.tag = tag.to_string();
                    if cable_symbol {
                        s.values.set_cable(tag);
                    }
                }
            },
            |cables, text, r| {
                if let Some(tag) = r.id().and_then(|id| cables.tag_of(id)) {
                    if text != tag {
                        *text = tag.to_string();
                    }
                }
            },
            |names, text, r| {
                if let Some(tag) = r.id().and_then(|id| names.tag_of(id)) {
                    if text != tag {
                        *text = tag.to_string();
                    }
                }
            },
        );
    }

    /// Whether the symbols agree with their devices, the cable holders (also bus connections, field
    /// routes, cable accessories and the keys of cable routes) with their cables, the
    /// layout devices and the harness and accessory devices with their devices, in one walk over
    /// the project: `(devices, cables, layout, harnesses)`.
    pub fn refs_agree(&self) -> (bool, bool, bool, bool) {
        use crate::model::options::Item;
        use std::cell::Cell;
        let cables = Cables::of(&self.cables);
        let (devices, with_cables) = (Cell::new(true), Cell::new(true));
        let sym = |s: &crate::model::SymbolInst| {
            let cable_symbol = !s.tag.is_empty() && s.is_cable_symbol();
            let device_ok = match s.device.id() {
                None if cable_symbol => true,
                Some(id) => self.names.tag_of(id) == Some(s.tag.as_str()),
                None => s.tag.is_empty() || !self.names.contains_key(s.tag.as_str()),
            };
            devices.set(devices.get() && device_ok);
            if cable_symbol {
                let cable_ok = match s.cable_ref.id() {
                    Some(id) => cables.tag_of(id) == Some(s.tag.as_str()),
                    None => cables.id_of(&s.tag) == 0,
                };
                with_cables.set(with_cables.get() && cable_ok);
            }
        };
        let cab = |text: &str, r: crate::model::device_ref::CableRef| {
            let ok = match r.id() {
                Some(id) => cables.tag_of(id) == Some(text),
                None => text.is_empty() || cables.id_of(text) == 0,
            };
            with_cables.set(with_cables.get() && ok);
        };
        let page = |pg: &crate::model::Page| {
            pg.symbols.iter().for_each(sym);
            pg.wires.iter().for_each(|w| cab(&w.cable, w.cable_ref));
            pg.conn_defs.iter().for_each(|c| cab(&c.cable, c.cable_ref));
            pg.cable_defs.iter().for_each(|c| cab(&c.cable, c.cable_ref));
        };
        self.pages.iter().for_each(page);
        for item in self.switched_off() {
            match item {
                Item::Symbol(s) => sym(s),
                Item::Page(pg) => page(pg),
                Item::Wire(w) => cab(&w.cable, w.cable_ref),
                Item::ConnDef(c) => cab(&c.cable, c.cable_ref),
                Item::CableDef(c) => cab(&c.cable, c.cable_ref),
                _ => {}
            }
        }
        let held = |text: &str, r: crate::model::device_ref::DeviceRef| match r.id() {
            Some(id) => self.names.tag_of(id) == Some(text),
            None => text.is_empty() || !self.names.contains_key(text),
        };
        let layout = self.layout.enclosures.iter().all(|e| {
            held(&e.device_tag, e.device) && held(&e.owner_device, e.owner) && e.items.iter().all(|it| held(&it.tag, it.device) && held(&it.owner_device, it.owner))
        });
        let harnesses = self.harnesses.iter().all(|h| {
            h.connections.iter().flatten().all(|c| held(crate::model::device_ref::point_tag(c), crate::model::device_ref::DeviceRef(c.id().unwrap_or(0))))
                && h.nodes.iter().flat_map(|n| &n.connectors).all(|c| held(c, crate::model::device_ref::DeviceRef(c.id().unwrap_or(0))))
                && h.ends.iter().all(|e| held(&e.device, e.device_ref))
        }) && self.field.accessories.iter().all(|a| held(&a.at, a.at_device));
        let f = &self.field;
        self.plc.connections.iter().map(|c| &c.cable).chain(f.routes.iter().map(|r| &r.cable)).chain(f.accessories.iter().map(|a| &a.cable)).for_each(|t| cab(t, crate::model::device_ref::CableRef(t.id().unwrap_or(0))));
        for (text, r) in self.route_keys().filter(|(text, _)| !text.contains('|')) {
            cab(text, r.cable);
        }
        (devices.get(), with_cables.get(), layout, harnesses)
    }

    /// Whether the devices listed by the side tables (loops, safety subsystems, change requests,
    /// inspection records, fluid groups and links, PLC station heads, solar arrays, earth electrodes,
    /// bar joints, simulation) and the devices of the connection points of wiring marks, terminations,
    /// connection sources and of the ends of route keys agree with their devices: a bound one shows the
    /// name of its row, an unbound one a tag without a row.
    pub fn side_refs_agree(&self) -> bool {
        let agrees = |tag: &str, id: Option<u64>| match id {
            Some(id) => self.names.tag_of(id) == Some(tag),
            None => tag.is_empty() || !self.names.contains_key(tag),
        };
        let held = |t: &crate::model::device_ref::DeviceText| agrees(t, t.id());
        let point = |t: &crate::model::device_ref::DeviceText| agrees(crate::model::device_ref::point_tag(t), t.id());
        let l = &self.layout;
        let points = self.wiring_marks.iter().flat_map(|m| [&m.from, &m.to]).chain(l.terminations.iter().flat_map(|t| [&t.at, &t.to])).chain(l.connection_sources.iter().flat_map(|c| [&c.source, &c.target]));
        let routes = self.route_keys().filter_map(|(text, r)| {
            let ends = text.strip_prefix("hose:").unwrap_or(text).split_once('|')?;
            Some([ends.0, ends.1].into_iter().zip(r.ends).all(|(end, r)| agrees(crate::model::device_ref::point_tag(end), r.id())))
        });
        if !points.into_iter().all(point) || !routes.into_iter().all(|ok| ok) || !self.fluid.links.keys().all(held) {
            return false;
        }
        self.pct_loops.iter().flat_map(|l| &l.devices).all(held)
            && self.electrical.safety.iter().flat_map(|f| &f.subsystems).flat_map(|s| s.devices.iter().chain(&s.channel2)).all(held)
            && self.review.requests.iter().flat_map(|r| &r.devices).all(held)
            && self.inspection.results.iter().map(|r| &r.circuit).chain(self.inspection.sources.iter().map(|s| &s.device)).all(held)
            && self.fluid.groups.iter().flat_map(|g| std::iter::once(&g.tag).chain(&g.members)).chain(self.fluid.links.values().flatten()).all(held)
            && self.plc.stations.iter().map(|s| &s.tag).chain(self.plc.ports.iter().map(|p| &p.device)).all(held)
            && self.layout.manufacturing.bars.iter().filter_map(|b| b.place.as_ref()).flat_map(|pl| [&pl.start_joint, &pl.end_joint]).all(held)
            && self.layout.plot.solar.iter().chain(self.layout.buildings.iter().flat_map(|b| b.roofs.iter().flat_map(|r| &r.solar))).all(|a| [&a.device, &a.earthing, &a.combiner].into_iter().chain(a.strings.iter().map(|s| &s.inverter)).all(held))
            && self.layout.buildings.iter().flat_map(|b| &b.electrodes).all(|e| held(&e.busbar))
            && self.simulation.motions.iter().flat_map(|m| m.forward.iter().chain(&m.back).chain(m.switches.iter().map(|c| &c.device))).all(held)
            && self.simulation.scenarios.iter().flat_map(|s| &s.steps).filter_map(crate::model::simulation::Step::device).all(held)
    }

    /// The keys of the frozen routes, the control points, the routing rules and the layings with their references.
    fn route_keys(&self) -> impl Iterator<Item = (&str, crate::model::device_ref::RouteRef)> {
        let l = &self.layout;
        let keys = l.frozen.iter().map(|f| &f.key).chain(l.controls.iter().flat_map(|c| std::iter::once(&c.key).chain(c.leaders()))).chain(l.route_rules.iter().filter_map(|r| r.wire())).chain(l.laying.keys());
        keys.map(|k| (k.as_str(), k.reference()))
    }

    /// Keeps the rows of the four device tables under the ids `names` has for their tags.
    pub fn adopt_device_ids(&mut self) {
        let ids = &self.names;
        let (devices, strips, plugs, cards) = (&mut self.devices, &mut self.strips, &mut self.plugs, &mut self.plc_cards);
        for (tag, id) in ids {
            devices.set_id(tag, *id);
            strips.set_id(tag, *id);
            plugs.set_id(tag, *id);
            cards.set_id(tag, *id);
        }
    }

    /// Keeps the rows of `tag` in the four device tables under the id `names` has for it.
    pub(crate) fn adopt_device_id(&mut self, tag: &str) {
        let Some(id) = self.names.get(tag).copied() else { return };
        self.devices.set_id(tag, id);
        self.strips.set_id(tag, id);
        self.plugs.set_id(tag, id);
        self.plc_cards.set_id(tag, id);
    }

    /// Whether every row of the four device tables is kept under the id of its tag.
    pub fn device_tables_agree(&self) -> bool {
        let id = |t: &str| self.names.get(t).copied();
        self.devices.ids_agree(id) && self.strips.ids_agree(id) && self.plugs.ids_agree(id) && self.plc_cards.ids_agree(id)
    }

    /// The tags of the devices and cables the store form of `last` names by another id than that of
    /// this project (the device is gone, or the tag is that of another one now): what shows such a tag is
    /// written again, also where its text stays.
    pub fn refs_moved_from<'a>(&self, last: &'a Project) -> MovedRefs<'a> {
        let cables = crate::model::structure_refs::cable_ids(&self.cables);
        MovedRefs {
            devices: last.names.iter().filter(|(tag, id)| self.names.get(tag.as_str()) != Some(*id)).map(|(tag, _)| tag.as_str()).collect(),
            cables: crate::model::structure_refs::cable_ids(&last.cables).into_iter().filter(|(tag, id)| cables.get(tag) != Some(id)).map(|(tag, _)| tag).collect(),
        }
    }

    /// The fields of a project whose holders name devices or cables ([`Project::bind_devices`]).
    pub const REF_FIELDS: [&'static str; 13] = REF_FIELDS;

    /// The project as it is written: with the ids of all its devices.
    pub fn complete(&self) -> std::borrow::Cow<'_, Project> {
        if self.device_ids_current() {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut prj = self.clone();
        prj.sync_device_ids();
        std::borrow::Cow::Owned(prj)
    }

    /// Makes this working copy create its objects as client `number`.
    pub fn use_client(&mut self, number: u16) {
        self.client = number;
        self.next_id = u64::from(number == 0);
        self.id_floor = Default::default();
        self.fix_next_id();
    }

    /// Joins the project's client table as `name` and creates objects as that client.
    pub fn join_as(&mut self, name: &str) -> Result<u16, String> {
        let number = self.clients.join(name)?;
        self.use_client(number);
        Ok(number)
    }
}

/// The tags whose id is another now ([`Project::refs_moved_from`]).
#[derive(Debug, Default)]
pub struct MovedRefs<'a> {
    devices: std::collections::HashSet<&'a str>,
    cables: std::collections::HashSet<&'a str>,
}

impl MovedRefs<'_> {
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty() && self.cables.is_empty()
    }

    /// Whether a holder of the page `pg` shows one of the tags.
    pub fn on(&self, pg: &crate::model::Page) -> bool {
        use crate::model::options::Item;
        if self.is_empty() {
            return false;
        }
        let sym = |s: &crate::model::SymbolInst| self.devices.contains(s.tag.as_str());
        let cab = |tag: &str| self.cables.contains(tag);
        pg.symbols.iter().any(sym)
            || pg.wires.iter().any(|w| cab(&w.cable))
            || pg.conn_defs.iter().any(|c| cab(&c.cable))
            || pg.cable_defs.iter().any(|c| cab(&c.cable))
            || pg.switched_off.iter().any(|s| match &s.item {
                Item::Symbol(s) => sym(s),
                Item::Page(pg) => self.on(pg),
                Item::Wire(w) => cab(&w.cable),
                Item::ConnDef(c) => cab(&c.cable),
                Item::CableDef(c) => cab(&c.cable),
                _ => false,
            })
    }
}

/// The cables by tag and by id.
type Maps<'a> = (std::collections::HashMap<&'a str, u64>, std::collections::HashMap<u64, &'a str>);

/// The cables of a project by tag and by id, looked up while holders are bound or refreshed: one
/// pass over `Project::cables`, made when the first holder asks (a project whose holders name no
/// cable never pays it), so that no wire searches the list. A tag names the first cable that has it,
/// the one [`Project::cable`] finds, and no cable when that one's id is 0 or held by two cables.
pub(crate) struct Cables<'a> {
    cables: &'a [crate::model::Cable],
    maps: std::cell::OnceCell<Maps<'a>>,
}

impl<'a> Cables<'a> {
    fn of(cables: &'a [crate::model::Cable]) -> Self {
        Cables { cables, maps: std::cell::OnceCell::new() }
    }

    fn maps(&self) -> &Maps<'a> {
        self.maps.get_or_init(|| {
            let mut by_tag = std::collections::HashMap::with_capacity(self.cables.len());
            let mut by_id = std::collections::HashMap::with_capacity(self.cables.len());
            let mut shared = std::collections::HashSet::new();
            for c in self.cables.iter().filter(|c| c.id != 0) {
                if by_id.insert(c.id, c.tag.as_str()).is_some() {
                    shared.insert(c.id);
                }
            }
            // An id of two cables binds no holder: they stay with their texts.
            by_id.retain(|id, _| !shared.contains(id));
            for c in self.cables {
                by_tag.entry(c.tag.as_str()).or_insert(c.id);
            }
            by_tag.retain(|_, id| by_id.contains_key(id));
            (by_tag, by_id)
        })
    }

    /// The tag of the cable `id`.
    fn tag_of(&self, id: u64) -> Option<&'a str> {
        self.maps().1.get(&id).copied()
    }

    /// The id of the cable with `tag`, 0 when there is none.
    fn id_of(&self, tag: &str) -> u64 {
        self.maps().0.get(tag).copied().unwrap_or(0)
    }
}

/// One page of [`Project::each_ref_mut`].
/// Calls `held` with the device tag of the connection point `text` (`tag:pin`, or a tag alone) and the
/// reference of that device; a tag `held` changed replaces the tag part. Whether it did.
fn point_ref(text: &mut String, r: &mut crate::model::device_ref::DeviceRef, held: &mut impl FnMut(&mut String, &mut crate::model::device_ref::DeviceRef)) -> bool {
    let tag = crate::model::device_ref::point_tag(text);
    let mut moved = tag.to_string();
    held(&mut moved, r);
    if moved == tag {
        return false;
    }
    text.replace_range(..tag.len(), &moved);
    true
}

/// [`point_ref`] for both ends of the route key `t` of a wire (`a|b`) or a tube (`hose:a|b`); the key of a
/// cable route (no `|`) goes to `cable`. The ends keep their order.
fn route_ref(
    t: &mut crate::model::device_ref::RouteText,
    held: &mut impl FnMut(&mut String, &mut crate::model::device_ref::DeviceRef),
    cable: &mut impl FnMut(&mut String, &mut crate::model::device_ref::CableRef),
) {
    let (text, crate::model::device_ref::RouteRef { ends: refs, cable: cable_ref }) = t.parts_mut();
    let start = if text.starts_with("hose:") { "hose:".len() } else { 0 };
    let Some((a, b)) = text[start..].split_once('|') else {
        if !text.is_empty() || cable_ref.id().is_some() {
            cable(text, cable_ref);
        }
        return;
    };
    let mut ends = [a.to_string(), b.to_string()];
    let mut changed = false;
    for (end, r) in ends.iter_mut().zip(refs) {
        changed |= point_ref(end, r, held);
    }
    if changed {
        text.truncate(start);
        text.push_str(&ends[0]);
        text.push('|');
        text.push_str(&ends[1]);
    }
}

/// Calls `walk` with every key of `map` and builds it again in the order of the changed keys: a key that
/// stays comes first, a changed one that meets it joins it by `merge` ([`crate::structure::tag_fields`]'s `rekey`).
fn rebuild<R: crate::model::device_ref::Reference + Eq, V>(map: &mut BTreeMap<crate::model::device_ref::RefText<R>, V>, mut walk: impl FnMut(&mut crate::model::device_ref::RefText<R>), merge: impl Fn(&mut V, V)) {
    if map.is_empty() {
        return;
    }
    let mut moved = Vec::new();
    for (mut key, v) in std::mem::take(map) {
        let before = key.as_str().to_string();
        walk(&mut key);
        if key.as_str() == before {
            map.insert(key, v);
        } else {
            moved.push((key, v));
        }
    }
    for (key, v) in moved {
        match map.get_mut(key.as_str()) {
            Some(kept) => merge(kept, v),
            None => {
                map.insert(key, v);
            }
        }
    }
}

fn page_refs(
    pg: &mut crate::model::Page,
    names: &crate::model::name_table::NameTable,
    cables: &Cables,
    sym: &mut dyn FnMut(&crate::model::name_table::NameTable, &Cables, &mut crate::model::SymbolInst),
    cable: &mut dyn FnMut(&Cables, &mut String, &mut crate::model::device_ref::CableRef),
) {
    for s in &mut pg.switched_off {
        item_refs(&mut s.item, names, cables, sym, cable);
    }
    pg.symbols.iter_mut().for_each(|s| sym(names, cables, s));
    for w in pg.wires.iter_mut().filter(|w| !w.cable.is_empty() || w.cable_ref.id().is_some()) {
        cable(cables, &mut w.cable, &mut w.cable_ref);
    }
    for c in pg.conn_defs.iter_mut().filter(|c| !c.cable.is_empty() || c.cable_ref.id().is_some()) {
        cable(cables, &mut c.cable, &mut c.cable_ref);
    }
    for c in pg.cable_defs.iter_mut().filter(|c| !c.cable.is_empty() || c.cable_ref.id().is_some()) {
        cable(cables, &mut c.cable, &mut c.cable_ref);
    }
}

/// Whether every holder of a device or a cable on the page has the text of what it is bound to and is bound to
/// what has its text: [`Project::refresh_device_tags`] and the walks that bind change nothing on it.
fn page_settled(pg: &crate::model::Page, names: &crate::model::name_table::NameTable, cables: &Cables) -> bool {
    use crate::model::options::Item;
    let cable = |text: &str, r: crate::model::device_ref::CableRef| {
        let id = if text.is_empty() { 0 } else { cables.id_of(text) };
        r.0 == id && (id == 0 || cables.tag_of(id) == Some(text))
    };
    let sym = |s: &crate::model::SymbolInst| {
        let cable_symbol = !s.tag.is_empty() && s.is_cable_symbol();
        let id = if cable_symbol { 0 } else { names.get(s.tag.as_str()).copied().unwrap_or(0) };
        s.device.0 == id && (id == 0 || names.tag_of(id) == Some(s.tag.as_str())) && cable(if cable_symbol { &s.tag } else { "" }, s.cable_ref)
    };
    pg.symbols.iter().all(sym)
        && pg.wires.iter().all(|w| cable(&w.cable, w.cable_ref))
        && pg.conn_defs.iter().all(|c| cable(&c.cable, c.cable_ref))
        && pg.cable_defs.iter().all(|c| cable(&c.cable, c.cable_ref))
        && pg.switched_off.iter().all(|s| match &s.item {
            Item::Symbol(s) => sym(s),
            Item::Wire(w) => cable(&w.cable, w.cable_ref),
            Item::ConnDef(c) => cable(&c.cable, c.cable_ref),
            Item::CableDef(c) => cable(&c.cable, c.cable_ref),
            Item::Page(_) => false,
            _ => true,
        })
}

/// [`page_refs`] of one switched-off item.
fn item_refs(
    item: &mut crate::model::options::Item,
    names: &crate::model::name_table::NameTable,
    cables: &Cables,
    sym: &mut dyn FnMut(&crate::model::name_table::NameTable, &Cables, &mut crate::model::SymbolInst),
    cable: &mut dyn FnMut(&Cables, &mut String, &mut crate::model::device_ref::CableRef),
) {
    use crate::model::options::Item;
    match item {
        Item::Symbol(s) => sym(names, cables, s),
        Item::Page(pg) => page_refs(pg, names, cables, sym, cable),
        Item::Wire(w) => cable(cables, &mut w.cable, &mut w.cable_ref),
        Item::ConnDef(c) => cable(cables, &mut c.cable, &mut c.cable_ref),
        Item::CableDef(c) => cable(cables, &mut c.cable, &mut c.cable_ref),
        _ => {}
    }
}

/// Whether `a` and `b` hold the same library items by kind and key, in any order.
fn same_library_keys(a: &Project, b: &Project) -> bool {
    a.library_keys().into_iter().zip(b.library_keys()).all(|((_, x), (_, y))| x == y || x.iter().collect::<BTreeSet<_>>() == y.iter().collect::<BTreeSet<_>>())
}

