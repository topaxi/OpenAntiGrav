---
status: blocked-hardware
titles: [all]
updated: 2026-12-26
summary: "Menus compile a race's shaders ahead; Deck and phone unmeasured"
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

## Next Steps

1. The Deck, then the phone, once the lead hands them over.
