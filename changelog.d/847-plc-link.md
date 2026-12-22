- **Simulation with an external PLC:** the simulation can run with a PLC outside it instead of the program of the
  project. *Simulation control › PLC* chooses the built-in program or a PLC gateway of a plugin with its settings,
  in step with the simulation or on the PLC's own clock, and shows what the PLC does; the editor stays responsive
  while the PLC connects or answers slowly. Plugins declare gateways as programs that talk JSON lines
  (`plc_gateways`, `docs/plugins.md`); the example plugin `examples/plugins/plc_gateway_twincat` links TwinCAT 3
  over ADS. On the command line `simulate` takes `plc`, `plc_args`, `plc_mode` and `all_scenarios`, and
  `list_plc_backends` lists the PLCs; the MCP server starts a gateway only with `mcp --allow-plc`.
