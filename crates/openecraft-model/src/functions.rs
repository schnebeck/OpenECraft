//! Function definitions: what a placed symbol represents (coil, NO contact, motor,
//! PLC input …). A definition gives the identifying letter, the default symbol and
//! connection point designations, default property values, the placement scheme
//! and which property groups apply. Built-in definitions cover the symbol library;
//! projects add their own reusable ones (also through property library files).

use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::model::*;
use crate::parts::FnKind;
use crate::properties::Group;
use crate::symbols::{self, Func};
use std::sync::OnceLock;
pub use crate::model::functions::{FnCategory, FunctionDef};

impl FnCategory {
    pub const ALL: [FnCategory; 21] = [
        FnCategory::Relays,
        FnCategory::Contacts,
        FnCategory::Switches,
        FnCategory::Sensors,
        FnCategory::Protection,
        FnCategory::Motors,
        FnCategory::Drives,
        FnCategory::Signal,
        FnCategory::Measuring,
        FnCategory::PowerSupply,
        FnCategory::Installation,
        FnCategory::Terminals,
        FnCategory::Plugs,
        FnCategory::Plc,
        FnCategory::Passive,
        FnCategory::Semiconductors,
        FnCategory::BlackBox,
        FnCategory::Potentials,
        FnCategory::Fluid,
        FnCategory::Process,
        FnCategory::General,
    ];

    pub fn title(self) -> &'static str {
        match self {
            FnCategory::Relays => tr("Relays, contactors"),
            FnCategory::Contacts => tr("Contacts"),
            FnCategory::Switches => tr("Switches, pushbuttons"),
            FnCategory::Sensors => tr("Sensors"),
            FnCategory::Protection => tr("Protective devices"),
            FnCategory::Motors => tr("Motors"),
            FnCategory::Drives => tr("Drives"),
            FnCategory::Signal => tr("Signal devices"),
            FnCategory::Measuring => tr("Measuring instruments"),
            FnCategory::PowerSupply => tr("Power supplies, transformers"),
            FnCategory::Installation => tr("Installation devices"),
            FnCategory::Terminals => tr("Terminals"),
            FnCategory::Plugs => tr("Plugs"),
            FnCategory::Plc => tr("PLC"),
            FnCategory::Passive => tr("Passive components"),
            FnCategory::Semiconductors => tr("Semiconductor components"),
            FnCategory::BlackBox => tr("Black boxes"),
            FnCategory::Potentials => tr("Potentials, interruption points"),
            FnCategory::Fluid => tr("Fluid power"),
            FnCategory::Process => tr("Process engineering"),
            FnCategory::General => tr("General"),
        }
    }

    /// Property groups that apply besides the common ones ([`Group::is_common`]).
    pub fn groups(self) -> &'static [Group] {
        use Group::*;
        match self {
            FnCategory::Relays => &[Electrical, Control, Contacts, Safety],
            FnCategory::Contacts => &[Electrical, Contacts],
            FnCategory::Switches => &[Electrical, Contacts, Signal, Safety],
            FnCategory::Sensors => &[Electrical, Sensor, Communication, Safety, Process],
            FnCategory::Protection => &[Electrical, Protection, Contacts],
            FnCategory::Motors => &[Electrical, Motor],
            FnCategory::Drives => &[Electrical, Drive, Communication, Safety],
            FnCategory::Signal => &[Electrical, Signal],
            FnCategory::Measuring => &[Electrical, Sensor, PowerSupply],
            FnCategory::PowerSupply => &[Electrical, PowerSupply],
            FnCategory::Installation | FnCategory::Terminals | FnCategory::Plugs | FnCategory::Passive | FnCategory::Semiconductors | FnCategory::Potentials => &[Electrical],
            FnCategory::Plc => &[Electrical, Plc, Communication, Safety],
            FnCategory::Fluid => &[Electrical, Control, Fluid],
            FnCategory::Process => &[Process, Fluid, Sensor],
            FnCategory::BlackBox | FnCategory::General => &Group::ALL,
        }
    }
}

impl FunctionDef {
    pub fn title(&self) -> String {
        match self.builtin.then(|| ROWS.iter().find(|r| r.0 == self.key)).flatten() {
            Some(r) => tr(r.1).to_string(),
            None => self.name.clone(),
        }
    }

    pub fn pin_list(&self) -> Vec<String> {
        self.pins.split_whitespace().map(String::from).collect()
    }

    /// The pairs of connection points the current passes through ([`FunctionDef::through`])
    /// on the placed symbol `symbol`: its own, else (a built-in definition, or one stored
    /// before it declared them) those of the built-in definition of the placed symbol.
    /// Those of a protective device only carry the potential on ([`declares_pairs`](Self::declares_pairs)).
    pub fn through_pairs<'a>(&'a self, symbol: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
        through_tokens(self.through_text(symbol)).filter_map(|p| p.split_once(':')).filter(|(a, b)| !a.is_empty() && !b.is_empty())
    }

    /// The pairs that apply to the definition's own symbol and whether they are inherited:
    /// without pairs of its own (a built-in definition, or one stored before it declared
    /// them) it takes those of the built-in definition of the symbol it is placed on.
    pub fn through_effective(&self) -> (&str, bool) {
        (self.through_text(&self.symbol), self.through.is_none() && self.declares_pairs())
    }

    fn through_text(&self, symbol: &str) -> &str {
        match &self.through {
            _ if !self.declares_pairs() => "",
            Some(own) => own,
            None if passes_through(self.kind) => builtin_through(symbol),
            None => library_poles(symbol).map_or("", |p| p.0.as_str()),
        }
    }

    /// Whether the pairs of the definition are read: those of a meter or generic function by
    /// the calculations, the simulation and the potentials ([`passes_through`]), those of a
    /// function that passes the potential on by the potentials only.
    pub fn declares_pairs(&self) -> bool {
        passes_through(self.kind) || passes_potential_by_default(self.kind) || self.passes_potential()
    }

    /// The potential continues through the poles of the function ([`FunctionDef::pass_potential`]):
    /// as set on the definition, else as its kind has it ([`passes_potential_by_default`]).
    pub fn passes_potential(&self) -> bool {
        self.pass_potential.unwrap_or_else(|| passes_potential_by_default(self.kind))
    }
}

/// Whether the potential continues through the poles of a function of the kind unless its
/// definition says otherwise: protective devices, main switches and main contacts, the
/// primary of a current transformer and meters (through the pairs the current passes
/// through); the wire after a circuit breaker is still L1 for the reader.
pub fn passes_potential_by_default(kind: FnKind) -> bool {
    use FnKind as K;
    matches!(
        kind,
        K::Breaker1 | K::Breaker2 | K::Breaker3 | K::Breaker4 | K::ResidualCurrent | K::MotorProtection | K::Overload | K::Fuse | K::Fuse3 | K::Disconnector3 | K::Disconnector4 | K::MainContacts3 | K::MainContacts4 | K::MainContact | K::CurrentTransformer | K::Meter
    )
}

type Row = (&'static str, &'static str, FnCategory, FnKind, &'static str, &'static [&'static str], &'static str);

/// Key, name, category, kind, letter, the symbols the definition stands for (the first
/// is its default symbol) and the item number (trade, area, category, group, points and
/// definition, `item_schemes`; a new row takes a free number, never one of another row).
const ROWS: &[Row] = {
    use FnCategory as C;
    use FnKind as K;
    &[
        ("fn.coil", tr_const!("Relay / contactor coil"), C::Relays, K::Coil, "K", &["coil", "nfpa_coil", "sl_contactor"], "1.10.10.10.n.0"),
        ("fn.timer_on", tr_const!("Timer relay coil, on-delay"), C::Relays, K::Coil, "K", &["coil_on"], "1.10.10.10.2.0"),
        ("fn.timer_off", tr_const!("Timer relay coil, off-delay"), C::Relays, K::Coil, "K", &["coil_off"], "1.10.10.10.2.10"),
        ("fn.safety_relay", tr_const!("Safety relay"), C::Relays, K::Generic, "K", &[], "1.10.10.20.n.0"),
        ("fn.no", tr_const!("NO contact"), C::Contacts, K::No, "K", &["no", "nfpa_no"], "1.10.20.10.2.0"),
        ("fn.nc", tr_const!("NC contact"), C::Contacts, K::Nc, "K", &["nc", "nfpa_nc"], "1.10.20.20.2.0"),
        ("fn.co", tr_const!("Changeover contact"), C::Contacts, K::Changeover, "K", &["co"], "1.10.20.30.n.0"),
        ("fn.no_on", tr_const!("NO contact, on-delay"), C::Contacts, K::NoOnDelay, "K", &["no_on", "nfpa_notc"], "1.10.20.40.2.0"),
        ("fn.nc_on", tr_const!("NC contact, on-delay"), C::Contacts, K::NcOnDelay, "K", &["nc_on", "nfpa_ncto"], "1.10.20.50.2.0"),
        ("fn.no_off", tr_const!("NO contact, off-delay"), C::Contacts, K::NoOffDelay, "K", &["no_off"], "1.10.20.60.2.0"),
        ("fn.nc_off", tr_const!("NC contact, off-delay"), C::Contacts, K::NcOffDelay, "K", &["nc_off"], "1.10.20.70.2.0"),
        ("fn.main3", tr_const!("Main contacts 3-pole"), C::Contacts, K::MainContacts3, "K", &["main3"], "1.10.20.80.6.0"),
        ("fn.main4", tr_const!("Main contacts 4-pole"), C::Contacts, K::MainContacts4, "K", &["main4"], "1.10.20.90.8.0"),
        ("fn.main1", tr_const!("Main contact 1-pole"), C::Contacts, K::MainContact, "K", &["main1"], "1.10.20.100.2.0"),
        ("fn.overload_aux", tr_const!("Overload auxiliary contact"), C::Contacts, K::Nc, "F", &["ol_nc"], "1.10.20.20.2.10"),
        ("fn.pb_no", tr_const!("Pushbutton NO"), C::Switches, K::PushbuttonNo, "S", &["pb_no", "nfpa_pb_no"], "1.20.10.10.2.0"),
        ("fn.pb_nc", tr_const!("Pushbutton NC"), C::Switches, K::PushbuttonNc, "S", &["pb_nc", "nfpa_pb_nc"], "1.20.10.20.2.0"),
        ("fn.estop", tr_const!("Emergency stop"), C::Switches, K::PushbuttonNc, "S", &["estop"], "1.20.10.20.2.10"),
        ("fn.selector", tr_const!("Selector switch NO"), C::Switches, K::SwitchNo, "S", &["sel", "nfpa_ss"], "1.20.10.30.n.0"),
        ("fn.selector_nc", tr_const!("Selector switch NC"), C::Switches, K::SwitchNc, "S", &["sel_nc"], "1.20.10.40.2.0"),
        ("fn.key_switch", tr_const!("Key switch NO"), C::Switches, K::SwitchNo, "S", &["key_no"], "1.20.10.30.2.0"),
        ("fn.main_switch", tr_const!("Main switch 3-pole"), C::Switches, K::Disconnector3, "Q", &["disc3", "nfpa_disc3"], "1.20.10.50.6.0"),
        ("fn.main_switch4", tr_const!("Main switch 4-pole"), C::Switches, K::Disconnector4, "Q", &["isol4", "isol4_lock", "swdisc4", "swdisc4_trip", "swdisc4_turn"], "1.20.10.50.8.0"),
        ("fn.proximity", tr_const!("Proximity sensor"), C::Sensors, K::Sensor, "B", &["prox"], "1.100.10.10.n.0"),
        ("fn.position", tr_const!("Position switch NO"), C::Sensors, K::Sensor, "B", &["limit", "nfpa_ls_no"], "1.100.10.10.2.0"),
        ("fn.position_nc", tr_const!("Position switch NC"), C::Sensors, K::SensorNc, "B", &["limit_nc", "nfpa_ls_nc"], "1.100.10.20.2.0"),
        ("fn.pressure_switch", tr_const!("Pressure switch"), C::Sensors, K::Sensor, "B", &["pressure_no"], "1.100.10.10.2.10"),
        ("fn.temperature_switch", tr_const!("Temperature switch"), C::Sensors, K::SensorNc, "B", &["temp_nc"], "1.100.10.20.2.10"),
        ("fn.level_switch", tr_const!("Level switch"), C::Sensors, K::Sensor, "B", &["level_no"], "1.100.10.10.2.20"),
        ("fn.transmitter", tr_const!("Measuring transducer"), C::Sensors, K::Transmitter, "B", &["transmitter"], "1.100.10.30.2.0"),
        ("fn.thermistor", tr_const!("Thermistor (PTC)"), C::Sensors, K::Thermistor, "B", &["ptc"], "1.100.10.40.2.0"),
        ("fn.instrument", tr_const!("Instrument (PCT loop)"), C::Sensors, K::Transmitter, "B", &["pid_instrument"], "1.100.10.30.1.0"),
        ("fn.fuse", tr_const!("Fuse"), C::Protection, K::Fuse, "F", &["fuse", "nfpa_fuse", "sl_fuse"], "1.30.10.10.n.0"),
        ("fn.fuse3", tr_const!("Fuse 3-pole"), C::Protection, K::Fuse3, "F", &["fuse3"], "1.30.10.20.6.0"),
        ("fn.fuse_switch3", tr_const!("Fuse switch-disconnector 3-pole"), C::Protection, K::Fuse3, "Q", &["fuse_swdisc3", "sl_fuse_switch"], "1.30.10.20.n.0"),
        ("fn.cb1", tr_const!("Circuit breaker 1-pole"), C::Protection, K::Breaker1, "F", &["cb1"], "1.30.10.30.2.0"),
        ("fn.cb2", tr_const!("Circuit breaker 2-pole"), C::Protection, K::Breaker2, "F", &["cb2"], "1.30.10.40.4.0"),
        ("fn.cb3", tr_const!("Circuit breaker 3-pole"), C::Protection, K::Breaker3, "Q", &["cb3", "nfpa_cb3", "sl_cb"], "1.30.10.50.n.0"),
        ("fn.cb4", tr_const!("Circuit breaker 4-pole"), C::Protection, K::Breaker4, "Q", &["cb4"], "1.30.10.60.8.0"),
        ("fn.rcd", tr_const!("Residual current device"), C::Protection, K::ResidualCurrent, "F", &["rcd4"], "1.30.10.70.n.0"),
        ("fn.rcbo2", tr_const!("Residual current circuit breaker 2-pole (RCBO)"), C::Protection, K::Breaker2, "F", &["rcbo1n", "rcbo2"], "1.30.10.75.4.0"),
        ("fn.rcbo4", tr_const!("Residual current circuit breaker 4-pole (RCBO)"), C::Protection, K::Breaker4, "F", &["rcbo3n", "rcbo4"], "1.30.10.75.8.0"),
        ("fn.motor_protection", tr_const!("Motor protection switch"), C::Protection, K::MotorProtection, "Q", &["mps3"], "1.30.10.80.n.0"),
        ("fn.overload", tr_const!("Overload relay"), C::Protection, K::Overload, "F", &["ol3", "nfpa_ol"], "1.30.10.90.n.0"),
        ("fn.spd", tr_const!("Surge protective device"), C::Protection, K::SurgeProtection, "F", &["spd"], "1.30.10.100.2.0"),
        ("fn.earth_electrode", tr_const!("Earth electrode"), C::Protection, K::Generic, "E", &["earth_electrode"], "1.30.10.110.1.0"),
        ("fn.motor3", tr_const!("Motor 3-phase"), C::Motors, K::Motor3, "M", &["motor3", "nfpa_motor", "sl_motor"], "1.40.10.10.n.0"),
        ("fn.motor1", tr_const!("Motor 1-phase"), C::Motors, K::Motor1, "M", &["motor1"], "1.40.10.20.n.0"),
        ("fn.motor_dc", tr_const!("Motor DC"), C::Motors, K::MotorDc, "M", &["motor_dc"], "1.40.10.30.n.0"),
        ("fn.brake", tr_const!("Brake"), C::Motors, K::Brake, "Y", &["brake"], "1.40.10.40.2.0"),
        ("fn.actuator", tr_const!("Valve actuator"), C::Motors, K::Actuator, "M", &["actuator"], "1.40.10.50.3.0"),
        ("fn.vfd", tr_const!("Frequency converter"), C::Drives, K::FrequencyConverter, "T", &["vfd"], "1.40.20.10.7.0"),
        ("fn.soft_starter", tr_const!("Soft starter"), C::Drives, K::SoftStarter, "Q", &["softstarter"], "1.40.20.20.6.0"),
        ("fn.lamp", tr_const!("Indicator lamp"), C::Signal, K::Signal, "P", &["lamp", "nfpa_lamp"], "1.50.10.10.2.0"),
        ("fn.horn", tr_const!("Horn / buzzer"), C::Signal, K::Signal, "P", &["horn"], "1.50.10.10.2.10"),
        ("fn.meter", tr_const!("Measuring instrument"), C::Measuring, K::Meter, "P", &["ammeter", "voltmeter"], "1.60.10.10.n.0"),
        ("fn.ct", tr_const!("Current transformer"), C::Measuring, K::CurrentTransformer, "T", &["ct"], "1.60.10.20.n.0"),
        ("fn.energy_meter", tr_const!("Energy meter"), C::Measuring, K::Meter, "P", &["kwh3", "wh_meter", "sl_meter"], "1.60.10.10.n.10"),
        ("fn.energy_meter_ct", tr_const!("Energy meter, transformer-operated"), C::Measuring, K::Meter, "P", &["kwh3_ct"], "1.60.10.10.n.20"),
        ("fn.psu", tr_const!("Power supply"), C::PowerSupply, K::PowerSupply, "T", &["psu"], "1.70.10.10.n.0"),
        ("fn.transformer", tr_const!("Transformer"), C::PowerSupply, K::Transformer, "T", &["trafo", "sl_trafo"], "1.70.10.20.n.0"),
        ("fn.battery", tr_const!("Battery"), C::PowerSupply, K::Battery, "G", &["battery", "sl_battery"], "1.70.10.30.n.0"),
        ("fn.pv_generator", tr_const!("PV generator"), C::PowerSupply, K::PvGenerator, "G", &["pv", "sl_pv"], "1.70.10.40.n.0"),
        ("fn.inverter", tr_const!("Inverter"), C::PowerSupply, K::PowerSupply, "T", &["psu_dcac", "hybrid_inverter", "inverter_charger", "sl_inverter"], "1.70.10.10.n.10"),
        ("fn.solar_charger", tr_const!("Solar charge controller"), C::PowerSupply, K::PowerSupply, "T", &["mppt"], "1.70.10.10.4.0"),
        ("fn.heater", tr_const!("Heating element"), C::Installation, K::Heater, "E", &["heater"], "1.180.10.10.n.0"),
        ("fn.luminaire", tr_const!("Luminaire"), C::Installation, K::Signal, "E", &["luminaire"], "1.180.10.20.3.0"),
        ("fn.socket", tr_const!("Socket outlet"), C::Installation, K::SocketOutlet, "X", &["socket"], "1.180.10.30.n.0"),
        ("fn.installation_switch", tr_const!("Installation switch"), C::Installation, K::Generic, "S", &["inst_switch", "inst_switch2", "inst_dimmer", "inst_push"], "1.180.10.40.1.0"),
        ("fn.lighting_outlet", tr_const!("Lighting outlet"), C::Installation, K::Generic, "E", &["inst_lamp", "inst_luminaire"], "1.180.10.50.1.0"),
        ("fn.installation_socket", tr_const!("Double socket outlet with PE"), C::Installation, K::Generic, "X", &["inst_socket2"], "1.180.10.60.1.0"),
        ("fn.junction_box", tr_const!("Junction box"), C::Installation, K::Generic, "X", &["inst_junction"], "1.180.10.70.1.0"),
        ("fn.motion_detector", tr_const!("Motion detector"), C::Installation, K::Generic, "B", &["inst_motion"], "1.180.10.80.1.0"),
        ("fn.distribution_board", tr_const!("Distribution board"), C::Installation, K::Generic, "A", &["inst_board"], "1.180.10.90.1.0"),
        // The filing place of the installation symbols no definition above stands for (boxes,
        // thermostat, bell, …: `FILED` of the example `number_items`), so that their numbers lie
        // in this category; it lists no symbol, so placing one keeps the definition it had.
        ("fn.installation_device", tr_const!("Installation device"), C::Installation, K::Generic, "", &[], "1.180.10.100.n.0"),
        ("fn.terminal", tr_const!("Terminal"), C::Terminals, K::Terminal, "X", &["term", "term_4"], "1.110.10.10.n.0"),
        ("fn.terminal_pe", tr_const!("PE terminal"), C::Terminals, K::Terminal, "X", &["term_pe"], "1.110.10.10.2.0"),
        ("fn.terminal_n", tr_const!("N terminal"), C::Terminals, K::Terminal, "X", &["term_n"], "1.110.10.10.2.10"),
        ("fn.terminal_disconnect", tr_const!("Disconnect terminal"), C::Terminals, K::Terminal, "X", &["term_disc"], "1.110.10.10.2.20"),
        ("fn.terminal_fuse", tr_const!("Fuse terminal"), C::Terminals, K::Terminal, "X", &["term_fuse"], "1.110.10.10.2.30"),
        ("fn.plug_pair", tr_const!("Plug pin and socket"), C::Plugs, K::PlugPin, "X", &["plug_pair"], "1.120.10.10.n.0"),
        ("fn.plug_male", tr_const!("Plug male pin"), C::Plugs, K::PlugPin, "X", &["plug_m"], "1.120.10.10.n.10"),
        ("fn.plug_female", tr_const!("Plug female socket"), C::Plugs, K::PlugPin, "X", &["plug_f"], "1.120.10.10.n.20"),
        ("fn.plc_di", tr_const!("PLC digital input"), C::Plc, K::PlcInput, "A", &["plc_in"], "1.130.10.10.n.0"),
        ("fn.plc_do", tr_const!("PLC digital output"), C::Plc, K::PlcOutput, "A", &["plc_out"], "1.130.10.20.n.0"),
        ("fn.plc_ai", tr_const!("PLC analog input"), C::Plc, K::PlcAnalogInput, "A", &["plc_ai"], "1.130.10.30.n.0"),
        ("fn.plc_ao", tr_const!("PLC analog output"), C::Plc, K::PlcAnalogOutput, "A", &["plc_ao"], "1.130.10.40.n.0"),
        ("fn.plc_card", tr_const!("PLC card"), C::Plc, K::Generic, "A", &["plcbox_di8", "plcbox_do8"], "1.130.10.50.n.0"),
        ("fn.resistor", tr_const!("Resistor"), C::Passive, K::Generic, "R", &["res"], "1.80.10.10.2.0"),
        ("fn.potentiometer", tr_const!("Potentiometer"), C::Passive, K::Generic, "R", &["potentiometer"], "1.80.10.20.3.0"),
        ("fn.capacitor", tr_const!("Capacitor"), C::Passive, K::Generic, "C", &["cap"], "1.80.10.30.2.0"),
        ("fn.diode", tr_const!("Diode"), C::Semiconductors, K::Generic, "V", &["diode"], "1.90.10.10.2.0"),
        ("fn.led", tr_const!("LED"), C::Semiconductors, K::Generic, "P", &["led"], "1.90.10.20.2.0"),
        ("fn.inductor", tr_const!("Inductor"), C::Passive, K::Generic, "L", &["inductor"], "1.80.10.40.2.0"),
        ("fn.varistor", tr_const!("Varistor"), C::Passive, K::Generic, "R", &["varistor"], "1.80.10.50.2.0"),
        ("fn.capacitor_polarized", tr_const!("Capacitor, polarized"), C::Passive, K::Generic, "C", &["cap_pol"], "1.80.10.60.2.0"),
        ("fn.zener_diode", tr_const!("Zener diode"), C::Semiconductors, K::Generic, "V", &["zener"], "1.90.10.30.2.0"),
        ("fn.photodiode", tr_const!("Photodiode"), C::Semiconductors, K::Generic, "B", &["photodiode"], "1.90.10.40.2.0"),
        ("fn.transistor", tr_const!("Transistor"), C::Semiconductors, K::Generic, "V", &["npn", "pnp", "nmos"], "1.90.10.50.3.0"),
        ("fn.thyristor", tr_const!("Thyristor"), C::Semiconductors, K::Generic, "V", &["thyristor", "triac"], "1.90.10.60.3.0"),
        ("fn.ntc", tr_const!("Thermistor NTC"), C::Passive, K::Generic, "R", &["ntc"], "1.80.10.70.2.0"),
        ("fn.photoresistor", tr_const!("Photoresistor (LDR)"), C::Passive, K::Generic, "R", &["ldr"], "1.80.10.80.2.0"),
        ("fn.optocoupler", tr_const!("Optocoupler"), C::Semiconductors, K::Generic, "U", &["optocoupler"], "1.90.10.70.4.0"),
        ("fn.bridge_rectifier", tr_const!("Bridge rectifier"), C::Semiconductors, K::Generic, "T", &["bridge_rect"], "1.90.10.80.4.0"),
        ("fn.black_box", tr_const!("Black box"), C::BlackBox, K::Generic, "A", &["box1", "box2", "box4"], "1.160.10.10.n.0"),
        ("fn.potential", tr_const!("Potential"), C::Potentials, K::Generic, "", &["ground"], "1.150.10.10.1.0"),
        ("fn.interruption", tr_const!("Interruption point"), C::Potentials, K::Generic, "", &["intr"], "1.150.10.20.1.0"),
        ("fn.valve_coil", tr_const!("Solenoid valve coil"), C::Fluid, K::Valve, "Y", &["valve"], "2.10.10.10.2.0"),
        ("fn.directional_valve", tr_const!("Directional valve"), C::Fluid, K::DirectionalValve, "QM", &["fl_valve42", "fl_valve52"], "2.10.10.20.n.0"),
        ("fn.cylinder", tr_const!("Cylinder"), C::Fluid, K::Cylinder, "MM", &["fl_cylinder", "fl_cylinder_sa"], "2.10.10.30.n.0"),
        ("fn.pump", tr_const!("Pump"), C::Fluid, K::Pump, "GP", &["fl_pump", "fl_compressor"], "2.10.10.40.2.0"),
        ("fn.fluid_component", tr_const!("Fluid component"), C::Fluid, K::FluidComponent, "", &["fl_filter", "fl_gauge", "fl_tank", "fl_source", "fl_silencer", "fl_throttle", "fl_shutoff", "fl_regulator", "fl_receiver", "fl_dryer", "fl_lubricator", "fl_coupling"], "2.10.10.50.n.0"),
        ("fn.process_pump", tr_const!("Process pump"), C::Process, K::Pump, "GP", &["pid_pump"], "3.10.10.10.2.0"),
        ("fn.process_component", tr_const!("Process component"), C::Process, K::FluidComponent, "", &["pid_vessel", "pid_valve", "pid_control_valve", "pid_check_valve", "pid_heat_exchanger", "pid_motor_valve", "pid_flow_meter", "pid_connection", "pid_heat_pump", "pid_buffer"], "3.10.10.20.n.0"),
        ("fn.generic", tr_const!("Generic function"), C::General, K::Generic, "", &[], "9.10.10.10.n.0"),
    ]
};

/// Pairs of connection points the current passes through ([`FunctionDef::through`]) of
/// built-in definitions: a direct energy meter carries the current of its conductors, a
/// transformer-rated one only takes the secondary currents of its transformers.
const THROUGH: &[(&str, &str)] = &[("fn.energy_meter", "1:2 3:4 5:6 N:N'"), ("fn.energy_meter_ct", "")];

/// The pole pairs of the built-in definitions that pass the potential on
/// ([`passes_potential_by_default`]), by the marks the poles of protective and switching
/// devices carry: of these each symbol has those that name two of its connection points.
const POLES: &[(&str, &str)] = &[
    ("1", "2"),
    ("3", "4"),
    ("5", "6"),
    ("7", "8"),
    ("N", "N'"),
    ("L", "L'"),
    ("L1", "L1'"),
    ("L2", "L2'"),
    ("L3", "L3'"),
    ("L1", "T1"),
    ("L2", "T2"),
    ("L3", "T3"),
    ("1/L1", "2/T1"),
    ("3/L2", "4/T2"),
    ("5/L3", "6/T3"),
];

/// The [`POLES`] of a symbol: as [`FunctionDef::through`] writes them, and the other side of
/// each connection point.
type SymbolPoles = (String, Vec<Option<usize>>);

/// The poles of a symbol of the library.
fn library_poles(symbol: &str) -> Option<&'static SymbolPoles> {
    static FITTED: OnceLock<std::collections::HashMap<&'static str, SymbolPoles>> = OnceLock::new();
    let fitted = FITTED.get_or_init(|| {
        let poles = |d: &symbols::SymbolDef| {
            let has = |label: &str| d.pins.iter().any(|p| p.label == label);
            let text = POLES.iter().filter(|p| has(p.0) && has(p.1)).map(|p| format!("{}:{}", p.0, p.1)).collect::<Vec<_>>().join(" ");
            (text, (0..d.pins.len()).map(|pin| pole_of(&d.pins, |p| p.label, pin)).collect())
        };
        symbols::library().iter().map(|d| (d.key, poles(d))).collect()
    });
    fitted.get(symbol)
}

/// The other side of the pole of `pin` by the [`POLES`], for a definition without pairs of its
/// own: they name the labels of the library symbol, so that other designations given to the
/// placed symbol do not matter, else the designations of the placed symbol.
pub fn builtin_pole(prj: &Project, s: &SymbolInst, pin: usize) -> Option<usize> {
    let by_label = match library_poles(&s.sym) {
        Some((_, poles)) => poles.get(pin).copied().flatten(),
        None => prj.symbol(&s.sym).and_then(|def| pole_of(&def.pins, |p| p.label, pin)),
    };
    by_label.or_else(|| pole_of(&s.pins, |p| p.as_str(), pin))
}

fn pole_of<T>(points: &[T], label: impl Fn(&T) -> &str, pin: usize) -> Option<usize> {
    let own = label(points.get(pin)?).trim();
    POLES.iter().find_map(|&(a, b)| {
        let other = if own == a {
            b
        } else if own == b {
            a
        } else {
            return None;
        };
        points.iter().position(|p| label(p).trim() == other)
    })
}

/// The pairs of the built-in definition of a symbol that name two of its connection points
/// (`wh_meter`: 1:2).
fn builtin_through(symbol: &str) -> &'static str {
    fitted_through(symbol).unwrap_or("")
}

/// [`builtin_through`] of a symbol whose built-in definition declares pairs, none for others.
fn fitted_through(symbol: &str) -> Option<&'static str> {
    static FITTED: OnceLock<Vec<(&'static str, String)>> = OnceLock::new();
    let fitted = FITTED.get_or_init(|| {
        let mut out = Vec::new();
        for r in ROWS {
            let Some(text) = THROUGH.iter().find(|t| t.0 == r.0).map(|t| t.1) else { continue };
            for &sym in r.5 {
                let labels: Vec<&str> = symbols::builtin(sym).map(|d| d.pins.iter().map(|p| p.label).collect()).unwrap_or_default();
                let fits = |p: &&str| p.split_once(':').is_some_and(|(a, b)| labels.contains(&a) && labels.contains(&b));
                out.push((sym, through_tokens(text).filter(fits).collect::<Vec<_>>().join(" ")));
            }
        }
        out
    });
    fitted.iter().find(|f| f.0 == symbol).map(|f| f.1.as_str())
}

/// Whether the calculations and the simulation follow the pairs a function of the kind
/// declares: only of one without a model of its own there (meters, generic functions);
/// switching, protective devices and loads keep theirs, the pairs of the first two carry
/// the potential on ([`FunctionDef::declares_pairs`]).
pub fn passes_through(kind: FnKind) -> bool {
    matches!(kind, FnKind::Meter | FnKind::Generic)
}

fn through_tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|t| !t.is_empty())
}

/// The connection points the pairs of a definition may name: its own designations, as many
/// as its symbol has connection points, else the labelled ones of its symbol; none without
/// either.
pub fn through_points(prj: &Project, d: &FunctionDef) -> Vec<String> {
    let symbol = (!d.symbol.is_empty()).then(|| prj.symbol(&d.symbol)).flatten();
    if !d.pins.trim().is_empty() {
        let mut points = d.pin_list();
        if let Some(sym) = symbol {
            points.truncate(sym.pins.len());
        }
        return points;
    }
    let Some(sym) = symbol else { return Vec::new() };
    // Unlabelled connection points cannot be named: the definition needs designations.
    sym.pins.iter().filter(|p| !p.label.is_empty()).map(|p| p.label.to_string()).collect()
}

/// Pairs of connection points the current passes through as written by the user (`1:2 3:4`,
/// separated by blanks, commas or semicolons) in the stored form `1:2 3:4`; refused: a
/// pair that is not two designations joined by one `:`, a connection point not among
/// `points`, a pair of one point and a point in two pairs.
pub fn check_through(text: &str, points: &[String]) -> Result<String, String> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for t in through_tokens(text) {
        let mut sides = t.split(':');
        match (sides.next(), sides.next(), sides.next()) {
            (Some(a), Some(b), None) if !a.is_empty() && !b.is_empty() => {
                if let Some(p) = [a, b].into_iter().find(|p| !points.iter().any(|q| q == p)) {
                    return Err(tr_fmt!("The pairs the current passes through name connection point {}, which the definition does not have", p));
                }
                if a == b {
                    return Err(tr_fmt!("A pair the current passes through joins connection point {} to itself", a));
                }
                if let Some(p) = [a, b].into_iter().find(|p| seen.contains(p)) {
                    return Err(tr_fmt!("Connection point {} is in more than one pair the current passes through", p));
                }
                seen.extend([a, b]);
                out.push(t);
            }
            _ => return Err(tr("Write each pair of connection points the current passes through as 1:2, the pairs separated by blanks").into()),
        }
    }
    Ok(out.join(" "))
}

/// The pairs of a definition in their stored form, refused where they no longer fit `points`
/// ([`through_points`]); inherited ones (`None`) follow the symbol it is placed on. A definition
/// whose pairs are not read ([`FunctionDef::declares_pairs`]) keeps them as written, unused.
pub fn refit_through(d: &FunctionDef, points: &[String]) -> Result<Option<String>, String> {
    if !d.declares_pairs() {
        return Ok(d.through.clone());
    }
    d.through.as_deref().map(|t| check_through(t, points)).transpose()
}

/// The pairs of `d`, edited from `base` (the definition it was, or the one it is derived from):
/// pairs left as `base` had them, those of the built-in definition of its symbol, follow a
/// new symbol or new connection points as that symbol's built-in pairs, where its built-in
/// definition declares pairs; elsewhere they stay. Pairs that no longer fit are left to the
/// caller ([`refit_through`]) and are not used ([`fitting_pairs`]).
pub fn follow_through(base: &FunctionDef, d: &mut FunctionDef) {
    let moved = d.symbol != base.symbol || d.pins != base.pins;
    // Inherited pairs (`None`) keep following the symbol the definition is placed on.
    let builtin_pairs = fitted_through(&base.symbol).is_some_and(|f| base.through.as_deref() == Some(f));
    if let Some(fitted) = fitted_through(&d.symbol).filter(|_| moved && builtin_pairs && d.through == base.through) {
        d.through = Some(fitted.into());
    }
}

/// Whether the pairs of `d` apply: inherited ones, or its own where they fit its connection
/// points ([`through_points`]); pairs that do not fit are not used.
pub fn fitting_pairs(prj: &Project, d: &FunctionDef) -> bool {
    d.through.is_none() || check_through(d.through.as_deref().unwrap_or_default(), &through_points(prj, d)).is_ok()
}

/// The other end of the primary of a current transformer (P1 ↔ P2): the conductor
/// passes through it.
pub fn primary_partner(s: &SymbolInst, pin: usize) -> Option<usize> {
    (pin < 2 && s.pins.len() >= 2 && crate::parts::kind_of_symbol(&s.sym) == Some(FnKind::CurrentTransformer)).then(|| 1 - pin)
}

/// The other connection point of a pair the current passes through as the function
/// definition of the symbol declares them ([`FunctionDef::through`]:
/// a direct energy meter 1 ↔ 2 … N ↔ N'). A pair of its own names connection points by the
/// designations of the definition, without them by the labels of the symbol, as the
/// definition checks them ([`through_points`]); inherited pairs name the labels
/// of the placed symbol. The placed symbol's own designations do not matter, a pair to a
/// connection point the placed symbol lacks joins nothing, and pairs of its own that do not
/// fit the definition ([`fitting_pairs`]) join none. None for a kind with a model of its own
/// ([`passes_through`]), such as a circuit breaker: the calculations would follow it twice.
pub fn declared_partner(prj: &Project, s: &SymbolInst, pin: usize) -> Option<usize> {
    let d = of_symbol(prj, s).filter(|d| passes_through(d.kind))?;
    pair_partner(prj, s, d, pin)
}

/// The other connection point of a pair of `d`, the definition of `s`, whatever its kind
/// ([`declared_partner`] says which names the pairs use).
pub fn pair_partner(prj: &Project, s: &SymbolInst, d: &FunctionDef, pin: usize) -> Option<usize> {
    if !fitting_pairs(prj, d) {
        return None;
    }
    let mut pairs = d.through_pairs(&s.sym).peekable();
    pairs.peek()?;
    let def = prj.symbol(&s.sym)?;
    let index = |name: &str| {
        let i = if d.pins.trim().is_empty() || d.through.is_none() { def.pins.iter().position(|p| p.label == name) } else { d.pins.split_whitespace().position(|p| p == name) };
        i.filter(|&i| i < def.pins.len())
    };
    pairs.find_map(|(a, b)| {
        let (a, b) = (index(a)?, index(b)?);
        if a == pin {
            Some(b)
        } else if b == pin {
            Some(a)
        } else {
            None
        }
    })
}

/// The built-in function definitions.
pub fn builtin() -> &'static [FunctionDef] {
    static DEFS: OnceLock<Vec<FunctionDef>> = OnceLock::new();
    DEFS.get_or_init(|| {
        ROWS.iter()
            .map(|&(key, name, category, kind, letter, syms, _)| FunctionDef {
                key: key.into(),
                name: name.into(),
                category,
                kind,
                letter: letter.into(),
                symbol: syms.first().map(|s| s.to_string()).unwrap_or_default(),
                through: THROUGH.iter().find(|t| t.0 == key).map(|t| t.1.to_string()),
                residual_release: matches!(key, "fn.rcbo2" | "fn.rcbo4").then_some(true),
                builtin: true,
                ..Default::default()
            })
            .collect()
    })
}

/// The item number of a built-in definition.
pub fn number(key: &str) -> Option<&'static str> {
    ROWS.iter().find(|r| r.0 == key).map(|r| r.6)
}

pub fn builtin_def(key: &str) -> Option<&'static FunctionDef> {
    builtin().iter().find(|d| d.key == key)
}

/// A definition by key: the project's own first (they may refine built-in ones
/// under a new key), then the built-in ones.
pub fn get<'a>(prj: &'a Project, key: &str) -> Option<&'a FunctionDef> {
    prj.property_db.functions.iter().find(|d| d.key == key).or_else(|| builtin_def(key))
}

/// All definitions: built-in, then the project's own.
pub fn all(prj: &Project) -> impl Iterator<Item = &FunctionDef> {
    builtin().iter().chain(prj.property_db.functions.iter())
}

/// Built-in definition a library symbol stands for (a symbol of a national set the one of
/// the IEC symbol it is drawn like).
pub fn default_for_symbol(prj: &Project, sym: &str) -> &'static FunctionDef {
    let iec = symbols::iec_equivalent(sym).unwrap_or(sym);
    let by_list = ROWS.iter().position(|r| r.5.contains(&iec));
    let i = by_list.or_else(|| {
        let def = prj.symbol(sym)?;
        let key = match def.func {
            Func::Potential => "fn.potential",
            Func::Interruption => "fn.interruption",
            Func::Terminal => "fn.terminal",
            Func::Plug(_) => "fn.plug_pair",
            Func::Plc => match (def.analog_input(), def.digital_input()) {
                (Some(true), _) => "fn.plc_ai",
                (Some(false), _) => "fn.plc_ao",
                (None, Some(false)) => "fn.plc_do",
                (None, _) => "fn.plc_di",
            },
            _ => match crate::parts::kind_of_symbol(sym) {
                Some(kind) => return ROWS.iter().position(|r| r.3 == kind),
                None if def.category == symbols::Category::BlackBox => "fn.black_box",
                None => return None,
            },
        };
        ROWS.iter().position(|r| r.0 == key)
    });
    let generic = || builtin().iter().position(|d| d.key == "fn.generic").unwrap_or(0);
    &builtin()[i.unwrap_or_else(generic)]
}

/// The definition of a placed symbol: the one assigned to it, otherwise the
/// symbol's built-in one; of a further placement that of its function.
pub fn of_symbol<'a>(prj: &'a Project, s: &SymbolInst) -> Option<&'a FunctionDef> {
    let s = prj.function_of(s);
    if !s.function_def.is_empty() {
        if let Some(d) = get(prj, &s.function_def) {
            return Some(d);
        }
    }
    Some(default_for_symbol(prj, &s.sym))
}

/// The kind of function of a placed symbol, which says what the device is in calculations,
/// checks and reports: that of the definition assigned to it (to its function, for a further
/// placement), else that of its symbol; a generic definition says nothing about it.
pub fn kind_of(prj: &Project, s: &SymbolInst) -> Option<FnKind> {
    let key = &prj.function_of(s).function_def;
    let assigned = if key.is_empty() { None } else { get(prj, key).map(|d| if d.kind == FnKind::Disconnector3 { d.settled_kind(&prj.symbol_table()) } else { d.kind }).filter(|k| *k != FnKind::Generic) };
    assigned.or_else(|| crate::parts::kind_of_symbol(&s.sym))
}

/// Whether a placed symbol has a residual current release by its function definition: a
/// residual current device or a circuit breaker with one (RCBO, whose kind is that of the
/// circuit breaker: [`FunctionDef::residual_release`]).
pub fn residual_release(prj: &Project, s: &SymbolInst) -> bool {
    match kind_of(prj, s) {
        Some(FnKind::ResidualCurrent) => true,
        Some(k) if may_release_residual(k) => {
            match of_symbol(prj, s).filter(|d| d.kind != FnKind::Generic) {
                Some(d) => releases_residual(prj, d, &s.sym),
                None => default_for_symbol(prj, &s.sym).residual_release == Some(true),
            }
        }
        _ => false,
    }
}

/// Whether a circuit breaker of the definition has a residual current release (RCBO): as set
/// on it, else as the built-in definition of its symbol has it (`sym`, the placed one, for a
/// definition without a symbol).
pub fn releases_residual(prj: &Project, d: &FunctionDef, sym: &str) -> bool {
    match d.residual_release {
        _ if d.builtin => d.residual_release == Some(true),
        Some(own) => own,
        None => default_for_symbol(prj, if d.symbol.is_empty() { sym } else { &d.symbol }).residual_release == Some(true),
    }
}

/// Whether a definition of the kind can have a residual current release of its own: a circuit
/// breaker ([`FunctionDef::residual_release`]).
pub fn may_release_residual(kind: FnKind) -> bool {
    matches!(kind, FnKind::Breaker1 | FnKind::Breaker2 | FnKind::Breaker3 | FnKind::Breaker4)
}

/// Definitions a symbol can take: those for the same kind of function (built-in
/// ones of its symbol family and the project's ones with the same kind or symbol).
/// A symbol of no known kind (a user symbol, a copy of a built-in one) can take every
/// definition of a device function, a contact symbol every contact: the one picked
/// says what it does, in the simulation too.
/// A further placement takes those of its function, which holds the definition.
pub fn fitting<'a>(prj: &'a Project, s: &SymbolInst) -> Vec<&'a FunctionDef> {
    let s = prj.function_of(s);
    let own = default_for_symbol(prj, &s.sym);
    let func = if own.key == "fn.generic" { prj.symbol(&s.sym).map(|def| def.func) } else { None };
    let open = |d: &FunctionDef| match func {
        Some(Func::Main { .. } | Func::Auxiliary) => of_device(d),
        Some(Func::Aux(_)) => of_contact(d),
        _ => false,
    };
    all(prj).filter(|d| d.key == own.key || d.symbol == s.library_key() || (d.kind == own.kind && (d.kind != FnKind::Generic || !d.builtin)) || open(d)).collect()
}

/// A definition of a device function, not of a terminal, plug pin, PLC connection
/// point or potential (they follow from the kind of the symbol). Project definitions
/// may be filed under any category, so the kind is checked too.
fn of_device(d: &FunctionDef) -> bool {
    !matches!(d.category, FnCategory::Terminals | FnCategory::Plugs | FnCategory::Potentials)
        && !matches!(d.kind, FnKind::Terminal | FnKind::PlugPin | FnKind::PlcInput | FnKind::PlcOutput | FnKind::PlcAnalogInput | FnKind::PlcAnalogOutput)
}

/// A definition of a contact: by its category or, for a project one filed elsewhere, its kind.
fn of_contact(d: &FunctionDef) -> bool {
    d.category == FnCategory::Contacts
        || matches!(d.kind, FnKind::MainContact | FnKind::No | FnKind::Nc | FnKind::Changeover | FnKind::NoOnDelay | FnKind::NcOnDelay | FnKind::NoOffDelay | FnKind::NcOffDelay)
}

/// Adds or replaces a project definition.
pub fn define(prj: &mut Project, mut d: FunctionDef) -> Result<(), String> {
    if d.key.trim().is_empty() || d.name.trim().is_empty() {
        return Err(tr("The function definition needs a key and a name").into());
    }
    if builtin_def(&d.key).is_some() {
        return Err(tr_fmt!("{} is a built-in function definition", d.key));
    }
    if !d.symbol.is_empty() && prj.symbol(&d.symbol).is_none() {
        return Err(tr_fmt!("Unknown symbol {}", d.symbol));
    }
    d.settle_kind(&prj.symbol_table());
    // Pairs that no longer fit stay as written, marked where shown; the command refuses an
    // edit that sets or moves them (`define_function`).
    if let Ok(t) = refit_through(&d, &through_points(prj, &d)) {
        d.through = t;
    }
    let old = prj.property_db.functions.iter().find(|x| x.key == d.key).map(|x| &x.defaults);
    for k in d.defaults.keys() {
        let Some(pd) = crate::properties::valid_key(prj, k) else {
            return Err(tr_fmt!("Unknown property: {}", k));
        };
        // A default kept as it is is no change: locking its property, narrowing its levels or
        // bounds given later do not keep the rest of the definition from being changed.
        if old.and_then(|o| o.get(k)).is_some_and(|o| o.trim() == d.defaults[k].trim()) {
            continue;
        }
        if !d.defaults[k].trim().is_empty() && !pd.allows(crate::properties::OverrideLevel::Function) {
            return Err(tr_fmt!("{} cannot be changed for a function definition", pd.title()));
        }
        if !d.defaults[k].trim().is_empty() && pd.locked() {
            return Err(tr_fmt!("{} is locked and cannot be changed", pd.title()));
        }
        // Defaults are stored like values (a quantity in SI).
        pd.check_limits(d.defaults[k].trim())?;
    }
    let d = FunctionDef { builtin: false, ..d };
    match prj.property_db.functions.iter_mut().find(|x| x.key == d.key) {
        Some(x) => *x = d,
        None => prj.property_db.functions.push(d),
    }
    Ok(())
}

/// A new project definition derived from another one, with a free key.
pub fn derive(prj: &Project, from: &FunctionDef) -> FunctionDef {
    let base = format!("user.{}", from.key.trim_start_matches("fn.").trim_start_matches("user."));
    let mut key = base.clone();
    let mut n = 1;
    while get(prj, &key).is_some() {
        n += 1;
        key = format!("{base}_{n}");
    }
    // The item number stays with `from`: two definitions never have the same one.
    FunctionDef { key, name: from.title(), builtin: false, number: String::new(), ..from.clone() }
}

/// Removes a project definition; symbols using it go back to their default one.
/// Returns the number of symbols changed.
pub fn remove(prj: &mut Project, key: &str) -> usize {
    prj.property_db.functions.retain(|d| d.key != key);
    let mut n = 0;
    for s in prj.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).filter(|s| s.function_def == key) {
        s.function_def.clear();
        n += 1;
    }
    n
}

/// Assigns a definition to a placed symbol: pin designations and placement scheme
/// are taken over when the definition has them. The symbol's built-in definition
/// is stored as "none". At a further placement the definition goes to its function and the
/// placement scheme to the placement.
pub fn assign(prj: &mut Project, symbol_id: u64, key: &str) -> Result<(), String> {
    let symbols = prj.symbol_table();
    let d = get(prj, key).ok_or_else(|| tr_fmt!("Unknown function definition: {}", key))?.clone();
    let (pi, si) = prj
        .pages
        .iter()
        .enumerate()
        .find_map(|(pi, pg)| pg.symbols.iter().position(|s| s.id == symbol_id).map(|si| (pi, si)))
        .ok_or_else(|| tr_fmt!("No symbol with id {}", symbol_id))?;
    let function = prj.editable_function(symbol_id)?;
    let (fp, fi) = prj.function_place(&prj.pages[pi].symbols[si]).and_then(|(page, f)| prj.pages[page].symbols.iter().position(|o| o.id == f.id).map(|i| (page, i))).unwrap_or((pi, si));
    let builtin_own = default_for_symbol(prj, &prj.pages[fp].symbols[fi].sym).key == d.key;
    let scheme = crate::props::scheme(prj, &d.scheme).map(|s| (s.clone(), crate::props::scheme_id(prj, s)));
    prj.pages[fp].symbols[fi].function_def = if builtin_own { String::new() } else { d.key.clone() };
    let s = &mut prj.pages[pi].symbols[si];
    let pins = d.pin_list();
    // The connection points of a further placement are those of its own symbol.
    if !pins.is_empty() && function == symbol_id {
        for (i, p) in pins.into_iter().enumerate().take(s.pins.len()) {
            s.pins[i] = p;
        }
    }
    if let Some((scheme, id)) = scheme {
        crate::props::apply_scheme(&symbols, s, &scheme, &id);
    }
    Ok(())
}

/// Number of placed symbols per definition key.
pub fn usage(prj: &Project) -> std::collections::BTreeMap<String, usize> {
    let mut out = std::collections::BTreeMap::new();
    for s in prj.pages.iter().flat_map(|pg| pg.symbols.iter()).filter(|s| !s.is_placement()) {
        if let Some(d) = of_symbol(prj, s) {
            *out.entry(d.key.clone()).or_insert(0) += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests;
