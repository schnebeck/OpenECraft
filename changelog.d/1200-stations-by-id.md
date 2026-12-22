- **PLC stations by ID (roadmap 2.30):** PLC cards, remote I/O and bus connections now refer
  to their station by a hidden ID instead of its name. Renaming a station (PLC pane,
  `set_station` with `new_name`) changes only its name; its cards, remote I/O and
  connections stay on it. Older projects are converted when opened; a name no station has
  stays and is still reported by the PLC hardware check. `set_station` now refuses a
  controller that does not exist. Projects with PLC stations are saved in file format
  2026.12.21, which 0.1.7 does not open.
