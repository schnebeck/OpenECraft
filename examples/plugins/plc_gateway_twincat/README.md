# TwinCAT 3 PLC gateway

An example PLC gateway (`docs/plugins.md`, "PLC gateways"): the simulation of OpenECraft
runs with a TwinCAT 3 PLC instead of the program of the project
(`docs/features/simulation.md`, "An external PLC").

## Set up

1. `pip install pyads`, and an ADS route from this computer to the TwinCAT system
   (none is needed for TwinCAT on this computer, AMS Net ID `127.0.0.1.1.1` or its own).
2. Export the inputs and outputs of the project as a TwinCAT 3 list
   (`export --format plc_twincat`) and add it to the PLC project with
   *Add › Existing Item*: the PLC program uses `GVL_IO.Start`, `GVL_IO.Valve`, …
3. Load this folder as a plugin (*Plugins* in the editor, `--plugins` on the command
   line). *Simulation control › PLC* then offers *TwinCAT 3 (ADS)*; give it the AMS Net
   ID, and the port when the PLC is not the first one (851).

## On its own clock or in step

- **On its own clock** (`free`) works with every TwinCAT PLC in RUN: each cycle of the
  simulation writes the inputs and reads the outputs with ADS sum commands, while the
  PLC runs on its own clock.
- **In step** (`lockstep`) needs the TwinCAT 3 Usermode Runtime with External Control
  (TC1701) in external tick mode: each cycle writes the inputs, starts the ticks of one
  cycle over ADS port 200 (index group `0x1`, offset `0x31`; offset `0x32` reads the
  mode, 3 is the external tick) and waits until the cycle counter of the PLC task
  (`_TaskInfo[task].CycleCount`) has moved, then reads the outputs. `ticks_per_cycle`
  defaults to the cycle of the simulation in ms, for a base time of 1 ms. A runtime that
  is not in external tick mode offers only `free`, and the simulation refuses a run in
  step.

The gateway follows the TC170x manual; it has not yet been run against TwinCAT by the
OpenECraft project. Reports of how it behaves on a real system are welcome in issue #847.
