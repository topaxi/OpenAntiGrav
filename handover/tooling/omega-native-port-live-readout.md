---
status: ready-to-wire
titles: [omega]
updated: 2026-12-01
summary: "Omega live reads work through /proc/<pid>/mem on the wipeout_pc port; a reusable readout and watchpoint helper is missing"
size: M (40)
difficulty: medium (45)
---

# A reusable live readout for Omega on the native port

Omega's PS4 code runs natively under the `wipeout_pc` port, so its memory is ordinary process memory (image base
`0x800000000`). One-off reads already work through `/proc/<pid>/mem` from the launching process
([patch-v107-addresses](../../docs/ghidra/functions/ps4-omega-eu/patch-v107-addresses.md), "The ToneMap object, read
live"; `scripts/wipeout-pc-engine-light-live.py`).

## Open

- `gdb -p` is refused: Yama `ptrace_scope` is 1 here, so only a parent may attach. Launching the port under gdb
  (`gdb --args`) needs no system change and gives breakpoints and watchpoints too.
- Each read needs its 1.07 address first; the base-to-1.07 mapping is partly resolved on the page above.
- GPU-side values are not in CPU memory.

## Next Steps

1. A helper that launches the port under gdb, takes a symbol and offset table from the 1.07 address page, and reads a
   field per frame or sets a watchpoint ("who writes this"), RPCS3's `rpcs3-drive.py` as the model (about half a day).
