---
status: ready-to-wire
titles: [pulse, hd, pure, 2048, omega]
updated: 2026-12-01
summary: "never-written +0x44/+0x4c: FEData bytes for racers 2-6, memset zeroes for 0-1; wire the forward +2 and Shield index for our slots 3-7"
categories: [gameplay]
---

# The weapon AI reads two heap words nothing writes

`WeaponAi_ScoreShield`, `WeaponAi_ScoreForwardWeapon` and the Bomb and Mine setups read
`+0x44`/`+0x4c`, which nothing in Pulse or HD writes. Traced 2026-12-01 (lane
`ai-heap-words`, `docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`, "The two heap words,
traced to their bytes"): no writer (static census, plus 0 writes among 774,739 into the
objects from allocation on), and the bytes are the heap's history. Racers 2 to 6 sit on a
read of `FEData.wad` (byte-exact against the file in two layouts); racers 0 and 1 sit on a
transient block `memset` to zero during the race load. Racer `i` is our slot `i + 1`.

## Open

- **Wire the forward `+2` for our slots 3 to 7 only** (`oag_ai::weapon_ai::Situation::fire_index`:
  `+2` when `+0x44` is non-zero and no craft is inside 100 ahead, the `+3` taking precedence),
  and **re-scope `SHIELD_FIRE_INDEX` to the same slots** (slots 1 and 2 read zero in all six
  sessions, so the landed "every opponent" is now against the evidence). Measured in a scratch
  build, seeds 1 to 96: a forward weapon held 8.18 s a spend becomes 6.96 s in a single race;
  Eliminator ticks to five kills paired median 0, mean -104. `ai_clean_lap_gate` and the
  lone-craft gate do not move (their lone Ace is slot 1, which reads zero). The weapon-AI page
  has the tables. Needs a test that fails without the split (slot 2 vs slot 3, nothing ahead)
  and `docs/gameplay/weapon-lineage.md`'s Shield and forward rows moved.
- **Not to port:** the Quake coin flip (`+0x44` signed `>= 3`) and the Bomb and Mine terms
  (`+0x4c` as a signed integer): their values follow the boot path (`0xffffffff` on two racers
  in one session, large positive in another), so they stay taken as zero.
- **A real PSP's heap** is not read; the same code and archive bytes predict the same split
  (confidence 60).
- **Other routes into a race** (a second race in a session, campaign events) can leave other
  bytes; only the first single race after a cold boot is read.
- **HD's heap** is not read (static only: `FwMemAllocator_AllocateDefault`, `0x00392790`,
  zero-fill unread); HD inherits Pulse's live reading. An RPCS3 read of the object at
  `AIManager + 0x7c` would settle it.
- **Pure, 2048 and Omega's per-weapon setups** are not read (not checked, not uncheckable:
  Omega `0x01321000` and 2048 near `0x811d59b0` are on the bridge); they inherit by lineage.
- **HD's Eliminator flip block** could divert a passed Shield roll; moot while no Shield is
  granted in an Eliminator on this port.

## Next Steps

1. Wire the per-slot split above (forward `+2` and the Shield index, our slots 3 to 7), with
   the regression gate quoted before and after (half a day).
2. RPCS3 HD single race at the grid: read `+0x58` and `+0x60` on each weapon-AI object (1 hour).
3. A second race in the same PPSSPP session (back out to the menu, race again) read with
   `scripts/psp-weapon-ai-heap.py read`, to see whether the split survives a used heap (1 hour).
