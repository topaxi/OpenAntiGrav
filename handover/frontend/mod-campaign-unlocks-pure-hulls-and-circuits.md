---
status: parked
titles: [pulse, pure]
updated: 2026-12-12
summary: "Mod campaign unlocks: Pure campaign in Pulse unlocks Pure hull variants for ship select and Pure circuits for the Racebox, usable everywhere"
size: M (50)
difficulty: medium (45)
---

# Mod campaign unlocks: Pure hulls and circuits in Pulse

Decided 2026-12-12: the Pure campaign mod, played in Pulse, unlocks Pure hulls as
ship-select variants and Pure circuits in the Racebox. Both are declared by the mod
(not hardcoded for Pure), and an unlock applies **everywhere**, not only inside the
campaign's events: Single Race, Racebox, Time Trial.

## Open

1. **Unlock rewards in the mod campaign format.** A mod campaign compiles to the
   title's own grid (ADR-0077) and declares no rewards today. Add an `unlocks` list
   to an event or medal, e.g. `unlocks = [{ hull = "pure/feisar" }, { circuit = "pure/sebenco-climb" }]`,
   persisted automatically with the rest of progress (no save slots). It is a mod
   format change: update `assets/mods/examples/.claude/skills/oag-mod-author/SKILL.md`
   and `docs/tools/mods.md` in the same change. About half a day.
2. **Hull variants in ship select.** A Pure hull is a skin on a Pulse craft: the craft
   keeps its title, so physics, handling, AI, weapons, countdown and medals stay
   Pulse's; only model and textures come from the Pure disc (`oag-livery`). Map by
   team identity (the same identity loyalty uses). Open per hull: plume, shield, wreck
   and weapon-mount attach points (Pure's own nodes or a per-hull mapping), and
   whether collision reads the hull mesh (it should not). The variant row stays hidden
   until a variant is unlocked. About half a day.
3. **Pure circuits in the Racebox.** Loading a Pure circuit in Pulse already works
   (the Pure campaign races them); list unlocked ones in the Racebox circuit picker,
   with the cross-disc skill curve from `docs/gameplay/ai.md` ("skill off a circuit
   that authors none"). Sebenco Climb and Citta Nuova V still run hard
   (`gameplay/pure-circuits-stay-harder-than-pulses-at-every-rung.md`). 2-3 hours.

## Next Steps

1. Lane for item 1 (sonnet `oag-wire`), then items 2 and 3 as two parallel sonnet
   lanes (front end + livery vs Racebox picker).
2. Netplay: an unlocked variant or circuit in a LAN/online room must be offered only
   when every seat has the disc and the mod; check `race_facts` before wiring.
