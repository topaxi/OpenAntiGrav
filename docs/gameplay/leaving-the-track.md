# Leaving the track: where craft do it in this engine, and what was ruled out

2026-09-29. Started from a report from play, made by feel and unmeasured:
**it is easier to fall off the track here than in the original (Pulse PSP)**,
no specific circuit, with flying too high and a less forgiving collision as
the guesses. This page is the measurement pass. **Nothing was tuned.** The one
divergence it found, a craft sunk into the floor, was read out of the binary
afterwards and, with the original's own rescue for a beached craft measured
live, **ported** (see [the sunk craft](#the-one-divergence-the-original-recovers-a-craft-that-has-sunk-into-the-floor-and-ours-does-not)
and [what landed](#what-landed-2026-09-29-branch-sunk-craft-2)).

Every number below is reproducible from `crates/raceplay/tests/falloff_survey_ground_truth.rs`
and three files in `crates/trace/tests/` (all `#[ignore]`d, `OAG_SWEEP`-gated where
they sweep, printing rather than asserting). Original-side comparisons exist for
**Talon's Junction (`16_Track`) captures only**, plus a handful of live
`place` experiments on Moa Therma (`03_Track`); every other circuit is ours alone.

## Which rescue triggers are the original's

A "fall-off" in our engine is one of six things firing. Three are the original's:
an authored `Reset` volume (`RespawnCause::ResetZone`), since 2026-09-29 four
seconds with no hover probe touching anything (`RespawnCause::Airborne`,
`FUN_088418e0` at `0x08841d30`), and since 2026-11-03 more than 200 units from the
craft's located spline sample for half a second (`RespawnCause::Distance`,
`0x08841cec`; 30 ticks, every craft, the nearest sample for a player and the
driver's believed sample, widened to the nearest when 200 away, for an opponent).
Two are dwells this project invented, `Beneath` and `Stalled` (which since 2026-12-25 also takes a
craft that pushes at the scenery for four seconds without getting away,
[ai.md](ai.md#a-craft-pinned-in-one-place-2026-12-25)); the invented
`LostCircuit` and `OffTrack` are retired in favour of the distance trigger. See
`oag_race::recovery`. A person's craft pays `min(5, shield - 1)` for every entry to
the reset state. And a fourth caller of the same reset state, the collision cage (`Cage_UpdateCraft`,
`0x0883191c`), read and ported 2026-10-20 as `RespawnCause::Cage`
([collision-cage.md](../ghidra/functions/psp-pulse-usa/collision-cage.md#the-cage-is-a-contact-source-live-2026-10-20)).
All four are on [shield.md](../ghidra/functions/psp-pulse-usa/shield.md#state-3-is-the-reset-and-four-things-enter-it-2026-09-29).
(This section used to say three of four triggers were inventions: the airborne
and distance triggers were not known.) The
cause of the most recent respawn is now recorded per craft
(`RaceSim::last_respawn_cause_of`, bookkeeping outside `state_hash`), and a fifth
value, `Destroyed`, separates a wreck from a fall - without it the `Wrecked` rows
below read as falls. `RaceSim::respawn_given_up_of` exposes the five-in-a-row give-up.

## One table per race

Every way a craft is put back is a row of `oag_race::recovery::ResetTriggers` (reset zone,
airborne, distance, cage, beneath, stalled): an `enabled` flag, whether the respawn cooldown
holds it back, whether it stops once respawning has given up, and the numbers it fires on.
Pulse's table is `ResetTriggers::PULSE`; each title carries which rows exist as
`Title::reset_enables` with provenance (Pulse measured for the original's four, the beneath
and stall rescues chosen; Pure, HD, Omega and 2048 inherit), and the numbers by circuit as
`Title::reset_clocks`. The airborne row is not held
back by the cooldown, as the original's clock is not.

## 2048 waits eight seconds (2026-12-26)

2048's own craft is not put back by the older titles' two clocks. In this engine
[the circuit decides](#the-circuit-decides) which rule a race runs. The reads are on
[2048's page](../ghidra/functions/vita-2048-eu-v104/putting-craft-back.md) and
[Omega's](../ghidra/functions/ps4-omega-eu/putting-craft-back.md).

| Craft | In the air | Too far from the line | Confidence |
| --- | --- | --- | --- |
| Pulse, PSP (`FUN_088418e0`) | 4.0 s | 200 units for 0.5 s | see above |
| HD/Fury (`Ship_UpdateEntity`, `0x000eadb8`) | 4.0 s (`0x000ec1e0`) | 200 units for 0.5 s (`0x000eb244`) | 84 |
| 2048's own craft (`0x812cb4da`) | **8.0 s** | **200 units for 2.0 s, and only after 2.0 s in the air** | 95 |
| 2048's craft for the HD and Fury campaigns (`0x811c0c60`) | 4.0 s | 300 units for 0.7 s (`0x811c10e8`) | 95 |
| Omega's 2048 craft (`FUN_017b1850`) | **8.0 s** (`0x017b2468`) | **as 2048's own** | 84 |
| Omega's HD craft (`FUN_01304ab0`) | 4.0 s (`0x01305cb6`) | 300 units for 0.7 s (`0x01305c48`) | 82 |

The native block is `0x812cb6b0`-`0x812cb79e`. In the racing state alone, for a person's craft and
an opponent's alike, with no test of the mode, the class or the circuit:

```text
far = distance to the located track point > 200 ? far + dt : 0
if air > 2.0 and (air > 8.0 or far > 2.0 or dot(craft up, track up) < 0): reset
```

So a craft upside down over its road goes back after two seconds, and one that is upright and
near its road has eight. `air` is craft `+0x534`, `far` is ship `+0x5f40`, the track's down is ship
`+0x6e90`, the state is ship `+0x5638` (3 is the reset). The vtable is `0x8151680c` on all eight
craft of Empire Climb, and `0x81511d00` in the HD Campaign.

### The mode picks the rule

The rule goes with the craft's class, and the race's mode picks the class. Neither the circuit nor
the team is tested on the way.

| | Modes below `0x17`: the HD and Fury events | Modes from `0x17`: 2048's own | Confidence |
| --- | --- | --- | --- |
| 2048 | `RaceManager_ConstructByMode` (`0x8115f3de`) switches on `g_RaceMode` (`0x8153fd24`); its managers build each craft with `0x811b8806` (from `0x81177cd8`, `0x81178072`, `0x81167766`): 4 s | `GameMode_SpawnShip` (`0x812b07d6`) calls the mode object's `+0x8c`, which builds the native craft: 8 s | 92 |
| Omega | the race managers, the HD craft: 4 s | `0x015c1bd0` calls the mode object's `+0x120` (`0x015c3510`, or the overrides `0x015dd070`, `0x015e2170`, `0x015e4e50`, `0x015e81f0`): 8 s | 84 |

So a 2048 craft in an HD event would run 4 s, and an HD craft in a 2048 event 8 s. The original's
menus are not known to offer either: a campaign event brings its own era's craft and circuit, and
Omega's online setup asks for the game first (`MSC_WOHD` or `MSC_WO48` in
`network_definition.xml`), which picks the list of modes. Whether Omega's team and circuit pages then hide the other era was
not read. By mode and by circuit therefore agree on every race the original is known to run.

**Measured on running 2048** (Vita3K, Empire Climb, C class, all eight craft held in the air at once
by writing their bodies, timed on the race clock; one step is 0.067 s):

| Held | Put back after |
| --- | --- |
| upright, 60 units up (the player and an opponent) | 8.07 s, 8.00 s |
| tilted 80 degrees | 8.00 s |
| 257 units off | 2.07 s, then every 2.0 s, four times |
| upside down, 60 units up | 2.07 s, then every 2.0 s, four times |
| 260 units off for 1.5 s, then 60 | 8.00 s |
| 60 units up, moved 260 off at 5.0 s | 6.93 s |
| 60 units up, let go at 7.0 s | landed at 7.2 s, not put back; the clock went to 0 |

The same on Vineta K in 2048's HD Campaign (VENOM, vtable `0x81511d00`):

| Held | Put back after |
| --- | --- |
| upright, 60 units up (the player and an opponent) | 4.02 s; the player's shield 140 to 135 |
| upside down, 60 units up | 4.02 s |
| 250 units off | 4.02 s, so 200 is not the distance here |
| 330 units off | 0.72 s, with the state word seen at 3 on a later one |
| 330 units off for 0.5 s, then 60 | 4.02 s |

Both of Omega's craft are read in the executable only. No run on HD either: its read is Pulse's rule.

### The circuit decides

This engine lets a player take an HD craft to a 2048 circuit and the reverse, which the original is not
known to offer. **Our decision for those races, not the original's: the circuit picks the rule, for every
craft on it, in every mode, the opponents included.** A jump belongs to the circuit, so its craft all get
the time that circuit was built for.

| Race | In the air | Too far | Upside down |
| --- | --- | --- | --- |
| Pulse, Pure | 4 s | 200 units for 0.5 s | - |
| HD/Fury | 4 s | 200 units for 0.5 s | - |
| 2048 and Omega, on a circuit of 2048's own | 8 s | 200 units for 2 s, after 2 s in the air | after 2 s in the air |
| 2048 (its HD and Fury packs) and Omega, on an HD or Fury circuit | 4 s | 300 units for 0.7 s | - |
| a room HD/Fury and 2048 race in together | HD/Fury's row | | |
| a track file | the row of the game it is raced in, or its own `track.air_seconds` | that game's | that game's |

`oag_title::recovery::CircuitClocks` holds the numbers by a circuit's folder and
`respawn::reset_triggers_for` makes the race's table of them; the speed plan throws its craft no
further than that table allows. A plan a port stored carries that table in its stamp where it is not Pulse's, so one
learned under other clocks is refused (`speed_plan/baked.rs`). A mixed room compares the whole table (`RaceSim::rules_hash`). 2048 and
Omega share the rule: **ported** to both, each with its own disc test (`air_clock_ground_truth.rs`).

**What it changed for a player** (`air_time_sweep`, every take-off of a lap flown in 120 ways, four classes,
seven craft on 2048 and five on Omega, HD's and 2048's; the same flights before and after). "Wrong" is a
flight put back that, left alone, comes down on its road. Craft of both eras are counted together:

| Circuit | Longest flight that lands, HD craft / 2048 craft | Wrong before, 2048 | after | Wrong before, Omega | after |
| --- | --- | ---: | ---: | ---: | ---: |
| Altima | 13.0 s / 12.2 s | 90 | 5 | 192 | 0 |
| Capital Reach (`bridge`) | 9.5 s / 8.1 s | 124 | 4 | 20 | 4 |
| Downtown (`cathedral`) | 6.2 s / 7.3 s | 71 | 0 | 22 | 0 |
| Sol | 7.2 s / 5.9 s | 9 | 0 | 1 | 0 |
| Subway | 1.4 s / 4.9 s | 5 | 0 | 0 | 0 |
| `park` | 2.1 s / 10.4 s | 0 | 0 | 8 | 8 |
| `arena` | 3.5 s / 2.9 s | 0 | 0 | 0 | 1 |
| the other three | 3.3 s / 3.9 s | 0 | 0 | 0 | 0 |
| Omega's HD circuits | 13.5 s / 9.8 s | - | - | 66 | 66 |

The 22 left on 2048's circuits are its own rule at work, which would put them back in the original too: 17
tumble upside down after two seconds in the air, five are up for more than eight. Under a rule by craft
instead, an HD craft would keep the four seconds, and on 2048's circuits 113 of its flights on 2048 and 82 on
Omega would still end wrongly. The HD circuits keep the four seconds they had: `04_Track` (26 of the 66)
and `05_Track` (26) have jumps a Turbo stretches past it.

A craft that is lost for good waits longer where the eight seconds apply. Most still meet an authored reset
volume; those the old clocks ended were put back after 3.7 s in the air on average on 2048 and are now after
4.8 s, never later than 8.0 s (Omega 3.3 s and 3.9 s).

**Opponents.** Seven opponents raced to the flag on all 76 circuit-directions of 2048 (its packs included) and
Omega, FLASH and PHANTOM, two seeds, on Pulse's numbers and on the new ones: 304 races each. On the original
driver, the default, no finishing time moves by a tick, and no opponent meets either clock. On this project's
driver two races end differently, both PHANTOM on 2048: on Altima one opponent finishes 26 s later, and on `park`
one that used to be put back three times by the clock near sample 180 is put back once and does not finish.
Ten seeds on each of the two, PHANTOM, before and after: on Altima all 70 opponents finish both ways, with 9
put-backs before and 10 after; on `park` 69 of 70 finished before and 67 after, with 15 put-backs before and 11
after. The craft that do not finish are wrecked with an empty shield while racing at 180 to 210 units a second,
one before and three after. None is left standing: outside a wreck no craft stays within 40 units for more than
5.8 s, the same before and after. Three wrecks are too few to say whether the rule costs this driver anything.

**The older titles do not move.** Pulse on `03_Track`, `07_Track` and `16_Track`, and Pure and HD on their
default circuits, reach the same state hash at tick 1800 before and after, on either driver, and this
project's driver learns the same speed plans to the last digit.

### Where the four second clock is wrong for a player

`air_time_sweep` flies each take-off of a lap again in 120 ways (stick, Turbo from a second before
the lip to half a second after it, Barrel Roll, steering let go). It counts the flights our two
clocks end although 2048's rule does not and the craft lands on the road by itself. Six craft, four
classes on 2048; the default craft alone on Omega. Samples are the spline table's.

| Circuit | 2048 | Omega | Lip at sample | Longest such flight |
| --- | --- | --- | --- | --- |
| Altima (`altima`) | 63 of 6720 (30 by the distance clock) | 22 of 1320 | 3465, 4490 | 5.0 s |
| Capital Reach (`bridge`) | 64 of 9960 | 2 of 2040 | 5405, 3930, 1650 | 6.1 s |
| Downtown (`cathedral`) | 48 of 10440 | 0 | 5655 | 7.3 s, at the road's edge |
| Sol (`sol`) | 7 of 14160 | 0 | 2290 | 5.9 s |
| Subway (`subway`) | 5 of 1200 | 0 | 2155 | 4.9 s |
| the other five | 0 | 0 | - | 3.9 s |

All but two of them used a Turbo; those two are AG Systems' speed craft on Altima
in the PHANTOM class with the stick half back (4.2 s in the air). A
Barrel Roll changes nothing in the air. Flown under Pulse's numbers
the same flights end in an `Airborne` or a `Distance` put-back.

**No second cause.** Over 616 runs of two laps (every circuit of 2048, Omega and HD, four classes, and
the five further craft on 2048's own), the longest the hover probes lost a floor less than 6 units
below the craft is 0.27 s, and one contact of one probe clears the clock.

## The survey

One craft alone, 18,000 ticks, all 24 circuit-directions, all four tiers, `VENOM`.
Two populations, labelled separately because they hit different triggers: the lone
opponent (slot 1) and slot 0 flown by the same driver (the player's rescue path).
Each event is classified at the **first tick of departure**, not at the respawn tick
(a rescue fires 45-90 ticks after the craft left; `ai.md` records two conclusions
reached backwards from the rescue that were both wrong).

1,098 rescue events in total. **About 980 are Novice on `13_Track`/`29_Track`**,
the known `grip_believed` jump pathology (`ai.md`, "The jump-clearing failure"),
and are left out of the headline. The other 117:

| where | what | count (tiers x populations) |
| --- | --- | ---: |
| `17_Track` (`01_Track` reversed), spline index ~900-910, section 11 | authored `Reset` volume touched in mid corridor at 16-28 u/s, **every lap, every tier, both populations** | 65 |
| `01_Track`, spline index ~31, section 18 | the same fall, on the forward direction; the crossing is made slowly (~30 u/s) and the craft drops through the hole under samples 31-42 into a `Reset` volume | 21 (Skilled 11, Novice 8, Elite 1, Ace 1) |
| grid slot 1 on `01_Track` and `17_Track` | **airborne from tick 0**, see below | 8 |
| `Wrecked` (shield ran out; `07`, `23r`, `05`) | not a fall, separated by the new `Destroyed` cause | 11 |
| `05_Track` index ~1210-1265 (dive/jump) | invented `LostCircuit`/`OffTrack` | 4 |
| `05_Track` index ~1650 | invented `Stalled`, beached at a wall | 5 |
| `06_Track` | invented `LostCircuit`, Novice | 2 |

**The regression gate does not see the largest row.** `a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`
runs the twelve forward circuits only, and `17_Track` is `01_Track` reversed. It
also does not see the second row at Ace: an Ace craft crosses the `01_Track` hole at
speed and clears it; Skilled and slower do not.

**Ace is clean almost everywhere.** That is the known result and it is the reason
this pass had to look past the AI: the report came from a human, and a clean driver
cannot show whether a small error becomes a fall.

### The gate's own `01_Track` respawn (index 794) is not a fall-off

`01_Track` and its reverse spawn **the odd grid column (slots 1, 3, 5, 7) at -1.45 to
-1.59 half-widths**, past the corridor edge. Those craft are airborne from tick 0 and
are put back by the `LostCircuit` dwell at tick ~250 (a 4-second fall, 195 u/s).
Every other circuit's eight slots sit inside the corridor (worst margins, 0-based slot: `04_Track`
slot 2 at 0.96, `20_Track` reversed slot 2 at 0.95, `13_Track` slot 1 at 1.01 - on the
edge, not off it). The gate's lone craft is slot 1, so its one `01_Track` respawn is this.
It is **not player-facing** (slot 0 is on the even column and every slot-0 spawn is
inside the corridor). It is in `crates/raceplay/src/spawn.rs` (`grid_poses` carries
the authored node's offset from the centreline through the walk and adds the
20-unit odd-column stagger on top of it). The stagger and pitch were measured off the
original on `16_Track` only, and `Race_ComputeGridLayout` (`0x0882b3b0`) may scale or
clamp the column by track width. **Fixed 2026-09-29** (`grid_stagger` lane): the original lays every slot at the AI
corridor's midpoint plus or minus 10, node's side first, and this project carried the
node's offset and staggered one fixed way. See
[grid.md](../ghidra/functions/psp-pulse-usa/grid.md#the-stagger-is-about-the-corridor-midpoint-not-the-node-2026-09-29).
The gate's `01_Track` respawn at 794 is gone; the slot-1 start moved by about 1.8
laterally on every circuit, and with it `05_Track` (0 to 3 respawns, ticks
4144/11104/13324: `LostCircuit`, `LostCircuit`, `Destroyed`, all far from the grid)
and `07_Track` (index 687 to one `Destroyed` at 1137) - the hazards the table above
already lists, reached by a different trajectory, not new ones.

## Discriminators, each answered yes or no

| | question | answer |
| --- | --- | --- |
| (a) | Do we ride higher than the original, at rest or at speed? | **No.** At rest the front probe height is 2.888 on both (0.000 apart). At speed on the straight (`talons-junction-standing-start.csv`, 105+ u/s, no pads) the two are 0.015 apart. On the whole lap ours sits *lower* (0.1-0.28 front, 0.06-0.15 rear over 20-60 ticks after a reseed) - the wrong sign for the guess, and not attributed: that replay has no pad locator, so it also drifts 9 u/s slower over a window, and it seeds no landing timer. `steady_state_vertical_ground_truth.rs` walks the recorded poses with the derived timers and finds a vertical residual of +0.6 to +0.75 u/s^2 in **every** speed bin including rest (about 0.01 units of ride height at the spring gain) - flat in speed, so there is no speed-dependent vertical force missing. |
| (b) | Do we fly higher or longer over a crest? | **No**, on the two crests the captures hold: 14 vs 14 ticks airborne and 13 vs 13, apex over the surface 8.54 vs 8.74 (ratio 0.98) and 8.29 vs 8.23 (1.01), seeded once two ticks before liftoff and never reseeded. Scope: two crests, one circuit. |
| (c) | Is there containment at the edge that we lack? | **Open, and it is the key measurement.** Statically, leaks follow missing walls: `edge_profile` finds 100% walled sides on `16`, `32`, `21`, `22`, `01` (both directions), and 82-89% on `04`, `05` (right side 82%), `07`, `10`, `14`, `23`, `26`, `30`; the shove sweep (below) leaks 0/492 on `16_Track` and 12-21% on the second group. The correlation is loose (`03_Track` has 10% open edge on one side and leaks 2.5%), which is why (c) stays open. The PSP disc ships **no `Cage Collision` node at all** and none is reachable from any race circuit on either pressing (`collision.md`), so there is no authored containment the loader could be dropping; every triangle decoded reaches the collision world (`ai.md`). What the original does at an open edge is not measured: see the next measurement. |
| (d) | Do we push through walls, or kick harder? | **No.** Of 11,772 shove trials, **3** cross a `Wall` triangle between consecutive positions (all on `04_Track`, none of which leaves the track). The scrape loss (3.5% per frame floor) reproduces on the standing-start capture (`oag-trace.md`), and our hull meets a wall 3-5 ticks *later* than the original's, which is the forgiving direction. Walls hold; what leaks is an edge with no wall. |

### The shove sweep

`shove_sweep`: the player's craft on the racing line at 40 sampled points per circuit,
turned 10, 25 or 45 degrees to either side, at 110 or 190 u/s, throttle held and
nothing steered, 200 ticks. It is a stress test of containment, **not a driver
model**. 11,772 trials; `left` = respawned or beyond 1.3 half-widths for 30+ ticks
(the half-widths are the AI corridor's, not the collision mesh's, so 196 of the 910
that left never respawned and may be drivable runoff).

| circuit | left / trials | | circuit | left / trials |
| --- | ---: | --- | --- | ---: |
| `16_Track` | 0 / 492 | | `20_Track` reversed | 92 / 492 |
| `06_Track` | 3 / 492 | | `26_Track` reversed | 78 / 492 |
| `32_Track` reversed | 3 / 492 | | `23_Track` reversed | 80 / 492 |
| `01_Track` | 14 / 492 | | `10_Track` | 77 / 492 |
| `04_Track` | 102 / 492 | | `07_Track` | 72 / 492 |
| `05_Track` | 68 / 492 | | `30_Track` reversed | 60 / 492 |

Full 24-row table in the scratch report; 591 of the 910 leaks touched no wall at all
(an open edge), 319 touched one first. Leakage is independent of angle and speed to
first order: it is the edge, not the approach.

## The one divergence: the original recovers a craft that has sunk into the floor, and ours does not

Found while trying to get an original-side shove on `03_Track` (Moa Therma), the
open-edge spot the sweep flagged (spline index 1780). A craft whose centre is
above a floor but whose hull is through it - probes under the surface, so the
downward hover rays find nothing - **fell through the floor in ours** (y -155)
and was **pushed back to rest height in the original**.

### What the original does (2026-09-29, read and measured)

Three mechanisms, all read out of the binary; the addresses and confidences are
on [collision.md](../ghidra/functions/psp-pulse-usa/collision.md#every-mesh-surface-reaches-the-hull-narrowphase-2026-09-29):

1. **The hull's ten-ray star makes contacts against every mesh surface**, floors
   included (`Collision_BoxAgainstMesh` `0x08815cd4` reads no surface type;
   confidence 88). A floor contact translates the body out by its depth and
   applies the restitution impulse, but **never damages**: `FUN_088418e0` charges
   only a positive-friction contact (`0x08842648`, confidence 90), and a floor's
   friction is the `-1.0` sentinel.
2. **`Collision_AddContact` keeps a contact only when the sample point's
   perpendicular projection lands in the same triangle** the centre segment
   crossed (`0x08816864` into `Collision_SegmentTriangle` `0x08818bdc`,
   confidence 90).
3. **`Body_StepWorld`'s pass 1** clips the body back along its velocity by 0.9 of
   the overshoot when a segment from the centre to the box face, plus this frame's
   travel, meets any mesh surface (`0x0884f70c`, confidence 85).

Measured by placing the same pose in both engines (the clean placement method is
below), coasting, 200 ticks:

| case | original | ours (main) | (1) only, `sunk-craft-floors` | prototype (1+2+3) |
| --- | --- | --- | --- | --- |
| `16_Track` idx 200, 3.6 into the floor | +1.81 on the first tick (two corners), then climbs; rest y -39.60 | falls through | +3.54 in one tick, rest -39.61 | tick for tick (first tick -41.26 vs -41.28, tick 30 -39.17 vs -39.16) |
| `03_Track` idx 200, 3.6 into the floor | pass 1 lifts +0.757 (predicted 0.752), probe escapes +1.82, rest y 4.67 | falls through | +3.75 in one tick, rest 4.66 | rest 4.663; the gate alone (no pass 1) falls through |
| `16_Track` idx 200, on its flank on the floor | **stays on its flank** and slides; tick 199 (323.57, -47.49, -140.96) | 1.6 lower than the original by tick 60, tick 199 (323.31, -45.15, -143.92) | tick 199 (323.63, -47.50, -140.95) | tick 199 (323.42, -47.51, -141.05) |
| unsunk controls, both circuits | hovers still | hovers | hovers | hovers |

**Held back first (2026-09-29, morning).** (1) alone was on branch
`sunk-craft-floors`, (2) and (3) a prototype on `sunk-craft-parked`, because
(1) stranded a craft - the player included - on its flank below the drop under
`01_Track`'s samples 31-42, with no input that righted it and no rescue this
project knew of. (2) without (3) strips wall contacts the original covers with
pass 1. What resolved it is measured below: the original has a rescue for
exactly that pose, and its AI never reaches the lip slowly enough to need it.

### The lip under `01_Track`'s line, measured in the original (2026-09-29)

**It is not a hole in the floor.** Casting straight down across the corridor
at every sample 20-59 (`01_Track`, this project's loader):

- samples 20-31 run on an **upper deck**, `Floor` at y 24.3 across the whole
  corridor, the line three units above it;
- from sample 26 the line pitches down about 60 degrees (the samples' own up
  vector reaches `y 0.46`) and runs **through the air** to a **lower floor** at
  y 1-2, which it meets around sample 42 - so a craft following the line leaves
  the deck at its lip and drops about 23 units;
- under the drop the disc authors a four-triangle `Reset` collider (collider
  136) sloping from y 20 down to y 2, covering the corridor from about 30 left
  of the line to about 10 right of it: a craft that falls short and steep
  touches it and is reset;
- right of the line a strip of lower floor at y 6-7 runs under the deck and
  past the drop, outside that `Reset` slope. That strip is where the craft
  that fell was held on its flank.

`06_Track`'s "hole" at 1196-1200 is a different thing: a path join where the
line switches from an upper floor at y 12.6 to a lower one at y -11.7, with the
upper floor ending around sample 1199; no `Reset` there. The original's
behaviour there was not measured.

**Every circuit is reachable in PPSSPP** with the dev-unlock byte
(`*(u32 *)0x08b31774 + 0x45f`, [ppsspp-debugger.md](../reverse-engineering/ppsspp-debugger.md#every-circuit-not-three-the-dev-unlock-byte-2026-09-29)),
and Basilico Black is `01_Track`. Two measurements, both driven or coasted in
the running original, neither teleported mid-flight:

1. **The original's field flies the lip.** A Single Race, eight craft, logged
   free-running at about 10 Hz for three minutes (the racer table at
   `0x08b34420`): **21 of 21 AI crossings** reached the lip at **69-111 u/s**,
   left the deck ballistically - up to 20 units off the line, which dives
   under them - and landed upright about 35 frames later at samples 69-87,
   5-19 units off the line. None fell steeply, beached, or was reset.
2. **A slow craft in the original.** The player's craft in a Time Trial,
   placed with the four-write method on the flat upper deck at sample 10
   (upright, at rest height, facing along the line) and then left to coast
   off the lip, no input, 400 ticks:

   | speed at placement | what the original did |
   | --- | --- |
   | 45 u/s | tumbles to `up.y 0.81` in the air, lands upright on the lower floor at sample 57-62, comes to rest there |
   | 30 u/s | tumbles to `up.y 0.17` - nearly on its flank - lands, and **rights itself** by tick 200; comes to rest upright at sample 65 |
   | 20 u/s | lands **upside down** on the lower floor at sample 57; its airborne clock runs from tick 133; at tick 372 it passes 4.0 s and the craft is **reset**: relocated upright at sample 50, five up, 12.5 off the line, moving at 53.5 u/s |

So the original **does** have a rescue for a beached craft, and it applies to
the player: a craft whose hover probes touch nothing for four seconds is put
through the same reset state a `Reset` contact enters (`FUN_088418e0` at
`0x08841d30`, confidence 90; the full reading, and the other two triggers
into that state, are on
[shield.md](../ghidra/functions/psp-pulse-usa/shield.md#state-3-is-the-reset-and-four-things-enter-it-2026-09-29)).
An upside-down or flank-down craft's probes point away from the floor, so it
counts as airborne.

### What landed (2026-09-29, branch `sunk-craft-2`)

- **(1)+(2)+(3) together**, unconditionally: floor contacts, the projection
  gate, and pass 1 (`crates/physics/src/wall.rs`, `wall/clip.rs`). Pass 1
  replaces the swept centre ray this crate cast after the move as its own
  tunnelling guard. The physics determinism reference was re-recorded for pass
  1 alone (removing its one call reproduces the old hashes bit for bit).
- **The airborne reset**, ported: `oag_race::recovery::AIRBORNE_RESET_SECONDS`
  (4.0) and `RespawnCause::Airborne`, for the player and for opponents, through
  the same path a `Reset` contact takes. Three departures were recorded; the
  first is closed since 2026-10-13. Both triggers now put the craft back the
  original's way (`Race::reset`, [reset-relocation.md](../ghidra/functions/psp-pulse-usa/reset-relocation.md)):
  - where: on the oldest of its last seven grounded positions, never one the
    disc flags, at the track's width midpoint five up;
  - how fast: a quarter of its last grounded speed plus 50.

  Since 2026-11-03 the player is charged the original's `min(5, shield - 1)`
  and the distance trigger (`0x08841cec`) enters the same relocation, replacing
  the invented `LostCircuit`/`OffTrack` dwells. Survey, VENOM, all 24
  circuit-directions at four tiers: 55 events before, 31 after, no new cause
  (the `13_Track`/`29_Track` Novice jump pathology is the rest; fewer reset
  events there because each reset now costs shield).
- **The AI no longer brakes for a bend over a gap** - chosen, not measured
  (decision: opponents obey the player's physics and drive smarter).
  The racing line carries a mask of samples with no track under them, and a
  curvature reading whose chord touches one reads straight. Read in 3D, the
  lip's pitch was a 0.075 rad/unit "corner", and our Ace braked from 127 u/s to
  about 20 and crawled off the lip every lap; it now crosses at 76-81 u/s and
  lands upright near sample 75. A first version that removed the pitch
  component from *every* reading took every crest faster and turned three
  `ai_clean_lap_gate` rows from a clean lap to a wreck; it was replaced.

Measured on the landed tree, against `main` at `1b0e5b63`:

- **Same-pose trials** in ours (`01_Track`, the original's placement at sample
  10, coasting): 45 u/s rests upright at (-164.2, 6.13, -418.0) against the
  original's (-163.6, 6.13, -418.2); 30 u/s tumbles to `up.y 0.15`, rights
  itself and rests at (-165.0, 6.12, -418.3) against (-166.9, 6.12, -419.1);
  20 u/s lands upside down and is reset by the airborne clock at tick **371**
  against the original's **372**. Only the relocation differs (ours: at rest on
  the line at sample 58; the original's: sample 50, 12.5 off the line, moving
  at 53.5 u/s). **Re-run 2026-10-13 with the relocation ported**
  (`OAG_SHOVE_TRIAL=01_Track:10:L:0:20 OAG_COAST=1 OAG_TRIAL_TICKS=420` on
  `shove_trial_trace`): the reset fires at tick 368 on this tree, the same with
  the old pose, so the 371 above is drift in the tree since 2026-09-29. The
  craft leaves at **53.6 u/s**, against the original's 53.5. That speed comes
  from a latch that knew nothing of the capture: 14.3 u/s grounded, a quarter
  of it plus 50. It comes back at sample 940, against the original's 50,
  because the sweep drives 600 ticks before placing the craft and the oldest
  crumb is from that drive. What the original's ring held before its trial was
  not recorded.
- **Regression gate** (`a_lone_craft_gets_round...`), all twelve clean both
  times. `01_Track`: `clean lap 43.6s laps 4 respawns 0` to `clean lap 37.1s
  laps 4 respawns 0 of 2836 lost at []`; `05_Track` 3 respawns `[524, 108, 620]`
  to 1 `[407]`; `07_Track` `[1137]` to `[715]`.
- **Survey** (`VENOM`, lone AI, Ace and Novice, 24 circuit-directions, 18,000
  ticks, `--release`): **589 rescue events to 9**. `13_Track` Novice 343 to 0 and
  `29_Track` reversed Novice 211 to 0 (the jump pathology - the hull is held by
  the far lip and the driver no longer brakes over the gap), `17_Track` 17 `Reset`
  hits to 0, `01_Track` 3 to 0, `06_Track` 2 to 0. Left: `05_Track` Novice
  beached at a wall at samples 1605-1660 (2 `Stalled`, 2 wrecked), five wrecks
  elsewhere, one `05_Track` Ace `Reset`. Every run completes four laps. The
  player population (autopilot on slot 0): one event; `05_Track` Novice and Ace
  stay on lap 1, grinding the same wall at 1-3 u/s until the shield runs out -
  **as on `main`**, where Novice and Skilled are eliminated there too.
- **Shield**, clean-lap board (`VENOM`, lone Ace), end-of-run pool / per-lap
  charge: `01_Track` 30.08 / 41.9 3.8 4.1 to 59.90 / 2.1 5.0 4.8; `05_Track`
  91.18 / 2.1 33.8 0.6 to 66.08 / 1.9 1.4 2.0; `07_Track` 80.48 / 19.9 19.8 19.9
  to 52.74 / 22.7 25.9 25.2 (worse: more wall contact); `14_Track` 93.43 to 85.96
  and `10_Track` 79.49 to 94.84 end-of-run, per-lap unchanged; the other seven
  within 0.5.
- **`ai_clean_lap_gate`** regenerated: four rows improve (`01_Track` FLASH to
  `CleanLap`, `05_Track` RAPIER and VENOM and `14_Track` RAPIER from `Died`);
  `13_Track` PHANTOM still dies but no longer records a clean lap first (the hull
  port alone does this). Wall-contact ticks fall 4,251 in total, but 19 rows rise
  past tolerance, most on `13_Track` (RAPIER 515 to 1,453) and `07_Track`.
- **`off_track_rescue_ground_truth`** re-pointed at a placed shove off
  `04_Track`'s open edge: no tier on any forward circuit sends the player's
  autopilot off through `OffTrack` any more.

### What (1) alone did, measured on `sunk-craft-floors` (superseded)

- **Regression gate**, all twelve clean. `01_Track`: before
  `respawns 1 lost at [794]`, with (1) `respawns 3 lost at [794, 72, 71]`. 794 is
  the grid-slot spawn fall; 72 and 71 are the `Stalled` dwell after about 20 s
  beached. `07_Track`'s one respawn moved from index 687 to 696.
- **Survey** (`VENOM`, lone AI, Ace and Novice, all 24 circuit-directions,
  18,000 ticks, `--release`): rescue events 583 to 267. `13_Track` Novice
  345 to 26 (a craft that lands short of the jump now has its hull held by the
  far floor's lip), `06_Track` Novice 2 to 0, `01_Track` Ace 1 to 3 (the two
  `Stalled`), `17_Track` Novice 2 to 4, `05_Track` Novice 3 to 4, `29_Track`
  Novice 214 to 216.
- **Shield**, clean-lap board (`VENOM`, lone Ace), end-of-run pool and per-lap
  charge: identical on ten circuits; `01_Track` end 70.62 to 73.48, per-lap
  4.0/4.2/3.3 to 3.5/4.2/12.4 (the beached lap); `10_Track` end 87.40 to 94.24;
  `06_Track` 78.81 to 77.89; `07_Track` 79.94 to 78.46.
- **`ai_clean_lap_gate`** (48 rows, all classes): `01_Track` FLASH `CleanLap` to
  `NoCleanLap` (beached every lap), `06_Track` PHANTOM contact ticks 493 to 1,586
  (beached four times in its hole), `05_Track` FLASH `Died` to `CleanLap`,
  `10_Track` VENOM 0 to 5 contact ticks, the rest within a few ticks.
- **`off_track_rescue_ground_truth`** loses its subject: the player's autopilot
  no longer leaves `05_Track` at index ~1225, and no forward circuit sends it off
  through `OffTrack` any more. Not re-pointed.

## Placing a craft in the original: the clean method

`psp-drive.py place` writes the body once at a `Ship_UpdateCraft` breakpoint and
resumes, and `psp-trace.py` attaches afterwards. **Both halves corrupt a
placement trial**, and every original-side result above this section's date
that used them is confounded:

- the emulator runs free between the two, so the first recorded tick is several
  frames after the write (the sunk `16_Track` trial's first record was already
  5 units up and upside down);
- one write leaves per-craft state derived from the old pose (the hover probes'
  cached hits among it): on an **unsunk** control at rest the first frame after
  the write kicks the craft **76 u/s upward** and rolls it.

So the survey's "a teleported shove tumbles the original's craft (`up.y` -0.9)"
is this artefact, not the original's response to a shove, and its sunk-craft
"y 4.64 after a 60-tick settle" was only confirmed by the clean method below.

**The clean method**: write the pose on four consecutive hits of the followed
craft (so the cached state re-derives at the new pose, with the velocity zeroed
each time), then log every following hit inside the same breakpoint session. The
unsunk control then hovers perfectly still (y -39.55 for 60 ticks). The scratch
script was a throwaway script, not kept; folding a `--rewrites` and a
per-tick log into `psp-drive.py place` is the obvious follow-up. Even so, the
sunk `03_Track` trial showed one unexplained frame of upward velocity (+1.9) on
the first free tick; compare from the first frame whose velocity points down.

## `05_Track`'s climbing jump: the original falls short onto the lower road (2026-12-10)

Question: does the original's put-back craft (about 77 u/s) clear the gap at line samples
164-211, where does a short one rest, and where does a second reset put it? PPSSPP 1.20.4,
Pulse PSP USA, VENOM, De Konstruct Black (`05_Track` forward), Assegai, `cross` held and no
stick. Placement runs use [the clean method](#placing-a-craft-in-the-original-the-clean-method)
(`psp-trace.py --place --place-repeat 4 --ring`), from one grid save state, each repeated on a
second emulator boot (outcomes equal to 0.1 u/s). A line sample is a row of `oag-trace track`.

The track has two routes here. **Path 0 is the jump** (far deck at y about 68). **Path 1 is a
wide lower road** (half width about 25) that runs under the far deck at y 26-30.

| run | start | speed at sample 160 | outcome |
| --- | --- | --- | --- |
| put-back as the game wrote it (sample 65, nose and heading from a real reset) | 77.7 u/s | 105.7 | passes under the far deck, lands on path 1 (`+0x2b0` 0.5 then 1.0, y 31), drives on |
| the same crumb, the game's own reset (latch 79.5) | 69.9 | 105.3 | lands on path 1 (y 29), drives on |
| our driver's looping put-back pose (sample 44) | 80.4 | 108.4 | lands on path 1 (y 31), drives on |
| long run-up from sample 8, left of the line (z -527) | 10 | 109.6 (122 at the lip) | touches the far deck edge, bounces off the side, reset to sample 65 |

So **the original's put-back craft does not clear the gap, and it does not need to**: it lands
on road (confidence **90**). The lateral lane changes the lip speed and the outcome: between
x -526 and -550 the long run-up on z -527 gains 8.5 u/s, the z -520 runs 4.3 (`oag-trace pads`
lists no pad there; the cause is not identified, and our physics reproduces it). A craft that strikes the far deck's face
instead (z -523.6 from sample 55) was reset about 1.3 s after liftoff, not by the 4 s airborne
clock; which trigger fired was not read.

**The ring.** After the game's own reset to sample 65, the next lift-off reads head 3, oldest 5,
which is the same crumb, so a second reset would return to it (confidence **80**: read from the
ring, no second reset happened).

**The original's own opponents.** A Single Race, level 2, player parked, eight craft, three laps
plus 110 s, logged by `psp-ai-track-log.py` (one run): 29 jump passes by the seven opponents,
crossing sample 160 at z -497 to -525 and 92 to 167 u/s. 20 pass under the far deck onto path 1,
8 land on it, and the log ends during one. Two craft were reset after the jump, each once, and **no craft loops**.
One of them (race t 89-94.6 s) is the whole mechanism: it strikes the far face at x -651, y 68
(87 to 13 u/s), falls, slides to rest on path 1 at y 25.7 and is put back 4 s later at sample 58
at 81 u/s. Its thrust output is 81, so it reaches only 98.7 u/s at the next pass and lands on
path 1. So a hit on the face with an upside-down rest and a 4 s rescue is original behaviour.

**Ours.** `oag-trace run` seeded from these captures with `cross` held matches the original to
0.0 u/s at sample 160 (105.7 and 105.7) and lands on path 1, and from the long run-up it matches
until the touch on the deck edge. So neither the jump speed nor the contact under the gap is at
fault. What loops is **this project's driver** (`oag_ai::Driver`, flown by `--ai ours`, split
screen and any race without the original's tables). On Pulse `05_Track` VENOM, 10,800 ticks, four
of seeds 1-12 have a craft rescued 12 to 20 times. It holds full throttle, leaves the ramp at
115-125 u/s, strikes the face at y 67 and lies upside down on path 1. On the ramp, three of the
four loop craft run at z -529 to -534; the fourth (seed 7) varies from -522 to -529. From one loop
craft's put-back pose, our physics with its team (Qirex) and `cross` held and no stick stays near
z -520 and passes x -562 at 114.1 u/s, where the driver does at 120.8. The same twelve seeds with
the original driver (`use_original_ai`) give 28 respawns, at most 3 per craft. The line
carries it into the face (confidence **85**, our sim): the line was moved off the ramp's
Mag Floor so a full-speed craft carries its climb, and a put-back craft at 115-117 u/s at
the lip carries it too. A put-back craft too slow to clear now lifts and falls short
onto path 1 as the original's does: VENOM 74 respawns to 16, at most 2 for one craft
([ai.md](ai.md#a-put-back-craft-lifts-on-blacks-ramp)).

**A finished opponent keeps racing** (same run, seven craft). Mean speed in the 40 s before its
flag was 96-104 u/s at thrust output 57-81; 5 to 45 s after it, 110-128 u/s at 78-101. It does
not slow or stop (confidence **70**: one race, and the player was parked, which holds the field
back before the flag).

## Ruled out

- **Flying too high**: (a), (b).
- **Walls that let craft through**: (d).
- **Authored containment we drop**: no `Cage` on the PSP (and none reachable on the PS2);
  the plugin's `collisionCageEnabled` attribute is present on 11 of the 24 `PI_Track`
  entries, both walled and leaky circuits, and is read by `FUN_088c3f7c` (`0x088c40a8`)
  at the definition parse; what it gates was not followed.
- **The force law at speed**: the vertical residual is flat in speed.

## Next measurements

1. ~~The sunk craft~~: landed 2026-09-29 with the airborne reset (above). Open
   from it: the respawn pose and speed, and the player's shield charge, of the
   original's reset state; the 200-unit distance trigger; `06_Track`'s join at
   1196-1200 measured in the original (Vertica is reachable now).
2. An original-side approach on an open edge, driven rather than teleported: scripted
   steering out of the line at `03_Track` spline index 1780 or `18_Track` index 73/2044,
   through `just scripted-emu`, replayed through `oag-trace run` for the pair.
3. ~~The `01_Track` grid~~: done 2026-09-29 by rule, not capture; Metropia
   reversed was read instead (`grid.md`). `01_Track` *is* reachable now through
   the dev-unlock byte, and the Single Race log above holds the original's whole
   `01_Track` grid at tick 0 (`orig01-single-hold.csv`,
   not committed) - a left-side grid capture waiting to be compared.
4. A perturbed-input survey (a lateral shove on a live lap) once (1) or (2) says what the
   original does; the shove sweep above is the cheap static form of it.
