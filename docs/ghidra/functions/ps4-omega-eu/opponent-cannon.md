# The held Cannon: Omega's, HD's and 2048's weapon AI holds the button itself

2026-12-27, HD/Fury and 2048 added 2026-12-28. Static reads of each executable only: no Omega, HD or 2048
opponent was recorded.

**Result.** Pulse's AI never writes the Cannon's held byte, so a Pulse opponent's Cannon is heap history
(a measured two in three empty it as it is taken, the rest never fire one;
[cannon-quake-leachbeam.md](../psp-pulse-usa/cannon-quake-leachbeam.md), "The held byte, read live").
**The weapon AI of Omega, HD/Fury and 2048 writes the held byte itself**: a passed fire presses the use button
and holds it for `0.7` s, and the Cannon fires off the held button. Their opponents' Cannon is therefore fired
by the same decision as every other forward weapon, in bursts, and not by a per-craft share. On all three, **a
release zeroes the reload clock**, for every craft.

## The controls bytes (Omega)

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

## What the craft does with them (Omega)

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
- **Button up** (HD ship `0x01315f5b`, 2048 ship `0x017badf2`): the reload clock is **zeroed**. A release and a
  new squeeze starts the clock from zero, so the first round of a squeeze leaves at once. Pulse's pauses the clock
  instead (`Cannon_UpdateReload` returns before it). This holds for every craft, person and AI.
- **The AI's record is the craft's** (confidence 85): `WeaponAi_Update` writes through `+0x28`, which its
  constructor (`0x012e1b80`) takes by the name `AI input %d` (`0x0133eaff`, `0x0133eb20`). The call that hands
  the same object to the craft's holder (`[craft+0x6a18]->+0xe0`) was not traced; 2048's was.

## Evidence for each half

| Title | A release zeroes the reload clock | The AI fires off its held decision | Inferred, not read |
| --- | --- | --- | --- |
| HD / Fury | `0x000e9d80`, `0x000e9f00` (`Ship_UpdateCannonTrigger`), confidence 90 | `0x000fb928`, `0x000fc078`..`0x000fc098` (`WeaponAi_Update`), confidence 88 | the attach call that puts the AI's input object behind `holder+0x84` |
| 2048 | `0x812cfff2` (`Craft_UpdateCannonReload`), confidence 85 | `0x811d664a` (`WeaponAi_Update`), record `0x811bb648`, `0x812af5e8`, `0x811d5738`, confidence 85 | nothing further |
| Omega | `0x01315f5b` (HD ship), `0x017badf2` (2048 ship), confidence 90 | `0x0134a720`, `0x0134bd65`, record `0x012e1b80`, confidence 85 | the attach call on the craft's side |

All three are static reads. No opponent's Cannon was recorded on a running copy of any of them.

## Ours

| Part | Where |
| --- | --- |
| The axes | `OpponentFire::cannon_held_by_decision` (the AI's held byte) and `oag_title::weapons::Weapons::cannon_release_zeroes_clock` (release): both `true` for HD, 2048 and Omega, `false` for Pulse and Pure |
| The release | `oag_weapons::pickup::Held::release_cannon_trigger`, called by `Race::advance_cannons` on a tick the button is up |
| The clock | `oag_ai::weapon_ai::WeaponAi::trigger`, `hold_trigger`, `skips_for_held_trigger`, `TRIGGER_TICKS` (`42`) |
| The law | `Law::cannon_held_by_decision` from `fire_terms`; `RaceSim::opponent_decides` skips a held pass and starts the clock on a passed Cannon fire; `RaceSim::cannon_trigger_held` reads it in place of the seed's share |
| Tests | `oag_ai::weapon_ai::tests`, `oag_gameplay::hash` (`an_opponents_held_trigger_moves_the_hash_only_while_it_is_held`), `fire_law::tests`, `tests::original_weapon_use` (a passed fire fires off any seed's share, a failed one off none; the hold and its release; a release zeroes the clock only where the title says), per-title axis tests in `oag_pulse`, `oag_pure`, `oag_hd`, `oag_2048` and `oag_omega`; on the disc `omega_opponent_cannon_ground_truth::an_omega_opponents_cannon_waits_for_the_decision_and_every_opponent_fires` |

**Not in a score Eliminator:** there this engine's opponents spend a Mine, a Bomb and a Cannon on terms of its own
(`oag_raceplay::score_pace`), so the decision is not asked and the Cannon does not follow it. The Eliminators of
HD/Fury, 2048 and Omega are all score Eliminators, so on all three the held-decision half holds in every race
mode but Eliminator; the release half holds there too. Whether the originals' weapon AI behaves differently in
their own Eliminator has not been read.

**Chosen, not measured:** `TRIGGER_TICKS` (the forty-second or forty-third tick of the original's `f32`
clock); other weapons do not hold the button (the original sets `+0x22` for every fire, and only the
Cannon reads it, but a held button also skips the decision, which for the Mine and Bomb drop and the
Missile's wait is not modelled).

## Other titles

| Title | State |
| --- | --- |
| Pulse | **differs.** Nothing writes the byte; heap history, `CANNON_HELD_SHARE` (60). The release pauses the clock |
| Pure | **same as Pulse** (`weapon-ai-fire.md`, Pure); heap share kept |
| HD / Fury | **ported** (static, confidence 90 for the release, 88 for the AI; "HD/Fury" below) |
| 2048 (Vita) | **ported** (static, confidence 85; "2048" below) |

### HD/Fury (`EBOOT-ps3-hdfury-eu.elf`)

- `Ship_UpdateCannonTrigger` (`0x000e9cd0`): the record is `*(*(ship+0x5fac)+0x84)`. With `+0x1a` clear, the
  reload clock `+0x168` is written `0` (`0x000e9d80`, `0x000e9f00`). Held, with the Cannon (`+0x204 == 3`),
  rounds and the armed byte `+0x175`, the clock falls by `dt`, fires at or under zero and gains `1 / rate`
  (table `+0x8c`). `ship+0x5fa4 == 1` is the craft state, so an AI craft runs it too.
- `WeaponAi_Update` (`0x000fb928`) clears `+0x19` and `+0x1b` at the head, skips the decision for the `0.7` s
  `+0x1a` is set, and after the decision (`0x000fc074`) sets `+0x1a` and zeroes `+0x38` where `+0x19` was set.
- The press: `Weapon_FireFromSlot` (`0x0012d970`) case `3` only raises `0x2000`; rounds leave on `0x4000`,
  which the held trigger alone sets.
- The AI writes the record the craft reads: both go through `holder+0x84` (`Craft_Update` `0x000f19c0`).
  The call that attaches the AI's input object there was not found by name (that part is confidence 88).

### 2048 (`eboot-vita-2048-eu-v104.elf`)

- `Craft_UpdateCannonReload` (`0x812cfec2`): held byte `[[craft+0x5640]+0x8c]+0x1e`; button up
  (`0x812cfff2`) zeroes `+0x158`; else the clock falls by `dt`, fires at or under zero and gains `1 / rate`.
- `WeaponAi_Update` (`0x811d664a`): clears `+0x1d` and `+0x1f` each pass, keeps `+0x1e` for `0.7` s with no
  decision, and sets it after a decision that set `+0x1d`.
- The AI's input object is the one the craft's holder points at (`0x811bb648`, `0x812af5e8`,
  `0x811d5738`).

## A squeeze's ceiling

With the clock zeroed a squeeze fires on its first tick, so a button toggled every tick gives one round per two
ticks (`30` a second at this engine's `60` Hz) against the authored `20` held. A hand does not reach that; an
auto-fire pad does. The originals' own rate follows their frame rate.

Rounds in `5` s at a table rate of `20`, `oag-raceplay`'s
`what_tapping_gets_against_holding_per_title` (presses one tick long, then half the period long):

| Release law | held | 10 presses/s | 15 presses/s | every 2 ticks |
| --- | --- | --- | --- | --- |
| zeroes (HD/Fury, 2048, Omega) | `101` | `50` / `100` | `75` / `75` | `150` |
| pauses (Pulse, Pure) | `101` | `17` / `51` | `26` / `51` | `51` |

A press on a tick fires once, and the round that empties the magazine fires once. A press shorter than a tick is
not sampled by the input on any title.

## Open

- Whether the flag at `0x020eb4a3` (a forced press every pass, `0x0134afa6`) is ever set in a retail race.
- A recording of an opponent's Cannon on any of the three: the burst should be `0.7` s of rounds at the table's
  rate, then one pass of silence, then the next burst at the next passed roll.
