//! Data of `crate::plc_hw` that the project file holds (see `docs/architecture.md`).

use super::devdesc::{BusKind, DeviceDescription};

use serde::{Deserialize, Serialize};
use openecraft_i18n::{tr, tr_fmt};

/// A channel identity shared by representations with the same full device tag.
#[derive(Clone,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct ChannelBinding {
    pub group:String,
    /// Prefer the electrical representation for physical targets and navigation.
    pub primary:bool,
    /// Card-relative hardware channel number, independent of the drawn view's order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index:Option<u16>,
}

pub mod bindings;

fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hardware {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stations: Vec<Station>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub networks: Vec<BusSystem>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<BusConnection>,
    /// Imported device descriptions (GSDML, ESI, AutomationML).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub descriptions: Vec<DeviceDescription>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BusSystem {
    /// Hidden ID, which stations and connections refer to (roadmap 2.30 PR 1).
    #[serde(skip_serializing_if = "is_zero")]
    pub id: u64,
    pub name: String,
    pub kind: BusKind,
    /// First address of the subnet, e.g. 192.168.0.0.
    pub subnet: String,
}

/// A PLC, remote I/O station or other device on a bus. Its modules are the PLC cards
/// whose `station` is the station's ID.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Station {
    /// Hidden ID, which cards, remote I/O and connections refer to (roadmap 2.30 PR 2).
    #[serde(skip_serializing_if = "is_zero")]
    pub id: u64,
    pub name: String,
    pub kind: StationKind,
    /// Device tag of the CPU / bus coupler / drive.
    pub tag: super::device_ref::DeviceText,
    /// Device description of the head (CPU, coupler).
    pub device: String,
    pub scheme: Scheme,
    /// Hidden ID of the bus system the station is connected to (0: none).
    #[serde(skip_serializing_if = "is_zero")]
    pub bus: u64,
    /// The bus system by name, as older files hold it: resolved to `bus` on load, kept
    /// only when no bus system has that name.
    #[serde(rename = "network", skip_serializing_if = "String::is_empty")]
    pub network_name: String,
    /// IP address or bus address.
    pub address: String,
    pub device_number: u32,
    /// Remote I/O: hidden ID of the controlling station (0: none).
    #[serde(rename = "controller_id", skip_serializing_if = "is_zero")]
    pub controller: u64,
    /// The controller by name, as older files hold it (see [`Station::network_name`]).
    #[serde(rename = "controller", skip_serializing_if = "String::is_empty")]
    pub controller_name: String,
    pub comment: String,
    /// The racks of the station, which its cards refer to by ID (roadmap 2.30 PR 3).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub racks: Vec<Rack>,
}

/// A rack (mounting rail, base unit) of a station: a row of it, with no device tag of its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rack {
    /// Hidden ID, which the cards on the rack refer to.
    #[serde(skip_serializing_if = "is_zero")]
    pub id: u64,
    /// The rack number shown, e.g. 0.
    pub number: String,
    /// Number of slots (0: no limit); slots count from 0.
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub slots: u32,
    /// Part number of the rack.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
}

/// The process image an address area is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AreaSpace {
    #[default]
    Input,
    Output,
}

/// An address area of a PLC card (roadmap 2.30 PR 4): `size` bits from byte `start` of
/// its process image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct AddressArea {
    pub space: AreaSpace,
    pub start: u32,
    pub size: u32,
}

impl AddressArea {
    pub fn new(input: bool, start: u32, size: u32) -> Self {
        AddressArea { space: if input { AreaSpace::Input } else { AreaSpace::Output }, start, size }
    }

    pub fn input(&self) -> bool {
        self.space == AreaSpace::Input
    }

    /// The bits it takes in its process image, from the first.
    pub fn bits(&self) -> std::ops::Range<u64> {
        let from = u64::from(self.start) * 8;
        from..from + u64::from(self.size)
    }

    /// Whether both take a bit of the same process image.
    pub fn overlaps(&self, other: &AddressArea) -> bool {
        let (a, b) = (self.bits(), other.bits());
        self.space == other.space && a.start < b.end && b.start < a.end
    }

    /// Areas as `I0:16, Q4:8` (process image, start byte, size in bits, at least one); empty text: none.
    pub fn parse_list(text: &str) -> Result<Vec<AddressArea>, String> {
        text.split(',').map(str::trim).filter(|t| !t.is_empty()).map(|t| {
            let bad = || tr_fmt!("Invalid address area {}", t);
            let input = match t.chars().next().map(|c| c.to_ascii_uppercase()) {
                Some('I' | 'E') => true,
                Some('Q' | 'A' | 'O') => false,
                _ => return Err(bad()),
            };
            let (start, size) = t[1..].split_once(':').ok_or_else(bad)?;
            let size: u32 = size.trim().parse().ok().filter(|n| *n > 0).ok_or_else(bad)?;
            Ok(AddressArea::new(input, start.trim().parse().map_err(|_| bad())?, size))
        }).collect()
    }
}

impl std::fmt::Display for AddressArea {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}:{}", if self.input() { 'I' } else { 'Q' }, self.start, self.size)
    }
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// Address format of a PLC type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scheme {
    /// `I0.0` / `Q0.0` (STEP 7, TIA Portal).
    #[default]
    Siemens,
    /// `%IX0.0` / `%QX0.0` (IEC 61131-3: CODESYS, TwinCAT).
    Iec,
    /// `Local:1:I.Data.0` (Studio 5000, per slot).
    Rockwell,
}

/// A bit address in any scheme. Rockwell addresses count from the module (`slot`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address {
    pub input: bool,
    pub byte: u32,
    pub bit: u32,
    pub slot: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StationKind {
    /// PLC with CPU: owns an address space.
    #[default]
    Controller,
    /// Remote I/O: its addresses are in the address space of its controller.
    IoDevice,
    Drive,
    Hmi,
    Other,
}

/// Network cable between two ports.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BusConnection {
    /// Hidden ID of the bus system (0: none).
    #[serde(skip_serializing_if = "is_zero")]
    pub bus: u64,
    /// The bus system by name, as older files hold it (see [`Station::network_name`]).
    #[serde(rename = "network", skip_serializing_if = "String::is_empty")]
    pub network_name: String,
    pub a: PortRef,
    pub b: PortRef,
    /// Cable tag (cables of the project), bound to the cable by id.
    pub cable: super::device_ref::CableText,
}

/// One end of a bus connection: a port of a station.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct PortRef {
    /// Hidden ID of the station (0: none).
    #[serde(rename = "station_id", skip_serializing_if = "is_zero")]
    pub station: u64,
    /// The station by name, as older files hold it (see [`Station::network_name`]).
    #[serde(rename = "station", skip_serializing_if = "String::is_empty")]
    pub station_name: String,
    pub port: String,
}

impl Scheme {
    /// Address of channel `n` (counted from the start byte; Rockwell: from 0 in the slot).
    pub fn format(self, input: bool, start_byte: u32, n: u32, slot: u32) -> String {
        let (byte, bit) = (start_byte + n / 8, n % 8);
        match (self, input) {
            (Scheme::Siemens, true) => format!("I{byte}.{bit}"),
            (Scheme::Siemens, false) => format!("Q{byte}.{bit}"),
            (Scheme::Iec, true) => format!("%IX{byte}.{bit}"),
            (Scheme::Iec, false) => format!("%QX{byte}.{bit}"),
            (Scheme::Rockwell, true) => format!("Local:{slot}:I.Data.{n}"),
            (Scheme::Rockwell, false) => format!("Local:{slot}:O.Data.{n}"),
        }
    }

    /// Word address of analog channel `n` at `byte` (Rockwell: channel `n` of the slot).
    pub fn format_word(self, input: bool, byte: u32, n: u32, slot: u32) -> String {
        match (self, input) {
            (Scheme::Siemens, true) => format!("IW{byte}"),
            (Scheme::Siemens, false) => format!("QW{byte}"),
            (Scheme::Iec, true) => format!("%IW{byte}"),
            (Scheme::Iec, false) => format!("%QW{byte}"),
            (Scheme::Rockwell, true) => format!("Local:{slot}:I.Ch{n}Data"),
            (Scheme::Rockwell, false) => format!("Local:{slot}:O.Ch{n}Data"),
        }
    }
}

/// Word address of an analog point: prefix (`IW`, `%QW`, `AIW`, `AID`, `PIW`) and byte.
pub fn parse_word_address(addr: &str) -> Option<(String, u32)> {
    let a = addr.trim();
    let body = a.strip_prefix('%').unwrap_or(a);
    let letters = body.chars().take_while(char::is_ascii_alphabetic).count();
    let digits = &body[letters..];
    let size = body[..letters].chars().last()?.to_ascii_uppercase();
    if letters < 2 || !matches!(size, 'B' | 'W' | 'D' | 'L') || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((a[..a.len() - digits.len()].to_string(), digits.parse().ok()?))
}

/// Bytes of a word address by the size letter of its prefix (`IB` 1, `IW` 2, `ID` 4,
/// `IL` 8).
pub fn word_width(prefix: &str) -> u32 {
    match prefix.chars().last().map(|c| c.to_ascii_uppercase()) {
        Some('B') => 1,
        Some('D') => 4,
        Some('L') => 8,
        _ => 2,
    }
}

pub fn card_address(prj: &super::Project, card: &str, input: bool, n: u32) -> String {
    let data = prj.plc_cards.get(card).cloned().unwrap_or_default();
    let start = data.start(input);
    prj.plc.station_by_id(data.station).map(|s| s.scheme).unwrap_or_default().format(
        input,
        start,
        n,
        data.slot.trim().parse().unwrap_or(0),
    )
}

/// Address of analog channel `n` of a card: words from its start byte, or with the
/// prefix of addresses the card already has (`AIW0`, `AIW2`; `AID0`, `AID4`).
pub fn card_word_address(prj: &super::Project, card: &str, input: bool, n: u32, prefix: Option<&str>) -> String {
    let data = prj.plc_cards.get(card).cloned().unwrap_or_default();
    let start = data.start(input);
    let scheme = prj.plc.station_by_id(data.station).map(|s| s.scheme).unwrap_or_default();
    match prefix.filter(|_| scheme != Scheme::Rockwell) {
        Some(prefix) => format!("{prefix}{}", start + n * word_width(prefix)),
        None => scheme.format_word(input, start + 2 * n, n, data.slot.trim().parse().unwrap_or(0)),
    }
}

impl crate::symbols::PlcChannel {
    pub fn address_for(&self, prj: &super::Project, card: &str) -> String {
        if self.address.is_empty() && self.analog.is_some() {
            card_word_address(prj, card, self.input, u32::from(self.index), None)
        } else if self.address.is_empty() {
            card_address(prj, card, self.input, u32::from(self.index))
        } else {
            self.address.clone()
        }
    }
}

impl Hardware {
    pub fn is_empty(&self) -> bool {
        self == &Hardware::default()
    }

    pub fn station(&self, name: &str) -> Option<&Station> {
        self.stations.iter().find(|s| s.name == name)
    }

    /// The station of a hidden ID (0: none).
    pub fn station_by_id(&self, id: u64) -> Option<&Station> {
        self.stations.iter().find(|s| id != 0 && s.id == id)
    }

    /// The name of a station by its ID, empty for none.
    pub fn station_name(&self, id: u64) -> &str {
        self.station_by_id(id).map_or("", |s| s.name.as_str())
    }

    /// The ID of the station `name`, 0 for none.
    pub fn station_id(&self, name: &str) -> u64 {
        self.station(name).map_or(0, |s| s.id)
    }

    /// The station a port is on, by its ID or the name an older file gave it.
    pub fn port_station<'a>(&'a self, p: &'a PortRef) -> &'a str {
        if p.station_name.is_empty() { self.station_name(p.station) } else { &p.station_name }
    }

    /// A port as `station:port`.
    pub fn port_text(&self, p: &PortRef) -> String {
        format!("{}:{}", self.port_station(p), p.port)
    }

    /// The name of the station a card is on, by its ID or the name an older file gave it.
    pub fn card_station<'a>(&'a self, card: &'a super::PlcCard) -> &'a str {
        if card.station_name.is_empty() { self.station_name(card.station) } else { &card.station_name }
    }

    /// The rack of a hidden ID in any station (0: none).
    pub fn rack(&self, id: u64) -> Option<&Rack> {
        self.stations.iter().flat_map(|s| &s.racks).find(|r| id != 0 && r.id == id)
    }

    /// The number of the rack a card is on, by its ID or the number an older file gave it.
    pub fn card_rack<'a>(&'a self, card: &'a super::PlcCard) -> &'a str {
        if card.rack_number.is_empty() { self.rack(card.rack).map_or("", |r| r.number.as_str()) } else { &card.rack_number }
    }

    /// Takes `card` off its station: it keeps the number of its rack, which stays with the station.
    pub fn leave_station(&self, card: &mut super::PlcCard) {
        card.rack_number = self.card_rack(card).to_string();
        (card.rack, card.station) = (0, 0);
        card.station_name.clear();
    }

    /// Gives racks without ID one and puts every card on the rack of its station that has the
    /// number the card names ([`super::PlcCard::rack_number`]) or the number of the rack of another
    /// station it is still on; a station without a rack of that number gets one. A card without
    /// station keeps its rack by number. `new_id` gives the ID of a new rack by station name and
    /// number.
    pub fn settle_racks(&mut self, cards: &mut super::by_device::ByDevice<super::PlcCard>, mut new_id: impl FnMut(&str, &str) -> u64) {
        for st in &mut self.stations {
            for r in st.racks.iter_mut().filter(|r| r.id == 0) {
                r.id = new_id(&st.name, &r.number);
            }
        }
        for c in cards.values_mut() {
            let on_station = self.station_by_id(c.station).is_some_and(|s| s.racks.iter().any(|r| r.id == c.rack));
            if c.rack_number.is_empty() && (c.rack == 0 || on_station || self.rack(c.rack).is_none()) {
                continue;
            }
            let number = self.card_rack(c).to_string();
            let station = c.station;
            match self.stations.iter_mut().find(|s| station != 0 && s.id == station) {
                Some(st) => {
                    c.rack = match st.racks.iter().find(|r| r.number == number) {
                        Some(r) => r.id,
                        None => {
                            let id = new_id(&st.name, &number);
                            st.racks.push(Rack { id, number, ..Default::default() });
                            id
                        }
                    };
                    c.rack_number.clear();
                }
                None => {
                    c.rack = 0;
                    c.rack_number = number;
                }
            }
        }
    }

    /// The name of a station's controller, by its ID or the name an older file gave it.
    pub fn controller_name<'a>(&'a self, st: &'a Station) -> &'a str {
        if st.controller_name.is_empty() { self.station_name(st.controller) } else { &st.controller_name }
    }

    pub fn network(&self, name: &str) -> Option<&BusSystem> {
        self.networks.iter().find(|n| n.name == name)
    }

    /// The bus system of a hidden ID (0: none).
    pub fn bus(&self, id: u64) -> Option<&BusSystem> {
        self.networks.iter().find(|n| id != 0 && n.id == id)
    }

    /// The name of a bus system by its ID, empty for none.
    pub fn bus_name(&self, id: u64) -> &str {
        self.bus(id).map_or("", |n| n.name.as_str())
    }

    /// The ID of the bus system `name`, 0 for none.
    pub fn bus_id(&self, name: &str) -> u64 {
        self.network(name).map_or(0, |n| n.id)
    }

    /// Resolves the bus systems that older files name to their IDs ([`Station::network_name`]);
    /// `id` gives the ID of a name, a name without one stays.
    pub fn resolve_bus_names(&mut self, id: impl Fn(&str) -> Option<u64>) {
        let refs = self.stations.iter_mut().map(|s| (&mut s.bus, &mut s.network_name));
        for (bus, name) in refs.chain(self.connections.iter_mut().map(|c| (&mut c.bus, &mut c.network_name))) {
            if let Some(i) = (!name.is_empty()).then(|| id(name)).flatten() {
                *bus = i;
                name.clear();
            }
        }
    }

    /// Resolves the stations that older files name to their IDs ([`Station::controller_name`],
    /// [`PortRef::station_name`]); `id` gives the ID of a name, a name without one stays.
    pub fn resolve_station_names(&mut self, id: impl Fn(&str) -> Option<u64>) {
        let refs = self.stations.iter_mut().map(|s| (&mut s.controller, &mut s.controller_name));
        let ports = self.connections.iter_mut().flat_map(|c| [&mut c.a, &mut c.b]).map(|p| (&mut p.station, &mut p.station_name));
        for (station, name) in refs.chain(ports) {
            if let Some(i) = (!name.is_empty()).then(|| id(name)).flatten() {
                *station = i;
                name.clear();
            }
        }
    }

    /// The IDs of the stations by name; the first of a name used twice.
    pub fn station_ids(&self) -> std::collections::BTreeMap<String, u64> {
        let mut ids = std::collections::BTreeMap::new();
        for s in self.stations.iter().filter(|s| s.id != 0) {
            ids.entry(s.name.clone()).or_insert(s.id);
        }
        ids
    }

    /// Resolves the names of [`Station::network_name`], [`Station::controller_name`] and
    /// [`PortRef::station_name`] to the bus systems and stations of this hardware that have them
    /// now (one made or renamed after the name was read).
    pub fn resolve_own_names(&mut self) {
        let ids: std::collections::BTreeMap<String, u64> = self.networks.iter().filter(|n| n.id != 0).map(|n| (n.name.clone(), n.id)).collect();
        self.resolve_bus_names(|name| ids.get(name).copied());
        let ids = self.station_ids();
        self.resolve_station_names(|name| ids.get(name).copied());
    }

    /// Resolves [`super::PlcCard::station_name`] of `cards` to the stations of this hardware.
    pub fn resolve_cards(&self, cards: &mut super::by_device::ByDevice<super::PlcCard>) {
        let ids = self.station_ids();
        for c in cards.values_mut().filter(|c| !c.station_name.is_empty()) {
            if let Some(id) = ids.get(&c.station_name) {
                c.station = *id;
                c.station_name.clear();
            }
        }
    }

    /// A card with its station by name and without ID, as another project takes it: what
    /// [`Hardware::resolve_cards`] turns back into an ID.
    pub fn card_named(&self, card: &super::PlcCard) -> super::PlcCard {
        super::PlcCard { station: 0, station_name: self.card_station(card).to_string(), rack: 0, rack_number: self.card_rack(card).to_string(), ..card.clone() }
    }

    /// `cards` with their stations by name (see [`Hardware::card_named`]).
    pub fn cards_named(&self, cards: &super::by_device::ByDevice<super::PlcCard>) -> super::by_device::ByDevice<super::PlcCard> {
        let mut cards = cards.clone();
        cards.values_mut().for_each(|c| *c = self.card_named(c));
        cards
    }

    /// A station with its bus system and controller by name and without IDs, as another project
    /// takes it: what [`Hardware::resolve_own_names`] turns back into IDs.
    pub fn named(&self, st: &Station) -> Station {
        let network_name = if st.network_name.is_empty() { self.bus_name(st.bus) } else { &st.network_name };
        let racks = st.racks.iter().map(|r| Rack { id: 0, ..r.clone() }).collect();
        // The head by its tag alone: the id of its device is this project's.
        let tag = super::device_ref::DeviceText::from(st.tag.as_str());
        Station { id: 0, bus: 0, network_name: network_name.to_string(), controller: 0, controller_name: self.controller_name(st).to_string(), racks, tag, ..st.clone() }
    }

    /// This hardware with its bus systems and stations referred to by name and without IDs, as
    /// another project takes it: what [`Hardware::resolve_own_names`] turns back into IDs.
    pub fn by_name(&self) -> Hardware {
        let mut hw = self.clone();
        hw.stations = self.stations.iter().map(|s| self.named(s)).collect();
        for c in &mut hw.connections {
            if c.network_name.is_empty() {
                c.network_name = self.bus_name(c.bus).to_string();
            }
            c.bus = 0;
            // The cable by its tag alone: the id of its cable is this project's.
            c.cable.set(c.cable.to_string());
            for p in [&mut c.a, &mut c.b] {
                p.station_name = self.port_station(p).to_string();
                p.station = 0;
            }
        }
        hw.networks.iter_mut().for_each(|n| n.id = 0);
        hw
    }

    /// Adds or replaces descriptions by id. Returns the number of new ones.
    pub fn add_descriptions(&mut self, list: Vec<DeviceDescription>) -> usize {
        let mut n = 0;
        for d in list {
            match self.descriptions.iter_mut().find(|x| x.id == d.id) {
                Some(x) => *x = d,
                None => {
                    self.descriptions.push(d);
                    n += 1;
                }
            }
        }
        n
    }
}

impl Hardware {
    /// Removes a bus system with its connections.
    pub fn remove_network(&mut self, name: &str) {
        let id = self.bus_id(name);
        self.networks.retain(|n| n.name != name);
        if id == 0 {
            return;
        }
        self.connections.retain(|c| c.bus != id);
        for st in self.stations.iter_mut().filter(|s| s.bus == id) {
            st.bus = 0;
        }
    }

    /// Connects two ports; replaces connections already on them.
    pub fn connect(&mut self, a: PortRef, b: PortRef, cable: &str) -> Result<(), String> {
        for p in [&a, &b] {
            if self.station_by_id(p.station).is_none() {
                return Err(tr_fmt!("No station {}", self.port_station(p)));
            }
        }
        if a == b {
            return Err(tr("A port cannot be connected to itself").into());
        }
        let net = |id: u64| self.station_by_id(id).map_or(0, |s| s.bus);
        let bus = if net(a.station) == 0 { net(b.station) } else { net(a.station) };
        self.connections.retain(|c| !((c.a == a && c.b == b) || (c.a == b && c.b == a)));
        // A full port gives up its oldest cable.
        let limit = self.bus(bus).map(|n| n.kind.cables_per_port()).unwrap_or(1);
        for p in [&a, &b] {
            while self.connections.iter().filter(|c| c.a == *p || c.b == *p).count() >= limit {
                let i = self.connections.iter().position(|c| c.a == *p || c.b == *p).unwrap();
                self.connections.remove(i);
            }
        }
        self.connections.push(BusConnection { bus, a, b, cable: cable.into(), ..Default::default() });
        Ok(())
    }
}

impl PortRef {
    /// A port of the station of ID `station`.
    pub fn new(station: u64, port: &str) -> PortRef {
        PortRef { station, port: port.into(), ..Default::default() }
    }

    /// A port of a station by name, which [`Hardware::resolve_own_names`] turns into its ID.
    pub fn named(station: &str, port: &str) -> PortRef {
        PortRef { station_name: station.into(), port: port.into(), ..Default::default() }
    }
}

impl StationKind {
    pub const ALL: [StationKind; 5] = [StationKind::Controller, StationKind::IoDevice, StationKind::Drive, StationKind::Hmi, StationKind::Other];

    pub fn title(self) -> &'static str {
        match self {
            StationKind::Controller => tr("Controller"),
            StationKind::IoDevice => tr("Remote I/O"),
            StationKind::Drive => tr("Drive"),
            StationKind::Hmi => tr("HMI"),
            StationKind::Other => tr("Other bus device"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            StationKind::Controller => "controller",
            StationKind::IoDevice => "io_device",
            StationKind::Drive => "drive",
            StationKind::Hmi => "hmi",
            StationKind::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<StationKind> {
        StationKind::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(s.trim()))
    }
}

impl Scheme {
    pub const ALL: [Scheme; 3] = [Scheme::Siemens, Scheme::Iec, Scheme::Rockwell];

    pub fn title(self) -> &'static str {
        match self {
            Scheme::Siemens => tr("Siemens (I0.0 / Q0.0)"),
            Scheme::Iec => tr("IEC 61131-3 (%IX0.0 / %QX0.0)"),
            Scheme::Rockwell => tr("Rockwell (Local:1:I.Data.0)"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Scheme::Siemens => "siemens",
            Scheme::Iec => "iec",
            Scheme::Rockwell => "rockwell",
        }
    }

    pub fn parse(s: &str) -> Option<Scheme> {
        Scheme::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(s.trim()))
    }
}

#[cfg(test)]
mod tests;
