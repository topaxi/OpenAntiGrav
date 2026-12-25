---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "Converged negative on DirectionalLight's consumer; only the Missile watchpoint cell is left"
---

# M6 authored lighting: `DirectionalLight` has no consumer found, one watch condition left

`World_CollectMarkerLists` collects a per-track `DirectionalLight` list, and no GE light slot is
enabled and no reader of `world+0x40`/`+0x7c` exists in nine static passes and a live read
watchpoint (driving, rocket, burst, backward fire: zero hits). Do not re-trace those; full account
in [lighting.md](../../docs/ghidra/functions/psp-pulse-eu/lighting.md).

## Open

- The Missile firing condition was never watched.
- The rotation-row versus translation question for the runtime direction vector (lighting.md).
- Energy Drain cannot be watched: the raw LeachBeam bit write halts the emulator
  ([bad-memory-access-halt.md](../../docs/ghidra/functions/psp-pulse-usa/bad-memory-access-halt.md)),
  until `instance->0xa0`'s writer (the pickup-grant path, unread) is known.

## Next Steps

- Re-run `scripts/psp-watch-directionallight-consumer.py` with `psp-fire-weapon.py missile`: boot
  `PPSSPPSDL` on `pulse-psp-usa.chd`, `psp-drive.py menu`, arm the three watchpoints off a fresh
  `World_CollectMarkerLists` hit. Expect zero.
