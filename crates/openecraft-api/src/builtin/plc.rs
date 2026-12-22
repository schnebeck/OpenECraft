//! PLC hardware commands: stations with racks and modules, bus systems and their port
//! connections, device descriptions, automatic configuration and AutomationML import.

use crate::builtin::common::{int_in, NO_LIMIT};
use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::plc_hw::{self, BusKind, BusSystem, DeviceDescription, PortRef, Scheme, Station, StationKind};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Plc;

impl Plugin for Plc {
    fn info(&self) -> Info {
        info("plc", tr_const!("PLC"), tr_const!("PLC hardware: stations, cards, bus systems and port connections"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name:"get_plc_points",
        help:tr_const!("Lists every PLC channel with its module, address, symbol name and physical pins"),
        params:&[optional("representations",Kind::Bool,tr_const!("Include every graphical representation of each logical PLC channel"))],run: |c, a| get_plc_points(c.project(), a),
    },
    CtxSpec {
        name: "get_plc_hardware",
        help: tr_const!("Shows the PLC hardware configuration: stations with racks, slots, modules and address ranges, bus systems, port connections and the problems found"),
        params: &[],
        run: |c, a| get_plc_hardware(c.project(), a),
    },
    CtxSpec {
        name: "list_device_descriptions",
        help: tr_const!("Lists the device descriptions of PLC hardware: imported ones, from the project parts and the built-in generic ones"),
        params: &[optional("filter", Kind::Str, tr_const!("Text in id, name or order number"))],
        run: |c, a| list_device_descriptions(c.project(), a),
    },
    CtxSpec {
        name:"set_plc_channel",
        help:tr_const!("Changes one channel of a complete PLC module symbol"),
        params:&[
            param("symbol",Kind::Int,tr_const!("Symbol ID")),
            param("channel",Kind::Int,tr_const!("Zero-based PLC channel index")),
            optional("address",Kind::Str,tr_const!("Address")),
            optional("symbolic",Kind::Str,tr_const!("Symbolic address")),
            optional("comment",Kind::Str,tr_const!("Comment")),
            optional("data_type",Kind::Str,tr_const!("Data type")),
        ],run:set_plc_channel,
    },
    CtxSpec {
        name: "configure_plc_hardware",
        help: tr_const!("Automatic hardware configuration: stations for CPUs and bus couplers, bus systems, cards to stations, slots, start addresses, point addresses, IP addresses and a line topology"),
        params: &[optional("cables", Kind::Bool, tr_const!("Also create a bus cable for every connection without cable"))],
        run: configure_plc_hardware,
    },
    CtxSpec {
        name: "set_station",
        help: tr_const!("Creates or changes a PLC station (controller, remote I/O, drive, HMI). Changing the address scheme converts the addresses of its points"),
        params: &[
            param("name", Kind::Str, STATION),
            optional("new_name", Kind::Str, tr_const!("Renames the station")),
            optional("kind", Kind::Str, tr_const!("controller, io_device, drive, hmi or other")),
            optional("tag", Kind::Str, tr_const!("Device tag of the CPU / bus coupler, e.g. -A0")),
            optional("device", Kind::Str, tr_const!("Device description id of the head (list_device_descriptions)")),
            optional("scheme", Kind::Str, tr_const!("Address scheme: siemens, iec or rockwell")),
            optional("network", Kind::Str, tr_const!("Bus system name")),
            optional("address", Kind::Str, tr_const!("IP address or bus address")),
            optional("device_number", Kind::Int, tr_const!("Device number on the bus")),
            optional("controller", Kind::Str, tr_const!("Remote I/O: station of the controller")),
            optional("comment", Kind::Str, tr_const!("Comment")),
        ],
        run: set_station,
    },
    CtxSpec {
        name: "remove_station",
        help: tr_const!("Removes a station; its cards stay unassigned, its bus connections are removed"),
        params: &[param("name", Kind::Str, STATION)],
        run: remove_station,
    },
    CtxSpec {
        name: "set_plc_card",
        help: tr_const!("Sets PLC card hardware; preserves channel addresses unless address parameters or readdress are supplied"),
        params: &[
            param("card", Kind::Str, tr_const!("Card tag, e.g. -A1")),
            optional("station", Kind::Str, tr_const!("Station name (empty: unassigned)")),
            optional("rack", Kind::Int, tr_const!("Rack number")),
            optional("slot", Kind::Int, tr_const!("Slot number")),
            optional("start_byte", Kind::Int, tr_const!("First byte of the inputs (and outputs)")),
            optional("output_byte", Kind::Int, tr_const!("First byte of the outputs if it differs; -1 removes it")),
            optional("areas", Kind::Str, tr_const!("Address areas as I0:16, Q4:8 (inputs or outputs, start byte, size in bits); they set the start bytes; empty: from the start bytes and the description")),
            optional("device", Kind::Str, tr_const!("Device description id (empty: from the parts)")),
            optional("readdress", Kind::Bool, tr_const!("Rebuild channel addresses from the card configuration")),
        ],
        run: set_plc_card,
    },
    CtxSpec {
        name: "set_rack",
        help: tr_const!("Creates or changes a rack of a PLC station"),
        params: &[
            param("station", Kind::Str, STATION),
            param("number", Kind::Str, tr_const!("Rack number")),
            optional("slots", Kind::Int, tr_const!("Number of slots (0: no limit)")),
            optional("part", Kind::Str, tr_const!("Part number")),
        ],
        run: set_rack,
    },
    CtxSpec {
        name: "remove_rack",
        help: tr_const!("Removes a rack of a PLC station; its cards stay on the station without rack"),
        params: &[param("station", Kind::Str, STATION), param("number", Kind::Str, tr_const!("Rack number"))],
        run: remove_rack,
    },
    CtxSpec {
        name: "set_bus_system",
        help: tr_const!("Creates or changes a bus system (PROFINET, EtherCAT, …)"),
        params: &[
            param("name", Kind::Str, tr_const!("Bus system name, e.g. PN/IE_1")),
            optional("kind", Kind::Str, tr_const!("profinet, ethercat, ethernet_ip, profibus_dp, modbus_tcp or canopen")),
            optional("subnet", Kind::Str, tr_const!("First address of the subnet, e.g. 192.168.0.0")),
            optional("new_name", Kind::Str, tr_const!("Renames the bus system")),
            optional("remove", Kind::Bool, tr_const!("Removes the bus system with its connections")),
        ],
        run: set_bus_system,
    },
    CtxSpec {
        name: "connect_ports",
        help: tr_const!("Connects two ports of stations with a network cable; connections already on these ports are replaced"),
        params: &[
            param("a", Kind::Str, tr_const!("First port as station:port, e.g. PLC1:X1 P2")),
            param("b", Kind::Str, tr_const!("Second port as station:port")),
            optional("cable", Kind::Str, tr_const!("Cable tag")),
            optional("create_cable", Kind::Bool, tr_const!("Creates a bus cable for the connection (without cable tag)")),
        ],
        run: connect_ports,
    },
    CtxSpec {
        name: "create_bus_cables",
        help: tr_const!("Creates a cable of the bus type (type, cores, cross-section) for every bus connection without cable"),
        params: &[],
        run: create_bus_cables,
    },
    CtxSpec {
        name: "import_automationml",
        help: tr_const!("Imports a PLC hardware configuration from AutomationML (e.g. exported from TIA Portal): stations, modules, addresses, subnets, port connections and tag comments"),
        params: &[param("text", Kind::Str, tr_const!("AutomationML content")), optional("dry_run", Kind::Bool, tr_const!("Only shows what would change"))],
        run: import_automationml,
    },
    CtxSpec {
        name: "disconnect_port",
        help: tr_const!("Removes the bus connection of a port"),
        params: &[param("port", Kind::Str, tr_const!("Port as station:port"))],
        run: disconnect_port,
    },
];

const STATION: &str = tr_const!("Station name, e.g. PLC1");

pub fn description_json(d: &DeviceDescription) -> Value {
    json!({
        "id": d.id,
        "name": d.title(),
        "manufacturer": d.manufacturer,
        "order_number": d.order_number,
        "kind": format!("{:?}", d.kind),
        "inputs": d.inputs,
        "outputs": d.outputs,
        "input_bytes": d.input_bytes,
        "output_bytes": d.output_bytes,
        "slots": d.slots,
        "ports": d.ports.iter().map(|p| json!({ "name": p.name, "bus": p.bus.key() })).collect::<Vec<_>>(),
        "source": if d.source.is_empty() { "built-in" } else { d.source.as_str() },
    })
}

pub fn hardware_json(prj: &Project) -> Value {
    let hw = &prj.plc;
    let stations: Vec<Value> = hw
        .stations
        .iter()
        .map(|st| {
            let modules: Vec<Value> = plc_hw::modules(prj, st.id)
                .iter()
                .map(|m| {
                    json!({
                        "card": m.card,
                        "rack": m.rack,
                        "slot": m.slot,
                        "device": m.description.as_ref().map(|d| d.id.clone()),
                        "inputs": [m.inputs_used, m.description.as_ref().map(|d| d.inputs)],
                        "outputs": [m.outputs_used, m.description.as_ref().map(|d| d.outputs)],
                        "input_range": [m.input_start, m.input_bytes],
                        "output_range": [m.output_start, m.output_bytes],
                        "areas": m.areas.iter().map(ToString::to_string).collect::<Vec<_>>(),
                    })
                })
                .collect();
            json!({
                "name": st.name,
                "kind": st.kind.key(),
                "tag": st.tag,
                "device": plc_hw::station_description(prj, st).map(|d| d.id),
                "scheme": st.scheme.key(),
                "network": if st.network_name.is_empty() { prj.plc.bus_name(st.bus) } else { &st.network_name },
                "address": st.address,
                "device_number": st.device_number,
                "controller": hw.controller_name(st),
                "comment": st.comment,
                "ports": plc_hw::ports(prj, st).iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
                "racks": st.racks.iter().map(|r| json!({ "number": r.number, "slots": r.slots, "part": r.part })).collect::<Vec<_>>(),
                "modules": modules,
            })
        })
        .collect();
    let unassigned: Vec<String> = openecraft_core::plc::cards(prj).into_iter().filter(|c| plc_hw::station_of(prj, c).is_none()).collect();
    json!({
        "stations": stations,
        "unassigned_cards": unassigned,
        "bus_systems": hw.networks.iter().map(|n| json!({ "name": n.name, "kind": n.kind.key(), "subnet": n.subnet })).collect::<Vec<_>>(),
        "connections": hw.connections.iter().map(|c| json!({ "network": if c.network_name.is_empty() { hw.bus_name(c.bus) } else { &c.network_name }, "a": hw.port_text(&c.a), "b": hw.port_text(&c.b), "cable": c.cable })).collect::<Vec<_>>(),
        "bus_cables": prj.cables.iter().filter(|c| c.bus.is_some() || !plc_hw::cable_links(prj, &c.tag).is_empty()).map(|c| json!({
            "cable": c.tag,
            "type": c.cable_type,
            "bus": c.bus.map(|b| b.key()),
            "cores": c.cores,
            "length_m": c.length,
            "connections": plc_hw::cable_links(prj, &c.tag).len(),
        })).collect::<Vec<_>>(),
        "problems": plc_hw::problems(prj).into_iter().map(|i| i.message()).collect::<Vec<_>>(),
    })
}

fn get_plc_hardware(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(hardware_json(prj))
}

fn get_plc_points(prj:&Project,a:&Args)->Result<Value,String> {
    let nl=openecraft_core::netlist::Netlist::build(prj,true);
    let points=if a.flag("representations") {openecraft_core::plc::representations(prj,&nl)} else {openecraft_core::plc::points(prj,&nl)};
    Ok(json!(points.iter().map(|p| {
        let channels=openecraft_core::plc::channels::definitions(prj,p.id);
        let pins=p.channel_index.and_then(|i|channels.get(i)).map(|c|c.pins.clone()).unwrap_or_default();
        json!({"symbol":p.id,"channel":p.channel_index,"card":p.card,"address":p.address,"input":p.direction,
               "kind":p.io_kind(),"designation":p.channel,"terminal":p.terminal,"pins":pins,"comment":p.function_text,
               "symbolic":p.symbolic,"data_type":p.data_type,"connected":p.connected,"page":prj.pages[p.page].name,
               "binding":p.channel_index.and_then(|index|prj.pages[p.page].symbols[p.sym].plc_bindings.get(&index)),
               "hardware_index":p.channel_index.and_then(|index|openecraft_core::model::plc_hw::bindings::index(prj,p.id,index))})
    }).collect::<Vec<_>>()))
}

fn set_plc_channel(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id=int_in(a,"symbol",1,NO_LIMIT)?.unwrap_or(0) as u64;
        let index=int_in(a,"channel",0,NO_LIMIT)?.unwrap_or(0) as usize;
        if index>=openecraft_core::plc::channels::definitions(prj,id).len() {return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No connection point {}",format!("{id}:{index}"))));}
        let mut changed=false;
        for (param,field) in [("address","address"),("symbolic","symbol"),("comment","comment"),("data_type","data_type")] {
            if let Some(value)=a.str(param) {changed|=openecraft_core::plc::channels::set(prj,id,index,field,value)?;}
        }
        Ok(json!({"changed":changed,"symbol":id,"channel":index}))
    })
}

fn configure_plc_hardware(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let r = plc_hw::auto_configure(prj, a.flag("cables"));
        let mut v = hardware_json(prj);
        v["created"] = json!({ "stations": r.stations, "bus_systems": r.networks, "cards_assigned": r.assigned, "addresses_changed": r.addresses, "connections": r.connections, "cables": r.cables });
        Ok(v)
    })
}

fn set_station(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        // A station's own name as stored (an import keeps spaces) before the trimmed one of a new station.
        let raw = a.req("name");
        let name = if prj.plc.station(raw).is_some() { raw.to_string() } else { raw.trim().to_string() };
        if name.is_empty() && prj.plc.station(&name).is_none() {
            return Err(tr_fmt!("Missing parameter: {}", "name"));
        }
        let kind = a.str("kind").map(|k| StationKind::parse(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown station kind: {}", k)))).transpose()?;
        let scheme = a.str("scheme").map(|k| Scheme::parse(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown address scheme: {}", k)))).transpose()?;
        if let Some(d) = a.str("device").filter(|d| !d.is_empty()) {
            if plc_hw::find_description(prj, d).is_none() {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No device description {}", d)));
            }
        }
        let bus = match a.str("network") {
            Some(n) if n.trim().is_empty() => Some(0),
            Some(n) => Some(prj.plc.network(n).or_else(|| prj.plc.network(n.trim())).map(|n| n.id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No bus system {}", n)))?),
            None => None,
        };
        let new_name = a.str("new_name").map(str::trim).filter(|n| !n.is_empty() && *n != name);
        if let Some(new) = new_name.filter(|n| prj.plc.station(n).is_some()) {
            return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("Station {} exists already", new)));
        }
        let controller = match a.str("controller") {
            Some(c) if c.trim().is_empty() => Some(0),
            Some(c) => Some(prj.plc.station(c).or_else(|| prj.plc.station(c.trim())).map(|s| s.id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No station {}", c)))?),
            None => None,
        };
        if prj.plc.station(&name).is_none() {
            let id = prj.new_id();
            prj.plc.stations.push(Station { id, name: name.clone(), ..Default::default() });
        }
        let i = prj.plc.stations.iter().position(|st| st.name == name).unwrap();
        let old_scheme = prj.plc.stations[i].scheme;
        {
            let st = &mut prj.plc.stations[i];
            st.kind = kind.unwrap_or(st.kind);
            st.scheme = scheme.unwrap_or(st.scheme);
            if let Some(bus) = bus {
                st.bus = bus;
                st.network_name.clear();
            }
            if let Some(v) = a.str("tag").filter(|v| st.tag != *v) {
                st.tag.set(v);
            }
            if let Some(c) = controller {
                st.controller = c;
                st.controller_name.clear();
            }
            for (key, field) in [
                ("device", &mut st.device),
                ("address", &mut st.address),
                ("comment", &mut st.comment),
            ] {
                if let Some(v) = a.str(key) {
                    *field = v.to_string();
                }
            }
            if let Some(n) = int_in(a, "device_number", 0, u32::MAX.into())? {
                st.device_number = n as u32;
            }
        }
        let converted = if prj.plc.stations[i].scheme != old_scheme { plc_hw::convert_addresses(prj) } else { 0 };
        // Cards, remote I/O and connections refer to the ID: a rename changes only the name.
        if let Some(new) = new_name {
            prj.plc.stations[i].name = new.to_string();
        }
        // Those an older file put on a station of this name, which did not exist then, are on it now.
        prj.plc.resolve_own_names();
        prj.plc.resolve_cards(&mut prj.plc_cards);
        prj.settle_racks();
        let mut v = hardware_json(prj);
        v["addresses_changed"] = converted.into();
        Ok(v)
    })
}

fn remove_station(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        if prj.plc.station(name).is_none() {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No station {}", name)));
        }
        plc_hw::remove_station(prj, name);
        Ok(hardware_json(prj))
    })
}

fn set_plc_card(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let card = a.req("card").to_string();
        if let Some(st) = a.str("station").filter(|st| !st.is_empty()) {
            if prj.plc.station(st).is_none() {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No station {}", st)));
            }
        }
        if let Some(d) = a.str("device").filter(|d| !d.is_empty()) {
            if plc_hw::find_description(prj, d).is_none() {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No device description {}", d)));
            }
        }
        let areas = a.str("areas").map(plc_hw::AddressArea::parse_list).transpose()?;
        let station = prj.plc.station_id(a.str("station").unwrap_or(""));
        let c = prj.plc_cards.entry(card.clone()).or_default();
        let old = c.clone();
        if a.str("station").is_some() {
            c.station = station;
            c.station_name.clear();
        }
        if let Some(v) = a.str("device") {
            c.device = v.to_string();
        }
        if let Some(v) = int_in(a, "rack", 0, NO_LIMIT)? {
            c.rack = 0;
            c.rack_number = v.to_string();
        }
        if let Some(v) = int_in(a, "slot", 0, NO_LIMIT)? {
            c.slot = v.to_string();
        }
        if let Some(v) = int_in(a, "start_byte", 0, u32::MAX.into())? {
            c.start_byte = v as u32;
        }
        if let Some(v) = a.int("output_byte") {
            c.output_byte = (v >= 0).then_some(v as u32);
        }
        match areas {
            Some(areas) => c.set_areas(areas),
            None => c.follow_starts(&old),
        }
        // The rack of that number of the card's station, made where it has none.
        prj.settle_racks();
        let readdress=a.flag("readdress") || a.int("start_byte").is_some() || a.int("output_byte").is_some() || a.str("areas").is_some_and(|t| !t.trim().is_empty())
            || a.int("slot").is_some() && plc_hw::scheme_of(prj,&card)==Scheme::Rockwell;
        let n = if readdress {openecraft_core::plc::readdress(prj, &card)} else {0};
        let mut v = hardware_json(prj);
        v["addresses_changed"] = n.into();
        Ok(v)
    })
}

/// The index of the station `name` and the rack number of `a`.
fn rack_of(prj: &Project, a: &Args) -> Result<(usize, String), String> {
    let name = a.req("station");
    let i = prj.plc.stations.iter().position(|s| s.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No station {}", name)))?;
    match a.req("number").trim() {
        "" => Err(tr_fmt!("Missing parameter: {}", "number")),
        n => Ok((i, n.to_string())),
    }
}

fn set_rack(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let (i, number) = rack_of(prj, a)?;
        let slots = int_in(a, "slots", 0, u32::MAX.into())?;
        if !prj.plc.stations[i].racks.iter().any(|r| r.number == number) {
            let id = prj.new_id();
            prj.plc.stations[i].racks.push(plc_hw::Rack { id, number: number.clone(), ..Default::default() });
        }
        let r = prj.plc.stations[i].racks.iter_mut().find(|r| r.number == number).unwrap();
        if let Some(n) = slots {
            r.slots = n as u32;
        }
        if let Some(p) = a.str("part") {
            r.part = p.to_string();
        }
        // Cards that name the rack by number are on it now.
        prj.settle_racks();
        Ok(hardware_json(prj))
    })
}

fn remove_rack(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let (i, number) = rack_of(prj, a)?;
        let st = &mut prj.plc.stations[i];
        let Some(id) = st.racks.iter().find(|r| r.number == number).map(|r| r.id) else {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No rack {} in station {}", number, st.name)));
        };
        st.racks.retain(|r| r.id != id);
        for c in prj.plc_cards.values_mut().filter(|c| c.rack == id) {
            c.rack = 0;
        }
        Ok(hardware_json(prj))
    })
}

fn set_bus_system(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let raw = a.req("name");
        let name = if prj.plc.network(raw).is_some() { raw.to_string() } else { raw.trim().to_string() };
        if name.is_empty() && prj.plc.network(&name).is_none() {
            return Err(tr_fmt!("Missing parameter: {}", "name"));
        }
        if a.flag("remove") {
            if prj.plc.network(&name).is_none() {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No bus system {}", name)));
            }
            plc_hw::remove_network(prj, &name);
            return Ok(hardware_json(prj));
        }
        let kind = a.str("kind").map(|k| BusKind::parse(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown bus system: {}", k)))).transpose()?;
        let new_name = a.str("new_name").map(str::trim).filter(|n| !n.is_empty() && *n != name);
        if let Some(new) = new_name.filter(|n| prj.plc.network(n).is_some()) {
            return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("Bus system {} exists already", new)));
        }
        if prj.plc.network(&name).is_none() {
            let kind = kind.unwrap_or_default();
            let subnet = if kind.ethernet() { "192.168.0.0".to_string() } else { String::new() };
            let id = prj.new_id();
            prj.plc.networks.push(BusSystem { id, name: name.clone(), kind, subnet });
        }
        let net = prj.plc.networks.iter_mut().find(|n| n.name == name).unwrap();
        // Stations and connections refer to the ID: a rename changes only the name.
        if let Some(new) = new_name {
            net.name = new.to_string();
        }
        if let Some(k) = kind {
            net.kind = k;
        }
        if let Some(v) = a.str("subnet") {
            net.subnet = v.to_string();
        }
        // Stations an older file put on a bus system of this name, which did not exist then, are on it now.
        prj.plc.resolve_own_names();
        Ok(hardware_json(prj))
    })
}

/// A port given as `station:port`, by the ID of its station.
fn port(prj: &Project, s: &str) -> Result<PortRef, String> {
    let (st, p) = s.split_once(':').ok_or_else(|| tr_fmt!("Port must be given as station:port: {}", s))?;
    match prj.plc.station_id(st.trim()) {
        0 => Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No station {}", st.trim()))),
        id => Ok(PortRef::new(id, p.trim())),
    }
}

fn connect_ports(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let (pa, pb) = (port(prj, a.req("a"))?, port(prj, a.req("b"))?);
        plc_hw::connect(prj, pa.clone(), pb.clone(), a.str("cable").unwrap_or(""))?;
        let i = prj.plc.connections.iter().position(|c| c.a == pa && c.b == pb).unwrap();
        if a.flag("create_cable") && prj.plc.connections[i].cable.is_empty() {
            plc_hw::add_bus_cable(prj, i);
        }
        Ok(hardware_json(prj))
    })
}

fn create_bus_cables(ctx: &mut Ctx, _: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let n = plc_hw::create_cables(prj);
        let mut v = hardware_json(prj);
        v["created"] = n.into();
        Ok(v)
    })
}

fn disconnect_port(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let p = port(prj, a.req("port"))?;
        let before = prj.plc.connections.len();
        prj.plc.connections.retain(|c| c.a != p && c.b != p);
        if prj.plc.connections.len() == before {
            return Err(tr_fmt!("Port {} is not connected", prj.plc.port_text(&p)));
        }
        Ok(hardware_json(prj))
    })
}

/// With `dry_run` the rows of what the import would change (`interchange::Proposal`,
/// applied as a whole), otherwise the import with the hardware after it.
fn import_automationml(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    if a.flag("dry_run") {
        let p = openecraft_aml::aml::propose(ctx.project(), a.req("text"))?;
        return serde_json::to_value(p).map_err(|e| e.to_string());
    }
    ctx.edit(|prj| {
        let r = openecraft_aml::aml::import(prj, a.req("text"))?;
        let mut v = hardware_json(prj);
        v["imported"] = json!({ "stations": r.stations, "modules": r.modules, "bus_systems": r.networks, "connections": r.connections, "addresses_changed": r.addresses, "texts_changed": r.texts, "recognized_by_id": r.recognized });
        Ok(v)
    })
}

fn list_device_descriptions(prj: &Project, a: &Args) -> Result<Value, String> {
    let f = a.str("filter").unwrap_or("").to_lowercase();
    Ok(plc_hw::descriptions(prj)
        .iter()
        .filter(|d| f.is_empty() || [&d.id, &d.title(), &d.order_number].iter().any(|t| t.to_lowercase().contains(&f)))
        .map(description_json)
        .collect())
}

#[cfg(test)]
mod tests;
