---
status: measure
titles: [hd]
updated: 2026-12-22
summary: "Zone, Zone Battle and Detonator boards draw; the Zone picture check and the blended-list order are open"
categories: [rendering, gameplay]
difficulty: easy (20)
---

# HD's mode start boards

Zone (2026-10-12), Detonator (2026-11-13) and Zone Battle (2026-12-21) each show their own board
(`docs/rendering/start-gantry.md`, "Wipeout HD: the Zone board" and "Wipeout HD: the Zone Battle board").
Omega and 2048 draw the Zone Battle board too.

## Open

- **The Zone board has not been compared with the capture by picture.** Onset and after-GO behaviour agree on paper
  (178 ticks against our 180; side triangles every 87 ticks against our 86-tick loop).
- **The Zone Battle loop period after GO is unmeasured**, and our after-crossing window is not rendered against the
  original (the capture held the craft on the grid).
- **How the original keeps the board in a Zone race**: the Zone variant of the quad's material (`sign_emissive_glow`,
  block #7) samples no albedo. Ours switches the grade off for that quad (chosen, not measured, `ZONE_EXEMPT_RATE`).
  If the original selects the variant per chunk, the same per-material rule would also stop the blanket grade reaching
  the sky, pads and signs.
- **HD's blended-list order for a billboard is unread** (the Zone board's outer pieces do not fade).
- HD's own code site (which function fills the name) is unread; the only references to the four names are the hash
  registration loop at `0x003f1300`.
- Ours shows only a faint right-hand shade after GO where the film shows faint triangle blips; not quantified.
- Omega's and 2048's HD-lineage circuit board (`321Go_StartFinish.vex`) still starts off its `GO` edge (tick 71), though
  both executables' countdown entries read HD's 180 (`ps4-omega-eu/gantry-clock.md`, `vita-2048-eu-v104/gantry-clock.md`,
  "Open"). Ready to wire: `countdown_assembly_ticks: Some(180)`.
- Ours draws Omega's Detonator card black on Talon's Junction; HD's shows the loop icon.

## Next Steps

1. Picture check of the Zone board: `--mode zone --no-hud` at about 2.5 and 0.9 s before the release, at it and 14 s
   after, against `data/reference/hd-zone-battle/43` to `46` and `62`.
