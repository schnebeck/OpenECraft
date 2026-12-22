# Symbols and libraries

The built-in symbol libraries (IEC, NFPA / JIC, GB, GOST, JIS, CH, fluid power, P&ID, single-line) and the symbol editor for own symbols.

## IEC 60617 symbol library

**IEC 60617 symbol library** (~330 symbols): relay coils (AC, latching, polarized,
timers, time switches, counters, over- / undervoltage relays), NO/NC/changeover contacts
(early / late, passing, on- / off-delay), push / pull / key / foot / selector switches
with spring return or latching and position diagrams, emergency stops with turn / pull /
key reset, cam / roller / pressure / flow / level / bimetal switches, inductive,
capacitive, magnetic and photoelectric sensors, fuses (LV HBC), fuse switches and
disconnectors, disconnectors and switch-disconnectors, circuit breakers, RCDs, motor
protection switches, overload relays, AC / DC / EC motors and fans, signal lamps,
luminaires (L, N, PE), beacons, sirens, indicating, recording and integrating meters, current transformers,
1- and 3-phase transformers (vector groups) and autotransformers, rectifiers and
converters, terminals, PLC inputs/outputs, potentials, interruption points, and
electronics: resistors, capacitors (also polarized), diodes, Zener and photodiodes, LEDs,
NPN / PNP transistors, N-channel MOSFET, thyristor, triac, NTC thermistor,
photoresistor, optocoupler and bridge rectifier.

## Installation plan symbols

**Installation plan symbols** (IEC 60617-11): 1-pole, two-way, intermediate, series and
blind switches, dimmer, push button, lighting outlet, wall light, recessed light,
spotlight, fluorescent and emergency luminaires, socket outlets with PE (single, double,
triple, with switch, splash-proof, CEE three-phase), junction box, device connection
outlet, data and antenna outlets, heating element, room thermostat, motor, fan, door
intercom, bell, smoke alarm, motion detector, window or door contact and distribution
board, each with one connection point for the cable at the top. Installation plan pages
draw a device with the plan symbol of its part (*Plan symbol* in the part's mounting
data, command `set_plan_symbol`, list `plan_symbols`), or the one of its kind.

## Symbol editor and libraries

Besides the IEC symbols there are NFPA / JIC
symbols (40: coils, timer coils, contacts, timed closing and opening contacts, overload
contacts, main contacts, push buttons, emergency stop, selector, foot, limit, float,
pressure, temperature, flow and proximity switches as NO and NC, breakers, disconnects,
fuses, pilot lights, horns, solenoids, control transformers, motors, resistors with the
zigzag and capacitors with the curved plate), fluid power symbols (ISO 1219: pumps, compressor, hydraulic motor, single and
double acting cylinders, 3/2, 4/2 and 5/2 valves, non-return, relief, ball and flow
control valves, pressure regulator, service unit, filter, accumulator, cooler,
gauge, tank, silencer), single-line / overview symbols (cross references to the device, not part of
the netlist) and black boxes / PLC boxes. National sets for China (GB), Russia and
the CIS (GOST) and Japan (JIS) carry the device letters of GB/T 7159 (`KM`, `KA`,
`QF`, `SB`, `HL` …), GOST 2.710 (`KM`, `KK`, `QF`, `SB`, `HL` …) and JIS C 0401
(`MC`, `MCCB`, `PBS`, `PL`, `THR` …), so placed devices are numbered `-KM1`,
`-MCCB1`; they are drawn like the IEC symbols, which GB/T 4728 and JIS C 0617 adopt
(the ESKD proportions of the GOST drawings are not reproduced). The Swiss set (CH)
draws the terminal, the PE and N terminals and the terminal with four connection points
with a square outline instead of the circle; they keep the letter `X` and work like the
IEC terminals in strips, numbering and reports. Own symbols are drawn in the symbol editor
(lines, rectangles, circles, texts, tag / label fields, connection points on the 4 mm
grid, function such as main function, contact, terminal, PLC point), or copied from a
built-in symbol; they are stored in the project and exchanged as library files.

The project's list of standards decides how the shipped symbols are drawn (command
`set_standards`, also for symbols alone with `--kind symbol`): with `ch` in front every
terminal is drawn square, with `nfpa` the coils, contacts, push buttons, switches,
breakers, fuses, lamps, valves, resistors and capacitors take their NFPA drawings. The placed symbols stay as
they are, and their connection points do not move. A symbol the list does not draw is
drawn as IEC draws it, and the check *Items from standards further down the list* names
it; `pin_library_item --kind symbol` keeps one symbol in another standard. GB, GOST and
JIS draw like IEC; their device letters are the letter-code schemes GB/T 7159, GOST 2.710
and JIS C 0401. The Insert center no longer offers the old keys of the national sets and
of the NFPA symbols with an IEC twin (`gb_coil_km`, `ch_term`, `nfpa_no`): pages that
place them draw as before, and `adopt_standard_keys` rewrites them to the IEC keys and
puts their standard first, as long as the project uses one set only and nothing would be
drawn otherwise.

**US conventions** are off in a new project, which is metric. *File › New › New project
from template* has the option *US: inches, NFPA symbols and ladder rungs* (command
`adopt_us_conventions`): lengths, coordinates and new dimensions are given in inches
(project property *Units of measurement*), the NFPA symbols come before the other
standards and the pages without a frame of their own take the frame *Tabloid ladder
(NFPA)* (11 x 17 in). Its rows are rungs numbered after the page, down the left ladder
and then the right one: page 20 has the rungs 2001 to 2030 and 2031 to 2060, and cross
references and device numbers by position name the rung. In the plot frame editor,
*Ladder rungs* turns any frame into one, with the first rung (0 or 1) and whether the
numbers start with the page.

**Edit symbol** in the right-click menu of a placed symbol, or *Master data › Symbols* for
the selected one, opens the symbol editor on its definition: a change there shows on every placement of the symbol in the project.
A built-in symbol is changed on a copy: **Copy symbol into project and edit** in the right-click menu copies it into the
symbols of the project, draws the selected symbols with the copy and opens it in the symbol editor
(`copy_symbol_to_project`); they keep the function definition of the built-in symbol, so that checks, reports and
the simulation treat them as before. For all placements at once, the symbol editor lists the built-in symbols the
pages use: **Copy into project and edit all N placements** draws every one of them with one copy, one undo step
(`copy_symbol_for_all`); placements on released pages and on pages another user holds stay as they are.
**From image…** makes a symbol of a picture (PNG, JPEG) or an SVG drawing, named after
the file: a picture becomes an image 40 mm wide at its aspect ratio, an SVG drawing its
lines, shapes and texts; the top left corner is the insertion point, and the connection
points are then set on it. The command `create_symbol_from_image` does the same with a
size of its own and named connection points (`pins` as `VIN:0,8;GND:40,8`, in mm from
the top left corner, y downwards, on the 4 mm grid, each with a name and a point of its
own); it answers with what the symbol still lacks. Filled shapes of a drawing stay
filled only when they are black or nearly so; lighter ones become outlines. A picture
file may hold up to 4 MiB.
A selected element shows **grips** like the shapes of a page: the corners and edge
middles of rectangles, the corners of images (the aspect ratio is kept), the ends and
corner points of lines and polylines, four points on a circle for its radius. Its round
**turning handle** turns it in steps of 15° (1° with Alt held): graphics and images
about their middle, texts, fields and attribute blocks about their position. Width and
height of rectangles and images and the length of lines can be typed in its properties.
A **part picture** (tool *Part picture*, two corners of its area) holds the place of the
product picture of a part of the device, as a field holds that of a text: the picture of
its main part, of the part at a position of its parts list or of the part of the
function. The picture fills as much of the area as its aspect ratio allows, centred and
upright, so that one symbol shows any part on an overview, network or bus page; a part
without a picture shows the fallback image chosen for it, or nothing. It is drawn on the
page and in the PDF and SVG exports (a DXF export has its frame) and follows a new
picture of the part at once.
A placed symbol of the library (an own or an imported EPLAN symbol) can be drawn larger
or smaller: **Scale** in its properties (or `update_symbol` with `scale`, 0.1 to 10)
scales its graphics and connection points, while its texts keep their size, so that
imported symbols fit the drawing; the wires at its connection points follow.
A placed symbol can be **replaced** by another symbol of the library: **Replace symbol…**
in the right-click menu of the selected symbols, or the button beside the name in their
properties, opens a picker with a preview of every symbol that fits, those of the same
category first and, unless switched off, those with as many connection points; a
search with `*` and `?` narrows it, a double click or Enter replaces, all selected
symbols in one undo step (`update_symbol` with `symbol`, `list_symbol_replacements`
lists the symbols that fit). Its device tag,
designation (PLC address, terminal number), function text, connection point
designations, placed properties and parts stay, and the wires at its connection points
follow those of the new symbol in their order. A symbol of the library takes the scale
of the old one, unless its key gives another (`user:x@0.5`). Connection points the new
symbol does not have leave their wires open; a function definition that does not fit
the new symbol is cleared. Potentials, interruption points, junctions and graphics are
only exchanged with symbols of their own kind, since their designation names the net;
device boxes and symbols whose own library symbol is missing are not exchanged.
**Replace all N symbols of this type** in that picker replaces every placement of
that symbol type in the project instead (a scale factor is passed over), each
keeping its scale, in one undo step (`replace_symbol_for_all`); placements on released pages and on pages
locked by other users stay as they are.
The value of a row of an attribute block can be computed: a **block property** of the
project has a format. **Format…** (in the row of the attribute block, in the **Property
database** or on the ribbon) edits it as text or, on the tab **Elements**, as a list of
its parts and variables: each row has its field, a property picker for a property, and
buttons to move or delete it; **Add property** adds a property as a new part, and
**Add** offers texts, functions, conditions, a **Separator text** (in a join) and
variables. Errors and the estimated steps show as it changes; one save is one undo
step.

## Contributing a symbol

The shipped symbols are library files in the source code, one JSON file per symbol in the folder of its standard:
`crates/openecraft-model/library/<standard>/symbol/` (`iec`, `nfpa`, `ch` or `general`). At run time they are read only; a
project changes a copy of them. A new shipped symbol is one such file, its item number and the translations of its
name; it needs no Rust change:

1. Draw the symbol in the symbol editor of a project and check it there (connection points on the grid, function,
   identifying letter).
2. **Export as shipped symbol…** under its properties: choose the standard, the key (default: the key without
   `user:`), the category of the Insert center and, for a device, the function template (default: that of the
   built-in symbol it copies), then **Export…**. The file is the one a project folder writes for the symbol under that
   key, without its library and sort key.
3. Put the file into the folder of its standard. The order file `symbol.order.json` beside it may stay as it is: a
   symbol it does not list comes after the listed ones.
4. `cargo run -p openecraft-model --example number_items` gives the symbol its frozen item number, a line appended to
   `crates/openecraft-model/src/item_schemes/symbols.tsv`.
5. Add the name of the symbol with its German, French and Spanish translation to a catalog file
   (`crates/openecraft-i18n/src/catalog/common/required.tsv`) and run `cargo run -p openecraft-i18n --example tidy`.
6. Open a pull request with these changes; `cargo test` checks the file (canonical, named by its key, in the folder
   of its standard), its number and its name.

The command line does the same:

```
openecraft-cli -p plant export_symbol_file --key user:acme_lamp --folder crates/openecraft-model/library --standard iec --category loads --function_kind Signal
```

A key a shipped symbol has in other standards gives another drawing of it in the chosen standard, as the square Swiss
terminals of `ch` are: it keeps the connection points of the key (the same designations in the same places), its
function template and its class, so that a project that changes its standard keeps its wires, and it keeps the item
number of the key. Refused are a key the chosen standard draws already, in `general` a key another standard draws
(General holds the symbols no other standard draws), an old key of a national set or of NFPA, a symbol with problems
the editor shows, the category *User symbols* and a device symbol without a function template.

The files are the only source of the shipped symbols: a shipped symbol is changed in its file, and its name is
checked against the catalog and the fonts from there. The old keys of the national sets and of NFPA (`gb_coil_km`,
`ch_term`, `nfpa_no`) are listed in `symbol.aliases.json` beside the folder of the standard whose drawing they name.
