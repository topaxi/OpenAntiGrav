---
status: re-first
titles: [pulse, 2048, omega]
updated: 2026-12-25
summary: "Second-emulator traces: PS2 input-script lead and dt unmeasured, no per-tick 2048 harness, shadPS4 has no memory readout"
---

# Traces from emulators other than PPSSPP: what is left

PCSX2 ([pcsx2-debugger.md](../../docs/reverse-engineering/pcsx2-debugger.md), `scripts/pcsx2-trace.py`)
and RPCS3 ([rpcs3-capture.md](../../docs/reverse-engineering/rpcs3-capture.md), `scripts/rpcs3-trace.py`)
capture per-frame craft traces.

## Open

- **PCSX2:** no input-script capture yet (only `--hold`), so `--script-lead` is unmeasured; `dt` is
  taken as `2/50`, never read at the source; the frame counter `0x0027a7e8` has no name; the craft
  address is found by hand once per savestate (`--craft`).
- **2048 on Vita3K:** it is driven and its memory read
  ([vita3k-capture.md](../../docs/reverse-engineering/vita3k-capture.md), `scripts/vita3k-mem.py`), but
  there is no per-tick craft trace for `oag-trace` to compare against.
- **Omega on shadPS4:** it runs, with no memory readout, so there is nothing to trace.

## Next Steps

1. PCSX2: capture with `--script` and measure the lead.
2. 2048: decide whether a polled trace on the model of `rpcs3-trace.py` is enough (poll guest memory,
   key on the game's clock).
