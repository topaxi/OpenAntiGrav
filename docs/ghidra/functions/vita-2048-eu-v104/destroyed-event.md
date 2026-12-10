# 2048: an event the player's craft is destroyed in

2026-12-09. Ghidra `/2048/eboot-vita-2048-eu-v104.elf`, headless decompile and disassembly,
static only. Omega `/omega/eboot-ps4-omega-eu.bin` for the cross-check.

**Unlike Pulse and HD, 2048 has no "record nothing" gate.** A destroyed player's event is graded
and paid; what it loses follows from where the wreck is placed and from the bit being set.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x812b3538` | `GameModeBase_EvaluateObjective` | 80 |
| `0x812bbac6` | `GameModeRace_UpdateRacing` | 72 |
| `0x812bbeb2` | `Race_SortPlaces` | 72 ([xp-award.md](xp-award.md)) |

## The order of events

1. `GameModeRace_UpdateRacing` (`0x812bbac6`, offline) ends the race on the player's state 2 or
   destroyed bit (`craft+0x60a4 & 0x1000`) with `RaceManager` phase 3.
2. The phase setter (`0x811743e4`) calls the manager's phase 3 entry (vtable `+0x50`,
   `0x812af334`) **before** it stores the new phase. That entry calls the game mode's vtable
   `+0x30` (`0x812bc0b2`), which saves best times only for a craft that finished
   (`craft+0x6642`) and is not destroyed, then grades (`0x812b0ad2`,
   [campaign-unlocks.md](campaign-unlocks.md)).
3. `Race_SortPlaces` orders two unfinished craft by distance, except that **a destroyed craft
   goes below every craft that is not**.
4. The finish update (`0x812bbc5c`) pays `Finished Nth` for the sorted place, with no destroyed
   test, and `GameModeBase_OnRaceEnd` (`0x812b4872`) banks the race's XP tally.

**The grade sees the re-sorted list.** The manager's tick (`0x812aef3e`) calls `0x812b0470`,
which runs the mode's sort (vtable `+0x38`), before its phase switch, whose racing case calls
the mode update (`+0x44`, `0x812bda96` to `0x812bbac6`). Nothing between the two
(`0x812ade8e`, `0x811764b2`) changes a craft's state, so the tick that first sees the destroyed
bit has already sorted on it.

## The objectives (`GameModeBase_EvaluateObjective`)

The evaluator counts the race (`bVar1`) when the manager's phase is 2, which it still is at
step 2, or `craft+0x681c` is set.

| Type | Test | Destroyed craft |
| --- | --- | --- |
| 1 finish | counted and not destroyed | fails |
| 4 position | counted and sorted place `<=` target | graded on the bottom place |
| 7 kills | kills `>=` target | graded as usual |
| 2 value | `craft+0x6668` against the target, no destroyed test | see below |

So a destroyed player passes a position bar only when the survivors are fewer than it asks.
Confidence **75** for the whole chain: the manager's vtable slot is identified by its offset from
the phase setter's switch, and nothing was run.

**One edge not carried over:** `0x812bbac6` marks the player finished when no AI craft is left
undestroyed (`0x81172286`, `craft+0x5578` read as "AI"). Ours does not.

**Not read:** the time and score overrides of the evaluator for a destroyed craft. Ours keeps a
race's time bar failed (no finish, no time); a time trial and a speed lap cannot be destroyed in
this build.

## Ours

`oag_game::endrace::touch::event_outcome` feeds the stored medal and the end-race pages:
`wrecked` with `SimRace::wrecked_place`. The place also pays `Finished Nth`. Best times are
withheld as for the other titles. Held by
`drive_ground_truth::destroyed_race::a_destroyed_2048_craft_fails_the_event_and_is_placed_last`.

**Omega: ported.** Its evaluator (`0x015986d0`) is the same switch: counted on phase 2 or
`craft+0x79bc`, type 1 tests the destroyed bit (`craft+0x71f5 & 0x10`), type 4 does not. An
event off Omega's 2048 map runs the same path
(`drive_ground_truth::destroyed_race::a_destroyed_omega_2048_craft_fails_the_event_and_is_placed_last`).
**Open:** Omega's own place sort and its tick order were not read; ours takes 2048's.
