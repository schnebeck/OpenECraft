- **PLC racks (roadmap 2.30):** racks are now rows of their PLC station, with number, slot
  count and part number, and a PLC card refers to its rack by a hidden ID. The PLC pane shows
  the racks under their station and picks a card's rack from them; the commands `set_rack` and
  `remove_rack` edit them, and `set_plc_card` with `rack` makes the rack of that number when
  the station lacks it. Older projects get a rack for every number their cards use. The PLC
  hardware check reports a card on a rack that does not exist and a slot beyond the rack's
  slot count.
