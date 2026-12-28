# An Omega opponent's Cannon: the weapon AI holds the button itself

2026-12-27. Read in Omega's 1.07 executable, static only: no Omega opponent was recorded, so every score is
capped at 85.

**Result.** Pulse's AI never writes the Cannon's held byte, so a Pulse opponent's Cannon is heap history
(a measured two in three empty it as it is taken, the rest never fire one;
[cannon-quake-leachbeam.md](../psp-pulse-usa/cannon-quake-leachbeam.md), "The held byte, read live").
**Omega's weapon AI writes the held byte itself**: a passed fire presses the use button and holds it for
`0.7` s, and the Cannon fires off the held button. An Omega opponent's Cannon is therefore fired by the same
decision as every other forward weapon, in bursts, and not by a per-craft share.

## The controls bytes

The controls record of a craft (`[craft+0x6a18]->+0xe0`) has, in this build:

| Byte | Meaning | Evidence |
| --- | --- | --- |
| `+0x21` | use pressed (the edge) | the weapon AI's fire exit sets it (`0x0134bd53`), the head of every pass clears it (`0x0134b1ee`); the craft's dispatcher (`0x017ba15f`..`0x017ba18f` for the 2048 ship) returns at once when it is clear |
| `+0x22` | use held | the dispatcher at `0x01315e8b` / `0x017bad4b` tests it for the Cannon, the AI sets it with `+0x21` (`0x0134bd65`) |

## What the weapon AI does with them (`WeaponAi_Update`, `0x0134a720`; confidence 85)

- **Fire exit** (`0x0134bd26`..`0x0134bd69`): after the aim gate, `+0x21 = 1`; then, with `+0x21` non-zero,
  `+0x22 = 1`. The flip's press (`0x0134b7ea`) and the cheat-flag branch at `0x0134afa6` set both too.
- **Head of every pass** (`0x0134b1ea`..`0x0134b22c`): `+0x21 = 0` and `+0x23 = 0`. If `+0x22` is set, the
  pass adds `dt` to a clock at `+0x58`; once it passes `0.7` (`0x0186035c`) or the craft holds no weapon
  (`cmp eax, -1` before it), `+0x22` and the clock clear. **Either way the pass ends there: no decision is
  made while the button is held.** Where `+0x22` is clear, the pass goes on to the cadence test
  (`+0x54` against `0.25`, `0x01860360`) and the decision.
- So **one passed fire holds the button `0.7` s**; the next decision is made on the pass after it lets go.
  The clock is `f32` and `42 * (1/60)` sits on `0.7`, so the burst is `42` or `43` ticks.
- The decision needs the weapon held more than `0.8` s (`+0x2c`, `0x0134b88a`), and the Cannon's setup is
  the aimed forward one (mapped id `5`, `+0x84` and `+0x8c` set at `0x0134b39a`, the Rocket's): it fires
  with a target in its path and otherwise opens the three-second window.

## What the craft does with them

- **The dispatcher** (`0x017ba150`, the 2048 ship's; the HD ship's was not located, its update is
  `0x01315cc0`): its jump table (`0x01872714`) takes the held weapon (`[weapon+0x218]`, craft ids: Rocket `0`, Missile `1`,
  Quake `2`, **Cannon `3`**, Turbo `4`, Shield `5`, Autopilot `6`, Plasma `7`, Mine `8`, Bomb `9`,
  LeachBeam `10`; the AI's own ids are mapped through `0x018a3460`). **Case `3` goes straight to the exit:
  the press fires nothing for a Cannon**, as on Pulse.
- **The held button** (HD ship `0x01315e8b`, 2048 ship `0x017bad4b`): `+0x22` set, weapon `3`, rounds
  (`weapon+0x164`) above `0`, the armed byte `+0x175` set: the reload clock (`+0x168`) falls by `dt`
  (`0x01315ec8`); at or under zero (`0x013171ca`) it gains the table's `+0xb0` (`1 / rate`,
  `0x013171e9`), the rounds fall by one (`0x01317201`) and the fire flag `0x215 |= 0x40` is set
  (`0x01317207`). With no rounds left (`0x01317210`) the weapon goes.
- **Button up** (`0x01315f5b`): the reload clock is **zeroed**. A release and a new squeeze starts the clock
  from zero, so the first round of a squeeze leaves at once. Pulse's pauses the clock instead
  (`Cannon_UpdateReload` returns before it). This holds for the person's Cannon too and is not wired
  (Open).

## Ours

| Part | Where |
| --- | --- |
| The axis | `oag_title::weapons::OpponentFire::cannon_held_by_decision`: `true` for Omega in every race, `false` for Pulse and Pure (heap share), HD (checked, applies, not wired) and 2048 (its AI side not read) |
| The clock | `oag_ai::weapon_ai::WeaponAi::trigger`, `hold_trigger`, `skips_for_held_trigger`, `TRIGGER_TICKS` (`42`) |
| The law | `Law::cannon_held_by_decision` from `fire_terms`; `RaceSim::opponent_decides` skips a held pass and starts the clock on a passed Cannon fire; `RaceSim::cannon_trigger_held` reads it in place of the seed's share |
| Tests | `oag_ai::weapon_ai::tests`, `oag_gameplay::hash` (`an_opponents_held_trigger_moves_the_hash_only_while_it_is_held`), `fire_law::tests`, `tests::original_weapon_use` (a passed fire fires off any seed's share, a failed one off none; the hold and its release), per-title axis tests in `oag_pulse`, `oag_pure`, `oag_hd`, `oag_2048` and `oag_omega`; on the disc `omega_opponent_cannon_ground_truth::an_omega_opponents_cannon_waits_for_the_decision_and_every_opponent_fires` |

**Not in a score Eliminator:** there this engine's opponents spend a Mine, a Bomb and a Cannon on terms of its own
(`oag_raceplay::score_pace`), so the decision is not asked and the Cannon does not follow it.

**Chosen, not measured:** `TRIGGER_TICKS` (the forty-second or forty-third tick of the original's `f32`
clock); other weapons do not hold the button (the original sets `+0x22` for every fire, and only the
Cannon reads it, but a held button also skips the decision, which for the Mine and Bomb drop and the
Missile's wait is not modelled).

## Other titles

| Title | State |
| --- | --- |
| Pulse | **differs.** Nothing writes the byte; heap history, `CANNON_HELD_SHARE` (60) |
| Pure | **same as Pulse** (`weapon-ai-fire.md`, Pure); heap share kept |
| HD / Fury | **checked, applies, not wired.** The weapon AI's use-held byte `+0x1a` runs a `0.7` s clock `+0x38` that skips the decision ([weapon-ai-fire.md](../ps3-hdfury-eu/weapon-ai-fire.md), "WeaponAi_Update"); the craft-side reader of the Cannon was not read on the PS3 build. HD keeps the share |
| 2048 (Vita) | **not read.** The decision is the same code ([weapon-ai-fire.md](../vita-2048-eu-v104/weapon-ai-fire.md)); its pass head and its craft update were not. The 2048 ship's reader in Omega (`0x017bad4b`) shows the same shape |

## Open

- The person's Cannon releases to a zeroed clock on Omega (`0x01315f5b`); ours pauses it
  (`Held::advance_cannon_reload`). Whether HD and 2048 do the same was not read.
- Whether the flag at `0x020eb4a3` (a forced press every pass, `0x0134afa6`) is ever set in a retail race.
- A recording of an Omega opponent's Cannon: the burst should be `0.7` s of rounds at the table's rate, then
  one pass of silence, then the next burst at the next passed roll.
