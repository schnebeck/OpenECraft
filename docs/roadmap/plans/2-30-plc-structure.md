# Plan 2.30: PLC and bus structure

Roadmap item [2.30](../phase-2-object-model.md#2-30) (M, needs [2.19](../phase-2-object-model.md#2-19)): racks, cards,
channels, points, ports, networks, addresses. Design:
[domain-model.md](../../architecture/domain-model.md#plc-structure) ("PLC structure", AG-12). Issue #1200. Cited code
is `master` at `5708208d1`. EPLAN rows (`E-10-…`) are those of
[10-plc-bus.md](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/10-plc-bus.md).

Written by lane B.

## Done-when

A rack with cards, channels and addresses is stored, and an address conflict is reported by a check.

## What exists today

- **Cards are devices by ID.** `Project::plc_cards` is a `ByDevice<PlcCard>` table: start byte, output byte, `rack`
  and `slot` as text, `station` by name, `device` (a device description id).
- **Channels and points are drawn.** A PLC point is a placed symbol (`Func::Plc`) of the card's tag, or one channel of
  a complete module symbol (`PlcChannel`, `PlcChannelDef`, `plc::channels`). Its address is text on the symbol, or
  derived from the card's start byte by the station's `Scheme` (`card_address`, `card_word_address`). The symbolic
  address is the value `plc.symbolic` or the channel's `symbol`.
- **The hardware configuration** (`Project::plc`, `model::plc_hw::Hardware`) holds stations (controller, remote I/O,
  drive, HMI) with their address scheme, bus systems (kind, subnet) and port connections, all keyed by **name**:
  a station names its bus system and controller, a card its station, a connection its bus system and two
  `station:port` ends. A rack is the number in `PlcCard::rack`; there is no rack row.
- **Checks.** `plc_hardware` (`plc_hw::problems`) reports station names used twice, missing bus systems and stations,
  a slot of a rack used twice, more channels used than the module has, overlapping address ranges of the cards of one
  address space (a controller with its remote I/O), bus addresses used twice and port and cable faults.
  `terminal_strips_and_plc` reports points with the same address (`plc::duplicate_addresses`).
- **Commands** of the plugin `plc`: `get_plc_points`, `get_plc_hardware`, `set_station`, `remove_station`,
  `set_plc_card`, `set_bus_system`, `connect_ports`, `disconnect_port`, `create_bus_cables`, `configure_plc_hardware`,
  `import_automationml`, `set_plc_channel`. The editor's PLC pane (`openecraft/src/app/plc_ui.rs`) edits the same
  tables through `plc_step`.

So the done-when is met in name-keyed form. What is missing is identity: renaming a station or a bus system has to
rewrite every reference (`HardwareExt::rename_station`), and a bus system cannot be renamed at all. The user decided
on 2026-12-18 that every reference is stored by hidden ID and names are only shown. The PRs below move the structure
to IDs one table at a time, then add the rows AG-12 has that the code lacks.

## Design decisions

1. **Hidden IDs are object IDs** (`Project::new_id`), as devices and pages have. ID 0 means none.
2. **Commands keep names at their interface.** `set_station`'s `network`, `connect_ports`' `station:port` and the
   editor's choices take and show names; the command looks the ID up. The JSON of `get_plc_hardware` shows names.
3. **Older files are upgraded on load** (`Project::normalize`): a name is resolved to the ID of the row of that name
   and then dropped. A name that resolves to nothing stays in its old field, so the check still reports it as
   missing, and nothing is lost. Baselines resolve to the IDs of the current project by name, so that a comparison
   does not see a change.
4. **Racks are rows of a station**, not devices of their own: a rack has no tag in EPLAN either (E-10-004). AG-12's
   `racks` table becomes `Station::racks` with ID, number, slot count and part.

## Pull requests

### PR 1: Bus systems by ID (S)

- `BusSystem::id`; `Station::bus` and `BusConnection::bus` hold it. The old `network` name is read into
  `network_name` and resolved on load (decision 3), also in baselines.
- `Hardware::bus(id)`, `Hardware::bus_name(id)`; `remove_network`, `connect`, `configure`, `problems`, the AutomationML
  import and export, paste and macro transfer (`transfer.rs`, which brings a missing bus system along under a new ID)
  and the editor's PLC pane work on the ID.
- `set_bus_system` gets `new_name`: a rename changes only the name.
- Done when: an old file's stations and connections keep their bus system after opening, save and reload; a renamed
  bus system keeps its stations and connections; a name without a bus system is still reported by `plc_hardware`.

### PR 2: Stations by ID (M)

- `Station::id`; `PlcCard::station`, `Station::controller` and `PortRef::station` hold it, with the same upgrade.
  `HardwareExt::rename_station` goes: a rename changes the name only.
- Paste (`ops.rs` clips with `plc_stations`), macros and `transfer.rs` map station IDs as they map bus IDs in PR 1.
- Done when: an old file keeps its cards, remote I/O and connections on their stations after save and reload, and a
  renamed station keeps them without rewriting any other row.
- Built: the ID fields are `station_id` and `controller_id` in the file, the old names `station_name` and
  `controller_name` (`Project::upgrade_plc_ids`). A copied or compared card and station go by name
  (`Hardware::card_named`, `named`, `by_name`) and take the IDs of the project they go to. The file format is raised to
  2026.12.21, which 0.1.7 refuses: it would read the cards as unassigned.

### PR 3: Racks as rows (M)

- `Station::racks: Vec<Rack { id, number, slots, part }>`; `PlcCard::rack` holds the rack's ID. The upgrade makes a
  rack per number used by the cards of a station. `set_rack` and `remove_rack` commands; `set_plc_card` takes the rack
  number of its station. The editor's PLC pane shows racks under their station.
- Checks: a card on a rack that does not exist, a slot beyond the rack's slot count.
- Done when (the item's): a rack with cards, channels and addresses is stored and reloaded, and an address conflict
  of two of its cards is reported by `plc_hardware`; a test runs it through the commands.
- Built: `PlcCard::rack` is `rack_id` in the file, the old number `rack` (`rack_number`), which a card without station
  keeps. `Project::settle_racks` gives racks IDs and puts cards on the rack of their number, making it; normalize,
  `set_plc_card`, `set_rack`, the automatic configuration, AutomationML, paste, page copies and take-over run it.
  Clips, copies and comparisons name racks by number (`card_named`, `named`). Rack numbers are text, as the cards
  held them. No format change: 2026.12.21 is still unreleased.

### PR 4: Address areas and symbolic addresses (M)

- The start bytes of a card become address areas (`space`: input, output; `start`; `size` in bits), derived from the
  description where the card has none. `allocate_addresses` of AG-12 is roadmap 2.31; this PR stores the areas and
  checks them.
- Check: a symbolic address used twice in one address space (E-10-036).
- Done when: two cards with overlapping output areas and two points with one symbolic address are reported, each by a
  test.
- Built: `PlcCard::areas` (`AddressArea`: `space`, `start` byte, `size` in bits), empty unless stored; `plc_hw::modules`
  derives them from the start bytes and the description otherwise. Stored areas set the start bytes
  (`PlcCard::set_areas`) and move with them (`follow_starts`: `set_plc_card`, `plc::set_card`, the automatic
  configuration). `plc_hardware` compares the areas of an address space by bit. `terminal_strips_and_plc` reports a
  symbolic address used twice in an address space, without regard to case (`plc::duplicate_symbols`). `set_plc_card`
  takes `areas` (`I0:16, Q4:8`); `get_plc_hardware` shows them. The editor's PLC pane does not show areas yet.

### PR 5: Bus ports on any device (M)

- `ports` rows (`device_id`, bus kind, designation, sort key) for devices that are not stations: drives, valve
  terminals, converters (E-10-141). A connection end is a port by ID.
- Done when: a drive without station joins a PROFINET bus through its port, is shown in `get_plc_hardware` and is
  checked like a station.

## Order and parallelism

PR 1 and PR 2 change the same structs and go in that order. PR 3 needs PR 2. PR 4 and PR 5 need PR 2 only and may go
in parallel with PR 3. F10.1 to F10.10 (phase 4) build on the rows of PR 3 to PR 5.

## Risks

- The AutomationML round trip (`openecraft-aml`) matches stations and bus systems by name; it keeps doing so and maps
  to IDs on import, so a reimport changes no ID.
- Shared projects merge `plc` as a whole (`storage.rs`, `Rule::Whole`); IDs do not change that.
