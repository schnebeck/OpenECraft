# Terminal strips, plugs, PLC and marking

Terminal strips with multi-level terminals and accessories, plugs, PLC cards with the exchange to PLC programming tools, and the markers for the workshop.

A new terminal joins the strip of the terminal placed or selected last with the next number; without one it starts a new strip with number 1 at the next free tag (`-X2` when `-X1` exists), named by the device tag format of the project.

With a **search direction** (Left, Right, Up or Down) a new terminal instead joins the strip of the nearest terminal in that direction from where it is placed, and a contact or other function without a tag of its own takes the tag of the nearest device with its letter; where none lies that way it starts a new strip or device, and while it hangs on the cursor it shows the tag it will take or `-X?`. The project sets it with the setting *Search direction of strip and tag adoption* (`set_setting search_direction Left`, also at the company, workstation or user level), a page overrides it with the property of the same name (`set_properties` with `page.search_direction`; empty: as the project). Without one, terminals and contacts join the strip or device placed last as before.

## Terminal strip editor

Terminal order (move up / down, sort; `move_terminal` puts a terminal before another, and a new terminal takes its place among its neighbours by designation), renumbering 1 … n,
**jumpers** (bridged terminals share their potential), spare terminals (in the terminal
diagram and the BOM);
every terminal has its part: PE terminals take the strip's part with the tech data
`Terminal type: PE`, all others its feed-through part (bill of materials, panel
length of the strip, connection points per terminal); **automatic accessories**
from the tech data of the terminal parts (`End bracket: …`, `End plate: …`,
`Jumper: …` with jumper parts `Poles: n`; an end bracket part in the strip's parts
list, product group `End bracket`, takes the place of the one of the tech data, wherever it stands in the list): an end bracket at both ends, an end
plate after the last terminal of each part, plug-in jumpers of the shortest
fitting length (cut if longer, teeth broken off at terminals in between) – in the
bill of materials, the terminal diagram, the panel layout (2D / 3D) and the check;
the terminal strip window shows the strip on the rail with its jumpers and has a
switch for the automatic accessories.
**Multi-level terminals**: a terminal on level 2 or higher sits on the block of the
terminal before it (one part per block, tech data `Levels: 2`); the terminal
diagram lists every level, the rail layout and the bill of materials count blocks,
and the check reports more levels than the part has. In the panel layout a terminal on an upper level is wired to the connection points of its block, also with a designation of its own. The level can also be set on the terminal symbol itself (`set_terminal` with `id`, the
symbol id from `get_strip`; a terminal number such as `3@2` in the terminals table, the
properties, the terminal strip window, `set_properties` or the label of `place_symbol` /
`update_symbol`; the field *Terminal level* of the properties; or the `level` field of
the symbol in the project file), so that terminals with the same designation on several
levels, as on drawings where every level of a block is called `3`, stay terminals of
their own: each is its own terminal in the netlist under its key (`3@2` for level 2), the
strip lists it on the block of its designation (one designation, one block; a block
drawn only on its upper levels lists only those), and the references (connection list,
terminal connection diagram, terminal diagram, KiCad netlist, search, terminals table)
call the upper ones `-X1:3@2`. Only `@1` to `@9` right after a designation is a level, `@1` taking a level of the
symbol's own back to 1; a label such as `1@0` stays as it is, and a bare number is the label, as it always
was. The terminals table, `set_properties` and the properties show the key, and what is
written there is the key: a bare number for a terminal with a level of its own takes it
back to level 1. The designation of a terminal (its label, *Designation*, the label of
`update_symbol`, the terminal column of the terminal strip window) keeps a level of its
own, checked as a key is. In the terminal strip window and the properties a terminal
number with `@` is taken with Enter or when the field is left (Escape gives it up), and
the level field hands its level over when dragging stops or the field is left. A
designation takes its levels either from the strip or from its symbols; a change that
would mix them, or a change of level that would give two symbols one key, is refused
with the reason, and only terminals on schematic pages have levels. The check reports a
designation with levels from both places, a block with two terminals on one level and a
level in the project file that is not 1 to 9 (it counts as no level, as 0 does; one that is
no whole number up to 255 is left out when the project is saved). A jumper is a
chain of links between terminals: it bridges exactly the terminals it links, also on one
level across blocks, and stays on them when they get another designation, level or place;
deleting a terminal in the middle of a jumper joins its neighbours. In the terminal strip window and the field *Terminal level* a terminal whose
designation another terminal of the schematic has too gets the new level on its own
symbol, so that terminals placed as `3`, `3`, `3` become the levels of one block one
by one (a further placement of a terminal is the same terminal); a designation with
levels on its symbols gets it on the symbol of the row, any other by the strip, as
before. A designation that has its level from the strip keeps it there: level 1 takes
it back first. Renumbering and copying a block keep its levels under one number, and the
revision list names a changed level. A strip placed whole in the panel layout takes the
length of its blocks after a change of level (`set_terminal`, `set_properties`, `place_symbol`,
`update_symbol`, the terminal strip window, the properties, the terminals table) and after `set_strip` with `order` or `spares`,
`renumber_strip`, a new designation, the number of spare terminals and the moving, sorting and renumbering of the terminal strip window
(accessories leave it as it is). In
the panel layout the upper levels land on the connection points of their block (parts
have no points per level), and a wire between two levels of one designation is treated
like one between two terminals of the strip. **Jumper kinds**: plug-in
jumpers (tech data `Jumper`), saddle jumpers (`Saddle jumper`) and wire jumpers (any
level, no part); plug-in and saddle jumpers must stay on one level. **No wires where a jumper is**: terminals on a jumper (other than a wire jumper), on
a busbar or on the mounting rail are connected already, so a line drawn between two of them is
listed in the connection list as that jumper and not wired, cut or marked, and a chain of devices
takes no second wire to them; a cable core stays a core. A wire between two terminals of one strip (a wire jumper, or a line without a jumper) is wired: it is in the wiring checklist with its length, as a link of the strip that is not laid through the ducts. Commands:
`list_strips`, `add_strip`, `add_spare_terminal`, `get_strip`, `set_terminal`, `set_jumper_kind`, `set_strip`,
`move_terminal`, `renumber_strip`, `renumber_jumpers`.

**Terminal diagram: wiring, busbars, colours.** Beside every device of its potential the
terminal diagram names the devices wired directly to each side with cable and core
(*External wired*, *Internal wired*), the conductor (*Conductor kind*: `L1`, `L2`, `L3`,
`N`, `PE`) and the kind of its jumper (*Jumper kind*, as a code: `plug_in`, `saddle`, `wire`, `busbar`, `rail`). The graphic reads these columns; the table form leaves them out unless the report form names them; a terminal wired from a circuit breaker
gets the outer conductor of its pole, and every N of a residual current device keeps
its own potential name (`N.FI1`). The devices named are links to their page, in the blue
of cross references. By default only the devices wired directly are named: in the page
properties *Only the devices wired directly* switched off names all devices of the
potential, *Jumper numbers* switched off hides the numbers of the jumpers, and with
the graphical form *Conductors in the colours of IEC 60445* draws L1 brown, L2 black,
L3 grey, N blue and PE green and yellow; without, everything is black as printed and
loses nothing, as the conductor is written at every terminal. The jumpers lie on the
terminal boxes, every kind by its shape (busbar and mounting rail a thick bar, plug-in
jumper a bar, saddle jumper a double bar, wire jumper dashed), with a legend.
**Busbars**: the jumper kind *Busbar bridge* (`set_jumper_kind kind=busbar`) is the bar
N or PE terminals of a distribution board sit on – one level, PE terminals allowed, no
jumper part; an interrupted N busbar is one busbar per section. A busbar touches every
terminal it lies on: one passing a terminal that is not on it is reported by the check of
the strips; the bill of materials counts its length in metres (tech data `Busbar` of the
terminal part: the busbar part, the widths of the terminals its length). Jumper
numbers are not stored: the chains are numbered 1 … n in strip order by themselves, so
*Renumber jumpers 1 … n* in the strip window (`renumber_jumpers`) changes nothing. **PE over the mounting
rail** (strip window, `set_strip pe_rail=true`): the PE terminals of the strip contact
the mounting rail and are connected with each other and with those of the other such
strips of the same board (the cabinet they are placed in, else their tags without the
last product aspect: `=HV+HWR-XPE`, `=HV+HWR-X1`: board `=HV+HWR`); the diagram
names them *mounting rail*. The check *Wires at terminal clamps* gives a hint when more
than one wire ends at one clamp of a terminal whose part tells nothing about its clamps
(a terminal with more connection points, a jumper or a twin ferrule is wanted). The
symbol *Terminal with four connection points* has two clamps on each side: one wire at
each, the terminal diagram names both wires of a side.

**Same wire number on both sides** (strip window, `set_strip same_number=true`): the
terminals of the strip are feed-through terminals for the wire numbers. When the
connections are numbered, the wires on both sides of a terminal get one number, that of the
first of them; a number set by hand on one side is taken by the others. With *One number
per wire (between two connection points)* a side looped on to another wire keeps its own
numbers. The check *Cables and wire numbers* warns when the sides carry different numbers,
e.g. after the option was switched on and before the connections are numbered again.

**Connection point designations** of a terminal (e.g. `a` / `b`, `a` … `d` on the
terminal with four connection points) are entered in *Properties › Connection points*
and drawn at the ends of its leads, placed like those of other symbols; the reports and
lists name a connection point with a designation after the terminal number (`-X1:3:a`),
one without as before (`-X1:3`) (#796).

## Plugs

**Plugs** (*Devices › Plugs…*, symbol group *Plugs*): pin and socket (mated pair, two
connection points), male pin and female socket (one each); tag = plug (`-X10`),
designation = pin. Male and female pins of the same designation are mated: the
potential passes through, the two sides are separate connections (wire numbers,
cables). A plug can be coupled to a counterpart plug with another tag (`couple_plugs`, `uncouple_plugs`; `get_plug` names the
counterpart): their pins of the same designation mate in the same way, and the check reports a counterpart that is no
plug, is gone or is not coupled back. Pins are numbered per plug when placed; the plug window and the *plug
diagram* report list the pins in plug order (`move_plug_pin`, `sort_plug_pins`; a new pin takes its place by designation) with the socket side, the pin side and
the potential; parts with `Plug pin` functions give the pin count (unused pins are
listed as spare). The check reports pins placed twice and more pins than the plug
parts have; the KBL export names the housing part of plug connectors with all
cavities of the part.

## Connector pin-outs and flat cables

**Pin-out** (plug window, export *Connector pin-outs (SVG)* `pinouts`, command
`get_pinout`): the mating faces of the pin side (male) and the socket side (female, the
mirror image) with every pin of the plug's part at its place, filled with the colour of
the wire or cable core at the pin (spares empty), the coding key and a pin table with
potential, targets and cable cores; hovering a pin shows its details, a click shows
its symbol. The face comes from the technical data of the connector part:
`Pin layout: circle 4` (pins on a circle, pin 1 right of the key at the top, counting
counter-clockwise on the male face as in IEC 61076-2-101), `circle 7+1` (centre pins
last), `circle 9+3` / `circle 11+5+1` (an inner ring, then the centre), `row 8`,
`zigzag 10` (two rows, odd pins above even pins: IDC), `grid 2x5` (numbered row by
row), `cols 20x2` (numbered column by column), `dsub 9`, each optionally `+PE`; for any
other face the pin centres in mm: `points -3.5,2 3.5,2 0,-2` (rectangular face) or
`round 0,9 -8,-3 8,-3` (circular face with key). `Pitch`, `Coding` and `Gender` (`male`,
`female`, `hermaphroditic`) complete it. Numbered pins of a smaller part sit at their
number (M8 3-pin: 1, 3, 4); plugs without a layout are shown in a row.

The catalog has, each male and female:

| Family | Parts |
| --- | --- |
| Sensor / actuator | M5, M8 (3 – 8 pins), M12 A, B (PROFIBUS), D, X (10 Gbit/s Ethernet) and the power codings S, K, T, L, 7/8" (3 – 6 pins) |
| Circular | M16 after IEC 61076-2-106 (3 – 24 pins), M23 signal (12, 17, 19 pins), M23 and M40 servo motor power connectors, GX12 / GX16 / GX20 aviation connectors |
| Valves | DIN EN 175301-803 forms A, B and C, 2 + PE and 3 + PE |
| Rectangular | heavy duty inserts of the A, D, E and Q series with PE, D-sub 9 – 37, DIN 41612 type C (32, 64, 96), PLC front connectors (20, 40) |
| Board | IDC sockets and box headers 10 – 64, single row 2.5 mm, dual row 3.0 and 4.2 mm, pluggable terminal blocks 3.5 / 5.08 / 7.62 mm |
| Data | RJ11, RJ12, RJ45, BNC |
| Mobile machines | sealed DT type (2 – 12 pins) and 1.5 mm system (1 – 6 pins) |
| Power | CEE IEC 60309 16 / 32 / 63 A with 3, 4 and 5 poles, appliance couplers IEC 60320 C5 – C20, Schuko, BS 1363, NEMA 5-15, L14-30, L21-30, installation plug connectors (3 – 5 poles), PV connectors, battery connectors (hermaphroditic, 50 – 175 A), safety banana connectors, thermocouple connectors |

**Flat cables** (`Cable form: Flat` in the cable part: ribbon cables 10 – 64 cores with
pitch 1.27 mm, flat cables for festoon systems): `connect_flat_cable` makes the wires at
one side of a plug cores of the cable, pin n taking core n. Ribbon cables (flat cables
with a `Pitch`) show grey cores with core 1 red on the faces. The check *Connector
pin-outs and flat cables* reports pins the plug's part does not have, cores of a flat
cable on an IDC connector (`Termination: IDC`) that land on another pin and flat cables
with another core count than the IDC connector has pins.

## Strip and plug navigator

**Strip and plug navigator** (navigator tab *Strips / plugs*): the terminal strips with
their terminals in rail order (levels of multi-level blocks) and spares, the plugs with
their pins and targets and the unused pins of the plug parts; a click shows a placed
one, spares and unused pins are dragged into the page. The button beside *Terminal
strips* (or **New terminal strip…** in Devices › Terminals and in the strip list of the
terminal strip window) makes a strip without terminals; **Add a spare terminal** in the
menu of a strip adds one at its end, ready to be dragged into the page.

## PLC navigator

**PLC navigator** (navigator tab *PLC*): the cards with their channels in address
order, placed ones with function text and connected devices (a click shows the
symbol), free channels of cards with a device description to drag into the page.

## PLC overview

Select the imported card once under **Insert center → Devices**, then click the sheet for each successive channel. For an EL1008, clicks one through eight share a card tag. Click nine starts channel 1 on another card. Escape ends placement. Expand **Representations** when a particular wiring variant is required.

A loose EMA with recognized channel definitions has one entry under **Symbols** and uses the same placement sequence. Import its article XML for a catalog part, BOM assignment and cabinet dimensions.

Beckhoff analog macros with one identifiable signal and its companion terminals produce one PLC point. On the EL3174, voltage input `U1` uses terminal 1 for the signal and terminal 9 for its reference. Both terminals can be wired separately. Current-mode representations are alternatives for the same four channels. Use the Insert center to select a particular representation. The PLC overview reports the signal terminal, and readdressing the card leaves analog channel labels intact. TwinCAT variable declarations preserve the supplied data type. Channels without a declared data type remain available on the sheet and in the overview.

For Beckhoff EL1008 and EL2008, import the article XML with the matching EMA beside it. Place a part on the schematic to use its next available channel, or choose a particular multi-line channel in the Insert center. Channels from the same macro family share a card tag. Once all eight are placed, the next default drop starts another card. The PLC navigator lists the remaining channels after the first placement. The PLC overview edits addresses and function texts. Readdressing uses the imported channel order even when points are placed out of order. For example, channel 2 uses physical terminal 5 and bit 1. Set a different start byte for another card in the same address space. The EK1100 coupler retains its supply and bus connections.

All inputs / outputs per card with connected devices, editable
addresses and function texts, card start byte / rack / slot, readdressing (of the
digital points; analog ones keep their word addresses), **symbol
table export / import** (CSV: name, data type, address, comment) for PLC programming
tools, the tag table of **Siemens TIA Portal** (Excel sheet *PLC Tags*), the tag
import of **Rockwell Studio 5000** (aliases of the module channels), the symbol table
of **Siemens STEP 7 classic** (SDF), a global variable list for **Beckhoff TwinCAT 3**
(TcGVL, `AT %I*` / `AT %Q*`), variables for **Schneider Control Expert** (XSY, `EBOOL`
with topological addresses), variables for **Phoenix Contact PLCnext Engineer**
(PLCopen XML, `%IX` / `%QX`), device comments for **Mitsubishi GX Works** (CSV, `X` / `Y`
in octal) and IEC 61131-3 global variables (CODESYS); addresses
used on several cards are reported. Each export writes the tag names in the characters and
length its tool accepts (`ä` as `ae`, a space as `_`; at most 24 characters for STEP 7, 32 for
Control Expert, 40 for Studio 5000, 128 for TIA Portal), keeps them unique and lists every
symbolic name it changed after the export. The TwinCAT 3 list was tested with TwinCAT 3.1.4024:
*Add › Existing Item* takes it unchanged, and since it is `qualified_only` the program names
its variables with the list's name, `GVL_IO.Start`. The simulation can run with TwinCAT
itself ([An external PLC](simulation.md#an-external-plc)).

## Marking

**Marking** (*Connections › Marking…*: wire marker text, material per kind with piece
counts and export; *File › Export › Export marking (CSV)…*, report *Marking*): device markers (legend
plates for door devices; the enclosure's location left out of the tag), terminal markers
in rail order with the strip marker, wire markers (wire number on both ends, or
destination marking: each end shows the other end), cable markers; grouped by
marker material in the order of application, as CSV for marking software (UTF-8,
`;`, header `Material;Category;Text;Count;Enclosure;Group`); the material is in the
bill of materials. Texts and materials are project settings (`marking`).
**Labeling schemes** choose the markers, the columns and their order, the separator,
header and one row per printed label, for CSV / text and Excel export; built-in
import tables for Phoenix Contact CLIP PROJECT, Weidmüller M-Print PRO, Brady,
Murrplastik and Partex (starting points – copy and adjust to the program version),
own schemes are stored in the project (commands `marking_schemes`,
`set_marking_scheme`, `move_marking_column`, exporters `marking` / `marking_xlsx` with
`scheme`).
