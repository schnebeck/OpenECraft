# Circuit simulation

Run the circuits of a project: operate push buttons and switches, watch relays, lamps, motors, the PLC and cylinders react, and read voltages and currents.

## What is simulated

The simulation takes the circuit from the schematic as it is drawn: the connections,
the functions of the devices and the data of their parts. Nothing has to be prepared.

- **Sources**: potentials with a voltage (`+24V`, `L1` to `L3`, `N`), power supplies
  and transformers feed their circuits. Direct, single-phase and three-phase circuits
  are calculated; every potential has its voltage and every device its current and
  power.
- **Switching devices**: push buttons, switches, emergency stops, sensors and
  protective devices are operated by hand; relays and contactors pick up and drop out
  after their times, and on-delay and off-delay contacts follow after the time of the
  part.
- **Loads**: lamps light, motors run and show whether they turn forward or in
  reverse, valve coils switch. A motor takes its starting current until it has come
  to its speed. Diodes and LEDs conduct in one direction only.
- **Meters and generic functions**: the current passes a meter or a generic
  function through the pairs of connection points its function definition declares
  (a direct energy meter: 1:2 3:4 5:6 N:N'); so the devices behind it are fed
  too.
- **Cables**: a core of a cable with a length and a cross-section loses voltage: what
  it feeds gets less than what feeds it
  ([cables, motors and contacts](#cables-motors-and-contacts)).
- **PLC**: the inputs and outputs of the PLC are part of the circuit, and a program
  in Structured Text runs between them ([the PLC and its program](#the-plc-and-its-program)).
- **Motions**: the cylinders of the fluid plan and the motions of the project move
  and actuate their position switches ([motions](#motions-cylinders-and-plant-parts)).
- **Fluid power**: compressed air and oil run from the sources through the valves to
  the cylinders, and every hose has its pressure and its flow
  ([pressures and flows](#pressures-and-flows)).

Values the project has no data for, such as the power of a lamp without a part, are
assumed and listed in the report *Simulation: assumed values*.

## The Simulation workspace

*Tools › Simulation* opens the workspace and **F5** runs and ends the simulation.
While it runs the page shows the circuit in colours:

| Colour | Meaning |
| --- | --- |
| Red | Live: a source reaches the wire; a hose under pressure |
| Blue | Return path; a hose without pressure |
| Grey | Dead: no source reaches the wire |
| Orange | Working: a lamp that is lit, a motor that runs, a coil that is on |
| Green | Actuated: a contact with the path it closes, a valve that has switched, a cylinder that left its start |
| Magenta | A device with a fault, or on the path of a short circuit |

- A click on a push button presses it for a moment, **Shift+click** keeps it pressed.
  A click on a switch, a protective device or a sensor changes it over.
- *Pause* holds the time, *Single step* lets 10 ms pass and *Reset* starts from rest.
  *Simulation speed* slows the time down to 1/100, to watch a relay pick up.
- The pane *Simulation control* lists the devices with their state, voltage and
  current, the motions and the scenarios of the project.
- The pages cannot be edited while the simulation runs: end it with F5, change the
  circuit and run it again. A project changed by a command starts at rest again.

## Voltages, currents and the timing diagram

The pointer over a wire or a symbol reads the voltage, the current and the power
there, like a measuring instrument. Beads run along the wires in the direction of the
current.

A core of a cable also shows the voltage it loses, in volts and in percent of the one
it is fed with, and a motor its speed in percent. A hose reads its pressure and its
flow, a valve or a fitting what runs through it, and a cylinder the pressure on its
piston and the speed of the piston.

The pane *Timing diagram* draws the states of the devices, the inputs and outputs of
the PLC and the way of the motions over the time. **Alt+click** on a wire or a symbol
adds its voltage or current as a probe, on a hose its pressure; a second Alt+click
takes it away.

*Export* saves the page or all pages in the simulated state (SVG, PDF), the timing
diagram (SVG) and the recorded values (CSV).

## Scenarios

A scenario is a list of steps that operate devices, let time pass and say what is
expected. A project keeps its scenarios; they are written and played in the pane
*Simulation control*, and the project check plays every one of them and reports what
it did not expect. A circuit that is changed later is tested again with every check.

```text
press -S3; wait 0.2; release -S3
wait 0.3
expect -K1 on; expect -M1 forward; expect -P1 works
expect -K1 current > 0.05
```

| Step | What it does |
| --- | --- |
| `press -S1`, `release -S1` | Presses and releases a push button |
| `set -S1 on`, `set -S1 off` | Puts a switch, a protective device or a sensor |
| `wait 0.5`, `wait 200ms` | Lets time pass |
| `expect -K1 on`, `off`, `works`, `idle` | The state of a device, or whether a load works |
| `expect -M1 forward`, `reverse` | The direction a motor turns in |
| `expect -P1 voltage > 20`, `current < 1`, `power > 2` | A voltage (V), current (A) or power (W) |
| `set Reset on`, `set Level 40`, `free Reset` | Sets a variable of the PLC by hand and lets it go again |
| `expect Fault on`, `expect Count = 3` | A variable of the PLC |
| `fault -M1 short`, `open`, `earth`, `blocked`, `repair -M1` | Puts a fault into a device and takes it out |
| `set -MM1 100`, `expect -MM1 on`, `expect Part > 50` | Puts a motion (percent of its way) and expects where it is |

Steps are separated by `;` or line breaks; a line that begins with `#` is a comment.

## The PLC and its program

The inputs of the PLC read the voltages of the circuit and its outputs feed it. The
pane *PLC program* holds a program in **Structured Text** (IEC 61131-3) and its cycle
time; the program names the inputs and outputs by their symbolic name or their
address.

```text
VAR
    Eject : TP;
    Stuck : TON;
END_VAR
Eject(IN := Part_present AND Motor_running, PT := T#300ms);
Valve := Eject.Q;
Stuck(IN := Part_present, PT := T#2s);
IF Stuck.Q THEN
    Fault := TRUE;
ELSIF Reset THEN
    Fault := FALSE;
END_IF;
```

- The language has assignments, `IF`, `CASE`, `FOR`, `WHILE` and `REPEAT`, the timers
  `TON`, `TOF` and `TP`, the counters `CTU` and `CTD`, the edges `R_TRIG` and
  `F_TRIG` and the flip-flops `SR` and `RS`.
- While the simulation runs the pane lists the inputs, outputs and variables with
  their values. A value is set by hand there, and a click on an input or output on
  the page sets it too; the next click lets it go.
- Without a program the outputs are what is set by hand.
- The project check reports a program that cannot be read, with its line.

## An external PLC

Instead of the program of the project the simulation can run with a PLC outside it:
TwinCAT 3 on this computer or another one, PLCSIM Advanced, a soft PLC. A plugin links
it through a **PLC gateway** ([PLC gateways](../plugins.md#plc-gateways)); the example
plugin `examples/plugins/plc_gateway_twincat` links TwinCAT 3 over ADS.

- *Simulation control › PLC* chooses the PLC: *Built-in program* or a gateway of a
  plugin, with its settings (such as the AMS Net ID). The choice is kept with the
  computer, not with the project.
- *In step* runs one cycle of the PLC per cycle of the simulation, so a scenario gives
  the same result as with the built-in program. *On its own clock* lets the PLC run by
  itself: the simulation follows the clock of the computer in real time, and *Simulation
  speed* stays at real time.
- Before a gateway starts its program for the first time the editor asks, and asks
  again when the program changes.
- The editor waits for the PLC beside its window, which stays responsive while the PLC
  connects, answers slowly or not at all. A line under the PLC says what it does: the
  cycles and the time each takes, how long it has been waiting, the names it does not
  know, the error that stopped it. The pane *PLC program* says that its program is not
  the one running.
- *Play* plays a scenario with the PLC beside the window, with its progress and
  *Cancel*.
- On the command line `simulate` takes `plc`, `plc_args` and `all_scenarios` and plays
  every scenario of the project with the PLC; `list_plc_backends` lists the PLCs and
  their settings. The MCP server starts a gateway only with `mcp --allow-plc <names>`.
  The project check plays the scenarios with the built-in program, so it gives the same
  result on every computer.

## Protective devices and faults

A circuit breaker, a fuse or a motor protection switch with a part trips as its
characteristic says: it carries an overload for a time and opens a short circuit at
once. The short-circuit current of the supply point
([electrical calculations](calculations.md#electrical-calculations-and-verification))
limits what the mains deliver.

A fault is put into a device with the right mouse button in the pane *Simulation
control*, or by a step of a scenario: a **short circuit**, an **interruption** or an
**earth fault**; a motor can also be **blocked**. The page shows the device in
magenta, and the editor tells which protective device tripped at which current.

A path without resistance between two potentials of different voltage, or across a
power supply or a transformer, is a short circuit: a push button between two phases,
a contact that bridges +24V and 0V, a device with a fault. The editor tells it with
the potentials it joins and the devices that make it, and the page shows these
devices in magenta while it lasts. A protective device on the path trips; without
one the short circuit lasts until the path opens.

## Cables, motors and contacts

- **Voltage drop**: a core of a cable with a length and a cross-section has the
  resistance of its conductor at its temperature in operation. What it feeds gets
  less voltage, and a relay behind a cable that is too long does not pick up. The
  report *Simulation: voltage drop of the cables* lists the current and the loss of
  every core. The wires inside the cabinet have no resistance.
- **Motor start-up**: a motor takes its starting current and comes to its speed in
  its run-up time, later with less voltage. The properties *Starting current ratio*
  and *Run-up time* of the motor set them, or the line `Locked rotor current` of the
  technical data of its part (`6 x In` or a current); without data the simulation
  assumes 5 times the rated current and 0.5 s. A blocked motor keeps its starting
  current until its protective device trips.
- **Contact bounce**: with *Contacts bounce when they close* in the pane *Simulation
  control*, a contact that closes opens and closes twice more before it stays closed.
  The property *Bounce time* of the device sets the time in ms; without it relays
  and contactors bounce for 3 ms, push buttons and switches for 5 ms.

## Motions: cylinders and plant parts

A motion is what the circuit moves. It takes its time and actuates position switches
on a part of its way.

- **Cylinders** of the [fluid plan](fluid-and-process.md#fluid-power) move by
  themselves: a cylinder a source reaches moves by the pressures on its piston, as
  fast as its valves and hoses let it ([pressures and flows](#pressures-and-flows)).
  A cylinder without a source extends within a second while the coil of its valve is
  on and goes back by its spring or by the second coil. The position switches linked
  to the cylinder are actuated at the ends of its way.
- **Motions of the project** describe the rest of the plant: a slide, a part on a
  conveyor, a level. *Simulation control › Motions › New motion* takes the devices
  that move it forward and back (a motor that turns in reverse moves it back), the
  time for the way and the position switches with the part of the way they are
  actuated on, in percent: `-BG1 95-100, -BG2 0-5`.
- The pane shows where a motion is, and its slider puts it there by hand. The timing
  diagram draws its way, and the pointer over a cylinder reads its position.

## Pressures and flows

The fluid power plans are calculated with the circuit: every hose is a line with a
pressure, and what connects two lines lets a flow through that grows with the
pressure it loses.

- **Sources**: a compressed air supply, a pump or a compressor feeds its line with
  the *Operating pressure* of the device, otherwise with the pressure of the project
  (without data 6 bar for compressed air and 160 bar for oil). A pump or a
  compressor delivers while the device linked to it works. Tanks and silencers are
  at 0 bar, and so is an exhaust port of a valve nothing is connected to.
- **Valves**: 3/2, 4/2 and 5/2 directional valves follow their coils: a valve with
  one coil goes back by its spring, one with two coils stays where the last one has
  put it. A non-return valve lets through in one direction, a one-way flow control
  valve throttles one direction, and a pressure regulator or a service unit with an
  *Operating pressure* holds it behind itself.
- **Flow rate**: the property *Flow rate* of a valve or a fitting is what runs
  through it at a pressure loss of 1 bar (compressed air in normal litres per
  minute); the hoses count by their length and their *Nominal size*.
- **Cylinders**: *Piston diameter*, *Piston rod diameter* and *Stroke* give the
  forces and the volume to fill (without data 32 mm and 100 mm, 50 mm and 200 mm
  with oil). A cylinder moves when the pressures overcome its friction, and a
  single-acting one goes back by its spring. A flow control valve in its line slows
  it down.
- The pointer reads the pressure and the flow of a hose and the speed of a piston,
  the report *Simulation: pressures and flows* lists them at rest and after each
  scenario, and the report *Simulation: assumed values* what had no data.
- A motion of the project with the name of a cylinder takes the place of the one the
  simulation derives.

## Reports, checks and the command line

- Reports: *Simulation: voltages and currents* (the circuit at rest and after each
  scenario), *Simulation: voltage drop of the cables*, *Simulation: pressures and
  flows*, *Simulation: scenarios* and *Simulation: assumed values*.
- Checks: *Simulation scenarios*, *PLC program of the simulation* and *Motions of the
  simulation* are part of the [project check](reports-and-checks.md#project-check).
- The [command line and the MCP server](../command-line.md) simulate without a
  window: `simulate` plays steps or a scenario and answers with the state of the
  circuit, `simulation_step` goes on step by step. `set_simulation_scenario`,
  `set_plc_program`, `set_simulation_motion` and `set_simulation_options` write what
  the project keeps.
- [Plugins](../plugins.md#rust-plugins) add device models that tell the simulation
  what a symbol is in the circuit.

```bash
openecraft-cli -p conveyor.oec simulate --steps "press -S3; wait 0.5; expect -M1 forward"
openecraft-cli -p conveyor.oec simulate --scenario "Part ejected"
openecraft-cli -p conveyor.oec export --format simulation_timing --options "scenario=Part ejected" --path timing.svg
```

## Examples and limits

The example *4 · Conveyor with PLC and control cabinet* has scenarios, a PLC program
and a part that travels on the conveyor; *5 · Electro-pneumatic press* moves its
cylinders by their valves.

The simulation calculates the states between switching events with simple models:
the starting current of a motor falls in steps, contacts bounce at even intervals,
and a flow is proportional to the pressure it loses, with compressed air taken as
incompressible. It leaves out the reactance of the cables and the resistance of the
wires inside the cabinet, pressure relief valves, accumulators and P&ID symbols. It
supports the planning and does not replace the test of the plant.
