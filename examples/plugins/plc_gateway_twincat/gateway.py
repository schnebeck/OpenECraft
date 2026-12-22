"""PLC gateway to TwinCAT 3 over ADS (protocol: docs/plugins.md, "PLC gateways").

Started by the simulation once per run, with OPENECRAFT_PLC_GATEWAY set; reads one JSON
object per line on stdin and answers one per line on stdout. Needs pyads
(pip install pyads) and an ADS route to the TwinCAT system.

- free: TwinCAT runs on its own clock (a PLC, or the Usermode Runtime TC1700); each
  cycle writes the inputs and reads the outputs (ADS sum commands).
- lockstep: the Usermode Runtime with External Control (TC1701) in the mode
  RtMode_ExternalTick: each cycle writes the inputs, starts the ticks of one cycle over
  ADS port 200 and waits until the PLC task has run, then reads the outputs.
"""

import json
import sys
import time

# ADS port 200 of the Usermode Runtime: the external tick (TC170x manual, "External Control (ADS)").
RUNTIME_PORT = 200
SYSDATA = 0x1
TICK_NOW = 0x31
TICK_MODE = 0x32
EXTERNAL_TICK = 3
# Longest wait for the ticks of a cycle; the simulation gives up after 2 s.
TICK_WAIT = 1.5


def send(message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


def log(text):
    sys.stderr.write(text + "\n")
    sys.stderr.flush()


class Gateway:
    def __init__(self):
        self.plc = None
        self.runtime = None
        self.inputs = []
        self.outputs = []
        self.lockstep = False
        self.ticks = 1
        self.counter = None

    def hello(self, hello):
        try:
            import pyads
        except ImportError:
            raise RuntimeError("pyads is not installed: pip install pyads")
        self.pyads = pyads
        args = hello.get("args", {})
        ams = args.get("ams_net_id")
        if not ams:
            raise RuntimeError("The AMS Net ID of the TwinCAT system is missing (setting ams_net_id)")
        ip = args.get("ip") or None
        gvl = args.get("gvl") or "GVL_IO"
        self.plc = pyads.Connection(ams, int(args.get("port") or 851), ip)
        self.plc.open()
        state, _ = self.plc.read_state()
        if state != pyads.ADSSTATE_RUN:
            raise RuntimeError("The PLC is not running (ADS state %d)" % state)
        missing = []
        for point in hello.get("points", []):
            name = "%s.%s" % (gvl, point["name"])
            try:
                self.plc.read_by_name(name)
            except pyads.ADSError:
                missing.append(name)
                continue
            (self.inputs if point["input"] else self.outputs).append((point["name"], name))
        modes = ["free"]
        try:
            self.runtime = pyads.Connection(ams, RUNTIME_PORT, ip)
            self.runtime.open()
            if self.runtime.read(SYSDATA, TICK_MODE, pyads.PLCTYPE_UDINT) == EXTERNAL_TICK:
                modes.append("lockstep")
        except pyads.ADSError as e:
            log("No external tick: %s" % e)
            self.runtime = None
        self.lockstep = hello.get("mode") == "lockstep" and "lockstep" in modes
        if self.lockstep:
            cycle = float(hello.get("cycle") or 0.01)
            self.ticks = int(args.get("ticks_per_cycle") or max(1, round(cycle * 1000)))
            self.counter = "TwinCAT_SystemInfoVarList._TaskInfo[%d].CycleCount" % int(args.get("task") or 1)
            self.plc.read_by_name(self.counter)
        return {"ready": {"modes": modes, "missing": missing}}

    def scan(self, scan):
        values = scan.get("inputs", {})
        written = {name: values[short] for short, name in self.inputs if short in values}
        if written:
            self.plc.write_list_by_name(written)
        if self.lockstep:
            before = self.plc.read_by_name(self.counter)
            self.runtime.write(SYSDATA, TICK_NOW, self.ticks, self.pyads.PLCTYPE_DINT)
            # The tick is only accepted by the write; the task's cycle counter says when it ran.
            until = time.monotonic() + TICK_WAIT
            while self.plc.read_by_name(self.counter) == before:
                if time.monotonic() > until:
                    raise RuntimeError("The PLC task did not run after %d ticks" % self.ticks)
                time.sleep(0.0005)
        if not self.outputs:
            return {"outputs": {}}
        read = self.plc.read_list_by_name([name for _, name in self.outputs])
        return {"outputs": {short: read[name] for short, name in self.outputs if name in read}}

    def close(self):
        for c in (self.plc, self.runtime):
            if c is not None:
                try:
                    c.close()
                except Exception:
                    pass


def main():
    gateway = Gateway()
    try:
        for line in sys.stdin:
            if not line.strip():
                continue
            message = json.loads(line)
            if "stop" in message:
                break
            try:
                if "hello" in message:
                    send(gateway.hello(message["hello"]))
                elif "scan" in message:
                    send(gateway.scan(message["scan"]))
            except Exception as e:
                send({"error": str(e)})
    finally:
        gateway.close()


if __name__ == "__main__":
    main()
