---
status: measure
titles: [pulse, hd, pure, 2048, omega]
updated: 2026-11-30
summary: "the weapon AI's never-written +0x44/+0x4c read non-zero live on PPSSPP; the Shield uses it, the forward, Bomb and Mine setups still take zero"
categories: [gameplay]
---

# The weapon AI reads two heap words nothing writes

`WeaponAi_ScoreShield` raises a held Shield only when `+0x44` or `+0x4c` is non-zero, and
nothing in Pulse or HD writes either word. Read live on PPSSPP they held stale non-zero bytes
for five of seven opponents (slots 2 to 6) in two independent sessions, so opponents now raise
a Shield at fire index `2` (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`, "The Shield
setup, read live"). Landed 2026-11-30, lane `ai-shield-fire`.

## Open

- **The forward setup still takes `+0x44` as zero.** Non-zero, it adds `2` to the fire index of
  every forward weapon with nobody inside 100 ahead (`WeaponAi_ScoreForwardWeapon`), and
  `+0x4c` moves the Bomb and Mine setups. The live read says non-zero for most opponents.
  Porting it moves `ai_clean_lap_gate` and every weapons-on race; measure before wiring.
- **The two zero slots.** Opponents 0 and 1 of the craft table read zero in every session;
  the port gives all opponents index `2`. Why those two (fresh heap, a different allocation
  order) is not read.
- **A real PSP's heap** is not read; PPSSPP's is.
- **HD's heap** is not read (static only: `FwMemAllocator_AllocateDefault`, `0x00392790`,
  zero-fill unread); HD inherits Pulse's live reading. An RPCS3 read of the object at
  `AIManager + 0x7c` would settle it.
- **Pure, 2048 and Omega's per-weapon setups** are not read (not checked, not uncheckable: Omega `0x01321000` and 2048 near `0x811d59b0` are on the bridge); they inherit by lineage.
- **HD's Eliminator flip block** could divert a passed Shield roll; moot while no Shield is
  granted in an Eliminator on this port.

## Next Steps

1. RPCS3 HD single race at the grid: read `+0x58` and `+0x60` on each weapon-AI object (1 hour).
2. Measure the forward `+0x44` term on Pulse (`opponent_fire_ground_truth` sweeps,
   `ai_clean_lap_gate`) before deciding to port it (half a day).
