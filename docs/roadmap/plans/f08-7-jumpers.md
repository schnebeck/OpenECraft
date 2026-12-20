# F08.7 Jumpers: plug-in, level and PE, and their reports

Follows 2.21 (jumpers are links between terminals). Roadmap rows F08.7, with parts of F08.3 (PE terminals), F08.4
(the part of a jumper) and F08.14 (jumpers in the reports).

## What there is

A jumper is a chain of `strips[].links`, each with two ends (symbol and point) and a `kind`: plug-in, saddle, wire or
busbar. Numbers are derived in strip order, the netlist joins the terminals, `strip_jumpers` finds the shortest part of
the tech data `Jumper: …` and the check reports jumpers that do not fit.

Found with a small project (one single-level strip, one strip of level terminals, three single terminals):

| | Case | Result |
| --- | --- | --- |
| A | Plug-in jumper over `1`, `2`, `3` | Right: one 3-pole part |
| B | Two plug-in jumpers that meet at terminal `3` (two slots) | Not possible: the terminal leaves the first jumper |
| C | Level 1 to level 2 of one block | Only as a wire jumper, so without a part; as a plug-in jumper the check refuses it |
| D | Plug-in jumper refused by the check | Its part is in the bill of materials all the same |
| E | The jumper is also drawn as a line | The line is a wire with colour, cross-section, length and marker beside the jumper |
| F | Line from `1` over a device to `2`, both on a jumper | Two wires, one would do |
| G | PE terminals | Connected only with `pe_rail`, off by default; wires between them otherwise |
| H | Terminal line-up | Shows the jumper of level 1 only |
| I | List of the jumpers | None; they are lines below the terminal diagram |
| J | Another part than the shortest | Not possible |
| K | Terminals of different strips (fuse terminals with tags of their own) | Not possible |

## What other tools do

From their public help pages, as behaviour in our own words.

| | In the schematic | Kinds, slots and levels | In the reports | PE |
| --- | --- | --- | --- | --- |
| EPLAN | A connection between two terminals of a strip: neighbours get a saddle jumper, others a wire jumper; a definition point sets another kind | Up to five slots, levels of a block can be joined; the part is an accessory of the first terminal | A graphic in the terminal diagram per slot; wire jumpers apart from it | Two PE terminals are always connected, without a target |
| SOLIDWORKS Electrical | A wire between terminals, turned into a bridge, or set in the strip editor alone | Bridge column in the editor | Own colour for bridges | not found |
| AutoCAD Electrical | A jumper tool over terminals, also of several strips; not necessarily drawn | Internal jumpers join the levels of a block by its catalogue entry | A separate jumper chart | not found |
| Engineering Base | Connections, sorted in the terminal designer into fixed, plug-in and wire bridges | Columns for up to eight slots; marks a bridge over an end plate or across levels | Plug-in bridges as a graphic with end points, wire bridges as a text target | not found |

What they share: a line between two terminals can be a jumper; a jumper sits in a slot; the diagram draws one bar per
jumper with a dot at each terminal; a wire jumper is a wire, every other jumper is none. The part for levels exists: the
vertical bridge of the plug-in bridge families.

## Decisions

1. **No wire where a jumper is.** Terminals joined by a jumper (other than a wire jumper), a busbar or the rail count as
   connected when the wires are derived: a line between them is the jumper, a chain takes no second wire to them. A
   cable core stays a core.
2. **`JumperKind::Level`** joins levels of one block. Part: tech data `Level jumper: …`, `Poles: n`.
3. **PE terminals are connected by design** by their foot and the rail, on every level of a block and over the strips of
   one board. `pe_isolated` on the strip switches it off. `pe_rail` of older files is read and changes nothing.
4. **A jumper is a chain of links of one kind, slot and part.** `slot` on the link, left out for the first. A terminal
   can be on several. Two jumpers in one slot over the same place are reported. Tech data `Jumper slots: 2` limits them.
5. **`part` on the link** names the jumper part; empty: the shortest that fits, as today.
6. **A report `jumper_list`**, one row per jumper, with the same data as the diagram, the check and the bill of materials.
7. **File format 11**, not released yet, takes the new fields. A project without them is written as before.

## Steps

One commit each, with tests for what works and for what is refused.

1. Only a jumper that fits is ordered (D).
2. No wires between joined terminals (E, F).
3. Level jumpers (C).
4. PE terminals by design (G).
5. Slots and several jumpers per terminal (B), commands `add_jumper` and `remove_jumper`.
6. The part of a jumper (J).
7. `jumper_list`, all jumpers in the terminal diagram and the line-up (H, I).
8. The terminal strip window.
9. Jumpers from the drawing: lines between neighbouring terminals become jumpers on request.

Not in these steps: jumpers between different strips (K), which need a rule for who holds the link; switching jumpers
(F08.8); jumpers in the panel layout in 2D and 3D.
