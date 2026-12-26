---
status: blocked-hardware
titles: [all]
updated: 2026-12-26
summary: "Menus compile a race's shaders ahead; Deck and phone unmeasured, and a race started at once on a full machine"
size: S (70)
difficulty: easy (70)
---

# The menus compile a race's shaders; a Deck and a phone are unmeasured

What landed: `docs/architecture/load-time.md`, "A race's shaders compile while the player is in the
menus".

## Open

- **Steam Deck and Galaxy S21 with an empty driver cache.** The first race ever took 27 s on the
  Deck. Read `race load: confirm to first race frame`, `pipelines ahead: N of M compiled ... in`
  and the menus' p99 (`--frame-log`), with `OAG_PIPELINES_AHEAD=0` and without, `OAG_PIPELINE_CACHE=0`
  and an empty `MESA_SHADER_CACHE_DIR`. Ask the lead for the device first.
- **A race started one second after the menus on a full machine.** HD read 0.7 to 1.2 s slower in
  three pairs at a load average of 10 to 30, and 0.5 s or more faster in all six pairs at 6 to 9. A thread at low
  priority that holds a pipeline the race waits for would explain it. Measure with every core busy;
  if it holds, lower the priority less (`oag_thread::lower_priority`).

## Next Steps

1. The full-machine pairs on the workstation: `stress-ng --cpu $(nproc)` beside a `--drive` script
   with `wait 1000` on the RACE page, ten alternating pairs.
2. The Deck, then the phone, once the lead hands them over.
