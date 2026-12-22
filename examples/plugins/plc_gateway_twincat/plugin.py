"""Example PLC gateway of OpenECraft (protocol: docs/plugins.md, "PLC gateways").

This program only says what the plugin offers; the simulation starts gateway.py once
per run and talks to it in JSON lines.
"""

import json
import sys

DESCRIPTION = {
    "plc_gateways": [
        {
            "name": "twincat_ads",
            "title": "TwinCAT 3 (ADS)",
            "run": ["python3", "gateway.py"],
            "params": [
                {"name": "ams_net_id", "kind": "str", "help": "AMS Net ID of the TwinCAT system, e.g. 5.1.2.3.1.1 (127.0.0.1.1.1: this computer)"},
                {"name": "ip", "kind": "str", "required": False, "help": "Address of a TwinCAT system on another computer (an ADS route to it must exist)"},
                {"name": "port", "kind": "int", "required": False, "default": 851, "help": "ADS port of the PLC (851: the first PLC)"},
                {"name": "gvl", "kind": "str", "required": False, "default": "GVL_IO", "help": "Global variable list of the inputs and outputs, as the export plc_twincat writes it"},
                {"name": "ticks_per_cycle", "kind": "int", "required": False, "help": "In step: ticks of the runtime per cycle of the simulation (default: the cycle in ms, for a base time of 1 ms)"},
                {"name": "task", "kind": "int", "required": False, "default": 1, "help": "In step: the PLC task whose cycles are counted (_TaskInfo)"},
            ],
        }
    ]
}


def main():
    request = json.loads(sys.stdin.read() or "{}")
    if request.get("method") == "describe":
        answer = DESCRIPTION
    else:
        answer = {"error": "Unknown request: " + str(request.get("method"))}
    sys.stdout.write(json.dumps(answer))


if __name__ == "__main__":
    main()
