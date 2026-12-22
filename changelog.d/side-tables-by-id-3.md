- **Bus connections, field cable routes and cable accessories name their cable by hidden id:** the cable of a
  PLC bus connection, of a route definition and of an accessory of the field wiring now follows the cable, so a
  renamed cable shows its new tag there without a text edit, also after undo and redo. A tag that names
  no cable stays as typed. Files and exchange formats are unchanged; the project check and repair of cable
  references cover these too. Property values that hold a tag (material owner, driven by, cable source and
  target, further designations) stay free text and are renamed with their device as before.
- **Take-over from another project keeps devices and cables by tag:** an enclosure, a harness or the PLC
  hardware taken over in the project comparison names the devices and bus cables of its tags here, not those
  that had the same hidden id in the other project.
