---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-17
summary: "A weapon pad just used keeps glowing on 2048 and Omega; the original goes dark until ready. Law read; each pad needs its own glow entry"
categories: [rendering]
size: S (60)
difficulty: medium (60)
---

# A used weapon pad stays lit on 2048 and Omega

Reported from play on 2048, 2026-12-17: driving over a weapon pad does not change how the pad looks.

## What is known

- **The law** (confidence 90, `docs/rendering/pads.md`, "2048 and Omega"): a pad that cools down holds
  `(0.025, 0, 0.01)` and its colour cycle stands still; a ready pad cycles through its class's keys.
  2048's update is at `0x8129ea08`, Omega's at `0x0177bf90`.
- **The simulation is right**: `RaceSim::weapon_pad_refresh_left` holds each pad's time
  (`crates/raceplay/src/pads.rs`), and the colour is in the title data (`Cycle::cooling`).
- **The cause**: these two titles draw their pads with the circuit, and
  `oag_mesh::mesh::rcs::psp2::circuit_pads::PadBars` gives every pad of a class the same glow entry.
  `Scene`'s `ByClass` branch (`crates/raceplay/src/scene/frame/road.rs`) writes the cycle into those
  three entries and never looks at a pad's time. HD has an entry per pad
  (`Drawable::glow_weapon_pads`).
- The Eliminator family never stamps a pad, so there a pad stays lit in the original too
  (`docs/ghidra/functions/vita-2048-eu-v104/weapon-pads.md`).

## Open

1. **A glow entry per pad.** `EMISSIVE_LIMIT` was 64 when this was left open and has been raised
   since; count the entries each circuit uses and its pads first. A circuit that does not fit needs
   another carrier, not a silent fallback.
2. **Which submesh belongs to which trigger pad.** The drawn pad is a shape, the trigger a node; match
   them by name or place and prove on every circuit of both titles that each armed trigger has its
   picture, and each picture its trigger.
3. **The start phase per pad**: the original seeds it from the object's address, so ours is chosen, as
   on HD.

## Next Steps

1. Census of entries and pads per circuit (item 1), then the match (item 2).
2. Test on the real circuits: drive over one pad; its entry goes to the cooling colour, the others keep
   cycling, and it comes back when its time is up. Still before and after, race pairs, split screen, and
   a network guest, whose pads follow the host's.
