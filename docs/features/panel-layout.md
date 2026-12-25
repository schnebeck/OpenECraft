# Panel layout, rooms and 3D routing

### Imported cards on horizontal DIN rails

OpenECraft aligns the device's clip to the rail centerline. For Beckhoff's 12 × 100 × 68 mm EL I/O housings with 8 or 16 terminals, and the matching EK1100 coupler, the rail center is 63.8 mm from the top. For example, a rail centered at Y = 100 mm puts the top at Y = 36.2 mm. The 35.4 mm dimension is the housing opening for the nominal 35 mm rail. The importer retains a nonzero article center offset and clip-on height. It applies the drawing-based center offset only to matching housings when the catalog center offset is zero. [8-pin terminal](https://download.beckhoff.com/download/technical_drawings/Fieldbus_Components/EtherCAT_Terminal/pdf/ethercat-_busterminal_12mm_8_pin.pdf) · [16-pin terminal](https://download.beckhoff.com/download/technical_drawings/Fieldbus_Components/EtherCAT_Terminal/pdf/ethercat-_busterminal_12mm_16_pin.pdf) · [EK1100 housing](https://download.beckhoff.com/download/technical_drawings/Fieldbus_Components/EtherCAT_Coupler/pdf/ethercat-coupler_44mm_2xrj45_8pin.pdf)

A card placed or moved within 4 mm of a free neighboring edge snaps flush to it on the same mounting plate. The placement preview shows the result. Cabinet artwork uses the assigned front view first, then an imported mounting representation. If those are absent, a vendor overview supplies an illustration fitted inside the physical footprint.

Enclosures with their devices at real size in 2D and 3D (in the spirit of EPLAN Pro
Panel), virtual wiring through the ducts, drilling and NC data, enclosure climate,
line-ups, rooms of the building with their floor-standing equipment and pipe runs,
19-inch racks and 3D routing of cables, tubes and pipes. The example projects `conveyor`,
`cabinet_lineup`, `electrical_room` and `pump_room` show them.

![The line-up of the cabinet_lineup example in 3D, door open, with rails, ducts, devices and routed wires](../images/panel-3d.png)

## Enclosures and devices

- Enclosures (from a part such as `GEN.ENC-600X800` or custom size) with mounting plate.
- *New enclosure* (the button of the navigator *Enclosures and rooms* or its context
  menu, on a room *New enclosure in this room…*) searches the enclosures of the parts
  database, the project and the catalogs shipped with OpenECraft: by text, enclosure
  system, manufacturer, *Mounting* (wall or floor), width, height and depth from … to,
  and the field widths and rows of meter and distribution cabinets (*Fields / rows*,
  part data `Fields: 3`, `Rows: 7`), sorted by part number or size. A double click on an
  enclosure creates it; the search stays for the next one. An enclosure dragged from the
  parts management (or the data portal) into the navigator is created at once, in the
  room it was dropped onto (also onto a cabinet standing in one).
- **Accessories dragged into the enclosure:** an accessory dragged from the parts
  management over the 2D or 3D view of an enclosure shows the places it fits,
  highlighted: a distribution panel of a meter cabinet (such as the Striebel & John
  FV17, part data `Fields: 1`, `Rows: 7`) the free fields of the cabinet's grid, another
  accessory of the enclosure's part the faces it may be mounted on, an accessory of a
  device's part (an auxiliary contact, a signal contact) the placed devices it fits.
  Dropped onto a place it goes there; onto a device it becomes an accessory of the
  device. The command `fitting_places` lists the places for the command line and AI
  agents. A distribution panel comes with its mounting rails (part data `Device rows`,
  else one per row of its `Module spaces`, `Row spacing` apart; any other panel with
  `Device rows: n`): devices are placed onto them and move with the panel.
- A panel of the field grid is drawn as it is built: a frame of two side profiles,
  which carries the rails of a distribution panel, on brackets screwed onto the
  carriers of the cabinet behind it, and its plastic cover in front with a slot for each
  row of devices. *Plastic cover* in its properties (command `set_panel_item` with
  `cover`) takes the cover off, to see the frame, the rails and the wiring behind it.
  *Take off all plastic covers* and *Fit all plastic covers* in the context menu of the
  layout do so for every panel of the enclosure, in the context menu of the navigator
  for every enclosure, as does *Layout space › Show › Plastic covers off* (command
  `set_covers`).
- A frame that joins two cabinets (such as the insulating frame CZ3 of Striebel & John,
  part data `Opening: 202 x 85`) goes only into the openings of the side walls made for
  it (part data of the cabinet `Side openings: 202 x 85 at 86 / 20; …`: height × depth
  at the distance from the bottom / from the back): dragged into the enclosure, the free
  openings are highlighted; placed on a side wall, it goes into the nearest free one.
  It is drawn with its flange on the outside of the wall and its collar through the
  opening, a busbar connector (CZC4, CZC14) with its busbars through it. *Attach an
  enclosure here* in the context menu of the frame bays an enclosure at this side: a new
  one like this, or one of the others (command `attach_enclosure`).
- Mounting rails and cable ducts drawn by length; select one and drag either end to
  resize it, or move it (devices travel with their rail). Devices are placed from a
  "devices to place" list with their real dimensions from the parts data (contactor +
  auxiliary block add up in depth, terminal strips are as long as their terminals and
  spares) and snapped onto rails; rotate, delete.
- Cut, copy and paste in the front view: right click an item for *Cut*, *Copy*,
  *Paste*, *Properties* and *Remove* (devices go back to the devices to place), or
  `Ctrl+X` / `Ctrl+C` / `Ctrl+V`. Rails, ducts, busbars, cutouts and accessories are
  copied with the items mounted on them, devices are left out (a device is placed
  once); cut items leave the layout, cut devices go back to the devices to place. The
  pasted items follow the pointer until a click places them, on any face of any
  enclosure; `Esc` or a right click cancels. The command `copy_panel_items` does the
  same from the command line and for AI agents.
- 2D front view and a 3D view: drag to orbit, right / middle or Shift+drag to pan, the
  wheel zooms at the pointer, ever closer to the solid face there but not through it
  (in empty space it walks on into a room), a double-click turns to what was clicked
  and closes in, `W` `A` `S` `D` / arrow keys and `Q` `E` move through the view
  (Shift: faster), the bar in the view has the standard views and *Fit* (`Home`); click
  to select. Walls, ceilings and
  doors seen from the outside are see-through (*Wall opacity* in the settings, under
  Appearance); *Hide walls in front* leaves out the walls between the eye and the inside,
  *Hide ceiling* the ceilings of the rooms. Wires are drawn in their colour (two-colour
  wires such as green-yellow with a stripe) and, like cables and tubes, as thick as
  their outer diameter. A cable ends a little before the device it is connected to and
  its cores part from there in smooth curves, each into its connection point from the
  side its wires leave it. At its connection point a wire or core ends in its
  termination: a ferrule (metal sleeve and collar in the DIN 46228-4 colour) or a twin
  ferrule, a ring terminal (its ring round the connection point), a fork, pin, flat plug
  or flat receptacle terminal (with its red, blue or yellow insulated sleeve; uninsulated
  tubular cable lugs from 10 mm²), or the bare copper conductor as long as it is
  stripped. Each wire end can be given its own termination in the properties of the
  wire (*Wire ends*), all cores of a cable at one of its devices in the properties of
  the cable (*Cable ends*), and on the command line all ends at a connection point or a
  device (`set_termination`); ends without one get a ferrule where *Wire ends with
  ferrules* is set, the bare conductor otherwise. A twin ferrule is shared by the two
  wires ending at one connection point: it is offered only there, chosen for both at
  once, sized for the larger cross-section and drawn once, at the first of them; with
  *Twin ferrules where two wires share a connection point* (or `set_ferrules`) every
  such pair without a termination of its own gets one. The check *Twin ferrules* warns
  about a twin ferrule with one wire, at a point with more than two wires or for two
  cross-sections. The ferrules are of the colour code DIN 46228-4 (the colours of
  UL 486F too), NF C 63-023 (French) or the special colour series (*Ferrule colour
  code*, or `set_ferrules --color_code din|french|special`). A wire gets the smallest
  ferrule that takes it, metric, AWG and kcmil sizes alike: 14 AWG and 2.08 mm² the one
  of 2.5 mm², 18 AWG the one of 0.75 mm². The check *Ferrule sizes* names the wire ends
  no ferrule fits (above 50 mm², twin ferrules above 16 mm²); terminated bare
  on purpose (*Bare conductor*), such an end is no longer reported; they are not in the bill
  of materials. Its length is the longest standard one that goes into the opening of the
  connection point, as deep as the part tells it (8 mm where it does not); a longer one
  looks out of it in the 3D view. *Ferrule length*, in the context menu of a ferrule in
  the 3D view and at the wire ends of the properties, chooses another length, *Shorten
  ferrule* cuts it to the depth of the opening (`set_ferrule_length`).
  A ferrule or crimped terminal does not bend: the wire or core runs
  straight out of its connection point as far as it reaches (with its collar or
  insulated sleeve) and bends only behind it. The 3D routing plans that straight way
  out where the space in front of the connection point is free; where it is not (a
  neighbouring wire, a cable duct close by), the wire bends tighter right behind the
  ferrule or terminal.
  The production wire list, the wiring
  assistant, the machine exports and the bill of materials take the same terminations;
  through cable glands, wall penetrations and the cable passages
  between cabinets cables and wires are drawn in one piece, bent round there, several
  through one cable entry flange or wall penetration side by side. Cable glands are
  drawn with the models of their parts: outside the hexagon body, neck and dome on the
  outer surface of their wall, inside the locknut and the end of the thread on its
  inner surface, in nickel-plated brass or polyamide; routes keep clear of the locknut. In a cabinet without cable ducts on its mounting
  plate the wires are laid by the 3D routing (see below), from connection point to
  connection point.
- Copper **busbar systems** (bars drawn, metres and holders in the BOM) and rectangular
  or round **cutouts** in the mounting plate (a selected one is resized at its grips, a round one
  at its corners and stays round). A device placed over a busbar system is
  mounted onto its bars; devices on the same busbar system are connected by the bars,
  not by wires. The busbar systems of bayed enclosures that meet at their common side
  (the same part at the same height, their ends no more than 100 mm apart) are one
  system, joined through the side. The bars lie at the part's `Centre distance` (evenly
  spaced without one) along the system, however short a section of it is. A device made for busbar systems of a centre
  distance (mounting `Busbar 60 mm`) sits on bars that far apart and reaches all of
  them, otherwise the check *Busbar systems* warns. The 3D view draws every bar on its own, on insulating holders reaching just across them, at the
  drilling positions of the plate but beside the devices that sit in the bars (the
  transformers the bars pass through), never through them
  (`busbars::holder_places`). A busbar terminal strip placed across the bars (`busbars::place_on_bars`)
  puts each terminal upright on its own bar, one strip per supply cable; in the 3D
  routing each of those terminals is a solid of its own (a wire to one goes round the
  others), and terminals closer than 30 mm along the bars are entered from the front.
  Each bar
  is one conductor: the check `busbars` reports a system whose devices join more
  conductors than it has bars (part data `Bars`) as a short circuit, such as a PEN
  terminal on the bars of the phases or the feeders behind a coupling switch on the
  busbar before it. It takes the feed side of switches and fuses (the outgoing side
  where that is the one the other devices share: an incoming strip), each terminal as
  one conductor, and follows the conductors through the primaries of current
  transformers.
- Bent and drilled **copper bars** (`add_copper_bar`, see the report *Copper bars*) are
  placed in their enclosure with `place_copper_bar`: the middle of the bar's start on a
  face (`x`, `y` and `z`, the distance from the face; by default the bar lies on it) or
  at a connection point of a device (`to=-Q1:2`, on the device's face), the direction of
  its first segment (`along`, default `x`) and of its width (`across`, by default the
  one for which a bend up turns the bar into the enclosure: upwards for a bar along x on
  the plate), and for a count of several equal bars the offset from one to the next
  (`pitch`; by default side by side across the bar, the busbar distance of the class
  rules apart, otherwise one width; at most 16 bars are placed). What its ends are
  joined to, a device tag or another bar's name, is given with `start_joint` and
  `end_joint` (`to` joins the start to its device). The mounting layout draws the bars
  placed on its face, the 3D view and the 3D exports (glTF, STEP, IFC, …) show them bent
  as they are made, and the checks take them as items of the collision class *Busbar
  system*: collisions with the items and the other bars and between the equal bars of a
  count, with the walls, the door clearance, the mounting plate and the sheets of the
  mounting planes, the distances of the class rules, the ventilation clearances and the
  service space of the devices. A joined end is not checked against what it is joined to
  over its joint (to the far edge of its end holes and of the holes of its segment
  within three widths of the end, at least the bar's width), nor is the bar checked
  against the clearances and the class distances of what it is joined to.
- Mounting layout pages (scaled 2D model view with dimensions) for printing / SVG;
  cable ducts, mounting rails and busbar systems carry a label with their
  cross-section and cut length (*60 × 100 mm, L = 940 mm*) on the longest stretch no
  device covers, shrunk to fit, only the length (*L = 430 mm*) where the whole label
  does not fit. A full one gets it beside its end (else its start), in line with it, up
  to the next item or the plate edge; it is left out where even there it would be
  unreadable. Rails, ducts and busbars
  appear in the BOM by total length (or stock pieces), with the pieces to cut per
  enclosure and length below each part (no part number of their own, so ERP exports
  count the material once); enclosures per piece. The panel legend lists every rail,
  duct and busbar system after the devices with its part number, cross-section
  (width × height) and cut length.
- A mounting layout page can show one face alone (`set_page --mounting_face door`,
  `all` for every face again): only the part of the face its devices take, with 40 mm
  around them, drawn dashed and at the larger scale that fits, and under each device
  its legend plate with the text of the device property *Legend plate text*
  (`device.legend`, lines separated by `|`), so a door with its lamps and switches can
  be printed with readable labels.
- Model view pages (*New model view page*): the enclosure, or with *Whole line-up* the
  enclosures bayed with it, drawn in 3D as flat-shaded polygons, so the PDF, SVG and DXF
  show the built panel. A page holds several views side by side at one scale (that of
  the page or the largest that fits): front, rear, left or right side, top or
  isometric, each with the doors closed or left out (*Doors closed*), the overall width
  and height dimensioned (*Overall dimensions*) and, if wanted, placed at a point of the
  page (*Placed*). The first view can be cut open, exploded and carry hand dimensions.
  Commands: `add_page --kind model_view`, `set_page --view --lineup --scale`,
  `set_model_view --view --dir --doors --overall_dimensions --at --remove`.
- Jump between a device in the schematic and its place in the panel layout.

## Collision and boundary checks

Overlaps, outside the plate, too deep for the enclosure including a door clearance,
mounted over a cutout, inside the clearance a device needs above and below from its part
data (`Clearance: 25 mm`); where a device has a 3D model, the **models** are checked for
penetration, not just their boxes. Placed copper bars are checked against the items
and each other as well, a joined end not against what it is joined to.

## Enclosure door

Command and signal devices (pushbuttons, lamps …) are placed on the door (front view
*Door*); each gets its **door cutouts** (Ø22.5 by default or from the part data
`Door cutout: Ø30.5` / `92 x 68`, otherwise its cutouts), placed where the part has them
and turned with the device, checked against the free edge of the door (frame, hinges)
and the device front (a cutout reaching beyond it is reported) and in 3D against the
equipment of the mounting plate; their wires are routed over the hinge; the mounting
layout page shows the plate and every face with items (door, side walls, rear wall,
roof, bottom) side by side.

A device on the mounting plate whose part has a front cutout (part data `Front cutout`,
the first further drilling pattern of cutouts only of an EPLAN part) gets it in the door
in front of it, where the part has it and turned with the device: the front of a circuit
breaker, a meter or a motor protection switch reaching through the door. It is in the
drilling patterns, the machining plans and the NC data of the door like the cutouts of
the door devices. A part's door cutout (`Door cutout`) is its cutout when it is mounted
in the door, not in front of it on the plate.

A device whose part has further drilling patterns (an EPLAN part's patterns for rear
connection or turned by 90°) is fitted with one of them under *Drilling pattern* in its
properties (`pattern` of `set_panel_item`; the item lists the `patterns` of its part):
its holes and cutouts replace the part's own in the face, with the part's hole size
where the pattern has none; a device in the door keeps its door cutout when the pattern
has no cutouts. A pattern its part does not have (anymore) is drilled with the part's
own, and the manufacturing checks warn about it.

The door is hinged on the left or the right (*Door hinge* in the enclosure's
properties, `door_hinge` of `add_enclosure` / `set_enclosure`, part data
`Door hinge: right` of a maker's enclosure part): the door view shows the hinges and
the handle on their sides, the 3D view opens the door about that edge, and the door
wires run along the door to that edge, over the hinge loop and into the plate's edge
on that side.

A double door has two leaves, each hinged at its outer edge (*Door* › *Double door* and
the width of the *Left leaf* in the enclosure's properties, `door_leaves` of
`add_enclosure` / `set_enclosure`, part data `Door leaves: 275 + 525` with the widths
of the leaves from the left, as the ComfortLine A cabinets of Striebel & John with three
to five field widths and the univers cabinet `HAG.FR25S2` of Hager have). The door stays one face for its devices: each is on the
leaf under its middle, opens with it in the 3D view and has its wires run over its
hinge; the door view draws every leaf with its hinges and the joint between them, and a
device reaching over the joint is reported. A rail or duct over the joint opens in the 3D
view cut at the joint, each piece with its leaf, as it would have to be mounted.

## Restricted areas

An enclosure part can keep areas of its faces free (*Restricted areas* in the part's
mounting data, imported with the enclosure packages of the Rittal configurator):
*placing* areas take no devices, rails, ducts or busbars, *cut-out* areas no cutouts
or holes, e.g. the hinges, the lock and the stiffening of the door, or the fixing
points of the mounting plate. The faces show them hatched (placing areas rising,
cut-out areas falling), in the editor and on the mounting layout pages, and the 3D
view as translucent areas (placing blue, cut-out orange) that go with their wall or
the door. The check reports an item lying in a placing area (*Outside*) and the
cutouts and holes in a cut-out area (*Manufacturing*); touching an area's edge is
allowed. The part editor lists them under *Mounting data › Restricted areas* (kind,
face, place and size), where they are added, changed and removed.

## Maker's enclosure models

An enclosure whose part is a maker's part (not one of the built-in catalog) with a 3D
model of the enclosure's size, as the enclosure packages of the Rittal
configurator bring it, shows that model in the 3D view and the 3D exports instead of
the generic body, walls, door and plates. A model larger than the enclosure because
parts stand out of its body (fixing lugs, hinges, handles, locks) is used too: moved,
never scaled, so that its body, found by its outer walls, lines up with the enclosure;
a model of another size is not used: the check *Maker's enclosure models* warns, and
`add_enclosure` / `set_enclosure` say so (`model_not_used`). The door and what is mounted on it (hinge
leaves, locks, seals), as the maker's macro marks them, are translucent and open with
the door; a model without that mark opens its front 20 mm. The other triangles go
with the wall whose plane they lie in (hidden with it when the walls in front are
hidden) or stay inside (mounting plate, gland plate, flanges). Plinths, baying kits
and 19-inch rails stay generic. The door opens on its hinge side (the Rittal AX is
hinged on the right, see [Enclosure door](#enclosure-door)).

## Drilling pattern and NC data

Rails, ducts and busbar holders get tapped holes along their length, devices screwed
onto the plate get holes from their part data (`Mounting holes: M5: 9,12; 69,72`) or two
default holes; **NC export** per enclosure and face as DXF or DWG (outline, one layer
per hole diameter, cutouts, turned or rounded ones as their outline) or CSV (with the
turn and corner radius of each cutout).

A mounting rail is always screwed or riveted (*Fastening* in its properties: tapped
hole, through hole with nut, rivet nut, blind rivet or weld stud;
`set_panel_item fastening=rivet`): its fixing points lie in the slots of a perforated
rail, the 3D view shows the screw or rivet heads in them and the bill of materials the
screws, nuts or blind rivets. The report *Drilling pattern* lists every hole and cutout
of every face with its letter, its dimensions from the bottom left corner of the face
(as the NC data), size, thread and operation; a hole of a plain diameter
(`Mounting holes: Ø6: …`) where the plate takes tapped holes is a *Through hole*. A page *Drilling pattern* of an enclosure
(*New drilling pattern page*, `add_page kind=drilling enclosure=+CAB1`) draws its faces
with their holes and cutouts at one scale, dimensioned from that corner, with the kinds
of holes and cutouts and their counts beside them.

A double door (see [Enclosure door](#enclosure-door)) is drilled leaf by leaf: the
report, the page and the *NC data* take each leaf as a sheet of its own, dimensioned
from its bottom left corner, and the hand-off to the machines makes a program for each
leaf (`CAB1_door_left.nc`; `face=door_left` or `door_right` of `machining_plan` and
`cnc_program`). A straight cutout reaching over the joint is cut on both leaves, each as
far as it reaches onto it; a round or turned one stays on the leaf under its middle and
is left to the hand. The configuration for the enclosure maker
(`export_enclosure_configuration`) lists the leaves (`door_leaves`) and, for everything
on the door, its leaf and its place across it (`leaf`, `leaf_x`); the import reads them
back.

## Virtual wiring and duct fill levels

Every schematic connection between placed devices is routed from its connection point
(rotated devices, aux blocks, terminal by terminal) into the duct the terminal faces and
through the cable duct network (shortest path) → wire list with lengths, wires shown in
2D / 3D.

**Duct fill levels**: cross sections of the routed wires (with insulation), cables and
tubes against the cross section inside the duct (between its walls, base and cover) at
its fullest stretch, on the mounting plate as on the walls, ceiling and floor of a room;
ducts coloured green / orange / red in the
front view, fill level in the duct properties, limit in the enclosure properties (70 %
by default); report *Duct fill levels*, the check warns above the limit and hints above
80 % of it; when a duct is overfull, the wiring is routed again, thickest wires first,
and wires take a detour (up to 10 × longer) around stretches they would fill above the
limit; cables and tubes routed in 3D do the same around the stretches the wires and the
cables before them already fill; the selected device shows its connection points.

## Climate

IEC/TR 60890, in the enclosure properties: power loss of the placed devices from the
mounting or tech data of their parts (`Power loss: 7.5 W`), or the *Power loss* set in the
properties of the single device (e.g. a power supply at half load), every terminal of a strip once, in the
enclosure it is placed in, plus an additional loss, effective
surface by installation type (single, in a suite, free-standing, wall mounted, roof
covered), material (heat transfer coefficient), ambient and allowed inside temperatures
→ inside temperature, filter fan air flow (corrected for the altitude of the site),
air/air heat exchanger (W/K, when the degree of protection must be kept) or cooling unit
output, heater output that also keeps the inside above the dew point of the ambient air
(relative humidity); report *Enclosure climate*, the check warns when cooling is needed.
The panel *Cooling estimate (IEC 60890)* sizes fans and coolers with a linear heat
balance; it is not the temperature-rise verification of IEC 61439-1, 10.10. That one
is the panel *Temperature-rise verification (IEC 61439-1)* beside it, with the
horizontal partitions and the air inlet and outlet openings of the enclosure (IEC/TR
60890) and the result: the power loss at 80 % of the rated currents against the
permissible power loss of the enclosure part, or the air temperature rise at mid-height
and at the top with the devices too warm.

The heat map of the mounting plate stratifies the mean temperature and adds a plume
above every device with power loss data; horizontal ducts hold plumes back (warm air
gathers below them), fans and cooling units weaken them.

![Heat map of a mounting plate beside the climate calculation of the enclosure](../images/heat-map.png)

## Weight

In the enclosure properties, *Total weight*: the weight of the enclosure's own parts
(body, side panels, rear wall and plinth of its system; none for an open mounting
assembly) and of what is mounted in it, in kg as the parts store their weight. A device
counts once with the parts the bill of materials gives it, however many items show it:
a terminal strip each of its terminals, end plates, end brackets and jumpers;
accessories and mounting plates count their part; rails, ducts and busbars their cut
length (by the metre for a part sold by the metre, otherwise in pieces of the part's
length). Parts without a weight and items without a part count as 0 kg and are listed
below the figure, as is an enclosure without a part. The weight is worked out again when a part of a device in the
enclosure changes. The command `enclosure_weight` gives the same figure. Fastening
hardware, rail standoffs, busbar holders and the wires and cables inside are not
counted, and a device placed in several enclosures counts in full in each.

## Line-ups

Enclosures bayed side by side with cable passages between them (cutouts in the facing
side walls, or sides open to each other); the 3D view shows the whole line-up, wires run
from one enclosure into the next. The *room* view shows all enclosures side by side at
their places, each line-up at its position and turn set by hand or taken from the plant
layout.

## Assembly ratings

The ratings of an assembly (IEC 61439) are properties of its enclosure, of the left
enclosure of a line-up for the whole line-up (panel *Assembly ratings (IEC 61439)*):
rated current InA, rated diversity factor, rated short-time withstand current Icw with
its time, rated peak withstand current Ipk, rated conditional short-circuit current Icc
with the largest protective device it holds for, degree of protection (IP code); the form of separation is that of its sections. The check *Assembly ratings (IEC 61439)* verifies them
against the supply, the incoming and outgoing circuits and the short-circuit currents
at the incoming terminals (*Electrical sizing, calculations and verification*); the
report of the same name lists them for each assembly like a rating plate, with the
rated voltage and frequency of the supply, the incoming devices, the outgoing circuits
with the diversity factor and the short-circuit currents at the incoming terminals.
The project template *Distribution board (IEC 61439)* starts with such an assembly:
the enclosure +DB1 with its ratings, the supply, an incoming fuse and three outgoing
circuits.

## Rooms

*Layout space › New room* (plugin `rooms`): a room of the building with its floor plan,
height and place in the plant. The floor plan is a rectangle or an outline of walls at
right angles (L, U or T shaped rooms): *Floor plan* shows it from above, *Draw walls*
draws it by clicking the corners (on a 50 mm grid, closed by clicking the first corner
or Enter), walls are dragged to move them (a corner moves the two walls meeting there) or get a length in the room's properties
(commands `set_room_outline`, `set_room_wall`).

- **Inner walls** (*Layout space › Draw › Inner walls*, commands `add_inner_wall`,
  `set_inner_wall`) are drawn in the floor plan by clicking their ends (a chain, at
  right angles; an end near a wall snaps onto it), dragged across to move them, selected at their ends to change their length, get
  length and thickness in the room's properties and are removed with Del; both sides (`inner1a`, `inner1b`) are faces like
  the walls.
- **Doors and windows** (*Layout space › Draw › Door / Window*, commands
  `add_wall_opening`, `set_wall_opening`) are openings in a wall, placed by clicking the
  wall in the floor plan or in the view of the wall: a door stands on the floor, a
  window has its sill height; size, position, sill and how they open are in their
  properties. *Opens* (`opens`) chooses the hinges at the left or right edge (seen from
  inside the room) swinging into or out of the room, or a sliding leaf moving left or
  right along the wall. The floor plan draws the leaf with its swing (from the outer
  surface of the wall when it opens outwards) or the sliding leaf with its way, the view
  of the wall the opening sign (its tip at the hinges, dashed when the leaf opens away
  from the viewer) or an arrow. The check keeps the swing of an inward door and the way
  of a sliding door in front of the wall free of cabinets.
- **Cabinets** (their line-ups) stand in it at a place of the floor plan, dragged there
  in the floor plan (R turns the selected one about its centre), and move with the
  room. A cabinet outside the room, across a wall, in an inner wall or in the swing
  of a door is drawn in the warning colour, and the pointer over it tells why.
- Every wall (seen from inside the room) and the ceiling carry mounting rails, cable
  ducts and devices: a device on a wall sits on a rail, unless its part is marked
  *Wall mounting* (part editor › Mounting data, a `WALL` badge in the part trees, filter
  *Only parts for direct wall mounting*), then it goes directly on the wall
  (*Insert › Wall-mounted part*, also without a device tag).
- **Outlets, switches and heating** (*Insert › Outlets, switches, heating*): socket
  outlets, data and antenna outlets, switches, push buttons, dimmers, room thermostats,
  heating circuit manifolds and single-room control boxes (RTL / TH), drawn with their
  models in the 3D view. The menu has a tab for outlets, switches and heating, a search,
  filters by maker and type, the list and the part picked with its 3D model (drag to
  turn it), its size and mounting height (*Place on the wall* or a double-click places
  it). It lists
  the generic parts of the catalog (`GEN.SOCKET-F-UP`, `GEN.SW-2WAY-UP`, …, manifolds
  `GEN.HCM-2` … `GEN.HCM-12`, the number of circuits chosen in the menu, `GEN.RTL-BOX`,
  the Swiss socket outlets of SN 441011 `GEN.SOCKET-T13-UP` … `GEN.SOCKET-T25-5P-UP`)
  and those of the parts database and of the shipped catalogs `gira` (System 55),
  `mdt` (KNX push buttons, glass push button, room temperature controller) and `cosmo`
  (manifolds Standard and Balance, control boxes); a part of a shipped catalog comes
  into the project when it is chosen. A part with a *Mounting height* in its technical
  data goes on the wall at that height (its middle above the floor: socket and data
  outlets 300 mm, switches 1050 mm, thermostats 1500 mm, control boxes 250 mm) where
  the wall is clicked. The manifolds have a nozzle for flow and return and one pair per
  circuit, downwards, for the pipe routing.
- The **floor** (face `floor`) carries the parts marked *Floor mounting* (pumps, tanks,
  compressors; a `FLOOR` badge, filter *Only floor-standing parts*): *Insert ›
  Floor-standing part*, devices to place on the floor's view, command `mount_on_wall`
  with `face` `floor`. They are drawn in the floor plan, dragged there to move them and
  removed with Del.
- **Wall penetrations** (*Layout space › Draw › Wall penetration*, command
  `add_wall_opening` with `kind` `penetration`; 300 x 200 mm, 300 mm below the ceiling
  unless set otherwise) go into the outer walls and lead into the room behind the
  wall (up to 1 m away, through rooms turned against each other too): cables, tubes
  and pipes are routed from room to room through them. The floor plan draws them and
  the way through the wall dashed; `list_rooms` tells where each one leads.
- **Building entries** (*Layout space › Draw › Building entry*, command
  `add_wall_opening` with `kind` `entry`; 200 x 200 mm, 600 mm above the floor unless
  set otherwise) are the house lead-ins of the outer walls: the supply cable, the
  water main and other lines from outside the building come in through them. A cable
  or pipe from a device in the room to a device outside the building (its location is
  none of the rooms and enclosures of the layout, such as the utility's cable
  distribution cabinet) is routed to the nearest building entry.
- **Pipe runs** (*Layout space › Draw › Pipe run*, command `add_pipe_run`) are drawn on a
  wall, the ceiling or the floor by clicking their corners (at right angles), 100 mm in
  front of a wall, 300 mm below the ceiling or 200 mm above the floor unless set
  otherwise: the hoses, tubes and pipes of the schematic are routed along them like
  wires along cable ducts. The floor plan shows them dashed.
- **The outside of the building:** every wall of a room also has its outside (faces
  `outside1`, `outside2`, …, seen from outside, *Outside of wall n* in the walls menu)
  and the ceiling its top (face `rooftop`): façade lights, sensors and cameras go on the
  outside of an outer wall like on a wall inside (on a rail or, marked *Wall mounting*,
  directly), a weather station or other parts marked *Floor mounting* stand on the
  roof. Their cables and pipes run through the wall (or the ceiling) right behind them
  into the room. The check reports such items where another room is right behind the
  wall or above the ceiling (within 1 m).

The check reports devices on a wall that are neither, rails or devices over a door or
window, pipe runs across a door or window, items on the ceiling outside the floor plan,
inner walls leaving the room, cabinets and floor-standing parts in the swing of a door
or in an inner wall, floor-standing parts on the place of a cabinet or not made to
stand on the floor, and cabinets and floor-standing parts outside the room (or across a
wall), cabinets higher than its ceiling, wall penetrations that lead into no room. Rooms
have no climate calculation and no NC data.

**Several rooms** stand at their places in the plant (*Rear left corner of the room*
in its properties, commands `add_room` / `set_room` with `x`, `z` and `angle`). The
floor plan of a room shows the rooms around it faintly with their names and cabinets
(those beside it, not the ones on the levels above and below); a double-click opens one
of them. *Layout space › Show › All enclosures* shows every room and cabinet at its
place in 3D, with the routes between them.

The navigator (*Enclosures and rooms*) has the **site** at its root, above the
buildings with their levels and rooms and the rooms outside buildings. A click on a room
keeps the 3D view when it is shown and otherwise shows the room's floor plan. A click on
the site shows the site plan of all buildings in the Layout space (the wheel zooms,
dragging moves it, a click on a room opens its floor plan; in the edit mode *Site ›
Move buildings* a building is dragged to its place and R turns it by 90° about its
middle, with its rooms, cabinets, stairs and roofs and the rooms standing in it without
being on one of its levels) or, in the 3D view, all of
the plant with its buildings, floor slabs, stairs and roofs; a click on a building shows
the site plan with it highlighted. A level clicked while the 3D view is shown shows all
rooms of that level side by side at their places, with the cabinets standing in them,
the floor slabs and the stairs reaching the level (no roofs); a second click shows all
of the plant again. The context menu of the site adds a building, draws the plot
boundary or places the reference point, that of a building a level on top or a
basement, that of a level a room on it.

The rows of the navigator are dragged to change their order: a room between other
rooms (onto the level of the room it is dropped next to), an enclosure between other
enclosures – a bayed one within its line-up, which is bayed again in the new order, or
with its whole line-up before or after another line-up, into the room that one stands
in – and a building between the buildings (command `move_enclosure`).

## Plot boundary and reference point

The **plot** (*Layout space › Site*, the context menu of the site, the *Plot* section of
the Buildings pane; plugin `buildings`) is the parcel of land the plant stands on.

- **Plot boundary** (*Site › Plot boundary*, command `set_plot`): drawn in the site plan
  corner by corner (a click on the first corner, a double-click or Enter closes it,
  Backspace takes back the last corner, Esc stops); the corners snap to the corners of
  the rooms (inside and outside their walls), of the shafts and to the reference point.
  Its corners are dragged in the site plan afterwards. The boundary must not cross
  itself; the site plan writes its name and area, the pane its corners, area and
  length. **All buildings have to stay inside it**: the check *Buildings, levels and
  shafts* reports as errors rooms whose outer walls reach outside the boundary, and
  warns about roofs reaching over it with their overhang and cabinets outside it; the
  site plan draws them in the colour of errors and `plot` lists them.
- **Reference point** (*Site › Reference point*, command `set_reference_point`): a
  georeferenced point of the plant (where it is in the plant, its easting, northing
  and height above sea level in a coordinate reference system such as `EPSG:25832`, the
  direction of grid north in the plant and, if known, its latitude and longitude). Every
  point of the plant is measured from it: the site plan shows the coordinates under the
  pointer (easting and northing, or how far east and north of the point), a north
  arrow, and `list_buildings` the easting, northing and height of each building's
  origin; `locate` converts between the plant and the coordinate system. IFC exports
  write the plot's name and the latitude, longitude and height into their site.
- **Measure** (*Site › Measure*, command `measure`): two points clicked in the site plan
  give their distance, how far east and north the second lies and its direction from
  grid north.

## Buildings, levels and shafts

*Layout space › Buildings* (plugin `buildings`) manages the buildings of the plant in
tabs: *Site* (the plot, freestanding PV arrays, the links between buildings),
*Building* (the building chosen with its levels, shafts and stairs), *Roofs*,
*Earthing*, *Floor plan on paper* and *Electrical installation* (both for one level).
Every tab draws a site plan of all rooms (one level highlighted), shafts, the
stairs reaching the level shown (steps and walking line), the roofs (eaves, ridges and
hips dashed) with their roof windows, and the links.

- A **building** (command `add_building`) has a place in the plant (x, z and a turn)
  and **levels** on top of each other (`add_level`, `set_level`: name, height of the
  floor above the building's ground level, height from floor to floor; a negative
  elevation is a basement). A new building gets one level `L0` at ground level and goes
  beside what stands in the plant; new levels go on top (`L1`, `L2`, …) or below
  (`B1`, `B2`, …).
- **Rooms stand on levels** (room properties › *Building*, the pane's *New room on this
  level* / *Put a room here*, commands `place_on_level`, `add_room` with `building` and
  `level`): the room's place is then measured in the building's floor plan, it stands
  on the level's floor and moves with the building and its level. A new room on a level
  is as high as the level less its ceiling slab (300 mm) and goes next to the other
  rooms of the level. The navigator groups the rooms by building and level: a room
  dragged onto a level (or onto a room of it) is put on that level; a level clicked in
  it is selected, and *New room* then puts the new room on it (a second click
  unselects it); the context menu of a level and of its rooms has *New room on this
  level*, that of a room in a building *Take out of the building*. Removing a level or
  a building leaves its rooms where they stand in the plant.
- **Shafts** (`add_shaft`, `set_shaft`) run through a building from one level up to
  another, at a place of its floor plan: cables, tubes and pipes are routed through them
  from a room into the rooms above and below whose floor plans the shaft passes, from
  below the ceiling of one to above the floor of the next. The floor plan of a room
  shows the shafts through its level.
- **Stairs** (*New stair* in the pane, `add_stair`, `set_stair`) lead from the floor
  of one level up to the floor of another: *straight*, *turned once* at a quarter
  landing, *turned twice* at two quarter landings, with a *half landing* (two flights
  side by side) or *spiral* round a newel, turning left or right. Their foot is the
  middle of the front edge of the lowest step in the building's floor plan, with the
  direction of the first flight, the width of the flights and the going of a step; the
  steps follow from the difference in height (risers near 175 mm). The floor plans of
  the rooms show the stairs on their level (dashed where they come up from below), the
  3D view their steps and landings and the hole in the floor slab above.
- **Roofs** (*New roof* in the pane, `add_roof`, `set_roof`): *flat*, *shed*, *gable*,
  *hip* or *pyramid* over a rectangle of the building's floor plan (a new one covers
  the rooms of the building), with the height of its eaves, pitch, overhang and
  thickness; a gable or shed roof runs along x or z. The underside of the roof starts
  at the eaves over the walls and rises at the pitch. Where it is lower than the
  ceiling of a room below it, also on several levels at once (eaves a knee wall above
  the attic floor, or below the ceiling of the level under it), it becomes that room's
  ceiling: the room is of different heights at different places. Its walls end under
  the slope in the 3D view, the view of a wall draws the line where it ends, the floor
  plan shades the parts under the slope with their lowest height, and the pane and
  `list_buildings` give the lowest and highest ceiling of each such room. **Roof
  windows** (`add_roof_window`, `set_roof_window`; 780 × 1180 mm unless set otherwise)
  lie in a slope at their middle in the floor plan, with their width along the eaves
  and their length up the slope; they are seen from outside and from the room below.
- **PV arrays** (*PV array* under a roof in the pane, `add_pv_array`, `set_pv_array`):
  rows of solar modules on any roof shape. On a slope they lie **parallel** to the
  covering on rails fastened with roof hooks: two rails under each row of modules in
  portrait, under each column in landscape, the hooks at most the hook distance apart
  (1200 mm unless set otherwise). On a flat roof they stand **tilted** towards one side
  (15° unless set otherwise, facing the direction given) or **east-west** in pairs on
  ballasted mounting bases, the rows so far apart that they do not shade each other at a
  winter sun of 17° (or at a given distance). An array lies on the slope under its
  middle; its module part (the generic ones `GEN.PV-430W` and `GEN.PV-400W-FB`, or
  modules of the shipped catalogs `longi` and `jinko`) gives the size of the modules
  and its peak power. The mounting material comes from its **mounting system**: a rail
  or mounting base of the parts database whose accessories are its roof hooks, rail
  connectors, end and middle clamps (the one for the module's frame height), ballast
  and wind deflectors; the generic system `GEN.PV-RAIL-40` / `GEN.PV-BASE-S15` /
  `GEN.PV-BASE-EW10` fills in what a system lacks. The modules (unless a device, a PV
  generator, counts them) and the mounting material go into the bill of materials;
  `list_buildings` gives each array's modules, peak power and material. The site plan
  draws the modules, the 3D view the modules with their frames and junction boxes, the
  rails on their roof hooks, the mounting bases and the wind deflectors.
  *Show › Hide PV modules* leaves the modules out to show the mounting, *Show ›
  See-through PV modules* shows them see-through with the wiring under them. The mounting
  has an **earthing point** with an earthing clamp (`GEN.PV-EARTH-CLAMP`, in the bill of
  materials) on each rail or row of mounting bases; its **earthing conductor**
  (`earthing`: the device of an earthing or equipotential bonding busbar) bonds them
  and runs to that busbar. The 3D view draws the **cabling** of each string: the leads
  of every module: its plus lead (red) and its minus lead (black) out of its junction
  box, the plus lead of a module meeting the minus lead of the next one at a connector
  under the modules, and the minus lead of the first module and the plus lead of the
  last one along the roof, through it beside the array and under it down onto the
  **generator junction box** of the array (`combiner`, a device such as `GEN.GAK-2S`)
  and from there a DC main cable (plus and minus) to each inverter (without a generator junction box
  down onto the inverter), and the earthing conductor (green-yellow) down to its
  busbar, as far as the devices are placed in the layout. A click on an array in the 3D view opens its
  **properties**: where it is, its modules with their electrical data, peak power and
  area, its mounting with the material and the earthing, its strings with their
  voltages, currents and the length of their leads, its problems, and the settings of
  the Buildings pane. A room under the roof shown alone shows the arrays over it and
  the roof windows from outside too. A **click on a roof** in the 3D view shows the roof
  in the *Layout properties*: its shape, eaves, pitch, roof windows and PV arrays; a
  roof window or a PV array added there goes where the roof was clicked, and the new
  array is selected with its properties.
- **Freestanding PV arrays** (*Freestanding PV arrays* in the pane: *PV array* in front
  of what stands in the plant, *Place in the site plan* where clicked; `add_pv_array`
  and `set_pv_array` without `building` and `roof`): ground-mounted arrays on the plot,
  their middle in the plant. They stand in rows of **tables** facing the direction given
  (25° unless set otherwise): `stack` modules on top of each other on a table (2), the
  lower edge `clearance` above the ground (800 mm), two rails under each row of modules
  on table beams, each beam on a front and a rear rammed post at most the post distance
  apart along the table (`span`, 2.5 m), the tables so far apart that they do not shade
  each other at a winter sun of 17° (or at the row distance given). The generic system
  is the post `GEN.PV-POST-RAM` with the table beam `GEN.PV-TABLE-BEAM`, the rails, rail
  connectors, module clamps and the earthing clamp (on the first front post of each
  table) as its accessories; a mounting system of the parts database (subgroup *PV
  ground post*) brings its own. The modules and the mounting go into the bill of
  materials named after the plot; the site plan and the 3D view of the whole site draw
  them, a click on one in either opens its properties. Their strings are those of the
  arrays on the roofs; their leads (and the earthing conductor) run on the back of the
  modules, down into a cable trench 0.7 m deep and up onto the generator junction box,
  the inverter or the busbar. `plot` and `list_buildings` list them with the plot; the
  checks report freestanding arrays on each other, on a room or cabinet, and outside the
  plot boundary.
- **PV strings** (*String* under a PV array in the pane, `add_pv_string`,
  `set_pv_string`, `pv_strings`): the modules of an array in series as strings, several
  strings of a kind in parallel, each on an MPP tracker of an inverter or charge
  controller (a device whose part has PV input data: `Max. PV input voltage`, `MPPT
  voltage range`, `MPP trackers`, `Max. input current per MPPT`, `Max. short-circuit
  current per MPPT`; the generic inverters `GEN.INV-PV-10KW` and `GEN.INV-PV-40KW`, the
  Victron Inverter RS Smart Solar and SmartSolar MPPT have them). From the module's data
  sheet values (`Open-circuit voltage`, `Short-circuit current`, `Voltage` / `Current at
  maximum power`, the temperature coefficients of Voc, Isc and Pmax) and the cell
  temperatures of the design (-10 / 25 / 70 °C unless set otherwise) follow the
  **highest voltage** (open circuit at the lowest temperature), the **mean** and the
  **lowest voltage** (at maximum power at the mean and the highest temperature, with the
  coefficient of the power), the current at maximum power, the short-circuit current at
  the highest temperature and the power. The report *PV strings* lists every string with
  these values, the total power and the temperatures. The check reports strings whose
  highest voltage exceeds the greatest input voltage of their inverter or the system
  voltage of their modules, strings below or above the MPP range of their tracker,
  trackers the inverter does not have, trackers whose strings together exceed their
  short-circuit or input current or differ in voltage, and arrays with more modules in
  strings than they have or modules in no string.
- **Earth electrodes** (*Earthing and lightning protection* in the pane,
  `add_earth_electrode`, `set_earth_electrode`): a **foundation earth electrode** in the
  foundation slab of the lowest level, a closed ring 100 mm inside the outer walls
  divided by strips across into meshes of at most 20 × 20 m (`GEN.ER-STRIP-FE30`, its
  spacers every 2 m and cross connectors), a **ring earth electrode** in the soil a
  metre outside the walls and half a metre deep (`GEN.ER-STRIP-V4A30`), and **earth
  rods** at a place of the floor plan, driven from half a metre down (sections
  `GEN.ER-ROD-1500`, tip and clamp). Each electrode has a **material** (hot-dip
  galvanised steel, stainless steel V4A, copper, copper-bonded steel) and a
  **diameter** (of a rod, or of a round wire instead of a flat strip); its part is the
  one of the parts database or the catalog of that material and diameter (by the
  technical data `Material` and `Diameter`) unless one is chosen. The outer walls are the rectangle the roofs cover,
  otherwise that of the rooms. An electrode connected to a main earthing busbar (a
  device) runs up to it with a connection lug. All of it goes into the bill of
  materials.
- **Lightning protection** (`set_lightning_protection`, `add_air_rod`, `set_air_rod`):
  of class I to IV, an **air-termination system** of conductors on the ridges and hips
  of pitched roofs and round the edge and as a mesh (5, 10, 15 or 20 m by class) on
  flat and shed roofs, and **air-termination rods** joined to them; **down
  conductors** round the outer walls at most 10, 10, 15 or 20 m apart (at least two,
  or as many as given), each from under the eaves to its **test joint** a metre above
  the ground and on into the soil to the ring earth electrode (otherwise the
  foundation earth electrode or the earth rods), the roof conductor from the eaves
  over the roof to the air-termination system. The **material** and **diameter** of
  the conductors and of each rod choose their parts, the **mounting hardware** is the
  conductor holders on the roof and on the walls (roof, ridge or flat roof holders,
  wall holders with or without a spacer) at a distance of their own, a rod stands in a
  rod holder or on a concrete base; the height of the test joints is set too. The
  round wire, its holders, the rods with their holders or bases, test joints, earth
  entries and clamps go into the bill of materials. A click on an electrode, a
  conductor or a rod in the 3D view or the site plan opens its **properties** with all
  of these settings. The PV arrays on the roofs have to lie in its protection by the
  **protection angle** of the class (70 - 79° up to 2 m above the surface, down to 23°
  at the radius of the rolling sphere). The 3D view and the site plan draw the
  electrodes and the system. *Site › Earthing and lightning protection* adds them to
  a building: foundation and ring earth electrodes, earth rods and air-termination
  rods clicked into the site plan, lightning protection with its class.
- **Links between buildings** (`add_site_link`, `set_site_link`): a cable trench, a
  conduit or a cable bridge from a building entry of a room to a building entry of a
  room in another building, through corners in the plant. Routes pass them like a wall
  penetration; their length is given or follows the way (down to 800 mm below the
  ground for a trench or conduit, at the height of the higher entry for a bridge).

The check *Buildings, levels and shafts* reports rooms on levels that are gone, rooms
higher than their level or overlapping on one level, levels overlapping each other,
shafts joining no two rooms, cabinets and floor-standing parts standing in a shaft,
links whose building entries are gone, stairs without valid levels, with a rise outside
140 - 200 mm or breaking the step rule (twice the rise and the going 590 - 650 mm),
roof windows off their slope or across a ridge or hip, rooms the roof comes down to the
floor of, cabinets higher than the sloped ceiling at their place and items on the walls
or the ceiling above the slope, PV arrays off their roof or across a ridge, a hip or its
edge, tilted on a pitched roof, over a roof window or over each other, freestanding PV
arrays on each other, on a room or outside the plot boundary, and PV arrays
whose device is missing or counts another number of modules or whose earthing busbar
is missing, earth electrodes whose busbar is missing, earth rods inside the walls,
lightning protection without earth electrode or with fewer down conductors than its
class needs, air-termination rods off the roofs and PV arrays outside the protection
of the air-termination system. Example 15 (`plant_buildings`) shows a main building
with two levels and a shaft, a pump house linked by a cable trench through which a
motor cable is routed, façade lights and a weather station on the roof; example 16
(`office_building`) adds an office building with an attic under a gable roof, a stair
turned at a quarter landing, roof windows, a PV array of ten LONGi modules on rails and
roof hooks in the rear slope with its inverter and the bonding busbar of its mounting
on the attic's gable wall, a foundation earth electrode on the main earthing busbar, a
ring earth electrode and a lightning protection system of class III with an
air-termination rod, outlets and switches of Gira and MDT and a COSMO heating circuit
manifold.

**In 3D**, *Layout space › Show › Whole building* shows the building of the room shown
with all its levels and rooms, their floor slabs, the stairs and the roofs; *All
enclosures* shows every building of the plant this way. Roofs and gable walls are seen
from outside like the walls (translucent, or left out with *Hide walls in front*);
*Hide ceiling* leaves out the ceilings and the roofs to look into the building. The
plant in 3D draws the plot boundary on the ground and the reference point as a post.

![Floor plan of the electrical_room example: L-shaped room, inner wall, door, window and the two cabinets](../images/room.png)

## Floor plans on paper

Electrical floor plans are drawn on the architect's drawing of the building. A
**floor plan on paper** goes under a level (*Buildings* pane, tab *Floor plan on
paper*, choose the level of the site plan, *Floor plan…*; command line
`import_floor_plan`): a picture (PNG, JPEG,
TIFF, GIF, WebP, BMP) or a page of a PDF file, a scan (also those of office scanners,
which split a page into a background picture and black and white fax masks) or a
drawing (its lines and filled areas; texts are not drawn). Of a PDF file with several
pages the page is chosen in the pane. The site plan shows it under the level's rooms,
and the floor plan of each room of the level shows it under the room at its place
(*Show › Floor plan on paper* in the ribbon of the layout space, on by default; the
room's floor is then drawn see-through); the picture is kept in the project as a grey PNG (crate `openecraft-scan` reads the
files, `openecraft_core::panel::floorplan` holds the rest).

- **Scale and place** (*Scale*, *Resolution*, *Top left corner*, *Turn*, *Shown*;
  command `set_floor_plan`): the scale of the drawing (1:100 for a new one) and the
  resolution of the scan (from the PDF page, 150 dpi for a picture) give the size of
  a pixel in the building. *Measure* (command `calibrate_floor_plan`) sets the scale
  from two points clicked in the site plan and their distance, a dimension of the
  drawing. The top left corner of the picture lies at a point of the building's floor
  plan, the picture turned about it like a room.
- **Area** (*Pick*, `area` of `set_floor_plan`): the part of the picture the rooms are
  found in, without title block, sections or the other drawings of the sheet; shown
  dashed.
- **Find rooms** (command `detect_floor_plan`) finds the walls, doors, windows and rooms
  in the floor plan and shows them in the site plan: the rooms outlined, doors in the
  colour of warnings, windows blue, a door swing as a dot at its hinge. Nothing changes
  yet.
- **Make rooms** (command `trace_floor_plan`) makes a room on the level of each room
  found (`+ROOM1`, …): its outline the inside faces of its walls, as high as the level
  less its slab, at its place in the building; a door goes into the room it opens to
  (its swing drawn) or the smaller of the two rooms, hinged at the side drawn; a window
  into the room behind it. Rooms whose outline is no outline of walls at right angles
  are reported and left out. The floor plan stays under the level to check the rooms
  against it and to draw on; *Remove* takes it away, the rooms stay.

**How the rooms are found** (`openecraft_core::wallscan`, pure image processing, no
model): walls drawn filled, shaded or hatched (the way cut walls are drawn) at right
angles to the edges of the sheet.

1. *Ink*: a pixel clearly darker (10 levels) than the paper round it (the brightest
   level within the thickest wall, measured on the sheet shrunk; scans fade and yellow
   unevenly), after a 3 × 3 median that removes specks.
2. *Walls*: the ink opened morphologically by the thinnest wall (90 mm): text,
   dimension lines, door swings and the lines of windows go, the filled walls stay. Of
   what is left only large parts away from the edges of the sheet are walls.
3. *Straight pieces*: runs across a wall (a column of a wall along x) as thin as a
   wall that keep their place over at least twice their thickness; runs reaching over
   a piece (a wall meeting it, a blot of pencil on its side) carry it on.
4. *Openings*: from the free end of a piece (not where another piece meets it) a ray
   along it in the rows of its middle to the next wall: as long as a door or window
   (0.5 … 5 m) in most rows. Ending at a wall across it (a door beside a corner) it is
   at most 1.5 m; wider only up to the next piece of the same wall (a window between
   two pieces). An opening whose two sides are joined anyway (a blot in a room) is
   none.
5. *Rooms*: the free areas enclosed by the walls with the openings closed (those
   reaching the edge of the sheet are outside), at least 1 m² (*Smallest room*, command
   parameter `min_room`, kept with the floor plan: a WC or a closet is smaller). Their outline: cut along
   the lines where the border runs for at least 150 mm, the cells of these cuts mostly
   inside the room make up the floor plan (walls at right angles, no step shorter than
   75 mm).
6. *Doors and windows*: an opening between two rooms is a door; one to the outside a
   window when lines run through it along the wall (glass, frame, sill), else a door.
   A quarter circle of ink from one end of a door into a room is its swing.

On the scanned plans of a house from 1972 (1:50, 150 dpi, pencil) it finds the rooms
of the ground floor with their doors and windows in half a second; walls drawn as two
lines without filling, slanted or curved walls, and sheets scanned askew are not found
yet. The rooms found are a start to check and correct: rooms joined by an opening
without a drawn door are one room, and stairs or chimneys are walls.

## Installation: outlets, switches, lights and their circuits

The installation plan of a level is drawn in the *Buildings* pane (tab *Electrical
installation*, choose the level of the site plan) on its floor plan; plugin
`installation`, `openecraft_core::installation`. Everything of it is in the schematic:
the devices, their connections and cables; the circuits are read from there, and the
lengths of their cables are those of the 3D routing.

- **Putting devices in** (*Put in* with a protective device and a part chosen; command
  `place_installation`): a click in a room of the site plan puts a socket outlet,
  switch, light or heating element there for the protective device (a circuit breaker,
  RCBO or fuse of the mains up to 32 A in the schematic; the list marks the spare ones,
  command `list_breakers`): a ceiling light (`GEN.LAMP-CEILING-LED`,
  `GEN.LAMP-DOWNLIGHT-LED`, parts with *Ceiling mounting: yes*) on the ceiling where
  clicked, anything else on the wall nearest to the click (within 0.8 m) at its
  mounting height (outlets 300 mm, switches 1050 mm, wall lights 2000 mm). It becomes a
  device of the schematic in its room (`+ROOM1-XD1` socket outlets, `-SF1` switches,
  `-EA1` lights, `-EB1` heating elements) with the part, drawn on the **installation
  page** of the protective device: a schematic page after the page of the protective
  device, made with its first device, whose outgoing connection point gets the
  interruption point `L-F5` to it (a three-pole one `L1-F5` … `L3-F5` at its three
  outgoing connection points). The page draws the phase conductors from those
  interruption points and the neutral and protective conductors from the potentials
  `N-F5` and `PE-F5` as lines along its top, each device in a column below them.
  Each device gets a cable `-W<n>` from the device before it (the first from the
  protective device, a light from the first switch of its room or the last light behind
  it), or from the device or junction box chosen (*Cable from*; parameter `from`): a
  circuit branches there. Its wires are the cores (BN, BU, GNYE; three-phase BN, BK, GY,
  BU, GNYE) of `NYM-J 3x1.5` (`5x`), or thicker where the protective device or a device
  of the circuit asks for more (current-carrying capacity under the installation
  conditions). The cable keeps its source and target (`cable.source`, `cable.target`):
  the connections of the circuit, the legs of the list and the ends of the 3D routes
  follow them, the columns of the page the tree of the cables. In a net whose wires
  belong to several cables each connection takes the cable of the wires at its own
  connection points.
- **Three-phase circuits**: a three-pole protective device feeds CEE socket outlets
  (`GEN.SOCKET-CEE-16-5P`, `-32-5P`), cooker connection boxes (`GEN.CONN-BOX-COOKER-UP`)
  and three-phase heating elements (`GEN.HEATER-SAUNA-9000`); a device with L2 or L3 is
  refused on a single-phase circuit.
- **Junction boxes and device connection boxes** (`GEN.JBOX-UP`, `GEN.JBOX-5-UP`,
  `GEN.CONN-BOX-UP`; tab *Boxes*): a junction box is a device of the circuit the cables
  of others come from; a device connection box feeds fixed equipment. A junction box is
  no load in the cable sizing: a cable ending at it carries the largest load of the
  cables starting there (by their source and target, which `place_installation`
  stores; a cable drawn by hand passes on none), computed single-phase for a
  single-phase load behind a five-core feeder.
- **Two-way circuits**: a two-way switch (`GEN.SW-2WAY-UP`) placed `from` another one
  is drawn upright in the column after it, the two travellers of their cable from the
  one to the other; for more switching points intermediate switches
  (`GEN.SW-INTER-UP`) go between them, each `from` the switch before, drawn on its page
  (refused where that page is full). A light without `from` hangs on the last switch,
  which also takes the lights placed on the switches before it; other devices fed from
  them stay. A two-way switch after a closed pair (two two-way switches) starts a circuit
  of its own, also with `from` one of the pair. The cables between the
  switches have four cores: the two travellers, and the neutral and protective
  conductor carried on to the lights. A two-way switch working alone has its spare
  traveller in *Unused connection points* (`function.unused_pins`): a connection point
  named there is not reported as open. The travellers of an intermediate switch without
  a last switch stay open. A blind switch (`GEN.SW-BLIND-UP`) has two real outputs and
  is no two-way switch.
- **Without a circuit**: data and antenna outlets (`GEN.DATA-RJ45-2X-UP`,
  `GEN.TV-SAT-UP`) and smoke alarms (`GEN.SMOKE-ALARM`, on the ceiling) are placed in
  the rooms only (`place_installation` without `breaker`; with `tag` as that device),
  shown in the site plan and listed with the items of the rooms.
- **Outside the building**: a point outside the room puts the part on the outside of
  its nearest wall at its mounting height (an outdoor socket, a facade light); devices
  in the garden go into
  an outdoor area, a room placed outside the building (`place_on_level` without a
  building).
- **What `place_installation` takes besides**: the device tag (`tag`), the mounting
  height (`height`, mm), the cable's tag, type, part, number of cores, cross-section
  and a known length (`cable`, `cable_type`, `cable_part`, `cores`, `cross_section`,
  `length`); a known length is kept (*Length known*, `cable.fixed_length`) and taken
  instead of the 3D route. `place_cabinet_device` puts the protective devices into the
  distribution board, which the circuits need for their lengths.
- **In the 3D view and the wall views** (*Insert › Outlets, switches, heating*): the
  menu chooses the protective device at its top (or *None: not into the schematic*);
  the part picked is placed with a click on a wall or the ceiling of the room in the 3D
  view (on a wall at its mounting height; Esc stops), or on the wall in a wall view,
  and goes into the schematic like *Put in*. The list of the menu is as tall as its
  parts, at least as the part shown beside it, at most a little more than half the
  window.
- **The site plan** draws the devices with the symbols of installation plans (IEC
  60617-11) in the colour of their circuit and the connections of the circuits; in 3D
  they are the parts' models (generated ones for the generic parts and parts without a
  model of their own: outlets and switches in their frames, round ceiling lights with
  their domed diffuser, recessed downlights with flange and diffuser, rectangular wall,
  panel and batten lights, emergency lights with their sign, panel heaters with grille
  and thermostat, towel radiators with their bars, infrared heating panels). The 3D
  menu *Insert › Outlets, switches, heating* has a tab *Lights* too.
- **Installation plan pages** (*New installation plan page* in the tab *Electrical
  installation* of the *Buildings* pane, a page type in the *Page properties*; command
  `add_page kind=installation_plan building=… level=…`; in the page view *Start › New
  page › New installation plan page* with the levels of the buildings that have rooms,
  and *All levels of …* for a page of every level that has none yet, command
  `add_installation_plan_pages`) print the installation of one
  level: the walls of its rooms with gaps for the doors and windows, the leaves and
  swings of the doors, the room names, the cabinets and distribution boards standing in
  the rooms (their footprint as the distribution board symbol, with their names), the
  devices with their symbols turned towards
  their wall and their tags, the connections of the circuits and a legend of the
  circuits in their colours; a symbol and a line of the legend link to the
  installation page of the circuit in the PDF export. The page has the column and row
  strips of the frame. Its scale (1 : 50, 1 : 100 …) is kept, or *Fit onto the page*
  chooses the largest that fits (written as *fitted* in the caption); ticking some
  *Rooms* (`set_page rooms=+BATH,+KIT`) centres or fits the page on them, and what does
  not fit into the drawing area is cut off at its edge. Tags, circuit colours,
  connections and room names can be switched off in the page properties (`set_page`
  with `tags`, `circuit_colors`, `connections`, `room_names`), and the tags shortened to
  some of their aspects (*Tags shown as*: full tag, location and device, function and
  device, device only, or custom; `tag_parts`: only the product aspect shows `-X1.6` of
  `=SD1+F1-X1.6`).
  The legend can be switched off or placed at the right, the left, the top or the bottom
  (`legend`, `legend_at`); a room shows its location identifier and the description of
  that identifier from the structure management, e.g. *Kitchen* (*Description* in the
  room's properties, `define_structure`), each of them can be switched off
  (`room_names`, `room_descriptions`), and the font sizes of tags, rooms and legend
  (in pt, `tag_size`, `room_size`, `legend_size`) and the sizes of the device and
  cabinet symbols (in %, `symbol_scale`, `cabinet_scale`) are set per page.
  With the select tool the page is also where the rooms are changed: a device is
  dragged along the walls of its room (onto the nearest one) or across its ceiling, a
  door or window along its wall and a wall of a room across itself, in steps of 10 mm.
  What lies under the pointer is marked, what was clicked stays marked, a door on all
  that is drawn of it.
  A door is grabbed at its gap, its leaf or the line of its swing, also where a device
  lies in the swing. Rooms that share a wall each have a wall of their own there: the
  walls on one line that touch are one wall of the building and move together.
  The change is made in the layout, so the floor plan and the 3D view follow, and it
  is undone like any other; a released or locked page is not changed.

![Installation plan page of a flat: rooms with doors and windows, devices with their plan symbols turned towards their walls, tags shortened to the product aspect](../images/installation-plan.png)

- **Heating elements** are put in the same way: panel heaters (`GEN.HEATER-PANEL-1000`,
  `GEN.HEATER-PANEL-2000`, 400 mm) and towel radiators (`GEN.HEATER-TOWEL-500`,
  900 mm) on the wall, infrared heating panels (`GEN.HEATER-IR-600`) on the ceiling;
  parts of the subgroups *Room heater*, *Towel radiator*, *Infrared heating panel* or
  with a heating element function for walls or ceilings (enclosure heaters of cabinets
  are none) (*Insert › Outlets, switches, heating*, tab *Heating*).
- **Circuits of the schematic** (read only; command `list_circuits`, report
  *Installation circuits*): each protective device of the mains up to 32 A with the
  socket outlets, switches, lights and heating elements behind it: on the nets behind
  the protective device, through switches, contacts, terminals and the main contacts of
  contactors, not through further protective devices or loads. A device counts by its
  part (one for walls or ceilings) or, without parts, by its symbol (socket outlets,
  heating elements, lamps, luminaires, installation symbols; contacts of a device whose
  letter code starts with `S`); devices placed in a cabinet are left out. The list
  shows the devices placed of each, its cables, the length and the voltage drops; a
  click on a circuit chooses its protective device.
- **Devices of the schematic placed** (*Place all* or a click on a device of the
  circuit chosen; command `place_circuit_device`): devices drawn in the schematic by
  hand are placed with a click in a room like a part (with their own part, the part
  chosen if of their kind, or the generic one of their kind, which becomes their part);
  a click on a socket outlet, switch, light or heating element placed before without a
  device tag makes that one the device. A device placed again moves; the next device
  not placed yet follows.
- **Cable length**: each connection of the phase conductors of a circuit between two
  devices, a cable (once) or a single wire, has the length of its 3D route (routing in
  the rooms, through walls and between levels, `crate::routing3d`). Until it is routed
  it is estimated (shown with `~`): from the top of the board to the device in the
  horizontal installation zone 300 mm under the ceiling (DIN 18015-3), along x and z of
  the plant, up and down in the vertical zones of the devices, up or down between
  levels, 0.3 m for each box. *Write cable lengths* (`write_circuit_cables`) writes the
  lengths (to the half metre up) into the cable list.
- **Voltage drop from the supply** (*From the supply*; `total_drop_percent` of
  `list_circuits`): per connection ΔU = k · I · L · (ρ / A · cos φ + X' · sin φ) (k = 2
  single-phase, √3 three-phase, ρ of copper at its operating temperature of the
  electrical settings, X' = 0.08 mΩ/m, cos φ 0.95), summed along the connections from
  the protective device to the farthest device. The circuit's cables carry the design
  current of its protective device (load calculation) or its rated current; the feeder
  cables from the supply to the distribution board (those the short-circuit calculation
  follows, with their lengths in the cable list) the design current of the protective
  device upstream or its rated current. The sum is checked against the limit of the
  rule sets (*Voltage drop*); the tooltip tells the feeder's share.
- **Check** *Installation circuits*: circuits whose protective device is in no
  distribution board of the layout, cables thinner than their protective device asks
  (current-carrying capacity under the installation conditions), voltage drops above
  the limit, devices of a circuit placed in no room (information); socket outlets,
  switches, lights and heating elements in the rooms that are not in the schematic
  (information).

## House connection boxes

The enclosure system *House connection box* (`house_connection`, command
`add_enclosure` with `system` `house_connection`) is the utility's box at the building
entry: glass-fibre reinforced polyester (RAL 7035, IP54) with a hinged, sealable cover
and a mounting plate, in two standard sizes (`GEN.HAK-255X415X144` for NH00,
`GEN.HAK-410X720X185` for NH2). Its cover opens in the 3D view like the door of any
enclosure. Inside go the NH fuse base (`GEN.NH2-BASE-3P-400A`, fed from below: the
supply cable comes straight up to its line side through a gland in the bottom, the main
cable leaves straight up through the top) and the PEN terminal block
(`GEN.TB-PEN-240-V`). The example `building_services` hangs one on the wall above the
cable entry, with the main earthing busbar (`GEN.MET-BAR-10`) and the lug of the
foundation earth electrode (`GEN.FE-LUG-V4A-10`, symbol *Earth electrode*) beside it.

## Distribution cabinets with component modules

A manufacturer's enclosure part that comes with its plinth says so in its data
(`Plinth: 200`): a new enclosure of it stands on the plinth, which is drawn and
exported but is no part of its own in the bill of materials (the Hager univers
cabinet `HAG.FR25S2`, 1850 mm + 200 mm plinth, five fields, protection class II).
Its mounting plate is placed by `Mounting origin: 25/12.5/20` (the top left corner
of the plate's front from the left, the top and the rear of the enclosure, mm; the
plate keeps the same distance on the right and at the bottom), as the enclosure
packages of the Rittal configurator give it ([parts](parts.md)). A plate that is not centred
also gives its size (`Mounting size: 500 x 575`; `mounting_size` of `add_enclosure` /
`set_enclosure`). A maker's enclosure
part that names its system (`Enclosure system: compact`) gets that system's walls and
data but stays the part of the enclosure; only enclosures of the built-in catalog
follow their size with the system's body.
Distribution systems build the cabinet from component modules: a module the device
stands on is an accessory mounted *under the part* (`HAG.UE31E1B` under the NH1 fuse
switch disconnector `HAG.LT153`, `HAG.UE31SS400` under the current transformers), so
the device takes the module's footprint and depth and the part sits in front of it.
The example `pv_transformer_metering` builds such a cabinet field by field after a
real one: connection point zone and surge arrester, consumption metering with NH1
isolation on the busbar, transformer module above it, voltage paths and load break
switch (power flows upwards through the field: the conductors run from one device
straight into the next), the NA protection, the generation metering below the coupling
switch and the busbars of the feeders; lifting eyes in the roof, the cables of the
consumers through the bottom, the supply from below; the two meter cabinets of the
distribution system operator with their test terminal blocks beside it. Cable entry
flanges (part subgroup `Cable entry`, a membrane taking several large cables, such as
the univers FZ402) are ways in for the 3D routing like cable glands. The example
`industrial_main_distribution` bays two univers cabinets, open to each other, into the
main distribution of an industrial plant: the aluminium supply cables on busbar
terminals and through an entry flange in the bottom, the transformers of the metering
in the supply busbar, a 185 mm busbar system through both cabinets with vertical NH
fuse switch disconnector strips, the current transformers clipped in behind the
measured ones, the coupling switches of the NA protection fed from busbar terminals.
Neither has cable ducts: every conductor in them is laid by the 3D routing, so the
high currents run over the bars and only what can be bent with its radius is a wire.

## Meter cabinets: the wizard and the rules of the grid operators

*File › New › Meter cabinet wizard…* (also on the welcome page) plans a meter cabinet and
its distribution from a few answers and creates the project. It asks, step by step:

- **Location:** the country, the address of the site and the grid operator. The postcode
  or the town suggests the operator, else the one serving most places of the postcode's
  region; the rules that apply there are shown with their documents. An operator missing
  from the list is entered by name: the project gets a profile of its own for it with
  the national rules.
- **Building:** single- or two-family house, apartment or commercial building, the
  number of units, a meter for the general supply, a heat pump, charging points and a PV
  system, each on the household meter or on a meter of its own.
- **Manufacturers:** one for each role: the cabinet system with its panels (generic,
  Hager univers Z, Striebel & John), the selective main circuit breakers, the circuit
  breakers and residual current devices, the surge arrester. A role a manufacturer
  cannot fill takes a generic part and the summary lists it.
- **Cabinet:** rows, meter mounting, the rating of the selective main circuit breakers,
  a media field; the front of the cabinets is drawn as it is planned.
- **Circuits and summary:** the single-phase circuits of a unit, the module spaces to
  keep free, the meters with their parts and the notes.

The wizard first works out what the installation needs without a manufacturer: the meter
places and how the meters are mounted, a selective main circuit breaker before each
meter, a main switch after it where the rules ask for one, transformer-rated metering
above the limit of direct metering, the circuits behind residual current devices and the
module spaces they take. Then it looks for the parts in the catalogs of the chosen
manufacturers. The circuit breakers of the circuits (not yet the selective main circuit
breaker) are chosen by the short-circuit current of the supply:
one of the manufacturer that breaks it, else the manufacturer's best one, which the check
reports. The project gets a cover sheet, the single-line diagram, the main supply with
the meters, a page per residual current device, the cabinets with their meter,
distribution and media panels (the selective main circuit breakers on the busbar of the
connection room before the meter, the main switches on the rail of the connection room
after it, the distribution devices on the rails), bill of materials and device list.

The rules come from profiles: a national one (Germany: VDE-AR-N 4100 and the TAB 2026)
and one per grid operator on top of it, with their documents, the day they were last
compared with them and whether they were read in the documents themselves. The country,
the grid operator and the site of a project are in *Project properties* (*Grid
connection*). The check *Grid operator rules* compares the meter cabinets with them:
meter mountings, connection point zone (APZ), room for additional devices (RfZ), meter
wiring, selective main circuit breakers, main switches, surge arrester,
transformer-rated metering, network system and the free module spaces. Its messages name
the profile; a profile not compared with its documents says so. The bundled profiles are
a starting point, not a replacement for the documents of the grid operator. The wizard
says so on its first and its last step: you are responsible for the correctness of the
rules, of the operators suggested for a postcode and of the part data; check them
against the current documents of the grid operator and of the manufacturers.

A company adds its own profiles as JSON files (`import_grid_profiles`; one profile or a
list, in the place of a bundled one of the same id) and shares them on the parts server
as the library `grid_operators`. A profile also carries rules beyond its fixed fields as
rule-set checks (`checks`, written as in a customer rule set, for example of scope
`Enclosure`); the check *Grid operator rules* runs those of the national profile, then
those of the operator. Commands: `grid_settings` (with `operator_name` for an
operator without a profile), `grid_operators` (also by postcode or town),
`grid_requirements`, `import_grid_profiles`, `export_grid_profiles`, `module_fill`,
`parts_company_forms --library grid_operators`, `plan_meter_cabinet`,
`generate_meter_cabinet`; the command line starts a project with `new_project --wizard`.

## Mounting planes

Beside its mounting plate, its door and its walls a cabinet takes **mounting planes**:
sheets inside it that carry devices, mounting rails, cable ducts, busbars and cutouts on
both of their sides (*Layout space › View › Mounting planes*, the section *Mounting
planes* in the properties of the enclosure, commands `add_mounting_plane`,
`set_mounting_plane`, `remove_mounting_plane` and `list_mounting_planes`).

- A **plate on stand-offs** stands in front of the face it is parallel to (the mounting
  plate, a side, the rear wall, the roof or the bottom) at the distance of its
  stand-offs. They stand near its corners and along its edges no more than 500 mm
  apart and are in the bill of materials: the M6 stand-off of the catalog as long as
  the distance (`GEN.STANDOFF-M6X50`, 10 to 200 mm) unless another part is set. Their
  M6 holes are in the drilling pattern of the face under them and in that of the plate.
- A **partition** is fixed to the walls around it and divides the cabinet: a sheet
  parallel to a side between two compartments, or a shelf parallel to the bottom.
- A **barrier** is a cover of insulating material that separates like a partition, a
  shroud in front of busbars or a cover between terminals; the 3D view draws it in
  amber.
- A **swing frame** is parallel to the front and hinged at its left or its right edge.
  The check reports a frame that cannot swing out because its free edge, or a device on
  its back, would hit the side of the cabinet. *Layout space › Show › Swing frames out*
  swings the frames out of the open cabinet in the 3D view, with what is mounted on
  them and their wires up to the hinge.
- The tools *Layout space › Draw › Plate on stand-offs*, *Partition*, *Barrier* and *Swing frame*
  place a plane with the mouse: in the 3D view a click on the mounting plate, a wall,
  the roof or the bottom of the cabinet puts the plane in front of that face (its
  outline follows the pointer), in a front view a click puts it parallel to the face
  shown. A click on the sheet of a plane in the 3D view selects it and shows its
  grips: the square in its middle moves it along the face it is parallel to, the grip
  in front of it sets its distance and the grips on its edges its size, in steps of
  the snap grid; *Del* removes the plane with what is mounted on it.
- Each side of a plane is a face of its own with its front view, seen onto the sheet
  like the mounting plate (*from the front*, *from behind*, *from the left*, …); on the
  command line the sides of the first plane are `plane1a` and `plane1b`. Everything the
  mounting plate takes works there: devices snap onto rails, the tools draw rails,
  ducts, busbars and cutouts. The items keep their place on the sheet when the plane is
  moved or resized and go with it when it is removed. The view of the face a plane is
  parallel to shows its outline dashed, with its name; the view of a side shows the
  wires and cables that run at that side.
- The sheet is drawn in the 3D view and exported with the cabinet, its cutouts as
  openings. It is one sheet of the drilling pattern and of the NC data (`plane1`): the
  holes and cutouts of both of its sides, those of its back mirrored.
- The check reports a plane that reaches outside the cabinet, planes that run into each
  other, an item of another face that reaches into a sheet, a device too deep for the
  room in front of its side or too close to the edge of the sheet, and a plane in the
  service space of a device on the mounting plate.
- **Wires and cables** to a device on a plane are routed in 3D from connection point to
  connection point: round the edge of the sheet or through a cutout in it, never through
  the sheet or a stand-off, and in the cable ducts of the plane, the mounting plate and
  the walls. Their lengths are those of these ways. A wire or cable between a swing
  frame and the cabinet is led past the hinge of the frame and gets a loop of 150 mm
  there; where there is no room beside the hinge the routing says so. A wire from the
  door to a plane runs along the door and over its hinge like every wire of the door,
  and from the mounting plate on through the space to the plane. Wires between two
  devices on the mounting plate are laid as before.

Planes are parallel to a face of the cabinet; rooms and open mounting assemblies have
none. A project with mounting planes is written in the newest file format, which
versions before them cannot read. The example
*Cabinet with a plate on stand-offs* shows a relay on a plate in front of the mounting
plate with the wires between the two levels.

## Internal separation (IEC 61439-2)

The partitions and barriers of a cabinet divide its inside into **compartments**: the
spaces between their sheets and the walls. A sheet that does not reach a wall or another
sheet, or a cutout in it, leaves a gap that joins the spaces on both sides. The front
views draw the partitions and barriers seen edge on as solid strips. A busbar system, a
device or a terminal is in the compartment of the middle of its box; a device on a
busbar system may reach through a partition or a barrier, its own housing closes the
opening.

The section *Mounting planes* in the properties of a cabinet sets its **form of internal
separation** (IEC 61439-2, 8.101) and shows the number of its compartments; on the
command line `set_enclosure` takes it as `separation` (`1`, `2a`, `2b`, `3a`, `3b`, `4a`,
`4b`, empty: not declared) and `list_compartments` lists the compartments with what is
in each. Each cabinet of a line-up is a section with a form of its own.

| Form | Separated |
| --- | --- |
| 1 | nothing |
| 2a | busbars from the functional units |
| 2b | busbars from the functional units and the terminals |
| 3a | busbars from the functional units, the units from each other, the terminals from the units |
| 3b | as 3a, and the terminals from the busbars |
| 4a | as 3b, the terminals of each unit in its compartment and apart from those of the other units |
| 4b | as 3b, the terminals of each unit in a compartment of their own |

A **functional unit** is found in the schematic: the circuit breakers, fuses, switch
disconnectors, residual current devices and main contacts joined by the conductors of
their main circuit (not by the bars), as far as one of them sits on a busbar system or is
connected to its conductors. A terminal belongs to the unit whose conductors it carries;
terminals are the devices all of whose functions are terminals. The check *Internal
separation* reports every busbar system, device or terminal in a compartment the form
does not allow, at the item on the mounting layout page of the cabinet.

The example `industrial_main_distribution` declares form 2b for its cabinet `+HV2`:
barriers enclose the distribution busbar, the NH strips reach through the front one,
the meters and terminals above and the residual current devices below are outside.

## 19-inch racks

The enclosure system *19-inch rack* (`rack19`, *Layout space › New enclosure*, command
`add_rack` or `add_enclosure` with `system` `rack19`) is a frame with a perforated door
and two pairs of 19-inch mounting rails (IEC 60297) instead of a mounting plate; its
standard sizes run from a 12 U wall rack to 47 U, and the rails are a part of the bill
of materials (`GEN.RK-RAIL-42U`). Its rack units (1 U = 44.45 mm) are numbered from the
bottom beside the rails in the front view and on the mounting layout page.

- **19-inch parts** are as wide as a 19-inch panel (482.6 mm) and a whole number of
  units high (technical data `Rack units: 2`): the catalog has a network switch, a
  patch panel, a PDU, a server, a UPS, blank panels, a shelf and a cable management
  panel. *Insert › 19-inch part* mounts one in the highest free units of the rack shown
  (command `mount_in_rack` with `unit`, counted from the bottom); placed or dragged,
  devices and parts snap onto whole units, centred, their front panel on the front
  rails, and are held by the rails (no holes in a plate).
- Units taken twice are collisions; the check reports 19-inch parts outside the units
  and, as a hint, other parts on the mounting level (they need a shelf or a mounting
  plate). Report *19-inch rack elevation* (and `list_racks`) lists the parts of every
  rack from the top with their units and depths, and the free units.
- **From the rear:** with the rear wall of the rack shown (*Layout space › View › Walls
  › Rear wall*), *Insert › 19-inch part* mounts the part on the rear rails (command
  `mount_in_rack` with `side` `rear`): its panel on the rear of the rear rails, its body
  towards the front. The view of the rear wall shows the rear rails with the rack units.
  The units of the two sides are taken apart; parts of both sides that meet in the
  depth of the rack are collisions, and the rack elevation lists the rear after the
  front. Mounting rails and cable ducts for the rear go on the rear wall, on the side
  walls or on a mounting plane.
- Racks bay into line-ups and stand in rooms like other cabinets.

## 3D routing

Cables, tubes and (optionally) wires are routed through the line-up: in cable ducts,
along routing paths drawn over the mounting plate, or freely around the devices;
segregation of the classes power, control, signal and fluid, routing reservations, bend
radii, cable bundles with their branches, shield terminations (shield clamp rail,
pigtail) and their checks; routes can be frozen for production and stay as they are
until they become invalid.
A routing path or reservation selected in its list shows grips in the front view of the
mounting plate: the corners of a path, the corners and edge middles of a reservation.

A routing path joins the cable ducts of the mounting plate that it lies in or comes within
5 mm of (in height too), and other paths it meets. Ducts and paths then form one network:
the wires and hoses that run in ducts take a path from one duct to the next, where its kind
and classes allow them, and wire lengths and duct fill follow every change. They still leave
their devices into a duct, not into a path. A path can be *closed*: nothing is routed along
it, cables in 3D included. A *set length* counts for the wires and hoses instead of the
length drawn; cables routed in 3D keep the length drawn. The command `edit_routing_path`
changes a path.

**Routing rules for a wire.** A rule leads a wire through chosen cable ducts and routing
paths of the mounting plate, or round them. The rules are one ordered list in the project
(roadmap 2.27):

```
1  wire -K1:2 -> -X1:1    through duct B
2  wire -K1:4 -> -X1:2    avoid duct A, through path "P1"
```

The wire runs through the ducts and paths of its rule in their order, and the routing lays
what is between them; it counts in the duct fill there. The order of the list is the
priority: rules that do not disagree all apply, and where two disagree the higher one wins.
Closed paths and the classes a path refuses hold for every wire, whatever a rule says. A
rule names ducts and paths by their ID and follows a renamed device. A step whose duct is
deleted, or that no way of the wire passes, is skipped: the other steps still hold and the
check *Routing rules* names the step and the reason. A wire led by a rule keeps to the ducts
when wires are routed in 3D, and its control points are not used. Cores of a cable, wires
on the door alone and wires of a cabinet without cable ducts are not led. The commands
`add_route_rule`, `edit_route_rule`, `move_route_rule`, `remove_route_rule` and
`list_route_rules` write and list the rules.

**General routing rules.** A rule can also apply to a potential, a class (power, control or
signal), all cables or all wires, and then holds for what is added later too:

```
1  wire -K1:2 -> -X1:1    through duct B
2  potential 24V          avoid duct A
3  class signal           avoid duct C
4  all cables             through path "cable entry"
```

They stand in the same list, and its order decides here as well: the wire of rule 1 would
take duct A if rule 1 said so, although it carries 24 V. A rule concerns what runs through
the line-up of cabinets (or the room) its duct or path is in, and nothing elsewhere. A
potential is the one the wiring shows, and a cable belongs to it when all its cores carry it.
Cables follow these rules in the 3D routing. Wires and cables with control points, or that
follow another route, are not led by general rules, and a frozen route stays as it is until
it is released; hoses are not led at all. The check names each step that is skipped once for
each reason, with the first wires and cables it is skipped for.

**The network and the rules in the editor.** Layout space › Show › *Routing network* draws the
cable ducts and routing paths of the mounting plate as a network, in the front view and in the
3D view: each stretch in the colour of its load, the junctions, and closed paths in red. The
way of the selected wire is marked in the front view. The properties of a wire say which rule
decided its way; *Lead through* and *Keep out of* put it on another one: choose a duct or path
in the menu or click it on the mounting plate, and the wire gets a routing rule at the head of
the list. The enclosure properties list the *Routing rules* in their order, to be moved,
removed and given further steps, with what could not be followed; *New rule* adds a general one.
**Door crossings.** A door leaf can hold crossings: the places where wires, cables and tubes
are to cross its hinge, several for each leaf, for example the cables at the bottom and the
wires in the middle. A crossing has its height at the hinge, its width, the length of its
loop, what it is for (wires, cables, tubes or any) and the classes it admits. The commands
`add_door_crossing`, `edit_door_crossing`, `remove_door_crossing` and `list_door_crossings`
write and list them, and the check *Door crossings* reports one that reaches beyond its leaf,
overlaps another one or whose leaf is gone. When the leaves of the door change, a crossing
keeps its hinge. So far they are only stored and checked: wires,
cables and tubes still cross the hinge as without them (roadmap 2.27).

The wires of a cabinet with cable ducts on its mounting plate run through the ducts
(layout setting *Route wires in 3D* routes them like cables instead). In a cabinet
without cable ducts, and in a room, there is nothing to lay them in: every wire is
routed in 3D from connection point to connection point. It leaves each connection
point straight on in the direction the point gives, as far as its bend radius, and
comes into the other one against the direction that one gives, never past it and back
(through
the box of its own device where the point lies inside it, such as the terminals of a
switch on its module, never through another device that stands right before the
point), keeps half its thickness clear of everything, bends with its
radius only, and keeps apart from every other route and from itself (where its ends
lie too close for its bend radius it runs round in a loop that never comes back
across or alongside its own way, the bends at its corners and the nozzle it comes out
of; where there is no such loop it is not routed); routes come together only where
they come up to the same device (and where thin ones are tied into a bundle, see
below), and there they lie side by side: a route never runs
across another one it comes together with (it may only on its own way out of a
connection point, or where it comes up to the device the other one ends at, and goes
round it there too where that costs little). The straight way out of every connection
point and cable entry stays free until its own route is laid, so that no other route
runs across a terminal, and only a route out of a connection point right beside it
shares it. Of the wires of a cabinet as thick as each other the shortest is routed
first: between two devices the inner conductors lie nearest to them, the outer ones go
round them. A wire that finds no such way is not drawn: it is reported as an error
(*… cannot be routed: no way that keeps half its thickness clear of everything and
bends with its radius of … mm*). The usual causes are a conductor too thick for the
room between its ends (a busbar cross-section drawn as a wire: mount the devices on a
busbar system instead), connection points that face away from each other, a
terminal strip right below a switch, or two ends closer to each other than the bends
between them need (a cable entry right below the box it leads into, two fittings one
above the other with their ports on their sides). The messages pane jumps to a connection point of
the wire or cable, and the 3D view shows a red note with the reason at each of its ends
in place of the route.

Where there is no cable duct, thin wires and cables are laid like a wiring harness. A
cabinet without cable ducts on its mounting plate and without routing paths, and a room
without cable trays and routing paths, has nothing to lay them in: there a wire or
cable no thicker than a quarter of a cell of the routing grid (6 mm in a cabinet, 12 mm
in a room) that goes the same way as one laid before it comes over to it and runs with
it through the same cells, tied to it with cable ties. A step along such a bundle costs
little more than one through a cable duct, so the later wires follow the first ones and
branch off where their ways part; a route joins a bundle along it and leaves it along
it, never through it. A bundle has the room of all its wires (it keeps half its
thickness clear of everything like a single route), grows no thicker than a cell and a
third and holds no classes that keep apart (power and signals); thicker conductors and
tubes are tied to nothing and keep a way of their own. In a cabinet a step along the
mounting plate (its back) and along its side walls costs a fifth of one through the air
in front of the devices: wires and cables keep to the back and the sides where their
ends and their bend radii allow it. Clearances and bend radii are those of every route.
The 3D view lays the wires of a bundle on lanes in a square, as many as run through it
at once (one that leaves frees its lane for the next); a wire keeps its place round the
corners of the bundle, lies on the side it leaves to and comes onto its lane from its
connection point on a slanting piece behind its ferrule. Cable ties are drawn round the
bundle, clear of its bends and no further apart than 150 mm (300 mm in a room); the
bundle list gives their number for each bundle (*Cable ties*), `list_routing` as
`cable_ties`. Cabinets and rooms with cable ducts are routed as before.

The routing works on a grid (25 mm in a cabinet, 50 mm in a room); a connection point
lies where it lies. The 3D view draws a route straight out of its connection point:
its first corner lies on that line, the stretch after it leans over or comes back onto
the grid on a slanting piece, short stretches in between are moved along. Where the
way straight out of a point is barred and the route starts from the cell beside it, it
needs room there for an S-bend of its radius onto that line (or to lean over to it),
otherwise it is not routed. Ways that run together lie side by side on lanes; a way
changes from lane to lane on a slanting piece of a stretch, never in a step at a
corner, and a jog too short for the bends of its two corners is drawn as an S-curve of
the bend radius. A cable ends on the bend of the corner before its cores part where it
is cut there; the cores part within the box of their ends, and a core to a terminal
behind others of its strip (one above the other on the bars) passes them in front of
the device. Where two routes still cross each other right at a device they both come
up to, the view lifts one over the other more sharply than their bend radius allows.

A cable between two cabinets that stand in no common room is routed in each of them to
one of its cable entries (a note tells that the way between them is not part of the
layout); every cable takes an entry of its own where there are enough that fit it. The
cables through one cable entry flange go through its membrane (part data `Cutout`)
side by side, each at a place of its own, the cable's thickness and a centimetre
apart: the free place nearest to where the cable heads, the middle where none is free.

Between rooms, a route passes the wall penetrations, shafts and links between
buildings that join them, through as few of them as possible: through the first room
to a penetration, through the rooms between, through the last room to its end (its legs
per room and cabinet in the routing list); its length includes the ways through the
walls, shafts and links. Without such a penetration the route
stays unrouted (*no wall penetration leads from room to room*). A route from a device
of a room to the outside of the building ends at its nearest building entry, also from a
device in a cabinet standing in the room (through the cabinet's gland and the room); of several
wall penetrations joining the same two rooms the route takes the one with the shortest
way.

In a room, routes run through its free space: around its walls, inner walls, the
cabinets standing in it and the swing of its doors, preferring its cable ducts and pipe
runs. Running horizontally through the open space of a room, more than 300 mm from its
walls, its ceiling and what stands in it, costs ten times as much: pipes and cables
keep to the walls and the ceiling and drop straight to a device standing in the room.
Cables and pipes turn only after half their bend radius straight on (where there is
such a way); of the ways that cost about the same, a route takes one whose bends keep
their distance (a short stretch first or last). A route between a cabinet and a device in its
room (or two cabinets of one room) runs in legs: through the cabinet to a cable gland on
its roof, sides or rear (one of its own cabinet first, otherwise of the line-up; without
one through the middle of the roof, which is reported), then through the room. A cable
gland takes one cable: the free one whose clamping range fits the cable, nearest to
where it heads; a cable entry flange takes as many as have places along its membrane.
A cable that finds every gland of its cabinet taken is not routed and reported as an
error (*… every cable gland of … is taken by another cable. Add a cable gland for it*).
A junction box of a maker marked as an enclosure (part data `Junction box enclosure:
yes`, the Spelsberg Abox) is placed on a wall as an enclosure of the room, its rear on
the wall, its middle at the mounting height, with a WAGO 221-415 splicing connector
inside that becomes the device of the schematic (the cables of its circuit run into
the box). In the 3D view a click on the inside of a wall or the ceiling of a room places
a part there: within 200 mm of its mounting height at that height (its installation
zone), farther off at the height clicked; the part is shown see-through where it would
go while the pointer moves.
With *Add cable glands for new cables* (enclosure properties, `set_auto_glands`; on by
default), after every change of the cables or the schematic, a cable that leaves a
cabinet for a device outside it and its line-up and finds no free gland it can pass
gets one: of polyamide, the smallest whose clamping range takes the cable, in the first
free place from the middle of the face. A cable to a device in the room the cabinet
stands in gets it in the roof (it can only leave through the roof, the sides and the
rear, see below; a cabinet hanging on a wall in the bottom), a cable into the field in
the bottom. Where that face is full, the gland goes into the next face the cable can
leave through: the bottom or the roof, then the left and right sides and the rear
(not a side against the next enclosure of the line-up, nor the sides of an enclosure
less than 150 mm deep, whose wires would find no way to them; not the rear of one
hanging on the wall or standing against a wall of its room, and its bottom for a cable
into the room only towards a place below the cabinet's bottom with its plinth, as the
routing leaves it: the device in the room or in a cabinet standing there, else the
first wall penetration on the way to its room; a device on the roof is above). A
cable that finds no free place on any of them gets none and is reported (by *Add the missing ones* in the status
line, as `glands_missing` of a command and `missing` of `add_cable_glands`, each with
the cabinet and why): make room or add a cable entry flange. A gland deleted by hand
stays deleted until the cables change; *Add the missing ones* (`add_cable_glands`)
adds a gland for every cable that has none, also with the option off. A cabinet with a
cable entry flange gets none. A
cabinet hanging on a wall (its bottom above the floor) is also left through a gland in
its bottom: below each such gland a shaft down to the floor and out to the front of the
cabinet stays free for the routes. Frozen, such a route keeps its legs.

**Control points.** A wire, cable or tube is led another way by control points:
right-click its route over the mounting plate, on a wall of a room (the front view of a
room shows the routes seen from the face, its wires too) or in the 3D view and choose
*Add control point*; the point goes onto the surface the route runs over there (a face
of the enclosure, a mounting plane, a slot in the wall of a cable duct), numbered along
it. A right click keeps the wire, cable or tube selected where it runs there: in a cable
duct, where wires lie on top of each other, click the wire first (again for the next
one), then right-click it. A wire with control points is routed in 3D from connection
point to connection point like a cable (one laid in the cable ducts leaves them),
without them it goes back to the ducts. The wire of a device on the door is led along the
door by control points there, and through the cabinet by those in it: between them it runs
in a loop round the hinge, at the height of the last point on the door, long enough for
the door turned right round. With *Work out the loop at the door hinge* in the routing rules
(`hinge_loop` of `routing_rules`, off in a new project) every wire to the door runs straight
out of its connection point there and in such a loop; without it the loop of a wire not
laid by hand counts as 150 mm. A cable to a device on the door runs along it and over the
hinge in the same way, through the cable ducts there, and its sheath can be stripped on the
door. In the 3D view the points on the door are set, added and dragged on it while it is
open. Points in the cabinet are not possible where it runs on into
another enclosure (the routing reports an error for it). Drag a control point to move it: in the front view on the face
shown (it keeps its distance from the face), in the 3D view over the surfaces under the
pointer. A control point free in space (given by a command without a face, or in a
project from before) moves parallel to the screen, and a route with such points only is
searched from its start through every control point in order to its end: each point is
passed at the middle of its routing cell, the route runs on out of it the way it came
in, keeps half its thickness clear of everything and apart from the other routes, bends
with its radius only and does not come back to itself. Where that is not possible (the
point lies in a device or outside the enclosure, no way to it keeps clear and bends with
the radius, the points leave no room for the arcs of the bends between them, the way
comes back to itself, or the point lies in no cabinet or room the route runs through)
the routing reports an error naming the control point, draws it in red and lays the
route without its control points until it is moved; the status line tells whether the
route is led through its control points or why not. Only the route whose control points
changed is searched again at once, among the other routes where they lie (an arc runs
round its control point meanwhile); the whole routing follows in the background. A point
given on a corner of the route goes back along it by the bend radius, and the way back
from a point keeps clear of the way there (in a cable duct it may cross it). Right-click
a control point to remove it or all of them (also in the properties of the route or
wire). A route with control points is not frozen. Commands `add_control_point`,
`move_control_point` and `remove_control_point` (points in the coordinates of an
enclosure; a wire by `from|to`, its connection points); `list_routing` lists them.

**Routes laid by hand.** What has no control point and follows nothing is laid by the
automatic routing; what is laid by hand goes before it, and the other routes make room.
This holds for wires, cables, pneumatic hoses and hydraulic pipes, in cabinets and in
rooms. *Layout space › Routing › Route by hand* sets the control points one after the
other, in the front view and in the 3D view: select the wire, cable or tube (or click it
first), then click the surfaces it passes.

- **On a surface:** a control point lies on a face of the enclosure, on a mounting plane,
  on the floor of a cable duct or in a slot of its wall, and goes along when the plane or
  the duct is moved. The slot a route enters a duct through next to its device goes along
  when the device is moved along the duct. Over the wall of a duct it snaps into the slot nearest. The 3D view
  draws the route where its control points lie; the routes laid by the program make way
  for it. Out through the side of a duct it rises over the closed rim of the wall.
- **Between two control points** the route runs in right angles with two bends at most,
  keeps its bend radius and stays clear of the devices. With *Layout space › Routing ›
  Slanted* (or *Slanted stretch* in the context menu) a stretch runs straight at any
  angle instead. Where a stretch finds no way like that, the automatic routing lays this
  stretch only, it is drawn in orange and the routing reports it; a control point that
  lies in something or too near an end of the route is left out and reported.
- **By hand and automatic in one route:** with *Layout space › Routing › Automatic stretch*
  (also in the context menu) the automatic routing lays the stretch between two control
  points, through the cable ducts where there are some, and takes the route over again on
  every stretch set like this. By hand before and after it, as often as needed, in the
  cabinet and on the door. A dashed line marks these stretches while the route is selected.
- **Rays:** from the control point selected rays go out along the axes of the enclosure.
  Near one of them the pointer is caught and the point moves exactly along this axis, in
  the 3D view also away from the surface.
- **Grid:** control points snap to a grid that all faces of an enclosure and both views
  share, so routes can be laid parallel to each other. Its distance holds for all routes of
  the project: 2 mm, or as set under *Routing rules › Control point grid* (0: none). In the wall of a cable duct
  the slots take its place; along a ray the point stays in line with the one it comes from.
- **Keys:** the arrow keys move the control point selected by one step of the grid in the
  plane of its face, with Shift by five, in the wall of a duct from slot to slot. Delete removes it.
  While laying, Backspace takes the last one back, Enter or Esc ends the tool.
- **Back to the automatic routing:** *Layout space › Routing › Route automatically*
  removes the control points and what the route follows.

**Following another route.** *Layout space › Routing › Follow a route* (also in the
context menu) lays the wire, cable or tube selected beside the one clicked: it goes over
to it, runs beside it on the nearest free lane and leaves it near its own end. When the
other one is laid another way, it goes along. A route can follow one that follows
another one itself, but not in a circle. When the route
followed is deleted, the first of those that followed it takes over its control points
and the others follow that one; undo brings everything back. A wire that follows one in
the cable ducts takes the same ducts. *Follow … from here* and *Follow … up to here* in the
context menu let a route run beside the other one on a part of its way only. The two places
are control points that can be moved like the others; they lie where the other route comes
nearest to them, also when it is laid another way. Control points added before and after
them are its own.

A route can follow several others one after the other, or the same one several times:
*Follow another route from here…* and *Follow another route up to here…* ask for a click on
the other route, where this one goes over to it or leaves it. What lies between two such
parts is laid automatically, or by hand through control points added there. A control point
added on a part beside another route ends the following on this part only: it keeps its way
as control points. *Do not follow … here* hands this part to the automatic routing, *Stop
following* turns the whole way into control points. A wire or cable to the door can follow another one along the
door, in the cabinet or both.

Commands: `add_control_point` and `move_control_point` take `face` (and `z`, how far the
point is lifted off it) or `duct` and `side`, `add_control_point` also `before` and `slant`; `set_route_slant`
changes a stretch, `set_route_automatic` hands one to the automatic routing or takes it
back, `follow_route` lays a route beside its `leader`, all its way or `from` and
`to` a point (its own control points before and after stay), with `also` as a further part
beside the routes it follows already, and without any of them stops it. `show_route` tells how one route runs, corner by corner, with the faces and cable
ducts its points can lie on; `lay_route` lays it through a list of `points` in one step,
with `followers` beside it, on the control point grid unless `exact`. Each of these
commands answers with the `route` that came out: its length and way, `missed_points`,
`automatic_stretches`, `in_front` (points on a face where a device stands: the route
passes in front of it) and the `problem`. `list_routing` with `by_hand` lists only the
routes laid by hand and those that follow another one; `ways` adds the way of each. A
wire is named by its ends in either order or by its number.

A wire or cable the automatic routing finds no way for can be laid by hand too. Where it
has no room for its bend radius, or only a long way round, it is laid with a smaller one and a message tells which
(`laid_radius_mm` in the answers of the commands). Where a stretch keeps going a long way round because the bends at its
control points have no room on the short one, a message names that stretch.

**Stripping a cable.** A cable too thick for the slots of a cable duct can end before the
device: *Strip the sheath from here* in the context menu of a cable ends its sheath where it
was right-clicked, at the end of the cable nearer to that place. From there its cores run one by
one to their connection points, in their colours, through the slots too. They leave the sheath the
way the cable comes and bend behind it. Each can be laid by hand and follow another route like a wire. The same entry at another place moves the end of the sheath, *Sheath up to the
device* takes it back. The length stripped is that of the longest core with the reserve of a wire,
rounded up to the cut length step of the wires (1 cm unless set otherwise); it belongs to the cut
length of the cable. A message names the cables that are thicker than a slot they run through, and
shielded cables without a clamp rail near the end of their sheath. Where the cores of a cable go
to several devices at one end, each runs to its own once the cable is stripped there; not
stripped, the cable ends at the device most of its cores go to, and a message names the
connection points of the others. Command:
`strip_cable` with `key`, `end` (1 or 2) and `point`; without a point it takes the stripping back.

**Layers in the cable ducts.** The wires lie in a cable duct as high as they come through its
walls. With *Fill cable ducts from the floor up* in the routing rules (`fill_from_floor` of
`routing_rules`, off in a new project) they lie on its floor, row on row; where a route goes
through a wall of the duct, it rises over the closed rim there. *Layer in
the cable duct* in the context menu of a wire, cable or tube puts it *To the bottom*, *To the top*
or, *Under another one…*, under the one clicked next; *Automatic* takes that back. A
duct with such a route in it is always filled from its floor up. Every layer begins a row of its own as long as the duct is deep enough for all of them; in a fuller duct
only the order stays. The layer applies in all ducts the route goes through and stays when it is
laid another way. Routes with control points lie where those are and have no layer. Command: `stack_route` with
`place` (`bottom`, `top`, `under` or `over` with `other`, `automatic`).

**Flush-mounted in rooms.** Every cable, wire and tube is laid in rooms *surface-mounted*
(as above), *flush-mounted in the wall* or *flush-mounted in the floor*: as the routing
rules say (*Laying in rooms*, command `routing_rules` with `laying`) or as set for it
(route properties › *Laying in rooms*, command `set_laying` with its key). Flush-mounted
it runs through the room in slots in its walls, *Slot depth* (30 mm unless set
otherwise, `slot_depth`) behind their surface less half its thickness, along the middle
lines of the **installation zones** (routing rules › *Installation zones*, command
`installation_zones`): horizontal zones above the floor and below the ceiling, cut where
doors and windows are and joined round the corners of the room, vertical ones beside
the corners, doors and windows. A device on a wall is fed straight up or down from the
nearest horizontal zone (or sideways from a vertical zone it lies in); a free end (a
cable gland on top of a cabinet) goes to the nearest wall first. In the floor the line
goes straight down the wall (or, low above the floor, straight down) and *Depth in the
floor* (60 mm, `floor_depth`) below its surface along the zone in the floor. The zones
are those of DIN 18015-3:2016 unless changed (*German zones (DIN 18015-3)* resets them):
ZW-o 150 - 450 mm below the ceiling, ZW-u 150 - 450 mm above the floor, ZW-m 1000 -
1300 mm above the floor for rooms with worktops (off), ZS-t / ZS-f / ZS-e 100 - 300 mm
beside doors, windows and corners, ZD-r 200 - 500 mm from the walls in the ceiling
(shown, not routed through) and ZF, the same in the floor (the standard has no zones in
the floor). A route the zones do not join stays unrouted (*no way through the
installation zones*). *Show › Installation zones* shows the zones see-through on the
walls in 3D and in the views of the walls, the one in the floor in the floor plan; *Show
› Open walls and floors* sees through the walls and floor slabs in 3D, like *Open cable
ducts*, to show the flush-mounted lines in them.
Hoses, tubes and pipes end at the nozzles of the generated models of their devices (the
suction and the pressure nozzle of a pump, the nozzles of a vessel, both ends of a valve
or a fitting, the outlets of a manifold): the route comes to a point twice as far out of
the nozzle as the pipe is thick (at least 30 mm) and goes on straight into it. A valve,
meter or check valve in a pipe is taken as mounted the way round that brings both of its
pipes nearer to where they come from.
The example `pump_room` shows floor-standing pumps, a pipe run and the routes.

In a schematic, the context menu of a placed device shows it in the panel layout (its
cabinet's mounting plate or door, the wall or floor plan of its room) or in the 3D view
with the camera close to it (*Show in panel layout*, *Show in 3D view*).

The routes are part of the project's analysis. When a project is opened its analysis is
built in the background: the editor shows a window with the step it is at (netlists,
connections, panel wiring, 3D routing with the route it is at, duct fill, checks) and
shows the project once it is ready.

The routed panel is the input of the [wiring and mounting assistants](workshop.md) and of
the 3D exports (glTF, STEP, IGES, IFC, JT, Parasolid, SolidCraft; see
[output and data exchange](data-exchange.md)).
